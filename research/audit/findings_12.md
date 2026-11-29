# Findings, batch 12 (saved by the lead from the reviewer's report; paths under /home/user/Project/src/playtest unless said; line numbers approximate, function names are the stable reference)

## Niv-Mizzet, Visionary
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever a source you control deals noncombat damage to an opponent, you draw that many cards."
- simulator: always draws 3 ("that many" -> default; the trigger carries no damage amount, Pending.x None).
- should: draw exactly the damage dealt in that event.
- where: src/abilities.rs number() ~51; resolve.rs hurt_player ~2692, x_value ~330; state.rs emit_inner.

## Zul Ashur, Lich Lord
- severity: HIGH; confidence: CONFIRMED
- clause: "{T}: You may cast target Zombie creature card from your graveyard this turn."
- simulator: Effect::Recast picks the best instant or sorcery (never a Zombie creature card); permission never cleared at end of turn.
- where: resolve.rs Effect::Recast ~5920; ai.rs recast_choice; src/abilities.rs ~2262; mod.rs `recast` list.

## Ordeal of Nylea
- severity: HIGH; confidence: CONFIRMED (missing sacrifice), LIKELY (land trigger)
- clause: "Then if it has three or more +1/+1 counters on it, sacrifice Ordeal of Nylea." / "When you sacrifice Ordeal of Nylea, search your library for up to two basic land cards, put them onto the battlefield tapped, then shuffle."
- simulator: only adds the counter, forever; never sacrificed; and `sacrifice()` removes the permanent before emitting Ev::Sacrifice so its own "when you sacrifice ~" trigger probably cannot fire.
- where: src/abilities.rs ~1735-1742 (`!s.contains("then if")`), ~2960-3010; state.rs sacrifice ~2592, emit_inner.

## Inspired Tethermage
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever you put one or more loyalty counters on a planeswalker, put a +1/+1 counter on this creature."
- simulator: listens for Ev::Counters with a planeswalker filter; loyalty changes (empower, loyalty activation, "put a loyalty counter") emit no event, so it never fires for loyalty and would fire for other counters on a planeswalker.
- where: resolve.rs Effect::Empower ~5050-5100, Effect::OtherCounters ~5887, add_counters / add_other_counters ~2013-2114; mod.rs loyalty activation ~2003.

## Thranduil's Decree
- severity: HIGH; confidence: LIKELY
- clause: "If a permanent spell is countered this way, exile it instead of putting it into its owner's graveyard. You may cast that card without paying its mana cost for as long as it remains exiled."
- simulator: after the counter, the generic Effect::FreeSpell casts the best nonland card (MV <= 4) from the Decree player's OWN hand for free, even when the countered spell was an instant; the countered card is not exiled.
- should: only a countered permanent spell is exiled and only that card may be cast free; no free spell from hand.
- where: ai.rs respond_to_spell ~4491-4515, free_spell_choice; resolve.rs Effect::FreeSpell ~5457-5492.

## Bilbo's Gambit
- severity: HIGH; confidence: LIKELY
- clause: "Return target spell to its owner's hand. If the gift was promised, players can't cast spells this turn."
- simulator: whole spell gated on the gift; nothing returns a spell on the stack to hand: the card does nothing.
- where: compile.rs Cond::Gift; ai.rs respond_to_spell / is_counter; src/abilities.rs ~2422.

## Master of Barbs
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever one or more opponents are dealt noncombat damage, creatures you control get +1/+0 until end of turn."
- simulator: triggers once per damaged opponent.
- should: once per damage event.
- where: resolve.rs hurt_player ~2706-2710; Effect::Damage "each opponent" loop ~3098-3112.

## Gollum, Riddle Master
- severity: MEDIUM; confidence: CONFIRMED
- clause: "As Gollum enters, choose odd or even." / "Whenever an opponent casts a spell with mana value of the chosen quality, ..."
- simulator: no choice; coin flip per spell (Cond::Chance(0.5)).
- should: fire exactly when the spell's mana value parity matches a choice made on entering.
- where: compile.rs ~1651.

## Speedball, New Warrior
- severity: MEDIUM; confidence: LIKELY
- clause: "You may choose new targets for that spell."
- simulator: only the pump. NOT FIXED acceptable if retargeting needs a subsystem.
- where: resolve.rs ~1493; compile.rs ~2147-2152.

## Ferocity of the Hunt
- severity: MEDIUM; confidence: CONFIRMED
- clause: "When enchanted creature dies, return that card to the battlefield tapped under its owner's control."
- simulator: `returned_card` takes the last creature card among the top two of the Aura controller's graveyard, not the card that died. (Same fault as Thunderbolts Conspiracy, batch 7.)
- where: resolve.rs returned_card ~2741-2795; Effect::Reanimate.

## Finale of Revelation
- severity: MEDIUM; confidence: LIKELY
- clause: "If X is 10 or more, instead shuffle your graveyard into your library, draw X cards, untap up to five lands, and you have no maximum hand size for the rest of the game. / Exile Finale of Revelation."
- simulator: the X >= 10 branch only draws; the spell card goes to the graveyard, not exile.
- where: src/abilities.rs body_effects ~2277; resolve.rs apply_rule "reshuffles the graveyard" / "exiles itself".

## Way of the Wildspeaker
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Planeswalkers you control have \"[-4]: Create a 4/4 green Beast creature token with trample.\""
- simulator: granted loyalty ability not played (same gap as Kiora, Avatar of Burgeoning Echoes). NOT FIXED acceptable.

## Teyo, Diamondblade Mage
- severity: LOW; confidence: CONFIRMED
- clause: "Put a +1/+1 counter on it if it's a creature. Put a loyalty counter on it if it's a planeswalker."
- simulator: both counters regardless of type. (Same as Teyo, Lightshield Expert, batch 8.)
- where: resolve.rs Effect::OtherCounters ~5887.

## Stone by Sunlight
- severity: LOW; confidence: LIKELY
- clause: "Until end of turn, target creature becomes an artifact in addition to its other types and gains indestructible."
- simulator: only indestructible.
- where: resolve.rs ~7664.

## Jace's Machinations
- severity: LOW; confidence: CONFIRMED
- clause: "... you may activate loyalty abilities of Jace planeswalkers you control on any player's turn any time you could cast an instant."
- simulator: in RULES_NOT_PLAYED. NOT FIXED acceptable.

## Last Light of Durin's Day
- severity: LOW; confidence: LIKELY
- clause: "search your hand and/or library for a Dragon card and put it onto the battlefield"
- simulator: library only.
- where: resolve.rs Effect::Tutor ~5382; ai.rs tutor_candidates.

## Blazing Crescendo
- severity: LOW; confidence: UNSURE
- clause: "Exile the top card of your library. Until the end of your next turn, you may play that card."
- simulator: the exile is a separate optional ability.
- should: the exile is mandatory; no exile if the target creature is illegal on resolution.

## Bushwhack (bot choice)
- severity: LOW; confidence: CONFIRMED
- clause: "Target creature you control fights target creature you don't control."
- simulator: victim is the most valuable enemy creature with no check of the outcome (6/6 into 6/6, both die).
- should: prefer a fight your creature wins and survives.
- where: resolve.rs Effect::Fight ~3293-3372; ai.rs best_fighter_except.

REVIEWED: 71
