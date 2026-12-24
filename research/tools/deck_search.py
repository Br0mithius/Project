#!/usr/bin/env python3
"""Whole-deck search: does a very different deck beat the current list?

One-card swaps only climb from one list. This starts from many unlike decks (more ramp, more
removal, lower curve, other colours, other land counts...) and lets each evolve:

  1. Play many random variants of every start, a few games each (examples/deck_batch.rs).
  2. Fit one model of the win rate to every game so far: each card, each basic, and products
     of deck totals (coloured costs, sources, lands, ramp, removal...), so a card may be worth
     different amounts in different kinds of deck. Ridge penalties by cross-validation.
  3. Move each start to the best deck the model sees within a few swaps, and repeat.

The model only proposes. Final decks must be compared with pod_compare on seeds the search
never used: the best of many always looks better than it is.

  python3 research/tools/deck_search.py --out DIR --data DIR --deck LIST --seed N
      [--extra cards.tsv --budget VP --rares N] [--lock "A|B"] [--ban "C|D"]
      [--warm games.npz] [--gens 6] [--decks 1500]

--extra: cards not owned, `name<TAB>cost`; --budget caps their total cost in a deck, --rares
the pool rares among them (cost 8 or 16), and at most one may be a shop card (cost 30).
Results: DIR/games.npz (every deck played and its wins), DIR/centres.json (each start's deck
after every generation).
"""
import argparse, collections, json, os, re, subprocess, sys, time
import numpy as np

ap = argparse.ArgumentParser()
ap.add_argument("--out", required=True)
ap.add_argument("--data", required=True)
ap.add_argument("--deck", required=True)
ap.add_argument("--seed", type=int, required=True)
ap.add_argument("--extra")
ap.add_argument("--budget", type=float, default=1e9)
ap.add_argument("--rares", type=int, default=999, help="most not-owned pool cards of cost 8 or more")
ap.add_argument("--lock", default="", help="cards every deck keeps, separated by |")
ap.add_argument("--ban", default="", help="cards no deck may add, separated by |")
ap.add_argument("--from-decks", default="", help="deck files to start from as well, comma-separated")
ap.add_argument("--warm", help="games.npz of an earlier search to learn from")
ap.add_argument("--gens", type=int, default=6)
ap.add_argument("--decks", type=int, default=1500, help="decks per start per generation")
ap.add_argument("--starts", help="comma-separated subset")
ap.add_argument("--focus", default="1.3")
a = ap.parse_args()
os.makedirs(a.out, exist_ok=True)
rng = np.random.default_rng(a.seed)
BASICS = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
COL = "WUBRG"
db = {c["name"]: c for c in json.load(open(f"{a.data}/cards.json"))}


def read(path):
    out, cmd, sec = collections.Counter(), None, ""
    for l in open(path):
        l = l.strip()
        if l in ("Commander", "Deck"):
            sec = l
        elif l and l[0].isdigit():
            n, x = l.split(" ", 1)
            if sec == "Commander":
                cmd = x
            else:
                out[x] += int(n)
    return cmd, out


commander, base = read(a.deck)
SIZE = sum(base.values())
own = {l.strip().split(" ", 1)[1] for l in open(f"{a.data}/collection.txt") if l[:1].isdigit()}
extra = {}
if a.extra:
    for l in open(a.extra):
        n, c = l.rstrip("\n").split("\t")
        if n not in own:
            extra[n] = float(c)
cards = sorted((own | set(extra)) - {commander} - set(BASICS))
names = cards + BASICS
ix = {n: i for i, n in enumerate(names)}
nc, nv = len(cards), len(names)
cost = np.array([extra.get(n, 0.0) for n in names])
# What a deck may spend: Mana Mixer points, rare picks, shop buys.
CON = np.stack([cost, ((cost == 8) | (cost == 16)).astype(float), (cost == 30).astype(float)], 1)
LIM = np.array([a.budget, a.rares, 1.0 if a.budget < 1e8 else 1e9])
locked = np.array([n in a.lock.split("|") for n in names])
banned = np.array([n in a.ban.split("|") for n in names])
assert locked.sum() == len([n for n in a.lock.split("|") if n]), "unknown card in --lock"
assert banned.sum() == len([n for n in a.ban.split("|") if n]), "unknown card in --ban"

# Deck totals the model may multiply together.
T = ["lands", "tapped", "cmc", "low", "big", "crea", "fly", "removal", "wipe", "ramp", "draw", "art"]
TOT = T + ["pip" + c for c in COL] + ["src" + c for c in COL]


