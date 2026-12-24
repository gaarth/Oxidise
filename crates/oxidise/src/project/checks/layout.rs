use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use oxidise_report::{Check, CheckStatus};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Execution, Project, check};

const C_PRELUDE: &str = "#include <stddef.h>\n#include <stdio.h>\n#include <string.h>\n\
static size_t oxidise_first_bit(const unsigned char *p, size_t n) { for (size_t i = 0; i < n * 8; i++) if (p[i / 8] >> (i % 8) & 1) return i; return n * 8; }\n\
static size_t oxidise_bit_count(const unsigned char *p, size_t n) { size_t c = 0; for (size_t i = 0; i < n * 8; i++) c += p[i / 8] >> (i % 8) & 1; return c; }\n";

const RUST_PRELUDE: &str = "fn oxidise_bits<T>(value: &T) -> (usize, usize) {\n\
    // SAFETY: UNINIT_MEMORY: the value was zeroed before the setter ran, so every byte is initialised.\n\
    let bytes = unsafe { std::slice::from_raw_parts((value as *const T).cast::<u8>(), std::mem::size_of::<T>()) };\n\
    let bit = |i: usize| bytes[i / 8] >> (i % 8) & 1 == 1;\n\
    ((0..bytes.len() * 8).find(|&i| bit(i)).unwrap_or(bytes.len() * 8), (0..bytes.len() * 8).filter(|&i| bit(i)).count())\n\
}\n";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    headers: Vec<String>,
    #[serde(default)]
    include_dirs: Vec<String>,
    types: Vec<Item>,
    /// Header records C2Rust did not emit, so no Rust layout exists to compare.
    #[serde(default)]
    not_emitted: Vec<oxidise_ir::SourceLocation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    id: String,
    c_type: String,
    rust_type: String,
    fields: Vec<String>,
    #[serde(default)]
    rust_fields: BTreeMap<String, String>,
    #[serde(default)]
    bitfields: Vec<String>,
    #[serde(default)]
    members: Vec<Member>,
    #[serde(default)]
    source: Option<oxidise_ir::SourceLocation>,
}

/// An anonymous record nested in `Item`, reached by a C path and a Rust path.
/// An empty C path is a C11 anonymous member whose fields belong to the parent.
/// `source` names the IR record the member covers; unions have none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    #[serde(default)]
    source: Option<oxidise_ir::SourceLocation>,
    #[serde(default)]
    c_path: String,
    rust_path: String,
    fields: Vec<String>,
    #[serde(default)]
    rust_fields: BTreeMap<String, String>,
}

/// One measured value: an ID, a C statement, and a Rust statement printing it.
struct Probe {
    id: String,
    c: String,
    rust: String,
}

