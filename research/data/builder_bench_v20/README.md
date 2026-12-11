# Builder benchmark on SIM_VERSION 20 (33d8a56), 10-11 Dec 2026

`builder_bench <data/* + research/s5_setup/*> 1000`, 44 decks, version-20 code, fresh seeds.

- `pooled_v18_s*`: the shipped values before this change (v18 pooled with v17, v16 and v15,
  PR 83; stamped 18, so stale on version-20 code and used through the stale fallback)
- `pooled_v20_s*`: `export_values.py --commit 33d8a56 --pool bd64a7a,78a86f0,524a618,b732666 --sim 20`
  (campaign_33d8a56, seeds 51-53, joined with the v18, v17, v16 and v15 campaigns; 35 / 30 /
  31 / 26 older values left out as changed by more than 3 se)

| seed | pooled v18 (main) | **pooled v20** | difference |
|---|---|---|---|
| 199 | 40.97 | **41.34** | +0.37 |
| 211 | 42.11 | **41.52** | -0.59 |
| 223 | 41.30 | **40.70** | -0.60 |
| 227 | 43.45 | **43.00** | -0.45 |
| 229 | 41.73 | **41.41** | -0.32 |
| 233 | 41.75 | **41.91** | +0.16 |
| 239 | 42.02 | **42.33** | +0.31 |
| 241 | 40.71 | **40.59** | -0.12 |
| 251 | 39.87 | **39.91** | +0.04 |
| 257 | 41.56 | **41.34** | -0.22 |

Mean **-0.14 ± 0.11** (mean ± se, sd 0.36 over ten seeds), ahead on four of ten: **flat within
noise, slightly below**. Per-deck mean shifts are all within ±0.13. Two more seeds (263, 269)
were cut off by a cloud restart and have no result. The case for shipping: the rows become
current on version 20 (the app stops showing every card as measured on older code), every card
gains a campaign's games, and the benchmark difference is inside its noise. The case against:
the gate so far has been "at least even" and the point estimate is below zero.
