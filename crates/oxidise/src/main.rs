//! User-facing Oxidise command.

use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::Result;
use clap::{Parser, Subcommand};
use oxidise_plan::ModuleNode;

use oxidise::{bench, init, migrate, plan_text};

mod analyze;
mod bench_cases;
mod layout_cli;
mod project;
mod report;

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
        /// Project root.
        path: PathBuf,
        /// Record that the capture is containerised.
        #[arg(long)]
        container: bool,
        /// Capture a missing CMake database in this provisioned image.
        #[arg(long, requires = "container")]
        image: Option<String>,
        /// Print the manifest hash and write nothing.
        #[arg(long)]
        dry_run: bool,
    },
    /// Analyze the evidence in an existing IR bundle.
    Analyze {
        /// JSON bundle to analyze.
        #[arg(long)]
        ir: PathBuf,
        /// Store directory for the analyzed bundle.
        #[arg(long)]
        store: Option<PathBuf>,
        /// Analyze without writing to the store.
        #[arg(long)]
        dry_run: bool,
    },
    /// Show a leaves-first migration order.
    Plan {
        /// Existing C project. Omit to see the planning demo.
        project: Option<PathBuf>,
    },
    /// Translate and build an existing C project.
    Migrate {
        /// Existing C project. Omit to run the lift demo.
        project: Option<PathBuf>,
        /// Show the migration plan without writing artifacts.
        #[arg(long)]
        dry_run: bool,
        /// New output directory, or the summary file for the lift demo.
        #[arg(long)]
        out: Option<PathBuf>,
        /// Pinned LLVM shim executable.
        #[arg(long, default_value = "oxidise-clang-shim")]
        shim: PathBuf,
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
        #[arg(long)]
        lift: bool,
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
    Verify {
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
        record: String,
        /// Directory containing the existing SQLite store.
        #[arg(long, default_value = ".oxidise")]
        store: PathBuf,
        /// Report document format.
        #[arg(long)]
        format: Option<report::Format>,
        /// Render the record without writing to the store.
        #[arg(long)]
        dry_run: bool,
    },
    /// Show the corpus status or run supplied paired benchmark cases.
    Bench {
        /// JSON case manifest with original, migrated, and optional direct C2Rust probes.
        #[arg(long)]
        cases: Option<PathBuf>,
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
            image,
            dry_run,
        } => {
            if let Some(image) = image.filter(|_| !dry_run) {
                project::capture_cmake(&path, &image)?;
            }
            let output = init(&path, container, dry_run)?;
            if cli.json {
                println!(
                    "{{\"hash\":\"{}\",\"dry_run\":{}}}",
                    output.hash, output.dry_run
                );
            } else if !cli.quiet {
                println!("{}", output.hash);
            }
        }
        Commands::Analyze { ir, store, dry_run } => {
            let report = analyze::run(&ir, store.as_deref(), dry_run)?;
            if cli.json {
                println!("{}", analyze::json(&report));
            } else if !cli.quiet {
                analyze::print(&report);
            }
        }
        Commands::Plan {
            project: Some(path),
        } => {
            let plan = project::Project::load(&path)?.plan()?;
            if cli.json {
                println!("{}", serde_json::json!({ "plan": plan }));
            } else if !cli.quiet {
                println!("{plan}");
            }
        }
        Commands::Plan { project: None } => {
            let nodes = vec![
                ModuleNode {
                    name: "leaf".to_string(),
                    depends_on: vec![],
                    loc: 10,
                    unsafe_count: 0,
                    unsupported: vec![],
                },
                ModuleNode {
                    name: "root".to_string(),
                    depends_on: vec!["leaf".to_string()],
                    loc: 20,
                    unsafe_count: 1,
                    unsupported: vec![],
                },
            ];
            let text = plan_text(&nodes);
            let again = plan_text(&nodes);
            if text != again {
                anyhow::bail!("FR-CLI-003: plan text changed between two runs");
            }
            println!("{text}");
        }
        Commands::Migrate {
            project,
            dry_run,
            out,
            shim,
            c2rust,
            image,
            trusted,
            binary,
            lift,
            probe_c,
            probe_input,
            probe_image,
        } => {
            anyhow::ensure!(
                !(cli.no_network && trusted && !dry_run),
                "FR-SEC-009: --no-network requires an image for project migration"
            );
            let text = if let Some(path) = project {
                let out = out.unwrap_or_else(|| PathBuf::from("oxidise-migration"));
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
                project::migrate(
                    &project::Project::load(&path)?,
                    project::Options {
                        out: &out,
                        shim: &shim,
                        c2rust: &c2rust,
                        image: image.as_deref(),
                        trusted,
                        binary: binary.as_deref(),
                        probe,
                        lift,
                        dry_run,
                    },
                )?
            } else {
                anyhow::ensure!(
                    probe_input.is_none(),
                    "paired verification requires a C project"
                );
                let out = out.unwrap_or_else(|| PathBuf::from("oxidise-migrate.txt"));
                migrate(dry_run, &out, true)?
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
        Commands::Verify {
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
            store,
            format,
            dry_run,
        } => {
            tracing::debug!(dry_run, "reading the stored Decision Record");
            let document = report::run(&record, &store, format, cli.json)?;
            print!("{document}");
        }
        Commands::Bench { cases: Some(path) } => {
            println!("{}", bench_cases::measure(&path)?);
        }
        Commands::Bench { cases: None } => {
            println!("{}", bench()?.text);
        }
    }
    Ok(())
}
