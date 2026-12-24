#!/usr/bin/env python3
"""Judge swaps across several kinds of table instead of one (research/METHODOLOGY.md section 4a).

    swap_scenarios.py NAME=WEIGHT:FILE[,FILE...] ... [--group PREFIX,...] [--top N]

Each FILE is a `pod_compare` output: the same first deck and the same changed decks in every
file, each scenario on its own seeds. Several files of one scenario are averaged. A scenario's
WEIGHT is how likely you think that kind of table is (0 = a stress test: shown, not averaged).

Prints
  1. per scenario: the base deck's win rate and how much the swaps truly differ (SD of their
     gains, noise removed);
  2. per pair of scenarios: the correlation of the true gains (noise removed, so 1.0 = the same
     ranking) and the slope (how much bigger a gain in one is in the other);
  3. per swap: its gain in each scenario, the weighted mean +- se and the lowest scenario.
`--group o,x`: decks whose file names start with these are different kinds of swap (another card
cut or added); 1 and 2 compare them within their kind.

The noise removed is that of comparing two swaps, not the printed +-: every gain shares the base
deck's luck, which cancels between swaps. With two or more files for a scenario it is measured
from their disagreement; with one it is taken from the printed +-, which is a little too big.
A swap picked from this list still has to be confirmed on fresh seeds (winner's curse).
"""
import math
import os
import re
import statistics as st
import sys

ROW = re.compile(r"\s*([\d.]+)%\s+([+-][\d.]+) ± ([\d.]+) vs the first\s+(\S.*?)(?:  \(loaded.*)?$")


def read(path):
    """{deck: (gain, se)} and the base deck's win rate."""
    out, base = {}, None
    for line in open(path, encoding="utf-8"):
        m = ROW.match(line)
        if not m:
            continue
        if base is None:
            base = float(m[1])
            continue
        out[os.path.basename(m[4]).removesuffix(".txt")] = (float(m[2]), float(m[3]))
    if base is None or not out:
        sys.exit(f"{path}: no pod_compare results")
    return out, base


def cov(x, y):
    mx, my = st.mean(x), st.mean(y)
    return sum((a - mx) * (b - my) for a, b in zip(x, y)) / (len(x) - 1)


def main():
    a = sys.argv[1:]
    top, groups = 0, [""]
    for flag in ("--top", "--group"):
        if flag in a:
            i = a.index(flag)
            if flag == "--top":
                top = int(a[i + 1])
            else:
                groups = a[i + 1].split(",")
            del a[i:i + 2]
    if not a:
        sys.exit(__doc__)
    runs, weight, base = {}, {}, {}
    for spec in a:
        name, rest = spec.split("=", 1)
        w, files = rest.split(":", 1)
        got = [read(f) for f in files.split(",")]
        runs[name], weight[name] = [g[0] for g in got], float(w)
        base[name] = st.mean(g[1] for g in got)
    names = list(runs)
    decks = [d for d in runs[names[0]][0] if all(d in r for n in names for r in runs[n])]
    group = {d: next((g for g in groups if d.startswith(g)), None) for d in decks}
    gain = {n: {d: st.mean(r[d][0] for r in runs[n]) for d in decks} for n in names}
    se = {n: {d: math.sqrt(sum(r[d][1] ** 2 for r in runs[n])) / len(runs[n]) for d in decks}
          for n in names}

    def centred(values):
        out = []
        for g in groups:
            ds = [d for d in decks if group[d] == g]
            if ds:
                m = st.mean(values[d] for d in ds)
                out += [(d, values[d] - m) for d in ds]
        out.sort()
        return [v for _, v in out]

    true = {}
    for n in names:
        rs = [centred({d: r[d][0] for d in decks}) for r in runs[n]]
        if len(rs) > 1:
            pairs = [cov(x, y) for i, x in enumerate(rs) for y in rs[i + 1:]]
            true[n] = st.mean(pairs)
        else:
            true[n] = st.variance(rs[0]) - st.mean(se[n][d] ** 2 for d in decks)
        true[n] = max(true[n], 0.0)
        print(f"{n:<12} weight {weight[n]:g}  base deck {base[n]:5.2f}%  true SD of the swaps "
              f"{math.sqrt(true[n]):.2f}  (+- {st.median(se[n].values()):.2f} each)")
    print()
    for i, x in enumerate(names):
        for y in names[i + 1:]:
            c = cov(centred(gain[x]), centred(gain[y]))
            if true[x] > 0 and true[y] > 0:
                print(f"{x} ~ {y}: true correlation {c / math.sqrt(true[x] * true[y]):.2f}, "
                      f"slope {c / true[x]:.2f}")
            else:
                print(f"{x} ~ {y}: the swaps of one don't differ beyond noise")
    total = sum(weight.values())
    if total <= 0:
        return
    print("\n" + " " * 28 + "".join(f"{n[:9]:>10}" for n in names) + "      mean +- se   lowest")

    def mean(d):
        return sum(weight[n] * gain[n][d] for n in names) / total

    order = sorted(decks, key=mean, reverse=True)
    for d in order[:top] if top else order:
        s = math.sqrt(sum((weight[n] * se[n][d]) ** 2 for n in names)) / total
        print(f"{d[:27]:<28}" + "".join(f"{gain[n][d]:+10.2f}" for n in names)
              + f"   {mean(d):+6.2f} +- {s:.2f}   {min(gain[n][d] for n in names):+.2f}")


if __name__ == "__main__":
    main()
