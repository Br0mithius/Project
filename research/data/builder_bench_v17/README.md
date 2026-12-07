# Builder benchmark on SIM_VERSION 17 (78a86f0), 7 Dec 2026: v17 values not shipped

`builder_bench <data/* + research/s5_setup/*> 1000`, 44 decks, version-17 code.

| seed | v16 values (shipped) | v17 stages 1-3 | v17 stages 1-4 | pooled v16+v17 s1-3 |
|---|---|---|---|---|
| 97 | 38.81 | 38.29 (-0.52) | 37.96 (-0.85) | 38.46 |
| 101 | 41.16 | 40.22 (-0.94) | 40.88 (-0.28) | 40.78 |
| 103 | 41.42 | 40.48 (-0.94) | 40.90 (-0.52) | |
| 107 | 40.96 | 39.50 (-1.46) | 39.79 (-1.17) | |

The v17 values (campaign_78a86f0, seeds 21-24, every card at least 3,500 games after stage 4)
score below the stale v16 values on every seed, and pooling the two also scores below v16.
PR 78 changed no builder or value-handling code. Per-deck mean value shifts from v16 to v17
nearly mirror those from v15 to v16 (Kwia -0.49 then +0.58, Vraska -0.29 then +0.42, Bard
King of Dale -0.46 then +0.34, Thor -0.48 then +0.25, Bard the Bowman +0.51 then -0.38),
which points at deck-wide offsets shared by every card of a deck within one campaign (common
games per seed) rather than at the engine change.
