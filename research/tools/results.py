#!/usr/bin/env python3
"""One table for every measurement (append-only), kept in parts so no file grows past
GitHub's size limits: research/data/results.tsv holds every row except the card and land
values of a campaign, which go to that campaign's folder
(research/data/campaign_<commit>/results.tsv). research/data/results_index.txt lists the
campaign parts; `load` reads the main table and then every listed part, in that order, and
`append` puts each row in its part and lists a new part in the index.

Every simulated result goes in as one row with what is needed to check or re-run it
(commit, simulator version, seed, games, opponents). Summaries are generated from the
table, never edited by hand.

    results.py add-policy <file> --deck D --flag NAME --value N --mode one|every --seed S --games G --commit C --sim V
    results.py import-ab <dir> --commit C --sim V --values NAME=N,... --every-seed S   (files NAME_DECK_one_sSEED.txt / NAME_DECK_every.txt)
    results.py add-slot <file> --deck D --seed S --commit C --sim V
    results.py add-values <values.tsv> --commander CMD --deck D --seed S --commit C --opponents O [--stage N]
    results.py add-commander <measure_commander.tsv> --deck D --commit C --sim V --stage N   (table/peer kept;
                                           stage r1, r2...: re-measured after a bot-rule change, replaces the card's earlier rows in that deck)
    results.py add-flagcard <off.tsv> <on.tsv> --card NAME --flag NAME --value N --deck D --commit C --sim V
    results.py view flags                  verdicts per bot rule
    results.py view commanders <out dir>   one folder per commander + summary.tsv (card average vs each deck)
    results.py check                       schema and duplicate check
    results.py split                       move campaign rows from the main table to their parts

Kinds: card_value (a card in a deck against a vanilla stand-in), swap (a card in place of
another), flag (a bot rule: one seat changed, or every seat with one seat reverting),
land (a land against a basic), group (a card group's interaction).
"""
import csv
import datetime
import math
import os
import re
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.path.join(HERE, "..", "data")
TABLE = os.path.join(DATA, "results.tsv")
INDEX = os.path.join(DATA, "results_index.txt")
CAMPAIGN_KINDS = ("card_value", "land")
COLS = [
    "date", "commit", "sim", "kind", "commander", "deck", "subject", "baseline",
    "games", "seed", "opponents", "value", "se", "table_value", "table_se",
    "peer_value", "peer_se", "stage", "source", "note",
]
NUM = r"([+-]?\d+(?:\.\d+)?)"
PM = NUM + r" ± " + NUM


def today():
    return datetime.date.today().isoformat()


def parts():
    """The table's files, in reading order: the main table, then the campaign parts listed
    in the index (paths relative to research/data)."""
    out = [TABLE]
    if os.path.exists(INDEX):
        with open(INDEX) as f:
            out += [os.path.join(DATA, l.strip()) for l in f if l.strip() and not l.startswith("#")]
    return out


def part_for(row):
    """Where a row is kept: a campaign's card and land values in that campaign's folder,
    everything else in the main table."""
    folder = os.path.join(DATA, f"campaign_{row.get('commit', '')}")
    if row.get("kind") in CAMPAIGN_KINDS and row.get("commit") and os.path.isdir(folder):
        return os.path.join(folder, "results.tsv")
    return TABLE


def load():
    rows = []
    for path in parts():
        if os.path.exists(path):
            with open(path, newline="") as f:
                rows += list(csv.DictReader(f, delimiter="\t"))
    return rows


def append(rows):
    by_part = defaultdict(list)
    for r in rows:
        by_part[part_for(r)].append(r)
    listed = set(os.path.normpath(p) for p in parts())
    for path, part_rows in by_part.items():
        new = not os.path.exists(path)
        with open(path, "a", newline="") as f:
            w = csv.DictWriter(f, fieldnames=COLS, delimiter="\t", extrasaction="raise", lineterminator="\n")
            if new:
                w.writeheader()
            for r in part_rows:
                w.writerow({c: r.get(c, "") for c in COLS})
        if os.path.normpath(path) not in listed:
            with open(INDEX, "a") as f:
                f.write(os.path.relpath(path, DATA).replace(os.sep, "/") + "\n")
            listed.add(os.path.normpath(path))
        print(f"{len(part_rows)} row(s) added to {os.path.relpath(path)}")


def opts(argv):
    out, pos, i = {}, [], 0
    while i < len(argv):
        if argv[i].startswith("--"):
            out[argv[i][2:]] = argv[i + 1]
            i += 2
        else:
            pos.append(argv[i])
            i += 1
    return pos, out


