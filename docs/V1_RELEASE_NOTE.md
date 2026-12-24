# Oxidise v1 release note draft

Unsafe line density missed the v1 target of under 15% on both tiers.
Oxidise measured **14,107/15,649 (90.1%)** on Tier A and **37,838/49,368 (76.6%)**
on Tier B. Tier A raw pointer dereferences showed **60 → 60 on 2/10 pairs (0.0% reduction)**.
Tier B had **0/15 pairs with resolved counts on both sides**, so its
reduction is unavailable. The raw pointer target is at least 60% reduction.

Tier B compile and the Tier A and B test rate also missed their targets, by one
project. libdeflate fails in both the Oxidise and the direct C2Rust paths
because C2Rust drops its x86 SIMD functions. v1 exits with a dated exception for
it. [ADR 025](adr/0025-v1-libdeflate-exception.md)

### Release corpus results

Runs used the pinned tools on x86-64 Linux with networking disabled. The
paired scorecard counts each project's selected modules and suite as one
result. [Run 51614235646](https://github.com/gaarth/Oxidise/actions/runs/51614235646)
covers the full corpus. [Run 51638151431](https://github.com/gaarth/Oxidise/actions/runs/51638151431)
reran sds, hashmap.c, zlib, and libdeflate after the L0 repairs.

| Gate | Oxidise | Direct C2Rust |
|---|---:|---:|
| Tier A compile | 10/10 (100.0%) | 10/10 (100.0%) |
| Tier B compile | 14/15 (93.3%) | 12/15 (80.0%) |
| Tier A mixed tests | 10/10 (100.0%) | 10/10 (100.0%) |
| Tier B mixed tests | 14/15 (93.3%) | 12/15 (80.0%) |
| Tier A unsafe lines | 14,107/15,649 (90.1%) | 13,738/14,492 (94.8%) |
| Tier B unsafe lines | 37,838/49,368 (76.6%) | 33,440/44,042 (75.9%) |
| FFI layout | 16/16 inventories agree, 78 types, 0 mismatches | — |

Nine projects expose no project-defined record layout, and their manifests say why.
Inventories cover named fields, anonymous members, and bitfield positions
and widths.

The source mapping audit matched **50/50 (100.0%)** functions. It walked
projects round-robin, with functions ranked by the SHA-256 of project,
function, and C location. Functions C2Rust never emitted were excluded,
and the script reports how many. Each match required the C and Rust
declaration lines to identify the same function.
[Mapping sample](../benchmarks/corpus/mapping_sample.py)

L1 kept 297/582 candidates on Tier A and 555/1,065 on Tier B.

Two L0 repairs run only when the C2Rust output fails to build, and are kept
only when the build then passes. sds builds after packed-field references
become unaligned reads and writes. hashmap.c builds after `size_t` callback
casts stop using `c_ulong`. zlib builds with its documented
`Z_NO_ADLER32_SIMD` and `Z_NO_PCLMUL` switches, applied to the C build and
both translations. [Upstream limits](V1_UPSTREAM_LIMITS.md)

The CLI has zero model calls. The isolated standalone trace recorded
zero IPv4 or IPv6 socket calls. The hosted CI run passed all twelve jobs,
including egress. [CI run](https://github.com/gaarth/Oxidise/actions/runs/51034220621)
Both README demos ran on a GitHub-hosted runner, not the author's machine.
The project demo justified all three of its explicit unsafe blocks.

Oxidise captures C builds, translates selected modules to Rust, and checks
candidate source changes against available tests. CMake, Make, Meson,
Autotools, and Bazel capture each pass a reference project.
[Capture exceptions, closed](FR-ING-002_EXCEPTIONS.md)

Box and Vec lifts are deferred. The allocation rules record IR evidence, but the
release lacks Rust rewrites that preserve allocator choice, allocation-failure
behavior, and ownership across calls. Slice lifts are also deferred. An indexed
loop and its bound provide candidate evidence, while constructing a Rust slice
requires a valid initialized range and the applicable aliasing guarantees.

The L0 engine is upstream C2Rust v0.22.1 at commit `e9ccd715597f7d63e8635629f4450e040a230118`,
invoked as a subprocess. C2Rust is copyright Galois, Inc. and Immunant, Inc.
[Upstream source](https://github.com/immunant/c2rust/tree/e9ccd715597f7d63e8635629f4450e040a230118)
· [BSD-3-Clause licence](../third_party/licenses/c2rust-e9ccd715-LICENSE)
