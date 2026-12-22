//! Layer runners. A later layer does not run after an earlier failure. A miss is not a pass.

#![deny(missing_docs)]

use std::path::{Path, PathBuf};
use std::process::Command;

use thiserror::Error;

/// Sandboxed comparison of executable C and Rust probes.
pub mod differential;
/// Size, alignment, and field-offset checks for measured FFI layouts.
pub mod layout;

/// Verification failure that is not a layer result, such as a missing tool.
#[derive(Debug, Error)]
pub enum VerifyError {
    /// A required tool could not be started.
    #[error("{requirement}: {detail}")]
    Tool {
        /// Requirement id.
        requirement: &'static str,
        /// OS or tool text.
        detail: String,
    },
}

/// One layer outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayerResult {
    /// Layer name, such as `cargo-check`.
    pub layer: String,
    /// True only when the tool exited 0.
    pub passed: bool,
    /// Combined stdout and stderr, or the comparison text.
    pub detail: String,
}

/// Result of running the cheapest-first cargo gates on one crate directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateReport {
    /// Layers that ran, in order.
    pub layers: Vec<LayerResult>,
    /// True only when every required layer passed. Clippy is recorded and does not
    /// decide this flag. A failure of a required layer rolls the module back.
    pub accepted: bool,
}

/// What a module treats as observable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BehaviourContract {
    /// Module name.
    pub module: String,
    /// Observable effects, such as `return-value`.
    pub observable: Vec<String>,
    /// Effects outside the contract, such as `timing`.
    pub out_of_contract: Vec<String>,
}

/// Formats the crate, then runs rustfmt check, cargo check, cargo build, and cargo test.
///
/// C2Rust output is not rustfmt-clean, so `cargo fmt` writes first. Clippy is recorded
/// without `-D warnings` and does not block acceptance. `-D warnings` stays the rule for
/// the Oxidise workspace. Stops at the first required-layer failure.
pub fn run_cargo_gates(crate_dir: &Path) -> Result<GateReport, VerifyError> {
    // Cargo fingerprints can accept stale artifacts when source mtimes are preserved.
    let target = tempfile::tempdir().map_err(|err| VerifyError::Tool {
        requirement: "FR-VER-001",
        detail: format!("creating a fresh verification target: {err}"),
    })?;
    let mut layers = Vec::new();
    let run = |layer: &str, args: &[&str]| run_cargo(crate_dir, target.path(), layer, args);
    let formatted = run("rustfmt-write", &["fmt"])?;
    let format_failed = !formatted.passed;
    layers.push(formatted);
    if format_failed {
        return Ok(GateReport {
            layers,
            accepted: false,
        });
    }
    let required = [
        ("rustfmt", vec!["fmt", "--check"]),
        ("cargo-check", vec!["check", "--offline"]),
        ("cargo-build", vec!["build", "--offline"]),
        ("cargo-test", vec!["test", "--offline"]),
    ];
    for (layer, args) in required {
        let result = run(layer, &args)?;
        let failed = !result.passed;
        layers.push(result);
        if failed {
            return Ok(GateReport {
                layers,
                accepted: false,
            });
        }
    }
    layers.push(run("clippy", &["clippy", "--offline"])?);
    Ok(GateReport {
        layers,
        accepted: true,
    })
}

/// Compares two observable outputs. A mismatch fails the gate.
pub fn differential(c_output: &str, rust_output: &str) -> LayerResult {
    let passed = c_output == rust_output;
    LayerResult {
        layer: "differential".to_string(),
        passed,
        detail: if passed {
            "C and Rust outputs match".to_string()
        } else {
            format!("C output {c_output:?} differs from Rust output {rust_output:?}")
        },
    }
}

/// Compares size and alignment of one FFI-visible type.
pub fn layout_equal(
    type_name: &str,
    c_size: usize,
    rust_size: usize,
    c_align: usize,
    rust_align: usize,
) -> LayerResult {
    let passed = c_size == rust_size && c_align == rust_align;
    LayerResult {
        layer: "layout".to_string(),
        passed,
        detail: format!(
            "{type_name}: C size {c_size} align {c_align}, Rust size {rust_size} align {rust_align}"
        ),
    }
}

/// Compiles `source` with Clang ASan and UBSan. A missing Clang, or a Clang that
/// cannot build with `-fsanitize=address,undefined`, is an error naming FR-VER-005,
/// not a failed layer and not a clean inventory.
pub fn sanitizer_c(source: &Path, out_bin: &Path) -> Result<LayerResult, VerifyError> {
    let clang = which_clang()?;
    let output = Command::new(&clang)
        .arg("-fsanitize=address,undefined")
        .arg("-O0")
        .arg("-o")
        .arg(out_bin)
        .arg(source)
        .output()
        .map_err(|err| VerifyError::Tool {
            requirement: "FR-VER-005",
            detail: format!("failed to start {}: {err}", clang.display()),
        })?;
    let detail = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() {
        return Err(VerifyError::Tool {
            requirement: "FR-VER-005",
            detail: if detail.is_empty() {
                format!(
                    "{} cannot build with -fsanitize=address,undefined",
                    clang.display()
                )
            } else {
                detail
            },
        });
    }
    let run = Command::new(out_bin)
        .output()
        .map_err(|err| VerifyError::Tool {
            requirement: "FR-VER-005",
            detail: format!("sanitizer binary failed to start: {err}"),
        })?;
    let mut run_detail = detail;
    run_detail.push_str(&String::from_utf8_lossy(&run.stdout));
    run_detail.push_str(&String::from_utf8_lossy(&run.stderr));
    let finding =
        run_detail.contains("ERROR: AddressSanitizer") || run_detail.contains("runtime error:");
    Ok(LayerResult {
        layer: "sanitizer-c".to_string(),
        passed: run.status.success() && !finding,
        detail: if finding {
            format!("source UB: {run_detail}")
        } else {
            run_detail
        },
    })
}

