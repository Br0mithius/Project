# Roadmap to completion

What "done" means, what is left, in which order, and the rules that keep the pieces
consistent. Current state: `STATE.md`. Dated evidence: `FINDINGS.md`.

## Done means

1. Both Thanos lists are the best the owner's pool allows, confirmed by paired win rate on
   the current simulator. **Done** (1 Dec).
2. A shopping list of trade-pool, shop and skill-tree cards, each confirmed on two sets of
   games against a blank-card baseline, on the current simulator. **Done** (job 15 and fresh-seed
   confirmation, 1 Dec); re-scan when a trade round opens.
3. The app ships card values measured with the same code it runs. **Done** (v22, 12 Dec: 75-card singleton campaign `data/campaign_ec72db5/` with the typical-card baseline, pooled with the earlier campaigns, aligned and centred per deck; +1.99 ± 0.14 on 8 held-out benchmark seeds, Thanos gate not worse).
   **Open again** (23 Dec): the shipped values are from SIM 30 and older and the code is at SIM 69; the
   SIM 32 campaign failed the Thanos gate and was not shipped.
4. Every known rules error affecting the owner's decks, table, field or targets is fixed or
   listed with what it would take. **Done for what was found**; a few listed leftovers.
5. The bots' general play is checked by paired win rate, and every adopted rule is
   recorded with its numbers. **Done**; the deck-specific leftovers are phase 2.
6. Tests pass, CI is green, docs agree with the code. **Done** (3 Dec; re-checked 23 Dec at SIM 69).
7. The simulator is checked against real results. **Needs the owner** (phase 3): 8 games logged,
   all at 60 cards; Session 6, the first at 75, has not been played.
8. Speed: the engine keeps its pace between versions. **Done** (23 Dec): the 20% lost between SIM 38
   and 69 is won back (PR 237), and the CI speed gate now also watches for slow drift.

## The owner's standing decisions

- League rules as the owner plays them: 26-land cap; Dependable Quinjet allowed;
  Propaganda and Chromatic Lantern unavailable; the Prismatic Piper may join a mono-colour
  commander.
