#!/usr/bin/env python3
"""Paired value-file comparison from builder_bench dumps (BENCH_DUMP), same seed per pair.

    values_compare.py <dir> <base prefix> <arm prefix> <seed>...

Per seed: mean over decks of (arm win rate - base win rate) in points, and how many decks
changed (card lists differ). Then the mean of the per-seed means ± its standard error.
"""
import statistics as st, sys

d, base, arm, seeds = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]


def load(p):
    out = []
    for l in open(p):
        f = l.rstrip("\n").split("\t")
        out.append((f[0], float(f[1]), f[3] if len(f) > 3 else ""))
    return out


means = []
for s in seeds:
    b, a = load(f"{d}/{base}{s}.dump.tsv"), load(f"{d}/{arm}{s}.dump.tsv")
    assert [x[0] for x in b] == [x[0] for x in a], s
    diffs = [(y[1] - x[1]) * 100 for x, y in zip(b, a)]
    ch = sum(x[2] != y[2] for x, y in zip(b, a))
    m = sum(diffs) / len(diffs)
    means.append(m)
    print(f"seed {s}: {m:+.2f} ({ch} of {len(b)} decks changed)")
m = st.mean(means)
se = st.stdev(means) / len(means) ** 0.5 if len(means) > 1 else float("nan")
print(f"{arm} vs {base}: {m:+.2f} ± {se:.2f} over {len(means)} seeds (z {m / se:.2f})")
