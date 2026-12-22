# Oxidise v1 release note draft

Unsafe line density missed the v1 target of under 15% on both tiers.
Oxidise measured **13,709/14,490 (94.6%)** on Tier A and **32,240/38,415 (83.9%)**
on Tier B. Tier A raw pointer dereferences showed **60 → 60 on 2/10 pairs (0.0% reduction)**.
Tier B had **0/15 pairs with resolved counts on both sides**, so its
reduction is unavailable. The raw pointer target is at least 60% reduction.

### Release corpus results

Runs used the pinned tools on x86-64 Linux with networking disabled.
The 25 original C suites passed in a separate C-only run. The paired
scorecard counts each project's selected modules and suite as one result.

| Gate | Oxidise | Direct C2Rust |
|---|---:|---:|
| Tier A compile | 10/10 (100.0%) | 10/10 (100.0%) |
| Tier B compile | 11/15 (73.3%) | 11/15 (73.3%) |
| Tier A mixed tests | 10/10 (100.0%) | 10/10 (100.0%) |
| Tier B mixed tests | 10/15 (66.7%) | 10/15 (66.7%) |
| Tier A unsafe lines | 13,709/14,490 (94.6%) | 13,738/14,492 (94.8%) |
| Tier B unsafe lines | 32,240/38,415 (83.9%) | 32,531/38,420 (84.7%) |
| Measured FFI layout mismatches | 0/8 types | 0/8 types |

One of 25 projects had a complete layout inventory and passed. Four
additional inventories yielded partial measurements. The corpus-wide
layout gate remains open.

The source mapping audit matched **40/50 (80.0%)** functions.
It walked projects in name order within each tier, taking one function
per project per round, with functions ranked by the SHA-256 of project,
function, and C location. The sample kept unmapped entries. Each match
required the C and Rust declaration lines to identify the same function,
including a checked ANSI macro expansion in uriparser. Tier A scored
17/25 and Tier B scored 23/25.
[Mapping sample](../benchmarks/corpus/mapping-sample.tsv)

L1 kept 5/191 candidates on Tier A and
24/425 on Tier B. The scorecard was updated with
three focused reruns after caching C2Rust's emitted runtime dependencies.

Both Rust paths missed builds for libdeflate and zlib on x86 intrinsic
types, for sds on unaligned packed-field references, and for hashmap.c
on incompatible callback types. The HTTP parser's mixed suite exceeded
the 30-second deadline in both debug builds. Its upstream suite passed
in a separate optimized Oxidise build. [Corpus manifest](../benchmarks/corpus/manifest.toml)

The CLI has zero model calls. The isolated standalone trace recorded
zero IPv4 or IPv6 socket calls. The hosted CI run passed all twelve jobs,
including egress. The demo ran on the local Linux host. The independent
hardware gate remains open. [CI run](https://github.com/gaarth/Oxidise/actions/runs/51034220621)

Oxidise captures C builds, translates selected modules to Rust, and checks
candidate source changes against available tests. CMake and Make automatic
capture ran on the packet demo. Each run justified its only explicit unsafe
block. Meson, Autotools, and Bazel have dated exceptions for the first v1
buffer week. [Capture exceptions](FR-ING-002_EXCEPTIONS.md)

Box and Vec lifts are deferred. The allocation rules record IR evidence, but the
release lacks Rust rewrites that preserve allocator choice, allocation-failure
behavior, and ownership across calls. Slice lifts are also deferred. An indexed
loop and its bound provide candidate evidence, while constructing a Rust slice
requires a valid initialized range and the applicable aliasing guarantees.

The L0 engine is upstream C2Rust v0.22.1 at commit `e9ccd715597f7d63e8635629f4450e040a230118`,
invoked as a subprocess. C2Rust is copyright Galois, Inc. and Immunant, Inc.
[Upstream source](https://github.com/immunant/c2rust/tree/e9ccd715597f7d63e8635629f4450e040a230118)
· [BSD-3-Clause licence](../third_party/licenses/c2rust-e9ccd715-LICENSE)
