# Refine cut ranking and filler floor: results (13 Dec 2026, SIM 29)

Pre-registered in `PREREG.md`. Cloud bench run 49059562149 (`.github/workflows/bench.yml`,
binary in `BINARY.txt`), Thanos gate run locally.

## Verdict: no effect. Neither variant is adopted; both stay as off-by-default bits.

| | seeds | decks changed | panel mean per seed | 8-seed mean |
|---|---|---|---|---|
| 4096 shrunk cut ranking (refine bench, 3-min budget) | 685-692 | 0 of 176 | all +0.00 | +0.00 |
| 8192 filler floor on point estimate | 693-700 | 2 of 352 (Storm #1 twice: +1.3, +2.2) | +0.00 ... +0.05 | +0.01 ± 0.01 |

Both are far from the z ≥ 2.24 bar because they change almost no deck. Per the
pre-registration that is "no effect", not a loss.

Thanos 75 gate (Brom's pool, Dec 17 list, 6,000 games, `--refine`, `OPT_BUDGET_MIN=10`):
every arm (draft, draft with 8192, refine 9999, refine with 4096, refine with 8192) is the
same deck: gap -0.72 / -0.19 / -0.53 on seeds 1010 / 1011 / 1012 (1009, exploratory: -0.67).

## Why nothing moved

- Shrinking does change which cuts refine tries (Thanos: Rage into the Valley gives way to
  Red Hulk; `thanos_cut_trace.txt`), but refine keeps a change only when it holds at
  z ≥ 2 on fresh games. With the app's time budget its best path on Thanos measures
  +0.9 ± 0.6 and is dropped either way. Across the panel, every refined deck ended the
  same with and without the variant. Where value_refine nominated, the swap search never
  ran (second arm in 0 s in the logs): 64 of the 176 refine builds, so 4096 was exercised
  on 112 builds (reviewer count). The null stands.
- Artifist Acumen and Panther Pounce do enter Thanos's pool under 8192, but they still lose
  on score, so the draft doesn't change. The floor is not what keeps them out.

So the remaining Thanos gap (-0.44 ± 0.11 over seeds 1006-1008 and 1010-1012, SIM 28/29)
is held by measurement power and the acceptance bar, not by cut ranking or the filler
rule. M5 (target -0.5) stays "met on the point estimate, not beyond CI".

## Kept from this work

- `lab::shrunk_worth` / `lab::value_prior`: a standalone prior a search can reuse. Card values
  predict single-swap gains in the Thanos 75 list with correlation 0.78 (pod) / 0.64
  (field) (`fit_prior.py`, `swaps.tsv`).
- `builder_bench` `BENCH_REFINE` / `BENCH_POOLS` / `BENCH_PART`, `builder_gate`
  `REFINE_VARIANTS` / `GATE_SEEDS` / `GATE_LAB_TEXT`, lab `MSH_LAB_TRACE`, and the
  `bench` workflow for cloud benchmark runs.
