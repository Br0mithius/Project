# Builder benchmark on SIM_VERSION 16 (524a618), 6 Dec 2026

`builder_bench <data/* + research/s5_setup/*> 1000 [variant]` (built with `--profile ci`),
44 decks; `BENCH_SEED` for fresh pools and games. All runs on version-16 code.

- `v15values_s*`: the shipped version-15 values (campaign_b732666), used by the stale fallback
- `v16values_s*`: the new export, campaign_524a618 stages 1, 2 and 3 plus lands

| seed | v15 values | **v16 values** | difference |
|---|---|---|---|
| 61 | 39.21 | **39.29** | +0.08 |
| 67 | 41.58 | **41.79** | +0.21 |
| 71 | 40.90 | **41.48** | +0.58 |
| 73 | 40.71 | **40.45** | -0.26 |
| 79 | 40.21 | **40.64** | +0.43 |
| 83 | 40.15 | **40.54** | +0.39 |

Mean +0.24, ahead on five of six seeds. Unlike the version-15 campaign, this one played new
game seeds (11, 12, 13), so its values are independent of the version-15 ones: per value z
against version 15 has mean -0.01 and sd 0.98, and 29 of 14,110 are beyond 3 (about 38
expected from noise alone), so the S4 batch moved no card's value detectably.

`rule16384_v16values_s*`: PR 61's pooled own-value rule re-checked on the new values (variant
16384 is the old per-row rule; negative means the default is ahead). Panel -0.26 / -0.14 /
-0.03 / -0.24 (seeds 0 / 61 / 67 / 71): the default is ahead on all four. Only the two Thanos
builds change; the default's gain on the changed builds: +8.3 (#1), +4.2 (#2), +2.7 (#1) and
-1.4 (#2), +5.5 (#1). Keep the rule.
