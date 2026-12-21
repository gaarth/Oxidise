ADR-016: CLI commands for analysis, verification, and the report

Status: proposed

Context: Issue 6 asks the `oxidise` binary to call `oxidise-analysis`, `oxidise-verify`, `oxidise-report`, and `oxidise-store`. The PRD names `oxidise analyze`, `oxidise verify`, and `oxidise report`. Those commands are not in the binary yet. `oxidise-store` can load a unit, a bundle blob, and a record history by id. It has no list-all-records call. R-HR-03 requires this CLI surface to land before the wiring PR.

Decision: Issue 6 adds explicit inputs for running the existing analysis, build-gate, and report APIs in isolation. These inputs provide the first CLI integration for M1.7.

- `oxidise analyze --ir <bundle.json> [--store <dir>]` reads an IR bundle, opens the store at `<dir>/oxidise.sqlite` with blobs in `<dir>/blobs`, writes the bundle, runs `analyse_bundle`, and prints the evidence. `--dry-run` runs the analysis and writes nothing.
- `oxidise verify --crate <dir>` runs `run_cargo_gates` on that crate directory and prints the `GateReport`. A failing build gate exits non-zero. A missing tool is an error, not a pass.
- `oxidise report --record <id> [--store <dir>] [--format json|md|html]` loads the latest stored JSON for that id, seals it as a Decision Record, and prints `render()`. `--dry-run` prints the report and writes no files.

`--json`, `--quiet`, `--verbose`, and `--no-network` stay the global flags already on the binary. `oxidise migrate` keeps its current flags. Wiring those commands follows this ADR and the separate CLI dependency PRs.

Alternatives considered: Folding analysis, verification, and the report into `oxidise migrate` with no new commands. Adding a store method that lists every record. Calling the Clang shim from `analyze` in the same change.

Consequences: Issue 6 covers the explicit inputs above. The v1 project workflow also needs `oxidise analyze` to build IR from the captured C project and produce the migration plan and risk map. `oxidise verify [module]` must run the M1.6 verification stack on migrated code, including the applicable original tests, differential, sanitizer, and layout layers. A build-gate result alone gives no evidence for those layers. `oxidise report [--format html|md|json]` must render project-level results, with failed or skipped verification visible. These behaviors remain M1.7 acceptance work and must use reviewed interfaces when they need changes across ownership zones.

FR-CLI-001 through FR-CLI-003 still apply to the project workflow. Long-running commands must resume and show progress with ETA, dry runs must avoid writes, and repeat runs with identical inputs must yield deterministic outputs. The issues for those steps must test these requirements before the v1 release.

Evidence: `docs/OXIDISE_PRD.md` section 7.14 and Appendix A. `docs/adr/0015-decision-record-schema.md`. Issue 6.
