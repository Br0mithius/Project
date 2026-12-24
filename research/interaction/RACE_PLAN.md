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
- Arm "race full": the new desktop plan (450,000 deck-games; 300,000 until the change below).
- Arm "race small": the new phone plan (120,000 deck-games).

**Seeds.** Author 1403, 1405, 1407, 1409 (see "Changed" below). The reviewer picks at least four
of their own.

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

## Changed at 04:10 UTC, 24 Dec: pool seed 1401 is spent on tuning

The first cells of the author run (1401: Black Widow, Storm, The Sentry, Tatyova, then Thor) were read and
showed a fault in the race, so it was changed and the run stopped. Seed 1401 counts as
exploration and is not in the result; no cell of another seed had finished. The rule, the arms and
the metric stay as above, on 1403-1409 with the changed search.

What they showed: race full minus today's search on the held-out sets, by commander: Black Widow
-3.5, Storm +2.4, The Sentry -0.7, Tatyova +6.5. The phone plan found nothing for three of the
four. In both, a stage's whole proposal (up to eight spells and three lands) gained about 4 to 8
points less than the sum of its one-card gains, while its better half gained about that sum. Now a
stage checks six versions of its proposal (all, half and a quarter of the spells, two of them with
lands, the lands alone) on the same games and plays the best two again on fresh ones.

The changed search on the same five starts (tuning, 300,000 deck-games; held-out gain over the
start, today's search / first version / changed): Black Widow +6.6 / +3.1 / +7.6, Storm +1.6 /
+4.0 / +3.7, The Sentry +0.7 / 0.0 / +2.0, Tatyova 0.0 / +6.5 / +4.5, Thor +0.5 / 0.0 / +1.7.
Mean +1.9 / +2.7 / +3.9.

Two more settings were fixed at 05:25 UTC, before the author run started: the desktop plan plays
450,000 deck-games (it had spent about a third of today's games; from `weak2`, 600,000 gave
52.3 / 23.5 / 15.6 against 300,000's 51.7 / 23.8 / 14.7, realistic / stress / peers, seeds
51316-51318), and the run uses SIM 78, where bots cast creatures first, because that is the bot
the app will ship with.

At 09:05 UTC more runners came free. A second run (`race_author_b_2026-12-24`) plays seeds 1409
and 1407 from the back, on the commit the first run was built from (aa4c618d), while the first
goes on from the front; the first is stopped where they meet. No gain had been read.

### The author's half (28 of 28 cells, read 24 Dec 14:55 UTC)

Held-out gain in win-rate points, `race_author_2026-12-24`, seeds 1403, 1405, 1407, 1409:

| | mean ± SE over 4 seeds | per seed |
|---|---|---|
| **race full minus today's search** | **+1.48 ± 0.26** (95% CI +0.66 to +2.30, one-sided bound +0.87) | +0.97, +1.11, +2.02, +1.82 |
| race full over the start | +4.42 ± 0.55 | +2.98, +4.80, +5.62, +4.29 |
| today's search over the start | +2.94 ± 0.42 | +2.01, +3.68, +3.61, +2.47 |
| race small over the start | +1.88 ± 0.36 | +0.81, +2.24, +2.41, +2.08 |

- Race full minus today's search per commander: Tatyova +2.7, Storm +2.3, Black Widow +2.1, The
  Sentry +1.5, Thor +1.1, King T'Challa +0.6, Captain Marvel +0.2. It is ahead in 24 of 28 cells.
- Time on the runners: 25.8 minutes a cell against 31.7 for today's search (19% less), but longer
  in 6 of 28 cells.
- The phone plan finds less than half of the full plan's gain. Its predecessor (`interact.rs`'s
  small plan) wasn't played here, so there is no head-to-head for phones.
- This half meets the rule on its own; the verdict waits for the reviewer's.

Reviewer's half: pool seeds 1421, 1423, 1425 and 1427 (judged on 11421-11427), run 51552851287,
on 1a614b6a (SIM 82), fixed before any result. The author's half is on SIM 78. Every run compares
its arms under one bot, so the seed means are pooled as planned and the halves also shown apart.

### The reviewer's half (28 of 28 cells) and the verdict: it ships

