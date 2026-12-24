"""Draft ABI inventories from a layout survey.

Usage: python3 benchmarks/corpus/draft_layouts.py SURVEY_DIR [ID ...]

For each project, reads SURVEY_DIR/<id>/records.json and types.rs from
layout_survey.py, parses the public headers that declare those records, and writes
layout.json into the project's adapter overlay (or its checked-in directory).
Every record declared in the selected headers becomes an inventory type or a
member of one. The probe then measures C and Rust; nothing here decides a pass.
"""

import json
import pathlib
import re
import sys
import tomllib

CORPUS = pathlib.Path(__file__).resolve().parent
KEYWORDS = set(
    "as async await break const continue crate dyn else enum extern false fn for if impl in let "
    "loop match mod move mut pub ref return self static struct super trait true type unsafe use "
    "where while abstract become box do final gen macro override priv try typeof unsized virtual yield str".split()
)
IDENT = r"[A-Za-z_]\w*"


def rust_name(name):
    return f"{name}_0" if name in KEYWORDS else name


def clean(text):
    """Blank comments, strings, and preprocessor lines, keeping line numbers."""
    out, index, length = [], 0, len(text)
    line_start = True
    while index < length:
        char = text[index]
        if line_start and text[index:].lstrip(" \t").startswith("#"):
            end = index
            while True:
                end = text.find("\n", end)
                if end == -1 or text[end - 1] != "\\":
                    break
                end += 1
            end = length if end == -1 else end
            out.append(re.sub(r"[^\n]", " ", text[index:end]))
            index = end
            continue
        if text.startswith("/*", index):
            end = text.find("*/", index + 2)
            end = length if end == -1 else end + 2
            out.append(re.sub(r"[^\n]", " ", text[index:end]))
            index = end
            continue
        if text.startswith("//", index):
            end = text.find("\n", index)
            end = length if end == -1 else end
            out.append(" " * (end - index))
            index = end
            continue
        if char in "\"'":
            end = index + 1
            while end < length and text[end] != char:
                end += 2 if text[end] == "\\" else 1
            out.append(re.sub(r"[^\n]", " ", text[index:end + 1]))
            index = end + 1
            continue
        out.append(char)
        line_start = char == "\n" or (line_start and char in " \t")
        index += 1
    return "".join(out)


class Node:
    def __init__(self, kind, tag, line, start, typedef):
        self.kind, self.tag, self.line, self.start, self.typedef = kind, tag, line, start, typedef
        self.end = None
        self.children = []
        self.declarators = []
        self.fields = []
        self.bitfields = []


def declarations(body):
    """Split a record body at depth 0 into declaration strings."""
    parts, depth, current = [], 0, []
    for char in body:
        if char in "{(":
            depth += 1
        elif char in "})":
            depth -= 1
        if char == ";" and depth == 0:
            parts.append("".join(current))
            current = []
        else:
            current.append(char)
    return parts


def declarator_names(text):
    """Field names and bitfield flags from one declaration with nested bodies removed."""
    names = []
    for part in re.split(r",(?![^()]*\))", text):
        function = re.search(rf"\(\s*\*\s*({IDENT})\s*\)", part)
        if function:
            names.append((function.group(1), False))
            continue
        bitfield = re.search(rf"({IDENT})\s*:\s*\w+\s*$", part)
        if bitfield:
            names.append((bitfield.group(1), True))
            continue
        plain = re.search(rf"({IDENT})\s*(\[[^\]]*\]\s*)*$", part.strip())
        if plain:
            names.append((plain.group(1), False))
    return names


def parse(text):
    """Every struct and union body with its nesting, fields, and declarators."""
    source = clean(text)
    line_at = lambda offset: source.count("\n", 0, offset) + 1
    nodes, stack = [], []
    pattern = re.compile(rf"\b(typedef\s+)?(struct|union)\s*(?:__attribute__\s*\(\(.*?\)\)\s*)?({IDENT})?\s*\{{|[{{}}]", re.S)
    for match in pattern.finditer(source):
        token = match.group(0)
        if match.group(2):
            node = Node(match.group(2), match.group(3), line_at(match.start(2)), match.end(), bool(match.group(1)))
            if stack and stack[-1] is not None:
                stack[-1].children.append(node)
            nodes.append(node)
            stack.append(node)
        elif token == "{":
            stack.append(None)
        else:
            if not stack:
                continue
            node = stack.pop()
            if node is None:
                continue
            node.end = match.start()
            tail = source[match.end():source.find(";", match.end())]
            node.declarators = [
                (name.group(1), bool(name.group(2)))
                for name in re.finditer(rf"\*?\s*({IDENT})\s*(\[[^\]]*\])?", re.sub(r"__attribute__\s*\(\(.*?\)\)", "", tail))
            ]
    for node in nodes:
        body = source[node.start:node.end]
        for child in node.children:
            body = body.replace(source[child.start:child.end], " " * (child.end - child.start), 1)
        for declaration in declarations(re.sub(r"\{\s*\}", "", body)):
            for name, bit in declarator_names(re.sub(r"(struct|union)\s*\w*\s*\{\s*\}", "", declaration)):
                if name not in ("struct", "union", "enum"):
                    (node.bitfields if bit else node.fields).append(name)
    return nodes


