use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use oxidise_analysis::{Evidence, analyse_bundle};
use oxidise_ingest::{BuildSystem, detect_build_system, include_graph, load_manifest};
use oxidise_ir::{IrBundle, codec};
use oxidise_l0::{C2RustBackend, TranslateRequest, flag_constructs, mapping};
use oxidise_ladder::source::{SourceRule, rewrite_at};
use oxidise_plan::ModuleNode;
use oxidise_report::{
    Band, BandThresholds, BuildStatus, Check, CheckStatus, DecisionRecord, EvidenceRef, Location,
    ReportInput, Tier, Verification, render,
};
use oxidise_store::Store;
use serde_json::{Value, json};

mod checks;
pub(crate) mod evaluation;

const PROJECT_MOUNT: &str = "/project";
const STAGE_MOUNT: &str = "/stage";
const BUILD_TIMEOUT: Duration = Duration::from_secs(300);

pub(crate) struct Project {
    root: PathBuf,
    entries: Vec<Value>,
    sources: Vec<PathBuf>,
    system: BuildSystem,
}

impl Project {
    pub(crate) fn load(root: &Path) -> Result<Self> {
        let root = root.canonicalize().context("opening the C project")?;
        let manifest = root.join("oxidise.toml");
        let previous = manifest
            .is_file()
            .then(|| -> Result<_> { Ok(load_manifest(&fs::read_to_string(&manifest)?)?) })
            .transpose()?;
        let system = previous.as_ref().map_or_else(
            || detect_build_system(&root),
            |manifest| manifest.build.system,
        );
        let mut db = root.join("compile_commands.json");
        if let Some(manifest) = &previous {
            db = root.join(&manifest.build.compile_commands);
        } else if !db.is_file() && system == BuildSystem::Cmake {
            db = [
                ".oxidise/cmake-capture/compile_commands.json",
                "build/compile_commands.json",
            ]
            .into_iter()
            .map(|relative| root.join(relative))
            .find(|path| path.is_file())
            .unwrap_or(db);
        }
        let db = db
            .canonicalize()
            .with_context(|| format!("FR-ING-001: opening {}", db.display()))?;
        ensure!(
            db.starts_with(&root),
            "compilation database must be inside the project"
        );
        let raw: Vec<Value> = serde_json::from_slice(&fs::read(&db)?)
            .with_context(|| format!("FR-ING-001: decoding {}", db.display()))?;
        let mut entries = Vec::new();
        let mut sources = BTreeSet::new();
        for mut entry in raw {
            let directory = entry["directory"]
                .as_str()
                .context("missing compile directory")?;
            let directory = root.join(directory).canonicalize()?;
            let file = entry["file"].as_str().context("missing compile file")?;
            let source = directory.join(file).canonicalize()?;
            ensure!(
                directory.starts_with(&root) && source.starts_with(&root),
                "compilation entries must be inside the project: {}",
                source.display()
            );
            let relative = source
                .strip_prefix(&root)?
                .to_string_lossy()
                .replace('\\', "/");
            let selected = previous.as_ref().map_or_else(
                || !relative.starts_with("vendor/") && !relative.starts_with("third_party/"),
                |manifest| oxidise_ingest::in_scope(manifest, &relative),
            );
            if !selected {
                continue;
            }
            ensure!(
                source.extension().is_some_and(|ext| ext == "c"),
                "FR-L0-004: expected C source, found {}",
                source.display()
            );
            ensure!(
                entry["arguments"].is_array() || entry["command"].is_string(),
                "missing compile command for {}",
                source.display()
            );
            ensure!(
                sources.insert(source.clone()),
                "select one build configuration for {}",
                source.display()
            );
            entry["file"] = json!(source);
            entry["directory"] = json!(directory);
            entries.push(entry);
        }
        ensure!(
            !entries.is_empty(),
            "FR-ING-001: no in-scope C translation units"
        );
        Ok(Self {
            root,
            entries,
            sources: sources.into_iter().collect(),
            system,
        })
    }

