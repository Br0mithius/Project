# Builder benchmark on SIM_VERSION 15 (b732666), 6 Dec 2026

`builder_bench <data/* + research/s5_setup/*> 1000 [variant]` (built with `--profile ci`),
44 decks; `BENCH_SEED` for fresh pools and games. All runs on version-15 code.

- `v14values_s*`: the shipped version-14 values (campaign_85cb126), used by the stale fallback
- `v15values_s*`: the new export, campaign_b732666 stages 1, 2 and 3 plus lands

| seed | v14 values | **v15 values** | difference |
|---|---|---|---|
| 0 | 39.82 | **40.23** | +0.41 |
| 41 | 40.01 | **40.10** | +0.09 |
| 43 | 42.99 | **43.09** | +0.10 |
| 47 | 39.14 | **39.62** | +0.48 |

Mean +0.27, ahead on all four seeds. The campaign used the same game seeds (1, 2, 3) as the
version-14 one, so cards whose play did not change keep nearly the same value (per value z
against version 14: mean 0.00, sd 0.23, 4 of 14,110 beyond 3); the gain comes from the cards
the new bot rules play differently, above all The Ten Rings in Bard, King of Dale (-9.5 to
-1.7, `DRAW_ENGINE_DECK`).

`rule16384_v15values_s*`: PR 61's pooled own-value rule re-checked on the new values. The
pooled rule is the default, so variant 16384 is the old per-row rule and a negative number
means the default is ahead. Panel: +0.02 / -0.15 / -0.09 / -0.10 (seeds 0 / 9 / 41 / 43),
default ahead on three of four. Only the two Thanos builds change; the default's gain on the
changed build: seed 0 -0.6 (Thanos #1), seed 9 +3.2 (#1), seed 41 +7.8 (#1) and -4.0 (#2),
seed 43 +2.7 (#1). Keep the rule.
