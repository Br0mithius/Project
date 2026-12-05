# Per-commander card values on the final rules batch (SIM_VERSION 12, 5 Dec 2026)

The values the app ships. Played on main at c3e1684 (`SIM_VERSION` 12: the rules
cross-check, its open items and the state-based-action batch). Plan as in
`research/ROADMAP.md` ("Card values by commander"); tool `examples/measure_commander`;
stage-2 picks by `research/tools/stage2_pick.py`. How it runs (GitHub runners, one job per
deck, started by hand, results committed to the branch): `../campaign_e1ce5a3/README.md`.

- `inputs/`: the same 22 decks and data as `campaign_e1ce5a3` (the repo's files had not
  changed; `SHA256SUMS` is identical), checked before every run.
- `s1/<deck>.tsv`: every nonland league card legal in the deck's colours, 500 games, seed 1.
  `picks2/<deck>.txt`, `s2/<deck>.tsv`: the picked cards, 1,500 more games, seed 2.
- `BINARY_s<stage>.txt`: commit, compiler and checksum of the binary each stage ran on.
- Rows: `research/data/results.tsv`, kind card_value, commit c3e1684, sim 12.
- Done 5 Dec: stage 1 14,110 values (run 47472352135), stage 2 4,972 values (run
  47479602734; picks: (a) 4,838, (b) 550, (c) 31). Exported to
  `data/sim_card_values_default.tsv` with `export_values.py --commit c3e1684 --sim 12`.
  Builder benchmark 25.29% (old values) -> 37.74% (`research/FINDINGS.md`, 5 Dec).
- `lands/`: both Thanos lists' nonbasic lands against the deck's most common basic
  (`examples/measure_lands`, 24,000 games each: 12,000 table, 12,000 peer field, blended
  30/70), measured on 5 Dec on a cloud-box build of c3e1684 (binary sha256 11a0ef55...c57214).
  Data folder: `inputs/data` plus `lands/collection.txt` (= `league_data/
  brom_pool_after_round4.txt`; no owned land outside either list). `export_values.py` puts
  these rows in the shipped file in place of the version-8 ones.
- Lands stage in the workflow (added after the first, cloud-box land run): `RUN` with
  `stage=lands`, `games=12000` runs `measure_lands` for the decks of `inputs/LANDS.txt`
  (deck and row label) with `inputs/collection.txt` as the owner's pool, and commits
  `lands/<deck>.tsv`, `lands/<deck>.txt` and `BINARY_lands.txt`. Run once on this campaign
  to check it against the cloud-box result. The lands stage ignores `seed` in `RUN`
  (`measure_lands` plays on its own fixed seeds), and `games` there is per opponent set.
