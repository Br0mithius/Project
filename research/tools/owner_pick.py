#!/usr/bin/env python3
"""The owner's stages of a card-value campaign: which cards of the owner's pool get more games.

    owner_pick.py pool <campaign dir> <deck> <out dir>
    owner_pick.py contenders <campaign dir> <deck> <out dir> <values tsv> [--within 0.5] [--max 30]
                             [--also <names file>]

The owner's deck is where the last campaigns failed their gate: its last slots are near ties, and
the draft can only use cards he owns.

pool        every nonland card of the deck and of the owner's pool (inputs/collection.txt) that
            stage 1 measured in the deck.
contenders  those whose exported value lies within `--within` points of the deck's cut line (the
            K-th best value, K = the deck's own spells), nearest first, at most `--max`; plus every
            card of `--also` (one name per line: cards by which the old values' draft, the new
            values' draft and the tested list differ), which are never cut by `--max`. The draft
            picks some cards for their role, not their rank, so a cut line alone misses them.
Writes <out dir>/<deck>.txt.
"""
import csv
import os
import re
import sys


def names(path):
    """Card names of a "count name [(SET) number]" list or a plain list of names."""
    out = []
    for l in open(path):
        l = l.strip()
        if not l or l.startswith("#"):
            continue
        m = re.match(r"\d+\s+(.+?)(\s+\([A-Z0-9]+\)\s*\S*)?$", l)
        out.append(m.group(1) if m else l)
    return out


def main():
    a = sys.argv[1:]
    opt = {}
    while any(x.startswith("--") for x in a):
        i = next(i for i, x in enumerate(a) if x.startswith("--"))
        opt[a[i][2:]] = a[i + 1]
        del a[i:i + 2]
    mode, camp, deck, out = a[:4]
    with open(os.path.join(camp, "s1", deck + ".tsv")) as f:
        measured = {r["card"]: r["kind"] for r in csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t")}
    pool = set(names(os.path.join(camp, "inputs", "collection.txt")))
    own = {c for c, k in measured.items() if k == "own"}
    cards = {c for c in measured if c in own or c in pool}
    if mode == "pool":
        picks = sorted(cards)
    elif mode == "contenders":
        value = {}
        for l in open(a[4]):
            f = l.rstrip("\n").split("\t")
            if len(f) > 3 and f[1].endswith(f"({deck})") and f[0] in cards:
                value[f[0]] = float(f[2])
        if not own <= set(value):
            sys.exit(f"no exported value for {sorted(own - set(value))}")
        cut = sorted(value.values(), reverse=True)[len(own) - 1]
        near = sorted((abs(v - cut), c) for c, v in value.items() if abs(v - cut) <= float(opt.get("within", 0.5)))
        picks = [c for _, c in near[: int(opt.get("max", 30))]]
        if "also" in opt:
            extra = names(opt["also"])
            if set(extra) - set(measured):
                sys.exit(f"not measured in {deck}: {sorted(set(extra) - set(measured))}")
            picks += [c for c in extra if c not in picks]
        print(f"cut line {cut:.3f} (value {len(own)} of {len(value)}), {len(near)} within reach")
    else:
        sys.exit(__doc__)
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, deck + ".txt"), "w") as f:
        f.write("".join(c + "\n" for c in picks))
    print(f"{deck}: {len(picks)} cards ({len(own & set(picks))} own)")


if __name__ == "__main__":
    main()
