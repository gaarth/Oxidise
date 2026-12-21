use std::path::Path;

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use oxidise_report::{
    BandThresholds, BuildStatus, DecisionRecord, ReportInput, SCHEMA_VERSION, render,
};
use oxidise_store::read_record_history;

#[derive(Clone, Copy, Debug, ValueEnum)]
pub(super) enum Format {
    Json,
    Md,
    Html,
}

pub(super) fn run(
    id: &str,
    store: &Path,
    format: Option<Format>,
    machine_readable: bool,
) -> Result<String> {
    let history = read_record_history(&store.join("oxidise.sqlite"), id)?;
    let latest = history.last().context("Decision Record history is empty")?;
    let record: DecisionRecord =
        serde_json::from_str(latest).with_context(|| format!("decoding Decision Record {id}"))?;
    ensure!(
        record.id == id && record.schema_version == SCHEMA_VERSION,
        "DATA-003: stored Decision Record does not match its ID or schema"
    );

    let band = record.band;
    let mut record = record.seal(BandThresholds::default())?;
    // Reports preserve the band assigned with the original run's thresholds.
    record.band = band;
    let mut not_verified =
        vec!["Differential, sanitizer, and layout results are unavailable in this record.".into()];
    match record.verification.build {
        BuildStatus::Fail => not_verified.push("The Cargo build gate failed.".into()),
        BuildStatus::NotRun => not_verified.push("The Cargo build gate did not run.".into()),
        BuildStatus::Pass => {}
    }
    let result = render(&ReportInput {
        module: record.module.clone(),
        records: vec![record],
        not_verified,
    })?;
    let default = if machine_readable {
        Format::Json
    } else {
        Format::Md
    };
    Ok(match format.unwrap_or(default) {
        Format::Json => result.json,
        Format::Md => result.markdown,
        Format::Html => result.html,
    })
}
