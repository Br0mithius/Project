# Comprehensive Rules map of the engine

Every section of the official Magic: The Gathering Comprehensive Rules (effective 6 November 2026) against the rules engine in `src/playtest/`.

- **Now**: branch `main` at `2250976`. Line numbers are for this commit.
- **With fix branch**: `claude/festive-goldberg-inhmrc` at `4844728` (unmerged; the fixes from `research/audit/forge_crossref.md`). Not merged or changed by this report.
- **modelled**: the engine follows the section for every case found. **partial**: some of it is there. **missing**: nothing. **n/a**: the section has no function in a four-player Commander simulator (cosmetic, tournament procedure, another variant).
- "Pool" in the keyword tables is the number of the 1,277 cards in `data/cards.json` whose text has the word (a rough count: card names can match).
- Method: the engine was read by function and searched by term; statuses for fix-branch items rely on that branch's own tests and notes. "Modelled" means no gap was found, not that a rules-section test proves it: there are no tests indexed by rules section yet (roadmap item F3).

## Summary

| Scope | Rows | Modelled | Partial | Missing | n/a |
|---|---|---|---|---|---|
| Sections 100 to 905, now | 148 | 13 | 78 | 30 | 27 |
| Sections 100 to 905, with fix branch | 148 | 13 | 79 | 29 | 27 |
| Keyword actions 701.2 to 701.72, now | 71 | 17 | 13 | 41 | 0 |
| Keyword actions, with fix branch | 71 | 22 | 9 | 40 | 0 |
| Keyword abilities 702.2 to 702.196, now | 195 | 34 | 13 | 148 | 0 |
| Keyword abilities, with fix branch | 195 | 40 | 7 | 148 | 0 |

## The five structural gaps

1. **No stack and no priority (117, 405, 601 to 603, 608).** Spells resolve inside the cast call; players act only in fixed windows; only a counterspell can answer a spell and nothing can answer an ability. This is the largest gap and the fix branch does not change it.
2. **No layer system (613).** One fixed order in `recalc`, no timestamps, no dependency.
3. **Replacement and prevention effects are case by case (614 to 616).** No general "instead" framework and no choice of order by the affected player, except the few cases the fix branch adds.
4. **Targets are chosen at resolution (115, 601.2c, 608.2b).** Harmless while there is no stack; it must change with gap 1.
5. **Rules text is matched by wording (113, 207).** A card outside the pool plays only if its wording is already known; 30 sections (split and face-down cards, Classes, battles, dungeons, monarch, day and night, among others) and 148 of the 195 keyword abilities have no code.

Also found: the 25-round cap awards a win on a standings formula that is not in the rules (104); mulligans stop at two (103.5); the start player is always seat 0 (103.1); code comments cite old rule numbers for Sagas, Adventures and Preparation cards (now 715, 716, 723) and a removed blocker-ordering rule (510.1c).

## Sections


### 1. Game Concepts

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 100 | General | partial | partial | mod.rs:3608 `play_game`; src/deck.rs:290 | Four-player free-for-all games. Deck legality (singleton, colour identity) is checked by the builder under the league's `Rules`, not by the engine. No sideboard or "outside the game" (resolve.rs:9507 finds nothing). |
| 101 | The Magic Golden Rules | partial | partial | resolve.rs:2107 `run_pending` | Card text overrides rules case by case. "Can't beats can" is not a principle in code. APNAP order (101.4) for simultaneous choices is not modelled: choices are made in loop order. Fix branch adds APNAP order for triggers only. |
| 102 | Players | modelled | modelled | state.rs:200 `Player`; state.rs:1078 `opponents` | Every other living player is an opponent. |
| 103 | Starting the Game | partial | partial | mod.rs:186 `new_inner`; ai.rs:1480 `mulligan`; mod.rs:3603 | Shuffle, starting life from league rules (40), commanders in the command zone, London mulligan with the free first one. Gaps: at most two mulligans (CR: no limit); seat 0 always goes first (callers rotate seats); no opening-hand actions or companions (103.6). |
| 104 | Ending the Game | partial | partial | state.rs:4457 `sba`; state.rs:2487 `draw`; mod.rs:3591,3645; resolve.rs:4481 | Loss at 0 life, 10 poison, 21 commander damage, "can't lose", "you win the game". Gaps: drawing from an empty library loses at once on main (fix branch: at the next state-based check, 704.5b); a game still running after 25 rounds is awarded on a standings formula, which is not in the rules (a draw would be the nearest rule, 104.4); no concession; the only loop rule is a draw when state-based actions never settle (104.4b, `ENDLESS` in state.rs), other endless loops are not looked for. |
| 105 | Colors | partial | partial | compile.rs:3757 `compile`; state.rs:1145 | Colours come from the mana cost. Colour-changing only for one Aura wording. No colour indicators, no devoid. |
| 106 | Mana | partial | partial | state.rs:1830 `sources`; state.rs:2404 `pay`; state.rs:2028 `spend_ok`; state.rs:2245 | Costs are paid source by source at payment time with the right colours; hybrid and {C} handled; restricted mana handled. Gaps: bots' mana pool is a count of generic mana (state.rs:239); pools empty between steps only in some paths on main (fix branch: every pool, 500.5); no Phyrexian or snow mana; "tapped for mana" triggers approximated. |
| 107 | Numbers and Symbols | partial | partial | mod.rs:1963 `choose_x`; resolve.rs:355 `x_value` | X, hybrid, tap symbol, loyalty symbols. Gaps: X must be 0 when cast without paying (107.3b), wrong on main, fixed on branch; no Phyrexian, snow, energy, untap symbol {Q}. |
| 108 | Cards | modelled | modelled | state.rs:35 `Perm` (owner, ctrl) | Owner and controller tracked. |
| 109 | Objects | partial | partial | compile.rs `SimCard`; state.rs:35 `Perm` | Permanents and cards are objects. Spells and abilities are never objects on a stack (see 405). |
| 110 | Permanents | partial | partial | state.rs:35 `Perm` | Tapped/untapped, controller, summoning sickness. Missing statuses: flipped, face down, phased out. |
| 111 | Tokens | partial | partial | state.rs:3007 `new_perm`; resolve.rs:2330 `make_token`; resolve.rs:2351 `make_item`; state.rs:846 | Creature tokens; Treasure, Food, Clue, Map, Blood with their abilities. Other predefined tokens (Roles, Powerstone, Incubator...) have none. A token that leaves the battlefield ceases to exist. |
| 112 | Spells | partial | partial | mod.rs:1006 `cast_inner` | A spell resolves inside the cast call; it is never an object that waits on the stack. |
| 113 | Abilities | partial | partial | src/abilities.rs:2619 `parse`; compile.rs `SimAbility` | Abilities are recognised from rules-text patterns (about 60 `Effect` kinds plus named special rules). "Loses all abilities" handled. Abilities that work from the graveyard or hand handled for the wordings in the pool. |
| 114 | Emblems | partial | partial | state.rs:272; state.rs:1413 | Emblems exist with static and triggered abilities; the 5 pool cards that make one are marked approximated by the engine. |
| 115 | Targets | partial | partial | resolve.rs:930 `candidates_all`; resolve.rs:1158 `choose`; mod.rs:813 `targets_exist`; resolve.rs:1089 `ward_payable` | Hexproof, shroud, protection and ward are respected. A spell needs a legal target to be cast, but the target is picked when the effect resolves, not on casting (601.2c). Because nothing can happen in between, the "target became illegal" rule (608.2b) has no code. Changing targets is approximated. |
| 116 | Special Actions | partial | partial | mod.rs:2984 `play_land` | Playing a land only. No turning face up, suspend, companion, unlock, plot or other special actions. |
| 117 | Timing and Priority | missing | missing | mod.rs:3088 `take_turn`; ai.rs:5917 `main_phase`; combat.rs:478, 674; mod.rs:3239; ai.rs:6337 `respond_to_spell` | No priority. Players act in fixed windows: own main phases, defenders before blocks, combat tricks after blocks, other players at the end of turn, counterspells as a spell is cast, protection in answer to removal (resolve.rs:1157). Nobody can respond to an activated or triggered ability, hold priority, or act in upkeep, draw, beginning of combat or between damage steps. |
| 118 | Costs | partial | partial | mod.rs:488 `cast_plan`; mod.rs:427 `extra_payment`; mod.rs:1815 `activation_cost` | Total cost with additional and alternative costs, reductions, taxes, commander tax. Wrong order of increases and reductions on main (601.2f), fixed on branch. Unpayable costs, "pay any amount" and Phyrexian costs not covered. |
| 119 | Life | partial | partial | state.rs:2525 `gain_life`; state.rs:2572 `lose_life` | Gain, loss, payment, "can't gain life", "gain that much plus 1". Setting or exchanging life totals not found. "Your opponents can't gain life" fixed on branch. |
| 120 | Damage | partial | partial | resolve.rs:2952 `hurt`; state.rs:2932 `damage_perm`; state.rs:2592 `damage_player`; combat.rs:736 | Damage to creatures, planeswalkers and players; lifelink, deathtouch, toxic. On main, lifelink and deathtouch count only from creature sources and infect/wither are missing (all fixed on branch). No damage to battles. |
| 121 | Drawing a Card | partial | partial | state.rs:2487 `draw`; state.rs:2471 `draw_doublers` | One card at a time with draw triggers and draw doubling. Empty-library loss is immediate on main (fix branch defers it to state-based actions). General draw replacement choice (121.6) not modelled. |
| 122 | Counters | partial | partial | state.rs:50; resolve.rs:2219 `add_counters`; resolve.rs:2252 `add_other_counters` | +1/+1 and -1/-1 are one net number, so they cancel automatically but a creature can't hold both kinds. Shield, stun, finality, loyalty, lore, poison and keyword counters are separate. Every other named counter shares one tally. No energy, experience or rad counters. |
| 123 | Stickers | missing | missing |  | Not modelled. No pool card uses stickers. |

