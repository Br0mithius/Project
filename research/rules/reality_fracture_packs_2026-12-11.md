# Brom's Reality Fracture packs (11 Dec 2026): how the simulator plays the 41 cards

Brom opened 3 Reality Fracture packs on 11 Dec 2026 (photo read card by card, list confirmed by
Brom). All 41 cards (40 names, Living Library x2) are appended to
`league_data/brom_pool_after_round4.txt`. 38 names were already in `data/cards.json` (the FRA set
list, text checked against the league's card database: no differences). Added: Saheeli, Jewel of
Avishkar (FRA uncommon) and Necrodominance (the pack's Special Guests card, set `SPG`), text from
the Mana Mixer league card database (Scryfall oracle data); collector numbers left empty.

Assumptions: Necrodominance came from these packs, so it is in Brom's pool and in the league's
card data like any opened card. The two cards whose collector numbers are unknown get no card
image in the app.

## Checked how

`probe_cards` on every card (each ability fired on a standard board), `card_cov`, `sim_coverage
--gaps` on a deck of all 40, and `card_play --check` with a Thanos deck holding all 40 (800 games,
400 against the table and 400 against the peer field): no crash, every card cast or used as
printed, targets on the right side (Essence Burn only on black or green permanents, Lich's Relic
one per opponent, Living Library shuffles into the library, Vindictive Triumph steals a permanent
with mana value 3 or less until the end step, Way of the Deathbringer's granted loyalty ability is
activated, Gallia, Tragic Host returns from the graveyard).

## Changed in the engine (tests in `src/playtest/tests.rs`)

- Necrodominance was not played at all. Now: its controller skips the draw step (no draw, no
  "beginning of the draw step" triggers, CR 614.10); at their end step they may pay any amount of
  life and draw that many (bot: refill toward six cards, keeping 10 life plus half the power on
  the opponents' boards; the player at the table chooses the number); maximum hand size five; their
  own cards and tokens going to their graveyard are exiled instead (CR 614.1a). Test
  `necrodominance`.
- Arc of Fortune (Variable Chaser's prepared spell): "each player may discard their hand and draw
  seven" made every player wheel. Now each player chooses in turn order (CR 101.4): the caster
  always does, another player only with four or fewer cards in hand; a player who declines draws
  nothing. Test `arc_of_fortune_each_player_chooses`.
- Unsummon and Extended Absence choose their targets as they are cast (CR 601.2c), not on
  resolution. Test `unsummon_announces_its_target`.

## Still simplified (by impact on Brom's decks)

- Targets still chosen on resolution (engine-wide wordings, not FRA-only; the stack thread's
  long tail): Vindictive Triumph ("return"), Lich's Relic (reflexive "when you do": its targets
  are chosen when the reflexive trigger would go on the stack, so the only loss is the response
  window, CR 603.12), Living Library ("shuffles it into"), Solve for Disappointment ("target
  opponent"), Eardrum Rattler ("another"), Predictive Preparations (two targets), Hexhaven Dueling
  Arena (prepare).
- Ghalta the Immovable / the Unstoppable cost reductions and Traxos' "doesn't untap" are read
  from the text where they are used (played as printed).
- Loot, the Anomaly's negative-power damage is a rules bit (played).
- Necrodominance with "no maximum hand size" also in play: the larger size wins (timestamp order
  not modelled).
