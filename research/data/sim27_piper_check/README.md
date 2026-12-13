# SIM 27 Piper drift check (12 Dec 2026)

SIM 27 (PR 133) gives The Prismatic Piper its deck's chosen colour; ~40% of Andrew's and John's
games change. Check: measure_commander --typical 5, 2000 games per card, SEED 27101, 8 own
spells per deck (4 highest shipped values + 4 random), same deck/data/seed on SIM 26 (b11aafc
+ optimiser branch, no sim change) and SIM 27 (b2490a8).

| deck | mean change 27-26 | largest |change|/se of difference |
| Andrew | -0.09 | Negate -0.20 (1.2 se) |
| John | +0.05 | Bilbo +0.19 (0.4 se) |

No card moves beyond its error; Andrew's small common shift is a zero offset that the export's
centring absorbs. Verdict: no re-measure for SIM 27.
