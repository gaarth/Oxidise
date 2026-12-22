use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use oxidise_ladder::source::{SourceMetrics, measure};
use oxidise_report::{BuildStatus, Check, CheckStatus};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{
    Execution, Options, Project, cargo_gate, checks, migrate, prepare_container_access,
    stage_database,
};

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Ord, PartialOrd, Deserialize, Serialize, clap::ValueEnum,
)]
#[value(rename_all = "UPPER")]
pub(crate) enum Tier {
    A,
    B,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: String,
    tier: Tier,
    path: PathBuf,
    #[serde(default)]
    modules: Vec<PathBuf>,
    version: String,
    source: String,
    licence: String,
    build_command: String,
    original_test_command: String,
    layout: Option<PathBuf>,
    #[serde(default)]
    use_rust: bool,
}

#[derive(Deserialize)]
struct Corpus {
    schema: String,
    project: Vec<Entry>,
}

#[derive(Default, Serialize)]
struct Rate {
    passed: usize,
    total: usize,
    unavailable: usize,
}

impl Rate {
    fn add(&mut self, value: Option<bool>) {
        self.total += 1;
        self.passed += usize::from(value == Some(true));
        self.unavailable += usize::from(value.is_none());
    }
}

#[derive(Default, Serialize)]
struct Score {
    projects: usize,
    compile: Rate,
    direct_compile: Rate,
    original_tests: Rate,
    mixed_tests: Rate,
    direct_mixed_tests: Rate,
    layout: Rate,
    layout_compared_types: usize,
    layout_differences: usize,
    mapped_functions: usize,
    functions: usize,
    mapping_unavailable: usize,
    unsafe_lines: usize,
    rust_lines: usize,
    unsafe_measurement_unavailable: usize,
    wrapped_raw_dereferences: usize,
    direct_raw_dereferences: usize,
    raw_measurement_unavailable: usize,
    l1_attempted: usize,
    l1_applied: usize,
    l1_rolled_back: usize,
}

pub(crate) fn run(
    manifest: &Path,
    tiers: &[Tier],
    shim: &Path,
    c2rust: &Path,
    image: Option<&str>,
    trusted: bool,
) -> Result<Value> {
    ensure!(
        image.is_some() != trusted,
        "select one evaluation image or --trusted"
    );
    ensure!(
        image.is_none() || cfg!(target_os = "linux"),
        "evaluation sandboxing requires Linux"
    );
    let manifest = manifest.canonicalize()?;
    let entries: Vec<Entry> = if manifest.extension().is_some_and(|ext| ext == "toml") {
        let corpus: Corpus = toml::from_str(&fs::read_to_string(&manifest)?)?;
        ensure!(
            corpus.schema == "1",
            "unsupported benchmark corpus schema {}",
            corpus.schema
        );
        corpus.project
    } else {
        serde_json::from_slice(&fs::read(&manifest)?)?
    };
    let parent = manifest
        .parent()
        .context("manifest must have a parent directory")?;
    let mut seen = BTreeSet::new();
    for entry in &entries {
        ensure!(seen.insert(&entry.id), "duplicate corpus ID {}", entry.id);
        ensure!(
            [
                &entry.version,
                &entry.source,
                &entry.licence,
                &entry.build_command,
                &entry.original_test_command
            ]
            .into_iter()
            .all(|text| !text.trim().is_empty()),
            "missing provenance or commands for {}",
            entry.id
        );
    }
    let stage = tempfile::tempdir()?;
    let mut scores = BTreeMap::<_, Score>::new();
    let mut artifacts = Vec::new();
    for &tier in tiers {
        scores.entry(tier).or_default();
    }
    for entry in entries.iter().filter(|entry| tiers.contains(&entry.tier)) {
        let trial = tempfile::tempdir_in(stage.path())?;
        let score = scores.entry(entry.tier).or_default();
        score.projects += 1;
        let result = match Project::load(&parent.join(&entry.path))
            .and_then(|project| project.select(&entry.modules))
        {
            Ok(project) => evaluate(
                &project,
                entry,
                trial.path(),
                shim,
                c2rust,
                image,
                trusted,
                score,
            ),
            Err(error) => {
                score.compile.add(None);
                score.direct_compile.add(None);
                score.original_tests.add(None);
                score.mixed_tests.add(None);
                score.direct_mixed_tests.add(None);
                score.layout.add(None);
                score.mapping_unavailable += 1;
                score.unsafe_measurement_unavailable += 1;
                score.raw_measurement_unavailable += 1;
                json!({"error": format!("{error:#}")})
            }
        };
        artifacts.push(json!({
            "id": entry.id, "tier": entry.tier, "version": entry.version, "source": entry.source,
            "licence": entry.licence, "result": result,
        }));
    }
    Ok(json!({
        "baseline_commit": oxidise_l0::C2RUST_COMMIT,
        "tiers": scores,
        "projects": artifacts,
    }))
}

