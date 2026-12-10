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

## Deck-offset investigation (7 Dec)

Same code and seeds. `v17o`: v17 values shifted so each deck's mean equals its v16 mean;
`v17c`/`v16c`: each deck centred on the set's grand mean; `pool3`: v15, v16 and v17 pooled per
card and deck (inverse variance).

| seed | v15 | v16 | v17 | v17o | v17c | v16c | pool3 |
|---|---|---|---|---|---|---|---|
| 97 | 38.43 | 38.81 | 37.96 | 38.30 | 38.15 | 38.40 | **39.03** |
| 101 | 41.22 | 41.16 | 40.88 | 41.22 | 40.97 | 41.05 | **41.39** |
| 103 | | 41.42 | 40.90 | 41.11 | | | |
| 107 | | 40.96 | 39.79 | 39.95 | | | |

- Deck offsets explain about a third of the v17 gap (v17o over v17: +0.34, +0.34, +0.21,
  +0.16); the rest is card by card.
- Centring decks is not a fix: it costs v16 0.41 and 0.11 and gains v17 only 0.19 and 0.09.
- Pooling three campaigns beats every single one (+0.22 and +0.23 over v16): the values are
  limited by games per card, a single campaign is one draw (spread about a point), and the
  engine changes from 15 to 17 moved card values too little to see (per value z sd about 1).

Pool confirmation (pool3 against the shipped v16 values, version-17 code):

| seed | v16 | pool3 | difference |
|---|---|---|---|
| 97 | 38.81 | 39.03 | +0.22 |
| 101 | 41.16 | 41.39 | +0.23 |
| 103 | 41.42 | 41.91 | +0.49 |
| 107 | 40.96 | 41.10 | +0.14 |
| 109 | 41.46 | 42.22 | +0.76 |

Ahead on all five seeds, mean +0.37. Shipping pooled values needs Brom's decision (the
one-simulator-version rule is theirs).

## Shipped: pooled values (Brom's decision, 7 Dec)

`export_values.py --commit 78a86f0 --pool 524a618,b732666 --sim 17`: per card and deck the
v17 campaign (stages 1-4) pooled with v16 and v15, except values that changed by more than 3
se against v17 (56 from v16, 68 from v15 left out). Against the v16 values, version-17 code,
fresh seeds:

| seed | v16 | **pooled (shipped)** | difference |
|---|---|---|---|
| 113 | 39.70 | **40.17** | +0.47 |
| 127 | 40.85 | **40.88** | +0.03 |
| 131 | 40.60 | **41.16** | +0.56 |
| 137 | 40.71 | **40.97** | +0.26 |

Mean +0.33, ahead on all four (and on the five investigation seeds with the simpler pool3).

PR 61's rule on the pooled values (`rule16384_pooled_s113`, `_s127`): no deck changes on either
seed. With three campaigns pooled, every own row of the Thanos lists is precise enough that the
old per-row rule and the pooled rule pick the same cards.
