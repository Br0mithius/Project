# Findings, batch 11 (saved by the lead from the reviewer's report; paths under /home/user/Project)

## Settle the Wreckage
- severity: HIGH; confidence: CONFIRMED
- clause: "That player may search their library for that many basic land cards, put those cards onto the battlefield tapped, then shuffle."
- simulator: only the exile is read. Land search is recognised only for "search your library" / "searches their library"; "may search their library" produces no FetchLand, and nothing handles "that many basic land".
- should: the targeted player may fetch one tapped basic land per attacking creature exiled (tokens count).
- where: src/abilities.rs read_effects ~1564-1582; src/playtest/resolve.rs Effect::Exile ~2903-2975.

## Harbinger of the Tides
- severity: MEDIUM; confidence: CONFIRMED
- clause: "You may cast this spell as though it had flash if you pay {2} more to cast it."
- simulator: has_flash() treats the static as flash whenever its condition holds; the condition compiled to Chance(0.5); no {2} surcharge anywhere.
- should: always castable at instant speed for {2}{U}{U}; at sorcery speed for {U}{U}.
- where: src/playtest/ai.rs has_flash ~1591-1601; state.rs Cond::Chance ~1583; compile.rs ~2019.

## Wolverine, Fierce Fighter
- severity: MEDIUM; confidence: CONFIRMED
- clause: "If damage would be dealt to Wolverine, instead that damage is dealt, but all other damage already dealt to him is healed."
- simulator: rule "heals himself" only acts when an ability resolves (resolve.rs ~6468); a static never resolves; damage_perm() just adds.
- should: each time he is dealt damage, earlier damage is removed first.
- where: src/playtest/state.rs damage_perm ~2591-2622; src/abilities.rs ~2078; resolve.rs ~6468.

## Hunter's Axe
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Equipped creature ... has \"Whenever this creature attacks, it gains your choice of trample or deathtouch until end of turn.\""
- simulator: only +2/+0; quoted abilities granted to an equipped creature are stripped by the parser.
- should: equipped creature gains trample or deathtouch each time it attacks.
- where: src/abilities.rs read_effects ~806-826; compile.rs ~3159-3198.

## Kingpin's Enforcers
- severity: MEDIUM; confidence: CONFIRMED
- clause: "{2}{B}, Sacrifice an artifact or creature: Draw a card."
- simulator: sac_fodder() tests "sacrifice a creature" first, then "sacrifice an artifact": read as artifacts only; the source itself is excluded though the card does not say "another".
- should: any artifact or creature you control, itself included.
- where: src/playtest/mod.rs sac_fodder ~1453-1495; ai.rs fodder ~678-689.

## Loot, the Anomaly
- severity: MEDIUM; confidence: CONFIRMED
- clause: "Threshold — Sacrifice another creature or planeswalker: Loot gets -2/-0 until end of turn."
- simulator: no effects read ("~ gets -2/-0" has no subject the shrink pattern accepts); cost read as creature only.
- should: Loot gets -2/-0 until end of turn; cost may be a creature or planeswalker.
- where: src/abilities.rs `shrink` ~744; src/playtest/mod.rs sac_fodder ~1461.

## Baron Helmut Zemo
- severity: LOW; confidence: CONFIRMED
- clause: "Whenever you cast a black spell from your hand, Baron Helmut Zemo connives."
- simulator: "from your hand" dropped; spells cast from command zone, graveyard, exile and his own free copies trigger it.
- should: only black spells cast from your hand.
- where: src/playtest/state.rs cast trigger matching ~3160-3275, emit ~3535-3550.

## Fiery Annihilation
- severity: LOW; confidence: CONFIRMED
- clause: "Exile up to one target Equipment attached to that creature."
- simulator: only the 5 damage and exile-instead-of-dying.
- should: also exile one Equipment attached to the target creature.

## Zimone, Paradox Sculptor
- severity: LOW; confidence: CONFIRMED
- clause: "Double the number of each kind of counter on up to two target creatures and/or artifacts you control."
- simulator: doubles only +1/+1 counters, on your two permanents with the most; not limited to creatures/artifacts.
- where: src/playtest/resolve.rs "doubles counters" ~6994-7021.

REVIEWED: 71
