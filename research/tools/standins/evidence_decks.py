"""Opponent decks from what each player can really own.

  evidence_decks.py <repo> <out dir> <first seed> <last seed> [player ...]

Reads every player's picks, purchases and trade-ins from `league_data/trades_through_round4.json` (Mana
Mixer's `league_overview`), samples per seed the cards each player still holds, and builds a 75-card deck
from them with `examples/build_standin --own` (build it with --release first). The rules (research/opponent_decks_2026-12-23.md):
- Foundations and shop cards: only the ones the trade log says the player picked or bought. None of the
  764 logged trade-ins is a Foundations card its owner had not picked first, so nobody opens them.
- Hobbit, Marvel and Reality Fracture cards: drawn at pack rates for the packs the player opened, less
  what they traded in (the same card if drawn, else one of the same rarity and colour).
- A known pick in the deck's colours is kept in the deck 26 times in 32 (Brom's own rate); cards bought or
  seen in play always.
"""
import json, os, random, re, subprocess, sys
from collections import Counter
from concurrent.futures import ThreadPoolExecutor

# Cards per pack by rarity: Brom's own packs (143 cards held, 88 traded in from packs, 28 picked).
PACK = {'common': 7.8, 'uncommon': 3.9, 'rare': 1.25, 'mythic': 0.25}
FRA_PACKS = 3
KEEP_RATE = 26 / 32
# commander, colours, Piper colour, archetype, packs opened (9 at kickoff, 3 weekly, plus rerolls; the
# split follows the sets of the trade-ins), cards seen in play.
PLAYERS = {
    'Will': ('Smaug, Wicked Worm', 'BR', None, 'Voltron', {'HOB': 13, 'MSH': 1}, ['Desert Were-Worm', 'Dáin Ironfoot']),
    'Drake': ('Tatyova, Benthic Druid', 'UG', None, 'none', {'HOB': 15, 'MSH': 1}, []),
    'JD': ('Nick Fury, Agent of S.H.I.E.L.D.', 'WUR', None, 'none', {'MSH': 11, 'HOB': 3}, []),
    'Spencer': ('Ramos, Dragon Engine', 'WUBRG', None, 'none', {'HOB': 12, 'MSH': 1}, []),
    'Thomas': ('Thorin Oakenshield', 'RW', None, 'none', {'HOB': 14}, []),
    'Javi': ('Super-Skrull', 'BGW', None, 'none', {'HOB': 9, 'MSH': 3}, []),
    'John': ('Elrond, Moon-Reader', 'UG', 'G', 'none', {'HOB': 12}, []),
    'Andrew': ("Gandalf, Goblins' Bane", 'UR', 'U', 'none', {'HOB': 11, 'MSH': 1}, ["Hawkeye's Bow"]),
}

# What Brom has told us about how a deck is built, as `build_standin` arguments: Will "stacking up
# equipment is also a huge problem" (11 Dec); Javi's is an Elf deck with white removal (3 Dec).
PLANS = {'Will': ['--keep-type', 'Equipment:7'], 'Javi': ['--keep-type', 'Elf:16', '--keep-removal', 'W:7']}


def trades(src):
    r = json.load(open(src))['results']
    row = lambda x: {'card': x['cardName'], 'round': x['roundNumber'], 'set': x['setCode'].upper(), 'rarity': x['rarity'].lower()}
    return {p: {'picks': [row(x) for x in r['picks'][p]], 'trade_ins': [row(x) for x in r['tradeIns'][p]],
                'bought': [{'card': x['name'], 'round': x['roundNumber'], 'how': x['kind'].lower()} for x in r['extras'].get(p, [])]}
            for p in r['picks']}


def load_cards(repo):
    cards = json.load(open(f'{repo}/data/cards.json'))
    by = {}
    for c in cards:
        by[c['name']] = c
        by.setdefault(c['name'].split(' // ')[0], c)
    return cards, by


def known(t, by):
    """Cards the player still holds for certain: picked or bought, less any copy traded in later."""
    have = Counter(by[x['card'].split(' // ')[0]]['name'] for x in t['picks'] + t['bought'] if x['card'].split(' // ')[0] in by)
    for x in t['trade_ins']:
        n = x['card'].split(' // ')[0]
        if n in by and have[by[n]['name']] > 0:
            have[by[n]['name']] -= 1
    return +have


