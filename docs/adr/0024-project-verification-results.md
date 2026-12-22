# ADR 024 - Persist project verification results

Status: implemented in the local v1 candidate

## Context

The build status in Decision Record 1.0.0 represents only the Cargo gate. A successful build supplies no evidence about the original C tests, the mixed implementation, ABI layout, sanitizers, or the paired differential case.

## Decision

An optional `verification.checks` map keeps named checks and their individual statuses. Each check has a diagnostic. Existing records omit the map and remain readable. Project runs write the record IDs and aggregate verification result to `result.json`, persist records in SQLite, and render JSON, Markdown, and HTML. A rejected verification run publishes its diagnostics and returns a failed command status. Analysis and translation failures before verification still return a command error.

`--use-rust` selects the original and mixed tests and a C sanitizer build. CMake projects expose `OXIDISE_USE_RUST` and `OXIDISE_RUST_LIBRARY`. Make projects expose the same variables and provide `check` and `check-rust`. Layout probes compare measured size, alignment, and offsets for the supplied inventory, with known frontend structs required in that inventory. The C compiler receives the Rust host target. Projects with custom ABI flags need a matching probe configuration.

`migrate --require-verification` treats unrun or incomplete required checks as a rejection. `verify --project` reports the saved run and propagates its acceptance status. `report --project` reads the saved Decision Records.

## Evidence

The native fixture exercises CMake capture, Clang IR, C2Rust, the original C tests, the same tests linked to the Rust library, sanitizers, generated layout probes, and reporting. It also changes an expected result to demonstrate rejection and persisted diagnostics.
