//! Build capture: manifests, compile commands, and project graphs.

#![deny(missing_docs)]

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use blake3::Hasher;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Ingest failure. A missing generator is an error that names FR-ING-002, not an empty success.
#[derive(Debug, Error)]
pub enum IngestError {
    /// The manifest TOML or its required fields are wrong.
    #[error("FR-ING-010: {detail}")]
    Manifest {
        /// What failed validation.
        detail: String,
    },
    /// A compile command could not be read.
    #[error("FR-ING-001: {path}: {detail}")]
    Command {
        /// File the command was for.
        path: String,
        /// Why it is invalid.
        detail: String,
    },
    /// The project could not be read.
    #[error("FR-ING-001: {detail}")]
    Io {
        /// OS error text.
        detail: String,
    },
}

/// Build system `init` detected, or `unknown` when no marker file exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildSystem {
    /// `CMakeLists.txt`.
    Cmake,
    /// `Makefile`.
    Make,
    /// `meson.build`.
    Meson,
    /// `configure.ac`.
    Autotools,
    /// `BUILD` or `WORKSPACE`.
    Bazel,
    /// No supported marker.
    Unknown,
}

/// Validated `oxidise.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Project name and root.
    pub project: ProjectSection,
    /// Paths excluded from migration.
    pub scope: ScopeSection,
    /// How the project is built and tested.
    pub build: BuildSection,
    /// Compiler facts. Sizes stay empty when the probe did not run.
    pub toolchain: ToolchainSection,
    /// v1 has no model client. The policy field is `none`.
    pub model: ModelSection,
    /// Commands that were missing or invalid. An empty command list is not success by itself.
    #[serde(default)]
    pub invalid: Vec<String>,
}

/// `[project]` in `oxidise.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectSection {
    /// Manifest name.
    pub name: String,
    /// Absolute or project root path.
    pub root: String,
}

/// `[scope]` in `oxidise.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScopeSection {
    /// Directory prefixes excluded by default, including `third_party/` and `vendor/`.
    pub exclude: Vec<String>,
}

/// `[build]` in `oxidise.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildSection {
    /// Detected build system.
    pub system: BuildSystem,
    /// Path to `compile_commands.json`, relative to the root when the file exists.
    pub compile_commands: String,
    /// Command that runs the project's tests, when one was found.
    #[serde(default)]
    pub test_command: Option<String>,
    /// True when `init` was asked to record a containerised capture.
    pub container: bool,
}

/// `[toolchain]` in `oxidise.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolchainSection {
    /// Compiler argv0, or empty when no command was parsed.
    pub compiler: String,
    /// Version text from the compiler, or empty when it was not run.
    pub version: String,
    /// Target triple from a `-target` flag, or empty.
    pub triple: String,
    /// `ILP32` when `-m32` is present, otherwise `LP64` for a parsed command, otherwise empty.
    pub data_model: String,
    /// `big` or `little` when a triple was parsed, otherwise empty.
    pub endianness: String,
    /// `sizeof` results from a compiler probe. Empty when the probe did not run.
    #[serde(default)]
    pub sizes: BTreeMap<String, u64>,
}

/// `[model]` in `oxidise.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSection {
    /// `none` in v1. The binary does not call a model.
    pub policy: String,
}

/// One parsed compile command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileCommand {
    /// Working directory from the database.
    pub directory: PathBuf,
    /// Source file.
    pub file: PathBuf,
    /// Argument vector. A `command` string is split on whitespace.
    pub arguments: Vec<String>,
}

/// Library and include graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectGraph {
    /// Source files and headers.
    pub nodes: Vec<GraphNode>,
    /// Include edges.
    pub edges: Vec<GraphEdge>,
}

/// A file in [`ProjectGraph`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphNode {
    /// Project-relative path.
    pub id: String,
    /// `tu` or `header`.
    pub kind: String,
}

/// An include edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GraphEdge {
    /// File that contains the include.
    pub from: String,
    /// Included file name.
    pub to: String,
    /// Always `include` in v1.
    pub kind: String,
}

