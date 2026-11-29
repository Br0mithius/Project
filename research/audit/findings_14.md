# Findings, batch 14 (saved by the lead from the reviewer's report; paths under /home/user/Project; line numbers approximate, function names are the stable reference)

## An Offer You Can't Refuse
- severity: HIGH; confidence: CONFIRMED
- clause: "Its controller creates two Treasure tokens."
- simulator: Treasures never created (`Effect::Rule("gives an opponent a token")` is in RULES_NOT_PLAYED; the counter is played from the AI counter flow).
- should: the countered spell's controller creates two Treasures (even if the spell can't be countered).
- where: src/abilities.rs ~1935; src/playtest/resolve.rs RULES_NOT_PLAYED ~209, `Effect::CounterSpell => {}`; src/playtest/ai.rs counter flow around `g.h_counter(...)` ~4440-4480.

## Command the Stage
- severity: HIGH; confidence: CONFIRMED
- clause: "At the beginning of each upkeep, if an opponent was dealt noncombat damage last turn, return this card from your graveyard to your hand."
- simulator: compiled as Cond::OpponentLostLifeLastTurn: true for any life loss (combat damage, drain, payments).
- should: only noncombat damage dealt to an opponent last turn. `px.noncombat_damaged_turn` exists in hurt_player but has no "last turn" copy.
- where: src/playtest/compile.rs cond_of ~1877; state.rs Cond::OpponentLostLifeLastTurn ~1474, lose_life ~2284; mod.rs ~2601.

## Rick Jones, Destined Sidekick
- severity: HIGH; confidence: CONFIRMED
- clause: "You may put a Hero or enchantment card from among those cards into your hand."
- simulator: only the mill ("from among those cards" matches neither Dig phrase); whole ability flagged [may] though the mill is mandatory.
- should: mill four, then optionally take one Hero or enchantment card from them.
- where: src/abilities.rs ~1779-1785, ~2233-2238; src/playtest/resolve.rs Effect::Dig mill branch ~5690.

## Seasoned Cryomancer
- severity: MEDIUM; confidence: LIKELY
- clause: "When you discard one or more nonland cards this way, tap up to that many target creatures and put a stun counter on each of them."
- simulator: always exactly one creature, not tied to what was discarded.
- should: at most the number of nonland cards discarded (none if two lands).
- where: src/abilities.rs tap_lock regex ~748, loop ~1075-1094; src/playtest/resolve.rs Effect::Lock.

## Joraga Invocation
- severity: MEDIUM; confidence: CONFIRMED
- clause: "and must be blocked this turn if able."
- simulator: only the +3/+3 (in RULES_NOT_PLAYED).
- should: each creature you control must be blocked by at least one creature if able.
- where: src/playtest/resolve.rs RULES_NOT_PLAYED; src/abilities.rs RULES ~2089; combat.rs / block AI.

## Koth, the Geomancer
- severity: MEDIUM; confidence: LIKELY
- clause: "If that land is a Mountain, add {R}."
- simulator: nothing checks the land; {R} very likely added on every land drop.
- where: src/playtest/compile.rs gate_of / card_gate ~2608-2715; src/abilities.rs add_mana loop ~1561; resolve.rs Effect::AddMana.

## Vision Quest
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Search your library and/or graveyard for an artifact creature card with mana value X or less"
- simulator: library only; always shuffles.
- where: src/playtest/resolve.rs Effect::Tutor ~5381-5400.

## Infinite Coursework
- severity: LOW; confidence: CONFIRMED
- clause: "When this Aura enters, tap enchanted creature. It becomes unprepared."
- simulator: "unprepared" does nothing; the tap is resolved as a targeted lock (targeting, ward, responses) though the card targets nothing on entering.
- where: src/abilities.rs tap_lock loop ~1075; src/playtest/resolve.rs Effect::Lock, choose_new; mod.rs Src::Prepared ~373.

## Massacre Girl, Most Wanted
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever an opponent is dealt noncombat damage, put a +1/+1 counter on Massacre Girl."
- simulator: NoncombatDamage is emitted only when the damaged player is not the source's controller (self-damage by an opponent never triggers).
- where: src/playtest/resolve.rs hurt_player ~2706.

REVIEWED: 71