def split_line(line):
    """'... +0.67 ± 0.09 ... (table +0.68 ± 0.13, peer field +0.66 ± 0.12)'."""
    m = re.search(PM + r".*?\(table " + PM + r", peer field " + PM + r"\)", line)
    if not m:
        return None
    return dict(zip(["value", "se", "table_value", "table_se", "peer_value", "peer_se"], m.groups()))


def commander_of(deck_file):
    try:
        lines = open(deck_file).read().splitlines()
        k = lines.index("Commander")
        return re.sub(r"^\d+ ", "", lines[k + 1]).strip()
    except (OSError, ValueError, IndexError):
        return ""


def add_policy(path, o):
    text = open(path).read()
    m = None
    for line in text.splitlines():
        if line.startswith("flags "):
            m = split_line(line)
    if not m:
        sys.exit(f"{path}: no result line")
    games = o.get("games") or (re.search(r"\((\d+) games\)", text) or [None, ""])[1]
    mode = o["mode"]
    row = dict(
        date=o.get("date", today()), commit=o["commit"], sim=o["sim"], kind="flag",
        commander=o.get("commander", ""), deck=o["deck"],
        subject=f"{o['flag']} ({o['value']})",
        baseline="standard bot" if mode == "one" else "every seat on, this seat standard",
        games=games, seed=o["seed"], opponents="table 30% + peer field 70%",
        source=os.path.basename(path),
        note="one seat changed" if mode == "one" else "sign: a seat that drops the rule",
        **m,
    )
    return [row]


def import_ab(d, o):
    """`--values NAME=N,...` gives each flag's bit; `--every-seed S` the every-seat seed."""
    bits = dict(kv.split("=") for kv in o.get("values", "").split(",") if kv)
    have = {(r["commit"], r["source"]) for r in load()}
    rows = []
    for fn in sorted(os.listdir(d)):
        m = re.match(r"([A-Z0-9_]+?)_([A-Za-z0-9]+)_(one_s(\d+)|every)\.txt$", fn)
        if not m:
            continue
        name, deck, mode, seed = m.group(1), m.group(2), m.group(3), m.group(4)
        if (o["commit"], fn) in have:
            continue
        if "flags " not in open(os.path.join(d, fn)).read():
            print(f"skip {fn}: unfinished")
            continue
        every = mode == "every"
        rows += add_policy(os.path.join(d, fn), dict(
            o, deck=deck, flag=name, value=bits.get(name, "?"),
            mode="every" if every else "one", seed=o.get("every-seed", "") if every else seed,
        ))
    return rows


def add_slot(path, o):
    rows, slot, games = [], None, ""
    for line in open(path):
        h = re.match(r"in place of (.+?) \((\d+) games each", line)
        if h:
            slot, games = h.group(1), h.group(2)
            continue
        m = split_line(line)
        if m and slot:
            card = re.split(r"\s{2,}", line.strip())[0]
            rows.append(dict(
                date=o.get("date", today()), commit=o["commit"], sim=o["sim"], kind="swap",
                commander=o.get("commander", ""), deck=o["deck"], subject=card, baseline=slot,
                games=games, seed=o["seed"], opponents="table 30% + peer field 70%",
                source=os.path.basename(path), **m,
            ))
    return rows


def add_values(path, o):
    rows = []
    with open(path) as f:
        lines = [l for l in f if not l.startswith("#")]
    for r in csv.DictReader(lines, delimiter="\t"):
        rows.append(dict(
            date=r.get("date") or today(), commit=o["commit"], sim=r.get("sim", ""),
            kind="land" if "[land vs basic]" in r["deck"] else "card_value",
            commander=o["commander"], deck=o["deck"], subject=r["card"],
            baseline="vanilla stand-in of its cost", games=r["games"], seed=o["seed"],
            opponents=o["opponents"], value=r["value"], se=r["se"],
            stage=o.get("stage", "1"), source=os.path.relpath(path), note=r["deck"],
        ))
    return rows


def add_commander(path, o):
    """A `measure_commander` TSV: the table and peer-field values kept apart, the 30/70 blend
    as the value. The commander comes from the file's header."""
    with open(path) as f:
        lines = f.read().splitlines()
    head = next((l for l in lines if l.startswith("# measure_commander:")), "")
    cmd = head.split(": ", 1)[1].split(" - deck ")[0] if head else o.get("commander", "")
    body = [l for l in lines if not l.startswith("#")]
    # `--typical K` runs say so in a header line; the baseline names it (not the card list).
    typ = next((l for l in lines if l.startswith("# baseline: average of ")), "")
    baseline = ("vanilla stand-in of its cost (spell nearest 3 mana's slot for outside cards)"
                if not typ else
                "typical cards: " + typ.split(": ", 1)[1].split("):")[0] + ")")
    rows = []
    for r in csv.DictReader(body, delimiter="\t"):
        rows.append(dict(
            date=r["date"], commit=o["commit"], sim=o.get("sim", r["sim"]), kind="card_value",
            commander=cmd, deck=o["deck"], subject=r["card"],
            baseline=baseline,
            games=str(int(r["table_games"]) + int(r["peer_games"])), seed=r["seed"],
            opponents="table 30% + peer field 70% (both kept)", value=r["value"], se=r["se"],
            table_value=r["table_value"], table_se=r["table_se"], peer_value=r["peer_value"],
            peer_se=r["peer_se"], stage=o.get("stage", "1"), source=os.path.basename(path),
            note=r["kind"],
        ))
    return rows


