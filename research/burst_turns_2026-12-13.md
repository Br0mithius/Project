# Will and Drake's burst turns, and opponents without planeswalkers (13 Dec 2026)

Brom (13 Dec): decks "hit a power spike out of nowhere and then swing for a lot of damage". Will has
"a worm that gives him two combats and a dwarf that gives everything double strike"; Drake has "a card
that doubles his board's toughness and then gives them trample". Also: no real league deck runs a
planeswalker (only Jace tokens), and Drake describes his own play as "I rarely attack unless I can make
it worthwhile and my wincon is to 1 shot people", chipping when the crack-back is small and going all in
when the swing kills or leaves the player for the next seats to finish. We don't have their lists, so
these are assumptions (Brom asked us to fill in the blanks).

## Cards (assumptions)

- **Will's worm: Desert Were-Worm** (HOB rare, Dragon Wurm; in the league trade pool). Exact match:
  "Whenever you attack with creatures with total power 12 or greater for the first time each turn,
  untap all attacking creatures. After this phase, there is an additional combat phase." Thomas's
  stand-in already had one.
- **Will's dwarf: Dáin Ironfoot** (HOB rare, Dwarf Warrior). Exact match for a Voltron deck: "Whenever
  Dáin attacks, each equipped attacking creature gains double strike until end of turn."
- **Drake's card: no exact match** in the league's card list (FDN, MSH, HOB, FRA; 1,279 cards) or the
  connector's search. Closest: **World War Hulk** (MSH rare saga; III: "double its power and toughness
  and it gains trample", one creature). Board-wide doublers (Unnatural Growth, Zopandrel) are not league
  cards. Drake's stand-in already has Preposterous Proportions (+10/+10 to the team).

## Engine (step 1)

`src/playtest/burst_tests.rs`, five tests on the real cards, all pass on main's engine (no engine change
needed): Will's turn through the bots' own attack (two combats, no main phase between per CR 505.1a and
500.8, the equipped attacker double striking in both, CR 702.4b); the Worm's 12-power threshold; World
War Hulk III doubling a creature with counters (5/10 -> 10/20, CR 701.10d, layer 7c) and granting
trample (layer 6); Overrun; double strike plus trample over a chump (4 + 6, CR 702.19c/e).

## Decks (step 2)

`research/tools/standins/rebuild_no_pw.py` rebuilds every opponent (the 8 of `table.json` and the 12 of
`data/peer_field.txt`) with `build_standin --spares 70`, seed 22 (PR 99's pools), keeping every card
except non-token planeswalkers (`avoid.txt` lists all 13) and forcing in the burst cards: Will +Desert
Were-Worm +Dáin Ironfoot, Drake +World War Hulk. Spencer and John, with no planeswalker, came out
identical to before, so the rebuild reproduces PR 99. Changes:

| deck | out | in |
|---|---|---|
| Will | Ajani Unrelenting, Chandra Flameshaper, Garruk Veiled Butcher, Liliana Dreadhorde General | Desert Were-Worm, Dáin Ironfoot, Crash Through, Heraldic Banner |
| Drake | The Theorist, Jace Beleren | World War Hulk |
| JD | Garruk Veiled Butcher, The Theorist | Ghalta the Immovable, Twinned Vision |
| Javi | Garruk Veiled Butcher | New Horizons |
| Thomas | Chandra, Torch of Defiance | Valorous Stance |
| Andrew | Chandra, Torch of Defiance | Scrawling Crawler |
| peer field | 13 planeswalkers in 7 decks | pool cards (mostly Ghalta the Immovable) |

`league_data/decks/*.txt` had drifted from `table.json` for JD, Spencer, Thomas and Andrew (same PR,
different 60-card bases); both now hold the table's version, so pod checks and the app play the same
decks. `LEAGUE_DATA_VERSION` moved on.

## Table strength (pod_compare, SIM 31, exploration seeds 31001-31013)

| | before | after |
|---|---|---|
| Thanos Dec 17 list vs Will/Drake/JD (focus 1.3, 16k games) | 13.0% | 19.0% |
| Will in that pod (focus 1.0) | 22.8% | 16.1% |
| Drake | 26.7% | 25.6% |
| JD | 19.8% | 17.4% |

Will's four planeswalkers were worth about 7 points; the burst cards give back only a little (one copy
each in 75: the Worm reached the battlefield in 10 of 80 logged games). Real records (Mana Mixer Elo,
21 games): Will (PrismGod) 5/11 = 45%, Drake 3/11 = 27%. So Drake is calibrated and the sim's Will is
now too weak against the real one: his real deck is likely built harder around the burst (more Mountains
for the Worm, more equipment for Dáin) than our stand-in. Next step if wanted: rebuild Will as a
burst-Voltron deck (Worm + Dáin + max equipment + Mountains) and calibrate it to ~45%.

## Bot rules (step 2-3), off by default

- `exp::BURST_PLAN` (bit 69): the attack plan prices double strike from an attacking enabler and an
  extra combat the group sets off. Found by log: the bots kept Dáin home ("would die for less") because
  his trigger was valued with nobody attacking. Will, one seat: +0.17 ± 0.13 (seed 31021), +0.11 ± 0.08
  (31023; table +0.33 ± 0.14). Drake 0.000.
- `exp::BURST_THREAT` (bit 70): removal rates a combat multiplier by half the damage it adds to its
  controller's next swing. Thanos one seat +0.01 ± 0.01 (31031).
- Both, one seat, 6-deck panel (31041, 3,000 games): every deck within ±0.1 (most exactly 0): these
  cards are too rare in 75-card singleton for the rules to fire often.
- `exp::PATIENT` (bit 71, Drake's described style): hold every attack on the race check with K 0.1, and
  go all in when everything through the blockers plus half the power of the seats before the target's
  next turn reaches its life. Drake one seat (31051, 4,000 games): full rule -2.19 ± 0.32; K 0.2 -1.79;
  all-in part alone -4.34 ± 0.41; hold part alone -0.78 ± 0.26; all-in only on a real kill -1.43. The
  existing attack plan already does crack-back-aware chipping (the race hold, `MSH_RACE_K` 0.2) and
  sends only what a kill needs; Drake's own words describe roughly that. Not adopted.

## Dec 17 list (step 4)

Base: `league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt` (unchanged, Saheeli stays).
All 66 spares in for Ninja of the Hand, pod Will/Drake/JD rebuilt, 8,000 paired games, seed 32001.
Leader: Vigorbloom Vanguard +0.60 ± 0.28 (z 2.1; not significant after 66 tries, Bonferroni z 3.2).
Instant removal is worse than Ninja here: Hero's Downfall -0.68, Mortify -0.69, Vindictive Triumph
-0.66, Last Gasp -0.41, Essence Burn -0.41, Stingerquill Charm -0.38, Hour of Defeat -0.24, Unsummon
-0.16. Confirm on fresh seeds, 20,000 games: pod +0.34 ± 0.17 (32003), Will/Will/Drake +0.04 ± 0.15
(32005, Thanos 14.3%). Fails the tough-pod check: **no swap holds; the list stays as it is.**
Raw: /mnt/project-files/burst/.
