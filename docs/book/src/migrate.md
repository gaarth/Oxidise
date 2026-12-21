# Migrate and compare

Oxidise reads the existing `compile_commands.json` or a CMake database under `build/`. `oxidise plan PROJECT` prints the source order and known blockers. Run `oxidise migrate PROJECT --dry-run` to inspect the plan before creating artifacts.

Use a provisioned local Linux toolchain image identified by its immutable image ID. The image needs pinned Clang, the compiled Oxidise shim, C2Rust, and the generated crate's Rust toolchain. Cargo checks and tests run offline.

```sh
oxidise init ./c-library --container --image "$image_id"
oxidise migrate ./c-library --image "$image_id" --shim /usr/local/bin/oxidise-clang-shim --out ./migration
```

For a project whose build and input you trust, use `--trusted` with the installed toolchain and the shim you built locally.

```sh
oxidise migrate ./c-library --trusted --shim "$PWD/target/shim/oxidise-clang-shim" --out ./migration
```

Use `--binary main` when the translation unit `main.c` should provide the executable entry point. Use a fresh output directory. Oxidise formats the generated sources and publishes them after Cargo check, build, and test pass. The directory contains `rust/`, `ir.json`, the SQLite IR and Decision Record store, and JSON, Markdown, and HTML reports.

Supply `--probe-c` and `--probe-input` with `--binary` to compare the actual generated executable with the original probe before publishing. The comparison uses `--probe-image` when supplied, or the build image. A failed baseline comparison leaves the output directory unpublished.

`--lift` opts into nullable-scalar and explicit unsafe-block rewrites. Oxidise checks and tests the original generated crate first. It repeats the gates after editing, restoring the original source if either gate fails. The rewrites retain the C ABI and its caller obligations.

Use the verifier separately to compare two built probes on one identical input. Both probes must emit a nonempty observation. An execution failure or different observation returns an error.

```sh
oxidise verify --image "$runtime_id" --contract bytes --case example --input input.bin --c-probe ./c-probe --rust-probe ./rust-probe
```

For measured ABI coverage, `oxidise verify-layout --input layouts.json` compares named type sizes, alignments and field offsets. The input identifies the expected target and inventory and supplies observations from both probes.

```json
{
  "target": {"triple": "x86_64-unknown-linux-gnu", "abi_settings": "default"},
  "expected": [{"id": "packet", "fields": ["tag", "value"]}],
  "c": {
    "target": {"triple": "x86_64-unknown-linux-gnu", "abi_settings": "default"},
    "types": [{"id": "packet", "size": 8, "alignment": 4,
      "fields": [{"id": "tag", "offset": 0}, {"id": "value", "offset": 4}]}]
  },
  "rust": {
    "target": {"triple": "x86_64-unknown-linux-gnu", "abi_settings": "default"},
    "types": [{"id": "packet", "size": 8, "alignment": 4,
      "fields": [{"id": "tag", "offset": 0}, {"id": "value", "offset": 4}]}]
  }
}
```

For a paired benchmark, pass `oxidise bench --cases cases.json` with a local image ID and one or more already built probe cases. Each case can name a direct C2Rust executable in `baseline` to measure it on the same input. Paths are relative to the case manifest.

```json
{
  "image": "sha256:YOUR_LOCAL_RUNTIME_IMAGE_ID",
  "cases": [
    {"id": "one", "contract": "bytes", "input": "one.bin",
      "c": "c-probe", "rust": "rust-probe", "baseline": "direct-c2rust-probe"}
  ]
}
```

The scorecard counts agreement, mismatch, and execution failure separately. Running `oxidise bench` without a case manifest previews the licensed corpus inventory and its pending measurements.
