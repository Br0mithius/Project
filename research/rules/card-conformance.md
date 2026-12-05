# Card conformance report, league pool

All 1,277 cards in `data/cards.json` (Foundations 509, Reality Fracture 278, Marvel Super Heroes 276, The Hobbit 186, league extras 27, The Prismatic Piper), on `main` at `2250976` and with the unmerged fix branch `claude/festive-goldberg-inhmrc` at `4844728`. Full table: `card-conformance.tsv` (one row per card). Regenerate with `card_conformance.py <repo> <coverage.tsv> <out.tsv>` after `cargo run --example sim_coverage -- data --tsv <coverage.tsv>`.

## How a card is classified

- **exact**: the engine says it plays every part of the card exactly, and the card's text touches none of the known rules gaps below.
- **exact, rules gap**: the engine says exact, but the text touches a rules area where the engine is known to be wrong or partial (see `cr-map.md`). These flags come from wording patterns: they show exposure, not a confirmed wrong result for that card.
- **approximated**: the engine itself marks at least one part as approximated.
- **no effect**: at least one part is not played at all.

The engine's own classification (`src/playtest/coverage.rs`) is the same on both branches: 983 exact, 286 approximated, 8 no effect. It is a self-report at the level of parsed effects. It does not know about rules-level gaps, and it marks every played keyword exact. The second class exists to correct for that.

## Results

| Cards | Total | Exact | Exact, rules gap | Approximated | No effect |
|---|---|---|---|---|---|
| All, now | 1277 | 664 | 319 | 286 | 8 |
| All, with fix branch | 1277 | 797 | 186 | 286 | 8 |
| Marvel Super Heroes, now | 276 | 142 | 59 | 75 | 0 |
| Marvel Super Heroes, with fix branch | 276 | 168 | 33 | 75 | 0 |
| The Hobbit, now | 186 | 76 | 58 | 50 | 2 |
| The Hobbit, with fix branch | 186 | 112 | 22 | 50 | 2 |
| Reality Fracture, now | 278 | 141 | 68 | 65 | 4 |
| Reality Fracture, with fix branch | 278 | 156 | 53 | 65 | 4 |
| Foundations, now | 509 | 290 | 125 | 93 | 1 |
| Foundations, with fix branch | 509 | 343 | 72 | 93 | 1 |
| League extras, now | 27 | 15 | 9 | 3 | 0 |
| League extras, with fix branch | 27 | 18 | 6 | 3 | 0 |
| Prismatic Piper, now | 1 | 0 | 0 | 0 | 1 |
| Prismatic Piper, with fix branch | 1 | 0 | 0 | 0 | 1 |
| In the ten real league decks, now | 302 | 169 | 72 | 59 | 2 |
| In the ten real league decks, with fix branch | 302 | 201 | 40 | 59 | 2 |
| In the two Thanos lists, now | 52 | 33 | 11 | 8 | 0 |
| In the two Thanos lists, with fix branch | 52 | 40 | 4 | 8 | 0 |
| In the twelve peer-field decks, now | 215 | 120 | 53 | 40 | 2 |
| In the twelve peer-field decks, with fix branch | 215 | 151 | 22 | 40 | 2 |

Basic lands in the deck files are not in `cards.json` and are not counted.

## Rules-gap flags

| Flag | CR | Cards | In real league decks | Status | Meaning |
|---|---|---|---|---|---|
| TIMING | 117, 405 | 196 | 43 | open | instant-speed card: playable only in the engine's fixed windows, nothing can answer it but a counterspell |
| COUNTER | 701.6, 608 | 16 | 4 | open | counterspell: only cast as the spell is cast; cannot answer abilities or wait |
| COPY | 707 | 44 | 8 | open | copy effect: copiable values are approximated |
| CTRL-TURN | 724 | 0 | 0 | open | controlling another player is approximated |
| END-TURN | 725 | 1 | 0 | open | ending the turn is approximated |
| TILL-NEXT | 611.2 | 6 | 3 | open | one "until your next turn" effect per permanent |
| PROT | 702.16 | 1 | 0 | open | protection is partial (grants, attachments) |
| MULTIBLOCK | 509.1 | 0 | 0 | open | bots never block more than one attacker with one creature |
| CHOICE | 614.12 | 9 | 4 | open | "as this enters, choose": the choice is made where it is used |
| MASS-DIE | 603.10a, 704.3 | 42 | 10 | fixed on branch | mass removal or a death trigger: creatures left one at a time |
| DOUBLER | 616.1, 614 | 9 | 0 | fixed on branch | token/counter doubling or "plus one": did not stack or order correctly |
| COST-ORDER | 601.2f | 40 | 11 | fixed on branch | cost increase or reduction: applied in the wrong order |
| FREE-CAST | 107.3, 118.9 | 9 | 0 | fixed on branch | cast without paying: X and additional costs were wrong |
| TOKEN-COPY | 707.2, 704.5j | 11 | 1 | fixed on branch | token copy: no dies trigger of its own, legend rule only on entry |
| CONTROL | 704.5j | 4 | 0 | fixed on branch | control change: legend rule was not a state-based action |
| STRIKE | 510.4, 702.7 | 41 | 7 | fixed on branch | first/double strike: the second damage step used current keywords |
| BLINK | 610.3, 903.9 | 11 | 4 | fixed on branch | exile and return: was a no-op on commanders |
| ENTERS-WITH | 614.1c | 15 | 2 | fixed on branch | enters with counters: enter triggers did not see them |
| GY-REPLACE | 614.1a | 16 | 1 | fixed on branch | graveyard replacement ("exile it instead") |
| EXTRA-COMBAT | 505.1a | 3 | 2 | fixed on branch | extra combat: no main phase between combats |
| ATTACK-TAX | 508.1d | 2 | 2 | fixed on branch | attack tax wording was only partly read |
| NO-LIFEGAIN | 119 | 0 | 0 | fixed on branch | "your opponents can't gain life" was not recognised |
| BASE-PT | 613.4 | 10 | 1 | fixed on branch | base power/toughness setting stacked with characteristic-defining values |
| SPELL-KW | 702.15b, 702.2b | 1 | 0 | fixed on branch | lifelink/deathtouch on a noncreature source did nothing |
| AMASS | 701.47 | 14 | 3 | fixed on branch | amass: only a token Army was found |
| SAGA | 715, 704.5 | 14 | 4 | fixed on branch | Saga: final-chapter sacrifice only checked on the turn counter |
| ATTACH | 704.5m-n | 58 | 14 | fixed on branch | Aura/Equipment: illegal attachments did not fall off |

