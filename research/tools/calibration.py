#!/usr/bin/env python3
"""Sim vs real: does the simulator predict real league games? (research/METHODOLOGY.md section 7)

    python3 research/tools/calibration.py [--games N] [--focus K] [--record]

Builds the `baseline` example (ci profile) first. Run from anywhere in the repo.

    python3 research/tools/calibration.py --import <app export> --as <player> [--deck <file>] [--format 75]

adds the rows of the app's `games tsv` export (real_games.tsv in your data folder) to
league_data/real_games.tsv: "me" becomes the player, the deck becomes --deck (a file in
league_data/decks/), an opponent without a deck file becomes "?", and rows already there are skipped.
The phone's game log ("Copy the game log" on the Game night page, or a data folder's games.json) can be
imported too: save it as a .json file. It holds the list played, so --deck is needed only for games logged
without one; a list that isn't in league_data/decks/ yet is added there.

1. Logged games (`league_data/real_games.tsv`). For each distinct pod the simulator plays N games
   (`baseline --hero <hero deck> <the other three>`, the table weighing the hero by the default focus,
   or `--focus K`); a pod with unknown seats ("?") plays the hero against the whole league field.
   Per game: the predicted chance of what happened (the winner's seat when the pod is known,
   else the hero's win or loss). Reported:
   A game of 3 or 5 players is kept in the file but left out of every number: the simulator plays
   four-player pods only.
   - hero record vs the sum of predicted chances, with the exact Poisson-binomial two-sided p
     and the 95% Wilson interval of the real rate;
   - log-loss per game (nats) of the simulator and of the base rate (1 in 4), and their
     difference with a bootstrap 95% interval over games. Negative = the simulator beats chance.
2. Leaderboard records (`league_data/real_results.md`): each player's real wins and games against
   the league-wide win rate of their current deck file in random pods (no hero). The decks have
   changed since, so this is a rough check of the table's ordering, not of today's lists.

3. Held-out (the headline, calibration_heldout_logloss): log-loss minus base rate over logged games
   dated after CALIBRATED_THROUGH (the last time a simulator parameter was fitted to real results),
   bootstrap over games. Decision rule: the simulator predicts real games better than chance only when
   this interval's upper end is below 0. Everything up to that date is in-sample: the archenemy focus
   was tuned to Brom's logged games and the Will/Drake stand-ins toward their leaderboard records.
4. Fit check (calibration_all_logloss, never a claim): the logged games and the same-commander
   leaderboard players, one unit each with equal weights, bootstrap over units. The leaderboard
   players sat in the same pods (one's win is another's loss) and logged games 1-6 are Brom's nights
   from the same leaderboard, so the units are not independent and the interval is optimistic.

`--record` appends the scoreboard rows (calibration_thanos_abs_pts, calibration_league_logloss,
calibration_all_logloss, calibration_heldout_logloss).
"""
import csv, datetime, json, math, os, random, re, subprocess, sys, tempfile, shutil

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
DECKS = os.path.join(ROOT, "league_data", "decks")
GAMES_TSV = os.path.join(ROOT, "league_data", "real_games.tsv")
LEADERBOARD = os.path.join(ROOT, "league_data", "real_results.md")
BOARD = os.path.join(ROOT, "research", "metrics", "scoreboard.tsv")
FIELD = ["Andrew.txt", "Drake.txt", "JD.txt", "Javi.txt", "John.txt", "Spencer.txt", "Thomas.txt", "Will.txt"]
# Leaderboard player -> deck file today (the decks they play now; Brom's is the hero list).
PLAYER_DECK = {p: p + ".txt" for p in ["Andrew", "Drake", "JD", "Javi", "John", "Spencer", "Thomas", "Will"]}
# Players whose leaderboard record was with another commander than today's deck file.
# Simulator parameters were fitted to the real results dated up to here: archenemy focus 1.3 to Brom's
# 3 of 8 (logged games 1-8), the Will/Drake stand-ins toward their leaderboard ~38%. Results up to this
# date are in-sample (a fit check); only games logged after it are held-out evidence. Move it forward
# whenever a parameter is refitted to newer games.
# 2026-12-13: Will's stand-in refitted toward his 13 Dec playgroup Elo record (PrismGod, 5 of 11;
# research/burst_turns_2026-12-13.md), and Drake's toward Drakorex's 3 of 11, so games up to 13 Dec
# are in-sample.
# 2026-12-23: of several lists each opponent could own, the one nearest their Mana Mixer record (20 games
# through 10 Dec) was kept (research/opponent_decks_2026-12-23.md).
CALIBRATED_THROUGH = "2026-12-23"
CHANGED = {"JD": "Titania then, Nick Fury now", "Spencer": "Smaug then, Ramos now",
           "Javi": "Thranduil then, Super-Skrull now", "John": "The Great Goblin then, Elrond now"}


