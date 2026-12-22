//! Shim protocol client. Stdout from the C++ shim is data, never code.

#![deny(missing_docs)]

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use oxidise_ir::{
    AllocShape, BasicBlock, Field, Function, IrBundle, MacroSite, MemoryOp, Parameter, PointerFact,
    PointerKind, SourceFact, SourceLocation, StructItem, TranslationUnit, id::stable_id, seal,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Protocol version the shim prints for `--protocol-version`.
pub const PROTOCOL_VERSION: &str = "1";

/// A frontend failure. A shim crash or timeout is one of these, not a hang.
#[derive(Debug, Error)]
pub enum FrontendError {
    /// The shim process could not be started.
    #[error("FR-FE-001: failed to start shim `{program}`: {detail}")]
    Spawn {
        /// Program path.
        program: String,
        /// OS error text.
        detail: String,
    },
    /// The shim exited non-zero. The project run records this and continues.
    #[error("FR-FE-001: shim exited with status {code}")]
    ShimStatus {
        /// Process status code, or -1 when the status had no code.
        code: i32,
    },
    /// The shim exceeded its wall clock and was killed.
    #[error("FR-FE-001: shim killed after {millis}ms")]
    ShimKilled {
        /// Timeout that fired.
        millis: u128,
    },
    /// Stdout was not protocol v1 JSON.
    #[error("FR-FE-001: shim stdout is not protocol 1: {detail}")]
    Protocol {
        /// Parse or version error.
        detail: String,
    },
}

/// How to start one shim process for one translation unit.
#[derive(Debug, Clone)]
pub struct ShimCommand {
    /// Executable path.
    pub program: String,
    /// Arguments. The client does not execute strings found in stdout.
    pub args: Vec<String>,
    /// Wall clock. When it fires the process is killed.
    pub timeout: Duration,
}

/// Document the shim writes to stdout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShimOutput {
    /// Must be [`PROTOCOL_VERSION`].
    pub protocol_version: String,
    /// Units from this process. v1 runs one TU per process.
    pub units: Vec<ShimUnit>,
}

/// One TU in the shim protocol, before stable ids are assigned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShimUnit {
    /// Source path.
    pub path: String,
    /// Parse or crash text. `None` when the TU produced items.
    pub failure: Option<String>,
    /// Include file names.
    pub includes: Vec<String>,
    /// GNU tokens that were flagged.
    pub gnu_flags: Vec<String>,
    /// Functions.
    pub functions: Vec<ShimFunction>,
    /// Structs.
    pub structs: Vec<ShimStruct>,
}

/// A function in protocol JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShimFunction {
    /// C name.
    pub name: String,
    /// Declarator location.
    pub location: SourceLocation,
    /// Parameters.
    pub parameters: Vec<Parameter>,
    /// Return type spelling.
    pub return_type: String,
    /// CFG blocks.
    pub blocks: Vec<BasicBlock>,
    /// Expansion chain. Empty when there is no macro, or when Clang did not provide one.
    pub macro_chain: Vec<MacroSite>,
    /// True when the declarator is a macro expansion.
    pub expanded: bool,
    /// Direct calls the body made.
    pub calls: Vec<ShimCall>,
    /// Pointer parameters and locals.
    pub pointers: Vec<ShimPointer>,
    /// Located observations. Missing when using a legacy shim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_facts: Option<Vec<SourceFact>>,
}

/// A struct in protocol JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShimStruct {
    /// Tag name.
    pub name: String,
    /// Tag location.
    pub location: SourceLocation,
    /// Fields.
    pub fields: Vec<Field>,
}

/// A direct call recorded by the shim.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShimCall {
    /// Callee identifier.
    pub callee: String,
    /// Bound variable, when the AST shows one.
    pub target: String,
}

/// A pointer the shim saw. Length pairing is name-based and may be absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShimPointer {
    /// Pointer name.
    pub name: String,
    /// Parameter that looks like this pointer's length.
    pub length_param: Option<String>,
}

