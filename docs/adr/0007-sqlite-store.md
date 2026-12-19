ADR-007: The local store is SQLite when that crate lands

Status: accepted

Context: The provenance store is a separate crate. This workspace does not create `oxidise-store`. That path is Siddhant's when an issue names it.

Decision: IR in this tree is JSON and the length-prefixed codec in `oxidise-ir`. SQLite, via `rusqlite` 0.44.0, remains the store named by the stack. Postgres is not a v1 dependency.

Alternatives considered: Putting SQLite inside `oxidise-ir` now. Using an in-memory map as a finished store.

Consequences: The MSRV stays 1.89 so the store crate can use `rusqlite` later. No database file is written by the crates in this change.

Evidence: `docs/TECH_STACK.md` section 5.3. `docs/OXIDISE_PRD.md` section 9.2.