TIMING is the missing stack and priority system. It is by far the largest open flag, and it also affects cards it does not flag (anything an opponent should be able to answer).

## Thanos lists: every card that is not plain exact

| Card | Now | With fix branch | Open flags | Fixed on branch | Engine note |
|---|---|---|---|---|---|
| Avengers Tower | approximated | approximated |  |  | [approx] activated ability: Dig: look at the top N (3 if unnamed), take the best |
| Avengers: Under Siege | exact, rules gap | exact |  | SAGA |  |
| Beorn's Hospitality | approximated | approximated |  |  | [approx] activated ability: Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abili |
| Captain Marvel, Earth's Protector | approximated | approximated | TIMING |  | [approx] power-up: OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals |
| Dáin, Lord of the Iron Hills | approximated | approximated |  | ATTACK-TAX | [approx] static: no parsed effect; simulator reads the text ("as long as you have an enduring story") |
| Fumigate | exact, rules gap | exact |  | MASS-DIE |  |
| HULK SMASH! | exact, rules gap | exact, rules gap | TIMING |  |  |
| Massacre Wurm | exact, rules gap | exact |  | MASS-DIE |  |
| Panther Pounce | exact, rules gap | exact, rules gap | TIMING |  |  |
| Political Triumph | approximated | approximated |  |  | [approx] event: OtherEnters: OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals |
| Rage into the Valley | exact, rules gap | exact |  | AMASS |  |
| Rapid Rescue | approximated | approximated | TIMING |  | [approx] spell resolves: Dig: look at the top N (3 if unnamed), take the best |
| Stasis Snare | exact, rules gap | exact, rules gap | TIMING |  |  |
| Thanos, the Mad Titan | exact, rules gap | exact |  | MASS-DIE |  |
| The Mind Stone | exact, rules gap | exact |  | BLINK |  |
| Thor, God of Thunder | approximated | approximated |  |  | [approx] enters: Dig: look at the top N (3 if unnamed), take the best |
| Thought Vessel | approximated | approximated |  |  | [approx] static: no parsed effect; simulator reads the text ("no maximum hand size") |
| Visions of Villainy | exact, rules gap | exact, rules gap | TIMING | COST-ORDER |  |
| Zetalpa, Primal Dawn | exact, rules gap | exact |  | STRIKE |  |

Thanos, the Mad Titan is exact by the engine's report; its one flag (deaths happening one at a time) is fixed on the branch.

## Cards with a part that is not played

| Card | Set | Real league decks | Peer decks | What is not played |
|---|---|---|---|---|
| Blasphemous Edict | FDN | 0 | 0 | [none] spell resolves: no parsed effect |
| Jace's Machinations | FRA | 0 | 0 | [none] spell resolves: Rule "loyalty abilities at instant speed": Jace's Machinations only: timing of Jace abilities |
| Old Fat Spider Can't See Me | HOB | 1 | 4 | [none] Saga chapter: no parsed effect |
| Sphinx's Approach | FRA | 0 | 0 | [none] spell resolves: no parsed effect |
| The Prismatic Piper | CMR | 2 | 0 | [none] static: condition decided by chance / no parsed effect and nothing in the simulator reads it |
| Theorist's Proxy | FRA | 0 | 1 | [none] activated ability: no parsed effect |
| Thranduil, the Elvenking | HOB | 0 | 0 | [none] static: Rule "copies abilities from the graveyard": Thranduil, the Elvenking only: Elf activated abilities from the graveyard |
| Yuriko, Blade of the Mighty | FRA | 0 | 0 | [none] static: no parsed effect and nothing in the simulator reads it |

