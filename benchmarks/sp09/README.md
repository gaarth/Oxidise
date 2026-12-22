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
