# Builder benchmark on SIM_VERSION 14 (85cb126), 5 Dec 2026

`builder_bench <data/* + research/s5_setup/*> 1000`, 44 decks; `BENCH_SEED` for fresh pools
and games (none = 0). Values file in the data folder:
- `old*`: the shipped version-12 values (campaign_c3e1684), used by the stale fallback
- `new*`: campaign_85cb126 stages 1 and 2, version 14
- `s1`: campaign_85cb126 stage 1 only
- `pool*`: experiment, not shipped: version-12 and version-14 values pooled per card and deck
- `final_*`: the shipped export, campaign_85cb126 stages 1, 2 and 3 (every card at least
  2,000 games on version 14)

| seed | old (v12) | v14 stages 1+2 | pooled | **v14 stages 1+2+3 (shipped)** |
|---|---|---|---|---|
| 0 | 37.73 | 37.43 | 38.83 | **39.62** |
| 9 | 37.21 | 36.67 | 37.78 | **39.25** |
| 3 | 38.26 | 37.72 | | **40.70** |
| 5 | 37.12 | 36.63 | | **38.76** |

Stage 1 only (seed 0): 35.93.

Shipped against old, by seed: +1.89, +2.04, +2.44, +1.64 (mean +2.00).
