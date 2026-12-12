#!/usr/bin/env python3
"""Sim vs real: does the simulator predict real league games? (research/METHODOLOGY.md section 7)

    python3 research/tools/calibration.py [--games N] [--focus K] [--record]

Needs the `baseline` example (`cargo build --profile ci --example baseline`). Run from the repo root.

1. Logged games (`league_data/real_games.tsv`). For each distinct pod the simulator plays N games
   (`baseline --hero <hero deck> <the other three>`, the table weighing the hero by the default focus,
   or `--focus K`); a pod with unknown seats ("?") plays the hero against the whole league field.
   Per game: the predicted chance of what happened (the winner's seat when the pod is known,
   else the hero's win or loss). Reported:
   - hero record vs the sum of predicted chances, with the exact Poisson-binomial two-sided p
     and the 95% Wilson interval of the real rate;
   - log-loss per game (nats) of the simulator and of the base rate (1 in 4), and their
     difference with a bootstrap 95% interval over games. Negative = the simulator beats chance.
2. Leaderboard records (`league_data/real_results.md`): each player's real wins and games against
   the league-wide win rate of their current deck file in random pods (no hero). The decks have
   changed since, so this is a rough check of the table's ordering, not of today's lists.

`--record` appends the two scoreboard rows (calibration_thanos_abs_pts, calibration_league_logloss).
"""
import csv, datetime, math, os, random, re, subprocess, sys, tempfile, shutil

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DECKS = os.path.join(ROOT, "league_data", "decks")
GAMES_TSV = os.path.join(ROOT, "league_data", "real_games.tsv")
LEADERBOARD = os.path.join(ROOT, "league_data", "real_results.md")
BOARD = os.path.join(ROOT, "research", "metrics", "scoreboard.tsv")
FIELD = ["Andrew.txt", "Drake.txt", "JD.txt", "Javi.txt", "John.txt", "Spencer.txt", "Thomas.txt", "Will.txt"]
# Leaderboard player -> deck file today (the decks they play now; Brom's is the hero list).
PLAYER_DECK = {p: p + ".txt" for p in ["Andrew", "Drake", "JD", "Javi", "John", "Spencer", "Thomas", "Will"]}
# Players whose leaderboard record was with another commander than today's deck file.
CHANGED = {"JD": "Titania then, Nick Fury now", "Spencer": "Smaug then, Ramos now",
           "Javi": "Thranduil then, Super-Skrull now", "John": "The Great Goblin then, Elrond now"}


def example(name):
    for prof in ("ci", "release"):
        p = os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")), prof, "examples", name)
        if os.path.exists(p):
            return p
    sys.exit(f"build it first: cargo build --profile ci --example {name}")


def data_dir():
    d = tempfile.mkdtemp(prefix="calib_")
    for src in ("data", os.path.join("research", "s5_setup")):
        for f in os.listdir(os.path.join(ROOT, src)):
            p = os.path.join(ROOT, src, f)
            if os.path.isfile(p):
                shutil.copy(p, d)
    return d


def run_baseline(d, games, decks, hero=None, focus=None):
    """{deck label: win probability} from `baseline`."""
    cmd = [example("baseline"), d, str(games), "--seed", "20261212"]
    if hero:
        cmd += ["--hero", os.path.join(DECKS, hero)]
    if focus is not None:
        cmd += ["--focus", str(focus)]
    cmd += [os.path.join(DECKS, f) for f in decks]
    out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
    res = {}
    for line in out.splitlines():
        m = re.match(r"\s*([\d.]+)\s+([\d.]+)\s+(\d+)\s+(HERO )?(.+?) \[", line)
        if m:
            res[(m.group(5), bool(m.group(4)))] = float(m.group(1)) / 100
    return res


