#!/usr/bin/env python3
"""Turns research/tools/synergy/themes.tsv into jobs for examples/synergy_lab.

  packs.py <deck file> <pool file> <out dir> [theme ...] [--sizes 4,8,12,16] [--placebo N]

For each theme and size N, one line in jobs.tsv: name, deck, --split text, --variant texts, what the gain
deck puts in and cuts. Decks:

  none    the deck without any card of the theme's list: mana rocks, the deck's other cards by
          measured value, then the pool's spares by value (<name>.none.txt)
  pack    none with exactly the first N theme cards, in the slots of its N weakest cards (--split)
  list    the deck as it is (first --variant)
  gain    what a player would do: the deck plus those of the first N it lacks, for its weakest cards
          that aren't in the first N. Other theme cards it holds stay unless they are the weakest
          (second --variant, <name>.gain.txt). Left out when the deck has all N already.

none, pack and its halves measure synergy; gain minus list is the gain. Lands never change; mana rocks
and Saheeli (Brom's wish) are never cut from the list.

--placebo N: for each theme and size also N packs of random cards, creature for creature
and spell for spell with costs as close as the cards allow (seeded, so the same each time). They
have no gain deck. Printed: the worst difference in average cost.
"""
import json
import os
import random
import re
import sys

ROCKS = ["Sol Ring", "Arcane Signet", "The Mind Stone", "Thought Vessel"]
KEEP = ROCKS + ["Saheeli, Jewel of Avishkar"]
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
    unknown = set(only) - {t for t, _, _ in themes}
    assert not unknown, f"no such theme: {unknown}"
    creature = lambda n: "Creature" in by[n]["type_line"]
    cost = lambda n: by[n]["cmc"]

    def matched(pack, seed):
        """Random cards outside the theme, each of the type of the one it stands for and near its cost."""
        rng = random.Random(seed)
        free = [n for n in order if n not in pack and n not in ROCKS]
        got = {}
        for c in rng.sample(pack, len(pack)):
            same = [n for n in free if creature(n) == creature(c)]
            near = min(max(1, sorted(abs(cost(n) - cost(c)) for n in same)[min(3, len(same) - 1)]), 9)
            pick = rng.choice([n for n in same if abs(cost(n) - cost(c)) <= near])
            free.remove(pick)
            got[c] = pick
        return [got[c] for c in pack]

    def write(f, spells_):
        body = [f"1 {c}" for c in spells_] + [f"{k} {c}" for c, k in lands]
        open(f, "w", encoding="utf-8").write(f"Commander\n1 {commander}\n\nDeck\n" + "\n".join(body) + "\n")

    os.makedirs(out, exist_ok=True)
    worst = 0.0
    with open(f"{out}/jobs.tsv", "w", encoding="utf-8") as jobs:
        for t, _, c in themes:
            if only and t not in only:
                continue
            theme = c.split("|")
            for n in theme:
                assert n in order, f"{t}: {n} isn't one of the player's cards"
            for n in sizes:
                if n > len(theme):
                    continue
                packs = [(f"{t}_{n}", theme)]
                for i in range(placebo):
                    q = matched(theme[:n], f"{t} {n} {i}")
                    worst = max(worst, abs(sum(map(cost, q)) - sum(map(cost, theme[:n]))) / n)
                    packs.append((f"{t}_{n}_placebo{i + 1}", q))
                for name, pack in packs:
                    none = [x for x in order if x not in pack][:len(spells)]
                    write(f"{out}/{name}.none.txt", none)
                    swaps = "/".join(f"{o}={i}" for o, i in zip(none[len(spells) - n:], pack))
                    variants, change = [], ""
                    if pack is theme:
                        new = [x for x in theme[:n] if x not in spells]
                        weak = [x for x in reversed(order) if x in spells and x not in theme[:n] and x not in KEEP]
                        cut = weak[:len(new)]
                        if new and len(cut) == len(new):
                            write(f"{out}/{name}.gain.txt", [x for x in spells if x not in cut] + new)
                            variants = [f"deck={deck_file}", f"deck={out}/{name}.gain.txt"]
                            change = f"in {'|'.join(new)} out {'|'.join(cut)}"
                        else:
                            why = "the deck has all of them" if not new else "too few cards can go"
                            print(f"{name}: no gain deck, {why}")
                    jobs.write("\t".join([name, f"{out}/{name}.none.txt", swaps, ";".join(variants), change]) + "\n")
    if placebo:
        print(f"placebos: average cost off by at most {worst:.2f}")


main()
