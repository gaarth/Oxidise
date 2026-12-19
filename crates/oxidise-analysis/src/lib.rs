//! Intraprocedural analysis over IR schema 1.0.0. Unknown stays unknown.

#![deny(missing_docs)]

use oxidise_ir::{Function, IrBundle, MemoryOp, PointerKind};
use thiserror::Error;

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

/// Runs alloc/free, nullability, buffer pairing, and the arithmetic-site gap.
pub fn analyse_bundle(bundle: &IrBundle) -> Result<AnalysisReport, AnalysisError> {
    bundle
        .check_version()
        .map_err(|err| AnalysisError::Schema {
            detail: err.to_string(),
        })?;
    let mut evidence = Vec::new();
    let mut skipped_failed_units = Vec::new();
    for unit in &bundle.units {
        if unit.failure.is_some() {
            skipped_failed_units.push(unit.id.clone());
            continue;
        }
        for function in &unit.functions {
            evidence.extend(analyse_function(function));
        }
    }
    Ok(AnalysisReport {
        evidence,
        skipped_failed_units,
    })
}

/// Analyses one function. Every pointer gets a fact. Unknown is a finished annotation.
pub fn analyse_function(function: &Function) -> Vec<Evidence> {
    let mut evidence = Vec::new();
    evidence.extend(alloc_free(function));
    evidence.extend(nullability(function));
    evidence.extend(buffer_length(function));
    evidence.push(arithmetic_gap(function));
    evidence
}

fn alloc_free(function: &Function) -> Vec<Evidence> {
    let mut evidence = Vec::new();
    let mut frees: Vec<&str> = Vec::new();
    for op in &function.memory_ops {
        match op {
            MemoryOp::Alloc {
                id, target, freed, ..
            } => {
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
                if frees.contains(&target.as_str()) {
                    evidence.push(fact(
                        function,
                        "FR-ANA-002",
                        id,
                        format!("free of {target} appears more than once in this function"),
                        EvidenceTier::NeedsHuman,
                    ));
                }
                frees.push(target);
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