def totals(n):
    if n in BASICS:
        v = dict(lands=1)
        v["src" + COL[BASICS.index(n)]] = 1
        return [v.get(t, 0) for t in TOT]
    c = db[n]
    ty, tx = c["type_line"], c["oracle_text"] or ""
    v, land = {}, "Land" in ty
    if land or ("Add " in tx and "Creature" not in ty):
        adds = " ".join(re.findall(r"Add ([^.\n]*)", tx))
        for k in COL:
            if "{%s}" % k in adds or "any color" in adds:
                v["src" + k] = 1 if land else 0.7
    if land:
        v["lands"] = 1
        v["tapped"] = float("enters tapped" in tx or "enters the battlefield tapped" in tx)
        if "basic land card" in tx:
            for k in COL:
                v["src" + k] = 1
    else:
        m = c["cmc"]
        v.update(cmc=m, low=m <= 2, big=m >= 6, crea="Creature" in ty, art="Artifact" in ty)
        v["fly"] = bool(re.search(r"(^|\n|, )[Ff]lying", tx))
        v["wipe"] = bool(re.search(r"(destroy|exile) (all|each)|damage to each|all (other )?creatures get -|creatures your opponents control get -", tx, re.I))
        v["removal"] = bool(re.search(r"(destroy|exile|fights|return) (up to one |another )?(other )?target|damage to (any|target|up to)|target creature (an opponent controls )?gets -", tx, re.I))
        v["ramp"] = bool(re.search(r"Add (\{|one|two)|search your library for .{0,40}land", tx))
        v["draw"] = bool(re.search(r"draw (a|two|three|that many|cards|x) ?card", tx, re.I))
        for k in COL:
            v["pip" + k] = len(re.findall(r"\{[^}]*%s[^}]*\}" % k, c["mana_cost"] or ""))
    return [float(v.get(t, 0)) for t in TOT]


ATT = np.array([totals(n) for n in names])
is_land = ATT[:, 0] == 1
tix = {t: i for i, t in enumerate(TOT)}
iu = np.triu_indices(len(TOT))


def vec(counter):
    x = np.zeros(nv, np.int16)
    for n, k in counter.items():
        x[ix[n]] += k
    return x


def deck_of(x):
    return {names[i]: int(x[i]) for i in np.nonzero(x)[0]}


BASE = vec(base)
SC_M, SC_S = None, None


def feats(X):
    t = (X @ ATT - SC_M) / SC_S
    return np.hstack([X.astype(np.float64), t[:, iu[0]] * t[:, iu[1]]])


# ---- starting decks -------------------------------------------------------------------
def att(t):
    return ATT[:, tix[t]]


on_base = (BASE > 0).astype(float)
low = np.clip(4 - att("cmc"), -4, 4) * (~is_land)
allow = lambda cs: sum(att("pip" + c) for c in COL if c not in cs)
P = {  # name: (land count, score of each nonland card)
    "current": None,
    "ramp": (36, 3 * att("ramp") + 1.5 * att("big") + on_base),
    "removal": (33, 3 * att("removal") + 4 * att("wipe") + on_base),
    "fast": (29, 1.5 * low),
    "low_curve_31": (31, low + on_base),
    "flyers": (33, 4 * att("fly") + on_base),
    "artifacts": (32, 4 * att("art") + on_base),
    "creatures": (32, 3 * att("crea") + 0.5 * on_base),
    "big": (37, 1.0 * att("cmc") + 2 * att("ramp")),
    "card_draw": (34, 3 * att("draw") + on_base),
    "WBR_only": (32, on_base - 4 * allow("WBR")),
    "BR_G": (32, -4 * allow("BRG") + 0.5 * on_base),
    "WU_B": (32, -4 * allow("WUB") + 0.5 * on_base),
    "random": (32, 0 * low),
}


def lands_for(spells, n_land):
    """Lands for these spells: duals of the colours they need, then basics by pips."""
    need = np.maximum((spells @ ATT)[[tix["pip" + c] for c in COL]], 0)
    need = need + 2 * np.array([c in "WBR" for c in COL])  # the commander
    w = need / need.sum()
    src = ATT[:, [tix["src" + c] for c in COL]]
    s = np.where(is_land & (np.arange(nv) < nc) & (cost == 0), src @ w - 0.15 * att("tapped"), -9)
    x = np.zeros(nv, np.int16)
    for i in np.argsort(-s)[: int(n_land * 0.55)]:
        if s[i] > 0.25:
            x[i] = 1
    while x.sum() < n_land:
        have = x @ src
        x[nc + int(np.argmax(w * n_land * 1.3 - have))] += 1
    return x


