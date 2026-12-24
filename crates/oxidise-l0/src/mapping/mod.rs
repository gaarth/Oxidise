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

fn matches_symbol(symbol: &str, c_name: &str) -> bool {
    symbol == c_name
        || symbol
            .strip_prefix(c_name)
            .and_then(|rest| rest.strip_prefix('_'))
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|c| c.is_ascii_digit()))
}

fn names_function(line: &str, name: &str) -> bool {
    let mut rest = line;
    while let Some(index) = rest.find(name) {
        let before = rest[..index].chars().next_back();
        let after = rest[index + name.len()..].chars().next();
        let boundary = |character: Option<char>| {
            character.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_')
        };
        if boundary(before) && boundary(after) {
            return true;
        }
        rest = &rest[index + name.len()..];
    }
    false
}

fn module_match(module: &Path, c_name: &str, c_line: &str) -> Option<usize> {
    let rust = fs::read_to_string(module).ok()?;
    let declarations = read_sidecar(module).unwrap_or_default();
    if !declarations
        .keys()
        .any(|symbol| matches_symbol(symbol, c_name))
    {
        return names_function(c_line, c_name)
            .then(|| function_line(&rust, c_name))
            .flatten();
    }
    let mut found = declarations.iter().filter_map(|(symbol, snippet)| {
        if !matches_symbol(symbol, c_name) {
            return None;
        }
        let snippet_hit = snippet.lines().any(|line| line.trim() == c_line);
        if snippet_hit || names_function(c_line, c_name) {
            function_line(&rust, symbol)
        } else {
            None
        }
    });
    let rust_line = found.next()?;
    found.next().is_none().then_some(rust_line)
}

/// Finds an emitted function for a captured C declaration line.
///
/// The emitted symbol must carry the C name. A sidecar snippet match is
/// preferred. C2Rust omits header-defined functions from the sidecar, so those
/// match when the C line names the function and a module declares it. A static
/// header function is emitted into every including module; the module named
/// after the source wins, then the first in path order.
/// Returned paths are relative to the output.
pub fn declaration(
    root: &Path,
    source: &Path,
    c_name: &str,
    line: u32,
) -> Option<(PathBuf, usize)> {
    let files = rust_files(&root.join("src"));
    let original = fs::read_to_string(source).ok()?;
    let line = usize::try_from(line).ok()?.checked_sub(1)?;
    let c_line = original.lines().nth(line)?.trim();
    if c_line.is_empty() {
        return None;
    }
    let first = |modules: &[&Path]| {
        modules.iter().find_map(|module| {
            let rust_line = module_match(module, c_name, c_line)?;
            let relative = module.strip_prefix(root).ok()?.to_path_buf();
            Some((relative, rust_line))
        })
    };
    if let Some(module) = matching_module(&files, source)
        && let Some(hit) = first(&[module])
    {
        return Some(hit);
    }
    let modules: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    first(&modules)
}

