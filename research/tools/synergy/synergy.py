#!/usr/bin/env python3
"""Reads the games of examples/synergy_lab (needs numpy). Method: research/SYNERGY_ROADMAP.md.

  synergy.py arms  FILE...              variants, dealt pairs or pack tests: paired differences
  synergy.py pairs FILE... [--variant K] [--minus K] [--top N] [--group NAME=card|card ...]
                                        every pair of nonland cards of one deck at once

Several files are several seeds: the seed is then the unit for "arms" (mean and SE over seeds,
METHODOLOGY 2), and "pairs" pools the games.

Every number is in win-rate points. Tables: 0 = the first --mix file, 1 = the second.
"""
import json
import sys

import numpy as np

LANDS = 1 << 4  # compile::T_LAND


def load(f):
    b = open(f, "rb").read()
    i = b.index(b"\n")
    h = json.loads(b[:i])
    s, v, k = h["slots"], len(h["variants"]), h["deals"]
    a = np.frombuffer(b[i + 1:], np.uint8).reshape(-1, 1 + s + 2 * v * k)
    r = a[:, 1 + s:].reshape(-1, v, k, 2)
    return h, a[:, 0] >> 4, a[:, 0], a[:, 1:1 + s], r[..., 0].astype(np.float32), r[..., 1]


def contrasts(h):
    """(name, weights over variants x deals) to report."""
    v, k = h["variants"], h["deals"]
    out = []
    if v[1:4] == ["all", "half", "other half"]:
        def arm(**on):
            return np.array([[on.get(f"a{i}", 0)] for i in range(len(v))])
        n = h["pack"]
        out.append(("pack: all minus none", arm(a0=-1, a1=1)))
        # A random split separates a given pair with chance n / (2(n - 1)).
        f = 2 * (n - 1) / n
        out.append(("pack synergy (whole pack)", f * arm(a0=1, a1=1, a2=-1, a3=-1)))
        for i in range(4, len(v)):
            out.append((f"pack minus [{v[i]}]", arm(a1=1, **{f"a{i}": -1})))
    elif k == 4:
        for i, name in enumerate(v):
            w = np.zeros((len(v), 4))
            w[i] = [1, -1, -1, 1]
            out.append((f"[{name or 'deck'}] worth more together", w))
            if name.startswith("plant="):
                # The known answer: the linked pair against the same two cards without the link.
                j = v.index("plant0=" + name[6:])
                w = np.zeros((len(v), 4))
                w[i, 0], w[j, 0] = 1, -1
                out.append((f"[{name}] the link itself, both dealt", w))
    else:
        for i in range(1, len(v)):
            w = np.zeros((len(v), 1))
            w[i], w[0] = 1, -1
            out.append((f"{v[i]} minus the deck", w))
            if v[i].startswith("nopower,"):
                j, p = v.index(v[i][8:]), v.index("nopower")
                w = np.zeros((len(v), 1))
                w[j], w[0], w[i], w[p] = 1, -1, -1, 1
                out.append((f"{v[j]}: the part that needs the power-up", w))
    return out


def arms(files):
    per = {}
    for f in files:
        h, table, _, _, w, _ = load(f)
        print(f"{f}: SIM {h['sim']}, seed {h['seed']}, {len(w)} games a deck")
        for t in sorted(set(table.tolist())):
            x = w[table == t]
            rates = " ".join(f"{r * 100:.1f}" for r in x.mean(0).ravel())
            print(f"  table {t}: {rates}")
            for name, c in contrasts(h):
                d = (x * c).sum((1, 2)) * 100
                per.setdefault((t, name), []).append((d.mean(), d.std(ddof=1) / len(d) ** 0.5))
    for (t, name), r in per.items():
        m = [x[0] for x in r]
        if len(r) > 1:
            se, what = np.std(m, ddof=1) / len(r) ** 0.5, f"SE over {len(r)} seeds"
        else:
            se, what = r[0][1], "game SE, one seed"
        print(f"table {t}  {name}: {np.mean(m):+.2f} ± {se:.2f} ({what})")


