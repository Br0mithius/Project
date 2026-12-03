# Other decks' perspective: audit plan (3 Dec 2026)

Goal: test the app and the simulator from the seat of decks other than Thanos (the eight
league stand-ins, peer-field decks, and freshly auto-built commanders), find rule errors,
bot misplays, rating errors and app bugs, and fix them without disturbing any result that
is already measured.

## What must not move (protected data)

| Data | Why | Rule |
|---|---|---|
| `data/sim_card_values_default.tsv` (SIM_VERSION 8, Thanos rows pooled 3 Dec) | the app's card values | never edited by this audit; replaced only by a full re-measure after a batch (below) |
| `data/peer_field.txt`, `league_data/table.json` | every win rate is measured against them | not re-tuned or rebuilt here; candidates are noted only |
| Tested lists `league_data/decks/Brom - Thanos *` | the owner's locked deck | read-only |
| `research/data/*` from earlier runs | evidence behind STATE/FINDINGS | append new files, never overwrite |
| Scratch data folder `now` (used by Thanos tests) | earlier results reproduce from it | not used here: the audit has its own copy, `odata`, with checksums recorded at the start |

## How data is collected

- Each run records: commit hash, data folder checksum, seed, game counts, command line.
  Raw logs stay in the scratchpad; summaries and the evidence lines they rest on go to
  `research/other_decks/`.
- Collection is read-only with respect to the code: no code change while a collection batch
  runs, so every report in a batch comes from the same simulator.
- Tools: `card_play` (per-card statistics; statistics never change the game), `sim_audit` /
  `sim_log` (full logs), `write_builds` / `compare_builds` / `opt_run` (app flows),
  `human_fuzz` (Play tab), `msh-cli` commands.

## How it is read

- `card_play` flags are screens, not findings. A finding needs a log line and the card's text
  (data/cards.json, rulings) that contradict each other, reproduced on a second seed.
- Verdicts: RULE ERROR (engine does something the rules forbid), MISPLAY (legal but clearly
  wrong choice), RATING (the bot's value of a card is off), APP BUG (builder, optimiser, UI,
  crash, illegal deck), OK, NOT SEEN.
- Counting: per game, not per event (a card cast five times in one game is one game). Rates
  are compared between decks only on the same opponents and seeds.
- The stand-in decks are reconstructions: they are audited for whether the engine plays them
  correctly, not used to say how strong the real opponents are.

## How findings are used

1. RULE ERROR: fixed when the text is unambiguous. Fixes are batched.
2. MISPLAY / RATING: a candidate rule behind an `exp` flag, judged like every bot rule (paired
   win rate, one seat then every seat; must hurt no deck it can touch, Thanos lists included).
3. APP BUG: fixed directly if it does not change how games play (builder legality, UI, crash).
   Builder changes are judged on the builder benchmark and both Thanos gates.
4. After a batch of game-changing fixes: tests, `probe_snapshot` check, SIM_VERSION bump,
   card values re-measured, then the confirmed swaps of both tested lists re-checked on fresh
   games. If any confirmed swap no longer holds, the owner is told before anything else.
5. Each finding goes in `research/audit/other_decks_audit.md` (card, verdict, evidence,
   commit); a dated FINDINGS entry and a STATE update close each batch.
