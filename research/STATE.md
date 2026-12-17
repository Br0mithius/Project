# Where everything stands (5 Dec 2026)

**17 Dec (audit): SIM_VERSION 37; this page is mostly a 5-11 Dec snapshot.** For what is true
now read `METHODOLOGY.md` and the scoreboard (`python3 research/tools/scoreboard.py`), the
version log at the top of `src/playtest/simvalues.rs`, the dated `FINDINGS.md` entries
(13-15 Dec), `ROADMAP.md` (Pilot status) and the Dec 17 list,
`league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt`.

**11 Dec: the league is 75-card singleton from Session 6 (17 Dec), SIM_VERSION 22.** What
changed, the assumptions and the owner's 75-card list: `league_75_singleton_2026-12-11.md`.
The 60-card lists and numbers below are history until re-measured.

One page of what is true now. `FINDINGS.md` is the dated log behind it (older entries there
carry numbers that later work replaced); `ROADMAP.md` is what is left.

## The owner's decks

Tested lists: `league_data/decks/Brom - Thanos Session 5 (tested).txt` and `... Session 6
singleton (tested).txt`. Changes confirmed on two or more sets of games, still holding on
the corrected simulator of 1 Dec. The final scan of 2 Dec (every owned spare card x the 8
weakest slots, plus land counts) found no further swap for Session 5: the list is final. The same scan for Session 6
(singleton, 2 Dec) found two swaps that hold (below). A re-check on 3 Dec, after the card values were re-measured, found a third (Kree Sentinel out, Iron Man back in); Session 5 re-checked unchanged. Fresh-seed scans of both lists later on 3 Dec found nothing more (She-Hulk -> Iron Man or Rage in Session 5: even on 40,000 fresh games, though better against the table stand-ins).

| List | Out | In | Worth (latest run) |
|---|---|---|---|
| Session 5 | Thor Odinson | Stony-Voiced Goblins | +0.66 |
| Session 5 | Panther Pounce | Stony-Voiced Goblins (second) | +0.52 |
| Session 6 | Thor Odinson | Stony-Voiced Goblins | +0.51 |
| Session 6 | Iron Man, Master of Machines | Rage into the Valley | +0.40 |
| Session 5 | Vampire Nighthawk | Dependable Quinjet | +0.59 / +0.88 (two fresh sets; +0.62 in the app's build) |
| Session 6 | Doc Samson, Super Psychiatrist | Dependable Quinjet | +1.22 / +0.61 (two fresh sets); adds +0.88 in the combination |
| Session 6 | Plains | Island | +0.42 / +0.61 (two fresh sets); adds +0.54 in the combination |
| Session 6 | Kree Sentinel | Iron Man, Master of Machines | +0.43 / +0.37 (two fresh sets, 3 Dec) |

Also kept from earlier rounds: She-Hulk, Jade Defender and Beorn's Hospitality in Session 5.
The owner makes these in Mana Mixer and in the app (the app does not read the tested files).
Nothing else in the owner's own pool beats a card in either list (pool scans and paired
tests of 1 Dec). Further gains need cards from the trade pool, shop or skill tree.

## What to pick up (trade pool, shop, skill tree)

`TRADE_TARGETS.md`, top section (corrected simulator, blank-card baseline). Confirmed twice:
Smaug, Wicked Worm (8 VP), Mazemind Tome (8 VP), Plunder the Trollshaws (2 VP), Fellwar
Stone (skill tree, 5 VP). These also help against the owner's own table. Propaganda (shop,
30 VP) is worth about 5 points if it ever becomes available. Also confirmed twice by the
full re-test (job 15) and fresh games: the skill-tree lands Exotic Orchard and Path of
Ancestry (each about +1.2 in place of a Plains, both lists), Austere Command (shop, about
+1.1), and in Session 6 Confiscate, River's Rebuke and Monologue Tax. The trade market has
been locked since 26 Nov; re-scan the pool when a round opens. Bought together (job 18): the two
lands, then Smaug (S5) or Mazemind Tome (S6), then Plunder add up to about +4 points in
each list.

## The simulator and bots

- Rules: two audit rounds against printed text and rulings (1,266 cards; about 210 fixes),
  plus the log audit of 1 Dec (lifelink once per source, two-pile digs, legend rule for
  token copies, commanders returned to hand). Remaining known gaps: `audit/README.md`.