def use_ir_fields(nodes, records):
    """Structs take their compiled field list from the IR; text keeps bitfield flags and unions."""
    by_line = {record["location"]["line"]: record for record in records}
    for node in nodes:
        record = by_line.get(node.line)
        if node.kind != "struct" or record is None:
            continue
        compiled = [field["name"] for field in record["fields"] if field["name"]]
        bits = set(node.bitfields)
        node.fields = [name for name in compiled if name not in bits]
        node.bitfields = [name for name in compiled if name in bits]


def subtree(node):
    yield node
    for child in node.children:
        yield from subtree(child)


def rust_structs(types):
    """Map Rust struct name to (module path, field names) from types.rs."""
    found, module = {}, None
    for chunk in re.split(r"\n(?=// rust::)", types):
        header = re.match(r"// (rust::\S+)", chunk)
        module = header.group(1) if header else module
        for item in re.finditer(rf"pub (?:struct|union) ({IDENT})(<[^>]*>)? \{{(.*?)\n\}}", chunk, re.S):
            fields = re.findall(rf"pub ({IDENT}):", item.group(3))
            lifetimes = re.findall(r"'\w+", item.group(2) or "")
            generics = f"<{', '.join(chr(39) + 'static' for _ in lifetimes)}>" if lifetimes else ""
            found.setdefault(item.group(1), (module, fields, generics))
    return found


def unnamed(fields, used):
    for field in fields:
        if field.startswith("c2rust_unnamed") and field not in used:
            used.add(field)
            return field
    return "c2rust_unnamed"


def members(node, c_path, rust_path, rust_fields, locations):
    """Members for anonymous children of node, reached through the given paths."""
    out, used = [], set()
    for child in node.children:
        if child.tag:
            continue
        if child.declarators:
            for name, array in child.declarators:
                index = "[0]" if array else ""
                child_c = f"{c_path}{'.' if c_path else ''}{name}{index}"
                child_rust = f"{rust_path}{'.' if rust_path else ''}{rust_name(name)}{index}"
                out += member(child, child_c, child_rust, locations)
        else:
            child_rust = f"{rust_path}{'.' if rust_path else ''}{unnamed(rust_fields, used)}"
            out += member(child, c_path, child_rust, locations)
    return out


def member(node, c_path, rust_path, locations):
    entry = {"c_path": c_path, "rust_path": rust_path, "fields": node.fields}
    if node.bitfields:
        return []
    source = locations.get(node.line)
    if source:
        entry["source"] = source
    aliases = {field: rust_name(field) for field in node.fields if rust_name(field) != field}
    if aliases:
        entry["rust_fields"] = aliases
    if not c_path:
        entry.pop("c_path")
    return [entry] + members(node, c_path, rust_path, [], locations)


