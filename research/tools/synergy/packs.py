#!/usr/bin/env python3
"""Turns research/tools/synergy/themes.tsv into decks for examples/synergy_lab --split.

  packs.py <deck file> <pool file> <out dir> [theme ...] [--sizes 4,8,12,16] [--placebo N]

For each theme and size N: "none" is the deck without any of the theme's cards, "all" has exactly
its first N. Slots are filled in one fixed order of the other cards: the deck's mana rocks, its other
cards by measured value, then the pool's spares by value. So both decks hold the best other
cards there are, the lands never change, and N theme cards stand against the N best cards they push
out. Writes <theme>_<N>.none.txt and a line in jobs.tsv: name, deck, --split text.

--placebo N: N packs of random cards from the deck and pool, sizes 8 and 16 (seeded, so they are
the same each time), as what a pack with no idea behind it measures.
"""
import json
import os
import random
import re
import sys

ROCKS = ["Sol Ring", "Arcane Signet", "The Mind Stone", "Thought Vessel"]
BARRED = {"Kree Sentinel", "Necrodominance"}
BASICS = {"Plains", "Island", "Swamp", "Mountain", "Forest"}
ROOT = os.path.join(os.path.dirname(__file__), "../../..")


def lines(f):
    return [(m[2], int(m[1])) for l in open(f, encoding="utf-8")
            if (m := re.match(r"(\d+) (.+)", l.strip()))]


def main():
    a = sys.argv[1:]
    sizes, placebo = [4, 8, 12, 16], 0
    if "--sizes" in a:
        i = a.index("--sizes")
        sizes = [int(x) for x in a[i + 1].split(",")]
        del a[i:i + 2]
    if "--placebo" in a:
        i = a.index("--placebo")
        placebo = int(a[i + 1])
        del a[i:i + 2]
    deck_file, pool_file, out, only = a[0], a[1], a[2], a[3:]
    cards = json.load(open(f"{ROOT}/data/cards.json", encoding="utf-8"))
    cards = cards if isinstance(cards, list) else cards.get("cards", list(cards.values()))
    by = {c["name"]: c for c in cards}
    commander = lines(deck_file)[0][0]
    deck = lines(deck_file)[1:]
    land = lambda n: n in BASICS or "Land" in by[n]["type_line"]
    spells = [n for n, _ in deck if not land(n)]
    lands = [(n, k) for n, k in deck if land(n)]
    spare = [n for n, _ in lines(pool_file)
             if not land(n) and n not in spells and n != commander and n not in BARRED]
    # Measured values for this commander, weighted by their errors.
    val = {}
    for l in open(f"{ROOT}/data/sim_card_values_default.tsv", encoding="utf-8"):
        f = l.split("\t")
        if len(f) > 3 and f[1].startswith(commander) and "owner" in f[1]:
            s, w = val.get(f[0], (0, 0))
            k = 1 / max(float(f[3]), 0.05) ** 2
            val[f[0]] = (s + float(f[2]) * k, w + k)
    v = lambda n: val[n][0] / val[n][1] if n in val else -9
    rank = lambda ns: sorted(ns, key=lambda n: -v(n))
    order = [r for r in ROCKS if r in spells] + rank([n for n in spells if n not in ROCKS]) + rank(spare)
    themes = [l.rstrip("\n").split("\t") for l in open(f"{os.path.dirname(__file__)}/themes.tsv", encoding="utf-8")
              if l.strip() and l[0] != "#"]
    todo = [(t, c.split("|"), sizes) for t, _, c in themes if not only or t in only]
    rng = random.Random(20261224)
    for i in range(placebo):
        todo.append((f"placebo{i + 1}", rank(rng.sample([n for n in order if n not in ROCKS], 16)), [8, 16]))
    os.makedirs(out, exist_ok=True)
    with open(f"{out}/jobs.tsv", "w", encoding="utf-8") as jobs:
        for name, pack, ns in todo:
            for n in pack:
                assert n in order, f"{name}: {n} isn't one of the player's cards"
            rest = [n for n in order if n not in pack]
            none = rest[:len(spells)]
            for n in ns:
                if n > len(pack):
                    continue
                f = f"{out}/{name}_{n}.none.txt"
                body = [f"1 {c}" for c in none] + [f"{k} {c}" for c, k in lands]
                open(f, "w", encoding="utf-8").write(
                    f"Commander\n1 {commander}\n\nDeck\n" + "\n".join(body) + "\n")
                gone = none[len(spells) - n:]
                jobs.write(f"{name}_{n}\t{f}\t" + "/".join(f"{o}={c}" for o, c in zip(gone, pack)) + "\n")


main()
