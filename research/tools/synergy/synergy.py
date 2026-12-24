#!/usr/bin/env python3
"""Reads the games of examples/synergy_lab (needs numpy). Method: research/SYNERGY_ROADMAP.md.

  synergy.py tally FILE OUT             the wins of all decks, counted by pattern: a small file that
                                        "arms" reads like the games themselves
  synergy.py arms  FILE...              variants, dealt pairs or pack tests
  synergy.py pairs FILE... [--variant K] [--minus K] [--top N] [--shuffle N]
                   [--group NAME=card|card...] [--group NAME=card|card/card|card]
                                        every pair of nonland cards of one deck at once
  synergy.py beyond THEME PLACEBO...    a pack's synergy against its placebos' (each a glob of
                                        files or tallies of one pack)

Files are pooled. Errors are game errors: the decks are fixed and every game has its own random
stream, so a seed is only a block of games (SYNERGY_ROADMAP, Rules). "arms" also prints the
numbers seed by seed, as a check.

Synergy is worked out on log-odds, where a card that is simply good or bad adds the same to any
deck, and printed as win-rate points at that table's own win rate. Tables: 0 = the first --mix
file, 1 = the second; "both" is their plain mean, the number that decides.
"""
import glob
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


def tally(f):
    """{table: (win patterns, how often)}, a pattern being each arm's win or loss in one game."""
    if open(f, "rb").read(9) == b'{"tally":':
        t = json.load(open(f))
        n = t["arms"]
        return t["head"], {int(k): (np.array([[int(c) for c in p] for p in v]).reshape(-1, n),
                                    np.array(list(v.values()), float)) for k, v in t["tally"].items()}
    h, table, _, _, w, _ = load(f)
    h = {k: h[k] for k in ("sim", "seed", "variants", "deals", "pack", "force") if k in h}
    flat = w.reshape(len(w), -1).astype(int)
    out = {}
    for t in np.unique(table):
        p, c = np.unique(flat[table == t], axis=0, return_counts=True)
        out[int(t)] = (p, c.astype(float))
    return h, out


def save_tally(f, out):
    h, t = tally(f)
    arms = len(h["variants"]) * h["deals"]
    d = {k: {"".join(map(str, p)): int(n) for p, n in zip(*v)} for k, v in t.items()}
    json.dump({"tally": d, "arms": arms, "head": h}, open(out, "w"))


def contrasts(h):
    """(name, weights over the arms, factor, on log-odds?) to report."""
    v, k = h["variants"], h["deals"]
    n = len(v) * k

    def arm(*on):
        w = np.zeros(n)
        for i, x in on:
            w[i] += x
        return w

    out = []
    if v[1:4] == ["all", "half", "other half"]:
        m = h["pack"]
        # A random split separates a given pair with chance m / (2(m - 1)).
        f = 2 * (m - 1) / m
        four = arm((0, 1), (1, 1), (2, -1), (3, -1))
        out.append(("pack synergy", four, f, True))
        out.append(("pack synergy on plain win rates", four, f, False))
        out.append(("all minus none", arm((1, 1), (0, -1)), 1, False))
        for i in range(5, len(v)):
            out.append((f"GAIN [{v[i]}] minus [{v[4]}]", arm((i, 1), (4, -1)), 1, False))
    elif k == 4:
        for i, name in enumerate(v):
            c = 4 * i
            out.append((f"[{name or 'deck'}] worth more together",
                        arm((c, 1), (c + 1, -1), (c + 2, -1), (c + 3, 1)), 1, True))
            if name.startswith("plant="):
                # The known answer: the linked pair against the same two cards without the link.
                j = 4 * v.index("plant0=" + name[6:])
                out.append((f"[{name}] the link itself, both dealt", arm((c, 1), (j, -1)), 1, False))
    else:
        for i in range(1, len(v)):
            out.append((f"{v[i]} minus the deck", arm((i, 1), (0, -1)), 1, False))
            if v[i].startswith("nopower,"):
                j, p = v.index(v[i][8:]), v.index("nopower")
                out.append((f"{v[j]}: the part that needs the power-up",
                            arm((j, 1), (0, -1), (i, -1), (p, 1)), 1, True))
        if len(v) > 2 and v[1].startswith("plant=") and v[2].startswith("plant0="):
            out.append(("the link itself", arm((1, 1), (2, -1)), 1, False))
    return out


def measure(p, c, w, factor, odds):
    """A contrast of the arms' win rates and its game error, in points."""
    n = c.sum()
    rate = (p * c[:, None]).sum(0) / n
    if odds:
        used = w != 0
        r = np.clip(rate, 0.5 / n, 1 - 0.5 / n)
        mid = r[used].mean()
        scale = np.where(used, mid * (1 - mid) / (r * (1 - r)), 0)
        value = (w * np.log(r / (1 - r))).sum() * mid * (1 - mid)
    else:
        scale, value = np.ones(len(w)), (w * rate).sum()
    x = ((p - rate) * scale * w).sum(1)
    return 100 * factor * value, 100 * factor * ((c * x * x).sum() / n / (n - 1)) ** 0.5


