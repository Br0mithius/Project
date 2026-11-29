# Findings, batch 4

## Bolg's Company
- severity: HIGH
- confidence: CONFIRMED
- clause: "{T}, Sacrifice another Goblin: Add {B}{R}."
- simulator: "SIM: makes mana (colour mask 0b001100, 2 at a time)" - it is an ordinary mana source that taps for two mana every turn and sacrifices nothing. The "Activated (tap, sacrifice another)" line is never used: a {T}/0-mana AddMana ability is skipped as an activation ("mana abilities are used as mana sources") and the source list never looks at the sacrifice cost.
- should: produce {B}{R} only by sacrificing another Goblin you control (no Goblin, no mana). As compiled it is a 2-mana creature that taps for 2 for free.
- where: compile.rs ~3611 (`mana_ability` ignores `sac_other`; only `sac_self: false` is checked); state.rs `sources()` ~1391 (no cost check); mod.rs `activation_plan` ~1545 (returns None for it). Also `sac_fodder` (mod.rs 1352) has no subtype reading, so "another Goblin" would be "any nonland permanent" even if it were paid.

## Powerful Broker
- severity: HIGH
- confidence: CONFIRMED
- clause: "{T}: For each kind of counter on target permanent or player, give that permanent or player another counter of that kind."
- simulator: compiled as `Proliferate` (review: "[Activated ...] -> [Proliferate]"; abilities.rs 1661 maps "another counter of that kind" to proliferate). `Effect::Proliferate` adds a counter to EVERY permanent you control that has counters (+1/+1, loyalty, hone, other) and a poison counter to EVERY poisoned opponent.
- should: one target only (one permanent or one player); may also be an opponent's permanent (e.g. one with -1/-1 or stun counters).
- where: src/abilities.rs:1661; resolve.rs `Effect::Proliferate` ~4554.

