#!/usr/bin/env python3
"""Per-card conformance report for the league pool.
Inputs: the engine's own coverage table (examples/sim_coverage --tsv), data/cards.json, the
real league decks, the peer field. Adds, per card, the rule areas its text touches where the
engine is known to be partial (see cr-map.md). Usage:
  cards.py <repo> <coverage.tsv> <out.tsv>"""
import csv, json, re, sys, os, glob, collections
repo, cov, out = sys.argv[1:4]
cards = json.load(open(os.path.join(repo, 'data/cards.json')))
parts = collections.defaultdict(list)
status = {}
for r in csv.DictReader(open(cov), delimiter='\t', quoting=csv.QUOTE_NONE):
    status[r['card']] = r['card_status']
    if r['handling'] != 'exact':
        parts[r['card']].append(f"[{r['handling']}] {r['trigger']}: {r['notes'] or r['text']}")
def decklist(lines):
    names = []
    for l in lines:
        m = re.match(r'\s*(\d+)x?\s+(.+?)\s*$', l)
        if m: names.append(m.group(2))
    return names
league = collections.Counter(); thanos = set()
for f in glob.glob(os.path.join(repo, 'league_data/decks/*.txt')):
    ns = set(decklist(open(f)))
    for n in ns: league[n] += 1
    if 'Thanos' in os.path.basename(f): thanos |= ns
peer = collections.Counter()
blocks = open(os.path.join(repo, 'data/peer_field.txt')).read().split('===')
for b in blocks:
    for n in set(decklist(b.split('\n'))): peer[n] += 1
# (flag, CR, fixed on the fix branch?, what, test on the card)
def T(p): 
    r = re.compile(p, re.I | re.S); return lambda c: bool(r.search(c['oracle_text'] or ''))
def kw(word):
    r = re.compile(r'(^|\n|, )' + word + r'(\b|,|\n|$)', re.I); return lambda c: bool(r.search(c['oracle_text'] or ''))
