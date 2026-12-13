# campaign_fe9df57: planeswalker re-measure on SIM 30 (13 Dec 2026)

Why: SIM 30 (PR 148) has every bot keep its non-token planeswalkers alive (PW_KEEP). Drift
check (seed 30101, `/mnt/project-files/sim30_drift_check/`): The Theorist, Jace Beleren
+2.99 -> +5.75 in Drake's deck and +2.12 -> +4.14 in JD's; Will's four planeswalkers
+0.38 mean; non-planeswalkers flat. So only planeswalkers are re-measured.

- Code: main fe9df57 (SIM 30). Inputs: copied unchanged from campaign_ec72db5 (same frozen
  data, decks and pool), so rows line up with the pooled 75-card values.
- Stage 2 only: picks2/<deck>.txt = every planeswalker in campaign_ec72db5's picks3 for that
  deck (legal in its colours) plus any in the deck: 139 measurements over 21 decks.
- measure_commander --typical 5 (as DECKS.txt), 2,000 games per card, seed 91.
- Export: pooled with the earlier campaigns; the pooling rule drops an older row that
  differs from this campaign's by more than 3 se.

## Pre-registered check (before running)
- Export: shipped flags (`--commit ec72db5 --pool 07f4923,a61a571,bd64a7a,78a86f0,524a618,b732666
  --alias owner_Thanos_75=owner_Thanos_S6 --align 1 --center ec72db5,07f4923`) with this
  campaign's rows added as stage r30 (they replace the card's rows in that deck), `--sim 30`.
  Without them the export reproduces main's file byte for byte.
- builder_bench, 1,000 games, `BENCH_SEED` 709-716, old (main) vs new values on the same seed;
  statistic = per-seed panel mean of per-deck paired differences (`BENCH_DUMP`), mean over 8
  seeds ± sd/sqrt 8. Ship if not worse beyond CI (mean > -2 se) — the change fixes a known
  engine-driven shift, so "at least even" is the bar, not a gain.
- Thanos 75 gate (Brom's pool, Dec 17 list, 6,000 games, no refine), `GATE_SEEDS=1022,1023,1024`,
  old vs new: new not worse beyond CI.

## Amendment (13 Dec ~09:05 UTC, after 2 of the 8 pre-registered seeds were read)
The pre-registered export *replaces* each deck's ec72db5 planeswalker row with this
campaign's single 2,000-game row, so precise pooled values become noisy ones (e.g. Liliana in
JD's deck ±0.19 -> ±0.39), and the first two seeds read -0.10 / -0.15 with planeswalkers
swapped out of decks on noise. Second candidate, pre-registered here before its own seeds:
`export_values.py --redo-pool 3` (new flag): a re-measured row joins the campaign's own row
unless they differ by more than 3 se (`export/values_redo_pool.tsv`). Bench on fresh seeds
717-724 on GitHub runners (run `pw_values_bench`, rows o = main values, p = redo-pool),
same statistic and bar. The pre-registered replace export (seeds 709-716) is reported in
full either way. Thanos gate 1022-1024 for whichever export is proposed.

## Results
- Replace export (pre-registered, seeds 709-716, local): -0.10 / -0.15 / -0.13 / -0.00 /
  +0.04 / +0.13 / -0.18 / -0.13, mean **-0.07 ± 0.04**; 5-10 of 44 decks change per seed
  (`bench_replace/`). Just inside "not worse beyond CI".
- Redo-pool export (amendment, seeds 717-724, GitHub run pw_values_bench): -0.15 / +0.05 /
  -0.04 / +0.03 / -0.05 / +0.04 / -0.01 / +0.01, mean **-0.02 ± 0.02**; 2-5 of 44 decks
  change (`research/data/pw_values_bench/`). Flat.
- Thanos gate: Brom's pool holds no planeswalker, so the Thanos build is the same deck under
  all three value files (`pwgate_*.txt`, gap -0.17 ± 0.40 on the default gate seed; main's
  builder_gate has no GATE_SEEDS yet, so 1022-1024 were not used). Not worse by construction.
- Shipped: the redo-pool export (`data/sim_card_values_default.tsv`, stamped 30). The Theorist,
  Jace Beleren +3.39 -> +4.35 mean over 12 decks; other planeswalkers move within about
  ±0.4; non-planeswalker rows shift by the re-aligned deck offsets only (mean |d| 0.002,
  max 0.21). Stamp 30 = values carried forward on SIM 30 per the drift check.
