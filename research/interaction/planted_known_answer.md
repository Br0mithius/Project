# Planted known-answer test (13 Dec 2026)

Question: can the optimiser recover a known answer? We took Brom's tested Thanos 75-card list
(`league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt`) and planted three known
mistakes. Three of its strongest measured cards were swapped for three of the weakest cards
in the shipped values, in Thanos rows:

| Removed (value, owner Thanos row) | Planted in (value) |
|---|---|
| Doctor Doom (+3.04) | Liliana the Repentant (-2.33, peer row) |
| Zetalpa, Primal Dawn (+3.23) | M.O.D.O.K. (-1.76, peer row) |
| Thor, God of Thunder (+1.75) | Bullseye, Death Dealer (-1.40, owner row) |

The three removed cards stay in Brom's pool, so the known answer is reachable from the bench.
The planted cards are not in his pool. Files: `planted/thanos_planted3.txt` (start),
`planted/thanos_planted3_optimised.txt` (result), `planted/run_log.txt` (log without pair lines).

Run: `IX_DECK=research/interaction/planted/thanos_planted3.txt IX_REF=<tested list> IX_SEED=901001
IX_GATE_SEED=10901 IX_GATE_GAMES=6000 interaction_lab <data> <tested list> 2`, default plan
(480 variants x 300 games, confirm 6,000 games, kappa 2). The binary is the PR 114 branch at
2e04ff9 (SIM 28; SIM 29 left league games unchanged). It ran on 4 cores and took 38 minutes.
Seeds 901001 and 10901 are new (ledger: planted test).

## Result

- Round 1 cut all three planted cards. The model's weakest deck cards were Bullseye -0.56,
  Liliana -0.51 and M.O.D.O.K. -0.27, and its best bench cards were Zetalpa +1.68 and
  Doctor Doom +1.51. The proposal also swapped in Ghalta the Unstoppable, Pet Avengers,
  Ravening Warg, Doc Samson and Forest for Panther Pounce, Saheeli, Stony-Voiced Goblins,
  Plains and Swamp. It was confirmed at +6.03 ± 0.38 on fresh games and kept.
- Round 2 proposed Thor back as its top bench card (+0.57), together with four other swaps.
  On fresh games that proposal measured +0.68 ± 0.39, below the z>=2 gate, so it was not kept.
- Judging, on 6,000 games per set with their own seed, gain vs the planted start:
  - optimised: **+6.98 ± 0.38** (table +8.28, league +6.42)
  - Brom's tested list, the known answer: **+6.89 ± 0.34** (table +7.70, league +6.55)

The optimiser recovered the whole planted loss: 101% of the gap, and the difference to the
known answer is +0.09 (within noise). It found the three bad cards and two of the three
removed good cards. For the third slot it found substitutes of about equal strength.

Limits: this is one seed on one commander. Judging used the search opponents (no `IX_HOLDOUT`
split), so it shows recovery, not generalisation. The held-out generalisation test is the
pre-registered confirmation (CONFIRM_PLAN.md). Pair terms again added nothing: held-out
error was 1.44 with pairs vs 1.40 cards-only.
