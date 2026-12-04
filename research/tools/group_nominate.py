#!/usr/bin/env python3
"""Card groups to test, nominated from data (research/ROADMAP.md, "Cards that gain value
together"). Nomination only: a group counts after `group_measure` (2x2 on the same games)
in every deck where its cards are legal, by the rule fixed there (interaction positive in
at least two thirds of those decks, pooled interaction >= 3 se, confirmed on fresh games).

    group_nominate.py <mechanics.tsv> <decks dir> <campaign dir> <out.tsv> [--z 2.5] [--max 20]

<mechanics.tsv> is `examples/card_mechanics` output (the rules-text reader's payoff and
enabler readings); <campaign dir> holds s1/ (and s2/ if done) `measure_commander` TSVs.

Evidence: a payoff card whose value across decks rises with the deck's count of enablers
for its mechanic (weighted least squares of its per-deck value on the enabler count, the
card itself left out; slope z >= --z, at least 8 decks). Group: that payoff (A) and the
two enablers (B) that feed the mechanic most clearly, then legal in the most decks where
the payoff is legal, then best campaign average. A card is legal in a deck when the campaign measured it there.
"""
import csv
import math
import os
import re
import sys
from collections import defaultdict


def opts(argv):
    pos, o, i = [], {}, 0
    while i < len(argv):
        if argv[i].startswith("--"):
            o[argv[i][2:]] = argv[i + 1]
            i += 2
        else:
            pos.append(argv[i])
            i += 1
    return pos, o


def read_values(campaign):
    """card -> deck -> (value, se), stages pooled by inverse variance."""
    acc = defaultdict(lambda: defaultdict(list))
    for stage in ("s1", "s2"):
        d = os.path.join(campaign, stage)
        if not os.path.isdir(d):
            continue
        for f in sorted(os.listdir(d)):
            if not f.endswith(".tsv"):
                continue
            with open(os.path.join(d, f)) as fh:
                rows = [l for l in fh if not l.startswith("#")]
            for r in csv.DictReader(rows, delimiter="\t"):
                acc[r["card"]][f[:-4]].append((float(r["value"]), float(r["se"])))
    out = defaultdict(dict)
    for card, decks in acc.items():
        for deck, vs in decks.items():
            w = [1 / max(s, 0.05) ** 2 for _, s in vs]
            out[card][deck] = (sum(wi * v for wi, (v, _) in zip(w, vs)) / sum(w), math.sqrt(1 / sum(w)))
    return out


def deck_cards(path):
    out = {}
    for line in open(path):
        m = re.match(r"^(\d+)\s+(.+)$", line.strip())
        if m:
            out[m.group(2)] = int(m.group(1))
    return out


def main():
    pos, o = opts(sys.argv[1:])
    if len(pos) < 4:
        sys.exit(__doc__)
    mech, decks_dir, campaign, out = pos
    zmin, nmax = float(o.get("z", 2.5)), int(o.get("max", 20))
    pay, feed = defaultdict(dict), defaultdict(dict)
    for r in csv.DictReader(open(mech), delimiter="\t"):
        if float(r["payoff"]) >= 0.75:
            pay[r["card"]][r["mechanic"]] = float(r["payoff"])
        if float(r["feeds"]) > 0:
            feed[r["card"]][r["mechanic"]] = float(r["feeds"])
    vals = read_values(campaign)
    decks = {d: deck_cards(os.path.join(decks_dir, d + ".txt"))
             for d in {d for v in vals.values() for d in v}}

    def enablers(d, m, minus):
        return sum(n * feed[c].get(m, 0) for c, n in decks[d].items() if c != minus)

    def average(card):
        xs = list(vals[card].values())
        w = [1 / max(s, 0.05) ** 2 for _, s in xs]
        return sum(wi * v for wi, (v, _) in zip(w, xs)) / sum(w)

    found = []
    for card, ms in pay.items():
        if len(vals.get(card, {})) < 8:
            continue
        for m in ms:
            xs = [(enablers(d, m, card), v, s) for d, (v, s) in vals[card].items()]
            w = [1 / max(s, 0.1) ** 2 for _, _, s in xs]
            sw = sum(w)
            mx = sum(wi * x for wi, (x, _, _) in zip(w, xs)) / sw
            my = sum(wi * y for wi, (_, y, _) in zip(w, xs)) / sw
            sxx = sum(wi * (x - mx) ** 2 for wi, (x, _, _) in zip(w, xs))
            if sxx <= 0:
                continue
            b = sum(wi * (x - mx) * (y - my) for wi, (x, y, _) in zip(w, xs)) / sxx
            z = b / math.sqrt(1 / sxx)
            if z >= zmin:
                found.append((z, card, m, b, len(xs)))
    found.sort(reverse=True)
    rows = []
    for z, card, m, b, k in found[:nmax]:
        legal = set(vals[card])
        cands = [c for c in feed if feed[c].get(m, 0) >= 0.7 and c != card and c in vals]
        cands.sort(key=lambda c: (-feed[c][m], -len(legal & set(vals[c])), -average(c)))
        group_b = cands[:2]
        both = sorted(legal.intersection(*[set(vals[c]) for c in group_b])) if group_b else []
        rows.append(dict(
            payoff=card, mechanic=m, slope=f"{b:+.3f}", z=f"{z:+.1f}", decks_seen=k,
            enablers=" | ".join(group_b), legal_decks=len(both), decks=" ".join(both),
        ))
    with open(out, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=list(rows[0]) if rows else ["payoff"], delimiter="\t")
        w.writeheader()
        w.writerows(rows)
    print(f"{len(found)} payoff/mechanic pairs at z >= {zmin}; {len(rows)} groups written to {out}")


if __name__ == "__main__":
    main()
