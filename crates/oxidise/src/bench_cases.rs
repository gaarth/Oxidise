use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, ensure};
use oxidise_verify::differential::{DifferentialCase, DifferentialOutcome, run};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    image: String,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    contract: String,
    input: PathBuf,
    c: PathBuf,
    rust: PathBuf,
    baseline: Option<PathBuf>,
}

#[derive(Default, Serialize)]
struct Count {
    agreements: usize,
    mismatches: usize,
    execution_failures: usize,
}

impl Count {
    fn add(&mut self, outcome: DifferentialOutcome) {
        match outcome {
            DifferentialOutcome::Agreement => self.agreements += 1,
            DifferentialOutcome::Mismatch { .. } => self.mismatches += 1,
            DifferentialOutcome::ExecutionFailure { .. } => self.execution_failures += 1,
        }
    }
}

pub(crate) fn measure(manifest: &Path) -> Result<Value> {
    let root = manifest.canonicalize()?;
    let collection: Collection = serde_json::from_slice(&fs::read(&root)?)
        .with_context(|| format!("loading benchmark cases from {}", root.display()))?;
    let parent = root
        .parent()
        .context("case manifest requires a parent directory")?;
    ensure!(
        !collection.cases.is_empty(),
        "the benchmark lists no input cases"
    );
    let mut migrated = Count::default();
    let mut baseline = Count::default();
    for case in &collection.cases {
        let c = parent.join(&case.c).canonicalize()?;
        let mut input = Vec::new();
        fs::File::open(parent.join(&case.input))?
            .take(1024 * 1024 + 1)
            .read_to_end(&mut input)?;
        let compare = |path: &Path, count: &mut Count| -> Result<()> {
            let rust = parent.join(path).canonicalize()?;
            let result = run(DifferentialCase {
                contract_id: &case.contract,
                id: &case.id,
                image_id: &collection.image,
                c_executable: &c,
                rust_executable: &rust,
                input: &input,
                timeout: Duration::from_secs(15),
            });
            count.add(result.outcome);
            Ok(())
        };
        compare(&case.rust, &mut migrated)?;
        if let Some(path) = &case.baseline {
            compare(path, &mut baseline)?;
        }
    }
    Ok(json!({
        "cases": collection.cases.len(),
        "migrated": migrated,
        "direct_c2rust": baseline,
    }))
}
