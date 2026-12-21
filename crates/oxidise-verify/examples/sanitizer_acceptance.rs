//! Run the trusted sanitizer fixtures in the reference Linux devcontainer.
//!
//! ```sh
//! cargo run -p oxidise-verify --example sanitizer_acceptance
//! ```

use std::error::Error;
use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use oxidise_verify::sanitizer_c;

fn main() -> Result<(), Box<dyn Error>> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let scratch = std::env::temp_dir().join(format!(
        "oxidise-sanitizer-{}-{timestamp}",
        std::process::id()
    ));
    fs::create_dir(&scratch)?;

    let executable = scratch.join(format!("probe{}", std::env::consts::EXE_SUFFIX));
    let result = check_fixtures(&executable);
    let _ = fs::remove_file(executable);
    let cleanup = fs::remove_dir(scratch);
    result?;
    cleanup?;
    Ok(())
}

fn check_fixtures(executable: &Path) -> Result<(), Box<dyn Error>> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let clean = sanitizer_c(&fixtures.join("m16_sanitizer_clean.c"), executable)?;
    if !clean.passed {
        return Err(io::Error::other(format!(
            "FR-VER-005: clean fixture failed: {}",
            clean.detail
        ))
        .into());
    }

    let overflow = sanitizer_c(&fixtures.join("m16_sanitizer_overflow.c"), executable)?;
    if overflow.passed
        || !overflow.detail.starts_with("source UB: ")
        || !overflow.detail.contains("signed integer overflow")
    {
        return Err(io::Error::other(format!(
            "FR-VER-005: expected source UB for signed integer overflow: {}",
            overflow.detail
        ))
        .into());
    }

    println!(
        "Clean arithmetic passed ASan and UBSan. Signed integer overflow was classified as source UB."
    );
    Ok(())
}
