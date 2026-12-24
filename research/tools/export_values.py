#!/usr/bin/env python3
"""The app's shipped card values from the per-commander campaign (research/ROADMAP.md).

    export_values.py --commit 6a0cd97 --sim 9 [--out data/sim_card_values_default.tsv]
                     [--pool OLDER1,OLDER2,...] [--zmax 3] [--align]
                     [--alias NEWDECK=OLDDECK,...] [--center SAME1,SAME2] [--redo-pool 3]
                     [--group OLD1+OLD2,...] [--changes research/data/effect_changes.tsv]
                     [--table-newest 0.3 [--table-for "COMMANDER=0.5"]]
                     [--fresh-decks league_] [--table-only league_] [--rescale league_]

`--pool` adds earlier campaigns (Brom's decision, 7 Dec: pool campaigns, since one campaign is
one noisy draw and simulator bumps move few cards). Per card and deck, each campaign's stages
are pooled as below; an older campaign's value joins the newest's (inverse variance) unless the
two differ by more than `--zmax` standard errors, in which case the card really changed and
only the newer measurement is kept. Rows are stamped with `--sim`.

`--align` (12 Dec, methodology audit item 5): campaigns in another format (60 vs 75 cards) or
on another engine differ by a deck-wide offset and by more than their errors. Each older
campaign's rows in a deck are first shifted by that (campaign, deck) offset to the newest
campaign (inverse-variance mean of old - new over the cards both measured), then given the
campaign's extra variance tau^2 (method of moments over all its shifted rows, floored at 0)
on top of their own, so an older campaign counts only as far as it agrees.
`--alias owner_Thanos_75=owner_Thanos_S6`: an older campaign's deck counts as an earlier
measurement of the newest campaign's deck (same owner list grown to 75 cards).
`--center SAME1,...` (with `--align`): instead of keeping the newest campaign's zero point in
each deck, move every deck to the consensus of independent baselines: the mean of the per-deck
offsets over groups of campaigns, where the campaigns listed (the newest one and others that
drew the same typical baseline cards, `--typical-seed`) form one group and every other
campaign is its own group. One typical baseline draw sets a deck-wide offset that pooling
campaigns with the same draw can't average out.
`--group OLD1+OLD2,...` (with `--center`, 13 Dec): older campaigns that drew the same typical
baseline as each other but not as the newest (e.g. ec72db5 and 07f4923, both `--typical-seed 1`,
when the newest used seed 2) count as one baseline group instead of one each.

`--changes FILE` (23 Dec): cards whose effect an engine fix changed (`sim`, `card`): a campaign
played on an engine older than that `sim` measured a card that did something else, so its value
of that card is left out, however noisy (the `--zmax` test only sees a change of 3 se).

`--table-newest W` (23 Dec, methodology audit): the older campaigns join only the peer-field part
of a value. The table part comes from the newest campaign alone, and the two are blended at W table
+ (1 - W) peer after pooling. For a campaign on rebuilt table decks: a card's worth against other
opponents is on another scale and ranks cards differently, which an offset per deck can't mend.
Pooling, alignment, centring and the 3 se tests then all work on the peer part.
`--fresh-decks PREFIX,...`: decks whose list changed since the older campaigns keep only the newest
campaign's rows: the older ones measured a card in another deck.
`--table-for "COMMANDER=W"`: another table weight in the decks led by that commander.
`--table-only PREFIX,...` (24 Dec): these decks' values are their table part alone. For decks that
win almost no game against the peer field: there every card's gain and its error shrink to about
0, a very precise "worth nothing" that would outweigh the other decks in the pooled values.
Each such deck is then moved so that its cards average what they do in the other decks.
`--rescale PREFIX,...` (24 Dec): multiplies these decks' values and errors by one factor, so their
cards' real worth (spread of the values less their errors) varies as much as in the other decks:
a deck that wins less often also gains less from any card. The factor is kept within 1 and 4;
the decks are left out when no real spread shows in them. Factor and zero points don't depend on
`--table-for`.

Reads the results table (`results.load`: research/data/results.tsv and the campaign parts in
research/data/results_index.txt): every card_value row of the campaign (`--commit`), plus the
re-measured rows (stage r*, any commit) that replace a card's rows in a deck. Per card and
deck, the stages are pooled (inverse variance, se floored as in `results.pooled`), and one row
is written in the app's format (`playtest::simvalues`): card, deck label, value, se, games,
simulator version, date. The deck label starts with the commander(s), which is how the app
finds a commander's own measurements (`SimValues::power_for`), and names the deck after it.
`--sim` is the version the rows are stamped with: the SIM_VERSION the app ships them under.

Land rows (`[land vs basic]`, from `measure_lands`) are not part of the campaign: those in
the file being replaced are carried over unchanged, with their own version stamp, so the app
keeps using them (as stale values, and says so) until the lands are measured again. Rows in
`research/data/campaign_<commit>/lands/*.tsv` (measure_lands output) replace the carried row
of the same card and deck. A warning is printed when the export ends up with no land rows.
"""
import csv
import math
import os
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from results import load, opts  # noqa: E402

