//! User-facing Oxidise command.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Result;
use clap::{Parser, Subcommand};
use oxidise::{bench, init};

mod analyze;
mod bench_cases;
mod layout_cli;
mod local;
mod project;
mod report;
mod verify;

#[derive(Debug, Parser)]
#[command(name = "oxidise")]
struct Cli {
    /// Write machine-readable status to stdout.
    #[arg(long, global = true)]
    json: bool,
    /// Suppress progress text.
    #[arg(long, global = true)]
    quiet: bool,
    /// Raise the tracing filter to debug.
    #[arg(long, global = true)]
    verbose: bool,
    /// Require an offline sandbox for project migration.
    #[arg(long, global = true)]
    no_network: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Capture a build and write `oxidise.toml`.
    Init {
        /// C source file or project directory.
        path: PathBuf,
        /// Record that the capture is containerised.
        #[arg(long)]
        container: bool,
        /// Print the manifest hash and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Analyze the evidence in an existing IR bundle.
    Analyze {
        /// JSON bundle to analyze.
        #[arg(long, conflicts_with = "project")]
        ir: Option<PathBuf>,
        /// Capture and analyze this C project.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Pinned LLVM shim.
        #[arg(long)]
        shim: Option<PathBuf>,
        /// Immutable analysis sandbox image.
        #[arg(long, conflicts_with = "trusted")]
        image: Option<String>,
        /// Allow parsing a trusted local project.
        #[arg(long)]
        trusted: bool,
        /// Store directory for the analyzed bundle.
        #[arg(long)]
        store: Option<PathBuf>,
        /// Analyze without writing to the store.
        #[arg(long)]
        dry_run: bool,
    },
    /// Show a leaves-first migration order.
    Plan {
        /// Existing C project. Defaults to the active project.
        project: Option<PathBuf>,
    },
    /// Translate and build an existing C project.
    Migrate {
        /// Captured C module. A directory selects a project for compatibility.
        target: Option<PathBuf>,
        /// Override the active C project directory.
        #[arg(long)]
        project: Option<PathBuf>,
        /// Show the migration plan without writing artifacts.
        #[arg(long)]
        dry_run: bool,
        /// Migrate only this captured C source. Repeat to select multiple modules.
        #[arg(long)]
        module: Vec<PathBuf>,
        /// New output directory. Defaults to oxidise-migration.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Pinned LLVM shim executable.
        #[arg(long)]
        shim: Option<PathBuf>,
        /// Pinned C2Rust executable.
        #[arg(long, default_value = "c2rust")]
        c2rust: PathBuf,
        /// Immutable local Linux toolchain image ID.
        #[arg(long, conflicts_with = "trusted")]
        image: Option<String>,
        /// Allow compiler and build subprocesses on a trusted local project.
        #[arg(long)]
        trusted: bool,
        /// C translation unit whose main function should become a Rust binary.
        #[arg(long)]
        binary: Option<String>,
        /// Attempt bounded nullable-scalar and explicit unsafe source rewrites.
        #[arg(long, conflicts_with = "level")]
        lift: bool,
        /// 0 keeps the direct translation. 1 attempts verified source lifts (default).
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=1))]
        level: Option<u8>,
        /// Run the original C tests against both C and the linked Rust library.
        #[arg(long)]
        use_rust: bool,
        /// Require original tests, differential, sanitizer, and layout evidence.
        #[arg(long)]
        require_verification: bool,
        /// Project-relative ABI inventory for real C and Rust probes.
        #[arg(long)]
        layout: Option<PathBuf>,
        /// Original C probe executable to compare with the generated binary.
        #[arg(long, requires_all = ["binary", "probe_input"])]
        probe_c: Option<PathBuf>,
        /// File with the bytes sent to both probes.
        #[arg(long, requires = "probe_c")]
        probe_input: Option<PathBuf>,
        /// Local runtime image for the probe pair. Defaults to the build image.
        #[arg(long, requires = "probe_c")]
        probe_image: Option<String>,
    },
    /// Compare two built probes on the same input inside the sandbox.
    VerifyDifferential {
        /// Original C executable.
        #[arg(long)]
        c_probe: PathBuf,
        /// Migrated Rust executable.
        #[arg(long)]
        rust_probe: PathBuf,
        /// Immutable local Linux runtime image ID.
        #[arg(long)]
        image: String,
        /// Read the probe input bytes from this file.
        #[arg(long)]
        input: PathBuf,
        /// Behaviour contract identifier.
        #[arg(long)]
        contract: String,
        /// Input case identifier.
        #[arg(long)]
        case: String,
    },
    /// Compare measured layouts against a declared FFI type inventory.
    VerifyLayout {
        /// JSON target, inventory, and C and Rust probe observations.
        #[arg(long)]
        input: PathBuf,
    },
    /// Render the latest stored Decision Record for one ID.
    Report {
        /// Decision Record ID.
        #[arg(long)]
        record: Option<String>,
        /// Migration directory whose persisted Decision Records form the project report.
        #[arg(long, conflicts_with = "record")]
        project: Option<PathBuf>,
        /// Directory containing the existing SQLite store.
        #[arg(long, default_value = ".")]
        store: PathBuf,
        /// Report document format.
        #[arg(long, value_enum, default_value = "md")]
        format: report::Format,
        /// Render the record without writing to the store.
        #[arg(long)]
        dry_run: bool,
    },
    /// Run the Cargo build gates on one crate directory.
    Verify {
        /// Verify the published crate containing this captured module.
        #[arg(conflicts_with = "crate_dir")]
        module: Option<PathBuf>,
        /// Crate directory with a `Cargo.toml`.
        #[arg(long = "crate", conflicts_with = "project")]
        crate_dir: Option<PathBuf>,
        /// Read the persisted verification result from this migration directory.
        #[arg(long)]
        project: Option<PathBuf>,
    },
    /// Show corpus status or run supplied paired benchmark cases.
    Bench {
        /// JSON case manifest with original, migrated, and direct baseline probes.
        #[arg(long)]
        cases: Option<PathBuf>,
        /// Evaluate captured projects listed in this TOML or JSON manifest.
        #[arg(long, conflicts_with = "cases")]
        manifest: Option<PathBuf>,
        /// Comma-separated release tiers.
        #[arg(long, value_delimiter = ',', default_value = "A,B")]
        tier: Vec<project::evaluation::Tier>,
        /// Installed pinned LLVM shim.
        #[arg(long)]
        shim: Option<PathBuf>,
        /// Installed pinned C2Rust executable.
        #[arg(long, default_value = "c2rust")]
        c2rust: PathBuf,
        /// Immutable toolchain image ID.
        #[arg(long, conflicts_with = "trusted")]
        image: Option<String>,
        /// Evaluate only prepared, trusted local projects.
        #[arg(long)]
        trusted: bool,
    },
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err:#}");
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    if cli.verbose {
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::DEBUG)
            .with_writer(std::io::stderr)
            .try_init();
    }
    match cli.command {
        Commands::Init {
            path,
            container,
            dry_run,
        } => {
            let output = init(&path, container, dry_run)?;
            if !dry_run {
                local::activate(&path)?;
            }
            if cli.json {
                println!(
                    "{{\"hash\":\"{}\",\"dry_run\":{}}}",
                    output.hash, output.dry_run
                );
            } else if !cli.quiet {
                println!("{}", output.hash);
            }
        }
        Commands::Analyze {
            ir,
            project,
            shim,
            image,
            trusted,
            store,
            dry_run,
        } => {
            let report = if let Some(ir) = ir {
                analyze::run(&ir, store.as_deref(), dry_run)?
            } else {
                let trusted = local_execution(cli.no_network, image.as_deref())? || trusted;
                let path = project.map_or_else(local::project, Ok)?;
                let project = project::Project::load(&path)?;
                let shim = local::shim(shim, image.as_deref())?;
                let bundle = project::analyse(&project, &shim, image.as_deref(), trusted)?;
                let default_store = path.join(".oxidise");
                analyze::from_bundle(
                    &bundle,
                    Some(store.as_deref().unwrap_or(&default_store)),
                    dry_run,
                )?
            };
            if cli.json {
                println!("{}", analyze::json(&report));
            } else if !cli.quiet {
                analyze::print(&report);
            }
        }
        Commands::Plan { project } => {
            let path = project.map_or_else(local::project, Ok)?;
            let plan = project::Project::load(&path)?.plan()?;
            if cli.json {
                println!("{}", serde_json::json!({ "plan": plan }));
            } else if !cli.quiet {
                println!("{plan}");
            }
        }
        Commands::Migrate {
            target,
            project,
            dry_run,
            out,
            mut module,
            shim,
            c2rust,
            image,
            trusted,
            binary,
            lift,
            level,
            use_rust,
            require_verification,
            layout,
            probe_c,
            probe_input,
            probe_image,
        } => {
            let trusted = local_execution(cli.no_network && !dry_run, image.as_deref())? || trusted;
            let path = match target {
                Some(path) if project.is_none() && path.is_dir() => path,
                selected => {
                    module.extend(selected);
                    project.map_or_else(local::project, Ok)?
                }
            };
            let out = out.unwrap_or_else(default_output);
            let text = {
                let c = probe_c
                    .filter(|_| !dry_run)
                    .map(std::fs::canonicalize)
                    .transpose()?;
                let mut input_bytes = Vec::new();
                let probe = if let Some(c) = &c {
                    let input = probe_input
                        .as_ref()
                        .ok_or_else(|| anyhow::anyhow!("probe input is required"))?;
                    std::fs::File::open(input)?
                        .take(1024 * 1024 + 1)
                        .read_to_end(&mut input_bytes)?;
                    Some(project::Probe {
                        c,
                        input: &input_bytes,
                        image: probe_image.as_deref().or(image.as_deref()).ok_or_else(|| {
                            anyhow::anyhow!("select a --probe-image or build --image")
                        })?,
                        binary: binary
                            .as_deref()
                            .ok_or_else(|| anyhow::anyhow!("a Rust --binary is required"))?,
                    })
                } else {
                    None
                };
                let shim = if dry_run {
                    PathBuf::new()
                } else {
                    local::shim(shim, image.as_deref())?
                };
                project::migrate(
                    &project::Project::load(&path)?.select(&module)?,
                    project::Options {
                        out: &out,
                        shim: &shim,
                        c2rust: &c2rust,
                        image: image.as_deref(),
                        trusted,
                        binary: binary.as_deref(),
                        probe,
                        lift: lift || level.unwrap_or(1) == 1,
                        use_rust,
                        require_verification,
                        layout: layout.as_deref(),
                        dry_run,
                    },
                )?
            };
            if !cli.quiet {
                if cli.json {
                    println!(
                        "{}",
                        serde_json::json!({ "summary": text, "dry_run": dry_run })
                    );
                } else {
                    print!("{text}");
                }
            }
        }
        Commands::VerifyDifferential {
            c_probe,
            rust_probe,
            image,
            input,
            contract,
            case,
        } => {
            use oxidise_verify::differential::{DifferentialCase, DifferentialOutcome, run};
            let mut input_bytes = Vec::new();
            std::fs::File::open(input)?
                .take(1024 * 1024 + 1)
                .read_to_end(&mut input_bytes)?;
            let c_probe = c_probe.canonicalize()?;
            let rust_probe = rust_probe.canonicalize()?;
            let result = run(DifferentialCase {
                contract_id: &contract,
                id: &case,
                image_id: &image,
                c_executable: &c_probe,
                rust_executable: &rust_probe,
                input: &input_bytes,
                timeout: Duration::from_secs(15),
            });
            let outcome = match &result.outcome {
                DifferentialOutcome::Agreement => serde_json::json!({"outcome": "agreement"}),
                DifferentialOutcome::Mismatch {
                    offset,
                    c_len,
                    rust_len,
                } => serde_json::json!({
                    "outcome": "mismatch", "offset": offset, "c_len": c_len, "rust_len": rust_len,
                }),
                DifferentialOutcome::ExecutionFailure { side, failure } => serde_json::json!({
                    "outcome": "execution_failure", "side": format!("{side:?}"),
                    "reason": failure.to_string(),
                }),
            };
            if !cli.quiet {
                println!(
                    "{}",
                    serde_json::json!({
                        "contract": contract, "case": case, "result": outcome,
                    })
                );
            }
            anyhow::ensure!(
                result.outcome == DifferentialOutcome::Agreement,
                "FR-VER-003: the paired probes did not agree"
            );
        }
        Commands::VerifyLayout { input } => {
            let (result, accepted) = layout_cli::run(&input)?;
            if !cli.quiet {
                println!("{result}");
            }
            anyhow::ensure!(accepted, "FR-VER-006: the measured layouts did not agree");
        }
        Commands::Report {
            record,
            project,
            store,
            format,
            dry_run,
        } => {
            tracing::debug!(dry_run, "reading the stored Decision Record");
            let format = if cli.json {
                report::Format::Json
            } else {
                format
            };
            let document = if let Some(id) = record {
                report::run(&id, &store, format)?
            } else {
                let path = project.unwrap_or_else(default_output);
                report::Run::open(&path)?.render(&path, format)?
            };
            println!("{document}");
        }
        Commands::Verify {
            crate_dir,
            project,
            module,
        } => {
            if crate_dir.is_none() {
                let path = project.unwrap_or_else(default_output);
                let run = report::Run::open(&path)?;
                if let Some(module) = module {
                    run.require_module(&module)?;
                }
                let live = verify::run(&path.join("rust"))?;
                let accepted = run.accepted && live.accepted;
                if cli.json {
                    let mut result = serde_json::to_value(&run.verification)?;
                    result["accepted"] = serde_json::json!(accepted);
                    result["current_cargo"] = verify::json(&live);
                    println!("{result}");
                } else if !cli.quiet {
                    verify::print(&live);
                    for (name, check) in run.verification.checks {
                        println!("{name}: {} ({})", check.status.label(), check.detail);
                    }
                }
                anyhow::ensure!(accepted, "verification rejected {}", path.display());
                return Ok(());
            }
            let crate_dir =
                crate_dir.ok_or_else(|| anyhow::anyhow!("missing Rust crate directory"))?;
            let report = verify::run(&crate_dir)?;
            if cli.json {
                println!("{}", verify::json(&report));
            } else if !cli.quiet {
                verify::print(&report);
            }
            if !report.accepted {
                anyhow::bail!("verification rejected {}", crate_dir.display());
            }
        }
        Commands::Bench {
            cases,
            manifest,
            tier,
            shim,
            c2rust,
            image,
            trusted,
        } => {
            let default = PathBuf::from("benchmarks/corpus/manifest.toml");
            let bundled = manifest.is_none() && cases.is_none() && default.is_file();
            let manifest = manifest.or_else(|| bundled.then_some(default));
            if let Some(path) = manifest {
                let trusted = if bundled {
                    local_execution(cli.no_network, image.as_deref())? || trusted
                } else {
                    trusted
                };
                anyhow::ensure!(
                    !(cli.no_network && trusted),
                    "--no-network requires an image for evaluation"
                );
                let scorecard = project::evaluation::run(
                    &path,
                    &tier,
                    &local::shim(shim, image.as_deref())?,
                    &c2rust,
                    image.as_deref(),
                    trusted,
                )?;
                println!("{}", serde_json::to_string_pretty(&scorecard)?);
            } else if let Some(path) = cases {
                println!("{}", bench_cases::measure(&path)?);
            } else {
                println!("{}", bench()?.text);
            }
        }
    }
    Ok(())
}

fn default_output() -> PathBuf {
    Path::new("oxidise-migration").into()
}

fn local_execution(no_network: bool, image: Option<&str>) -> Result<bool> {
    anyhow::ensure!(
        !no_network || image.is_some(),
        "FR-SEC-009: --no-network requires --image for project commands"
    );
    Ok(image.is_none())
}
