use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use oxidise_store::Store;
use serde_json::{Value, json};

fn record(confidence: f64, chosen: &str) -> String {
    json!({
        "schema_version": "1.0.0",
        "id": "dr-alloc-1",
        "kind": "OWNERSHIP",
        "module": "alloc",
        "location": { "c": "alloc.c:4", "rust": "" },
        "chosen": chosen,
        "alternatives": [],
        "evidence": [{ "id": "ev-1", "type": "alloc", "summary": "malloc freed once" }],
        "verification": { "build": "not run" },
        "rule": { "id": "FR-L1-001", "version": 1 },
        "tier": "HEURISTIC",
        "confidence": confidence,
        "band": "LOW",
        "action": "review",
        "supersedes": null
    })
    .to_string()
}

fn seeded(name: &str, rows: &[String]) -> std::path::PathBuf {
    let root = oxidise::scratch_dir(name);
    let store = root.join("store");
    let opened = Store::open(&store.join("oxidise.sqlite"), &store.join("blobs")).unwrap();
    for row in rows {
        opened.append_record("dr-alloc-1", row).unwrap();
    }
    drop(opened);
    root
}

fn report(store: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_oxidise"))
        .args(["report", "--store"])
        .arg(store)
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn report_renders_the_latest_row_and_leaves_the_store_unchanged() {
    let root = seeded(
        "report-cli",
        &[record(0.5, "Box<T>"), record(0.7, "Vec<T>")],
    );
    let store = root.join("store");
    let before = fs::read(store.join("oxidise.sqlite")).unwrap();

    let output = report(&store, &["--record", "dr-alloc-1", "--json", "--dry-run"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let records: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(records[0]["chosen"], "Vec<T>");
    assert_eq!(records[0]["band"], "MEDIUM");

    let markdown = report(&store, &["--record", "dr-alloc-1"]);
    let text = String::from_utf8(markdown.stdout).unwrap();
    assert!(text.contains("dr-alloc-1"));
    assert!(text.contains("build gate was not run"));

    assert_eq!(fs::read(store.join("oxidise.sqlite")).unwrap(), before);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn report_fails_for_a_missing_record_or_a_confidence_above_the_cap() {
    let root = seeded("report-cli-fail", &[record(0.9, "Box<T>")]);
    let store = root.join("store");

    assert!(!report(&store, &["--record", "absent"]).status.success());
    let capped = report(&store, &["--record", "dr-alloc-1"]);
    assert!(!capped.status.success());
    assert!(String::from_utf8_lossy(&capped.stderr).contains("FR-CNF-007"));
    fs::remove_dir_all(root).unwrap();
}
