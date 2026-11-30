# Trade targets for the Thanos lists (scan of 30 Nov)

The trade market's four rounds were locked and finalised on 26 Nov, so nothing here can be
picked until a new round opens; the pool may have changed by then (re-scan first). Every
number is win-rate points for the list (30% the owner's table, 70% the peer field), on the
audited engine and the bots of 30 Nov. Data: `research/data/trade_pool_scan_2026-11-30.txt`.

## What a VP budget buys (20,000 fresh games, both swaps lists tested exactly as written)

| Budget | Picks | Session 5 | Session 6 |
|---|---|---|---|
| 8 VP | Sanguine Indulgence, Plunder the Trollshaws, Decoy Ploy, Call Damage Control | +4.45 ± 0.31 | +5.71 ± 0.29 |
| 16 VP | those four + River's Rebuke | +6.01 ± 0.32 | +6.78 ± 0.31 |
| 24 VP | those five + Mazemind Tome | +6.04 ± 0.33 | +7.87 ± 0.31 |

Cuts tested. Session 5: Panther Pounce, Thought Vessel, Stasis Snare, one Web Up (then
Vampire Nighthawk, Avengers: Under Siege). Session 6: Iron Man, Master of Machines, HULK
SMASH!, Vampire Nighthawk, Thought Vessel (then Attercop, Beorn's Hospitality).

### Re-tested on the lists and bots as of 30 Nov, afternoon (20,000 fresh games)

After Goblins and Rage into the Valley went into the lists and the fourth bot default:

| Budget | Picks | Session 5 | Session 6 |
|---|---|---|---|
| 8 VP | the four commons | +3.16 ± 0.31 (table +0.91, field +4.12) | +4.34 ± 0.30 (table +0.99, field +5.78) |
| 16 VP | + River's Rebuke | +4.69 ± 0.32 (table +1.16, field +6.20) | +5.79 ± 0.31 (table +1.50, field +7.62) |

Cuts: Session 5 Thought Vessel, Stasis Snare, one Web Up, Vampire Nighthawk (then Avengers:
Under Siege); Session 6 HULK SMASH!, Vampire Nighthawk, Thought Vessel, Attercop (then
Beorn's Hospitality). Most of the gain is against the wider field; against the owner's
table of Drake, Will and JD it is about one point.

### Packages aimed at the owner's table (20,000 fresh games, one run)

| Budget | Picks | Session 5 | Session 6 |
|---|---|---|---|
| 10 VP | Plunder the Trollshaws, Mazemind Tome | +2.65 ± 0.28 (table +1.78, field +3.03) | +2.92 ± 0.26 (table +3.12, field +2.84) |
| 26 VP | + Drogskol Reaver, Smaug | +1.74 ± 0.31 (table +3.62, field +0.94) | +2.96 ± 0.30 (table +4.28, field +2.40) |

Mixed (same games set-up): the four commons + Mazemind Tome (16 VP) Session 5 +3.57 ±
0.32 (table +1.49, field +4.47), Session 6 +5.36 ± 0.31 (table +2.19, field +6.71); with
River's Rebuke too (24 VP) +4.59 (table +1.46, field +5.93) and +6.68 (table +2.28, field
+8.56). For 16 VP the commons with River's Rebuke are better for Session 5 (+4.69) and
the commons with the Tome about as good for Session 6 (+5.36 against +5.79).

Against Drake, Will and JD the 26 VP package is the best measured (+3.6 and +4.3), but it
gives up most of the gain against the wider field. Which package to buy depends on who is
actually at the table; the stand-ins for the three are from earlier sessions.

## Each card alone in the weakest slot (two sets of games each)

| Card | VP | Session 5 | Session 6 |
|---|---|---|---|
| Sanguine Indulgence | 2 | +1.62 / +2.12 | +1.54 / +1.17 |
| Plunder the Trollshaws | 2 | +0.94 / +1.23 | +1.84 / +1.57 |
| Decoy Ploy | 2 | +0.96 / +1.64 | +1.26 / +1.21 |
| Call Damage Control | 2 | +1.35 / +1.26 | +1.28 |
| River's Rebuke | 8 | +1.75 / +2.06 | +1.79 / +1.59 |
| Mazemind Tome | 8 | +0.89 / +1.39 | +2.17 |
| Smaug, Wicked Worm | 8 | +1.63 / +1.63 | +1.42 |
| Drogskol Reaver | 8 | +0.65 / +0.93 | +1.87 |
| Finale of Revelation | 16 | +1.19 / +1.44 | +2.35 |
| Head of the Hunt | 8 | +1.02 / +1.19 | +0.77 |
| Lyra Dawnbringer | 16 | +0.25 | +1.04 |

Not worth their cost here: Swords to Plowshares (shop, 30 VP) -0.46, Swiftfoot Boots
-0.89, Cultivate -0.19, Mind Stone (skill tree, 5 VP) +0.47, My Precious -1.03, Mystical
Teachings, Nullpriest of Oblivion, Desecration Demon, Myojin of Night's Reach about zero.

## Shop (30 VP an item, one per session) and skill tree (5 VP)

Session 5 list, 12,000 games, one set of games each (not yet confirmed):
Propaganda (shop) +6.87 ± 0.29, +5.40 ± 0.28 on the final bots - by far the largest
number measured for any card. Checked against how willingly the bots pay the attack tax
(`MSH_TAX_PRICE`): +5.51 when they price the tax at a third of the default, +3.43 ± 0.27
when they ignore its cost altogether. So it is worth at least 3.4 points and probably
about 5: real, not an artefact. Austere Command (shop) +1.46. Skill tree: Fellwar Stone
+1.20, Exotic Orchard (for a Plains) +0.88, Path of Ancestry +0.70. Monologue Tax +0.82.
About zero: Blasphemous Act, Worn Powerstone, Bojuka Bog, Chromatic Lantern, Command
Beacon. Negative: Counterspell -0.64, Pongify -0.71, Phyrexian Arena -0.97, Beast Within
-1.00, Chaos Warp -1.28, Feed the Swarm -2.10, Crux of Fate -0.35, Rogue's Passage -0.42.

## Every rare and mythic in the trade pool (30 Nov)

All 14 mythics and 95 rares, in both lists: `research/data/trade_rares_mythics_2026-11-30.txt`
(Lord of Atlantis and Glamdring are not in the card list and were not tested). Session 5
numbers are against Thought Vessel (a card the deck uses), Session 6 against HULK SMASH!,
so Session 5 runs about a point lower.
- Good in both: Smaug, Wicked Worm (S5 +1.02, S6 +1.79), River's Rebuke (+0.94, +1.95),
  Mazemind Tome (+0.74, +1.97).
- Good in Session 6 only: Finale of Revelation (+0.12, +1.62), Drogskol Reaver (-0.52,
  +1.43; +1.0 and +2.3 against the owner's table), Riddles in the Dark (+0.06, +1.24).
- Lands for a Plains: Temple of Malady (+0.88, +0.63), Temple of Malice (+0.62, +0.72),
  Temple of Deceit, Temple of Silence, Temple of Mystery about +0.5.
- Mythics: Finale of Revelation earns 16 VP in Session 6 only. Inside Information measured
  about zero (-0.12, -0.63, +0.41) while the bot cast it with X of 1 or 2; with X sized by
  the life the deck can pay (bot fix of 30 Nov, 20,000 games): Session 5 +0.16 ± 0.22
  (table -1.15, field +0.73), Session 6 +1.46 ± 0.21 (table +0.54, field +1.85). Same
  runs: Finale of Revelation +0.03 / +1.78, Smaug +0.86 / +1.89. So in Session 6 it is in
  the same class as Finale; in Session 5 neither mythic is worth the slot.
- Most rares and mythics make the deck worse (Uncover the Moon-Letters -4.4, Scientist
  Supreme of A.I.M. -3.9, Tom, Bert, and William -3.8).
