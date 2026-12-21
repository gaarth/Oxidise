# Verify a crate

`oxidise verify --crate` runs the cargo build gates on one crate directory and prints the layer results. A failing required layer exits non-zero. A missing cargo tool is an error, not a pass.

```sh
crate=/workspaces/example-rust-crate
cargo run -p oxidise -- verify --crate "$crate"
```

`--json` prints `accepted` and the layers that ran. Clippy is recorded and does not decide acceptance. This command checks the build gates only. It does not run the original C tests, differential probes, sanitizers, or layout checks.
