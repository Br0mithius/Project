# Per-commander card values campaign (started 4 Dec 2026)

Plan: `research/ROADMAP.md` ("Card values by commander"). Tool: `examples/measure_commander`
(table 30% / peer field 70% measured apart, both kept), stage-2 picks by
`research/tools/stage2_pick.py` (rules fixed before data), run by
`research/tools/campaign/run_campaign.sh`. Data folder: the frozen copy `odata` (checksums in
`research/other_decks/checksums_start.txt`; Javi's and John's stand-ins as in
`league_data/decks` from accfa3e / fbb98d1).

- `s1/<deck>.tsv`: stage 1, every nonland league card legal in the deck's colours, 500 games
  (seed 1). `s2/<deck>.tsv`: stage 2, the picked cards, 1,500 more games (seed 2).
  `picks/<deck>.txt`: what stage 2 measured and why (rules in stage2_pick.py).
- Simulator: the code of 6a0cd97 (the adopted bot rules; SIM_VERSION constant still 8, version 9
  when these values ship). Binaries: league_Andrew, peer_Bilbo, league_Drake ran on
  measure_commander built at 6a0cd97; every later deck on the one built at e9dd075, whose
  simulation code is identical (the diff to 6a0cd97 is the builder's land choice, unused here,
  and the `--colours` option). From the deck after owner_Thanos_S6 on (and all of stage 2),
  the binary built at 3b5b848: same simulation for every seat (the bot-rule candidates added
  since are off unless a seat sets them), and the deck's own spells played in the first chunk
  only (`simvalues::measure_opts`) - checked identical to the e9dd075 binary on 153 values over
  two chunks (Storm deck, seed 1, 20 games each).
- league_Javi is measured in its played colours (`--colours WBG`): Super-Skrull's identity is
  WUBRG but the deck's mana is black-green-white.
- All rows are in `research/data/results.tsv` (kind card_value, commit 6a0cd97, stage 1/2).
