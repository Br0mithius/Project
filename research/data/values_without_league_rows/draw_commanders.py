#!/usr/bin/env python3
"""Draw the test's commanders: every legendary creature in data/cards.json with at least one
colour that isn't on builder_bench's fixed panel, in the order of a hash of its name, cut into
8 lists of 32. Writes commanders_1.txt to commanders_8.txt beside this file."""
import hashlib, json, pathlib, re

here = pathlib.Path(__file__).resolve().parent
root = here.parents[2]
bench = (root / "examples/builder_bench.rs").read_text()
panel = set(re.findall(r'^    "(.*)",$', bench.split("fn main")[0], re.M))
assert len(panel) == 22
names = []
for c in json.loads((root / "data/cards.json").read_text()):
    front = c["type_line"].split("//")[0]
    if "Legendary" in front and "Creature" in front and c["color_identity"] and c["name"] not in panel:
        names.append(c["name"])
names.sort(key=lambda n: hashlib.sha256(("values without league rows|" + n).encode()).hexdigest())
print(len(names), "commanders outside the panel")
for k in range(8):
    (here / f"commanders_{k + 1}.txt").write_text("\n".join(names[32 * k : 32 * k + 32]) + "\n")
