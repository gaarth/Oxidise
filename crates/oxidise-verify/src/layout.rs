//! Comparison of complete layout observations from paired target probes.

use std::collections::{BTreeMap, BTreeSet};

/// Target and ABI settings confirmed by a probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeTarget<'a> {
    /// Target triple supplied by the build configuration.
    pub triple: &'a str,
    /// Identity of the ABI-relevant settings shared by the two probes.
    pub abi_settings: &'a str,
}

/// Expected FFI type with already mapped field identities.
#[derive(Debug, Clone, Copy)]
pub struct ExpectedType<'a> {
    /// Type identity shared by the C and Rust observations.
    pub id: &'a str,
    /// Identities of all fields whose offsets must be measured.
    pub fields: &'a [&'a str],
}

/// One measured field offset from a C or Rust probe.
#[derive(Debug, Clone, Copy)]
pub struct FieldLayout<'a> {
    /// Field identity after mapping the source name.
    pub id: &'a str,
    /// Offset from the start of the type in bytes.
    pub offset: usize,
}

/// Measurements from a single FFI-visible type.
#[derive(Debug, Clone, Copy)]
pub struct TypeLayout<'a> {
    /// Mapped type identity.
    pub id: &'a str,
    /// Measured size in bytes.
    pub size: usize,
    /// Measured alignment in bytes.
    pub alignment: usize,
    /// Measured field offsets, keyed by mapped field identity.
    pub fields: &'a [FieldLayout<'a>],
}

/// Successful observations from one compiled probe.
#[derive(Debug, Clone, Copy)]
pub struct LayoutProbe<'a> {
    /// Actual target and ABI settings recorded for this probe.
    pub target: ProbeTarget<'a>,
    /// Type measurements from the probe.
    pub types: &'a [TypeLayout<'a>],
}

/// Part of the layout that differs.
#[derive(Debug, PartialEq, Eq)]
pub enum LayoutProperty<'a> {
    /// Total size in bytes.
    Size,
    /// Alignment in bytes.
    Alignment,
    /// Offset in bytes of the named field.
    FieldOffset(&'a str),
}

/// Two different measurements of the same property on the same target.
#[derive(Debug, PartialEq, Eq)]
pub struct LayoutDifference<'a> {
    /// Type identity that owns the property.
    pub type_id: &'a str,
    /// Which property differed.
    pub property: LayoutProperty<'a>,
    /// Value reported by the C probe.
    pub c: usize,
    /// Value reported by the Rust probe.
    pub rust: usize,
}

/// Layout comparison result for one complete FFI type inventory.
#[derive(Debug, PartialEq, Eq)]
pub enum LayoutOutcome<'a> {
    /// The caller explicitly listed no FFI-visible types or observations.
    NotApplicable,
    /// All expected types and fields were measured and agree.
    Agreement {
        /// Number of compared types.
        compared_types: usize,
    },
    /// Measurements covered the inventory, but one or more properties differ.
    Mismatch {
        /// Number of compared types.
        compared_types: usize,
        /// Differences in expected type order, with field offsets in expected field order.
        differences: Vec<LayoutDifference<'a>>,
    },
    /// Target or measurement coverage prevented a valid comparison.
    Incomplete(Vec<String>),
}

/// Compares paired probes after validating target identity and full observation coverage.
pub fn compare_layouts<'a>(
    expected_target: ProbeTarget<'a>,
    expected_types: &'a [ExpectedType<'a>],
    c: LayoutProbe<'a>,
    rust: LayoutProbe<'a>,
) -> LayoutOutcome<'a> {
    if expected_types.is_empty() && c.types.is_empty() && rust.types.is_empty() {
        return LayoutOutcome::NotApplicable;
    }

    let mut gaps = Vec::new();
    let c = validate_probe("C", expected_target, expected_types, c, &mut gaps);
    let rust = validate_probe("Rust", expected_target, expected_types, rust, &mut gaps);
    if !gaps.is_empty() {
        return LayoutOutcome::Incomplete(gaps);
    }

    let mut differences = Vec::new();
    for expected in expected_types {
        let Some(c) = c.get(expected.id) else {
            return LayoutOutcome::Incomplete(vec![format!("missing C type {}", expected.id)]);
        };
        let Some(rust) = rust.get(expected.id) else {
            return LayoutOutcome::Incomplete(vec![format!("missing Rust type {}", expected.id)]);
        };
        if let Err(gap) = compare_type(expected, c, rust, &mut differences) {
            return LayoutOutcome::Incomplete(vec![gap]);
        }
    }
    let compared_types = expected_types.len();
    if differences.is_empty() {
        LayoutOutcome::Agreement { compared_types }
    } else {
        LayoutOutcome::Mismatch {
            compared_types,
            differences,
        }
    }
}