`race_reviewer_2026-12-24`, seeds 1421, 1423, 1425, 1427. **Headline (the reviewer's seeds alone):
race full minus today's search +1.07 ± 0.17, one-sided 95% bound +0.67**; per seed +1.21, +0.58,
+1.14, +1.36. Ahead in 24 of 28 cells, the worst cell -0.6. Over the start: race full +4.16 ± 0.50,
today's search +3.08 ± 0.60, race small +1.64 ± 0.42. Time 26.6 minutes a cell against 33.7, longer
in 2 of 28.

Both halves, 8 seeds: **+1.28 ± 0.16**, bound +0.97, ahead in 48 of 56 cells. Per commander: Tatyova
+2.1, Storm +2.0, The Sentry +1.4, Black Widow +1.2, Thor +1.1, King T'Challa +0.7, Captain Marvel
+0.5. The rule is met: mean above 0, bound above -0.25, less time. Labels, rounded down: the full
plan about +4 over a refined auto-build (+4.29), the phone plan about +1 (+1.76).

## Check on SIM 87 (written 24 Dec about 13:05 UTC, before any result of either half was read)

A learned bot landed on main (PR 298) while the two halves were playing on SIM 78 and SIM 82.
Before the merge, both searches run again with it. Size and rule agreed with the reviewer.

- **Runs.** The same seven commanders and settings, pool seeds 1429 and 1437 (the reviewer's
  choice), judged on 11429 and 11437: 14 cells. All runs, reserve seeds included, play commit
  d0dea03d42f1bf105e654005f973abf82512acc3, even if main moves on.
- **Order.** The two halves are judged first, by the rule above. If they fail it, this check
  can't rescue them. It isn't pooled into them.
- **Measure.** Held-out "race full minus optimised". Reported: the mean, both seed means and the
  seven commander means.
- **Rule.** It passes if the mean over the 14 cells is at least 0. If not, seeds 1433 and 1435 are
  added, and the ship rule (mean at least 0, one-sided 95% lower bound at least -0.25; t = 2.35
  with 3 degrees of freedom) must hold on the four SIM 87 seeds alone. If that fails, no more
  seeds are added: the PR stays on hold and the coordinator decides with all the numbers.
- **Time.** The new search's total time over all cells played is no longer than the old one's,
  both timed in the same job.
- **Missing cells** are run again on the same seed, never dropped. All 14 finish before the mean
  is read.
- **What it can show.** Commanders differ by several points, so 14 cells only catch a clear
  reversal. A pass means "no sign that the learned bot turns the result around", not a second
  proof. The four-seed rule is strict: noise alone could fail a search that is better.

At 16:50 UTC a second run (`race_sim87_b_2026-12-24`, the same commit) started on seed 1437 from
the back, because three runners were free. No result of this check had been read.

**Result: it passes** (14 of 14 cells, read 24 Dec 19:42 UTC, `race_sim87_2026-12-24`). Race full
minus today's search on the held-out opponents: +1.37 (+1.96 and +0.79 per seed), ahead in 12 of 14
cells; over the start +4.14 against +2.77. Per commander: Tatyova +3.0, Thor +1.6, King T'Challa
+1.5, Captain Marvel +1.4, Storm +0.9, The Sentry +0.9, Black Widow +0.3. Time 27.4 minutes a cell
against 34.1. No sign that the learned bot turns the result around; the reserve seeds stay unused.

**SIM 89** (the league's opening draw, PR 277 merged with main on 24 Dec) got no new comparison: the
search changes neither rules nor bots. One phone plan from the Dec 24 Thanos list ran through in
370 s and proposed three spell swaps, +1.59 ± 0.49 on fresh games. That is on the app's own referee
(the next table and the peer field), not on Brom's two tables, so it is no advice for the list.

## The phone plans head to head (written 24 Dec about 15:05 UTC, before the run)

The PR also replaces the small plan that phones play, and no run so far compares the two small
plans. On d0dea03d (SIM 87): the same seven commanders, pool seeds 1439 and 1441, judged on 11439
and 11441. "Optimised" is `interact.rs`'s small plan (240 variants of 200 games, one round), "race
small" the new one, both from the same start. Reported: race small minus optimised on the held-out
opponents (mean, seed means, commander means) and both times. If the mean over the 14 cells is
below 0 or the new plan's total time is longer, phones keep the old plan until that is settled;
the full plan's verdict doesn't depend on it. 14 cells only catch a clear difference.

**Result** (14 of 14 cells, `race_phone_2026-12-24`): race small minus the old small plan +1.02 on
the held-out opponents (+0.45 and +1.59 per seed), +1.67 against +0.65 over the start, in 6.5
minutes a cell on the runners against 10.6. Per commander: Black Widow +2.7, Storm +2.7, Captain
Marvel +0.8, Tatyova +0.5, Thor +0.4, King T'Challa 0.0, The Sentry 0.0. The old plan found
nothing that held in 11 of 14 cells, the new one in 5. Phones get
the new plan; with two seeds that means no worse and probably better.

## Thanos from two more poor starts (the first version of the race, before the change)

Win rates over 6,000 games per table (focus 1.3; seeds 51310-51312 and 51313-51315; the standard
error of a difference from the Dec 17 list is 0.6 to 0.8), realistic / stress / peer field:

| | weak1 | weak2 |
|---|---|---|
| Dec 17 list | 44.1 / 22.5 / 15.9 | 44.1 / 22.6 / 16.0 |
| the weakened start | 38.3 / 16.1 / 10.0 | 31.8 / 14.4 / 8.3 |
| today's search | 50.6 / 22.6 / 14.2 (1,930 s, shared machine) | 46.1 / 21.9 / 13.5 (1,212 s) |
| race full | 48.9 / 23.4 / 15.2 (676 s) | 53.9 / 24.2 / 13.3 (561 s) |
| race small | 47.2 / 22.3 / 14.4 | 46.6 / 22.5 / 13.8 |

Both searches recover the realistic and stress tables from a poor start and pass the Dec 17 list
at the realistic one. Neither gets the peer field all the way back.
