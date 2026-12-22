//! Intermediate representation published as schema 1.0.0.

#![deny(missing_docs)]

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod codec;
pub mod id;

/// Published schema version for [`IrBundle`].
pub const SCHEMA_VERSION: &str = "1.0.0";

/// Failure to read or seal an IR bundle.
#[derive(Debug, Error)]
pub enum IrError {
    /// The bundle names a schema version this crate does not read.
    #[error("FR-IR-001: schema version {found} is not 1.0.0")]
    SchemaVersion {
        /// Version string from the document.
        found: String,
    },
    /// JSON or the length-prefixed form could not be read or written.
    #[error("FR-IR-003: {detail}")]
    Codec {
        /// Codec error text.
        detail: String,
    },
}

/// A project after a frontend run. Failed units stay in [`units`](IrBundle::units).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IrBundle {
    /// Must be [`SCHEMA_VERSION`].
    pub schema_version: String,
    /// One entry per translation unit, including units that failed.
    pub units: Vec<TranslationUnit>,
}

impl IrBundle {
    /// Builds a bundle at [`SCHEMA_VERSION`].
    pub fn new(units: Vec<TranslationUnit>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            units,
        }
    }

    /// Rejects a bundle whose schema version is not 1.0.0.
    pub fn check_version(&self) -> Result<(), IrError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(IrError::SchemaVersion {
                found: self.schema_version.clone(),
            });
        }
        Ok(())
    }
}

/// One translation unit, or the record of its failure.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TranslationUnit {
    /// Stable id of the unit path.
    pub id: String,
    /// Project-relative path. UTF-8.
    pub path: String,
    /// Present when this unit did not produce a body. The rest of the bundle still loads.
    pub failure: Option<String>,
    /// Functions declared in this unit.
    pub functions: Vec<Function>,
    /// Structs declared in this unit.
    pub structs: Vec<StructItem>,
    /// Headers named by include directives.
    pub includes: Vec<String>,
    /// GNU extensions that were flagged and not rewritten.
    pub gnu_flags: Vec<String>,
    /// True when a macro-expanded function has an empty chain.
    pub macro_chain_missing: bool,
    /// BLAKE3 of the canonical JSON of this unit with this field empty.
    pub content_hash: String,
}

/// A function body mapped from C.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    /// Stable id.
    pub id: String,
    /// C identifier.
    pub name: String,
    /// Location of the declarator.
    pub location: SourceLocation,
    /// Parameters in source order.
    pub parameters: Vec<Parameter>,
    /// Spelling of the return type.
    pub return_type: String,
    /// Control-flow graph. Empty when Clang did not build one.
    pub blocks: Vec<BasicBlock>,
    /// Macro expansion chain. Empty when the function is not expanded, or when the chain is unknown.
    pub macro_chain: Vec<MacroSite>,
    /// Allocation and free calls found syntactically in the body.
    pub memory_ops: Vec<MemoryOp>,
    /// One fact per pointer parameter or local. `unknown` is a finished annotation.
    pub pointers: Vec<PointerFact>,
    /// Lifts applied by the ladder. Empty before L1.
    pub lifts: Vec<Lift>,
    /// Residual unsafe sites.
    pub unsafe_blocks: Vec<UnsafeBlock>,
    /// Source evidence emitted by newer frontends. Absent in legacy bundles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_facts: Option<Vec<SourceFact>>,
}

/// An observation in the C AST and its containing control-flow block, when available.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceFact {
    /// Position of the expression.
    pub location: SourceLocation,
    /// CFG block id. Missing when the expression cannot be assigned uniquely.
    pub block: Option<String>,
    /// The observation supplied by the frontend.
    pub observation: Observation,
}

/// A reference to a C declaration, identified by the canonical declarator location and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declaration {
    /// Identifier spelled in the C source.
    pub name: String,
    /// Position of the canonical declarator.
    pub location: SourceLocation,
}

/// Semantics of the promoted result type of an arithmetic expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArithmeticType {
    /// Modulo arithmetic for unsigned integer operators.
    Unsigned,
    /// Signed integer operators can produce undefined behavior.
    Signed,
    /// A non-integer or unresolved type.
    Other,
}

