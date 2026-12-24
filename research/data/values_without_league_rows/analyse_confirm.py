#!/usr/bin/env python3
"""Parts 1 and 2 of PREREG_confirm.md.
analyse_confirm.py decks <out dir> <tested list>   writes the drafts as deck files (from the gate's and the bench's output)
analyse_confirm.py read <out dir>                  the result, with the plan's pass rules"""
import glob, math, re, sys
from collections import Counter

CMD = "Thanos, the Mad Titan"
ROW = re.compile(r"\s*([\d.]+)%\s+([+-][\d.]+) ± ([\d.]+) vs the first")


def write(path, cards):
    cards = Counter({n: k for n, k in cards.items() if k})
    cards.pop(CMD, None)
    assert min(cards.values()) > 0 and sum(cards.values()) == 74, (path, sum(cards.values()))
    lines = [f"{k} {n}" for n, k in sorted(cards.items())]
    open(path, "w").write(f"Commander\n1 {CMD}\n\nDeck\n" + "\n".join(lines) + "\n")


def decks(out, tested):
    base = Counter()
    for l in open(tested, encoding="utf-8"):
        if m := re.match(r"(\d+)x? (.+)", l.strip()):
            base[m[2]] += int(m[1])
    items = lambda s: Counter({n: int(k) for k, n in re.findall(r"(\d+) (.+?)(?=, \d+ |$)", s)})
    for v in ("main", "L"):
        t = open(f"{out}/gate_{v}.txt", encoding="utf-8").read()
        m = re.search(r"tested deck has, build lacks: (.*)\n\s+build has instead:\s+(.*)\n", t)
        d = base.copy()
        d.subtract(items(m[1]))
        d.update(items(m[2]))
        write(f"{out}/decks/brom_{v}.txt", d)
        for l in open(f"{out}/pools_{v}.tsv", encoding="utf-8"):
            name, _, _, cards = l.rstrip("\n").split("\t")
            c = Counter({n: int(k) for k, n in (x.split("x", 1) for x in cards.split("|"))})
            write(f"{out}/decks/pool{name.rsplit('#', 1)[1]}_{v}.txt", c)


def gain(path):
    r = [ROW.match(l) for l in open(path, encoding="utf-8")]
    r = [m for m in r if m]
    assert len(r) == 2, path
    return float(r[1][2])


def stats(x, t):
    m = sum(x) / len(x)
    se = math.sqrt(sum((a - m) ** 2 for a in x) / (len(x) - 1) / len(x))
    return m, se, m - t * se


def read(out):
    ok = []
    for kind, n, t in (("brom", 16, 1.753), ("pool", 32, 1.696)):
        units = sorted({re.search(kind + r"(\d+)_", f)[1] for f in glob.glob(f"{out}/{kind}*_*_*.txt")}, key=int)
        val = {}
        for tab in ("brom_top", "stress"):
            by = {f: [gain(f"{out}/{kind}{u}_{tab}_{f}.txt") for u in units] for f in ("us", "nobody", "will")}
            val[tab] = [sum(x) / 3 for x in zip(*by.values())]
            m, se, lo = stats(val[tab], t)
            print(f"{kind} {tab}: {len(units)} units {m:+.2f} ± {se:.2f}, lower bound {lo:+.2f};",
                  ", ".join(f"{f} {stats(x, t)[0]:+.2f} ± {stats(x, t)[1]:.2f}" for f, x in by.items()),
                  f"; {sum(x > 0 for x in val[tab])} ahead")
        full = len(units) == n
        if kind == "brom":
            r, s = stats(val["brom_top"], t), stats(val["stress"], t)
            ok += [("1 realistic", full and r[2] > 0), ("1 stress", full and s[0] >= 0 and s[2] >= -0.25)]
        else:
            m, se, lo = stats([sum(x) / 2 for x in zip(*val.values())], t)
            print(f"pool average of both tables: {m:+.2f} ± {se:.2f}, lower bound {lo:+.2f}")
            ok += [("2", full and min(stats(x, t)[0] for x in val.values()) >= 0 and lo >= -0.25)]
    for name, passed in ok:
        print("part", name, "PASS" if passed else "FAIL")


if __name__ == "__main__":
    {"decks": decks, "read": read}[sys.argv[1]](*sys.argv[2:])
