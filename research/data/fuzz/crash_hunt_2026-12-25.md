# Audit, 25 December 2026

Main at 8df59964 (SIM 93): the draw-ten opening, the new Deep optimise, the Packs & synergy page, the
tapped-land rule and the retrained network are all in. Checked build (debug checks on). A failure is
a panic, a question with nothing to choose, or a game that never ends. Before this: `crash_hunt_2026-12-24.md`.

| What | Games | Failures |
|---|---|---|
| random play, plain and look-ahead, and one round of simulated leagues (seeds 7901-7906) | 11,380 | 0 |
| Star Trek, Mystery Booster, Darkhold and Nauctis cards switched on (7911, 7912) | 6,200 | 0 |
| the two seeds that failed on 24 Dec, played again (7104, 7702) | 6,000 | 0 |
| league decks at tables, extra checks, with the 24 Dec Thanos list (81501-81510) | 21,080 | 0 |
| simulated leagues (`sim_fuzz 12 500 --more-sessions`, 24 Dec list) | 18,000 | 0 |

Browser: every page opened at desktop and phone size, the new Packs & synergy page included. A whole
phone game with the draw-ten opening (web seed 9304), the opening-hand practice, and a small Deep
optimise (plan 60,120,120) ran to the end. No console errors.

**Found**: when Deep optimise ended without a clear gain, its In and Out lists were empty and "Use the
optimised deck anyway" gave back the player's own deck. Fixed in PR 335.

**Speed**: no slow drift. Counted instructions per league game (callgrind, 100 games less 1, the
reference's decks, SIM 93 with PR 335, which changes no game):

| Version | Million instructions a game | Against SIM 93 |
|---|---|---|
| speed reference 5d3f08c6 (SIM 73) | 45.7 | SIM 93 needs 0.9% more |
| a01b4050 (SIM 84, 24 Dec) | 49.8 | SIM 93 needs 7.4% less |
| SIM 93 | 46.1 | |

The bots choose other plays in each version, so the games differ too. `speed_gate.sh` on the same
machine passed (-5.4% against the reference, limit -10%), but its rounds swung by up to 50%, so that
figure says little.
