# Oxidise

Oxidise migrates a C project toward Rust. v1 wraps C2Rust as a pinned subprocess. It does not fork C2Rust, and Galois, Inc. and Immunant, Inc. do not endorse Oxidise.

C2Rust tag `v0.22.1`, commit `e9ccd715597f7d63e8635629f4450e040a230118`. Copyright 2017-2019 Galois, Inc., Immunant, Inc. Licence: BSD-3-Clause, copied in `third_party/licenses/c2rust-e9ccd715-LICENSE`.

The project licence is MIT OR Apache-2.0. See `LICENSE-MIT` and `LICENSE-APACHE`.

## Fixture

Open the devcontainer in `.devcontainer`. The image is the supported environment. Linux is the reference host. The first image pull is not part of the 15-minute contributor path.

```text
cargo xtask build-shim
cargo test -p oxidise --test walking_skeleton
```

`cargo xtask build-shim` needs the LLVM 23.1.7 tree unpacked at `LLVM_PREFIX` (the image uses `/opt/llvm`). The walking skeleton runs a layout `cargo check` and then the pinned `c2rust` binary. On a machine without that binary the test records the miss. It does not report success.

## Mixed C and Rust demo

Run this in the Linux reference environment with Clang, CMake, Ninja, and the pinned C2Rust executable on PATH.

```sh
cargo xtask build-shim
cargo build --locked -p oxidise
repo="$PWD"
demo="$(mktemp -d)"
cp -R tests/fixtures/mixed_project "$demo/project"
oxidise="$repo/target/debug/oxidise"
shim="$repo/target/shim/oxidise-clang-shim"

"$oxidise" init "$demo/project"
"$oxidise" analyze --project "$demo/project" --trusted --shim "$shim"
"$oxidise" migrate "$demo/project" --trusted --shim "$shim" \
  --module packet.c --use-rust --layout layout.json --out "$demo/migration"
"$oxidise" verify --project "$demo/migration"
"$oxidise" report --project "$demo/migration" --format md
```

The report retains the Cargo build, original C tests, C tests linked against the Rust library, sanitizer run, and ABI layout results. It marks the differential check as unrun unless a paired probe is supplied.

Set `OXIDISE_TEST_SHIM="$shim"` and run `cargo test -p oxidise --test real_project -- --ignored` for the native tests, including the deliberate test failure.

Run `"$oxidise" bench --tier A,B` for the corpus inventory, or supply a prepared project manifest to measure wrapped and direct C2Rust. See [the migration guide](docs/book/src/migrate.md) for the evaluation inputs.

## Disk

The devcontainer downloads the official LLVM 23.1.7 Linux archive (about 2 GB compressed) and builds the pinned C2Rust binary while the image builds.
