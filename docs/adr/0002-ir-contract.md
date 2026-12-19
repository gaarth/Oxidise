ADR-002: IR is the contract between stages

Status: accepted

Context: Later stages need one model of the program. Reading C again in each stage would fork the meaning of a line.

Decision: `oxidise-ir` schema 1.0.0 is the contract. The shim is the stage that reads C. Other stages consume IR. The CLI may hash source bytes for a cache key.

Alternatives considered: Passing Clang ASTs between Rust crates. Treating C2Rust's Rust text as the data model.

Consequences: C2Rust output is an input to source mapping and is not stored as IR. Schema changes are interface PRs.

Evidence: `docs/OXIDISE_PRD.md` section 9.2. `docs/TECH_STACK.md` section 3.2.
