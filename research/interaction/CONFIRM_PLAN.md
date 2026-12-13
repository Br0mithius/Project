# Card-interaction optimiser: confirmation plan (pre-registered 12 Dec 2026, before run r3)

Written before any r3 game is played (research/METHODOLOGY.md section 1). Code: this branch
after merging main 59424cb (SIM 23).

- **Change type:** builder logic (a new optimiser stage after auto-build).
- **Arms, per commander and seed:** *start* = the app's whole auto-build (`autobuild`, then the
  refine stage exactly as `builder_gate --refine` runs it: value refine, else the swap search at
  refine effort; capped at 1,800 s, start = plain auto-build when capped); *optimised* = start
  after `interact` (default plan: 480 variants x 300 games, 6 swaps, 36 bench cards, kappa 2,
  2 rounds, each round kept only at z >= 2 on 6,000 fresh games); *thorough* = the existing
  playtest optimiser (`optimize::optimize`, Effort::THOROUGH, 4 rounds) from the same start.
- **Opponents:** the search (and refine, and thorough) plays the table and the even half of the
  peer field. Judging uses opponents the search never played: the odd half of the peer field
  and the built-in test gauntlet (`ranking::TestBed`), 6,000 games each on gate seed
  `seed + 10000`, paired with the start.
- **Panel (fixed rule, not picked by results):** every third commander of `builder_bench`'s
  panel from the second: Tatyova, The Sentry, Storm, Black Widow, Thor Odinson, King T'Challa,
  Captain Marvel; one realistic pool each (`builder_bench`'s first pool) per seed.
- **Seeds:** bench seeds 801, 803, ..., 815 (k = 8). Exploration used 701-751 (runs r1, r2c).
  Reviewer: 821+.
- **Primary metric:** per seed, the mean over the 7 commanders of (optimised - start) on the
  held-out opponents (mean of the odd peer half and the test gauntlet), win-rate points.
  Reported as mean ± SE over the 8 seeds with the t(7) 95% CI.
- **Decision rule:** ship if the mean is >= 0 and the one-sided 95% lower bound >= -0.25 over
  author + reviewer seeds (>= 4 reviewer seeds); claim a gain only if the two-sided 95% CI on
  the confirming seeds excludes 0.
- **Secondary (reported, not gating):** optimised - thorough on the same games; the same numbers
  on the search opponents (table and league separately); whether the result changes Brom's
  Thanos (the Thanos 75 gate: the optimiser proposed nothing that held in r1/r2c).
- **Model (section 6):** held-out test per round: every fifth variant set aside before any
  fitting; mean squared error of pairs model vs cards-only model vs the builder's own scores,
  bootstrap 95% CI over held-out variants.

## Deviations

- 12 Dec 07:40 UTC: the first r3 run (48937727939) was cancelled before any job finished, to
  free runners for other PRs' CI; it is restarted as `r3_confirm_b` with the same rows and
  seeds, at most 6 jobs at once, on 488b379: still SIM 23, plus main's web port (#113, no game
  change) and the review fixes (the thorough arm capped at 2,400 s, reported if capped). No
  result was seen before the restart.
- 12 Dec 20:40 UTC: `r3_confirm_b` (binary 488b379, SIM 23) is **invalid as a confirmation**.
  The SIM 23 delayed-exile-return bug (resolve.rs:3984, fixed on main by PR 115) panicked in
  the held-out peer-half judging in 17 of the 40 cells that finished. The workflow piped the
  lab into `tee` without `pipefail`, so those jobs showed as successful with no held-out lines.
  A panel missing the cells whose decks meet the crashing deck is biased, so none of r3b's
  numbers go into the headline. Run 48947580786 was cancelled with 9 cells not yet run.
  Changes for the re-run, `r3_confirm_c`: **every one of the 56 cells is re-run** (same rows,
  seeds and decision rule) on one binary, this branch merged with main at SIM 27 (which has
  PR 115's fix). The workflow now fails a job on a crash (`set -o pipefail`), and the lab
  writes the start and optimised decks before judging, so a crash can be re-judged
  (`IX_JUDGE`). The **thorough arm is dropped**: it hit its 2,400 s cap in every r3b cell
  that reached it (26 of 26), so it measured nothing and cost 40 minutes a job. The secondary
  comparison with the existing optimiser is reported as "did not finish in 40 minutes on a
  4-vCPU runner" from r3b's logs. The primary metric and decision rule are unchanged.

## Results (13 Dec 2026)

**Headline for users: +1.8 ± 0.4 over the app's refined build** (starts where refine finished; reviewer +2.08). Today's app refine runs on a 10-minute budget, about 0.9 below unbudgeted refine, so expect about +1.8 to +2.7 on top of auto-build plus refine. The pooled +3.65 below is the pre-registered metric, and much of it comes from starts where the old 30-minute refine cap cut refine short. Note: the "Confirmed on fresh games" figure in logs is also the keep test, so it reads slightly high. The held-out judge is the honest number.

r3_confirm_c: binary 2325c96 (SIM 27), all 56 cells finished, 0 crashes (summarize.py). Primary
metric per seed (mean over the 7 commanders of optimised minus start, mean of held-out peer half
and test gauntlet): 801 +2.96, 803 +2.15, 805 +3.57, 807 +2.79, 809 +4.02, 811 +4.53, 813 +3.50,
815 +4.06. **Author: +3.45 ± 0.28 (k=8), 95% CI [+2.80, +4.10], one-sided LB +2.93.** On the
search opponents it was +3.33, so held-out is no smaller (no sign of fitting the search field).
(summarize.py's "thorough" lines are 0 because that arm was dropped; ignore them.)

Reviewer, r3_reviewer_c on seeds 821-827 (same binary): +4.06 ± 0.36 (k=4), LB +3.22.
**Pooled over 12 seeds: +3.65 ± 0.23, 95% CI [+3.15, +4.15], one-sided LB +3.25.** Ship rule
(mean >= 0, LB >= -0.25, >= 4 reviewer seeds) met.

Start-dependence, as the reviewer asked: the refine stage hit its 1,800 s cap in 34 of 56 author
cells, where the start is the plain auto-build. Cell means: capped starts +4.52 ± 0.59 (34),
properly refined starts **+1.79 ± 0.44** (22; 10 of them exactly 0, nothing held). The reviewer
found +6.04 / +2.08. So the fair "on top of a refined app build" gain is about +2; the app's
refine now runs on a 10-minute budget (PR 135), between the two cases.

Also: reviewer's Will/Drake/JD pod check on its saved decks +3.33 ± 0.46 (refined +2.15), game
length +0.05 rounds. Planted known-answer test (planted_known_answer.md): full recovery. Pairs
add nothing: the gain is in-deck card values plus the search.
