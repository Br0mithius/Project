# Findings, batch 8 (saved by the lead from the reviewer's report; paths under /home/user/Project)

## Hexhaven Invigorator
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever this creature is dealt damage, you may search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle."
- simulator: always exactly one land ("up to that many" not read; only "up to two/three/x").
- should: up to as many lands as the damage dealt in that event.
- where: src/playtest/resolve.rs ~4566-4575.

## Lyra, Tolarian Archangel
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{3}{U}{U}: Until end of turn, whenever Lyra deals combat damage to a player, draw two cards."
- simulator: activated ability with condition SourceHitThisTurn that draws two on resolution: before combat it does nothing; after she already hit it draws two at once.
- should: a delayed trigger for the rest of the turn; each later combat-damage hit draws two per activation; activating after damage draws nothing.
- where: src/playtest/compile.rs ~1595-1598; resolve.rs ~1405-1410; state.rs 1504.

## Chandra, Chill of Compliance
- severity: MEDIUM; confidence: CONFIRMED
- clause: "[+1]: Surveil 1. If you put a noncreature, nonland card into your graveyard this way, put that card into your hand."
- simulator: only surveils 1.
- should: a noncreature, nonland card surveilled into the graveyard goes to hand (and the chooser should bin such a card).
- where: src/playtest/resolve.rs ~4011-4033 (`Effect::Scry`).

## Dropkick Bomber
- severity: MEDIUM; confidence: LIKELY
- clause: "{R}: Until end of turn, another target Goblin you control gains flying and \"When this creature deals combat damage, sacrifice it.\""
- simulator: quoted ability stripped; the Goblin just gains flying.
- should: the Goblin is sacrificed when it deals combat damage that turn.
- where: src/abilities.rs ~806-827.

## Blasphemous Edict
- severity: MEDIUM; confidence: CONFIRMED
- clause: "You may pay {B} rather than pay this spell's mana cost if there are thirteen or more creatures on the battlefield."
- simulator: always costs {3}{B}{B}.
- should: castable for {B} with 13+ creatures on the battlefield.
- where: src/playtest/compile.rs (no alternative cost for this wording); mod.rs `cast_plan`.

## Elrond, Moon-Reader
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever you activate an ability of a creature, draw a card. This ability triggers only once each turn."
- simulator: creatures tapped for mana never emit AbilityActivated.
- should: ruling: a creature's mana ability also triggers it.
- where: src/playtest/mod.rs ~1918-1921, ~1666.

## Raft Security Officer
- severity: LOW; confidence: CONFIRMED
- clause: "This ability costs {1} less to activate if it targets a creature with power 3 or less."
- simulator: always 2 mana.
- where: src/playtest/mod.rs `activation_plan` ~1772-1781.

## Moment of Glory
- severity: LOW; confidence: LIKELY
- clause: "If this spell was cast from a graveyard, also put a +1/+1 counter on each other creature you control."
- simulator: the flashback half also hits the target again (two counters).
- where: src/playtest/resolve.rs 1512, ~975-983.

## Teyo, Lightshield Expert
- severity: LOW; confidence: CONFIRMED
- clause: "Put a +1/+1 counter on it if it's a creature. Put a loyalty counter on it if it's a planeswalker."
- simulator: loyalty counter goes on a creature too.
- where: src/playtest/resolve.rs ~5740-5856 (`Effect::OtherCounters`).

## Frozen in Ice
- severity: LOW; confidence: CONFIRMED
- clause: "Enchanted creature loses all abilities and can't become untapped."
- simulator: only the untap step is stopped; untap effects still untap it.
- where: src/playtest/compile.rs 4127-4129; mod.rs ~2655-2661; resolve.rs `Effect::Untap` ~4763.

REVIEWED: 71
