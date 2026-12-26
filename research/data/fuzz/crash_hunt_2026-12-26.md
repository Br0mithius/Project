# Audit of the new look, 26 December 2026

Main at cf9e2f28 (SIM 96): the new Play table, battle effects, sounds and pages, and the second attack
network. Checked build (debug checks on). A failure is a panic, a question with nothing to choose, or
a game that never ends. Before this: `crash_hunt_2026-12-25.md`.

| What | Games | Failures |
|---|---|---|
| random play, league and random decks: plain, look-ahead and deep (seeds 7921-7926) | 5,070 | 0 |
| Star Trek, Mystery Booster, Darkhold and Nauctis cards switched on (7931) | 3,000 | 0 |
| league decks at tables, extra checks (81601-81610) | 8,080 | 0 |
| simulated leagues (`sim_fuzz 8 250 --more-sessions`) | 6,000 | 0 |

**Browser and desktop app** (web play seeds 9361-9372, real card pictures): all 14 pages at desktop and
phone size, also at 150% text; games of about 12 rounds on both sizes, with the effects on Full, Reduced
and Off; the desktop app under a virtual display, with a resized window. No errors from the app. Every
text of the old interface still has its place in the new one.

**Found and fixed** (PR 359; the first is older than the new look): holding Space, or a double tap on "To
combat", went through the whole turn. Space also answered behind an open menu. On a phone the phase name
ran under Menu and the open page's tab could be out of view. On a computer a knocked-out player's narrow
plate overlapped, and in a narrow window the last counter ran under a waiting commander. With effects Off the turn banner still moved. The desktop app's speaker button was empty
(fixed in PR 358).

**Sound**, measured at the browser's output: music in a game 0.030 RMS, muted 0, back after unmuting.
Effects Off keeps the sounds.

**Cost against 1bdd488e, the last version before the new look** (software graphics on a 4-core server, one
run each, so rough):

| | Before | New look |
|---|---|---|
| download (wasm, gzip) | 5.26 MB | 5.54 MB |
| app time for each drawn frame in a game, median / 95th percentile | 4.0 / 55 ms | 6.5 / 41 ms |
| wasm memory after 60 presses (seed 9363; round 13 before, round 6 new) | 58 MB | 67 MB |
| the same after two whole games in one tab (seed 9371; it doesn't grow in the second) | not measured | 163 MB |
| processor while Home stands still | 9% | 1% |

**Not covered**: a real phone (touch, speed, battery), the app on Windows and macOS, and how the sounds and
music sound to a person.
