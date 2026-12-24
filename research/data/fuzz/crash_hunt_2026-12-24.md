# Crash hunt, 24 December 2026

Checked build (debug checks on). A failure is a panic, a question with nothing to choose, or a game that never ends.

| Main | What | Games | Failures |
|---|---|---|---|
| f928934c (SIM 75) | random play, look-ahead opponents, simulated leagues (seeds 7201-7206) | 11,070 | 0 |
| a8693c56 (SIM 78) | random play, plain and look-ahead (7301-7306) | 11,690 | 0 |
| a8693c56 (SIM 78) | league decks at tables, extra checks (81201-81209) | 54,000 | 0 |
| 22553852 (SIM 80) | random play (7401-7406, and 7104 replayed) | 15,230 | 1 |
| 22553852 (SIM 80) | Star Trek switched on (7501, 7601-7603) | 14,060 | 0 |
| 22553852 (SIM 80) | league decks at tables, extra checks (81301-81309) | 23,508 | 0 |
| 22553852 (SIM 80) | simulated leagues (sim_fuzz, 12 seeds x 500 x 3 sessions) | 18,000 | 0 |
| 0112e997 (SIM 82) | random play (7701-7706, and 7104 replayed), simulated leagues | 9,310 | 1 |
| 0112e997 (SIM 82) | Star Trek, Mystery Booster, Darkhold and Nauctis cards switched on (7711, 7712) | 6,200 | 0 |
| 0112e997 (SIM 82) | league decks at tables, extra checks, with the 24 Dec Thanos list (81401-81410) | 14,060 | 0 |
| daa7b13b (PR 280 in) | the same four new sets, now with their full rules (7713, 7714) | 5,150 | 0 |

The SIM 82 failure (seed 7702, game 1516) is a crash in normal builds too: when the player controls an
opponent's creature with a prepared spell, the play table looks the spell up in the player's own deck
(human.rs, `Src::Prepared` in `spell_list`). Traced and sent to the rules thread.

The SIM 80 failure (seed 7104, game 2398): Game::may_respond ignores an instant on the back of a card playable
from exile, and in the command zone. Fixed by PR 281; the game now ends normally. Both Progenitus failures of the
practice run (seed 7104) are gone since PR 260.

`sim_fuzz` has no seed option: it always starts at league seed 0, so a run is given by its arguments
(`<Thanos deck> <league seeds> <games> --more-sessions`). SIM 75: `8 250`. SIM 78: `2 250`. SIM 80:
`1 250` and `12 500`. SIM 82: `1 250`, with the 24 Dec list; the others used the 17 Dec one.

Not counted: the first try of the look-ahead table runs on SIM 78 was cut off by a time limit before
it finished, and so was a simulated-league run. Both were repeated on SIM 80 with fewer games, to the end.

Browser (SIM 82): every page opened at both sizes, and a whole 16-round game played on phone size
against Tougher opponents (web seed 9303), no console errors.

Browser (SIM 80): every page opened at desktop and phone size, a game night logged and saved, an
opening hand judged, no console errors. Whole games against Normal opponents, and 13 rounds against
Tougher ones, were played in the browser on SIM 78, not repeated on SIM 80.

Tools: `examples/human_fuzz`, `examples/sim_fuzz` and `examples/policy_ab` (built with
`--features verify-recalc` for the table runs).
