# Findings, batch 15 (saved by the lead from the reviewer's report; paths under /home/user/Project/src/playtest unless said; line numbers approximate, function names are the stable reference)

## Way of the Pyromancer
- severity: HIGH; confidence: CONFIRMED
- clause: "Planeswalkers you control have \"[+1]: Add {R}.\""
- simulator: granted loyalty ability not played (same gap as Kiora, Avatar of Burgeoning Echoes, Way of the Wildspeaker). One general mechanism for "Planeswalkers you control have \"[N]: ...\"" would fix all four; NOT FIXED acceptable if too large.
- where: state.rs token_abilities (Tok::Jace ~826), abilities_of; ai.rs loyalty choice ~3412.

## Angel of Vitality
- severity: HIGH; confidence: CONFIRMED
- clause: "If you would gain life, you gain that much life plus 1 instead."
- simulator: no replacement; gain_life adds exactly n.
- should: each life-gain event of the controller +1, once per event and per Angel.
- where: state.rs gain_life ~2261.

## Vindictive Triumph
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If that permanent's mana value was 3 or less, return it to the battlefield tapped under your control. Exile it at the beginning of the next end step."
- simulator: only the exile (the parser drops the return on purpose).
- where: src/abilities.rs ~2205-2222 (`stolen` branch); resolve.rs Effect::Exile ~2913.

## Wildwood Scourge
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever one or more +1/+1 counters are put on another non-Hydra creature you control, put a +1/+1 counter on this creature."
- simulator: a creature entering with +1/+1 counters emits no Ev::Counters; and counters of other kinds also trigger it (add_other_counters emits the same event).
- where: state.rs enters-with-counters block ~2832, ~2860-2885; resolve.rs add_counters / add_other_counters ~2013-2115; state.rs emit_inner.

## Knight of Wundagore
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Whenever you put a +1/+1 counter on another creature, put a +1/+1 counter on this creature."
- simulator: "you put" read as "a counter is put on a creature you control" (event keyed on the receiving creature's controller). Same fault as Ant-Man, Colony Commander (batch 13).
- where: resolve.rs add_counters; state.rs emit_inner (`f.yours`).

## Beast, Erudite Aerialist
- severity: LOW; confidence: CONFIRMED
- clause: "As long as you've put one or more +1/+1 counters on Beast this turn, he has flying."
- simulator: `countered_turn` set whoever put the counters; never set by entering with counters.
- where: resolve.rs add_counters; state.rs Cond::CounteredThisTurn.

## Wilderland Scrounger
- severity: LOW; confidence: LIKELY
- clause: "Whenever this creature attacks while you control a creature with power 4 or greater, ..."
- simulator: condition checked on resolution, not as it attacks.
- where: resolve.rs pending-trigger resolution (cond_holds ~1403, ~1452).

## Perforating Artist (bot choice)
- severity: LOW; confidence: CONFIRMED
- clause: "each opponent loses 3 life unless that player sacrifices a nonland permanent of their choice or discards a card."
- simulator: opponents always sacrifice fodder or discard; never just take 3, whatever their life.
- should: taking 3 life is allowed and often right at high life.
- where: resolve.rs lose-life branch `" unless that player"` ~4436-4455; ai.rs fodder.

## Rescue Girl, First Responder (bot choice)
- severity: LOW; confidence: LIKELY
- clause: "{T}: Return another target permanent you control to its owner's hand. Activate only during your turn."
- simulator: when resolved, bounces the controller's best permanent (same choose_friends fault as Mischievous Pup / Mirkwood Nurturer).
- where: resolve.rs Effect::Bounce ~3463; ai.rs ability_now ~1945.

## Jace token (Way of the Mentor / Paradox / Pyromancer, Countersculpt)
- severity: LOW; confidence: CONFIRMED
- clause: "create a blue Jace planeswalker token with \"[-1]: Surveil 1\" and \"[-3]: Draw a card.\""
- simulator: the token's -1 scries (text empty, so the surveil flag is false).
- where: state.rs token_abilities Tok::Jace ~826, `loyalty` closure ~761; resolve.rs Effect::Scry ~4042.

REVIEWED: 71
