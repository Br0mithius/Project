# The league opponents, from what each player can own (23 Dec 2026, SIM 72)

The eight opponents in `league_data/table.json` were stand-ins built from "any league card" (11 and 13
Dec), partly fitted to records. Checked against the trade log, 11 to 31 cards in each deck were
Foundations cards their player never picked, and Will's list held 5 of the 24 on-colour cards he is
known to have. This rebuild uses only cards each player can own. No engine change.

## What is known

- **Commanders and colours.** Will played Smaug, black-red, on 10 Dec (Brom, 23 Dec). The others are
  unchanged from the last session.
- **Every pick, purchase and trade-in, rounds 1-4** (`league_data/trades_through_round4.json`). No trade
  round or shop has opened since (26 Nov), and no session was played on 17 Dec.
- **Foundations and shop cards can only be picked or bought.** None of the 764 logged trade-ins is a
  Foundations card its owner had not picked first. So nobody owns Counterspell, Swords to Plowshares,
  Cultivate and the like: they never left the shop.
- **Which packs each player opened, roughly**: the sets of their trade-ins. Hobbit, except JD (Marvel)
  and Javi (both). Everyone opened three Reality Fracture packs on 10 Dec; packs opened on the day can't be
  used until the next session, so the lists here are for the next session, not for the recorded games.
- **The log has no gap.** Under the league's rules a card comes only from packs, picks, the shop, the
  skill tree or a paid reroll, and all but the packs are logged. The 11 auctions in rounds 1-4 were
  contested picks, and every winner has the card in the pick log. The bonus for a win is points, not cards.
  (Packs also hold a few bonus-sheet cards from outside the three sets: 7 of the 764 trade-ins. Ignored.)
  So cards seen in play but not in the log came from packs.
- **Seen in play**: Will's extra combats (Desert Were-Worm) and team double strike (Dáin Ironfoot),
  both Hobbit cards, and stacked equipment; Andrew's Hawkeye's Bow; Javi's Elves with white removal. No planeswalkers in any deck (Brom).

Known cards in each new deck:

- **Will** (seed 94): Arcane Signet, Bolt Bend, Chaos Warp, Crash Through, Desert Were-Worm, Dáin Ironfoot, Fake Your Own Death, Getaway Barrel, Goblin Plate Mail, H.E.R.B.I.E. Scout Unit, Heraldic Banner, Impact Tremors, Machinesmith Automaton, Red Hulk, Ronin, Shadow Stalker, Sol Ring, Stolen Stark Tech, Swiftfoot Boots, Undying Malice, Vibranium Energy Daggers, Whiplash, Vengeful Engineer.
- **Drake** (seed 2): Absorbing Man, Arcane Signet, Bite Down, Burnished Hart, Circuitous Route, Down in the Valley, Essence Scatter, Evolving Wilds, Fierce Empath, Flashfreeze, Garruk's Uprising, Grow from the Ashes, Imperious Perfect, Into the Roil, Ka-Zar of the Savage Land, Llanowar Elves, Mischievous Mystic, Mole Man, Moloid Master, Overrun, Pelakka Wurm, Primal Might, Prime Speaker Zegana, Primeval Bounty, Quakestrider Ceratops, Radagast of Rhosgobel, Rampaging Baloths, Refute, Silvan Reveler, Snakeskin Veil, Sol Ring, Springbloom Druid, Thornweald Archer, Trygon Predator, Voracious Greatshark, Warg Tactics.
- **JD** (seed 12): Arcane Signet, Basilisk Collar, Charming Prince, Chromatic Lantern, Command Tower, Disenchant, Divine Resilience, Fireshrieker, Hinterland Sanctifier, Inspiring Overseer, Make a Stand, Old Fat Spider Can't See Me, Opt, Ovika, Enigma Goliath, Propaganda, Roll-Roll-Roll-Roll, Sol Ring, Think Twice, Thorin Oakenshield, Ultron, Artificial Malevolence, Valorous Stance, Viv Vision, Teen Synthezoid.
- **Spencer** (seed 1): Boros Charm, Command Tower, Evolving Wilds, Exsanguinate, Garna, Bloodfist of Keld, Ghost, Spectral Saboteur, Hawkeye's Bow, Healer's Hawk, Hero's Downfall, Immersturm Predator, Llanowar Elves, Powerful Broker, Ruby, Daring Tracker, Sol Ring, Sower of Chaos, Spider-Man, To the Rescue, Stark Industries Executive, Take Up the Shield, Thrill of Possibility, Ultron Drone, Vampiric Rites, Widow's Bite, Wood Elves, Zombify.
- **Thomas** (seed 3): An Unexpected Party, Arcane Signet, Aurelia, the Warleader, Balin, Loremaster, Desert Were-Worm, Dwarven Shortsword, Fíli the Pathfinder, Ragged Short Spear, The Black Arrow.
- **Javi** (seed 99): Circuitous Route, Elvish Regrower, Felidar Retreat, Fynn, the Fangbearer, Imperious Perfect, Mister Hyde, Monster Within.
- **John** (seed 3): Ant-Man's Army, Ant-Man, Colony Commander, Dwynen's Elite, Hellcat, Undying Vigilante, Restorative Technique, Rite of Replication.
- **Andrew** (seed 7): Abrade, Arcane Signet, Arcanis the Omnipotent, Archmage of Runes, Balmor, Battlemage Captain, Blasphemous Act, Burst Lightning, Clinquant Skymage, Death to Our Enemies, Dictate of Kruphix, Dragon Mage, Echo, Perceptive Prodigy, Enigma Drake, Feldon's Cane, Gratuitous Violence, Hawkeye's Bow, Hawkeye, Young Avenger, Mischievous Mystic, Negate, Opt, Photon Blast Barrage, Pym Particles, Refute, Scrawling Crawler, Sol Ring, Super Intelligence, Sure Strike, Thought Vessel.

