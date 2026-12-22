#!/usr/bin/env bash
set -euo pipefail

repo="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
oxidise="$(realpath -- "${1:-$repo/target/debug/oxidise}")"
shim="$(realpath -- "${2:-$repo/target/shim/oxidise-clang-shim}")"
root="$(mktemp -d)"

python3 - "$repo" "$root" <<'PY'
import json
import pathlib
import sys

repo, root = map(pathlib.Path, sys.argv[1:])
fixture = repo / "benchmarks/sp09/cases.json"
cases = json.loads(fixture.read_text())
entries = []
makefile = (repo / "tests/fixtures/mixed_project/Makefile").read_text()
for name, (body, argument, expected) in cases.items():
    project = root / name
    project.mkdir()
    (project / "packet.h").write_text("#include <stdint.h>\nuint32_t transform(uint32_t);\n")
    (project / "packet.c").write_text(
        '#include "packet.h"\nuint32_t transform(uint32_t x) { ' + body + " }\n"
    )
    (project / "packet_test.c").write_text(
        '#include "packet.h"\nint main(void) { return transform(' + argument
        + ") != " + expected + "; }\n"
    )
    (project / "Makefile").write_text(makefile)
    (project / "compile_commands.json").write_text(json.dumps([
        {"directory": str(project), "file": "packet.c", "arguments": ["clang", "-c", "packet.c"]}
    ]))
    entries.append({
        "id": name, "tier": "A", "path": name, "modules": ["packet.c"],
        "version": "SP-09 pilot", "source": "benchmarks/sp09/cases.json",
        "licence": "MIT OR Apache-2.0", "build_command": "make packet-test",
        "original_test_command": "make check", "use_rust": True
    })
(root / "cases.json").write_text(json.dumps(entries))
PY

"$oxidise" bench --tier A --manifest "$root/cases.json" --trusted --shim "$shim"
