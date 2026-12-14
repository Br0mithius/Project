# Refine close-call nomination, variant 65536 (pre-registered 13 Dec, committed 11:03 UTC before the gate and bench results, SIM 30)

Diagnosis (research/data/draft_gap/RESULTS.md): the Thanos draft's wrong slots are swaps the card
values misrank inside their noise (Ninja 0.41 vs Infinite Coursework 0.49, Acumen 0.55 vs
Vindictive Triumph 0.68, Pounce 0.57 vs Warrior's Blades 0.50; se ~0.15 each), and value_refine
only plays swaps whose add out-measures the cut by >= 0.35, so it never tests them.

Change (off by default): value_refine ranks every (bench card, one of the deck's 8 lowest-valued
spells) pair by z = (add - cut) / sqrt(se_add^2 + se_cut^2), takes the 6 best bench cards with
their 3 best cuts each (same budget as today: 6 cards x 3 cuts), no gap threshold. Everything
after nomination (1.5 se hold, fresh-game confirm, z >= 2 keep) is unchanged.

Bench: builder_bench refine mode (BENCH_REFINE=3, BENCH_POOLS=1, 1,000 games), all commanders,
fresh seeds 729-736 (8 seeds; 725-728 were the PR 152 reviewer's), variant 65536 vs 0, cloud run
`refine_close_calls`. Thanos gate: builder_gate Brom pool 6,000 games --refine,
REFINE_VARIANTS=65536, OPT_BUDGET_MIN=10, seeds 1025-1027.

Ship rule (decided now): adopt only if the bench mean over 8 seeds is > 0 at z >= 2 (single
pre-registered comparison) AND the Thanos gate 65536 arm is not worse than arm 0 beyond its CI.
Otherwise it stays off and is reported as a null, like 4096/8192/32768.
Secondary (descriptive): how many of 176 refined decks change, and whether the Thanos refine
nominates and keeps any of Ninja/Acumen/Pounce.

## Amendment (13 Dec ~14:45 UTC, before any 65536 result was seen)
The first bench (cloud run 49101615202, seeds 729-736) is INVALID: builder_bench's refine mode cached
value_refine's result per deck across arms (written for 4096/8192, which value_refine does not
read), so the 65536 arm reused arm 0's decks and reported 0 of 176 changed by construction. The
cache is now keyed by the variant bits value_refine reads (65536). Re-run on fresh seeds 737-744,
same settings and ship rule; 729-736 are recorded in the ledger as spent (arm 0 only).
