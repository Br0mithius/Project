# Swap race against today's Deep optimise: the plan, written before the run (24 Dec 2026)

**Question.** Does `race::optimize` (one-card swaps, games going to the cards still in contention)
build a stronger deck than `interact::optimize` (two rounds, as Deep optimise runs it today), in
no more time, for commanders and card pools neither was tuned on?

**Design.** As `CONFIRM_PLAN.md`, so the numbers compare: seven commanders (Tatyova, The Sentry,
Storm, Black Widow, Thor Odinson, King T'Challa, Captain Marvel), one realistic card pool per
commander and seed. Both arms start from the same deck: auto-build plus the app's refine stage at
its time budget. The search plays the player's table and half the peer field. The other half and
the built-in gauntlet are kept for judging (8,000 games per set, seed 10000 + the pool seed).

- Arm "optimised": today's Deep optimise, 2 rounds at the shipped plan.
- Arm "race full": the new desktop plan (300,000 deck-games).
- Arm "race small": the new phone plan (120,000 deck-games).

**Seeds.** Author 1401, 1403, 1405, 1407. The reviewer picks at least four of their own.

**Primary metric.** Race full minus optimised, mean of the two held-out sets, averaged over the
seven commanders within a seed; mean and standard error over seeds.

**Rule.** The race replaces today's search if, over all seeds (at least 8, at least 4 of them the
reviewer's), the mean is at least 0 and the one-sided 95% lower bound at least -0.25, and its
time is no longer than today's. The reviewer's seeds alone are the headline number. A missing
cell is rerun, never dropped.

**Also reported, deciding nothing.** Race full over its start; race small over its start and
minus race full (the phone label); the same on the search opponents; the per-commander means.

**Already known, on Thanos only, and not part of this test.** From a list weakened by ten random
swaps the race reached 52.2% at the realistic table against today's search's 48.3% and the Dec 17
list's 44.4% (8,000 games, seeds 51301-51303). That one start was used to tune the race's
settings. Two more weakened starts (`weak1`, `weak2`, search seed 51501/51502) are judged against
the Dec 17 list at the realistic, stress and peer tables as the poor-start test.
