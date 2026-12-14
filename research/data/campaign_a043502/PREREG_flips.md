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
