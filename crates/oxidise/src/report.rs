use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use clap::ValueEnum;
use oxidise_report::{
    BandThresholds, BuildStatus, CheckStatus, DecisionRecord, RenderedReport, ReportInput,
    SCHEMA_VERSION, Verification, render,
};
use oxidise_store::read_record_history;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(super) enum Format {
    Json,
    Md,
    Html,
}

pub(super) fn run(record: &str, store: &Path, format: Format) -> Result<String> {
    let sealed = read_record(record, store)?;
    let input = ReportInput {
        module: sealed.module.clone(),
        not_verified: not_verified(&sealed),
        records: vec![sealed],
    };
    Ok(pick(render(&input)?, format))
}

fn read_record(record: &str, store: &Path) -> Result<DecisionRecord> {
    let db = store.join("oxidise.sqlite");
    let history = read_record_history(&db, record)
        .with_context(|| format!("reading record {record} from {}", db.display()))?;
    let latest = history
        .last()
        .with_context(|| format!("record {record} has no stored rows"))?;
    let parsed: DecisionRecord = serde_json::from_str(latest)
        .with_context(|| format!("decoding the latest row of record {record}"))?;
    ensure!(
        parsed.id == record && parsed.schema_version == SCHEMA_VERSION,
        "stored record ID or schema does not match the run index"
    );
    Ok(parsed.seal(BandThresholds::default())?)
}

#[derive(Deserialize)]
pub(super) struct Run {
    project: String,
    records: Vec<String>,
    #[serde(default)]
    modules: Vec<PathBuf>,
    pub accepted: bool,
    pub verification: Verification,
}

impl Run {
    pub fn require_module(&self, module: &Path) -> Result<()> {
        let module = if module.extension().is_none() {
            module.with_extension("c")
        } else {
            module.to_path_buf()
        };
        ensure!(
            self.modules.contains(&module),
            "the published migration does not contain {}",
            module.display()
        );
        Ok(())
    }

    pub fn open(output: &Path) -> Result<Self> {
        let file = output.join("result.json");
        serde_json::from_slice(&std::fs::read(&file)?)
            .with_context(|| format!("reading persisted project run {}", file.display()))
    }

    pub fn render(self, output: &Path, format: Format) -> Result<String> {
        let records = self
            .records
            .iter()
            .map(|id| read_record(id, output))
            .collect::<Result<Vec<_>>>()?;
        let mut limits = Vec::new();
        for (name, check) in &self.verification.checks {
            if !matches!(
                check.status,
                CheckStatus::Fail | CheckStatus::Incomplete | CheckStatus::NotRun
            ) {
                continue;
            }
            limits.push(format!(
                "{name}: {} ({})",
                check.status.label(),
                check.detail
            ));
        }
        Ok(pick(
            render(&ReportInput {
                module: self.project,
                records,
                not_verified: limits,
            })?,
            format,
        ))
    }
}

fn not_verified(record: &DecisionRecord) -> Vec<String> {
    let mut limits = Vec::new();
    match record.verification.build {
        BuildStatus::Pass => {}
        BuildStatus::Fail => limits.push("the build gate failed".to_string()),
        BuildStatus::NotRun => limits.push("the build gate was not run".to_string()),
    }
    if record.verification.checks.is_empty() {
        limits.push(
        "schema 1.0.0 records only the build gate; original tests, differential, sanitizer, and layout results are not in this report".to_string(),
    );
    }
    limits
}

fn pick(rendered: RenderedReport, format: Format) -> String {
    match format {
        Format::Json => rendered.json,
        Format::Md => rendered.markdown,
        Format::Html => rendered.html,
    }
}