def merge(ts):
    out = {}
    for t in ts:
        for k, (p, c) in t.items():
            q = out.get(k)
            out[k] = (p, c) if q is None else (np.vstack([q[0], p]), np.concatenate([q[1], c]))
    return out


def both(rows):
    return np.mean([r[0] for r in rows]), sum(r[1] ** 2 for r in rows) ** 0.5 / len(rows)


def arms(files):
    read = [tally(f) for f in files]
    h = read[0][0]
    for g, _ in read:
        assert g["variants"] == h["variants"] and g["sim"] == h["sim"], "different tests"
    seeds = [g["seed"] for g, _ in read]
    assert len(set(seeds)) == len(seeds), "the same seed twice"
    all_ = merge([t for _, t in read])
    print(f"SIM {h['sim']}, seeds {', '.join(map(str, seeds))}")
    for t, (p, c) in sorted(all_.items()):
        r = (p * c[:, None]).sum(0) / c.sum() * 100
        print(f"  table {t}, {int(c.sum())} games a deck: " + " ".join(f"{x:.1f}" for x in r))
    for name, w, f, odds in contrasts(h):
        rows = [measure(*all_[t], w, f, odds) for t in sorted(all_)]
        m, se = both(rows)
        each = " / ".join(f"{a:+.2f} ± {b:.2f}" for a, b in rows)
        print(f"{name}: both {m:+.2f} ± {se:.2f}, z {m / se if se else 0:+.2f}  ({each})")
        if len(read) > 1:
            print("    by seed: " + " ".join(
                f"{both([measure(*q[t], w, f, odds) for t in sorted(q)])[0]:+.2f}" for _, q in read))


def beyond(theme, placebos):
    def one(spec):
        read = [tally(f) for f in sorted(glob.glob(spec))]
        assert read, spec
        t = merge([x for _, x in read])
        _, w, f, odds = contrasts(read[0][0])[0]
        return both([measure(*t[k], w, f, odds) for k in sorted(t)])
    m, se = one(theme)
    ps = [one(x) for x in placebos]
    n = len(ps)
    assert n >= 2
    v = np.array([x[0] for x in ps])
    s2 = v.var(ddof=1)
    tau2 = max(0.0, s2 - np.mean([x[1] ** 2 for x in ps]))
    err = (se ** 2 + tau2 + s2 / n) ** 0.5
    print(f"synergy {m:+.2f} ± {se:.2f}; {n} placebos " + " ".join(f"{x:+.2f}" for x in v))
    print(f"placebo mean {v.mean():+.2f}, true spread between them {tau2 ** 0.5:.2f}")
    print(f"beyond the placebos {m - v.mean():+.2f} ± {err:.2f}, t {(m - v.mean()) / err:+.2f} on {n - 1} df")


def logistic(x, y):
    """Fitted win chances from the columns of x."""
    b = np.zeros(x.shape[1])
    for _ in range(8):
        p = 1 / (1 + np.exp(-(x @ b)))
        w = p * (1 - p)
        b += np.linalg.lstsq((x * w[:, None]).T @ x, x.T @ (y - p), rcond=None)[0]
    return 1 / (1 + np.exp(-(x @ b)))