    pub(crate) fn select(mut self, modules: &[PathBuf]) -> Result<Self> {
        if modules.is_empty() {
            return Ok(self);
        }
        let selected = modules
            .iter()
            .map(|module| {
                let path = self.root.join(module);
                let source = if path.extension().is_none() && !path.exists() {
                    path.with_extension("c").canonicalize()
                } else {
                    path.canonicalize()
                }
                .with_context(|| format!("opening selected module {}", module.display()))?;
                ensure!(
                    self.sources.binary_search(&source).is_ok(),
                    "no captured source for selected module {}",
                    module.display()
                );
                Ok(source)
            })
            .collect::<Result<BTreeSet<_>>>()?;
        self.sources.retain(|source| selected.contains(source));
        self.entries.retain(|entry| {
            entry["file"]
                .as_str()
                .is_some_and(|file| selected.contains(Path::new(file)))
        });
        Ok(self)
    }

    pub(crate) fn plan(&self) -> Result<String> {
        let graph = include_graph(&self.root, &self.sources)?;
        let mut modules_by_stem = BTreeMap::<_, Vec<_>>::new();
        for node in &graph.nodes {
            if let Some(stem) = Path::new(&node.id).file_stem() {
                modules_by_stem
                    .entry(stem)
                    .or_default()
                    .push(node.id.as_str());
            }
        }
        let mut nodes = Vec::new();
        for (source, node) in self.sources.iter().zip(&graph.nodes) {
            let text = fs::read_to_string(source)?;
            let unsupported: Vec<_> = flag_constructs(&text)
                .into_iter()
                .map(|flag| flag.name)
                .collect();
            let depends_on = graph
                .edges
                .iter()
                .filter(|edge| edge.from == node.id)
                .filter_map(|edge| {
                    let stem = Path::new(&edge.to).file_stem()?;
                    let [name] = modules_by_stem.get(stem)?.as_slice() else {
                        return None;
                    };
                    (*name != node.id).then(|| (*name).to_owned())
                })
                .collect();
            nodes.push(ModuleNode {
                name: node.id.clone(),
                depends_on,
                loc: u32::try_from(text.lines().count()).unwrap_or(u32::MAX),
                unsafe_count: 0,
                unsupported,
            });
        }
        Ok(oxidise::plan_text(&nodes))
    }
}

pub(crate) struct Options<'a> {
    pub out: &'a Path,
    pub shim: &'a Path,
    pub c2rust: &'a Path,
    pub image: Option<&'a str>,
    pub trusted: bool,
    pub binary: Option<&'a str>,
    pub probe: Option<Probe<'a>>,
    pub lift: bool,
    pub use_rust: bool,
    pub require_verification: bool,
    pub layout: Option<&'a Path>,
    pub dry_run: bool,
}

pub(crate) struct Probe<'a> {
    pub c: &'a Path,
    pub input: &'a [u8],
    pub image: &'a str,
    pub binary: &'a str,
}

struct Execution<'a> {
    project: &'a Path,
    stage: &'a Path,
    image: Option<&'a str>,
}

impl Execution<'_> {
    fn path(&self, path: &Path) -> String {
        if self.image.is_some() {
            for (host, guest) in [(self.stage, STAGE_MOUNT), (self.project, PROJECT_MOUNT)] {
                if let Ok(relative) = path.strip_prefix(host) {
                    return Path::new(guest)
                        .join(relative)
                        .to_string_lossy()
                        .into_owned();
                }
            }
        }
        path.to_string_lossy().into_owned()
    }

    fn run(&self, program: &str, args: &[String], directory: &Path) -> io::Result<Output> {
        if let Some(image) = self.image {
            let command: Vec<_> = std::iter::once(program.to_owned())
                .chain(args.iter().cloned())
                .collect();
            oxidise_verify::differential::run_workspace(
                image,
                self.project,
                self.stage,
                &self.path(directory),
                &command,
                BUILD_TIMEOUT,
            )
            .map_err(io::Error::other)
        } else {
            Command::new(program)
                .args(args)
                .current_dir(directory)
                .env("PATH", oxidise_ingest::llvm_tool_path()?)
                .env_remove("RUSTUP_TOOLCHAIN")
                .env("CARGO_NET_OFFLINE", "true")
                .env("CARGO_TARGET_DIR", self.stage.join("cargo-target"))
                .env("CARGO_BUILD_BUILD_DIR", self.stage.join("cargo-target"))
                .output()
        }
    }

    fn checked(&self, program: &str, args: &[String], directory: &Path) -> Result<Vec<u8>> {
        let output = self
            .run(program, args, directory)
            .with_context(|| format!("running {program} in {}", directory.display()))?;
        ensure!(
            output.status.success(),
            "{program} failed ({}): {}{}",
            output.status,
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        Ok(output.stdout)
    }
}

