# SP-09 local pilot

On 2026-12-22 the ten repository-owned C cases ran in Linux under WSL with the network namespace disabled. The frontend used Clang 23.1.7 and the translator used C2Rust `e9ccd715597f7d63e8635629f4450e040a230118`. Run `bash benchmarks/run-sp09-pilot.sh /path/to/oxidise /path/to/oxidise-clang-shim` to repeat the local pilot.

| Measure | Wrapped C2Rust | Direct C2Rust |
|---|---:|---:|
| Crates passing Cargo gates | 10/10 | 10/10 |
| Original C tests linked against emitted Rust | 10/10 | 10/10 |
| Automatically mapped functions | 10/10 | Unmeasured |
| Nonblank lines in unsafe functions or blocks | 120/146 (82.2%) | Unmeasured in the tier summary |
| Explicit, resolved raw dereferences | 1 | 1 |

The same C tests passed in the original C builds. The pilot had no paired differential, layout measurements, manually reviewed mapping sample, or runtime measurement. Separately, the CMake and Make smoke cases both passed their mixed tests and matched the declared packet layout. The pilot misses the v1 unsafe density and pointer reduction targets. It leaves the SP-09 decision open pending a reference-image run on representative projects and mapping review.

## Verified source lifts

The rerun used the same ten C fixtures and pinned toolchains. The old pipeline
mapped all ten functions, but applied ten whole-body unsafe wrappers. It never
removed C2Rust's unsafe function annotations. The nullable rule expected a
pointer parameter and early return. The guard fixture used a local pointer,
initialized from the address of a scalar or null, and a tail conditional.
Clang recorded the local null predicate, but analysis emitted nullability
evidence only for parameters. The table fixture also had a read-only lookup
table emitted as mutable static storage.

| Measure | Previous | Revised |
|---|---:|---:|
| Passing Cargo gates | 10/10 | 10/10 |
| Passing original C tests | 10/10 | 10/10 |
| Passing C tests linked against Rust | 10/10 | 10/10 |
| Automatically mapped functions | 10/10 | 10/10 |
| Unsafe lines | 120/146 (82.2%) | 0/115 (0%) |
| Resolved raw dereferences vs direct L0 | 1 vs 1 (0% reduction) | 0 vs 1 (100% reduction) |
| L1 attempts / applied / rolled back | 10 / 10 / 0 | 12 / 12 / 0 |

The revised run kept one local Option rewrite, one immutable-table rewrite,
and ten compiler-checked removals of redundant unsafe annotations. Neither
run had allocation/free or pointer/length slice candidates. The existing
Box/Vec and slice rules annotate IR and still need Rust source emission with
validated ownership and bounds.

Both smoke variants accepted a narrow FFI read block with a documented
invariant. Rust rejected the attempted removal of each smoke function's
unsafe annotation with E0133, so Oxidise restored it. Each report records
one of one explicit unsafe blocks justified. The original tests, mixed
tests, sanitizer run, and packet layout comparison still passed.

The release corpus is measured separately by `oxidise bench`. Its initial
entries are jsmn (MIT, Tier A) and inih (BSD-3-Clause, Tier B), using the
upstream default tests for the selected configurations. Both compiled and
passed original and mixed tests. The corpus has no layout inventories.
C2Rust emits an empty declaration sidecar for the header-only jsmn
implementation, so its six functions remain unmapped. None of inih's
unsafe signature candidates compiled as safe. The release corpus remains
below the target size by nine Tier A and fourteen Tier B entries.