/// Source observations retained for analysis. Absent references are unresolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Observation {
    /// Declaration identity for a pointer parameter.
    Parameter {
        /// Index in the function signature.
        index: usize,
        /// Parameter declaration.
        pointer: Declaration,
    },
    /// An ownership-relevant use whose resulting alias cannot be resolved.
    Escape {
        /// Pointer whose ownership became unknown.
        pointer: Declaration,
    },
    /// A pointer binding changes independently of an allocation call.
    Rebind {
        /// Pointer declaration being assigned.
        pointer: Declaration,
        /// True when the assigned value is explicitly null.
        null: bool,
    },
    /// A direct or indirect call and its pointer arguments.
    Call {
        /// Direct callee, when known.
        callee: Option<String>,
        /// Local binding of an allocation result, when resolved.
        result: Option<Declaration>,
        /// Pointer-valued arguments. An unresolved expression is a null entry.
        pointers: Vec<Option<Declaration>>,
    },
    /// A pointer is compared with null or converted to a condition.
    NullTest {
        /// The compared pointer.
        pointer: Declaration,
        /// True if the expression evaluates to true for a null pointer.
        true_when_null: bool,
        /// Reachable true edge if this condition is a CFG terminator.
        true_edge: Option<String>,
        /// Reachable false edge if this condition is a CFG terminator.
        false_edge: Option<String>,
    },
    /// Indexed pointer access, with a syntactically matching loop bound when available.
    Index {
        /// Indexed pointer or array.
        buffer: Option<Declaration>,
        /// Declaration used for the subscript.
        index: Option<Declaration>,
        /// Declaration used as the exclusive bound of a matching loop.
        length: Option<Declaration>,
    },
    /// An arithmetic expression and its promoted result type.
    Arithmetic {
        /// Source operator spelling.
        operator: String,
        /// Promoted result type spelling.
        type_name: String,
        /// Semantics of the promoted type.
        arithmetic_type: ArithmeticType,
        /// Width in bits for integer results.
        bits: Option<u32>,
    },
}

/// A struct and its fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructItem {
    /// Stable id.
    pub id: String,
    /// Tag name.
    pub name: String,
    /// Location of the tag.
    pub location: SourceLocation,
    /// Fields in source order.
    pub fields: Vec<Field>,
}

/// A file position. Lines and columns are 1-based.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceLocation {
    /// Path that contained the token.
    pub file: String,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub column: u32,
}

/// A function or struct field parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    /// Parameter name. Empty when the C parameter is unnamed.
    pub name: String,
    /// Type spelling from Clang.
    pub type_name: String,
}

/// A struct field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    /// Field name.
    pub name: String,
    /// Type spelling from Clang.
    pub type_name: String,
}

/// One basic block in a function CFG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasicBlock {
    /// Block id unique inside the function.
    pub id: String,
    /// Successor block ids. Unreachable edges are omitted.
    pub successors: Vec<String>,
}

/// One frame of a macro expansion chain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroSite {
    /// Macro name as spelled at the call.
    pub name: String,
    /// Location of that call.
    pub location: SourceLocation,
}

/// A syntactic allocation or free. This is not the points-to analysis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum MemoryOp {
    /// `malloc`, `calloc`, or `realloc`.
    Alloc {
        /// Stable id of the call.
        id: String,
        /// Variable the call is bound to, when the AST shows one.
        target: String,
        /// `object` for `malloc`, `array` for `calloc` and `realloc`.
        shape: AllocShape,
        /// True only when a `free` of the same target appears in the function.
        freed: bool,
    },
    /// A `free` call.
    Free {
        /// Stable id of the call.
        id: String,
        /// Argument name, when it is a declaration reference.
        target: String,
    },
}

/// How an allocation was spelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllocShape {
    /// `malloc`.
    Object,
    /// `calloc` or `realloc`.
    Array,
}

/// Annotation on one pointer. Unknown is allowed and is not a missing field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointerFact {
    /// Stable id.
    pub id: String,
    /// Pointer name.
    pub name: String,
    /// Kind. The frontend writes [`PointerKind::Unknown`].
    pub kind: PointerKind,
    /// Name of a length parameter paired with this pointer, when the names say so.
    pub length_param: Option<String>,
}

/// Pointer kinds the schema stores. Inference of kinds other than the ones listed is out of this crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointerKind {
    /// No proof. L1 must not turn this into a safe reference.
    Unknown,
    /// A null check or an explicit nullable fact. The frontend does not set this.
    Nullable,
}

/// One L1 lift recorded on a function.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lift {
    /// Requirement id of the rule, such as `FR-L1-001`.
    pub rule_id: String,
    /// Rule version. The v1 rules are version 1.
    pub rule_version: u32,
    /// Name of the value the lift rewrote.
    pub target: String,
    /// Replacement kind.
    pub kind: LiftKind,
}

/// Replacement chosen by an L1 rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LiftKind {
    /// Owned single object.
    Box,
    /// Owned array.
    Vec,
    /// Pointer plus length.
    Slice,
    /// Nullable pointer.
    Option,
}

/// A residual unsafe block and its taxonomy tag.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnsafeBlock {
    /// Stable id.
    pub id: String,
    /// Appendix D reason. Absent until L1 isolation runs.
    pub reason: Option<UnsafeReason>,
    /// One sentence a reviewer can check. Required once a reason is set.
    pub invariant: Option<String>,
}

