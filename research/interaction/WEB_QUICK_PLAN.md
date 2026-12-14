# Pre-registration: web Optimise at the web budget, gain vs time (13 Dec 2026)

Context: on the web the Optimise tab's quick and thorough optimisers ran on one worker with no
time budget (the worker's progress had none), about 1 hour for quick. Now (this branch) the
web budgets as a 4-core desktop (`lab::WEB_BUDGET_CORES`): quick 46,800 deck-games, thorough
312,000, and the games are split over the workers, giving the same deck as a 4-core desktop.
Question: what do quick and thorough gain at that budget, next to their time, so the app can
say what each button is worth and a phone user can choose between quick (~15 min on a phone)
and the small Deep plan (+1.0, ~8 min on a 4-worker browser, SMALL_PLAN.md)?

- Arms, from the same start: quick (`IX_APP=quick`, budget 46,800) and thorough (`IX_THOROUGH=1
  IX_THOROUGH_BUDGET=web`, 312,000; watchdog 3,600 s, capped cells reported). Each arm's deck
  counts only if its own final check holds at z >= 2 (as the app's report), else it is the start (0).
- Start: the app's auto-build plus budgeted refine (`IX_REFINE=app IX_REFINE_BUDGET=1`), as
  SMALL_PLAN.md, so the numbers sit next to the small plan's.
- Panel: the 7 commanders of CONFIRM_PLAN.md, realistic pools. Search on the table plus the even
  peer half (`IX_HOLDOUT=1`); judged on the odd peer half and the built-in test gauntlet.
- Seeds: bench seeds 875, 877, ..., 889 (k = 8; ledger). Judging seed s+10000, 6,000 games per set.
  Engine: this branch (SIM 31, no game change).
- Primary metric (summarize.py): per seed, mean over the 7 commanders of (arm - start) on the
  held-out sets (mean of the two). Report mean, SE over seeds, t 95% CI, one-sided 95% LB, cells
  that kept nothing, and each arm's optimiser seconds (median per cell, 4-vCPU runner).
- Decision: a button's label/hover may quote a gain only if its 95% CI excludes 0, rounded down to
  the nearest 0.5 ("about +N"); otherwise it says the gain is small and uncertain. The web labels
  quote times from the headless-browser runs (posing as a phone: 4 workers).
- Not decided by this run: whether phones default to the small Deep plan instead of quick. That
  is a UI choice for the coordinator/Brom; this run gives the gain per minute for it.

## Result (14 Dec 2026)

r5_web_quick: all 56 cells finished (run 49165945067, binary at abdb197 = PR 165's branch, SIM 31;
main moved to SIM 32 during the run, a deck-data change to Will/Drake and no planeswalkers in
opponent decks: a deviation, the numbers are for SIM 31's field). No refine or thorough hit its cap.

| arm (web budget) | held-out gain over refined start | 95% CI | LB | changed | optimiser time, 4-vCPU native |
|---|---|---|---|---|---|
| quick (46,800) | **+0.17 ± 0.07** | [+0.01, +0.34] | +0.04 | 4 of 56 | median 214 s, max 475 s |
| thorough (312,000) | **+1.47 ± 0.24** | [+0.91, +2.03] | +1.02 | 22 of 56 | median 1,196 s, max 2,130 s |

Per seed, quick: +0.37, +0.21, +0.43, 0, 0, 0, 0, +0.38; thorough: +1.11, +1.21, +1.88, +1.53,
+2.72, +0.49, +1.77, +1.06. Thorough beat quick on every seed (-1.30 ± 0.26). Search opponents
agree (quick +0.17, thorough +1.37).

Decision per the rule: both CIs exclude 0. Quick rounds down to 0, so its label says the gain is small
("under +0.5", reviewer PR 169); thorough quotes "about +1". On phones the small Deep plan is
shown first and highlighted (coordinator, 14 Dec); quick is labelled "mostly confirms the build". For comparison (other seeds, SMALL_PLAN.md) the small Deep
plan gave +1.01 ± 0.18 over the same kind of start in about 8 min in a 4-worker browser: on a phone,
the small Deep plan (or thorough, ~3x the time for ~+1.5) is the better use of time than quick, which
mostly confirms a refined build. 

Reviewer (PR 169, seeds 891-897 odd, run 49214656070 on SIM 32, 28 cells): quick +0.14 ± 0.08
(CI -0.11 to +0.39), thorough +1.34 ± 0.06 (CI +1.17 to +1.52). Pooled over 12 seeds: quick about
+0.16, thorough about +1.40. The labels hold ("under +0.5", "about +1").
