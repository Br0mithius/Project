#!/usr/bin/env python3
"""Do two card-value campaigns measure the same thing? (research/METHODOLOGY.md section 5)

    python3 research/tools/campaign_heterogeneity.py NEW:OLD [NEW:OLD ...] [--dir research/data]

Each argument names two campaigns by commit (`campaign_<sha7>/results.tsv` under --dir).
Per (deck, card) measured in both, each campaign's stages are pooled by inverse variance
(se floored at 0.1, as export_values.py does), then:
  var(z)      variance of z = (new - old) / sqrt(se_new^2 + se_old^2); 1.0 if they agree
  |z|>3       rows the export's --zmax 3 rule would drop, against 0.27% expected by chance
  tau         excess between-campaign SD of a card's value (method of moments, split
              evenly between the two campaigns); 0 if they differ only by noise
  deck sd     SD over decks (20+ shared cards) of the mean new - old: per-deck zero-point shifts
"""
import csv, math, os, statistics as st, sys


def load(path):
    acc = {}
    for r in csv.DictReader(open(path, newline=""), delimiter="\t"):
        if r.get("kind") != "card_value":
            continue
        acc.setdefault((r["deck"], r["subject"]), []).append(
            (float(r["value"]), max(float(r["se"]), 0.1)))
    out = {}
    for k, vs in acc.items():
        w = [1 / (s * s) for _, s in vs]
        out[k] = (sum(v * x for (v, _), x in zip(vs, w)) / sum(w), math.sqrt(1 / sum(w)))
    return out


def compare(new, old):
    ks = [k for k in new if k in old]
    if not ks:
        return None
    z = [(new[k][0] - old[k][0]) / math.hypot(new[k][1], old[k][1]) for k in ks]
    d2 = sum((new[k][0] - old[k][0]) ** 2 for k in ks)
    s2 = sum(new[k][1] ** 2 + old[k][1] ** 2 for k in ks)
    decks = {}
    for k in ks:
        decks.setdefault(k[0], []).append(new[k][0] - old[k][0])
    off = [st.mean(v) for v in decks.values() if len(v) >= 20]
    big = sum(abs(x) > 3 for x in z)
    return {
        "n": len(ks), "var_z": st.pvariance(z), "drop": big, "drop_pct": 100 * big / len(ks),
        "tau": math.sqrt(max(0.0, (d2 - s2) / len(ks) / 2)),
        "se_med": st.median(new[k][1] for k in ks),
        "deck_sd": st.pstdev(off) if len(off) > 1 else float("nan"), "decks": len(off),
    }


def main():
    args = sys.argv[1:]
    base = "research/data"
    if "--dir" in args:
        i = args.index("--dir")
        base = args[i + 1]
        del args[i:i + 2]
    if not args:
        sys.exit(__doc__)
    for pair in args:
        a, b = pair.split(":")
        A = load(os.path.join(base, f"campaign_{a}", "results.tsv"))
        B = load(os.path.join(base, f"campaign_{b}", "results.tsv"))
        r = compare(A, B)
        if r is None:
            print(f"{a} vs {b}: no common rows")
            continue
        print(f"{a} vs {b}: n={r['n']} var(z)={r['var_z']:.2f} |z|>3={r['drop']} "
              f"({r['drop_pct']:.1f}%, 0.27% by chance) tau={r['tau']:.2f} "
              f"median se={r['se_med']:.2f} deck sd={r['deck_sd']:.2f} ({r['decks']} decks)")


if __name__ == "__main__":
    main()
