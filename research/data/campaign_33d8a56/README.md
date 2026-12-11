# Per-commander card and land values on SIM_VERSION 20 (10 Dec 2026)

Played on main at 33d8a56 (PRs 86 and 87, `SIM_VERSION` 20). Same decks, inputs and recipe as
`campaign_bd64a7a`, new game seeds (51, 52, 53). Shipped pooled with the earlier campaigns
(`export_values.py --pool`). (A SIM 19 campaign at dcbfbe0 was stopped partway when 20 was
announced and is not used.)

- `inputs/`: identical to `campaign_bd64a7a/inputs`. Checked at 33d8a56 against `data/`,
  `research/s5_setup/`, `league_data/decks/` and `league_data/brom_pool_after_round4.txt`:
  every file matches and `SHA256SUMS` passes unchanged.
- `s1/` every legal nonland card, 500 games, seed 51; `picks2/`, `s2/` the picked cards, 1,500
  more, seed 52; `picks3/`, `s3/` every card again, 1,500 more, seed 53; `lands/` both Thanos
  lists' lands, 12,000 games per opponent set.

Runs (GitHub `campaign.yml`): stage 1 48627731147, stage 3 48627742250, lands 48627751482,
stage 2 48651246710 (5,084 picked cards). Shipped as
`export_values.py --commit 33d8a56 --pool bd64a7a,78a86f0,524a618,b732666 --sim 20`;
benchmark in `../builder_bench_v20/`.