def start(name):
    if P[name] is None:
        return BASE.copy()
    n_land, s = P[name]
    s = np.where(is_land | (cost > 0) | banned, -99, s + 99 * locked + rng.normal(0, 0.3, nv))
    x = np.zeros(nv, np.int16)
    x[np.argsort(-s)[: SIZE - n_land]] = 1
    return x + lands_for(x, n_land)


# ---- random variants ------------------------------------------------------------------
def variants(c, n, k_mean, pull, lim):
    """`n` decks about `k_mean` random swaps from `c`; `pull` weighs which cards come in."""
    out = np.repeat(c[None], n, 0)
    pw = np.exp(pull - pull.max())
    pw[nc:] = pw[nc:] + 0.3
    for x in out:
        for _ in range(1 + rng.poisson(k_mean - 1)):
            p = x * ~locked
            p = p / p.sum()
            o = rng.choice(nv, p=p)
            # A land usually makes way for a land, so land counts drift by a few, not by ten.
            same = rng.random() < 0.8
            ok = (x == 0) | (np.arange(nv) >= nc)
            ok[o] = False
            ok &= ~banned
            if same:
                ok &= is_land == is_land[o]
            ok &= (x @ CON - CON[o] + CON <= lim).all(1)
            q = pw * ok
            if q.sum() == 0:
                continue
            i = rng.choice(nv, p=q / q.sum())
            x[o] -= 1
            x[i] += 1
    return out


# ---- playing --------------------------------------------------------------------------
def play(X, seed):
    f = f"{a.out}/batch.txt"
    with open(f, "w") as h:
        for x in X:
            h.write("|".join(f"{k} {n}" for n, k in deck_of(x).items()) + "\n")
    r = subprocess.run(
        ["target/release/examples/deck_batch", a.data, f, commander, "--focus", a.focus, "--seed", str(seed),
         "--table", "4", "research/tools/pods/brom_top_table.tsv", "--table", "4", "research/tools/pods/stress_table.tsv"],
        capture_output=True, text=True)
    if r.returncode:
        sys.exit(r.stderr[-2000:])
    return np.array([l.split("\t") for l in r.stdout.split("\n") if l], np.int16)


# ---- model ----------------------------------------------------------------------------
class Model:
    """Ridge on cards + products of totals, with table effects; penalties by held-out decks."""

    def __init__(s, X, W, tab, centre_w=None):
        global SC_M, SC_S
        t = X[:20000] @ ATT
        if SC_M is None:
            SC_M, SC_S = t.mean(0), t.std(0) + 1e-6
        F = feats(X)
        y = W.mean(1) / 4.0 * 100
        for k in range(tab.max() + 1):  # opponents differ by row: remove each table's mean
            m = tab == k
            if m.any():
                y[m] -= y[m].mean() - y.mean()
        s.mu, s.ym = F.mean(0), y.mean()
        F -= s.mu
        y = y - s.ym
        fold = np.arange(len(y)) % 5
        A = [F[fold == k].T @ F[fold == k] for k in range(5)]
        b = [F[fold == k].T @ y[fold == k] for k in range(5)]
        AA, bb = sum(A), sum(b)
        best = None
        nq = F.shape[1] - nv
        for l1 in (300, 1000, 3000):
            for l2 in (1000, 10000, 100000, 1e9):
                pen = np.r_[np.full(nv, l1), np.full(nq, l2)]
                e = 0.0
                for k in range(5):
                    w = np.linalg.solve(AA - A[k] + np.diag(pen), bb - b[k])
                    e += ((y[fold == k] - F[fold == k] @ w) ** 2).sum()
                r2 = 1 - e / (y**2).sum()
                if best is None or r2 > best[0]:
                    best = (r2, l1, l2, pen)
                if l2 == 1e9 and (not hasattr(s, "lin") or r2 > s.lin):
                    s.lin = r2
        s.r2, s.l1, s.l2, pen = best
        s.w = np.linalg.solve(AA + np.diag(pen), bb)
        s.inv = np.linalg.inv(AA + np.diag(pen))
        s.sig = np.sqrt(((y - F @ s.w) ** 2).mean())

    def pred(s, X):
        return (feats(X) - s.mu) @ s.w + s.ym

    def se(s, X):
        F = feats(X) - s.mu
        return s.sig * np.sqrt(((F @ s.inv) * F).sum(1))


