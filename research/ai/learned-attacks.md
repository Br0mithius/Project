# The learned attack (SIM 94, second network SIM 96)

A small network picks how the bot attacks. On by default for every bot (`exp::ATTACK_NET`, bit 85;
the bit turns it off). Code: `src/playtest/attack.rs`, called from `Game::combat`; the network is
`data/attack_net.bin` (20 KB).

## How it works

The bot plans its attack as before (`declare_attacks`). The network then rates that one and up to 13
others made from it, and the highest rated is declared:

- nobody attacks (except what must);
- everyone at one player, for each player;
- the bot's attackers, all at another player;
- only those the main target can't block (fliers and the like), or half the team;
- one creature fewer, or one more.

It reads 26 numbers about the board and 58 about an attack, next to the same 58 of the bot's own:
damage, who is hit and how likely they are to win, the blocks to expect and what dies on each side, who
stays home, and the damage that could come back. Two hidden layers, 32 and 16 units, as in
`learned-pilot.md`. It knows no card by name. Against the last opponent,
with no creature of theirs in play, the bot's own attack stands: there the network gained nothing
(+0.3 ± 0.4 points where it changed something), and in odd positions (200 life) it held back. The Play
tab's suggested attack is the network's too.

## Why attacks

The look-ahead's other half was never looked at: it only picks main-phase plays. On SIM 93, one seat
choosing its attack by playing each out (6 deals, two rounds; `exp::ATTACK_LOOK`, about as slow as
"Tougher") won, seed 150511:

| One seat looks ahead for its attack (author, one seed) | Gain |
|---|---|
| Mean of the eight league decks | +9.0 ± 1.5 |
| Mean of 20 unseen commanders | +5.0 ± 1.2 |
| Thanos 75, realistic / stress table | +1.0 ± 1.2 / +0.5 ± 1.3 |

A third network for main-phase plays, on the other hand, found nothing: three times the data, games
by SIM 93's bots, and 2 to 8 times the size were no better than the second (exam E, points a decision:
+0.026 ± 0.027, -0.023 ± 0.028, -0.006 ± 0.030, -0.039 ± 0.030). What that network is told is its limit.

## Training

1,439,618 attack choices (1 in 3) from 495,000 games on SIM 93, by league-style and practice decks
about half each. Every attack was played to the end of the game on 3 deals. As for the second pilot
network, it learns from half games won and half the chance two rounds on, and is judged by games won.

| Exam G, points a choice over the bot's own attack | League decks | Unseen commanders | Thanos 75 |
|---|---|---|---|
| 17,000 to 22,000 choices | +0.67 ± 0.11 | +0.29 ± 0.14 | +0.33 ± 0.09 |
| 267,000 | +0.89 ± 0.12 | +0.60 ± 0.15 | +0.52 ± 0.11 |
| 665,000 | +1.08 ± 0.13 | +0.70 ± 0.15 | +0.56 ± 0.11 |
| **1,440,000 (adopted)** | +1.08 ± 0.13 | +0.99 ± 0.16 | +0.57 ± 0.11 |

Exam H, looked at once, for the adopted network: +1.14 ± 0.13, +1.00 ± 0.15, +0.67 ± 0.11. It changes a
bit more than a third of the attacks.

Other settings on 267,000 choices (sizes 64-32 and 16-16, no dropout, 16 epochs, larger batches, games
won only, chance only) were within noise of each other. The blocks to expect matter: without them the
gain in games was about 2 points smaller. The first version asked the blocking AI for them and doubled the
time of a game; the quick guess in `Board::clashes` gains as much for a tenth of the work.

## Results

Real games, win rate against SIM 93's attack. One seat: reviewer's seeds 125016-125023 (the headline), author's
150521-150528. Every seat (the measured seat goes back to its old attack at the same table): 125024-125025,
two seeds, and 150521-150524. A seed is 4,000 games at each Thanos table, 1,000 a league deck, 320 a deck for the 20
unseen commanders.