- Bot defaults judged by paired win rate, one seat and every seat: middle-rounds attack
  hold; a power-up commander waits for its power-up mana; own losses to a mass effect
  weigh 4x; strict two-land keeps; power-up decks draw first early; a spent power-up
  commander trades freely, saves the power-up for a real effect and swings with lifelink;
  protection spells answer wipes; only a removal power-up is held back. About 45 other
  candidates measured and dropped (list in `pub mod exp`, src/playtest/ai.rs).
- Per-card review of both lists (3 Dec): the per-card report and a 590-game self-review
  found no bot mistake beyond noise once each decision is counted once. Four candidates were
  dropped (SAGA_NOW, CMDR_TARGET, MULL_BOTTOM; SAC_SPENT_CMDR helps our seat by about +0.15
  but stays opt-in). Play tip: sacrifice a spent Thanos to Arbiter of Woe when the recast
  is affordable.
- Card ratings: the valuation scan (`audit/bot_valuation_scan.txt`) fixed ratings that
  ignored X or the board; Inside Information's X follows life; Beorn's Hospitality's
  lasting Bear rated at 0.15 (0.8 cost the Session 5 list 0.8 points).
- Play tab: about 80 decisions returned to the player over three passes; `examples/
  human_fuzz` (150,000+ random hand-played games, crashes found and fixed).
- Other decks' audit (3-4 Dec, ledger `audit/other_decks_audit.md`): rules fixes with tests
  (Dictate of Kruphix, Bloodthirsty Conqueror, Fynn, Thorin's ward, River's Rebuke with Auras,
  Equipment that is a creature, token power on entry) and twelve bot rules adopted
  (`exp::ADOPTED`): the ten of 4 Dec night, then from the campaign ANIMATE_ATTACHED (Iron Man
  Armor) and COPY_LEGEND (Extravagant Replication: +1 to +4 points in the three peer decks
  that play it). Retired with numbers kept: EDICT_COUNT, LANDFALL_FIRST, SAGA_DRAW_LATE,
  BLINK_ATTACKER.

## Card values by commander (12 Dec: 75-card singleton, typical-card baseline, SIM_VERSION 22)

- `data/campaign_ec72db5/`: the 21 decks at 75 cards (owner_Thanos_75, 8 league, 12 peer), every legal
  card including Brom's 41 Reality Fracture cards, measured against **typical real cards of the same
  cost** (`measure_commander --typical 5`) instead of a vanilla N/N; stages 1-3 (Thomas's stage 3 job
  was lost on the runner) and the Thanos 75 lands. Shipped pooled with the SIM 21 typical campaign
  (`campaign_07f4923`) and the five vanilla campaigns, after the methodology audit with
  `--alias owner_Thanos_75=owner_Thanos_S6 --align 1 --center ec72db5,07f4923` (older campaigns
  shifted per deck and down-weighted by their tau; each deck centred on independent baselines):
  +1.99 ± 0.14 on 8 held-out seeds (8/8), Thanos gate on Brom's pool not worse (+0.5 over main on
  gate seeds 2-4) (`data/builder_bench_v22/`). Next typical campaign: a new `--typical-seed`. Why typical: on SIM 21 it beat the vanilla baseline by +2.23 ± 0.18
  (8 seeds, one campaign each). Alone, one typical campaign carries per-deck offsets (its sampled
  baseline cards set each deck's zero); pooling removes them.

### SIM 21 (11 Dec)


- Version 21 campaign (`data/campaign_a61a571/`, main a61a571, seeds 61-63, stages 1-3 and
  lands; inputs refreshed for PR 93's Will and Drake and PR 94's archenemy table) joined the
  pool: `export_values.py --commit a61a571 --pool bd64a7a,78a86f0,524a618,b732666 --sim 21`.
  Against the pooled v18 values on version-21 code: **+0.86 ± 0.07 over ten fresh seeds; the review's eight seeds +0.55 ±
  0.10; all 18: +0.73 ± 0.07, ahead on every one** (`data/builder_bench_v21/`); the gain sits in the decks the new table moved most
  (Doom, Tatyova, Bard), Thanos flat. Rows stamped 21.
- Next: `campaign_07f4923` measures the same decks against typical real cards of each cost
  instead of a vanilla N/N (`measure_commander --typical 5`); it ships only if it beats these.

### Pooled across campaigns (7 Dec, SIM_VERSION 18)


- Version 18 campaign (`data/campaign_bd64a7a/`, main bd64a7a, seeds 31-33, stages 1-3 and
  lands) joined the pool: `export_values.py --commit bd64a7a --pool 78a86f0,524a618,b732666
  --sim 18`. Against the previous pooled values on version-18 code: flat within noise, +0.11 ±
  0.13 over nine fresh seeds (six here, three from the review; `data/builder_bench_v18/`). Rows
  stamped 18, so the app counts them as current.

### Pooled across campaigns (7 Dec, SIM_VERSION 17)

- The app's values are now pooled across campaigns (Brom's decision, 7 Dec):
  `export_values.py --commit 78a86f0 --pool 524a618,b732666 --sim 17` joins each card's
  version-17 value (`data/campaign_78a86f0/`, seeds 21-24, every card at least 3,500 games)
  with its version-16 and version-15 values, leaving out any older value more than 3 se from
  the newest (the card really changed). Builder benchmark against the v16 values on version-17
  code, seeds 113 / 127 / 131 / 137: +0.47, +0.03, +0.56, +0.26 (`data/builder_bench_v17/`).
