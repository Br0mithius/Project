# Dec 17 list under different targeting (14 Dec 2026)

Brom: targeting depends on the people; he was targeted last session, next time Will is the likely
target. The Dec 17 checks put a fixed archenemy focus (1.3) on Brom. Here the same list on the top-table
mix (`research/tools/pods/brom_top_table.tsv`), SIM 32, 24,000 games per case:

| Who the table targets (focus 1.3) | Thanos Dec 17 list | seed |
|---|---|---|
| Brom (as before) | 19.5% | 32021 |
| nobody (focus 1.0) | 37.9% | 32025 |
| Will | 47.4% | 32023 |

Focus on Will was run with a local hook equivalent to PR 167's `pod_compare --focus-opp` (the named
deck's seat gets the focus from everyone else, us included). The fixed focus is the single biggest lever
in these numbers; 1.3 was fitted to Brom's 3 of 8 logged games (CI 14-69%), so it is an assumption.

Spare screen (all 66 spares for Ninja of the Hand, 6,000 paired games per case; seeds 32027 Brom,
32029 Will, 32031 none): best per case Kree Sentinel +0.28 ± 0.33 (Brom), Thor Odinson +0.82 ± 0.40
(Will, z 2.05, the only nomination of 198 tests, about 4.5 expected by chance), Patient Instructor
+0.55 ± 0.39 (none). Thor Odinson on fresh seeds, 20,000 paired games: Brom -0.15 ± 0.17 (32033),
Will -0.01 ± 0.21 (32035), none -0.02 ± 0.21 (32037). **Fails: no swap holds in any targeting case.**

Targeting the leader: the bots already weigh targets by an in-game threat score (`ai::weight`, the
leader by board and life), so "attack whoever is ahead" is modelled. "The recent winner" is a fact
between sessions: within one session it is a fixed focus on that player, which the three cases above
bracket (a weighted average of them is the expectation). No new bot rule is needed.

Pod sizes: the engine's tools seat at most 4 (`lab::one_game`, `baseline` clamp players to 2-4). The
Mana Mixer records (85 player-games over 21 games) mean 20 four-player games and one five-player game,
so the Will/Drake refits were fitted to essentially 4-player results and stand. The 5-player bottom
table is new; Brom's table is 4 players and Will is pinned there. Modelling 5-seat pods would be a
separate engine job (needed only to calibrate players who sit at the bottom table).
