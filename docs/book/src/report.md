# Report a stored Decision Record

`oxidise report --record` prints the latest stored row for one Decision Record id. It reads `oxidise.sqlite` in the store directory and does not write files.

Set `store` to the directory that already holds the database. The default is the current directory.

```sh
store=/workspaces/example-c-library/.oxidise
cargo run -p oxidise -- report --record dr-alloc-1 --store "$store"
```

The default output is Markdown. Use `--format json`, `--format md`, or `--format html`. `--json` selects JSON. `--dry-run` prints the same report and still writes nothing.

A missing id, a missing database, or a confidence above the tier cap exits non-zero. Schema 1.0.0 records only the build gate, so the report says that original tests, differential, sanitizer, and layout results are not included.
