# research/metrics/

- `scoreboard.tsv`: one row per measurement of a project metric (the newest row of a metric
  counts). Columns: metric, date, commit, sim (SIM_VERSION), value, se (SE over k seeds; 0 if
  none), k (seeds), games (per arm or run), evidence (`confirmed` = on fresh seeds after every
  choice was made, `author` = the author's seeds only, `assumption`, `unmeasured`), source, note.
- `seeds/`: the seed ranges already used, so confirming runs use fresh ones. **Each pull request
  adds its own file**, named for its date and subject (`seeds/2026-12-24-mulligan-helper.tsv`), with
  the same first line as the others: `purpose`, `first`, `last`, `used_by`, `date`, `note`,
  tab-separated. A reviewer's rows go in a file of their own too. Never add to another pull
  request's file: when everyone added rows to the end of one table, each merge put every other open
  pull request in conflict, and GitHub runs no tests on a pull request with a conflict.
- `seed_ledger.tsv`: the seeds used up to 24 Dec 2026. Closed: read it, don't add to it.
- `python3 research/tools/scoreboard.py --seeds [text]` lists the ranges from all of these files.
- `python3 research/tools/scoreboard.py [--live [--record]]` prints the board
  (`--live` re-measures rules coverage and speed; build `sim_coverage` and `baseline` first).

The standard behind it: `research/METHODOLOGY.md`.

## Do card-value campaigns agree? (12 Dec 2026)

`python3 research/tools/campaign_heterogeneity.py NEW:OLD ...` on the campaigns' results
(campaigns 07f4923 and ec72db5 from the PR 109 branch). τ = excess SD of a card's value per
campaign beyond the stated SEs; deck sd = SD of per-deck mean shifts.

| new vs old | what differs | rows | var(z) | \|z\|>3 | τ | deck sd | median se |
|---|---|---|---|---|---|---|---|
| bd64a7a vs 78a86f0 | SIM 18 vs 17 | 14,110 | 0.96 | 0.3% | 0.00 | 0.18 | 0.64 |
| 78a86f0 vs 524a618 | SIM 17 vs 16 | 14,110 | 1.05 | 0.4% | 0.09 | 0.24 | 0.51 |
| a61a571 vs bd64a7a | SIM 21 (focus 1.5) vs 18 | 14,110 | 1.16 | 1.1% | 0.22 | 0.23 | 0.55 |
| 07f4923 vs a61a571 | typical vs vanilla baseline, SIM 21 | 14,110 | 1.00 | 0.4% | 0.06 | 0.30 | 0.44 |
| ec72db5 vs a61a571 | 75 typical vs 60 vanilla | 11,744 | 1.11 | 0.7% | 0.21 | 0.30 | 0.39 |
| ec72db5 vs 07f4923 | 75 vs 60, both typical | 11,744 | 1.47 | 1.7% | 0.34 | 0.48 | 0.39 |

Reading: small engine bumps leave values unchanged within noise, so pooling them is sound.
The 75-card format and the focus change shift values by more than noise (τ 0.2-0.34, larger
per-deck offsets), so inverse-variance pooling with 60-card campaigns understates the SE and
leans on old data (METHODOLOGY section 5).