Yuriko, Blade of the Mighty may be a false alarm in the engine's report: `mod.rs:2000` does stop abilities during combat for it.

## Approximated cards played most in real decks

| Card | Real league decks | Peer decks | Engine note |
|---|---|---|---|
| Avengers Tower | 8 | 12 | [approx] activated ability: Dig: look at the top N (3 if unnamed), take the best |
| Secluded Courtyard | 8 | 12 | [approx] static: the choice is made where it's used (best type / colour) |
| Thor, God of Thunder | 4 | 0 | [approx] enters: Dig: look at the top N (3 if unnamed), take the best |
| Thought Vessel | 4 | 0 | [approx] static: no parsed effect; simulator reads the text ("no maximum hand size") |
| Political Triumph | 3 | 10 | [approx] event: OtherEnters: OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals |
| Dáin, Lord of the Iron Hills | 3 | 9 | [approx] static: no parsed effect; simulator reads the text ("as long as you have an enduring story") |
| Captain Marvel, Earth's Protector | 3 | 5 | [approx] power-up: OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals |
| Beorn's Hospitality | 3 | 0 | [approx] activated ability: Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given |
| Propaganda | 2 | 7 | [approx] static: no parsed effect; simulator reads the text ("can't attack") |
| Super-Adaptoid | 2 | 6 | [approx] static: no parsed effect; simulator reads the text (" you control") // [approx] enters: OtherCounters: shield, stun, loyalty, keyword counters exact; others (pla |
| The Sentry, Golden Guardian | 2 | 5 | [approx] enters: Rule "an opponent creates a creature token": special rule acted on in a simplified way |
| Darksteel Colossus | 2 | 2 | [approx] static: Rule "can't stay in a graveyard": special rule acted on in a simplified way |
| Ghalta, Primal Hunger | 2 | 1 | [approx] static: no parsed effect; simulator reads the text (" you control") |
| Boughside Wanderers | 2 | 0 | [approx] enters: Dig: look at the top N (3 if unnamed), take the best |
| Daredevil, Man Without Fear | 2 | 0 | [approx] static: no parsed effect; simulator reads the text ("look at the top ") // [approx] event: OthersAttack: Dig: look at the top N (3 if unnamed), take the best |
| Garruk, Veiled Butcher | 2 | 0 | [approx] static: no parsed effect; simulator reads the text (" an opponent controls") // [approx] loyalty ability: Rule "gets +N/+N until your next turn": special rule ac |
| Koma, World-Eater | 2 | 0 | [approx] static: no parsed effect; simulator reads the text ("~ can't be countered") |
| Rapid Rescue | 2 | 0 | [approx] spell resolves: Dig: look at the top N (3 if unnamed), take the best |
| Uncharted Haven | 2 | 0 | [approx] static: the choice is made where it's used (best type / colour) |
| Captain America's Shield | 1 | 7 | [approx] event: EachAttacker: Lock: can't attack or block (abilities kept); short locks tap and stun |
| H.E.R.B.I.E. Scout Unit | 1 | 7 | [approx] enters: Rule "puts a land from hand onto the battlefield": special rule acted on in a simplified way |
| Herald of Eternal Dawn | 1 | 4 | [approx] static: no parsed effect; simulator reads the text ("lose the game") |
| Bojuka Bog | 1 | 2 | [approx] enters: Rule "exiles a graveyard": special rule acted on in a simplified way |
| Death to Our Enemies | 1 | 2 | [approx] event: Cast: OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals |
| Beorn the Fierce | 1 | 1 | [approx] beginning of Combat: OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals |
| Gandalf, Goblins' Bane | 1 | 1 | [approx] spell resolves: Dig: look at the top N (3 if unnamed), take the best |
| Ghalta the Unstoppable | 1 | 1 | [approx] static: no parsed effect; simulator reads the text (" you control") |
| Secret Invasion | 1 | 1 | [approx] enters: Copy: token copy of a creature; spell copies repeat your last instant/sorcery; "becomes a copy" takes size and keywords |
| Absorbing Man | 1 | 0 | [approx] beginning of Main: Copy: token copy of a creature; spell copies repeat your last instant/sorcery; "becomes a copy" takes size and keywords |
| Archmage of Runes | 1 | 0 | [approx] static: no parsed effect; compiled into cost reduction |

80 approximated cards appear in at least one real or peer deck; the table shows the first 30.

## Limits of this report

- No card was re-played by hand for this report. It combines the engine's self-report with wording patterns. The two earlier card audits in the repo (`research/audit/`, 1,266 cards against printed text and rulings) are the per-card behaviour check; this report does not repeat them.
- "Exact" has not been proven by tests for any card. Roadmap items F3 and F6 (scenario tests by rules section) and probing real decks card by card (`examples/probe_cards`) are what would prove it.
- The fix-branch column assumes the branch's fixes work as its notes and 42 tests say; they were not re-run here.
