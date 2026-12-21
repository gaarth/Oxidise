ADR-016: CLI commands for analysis, verification, and the report

Status: proposed

Context: Issue 6 asks the `oxidise` binary to call `oxidise-analysis`, `oxidise-verify`, `oxidise-report`, and `oxidise-store`. The PRD names `oxidise analyze`, `oxidise verify`, and `oxidise report`. Those commands are not in the binary yet. `oxidise-store` can load a unit, a bundle blob, and a record history by id. It has no list-all-records call. R-HR-03 requires this CLI surface to land before the wiring PR.

Decision: The binary gains three commands, and it does not invent store APIs.

- `oxidise analyze --ir <bundle.json> [--store <dir>]` reads an IR bundle, opens the store at `<dir>/oxidise.sqlite` with blobs in `<dir>/blobs`, writes the bundle, runs `analyse_bundle`, and prints the evidence. `--dry-run` runs the analysis and writes nothing.
- `oxidise verify --crate <dir>` runs `run_cargo_gates` on that crate directory and prints the `GateReport`. A rejected module exits non-zero. A missing tool is an error, not a pass.
- `oxidise report --record <id> [--store <dir>] [--format json|md|html]` loads the latest stored JSON for that id, seals it as a Decision Record, and prints `render()`. `--dry-run` prints the report and writes no files.

`--json`, `--quiet`, `--verbose`, and `--no-network` stay the global flags already on the binary. `oxidise migrate` keeps its current flags. Wiring those commands is a later PR, after this ADR and the CLI dependency PR.

Alternatives considered: Folding analysis, verification, and the report into `oxidise migrate` with no new commands. Adding a store method that lists every record. Calling the Clang shim from `analyze` in the same change.

Consequences: The wiring PR implements these flags and no others. A report needs a record id because the store cannot list records. `analyze` takes an IR file because ingest-to-IR is a separate path. The release text still does not say "verified".

Evidence: `docs/OXIDISE_PRD.md` section 7.14 and Appendix A. `docs/adr/0015-decision-record-schema.md`. Issue 6.
