ADR-006: Points-to stays a worklist until SP-04

Status: accepted

Context: Ownership and alias facts are Siddhant's analysis crate. v1 does not need a Datalog runtime to publish the IR.

Decision: This workspace does not depend on `ascent` or Soufflé. Pointer facts written by the frontend use kind `unknown` unless a later analysis sets `nullable`. L1 does not treat `unknown` as `Option`.

Alternatives considered: Adding `ascent` 0.8.1 in v1. Encoding a points-to solver inside the ladder.

Consequences: SP-04 remains Siddhant's spike in v2. The schema has a place for the fact without inventing the proof.

Evidence: `docs/OXIDISE_PRD.md` section 9.2. `docs/TECH_STACK.md` section 5.4.
