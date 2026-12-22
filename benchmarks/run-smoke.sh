#!/usr/bin/env bash
set -euo pipefail

repo="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
oxidise="$(realpath -- "${1:-$repo/target/debug/oxidise}")"
shim="$(realpath -- "${2:-$repo/target/shim/oxidise-clang-shim}")"
root="$(mktemp -d)"
cp -R "$repo/tests/fixtures/mixed_project" "$root/cmake-project"
cp -R "$repo/tests/fixtures/mixed_project" "$root/make-project"
rm -- "$root/make-project/CMakeLists.txt"

python3 - "$root" <<'PY'
import json
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
make = root / "make-project"
(make / "compile_commands.json").write_text(json.dumps([
    {"directory": str(make), "file": "packet.c", "arguments": ["clang", "-c", "packet.c"]}
]))
entries = []
for build in ("cmake", "make"):
    entries.append({
        "id": f"{build}-smoke",
        "tier": "A",
        "path": f"{build}-project",
        "modules": ["packet.c"],
        "version": "mixed project fixture",
        "source": "tests/fixtures/mixed_project",
        "licence": "MIT OR Apache-2.0",
        "build_command": "cmake --build build" if build == "cmake" else "make packet-test",
        "original_test_command": "ctest --test-dir build" if build == "cmake" else "make check",
        "layout": "layout.json",
        "use_rust": True,
    })
(root / "cases.json").write_text(json.dumps(entries))
PY

"$oxidise" init "$root/cmake-project" --quiet
"$oxidise" init "$root/make-project" --quiet
"$oxidise" bench --tier A --manifest "$root/cases.json" --trusted --shim "$shim"
