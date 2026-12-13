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
