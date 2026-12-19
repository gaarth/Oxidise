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

SP-09 has not been measured in this tree. `cargo xtask sp09` exits with an error that names the spike. It does not invent a compile rate.

## Disk

The devcontainer downloads the official LLVM 23.1.7 Linux archive (about 2 GB compressed) and builds the pinned C2Rust binary while the image builds.
