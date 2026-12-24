#!/usr/bin/env python3
"""Writes data/theme_packs.tsv from the pack results of 24 Dec 2026 (SYNERGY_ROADMAP, Status).

  rows.py > data/theme_packs.tsv

A size that got a second try takes its gain from those games (research/data/synergy/gains_sim89), the
others from the screen (screen_sim89, one seed); the synergy column is always the screen's. Every row
is "null", and the script stops if a gain clears the bar, because then the status isn't its to give.
"""
import glob
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from synergy import contrasts, measure, merge, tally

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../..")
DATA = f"{ROOT}/research/data/synergy"
WHY = {
    "villains": "Villains that reward having other Villains around.",
    "spells": "Creatures and planeswalkers that grow or trigger when you cast noncreature spells, and cheap spells for them.",
    "artifacts": "Cards that count or use artifacts, with the mana rocks that already are artifacts.",
    "legends": "Cards that reward legendary permanents, and the strongest legends.",
    "counters": "Creatures that grow with power-ups and +1/+1 counters.",
    "big": "Creatures with power 4 or more, and the cards that need them.",
    "enters": "Cards that do something when they enter, with The Mind Stone to use them again.",
    "even": "Creatures with even costs, so that Thanos's power-up spares them or takes the rest.",
    "odd": "Creatures with odd costs, so that Thanos's power-up spares them or takes the rest.",
    "jace": "Cards that make a Jace token and make it stronger.",
}
HEAD = ("pack title kind why commander core support size cut gain gain_se synergy synergy_se "
        "tables games seeds sim status source").split()
Z = 2.64


def read(files):
    got = [tally(f) for f in sorted(files)]
    return got[0][0], merge([t for _, t in got]), len(got)


def swaps(text):
    return text.split(" out ")[1] if " out " in text else ""


second = dict(l.rstrip("\n").split("\t") for l in open(f"{DATA}/gains_sim89/swaps.tsv", encoding="utf-8"))
gains = read(glob.glob(f"{DATA}/gains_sim89/*.json"))
print("\t".join(HEAD))
for l in open(f"{ROOT}/research/tools/synergy/themes.tsv", encoding="utf-8"):
    if l[0] == "#" or not l.strip():
        continue
    theme, title, cards = l.rstrip("\n").split("\t")
    for size in (4, 8, 16):
        name = f"{theme}_{size}"
        if not os.path.exists(f"{DATA}/screen_sim89/{name}.json"):
            continue
        h, t, seeds = read([f"{DATA}/screen_sim89/{name}.json"])
        cs = contrasts(h)
        gain = [c for c in cs if c[0].startswith("GAIN")]
        if not gain:  # the list has the pack in full
            continue
        syn, use, job = cs[0], gain[0], open(f"{DATA}/screen_sim89/{name}.log", encoding="utf-8").read().strip().split("\t")[-1]
        g = t
        if name in second:
            gh, g, seeds = read(glob.glob(f"{DATA}/gains_sim89/*.json"))
            use, job = [c for c in contrasts(gh) if f"/{name}.gain.txt" in c[0]][0], second[name]
        for k, table in enumerate(("realistic", "stress")):
            m, se = measure(*g[k], *use[1:])
            s, sse = measure(*t[k], *syn[1:])
            if m >= Z * se:
                sys.exit(f"{name} gains at the {table} table: decide its status by hand")
            print("\t".join([theme, title, "theme", WHY[theme], "Thanos, the Mad Titan", cards, "", str(size), swaps(job),
                             f"{m:.2f}", f"{se:.2f}", f"{s:.2f}", f"{sse:.2f}", table,
                             str(int(g[k][1].sum())), str(seeds), str(h["sim"]), "null" if name in second else "screened", "research/SYNERGY_ROADMAP.md"]))
