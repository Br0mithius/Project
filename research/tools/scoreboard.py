#!/usr/bin/env python3
"""The project's metrics scoreboard (research/METHODOLOGY.md).

    python3 research/tools/scoreboard.py            # latest value of each metric vs its target
    python3 research/tools/scoreboard.py --live     # also measure rules coverage and speed now
                                                    # (needs: cargo build --profile ci --example
                                                    #  sim_coverage --example baseline)
    python3 research/tools/scoreboard.py --live --record   # and append those rows
    python3 research/tools/scoreboard.py --seeds [text]    # seed ranges already used, all ledger
                                                    # files together (rows containing the text)

Values come from research/metrics/scoreboard.tsv (one row per measurement; the newest row of
a metric counts). A row is flagged STALE when it was measured on an older SIM_VERSION than the
code's and the metric depends on game play, PRELIM when its evidence is the author's seeds only
or k < 8 seeds (or a calibration on fewer than 30 real games), and UNMEASURED when nobody has measured it yet.
calibration_heldout_logloss is MET only when its whole 95% interval is at or below the target, and OPEN
when the value is but the interval still crosses it. In-sample calibration rows show FIT-CHECK. Run from the repo root.
"""
import csv, datetime, glob, math, os, re, shutil, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
BOARD = os.path.join(ROOT, "research", "metrics", "scoreboard.tsv")
LEDGER = os.path.join(ROOT, "research", "metrics", "seed_ledger.tsv")
SEED_DIR = os.path.join(ROOT, "research", "metrics", "seeds")  # one file per pull request since 24 Dec 2026

# name: (what it is, unit, target, higher is better, depends on game play)
METRICS = {
    "rules_exact_pct": ("cards the engine plays exactly", "%", 100.0, True, False),
    "speed_games_min_core": ("games a minute on one thread, 75-card league field", "g/min", 2000.0, True, False),
    "pilot_regret_pct": ("sampled bot decisions with a confirmed better choice (bot_regret)", "%", 0.0, False, True),
    "pilot_vs_ref_pts": ("policy_ab: current pilot vs the frozen SIM 22 reference pilot, one seat, panel mean", "pts", 0.0, True, True),
    "lookahead_gain_pts": ("policy_ab: look-ahead bot (off by default) vs the ordinary bot, one seat, panel mean", "pts", 0.0, True, True),
    "values_bench_gain": ("builder_bench: newest values vs the previous shipped, paired", "pts", 0.0, True, True),
    "values_method_typical_vs_vanilla": ("builder_bench: typical-card vs vanilla baseline campaign", "pts", 0.0, True, True),
    "builder_gap_thanos": ("builder_gate: Thanos auto-build vs the hand-tuned list", "pts", -0.5, True, True),
    "optimizer_heldout_logloss_gain": ("interaction model vs additive values, held-out decks", "nats/game", 0.0, True, True),
    "calibration_thanos_abs_pts": ("|sim - real| Thanos win rate at the real table", "pts", 5.0, False, True),
    "calibration_league_logloss": ("sim pod predictions vs all real games, minus base-rate log-loss", "nats/game", 0.0, False, True),
    "calibration_all_logloss": ("fit check, in-sample: logged games + leaderboard players, minus base-rate log-loss", "nats/unit", 0.0, False, True),
    "calibration_heldout_logloss": ("sim vs real games logged after the last fit, minus base-rate log-loss", "nats/game", 0.0, False, True),
}
# MET only when the whole 95% interval is at or below the target (the simulator beats chance on
# held-out games). The upper end is read from the note's "95% lo..hi" (bootstraps are asymmetric).
CI_TARGET = {"calibration_heldout_logloss"}
# In-sample checks (parameters were fitted to these games; focus_us to the Thanos record itself): shown, never MET.
FIT_ONLY = {"calibration_thanos_abs_pts", "calibration_league_logloss", "calibration_all_logloss"}


def sim_version():
    src = open(os.path.join(ROOT, "src", "playtest", "simvalues.rs")).read()
    return int(re.search(r"pub const SIM_VERSION: u32 = (\d+);", src).group(1))


def head_commit():
    try:
        return subprocess.run(["git", "-C", ROOT, "rev-parse", "--short=7", "HEAD"],
                              capture_output=True, text=True, check=True).stdout.strip()
    except Exception:
        return "-"


