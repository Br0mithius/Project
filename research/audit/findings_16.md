# Findings, batch 16 (saved by the lead from the reviewer's report; paths under /home/user/Project/src; line numbers approximate, function names are the stable reference)

## Spider-Woman, Secret Agent
- severity: HIGH; confidence: CONFIRMED
- clause: "tap target creature an opponent controls. That creature can't become untapped for as long as you control Spider-Woman."
- simulator: target "can't attack or block" for the rest of the game (`lock_effect` never cleared), never tapped. Same fault as The Wondrous Wasp (batch 6).
- should: tap it; it stays tapped only while Spider-Woman's controller controls her.
- where: playtest/resolve.rs Effect::Lock ~3514-3567; playtest/state.rs recalc ~996; abilities.rs lasting_lock ~1988, ~2224.

## New Horizons
- severity: HIGH; confidence: CONFIRMED
- clause: "Enchant land" / "Enchanted land has \"{T}: Add two mana of any one color.\""
- simulator: attached to a creature (aura_target only offers creatures); granted mana ability not played; no target with no creature.
- should: enchants a land (your own), which taps for two mana of any one colour.
- where: playtest/ai.rs aura_target ~854-905, Aura valuation ~2613; playtest/mod.rs cast ~1300, ~1357; playtest/state.rs sources ~1603; abilities.rs ~830.

## Fblthp, Knows the Way
- severity: MEDIUM; confidence: LIKELY
- clause: "search your library for up to X basic land cards with different names"
- simulator: X basics with no name check.
- where: playtest/resolve.rs Effect::FetchLand ~4571-4612, fetch_land ~2576.

## Way of the Cryomancer / Way of the Healer
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Planeswalkers you control have \"[−3]: ...\"" / "\"[−2]: Create a 2/2 colorless Wizard Soldier creature token named Cadet. Surveil 1.\""
- simulator: granted loyalty abilities not played (same gap as the other "Way of" cards, Kiora, Avatar of Burgeoning Echoes).
- where: abilities.rs ~806-826; playtest/resolve.rs rules table ~168-171; playtest/state.rs abilities_of ~879, token_abilities ~825.

## Tinybones, Pocket Nuisance
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever a player discards one or more cards, Tinybones deals 1 damage to each opponent."
- simulator: one trigger per card discarded.
- should: one per player per discard event.
- where: playtest/resolve.rs put_discarded ~2531, Effect::Discard loops ~3966, ~6956; playtest/state.rs batch_one_or_more ~3707.

## Mabel, Bitter Recluse
- severity: MEDIUM; confidence: CONFIRMED
- clause: "remove up to three counters from another target creature or planeswalker"
- simulator: generic "removes counters": any opposing permanent, most valuable regardless of counters (bot choice), removes all +1/+1 counters, loyalty -2, other kinds untouched, can't target own permanents.
- should: a creature or planeswalker other than Mabel (either side) that has counters; up to three counters of any kinds.
- where: playtest/resolve.rs rule "removes counters" ~6561-6587; abilities.rs RULES ~2039.

## Recursive Recruitment
- severity: MEDIUM; confidence: LIKELY
- clause: "If this spell was cast from a graveyard, put a +1/+1 counter on each of them for every three cards in your graveyard."
- simulator: flashback bonus never applies (`last_targets` cleared between abilities; "for every three cards" not read).
- where: playtest/resolve.rs ~1512-1514, choose ~1095, Effect::PlusCounters ~4249, x_value ~330-493; playtest/targets.rs prev_ids ~196.

## Speed, Young Avenger
- severity: LOW; confidence: CONFIRMED
- clause: "target creature with haste can't be blocked this turn except by creatures with haste"
- simulator: fully unblockable.
- where: playtest/compile.rs keyword table ~264; abilities.rs grant regex ~760; playtest/combat.rs ~125.

## Three Tree Mascot
- severity: LOW; confidence: CONFIRMED
- clause: "{1}: Add one mana of any color. Activate only once each turn."
- simulator: never used (filters need a tap cost).
- where: playtest/mod.rs ~1673-1681; playtest/state.rs filter_of ~1893.

## Carnivorous Cultivator
- severity: LOW; confidence: LIKELY
- clause: back face type: our text says "Enroot {G} / Instant"; Scryfall says Sorcery.
- should: fix data/cards.json; check the other preparation cards' back-face types against data/scryfall_rulings.json.

## Danitha, Sword of Hope
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever you cast an Equipment spell or a spell that targets a creature you control"
- simulator: an Equipment that is also a creature spell never triggers her (not_types check before the Equipment half).
- where: playtest/compile.rs ~2217-2228; playtest/state.rs emit_inner ~3280.

REVIEWED: 71
