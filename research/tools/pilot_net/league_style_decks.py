"""Practice decks like the league's: league_style_decks.py <data dir> <practice deck glob> <out dir> <variants>

Every league deck with four in ten of its spells swapped for other cards of the same kind,
colours and cost (within 1) that the practice decks play. The real lists are never written, so
they stay out of the training games."""
import glob, json, os, random, re, sys

data, practice, out, variants = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4])
root = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "..")
cards = {c["name"]: c for c in json.load(open(os.path.join(data, "cards.json")))}


def read(path):
    rows = (re.match(r"(\d+)x? (.*)", line) for line in open(path, errors="ignore"))
    return [(int(m[1]), m[2].strip()) for m in rows if m]


def kind(c):
    return "land" if "Land" in c["type_line"] else "creature" if "Creature" in c["type_line"] else "spell"


pool = sorted({n for f in glob.glob(practice) for _, n in read(f) if n in cards})
rng = random.Random(5)
os.makedirs(out, exist_ok=True)
number = 0
for path in sorted(glob.glob(os.path.join(root, "league_data", "decks", "*.txt"))):
    deck = read(path)
    named = re.search(r"(?im)^commander\n(?:\d+x? )(.*)$", open(path).read())
    commander = named[1].strip() if named else deck[0][1]
    colours = set(cards[commander]["color_identity"])
    for _ in range(variants):
        have = {n for _, n in deck}
        lines = []
        for n, name in deck:
            if name == commander:
                continue
            c = cards.get(name)
            if c and kind(c) != "land" and rng.random() < 0.4:
                fits = [
                    x
                    for x in pool
                    if x not in have
                    and kind(cards[x]) == kind(c)
                    and set(cards[x]["color_identity"]) <= colours
                    and abs(cards[x]["cmc"] - c["cmc"]) <= 1
                ]
                if fits:
                    name = rng.choice(fits)
                    have.add(name)
            lines.append(f"{n} {name}")
        with open(os.path.join(out, f"{number:03d}.txt"), "w") as f:
            f.write(f"Commander\n1 {commander}\n\nDeck\n" + "\n".join(lines) + "\n")
        number += 1
