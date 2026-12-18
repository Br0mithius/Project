#!/usr/bin/env python3
"""Fits a learned permanent value from `examples/value_fit` positions
(research/ai/learned-evaluator.md).

    python3 research/tools/value_fit.py <positions.tsv>... [--rounds LO-HI] [--split 6]

A conditional logit, as `win_fit.py`: among the players alive at the start of a round, the
chance each one goes on to win is softmax(features . coefficients). Games split five to one
into fitting and held-out games (by file and game number). Models compared on the held-out
games (log-loss and how often the model names the eventual winner):

  base5  life, hand, power, lands and the board's `perm_value` (today's predictor's terms)
  full   every feature (the board split into its parts, plus pv)
  parts  every feature but pv (the learned value alone)

Each fitted early (to round --split) and late separately. Prints the coefficients of the
best model, and the learned permanent value they imply: the per-permanent terms
(creatures..pv) scaled so that its mean over the positions' permanents matches pv's.
Needs numpy only (Newton's method).
"""
import sys
import numpy as np


def load(paths, lo, hi):
    names, blocks = None, []
    for fi, p in enumerate(paths):
        with open(p) as f:
            names = f.readline().rstrip("\n").split("\t")[5:]
            r = np.loadtxt(f, delimiter="\t", ndmin=2)
        r[:, 0] += fi * 1_000_000
        blocks.append(r)
    rows = np.vstack(blocks)
    rows = rows[(rows[:, 1] >= lo) & (rows[:, 1] <= hi)]
    return names, rows


def groups(rows, k):
    key = rows[:, 0].astype(np.int64) * 1000 + rows[:, 1].astype(np.int64)
    order = np.argsort(key, kind="stable")
    rows, key = rows[order], key[order]
    uniq, start, count = np.unique(key, return_index=True, return_counts=True)
    n = len(uniq)
    X = np.zeros((n, 4, k))
    Y = np.zeros((n, 4))
    M = np.zeros((n, 4), bool)
    for j in range(4):
        sel = count > j
        idx = start[sel] + j
        X[sel, j] = rows[idx, 5:]
        Y[sel, j] = rows[idx, 4]
        M[sel, j] = True
    keep = Y.sum(1) == 1  # a winner among the living (no draws)
    game = (uniq // 1000)[keep]
    rnd = (uniq % 1000)[keep]
    return X[keep], Y[keep], M[keep], game, rnd


def fit(X, Y, M, l2=1e-3, iters=40):
    n, s, k = X.shape
    mu = X[M].mean(0)
    sd = X[M].std(0) + 1e-9
    Z = (X - mu) / sd
    w = np.zeros(k)
    for _ in range(iters):
        z = Z @ w
        z[~M] = -1e9
        z -= z.max(1, keepdims=True)
        p = np.exp(z) * M
        p /= p.sum(1, keepdims=True)
        g = np.einsum("ns,nsk->k", Y - p, Z) - l2 * n * w
        mean = np.einsum("ns,nsk->nk", p, Z)
        H = np.einsum("ns,nsk,nsl->kl", p, Z, Z) - np.einsum("nk,nl->kl", mean, mean)
        H += l2 * n * np.eye(k)
        step = np.linalg.solve(H, g)
        w += step
        if np.abs(step).max() < 1e-7:
            break
    return w / sd  # coefficients on the raw features (the mean shift cancels in a softmax)


def score(X, Y, M, w):
    z = X @ w
    z[~M] = -1e9
    z -= z.max(1, keepdims=True)
    p = np.exp(z) * M
    p /= p.sum(1, keepdims=True)
    ll = -np.log((p * Y).sum(1) + 1e-12).mean()
    acc = (p.argmax(1) == Y.argmax(1)).mean()
    return ll, acc


def main():
    args = sys.argv[1:]
    lo, hi, split = 3, 30, 6
    paths = []
    i = 0
    while i < len(args):
        if args[i] == "--rounds":
            lo, hi = map(int, args[i + 1].split("-"))
            i += 2
        elif args[i] == "--split":
            split = int(args[i + 1])
            i += 2
        else:
            paths.append(args[i])
            i += 1
    names, rows = load(paths, lo, hi)
    X, Y, M, game, rnd = groups(rows, len(names))
    test = (game.astype(np.int64) % 6) == 5
    ix = {n: j for j, n in enumerate(names)}
    models = {
        "base5": [ix[n] for n in ["life", "hand", "power", "lands", "pv"]],
        "full": list(range(len(names))),
        "parts": [j for j, n in enumerate(names) if n != "pv"],
    }
    print(f"positions {len(Y)} (held-out {test.sum()}), rounds {lo}-{hi}, split at {split}")
    best = None
    for name, cols in models.items():
        tot_ll, tot_n, tot_acc = 0.0, 0, 0.0
        ws = {}
        for part, sel in (("early", rnd <= split), ("late", rnd > split)):
            tr, te = sel & ~test, sel & test
            w = fit(X[tr][:, :, cols], Y[tr], M[tr])
            ll, acc = score(X[te][:, :, cols], Y[te], M[te], w)
            ws[part] = w
            tot_ll += ll * te.sum()
            tot_acc += acc * te.sum()
            tot_n += te.sum()
        ll, acc = tot_ll / tot_n, tot_acc / tot_n
        print(f"{name:6s} held-out log-loss {ll:.4f}, winner named {100 * acc:.1f}%")
        if best is None or ll < best[1]:
            best = (name, ll, cols, ws)
    name, _, cols, ws = best
    print(f"\nbest: {name}")
    for part in ("early", "late"):
        print(f"  {part}: " + ", ".join(f"{names[c]} {w:+.4f}" for c, w in zip(cols, ws[part])))
    # The learned permanent value: the per-permanent terms, scaled to pv's units.
    perm = [c for c in cols if c < ix["life"]]
    for part in ("early", "late"):
        w = dict(zip(cols, ws[part]))
        lp = sum(X[M][:, c] * w[c] for c in perm)
        scale = X[M][:, ix["pv"]].sum() / max(lp.sum(), 1e-9)
        print(f"  {part} learned value (x {scale:.3f} to pv units): "
              + ", ".join(f"{names[c]} {w[c] * scale:+.3f}" for c in perm))


if __name__ == "__main__":
    main()
