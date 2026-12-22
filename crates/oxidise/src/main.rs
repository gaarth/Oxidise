//! User-facing Oxidise command.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::{Parser, Subcommand};
use oxidise_plan::ModuleNode;

use oxidise::{bench, init, migrate, plan_text};

mod analyze;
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
    /// Do not open a network connection. v1 commands do not open one either way.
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
    Plan,
    /// Run the Box/Vec lift on the demo function.
    Migrate {
        /// Write nothing when set.
        #[arg(long)]
        dry_run: bool,
        /// Destination for the lift summary.
        #[arg(long, default_value = "oxidise-migrate.txt")]
        out: PathBuf,
    },
    /// Render the latest stored Decision Record for one id.
    Report {
        /// Decision Record id.
        #[arg(long)]
        record: String,
        /// Store directory holding `oxidise.sqlite`.
        #[arg(long, default_value = ".")]
        store: PathBuf,
        /// Output form. `--json` selects json.
        #[arg(long, value_enum, default_value = "md")]
        format: report::Format,
        /// Print the report. The command never writes files.
        #[arg(long)]
        dry_run: bool,
    },
    /// Run the cargo build gates on one crate directory.
    Verify {
        /// Crate directory with a `Cargo.toml`.
        #[arg(long = "crate")]
        crate_dir: PathBuf,
    },
    /// Print the corpus licence gap and unmeasured scorecard columns.
    Bench,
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
    if cli.no_network {
        tracing::debug!("network is off");
    }
    match cli.command {
        Commands::Init {
            path,
            container,
            dry_run,
        } => {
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
        Commands::Plan => {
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
        Commands::Migrate { dry_run, out } => {
            let text = migrate(dry_run, &out, true)?;
            if !cli.quiet {
                print!("{text}");
            }
        }
        Commands::Report {
            record,
            store,
            format,
            dry_run: _,
        } => {
            let format = if cli.json {
                report::Format::Json
            } else {
                format
            };
            println!("{}", report::run(&record, &store, format)?);
        }
        Commands::Verify { crate_dir } => {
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
        Commands::Bench => {
            println!("{}", bench()?.text);
        }
    }
    Ok(())
}