### 2. Parts of a Card

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 200 | General | modelled | modelled | src/card.rs; compile.rs:3757 | Card parts are read from data/cards.json. |
| 201 | Name | partial | partial | state.rs:3484 | Names drive the legend rule. "Choose a card name" is approximated. |
| 202 | Mana Cost and Color | partial | partial | src/mana.rs; compile.rs:3757 | Mana value and colour from the cost; hybrid costs. Mana value of X on the stack is not relevant without a stack. |
| 203 | Illustration | n/a | n/a |  | No game function. |
| 204 | Color Indicator | missing | missing |  | Not read; card data has no field for it. |
| 205 | Type Line | partial | partial | src/card.rs:334; compile.rs (T_* bits) | Card types, legendary and basic supertypes, creature and land subtypes, changeling. Snow and world supertypes, Kindred and Battle are only words in the type line. |
| 206 | Expansion Symbol | n/a | n/a |  | No game function. |
| 207 | Text Box | partial | partial | src/abilities.rs:2619 `parse` | Rules text is matched by patterns, including some literal `text.contains("...")` checks in the engine (fragile when card data changes). Reminder text ignored. |
| 208 | Power/Toughness | partial | partial | state.rs:1102 `recalc` | Printed, characteristic-defining and modified values; see 613. |
| 209 | Loyalty | modelled | modelled | state.rs `Perm.loyalty`; mod.rs:2217 | Starting loyalty and loyalty costs. |
| 210 | Defense | missing | missing |  | No battles. |
| 211 | Hand Modifier | n/a | n/a |  | Vanguard only. |
| 212 | Life Modifier | n/a | n/a |  | Vanguard only. |
| 213 | Information Below the Text Box | n/a | n/a |  | No game function. |

### 3. Card Types

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 300 | General | partial | partial | compile.rs (T_* bits) | Type bits per card; type-changing effects only for a few wordings ("becomes a creature"). |
| 301 | Artifacts | partial | partial | mod.rs:2769 `equip_cost`; mod.rs:2814 `equip`; mod.rs:2846 `crew`; state.rs:4462 | Equipment and Vehicles. On main only "an Equipment that is a creature unattaches" is checked; the branch adds the general illegal-attachment check (704.5n). No Fortifications. |
| 302 | Creatures | partial | partial | combat.rs:42; state.rs:1892 | Summoning sickness for attacks and tap abilities. On main a summoning-sick land creature still taps for mana (302.6), fixed on branch. |
| 303 | Enchantments | partial | partial | state.rs:4520; mod.rs:1452 | Auras attach on entering and go to the graveyard when their permanent leaves. Enchant restrictions ("enchant creature you control") are not all checked. Sagas: see 715. No Classes, Cases, Rooms, Roles or Curses on players. |
| 304 | Instants | partial | partial | ai.rs:6725 `before_blocks`; ai.rs:9048 `combat_tricks`; ai.rs:7031 `end_of_turn` | Castable only in the engine's fixed windows (see 117). |
| 305 | Lands | partial | partial | mod.rs:2984 `play_land`; mod.rs:2948; state.rs:4566 `land_drops` | One land per turn plus extra drops; lands from the graveyard. No modal double-faced lands. |
| 306 | Planeswalkers | partial | partial | mod.rs:1651; mod.rs:2217; combat.rs:173; state.rs:4510 | One loyalty ability per turn at sorcery timing, can be attacked, damage removes loyalty, 0 loyalty dies. "Loyalty abilities at instant speed" has no effect. |
| 307 | Sorceries | partial | partial | mod.rs:960 `can_cast` | Main-phase timing; "as though it had flash" grants handled for pool wordings. |
| 308 | Kindreds | missing | missing |  | Not modelled. |
| 309 | Dungeons | missing | missing |  | Not modelled. |
| 310 | Battles | missing | missing |  | Not modelled. |
| 311 | Planes | n/a | n/a |  | Planechase only. |
| 312 | Phenomena | n/a | n/a |  | Planechase only. |
| 313 | Vanguards | n/a | n/a |  | Vanguard only. |
| 314 | Schemes | n/a | n/a |  | Archenemy only. |
| 315 | Conspiracies | n/a | n/a |  | Conspiracy Draft only. |

