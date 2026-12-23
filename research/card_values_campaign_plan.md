# Next card-value campaign: plan (pre-registered 23 Dec 2026, before any game of it)

The shipped card values were measured on SIM 22, plus a planeswalker top-up on SIM 30. Since then
the opponents' decks were rebuilt, 48 cards were fixed to do what they say, and most cards choose
their targets earlier. The SIM 32 campaign (campaign_a043502, PR 171) made better decks for the
general panel (+0.41 ± 0.08 over 12 seeds) but a worse Thanos draft (-0.53 ± 0.09, paired), so it
never shipped. This plan aims at that failure.

**Start** only when the rebuilt opponent decks are on main. The code is main at that point. Before
starting, add rows to `research/data/effect_changes.tsv` for any fix merged after SIM 70 (70 itself
adds none: for bots it only makes Burglar's Plot respect protection and lets Speedball move it onto
more permanents). Copy this plan to the campaign's README, and note there anything that changed.
Nothing below changes after the first game.

## What is different this time
1. **Fixed cards start afresh.** `research/data/effect_changes.tsv` lists 48 cards that did nothing,
   less, more or something else before a fix. `export_values.py --changes` leaves out their values
   from before it. The old `--zmax 3` rule can't do this: with errors of 0.4 a card that gained a
   full point still counts as unchanged, and its old value drags the new one down. They also get
   stage 2 games in every deck that can play them.
2. **Most of the extra games go to Brom's deck and pool.** Every nonland card of his list and pool
   (107 at SIM 32) gets 16,000 games there, and those near the cut line 32,000 more.
3. **Cards the draft really swaps are measured.** Last time Super Villain Lockup replaced Ghalta the
   Unstoppable. Lockup got in through its role, not its value rank, so the rank-based top-up never
   gave it games. Stage 4 now always includes the cards on which main's draft, the new draft and
   the tested list differ.
4. **There is a pre-registered fallback** if only the Thanos draft fails (below).

## Stages
`campaign.yml` on a work branch, at most 6 jobs at once. Baseline `--typical 5 --typical-seed 3`
(a new draw, so its own baseline group). Inputs:
`research/tools/campaign/mk_inputs.py <campaign dir> 3 [<owner deck file>]`.

| stage | decks | cards | games | seed |
|---|---|---|---|---|
| 1 | all | every legal card | 500 | 100 |
| 2 | all | `stage2_pick.py s1 picks2 --also research/data/effect_changes.tsv` | 1,500 | 101 |
| 3 | owner_Thanos_75 | `owner_pick.py pool` | 16,000 | 102 |
| 4 | owner_Thanos_75 | `owner_pick.py contenders ... --also <differing cards>`, on an export of stages 1-3 | 32,000 | 103 |

The differing cards are those in one but not all of: main's draft, the stage 1-3 export's draft, and
the tested list (`builder_gate` prints both differences). Its games for that use seed 1300, and
their win rates decide nothing.

About 7 hours of runner time in all, estimated from a 1,000-game local run of the measuring tool
(about 2.4 s per card on 4 cores).

## Export
    export_values.py --commit <new> --sim <SIM> --changes research/data/effect_changes.tsv
        --pool a043502,ec72db5,07f4923,a61a571,bd64a7a,78a86f0,524a618,b732666
        --align 1 --redo-pool 3 --alias owner_Thanos_75=owner_Thanos_S6
        --center <new> --group ec72db5+07f4923

All stages, one export, called **N**. The SIM 32 rows join the pool: they were a sound measurement,
and only the draft they led to failed. The fallback **F** is N with the owner_Thanos_75 rows of
main's file in place of N's.

## Tests, decided now
- **Bench** (general): `builder_bench` 1,000 games, all commanders, values file against main's,
  paired; the seed is the unit.
- **Thanos gate**: `builder_gate` 6,000 games on Brom's pool against his tested list, **paired**
  (values file minus main's, same seed). It passes if both drafts are the same deck, or if the mean
  over the seeds has mean + 2 se >= 0 and mean - 1.645 se >= -0.25.

1. N: bench seeds 1001-1008, gate seeds 1301-1306. Ships if the bench gain has z >= 2.24 (two
   chances, Bonferroni) and the gate passes.
2. F, only if N passes the bench and fails the gate: bench seeds 1009-1016, gate seeds 1307-1312,
   same bars.
3. Neither passes: main keeps its values, and the result is written up as it is. No third export.

Either one also needs the independent review, with the reviewer's own fresh seeds (bench from 1017,
gate from 1313); those are the headline numbers.

## What to expect
At a seed-to-seed spread of 0.4 the 8 bench seeds find a gain of about 0.45 four times in five.
After stage 4 a contender's error in Brom's deck is about 0.09 from the new games alone, so two
cards 0.3 apart can be told apart; closer ones can't, and swapping them costs little.
