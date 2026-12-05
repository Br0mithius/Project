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