| | One seat, reviewer | One seat, author | Every seat, reviewer | Every seat, author |
|---|---|---|---|---|
| Thanos 75, realistic table | **+8.5 ± 0.2** | +8.9 ± 0.3 | +5.7 ± 0.1 | +5.3 ± 0.4 |
| Thanos 75, stress table | **+4.6 ± 0.2** | +5.4 ± 0.3 | +2.5 ± 0.3 | +2.6 ± 0.4 |
| Mean of the eight league decks | **+11.3 ± 0.2** | +11.0 ± 0.2 | +6.8 ± 0.1 | +6.2 ± 0.3 |
| Mean of 20 unseen commanders | **+4.7 ± 0.3** | +4.8 ± 0.2 | +3.1 ± 0.4 | +3.2 ± 0.3 |

Every league deck gains (author): one seat from +7.5 (Javi) to +13.5 (Thomas), every seat from +2.3 (Drake) to
+9.7 (Andrew). The rule set beforehand (mean above 0 by 2 standard errors, no group below 0 by more than
one) is met. One thing in the author's runs isn't blind (the
reviewer's seeds are): the exception for a last opponent without creatures came after the first
five seeds, because two rules tests failed on it. All eight were then played again with it; those five had
given +9.0 / +5.3 / +11.0 / +4.6 without.

## Why it isn't an artefact

- With every seat on it, a seat that goes back loses about as much (above), so it isn't only that the
  old bots go easy on whoever attacks less.
- Not from games cut off at the 25-round limit. One seat, league decks and Thanos, 20,000 games each way
  (seeds 883 and 884): wins before the limit go from 24.5% to 32.4%, all of the gain; 1.2% of games
  hit it before, 1.0% after. With every seat on the network more do: 2.1% instead of 1.4% (32,000 games
  each way, seeds 881 and 882).
- Attacking less by rule doesn't do it: "only attack to kill" lost 4 points and "never attack" 12
  (league decks, 4,000 games, seed 1505140).

These are gains against bots at the table. Real players may punish or reward patience differently.

## The second network (SIM 96)

Same code, inputs and size, taught on 2,386,286 choices: the first network's 1.44M, and 946,668 from 271,000
SIM 95 games in which everybody attacks with the first network. Real games, one seat with it against the same
seat with the first network, 4,000 games a seed at each Thanos table, 1,000 a league deck, 320 a deck for the
unseen commanders, at tables with different kinds of opponent. The reviewer's seeds, 125026-125033, are the
headline (the last column 125026-125029):

| One seat, reviewer | Opponents have the first network | Opponents have the second | Opponents have none | Opponents have the one not adopted (below) |
|---|---|---|---|---|
| Thanos 75, realistic table | **+2.1 ± 0.2** | +1.3 ± 0.2 | +0.1 ± 0.2 | +1.2 |
| Thanos 75, stress table | **+1.7 ± 0.4** | +0.9 ± 0.2 | +0.5 ± 0.2 | +1.3 |
| Mean of the eight league decks | **+2.4 ± 0.2** | +1.4 ± 0.2 | 0.0 ± 0.1 | +0.6 |
| Mean of 20 unseen commanders | **+0.8 ± 0.2** | +0.5 ± 0.1 | -0.1 ± 0.1 | +0.8 |
| Mean of the four | **+1.73 ± 0.13** | **+1.00 ± 0.08** | +0.12 ± 0.07 | +0.96 ± 0.09 |

So it gains against opponents who already attack with a network, and one of those it was never judged against
before. Against bots without one it is level with the first network, not better.

Author's seeds, 150571-150578:

| One seat, author | Opponents have the first network | Opponents have the second | Opponents have none |
|---|---|---|---|
| Thanos 75, realistic table | +2.3 ± 0.2 | +1.6 ± 0.3 | -0.1 ± 0.2 |
| Thanos 75, stress table | +1.5 ± 0.2 | +1.2 ± 0.2 | +0.1 ± 0.1 |
| Mean of the eight league decks | +2.7 ± 0.1 | +1.3 ± 0.2 | -0.1 ± 0.1 |
| Mean of 20 unseen commanders | +0.8 ± 0.1 | +0.4 ± 0.1 | -0.2 ± 0.2 |
| Mean of the four | **+1.8 ± 0.1** | **+1.1 ± 0.1** | -0.1 ± 0.1 |

The rule set beforehand: above 0 by 2 standard errors in the first column, not below 0 by more than one in the
others. Four seeds before these (150563-150566) said the same: +1.9, +1.1, +0.1. Every league deck gains in the
first column, on both sets of seeds. CI's speed check: +1.3%.

### A network that only beat today's bots

First came one taught on the new games alone. It passed everything planned: two exams and eight seeds of real
games against today's bots. The extra tables showed that it was a counter to them, not a better player:

| Mean of the four groups | Opponents have the first network | Everybody has the tested one | Opponents have none |
|---|---|---|---|
| New games alone (not adopted) | +1.44 ± 0.15 | +0.01 ± 0.23 | -1.80 ± 0.03 |
| Both rounds' games (adopted, confirming seeds) | +1.83 ± 0.11 | +1.13 ± 0.06 | -0.07 ± 0.09 |

It was also 5.9% slower in CI. So: **keep the older games in the training data, and judge a network against
more than one kind of opponent.** The exams, whose games are all by today's bots, don't show the difference:

| Points a choice over the first network | League decks | Unseen commanders | Thanos 75 | Mean |
|---|---|---|---|---|
| Exam K, new games alone (mean of 3 networks) | +0.42 ± 0.09 | +0.10 ± 0.12 | +0.33 ± 0.09 | +0.28 ± 0.06 |
| Exam K, both rounds (mean of 3 networks) | +0.32 ± 0.07 | +0.18 ± 0.09 | +0.31 ± 0.08 | +0.27 ± 0.05 |

### What gave nothing

The same treatment gave the main-phase network nothing. Taught on SIM 94 games, alone or with older ones
(1.3 to 4.7M choices, nine networks), it was no better than the one in use: +0.018 ± 0.024 points a choice
for the best set. Neither did 32 more numbers about the board and the play (+0.015 ± 0.017).

Two other things looked at on SIM 94, one seat, one seed: look-ahead for attacks still gained +2.8 on the mean
of the four groups, for blocks +1.6 ± 0.5, below the 2 points set beforehand, so there was no blocks network
until SIM 97 (`learned-blocks.md`).

### A third round found nothing

860,446 more choices, from SIM 96 games in which everybody attacks with the second network, added to the rest
(3,246,732 in all). Exam M, points a choice over the second network, equal weights, three networks each: the
same size +0.005 ± 0.035, a 48-24 network -0.004 ± 0.035. By the plan nothing went on to real games. There is
still something to gain: one seat choosing its attacks by look-ahead against SIM 96 bots won +2.6 ± 0.3 on the
mean of the four groups (author, 2 seeds: Thanos +0.4 ± 0.5 / +0.9 ± 0.6, league decks +5.7 ± 0.7, unseen
commanders +3.6 ± 0.6). More of the same games or a larger network doesn't get it.

## A rule a person can use

From the play guide's retest on SIM 94, one seat (Thanos, five-swap list). When the
opponents' creatures together have power of at least three quarters of your life, attack only with the
commander (if no single blocker could kill him), unless the attack kills a player. Otherwise attack as the
careful habit does, plus the commander. Win-rate points against the careful habit, the reviewer's fresh
seeds first (24,000 games a table, 70701-70704 and 70711-70714), the author's in brackets (24,000 a table,
70621-70624 and 70631-70634, the rule fixed before they ran):

