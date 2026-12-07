# Builder benchmark on SIM_VERSION 18 (bd64a7a), 7 Dec 2026

`builder_bench <data/* + research/s5_setup/*> 1000`, 44 decks, version-18 code, fresh seeds.

- `pooled_v17_s*`: the shipped values before this change (v17 pooled with v16 and v15, PR 82)
- `pooled_v18_s*`: `export_values.py --commit bd64a7a --pool 78a86f0,524a618,b732666 --sim 18`
  (campaign_bd64a7a, seeds 31-33, joined with the v17, v16 and v15 campaigns; 37 / 28 / 16
  older values left out as changed by more than 3 se)

| seed | pooled v17 | **pooled v18** | difference |
|---|---|---|---|
| 157 | 41.55 | **41.96** | +0.41 |
| 163 | 40.95 | **40.88** | -0.07 |
| 167 | 41.03 | **41.62** | +0.59 |
| 173 | 41.25 | **40.88** | -0.37 |
| 179 | 39.86 | **40.25** | +0.39 |
| 181 | 40.42 | **41.01** | +0.59 |

Mean +0.26, ahead on four of six seeds.
