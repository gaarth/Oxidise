use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use oxidise_report::{Check, CheckStatus};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Execution, Project, check};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    headers: Vec<String>,
    #[serde(default)]
    include_dirs: Vec<String>,
    types: Vec<Item>,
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
    source: Option<oxidise_ir::SourceLocation>,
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
    let mut uncovered = BTreeSet::new();
    for record in bundle.units.iter().flat_map(|unit| &unit.structs) {
        let covered = inventory.types.iter().any(|item| covers(item, record));
        if !covered {
            uncovered.insert(format!(
                "{} at {}:{}",
                record.name, record.location.file, record.location.line
            ));
        }
    }
    let mut ids = BTreeSet::new();
    let mut c = "#include <stddef.h>\n#include <stdio.h>\n".to_owned();
    let mut rust_code = "fn main() {\n".to_owned();
    for header in &inventory.headers {
        let header = project_path(project, Path::new(header))?;
        let path = execution.path(&header);
        ensure!(
            !path.contains(['"', '\\', '\n', '\r']),
            "unsupported ABI header path"
        );
        writeln!(c, "#include \"{path}\"")?;
    }
    c.push_str("int main(void) {\n");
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
            item.rust_type.starts_with("rust::") && item.rust_type.split("::").all(identifier),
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
        let mut fields = BTreeSet::new();
        ensure!(
            item.rust_fields
                .keys()
                .all(|field| item.fields.contains(field)),
            "Rust field aliases must refer to fields included in the inventory"
        );
        for field in &item.fields {
            ensure!(
                identifier(field) && fields.insert(field),
                "invalid or duplicate ABI field ID"
            );
            let rust_field = item.rust_fields.get(field).unwrap_or(field);
            ensure!(identifier(rust_field), "invalid Rust field name");
            writeln!(c, "printf(\"%zu\\n\", offsetof({c_type}, {field}));")?;
            writeln!(
                rust_code,
                "println!(\"{{}}\", {{ let value = std::mem::MaybeUninit::<{rust_type}>::uninit(); let base = value.as_ptr(); /* SAFETY: projecting this field does not read the aligned allocation. */ let field = unsafe {{ std::ptr::addr_of!((*base).{rust_field}) }}; field as usize - base as usize }});"
            )?;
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
    let expected: Vec<_> = inventory
        .types
        .iter()
        .map(|item| json!({"id": item.id, "fields": item.fields}))
        .collect();
    let (mut report, accepted) = crate::layout_cli::compare(json!({
        "target": target, "expected": expected,
        "c": {"target": target, "types": observations(&c_values, &inventory.types)?},
        "rust": {"target": target, "types": observations(&rust_values?, &inventory.types)?},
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
    Ok(check(status, &report.to_string()))
}

fn covers(item: &Item, record: &oxidise_ir::StructItem) -> bool {
    (item.id == record.name
        || (record.name.is_empty() && item.source.as_ref() == Some(&record.location)))
        && item
            .fields
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            == record
                .fields
                .iter()
                .map(|field| field.name.as_str())
                .collect()
}

fn identifier(value: &str) -> bool {
    let mut chars = value.bytes();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn project_path(project: &Project, path: &Path) -> Result<std::path::PathBuf> {
    let path = project.root.join(path).canonicalize()?;
    ensure!(
        path.starts_with(&project.root),
        "ABI probe input must be inside the project"
    );
    Ok(path)
}

fn observations(bytes: &[u8], items: &[Item]) -> Result<Vec<Value>> {
    let mut values = std::str::from_utf8(bytes)?.split_whitespace();
    let mut next = || -> Result<usize> {
        Ok(values
            .next()
            .context("layout observation missing")?
            .parse()?)
    };
    let mut types = Vec::new();
    for item in items {
        let size = next()?;
        let alignment = next()?;
        let mut fields = Vec::new();
        for id in &item.fields {
            fields.push(json!({"id": id, "offset": next()?}));
        }
        types.push(json!({"id": item.id, "size": size, "alignment": alignment, "fields": fields}));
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

    #[test]
    fn anonymous_record_requires_matching_location_and_fields() {
        let item: Item = serde_json::from_value(json!({
            "id": "token", "c_type": "token", "rust_type": "rust::token",
            "fields": ["value"],
            "source": {"file": "token.h", "line": 4, "column": 9}
        }))
        .unwrap();
        let mut record: oxidise_ir::StructItem = serde_json::from_value(json!({
            "id": "record", "name": "",
            "location": {"file": "token.h", "line": 4, "column": 9},
            "fields": [{"name": "value", "type_name": "int"}]
        }))
        .unwrap();
        assert!(covers(&item, &record));
        record.location.line += 1;
        assert!(!covers(&item, &record));
        record.location.line -= 1;
        record.fields[0].name = "other".into();
        assert!(!covers(&item, &record));
    }
}
