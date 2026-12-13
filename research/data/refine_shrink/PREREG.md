# Refine cut ranking and filler floor: pre-registration (13 Dec 2026, SIM 29, main 7812e6f)

Written before any benchmark seed below was played.

## Why

Thanos 75 gate after PR 146: auto-build + refine vs the hand list -0.47 / -0.03 / -0.67
(seeds 1006-1008), mean -0.39, per-seed spread about ±0.4. M5 (target -0.5) is met on
the point estimate, not beyond its CI. Gap analysis (`/mnt/project-files/thanos_gap/`):

1. Refine's swap search (`lab::explore_with`) makes room from the cards with the lowest
   stage-A worth (each card replaced by the best bench spell, 1,500 games, about ±0.6
   pts). With 2 cut slots one noisy low reading decides which cuts are tried at all.
2. Artifist Acumen (+0.55 ± 0.15) and Panther Pounce (+0.57 ± 0.16) are filler for Thanos
   (no job, value − se below level + 0.23 = 0.53), so they never reach the pool though
   their point estimates clear the floor.

## Candidates (builder variant bits)

- **4096, shrunk cut ranking.** Each stage-A worth combined with what the card values
  predict for the same swap (value of the card − value of its replacement, `lab::value_prior`),
  weighted by inverse variance; the prior's error is both values' se plus
  `VALUE_PRIOR_TAU` 0.5 pts. Cut ranking only; what is measured and accepted is unchanged.
  Basis for the prior (`fit_prior.py`, `swaps.tsv`): on 42 single swaps of the Thanos 75
  list (6,000 paired games each, SIM 28) value differences predict the swap gain with
  correlation 0.78 (pod) / 0.64 (field), slope 1.7 / 2.3, residual variance beyond noise
  0.01 / 0.28 pts². Slope is set to 1 (conservative: the prior pulls less than the fit
  says) and tau to 0.5. In-sample for Thanos (its values came from Thanos campaigns), so
  the bench is the test.
- **8192, filler floor on the point estimate.** A no-job card stays in a cohesive build's
  pool when its measured value (not value − se) clears level + 0.23.

## Measurements

- 4096: `builder_bench` with `BENCH_REFINE=3 BENCH_POOLS=1` (every build of the 22
  commanders, one realistic pool each, goes through the app's refine stage with a
  3-minute budget, variant on during it), 1,000 games, `BENCH_SEED` 685-692 (8 seeds), on
  GitHub runners (`.github/workflows/bench.yml`, run `refine_shrink`).
- 8192: plain `builder_bench`, 1,000 games, `BENCH_SEED` 693-700 (8 seeds), same run.
- Thanos gate: `builder_gate` on data/* + research/s6_setup/* (Brom's pool), Dec 17 list,
  6,000 games, `--refine`, `OPT_BUDGET_MIN=10`, `REFINE_VARIANTS=4096,8192` (paired with
  the standard refine arm 9999 on the same games), `GATE_SEEDS=1010,1011,1012` (one
  build and refine per arm, judged on each seed: the refine stage plays fixed seeds).
  Seed 1009 is exploratory (first look at whether 4096 changes Thanos's cuts) and is not
  counted.

## Decision rule

Two candidates: Bonferroni, one-sided alpha 0.025 / 2, so z >= 2.24.

- Primary statistic per candidate: mean over the 8 seeds of the panel's mean paired
  difference, with se = sd across seeds / sqrt(8).
- Adopt a candidate (make it the default, keep the bit as the off switch) only if
  z >= 2.24 AND its Thanos gate arm is not worse than the 9999 arm beyond CI (mean over
  the 3 gate seeds of (arm − 9999) > −2 se).
- Otherwise report as not shipped, with the numbers. A candidate whose bench changes no
  deck (or almost none) is reported as "no effect", not as a loss.
- The reviewer's fresh seeds are the headline for the PR (methodology ship rule).
