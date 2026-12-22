use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use thiserror::Error;

const CONTROL_TIMEOUT: Duration = Duration::from_secs(5);
const CONTROL_BYTES: usize = 4096;
const INPUT_BYTES: usize = 1024 * 1024;
const OUTPUT_BYTES: usize = 64 * 1024;
static NEXT_CONTAINER: AtomicU64 = AtomicU64::new(0);

pub(super) fn run_workspace(
    image: &str,
    project: &Path,
    stage: &Path,
    workdir: &str,
    args: &[String],
    timeout: Duration,
) -> Result<std::process::Output, ProbeFailure> {
    let endpoint = prepare_runtime(image)?;
    let name = container_name()?;
    let project_mount = workspace_mount(project, "/project", true)?;
    let stage_mount = workspace_mount(stage, "/stage", false)?;
    let user = workspace_user(stage)?;
    let mut create = docker(&endpoint);
    create.args([
        "create",
        "--name",
        &name,
        "--pull=never",
        "--network=none",
        "--read-only",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--user",
        &user,
        "--memory=2g",
        "--memory-swap=2g",
        "--pids-limit=128",
        "--cpus=2",
        "--log-driver=none",
        "--no-healthcheck",
        "--workdir",
        workdir,
        "--tmpfs=/tmp:rw,nosuid,nodev,size=768m",
        "--env=CARGO_NET_OFFLINE=true",
        "--env=CARGO_HOME=/tmp/cargo",
        "--env=CARGO_TARGET_DIR=/stage/cargo-target",
        "--env=CARGO_BUILD_BUILD_DIR=/stage/cargo-target",
        "--mount",
        &project_mount,
        "--mount",
        &stage_mount,
    ]);
    clear_proxies(&mut create);
    let (program, arguments) = args
        .split_first()
        .ok_or_else(|| ProbeFailure::Setup("workspace command is empty".into()))?;
    create.args(["--entrypoint", program, image]);
    create.args(arguments);
    if let Err(err) = run_control(create) {
        remove_container(&endpoint, &name)?;
        return Err(err);
    }
    let mut start = docker(&endpoint);
    start.args(["start", "--attach", &name]);
    let result = run_command(start, &[], timeout, 64 * 1024 * 1024);
    remove_container(&endpoint, &name)?;
    let output = result?;
    Ok(std::process::Output {
        status: output.status,
        stdout: output.stdout,
        stderr: output.stderr,
    })
}

fn workspace_mount(path: &Path, target: &str, readonly: bool) -> Result<String, ProbeFailure> {
    if !path.is_dir() {
        return Err(ProbeFailure::Setup("expected a workspace directory".into()));
    }
    let source = mount_source(path)?;
    let mode = if readonly { ",readonly" } else { "" };
    Ok(format!("type=bind,src={source},dst={target}{mode}"))
}

fn mount_source(path: &Path) -> Result<&str, ProbeFailure> {
    let source = path
        .to_str()
        .filter(|text| path.is_absolute() && !text.contains([',', '"', '\r', '\n']))
        .ok_or_else(|| ProbeFailure::Setup("expected an absolute local mount path".into()))?;
    #[cfg(windows)]
    {
        let source = source.strip_prefix(r"\\?\").unwrap_or(source);
        if !source.as_bytes().get(1).is_some_and(|byte| *byte == b':') {
            return Err(ProbeFailure::Setup("expected a local drive mount".into()));
        }
        Ok(source)
    }
    #[cfg(not(windows))]
    Ok(source)
}

#[cfg(unix)]
fn workspace_user(stage: &Path) -> Result<String, ProbeFailure> {
    use std::os::unix::fs::MetadataExt;
    let owner = stage
        .metadata()
        .map_err(|err| ProbeFailure::Setup(err.to_string()))?;
    if owner.uid() == 0 || owner.gid() == 0 {
        Ok("65534:65534".into())
    } else {
        Ok(format!("{}:{}", owner.uid(), owner.gid()))
    }
}

#[cfg(not(unix))]
fn workspace_user(_stage: &Path) -> Result<String, ProbeFailure> {
    Ok("65534:65534".into())
}

fn clear_proxies(command: &mut Command) {
    // Docker otherwise supplies proxy settings from client configuration.
    for scheme in ["http", "https", "no", "ftp", "all"] {
        command.arg(format!("--env={scheme}_proxy="));
        command.arg(format!("--env={}_PROXY=", scheme.to_ascii_uppercase()));
    }
}

/// Reason that a paired case could not be compared.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProbeFailure {
    /// Local sandbox or probe setup failed.
    #[error("{0}")]
    Setup(String),
    /// The Docker client or probe failed during execution.
    #[error("{0}")]
    Execution(String),
    /// The allowed wall time elapsed.
    #[error("probe deadline exceeded")]
    Deadline,
    /// A captured stream exceeded its byte limit.
    #[error("probe exceeded output limit")]
    OutputLimit,
    /// The probe exited successfully without a required observation.
    #[error("probe returned no observation")]
    Observation,
    /// Container cleanup could not be confirmed.
    #[error("{0}")]
    Cleanup(String),
}

