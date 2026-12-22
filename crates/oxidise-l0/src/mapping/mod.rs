//! Links emitted Rust declarations to their C2Rust declaration sidecars and captured C source.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::MappedItem;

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
    files.sort();
    files
}

fn read_sidecar(file: &Path) -> Option<BTreeMap<String, String>> {
    let path = file.with_extension("c_decls.json");
    if !fs::symlink_metadata(&path).ok()?.is_file() {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn function_line(rust: &str, function: &str) -> Option<usize> {
    let mut matching = rust.lines().enumerate().filter(|(_, line)| {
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
    matching.next().is_none().then_some(line + 1)
}

fn matching_module<'a>(files: &'a [PathBuf], source: &Path) -> Option<&'a Path> {
    let stem = source.file_stem()?;
    let mut candidates = files.iter().filter(|file| file.file_stem() == Some(stem));
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first.as_path())
}

/// Finds an emitted function backed by a declaration snippet that contains its original C line.
///
/// Both module and declaration matches must be unambiguous. Returned paths are relative to the output.
pub fn declaration(
    root: &Path,
    source: &Path,
    c_name: &str,
    line: u32,
) -> Option<(PathBuf, usize)> {
    let files = rust_files(&root.join("src"));
    let module = matching_module(&files, source)?;
    let rust = fs::read_to_string(module).ok()?;
    let original = fs::read_to_string(source).ok()?;
    let line = usize::try_from(line).ok()?.checked_sub(1)?;
    let c_line = original.lines().nth(line)?.trim();
    if c_line.is_empty()
        || original
            .lines()
            .filter(|line| line.trim() == c_line)
            .count()
            != 1
    {
        return None;
    }
    let declarations = read_sidecar(module)?;
    let mut found = declarations.iter().filter_map(|(symbol, snippet)| {
        let matches_name = symbol == c_name
            || symbol
                .strip_prefix(c_name)
                .and_then(|rest| rest.strip_prefix('_'))
                .is_some_and(|suffix| {
                    !suffix.is_empty() && suffix.bytes().all(|c| c.is_ascii_digit())
                });
        if matches_name && snippet.lines().any(|line| line.trim() == c_line) {
            function_line(&rust, symbol)
        } else {
            None
        }
    });
    let rust_line = found.next()?;
    let relative = module.strip_prefix(root).ok()?.to_path_buf();
    found.next().is_none().then_some((relative, rust_line))
}

pub(crate) fn mapped_items(root: &Path, sources: &[PathBuf]) -> Vec<MappedItem> {
    let files = rust_files(&root.join("src"));
    let mut items = Vec::new();
    for source in sources {
        let Some(module) = matching_module(&files, source) else {
            continue;
        };
        let Ok(original) = fs::read_to_string(source) else {
            continue;
        };
        let Ok(rust) = fs::read_to_string(module) else {
            continue;
        };
        let Some(declarations) = read_sidecar(module) else {
            continue;
        };
        for (symbol, snippet) in declarations {
            if function_line(&rust, &symbol).is_none() {
                continue;
            }
            let c_name = symbol
                .rsplit_once('_')
                .filter(|(_, suffix)| {
                    !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
                })
                .map_or(symbol.as_str(), |(prefix, _)| prefix);
            let signature = format!("{c_name}(");
            let match_line = |line: &str| {
                line.trim_start().contains(&signature)
                    && snippet
                        .lines()
                        .any(|snippet_line| snippet_line.trim() == line.trim())
            };
            let mut lines = original
                .lines()
                .enumerate()
                .filter(|(_, line)| match_line(line));
            let line = lines.next().and_then(|(line, _)| {
                lines
                    .next()
                    .is_none()
                    .then_some(line)
                    .and_then(|line| u32::try_from(line + 1).ok())
            });
            items.push(MappedItem {
                name: symbol,
                file: line.map(|_| source.display().to_string()),
                line,
            });
        }
    }
    items
}
