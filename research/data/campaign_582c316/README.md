# Card-value campaign on SIM 72 (campaign_582c316)
Started 24 Dec 2026 on commit 582c316a7e4d509cf2201808cb823724a35d3df8 (main with PRs 235, 236, 237 and 240). Every stage, the bench and
the gate use this commit. Owner's list: Dec 17, unchanged. Changes to the plan before the first game:
- Stage 3's picks (every nonland card of Brom's list and pool) were made from the SIM 32 campaign's
  card list instead of the new stage 1's, so it can queue behind stage 1. His list, his pool and the
  card names are the same; it will be checked against the new stage 1.
- For the peer scale against stage 1, the point estimates are given beside each pass or fail (review).

**Change of 24 Dec, 01:00 UTC, while stage 1 was playing and before any card value of it was read** (only
win rates were known). The rebuilt league decks hardly win against the peer field:

| 4,000 games each (`policy_ab`, seed 56900, campaign inputs) | peer field | table |
|---|---|---|
| Spencer, John, Javi, JD, Thomas, Will, Andrew | 0.05% to 0.6% | 6% to 16% |
| Drake | 2.5% | 18% |
| Brom's Thanos list | 16% | 42% |
| the 12 peer decks | 4% to 24% | 36% to 67% |

At a win rate near 0 a card's gain and its error both shrink to about 0. Blended at 70%, that would say
"worth nothing" very precisely and pull down every value pooled over decks. The methodology thread
found the same on its own games. So, for the eight `league_` decks:
- **Export:** their table part alone (`--table-only league_`), then their values and errors scaled up by
  one factor, so that cards' real worth spreads as much there as in the other decks
  (`--rescale league_`, between 1 and 4, printed; no real spread at all: the decks are left out). This is
  added to the export command for N30 and N50.
  Each deck is then moved so that its cards average what they do in the other decks (review: centring
  reaches only the peer part, and at SIM 32 Will's cards all looked 1.7 points too good). Factor and
  zero points come from the 30/70 values, so N30 and N50 have the same league rows.
- **Stage 2:** they get no games and don't count in the picks (`stage2_pick.py --skip league_`).
- Stage 1 goes on as it is: table and peer results are stored apart, so its table games are all usable.
- Stages 3, 4 and lands play only Brom's deck and don't change. Nor do the bench, the gate and their bars.

The plan as it was before the first game:

## Next card-value campaign: plan (pre-registered 23 Dec 2026, amended the same day, before any game of it)

The shipped card values were measured on SIM 22, plus a planeswalker top-up on SIM 30. Since then
the opponents' decks were rebuilt, 62 cards were fixed to do what they say, and most cards choose
their targets earlier. The SIM 32 campaign (campaign_a043502, PR 171) made better decks for the
general panel (+0.41 ± 0.08 over 12 seeds) but a worse Thanos draft (-0.53 ± 0.09, paired), so it
never shipped. This plan aims at that failure.

**Start** only when the rebuilt opponent decks are on main. The code is main at that point. Before
starting, add rows to `research/data/effect_changes.tsv` for any fix merged after SIM 72 (70
and 72 add none; 71 adds the four planeswalkers whose starting loyalty was guessed wrong). Copy this
plan to the campaign's README, and note there anything that changed.
Nothing below changes after the first game.

**One commit** for everything: every stage, the bench and the gate, for main's values too, run on the
commit named in the campaign's README. Fixes that land on main during the campaign wait for the next
one. If main has moved to a new SIM by the time of the review, the reviewer's seeds run on that main.

### What is different this time
1. **Fixed cards start afresh.** `research/data/effect_changes.tsv` lists 62 cards that did nothing,
   less, more or something else before a fix. `export_values.py --changes` leaves out their values
   from before it. The old `--zmax 3` rule can't do this: with errors of 0.4 a card that gained a
   full point still counts as unchanged, and its old value drags the new one down. They also get
   stage 2 games in every deck that can play them.
2. **Most of the extra games go to Brom's deck and pool.** Every nonland card of his list and pool
   (107 at SIM 32) gets 16,000 games there, and those near the cut line 32,000 more.
3. **Cards the draft really swaps are measured.** Last time Super Villain Lockup replaced Ghalta the
   Unstoppable. Lockup got in through its role, not its value rank, so the rank-based top-up never
   gave it games. Stage 4 now always includes the cards on which main's draft, the new draft and
   the tested list differ.
4. **Old results no longer mix with the rebuilt table** (see "Pooling" below).
5. **There is a pre-registered fallback** if only the Thanos draft fails (below).

### Stages
`campaign.yml` on a work branch, at most 6 jobs at once. Baseline `--typical 5 --typical-seed 3`
(a new draw, so its own baseline group). Inputs:
`research/tools/campaign/mk_inputs.py <campaign dir> 3 [<owner deck file>]`.

| stage | decks | cards | games | seed |
|---|---|---|---|---|
| 1 | all | every legal card | 2,000 | 100 |
| 2 | all | `stage2_pick.py s1 picks2 --also research/data/effect_changes.tsv` | 3,000 | 101 |
| 3 | owner_Thanos_75 | `owner_pick.py pool` | 16,000 | 102 |
| lands | owner_Thanos_75 | his nonbasic lands and those of his pool | 12,000 per opponent set | fixed |
| 4 | owner_Thanos_75 | `owner_pick.py contenders ... --also <differing cards>`, on an export of stages 1-3 | 32,000 | 103 |

The differing cards are those in one but not all of: main's draft, the drafts of the stage 1-3 export
at both table weights for Thanos (below), and the tested list (`builder_gate` prints both differences). Its games for that use seed 1300, and
their win rates decide nothing.

The lands stage is there for Baxter Building, which is in Brom's list and was fixed in SIM 63 and 64.
`--changes` doesn't touch land rows, but this stage's rows replace the old ones of the same land.

Half of every card's games are against the table (`--table-share 0.5`, was 30%). The value stays the
30/70 blend. The table part has no older campaigns behind it any more, so it needs the games, and
with equal games both parts can be blended at another weight later.

About 11 hours of runner time at the measuring speed of 23 Dec (2.4 s per card per 1,000 games on 4
cores). Skipping paired games that can't differ (PR 235) should cut that by 1.4 to 2.3 times.

### Export
    export_values.py --commit <new> --sim <SIM> --changes research/data/effect_changes.tsv
        --pool a043502,ec72db5,07f4923,a61a571 --table-newest 0.3 --fresh-decks league_
        --align 1 --redo-pool 3 --alias owner_Thanos_75=owner_Thanos_S6
        --center <new> --group ec72db5+07f4923

All stages, one export, called **N**, with one choice made before the tests: how much Brom's table
counts in the Thanos decks (next section).

#### Table weight for Thanos: 30% or 50%
On its 105 swaps the audit found that a 50/50 blend tracks the true gains better than 30/70 at the
rebuilt table (expected correlation 0.86 against 0.76), equally at a stronger one (0.95 both) and a
little worse against the peer decks (0.75 against 0.79). That is one deck and one seed per table, and
the same data suggested the weight, so fresh games decide:
- Two exports: **N30** as above, and **N50** with `--table-for "Thanos, the Mad Titan=0.5"`. Every
  other commander stays at 30/70, as nothing was measured for them.
- Each one's Thanos draft plays `pod_compare --mix research/tools/pods/brom_top_table.tsv`, 20,000
  games on each of seeds 56001-56006, paired. The Thanos gate can't make this choice: its referee is
  itself a 30/70 blend.
- Brom's table mix leans the other way, so both drafts also play the stress table
  (`--mix research/tools/pods/stress_table.tsv`, which comes with the rebuilt opponents, PR 236) the
  same way on seeds 56007-56012.
- N is N50 if its draft is ahead on the table mix by t >= 2.02 (one-sided 95%, 5 degrees of freedom)
  and not behind on the stress table beyond noise (mean + 2.02 se >= 0). The
  stress check only catches large losses: with seeds spread by 0.3, a draft 0.25 behind passes it
  about 46% of the time. Otherwise N is N30, also
  when both drafts are the same deck. These games are for the choice only. N is then tested on
  the bench and gate seeds below, which played no part in it.

#### Pooling
The methodology audit played 105 swaps in Brom's list against the old and the rebuilt opponents
(23 Dec, one seed each). With the rebuilt ones the true gains spread 0.92 points instead of 0.41, and
the two rankings correlate 0.78. So a table value from before the rebuild is another quantity, and
an offset per deck can't mend it.
- **Table part: the new campaign only** (`--table-newest`).
- **Peer part: pooled**, since the peer decks are the same as at SIM 32. But only with campaigns on
  about the same scale. `campaign_scale.py` measures how much bigger a card's worth against the peer
  field came out than at SIM 32 (a043502):

  | campaign | SIM | peer scale (95%) | pooled |
  |---|---|---|---|
  | ec72db5 | 22 | 0.87 (0.72 to 1.03) | yes |
  | 07f4923 | 21 | 1.19 (0.95 to 1.42) | yes |
  | a61a571 | 21 | 1.27 (0.99 to 1.52) | yes |
  | bd64a7a | 18 | 1.80 (1.48 to 2.13) | no |
  | 78a86f0 | 17 | 1.45 (1.10 to 1.81) | no |
  | 524a618 | 16 | 1.71 (1.13 to 2.25) | no |
  | b732666 | 15 | 1.76 (1.42 to 2.15) | no |

  The rule: a campaign is pooled if its interval holds 1. The four that fail are the 60-card campaigns
  from before SIM 21, when opponents began to treat the measured deck's seat as the archenemy.
- **The same rule against the new stage 1**, for each of the three and a043502
  (`campaign_scale.py <new> a043502 ec72db5 07f4923 a61a571 --not-decks league_`): one whose interval
  leaves out 1 isn't pooled. 07f4923 and a61a571 pass above mainly because their intervals are wide.
  If the peer decks change before the start, nothing is pooled. This is read from stage 1, before any
  bench or gate game.
- **The eight league decks keep only new rows** (`--fresh-decks league_`). SIM 72 rebuilt their lists,
  so the old rows measured cards in other decks. Brom's list and the peer decks are unchanged.
- Centring moves only the peer part. On a043502 that leaves out up to 0.16 points for a whole deck at
  30% table (Will's) and 0.06 or less for Thanos at 50%. It shifts every card of a deck alike, so it
  doesn't change their order.

The fallback **F** keeps main's values for Thanos and takes N's for every other commander:

    values_fallback.py <main's values> <N> "Thanos, the Mad Titan" <F>

- It covers both Thanos decks, owner_Thanos_75 and peer_Thanos_the_Mad_Titan, because the builder
  counts both as his own.
- The kept rows get N's version stamp. Per card the builder reads only the newest version's rows, so
  rows left at the old stamp would be ignored.
- Cards in `effect_changes.tsv` take N's value in F too, moved by the deck's average difference
  between main and N so that both sets share a zero. No value from before a fix comes back.
- Land rows are N's.

### Tests, decided now
- **Bench** (general): `builder_bench` 1,000 games, all commanders, values file against main's,
  paired; the seed is the unit. Over 8 seeds the bar is
  t >= 2.84 (7 degrees of freedom), which is a one-sided error of 1.25% for each of the two chances.
- **Thanos gate**: `builder_gate` 6,000 games on Brom's pool against his tested list, **paired**
  (values file minus main's, same seed). It passes if both drafts are the same deck, or if the mean
  over the seeds has mean + 2 se >= 0 and mean - 2.02 se >= -0.25 (one-sided 95%, 5 degrees of freedom).
  Its referee is a 30/70 blend, so it leans against N50. The result will say so if N is N50.

1. N: bench seeds 1001-1008, gate seeds 1301-1306. Ships if the bench clears its bar and
   the gate passes.
2. F, only if N passes the bench and fails the gate: bench seeds 1009-1016, gate seeds 1307-1312,
   same bars.
3. Neither passes: main keeps its values, and the result is written up as it is. No third export.

Either one also needs the independent review, with the reviewer's own fresh seeds (bench from 1017,
gate from 1313); those are the headline numbers.

### What to expect
At a seed-to-seed spread of 0.4 the 8 bench seeds find a gain of about 0.55 four times in five.
After stage 4 a contender's error in Brom's deck is about 0.09 from the new games alone, so two
cards 0.3 apart can be told apart; closer ones can't, and swapping them costs little.

## Progress
- **Stage 1** (run 51471593627, done 24 Dec 03:47 UTC): 21 decks, 12,941 values, every deck complete, no panic. Stage 3's picks
  equal `owner_pick.py pool` on it. Javi's deck has 5 values fewer than at SIM 32: his old list held five cards outside
  the colours measured.
- **Peer scale against stage 1** (13 decks, without the league decks), rule: pooled if the interval holds 1:

  | campaign | peer scale (95%) | pooled |
  |---|---|---|
  | a043502 | 1.07 (0.94 to 1.21) | yes |
  | ec72db5 | 0.97 (0.84 to 1.13) | yes |
  | 07f4923 | 1.06 (0.89 to 1.24) | yes |
  | a61a571 | 1.32 (1.08 to 1.53) | **no** |

  So the export uses `--pool a043502,ec72db5,07f4923`.
- **Stage 2's picks:** 2,151 in 13 decks.
- **Stage 3** (run 51471667525, done 24 Dec 05:32 UTC): all 107 cards, no panic.
- **Stage 2** (run 51505470927) and **lands** (run 51521760763), done 24 Dec by 07:10 UTC: all 2,151 picks and 20 lands, no panic. Rows added.
- **Export of stages 1-3** (N30, N50): the league decks' factor came out at 1.00 (measured 0.88), so their table values
  already spread as much as the other decks' blend; they were centred by -0.26 to +0.48. 07f4923 got an extra tau of 0.21.
- **Stage 4's picks:** the drafts from main's values and from both exports (`builder_gate`, seed 1300, 1,000 games; the win
  rates decide nothing) and the tested list differ in the nonland cards of `export/differing_cards.txt`; plus the 30 cards
  nearest the cut line. Queued with 32,000 games, seed 103.
- **Stage 4** (run 51534026133, done 24 Dec 08:38 UTC): all 48 cards, no panic. Rows added.

**Change of 24 Dec, 09:05 UTC, after all measuring and before any test game** (30% or 50%, bench, gate): the tests run on
main 0112e997 (SIM 82), not on the campaign's commit. The bot has changed twice since (creatures first, SIM 78; removal
last and aimed at the leader, SIM 82), and the values would ship to that bot. If they only helped the old one they should fail.
Seeds, sizes, bars, the 30/50 choice and the fallback stay as written. The gate's tested list is Brom's current one (24 Dec, five
swaps); the gate is read paired, so the list cancels but for noise. Rows keep the stamp 72 they were measured under.

## Tests (main 0112e997, SIM 82; raw output in `tests/`)
- **30% or 50%:** at Brom's table mix N50's draft is level with N30's: 0.00 ± 0.10 (6 seeds x 20,000 games). It isn't ahead, so
  **N is N30**. The stress table can't change that, so its seeds 56007-56012 weren't used for the choice (56007 was started and dropped).
- **Same opponents for both values files** (fix, 09:50 UTC): the table opponents' trade picks are slotted into their decks by
  card score, so each values file made slightly different opponents. That flattered N: bench seed 1001 read +0.89 instead of
  +0.51. `REF_VALUES` (in `tests/guard.patch`) now gives both sides the opponents main's values make. Seen while looking into a
  mismatch between tools, after the first gate read (+0.14 +- 0.17, passing) and one bench seed; same seeds played again, first
  reads kept in `tests/other_opponents/`. Earlier values benches (PRs 96, 109, 171) had the same flaw.
- **Thanos gate** (seeds 1301-1306, 6,000 games, paired with main's values): **+0.32 ± 0.19**. Mean + 2 se = +0.70 (>= 0)
  and mean - 2.02 se = -0.06 (>= -0.25): **passes**. Per seed +1.04, +0.35, +0.48, -0.30, -0.05, +0.39. Against Brom's
  current list: main's draft -0.31, N's +0.01.
- **Not planned, seen on the way:** at Brom's own table mix main's draft is 10.85 ± 0.19 points behind N's (same six seeds). It is
  ahead against the peer field, which counts 70% in the gate, so the two nearly cancel there.
- **Bench crash:** the first try stopped at seed 1001 with main's values: the engine panicked (resolve.rs:4220, a "choose
  one" trigger of Kykar resolved with another ability). Reported to the rulings thread. The bench runs with `tests/guard.patch`, which
  skips the mismatched mode, for both values files alike.
- **Bench** (seeds 1001-1008, 22 commanders x 2 pools, 1,000 games a field, paired by seed): **+0.12 ± 0.14, t = 0.83, bar 2.84:
  fails.** Per seed +0.51, +0.10, -0.27, +0.50, -0.59, +0.35, +0.36, -0.03 (`tests/bench_summary.txt` has every commander).

## Verdict
**Main keeps its card values.** N had to pass both tests and failed the bench; the fallback F was only for a failed gate. No third
export, as planned. The measurements stay in `results.tsv` for later use.

### Where it went wrong (read after the verdict, so leads and not findings)
- Smaug, Wicked Worm (Will's commander) builds are 8.1 ± 0.6 points worse over the 8 seeds; without him the panel mean would be about +0.5.
  Kykar, The Lord of the Eagles and King T'Challa lose about 3 each; Tatyova, Black Widow and Spider-Woman gain about 3.
- Smaug's own rows come from Will's rebuilt list only: stage 1, table games only, no older rows, no stage 2. Their median error
  is 0.46 (main's: 0.20), just under the 0.6 at which the builder lets a commander's own rows lead. So one noisy round, on
  30% of the referee, chose his deck: out went mana rocks (Mind Stone, Hedron Archive, Worn Powerstone), wipes and
  some cheap creatures; in came mostly expensive creatures, and a few cheap ones.
  The league decks' change of 01:00 made that possible; the review noted that these rows matter for building those commanders,
  and nobody checked how much.
- The reviewer rebuilt only his decks (seeds 1001-1004, SIM 84, against main's values): N -8.9 ± 1.1, N without Will's rows
  -1.9 ± 0.8, N without any league rows -0.1 ± 0.6. So his own rows cost about 7 points.
- For a next try, on fresh seeds and with its own rule written first: leave the league decks' rows out of the export (their
  commanders then use the values pooled over the other decks, or keep main's rows), and nothing else.

### The Thanos draft from N against Brom's list (exploratory, after the verdict)
`tests/ex_5690*.txt`: 20,000 games a deck and seed, focus 1.3, SIM 82, card data N30 for all three decks. Points against the Dec 24 list:

| table mix | seed | Dec 24 list wins | N's draft | main's draft |
|---|---|---|---|---|
| brom_top_table | 56905 | 60.57% | +2.39 ± 0.39 | -8.73 ± 0.41 |
| brom_top_table | 56906 | 60.61% | +2.36 ± 0.39 | -9.32 ± 0.41 |
| stress_table | 56907 | 27.68% | -0.27 ± 0.38 | -1.98 ± 0.39 |
| stress_table | 56908 | 27.52% | +0.14 ± 0.38 | -1.16 ± 0.39 |

So N's draft is ahead at the realistic tables and level at the stress tables. A lead for the Thanos list, not a recommendation.