/// Parses shim stdout and rejects any protocol version other than v1.
pub fn parse_protocol(bytes: &[u8]) -> Result<ShimOutput, FrontendError> {
    let output: ShimOutput =
        serde_json::from_slice(bytes).map_err(|err| FrontendError::Protocol {
            detail: err.to_string(),
        })?;
    if output.protocol_version != PROTOCOL_VERSION {
        return Err(FrontendError::Protocol {
            detail: format!(
                "version {} is not {PROTOCOL_VERSION}",
                output.protocol_version
            ),
        });
    }
    Ok(output)
}

/// Runs the shim. A non-zero status or a timeout becomes [`FrontendError`] and returns.
pub fn run_shim(command: &ShimCommand) -> Result<ShimOutput, FrontendError> {
    let mut child = Command::new(&command.program)
        .args(&command.args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| FrontendError::Spawn {
            program: command.program.clone(),
            detail: err.to_string(),
        })?;
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > command.timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(FrontendError::ShimKilled {
                    millis: command.timeout.as_millis(),
                });
            }
            Ok(None) => thread::sleep(Duration::from_millis(20)),
            Err(err) => {
                return Err(FrontendError::Spawn {
                    program: command.program.clone(),
                    detail: err.to_string(),
                });
            }
        }
    };
    if !status.success() {
        return Err(FrontendError::ShimStatus {
            code: status.code().unwrap_or(-1),
        });
    }
    let mut stdout = Vec::new();
    let mut reader = child.stdout.take().ok_or_else(|| FrontendError::Protocol {
        detail: "shim stdout was not captured".to_string(),
    })?;
    reader
        .read_to_end(&mut stdout)
        .map_err(|err| FrontendError::Protocol {
            detail: err.to_string(),
        })?;
    parse_protocol(&stdout)
}

/// Converts protocol JSON into schema 1.0.0 IR. Ids come from [`stable_id`].
pub fn to_bundle(output: &ShimOutput) -> Result<IrBundle, FrontendError> {
    let mut units = Vec::with_capacity(output.units.len());
    for unit in &output.units {
        units.push(
            seal(convert_unit(unit)).map_err(|err| FrontendError::Protocol {
                detail: err.to_string(),
            })?,
        );
    }
    Ok(IrBundle::new(units))
}

/// Keeps one IR unit per shim result, including failures, and does not stop at the first error.
pub fn ingest_results(
    results: Vec<Result<ShimOutput, FrontendError>>,
) -> Result<IrBundle, FrontendError> {
    let mut units = Vec::new();
    for result in results {
        match result {
            Ok(output) => {
                let bundle = to_bundle(&output)?;
                units.extend(bundle.units);
            }
            Err(err) => {
                let path = "unknown".to_string();
                units.push(
                    seal(failed_unit(&path, &err.to_string())).map_err(|seal_err| {
                        FrontendError::Protocol {
                            detail: seal_err.to_string(),
                        }
                    })?,
                );
            }
        }
    }
    Ok(IrBundle::new(units))
}

fn failed_unit(path: &str, failure: &str) -> TranslationUnit {
    TranslationUnit {
        id: stable_id("tu", path, path, 1, 1),
        path: path.to_string(),
        failure: Some(failure.to_string()),
        functions: vec![],
        structs: vec![],
        includes: vec![],
        gnu_flags: vec![],
        macro_chain_missing: false,
        content_hash: String::new(),
    }
}

fn convert_unit(unit: &ShimUnit) -> TranslationUnit {
    let mut macro_chain_missing = false;
    let functions = unit
        .functions
        .iter()
        .map(|function| {
            if function.expanded && function.macro_chain.is_empty() {
                macro_chain_missing = true;
            }
            convert_function(function)
        })
        .collect();
    let structs = unit
        .structs
        .iter()
        .map(|item| StructItem {
            id: stable_id(
                "struct",
                &item.name,
                &item.location.file,
                item.location.line,
                item.location.column,
            ),
            name: item.name.clone(),
            location: item.location.clone(),
            fields: item.fields.clone(),
        })
        .collect();
    TranslationUnit {
        id: stable_id("tu", &unit.path, &unit.path, 1, 1),
        path: unit.path.clone(),
        failure: unit.failure.clone(),
        functions,
        structs,
        includes: unit.includes.clone(),
        gnu_flags: unit.gnu_flags.clone(),
        macro_chain_missing,
        content_hash: String::new(),
    }
}

