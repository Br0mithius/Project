# Measurement standard (12 Dec 2026)

How a claim in this project is measured, reported and accepted. It adds to "Rules that keep it
consistent" in `ROADMAP.md`. The current numbers live in `research/metrics/scoreboard.tsv`;
`python3 research/tools/scoreboard.py` prints them against their targets.

## 1. State the test before running it

Every PR that claims a gain writes, **before** the confirming games are played, in its
description: the change type and primary metric (table below), the seeds (fresh ones:
`scoreboard.py --seeds`, and record them in a new file in `research/metrics/seeds/`), games per seed, and the decision rule. Anything chosen
after seeing results (a z-threshold, a pool, which export, which variant) is exploration:
its seeds can't carry the headline number. The headline is the estimate on seeds played
after the last choice was made, normally the independent reviewer's.

Why: author benches have run ahead of the reviewer's fresh seeds on every values PR checked
(PR 83 +0.26 vs -0.18, PR 91 -0.14 vs -0.27, PR 96 +0.86 vs +0.55; about +0.3 on average).

| Change type | Primary metric (one) | Gate |
|---|---|---|
| Card values, builder logic | `builder_bench` panel: mean paired difference vs main, win-rate points, per seed | §3, plus Thanos not worse at Brom's tables (§4b); `builder_gate` is reported, it no longer decides |
| Bot / pilot rule | `policy_ab` one-seat gain, mean over the fixed 7-deck panel (S5/S6 or current Thanos, Drake, Will, JD, Andrew, Spencer), then every seat | §3 on the panel mean; a deck-only rule needs §4 |
| Pilot release (scoreboard) | `pilot_vs_ref_pts`: one seat with the current pilot vs one seat with the frozen reference pilot (§1a), panel mean, 8 fresh seeds | reported each SIM bump that changes the pilot; no gate |
| Deck list advice (swaps, slot scans, packages) | paired `slot_test` gain of the confirmed swap | screen, then confirm on fresh seeds (§4) |
| Engine/rules change meant to be neutral | identical checksum and `--log-hash` vs main | exact equality |
| Engine/rules change that changes play | tests per rule (CR number), exact-coverage count | no win-rate claim needed; SIM bump |
| Speed | `speed_gate.sh` medians, same runner, alternating order | ≤5% slower, ≥2,000 games/min |
| Model (card-interaction optimizer, any ML) | held-out score vs the additive-values model (§6), then `builder_bench` | both |

`builder_bench` asks "does the builder do better in general" (22 commanders, random
realistic pools); §4b asks "does Brom's deck do better" (Thanos, his real pool, his tables;
until 24 Dec `builder_gate` asked it against a field that is 70% peer decks). They can disagree (12 Dec: PR 109's values +2.09 on the bench, but the Thanos 75 gate went
from -1.86 to -3.07 on the same games), so a values or builder change needs both.

### 1a. Pilot release metric (`pilot_vs_ref_pts`)

How much better the bots play than a fixed reference, in win-rate points for one seat.
The reference pilot is the bots' decision rules at SIM_VERSION 22 (start of 75-card play,
11 Dec): today's `exp::ADOPTED` minus every rule adopted since (WIN_REFIT, CMDR_BLOCK,
COPY_AURA_HOST, CHUMP_OPEN as of SIM 28; PW_KEEP from SIM 30: bits 64-68, `REF` =
571849066284996100096). Engine and card changes apply to both arms, so the
number isolates pilot decisions.

