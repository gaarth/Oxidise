ADR-012: IR schema 1.0.0

Status: accepted

Context: Analysis and the ladder need a frozen shape before they store facts. The schema file is the contract.

Decision: `oxidise_ir::SCHEMA_VERSION` is `1.0.0`. Bundles with another version fail `FR-IR-001`. Unknown fields fail the JSON codec. Ids are BLAKE3 of kind, name, file, line, and column. Every pointer fact has a kind, and `unknown` is valid. The JSON Schema for the bundle is `docs/schemas/ir-1.0.0.json`.

Alternatives considered: A binary-only schema. Letting each crate define its own struct for a function.

Consequences: A later field is a new schema version and an interface PR. The frontend seals content hashes after ids are assigned.

Evidence: `docs/OXIDISE_PRD.md` FR-IR-001, FR-IR-002, FR-IR-004, and FR-IR-008.