### 4. Zones

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 400 | General | partial | partial | state.rs:200 `Player`; state.rs:4657 `Zone`; state.rs:2616 `leave` | All zones except the stack. A permanent that changes zones becomes a new object. Hidden information is not enforced as a rule (bots simply don't look). |
| 401 | Library | modelled | modelled | state.rs:200; resolve.rs:2911 `mill` | Ordered library, top and bottom, shuffle, search. |
| 402 | Hand | modelled | modelled | mod.rs:3341 `cleanup` | Maximum hand size at cleanup, including "no maximum". |
| 403 | Battlefield | modelled | modelled | state.rs:3145 `enter_card`; state.rs:3375 `after_enter` | Permanents enter and leave with triggers. |
| 404 | Graveyard | partial | partial | state.rs:3652 `to_graveyard` | Graveyards per owner. "Exile it instead" replacements (Rest in Peace) only for one wording on main; the branch adds them. |
| 405 | Stack | missing | missing | state.rs:317 `Pending`; resolve.rs:2107 | There is no stack. Spells resolve as they are cast; triggers wait in a queue and are run with the active player's first (main) or in APNAP order, newest first (branch). Spells and abilities never share one last-in-first-out stack. |
| 406 | Exile | partial | partial | state.rs:94 `exiled_with`; state.rs:296 `Playable`; state.rs:4176 | Exile, "until this leaves" returns, cards playable from exile. No face-down exile. |
| 407 | Ante | n/a | n/a |  | Not used. |
| 408 | Command | modelled | modelled | mod.rs:79; state.rs:272 | Commanders and emblems. |

### 5. Turn Structure

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 500 | General | partial | partial | mod.rs:3088 `take_turn`; mod.rs:3328 `take_turns` | Fixed sequence of steps; extra turns; extra combats. On main no extra main phase follows an extra combat and unused mana doesn't always empty (both fixed on branch). No skipped steps or phases, no extra steps. |
| 501 | Beginning Phase | modelled | modelled | mod.rs:3140-3210 | Untap, upkeep, draw in order. |
| 502 | Untap Step | partial | partial | mod.rs:3140 | Untaps with "doesn't untap" and stun counters. No phasing, no day/night. |
| 503 | Upkeep Step | partial | partial | mod.rs:3201; mod.rs:2998 `phase_triggers` | Upkeep triggers run. No player may act in the upkeep. |
| 504 | Draw Step | partial | partial | mod.rs:3203 | Draw and draw-step triggers; first draw skipped only in two-player games (103.8). No player may act in the draw step. |
| 505 | Main Phase | partial | partial | mod.rs:3260 `main_turn` | Saga lore counters, land plays, sorcery-speed actions. Main phases after extra combats fixed on branch (505.1a). |
| 506 | Combat Phase | partial | partial | combat.rs:238 `combat` | Attacks on players and planeswalkers, several defenders at once. Removal from combat (506.4) fixed on branch. |
| 507 | Beginning of Combat Step | partial | partial | mod.rs:3306 | Triggers run; no window for players to act. |
| 508 | Declare Attackers Step | partial | partial | combat.rs:24 `can_attack`; combat.rs:64 `must_attack`; combat.rs:150 `attack_tax`; combat.rs:404 | Restrictions, requirements, goad, attack taxes, vigilance, attack triggers. On main a second goad overwrites the first and taxes for "you or planeswalkers you control" aren't read (fixed on branch). Requirements are met by bot policy, not by the "maximum number" rule (508.1d). |
| 509 | Declare Blockers Step | partial | partial | combat.rs:116 `can_block`; combat.rs:502 | Evasion, menace, "can't block", block triggers. A creature blocks one attacker only on main; bots still never block several on the branch. |
| 510 | Combat Damage Step | partial | partial | combat.rs:736 `damage_step` | First-strike and regular steps, simultaneous damage, trample, deathtouch, lifelink. On main the regular step uses current keywords instead of who dealt first-strike damage, and a dead player still takes damage (fixed on branch). No window between the two damage steps on either branch. The code orders blockers "CR 510.1c" (combat.rs:769), a rule removed from the current rules; the outcome is still a legal assignment. |
| 511 | End of Combat Step | partial | partial | combat.rs:726 `end_combat` | Creatures leave combat. No window for players to act. |
| 512 | Ending Phase | modelled | modelled | mod.rs:3225-3255 | End step then cleanup. |
| 513 | End Step | partial | partial | mod.rs:3229; mod.rs:3239 | End-step triggers, then the other players' instant window. The active player gets no end-step window. |
| 514 | Cleanup Step | partial | partial | mod.rs:3341 `cleanup` | Hand size, damage wears off, "until end of turn" ends. A second cleanup step when something triggers (514.3a) fixed on branch. |

### 6. Spells, Abilities, and Effects

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 600 | General | modelled | modelled |  | Heading only. |
| 601 | Casting Spells | partial | partial | mod.rs:974 `cast`; mod.rs:1006 `cast_inner`; mod.rs:488 `cast_plan` | Casting from hand, graveyard, exile and the command zone; modes, X, additional and alternative costs; cast triggers resolve before the spell. Gaps: targets chosen at resolution; cost steps in the wrong order on main (601.2f, fixed on branch); the spell never waits on the stack. |
| 602 | Activating Activated Abilities | partial | partial | mod.rs:2243 `activate`; mod.rs:1991 `activation_plan`; mod.rs:2547; mod.rs:2655 | Costs, timing limits, once-per-turn limits, abilities from graveyard and hand. The ability resolves at once; nobody can respond. |
| 603 | Handling Triggered Abilities | partial | partial | state.rs:3532 `emit`; state.rs:3723 `emit_inner`; resolve.rs:2107 `run_pending`; state.rs:451 `Delayed`; state.rs:4434 | Event triggers, phase triggers, delayed and reflexive triggers, intervening "if", last-known information for leaves-the-battlefield triggers, "one or more" batching. Order is active player first, then first in first out on main; APNAP and newest first on the branch (603.3b). Players can't order their own triggers. No state triggers. |
| 604 | Handling Static Abilities | partial | partial | state.rs:1102 `recalc` | Static abilities are re-applied by `recalc`; many are matched by literal text. |
| 605 | Mana Abilities | partial | partial | state.rs:1830 `sources`; state.rs:2142 | Mana abilities are used as payment sources and can't be responded to. Mana abilities with extra costs and triggered mana abilities are approximated. |
| 606 | Loyalty Abilities | partial | partial | mod.rs:1651 `loyalty_host`; mod.rs:2217 | Once per turn per planeswalker, main phase only. Extra-activation and instant-speed grants are not played. |
| 607 | Linked Abilities | partial | partial | state.rs:94 `exiled_with` | "Exiled with this" links for the pool's wordings. |
| 608 | Resolving Spells and Abilities | partial | partial | resolve.rs:1339 `resolve_pending`; resolve.rs:3166 `apply` | Effects apply in written order; permanent spells enter. No recheck of targets (608.2b) and no APNAP order for choices (608.2e). |
| 609 | Effects | partial | partial | resolve.rs:3180 `apply_inner` | About 45 effect kinds plus about 80 named special rules; the engine itself marks 243 of 2,225 parsed effects approximated. |
| 610 | One-Shot Effects | partial | partial | resolve.rs:3180; state.rs:4176 `end_while_on` | One-shot effects and "exile until" returns. Blinking a commander did nothing on main (610.3, fixed on branch). |
| 611 | Continuous Effects | partial | partial | state.rs:491 `WhileOn`; state.rs `Perm.till` | Until end of turn, until your next turn, for as long as. One "until your next turn" effect per permanent. "-X/-X until your next turn" ended at end of turn on main (fixed on branch). |
| 612 | Text-Changing Effects | missing | missing |  | Not modelled. No pool card needs it. |
| 613 | Interaction of Continuous Effects | partial | partial | state.rs:1102 `recalc` | No layer system. `recalc` applies effects in one fixed order (type and ability changes from Auras, characteristic-defining values, set base, counters, pumps). No timestamps and no dependency (613.7, 613.8). On main a set base value stacks with a characteristic-defining one (fixed on branch). |
| 614 | Replacement Effects | partial | partial | state.rs:2471; state.rs:2532; state.rs:2625; resolve.rs:271 `doubles`; compile.rs:108 | Handled case by case: enters tapped, enters with counters, draw and life-gain replacements, token and counter doublers, finality counters, "exile it instead", the commander zone change. No general framework. Branch adds graveyard replacements, regeneration and enters-with counters seen by enter triggers. |
| 615 | Prevention Effects | partial | partial | combat.rs:696; combat.rs:852; combat.rs:865; state.rs:2937 | Fog, "prevent all combat damage to and by", protection, "prevent all damage to this", shield counters. No "prevent the next N damage" shields. |
| 616 | Interaction of Replacement and/or Prevention Effects | missing | partial | resolve.rs:271; resolve.rs:3019 `damage_bonus` | On main effects apply in a fixed order and two doublers give x2. The branch stacks doublers and lets the affected player order "plus one" against doubling. The affected player's free choice of order is not general on either branch. |

### 7. Additional Rules

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 700 | General | partial | partial | mod.rs:848 | Modal spells and abilities, "dies", "choose one that hasn't been chosen". No devotion, party or similar game terms beyond what pool cards word out. |
| 701 | Keyword Actions | partial | partial |  | See the keyword action table below. |
| 702 | Keyword Abilities | partial | partial | compile.rs:251 `KEYWORDS`; mod.rs:3543 `KEYWORDS_PLAYED` | See the keyword ability table below. |
| 703 | Turn-Based Actions | partial | partial | mod.rs:3088 `take_turn`; mod.rs:3262 | Untapping, drawing, Saga lore counters, attack and block declaration, combat damage, cleanup. No phasing or day/night actions. |
| 704 | State-Based Actions | partial | partial | state.rs:4457 `sba`; state.rs:3484 | Checked in a loop, simultaneously: 0 life, 10 poison, 21 commander damage, 0 toughness, lethal damage, deathtouch damage, 0 loyalty, Aura with nothing to enchant, Equipment that is a creature. On main the legend rule is applied only when a permanent enters and the empty-library loss is immediate. Branch adds legend rule, illegal attachments, Saga sacrifice and the commander zone choice as state-based actions. Not present: world rule, battles, Roles, dungeon, speed. |
| 705 | Flipping a Coin | missing | missing |  | Not modelled. No pool card flips a coin. |
| 706 | Rolling a Die | missing | missing |  | Not modelled. No pool card rolls dice. |
| 707 | Copying Objects | partial | partial | resolve.rs:8184 `copy_spell`; resolve.rs:8224 `token_copies` | Token copies of creatures, spell copies replay the spell's effects, "becomes a copy" takes size and keywords only. Copiable values are not modelled as a rule. Token copies had no dies triggers of their own on main (fixed on branch). |
| 708 | Face-Down Spells and Permanents | missing | missing |  | Not modelled. |
| 709 | Split Cards | missing | missing |  | Not modelled. |
| 710 | Flip Cards | missing | missing |  | Not modelled. |
| 711 | Leveler Cards | missing | missing |  | Not modelled. |
| 712 | Double-Faced Cards | partial | partial | resolve.rs:10139 `transform`; compile.rs:1031 | Transforming cards: front is cast, back face replaces characteristics. No modal double-faced cards. Card data has no structured back face. |
| 713 | Meld Cards | missing | missing |  | Not modelled. |
| 714 | Substitute Cards | n/a | n/a |  | Physical-card rule. |
| 715 | Saga Cards | partial | partial | state.rs:3411; mod.rs:3262; compile.rs `Trig::Chapter` | Lore counter on entering and each turn, chapter abilities. The final-chapter sacrifice is checked only at the turn counter on main (fixed on branch). No read ahead. Code comments cite this as CR 714 (old numbering). |
| 716 | Adventurer Cards | partial | partial | mod.rs:102 `Src::Adventure`; state.rs:211 | Cast the Adventure, exile, cast the creature later. Code comments cite this as CR 715 (old numbering). |
| 717 | Class Cards | missing | missing |  | Not modelled. |
| 718 | Attraction Cards | missing | missing |  | Not modelled. |
| 719 | Prototype Cards | missing | missing |  | Not modelled. |
| 720 | Case Cards | missing | missing |  | Not modelled. |
| 721 | Omen Cards | missing | missing |  | Not modelled. |
| 722 | Station Cards | missing | missing |  | Not modelled. |
| 723 | Preparation Cards | partial | partial | state.rs:82 `Perm.prepared`; mod.rs:104 `Src::Prepared`; resolve.rs:7117 | A prepared creature's spell copy can be cast (24 pool cards). Code comments cite this as CR 722 (old numbering). Not checked line by line against 723. |
| 724 | Controlling Another Player | partial | partial | mod.rs:3285 | The controlled turn is reduced to "play a land and nothing else". Marked approximated by the engine. |
| 725 | Ending Turns and Phases | partial | partial | resolve.rs:8841; mod.rs:3223 | "End the turn" jumps to cleanup; marked approximated. |
| 726 | The Monarch | missing | missing |  | Not modelled. |
| 727 | The Initiative | missing | missing |  | Not modelled. |
| 728 | Restarting the Game | missing | missing |  | Not modelled. |
| 729 | Rad Counters | missing | missing |  | Not modelled. |
| 730 | Subgames | missing | missing |  | Not modelled. |
| 731 | Merging with Permanents | missing | missing |  | Not modelled. |
| 732 | Day and Night | missing | missing |  | Not modelled. |
| 733 | Taking Shortcuts | n/a | n/a | resolve.rs:2110; mod.rs:3299 | Tournament procedure. The engine caps loops instead (60 triggers in a row, 5 combats a turn), which is not a rule. |
| 734 | Handling Illegal Actions | n/a | n/a | combat.rs:585 | The engine is meant not to allow illegal actions; an illegal menace block is undone. |

### 8. Multiplayer Rules

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 800 | General | partial | partial | state.rs:4479 | A player who leaves takes their permanents, and control effects end (800.4a). Combat damage to a player who already lost still counted on main (fixed on branch). |
| 801 | Limited Range of Influence Option | n/a | n/a |  | Not used in Commander. |
| 802 | Attack Multiple Players Option | modelled | modelled | combat.rs:8 `Def`; combat.rs:238 | Each attacker picks its own player or planeswalker. |
| 803 | Attack Left and Attack Right Options | n/a | n/a |  | Not used. |
| 804 | Deploy Creatures Option | n/a | n/a |  | Not used. |
| 805 | Shared Team Turns Option | n/a | n/a |  | Not used. |
| 806 | Free-for-All Variant | partial | partial | mod.rs:3615 `play` | Turns in seat order, last player standing wins. Start player is seat 0, not random. |
| 807 | Grand Melee Variant | n/a | n/a |  | Not used. |
| 808 | Team vs. Team Variant | n/a | n/a |  | Not used. |
| 809 | Emperor Variant | n/a | n/a |  | Not used. |
| 810 | Two-Headed Giant Variant | n/a | n/a |  | Not used. |
| 811 | Alternating Teams Variant | n/a | n/a |  | Not used. |

### 9. Casual Variants

| CR | Section | Now | With fix branch | Engine code | What is there and what is not |
|---|---|---|---|---|---|
| 900 | General | modelled | modelled |  | Heading only. |
| 901 | Planechase | n/a | n/a |  | Not used. |
| 902 | Vanguard | n/a | n/a |  | Not used. |
| 903 | Commander | partial | partial | mod.rs:79; src/deck.rs:99, 290; mod.rs:488; state.rs:2615; combat.rs:963; state.rs:4474 | Commander and partner in the command zone, colour identity and deck checks in the builder, 40 life, commander tax, 21 commander damage per commander. On main a commander always goes to the command zone (no owner's choice, 903.9a) and a free cast drops the tax (903.8); both fixed on branch. Other partner variants (partner with, backgrounds) and companions are missing. The league allows non-singleton decks by its own rules. |
| 904 | Archenemy | n/a | n/a |  | Not used. |
| 905 | Conspiracy Draft | n/a | n/a |  | Not used. |

## Keyword actions (701)

701.1 and 702.1 are general rules. Engine code is the first places the word is found.

| CR | Keyword | Now | With fix branch | Pool | Engine code | Note |
|---|---|---|---|---|---|---|
| 701.2 | Activate | partial | partial | 93 | abilities.rs:532 abilities.rs:2082 abilities.rs:2432 abilities.rs:2473 | Abilities resolve at once, no responses (602). |
| 701.3 | Attach | partial | modelled | 34 | abilities.rs:362 abilities.rs:363 abilities.rs:1775 abilities.rs:1776 | Attaching works; illegal attachments fall off only on the branch. |
| 701.4 | Behold | partial | partial | 3 | compile.rs:665 compile.rs:892 compile.rs:1122 compile.rs:1123 | Read for the pool's wordings (behold a Jace, an Elf). |
| 701.5 | Cast | partial | partial | 231 | abilities.rs:358 abilities.rs:360 abilities.rs:372 abilities.rs:411 | See 601. |
| 701.6 | Counter | partial | partial | 236 | abilities.rs:229 abilities.rs:403 abilities.rs:786 abilities.rs:1130 | Spells only, by a counterspell cast as the spell is cast. Abilities can't be countered. |
| 701.7 | Create | modelled | modelled | 213 | abilities.rs:780 abilities.rs:1280 abilities.rs:1346 abilities.rs:1684 |  |
| 701.8 | Destroy | partial | modelled | 77 | abilities.rs:7 abilities.rs:262 abilities.rs:540 abilities.rs:702 | On main a mass destroy removes creatures one at a time and there is no regeneration. |
| 701.9 | Discard | modelled | modelled | 92 | abilities.rs:295 abilities.rs:297 abilities.rs:421 abilities.rs:475 |  |
| 701.10 | Double | partial | partial | 32 | abilities.rs:589 abilities.rs:602 abilities.rs:763 abilities.rs:1452 | Doubling counters is marked approximated by the engine. |
| 701.11 | Triple | missing | missing | 0 |  |  |
| 701.12 | Exchange | partial | partial | 1 | abilities.rs:2154 resolve.rs:9520 resolve.rs:9563 resolve.rs:9591 | Exchange of control, approximated (one pool card). |
| 701.13 | Exile | modelled | modelled | 128 | abilities.rs:182 abilities.rs:264 abilities.rs:354 abilities.rs:358 |  |
| 701.14 | Fight | modelled | modelled | 1 | abilities.rs:273 abilities.rs:707 abilities.rs:746 abilities.rs:1028 |  |
| 701.15 | Goad | partial | modelled | 0 | abilities.rs:351 abilities.rs:1701 abilities.rs:1702 abilities.rs:3851 | On main a second goad overwrites the first. No pool card goads. |
| 701.16 | Investigate | modelled | modelled | 2 | abilities.rs:1225 card.rs:699 |  |
| 701.17 | Mill | modelled | modelled | 18 | abilities.rs:300 abilities.rs:728 abilities.rs:767 abilities.rs:1239 |  |
| 701.18 | Play | modelled | modelled | 24 | abilities.rs:436 abilities.rs:574 abilities.rs:1837 abilities.rs:1839 |  |
| 701.19 | Regenerate | missing | modelled | 0 |  | Added on the branch (people playing by hand get no prompt). |
| 701.20 | Reveal | partial | partial | 50 | abilities.rs:368 abilities.rs:1823 abilities.rs:1824 abilities.rs:1832 | Revealing has no information effect. |
| 701.21 | Sacrifice | modelled | modelled | 126 | abilities.rs:286 abilities.rs:426 abilities.rs:472 abilities.rs:473 |  |
| 701.22 | Scry | modelled | modelled | 28 | abilities.rs:303 abilities.rs:729 abilities.rs:768 abilities.rs:1244 |  |
| 701.23 | Search | modelled | modelled | 53 | abilities.rs:1607 abilities.rs:1608 abilities.rs:1609 abilities.rs:1611 |  |
| 701.24 | Shuffle | modelled | modelled | 58 | abilities.rs:2058 abilities.rs:2132 abilities.rs:2435 card.rs:896 |  |
| 701.25 | Surveil | modelled | modelled | 56 | abilities.rs:347 abilities.rs:768 abilities.rs:3781 compile.rs:2164 |  |
| 701.26 | Tap and Untap | modelled | modelled | 0 |  |  |
| 701.27 | Transform | partial | partial | 6 | compile.rs:1031 compile.rs:1033 compile.rs:2859 compile.rs:2866 | Transforming pool cards only; see 712. |
| 701.28 | Convert | missing | missing | 0 |  |  |
| 701.29 | Fateseal | missing | missing | 0 |  |  |
| 701.30 | Clash | missing | missing | 1 |  | Engine hit is a card name only. |
| 701.31 | Planeswalk | missing | missing | 0 |  |  |
| 701.32 | Set in Motion | missing | missing | 0 |  |  |
| 701.33 | Abandon | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 701.34 | Proliferate | partial | partial | 1 | abilities.rs:352 abilities.rs:1704 abilities.rs:1705 abilities.rs:3852 | Chooses own counters, loyalty and opponents' poison; skips counter doublers. |
| 701.35 | Detain | missing | missing | 0 |  |  |
| 701.36 | Populate | missing | missing | 0 |  |  |
| 701.37 | Monstrosity | missing | missing | 0 |  |  |
| 701.38 | Vote | missing | missing | 0 |  |  |
| 701.39 | Bolster | missing | missing | 0 |  |  |
| 701.40 | Manifest | missing | missing | 0 |  |  |
| 701.41 | Support | missing | missing | 0 |  |  |
| 701.42 | Meld | missing | missing | 0 |  |  |
| 701.43 | Exert | missing | missing | 0 |  |  |
| 701.44 | Explore | missing | missing | 0 |  |  |
| 701.45 | Assemble | missing | missing | 0 |  |  |
| 701.46 | Adapt | missing | missing | 0 |  |  |
| 701.47 | Amass | partial | modelled | 14 | abilities.rs:5 abilities.rs:350 abilities.rs:731 abilities.rs:770 | On main only a token Army is found. |
| 701.48 | Learn | missing | missing | 0 |  |  |
| 701.49 | Venture into the Dungeon | missing | missing | 0 |  |  |
| 701.50 | Connive | modelled | modelled | 2 | abilities.rs:5 abilities.rs:295 abilities.rs:1137 abilities.rs:1178 |  |
| 701.51 | Open an Attraction | missing | missing | 0 |  |  |
| 701.52 | Roll to Visit Your Attractions | missing | missing | 0 |  |  |
| 701.53 | Incubate | missing | missing | 0 |  |  |
| 701.54 | The Ring Tempts You | missing | missing | 0 |  |  |
| 701.55 | Face a Villainous Choice | missing | missing | 0 |  |  |
| 701.56 | Time Travel | missing | missing | 0 |  |  |
| 701.57 | Discover | missing | missing | 0 |  |  |
| 701.58 | Cloak | missing | missing | 1 |  | Engine hit is a card name only. |
| 701.59 | Collect Evidence | missing | missing | 0 |  |  |
| 701.60 | Suspect | missing | missing | 0 |  |  |
| 701.61 | Forage | missing | missing | 0 |  |  |
| 701.62 | Manifest Dread | missing | missing | 0 |  |  |
| 701.63 | Endure | missing | missing | 0 |  |  |
| 701.64 | Harness | modelled | modelled | 1 | abilities.rs:2105 abilities.rs:3311 abilities.rs:3317 abilities.rs:3509 | One pool card (The Mind Stone). |
| 701.65 | Airbend | missing | missing | 0 |  |  |
| 701.66 | Earthbend | missing | missing | 0 |  |  |
| 701.67 | Waterbend | missing | missing | 0 |  |  |
| 701.68 | Blight | missing | missing | 0 |  |  |
| 701.69 | Heal | missing | missing | 0 |  |  |
| 701.70 | Recruit | modelled | modelled | 10 | abilities.rs:5 abilities.rs:295 abilities.rs:1138 abilities.rs:1142 | Not checked line by line against 701.70. |
| 701.71 | Empower Jace | modelled | modelled | 35 | abilities.rs:3849 resolve.rs:6497 | Matches 701.71a as fetched: Jace token, loyalty added, -1 surveil, -3 draw. |
| 701.72 | Assimilate | missing | missing | 0 |  |  |

## Keyword abilities (702)

701.1 and 702.1 are general rules. Engine code is the first places the word is found.

| CR | Keyword | Now | With fix branch | Pool | Engine code | Note |
|---|---|---|---|---|---|---|
| 702.2 | Deathtouch | partial | modelled | 37 | abilities.rs:598 abilities.rs:763 abilities.rs:4271 abilities.rs:4388 | On main it counts only from creature sources. |
| 702.3 | Defender | modelled | modelled | 10 | abilities.rs:228 abilities.rs:607 compile.rs:21 compile.rs:49 |  |
| 702.4 | Double Strike | partial | modelled | 22 | abilities.rs:602 abilities.rs:763 abilities.rs:1452 compile.rs:260 | On main the regular damage step uses current keywords. |
| 702.5 | Enchant | partial | partial | 24 | abilities.rs:625 abilities.rs:2587 abilities.rs:2609 compile.rs:1204 | "Enchant creature you control" style limits are not all checked. |
| 702.6 | Equip | modelled | modelled | 40 | abilities.rs:584 abilities.rs:614 abilities.rs:2581 abilities.rs:2582 |  |
| 702.7 | First Strike | partial | modelled | 33 | abilities.rs:601 abilities.rs:763 compile.rs:259 resolve.rs:5199 | As double strike. No trick window between damage steps on either branch. |
| 702.8 | Flash | partial | partial | 57 | abilities.rs:608 abilities.rs:2464 abilities.rs:2465 compile.rs:23 | Only in the engine's fixed windows (117). |
| 702.9 | Flying | modelled | modelled | 186 | abilities.rs:102 abilities.rs:175 abilities.rs:227 abilities.rs:325 |  |
| 702.10 | Haste | modelled | modelled | 51 | abilities.rs:600 abilities.rs:763 abilities.rs:1477 abilities.rs:2380 |  |
| 702.11 | Hexproof | modelled | modelled | 26 | abilities.rs:325 abilities.rs:605 abilities.rs:763 abilities.rs:1471 | Including "hexproof from". |
| 702.12 | Indestructible | modelled | modelled | 32 | abilities.rs:325 abilities.rs:604 abilities.rs:763 abilities.rs:1855 |  |
| 702.13 | Intimidate | modelled | modelled | 0 | abilities.rs:630 abilities.rs:4137 compile.rs:29 compile.rs:271 | In code; no pool card. |
| 702.14 | Landwalk | missing | missing | 0 |  |  |
| 702.15 | Lifelink | partial | modelled | 35 | abilities.rs:599 abilities.rs:763 abilities.rs:4153 abilities.rs:4271 | On main it counts only from creature sources. |
| 702.16 | Protection | partial | partial | 1 | abilities.rs:611 abilities.rs:763 abilities.rs:2600 abilities.rs:4146 | Damage, blocking and targeting covered. Attachments fall off on the branch. "Gains protection from" grants not modelled. |
| 702.17 | Reach | modelled | modelled | 46 | abilities.rs:595 abilities.rs:763 abilities.rs:4339 card.rs:896 |  |
| 702.18 | Shroud | modelled | modelled | 0 | abilities.rs:606 abilities.rs:1938 abilities.rs:4146 compile.rs:33 |  |
| 702.19 | Trample | modelled | modelled | 81 | abilities.rs:596 abilities.rs:763 abilities.rs:1452 abilities.rs:1488 | Trample over planeswalkers not checked. |
| 702.20 | Vigilance | modelled | modelled | 68 | abilities.rs:603 abilities.rs:763 abilities.rs:803 compile.rs:18 |  |
| 702.21 | Ward | partial | partial | 22 | abilities.rs:584 abilities.rs:610 abilities.rs:763 abilities.rs:2581 | The cost is paid when the target is picked; there is no ward trigger to respond to. |
| 702.22 | Banding | missing | missing | 0 |  |  |
| 702.23 | Rampage | missing | missing | 0 |  |  |
| 702.24 | Cumulative Upkeep | missing | missing | 0 |  |  |
| 702.25 | Flanking | modelled | modelled | 0 | abilities.rs:628 compile.rs:31 compile.rs:273 combat.rs:656 | In code; no pool card. |
| 702.26 | Phasing | missing | missing | 0 |  |  |
| 702.27 | Buyback | missing | missing | 0 |  |  |
| 702.28 | Shadow | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.29 | Cycling | modelled | modelled | 1 | abilities.rs:624 abilities.rs:2582 abilities.rs:2608 abilities.rs:4249 | With basic landcycling and typecycling. |
| 702.30 | Echo | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.31 | Horsemanship | missing | missing | 0 |  |  |
| 702.32 | Fading | missing | missing | 0 |  |  |
| 702.33 | Kicker | modelled | modelled | 10 | abilities.rs:2582 abilities.rs:2603 compile.rs:1137 compile.rs:3329 | No multikicker. |
| 702.34 | Flashback | modelled | modelled | 17 | abilities.rs:372 abilities.rs:2311 abilities.rs:2582 abilities.rs:2602 |  |
| 702.35 | Madness | missing | missing | 0 |  |  |
| 702.36 | Fear | modelled | modelled | 0 | abilities.rs:629 abilities.rs:4137 compile.rs:28 compile.rs:270 | In code; no pool card. |
| 702.37 | Morph | missing | missing | 0 |  |  |
| 702.38 | Amplify | missing | missing | 0 |  |  |
| 702.39 | Provoke | missing | missing | 0 |  |  |
| 702.40 | Storm | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.41 | Affinity | modelled | modelled | 3 | abilities.rs:619 abilities.rs:2601 compile.rs:1072 compile.rs:1078 |  |
| 702.42 | Entwine | missing | missing | 0 |  |  |
| 702.43 | Modular | missing | missing | 0 |  |  |
| 702.44 | Sunburst | missing | missing | 0 |  |  |
| 702.45 | Bushido | missing | missing | 0 |  |  |
| 702.46 | Soulshift | missing | missing | 0 |  |  |
| 702.47 | Splice | missing | missing | 0 |  |  |
| 702.48 | Offering | missing | missing | 0 |  |  |
| 702.49 | Ninjutsu | missing | missing | 0 |  |  |
| 702.50 | Epic | missing | missing | 0 |  |  |
| 702.51 | Convoke | partial | modelled | 1 | abilities.rs:617 compile.rs:1145 compile.rs:4281 mod.rs:147 | On main it can't pay a tax. |
| 702.52 | Dredge | missing | missing | 0 |  |  |
| 702.53 | Transmute | missing | missing | 0 |  |  |
| 702.54 | Bloodthirst | missing | missing | 0 |  |  |
| 702.55 | Haunt | missing | missing | 0 |  |  |
| 702.56 | Replicate | missing | missing | 0 |  |  |
| 702.57 | Forecast | missing | missing | 0 |  |  |
| 702.58 | Graft | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.59 | Recover | missing | missing | 0 |  |  |
| 702.60 | Ripple | missing | missing | 0 |  |  |
| 702.61 | Split Second | partial | partial | 1 | abilities.rs:2476 abilities.rs:2607 compile.rs:93 compile.rs:203 | Stops counterspells; without a stack that is all it can mean. |
| 702.62 | Suspend | missing | missing | 0 |  |  |
| 702.63 | Vanishing | missing | missing | 0 |  |  |
| 702.64 | Absorb | missing | missing | 0 |  |  |
| 702.65 | Aura Swap | missing | missing | 0 |  |  |
| 702.66 | Delve | missing | missing | 0 |  |  |
| 702.67 | Fortify | missing | missing | 0 |  |  |
| 702.68 | Frenzy | missing | missing | 0 |  |  |
| 702.69 | Gravestorm | missing | missing | 0 |  |  |
| 702.70 | Poisonous | missing | missing | 0 |  |  |
| 702.71 | Transfigure | missing | missing | 0 |  |  |
| 702.72 | Champion | missing | missing | 0 |  |  |
| 702.73 | Changeling | modelled | modelled | 2 | abilities.rs:621 compile.rs:1148 compile.rs:1327 compile.rs:4284 |  |
| 702.74 | Evoke | missing | missing | 0 |  |  |
| 702.75 | Hideaway | missing | missing | 0 |  |  |
| 702.76 | Prowl | missing | missing | 0 |  |  |
| 702.77 | Reinforce | missing | missing | 0 |  |  |
| 702.78 | Conspire | missing | missing | 0 |  |  |
| 702.79 | Persist | missing | missing | 0 |  |  |
| 702.80 | Wither | missing | missing | 0 |  |  |
| 702.81 | Retrace | missing | missing | 0 |  |  |
| 702.82 | Devour | missing | missing | 0 |  |  |
| 702.83 | Exalted | missing | missing | 0 |  |  |
| 702.84 | Unearth | missing | missing | 0 |  |  |
| 702.85 | Cascade | missing | missing | 0 |  |  |
| 702.86 | Annihilator | missing | missing | 0 |  |  |
| 702.87 | Level Up | missing | missing | 0 |  |  |
| 702.88 | Rebound | missing | missing | 0 |  |  |
| 702.89 | Umbra Armor | missing | missing | 0 |  |  |
| 702.90 | Infect | missing | missing | 0 |  |  |
| 702.91 | Battle Cry | missing | missing | 0 |  |  |
| 702.92 | Living Weapon | modelled | modelled | 0 | abilities.rs:626 abilities.rs:4473 compile.rs:4283 state.rs:3374 | In code; no pool card. |
| 702.93 | Undying | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.94 | Miracle | missing | missing | 0 |  |  |
| 702.95 | Soulbond | missing | missing | 0 |  |  |
| 702.96 | Overload | modelled | modelled | 1 | abilities.rs:2604 compile.rs:1138 compile.rs:2555 compile.rs:2557 |  |
| 702.97 | Scavenge | missing | missing | 0 |  |  |
| 702.98 | Unleash | missing | missing | 0 |  |  |
| 702.99 | Cipher | missing | missing | 0 |  |  |
| 702.100 | Evolve | missing | missing | 0 |  |  |
| 702.101 | Extort | modelled | modelled | 1 | abilities.rs:620 compile.rs:1144 compile.rs:4280 state.rs:4284 |  |
| 702.102 | Fuse | missing | missing | 0 |  |  |
| 702.103 | Bestow | missing | missing | 0 |  |  |
| 702.104 | Tribute | missing | missing | 0 |  |  |
| 702.105 | Dethrone | missing | missing | 0 |  |  |
| 702.106 | Hidden Agenda | missing | missing | 0 |  |  |
| 702.107 | Outlast | missing | missing | 0 |  |  |
| 702.108 | Prowess | modelled | modelled | 20 | abilities.rs:609 abilities.rs:763 compile.rs:27 compile.rs:269 |  |
| 702.109 | Dash | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.110 | Exploit | missing | missing | 0 |  |  |
| 702.111 | Menace | modelled | modelled | 35 | abilities.rs:597 abilities.rs:763 abilities.rs:4137 card.rs:718 |  |
| 702.112 | Renown | missing | missing | 0 |  |  |
| 702.113 | Awaken | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.114 | Devoid | missing | missing | 0 |  |  |
| 702.115 | Ingest | missing | missing | 0 |  |  |
| 702.116 | Myriad | missing | missing | 0 |  |  |
| 702.117 | Surge | missing | missing | 0 |  |  |
| 702.118 | Skulk | modelled | modelled | 0 | abilities.rs:631 abilities.rs:4137 compile.rs:30 compile.rs:272 | In code; no pool card. |
| 702.119 | Emerge | missing | missing | 0 |  |  |
| 702.120 | Escalate | missing | missing | 0 |  |  |
| 702.121 | Melee | missing | missing | 0 |  |  |
| 702.122 | Crew | modelled | modelled | 6 | abilities.rs:615 abilities.rs:4607 compile.rs:1127 compile.rs:1409 |  |
| 702.123 | Fabricate | missing | missing | 0 |  |  |
| 702.124 | Partner | partial | partial | 1 | abilities.rs:616 state.rs:68 mod.rs:45 mod.rs:79 | Two commanders. No "partner with", backgrounds or other variants. |
| 702.125 | Undaunted | missing | missing | 0 |  |  |
| 702.126 | Improvise | partial | modelled | 2 | abilities.rs:618 abilities.rs:2486 compile.rs:95 compile.rs:96 | On main it can't pay a tax. |
| 702.127 | Aftermath | missing | missing | 0 |  |  |
| 702.128 | Embalm | missing | missing | 0 |  |  |
| 702.129 | Eternalize | missing | missing | 0 |  |  |
| 702.130 | Afflict | missing | missing | 0 |  |  |
| 702.131 | Ascend | missing | missing | 0 |  |  |
| 702.132 | Assist | missing | missing | 0 |  |  |
| 702.133 | Jump-Start | missing | missing | 0 |  |  |
| 702.134 | Mentor | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.135 | Afterlife | missing | missing | 0 |  |  |
| 702.136 | Riot | missing | missing | 0 |  |  |
| 702.137 | Spectacle | missing | missing | 0 |  |  |
| 702.138 | Escape | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.139 | Companion | missing | missing | 0 |  |  |
| 702.140 | Mutate | missing | missing | 0 |  |  |
| 702.141 | Encore | missing | missing | 0 |  |  |
| 702.142 | Boast | modelled | modelled | 1 | abilities.rs:3312 abilities.rs:3314 abilities.rs:3319 abilities.rs:3459 | One pool card. |
| 702.143 | Foretell | missing | missing | 0 |  |  |
| 702.144 | Demonstrate | missing | missing | 0 |  |  |
| 702.145 | Daybound and Nightbound | missing | missing | 0 |  |  |
| 702.146 | Disturb | missing | missing | 0 |  |  |
| 702.147 | Decayed | missing | missing | 0 |  |  |
| 702.148 | Cleave | missing | missing | 0 |  |  |
| 702.149 | Training | missing | missing | 0 |  |  |
| 702.150 | Compleated | missing | missing | 0 |  |  |
| 702.151 | Reconfigure | missing | missing | 0 |  |  |
| 702.152 | Blitz | missing | missing | 0 |  |  |
| 702.153 | Casualty | missing | missing | 0 |  |  |
| 702.154 | Enlist | missing | missing | 0 |  |  |
| 702.155 | Read Ahead | missing | missing | 0 |  |  |
| 702.156 | Ravenous | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.157 | Squad | missing | missing | 0 |  |  |
| 702.158 | Space Sculptor | missing | missing | 0 |  |  |
| 702.159 | Visit | missing | missing | 0 |  |  |
| 702.160 | Prototype | missing | missing | 0 |  |  |
| 702.161 | Living Metal | missing | missing | 0 |  |  |
| 702.162 | More Than Meets the Eye | missing | missing | 0 |  |  |
| 702.163 | For Mirrodin! | missing | missing | 0 |  |  |
| 702.164 | Toxic | modelled | modelled | 0 | abilities.rs:632 compile.rs:1099 compile.rs:4217 state.rs:2592 | In code; no pool card. |
| 702.165 | Backup | missing | missing | 0 |  |  |
| 702.166 | Bargain | missing | missing | 0 |  |  |
| 702.167 | Craft | missing | missing | 0 |  |  |
| 702.168 | Disguise | missing | missing | 0 |  |  |
| 702.169 | Solved | missing | missing | 0 |  |  |
| 702.170 | Plot | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.171 | Saddle | missing | missing | 0 |  |  |
| 702.172 | Spree | missing | missing | 0 |  |  |
| 702.173 | Freerunning | missing | missing | 0 |  |  |
| 702.174 | Gift | modelled | modelled | 1 | abilities.rs:633 compile.rs:802 compile.rs:1143 compile.rs:1696 |  |
| 702.175 | Offspring | modelled | modelled | 0 | abilities.rs:627 compile.rs:1142 compile.rs:4275 compile.rs:4277 | In code; no pool card. |
| 702.176 | Impending | missing | missing | 0 |  |  |
| 702.177 | Exhaust | modelled | modelled | 1 | abilities.rs:3193 abilities.rs:3312 abilities.rs:3313 abilities.rs:3318 | One pool card. |
| 702.178 | Max Speed | missing | missing | 0 |  |  |
| 702.179 | Start Your Engines! | missing | missing | 0 |  |  |
| 702.180 | Harmonize | missing | missing | 0 |  |  |
| 702.181 | Mobilize | missing | missing | 0 |  |  |
| 702.182 | Job Select | missing | missing | 0 |  |  |
| 702.183 | Tiered | missing | missing | 0 |  |  |
| 702.184 | Station | missing | missing | 0 |  |  |
| 702.185 | Warp | missing | missing | 0 |  | Word appears only as a card name or unrelated word. |
| 702.186 | Infinity | modelled | modelled | 0 | abilities.rs:2105 abilities.rs:3310 compile.rs:931 compile.rs:4398 | One pool card (The Mind Stone). |
| 702.187 | Mayhem | missing | missing | 0 |  |  |
| 702.188 | Web-slinging | missing | missing | 0 |  |  |
| 702.189 | Firebending | missing | missing | 0 |  |  |
| 702.190 | Sneak | partial | partial | 2 | abilities.rs:2605 compile.rs:1139 compile.rs:1140 compile.rs:4270 | Engine marks it simplified. CR 702.190a: cast when an instant could be cast in your declare blockers step, paying the sneak cost and returning an unblocked creature. |
| 702.191 | Increment | missing | missing | 0 |  |  |
| 702.192 | Paradigm | missing | missing | 0 |  |  |
| 702.193 | Power-up | modelled | modelled | 24 | abilities.rs:4 abilities.rs:10 abilities.rs:397 abilities.rs:532 | Matches 702.193a as fetched: once only, cost reduced by the permanent's mana cost the turn it entered. |
| 702.194 | Teamwork | modelled | modelled | 13 | abilities.rs:5 abilities.rs:584 abilities.rs:613 abilities.rs:661 | Additional cost of tapping creatures with total power N or more (702.194a). |
| 702.195 | Storied | modelled | modelled | 9 | abilities.rs:5 abilities.rs:612 abilities.rs:2554 abilities.rs:2902 | Enduring story at three artifacts, Sagas and/or legendary permanents, kept for the game (702.195a). |
| 702.196 | Beam me up | missing | missing | 0 |  |  |

## What the fix branch changes

The branch fixes sections 1 to 3 of `forge_crossref.md` except the missing window between damage steps, plus keyword items 4.1 to 4.3, with 42 tests in `audit_{combat,zones,costs,triggers,replace,keyword}_tests.rs` (named by area, not by rules section). Its own notes report 599 tests passing and the probe snapshot not re-accepted (two cards changed, both judged correct). It was forked on 30 November and touches the same files as four days of bot work on `main`, so merging needs conflict resolution, a SIM_VERSION bump and re-measured card values. Limits its notes leave open: multi-blocks by bots, combat evaluation of infect and wither, flat attack-tax valuation, no priority between cleanup steps or damage steps, commanders never left in the graveyard by bots, "enchant creature you control" limits, proliferate and Saga lore counters skipping doublers, one "until your next turn" effect per permanent, "gains protection from" grants.

## Sources

- Section list and effective date: https://media.wizards.com/2026/downloads/MagicCompRules%2020261106.txt (linked from https://magic.wizards.com/rules).
- Keyword lists 701 and 702 through the November 2025 rules: https://mtg.wiki/page/Keyword_action and https://mtg.wiki/page/Keywords. The 2026 additions (701.68 to 701.72, 702.190 to 702.196) and the rule texts quoted for league mechanics: https://api.academyruins.com/cr (keywords list and rules 701.71a, 702.190a, 702.193a, 702.194a, 702.195a, 723.1, 723.3). Numbers 701.68 to 701.70, 701.72, 702.191, 702.192 and 702.196 are taken from list order and were not fetched one by one.
- The full rules text could not be downloaded in this environment (only the first 120,000 characters, through rule 121), so subsection letters cited from memory of earlier editions should be checked when scenario tests are written.
