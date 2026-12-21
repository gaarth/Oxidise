//! `L0Engine` and the pinned C2Rust subprocess.

#![deny(missing_docs)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use thiserror::Error;

pub mod mapping;

/// C2Rust commit the v1 backend spawns. The checkout is not vendored.
pub const C2RUST_COMMIT: &str = "e9ccd715597f7d63e8635629f4450e040a230118";

/// Failure from an L0 backend.
#[derive(Debug, Error)]
pub enum L0Error {
    /// The source is C++. The v1 engine does not translate it.
    #[error("FR-L0-004: refusing C++ input {path}")]
    CppRejected {
        /// Source path.
        path: String,
    },
    /// The engine binary could not be started.
    #[error(
        "FR-L0-006: c2rust e9ccd715597f7d63e8635629f4450e040a230118 could not be started: {detail}"
    )]
    Spawn {
        /// OS error text.
        detail: String,
    },
    /// The engine process exited non-zero.
    #[error("FR-L0-005: c2rust e9ccd715597f7d63e8635629f4450e040a230118 exited with status {code}")]
    EngineStatus {
        /// Status code, or -1 when there was none.
        code: i32,
    },
    /// The process returned without producing a Rust crate.
    #[error("FR-L0-005 (issue #41): C2Rust did not emit a Rust crate in {path}")]
    MissingOutput {
        /// Requested crate directory.
        path: String,
    },
    /// Previous Rust output would make a new translation ambiguous.
    #[error("FR-L0-005: output already contains Rust artifacts at {path}")]
    OutputExists {
        /// Requested crate directory.
        path: String,
    },
    /// `cargo check` failed or could not start.
    #[error("FR-L0-005: cargo check failed: {detail}")]
    CargoCheck {
        /// Compiler or IO text.
        detail: String,
    },
}

/// What a backend needs in order to translate one project.
#[derive(Debug, Clone)]
pub struct TranslateRequest {
    /// Path to `compile_commands.json`.
    pub compile_commands: PathBuf,
    /// Project root. Locations outside this tree are mapping misses.
    pub project_root: PathBuf,
    /// C sources. A `.cpp` file is rejected.
    pub sources: Vec<PathBuf>,
    /// Directory the caller will read emitted Rust from.
    pub out_dir: PathBuf,
}

/// Backend output the ladder can read without knowing which engine ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineOutput {
    /// One item per function the mapper could name.
    pub items: Vec<MappedItem>,
    /// Constructs that were listed and not rewritten.
    pub flagged: Vec<FlaggedConstruct>,
}

/// A function location in the project tree, or a miss.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedItem {
    /// Function name.
    pub name: String,
    /// Project file. `None` when the only location is a preprocessed temporary.
    pub file: Option<String>,
    /// 1-based line. `None` on a miss.
    pub line: Option<u32>,
}

/// A construct the engine did not translate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlaggedConstruct {
    /// Construct name, such as `setjmp`.
    pub name: String,
    /// Requirement that forced the flag.
    pub requirement: String,
}

/// Swappable L0 engine. v1's implementation is [`C2RustBackend`].
pub trait L0Engine {
    /// Translates `request` into records the ladder reads.
    fn translate(&self, request: &TranslateRequest) -> Result<EngineOutput, L0Error>;
}

/// Backend that spawns `c2rust transpile` at [`C2RUST_COMMIT`].
#[derive(Debug, Clone)]
pub struct C2RustBackend {
    /// Path to the `c2rust` executable.
    pub program: PathBuf,
}

fn transpile_command(program: &Path, request: &TranslateRequest) -> Command {
    let mut command = Command::new(program);
    command
        .arg("transpile")
        .arg(&request.compile_commands)
        .arg("--emit-build-files")
        .arg("--output-dir")
        .arg(&request.out_dir);
    command
}

impl L0Engine for C2RustBackend {
    fn translate(&self, request: &TranslateRequest) -> Result<EngineOutput, L0Error> {
        self.translate_with(request, |mut command| command.output())
    }
}

