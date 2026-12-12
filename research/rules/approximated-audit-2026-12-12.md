# Approximated card abilities: audit of 12 Dec 2026

The coverage report (`examples/sim_coverage`, `src/playtest/coverage.rs`) labelled abilities "approximated" by a blanket default per effect category. This audit checked the 235 abilities in six effect categories (Dig, OtherCounters, Lock, Copy, FreeSpell, Doubler), the statics with no parsed effect that the simulator reads from the text, and "as ~ enters, choose". Each was read against its card text and the Comprehensive Rules (CR effective 6 Nov 2026) and the code that plays it.

## Result

- 181 abilities are played exactly. Each names a test that shows it: 52 new tests in `src/playtest/conformance_tests.rs`, the rest older tests. Four are information or deck-building rules with no effect on the game state.
- 51 stay approximated, each with a specific note in `src/playtest/coverage_audit.rs`. Four are real gaps in cards a deck plays (marked GAP, top of the list). The rest are cards no deck plays: one more real gap (Absorbing Man), a few smaller known differences, and abilities this audit did not test.
- Cards the report calls approximated: 287 before, 139 after. Of those 139, 46 are approximated only for an entry of this audit, 92 hold an `Effect::Rule` label (the main rules thread audits those), and one is Elektra's simplified sneak keyword.
- No game changes: labels and tests only. The fixes below change games and go to the SIM 23 batch.

## Ranked gap list

Ranked by where the card is played: the Thanos 75-card list, then the league decks (S5/S6 table), then the 12-deck peer field.

