import sys,collections
H="../../../league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt"
lines=open(H).read().splitlines()
cmd=[];deck=collections.Counter();sec=None
for l in lines:
    if l.strip() in("Commander","Deck"): sec=l.strip(); continue
    if not l.strip(): continue
    n,name=l.split(' ',1)
    (cmd.append(name) if sec=="Commander" else deck.update({name:int(n)}))
def write(fn,d):
    with open('decks/'+fn,'w') as f:
        f.write("Commander\n1 "+cmd[0]+"\n\nDeck\n")
        for k in sorted(d):
            if d[k]>0: f.write(f"{d[k]} {k}\n")
    assert sum(d.values())==74,(fn,sum(d.values()))
def sw(d,ins,outs):
    d=d.copy()
    for o in outs: assert d[o]>0,(o); d[o]-=1
    for i in ins: d[i]+=1
    return d
H_out=["Artifist Acumen","Dedicated Commons","HULK SMASH!","Island","Ninja of the Hand","Panther Pounce","Saheeli, Jewel of Avishkar","Swamp"]
D_in=["Ghalta the Unstoppable","Infinite Coursework","Kree Sentinel","Pet Avengers","Plains","Plains","Vindictive Triumph","Warrior's Blades"]
D=sw(deck,D_in,H_out)
decks={
 "D0_draft":D,
 "H_hand":deck,
 "s1_ninja_for_coursework":sw(D,["Ninja of the Hand"],["Infinite Coursework"]),
 "s2_acumen_for_triumph":sw(D,["Artifist Acumen"],["Vindictive Triumph"]),
 "s3_pounce_for_blades":sw(D,["Panther Pounce"],["Warrior's Blades"]),
 "s4_hulk_for_ghalta":sw(D,["HULK SMASH!"],["Ghalta the Unstoppable"]),
 "s5_saheeli_for_kree":sw(D,["Saheeli, Jewel of Avishkar"],["Kree Sentinel"]),
 "s6_swamp_for_blades":sw(D,["Swamp"],["Warrior's Blades"]),
 "s7_handlands_for_blades":sw(D,["Island","Swamp","Dedicated Commons"],["Plains","Plains","Warrior's Blades"]),
 "s8_three_spells":sw(D,["Ninja of the Hand","Artifist Acumen","Panther Pounce"],["Infinite Coursework","Vindictive Triumph","Warrior's Blades"]),
 "s9_three_spells_handlands":sw(D,["Ninja of the Hand","Artifist Acumen","Island","Swamp","Dedicated Commons"],["Infinite Coursework","Vindictive Triumph","Warrior's Blades","Plains","Plains"]),
}
for k,v in decks.items(): write(k+".txt",v)
print(len(decks))
