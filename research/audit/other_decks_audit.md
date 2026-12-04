# Other decks' play audit (3 Dec 2026)

Plan: `research/ROADMAP.md` (Current work). Data: `card_play` 2,000 table + 2,000 peer games and 20
`sim_audit` logs per league stand-in deck as the audited seat (scratch folder `odata`, commit
9cf8fdc). Logs read by four readers (two decks each); every claim is re-checked here before
it counts. Verdict column: CONFIRMED (checked against log and text) / FIXED (commit) /
CANDIDATE (bot or rating change, to be judged by paired games) / REJECTED / OPEN.

## Rule errors

| # | Card (deck) | Claim | Status |
|---|---|---|---|
| R1 | Dictate of Kruphix (Andrew) | every player draws an extra card on each draw step, not only the active player (text starts with "Flash", so the special case never matched) | FIXED: the rule "everyone draws an extra card" (Dictate only) now draws for the active player; test |
| R2 | Bloodthirsty Conqueror (opponents) | gains 1 life per trigger whatever the amount lost (135 of 135 gains are 1) | FIXED: "you gain that much life" parsed as a fixed 1; now the event amount (the life-loss trigger already carried it); test |
| R3 | Echo, Perceptive Prodigy (Andrew) | copies an ability that already resolved, or nothing; known since findings_1 | HOLDS (`exp::COPY_VALUE`): Andrew +0.16 +- 0.08 / +0.29 +- 0.08, every seat -0.18 +- 0.08; JD (Shuri) +0.71 +- 0.17 / +0.58 +- 0.17, every seat -0.71 +- 0.17; to adopt. Copying an ability that resolved earlier this turn is the simulator's stand-in for copying it on the stack; the error was the value - Echo's ability was valued as a token copy of the best creature (v8.5 with nothing to copy). Now 0 with nothing to copy, 2 otherwise (also Scientist Supreme of A.I.M.) |
| R4 | any Aura (Andrew: Super Intelligence) | River's Rebuke: own Aura on own creature goes to the graveyard instead of hand | FIXED: a mass bounce returns attachments of other bounced permanents first; test |
| R5 | Thorin Oakenshield (Thomas, JD) | "artifacts and creatures you control have ward {1}" never applied | FIXED: group ward granted after the enduring story is computed; tokens' ward reset each recalc; test |
| R6 | Ultron + Stolen Stark Tech (JD) | a 2/2 creature copy of an Equipment still equips (CR 301.5c) | FIXED: state-based action unattaches an Equipment that is a creature (CR 301.5c, 704.5n) |
| R7 | Shuri, Wakandan Inventor (JD) | activated with one artifact (no legal second target) | CANDIDATE `exp::COPY_VALUE` (rating): valued as a creature copy; now 0 with fewer than two artifacts, 0.3 otherwise (a one-turn copy of size and keywords) |
| R8 | Fynn, the Fangbearer (Javi) | poison goes to a chosen opponent, not the player dealt damage | FIXED: the player(s) the creature hit this turn (`hit_turn`); test |
| R9 | Garruk, Curse Breaker (Javi) | its own 4/4 Beast token draws no card ("creature with power 4 or greater enters") | FIXED: a new token had power 0 until the next recalc, so no "power N or greater enters" trigger saw any token; tokens now enter at their base size; test |
| R10 | Pym Particles (Andrew) | finds no target though opposing creatures exist | REJECTED (harmless): the seat had no creatures; in play it would target any creature (an opponent's, on its own turn, harmlessly) and draw - same outcome |
| R11 | Murdock's Crusade (JD) | teamwork mode chosen with no legal target | LOW: 1 game; the cost is creatures tapped for nothing |
| R12 | Lathliss, Dragon Queen (Will) | two Dragons entering made four tokens | REJECTED (correct play): replayed at the log's commit with tracing - two triggers (Drakuseth, Twinflame Tyrant), each making two tokens because Rise of the Dark Realms also returned Bard, King of Dale ("if one or more tokens would be created under your control, twice that many"), which died later that turn |

## Misplays and ratings (candidates for `exp` flags)

| # | Card (deck) | Claim | Status |
|---|---|---|---|
| M1 | Castle Doom (all) | flat v3.1: sacrifices a Doombot for a summoning-sick Doombot, or a mana rock the turn's plan needed | HOLDS (`exp::SAC_OTHER_COST`; a "sacrifice another" activation never subtracted what it sacrifices): one seat, two seeds - JD +1.21 / +1.19, Spencer +0.25 / +0.20, Javi +0.10 / +0.33, Thomas +0.27 / +0.06, Andrew +0.08 / +0.01, Will -0.09 / +0.22; every seat, a seat that drops it: -0.74 (JD) to -0.06, never positive; Drake and John 0 (the case never arises). To adopt |
| M2 | Teach by Example (Andrew) | rated 4-8 with no instant/sorcery to follow; 0 copies in 5 casts | CANDIDATE `exp::COPY_SPELL_VALUE`: valued as a token copy of the best creature (the Echo bug's cousin); now the best instant/sorcery the mana left can cast |
| M3 | Gratuitous Violence (Andrew) | flat v3.0 regardless of board | CANDIDATE `exp::DOUBLE_DAMAGE_VALUE`: what our creatures' power adds |
| M4 | Old Fat Spider Can't See Me (JD) | v51.5 rounds 2-6 (draw-first bonus counts chapters as draws); chapter I wasted | `exp::SAGA_DRAW_LATE` REJECTED (5f45289): 0 in every deck but JD (-0.10 / -0.02, every +0.19); no effect worth its code |
| M5 | Herald of Eternal Dawn (Thomas) | attacks/blocks while it alone keeps the seat alive at negative life; lost 2 games | HOLDS (`exp::HERALD_SAFE`, Thomas, 8,000 paired games): one seat +0.67 +- 0.09 / +0.65 +- 0.09 (two seeds), every seat -0.60 +- 0.10 for a seat that drops it; to adopt |
| M6 | Emrakul, the Exigent Doom (Thomas, John) | hand ability always rated negative, never used | `exp::EXILE_KEEP`: round-2 runs void (the text check never matched; fixed f567a6d), re-run in round 3 |
| M7 | Divine Resilience (JD) | cast into exile, on an indestructible creature, or with nothing threatening | `exp::PROTECT_FIT` HOLDS: JD +0.67 / +0.26 (every -0.54), Spencer +0.14 / +0.04 (every -0.09), Drake and Will within +-0.1; to adopt (also covers M15, Snakeskin Veil) |
| M8 | Thranduil and landfall creatures (Javi) | land played before a landfall creature that was castable without it (24 of 50 casts) | `exp::LANDFALL_FIRST` REJECTED (5f45289): Drake +1.70 / +1.75 (every -1.70) but Javi's Thranduil deck -1.14 / -0.72 (every +0.93) and Thanos S5 +0.02 / -0.77: forcing the landfall card out changes what is played. The narrower `LANDFALL_PLANNED` (order only, when the plan starts with it) is in round 3 |
| M9 | Circuitous Route (Javi) | rated 1.0/2.5 regardless of landfall payoffs on board | COVERED by `exp::LANDFALL_VALUE` (M13, adopted 4 Dec) |
| M10 | Fearsome Goblin Pair (John) | death trigger (amass 4, Great Goblin) apparently not valued | CANDIDATE `exp::DIES_VALUE`: no valuation looked at "when this dies" at all (weight 0); now half its effect when cast. Decks: John, Drake, Thomas |
| M11 | Arbiter of Woe (opponent) | sacrifices its only creature, a 5/5 | REJECTED: the sacrifice is a mandatory casting cost and its worth was subtracted (v10.1 net); a vanilla 5/5 token for a flier that drains and discards each opponent and draws is a fair trade |
| M12 | Getaway Barrel (Will) | v0.0 always, never cast (dies trigger and Castle Doom synergy unvalued) | CANDIDATE: its trigger compiles as a death trigger, covered by `exp::DIES_VALUE` (Will added to its runs) |
| M13 | land-fetch ratings (Drake: Burnished Hart, Circuitous Route, Grow from the Ashes; Javi) | flat low values next to landfall payoffs (Tatyova, Baloths, Thranduil); merges M9 | CANDIDATE `exp::LANDFALL_VALUE`: "up to two basic land cards" counted as one, and landfall payoffs on our side never counted. Decks: Drake, Javi |
| M14 | Liliana, Dreadhorde General (Will) | -4 sacrifices its own Smaug when the board is Smaug + one; 3 of 20 games | CANDIDATE `exp::EDICT_COUNT`: an edict counted one creature per player whatever the number. REJECTED: Will -0.24 +- 0.08 / -0.14 +- 0.08, every seat +0.16 +- 0.08 for a seat that drops it; John -0.06 / +0.02, +0.07 (the -4 is worth firing even at the cost of Smaug) |
| M15 | Snakeskin Veil (Drake) | cast as a +1/+1 counter in the main phase, never in answer to removal | covered by `exp::PROTECT_FIT` (held for an answer it fits) |
| M16 | Iron Man Armor (campaign, every deck) | below the vanilla stand-in in 13 of 16 decks (down to -6.2 +- 1.7); `card_play`: its "{2}: becomes a creature until end of turn" activated 3.5 times a game, which unattaches it (CR 301.5c) so the wearer loses +2/+1 and flying | ADOPTED `exp::ANIMATE_ATTACHED` (not animated while attached; an animated Equipment not equipped): the card with and without the rule, 2,000 games, six decks, seeds 11 / 12 - Storm +2.00 / +3.85, Kwia +0.65 / +0.55, Bilbo +2.30 / +2.55, Will +0.55 / +0.65, Bard the Bowman +1.75 / +0.65, Thomas +0.20 / +0.40. The Armor is in no deck, so no other campaign value moves; its own campaign rows (old code) are re-measured after stage 2 |
| M17 | The Ten Rings (campaign) | -8.2 +- 1.8 in Bard, King of Dale (stage 2 on fresh games: -8.5 +- 1.1), +3.4 elsewhere | First CHECKED as no fault (hand size ten applied) - wrong: traced after stage 2 confirmed it, the games show the 60-card deck drawing itself out (decked at 50 life with ten cards in hand; Fblthp and other draw speed it up). CANDIDATE `exp::DRAW_ENGINE_DECK`: a hand-refill engine loses worth when the library can't feed it four more turns. Card-level test queued (six decks, two seeds) |
| M18 | The Mighty Thor, Jane Foster (campaign, -1.6 +- 1.0 over 3 decks) | game logs (its own deck, seed 1): the attack trigger blinked our attacking Archive Arbiter three turns running - out of combat, 4 damage lost each time for 4 life | REJECTED `exp::BLINK_ATTACKER` (a blink never picks one of our attackers): Thor peer deck -0.17 +- 0.27 / -0.57 +- 0.27, every seat +0.39 +- 0.27 for a seat that drops it - the second arrival (Archive Arbiter destroys a noncreature permanent) is worth more than the lost damage more often than not. Code removed |
| M19 | Extravagant Replication (Bard the Bowman, own card: -7.6 +- 2.8) | logs: copied Koma, Zetalpa and Bard the Bowman each upkeep; the legend rule took the copy or the original ("another target nonland permanent" picked by worth, not by what the copy adds) | ADOPTED `exp::COPY_LEGEND` (picks by `copy_gain`: a copy of our own legend only replaces it), 8,000 paired games: Bard the Bowman +4.08 +- 0.23 / +3.85 +- 0.24, every seat -4.14 +- 0.23 for a seat that drops it; Bilbo +1.14 +- 0.14, Thor +3.38 +- 0.20. The campaign binary keeps the old rule (these three are peer-field opponents there); Extravagant Replication is re-measured on the new code before the values ship |
| M20 | Night Nurse, Healer of Heroes (Bard the Bowman, own card: -5.6 +- 2.5) | logs, 16 games: always cast at sorcery speed with nothing in the graveyard from this turn, so its return never happens; a player holds the flash creature until one of their permanents dies | OPEN, low priority: one 2-mana card; would need a hold-for-the-condition rule for flash creatures whose enters ability needs this turn's graveyard. Stage 2 re-measures it |
| M21 | Way of the Deathbringer (Black Widow: s1 -5.0 +- 1.7, s2 -2.5 +- 1.0) | logs: the granted [-2] "you may sacrifice a creature. If you do, create a 4/4" activated with nothing worth sacrificing (the bot then declined: loyalty spent for nothing, turn after turn), and the Jace token's own [-3] draw never used. Cause: activated abilities ignored a cost paid as they resolve (casting already counted it) | CANDIDATE `exp::ACT_PAY`: the gain less the price, nothing when it wouldn't be paid. Touches only Way of the Deathbringer (in no deck; Elven Passage's resolving cost is free). Card-level test queued (six decks, two seeds) |
| M22 | Liliana the Repentant (Elenda: s1 -5.0, s2 -3.4 +- 0.9; average -2.4 over four decks) | logs: her mandatory "mill two whenever another creature enters" in a token deck (Felidar Retreat) burns the library; nothing misplayed. (The Master of Lake-town, an opponent there, milled 32 cards for 32 life lost in one turn: as printed.) | CHECKED, no fault: the card is bad in token decks |
| M23 | Looting cards in Bard, King of Dale's deck (stage 2, fresh games: Leader, Super-Genius -6.5 +- 1.1, Arni, Humble Scribe -4.7, Uncover the Moon-Letters -4.3, Great Gilded Boat -3.2; The Ten Rings -8.5) | Bard doubles every draw after the first each turn (the engine applies it), so a 60-card deck runs out; the bot's draw valuation and its empty-library guard counted the draws as written | CANDIDATE `exp::DRAW_DOUBLE_COUNT`: draws counted as they will happen (`Game::draw_doublers`, shared with the engine, refactor checked identical). Queued: policy_ab on that deck and the two looters' values with and without |

## Tools

| # | What | Status |
|---|---|---|
| T1 | `card_play` counts no casts for counterspells cast on another player's turn (Negate, Refute, Essence Scatter, Flashfreeze "cast 0"; two readers) | FIXED (9148c0d): counterspells are paid outside `cast`, so the statistics never saw them; now recorded (Drake: Essence Scatter 191 casts in 600 games, was 0). Statistics only |
| T2 | `stats` labels sources "land sources" but counts mana creatures/rocks; `mana` counts lands only; both list off-colour sources | FIXED with A6 (efdcb3b): `stats` counts lands only, by the mana any spell can use, as `mana` does. Colours in the commander's identity are listed even with 0 pips (a five-colour commander playing two colours shows the other three): by design, it shows what the identity allows |

## App (command-line flows as eight other players; persona review, 3 Dec)

Personas: each league stand-in's deck as their pool plus 90 random league cards (seeded);
the CLI run through season 5 / commanders / commander / auto / check / stats / mana / jobs
/ lands / suggest / export mixer, then season 6 / auto / check / mana. All 16 builds were
legal (60 cards, owned, in identity, singleton in Session 6, 26 lands).

| # | What | Status |
|---|---|---|
| A1 | `partner` then `auto`: the CLI auto-build drops the second commander (The Prismatic Piper) and builds mono-colour with the Piper as a main-deck 5-drop; `App::auto` passes no Piper to the builder | FIXED (efdcb3b): the deck's Piper and its colour carry into the rebuild; without a colour the CLI asks for one; the deck view shows the partner (the GUI already passed it) |
| A2 | Karn, Gilded Guardian read as colourless: the identity fallback ignores hybrid parts like {2W}; its cost is also cut off in the listing | FIXED (efdcb3b, 5f45289): card data said {2W}... with no identity; Scryfall: {2/W}{2/U}{2/B}{2/R}{2/G}, mana value 10, WUBRG. Data and the Forge import tool fixed (slash-less hybrid and twobrid; twobrid mana value 2). The simulator still pays {2/W} as one generic (noted) |
| A3 | `auto` and `lands` give different basic splits (castability vs pip share); Will's red deck got 0 Mountains for 18 red pips | FIXED (efdcb3b): `lands` shows auto-build's own split; with A4 Will's build has 4 Mountains |
| A4 | lands whose coloured mana is restricted (Avengers Tower: Heroes; Castle Doom: artifacts; Villainous Hideout: Villains; Secluded Courtyard: a chosen type) counted as full colour sources | PARTLY KEPT. Land *choice* by the colours any spell can use was measured worse on the builder benchmark (44 decks): counting restricted mana for no deck -0.33 +- 0.21 (seed 1); commander-aware (with fetch and choose-a-colour lands as every colour) -0.47 +- 0.21 and -0.63 +- 0.20 on two seeds, one Thanos pool about -9.5 (`bench_deck_diff`: tapped fetch and choose-a-colour lands in place of duals). Reverted to the old choice (any colour a land makes). Kept: the commander-aware count for the basics split and the mana advice (`mana::sources`), which is what the winning variant 1024 used - Will's red build keeps its Mountains. Follow-up: choose lands by measured value per commander (`measure_lands`, as for the Thanos lists) |
| A5 | `mana` shows land-equivalents 27 over the cap of 26 (a basic landcycler added on top of 26 lands), which mana.rs says no builder change may do | FIXED (efdcb3b): auto-build adds no landcycler once planned lands + cyclers reach the cap |
| A6 | role labels disagree between the deck listing, `stats` and `jobs` (Trygon Predator, Gilded Lotus, Budding Insurgent, Celebrate the Mountain-king; Andrew ramp 11 vs 6) | PARTLY FIXED (efdcb3b): `stats` counts answers as `jobs` does (removal, locks, sweepers) and land sources as `mana`; the listing's role tags are the card reader's roles, a different taxonomy from jobs - left, noted |
| A7 | auto-build with 0-1 removal against a ~6 target while `suggest` offers owned removal; `suggest` never says what to cut | CONFIRMED (Drake auto-build, 10,000 paired games): Garruk's Uprising +0.97 +- 0.15 and Bite Down +0.47 +- 0.13 over A.I.M. Synthoids; Reclamation Sage +0.09, Dwynen's Elite +0.01. Fresh-seed confirmation queued. Cause: the builder ranks by measured values, and A.I.M. Synthoids has none in Drake's deck, so its Thanos-host value (+1.47 +- 1.06) stood in, while Garruk's Uprising carries a Drake-deck value of +0.20 +- 0.28. The per-commander campaign gives every card a value in each deck; re-check Drake's build after it rather than patching |
| A8 | auto curves far over their own 6+ targets (Will 12 vs ~3, Javi 8, Thomas 8) | OPEN (paired test planned) |
| A9 | `export mixer`: a double-faced commander exports without a collector number and with a trailing space | FIXED (efdcb3b): Thranduil, Sindarin Liege's number (166, Scryfall) added; an empty number no longer leaves a trailing space |
| A10 | `lands`: fetch lands and choose-a-colour lands listed as "makes C" (Evolving Wilds, Uncharted Haven, Room of Refuge...) | FIXED (efdcb3b): `lands` shows the colours any spell can use, "(fetches a basic)", and "(any colour only for some spells)" |
| A11 | `suggest` in a two-colour build offers only cards that add a new colour (Spencer) | BY DESIGN: Ramos has a five-colour identity and the build plays WB, so those cards are legal; each is marked "adds a new colour" |
| A12 | Piper pairings ranked for players who don't own the Piper (`piper_free` default) | NOT A BUG: the code applies the league rule that the Piper is free as a partner (main-deck copies must be owned); the review brief described it wrongly |
| A13 | cosmetic: misaligned columns, truncated type lines, grammar ("a Elves deck", "run 1 basics", "you draws") | FIXED: articles ("an artifact", "an Elves deck"), "you draw", "run 1 basic"; column alignment and truncated type lines left (display width) |
| T2 | (from above) source counts in `stats` vs `mana` | FIXED (see T2 above) |

## Builder notes (4 Dec)

| # | What | Status |
|---|---|---|
| B1 | Session 6 gate with the Session 6 (singleton) setup: auto-build -1.52 +- 0.69 behind the tested S6 list (FAIL; 2 Dec: -0.34 +- 0.48). Identical with the old land rule (variant 1024), so not this batch. The build misses the S6 swaps confirmed since (Iron Man, Panther Pounce, Island/Mountain) and plays Doc Samson, She-Hulk and two Swamps - the values-precision issue of A7 | OPEN: re-check after the per-commander campaign |

## App fixes verified end to end (4 Dec, release CLI at fe86986, the persona folders)

- Andrew: `piper u` then `auto` builds blue-red with the Piper as partner ("Partner: The
  Prismatic Piper (adds Blue) - deck identity [UR]"), 7 Islands / 4 Mountains; `lands` gives the
  same split; land sources shown for U and R only.
- Will: 2 Mountains (was 0), land-equivalents 26 of 26 (was 27), `lands` agrees (6 Swamp, 2
  Mountain).
- JD: Karn, Gilded Guardian in the build of a WUBRG deck (legal); the persona folder's own
  cards.json predates the Karn data fix, so its cost still shows the old form there.
