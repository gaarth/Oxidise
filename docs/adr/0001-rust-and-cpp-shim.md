ADR-001: Rust for the engine and C++ for the shim

Status: accepted

Context: The product emits Rust, and the frontend needs Clang's C++ AST, CFG, and macro locations. Libclang's C API is not that view.

Decision: The engine, CLI, IR, ladder, and ingest are Rust. `cpp/oxidise-clang-shim` is an out-of-process C++20 program. The Rust process does not link libclang.

Alternatives considered: A C++ engine. A Go or Python engine. Linking libclang into the Rust binary.

Consequences: A shim crash is a recorded frontend error. The shim is built by `cargo xtask build-shim`, not by `cargo build`.

Evidence: `docs/TECH_STACK.md` sections 2.1 and 2.2. `docs/OXIDISE_PRD.md` section 9.2.