impl C2RustBackend {
    /// Translates through a caller-provided process supervisor.
    ///
    /// Written artifacts must appear at the requested host output directory.
    pub fn translate_with(
        &self,
        request: &TranslateRequest,
        run: impl FnOnce(Command) -> std::io::Result<Output>,
    ) -> Result<EngineOutput, L0Error> {
        if let Some(path) = request.sources.iter().find(|path| is_cpp(path)) {
            return Err(L0Error::CppRejected {
                path: path.display().to_string(),
            });
        }
        let mut flagged = Vec::new();
        for source in &request.sources {
            let text = fs::read_to_string(source).unwrap_or_default();
            flagged.extend(flag_constructs(&text));
        }
        if request.out_dir.join("Cargo.toml").exists()
            || mapping::has_rust_files(&request.out_dir.join("src"))
        {
            return Err(L0Error::OutputExists {
                path: request.out_dir.display().to_string(),
            });
        }
        let output =
            run(transpile_command(&self.program, request)).map_err(|err| L0Error::Spawn {
                detail: err.to_string(),
            })?;
        if !output.status.success() {
            return Err(L0Error::EngineStatus {
                code: output.status.code().unwrap_or(-1),
            });
        }
        if !request.out_dir.join("Cargo.toml").is_file()
            || !mapping::has_rust_files(&request.out_dir.join("src"))
        {
            return Err(L0Error::MissingOutput {
                path: request.out_dir.display().to_string(),
            });
        }
        Ok(EngineOutput {
            items: Vec::new(),
            flagged,
        })
    }
}

/// Backend used in unit tests. It returns the record it was given.
#[derive(Debug, Clone)]
pub struct TestDouble {
    /// Record `translate` returns.
    pub output: EngineOutput,
}

impl L0Engine for TestDouble {
    fn translate(&self, request: &TranslateRequest) -> Result<EngineOutput, L0Error> {
        if let Some(path) = request.sources.iter().find(|path| is_cpp(path)) {
            return Err(L0Error::CppRejected {
                path: path.display().to_string(),
            });
        }
        Ok(self.output.clone())
    }
}

/// Reads an engine through the trait. Callers do not match on the backend type.
pub fn read_engine(
    engine: &dyn L0Engine,
    request: &TranslateRequest,
) -> Result<EngineOutput, L0Error> {
    engine.translate(request)
}

/// Flags `setjmp` and `longjmp`. The names are listed, not rewritten.
pub fn flag_constructs(source: &str) -> Vec<FlaggedConstruct> {
    let mut flagged = Vec::new();
    if source.contains("setjmp") || source.contains("longjmp") {
        flagged.push(FlaggedConstruct {
            name: "setjmp".to_string(),
            requirement: "FR-L0-004".to_string(),
        });
    }
    flagged
}

/// Maps a `c2rust::src_loc` value of `line:column` onto the compile-command file.
///
/// A file outside `project_root`, or a preprocessed temporary, is a miss.
pub fn map_location(
    name: &str,
    src_loc: &str,
    compile_file: &Path,
    project_root: &Path,
) -> MappedItem {
    let line = src_loc.split(':').next().and_then(|text| text.parse().ok());
    if location_in_project(compile_file, project_root) {
        MappedItem {
            name: name.to_string(),
            file: Some(compile_file.display().to_string()),
            line,
        }
    } else {
        MappedItem {
            name: name.to_string(),
            file: None,
            line: None,
        }
    }
}

/// True when `file` is a preprocessed temporary rather than a project source.
pub fn location_in_project(file: &Path, project_root: &Path) -> bool {
    let text = file.to_string_lossy().replace('\\', "/");
    if text.contains("/tmp/") || text.contains("/preprocessor/") || text.ends_with(".i") {
        return false;
    }
    file.starts_with(project_root)
}

fn is_cpp(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("cpp" | "cc" | "cxx" | "C")
    )
}

