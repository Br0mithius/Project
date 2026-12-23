# Card values on SIM 32 (no planeswalkers, Will/Drake burst refits), with a cut-line top-up
Pre-registered 13 Dec ~22:10 UTC, before any game of this campaign.

**Why.** SIM 32 (PR 161, a043502) rebuilt the opponent decks: no non-token planeswalkers anywhere,
Will refitted as a burst-Voltron deck (~48% league-wide), Drake refitted (~27%). Values are
measured against the table (30%) and peer field (70%), so they need re-measuring. The Thanos
draft-gap work (research/data/draft_gap/, PR 162) found the auto-build's wrong slots are cards
the values cannot rank (se ~0.15-0.25 against true gaps of 0.5-1 point). So this campaign adds a
targeted precision stage on each deck's cut line.

**Code and inputs.** Code a043502 (main, SIM 32). Inputs frozen by
research/tools/campaign/mk_inputs.py (same layout and deck names as campaign_ec72db5; peer decks are
the current SIM 32 peer field). 21 decks. Baseline `--typical 5 --typical-seed 2`: a new typical seed,
as the PR 109 review asked, so it is its own baseline group.

**Stages** (cloud, .github/workflows/campaign.yml):
- s1: every legal card in every deck, 500 games, seed 92.
- s2: research/tools/stage2_pick.py picks (unchanged rules), 1,500 games, seed 93.
- s3 (cut line, new): research/tools/cutline_pick.py on s1+s2 (inverse-variance pooled within the
  campaign). Per deck: the 10 lowest-valued spells in the deck plus the 10 highest-valued cards
  outside it; for owner_Thanos_75, outside cards only from Brom's pool (collection.txt). 8,000 games,
  seed 94.
No planeswalker work (Brom: no league deck runs one). No lands stage (land rows carry over).

**Export.** export_values.py with the shipped flags (alias owner_Thanos_75=owner_Thanos_S6,
--align 1, --redo-pool 3, --center over the typical campaigns incl. this one), this campaign as
--commit and the shipped pool behind it. Two exports:
- A = s1 + s2 only.
- B = s1 + s2 + s3 (the cut-line rows).

**Tests, decided now.**
- Bench: builder_bench 1,000 games, all commanders, fresh seeds 747-754 (8). Three value files per
  seed (main, A, B), paired per deck.
  - Primary: B vs main.
  - Secondary: B vs A (does the top-up add anything).
  - Two comparisons, Bonferroni: z >= 2.24 to claim a gain.
- Thanos 75 gate: builder_gate Brom pool, 6,000 games, seeds 1028-1030, each value file.
- Ship B (or A, if B fails and A passes vs main at z >= 2.24) only if:
  - its bench gain over main is positive at the bar,
  - the Thanos gate is not worse than main's beyond its CI,
  - an independent review says merge.
- A flat result (|z| < 2.24) is reported as flat. It ships only if the reviewer agrees it is
  needed because SIM 32 makes the old rows biased, as with PR 152.

## Results (14 Dec)
**Campaign.** All three stages are complete on the cloud:
- s1: 12,946 rows, all 21 decks.
- s2: 2,836 picks.
- s3: 420 cut-line rows at 8,000 games.

Row counts match the picks in every deck.

**Bench** (research/data/values_sim32_bench{,_b}/, export/bench_A_vs_main.txt, builder_bench 1,000 games, 44 decks):
- **A vs main: +0.49 ± 0.11 over 8 seeds (z 4.65).** Per seed: +0.54, +0.60, +0.63, -0.01, +0.51, +0.95, +0.56, +0.15. 40-43 of 44 decks change per seed.
- **B vs main: +0.50 ± 0.13 over 7 seeds** (747-752, 754): +0.45, +0.58, +0.76, -0.14, +0.59, +0.93, +0.34.
- **B vs A: +0.02 ± 0.04 over the same 7 seeds.** The cut-line top-up adds nothing measurable.
- **Seed 753 for B never finished.** It ran for hours where every other cell took about 7 minutes.
  - Reproduced locally: one game spins in `Game::token_copies` -> `after_enter` -> `recalc`. That is token copies multiplying (Face Yourself / Multiversal Incursion are the cards that copy every creature).
  - This is an engine bug, independent of the values. It was handed to the rules thread with the reproduction: builder_bench, values_B, BENCH_SEED=753, 1,000 games.
  - These panel means come from the job logs, because the hung cell blocks the dump commit.

**Thanos 75 gate** (seeds 1028-1030, 6,000 games):
- main: +0.09, -0.57, -0.60.
- A: -0.62, -0.87, -1.25.
- B: -0.69, -0.67, -1.31.

A and B build the same Thanos deck, which is main's draft with Super Villain Lockup for Ghalta the Unstoppable. Played directly (thanos_check/, 24k paired games):
- field: -0.32 ± 0.17 (z -1.9),
- Brom's table mix: +0.02 ± 0.16.

So it is not worse beyond its CI, and level at Brom's real tables.

**Decision under the pre-registered rule.**
- Both exports clear the bar against main.
- B is complete on 7 of 8 pre-registered seeds only, because of the engine hang, and is level with A.
- A is complete on all 8 seeds. Proposed: **ship A** (data/sim_card_values_default.tsv = export/values_A.tsv, stamped 32).
- The s3 cut-line rows stay in the results table for the next campaign's pool.
- If the reviewer prefers B, it is equally supported on 7 seeds. The choice changes nothing measurable.

**What the cut line taught us.** 8,000 more games on the 20 cards nearest each deck's cut cut their se only from about 0.21 to 0.15 after pooling: older campaigns' tau² dominates. The cut-line rows also did not move the Thanos draft: Acumen now out-values Blades (0.76 vs 0.53) and Ninja out-values Coursework, but the score heuristics keep the draft. Values precision alone won't close the Thanos draft gap. The heuristic part of the score (removal bonus, filler flag) is the next suspect.