/// Result of reading or generating compile commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// Commands that parsed.
    pub commands: Vec<CompileCommand>,
    /// Invalid entries and missing tools.
    pub invalid: Vec<String>,
    /// Set for Meson, Autotools, or Bazel when the tool is absent. The requirement stays open.
    pub dated_exception: Option<String>,
}

const EXCEPTION_DATE: &str = "2026-12-14";

/// Reads `oxidise.toml` and checks the required fields.
pub fn load_manifest(text: &str) -> Result<Manifest, IngestError> {
    let manifest: Manifest = toml::from_str(text).map_err(|err| IngestError::Manifest {
        detail: err.to_string(),
    })?;
    validate(&manifest)?;
    Ok(manifest)
}

/// Checks the name and the default exclusions.
pub fn validate(manifest: &Manifest) -> Result<(), IngestError> {
    if manifest.project.name.is_empty() {
        return Err(IngestError::Manifest {
            detail: "project.name is empty".to_string(),
        });
    }
    if manifest.model.policy.is_empty() {
        return Err(IngestError::Manifest {
            detail: "model.policy is empty".to_string(),
        });
    }
    for required in ["third_party/", "vendor/"] {
        if !manifest.scope.exclude.iter().any(|item| item == required) {
            return Err(IngestError::Manifest {
                detail: format!("scope.exclude is missing {required}"),
            });
        }
    }
    Ok(())
}

/// True when `path` is under an excluded prefix.
pub fn in_scope(manifest: &Manifest, path: &str) -> bool {
    let normalised = path.replace('\\', "/");
    !manifest
        .scope
        .exclude
        .iter()
        .any(|prefix| normalised.starts_with(prefix) || normalised.contains(&format!("/{prefix}")))
}

/// BLAKE3 of the canonical JSON form of the manifest.
pub fn manifest_hash(manifest: &Manifest) -> Result<String, IngestError> {
    let bytes = serde_json::to_vec(manifest).map_err(|err| IngestError::Manifest {
        detail: err.to_string(),
    })?;
    let mut hasher = Hasher::new();
    hasher.update(&bytes);
    Ok(hasher.finalize().to_hex().to_string())
}

/// Writes `oxidise.toml` unless `dry_run` is set. The returned text is the file body either way.
pub fn write_manifest(
    root: &Path,
    manifest: &Manifest,
    dry_run: bool,
) -> Result<String, IngestError> {
    validate(manifest)?;
    let text = render_manifest(manifest);
    if !dry_run {
        let path = root.join("oxidise.toml");
        fs::write(&path, &text).map_err(|err| IngestError::Io {
            detail: format!("writing {}: {err}", path.display()),
        })?;
    }
    Ok(text)
}

/// Detects the build system from marker files. CMake wins when several exist.
pub fn detect_build_system(root: &Path) -> BuildSystem {
    if root.join("CMakeLists.txt").is_file() {
        BuildSystem::Cmake
    } else if root.join("Makefile").is_file() {
        BuildSystem::Make
    } else if root.join("meson.build").is_file() {
        BuildSystem::Meson
    } else if root.join("configure.ac").is_file() {
        BuildSystem::Autotools
    } else if root.join("WORKSPACE").is_file() || root.join("BUILD").is_file() {
        BuildSystem::Bazel
    } else {
        BuildSystem::Unknown
    }
}

/// Builds a manifest for `root`. Compile commands are parsed or recorded in `invalid`.
pub fn init_project(root: &Path, container: bool) -> Result<Manifest, IngestError> {
    let system = detect_build_system(root);
    let capture = capture_commands(root, system)?;
    Ok(manifest_from_capture(
        root,
        container,
        system,
        capture,
        "compile_commands.json",
    ))
}

/// Capture one C file without overwriting a project's compilation database.
pub fn init_c_file(file: &Path, container: bool, dry_run: bool) -> Result<Manifest, IngestError> {
    const DATABASE: &str = ".oxidise/standalone-compile-commands.json";
    let root = file.parent().ok_or_else(|| IngestError::Io {
        detail: "C source requires a parent directory".into(),
    })?;
    let database = serde_json::json!([{
        "directory": root,
        "file": file,
        "arguments": ["clang", "-c", file],
    }])
    .to_string();
    if !dry_run {
        let path = root.join(DATABASE);
        fs::create_dir_all(root.join(".oxidise"))
            .and_then(|()| fs::write(path, &database))
            .map_err(|err| IngestError::Io {
                detail: err.to_string(),
            })?;
    }
    Ok(manifest_from_capture(
        root,
        container,
        BuildSystem::Unknown,
        parse_compile_commands(&database),
        DATABASE,
    ))
}

