# Simulator speed: the two structural options

Written 2026-12-05 at the end of the speed thread (PRs 13, 15, 25, 28, 29, 30). Speed work is
paused after PR 30. This note records what is left, so a later thread can start from it.

## Where things stand

Against the PR 7 engine (2db762d), instructions per game are down about 39% on league decks
(94.5M to 57.9M) and 44% on the peer field (182.4M to 101.8M). By the clock that is roughly
6,600 games a minute per core on league decks and 4,100 on the peer field, against a floor of
2,000. All of it is identical play, proven by `research/baselines/speed_compare.sh`.

Small trims have stopped paying. PR 30's engine changes cut 2% of instructions and the
order-balanced clock could not see it. The cost that remains is spread thin, and the two
largest pieces can only shrink through a change in structure.

Profile shares below are inclusive, from callgrind on 60 peer-field games after PR 29. They
overlap (recalc runs inside sba, sba runs inside the main phase), so they do not add up.

| Piece | Share |
| --- | --- |
| `ai::main_phase_inner` | 49% |
| `Game::recalc` (of which `recalc_run` 18%, `RecalcInputs::sync` 5%) | 26% |
| `Game::sba` | 21% |
| `ai::options` (of which `sources` and `plan_payment` about 10% each) | 20% |
| `ai::declare_attacks_*` | 12% |
| malloc, free, realloc | about 6% |

The expected gains below are estimates read off these shares. Nothing here has been built or
measured.

## Option A: do not re-list the bot's options after every action

**Today.** The main phase loop in `ai::main_phase_inner` calls `options(g, p, post)` from
scratch on every pass: it lists every castable card and usable ability, plans a payment for
each, scores them, takes one, and starts over. Most of the list is the same on the next pass.

**Change.** Keep the list between passes and refresh only what the last action could have
changed. Two ways, in order of risk:

1. *Keyed reuse.* Cache each candidate's result (castable, payment, score) under the inputs it
   read: the card, the mana sources, the board facts the scorer consults. Reuse an entry when
   its inputs are unchanged. PR 29's `SourcesMemo` is this idea inside one `options` call; this
   extends it across calls.
2. *Dirty flags.* Have each action report what it touched (mana pool, hand, board, stack) and
   re-score only the candidates that depend on it.

**Expected gain.** `options` is 20% of the run. If half to two thirds of candidate work is
reused, that is 10 to 13% fewer instructions. The clock gain is likely smaller, as PR 30 showed
for this same code.

**Risk.** Medium to high for identical play. Scores read a great deal of state (the whole
board, opponents, experiment flags), and one missed input changes a pick, which changes a game.
The gate would catch it, as would a verify feature that re-lists from scratch and compares (the
pattern `verify-recalc` uses). The larger cost is upkeep: `ai.rs` is where the pilot thread
works every day, and every new scoring rule would have to declare what it reads. A missed
declaration is a silent stale score unless the verify build runs in CI.

**Conflicts.** The pilot thread (proposals P1 to P5) edits `options` and its scorers. This
should not start while that work is in flight.

## Option B: incremental recalc

**Today.** `Game::recalc` rebuilds every permanent's characteristics from printed values
through all continuous effects. PR 25 skips the whole run when nothing it reads has changed,
which removes about half of the calls. The other half still rebuild the whole board, and the
check itself (`RecalcInputs::sync`) costs 5%.

**Change.** Recompute only the permanents an event can affect. Each continuous effect would
record what it depends on (which permanents, which counts, which zones), and a change would
mark only its dependents. Permanents with no dependency on the change keep their values.

**Expected gain.** `recalc_run` is 18% and `sync` 5%. Most runs follow a change to one or two
permanents on a board of twenty or more, so a good version could remove most of that: 12 to 18%
fewer instructions. This is the larger of the two.