| # | Card | Where it is played | What differs |
|---|---|---|---|
| 1 | Boughside Wanderers | league: Spencer, Javi, John | GAP: "a permanent card" isn't read as a restriction, so any card of the top four (even an instant or sorcery) can be taken |
| 2 | Secret Invasion | league: Drake, John; peer field: 1 deck | GAP: the exile part is exact, but "becomes a copy" takes only power/toughness, keywords and the creature/artifact type; name, other types and abilities aren't copied (CR 707.2) |
| 3 | Fin Fang Foom | league: Thomas | GAP: the trigger and counters are exact; a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 4 | Nick Fury, Agent of S.H.I.E.L.D. | league: JD | GAP: a Hero, Equipment or Vehicle card goes onto the battlefield, but a double-faced card isn't offered the transform |
| 5 | Absorbing Man | no deck | GAP: becoming a copy of a noncreature permanent copies nothing (he stays a 4/4); "becomes a copy" takes only power/toughness, keywords and the creature/artifact type; name, other types and abilities aren't copied (CR 707.2) |
| 6 | An Unexpected Party | no deck | the creature type isn't fixed as it enters: "of the chosen type" bonuses follow the type most of your creatures share; not checked by a test in this audit |
| 7 | Baron Helmut Zemo | no deck | casting copies of exiled cards is simplified; not checked by a test in this audit |
| 8 | Codie, Ravenous Codex | no deck | a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 9 | Construct a Cosmic Cube | no deck | the plan counter is played like Political Triumph's; this card's draw trigger is not checked by a test in this audit |
| 10 | Cryotheory Adept | no deck | tap and stun are exact, but the graveyard activation is not checked by a test in this audit |
| 11 | Crystal Barricade | no deck | prevents noncombat damage to your other creatures; not checked by a test in this audit |
| 12 | Diamond Mare | no deck | the colour choice is not checked by a test in this audit |
| 13 | Divining Duelist | no deck | modal tap/lock modes are not checked by a test in this audit |
| 14 | Dwarven Mauler | no deck | equip costs {2} less when it targets ~; not checked by a test in this audit |
| 15 | Earth's Mightiest Heroes | no deck | reveal eight, creature cards onto the battlefield (teamwork: any number); not checked by a test in this audit |
| 16 | Echo, Perceptive Prodigy | no deck | copies the last ability of the kind that resolved for its controller, not an ability still on the stack (CR 707.10) |
| 17 | Elven Raft-Steerer | no deck | modal tap/lock modes are not checked by a test in this audit |
| 18 | Enchanted River's Grasp | no deck | taps the creature, but "remove all counters" clears only +1/+1, shield and generic counters, not stun or keyword counters |
| 19 | Faebloom Trick | no deck | the reflexive tap is not checked by a test in this audit |
| 20 | Genesis Wave | no deck | permanent cards with mana value X or less onto the battlefield, the rest to the graveyard; not checked by a test in this audit |
| 21 | Getaway Barrel | no deck | a random creature card of the top thirteen onto the battlefield; not checked by a test in this audit |
| 22 | Giada, Font of Hope | no deck | extra +1/+1 counters for each Angel you already control; not checked by a test in this audit |
| 23 | Giant-Sized Flying Ant | no deck | modal tap/lock modes are not checked by a test in this audit |
| 24 | Grim Reaper, Lethal Legionnaire | no deck | the finality-counter return is not checked by a test in this audit |
| 25 | Grim Repriser | no deck | the finality-counter return is not checked by a test in this audit |
| 26 | Hall of Echoes | no deck | the copy part: a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 27 | Inside Information | no deck | the opponent's top X playable this turn, paid with life; not checked by a test in this audit |
| 28 | Ironheart, Clever Champion | no deck | improvise for noncreature spells; not checked by a test in this audit |
| 29 | Loki Laufeyson | no deck | a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 30 | Moonstone, Harsh Mistress | no deck | the discarded card exiled and playable; not checked by a test in this audit |
| 31 | Necrodominance | no deck | with a "no maximum hand size" effect the larger size wins instead of the later timestamp (CR 402.2, 613.7) |
| 32 | Proctor of Potential | no deck | the finality-counter return is not checked by a test in this audit |
| 33 | Pyromancer's Goggles | no deck | a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 34 | Ravenous Amulet | no deck | soul counters; not checked by a test in this audit |
| 35 | Redcap Gutter-Dweller | no deck | the optional sacrifice and impulse are not checked by a test in this audit |
| 36 | Robot Domination | no deck | the draw/life/plan counter trigger is not checked by a test in this audit |
| 37 | Sanctum Lurker | no deck | planeswalkers at 0 loyalty stay; not checked by a test in this audit |
| 38 | Scientist Supreme of A.I.M. | no deck | copies the last ability of the kind that resolved for its controller, not an ability still on the stack (CR 707.10) |
| 39 | Shang-Chi, Master of Kung Fu | no deck | abilities of creatures as though they had haste; not checked by a test in this audit |
| 40 | Shuri, Wakandan Inventor | no deck | "becomes a copy" takes only power/toughness, keywords and the creature/artifact type; name, other types and abilities aren't copied (CR 707.2) |
| 41 | Snowslope Hunter | no deck | the impulse after a sacrifice is not checked by a test in this audit |
| 42 | Starlight Snare | no deck | taps the enchanted creature (same code as Frozen in Ice); not checked by a test in this audit |
| 43 | Starlight Snare | no deck | the enchanted creature doesn't untap (same flag as Enchanted River's Grasp); not checked by a test in this audit |
| 44 | Taskmaster, Mercenary Mimic | no deck | "becomes a copy" takes only power/toughness, keywords and the creature/artifact type; name, other types and abilities aren't copied (CR 707.2) |
| 45 | Teach by Example | no deck | a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 46 | The Great Goblin | no deck | the impulse on a death is not checked by a test in this audit |
| 47 | Thousand-Year Storm | no deck | a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |
| 48 | Through the Forest Gate | no deck | land cards of the top twenty onto the battlefield tapped, then shuffle; not checked by a test in this audit |
| 49 | Uldaros Theorix | no deck | casting copies of graveyard cards is simplified; not checked by a test in this audit |
| 50 | Warrior's Blades | no deck | equip {1} less per +1/+1 counter on the target; not checked by a test in this audit |
| 51 | Way of the Cryomancer | no deck | a spell copy keeps no X or kicker choice (CR 707.10) and resolves like a trigger, not as a spell on the stack |

## Fixes for the SIM 23 batch

