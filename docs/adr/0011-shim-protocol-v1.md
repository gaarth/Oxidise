ADR-011: Shim protocol v1

Status: accepted

Context: The Rust client has to parse shim stdout before analysis or the ladder depend on it. Stdout is data.

Decision: Protocol version `1` is a JSON object with `protocol_version` and `units`. Each unit has one list of functions and one list of structs, plus includes, GNU flags, CFG blocks, and macro chains. A document that adds a field is rejected. `--protocol-version` prints `1` and exits 0.

Alternatives considered: Length-prefixed binary on the shim stdout. Sharing Clang types with `oxidise-ir`.

Consequences: `oxidise-frontend` is the parser. A non-zero shim status or a timeout is `FrontendError`. The project ingest keeps sibling units.

Evidence: `docs/V1_V2_IMPLEMENTATION_PLAN.md` section 3, v1 week 2. The shim has not been linked against LLVM 23.1.7 in this session.