def read_games():
    rows = []
    with open(GAMES_TSV, newline="") as f:
        lines = [l for l in f if not l.startswith("#")]
    for r in csv.DictReader(lines, delimiter="\t"):
        seats = []
        for s in r["pod"].split(";"):
            s = s.strip()
            if s == "?":
                seats.append(None)
            else:
                p, deck = s.split("=", 1)
                seats.append((p.strip(), deck.strip()))
        r["seats"] = seats
        rows.append(r)
    return rows


def wilson(k, n, z=1.96):
    if n == 0:
        return (0.0, 1.0)
    p = k / n
    d = 1 + z * z / n
    c = p + z * z / (2 * n)
    h = z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n))
    return ((c - h) / d, (c + h) / d)


def poisson_binomial_p(ps, k):
    """Two-sided exact p: total probability of outcomes no more likely than k wins."""
    dist = [1.0]
    for p in ps:
        new = [0.0] * (len(dist) + 1)
        for i, q in enumerate(dist):
            new[i] += q * (1 - p)
            new[i + 1] += q * p
        dist = new
    return min(1.0, sum(q for q in dist if q <= dist[k] * (1 + 1e-9)))


def bootstrap_ci(xs, reps=10000, seed=1):
    rnd = random.Random(seed)
    n = len(xs)
    means = sorted(sum(rnd.choice(xs) for _ in range(n)) / n for _ in range(reps))
    return means[int(0.025 * reps)], means[int(0.975 * reps) - 1]


