use std::path::Path;
use std::time::Duration;

mod runner;
pub use runner::ProbeFailure;

/// Runs a tool in a provisioned Linux image with read-only project input.
///
/// The tool reads the project at `/project` and writes artifacts at `/stage`.
pub fn run_workspace(
    image: &str,
    project: &Path,
    stage: &Path,
    workdir: &str,
    args: &[String],
    timeout: Duration,
) -> Result<std::process::Output, ProbeFailure> {
    runner::run_workspace(image, project, stage, workdir, args, timeout)
}

/// One input and a pair of already-built, same-target probes.
pub struct DifferentialCase<'a> {
    /// Stable identity of the module's behaviour contract.
    pub contract_id: &'a str,
    /// Stable identity of the input case.
    pub id: &'a str,
    /// Provisioned runtime image by immutable local id.
    pub image_id: &'a str,
    /// Caller-provided C probe artifact path.
    pub c_executable: &'a Path,
    /// Caller-provided Rust probe artifact path.
    pub rust_executable: &'a Path,
    /// Identical input bytes delivered to both probes.
    pub input: &'a [u8],
    /// Wall-clock budget for each attached probe process.
    pub timeout: Duration,
}

/// One case outcome, tied to the originating contract.
#[derive(Debug, PartialEq, Eq)]
pub struct DifferentialResult<'a> {
    /// Behaviour contract identity.
    pub contract_id: &'a str,
    /// Input case identity.
    pub case_id: &'a str,
    /// Agreement, mismatch, or failure to compare.
    pub outcome: DifferentialOutcome,
}

/// An outcome suitable for a gate without exposing raw observations.
#[derive(Debug, PartialEq, Eq)]
pub enum DifferentialOutcome {
    /// Both probes returned the same nonempty observation.
    Agreement,
    /// Both probes returned observations, but the bytes differed.
    Mismatch {
        /// Index of the first unequal byte or the end of the shorter observation.
        offset: usize,
        /// Bytes in the C observation.
        c_len: usize,
        /// Bytes in the Rust observation.
        rust_len: usize,
    },
    /// A probe or sandbox failed before comparison.
    ExecutionFailure {
        /// Probe side, or `None` for shared setup.
        side: Option<ProbeSide>,
        /// Classified reason for the failure.
        failure: ProbeFailure,
    },
}

/// Side of the comparison that failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeSide {
    /// Original C.
    C,
    /// Migrated Rust.
    Rust,
}

/// Runs both sides in fresh containers. Only agreement passes the differential layer.
pub fn run(case: DifferentialCase<'_>) -> DifferentialResult<'_> {
    let compare = || {
        let endpoint = runner::prepare_runtime(case.image_id).map_err(|failure| {
            DifferentialOutcome::ExecutionFailure {
                side: None,
                failure,
            }
        })?;
        let sample = |side, executable| {
            runner::run_probe(
                &endpoint,
                case.image_id,
                executable,
                case.input,
                case.timeout,
            )
            .map_err(|failure| DifferentialOutcome::ExecutionFailure {
                side: Some(side),
                failure,
            })
        };
        let c = sample(ProbeSide::C, case.c_executable)?;
        let rust = sample(ProbeSide::Rust, case.rust_executable)?;
        let offset = c.iter().zip(&rust).take_while(|(a, b)| a == b).count();
        if offset == c.len() && offset == rust.len() {
            return Ok(DifferentialOutcome::Agreement);
        }
        Ok(DifferentialOutcome::Mismatch {
            offset,
            c_len: c.len(),
            rust_len: rust.len(),
        })
    };
    DifferentialResult {
        contract_id: case.contract_id,
        case_id: case.id,
        outcome: compare().unwrap_or_else(|outcome| outcome),
    }
}