struct ValidatedType<'a> {
    size: usize,
    alignment: usize,
    offsets: BTreeMap<&'a str, usize>,
}

fn validate_probe<'a>(
    side: &str,
    target: ProbeTarget<'a>,
    expected: &'a [ExpectedType<'a>],
    probe: LayoutProbe<'a>,
    gaps: &mut Vec<String>,
) -> BTreeMap<&'a str, ValidatedType<'a>> {
    if probe.target != target || target.triple.is_empty() || target.abi_settings.is_empty() {
        gaps.push(format!(
            "{side} target or ABI settings differ from the requested build"
        ));
    }
    check_coverage(
        &format!("{side} types"),
        expected.iter().map(|item| item.id),
        probe.types.iter().map(|item| item.id),
        gaps,
    );
    let by_id: BTreeMap<_, _> = probe.types.iter().map(|item| (item.id, item)).collect();
    expected
        .iter()
        .filter_map(|item| {
            let measurement = by_id.get(item.id)?;
            check_coverage(
                &format!("{side} fields of {}", item.id),
                item.fields.iter().copied(),
                measurement.fields.iter().map(|field| field.id),
                gaps,
            );
            if !measurement.alignment.is_power_of_two()
                || !measurement.size.is_multiple_of(measurement.alignment)
                || measurement
                    .fields
                    .iter()
                    .any(|field| field.offset > measurement.size)
            {
                gaps.push(format!("{side} type {} has invalid layout values", item.id));
            }
            let offsets = measurement
                .fields
                .iter()
                .map(|field| (field.id, field.offset))
                .collect();
            Some((
                item.id,
                ValidatedType {
                    size: measurement.size,
                    alignment: measurement.alignment,
                    offsets,
                },
            ))
        })
        .collect()
}

fn check_coverage<'a>(
    scope: &str,
    expected: impl Iterator<Item = &'a str>,
    measured: impl Iterator<Item = &'a str>,
    gaps: &mut Vec<String>,
) {
    let mut expected_ids = BTreeSet::new();
    let mut measured_ids = BTreeSet::new();
    for id in expected {
        if id.is_empty() || !expected_ids.insert(id) {
            gaps.push(format!(
                "{scope} has an empty or duplicate expected id {id:?}"
            ));
        }
    }
    for id in measured {
        if !measured_ids.insert(id) {
            gaps.push(format!("{scope} measured id {id:?} more than once"));
        }
    }
    for id in expected_ids.difference(&measured_ids) {
        gaps.push(format!("{scope} missing measurement for {id:?}"));
    }
    for id in measured_ids.difference(&expected_ids) {
        gaps.push(format!("{scope} unexpected measurement for {id:?}"));
    }
}