pub(crate) fn migrate(project: &Project, options: Options<'_>) -> Result<String> {
    let plan = project.plan()?;
    if options.dry_run {
        return Ok(plan);
    }
    ensure!(
        options.image.is_some() != options.trusted,
        "FR-SEC-009: select a provisioned --image, or --trusted for a trusted local project"
    );
    if let Some(binary) = options.binary {
        ensure!(
            !binary.starts_with('-')
                && Path::new(binary).file_name().and_then(|name| name.to_str()) == Some(binary),
            "binary must be a translation unit name"
        );
    }
    ensure!(
        options.image.is_none() || cfg!(target_os = "linux"),
        "project sandboxing uses Linux project paths; run Oxidise inside Linux or WSL"
    );
    let out = std::path::absolute(options.out)?;
    ensure!(
        fs::symlink_metadata(&out).is_err_and(|err| err.kind() == io::ErrorKind::NotFound),
        "output already exists or is inaccessible: {}",
        out.display()
    );
    let parent = out
        .parent()
        .context("output requires a parent directory")?
        .canonicalize()?;
    let out = parent.join(out.file_name().context("output requires a name")?);
    let temporary = tempfile::Builder::new()
        .prefix(".oxidise-")
        .tempdir_in(parent)?;
    let stage = temporary.path();
    let artifact = stage.join("output");
    fs::create_dir(&artifact)?;
    if options.image.is_some() {
        prepare_container_access(stage)?;
        prepare_container_access(&artifact)?;
    }
    let execution = Execution {
        project: &project.root,
        stage,
        image: options.image,
    };
    let db = stage_database(project, &execution)?;
    let bundle = scan(project, &execution, options.shim)?;
    let binary = options.binary.or_else(|| {
        let [source] = project.sources.as_slice() else {
            return None;
        };
        let relative = source
            .strip_prefix(&project.root)
            .ok()?
            .to_str()?
            .replace('\\', "/");
        bundle
            .units
            .iter()
            .flat_map(|unit| &unit.functions)
            .any(|function| function.name == "main" && function.location.file == relative)
            .then(|| source.file_stem()?.to_str())
            .flatten()
    });
    let analysis = analyse_bundle(&bundle)?;
    let rust = artifact.join("rust");
    let backend = C2RustBackend {
        program: options.c2rust.to_path_buf(),
    };
    let request = TranslateRequest {
        compile_commands: db,
        project_root: project.root.clone(),
        sources: project.sources.clone(),
        out_dir: rust.clone(),
    };
    let translation = backend.translate_with(&request, |command| {
        let args = [
            "transpile".into(),
            execution.path(&request.compile_commands),
            "--emit-build-files".into(),
            "--emit-c-decl-map".into(),
            "--output-dir".into(),
            execution.path(&rust),
        ];
        let mut args = args.to_vec();
        if let Some(binary) = binary {
            args.extend(["--binary".into(), binary.into()]);
        }
        execution.run(
            &command.get_program().to_string_lossy(),
            &args,
            &project.root,
        )
    })?;
    let flags: Vec<_> = translation
        .flagged
        .iter()
        .map(|flag| json!({ "construct": flag.name, "requirement": flag.requirement }))
        .collect();
    let mut build = cargo_gate(&execution, &rust);
    let mut repairs = Vec::new();
    if build.is_err() {
        let repaired = oxidise_ladder::repair::repair_modules(&rust.join("src"))?;
        if !repaired.is_empty() {
            let retry = cargo_gate(&execution, &rust);
            if retry.is_ok() {
                build = retry;
                repairs = repaired
                    .iter()
                    .map(|module| {
                        json!({
                            "module": module.path.strip_prefix(&rust).unwrap_or(&module.path),
                            "rules": module.rules,
                        })
                    })
                    .collect();
            } else {
                for module in &repaired {
                    fs::write(&module.path, &module.original).with_context(|| {
                        format!("restoring {} after a failed repair", module.path.display())
                    })?;
                }
            }
        }
    }
    fs::write(
        artifact.join("translation.json"),
        serde_json::to_vec_pretty(&json!({
            "engine_commit": oxidise_l0::C2RUST_COMMIT,
            "flagged": flags,
            "repairs": repairs,
            "translation_units": bundle.units.len(),
        }))?,
    )?;
    let mut verification = Verification {
        build: if build.is_ok() {
            BuildStatus::Pass
        } else {
            BuildStatus::Fail
        },
        checks: BTreeMap::new(),
    };
    if let Err(error) = &build {
        verification
            .checks
            .insert("cargo".into(), checks::failed(error));
    }
    let requests = checks::Requests {
        probe: options.probe.as_ref(),
        use_rust: options.use_rust,
        layout: options.layout,
    };
    let mut l1 = None;
    if build.is_ok() {
        let baseline = checks::run(project, &execution, &rust, &bundle, &requests);
        if options.lift && checks::accept(&baseline, &requests, options.require_verification) {
            let outcomes = apply_lifts(project, &rust, &bundle, &analysis.evidence, || {
                cargo_gate(&execution, &rust)?;
                let results = checks::run(project, &execution, &rust, &bundle, &requests);
                if !checks::accept(&results, &requests, options.require_verification) {
                    let detail: Vec<_> = results
                        .iter()
                        .filter(|(_, check)| {
                            matches!(check.status, CheckStatus::Fail | CheckStatus::Incomplete)
                        })
                        .map(|(name, check)| format!("{name}: {}", check.detail))
                        .collect();
                    anyhow::bail!("verification rejected candidate: {}", detail.join("; "));
                }
                Ok(())
            })?;
            // A rejected edit may have produced a different static library before its tests failed.
            // Rebuild the restored source before recording final verification.
            if outcomes.iter().any(|outcome| outcome.rollback.is_some()) {
                cargo_gate(&execution, &rust)?;
            }
            verification
                .checks
                .extend(checks::run(project, &execution, &rust, &bundle, &requests));
            let rolled_back = outcomes
                .iter()
                .filter(|outcome| outcome.rollback.is_some())
                .count();
            let attempted = outcomes.len();
            verification.checks.insert("l1".into(), Check {
                status: CheckStatus::Pass,
                detail: format!("{attempted} attempted, {} applied, {rolled_back} rolled back. Box/Vec and slices have no verified source emitter.", attempted - rolled_back),
            });
            l1 = Some(outcomes);
        } else {
            verification.checks.extend(baseline);
            if options.lift {
                verification.checks.insert(
                    "l1".into(),
                    Check {
                        status: CheckStatus::NotRun,
                        detail: "L0 did not pass the selected verification checks".into(),
                    },
                );
            }
        }
    } else {
        verification
            .checks
            .extend(checks::unrun("Cargo build failed"));
    }
    if build.is_ok() {
        let review = match oxidise_ladder::source::measure(&rust.join("src")) {
            Ok(metrics) if metrics.unsafe_lines == 0 => Check {
                status: CheckStatus::NotApplicable,
                detail: "no unsafe blocks or functions were found in the generated modules".into(),
            },
            Ok(metrics) => {
                let complete = metrics.unsafe_blocks == metrics.justified_blocks
                    && metrics.functions_without_isolation == 0;
                Check {
                    status: if complete {
                        CheckStatus::Pass
                    } else {
                        CheckStatus::Incomplete
                    },
                    detail: format!(
                        "{}/{} explicit unsafe blocks have a taxonomy reason and invariant; {} unsafe functions have no explicit block",
                        metrics.justified_blocks,
                        metrics.unsafe_blocks,
                        metrics.functions_without_isolation
                    ),
                }
            }
            Err(error) => Check {
                status: CheckStatus::NotRun,
                detail: error.to_string(),
            },
        };
        verification.checks.insert("unsafe_review".into(), review);
    }
    let accepted = build.is_ok()
        && checks::accept(
            &verification.checks,
            &requests,
            options.require_verification,
        );
    let (records, mapped_functions) = save_evidence(
        project,
        &artifact,
        &rust,
        &bundle,
        &analysis.evidence,
        &plan,
        &verification,
    )?;
    fs::write(
        artifact.join("result.json"),
        serde_json::to_vec_pretty(&json!({
            "project": project.root,
            "modules": project.sources.iter().map(|source| source.strip_prefix(&project.root)).collect::<std::result::Result<Vec<_>, _>>()?,
            "mapped_functions": mapped_functions,
            "functions": records.len(),
            "records": records,
            "l1": l1,
            "accepted": accepted,
            "verification": verification,
        }))?,
    )?;
    fs::rename(&artifact, &out).with_context(|| format!("publishing {}", out.display()))?;
    ensure!(
        accepted,
        "verification failed or is incomplete. Report: {}",
        out.join("report.md").display()
    );
    Ok(format!(
        "{}\nRust crate {}\nReport {}\n",
        plan.trim_end(),
        out.join("rust/Cargo.toml").display(),
        out.join("report.md").display()
    ))
}

