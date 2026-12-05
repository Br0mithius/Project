# Engine baselines (roadmap item F1)

Fixed measurements of the engine and bots, taken before speed and pilot work starts, so later
changes have something to be compared with. Raw output of every run is in the dated folder.

Re-run everything: `research/baselines/run_baseline.sh <out dir>` from the repo root (about
30 minutes on 4 cores after the build; `SKIP_TESTS=1` and `SKIP_SPEED=1` skip those parts).
One run by hand: `cargo run --release --example baseline -- <data dir> <games> [--seed N]
[--threads T] [--hero <deck>] [--peer] [<deck>...]` (`examples/baseline.rs`). The data dir is
`data/*` plus `research/s5_setup/*` (or `s6_setup`) copied into one folder.

Each game seats four different decks from the pool in shuffled seats; with `--hero` that deck
plays every game in a rotating seat. Game `g` plays on a seed derived from the run seed and `g`,
so the results do not depend on the thread count or the machine. Every run prints a checksum of
all its results: **the same commit, seed and arguments must print the same checksum**, and a
different checksum after a change means the change altered play.

## 2026-12-05, commit 2250976 (pre-merge: before the rules-fix merge and SIM_VERSION 10)

Machine: cloud container, 4 cores, Intel Xeon 2.10 GHz, rustc 1.97.0, release profile (LTO).
SIM_VERSION 8 code, standard bots (`exp::ADOPTED`), 40 life, 25-round limit.

### Tests

`cargo test --release --lib`: 587 passed, 0 failed, 2 ignored (61.6 s; build 3 min 15 s).
`deck_check` on the ten files in `league_data/decks/`: all ok.

### Speed (one thread = one core, nothing else running)

| Pool | Games | Seed | Games/min per core | ms/game | Mean rounds | Round-limit games |
|---|---|---|---|---|---|---|
| League decks (S5 Thanos + 8) | 10,000 | 20261205 | 6,506 | 9.22 | 14.81 | 1.46% |
| League decks | 10,000 | 2 | 6,519 | 9.20 | 14.88 | 1.46% |
| League decks | 10,000 | 3 | 6,612 | 9.07 | 14.85 | 1.48% |
| Peer field (12 decks) | 10,000 | 20261205 | 3,818 | 15.71 | 18.12 | 4.90% |

Four threads, league decks, seed 20261205: 26,346 games/min (6,586 per core; scaling is
linear) and the same checksum as the one-thread run (`f3c995303d09e756`).

Reading: the current rule-based bots already play 3,800 to 6,600 games a minute per core,
above the 2,000 target. That target is for the stronger searching pilot, which will cost many
times more per decision; this is the budget it starts from. Peer-field games are 1.7x slower
(longer games, bigger boards).

`sim_bench` (the older timing tool the roadmap names) stops with an index error on this data
folder: it finds no commander candidates under `Rules::default()`. Not fixed here.

### Win rates: the owner's Thanos lists (20,000 games per row, 4 threads)

Thanos plays every game; three opponents are drawn from the pool. 25% is an even table.

| List | Opponents | Seed 20261205 | Seed 2 | se |
|---|---|---|---|---|
| Session 5 | the 8 other league decks | 75.07% | 75.77% | 0.31 |
| Session 5 | next table (Drake, JD, Will) | 66.98% | 67.88% | 0.33 |
| Session 5 | peer field (12 decks) | 37.44% | 37.21% | 0.34 |
| Session 6 singleton | the 8 other league decks | 73.65% | 74.41% | 0.31 |
| Session 6 singleton | next table (Drake, JD, Will) | 65.66% | 65.75% | 0.34 |
| Session 6 singleton | peer field (12 decks) | 33.43% | 33.72% | 0.33 |

The peer-field figure matches STATE.md (34-38%). STATE.md's 74-77% "against the table
stand-ins" matches the 8-deck league row here; against only the three decks of the next table
this tool gets 66-68%, mostly because JD's deck (the strongest stand-in) is then in every game.

### Win rates: every league deck (round robin, 40,000 games, seed 20261205)

Four of the nine decks each game, so each deck sits in about 17,800 games (se 0.2 to 0.4).

| Deck | Commander | With S5 Thanos | With S6 Thanos |
|---|---|---|---|
| Brom | Thanos, the Mad Titan | 75.34% | 72.93% |
| JD | Nick Fury, Agent of S.H.I.E.L.D. | 38.03% | 38.97% |
| Thomas | Thorin Oakenshield | 24.43% | 24.79% |
| Will | Smaug, Wicked Worm | 22.77% | 23.06% |
| John | Elrond, Moon-Reader + The Prismatic Piper | 20.54% | 20.81% |
| Drake | Tatyova, Benthic Druid | 17.55% | 17.82% |
| Javi | Super-Skrull | 12.73% | 12.92% |
| Andrew | Gandalf, Goblins' Bane + The Prismatic Piper | 6.81% | 6.79% |
| Spencer | Ramos, Dragon Engine | 6.78% | 6.91% |

Caveats: several of these files are stand-ins built from descriptions (Javi and John low
confidence, per STATE.md), and Andrew's and Spencer's decks win under 7% of four-player
games, which is low enough to check whether the bots pilot them badly rather than the decks
being that weak.

### Win rates: peer field (round robin, 40,000 games, seed 20261205)

Storm, Windrider 35.76, King T'Challa 32.74, Kwia Vigorbloom 30.50, Thanos 30.17, Bard, King
of Dale 29.35, The Mighty Thor 27.47, Black Widow 23.02, Vraska 22.14, Bard the Bowman 21.80,
Bilbo 18.42, Elenda 17.07, Bifur 11.60 (se about 0.4).

### Seat order

The first seat wins more: 27.0 / 25.3 / 24.4 / 23.2% by seat in the league round robin. Seats
are shuffled or rotated in every run, so no deck benefits.

### Builder benchmark and coverage

`builder_bench <data> 1000`: 44-deck panel, mean win rate 25.37% (table 30%, peer field 70%);
4 min 57 s on 4 cores.

`sim_coverage`: 1,277 cards; of the 271 kinds of effect, special rule, trigger, condition and
keyword the parser reads, 215 are played exactly, 54 approximately and 2 have no effect
(copying abilities from the graveyard, loyalty abilities at instant speed).
