# Findings, batch 3 (saved by the lead from the reviewer's report)

## Draconic Visitor
- severity: HIGH; confidence: CONFIRMED
- clause: "If one or more artifact tokens would be created under your control, that many 5/5 red Dragon creature tokens with flying are created instead."
- simulator: read as a generic token doubler (`Effect::Doubler("tokens")`): every token its controller creates is doubled; no artifact token becomes a Dragon.
- should: only artifact tokens are affected; each replaced one-for-one by a 5/5 red flying Dragon. Nonartifact tokens are created normally, not doubled.
- where: src/abilities.rs ~2153 (`body.contains("tokens would be created")`); `Game::doubles` resolve.rs:271, callers 2267, 3614, 3670, 5536.

## Bard, King of Dale
- severity: HIGH; confidence: CONFIRMED
- clause: "If you would draw a card except the first one you draw in each of your draw steps, draw two cards instead."
- simulator: nothing; `Game::draw` has no replacement. Only the token doubling half works.
- should: every draw by Bard's controller other than the first draw of their own draw step becomes two (cumulative with a second Bard).
- where: state.rs `Game::draw` (~1956); abilities.rs:1750.

## Hex Magic
- severity: HIGH; confidence: LIKELY
- clause: "Exile all the cards from your hand, then draw that many cards. Until the end of your next turn, you may play cards exiled this way."
- simulator: hand not exiled; draws a flat 3; whole spell flagged [may].
- should: exile the hand, draw exactly as many as were exiled (0 if empty); exiled cards playable until end of your next turn.
- where: abilities.rs:51; resolve.rs `x_value` 291-453, `Effect::Draw` 3341; `impulse_of` resolve.rs:6403.

## Desert Were-Worm
- severity: HIGH; confidence: CONFIRMED
- clause: "untap all attacking creatures. After this phase, there is an additional combat phase."
- simulator: `Effect::Untap` ignores `mass`: untaps at most one creature.
- should: every attacking creature untaps.
- where: resolve.rs:4264-4318 (`Effect::Untap` final else branch); abilities.rs:1602-1616.

## Desert Were-Worm (trigger bookkeeping)
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever you attack with creatures with total power 12 or greater for the first time each turn"
- simulator: once-per-turn bit is set when the attack event is seen, before the power condition is checked, so a smaller attack uses up the turn's trigger.
- should: the first attack with total power 12+ triggers it.
- where: state.rs `emit_inner` 2782, 2886-2888; `Cond::AttackingPower` state.rs:1313.

## Thorin Oakenshield / Óin the Brave (Storied)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Storied (If you control three or more artifacts, legendaries, and/or Sagas, you have an enduring story for the rest of the game.)"
- simulator: every player gets `enduring_story = true` the moment they control three such permanents, whether or not they control a permanent with storied then.
- should: ruling 2026-06-29: without a storied permanent you don't get an enduring story; check only while the player controls a storied permanent.
- where: state.rs 1155-1166.

## Crowd of True Believers
- severity: MEDIUM; confidence: LIKELY
- clause: "{T}: Target creature you control that's attacking alone gets +1/+0 until end of turn. You gain 1 life."
- simulator: resolves with no target and still gains the life (plays as "{T}: gain 1 life"); "alone" not in the target restriction.
- should: can only be activated with a legal target (a creature you control that is the only attacker).
- where: resolve.rs resolution loop ~1545; restrict.rs ~696; compile.rs:1541.

## S.H.I.E.L.D. Spy Kit
- severity: LOW; confidence: LIKELY
- clause: "Whenever equipped creature attacks alone, untap it and scry 1."
- simulator: untaps the controller's most valuable tapped creature, not necessarily the equipped one.
- should: untap exactly the equipped creature.
- where: abilities.rs:1617; resolve.rs:4297-4308, `candidates` 820-828.

## Panther Pounce
- severity: LOW; confidence: LIKELY
- clause: "Target creature gets +1/+0 and gains flying until end of turn. Untap it."
- simulator: "untap it" becomes Untap(creature you control) with no link to the pumped target: untaps the caster's best tapped creature.
- should: untap the same creature that was targeted.
- where: abilities.rs:1617-1618; resolve.rs:4297-4308.

## Fake Your Own Death
- severity: LOW; confidence: CONFIRMED
- clause: "When this creature dies, return it to the battlefield tapped under its owner's control and you create a Treasure token."
- simulator: when the creature is a token nothing happens at all.
- should: ruling 2022-04-29: the token doesn't return but its controller still creates a Treasure.
- where: state.rs 2222-2245.

## Theorist's Proxy
- severity: LOW; confidence: CONFIRMED
- clause: "{U}, Sacrifice this creature: The next spell you cast this turn can't be countered."
- simulator: no effects read.
- should: the next spell that player casts this turn can't be countered.
- where: no handler; compile.rs:184 and 3922 have the static forms.

## Super Intelligence
- severity: LOW; confidence: LIKELY
- clause: "At the beginning of the upkeep of enchanted creature's controller, that player draws a card."
- simulator: fires on the Aura controller's upkeep and the Aura's controller draws.
- should: fires on the upkeep of the enchanted creature's controller, and that player draws.
- where: compile.rs phase-trigger parsing; resolve.rs `Effect::Draw` 3341-3410.

REVIEWED: 71