/// Capture the default Make target with Bear when no database has been exported.
pub fn init_make_project(root: &Path, container: bool) -> Result<Manifest, IngestError> {
    const DATABASE: &str = ".oxidise/make-compile-commands.json";
    let run = || -> std::io::Result<_> {
        fs::create_dir_all(root.join(".oxidise"))?;
        Command::new("bear")
            .args(["--output", DATABASE, "--", "make", "-B"])
            .current_dir(root)
            .env("PATH", llvm_tool_path()?)
            .output()
    };
    let output = run().map_err(|err| IngestError::Io {
        detail: format!("FR-ING-002: install Bear to capture the Make build: {err}"),
    })?;
    if !output.status.success() {
        return Err(IngestError::Io {
            detail: format!(
                "FR-ING-002: Bear/Make failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        });
    }
    let text = fs::read_to_string(root.join(DATABASE)).map_err(|err| IngestError::Io {
        detail: format!("FR-ING-002: reading Make compilation database: {err}"),
    })?;
    let capture = parse_compile_commands(&text);
    if capture.commands.is_empty() {
        return Err(IngestError::Io {
            detail: "FR-ING-002: the default Make target compiled no files".into(),
        });
    }
    Ok(manifest_from_capture(
        root,
        container,
        BuildSystem::Make,
        capture,
        DATABASE,
    ))
}

/// Resolve the compiler search path for child processes, with LLVM_PREFIX as an optional override.
pub fn llvm_tool_path() -> std::io::Result<std::ffi::OsString> {
    let prefix = env::var_os("LLVM_PREFIX")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/opt/llvm"));
    let bin = prefix.join("bin");
    let path = env::var_os("PATH").unwrap_or_default();
    if bin.is_dir() {
        env::join_paths(std::iter::once(bin).chain(env::split_paths(&path)))
            .map_err(std::io::Error::other)
    } else {
        Ok(path)
    }
}

/// Generates a Ninja compilation database for CMake projects without a root database.
pub fn init_cmake_project(root: &Path, container: bool) -> Result<Manifest, IngestError> {
    const BUILD_DIR: &str = ".oxidise/cmake-capture";
    const DATABASE: &str = ".oxidise/cmake-capture/compile_commands.json";
    let build = root.join(BUILD_DIR);
    let path = llvm_tool_path().map_err(|err| IngestError::Io {
        detail: err.to_string(),
    })?;
    let output = std::process::Command::new("cmake")
        .arg("-S")
        .arg(root)
        .arg("-B")
        .arg(&build)
        .args(["-G", "Ninja", "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON"])
        .env("PATH", path)
        .output()
        .map_err(|err| IngestError::Io {
            detail: format!("FR-ING-002: launching CMake: {err}"),
        })?;
    if !output.status.success() {
        return Err(IngestError::Io {
            detail: format!(
                "FR-ING-002: CMake configure failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        });
    }
    let text = fs::read_to_string(root.join(DATABASE)).map_err(|err| IngestError::Io {
        detail: format!("FR-ING-002: reading CMake compilation database: {err}"),
    })?;
    let capture = parse_compile_commands(&text);
    Ok(manifest_from_capture(
        root,
        container,
        BuildSystem::Cmake,
        capture,
        DATABASE,
    ))
}

fn run_capture_step(root: &Path, step: &str, command: &mut Command) -> Result<(), IngestError> {
    let path = llvm_tool_path().map_err(|err| IngestError::Io {
        detail: err.to_string(),
    })?;
    let output = command
        .current_dir(root)
        .env("PATH", path)
        .output()
        .map_err(|err| IngestError::Io {
            detail: format!("FR-ING-002: launching {step}: {err}"),
        })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(IngestError::Io {
            detail: format!(
                "FR-ING-002: {step} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        })
    }
}

fn captured_manifest(
    root: &Path,
    container: bool,
    system: BuildSystem,
    database: &str,
) -> Result<Manifest, IngestError> {
    let text = fs::read_to_string(root.join(database)).map_err(|err| IngestError::Io {
        detail: format!("FR-ING-002: reading {database}: {err}"),
    })?;
    let capture = parse_compile_commands(&text);
    if capture.commands.is_empty() {
        return Err(IngestError::Io {
            detail: format!("FR-ING-002: {database} lists no compile commands"),
        });
    }
    Ok(manifest_from_capture(
        root, container, system, capture, database,
    ))
}

/// Configures a Meson project in a private build directory and reads its native database.
pub fn init_meson_project(root: &Path, container: bool) -> Result<Manifest, IngestError> {
    const BUILD_DIR: &str = ".oxidise/meson-capture";
    const DATABASE: &str = ".oxidise/meson-capture/compile_commands.json";
    let build = root.join(BUILD_DIR);
    if build.exists() {
        fs::remove_dir_all(&build).map_err(|err| IngestError::Io {
            detail: format!("clearing {BUILD_DIR}: {err}"),
        })?;
    }
    run_capture_step(
        root,
        "Meson setup",
        Command::new("meson").args(["setup", BUILD_DIR]),
    )?;
    captured_manifest(root, container, BuildSystem::Meson, DATABASE)
}

/// Configures an Autotools project out of tree and captures its Make build with Bear.
///
/// A project without a generated `configure` script is bootstrapped with `autoreconf -fi`,
/// which writes the generated build files into the source tree.
pub fn init_autotools_project(root: &Path, container: bool) -> Result<Manifest, IngestError> {
    const BUILD_DIR: &str = ".oxidise/autotools-capture";
    const DATABASE: &str = ".oxidise/autotools-capture/compile_commands.json";
    if !root.join("configure").is_file() {
        run_capture_step(root, "autoreconf", Command::new("autoreconf").arg("-fi"))?;
    }
    let build = root.join(BUILD_DIR);
    fs::create_dir_all(&build).map_err(|err| IngestError::Io {
        detail: err.to_string(),
    })?;
    run_capture_step(
        &build,
        "configure",
        Command::new("sh").arg(root.join("configure")),
    )?;
    run_capture_step(
        &build,
        "Bear/Make",
        Command::new("bear").args(["--output", "compile_commands.json", "--", "make", "-B"]),
    )?;
    captured_manifest(root, container, BuildSystem::Autotools, DATABASE)
}

/// Extracts C compile actions from a Bazel workspace with `bazel aquery`.
pub fn init_bazel_project(root: &Path, container: bool) -> Result<Manifest, IngestError> {
    const DATABASE: &str = ".oxidise/bazel-compile-commands.json";
    let path = llvm_tool_path().map_err(|err| IngestError::Io {
        detail: err.to_string(),
    })?;
    let output = Command::new("bazel")
        .args([
            "aquery",
            "--output=jsonproto",
            "mnemonic(\"CppCompile\", //...)",
        ])
        .current_dir(root)
        .env("PATH", path)
        .output()
        .map_err(|err| IngestError::Io {
            detail: format!("FR-ING-002: launching Bazel: {err}"),
        })?;
    if !output.status.success() {
        return Err(IngestError::Io {
            detail: format!(
                "FR-ING-002: Bazel aquery failed: {}",
                String::from_utf8_lossy(&output.stderr)
            ),
        });
    }
    let database = bazel_compile_commands(root, &output.stdout)?;
    fs::create_dir_all(root.join(".oxidise"))
        .and_then(|()| fs::write(root.join(DATABASE), database))
        .map_err(|err| IngestError::Io {
            detail: err.to_string(),
        })?;
    captured_manifest(root, container, BuildSystem::Bazel, DATABASE)
}

/// Converts `bazel aquery --output=jsonproto` compile actions into a compilation database.
///
/// Each action's source is the argument after `-c`. Paths stay relative to the workspace
/// root, where Bazel's `bazel-out` convenience link resolves generated inputs.
pub fn bazel_compile_commands(root: &Path, aquery: &[u8]) -> Result<String, IngestError> {
    let value: serde_json::Value =
        serde_json::from_slice(aquery).map_err(|err| IngestError::Io {
            detail: format!("FR-ING-002: decoding Bazel aquery output: {err}"),
        })?;
    let entries: Vec<_> = value["actions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|action| action["mnemonic"] == "CppCompile")
        .filter_map(|action| {
            let arguments: Vec<&str> = action["arguments"]
                .as_array()?
                .iter()
                .filter_map(serde_json::Value::as_str)
                .collect();
            let file = arguments
                .windows(2)
                .find_map(|pair| (pair[0] == "-c").then_some(pair[1]))?;
            Path::new(file)
                .extension()
                .is_some_and(|ext| ext == "c")
                .then(|| {
                    serde_json::json!({
                        "directory": root,
                        "file": file,
                        "arguments": arguments,
                    })
                })
        })
        .collect();
    serde_json::to_string(&entries).map_err(|err| IngestError::Io {
        detail: err.to_string(),
    })
}

fn manifest_from_capture(
    root: &Path,
    container: bool,
    system: BuildSystem,
    capture: Capture,
    database: &str,
) -> Manifest {
    let test_command = discover_test_command(root, system);
    let toolchain = toolchain_from(&capture.commands);
    let mut invalid = capture.invalid;
    if let Some(exception) = capture.dated_exception {
        invalid.push(exception);
    }
    if toolchain.sizes.is_empty() && !capture.commands.is_empty() {
        invalid.push("FR-ING-003: size probe did not run".to_string());
    }
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("project");
    Manifest {
        project: ProjectSection {
            name: name.to_string(),
            root: root.display().to_string(),
        },
        scope: ScopeSection {
            exclude: vec!["third_party/".to_string(), "vendor/".to_string()],
        },
        build: BuildSection {
            system,
            compile_commands: database.to_string(),
            test_command,
            container,
        },
        toolchain,
        model: ModelSection {
            policy: "none".to_string(),
        },
        invalid,
    }
}

/// Parses an existing database or records why generation did not run.
pub fn capture_commands(root: &Path, system: BuildSystem) -> Result<Capture, IngestError> {
    let database = root.join("compile_commands.json");
    if database.is_file() {
        let text = fs::read_to_string(&database).map_err(|err| IngestError::Io {
            detail: err.to_string(),
        })?;
        return Ok(parse_compile_commands(&text));
    }
    match system {
        BuildSystem::Cmake => missing_tool("cmake", false),
        BuildSystem::Make => missing_tool("make", false),
        BuildSystem::Meson => missing_tool("meson", true),
        BuildSystem::Autotools => missing_tool("autoreconf", true),
        BuildSystem::Bazel => missing_tool("bazel", true),
        BuildSystem::Unknown => Ok(Capture {
            commands: vec![],
            invalid: vec![
                "FR-ING-002: no build-system marker and no compile_commands.json".to_string(),
            ],
            dated_exception: None,
        }),
    }
}

fn missing_tool(tool: &str, dated: bool) -> Result<Capture, IngestError> {
    let present = Command::new(tool).arg("--version").output().is_ok();
    if present && tool_runs(tool) {
        return Ok(Capture {
            commands: vec![],
            invalid: vec![format!(
                "FR-ING-002: {tool} is on PATH but this init did not generate compile_commands.json; pass an existing database"
            )],
            dated_exception: None,
        });
    }
    let message = format!("FR-ING-002: {tool} is not available");
    Ok(Capture {
        commands: vec![],
        invalid: vec![message.clone()],
        dated_exception: dated.then(|| format!("{EXCEPTION_DATE}: {message}")),
    })
}

fn tool_runs(tool: &str) -> bool {
    Command::new(tool)
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

/// Parses a compile database. Invalid objects are reported and skipped.
pub fn parse_compile_commands(text: &str) -> Capture {
    let value: serde_json::Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(err) => {
            return Capture {
                commands: vec![],
                invalid: vec![format!("FR-ING-001: compile_commands.json: {err}")],
                dated_exception: None,
            };
        }
    };
    let Some(entries) = value.as_array() else {
        return Capture {
            commands: vec![],
            invalid: vec!["FR-ING-001: compile_commands.json is not an array".to_string()],
            dated_exception: None,
        };
    };
    let mut commands = Vec::new();
    let mut invalid = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        match parse_entry(entry) {
            Ok(command) => commands.push(command),
            Err(detail) => invalid.push(format!("FR-ING-001: entry {index}: {detail}")),
        }
    }
    Capture {
        commands,
        invalid,
        dated_exception: None,
    }
}

fn parse_entry(entry: &serde_json::Value) -> Result<CompileCommand, String> {
    let directory = entry
        .get("directory")
        .and_then(|value| value.as_str())
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "directory is missing".to_string())?;
    let file = entry
        .get("file")
        .and_then(|value| value.as_str())
        .filter(|text| !text.is_empty())
        .ok_or_else(|| "file is missing".to_string())?;
    let arguments =
        if let Some(arguments) = entry.get("arguments").and_then(|value| value.as_array()) {
            arguments
                .iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect::<Vec<_>>()
        } else if let Some(command) = entry.get("command").and_then(|value| value.as_str()) {
            command.split_whitespace().map(str::to_string).collect()
        } else {
            return Err("command and arguments are both missing".to_string());
        };
    if arguments.is_empty() {
        return Err("arguments are empty".to_string());
    }
    Ok(CompileCommand {
        directory: PathBuf::from(directory),
        file: PathBuf::from(file),
        arguments,
    })
}

/// Reads `#include` lines and builds a JSON graph.
pub fn include_graph(root: &Path, files: &[PathBuf]) -> Result<ProjectGraph, IngestError> {
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    for file in files {
        let text = fs::read_to_string(file).map_err(|err| IngestError::Io {
            detail: format!("{}: {err}", file.display()),
        })?;
        let id = display_relative(root, file);
        nodes.push(GraphNode {
            id: id.clone(),
            kind: "tu".to_string(),
        });
        for include in scan_includes(&text) {
            edges.push(GraphEdge {
                from: id.clone(),
                to: include,
                kind: "include".to_string(),
            });
        }
    }
    Ok(ProjectGraph { nodes, edges })
}

/// Include names from one source file.
pub fn scan_includes(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            let rest = trimmed.strip_prefix("#include")?;
            let rest = rest.trim();
            let name = rest
                .strip_prefix('"')
                .and_then(|body| body.split('"').next())
                .or_else(|| {
                    rest.strip_prefix('<')
                        .and_then(|body| body.split('>').next())
                })?;
            Some(name.to_string())
        })
        .collect()
}

fn display_relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

fn discover_test_command(root: &Path, system: BuildSystem) -> Option<String> {
    match system {
        BuildSystem::Cmake => {
            let text = fs::read_to_string(root.join("CMakeLists.txt")).unwrap_or_default();
            if text.contains("add_test") || text.contains("enable_testing") {
                Some("ctest --test-dir build".to_string())
            } else {
                None
            }
        }
        BuildSystem::Make => {
            let text = fs::read_to_string(root.join("Makefile")).unwrap_or_default();
            text.lines()
                .any(|line| line.starts_with("check:") || line.starts_with("check :"))
                .then(|| "make check".to_string())
        }
        _ => None,
    }
}

fn toolchain_from(commands: &[CompileCommand]) -> ToolchainSection {
    let Some(first) = commands.first() else {
        return empty_toolchain();
    };
    let compiler = first.arguments.first().cloned().unwrap_or_default();
    let triple = first
        .arguments
        .windows(2)
        .find_map(|pair| (pair[0] == "-target" || pair[0] == "--target").then(|| pair[1].clone()))
        .or_else(|| {
            first
                .arguments
                .iter()
                .find_map(|arg| arg.strip_prefix("--target=").map(str::to_string))
        })
        .unwrap_or_default();
    let data_model = if first.arguments.iter().any(|arg| arg == "-m32") {
        "ILP32".to_string()
    } else {
        "LP64".to_string()
    };
    let endianness = if triple.contains("be") || triple.contains("armeb") {
        "big".to_string()
    } else if triple.is_empty() {
        String::new()
    } else {
        "little".to_string()
    };
    ToolchainSection {
        compiler,
        version: String::new(),
        triple,
        data_model,
        endianness,
        sizes: BTreeMap::new(),
    }
}

fn empty_toolchain() -> ToolchainSection {
    ToolchainSection {
        compiler: String::new(),
        version: String::new(),
        triple: String::new(),
        data_model: String::new(),
        endianness: String::new(),
        sizes: BTreeMap::new(),
    }
}

/// Parses `name size` lines from a compiler probe. This does not run the compiler.
pub fn parse_size_probe(text: &str) -> BTreeMap<String, u64> {
    text.lines()
        .filter_map(|line| {
            let mut parts = line.split_whitespace();
            let name = parts.next()?;
            let size = parts.next()?.parse().ok()?;
            Some((name.to_string(), size))
        })
        .collect()
}

fn render_manifest(manifest: &Manifest) -> String {
    let test_line = match &manifest.build.test_command {
        Some(command) => format!("test_command = \"{}\"\n", escape(command)),
        None => String::new(),
    };
    let invalid = manifest
        .invalid
        .iter()
        .map(|item| format!("  \"{}\",", escape(item)))
        .collect::<Vec<_>>()
        .join("\n");
    let excludes = manifest
        .scope
        .exclude
        .iter()
        .map(|item| format!("  \"{}\",", escape(item)))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        r#"invalid = [
{invalid}
]

[project]
name = "{name}"
root = "{root}"

[scope]
exclude = [
{excludes}
]

[build]
system = "{system}"
compile_commands = "{commands}"
{test_line}container = {container}

[toolchain]
compiler = "{compiler}"
version = "{version}"
triple = "{triple}"
data_model = "{data_model}"
endianness = "{endianness}"

[toolchain.sizes]

[model]
policy = "{policy}"
"#,
        invalid = invalid,
        name = manifest.project.name,
        root = escape(&manifest.project.root),
        excludes = excludes,
        system = system_name(manifest.build.system),
        commands = manifest.build.compile_commands,
        test_line = test_line,
        container = manifest.build.container,
        compiler = escape(&manifest.toolchain.compiler),
        version = escape(&manifest.toolchain.version),
        triple = escape(&manifest.toolchain.triple),
        data_model = manifest.toolchain.data_model,
        endianness = manifest.toolchain.endianness,
        policy = manifest.model.policy,
    )
}

fn system_name(system: BuildSystem) -> &'static str {
    match system {
        BuildSystem::Cmake => "cmake",
        BuildSystem::Make => "make",
        BuildSystem::Meson => "meson",
        BuildSystem::Autotools => "autotools",
        BuildSystem::Bazel => "bazel",
        BuildSystem::Unknown => "unknown",
    }
}

fn escape(text: &str) -> String {
    text.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn scratch(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("oxidise-{label}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn invalid_compile_commands_are_reported() {
        let text = r#"[
            {"directory":"/tmp/proj","file":"add.c","command":"cc -c add.c"},
            {"directory":"/tmp/proj","file":"","command":"cc"}
        ]"#;
        let capture = parse_compile_commands(text);
        assert_eq!(capture.commands.len(), 1);
        assert_eq!(capture.commands[0].arguments[0], "cc");
        assert_eq!(capture.invalid.len(), 1);
        assert!(capture.invalid[0].contains("FR-ING-001"));
    }

    #[test]
    fn vendor_paths_are_out_of_scope_and_the_hash_is_stable() {
        let dir = scratch("ingest");
        fs::write(dir.join("CMakeLists.txt"), "cmake_minimum_required(VERSION 3.16)\nproject(hello C)\nenable_testing()\nadd_test(NAME runs COMMAND hello)\n").unwrap();
        fs::write(dir.join("hello.c"), "int main(void) { return 0; }\n").unwrap();
        let first = init_project(&dir, true).unwrap();
        let second = init_project(&dir, true).unwrap();
        assert_eq!(
            manifest_hash(&first).unwrap(),
            manifest_hash(&second).unwrap()
        );
        assert!(!in_scope(&first, "vendor/lib.c"));
        assert!(in_scope(&first, "hello.c"));
        assert_eq!(first.build.system, BuildSystem::Cmake);
        assert_eq!(
            first.build.test_command.as_deref(),
            Some("ctest --test-dir build")
        );
        assert_eq!(first.model.policy, "none");
        assert!(
            first
                .invalid
                .iter()
                .any(|item| item.contains("FR-ING-002") || item.contains("FR-ING-003"))
        );
        let text = write_manifest(&dir, &first, true).unwrap();
        assert!(!dir.join("oxidise.toml").exists());
        let loaded = load_manifest(&text).unwrap();
        assert_eq!(loaded.project.name, first.project.name);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn make_check_and_includes_are_recorded() {
        let dir = scratch("make");
        fs::write(
            dir.join("Makefile"),
            "hello: hello.c\n\tcc -o hello hello.c\n\ncheck: hello\n\t./hello\n",
        )
        .unwrap();
        fs::write(
            dir.join("hello.c"),
            "#include \"point.h\"\nint main(void) { return 0; }\n",
        )
        .unwrap();
        let manifest = init_project(&dir, false).unwrap();
        assert_eq!(manifest.build.test_command.as_deref(), Some("make check"));
        let graph = include_graph(&dir, &[dir.join("hello.c")]).unwrap();
        assert_eq!(graph.edges[0].to, "point.h");
        assert_eq!(
            scan_includes("#include <stdio.h>\n"),
            vec!["stdio.h".to_string()]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn size_probe_text_parses_and_meson_absence_is_dated() {
        let sizes = parse_size_probe("int 4\npointer 8\n");
        assert_eq!(sizes.get("int"), Some(&4));
        let dir = scratch("meson");
        fs::write(dir.join("meson.build"), "project('hello', 'c')\n").unwrap();
        let manifest = init_project(&dir, false).unwrap();
        assert!(
            manifest
                .invalid
                .iter()
                .any(|item| item.contains("2026-12-14") && item.contains("meson"))
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn bazel_compile_actions_become_c_database_entries() {
        let root = Path::new("/workspace");
        let aquery = br#"{"actions":[
            {"mnemonic":"CppCompile","arguments":["/usr/bin/gcc","-I","include","-c","src/packet.c","-o","bazel-out/packet.o"]},
            {"mnemonic":"CppCompile","arguments":["/usr/bin/g++","-c","src/tool.cc","-o","bazel-out/tool.o"]},
            {"mnemonic":"CppLink","arguments":["/usr/bin/gcc","-o","bazel-out/packet"]}
        ]}"#;
        let database = bazel_compile_commands(root, aquery).unwrap();
        let capture = parse_compile_commands(&database);
        assert!(capture.invalid.is_empty());
        assert_eq!(capture.commands.len(), 1);
        assert_eq!(capture.commands[0].file, PathBuf::from("src/packet.c"));
        assert_eq!(capture.commands[0].directory, root);
        assert_eq!(capture.commands[0].arguments[0], "/usr/bin/gcc");
    }

    #[test]
    fn bazel_output_that_is_not_json_is_an_error() {
        let err = bazel_compile_commands(Path::new("/workspace"), b"not json").unwrap_err();
        assert!(err.to_string().contains("FR-ING-002"));
    }

    #[test]
    fn empty_name_is_rejected() {
        let err = validate(&Manifest {
            project: ProjectSection {
                name: String::new(),
                root: ".".to_string(),
            },
            scope: ScopeSection {
                exclude: vec!["third_party/".to_string(), "vendor/".to_string()],
            },
            build: BuildSection {
                system: BuildSystem::Unknown,
                compile_commands: "compile_commands.json".to_string(),
                test_command: None,
                container: false,
            },
            toolchain: ToolchainSection {
                compiler: String::new(),
                version: String::new(),
                triple: String::new(),
                data_model: String::new(),
                endianness: String::new(),
                sizes: BTreeMap::new(),
            },
            model: ModelSection {
                policy: "none".to_string(),
            },
            invalid: vec![],
        })
        .unwrap_err();
        assert!(err.to_string().contains("FR-ING-010"));
    }
}
