use std::path::{Path, PathBuf};
use std::time::Duration;

use oxidise_verify::differential::{
    DifferentialCase, DifferentialOutcome, ProbeFailure, ProbeSide, run,
};

#[test]
fn mutable_image_tag_fails_shared_setup_before_either_probe_runs() {
    let result = run(DifferentialCase {
        contract_id: "arithmetic",
        id: "single-byte-case",
        image_id: "runtime:latest",
        c_executable: Path::new("unused-c"),
        rust_executable: Path::new("unused-rust"),
        input: &[255],
        timeout: Duration::from_secs(1),
    });
    assert_eq!(result.contract_id, "arithmetic");
    assert_eq!(result.case_id, "single-byte-case");
    assert!(matches!(
        result.outcome,
        DifferentialOutcome::ExecutionFailure {
            side: None,
            failure: ProbeFailure::Setup(message),
        } if message.contains("local image id")
    ));
}

#[test]
#[ignore = "needs a local Docker image and compiled Linux fixtures"]
fn actual_probes_distinguish_mismatch_from_execution_failure() {
    let directory = PathBuf::from(std::env::var_os("OXIDISE_PROBE_DIR").unwrap());
    let image = std::env::var("OXIDISE_PROBE_IMAGE").unwrap();
    let sample = |c: &str, rust: &str, input: &[u8], milliseconds| {
        let c = directory.join(c);
        let rust = directory.join(rust);
        run(DifferentialCase {
            contract_id: "arithmetic",
            id: "single-byte-case",
            image_id: &image,
            c_executable: &c,
            rust_executable: &rust,
            input,
            timeout: Duration::from_millis(milliseconds),
        })
        .outcome
    };
    assert_eq!(
        sample("c-probe", "rust-probe", &[255], 3000),
        DifferentialOutcome::Agreement
    );
    assert_eq!(
        sample("c-probe", "mismatch-probe", &[255], 3000),
        DifferentialOutcome::Mismatch {
            offset: 0,
            c_len: 1,
            rust_len: 1,
        }
    );
    assert_eq!(
        sample("probe.sh", "probe.sh", b"clean\nhello\0world", 3000),
        DifferentialOutcome::Agreement
    );
    assert_eq!(
        sample("probe.sh", "probe.sh", b"timeout\n", 1800),
        DifferentialOutcome::ExecutionFailure {
            side: Some(ProbeSide::C),
            failure: ProbeFailure::Deadline,
        }
    );
    assert_eq!(
        sample("probe.sh", "probe.sh", b"excess\n", 3000),
        DifferentialOutcome::ExecutionFailure {
            side: Some(ProbeSide::C),
            failure: ProbeFailure::OutputLimit,
        }
    );
    assert!(matches!(
        sample("probe.sh", "probe.sh", b"failed\n", 3000),
        DifferentialOutcome::ExecutionFailure {
            side: Some(ProbeSide::C),
            failure: ProbeFailure::Execution(message),
        } if message.contains("fixture exited")
    ));
}