- No per-decision bot reviews as a method (29 Nov); everything is judged by paired win
  rate. (The 3 Dec per-card review used the self-review once, at the owner's request.)
- The opponents' real lists will never be available (3 Dec): the table stays on stand-ins.
- Nothing is pushed to Mana Mixer from here (no write access); deck changes go to the owner.
- Never re-run what was measured (3 Dec): every result is kept with what is needed to
  check or reuse it (below).

## How data is kept (3 Dec onward)

- **One results table**, `research/data/results.tsv` plus one part per campaign
  (`campaign_<commit>/results.tsv`, listed in `results_index.txt`), append-only, written by
  `research/tools/results.py`: one row per measurement with date, commit, simulator
  version, kind (card value, swap, bot rule, land, card group), commander, deck, what was
  tested and against what, games, seed, opponents, value +- se (table and peer split).
  The commit is the exact key: `SIM_VERSION` moves only at the end of a batch.
- **Generated views, never edited by hand**: per-commander folders and the card summary
  (`results.py view commanders`), bot-rule verdicts (`results.py view flags`), and the
  index of raw files `research/data/MANIFEST.tsv` (`research/tools/manifest.py`).
- **Raw outputs are kept** in `research/data/` (compressed when large) and indexed.
- **Frozen binaries**: every measurement round runs from copies of the tools built at one
  commit, so editing code while it runs can't mix simulators.
- **Settle, then measure**: a long campaign starts only when every known rules and bot
  finding is decided and committed and `SIM_VERSION` is bumped, so nothing is invalidated
  by a fix found later in the same audit.
- **Collect once for every use**: a campaign also records what a later question needs from
  the same games (which cards were in play together, for card groups).

## Rules that keep it consistent

How numbers are measured and reported: `METHODOLOGY.md` (12 Dec 2026); current numbers:
`python3 research/tools/scoreboard.py`.

- **Values follow the code.** Any change to how cards play or how bots decide makes the
  shipped values stale. So bot changes go in batches, and each batch ends with one
  re-measurement and a SIM_VERSION bump. No bot changes while values are being measured.
- **Two sets of games before anything is recommended**, with the second on fresh seeds.
  Trade tests carry a blank Plains as baseline, so "better than the cut card" and "better
  than nothing" can be told apart.
- **Bot rules: one seat, then every seat.** A rule is adopted only if it holds both ways and
  hurts no deck it can touch; rules about the commander are conditioned on what it is.
- **Ratings are judged like rules.** A rating that describes a card better is still only
  kept if it does not cost win rate (Beorn's Hospitality, 1 Dec).
- **Numbers in the docs carry their date and simulator.** Superseded numbers are marked,
  not deleted.

## Phase 1: make the data current (tonight)

| Step | Where | Status |
|---|---|---|
| Card values v8: league decks, Thanos host, both pools | cloud machine | done |
| Ship v8 (SIM_VERSION 8), tests, push | cloud | done |
| Job 15: every trade-pool rare/mythic, screened commons, shop and skill tree, both lists, Plains baseline | owner's PC | done |
| Confirm job 15's new names on fresh seeds; rewrite the top of TRADE_TARGETS.md | cloud | done |
| Job 16: 661 unowned cards in the Session 6 list | owner's PC | done (none obtainable now) |

## Phase 2: one batch of deck-specific bot work - done, nothing adopted

Judged one seat on the owner's PC (job 17, 1 Dec): no candidate helped both owner lists,
so the defaults stand and the v8 values stay current (no v9). Results in `pub mod exp`.
Candidates tested:
- Finale of Revelation's X: draw-first takes it at X = 1; some X sizes are never offered.
- Flat "dig" ratings (Thor, God of Thunder's enters trigger; Riddles-style depth).
- Amounts from a sacrificed creature's power (Tom, Bert, and William; Bolg).
- The planner always pays kicker or overload when it can; weigh both.
- Thanos's power-up before combat when it clears blockers for attackers (logs show it
  after combat).

## Data quality (1 Dec, in progress)

How measurements are collected, combined and read, so simulated numbers track real ones.
- Card values combined per deck, not pooled: 29 of 131 multi-deck cards vary strongly by
  deck. Deck-aware values (variant 512) pass both Thanos gates; benchmark is PC job 24.
- No hand-set minimums (variant 256): one Thanos pool lost 5.4 on the benchmark; minimums stay.
- Sequential halving in the optimiser (MSH_HALVING): same result in three runs, slower; stays opt-in.
- The refine tries 3 cuts per nominated card: better or equal on two known-answer tests,
  gates unchanged; adopted (2 Dec).
- Game log for a card-interaction model (MSH_GAMELOG): collect on the PC, then fit.
- Next: a second copy's worth (diminishing returns: the builder plays two Rage into the
  Valley where the tested list has one), a measured basic-land colour choice (Plains vs
  Swamp, +0.8 in the owner's list), and a control-variate test on paired data.
- Needs the owner: real results by pod (calibration) and the pod's current lists.

## Phase 3: check against reality (needs the owner)

- Current lists of Drake, Will and JD: not obtainable (owner, 3 Dec). The table stays on
  stand-ins (`league_data/table.json`, the scout tool); weigh table-only gains accordingly.
- The owner's real win/loss record by pod: compare with the simulated rates.
- When a trade round opens: re-scan the pool, re-test anything new, pick by VP.

## Phase 4: cohesion of the app and docs - done (3 Dec)

- Dead experiment flags retired from `pub mod exp` (results kept in its comment block); no
  compiler warnings (`cargo check --all-targets`, 3 Dec).
- README "How the advice works" covers the win-rate card values, the bot rules and the
  audits, and points to research/.
- research/audit/README.md up to date (both card rounds fixed, the partial patch marked
  obsolete, the 3 Dec self-review added).
- Windows zip (`dist/`) rebuilt on 3 Dec with the pooled card values of that day.
- Builder check on the final values: done (1 Dec). Auto-build matches both tested lists
  within 0.2 after two builder fixes, benchmark no worse on two seeds.
- The app's refine recovers planted known-answer swaps in both lists (2 Dec).
- STATE.md is current as of 23 Dec, TRADE_TARGETS.md as of 14 Dec. Re-do when a trade round opens
  or the owner sends the pod's lists.

## Current work (3 Dec onward)

### Other decks' audit (`audit/other_decks_audit.md`)

Every league stand-in played as the audited seat (per-card reports over 4,000 games, 20
full logs each, read by four readers, every claim re-checked against log and rules
text), and the CLI run as eight other players (their deck plus 90 random league cards as a
pool). Protected while it runs: shipped values, peer field, table, the owner's tested
lists, earlier research data. Findings: rules errors fixed with tests; bot candidates
behind `exp` flags, judged one seat (two seeds) and every seat (`policy_ab`, 8,000 paired
games), on every deck that holds the card and both Thanos lists where they apply; app
bugs fixed directly if they don't change games, builder changes judged on the benchmark
and both Thanos gates. The batch ends with tests, the probe snapshot, `SIM_VERSION` 9,
card values re-measured and the owner's confirmed swaps re-checked on fresh games.

### Card values by commander (after the batch, on `SIM_VERSION` 9)

(5 Dec: the rules cross-check, `audit/forge_crossref.md`, merged and moved the code to
`SIM_VERSION` 10. 9 stays the label of this campaign's values, measured on the 6a0cd97
rules: exported with `--sim 9` they are kept but don't count as current in the app. Values
for the app need re-measuring on the merged code.)

- 21 decks: the owner's Session 5 list, the eight league stand-ins, the twelve peer-field
  decks. Every nonland league card legal in a deck's identity, played in that deck in place
  of its spell nearest 3 mana (`measure_all --host`), same opponents for all.
- Two stages, chosen by the data, not by a guess of which cards matter: every card on 500
  paired games (about +-0.5); then more games where the screen says they are needed -
  cards whose value differs between decks (the deck-dependence asked for), cards near the
  top of a deck, and any deviation from a card's average at |z| >= 3 (confirmed on fresh
  games before it is reported).
- Output (generated from the results table): one folder per commander with every card's
  value there, and a summary with each card's average over commanders (random-effects
  mean, spread between decks) and its deviation in each deck. Rows the app can read, so
  deck-aware values improve auto-build for every commander.