- Why: the version-17 campaign alone scored 0.3 to 1.2 below the v16 values on every seed even
  after a fourth stage, though card by card it agreed with them within noise. One campaign is
  one draw (about a point of spread on the benchmark); deck-wide offsets explain about a third
  of it, and centring decks does not help; pooling three campaigns beat every one of them.
  Each new campaign joins the pool.

### Earlier (6 Dec, SIM_VERSION 16)

- Played on main 524a618 (`SIM_VERSION` 16: the S3b + S4 batch, PR 69), same recipe, decks
  and frozen inputs, new game seeds 11 / 12 / 13 (`data/campaign_524a618/`): stage 1 every
  card 500 games, stage 2 the 5,424 picks 1,500 more, stage 3 every card 1,500 more, and both
  Thanos lists' lands. Exported to the app: 14,110 card rows and 34 land rows, all stamped 16.
- Builder benchmark against the version-15 values, both on version-16 code, six seeds:
  +0.08, +0.21, +0.58, -0.26, +0.43, +0.39 (mean +0.24; `data/builder_bench_v16/`). The new
  values agree with version 15 card by card within noise (per value z sd 0.98). PR 61's pooled
  own-value rule still leads the old per-row rule on all four seeds checked.

### Earlier (6 Dec, SIM_VERSION 15)

- Played on main b732666 (`SIM_VERSION` 15: the pilot adoption batch, PR 65), same recipe,
  decks and frozen inputs as the version-14 campaign (`data/campaign_b732666/`): stage 1
  every card 500 games, stage 2 the 6,699 picks 1,500 more, stage 3 every card 1,500 more,
  and both Thanos lists' lands. Exported to the app: 14,110 card rows and 34 land rows, all
  stamped 15.
- Builder benchmark against the version-14 values, both on version-15 code, four seeds
  (0 / 41 / 43 / 47): +0.41, +0.09, +0.10, +0.48 (`data/builder_bench_v15/`). The same game
  seeds as the version-14 campaign, so most values barely move (per value z sd 0.23); the
  cards the new bot rules play differently move, most of all The Ten Rings in Bard, King of
  Dale (-9.5 to -1.7, `DRAW_ENGINE_DECK`).

### Earlier (5-6 Dec, SIM_VERSION 14)

- Played on main 85cb126 (`SIM_VERSION` 14: the rules batch plus the adopted bot rules
  `CMDR_LETHAL` and `RACE_HOLD`), on GitHub runners from inputs frozen in the repo with
  checksums (`data/campaign_85cb126/`): the same 22 decks. Stage 1 every legal nonland card,
  500 games; stage 2 the 6,868 cards `tools/stage2_pick.py` picked, 1,500 more; stage 3 every
  card again, 1,500 more. Every value rests on at least 2,000 games, the picks on 3,500. Both
  Thanos lists' lands against a basic, 24,000 games each.
