#!/usr/bin/env python3
"""Candidates for research/data/effect_changes.tsv: cards the engine may play differently since an
older version, so values measured before are of another card.

    changed_cards.py <old commit> <old SIM>

  probe  what data/probe_snapshot.txt records the card doing on a standard board differs between
         <old commit> and the working tree (the printed text and header line are not compared).
  notes  the card is named in the SIM_VERSION notes of src/playtest/simvalues.rs after <old SIM>,
         by its full name or the part before the comma ("Garruk"); `short` marks a short name
         that several cards share.

Neither is proof: the snapshot misses most fixes (it fires each ability once on one board), and
most cards in the notes only choose their targets earlier. Read the notes and add a row for a card
that did nothing, less, more or something else. Prints the candidates without a row, probe ones
first, and stops with an error if a row's card is not in cards.json."""
import csv
import json
import os
import re
import subprocess
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, "..", "..")


def snapshot(text):
    """Card name -> what the simulator does, without the printed text and the header line."""
    out = {}
    for block in re.split(r"\n\n(?=[^\n]* \| [^\n]* \| )", text.strip()):
        lines = block.split("\n")
        out[lines[0].split(" | ")[0].strip()] = "\n".join(
            l for l in lines[1:] if not l.startswith("TEXT:")
        ).strip()
    return out


def notes_after(old_sim):
    src = open(os.path.join(ROOT, "src/playtest/simvalues.rs")).read()
    head = src[: src.index("pub const SIM_VERSION")]
    text, sim = defaultdict(str), None
    for l in head.split("\n"):
        if not l.startswith("//") or l.startswith(("///", "//!")):
            continue
        m = re.match(r"// (\d+): (.*)", l)
        if m:
            sim, l = int(m.group(1)), m.group(2)
        if sim is not None and sim > old_sim:
            text[sim] += " " + l.lstrip("/ ").strip()
    return text


def main():
    commit, old_sim = sys.argv[1], int(sys.argv[2])
    with open(os.path.join(ROOT, "research/data/effect_changes.tsv")) as f:
        rows = list(csv.DictReader((l for l in f if not l.startswith("#")), delimiter="\t"))
    listed = {r["card"] for r in rows}
    old = snapshot(subprocess.check_output(
        ["git", "-C", ROOT, "show", f"{commit}:data/probe_snapshot.txt"], text=True))
    new = snapshot(open(os.path.join(ROOT, "data/probe_snapshot.txt")).read())
    cards = json.load(open(os.path.join(ROOT, "data/cards.json")))
    cards = cards["cards"] if isinstance(cards, dict) else cards
    names = {c["name"] for c in cards}
    unknown = listed - names
    if unknown:
        sys.exit(f"effect_changes.tsv names not in cards.json: {sorted(unknown)}")
    why = defaultdict(set)
    for n in sorted(names & set(new)):
        if n in old and old[n] != new[n]:
            why[n].add("probe")
    short = defaultdict(set)
    for n in names:
        if "," in n:
            short[n.split(",")[0]].add(n)
    for sim, text in notes_after(old_sim).items():
        # Longest names first, blanked once found, so "Thanos" isn't read in a longer name.
        found = []
        for n in sorted(names | set(short), key=lambda x: (-len(x), x)):
            pat = r"(?<![\w-])" + re.escape(n) + r"(?![\w-])"
            if re.search(pat, text):
                text = re.sub(pat, "#", text)
                found.append(n)
        for n in found:
            if n in names:
                why[n].add(f"notes{sim}")
            else:
                for full in short[n]:
                    why[full].add(f"notes{sim}" + ("" if len(short[n]) == 1 else "short"))
    todo = sorted(set(why) - listed, key=lambda n: ("probe" not in why[n], n))
    for n in todo:
        print(f"{n}\t{','.join(sorted(why[n]))}")
    print(f"{len(listed)} cards listed; {len(why)} candidates since SIM {old_sim}, {len(todo)} without a row "
          f"({sum('probe' in why[n] for n in todo)} with another snapshot)", file=sys.stderr)


if __name__ == "__main__":
    main()
