# Findings, batch 6 (saved by the lead from the reviewer's report; paths under /home/user/Project/src/playtest unless said)

## Loki, God of Mischief
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever a player or permanent becomes the target of an ability you control, draw a card."
- simulator: `Event(Targeted, Filter { yours: None })` fires when ANY permanent is targeted by ANY player's spell or ability; "of an ability" (not a spell) and "you control" dropped; players becoming targets never send the event.
- should: only an ability (activated or triggered, not a spell) controlled by Loki's controller targeting a player or permanent.
- where: state.rs emit_inner ~3186-3222; resolve.rs choose ~1171, 1224, 1242; emit_targeted 6375.

## The Wondrous Wasp
- severity: HIGH; confidence: CONFIRMED
- clause: "tap up to one target creature. It loses all abilities for as long as The Wondrous Wasp remains on the battlefield."
- simulator: target "can't attack or block", not tapped, keeps abilities, lock permanent (`lock_effect` never cleared).
- should: tap once; it loses abilities while the Wasp is on the battlefield; attacks/blocks/untaps normally; ends when the Wasp leaves.
- where: src/abilities.rs lasting_lock 1988; resolve.rs Effect::Lock 3504-3535; state.rs 991.

## Valkyrie's Call
- severity: HIGH; confidence: LIKELY
- clause: "It has flying and is an Angel in addition to its other types." (with "non-Angel creature you control dies")
- simulator: counter and flying applied but no Angel type, so the returned creature is still non-Angel and is returned again on every death: every nontoken creature of its controller becomes unkillable.
- should: the returned creature is an Angel; the Call does not trigger for it again.
- where: resolve.rs reborn_details 5932-5972; 5823.

## Imprisoned in the Moon (bot choice)
- severity: HIGH; confidence: CONFIRMED
- clause: "Enchant creature, land, or planeswalker / Enchanted permanent is a colorless land ... and loses all other card types and abilities."
- simulator: the bot puts it on its OWN best creature: `harmful_aura` requires the line to start with "enchanted creature"; this starts with "enchanted permanent".
- should: on an opponent's best creature (or planeswalker or land).
- where: compile.rs 3880-3891; ai.rs aura_target 854-905; resolve.rs 2266-2268.

## Imprisoned in the Moon (abilities and type)
- severity: MEDIUM; confidence: CONFIRMED
- simulator: only "can't attack or block"; keeps abilities, still a creature, does not tap for {C}.
- should: no abilities, not a creature, a land that taps for {C}.
- where: src/abilities.rs 1826-1835; compile.rs 3649, 4124-4126.

## Identity Echo (bot choice)
- severity: HIGH; confidence: CONFIRMED
- clause: "{3}{R}: Exile target creature or planeswalker you control. Reveal cards from the top of your library until you reveal a creature or planeswalker card. Put that card onto the battlefield"
- simulator: the bot exiles its BEST creature to get a random one.
- should: exile its least valuable creature or token, or not activate when what it gives up is worth more than the expected hit.
- where: resolve.rs Effect::Exile 2903-2904 (harmful = false -> choose_friends, ai.rs 492).

## M.O.D.O.K. (bot choice)
- severity: HIGH; confidence: LIKELY
- clause: "Mental Organism — Pay 3 life: M.O.D.O.K. connives. Activate only during your turn."
- simulator: the bot prices the life payment at a flat 0.5; gates are only "life > 3" and 3 free activations a turn: pays 9 life every turn and kills itself.
- should: weigh the payment against the life total (e.g. the existing life_cost(life, after, danger)).
- where: ai.rs ~3470; mod.rs 1707, 1720-1725.

## Bilbo, Thief in the Night
- severity: HIGH; confidence: CONFIRMED
- clause: "Spells you cast from anywhere other than your hand cost {1} less to cast."
- simulator: every spell its controller casts costs {1} less, hand included.
- should: only spells cast from graveyard, exile, library, command zone etc.
- where: compile.rs spell_cost_change 3895-3929; mod.rs cast cost 649-678.

## Bilbo, Thief in the Night (attack trigger)
- severity: LOW; confidence: CONFIRMED
- clause: "you may cast an artifact, instant, or sorcery spell from your graveyard"
- simulator: only instants and sorceries are chosen, never artifacts.
- where: ai.rs recast_choice 1254-1264; resolve.rs Effect::Recast 5876-5888.

## Solitary Cell (bot choice)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{1}, {T}, Discard a legendary card: Draw a card."
- simulator: the bot prices the activation by its worst card of any kind but the cost discards a LEGENDARY card: throws away legendary cards for a random draw every turn.
- should: price with the card the cost will really discard (discard_for_cost).
- where: ai.rs ~3453-3458; mod.rs discard_for_cost 2252-2277, 1970-1977.

## Quilled Greatwurm
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever a creature you control deals combat damage during your turn, put that many +1/+1 counters on it."
- simulator: always three counters ("that many" falls back to 3); event only sent for combat damage to a PLAYER.
- should: counters equal to the combat damage dealt, for any combat damage, on your turn.
- where: resolve.rs x_value 330-490; combat.rs 734-791, ~690-725.

## Quilled Greatwurm (graveyard cast)
- severity: LOW; confidence: LIKELY
- clause: "You may cast this card from your graveyard by removing six counters from among creatures you control in addition to paying its other costs."
- simulator: never cast from the graveyard. (May need a subsystem: NOT FIXED is acceptable.)

## Soul-Shackled Zombie
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If at least one creature card was exiled this way, each opponent loses 2 life and you gain 2 life."
- simulator: drains unconditionally.
- should: only if at least one exiled card is a creature card.
- where: resolve.rs apply_rule "exiles a graveyard card" 6953-6990.

## Evil's Thrall
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If you control a Villain with greater mana value than that creature, gain control of that creature until the end of your next turn instead."
- simulator: always until end of turn; the Villain clause is not read.
- where: resolve.rs Effect::GainControl 4858-4920.

## Chandra, Flameshaper
- severity: MEDIUM; confidence: CONFIRMED
- clause: "[-4]: Chandra deals 8 damage divided as you choose among any number of target creatures and/or planeswalkers."
- simulator: all 8 to one target.
- where: resolve.rs Effect::Damage 3120-3130.

## Soul-Guide Lantern
- severity: LOW; confidence: CONFIRMED
- clause: "{T}, Sacrifice this artifact: Exile each opponent's graveyard."
- simulator: only one opponent's graveyard.
- where: resolve.rs apply_rule "exiles a graveyard" 6953-6975.

## Cat Collector
- severity: LOW; confidence: LIKELY
- clause: "Whenever you gain life for the first time during each of your turns, create a 1/1 white Cat creature token."
- simulator: first life gain the Collector sees on your turn makes a Cat even if you already gained life earlier that turn.
- where: state.rs emit_inner once-per-turn handling ~3165, ~3305.

REVIEWED: 71
