use std::path::Path;

use anyhow::{Context, Result};
use oxidise_verify::{GateReport, run_cargo_gates};
use serde_json::{Value, json};

pub(super) fn run(crate_dir: &Path) -> Result<GateReport> {
    run_cargo_gates(crate_dir).with_context(|| format!("verifying {}", crate_dir.display()))
}

pub(super) fn json(report: &GateReport) -> Value {
    let layers = report
        .layers
        .iter()
        .map(|layer| {
            json!({
                "layer": layer.layer,
                "passed": layer.passed,
                "detail": layer.detail,
            })
        })
        .collect::<Vec<_>>();
    json!({
        "accepted": report.accepted,
        "layers": layers,
    })
}

pub(super) fn print(report: &GateReport) {
    for layer in &report.layers {
        let status = if layer.passed { "pass" } else { "fail" };
        println!("{} {status}", layer.layer);
    }
    if report.accepted {
        println!("accepted");
    } else {
        println!("rejected");
    }
}
