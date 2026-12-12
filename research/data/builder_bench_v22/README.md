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

## Methodology audit re-check (12 Dec, after review hold)

The audit (`/mnt/project-files/audit/methodology/findings-2026-12-12.md`) held the pooled export above:
on Brom's pool the Thanos gate built worse with it (-3.07 vs main -1.86, one gate seed), and the 60- and
75-card campaigns disagree beyond their errors (tau 0.2-0.46). Cause of the Thanos loss: the export keeps
only the newest campaign's deck keys, so main's owner_Thanos_S5/S6 rows (five campaigns) were dropped and
Thanos kept only the one-campaign owner_Thanos_75 rows (about ± 0.5).

Variants (`export_values.py`, all `--commit ec72db5 --pool 07f4923,a61a571,bd64a7a,78a86f0,524a618,b732666 --sim 22`):

| name | extra flags | what |
|---|---|---|
| v1 | (none) | the export above |
| vA | `--alias owner_Thanos_75=owner_Thanos_S6` | S6 list rows count as earlier rows of the 75 list |
| vB | vA + `--align 1` | per (campaign, deck) offset to the newest removed, campaign tau^2 added |
| vC | vA + `--align 1`, pool 07f4923 only | typical campaigns only |
| **vD (shipped)** | vB + `--center ec72db5,07f4923` | each deck moved to the consensus zero of independent baselines; the two typical campaigns drew the same baseline cards (`--typical-seed 1`) so count as one |

Decision rule, fixed before the confirming runs: pick on selection seeds (bench 557/563/569, gate seed 1)
the variant with the best bench gain whose Thanos gate is not behind main; confirm on held-out bench
seeds (8) and gate seeds 2-4 (`GATE_SEED`, new in builder_gate); ship only if the bench holds and the gate
is not worse. All runs on SIM 22 code (ec72db5 + test fix), builder_bench 1000, builder_gate 6000 games
without refine (as in the audit). Files in `audit_2026-12-12/`.

Selection (panel mean win rate, gain over main):

| seed | main | v1 | vA | vB | vC | vD |
|---|---|---|---|---|---|---|
| 557 | 20.91 | +2.58 | +2.97 | +2.37 | +1.01 | +2.18 |
| 563 | 21.60 | +2.44 | +2.50 | +2.69 | +0.98 | +1.94 |
| 569 | 22.18 | +2.13 | +2.56 | +2.00 | +0.49 | +2.22 |
| Thanos gate seed 1 (gap to Dec 17 list) | -1.39 | -1.80 | -2.13 | -2.51 | -1.98 | **-0.18** |

vA's gate stayed behind main on gate seeds 2-4 as well (-2.13 / -2.33 / -2.69 vs -0.75 / -1.95 / -1.46):
the 75-card campaign measures Rapid Rescue, Quinjet and Ninja of the Hand lower for Thanos, and with the
newest campaign's zero point they fall under the filler floor (`MEASURED_JOB_FLOOR`, an absolute level).
Centring moves Thanos's zero up 0.5, which keeps them. vD picked.

Held-out (vD vs main):

| bench seed | 571 | 573 | 577 | 579 | 583 | 587 | 589 | 593 |
|---|---|---|---|---|---|---|---|---|
| main | 23.21 | 21.29 | 21.61 | 21.00 | 21.64 | 21.06 | 22.14 | 21.50 |
| vD | 24.83 | 23.56 | 23.40 | 22.71 | 23.81 | 22.55 | 24.58 | 23.97 |
| gain | +1.62 | +2.27 | +1.79 | +1.71 | +2.17 | +1.49 | +2.44 | +2.47 |

**+1.99 ± 0.14 (95% CI +1.66 to +2.32, t7), ahead on 8 of 8**; the two Thanos builds +4.3 ± 0.8.
Thanos gate seeds 2-4: vD -0.95 / -1.06 / -0.68 vs main -0.75 / -1.95 / -1.46 (vD +0.49 on average;
-0.20, +0.89, +0.78), so not worse. Both arms' gate builds still trail the hand-tuned list, which stands.
Engine note: main moved to SIM 23/24 while these ran (SIM 23 crashed in peer-field games until 24), so
the confirming runs stayed on SIM 22, the engine the campaign measured. Rows stay stamped 22.

Future typical campaigns: use a new `--typical-seed` each campaign, so pooled campaigns don't share
baseline cards.