- Bot rules adopted during the campaign (its binary stays on the 6a0cd97 rules): a rule that
  touches only cards in no measured deck or opponent changes nothing else, and those cards
  are re-measured in every deck on the new code before the values ship (ANIMATE_ATTACHED:
  Iron Man Armor). A rule that touches opponents' cards (COPY_LEGEND: Extravagant
  Replication, in three peer decks) is adopted in the code at once, but the campaign binary
  keeps the old rule to the end, so all its values share one simulator; the cards it touches
  are re-measured on the new code, and the shift it gives those three opponents (+1 to +4
  points) is noted with the values.

- Export (after stage 2 and r1): `tools/export_values.py --commit 6a0cd97 --sim 9` writes
  `data/sim_card_values_default.tsv` (one row per card and deck, labelled with the commander),
  with the SIM_VERSION bump to 9. Then check on the builder benchmark whether a commander's
  own rows should lead at the campaign's precision (+-0.7 to 1.4; `OWN_SE_MAX` is 0.6, set on
  1 Dec when only some decks had rows): the current rule against shrinking every deck's own
  value toward the cross-deck mean by its se. Then the owner's confirmed swaps, Drake's build
  (A7) and the S6 gate (B1) on the new values.

(5 Dec, later: done on the final rules batch instead. `data/campaign_c3e1684/`, main c3e1684,
`SIM_VERSION` 12, 22 decks with both owner lists, both stages, exported with `--sim 12`;
builder benchmark 25.29% -> 37.74%. Open from the list above: `OWN_SE_MAX` at the
campaign's precision, the owner's confirmed swaps, A7 and B1 on the new values, and the
land values.)

### Cards that gain value together (same simulator)

- Candidates from data, not guesses: pairs that are in play together in games of the
  campaign above and win more than their parts suggest, the rules-text synergy reader, and
  the campaign's deck-dependent cards (a card worth much more with one commander usually
  has a partner card in that deck).
- Measured with `package_synergy --with` (2x2 on the same games) in every deck where both
  cards are legal. A group counts if its interaction is positive in at least two thirds of
  those decks and the pooled interaction is 3 standard errors above zero, then confirmed
  on fresh games. Rows go in the results table (kind `group`).

## Pilot status (13 Dec, SIM 30)

