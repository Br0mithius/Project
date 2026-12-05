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

## Comparing two commits: the speed gate

`research/baselines/speed_compare.sh <base ref> [<new ref>]` (new ref: `HEAD`) builds `baseline`
at both commits and prints a Markdown table for the pull request:

- **Instructions per game** (valgrind), league decks and peer field, with deck loading
  subtracted. The same binary gives the same count to about 0.01% however busy the machine is,
  so this is the number to quote for a speed change and to gate on. Wall-clock time in the cloud
  varies by 5 to 15% between runs and can't resolve a few per cent.
- **Whether play is identical**: `baseline --log-hash` on 10,000 league and 10,000 peer-field
  games (every line of every log) and the result checksums of the same games played without
  the log. A speed change must print "Play is identical". Fewer games is not proof: 500 league
  games missed PR 8's rules change and 1,500 missed PR 6's.
- **Wall-clock games a minute**, as a second check that is required for any claimed speedup
  (instruction counts understate library calls: one change counted 7% fewer instructions and
  ran 8% slower). The order of the two binaries swaps each repeat (A B, B A, ...), because on
  a shared machine the one that runs first can differ by more than the effect; quote the
  result as a range.

As a gate, the exit status says whether the change passes: `GATE=1` exits 2 unless play is
identical and 3 when instructions per game rise by more than 1% on either pool
(`REQUIRE_SAME=1` and `MAX_RISE=<per cent>` set the two separately, for example `MAX_RISE=2`
alone for a rules step with a 2% budget). A failed build, a crash or a missing valgrind count
stops it with exit 1 and the error output, never with a number.

Both refs must be committed. Builds are kept by commit and compiler version in
`target/speed_compare/` (about 900 MB with the shared build directory; delete it freely).
About 20 minutes on 4 cores when both commits need building. `GAMES`, `HASH_GAMES`,
`WALL_GAMES`, `REPS`, `SKIP_WALL=1` and `SKIP_HASH=1` change what it runs (see the script's
header).

Example (main before and after the rules-text speedup, PR 13, with the stack step S1 between
them): 88.9 to 68.4 million instructions a league game (-23.1%), 201.6 to 144.3 million a
peer-field game (-28.4%); wall-clock 1.24 and 1.27 times the games a minute.

## 2026-12-05, commit 2db762d (current main: rules fixes merged, SIM_VERSION 10)

Raw output: `2026-12-05_2db762d/`. Same machine, commands and seeds as the pre-merge section
below, which is kept for comparison. **This is the baseline to compare against from now on.**

### Tests

`cargo test --release --lib`: 631 passed, 0 failed, 2 ignored (65.0 s). `deck_check` on the
ten league deck files: all ok.

### Speed (one thread = one core, nothing else running)

| Pool | Games | Seed | Games/min per core | ms/game | Pre-merge games/min | Checksum |
|---|---|---|---|---|---|---|
| League decks (S5 Thanos + 8) | 10,000 | 20261205 | 6,028 | 9.95 | 6,506 | 4510469a989c9d12 |
| League decks | 10,000 | 2 | 6,051 | 9.92 | 6,519 | e998ab3566842dce |
| League decks | 10,000 | 3 | 6,163 | 9.74 | 6,612 | b111e991a27fcd30 |
| Peer field (12 decks) | 10,000 | 20261205 | 3,399 | 17.65 | 3,818 | f1579ee0bb23a12d |

