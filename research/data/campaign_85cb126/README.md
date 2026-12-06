# Per-commander card and land values on SIM_VERSION 14 (5 Dec 2026)

Played on main at 85cb126: the bot batch adopting `CMDR_LETHAL` and `RACE_HOLD` (PR 38,
`SIM_VERSION` 14; `DECK_PROFILE` stays off). Same method as `campaign_c3e1684` (PRs 20 and
23): `examples/measure_commander` on the 22 decks, stage 2 picked by
`research/tools/stage2_pick.py`, and `examples/measure_lands` on both Thanos lists, all on
GitHub runners through the dispatch-only `campaign` workflow
(`../campaign_e1ce5a3/README.md` explains how it runs).

- `inputs/`: identical to `campaign_c3e1684/inputs` (main's data, decks and pool had not
  changed; `SHA256SUMS` passes unchanged).
- `s1/` every legal nonland card, 500 games, seed 1; `picks2/` and `s2/` the picked cards,
  1,500 more games, seed 2; `lands/` both lists' nonbasic lands against a basic, 12,000
  games per opponent set (the lands stage ignores the seed).
- `BINARY_<stage>.txt`: commit, compiler and checksums of the binaries each stage ran on.
- Rows: `research/data/results.tsv`, kind card_value, commit 85cb126, sim 14.
- Stages 1 and 2 done 5 Dec (runs 47562154645, 47571142756): 14,110 and 6,868 values; lands
  run 47562202418 (side branch). The export agrees with the version-12 values within noise
  (per-value z: mean -0.03, sd 0.87; 4 of 14,110 beyond 3), but scored 0.3 to 0.5 points
  below them on the builder benchmark on four seeds, and the two pooled scored about a point
  above either (`research/data/builder_bench_v14/`): the values are limited by games.
- `picks3/` and `s3/`: stage 3, every card of stage 1 again, 1,500 games, seed 3, so every
  value rests on at least 2,000 games on this one simulator.
- Stage 3 done 6 Dec (run 47584803144): 14,110 values. The export pools stages 1, 2 and 3
  (`export_values.py --commit 85cb126 --sim 14`): every value on at least 2,000 games, the
  6,868 stage-2 picks on 3,500. Builder benchmark against the version-12 values, all on the
  version-14 code, four seeds: +1.89, +2.04, +2.44, +1.64 points (`builder_bench_v14/`).
