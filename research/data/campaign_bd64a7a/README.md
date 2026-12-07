# Per-commander card and land values on SIM_VERSION 18 (7 Dec 2026)

Played on main at bd64a7a (PR 80, `SIM_VERSION` 18). Same decks, inputs and recipe as
`campaign_78a86f0`, new game seeds (31, 32, 33). Shipped pooled with the earlier campaigns
(`export_values.py --pool`, Brom's decision of 7 Dec).

- `inputs/`: identical to `campaign_78a86f0/inputs`. Checked at bd64a7a against `data/`,
  `research/s5_setup/`, `league_data/decks/` and `league_data/brom_pool_after_round4.txt`:
  every file matches and `SHA256SUMS` passes unchanged.
- `s1/` every legal nonland card, 500 games, seed 31; `picks2/`, `s2/` the picked cards, 1,500
  more, seed 32; `picks3/`, `s3/` every card again, 1,500 more, seed 33; `lands/` both Thanos
  lists' lands, 12,000 games per opponent set.
- Runs: stage 1 47821056555, stage 3 47821065830, lands 47821075491, stage 2 47846432740
  (4,744 picks). Rows in this folder's `results.tsv`. Shipped pooled with 78a86f0, 524a618 and
  b732666; benchmark in `../builder_bench_v18/`.
