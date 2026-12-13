"""Rebuild opponent decks without non-token planeswalkers (+ burst cards for Will/Drake).
Usage: rebuild_no_pw.py <repo> <data dir with avoid.txt listing every planeswalker> <out dir>
Will was then rebuilt on its own (research/burst_turns_2026-12-13.md, "Will refitted"); this script gives the
no-planeswalker Will that the refit replaced."""
import json, re, sys, subprocess, os
from concurrent.futures import ThreadPoolExecutor
repo, ddir, out = sys.argv[1:4]
cs = {c['name']: c for c in json.load(open(f'{repo}/data/cards.json'))}
pws = {n for n, c in cs.items() if 'Planeswalker' in c['type_line']}
BASICS = {'Plains', 'Island', 'Swamp', 'Mountain', 'Forest', 'Wastes'}
BURST = {'Will': ['Desert Were-Worm', 'Dáin Ironfoot'], 'Drake': ['World War Hulk']}
LEAGUE_COL = {'Andrew':'UR','Drake':'UG','JD':'WUBRG','Javi':'WUBRG','John':'UG','Spencer':'WUBRG','Thomas':'WR','Will':'BR'}
B = f'{repo}/target/release/examples/build_standin'

def parse(text):
    cmd, deck, sec, piper = [], [], None, None
    for l in text.splitlines():
        m = re.match(r'# Prismatic Piper colour: (\w)', l)
        if m: piper = m.group(1)
        if l.strip() == 'Commander': sec = cmd; continue
        if l.strip() == 'Deck': sec = deck; continue
        m = re.match(r'(\d+) (.+)$', l.strip())
        if m and sec is not None: sec.append(m.group(2))
    return cmd, deck, piper

def colours(cmd, deck, piper):
    s = set()
    for n in deck:
        c = cs[n]
        if 'Land' not in c['type_line']: s |= set(c['color_identity'])
    if piper: s.add(piper)
    return ''.join(x for x in 'WUBRG' if x in s)

def job(name, text, picks, arch):
    cmd, deck, piper = parse(text)
    nonbasic = [n for n in deck if n not in BASICS]
    keep = [n for n in nonbasic if n not in pws] + BURST.get(name, [])
    withc = nonbasic + [p for p in picks if p in cs] + BURST.get(name, [])
    col = LEAGUE_COL.get(name) or colours(cmd, keep, piper)
    for b in BURST.get(name, []):
        col = ''.join(x for x in 'WUBRG' if x in set(col) | set(cs[b]['color_identity']))
    dst = f'{out}/{name}.txt'
    args = [B, ddir, cmd[0], col, arch, '22', dst, '--with', ';'.join(withc), '--keep', ';'.join(keep), '--spares', '70']
    if piper: args += ['--piper', piper]
    r = subprocess.run(args, capture_output=True, text=True)
    if r.returncode: print(name, 'FAILED', r.stderr[-800:]); return
    new = parse(open(dst).read())[1]
    gone = sorted(set(nonbasic) - set(new)); added = sorted(set(new) - set(nonbasic) - BASICS)
    print(f'{name} ({col}): removed {gone} added {added}', flush=True)

jobs = []
t = json.load(open(f'{repo}/league_data/table.json'))
for o in t['opponents']:
    jobs.append((o['player'], o['decklist'], [p['card'] for p in t['picks'].get(o['player'], []) if p.get('how','pick')!='traded_in'], 'Voltron' if o['player'] == 'Will' else 'none'))
blocks = open(f'{repo}/data/peer_field.txt').read().split('===')[1:]
for i, b in enumerate(blocks):
    jobs.append((f'peer{i:02d}', b, [], 'none'))
os.makedirs(out, exist_ok=True)
with ThreadPoolExecutor(4) as ex:
    list(ex.map(lambda j: job(*j), jobs))
