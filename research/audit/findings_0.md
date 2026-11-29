# Findings, batch 0 (saved by the lead from the reviewer's report)

## Drakuseth, Maw of Flames
- severity: HIGH; confidence: CONFIRMED
- clause: "it deals 4 damage to any target and 3 damage to each of up to two other targets"
- simulator: 4 to one target and 3 to only ONE further target. The second Damage effect has count = 2 but the any-target branch of Effect::Damage calls h_damage_target once and ignores the count. "Other" is not enforced against the first target (a creature that survived the 4 can be picked again).
- should: 4 to one target plus 3 to each of up to two different other targets (three distinct targets).
- where: resolve.rs Effect::Damage (~2824-3005, branch `to.kind == Kind::AnyTarget`); ai.rs damage_target (520); abilities.rs ~909-1021.

## Garruk, Curse Breaker
- severity: MEDIUM; confidence: CONFIRMED
- clause: "[-4]: Until your next turn, whenever one or more creatures attack one of your opponents, those creatures get +2/+2 and gain trample until end of turn."
- simulator: stored as `players[me].attack_bonus`, applied only to that player's own attackers whatever they attack.
- should: any creatures (anyone's) attacking one of Garruk's controller's opponents get it; not creatures attacking a planeswalker.
- where: resolve.rs "attacks change until your next turn" (~5949-5970); combat.rs ~264-280.

## Heraldic Banner
- severity: MEDIUM; confidence: CONFIRMED
- clause: "As Heraldic Banner enters, choose a color." / "{T}: Add one mana of the chosen color."
- simulator: taps for any of the five colours; the +1/+0 colour is recomputed on the fly (`chosen_color(p)`).
- should: one colour chosen as it enters, for both the mana and the +1/+0.
- where: compile.rs ~3648-3654; targets.rs `chosen_color` (89).

## Fin Fang Foom
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever you cast an instant or sorcery spell that targets an artifact or land"
- simulator: the filter is compared with a fixed per-card mask (`card.spell_targets`), not with what the spell actually targets when cast. Affects every "that targets ..." trigger.
- should: trigger exactly when at least one chosen target is an artifact or land.
- where: compile.rs `spell_targets` (290-345), filter (~2153-2176); state.rs 2866-2868 and 3012 (`casting_targets = card.spell_targets`).

## The Theorist, Jace Beleren
- severity: LOW; confidence: CONFIRMED
- clause: "At the beginning of each opponent's draw step, you draw a card."
- simulator: fires at the opponent's upkeep.
- should: in the draw step, after their normal draw; not when the draw step is skipped.
- where: compile.rs ~2010-2018.

REVIEWED: 71
