# Thanos draft gap: slot decomposition (SIM 30, 13 Dec)

Pre-registration: PREREG.md. Decks: decks/ (mk.py). Outputs: field_30201.txt, pod_30203.txt,
measure_30211.tsv. 12,000 paired games per deck; differences vs the draft D0 in win-rate points.

| deck (change from draft D0)                         | field 30201   | pod 30203    |
|-----------------------------------------------------|---------------|--------------|
| H hand list (Dec 17)                                 | +1.06 ± 0.47  | +0.14 ± 0.38 |
| s1 Ninja of the Hand for Infinite Coursework         | +1.19 ± 0.25  | -0.03 ± 0.20 |
| s2 Artifist Acumen for Vindictive Triumph            | +0.77 ± 0.24  | +0.12 ± 0.21 |
| s3 Panther Pounce for Warrior's Blades               | +0.73 ± 0.24  | +0.08 ± 0.20 |
| s4 HULK SMASH! for Ghalta the Unstoppable            | +0.03 ± 0.24  | +0.19 ± 0.20 |
| s5 Saheeli for Kree Sentinel                         | -0.99 ± 0.21  | -0.61 ± 0.18 |
| s6 Swamp for Warrior's Blades (33rd land)            | +1.06 ± 0.26  | +0.08 ± 0.22 |
| s7 hand list's lands for 2 Plains + Blades           | +1.94 ± 0.35  | +0.36 ± 0.29 |
| s8 Ninja+Acumen+Pounce for Coursework+Triumph+Blades | +2.84 ± 0.37  | +0.57 ± 0.30 |
| s9 Ninja+Acumen + hand lands for those 3 + 2 Plains  | +2.92 ± 0.45  | +0.96 ± 0.36 |

By the pre-registered reading (field >= 2 se, pod not below -1 se) s1, s2, s3, s6 and s7 count;
s4 does not; s5 confirms the draft is right to play Kree Sentinel.

**Where the gap is.** The draft is right on Kree Sentinel, Pet Avengers and Ghalta (the hand list
lacks them). It is wrong on three spell slots (Ninja, Acumen, Pounce out for Coursework, Triumph,
Blades) and on the 33rd land. All of it shows in the peer field; in Brom's pod (Will/Drake/JD) the
draft and the hand list are level (+0.14 ± 0.38) and every single reversion is within 1 se of 0.
The gate's -0.47 is the field-weighted referee (70% peer field).

**Cause, per slot (explain_build on SIM 30):**
- Not synergy: on SIM 28 an additive per-card model fits the 42-swap matrix to residual sd 0.19,
  under the per-cell noise (0.30); grouped reversions here add up (s1+s2+s3 = 2.69 vs s8 2.84).
- Not role quotas: the Lock quota (5) is met by the hand list without Coursework; removal and
  card-advantage quotas are 0. Triumph and Blades get in on score (Triumph 7.12: "efficient
  removal" plus power 0.68), not a quota.
- Partly the filler floor: Acumen and Pounce have no job and sit at the floor (0.55/0.57 vs
  level + 0.23 = 0.53, filler on the lower bound). Variant 8192 already lifts that and did not
  change the Thanos build: they still lose on score.
- Mainly the card values. Deck-aware powers: Ninja 0.41, Coursework 0.49, Acumen 0.55, Triumph
  0.68, Pounce 0.57, Blades 0.50, each ± 0.15. Paired games say Ninja beats Coursework by about
  1.2 in the field; the values rank them the other way, within their noise. The SIM 30 re-measure
  (measure_30211.tsv, 4,000 games each, --typical 5) reads all nine cards between -0.36 and -0.15
  ± 0.28: a common shift from SIM 22 (about -0.6), and still no ranking between them.
  Unpaired single-card values cannot separate cards 0.5-1 point apart; paired swaps (same library
  slots) can, at about 4x the precision per game.
- Why refine does not repair it: value_refine nominates a swap only when the bench card
  out-measures the cut by >= 0.35, so swaps the values misrank are never played. The swap search
  (`optimize`) runs only when value_refine nominates nothing.
- The 33rd land: held off by design. land_cap = 32 of 75 because the simulator's mana sinks hide
  flooding and keep rating "one more land" as a gain. The +1.06 field / +0.08 pod reading is that
  bias as much as a real gain; not changed here.

Fix tried next: PREREG_close_calls.md (variant 65536, refine nominates close calls by z): NO EFFECT on the bench (-0.00 ± 0.11, 8 seeds), see RESULTS_close_calls.md.

At Brom's tables (13 Dec seating rule, `pod_compare --mix research/tools/pods/brom_top_table.tsv`, SIM 31, seed 31121, 24k): hand list +0.48 ± 0.29 over the draft, three spells back +1.01 ± 0.23, plus the hand list's lands +1.31 ± 0.27 (mix_31121.txt). So the gap is not only in the peer field.

Process note (review of PR 162): the slot-decomposition PREREG.md was committed together with its
results, so git cannot show it came first. It is diagnostic and chose no fix; the fix's own
pre-registration (PREREG_close_calls.md) was committed on its own before any result. s5 (field
prefers Kree Sentinel over Saheeli by about 1 point) is a sim reading: Brom rejected that swap, and
it shrinks to +0.25 against the tough Will/Will/Drake table (thanos_gap/kree_calibration).
