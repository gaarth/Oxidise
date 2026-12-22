# Capture a C project

From the working directory you want to use for migration, capture a trusted C
project or one C source file.

```sh
oxidise init ./c-project
oxidise analyze
oxidise plan
```

Use `oxidise init hello.c` to capture only that file. Oxidise stores the
one-entry compilation database under `.oxidise/` in the file's directory.
It leaves any existing `compile_commands.json` intact.

For a project directory, an existing root compilation database takes priority.
Otherwise Oxidise configures CMake with Ninja or runs the default Make target
under Bear. The manifest records the resulting compilation database. Run a
custom build with Bear yourself if the default Make target does not capture
the configuration you want. Keep one configuration per translation unit.

`oxidise init --dry-run` writes nothing. Without an existing project database,
a CMake or Make dry run cannot preview the generated capture hash. Analyze
with `--dry-run` to view evidence without writing to the project store.

## Analyze an existing IR bundle

If you already have a JSON IR bundle emitted by the frontend, set `ir` to its path. Run the preview from the Oxidise checkout to inspect the analysis evidence without creating or modifying the store.

```sh
ir=/workspaces/example-c-library/project-ir.json
store=/workspaces/example-c-library/.oxidise
--json analyze --ir "$ir" --store "$store" --dry-run
```

The JSON contains the evidence and the IDs of any failed translation units skipped by the analysis. The `stored_bundle` field is null for the dry run. Omit `--dry-run` to store the translation units in `oxidise.sqlite` and retain the original IR bundle in `blobs/` under the store directory. The command returns the stored bundle hash with the evidence.

```sh
--json analyze --ir "$ir" --store "$store"
```

## Render a saved Decision Record

If your store already contains Decision Records, pass its directory and the record ID to render the latest saved row. This reads an existing store. It does not run the migration or verification stages.

```sh
store=/workspaces/example-c-library/.oxidise
report --store "$store" --record YOUR_RECORD_ID --format md --dry-run
```

The Markdown is printed to stdout. Choose `--format json` or `--format html` for the same record in another format. The report reads the store without writing whether or not `--dry-run` is set. A missing store or record returns an error.
