# Where everything stands (4 Dec 2026, evening)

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

## Card values by commander (campaign, running)

- Stage 1 done (4 Dec 18:33): 22 decks (the owner's two lists, the eight league stand-ins,
  the twelve peer decks), every legal nonland card, 500 paired games each - 14,127 values,
  table and peer field kept apart. Preview folders: `values_by_commander/` (generated).
- Stage 2 running: 5,685 picked values (rules fixed beforehand in `tools/stage2_pick.py`),
  1,500 more games each on fresh seeds; then Iron Man Armor and Extravagant Replication are
  re-measured on the adopted rules (stage r1), the folders regenerated, and the values
  exported to the app as SIM_VERSION 9. (5 Dec: the code is now at SIM_VERSION 10 after the
  rules cross-check merge, so values stamped 9 are kept as research data but don't count as
  current in the app; current values need re-measuring on the merged code.)
- What stage 1 already shows: table and peer-field values agree (true-score correlation
  0.83), single-deck values at 500 games are mostly noise (the averages over many decks are
  the reliable part), and a deck that rarely wins compresses every card toward 0.
- Then: card groups that gain value together across most decks (`tools/group_nominate.py`
  nominates, `examples/group_measure` tests 2x2 in every legal deck).

## What the app uses

From the repo folder, `git pull` then `cargo run --release --bin msh-deckbuilder`:
- the simulator and bots above (in the code);
- `data/peer_field.txt` (twelve tuned field decks, re-tuned 29 Nov);
- `data/sim_card_values_default.tsv`: card values at SIM_VERSION 8 (1 Dec). The code is at
  SIM_VERSION 13 since the rules cross-check merged on 5 Dec (10), its open items
  followed (11 and 12, `audit/forge_crossref.md`) and stats stopped wrapping (13), so
  these rows are stale: since 5 Dec the app uses a card's newest older value when it has no
  current one and says so (before that they did not count at all, which halved the builder
  benchmark); they are being re-measured (`research/data/campaign_e1ce5a3/`). They were measured on the 1 Dec code: the league decks, the table, every card the Thanos host can play, and
  both lists with their pools.
- `league_data/table.json`: the stand-ins for Drake, Will and JD (from earlier sessions). Their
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
