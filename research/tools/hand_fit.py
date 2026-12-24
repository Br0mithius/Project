#!/usr/bin/env python3
"""Fits what an opening hand of seven is worth, in log-odds of winning, to the random hands of
`examples/hand_data`: hand_fit.py <out> [<out>...]. Prints the numbers `src/playtest/dig.rs` holds,
and how well they do on decks left out of the fit."""
import sys, numpy as np

def load(base, off):
    decks = {}
    for l in open(base + '.cards'):
        if l[0] == '#': continue
        k, i, n, land, rock, mv, val, prod, tap, pips, ident, types, power, kw, name = l.rstrip('\n').split('\t')
        p = [int(x) for x in pips.strip('[]').split(',')]
        decks.setdefault(int(k), []).append((int(n), int(land), int(rock), int(mv), float(val), int(prod), int(tap), sum((x > 0) << j for j, x in enumerate(p)), int(ident), int(types), bin(int(kw)).count('1')))
    a = np.fromfile(base + '.hands', dtype=np.int32, sep='\t').reshape(-1, 10)
    d = {k: np.array(v, dtype=float) for k, v in decks.items()}
    return [(off + k, d[k], a[a[:, 0] == k]) for k in sorted(d)]

BITS = [1, 2, 4, 8, 16]
NAMES = []
def features(cards, rows):
    """(n, f) matrix of a deck's hands."""
    global NAMES
    h = cards[rows[:, 3:]]                       # n x 7 x cols
    land, rock, mv, val = h[..., 1], h[..., 2], h[..., 3], h[..., 4]
    spell = 1 - land
    L = land.sum(1).astype(int); R = np.minimum(rock.sum(1).astype(int), 2)
    lib = cards[cards[:, 0] > 0]
    sp = lib[lib[:, 1] == 0]
    # the commander's colours the hand's mana makes
    ident = int(np.bitwise_or.reduce(cards[cards[:, 0] == 0][:, 8].astype(int))) or 31
    prod = h[..., 5].astype(int) & ident
    made = np.stack([(((prod & b) > 0) & ((land > 0) | (rock > 0))).any(1) for b in BITS], 1)
    cover = made.sum(1) / bin(ident).count('1')
    ways = np.stack([(prod & b) > 0 for b in BITS], -1).sum(-1)
    types = h[..., 9].astype(int)
    f, NAMES = [], []
    def add(n, x): NAMES.append(n); f.append(x.astype(float))
    for l in range(8):
        for r in range(3):
            if l + r <= 7 and not (l == 3 and r == 0): add(f'L{l}R{r}', (L == l) & (R == r))
    add('cover', cover)
    add('dual', (land * (ways >= 2)).sum(1))
    nr = spell * (1 - rock)
    for lo, hi in [(0, 1), (2, 2), (3, 3), (7, 99)]:
        add(f'mv{lo}', (nr * (mv >= lo) * (mv <= hi)).sum(1))
    add('instant', (nr * (types & 32 > 0)).sum(1))
    add('sorcery', (nr * (types & 64 > 0)).sum(1))
    add('equip', (nr * (types & 128 > 0)).sum(1))
    add('kw', (nr * np.minimum(h[..., 10], 3)).sum(1))
    return np.stack(f, 1)

def draws(cards, w):
    """A random library card: (spell's worth, land's worth, rocks per spell, colours in the
    identity, how many library cards make a given one of them)."""
    lib = cards[cards[:, 0] > 0]; n = lib[:, 0]; land = lib[:, 1] > 0
    # (Each card's own terms: hands of one card and six blanks.)
    c = np.concatenate([cards, np.zeros((1, cards.shape[1]))]); c[-1, 1] = 0; c[-1, 3] = 4
    ids = np.where(cards[:, 0] > 0)[0]
    rows = np.full((len(ids), 10), len(cards)); rows[:, 3] = ids
    X = features(c, rows); own = [i for i, m in enumerate(NAMES) if m[0] != 'L' and m != 'cover']
    v = X[:, own] @ w[own]
    ident = int(np.bitwise_or.reduce(cards[cards[:, 0] == 0][:, 8].astype(int))) or 31
    k = bin(ident).count('1')
    makes = sum((n * ((lib[:, 5].astype(int) & ident & b) > 0) * (land | (lib[:, 2] > 0))).sum() for b in BITS) / k / n.sum()
    rock = lib[:, 2] > 0; sp = ~land
    return ((v * n)[sp].sum() / n[sp].sum(), (v * n)[land].sum() / n[land].sum(), n[rock].sum() / n[sp].sum(), k, makes)

def fit(X, y, k, nk, ridge=5.0):
    """Logistic regression with an intercept per deck (k)."""
    n, f = X.shape; w = np.zeros(f); b = np.zeros(nk)
    pen = np.full(f, ridge)
    for _ in range(12):
        z = X @ w + b[k]; p = 1 / (1 + np.exp(-z)); s = p * (1 - p)
        g = np.concatenate([X.T @ (y - p) - pen * w, np.bincount(k, y - p, nk) - 1e-3 * b])
        XS = X * s[:, None]
        H = np.zeros((f + nk, f + nk))
        H[:f, :f] = X.T @ XS + np.diag(pen)
        for j in range(f): H[j, f:] = np.bincount(k, XS[:, j], nk)
        H[f:, :f] = H[:f, f:].T
        H[f:, f:] = np.diag(np.bincount(k, s, nk) + 1e-3)
        st = np.linalg.solve(H, g); w += st[:f]; b += st[f:]
        if np.abs(st).max() < 1e-5: break
    return w, b, np.sqrt(np.diag(np.linalg.inv(H)))[:f]

def ll(X, y, w):
    """Log-likelihood gain per hand over the deck's own win rate, the intercept refitted."""
    b = 0.0; o = X @ w
    for _ in range(30):
        p = 1 / (1 + np.exp(-(o + b))); b += (y - p).sum() / (p * (1 - p)).sum()
    p = 1 / (1 + np.exp(-(o + b))); q = y.mean()
    return (y * np.log(p) + (1 - y) * np.log(1 - p)).mean() - (q * np.log(q) + (1 - q) * np.log(1 - q))

if __name__ == '__main__':
    sets = []
    for i, f in enumerate(sys.argv[1:]): sets += load(f, 100 * i)
    Xs = [features(c, r) for _, c, r in sets]; ys = [r[:, 2].astype(float) for _, _, r in sets]
    nk = len(sets); X = np.concatenate(Xs); y = np.concatenate(ys); k = np.concatenate([np.full(len(v), i) for i, v in enumerate(ys)])
    w, b, se = fit(X, y, k, nk)
    for n, a, e in zip(NAMES, w, se): print(f'{n}\t{a:+.3f}\t{e:.3f}')
    for d, c, _ in sets: print('draws', d, *('%.3f' % x for x in draws(c, w)))
    print('deck\twins%\tgain(all fit)\tgain(deck left out)\tgain(own fit)  [1e-4 nats a hand]')
    for i, (d, _, _) in enumerate(sets):
        m = k != i; j = np.where(np.arange(nk) > i, np.arange(nk) - 1, np.arange(nk))
        wo = fit(X[m], y[m], j[k[m]], nk - 1)[0]; own = fit(Xs[i], ys[i], np.zeros(len(ys[i]), int), 1)[0]
        print(f'{d}\t{100*ys[i].mean():.1f}\t{1e4*ll(Xs[i],ys[i],w):.1f}\t{1e4*ll(Xs[i],ys[i],wo):.1f}\t{1e4*ll(Xs[i],ys[i],own):.1f}')