fn stage_database(project: &Project, execution: &Execution<'_>) -> Result<PathBuf> {
    let db = execution.stage.join("compile_commands.json");
    let mut entries = project.entries.clone();
    if execution.image.is_some() {
        let root = project.root.to_str().context("project path is not UTF-8")?;
        for entry in &mut entries {
            replace_paths(entry, root, PROJECT_MOUNT);
        }
    }
    fs::write(&db, serde_json::to_vec(&entries)?)?;
    Ok(db)
}

pub(crate) fn analyse(
    project: &Project,
    shim: &Path,
    image: Option<&str>,
    trusted: bool,
) -> Result<IrBundle> {
    ensure!(
        image.is_some() != trusted,
        "select one build image or --trusted"
    );
    ensure!(
        image.is_none() || cfg!(target_os = "linux"),
        "project sandboxing requires Linux"
    );
    let stage = tempfile::tempdir()?;
    if image.is_some() {
        prepare_container_access(stage.path())?;
    }
    let execution = Execution {
        project: &project.root,
        stage: stage.path(),
        image,
    };
    stage_database(project, &execution)?;
    scan(project, &execution, shim)
}

fn paired_gate(stage: &Path, probe: &Probe<'_>) -> Result<()> {
    use oxidise_verify::differential::{DifferentialCase, DifferentialOutcome, run};
    let rust = stage.join("cargo-target/debug").join(probe.binary);
    let comparison = run(DifferentialCase {
        contract_id: "migration standard output",
        id: "requested input",
        image_id: probe.image,
        c_executable: probe.c,
        rust_executable: &rust,
        input: probe.input,
        timeout: Duration::from_secs(15),
    });
    ensure!(
        comparison.outcome == DifferentialOutcome::Agreement,
        "FR-VER-003: generated binary did not agree with the original probe: {:?}",
        comparison.outcome
    );
    Ok(())
}