Four threads, league decks, seed 20261205: 24,111 games/min, same checksum as one thread.
`sim_bench <data> 2000` (fixed): 7.93 ms/game (peer King T'Challa against the simulated league).

Against the pre-merge runs, games are 7% slower on league decks and 11% slower on the peer
field (same machine, runs an hour apart, nothing else running). Treat this as a hint, not a
measured regression: timing on this shared cloud machine varies about 4% from run to run
(the independent review's repeat; the three seeds within one run agree to 2%), so the league
figure is close to noise and only the peer-field figure is clearly outside it. Still 1.7 to 3
times the 2,000 a minute target per core with the current rule-based bots.

### Where the time goes (callgrind, 150 league games, `profile_callgrind.txt`)

Instruction counts, so shares are approximate for wall time.

1. **Rules-text substring searches at play time: about 25 to 30%** (`StrSearcher::new` 19.4%
   inclusive plus the two-way search and `is_contained_in`; `memcmp` 2%). Card text is matched
   with `.contains("...")` during games instead of once when the deck is compiled. About half
   of it is inside `Game::recalc` (9.9%).
2. **`Game::recalc` 40.7% inclusive, 8% self**: the whole board's continuous effects are
   recomputed from scratch; 30.7% arrives through `Game::sba` (state-based actions), which is
   called after nearly every step.
3. **The bot's main phase 56% inclusive** (`ai::main_phase_inner`), of which `ai::options`
   (listing what can be cast or activated) is 19.7% and `plan_payment` 7.9%.
4. Combat 18.8% (attack choice `declare_attacks_mid` 7.5%).
5. `Trig::eq` 3.3% self (trigger kinds compared field by field), `Game::sources` 7.2%
   inclusive, `abilities_of` 1.8% self.
6. Memory allocation about 6% (`malloc`, `free`).

First targets for the speed work: move text matching into compiled flags, and make `recalc`
run only when the board changed.

### Win rates: the owner's Thanos lists (20,000 games per row, 4 threads)

| List | Opponents | Seed 20261205 | Seed 2 | se | Pre-merge (same seeds) |
|---|---|---|---|---|---|
| Session 5 | the 8 other league decks | 74.20% | 74.36% | 0.31 | 75.07 / 75.77 |
| Session 5 | next table (Drake, JD, Will) | 67.03% | 67.44% | 0.33 | 66.98 / 67.88 |
| Session 5 | peer field (12 decks) | 35.58% | 36.66% | 0.34 | 37.44 / 37.21 |
| Session 6 singleton | the 8 other league decks | 72.27% | 73.01% | 0.32 | 73.65 / 74.41 |
| Session 6 singleton | next table (Drake, JD, Will) | 64.87% | 64.80% | 0.34 | 65.66 / 65.75 |
| Session 6 singleton | peer field (12 decks) | 32.80% | 33.28% | 0.33 | 33.43 / 33.72 |

The rules fixes cost both Thanos lists about 1 point almost everywhere (a little more than
the noise; the games are not paired across engines, so treat each difference as +- 0.5).

### Win rates: every league deck (round robin, 40,000 games, seed 20261205)

| Deck | Commander | With S5 Thanos | Pre-merge |
|---|---|---|---|
| Brom | Thanos, the Mad Titan | 74.33% | 75.34 |
| JD | Nick Fury, Agent of S.H.I.E.L.D. | 38.51% | 38.03 |
| Thomas | Thorin Oakenshield | 24.98% | 24.43 |
| Will | Smaug, Wicked Worm | 22.61% | 22.77 |
| John | Elrond, Moon-Reader + The Prismatic Piper | 20.36% | 20.54 |
| Drake | Tatyova, Benthic Druid | 16.61% | 17.55 |
| Javi | Super-Skrull | 14.14% | 12.73 |
| Andrew | Gandalf, Goblins' Bane + The Prismatic Piper | 6.82% | 6.81 |
| Spencer | Ramos, Dragon Engine | 6.63% | 6.91 |

With the Session 6 list in Thanos's place: Thanos 72.22% (`wr_league_roundrobin_s6.txt`).

Peer field round robin: Storm 34.13, King T'Challa 32.14, Kwia 30.40, Bard, King of Dale
29.50, The Mighty Thor 28.80, Thanos 28.68, Black Widow 22.92, Vraska 21.60, Bard the Bowman
21.25, Elenda 20.07, Bilbo 19.52, Bifur 11.06.

### Builder benchmark and coverage

**`builder_bench <data> 1000`: the 44-deck panel's mean win rate fell from 25.37% to 12.25%.**
Cause, confirmed by the independent review: the measured card values in
`data/sim_card_values_default.tsv` are stamped SIM_VERSION 8 and `simvalues.rs` only reads
rows of the current version (10), so auto-build runs without any measured values. With the
rows re-stamped to 10 the panel is back at 25.59%. The app's auto-builds are that much weaker
until the values are re-measured on the current engine (re-stamping is only a check: the
values themselves were measured on the old rules).

`sim_coverage`: unchanged (215 exact, 54 approximated, 2 no effect, of 271 kinds).

## 2026-12-05, commit 2250976 (pre-merge: before the rules-fix merge and SIM_VERSION 10)

Raw output: `2026-12-05_2250976/`.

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
folder: the repo's `data/collection.txt` is empty, so it finds no commander to build. Fixed
afterwards (it then times the first peer-field deck).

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