pub(super) fn run_probe(
    endpoint: &str,
    image: &str,
    executable: &Path,
    input: &[u8],
    timeout: Duration,
) -> Result<Vec<u8>, ProbeFailure> {
    validate_probe(executable, input)?;
    let name = container_name()?;
    let mount = format!(
        "type=bind,src={},dst=/probe,readonly",
        mount_source(executable)?
    );
    let mut create = docker(endpoint);
    create.args([
        "create",
        "--name",
        &name,
        "--pull=never",
        "--interactive",
        "--network=none",
        "--read-only",
        "--cap-drop=ALL",
        "--security-opt=no-new-privileges",
        "--user=65534:65534",
        "--memory=128m",
        "--memory-swap=128m",
        "--pids-limit=32",
        "--cpus=1",
        "--log-driver=none",
        "--no-healthcheck",
        "--workdir=/",
        "--mount",
        &mount,
        "--entrypoint=/probe",
    ]);
    clear_proxies(&mut create);
    create.arg(image);
    if let Err(err) = run_control(create) {
        remove_container(endpoint, &name)?;
        return Err(err);
    }

    let mut start = docker(endpoint);
    start.args(["start", "--attach", "--interactive", &name]);
    let result = run_command(start, input, timeout, OUTPUT_BYTES);
    remove_container(endpoint, &name)?;
    let output = result?;
    match (output.status.success(), output.stdout.is_empty()) {
        (false, _) => Err(ProbeFailure::Execution(output.diagnostics())),
        (true, true) => Err(ProbeFailure::Observation),
        (true, false) => Ok(output.stdout),
    }
}

fn docker(endpoint: &str) -> Command {
    let mut command = Command::new("docker");
    command.args(["--host", endpoint]);
    command
}

pub(super) fn prepare_runtime(image: &str) -> Result<String, ProbeFailure> {
    if !image.strip_prefix("sha256:").is_some_and(|digest| {
        digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
    }) {
        return Err(ProbeFailure::Setup("expected a local image id".to_owned()));
    }
    let mut context = Command::new("docker");
    context.args([
        "context",
        "inspect",
        "--format={{(index .Endpoints \"docker\").Host}}",
    ]);
    let output = run_control(context)?;
    let endpoint = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if !(endpoint.starts_with("unix://") || endpoint.starts_with("npipe:////./pipe/")) {
        return Err(ProbeFailure::Setup(
            "verification requires a local Docker socket".to_owned(),
        ));
    }
    let mut inspect = docker(&endpoint);
    inspect.args([
        "image",
        "inspect",
        "--format={{.Os}} {{json (index .Config \"Volumes\")}}",
        image,
    ]);
    let output = run_control(inspect)?;
    if !matches!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "linux null" | "linux {}"
    ) {
        return Err(ProbeFailure::Setup(
            "expected Linux without declared volumes".into(),
        ));
    }
    Ok(endpoint)
}

fn validate_probe(executable: &Path, input: &[u8]) -> Result<(), ProbeFailure> {
    let mount_path = executable
        .to_str()
        .is_some_and(|path| !path.contains([',', '"', '\r', '\n']));
    let file = executable
        .symlink_metadata()
        .is_ok_and(|data| data.is_file());
    if !(executable.is_absolute() && mount_path && file) {
        return Err(ProbeFailure::Setup(
            "expected an absolute path to a probe file".to_owned(),
        ));
    }
    if input.len() > INPUT_BYTES {
        return Err(ProbeFailure::Setup("input exceeds probe limit".to_owned()));
    }
    Ok(())
}

