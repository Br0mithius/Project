# Game length and a third opponent field, r2c decks (12 Dec 2026, SIM 23 build)

Concern checked (coordinator, reviewer): the gains come partly from ramp, and the simulator
might let slow decks get away with more than real players do. If so, the optimised decks
should win by making games longer.

`sim_stats <data/* + research/s5_setup/*> <deck> - 2000`: each deck against the app's
simulated Session 6 league, seats rotating, seeds 1000-2999. This field is neither the search
opponents nor the held-out judging sets. Unpaired, so ± is about 1.1 points for a single win
rate.

| commander | start: win, avg rounds | optimised: win, avg rounds | mana on turn 9 (start, optimised) |
|---|---|---|---|
| Smaug, Wicked Worm | 46.0%, 13.0 | 55.0%, 13.4 | 9.37, 10.26 |
| Doctor Doom | 58.4%, 12.7 | 67.6%, 12.9 | 9.00, 10.12 |
| Zetalpa, Primal Dawn | 74.5%, 13.6 | 75.8%, 13.4 | 9.18, 9.24 |
| Vraska, Soul of Stone | 59.9%, 14.5 | 65.5%, 14.4 | 8.56, 9.09 |

Games don't get longer: average length moves by -0.2 to +0.4 rounds while the win rate goes up
by 1 to 9 points. The optimised decks have more mana late (turn 9: up to about +1.1), but they
win in the same number of rounds, so they aren't winning by stalling. The gains also carry over
to this third field. The table-only line (the Will/Drake/JD stand-ins, which the search does
play) is in each run file's `judged [search opponents]` line: Smaug +7.7, Doctor Doom +8.4,
Zetalpa +3.4.
