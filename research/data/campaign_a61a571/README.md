# Per-commander card and land values on SIM_VERSION 21 (11 Dec 2026)

Played on main at a61a571 (PR 94: the table treats our seat as its archenemy, focus 1.5; on top
of PR 93's rebuilt Will and Drake stand-ins). Same decks and recipe as `campaign_bd64a7a`, new
game seeds (61, 62, 63).

- `inputs/`: `campaign_bd64a7a/inputs` with three files refreshed from the repo at a61a571:
  `data/table.json` (from `research/s5_setup/table.json`), `decks/league_Will.txt` and
  `decks/league_Drake.txt` (from `league_data/decks/`). Every other file still matches its source
  (`data/`, `research/s5_setup/`, `league_data/decks/`, `league_data/brom_pool_after_round4.txt`).
  `SHA256SUMS` regenerated.
- `s1/` every legal nonland card, 500 games, seed 61; `picks2/`, `s2/` picked cards, 1,500 more,
  seed 62; `picks3/`, `s3/` every card again, 1,500 more, seed 63; `lands/` both Thanos lists'
  lands, 12,000 games per opponent set.
