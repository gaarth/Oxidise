#!/usr/bin/env python3
"""Fetch the pinned benchmark inputs and assemble their local test projects."""

import argparse
import json
import re
from pathlib import Path
import shlex
import shutil
import subprocess
import tarfile
import tempfile
import tomllib


def prepare(root, entry, recipe, upstreams):
    url, _, commit = entry["source"].partition("/tree/")
    if not url.startswith("https://github.com/") or not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise ValueError(f"expected a pinned GitHub tree for {entry['id']}")
    destination = root / entry["path"]
    prepared = root / "prepared"
    if (
        destination.parent != prepared
        or prepared.resolve() != prepared
        or destination.name != entry["id"]
    ):
        raise ValueError(f"unexpected prepared path {destination}")
    destination.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as scratch_dir:
        scratch = Path(scratch_dir)
        if upstreams:
            checkout = upstreams / url.rsplit("/", 1)[1]
        else:
            checkout = scratch / "upstream"
            subprocess.run(["git", "init", "-q", "--bare", checkout], check=True)
            subprocess.run(
                ["git", "-C", checkout, "fetch", "-q", "--depth=1", url + ".git", commit],
                check=True,
            )
        archive = scratch / "source.tar"
        with archive.open("wb") as stream:
            subprocess.run(
                ["git", "-C", checkout, "archive", commit, *recipe["files"]],
                stdout=stream,
                check=True,
            )
        project = scratch / "project"
        project.mkdir()
        with tarfile.open(archive) as stream:
            stream.extractall(project, filter="data")
        overlay = root / "adapters" / entry["id"]
        if overlay.is_dir():
            shutil.copytree(overlay, project, dirs_exist_ok=True)
        flags = recipe.get("flags", [])
        # Capture paths relative to the project so it can be moved after preparation.
        commands = [
            {"directory": ".", "file": name, "arguments": ["clang", *flags, "-c", name]}
            for name in entry["modules"]
        ]
        (project / "compile_commands.json").write_text(json.dumps(commands, indent=2) + "\n")
        # Quoting is shared with Make so that both arms use the same configuration.
        make_flags = " ".join(
            shlex.quote("-I$(OXIDISE_SOURCE)/" + flag[2:] if flag.startswith("-I") else flag)
            for flag in flags
        )
        make_vars = {
            "library_sources": " ".join(entry["modules"]),
            "c_support": " ".join(recipe.get("support", [])),
            "test_sources": " ".join(recipe["tests"]),
            "project_flags": make_flags,
            "test_command": recipe.get("run", "$(test_runner) ./corpus-test"),
        }
        prefix = "".join(f"{key} = {value}\n" for key, value in make_vars.items())
        (project / "Makefile").write_text(prefix + (root / "project.mk").read_text())
        if destination.exists():
            if destination.is_symlink() or not (destination / ".oxidise-corpus").is_file():
                raise ValueError(f"refusing to replace {destination}")
            shutil.rmtree(destination)
        (project / ".oxidise-corpus").write_text(commit + "\n")
        project.rename(destination)
    print(entry["id"], commit, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("projects", nargs="*", help="prepare only these corpus IDs")
    parser.add_argument("--upstreams", type=Path, help="reuse local Git clones of the pinned projects")
    args = parser.parse_args()
    root = Path(__file__).resolve().parent
    manifest = tomllib.loads((root / "manifest.toml").read_text())
    entries = {entry["id"]: entry for entry in manifest["project"]}
    recipes = manifest["recipe"]
    selected = args.projects or recipes
    for name in selected:
        if name not in recipes:
            parser.error(f"no preparation recipe for {name}")
        prepare(root, entries[name], recipes[name], args.upstreams)
    if {"http-parser", "json.h", "lz4", "zlib"}.intersection(selected):
        # C2Rust puts these dependencies in its generated Cargo manifests.
        with tempfile.TemporaryDirectory() as scratch_dir:
            project = Path(scratch_dir)
            (project / "lib.rs").touch()
            (project / "Cargo.toml").write_text(
                '[package]\nname = "corpus-runtime-cache"\nversion = "0.0.0"\n'
                '[lib]\npath = "lib.rs"\n[dependencies]\n'
                'c2rust-bitfields = "=0.22.1"\nc2rust-asm-casts = "=0.22.1"\nlibc = "0.2"\n'
            )
            subprocess.run(["cargo", "+nightly-2023-04-15", "fetch"], cwd=project, check=True)


if __name__ == "__main__":
    main()