pub(in crate::project) fn measure(
    project: &Project,
    execution: &Execution<'_>,
    rust: &Path,
    bundle: &oxidise_ir::IrBundle,
    file: &Path,
) -> Result<Check> {
    let specification = project_path(project, file)?;
    let inventory: Inventory = serde_json::from_slice(&fs::read(&specification)?)
        .with_context(|| format!("reading ABI inventory {}", specification.display()))?;
    if inventory.types.is_empty() {
        return Ok(check(
            CheckStatus::Incomplete,
            "the ABI inventory has no type observations",
        ));
    }
    let headers = inventory
        .headers
        .iter()
        .map(|header| project_path(project, Path::new(header)))
        .collect::<Result<Vec<_>>>()?;
    let mut uncovered = BTreeSet::new();
    for record in bundle.units.iter().flat_map(|unit| &unit.structs) {
        let visible = headers.contains(&record_path(project, &record.location.file))
            && !inventory.not_emitted.contains(&record.location);
        if visible && !inventory.types.iter().any(|item| covers(item, record)) {
            uncovered.insert(format!(
                "{} at {}:{}",
                record.name, record.location.file, record.location.line
            ));
        }
    }
    let mut ids = BTreeSet::new();
    let mut c = C_PRELUDE.to_owned();
    let mut rust_code = format!("{RUST_PRELUDE}fn main() {{\n");
    for header in &headers {
        let path = execution.path(header);
        ensure!(
            !path.contains(['"', '\\', '\n', '\r']),
            "unsupported ABI header path"
        );
        writeln!(c, "#include \"{path}\"")?;
    }
    c.push_str("int main(void) {\n");
    let mut expected = Vec::new();
    for item in &inventory.types {
        ensure!(
            identifier(&item.id) && ids.insert(&item.id),
            "invalid or duplicate ABI type ID"
        );
        let c_name = item
            .c_type
            .strip_prefix("struct ")
            .or_else(|| item.c_type.strip_prefix("union "))
            .unwrap_or(&item.c_type);
        ensure!(identifier(c_name), "expected a C type identifier");
        ensure!(
            rust_type(&item.rust_type),
            "expected a Rust type path starting with rust::"
        );
        let c_type = &item.c_type;
        let rust_type = &item.rust_type;
        writeln!(
            c,
            "printf(\"%zu %zu\\n\", sizeof({c_type}), _Alignof({c_type}));"
        )?;
        writeln!(
            rust_code,
            "println!(\"{{}} {{}}\", std::mem::size_of::<{rust_type}>(), std::mem::align_of::<{rust_type}>());"
        )?;
        let (offsets, bits) = probes(item)?;
        for probe in &offsets {
            writeln!(c, "{}", probe.c)?;
            writeln!(rust_code, "{}", probe.rust)?;
        }
        expected.push(json!({
            "id": item.id,
            "fields": offsets.iter().map(|probe| &probe.id).collect::<Vec<_>>(),
        }));
        if !bits.is_empty() {
            writeln!(c, "printf(\"%zu 1\\n\", sizeof({c_type}) * 8);")?;
            writeln!(
                rust_code,
                "println!(\"{{}} 1\", std::mem::size_of::<{rust_type}>() * 8);"
            )?;
            for probe in &bits {
                writeln!(c, "{}", probe.c)?;
                writeln!(rust_code, "{}", probe.rust)?;
            }
            expected.push(json!({
                "id": format!("{}__bits", item.id),
                "fields": bits.iter().map(|probe| &probe.id).collect::<Vec<_>>(),
            }));
        }
    }
    c.push_str("return 0;\n}\n");
    rust_code.push_str("}\n");
    let rust_information = execution.checked("rustc", &["-vV".into()], rust)?;
    let triple = std::str::from_utf8(&rust_information)?
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .context("rustc did not report its host target")?;
    let stage = tempfile::Builder::new()
        .prefix("layout")
        .tempdir_in(execution.stage)?;
    super::super::prepare_container_access(stage.path())?;
    let source = stage.path().join("layout.c");
    let binary = stage.path().join("probe");
    fs::write(&source, c)?;
    let mut c_args = vec![
        format!("--target={triple}"),
        execution.path(&source),
        "-o".into(),
        execution.path(&binary),
    ];
    for directory in &inventory.include_dirs {
        let directory = project_path(project, Path::new(directory))?;
        c_args.extend(["-I".into(), execution.path(&directory)]);
    }
    execution.checked("clang", &c_args, project.root.as_path())?;
    let c_values = execution.checked(&execution.path(&binary), &[], stage.path())?;

    let examples = rust.join("examples");
    ensure!(
        !examples.exists(),
        "generated crate already contains an examples directory"
    );
    fs::create_dir(&examples)?;
    let probe = examples.join("oxidise_layout.rs");
    let rust_values = (|| {
        fs::write(&probe, rust_code)?;
        execution.checked(
            "cargo",
            &[
                "run".into(),
                "--offline".into(),
                "--quiet".into(),
                "--example".into(),
                "oxidise_layout".into(),
                "--target".into(),
                triple.into(),
            ],
            rust,
        )
    })();
    if probe.is_file() {
        fs::remove_file(&probe)?;
    }
    fs::remove_dir(&examples)?;
    let target = json!({"triple": triple, "abi_settings": "native defaults"});
    let (mut report, accepted) = crate::layout_cli::compare(json!({
        "target": target, "expected": expected,
        "c": {"target": target, "types": observations(&c_values, &expected)?},
        "rust": {"target": target, "types": observations(&rust_values?, &expected)?},
    }))?;
    let status = if accepted && uncovered.is_empty() {
        CheckStatus::Pass
    } else if accepted || report["outcome"] == "incomplete" {
        CheckStatus::Incomplete
    } else {
        CheckStatus::Fail
    };
    if !uncovered.is_empty() {
        report["uncovered"] = json!(uncovered);
    }
    if !inventory.not_emitted.is_empty() {
        report["not_emitted"] = json!(inventory.not_emitted.len());
    }
    Ok(check(status, &report.to_string()))
}