fn convert_function(function: &ShimFunction) -> Function {
    let frees: Vec<&str> = function
        .calls
        .iter()
        .filter(|call| call.callee == "free" && !call.target.is_empty())
        .map(|call| call.target.as_str())
        .collect();
    let memory_ops = function
        .calls
        .iter()
        .enumerate()
        .filter_map(|(index, call)| memory_op(function, index, call, &frees))
        .collect();
    let pointers = function
        .pointers
        .iter()
        .map(|pointer| PointerFact {
            id: stable_id(
                "pointer",
                &pointer.name,
                &function.location.file,
                function.location.line,
                function.location.column,
            ),
            name: pointer.name.clone(),
            kind: PointerKind::Unknown,
            length_param: pointer.length_param.clone(),
        })
        .collect();
    Function {
        id: stable_id(
            "function",
            &function.name,
            &function.location.file,
            function.location.line,
            function.location.column,
        ),
        name: function.name.clone(),
        location: function.location.clone(),
        parameters: function.parameters.clone(),
        return_type: function.return_type.clone(),
        blocks: function.blocks.clone(),
        macro_chain: function.macro_chain.clone(),
        memory_ops,
        pointers,
        lifts: vec![],
        unsafe_blocks: vec![],
        source_facts: function.source_facts.clone(),
    }
}