| | Realistic | Stress |
|---|---|---|
| The rule | +6.4 ± 0.3 (+6.1) | +1.4 ± 0.3 (+1.0) |
| The attack network | +5.8 ± 0.3 (+5.2) | +2.9 ± 0.3 (+2.0) |
| Opponents without the network: the rule | +7.9 ± 0.5 (+6.5) | +2.1 ± 0.5 (+1.1) |
| Opponents without the network: the network | +9.3 ± 0.5 (+7.9) | +4.6 ± 0.6 (+4.2) |

So the rule matches the network only at the realistic table against the new bots. Sending the commander seems
to matter: keeping the whole team home, him too, once that power reaches your life gives +0.2 / -1.7, though
that comparison also changes the threshold.

On SIM 96, with the second network in every seat, the reviewer's fresh seeds first (36,000 games a table,
70841-70846 and 70851-70856), the author's in brackets (48,000 a table, 70751-70754, 70801-70804 and
70761-70764, 70811-70814):

| Against the careful habit | Realistic | Stress |
|---|---|---|
| The rule | +6.5 ± 0.2 (+6.7) | +1.1 ± 0.2 (+1.1) |
| The rule, and power 1 or 2 stays home below the line too | +7.4 ± 0.2 (+7.6) | +0.8 ± 0.2 (+1.1) |
| The second attack network | +7.4 ± 0.2 (+7.2) | +3.5 ± 0.2 (+4.0) |