1. **Boughside Wanderers** (Spencer, Javi, John): "you may reveal a permanent card from among them" reads no restriction, so the bot can take an instant or sorcery. Fix: in the generic Dig path of `resolve.rs`, a "permanent card" reveal excludes instants and sorceries (patch `/mnt/project-files/design/audit_boughside_permanent.patch`, with a test that fails on main).
2. **Spell copies** (Fin Fang Foom in Thomas's deck; Codie, Loki, Pyromancer's Goggles, Teach by Example, Thousand-Year Storm, Way of the Cryomancer, Hall of Echoes): `copy_spell` keeps no X or kicker and resolves the copy as a pending trigger. CR 707.10 copies those choices; the copy should be a spell on the stack.
3. **"Becomes a copy"** (Secret Invasion in Drake's and John's decks; Absorbing Man, Taskmaster, Shuri): only power/toughness, keywords and the creature/artifact type are copied. CR 707.2 copies name, mana cost, colour, all types and abilities. Absorbing Man copying a noncreature permanent changes nothing at all.
4. **Nick Fury, Agent of S.H.I.E.L.D.** (JD): a double-faced Hero put onto the battlefield isn't offered the transform.
5. Smaller: Enchanted River's Grasp's "remove all counters" leaves stun and keyword counters; Necrodominance's hand size of five against a "no maximum hand size" effect takes the larger, not the later timestamp; An Unexpected Party's chosen type isn't fixed as it enters; Echo and Scientist Supreme copy the last resolved ability rather than one on the stack.

## Second pass (12 Dec): untested entries checked

The first pass left 51 abilities approximated, many of them only because no test checked them. A test now checks 26 of those against the card text, and 25 of them are relabelled exact, each naming its test in `conformance_tests.rs`:

Crystal Barricade, Diamond Mare, Divining Duelist, Giant-Sized Flying Ant, Elven Raft-Steerer, Dwarven Mauler, Warrior's Blades, Earth's Mightiest Heroes, Faebloom Trick, Genesis Wave, Getaway Barrel, Giada, Grim Repriser, Proctor of Potential, Moonstone, Ravenous Amulet, Redcap Gutter-Dweller, Robot Domination, Sanctum Lurker, Shang-Chi, Starlight Snare (both abilities), The Great Goblin, Through the Forest Gate and Construct a Cosmic Cube (the second-draw trigger).

The tests found two new gaps. Both now carry GAP notes, and their fixes go to the SIM 24 batch:

- **Snowslope Hunter** (and M.O.D.O.K., Rescue Girl, Wishclaw Talisman, Scientist Supreme): "Activate only during your turn" isn't enforced for abilities of permanents. "Only as a sorcery" is checked only for graveyard and hand activations.
- **Ironheart, Clever Champion**: improvise taps only noncreature artifacts. CR 702.126a allows any untapped artifact, so Ironheart herself should count.

Cryotheory Adept's graveyard activation holds on the opponent's turn, but its "only as a sorcery" doesn't also require a main phase and an empty stack (the reviewer's find), so it stays approximated with a GAP note. Inside Information is still approximated: the exile and play part is checked, but paying life instead of mana isn't. An Unexpected Party is exact now that the SIM 23 batch is on main (with no creature out, it names its deck's most common type). Enchanted River's Grasp clears stun counters since SIM 23; keyword and finality counters wait for SIM 24.

After this pass, and with SIM 23 on main (the copy fixes, Boughside Wanderers and Nick Fury are relabelled there), the copy-spell cards (Fin Fang Foom, Codie, Loki, Goggles, Teach by Example, Thousand-Year Storm, Way of the Cryomancer, Hall of Echoes) stay approximated only because a copy goes on the stack as an ability, not a spell. Still open: Baron Helmut Zemo and Uldaros Theorix (copies cast from exile or the graveyard), Grim Reaper, Inside Information's life payment, Necrodominance's timestamp order, and Echo and Scientist Supreme (copying an ability on the stack).

## Builder note

Hare Apparent's "a deck can have any number of cards named ~" has no effect in a game, but the deck checker still treats it as singleton.

## How to check

- `cargo test --profile ci --lib conformance_tests coverage_audit` runs the new tests and checks that every audit entry names a real ability and an existing test.
- `cargo run --example sim_coverage -- data --tsv out.tsv` shows the new notes (prefixed "audited:").