| known on-colour cards in the deck | Will | Drake | JD | Spencer | Thomas | Javi | John | Andrew |
|---|---|---|---|---|---|---|---|---|
| before | 5 of 24 | 16 of 40 | 17 of 22 | 4 of 25 | 6 of 9 | 4 of 7 | 1 of 6 | 14 of 33 |
| now | 21 of 24 | 35 of 40 | 22 of 22 | 24 of 25 | 9 of 9 | 6 of 7 | 6 of 6 | 28 of 33 |

## What is filled in (guesses)

- **The other cards**, drawn at pack rates (per pack 7.8 common, 3.9 uncommon, 1.25 rare, 0.25 mythic,
  from Brom's own packs) for the packs each player opened, less what they traded in, then built by
  `build_standin`. These are plausible cards, not cards we know they hold. Basics fill the mana base.
- **How many known picks make the deck**: 26 in 32, as in Brom's own Dec 17 list. Bought and seen cards
  always do.
- **Drake's "doubles toughness and gives trample"** is read as Overrun, which he drafted (+3/+3 and
  trample to the team). World War Hulk, the old guess, is a Marvel rare and he opened Hobbit packs.
- **Which draw of the packs**: 16 lists were screened for each player (140 for Will) and the one whose
  simulated win rate was nearest his real record was kept (Javi: the one with the most Elves), so the records are in-sample
  (`CALIBRATED_THROUGH` moved to 23 Dec). Records are small, so each was first pulled toward 25%.

## Strength

`baseline`, 16,000 games, random pods of the nine decks, nobody singled out, SE about 0.5. Seeds 45010
(before) and 45014 (now), neither used for choosing.

| | real record | target | before | now |
|---|---|---|---|---|
| Will | 5 of 10 | 28 | 50.1 | 15.6 |
| Drake | 3 of 10 | 23 | 26.0 | 33.0 |
| JD | 3 of 10 | 23 | 24.5 | 25.7 |
| Javi | 2 of 8 | 21 | 9.5 | 18.1 |
| Andrew | 2 of 10 | 19.5 | 15.2 | 17.2 |
| Thomas | 2 of 10 | 19.5 | 14.5 | 15.6 |
| John | 0 of 6 | 16 | 22.7 | 15.5 |
| Spencer | 0 of 9 | 14 | 12.2 | 12.8 |
| Brom (Dec 17 list) | 3 of 8 (older list) | | 50.2 | 71.0 |

