//! Conservative lookup of emitted Rust declarations.

use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn has_rust_files(path: &Path) -> bool {
    !rust_files(path).is_empty()
}

fn rust_files(path: &Path) -> Vec<PathBuf> {
    let mut pending = vec![path.to_path_buf()];
    let mut files = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
                files.push(path);
            }
        }
    }
    files
}

/// Finds a uniquely named Rust declaration in the module emitted for one C source.
///
/// Ambiguous matches are left unresolved. The returned path is relative to the generated crate.
pub fn declaration(root: &Path, source: &Path, function: &str) -> Option<(PathBuf, usize)> {
    let stem = source.file_stem()?;
    let files = rust_files(&root.join("src"));
    let mut modules = files.iter().filter(|file| file.file_stem() == Some(stem));
    let file = modules.next()?;
    if modules.next().is_some() {
        return None;
    }
    let text = fs::read_to_string(file).ok()?;
    let mut matching = text.lines().enumerate().filter(|(_, line)| {
        let trimmed = line.trim_start();
        ["fn ", "pub ", "unsafe ", "extern "]
            .iter()
            .any(|prefix| trimmed.starts_with(prefix))
            && trimmed.split_once("fn ").is_some_and(|(_, signature)| {
                signature
                    .strip_prefix(function)
                    .is_some_and(|rest| rest.starts_with('('))
            })
    });
    let (line, _) = matching.next()?;
    if matching.next().is_some() {
        return None;
    }
    Some((file.strip_prefix(root).ok()?.into(), line + 1))
}
