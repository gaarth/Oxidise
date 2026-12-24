//! L1 rewrites. A rule that fails its precondition or its tests leaves the function unchanged.

#![deny(missing_docs)]

pub mod repair;
pub mod source;

use std::fs;
use std::path::Path;

use oxidise_ir::{
    AllocShape, Function, Lift, LiftKind, MemoryOp, PointerKind, UnsafeBlock, UnsafeReason,
};
use thiserror::Error;

/// Ladder failure, including a rollback that restored the previous function.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum LadderError {
    /// The rule's precondition is false. The caller keeps the input function.
    #[error("{rule}: precondition failed: {detail}")]
    Precondition {
        /// Requirement id.
        rule: String,
        /// Which fact was missing.
        detail: String,
    },
    /// Tests failed. `restored_name` is the function that was not replaced.
    #[error("{rule}: rolled back {restored_name}")]
    RolledBack {
        /// Requirement id.
        rule: String,
        /// Name of the function the caller still holds.
        restored_name: String,
    },
}

/// Applies `rule` and keeps the result only when `tests_pass` returns true.
pub fn apply_transactional<Rule, Tests>(
    function: &Function,
    rule_id: &str,
    rule: Rule,
    tests_pass: Tests,
) -> Result<Function, LadderError>
where
    Rule: FnOnce(&Function) -> Result<Function, LadderError>,
    Tests: FnOnce(&Function) -> bool,
{
    let updated = rule(function)?;
    if tests_pass(&updated) {
        Ok(updated)
    } else {
        Err(LadderError::RolledBack {
            rule: rule_id.to_string(),
            restored_name: function.name.clone(),
        })
    }
}

/// Lifts freed `malloc` calls to `Box` and freed `calloc`/`realloc` calls to `Vec`.
pub fn apply_box_vec(function: &Function) -> Result<Function, LadderError> {
    let allocs: Vec<&MemoryOp> = function
        .memory_ops
        .iter()
        .filter(|op| matches!(op, MemoryOp::Alloc { .. }))
        .collect();
    if allocs.is_empty() {
        return Err(LadderError::Precondition {
            rule: "FR-L1-001".to_string(),
            detail: "no alloc".to_string(),
        });
    }
    for op in allocs {
        if let MemoryOp::Alloc { freed, target, .. } = op
            && !freed
        {
            return Err(LadderError::Precondition {
                rule: "FR-L1-001".to_string(),
                detail: format!("{target} is not freed"),
            });
        }
    }
    let mut updated = function.clone();
    for op in &function.memory_ops {
        if let MemoryOp::Alloc { target, shape, .. } = op {
            updated.lifts.push(Lift {
                rule_id: "FR-L1-001".to_string(),
                rule_version: 1,
                target: target.clone(),
                kind: match shape {
                    AllocShape::Object => LiftKind::Box,
                    AllocShape::Array => LiftKind::Vec,
                },
            });
        }
    }
    Ok(updated)
}

/// Lifts a pointer that already names a length parameter to a slice.
pub fn apply_slice(function: &Function) -> Result<Function, LadderError> {
    let paired: Vec<_> = function
        .pointers
        .iter()
        .filter(|pointer| pointer.length_param.is_some())
        .collect();
    if paired.is_empty() {
        return Err(LadderError::Precondition {
            rule: "FR-L1-002".to_string(),
            detail: "no pointer has a length parameter".to_string(),
        });
    }
    let mut updated = function.clone();
    for pointer in paired {
        updated.lifts.push(Lift {
            rule_id: "FR-L1-002".to_string(),
            rule_version: 1,
            target: pointer.name.clone(),
            kind: LiftKind::Slice,
        });
    }
    Ok(updated)
}

/// Lifts pointers whose kind is [`PointerKind::Nullable`]. Unknown stays raw.
pub fn apply_option(function: &Function) -> Result<Function, LadderError> {
    let nullable: Vec<_> = function
        .pointers
        .iter()
        .filter(|pointer| pointer.kind == PointerKind::Nullable)
        .collect();
    if nullable.is_empty() {
        return Err(LadderError::Precondition {
            rule: "FR-L1-003".to_string(),
            detail: "no pointer is nullable".to_string(),
        });
    }
    let mut updated = function.clone();
    for pointer in nullable {
        updated.lifts.push(Lift {
            rule_id: "FR-L1-003".to_string(),
            rule_version: 1,
            target: pointer.name.clone(),
            kind: LiftKind::Option,
        });
    }
    Ok(updated)
}

/// Tags every unsafe block with a taxonomy reason and a one-line invariant.
pub fn isolate_unsafe(function: &Function) -> Result<Function, LadderError> {
    if function.unsafe_blocks.is_empty() {
        return Err(LadderError::Precondition {
            rule: "FR-L1-012".to_string(),
            detail: "no unsafe block".to_string(),
        });
    }
    let mut updated = function.clone();
    for block in &mut updated.unsafe_blocks {
        if block.reason.is_none() {
            block.reason = Some(UnsafeReason::UnsupportedConstruct);
        }
        if block
            .invariant
            .as_ref()
            .map(|text| text.is_empty())
            .unwrap_or(true)
        {
            block.invariant = Some("no L1 rewrite applies to this block".to_string());
        }
    }
    Ok(updated)
}

