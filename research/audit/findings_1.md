# Findings, batch 1 (saved by the lead from the reviewer's report)

## Hoarding Dragon
- severity: HIGH; confidence: CONFIRMED
- clause: "When this creature enters, you may search your library for an artifact card, exile it, then shuffle. / When this creature dies, you may put the exiled card into its owner's hand."
- simulator: enter ability is a plain Tutor: the artifact goes straight to hand. The dies ability pops the LAST card in the controller's exile zone into hand, whatever it is.
- should: the artifact is exiled until the Dragon dies; then that specific card may go to its owner's hand (linked abilities).
- where: resolve.rs `Effect::Tutor` (~4676-4705); rule "returns the exiled card" (~5694, `players[me].exile.pop()`).

## Garruk, Veiled Butcher (-3)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "[-3]: Each opponent discards two cards. For each opponent who didn't discard two nonland cards this way, you draw a card."
- simulator: always draws exactly one card.
- should: one card per opponent who did not discard two nonland cards.
- where: resolve.rs `Effect::Draw` (3341).

## Garruk, Veiled Butcher (-2)
- severity: LOW; confidence: LIKELY
- clause: "[-2]: Each player sacrifices a creature of their choice. If you sacrificed a creature this way, create a 4/4 green Beast creature token with trample."
- simulator: Edict then an unconditional token.
- should: no Beast when Garruk's controller had no creature to sacrifice.
- where: resolve.rs `Effect::Edict` / `Effect::Tokens` (3282, 3585).

## The Mighty Thor, Jane Foster
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever The Mighty Thor attacks, exile up to one target nontoken artifact or creature, then return that card to the battlefield tapped under its owner's control."
- simulator: Blink only picks its controller's own permanents; the returned permanent comes back untapped.
- should: any nontoken artifact or creature, an opponent's included; it returns tapped.
- where: resolve.rs `Effect::Blink` (4589-4672); ai.rs `blink_pick` (772); human.rs `h_blink`.

## Echo, Perceptive Prodigy
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{1}, {T}: Copy target activated or triggered ability you control from a creature source."
- simulator: re-queues `players[me].last_ability` (never cleared): can copy an ability that resolved on an earlier turn with nothing on the stack.
- should: needs an ability currently on the stack, yours, from a creature source.
- where: resolve.rs 1583-1596, 4424-4431.

## Enlightened Confidant
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If you put a card with mana value less than or equal to the amount of life you gained this turn into your graveyard this way, put that card into your hand."
- simulator: only surveil 1; second sentence dropped.
- should: such a card goes to hand.
- where: resolve.rs `Effect::Scry` (3579).

## Dread Summons
- severity: MEDIUM; confidence: CONFIRMED
- clause: "For each creature card put into a graveyard this way, you create a tapped 2/2 black Zombie creature token."
- simulator: creates exactly X Zombies, untapped.
- should: one per creature card actually milled (all libraries), each tapped.
- where: resolve.rs `x_value` (291-441), `count_of` (478); `Effect::Tokens` tapped test (3641-3647).

## Overwrite the Multiverse
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Empower Jace X, where X is the number of creatures exiled this way."
- simulator: always 3 (parser placeholder).
- should: the number of creatures actually exiled.
- where: resolve.rs `Effect::Empower` (4453), `x_value` / `count_of`.

## Fblthp, Impossibly Lost
- severity: MEDIUM; confidence: CONFIRMED
- clause: "draw two cards. If your library has no cards in it, you win the game."
- simulator: no win clause; drawing from an empty library makes its controller LOSE.
- should: you win if your library is empty after the draw, including when you drew from an empty library this way.
- where: state.rs `draw` (1956-1983); compile.rs 2760.

## Cloak and Dagger, Entwined
- severity: MEDIUM; confidence: CONFIRMED
- clause: "You may exile a nonland card from their hand or the chosen creature until Cloak and Dagger leave the battlefield."
- simulator: a hand card taken is exiled for good; only the creature branch returns.
- should: the hand card returns to its owner's hand when Cloak and Dagger leave.
- where: resolve.rs `reveal_and_take` (2293-2343).

## Shuri, Wakandan Inventor
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Target artifact you control becomes a copy of a second target artifact you control until end of turn, except it isn't legendary."
- simulator: copies only base power/toughness, keywords and creature-ness; abilities not copied.
- should: all copiable values, abilities included.
- where: resolve.rs `Effect::Copy if text.contains("becomes a copy")` (4334-4408).

## The Thing, Ben Grimm
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever one or more Heroes you control deal damage to a player"
- simulator: mapped to combat damage only.
- should: any damage, combat or not.
- where: compile.rs 2077; combat.rs 733.

## Beast Within
- severity: LOW; confidence: LIKELY
- clause: "Destroy target permanent. Its controller creates a 3/3 green Beast creature token."
- simulator: the Beast goes to the controller of `last_left` (never reset): wrong player or nobody if the target wasn't destroyed.
- should: the target's controller creates the Beast even if it wasn't destroyed.
- where: resolve.rs 6105-6119; state.rs 2058.

Note: Exsanguinate's "official text" in scryfall_1.txt is a different card object (lookup error); our text is right.

REVIEWED: 71