inst = lambda c: 'Instant' in c['type_line']
FLAGS = [
 ('TIMING', '117, 405', False, 'instant-speed card: playable only in the engine\'s fixed windows, nothing can answer it but a counterspell', lambda c: inst(c) or kw('Flash')(c)),
 ('COUNTER', '701.6, 608', False, 'counterspell: only cast as the spell is cast; cannot answer abilities or wait', T(r'counter target')),
 ('COPY', '707', False, 'copy effect: copiable values are approximated', T(r"becomes a copy|token that's a copy|copy target|copy that|copy it|copy of")),
 ('CTRL-TURN', '724', False, 'controlling another player is approximated', T(r'you control (that|target) player|control target player|gain control of target player')),
 ('END-TURN', '725', False, 'ending the turn is approximated', T(r'end the turn')),
 ('TILL-NEXT', '611.2', False, 'one "until your next turn" effect per permanent', T(r'until your next turn')),
 ('PROT', '702.16', False, 'protection is partial (grants, attachments)', T(r'protection from')),
 ('MULTIBLOCK', '509.1', False, 'bots never block more than one attacker with one creature', T(r'can block an additional|can block any number')),
 ('CHOICE', '614.12', False, '"as this enters, choose": the choice is made where it is used', T(r'as .{0,40} enters,? choose')),
 ('MASS-DIE', '603.10a, 704.3', True, 'mass removal or a death trigger: creatures left one at a time', T(r'destroy all|destroy each|exile all|each player sacrifices|all creatures get -|creatures get -\d|whenever .{0,60} dies|whenever one or more .{0,40} die')),
 ('DOUBLER', '616.1, 614', True, 'token/counter doubling or "plus one": did not stack or order correctly', T(r'twice that many|double the number|that many plus|plus an additional|an additional \+1/\+1 counter')),
 ('COST-ORDER', '601.2f', True, 'cost increase or reduction: applied in the wrong order', T(r'costs? \{[^}]+\}(\{[^}]+\})* (more|less)|costs? .{0,12}(more|less) to cast')),
 ('FREE-CAST', '107.3, 118.9', True, 'cast without paying: X and additional costs were wrong', T(r'without paying (its|their) mana cost')),
 ('TOKEN-COPY', '707.2, 704.5j', True, 'token copy: no dies trigger of its own, legend rule only on entry', T(r"token that's a copy")),
 ('CONTROL', '704.5j', True, 'control change: legend rule was not a state-based action', T(r'gain control|exchange control')),
 ('STRIKE', '510.4, 702.7', True, 'first/double strike: the second damage step used current keywords', lambda c: kw('First strike')(c) or kw('Double strike')(c) or T(r'gains? (first|double) strike')(c)),
 ('BLINK', '610.3, 903.9', True, 'exile and return: was a no-op on commanders', T(r'exile .{0,80}return (it|that card|them|those cards) to the battlefield')),
 ('ENTERS-WITH', '614.1c', True, 'enters with counters: enter triggers did not see them', T(r'enters? with')),
 ('GY-REPLACE', '614.1a', True, 'graveyard replacement ("exile it instead")', T(r'would (die|be put into .{0,30}graveyard).{0,60}exile')),
 ('EXTRA-COMBAT', '505.1a', True, 'extra combat: no main phase between combats', T(r'additional combat')),
 ('ATTACK-TAX', '508.1d', True, 'attack tax wording was only partly read', T(r"can't attack (you|.{0,30}) unless")),
 ('NO-LIFEGAIN', '119', True, '"your opponents can\'t gain life" was not recognised', T(r"opponents can't gain life")),
 ('BASE-PT', '613.4', True, 'base power/toughness setting stacked with characteristic-defining values', T(r'base power and toughness')),
 ('SPELL-KW', '702.15b, 702.2b', True, 'lifelink/deathtouch on a noncreature source did nothing', lambda c: 'Creature' not in c['type_line'] and T(r'lifelink|deathtouch')(c) and T(r'deals? ')(c)),
 ('AMASS', '701.47', True, 'amass: only a token Army was found', T(r'\bamass\b')),
 ('SAGA', '715, 704.5', True, 'Saga: final-chapter sacrifice only checked on the turn counter', lambda c: 'Saga' in c['type_line']),
 ('ATTACH', '704.5m-n', True, 'Aura/Equipment: illegal attachments did not fall off', lambda c: 'Aura' in c['type_line'] or 'Equipment' in c['type_line']),
]
rows = []
for c in cards:
    n = c['name']
    st = status.get(n, 'exact')   # cards with nothing to play are not in the table
    fl = [f for f in FLAGS if f[4](c)]
    open_ = [f[0] for f in fl if not f[2]]
    fixed = [f[0] for f in fl if f[2]]
    if st == 'none': cls_now = cls_fix = 'no effect'
    elif st == 'approx': cls_now = cls_fix = 'approximated'
    else:
        cls_now = 'exact' if not fl else 'exact, rules gap'
        cls_fix = 'exact' if not open_ else 'exact, rules gap'
    rows.append(dict(card=n, set=c['set'], type=c['type_line'], league_decks=league.get(n, 0),
        thanos='yes' if n in thanos else '', peer_decks=peer.get(n, 0), engine_status=st,
        class_main=cls_now, class_with_fix_branch=cls_fix,
        open_rule_flags=' '.join(open_), flags_fixed_on_branch=' '.join(fixed),
        engine_notes=' || '.join(parts.get(n, []))))
w = csv.DictWriter(open(out, 'w', newline=''), fieldnames=list(rows[0].keys()), delimiter='\t', quoting=csv.QUOTE_NONE, escapechar='\\')
w.writeheader(); w.writerows(rows)
json.dump({'flags': [(f[0], f[1], f[2], f[3]) for f in FLAGS]}, open(out + '.flags.json', 'w'))
# summary
def tab(key, rs):
    return collections.Counter(r[key] for r in rs)
print('cards', len(rows))
for key in ('engine_status', 'class_main', 'class_with_fix_branch'):
    print(key, dict(tab(key, rows)))
for s in sorted(set(r['set'] for r in rows)):
    print(s, dict(tab('class_main', [r for r in rows if r['set'] == s])), '->', dict(tab('class_with_fix_branch', [r for r in rows if r['set'] == s])))
print('league', dict(tab('class_main', [r for r in rows if r['league_decks']])), '->', dict(tab('class_with_fix_branch', [r for r in rows if r['league_decks']])))
print('thanos', dict(tab('class_main', [r for r in rows if r['thanos']])), '->', dict(tab('class_with_fix_branch', [r for r in rows if r['thanos']])))
fc = collections.Counter(); fd = collections.Counter()
for r in rows:
    for f in (r['open_rule_flags'] + ' ' + r['flags_fixed_on_branch']).split(): fc[f] += 1; fd[f] += 1 if r['league_decks'] else 0
for f in FLAGS: print(f"{f[0]:13s} {fc[f[0]]:4d} {fd[f[0]]:4d} {'fixed' if f[2] else 'open'}")
missing = [n for n in list(league) if n not in {c['name'] for c in cards}]
print('deck cards not in cards.json:', missing[:20])
