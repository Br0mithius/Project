# Card values without the league decks' own rows (rule written 24 Dec 2026, before any game of it)

**Where the idea comes from.** It comes from seeing a result. The values of campaign_582c316 ("N") failed the bench
(+0.12 ± 0.14, seeds 1001-1008), and reading the failure by commander showed Smaug's builds 8.1 points worse. His own rows
were one noisy round at the league table only. This is a new test of a new file, on new seeds and mostly on commanders
that played no part in the idea. It doesn't reopen that campaign, whose verdict stands. The coordinator agreed to it on
the condition that reviewer 1 finds it a fair new test, which they did (24 Dec, 11:27 UTC).

**Already seen of this file.** While reviewing, reviewer 1 built Smaug's decks from their own export without the league rows, nearly the same
file as L: -0.1 ± 0.6 against main's values (bench seeds 1001-1004, SIM 84). That touches test 2 (one of its 22) and not test 1.

## The file under test: L
N without every row measured in a league deck, all eight of them and not just Smaug's:
`grep -v '(league_' research/data/campaign_582c316/export/N30.tsv` (sha256 starts 5a148b587d9c0ee9; 7,615 of 12,995 rows stay).
Nothing else changes. Those eight commanders then use the values pooled over the other decks, as commanders without rows of
their own do. For all other commanders the league rows leave the pooled value. One card loses its only value: Thanos himself,
as a card in somebody else's deck.

Against it: main's values file. Both on main's bot once PR 298 (learned bot) has merged, or on main as it is if 298 is
dropped. One commit for all runs, written here before the first one. The opponents come from main's file for both
(`REF_VALUES`).

**Commit for all runs: a222ce44** (SIM 87, the learned bot merged; written 24 Dec before the first game).

## Tests: all three must pass
1. **Headline: commanders outside the panel.** `builder_bench` with `BENCH_PANEL=commanders_<k>.txt`, 1,000 games, 2 pools, seeds
   1041-1048 for k = 1-8. Each seed has its own 32 commanders, 256 in all, drawn by `draw_commanders.py` from the 263 outside the
   panel with a colour. The seed is the unit, so the error covers which commanders were drawn. L minus main, paired:
   **t >= 3.34** (7 degrees of freedom): one-sided 2.5% split over four tries of this campaign's data (N30, N50, the fallback F, and L).
2. **The panel's 22 commanders, reported separately.** Seeds 1051-1058, 1,000 games, 2 pools. The idea came from these, so a gain here
   proves nothing. It can only stop L: mean >= 0 and mean - 1.89 se >= -0.25 (one-sided 95%).
3. **Thanos, paired, at every table.** L's draft from Brom's pool minus main's draft. `builder_gate`, 6,000 games, seeds 1321-1326: mean + 2 se >= 0 and
   mean - 2.02 se >= -0.25. `pod_compare`, focus 1.3, 10,000 games, at `brom_top_table` (seeds 56911-56914) and `stress_table`
   (56915-56918): at each, mean + 2 se >= 0. Same draft: passes.

Every bench run must report 64 decks in test 1 and 44 in test 2. A missing commander or an opponents' folder without card values
stops the run.

**What a fail would mean.** If the seeds spread as in the last bench (se 0.14), a true gain of 0.5 points passes test 1 only about half
the time. So a fail means the gain isn't shown, not that L is no better.

All seeds are played whatever the first ones say; a run that crashes is repeated on the same seed. If all three pass, a pull
request ships L, and the reviewer repeats test 1 on 8 fresh seeds with the same eight lists and new pools (only 7 commanders are
left over), passing at mean >= 0 and mean - 1.89 se >= -0.25 (one-sided 95%), and test 3 on fresh seeds. The reviewer's
numbers are the headline, and L ships only if that repeat passes too. If any test fails,
main keeps its values and the result is written up as it is. No other export of this campaign is tested after this one.

## Read but not decided on
Test 1 split by number of colours, and by whether the commander has rows of its own in main's file.
Apart from the rest: Gandalf, Goblins' Bane; Thorin Oakenshield; Super-Skrull; Elrond, Moon-Reader; and Ramos, Dragon Engine. They
are in the lists and lose their own rows.
