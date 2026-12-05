#!/usr/bin/env python3
"""Fits the bots' win predictor (`ai::win_score`) from `examples/win_fit` positions.

    python3 research/tools/win_fit.py <positions.tsv> [first round] [last round]

A conditional logit: among the players alive at the start of a round, the chance each one
goes on to win is softmax(features . coefficients). Games are split five to one into
fitting and held-out games (by game number); the held-out part reports how often each
model names the eventual winner, by round, and its log-loss. Models: the coefficients in
the code today, the same five terms refitted, all the terms, and all the terms with
separate coefficients early (to round `SPLIT`, default 6) and late. Needs numpy.
"""
import sys
import numpy as np

OLD = {"life": 0.0893, "hand": 0.0779, "power": 0.0391, "lands": 0.1328, "board": 0.0363}
SPLIT = 6


def load(path, lo, hi):
    with open(path) as f:
        names = f.readline().rstrip("\n").split("\t")[5:]
        rows = np.loadtxt(f, delimiter="\t")
    rows = rows[(rows[:, 1] >= lo) & (rows[:, 1] <= hi)]
    # Groups: one game and round; padded to four players.
    key = rows[:, 0].astype(np.int64) * 1000 + rows[:, 1].astype(np.int64)
    order = np.argsort(key, kind="stable")
    rows, key = rows[order], key[order]
    uniq, start, count = np.unique(key, return_index=True, return_counts=True)
    k = rows.shape[1] - 5
    x = np.zeros((len(uniq), 4, k))
    y = np.zeros((len(uniq), 4))
    m = np.zeros((len(uniq), 4), dtype=bool)
    for j in range(4):
        has = count > j
        idx = start[has] + j
        x[has, j] = rows[idx, 5:]
        y[has, j] = rows[idx, 4]
        m[has, j] = True
    game = (uniq // 1000).astype(np.int64)
    rnd = (uniq % 1000).astype(np.int64)
    # Only positions with two or more players alive and a winner among them.
    ok = (count >= 2) & (y.sum(1) == 1)
    return names, x[ok], y[ok], m[ok], game[ok], rnd[ok]


def probs(x, m, b):
    s = x @ b
    s = np.where(m, s, -1e30)
    s -= s.max(1, keepdims=True)
    e = np.exp(s) * m
    return e / e.sum(1, keepdims=True)


def fit(x, y, m, ridge=1e-6):
    b = np.zeros(x.shape[2])
    for _ in range(50):
        p = probs(x, m, b)
        g = ((y - p)[:, :, None] * x).sum((0, 1)) - ridge * b
        xb = (p[:, :, None] * x).sum(1)
        h = np.einsum("gi,gij,gik->jk", p, x, x) - xb.T @ xb + ridge * np.eye(len(b))
        step = np.linalg.solve(h, g)
        b += step
        if np.abs(step).max() < 1e-7:
            break
    return b


def score(x, y, m, b, rnd):
    p = probs(x, m, b)
    hit = (p.argmax(1) == y.argmax(1))
    ll = -np.log((p * y).sum(1).clip(1e-12))
    by = {r: (hit[rnd == r].mean(), ll[rnd == r].mean(), int((rnd == r).sum())) for r in sorted(set(rnd))}
    return hit.mean(), ll.mean(), by


def main():
    path = sys.argv[1]
    lo = int(sys.argv[2]) if len(sys.argv) > 2 else 3
    hi = int(sys.argv[3]) if len(sys.argv) > 3 else 12
    names, x, y, m, game, rnd = load(path, lo, hi)
    test = game % 6 == 0
    tr = ~test
    print(f"{len(game)} positions (rounds {lo}-{hi}), {len(set(game))} games; held out: {int(test.sum())} positions")
    old = np.array([OLD.get(n, 0.0) for n in names])
    five = [i for i, n in enumerate(names) if n in OLD]
    models = {"today's coefficients": (x, old)}
    b5 = np.zeros(len(names))
    b5[five] = fit(x[tr][:, :, five], y[tr], m[tr])
    models["same five terms, refitted"] = (x, b5)
    ball = fit(x[tr], y[tr], m[tr])
    models["all terms"] = (x, ball)
    # Early and late coefficients: the features twice, one copy zeroed by round.
    early = (rnd <= SPLIT)[:, None, None]
    x2 = np.concatenate([x * early, x * ~early], axis=2)
    b2 = fit(x2[tr], y[tr], m[tr])
    models[f"all terms, early (to round {SPLIT}) and late"] = (x2, b2)
    print("\nheld-out games: names the winner / log-loss")
    for name, (xx, b) in models.items():
        acc, ll, by = score(xx[test], y[test], m[test], b, rnd[test])
        rounds = " ".join(f"r{r}:{a * 100:.0f}" for r, (a, _, _) in by.items())
        print(f"  {name:45s} {acc * 100:5.1f}%  {ll:.4f}   {rounds}")
    print("\ncoefficients")
    print("  term        today    five    all     early   late")
    for i, n in enumerate(names):
        print(f"  {n:10s} {old[i]:7.4f} {b5[i]:7.4f} {ball[i]:7.4f} {b2[i]:7.4f} {b2[len(names) + i]:7.4f}")


if __name__ == "__main__":
    main()