fn compare_type<'a>(
    expected: &ExpectedType<'a>,
    c: &ValidatedType<'a>,
    rust: &ValidatedType<'a>,
    differences: &mut Vec<LayoutDifference<'a>>,
) -> Result<(), String> {
    let mut record = |property, c, rust| {
        if c != rust {
            differences.push(LayoutDifference {
                type_id: expected.id,
                property,
                c,
                rust,
            });
        }
    };
    record(LayoutProperty::Size, c.size, rust.size);
    record(LayoutProperty::Alignment, c.alignment, rust.alignment);
    for &field in expected.fields {
        let Some((&c_offset, &rust_offset)) = c.offsets.get(field).zip(rust.offsets.get(field))
        else {
            return Err(format!("missing paired offset for {}.{field}", expected.id));
        };
        record(LayoutProperty::FieldOffset(field), c_offset, rust_offset);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TARGET: ProbeTarget<'_> = ProbeTarget {
        triple: "x86_64-unknown-linux-gnu",
        abi_settings: "fixture-default-abi",
    };
    const EXPECTED: [ExpectedType<'_>; 1] = [ExpectedType {
        id: "packet",
        fields: &["tag", "value"],
    }];
    const FIELD_LAYOUT: [FieldLayout<'_>; 2] = [
        FieldLayout {
            id: "tag",
            offset: 0,
        },
        FieldLayout {
            id: "value",
            offset: 4,
        },
    ];

    fn packet<'a>(fields: &'a [FieldLayout<'a>]) -> TypeLayout<'a> {
        TypeLayout {
            id: "packet",
            size: 8,
            alignment: 4,
            fields,
        }
    }

    fn probe<'a>(types: &'a [TypeLayout<'a>]) -> LayoutProbe<'a> {
        LayoutProbe {
            target: TARGET,
            types,
        }
    }

    #[test]
    fn equivalent_layout_agrees_and_same_size_alignment_with_moved_offsets_does_not() {
        let c = [packet(&FIELD_LAYOUT)];
        let equivalent = [packet(&[FIELD_LAYOUT[1], FIELD_LAYOUT[0]])];
        assert_eq!(
            compare_layouts(TARGET, &EXPECTED, probe(&c), probe(&equivalent)),
            LayoutOutcome::Agreement { compared_types: 1 }
        );

        let reordered = [
            FieldLayout {
                id: "tag",
                offset: 4,
            },
            FieldLayout {
                id: "value",
                offset: 0,
            },
        ];
        let mismatched = [packet(&reordered)];
        let LayoutOutcome::Mismatch {
            compared_types,
            differences,
        } = compare_layouts(TARGET, &EXPECTED, probe(&c), probe(&mismatched))
        else {
            panic!("same-size offset reorder must fail comparison");
        };
        assert_eq!(compared_types, 1);
        assert_eq!(
            differences,
            [
                LayoutDifference {
                    type_id: "packet",
                    property: LayoutProperty::FieldOffset("tag"),
                    c: 0,
                    rust: 4
                },
                LayoutDifference {
                    type_id: "packet",
                    property: LayoutProperty::FieldOffset("value"),
                    c: 4,
                    rust: 0
                },
            ]
        );
    }

    #[test]
    fn missing_and_duplicate_fields_prevent_a_comparison() {
        let c = [packet(&FIELD_LAYOUT)];
        let repeated = [FIELD_LAYOUT[0], FIELD_LAYOUT[0]];
        let rust = [packet(&repeated)];
        let LayoutOutcome::Incomplete(gaps) =
            compare_layouts(TARGET, &EXPECTED, probe(&c), probe(&rust))
        else {
            panic!("partial measurement must not pass");
        };
        assert!(
            gaps.iter()
                .any(|gap| gap.contains("tag") && gap.contains("more than once"))
        );
        assert!(
            gaps.iter()
                .any(|gap| gap.contains("value") && gap.contains("missing"))
        );
    }

    #[test]
    fn different_target_prevents_a_comparison() {
        let observations = [packet(&FIELD_LAYOUT)];
        let rust = LayoutProbe {
            target: ProbeTarget {
                triple: "aarch64-unknown-linux-gnu",
                ..TARGET
            },
            types: &observations,
        };
        assert!(matches!(
            compare_layouts(TARGET, &EXPECTED, probe(&observations), rust),
            LayoutOutcome::Incomplete(gaps) if gaps.iter().any(|gap| gap.contains("Rust target"))
        ));
    }

    #[test]
    fn size_and_alignment_differences_are_reported_separately() {
        let c = [packet(&FIELD_LAYOUT)];
        let rust = [TypeLayout {
            size: 16,
            alignment: 8,
            ..c[0]
        }];
        let LayoutOutcome::Mismatch { differences, .. } =
            compare_layouts(TARGET, &EXPECTED, probe(&c), probe(&rust))
        else {
            panic!("changed size and alignment must fail comparison");
        };
        assert_eq!(
            differences,
            [
                LayoutDifference {
                    type_id: "packet",
                    property: LayoutProperty::Size,
                    c: 8,
                    rust: 16
                },
                LayoutDifference {
                    type_id: "packet",
                    property: LayoutProperty::Alignment,
                    c: 4,
                    rust: 8
                },
            ]
        );
    }

    #[test]
    fn an_empty_inventory_is_not_a_measured_pass() {
        assert_eq!(
            compare_layouts(TARGET, &[], probe(&[]), probe(&[])),
            LayoutOutcome::NotApplicable
        );
        let extra = [packet(&FIELD_LAYOUT)];
        assert!(matches!(
            compare_layouts(TARGET, &[], probe(&[]), probe(&extra)),
            LayoutOutcome::Incomplete(gaps) if gaps.iter().any(|gap| gap.contains("unexpected"))
        ));
    }
}
