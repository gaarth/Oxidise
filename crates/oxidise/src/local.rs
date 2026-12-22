use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

const ACTIVE_PROJECT: &str = ".oxidise/project";

pub(super) fn activate(path: &Path) -> Result<()> {
    let mut root = path.canonicalize()?;
    if root.is_file() {
        root.pop();
    }
    let cwd = env::current_dir()?.canonicalize()?;
    if root != cwd || cwd.join(ACTIVE_PROJECT).exists() {
        fs::create_dir_all(cwd.join(".oxidise"))?;
        let root = root.to_str().context("project path must be UTF-8")?;
        fs::write(cwd.join(ACTIVE_PROJECT), root)?;
    }
    Ok(())
}

pub(super) fn project() -> Result<PathBuf> {
    let cwd = env::current_dir()?;
    match fs::read_to_string(cwd.join(ACTIVE_PROJECT)) {
        Ok(path) => return Ok(PathBuf::from(path)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    cwd.ancestors()
        .find(|root| root.join("oxidise.toml").is_file())
        .map(Path::to_path_buf)
        .context("no active C project. Run oxidise init <file-or-dir> first")
}

pub(super) fn shim(explicit: Option<PathBuf>, image: Option<&str>) -> Result<PathBuf> {
    let name = format!("oxidise-clang-shim{}", env::consts::EXE_SUFFIX);
    if let Some(path) = explicit {
        return if path.is_file() {
            Ok(path.canonicalize()?)
        } else {
            Ok(path)
        };
    }
    // The image supplies its own shim and matching LLVM.
    if image.is_some() {
        return Ok(name.into());
    }
    if let Some(path) = env::var_os("OXIDISE_SHIM") {
        return PathBuf::from(path)
            .canonicalize()
            .context("opening OXIDISE_SHIM");
    }
    let binary = env::current_exe()?;
    let cwd = env::current_dir()?;
    let candidates = binary
        .parent()
        .into_iter()
        .map(|bin| bin.join(&name))
        .chain(
            binary
                .ancestors()
                .nth(2)
                .map(|target| target.join("shim").join(&name)),
        )
        .chain(
            binary
                .ancestors()
                .chain(cwd.ancestors())
                .map(|root| root.join("target/shim").join(&name)),
        );
    for path in candidates {
        if path.is_file() {
            return Ok(path.canonicalize()?);
        }
    }
    Ok(name.into())
}
