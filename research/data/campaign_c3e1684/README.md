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
