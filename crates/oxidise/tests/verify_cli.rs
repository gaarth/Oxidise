use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn write_crate(dir: &Path, body: &str) {
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(dir.join("src").join("lib.rs"), body).unwrap();
}

fn verify(crate_dir: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .args(["--json", "verify", "--crate"])
        .arg(crate_dir)
        .output()
        .unwrap()
}

#[test]
fn verify_accepts_a_passing_crate_and_rejects_a_failing_check() {
    let root = oxidise::scratch_dir("verify-cli");
    let ok = root.join("ok");
    write_crate(&ok, "pub fn n() -> i32 {\n    1\n}\n");
    let accepted = verify(&ok);
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let report: Value = serde_json::from_slice(&accepted.stdout).unwrap();
    assert_eq!(report["accepted"], true);
    assert!(
        report["layers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|layer| layer["layer"] == "cargo-check" && layer["passed"] == true)
    );

    let bad = root.join("bad");
    write_crate(&bad, "pub fn n() -> i32 {\n    \"no\"\n}\n");
    let rejected = verify(&bad);
    assert!(!rejected.status.success());
    let report: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(report["accepted"], false);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn verify_fails_when_the_crate_directory_is_missing() {
    let root = oxidise::scratch_dir("verify-cli-missing");
    let missing = root.join("absent");
    let output = verify(&missing);
    assert!(!output.status.success());
    fs::remove_dir_all(root).unwrap();
}
