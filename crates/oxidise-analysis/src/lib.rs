//! Intraprocedural analysis over IR schema 1.0.0. Unknown stays unknown.

#![deny(missing_docs)]

use std::collections::HashSet;

use oxidise_ir::{Function, IrBundle, MemoryOp, PointerKind};
use thiserror::Error;

mod source;

/// Analysis failure. A schema mismatch is not treated as an empty result.
#[derive(Debug, Error)]
pub enum AnalysisError {
    /// The bundle is not schema 1.0.0.
    #[error("FR-IR-001: {detail}")]
    Schema {
        /// Version error text.
        detail: String,
    },
}

/// Evidence tier the analysis is allowed to assign. v1 has no verifier, so nothing is `VERIFIED`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceTier {
    /// Analysis agreed and did not prove the fact.
    Heuristic,
    /// The analysis could not prove the fact.
    NeedsHuman,
}

/// One fact a later report can cite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Evidence {
    /// Stable id derived from the function and the fact kind.
    pub id: String,
    /// Requirement id, such as `FR-ANA-002`.
    pub requirement: String,
    /// Function the fact belongs to.
    pub function_id: String,
    /// One sentence a reviewer can check against the IR.
    pub summary: String,
    /// Conservative tier.
    pub tier: EvidenceTier,
}

/// Evidence for every parsed function. Failed units are skipped and named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisReport {
    /// Facts in function order.
    pub evidence: Vec<Evidence>,
    /// Unit ids that failed in the frontend and were not analysed.
    pub skipped_failed_units: Vec<String>,
}

/// Runs allocation, nullability, buffer, and arithmetic analyses.
pub fn analyse_bundle(bundle: &IrBundle) -> Result<AnalysisReport, AnalysisError> {
    bundle
        .check_version()
        .map_err(|err| AnalysisError::Schema {
            detail: err.to_string(),
        })?;
    let helpers = source::direct_free_helpers(bundle);
    let mut evidence = Vec::new();
    let mut skipped_failed_units = Vec::new();
    for unit in &bundle.units {
        if unit.failure.is_some() {
            skipped_failed_units.push(unit.id.clone());
            continue;
        }
        for function in &unit.functions {
            if let Some(sites) = &function.source_facts {
                evidence.extend(source::analyse(function, sites, &helpers));
            } else {
                evidence.extend(analyse_function(function));
            }
        }
    }
    Ok(AnalysisReport {
        evidence,
        skipped_failed_units,
    })
}

/// Analyses one function. Every pointer gets a fact. Unknown is a finished annotation.
pub fn analyse_function(function: &Function) -> Vec<Evidence> {
    if let Some(sites) = &function.source_facts {
        return source::analyse(function, sites, &HashSet::new());
    }
    let mut evidence = Vec::new();
    evidence.extend(alloc_free(function));
    evidence.extend(nullability(function));
    evidence.extend(buffer_length(function));
    evidence.push(arithmetic_gap(function));
    evidence
}

fn alloc_free(function: &Function) -> Vec<Evidence> {
    let mut evidence = Vec::new();
    let mut freed_targets = HashSet::new();
    for op in &function.memory_ops {
        match op {
            MemoryOp::Alloc { id, target, .. } | MemoryOp::Free { id, target }
                if target.is_empty() =>
            {
                evidence.push(fact(
                    function,
                    "FR-ANA-002",
                    id,
                    "memory operation has no resolved target".to_string(),
                    EvidenceTier::NeedsHuman,
                ));
            }
            MemoryOp::Alloc {
                id, target, freed, ..
            } => {
                freed_targets.remove(target.as_str());
                if *freed {
                    evidence.push(fact(
                        function,
                        "FR-ANA-002",
                        id,
                        format!(
                            "allocation {target} has a free of the same target in this function"
                        ),
                        EvidenceTier::Heuristic,
                    ));
                } else {
                    evidence.push(fact(
                        function,
                        "FR-ANA-002",
                        id,
                        format!("allocation {target} has no free of that target in this function"),
                        EvidenceTier::NeedsHuman,
                    ));
                }
            }
            MemoryOp::Free { id, target } => {
                if !freed_targets.insert(target.as_str()) {
                    evidence.push(fact(
                        function,
                        "FR-ANA-002",
                        id,
                        format!(
                            "free of {target} appears more than once without an intervening allocation to that target"
                        ),
                        EvidenceTier::NeedsHuman,
                    ));
                }
            }
        }
    }
    evidence
}

