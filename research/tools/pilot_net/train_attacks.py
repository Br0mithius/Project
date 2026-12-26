"""Trains the attack network (src/playtest/attack.rs) on what teach_games wrote with
MSH_TEACH_ATTACK=1 MSH_ATT_FEATS=1, or, with --blocks first, the blocks network
(src/playtest/block.rs) on what it wrote with MSH_TEACH_BLOCKS=1.

  train_attacks.py [--blocks] fit <out.bin> <file or glob>...
  train_attacks.py [--blocks] judge <net.bin> <file or glob>...   its gain on other games

Gain: points of win rate a decision, by games won only, of the network's attack over the bot's own
(± over games). It learns from half games won, half the win chance two rounds on. Needs numpy and
jax (CPU); 1.4 million choices take about 3 minutes and 3 GB."""
import glob, sys
import numpy as np, jax, jax.numpy as jnp

BLOCKS = "--blocks" in sys.argv
STATE, CAND, WAYS = (30, 50, 14) if BLOCKS else (26, 58, 14)  # block.rs, attack.rs
SIZES = (32, 16)  # learned.rs: H1, H2
LIMIT = 4.0  # learned.rs: LIMIT


def read(path):
    """A file's choices: board, attacks, their leads by games won and by chance, which are there,
    the game each belongs to, and how many games there were."""
    b = np.fromfile(path, np.uint8)
    at, games = 0, 0
    boards, attacks, won, chance, count, game = [], [], [], [], [], []
    while at < len(b):
        size = int(b[at : at + 4].view("<u4")[0])
        a = b[at + 24 : at + 24 + size].view("<f4")
        at += 24 + size
        i, scored = 0, None
        while i < len(a):
            if a[i] < 0:  # what the network is told of the attacks scored just before
                n = int(a[i + 1])
                boards.append(a[i + 2 : i + 2 + STATE])
                i += 2 + STATE
                attacks.append(a[i : i + n * CAND].reshape(n, CAND))
                i += n * CAND
                won.append(scored[0]), chance.append(scored[1])
                count.append(n), game.append(games)
            else:  # attacks, deals, seat, round; then an attack a row: what it is, scores
                n, d = int(a[i]), int(a[i + 1])
                rows = a[i + 4 : i + 4 + n * (3 + 2 * d)].reshape(n, 3 + 2 * d)
                i += 4 + rows.size
                c, w = rows[:, 3 : 3 + d].mean(1), rows[:, 3 + d :].mean(1)
                scored = w - w[0], c - c[0]
        games += 1
    n = np.array(count)
    row = np.repeat(np.arange(len(n)), n)
    col = np.arange(n.sum()) - np.repeat(np.cumsum(n) - n, n)
    C = np.zeros((len(n), WAYS, CAND), np.float16)
    C[row, col] = np.concatenate(attacks).clip(-LIMIT, LIMIT)
    M = np.zeros((len(n), WAYS), bool)
    M[row, col] = True
    leads = []
    for x in (won, chance):
        leads.append(np.zeros((len(n), WAYS), np.float32))
        leads[-1][row, col] = np.concatenate(x)
    return [np.array(boards).clip(-LIMIT, LIMIT).astype(np.float16), C, *leads, M, np.array(game), games]


def load(patterns):
    files = [f for p in patterns for f in sorted(glob.glob(p))]
    assert files, patterns
    parts = [read(f) for f in files]
    first = np.cumsum([0] + [p[6] for p in parts])
    out = [np.concatenate([p[k] for p in parts]) for k in range(5)]
    return out + [np.concatenate([p[5] + f for p, f in zip(parts, first)]), int(first[-1])]


def inputs(S, C, M, mean, sd):
    S, C = S.astype(jnp.float32), C.astype(jnp.float32)
    every = lambda x: jnp.repeat(x, WAYS, 1)
    x = jnp.concatenate([every(S[:, None]), C, every(C[:, :1])], -1)
    return jnp.where(M[..., None], (x - mean) / sd, 0)


def scores(net, x, M):
    for i, (w, b) in enumerate(net):
        x = x @ w + b
        if i < len(net) - 1:
            x = jax.nn.relu(x)
    z = x[..., 0]
    return jnp.where(M, z - z[:, :1], -1e9)


