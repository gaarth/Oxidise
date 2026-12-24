# Changelog

## [Unreleased]

- Map header functions to the emitted Rust declaration when the C2Rust sidecar was sliced from the translation unit.
- Capture standalone C and Make builds, discover LLVM and the shim, and use the active project for the core commands.
- Apply verified source lifts to mapped functions and record each rollback and explicit unsafe justification.
- Rebuild during verification so stale Cargo artifacts cannot approve changed Rust sources.
- Run the pinned jsmn and inih upstream C tests against the original and translated implementations.

- Capture located Clang evidence and run it through the project analysis and SQLite store.
- Migrate captured C modules and persist mixed tests, sanitizer, differential, and layout outcomes.
- Evaluate prepared project manifests against the direct C2Rust baseline.

- Generate a compilation database when initializing a CMake project without one.
- Show review actions, evidence, locations, and build outcomes in human reports.
- Render a stored Decision Record from `oxidise report --record`.
- Run the cargo build gates from `oxidise verify --crate`.
- Record the pointer that receives a Clang allocation call.
- Analyze an IR bundle from the CLI and optionally store it in SQLite.
- Fix the Clang shim build with the pinned LLVM 23.1.7 distribution.
- Keep unresolved free operands separate and restart repeated-free tracking at named allocations.
- Add cargo gates, differential comparison, layout checks, and a sanitizer runner.
- Render Decision Records as JSON, Markdown, and HTML, and reject a confidence above the tier cap.
- Add alloc/free, nullability, and buffer-length evidence on IR fixtures.
- Add the SQLite IR store and append-only Decision Record rows.
- Add the CI skeleton: fmt, clippy, tests on 1.89 and 1.100.1, deny, audit, and a C2Rust licence-only job.
- Publish Decision Record schema 1.0.0 with a nullable rule, a build-status enum, tier caps, and default confidence bands.
- Pin Rust 1.100.1, the workspace, and the LLVM 23.1.7 devcontainer.
- Add the clang shim protocol client and `cargo xtask build-shim`.
- Record the C2Rust `e9ccd715` licence and an unmeasured SP-09 result.
- Add the walking-skeleton layout probe and the M1.1 hygiene files.
- Add `oxidise init` for CMake and Make projects.
- Publish IR schema 1.0.0 with JSON and a length-prefixed codec.
- Map shim JSON into IR, including partial TU failure.
- Add `L0Engine`, the c2rust backend, a test double, and source mapping.
- Add L1 Box/Vec, slice, Option, and unsafe-isolation rules, plus `extern "C"` shims.
- Print the corpus licence gap from `oxidise bench`.
