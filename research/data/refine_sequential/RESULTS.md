# Sequential final check in refine (variant 32768): results (13 Dec 2026, SIM 30)

Pre-registered in `PREREG.md`. Cloud bench run 49079482139 (`BINARY.txt`), gates local.

## Verdict: no effect. 32768 is not adopted; it stays an off-by-default bit.

| measurement | seeds | result |
|---|---|---|
| bench, all commanders, refine 3-min budget | 701-708 | per seed +0.00 / +0.00 / -0.06 / +0.00 / +0.06 / +0.00 / -0.02 / +0.00; mean **-0.00 ± 0.01**; 3 of 176 decks changed |
| Thanos gate, auto-build draft | 1013-1015 | -0.35 / -0.75 / -0.32, the 32768 arm the same deck as 9999 |
| planted (Dec 17 list minus Quinjet and Ninja) | 1016-1018 | both arms identical: value_refine nominated and kept Saheeli -> Quinjet, Infinite Coursework -> Kree Sentinel (+1.5 ± 0.2), so the final check never ran; result +0.46 / +0.83 / +0.24 over the list |
| planted null (the Dec 17 list itself) | 1019-1021 | both arms identical (value_refine again): +0.45 / +0.44 / +0.05 over the list |

Bar (bench z >= 2) not reached: the rule changes almost no deck.

## Why

- In 54 of the 176 refine builds value_refine decided and the swap search never ran (0 s in
  the logs), so the final check isn't reached. In the rest, both rules almost always end the
  same: either no contender path at all, or one clear enough (or poor enough) that the
  sequential looks agree with the single look.
- Thanos: the swap search's best path stays near +0.9 ± 0.6 and is dropped by both rules.
- The planted test is not a test of 32768 (value_refine recovered Quinjet first), but it is a
  useful known-answer for value_refine: it found the planted Quinjet loss and the Kree Sentinel
  upgrade, and kept nothing harmful in the null.

## The earlier "auto-build beats the hand list" signal did not confirm

On the planted-null gate (seeds 1019-1020) the auto-build draft row read +0.67 and +0.47
over the Dec 17 hand list. That row was a by-product, not the pre-registered test. The
pre-registered draft gate (seeds 1013-1015) gives -0.35 / -0.75 / -0.32 for the same deck,
and 1021 gave -0.54. Over all six seeds the mean is about -0.15, with a per-seed spread of
about ±0.4: the earlier signal was seed noise. **The Dec 17 hand list stands.**

## Still worth knowing

- The current final check's false-accept rate is above nominal: 6.7% with three
  contenders when none is really better (4.5% with two), 2.9-4.1% with one real path (see
  METHODOLOGY §4). In practice it rarely bites: the bench shows the two rules almost never
  disagree.
- `lab::sequential_confirm` (Pocock 2.289 over 3 looks, futility 0; simulated 2.5% false
  accepts, power 89% at a 2-se gain) stays in the code for the interaction optimiser's
  confirm step, which the optimiser thread plans to switch to.
- The remaining Thanos gap is in the draft (SIM 30 gate: -0.35 / -0.75 / -0.32), not in
  refine's search or acceptance.
