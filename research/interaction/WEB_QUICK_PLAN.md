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
