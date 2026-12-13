#!/usr/bin/env python3
"""Freeze a card-value campaign's inputs from the repo at HEAD (75-card singleton, typical baseline).

    mk_inputs.py <campaign dir> <typical seed>

Writes <campaign dir>/inputs/: data/ (data/cards.json, data/peer_field.txt and
research/s6_setup/{rules,table,avoid,unavailable}), decks/ (the league decks from league_data/decks,
the owner's Dec 17 Thanos list as owner_Thanos_75, and each peer-field deck as peer_<commander>),
collection.txt (Brom's pool, data/collection.txt), DECKS.txt (`--typical 5 --typical-seed N`, Thanos
decks first; Javi `--colours WBG` as before) and SHA256SUMS. Same layout as campaign_ec72db5, whose
script was lost with its container.
"""
import hashlib, os, re, shutil, sys

out, tseed = sys.argv[1], int(sys.argv[2])
inp = os.path.join(out, "inputs")
for sub in ("data", "decks"):
    os.makedirs(os.path.join(inp, sub), exist_ok=True)
for f in ("data/cards.json", "data/peer_field.txt"):
    shutil.copy(f, os.path.join(inp, "data"))
for f in ("rules.json", "table.json", "avoid.txt", "unavailable.txt"):
    shutil.copy(os.path.join("research/s6_setup", f), os.path.join(inp, "data"))
shutil.copy("data/collection.txt", os.path.join(inp, "collection.txt"))
league = ["Andrew", "Drake", "JD", "Javi", "John", "Spencer", "Thomas", "Will"]
for p in league:
    shutil.copy(f"league_data/decks/{p}.txt", os.path.join(inp, "decks", f"league_{p}.txt"))
shutil.copy("league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt",
            os.path.join(inp, "decks", "owner_Thanos_75.txt"))
peers = []
text = open("data/peer_field.txt").read()
for block in text.split("===")[1:]:
    block = block.strip("\n") + "\n"
    m = re.search(r"Commander\n1 (.+)\n", block)
    if not m:
        continue
    name = "peer_" + re.sub(r"[^A-Za-z0-9]+", "_", m.group(1)).strip("_")
    open(os.path.join(inp, "decks", name + ".txt"), "w").write(block)
    peers.append(name)
opts = f"--typical 5 --typical-seed {tseed}"
thanos = [p for p in peers if "Thanos" in p]
rows = ["owner_Thanos_75"] + thanos + [f"league_{p}" for p in league] + [p for p in peers if p not in thanos]
with open(os.path.join(inp, "DECKS.txt"), "w") as f:
    f.write("# deck<TAB>extra measure_commander options. Thanos decks first.\n")
    for r in rows:
        extra = "--colours WBG " if r == "league_Javi" else ""
        f.write(f"{r}\t{extra}{opts}\n")
files = []
for root, _, fs in os.walk(inp):
    for x in fs:
        if x != "SHA256SUMS":
            files.append(os.path.relpath(os.path.join(root, x), inp))
with open(os.path.join(inp, "SHA256SUMS"), "w") as f:
    for x in sorted(files):
        f.write(f"{hashlib.sha256(open(os.path.join(inp, x), 'rb').read()).hexdigest()}  {x}\n")
print(len(rows), "decks:", " ".join(rows))
