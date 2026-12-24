# The learned pilot (24 Dec 2026, SIM 87)

A small network picks the bot's play before combat. On by default for every bot
(`exp::LEARNED`, bit 80; the bit turns it off). Code: `src/playtest/learned.rs`, `learned_choice`
in `src/playtest/ai.rs`, the network in `data/pilot_net.bin` (46 KB).

## How it works

The bot plans its turn as before. The network then rates up to 8 plays: the plan's own, stopping,
and the affordable plays the bot itself values above 0.3, best first. The highest rated is done. It
reads 40 numbers about the board and 153 about a play (what it is, costs and does, what the rest of
the turn's mana could still buy), next to the same 153 of the bot's own pick. Two hidden layers, 32
and 16 units. It knows no card by name.

- Only sums, products and comparisons, so desktop and browser play the same games (checked: 60
  games, one checksum, `wasm_games.sh`'s decks).
- After combat, and with fewer than three plays to weigh, the bot decides as before.

## What it learned from

The look-ahead (`lookahead-bot.md`) scored every play of 444,000 decisions: 2 deals, two rounds
played on, by the win predictor. The network maximises the score of the play it picks.

| Training games | Decisions | Weight |
|---|---|---|
| League-style decks: each league list with 4 in 10 spells swapped at random | 289,580 | 2 |
| Practice decks built from random pools, 30 of them Thanos and 56 other power-up commanders | 154,527 | 1 |

No league list was in a training game. No training deck has a commander of the 20 test decks.

What mattered, in order:

1. **Two rounds, not one.** Labels scored after one round taught it to please the win predictor: a
   gain after one round, none after two.
2. **Offer only plays the bot values.** Given plays worth nothing (an attack pump before combat)
   it had rarely seen, it took them: one deck lost 17 points.
3. **League-style decks.** Trained on practice decks alone it gained 4 there and 0.4 on league decks.
4. **Size didn't matter.** 64 and 32 units learned no more, and cost a tenth of the speed; 16 and 16
   learned a little less.

## Results

Rules written before the runs. Paired games, focus 1.3 at Thanos's tables. The training games came
from another generator and other seeds.

| Test (one seat learns, the others play as before) | Gain | Seeds above 0 |
|---|---|---|
| **Thanos 75, realistic table** (150211-150218, 4,000 each) | **+2.33 ± 0.26** | 8 of 8 |
| Thanos 75, stress table (3,000 each) | +2.38 ± 0.41 | 8 of 8 |
| **Mean of the eight league decks, league tables** (1,000 a deck) | **+1.68 ± 0.21** | 8 of 8 |
| Mean of 20 practice decks, commanders never trained on (300 a deck) | +3.02 ± 0.11 | 8 of 8 |

| Test (every seat learns; what a seat loses by stopping) | Loss | Seeds |
|---|---|---|
| Thanos 75, realistic / stress table (150221-150224) | 2.25 ± 0.18 / 2.16 ± 0.64 | 4 of 4 |
| Mean of the eight league decks | 1.99 ± 0.55 | 4 of 4 |
| Mean of the 20 practice decks | 3.34 ± 0.30 | 4 of 4 |

- Repeated on SIM 84 with the quicker network code, one seat, seeds 150261-150264: Thanos 75 +2.95 at
  the realistic and +3.17 at the stress table, league decks +2.10, unseen commanders +3.85 (4 of 4
  seeds positive each).
- By league deck, one seat: Andrew +5.5, Drake +3.7, Thomas +3.2, Spencer +1.5, JD +0.8, John +0.5,
  Javi 0.0, Will -1.7 ± 0.6. Will was the worst of eight, and his loss **didn't hold up** on fresh
  seeds: -0.09 ± 0.27 (150231-150236, 5,000 each). With every seat learning, a Will who stops gains
  0.3 ± 0.3 (150241-150246).
- Thanos's gain doesn't come from a weaker Will. With every seat learning, putting only Will back on
  the old rules makes Thanos win more: see `OPPONENT_FLAGS` in `examples/flag_ab.rs` and seeds
  150251-150254 (54.7 to 55.5% at the realistic
  table, 26.1 to 28.9% at the stress table; the network then gains Thanos 2.4 and 2.8).
- Speed, against main with PR 296's faster engine, one thread: -3.5% in CI, the figure to
  quote (-0.7% ± 0.6 on the author's machine). The first version lost 5.4% in CI, the next 4.4%. An on/off comparison in one
  build had read +3.0% ± 3.5: too few runs to see it. Reading the board once, listing the inputs that
  aren't zero and adding them half a layer at a time changed no play.
- The look-ahead still adds a lot on top: next section.

## A cheaper look-ahead on top of it (24 Dec 2026, SIM 87): not adopted

Question: can a trimmed look-ahead run in bulk games (5% at most)? No. A game costs about as much
as ten one-round tries, so 5% pays for less than one try a game. Gain in win-rate points for one
seat that looks ahead, everyone playing the network; seeds 150311-150313; author's figures.
Cost: how many times longer a game takes with every seat looking ahead.

| Look-ahead | Cost | Thanos 75 realistic | Thanos 75 stress | Eight league decks | 20 unseen commanders | Will |
|---|---|---|---|---|---|---|
| Only between plays the network scores close, 3 plays, 4 deals | 12x | +1.9 ± 0.5 | +1.7 ± 0.6 | +2.2 ± 0.7 | +3.4 ± 0.7 | +0.7 ± 1.6 |
| The network's best 3 plays, 2 deals | 27x | +7.5 ± 0.7 | +5.0 ± 0.8 | +3.8 ± 0.8 | +6.6 ± 0.9 | +4.2 ± 2.0 |
| The network's best 3 plays, 4 deals | 40x | +8.4 ± 0.7 | +8.7 ± 0.9 | +5.2 ± 0.8 | +7.6 ± 0.9 | +6.7 ± 2.1 |
| Up to 8 plays, 2 deals | 41x | +8.6 ± 0.7 | +7.9 ± 0.9 | +4.4 ± 0.8 | +7.6 ± 0.9 | +5.6 ± 2.1 |
| `exp::LOOKAHEAD` as it is (8 plays, 4 deals) | 69x | **+10.1 ± 0.7** | **+12.0 ± 0.9** | **+8.4 ± 0.9** | **+10.4 ± 0.9** | +7.6 ± 2.3 |

The middle sizes keep 42 to 86% of the gain at 39 to 59% of the cost, but none comes near the 5% limit
for bulk games, and "Tougher" has time for the full one, so it keeps `LOOKAHEAD`. (The
+18 for Thanos and +12 for league decks first reported on top of the network, seed 150205, were too
high.) What else was tried, measured as the look-ahead's lead a decision in points on real decks no
network trained on:

- The network takes 0.27 of about 1.3 points on offer (4,376 decisions). The rest is spread over all kinds
  of play and is no larger where the network is unsure, which is why looking only there fails.
- Four times the training data: 0.27 to 0.33. Eight times the width: no better (0.31).
- Also showing the network the board right after each play: +0.11 ± 0.02 (needs a game copy for every
  play). The board at the end of its own turn: +0.28 ± 0.04, twice the plain network trained on the
  same games. It needs a turn played out for every play; by estimate about 8x, for a gain
  the 12x row suggests is no bargain. Not played in real games.
- Adding the network's score to the look-ahead's: nothing at any weight.

Left: something that says what a play does on this board without playing it out. The experiments'
code, data and scripts: `pilot_ab/trimmed_look/` in the project files.

## Training it again

After a change that moves how bots play or what `options()` offers, about an hour on four cores:

```
cargo build --profile ci --example teach_games --example teach_decks
target/ci/examples/teach_decks data practice 340 <seed>
python3 research/tools/pilot_net/league_style_decks.py data "practice/*.txt" league_style 10
target/ci/examples/teach_games data l1.bin 400 <seed> league_style/*.txt     (and more seeds)
target/ci/examples/teach_games data p1.bin 200 <seed> practice/*.txt
python3 research/tools/pilot_net/train.py cv "l*.bin=2" "p*.bin"      points a decision on decks left out
python3 research/tools/pilot_net/train.py fit data/pilot_net.bin "l*.bin=2" "p*.bin"
```

`MSH_PILOT_NET=<file>` plays another network without a rebuild. The training data and every trial
network: `pilot_ab/fast_bot/` in the project files.