fn nullability(function: &Function) -> Vec<Evidence> {
    function
        .pointers
        .iter()
        .map(|pointer| match pointer.kind {
            PointerKind::Nullable => fact(
                function,
                "FR-ANA-004",
                &pointer.id,
                format!("pointer {} is marked nullable", pointer.name),
                EvidenceTier::Heuristic,
            ),
            PointerKind::Unknown => fact(
                function,
                "FR-ANA-004",
                &pointer.id,
                format!(
                    "pointer {} has unknown nullability; it stays a raw pointer",
                    pointer.name
                ),
                EvidenceTier::NeedsHuman,
            ),
        })
        .collect()
}

fn buffer_length(function: &Function) -> Vec<Evidence> {
    function
        .pointers
        .iter()
        .map(|pointer| match &pointer.length_param {
            Some(length) => fact(
                function,
                "FR-ANA-005",
                &pointer.id,
                format!(
                    "pointer {} is paired with length parameter {length}",
                    pointer.name
                ),
                EvidenceTier::Heuristic,
            ),
            None => fact(
                function,
                "FR-ANA-005",
                &pointer.id,
                format!(
                    "pointer {} has no length parameter; slice pairing is unproven",
                    pointer.name
                ),
                EvidenceTier::NeedsHuman,
            ),
        })
        .collect()
}

fn arithmetic_gap(function: &Function) -> Evidence {
    fact(
        function,
        "FR-ANA-011",
        "arith",
        "IR schema 1.0.0 has no arithmetic-site nodes, so no site is classified".to_string(),
        EvidenceTier::NeedsHuman,
    )
}

