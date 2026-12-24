#!/usr/bin/env python3
"""How much each nonland card of one deck is worth to it, from random shuffles.

  worth.py FILE... > thanos_worth.tsv      (all-pairs games of examples/synergy_lab)

Points of win rate a card adds when it is reached, against the deck's average card. The place in the
shuffled library is the treatment (SYNERGY_ROADMAP), so long games don't flatter a card. Weakest
first; packs.py --cuts reads the order. The errors come from the spread between files.
"""
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from synergy import LANDS, load

per = []
for f in sys.argv[1:]:
    h, table, _, order, w, depth = load(f)
    cards, s = h["cards"][0], h["slots"]
    reach = (depth[:, 0, 0][:, None] > np.arange(s)).mean(0)
    u = reach[np.argsort(order, axis=1)] - reach.mean()
    k = [i for i, c in enumerate(cards) if not c["types"] & LANDS]
    row = []
    for t in (0, 1):
        m = table == t
        x = np.hstack([u[m][:, k], np.ones((m.sum(), 1))])
        b = np.linalg.lstsq(x, w[m, 0, 0].astype(float), rcond=None)[0][:-1] * 100
        row.append(b - b.mean())
    per.append(row)
per = np.array(per)
each, both = per.mean(0), per.mean(1)
se = both.std(0, ddof=1) / len(per) ** 0.5
print("card\tworth\terror\trealistic\tstress")
for i in np.argsort(both.mean(0)):
    print(f"{cards[k[i]]['name']}\t{both.mean(0)[i]:+.2f}\t{se[i]:.2f}\t{each[0][i]:+.2f}\t{each[1][i]:+.2f}")
