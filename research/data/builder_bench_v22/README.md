# Builder benchmark on SIM_VERSION 22 (75-card singleton, Reality Fracture cards), 12 Dec 2026

`builder_bench <data/* + research/s6_setup/*> 1000` built from main a6c6b51 (PRs 97-103) plus the
typical-baseline code, fresh seeds 521 / 523 / 541 / 547.

- `main_v21_s*`: the shipped values before this change (SIM 21 pool, 60-card, vanilla baseline; stale on 22)
- `v22_alone_s*`: campaign_ec72db5 alone (75-card decks, typical-card baseline)
- `v22_pooled_s*` (**shipped**): `export_values.py --commit ec72db5 --pool 07f4923,a61a571,bd64a7a,78a86f0,524a618,b732666 --sim 22`
  (the 75-card campaign joined with the SIM 21 typical-baseline campaign and the five vanilla campaigns;
  81-342 older values per campaign left out as changed by more than 3 se)

| seed | main (v21 pool) | v22 alone | **v22 pooled** | pooled - main |
|---|---|---|---|---|
| 521 | 21.84 | 21.67 | **24.14** | +2.30 |
| 523 | 21.02 | 20.35 | **23.17** | +2.15 |
| 541 | 22.02 | 21.95 | **24.40** | +2.38 |
| 547 | 22.84 | 21.59 | **24.35** | +1.51 |

Pooled: **+2.09 ± 0.20, ahead on all four**; Thanos builds +1.4 / +1.5; worst The Lord of the Eagles -4.0,
Doctor Doom -2.3 / -1.3. The new campaign alone is -0.54: one campaign carries deck-wide offsets (with
the typical baseline, each deck's 5 sampled baseline cards set its zero point: King T'Challa's values
sit 0.9 below main's, and its builds lose 8 points), and pooling across campaigns averages them out,
as it did for the vanilla campaigns (7 Dec).
