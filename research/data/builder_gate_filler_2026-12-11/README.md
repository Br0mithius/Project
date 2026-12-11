# Control builds judge "filler" by the commander's own card values (11 Dec 2026)

`builder_gate <dir> <tested list> <games> 4`, Brom's pool (`league_data/brom_pool_after_round4.txt`
as `collection.txt`), SIM 20 code (33d8a56 + no-game-change PRs). These runs were made before the switch, so in the
raw files "variant 0" is the old rule (filler judged by each card's value pooled over all 22
campaign decks) and "variant 4" is the new one. After this PR the new rule is the default and
variant 4 brings back the old one.
Dirs: data/* + research/s5_setup/* (Session 5) or + research/s6_setup/* (Session 6);
`v18values` = main's shipped values file, `v20values` = the held PR 91 file.

| tested list | values | games | old rule | new rule |
|---|---|---|---|---|
| Session 5 | v18 (main) | 4,000 | -3.23 ± 0.70 | -2.11 ± 0.70 |
| Session 5 | v20 | 4,000 | -2.61 ± 0.65 | -0.84 ± 0.62 |
| Session 5 | v20 | 12,000 | -2.61 ± 0.38 | -1.20 ± 0.36 |
| Session 6 | v18 (main) | 4,000 | -3.11 ± 0.71 | -0.69 ± 0.70 |
| Session 6 | v20 | 4,000 | -3.63 ± 0.71 | -0.15 ± 0.72 |

Gap of auto-build to the tested list (win-rate points; both builds play the same games, so the
difference between columns is paired). Cards back in the build: Rapid Rescue, She-Hulk, Jade
Defender, Rage into the Valley; HULK SMASH! out.

Panel (`builder_bench <data + s5_setup> 1000 4`, main values): seed 317 -0.10 ± 0.34, seed 331
-0.05 ± 0.34; only 4 of 44 decks change (the Thanos and Storm builds, the panel's control
decks, from random pools).
