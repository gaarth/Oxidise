ADR-003: L0 sits behind L0Engine and wraps C2Rust

Status: accepted

Context: v1 needs faithful unsafe Rust. Writing an emitter in v1 spends the milestone on a second compiler.

Decision: `oxidise-l0` defines `L0Engine`. The v1 backend spawns C2Rust commit `e9ccd715597f7d63e8635629f4450e040a230118` and does not edit that checkout. Oxidise owns the IR. An in-tree emitter is not part of v1. SP-09 has not recorded a go or no-go in this workspace.

Alternatives considered: Forking C2Rust. Linking `c2rust-transpile` into the workspace. Starting the in-tree emitter before the spike is measured.

Consequences: A missing `c2rust` binary is an error that names the commit. It is not a successful translation. `.cpp` inputs are rejected.

Evidence: `docs/OXIDISE_PRD.md` section 9.2 and FR-L0-006. `docs/TECH_STACK.md` section 5.11.
