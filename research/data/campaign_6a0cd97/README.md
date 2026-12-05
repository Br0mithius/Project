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
- Stage 2 first started 4 Dec 18:33 and stopped at once: the picker divided by a zero se
  (Spencer's deck: Vampire Gourmand and Venom Connoisseur changed none of 500 games). Fixed
  (`results.pooled` floors an se at 0.1) and restarted 18:35 with the same rules: 5,685 picks
  over 22 decks ((a) 5,577, (b) 550, (c) 45; a card can meet several).
- Reading the values: they are win-rate points in that deck, so a deck that rarely wins
  (Spencer's stand-in: mean peer-field se 0.38 against 1-2 elsewhere) shows every card
  close to 0. Part of the between-deck spread is this scale, not the card.
- 5 Dec 04:5x: the session's worker restarted during league_Spencer's stage 2 and stopped every
  job. Relaunched; `measure_commander` skipped the 319 values already written and measured the
  other 156 (the same seed family; the resumed cards restart at chunk 0, so they share the
  first chunk's games). No row is duplicated (`results.py check`).
- `r1/<deck>.tsv` (5 Dec): Iron Man Armor and Extravagant Replication in every deck on the
  code with ANIMATE_ATTACHED and COPY_LEGEND adopted (binary built at 6ec2ff8, then ab4f970 for
  the last decks - same simulation), 2,000 games, seed 3. In the results table as stage r1:
  they replace those two cards' stage 1-2 rows in the generated views and the export.
- `r2/<deck>.tsv` (5 Dec): Way of the Deathbringer, The Ten Rings, Uncover the Moon-Letters,
  Balin, Loremaster and Way of the Cryomancer in every deck on the code with ACT_PAY,
  DRAW_ENGINE_DECK, MAY_DRAW_X, WHEEL_HAND and COPY_NEXT_CAST adopted (63f7f73), 2,000 games,
  seed 4. `r3/<deck>.tsv`: Balin again after WHEEL_HAND was refined (560b7ad, same seed). For
  a card with several re-measure stages the latest one is used.
