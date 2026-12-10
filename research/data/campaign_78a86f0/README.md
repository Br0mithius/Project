# Per-commander card and land values on SIM_VERSION 17 (7 Dec 2026)

Played on main at 78a86f0 (PR 78: ward counters, the at-resolution removal series, Aura return
from exile; `SIM_VERSION` 17). Same decks, inputs and recipe as `campaign_524a618`, new game
seeds (21, 22, 23).

- `inputs/`: identical to `campaign_524a618/inputs`. Checked at 78a86f0 against `data/`,
  `research/s5_setup/`, `league_data/decks/` and `league_data/brom_pool_after_round4.txt`:
  every file matches and `SHA256SUMS` passes unchanged.
- `s1/` every legal nonland card, 500 games, seed 21; `picks2/` and `s2/` the cards
  `stage2_pick.py` picked, 1,500 more, seed 22; `picks3/` and `s3/` every stage-1 card again,
  1,500 more, seed 23 (run side by side with stage 1, same card list as earlier campaigns);
  `lands/` both Thanos lists' nonbasic lands, 12,000 games per opponent set.
- Runs: stage 1 47737916569, stage 3 47737922603, lands 47737928925, stage 2 47756887898,
  stage 4 (every card again, 1,500 games, seed 24) 47775910819. Rows in this folder's
  `results.tsv`. Alone, these values scored below v16 (see `../builder_bench_v17/`); shipped
  pooled with campaigns 524a618 and b732666 (`export_values.py --pool`).
