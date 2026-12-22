use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn cli(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "requires the pinned Clang shim, C2Rust, CMake, Ninja, and Linux sanitizer runtime"]
fn native_source_analysis_and_mixed_migration() {
    let shim = std::env::var("OXIDISE_TEST_SHIM").unwrap();
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/mixed_project");
    for entry in fs::read_dir(fixture).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
    }
    assert_success(&cli(&["init", "."], root));
    assert_success(&cli(
        &[
            "analyze",
            "--project",
            ".",
            "--trusted",
            "--shim",
            &shim,
            "--json",
        ],
        root,
    ));
    assert!(root.join(".oxidise/oxidise.sqlite").is_file());
    let base = [
        "migrate",
        ".",
        "--trusted",
        "--shim",
        &shim,
        "--use-rust",
        "--module",
        "packet.c",
        "--layout",
        "layout.json",
        "--out",
    ];
    let migrate = |target| cli(&[base.as_slice(), &[target]].concat(), root);
    let migration = migrate("migration");
    assert!(
        migration.status.success(),
        "{}
{}",
        String::from_utf8_lossy(&migration.stderr),
        fs::read_to_string(root.join("migration/result.json")).unwrap_or_default()
    );

    let result: Value =
        serde_json::from_slice(&fs::read(root.join("migration/result.json")).unwrap()).unwrap();
    assert_eq!(result["mapped_functions"], result["functions"]);
    assert_eq!(
        result["verification"]["checks"]["mixed_tests"]["status"],
        "pass"
    );
    assert_eq!(result["verification"]["checks"]["layout"]["status"], "pass");
    assert_eq!(
        result["verification"]["checks"]["sanitizer"]["status"],
        "pass"
    );
    assert_eq!(
        result["verification"]["checks"]["differential"]["status"],
        "not_run"
    );
    let report = cli(&["report", "--project", "migration"], root);
    assert_success(&report);
    assert!(String::from_utf8_lossy(&report.stdout).contains("mixed_tests: pass"));
    let mut wrong = fs::read_to_string(root.join("packet.h"))
        .unwrap()
        .replace("\r\n", "\n");
    wrong = wrong.replace(
        "unsigned char tag;\n    unsigned int value;",
        "unsigned int value;\n    unsigned char tag;",
    );
    fs::write(root.join("reordered.h"), wrong).unwrap();
    let layout = fs::read_to_string(root.join("layout.json")).unwrap();
    fs::write(
        root.join("reordered.json"),
        layout.replace("packet.h", "reordered.h"),
    )
    .unwrap();
    let mismatched = cli(
        &[
            "migrate",
            ".",
            "--trusted",
            "--shim",
            &shim,
            "--module",
            "packet.c",
            "--layout",
            "reordered.json",
            "--out",
            "reordered",
        ],
        root,
    );
    assert!(!mismatched.status.success());
    let result: Value =
        serde_json::from_slice(&fs::read(root.join("reordered/result.json")).unwrap()).unwrap();
    let measurement: Value = serde_json::from_str(
        result["verification"]["checks"]["layout"]["detail"]
            .as_str()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(measurement["outcome"], "mismatch");
    let offsets = measurement["differences"].as_array().unwrap();
    assert_eq!(offsets.len(), 2);
    assert!(
        offsets
            .iter()
            .all(|difference| difference["property"] == "field_offset")
    );
    let test = root.join("packet_test.c");
    let original = fs::read_to_string(&test).unwrap();
    fs::write(&test, original.replace("!= 42", "!= 43")).unwrap();
    let failed = migrate("failed");
    assert!(!failed.status.success());
    let verify = cli(&["verify", "--project", "failed", "--json"], root);
    assert!(!verify.status.success());
    let checks: Value = serde_json::from_slice(&verify.stdout).unwrap();
    assert_eq!(checks["checks"]["mixed_tests"]["status"], "fail");
    assert_eq!(checks["checks"]["original_c_tests"]["status"], "fail");
    assert!(root.join("failed/oxidise.sqlite").is_file());
}

#[test]
#[ignore = "requires the pinned Clang shim"]
fn real_clang_ir_classifies_seeded_source() {
    let shim = std::env::var("OXIDISE_TEST_SHIM").unwrap();
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let mut source = String::from("#include <stdlib.h>\n");
    let mut expected = Vec::new();
    for seed in 0..128 {
        let (after, detection) = match (seed * 29 + 11) % 4 {
            0 => ("if (branch) free(p);", Some("possible leak")),
            1 => (
                "free(p); if (branch) free(p);",
                Some("possible double free"),
            ),
            2 => ("if (branch) free(p); else free(p);", None),
            _ => ("free(p); p = malloc(4); free(p);", None),
        };
        writeln!(
            source,
            "void f{seed}(int branch) {{ void *p = malloc(4); {after} }}"
        )
        .unwrap();
        expected.push(detection);
    }
    source.push_str("unsigned total(unsigned *data, unsigned n) { if (!data) return 0; unsigned sum = 0; for (unsigned i=0; i<n; ++i) sum += data[i]; return sum; }\n");
    source.push_str("void cleanup(void *p) { free(p); }\n");
    source.push_str("void free_or_null(void) { void *p=malloc(4); if (!p) return; cleanup(p); }\n");
    source.push_str("void free_twice(void) { void *p=malloc(4); cleanup(p); cleanup(p); }\n");
    fs::write(root.join("seed.c"), &source).unwrap();
    let database = serde_json::json!([{"directory": root, "file": "seed.c", "arguments": ["clang", "-c", "seed.c"]}]);
    fs::write(root.join("compile_commands.json"), database.to_string()).unwrap();
    let output = cli(
        &[
            "analyze",
            "--project",
            ".",
            "--dry-run",
            "--trusted",
            "--shim",
            &shim,
            "--json",
        ],
        root,
    );
    assert_success(&output);
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let facts = report["evidence"].as_array().unwrap();
    for (index, expected) in expected.iter().enumerate() {
        let effects: Vec<_> = facts
            .iter()
            .filter_map(|item| {
                let summary = item["summary"].as_str()?;
                summary
                    .contains(&format!("seed.c:{}:", index + 2))
                    .then_some(summary)
            })
            .collect();
        if let Some(expected) = expected {
            assert!(
                effects.iter().any(|effect| effect.contains(expected)),
                "case {index}: {effects:?}; sample: {:?}",
                facts.iter().take(3).collect::<Vec<_>>()
            );
        } else {
            assert!(
                effects.is_empty(),
                "case {index}: {effects:?}; sample: {:?}",
                facts.iter().take(3).collect::<Vec<_>>()
            );
        }
    }
    let facts = report.to_string();
    assert!(facts.contains("null predicate"));
    assert!(facts.contains("loop bounded by n"));
    assert!(facts.contains("wrap: +="));
    assert!(!facts.contains("seed.c:132:"));
    assert!(facts.contains("possible double free along a CFG path at seed.c:133:"));

    assert!(!root.join(".oxidise").exists());
}