def sample(t, packs, cards, by, rng):
    """Pack cards the player still holds."""
    held = []
    for st, k in packs.items():
        for rar, rate in PACK.items():
            pool = [c['name'] for c in cards if c['set'] == st and c['rarity'] == rar and 'Basic' not in c['type_line']]
            n = int(k * rate + rng.random())
            held += [rng.choice(pool) for _ in range(n)]
    picked = Counter(by[x['card'].split(' // ')[0]]['name'] for x in t['picks'] if x['card'].split(' // ')[0] in by)
    for x in t['trade_ins']:
        c = by.get(x['card'].split(' // ')[0])
        if c is None or c['set'] not in packs:
            continue
        if picked[c['name']] > 0:
            picked[c['name']] -= 1
            continue
        if c['name'] in held:
            held.remove(c['name'])
            continue
        same = [h for h in held if by[h]['rarity'] == c['rarity'] and by[h]['color_identity'] == c['color_identity']]
        same = same or [h for h in held if by[h]['rarity'] == c['rarity']]
        if same:
            held.remove(rng.choice(same))
    fra = {'FRA': FRA_PACKS}
    if 'FRA' not in packs:
        held += sample({'picks': [], 'trade_ins': []}, fra, cards, by, rng)
    return held


def build(repo, out, a, b, who):
    cards, by = load_cards(repo)
    log = trades(f'{repo}/league_data/trades_through_round4.json')
    walkers = [c['name'] for c in cards if 'Planeswalker' in c['type_line']]
    exe = f'{repo}/target/release/examples/build_standin'

    def job(p, seed):
        cmd, col, piper, arch, packs, seen = PLAYERS[p]
        rng = random.Random(f'{p}:{seed}')
        k = known(log[p], by)
        pool = Counter(sample(log[p], packs, cards, by, rng)) + k + Counter(seen + [cmd])
        d = f'{out}/{p}_{seed}'
        os.makedirs(d, exist_ok=True)
        for f in ('cards.json', 'sim_card_values_default.tsv', 'peer_field.txt', 'scryfall_rulings.json'):
            if not os.path.exists(f'{d}/{f}'):
                os.symlink(os.path.abspath(f'{repo}/data/{f}'), f'{d}/{f}')
        json.dump(json.load(open(f'{repo}/research/s6_setup/rules.json')), open(f'{d}/rules.json', 'w'))
        open(f'{d}/avoid.txt', 'w').write('\n'.join(walkers) + '\n')
        open(f'{d}/collection.txt', 'w').write(''.join(f'{v} {n}\n' for n, v in sorted(pool.items())))
        fits = lambda n: set(by[n]['color_identity']) <= set(col)
        # Each known pick is kept with Brom's own rate (26 of his 32 picks and purchases are in his Dec 17
        # list); the rest stay in the pool, where the builder may still take them.
        sure = {by[x['card'].split(' // ')[0]]['name'] for x in log[p]['bought'] if x['card'].split(' // ')[0] in by} | set(seen)
        keep = [n for n in list(k) + seen if n != cmd and fits(n) and (n in sure or rng.random() < KEEP_RATE)]
        known_fit = {n for n in list(k) + seen if n != cmd and fits(n)}
        args = [exe, d, cmd, col, arch, str(seed), f'{out}/{p}_{seed}.txt', '--own', '--keep', ';'.join(dict.fromkeys(keep))]
        args += PLANS.get(p, [])
        if piper:
            args += ['--piper', piper]
        r = subprocess.run(args, capture_output=True, text=True)
        if r.returncode:
            return f'{p} {seed} FAILED {r.stderr[-600:]}'
        deck = open(f'{out}/{p}_{seed}.txt').read()
        names = re.findall(r'^\d+ (.+)$', deck, re.M)
        return (f'{p} {seed}: holds {sum(pool.values())}, {sum(v for n, v in pool.items() if fits(n))} in colour; '
                f'{sum(n in names for n in known_fit)}/{len(known_fit)} known cards in; {r.stderr.strip().splitlines()[-1]}')

    with ThreadPoolExecutor(4) as ex:
        for line in ex.map(lambda x: job(*x), [(p, s) for p in who or PLAYERS for s in range(a, b + 1)]):
            print(line, flush=True)


if __name__ == '__main__':
    build(sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), sys.argv[5:])