- Exported to the app (14,110 card rows and 34 land rows, all stamped 14). Builder
  benchmark (44 decks, 1,000 games, version-14 code), four seeds, against the version-12
  values: +1.89, +2.04, +2.44, +1.64 points (`data/builder_bench_v14/`).
- Learned on the way: stages 1 and 2 alone scored 0.3 to 0.5 points *below* the version-12
  values on every seed, though the two agreed card by card within noise, and the two pooled
  scored about a point above either. The values were limited by games per card, not by the
  engine change; judge a value set on several benchmark seeds.

### Earlier (5 Dec, SIM_VERSION 12)


- Played on the final rules batch (main c3e1684, `SIM_VERSION` 12), on GitHub runners from
  inputs frozen in the repo with checksums (`data/campaign_c3e1684/`): 22 decks (the owner's
  two lists, the eight league stand-ins, the twelve peer decks). Stage 1: every legal nonland
  card, 500 paired games - 14,110 values. Stage 2: 4,972 picked values (rules fixed
  beforehand in `tools/stage2_pick.py`), 1,500 more games each on fresh seeds. Folders:
  `values_by_commander/` (generated).
- Exported to the app (`data/sim_card_values_default.tsv`, 14,110 rows stamped 12). The
  builder benchmark (44 decks, 1,000 games, on the version-12 code): 25.29% with the old
  version-8 values (stale fallback), 35.61% with stage 1 alone, **37.74%** with the export.
- Earlier campaigns, kept as research data: `data/campaign_6a0cd97/` (4 Dec, rules of
  6a0cd97, stopped in stage 2) and `data/campaign_e1ce5a3/` (5 Dec, `SIM_VERSION` 10,
  stage 1 only, a screening pass before the rules batch finished).
- Not done on these values yet: the owner's confirmed swaps re-checked, Drake's build (A7),
  the S6 gate (B1) and the `OWN_SE_MAX` question.
- What stage 1 already shows: table and peer-field values agree (true-score correlation
  0.83), single-deck values at 500 games are mostly noise (the averages over many decks are
  the reliable part), and a deck that rarely wins compresses every card toward 0.
- Then: card groups that gain value together across most decks (`tools/group_nominate.py`
  nominates, `examples/group_measure` tests 2x2 in every legal deck).

## What the app uses

From the repo folder, `git pull` then `cargo run --release --bin msh-deckbuilder`:
- the simulator and bots above (in the code);
- `data/peer_field.txt` (twelve tuned field decks, re-tuned 29 Nov);
- `data/sim_card_values_default.tsv`: card values at SIM_VERSION 21 (11 Dec, pooled over the version 15, 16, 17, 18 and 21 campaigns): every legal
  card in each of the 22 campaign decks, one row per card and deck, labelled with the
  commander, and the land-against-a-basic rows of both Thanos lists. When the code's version
  moves on, a card keeps its newest older value and the app says so.
- `league_data/table.json`: the stand-ins for Drake, Will and JD. Will and Drake rebuilt 11 Dec at real strength (assumptions and calibration: `research/standins_will_drake_2026-12-11.md`); JD from earlier sessions. Their
  real lists will never be available (owner, 3 Dec), so the stand-ins are permanent. Javi's
  stand-in rebuilt on 3 Dec from the owner's description (Super-Skrull, an Elf deck with white
  removal; black-green-white, his seven known trade picks, `examples/build_standin`); low
  confidence. John's likewise (4 Dec): Simic, Elrond, Moon-Reader with The Prismatic Piper adding
  green (Elrond is mono-blue), his known picks in those colours, no archetype forced; low
  confidence. Neither is at the owner's next table, so no table number changes.

Builder and optimiser (2 Dec): card values are read per deck (the commander's own precise
measurements lead); auto-build keeps two minimums (5 locks, 4 ramp); the optimiser's
sequential halving is measured and left off (same results, slower); the 5-minute refine
plays each nominated card against its 3 weakest possible cuts and keeps the best. Lands
have measured values too (over a basic; all 17 pool lands at or above one).

Not in the app: the research results in this folder, and the tested list files.

## Measured win rates (simulated, Session 5 list, current code)

About 74-77% against the owner's table stand-ins and 34-38% against the peer field
(10,000-16,000 games). These are simulator figures against stand-ins, not predictions.