fn run_cargo(
    crate_dir: &Path,
    target: &Path,
    layer: &str,
    args: &[&str],
) -> Result<LayerResult, VerifyError> {
    let output = Command::new("cargo")
        .args(args)
        .current_dir(crate_dir)
        .env("CARGO_TARGET_DIR", target)
        .env("CARGO_BUILD_BUILD_DIR", target)
        .output()
        .map_err(|err| VerifyError::Tool {
            requirement: "FR-VER-001",
            detail: format!("cargo {layer} failed to start: {err}"),
        })?;
    let detail = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(LayerResult {
        layer: layer.to_string(),
        passed: output.status.success(),
        detail,
    })
}

fn which_clang() -> Result<PathBuf, VerifyError> {
    for name in ["clang", "clang.exe"] {
        if Command::new(name).arg("--version").output().is_ok() {
            return Ok(PathBuf::from(name));
        }
    }
    Err(VerifyError::Tool {
        requirement: "FR-VER-005",
        detail: "clang is not on PATH, so the sanitizer layer did not run".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn scratch(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("oxidise-verify-{label}-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        dir
    }

    fn write_crate(dir: &Path, body: &str) {
        fs::write(
            dir.join("Cargo.toml"),
            "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        )
        .unwrap();
        fs::write(dir.join("src").join("lib.rs"), body).unwrap();
    }

    #[test]
    fn a_passing_crate_is_accepted_and_a_failing_check_rolls_back() {
        let ok = scratch("ok");
        write_crate(&ok, "pub fn n() -> i32 {\n    1\n}\n");
        let accepted = run_cargo_gates(&ok).unwrap();
        assert!(accepted.accepted);
        assert!(
            accepted
                .layers
                .iter()
                .filter(|layer| layer.layer != "clippy")
                .all(|layer| layer.passed)
        );

        let messy = scratch("messy");
        write_crate(&messy, "pub fn n()->i32{1}\n");
        let formatted = run_cargo_gates(&messy).unwrap();
        assert!(formatted.accepted);
        assert!(
            formatted
                .layers
                .iter()
                .any(|layer| layer.layer == "rustfmt-write" && layer.passed)
        );

        let bad = scratch("bad");
        write_crate(&bad, "pub fn n() -> i32 {\n    \"no\"\n}\n");
        let rejected = run_cargo_gates(&bad).unwrap();
        assert!(!rejected.accepted);
        assert!(rejected.layers.iter().any(|layer| !layer.passed));
        let _ = fs::remove_dir_all(ok);
        let _ = fs::remove_dir_all(bad);
        let _ = fs::remove_dir_all(messy);
    }

    #[test]
    fn clippy_is_recorded_and_does_not_block_acceptance() {
        let dir = scratch("clippy");
        write_crate(&dir, "pub fn n() -> i32 {\n    return 1;\n}\n");
        let report = run_cargo_gates(&dir).unwrap();
        assert!(report.accepted);
        assert!(report.layers.iter().any(|layer| layer.layer == "clippy"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_differential_mismatch_and_a_layout_mismatch_fail() {
        let same = differential("7\n", "7\n");
        assert!(same.passed);
        let diff = differential("7\n", "8\n");
        assert!(!diff.passed);
        let layout_ok = layout_equal("Pair", 8, 8, 4, 4);
        assert!(layout_ok.passed);
        let layout_bad = layout_equal("Pair", 8, 16, 4, 4);
        assert!(!layout_bad.passed);
    }

    #[test]
    fn a_missing_clang_is_an_error_not_a_clean_sanitizer_run() {
        if which_clang().is_ok() {
            let dir = scratch("san");
            let source = dir.join("oob.c");
            fs::write(
                &source,
                "#include <stdio.h>\nint main(void) {\n    int a[1] = {0};\n    printf(\"%d\\n\", a[1]);\n    return 0;\n}\n",
            )
            .unwrap();
            let bin = if cfg!(windows) {
                dir.join("oob.exe")
            } else {
                dir.join("oob")
            };
            match sanitizer_c(&source, &bin) {
                Ok(result) => {
                    assert!(!result.passed);
                    assert!(result.detail.contains("source UB"));
                }
                Err(err) => {
                    let text = err.to_string();
                    assert!(text.contains("FR-VER-005"));
                    assert!(!text.contains("clean"));
                }
            }
            let _ = fs::remove_dir_all(dir);
            return;
        }
        let err = sanitizer_c(Path::new("missing.c"), Path::new("missing-bin")).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("FR-VER-005"));
        assert!(!text.contains("clean"));
    }

    #[test]
    fn a_contract_names_what_is_out_of_scope() {
        let contract = BehaviourContract {
            module: "demo".to_string(),
            observable: vec!["return-value".to_string()],
            out_of_contract: vec!["timing".to_string(), "source-ub".to_string()],
        };
        assert!(
            contract
                .out_of_contract
                .iter()
                .any(|item| item == "source-ub")
        );
        assert!(!contract.observable.iter().any(|item| item == "timing"));
    }
}
