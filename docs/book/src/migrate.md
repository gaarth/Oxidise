# Migrate and compare

```sh
oxidise init ./c-library
oxidise migrate packet.c --level 1
oxidise verify packet.c
oxidise report --format md
```

Use a fresh output directory. The default is `oxidise-migration`. Use `--out` to
choose a different directory and pass it to verify or report with `--project`.
Omit the module to migrate all captured C sources. Repeat `--module` to select
several. Migration returns an error if selected gates fail and records those
results when the translated crate is available. Verify rechecks the published
Rust crate and reports the original migration's recorded checks.

Level 0 retains the generated Rust. Level 1 is the default. It verifies each
mapped source rewrite independently and restores rejected edits.

These commands run local build tools. Supply an immutable local Linux toolchain
image with `--image` to sandbox analysis or migration. The image needs the pinned
shim, C2Rust, and Rust toolchain. The sandbox mounts the project read-only and
runs without network access.

## Original and mixed tests

With `--use-rust`, Oxidise builds and tests the original implementation in a fresh build directory. It repeats the C tests with the generated static Rust library and reruns the original build with ASan and UBSan.

CMake projects link the Rust archive when `OXIDISE_USE_RUST` is enabled and use the file named by `OXIDISE_RUST_LIBRARY`. CTest must have at least one test. Make projects expose `check` and `check-rust` and build out of tree using `OXIDISE_SOURCE`. See the mixed project fixture for both integrations.

## ABI layout

Pass a project-relative JSON inventory to `--layout`. The inventory names headers, optional include directories, and C and Rust type paths with a field list for each type. Use `rust_fields` to map a listed C field to a renamed Rust field. The probes compile and run in the selected environment.

```json
{
  "headers": ["packet.h"],
  "types": [
    {
      "id": "packet",
      "c_type": "struct packet",
      "rust_type": "rust::src::packet::packet",
      "fields": ["tag", "value"]
    }
  ]
}
```

For separately acquired observations, `oxidise verify-layout --input layouts.json` compares the expected inventory and C and Rust measurements. See ADR 020 for the comparison contract.

## Differential cases

Use `--binary main` for a translated executable from `main.c`. Supply `--probe-c` and `--probe-input` to compare it with the original executable inside an immutable runtime image. For already built binaries, run the comparator directly.

```sh
oxidise verify-differential --image "$runtime_id" --contract bytes --case example \
  --input input.bin --c-probe ./c-probe --rust-probe ./rust-probe
```

`--require-verification` requires the selected migration to produce original and mixed test results, sanitizer results, a layout measurement, and a paired differential result. The selected checks are repeated after each level 1 candidate.

## Evaluation

From the Oxidise checkout, run `python3 benchmarks/corpus/prepare.py` once, then `oxidise bench --tier A,B`. To evaluate prepared cases, add `--manifest cases.json` and either `--image` or `--trusted`. Each entry supplies an ID, tier, path, version, source, licence, build command, and original test command. Prepare each project's compilation database first. The commands in the manifest record the preparation provenance. The verification runner uses the CMake or Make integration above when `use_rust` is true.

The evaluator runs the wrapped and direct pinned translator against the same filtered compilation database. Its tier totals give counts for build and test outcomes, mapping, layouts, unsafe lines, L1 outcomes, and the subset with resolved raw dereference counts. Unavailable results are counted explicitly. `cargo xtask sp09` accepts the same evaluation arguments.

Run the repository's CMake and Make smoke cases with `bash benchmarks/run-smoke.sh` after building the CLI and shim. These cases share the same library and test. Keep their results separate from release corpus and SP-09 acceptance.

The repository also provides a ten-case offline pilot, `bash benchmarks/run-sp09-pilot.sh`. Its inputs cover simple C constructs and portable C ABIs. The pilot has no external release corpus, manually reviewed mapping sample, or runtime ratio.
