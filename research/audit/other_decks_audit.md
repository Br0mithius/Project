# Other decks' play audit (3 Dec 2026)

Plan: `research/OTHER_DECKS_PLAN.md`. Data: `card_play` 2,000 table + 2,000 peer games and 20
`sim_audit` logs per league stand-in deck as the audited seat (scratch folder `odata`, commit
9cf8fdc). Logs read by four readers (two decks each); every claim is re-checked here before
it counts. Verdict column: CONFIRMED (checked against log and text) / FIXED (commit) /
CANDIDATE (bot or rating change, to be judged by paired games) / REJECTED / OPEN.

## Rule errors

| # | Card (deck) | Claim | Status |
|---|---|---|---|
| R1 | Dictate of Kruphix (Andrew) | every player draws an extra card on each draw step, not only the active player (text starts with "Flash", so the special case never matched) | FIXED: the rule "everyone draws an extra card" (Dictate only) now draws for the active player; test |
| R2 | Bloodthirsty Conqueror (opponents) | gains 1 life per trigger whatever the amount lost (135 of 135 gains are 1) | FIXED: "you gain that much life" parsed as a fixed 1; now the event amount (the life-loss trigger already carried it); test |
| R3 | Echo, Perceptive Prodigy (Andrew) | copies an ability that already resolved, or nothing; known since findings_1 | CANDIDATE `exp::COPY_VALUE` (rating): copying an ability that resolved earlier this turn is the simulator's stand-in for copying it on the stack; the error was the value - Echo's ability was valued as a token copy of the best creature (v8.5 with nothing to copy). Now 0 with nothing to copy, 2 otherwise (also Scientist Supreme of A.I.M.) |
| R4 | any Aura (Andrew: Super Intelligence) | River's Rebuke: own Aura on own creature goes to the graveyard instead of hand | FIXED: a mass bounce returns attachments of other bounced permanents first; test |
| R5 | Thorin Oakenshield (Thomas, JD) | "artifacts and creatures you control have ward {1}" never applied | FIXED: group ward granted after the enduring story is computed; tokens' ward reset each recalc; test |
| R6 | Ultron + Stolen Stark Tech (JD) | a 2/2 creature copy of an Equipment still equips (CR 301.5c) | FIXED: state-based action unattaches an Equipment that is a creature (CR 301.5c, 704.5n) |
| R7 | Shuri, Wakandan Inventor (JD) | activated with one artifact (no legal second target) | CANDIDATE `exp::COPY_VALUE` (rating): valued as a creature copy; now 0 with fewer than two artifacts, 0.3 otherwise (a one-turn copy of size and keywords) |
| R8 | Fynn, the Fangbearer (Javi) | poison goes to a chosen opponent, not the player dealt damage | FIXED: the player(s) the creature hit this turn (`hit_turn`); test |
| R9 | Garruk, Curse Breaker (Javi) | its own 4/4 Beast token draws no card ("creature with power 4 or greater enters") | FIXED: a new token had power 0 until the next recalc, so no "power N or greater enters" trigger saw any token; tokens now enter at their base size; test |
| R10 | Pym Particles (Andrew) | finds no target though opposing creatures exist | REJECTED (harmless): the seat had no creatures; in play it would target any creature (an opponent's, on its own turn, harmlessly) and draw - same outcome |
| R11 | Murdock's Crusade (JD) | teamwork mode chosen with no legal target | LOW: 1 game; the cost is creatures tapped for nothing |
| R12 | Lathliss, Dragon Queen (Will) | two Dragons entering made four tokens (trigger re-ran after a later ETB) | UNREPRODUCED: Rise of the Dark Realms with Lathliss, two Dragons and Bolg gives two tokens in a test; the game had cards from three graveyards and a legend-rule exit - replay game 9 later |

## Misplays and ratings (candidates for `exp` flags)

| # | Card (deck) | Claim | Status |
|---|---|---|---|
| M1 | Castle Doom (all) | flat v3.1: sacrifices a Doombot for a summoning-sick Doombot, or a mana rock the turn's plan needed | CANDIDATE `exp::SAC_OTHER_COST`: a "sacrifice another" activation never subtracted what it sacrifices |
| M2 | Teach by Example (Andrew) | rated 4-8 with no instant/sorcery to follow; 0 copies in 5 casts | OPEN |
| M3 | Gratuitous Violence (Andrew) | flat v3.0 regardless of board | OPEN |
| M4 | Old Fat Spider Can't See Me (JD) | v51.5 rounds 2-6 (draw-first bonus counts chapters as draws); chapter I wasted | OPEN |
| M5 | Herald of Eternal Dawn (Thomas) | attacks/blocks while it alone keeps the seat alive at negative life; lost 2 games | CANDIDATE `exp::HERALD_SAFE` |
| M6 | Emrakul, the Exigent Doom (Thomas, John) | hand ability always rated negative, never used | OPEN |
| M7 | Divine Resilience (JD) | cast into exile, on an indestructible creature, or with nothing threatening | OPEN |
| M8 | Thranduil and landfall creatures (Javi) | land played before a landfall creature that was castable without it (24 of 50 casts) | OPEN |
| M9 | Circuitous Route (Javi) | rated 1.0/2.5 regardless of landfall payoffs on board | OPEN |
| M10 | Fearsome Goblin Pair (John) | death trigger (amass 4, Great Goblin) apparently not valued | OPEN |
| M11 | Arbiter of Woe (opponent) | sacrifices its only creature, a 5/5 | OPEN |
| M12 | Getaway Barrel (Will) | v0.0 always, never cast (dies trigger and Castle Doom synergy unvalued) | OPEN |
| M13 | land-fetch ratings (Drake: Burnished Hart, Circuitous Route, Grow from the Ashes; Javi) | flat low values next to landfall payoffs (Tatyova, Baloths, Thranduil); merges M9 | OPEN |
| M14 | Liliana, Dreadhorde General (Will) | -4 sacrifices its own Smaug when the board is Smaug + one; 3 of 20 games | CANDIDATE `exp::EDICT_COUNT`: an edict counted one creature per player whatever the number |
| M15 | Snakeskin Veil (Drake) | cast as a +1/+1 counter in the main phase, never in answer to removal | OPEN |

## Tools

| # | What | Status |
|---|---|---|
| T1 | `card_play` counts no casts for counterspells cast on another player's turn (Negate, Refute, Essence Scatter, Flashfreeze "cast 0"; two readers) | OPEN |
| T2 | `stats` labels sources "land sources" but counts mana creatures/rocks; `mana` counts lands only; both list off-colour sources | OPEN |
