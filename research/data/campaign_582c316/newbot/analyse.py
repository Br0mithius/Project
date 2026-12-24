#!/usr/bin/env python3
"""Shift of card values from the old to the new bot, by kind (see PREREG.md)."""
import csv, glob, math, os, sys
from collections import defaultdict

D = os.path.dirname(os.path.abspath(__file__))
KINDS = ["creature", "removal", "draw", "rock"]


def read(bot, deck, col):
    acc = defaultdict(list)
    for p in glob.glob(f"{D}/{bot}_{deck}_s*.tsv"):
        for r in csv.DictReader((l for l in open(p) if l[0] != "#"), delimiter="\t"):
            v, s = (float(r[c]) for c in col)
            acc[r["card"]].append((v, s))
    out = {}
    for c, xs in acc.items():
        w = [1 / s ** 2 for _, s in xs]
        out[c] = (sum(a * x[0] for a, x in zip(w, xs)) / sum(w), sum(w) ** -0.5)
    return out


def mean(x):
    return sum(x) / len(x)


def contrast(a, b):
    """mean(a) - mean(b) and its error, from the spread within each."""
    va, vb = (sum((x - mean(y)) ** 2 for x in y) / (len(y) - 1) / len(y) for y in (a, b))
    return mean(a) - mean(b), math.sqrt(va + vb)


kinds = {(r["deck"], r["card"]): r["kind"] for r in csv.DictReader(open(f"{D}/cards.tsv"), delimiter="\t")}
# analyse.py [new] [old]: file prefixes of the two bots; Brom's list uses `newb` where it exists.
NEW, OLD = (sys.argv[1:] + ["new", "old"][len(sys.argv) - 1:])[:2]


def new_name(d):
    return "newb" if NEW == "new" and glob.glob(f"{D}/newb_{d}_s*.tsv") else NEW


decks = [d for d in dict.fromkeys(d for d, _ in kinds) if glob.glob(f"{D}/new_{d}_s*.tsv")]
for name, col in (("blend", ("value", "se")), ("table", ("table_value", "table_se")), ("peer", ("peer_value", "peer_se"))):
    print(f"== {name}")
    per = defaultdict(list)
    xs, ys, ex, ey = [], [], [], []
    for d in decks:
        o, n = read(OLD, d, col), read(new_name(d), d, col)
        cards = [c for c in o if c in n and (d, c) in kinds]
        sh = {k: [n[c][0] - o[c][0] for c in cards if kinds[d, c] == k] for k in KINDS}
        line = []
        for k in KINDS:
            m, e = contrast(sh[k], [x for j in KINDS if j != k for x in sh[j]])
            per[k].append((m, e))
            line.append(f"{k} {m:+.2f} +- {e:.2f}")
        print(f"{d} ({len(cards)} cards), each kind against the rest: " + ", ".join(line))
        mo, mn = mean([o[c][0] for c in cards]), mean([n[c][0] for c in cards])
        xs += [o[c][0] - mo for c in cards]; ys += [n[c][0] - mn for c in cards]
        ex += [o[c][1] ** 2 for c in cards]; ey += [n[c][1] ** 2 for c in cards]
    if len(decks) > 1:
        print("mean of decks: " + ", ".join(f"{k} {mean([m for m, _ in per[k]]):+.2f} +- "
              f"{math.sqrt(sum(e * e for _, e in per[k])) / len(decks):.2f}" for k in KINDS))
    sx, sy = mean([x * x for x in xs]) - mean(ex), mean([y * y for y in ys]) - mean(ey)
    cov = mean([x * y for x, y in zip(xs, ys)])
    if sx > 0 and sy > 0:
        print(f"real spread old {math.sqrt(sx):.2f}, new {math.sqrt(sy):.2f}; correlation {cov / math.sqrt(sx * sy):.2f} "
              f"(uncorrected {cov / math.sqrt(mean([x*x for x in xs]) * mean([y*y for y in ys])):.2f}, {len(xs)} cards)")
