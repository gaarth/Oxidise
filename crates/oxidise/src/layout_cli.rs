use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use oxidise_verify::layout::{
    ExpectedType, FieldLayout, LayoutOutcome, LayoutProbe, LayoutProperty, ProbeTarget, TypeLayout,
    compare_layouts,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    triple: String,
    abi_settings: String,
}

impl Target {
    fn view(&self) -> ProbeTarget<'_> {
        ProbeTarget {
            triple: &self.triple,
            abi_settings: &self.abi_settings,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    id: String,
    fields: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    id: String,
    offset: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Measurement {
    id: String,
    size: usize,
    alignment: usize,
    fields: Vec<Field>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Probe {
    target: Target,
    types: Vec<Measurement>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    target: Target,
    expected: Vec<Expected>,
    c: Probe,
    rust: Probe,
}

fn fields(probe: &Probe) -> Vec<Vec<FieldLayout<'_>>> {
    probe
        .types
        .iter()
        .map(|item| {
            item.fields
                .iter()
                .map(|field| FieldLayout {
                    id: &field.id,
                    offset: field.offset,
                })
                .collect()
        })
        .collect()
}

fn view<'a>(probe: &'a Probe, fields: &'a [Vec<FieldLayout<'a>>]) -> Vec<TypeLayout<'a>> {
    probe
        .types
        .iter()
        .zip(fields)
        .map(|(item, fields)| TypeLayout {
            id: &item.id,
            size: item.size,
            alignment: item.alignment,
            fields,
        })
        .collect()
}

pub(crate) fn run(path: &Path) -> Result<(Value, bool)> {
    let data = serde_json::from_slice(&fs::read(path)?)
        .with_context(|| format!("decoding measured layouts from {}", path.display()))?;
    compare(data)
}

pub(crate) fn compare(data: Value) -> Result<(Value, bool)> {
    let input: Input = serde_json::from_value(data)?;
    let expected_fields: Vec<Vec<&str>> = input
        .expected
        .iter()
        .map(|item| item.fields.iter().map(String::as_str).collect())
        .collect();
    let expected: Vec<_> = input
        .expected
        .iter()
        .zip(&expected_fields)
        .map(|(item, fields)| ExpectedType {
            id: &item.id,
            fields,
        })
        .collect();
    let c_fields = fields(&input.c);
    let rust_fields = fields(&input.rust);
    let c_types = view(&input.c, &c_fields);
    let rust_types = view(&input.rust, &rust_fields);
    Ok(
        match compare_layouts(
            input.target.view(),
            &expected,
            LayoutProbe {
                target: input.c.target.view(),
                types: &c_types,
            },
            LayoutProbe {
                target: input.rust.target.view(),
                types: &rust_types,
            },
        ) {
            LayoutOutcome::NotApplicable => (json!({"outcome": "not_applicable"}), true),
            LayoutOutcome::Agreement { compared_types } => (
                json!({"outcome": "agreement", "compared_types": compared_types}),
                true,
            ),
            LayoutOutcome::Incomplete(gaps) => {
                (json!({"outcome": "incomplete", "gaps": gaps}), false)
            }
            LayoutOutcome::Mismatch {
                compared_types,
                differences,
            } => {
                let differences: Vec<_> = differences
                    .into_iter()
                    .map(|difference| {
                        let (property, field) = match difference.property {
                            LayoutProperty::Size => ("size", None),
                            LayoutProperty::Alignment => ("alignment", None),
                            LayoutProperty::FieldOffset(field) => ("field_offset", Some(field)),
                        };
                        json!({"type": difference.type_id, "property": property, "field": field,
                    "c": difference.c, "rust": difference.rust})
                    })
                    .collect();
                (
                    json!({"outcome": "mismatch", "compared_types": compared_types,
                "differences": differences}),
                    false,
                )
            }
        },
    )
}