Keeping power 1 or 2 home adds +0.87 ± 0.11 realistic and -0.15 ± 0.13 stress on all 84,000 games, so it is an
extra for the realistic table, not a replacement.

With the second network, a player at low life early is in much more danger. Under 10 life at the end of your
turn on rounds 5 and 6, the chance to die before the end of your next turn is 54% realistic and 58% stress (author,
70771 and 70772; the reviewer's own count, 70861 and 70862, gives 57% and 61%). On SIM 94 it was 14% and 20%.

The network's gain is mostly from sending fewer small creatures: it holds back those of power 1 to 3, and
copying only its choice of target gained nothing. Raw games: `play_guide/raw/sim94/rule/` in the project files.

## Speed: games are longer

CI's speed check, 9 league decks, one thread: **8,763 games a minute before, 5,788 after (-34%)**; the
floor is 2,000. (A quicker runner read 10,346 and 6,861.)

Working out the attack and throwing it away, on the same games, costs about 7%: 5.9% more instructions
(callgrind, 60 games, start-up taken off), 7.0% by a clock inside the bot, the same in three runs, and
with and without it in turn (144 pairs of 250 games, a noisy machine) median +7.1% (95% range 4.6 to
9.1), mean +7.2 ± 1.4. The reviewer's 77 pairs: median
+6.8% (5.9 to 7.4), mean +7.2 ± 1.1. The rest of the slowdown is longer games. Trial network,
every seat, 8,000 league games each way (seeds 781 and 782, `examples/attack_stats.rs`, which prints
time, creatures and players by round):

| | Before | After |
|---|---|---|
| Rounds a game | 13.2 | 14.9 |
| Creatures in play as round 10 starts | 20.9 | 27.2 |
| Players left as round 10 starts | 2.95 | 3.72 |
| Time a round | 638 us | 836 us |

At equal numbers of creatures a round takes 10% longer: 3.5 instead of 3.2 players are still there to
take a turn, and the network. The old bots would need 759 us a round on the new bots' boards, so the
bigger boards are 121 of the 198 us.

## Training it again

As in `learned-pilot.md`, with `MSH_TEACH_ATTACK=1`; the scores are kept the same way, and a second run
with `MSH_TEACH_SCORES=<them> MSH_ATT_FEATS=1` writes what the network is told, in seconds. Collecting
with the network off (`MSH_AI_EXP=38685626227668133590597632`) repeats SIM 93's games.

```
MSH_TEACH_ATTACK=1 target/ci/examples/teach_games data a1.bin 1000 <seed> league_style/*.txt
MSH_TEACH_ATTACK=1 MSH_ATT_FEATS=1 MSH_TEACH_SCORES=a1.bin.scores \
  target/ci/examples/teach_games data b1.bin 1000 <seed> league_style/*.txt
python3 research/tools/pilot_net/train_attacks.py fit data/attack_net.bin "b*.bin"
python3 research/tools/pilot_net/train_attacks.py judge data/attack_net.bin "exam*.bin"
```

`MSH_ATTACK_NET=<file>` plays another network without a rebuild. Plan written before the data, scores,
trial networks and raw results: `pilot_ab/net_round3/` and, for the second network, `pilot_ab/net_round4/` in
the project files, `net_round5/` for the third round (`prereg.txt` first).
