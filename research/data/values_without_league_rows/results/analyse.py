import collections,math,glob,json,sys
R=lambda n,v,s:{l.split('\t')[0]:l.rstrip('\n').split('\t') for l in open(f'/tmp/L/{n}_{v}_{s}.tsv')}
C={c['name']:len(c['color_identity']) for c in json.load(open('/tmp/g_main/cards.json'))}
def st(d):
    m=sum(d)/len(d); se=math.sqrt(sum((q-m)**2 for q in d)/(len(d)-1)/len(d)) if len(d)>1 else float('nan'); return m,se
for n,S,size in(('outside',range(1041,1049),64),('panel',range(1051,1059),44)):
    S=[s for s in S if glob.glob(f'/tmp/L/{n}_L_{s}.tsv')]
    if not S: continue
    d=[];per=collections.defaultdict(list);same=0
    for s in S:
        a,b=R(n,'main',s),R(n,'L',s); assert len(a)==len(b)==size and a.keys()==b.keys(),(s,len(a),len(b))
        x={k:100*(float(b[k][1])-float(a[k][1])) for k in a}; d.append(sum(x.values())/size); same+=sum(a[k][3]==b[k][3] for k in a)
        for k,v in x.items(): per[k.rsplit(' #',1)[0]].append(v)
    m,se=st(d); print(f'== {n}: per seed',[round(q,2) for q in d],f'mean {m:+.2f} se {se:.2f} t {m/se if se else 0:.2f} lower95 {m-1.89*se:+.2f}; identical decks {same} of {size*len(S)}')
    if n=='outside':
        by=collections.defaultdict(list)
        for k,v in per.items(): by[C[k]].append(sum(v)/len(v))
        for c in sorted(by): print(f'   {c} colours: {len(by[c])} commanders {st(by[c])[0]:+.2f} +- {st(by[c])[1]:.2f}')
        own={"Gandalf, Goblins' Bane","Thorin Oakenshield","Super-Skrull","Elrond, Moon-Reader","Ramos, Dragon Engine"}
        rows={l.split('\t')[1] for l in open('/tmp/g_main/sim_card_values_default.tsv') if l[0]!='#'}
        o=[sum(v)/len(v) for k,v in per.items() if k not in own and any(k in r for r in rows)]; r=[sum(v)/len(v) for k,v in per.items() if not any(k in q for q in rows)]
        for t,x in(('other commanders with own rows',o),('no own rows',r)):
            if len(x)>1: print(f'   {t}: {len(x)} {st(x)[0]:+.2f} +- {st(x)[1]:.2f}')
        for k in sorted(own): 
            if k in per: print('   league:',k,[round(v,1) for v in per[k]])
    if n=='panel' or len(sys.argv)>1:
        for k,v in sorted(per.items(),key=lambda e:-sum(e[1])/len(e[1])): print('   %-38s %+.2f +- %.2f'%(k,*st(v)))