HEADER = """# Card power measured by playtests (see src/playtest/simvalues.rs): win-rate points
# over the campaign's baseline (a vanilla 3-drop, or with --typical the average of real
# same-cost cards of the deck's colours), one row per card and deck. Re-measure from the app.
# Generated by research/tools/export_values.py from the per-commander campaign
# (research/data/campaign_{commit}/, results.tsv); every deck's own value of every legal card.
"""


def _pool(vs):
    w = [1 / s ** 2 for _, s, _ in vs]
    v = sum(wi * x for wi, (x, _, _) in zip(w, vs)) / sum(w)
    return v, math.sqrt(1 / sum(w)), sum(g for *_, g in vs)


def campaign_values(rows, commit, newest=True, redo_pool=None):
    """Per card and deck of one campaign: (value, se, games, commander, date), its stages
    pooled by inverse variance; re-measured rows (stage r*) replace the card's rows. Those
    rows count once, with the newest campaign: an older one (`newest=False`) just leaves out
    the cards they replace. With `redo_pool` (a z, `--redo-pool`), re-measured rows instead
    join the campaign's own rows unless the two differ by more than that many standard
    errors (the card really changed): a targeted re-measure on a new engine then refines a
    card it barely moved instead of replacing a precise value with a noisier one."""
    redone = {(r["deck"], r["subject"]) for r in rows if r["stage"].startswith("r")}
    acc = defaultdict(list)
    redo = defaultdict(list)
    meta = {}
    for r in rows:
        key = (r["deck"], r["subject"])
        x = (float(r["value"]), max(float(r["se"]), 0.1), int(r["games"]))
        if r["stage"].startswith("r"):
            if not newest:
                continue
            redo[key].append(x)
        elif r["commit"] != commit:
            continue
        elif key in redone and (redo_pool is None or not newest):
            continue
        else:
            acc[key].append(x)
        meta[key] = (r["commander"], max(meta.get(key, ("", ""))[1], r["date"]))
    out = {}
    for key in set(acc) | set(redo):
        if key in redo:
            n = _pool(redo[key])
            if key in acc and redo_pool is not None:
                o = _pool(acc[key])
                if abs(n[0] - o[0]) <= redo_pool * math.sqrt(n[1] ** 2 + o[1] ** 2):
                    n = _pool(acc[key] + redo[key])
            out[key] = n + meta[key]
        else:
            out[key] = _pool(acc[key]) + meta[key]
    return out