def add_flagcard(off, on, o):
    """A bot rule measured on one card's value (`measure_commander --only`, same seed, run
    with `MSH_AI_EXP` unset and set): value = with the rule - without. The two runs share
    their games, so the se given (as if independent) is conservative."""
    def row_of(path):
        for r in csv.reader(open(path), delimiter="\t"):
            if r and not r[0].startswith("#") and r[0] == o["card"]:
                return r
        sys.exit(f"{path}: no row for {o['card']}")
    a, b = row_of(off), row_of(on)
    d = lambda i: float(b[i]) - float(a[i])
    s = lambda i: math.sqrt(float(a[i]) ** 2 + float(b[i]) ** 2)
    return [dict(
        date=o.get("date", today()), commit=o["commit"], sim=o["sim"], kind="flag",
        commander=o.get("commander", ""), deck=o["deck"],
        subject=f"{o['flag']} ({o['value']})", baseline=f"{o['card']}: card value, standard bot",
        games=int(b[4]) + int(b[7]), seed=b[11], opponents="table 30% + peer field 70%",
        value=f"{d(8):+.3f}", se=f"{s(9):.3f}", table_value=f"{d(2):+.3f}", table_se=f"{s(3):.3f}",
        peer_value=f"{d(5):+.3f}", peer_se=f"{s(6):.3f}",
        source=f"{os.path.basename(off)} / {os.path.basename(on)}",
        note="card-level: every seat with the rule vs none; se as if unpaired (conservative)",
    )]


def pooled(vals):
    """Inverse-variance mean, its se, DerSimonian-Laird tau^2 and I^2 of (value, se) pairs.
    An se is floored at 0.1 point: a card that changed no game of a weak deck (Spencer's
    stand-in, 4 Dec: two cards at 0.000 +- 0.000 over 500 games) is not infinitely precise."""
    vals = [(v, max(s, 0.1)) for v, s in vals]
    w = [1 / s ** 2 for _, s in vals]
    m = sum(wi * v for wi, (v, _) in zip(w, vals)) / sum(w)
    se = math.sqrt(1 / sum(w))
    k = len(vals)
    q = sum(wi * (v - m) ** 2 for wi, (v, _) in zip(w, vals))
    c = sum(w) - sum(wi * wi for wi in w) / sum(w)
    tau2 = max(0.0, (q - (k - 1)) / c) if k > 1 and c > 0 else 0.0
    i2 = max(0.0, (q - (k - 1)) / q) if k > 1 and q > 0 else 0.0
    wr = [1 / (s * s + tau2) for _, s in vals]
    re_m = sum(wi * v for wi, (v, _) in zip(wr, vals)) / sum(wr)
    re_se = math.sqrt(1 / sum(wr))
    return m, se, tau2, i2, re_m, re_se