def draft(project, survey):
    records = json.loads((survey / "records.json").read_text())
    structs = rust_structs((survey / "types.rs").read_text())
    root = CORPUS / project["path"]
    files = sorted({
        record["location"]["file"]
        for record in records
        if record["location"]["file"].endswith(".h")
        and not record["location"]["file"].startswith("/")
        and "private" not in record["location"]["file"]
    })
    types, skipped, not_emitted = [], [], []
    for file in files:
        locations = {
            record["location"]["line"]: record["location"]
            for record in records
            if record["location"]["file"] == file
        }
        text = re.sub(r"URI_TYPE\((\w+)\)", r"Uri\1A", (root / file).read_text(errors="replace"))
        lines = text.splitlines()
        nodes = parse(text)
        use_ir_fields(nodes, [record for record in records if record["location"]["file"] == file])
        nested = {id(child) for node in nodes for child in node.children}
        for node in nodes:
            if id(node) in nested or (node.tag is None and not node.typedef):
                continue
            typedef = next((name for name, array in node.declarators if not array), None) if node.typedef else None
            c_type = typedef or f"{node.kind} {node.tag}"
            rust = node.tag if node.tag in structs else typedef
            if rust not in structs:
                not_emitted += [locations[part.line] for part in subtree(node) if part.line in locations]
                skipped.append(f"{file}:{node.line} {c_type}: not emitted by C2Rust")
                continue
            module, rust_fields, generics = structs[rust]
            item = {
                "id": node.tag or typedef,
                "c_type": c_type,
                "rust_type": f"{module}::{rust}{generics}",
                "fields": node.fields,
            }
            if node.tag is None and node.line in locations:
                item["source"] = locations[node.line]
            if node.bitfields:
                item["bitfields"] = node.bitfields
            aliases = {
                field: rust_name(field)
                for field in node.fields + node.bitfields
                if rust_name(field) != field
            }
            if aliases:
                item["rust_fields"] = aliases
            found = members(node, "", "", rust_fields, locations)
            if found:
                item["members"] = found
            types.append(item)
        for line, location in sorted(locations.items()):
            if any(node.line == line for node in nodes):
                continue
            typedef = re.search(rf"typedef\s+\w+\s*\(.*\)\s*({IDENT})\s*;", lines[line - 1])
            fields = [field["name"] for record in records if record["location"] == location for field in record["fields"]]
            if typedef and typedef.group(1) in structs:
                module, _, generics = structs[typedef.group(1)]
                types.append({
                    "id": typedef.group(1),
                    "c_type": typedef.group(1),
                    "rust_type": f"{module}::{typedef.group(1)}{generics}",
                    "fields": fields,
                    "source": location,
                })
                continue
            if typedef:
                not_emitted.append(location)
                skipped.append(f"{file}:{line} {typedef.group(1)}: not emitted by C2Rust")
                continue
            field = re.search(rf"\)\s*({IDENT})\s*;", lines[line - 1])
            parent = next(
                (node for node in nodes if node.line < line and node.end is not None
                 and node.line <= line <= text.count("\n", 0, node.end) + 1
                 and id(node) not in nested),
                None,
            )
            owner = next((item for item in types if parent and item["c_type"] in (
                f"{parent.kind} {parent.tag}", next((n for n, _ in parent.declarators), None))), None)
            if field and owner:
                owner.setdefault("members", []).append({
                    "c_path": field.group(1), "rust_path": rust_name(field.group(1)),
                    "fields": fields, "source": location,
                })
            else:
                skipped.append(f"{file}:{line}: macro-generated record without a resolvable owner")
    inventory = {"headers": files, "types": types}
    if not_emitted:
        inventory["not_emitted"] = not_emitted
    for record in records:
        if record["location"]["file"] in files and not covered(inventory, record):
            skipped.append(f"UNCOVERED {record['name'] or '<anon>'} at {record['location']['file']}:{record['location']['line']}")
    return inventory, skipped


def covered(inventory, record):
    """The probe's coverage rule, so a draft can be checked before a Linux run."""
    if record["location"] in inventory.get("not_emitted", []):
        return True
    named = {field["name"] for field in record["fields"] if field["name"]}
    for item in inventory["types"]:
        members = item.get("members", [])
        names = set(item["fields"]) | set(item.get("bitfields", []))
        names |= {field for member in members if not member.get("c_path") for field in member["fields"]}
        names |= {re.split(r"[.\[]", member["c_path"])[0] for member in members if member.get("c_path")}
        top = item["id"] == record["name"] or (not record["name"] and item.get("source") == record["location"])
        if top and named <= names:
            return True
        if not record["name"] and any(
            member.get("source") == record["location"] and named <= set(member["fields"]) for member in members
        ):
            return True
    return False


def main(survey, wanted):
    manifest = tomllib.loads((CORPUS / "manifest.toml").read_text())
    for project in manifest["project"]:
        if wanted and project["id"] not in wanted:
            continue
        survey_dir = pathlib.Path(survey) / project["id"]
        inventory, skipped = draft(project, survey_dir)
        if not inventory["types"]:
            print(f"{project['id']}: no public header records")
            continue
        overlay = CORPUS / "adapters" / project["id"]
        target = (CORPUS / project["path"]) if not project["path"].startswith("prepared/") else overlay
        target.mkdir(parents=True, exist_ok=True)
        (target / "layout.json").write_text(json.dumps(inventory, indent=2) + "\n")
        print(f"{project['id']}: {len(inventory['types'])} types -> {target / 'layout.json'}")
        for line in skipped:
            print(f"  skipped {line}")


if __name__ == "__main__":
    main(sys.argv[1], set(sys.argv[2:]))
