# Summarises bot_regret's <out>.all.tsv by decision kind, one value per decision
# (mean of the alternatives minus the bot's choice; they share the bot's playouts, so
# counting alternatives separately overstates certainty).
# Usage: python3 research/tools/regret_by_card.py <out.tsv.all.tsv> <min decisions>
import sys,re,math,collections
rows=[l.rstrip('\n').split('\t') for l in open(sys.argv[1])][1:]
dec=collections.defaultdict(list)
for r in rows:
    if len(r)<12 or r[3]=='MainPhase': continue
    dec[(r[0],r[1],r[2],r[3],r[4])].append(r)
st=collections.defaultdict(list)
for k,v in dec.items():
    alts=[r for r in v if r[6]=='0']
    if not alts: continue
    po=int(v[0][5]); bw=int(v[0][8])
    m=sum(int(r[7]) for r in alts)/len(alts)
    st[(k[3], re.sub(r'\d+','#',k[4])[:70])].append((m-bw)/po)
for key,v in sorted(st.items(),key=lambda x:-sum(x[1])/len(x[1])):
    n=len(v)
    if n<int(sys.argv[2]): continue
    m=sum(v)/n; sd=math.sqrt(sum((x-m)**2 for x in v)/max(n-1,1))
    print(f"{100*m:+6.1f} ± {100*sd/math.sqrt(n):4.1f}  decisions={n:4d}  {' | '.join(key)}")