def main():
    a = sys.argv[1:]
    games = int(a[a.index("--games") + 1]) if "--games" in a else 4000
    focus = float(a[a.index("--focus") + 1]) if "--focus" in a else None
    d = data_dir()
    rows = read_games()
    cache = {}
    hero_ps, hero_wins, ll_sim, ll_base = [], 0, [], []
    print(f"Logged real games: {len(rows)} ({GAMES_TSV}); simulator {games} games per pod, focus "
          f"{'default' if focus is None else focus}\n")
    for r in rows:
        hero = r["hero"]
        hero_deck = next(dk for s in r["seats"] if s for p, dk in [s] if p == hero)
        known = [s for s in r["seats"] if s and s[0] != hero]
        full = all(r["seats"]) and len(r["seats"]) == 4
        key = (hero_deck, tuple(dk for _, dk in known) if full else ("field",))
        if key not in cache:
            others = [dk for _, dk in known] if full else FIELD
            cache[key] = run_baseline(d, games, others, hero=hero_deck, focus=focus)
        res = cache[key]
        stem = hero_deck[:-4]
        p_hero = next(v for (lab, is_hero), v in res.items() if is_hero)
        won = r["winner"] == hero
        hero_ps.append(p_hero)
        hero_wins += won
        if full and r["winner"] not in ("other", "unknown"):
            wdeck = dict(r["seats"])[r["winner"]][:-4] if r["winner"] != hero else None
            p_w = p_hero if won else next(v for (lab, is_hero), v in res.items() if not is_hero and lab == wdeck)
            ll_sim.append(-math.log(max(p_w, 1e-3)))
            ll_base.append(-math.log(0.25))
            what = f"{r['winner']} won (sim {p_w:.1%})"
        else:
            p = p_hero if won else 1 - p_hero
            ll_sim.append(-math.log(max(p, 1e-3)))
            ll_base.append(-math.log(0.25 if won else 0.75))
            what = f"{hero} {'won' if won else 'lost'} (sim {hero} {p_hero:.1%}, pod {'known' if full else 'unknown'})"
        print(f"  game {r['game']:>3} {r['date']:<10} {what}")
    n = len(rows)
    exp = sum(hero_ps)
    lo, hi = wilson(hero_wins, n)
    pval = poisson_binomial_p(hero_ps, hero_wins)
    diff = [s - b for s, b in zip(ll_sim, ll_base)]
    dlo, dhi = bootstrap_ci(diff)
    abs_pts = abs(hero_wins / n - exp / n) * 100
    print(f"\nHero record: {hero_wins} of {n} = {hero_wins / n:.1%} (95% Wilson {lo:.1%}-{hi:.1%}); "
          f"simulator expected {exp:.2f} wins = {exp / n:.1%}; exact two-sided p = {pval:.2f}")
    print(f"Log-loss per game: simulator {sum(ll_sim) / n:.3f}, base rate {sum(ll_base) / n:.3f}, "
          f"difference {sum(diff) / n:+.3f} nats (95% bootstrap {dlo:+.3f} to {dhi:+.3f}; negative = better than chance)")

    # 2. Leaderboard records against league-wide win rates of today's deck files.
    lb = []
    for line in open(LEADERBOARD):
        m = re.match(r"\|\s*(\w+)\s*\|[^|]*\|[^|]*\|\s*(\d+)\s*\|\s*(\d+)-(\d+)", line)
        if m and m.group(1) in PLAYER_DECK:
            lb.append((m.group(1), int(m.group(2)), int(m.group(3))))
    if lb:
        res = run_baseline(d, games, [PLAYER_DECK[p] for p, _, _ in lb])
        print(f"\nLeaderboard (league_data/real_results.md) vs today's deck files in random pods of the {len(lb)} "
              f"decks (no focus; the decks have changed since):")
        acc = {True: [0.0, 0.0, 0], False: [0.0, 0.0, 0]}  # same commander?: [sim, base, games]
        for p, g, w in lb:
            q = next(v for (lab, h), v in res.items() if lab == p)
            same = p not in CHANGED
            acc[same][0] += -(w * math.log(max(q, 1e-3)) + (g - w) * math.log(max(1 - q, 1e-3)))
            acc[same][1] += -(w * math.log(0.25) + (g - w) * math.log(0.75))
            acc[same][2] += g
            l2, h2 = wilson(w, g)
            print(f"  {p:<8} real {w}-{g - w} ({w / g:.0%}, 95% {l2:.0%}-{h2:.0%})   sim {q:.0%}"
                  + ("" if same else f"   (commander changed: {CHANGED[p]})"))
        s_, b_, n_ = acc[True]
        print(f"  log-loss per player-game, same commanders only: simulator {s_ / n_:.3f}, base rate {b_ / n_:.3f} ({n_} player-games)")
        s2, b2, n2 = s_ + acc[False][0], b_ + acc[False][1], n_ + acc[False][2]
        print(f"  all players: simulator {s2 / n2:.3f}, base rate {b2 / n2:.3f} ({n2} player-games). A point check:"
              f" player-games in one pod share one winner, so no interval is given.")
    shutil.rmtree(d, ignore_errors=True)

    if "--record" in a:
        commit = subprocess.run(["git", "-C", ROOT, "rev-parse", "--short=7", "HEAD"],
                                capture_output=True, text=True).stdout.strip()
        sim = re.search(r"pub const SIM_VERSION: u32 = (\d+);",
                        open(os.path.join(ROOT, "src", "playtest", "simvalues.rs")).read()).group(1)
        today = datetime.date.today().isoformat()
        se_ll = (dhi - dlo) / (2 * 1.96)
        with open(BOARD, "a", newline="") as f:
            f.write(f"calibration_thanos_abs_pts\t{today}\t{commit}\t{sim}\t{abs_pts:.1f}\t0\t0\t{n}\tconfirmed\t"
                    f"research/tools/calibration.py --games {games}\treal {hero_wins}/{n} (Wilson {lo:.0%}-{hi:.0%}) "
                    f"vs sim {exp / n:.1%}; exact p={pval:.2f}\n")
            f.write(f"calibration_league_logloss\t{today}\t{commit}\t{sim}\t{sum(diff) / n:.3f}\t{se_ll:.3f}\t0\t{n}\t"
                    f"confirmed\tresearch/tools/calibration.py --games {games}\tsim minus base-rate log-loss over {n} "
                    f"logged games; bootstrap 95% {dlo:+.3f}..{dhi:+.3f}\n")
        print("\nRecorded in research/metrics/scoreboard.tsv")


if __name__ == "__main__":
    main()
