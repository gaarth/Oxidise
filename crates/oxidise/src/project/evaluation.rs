use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use oxidise_ir::{IrBundle, codec};
use oxidise_ladder::source::{SourceMetrics, measure};
use oxidise_report::{BuildStatus, Check, CheckStatus, DecisionRecord};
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
    layout_not_applicable: Option<String>,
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
    direct_layout: Rate,
    direct_layout_compared_types: usize,
    direct_layout_differences: usize,
    mapped_functions: usize,
    functions: usize,
    mapping_unavailable: usize,
    unsafe_lines: usize,
    rust_lines: usize,
    direct_unsafe_lines: usize,
    direct_rust_lines: usize,
    unsafe_measurement_unavailable: usize,
    wrapped_raw_dereferences: usize,
    direct_raw_dereferences: usize,
    raw_measurement_unavailable: usize,
    wrapped_unresolved_dereferences: usize,
    direct_unresolved_dereferences: usize,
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
        if let Some(reason) = &entry.layout_not_applicable {
            ensure!(
                entry.layout.is_none() && !reason.trim().is_empty(),
                "layout_not_applicable requires a reason and no inventory for {}",
                entry.id
            );
        }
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
                score.direct_layout.add(None);
                score.direct_mixed_tests.add(None);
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
            // Measure corpus inventories after the candidate tests. Missing layout
            // coverage should not suppress otherwise runnable L1 candidates.
            layout: None,
            dry_run: false,
        },
    );
    let result = fs::read(out.join("result.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
    let bundle = fs::read(out.join("ir.json"))
        .ok()
        .and_then(|bytes| codec::from_json(&bytes).ok());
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
        ] {
            rate.add(passed(&result["verification"]["checks"][name]));
        }
        (built, counts.is_some())
    } else {
        score.compile.add(Some(false));
        score.original_tests.add(None);
        score.mixed_tests.add(None);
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
    let wrapped_layout = if built {
        let execution = Execution {
            project: &project.root,
            stage,
            image,
        };
        measure_layout(
            entry,
            project,
            &execution,
            &out.join("rust"),
            bundle.as_ref(),
        )
    } else {
        not_applicable_layout(entry).unwrap_or(Value::Null)
    };
    score.layout.add(passed(&wrapped_layout));
    let (compared, differences) = layout_counts(&wrapped_layout);
    score.layout_compared_types += compared;
    score.layout_differences += differences;
    let direct = direct(project, stage, c2rust, image, entry, bundle.as_ref());
    score.direct_compile.add(Some(direct.is_ok()));
    let direct_checks = match &direct {
        Ok((checks, _, _)) => serde_json::to_value(checks).unwrap_or(Value::Null),
        Err(error) => json!({"error": format!("{error:#}")}),
    };
    score
        .direct_mixed_tests
        .add(passed(&direct_checks["mixed_tests"]));
    let direct_metrics = direct
        .as_ref()
        .ok()
        .and_then(|(_, metrics, _)| metrics.as_ref());
    let direct_layout = direct
        .as_ref()
        .map(|(_, _, layout)| layout.clone())
        .unwrap_or_else(|_| not_applicable_layout(entry).unwrap_or(Value::Null));
    score.direct_layout.add(passed(&direct_layout));
    let (compared, differences) = layout_counts(&direct_layout);
    score.direct_layout_compared_types += compared;
    score.direct_layout_differences += differences;
    if let Some(metrics) = direct_metrics {
        score.direct_unsafe_lines += metrics.unsafe_lines;
        score.direct_rust_lines += metrics.rust_lines;
        score.direct_unresolved_dereferences += metrics.unresolved_dereferences;
    }
    if let Some(metrics) = &wrapped_metrics {
        score.wrapped_unresolved_dereferences += metrics.unresolved_dereferences;
    }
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
        "wrapped_layout": wrapped_layout,
        "direct_layout": direct_layout,
        "mapping": mapping_evidence(project, &out),
        "wrapped_source": source_metrics(wrapped_metrics.as_ref()),
        "direct_source": source_metrics(direct_metrics),
    })
}

fn direct(
    project: &Project,
    root: &Path,
    c2rust: &Path,
    image: Option<&str>,
    entry: &Entry,
    bundle: Option<&IrBundle>,
) -> Result<(BTreeMap<String, Check>, Option<SourceMetrics>, Value)> {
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
            use_rust: entry.use_rust,
            layout: None,
        },
    );
    let layout = measure_layout(entry, project, &execution, &rust, bundle);
    Ok((checks, measure(&rust.join("src")).ok(), layout))
}

fn measure_layout(
    entry: &Entry,
    project: &Project,
    execution: &Execution<'_>,
    rust: &Path,
    bundle: Option<&IrBundle>,
) -> Value {
    if let Some(result) = not_applicable_layout(entry) {
        return result;
    }
    let (Some(path), Some(bundle)) = (entry.layout.as_deref(), bundle) else {
        return Value::Null;
    };
    let result = (|| {
        if execution.image.is_some() {
            prepare_container_access(execution.stage)?;
        }
        checks::layout::measure(project, execution, rust, bundle, path)
    })()
    .unwrap_or_else(|error| checks::failed(&error));
    json!(result)
}

fn not_applicable_layout(entry: &Entry) -> Option<Value> {
    entry
        .layout_not_applicable
        .as_ref()
        .map(|reason| json!({"status": "not_applicable", "detail": reason}))
}

fn layout_counts(check: &Value) -> (usize, usize) {
    let report = check["detail"]
        .as_str()
        .and_then(|detail| serde_json::from_str::<Value>(detail).ok());
    report.map_or((0, 0), |report| {
        (
            report["compared_types"].as_u64().unwrap_or_default() as usize,
            report["differences"].as_array().map_or(0, Vec::len),
        )
    })
}

fn mapping_evidence(project: &Project, output: &Path) -> Vec<Value> {
    let records = fs::read(output.join("report.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Vec<DecisionRecord>>(&bytes).ok())
        .unwrap_or_default();
    records
        .into_iter()
        .map(|record| {
            json!({
                "function": record.module,
                "c": record.location.c,
                "rust": record.location.rust,
                "c_declaration": declaration_line(&project.root, &record.location.c),
                "rust_declaration": declaration_line(output, &record.location.rust),
                "emitted": oxidise_l0::mapping::emitted(&output.join("rust"), &record.module),
            })
        })
        .collect()
}

fn declaration_line(root: &Path, location: &str) -> Option<String> {
    let (path, line) = location.rsplit_once(':')?;
    let path = root.join(path).canonicalize().ok()?;
    if !path.starts_with(root) {
        return None;
    }
    let index = line.parse::<usize>().ok()?.checked_sub(1)?;
    fs::read_to_string(path)
        .ok()?
        .lines()
        .nth(index)
        .map(|line| line.trim().to_owned())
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
