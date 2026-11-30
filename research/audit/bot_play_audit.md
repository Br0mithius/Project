# Bot play audit from game logs (30 Nov / 1 Dec)

How: `sim_log` games with the deck as P0 against Drake (P1), Will (P2), JD (P3): 40 games
each of the Session 5 list, the Session 6 list, and three copies of Session 5 with the
trade targets swapped in (A: Sanguine Indulgence, Plunder the Trollshaws, Decoy Ploy, Call
Damage Control, River's Rebuke; B1: Smaug, Drogskol Reaver, Finale of Revelation, Head of
the Hunt, Riddles in the Dark, Confiscate; B2: Too Evil to Stay Dead, Self-Reflection,
Think Twice, Propaganda, Inside Information, Mazemind Tome). Each card's log lines were
compared with its text (data/cards.json) and `probe_cards`. Numbers are "cast in N of M
games it was seen in hand" unless said otherwise. The Thanos seat wins 35-38 of 40 of
these games, so the opponents' seats are seen mostly losing.

Verdicts: OK / MISPLAY / RULE ERROR / NOT SEEN; FIXED names the commit.

## Fixed

| Card | What | Evidence | Commit |
|---|---|---|---|
| Drogskol Reaver (and any "whenever you gain life") | RULE ERROR, over-played: a lifelink creature damaging several things at once gained life once per thing; Thanos double-blocked drew two cards | dB1 R16: "P0 gains 1 / P0 gains 5 [combat: Thanos]" then three Reaver draws (two events) | d8a56f8 |
| Riddles in the Dark, Curator of Destinies | RULE ERROR, over-played: resolved as "the best nonland card of the top four, twice" (two best of eight cards, lands sifted to the bottom); now two piles, the lesser pile kept. MISPLAY: rated a flat 0.6, under every one-card cantrip: cast in 10 of 24 games, now 15 of 24 | options "Riddles in the Dark v0.6 c3" beside "Visions of Villainy v2.8 c2" | d8a56f8 |
| Too Evil to Stay Dead | MISPLAY: never cast with teamwork (0 of 13 casts; "v0.0" in 173 option rows while only big creatures were in the graveyard). Now valued and cast with teamwork when it reaches a clearly better creature: 9 of 17 casts (Thor, Doctor Doom, Captain Marvel, Arbiter of Woe) | "resolves Too Evil ...: choose target creature card ... mana value 4 or less" on every cast | d8a56f8 |
| Self-Reflection (Electroduplicate, Rite of Replication, Chandra, Extravagant Replication) | RULE ERROR, over-played: a token copy of our own legend ignored the legend rule (two Zetalpas, two Thanoses). MISPLAY: rated a flat 0.5 whatever it copied: cast in 7 of 26 games | dB2 R16: "Thanos token 4/4" then "attacks with ... Thanos 8/8" | 813d132 |
| The Mind Stone (any blink) | MISPLAY: blinked Web Up / Stasis Snare / Celebrate to exile the same permanent again in 14 of 30 such blinks (55 blinks in 40 games); a blink now counts an exile-until permanent only for a better catch | s5: "Web Up -> exile ... + Drakuseth enters ... Web Up exile targets Drakuseth" three turns running | 52d65ba |
| Undying Malice, Fake Your Own Death, Divine Resilience, Take Up the Shield, Valorous Stance (Will, JD) | MISPLAY in the answer to our deck: protection was only cast in answer to a target, never to a board wipe (Thanos's power-up, Fumigate): Fake Your Own Death cast in 9 of 53 games, Undying Malice 2 of 41. Now each other player saves their best creature from a wipe (`MSH_WIPE_PROTECT`, 0 = off) | stats of seats 2 and 3 over 120 games | 52d65ba |
| Nick Fury, Agent of S.H.I.E.L.D. (JD's commander) | MISPLAY: his power-up was never an option - 0 activations in 120 games, 488 casts. The "save the power-up for a real effect" default of 30 Nov (measured on Thanos) holds every commander's power-up worth under 8 points, and Fury's (two counters and a Hero/Equipment/Vehicle from the top seven) never reaches 8. The hold now applies only to a power-up that removes something | no "Nick Fury ...: {w}{u}{b}{r}{g}" in any P3 options line | 90c9c96 |

After the fixes (the same 80 games of the two lists): the Thanos seat wins 31 of 40 with
each list (was 38 and 35); Nick Fury powers up 134 times; a protection spell answers a wipe
14 times (Undying Malice 6, Fake Your Own Death 4, Divine Resilience 4); the Mind Stone
re-exiles the same card in 1 of 10 exile-enchantment blinks.

Slot tests after the fixes (6,000 games each, win-rate points; Session 5 against Thought
Vessel, Session 6 against HULK SMASH!):

| Card | Session 5 | Session 6 |
|---|---|---|
| Plains (a blank for comparison) | -0.03 +- 0.40 | +0.49 +- 0.41 |
| Decoy Ploy | +0.24 +- 0.41 (table -1.03) | +0.45 +- 0.38 (table -0.18) |
| Sanguine Indulgence | +0.68 +- 0.41 (table -0.45) | - |
| River's Rebuke | +0.48 +- 0.43 (table -1.18) | - |
| Riddles in the Dark | -0.76 +- 0.41 | +1.38 +- 0.39 (table +1.67) |
| Too Evil to Stay Dead | +0.57 +- 0.41 | +0.78 +- 0.39 (table +1.23) |
| Drogskol Reaver | -1.17 +- 0.42 (table +0.35) | +0.79 +- 0.40 (table +1.97) |
| Self-Reflection | +0.42 +- 0.40 (table -0.82) | +0.94 +- 0.38 |

Self-Reflection, second fix (this commit's parent run measured it at -2.69 and -1.61): rated
by what it copies, the bot copied its own powered-up Thanos in 25 of 33 casts - the
commander went to the command zone under the legend rule and a token stayed. A copy of our
own legend now counts only its arrival again, a copy of the commander nothing: it copies
Doctor Doom (two more Doombots), Arbiter of Woe, Massacre Wurm, Cloudblazer.

## Reported, not fixed

- Finale of Revelation (X spell: the other audit's class). Cast in 17 of 19 games; X = 1 or
  2 in 6 of 17 casts (average X 3.9). Three of those are the power-up deck's "draw first"
  bonus (+50 to any draw act in rounds 1-6) taking it at X = 1 on turn 4 ("Finale v52.7 c3").
  One had 5 mana and only X = 1 offered: a Surveillance Room ({1},{T}: any colour) was
  needed for the second {U}, and the X sizes offered did not include X = 2. The X >= 10 mode
  resolves as printed (X = 12: shuffle, draw, untap five lands, Thor dealt 14).
- Decoy Ploy: resolves as printed, but cast in 3 of 22 games (v0.0 in 261 of 280 option
  rows: the lists have 3-4 Heroes and 2-3 Villains that can be in the graveyard). In the
  current Session 5 list against Thought Vessel it measures +0.12 +- 0.56 (3,000 games), a
  Plains in the same slot +0.52 +- 0.57: its recommendation is the value of cutting the
  weakest slot, not of the card.
- Sanguine Indulgence: resolves as printed (cost {B} after 3+ life gained: 5 of 15 casts).
  Minor: cast before combat at full cost on turns when the lifelink attack would have made
  it {B} (4 of the 10 full-price casts had 2 or less mana left).
- Flash and instants are played at sorcery speed in our seat: Stasis Snare 0 of 23 casts at
  instant speed, Captain Marvel 0 of 21, Rapid Rescue 0 of 18, Head of the Hunt 0 of 13.
  By design for flash creatures (measured); for Stasis Snare it also means small targets
  (Llanowar Elves, Thornweald Archer) and commanders (Nick Fury 2/1 twice, Smaug three
  times: the commander goes to the command zone and the Snare holds nothing).
- Thanos cast and power-up after combat when he is in hand or the command zone with
  attackers on board (seen with a returned-to-hand Thanos): a wipe before combat would
  clear blockers. General cast-timing rule, not changed.
- Doc Samson's mana is fixed at 3 a tap in `probe_cards` ("3 at a time"); with counters on
  him it should be his power. Not seen to matter (he gets few counters).
- Propaganda: the tax is paid and never broken (0 attacks with too little mana in 185
  opponent turns), attackers at P0 fall from 0.21 to 0.13 a turn. The bots pay attack taxes
  before casting spells (P0 paid 6 to attack with three into JD's Propaganda and left
  Zetalpa in hand): its +5 is partly how willingly bots pay, as TRADE_TARGETS already says.
- The table decks lose 35-38 of 40 games to the Thanos seat in these logs, and send 0.27
  attackers a turn at it.

## Owner's lists (Session 5 and Session 6), 40 games each

| Card | Verdict |
|---|---|
| Thanos, the Mad Titan | OK. 137 casts / 101 power-ups in 40 games; discount {C}{U}{G} the turn he enters, full cost later, tax counted, from hand without tax; parity chosen by value ("odd nets 25.8, even nets 15.5"); deathtouch damage split 1 a blocker. See timing note above |
| Captain Marvel, Earth's Protector | OK. 20 of 22; power-up 16 times (cast + power-up for 7 offered as one option) |
| Red Hulk | OK. 16 of 22 (6 mana, competes with Thanos); enrage once per damage step, damage = counters, sensible targets |
| Arbiter of Woe | OK. 8 of 18: value drops with the creature it must sacrifice (never the commander); by design |
| Avengers: Under Siege | OK. Chapters I/II/III 27/24/20; II spares Villains, damage stays for Massacre Wurm's -2/-2 |
| Visions of Villainy | OK. 32 of 33, cost {1}{B} with a Villain |
| The Mind Stone | Harnessed in 13 of 23 games; blink target FIXED (above); blinks Thanos to re-arm the power-up, Doctor Doom for Doombots |
| Web Up, Stasis Snare, Celebrate the Mountain-king | OK as printed (returns on leaving, our own card freed from JD's Celebrate); see flash note |
| Murdock's Crusade | OK. 21 of 26; teamwork (both modes) once, only with a target for each |
| Rapid Rescue, Cloudblazer, Futurist Forge, Political Triumph, Doctor Doom, Massacre Wurm, Thor, Storm, Zetalpa, Vampire Nighthawk, Attercop, Stony-Voiced Goblins, She-Hulk, Sol Ring, Arcane Signet, Thought Vessel | OK as printed. Thor's damage uses the spell's mana value with X (14 for Finale X=12) |
| Fumigate | OK. 14 of 22; cast on our own board only when the table's is far bigger (v111 against 20 creatures; negative otherwise), life gained per creature |
| Beorn's Hospitality | OK. 16 of 24; counter on the best creature, becomes a Bear 7 times |
| Dáin, Lord of the Iron Hills | OK. Attackers at P0 0.27 a turn without him, 0.14 with him |
| Villainous Hideout, Baxter Building, Avengers Tower, Surveillance Room, life lands | OK. 29 / 30 / 21 activations in 40 games, with spare mana only |
| Session 6: Doc Samson, HULK SMASH!, Rage into the Valley, Kree Sentinel, Panther Pounce | OK. Samson's extra counter seen (Thanos 7/7 after the power-up); Kree Sentinel cycled 5 times, cast 10; Panther Pounce mostly a 1-mana Clue |
| Alien Invasion | NOT SEEN (not in either list) |

## Trade targets

| Card | Verdict |
|---|---|
| Sanguine Indulgence | OK (15 of 25); minor timing note |
| Plunder the Trollshaws | OK. 21 casts + 14 flashbacks (two cards, exiled) |
| Decoy Ploy | OK as printed, nearly never castable: over-stated (above) |
| Call Damage Control | OK. 23 of 23 |
| River's Rebuke | OK. 22 of 28, the strongest board, tokens gone, commanders to hand |
| Mazemind Tome | OK. 21 casts, 50 draws, exiled for 4 life 5 times; used whenever 2 mana is spare |
| Smaug, Wicked Worm | OK. Treasures = opponents' artifacts (2-8), draw trigger only on Treasure mana (26 times) |
| Drogskol Reaver | RULE ERROR FIXED (over-drawing); 13 of 25 (7 mana) |
| Finale of Revelation | OK as printed; small X reported |
| Head of the Hunt | OK. 13 of 19, 67 Wolves; always cast in our own turn |
| Riddles in the Dark | RULE ERROR and MISPLAY FIXED |
| Confiscate | OK. 17 of 24, takes the best permanent, ward paid |
| Too Evil to Stay Dead | MISPLAY FIXED |
| Self-Reflection | RULE ERROR and MISPLAY FIXED |
| Think Twice | OK. 20 casts + 16 flashbacks |
| Propaganda | OK (above) |
| Inside Information | OK after the 30 Nov fix: X from 1 to 13, all the mana |

## The table (seats P1-P3 over 120 games)

| Card | Verdict |
|---|---|
| Tatyova, Benthic Druid (Drake) | OK. Cast in every game (349 casts), landfall draws |
| Smaug, Wicked Worm (Will) | OK. 380 casts in 120 games |
| Nick Fury (JD) | MISPLAY FIXED: power-up never used |
| Fake Your Own Death, Undying Malice, Divine Resilience, Take Up the Shield | MISPLAY FIXED: no answer to a board wipe |
| Bolt Bend (Will) | Cast in 3 of 43 games: needs a single-target spell or ability aimed at Will; our deck's removal is mostly mass. Not a misplay |
| Circuitous Route (Drake) | 26 of 60: ramp passed over late; not looked into |
| Garruk, Veiled Butcher (JD) | OK: exile replacement on opponents' creatures seen working with deaths, wipes and sacrifices |
