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
- Runs: stage 1 47623825364, lands 47623829312 (side branch), stage 2 47631670141, stage 3
  47631718043 (side branch, side by side with stage 2). `picks3/` is every stage-1 card.
- Rows: `research/data/results.tsv`, kind card_value, commit b732666, sim 15 (14,110 +
  6,699 + 14,110). Export: `export_values.py --commit b732666 --sim 15`, 14,110 card rows and
  34 land rows. Benchmark: `../builder_bench_v15/`.
