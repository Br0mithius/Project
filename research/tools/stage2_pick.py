#!/usr/bin/env python3
"""Stage 2 of the per-commander campaign: which cards get more games, by rules fixed before
any data was seen (research/ROADMAP.md, "Card values by commander").

    stage2_pick.py <stage-1 dir> <out dir> [--also <tsv with a card column>]
                   [--skip PREFIX,...]

<stage-1 dir> holds one measure_commander TSV per deck (<deck>.tsv). For each deck, writes
<out dir>/<deck>.txt: the cards to measure again on fresh games. A card is picked in a deck
when any of these holds:
  (a) its values disagree between decks: I^2 > 50% or tau > 0.5 points (all its decks);
  (b) it is among the deck's 25 highest values (contenders for that deck);
  (c) its value there deviates from its random-effects average by |z| >= 3 (to confirm);
  (d) with `--also`: it is in that list (cards an engine fix changed, which have no older values
      to pool with: research/data/effect_changes.tsv).
`--skip league_`: decks starting so take no part: they get no picks, and their values don't count
in (a) and (c) (24 Dec: decks that win almost no game against the peer field).
Prints how many cards each rule picked.
"""
import csv
import math
import os
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from results import pooled  # noqa: E402

TOP = 25


def read(path):
    with open(path) as f:
        rows = [l for l in f if not l.startswith("#")]
    return {r["card"]: (float(r["value"]), float(r["se"])) for r in csv.DictReader(rows, delimiter="\t")}


def main():
    src, out = sys.argv[1], sys.argv[2]
    skip = ("\0",)
    if "--skip" in sys.argv:
        skip = tuple(x for x in sys.argv[sys.argv.index("--skip") + 1].split(",") if x)
    decks = {f[:-4]: read(os.path.join(src, f)) for f in sorted(os.listdir(src)) if f.endswith(".tsv") and not f.startswith(skip)}
    by_card = defaultdict(list)
    for d, cards in decks.items():
        for c, (v, s) in cards.items():
            by_card[c].append((d, v, s))
    picks = defaultdict(set)
    why = defaultdict(int)
    for c, xs in by_card.items():
        if len(xs) < 2:
            continue
        _, _, tau2, i2, re_m, re_se = pooled([(v, s) for _, v, s in xs])
        if i2 > 0.5 or math.sqrt(tau2) > 0.5:
            for d, _, _ in xs:
                picks[d].add(c)
            why["(a) disagree between decks"] += len(xs)
        for d, v, s in xs:
            if abs(v - re_m) / math.sqrt(s * s + re_se * re_se) >= 3:
                picks[d].add(c)
                why["(c) |z| >= 3 deviation"] += 1
    for d, cards in decks.items():
        top = sorted(cards, key=lambda c: -cards[c][0])[:TOP]
        picks[d].update(top)
        why["(b) top of the deck"] += len(top)
    if "--also" in sys.argv:
        with open(sys.argv[sys.argv.index("--also") + 1]) as f:
            also = {r["card"] for r in csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t")}
        for d, cards in decks.items():
            here = also & set(cards)
            picks[d].update(here)
            why["(d) changed by an engine fix"] += len(here)
    os.makedirs(out, exist_ok=True)
    total = 0
    for d in decks:
        with open(os.path.join(out, d + ".txt"), "w") as f:
            f.write("\n".join(sorted(picks[d])) + "\n")
        total += len(picks[d])
    print(f"{len(decks)} decks, {sum(len(c) for c in decks.values())} stage-1 measurements, {total} picked for stage 2")
    for k, n in sorted(why.items()):
        print(f"  {k}: {n}")


if __name__ == "__main__":
    main()
