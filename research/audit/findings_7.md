# Findings, batch 7 (saved by the lead from the reviewer's report; paths under /home/user/Project/src/playtest unless said)

## Sylvan Scavenging
- severity: HIGH; confidence: CONFIRMED
- clause: "• Create a 3/3 green Raccoon creature token if you control a creature with power 4 or greater."
- simulator: mode 2 makes the token with no condition: `cond_of`/`gate_of` run only on the ability header; modal resolution and Effect::Tokens never read the trailing "if you control ..."; ai::choose_modes does not check it.
- should: token only if you control a creature with power 4 or greater as the mode resolves.
- where: compile.rs compile_abilities 2955, gate_of 2605; resolve.rs modal picks ~1600-1615, Effect::Tokens ~4037; ai.rs choose_modes 2350.

## Heroic Feast
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever you gain life, choose up to that many target creatures you control. Put a +1/+1 counter on each of them."
- simulator: "that many" is a fixed target count of 3.
- should: at most as many creatures as the life gained in that event.
- where: src/abilities.rs 3434-3458; resolve.rs choose_new ~1183, Effect::PlusCounters 4218.

## Mischievous Pup (bot choice)
- severity: HIGH; confidence: CONFIRMED
- clause: "When this creature enters, return up to one other target permanent you control to its owner's hand."
- simulator: the bot always bounces its own best permanent. (Same as Mirkwood Nurturer, batch 9.)
- should: nothing, or a cheap permanent with an enters ability; never the best one.
- where: resolve.rs Effect::Bounce 3453; human.rs h_targets 1880; ai.rs choose_friends 492.

## Call Damage Control
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Choose up to two. Return those cards from your graveyard to your hand. • Target artifact card. • Target creature card. • Target enchantment card. • Target land card."
- simulator: Regrowth twice, any permanent card: two creature cards can come back.
- should: up to two different modes, one card each (artifact / creature / enchantment / land). The unit test `milled_and_returned_cards_are_the_kind_named` (tests.rs ~5040-5049) asserts the wrong behaviour and needs changing.
- where: src/abilities.rs 2733-2748; resolve.rs Effect::Regrowth 4738-4741, best_permanent_in_graveyard 6140.

## Thunderbolts Conspiracy
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Flash" / "Whenever a Villain you control dies, return it to the battlefield under its owner's control with a finality counter on it. That creature is a Hero in addition to its other types."
- simulator: (1) our database text has no Flash (data/cards.json); (2) "return it" takes the last creature card among the top two of the graveyard, not the Villain that died (a token dying can reanimate another card); (3) the Hero type is not added.
- where: data/cards.json; resolve.rs returned_card 2764-2783, reborn_details 5959-5968.

## Face Yourself
- severity: MEDIUM; confidence: CONFIRMED
- clause: "... create a token that's a copy of that creature, except it has haste and \"At the beginning of the end step, if you don't control a planeswalker, sacrifice this token.\""
- simulator: sacrificed at end step with no planeswalker check; the target player's plain creature tokens are not copied.
- where: resolve.rs token_copies 6202-6218, 6281-6327; mod.rs end step 2721-2733.

## Twinflame Tyrant
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If a source you control would deal damage to an opponent or a permanent an opponent controls, it deals double that damage instead."
- simulator: noncombat damage doubled whoever receives it (your own creatures, yourself); fight/bite damage never doubled; two Tyrants double once.
- where: resolve.rs hurt 2607, hurt_player 2700, doubles_from 274, Effect::Fight 3349-3361.

## Deadly Brew
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If you sacrificed a permanent this way, you may return another permanent card from your graveyard to your hand."
- simulator: the return is unconditional and can return the card just sacrificed.
- where: resolve.rs Effect::Edict 3587-3625, Effect::Regrowth 4713-4745.

## Multiply by Zero
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Target creature has base power and toughness 0/0 until end of turn."
- simulator: -20/-20 (a plain kill).
- should: only base P/T 0/0; counters, anthems, Equipment still apply.
- where: src/abilities.rs 1835-1843.

## Taskmaster, Mercenary Mimic
- severity: MEDIUM; confidence: CONFIRMED
- clause: "At the beginning of your first main phase, until your next turn, Taskmaster becomes a copy of up to one target creature on the battlefield or creature card in a graveyard ..."
- simulator: copy is permanent, keywords accumulate; graveyard creature cards never considered.
- where: resolve.rs Effect::Copy 4921-4994 (~4980).

## Gollum the Abandoned
- severity: LOW; confidence: CONFIRMED
- clause: "{2}, Sacrifice an artifact or creature: Return this card from your graveyard to your hand."
- simulator: only artifacts accepted. (Same sac_fodder fault as Kingpin's Enforcers, batch 11.)
- where: mod.rs sac_fodder 1460-1472; graveyard_activation_cost 2061.

## Plan for All Outcomes
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever you cast your first noncreature spell each turn, empower Jace 1."
- simulator: "once each turn" bit on the permanent, not "your first noncreature spell this turn" (triggers the turn it is cast).
- where: compile.rs 3068-3071; state.rs 3302-3309.

## Troll Negotiations / Felling Blow
- severity: LOW; confidence: CONFIRMED
- clause: "Put two +1/+1 counters on target creature you control. Then it fights target creature an opponent controls." / "... Then that creature deals damage equal to its power ..."
- simulator: counters and fighter are picked separately and can be two different creatures.
- where: resolve.rs Effect::Fight 3287-3312; ai.rs best_fighter 635.

## Uncover the Moon-Letters
- severity: LOW; confidence: CONFIRMED
- clause: "you may draw X cards, where X is the amount of mana spent to cast that spell"
- simulator: X = mana value plus its X, not mana actually spent.
- where: resolve.rs 397-401.

REVIEWED: 71
