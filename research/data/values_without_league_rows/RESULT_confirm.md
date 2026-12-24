# The last try for the same values file (plan: `PREREG_confirm.md`)

**Commit for all runs: 73c89081** (main right after PR 320 merged, SIM 88), written here before the first game.

## Verdict: part 1 fails at the stress tables. Main keeps its values, and this file is closed

± is one standard error over the unit; bounds are one-sided 95%. L's draft minus main's, each table the mean of three focus settings.

| Part | Realistic tables | Stress tables | |
|---|---|---|---|
| 1. Brom's pool, 16 seeds | +6.11 ± 0.09, bound +5.95, 16 of 16 ahead | **-0.46 ± 0.12**, bound -0.68, 3 of 16 ahead; needed mean >= 0 and bound >= -0.25 | **fails** |
| 2. 32 fresh pools | +13.42 ± 0.57, 32 of 32 ahead | +1.40 ± 0.45, 22 of 32 ahead; average of the tables +7.41 ± 0.46, bound +6.63 | passes |

Part 3, played by reviewer 1 on 256 other commanders (`builder_bench`, 8 seeds; Thanos isn't among them, and the games aren't at Brom's tables): **+0.98 ± 0.20**, t = 4.83 against a
bar of 3.50, 8 of 8 seeds ahead, 160 of 256 commanders gained: passes. It was played to the end after part 1 had failed, as the plan
asks, and read only after the verdict. The reviewer's repeat of part 2 was not needed. The 7 commanders nobody had played: +1.57 ± 0.25
over 4 seeds, but ± 0.8 with the commander as the unit.

By focus, stress tables: on us +0.11 ± 0.14, on nobody -0.64 ± 0.18, on Will -0.86 ± 0.17 (part 1); +2.68, +1.42 and +0.09 (part 2, each about ± 0.5).
For information, `builder_gate` (6 seeds): -0.92 ± 0.13, behind on all 6. The first test read -0.65 ± 0.07 there.

The plan said a fail at any part closes this file, whatever the reason, with no further try. The softer rule that
was discussed (the lower bound only) would have failed it too. Raw output: `results_confirm/` (`summary.txt` from `analyse_confirm.py`; part 3 in `part3_reviewer/`). Nothing crashed.

## Read, not decided on
- The drafts from Brom's pool are the same two decks as in `RESULT.md`. There they were compared only with the focus on us, where they are
  level at the stress tables here too (+0.11). The loss shows when those tables aim at Will or at nobody, as it did for the Dec 24 list
  against the Dec 17 list (`TRADE_TARGETS.md`).
- Over fresh pools the new values draft better Thanos decks, but most of that gain comes from the soft realistic tables (+13.4 against
  +1.4 at the stress tables). On Brom's own pool main's draft is ahead at the stress tables. One pool is one deck pair; it was given a veto on purpose, because it's Brom's.