/// Appendix D unsafe reasons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum UnsafeReason {
    /// The block exists so C can call the symbol.
    FfiBoundary,
    /// Address arithmetic remains.
    PointerArithmetic,
    /// A union is used for type punning.
    UnionPunning,
    /// Aliasing was not proved.
    AliasingUnproven,
    /// The value points at its own owner.
    SelfReferential,
    /// Memory-mapped I/O.
    MmioVolatile,
    /// Inline assembly.
    InlineAsm,
    /// A varargs call.
    Varargs,
    /// `setjmp` or `longjmp`.
    SetjmpLongjmp,
    /// Uninitialised memory.
    UninitMemory,
    /// A measured performance exception.
    PerformanceCritical,
    /// No L1 rule applies.
    UnsupportedConstruct,
    /// A reason that needs the invariant text to name it.
    Other,
}

/// Splits a bundle into units that parsed and units that failed.
///
/// A failed unit does not remove its siblings.
pub fn partition(bundle: &IrBundle) -> (Vec<&TranslationUnit>, Vec<&TranslationUnit>) {
    let mut parsed = Vec::new();
    let mut failed = Vec::new();
    for unit in &bundle.units {
        if unit.failure.is_some() {
            failed.push(unit);
        } else {
            parsed.push(unit);
        }
    }
    (parsed, failed)
}

/// Fills [`TranslationUnit::content_hash`] from the other fields.
pub fn seal(mut unit: TranslationUnit) -> Result<TranslationUnit, IrError> {
    unit.content_hash.clear();
    let bytes = serde_json::to_vec(&unit).map_err(|err| IrError::Codec {
        detail: err.to_string(),
    })?;
    unit.content_hash = blake3::hash(&bytes).to_hex().to_string();
    Ok(unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn sample_unit(name: &str, line: u32) -> TranslationUnit {
        let location = SourceLocation {
            file: format!("{name}.c"),
            line,
            column: 1,
        };
        let function = Function {
            id: id::stable_id("function", name, &location.file, line, 1),
            name: name.to_string(),
            location,
            parameters: vec![],
            return_type: "int".to_string(),
            blocks: vec![BasicBlock {
                id: "b0".to_string(),
                successors: vec!["b1".to_string()],
            }],
            macro_chain: vec![],
            memory_ops: vec![],
            pointers: vec![PointerFact {
                id: id::stable_id("pointer", "p", &format!("{name}.c"), line, 1),
                name: "p".to_string(),
                kind: PointerKind::Unknown,
                length_param: None,
            }],
            lifts: vec![],
            unsafe_blocks: vec![],
            source_facts: None,
        };
        seal(TranslationUnit {
            id: id::stable_id("tu", name, &format!("{name}.c"), line, 1),
            path: format!("{name}.c"),
            failure: None,
            functions: vec![function],
            structs: vec![],
            includes: vec![],
            gnu_flags: vec![],
            macro_chain_missing: false,
            content_hash: String::new(),
        })
        .unwrap()
    }

    #[test]
    fn ids_match_across_two_calls() {
        let file = "cafÃƒÆ’Ã‚Â©.c";
        let first = id::stable_id("function", "demo", file, 3, 1);
        let second = id::stable_id("function", "demo", file, 3, 1);
        assert_eq!(first, second);
        assert!(file.is_char_boundary(file.len()));
    }

    #[test]
    fn a_failed_unit_stays_beside_a_parsed_unit() {
        let mut failed = sample_unit("ok", 1);
        failed.failure = Some("shim exited 1".to_string());
        let bundle = IrBundle::new(vec![sample_unit("ok", 1), failed]);
        let (parsed, failures) = partition(&bundle);
        assert_eq!(parsed.len(), 1);
        assert_eq!(failures.len(), 1);
    }

    #[test]
    fn json_and_binary_round_trip() {
        let bundle = IrBundle::new(vec![sample_unit("demo", 4)]);
        let json = codec::to_json(&bundle).unwrap();
        assert_eq!(codec::from_json(&json).unwrap(), bundle);
        let binary = codec::to_binary(&bundle).unwrap();
        assert_eq!(codec::from_binary(&binary).unwrap(), bundle);
    }

    #[test]
    fn unknown_field_and_wrong_version_are_rejected() {
        let extra = br#"{"schema_version":"1.0.0","units":[],"extra":true}"#;
        assert!(codec::from_json(extra).is_err());
        let old = br#"{"schema_version":"0.9.0","units":[]}"#;
        let err = codec::from_json(old).unwrap_err();
        assert!(err.to_string().contains("FR-IR-001"));
    }

    proptest::proptest! {
        #[test]
        fn property_json_round_trip(line in 1u32..40u32) {
            let bundle = IrBundle::new(vec![sample_unit("fn", line)]);
            let bytes = codec::to_json(&bundle).unwrap();
            prop_assert_eq!(codec::from_json(&bytes).unwrap(), bundle);
        }
    }
}