Brom's Dec 17 list (`pod_compare`, 6,000 games a cell, SE about 0.6; seeds 45011/45012 before, 45015-45017
now):

| table | the bots focus on | before | now |
|---|---|---|---|
| his table mix (`brom_top_table.tsv`) | Brom (1.3, the default) | 20.3 | 45.2 (44.0 over 4 seeds) |
| | nobody | 37.1 | 66.4 |
| | Will | 48.3 | 73.2 |
| Will, Will, Drake | Brom (1.3) | 12.4 | 36.3 |
| | nobody | 24.3 | 63.1 |
| | Will | 29.8 | 67.5 |
| **stress test** (`stress_table.tsv`) | Brom (1.3) | | 23.2 (22.7 over 3 seeds) |
| | nobody | | 39.0 |
| | Will | | 46.8 |

The reviewer replayed these on fresh seeds: 42.9, 43.8 and 44.2 on the table mix and 21.9 and 22.9 on the
stress test (`pod_compare` 48001-48005), and league-wide Brom 69.4, Drake 34.9, JD 26.1, Will 14.6 (`baseline`
48006, 12,000 games). With the SIM 71 rules in as well: 43.6,
43.8 and 43.0 on the table mix, 22.3 and 23.5 on the stress test (45020-45024), so nothing moved.
**Quote about 44 and 22.**

## The gap that is left: Will

**No list Will can own gets near his record.** The best of 140 confirmed at 16.5% (1,920 games); with his
known picks optional, the best of 70 reached 19.9%. At 16.5%, winning 5 or more of 10 happens about 1.5%
of the time. The old list reached 50% with cards he does not have. What it could be:

- **Play: a small part at most.** Card by card (`card_play`, 3,000 games) the bot plays the deck
  sensibly: Were-Worm, Dáin and the Equipment are cast 89-99% of the time they are drawn, though it holds
  Bolt Bend, Undying Malice and Fake Your Own Death in most games. An experimental look-ahead bot (not on
  main; commit 62cf854b, quick setting) was tried on the new lists. When all four players look ahead, Will
  does no better: 14.2% against 16.0% (`baseline` seed 45018, 1,000 games, SE about 1.7 each). When only
  Will does, he gains 7.0 ± 2.4 points at the next table and none against the peer field (`policy_ab` seed
  45019, 300 games each). So he closes the gap only in part, and only if he plays much better than the rest.
- **Pack cards we can't see.** Of 140 random draws none came close, so it would take unusual luck.
- **The format.** The recorded games were played with smaller decks, before 75-card singleton.
- **Luck.** Ten games.

Any figure with Will at the table is therefore probably too kind to Brom: read 44% as the upper side of an
estimate, not a forecast. Brom's 3 of 8 is weak support for it (eight games, older lists). Drake, at 33%, is
above his target but within what 3 of 10 allows.

## The stress test

`research/tools/pods/stress_table.tsv` seats a stronger Will and Drake (the old lists, which hold cards they
do not own) with JD, Javi or Thomas. In the new field they win 58% and 38% (`baseline` seed 45014, 8,000
games). **A change to Brom's list should hold on both tables**: the realistic one, and this one in case the
realistic decks understate Will. It is a test of robustness, not a picture of his table.

The default focus on Brom (1.3) is unchanged. It was set against the old table.

## Not covered

- `data/peer_field.txt` (the twelve tuned field decks) is untouched: it stands for strong decks in
  general, not for these players.
- Rebuild after the next trade round: refresh the trade log, then `research/tools/standins/evidence_decks.py`.

## Reproduce

`cargo build --release --example build_standin`, then for example
`python3 research/tools/standins/evidence_decks.py . /tmp/out 94 94 Will`. Seeds are in the list above; all
eight files come out identical. Selection screens: `pod_compare` seeds 45002-45009 and 45013.
