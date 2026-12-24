"""Dump each corpus project's IR records and C2Rust struct definitions for ABI inventories.

Usage: python3 benchmarks/corpus/layout_survey.py OUT_DIR

For every project, runs a level 0 migration of its selected modules, then writes
OUT_DIR/<id>/records.json (IR records with locations and fields) and
OUT_DIR/<id>/types.rs (every Rust struct and union C2Rust emitted, with attributes).
"""

import json
import pathlib
import re
import subprocess
import sys
import tomllib

CORPUS = pathlib.Path(__file__).resolve().parent
ITEM = re.compile(r"((?:#\[[^\n]*\]\n)*pub (?:struct|union) \w+(?:<[^>]*>)? \{.*?\n\})", re.S)


def survey(project, out):
    target = out / project["id"]
    migration = target / "migration"
    target.mkdir(parents=True, exist_ok=True)
    command = ["oxidise", "migrate", "--project", str(CORPUS / project["path"]), "--level", "0",
               "--trusted", "--out", str(migration)]
    for module in project["modules"]:
        command += ["--module", module]
    result = subprocess.run(command, capture_output=True, text=True)
    (target / "migrate.log").write_text(result.stdout + result.stderr)
    ir = migration / "ir.json"
    if ir.is_file():
        bundle = json.loads(ir.read_text())
        records = [record for unit in bundle["units"] for record in unit.get("structs", [])]
        (target / "records.json").write_text(json.dumps(records, indent=1))
    types = []
    for module in sorted((migration / "rust" / "src").rglob("*.rs")):
        found = ITEM.findall(module.read_text())
        if found:
            relative = module.relative_to(migration / "rust").with_suffix("")
            types.append(f"// rust::{'::'.join(relative.parts)}\n" + "\n".join(found))
    (target / "types.rs").write_text("\n\n".join(types))


def main(out):
    out = pathlib.Path(out)
    manifest = tomllib.loads((CORPUS / "manifest.toml").read_text())
    for project in manifest["project"]:
        survey(project, out)


if __name__ == "__main__":
    main(sys.argv[1])
