# Sequential final check in refine: pre-registration (13 Dec 2026, SIM 30, main 598276c)

Written before any seed below was played. Follows `../refine_shrink/RESULTS.md`: the
Thanos gap is held by refine's acceptance step (z >= 2 on one fixed batch of fresh games),
not by its candidates.

## Candidate: builder variant 32768

`optimize::optimize`'s final check today plays every contender path (2-4) on one batch of
fresh games, keeps the best, and the caller accepts it at z >= 2 **on the same games it was
chosen on**. Simulated with independent contenders, when none is really better it
accepts one 6.7% of the time with three contenders and 4.5% with two (nominal 2.3%); with
one real path and two null ones the null-path accepts are 2.9-4.1%, and lower when
contenders share games (correlation 0.5: all-null 5.8%) (reviewer's correction, 13 Dec;
the first draft of this file said 6.6% for the one-real-path case). A true 2-se gain is
accepted about 52% of the time.

Variant 32768: that batch only chooses the leading path. The leader is then confirmed alone
on fresh games by `lab::sequential_confirm`: up to 3 looks of the same size, pooled, accept
as soon as the pooled z >= 2.289 (Pocock, one-sided alpha 0.025 over 3 looks), drop after
a look whose pooled z < 0 (futility). Rejected: the deck is kept (no final gain reported).
Simulated (normal draws, `sequential_confirm_error_rates` test and the numbers below):
false accepts 2.5%; true gain of 1 / 2 / 3 se per look accepted 34% / 89% / 99.7%
(single look: 16% / 50% / 84%); 1.3-2.3 extra looks on average. Room for the looks is
reserved from the time budget, so under a budget the search gets fewer games.

## Measurements

1. **Bench, all commanders:** `builder_bench`, `BENCH_REFINE=3 BENCH_POOLS=1`, 1,000 games,
   variant 32768, `BENCH_SEED` 701-708 (8 seeds, each split in two halves by
   `BENCH_PART`), GitHub runners (run `refine_sequential`).
2. **Thanos gate (auto-build draft):** Brom's pool, Dec 17 list, 6,000 games, `--refine`,
   `OPT_BUDGET_MIN=10`, `REFINE_VARIANTS=32768`, `GATE_SEEDS=1013,1014,1015`.
3. **Planted known answer:** same, `GATE_START=planted_minus_quinjet_ninja.txt` (Dec 17
   list with Dependable Quinjet -> Infinite Coursework, Ninja of the Hand -> Vindictive
   Triumph; both are clear losses in the SIM 28 swap matrix), `GATE_SEEDS=1016,1017,1018`.
   Reported: gap of the planted deck (variant 0 row is the auto-build, not the planted
   deck, so the planted start's gap is read from the 9999 arm when refine keeps nothing),
   and of each refine arm: how much of the planted loss each rule recovers.
4. **Planted null:** `GATE_START` = the Dec 17 list itself, `GATE_SEEDS=1019,1020,1021`:
   any accepted change that measures worse than the list is a false accept that costs.

## Decision rule (one candidate, one-sided alpha 0.025)

Adopt 32768 as the default (bit kept as the off switch) only if all hold:
- (1) bench: 8-seed mean of the panel mean paired difference > 0 with z >= 2.0
  (se = sd across seeds / sqrt 8). If it changes almost no deck: "no effect".
- (2) Thanos gate: 32768 arm minus 9999 arm, mean over 1013-1015, not below -2 se.
- (4) null: the 32768 arm not worse than the list beyond CI (mean gap over 1019-1021 > -2 se).
- (3) planted recovery is reported either way (it is the power check, not a gate).
Otherwise not shipped, with the numbers. The reviewer's fresh seeds are the headline.
