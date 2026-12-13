"""Write a table.json and peer_field.txt from the rebuilt decks. assemble.py <repo> <rebuild dir> <out table.json> <out peer_field.txt>"""
import json, sys
repo, rb, ot, op = sys.argv[1:5]
t = json.load(open(f'{repo}/league_data/table.json'))
for o in t['opponents']:
    o['decklist'] = open(f"{rb}/{o['player']}.txt").read()
json.dump(t, open(ot, 'w'), indent=2, ensure_ascii=False)
txt = open(f'{repo}/data/peer_field.txt').read()
parts = txt.split('===')
head = parts[0]
blocks = [open(f'{rb}/peer{i:02d}.txt').read().strip() + '\n' for i in range(len(parts) - 1)]
open(op, 'w').write(head + '===\n' + '===\n'.join(blocks))
