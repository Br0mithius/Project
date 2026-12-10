# Per-commander card and land values on SIM_VERSION 19 (10 Dec 2026)

Played on main at dcbfbe0 (PR 84, `SIM_VERSION` 19: hexproof players as targets, enchant
restrictions). Same decks, inputs and recipe as `campaign_bd64a7a`, new game seeds (41, 42, 43).
Shipped pooled with the earlier campaigns (`export_values.py --pool`).

- `inputs/`: identical to `campaign_bd64a7a/inputs`. Checked at dcbfbe0 against `data/`,
  `research/s5_setup/`, `league_data/decks/` and `league_data/brom_pool_after_round4.txt`:
  every file matches and `SHA256SUMS` passes unchanged.
- `s1/` every legal nonland card, 500 games, seed 41; `picks2/`, `s2/` the picked cards, 1,500
  more, seed 42; `picks3/`, `s3/` every card again, 1,500 more, seed 43; `lands/` both Thanos
  lists' lands, 12,000 games per opponent set.
