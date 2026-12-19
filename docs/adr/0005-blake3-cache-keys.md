ADR-005: Cache keys are BLAKE3 of the inputs

Status: accepted

Context: Unchanged translation units should not be reparsed. A hash that omits an input will reuse a stale result.

Decision: Content hashes in the IR use BLAKE3 of the canonical JSON of the unit, with the hash field itself empty. The crate is `blake3` 1.8.9. The licence expression used is the Apache-2.0 alternative.

Alternatives considered: SHA-256 from the standard library. A directory cache crate whose version was not pinned.

Consequences: Ids and content hashes are stable for unchanged inputs. A v2 model cache is not implemented here.

Evidence: `docs/TECH_STACK.md` section 5.6. `docs/OXIDISE_PRD.md` section 9.2.
