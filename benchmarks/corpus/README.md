# Tier A and B corpus

```sh
python3 benchmarks/corpus/prepare.py
oxidise bench --tier A,B
```

Preparation fetches the exact commits in the manifest using Git and Python
3.12 or later. It also caches the runtime crates emitted by C2Rust using
its pinned Rust nightly. The project entries give the SPDX licence, selected C
translation units, and build and test commands. The recipes declare which
licence and source files to extract and which tests to run. Preparation
keeps the extracted files under `prepared/`; jsmn and inih already ship with
the checkout. The benchmark can run with the network disconnected.

The same C test program links against the original C implementation, the
Oxidise output, and the direct C2Rust output. The corpus includes upstream
tests and local assertions against documented public APIs. For projects
with several translation units, the scope is the manifest's module list.
For example, zlib and libdeflate exercise their checksums, LZ4 covers raw
block compression, and uriparser covers ANSI escaping. C support files
listed in a recipe are linked in both arms.
Each prepared project's test executable has a 30-second deadline in both arms,
except http-parser, which has a 180-second deadline in both arms.

Reported rates count projects. Missing builds or tests remain in the
denominator. Layout totals count measured types, with uncovered records
reported separately. Mapping evidence includes the two declaration lines
when available. Dereference reduction uses only pairs whose raw dereference
counts were resolved on both sides.
