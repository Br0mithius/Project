#!/usr/bin/env python3
"""Fails when a file that the release needs is missing or empty.

    python3 tools/check_release_files.py

Checks the files that go into the release zips (tools/package_release.py), the files compiled
into the program or its tests (`include_str!`, `include_bytes!`), and the card files of the sets
in sets/index.tsv, which build.rs would leave out without a word. Reads file names only, so it
takes a second and needs no build. Run from the repository root.
"""
import os
import re
import sys

import package_release

INCLUDE = re.compile(r'include_(?:str|bytes)!\(\s*"([^"]+)"\s*,?\s*\)')

def needed():
    """Every needed file, with what needs it."""
    for f in package_release.DATA + sorted(set(package_release.README.values())):
        yield f, "tools/package_release.py"
    for top in ("src", "examples", "tests"):
        for folder, _, names in os.walk(top):
            for name in names:
                if name.endswith(".rs"):
                    src = os.path.join(folder, name)
                    with open(src, encoding="utf-8") as t:
                        for f in INCLUDE.findall(t.read()):
                            yield os.path.normpath(os.path.join(folder, f)), src
    index = "sets/index.tsv"
    yield index, "build.rs"
    if os.path.isfile(index):
        with open(index, encoding="utf-8") as t:
            for line in t.read().splitlines()[1:]:
                code = line.split("\t")[0].strip()
                if code and not code.startswith("#"):
                    yield f"sets/{code}.json", index

def main():
    files = {}
    for f, by in needed():
        files.setdefault(f, by)
    missing = [(f, by) for f, by in sorted(files.items()) if not os.path.isfile(f) or not os.path.getsize(f)]
    for f, by in missing:
        print(f"missing or empty: {f} (needed by {by})")
    if missing:
        sys.exit(1)
    print(f"all {len(files)} files the release needs are there")

if __name__ == "__main__":
    main()