def pairs(files, variant=0, minus=None, top=12, groups=(), shuffle=0):
    """Interaction of every pair of cards from random shuffles.

    e = how likely a card at that place in the shuffled library is to be reached at all (a fixed
    curve, so it can't be moved by how the game went). u = e - mean. With the places random,
    the products u_a * u_b are uncorrelated with each other and with single cards' effects. The
    single cards, lands and tables are fitted first, on log-odds, so two good cards don't look
    like a pair only because win rates bend; what a game's result leaves over is then set
    against u_a * u_b (a score test, one step).
    """
    from statistics import NormalDist
    data = [load(f) for f in files]
    cards = data[0][0]["cards"][variant]
    s = data[0][0]["slots"]
    lands = np.array([c["types"] & LANDS != 0 for c in cards])
    k = np.flatnonzero(~lands)
    names = [cards[i]["name"] for i in k]
    m = len(k)
    off = ~np.eye(m, dtype=bool)
    iu = np.triu_indices(m, 1)
    parts, reached = [], []
    for h, _, cell, order, w, depth in data:
        assert h["variants"] == data[0][0]["variants"], "different tests"
        reach = (depth[:, variant, 0][:, None] > np.arange(s)).mean(0)
        # Chance that two given cards are both reached (two different places).
        reached.append((reach.sum() ** 2 - (reach ** 2).sum()) / (s * (s - 1)))
        u = reach[np.argsort(order, axis=1)] - reach.mean()
        l = u[:, lands].sum(1, keepdims=True)
        x = np.hstack([u, l * l, l * u[:, ~lands]] +
                      [(cell == c)[:, None].astype(float) for c in np.unique(cell)])
        r = weight = None
        for d, sign in ((variant, 1), (minus, -1)):
            if d is not None:
                y = w[:, d, 0].astype(float)
                p = logistic(x, y)
                r = sign * (y - p) + (0 if r is None else r)
                weight = p * (1 - p) if weight is None else weight
        parts.append((u[:, k], r, weight, cell))
    n = sum(len(p[1]) for p in parts)
    both_ = float(np.mean(reached))
    level = float(np.mean(np.concatenate([p[2] for p in parts])))

    def matrix(rng=None):
        num = den = var = 0
        for u, r, weight, cell in parts:
            if rng is not None:
                q = np.arange(len(r))
                for c in np.unique(cell):
                    i = np.flatnonzero(cell == c)
                    q[i] = rng.permutation(i)
                r, weight = r[q], weight[q]
            a = u * r[:, None]
            num, var = num + a.T @ u, var + (a * a).T @ (u * u)
            den = den + (u * u * weight[:, None]).T @ (u * u)
        return num / den * level * 100, np.sqrt(var) / den * level * 100

    def centred(G):
        mean = G[off].mean()
        al = (np.array([G[i][off[i]].mean() for i in range(m)]) - mean) * (m - 1) / (m - 2)
        return G - mean - al[:, None] - al[None, :], mean

    def spread(D, S):
        return (D[iu] ** 2).sum() / (len(iu[0]) - m) - (S[iu] ** 2).mean()

    G, S = matrix()
    D, mean = centred(G)
    d, sd = D[iu], S[iu]
    print(f"{n} games, {m} nonland cards, {len(d)} pairs; two given cards both reached in {both_:.1%} of games")
    print("sizes read 15-25% too large (SYNERGY_ROADMAP, Status): use z to rank, the dealt test for a size")
    print(f"average pair {mean:+.2f} when both are reached; typical error of one pair {sd.mean():.2f}")
    v = spread(D, S)
    if shuffle:
        rng = np.random.default_rng(1)
        null = []
        for _ in range(shuffle):
            g, e = matrix(rng)
            null.append(spread(centred(g)[0], e))
        v0, ve = np.mean(null), np.std(null, ddof=1)
        hi = max(v - v0 + 1.64 * ve, 0) ** 0.5
        print(f"spread of true pair synergies: variance {v:.2f}, with results shuffled between games {v0:.2f} ± {ve:.2f}; "
              f"so SD {max(v - v0, 0) ** 0.5:.2f} points when both are reached (upper 95% {hi:.2f}), "
              f"for a typical pair at most {hi * both_:.2f} on the deck's win rate")
    z = d / sd
    print(f"bar for {len(d)} pairs: |z| > {-NormalDist().inv_cdf(0.025 / len(d)):.2f}")
    for i in np.argsort(-np.abs(z))[:top]:
        p, q = iu[0][i], iu[1][i]
        print(f"  z {z[i]:+.2f}  {d[i]:+6.1f} ± {sd[i]:.1f}  ({d[i] * both_:+.2f} on the deck)  {names[p]} + {names[q]}")
    for spec in groups:
        # Raw: a card that helps half the deck loses about half of that once its average is out.
        name, cs = spec.split("=", 1)
        side = [[names.index(c) for c in x.split("|")] for x in cs.split("/")]
        if len(side) == 1:
            ps = [(i, j) for a, i in enumerate(side[0]) for j in side[0][a + 1:]]
        else:
            ps = [(i, j) for i in side[0] for j in side[1] if i != j]
        g = sum(G[i, j] for i, j in ps)
        c = sum(D[i, j] for i, j in ps)
        e = sum(S[i, j] ** 2 for i, j in ps) ** 0.5
        print(f"group {name}: {len(ps)} pairs, {g / len(ps):+.2f} ± {e / len(ps):.2f} a pair, z {g / e:+.2f}, "
              f"{g * both_:+.2f} ± {e * both_:.2f} on the deck ({c * both_:+.2f} with card averages out)")


if __name__ == "__main__":
    a = sys.argv[1:]
    if not a or a[0] not in ("arms", "pairs", "tally", "beyond"):
        sys.exit(__doc__)
    if a[0] == "tally":
        save_tally(a[1], a[2])
    elif a[0] == "arms":
        arms(a[1:])
    elif a[0] == "beyond":
        beyond(a[1], a[2:])
    else:
        files, kw, i = [], {"groups": []}, 1
        while i < len(a):
            if a[i] == "--group":
                kw["groups"].append(a[i + 1])
                i += 2
            elif a[i].startswith("--"):
                kw[a[i][2:]] = int(a[i + 1])
                i += 2
            else:
                files.append(a[i])
                i += 1
        pairs(files, **kw)
