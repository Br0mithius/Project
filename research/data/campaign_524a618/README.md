# Per-commander card and land values on SIM_VERSION 16 (6 Dec 2026)

Played on main at 524a618: the S3b + S4 batch (PR 69: targets chosen on casting, ward on the
stack, CR 117.5, sneak timing, three bot guards adopted; `SIM_VERSION` 16). Same decks, inputs
and recipe as `campaign_b732666`, but **new game seeds** (11, 12, 13), so these values rest on
games the earlier campaigns did not play.

- `inputs/`: identical to `campaign_b732666/inputs`. Checked at 524a618 against `data/`,
  `research/s5_setup/`, `league_data/decks/` and `league_data/brom_pool_after_round4.txt`:
  every file matches and `SHA256SUMS` passes unchanged.
- `s1/` every legal nonland card, 500 games, seed 11; `picks2/` and `s2/` the cards
  `stage2_pick.py` picked, 1,500 more, seed 12; `picks3/` and `s3/` every stage-1 card again,
  1,500 more, seed 13 (run side by side with stage 1, from the same card list as
  `campaign_b732666/s1`); `lands/` both Thanos lists' nonbasic lands, 12,000 games per
  opponent set.
- Runs: stage 1 47681186626, stage 3 47681191457 (side branch), lands 47681196693 (side
  branch), stage 2 47693845864. Rows: `research/data/results.tsv`, commit 524a618, sim 16
  (14,110 + 5,424 + 14,110). Export: `export_values.py --commit 524a618 --sim 16`, 14,110 card
  rows and 34 land rows. Benchmark: `../builder_bench_v16/`.