def example(name):
    """Build the example first (a stale binary from an older commit gives old numbers)."""
    tgt = os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target"))
    subprocess.run(["cargo", "build", "--quiet", "--profile", "ci", "--example", name], cwd=ROOT, check=True)
    return os.path.join(tgt, "ci", "examples", name)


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


def ratio_bootstrap(units, reps=10000, seed=2):
    """95% interval of sum(diff)/sum(n), resampling whole (diff, n) units."""
    rnd = random.Random(seed)
    k = len(units)
    vals = []
    for _ in range(reps):
        pick = [rnd.choice(units) for _ in range(k)]
        vals.append(sum(d for d, _ in pick) / sum(n for _, n in pick))
    vals.sort()
    return vals[int(0.025 * reps)], vals[int(0.975 * reps) - 1]


def deck_cards(text):
    """A decklist as (sorted commanders, {card: count}): two texts of one list compare equal."""
    cmd, main, part = [], {}, None
    for line in text.splitlines():
        line = line.strip()
        if line.lower() in ("commander", "deck"):
            part = line.lower()
            continue
        m = re.match(r"(\d+)x?\s+(.+)", line)
        if not m:
            continue
        if part == "commander":
            cmd.append(m.group(2))
        else:
            main[m.group(2)] = main.get(m.group(2), 0) + int(m.group(1))
    return sorted(cmd), main


def deck_file(player, g):
    """The file in league_data/decks/ holding the list played in `g` (added if it is new), or None."""
    want = deck_cards(g.get("deck") or "")
    if not want[1]:
        return None
    for f in sorted(os.listdir(DECKS)):
        if f.endswith(".txt") and deck_cards(open(os.path.join(DECKS, f)).read()) == want:
            return f
    name = re.sub(r"[^\w ()+'-]", "", g.get("deck_name") or "list").strip() or "list"
    f = f"{player} - {name} ({g['date']}).txt"
    k = 2
    while os.path.exists(os.path.join(DECKS, f)):
        f = f"{player} - {name} ({g['date']}, {k}).txt"
        k += 1
    with open(os.path.join(DECKS, f), "w") as out:
        out.write(g["deck"].rstrip() + "\n")
    print(f"  added the list played on {g['date']} as league_data/decks/{f}")
    return f


def rows_from_json(path, player):
    """The app's games.json as rows of its `games tsv` export (src/games.rs, GameLog::to_tsv)."""
    rows = []
    for i, g in enumerate(json.load(open(path))["games"]):
        pod = []
        for o in g["opponents"]:
            f = os.path.join(DECKS, f"{o['player']}.txt")
            brought = sorted(c for c in (o.get("commander") or "").split(" + ") if c)
            if brought and os.path.isfile(f) and deck_cards(open(f).read())[0] != brought:
                print(f"  note: {o['player']} played {o['commander']} on {g['date']}, not the deck in "
                      f"{o['player']}.txt; that seat becomes \"?\"")
                pod.append("?")
            else:
                pod.append(f"{o['player']}={o['player']}.txt")
        seat = g.get("our_seat", 0)
        pod.insert(max(seat, 1) - 1, f"me={deck_file(player, g) or ''}")
        while not seat and len(pod) < 4:
            pod.append("?")
        notes = [f"{g['turns']} turns"] if g.get("turns") else []
        if g.get("how"):
            notes.append(f"won by {g['how']}")
        if g.get("started"):
            t = g["started"] % 86400
            notes.append(f"started {t // 3600:02}:{t // 60 % 60:02} UTC")
        text = " ".join(g.get("notes", "").replace('"', "'").split())  # a quote would open a csv field
        rows.append({"game": str(i + 1), "date": g["date"], "session": str(g["session"]), "format": "",
                     "pod": ";".join(pod), "winner": "me" if g["won"] else g.get("winner") or "other",
                     "source": "app game log", "notes": "; ".join(notes + ([text] if text else []))})
    return rows


