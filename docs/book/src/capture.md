# Capture a C project

Start with a C project whose original tests run successfully. This chapter uses a CMake project with CTest and exports its compilation database for Oxidise.

Open the Oxidise repository in its devcontainer. Run the commands below from the Oxidise checkout, with the C project available to the container. Set `project` to its absolute path.

```sh
project=/workspaces/example-c-library
cmake -S "$project" -B "$project/build" -G Ninja -DCMAKE_EXPORT_COMPILE_COMMANDS=ON
cmake --build "$project/build"
ctest --test-dir "$project/build" --output-on-failure
```

Resolve any original test failures before using the results as a migration baseline. CMake writes the database in the build directory. Oxidise reads the copy at the project root.

```sh
test -f "$project/compile_commands.json" ||
  cp "$project/build/compile_commands.json" "$project/compile_commands.json"
```

If a root database already exists, check that it represents the build configuration you just tested. You can also omit the copy and let init generate a separate database. That path requires CMake, Ninja, and a C compiler on PATH. Init configures .oxidise/cmake-capture and records the generated database in the manifest. Dry-run leaves that directory untouched and cannot preview the generated capture hash before the database exists.

Preview the manifest hash with a dry run, then capture the same project. The `--container` flag records that you ran the capture in a container.

```sh
cargo run -p oxidise -- --json init "$project" --container --dry-run
cargo run -p oxidise -- --json init "$project" --container
```

The first command prints the hash with `"dry_run":true` and leaves `oxidise.toml` alone. The second prints the hash with `"dry_run":false` and writes `oxidise.toml` in the C project. The hashes should match if the capture inputs stayed the same.

Open `oxidise.toml` and check the build system, compilation database path, test command, and toolchain facts. Review any recorded capture problems, including missing toolchain facts or malformed compile commands. By default, `third_party/` and `vendor/` are excluded. Keep the manifest with the compilation database and the original test results so you can reproduce the capture.

## Analyze an existing IR bundle

If you already have a JSON IR bundle emitted by the frontend, set `ir` to its path. Run the preview from the Oxidise checkout to inspect the analysis evidence without creating or modifying the store.

```sh
ir=/workspaces/example-c-library/project-ir.json
store=/workspaces/example-c-library/.oxidise
cargo run -p oxidise -- --json analyze --ir "$ir" --store "$store" --dry-run
```

The JSON contains the evidence and the IDs of any failed translation units skipped by the analysis. The `stored_bundle` field is null for the dry run. Omit `--dry-run` to store the translation units in `oxidise.sqlite` and retain the original IR bundle in `blobs/` under the store directory. The command returns the stored bundle hash with the evidence.

```sh
cargo run -p oxidise -- --json analyze --ir "$ir" --store "$store"
```

## Render a saved Decision Record

If your store already contains Decision Records, pass its directory and the record ID to render the latest saved row. This reads an existing store. It does not run the migration or verification stages.

```sh
store=/workspaces/example-c-library/.oxidise
cargo run -p oxidise -- report --store "$store" --record YOUR_RECORD_ID --format md --dry-run
```

The Markdown is printed to stdout. Choose `--format json` or `--format html` for the same record in another format. The report reads the store without writing whether or not `--dry-run` is set. A missing store or record returns an error.
