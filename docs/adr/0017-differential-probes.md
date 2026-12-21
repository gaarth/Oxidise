ADR-017: Differential verification with paired executable probes

Status: proposed

Context: M1.6 requires comparison of C and migrated Rust on identical inputs. The current verifier can compare two strings supplied by its caller. It has no execution count, cannot distinguish a harness failure from a difference in behavior, and does not enforce the sandbox required by FR-SEC-009.

Decision: The verifier runs a C probe and a migrated Rust probe for each case. A request identifies the module's behavior contract, the stable case id, one input byte sequence, a locally available Linux runtime image by content id, and the two probe executable paths. Both probes read exactly the case bytes from standard input and write a nonempty deterministic observation to standard output when they complete. The module contract defines the observation encoding, including return values, outputs, application errors, and API-visible side effects that it covers. Application errors are observations. A failed probe process is an execution failure.

The verifier runs each probe in a fresh container with networking disabled, a non-root user, no added privileges or capabilities, a read-only root filesystem, and only its own read-only executable mount. The caller selects the runtime image before execution. Pulling an image during verification is forbidden. The verifier limits CPU, memory, process count, wall time, and captured bytes. It terminates the container and reclaims resources on failure, timeout, or excess output. If the sandbox or its limits cannot be applied, the verifier returns an execution failure without a host fallback. The invocation never mounts the repository or Docker socket into a probe container. Probe builds are separate and must also run in a sandbox when they execute project code.

The result carries the behavior contract and case ids and one of three outcomes:

- Agreement means both probes exited successfully and emitted identical observation bytes.
- Mismatch means both probes exited successfully and emitted observations that differ. It carries the byte offset of the first difference and both observed lengths, without embedding the raw input or output in reports.
- Execution failure identifies the affected side and whether setup, exit status, deadline, output limit, observation, or cleanup prevented a comparison. Its diagnostics are bounded.

Only agreement passes the differential layer. Count compared pairs separately from execution failures. Neither outcome classifies undefined behavior in the original C. That classification requires independent sanitizer evidence for the same case. The Cargo build gate and existing Decision Record schema stay as defined. Persisting the new result in a Decision Record requires an agreed schema mapping.

Alternatives considered: Host subprocesses, which cannot enforce the required sandbox. Treating matching exit codes as equivalent, which could accept two crashed probes. Comparing process logs, which includes diagnostics outside the behavior contract.

Consequences: The CLI and ladder can consume the outcome through the verifier API once the implementation lands. Each project's probe must encode enough observable state for the comparison to be meaningful. A single matching case establishes agreement for the recorded input and contract. Acceptance tests must build and run actual C and Rust fixture probes and demonstrate an agreement, an intentional arithmetic-result difference, a runner failure, and enforcement of the sandbox limits. The scorecard reports the number of compared pairs it actually ran.

Evidence: `docs/IMPLEMENTATION_PLAN.md` M1.6. `docs/OXIDISE_PRD.md` FR-VER-003, FR-VER-005, FR-VER-013, FR-SEC-009, and NFR-001. Issue 19.
