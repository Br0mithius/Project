#!/usr/bin/env python3
"""Part 3 of PREREG_confirm.md: L minus main, seed = unit, bar t >= 3.50. analyse.py <dir> <commanders dir> <cards.json>"""
import sys,math,json,collections,os
O,P,C=sys.argv[1:4]; col={c['name']:len(c['color_identity']) for c in json.load(open(C))}
R=lambda v,s:{l.split('\t')[0]:l.rstrip('\n').split('\t') for l in open(f'{O}/outside_{v}_{s}.tsv')}
def st(x):
    m=sum(x)/len(x);return m,math.sqrt(sum((a-m)**2 for a in x)/(len(x)-1)/len(x))
d=[];per={}
for s in range(1071,1079):
    a,b=R('main',s),R('L',s);want={l.strip() for l in open(f'{P}/commanders_{s-1070}.txt') if l.strip()}
    assert len(a)==len(b)==64 and a.keys()==b.keys() and {k.rsplit(' #',1)[0] for k in a}==want,s
    x={k:100*(float(b[k][1])-float(a[k][1])) for k in a};d.append(sum(x.values())/64)
    for k,v in x.items():per.setdefault(k.rsplit(' #',1)[0],[]).append(v)
m,se=st(d);print('seeds',[round(x,2) for x in d],f'mean {m:+.2f} se {se:.2f} t {m/se:.2f} lower95 {m-1.895*se:+.2f}','PASS' if m/se>=3.5 else 'FAIL')
pc={k:sum(v)/len(v) for k,v in per.items()};print(sum(v>0 for v in pc.values()),'of',len(pc),'commanders ahead')
g=collections.defaultdict(list)
for k,v in pc.items():g[col[k]].append(v)
for k in sorted(g):print(k,'colours',len(g[k]),'%+.2f ± %.2f'%st(g[k]))
for k in ('Elrond, Moon-Reader','Ramos, Dragon Engine','Super-Skrull',"Gandalf, Goblins' Bane",'Thorin Oakenshield'):print(k,'%+.1f'%pc[k])
own=set(('Elrond, Moon-Reader','Ramos, Dragon Engine','Super-Skrull',"Gandalf, Goblins' Bane",'Thorin Oakenshield'))
print('without these five %+.2f ± %.2f'%st([v for k,v in pc.items() if k not in own]))