Since (15 Dec): SAC_HOLD, ETB_PAYABLE and LETHAL_KW adopted (bits 72-74, SIM 35-37), from
Brom's Play tab games; FLICKER_KEEP (bit 75) measured slightly worse and ships off. Details
in FINDINGS (15 Dec).

17 Dec, SIM 38: `pilot_vs_ref_pts` = **+0.30 ± 0.04** (REF now bits 64-68 and 72-74; seeds
99800-99807, 8 of 8 positive, 95% CI +0.20..+0.40; reviewer +0.26 ± 0.04 on 99820-99827). By deck:
Thanos 75 +1.03, Will +0.27, JD +0.26, Spencer +0.15, Drake +0.14, Andrew -0.07. It fell from
+1.23 mainly because SIM 32 took the planeswalkers out of the opponent decks, and PW_KEEP's gain
was almost all Drake's and JD's walkers (PW_KEEP alone now measures exactly 0; SIM 32 also rebuilt
those decks). The Thanos seat's gain rose (+0.8 to +1.0). A SIM 37
decision audit (bot_regret, 30 games each on Thanos 75, Will, Drake, JD; seeds 99760-99763)
found confirmed regret of about 5 points per 100 games, spread thin: targeting 1.1, copy choices
0.7, attacks 0.6, land choice 0.5, counter-or-not 0.4. A copy-ETB rule (bit 76) screened flat
and was dropped; so did a commander-counter rule (bit 76 again: a commander spell's threat at half
when deciding to counter it; Drake +0.11 ± 0.06, others 0). Thanos's removal targeting, the
biggest share of his regret, was checked without selection: on 262 targeting points from 135
games (every candidate played out 40 times), the bot's target beats a random one by 1.3 points of
win rate per decision, and a scorer fitted to the play-outs (conditional logit on 23 features,
leave-one-game-out) gains nothing (-0.4 ± 0.8). The audit's big targeting gaps are single board
states, not a value error. Scoreboard live rows re-recorded on SIM 38: rules exact 99.84%, speed 7,392
games/min/core (cloud container, 4 cores).

Release metric (METHODOLOGY 1a): `pilot_vs_ref_pts` = **+1.23 ± 0.03** win-rate points for one
seat (95% CI +1.16..+1.31, seeds 99611-99618, 8 of 8 positive), up from +0.36 at SIM 28.
By deck: Drake +3.4, JD +2.4, Thanos 75 +0.9, Will +0.6, Andrew and Spencer 0. It counts only
bit-gated rules adopted since SIM 22: WIN_REFIT, CMDR_BLOCK, COPY_AURA_HOST, CHUMP_OPEN and
PW_KEEP (bits 64-68).

What has been measured, and the headroom left (details in FINDINGS, 12-13 Dec):

| Area | How measured | Headroom left |
|---|---|---|
| Single decisions (targets, attacks, planeswalker abilities, other choices, timing, responses) | `bot_regret` audit, 450 games on 9 decks (99401-99409) | no type stands out after PW_KEEP (largest 0.4 per 100 games among confirmed points; a ranking, not a bound: the 2-SE filter biases sums up and GAP=5 samples only part of the decisions); the follow-up BURN_REACH rule was flat |
| Mulligans (keep or ship) | `bot_regret KINDS=mulligan`, 2,476 questions on 9 decks (99601-99610) | none found; the bot's answer is never behind in a pooled class. Bottom choices not covered |
| Commander timing | cast-first and cast-later probes (99541) | none on these axes: both lose (cast-first 0 to -2.8: T75 -2.0, Drake -2.8, JD -1.4, Will -1.1, Andrew -0.25, Spencer 0; one round later 0 to -1.1) |
| Racing and holding back | RACE_HOLD (adopted 6 Dec; off costs ~0.7) | not re-probed at 75 |
| Threat focus across turns | archenemy focus, set to match real results (1.3) | a calibration parameter, not tuned for strength |
| Lookahead / search | play-out cost | 100-1,000x over the speed floor; offline or hero-advise only |

Next: no new pilot experiments until real Dec 17 games give out-of-sample calibration data, or
another thread finds a bot error. The tools for the next round are in place (`bot_regret`,
`KINDS=mulligan`, `policy_ab`, the release metric).
