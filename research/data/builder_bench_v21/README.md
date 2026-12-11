# Builder benchmark on SIM_VERSION 21 (a61a571 + PR 92), 11 Dec 2026

`builder_bench <data/* + research/s5_setup/*> 1000`, 44 decks, main at 400ece3 (version-21 code,
PR 92's deck-aware filler), fresh seeds 359-419. Panel win rates are lower than on version 18
because the table now treats our seat as its archenemy (focus 1.5, PR 94).

- `pooled_v18_s*`: the shipped values before this change (v18 pooled with v17, v16, v15; PR 83)
- `pooled_v21_s*`: `export_values.py --commit a61a571 --pool bd64a7a,78a86f0,524a618,b732666
  --sim 21` (campaign_a61a571, seeds 61-63, joined with the v18, v17, v16 and v15 campaigns;
  150 / 136 / 138 / 104 older values left out as changed by more than 3 se). The stopped
  SIM 19 campaign and the held SIM 20 campaign (PR 91, draft) are not in the pool.

| seed | pooled v18 | **pooled v21** | difference |
|---|---|---|---|
| 359 | 24.53 | **25.11** | +0.58 |
| 367 | 25.37 | **26.69** | +1.32 |
| 373 | 23.93 | **24.88** | +0.95 |
| 379 | 24.10 | **24.87** | +0.77 |
| 383 | 24.97 | **26.06** | +1.09 |
| 389 | 24.90 | **25.57** | +0.67 |
| 397 | 24.31 | **25.04** | +0.73 |
| 401 | 25.62 | **26.43** | +0.81 |
| 409 | 24.24 | **25.05** | +0.81 |
| 419 | 25.33 | **26.23** | +0.90 |

**+0.86 ± 0.07 (mean ± se), ahead on all ten seeds.** The independent review's own seeds (same comparison, main then PR): 421 25.63/26.45, 431 23.91/24.29, 433 25.42/25.78, 439 24.64/24.96, 443 24.70/25.81, 449 25.25/25.88, 457 25.49/25.94, 461 24.55/24.91: +0.55 ± 0.10, ahead on 8 of 8. **Over all 18 seeds: +0.73 ± 0.07, ahead on every seed.**

 Per deck (`BENCH_DUMP`, mean over the ten
seeds) the gain is concentrated where the table changed: Doctor Doom +6.3 / +5.7, Tatyova
(Drake's commander, rebuilt in PR 93) +4.6 / +4.5, Bard the Bowman +3.2 / +2.8, Zetalpa +2.4;
27 of 44 decks ahead. Thanos +0.2 / +0.2 (flat). Worst: Spider-Woman -1.7 / -0.9, Dwalin -1.0.
The re-measure pays off here because SIM 21 changed the whole table (archenemy focus and the
Will / Drake stand-ins), unlike the SIM 19 / 20 bumps.

Pet Avengers (Brom, 11 Dec: "hugely overvalued"): Thanos S6 1.163 -> 1.031, S5 0.553 -> 0.846,
peer Thanos 1.066 -> 0.908. Not a pooling artefact: 12 measurements in Thanos S6 over five
campaigns average about +0.9. The sim credits it as a 4-mana 4/4 body (vanilla 4/4 probe +0.1,
5/5 +0.9, each ± 0.5); the typical-card baseline campaign (campaign_07f4923) tests that.
