# Findings, batch 5 (saved by the lead from the reviewer's report)

## Undercover Skrull  (PRIORITY: in the owner's deck)
- severity: LOW; confidence: CONFIRMED
- clause: "... this creature gets +2/+2 and is all creature types."
- simulator: only the +2/+2; "is all creature types" not read.
- should: with two creature cards in your graveyard it is every creature type (a Villain is already printed; Hero, Dwarf etc. matter).
- where: compile.rs ~3921; state.rs ~2332.

## Stolen Stark Tech
- severity: MEDIUM; confidence: LIKELY
- clause: "Flash" (official text, first line)
- simulator: our database text (data/cards.json) has no Flash line.
- should: add Flash to the card's text in data/cards.json (check data/scryfall_rulings.json for the official text).

## Emrakul, the Exigent Doom (cast trigger)
- severity: HIGH; confidence: CONFIRMED
- clause: "When you cast this spell, untap all lands you control."
- simulator: a permanent spell never runs its `Trig::Spell` abilities.
- should: on casting (even if countered) all your lands untap.
- where: mod.rs cast function ~1238-1330 (`if permanent {..}` only calls enter_card; the Trig::Spell loop ~1306 is in the else branch).

## Emrakul, the Exigent Doom (hand ability)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{3}, Exile this card from your hand: Target land gains \"{T}: Add {C}{C}\" until this card is cast from exile. You may cast this card for as long as it remains exiled."
- simulator: adds 2 mana once and the card is stuck in exile.
- should: land gains the ability until Emrakul is cast from exile; Emrakul castable from exile.
- where: mod.rs `activate_from_hand` ~2040-2085; resolve.rs `Effect::AddMana` ~3966.

## Ajani Unrelenting
- severity: HIGH; confidence: CONFIRMED
- clause: "[-3]: Ajani deals 4 damage to each creature except for tokens you control."
- simulator: hits every creature, your tokens included (phrase cut at " except").
- should: creature tokens you control take no damage.
- where: abilities.rs `read_target` ~152; restrict.rs ~565; resolve.rs `Effect::Damage` mass branch ~2897.

## The Super Hero Civil War
- severity: HIGH; confidence: CONFIRMED
- clause: "I — Gain control of up to two target creatures with total mana value 6 or less for as long as this Saga remains on the battlefield."
- simulator: control is permanent; one target with MV <= 6.
- should: control ends when the Saga leaves; up to two targets with total MV 6 or less.
- where: resolve.rs `Effect::GainControl` ~4319-4333.

## Fog Bank
- severity: HIGH; confidence: CONFIRMED
- clause: "Prevent all combat damage that would be dealt to and dealt by Fog Bank."
- simulator: rule listed in `RULES_NOT_PLAYED`: a plain 0/2.
- should: combat damage to and by it is prevented.
- where: resolve.rs `RULES_NOT_PLAYED` ~194-214; `NO_DAMAGE` compile.rs ~3336.

## Gratuitous Violence
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If a creature you control would deal damage to a permanent or player, it deals double that damage ... instead."
- simulator: doubles damage from every source its controller controls.
- should: only creatures.
- where: resolve.rs `doubles_from` ~277-289, `hurt` ~2425, `hurt_player` ~2496.

## The Lonely Mountain
- severity: MEDIUM; confidence: CONFIRMED
- clause: "This ability costs {1} less to activate for each Equipment you control."
- simulator: reduction not read.
- where: compile.rs ~3942.

## Drake Hatcher
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever this creature deals combat damage to a player, put that many incubation counters on it."
- simulator: always 1 counter.
- should: counters equal to the damage dealt.
- where: resolve.rs `Effect::OtherCounters` ~5083-5089.

## Captain America, Super-Soldier
- severity: LOW; confidence: LIKELY
- clause: "you and other Heroes you control have hexproof."
- simulator: no player hexproof anywhere.
- where: resolve.rs target legality ~934.

## Circuitous Route
- severity: LOW; confidence: LIKELY
- clause: "Search your library for up to two basic land cards and/or Gate cards"
- simulator: basics only.
- where: resolve.rs `Effect::FetchLand` ~4040-4078.

## Witness Protection
- severity: LOW; confidence: CONFIRMED
- clause: "... is a green and white Citizen creature ... (It loses all other colors, card types, creature types, and names.)"
- simulator: keeps its colours, creature types and name.
- where: state.rs attached "sets" ~882-921.

## H.E.R.B.I.E. Scout Unit
- severity: LOW; confidence: LIKELY
- clause: "When this creature enters, draw a card, then you may put a land card from your hand onto the battlefield tapped."
- simulator: the whole trigger is optional; declining skips the mandatory draw.
- where: resolve.rs `resolve_pending_inner` ~1398.

## Mole Man, Moloid Master
- severity: LOW; confidence: LIKELY
- clause: "Landfall — ... create a 1/1 green Minion creature token named Moloid with \"Whenever this token attacks, you may mill a card.\""
- simulator: the "may" inside the token's quoted ability made the landfall trigger itself optional.
- should: creating the token is mandatory.

Note: the Scryfall entries for Pym Particles and Exsanguinate in the audit files are mismatched objects (lookup error), not card errors.

REVIEWED: 70
