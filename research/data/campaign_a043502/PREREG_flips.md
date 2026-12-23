# Pre-registration: rank-flip top-up (stage 4), 14 Dec 2026 ~08:10 UTC

Written before any stage-4 game is played.

## Why
PR 171 (export A = s1+s2) passes the bench (pooled +0.41 ± 0.08 over 12 seeds incl. reviewer
755-758) but fails the Thanos 75 gate on the paired reading: A minus main over gate seeds
1028-1031 = -0.53 ± 0.09, worse on all 4. Cause: Ghalta the Unstoppable (owner_Thanos_75)
0.874 ± 0.262 on main -> 0.327 ± 0.197 in A, now below Super Villain Lockup (0.571), and the
draft swaps Lockup in; direct play says that swap is -0.33 ± 0.17 in the field. The stage-3
cut line was drawn on the input deck (the Dec 17 list), where both cards are outside, so it never
re-measured them. A value move that crosses a cut line is exactly where a noisy estimate changes
builds, so those cards get more games. General rule, not a per-card patch.

## Stage 4
- Picks: `research/tools/flip_pick.py <campaign> <main values> values_A.tsv picks4` with main =
  0254ba9's data/sim_card_values_default.tsv. Per deck, rank the cards that have rows in both
  files by old and new value, cut at K = number of the deck's own spells with rows; flips = cards
  above the cut in one ranking and below in the other. 162 cards over 21 decks (owner_Thanos_75:
  Ghalta the Unstoppable, Pet Avengers).
- Run: campaign.yml, code a043502 (SIM 32, same binary as s1-s3), stage 4, 8000 games, seed 95.
- Export A' = s1+s2+s4 with exactly A's export flags (s3 rows still out).

## Tests (fresh seeds from the ledger)
1. Bench: builder_bench main values vs A' values, seeds 759-766 (8). Pass: mean > 0 at z >= 2.
2. Thanos 75 gate, paired: builder_gate 6000 with main and with A' on gate seeds 1032-1035, same
   seed both arms; statistic = mean over seeds of (A' gap - main gap) with its se. Pass ("not
   worse"): mean + 2 se >= 0. Unpaired single-gate CIs are not used for this.
3. Ship A' only if 1 and 2 pass. If Ghalta's topped-up value still ranks it below Lockup, the gate
   result stands as measured and A' does not ship; report it as a values-vs-play disagreement.

## Results (14 Dec ~09:30 UTC)
- Stage 4: run 49238844863, 162 cards, rows in results.tsv (stage 4). Export A' =
  export/values_Aprime.tsv (A's flags; A reproduced byte for byte from the same table minus
  stages 3-4 first).
- Ghalta the Unstoppable (owner_Thanos_75): A 0.327 ± 0.197 (25,000) -> A' 0.264 ± 0.146 (33,000).
  The 8,000 new games (raw -0.30 ± 0.22) agree with s1/s2: the top-up confirms the low value.
  Super Villain Lockup was not a flip (outside the cut in both rankings) and stays 0.570 ± 0.234.
- Thanos gate, paired, same seed both arms (export/gate_1032-1035_*.txt):

  | seed | main | A' | A' - main |
  |---|---|---|---|
  | 1032 | -0.89 | -1.26 | -0.37 |
  | 1033 | -0.43 | -1.04 | -0.61 |
  | 1034 | -0.05 | -0.75 | -0.70 |
  | 1035 | -0.53 | -0.80 | -0.27 |
  | mean | | | **-0.49 ± 0.10** |

  A' builds the same draft as A (Super Villain Lockup for Ghalta the Unstoppable). Fails
  (mean + 2 se = -0.29 < 0). Per rule 3, A' does not ship; the bench (759-766) was not run, since
  it cannot change the decision. Seeds 759-766 stay unused.
- Reading: values say Ghalta - Lockup = -0.31 ± 0.28; direct play in the draft says +0.33 ± 0.17
  (field). Disagreement 0.64 ± 0.33 (z ~1.9). Ghalta is now well measured; Lockup (17,500 games,
  se 0.23) is the noisier side, and a rank-flip rule cannot reach it because the builder picks it
  for its removal role, not its value rank.
