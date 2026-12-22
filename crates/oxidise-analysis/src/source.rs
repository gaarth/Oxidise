use std::collections::{HashMap, HashSet};

use oxidise_ir::{ArithmeticType, Declaration, Function, IrBundle, Observation, SourceFact};

use crate::{Evidence, EvidenceTier, fact};

pub(super) fn analyse(
    function: &Function,
    sites: &[SourceFact],
    helpers: &HashSet<&str>,
) -> Vec<Evidence> {
    let mut evidence = memory(function, sites, helpers);
    for pointer in &function.pointers {
        let declaration = sites.iter().find_map(|site| match &site.observation {
            Observation::Parameter {
                index,
                pointer: decl,
            } if function
                .parameters
                .get(*index)
                .is_some_and(|p| p.name == pointer.name) =>
            {
                Some(decl)
            }
            _ => None,
        });
        let guard = declaration.is_some_and(|decl| {
            sites.iter().any(|site| {
                site.block.is_some()
                    && matches!(&site.observation, Observation::NullTest { pointer, .. } if pointer == decl)
            })
        });
        let mut lengths = sites.iter().filter_map(|site| match &site.observation {
            Observation::Index {
                buffer: Some(buffer),
                length: Some(length),
                ..
            } if Some(buffer) == declaration
                && function
                    .parameters
                    .iter()
                    .any(|parameter| parameter.name == length.name) =>
            {
                Some(length)
            }
            _ => None,
        });
        let length = lengths
            .next()
            .filter(|first| lengths.all(|other| other == *first));
        let (null_summary, null_tier) = if guard {
            (
                format!("pointer {} has a null predicate in its CFG", pointer.name),
                EvidenceTier::Heuristic,
            )
        } else {
            (
                format!(
                    "pointer {} has unknown nullability; it stays a raw pointer",
                    pointer.name
                ),
                EvidenceTier::NeedsHuman,
            )
        };
        evidence.push(fact(
            function,
            "FR-ANA-004",
            &pointer.id,
            null_summary,
            null_tier,
        ));
        let (buffer_summary, buffer_tier) = if let Some(length) = length {
            (
                format!(
                    "pointer {} is indexed in a loop bounded by {}",
                    pointer.name, length.name
                ),
                EvidenceTier::Heuristic,
            )
        } else {
            (
                format!(
                    "pointer {} has no unambiguous indexed loop bound",
                    pointer.name
                ),
                EvidenceTier::NeedsHuman,
            )
        };
        evidence.push(fact(
            function,
            "FR-ANA-005",
            &pointer.id,
            buffer_summary,
            buffer_tier,
        ));
    }
    let mut local_guards = HashSet::new();
    for (index, site) in sites
        .iter()
        .enumerate()
        .filter(|(_, site)| site.block.is_some())
    {
        let Observation::NullTest { pointer, .. } = &site.observation else {
            continue;
        };
        let parameter = sites.iter().any(|site| {
            matches!(&site.observation, Observation::Parameter { pointer: decl, .. } if decl == pointer)
        });
        let location = &pointer.location;
        if !parameter && local_guards.insert((&location.file, location.line, location.column)) {
            evidence.push(fact(
                function,
                "FR-ANA-004",
                &format!("local-{index}"),
                format!(
                    "local pointer {} has a null predicate in its CFG",
                    pointer.name
                ),
                EvidenceTier::Heuristic,
            ));
        }
    }
    for (index, site) in sites.iter().enumerate() {
        let Observation::Arithmetic {
            operator,
            type_name,
            arithmetic_type,
            bits,
        } = &site.observation
        else {
            continue;
        };
        let classification = match (arithmetic_type, operator.as_str()) {
            (_, "/" | "/=" | "%" | "%=" | "<<" | "<<=" | ">>" | ">>=") => "UB-risk",
            (ArithmeticType::Unsigned, "+" | "+=" | "-" | "-=" | "*" | "*=" | "++" | "--") => {
                "wrap"
            }
            (
                ArithmeticType::Signed | ArithmeticType::Unsigned,
                "&" | "&=" | "|" | "|=" | "^" | "^=" | "~",
            ) => "check",
            _ => "UB-risk",
        };
        let width = bits.map_or_else(|| "unknown width".into(), |width| format!("{width} bits"));
        evidence.push(fact(
            function,
            "FR-ANA-011",
            &index.to_string(),
            format!(
                "{classification}: {operator} on {type_name} ({width}) at {}:{}:{}",
                site.location.file, site.location.line, site.location.column
            ),
            EvidenceTier::Heuristic,
        ));
    }
    evidence
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Lifetime {
    Absent,
    Null,
    Live(usize),
    Freed,
    Escaped,
}

fn memory(function: &Function, sites: &[SourceFact], helpers: &HashSet<&str>) -> Vec<Evidence> {
    let mut targets = Vec::new();
    let mut by_block = HashMap::<&str, Vec<usize>>::new();
    let mut outcomes = Vec::new();
    for (index, site) in sites.iter().enumerate() {
        if matches!(
            site.observation,
            Observation::Escape { .. } | Observation::Rebind { .. } | Observation::NullTest { .. }
        ) {
            if let Some(block) = site.block.as_deref() {
                by_block.entry(block).or_default().push(index);
            }
            continue;
        }
        let Observation::Call {
            callee,
            result,
            pointers,
        } = &site.observation
        else {
            continue;
        };
        let target = match callee.as_deref() {
            Some("malloc" | "calloc" | "realloc") => result.as_ref(),
            Some(name) if name == "free" || helpers.contains(name) => {
                pointers.first().and_then(Option::as_ref)
            }
            _ => None,
        };
        if let Some(block) = site.block.as_deref() {
            by_block.entry(block).or_default().push(index);
            if let Some(target) = target.filter(|target| !targets.contains(target)) {
                targets.push(target);
            }
        }
        if matches!(
            callee.as_deref(),
            Some("malloc" | "calloc" | "realloc" | "free")
        ) && (target.is_none() || site.block.is_none())
        {
            outcomes.push((
                index,
                "memory operation has no resolved target or CFG block",
            ));
        }
    }
    for target in targets {
        follow_lifetime(function, sites, &by_block, helpers, target, &mut outcomes);
    }
    outcomes.sort_unstable();
    outcomes.dedup();
    outcomes
        .into_iter()
        .map(|(site, summary)| {
            let location = &sites[site].location;
            fact(
                function,
                "FR-ANA-002",
                &format!("{site}:{summary}"),
                format!(
                    "{summary} at {}:{}:{}",
                    location.file, location.line, location.column
                ),
                EvidenceTier::NeedsHuman,
            )
        })
        .collect()
}

fn follow_lifetime(
    function: &Function,
    sites: &[SourceFact],
    by_block: &HashMap<&str, Vec<usize>>,
    helpers: &HashSet<&str>,
    target: &Declaration,
    outcomes: &mut Vec<(usize, &'static str)>,
) {
    let Some(entry) = function.blocks.first() else {
        return;
    };
    let blocks: HashMap<_, _> = function
        .blocks
        .iter()
        .map(|block| (block.id.as_str(), block))
        .collect();
    let mut pending = vec![(entry.id.as_str(), Lifetime::Absent)];
    let mut visited = HashSet::new();
    while let Some((block_id, mut state)) = pending.pop() {
        if !visited.insert((block_id, state)) {
            continue;
        }
        let Some(block) = blocks.get(block_id) else {
            continue;
        };
        let mut null_edge = None;
        for &index in by_block.get(block_id).into_iter().flatten() {
            if let Observation::NullTest {
                pointer,
                true_when_null,
                true_edge,
                false_edge,
            } = &sites[index].observation
            {
                if pointer == target {
                    null_edge = if *true_when_null {
                        true_edge.as_deref()
                    } else {
                        false_edge.as_deref()
                    };
                }
                continue;
            }
            if let Observation::Rebind { pointer, null } = &sites[index].observation {
                if pointer == target {
                    if let Lifetime::Live(previous) = state {
                        outcomes.push((
                            previous,
                            "allocation lifetime became unknown when the pointer was reassigned",
                        ));
                    }
                    state = if *null {
                        Lifetime::Null
                    } else {
                        Lifetime::Escaped
                    };
                }
                continue;
            }
            if matches!(&sites[index].observation, Observation::Escape { pointer } if pointer == target)
            {
                if let Lifetime::Live(previous) = state {
                    outcomes.push((previous, "allocation lifetime became unknown at an escape"));
                }
                state = Lifetime::Escaped;
                continue;
            }
            let Observation::Call {
                callee,
                result,
                pointers,
            } = &sites[index].observation
            else {
                continue;
            };
            let has_target = pointers.iter().any(|arg| arg.as_ref() == Some(target));
            match callee.as_deref() {
                Some("malloc" | "calloc") if result.as_ref() == Some(target) => {
                    if let Lifetime::Live(previous) = state {
                        outcomes.push((
                            previous,
                            "possible leak: a new allocation replaces the binding",
                        ));
                    }
                    state = Lifetime::Live(index);
                }
                Some(name)
                    if (name == "free" || helpers.contains(name))
                        && pointers.first().and_then(Option::as_ref) == Some(target) =>
                {
                    if state == Lifetime::Freed {
                        outcomes.push((index, "possible double free along a CFG path"));
                    }
                    if state != Lifetime::Null {
                        state = Lifetime::Freed;
                    }
                }
                _ if has_target || result.as_ref() == Some(target) => {
                    if let Lifetime::Live(previous) = state {
                        outcomes.push((previous, "allocation lifetime became unknown at a call"));
                    }
                    state = Lifetime::Escaped;
                }
                _ => {}
            }
        }
        if block.successors.is_empty() {
            if let Lifetime::Live(index) = state {
                outcomes.push((
                    index,
                    "possible leak: allocation reaches an exit without a resolved free",
                ));
            }
        } else {
            pending.extend(block.successors.iter().map(|next| {
                let next_state =
                    if matches!(state, Lifetime::Live(_)) && Some(next.as_str()) == null_edge {
                        Lifetime::Null
                    } else {
                        state
                    };
                (next.as_str(), next_state)
            }));
        }
    }
}

/// Resolves the narrow one-parameter cleanup helper whose only operation is one unconditional free.
pub(super) fn direct_free_helpers(bundle: &IrBundle) -> HashSet<&str> {
    let mut declarations = HashMap::<&str, Option<&Function>>::new();
    for unit in bundle.units.iter().filter(|unit| unit.failure.is_none()) {
        for function in &unit.functions {
            declarations
                .entry(&function.name)
                .and_modify(|item| {
                    if item.is_some_and(|prior| prior.id != function.id) {
                        *item = None;
                    }
                })
                .or_insert(Some(function));
        }
    }
    declarations
        .into_iter()
        .filter_map(|(name, function)| {
            let function = function?;
            let sites = function.source_facts.as_deref()?;
            let [parameter] = &function.parameters[..] else {
                return None;
            };
            let mut sites = sites
                .iter()
                .filter(|site| !matches!(site.observation, Observation::Parameter { .. }));
            let call = sites.next()?;
            if sites.next().is_some() {
                return None;
            }
            let entry = function.blocks.first()?;
            let [body] = &entry.successors[..] else {
                return None;
            };
            let body_block = function.blocks.iter().find(|block| block.id == *body)?;
            let [exit] = &body_block.successors[..] else {
                return None;
            };
            let exit_block = function.blocks.iter().find(|block| block.id == *exit)?;
            let Observation::Call {
                callee: Some(callee),
                pointers,
                ..
            } = &call.observation
            else {
                return None;
            };
            let [Some(pointer)] = &pointers[..] else {
                return None;
            };
            (callee == "free"
                && pointer.name == parameter.name
                && call.block.as_ref() == Some(body)
                && exit_block.successors.is_empty())
            .then_some(name)
        })
        .collect()
}