fn container_name() -> Result<String, ProbeFailure> {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| ProbeFailure::Setup(err.to_string()))?
        .as_nanos();
    let pid = std::process::id();
    let sequence = NEXT_CONTAINER.fetch_add(1, Ordering::Relaxed);
    Ok(format!("oxidise-probe-{pid}-{timestamp}-{sequence}"))
}

fn remove_container(endpoint: &str, name: &str) -> Result<(), ProbeFailure> {
    let mut remove = docker(endpoint);
    remove.args(["rm", "--force", name]);
    let output = run_command(remove, &[], CONTROL_TIMEOUT, CONTROL_BYTES)
        .map_err(|err| ProbeFailure::Cleanup(format!("{name}: {err:?}")))?;
    if !output.status.success() {
        return Err(ProbeFailure::Cleanup(format!(
            "{name}: {}",
            output.diagnostics()
        )));
    }
    Ok(())
}

fn run_control(command: Command) -> Result<ProcessOutput, ProbeFailure> {
    match run_command(command, &[], CONTROL_TIMEOUT, CONTROL_BYTES)? {
        output if output.status.success() && output.stderr.is_empty() => Ok(output),
        output => Err(ProbeFailure::Setup(output.diagnostics())),
    }
}

struct ProcessOutput {
    status: ExitStatus,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl ProcessOutput {
    fn diagnostics(&self) -> String {
        format!("{}: {}", self.status, String::from_utf8_lossy(&self.stderr))
    }
}

enum Event {
    Input(io::Result<()>),
    Stdout(Result<Vec<u8>, ProbeFailure>),
    Stderr(Result<Vec<u8>, ProbeFailure>),
}

fn run_command(
    mut command: Command,
    input: &[u8],
    timeout: Duration,
    output_bytes: usize,
) -> Result<ProcessOutput, ProbeFailure> {
    let started = Instant::now();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| ProbeFailure::Execution(err.to_string()))?;
    let mut stdin = child.stdin.take().expect("stdio configured as piped");
    let stdout = child.stdout.take().expect("stdio configured as piped");
    let stderr = child.stderr.take().expect("stdio configured as piped");
    let (send, receive) = mpsc::channel();
    let input_send = send.clone();
    let stdout_send = send.clone();
    let input = input.to_vec();
    thread::spawn(move || {
        let result = stdin.write_all(&input);
        drop(stdin);
        let _ = input_send.send(Event::Input(result));
    });
    thread::spawn(move || {
        let _ = stdout_send.send(Event::Stdout(read_output(stdout, output_bytes)));
    });
    thread::spawn(move || {
        let _ = send.send(Event::Stderr(read_output(stderr, output_bytes)));
    });
    let result = (|| {
        let mut delivered_input = None;
        let mut stdout = None;
        let mut stderr = None;
        while started.elapsed() < timeout {
            match receive.recv_timeout(Duration::from_millis(5)) {
                Ok(Event::Input(result)) => delivered_input = Some(result),
                Ok(Event::Stdout(result)) => stdout = Some(result?),
                Ok(Event::Stderr(result)) => stderr = Some(result?),
                Err(_) => thread::sleep(Duration::from_millis(5)),
            }
            if delivered_input.is_some()
                && stdout.is_some()
                && stderr.is_some()
                && let Some(status) = child
                    .try_wait()
                    .map_err(|err| ProbeFailure::Execution(err.to_string()))?
            {
                if status.success()
                    && let Some(Err(err)) = delivered_input
                {
                    return Err(ProbeFailure::Execution(err.to_string()));
                }
                return Ok(ProcessOutput {
                    status,
                    stdout: stdout.unwrap_or_default(),
                    stderr: stderr.unwrap_or_default(),
                });
            }
        }
        Err(ProbeFailure::Deadline)
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

fn read_output(source: impl Read, limit: usize) -> Result<Vec<u8>, ProbeFailure> {
    let mut output = Vec::new();
    source
        .take(limit as u64 + 1)
        .read_to_end(&mut output)
        .map_err(|err| ProbeFailure::Execution(err.to_string()))?;
    if output.len() > limit {
        return Err(ProbeFailure::OutputLimit);
    }
    Ok(output)
}