def read_board():
    with open(BOARD, newline="") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def latest(rows):
    out = {}
    for r in rows:  # file order is time order; ties on date keep the later row
        if r["metric"] not in out or r["date"] >= out[r["metric"]]["date"]:
            out[r["metric"]] = r
    return out


def ci95(value, se, k):
    if se <= 0:
        return ""
    if k >= 2:  # t quantiles, k-1 degrees of freedom
        t = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31, 9: 2.26}.get(k - 1, 2.0)
    else:
        t = 1.96
    return f"[{value - t * se:+.2f}, {value + t * se:+.2f}]"


def status(r, cur_sim):
    name = r["metric"]
    _, _, target, higher, playdep = METRICS.get(name, ("", "", None, True, True))
    flags = []
    if r["evidence"] == "unmeasured":
        return "UNMEASURED"
    v = float(r["value"])
    if name in FIT_ONLY:
        flags.append("FIT-CHECK")
    elif target is not None and name in CI_TARGET:
        m = re.search(r"95% ([+-]?[\d.]+)\.\.([+-]?[\d.]+)", r["note"])
        upper = float(m.group(2)) if m else v + 1.96 * float(r["se"] or 0)
        flags.append("MET" if upper <= target else "OPEN" if v <= target else "ABOVE")
    elif target is not None:
        flags.append("MET" if (v >= target if higher else v <= target) else "BELOW" if higher else "ABOVE")
    if playdep and r["sim"].isdigit() and int(r["sim"]) < cur_sim:
        flags.append("STALE")
    few_real = name.startswith("calibration") and 0 < int(r["games"] or 0) < 30
    if r["evidence"] in ("author", "assumption") or (0 < int(r["k"] or 0) < 8) or few_real:
        flags.append("PRELIM")
    return " ".join(flags)


def ledger_rows():
    """Every seed range used: the ledger to 24 Dec 2026, then one file per pull request."""
    rows, columns = [], None
    for path in [LEDGER] + sorted(glob.glob(os.path.join(SEED_DIR, "*.tsv"))):
        name = os.path.relpath(path, ROOT)
        with open(path, newline="") as f:
            reader = csv.DictReader(f, delimiter="\t")
            columns = columns or reader.fieldnames
            if reader.fieldnames != columns:
                sys.exit(f"{name}: the first line must be the tab-separated columns {columns}")
            for r in reader:
                try:
                    r["first"], r["last"] = int(r["first"]), int(r["last"])
                except (TypeError, ValueError):
                    sys.exit(f"{name}, line {reader.line_num}: first and last must be whole numbers")
                rows.append({**r, "file": name})
    return rows


def print_seeds(text):
    rows = [r for r in ledger_rows() if text.lower() in " ".join(str(v) for v in r.values()).lower()]
    for r in sorted(rows, key=lambda r: (r["purpose"], r["first"])):
        print(f"{r['purpose']:<18} {r['first']:>9}-{r['last']:<9} {r['date']}  {r['used_by']}  [{os.path.basename(r['file'])}]")


def next_free_seed(purpose="builder_bench"):
    last = [r["last"] for r in ledger_rows() if r["purpose"] == purpose]
    return max(last) + 2 if last else None


def data_dir():
    d = tempfile.mkdtemp(prefix="scoreboard_")
    for src in ("data", os.path.join("research", "s5_setup")):
        for f in os.listdir(os.path.join(ROOT, src)):
            p = os.path.join(ROOT, src, f)
            if os.path.isfile(p):
                shutil.copy(p, d)
    return d


def example(name):
    # Build it first: a binary left from an older commit measures the wrong engine (the
    # 12 Dec re-audit's first --live run read 88.6% exact from a stale sim_coverage).
    subprocess.run(["cargo", "build", "--profile", "ci", "--example", name], cwd=ROOT, check=True)
    for prof in ("ci",):
        p = os.path.join(os.environ.get("CARGO_TARGET_DIR", os.path.join(ROOT, "target")), prof, "examples", name)
        if os.path.exists(p):
            return p
    sys.exit(f"build it first: cargo build --profile ci --example {name}")


