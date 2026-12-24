#!/usr/bin/env python3
"""Are two campaigns' card values on the same scale? How much bigger a card's true worth is in each
older campaign than in the reference, against the table and against the peer field.

    campaign_scale.py <reference commit> <other commit>... [--not-decks league_]

A plain regression of one campaign's values on another's gives too small a slope, because both are
noisy. Here every slope is a ratio of covariances with third campaigns (instrumental variables):
their games are independent, so the noise drops out, and no reported error is used:
    slope of B on the reference A = sum over C of cov(B, C) / sum over C of cov(A, C)
within decks, over the cards every campaign measured. Stage 1 only: later stages measure cards picked
for their stage 1 values. Two campaigns with the same typical baseline cards (ec72db5 and 07f4923)
aren't used as each other's C. `--not-decks PREFIX`
leaves out decks whose list changed between the campaigns. The interval resamples decks. Needs at least 3 campaigns.
"""
import os
import random
import sys
from collections import defaultdict

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from results import load  # noqa: E402

ALIAS = {"owner_Thanos_S6": "owner_Thanos_75"}
SAME_BASELINE = [{"ec72db5", "07f4923"}]


def main():
    args, skip = sys.argv[1:], None
    if "--not-decks" in args:
        i = args.index("--not-decks")
        skip = args[i + 1]
        del args[i:i + 2]
    ref, *others = args
    camps = [ref] + others
    if len(camps) < 3:
        sys.exit(__doc__)
    vals = defaultdict(dict)
    for r in load():
        if r["kind"] == "card_value" and r["stage"] == "1" and r["commit"] in camps and not (skip and r["deck"].startswith(skip)):
            for part in ("table", "peer"):
                if r[part + "_se"] and float(r[part + "_se"]) > 0:
                    key = (ALIAS.get(r["deck"], r["deck"]), r["subject"])
                    vals[(r["commit"], part)][key] = float(r[part + "_value"])
    random.seed(1)
    for part in ("table", "peer"):
        keys = set.intersection(*[set(vals[(c, part)]) for c in camps])
        by_deck = defaultdict(list)
        for k in keys:
            by_deck[k[0]].append(k)
        cov = {}
        for d, kk in by_deck.items():
            x = {}
            for c in camps:
                v = [vals[(c, part)][k] for k in kk]
                m = sum(v) / len(v)
                x[c] = [a - m for a in v]
            for a in camps:
                for b in camps:
                    cov[(d, a, b)] = sum(p * q for p, q in zip(x[a], x[b]))
        decks = sorted(by_deck)
        print(f"{part}: {len(keys)} values in {len(decks)} decks")
        for b in others:
            third = [c for c in camps if c not in (ref, b) and {b, c} not in SAME_BASELINE]

            def slope(ds):
                return (sum(cov[(d, b, c)] for d in ds for c in third)
                        / sum(cov[(d, ref, c)] for d in ds for c in third))
            boot = sorted(slope(random.choices(decks, k=len(decks))) for _ in range(1000))
            print(f"  {b}: {slope(decks):.2f} times {ref} (95% {boot[25]:.2f} to {boot[974]:.2f})")


if __name__ == "__main__":
    main()
