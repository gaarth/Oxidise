# Contributing

Open the devcontainer in `.devcontainer` and run the tests there. Linux is the reference host. Windows uses that container.

```text
cargo xtask build-shim
cargo test
```

`cargo xtask build-shim` links `cpp/oxidise-clang-shim` against the LLVM 23.1.7 tree at `LLVM_PREFIX`. `cargo build` does not download LLVM.

Pull requests stay under 400 production lines and cover one concern. The other developer reviews. Do not self-merge. Squash titles use `feat`, `fix`, `docs`, `test`, `chore`, or `refactor`.

C2Rust is a pinned subprocess at commit `e9ccd715597f7d63e8635629f4450e040a230118`. Do not edit, vendor, or fork that checkout.

The person who opens the PR can explain every line. Write issues, pull requests, and comments in the first person. Do not name a model or a tool. A model does not weaken a test. Do not paste secrets or unpublished corpus into a hosted prompt.

See `docs/RULES.md` for the rest of the working agreement.
