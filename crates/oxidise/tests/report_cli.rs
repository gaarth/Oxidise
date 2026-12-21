use std::fs;
use std::path::Path;
use std::process::Command;

use oxidise_store::Store;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../tests/fixtures/cli_decision_record.json");

#[test]
fn report_uses_the_latest_record_and_dry_run_keeps_the_store_read_only() {
    let root = oxidise::scratch_dir("report-cli");
    let database = root.join("oxidise.sqlite");
    let blobs = root.join("blobs");
    let store = Store::open(&database, &blobs).unwrap();
    store
        .append_record(
            "record-1",
            &FIXTURE.replace("retain raw pointer", "previous choice"),
        )
        .unwrap();
    store.append_record("record-1", FIXTURE).unwrap();
    drop(store);
    fs::remove_dir(&blobs).unwrap();
    let before = fs::read(&database).unwrap();

    let preview = report(&root, &["--format", "json", "--dry-run"]);
    let normal = report(&root, &["--json"]);
    assert_eq!(preview, normal);
    let records: Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(records[0]["chosen"], "retain raw pointer");
    assert_eq!(records[0]["band"], "LOW");
    assert_eq!(records[0]["verification"]["build"], "not run");
    assert!(report(&root, &[]).contains("The Cargo build gate did not run."));
    assert!(report(&root, &["--format", "html"]).contains("<article>"));

    assert_eq!(fs::read(&database).unwrap(), before);
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    fs::remove_dir_all(root).unwrap();
}

fn report(store: &Path, additional: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .args(["report", "--record", "record-1", "--store"])
        .arg(store)
        .args(additional)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}
