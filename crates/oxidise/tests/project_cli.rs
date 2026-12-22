use std::fs;
use std::process::Command;

use serde_json::{Value, json};

#[test]
fn project_dry_run_uses_the_compile_database_and_creates_no_output() {
    let project = tempfile::tempdir().unwrap();
    let source = project.path().join("actual.c");
    let output = project.path().join("rust-output");
    fs::write(&source, "int main(void) { return 0; }\n").unwrap();
    fs::write(
        project.path().join("compile_commands.json"),
        serde_json::to_vec(&json!([{
            "directory": project.path(),
            "file": source,
            "arguments": ["clang", "-c", "actual.c"]
        }]))
        .unwrap(),
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .args(["migrate", "--json", "--dry-run", "--out"])
        .arg(&output)
        .args(["--shim", "missing-shim", "--c2rust", "missing-c2rust"])
        .arg(project.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let result: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(result["dry_run"], true);
    assert!(result["summary"].as_str().unwrap().contains("actual.c"));
    assert!(!output.exists());
}