fn cargo_gate(execution: &Execution<'_>, rust: &Path) -> Result<()> {
    execution.checked("cargo", &["fmt".into(), "--all".into()], rust)?;
    execution.checked(
        "cargo",
        &["fmt".into(), "--all".into(), "--check".into()],
        rust,
    )?;
    execution.checked("cargo", &["clean".into(), "--offline".into()], rust)?;
    for subcommand in ["check", "build", "test"] {
        execution.checked("cargo", &[subcommand.into(), "--offline".into()], rust)?;
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct LiftOutcome {
    rule: &'static str,
    function: String,
    rollback: Option<String>,
}

fn apply_lifts(
    project: &Project,
    rust: &Path,
    bundle: &IrBundle,
    evidence: &[Evidence],
    gate: impl Fn() -> Result<()>,
) -> Result<Vec<LiftOutcome>> {
    let guarded: BTreeSet<_> = evidence
        .iter()
        .filter(|fact| {
            fact.requirement == "FR-ANA-004"
                && fact.tier == oxidise_analysis::EvidenceTier::Heuristic
        })
        .map(|fact| fact.function_id.as_str())
        .collect();
    let mut outcomes = Vec::new();
    let mut seen = BTreeSet::new();
    for function in bundle.units.iter().flat_map(|unit| &unit.functions) {
        if !seen.insert(&function.id) {
            continue;
        }
        let source = project.root.join(&function.location.file);
        for (rule, name) in [
            (SourceRule::Nullable, "FR-L1-003 option"),
            (SourceRule::ImmutableTable, "immutable lookup table"),
            (SourceRule::SafeSignature, "remove redundant unsafe"),
            (SourceRule::IsolateRead, "FR-L1-103 unsafe isolation"),
            (SourceRule::IsolateBody, "FR-L1-103 unsafe body isolation"),
        ] {
            if matches!(rule, SourceRule::Nullable) && !guarded.contains(function.id.as_str()) {
                continue;
            }
            let Some((path, line)) =
                mapping::declaration(rust, &source, &function.name, function.location.line)
            else {
                break;
            };
            let path = rust.join(path);
            let original = fs::read_to_string(&path)?;
            if let Some(rewritten) = rewrite_at(&original, line, rule)? {
                outcomes.push(LiftOutcome {
                    rule: name,
                    function: format!("{}:{}", function.location.file, function.location.line),
                    rollback: verify_edit(&path, &original, &rewritten, &gate)?,
                });
            }
        }
    }
    let mut modules: Vec<_> = fs::read_dir(rust.join("src"))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .collect();
    modules.sort();
    for path in modules {
        let original = fs::read_to_string(&path)?;
        if let Some(rewritten) = oxidise_ladder::source::justify_entry_point(&original)? {
            outcomes.push(LiftOutcome {
                rule: "FR-L1-103 entry point justification",
                function: path
                    .strip_prefix(rust)
                    .unwrap_or(&path)
                    .display()
                    .to_string(),
                rollback: verify_edit(&path, &original, &rewritten, &gate)?,
            });
        }
    }
    Ok(outcomes)
}

fn verify_edit(
    path: &Path,
    original: &str,
    rewritten: &str,
    gate: impl FnOnce() -> Result<()>,
) -> Result<Option<String>> {
    fs::write(path, rewritten)?;
    if let Err(error) = gate() {
        fs::write(path, original)
            .with_context(|| format!("FR-L1-100: restoring {}", path.display()))?;
        return Ok(Some(format!("{error:#}")));
    }
    Ok(None)
}

fn replace_paths(value: &mut Value, from: &str, to: &str) {
    match value {
        Value::String(text) if text == from => *text = to.into(),
        Value::String(text) => *text = text.replace(&format!("{from}/"), &format!("{to}/")),
        Value::Array(values) => values
            .iter_mut()
            .for_each(|value| replace_paths(value, from, to)),
        Value::Object(values) => values
            .values_mut()
            .for_each(|value| replace_paths(value, from, to)),
        _ => {}
    }
}

#[cfg(unix)]
fn prepare_container_access(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    if path.metadata()?.uid() == 0 || path.metadata()?.gid() == 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(0o777))?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn prepare_container_access(_path: &Path) -> io::Result<()> {
    Ok(())
}

fn scan(project: &Project, execution: &Execution<'_>, shim: &Path) -> Result<IrBundle> {
    let resource = execution.checked("clang", &["-print-resource-dir".into()], &project.root)?;
    let resource = std::str::from_utf8(&resource)?.trim();
    ensure!(
        !resource.is_empty(),
        "FR-FE-001: Clang has no resource directory"
    );
    let shim = if execution.image.is_some() && shim.is_file() {
        let copied = execution.stage.join("oxidise-clang-shim");
        fs::copy(shim, &copied)?;
        execution.path(&copied)
    } else {
        shim.to_string_lossy().into_owned()
    };
    let mut units = Vec::new();
    for source in &project.sources {
        let directory = project
            .entries
            .iter()
            .find_map(|entry| {
                (entry["file"].as_str().map(Path::new) == Some(source.as_path()))
                    .then(|| entry["directory"].as_str())
                    .flatten()
            })
            .map_or(project.root.as_path(), Path::new);
        let args = [
            execution.path(source),
            "-p".into(),
            execution.path(execution.stage),
            format!("--extra-arg=-resource-dir={resource}"),
        ];
        let bytes = execution.checked(&shim, &args, &project.root)?;
        let mut parsed = oxidise_frontend::parse_protocol(&bytes)?;
        for unit in &mut parsed.units {
            let original = |path: &str| {
                let restored = restore_path(path, &project.root);
                if Path::new(&restored).is_absolute() {
                    restored
                } else {
                    directory.join(restored).canonicalize().map_or_else(
                        |_| path.to_owned(),
                        |file| file.to_string_lossy().into_owned(),
                    )
                }
            };
            let relative = |path: &mut String| {
                let restored = original(path);
                if let Ok(path_in_project) = Path::new(&restored).strip_prefix(&project.root) {
                    *path = path_in_project.to_string_lossy().replace('\\', "/");
                } else {
                    *path = restored;
                }
            };
            unit.functions.retain(|function| {
                Path::new(&original(&function.location.file)).starts_with(&project.root)
            });
            unit.structs.retain(|item| {
                Path::new(&original(&item.location.file)).starts_with(&project.root)
            });
            relative(&mut unit.path);
            for function in &mut unit.functions {
                relative(&mut function.location.file);
                for frame in &mut function.macro_chain {
                    relative(&mut frame.location.file);
                }
                for site in function.source_facts.iter_mut().flatten() {
                    use oxidise_ir::Observation;
                    relative(&mut site.location.file);
                    let declarations: Vec<_> = match &mut site.observation {
                        Observation::Call {
                            result, pointers, ..
                        } => result
                            .iter_mut()
                            .chain(pointers.iter_mut().flatten())
                            .collect(),
                        Observation::NullTest { pointer, .. }
                        | Observation::Parameter { pointer, .. }
                        | Observation::Escape { pointer }
                        | Observation::Rebind { pointer, .. } => vec![pointer],
                        Observation::Index {
                            buffer,
                            index,
                            length,
                        } => buffer.iter_mut().chain(index).chain(length).collect(),
                        Observation::Arithmetic { .. } => Vec::new(),
                    };
                    for declaration in declarations {
                        relative(&mut declaration.location.file);
                    }
                }
            }
            for item in &mut unit.structs {
                relative(&mut item.location.file);
            }
        }
        units.extend(oxidise_frontend::to_bundle(&parsed)?.units);
    }
    ensure!(
        units.len() == project.sources.len() && units.iter().all(|unit| unit.failure.is_none()),
        "FR-FE-001: Clang did not successfully return every translation unit"
    );
    Ok(IrBundle::new(units))
}

fn restore_path(path: &str, root: &Path) -> String {
    path.strip_prefix("/project/").map_or_else(
        || path.to_owned(),
        |relative| root.join(relative).display().to_string(),
    )
}

fn save_evidence(
    project: &Project,
    artifact: &Path,
    rust: &Path,
    bundle: &IrBundle,
    facts: &[Evidence],
    plan: &str,
    verification: &Verification,
) -> Result<(Vec<String>, usize)> {
    fs::write(artifact.join("plan.txt"), plan)?;
    fs::write(artifact.join("ir.json"), codec::to_json(bundle)?)?;
    let store = Store::open(&artifact.join("oxidise.sqlite"), &artifact.join("blobs"))?;
    let bundle_hash = store.put_bundle(bundle)?;
    let by_function = facts.iter().fold(
        BTreeMap::<&str, Vec<&Evidence>>::new(),
        |mut index, fact| {
            index.entry(&fact.function_id).or_default().push(fact);
            index
        },
    );
    let mut records = Vec::new();
    let mut seen = BTreeSet::new();
    for function in bundle.units.iter().flat_map(|unit| &unit.functions) {
        if !seen.insert(&function.id) {
            continue;
        }
        let source = project.root.join(&function.location.file);
        let rust_location =
            mapping::declaration(rust, &source, &function.name, function.location.line)
                .map_or_else(
                    || "unmapped".to_owned(),
                    |(file, line)| format!("rust/{}:{line}", file.display()),
                );
        let evidence = by_function
            .get(function.id.as_str())
            .into_iter()
            .flatten()
            .map(|fact| EvidenceRef {
                id: fact.id.clone(),
                kind: match fact.tier {
                    oxidise_analysis::EvidenceTier::Heuristic => "heuristic",
                    oxidise_analysis::EvidenceTier::NeedsHuman => "needs_human",
                }
                .into(),
                summary: fact.summary.clone(),
            })
            .collect();
        records.push(
            DecisionRecord {
                schema_version: String::new(),
                id: oxidise_ir::id::stable_id(
                    "migration",
                    &function.name,
                    &function.location.file,
                    function.location.line,
                    function.location.column,
                ),
                kind: "migration".into(),
                module: function.name.clone(),
                location: Location {
                    c: format!(
                        "{}:{}",
                        source
                            .strip_prefix(&project.root)
                            .unwrap_or(&source)
                            .display(),
                        function.location.line
                    ),
                    rust: rust_location,
                },
                chosen: "Retain the translated C ABI for review".into(),
                alternatives: Vec::new(),
                evidence,
                verification: verification.clone(),
                rule: None,
                tier: Tier::NeedsHuman,
                confidence: 0.0,
                band: Band::Low,
                action: "review".into(),
                supersedes: None,
            }
            .seal(BandThresholds::default())?,
        );
    }
    for record in &records {
        store.append_record(&record.id, &serde_json::to_string(record)?)?;
    }
    let ids = records.iter().map(|record| record.id.clone()).collect();
    let mapped_functions = records
        .iter()
        .filter(|record| record.location.rust != "unmapped")
        .count();
    let mut notes = vec![format!("Stored IR bundle: {bundle_hash}")];
    notes.extend(
        verification
            .checks
            .iter()
            .filter(|(_, check)| {
                matches!(
                    check.status,
                    CheckStatus::Fail | CheckStatus::Incomplete | CheckStatus::NotRun
                )
            })
            .map(|(name, check)| format!("{name}: {} ({})", check.status.label(), check.detail)),
    );
    let report = render(&ReportInput {
        module: project.root.display().to_string(),
        records,
        not_verified: notes,
    })?;
    fs::write(artifact.join("report.json"), report.json)?;
    fs::write(artifact.join("report.md"), report.markdown)?;
    fs::write(artifact.join("report.html"), report.html)?;
    Ok((ids, mapped_functions))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_gate_restores_original_rust_source() {
        let output = tempfile::tempdir().unwrap();
        fs::create_dir(output.path().join("src")).unwrap();
        let module = output.path().join("src/lib.rs");
        let original = "unsafe fn read(p: *const i32) -> i32 { *p }";
        fs::write(&module, original).unwrap();
        let rejection = verify_edit(&module, original, "fn changed() {}", || {
            assert_ne!(fs::read_to_string(&module).unwrap(), original);
            Err(anyhow::anyhow!("test rejected the candidate"))
        })
        .unwrap();
        assert_eq!(rejection.as_deref(), Some("test rejected the candidate"));
        assert_eq!(fs::read_to_string(module).unwrap(), original);
    }
}
