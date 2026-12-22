use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use oxidise_analysis::{AnalysisReport, EvidenceTier, analyse_bundle};
use oxidise_ir::{IrBundle, codec};
use oxidise_store::Store;
use serde_json::{Value, json};

pub(super) struct Report {
    analysis: AnalysisReport,
    stored_bundle: Option<String>,
}

pub(super) fn run(ir: &Path, store: Option<&Path>, dry_run: bool) -> Result<Report> {
    let bytes = fs::read(ir).with_context(|| format!("reading IR bundle {}", ir.display()))?;
    let bundle =
        codec::from_json(&bytes).with_context(|| format!("decoding IR bundle {}", ir.display()))?;
    from_bundle(&bundle, store, dry_run)
}

pub(super) fn from_bundle(
    bundle: &IrBundle,
    store: Option<&Path>,
    dry_run: bool,
) -> Result<Report> {
    let analysis = analyse_bundle(bundle)?;
    let stored_bundle = store
        .filter(|_| !dry_run)
        .map(|root| {
            let store = Store::open(&root.join("oxidise.sqlite"), &root.join("blobs"))?;
            store.put_bundle(bundle)
        })
        .transpose()?;
    Ok(Report {
        analysis,
        stored_bundle,
    })
}

pub(super) fn json(report: &Report) -> Value {
    let evidence = report
        .analysis
        .evidence
        .iter()
        .map(|fact| {
            json!({
                "id": fact.id,
                "requirement": fact.requirement,
                "function_id": fact.function_id,
                "summary": fact.summary,
                "tier": tier_name(fact.tier),
            })
        })
        .collect::<Vec<_>>();
    json!({
        "evidence": evidence,
        "skipped_failed_units": report.analysis.skipped_failed_units,
        "stored_bundle": report.stored_bundle,
    })
}

pub(super) fn print(report: &Report) {
    for fact in &report.analysis.evidence {
        println!("{} [{}] {}", fact.id, tier_name(fact.tier), fact.summary);
    }
    for skipped in &report.analysis.skipped_failed_units {
        println!("skipped failed unit {skipped}");
    }
    if let Some(hash) = report.stored_bundle.as_ref() {
        println!("stored IR bundle {hash}");
    }
}

fn tier_name(tier: EvidenceTier) -> &'static str {
    match tier {
        EvidenceTier::Heuristic => "heuristic",
        EvidenceTier::NeedsHuman => "needs_human",
    }
}
