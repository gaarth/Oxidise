use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Result, ensure};
use oxidise_ingest::BuildSystem;
use oxidise_report::{Check, CheckStatus};

use super::{Execution, Probe, Project, paired_gate};

pub(super) mod layout;

const NAMES: [&str; 5] = [
    "original_c_tests",
    "mixed_tests",
    "differential",
    "sanitizer",
    "layout",
];

pub(super) struct Requests<'a> {
    pub probe: Option<&'a Probe<'a>>,
    pub use_rust: bool,
    pub layout: Option<&'a Path>,
}

pub(super) fn unrun(reason: &str) -> BTreeMap<String, Check> {
    NAMES
        .into_iter()
        .map(|name| (name.into(), check(CheckStatus::NotRun, reason)))
        .collect()
}

pub(super) fn run(
    project: &Project,
    execution: &Execution<'_>,
    rust: &Path,
    bundle: &oxidise_ir::IrBundle,
    requests: &Requests<'_>,
) -> BTreeMap<String, Check> {
    let mut results = unrun("no input selected");
    if requests.use_rust {
        results.insert(
            "original_c_tests".into(),
            outcome(test_project(project, execution, rust, Mode::Original)),
        );
        results.insert(
            "mixed_tests".into(),
            outcome(test_project(project, execution, rust, Mode::Mixed)),
        );
        results.insert(
            "sanitizer".into(),
            outcome(test_project(project, execution, rust, Mode::Sanitized)),
        );
    }
    if let Some(probe) = requests.probe {
        results.insert(
            "differential".into(),
            outcome(
                paired_gate(execution.stage, probe)
                    .map(|()| "original and migrated probes agreed on the supplied input".into()),
            ),
        );
    }
    if let Some(path) = requests.layout {
        let result = layout::measure(project, execution, rust, bundle, path)
            .unwrap_or_else(|error| failed(&error));
        results.insert("layout".into(), result);
    }
    results
}

pub(super) fn accept(
    results: &BTreeMap<String, Check>,
    requests: &Requests<'_>,
    all: bool,
) -> bool {
    let required = [
        requests.use_rust,
        requests.use_rust,
        requests.probe.is_some(),
        requests.use_rust,
        requests.layout.is_some(),
    ];
    NAMES.iter().zip(required).all(|(name, selected)| {
        !(all || selected)
            || results.get(*name).is_some_and(|check| {
                check.status == CheckStatus::Pass
                    || (*name == "layout" && check.status == CheckStatus::NotApplicable)
            })
    })
}

pub(super) fn failed(error: &anyhow::Error) -> Check {
    check(CheckStatus::Fail, &format!("{error:#}"))
}

fn outcome(result: Result<String>) -> Check {
    match result {
        Ok(detail) => check(CheckStatus::Pass, &detail),
        Err(error) => failed(&error),
    }
}

fn check(status: CheckStatus, detail: &str) -> Check {
    Check {
        status,
        detail: detail.into(),
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Original,
    Mixed,
    Sanitized,
}

impl Mode {
    fn directory(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Mixed => "mixed",
            Self::Sanitized => "sanitized",
        }
    }
}

fn test_project(
    project: &Project,
    execution: &Execution<'_>,
    rust: &Path,
    mode: Mode,
) -> Result<String> {
    let build = tempfile::Builder::new()
        .prefix(mode.directory())
        .tempdir_in(execution.stage)?;
    super::prepare_container_access(build.path())?;
    let install = execution.path(build.path());
    let library = execution.stage.join("cargo-target/debug/librust.a");
    let use_rust = matches!(mode, Mode::Mixed);
    let sanitize = matches!(mode, Mode::Sanitized);
    if use_rust {
        ensure!(
            library.is_file(),
            "generated Rust crate has no static C ABI library"
        );
        ensure!(
            rust.join("Cargo.toml").is_file(),
            "generated Rust crate has no manifest"
        );
    }
    let flags = "-O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all";
    match project.system {
        BuildSystem::Cmake => {
            let mut args = vec![
                "-S".into(),
                execution.path(&project.root),
                "-B".into(),
                install.clone(),
                "-G".into(),
                "Ninja".into(),
                "-DCMAKE_C_COMPILER=clang".into(),
                format!("-DOXIDISE_USE_RUST={}", if use_rust { "ON" } else { "OFF" }),
            ];
            if use_rust {
                args.push(format!(
                    "-DOXIDISE_RUST_LIBRARY={}",
                    execution.path(&library)
                ));
            }
            if sanitize {
                args.push(format!("-DCMAKE_C_FLAGS={flags}"));
            }
            execution.checked("cmake", &args, &project.root)?;
            if use_rust {
                let cache = fs::read_to_string(build.path().join("CMakeCache.txt"))?;
                ensure!(
                    !cache.contains("OXIDISE_USE_RUST:UNINITIALIZED")
                        && !cache.contains("OXIDISE_RUST_LIBRARY:UNINITIALIZED"),
                    "project CMake must consume OXIDISE_USE_RUST and OXIDISE_RUST_LIBRARY"
                );
            }
            execution.checked("cmake", &["--build".into(), install.clone()], &project.root)?;
            let tests = execution.checked(
                "ctest",
                &[
                    "--test-dir".into(),
                    install,
                    "--no-tests=error".into(),
                    "--output-on-failure".into(),
                ],
                &project.root,
            )?;
            Ok(String::from_utf8_lossy(&tests).trim().to_owned())
        }
        BuildSystem::Make => {
            let mut args = vec![
                "-f".into(),
                execution.path(&project.root.join("Makefile")),
                format!("OXIDISE_SOURCE={}", execution.path(&project.root)),
                format!("OXIDISE_USE_RUST={}", u8::from(use_rust)),
                "CC=clang".into(),
            ];
            if use_rust {
                args.push(format!("OXIDISE_RUST_LIBRARY={}", execution.path(&library)));
                // The project declares the mixed target explicitly instead of silently reusing C.
                args.push("check-rust".into());
            } else {
                args.push("check".into());
            }
            if sanitize {
                args.push(format!("CFLAGS={flags}"));
                args.push(format!("LDFLAGS={flags}"));
            }
            let tests = execution.checked("make", &args, build.path())?;
            Ok(String::from_utf8_lossy(&tests).trim().to_owned())
        }
        _ => anyhow::bail!("original test integration requires a supported CMake or Make project"),
    }
}