def live(cur_sim, commit):
    d = data_dir()
    rows = []
    out = subprocess.run([example("sim_coverage"), d, "--tsv", os.path.join(d, "coverage.tsv")],
                         capture_output=True, text=True, check=True).stdout
    # The tool's own count: "Cards by worst handling", group "all".
    count = {m.group(1): int(m.group(2)) for m in re.finditer(r"^\s+all\s+(exact|approx|none)\s+(\d+)", out, re.M)}
    ex, ap, no = count.get("exact", 0), count.get("approx", 0), count.get("none", 0)
    n = ex + ap + no
    rows.append(("rules_exact_pct", f"{100 * ex / n:.2f}", "0", "0", "0", "confirmed",
                 "sim_coverage data+s5_setup --tsv (cards by worst handling)",
                 f"{ex} exact, {ap} approximate, {no} not played of {n} cards"))
    decks = os.path.join(ROOT, "league_data", "decks")
    field = ["Brom - Thanos 75-card singleton (Dec 17).txt", "Andrew.txt", "Drake.txt", "JD.txt",
             "Javi.txt", "John.txt", "Spencer.txt", "Thomas.txt", "Will.txt"]
    runs = []
    for _ in range(3):
        out = subprocess.run([example("baseline"), d, "2000", "--seed", "20261212"] +
                             [os.path.join(decks, f) for f in field],
                             capture_output=True, text=True, check=True).stdout
        m = re.search(r"(\d+) per thread", out)
        runs.append(int(m.group(1)))
    runs.sort()
    rows.append(("speed_games_min_core", str(runs[1]), "0", "0", "2000", "confirmed",
                 "baseline, league field of speed_gate.sh, 1 thread, seed 20261212, median of 3",
                 f"runs {runs}; {os.cpu_count()} cores; speed_gate.sh is the gate"))
    shutil.rmtree(d, ignore_errors=True)
    today = datetime.date.today().isoformat()
    return [dict(zip(["metric", "value", "se", "k", "games", "evidence", "source", "note"], r),
                 date=today, commit=commit, sim=str(cur_sim)) for r in rows]


def main():
    args = sys.argv[1:]
    if "--seeds" in args:
        return print_seeds(" ".join(args[args.index("--seeds") + 1:]))
    cur = sim_version()
    commit = head_commit()
    rows = read_board()
    if "--live" in args:
        new = live(cur, commit)
        rows += new
        if "--record" in args:
            with open(BOARD, "a", newline="") as f:
                w = csv.DictWriter(f, fieldnames=list(rows[0].keys()), delimiter="\t", lineterminator="\n")
                for r in new:
                    w.writerow({k: r.get(k, "") for k in rows[0].keys()})
    last = latest(rows)
    print(f"Scoreboard at {commit}, SIM_VERSION {cur}  (± = SE over k seeds; with k = 1 the in-run game SE of one seed; CI = 95%)\n")
    print(f"{'metric':<34} {'value':>9} {'± SE':>6} {'95% CI':>17} {'k':>3} {'sim':>4}  {'target':>9}  status")
    for name, (desc, unit, target, higher, _) in METRICS.items():
        r = last.get(name)
        tgt = "-" if target is None else f"{'>=' if higher else '<='}{target:g}"
        if r is None or r["evidence"] == "unmeasured":
            print(f"{name:<34} {'-':>9} {'':>6} {'':>17} {'':>3} {'':>4}  {tgt:>9}  UNMEASURED")
            continue
        v, se, k = float(r["value"]), float(r["se"] or 0), int(r["k"] or 0)
        print(f"{name:<34} {v:>9.2f} {se if se else '':>6} {ci95(v, se, k):>17} {k or '':>3} {r['sim']:>4}  {tgt:>9}  {status(r, cur)}")
    print()
    for name, (desc, unit, *_rest) in METRICS.items():
        r = last.get(name)
        note = f" ({r['date']}, {r['note']})" if r and r["note"] else ""
        print(f"  {name}: {desc}, {unit}{note}")
    nxt = next_free_seed()
    if nxt:
        print(f"\nNext free builder_bench seed: {nxt} (record the seeds you use in a new file in research/metrics/seeds/)")


if __name__ == "__main__":
    main()
