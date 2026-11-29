# Findings, batch 10 (saved by the lead from the reviewer's report; paths under /home/user/Project/src/playtest unless said; line numbers approximate)

## Roads Go Ever, Ever On
- severity: HIGH; confidence: CONFIRMED (I-III), LIKELY (IV)
- clause: "I — Search your library for up to two basic Plains cards, exile them, then shuffle. You gain 2 life." / "II, III — Put a card exiled with this Saga into its owner's hand." / "IV — Whenever you attack this turn, target creature you control gets +1/+1 until end of turn for each Plains you control."
- simulator: I exiles any two basics and never links them to the Saga; II and III return nothing (lands stay exiled for good); IV does nothing.
- should: I fetches only basic Plains, remembered as exiled with the Saga; II and III each return one; IV sets up the attack trigger.
- where: resolve.rs Effect::FetchLand "elsewhere" branch ~4544-4564 (no `exiled_with.push`); "returns an exiled card" ~6473-6492 (clears the whole list after one card).

## Duress
- severity: HIGH; confidence: CONFIRMED
- clause: "You choose a noncreature, nonland card from it."
- simulator: takes the best nonland card, creatures included.
- where: resolve.rs reveal_and_take ~2456; ai.rs best_card_in_hand ~991.

## The Ruinous Wrecking Crew
- severity: HIGH; confidence: CONFIRMED
- clause: "When The Ruinous Wrecking Crew enters, choose up to X —"
- simulator: exactly one mode whatever X is.
- should: up to X different modes.
- where: ai.rs choose_modes ~2350-2396; human.rs h_modes ~2174; resolve.rs ~1537.

## Namor the Sub-Mariner
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever you cast a noncreature spell with one or more blue mana symbols in its mana cost, create that many 1/1 blue Merfolk creature tokens."
- simulator: always three Merfolk ("that many" -> default 3); trigger filter is "colour blue", not blue symbols in the cost.
- should: one token per blue mana symbol in the cast spell's cost.
- where: src/abilities.rs ~51; resolve.rs x_value ~330-490; Effect::Tokens ~4049.

## Scientist Supreme of A.I.M.
- severity: HIGH; confidence: CONFIRMED
- clause: "Copy target activated or triggered ability you control from an artifact source."
- simulator: re-runs the last ability resolved from a CREATURE source (the Echo code), no artifact check.
- should: an ability whose source is an artifact.
- where: resolve.rs Effect::Copy ~5011-5019; ~1728-1741.

## Tam, the Possibility
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Proliferate X times, where X is the number of planeswalker types among planeswalkers you control."
- simulator: proliferates exactly once.
- where: resolve.rs Effect::Proliferate ~5194-5223.

## Crystal Barricade
- severity: MEDIUM; confidence: CONFIRMED
- clause: "You have hexproof."
- simulator: no player hexproof exists. (Same gap as Captain America, Super-Soldier; a small player-hexproof flag checked where opponents are chosen as targets would fix both.)
- where: src/abilities.rs ~1892; state.rs recalc ~1161-1183; ai.rs choose_opponent / archenemy.

## Wrath of the Bloodmane
- severity: MEDIUM; confidence: CONFIRMED
- clause: "This spell costs {1} less to cast if you control a legendary creature."
- simulator: any legendary permanent gives the discount.
- where: compile.rs ~3614.

## Dark Deed / Last Gasp (bot choice)
- severity: MEDIUM; confidence: LIKELY
- clause: "Target creature gets -4/-4 until end of turn." / "-3/-3"
- simulator: the bot shrinks the most valuable creature even when it survives, though smaller ones would die.
- should: aim at the best creature the shrink kills.
- where: resolve.rs Effect::Shrink ~3382; ai.rs choose_victims ~454; cast_instant focus ~4266.

## Myojin of Night's Reach
- severity: LOW; confidence: CONFIRMED
- clause: "enters with a divinity counter on it if you cast it from your hand."
- simulator: counter whenever cast, from any zone (commander too).
- where: compile.rs ~1695-1704; state.rs ~2828; mod.rs ~1333.

## Myojin of Night's Reach (discard)
- severity: LOW; confidence: CONFIRMED
- clause: "Each opponent discards their hand."
- simulator: hand moved in bulk: one discard event per player, cards' own discard abilities skipped.
- where: resolve.rs ~3927-3933.

## Vanguard Seraph
- severity: LOW; confidence: LIKELY
- clause: "Whenever you gain life for the first time each turn, surveil 1."
- simulator: per-permanent fired bit; triggers on a later life gain when it entered after an earlier one. (Same as Cat Collector, batch 6.)
- where: compile.rs ~3068-3071; state.rs ~3165, ~3302-3308.

## Loki Laufeyson
- severity: LOW; confidence: CONFIRMED
- clause: "When you next cast an instant or sorcery spell with mana value less than or equal to Loki's power this turn, copy that spell."
- simulator: power fixed at resolution, not checked when the spell is cast.
- where: resolve.rs Effect::Copy ~5000-5008; mod.rs ~1396.

## Infestation Sage
- severity: LOW; confidence: CONFIRMED
- clause: "create a 1/1 black and green Insect creature token with flying" (our database text reads "Insect token with flying")
- simulator: token has no creature type.
- should: fix the text in data/cards.json (word "creature" lost).
- where: resolve.rs token_subtypes ~7767.

REVIEWED: 71
