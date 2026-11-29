# Findings, batch 9 (saved by the lead from the reviewer's report; paths under /home/user/Project)

## Jennifer Walters (back face: The Sensational She-Hulk) - trigger
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever a creature you control is dealt damage, you may have The Sensational She-Hulk deal that much damage to any target. Do this only once each turn."
- simulator: `Event(Damaged, Filter { yours: None ... })`: "a creature you control" dropped; fires when ANY creature is dealt damage.
- should: only a creature controlled by She-Hulk's controller.
- where: src/playtest/compile.rs:2103 (`Event::Damaged => (Ev::Damaged, "~")`); state.rs emit_inner ~3186-3204; emitted from state.rs:2621 and combat.rs:729.

## Jennifer Walters (back face) - amount
- severity: MEDIUM; confidence: CONFIRMED
- clause: "... deal that much damage to any target"
- simulator: always 3 ("that much" falls to default).
- should: the damage dealt to the creature.
- where: src/abilities.rs:931; src/playtest/resolve.rs x_value 330-492.

## Icy Reception
- severity: HIGH; confidence: CONFIRMED
- clause: "Counter target creature or legendary spell unless its controller pays {3}."
- simulator: counters any spell (ai::respond_to_spell recognises only "noncreature spell", "creature spell", "instant or sorcery spell", colours).
- should: only a creature spell or a legendary spell.
- where: src/playtest/ai.rs respond_to_spell 4343-4379.

## Inspiring Call
- severity: HIGH; confidence: CONFIRMED
- clause: "Draw a card for each creature you control with a +1/+1 counter on it."
- simulator: draws 0: count_of matches `p.contains("counter on it")` first and counts counters on the source (an instant).
- should: one card per creature you control with a +1/+1 counter.
- where: src/playtest/resolve.rs count_of line 648; x_value ~453; with_counter branch 782.

## Mirkwood Nurturer (bot choice)
- severity: HIGH; confidence: CONFIRMED
- clause: "When this creature enters, return up to one other target permanent you control to its owner's hand. If you do, put a +1/+1 counter on this creature."
- simulator: the bot returns its own best permanent for one +1/+1 counter.
- should: "up to one": nothing, or a cheap permanent worth replaying; never the most valuable.
- where: src/playtest/resolve.rs Effect::Bounce 3453-3470; human.rs h_targets 1880; ai.rs choose_friends 492.

## Rewrite History
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever one or more creatures you control become tapped, draw a card, then discard a card and put a plan counter on this enchantment."
- simulator: read as "whenever you attack" (also with all-vigilance attackers; never for other taps).
- should: whenever one or more of your creatures become tapped for any reason, once per batch. `Ev::Tapped` exists.
- where: src/abilities.rs:3218-3220; src/playtest/compile.rs:2112-2118.

## Wonder Man, Hollywood Hero
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Each power-up ability of permanents you control can be activated an additional time."
- simulator: not played (`Perm::powered` is one boolean).
- where: src/playtest/mod.rs:1784-1787, 1926, 1998; src/abilities.rs:2428.

## Thranduil, the Elvenking
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Thranduil has all activated abilities of all Elf cards in your graveyard."
- simulator: in RULES_NOT_PLAYED. (May need a subsystem: NOT FIXED acceptable.)
- where: src/abilities.rs:2061-2063; src/playtest/resolve.rs:196-199.

## Kiora of Salt and Sand - trigger
- severity: MEDIUM; confidence: LIKELY
- clause: "Whenever you attack, if you've activated a loyalty ability this turn, untap target attacking creature. It can't be blocked this turn."
- simulator: "It" read as Kiora herself; the untapped target gets nothing.
- should: the same target attacking creature can't be blocked.
- where: src/abilities.rs:1846-1877; src/playtest/resolve.rs Effect::Grant 4328.

## Kiora of Salt and Sand - static
- severity: LOW; confidence: CONFIRMED
- clause: "Planeswalkers you control have \"[−8]: Create an 8/8 blue Leviathan creature token with hexproof.\""
- simulator: not played (granted quoted loyalty abilities). NOT FIXED acceptable.

## Thirst for Knowledge
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Then discard two cards unless you discard an artifact card."
- simulator: always discards two.
- should: with an artifact card in hand, may discard just that one.
- where: src/playtest/resolve.rs:3645-3662.

## Medic's Kitesail
- severity: MEDIUM; confidence: LIKELY
- clause: "Equipped creature ... has flying and \"Whenever this creature attacks, you gain 1 life.\""
- simulator: only +1/+0 and flying; quoted granted trigger stripped. (Same mechanism as Hunter's Axe in batch 11.)
- where: src/abilities.rs:806-826; src/playtest/compile.rs:3160-3198.

## Guerrilla Gorilla
- severity: LOW; confidence: LIKELY
- clause: "Destroy target noncreature artifact or noncreature enchantment."
- simulator: enchantments are not legal targets (Kind::Artifact).
- where: src/abilities.rs:164-165; src/playtest/resolve.rs:828-843, 941-956.

## Super-Soldier Serum
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever enchanted creature attacks or blocks, attach any number of target Equipment you control to it."
- simulator: only on attack.
- where: src/abilities.rs:3190-3192; src/playtest/compile.rs:2028-2034.

## Ajani, Caller of the Pride
- severity: LOW; confidence: CONFIRMED
- clause: "[−8]: Create X 2/2 white Cat creature tokens, where X is your life total."
- simulator: capped at 20 tokens.
- where: src/playtest/resolve.rs:4079 (also 4059, 2435).

## Tomik, Orzhov Lawmage
- severity: LOW; confidence: CONFIRMED
- clause: "Planeswalkers you control have \"No more than one creature can attack this planeswalker each combat.\""
- simulator: in RULES_NOT_PLAYED.
- where: src/abilities.rs:2066-2067; src/playtest/resolve.rs:216-219.

## Wilt-Leaf Liege
- severity: LOW; confidence: CONFIRMED
- clause: "If a spell or ability an opponent controls causes you to discard this card, put it onto the battlefield instead of putting it into your graveyard."
- simulator: in RULES_NOT_PLAYED.
- where: src/playtest/resolve.rs:204-207.

## Adaptive Automaton
- severity: LOW; confidence: CONFIRMED
- clause: "This creature is the chosen type in addition to its other types."
- simulator: the card itself keeps only its own types.
- where: src/playtest/resolve.rs:177-181.

REVIEWED: 71