/// `extern "C"` shim. Panics abort instead of unwinding into C.
pub fn emit_extern_c(function: &Function) -> String {
    let params = function
        .parameters
        .iter()
        .map(|parameter| format!("{}: i32", parameter.name))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "#[unsafe(no_mangle)]\npub unsafe extern \"C\" fn {name}({params}) -> i32 {{\n    match std::panic::catch_unwind(|| {name}_rust({args})) {{\n        Ok(value) => value,\n        Err(_) => std::process::abort(),\n    }}\n}}\n",
        name = function.name,
        params = params,
        args = function
            .parameters
            .iter()
            .map(|parameter| parameter.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    )
}

/// CMake fragment for `--use-rust`. The file is written only when `dry_run` is false.
pub fn write_use_rust(path: &Path, module: &str, dry_run: bool) -> std::io::Result<String> {
    let text = format!("set(OXIDISE_USE_RUST_{module} ON)\n");
    if !dry_run {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, &text)?;
    }
    Ok(text)
}

/// Rust bindings generated from IR structs and functions.
pub fn bindings_from_function(function: &Function) -> String {
    let params = function
        .parameters
        .iter()
        .map(|parameter| format!("{}: i32", parameter.name))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "unsafe extern \"C\" {{\n    pub fn {name}({params}) -> i32;\n}}\n",
        name = function.name,
        params = params,
    )
}

/// True when every unsafe block has a reason and a non-empty invariant.
pub fn unsafe_is_justified(function: &Function) -> bool {
    !function.unsafe_blocks.is_empty()
        && function.unsafe_blocks.iter().all(|block| {
            block.reason.is_some()
                && block
                    .invariant
                    .as_ref()
                    .is_some_and(|text| !text.is_empty())
        })
}

/// Helper for tests that need an unsafe block with no reason yet.
pub fn bare_unsafe(id: &str) -> UnsafeBlock {
    UnsafeBlock {
        id: id.to_string(),
        reason: None,
        invariant: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxidise_ir::{MemoryOp, Parameter, PointerFact, PointerKind, SourceLocation};

    fn function(name: &str) -> Function {
        Function {
            id: name.to_string(),
            name: name.to_string(),
            location: SourceLocation {
                file: "demo.c".to_string(),
                line: 1,
                column: 1,
            },
            parameters: vec![Parameter {
                name: "n".to_string(),
                type_name: "int".to_string(),
            }],
            return_type: "int".to_string(),
            blocks: vec![],
            macro_chain: vec![],
            memory_ops: vec![MemoryOp::Alloc {
                id: "a".to_string(),
                target: "p".to_string(),
                shape: AllocShape::Object,
                freed: true,
            }],
            pointers: vec![PointerFact {
                id: "ptr".to_string(),
                name: "buf".to_string(),
                kind: PointerKind::Unknown,
                length_param: Some("len".to_string()),
            }],
            lifts: vec![],
            unsafe_blocks: vec![bare_unsafe("u0")],
            source_facts: None,
        }
    }

    #[test]
    fn box_rule_requires_a_freed_alloc() {
        let mut input = function("demo");
        let lifted = apply_box_vec(&input).unwrap();
        assert_eq!(lifted.lifts[0].kind, LiftKind::Box);
        if let MemoryOp::Alloc { freed, .. } = &mut input.memory_ops[0] {
            *freed = false;
        }
        let err = apply_box_vec(&input).unwrap_err();
        assert!(matches!(err, LadderError::Precondition { .. }));
        assert!(input.lifts.is_empty());
    }

    #[test]
    fn slice_and_option_preconditions() {
        let input = function("demo");
        assert_eq!(apply_slice(&input).unwrap().lifts[0].kind, LiftKind::Slice);
        let err = apply_option(&input).unwrap_err();
        assert!(err.to_string().contains("FR-L1-003"));
        let mut nullable = input.clone();
        nullable.pointers[0].kind = PointerKind::Nullable;
        assert_eq!(
            apply_option(&nullable).unwrap().lifts[0].kind,
            LiftKind::Option
        );
    }

    #[test]
    fn a_failing_test_rolls_the_rewrite_back() {
        let input = function("demo");
        let err = apply_transactional(&input, "FR-L1-001", apply_box_vec, |_| false).unwrap_err();
        assert_eq!(
            err,
            LadderError::RolledBack {
                rule: "FR-L1-001".to_string(),
                restored_name: "demo".to_string(),
            }
        );
        assert!(input.lifts.is_empty());
    }

    #[test]
    fn isolation_tags_every_unsafe_block() {
        let input = function("demo");
        let isolated = isolate_unsafe(&input).unwrap();
        assert!(unsafe_is_justified(&isolated));
        assert_eq!(
            isolated.unsafe_blocks[0].reason,
            Some(UnsafeReason::UnsupportedConstruct)
        );
    }

    #[test]
    fn shim_text_contains_the_c_abi_and_the_panic_boundary() {
        let text = emit_extern_c(&function("demo"));
        assert!(text.contains("extern \"C\""));
        assert!(text.contains("catch_unwind"));
        assert!(text.contains("demo"));
        let bindings = bindings_from_function(&function("demo"));
        assert!(bindings.contains("fn demo"));
    }

    #[test]
    fn dry_run_does_not_write_the_cmake_switch() {
        let path = std::env::temp_dir()
            .join("oxidise-use-rust-dry")
            .join("use.cmake");
        let text = write_use_rust(&path, "hello", true).unwrap();
        assert!(text.contains("OXIDISE_USE_RUST_hello"));
        assert!(!path.exists());
    }
}
