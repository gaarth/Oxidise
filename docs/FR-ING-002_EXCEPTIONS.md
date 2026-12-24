# FR-ING-002 exceptions for v1

Recorded 2026-12-22 against M1.2 and closed 2026-12-24. Each build system
now captures one reference project from `oxidise init` through
`oxidise analyze` with no prepared database.

| Build system | Status | Reference capture |
|---|---|---|
| Meson | PASS | Init runs `meson setup` in `.oxidise/meson-capture` and reads Meson's native compilation database. |
| Autotools | PASS | Init bootstraps with `autoreconf -fi` when `configure` is missing, configures out of tree, and captures the Make build with Bear. |
| Bazel | PASS | Init extracts C compile actions with `bazel aquery` and writes `.oxidise/bazel-compile-commands.json`. |

The reference projects are in `crates/oxidise/tests/build_capture.rs`.
They ran on a hosted Ubuntu runner with the pinned shim.
[CI run](https://github.com/gaarth/Oxidise/actions/runs/51589719383) ·
[Implementation plan](IMPLEMENTATION_PLAN.md)
