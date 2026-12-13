# Card-interaction optimiser runs (`examples/interaction_lab.rs`, `.github/workflows/interaction.yml`)

- `r1_2026-12-12/`: exploration. Thanos (owner's pool) against the tested 75 list, and 10 panel
  commanders on realistic pools (bench seed 701), judged on gate seed 709 against the same
  opponents the search played. Kykar and Black Panther didn't finish: main's refine stage ran
  for hours on their pools (the job was cancelled).
- `r2c_2026-12-12/`: exploration. Fresh pools (743); the search plays the table and the even
  peer half, judging uses the odd half and the built-in test gauntlet (seed 751); kappa 0 vs 2
  and a cheap plan on three commanders; Will's and Drake's stand-in lists as references.
- `r3_confirm_2026-12-12/`: the first confirmation run, cancelled to free runners (partial, not used).
- `r3_confirm_b_2026-12-12/`: the restarted confirmation, **invalid**: SIM 23's delayed-exile
  panic killed the held-out judging in 17 of 40 cells, and the job still showed as passed (see
  research/interaction/CONFIRM_PLAN.md, Deviations). Kept as a record only.
- `r3_confirm_c_2026-12-12/`: the confirmation re-run on SIM 27 (all 56 cells, 0 crashes): the pre-registered metric +3.45 ± 0.28 over 8 seeds; the user headline is +1.8 ± 0.4 on refined starts (see research/interaction/CONFIRM_PLAN.md, Results).

Per-variant observation files (`*.obs.tsv`: commander, round, gain, se, cards out, cards in)
of the exploration runs are kept outside the repository (project files, interaction/); only
the confirmation's are committed.
