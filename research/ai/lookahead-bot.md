# The look-ahead bot (23 Dec 2026)

A bot that tries its moves out before it picks one. Off by default; no SIM bump. Code:
`src/playtest/search.rs` and `look_ahead` in `src/playtest/ai.rs`, on the game copies of
`src/playtest/copy.rs`.

## How it works

At each choice of its first main phase the bot takes up to 8 candidates: its own pick,
stopping, and the affordable actions it rates highest. Each one is done on a copy of the game
and played on by the ordinary bots, on the same deals for every candidate. The result is a win
or loss if the game ended, else the win predictor's chance for that board. From the second deal
on, moves clearly behind are dropped. The best move replaces the bot's own only if its mean lead
is more than one standard error.

| Switch | Deals | Played on for | Time a game, one seat searching |
|---|---|---|---|
| `exp::LOOKAHEAD` (bit 77) | 4 | one round | about 0.3 to 0.5 s of one core |
| `exp::LOOKAHEAD_DEEP` (bit 78) | 8 | two rounds | about 3 times that |

An ordinary game takes about 0.03 s, so this is far under the 2,000 games a minute floor when
used in bulk. It is meant for the Play tab and for small, careful measurements.

## What it knows

Before every try all libraries are reshuffled and the opponents' hands re-dealt from them.
`a_search_sees_no_hidden_card` changes the real hidden cards and checks that every score stays the
same. Two limits: face-down exiled cards are not re-dealt, and the bot knows each opponent's full
deck list.

The play-outs use the same bots as the opponents, so part of the gain is a good model of them.
With every opponent looking ahead, a Thanos seat that doesn't loses 12.2 ± 4.6 points (60 games a
half, seed 110015), so the gain is not only that. Against people it should be smaller.

## Screens (Thanos 75, one seat, paired games; exploratory)

Thanos rows are 400 games a half. Settings differ in more than the horizon.

| Setting | Gain | Seed |
|---|---|---|
| To the end of this turn, 8 deals, 4 moves | -0.9 ± 1.3 (800 games) | 110012 |
| One round, 4 deals, 4 moves, every main phase | +15.3 ± 1.8 | 110012 |
| One round, 8 deals, 4 moves, every main phase | +17.6 ± 2.0 | 110012 |
| Same, only "stop" as the other choice | +1.5 ± 1.7 | 110013 |
| Same, only other actions | +11.1 ± 2.0 | 110013 |
| Same, first main phase only | +14.3 ± 2.0 | 110013 |
| **Quick** (as shipped) | +15.4 ± 1.9 | 110017 |
| **Deep** (as shipped) | +20.1 ± 2.0 | 110017 |

The settings came from 430 decisions scored on 48 full play-outs per move (seed 110016): more
moves helped more than more deals, choices after combat and with fewer than three options gained
nothing, and early dropping kept the gain for about 60% of the tries.

The gain is spread over many cards (2,826 decisions, 844 changed), with no single pattern to turn
into a rule. Raw data and the experiment version of the code: project files,
`pilot_ab/lookahead/`.

## Gain

**Headline: +5.44 ± 0.34 points of win rate over six decks** (95% CI +4.4 to +6.5, 4 of 4 seeds
above 0). Quick setting, one seat, measured by the reviewer at SIM 72 against the rebuilt
opponents: fresh seeds 125001-125004, 300 games a half per deck and seed, the seed as the unit.

| Deck | Gain |
|---|---|
| Thanos 75 | +17.1 ± 1.0 |
| Drake | +6.5 ± 0.4 |
| Andrew | +3.0 ± 0.8 |
| Will | +2.7 ± 0.6 |
| JD | +2.4 ± 0.2 |
| Spencer | +0.9 ± 0.6 (not clear of zero) |

The other five gain less than Thanos because, against the peer field, they win only 0.2% to 2.3%
of their games without it, so there is little room there. Against the league table alone the gains
run from +2.0 (Spencer) to +14.8 (Thanos). The deep setting has not been replicated.

## Re-measured on the bot of SIM 82

The ordinary bot now casts creatures first (SIM 78) and removal last (SIM 82), so looking ahead
might have had less left to find. It doesn't: **+5.51 ± 0.50 over six decks** (author, one run,
seeds 110172-110175, 1,000 games a half per deck and seed; ± is the 95% interval over the seeds).
An estimate only: no rule hung on it. The right column is the same games at the table alone.

| Deck | Gain | At the table |
|---|---|---|
| Thanos 75 | +14.0 ± 3.0 | +11.6 ± 3.3 |
| Drake | +6.3 ± 0.5 | +12.6 ± 3.9 |
| Andrew | +3.9 ± 1.4 | +9.6 ± 3.6 |
| Will | +3.3 ± 1.0 | +8.9 ± 2.9 |
| Spencer | +2.9 ± 0.7 | +7.9 ± 3.7 |
| JD | +2.7 ± 0.8 | +7.6 ± 2.1 |

## Author's confirmation, old opponents (SIM 70)

Pre-stated in the seed ledger: seeds 110041-110048, one seat, 300 games a half per deck and seed,
the seed as the unit. Measured at SIM 70, before CMDR_ADVENTURE (SIM 71) took bit 76, so the raw
files name the switches as bits 76 and 77.

| Quick setting | Gain | 95% CI (one deck at a time) | Seeds above 0 |
|---|---|---|---|
| **Mean of six decks (primary)** | **+9.55 ± 0.23** | +9.0 to +10.1 | 8 of 8 |
| Will | +18.7 ± 0.8 | +16.7 to +20.7 | 8 |
| Thanos 75 | +14.8 ± 0.7 | +13.2 to +16.4 | 8 |
| Drake | +11.3 ± 0.4 | +10.4 to +12.2 | 8 |
| JD | +9.0 ± 0.6 | +7.7 to +10.4 | 8 |
| Spencer | +2.2 ± 0.4 | +1.3 to +3.0 | 8 |
| Andrew | +1.3 ± 0.5 | +0.1 to +2.5 | 7 |

With Bonferroni over the six decks all but Andrew stay above 0. Deep on Thanos 75 (secondary):
**+19.8 ± 0.6** (+18.5 to +21.1, 8 of 8).

These figures belong to the opponents' decks of SIM 70. On the lists rebuilt at SIM 72 from cards
the players can own, one exploratory seed (110019) gave Thanos 75 +14.9 ± 2.3, Drake +4.3 ± 1.4 and
Will +1.2 ± 0.7; the reviewer's figures above replace them.

## In the Play tab

"Opponents play: Tougher" gives every opponent the quick setting. The web build plays the whole
game again after every answer, so past choices are remembered (`Setup::looked`) and not searched
twice. Longest wait after a tap: 0.63 s against 0.47 s with Normal (headless Chromium at phone
size, CPU slowed 4 times, one full game each; no real phone tried).

## On top of the learned bot (SIM 87)

Author's figures: +10.1 ± 0.7 for Thanos 75 at the realistic table, +12.0 ± 0.9 at the stress
table, +8.4 ± 0.9 for the league decks. Cheaper versions gain less, and none is cheap enough for bulk games:
`learned-pilot.md`, "A cheaper look-ahead on top of it".
