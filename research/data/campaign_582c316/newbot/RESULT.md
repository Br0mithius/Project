# Result, 24 Dec 2026, 02:55 UTC: the campaign goes on with the old bot
None of the three rules in PREREG.md is met. Shift = new bot (PR 263's two switches) minus old bot, blend, points; each
kind against the rest, 40 cards per deck, 6,000 games per card and bot, same deals (`analyse.py`):

| | creatures | removal | draw | rocks |
|---|---|---|---|---|
| Brom's list | -0.06 ± 0.12 | +0.14 ± 0.14 | +0.04 ± 0.13 | -0.17 ± 0.13 |
| King T'Challa | -0.37 ± 0.13 | +0.39 ± 0.13 | -0.04 ± 0.20 | +0.14 ± 0.22 |
| Elenda | -0.02 ± 0.09 | -0.18 ± 0.09 | +0.05 ± 0.10 | +0.22 ± 0.10 |
| mean of decks | **-0.15 ± 0.07** | +0.12 ± 0.07 | +0.02 ± 0.09 | +0.06 ± 0.09 |

1. Creatures against the rest: bar 0.30 in Brom's list or on average. Not met.
2. Any kind: bar 0.40 with |z| >= 2.6 in Brom's list or on average. Not met.
3. Correlation: bar 0.85. The error correction gives more than 1 even for the old bot against itself on fresh deals
   (1.10), so the stated errors are too wide and that figure can't be used as written. Read instead against the old bot's own
   repeatability on the same fresh deals (`analyse.py new fresh`, `analyse.py old fresh`): new against old 0.76, old
   against old 0.80, a ratio of 0.95. Not met. This way of reading it was chosen after seeing the numbers.

Caveats: creatures probably do lose a little (about 0.15 on average, 0.37 in King T'Challa's deck), so the values will be
slightly generous to them under the new bot. 40 random cards per deck can't rule out a few single cards moving more. With `new_owner_*` the
commander's wait was off too (an earlier plan for SIM 76); `newb_*` is the final setup.
