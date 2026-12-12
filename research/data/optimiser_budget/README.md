# Optimiser time budget (12 Dec 2026)

Problem: at 75 cards the app's refine took 33-39 min and thorough well over 40 min on 4 cores
(estimates said ~5 min). Now each effort has a budget in deck-games (65 per core-second):
quick 3 min, refine 10, thorough 20. The race gets <=15% of it, the final check keeps <=15%,
swap-search rounds scale their games to what is left (floors 400/600/2000) and a round that
cannot get a quarter of its full games is skipped with a note. Without a budget (benches, gate,
web) nothing changes.

Timing (opt_time, 4 cores, bench seed 801; times.txt, *_stages.txt):
| run | budget | wall time | deck-games |
| King T'Challa refine | none | 38.7 min | 638k |
| King T'Challa refine | 10 min | 10.5 min | 172k |
| King T'Challa thorough | 20 min | 21.2 min | 340k |
| The Sentry refine | 10 min | 8.3 min | 174k |
| The Sentry thorough | 20 min | 15.4 min | 233k |

Quality on fresh games (deck_compare 20k games, seeds 647 and 649; gain over the start deck):
| King T'Challa | refine 10 min +3.63/+3.84 | thorough 20 min +4.57/+4.48 | refine no budget +4.84/+4.41 |
| The Sentry | refine 10 min +1.42/+1.76 | thorough 20 min +0.41/+1.41 | |
Budgeted refine keeps ~80% of the unbudgeted gain in a quarter of the time; thorough 20 min
matches the old refine.

Thanos gate (builder_gate --refine, OPT_BUDGET_MIN=10, GATE_SEED 808, Brom pool, 6000 games):
refine stage 556 s, no swap held, gap -1.59 ± 0.41 = same deck as auto-build (main seed 707: -1.54).

Reviewer (PR 135): 8 fresh seeds 651-665: budgeted refine vs unbudgeted -0.93 ± 0.13 (8/8 behind);
thorough 20 min vs unbudgeted refine -0.20 ± 0.15. Thanos refine 10 min: 544 s idle, 881 s on a
busy box. Same seed + budget = byte-identical decks. Gate seed 909: -1.75 ± 0.42, same as auto-build.
