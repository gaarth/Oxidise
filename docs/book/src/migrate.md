# Migrate and compare

Capture the project with `oxidise init PROJECT` and run `oxidise plan PROJECT` for the source order. `oxidise analyze --project PROJECT` captures IR and writes it to the project store. Use `--dry-run` on analysis to read without changing the store, or on migration to print the plan without creating artifacts.

Build and analyze trusted local input with `--trusted`. For sandboxed analysis and migration, specify the immutable local Linux toolchain image ID with `--image`. The image needs the pinned shim, C2Rust, and the Rust toolchain used by the emitted crate. The build sandbox runs without network access and mounts the captured project read-only.

```sh
oxidise migrate ./c-library --image "$image_id" --shim /usr/local/bin/oxidise-clang-shim \
  --module packet.c --use-rust --layout layout.json --out ./migration
oxidise verify --project ./migration
oxidise report --project ./migration --format md
```

Use a fresh output directory. Leave `--module` off to migrate all captured C inputs, or repeat it to select several translation units. A migration with failed selected gates returns a nonzero status and keeps the gate results in `result.json`, the Decision Record store, and the rendered reports.

## Original and mixed tests

With `--use-rust`, Oxidise builds and tests the original implementation in a fresh build directory. It repeats the C tests with the generated static Rust library and reruns the original build with ASan and UBSan.

CMake projects link the Rust archive when `OXIDISE_USE_RUST` is enabled and use the file named by `OXIDISE_RUST_LIBRARY`. CTest must have at least one test. Make projects expose `check` and `check-rust` and build out of tree using `OXIDISE_SOURCE`. See the mixed project fixture for both integrations.

## ABI layout

Pass a project-relative JSON inventory to `--layout`. The inventory names headers, optional include directories, and C and Rust type paths with a field list for each type. The probes compile and run in the selected environment.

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

`--require-verification` requires the selected migration to produce original and mixed test results, sanitizer results, a layout measurement, and a paired differential result. `--lift` enables bounded L1 rewrites, with the selected checks repeated after each candidate and failed rewrites restored.

## Evaluation

`oxidise bench --tier A,B` reports the checked-in release corpus inventory and gaps. To evaluate prepared cases, add `--manifest cases.json` and either `--image` or `--trusted`. Each entry supplies an ID, tier, path, version, source, licence, build command, and original test command. Prepare each project's compilation database first. The commands in the manifest record the preparation provenance. The verification runner uses the CMake or Make integration above when `use_rust` is true.

The evaluator runs the wrapped and direct pinned translator against the same filtered compilation database. Its tier totals give counts for build and test outcomes, mapping, layouts, unsafe lines, and the subset with resolved raw dereference counts. Unavailable results are counted explicitly. `cargo xtask sp09` accepts the same evaluation arguments.

Run the repository's CMake and Make smoke cases with `bash benchmarks/run-smoke.sh` after building the CLI and shim. These cases share the same library and test. Keep their results separate from release corpus and SP-09 acceptance.

The repository also provides a ten-case offline pilot, `bash benchmarks/run-sp09-pilot.sh`. Its inputs cover simple C constructs and portable C ABIs. The pilot has no external release corpus, manually reviewed mapping sample, or runtime ratio.