/// Byte offsets for the type, then bit positions and widths for its bitfields.
/// Bit values are reported as a companion type sized in bits so they validate as offsets.
fn probes(item: &Item) -> Result<(Vec<Probe>, Vec<Probe>)> {
    let (c_type, rust_type) = (&item.c_type, &item.rust_type);
    let offset = |id: String, c_path: &str, rust_path: &str| -> Result<Probe> {
        ensure!(
            place(c_path) && place(rust_path),
            "invalid ABI field path {c_path}"
        );
        Ok(Probe {
            id,
            c: format!("printf(\"%zu\\n\", offsetof({c_type}, {c_path}));"),
            rust: format!(
                "println!(\"{{}}\", {{ let value = std::mem::MaybeUninit::<{rust_type}>::uninit(); let base = value.as_ptr(); /* SAFETY: projecting this field does not read the aligned allocation. */ let field = unsafe {{ std::ptr::addr_of!((*base).{rust_path}) }}; field as usize - base as usize }});"
            ),
        })
    };
    let mut probes = Vec::new();
    let mut bits = Vec::new();
    ensure!(
        item.rust_fields
            .keys()
            .all(|field| item.fields.contains(field) || item.bitfields.contains(field)),
        "Rust field aliases must refer to fields included in the inventory"
    );
    for field in &item.fields {
        ensure!(identifier(field), "invalid ABI field ID");
        let rust_field = item.rust_fields.get(field).unwrap_or(field);
        probes.push(offset(field.clone(), field, rust_field)?);
    }
    for member in &item.members {
        ensure!(
            member
                .rust_fields
                .keys()
                .all(|field| member.fields.contains(field)),
            "Rust field aliases must refer to fields included in the member"
        );
        for field in &member.fields {
            ensure!(identifier(field), "invalid ABI field ID");
            let rust_field = member.rust_fields.get(field).unwrap_or(field);
            let c_path = if member.c_path.is_empty() {
                field.clone()
            } else {
                format!("{}.{field}", member.c_path)
            };
            let rust_path = format!("{}.{rust_field}", member.rust_path);
            let id = if member.c_path.is_empty() {
                field.clone()
            } else {
                c_path.clone()
            };
            probes.push(offset(id, &c_path, &rust_path)?);
        }
    }
    for field in &item.bitfields {
        ensure!(identifier(field), "invalid ABI bitfield ID");
        let setter = format!("set_{}", item.rust_fields.get(field).unwrap_or(field));
        for (suffix, value, index, rust_value) in [
            ("bit", "1", "first_bit", "1"),
            ("width", "~0", "bit_count", "!0"),
        ] {
            bits.push(Probe {
                id: format!("{field}@{suffix}"),
                c: format!(
                    "{{ {c_type} v; memset(&v, 0, sizeof v); v.{field} = {value}; printf(\"%zu\\n\", oxidise_{index}((const unsigned char *)&v, sizeof v)); }}"
                ),
                rust: format!(
                    "{{ /* SAFETY: UNINIT_MEMORY: an all-zero record is valid for C2Rust's plain-data bitfield storage. */ let mut v: {rust_type} = unsafe {{ std::mem::zeroed() }}; v.{setter}({rust_value}); let (bit, width) = oxidise_bits(&v); println!(\"{{}}\", if \"{suffix}\" == \"bit\" {{ bit }} else {{ width }}); }}"
                ),
            });
        }
    }
    let mut seen = BTreeSet::new();
    for probe in probes.iter().chain(&bits) {
        ensure!(
            seen.insert(&probe.id),
            "duplicate ABI field ID {}",
            probe.id
        );
    }
    Ok((probes, bits))
}