## Captain America, Living Legend
- severity: HIGH
- confidence: CONFIRMED
- clause: "Whenever a creature you control becomes tapped during your turn, if it's the first time that creature has become tapped this turn, untap it."
- simulator: "Event(OthersAttack, Filter { yours: Some(true), types: 0, ... }) [only if MyTurn]" -> "(nothing changes)". The trigger is read as "whenever you attack" (abilities.rs 3219: any "becomes tapped" not about ~ becomes `Event::OthersAttack`; compile.rs 2059 maps it to `Ev::OthersAttack`, emitted once per attack declaration). The effect is `Untap(creature, yours)` resolved through the generic branch: ONE tapped permanent picked by `ai::untap_choice`, not "it".
- should: trigger separately for every creature you control each time one becomes tapped on your turn for any reason (attacking, mana ability, crew, cost, an opponent's tapper), and untap that creature if it is its first tap this turn. So: all attackers untap (not one), creatures tapped for mana/abilities untap once, and a creature tapped for the second time does not. The simulator untaps at most one creature per combat, never reacts to non-attack taps, and has no "first time for that creature" check (the picked creature may be one that was already tapped/untapped before).
- where: src/abilities.rs:3218-3220; playtest/compile.rs:2056-2059; resolve.rs `Effect::Untap` ~4297 (generic branch); combat.rs:323. Note `Ev::Tapped` exists (combat.rs:221, mod.rs:1071/1775) but is only wired for "whenever ~ becomes tapped".

## Hawkeye, Young Avenger
- severity: HIGH
- confidence: CONFIRMED
- clause: "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, instead it deals that much damage plus X, where X is Hawkeye's power."
- simulator: "Static: ... (static: shown under "On entering")" and on entering "(nothing changes)". Compiled to `Rule("adds to noncombat damage")`, which resolves to nothing (resolve.rs 6044 `"adds to noncombat damage" => {}`); the bonus itself is computed in `damage_bonus`, which only recognises the wording "it deals that much damage plus 1 instead" (Tomik-style). Hawkeye's wording ("instead it deals that much damage plus x") never matches, so the bonus is 0.
- should: every noncombat damage event from your sources to opponents or their permanents is increased by Hawkeye's power (2, more if pumped).
- where: resolve.rs `damage_bonus` 2479-2492; resolve.rs:6044.

## Tony Stark (back face: The Invincible Iron Man)
- severity: MEDIUM
- confidence: LIKELY
- clause: "At the beginning of combat on your turn, you may put an artifact card from your hand onto the battlefield. If it's an Equipment, attach it to The Invincible Iron Man."
- simulator: "Back: Phase { phase: Combat ... } [may]: ... -> (nothing changes)"; compiled effects are only `[Attach]`. No code puts an artifact card from the hand onto the battlefield (no match for "artifact card from your hand onto the battlefield" anywhere in playtest/). `Effect::Attach` instead takes an unattached Equipment already on the battlefield and attaches it to a creature chosen by `ai::equip_target` (not necessarily Iron Man).
- should: each of your combats, optionally put an artifact card from hand onto the battlefield for free (the main payoff of the card); only that card, if an Equipment, is attached, and only to Iron Man. The simulator gives no free artifact and instead a free re-equip of battlefield Equipment.
- where: resolve.rs `Effect::Attach` 4808-4870; no handler for the put-from-hand clause.

## Vow to Erebor
- severity: MEDIUM
- confidence: CONFIRMED
- clause: "If it's a Dwarf, you may attach an Equipment you control to it."
- simulator: "Spell [may]: ... -> Your Dragon: 6/6 -> 8/8" (no Equipment on the probe board). Effects are `[Untap, Pump, Attach]` with no gate: `gate_of`/`card_gate` only build a gate for "if it's a ..." after "top card of your library", "destroy target" or "return target ... to your hand", so the Dwarf condition is dropped. `Effect::Attach` then attaches an Equipment to the target whatever its type - but only an UNATTACHED Equipment (`ai::unattached_equipment`).
- should: attach only if the target is a Dwarf; and then any Equipment you control, including one attached to another creature.
- where: compile.rs `card_gate` ~2575-2585; resolve.rs `Effect::Attach` 4808-4812.

## Prophesied End
- severity: MEDIUM
- confidence: CONFIRMED
- clause: "If it wasn't attacking, its controller draws a card."
- simulator: "Spell: ... -> Opp A: hand +1, library -1, graveyard +1" with no condition printed. `Effect::Draw` with "its controller draws" always draws for the destroyed creature's controller when that is an opponent; the phrase "wasn't attacking" is read nowhere in playtest/ (no gate, no cond). Conversely, if you destroy your own non-attacking creature you do not draw (`last_ctrl != me` is required).
- should: no card for the controller when the destroyed creature was attacking (the normal instant-speed use, which makes it clean removal); a card for the controller, including you, otherwise.
- where: resolve.rs `Effect::Draw` ~3353-3366.

## Spider-Man, To the Rescue
- severity: MEDIUM
- confidence: CONFIRMED
- clause: "When Spider-Man enters, you may tap him. When you do, another target nonattacking creature you control gains indestructible until end of turn."
- simulator: "Enters [may; may pays Free for effects 0..]: ... -> Your Dragon: gains indestructible" - Spider-Man is not tapped. "you may tap him" is not a known payment phrase, so `pay_of` falls through to `ResCost::Free`, and `pay_res_cost(Free)` does nothing. Also "nonattacking" is not read anywhere (no occurrence in the source), so an attacking creature can be chosen.
- should: the indestructible is only granted if Spider-Man is actually tapped (he must be untapped to do it and then cannot block/attack - relevant because he has flash and vigilance); the target must be a creature that is not attacking.
- where: compile.rs `pay_of` ~2495-2497; resolve.rs `pay_res_cost` 1671.

## The Sentry, Golden Guardian
- severity: MEDIUM
- confidence: CONFIRMED
- clause: "target opponent creates The Void, a legendary 5/5 black Horror Villain creature token with flying, indestructible, and "The Void attacks each combat if able.""
- simulator: "Opp A gets 5/5 villain horror token 5/5 with flying, indestructible" - the token is made with `make_token(o, p, t, kw, subtypes)`: no card, no text, so `must_attack` (which looks for a static "attacks each combat if able" on the permanent) is false. The opponent gets a free 5/5 flying indestructible that may stay home as a blocker. It is also not legendary (a second Sentry gives a second Void that would not be put into the graveyard by the legend rule when given to the same opponent).
- should: The Void must attack each combat if able.
- where: resolve.rs "an opponent creates a creature token" 5881-5905; combat.rs `must_attack` 64-67.

## Beorn's Hospitality
- severity: MEDIUM
- confidence: CONFIRMED
- clause: "... gains "This creature's power and toughness are each equal to the number of lands you control.""
- simulator: "Your Beorn's Hospitality: 0/0 -> 5/5, becomes a creature" - the number of lands is counted once when the ability resolves and written into base power/toughness (code comment: "counted now").
- should: a characteristic-defining ability: P/T follow the land count continuously (grows with each land drop - it has landfall synergy - and shrinks if lands leave).
- where: resolve.rs "becomes a creature" 5920-5946.

## Chromatic Lantern
- severity: MEDIUM
- confidence: CONFIRMED
- clause: "Lands you control have "{T}: Add one mana of any color.""
- simulator: "Static: lands you control have ... (static: shown under "On entering")" but on entering "(nothing changes)"; the static compiles to a bare `AddMana` effect that nothing reads. `sources()` gives each land only its own card's colours (`c.produces`), with no check for a Lantern. The Lantern is only a 3-mana rock for one mana of any colour.
- should: while you control it, every land you control can tap for any colour (full colour fixing).
- where: state.rs `sources()` 1391-1497 (no granted-ability handling); src/abilities.rs:830-833 only classifies the text as ramp.

## Jiang Yanggu, Alone
- severity: LOW
- confidence: CONFIRMED
- clause: "Whenever a creature you control attacks a player alone"
- simulator: "Event(OthersAttack ...) [only if AttacksAlone]" - `Cond::AttacksAlone` is "exactly one creature of yours is attacking in total" (state.rs 1306) and the event subject is the lone attacker only when `attacks.len() == 1` (combat.rs 322).
- should: per the 2026-08-21 ruling, a creature attacks a player alone if no other creature is attacking THAT player; creatures attacking other players, planeswalkers or battles do not matter. In a three-player game, one creature sent at each opponent should trigger twice; the simulator triggers zero times. (Also a lone attacker sent at a planeswalker should not trigger.)
- where: state.rs:1306; combat.rs:320-323.

## Path of Ancestry
- severity: LOW
- confidence: CONFIRMED
- clause: "When that mana is spent to cast a creature spell that shares a creature type with your commander, scry 1."
- simulator: "Activated (tap): ... -> (nothing changes)"; the ability is consumed as a plain mana source (state.rs `sources()`), so the compiled `Scry` effect never resolves, and nothing watches the spent mana (the only "when that mana is spent" handling is Pyromancer's Goggles, mod.rs 1000).
- should: scry 1 each time its mana pays for a creature spell sharing a type with the commander (also triggers Saheeli-style "whenever you scry" abilities).
- where: state.rs `sources()`; mod.rs ~995-1005.

## Ronin, Shadow Stalker
- severity: LOW
- confidence: LIKELY
- clause: "Pay 2 life: Add two mana of any one color. Spend this mana only to cast Equipment spells or activate equip abilities."
- simulator: SIM line has no "makes mana"; the ability is a normal activation whose `AddMana` adds 2 to the pool, immediately casts the most expensive castable Equipment card from hand if there is one, then throws the rest away ("What's left of it can't pay for anything else", resolve.rs 3973-4003).
- should: the mana may also pay equip costs (the card's main use with the second ability); in the simulator it can never be spent on equip, and if no Equipment spell is castable the 2 life is paid for nothing.
- where: resolve.rs `Effect::AddMana` 3966-4003.

## Affectionate Indrik
- severity: LOW
- confidence: LIKELY
- clause: "you may have it fight target creature you don't control"
- simulator: "On entering: -> You: graveyard +1 / Your Affectionate Indrik left the battlefield" - the 4/4 chose a fight it loses (against the 6/6 Dragon, which survives) although Bear, Ogre and Knight were available and the fight is optional. Only "fights up to one" wordings go through the "a fight it wins/survives" selection; this wording uses the generic `choose` (best opposing creature).
- should: rules are followed, but the bot's choice turns an optional removal effect into losing its own creature; for a "may fight" it should pick a fight it wins or decline.
- where: resolve.rs `Effect::Fight` 3040-3073 (only `text.contains("fights up to one")` gets the careful pick).

REVIEWED: 70