- Run: `MSH_AI_EXP` unset, `policy_ab <data dir> <deck> 6000 <REF>` with `REF` = the OR of the
  bits adopted since SIM 22 (one seat turns them off: the reference). The metric is minus the
  printed gain (current minus reference). Panel: current Thanos list, Drake, Will, JD,
  Andrew, Spencer; data dir = data/* + research/s5_setup/*. 8 fresh ledger seeds; seed is the
  unit; mean ± SE and 95% t-interval.
- Each pilot rule adopted later adds its bit to `REF`. A rule that can't be switched off by a
  bit (a rewrite) needs a frozen reference binary instead; say so in its PR.
- What it measures exactly: the value of the **bit-gated** pilot rules adopted since SIM 22.
  AI changes made without a bit apply to both arms and are invisible to it (since SIM 22:
  tap_host valuation, PR 137; Bolt Bend's redirect_player and borrowed-ability loops, PR 142;
  focus_us 1.5 -> 1.3, a field parameter). Rule: an AI behaviour change either gets a bit, or
  its PR states that it moves the reference.
- Direction: it is a reference seat's loss against the current bots (sign flipped), not a
  current seat's gain against reference bots; the two differ when rules interact.
- It is cumulative (vs SIM 22). For "this release beats the previous one", add a step row:
  the same run with `REF` = only the bits adopted in this release (`pilot_step_pts`).
- It is a one-seat measure against a field that plays the current pilot: it tells whether the
  release plays better, not how strong the bots are in absolute terms (that is calibration, §7).
- First rows: SIM 28 author +0.357 ± 0.038 (99310-99317); reviewer +0.326 ± 0.043 (99330-99337).

## 2. Units, intervals and labels

- **The seed is the unit.** A bench seed changes pools and games; seeds are independent given
  the value files. Report `mean ± SE` where SE = SD of per-seed paired differences / √k, and
  say so ("± is SE over k seeds"). The 95% CI is mean ± t(k-1)·SE (t = 3.18 for k=4, 2.36 for
  8, 2.26 for 10). Never pool the within-run game stderr across seeds as if it were the SE.
- **A file comparison is not a method comparison.** Seeds measure "this values file vs that
  file". A claim about a *method* (typical vs vanilla baseline, pooling, z-rule) has the
  *campaign* as its unit: with one campaign per arm, the seed SE leaves out campaign-to-campaign
  variation (two vanilla campaigns differed by 0.5-1.5 bench points on 7 Dec). Use two
  campaigns per arm, or state the result as "this campaign vs that campaign".
- A single gate run (`builder_gate`, one fixed seed) has only the in-run game SE: label it
  "game SE, one gate seed"; it leaves out pool and seed variation.
- **Every ± carries k, the seeds' range, the SIM version and the date.**
- Win-rate points are always paired (same pools, games, seats) unless stated.

## 3. How many seeds (power)

The bench's seed-to-seed SD of a paired difference is about **0.4 points** (PRs 83-109).
Smallest gain detected 80% of the time at two-sided 5%: 2.8 × 0.4 / √k.

| seeds k | 4 | 6 | 8 | 10 | 18 | 25 |
|---|---|---|---|---|---|---|
| detectable gain (pts), normal approx. | 0.56 | 0.46 | 0.40 | 0.35 | 0.26 | 0.22 |
| detectable gain (pts), t-test (t₀.₉₇₅ + t₀.₈₀, k-1 df)·0.4/√k | 0.83 | 0.57 | 0.46 | 0.40 | 0.28 | 0.23 |

With few seeds the t row is the honest one.

- **Ship ("at least even")**: ≥ 8 seeds in total, at least 4 of them the reviewer's fresh ones;
  mean ≥ 0 and the one-sided 95% lower bound ≥ -0.25.
- **Claim a gain**: the two-sided 95% CI excludes 0 on the confirming seeds alone.
- Below 8 seeds a result is "preliminary". `policy_ab` uses the same rule with its own SD
  (measure it on 3 seeds first, then size k from the formula).

## 4. Screening many candidates (winner's curse, multiple comparisons)

- A screen (slot scan, 66 spares, 60+ bot flags, deck-profile adoption over 7 decks) only
  nominates. The best of N noisy estimates is biased upward by about SD·√(2 ln N).
- Nominees are re-measured on **fresh seeds**; only that estimate is reported and used.
- With m nominees confirmed at once, each must clear z ≥ Φ⁻¹(1 - 0.05/m) on the confirming
  games (Bonferroni; m=5 → z ≥ 2.58), or be replicated a second time.
- In-app example (13 Dec, `research/data/refine_sequential/PREREG.md`): refine's final check
  picks the best of 2-4 paths and accepts it at z >= 2 on the same games. With no path
  really better that is a false accept 6.7% of the time for three independent contenders
  (4.5% for two), not 2.3%; with one real path and two null ones, null accepts are
  2.9-4.1%. Variant 32768 tests a fix: the batch only picks the leader, which is confirmed
  on fresh looks (`lab::sequential_confirm`, Pocock bound).
- Deck-specific bot profiles (rule on for one deck only): the per-deck bar (≥ +0.3, ≥ 2 SE,
  3 seeds, no negative seed) applies on fresh seeds after the deck was picked.

- **Opponents must leave room for a difference.** Judge a deck, card or bot rule where the deck wins
  roughly 10% to 70%. Near 0% (or 100%) every effect shrinks with its error, so a real effect reads
  as a precise zero, and inverse-variance pooling then trusts it most. Since SIM 72 the eight league
  decks other than Brom's win 0.2-2.2% against the peer field (3,000 games each, seed 51201):
  test their seats with `policy_ab` and `OPP=league`, and give their card values the table part only.

## 4a. Judging a swap when the table is uncertain (scenarios, not one point)

We don't know how strong Brom's opponents are or how hard they aim at Brom, and 8 logged games
can't tell us (§7). So a swap in a real person's list is judged at several tables:

- **Tables**: the realistic one (opponents limited to cards they can own), the stress test
  (`research/tools/pods/stress_table.tsv`) and the peer field. Play the same decks at each with
  `pod_compare`, then read them together with `research/tools/swap_scenarios.py`.
- **Choose** by the weighted mean, with weights stated before the games. **Reject** a swap that is
  negative beyond noise (gain + 2 SE < 0) at any table. "Lowest of several" is itself biased
  downwards, so a lowest value a little under 0 is not a reason to reject.
- **Confirm** the chosen few on fresh seeds at every table (§4).
- **Focus** (`focus_us`) needs no table of its own: 1.0 and 1.3 ranked 106 swaps the same (true
  correlation 1.0, slope 1.0) although the win rate moved from 66% to 45%.
- **Compare swaps on true differences**: every gain in one run shares the base deck's luck, which
  cancels between swaps. The printed +- is therefore a little too big for "swap A or swap B".
- **Never pool gains or card values measured against a table across a change of its decks.** The
  same swaps differ 2.2 times as much at the rebuilt table as at the old one (true SD 0.92 and
  0.41), and the true correlation is 0.78. The peer part can be pooled (§5).

## 4b. Who judges Thanos when card values or the builder change (since 24 Dec 2026)

Auto-build drafts Thanos from Brom's pool with the old and the new version. The two drafts play the same games
(`pod_compare`, both in one command) at `brom_top_table.tsv` (realistic) and `stress_table.tsv` (stress), each with three focus settings:
on us (`--focus 1.3`), on nobody (`--focus 1`), on Will (`--focus 1.3 --focus-opp 0`; Will is first on every line of both files).

- **Unit**: the seed. Its value at a table is the plain mean of the three focus settings, new draft minus old.
- **Pass**: at **each** table on its own, over at least 8 seeds, mean >= 0 and one-sided 95% lower bound >= **-0.25**: §3's rule,
  and the stress rule set for changes to Brom's list (`TRADE_TARGETS.md`; on SIM 87 the list itself misses it, -0.8 ± 0.2, and was
  kept anyway). The tables are never averaged: the realistic
  opponents are soft, so a gain there can't pay for a loss at the stress table. The same draft from both versions passes.
- **Known cost**: a draft that is exactly level fails about half the time at one table on the mean alone, and about three times
  in four if it is level at both. That is accepted. A softer rule
  (the lower bound only) was considered after the result below read -0.05 at the stress table, which is why it wasn't taken.
- **Games**: plan for a standard error of about 0.1 a table (10,000 games or more per deck, seed and focus).
- `builder_gate` (30% table, 70% peer field) is still run and reported beside it, as information.

**This rule was changed after seeing a result.** Until PR 320 the paired `builder_gate` decided. There it failed a values file
(-0.65 ± 0.07) that gained 1.06 ± 0.16 for 256 other commanders and whose Thanos draft was 7.3 points ahead at the realistic tables and level
at the stress tables. PR 320 stays a fail. The reason for the change is older than that result: changes to Brom's list already
had to hold at these two tables, and Brom never meets the peer field, which was 70% of the gate. But the result is what
prompted it, so no Thanos result measured before the change may be called a pass under the new rule (bench results
are untouched). That needs fresh games, and a draft
whose result at these tables is already known proves little when played again: then drafts from fresh pools must pass too. The
rule binds later values files and builder changes as well, also when it says no.

## 5. Card values: pooling and SIM versions

- A value row records its SIM version, format (60/75) and baseline (vanilla/typical). Rows
  from older SIM versions or formats are *biased* estimates of the current value, not just
  noisy ones. Every pair of campaigns, even same-format ones, also shifts per-deck zero points
  (deck SD 0.18-0.24 with τ ≈ 0). Measured between campaigns (12 Dec, `research/metrics/README.md`): same-format
  campaigns agree within noise (excess SD τ ≈ 0-0.2), but 75-card vs 60-card disagree with
  τ ≈ 0.2-0.34 and per-deck offsets of SD 0.3-0.5, against a median card SE of 0.4.
- Inverse-variance pooling assumes τ = 0, so a pooled 75-card value is mostly 60-card data
  and its SE is too small. Preferred: add τ² (estimated per older campaign on the common
  cards) to each older row's variance before pooling, and remove each (campaign, deck)
  offset relative to the newest campaign. Adopt it like any values change (§3).
- The |z| > 3 drop rule is a per-card heterogeneity test. Report how many rows it dropped
  against the ~0.27% expected by chance.
- A metric measured at an older SIM version is **stale**: the scoreboard says so, and it is
  re-measured or labelled as such wherever it is quoted.

## 6. Models (card-interaction optimizer, any fitted model)

- Split by **deck** (and by campaign seed), never by game: games of one deck share its cards.
  Hold out ≥ 20% of decks before any fitting or feature choice; touch them once.
- Primary held-out metric: log-loss (or Brier) of predicted game outcomes, compared with the
  additive card-values model on the same held-out decks. Report the paired difference with a
  bootstrap CI over decks.
- Then `builder_bench` (§3): a model that predicts better but builds no better isn't shipped.

## 7. Real-world calibration

- The real record is small: 3 Thanos wins in 8 is consistent with any rate from 14% to 69%
  (95% Wilson). One deck's record can't fit a parameter: the archenemy focus (1.5, now 1.3)
  was tuned to it, yet 1.0 (sim 62%) and 1.25 (50%) were equally compatible. Treat the focus as
  an assumption, not a measurement.
- Re-fit the focus only by maximum likelihood over all logged games (`calibration.py` at each
  candidate focus), not before about 30 games, and quote it with its likelihood-ratio interval
  (the focus values within 1.92 log-likelihood units of the best). A re-fit moves
  `CALIBRATED_THROUGH` forward.
- Record every real game (pod, commanders, winner) in `league_data/real_games.tsv`. In the app:
  `game won|lost vs <players> [winner <player>]` after each game, then `games tsv`; drop the
  export in with `python3 research/tools/calibration.py --import <data folder>/real_games.tsv
  --as Brom --deck "<deck file in league_data/decks/>"` (renumbers, skips rows already there,
  turns opponents without a deck file into "?"). On a phone the Game night page logs the game when
  it is saved (seats in turn order, turn, how it was won, the list played, and the simulator's
  forecast made at the start); its "Copy the game log" text, saved as a .json file, goes in through
  the same `--import` without `--deck`. Pods of 3 or 5 are kept but not scored.
- `python3 research/tools/calibration.py [--record]` (builds `baseline` itself) plays each logged
  pod in the simulator and reports:
  - the hero's record vs expected wins (exact Poisson-binomial p, Wilson interval):
    `calibration_thanos_abs_pts`, target <= 5 pts (in-sample: the focus was picked to make it small, so it shows FIT-CHECK);
  - log-loss per logged game minus the 25% base rate, bootstrap over games:
    `calibration_league_logloss`;
  - the leaderboard players whose commander is unchanged, against today's deck files, with a
    rough bootstrap over players (only 4 players, who shared pods);
  - **headline `calibration_heldout_logloss`**: log-loss minus the base rate over logged games
    dated after `CALIBRATED_THROUGH` in the script (13 Dec 2026: Will and Drake refitted), bootstrap 95% interval over games;
  - `calibration_all_logloss`, a fit check: logged games and those players, one unit each with
    equal weights.
- In-sample vs held-out: the archenemy focus (1.3) was tuned to Brom's logged games 1-8 and the
  Will/Drake stand-ins toward their leaderboard records, so every real result up to 12 Dec is
  in-sample and biased toward "better than chance". Those rows show FIT-CHECK on the scoreboard and
  can never be MET. The leaderboard players' units are not independent (they sat in the same pods;
  one's win is another's loss), and logged games 1-6 are Brom's nights from the same leaderboard.
  When a parameter is refitted to newer games, move `CALIBRATED_THROUGH` forward.
- Decision rule: the simulator predicts real games better than chance only when the upper end of
  the held-out interval (read from the row's "95% lo..hi", since bootstraps are asymmetric) is
  below 0 (scoreboard MET). A negative value whose interval crosses 0 is OPEN, and nothing may be
  claimed from it. A change meant to improve realism (focus, stand-ins, pilot) is judged on
  held-out games only.
- At SIM 28 (12 Dec): no held-out games yet (UNMEASURED). Fit check -0.079 nats (95% -0.20 to
  +0.04) over 8 logged games + 4 players; Thanos sim 33.4% vs real 3/8 (p = 1.00).
- Stand-ins built from assumptions (Will, Drake) are not evidence about real strength;
  any parameter tuned against a stand-in inherits its uncertainty.

## 8. Checklist for a PR that claims a number

1. Change type, primary metric and decision rule stated before confirming runs.
2. Seeds taken from the ledger and recorded there.
3. `mean ± SE (k seeds, range, SIM, date)`, with the 95% CI.
4. Screens reported separately from confirmations.
5. Scoreboard row added or updated (`research/metrics/scoreboard.tsv`).