**Risk.** High. Continuous effects depend on each other (CR 613.8), and "creatures you control
get +1/+1 for each artifact" style effects depend on counts across the board, so the
dependency sets are wide and easy to get wrong. A wrong set is a stale power or ability, the
kind of bug that passes unit tests and shifts win rates. `verify-recalc` already compares a
full rebuild against the skip; it would do the same for a partial rebuild, and that check must
stay in CI.

**Conflicts.** This is the same code the stack and layers thread is rebuilding (the layer
system in `research/design/stack_priority_layers.md`). Incremental recalc should be designed
into that layer system, not bolted onto the current one. Doing it first would be done twice.

## Recommendation

Neither is needed for the 2,000 floor. If the searching pilot later needs more headroom:

1. Wait for the layers work to land, then do B as part of it, with dependency sets as a
   first-class part of each layer effect and `verify-recalc` extended to partial rebuilds.
2. Do A only once the pilot's scoring has settled, starting with keyed reuse of payment plans
   (the least state-dependent part) and measuring before going further.

For a searching pilot specifically, a third lever comes before either: search has to copy the
game state many times, and `Game` does not implement `Clone` today. The pilot first needs a
cheap way to copy a game, and the allocator's share (6% today) would grow with every copy.
Measure a prototype search before choosing.

## Smaller items left

- Text searches on `ctx.text` in `apply_inner` and `candidates_all`, and one closure in
  `cast_inner` (rules thread's area). Making `Ctx.text` an `&AbText` would let them use `has!`.
  About 5% of instructions, clock gain unproven.
- The source list is cloned on every `SourcesMemo` hit. Not profiled as a cost.

## Copies of a game (23 December 2026, SIM 70)

The third lever above is done: `src/playtest/copy.rs`. `Game::copy_into` takes about 4
microseconds (peer field, release build, one cloud core), because a copy is written over an
earlier one and nearly nothing is allocated. `Game::play_on` carries on from a main phase to
the end of the turn, a number of turns, or the end of the game; where the turn is
(`TurnAt`) is part of the state, since the calls a turn runs in can't be copied.

What a play-out costs (`examples/copy_bench --time`, 835 positions of 15 peer games):

| Play-out | Time |
| --- | --- |
| to the end of the turn | 0.25 ms |
| 4 turns, one round | 1.7 ms |
| 8 turns | 3.0 ms |
| the whole game | 13 ms |

So the copy is about 0.2% of a one-round play-out, and a searching bot's budget is
spent on ordinary play: options A and B above are what would make it cheaper.

Proof that a copy is exact: `examples/copy_bench <data dir> <games>` plays copies on and
compares the ends; `--features verify-copy` swaps a copy in before every main phase action,
and `baseline --log-hash` must write the same file with and without it.

## What a board reads (23 December 2026, SIM 70)

`recalc` used to run again whenever anything it could possibly read differed: a drawn card or
a spell being cast forced a run on every board (28% of the runs, 100 peer games). Each card now says what
its static abilities read apart from permanents (`SimCard::static_reads`: whose turn it is, life
totals and enduring stories, or the rest), and only what a card in play reads is compared.
On most boards the 60-odd inputs aren't looked at. A new `Cond` doesn't compile until
`Cond::reads` classifies it, and every skipped run is still checked in tests and with
`--features verify-recalc`. Instructions per peer game: 13% fewer (25 games, seed 2).

Play-outs got 27% cheaper with it and the target words (`copy_bench --time`, 15 peer games, before
and after in alternating order): one round 1.9 to 1.4 ms, a whole game 15.2 to 11.0 ms.

A second round (24 December, SIM 72) took another 19% of the instructions out of a one-round
play-out (7.6 to 6.2 million each, 446 play-outs of 4 peer games), with the same play. `recalc`
leaves out the steps no card in play needs (`SimCard::static_work`), the phrases `count_of` and
`candidates` look for are read once per text, and the AI remembers a player's mana sources and
one-against-one blocks while it weighs attacks on one board (`SourcesMemo`).

The largest costs left are `ai::options` (option A, 20%), the runs themselves (option B, 12%) and
payment planning (11%).
