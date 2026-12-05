#!/usr/bin/env python3
"""Campaign stage-2 values (old engine) against the same cards and seeds on the merged engine."""
import csv, math, os, sys
SP = os.path.dirname(os.path.abspath(__file__))
base = "/home/user/Project/research/data/campaign_6a0cd97/s2"
def rd(p):
    rows = [l for l in open(p) if not l.startswith("#")]
    return {r["card"]: (float(r["value"]), float(r["se"])) for r in csv.DictReader(rows, delimiter="\t")}
allx = []
for d in sys.argv[1:]:
    a, b = rd(f"{base}/{d}.tsv"), rd(f"{SP}/shift/{d}.tsv")
    common = [c for c in a if c in b]
    xs = [(a[c][0], b[c][0], a[c][1], b[c][1], c) for c in common]
    allx += [(d,) + x for x in xs]
    n = len(xs); mx = sum(x[0] for x in xs) / n; my = sum(x[1] for x in xs) / n
    cov = sum((x[0] - mx) * (x[1] - my) for x in xs); vx = sum((x[0] - mx) ** 2 for x in xs); vy = sum((x[1] - my) ** 2 for x in xs)
    diffs = [x[1] - x[0] for x in xs]
    sd = math.sqrt(sum((v - (my - mx)) ** 2 for v in diffs) / n)
    noise = math.sqrt(sum(x[2] ** 2 + x[3] ** 2 for x in xs) / n)
    print(f"{d}: {n} cards; corr {cov / math.sqrt(vx * vy):.2f}; mean old {mx:+.2f} new {my:+.2f}; sd of change {sd:.2f} (unpaired noise would be {noise:.2f}); sd of values old {math.sqrt(vx / n):.2f}")
    big = sorted(xs, key=lambda x: -abs(x[1] - x[0]))[:8]
    for o, nw, so, sn, c in big:
        print(f"    {c:36} {o:+.1f} -> {nw:+.1f}  (z {(nw - o) / math.sqrt(so * so + sn * sn):+.1f})")
