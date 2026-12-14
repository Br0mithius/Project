# Why the SIM 32 values (A) build Super Villain Lockup over Ghalta the Unstoppable (14 Dec, exploratory)

These are exploratory notes, not pre-registered. Variant 131072 was a local patch to src/cohesion.rs on branch claude/builder-role-picks-1797239136. It is not merged, because it had no effect on the Thanos draft.

- The draft score is about 98% measured value. The removal or role bonus does not decide this pick:
  explain_build gives Lockup +0.4 (score 6.41) and Ghalta +0.4/+0.5 (6.54/6.71) under A and A'.
  - `power_for` Thanos: main Ghalta 0.68, Lockup 0.43. A Ghalta 0.47 ± 0.13, Lockup 0.39 ± 0.13.
    A' Ghalta 0.40, Lockup 0.39. The values tie.
- The filler pre-filter is asymmetric. A card without a job leaves the pool unless value - 1 se >= level + 0.23
  (Thanos 0.50). A card with a job (Lockup: Lock) stays in the pool whatever its value. Under A, Ghalta is filler.
- Variant 131072 makes a job-less card filler only when value + 1 se < floor. Ghalta then stays in the
  pool, but the draft is unchanged (gate builder_gate 200 games, A and main: same decks).
  - Ghalta's edge over Lockup in context is 0.3 score points, under the upgrade pass's 0.5 noise
    margin (UPGRADE_MARGIN_MIN), so the pass does not swap.
- The app's refine stage (builder_gate --refine, OPT_BUDGET_MIN=10, seed 1036) leaves both drafts
  as they were. On that seed the A draft was ahead: -0.03 vs main -0.37 (+0.34).
  - Paired A - main over 9 seeds (1028-1036): -0.71, -0.30, -0.65, -0.46, -0.37, -0.61, -0.70, -0.27, +0.34.
    Mean -0.41 ± 0.11.
- Reading: within the values' precision Ghalta and Lockup tie, while the gate's play prefers Ghalta.
  No general builder rule separates two cards whose measured values tie. Only playing the swap does,
  and value_refine does not nominate it (gap < 0.35). Variant 65536, which nominates close calls by z,
  was null on the bench (13 Dec).