def main():
    _, o = opts(sys.argv[1:])
    commit, sim = o["commit"], o["sim"]
    out = o.get("out", os.path.join(HERE, "..", "..", "data", "sim_card_values_default.tsv"))
    zmax = float(o.get("zmax", "3"))
    rows = [r for r in load() if r["kind"] == "card_value"]
    changed = {}
    if "changes" in o:
        with open(o["changes"]) as f:
            for r in csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t"):
                changed[r["card"]] = max(int(r["sim"]), changed.get(r["card"], 0))
    fresh_decks = tuple(x for x in o.get("fresh-decks", "").split(",") if x)
    table_only = tuple(x for x in o.get("table-only", "").split(",") if x)
    rescale = tuple(x for x in o.get("rescale", "").split(",") if x)
    if table_only and "table-newest" not in o:
        sys.exit("--table-only needs --table-newest")
    if fresh_decks:
        rows = [r for r in rows if r["commit"] == commit or not r["deck"].startswith(fresh_decks)]
    before = len(rows)
    rows = [r for r in rows if r["commit"] == commit or int(r["sim"]) >= changed.get(r["subject"], 0)]
    if changed:
        print(f"{before - len(rows)} rows of all campaigns left out: measured before an engine fix to the card")
    table_w = float(o["table-newest"]) if "table-newest" in o else None
    table_for = {}
    if "table-for" in o:
        if table_w is None:
            sys.exit("--table-for needs --table-newest")
        cmd, w = o["table-for"].rsplit("=", 1)
        table_for[cmd] = float(w)
    table = {}
    if table_w is not None:
        table = campaign_values([dict(r, value=r["table_value"], se=r["table_se"]) for r in rows
                                 if r["commit"] == commit], commit)
        rows = [dict(r, value=r["peer_value"], se=r["peer_se"]) for r in rows if r["peer_value"]]
    redo_pool = float(o["redo-pool"]) if "redo-pool" in o else None
    vals = campaign_values(rows, commit, redo_pool=redo_pool)
    pooled = {k: [v] for k, v in vals.items()}
    older = [c for c in o.get("pool", "").split(",") if c]
    align = "align" in o
    alias = {}
    for a in [x for x in o.get("alias", "").split(",") if x]:
        new_deck, old_deck = a.split("=")
        alias[old_deck] = new_deck
    if unknown := set(table_for) - {v[3] for v in vals.values()}:
        sys.exit(f"--table-for: no deck led by {', '.join(unknown)}")
    dropped = defaultdict(int)
    shift = {}
    for c in older:
        ovs = {}
        for (deck, card), ov in campaign_values(rows, c, newest=False).items():
            deck = alias.get(deck, deck)
            if (deck, card) in vals and (deck, card) not in ovs:
                ovs[(deck, card)] = ov
        tau2 = 0.0
        if align:
            # Per deck offset (old - new), inverse-variance over shared cards.
            acc = defaultdict(lambda: [0.0, 0.0])
            for key, ov in ovs.items():
                nv = vals[key]
                w = 1 / (ov[1] ** 2 + nv[1] ** 2)
                acc[key[0]][0] += w * (ov[0] - nv[0])
                acc[key[0]][1] += w
            off = {d: a / w for d, (a, w) in acc.items()}
            ex = [(ov[0] - off[k[0]] - vals[k][0]) ** 2 - ov[1] ** 2 - vals[k][1] ** 2
                  for k, ov in ovs.items()]
            tau2 = max(0.0, sum(ex) / len(ex)) if ex else 0.0
            shift[c] = (tau2, dict(off))
            ovs = {k: (ov[0] - off[k[0]], math.sqrt(ov[1] ** 2 + tau2)) + ov[2:]
                   for k, ov in ovs.items()}
        for key, ov in ovs.items():
            nv = vals[key]
            if abs(ov[0] - nv[0]) > zmax * math.sqrt(ov[1] ** 2 + nv[1] ** 2):
                dropped[c] += 1
                continue
            pooled[key].append(ov)
    center = [x for x in o.get("center", "").split(",") if x]
    if center and align:
        groups = [[commit] + [c for c in older if c in center]]
        joined = [[c for c in g.split("+") if c in older] for g in o.get("group", "").split(",") if g]
        joined = [g for g in joined if g]
        done = set(center) | {c for g in joined for c in g}
        groups += joined + [[c] for c in older if c not in done]
        target = {}
        for deck in {d for d, _ in vals}:
            g_off = []
            for g in groups:
                offs = [0.0 if c == commit else shift[c][1][deck] for c in g
                        if c == commit or deck in shift.get(c, (0, {}))[1]]
                if offs:
                    g_off.append(sum(offs) / len(offs))
            target[deck] = sum(g_off) / len(g_off)
        for key, vs in pooled.items():
            t = target[key[0]]
            pooled[key] = [(x[0] + t,) + tuple(x[1:]) for x in vs]
        ts = sorted(target.values())
        print(f"centred on {len(groups)} baseline groups: deck shifts {ts[0]:+.2f} .. {ts[-1]:+.2f}")
    # One final value per card and deck: campaigns pooled, then the table part blended in.
    def blend(weights):
        res = {}
        for (deck, card), vs in pooled.items():
            w = [1 / x[1] ** 2 for x in vs]
            v = sum(wi * x[0] for wi, x in zip(w, vs)) / sum(w)
            se = math.sqrt(1 / sum(w))
            games = sum(x[2] for x in vs)
            if table_w is not None:
                tv, tse = table[(deck, card)][:2]
                tw = 1.0 if deck.startswith(table_only or ("\0",)) else weights.get(vs[0][3], table_w)
                v = tw * tv + (1 - tw) * v
                se = math.sqrt((tw * tse) ** 2 + ((1 - tw) * se) ** 2)
            res[(deck, card)] = (v, se, games, vs[0][3], max(x[4] for x in vs))
        return res

    final = blend(table_for)
    # The factor and the zero points below come from the values without --table-for, so exports
    # that differ only in it have the same rows for these decks.
    common = blend({})
    factor = None
    if rescale:
        by_deck = defaultdict(list)
        for (deck, _), x in common.items():
            by_deck[deck].append(x[:2])
        real = {}
        for deck, xs in by_deck.items():
            m = sum(v for v, _ in xs) / len(xs)
            real[deck] = sum((v - m) ** 2 - s ** 2 for v, s in xs) / len(xs)
        small = [x for d, x in real.items() if d.startswith(rescale)]
        rest = [x for d, x in real.items() if not d.startswith(rescale)]
        if not small or not rest:
            sys.exit("--rescale: needs decks both with and without the prefix")
        a, b = sum(small) / len(small), sum(rest) / len(rest)
        for d in sorted(real):
            print(f"  real spread of card values in {d}: {math.sqrt(max(real[d], 0)):.2f}")
        if a <= 0:
            final = {k: x for k, x in final.items() if not k[0].startswith(rescale)}
            print(f"no real spread in the {len(small)} decks to rescale: left out")
        else:
            factor = min(4.0, max(1.0, math.sqrt(b / a)))
            final = {k: (x[0] * factor, x[1] * factor) + x[2:] if k[0].startswith(rescale) else x
                     for k, x in final.items()}
            print(f"{len(small)} decks rescaled by {factor:.2f} (measured {math.sqrt(b / a):.2f})")
    if table_only:
        # Their zero point is one typical draw's at the table, which --center (peer part) doesn't
        # reach: move each deck so that its cards average what they do in the other decks. After
        # the rescale, which would otherwise stretch the others' mean level too.
        other = defaultdict(list)
        for (deck, card), x in common.items():
            if not deck.startswith(table_only):
                other[card].append(x[:3])
        for d in sorted({d for d, _ in final if d.startswith(table_only)}):
            num = den = 0.0
            for (deck, card), x in final.items():
                if deck == d and card in other:
                    ov, ose, _ = _pool(other[card])
                    w = 1 / (x[1] ** 2 + ose ** 2)
                    num, den = num + w * (x[0] - ov), den + w
            if not den:
                sys.exit(f"--table-only: {d} shares no card with the other decks")
            off = num / den
            final = {k: (x[0] - off,) + x[1:] if k[0] == d else x for k, x in final.items()}
            print(f"  zero point of {d} moved by {-off:+.2f} to the other decks'")
    # Land rows: those of the file being replaced, with any newer ones from the campaign's
    # `lands/` folder (measure_lands output, one file per deck) in place of the same card
    # and deck.
    lands = {}
    if os.path.exists(out):
        with open(out) as f:
            for l in f:
                if "[land vs basic]\t" in l:
                    lands[tuple(l.split("\t")[:2])] = l
    carried = len(lands)
    land_dir = os.path.join(HERE, "..", "data", f"campaign_{commit}", "lands")
    fresh = 0
    if os.path.isdir(land_dir):
        for name in sorted(os.listdir(land_dir)):
            if name.endswith(".tsv"):
                with open(os.path.join(land_dir, name)) as f:
                    for l in f:
                        if "[land vs basic]\t" in l:
                            lands[tuple(l.split("\t")[:2])] = l
                            fresh += 1
    if not lands:
        print("WARNING: no land rows ([land vs basic]) carried over or found: the exported "
              "file has no land values. Was the previous file at --out missing or replaced?",
              file=sys.stderr)
    lands = [lands[k] for k in sorted(lands, key=lambda k: (k[1], k[0]))]
    with open(out, "w", newline="") as f:
        f.write(HEADER.format(commit=commit))
        if older:
            f.write(f"# Pooled with earlier campaigns {', '.join(older)} (a card that changed by more than {zmax:g} se keeps only the newest value).\n")
        if align:
            f.write("# Older campaigns aligned: per-deck offset to the newest removed, campaign tau^2 added to their variance.\n")
        if center and align:
            f.write(f"# Each deck centred on the consensus of independent baselines (same typical draw: {', '.join(center)}"
                    + "".join(f"; {'+'.join(g)}" for g in joined) + ").\n")
        if fresh_decks:
            f.write(f"# Decks with a new list ({', '.join(x + '*' for x in fresh_decks)}) keep only {commit}'s values.\n")
        if changed:
            f.write(f"# {len(changed)} cards whose effect an engine fix changed keep no value from before it.\n")
        if table_w is not None:
            f.write(f"# Older campaigns count only against the peer field; the table part ({table_w:.0%}) is {commit}'s alone.\n")
            for cmd, tw in table_for.items():
                f.write(f"# Table part {tw:.0%} in the decks led by {cmd}.\n")
        if table_only:
            f.write(f"# Decks that hardly win against the peer field ({', '.join(x + '*' for x in table_only)}) count at the table only, centred on the other decks.\n")
        if factor is not None:
            f.write(f"# Those with a small spread of card values ({', '.join(x + '*' for x in rescale)}) are scaled up by {factor:.2f}.\n")
        if redo_pool is not None:
            f.write(f"# Re-measured rows (stage r*) pooled with the campaign's own unless more than {redo_pool:g} se apart.\n")
        if alias:
            f.write(f"# Deck aliases (older deck counted as the newest's): {', '.join(f'{v}={k}' for k, v in alias.items())}.\n")
        f.write("card\tdeck\tvalue\tse\tgames\tsim\tdate\n")
        f.writelines(lands)
        for (deck, card), (v, se, games, cmd, date) in sorted(final.items(), key=lambda x: (x[0][1], x[0][0])):
            f.write(f"{card}\t{cmd} ({deck})\t{v:.3f}\t{se:.3f}\t{games}\t{sim}\t{date}\n")
    print(f"{len(lands)} land rows ({carried} in the previous file, {fresh} from the campaign's lands folder)")
    for c in older:
        print(f"pooled with {c}: {dropped[c]} card values left out (changed by more than {zmax:g} se)")
        if c in shift:
            t2, off = shift[c]
            offs = sorted(off.values())
            print(f"  aligned: tau {math.sqrt(t2):.3f}, {len(offs)} deck offsets {offs[0]:+.2f} .. {offs[-1]:+.2f}")
    print(f"{len(final)} rows ({len({d for d, _ in final})} decks, {len({c for _, c in final})} cards) written to {out}")


if __name__ == "__main__":
    main()
