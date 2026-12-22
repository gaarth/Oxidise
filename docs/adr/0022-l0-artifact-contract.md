ADR-022: Require current-run Rust artifacts from the L0 backend

Status: proposed

Context: The pinned C2Rust process exits successfully for compilation databases without translatable input. Exit status alone cannot establish that the requested translation produced Rust. Reusing an output directory can also make a failed run appear successful.

Decision: Add L0Error::Artifacts with the requested directory and a diagnostic. Keep the request and output record shapes from ADR-013. The C2Rust backend requires an absent or empty output directory, rejects a populated or symlinked output directory before launch, and never deletes caller files. On a zero exit status, require a new Cargo.toml and at least one nonempty Rust source in the output tree. Check artifact paths without following symlinks. Keep nonzero exit statuses as EngineStatus, and keep compiler rejection in CargoCheck. A caller retries in a fresh directory.

Alternatives considered: Trusting exit status, inspecting subprocess log strings, or clearing existing output and attempting translation again.

Consequences: The implementation follow-up makes artifact validation a precondition for returning EngineOutput. Valid artifacts do not establish source mappings. Mapping still needs per-function source evidence. A failed run can leave partial output for inspection.

Evidence: Issue #41, FR-L0-005, ADR-013, and M1.5 in the implementation plan.
