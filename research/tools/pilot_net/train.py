"""Trains the learned pilot's network (src/playtest/learned.rs) on what teach_games wrote.

  train.py fit <out.bin> <file or glob>[=weight]...   the network the app ships
  train.py cv <file or glob>...                       its gain on decks left out of the training

Gain: the lead teach_games wrote (half games won, half the win chance two rounds on, in points) of
the network's play over the ordinary bot's, a decision. Judge a network on files written with
MSH_TEACH_WON=1, by games won alone. Needs numpy and jax (CPU). SIZES="(32,16)" (learned.rs: H1, H2) and EPOCHS=8 are the app's."""
import glob, os, sys
import numpy as np, jax, jax.numpy as jnp

STATE, PLAIN, KINDS, GROUPS = 40, 72, 27, 3  # learned.rs
CAND = PLAIN + KINDS * GROUPS
WIDTH = 8
LIMIT = 4.0  # learned.rs: LIMIT
SIZES = eval(os.environ.get("SIZES", "(32, 16)"))
EPOCHS = int(os.environ.get("EPOCHS", "8"))


def load(files):
    """Each decision's board, candidates (padded to WIDTH), leads and deck."""
    S, C, L, M, D = [], [], [], [], []
    for number, path in enumerate(files):
        b = np.fromfile(path, np.uint8)
        at = 0
        while at < len(b):
            head = b[at : at + 24].view(np.uint32)
            a = b[at + 24 : at + 24 + head[0]].view(np.float32)
            at += 24 + int(head[0])
            i = 0
            while i < len(a):
                n, seat = int(a[i]), int(a[i + 1])
                s = a[i + 3 : i + 3 + STATE]
                i += 3 + STATE
                rows = a[i : i + n * (2 + CAND)].reshape(n, 2 + CAND)
                i += n * (2 + CAND)
                c = np.zeros((WIDTH, CAND), np.float16)
                lead, there = np.zeros(WIDTH, np.float32), np.zeros(WIDTH, bool)
                c[:n], lead[:n], there[:n] = rows[:, 2:].clip(-LIMIT, LIMIT), rows[:, 0], True
                S.append(s.clip(-LIMIT, LIMIT).astype(np.float16))
                C.append(c), L.append(lead), M.append(there), D.append(int(head[2 + seat]))
    return [np.stack(x) for x in (S, C, L, M)] + [np.array(D)]


def inputs(S, C, M, mean, sd):
    S, C = S.astype(jnp.float32), C.astype(jnp.float32)
    own = jnp.repeat(C[:, :1], WIDTH, 1)
    x = jnp.concatenate([jnp.repeat(S[:, None], WIDTH, 1), C, own], -1)
    return jnp.where(M[..., None], (x - mean) / sd, 0)


def scale(S, C, M):
    i = np.random.default_rng(0).choice(len(S), min(60000, len(S)), False)
    x = np.asarray(inputs(S[i], C[i], M[i], 0.0, 1.0))[M[i]]
    return x.mean(0), np.maximum(x.std(0), 0.05)


def scores(net, x, M):
    for i, (w, b) in enumerate(net):
        x = x @ w + b
        if i < len(net) - 1:
            x = jax.nn.relu(x)
    z = x[..., 0]
    return jnp.where(M, z - z[:, :1], -1e9)


def fit(S, C, L, M, weight, mean, sd, seed=0, batch=512, rate=2e-3, decay=1e-2, drop=0.1):
    """Maximises the expected lead of a play drawn by the scores (AdamW, cosine rate)."""
    sizes = (len(mean),) + tuple(SIZES) + (1,)
    keys = jax.random.split(jax.random.PRNGKey(seed), len(sizes))
    net = [
        (jax.random.normal(k, (a, b)) * (2 / a) ** 0.5 * (1 if b > 1 else 0.1), jnp.zeros(b))
        for k, a, b in zip(keys, sizes[:-1], sizes[1:])
    ]
    steps = EPOCHS * (len(L) // batch)

    def loss(net, s, c, l, m, w, key):
        x = inputs(s, c, m, mean, sd)
        x = x * jax.random.bernoulli(key, 1 - drop, (len(x), 1, x.shape[2])) / (1 - drop)
        return -100 * ((jax.nn.softmax(scores(net, x, m)) * l).sum(1) * w).mean()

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
    for _ in range(EPOCHS):
        order = rng.permutation(len(L))
        for i in range(0, len(L) - batch + 1, batch):
            t, k = t + 1, order[i : i + batch]
            key, sub = jax.random.split(key)
            net, m1, m2 = step(net, m1, m2, float(t), sub, S[k], C[k], L[k], M[k], weight[k])
    return net


rate_all = jax.jit(lambda net, s, c, m, mean, sd: scores(net, inputs(s, c, m, mean, sd), m))


def gains(net, S, C, L, M, mean, sd):
    picks = [
        np.asarray(rate_all(net, S[i : i + 8192], C[i : i + 8192], M[i : i + 8192], mean, sd)).argmax(1)
        for i in range(0, len(S), 8192)
    ]
    return 100 * L[np.arange(len(L)), np.concatenate(picks)]


def write(net, mean, sd, path):
    """The layout learned.rs reads; the scaling goes into the first layer."""
    net = [(np.asarray(w, np.float32), np.asarray(b, np.float32)) for w, b in net]
    w, b = net[0]
    w = w / sd[:, None]
    net[0] = (w, b - mean @ w)
    sizes = [w.shape[0] for w, _ in net] + [1]
    parts = [np.array([len(sizes)] + sizes)] + [x.ravel() for layer in net for x in layer]
    np.concatenate(parts).astype("<f4").tofile(path)


def gather(args):
    data, weight = [], []
    for a in args:
        pattern, _, w = a.partition("=")
        files = sorted(glob.glob(pattern))
        assert files, pattern
        data.append(load(files))
        weight.append(np.full(len(data[-1][2]), float(w or 1), np.float32))
        print(f"{pattern}: {len(weight[-1])} decisions", flush=True)
    return [np.concatenate(x) for x in zip(*data)], np.concatenate(weight), np.concatenate(
        [np.full(len(w), k) for k, w in enumerate(weight)]
    )


if __name__ == "__main__":
    what = sys.argv[1]
    (S, C, L, M, deck), weight, group = gather(sys.argv[3 if what == "fit" else 2 :])
    mean, sd = scale(S, C, M)
    if what == "fit":
        net = fit(S, C, L, M, weight, mean, sd)
        write(net, mean, sd, sys.argv[2])
    else:
        # Ten decks in a row come from one league list (league_style_decks.py): left out together.
        half, g = deck // 10 % 2, np.zeros(len(L))
        for k in range(2):
            tr, te = half != k, half == k
            net = fit(S[tr], C[tr], L[tr], M[tr], weight[tr], mean, sd)
            g[te] = gains(net, S[te], C[te], L[te], M[te], mean, sd)
        for k in np.unique(group):
            x = g[group == k]
            print(f"group {k}: {x.mean():+.3f} ± {x.std() / len(x) ** 0.5:.3f} points a decision")