/// True when any emitted module declares the C function, possibly with a numeric suffix.
/// C2Rust drops unused static functions, which then have nothing to map to.
pub fn emitted(root: &Path, c_name: &str) -> bool {
    rust_files(&root.join("src")).iter().any(|module| {
        fs::read_to_string(module).is_ok_and(|rust| {
            rust.lines().any(|line| {
                line.split_once("fn ").is_some_and(|(_, signature)| {
                    signature
                        .split_once('(')
                        .is_some_and(|(symbol, _)| matches_symbol(symbol, c_name))
                })
            })
        })
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("oxidise-map-{label}-{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        dir
    }

    fn write_module(root: &Path, stem: &str, rust: &str, sidecar: &str) {
        fs::write(root.join("src").join(format!("{stem}.rs")), rust).unwrap();
        fs::write(
            root.join("src").join(format!("{stem}.c_decls.json")),
            sidecar,
        )
        .unwrap();
    }

    #[test]
    fn maps_a_c_file_function_from_its_sidecar_snippet() {
        let root = scratch("c-file");
        let source = root.join("demo.c");
        fs::write(&source, "int add(int n) {\n    return n + 1;\n}\n").unwrap();
        write_module(
            &root,
            "demo",
            "pub unsafe extern \"C\" fn add(n: i32) -> i32 {\n    n + 1\n}\n",
            "{\"add\":\"int add(int n) {\\n    return n + 1;\\n}\"}",
        );
        let mapped = declaration(&root, &source, "add", 1).unwrap();
        assert_eq!(mapped.0, PathBuf::from("src").join("demo.rs"));
        assert_eq!(mapped.1, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_a_header_function_when_the_sidecar_was_sliced_from_the_c_file() {
        let root = scratch("header");
        let header = root.join("jsmn.h");
        fs::write(
            &header,
            "static int jsmn_parse_primitive(void) {\n    return 1;\n}\n",
        )
        .unwrap();
        write_module(
            &root,
            "jsmn",
            "unsafe extern \"C\" fn jsmn_parse_primitive() -> i32 {\n    1\n}\n",
            "{\"jsmn_parse_primitive\":\"#include \\\"jsmn.h\\\"\"}",
        );
        let mapped = declaration(&root, &header, "jsmn_parse_primitive", 1).unwrap();
        assert_eq!(mapped.0, PathBuf::from("src").join("jsmn.rs"));
        assert_eq!(mapped.1, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_a_header_function_into_the_including_translation_unit() {
        let root = scratch("adapter");
        let header = root.join("json.h");
        fs::write(
            &header,
            "json_weak struct json_value_s *json_parse_ex(const void *src) {\n    return 0;\n}\n",
        )
        .unwrap();
        write_module(
            &root,
            "adapter",
            "pub unsafe extern \"C\" fn json_parse_ex(src: *const u8) -> *mut u8 {\n    0 as *mut u8\n}\n",
            "{\"json_parse_ex\":\"#include \\\"json.h\\\"\"}",
        );
        let mapped = declaration(&root, &header, "json_parse_ex", 1).unwrap();
        assert_eq!(mapped.0, PathBuf::from("src").join("adapter.rs"));
        assert_eq!(mapped.1, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_a_definition_whose_line_repeats_a_prototype() {
        let root = scratch("prototype");
        let header = root.join("json.h");
        fs::write(
            &header,
            "json_parse_ex(const void *src);\njson_parse_ex(const void *src) {\n    return 0;\n}\n",
        )
        .unwrap();
        write_module(
            &root,
            "adapter",
            "pub unsafe extern \"C\" fn json_parse_ex(src: *const u8) -> i32 {\n    0\n}\n",
            "{}",
        );
        let mapped = declaration(&root, &header, "json_parse_ex", 2).unwrap();
        assert_eq!(mapped.1, 1);
        assert!(emitted(&root, "json_parse_ex"));
        assert!(!emitted(&root, "ks_len"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_a_header_function_missing_from_the_sidecar() {
        let root = scratch("unlisted");
        let header = root.join("kstring.h");
        fs::write(
            &header,
            "static inline int kputl(long c, kstring_t *s) {\n    return 0;\n}\n",
        )
        .unwrap();
        write_module(
            &root,
            "kstring",
            "unsafe extern \"C\" fn ksprintf() -> i32 {\n    0\n}\nunsafe extern \"C\" fn kputl(c: i64, s: *mut u8) -> i32 {\n    0\n}\n",
            "{\"ksprintf\":\"int ksprintf(void) { return 0; }\"}",
        );
        let mapped = declaration(&root, &header, "kputl", 1).unwrap();
        assert_eq!(mapped.0, PathBuf::from("src").join("kstring.rs"));
        assert_eq!(mapped.1, 4);
        assert!(declaration(&root, &header, "missing", 1).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn maps_a_header_function_emitted_by_two_modules_to_the_first() {
        let root = scratch("ambiguous");
        let header = root.join("shared.h");
        fs::write(&header, "static int shared(void) {\n    return 1;\n}\n").unwrap();
        write_module(
            &root,
            "left",
            "unsafe extern \"C\" fn shared() -> i32 {\n    1\n}\n",
            "{\"shared\":\"#include \\\"shared.h\\\"\"}",
        );
        write_module(
            &root,
            "right",
            "unsafe extern \"C\" fn shared() -> i32 {\n    1\n}\n",
            "{\"shared\":\"#include \\\"shared.h\\\"\"}",
        );
        let mapped = declaration(&root, &header, "shared", 1).unwrap();
        assert_eq!(mapped.0, PathBuf::from("src").join("left.rs"));
        fs::remove_dir_all(root).unwrap();
    }
}