/// The call's index in body order is part of the id, so two calls to the same callee differ.
fn memory_op(
    function: &ShimFunction,
    index: usize,
    call: &ShimCall,
    frees: &[&str],
) -> Option<MemoryOp> {
    let id = stable_id(
        "call",
        &format!("{}#{index}", call.callee),
        &function.location.file,
        function.location.line,
        function.location.column,
    );
    let freed = !call.target.is_empty() && frees.contains(&call.target.as_str());
    match call.callee.as_str() {
        "malloc" => Some(MemoryOp::Alloc {
            id,
            target: call.target.clone(),
            shape: AllocShape::Object,
            freed,
        }),
        "calloc" | "realloc" => Some(MemoryOp::Alloc {
            id,
            target: call.target.clone(),
            shape: AllocShape::Array,
            freed,
        }),
        "free" => Some(MemoryOp::Free {
            id,
            target: call.target.clone(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxidise_ir::{MemoryOp, PointerKind};
    use std::time::Duration;

    fn location() -> SourceLocation {
        SourceLocation {
            file: "menu\u{e9}.c".to_string(),
            line: 2,
            column: 1,
        }
    }

    fn demo_output() -> ShimOutput {
        ShimOutput {
            protocol_version: PROTOCOL_VERSION.to_string(),
            units: vec![ShimUnit {
                path: "menu\u{e9}.c".to_string(),
                failure: None,
                includes: vec!["point.h".to_string()],
                gnu_flags: vec!["__attribute__".to_string()],
                functions: vec![ShimFunction {
                    source_facts: None,
                    name: "demo".to_string(),
                    location: location(),
                    parameters: vec![Parameter {
                        name: "n".to_string(),
                        type_name: "int".to_string(),
                    }],
                    return_type: "int".to_string(),
                    blocks: vec![
                        BasicBlock {
                            id: "b0".to_string(),
                            successors: vec!["b1".to_string(), "b2".to_string()],
                        },
                        BasicBlock {
                            id: "b1".to_string(),
                            successors: vec!["b2".to_string()],
                        },
                    ],
                    macro_chain: vec![MacroSite {
                        name: "INC".to_string(),
                        location: location(),
                    }],
                    expanded: true,
                    calls: vec![
                        ShimCall {
                            callee: "malloc".to_string(),
                            target: "p".to_string(),
                        },
                        ShimCall {
                            callee: "free".to_string(),
                            target: "p".to_string(),
                        },
                    ],
                    pointers: vec![ShimPointer {
                        name: "buf".to_string(),
                        length_param: Some("len".to_string()),
                    }],
                }],
                structs: vec![ShimStruct {
                    name: "point".to_string(),
                    location: location(),
                    fields: vec![Field {
                        name: "x".to_string(),
                        type_name: "int".to_string(),
                    }],
                }],
            }],
        }
    }

    #[test]
    fn protocol_example_keeps_the_branch_and_the_macro() {
        let bundle = to_bundle(&demo_output()).unwrap();
        let function = &bundle.units[0].functions[0];
        assert_eq!(function.blocks.len(), 2);
        assert_eq!(function.macro_chain[0].name, "INC");
        assert!(!bundle.units[0].macro_chain_missing);
        assert_eq!(bundle.units[0].gnu_flags, vec!["__attribute__".to_string()]);
        assert!(matches!(
            &function.memory_ops[0],
            MemoryOp::Alloc { freed: true, target, .. } if target == "p"
        ));
        assert_eq!(function.pointers[0].kind, PointerKind::Unknown);
        assert_eq!(function.pointers[0].length_param.as_deref(), Some("len"));
        let again = to_bundle(&demo_output()).unwrap();
        assert_eq!(
            bundle.units[0].functions[0].id,
            again.units[0].functions[0].id
        );
    }

    #[test]
    fn two_allocations_in_one_function_have_distinct_stable_ids() {
        let mut output = demo_output();
        output.units[0].functions[0].calls.insert(
            1,
            ShimCall {
                callee: "malloc".to_string(),
                target: "q".to_string(),
            },
        );
        let ids = |bundle: &IrBundle| -> Vec<String> {
            bundle.units[0].functions[0]
                .memory_ops
                .iter()
                .map(|op| match op {
                    MemoryOp::Alloc { id, .. } | MemoryOp::Free { id, .. } => id.clone(),
                })
                .collect()
        };
        let first = ids(&to_bundle(&output).unwrap());
        assert_eq!(first.len(), 3);
        assert_ne!(first[0], first[1]);
        assert_eq!(first, ids(&to_bundle(&output).unwrap()));
    }

    #[test]
    fn a_missing_macro_chain_is_flagged() {
        let mut output = demo_output();
        output.units[0].functions[0].macro_chain.clear();
        let bundle = to_bundle(&output).unwrap();
        assert!(bundle.units[0].macro_chain_missing);
        assert!(bundle.units[0].functions[0].macro_chain.is_empty());
    }

    #[test]
    fn a_failing_shim_does_not_drop_the_other_unit() {
        let ok = Ok(demo_output());
        let err = Err(FrontendError::ShimStatus { code: 9 });
        let bundle = ingest_results(vec![ok, err]).unwrap();
        assert_eq!(bundle.units.len(), 2);
        assert!(
            bundle.units[1]
                .failure
                .as_ref()
                .unwrap()
                .contains("status 9")
        );
    }

    #[test]
    fn a_slow_process_is_killed() {
        let command = if cfg!(windows) {
            ShimCommand {
                program: "ping".to_string(),
                args: vec!["-n".to_string(), "8".to_string(), "127.0.0.1".to_string()],
                timeout: Duration::from_millis(400),
            }
        } else {
            ShimCommand {
                program: "sleep".to_string(),
                args: vec!["30".to_string()],
                timeout: Duration::from_millis(400),
            }
        };
        let started = std::time::Instant::now();
        let err = run_shim(&command).unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(matches!(err, FrontendError::ShimKilled { .. }));
    }

    #[test]
    fn protocol_json_rejects_an_unknown_field() {
        let err = parse_protocol(br#"{"protocol_version":"1","units":[],"extra":1}"#).unwrap_err();
        assert!(err.to_string().contains("protocol 1"));
    }
}