def climb(model, c, steps, kappa=1.0):
    """Best single swap again and again on the model's cautious estimate (`kappa` standard
    errors below its guess), at most `steps` swaps and 3 lands from `c`: outside the decks
    it has seen, the model's products run away."""
    x = c.copy()
    low = lambda X: model.pred(X) - kappa * model.se(X)
    v = low(x[None])[0]
    for _ in range(steps):
        outs = np.nonzero(x * ~locked)[0]
        ins = np.nonzero(((x == 0) | (np.arange(nv) >= nc)) & ~banned)[0]
        O, I = [g.ravel() for g in np.meshgrid(outs, ins)]
        keep = (O != I) & (x @ CON - CON[O] + CON[I] <= LIM).all(1)
        shift = x @ is_land - c @ is_land + is_land[I].astype(int) - is_land[O]
        keep &= np.abs(shift) <= 3
        O, I = O[keep], I[keep]
        C = np.repeat(x[None], len(O), 0)
        r = np.arange(len(O))
        C[r, O] -= 1
        C[r, I] += 1
        p = low(C)
        j = int(np.argmax(p))
        if p[j] < v + 0.05:
            break
        x, v = C[j], p[j]
    return x, model.pred(x[None])[0]


# ---- the search -----------------------------------------------------------------------
islands = {n: start(n) for n in P if not a.starts or n in a.starts.split(",")}
for f in filter(None, a.from_decks.split(",")):
    x = vec(read(f)[1])
    for o in np.nonzero(x * banned)[0]:
        x[o] -= 1
    for i in np.nonzero(locked & (x == 0))[0]:
        x[i] = 1
    while x.sum() < SIZE:
        x[ix["Plains"]] += 1
    while x.sum() > SIZE:  # over by a locked card: the most common basic makes room
        x[nc + int(np.argmax(x[nc:]))] -= 1
    islands[os.path.basename(f)[:-4]] = x
hist = {n: [deck_of(x)] for n, x in islands.items()}
allX, allW, allT = [], [], []
if a.warm:
    z = np.load(a.warm, allow_pickle=True)
    M = np.zeros((len(z["X"]), nv), np.int16)
    for j, n in enumerate(z["names"]):
        M[:, ix[str(n)]] = z["X"][:, j]
    allX.append(M), allW.append(z["W"]), allT.append(z["T"])
pull = np.zeros(nv)
t0 = time.time()
for g in range(a.gens):
    X = np.vstack([variants(x, a.decks, 14 if g == 0 and not a.warm else 8, pull,
                           # Look past the budget at first: a card's worth has to be known to be bought.
                           LIM if g >= a.gens // 2 else np.full(3, 1e9)) for x in islands.values()])
    # Mixed order, so every start meets every table alike.
    X = X[rng.permutation(len(X))]
    W = play(X, a.seed + 1 + g)
    allX.append(X), allW.append(W), allT.append(np.arange(len(X)) % 6)
    X, W, tab = np.vstack(allX), np.vstack(allW), np.concatenate(allT)
    np.savez_compressed(f"{a.out}/games.npz", X=X, W=W, T=tab, names=np.array(names, object))
    m = Model(X, W, tab)
    b0 = m.pred(BASE[None])[0]
    print(f"gen {g}: {len(X)} decks, {8*len(X)} games, {time.time()-t0:.0f}s; held-out R2 cards only "
          f"{m.lin:.4f}, best {m.r2:.4f} (l1 {m.l1}, l2 {m.l2}); current list predicted {b0:.1f}", flush=True)
    for n in islands:
        before = m.pred(islands[n][None])[0] - b0
        x, v = climb(m, islands[n], 12)
        islands[n] = x
        hist[n].append(deck_of(x))
        print(f"  {n:14s} {before:+6.1f} -> {v-b0:+5.1f}  lands {int(x@ATT[:,0])}, "
              f"{int(np.maximum(BASE-x,0).sum())} cards from current", flush=True)
    json.dump(hist, open(f"{a.out}/centres.json", "w"))
    pull = np.clip(m.w[:nv], -4, 4) * 0.35
order = np.argsort(-m.w[:nc])
# How far a few swaps get: the ladder from the current list.
ladder = {}
for k in (2, 4, 6, 8, 12, 16):
    x, v = climb(m, BASE, k)
    ladder[k] = deck_of(x)
    print(f"  {k:2d} swaps from the current list: {v-b0:+.1f}")
json.dump(ladder, open(f"{a.out}/ladder.json", "w"))
print("cards by model:", ", ".join(f"{names[i]} {m.w[i]:+.1f}" for i in order[:30]))