fn covers(item: &Item, record: &oxidise_ir::StructItem) -> bool {
    let named = |names: BTreeSet<&str>| {
        record
            .fields
            .iter()
            .filter(|field| !field.name.is_empty())
            .all(|field| names.contains(field.name.as_str()))
    };
    let top = (item.id == record.name
        || (record.name.is_empty() && item.source.as_ref() == Some(&record.location)))
        && named(
            item.fields
                .iter()
                .chain(&item.bitfields)
                .chain(
                    item.members
                        .iter()
                        .filter(|member| member.c_path.is_empty())
                        .flat_map(|member| &member.fields),
                )
                .map(String::as_str)
                .chain(item.members.iter().filter_map(|member| {
                    member
                        .c_path
                        .split(['.', '['])
                        .next()
                        .filter(|head| !head.is_empty())
                }))
                .collect(),
        );
    top || item.members.iter().any(|member| {
        record.name.is_empty()
            && member.source.as_ref() == Some(&record.location)
            && named(member.fields.iter().map(String::as_str).collect())
    })
}

fn identifier(value: &str) -> bool {
    let mut chars = value.bytes();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// A field path such as `a`, `u.b`, or `items[0].len`.
fn place(value: &str) -> bool {
    value.split('.').all(|segment| {
        let (name, index) = segment.split_once('[').unwrap_or((segment, ""));
        identifier(name)
            && (index.is_empty()
                || index.strip_suffix(']').is_some_and(|digits| {
                    !digits.is_empty() && digits.bytes().all(|c| c.is_ascii_digit())
                }))
    })
}

/// `rust::a::B`, optionally followed by lifetime arguments such as `<'static>`.
fn rust_type(value: &str) -> bool {
    let (path, generics) = value.split_once('<').unwrap_or((value, ""));
    let lifetimes = generics.is_empty()
        || generics.strip_suffix('>').is_some_and(|list| {
            list.split(',')
                .all(|lifetime| lifetime.trim().strip_prefix('\'').is_some_and(identifier))
        });
    path.starts_with("rust::") && path.split("::").all(identifier) && lifetimes
}

fn record_path(project: &Project, file: &str) -> PathBuf {
    let path = project.root.join(file);
    path.canonicalize().unwrap_or(path)
}

fn project_path(project: &Project, path: &Path) -> Result<PathBuf> {
    let path = project.root.join(path).canonicalize()?;
    ensure!(
        path.starts_with(&project.root),
        "ABI probe input must be inside the project"
    );
    Ok(path)
}

fn observations(bytes: &[u8], expected: &[Value]) -> Result<Vec<Value>> {
    let mut values = std::str::from_utf8(bytes)?.split_whitespace();
    let mut next = || -> Result<usize> {
        Ok(values
            .next()
            .context("layout observation missing")?
            .parse()?)
    };
    let mut types = Vec::new();
    for item in expected {
        let size = next()?;
        let alignment = next()?;
        let mut fields = Vec::new();
        for id in item["fields"].as_array().into_iter().flatten() {
            fields.push(json!({"id": id, "offset": next()?}));
        }
        types.push(
            json!({"id": item["id"], "size": size, "alignment": alignment, "fields": fields}),
        );
    }
    ensure!(
        values.next().is_none(),
        "unexpected extra layout observations"
    );
    Ok(types)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &str, line: u32, fields: &[&str]) -> oxidise_ir::StructItem {
        serde_json::from_value(json!({
            "id": "record", "name": name,
            "location": {"file": "token.h", "line": line, "column": 9},
            "fields": fields.iter().map(|name| json!({"name": name, "type_name": "int"})).collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    #[test]
    fn anonymous_record_requires_matching_location_and_fields() {
        let item: Item = serde_json::from_value(json!({
            "id": "token", "c_type": "token", "rust_type": "rust::token",
            "fields": ["value"],
            "source": {"file": "token.h", "line": 4, "column": 9}
        }))
        .unwrap();
        assert!(covers(&item, &record("", 4, &["value"])));
        assert!(!covers(&item, &record("", 5, &["value"])));
        assert!(!covers(&item, &record("", 4, &["other"])));
    }

    #[test]
    fn bitfields_and_anonymous_members_cover_their_records() {
        let item: Item = serde_json::from_value(json!({
            "id": "parser", "c_type": "struct parser", "rust_type": "rust::src::parser::parser",
            "fields": ["nread"],
            "bitfields": ["type", "flags"],
            "rust_fields": {"type": "type_0"},
            "members": [
                {"source": {"file": "token.h", "line": 9, "column": 9}, "rust_path": "c2rust_unnamed", "fields": ["number", "text"]},
                {"source": {"file": "token.h", "line": 12, "column": 9}, "c_path": "spans[0]", "rust_path": "spans[0]", "fields": ["off", "len"]}
            ]
        }))
        .unwrap();
        assert!(covers(
            &item,
            &record("parser", 1, &["nread", "type", "flags", "", "spans"])
        ));
        assert!(covers(&item, &record("", 9, &["number", "text"])));
        assert!(covers(&item, &record("", 12, &["off", "len"])));
        assert!(!covers(&item, &record("", 12, &["off", "missing"])));
        assert!(!covers(&item, &record("parser", 1, &["nread", "unlisted"])));

        let (offsets, bits) = probes(&item).unwrap();
        let ids = |probes: &[Probe]| -> Vec<String> {
            probes.iter().map(|probe| probe.id.clone()).collect()
        };
        assert_eq!(
            ids(&offsets),
            ["nread", "number", "text", "spans[0].off", "spans[0].len"]
        );
        assert_eq!(
            ids(&bits),
            ["type@bit", "type@width", "flags@bit", "flags@width"]
        );
        assert!(offsets[1].c.contains("offsetof(struct parser, number)"));
        assert!(offsets[1].rust.contains("(*base).c2rust_unnamed.number"));
        assert!(offsets[3].rust.contains("(*base).spans[0].off"));
        assert!(bits[0].rust.contains("v.set_type_0(1)"));
        assert!(bits[1].c.contains("v.type = ~0"));
    }

    #[test]
    fn members_may_share_field_names_under_different_paths() {
        let item: Item = serde_json::from_value(json!({
            "id": "token", "c_type": "token", "rust_type": "rust::token",
            "fields": ["data"],
            "members": [
                {"c_path": "data.alias", "rust_path": "data.alias", "fields": ["value"]},
                {"c_path": "data.anchor", "rust_path": "data.anchor", "fields": ["value"]}
            ]
        }))
        .unwrap();
        let (offsets, _) = probes(&item).unwrap();
        assert_eq!(offsets.len(), 3);
    }

    #[test]
    fn lifetime_rust_types_and_paths_are_validated() {
        assert!(rust_type("rust::src::json::value_s<'static>"));
        assert!(rust_type("rust::src::json::value_s<'a, 'b>"));
        assert!(!rust_type("rust::src::json::value_s<T>"));
        assert!(!rust_type("crate::value"));
        assert!(place("spans[0].off"));
        assert!(!place("spans[].off"));
        assert!(!place("a;b"));
    }
}
