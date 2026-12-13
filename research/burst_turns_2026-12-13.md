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
| Will | rebuilt (next section) | |
| Drake | The Theorist, Jace Beleren | World War Hulk |
| JD | Garruk Veiled Butcher, The Theorist | Ghalta the Immovable, Twinned Vision |
| Javi | Garruk Veiled Butcher | New Horizons |
| Thomas | Chandra, Torch of Defiance | Valorous Stance |
| Andrew | Chandra, Torch of Defiance | Scrawling Crawler |
| peer field | 13 planeswalkers in 7 decks | pool cards (mostly Ghalta the Immovable) |

`league_data/decks/*.txt` had drifted from `table.json` for JD, Spencer, Thomas and Andrew (same PR,
different 60-card bases); both now hold the table's version, so pod checks and the app play the same
decks. `LEAGUE_DATA_VERSION` moved on, and `SIM_VERSION` is 32 (the table and peer field feed card values and benches).

## Table strength, planeswalkers removed (pod_compare, SIM 31, exploration seeds 31001-31013)

Before Will's refit (next section):

| | before | after |
|---|---|---|
| Thanos Dec 17 list vs Will/Drake/JD (focus 1.3, 16k games) | 13.0% | 19.0% |
| Will in that pod (focus 1.0) | 22.8% | 16.1% |
| Drake | 26.7% | 25.6% |
| JD | 19.8% | 17.4% |

Will's four planeswalkers were worth about 7 points; the burst cards gave back only a little (one copy
each in 75: the Worm reached the battlefield in 10 of 80 logged games).

## Will refitted to his real record (in-sample)

Real records (Mana Mixer playgroup Elo, 13 Dec, 21 games): Will (PrismGod, confirmed by Brom) 5 of 11
(45%; 95% Wilson 21-72%), Brom 3 of 9, Drakorex (assumed Drake) 3 of 11 (27%), JD/Javi 3/11 and 2/8,
Thomas 2/10, Andrew 2/10, John 0/6, Spencer 0/9. The no-planeswalker Will from a Brom-sized pool was far
too weak, so Will was rebuilt as a burst-Voltron deck and the pool size picked to match his record.
League-wide win rate in random pods of the nine decks (Brom's Dec 17 list + eight opponents, `baseline`,
12,000 games, seed 31071, no focus):

| Will build (all: Desert Were-Worm, Dáin Ironfoot, no planeswalkers) | Will | Brom | Drake |
|---|---|---|---|
| Brom-sized pool (`--spares 70`), his 12 equipment | 28.3% | 52.7% | 40.9% |
| every league card in B/R, his 12 equipment, 8 Mountains | 35.4% | 50.7% | 40.6% |
| default pool (66 commons/uncommons per colour, 14 rares), auto-Voltron | 39.5% | 51.3% | 38.6% |
| every league card in B/R, auto-Voltron (3 equipment) | 50.8% | 47.3% | 37.0% |
| **every league card in B/R, at least 6 equipment incl. Shield, Mjölnir, Swiftfoot Boots, 8 Mountains (shipped)** | **47.8%** | 48.3% | 38.0% |
| same with 8 equipment | 43.6% | 49.6% | 38.1% |

