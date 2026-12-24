# Whole-deck search for Thanos (24 Dec 2026)

Question (Brom): does a very different 75-card deck beat the Dec 17 list, not just the list with a
swap or two? All numbers are SIM 72, focus on Brom 1.3, points gained over the Dec 17 list on the
same games unless noted. "Realistic" is `research/tools/pods/brom_top_table.tsv`, "stress" is
`stress_table.tsv` (stronger old Will and Drake, not real lists).

## Answer

- **In the simulator, yes at the realistic table, no at the stress table.** The best deck from owned
  cards gains about +17 realistic and +1.8 stress, and nothing once opponents hold six strong wipes.
- **So take a handful of swaps, not the rebuild.** Most of the gain comes from the first eight.
- **Trades are what move the stress table** (+5 to +8).

The list to play is in `research/TRADE_TARGETS.md`; the decks here are evidence, not a second advice.

## Method

`research/tools/deck_search.py` with `examples/deck_batch.rs`. Fourteen unlike starts (ramp, removal,
low curve, flyers, artifacts, creatures, big, card draw, 29 to 37 lands, other colours, random). Each
generation plays 1,100 random variants of every start, 4 realistic and 4 stress games each, fits one
ridge model of the win rate to every deck so far, and moves each start to the best deck within 12
swaps. 92,400 decks, 740,000 games. Then a run with Brom's wishes (Saheeli kept; Kree Sentinel, Pet
Avengers and other plain bodies barred) and one with trade and shop cards (at most 100 VP, 3 rares).
The model only proposes: every number below comes from `pod_compare` on seeds the search never used.

All 14 starts ended within a few cards of the same deck. They share one fitted model and climb it, so
this shows that the model has one peak, not that Magic has one good deck. The products of deck totals
barely improve held-out prediction (R2 0.224 against 0.223 for cards alone). The model never multiplies
two named cards, so whether some package of cards only works together was **not tested**.

## Results, standard bot

6,000 games per cell, seeds 63001-63007 (se 0.4 to 0.8). `CF` = creatures cast before other spells.
"Wipes own" gives each opponent two wipes from sets the league plays; "wipes hard" gives six strong
ones, ownable or not; "burst" gives Will four Were-Worms and four Dáins and Drake four Overruns.

| deck | realistic | stress | realistic CF | stress CF | wipes own | wipes hard | burst |
|---|---|---|---|---|---|---|---|
| Dec 17 list, win rate | 44.1% | 23.1% | 47.4% | 23.1% | 50.2% | 57.9% | 45.4% |
| best 2 swaps | +3.9 | +0.8 | +4.0 | +0.9 | +3.0 | +1.3 | +4.9 |
| best 4 (`ladder_4.txt`) | +7.0 | 0.0 | +7.6 | +0.1 | +5.0 | +1.2 | +9.5 |
| best 6 | +9.7 | +0.6 | +9.6 | +0.9 | +6.6 | +0.9 | +10.8 |
| best 8 (`ladder_8.txt`) | +11.7 | +0.6 | +10.7 | +0.3 | +8.4 | +1.1 | +13.1 |
| best 12 | +14.6 | -0.2 | +13.0 | +0.1 | +9.8 | +0.1 | +16.4 |
| wishes (`wishes.txt`) | +15.1 | +0.6 | +12.5 | -0.4 | +10.4 | -0.2 | +17.2 |
| no wishes (`free.txt`) | +16.6 | +1.6 | +15.4 | +0.1 | +11.5 | +1.4 | +17.6 |

The free deck also leads with no focus (+12.9), focus on Will (+9.0), focus 2 (+15.8) and against the
league's simulated season (+5.0 ± 0.8). Its gain is the spells, not the lands: the new lands with the
old spells gain about 1.

The best trade rebuild (`with_trades.txt`, 64 VP) gains +21.4 realistic and +5.2 stress, against +15.4
and +6.3 on the same games for ladder 4 plus Smaug, Fellwar Stone, Drogskol Reaver and Exotic Orchard.

## Is it a simulator quirk? Partly

- **The bot gets nothing from spot removal.** The Dec 17 list wins 43.8%; forbidden to cast instant
  and sorcery removal it wins 44.2%. At the stress table removal is worth about 1 point.
- **A better pilot gets a little.** With the quick look-ahead bot in Thanos's seat, forbidding removal
  costs 3.3 points (59.4% to 56.1%, 1,800 games, se of the difference not measured, at most 1.7).
- **The gain survives that pilot at the realistic table only.** Look-ahead: free +12.9 ± 1.4, wishes
  +11.3 ± 1.4, best 4 +4.9 ± 1.0; stress -2.8 ± 1.7, -2.6 ± 1.7, -0.2 ± 1.5.
- **No opponent list at the realistic table holds a sweeper that kills a wide board.** Real players may.

Removal is undersold by a few points, not by 16.

## Replication

Third reviewer, fresh seeds 55008 (realistic) and 55009 (stress), SIM 75, 6,000 games: best 4 +7.2 ± 0.6
and +0.5 ± 0.6, best 8 +13.1 ± 0.7 and +1.2 ± 0.6, free +16.0 ± 0.8 and +1.2 ± 0.7.

## Limits

Opponents' lists are reconstructions. Every seat is a bot. The look-ahead cells are small. The
habits and wipes tables were chosen after seeing the first result, as attempts to break it.

## Shared finalists with the look-ahead bot

Quick look-ahead bot in Thanos's seat only, points over the Dec 17 list (900 games a seed; stress three
seeds 64301-64303, realistic two, the third was cut off; se 1.0 to 1.2). Lists by the tuning thread.

| list | stress | realistic |
|---|---|---|
| Ravening Warg for Stasis Snare | +0.7 | +1.4 |
| best 4 | -0.1 | +6.3 |
| best 8 | -1.0 | +8.4 |
| N_all (trades, one removal card cut) | +6.5 | +10.9 |
| L4_all (best 4 plus the four trades) | +7.0 | +12.9 |

Six-card set (R6) against five-card set (A5), rule fixed before the games (R6 if ahead by more than one
standard error on the average of both tables), seeds 64401-64404, 1,200 games a table a seed: realistic
+2.04 ± 0.57, stress -0.52 ± 0.70, average +0.76 ± 0.45. R6 passes, narrowly.

Heavy wipes, creatures-first for our seat, 8,000 games, seed 64501, R6 against A5: +1.8 ± 0.5 when each
opponent adds two wipes, -1.3 ± 0.5 with six strong ones (R6 still +1.2 over the Dec 17 list there).

Raw output: `/mnt/project-files/whole_deck_search/` (project folder): every search game, the conditions
table, the wipe and burst decks, and the look-ahead runs.
