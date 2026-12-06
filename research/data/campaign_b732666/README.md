# Per-commander card and land values on SIM_VERSION 15 (6 Dec 2026)

Played on main at b732666: the pilot adoption batch (PR 65: ACT_PAY, DRAW_ENGINE_DECK,
MAY_DRAW_X, WHEEL_HAND, COPY_NEXT_CAST adopted, DRAW_DOUBLE_COUNT retired; `SIM_VERSION` 15).
Same method as `campaign_85cb126`: `examples/measure_commander` on the 22 decks, stage 1 every
card (500 games, seed 1), stage 2 picked by `research/tools/stage2_pick.py` (1,500 games, seed
2), stage 3 every card again (1,500 games, seed 3), and `examples/measure_lands` on both Thanos
lists, all on GitHub runners through the dispatch-only `campaign` workflow.

- `inputs/`: identical to `campaign_85cb126/inputs`. Checked at b732666 against `data/`,
  `research/s5_setup/`, `league_data/decks/` and `league_data/brom_pool_after_round4.txt`:
  every file matches and `SHA256SUMS` passes unchanged.
