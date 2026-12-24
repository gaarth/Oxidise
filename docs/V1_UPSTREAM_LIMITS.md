# Upstream C2Rust limits for v1

Updated 2026-12-24 against the v1 exit. Direct C2Rust at commit
`e9ccd715597f7d63e8635629f4450e040a230118` builds 12/15 Tier B modules.
The Oxidise path builds 14/15.

| Project | Status | Resolution |
|---|---|---|
| sds | REPAIRED | C2Rust takes references to unaligned packed fields, which Rust rejects. The L0 repair turns them into unaligned raw-pointer reads and writes. |
| hashmap.c | REPAIRED | C2Rust casts `size_t` callbacks to `c_ulong` function pointer types. The L0 repair uses `size_t` in those casts where both are 64-bit, so the ABI is unchanged. |
| zlib | CONFIGURED | The recipe defines `Z_NO_ADLER32_SIMD` and `Z_NO_PCLMUL`, zlib's documented switches for its portable code paths. Both the C build and the translation use them. |
| libdeflate | UPSTREAM | C2Rust drops the x86 SIMD functions and emits unaligned vector types it does not define. libdeflate has no switch for a portable build on x86. |

L0 repairs run only when the C2Rust output fails to build, and they are kept
only when the build then passes. Each kept repair is listed under `repairs` in
`translation.json`. C2Rust itself stays pinned and runs only as a subprocess.

libdeflate belongs to the own L0 backend in M3.0. Parity with the C2Rust
baseline is that backend's entry gate, and libdeflate is its first target beyond
parity. v1 exits with this gap under [ADR 025](adr/0025-v1-libdeflate-exception.md).
[Implementation plan](IMPLEMENTATION_PLAN.md) ·
[Corpus manifest](../benchmarks/corpus/manifest.toml)
