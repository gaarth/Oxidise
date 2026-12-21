# Changelog

## [Unreleased]

- Stage real C project migrations, compile and test emitted Rust, and save evidence and review reports before publishing the crate.
- Sandbox CMake build capture and paired probes, and compare measured ABI layouts from the CLI.
- Record the pointer that receives a Clang allocation call.
- Analyze an IR bundle from the CLI and optionally store it in SQLite.
- Fix the Clang shim build with the pinned LLVM 23.1.7 distribution.
- Render a saved Decision Record without writing to its store.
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
