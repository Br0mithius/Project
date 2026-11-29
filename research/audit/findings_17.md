# Findings, batch 17 (saved by the lead from the reviewer's report; paths under /home/user/Project/src; line numbers approximate, function names are the stable reference)

## Voracious Greatshark
- severity: HIGH; confidence: CONFIRMED
- clause: "When this creature enters, counter target artifact or creature spell."
- simulator: never counters (countering only happens in ai::respond_to_spell for cards passing is_counter, which requires T_INSTANT; Effect::CounterSpell is a no-op at resolution). Also respond_to_spell's text test would refuse noncreature artifact spells.
- where: playtest/ai.rs is_counter ~1412, respond_to_spell ~4329-4380; playtest/resolve.rs Effect::CounterSpell ~3675.

## Hexhaven Dueling Arena
- severity: HIGH; confidence: CONFIRMED
- clause: "{2}, {T}: Target creature that attacked this turn becomes prepared. Activate only as a sorcery." / "{4}, {T}: Target creature becomes prepared."
- simulator: Effect::Prepared sets `prepared` on the source (the land). Same fault as Codie's activated ability (batch 13).
- where: playtest/resolve.rs Effect::Prepared ~5495; abilities.rs ~1673.

## Maze's End
- severity: HIGH; confidence: CONFIRMED
- clause: "If you control ten or more Gates with different names, you win the game."
- simulator: no win check.
- where: playtest/resolve.rs Effect::Tutor ~5382.

## Way of the Warlord / Way of the Deathbringer
- severity: HIGH; confidence: CONFIRMED
- clause: "Planeswalkers you control have \"[−4]: ...\"" / "\"[−2]: You may sacrifice a creature. If you do, create a 4/4 green Beast creature token with trample.\""
- simulator: granted loyalty abilities never available (same gap as Way of the Pyromancer / Wildspeaker, Kiora, Avatar of Burgeoning Echoes: six cards; one general mechanism in abilities_of would fix all).
- where: playtest/state.rs abilities_of ~879; playtest/ai.rs loyalty loop ~3411; playtest/mod.rs Trig::Loyalty ~1826, ~2002.

## Solve for Disappointment
- severity: MEDIUM; confidence: CONFIRMED
- clause: "You choose a nonland permanent card from it."
- simulator: takes any nonland card (same reveal_and_take fault as Duress, batch 10).
- where: playtest/resolve.rs reveal_and_take ~2466; playtest/ai.rs best_card_in_hand ~991.

## Doubling Season
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If an effect would put one or more counters on a permanent you control, it puts twice that many of those counters on that permanent instead."
- simulator: only +1/+1 counters doubled; loyalty on entry, empower, other counters and stun ignore it.
- where: playtest/resolve.rs add_counters ~2013, add_other_counters ~2041, Effect::Empower ~5085; playtest/state.rs enter path ~2803.

## Wizard's Staff
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If a triggered ability of equipped creature triggers, that ability triggers an additional time."
- simulator: nothing.
- where: playtest/resolve.rs triggers_twice ~1967; playtest/compile.rs rule table ~218.

## Hall of Echoes
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{5}: This land becomes a copy of target creature you control until end of turn. The \"legend rule\" doesn't apply to permanents you control this turn."
- simulator: copies only P/T and keywords; legend-rule clause not played. NOT FIXED acceptable (copy subsystem, like Shuri).
- where: playtest/resolve.rs "becomes a copy" arm ~4985-5038.

## Velvetwing Butterflies
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Tap one or two target creatures." (Gaze in Wonder)
- simulator: taps one (tap_lock never sets Target.count).
- where: abilities.rs tap_lock loop ~1075-1094; playtest/resolve.rs Effect::Lock ~3514.

## Command Beacon
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{T}, Sacrifice this land: Put your commander into your hand from the command zone."
- simulator: no effect.
- should: commander moves to hand; casting it from hand ignores commander tax.

## Elven Passage
- severity: MEDIUM; confidence: CONFIRMED
- clause: "You may behold an Elf. If you do, untap that land."
- simulator: the fetched basic always stays tapped.
- where: abilities.rs untap parsing ~1601-1618; playtest/compile.rs pay_of ~2582.

## Flourishing Grapple
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Target creature or planeswalker an opponent controls that's red or white loses all abilities until end of turn."
- simulator: the target keeps all abilities (`only_target` -> continue).
- where: playtest/resolve.rs Effect::Lock ~3519-3548.

## The Queen of Dale
- severity: LOW; confidence: LIKELY
- clause: "Whenever an opponent casts their first noncreature spell each turn, you recruit."
- simulator: one trigger per turn in total (should be once per opponent, and only that opponent's actual first noncreature spell).
- where: playtest/compile.rs once_per_turn ~3069-3074; playtest/state.rs ~3177, ~3336.

## Soulstone Sanctuary
- severity: LOW; confidence: CONFIRMED
- clause: "{4}: This land becomes a 3/3 creature with vigilance and all creature types."
- simulator: no creature types gained.
- where: playtest/resolve.rs rule "becomes a creature" ~6781-6830; playtest/compile.rs all_types_static ~4100.

## Skyknight Squire
- severity: LOW; confidence: LIKELY
- clause: "As long as this creature has three or more +1/+1 counters on it, it has flying and is a Knight in addition to its other types."
- simulator: never becomes a Knight.
- where: playtest/state.rs recalc ~1060-1090, ~1312-1345.

## Banner of Kinship
- severity: LOW; confidence: LIKELY
- clause: "As this artifact enters, choose a creature type. ..."
- simulator: type not stored; re-read each time as the commonest type.
- where: playtest/resolve.rs count_of "of the chosen type" ~764.

REVIEWED: 61
