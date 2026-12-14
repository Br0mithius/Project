#!/usr/bin/env python3
"""Rank-flip top-up stage of a card-value campaign (campaign_a043502 PREREG_flips.md, 14 Dec):
which cards get 8,000 more games because the new values move them across a deck's cut line.

    flip_pick.py <campaign dir> <old values tsv> <new values tsv> <out dir>

For each deck in <campaign dir>/inputs/DECKS.txt, takes the cards with a row for that deck in both
values files (owner_* decks: only cards in the deck or in the owner's pool, inputs/collection.txt),
ranks them by old and by new value, and cuts each ranking at K = number of the deck's own spells
that have rows. A card is a flip when it is above the cut in one ranking and below it in the other.
Writes <out dir>/<deck>.txt (one card per line, largest |new-old|/se first). No cap.
"""
import os, re, sys

camp, old_p, new_p, out = sys.argv[1:5]
os.makedirs(out, exist_ok=True)


def load(p):
    d = {}
    for l in open(p):
        if l.startswith("#") or not l.strip():
            continue
        f = l.rstrip("\n").split("\t")
        if len(f) < 5:
            continue
        try:
            v, s = float(f[2]), float(f[3])
        except ValueError:
            continue
        m = re.search(r"\(([^)]+)\)\s*$", f[1])
        if m:
            d.setdefault(m.group(1), {})[f[0]] = (v, s)
    return d


old, new = load(old_p), load(new_p)
pool = set()
for l in open(os.path.join(camp, "inputs", "collection.txt")):
    m = re.match(r"\s*(\d+)\s+(.+?)(\s+\([A-Z0-9]+\)\s*\S*)?\s*$", l)
    if m and not l.startswith("#"):
        pool.add(m.group(2))
decks = [l.split("\t")[0] for l in open(os.path.join(camp, "inputs", "DECKS.txt")) if not l.startswith("#") and l.strip()]
total = 0
for d in decks:
    own, sec = [], None
    for l in open(os.path.join(camp, "inputs", "decks", d + ".txt")):
        l = l.strip()
        if l in ("Commander", "Deck", "Sideboard"):
            sec = l
            continue
        m = re.match(r"(\d+)\s+(.+)", l)
        if m and sec == "Deck":
            own.append(m.group(2))
    o, n = old.get(d, {}), new.get(d, {})
    cards = [c for c in set(o) & set(n) if not d.startswith("owner_") or c in pool or c in own]
    k = sum(1 for c in own if c in cards)
    top_o = set(sorted(cards, key=lambda c: (-o[c][0], c))[:k])
    top_n = set(sorted(cards, key=lambda c: (-n[c][0], c))[:k])
    flips = sorted(top_o ^ top_n, key=lambda c: (-abs(n[c][0] - o[c][0]) / max(n[c][1], 0.1), c))
    with open(os.path.join(out, d + ".txt"), "w") as f:
        f.write("".join(c + "\n" for c in flips))
    total += len(flips)
    print(f"{d}: K {k}, {len(cards)} cards, {len(flips)} flips")
print("total", total)