#[expect(
    clippy::too_many_arguments,
    reason = "each project receives the same explicit execution options"
)]
fn evaluate(
    project: &Project,
    entry: &Entry,
    stage: &Path,
    shim: &Path,
    c2rust: &Path,
    image: Option<&str>,
    trusted: bool,
    score: &mut Score,
) -> Value {
    let out = stage.join("wrapped");
    let wrapped = migrate(
        project,
        Options {
            out: &out,
            shim,
            c2rust,
            image,
            trusted,
            binary: None,
            probe: None,
            lift: true,
            use_rust: entry.use_rust,
            require_verification: false,
            layout: entry.layout.as_deref(),
            dry_run: false,
        },
    );
    let result = fs::read(out.join("result.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let (built, mapped) = if let Some(result) = &result {
        let built = result["verification"]["build"] == "pass";
        score.compile.add(Some(built));
        if let Some(outcomes) = result["l1"].as_array() {
            let rolled_back = outcomes
                .iter()
                .filter(|outcome| outcome["rollback"].is_string())
                .count();
            score.l1_attempted += outcomes.len();
            score.l1_applied += outcomes.len() - rolled_back;
            score.l1_rolled_back += rolled_back;
        }
        let counts = result["mapped_functions"]
            .as_u64()
            .zip(result["functions"].as_u64());
        if let Some((mapped, functions)) = counts {
            score.mapped_functions += mapped as usize;
            score.functions += functions as usize;
        }
        for (rate, name) in [
            (&mut score.original_tests, "original_c_tests"),
            (&mut score.mixed_tests, "mixed_tests"),
            (&mut score.layout, "layout"),
        ] {
            rate.add(passed(&result["verification"]["checks"][name]));
        }
        let layout = result["verification"]["checks"]["layout"]["detail"]
            .as_str()
            .and_then(|detail| serde_json::from_str::<Value>(detail).ok());
        if let Some(layout) = layout {
            score.layout_compared_types +=
                layout["compared_types"].as_u64().unwrap_or_default() as usize;
            score.layout_differences += layout["differences"].as_array().map_or(0, Vec::len);
        }
        (built, counts.is_some())
    } else {
        score.compile.add(Some(false));
        score.original_tests.add(None);
        score.mixed_tests.add(None);
        score.layout.add(None);
        (false, false)
    };
    score.mapping_unavailable += usize::from(!mapped);
    let wrapped_metrics = if built {
        measure(&out.join("rust/src")).ok()
    } else {
        None
    };
    if let Some(metrics) = &wrapped_metrics {
        score.unsafe_lines += metrics.unsafe_lines;
        score.rust_lines += metrics.rust_lines;
    } else {
        score.unsafe_measurement_unavailable += 1;
    }
    let direct = direct(project, stage, c2rust, image, entry.use_rust);
    score.direct_compile.add(Some(direct.is_ok()));
    let direct_checks = match &direct {
        Ok((checks, _)) => serde_json::to_value(checks).unwrap_or(Value::Null),
        Err(error) => json!({"error": format!("{error:#}")}),
    };
    score
        .direct_mixed_tests
        .add(passed(&direct_checks["mixed_tests"]));
    let direct_metrics = direct
        .as_ref()
        .ok()
        .and_then(|(_, metrics)| metrics.as_ref());
    match wrapped_metrics.as_ref().zip(direct_metrics) {
        Some((wrapped, direct))
            if wrapped.unresolved_dereferences == 0 && direct.unresolved_dereferences == 0 =>
        {
            score.wrapped_raw_dereferences += wrapped.raw_dereferences;
            score.direct_raw_dereferences += direct.raw_dereferences;
        }
        _ => score.raw_measurement_unavailable += 1,
    }
    json!({
        "wrapped": result,
        "wrapped_error": wrapped.err().map(|error| format!("{error:#}")),
        "direct_build": if direct.is_ok() { BuildStatus::Pass } else { BuildStatus::Fail },
        "direct_checks": direct_checks,
        "wrapped_source": source_metrics(wrapped_metrics.as_ref()),
        "direct_source": source_metrics(direct_metrics),
    })
}

fn direct(
    project: &Project,
    root: &Path,
    c2rust: &Path,
    image: Option<&str>,
    use_rust: bool,
) -> Result<(BTreeMap<String, Check>, Option<SourceMetrics>)> {
    let stage = tempfile::tempdir_in(root)?;
    if image.is_some() {
        prepare_container_access(stage.path())?;
    }
    let execution = Execution {
        project: &project.root,
        stage: stage.path(),
        image,
    };
    let db = stage_database(project, &execution)?;
    let rust = stage.path().join("rust");
    execution.checked(
        c2rust
            .to_str()
            .context("C2Rust executable path must be UTF-8")?,
        &[
            "transpile".into(),
            execution.path(&db),
            "--emit-build-files".into(),
            "--emit-c-decl-map".into(),
            "--output-dir".into(),
            execution.path(&rust),
        ],
        &project.root,
    )?;
    cargo_gate(&execution, &rust)?;
    let checks = checks::run(
        project,
        &execution,
        &rust,
        &oxidise_ir::IrBundle::new(vec![]),
        &checks::Requests {
            probe: None,
            use_rust,
            layout: None,
        },
    );
    Ok((checks, measure(&rust.join("src")).ok()))
}

fn source_metrics(metrics: Option<&SourceMetrics>) -> Value {
    metrics.map_or(Value::Null, |metrics| {
        json!({
            "unsafe_lines": metrics.unsafe_lines,
            "rust_lines": metrics.rust_lines,
            "raw_dereferences": metrics.raw_dereferences,
            "unresolved_dereferences": metrics.unresolved_dereferences,
        })
    })
}

fn passed(check: &Value) -> Option<bool> {
    match serde_json::from_value::<CheckStatus>(check["status"].clone()).ok()? {
        CheckStatus::Pass => Some(true),
        CheckStatus::Fail | CheckStatus::Incomplete => Some(false),
        CheckStatus::NotRun | CheckStatus::NotApplicable => None,
    }
}
