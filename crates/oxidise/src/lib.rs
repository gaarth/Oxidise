//! The `oxidise` binary's library surface: init, plan, migrate, and the corpus gap.

#![deny(missing_docs)]

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use oxidise_ingest::{
    BuildSystem, detect_build_system, init_autotools_project, init_bazel_project, init_c_file,
    init_cmake_project, init_make_project, init_meson_project, init_project, manifest_hash,
    write_manifest,
};
use oxidise_l0::{C2RUST_COMMIT, C2RustBackend, L0Engine, cargo_check_layout};
use oxidise_ladder::{apply_box_vec, apply_transactional};
use oxidise_plan::{ModuleNode, plan};

/// Report from `oxidise init`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitOutput {
    /// Manifest hash. Two runs with the same inputs match.
    pub hash: String,
    /// Detected build system.
    pub system: BuildSystem,
    /// True when the manifest file was left unwritten.
    pub dry_run: bool,
}

/// Captures a project. `--dry-run` returns the hash and writes nothing.
pub fn init(path: &Path, container: bool, dry_run: bool) -> Result<InitOutput> {
    let path = path
        .canonicalize()
        .context("opening the C source or project")?;
    let (root, manifest) = if path.is_file() {
        ensure!(
            path.extension().is_some_and(|ext| ext == "c"),
            "expected a .c file"
        );
        let root = path
            .parent()
            .context("C source requires a parent directory")?;
        (root, init_c_file(&path, container, dry_run))
    } else {
        let manifest = if !dry_run && !path.join("compile_commands.json").is_file() {
            match detect_build_system(&path) {
                BuildSystem::Cmake => init_cmake_project(&path, container),
                BuildSystem::Make => init_make_project(&path, container),
                BuildSystem::Meson => init_meson_project(&path, container),
                BuildSystem::Autotools => init_autotools_project(&path, container),
                BuildSystem::Bazel => init_bazel_project(&path, container),
                _ => init_project(&path, container),
            }
        } else {
            init_project(&path, container)
        };
        (path.as_path(), manifest)
    };
    let manifest = manifest.context("FR-ING-010")?;
    let hash = manifest_hash(&manifest)?;
    write_manifest(root, &manifest, dry_run)?;
    Ok(InitOutput {
        hash,
        system: manifest.build.system,
        dry_run,
    })
}

/// Prints a leaves-first plan. The text is a function of the module list only.
pub fn plan_text(nodes: &[ModuleNode]) -> String {
    let migration = plan(nodes);
    let mut lines = Vec::new();
    lines.push("order:".to_string());
    lines.extend(migration.order.iter().map(|name| format!("  {name}")));
    lines.push("cycles:".to_string());
    for cycle in &migration.cycles {
        lines.push(format!("  {}", cycle.join(",")));
    }
    lines.push("blocked:".to_string());
    for blocked in &migration.blocked {
        lines.push(format!("  {} {}", blocked.name, blocked.reason));
    }
    lines.join("\n")
}

/// Applies the Box/Vec rule when its precondition holds.
///
/// `dry_run` leaves `out` untouched. A failing test rolls the rewrite back and writes nothing.
pub fn migrate(dry_run: bool, out: &Path, tests_pass: bool) -> Result<String> {
    let function = sample_function();
    let result = apply_transactional(&function, "FR-L1-001", apply_box_vec, |_| tests_pass);
    match result {
        Ok(updated) => {
            let text = format!("{} {}\n", updated.name, updated.lifts.len());
            if !dry_run {
                if let Some(parent) = out.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(out, &text)?;
            }
            Ok(text)
        }
        Err(err) => {
            bail!("FR-L1-100: {err}");
        }
    }
}

fn sample_function() -> oxidise_ir::Function {
    oxidise_ir::Function {
        id: "demo".to_string(),
        name: "demo".to_string(),
        location: oxidise_ir::SourceLocation {
            file: "demo.c".to_string(),
            line: 1,
            column: 1,
        },
        parameters: vec![],
        return_type: "int".to_string(),
        blocks: vec![],
        macro_chain: vec![],
        memory_ops: vec![oxidise_ir::MemoryOp::Alloc {
            id: "a".to_string(),
            target: "p".to_string(),
            shape: oxidise_ir::AllocShape::Object,
            freed: true,
        }],
        pointers: vec![],
        lifts: vec![],
        unsafe_blocks: vec![],
        source_facts: None,
    }
}

/// Corpus gap and the unmeasured scorecard columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BenchReport {
    /// Lines the command prints.
    pub text: String,
}

/// Prints the licence gap. Rates stay `not measured` until a corpus exists.
pub fn bench() -> Result<BenchReport> {
    let manifest = include_str!("../../../benchmarks/corpus/manifest.toml");
    let mut lines = vec![manifest.trim().to_string()];
    lines.push("compile rate: not measured".to_string());
    lines.push("test rate: not measured".to_string());
    lines.push("unsafe density: not measured".to_string());
    lines.push("layout mismatches: not measured".to_string());
    lines.push(format!("baseline c2rust {C2RUST_COMMIT}: not measured"));
    Ok(BenchReport {
        text: lines.join("\n"),
    })
}

/// Layout probe plus the pinned engine. The engine error is returned, not treated as success.
pub fn walking_skeleton(dir: &Path) -> Result<()> {
    cargo_check_layout(&dir.join("layout")).context("FR-L0-003")?;
    let source = dir.join("demo.c");
    fs::write(
        &source,
        "int oxidise_demo(int input) { return input + 1; }\n",
    )?;
    let database = serde_json::json!([{
        "directory": dir,
        "file": source,
        "arguments": ["clang", "-c", source],
    }]);
    let commands = dir.join("compile_commands.json");
    fs::write(&commands, serde_json::to_vec(&database)?)?;
    let backend = C2RustBackend {
        program: PathBuf::from("c2rust"),
    };
    backend
        .translate(&oxidise_l0::TranslateRequest {
            compile_commands: commands,
            project_root: dir.to_path_buf(),
            sources: vec![source],
            out_dir: dir.join("out"),
        })
        .map(|_| ())
        .map_err(|err| anyhow::anyhow!(err))
}

/// Directory for a throwaway layout probe. The directory is created.
pub fn scratch_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("oxidise-{label}-{nanos}"));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxidise_plan::ModuleNode;

    #[test]
    fn dry_run_init_and_migrate_write_nothing() {
        let root = scratch_dir("init");
        fs::write(root.join("Makefile"), "check:\n\ttrue\n").unwrap();
        let output = init(&root, true, true).unwrap();
        assert!(output.dry_run);
        assert!(!root.join("oxidise.toml").exists());
        let again = init(&root, true, true).unwrap();
        assert_eq!(output.hash, again.hash);
        let out = root.join("migrate.txt");
        let text = migrate(true, &out, true).unwrap();
        assert!(text.contains("demo 1"));
        assert!(!out.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn plan_text_is_stable_and_bench_names_the_gap() {
        let nodes = vec![ModuleNode {
            name: "leaf".to_string(),
            depends_on: vec![],
            loc: 4,
            unsafe_count: 0,
            unsupported: vec!["setjmp".to_string()],
        }];
        assert_eq!(plan_text(&nodes), plan_text(&nodes));
        let report = bench().unwrap();
        assert!(report.text.contains("not measured"));
        assert!(report.text.contains("licence"));
        assert!(report.text.contains("e9ccd715"));
        assert!(!report.text.contains("99%"));
    }
}
