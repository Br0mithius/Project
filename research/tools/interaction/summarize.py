#!/usr/bin/env python3
"""Summarise an interaction run (research/interaction/CONFIRM_PLAN.md's primary metric).

usage: summarize.py research/data/interaction/<run>

For each job file `<label>_<seed>.txt`: the arms' paired gains over the start on the held-out
opponents (mean of "held-out peer half" and "built-in test gauntlet"), and on the search
opponents. Per seed: the mean over the panel's commanders. Over seeds: mean, SE (SD of the
per-seed means / sqrt(k)) and the t 95% CI. Jobs with no judged lines are listed as missing.
"""
import math
import os
import re
import sys
from collections import defaultdict

T95 = {1: 12.71, 2: 4.30, 3: 3.18, 4: 2.78, 5: 2.57, 6: 2.45, 7: 2.36, 8: 2.31, 9: 2.26,
       10: 2.23, 11: 2.20, 12: 2.18, 13: 2.16, 14: 2.14, 15: 2.13}
T95_ONE = {1: 6.31, 2: 2.92, 3: 2.35, 4: 2.13, 5: 2.02, 6: 1.94, 7: 1.89, 8: 1.86, 9: 1.83,
           10: 1.81, 11: 1.80, 12: 1.78, 13: 1.77, 14: 1.76, 15: 1.75}
LINE = re.compile(r"judged \[(.+?)\] (.+?) vs start: ([+-][0-9.]+) ± ([0-9.]+)")


def main(d):
    per = defaultdict(lambda: defaultdict(dict))  # seed -> arm -> label -> value
    missing = []
    for f in sorted(os.listdir(d)):
        m = re.match(r"(.+)_(\d+)\.txt$", f)
        if not m:
            continue
        label, seed = m.group(1), int(m.group(2))
        sets = defaultdict(dict)
        for line in open(os.path.join(d, f), encoding="utf-8"):
            j = LINE.search(line)
            if j:
                sets[j.group(2)][j.group(1)] = float(j.group(3))
        if "optimised" not in sets:
            missing.append(f)
            continue
        races = [a for a in ("race full", "race small") if a in sets]
        for arm in ("optimised", "thorough swap search", *races):
            # A thorough arm that changed nothing has no line: it is the start (0).
            s = sets.get(arm, {})
            ho = [s.get("held-out peer half", 0.0), s.get("built-in test gauntlet", 0.0)]
            per[seed][arm + " held-out"][label] = sum(ho) / 2
            per[seed][arm + " search opp."][label] = s.get("search opponents", 0.0)
        for arm in races:
            per[seed][arm + " - optimised held-out"][label] = sum(
                sets[arm].get(k, 0.0) - sets["optimised"].get(k, 0.0)
                for k in ("held-out peer half", "built-in test gauntlet")) / 2
        o, t = sets["optimised"], sets.get("thorough swap search", {})
        per[seed]["optimised - thorough held-out"][label] = (
            (o.get("held-out peer half", 0) + o.get("built-in test gauntlet", 0))
            - (t.get("held-out peer half", 0) + t.get("built-in test gauntlet", 0))) / 2
    arms = sorted({a for s in per.values() for a in s})
    print(f"run {d}: seeds {sorted(per)}")
    for arm in arms:
        means = []
        for seed in sorted(per):
            v = per[seed].get(arm, {})
            if v:
                means.append(sum(v.values()) / len(v))
        k = len(means)
        if k < 2:
            continue
        mu = sum(means) / k
        sd = math.sqrt(sum((x - mu) ** 2 for x in means) / (k - 1))
        se = sd / math.sqrt(k)
        t = T95.get(k - 1, 1.96)
        lb1 = mu - T95_ONE.get(k - 1, 1.645) * se
        print(f"  {arm:34s} {mu:+.2f} ± {se:.2f} (SE over {k} seeds), 95% CI "
              f"[{mu - t * se:+.2f}, {mu + t * se:+.2f}], one-sided 95% LB {lb1:+.2f}; "
              f"per seed {', '.join(f'{x:+.2f}' for x in means)}")
    if missing:
        print("  missing (no judged lines): " + ", ".join(missing))


if __name__ == "__main__":
    main(sys.argv[1])
