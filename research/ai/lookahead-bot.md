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

## Confirmation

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

## Rebuilt opponents (SIM 72)

These numbers belong to the opponents' decks of SIM 70. One exploratory seed (110019, 300 games
a half) on the lists rebuilt from cards the players can own: Thanos 75 +14.9 ± 2.3, Drake
+4.3 ± 1.4, Will +1.2 ± 0.7. The rebuilt Will and Drake win few games against the peer field (0.3%
and 2.7%), so play can't add much there.
