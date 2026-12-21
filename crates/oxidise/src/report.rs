use std::path::Path;

use anyhow::{Context, Result};
use clap::ValueEnum;
use oxidise_report::{
    BandThresholds, BuildStatus, DecisionRecord, RenderedReport, ReportInput, render,
};
use oxidise_store::read_record_history;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(super) enum Format {
    Json,
    Md,
    Html,
}

pub(super) fn run(record: &str, store: &Path, format: Format) -> Result<String> {
    let db = store.join("oxidise.sqlite");
    let history = read_record_history(&db, record)
        .with_context(|| format!("reading record {record} from {}", db.display()))?;
    let latest = history
        .last()
        .with_context(|| format!("record {record} has no stored rows"))?;
    let parsed: DecisionRecord = serde_json::from_str(latest)
        .with_context(|| format!("decoding the latest row of record {record}"))?;
    let sealed = parsed.seal(BandThresholds::default())?;
    let input = ReportInput {
        module: sealed.module.clone(),
        not_verified: not_verified(&sealed),
        records: vec![sealed],
    };
    Ok(pick(render(&input)?, format))
}

fn not_verified(record: &DecisionRecord) -> Vec<String> {
    let mut limits = Vec::new();
    match record.verification.build {
        BuildStatus::Pass => {}
        BuildStatus::Fail => limits.push("the build gate failed".to_string()),
        BuildStatus::NotRun => limits.push("the build gate was not run".to_string()),
    }
    limits.push(
        "schema 1.0.0 records only the build gate; original tests, differential, sanitizer, and layout results are not in this report".to_string(),
    );
    limits
}

fn pick(rendered: RenderedReport, format: Format) -> String {
    match format {
        Format::Json => rendered.json,
        Format::Md => rendered.markdown,
        Format::Html => rendered.html,
    }
}
