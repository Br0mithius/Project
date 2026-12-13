# Roadmap re-audit at SIM 28 (12 Dec 2026, main 02a41da)

This re-checks each milestone of the roadmap doc (M0-M8) against main, using the scoreboard
(`research/tools/scoreboard.py --live --record`) and the merged PRs. I did not rely on the
threads' own reports.

## Scoreboard

| metric | value | SIM | target | status |
|---|---|---|---|---|
| rules_exact_pct | 99.53 (1,278 exact / 5 approx / 1 none of 1,284) | 28 | 100 | below |
| speed_games_min_core | 8,133 (runs 8,091 / 8,133 / 8,148, 1 thread) | 28 | >= 2,000 | met |
| pilot_regret_pct | not measured (metric not defined) | - | <= 0 | unmeasured |
| values_bench_gain | +2.05 ± 0.08, k 8, 8 of 8 (reviewer seeds 601-613, 617; PR 109 merged) | 25 | >= 0 | met |
| builder_gap_thanos | about -1.2 ± 0.3 over 7 gate seeds, SIM 25-28 (latest SIM 28 seed 910: -0.13 ± 0.42) | 25-28 | >= -0.5 | below |
| optimizer_heldout_logloss_gain | not measured | - | >= 0 | unmeasured |
| calibration_thanos_abs_pts | 1.4 (sim 36.1% vs real 3/8) | 23 | <= 5 | met, stale |
| calibration_league_logloss | -0.16, 95% CI -0.36..+0.05 | 23 | <= 0 | met, stale |

**Process finding (fixed in this PR):** `--live` used whatever `sim_coverage` and `baseline`
binaries were already in `target/ci`. The first run picked up builds from earlier commits
and reported 88.55% exact at "SIM 28". The script now builds both tools before it uses
them.

Four of the nine rows are stale or unmeasured. The values and builder rows come from reviewer
runs on SIM 25-28 (corrected after review: the first draft of this audit used older author rows).
The gate's seed-to-seed spread (-0.13 to -1.75) means one gate seed is not enough to call the gap.

## Milestones

| | milestone | status at SIM 28 |
|---|---|---|
| M0 | Baseline | Met. |
| M1 | Rules harness | Met: CR map, coverage audit table and rule-label tests, all running in CI. |
| M2 | Rules complete | Nearly met. 99.5% of cards exact. Left: Thranduil (none), Zemo/Uldaros (copied permanents that aren't cast), Bolt Bend (player targets), Echo/Scientist Supreme (bots don't respond to their own stack items). The 1M-game fuzz criterion has no recorded run: human_fuzz has 150k+ games, and sim_fuzz has no total on record. |
| M3 | Fast engine | Met. 8,133 games/min per thread, 4x the floor; the CI speed gate fails on a 5% slowdown. Not checked on Brom's PC. |
| M4 | Strong pilot | Open. The regret metric is undefined. There's no record of "each pilot release beats the previous on all campaign decks". Lookahead was found to be 100-1,000x too slow for live play. Adopted rules are confirmed per rule, not as a release. |
| M5 | Optimizer | Open, and the biggest gap. Auto-build vs the tested Thanos list was -1.86 (target within 0.2), last measured at SIM 22. The interaction model (PR 114) is a draft that found pairs add nothing; its held-out metric isn't recorded. No planted known-answer swap test exists. The 2nd-commander benchmarks are not on the scoreboard. |
| M6 | Desktop | Met. CI builds Windows, Linux and macOS zips (v0.2.0 plus rolling "latest"). |
| M7 | Reality check | Partly met. Calibration is on the scoreboard, but from only 8 real games: league log-loss is not better than chance (CI includes 0), and the leaderboard check is no better than chance (0.604 vs 0.597). The new-set routine was done once (Reality Fracture) but isn't written down. |
| M8 | Phones | Web PWA built: offline start, touch layout, workers, card images. It isn't live until Pages is enabled (Brom). Not tested on a real phone. The optimiser runs on one worker; ratings are desktop-only. |

## Gaps toward the full goal, ranked by impact

1. **The optimizer's main gate isn't met, and it's unmeasured at SIM 28** (M5). Re-run
   builder_gate (Thanos, Brom's pool) and builder_bench on SIM 28. Then close the gap
   between auto-build and the tested list (-1.86 vs the -0.5 target). *Owner: builder thread.*
2. **Card values are 6 SIM bumps stale** (SIM 22 values, SIM 28 engine). Every builder
   and optimizer number depends on them. A values campaign on SIM 28, or a decision that the
   SIM 23-28 changes don't move league cards (the log hashes were identical for 27 to 28),
   recorded on the scoreboard. *Owner: builder thread.*
3. **The simulator isn't shown to predict real games** (M7). There are 8 real games, the
   log-loss CI includes 0, and the leaderboard check equals chance. Without more real
   results, nothing can say whether the sim's best deck is the real best deck. Needs Brom to log each
   real game (`game lost vs A, B, C winner A`) and a re-fit of focus_us / stand-ins as games
   arrive. *Owner: unowned (the methodology thread is resolved).*
4. **The interaction model isn't decided** (M5). PR 114 has been a draft since this morning,
   the r3 confirmation runs are being re-run, and its held-out metric isn't on the scoreboard. Decide merge
   or close; record optimizer_heldout_logloss_gain. *Owner: optimizer thread.*
5. **No pilot release metric** (M4). Define pilot_regret_pct (or a release panel:
   new pilot vs the previous on every campaign deck, no deck worse) and record it once per
   SIM bump. *Owner: pilot thread.*
6. **There's no planted known-answer test for the optimizer** (M5 criterion). Plant a known bad
   card and a known better bench card in each benchmark deck and check the optimizer finds the
   swap. This is cheap, and it guards against regressions. *Owner: unowned (fits the optimizer thread).*
7. **Rules tail and fuzz** (M2). There are 5 approximate cards and 1 card with no effect, plus a recorded 1M-game
   sim_fuzz run (about 30-60 minutes on 4 cores at current speed). *Owner: rules thread.*
8. **Phone delivery** (M8). Enable Pages (Brom) and test on a real phone (Brom). The optimiser runs on
   one worker, which only matters once phones are used for deep runs. Ratings need CORS checks on
   EDHREC and Playgroup.gg (see below). *Owner: this thread, plus Brom for Pages and the device.*
9. **Speed on Brom's PC** (M3). Low priority: it's 4x the floor in the cloud. Ask Brom to run
   `speed_gate.sh` once. *Owner: unowned, low priority.*
10. **The new-set routine isn't written down** (M7). Write up the Reality Fracture import steps
    (pool, cards, engine audit, SIM bump, values) as a checklist. *Owner: unowned, low priority.*

## Ratings in the web app

The rating updates use EDHREC (json.edhrec.com), Playgroup.gg and Scryfall tags. A worker
could fetch them with synchronous XHR (allowed in workers) and write the files back. But
EDHREC and Playgroup.gg must send CORS headers for a browser to read them, and every one of
these hosts is blocked from this cloud session, so the port can't be tested here.
Scryfall's API does allow CORS. Not straightforward: I recommend porting the Scryfall-tags
part only, or checking EDHREC/Playgroup.gg CORS from a real browser first.
