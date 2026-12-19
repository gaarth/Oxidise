ADR-010: Rust toolchain pin 1.100.1

Status: accepted

Context: Oxidise develops on one pinned stable channel so two machines and CI share a compiler. The project MSRV is 1.89 because `rusqlite` 0.44.0 declares that MSRV. Edition 2024 is the edition named in `docs/TECH_STACK.md` section 2.1. C2Rust's own checkout at `e9ccd715` selects `nightly-2022-08-08` through its toolchain file. That nightly is not Oxidise's toolchain.

Decision: `rust-toolchain.toml` pins channel `1.100.1` with components `rustfmt`, `clippy`, `rust-src`, and `rust-analyzer`. `rustfmt.toml` sets edition 2024. `clippy.toml` sets `msrv` to 1.89.0. A later bump is a new pin ADR.

Alternatives considered: An unpinned `stable` channel. A nightly default for Oxidise. Following C2Rust's `nightly-2022-08-08` for the whole workspace.

Consequences: Contributors and CI use 1.100.1. The MSRV build remains 1.89. The C2Rust subprocess keeps its own toolchain inside its checkout. `rust-analyzer` is part of the pin; this session did not open the editor component.

Evidence: `docs/TECH_STACK.md` sections 2.1 and 9.1. The devcontainer base image digest and the LLVM 23.1.7 tarball checksums are recorded in `.devcontainer/Dockerfile` from the Ubuntu registry and the GitHub release `llvmorg-23.1.7` on 14 December 2026. CMake's successful configure, the image build, and the `-std=` flag that a linked shim actually used were not run: Docker is not installed on this machine.
