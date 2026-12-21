use std::fs;
use std::path::Path;
use std::process::Command;

use oxidise_ir::codec;
use oxidise_store::Store;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../tests/fixtures/cli_analyze.json");

#[test]
fn analyze_emits_evidence_and_writes_the_bundle_only_without_dry_run() {
    let root = oxidise::scratch_dir("analyze-cli");
    let ir = root.join("input.json");
    let store = root.join("store");
    fs::write(&ir, FIXTURE).unwrap();

    let dry_run = analyze(&ir, &store, &["--dry-run"]);
    assert!(!store.exists());
    assert!(dry_run["stored_bundle"].is_null());
    assert_eq!(dry_run["evidence"][0]["requirement"], "FR-ANA-002");
    assert_eq!(dry_run["evidence"][0]["function_id"], "allocate");

    let result = analyze(&ir, &store, &[]);
    assert_eq!(result["evidence"], dry_run["evidence"]);
    let hash = result["stored_bundle"].as_str().unwrap();
    let opened = Store::open(&store.join("oxidise.sqlite"), &store.join("blobs")).unwrap();
    assert_eq!(
        opened.get_blob(hash).unwrap(),
        codec::from_json(FIXTURE.as_bytes()).unwrap()
    );
    drop(opened);
    fs::remove_dir_all(root).unwrap();
}

fn analyze(ir: &Path, store: &Path, additional: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .args(["analyze", "--json", "--ir"])
        .arg(ir)
        .arg("--store")
        .arg(store)
        .args(additional)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
