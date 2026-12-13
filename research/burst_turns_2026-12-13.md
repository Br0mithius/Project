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
(Dec 17 onwards) are evidence. Drake is unchanged by the refit: 38% league-wide (real 27%) and 25.6% in
the top pod at focus 1.0, so league-wide Drake still runs high; not refitted here (the sim's Brom also
runs high league-wide, 48% against a real 33%, which the archenemy focus partly covers at his table).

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

**No swap holds: the list stays as it is.** Raw: /mnt/project-files/burst/.
