# Where everything stands (25 Dec 2026, SIM_VERSION 93)

One page of what is true now. Dated evidence: `FINDINGS.md` (to 15 Dec) and the version log in
`src/playtest/simvalues.rs` (one entry per SIM_VERSION, to today). What is left: `ROADMAP.md`.
Current numbers: `python3 research/tools/scoreboard.py`. The page this replaces, with the
history of the card-value campaigns to 12 Dec, is `audit/state_2026-12-11.md`.

## The league and the owner's deck

- 75-card singleton (commander included) from Session 6 on (`league_75_singleton_2026-12-11.md`).
  Session 6 was planned for 17 Dec and was not played, so no real 75-card game exists yet.
- The owner's list: `league_data/decks/Brom - Thanos 75-card singleton (Dec 24).txt`, five swaps from the
  Dec 17 list, his choice on 24 Dec (`TRADE_TARGETS.md`: on SIM 96 about 4 points
  ahead at his table and 2 behind on the stress test). The Dec 17 file stays as the fixed deck that tests, speed checks and the scoreboard use. The
  60-card Session 5 and 6 lists in the same folder are history.
- The Dec 17 list wins about 44% of simulated games at his table mix and about 22% on the stress test (SIM 72,
  `research/tools/pods/`), with the table aiming at Thanos more than at the others. Before SIM 72 it was
  about 19%, against opponents holding cards they do not own. It is not a prediction: the sim's Will is
  weaker than the real one (`opponent_decks_2026-12-23.md`).
- Trade advice: `TRADE_TARGETS.md`, the SIM 96 section (26 Dec).
- Real results: 8 logged games, the last on 10 Dec (`league_data/real_games.tsv`). All are
  60-card games the simulator was fitted to, so it is unchecked on games it hasn't seen.

## The simulator

- Rules: 1,282 of the 1,284 cards in the database play exactly as printed by the project's own
  audit (`sim_coverage`). The other two (Echo, Perceptive Prodigy; Scientist Supreme of A.I.M.) are
  played approximately: the bots don't copy an ability that is still on the stack.
- Targets and modes are chosen as a spell or ability goes on the stack (SIM 38-60), and the pool's
  cards were tested against their printed text (SIM 61-70).
- Speed: SIM 69 was about 20% slower than SIM 38, because the target-announcement code searched
  rules text during play. PR 237 (23 Dec) fixed it: 61.7M instructions a league game, against 88.1M at
  SIM 69 and 76.3M at SIM 38. The floor is 2,000 games a minute on one thread.
- The CI speed gate also times each pull request against a fixed older version
  (`metrics/speed_reference.txt`). Until 23 Dec it compared the base build with itself, so no speed
  verdict on a pull request before that date means anything.

## The bots

- Rules on by default: `exp::ADOPTED` in `src/playtest/ai.rs`, each with its numbers beside it. The
  biggest are the learned ones: since `LEARNED` (SIM 87) a small network picks the play before combat,
  retrained on games played to their end in SIM 93 (`ai/learned-pilot.md`). In SIM 94 a second one,
  `ATTACK_NET`, picks the attack, taught again on the new bots' games in SIM 96 (`ai/learned-attacks.md`); in
  SIM 97 a third, `BLOCK_NET`, picks the blocks (`ai/learned-blocks.md`).
- `pilot_vs_ref_pts` (gain over the SIM 22 pilot) was +0.26 +- 0.04 at SIM 38, reviewer's seeds.
- Rules judged one decision at a time are near their ceiling; habits kept up all game (creatures
  first, SIM 78) and the learned pilot were not.

## Card values and the builder

- `data/sim_card_values_default.tsv` holds values measured on SIM 30 and older. The app uses them
  as a labelled fallback and counts none as current. The SIM 32 campaign was measured and not
  shipped: it failed the Thanos gate (`FINDINGS.md`, 14 Dec).
- Table: `league_data/table.json`, rebuilt at SIM 72 from the cards each opponent can own (what is
  known and guessed: `opponent_decks_2026-12-23.md`); field: `data/peer_field.txt` (rebuilt at SIM 32).
  No planeswalkers in either. The opponents' real lists are not available.

## Builds

- Every push to main builds Windows, Linux and macOS zips (`latest` release) and the web app.
- CI: tests, checked build, mixed tables, wasm, and the speed gate on pull requests.