def fit(S, C, won, chance, M, seed=0, epochs=8, batch=1024, rate=3e-3, decay=1e-2, drop=0.1):
    """Maximises the expected lead of an attack drawn by the scores (AdamW, cosine rate)."""
    lead = 0.5 * won + 0.5 * chance
    i = np.random.default_rng(0).choice(len(S), min(40000, len(S)), False)
    x = np.asarray(inputs(S[i], C[i], M[i], 0.0, 1.0))[M[i]]
    mean, sd = x.mean(0), np.maximum(x.std(0), 0.05)
    sizes = (len(mean),) + SIZES + (1,)
    keys = jax.random.split(jax.random.PRNGKey(seed), 9)
    net = [
        (jax.random.normal(k, (a, b)) * (2 / a) ** 0.5 * (1 if b > 1 else 0.1), jnp.zeros(b))
        for k, a, b in zip(keys, sizes[:-1], sizes[1:])
    ]
    steps = epochs * (len(S) // batch)

    def loss(net, s, c, l, m, key):
        x = inputs(s, c, m, mean, sd)
        x = x * jax.random.bernoulli(key, 1 - drop, (len(x), 1, x.shape[2])) / (1 - drop)
        return -100 * (jax.nn.softmax(scores(net, x, m)) * l).sum(1).mean()

    @jax.jit
    def step(net, m1, m2, t, key, *rows):
        g = jax.grad(loss)(net, *rows, key)
        m1 = jax.tree.map(lambda a, b: 0.9 * a + 0.1 * b, m1, g)
        m2 = jax.tree.map(lambda a, b: 0.999 * a + 0.001 * b * b, m2, g)
        r = rate * jnp.minimum(1, t / 200) * 0.5 * (1 + jnp.cos(jnp.pi * t / steps))

        def move(q, a, b):
            a, b = a / (1 - 0.9**t), b / (1 - 0.999**t)
            return q - r * (a / (jnp.sqrt(b) + 1e-8) + (decay * q if q.ndim > 1 else 0))

        return jax.tree.map(move, net, m1, m2), m1, m2

    m1 = jax.tree.map(jnp.zeros_like, net)
    m2, t = m1, 0
    rng, key = np.random.default_rng(seed), jax.random.PRNGKey(seed + 1)
    for _ in range(epochs):
        order = rng.permutation(len(S))
        for j in range(0, len(S) - batch + 1, batch):
            t, k = t + 1, np.sort(order[j : j + batch])
            key, sub = jax.random.split(key)
            net, m1, m2 = step(net, m1, m2, float(t), sub, S[k], C[k], lead[k], M[k])
    return net, mean, sd


def write(net, mean, sd, path):
    """The layout learned.rs reads; the scaling goes into the first layer."""
    net = [(np.asarray(w, np.float32), np.asarray(b, np.float32)) for w, b in net]
    w = net[0][0] / sd[:, None]
    net[0] = (w, net[0][1] - mean @ w)
    sizes = [w.shape[0] for w, _ in net] + [1]
    parts = [np.array([len(sizes)] + sizes)] + [x.ravel() for layer in net for x in layer]
    np.concatenate(parts).astype("<f4").tofile(path)


def read_net(path):
    b = np.fromfile(path, "<f4")
    sizes, at, net = b[1 : 1 + int(b[0])].astype(int), 1 + int(b[0]), []
    for a, c in zip(sizes[:-1], sizes[1:]):
        net.append((b[at : at + a * c].reshape(a, c), b[at + a * c : at + a * c + c]))
        at += a * c + c
    return net


rate_all = jax.jit(lambda net, s, c, m: scores(net, inputs(s, c, m, 0.0, 1.0), m))

if __name__ == "__main__":
    what, path, *files = [a for a in sys.argv[1:] if a != "--blocks"]
    if what == "fit":
        S, C, won, chance, M, _, games = load(files)
        print(f"{len(S)} choices of {games} games", flush=True)
        write(*fit(S, C, won, chance, M), path)
    else:
        for pattern in files:
            S, C, won, _, M, game, games = load([pattern])
            net, n = read_net(path), 8192
            pick = [np.asarray(rate_all(net, S[i : i + n], C[i : i + n], M[i : i + n])) for i in range(0, len(S), n)]
            pick = np.concatenate(pick).argmax(1)
            x = 100 * won[np.arange(len(S)), pick]
            se = np.bincount(game, x, games).std() * games**0.5 / len(x)
            print(f"{pattern}: {x.mean():+.3f} ± {se:.3f} a decision, {len(x)} decisions, changes {(pick > 0).mean():.0%}")
