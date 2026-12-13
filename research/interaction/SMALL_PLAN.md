# Pre-registration: the small Deep-optimise plan (phones, low-memory devices), 13 Dec 2026

Question: how much does the small plan gain over the app's refined auto-build, on held-out
opponents? The web app quotes no number for it until this run is read.

- Small plan: 1 round, 240 variants x 200 games per variant, confirm 6,000 fresh games at z >= 2
  (kappa 2, bench 36, swaps 6), i.e. about 1/5.5 of the full plan's games (2 rounds of 480 x 300).
- Start: the app's auto-build plus refine, with the app's 10-minute refine budget (`IX_REFINE=app
  IX_REFINE_BUDGET=1`; the 1,800 s watchdog stays as a backstop and capped cells are reported).
- Panel: the 7 commanders of CONFIRM_PLAN.md (Tatyova, The Sentry, Storm, Black Widow,
  Thor Odinson, King T'Challa, Captain Marvel), realistic pools.
- Seeds: bench seeds 851, 853, ..., 865 (k = 8; ledger). Search seed s*1000+1, judging seed s+10000,
  6,000 games per held-out set. Engine: main at the branch's base (SIM 29).
- Primary metric (as CONFIRM_PLAN.md): per seed, mean over the 7 commanders of (optimised - start),
  each cell the mean of the held-out peer half and the built-in test gauntlet. Report mean, SE over
  seeds, t 95% CI, one-sided 95% LB (summarize.py), and how many cells kept nothing.
- Decision: the UI may quote the small plan's gain only if the 95% CI excludes 0, and then quotes
  the mean rounded down to the nearest 0.5. Otherwise it says "smaller and less certain gain".

## Result (13 Dec 2026)

r4_small_plan: all 56 cells finished (run 49085162906, binary at the branch's base, SIM 30), no refine
hit its cap (the 10-minute budget held), 38 of 56 cells kept nothing. Per seed: 851 +0.49, 853 +1.57,
855 +1.73, 857 +0.48, 859 +1.08, 861 +0.96, 863 +1.57, 865 +0.49.
**Small plan over the app's budgeted refine: +1.05 ± 0.19 (k = 8), 95% CI [+0.61, +1.49], one-sided
LB +0.69.** On the search opponents: +1.06. The CI excludes 0, so per the rule above the UI may quote
it, rounded down to the nearest 0.5: "about +1 win-rate point".

Reviewer (PR 154, seeds 867-873 odd, run 49114318005, SIM 30): +0.94 ± 0.45 (k = 4; per seed +2.22,
+0.17, +0.80, +0.56). **Pooled over 12 seeds: +1.01 ± 0.18, 95% CI [+0.61, +1.41]**: "about +1" stands.
Optimiser time per cell on 4-vCPU runners: 9-28 min, median 18 (native, with judging-free plan only).
