#!/usr/bin/env python3
"""Fits a learned permanent value from `examples/perm_worth` rows
(research/ai/learned-evaluator.md).

    python3 research/tools/perm_worth_fit.py <rows.tsv>... [--late 7]

Target: worth = (base_ctrl - gone_ctrl) / reps, how much more often the controller wins
with the permanent than with it exiled (paired play-outs). Least squares on held-in games
(game numbers made unique per file; one game in five held out), early (round < --late) and
late separately. Compared on the held-out rows:

  pv     a + b * perm_value                    (today's value, rescaled)
  parts  a + the parts (creature .. noncreature) (the learned value)
  both   parts + perm_value

Reports held-out mean squared error, R^2, and the difference to `pv` with a standard error
clustered by game, then the fitted coefficients (in win-chance points per unit) and, for
`parts`, the value in perm_value units (scaled by `pv`'s slope).
"""
import sys
import numpy as np

PARTS = ["creatures", "power", "toughness", "kw", "evasive_p", "engine", "pw", "rocks",
         "cmdr", "tokens", "locked", "noncreature"]


def load(paths):
    rows, names = [], None
    for fi, p in enumerate(paths):
        with open(p) as f:
            head = f.readline().rstrip("\n").split("\t")
            for line in f:
                c = line.rstrip("\n").split("\t")
                if len(c) != len(head):
                    continue
                d = dict(zip(head, c))
                d["game"] = int(d["game"]) + fi * 1_000_000
                rows.append(d)
        names = head
    return rows


def design(rows, cols):
    X = np.array([[1.0] + [float(r[c]) for c in cols] for r in rows])
    return X


def wls(X, y, w, l2=1e-6):
    W = w[:, None]
    A = X.T @ (W * X) + l2 * np.eye(X.shape[1])
    return np.linalg.solve(A, X.T @ (w * y))


def main():
    args = sys.argv[1:]
    late = 7
    if "--late" in args:
        i = args.index("--late")
        late = int(args[i + 1])
        del args[i:i + 2]
    rows = load(args)
    y = np.array([(float(r["base_ctrl"]) - float(r["gone_ctrl"])) / float(r["reps"]) for r in rows])
    w = np.array([float(r["reps"]) for r in rows])
    game = np.array([r["game"] for r in rows])
    rnd = np.array([int(r["round"]) for r in rows])
    test = (game % 5) == 4
    print(f"rows {len(rows)} (held-out {test.sum()}), games {len(set(game))}, "
          f"mean worth {100 * y.mean():+.2f} pts")
    models = {"pv": ["pv"], "parts": PARTS, "both": PARTS + ["pv"]}
    for band, sel in (("early", rnd < late), ("late", rnd >= late), ("all", rnd > 0)):
        tr, te = sel & ~test, sel & test
        if te.sum() < 20:
            continue
        print(f"\n== {band}: fit {tr.sum()}, held-out {te.sum()}")
        err = {}
        coefs = {}
        base_var = np.average((y[te] - np.average(y[tr], weights=w[tr])) ** 2, weights=w[te])
        for name, cols in models.items():
            b = wls(design([rows[i] for i in np.where(tr)[0]], cols), y[tr], w[tr])
            pred = design([rows[i] for i in np.where(te)[0]], cols) @ b
            e = (y[te] - pred) ** 2
            err[name] = e
            coefs[name] = (cols, b)
            mse = np.average(e, weights=w[te])
            print(f"  {name:6s} mse {mse:.5f}  R^2 {1 - mse / base_var:+.4f}")
        g = game[te]
        for name in ("parts", "both"):
            d = err[name] - err["pv"]
            # Clustered by game.
            ug = np.unique(g)
            per = np.array([d[g == u].sum() for u in ug])
            mean = per.sum() / len(d)
            se = per.std(ddof=1) * np.sqrt(len(ug)) / len(d)
            print(f"  {name} - pv: mse {mean:+.5f} +- {se:.5f} (negative = better)")
        cols, b = coefs["pv"]
        slope = b[1]
        print(f"  pv: worth = {100 * b[0]:+.2f} + {100 * slope:+.3f} pts per perm_value point")
        cols, b = coefs["parts"]
        print("  parts (pts per unit; in perm_value units):")
        for c, v in zip(["const"] + cols, b):
            conv = v / slope if slope > 1e-6 and c != "const" else float("nan")
            print(f"    {c:12s} {100 * v:+7.3f}  ({conv:+.3f})")


if __name__ == "__main__":
    main()