def import_games(a):
    src = a[a.index("--import") + 1]
    if "--as" not in a:
        sys.exit("--import needs --as <player> (who \"me\" is)")
    player = a[a.index("--as") + 1]
    deck = a[a.index("--deck") + 1] if "--deck" in a else None
    fmt = a[a.index("--format") + 1] if "--format" in a else "75"
    if deck and not os.path.exists(os.path.join(DECKS, deck)):
        sys.exit(f"no deck file {deck} in league_data/decks/")
    head = [l for l in open(GAMES_TSV) if l.startswith("#")]
    have = read_games()
    cols = ["game", "date", "session", "format", "pod", "winner", "hero", "source", "notes"]
    seen = {(r["date"], r["session"], r["pod"], r["winner"], r["notes"]) for r in have}

    def played(r):
        """Which game a row is (player, evening, start time), or None when no start was noted."""
        m = re.search(r"\bstarted (\d\d:\d\d) UTC", r["notes"])
        return (r["hero"], r["date"], m.group(1)) if m else None

    known = {played(r): {c: r[c] for c in cols} for r in have if played(r)}
    corrected = {}
    nxt = max((int(r["game"]) for r in have), default=0) + 1
    added = []
    if src.endswith(".json"):
        rows = rows_from_json(src, player)
    else:
        with open(src, newline="") as f:
            rows = list(csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t"))
    for r in rows:
        seats = []
        for s_ in r["pod"].split(";"):
            s_ = s_.strip()
            if s_ == "?" or "=" not in s_:
                seats.append("?")
                continue
            p, dk = s_.split("=", 1)
            if p == "me":
                p, dk = player, (dk or deck or "") if src.endswith(".json") else (deck or dk)
            if not os.path.isfile(os.path.join(DECKS, dk)):
                print(f"  note: no deck file {dk!r} for {p}; that seat becomes \"?\"")
                seats.append("?")
                continue
            seats.append(f"{p}={dk}")
        if not any(x.startswith(player + "=") for x in seats):
            sys.exit(f"row {r['game']}: {player}'s deck file not found; pass --deck <file in league_data/decks/>")
        winner = player if r["winner"] == "me" else r["winner"]
        row = {"game": "", "date": r["date"], "session": r["session"], "format": r["format"] or fmt,
               "pod": ";".join(seats), "winner": winner, "hero": player,
               "source": r["source"] or "app game log", "notes": r["notes"]}
        if (row["date"], row["session"], row["pod"], row["winner"], row["notes"]) in seen:
            continue
        # The same game with another result (corrected in the app) replaces its row.
        old = known.get(played(row))
        if old:
            row["game"] = old["game"]
            if row != old:
                old.update(row)
                if old not in added:
                    corrected[old["game"]] = old
            continue
        if played(row):
            known[played(row)] = row
        row["game"] = str(nxt)
        nxt += 1
        added.append(row)
    if corrected:
        lines = open(GAMES_TSV, newline="").read().splitlines(keepends=True)
        for i, line in enumerate(lines):
            new = corrected.get(line.split("\t", 1)[0])
            if new and not line.startswith("#"):
                lines[i] = "\t".join(new[c] for c in cols) + "\n"
        with open(GAMES_TSV, "w", newline="") as f:
            f.writelines(lines)
        print(f"Corrected {len(corrected)} games: {', '.join(corrected)}")
    if added:
        with open(GAMES_TSV, "a", newline="") as f:
            for row in added:
                f.write("\t".join(row[c] for c in cols) + "\n")
    print(f"Added {len(added)} games to {GAMES_TSV}" + ("" if added or corrected else " (all already there)"))


def main():
    a = sys.argv[1:]
    if "--import" in a:
        return import_games(a)
    games = int(a[a.index("--games") + 1]) if "--games" in a else 4000
    focus = float(a[a.index("--focus") + 1]) if "--focus" in a else None
    d = data_dir()
    rows = read_games()
    other = [r for r in rows if len(r["seats"]) != 4]
    if other:
        print(f"Left out: {len(other)} logged games that weren't four-player pods (games "
              f"{', '.join(r['game'] for r in other)}).")
        rows = [r for r in rows if len(r["seats"]) == 4]
    cache = {}
    hero_ps, hero_wins, ll_sim, ll_base, held = [], 0, [], [], []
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
        held.append(r["date"] > CALIBRATED_THROUGH)
        print(f"  game {r['game']:>3} {r['date']:<10} {what}{'' if held[-1] else '   (in-sample)'}")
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
    lb_units = []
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
            if same:
                lb_units.append((-(w * math.log(max(q, 1e-3)) + (g - w) * math.log(max(1 - q, 1e-3)))
                                 + (w * math.log(0.25) + (g - w) * math.log(0.75)), g))
            l2, h2 = wilson(w, g)
            print(f"  {p:<8} real {w}-{g - w} ({w / g:.0%}, 95% {l2:.0%}-{h2:.0%})   sim {q:.0%}"
                  + ("" if same else f"   (commander changed: {CHANGED[p]})"))
        s_, b_, n_ = acc[True]
        llo, lhi = ratio_bootstrap(lb_units)
        print(f"  log-loss per player-game, same commanders only: simulator {s_ / n_:.3f}, base rate {b_ / n_:.3f}, "
              f"difference {(s_ - b_) / n_:+.3f} (95% bootstrap over players {llo:+.3f} to {lhi:+.3f}, rough with {len(lb_units)} players who shared pods; "
              f"{n_} player-games)")
        s2, b2, n2 = s_ + acc[False][0], b_ + acc[False][1], n_ + acc[False][2]
        print(f"  all players: simulator {s2 / n2:.3f}, base rate {b2 / n2:.3f} ({n2} player-games). A point check:"
              f" commanders have changed since, so these players are left out of the metrics.")

    # 3. Held-out: logged games after the last fit. The only part that can show the simulator beats chance.
    ho = [x for x, h in zip(diff, held) if h]
    if ho:
        ho_mean = sum(ho) / len(ho)
        hlo, hhi = bootstrap_ci(ho) if len(ho) > 1 else (ho_mean, ho_mean)
        ho_verdict = ("better than chance" if hhi < 0 else "worse than chance" if hlo > 0
                      else "not distinguishable from chance")
        print(f"\nHeld-out (logged after {CALIBRATED_THROUGH}): {len(ho)} games, simulator minus base rate "
              f"{ho_mean:+.3f} nats per game (95% bootstrap {hlo:+.3f} to {hhi:+.3f}) -> {ho_verdict}.")
    else:
        print(f"\nHeld-out (logged after {CALIBRATED_THROUGH}): no games yet. Log real games and import them; "
              f"until then nothing here is evidence that the simulator predicts real games.")

    # 4. Fit check: logged games and same-commander leaderboard players, one unit each, equal weights.
    #    In-sample (parameters were fitted to these results); the leaderboard players shared pods, so their
    #    units are not independent either. A sanity check, never a claim.
    units = [x for x in diff] + [d_ / n_ for d_, n_ in lb_units]
    all_mean = sum(units) / len(units)
    alo, ahi = bootstrap_ci(units)
    print(f"Fit check (in-sample): {len(diff)} logged games + {len(lb_units)} leaderboard players, equal weights: "
          f"{all_mean:+.3f} nats per prediction (95% bootstrap over units {alo:+.3f} to {ahi:+.3f}).")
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
            f.write(f"calibration_all_logloss\t{today}\t{commit}\t{sim}\t{all_mean:.3f}\t{(ahi - alo) / (2 * 1.96):.3f}\t"
                    f"{len(units)}\t{len(units)}\tconfirmed\tresearch/tools/calibration.py --games {games}\tfit check, "
                    f"in-sample: {len(diff)} logged games + {len(lb_units)} leaderboard players, equal weights; "
                    f"bootstrap 95% {alo:+.3f}..{ahi:+.3f}\n")
            if ho:
                f.write(f"calibration_heldout_logloss\t{today}\t{commit}\t{sim}\t{ho_mean:.3f}\t"
                        f"{(hhi - hlo) / (2 * 1.96):.3f}\t0\t{len(ho)}\tconfirmed\tresearch/tools/calibration.py --games "
                        f"{games}\t{len(ho)} games logged after {CALIBRATED_THROUGH}; bootstrap 95% {hlo:+.3f}..{hhi:+.3f}; "
                        f"{ho_verdict}\n")
            else:
                f.write(f"calibration_heldout_logloss\t{today}\t-\t{sim}\t0\t0\t0\t0\tunmeasured\t"
                        f"research/tools/calibration.py\tno real games logged after {CALIBRATED_THROUGH} yet\n")
        print("\nRecorded in research/metrics/scoreboard.tsv")


if __name__ == "__main__":
    main()
