//! Repository tasks. `cargo xtask` runs this binary.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use anyhow::{Context, Result, bail};
use oxidise_l0::C2RUST_COMMIT;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if let Err(err) = dispatch(args) {
        eprintln!("{err:#}");
        std::process::exit(1);
    }
}

fn dispatch(args: Vec<String>) -> Result<()> {
    match args.first().map(String::as_str) {
        None | Some("help") => {
            println!("oxidise-xtask");
            println!("commands: help, build-shim, fetch-c2rust, sp09");
            Ok(())
        }
        Some("build-shim") => build_shim(),
        Some("fetch-c2rust") => fetch_c2rust(),
        Some("sp09") => sp09(&args[1..]),
        Some(other) => bail!("unknown xtask command `{other}`"),
    }
}

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn build_shim() -> Result<()> {
    let cmake = Command::new("cmake")
        .arg("--version")
        .status()
        .context("FR-FE-001: cmake is not available, so oxidise-clang-shim was not built")?;
    if !cmake.success() {
        bail!("FR-FE-001: cmake --version failed");
    }
    let llvm_cmake = if let Some(prefix) = env::var_os("LLVM_PREFIX") {
        PathBuf::from(prefix).join("lib/cmake/llvm")
    } else {
        let conventional = PathBuf::from("/opt/llvm/lib/cmake/llvm");
        if conventional.is_dir() {
            conventional
        } else {
            let output = Command::new("llvm-config")
                .arg("--cmakedir")
                .output()
                .context("FR-FE-001: install LLVM in /opt/llvm or put llvm-config on PATH")?;
            if !output.status.success() {
                bail!("FR-FE-001: llvm-config --cmakedir failed");
            }
            PathBuf::from(std::str::from_utf8(&output.stdout)?.trim())
        }
    };
    if !llvm_cmake.is_dir() {
        bail!(
            "FR-FE-001: LLVM cmake package is not at {}",
            llvm_cmake.display()
        );
    }
    let clang_cmake = llvm_cmake.with_file_name("clang");
    let root = workspace_root();
    let source = root.join("cpp").join("oxidise-clang-shim");
    let build = root.join("target").join("shim");
    let configured = Command::new("cmake")
        .arg("-S")
        .arg(&source)
        .arg("-B")
        .arg(&build)
        .arg("-G")
        .arg("Ninja")
        .arg(format!("-DLLVM_DIR={}", llvm_cmake.display()))
        .arg(format!("-DClang_DIR={}", clang_cmake.display()))
        .arg("-DCMAKE_CXX_STANDARD=20")
        .status()
        .context("FR-FE-001: cmake configure failed to start")?;
    if !configured.success() {
        bail!("FR-FE-001: cmake configure failed");
    }
    let built = Command::new("cmake")
        .arg("--build")
        .arg(&build)
        .status()
        .context("FR-FE-001: cmake --build failed to start")?;
    if !built.success() {
        bail!("FR-FE-001: shim build failed");
    }
    Ok(())
}

fn cache_dir() -> Result<PathBuf> {
    let base = env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("USERPROFILE")
                .or_else(|| env::var_os("HOME"))
                .map(|home| PathBuf::from(home).join(".cargo"))
        })
        .context("FR-L0-006: no CARGO_HOME or home directory for the c2rust cache")?;
    Ok(base.join("oxidise").join(format!("c2rust-{C2RUST_COMMIT}")))
}

fn fetch_c2rust() -> Result<()> {
    let dest = cache_dir()?;
    if dest.join(".git").is_dir() {
        let head = Command::new("git")
            .arg("-C")
            .arg(&dest)
            .arg("rev-parse")
            .arg("HEAD")
            .output()
            .context("FR-L0-006: git rev-parse failed")?;
        let text = String::from_utf8_lossy(&head.stdout);
        if text.trim() == C2RUST_COMMIT {
            println!("{dest:?} already at {C2RUST_COMMIT}");
            return Ok(());
        }
    }
    fs::create_dir_all(&dest).context("FR-L0-006: cache directory")?;
    let cloned = Command::new("git")
        .arg("clone")
        .arg("https://github.com/immunant/c2rust.git")
        .arg(&dest)
        .status()
        .context("FR-L0-006: git clone failed to start")?;
    if !cloned.success() {
        bail!("FR-L0-006: git clone of c2rust failed");
    }
    let checked = Command::new("git")
        .arg("-C")
        .arg(&dest)
        .arg("checkout")
        .arg(C2RUST_COMMIT)
        .status()
        .context("FR-L0-006: git checkout failed to start")?;
    if !checked.success() {
        bail!("FR-L0-006: checkout of {C2RUST_COMMIT} failed");
    }
    println!("c2rust checkout is outside the repo at {}", dest.display());
    Ok(())
}

fn sp09(args: &[String]) -> Result<()> {
    if args.is_empty() {
        bail!(
            "SP-09 (FR-L0-006): provide --manifest for paired measurement of c2rust {C2RUST_COMMIT}"
        );
    }
    let status = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(workspace_root())
        .args([
            "run",
            "--locked",
            "--offline",
            "-q",
            "-p",
            "oxidise",
            "--",
            "bench",
        ])
        .args(args)
        .status()
        .context("starting the SP-09 paired evaluator")?;
    if !status.success() {
        bail!("SP-09 evaluator exited with {status}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{dispatch, sp09};

    #[test]
    fn an_unknown_command_is_an_error() {
        let err = dispatch(vec!["nope".to_string()]).unwrap_err();
        assert!(err.to_string().contains("nope"));
    }

    #[test]
    fn help_prints_without_an_error() {
        assert!(dispatch(vec![]).is_ok());
    }

    #[test]
    fn sp09_refuses_to_invent_a_rate() {
        let err = sp09(&[]).unwrap_err().to_string();
        assert!(err.contains("SP-09"));
        assert!(err.contains("e9ccd715"));
        assert!(!err.contains('%'));
    }
}