/// Writes a `repr(C)` probe and runs `cargo check`. A failing assertion fails the check.
pub fn cargo_check_layout(dir: &Path) -> Result<(), L0Error> {
    fs::create_dir_all(dir.join("src")).map_err(|err| L0Error::CargoCheck {
        detail: err.to_string(),
    })?;
    fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"layout_probe\"\nversion = \"0.0.0\"\nedition = \"2024\"\n",
    )
    .map_err(|err| L0Error::CargoCheck {
        detail: err.to_string(),
    })?;
    fs::write(
        dir.join("src/lib.rs"),
        "#[repr(C)]\npub struct Point {\n    pub x: i32,\n    pub y: i32,\n}\n\nconst _: () = assert!(size_of::<Point>() == 8);\nconst _: () = assert!(align_of::<Point>() == 4);\n",
    )
    .map_err(|err| L0Error::CargoCheck {
        detail: err.to_string(),
    })?;
    let output = Command::new("cargo")
        .arg("check")
        .arg("--offline")
        .arg("--manifest-path")
        .arg(dir.join("Cargo.toml"))
        .output()
        .map_err(|err| L0Error::CargoCheck {
            detail: err.to_string(),
        })?;
    if output.status.success() {
        Ok(())
    } else {
        Err(L0Error::CargoCheck {
            detail: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(root: &Path, source: &Path) -> TranslateRequest {
        TranslateRequest {
            compile_commands: root.join("compile_commands.json"),
            project_root: root.to_path_buf(),
            sources: vec![source.to_path_buf()],
            out_dir: root.join("out"),
        }
    }

    #[test]
    fn the_test_double_is_readable_without_a_backend_match() {
        let root = Path::new("/proj");
        let engine = TestDouble {
            output: EngineOutput {
                items: vec![MappedItem {
                    name: "demo".to_string(),
                    file: Some("/proj/demo.c".to_string()),
                    line: Some(3),
                }],
                flagged: vec![],
            },
        };
        let output = read_engine(&engine, &request(root, &root.join("demo.c"))).unwrap();
        assert_eq!(output.items[0].line, Some(3));
    }

    #[test]
    fn c2rust_gets_the_requested_output_directory_as_one_argument() {
        let root = Path::new("/proj");
        let mut request = request(root, &root.join("demo.c"));
        request.out_dir = root.join("rust output");
        let command = transpile_command(Path::new("c2rust"), &request);
        let args: Vec<_> = command.get_args().collect();

        assert_eq!(
            args,
            [
                std::ffi::OsStr::new("transpile"),
                request.compile_commands.as_os_str(),
                std::ffi::OsStr::new("--emit-build-files"),
                std::ffi::OsStr::new("--output-dir"),
                request.out_dir.as_os_str(),
            ]
        );
    }

    #[test]
    fn a_missing_c2rust_binary_is_an_error() {
        let root = std::env::temp_dir().join("oxidise-missing-c2rust");
        let source = root.join("demo.c");
        let err = C2RustBackend {
            program: PathBuf::from("c2rust-not-installed"),
        }
        .translate(&request(&root, &source))
        .unwrap_err();
        assert!(err.to_string().contains(C2RUST_COMMIT));
    }

    #[test]
    fn zero_exit_without_an_emitted_crate_is_an_error() {
        let root = std::env::temp_dir().join("oxidise-no-emitted-crate");
        let request = request(&root, &root.join("demo.c"));
        let backend = C2RustBackend {
            program: "unused".into(),
        };
        let error = backend
            .translate_with(&request, |_| {
                if cfg!(windows) {
                    Command::new("cmd").args(["/C", "exit", "0"]).output()
                } else {
                    Command::new("sh").args(["-c", "exit 0"]).output()
                }
            })
            .unwrap_err();
        assert!(matches!(error, L0Error::MissingOutput { .. }));
    }

    #[test]
    fn cpp_is_rejected_and_setjmp_is_flagged() {
        let root = Path::new("/proj");
        let err = TestDouble {
            output: EngineOutput {
                items: vec![],
                flagged: vec![],
            },
        }
        .translate(&request(root, &root.join("demo.cpp")))
        .unwrap_err();
        assert!(err.to_string().contains("FR-L0-004"));
        let flags = flag_constructs("int f(void) { return setjmp(0); }");
        assert_eq!(flags[0].name, "setjmp");
    }

    #[test]
    fn a_preprocessed_path_is_a_mapping_miss() {
        let root = Path::new("/proj");
        let hit = map_location("demo", "12:4", &root.join("demo.c"), root);
        assert_eq!(
            hit.file.as_deref(),
            Some(root.join("demo.c").to_str().unwrap())
        );
        assert_eq!(hit.line, Some(12));
        let miss = map_location("demo", "12:4", Path::new("/tmp/demo.i"), root);
        assert!(miss.file.is_none());
        assert!(miss.line.is_none());
    }
}