Shipped: `build_standin <dir> "Smaug, Wicked Worm" BR Voltron 11 Will.txt --pool 400 100 --keep
"Desert Were-Worm;Dáin Ironfoot;Captain America's Shield;Mjölnir, Hammer of Thor;Swiftfoot Boots"
--keep-type Equipment:6` (data dir with `avoid.txt` = every planeswalker), then 8 Mountain / 5 Swamp
(the Worm's +2/+0 per Mountain). 8 equipment, 36 rares/mythics (12 mythic): more than any known real
list, so this is an upper-bound collection fitted to a result, not a claim about his cards. It is the
only build that puts Will level with or ahead of Brom, as in real games. **This is an in-sample fit**:
`CALIBRATED_THROUGH` moves to 13 Dec in `research/tools/calibration.py`; only games logged after it
(Dec 17 onwards) are evidence.

## Drake refitted to his real record (in-sample)

With Will refitted, Drake (Tatyova) still won 36.8% league-wide against a real 3 of 11 (27%; 95% Wilson
10-57%). He was rebuilt from smaller pools, always keeping his identity: Tatyova ramp, all his
counterspells and interaction (Counterspell, Negate, An Offer You Can't Refuse, Voracious Greatshark,
Refute, Essence Scatter, Flashfreeze, Sound the Trumpets, We Say Thee Nay!, Into the Roil, Primal Might,
Reclamation Sage, Trygon Predator) and World War Hulk, with his earlier picks offered first
(`build_standin <dir> "Tatyova, Benthic Druid" UG none <seed> Drake.txt --pool C R --with "<picks>;<kept>"
--keep "<kept>"`, `avoid.txt` = every planeswalker). The bots' removal focus on Brom is the table's focus
setting and is unchanged. League-wide, `baseline`, 12,000 games, seed 31081, no focus, refitted Will:

| Drake build | Pool (C/U per colour, rares) | Drake | Will | Brom |
|---|---|---|---|---|
| before (SIM 32 deck data, World War Hulk added) | - | 36.8% | 46.5% | 49.9% |
| D66 | 66, 14, seed 11 | 37.5% | | |
| D40 | 40, 8, seed 11 | 31.9% | | |
| D35 | 35, 7, seed 11 | 33.5% | | |
| D30 | 30, 6 | 22.8% | | |
| Brom-sized (`--spares 70` / 150 / 250) | | 19.2% / 24.0% / 22.5% | | |
| **D40b (shipped)** | **40, 8, seed 12** | **27.4%** | 49.7% | 49.8% |

Pool sampling moves the result by several points at the same size (D40 against D40b), so the pick is a
fit to his record, not a claim about his collection. Shipped deck: 75 cards, no planeswalker, 15
rares/mythics, 9 Forest / 8 Island. Out: Captain America's Shield, Castle Doom, Emrakul the Exigent Doom,
Jiang Yanggu, Kang the Conqueror, Koma World-Eater, Preposterous Proportions, Quilled Greatwurm, River's
Rebuke, Ruric Thar, Secret Invasion, Sire of Seven Deaths, Theorist's Sanctum, Verdant Kraken. In:
Cultivate, Fellwar Stone, Mister Fantastic, Prime Speaker Zegana, Self-Reflection, Simulacrum Shaper,
Spinner of Souls, The Ten Rings, Theorist's Proxy, Thought Vessel, Way of the Paradox, Wood Elves.
**In-sample**, like Will's (same `CALIBRATED_THROUGH`, 13 Dec). The sim's Brom still runs high
league-wide (50% against a real 33%); the archenemy focus partly covers that at his table.

## Dec 17 list (step 4)

Base: `league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt` (unchanged, Saheeli stays).

First pass (before Will's refit; pod Will/Drake/JD rebuilt): all 66 spares in for Ninja of the Hand,
8,000 paired games, seed 32001. Leader Vigorbloom Vanguard +0.60 ± 0.28 (z 2.1, not significant after
66 tries); fresh seeds, 20,000 games: pod +0.34 ± 0.17 (32003), Will/Will/Drake +0.04 ± 0.15 (32005).

Final (SIM 32 tables, refitted Will), focus 1.3:
- Thanos Dec 17 list: **19.3%** on the top-table mix (`research/tools/pods/brom_top_table.tsv`, PR 157;
  24,000 games, seed 32007), **11.6%** against Will/Will/Drake (20,000 games, seed 32009).
- All 66 spares in for Ninja of the Hand on the top-table mix, 6,000 paired games, seed 32011: best
  Kree Commandos +0.37 ± 0.27 (z 1.4), Vigorbloom Vanguard +0.22, Vinelasher Adept +0.20, Kree Sentinel
  +0.15, Pet Avengers +0.07. Nothing reaches the z >= 2 nomination bar, so nothing goes to a confirm.
  Instant removal stays worse than Ninja: Last Gasp -0.72, Hero's Downfall -0.67, Vindictive Triumph
  -0.50, Mortify -0.35.

After Drake's refit (SIM 32 as shipped), focus 1.3:
- Thanos Dec 17 list: **20.0%** on the top-table mix (24,000 games, seed 32013), **11.9%** against
  Will/Will/Drake (20,000 games, seed 32015).
- 66-spare screen again on the mix, 6,000 paired games, seed 32017: best Kree Commandos +0.47 ± 0.30
  (z 1.6), Vigorbloom Vanguard +0.42, Borough Backup +0.35. Nothing reaches z >= 2, so nothing goes to a
  confirm. Worst: Gallia the Merrymaker -1.20, Project Deathlok Soldier -0.95.

**No swap holds: the list stays as it is.** Raw: /mnt/project-files/burst/.
