# Findings, batch 2 (saved by the lead from the reviewer's report; paths under src/playtest/)

## Surveillance Room  (PRIORITY: two copies in the owner's deck)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{1}, {T}: Add one mana of any color."
- simulator: the land only ever makes colourless (colour mask 0b100000). Mana abilities that cost mana are excluded from a permanent's colours and never activated.
- should: with one other mana it can produce any colour (net: turns one mana of any type into one of any colour).
- where: compile.rs 3656-3662 (`produces = lines.free` when a line is costed), `mana_lines` 2289-2330; mod.rs 1547-1556 (filter abilities return None).

## Ayli, Eternal Pilgrim
- severity: HIGH; confidence: CONFIRMED
- clause: "Activate only if you have at least 10 life more than your starting life total."
- simulator: `LifeAboveStart` is true at starting life + 1.
- should: starting life + 10 or more.
- where: compile.rs ~1925; state.rs 1231.

## Elenda, Saint of Dusk
- severity: HIGH; confidence: CONFIRMED
- clause: "Elenda gets an additional +5/+5 as long as your life total is at least 10 greater than your starting life total."
- simulator: the second sentence is never read.
- should: additional +5/+5 at starting + 10 (the +1/+1 and menace at life > starting is right).
- where: compile.rs ~1925.

## The Vision
- severity: HIGH; confidence: CONFIRMED
- clause: "choose one that hasn't been chosen this turn"
- simulator: `modes_used` bits never cleared (written for Demonic Pact): after three triggers nothing for the rest of the game.
- should: modes available again each turn.
- where: resolve.rs 1433-1439, 1495-1501; state.rs 93, 2392, 3093; ai.rs `choose_modes` 2344.

## Wiccan, Rising Magician
- severity: HIGH; confidence: CONFIRMED
- clause: "exile another target nonland, nontoken permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step."
- simulator: Blink picks only its controller's permanents; "nonland" lost (clause cut at the comma) so a land can be picked.
- should: any other nonland nontoken permanent, opponents' included.
- where: resolve.rs `Effect::Blink` ~4597-4606; ai.rs `blink_pick` 772-787; human.rs `h_blink`; compile.rs `blink_types` 2244-2267.

## Absorbing Man
- severity: MEDIUM; confidence: CONFIRMED
- clause: "becomes a copy of up to one target artifact, non-Aura enchantment, or land, except ..."
- simulator: deliberately does nothing.
- should: gains the copied permanent's abilities until your next turn. (Likely needs a copy subsystem: may be NOT FIXED.)
- where: resolve.rs `Effect::Copy` 4376-4386.

## Darksteel Colossus
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If Darksteel Colossus would be put into a graveyard from anywhere, reveal Darksteel Colossus and shuffle it into its owner's library instead."
- simulator: rule "can't stay in a graveyard" has an empty resolver arm.
- should: shuffled into its owner's library instead of any graveyard.
- where: resolve.rs 6320-6322.

## Old Fat Spider Can't See Me (chapter II)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "II — Prevent all damage that would be dealt by up to one target creature for as long as this Saga remains on the battlefield."
- simulator: no effects read.
- should: one creature deals no damage while the Saga remains.

## Old Fat Spider Can't See Me (chapter I)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "I — Target creature you control gains hexproof for as long as this Saga remains on the battlefield."
- simulator: hexproof granted permanently.
- should: ends when the Saga leaves.
- where: resolve.rs `Effect::Grant` 3879-3887.

## The Eagles Are Coming!
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If this spell was kicked, instead choose any number of target creatures you own. Return each chosen creature to your hand."
- simulator: always returns exactly one creature, kicked or not.
- should: kicked: any number, one Bird per creature returned.
- where: resolve.rs `Effect::Bounce(_) if text.contains("return each chosen creature to your hand")` 3126-3150.

## Thranduil, Sindarin Liege (Silvan Rally)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Mill four cards, then put up to two land cards from among them into your hand."
- simulator: only one land taken.
- should: up to two.
- where: resolve.rs `Effect::Dig` "from among them" branch ~4920-4945.

## Trygon Predator
- severity: MEDIUM; confidence: LIKELY
- clause: "you may destroy target artifact or enchantment that player controls."
- simulator: any opponent's artifact or enchantment.
- should: only one controlled by the player dealt combat damage.
- where: resolve.rs `candidates` ~836-842, 895-899.

## Fishing Pole
- severity: MEDIUM; confidence: LIKELY
- clause: "Equipped creature has \"{1}, {T}, Tap Fishing Pole: Put a bait counter on Fishing Pole.\""
- simulator: granted activated ability not played; the card does nothing.
- where: resolve.rs 166-170; compile.rs ~3105.

## Gandalf, Goblins' Bane (Flameshape)
- severity: MEDIUM; confidence: LIKELY
- clause: "For as long as they remain exiled, you may play them if you control a Wizard."
- simulator: playable with no condition.
- should: only while you control a Wizard.
- where: resolve.rs `impulse_of` 6403-6439, `impulse` 6645-6672.

## Frostbite Pyromental
- severity: LOW; confidence: CONFIRMED
- clause: "At the beginning of the end step, sacrifice this creature."
- simulator: only on its controller's end step.
- should: the next end step of any turn.
- where: compile.rs 2013-2018.

REVIEWED: 71
