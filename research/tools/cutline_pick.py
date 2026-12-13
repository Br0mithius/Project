#!/usr/bin/env python3
"""Cut-line stage of a card-value campaign (campaign_a043502 README, pre-registered 13 Dec): which
cards get many more games because the builder's choices hinge on them.

    cutline_pick.py <campaign dir> <out dir> [K]

For each deck in <campaign dir>/inputs/DECKS.txt, pools its s1 and s2 rows per card
(inverse-variance, se floored at 0.1 as results.pooled does) and writes <out dir>/<deck>.txt:
the K (default 10) lowest-valued cards of the deck ("own" rows) and the K highest-valued cards
outside it ("outside" rows). For owner_* decks the outside cards are only those in the owner's pool
(inputs/collection.txt): the builder can't pick anything else for him.
"""
import csv, os, re, sys

camp, out = sys.argv[1], sys.argv[2]
K = int(sys.argv[3]) if len(sys.argv) > 3 else 10
os.makedirs(out, exist_ok=True)


def rows(path):
    if not os.path.exists(path):
        return []
    with open(path) as f:
        return list(csv.DictReader([l for l in f if not l.startswith("#")], delimiter="\t"))


pool = set()
for l in open(os.path.join(camp, "inputs", "collection.txt")):
    m = re.match(r"\s*(\d+)\s+(.+?)(\s+\([A-Z0-9]+\)\s*\S*)?\s*$", l)
    if m and not l.startswith("#"):
        pool.add(m.group(2))
decks = [l.split("\t")[0] for l in open(os.path.join(camp, "inputs", "DECKS.txt")) if not l.startswith("#") and l.strip()]
total = 0
for d in decks:
    acc = {}
    for st in ("s1", "s2"):
        for r in rows(os.path.join(camp, st, d + ".tsv")):
            v, s = float(r["value"]), max(float(r["se"]), 0.1)
            a = acc.setdefault(r["card"], [r["kind"], 0.0, 0.0])
            a[1] += v / s ** 2
            a[2] += 1 / s ** 2
    val = {c: (k, sw / w) for c, (k, sw, w) in acc.items()}
    own = sorted((v, c) for c, (k, v) in val.items() if k == "own")
    out_ = sorted(((v, c) for c, (k, v) in val.items() if k == "outside" and (not d.startswith("owner_") or c in pool)), reverse=True)
    picks = [c for _, c in own[:K]] + [c for _, c in out_[:K]]
    with open(os.path.join(out, d + ".txt"), "w") as f:
        f.write("".join(p + "\n" for p in picks))
    total += len(picks)
    print(f"{d}: {len(picks)} ({min(K, len(own))} own, {min(K, len(out_))} outside)")
print("total", total)
