# Architecture

Oxidise is a C migration pipeline. The stack and the crate list are `docs/TECH_STACK.md`. The milestone bar is `docs/IMPLEMENTATION_PLAN.md`.

v1 stages that exist in this tree:

1. `oxidise-ingest` reads a project into `oxidise.toml` and compile commands.
2. `oxidise-clang-shim` is a separate process. `oxidise-frontend` parses its stdout as protocol v1.
3. `oxidise-ir` schema 1.0.0 holds the program.
4. `L0Engine` in `oxidise-l0` spawns C2Rust commit `e9ccd715597f7d63e8635629f4450e040a230118`. C2Rust is not a fork and its types are not the IR.
5. `oxidise-ladder` applies L1 rules and rolls a rule back when tests fail.
6. `oxidise-plan` orders modules. `oxidise` is the CLI.

`oxidise-store` holds IR units in SQLite and content-addressed blobs. Decision Record rows in that store are append-only. `oxidise-analysis` emits evidence from IR schema 1.0.0. Unknown stays unknown. `oxidise-report` writes Decision Records and HTML, Markdown, and JSON reports. A confidence above the evidence-tier cap is rejected. `oxidise-verify` runs cargo gates, differential comparison, and layout checks. A failed layer rejects the module. `oxidise-llm` and `oxidise-review` are not created in v1.

SP-09 has not been measured here. The shim has not been linked against the LLVM tarball here.
