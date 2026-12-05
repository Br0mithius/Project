# Per-commander card values on the merged rules (SIM_VERSION 10, started 5 Dec 2026)

The campaign of `campaign_6a0cd97` played again on the code of main after the rules
cross-check merge (e1ce5a3, `SIM_VERSION` 10), because every earlier value is stale on it.
Same plan (`research/ROADMAP.md`, "Card values by commander"), same tool
(`examples/measure_commander`), same 22 decks, same stage rules (`tools/stage2_pick.py`).

- **Frozen inputs, in the repo**: `inputs/data` (cards, peer field, the Session 5 rules and
  table), `inputs/decks` (one file per deck: the owner's two tested lists, the eight league
  stand-ins from `league_data/decks`, the twelve blocks of `data/peer_field.txt`),
  `inputs/DECKS.txt` (order and per-deck options; Javi's deck is measured in its played
  colours, `--colours WBG`). `inputs/SHA256SUMS` is checked before every run.
- **Where it runs**: GitHub runners, one job per deck (`.github/workflows/campaign.yml`).
  A stage is started by hand (workflow dispatch on the branch; stage 1 was started by a push
  of `research/tools/campaign/RUN` before the workflow became dispatch-only) and reads
  `research/tools/campaign/RUN`; the binary is
  built once at the commit named there (`BINARY_s<stage>.txt` records commit, compiler and
  checksum) and results are committed back to the branch by the workflow. A stage that
  stopped can be started again: cards already in a deck's file with the same seed are skipped.
- `s1/<deck>.tsv`: stage 1, every nonland league card legal in the deck's colours, 500
  games, seed 1. `picks2/<deck>.txt` and `s2/<deck>.tsv`: stage 2, the picked cards, 1,500
  more games, seed 2.
- Rows go in `research/data/results.tsv` (kind card_value, commit e1ce5a3, sim 10).
- Stage 1 ran on 5 Dec (GitHub run 47461483176, about 85 minutes for the slowest deck, most
  under 25): 14,110 values, in the results table as commit e1ce5a3, sim 10, stage 1. Checked
  the same on two machines: the first 329 values of owner_Thanos_S5 from a cloud-box build
  are identical to the runner's.
- **Screening only.** The rules work moved the code to `SIM_VERSION` 11 the same day and a
  further batch follows, so these values are not exported. Once that batch has merged, the
  campaign is played again on the final commit (new folder, inputs re-frozen if data changed).