def pairs(files, variant=0, minus=None, top=12, groups=()):
    """Interaction of every pair of cards from random shuffles.

    e = how likely a card at that place in the shuffled library is to be reached at all (a fixed
    curve, so it can't be moved by how the game went). u = e - mean. With the places random,
    the products u_a * u_b are uncorrelated with each other and with single cards' effects, so
    sum(r u_a u_b) / sum((u_a u_b)^2) is the extra win rate when both are reached.
    """
    num = den = vs = None
    n = 0
    for f in files:
        h, _, cell, order, w, depth = load(f)
        y = w[:, variant, 0] - (w[:, minus, 0] if minus is not None else 0)
        s = h["slots"]
        reach = (depth[:, variant, 0][:, None] > np.arange(s)).mean(0)
        pos = np.argsort(order, axis=1)
        u = reach[pos].astype(np.float32)
        # Chance that two given cards are both reached (two different places).
        both = (reach.sum() ** 2 - (reach ** 2).sum()) / (s * (s - 1))
        u -= reach.mean()
        cards = h["cards"][variant]
        lands = np.array([c["types"] & LANDS != 0 for c in cards])
        # Take out what tables, single cards and the number of lands explain.
        l = u[:, lands].sum(1, keepdims=True)
        x = np.hstack([u, l * l, l * u[:, ~lands]] +
                      [(cell == c)[:, None].astype(np.float32) for c in np.unique(cell)])
        g = x.T @ x
        b = np.linalg.lstsq(g.astype(float), (x.T @ y).astype(float), rcond=None)[0]
        r = (y - x @ b).astype(np.float32)
        a = (u * r[:, None]).T @ u
        q = (u * u).T @ (u * u)
        # Its variance game by game (HC0), so it also holds for a difference of two decks,
        # which is zero in most games.
        v = ((u * r[:, None]) ** 2).T @ (u * u)
        num = a if num is None else num + a
        den = q if den is None else den + q
        vs = v if vs is None else vs + v
        n += len(y)
    gam = num / den * 100
    se = np.sqrt(vs) / den * 100
    k = np.flatnonzero(~lands)
    names = [cards[i]["name"] for i in k]
    G, S = gam[np.ix_(k, k)].astype(float), se[np.ix_(k, k)].astype(float)
    m = len(k)
    off = ~np.eye(m, dtype=bool)
    print(f"{n} games, {m} nonland cards, {m * (m - 1) // 2} pairs; both reached in {both:.1%} of games")
    mean = G[off].mean()
    # Each card's own average level out (a card has to be compared with other cards).
    A = np.array([(G[i][off[i]]).mean() for i in range(m)])
    al = (A - mean) * (m - 1) / (m - 2)
    D = G - mean - al[:, None] - al[None, :]
    iu = np.triu_indices(m, 1)
    d, sd = D[iu], S[iu]
    df = len(d) - m
    tau2 = (d ** 2).sum() / df - (sd ** 2).mean()
    t_se = (sd ** 2).mean() * (2 / df) ** 0.5
    print(f"average pair {mean:+.2f} when both are reached; typical error of one pair {sd.mean():.2f}")
    print(f"spread of true pair synergies: variance {tau2:.2f} ± {t_se:.2f}, so SD "
          f"{max(tau2, 0) ** 0.5:.2f} (upper 95% {max(tau2 + 1.64 * t_se, 0) ** 0.5:.2f}) points when both are "
          f"reached; for a typical pair at most {max(tau2 + 1.64 * t_se, 0) ** 0.5 * both:.2f} on the deck's win rate")
    z = d / sd
    from statistics import NormalDist
    bar = -NormalDist().inv_cdf(0.025 / len(d))
    print(f"bar for {len(d)} pairs: |z| > {bar:.2f}")
    o = np.argsort(-np.abs(z))[:top]
    for i in o:
        p, q = iu[0][i], iu[1][i]
        print(f"  z {z[i]:+.2f}  {d[i]:+6.1f} ± {sd[i]:.1f}  ({d[i] * both:+.2f} on the deck)  {names[p]} + {names[q]}")
    for spec in groups:
        name, cs = spec.split("=", 1)
        side = [[names.index(c) for c in x.split("|") if c in names] for x in cs.split("/")]
        if len(side) == 1:
            ps = [(i, j) for a, i in enumerate(side[0]) for j in side[0][a + 1:]]
        else:
            ps = [(i, j) for i in side[0] for j in side[1] if i != j]
        g = np.array([D[i, j] for i, j in ps])
        e = np.array([S[i, j] for i, j in ps])
        t = g.sum() * both
        te = (e ** 2).sum() ** 0.5 * both
        print(f"group {name}: {len(ps)} pairs, {g.mean():+.2f} ± {(e ** 2).sum() ** 0.5 / len(ps):.2f} a pair, "
              f"{t:+.2f} ± {te:.2f} on the deck")


if __name__ == "__main__":
    a = sys.argv[1:]
    if not a or a[0] not in ("arms", "pairs"):
        sys.exit(__doc__)
    files, kw, i = [], {"groups": []}, 1
    while i < len(a):
        if a[i] == "--group":
            kw["groups"].append(a[i + 1])
        elif a[i].startswith("--"):
            kw[a[i][2:]] = int(a[i + 1])
        else:
            files.append(a[i])
            i -= 1
        i += 2
    if a[0] == "arms":
        arms(files)
    else:
        pairs(files, **kw)
