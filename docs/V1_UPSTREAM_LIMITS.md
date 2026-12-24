# Upstream C2Rust limits for v1

Recorded 2026-12-24 against the v1 exit. Tier B compiled 11/15 on both
the Oxidise path and direct C2Rust at commit
`e9ccd715597f7d63e8635629f4450e040a230118`. The four failures below are in
C2Rust's emitted Rust. Direct translation of the same modules fails with
the same errors, so the gap belongs to the baseline, not to the adapter,
the mapping, or the L1 lifts.

| Project | Status | Failure in C2Rust output |
|---|---|---|
| libdeflate | UPSTREAM | x86 intrinsic types in the emitted Rust do not build. |
| zlib | UPSTREAM | x86 intrinsic types in the emitted Rust do not build. |
| sds | UPSTREAM | The emitted Rust takes references to unaligned packed fields, which Rust rejects. |
| hashmap.c | UPSTREAM | The emitted Rust passes callbacks with incompatible function pointer types. |

The hard rules keep C2Rust pinned and invoked only as a subprocess, so
v1 does not fork, patch, or post-edit its output to close these. The
own L0 backend in M3.0 owns them: parity with the C2Rust baseline is its
entry gate, and these four modules are its first targets beyond parity.
The Tier B compile gate is reported as 11/15 with this record, not
reclassified. [Implementation plan](IMPLEMENTATION_PLAN.md) ·
[Corpus manifest](../benchmarks/corpus/manifest.toml)
