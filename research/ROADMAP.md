# Roadmap to completion

What "done" means, what is left, in which order, and the rules that keep the pieces
consistent. Current state: `STATE.md`. Dated evidence: `FINDINGS.md`.

## Done means

1. Both Thanos lists are the best the owner's pool allows, confirmed by paired win rate on
   the current simulator. **Done** (1 Dec).
2. A shopping list of trade-pool, shop and skill-tree cards, each confirmed on two sets of
   games against a blank-card baseline, on the current simulator. **Done** (job 15 and fresh-seed
   confirmation, 1 Dec); re-scan when a trade round opens.
3. The app ships card values measured with the same code it runs. **Done** (v8, 1 Dec; v9 after phase 2).
4. Every known rules error affecting the owner's decks, table, field or targets is fixed or
   listed with what it would take. **Done for what was found**; a few listed leftovers.
5. The bots' general play is checked by paired win rate, and every adopted rule is
   recorded with its numbers. **Done**; the deck-specific leftovers are phase 2.
6. Tests pass, CI is green, docs agree with the code. **Done** (3 Dec).
7. The simulator is checked against real results. **Needs the owner** (phase 3).

## Rules that keep it consistent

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
- STATE.md and TRADE_TARGETS.md are current as of 3 Dec. Re-do when a trade round opens
  or the owner sends the pod's lists.
