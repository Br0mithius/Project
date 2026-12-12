# Card-interaction optimiser runs (`examples/interaction_lab.rs`, `.github/workflows/interaction.yml`)

- `r1_2026-12-12/`: exploration. Thanos (owner's pool) against the tested 75 list, and 10 panel
  commanders on realistic pools (bench seed 701), judged on gate seed 709 against the same
  opponents the search played. Kykar and Black Panther didn't finish: main's refine stage ran
  for hours on their pools (the job was cancelled).
- `r2c_2026-12-12/`: exploration. Fresh pools (743); the search plays the table and the even
  peer half, judging uses the odd half and the built-in test gauntlet (seed 751); kappa 0 vs 2
  and a cheap plan on three commanders; Will's and Drake's stand-in lists as references.
- `r3_confirm_2026-12-12/`: the pre-registered confirmation (research/interaction/CONFIRM_PLAN.md).

Per-variant observation files (`*.obs.tsv`: commander, round, gain, se, cards out, cards in)
of the exploration runs are kept outside the repository (project files, interaction/); only
the confirmation's are committed.
