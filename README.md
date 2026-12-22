# Oxidise

Oxidise translates C to Rust with pinned C2Rust and can apply L1 rewrites that pass local checks.

## Quick start

With Oxidise installed, convert a standalone C file in two commands.

```sh
oxidise init hello.c
oxidise migrate hello.c --level 1
```

The Rust crate is at `oxidise-migration/rust`. If `hello.c` defines `main`, run it with
`cargo run --manifest-path oxidise-migration/rust/Cargo.toml`.

For a trusted local CMake or Make project, run these from the same working directory.

```sh
oxidise init ./c-project
oxidise migrate --level 1
oxidise report --format md
```

Init uses an existing compilation database or captures one with CMake and Ninja or
Bear and Make. Bear runs the default Make target. To select a single captured source,
use `oxidise migrate src/module.c --level 1`.

```sh
oxidise analyze
oxidise plan
oxidise migrate src/module.c --level 0 --dry-run
oxidise verify
oxidise report --format html
```

Level 0 keeps C2Rust output. Level 1 is the default and verifies each proposed
rewrite. Migration writes to a new directory. Use `--out other-directory` to
change it and `--project other-directory` with verify or report to read it.
`oxidise verify src/module.c` checks that the published crate includes that module
and runs fresh Cargo gates for the crate. `--use-rust` enables original and mixed
C/Rust tests for a project with the [build integration](docs/book/src/migrate.md).

## Install

Use Linux, WSL, or the repository devcontainer. You need Rust, CMake, Ninja, the
LLVM/Clang development packages, and pinned `c2rust` on PATH. Install Bear if you
need Make capture. The reference environment already supplies LLVM and C2Rust.

From the Oxidise checkout, install the CLI and place the shim beside it.

```sh
cargo install --locked --path crates/oxidise
cargo xtask build-shim
install target/shim/oxidise-clang-shim "${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin/"
```

Oxidise finds the shim beside the executable, in the checkout's `target/shim/`,
or through `OXIDISE_SHIM` or PATH. The build finds LLVM at `/opt/llvm` or through
`llvm-config` on PATH. `LLVM_PREFIX` and `--shim` remain available as overrides.
Project commands execute locally by default. Pass `--image` with a provisioned
local toolchain image to sandbox analysis and migration.

## Checks and benchmarks

From the checkout, fetch the pinned sources and run the corpus against direct C2Rust.

```sh
python3 benchmarks/corpus/prepare.py
oxidise bench --tier A,B
```

Preparation needs Git and Python 3.12 or later. The benchmark uses the prepared
sources and runs offline. The paired CMake/Make smoke and the ten-case SP-09 pilot are separate runs
in [benchmarks](benchmarks/sp09/README.md).

C2Rust is pinned to tag `v0.22.1`, commit `e9ccd715597f7d63e8635629f4450e040a230118`.
Its [BSD-3-Clause licence](third_party/licenses/c2rust-e9ccd715-LICENSE) covers
the external C2Rust subprocess. Oxidise is MIT OR Apache-2.0.
