# The learned blocks (SIM 97)

A small network picks how the bot blocks. On by default for every bot (`exp::BLOCK_NET`, bit 88; the bit turns
it off). Code: `src/playtest/block.rs`, called from `Game::fight`; the network is `data/block_net.bin`
(19 KB).

## How it works

The bot plans its blocks as before (`declare_blocks`). The network then rates those and up to 13 others made
from them, and the highest rated are declared:

- nobody blocks;
- one of the blocked attackers (the four that hit hardest) is let through;
- one more blocker for one of the five attackers that hit hardest: the cheapest, the sturdiest or the
  strongest creature that is free;
- two of these together, also against menace.

It reads 30 numbers about the board and 50 about a set of blocks, next to the same 50 of the bot's own: the
damage that gets through and the life left, who dies on each side (`clash` works the fights out, so here
nothing is guessed), commander damage, what is left to block and to attack with, the damage that may come from
the others before our turn, and whether the attacker could have a trick. Two hidden layers, 32 and 16
units, as in `learned-attacks.md`. It knows no card by name. The Play tab's suggested blocks are the
network's too.

## Why blocks, and why now

On SIM 94 blocks chosen by look-ahead (6 deals, two rounds; `exp::BLOCK_LOOK`) gained +1.6 ± 0.5 points, below the
2 set beforehand, so nothing was built. The second attack network (SIM 96) made blocks matter more. One
seat, author, 2 seeds (150583-150584):

| One seat looks ahead for its blocks, SIM 96 | Gain |
|---|---|
| Thanos 75, realistic / stress table | +3.4 ± 0.5 / +2.1 ± 0.5 |
| Mean of the eight league decks | +2.6 ± 0.4 |
| Mean of 20 unseen commanders | +1.9 ± 0.3 |
| Mean of the four | **+2.5 ± 0.2** |

## Training

3,129,397 choices, every one of 292,000 SIM 96 games, by league-style and practice decks about half each. Each
set of blocks was played to the end of the game on 3 deals: a copy of the game goes on from inside the
combat (`GameExtra::block_from`; a test checks that it ends exactly as the game does). As for the attacks,
the network learns from half games won and half the chance two rounds on, and is judged by games won.

| Exam, points a choice over the bot's own blocks | League decks | Unseen commanders | Thanos 75 |
|---|---|---|---|
| Choices in the exam | 37,295 | 30,297 | 15,615 |
| What two of the three deals know of the third | +0.44 ± 0.08 | +0.50 ± 0.09 | +0.97 ± 0.16 |
| 32,000 choices, two networks | +0.04, -0.01 (± 0.02) | +0.03, +0.02 (± 0.01) | +0.15, +0.04 (± 0.03) |
| 3.1 million, three networks | +0.27, **+0.29**, +0.29 (± 0.07) | +0.41, **+0.43**, +0.40 (± 0.07) | +0.67, **+0.70**, +0.73 (± 0.11) |

The one with the best mean of the first two columns was taken (bold), as planned. It changes about a third of
the blocks where there is a choice.

## Results

Real games, win rate against SIM 96's blocks, author's seeds 150601-150608, all planned before the games were
collected. A seed is 6,000 games at each Thanos table, 1,500 a league deck, 480 a deck for the 20 unseen commanders.

| | One seat | Every seat (the measured seat goes back to its old blocks; first four seeds) |
|---|---|---|
| Thanos 75, realistic table | **+2.7 ± 0.1** | +2.8 ± 0.2 |
| Thanos 75, stress table | **+1.3 ± 0.1** | +1.1 ± 0.2 |
| Mean of the eight league decks | **+1.4 ± 0.1** | +1.5 ± 0.1 |
| Mean of 20 unseen commanders | **+1.0 ± 0.1** | +1.0 ± 0.1 |
| Mean of the four | **+1.62 ± 0.06** | +1.59 ± 0.10 |

Every league deck gains, from +0.5 ± 0.2 (John) to +3.2 ± 0.2 (Andrew). With every seat on it the gain is as large,
so it isn't a counter to today's bots alone (`learned-attacks.md` tells of one that was).

## Training it again

As in `learned-attacks.md`. Collecting on SIM 97 or later uses the network's own blocks where nothing is tried.

```
MSH_TEACH_BLOCKS=1 MSH_TEACH_ONE_IN=1 target/ci/examples/teach_games data b1.bin 2000 <seed> league_style/*.txt
python3 research/tools/pilot_net/train_attacks.py --blocks fit data/block_net.bin "b*.bin"
python3 research/tools/pilot_net/train_attacks.py --blocks judge data/block_net.bin "exam*.bin"
```

`MSH_BLOCK_NET=<file>` plays another network without a rebuild. `b1.bin.scores` holds the slow part: with
`MSH_TEACH_SCORES=<it>` the same games are written again in seconds, after a change of what the network is told.
Plan written before the data, scores, networks and raw results: `pilot_ab/net_round6/` in the project
files (`prereg.txt` first).
