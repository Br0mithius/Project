#!/usr/bin/env python3
"""How close the pick helper's quick estimate (src/picks.rs) comes to played-out swaps.

    check.py <pick_gains binary>        (run from the repository root)

Prints, for each measured set, the correlation, the slope of the played gain on the estimate
(1 = the estimate's size is right; QUICK_SCALE is already in it) and the error left over
(QUICK_SD). Run it again when the shipped card values change."""
import math
import statistics as st
import subprocess
import sys
import tempfile

DECK = "league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt"


def rows(path):
    with open(path, encoding="utf-8") as f:
        next(f)
        return [line.rstrip("\n").split("\t") for line in f]


def estimate(lines, *flags):
    with tempfile.NamedTemporaryFile("w", suffix=".txt", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")
        f.flush()
        out = subprocess.run([sys.argv[1], "data", DECK, f.name, *flags], check=True,
                             capture_output=True, text=True).stdout
    return [line.split("\t") for line in out.splitlines()]


def report(name, est, played, se):
    mx, my = st.mean(est), st.mean(played)
    sxy = sum((x - mx) * (y - my) for x, y in zip(est, played))
    vx, vy = sum((x - mx) ** 2 for x in est), sum((y - my) ** 2 for y in played)
    noise = st.mean(s * s for s in se)
    # Spread left around the estimate, the games' own noise taken out. A constant shift
    # (another card was replaced) changes no choice, so it is taken out too.
    left = st.pvariance([y - x for x, y in zip(est, played)]) - noise
    print(f"{name:<34} n {len(est):>3}  r {sxy / math.sqrt(vx * vy):.2f}  slope {sxy / vx:.2f}"
          f"  shift {my - mx:+.2f}  error {math.sqrt(max(left, 0)):.2f}")


swaps = rows("research/picks/swaps_2026-12-23.tsv")
est = [float(r[2]) for r in estimate([f"{r[0]}\t{r[1]}" for r in swaps], "--swaps")]
t, p = [float(r[2]) for r in swaps], [float(r[4]) for r in swaps]
ts, ps = [float(r[3]) for r in swaps], [float(r[5]) for r in swaps]
mix = [(a + b) / 2 for a, b in zip(t, p)]
mixs = [math.hypot(a, b) / 2 for a, b in zip(ts, ps)]
for name, y, s in (("106 swaps, table and peer field", mix, mixs), ("  next table only", t, ts),
                   ("  peer field only", p, ps)):
    report(name, est, y, s)
for label, keep in (("  a deck card cut", lambda r: r[1] == "Kree Sentinel"),
                    ("  a spare card added", lambda r: r[1] != "Kree Sentinel")):
    i = [k for k, r in enumerate(swaps) if keep(r)]
    report(label, [est[k] for k in i], [mix[k] for k in i], [mixs[k] for k in i])
offers = rows("research/picks/offers_2026-12-14.tsv")
got = {r[0]: r for r in estimate([r[0] for r in offers])}
offers = [r for r in offers if r[0] in got and got[r[0]][3] == "Values"]
x = [float(got[r[0]][1]) for r in offers]
y = [float(r[1]) for r in offers]
report("408 cards on offer, 14 Dec table", x, y, [float(r[2]) for r in offers])
order = sorted(range(len(x)), key=lambda k: -x[k])
for n in (8, 20):
    top = order[:n]
    print(f"  best {n} by estimate: estimated {st.mean(x[k] for k in top):+.2f}, "
          f"played {st.mean(y[k] for k in top):+.2f}, all cards played {st.mean(y):+.2f}")