fn fact(
    function: &Function,
    requirement: &str,
    local: &str,
    summary: String,
    tier: EvidenceTier,
) -> Evidence {
    Evidence {
        id: format!("{}:{requirement}:{local}", function.id),
        requirement: requirement.to_string(),
        function_id: function.id.clone(),
        summary,
        tier,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxidise_ir::{
        AllocShape, BasicBlock, Function, IrBundle, MemoryOp, PointerFact, PointerKind,
        SourceLocation, TranslationUnit, seal,
    };

    fn function(memory_ops: Vec<MemoryOp>, pointers: Vec<PointerFact>) -> Function {
        Function {
            id: "fn-demo".to_string(),
            name: "demo".to_string(),
            location: SourceLocation {
                file: "demo.c".to_string(),
                line: 1,
                column: 1,
            },
            parameters: vec![],
            return_type: "int".to_string(),
            blocks: vec![BasicBlock {
                id: "b0".to_string(),
                successors: vec![],
            }],
            macro_chain: vec![],
            memory_ops,
            pointers,
            lifts: vec![],
            unsafe_blocks: vec![],
            source_facts: None,
        }
    }

    fn pointer(kind: PointerKind, length: Option<&str>) -> PointerFact {
        PointerFact {
            id: "p0".to_string(),
            name: "p".to_string(),
            kind,
            length_param: length.map(str::to_string),
        }
    }

    #[test]
    fn a_leak_and_a_double_free_are_reported() {
        let leak = function(
            vec![MemoryOp::Alloc {
                id: "a1".to_string(),
                target: "p".to_string(),
                shape: AllocShape::Object,
                freed: false,
            }],
            vec![pointer(PointerKind::Unknown, None)],
        );
        let leak_facts = analyse_function(&leak);
        assert!(leak_facts.iter().any(|item| {
            item.requirement == "FR-ANA-002"
                && item.summary.contains("no free")
                && item.tier == EvidenceTier::NeedsHuman
        }));

        let twice = function(
            vec![
                MemoryOp::Free {
                    id: "f1".to_string(),
                    target: "p".to_string(),
                },
                MemoryOp::Free {
                    id: "f2".to_string(),
                    target: "p".to_string(),
                },
            ],
            vec![],
        );
        let free_facts = analyse_function(&twice);
        assert!(
            free_facts
                .iter()
                .any(|item| item.summary.contains("more than once"))
        );
    }

    #[test]
    fn labelled_allocation_fixtures_match_review_candidates() {
        let mut true_positive = 0;
        let mut false_positive = 0;
        let mut false_negative = 0;
        let mut true_negative = 0;
        for line in include_str!("../../../tests/fixtures/m14_alloc_free.txt").lines() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (name, events) = line.split_once(' ').unwrap();
            let mut labels = Vec::new();
            let operations = events
                .split_whitespace()
                .enumerate()
                .map(|(index, event)| {
                    let [kind, target, label] = event.split(':').collect::<Vec<_>>()[..] else {
                        panic!("invalid fixture event: {event}");
                    };
                    assert!(matches!(label, "-" | "leak" | "repeat" | "unknown"));
                    labels.push(label);
                    let id = index.to_string();
                    let target = target.to_string();
                    match kind {
                        "alloc" | "paired" => MemoryOp::Alloc {
                            id,
                            target,
                            shape: AllocShape::Object,
                            freed: kind == "paired",
                        },
                        "free" => MemoryOp::Free { id, target },
                        _ => panic!("unknown operation: {event}"),
                    }
                })
                .collect();
            let evidence = alloc_free(&function(operations, vec![]));
            for (index, expected) in labels.into_iter().enumerate() {
                let observed = evidence
                    .iter()
                    .find(|fact| fact.id == format!("fn-demo:FR-ANA-002:{index}"))
                    .map_or("-", |fact| {
                        if fact.summary.contains("no resolved target") {
                            "unknown"
                        } else if fact.summary.contains("no free") {
                            "leak"
                        } else if fact.summary.contains("more than once") {
                            "repeat"
                        } else {
                            "-"
                        }
                    });
                if expected == "unknown" || observed == "unknown" {
                    assert_eq!(observed, expected, "{name} event {index}");
                    continue;
                }
                match (expected, observed) {
                    ("-", "-") => true_negative += 1,
                    ("-", _) => false_positive += 1,
                    (_, "-") => false_negative += 1,
                    (expected, observed) if expected == observed => true_positive += 1,
                    _ => {
                        false_positive += 1;
                        false_negative += 1;
                    }
                }
            }
        }
        eprintln!(
            "Straight-line IR fixture counts: TP={true_positive}, FP={false_positive}, FN={false_negative}, TN={true_negative}"
        );
        assert!(true_positive > 0 && true_negative > 0);
        assert_eq!((false_positive, false_negative), (0, 0));
    }

    #[test]
    fn unknown_nullability_is_not_upgraded() {
        let function = function(vec![], vec![pointer(PointerKind::Unknown, None)]);
        let facts = analyse_function(&function);
        let nullability = facts
            .iter()
            .find(|item| item.requirement == "FR-ANA-004")
            .unwrap();
        assert_eq!(nullability.tier, EvidenceTier::NeedsHuman);
        assert!(nullability.summary.contains("raw pointer"));
        assert!(!nullability.summary.contains("Option"));
    }

    #[test]
    fn a_named_length_is_paired_and_a_missing_length_stays_unproven() {
        let paired = function(vec![], vec![pointer(PointerKind::Unknown, Some("n"))]);
        let paired_fact = analyse_function(&paired)
            .into_iter()
            .find(|item| item.requirement == "FR-ANA-005")
            .unwrap();
        assert_eq!(paired_fact.tier, EvidenceTier::Heuristic);
        assert!(paired_fact.summary.contains("length parameter n"));

        let unpaired = function(vec![], vec![pointer(PointerKind::Unknown, None)]);
        let unpaired_fact = analyse_function(&unpaired)
            .into_iter()
            .find(|item| item.requirement == "FR-ANA-005")
            .unwrap();
        assert_eq!(unpaired_fact.tier, EvidenceTier::NeedsHuman);
    }

    #[test]
    fn arithmetic_stays_unclassified_and_a_failed_unit_is_skipped() {
        let parsed = seal(TranslationUnit {
            id: "tu-ok".to_string(),
            path: "ok.c".to_string(),
            failure: None,
            functions: vec![function(vec![], vec![pointer(PointerKind::Nullable, None)])],
            structs: vec![],
            includes: vec![],
            gnu_flags: vec![],
            macro_chain_missing: false,
            content_hash: String::new(),
        })
        .unwrap();
        let mut failed = parsed.clone();
        failed.id = "tu-bad".to_string();
        failed.failure = Some("shim exited 1".to_string());
        let report = analyse_bundle(&IrBundle::new(vec![parsed, failed])).unwrap();
        assert_eq!(report.skipped_failed_units, vec!["tu-bad".to_string()]);
        assert!(report.evidence.iter().any(|item| {
            item.requirement == "FR-ANA-011" && item.tier == EvidenceTier::NeedsHuman
        }));
        assert!(
            report
                .evidence
                .iter()
                .any(|item| item.requirement == "FR-ANA-004" && item.summary.contains("nullable"))
        );
    }
}
