# Result: the rule says no, main keeps its card values (24 Dec 2026, a222ce44, SIM 87)

Rule and commanders: `PREREG.md`. Raw output: `results/` (`summary.txt` from `analyse.py`). ± is one standard error over the seeds.
L minus main throughout; the opponents were the same for both.

| Test | Result | Needed | |
|---|---|---|---|
| 1. 256 commanders outside the panel, 8 seeds | +1.06 ± 0.16, t = 6.8, 8 of 8 seeds ahead | t >= 3.34 | passes |
| 2. The panel's 22, 8 seeds | +0.56 ± 0.10, lower bound +0.37, 8 of 8 | mean >= 0, lower bound >= -0.25 | passes |
| 3a. Thanos gate (30% table, 70% peer field), 6 seeds | **-0.65 ± 0.07**, 0 of 6 ahead; mean + 2 se = -0.51, mean - 2.02 se = -0.79 | >= 0 and >= -0.25 | **fails** |
| 3b. Thanos at `brom_top_table`, 4 seeds | +7.30 ± 0.16 | mean + 2 se >= 0 | passes |
| 3c. Thanos at `stress_table`, 4 seeds | -0.05 ± 0.27 | mean + 2 se >= 0 | passes |

All had to pass, so L doesn't ship, the reviewer's repeat isn't needed, and no other export of this campaign is tested.
All runs reported 64 and 44 decks. Nothing crashed or was repeated.

## Read, not decided on
- 170 of the 256 commanders and 10 of the 22 gained.
- By colours in test 1: one +0.67 ± 0.19 (183 commanders), two +1.58 ± 0.34 (64), three +4.6 ± 2.2 (3), five +5.5 ± 1.3 (6).
- The five league commanders in test 1 that lost their own rows all gained: Elrond +17.2, Ramos +9.5, Super-Skrull +6.5, Gandalf +5.0,
  Thorin +2.4 (one seed, two pools each; all other values changed too, so this isn't the own rows' effect alone). Without them and the few others with own rows: +0.92 ± 0.16 over 247 commanders.
- Smaug is at -1.2 ± 0.5 (N: -8.1 ± 0.6), so his own rows were the main cause, as the reviewer found.
- In the gate both drafts are close to the Dec 24 list (main's 0.00, L's -0.65 on average). At the realistic tables main's draft is 7 points
  behind both L's and the list. The gate's opponents are mostly the peer field, which Brom doesn't meet; the realistic tables have weak
  opponents. Which of the two should decide for Thanos is a question about the gate, to be settled before a next test and not from this one.
