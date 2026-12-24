#!/usr/bin/env python3
"""A values file with new values everywhere except for one commander, whose old ones stay.

    values_fallback.py <old values tsv> <new values tsv> <commander> <out tsv>

The fallback export F of research/card_values_campaign_plan.md. For every deck led by <commander>
(the app counts all of them as the commander's own):
- each card keeps the old row the app used, stamped with the new file's version. The stamp matters:
  per card the app reads only the rows of the newest version, so rows left at the old one would be
  ignored;
- a card of research/data/effect_changes.tsv takes the new row, because its old value is of a card
  that did something else, and so does a card without an old row in use. Two exports can put a deck's
  zero in different places, so these are moved by the deck's mean old - new difference (inverse
  variance, over the cards that keep their old row).
Everything else, land rows included, is the new file's.
"""
import csv
import os
import sys

LAND = "[land vs basic]"
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")


def load(path):
    out = {}
    for l in open(path):
        if l.startswith(("#", "card\t")) or not l.strip():
            continue
        f = l.rstrip("\n").split("\t")
        out[(f[0], f[1])] = f
    return out


def main():
    old_p, new_p, commander, out = sys.argv[1:5]
    old, new = load(old_p), load(new_p)
    with open(os.path.join(ROOT, "research/data/effect_changes.tsv")) as f:
        fixed = {r["card"] for r in csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t")}
    newest = {}
    for (card, deck), f in old.items():
        if LAND not in deck:
            newest[card] = max(newest.get(card, 0), int(f[5]))
    stamps = {f[5] for (_, deck), f in new.items() if LAND not in deck}
    if len(stamps) != 1:
        sys.exit(f"the new file's card rows carry several versions: {sorted(stamps)}")
    stamp = stamps.pop()
    decks = {d for _, d in new if d.startswith(commander + " (") and LAND not in d}
    if not decks:
        sys.exit(f"no deck led by {commander} in {new_p}")
    if missing := decks - {d for _, d in old}:
        sys.exit(f"not in the old file: {sorted(missing)}")
    rows = dict(new)
    for deck in sorted(decks):
        keep = {c: f for (c, d), f in old.items() if d == deck and c not in fixed and int(f[5]) == newest[c]}
        a = w = 0.0
        for c, f in keep.items():
            if (c, deck) in new:
                n = new[(c, deck)]
                wi = 1 / (float(f[3]) ** 2 + float(n[3]) ** 2)
                a, w = a + wi * (float(f[2]) - float(n[2])), w + wi
        shift = a / w
        moved = 0
        for (c, d), n in new.items():
            if d == deck and c not in keep:
                rows[(c, d)] = n[:2] + [f"{float(n[2]) + shift:.3f}"] + n[3:]
                moved += 1
        for c, f in keep.items():
            rows[(c, deck)] = f[:5] + [stamp] + f[6:]
        print(f"{deck}: {len(keep)} old values kept, {moved} new ones moved by {shift:+.3f}")
    with open(new_p) as f:
        head = [l for l in f if l.startswith(("#", "card\t"))]
    head.insert(-1, f"# Decks led by {commander} keep the previous file's values, except cards an engine fix changed (values_fallback.py).\n")
    with open(out, "w") as f:
        f.writelines(head)
        f.writelines("\t".join(rows[k]) + "\n" for k in sorted(rows, key=lambda k: (LAND not in k[1], k[1], k[0])))


if __name__ == "__main__":
    main()