def view_commanders(out, rows):
    """Per commander: every card's value in that deck (stages pooled). Summary: per card,
    the random-effects average over commanders, the spread, and each deck's deviation."""
    sims = {r["sim"] for r in rows if r["kind"] == "card_value"}
    if len(sims) > 1:
        print(f"note: card values from simulator versions {sorted(sims)}; only the newest is used")
    newest = max(sims, key=lambda s: int(s or 0)) if sims else ""
    # A card re-measured after a bot rule that changes its play was adopted (stage "r", see
    # ROADMAP "Bot rules adopted during the campaign") replaces its earlier rows in that deck.
    redone = {(r["commander"], r["deck"], r["subject"]) for r in rows
              if r["kind"] == "card_value" and r["stage"].startswith("r")}
    by = defaultdict(list)
    for r in rows:
        if r["kind"] == "card_value" and r["sim"] == newest and r["commander"]:
            key = (r["commander"], r["deck"], r["subject"])
            if key in redone and not r["stage"].startswith("r"):
                continue
            by[key].append((float(r["value"]), float(r["se"]), int(r["games"])))
    per_deck = defaultdict(dict)
    for (cmd, deck, card), vals in by.items():
        m, se, *_ = pooled([(v, s) for v, s, _ in vals])
        per_deck[(cmd, deck)][card] = (m, se, sum(g for *_, g in vals))
    os.makedirs(out, exist_ok=True)
    for (cmd, deck), cards in sorted(per_deck.items()):
        folder = os.path.join(out, re.sub(r"[^A-Za-z0-9]+", "_", f"{cmd} {deck}").strip("_"))
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, "values.tsv"), "w") as f:
            f.write(f"# {cmd} - deck {deck} - simulator {newest} - generated by results.py, do not edit\n")
            f.write("card\tvalue\tse\tgames\n")
            for card, (m, se, g) in sorted(cards.items(), key=lambda x: -x[1][0]):
                f.write(f"{card}\t{m:+.2f}\t{se:.2f}\t{g}\n")
    cards = defaultdict(list)
    for (cmd, deck), cs in per_deck.items():
        for card, (m, se, g) in cs.items():
            cards[card].append((f"{cmd} [{deck}]", m, se))
    with open(os.path.join(out, "summary.tsv"), "w") as f:
        f.write(f"# Card average over commanders vs its value in each deck - simulator {newest} - generated, do not edit\n")
        f.write("# average = random-effects mean; tau = spread between decks; a deck's deviation counts at |z| >= 3\n")
        f.write("card\tdecks\taverage\tse\ttau\tI2\tbest deck\tbest dev\tbest z\tworst deck\tworst dev\tworst z\n")
        for card, xs in sorted(cards.items()):
            if len(xs) < 2:
                continue
            _, _, tau2, i2, re_m, re_se = pooled([(m, s) for _, m, s in xs])
            devs = [(d, m - re_m, (m - re_m) / math.sqrt(s * s + re_se * re_se)) for d, m, s in xs]
            hi = max(devs, key=lambda x: x[1])
            lo = min(devs, key=lambda x: x[1])
            f.write(f"{card}\t{len(xs)}\t{re_m:+.2f}\t{re_se:.2f}\t{math.sqrt(tau2):.2f}\t{i2:.0%}\t"
                    f"{hi[0]}\t{hi[1]:+.2f}\t{hi[2]:+.1f}\t{lo[0]}\t{lo[1]:+.2f}\t{lo[2]:+.1f}\n")
    print(f"{len(per_deck)} deck folders and summary.tsv written to {out}")


def view_flags(rows):
    by = defaultdict(list)
    for r in rows:
        if r["kind"] == "flag":
            by[(r["subject"], r["deck"])].append(r)
    for (flag, deck), rs in sorted(by.items()):
        parts = []
        for r in sorted(rs, key=lambda r: (r["note"], r["seed"])):
            tag = "every" if "drops" in r["note"] else f"s{r['seed']}"
            parts.append(f"{tag} {float(r['value']):+.2f}±{float(r['se']):.2f}")
        print(f"{flag:28} {deck:10} " + "  ".join(parts))


def split():
    """Move every campaign row still in the main table to its campaign's part (first-seen
    order), keeping each file's row order; run once when the table was split, harmless again."""
    with open(TABLE, newline="") as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    keep = [r for r in rows if part_for(r) == TABLE]
    moved = [r for r in rows if part_for(r) != TABLE]
    with open(TABLE, "w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=COLS, delimiter="\t", extrasaction="raise", lineterminator="\n")
        w.writeheader()
        for r in keep:
            w.writerow({c: r.get(c, "") for c in COLS})
    if moved:
        append(moved)
    print(f"{len(keep)} rows stay in {os.path.relpath(TABLE)}, {len(moved)} moved to campaign parts")


def check(rows):
    bad = [i for i, r in enumerate(rows) if any(r.get(c) in (None, "") for c in ("commit", "kind", "subject", "value", "se", "games"))]
    seen, dup = set(), 0
    for r in rows:
        k = (r["commit"], r["kind"], r["deck"], r["subject"], r["baseline"], r["seed"], r["stage"], r["source"])
        dup += k in seen
        seen.add(k)
    print(f"{len(rows)} rows; {len(bad)} with a missing field; {dup} duplicates")
    for i in bad[:10]:
        print("  missing:", rows[i])


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    cmd, (pos, o) = sys.argv[1], opts(sys.argv[2:])
    if cmd == "add-policy":
        append(add_policy(pos[0], o))
    elif cmd == "import-ab":
        append(import_ab(pos[0], o))
    elif cmd == "add-slot":
        append(add_slot(pos[0], o))
    elif cmd == "add-commander":
        append(add_commander(pos[0], o))
    elif cmd == "add-flagcard":
        append(add_flagcard(pos[0], pos[1], o))
    elif cmd == "add-values":
        append(add_values(pos[0], o))
    elif cmd == "view" and pos[0] == "flags":
        view_flags(load())
    elif cmd == "view" and pos[0] == "commanders":
        view_commanders(pos[1], load())
    elif cmd == "check":
        check(load())
    elif cmd == "split":
        split()
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
