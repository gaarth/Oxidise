"""Draw the 50-function source mapping sample from an `oxidise bench` scorecard.

Usage: python3 benchmarks/corpus/mapping_sample.py scorecard.json > mapping-sample.tsv

Projects are walked in name order within each tier, one function per project per
round, with functions ranked by the SHA-256 of project, function, and C location.
A match needs both declaration lines to name the sampled function. Functions that
C2Rust did not emit (unused static helpers it drops) have no Rust declaration to
map, so the sample draws only emitted functions and reports the excluded count.
"""

import hashlib
import json
import re
import sys

PER_TIER = 25


def names(line, function):
    return re.search(rf"(?<![A-Za-z0-9_]){re.escape(function)}(?![A-Za-z0-9_])", line or "")


def c_names(line, function):
    if names(line, function):
        return True
    macro = re.search(r"URI_FUNC\((\w+)\)", line or "")
    return bool(macro) and function in (f"uri{macro[1]}A", f"uri{macro[1]}W")


def rust_names(line, function):
    return bool(re.search(rf"\bfn {re.escape(function)}(_\d+)?\s*[(<]", line or ""))


def judge(item):
    if item["rust"] == "unmapped" or not item.get("rust_declaration"):
        return "Miss", "No mapped Rust declaration"
    if not c_names(item.get("c_declaration"), item["function"]):
        return "Miss", "C line does not declare the function"
    if not rust_names(item["rust_declaration"], item["function"]):
        return "Miss", "Rust line declares a different item"
    return "Match", "Both declarations name the sampled function"


def ranked(project, mapping):
    def key(item):
        text = f"{project}\0{item['function']}\0{item['c']}"
        return hashlib.sha256(text.encode()).hexdigest()

    return sorted(mapping, key=key)


def main(path):
    with open(path, encoding="utf-8") as handle:
        scorecard = json.load(handle)
    print("tier\tproject\tfunction\tC location\tRust location\tresult\tbasis")
    excluded = 0
    for tier in ("A", "B"):
        queues = {}
        for project in scorecard["projects"]:
            if project["tier"] != tier:
                continue
            mapping = project["result"].get("mapping") or []
            emitted = [item for item in mapping if item.get("emitted", True)]
            excluded += len(mapping) - len(emitted)
            queues[project["id"]] = ranked(project["id"], emitted)
        order = sorted(queues, key=str.lower)
        taken = 0
        while taken < PER_TIER and any(queues.values()):
            for project in order:
                if taken == PER_TIER or not queues[project]:
                    continue
                item = queues[project].pop(0)
                result, basis = judge(item)
                print(f"{tier}\t{project}\t{item['function']}\t{item['c']}\t{item['rust']}\t{result}\t{basis}")
                taken += 1
    print(f"{excluded} functions were not emitted by C2Rust and were left out of the population", file=sys.stderr)


if __name__ == "__main__":
    main(sys.argv[1])
