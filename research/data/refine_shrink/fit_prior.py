"""Fit swap gain against value difference (swaps.tsv): how well card values predict a
single swap's in-deck gain, and how much of the miss is beyond game noise."""
import csv, sys
rows = [r for r in csv.reader((l for l in open(sys.argv[1] if len(sys.argv) > 1 else "swaps.tsv") if not l.startswith("#")), delimiter="\t")][1:]
for col in ("pod", "field"):
    i = {"pod": 6, "field": 8}[col]
    xs = [float(r[2]) - float(r[4]) for r in rows]
    ys = [float(r[i]) for r in rows]
    ses = [float(r[i + 1]) for r in rows]
    n = len(xs); mx = sum(xs) / n; my = sum(ys) / n
    sxx = sum((x - mx) ** 2 for x in xs); syy = sum((y - my) ** 2 for y in ys)
    sxy = sum((x - mx) * (y - my) for x, y in zip(xs, ys))
    b = sxy / sxx; a = my - b * mx
    rv = sum((y - a - b * x) ** 2 for x, y in zip(xs, ys)) / (n - 2)
    noise = sum(s * s for s in ses) / n
    print(f"{col}: n {n} corr {sxy / (sxx * syy) ** 0.5:.2f} slope {b:.2f} ± {(rv / sxx) ** 0.5:.2f} "
          f"intercept {a:+.2f} residual var {rv:.3f} noise {noise:.3f} beyond noise {rv - noise:.3f}")
