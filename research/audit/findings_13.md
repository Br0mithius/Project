# Findings, batch 13 (saved by the lead from the reviewer's report; paths under /home/user/Project/src/playtest unless said; line numbers approximate, function names are the stable reference)

## Codie, Ravenous Codex
- severity: HIGH; confidence: CONFIRMED
- clause: "Whenever you cast a prepared spell, copy it. You may choose new targets for the copy."
- simulator: "prepared" dropped (`filter_of("a prepared spell")` is empty): every spell its controller casts is copied.
- should: only a prepare-spell copy cast from a prepared creature (`Src::Prepared`).
- where: compile.rs filter_of ~1404, When::Event cast branch ~2155-2265; resolve.rs Effect::Copy "copy it" ~5060-5080, copy_spell ~6168.

## Codie, Ravenous Codex (activated)
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{W}{U}{B}{R}{G}, {T}: Each creature you control becomes prepared."
- simulator: sets `prepared` on the source (Codie) only.
- should: every creature you control with a prepare spell becomes prepared.
- where: resolve.rs Effect::Prepared ~5496; ai.rs best_preparable ~789.

## Angelic Destiny
- severity: MEDIUM; confidence: LIKELY
- clause: "When enchanted creature dies, return this card to its owner's hand."
- simulator: compiled as the Aura's own Trig::Dies: returns whenever the Aura itself reaches the graveyard (destroyed, sacrificed, creature bounced/exiled).
- should: only when the enchanted creature dies.
- where: state.rs leave-battlefield "Dies / leaves triggers of the permanent itself" ~2445-2470; compile.rs When::Dies ~2031.

## Samut, Tyrant of Naktamun
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Instant and sorcery spells you control have split second."
- simulator: only "can't be countered" (R_SPELLS_UNCOUNTERABLE); other responses still happen.
- should: no spells or non-mana abilities from anyone while such a spell is on the stack.
- where: compile.rs rule table ~200; mod.rs cast ~1275; ai.rs ~4609.

## Yuriko, Blade of the Mighty
- severity: MEDIUM; confidence: CONFIRMED
- clause: "During combat, players can't cast spells or activate abilities that aren't mana abilities."
- simulator: not played.
- where: src/abilities.rs ~2422 (phrase list only).

## Progenitus
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Protection from everything"
- simulator: protection from the five colours only (colourless blockers, sources, spells get through); its controller can still target/enchant/equip it.
- where: compile.rs protection fold ~3746; combat.rs can_block ~140, ~662, ~709; resolve.rs candidates ~999, hurt ~2612.

## Gardenize
- severity: MEDIUM; confidence: LIKELY
- clause: "At the beginning of your first main phase, add {G} for each charge counter on this enchantment."
- simulator: `x_value(..).max(1)`: one free mana with zero counters.
- where: resolve.rs Effect::AddMana ~4498-4501.

## Dryad Militant
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If an instant or sorcery card would be put into a graveyard from anywhere, exile it instead."
- simulator: explicit no-op rule label.
- where: resolve.rs apply_rule ~7214-7216; src/abilities.rs ~2016.

## Null Summoner
- severity: MEDIUM; confidence: LIKELY
- clause: "Threshold — As long as there are seven or more cards in your graveyard, you may cast the exiled card, and mana of any type can be spent to cast that spell."
- simulator: not played; the exiled card can never be cast.
- where: resolve.rs ~2462-2470 (exile half).

## Kellan, Planar Trailblazer
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{2}{R}: If Kellan is a Detective, it becomes a 3/2 Human Faerie Rogue and gains double strike." (ruling: no durations)
- simulator: the trigger gained from the first ability is conditioned on SourceSubtype("detective") and is lost when he becomes a Rogue.
- where: compile.rs granted-ability block ~3163-3200; resolve.rs ~1752-1778; state.rs Cond::SourceSubtype ~1501.

## Iron Fist, Living Weapon
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Iron Fist gains \"{T}: Iron Fist deals damage equal to his power to any other target\" until end of turn."
- simulator: used on the spot as the trigger resolves (before the spell lands), tapping him. NOT FIXED acceptable if it needs temporary activated abilities.
- where: resolve.rs Effect::Damage branch `gains "{t}: ~ deals damage` ~3054-3066.

## Avatar of Burgeoning Echoes
- severity: MEDIUM; confidence: LIKELY
- clause: "Planeswalkers you control have \"[−10]: Put a +1/+1 counter on target creature for each land you control.\""
- simulator: not played (granted loyalty abilities; same gap as Kiora of Salt and Sand). NOT FIXED acceptable.

## Carnelian Orb of Dragonkind
- severity: MEDIUM; confidence: LIKELY
- clause: "{T}: Add {R}. If that mana is spent on a Dragon creature spell, it gains haste until end of turn."
- simulator: the Orb itself "gains haste"; no Dragon ever does.
- where: resolve.rs Effect::Grant ~4359.

## Sphinx of Forgotten Lore / Stingcaster Mage
- severity: MEDIUM; confidence: CONFIRMED
- clause: "target instant or sorcery card in your graveyard gains flashback until end of turn."
- simulator: `players[me].recast` is never cleared at end of turn; a flashback spell that is countered or fizzles goes to the graveyard, not exile.
- where: resolve.rs Effect::Recast ~5907-5925; mod.rs can_cast / cast ~516-539, ~993-1000, ~1287-1325; cleanup ~2850.

## Winter Soldier, Icy Assassin
- severity: LOW; confidence: LIKELY
- clause: "Then you may attach an Equipment you control to him."
- simulator: generic attach: may go on another creature; attached Equipment never moved.
- where: resolve.rs generic Effect::Attach ~5591-5650.

## Thorin, Mountain-king
- severity: LOW; confidence: CONFIRMED
- clause: "attach any number of target Equipment you control to target creature you control."
- simulator: at most one unattached Equipment; the damage half fires whenever you control any Equipment.
- where: resolve.rs generic Effect::Attach ~5591; compile.rs cond "equipment become attached" ~1655.

## Graft Surgeon
- severity: LOW; confidence: CONFIRMED
- clause: "When this creature dies, put its counters on up to one target creature you control."
- simulator: only +1/+1 counters moved.
- where: resolve.rs apply_rule "moves its counters" ~6518-6529.

## Ant-Man, Colony Commander
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever you put a +1/+1 counter on a creature, create a 1/1 green Insect creature token."
- simulator: keyed on who controls the creature receiving counters, not who puts them.
- where: resolve.rs add_counters ~2013-2028.

## Black Widow, Super Spy
- severity: LOW; confidence: CONFIRMED
- clause: "If you don't, you may cast the exiled nonland card until end of turn and mana of any type can be spent to cast that spell."
- simulator: decision and cast happen as the trigger resolves, in the combat damage step.
- where: resolve.rs Effect::PlusCounters branch ~4207-4243.

## Extrapolate the Impossible
- severity: LOW; confidence: CONFIRMED
- clause: "You may reveal exactly two cards you own with different names from outside the game. ..."
- simulator: draws a card from the library.
- should: with no sideboard modelled, nothing.
- where: resolve.rs apply_rule "fetches a card from outside the game" ~7098.

REVIEWED: 71
