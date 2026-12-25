# Research log

Results that decisions rest on, with how each was measured. Win-rate points; ± is one
standard error; "paired" = every variant plays the same opponents, seats and shuffles.
The referee (`optimize::Opponents::standard`): the real next table 30%, the peer field 70%.

## Method rules (learned the hard way)

- One referee for everything. Card values used to be measured against the peer field only
  while decks were judged on table 30% / field 70%; the builder ranked on one objective and
  was graded on another.
- Screen on one set of games, confirm on fresh ones. Never ship on the screen.
- A builder change must pass **both** `builder_gate` (auto-build within 0.5 points of the
  playtest-tested deck from the real pool) and `builder_bench` (no worse over 22 commanders
  x 2 pools). "Playtests only, no noise discount" won the benchmark by +3.4 and lost 4.2
  on the real pool: it swapped 40,000-game values for 800-game flukes.
- A value is only as good as its game count. 800 games is ±1.1 points; cards half a point
  apart need 8,000+.
- Tools must load data the way the app does (`db.attach_ratings`, `league::app_rules`).
  Seven tools built decks without measured values and "found" a weak five-colour builder.
- A struct field added without a serde default silently made every saved rules.json fall
  back to default rules. Loading now warns, and a test loads an old file.

## Engine bugs found

- Alien Invasion fired at every player's combat ("attacks each combat if able" matched the
  whole text). Measured +4 to +5 with the bug, −0.4 without. Fixed 2026-11-27; trigger
  phase and whose-turn are read from the trigger clause only.
- Sweep of 316 cards (deck, pool, all opponents) on 2026-11-27: no further bug; commanders
  Ramos, Dwalin and Smaug verified in game logs.

## Findings

- **CHUMP_OPEN at SIM 28 (12 Dec).** Adopting the pilot's "a chump-only block doesn't halve
  the race" lowers Thanos as hero by about 0.6-0.9 points (20k: S5 31.74 -> 31.14, 75 26.35
  -> 25.70 on seed 16; reviewer seed 9301 30.59 -> 29.72) because every opponent seat plays
  the stronger rule too; Thanos's own one-seat gain is +0.07 (seeds 99201-99208) and a seat
  that drops the rule loses about 0.10. Builder gate flat (seed 910: -0.16 -> -0.13).

- **Removal timing.** Holding instant removal for attackers or end of turn: −0.24 ± 0.14
  (−0.68 vs the table). Killing a creature in response to an Aura/equip/trick: 0.00 ± 0.01;
  in 421 windows over 200 games the seat never had removal and mana together. Both off.
- **Synergy.** Of 29 archetypes' best decks, on-theme packages are worth the sum of their
  cards (interaction within noise) except Plans (+1.4 ± 0.6). Tribal packages: none.
  The Thanos deck's packages: no interaction; its six fliers are worth +21.5 points.
- **Archetype strength** (realistic pools, 3,000 games): stax-lite control 29%, teamwork
  25%, lifegain and reactive control 21%; tribal and engine decks 6-9%. The commander
  matters as much as the archetype (13% to 51% within stax-lite).
- **Copies.** Each copy of Visions of Villainy is worth +1.1 to +1.4, each Web Up +1.4.
- **Colour packs** beat the plain auto-build only for a few commanders (Nick Fury GWU
  +9.3); the optimiser races them and switches only on a win.
- **Thanos, Session 5 list** (league_data/decks): +3.45 ± 0.22 over the earlier plan;
  Alien Invasion out for Rapid Rescue +2.22 ± 0.13; HULK SMASH! + Mountain out for Arbiter
  of Woe + Swamp +0.43 ± 0.17 (twice); Murdock's Crusade stays (cutting it −0.6 to −1.0).
- **Dependable Quinjet** measures +1.3 in the simulator: the bots crew it more freely than
  a person would. A known simulator bias; it is on the never-use list.

## Known weak points (2026-11-27 audit)

1. Nothing is calibrated against real games (2 logged). Log every game.
2. Opponent decks are reconstructions (John and Javi low confidence).
3. 1,546 of 1,649 value rows are 800-game measurements against the old peer field.
4. The gate has one golden deck; it measures consistency with the simulator, not truth.
5. The refine stage of auto-build screens on 800 games: too few to find 1-point swaps.

## 2026-11-27: value-nominated swaps

The pool's precise values (12,000 games per opponent set) nominated four swaps the
optimiser's own search had not found. On the tested Session 5 list, 30,000 games, then
40,000 fresh ones:

- Hero's Downfall -> Attercop +0.95 ± 0.15 (table +0.63, field +1.09)
- Kang -> Panther Pounce +0.40 ± 0.15 (table +0.36, field +0.42)
- Undercover Skrull -> Kree Sentinel +0.51 ± 0.16 (table −0.21, field +0.83)
- Massacre Wurm -> Beorn's Hospitality +0.05 ± 0.15 (table −0.61, field +0.33)
- the first two together, fresh games: **+1.33 ± 0.17** (table +1.18, field +1.40)
- all four, fresh games: +2.44 ± 0.20 (table +0.84, field +3.12)

The list takes the first two: they win against both opponent sets, and against the real
table they beat all four. Lesson for the refine stage: nominate swaps from precise values
and spend the games on those, rather than screening everything on a few hundred games.

Builder gate after the peer field was regenerated: the draft is −1.17 ± 0.29 (Session 5)
and −2.12 ± 0.28 (Session 6) behind the tested lists; the refine stage brings Session 5
to −0.49 but takes 17 minutes. Two attempted draft fixes (trying each bench card in the
upgrade pass; treating precisely measured jobless cards as non-filler) did not close the
gap and were not shipped.

## 2026-11-28: do the bots over-respect blockers?

The attack AI drops attackers that would die to a predicted block and re-plans; a blocker
that kills safely moves to the next attacker, so one good blocker can stop a whole wide
board. Letting groups attack and accept their losses (`exp::WIDE_SWING`) **lost** for the
seat doing it: Drake's tokens −0.16 ± 0.07, Javi's elves −0.13 ± 0.07, Thanos −0.21 ± 0.08
(20,000 paired games). In a four-player game the caution wins. Left off.

With every seat swinging wide (`MSH_AI_EXP=16`, opponents who attack through blockers):
Hero's Downfall -> Attercop is still +0.80 ± 0.15 (table +0.45; with cautious bots +0.95,
table +0.63); both list swaps +1.07 ± 0.19 (table +0.46; cautious +1.33, table +1.18).
Defensive creatures are worth less against players who ignore blockers, but the swaps hold.

Deathtouch stacking: Attercop and Vampire Nighthawk are each worth the same with or
without the other (interaction +0.01 ± 0.21); a fourth deathtoucher (Ravening Warg) is
worth +0.55 to +0.80 because it is a weaker card, not because of overlap.

## 2026-11-28: Session 6 (singleton) list, value-nominated swaps

30,000 games each, then 40,000 fresh for the combinations:
Kang -> Panther Pounce +0.96 ± 0.15 (table +0.47); Super Villain Lockup -> Beorn's
Hospitality +0.91 ± 0.14 (table +0.89); Hero's Downfall -> Attercop +0.83 ± 0.15 (table
+0.69); Undercover Skrull -> Kree Sentinel +0.79 ± 0.15 (table −0.09, field +1.17);
Iron Man -> Mortify −0.54 ± 0.14 (rejected: a higher single-card value did not survive
the playtest). Three swaps together +2.62 ± 0.18 (table +2.29); all four **+3.44 ± 0.20**
(table +2.11, field +4.01). The list takes all four: the fourth is flat at the table
within noise and worth +1.25 against the field. (Rule: a swap is taken unless it is
clearly worse at the real table - more than one standard error.)

## 2026-11-28: Alien Invasion - a card to grow into

- Manual play let "attacks each combat if able" creatures stay home (fixed): the Aliens
  piled up as blockers, which made the card look far stronger at the table than it is.
- Head to head in Rapid Rescue's slot (Session 5 list, 20,000 paired games): -2.36 ± 0.19;
  with every seat casting engines early (EARLY_ENGINE) -2.30 ± 0.19.
- 3,000 logged games against Drake, JD and Will (deck wins 67%): cast by round 4, 28 of 31
  won (90%); rounds 5-6 64%; 7-9 69%; never drawn 65%. In hand by round 4 it was castable
  by round 5 in a third of games: {1}{R}{R}{G} against about ten red sources is the limit,
  not the bot's timing. Small sample, and a hand with that mana is a good hand anyway.
- Decision (with Brom): not in the current list; re-test with the red sources when the
  pool gains fixing (Session 5 packs, Dec 3). Refine at 20,000 games per swap did not pass
  the gate either (S5 -0.98, S6 -0.78, 11-14 minutes): stays at 6,000.
- EARLY_ENGINE on our seat, current Session 5 list: +0.20 ± 0.08 (20,000 games); to confirm.
- EARLY_ENGINE confirmation (30,000 games): S5 +0.15 ± 0.07, S6 -0.07 ± 0.06, Drake -0.05,
  Will +0.09, JD +0.02. Not general: stays off.
- Brom's own list against the tested Session 5 list (30,000 paired games): -4.59 ± 0.25
  (table -6.38). Parts: Alien Invasion + two Mountains for Rapid Rescue, Plains, Swamp
  -2.45; Mortify for the third Visions -0.78; Iron Man for Panther Pounce -0.43; HULK
  SMASH! for Attercop -0.36; She-Hulk for Doc Samson -0.18 (table -1.17); the two
  Mountains alone -0.05.

## 2026-11-28: bot self-review by brute force (first run)

`examples/bot_regret`: 300 bot-against-bot games (Session 5 Thanos list against the eight
opponent decks, seats rotated), 8 sampled decisions a game, every option tried with the bot
playing on; screen 24 play-outs, points with a 15-point gap confirmed on 160 others
(`research/data/bot_regret_thanos_300.tsv`). 92 of about 2,400 sampled decisions had an
option clearly better than the bot's (gap >= 10 points and 2 standard errors):
- attacks: sending everything at one player beat the bot's attack 20 times (mean gap 30),
  not attacking 8 times (30);
- main phase: passing first (playing after combat) 20 times (26); another land first 15
  times (24-41);
- targets and yes/no choices 26 times.
One 90-point case checked by hand (game 257, round 8): reproduced, 2 of 60 against 56 of
60. The bot paid for a commander that got countered with its red sources and could not
cast Red Hulk; with the other land it did, kept a blocker home, and survived the next
attack. Positions like this are knife-edge, so single gaps are large; the patterns need
more games and other decks before any rule changes.
- CORRECTION to the first run: the libraries were reshuffled after the decision, so a line
  that drew cards that turn drew the recorded game's cards in every play-out and the
  others random ones; listing only the cases where an alternative beat the bot turned that
  noise into findings ("pass first" above all). The reshuffle now comes right before the
  decision, and `bot_regret` writes every option of every sampled point (`GAP=0`: no
  selection), so a kind of choice is rated by its average over all positions. The table
  above is not to be used; rerun pending.

## 2026-11-28: bot self-review, corrected method, 40 life (first unbiased result)

534 bot-against-bot games (Thanos Session 5 list, Drake's and Will's decks as the reviewed
seat, the other decks as opponents), 5,299 decision points, 18,796 options, 30 play-outs
each, libraries reshuffled before the decision, every option kept
(`research/data/bot_review_40life_*.tsv.gz`). Average gain of each kind of alternative over
the bot's own choice, in win-rate points:

  attack: none                         +1.2 ± 0.3   (751 decisions)
  response: pass                       +0.2 ± 0.4
  main: play this land first           -0.1 ± 0.2
  attack: everything at one target     -0.3 ± 0.2
  block: none                          -0.8 ± 0.4
  main: pass (cast after combat)       -0.8 ± 0.2   (the first run's "pass first" was the artifact)
  other targets / yes-no / none        -1.0 to -1.2

So the bot's choices beat every blanket alternative except one: NOT ATTACKING. Where the
bot attacked (675 decisions) staying home was +1.3 ± 0.3:
  by deck:   Thanos +2.3 ± 0.4, Will +2.1 ± 0.7, Drake -2.2 ± 0.7 (the token deck should attack)
  by round:  1-4 0.0 ± 1.1, 5-7 +2.0 ± 0.6, 8-10 +3.4 ± 0.6, 11+ -1.5 ± 0.5
  by size:   1 attacker +1.7 ± 0.5, 2-3 +1.7 ± 0.5, 4+ -0.8 ± 0.6
Reading: slower decks lose games by making small attacks in the middle rounds; going wide,
and attacking late, is right. To do: read logs for why (tapped blockers and the crack-back,
or drawing the table's attacks), then a rule tested with `policy_ab` on several decks.
These games were on the rules before the audit fixes; rerun after them.

## 2026-11-28: first bot rule from the self-review - no small attacks in the middle rounds

Rule: in rounds 5-10 an attack with one to three tapping attackers that can't kill a player
is not made (vigilance and must-attack creatures still go). `policy_ab`, only that seat
changed, 12,000 paired games each (`research/data/hold_mid_policy_ab.txt`):
Thanos list +1.98 ± 0.35 (table +2.64), Will +1.50 ± 0.25, Drake +1.32 ± 0.16, JD
+1.27 ± 0.29, Andrew +1.04 ± 0.14. Tuning on 8,000 games (`hold_mid_tuning.txt`): rounds
4-10 and up to five attackers the same; rounds 5-12, 3-14 and up to two attackers worse;
every round (1-99) -2.4 for the Thanos list. On by default; `ai::exp::NO_HOLD_MID` (64)
turns it off for a seat. Next: with every seat holding, does a seat that stops holding
lose? Then the self-review again on the new bots.

Card audit: 424 in-play cards reviewed against printed text and Scryfall rulings by six
reviewer agents, 76 findings; two fixer agents fixed 67 (suite 274 -> 343 tests), 7 not
fixed (Shuri, Absorbing Man, Fishing Pole, Theorist's Proxy, Ronin, Captain America's
player hexproof, Wiccan's bot choice), 2 not engine bugs (Surveillance Room already
worked; Affectionate Indrik is a bot choice).
- Stability of the hold rule. With every seat holding, a seat that stopped holding GAINED:
  Thanos +1.81 ± 0.35, Will +1.00 ± 0.25 (Drake -0.35, JD -0.15): holding only pays when
  the table punishes tapped creatures. Refinement: a small attack the defender cannot
  block at all still goes. With every seat on the refined rule, stopping no longer gains
  (10,000 paired games): Thanos -0.38 ± 0.34, Will -0.09 ± 0.24, Drake -0.61 ± 0.15, JD
  +0.11 ± 0.27. The refined rule is the default. Lesson for every bot rule from here: test
  it one seat at a time AND with every seat using it.

## 2026-11-28: self-review rerun on the new bots (hold rule on, audited rules, 40 life)

360 games (140 Thanos list, 110 Drake, 110 JD as the reviewed seat), every option at every
decision, 30 play-outs each, no selection (`research/data/bot_review_r3_*.tsv.gz`). Average
gain of each class of alternative over the bot's own choice, win-rate points:
no attack -0.53 ± 0.42 (rounds 5-7 +0.73 ± 0.43, 8-10 +0.71 ± 0.91, 11+ -2.58 ± 0.90; it
was +1.2 ± 0.3 before the rule), a different attack -1.73 ± 0.34, no blocks -2.76 ± 1.04,
pass in main phase -0.96 ± 0.20, a different land/spell first -0.03 ± 0.15, "none" on an
optional choice -1.31 ± 0.53, a different pick on a choice -0.88 ± 0.14, pass instead of
responding +0.06 ± 0.06. No class of alternative beats the bot any more; the hold rule
used up the one pattern this coarse split could see. The next patterns need finer
features (which attack, which target) or far more games per class.

## 2026-11-28: pool values and swap pass at 40 life (Session 5 list)

Pool re-measured in the tested Session 5 list, 3,000 games a card, audited rules, hold-rule
bots, 40 life (`research/data/pool_values_40life_s5.tsv`). Nearly every card measures
higher than at 30 life; bench cards Beorn's Hospitality +3.0, She-Hulk +2.8, Kree Sentinel
+2.3 now rate above much of the deck; Alien Invasion +1.7 (was -0.4); Undercover Skrull
+0.2 and Doc Samson +0.6 are the bottom of the deck.
Slot tests, 6,000 paired games (`swap_pass_40life_s5.txt`): for Skrull, She-Hulk +1.84 ±
0.40, Beorn's +1.61, Pet Avengers +1.50; for Doc Samson, Beorn's +1.67 ± 0.40, Pet Avengers
+1.33; nothing beats Rapid Rescue (Alien Invasion -1.29 ± 0.39, was -2.36 at 30 life).
Confirmation on fresh games, 10,000: She-Hulk + Beorn's +1.94 ± 0.38 overall but table
-0.59 ± 0.46, peer field +3.03 ± 0.50; Pet Avengers + Beorn's +2.05 ± 0.37, table +0.24 ±
0.45, peer field +2.83. The gain is against the peer field only; against the real table
(Drake, Will, JD) the swaps are a wash. List not changed.
- Session 6 list, same method (`pool_values_40life_s6.tsv`, `swap_pass_40life_s6.txt`; the
  slot tests ran on a 50/50 build, recombined here at 30/70): nothing clears two standard
  errors except She-Hulk for HULK SMASH! at +0.75 ± 0.38 (table +2.02, field +0.20). Second
  fresh-games check of the Session 5 pairs: Pet Avengers + Beorn's +1.39 ± 0.38 (table
  -0.39), She-Hulk + Beorn's +1.56 ± 0.38 (table -0.57); Alien Invasion for Rapid Rescue
  -1.35 ± 0.30 (table -2.47). Lists unchanged until the peer field is rebuilt.
- Referee weighting: tried 50/50 at the owner's request, back to 30/70 the same hour when
  the numbers showed the peer field is the stronger opposition (tested list wins 62% vs
  the table stand-ins, 39% vs the field).
- SIM_VERSION 4: values measured at 30 life / before the audit / before the hold rule stop
  counting. Whole-database re-measure and a rebuilt, tuned peer field follow.

## 2026-11-28/29: peer field rebuilt and tuned

Whole database re-measured at 40 life (1,183 cards, SIM_VERSION 4, shipped). New field
(`peer_field_real`, 282 commander builds from realistic pools, top 12 against the real
table, two per archetype): King T'Challa, Bard King of Dale, Kwia, Bard the Bowman,
Vraska, Thanos, Black Widow, Elenda, Jane Foster Thor, Storm, Bifur, Bilbo. Each then
tuned inside its own pool against the table and the rest of the field (`tune_peers`,
REFINE effort, final check on fresh games; log `research/data/peer_field_rebuild_2026-11-28.txt`):
T'Challa kept, Bard KoD +4.3, Kwia +7.2, Bard the Bowman no change, Vraska +5.6, Thanos
+5.5, Black Widow +5.4, Elenda +2.9, Jane Foster +15.6, Storm +4.3, Bifur +6.5, Bilbo +8.2
(all ± 0.2-0.3). First drafts were 3-8 points short of what their pools allow.
Builder faults this shows: the Voltron draft left out Sol Ring and The Mind Stone (+9.1);
Felidar Retreat, Evil's Thrall, Dáin were swapped in again and again.
Card values in the shipped table were measured against the OLD field.
- Session 5 list against the new field (`s5_vs_new_field.txt`, 8,000 paired games): base
  win rate 24% against the field (39% against the old one), 63% against the table.
  She-Hulk + Beorn's Hospitality for Undercover Skrull + Doc Samson: +1.68 ± 0.39 (table
  +1.27, field +1.85). Three independent sets of games now: overall +1.94, +1.56, +1.68;
  table -0.59, -0.57, +1.27 (a wash); field positive every time. Swaps taken into the
  tested Session 5 list. Alien Invasion for Rapid Rescue -0.73 ± 0.31 (table -1.11).
  Hold rule off for our seat against the new field: +0.03 ± 0.42, still no gain.
- Swap pass against the new field on the updated Session 5 list (`pool_values_new_field_s5.tsv`,
  `swap_pass_new_field_s5.txt`): 15 slot tests at 6,000 games, one stood out (Stony-Voiced
  Goblins for Thor Odinson +1.02 ± 0.37); on 12,000 fresh games it was -0.11 ± 0.26. Chance.
  No further swap; the list is at a local best for this pool.
- Session 6 list against the new field (`pool_values_new_field_s6.tsv`,
  `swap_pass_new_field_s6.txt`, 8,000 games): nothing reaches 2.5 standard errors (best:
  Stony-Voiced Goblins for HULK SMASH! +0.72 ± 0.30; the same card failed confirmation in
  the Session 5 list). List unchanged.

## 2026-11-29: synergy packages and archetype strength (new field, 40 life)

`synergy_research` (`research/data/synergy_and_archetypes_2026-11-29.txt`), updated
Session 5 list, 6,000 paired games per variant. Interaction = package value minus the sum
of the cards alone: Villains (Visions, Doom, Red Hulk, Arbiter) -0.05 ± 0.85; wipes
(Fumigate, Massacre Wurm, Zetalpa) +0.50 ± 0.71; flicker (Mind Stone, Cloudblazer, Captain
Marvel) -0.80 ± 0.68; Storm + cheap interaction -0.25 ± 0.93; four mana rocks -0.70 ± 0.97
(Thought Vessel as the fourth rock -0.27 ± 0.49); Beorn's + She-Hulk + Attercop -1.05 ±
0.64. No package is worth more together than apart in this list; values add up or overlap
slightly. Copies: Visions of Villainy +1.97, +1.83, +1.27; Surveillance Room +1.38 then
+0.15 ± 0.49; Web Up +0.55, +1.57.
Archetype strength, 142 first-draft decks, 800 games each against the table and the tuned
field (25% = even): Stax-lite control 21.1% mean (best Storm 37.6%), Lifegain 18.0 (Kwia
32.8), Spellslinger 17.9, Reactive control 16.8 (T'Challa 31.6), Teamwork 16.0 ... Villains
6.8, Goblins 6.4, Elves 6.1, Wolves 5.7, Aristocrats 3.6. Control and lifegain shells lead;
tribal and aristocrat first drafts are far behind (untuned drafts against a tuned field).

## 2026-11-29: second audit round, and the builder's trust in measured values

Audit of the 842 cards not in play: 639 reviewed (batches 6-14), 130 findings, none fixed
yet; 203 cards not reviewed (`research/audit/README.md`). Valkyrie's Call (+8.7), Bilbo and
Loki are overplayed by the engine; Identity Echo, Solitary Cell, M.O.D.O.K., Imprisoned in
the Moon measure badly because the bot misplays them. Values of those cards, and the Bilbo
field deck, are not to be trusted until fixed.
Builder: the weight on a measured value is 1/(1+(se/tau)^2), tau = the true spread of card
power. Re-estimated on the 40-life table: variance 1.96, noise 0.80, tau 1.08 (was 0.85).
Builder benchmark (44 decks, 2,000 games, `research/data/builder_bench_tau.txt`): tau 1.08
+4.26 ± 0.20, tau 1.5 +5.84 ± 0.20 over the standard builder (mean 25.5%). Not yet
confirmed on fresh pools or on the owner's pool (builder gate); default unchanged.

## 2026-11-29: audit fixes complete; builder default tau 1.5

Audit round two fixed: of 169 findings, 146 fixed (some in part), 9 were already covered,
about 10 not fixed (need a subsystem: Quilled Greatwurm graveyard cast, Thranduil the
Elvenking, Speedball retargeting, Jace's Machinations, Iron Fist's temporary ability, Hall
of Echoes copy, Three Tree Mascot, Black Widow's timing). Suite 451 tests. "Planeswalkers
you control have [N]" is now one mechanism covering nine cards. Card values and field
decks measured before these fixes are stale until re-measured.
Builder gate on the owner's pool, 3,000 games (`research/data/builder_gate_tau_s5.txt`,
`_s6.txt`); gap of auto-build to the playtested list, which includes trade-pool cards the
build cannot use: S5 tau 0.85 -7.76 ± 0.77, 1.08 -6.34, 1.5 -4.54; S6 -6.73 ± 0.75, -5.28,
-5.28. With the fresh-pool benchmark (+5.19 and +6.64 ± 0.19) tau 1.5 is now the default.
The gate's 0.5-point bar fails for every variant: auto-build alone is 4.5 to 5.3 points
behind an optimised list in this pool, so Optimize remains necessary. Tau 2.2 (variant 32)
is untested.

## 2026-11-29: Session 5 list re-checked on the corrected engine (owner's PC, 40,000 games)

Changes to the current list, + = better: Thought Vessel -> Iron Man, Master of Machines
-0.26 ± 0.21, -> Kang -0.36 ± 0.22, -> HULK SMASH! -0.45 ± 0.21, -> Hour of Defeat
-0.93 ± 0.22; one Surveillance Room -> Iron Man -0.40 ± 0.22 (table -1.18 ± 0.26);
undoing She-Hulk + Beorn's Hospitality -1.37 ± 0.26 (table +0.03 ± 0.32, field -1.97 ±
0.34). The list holds: Thought Vessel and both Surveillance Rooms stay, and She-Hulk +
Beorn's is confirmed a fourth time, now on the audited rules.

## 2026-11-29: Session 6 singleton list re-checked on the corrected engine (owner's PC, 40,000 games)

In Doc Samson's slot: She-Hulk, Jade Defender -0.11 ± 0.14 (table -0.55 ± 0.18, field
+0.09 ± 0.19), Kang -0.85 ± 0.14, HULK SMASH! -0.85 ± 0.14. In Thought Vessel's slot:
She-Hulk -0.10 ± 0.15, Kang -0.79 ± 0.14. The list holds; She-Hulk is level with either
card here (the Session 6 list already plays Beorn's Hospitality and Iron Man), so no
change.

## 2026-11-29: builder tau corrected to 1.0 (the 1.5 default did not replicate)

Card values re-measured on the corrected engine (1,174 cards; saved as
`research/data/card_values_corrected_engine_base.tsv.gz`; overplayed cards fell - Valkyrie's
Call +8.7 -> +3.3, Evil's Thrall +6.7 -> +1.7 - and misplayed ones rose - M.O.D.O.K. -6.3
-> -0.3, Solitary Cell -7.7 -> -2.3). With these values the benchmark reversed the tau
ranking: 1.08 beat 1.5 by +1.48 ± 0.20 and 2.2 lost to 1.5 by 0.68 (it was 1.5 over 1.08 by
1.4 with the old values). The 1.08-vs-1.5 gap depends on the value table, so 1.5 was an
overfit to one benchmark. Default now the estimate itself, re-derived from the new values:
variance 1.81, noise 0.80, tau 1.0. Benchmark with tau 1.0 as default (mean 28.3%): 0.85
-1.76 ± 0.20, 1.5 -0.94 ± 0.20 (`research/data/builder_bench_tau_corrected_values.txt`).
Rule from this: a builder constant is changed on the benchmark only when the gain holds on
two value tables, or when it is the data's own estimate.

## 2026-11-29: Session 5 pool on the corrected engine; Thor Odinson's slot

Pool measured twice (here and on the owner's PC, 6,000 games each, agreeing within noise;
`research/data/pool_values_corrected_s5.tsv`, `research/pc_results/03_pool_s5/`). Paired
tests (table 30% + field 70%): Panther Pounce -> Doc Samson +0.28 ± 0.22, -> Goblins +0.15
± 0.20, -> Pet Avengers -0.16, Kree Sentinel -0.33, Kang -0.43: Pounce stays. Thor Odinson
-> Doc Samson +0.49 ± 0.20, then on fresh games +0.28 ± 0.16; Thor -> Stony-Voiced Goblins
+0.53 ± 0.17 (one run); both swaps together +0.34 ± 0.21. Thor looks like the weak slot,
worth about 0.3 to 0.5 points; a 60,000-game test is queued on the PC before any change.

## 2026-11-29: auto-build gap on the owner's pool with the corrected values

Builder gate, Session 5 pool, 3,000 games, re-measured values plus the corrected-engine
pool rows (`research/data/builder_gate_corrected_values_s5.txt`): auto-build is -1.10 ±
0.81 behind the playtested list (tau 1.0 and 0.85 build the same deck; tau 1.5 -1.88). It
was -7.76 with the old values and tau 0.85. 52 of 59 cards in common; the build plays Doc
Samson and Stony-Voiced Goblins where the list has Thor Odinson and Panther Pounce - the
same direction the paired slot tests point. Most of the old gap was stale card values, not
the scoring.

## 2026-11-29: card values shipped at SIM_VERSION 5

`data/sim_card_values_default.tsv` replaced: 1,793 rows, 1,183 cards, all measured on the
audited engine against the tuned field (league decks and the Thanos host here, 1,500
games; Session 5 pool twice, here and on the owner's PC, averaged; Session 6 pool on the
PC). Older rows no longer count. The field decks themselves are being re-tuned on the PC;
values measured against the re-tuned field would be version 6 if the field moves much.
With the app's refine stage (8,000 games, `research/data/builder_gate_refine_corrected_s5.txt`):
auto-build -1.42 ± 0.49, auto-build + refine -0.72 ± 0.49 behind the playtested list (53 of
59 cards in common). The remaining difference is She-Hulk, Beorn's Hospitality, Rapid
Rescue, Stasis Snare and Panther Pounce against Doc Samson, Iron Man, Undercover Skrull
and two Goblins: single-card values within noise of each other, which only paired tests
separate.
Session 6 pool, same check (`research/data/builder_gate_refine_corrected_s6.txt`):
auto-build -2.61 ± 0.47, auto-build + refine -0.73 ± 0.47 (the refine stage swapped in
Rapid Rescue and Beorn's Hospitality). In both lists the plain build leaves those two out:
its upgrade pass stops when its single best candidate fails the noise margin. Variant 2
(try the best eight) is on the benchmark.
Variant 2 result: no effect. Benchmark +0.10 ± 0.20 (new values, 6 of 44 decks changed)
and +0.02 ± 0.21 (old values, 1 of 44); in the owner's pool it builds the identical deck
for both lists. The diagnosis was wrong: Beorn's Hospitality and Rapid Rescue stay out
because their values differ between decks (Beorn's +0.6, +1.3, +2.1), which widens their
error and so the upgrade margin, as designed. The refine stage's paired games are what
bring them in. Variant 2 stays off.

## 2026-11-29: peer field re-tuned on the audited engine; Play tab checks

Field re-tuned on the owner's PC (192 min, `research/pc_results/05_tune_field/`), shipped
as `data/peer_field.txt`: King T'Challa +2.8, Bard King of Dale +1.2, Kwia +1.2, Bard the
Bowman +13.5 (restarted from the auto-build), Vraska +0.9, Thanos no change, Black Widow
+0.7, Elenda +1.0, Jane Foster +7.0, Storm no change, Bifur +0.9, Bilbo +5.5. Evil's
Thrall left both decks that played it. Card values (version 5) were measured against the
field before this re-tune; slot tests for both Thanos lists are queued against the new one.
Play tab: `examples/human_fuzz` plays hand-played games with random legal answers. About
120,000 games (league decks and random decks over the whole card list): no stuck games,
one crash (a stale index after "another counter of each kind", fixed). 28 decisions the
audit fixes had left to the bot in a hand-played game now ask the player (33 new tests,
suite 484); bot-only games are unchanged (probe snapshot, and identical slot-test output).
Still decided for the player: protection spells cast in response, paying for "counter
unless you pay", crew choices, Tomik's attacker, Finale of Revelation's untaps.
Play tab, second pass (commits 6870a72, cb59291, a8586fb; suite 507): 24 more choices go
to the player - protection spells in response (asked, never cast unasked), crew, Tomik's
attacker, Finale of Revelation's untaps, whose graveyard, hexproof players left out of
targeted player choices, token copies, free spells from hand, additional-cost sacrifices,
lands put onto the battlefield, and more. Bot-only games unchanged (probe snapshot; table
half of a slot test identical). human_fuzz 26,000 more games, 0 failed. About fifteen
single-card choices in resolve.rs are still the bot's (listed in the helper's report:
"slays" targets, exchange-control pairs, Night Nurse, proliferate's fallback player...).
Known gaps: with "sacrifice or pay" the player cannot choose the sacrifice when the mana
is affordable; an Aura put onto the battlefield by a generic effect enters unattached.

## 2026-11-29/30: bot rules, second round - two adopted

Twenty candidate rules written as off-by-default flags (`ai::exp`, bits 128 to 2^26, each
with a test that it flips a decision), judged by `policy_ab` only. Data:
`research/data/bot_rules_2026-11-29.txt`.
- Own losses to our own mass effect weighted 3x (was 2x): Session 5 list +1.32 ± 0.23;
  on the twelve field decks +0.55 on average over the eight it changes. ADOPTED.
- The commander waits for its power-up mana or a second play (to round 8): Thanos +1.30 ±
  0.37, but Will's Smaug -1.33 ± 0.26 and Drake's Tatyova -0.57 ± 0.17, and with every seat
  playing it Will's seat gained 1.20 and Drake's 0.68 by stopping. Narrowed to commanders
  that have a power-up: Session 5 +1.30, Session 6 +0.54 ± 0.37, the field's Thanos +1.75
  ± 0.51, no effect on any other deck. ADOPTED in that form.
- Both: Session 5 +2.51 ± 0.41, Session 6 +1.73 ± 0.40; with every seat playing both, a
  Thanos seat that goes back loses 3.12 ± 0.41 / 2.15 ± 0.40.
- Stricter mulligans: +0.48, +0.15, +0.33, +0.16 on four league decks and +0.24 on average
  over the field, but -0.46 ± 0.25 on the field's Thanos deck, and with every seat playing
  it plus the two rules above a Thanos seat that goes standard GAINED 2.3. Unexplained; not
  adopted, to be taken apart.
- Lost clearly in the smoke test: always casting the commander first (-3.5), blocking only
  when forced (-4.1). The rest await the PC's six-deck measurement.
Lesson: a rule that helps one deck can hurt another (the every-seat test caught it); rules
about the commander must be conditioned on what the commander is.
Card values (version 5) and the slot tests predate these defaults: re-measurement queued.
Mulligans re-tested on the new defaults (8,000 paired games): strict, one seat - Session 5
+0.46 ± 0.22, Will +0.17 ± 0.12, JD +0.04 ± 0.16; with every seat strict, a seat going
standard -0.28 ± 0.22, -0.17 ± 0.13, +0.05 ± 0.17. Loose: -0.16 ± 0.08, 0.00, -0.08. So
strict is small, positive and stable; the earlier +2.3 for a seat going standard did not
reproduce and is unexplained. Decision waits for the PC's six-deck measurement.
Own wipe losses, the peak (8,000 paired games, one seat; Session 5, Session 6, field
T'Challa, Vraska, Storm, Bard King of Dale): 4x against 3x +0.46, +0.39, +0.25, +0.24,
+1.13, +0.18; 5.5x against 4x -0.22, -0.19, +0.22, -0.50, +0.91, -0.12; 8x against 4x
-0.86, -0.52, +0.21, -1.46, +0.57, -0.45. The peak is at 4 (Storm alone wants more): the
default is 4x. Power-up wait switched off, same run: -1.73 ± 0.38 and -1.13 ± 0.37.

## 2026-11-30: remaining bot-rule candidates; stricter mulligans adopted

Session 5 list, 10,000 paired games, one seat, on the new defaults: stricter mulligans
+0.67 ± 0.19, ramp first +0.35 ± 0.16, bigger attack margin +0.25 ± 0.11; finish the
weakest -0.11, hit the leader -0.04, looser mulligans -0.09, more blocking trades -0.04,
smaller attack margin -0.01, removal pickier/eager 0.00/-0.02, focus fire -0.08, never
hold mana -0.17 ± 0.09; commander first -3.97 ± 0.34, block only when forced -5.07 ± 0.31.
The three positives on seven more decks: stricter mulligans positive on all (Session 6
+0.27, Will +0.13, Drake +0.27, JD +0.09, T'Challa +0.86, Storm +0.58, Elenda +0.63), and
stable with every seat playing it. ADOPTED: a two-land hand is kept only with a mana rock
and a play by turn two (`exp::MULL_OLD` restores the old rule). Ramp first and the bigger
attack margin are zero on most decks (ramp first Storm +0.65, margin Storm -0.29): not
adopted. Bot defaults changed in this round: power-up wait, own wipe losses 4x, stricter
mulligans; about +3.5 points for the Session 5 list's seat, no deck measured worse.
Thor Odinson's slot, Session 5 list, on the new bots and the re-tuned field (20,000 games,
fresh seed): Doc Samson -0.03 ± 0.21 (table +0.68 ± 0.23, field -0.34 ± 0.28), Goblins
+0.17 ± 0.22, Iron Man -0.14 ± 0.19, Pet Avengers -0.17 ± 0.20. The earlier +0.3 to +0.5
for Doc Samson and Goblins is gone: Thor stays, the list is unchanged.

## 2026-11-30: slot tests on the new bots and field (owner's PC, 60,000 games each)

Session 5 list, Thor Odinson's slot: Stony-Voiced Goblins +0.49 ± 0.12 (table +0.60 ±
0.15, field +0.44 ± 0.17), Doc Samson +0.03 ± 0.12, Iron Man -0.07, Pet Avengers -0.16.
Session 6 list: Thor -> Goblins +0.64 ± 0.12 (table +0.38, field +0.75), Iron Man ->
Goblins +0.43 ± 0.12, Iron Man -> Rage into the Valley +0.42 ± 0.12 (table +0.93),
Vampire Nighthawk -> Goblins +0.40 ± 0.11, Iron Man -> Pet Avengers +0.11.
Goblins for Thor is 4 and 5 standard errors on two lists; on the audited engine it has
measured +0.53 ± 0.17, +0.17 ± 0.22 and +0.49 ± 0.12 for Session 5. Confirmation on fresh
seeds queued (with the second Goblins and Rage into the Valley) before the lists change.
Draw-first, third batch: forced (+50) Session 5 +1.08 ± 0.36, Session 6 +0.83, Storm
+1.65, Elenda +0.50, Vraska +0.34, Drake +0.27, JD +0.18, Will +0.07, but King T'Challa
-1.38 ± 0.44. A small bonus (1.5 or 4) loses the Thanos gain. Leaving the commander's
turn alone: T'Challa -0.46 ± 0.34, Session 5 +0.33 ± 0.32, Session 6 +0.62, Storm +0.47,
Elenda +0.57, the rest zero. Deck-dependent; not adopted. Chump only at 15 life or less:
+0.13 on average over nine decks (seven positive); undecided.
Goblins for Thor Odinson confirmed on fresh seeds (here, 30,000 games): Session 5 +0.51 ±
0.18, Session 6 +0.56 ± 0.17; with the PC's runs +0.50 ± 0.10 and +0.61 ± 0.10. BOTH
TESTED LISTS CHANGED: Thor Odinson -> Stony-Voiced Goblins. Single runs, to be confirmed
(queued, 60,000 games): Session 5 a second Goblins for Panther Pounce (both swaps +0.80 ±
0.21); Session 6 Rage into the Valley for Iron Man (both swaps +1.13 ± 0.20).
Next swaps on the updated lists (here, 30,000 games, fresh seeds): Session 5 Panther
Pounce -> second Goblins +0.18 ± 0.17, -> Doc Samson -0.04 ± 0.18: no change. Session 6
Iron Man -> Rage into the Valley +0.34 ± 0.17 (table +0.91 ± 0.20, field +0.09), after
+0.42 ± 0.12 on the list before Goblins (table +0.93): likely real and aimed at the
owner's table; the PC's 60,000-game run on the new list decides. -> Pet Avengers -0.01.
Attack hold re-checked on the new bots (8,000 paired games, the seat's hold off): Session
5 -0.64 ± 0.39, Drake -0.63 ± 0.16, Storm -0.48 ± 0.27, T'Challa -0.91 ± 0.35, Will -0.03,
JD +0.07: still earns its place. Chump only at 15 life or less: +0.11, +0.01, +0.11,
-0.08, +0.33, -0.23 (T'Challa negative twice); every seat playing it, a seat going back
-0.15, -0.02, +0.04. Too small and not uniform: not adopted.

## 2026-11-30: trade-pool scan - four cards worth 1 to 2 points each

The strongest unowned cards by measured value (Thanos host), checked against the live
trade pool by name; eight were in it. In the weakest slot of each list, 12,000 games, then
20,000 on fresh seeds (`research/data/trade_pool_scan_2026-11-30.txt`):
River's Rebuke (8 VP) Session 5 +1.75 / +2.06 ± 0.22, Session 6 +1.79 / +1.59;
Sanguine Indulgence (2 VP) +1.62 / +2.12, +1.54 / +1.17; Plunder the Trollshaws (2 VP)
+0.94 / +1.23, +1.84 / +1.57; Decoy Ploy (2 VP) +0.96 / +1.64, +1.26 / +1.21.
Lyra Dawnbringer (16 VP) +0.25, +1.04; Mystical Teachings, Nullpriest about zero; My
Precious negative. Together (fresh seeds): Rebuke + Indulgence +3.29 ± 0.27 (S5), +2.71 ±
0.25 (S6); with Plunder as well +4.85 ± 0.29 and +5.33 ± 0.28. All four resolve as printed
in the probe. The trade market's four rounds are locked and finalized (26 Nov), so none
can be picked now: these are the targets for the next round or shop (12 VP for the three).

## 2026-11-30: card values shipped at SIM_VERSION 6

Re-measured on the owner's PC (171 min) with the new bot defaults and against the
re-tuned field: 1,795 rows, 1,183 cards (league decks, the Thanos host, both pools).
`data/sim_card_values_default.tsv` replaced; older rows no longer count.
Trade pool, second scan (37 more cards; confirmed on fresh seeds in both lists): Smaug
+1.63 / +1.42, Call Damage Control +1.26 / +1.28, Finale of Revelation +1.44 / +2.35,
Head of the Hunt +1.19 / +0.77, Mazemind Tome +1.39 / +2.17, Drogskol Reaver +0.93 /
+1.87. Packages (20,000 fresh games): the four 2-VP commons (Sanguine Indulgence, Plunder
the Trollshaws, Decoy Ploy, Call Damage Control) Session 5 +4.45 ± 0.31, Session 6 +5.71
± 0.29; with River's Rebuke +6.01 and +6.78; with Mazemind Tome too +6.04 and +7.87.
Shopping list by budget in `research/TRADE_TARGETS.md`. The owner's own pool is close to
exhausted (fresh pool values: nothing in the Session 5 list is below the best outside
card); the upside is in the trade pool.

## 2026-11-30: seven-deck bot-rule measurement (owner's PC, 12,000 paired games each)

`research/pc_results/10_bot_rules/result.txt`. Mean over Session 5, Session 6, Drake,
Will, JD, Andrew, Spencer: draw first +0.44 (Session 5 +1.85 ± 0.33, Session 6 +0.78,
Drake +0.30; Andrew -0.15, Spencer -0.06; field T'Challa -1.38 earlier), chump late +0.08,
wipes at 5.5x +0.08, duel mode +0.05, power-up to round 12 +0.05, enemy of enemy +0.06,
spare commanders +0.03; everything else zero or negative (reserve when ahead -0.24,
retaliate -0.19, land tempo -0.09, finish weak -0.08, kill commanders -0.06). No rule is
positive across decks: nothing adopted from this batch. The bots' general settings are
about right; the gains this week were all in specific places (commander timing with a
power-up, own-loss weight on wipes, two-land keeps). Draw first is being tested for
power-up commanders only, where the commander is waiting anyway.
Shop and skill tree: see `research/TRADE_TARGETS.md` (Propaganda +6.87, to be checked).

## 2026-11-30: swap confirmations from the PC (60,000 games, fresh seeds)

Undoing Goblins-for-Thor: Session 5 -0.52 ± 0.12, Session 6 -0.65 ± 0.12 (third
confirmation). Session 6, Iron Man -> Rage into the Valley +0.24 ± 0.12 (table +0.71 ±
0.14), after +0.34 ± 0.17 and +0.42 ± 0.12: about +0.33 ± 0.08 over three sets of games,
nearly all of it against the owner's table. SESSION 6 LIST CHANGED: Iron Man, Master of
Machines -> Rage into the Valley. Session 5, Panther Pounce -> a second Goblins +0.32 ±
0.12 after +0.18 ± 0.17: not yet enough, list unchanged. Pet Avengers, Doc Samson: zero.

## 2026-11-30: fourth bot default - a power-up commander's deck draws first

Through round 6 a deck whose commander has a power-up rates its card-drawing plays first
(the commander is waiting for its power-up mana anyway). Built in and switched off for one
seat (10,000 paired games): Session 5 -1.60 ± 0.36, Session 6 -1.29 ± 0.32, the field's
Thanos deck -1.10 ± 0.34; T'Challa, Will, Andrew exactly zero (no power-up). As a flag for
every deck it had measured +1.85 / +1.08 (Session 5), +0.78 / +0.83 (Session 6), +0.71
(field Thanos), and with every seat drawing first a Thanos seat that stops lost 2.01 and
1.68; but it cost T'Challa 1.38, which is why it is limited to power-up commanders.
Bot defaults changed this round: power-up wait, own wipe losses 4x, strict two-land
keeps, power-up decks draw first. Card values (version 6) predate the last one: queued.
Propaganda in the Session 5 list (12,000 games, final bots): +5.40 ± 0.28; with the bots
pricing the attack tax at 0.1 a mana +5.51; with the tax's cost ignored altogether +3.43
± 0.27. The value does not rest on timid bots: at least 3.4 points, probably about 5.

## 2026-11-30: Play tab, third pass

Commits d8191f0, 81174cc, f7ae0fe (suite 557): 28 more choices go to the player - the
fifteen single-card ones left over (Night Nurse, exchange of control, "keeps one of each
type", Impulse, ...), "sacrifice or pay" asked before the cast, and from the sweep: combat
damage among several blockers, trample assignment, teamwork tappers, tap/discard/exile
costs, "look at the top N", Etali's free spells. Bot-only games identical (slot-test
output byte for byte); human_fuzz 26,000 games, 0 failed. Left: reactive redirects (Bolt
Bend) are never offered to the human; two-pile digs use the bot's split; restricted mana
(Desolation of Smaug) cannot pay coloured pips from the floating pool, for bots too.
Session 5, Panther Pounce -> a second Stony-Voiced Goblins: +0.47 ± 0.15 on 40,000 fresh
games (final bots), after +0.18 ± 0.17 and +0.32 ± 0.12: about +0.33 ± 0.08 over three
sets. SESSION 5 LIST CHANGED: Panther Pounce -> second Goblins. Rage into the Valley
+0.02, Pet Avengers -0.28 in that slot.

## 2026-11-30: card values at SIM_VERSION 7; unowned-card scan queued

Values re-measured on the final bots on the owner's PC (166 min) and shipped: 1,795 rows,
1,183 cards. Queued on the PC (`research/pc_jobs/12_unowned_scan.sh`): all 661 unowned
nonland cards that measure at or above a plain 3-drop in the Thanos host, each in the
Session 5 list's weakest slot at 6,000 paired games - trade targets beyond the top 185
already screened by the noisy host values.

## 2026-11-30: engine bug - a bounced commander stopped being the commander

Found in logged games by the fourth bot-rule batch: a commander returned to its owner's
hand was an ordinary card from then on (cast from hand, and when it died it went to the
graveyard for good). Fixed: it is tracked in the hand as Command Beacon's is. Every result
involving bounce is suspect until re-measured - River's Rebuke above all (it returns a
player's whole board, commander included), also Harbinger of the Tides, Jace's bounce,
Rescue Girl. Not handled: a tracked commander discarded from hand.
Fourth batch of bot-rule candidates merged (fourteen deck-aware flags, seventeen dead ones
retired, suite 556); observations from the logs: Thanos dies in combat often (six of seven
deaths as an attacker, three to double blocks) and each re-cast re-arms the power-up.
River's Rebuke re-tested on the fixed engine (20,000 fresh games): Session 5 +1.12 ± 0.23
in Thought Vessel's slot (table -0.87, field +1.97), Session 6 +1.73 ± 0.22 in HULK
SMASH!'s (table +0.87, field +2.10). It holds: the bug was not what made it good. Same
runs: Sanguine Indulgence +0.78 / +1.48, Plunder the Trollshaws +0.72 / +1.74.

## 2026-11-30: fourth bot batch - three more defaults for power-up commanders

Fourteen deck-aware candidates, Session 5 list, 8,000 paired games: re-arm (a spent
power-up commander counts 0.4 of its worth in combat while the re-cast is affordable)
+0.47 ± 0.24, lifelink attackers swing through the middle-rounds hold +0.62 ± 0.33, the
power-up saved for a real effect +0.41 ± 0.16, rocks first +0.26; keeping the commander
home from double blocks and tricks -2.00 ± 0.26, deathtouch sentry -1.29 ± 0.30,
end-of-turn draw -0.44, no chump while rich -0.20, the rest zero. The three positives on
Session 5 / Session 6 / the field's Thanos (10,000 games): re-arm +0.50 / +0.19 / +1.78,
swing +0.60 / +0.57 / +1.14, save +0.40 / +0.48 / +0.13, all three +1.15 ± 0.34 / +1.27 ±
0.34 / +2.30 ± 0.32. Every seat playing them, a Thanos seat going back: -1.43 ± 0.34,
-1.51 ± 0.34. Lifelink swing on decks without a power-up: T'Challa -0.28 ± 0.14, JD -0.33
± 0.14, Elenda +0.33, others zero - so it is limited to power-up commanders.
ADOPTED as defaults for decks whose commander has a power-up (`exp::NO_POWERUP_STYLE`
switches them off). Lesson from the logs: Thanos dying in combat is not a leak - each
re-cast re-arms the power-up, and making him cautious costs two points.
Card values (version 7) predate these three rules.

## 2026-11-30: rares and mythics; Inside Information and how the bot sizes X

All 107 testable rares and mythics of the trade pool in both lists
(`research/data/trade_rares_mythics_2026-11-30.txt`): good in both - Smaug, River's
Rebuke, Mazemind Tome; Session 6 only - Finale of Revelation, Drogskol Reaver, Riddles in
the Dark; Temples of Malady and Malice as land upgrades; most of the rest negative.
Inside Information ("exile the top X cards of an opponent's library, play them this turn,
pay life instead of mana") was rated the same at every X, so the bot cast it at X = 1 or 2
with mana left over at 60+ life. Now each card exiled counts, up to what the life total
pays for (`MSH_IMPULSE_CARD`, 2.2 a card): X = 6 or 7 in logged games. The card's value
(20,000 games): Session 5 -0.4 -> +0.16 ± 0.22, Session 6 +0.41 -> +1.46 ± 0.21.

## 2026-12-01: two audits of the bots' play

1. Valuation scan (`src/playtest/ai_valuation_scan.rs`; re-run with `cargo test --release
   --lib valuation_scan -- --ignored --nocapture`; output `research/audit/
   bot_valuation_scan.txt`): every card valued at several X, on boards differing in what it
   counts, with and without kicker. Eleven ratings now respond: counted amounts use the
   real count (Smaug, Lunar Insight, about twenty more), "damage equal to its power" bites
   were rated 0 (HULK SMASH!, Bite Down, Punishing Punch), Primal Might and X creatures
   scale with X, Beorn's Hospitality's lasting Bear 1.2 -> 13.0, Celebrate the Mountain-king
   counts one permanent per opponent 9.7 -> 25.0, kicker bonuses only when affordable
   (Nullpriest 13.3 -> 3.9), token copies by what they copy, Myojin's discard by cards held.
   Each has an `MSH_...` switch. Real but not fixed: Thor's dig, Riddles-style digs at
   depth, "sacrificed creature's power", the planner always kicking when it can.
2. Log audit (`research/audit/bot_play_audit.md`, 40 logged games per list): rule errors -
   lifelink gained once per thing damaged, not once per source (Drogskol Reaver
   over-drew); the two-pile digs took the two best of eight cards (Riddles in the Dark);
   token copies of our own legend ignored the legend rule. Misplays - Too Evil to Stay
   Dead never used teamwork; The Mind Stone's blink re-exiled the same card; protection
   spells never answered a wipe or Thanos's power-up (Will, JD); Nick Fury's power-up was
   never an option (the "save the power-up" default of 30 Nov held any power-up under 8
   points: now only one that removes something). The table plays better against our deck
   after these: every "table" number measured before is stale, and the trade packages
   must be re-run. Trade targets re-read: Decoy Ploy no better than a Plains in the slot;
   Drogskol Reaver was inflated by the lifelink bug; Too Evil to Stay Dead under-stated.
Both merged (suite 574).
The valuation audit's ratings judged by win rate (one seat rating the old way, 10,000
paired games; negative = the new ratings are better): Vraska -1.53 ± 0.18, Will -0.37 ±
0.14, Session 6 -0.32, T'Challa -0.10, JD -0.09, Storm 0.00, Drake +0.15, Session 5 +0.80
± 0.24. The Session 5 loss was one rating: Beorn's Hospitality's lasting Bear at 0.8 of
its size (with it off the gap is +0.11; Celebrate the Mountain-king's is neutral). Swept:
0.5 +0.18, 0.3 +0.28, 0.15 -0.13 (Session 6 -0.49). Set to 0.15. Lesson: a rating that
describes the card better can still play it worse; ratings are judged like rules.
Trade targets re-measured on the corrected simulator with a blank Plains as baseline
(`research/data/trade_targets_corrected_2026-12-01.txt`; `research/TRADE_TARGETS.md`
rewritten): Session 5 - Smaug +1.28, Plunder +0.76, Fellwar Stone +0.73, River's Rebuke
+0.68, Confiscate +0.64, Mazemind Tome +0.63, Sanguine Indulgence +0.35, Call Damage
Control +0.12, Decoy Ploy -0.30, Drogskol Reaver -0.82, Plains -0.11. Session 6 - Mazemind
Tome +1.68, Plunder +1.58, Finale +1.34, Confiscate +0.95, Fellwar +0.94, Smaug +0.88,
Plains +0.01. Propaganda +5.43 / +6.23. The 30 Nov "four commons worth 3 to 4 points" does
not hold: much of it was the weak slot being cut and a table that did not defend itself.
List swaps re-checked on the corrected simulator (20,000 fresh games): undoing each costs
- Session 5 Goblins -> Thor -0.66 ± 0.22, second Goblins -> Panther Pounce -0.52 ± 0.21,
both -1.19 ± 0.27; Session 6 Goblins -> Thor -0.51 ± 0.21, Rage into the Valley -> Iron
Man -0.40 ± 0.22. All four swaps hold. Top trade picks confirmed: Smaug in Session 5 +1.32
± 0.23 (second run, after +1.28); Session 6 Mazemind Tome +2.04 ± 0.22 (after +1.68),
Plunder the Trollshaws +1.84 ± 0.22 (after +1.58).
Own-pool swaps on the corrected simulator: Session 5 Web Up -> Rage into the Valley +0.50
± 0.23, then +0.05 ± 0.23 on fresh games (table +0.98 and +1.16, field +0.29 and -0.43):
not enough overall; it helps only against the owner's table. Session 6, Panther Pounce
(weakest in the pool scan, +0.23) against She-Hulk -0.52, Iron Man -0.47, Pet Avengers
-0.45, Ravening Warg -0.96, Agents of HYDRA -0.96; Kree Sentinel -> Iron Man -0.29. Pounce
stays: the single-card pool values were misleading here. Both lists are at the best the
owner's own pool allows; the upside is in trade-pool cards.

## 1 Dec (afternoon): v8 values, phase 2 bot rules, unowned Session 6 scan

Card values v8 shipped (SIM_VERSION 8): league decks, the table, the 1,154 cards the
Thanos host can play, both lists with their pools, all on the audited code.

Fresh-seed confirmation of job 15's new names (16,000 paired games;
`data/trade_confirm_new_2026-12-01.txt`): Session 5 / Session 6 - Exotic Orchard for a
Plains +1.15 / +1.36, Path of Ancestry for a Plains +1.28 / +1.25, Austere Command +1.11 /
+1.18, Monologue Tax +0.42 / +0.90, Helpful Hunter -0.03 / +0.66; Session 6 Confiscate
+1.29, River's Rebuke +1.03. Plains baseline -0.39 / -0.10.

Phase 2 bot candidates, one seat, 12,000 paired games each on the owner's PC (job 17;
`data/phase2_bot_rules_2026-12-01.txt`). S5 / S6 / field Thanos: POWERUP_PRECOMBAT -0.01 /
+0.09 / +0.24; DIG_DEPTH -0.16 / -0.50 / +0.37; POWERUP_ROCK_FIRST +0.27 / +0.09 / -0.10.
FINALE_X +0.03, SAC_POWER -0.16, KICK_CHOICE -0.31 on their deck copies; ENGINE_EARLY on
Drake +0.20 ± 0.10. None helps both owner lists, so none is adopted; the bot defaults stay
as they are and the v8 values stay current (no v9 needed).

Unowned cards in the Session 6 list, in place of HULK SMASH! (job 16, 6,000 games, about
+/- 0.4; `data/unowned_scan_s6_corrected_2026-12-01.txt`). Top: Propaganda +5.95, The
Sentry, Golden Guardian +5.23, Return to the Light Realms +5.08, The Theorist, Jace
Beleren +4.75, Super-Adaptoid +4.29, Overwrite the Multiverse +4.22, Rise of the Dark
Realms +3.85, Garruk, Veiled Butcher +3.08, Cosmic Cube +2.97, Sire of Seven Deaths +2.91.
None of the top 25 is in the trade pool, a shop or a skill tree (league_browse, 1 Dec):
they come only from packs or a future pool. One set of games; confirm before relying on any.

Packages bought together (job 18, 10,000 paired games, v8): Session 5 - two skill-tree
lands for Plains +2.55, + Smaug for Thought Vessel +3.50, + Plunder for Web Up +4.05.
Session 6 - lands +2.22, + Mazemind Tome for HULK SMASH! +4.12, + Plunder for Thought
Vessel +4.34. Gains roughly add up (Plunder adds least in Session 6).

Builder gate on v8 values (8,000 games, `data/builder_gate_v8_s*.txt`): auto-build -1.53 ±
0.47 (S5, refine changed nothing) and -4.75 / -2.29 after refine (S6) behind the tested
lists. The ramp minimum of 8 keeps Undercover Skrull (+0.1) and Doc Samson over Rage into
the Valley, Beorn's Hospitality and Rapid Rescue. Lower ramp minimums being tested.

## 1 Dec (afternoon): auto-build matches the tested Thanos lists; simulator speed

Auto-build fell behind the tested lists on v8 values (gate: S5 -1.53, S6 -4.75, -2.29 after
refine). Cause: control plans drew only from cards with a job, so Rage into the Valley
(+1.6 measured), She-Hulk, Rapid Rescue and Beorn's Hospitality never entered; and the
ramp minimum of 8 kept mana creatures (Undercover Skrull +0.1). Lower ramp minimums alone
changed little (S6 -4.63 at 6, -4.45 at 4). Measured cards counting as a job (value - se
>= 0.5): S6 -1.13, S5 -1.47. Both together: S5 -0.17 ± 0.55, S6 -0.19 ± 0.51 (pass).
Benchmark (44 decks, 2,000 games, owner's PC jobs 20/21): measured-job rule alone +0.08 /
+0.36, both +0.29 / +0.53 on two seeds (Storm builds gain most; worst deck -0.4).
Adopted as the default (cohesion::without_filler, BUILD_MINIMUMS ramp 4).

Simulator profile (callgrind, 80 games): a "you control a [type]" condition re-split its
text and scanned the subtype list per permanent at every state-based check, about 17% of
game time. Read once per check: identical results on a fixed seed, 13% faster.

## 1 Dec (evening): Dependable Quinjet, the owner's list, the app's build

The owner now allows Dependable Quinjet (it was on the never-use list). Session 5 list,
8,000 paired games: Vampire Nighthawk -> Quinjet +0.59 ± 0.36 (seed 9301) and +0.88 ± 0.35
(seed 9402); in the app's auto-build +0.62 (Quinjet over Nighthawk). Web Up -> Quinjet
+0.85 then -0.04: not confirmed. Thought Vessel -> Quinjet -0.09. Adopted: Nighthawk out.
Logs (60 games each): Quinjet is cast late (avg round 9), survives the deck's own wipes
(uncrewed it is not a creature, CR 301.7; 0 own-effect deaths), and hits for 3 in the air
(20 unblocked hits); Undercover Skrull in its slot is cast round 7 on average, about 22 of
29 die (6 to the deck's own Fumigate / Thanos / Arbiter), Quinjet over Skrull +1.53.
Bot: 3 of 23 crews were followed by no attack (crew is decided before attacks; game 25
tapped Doctor Doom and a Doombot for nothing). Not fixed.
Owner's own Session 5 list vs the tested one: -6.32 ± 0.59 (Alien Invasion for Beorn's
Hospitality -1.67, Undercover Skrull for Rapid Rescue -1.37, Mortify for Attercop -1.00,
extra Plains for Swamp -0.77, Thor Odinson for She-Hulk -0.58, HULK SMASH! for Web Up -0.42).

## 1 Dec (night): the optimiser, minimums, and how card values are combined

- The app's 5-minute refine never changed the auto-build. Causes: its plan guard used the
  old 9 answers / 7 card advantage / 8 ramp; every package measured worth having (all four
  in Thanos's deck) locked all its members to like-for-like swaps; and its filler step
  treated measured cards (Rage into the Valley, Rapid Rescue, She-Hulk) as filler. Fixed:
  the guard uses auto-build's minimums, a protected package may give up one card, filler =
  no job and not measured well, the best single swap is confirmed beside the combination.
  On the app's Session 5 auto-build it now screens real candidates (HULK SMASH! -> Attercop
  +2.5 ± 0.7) but none confirms on fresh games (`data/lab_refine_autobuild_s5.txt`).
- Minimums: with measured values driving auto-build, Thanos's decks are identical with and
  without them (gate S5 -1.67, S6 -0.22 either way). Benchmark of no minimums: PC job 23.
- Sequential halving in the lab's additions stage (MSH_HALVING): PC job 22.
- Card values were pooled over every deck as if all measured the same thing. 29 of 131
  cards measured in 3+ decks vary strongly by deck (I^2 > 50%); e.g. Stasis Snare pooled
  +1.14 ± 0.28, random-effects +0.26 ± 0.93. Deck-aware values (`SimValues::power_for`:
  the commander's own rows lead, shrunk toward a random-effects mean of the others) as
  builder variant 512: gate S5 -1.67 -> -0.10 ± 0.58 (Beorn's Hospitality back in),
  S6 -0.22 unchanged (`data/builder_gate_deck_aware_s*.txt`). Benchmark: PC job 24.
- Deck-aware values, adopted. v1 (random-effects mean for every commander) -2.26 ± 0.22
  on the benchmark (43 of 44 decks changed: wider errors made the builder trust
  measurements less everywhere); v2 (own rows of any precision) -0.93 (the league decks'
  1,500-game own rows, about ±1 each, misled their builds); v3 (only own rows with
  se <= 0.6, i.e. the owner's lists) +0.01 / -0.02 on two seeds, Session 5 gate -0.10.
- No minimums at all (variant 256): benchmark -0.06 / +0.09 on two seeds, 4 of 44 decks
  changed, but one Thanos pool lost 5.4 (about 4 standard errors). The remaining
  minimums (5 locks, 4 ramp) stay: they bind in few decks and never in the owner's.
- Sequential halving (MSH_HALVING), first comparison on the owner's auto-build through the
  app's refine (`opt_run ... refine`, about 41 minutes each): identical outcome. Both kept
  the auto-build plus one Beorn's Hospitality, +0.1 ± 0.2 on fresh games; no screened swap
  confirmed either way. A tie where neither finds anything says nothing, so the next test
  plants known answers: the tested Session 5 list with Quinjet back to Vampire Nighthawk and
  one Stony-Voiced Goblins back to Thor Odinson (both confirmed swaps worth +0.6 or more).
- Halving, known-answer test (2 Dec). On the planted deck the app's refine held a
  value-nominated swap (Thor Odinson -> Rage into the Valley, +0.6 ± 0.3 fresh) without
  reaching the search, so halving never ran; it listed Web Up -> Quinjet and Red Hulk ->
  Stony-Voiced Goblins as within-noise notes, not Nighthawk -> Quinjet. The full search
  (`quick`) with and without halving: the same deck both times (start from the Blue-red
  spells package; both planted swaps recovered; +0.8 ± 0.6 fresh), 762 s vs 1084 s.
  Three runs, never a different result, up to 42% slower: halving stays off (opt-in).
  Weak point seen: refine picks the cut by measured value only, so Quinjet was offered
  against Web Up (which failed on fresh games) rather than Nighthawk.
- Refine tries several cuts per nominated card (2 Dec), adopted (`MSH_REFINE_CUTS`, default
  3; 1 restores the old pick). Each card the measured values nominate is played in place of
  its 3 weakest eligible deck cards, and the best-measured swap per card is kept. Known-answer
  tests (`data/refine_known_answer_*`, planted decks `data/s*_planted_known_answer.txt`):
  Session 5 with Quinjet and one Goblins undone, 1 cut: Thor Odinson -> Rage into the Valley
  +0.6 ± 0.3; 3 cuts: Thor Odinson -> Dependable Quinjet +0.9 ± 0.3 (same fresh games;
  Thor -> Goblins also screened +1.3). Session 6 with Rage and Goblins undone: both recover
  both swaps, +1.1 ± 0.3. Builder gates with the refine (`data/builder_gate_refine_k*`):
  identical with 1 or 3 cuts (S5 -0.49 ± 0.50, S6 -0.34 ± 0.48, both pass); no nominated
  swap held on either auto-build, so the swap search decided. Cost: the nominated stage
  takes 1.6-1.9x as long (S5 280 -> 501 s, S6 260 -> 406 s). Still not tried: cuts without
  a precise measured value (Vampire Nighthawk never became a candidate cut).

## 2 Dec: values for every card (lands measured)

- Vampire Nighthawk was never unmeasured: +1.15 ± 0.36 in each Thanos list. The refine
  didn't try it as a cut because it is not among the 3 weakest measured cards (Thor Odinson
  0.61, Web Up 0.80, Red Hulk 1.01), and Quinjet (1.25) measures only 0.1 above it. Games
  agree: Thor -> Quinjet +1.7, Nighthawk -> Quinjet +0.6/+0.9.
- Cards with no value: of 1,185 non-land cards Thanos can play, only Thanos and The
  Prismatic Piper; every spell in the owner's pool has a precise Thanos value. No land had
  one (92 in the card list, 17 in the pool); the builder added every on-colour land and
  trimmed by a rule of thumb.
- New: `simvalues::measure_lands` (example `measure_lands`): each nonbasic land against the
  deck's most common basic, paired games, table 30% + peer 70%, 12,000 games each side.
  Rows carry `[land vs basic]` in the deck label and are kept apart from spell values
  (`SimValues::land_power`; a different scale). Shipped in `data/sim_card_values_default.tsv`.
- Results (`data/land_values_s*.txt`): every pool land is at or above a basic within noise.
  Best Command Tower +1.0 / +1.4, Baxter Building +0.6 / +1.3, Bloodfell Caves +0.6 / +1.1;
  lowest Wind-Scarred Crag -0.26 ± 0.25 (S5), Villainous Hideout +0.09 (S6). So playing all
  17 is right.
- Builder: a land measured clearly worse than a basic (value + 2 se < 0) stays out, and the
  land trim adds measured worth to its rule of thumb. Both Thanos auto-builds unchanged
  (gates S5 -0.49, S6 -0.34, pass).

## 2 Dec: final slot scan of the Session 5 tested list: no swap holds

`examples/slot_scan` on `Brom - Thanos Session 5 (tested).txt` with the refreshed pool
(`research/data/slot_scan_s5_final.txt`). Screen: 41 owned spare cards x the 8 weakest
measured spells (Web Up, Red Hulk, She-Hulk, Attercop, Avengers: Under Siege, Rapid Rescue,
Stony-Voiced Goblins, Stasis Snare), plus basic colour swaps and one land more or fewer:
357 swaps, 1,500 games each. The best screen result (She-Hulk -> Panther Pounce, +1.90 ± 0.87)
and the rest of the top 16 were replayed on two fresh sets of 6,000 games. None gained on
both sets; the best pooled was +0.14 ± 0.31 (She-Hulk -> Swamp). Screen tops of +1 to +2
fell to zero, which is the winner's curse the two-set rule exists for. A 27th land (any
basic for She-Hulk) is level with She-Hulk. The tested list stays the final Session 5 deck.

## 2 Dec: how every card is played and answered (per-card report)

New: `examples/card_play` and per-card events in the simulator's statistics
(`audit::CardEvent`: casts, targets, activations, life, leaving play and why, attacks and
blocks, counters, cards held and never drawn). Statistics never change a game: checked on 400
games with `--check`, and the win rate is identical with and without the report's fixes.
5,000 games of the Session 5 list (1,500 against the table, 3,500 against the peer field):
`research/data/card_play_s5.txt`.

What it shows (per game the card is seen, unless noted):
- Thanos is cast 4.5 times a game (4.0 from the command zone) and powers up 3.8 times; he
  is on the battlefield 1.2 rounds at a time; 15 combat damage and 24 life a game. He goes to
  the command zone when exiled, destroyed or killed (checked in 60 logs). Opponents answer him
  mostly with Celebrate the Mountain-king, The Theorist (bounce), Captain America's Shield
  and Hapatra (tap).
- The Mind Stone blinks Thanos (2,411), Doctor Doom (1,244), Celebrate (931), Web Up (808),
  Stasis Snare (595) and Arbiter of Woe (592). Blinking Thanos over Massacre Wurm or Arbiter
  looked wrong in logs; measured, it is right (two rules retired in `ai::exp`, -0.59 and
  -0.37 points if it doesn't).
- Held to the end of the game most: Arbiter of Woe 30% (needs a creature to sacrifice),
  Zetalpa 24%, Fumigate 23%, Red Hulk 19%, Storm 17%. Nothing is cast at instant speed beyond
  1-2% (Captain Marvel, Stasis Snare and Visions are cast in our main phase; holding them
  measured worse earlier: EOT_DRAW, HOLD_SPARE).
- Targeting: removal and exile pick the best-scored legal target 94-100% of the time (Thor
  and Red Hulk 100%, Web Up and Stasis Snare 94%). She-Hulk's "34% passed over" was the
  report counting Captain America's Shield, which is indestructible; corrected to 5%.
- Biggest damage per game: Thanos 15.0, Massacre Wurm 9.6 (6.5 of it from its drain),
  Zetalpa 7.1, Captain Marvel 5.4, Arbiter 4.8.
- What the opponents use against our cards: Celebrate the Mountain-king (7,800 targets), The
  Theorist (4,500), Captain America's Shield (4,000), Hapatra (2,600), Archive Arbiter (2,300,
  mostly our rocks and enchantments); our creatures are blocked most by Beast tokens and The
  Sentry.
No rule or engine error was found in this pass. Thanos's blocks were not re-tested: blocking
and trading him is known to pay (he comes back with his power-up re-armed).

## 2 Dec: final slot scan of the Session 6 singleton list: two swaps hold

`slot_scan --session 6` on the tested singleton list (37 owned spares x 8 weakest slots plus
land counts, 1,500 games each; singleton adds exclude cards already in the deck). Of 15
candidates confirmed on two fresh sets of 6,000 games, two hold:

- Doc Samson, Super Psychiatrist -> Dependable Quinjet: +1.22 ± 0.41, +0.61 ± 0.41 (pooled +0.92 ± 0.29).
- Plains -> Island: +0.42 ± 0.27, +0.61 ± 0.27 (pooled +0.51 ± 0.19).

Together on 12,000 fresh games: +1.14 ± 0.33 (table +1.16, peer field +1.13). Leave-one-out:
Quinjet adds +0.88, Island adds +0.54, so both stay. Applied to
`league_data/decks/Brom - Thanos Session 6 singleton (tested).txt`; full output in
`research/data/slot_scan_s6_final.txt`.

## 2 Dec: scouting the table (scout tool)

`examples/scout.rs`, 4,000 games of the Session 5 list against the table (old stand-in lists
for Drake, Will and JD; won 71.4%). JD (Nick Fury) is the threat: wins 19.1% and knocks us
out most. His Zetalpa (our win rate 62% when cast vs 75%) and The Sentry (66% vs 75%) are
answered only by our exile cards (Web Up, Celebrate the Mountain-king, Murdock's Crusade);
The Theorist bounces Thanos about 1,000 times. Will's Smaug deals 3.4 damage a game; his
Impact Tremors and Liliana, Dreadhorde General are the other costly cards. Drake is a low
threat. The cast/not-cast gaps are correlations, not measurements. Output in
`research/data/scout_s5.txt`.

## 3 Dec: every card's play reviewed, both lists: no new rule, one play tip

Two passes over how each card is played:

1. **Per-card report** (`examples/card_play`, both lists): the earlier pass.
2. **Per-decision self-review** (`bot_regret`, `GAP=0 SCREEN=30`, all four seats). Session 5 ran 400 games and Session 6 ran 191. Every sampled decision had each option played out 30 times. Tables are in `data/self_review_2026-12-03.txt`.

The self-review first seemed to flag three things:

- **Removal aimed at an opposing commander:** a random other target looked +2.7 ± 1.0 points better.
- **The mulligan's bottom card:** it reuses the mid-game discard rule, which sees no lands in play, so it bottomed Arcane Signet.
- **Damage targets** (Thor, HULK SMASH!) and **She-Hulk's power-up target**.

Most of that was a statistics artifact. Every alternative in a decision is compared with the same single 30-playout batch of the bot's choice, so the alternatives' gains are not independent. Counting each decision once, nothing holds up:

- HULK SMASH! +5.9 ± 3.9 (12 decisions)
- She-Hulk +3.5 ± 3.8 (9)
- Thor +1.5 ± 2.0 (35)
- mulligan bottom +6.2 ± 2.5 (only 5)

Everything else is within ±1. The paired tests settled it either way:

Paired tests, our seat changed, table 30% + peer field 70% (`data/bot_rules_2026-12-03.txt`):

| flag | Session 5 | Session 6 | verdict |
|---|---|---|---|
| SAC_SPENT_CMDR: Arbiter of Woe may sacrifice a spent Thanos | +0.16 ± 0.09, +0.20 ± 0.06 (fresh games) | +0.13 ± 0.06 | right for us; with every seat on it, a seat going back loses nothing (+0.01 ± 0.06) |
| SAGA_NOW: later Saga chapters rated on today's board | -0.36 ± 0.24 | | retired |
| CMDR_TARGET: removal counts a commander 0.5x | -0.37 ± 0.22 | -0.09 ± 0.21 | retired |
| MULL_BOTTOM: opening-hand bottom rule | -0.14 ± 0.07 | +0.12 ± 0.07 | retired (splits by deck) |

The self-review's apparent gains came from that shared-baseline error, not from bot mistakes. The bot plays each of the deck's cards within the noise of its best option. Use `percard2.py`-style clustering (one value per decision) for any later self-review.

SAC_SPENT_CMDR stays an opt-in flag rather than a default:

- Its gain is small, about +0.15.
- With every seat on it, nothing changes.
- Making it a default would bump SIM_VERSION and mean re-measuring every card value, for a shift far inside their error.

For real games, the tip stands: once Thanos's power-up is spent and you can pay to recast him, he is the right creature to sacrifice to Arbiter of Woe.

**Card ratings:** the app's values for both lists (2026-12-01, sim 8, 12,000 games, se 0.4-0.55) agree with the paired slot tests. No bot change was adopted, so they stay current.

## 3 Dec: card values re-measured on fresh games; one more Session 6 swap

`measure_pool` now takes `SEED`. Fresh runs on both final lists (12,000 games per card)
agree with the 1 Dec values (differences spread 0.71 and 0.98 standard errors; Session 5
about 0.3 lower across the board, the final list's context). Pooled into the app's table:
24,000 games per card, se about 0.37.

The values put the weakest list cards within about one se of the best owned cards outside. Slot tests on fresh games (`data/slot_recheck_2026-12-03.txt`):

- **Session 5:** Red Hulk holds against Panther Pounce (-0.28 ± 0.23) and Vampire Nighthawk (-0.07 ± 0.22).
- **Session 6:** Kree Sentinel → Iron Man, Master of Machines +0.43 ± 0.21, then +0.37 ± 0.15 on 40,000 more games. Applied to the tested list. She-Hulk (+0.03) and Doc Samson (-0.14) don't beat Kree Sentinel.

## 3 Dec: fresh-seed slot scans of both lists: no further swap

Every owned spare card x the 8 weakest slots, plus lands, 3,000 games each, then the best 16
on two fresh sets of 12,000 games (SEED=31; `research/data/slot_scan_s*_seed31_2026-12-03.txt`).
- Session 6 (339 candidates): none held on both sets. Closest Web Up -> Forest +0.38 ± 0.21,
  Panther Pounce -> Swamp +0.28 ± 0.20 (each one set only).
- Session 5 (357 candidates): none held. Every swap cutting She-Hulk, Jade Defender came out
  positive (Iron Man +0.37 ± 0.20, Rage into the Valley +0.23 ± 0.21), so both were played on
  40,000 fresh games (SEED=505001): Iron Man -0.01 ± 0.16, Rage +0.00 ± 0.16. Not adopted.
  Both are better against the table stand-ins (+0.31, +0.52) and worse against the peer
  field (-0.14, -0.22): worth a re-check once the pod's current lists are in.
Both lists are final for the owner's pool on the current simulator.

## 3 Dec (evening): other decks' audit - rules, app, tools; bot rules in progress

Ledger with every claim and verdict: `audit/other_decks_audit.md`. Data: each league
stand-in as the audited seat (per-card report 4,000 games, 20 full logs), read by four
readers, every claim re-checked against the log and the card's text; the CLI run as eight
other players. Bot-rule results: `research/data/results.tsv` (`results.py view flags`).
- Rules fixed, each with a test (f0bd8d8): Dictate of Kruphix drew for every player on
  each draw step; "you gain that much life" gained 1 (Bloodthirsty Conqueror); Fynn's
  poison went to a chosen opponent; Thorin's ward for artifacts and creatures was never
  applied; River's Rebuke binned Auras on bounced creatures; a creature copy of an
  Equipment kept equipping; new tokens had power 0 until the next recalc, so no "power 4
  or greater enters" trigger saw a token (Garruk's Beast). Probe snapshot: exactly
  Conqueror, Dictate, Garruk.
- Rejected after checking: Lathliss's four tokens (replayed at the log's commit: Bard, King
  of Dale doubled them), Pym Particles (harmless), Arbiter of Woe (cost counted).
- Data: Karn, Gilded Guardian's cost, mana value and identity (Scryfall) and the Forge import
  tool's twobrid handling; Thranduil, Sindarin Liege's collector number.
- App: the CLI auto-build kept no Prismatic Piper partner; spell-restricted mana (Avengers
  Tower, Castle Doom...) counted as colour sources and fetch lands as colourless; `lands`
  and auto-build split basics differently; a landcycler took a build past the land cap;
  stats, mana and jobs disagreed. All fixed; builder changes judged on the benchmark and
  both gates (variant 1024 = old logic), queued.
- Tools: `card_play` counted no casts for counterspells (paid outside `cast`); fixed.
- Bot rules, round 1 (f0bd8d8, 8,000 paired games each, one seat on two seeds and every
  seat): HERALD_SAFE holds (Thomas +0.67 / +0.65; -0.60 for a seat dropping it),
  COPY_VALUE holds (JD +0.71 / +0.58, Andrew +0.16 / +0.29), SAC_OTHER_COST holds (JD
  +1.21 / +1.19, others +0.0 to +0.3, never positive to drop), EDICT_COUNT rejected (Will
  -0.24 / -0.14: Liliana's -4 is worth firing even at the cost of Smaug). Rounds 2-3 and a
  combined on/off check of everything adopted follow, then SIM_VERSION 9.
- Builder: Drake's auto-build benches Garruk's Uprising (+0.97 +- 0.15 over its filler) and
  Bite Down (+0.47); cause: values borrowed from another deck (A.I.M. Synthoids' Thanos-host
  value) - the per-commander campaign addresses it.

## 4 Dec (night): bot-rule batch closed - ten adopted, three retired; combined check; Javi and John

All runs: `research/data/results.tsv` (`results.py view flags`), raw outputs in
`research/data/flags_*`, 8,000 paired games each, one seat on two seeds and every seat.
- Adopted (6a0cd97, `exp::ADOPTED`; each bit now turns its rule off): HERALD_SAFE,
  COPY_VALUE, SAC_OTHER_COST, PROTECT_FIT (JD +0.67 / +0.26, Spencer +0.14 / +0.04),
  DIES_VALUE (Will +0.30 / +0.37: Getaway Barrel finally cast; 0 elsewhere), COPY_SPELL_VALUE
  (Andrew +0.11 / +0.03: a rating fix that costs nothing), DOUBLE_DAMAGE_VALUE (Andrew +0.21 /
  +0.19), LANDFALL_VALUE (Drake +0.25 / +0.40, Thranduil deck +0.07 / +0.09), LANDFALL_PLANNED
  (Drake +0.76 / +0.82, Thanos S5 +0.32 / +0.06, S6 +0.01 / +0.12, Thranduil deck +0.03 /
  +0.22), EXILE_KEEP (Thomas +0.34 / +0.52, John's Goblin deck +0.07 / +0.02).
- Retired: EDICT_COUNT, LANDFALL_FIRST (forcing the landfall card out cost the Thranduil deck
  -1.1 and Thanos S5 -0.8 while helping Drake +1.7 - the order-only version replaced it),
  SAGA_DRAW_LATE (no effect). EXILE_KEEP's round-2 runs were void (its text check never matched
  the compiled text, "cast ~ for as long as it remains exiled"); fixed and re-run.
- Combined check, all ten switched off (one seat / every seat with one standard seat): Drake
  -1.27 / +1.92, JD -1.81 and -1.68 / +1.90, Thomas -1.12 and -1.20 / +1.24, Will -0.29 / +0.23,
  Javi (new) -0.29 and -0.11 / +0.28, John (new) -0.20 and -0.13; the owner's Thanos lists
  +0.01, +0.04 / -0.08 (S5) and -0.21, +0.17 / +0.01 (S6): the batch helps every deck its
  cards are in and leaves the Thanos lists where they were.
- Javi's and John's stand-ins rebuilt from the owner's description (Javi: Super-Skrull, Elves
  with white removal, BGW; John: Simic, Elrond + The Prismatic Piper on green), with
  `examples/build_standin` (realistic pool in the colours played, known trade picks). Low
  confidence; neither is at the owner's table. Earlier rows on their old decks are labelled
  JaviThranduil / JohnGoblin.
- Builder land rule: counting spell-restricted mana (Villainous Hideout...) for no deck cost a
  Thanos pool 9.6 on the benchmark (-0.33 +- 0.21 on average); it now counts when the
  commander meets the restriction. Both Thanos gates identical under old and new rules;
  benchmark seeds running. The S6 gate under the Session 6 (singleton) setup is -1.52 +- 0.69
  (FAIL, 2 Dec -0.34) under both rules: the builder misses the S6 swaps confirmed since -
  the values issue the campaign addresses (ledger B1). A first S6 gate had been run with
  Session 5 rules by mistake (invalid, kept as such).
- SIM_VERSION stays 8 until the campaign's values replace the shipped table (the campaign
  binary is the final code, commit 6a0cd97; its rows become version 9 then).

## 4 Dec (day): campaign audit - three misplays found from card values, two fixed

Stage 1 of the per-commander campaign (19 of 22 decks so far) gives every card a value in
every deck; cards far below a vanilla creature of their cost, and big one-deck outliers,
were traced in game logs (`card_play`, `sim_log`). Raw files in `research/data/flags_*`,
rows in `results.tsv`, ledger items M16-M19 in `audit/other_decks_audit.md`.
- Iron Man Armor (below the stand-in in 13 of 16 decks, down to -6): the bot animated it
  while attached (it falls off: CR 301.5c) and paid Equip on the animated Armor. ADOPTED
  `ANIMATE_ATTACHED`: the card's value with the rule vs without, six decks on two seeds,
  12 of 12 positive (+0.2 to +3.9). The Armor is in no deck, so nothing else moves.
- Extravagant Replication (-7.6 in Bard the Bowman's deck): copied our own legends (Koma,
  Zetalpa, Bard the Bowman) each upkeep into the legend rule. ADOPTED `COPY_LEGEND`
  (pick by what the copy adds): Bard the Bowman +4.08 / +3.85 (every seat -4.14), Bilbo
  +1.14, Thor +3.38. These three are peer-field opponents: the campaign binary keeps the old
  rule to the end, and the card is re-measured after.
- The Mighty Thor, Jane Foster blinked our own attacking Archive Arbiter (out of combat, 4
  damage lost) for its arrival. REJECTED `BLINK_ATTACKER`: -0.17 / -0.57 on the Thor deck
  (+0.39 to drop it) - the second arrival is worth the damage more often than not.
- Checked, no fault: The Ten Rings (hand size ten applied - CORRECTED later the same day:
  stage 2 confirmed -8.5 in Bard, King of Dale's deck and the games show it decking a
  60-card deck; candidate `DRAW_ENGINE_DECK`, ledger M17), Ravenous Amulet (never
  sacrifices good creatures; weak without fodder), Celebrate the Mountain-king's "0
  candidates" line (per opponent, correct).
- Tools: `measure_commander` now plays the deck's own spells in the first chunk only
  (about a fifth of the games; identical values, checked on 153); the campaign's remaining
  decks run on that binary. `group_measure` (2x2 card-group test) and `card_mechanics`
  (rules-text payoff/enabler tags) are ready for the card-group study.

## 5 Dec: a version bump switched every card value off; older values are now a labelled fallback

The builder benchmark (`builder_bench <s5 data> 1000`, 44 decks) fell from 25.37% to 12.25%
across the rules merge (baselines, `research/baselines/`). Cause confirmed: the shipped values
are stamped 8 and `simvalues` counted only rows of the current `SIM_VERSION` (10), so the
builder had no measured value at all. With the same file restamped to 10 the panel is back
at 25.30%. Changed (`SimValues::current`): a card with no current-version row uses its
newest older rows, reported as stale in the app and in tool output; `MSH_STRICT_VALUES=1`
(or `set_strict`) keeps the old current-only reading for research that must not mix
simulators. On the untouched values file the benchmark is 25.30% again ("1200 cards use
stale values"). The values are still stale: the re-measurement on the final rules is
`research/data/campaign_e1ce5a3/` (stage 1 on version 10 is a screening pass; stage 2 and
the export wait for the rules batch in progress).

## 5 Dec: pilot proposal P2 - attacks see a kill by commander damage (`CMDR_LETHAL`)

From `research/ai/forge-ai-comparison.md`. The attack planner's lethal search looked at
life only; blocks already knew that 21 combat damage from one commander kills (CR 903.10a,
checked against the current Comprehensive Rules: "21 or more combat damage by the same commander over the course of the game"). With the flag, a
commander whose damage gets past a block by everything that could block it (unblockable
by what they have, or trample over all of their toughness) and reaches 21 with what it already dealt
attacks that player like any lethal swing, and the middle-rounds hold lets it go.

`policy_ab`, 12,000 paired games a deck, commit 961a4d1 (SIM_VERSION 12), rows in
`research/data/results.tsv`, raw output in `research/data/pilot_ab/`:

| Deck | One seat | Fresh seed (77001) | Every seat, a seat that stops |
|---|---|---|---|
| Thanos Session 5 | +0.03 ± 0.02 | +0.05 ± 0.03 | -0.03 ± 0.02 |
| Thanos Session 6 | +0.01 ± 0.03 | +0.03 ± 0.03 | -0.01 ± 0.03 |
| Drake | -0.01 ± 0.01 | +0.01 ± 0.01 | +0.01 ± 0.01 |
| Will | +0.08 ± 0.03 | +0.07 ± 0.03 | -0.08 ± 0.02 |
| JD | 0.00 | 0.00 | 0.00 |
| Andrew | 0.00 | 0.00 | 0.00 |
| Spencer | +0.02 ± 0.01 | +0.03 ± 0.01 | -0.02 ± 0.01 |
| Mean | +0.019 ± 0.007 | +0.027 ± 0.008 | -0.019 ± 0.006 |

The same three passes on the main of before the 5 Dec rules merges (522aaf9) gave +0.017 ±
0.006, +0.021 ± 0.008 and -0.016 ± 0.006. How often: the rule finds a kill in 15 of 1,000
games of the Session 5 list (players killed by its commander damage 34 -> 37 per 1,000),
14 of Will's (16 -> 22), 3 of Drake's. Speed: +0.2% instructions a game under callgrind
(`sim_bench`, 400 games). Five wall-clock runs of each side differed by 5% among
themselves on the cloud machine, so wall-clock time cannot show a 2% gate there; the
instruction count is the figure to use.

Correction (review of PR 17, same day): these numbers were measured with a rule that let
only the defender's toughest blocker soak a trampling commander, so it announced some
kills that a double block stops (8/8 trample, 14 dealt, two 1/1s: 6 gets through, 20). The
rule now subtracts every creature that can block; the seven-deck recipe is being re-run on
it and the numbers above stand only for the earlier version. Also: one seat and every seat
share a seed and mirror each other, so the table holds two independent measurements, not
three.

Verdict (earlier version): small, positive, more than two standard errors above zero on both seeds, and a
seat that stops loses the same. It clears the near-free bar of the report. The flag stays
off in this change; it joins `exp::ADOPTED` with the next batch of bot rules, with one
SIM_VERSION bump for the batch (values are being re-measured on 12 now).

## 5 Dec: pilot proposal P5 - danger weighted by who attacks whom (`DANGER_WEIGHTED`): not shown

From `research/ai/forge-ai-comparison.md`. `danger_before_turn` (the damage that may come
at us before our next turn; it prices life in blocks and combat removal) counts four
fifths of the power of every opponent who acts before us. With the flag each opponent's
power counts by how much that opponent wants to hurt us: its own attack weight for us
(`weight` plus `alarm`, the figure its attack planner uses) as a share of its weights for
all its opponents, scaled so an even table gives today's four fifths, capped at all of it.
(The report suggested `crack_back`'s two fixed weights; those depend on whom we attacked
this turn, which a blocker doesn't have, so the attack weights stand in.)

`policy_ab`, 12,000 paired games a deck, commit 3f896a1 (SIM_VERSION 12):

| Deck | One seat | Every seat, a seat that stops | Fresh seed (77001) |
|---|---|---|---|
| Thanos Session 5 | +0.14 ± 0.06 | -0.11 ± 0.06 | +0.02 ± 0.06 |
| Thanos Session 6 | 0.00 ± 0.05 | +0.02 ± 0.05 | 0.00 ± 0.06 |
| Drake | -0.04 ± 0.04 | +0.04 ± 0.03 | +0.03 ± 0.03 |
| Will | +0.05 ± 0.02 | -0.04 ± 0.02 | not run |
| JD | -0.02 ± 0.04 | +0.05 ± 0.04 | not run |
| Andrew | -0.03 ± 0.03 | +0.01 ± 0.03 | not run |
| Spencer | +0.01 ± 0.01 | -0.01 ± 0.01 | not run |
| Mean | +0.016 ± 0.015 | -0.006 ± 0.014 | |

The fresh-seed pass was cut short by a machine restart after three decks and not resumed:
the first pass already misses the bar (the pooled gain is one standard error from zero),
and the one deck that looked positive, Session 5, came back at +0.02 on fresh games.

Verdict: not shown. The effect, if any, is under 0.05 points either way; the flat four
fifths was not hiding a larger error. The flag stays in the code, off, with its test.


## 5 Dec (later): card values re-measured on SIM_VERSION 12 and shipped

Campaign `research/data/campaign_c3e1684/` (main c3e1684, the final rules batch): the 22
decks, `measure_commander`, table 30% / peer field 70% kept apart. Stage 1 every legal
nonland card on 500 paired games (seed 1): 14,110 values. Stage 2 by `stage2_pick.py`
(rules fixed before the data): 4,972 values on 1,500 more games (seed 2) - (a) disagree
between decks 4,838, (b) top 25 of a deck 550, (c) |z| >= 3 deviation 31. Ran on GitHub
runners, one job per deck, from inputs frozen in the repo with checksums; the binary's
commit, compiler and checksum are in `BINARY_s1.txt` / `BINARY_s2.txt`. A cloud-box build
gave the same values as the runner on the screening campaign (329 of 329 rows identical).

Shipped as `data/sim_card_values_default.tsv` (`export_values.py --commit c3e1684 --sim 12`,
stages pooled by inverse variance). Builder benchmark, `builder_bench <s5 data> 1000`, 44
decks, all on the version-12 code (`data/builder_bench_v12_*_2026-12-05.txt`):
- old version-8 values through the stale fallback: 25.29%
- stage 1 only: 35.61%
- the export (stages 1 and 2): 37.74%
The gain is mostly coverage: the old file had one deck's worth of rows for most commanders
(33 cards each) and every card only in the Thanos host; the new one has every legal card
in each of the 22 decks, so a commander's own measurements lead in the builder. Caveat: the
panel's opponents are the table and peer field the values were measured against (other
games, same decks), so the figure says the builder now builds much better against this
field, not how much of that carries to other opponents.

Not covered: land-against-a-basic values (`measure_lands`) are not part of the campaign;
the 34 rows of both Thanos lists are carried over from version 8 and marked stale by the
app. The owner's confirmed swaps, A7, B1 and `OWN_SE_MAX` are not re-checked on these values.

## 5 Dec (night): land values of both Thanos lists on SIM_VERSION 12

`measure_lands`, each nonbasic land of the list against its most common basic, 24,000
games (table 30% / peer field 70%), code of c3e1684 (`data/campaign_c3e1684/lands/`).
Session 5 / Session 6, win-rate points, ± about 0.24: Command Tower +1.21 / +1.32, Baxter
Building +0.75 / +1.77, Dismal Backwater +0.71 / +1.11, Jungle Hollow +0.66 / +1.02,
Bloodfell Caves +0.55 / +0.88, Surveillance Room +0.49 / +0.82. At or below a basic in both
lists: Villainous Hideout -0.54 / -0.12, Tranquil Cove -0.04 / -0.06; one set of games, so
candidates to test against a basic on fresh games, not recommendations. The shipped file
now has no version-8 row left.

## 5 Dec: pilot proposal P1 - the attack hold asks about the race (`RACE_HOLD`)

From `research/ai/forge-ai-comparison.md`. Today's hold: in rounds 5-10 an attack with one
to three tapping attackers that can't kill and can be blocked is not made, except with a
lifelink attacker of 3 power in a power-up commander deck. With the flag the round window
and the lifelink exception go, and the position decides: such an attack is held, in any
round, when the share of our life it exposes (the extra expected crack-back with those
creatures tapped, `crack_back` out minus home, less what our lifelink attackers gain) is
more than `MSH_RACE_K` (0.2) times the share of the defenders' life it takes (attacker
damage over defender life, half if it can be blocked). Kills, unblockable attacks,
vigilance and must-attack creatures go as before; `NO_HOLD_MID` still turns holding off.

`policy_ab`, 12,000 paired games a deck, commit 6953240 (SIM_VERSION 12), against today's
default:

| Deck | One seat | Fresh seed (77001) | Every seat, a seat that goes back |
|---|---|---|---|
| Thanos Session 5 | +1.24 ± 0.23 | +1.35 ± 0.22 | -0.84 ± 0.23 |
| Thanos Session 6 | +1.02 ± 0.22 | +0.75 ± 0.22 | -1.00 ± 0.22 |
| Drake | +0.18 ± 0.10 | +0.17 ± 0.11 | -0.30 ± 0.11 |
| Will | +0.01 ± 0.13 | +0.08 ± 0.13 | +0.21 ± 0.13 |
| JD | +0.24 ± 0.17 | -0.05 ± 0.17 | +0.02 ± 0.17 |
| Andrew | +0.13 ± 0.08 | +0.15 ± 0.08 | +0.04 ± 0.08 |
| Spencer | -0.08 ± 0.07 | 0.00 ± 0.07 | +0.13 ± 0.07 |
| Mean | +0.39 ± 0.06 | +0.35 ± 0.06 | -0.25 ± 0.06 |

(One seat and every seat share a seed; the fresh seed is the independent repeat.)

- Against no hold at all, same games (`race_hold_vs_no_hold.txt`): Session 5 no hold -0.69
  ± 0.23, race hold +1.24; Drake no hold -0.46 ± 0.14, race hold +0.18; Will no hold -0.19 ± 0.18, race hold +0.01. The old finding
  that holding in every round loses 2.4 points was about holding regardless of the board.
- Tuning on Session 5, 3,000 games, one seat: K = 1 -0.3, 0.5 +0.7, 0.2 +1.5, 0.1 +1.6,
  0 +1.6 (± 0.5); no limit on the number of attackers +1.3. The defenders' side of the
  race adds little. What the rule really says is: a small blockable attack is not worth
  opening ourselves at all, in any round, unless lifelink pays for it or the defender is
  nearly dead. The gain is concentrated in the two Thanos lists; the other five decks are
  between -0.08 and +0.24.
- The lifelink exception is replaced, not kept: life gained counts in our side, and the
  Thanos lists gain against today's default on both seeds.
- Where it does not help: Spencer (-0.08 one seat, +0.13 ± 0.07 for a seat going back) and
  Will (+0.21 ± 0.13 for a seat going back) are within two standard errors of zero but on
  the wrong side.
- Speed: with every seat playing it, games last 1.8% more rounds (17.02 to 17.32 over
  3,000 pool games) and `sim_bench` executes 4.5% more instructions a game (callgrind, 400
  games). That is over the 2% gate of the report. About 2 points of it are longer games,
  which no code change removes; the rest is the rule's two extra crack-back estimates
  each time attacks are planned.

Verdict: clears the win-rate bar on both seeds and holds with every seat; misses the speed
gate. Recommended for adoption with the slowdown accepted (the simulator runs about three
times the 2,000 games a minute floor per core). Decided for the batch (coordinator, 5 Dec):
adopt with the slowdown accepted, since the gate guards the floor and the floor is not near.
Main has moved to SIM_VERSION 13 since these games; the review of that bump found 0 of
10,000 league games and at most 0.1% of peer games changed, so the numbers carry over.



## 5 Dec: pilot proposal P3 - the win predictor refitted (`WIN_SCORE_V2`): not shown

`weight` (who the bots attack, target and counter) reads who is likeliest to win from a
five-term fit made before the rules audits. `ai::exp::WIN_SCORE_V2` (bit 51, off) reads it
from a refit instead: ten terms (life, hand, power, lands, board, evasive power, commander
damage taken, mana rocks, commander out, creatures), separate coefficients to round 6 and
after. `examples/win_fit.rs` writes one row a player a round from played games,
`research/tools/win_fit.py` fits a conditional logit on them. On 30,000 games of the seven
decks (code of 7f74775, SIM_VERSION 12), held-out games: the leader the old fit names goes
on to win 34.5% of the time (log loss 1.430); five terms refitted 36.3%; ten terms 37.2%;
ten terms split at round 6 37.7% (1.278).

A better forecast did not become a clearly better pilot. `policy_ab`, 12,000 paired games a
deck, seven decks (rows in `research/data/results.tsv`, raw output
`research/data/pilot_ab/WIN_SCORE_V2_*`; the binary is the flag on 7f74775):

| | mean | S5 | S6 | Drake | Will | JD | Andrew | Spencer |
|---|---|---|---|---|---|---|---|---|
| one seat | +0.25 ± 0.08 | +0.61 ± 0.32 | +0.71 ± 0.31 | +0.06 ± 0.12 | -0.04 ± 0.16 | +0.52 ± 0.20 | +0.02 ± 0.11 | -0.12 ± 0.08 |
| one seat, fresh seed | +0.16 ± 0.08 | +0.57 ± 0.32 | +0.68 ± 0.31 | -0.05 ± 0.12 | -0.28 ± 0.16 | +0.15 ± 0.20 | -0.08 ± 0.11 | +0.12 ± 0.08 |
| every seat, a seat goes back | -0.04 ± 0.08 | -0.37 ± 0.31 | -0.03 ± 0.30 | -0.22 ± 0.14 | +0.25 ± 0.16 | -0.17 ± 0.20 | +0.15 ± 0.11 | +0.10 ± 0.08 |

Verdict: not shown. The mean is under the +0.3 bar on both seeds, and when the whole table
plays it a seat loses nothing by going back. What does repeat: both Thanos lists gain about
+0.6 as the one seat on both seeds (each about two standard errors on its own, +0.64 ± 0.16
over the four runs), while Will's Smaug is flat to negative. So the refit may suit the
Thanos lists and not the table; a per-deck use of it is a separate question that these runs
don't answer. The flag stays off and is not a candidate for the adoption batch. Main has
moved to SIM_VERSION 13 since these games; the numbers are on version-12 code.

Tool fix with it: `results.py import-ab` now reads flag names with a digit in them.

## 5 Dec: some decks need to be played differently (`DECK_PROFILE`)

The owner's point, and the measurements agree: a rule can be right for one deck and wrong
for the table. `WIN_SCORE_V2` above failed as a rule for every deck but both Thanos lists
gained on both seeds; the retired `LANDFALL_FIRST` was Drake +1.7, Javi -0.9. So a deck can
now carry its own play settings: `ai::deck_profile(commander)` names the `ai::exp` rules
that are flipped for the seat of that deck, behind `ai::exp::DECK_PROFILE` (bit 53, off:
no game changes until the adoption batch turns it on).

The bar for a deck's entry: the deck's own one-seat gain is at least +0.3 and two standard
errors over zero, pooled over at least three seeds, with no seed negative, measured with
the adopted rules on (added at the adoption of 14: an entry measured on older defaults can
overlap a rule adopted since). One seat is the right test here, because the setting is
only ever played by that deck.

First entry, Thanos reads the refitted win predictor. `WIN_SCORE_V2`, one seat, 12,000
paired games a seed (seeds 4242001 / 77001 / 88001; the third run after the decks were
picked, to guard against having picked them on noise):

| deck | three seeds | pooled |
|---|---|---|
| Thanos Session 5 | +0.61 / +0.57 / +0.69 | +0.62 ± 0.18 |
| Thanos Session 6 | +0.71 / +0.68 / +0.17 | +0.52 ± 0.18 |
| JD | +0.52 / +0.15 / +0.33 | +0.33 ± 0.12 |
| Will | -0.04 / -0.28 / -0.20 | -0.17 ± 0.09 |

Both Thanos lists pass. JD meets the bar narrowly and is left out for now (a candidate:
it changes how an opponent of the owner's deck is played, which moves the field the card
values are measured against). Will is why the rule cannot be for everyone. End to end with
the switch itself: Session 5 +0.61 ± 0.32 (the same games as the rule's own flag), Will
exactly 0.

Next: settings that follow from what a deck holds rather than from its commander's name,
so decks the builder makes get them too; and a sweep of the existing rules deck by deck.

## 5 Dec (evening): pilot batch adopted (SIM_VERSION 14)

Two rules join `ai::exp::ADOPTED`, so they play by default and their bits turn them off:
`CMDR_LETHAL` and `RACE_HOLD`. `WIN_SCORE_V2`, `DANGER_WEIGHTED` and `DECK_PROFILE` stay
off.

Why `DECK_PROFILE` stays off (review of the adoption PR): with `RACE_HOLD` adopted, the
Thanos entry is worth about nothing. Dropping it from the batch costs 0.07 ± 0.14 over six
runs, against +0.5 when it was measured on the old defaults: the race hold and the refitted
predictor fix overlapping mistakes in who Thanos attacks and when. The switch and the entry
stay in the code, off. The entry bar gains a rule: a deck's entry is measured with the
adopted rules on, and re-measured after each adoption batch. The batch shares one version bump, 13 to 14. The version-12 numbers
above carry over to 13, because the review of that bump found 0 of 10,000 league games
and at most 0.1% of peer games played differently.

`CMDR_LETHAL` re-run after the double-block fix (PR 21), same recipe, raw output
`research/data/pilot_ab/CMDR_LETHAL_FIX_*` (three decimals): one seat +0.018 ± 0.006
(Will +0.07, Session 5 +0.03, Spencer +0.03, Session 6 +0.01, Drake -0.01, JD and Andrew
0); fresh seed +0.028 ± 0.007; every seat, a seat that stops -0.020 ± 0.006. Unchanged from
the run before the fix, and it still clears the near-free bar.

`DECK_PROFILE`, after review of PR 37 (measured on the old defaults, before the finding
above):
- The Thanos entry no longer applies to every Thanos deck. It applies to Brom's two lists
  and close variants of them: at least three quarters of the distinct card names on each
  side are on the other. The peer field's Thanos list shares 15 of 59 names with either
  list, so it plays like every deck, and the field the card values are measured against
  does not move. A builder variant of Brom's lists (a few swaps) keeps the setting.
- Session 6 was weaker on the seed run after the decks were picked (+0.17). Two more seeds
  for both lists, so three run after the pick:

| list | 88001 / 99001 / 110001 | after the pick | all five seeds |
|---|---|---|---|
| Session 5 | +0.69 / +0.19 / +0.66 | +0.51 ± 0.18 | +0.54 ± 0.14 |
| Session 6 | +0.17 / +0.63 / +0.50 | +0.43 ± 0.18 | +0.54 ± 0.14 |

  Both hold out of sample.

Spencer and `RACE_HOLD`: the review of PR 36 suggested leaving Spencer's deck out. Its
pooled figure is -0.04 ± 0.05, not distinguishable from zero and short of the entry bar,
so it plays the rule like every deck.

Speed, and the next baseline for the speed gate: `sim_bench /tmp/run 400` under callgrind
(the data dir is `data/*` plus `research/s5_setup/*`), main (ab04c55) before
this batch against the batch: 31.59e9 -> 32.97e9 instructions, +4.4% (79.0M -> 82.4M a
game). The review of PR 36 measured +4.1% with every seat playing `RACE_HOLD`; the rest is
noise between the two benches plus `CMDR_LETHAL`'s 0.2%. Later speed gates compare against
82.4M instructions a game on this bench: `sim_bench <dir> 400` built with `--release` at
commit 85cb126 (main after the batch; dee3c7a on the branch measured the same 32.97e9),
`<dir>` holding the files of `data/` and `research/s5_setup/` copied into one folder,
counted with `valgrind --tool=callgrind` ("Collected" over 400 games).

## 6 Dec: S3b guards for announced targets - `HELP_TARGET_FITS`, `DESTROY_NEEDS_VICTIM`: not shown, kept off

Two bot guards the stack design asks for before targets are announced on cast (design
3.5; `compile::ANNOUNCE_TARGETS`, false on main). Measured in a scratch build with that
switch on, since that is where they matter.

- `HELP_TARGET_FITS` (bit 54): `protect_from` casts a protection spell only when it can
  target the threatened permanent (the kind its target names, and not "an opponent
  controls"). The case that set it off: Take Up the Shield ("target creature") cast to save
  Hawkeye's Bow, an artifact.
- `DESTROY_NEEDS_VICTIM` (bit 55): a "destroy target ..." spell from hand is kept when no
  candidate is an opponent's permanent without indestructible. It checks every path the
  bot casts from hand: main phase, instant speed (`cast_instant`) and end of turn. A first
  build checked only the main phase and missed instant-speed removal.

`policy_ab`, 12,000 paired games a deck, SIM_VERSION 14 with the adopted rules on;
`HELP_TARGET_FITS` at commit f5431e6, `DESTROY_NEEDS_VICTIM` at ce32773:

| Deck | Help: one seat | Help: a seat that stops | Help: fresh seed (77001) | Destroy: one seat | Destroy: a seat that stops |
|---|---|---|---|---|---|
| Thanos Session 5 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| Thanos Session 6 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| Drake | -0.046 ± 0.017 | +0.038 ± 0.017 | +0.005 ± 0.016 | 0.000 | 0.000 |
| Will | +0.013 ± 0.019 | -0.013 ± 0.019 | +0.035 ± 0.020 | 0.000 | 0.000 |
| JD | +0.047 ± 0.034 | -0.047 ± 0.034 | +0.055 ± 0.037 | 0.000 | 0.000 |
| Andrew | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| Spencer | -0.003 ± 0.003 | +0.003 ± 0.003 | -0.003 ± 0.006 | 0.000 | 0.000 |
| Mean | +0.002 ± 0.006 | -0.003 ± 0.006 | +0.013 ± 0.006 | 0.000 | 0.000 |

The helpful-spell guard changes a few games in the decks that hold protection instants,
and nothing that clears the bar. The destroy guard plays the same games in every run here,
because none of the seven league decks casts a destroy spell with nothing to destroy, and
the peer decks that do play the flag in both arms of the test (`MSH_AI_EXP` sets every seat,
the base seat included). The guard is not dead code: the review of PR 57 found Luminous
Rebuke valued at 9.2 and cast into an empty board in peer games, which the guard stops.
Its fresh-seed pass was cut short by a machine restart and not resumed. Both stay off.
They are there for when announced targets go live, so the bot doesn't cast into a target it
has to take but doesn't want. Raw files are in `research/data/pilot_ab/`.

82.4M instructions a game on this bench.

## 6 Dec: card values re-measured on SIM_VERSION 14; games per card, not the engine change, limited them

Campaign `research/data/campaign_85cb126/` (main 85cb126: `CMDR_LETHAL` and `RACE_HOLD`
adopted), the 22 decks and frozen inputs of the earlier campaigns. Builder benchmark,
`builder_bench <s5 data> 1000`, 44 decks, all on the version-14 code, seeds 0 / 9 / 3 / 5
(`data/builder_bench_v14/`):
- version-12 values (shipped, stale fallback): 37.73 / 37.21 / 38.26 / 37.12
- version 14, stages 1 + 2 (500 games, 2,000 for 6,868 picks): 37.43 / 36.67 / 37.72 / 36.63
- version 12 and 14 pooled per card and deck (experiment): 38.83 / 37.78
- version 14, stages 1 + 2 + 3 (every card again, 1,500 games: at least 2,000 each):
  **39.62 / 39.25 / 40.70 / 38.76**, +2.00 on average over the version-12 values (shipped)
The version-12 and version-14 stage 1+2 values agree within noise (per value z: mean -0.03,
sd 0.87; 4 of 14,110 beyond 3), so the bot batch barely moved any card's value; the second
set scoring lower was one campaign's luck, and pooling or more games removed it. Lesson:
one campaign's value noise moves the benchmark by about half a point, and 500-game rows are
too noisy for the builder; judge a value set on several seeds, and measure every card to
at least 2,000 games.

Both Thanos lists' lands on version 14 (lands stage of the workflow, run 47562202418,
24,000 games each): `data/campaign_85cb126/lands/`.

## 6 Dec: S3b "spoken for" set for stacked triggers (`SPOKEN_FOR`): not shown, kept off

The third S3b guard (design 3.5 item 1), bit 56. Since triggered abilities announce their
targets as they go on the stack (S3a part 9, CR 603.3d), two harmful single-target triggers
of one player that are put on the stack together could both aim at one creature, leaving
the second with nothing to do. With the flag, a destroy, exile or bounce target avoids what
an ability of the same player already on the stack has announced. When every candidate is
spoken for, it picks among them as usual (`resolve.rs`, `choose_new`).

`policy_ab`, 12,000 paired games a deck, SIM_VERSION 14 with the adopted rules on, the
announce switch on in a scratch build, commit 663a182 (on part 9's branch): exactly 0.000
on all seven decks (both Thanos lists, Drake, Will, JD, Andrew, Spencer), one seat and a
seat that stops. A probe before building it found the same: in league and peer games, one
player's stacked triggers share targets only when they put +1/+1 counters, where both
apply anyway. No pool card pairs two harmful triggers this way today. The fresh-seed pass
was stopped once both passes read exactly 0. The flag stays off, ready for cards that
stack two such triggers (the test uses two copies of a landfall "destroy target creature"
trigger).

## 6 Dec: old-branch bot rules re-measured on SIM 15 and adopted: `ACT_PAY`, `DRAW_ENGINE_DECK`, `MAY_DRAW_X`, `WHEEL_HAND`, `COPY_NEXT_CAST`; `DRAW_DOUBLE_COUNT` retired

The old default branch (`claude/optimistic-einstein-bj2n3p`) adopted these five on its
own engine (inventory: `/mnt/project-files/audit/old-branch-delta.md`). `MAY_DRAW_X`,
`WHEEL_HAND` and `COPY_NEXT_CAST` are ported here (bits 57-59; WHEEL_HAND without the
later "never wheel for the story's damage alone" reason). `ACT_PAY` (39) and
`DRAW_ENGINE_DECK` (40) were already on main, off. Each was re-measured on main's SIM 15
engine (63f3ed5, L2 included) with the adopted rules on, the way the old branch measured
it: the card's value as an outside card (`measure_commander`, 2,000 games per run, table
30% / peer field 70%), once with no flag and once with the rule on every seat
(`MSH_AI_EXP`), same seed, on the decks the old branch used. The difference is the rule's
worth to the card; its se treats the two runs as unpaired, which overstates it.

Seed 141001:

| Rule (card) | Mean over decks | Per deck |
|---|---|---|
| `MAY_DRAW_X` (Uncover the Moon-Letters) | +1.22 ± 0.44 | Andrew +0.20, Drake +0.20, Bard, King of Dale +2.75, Bilbo +1.20, King T'Challa +1.25, Vraska +1.70 |
| `WHEEL_HAND` (Balin, Loremaster) | +1.02 ± 0.62 | Thomas +0.80, Bifur +0.60, Vraska +1.65 |
| `COPY_NEXT_CAST` (Way of the Cryomancer) | +2.42 ± 0.46 | John +1.65, Bard the Bowman +2.95, Bilbo +2.50, King T'Challa +1.15, Thor +1.85, Vraska +4.40 |
| `ACT_PAY` (Way of the Deathbringer) | +1.83 ± 0.39 | Thanos S5 +2.80, JD +1.35, Javi +1.25, Will -0.05, Black Widow +3.60, Elenda +2.00 |
| `DRAW_ENGINE_DECK` (The Ten Rings) | +2.42 ± 0.48 | Thanos S5 +1.85, John -0.25, Will -0.05, Bard, King of Dale +7.20, Bard the Bowman +3.70, Storm +2.10 |

The old branch's two seeds on its engine: +0.52 ± 0.22, Balin +0.35 to +1.60, +1.70 ±
0.29, +1.11 ± 0.24 and +1.43 ± 0.30. Nothing is clearly negative here.

All five together on the league decks (`policy_ab`, 12,000 paired games, seed 4242001):
Thomas's deck, the one league deck that holds one of the cards (Balin), +0.27 ± 0.11 one
seat and -0.27 ± 0.10 a seat that stops. Both Thanos lists, Drake, Will, JD, Andrew and
Spencer: exactly 0 in both passes, since they hold none of the cards.

Speed: `sim_bench /tmp/run 400` under callgrind, main 63f3ed5 32.568e9 instructions, with
the five adopted 32.567e9: no change.

`DRAW_DOUBLE_COUNT` (bit 41) is removed. It was off, and the old branch measured it
negative (-1.16 / -0.08). The bit stays unused.

SIM_VERSION stays at 15: these land with the L2 batch's bump (agreed with the stack
thread), and the value re-measure on 15 comes after both. Rows are in `results.tsv`, raw
files in `research/data/pilot_ab/port_sim15/` and `PORT_BATCH_*`.

## 6 Dec: card values re-measured on SIM_VERSION 15; small gain, The Ten Rings fixed

Campaign `research/data/campaign_b732666/` (main b732666: the pilot adoption batch of PR 65),
same decks, frozen inputs and seeds as the version-14 campaign: stages 1 + 2 + 3 (every card
at least 2,000 games, the 6,699 picks 3,500) and both Thanos lists' lands. Builder benchmark
against the version-14 values on version-15 code, seeds 0 / 41 / 43 / 47
(`data/builder_bench_v15/`): +0.41 / +0.09 / +0.10 / +0.48, ahead on all four. Same seeds, so
unchanged cards keep their values (per value z sd 0.23); the cards the new rules play
differently move, most of all The Ten Rings in Bard, King of Dale, -9.5 to -1.7, as the
audit's flag measurement predicted. PR 61's pooled own-value rule still holds on these
values: the old per-row rule scores +0.02 / -0.15 / -0.09 / -0.10 against it.

## 6 Dec: per-deck sweep of the bot rules on the Thanos lists (SIM 15): no deck entry

Each bot rule was flipped for one seat of each Thanos list against the SIM 15 defaults,
with the seven adopted rules on. `policy_ab`, 4,000 paired games a run, seed 151001,
binary built from main b732666. The data folder is main's `data/` plus
`research/s5_setup/`, copied into one folder at b732666. Table base: Session 5 68.00%,
Session 6 65.95%. (A first run used a folder still holding the card values from before
PR 58. It was redone because its table half didn't reproduce.)

A positive number means the flipped bit helps that deck. For an adopted rule, the flip
turns it off. `DECK_PROFILE` switches on the profile's Thanos entry, which is
`WIN_SCORE_V2` for both lists, so its numbers are the same.

46 rules were swept, 92 runs. 25 rules read exactly 0 on both lists because the decks hold
none of the cards they handle:

SAVE_POWERUP, EXILE_KEEP, ANIMATE_ATTACHED, MAY_DRAW_X, PROTECT_FIT, WHEEL_HAND,
LIFELINK_SWING, ENGINE_REARM, SAC_OTHER_COST, COPY_LEGEND, DIES_VALUE, SECOND_STRIKE_TRICK,
LANDFALL_VALUE, KICK_CHOICE, ENGINE_EARLY, FINALE_X, SAC_POWER, DRAW_ENGINE_DECK,
DOUBLE_DAMAGE_VALUE, COPY_VALUE, MULTI_BLOCK, COPY_SPELL_VALUE, COPY_NEXT_CAST,
HERALD_SAFE, ACT_PAY.

The other 21:

| Rule flipped | Session 5 | Session 6 |
|---|---|---|
| DRAW_FIRST | +0.15 ± 0.10 | -0.08 ± 0.12 |
| POWERUP_PRECOMBAT | +0.26 ± 0.21 | +0.06 ± 0.20 |
| POWERUP_ROCK_FIRST | +0.50 ± 0.42 | +0.28 ± 0.37 |
| WIPE_LATER | -0.12 ± 0.37 | +0.43 ± 0.36 |
| LANDFALL_PLANNED | -0.60 ± 0.24 | +0.20 ± 0.21 |
| SAC_SPENT_CMDR | +0.12 ± 0.15 | +0.12 ± 0.16 |
| MULL_OLD | +0.02 ± 0.30 | -0.68 ± 0.30 |
| WIN_SCORE_V2 | -0.17 ± 0.57 | +0.02 ± 0.53 |
| DECK_PROFILE | -0.17 ± 0.57 | +0.02 ± 0.53 |
| CMDR_LETHAL (off) | -0.16 ± 0.06 | -0.02 ± 0.05 |
| ENGINE_PRECIOUS | -0.10 ± 0.13 | -0.20 ± 0.12 |
| DIG_DEPTH | -0.29 ± 0.36 | -0.30 ± 0.36 |
| DANGER_WEIGHTED | -0.09 ± 0.11 | -0.14 ± 0.10 |
| WIPE_SOONER | -0.36 ± 0.35 | -0.95 ± 0.35 |
| RACE_HOLD (off) | -0.76 ± 0.38 | -0.67 ± 0.40 |
| OLD_RATINGS | -0.64 ± 0.34 | -1.14 ± 0.45 |
| NO_POWERUP_DRAW | -1.70 ± 0.60 | -1.09 ± 0.56 |
| NO_POWERUP_WAIT | -0.96 ± 0.49 | -1.12 ± 0.47 |
| NO_POWERUP_STYLE | -0.90 ± 0.43 | -1.16 ± 0.40 |
| WIDE_SWING | -0.52 ± 0.24 | -0.72 ± 0.23 |
| NO_HOLD_MID | -2.17 ± 0.48 | -1.42 ± 0.46 |

Three rules were not swept: `HELP_TARGET_FITS`, `DESTROY_NEEDS_VICTIM` and `SPOKEN_FOR`.
They act only with announced targets (`compile::ANNOUNCE_TARGETS`, off on main), so a flip
plays the same games.

No rule reaches 2 se on either list. The two largest Session 6 leads were re-run on three
fresh seeds at 12,000 games on the same data:
- `WIPE_LATER`: -0.46 ± 0.21, +0.11 ± 0.22, -0.39 ± 0.21.
- `POWERUP_ROCK_FIRST`: +0.41 ± 0.23, -0.04 ± 0.23, -0.12 ± 0.22.

Neither meets the entry bar (+0.3 and 2 se over 3+ seeds, none negative). Both lists play
the table defaults, and `deck_profile` keeps its single Thanos entry, which is off. With
nothing deck-specific to key on, settings derived from deck contents for builder decks
would have nothing to set yet. They wait for a rule that helps one kind of deck and hurts
another.

## 6 Dec: S3b guards adopted at SIM 16 - `HELP_TARGET_FITS`, `DESTROY_NEEDS_VICTIM`, `SPOKEN_FOR`

With targets announced in play (S3b, `ANNOUNCE_TARGETS` on, SIM_VERSION 16) the three
guards are adopted (`exp::ADOPTED`; their bits now play the old way). Measured by the pilot
thread on the S3b engine (a07b15a): all three bits together, policy_ab, 12,000 paired
games, seed 4242001, one seat changed, data folder data/ plus research/s5_setup/.

| Deck | Result |
|---|---|
| JD | +0.052 ± 0.034 |
| Will | +0.015 ± 0.020 |
| Drake | -0.023 ± 0.017 |
| Thanos S5, Thanos S6, Andrew, Spencer, Thomas | exactly 0 |
| Mean | +0.006 ± 0.005 |

The same as on main 11f7c50 with targets switched on, run for run; the seat-that-stops pass
there mirrors it (-0.006 ± 0.005). Nothing is clearly negative. They are adopted for
safety: with targets announced the bot no longer casts protection that can't reach the
threatened permanent, a destroy spell with no victim it would pick (Luminous Rebuke in the
peer decks), or two kills stacked on one creature. With all of S3b and S4 (guards
included), 20,000 games each against main 11f7c50: league field, Thanos Session 5 and
Thanos Session 6 as hero move by at most 0.11 points (design 3.6).

## 6 Dec: card values re-measured on SIM_VERSION 16 with new seeds; S4 moved no card detectably

Campaign `research/data/campaign_524a618/` (main 524a618: the S3b + S4 batch of PR 69), same
decks and frozen inputs, new game seeds 11 / 12 / 13: stages 1 + 2 + 3 (every card at least
2,000 games, the 5,424 picks 3,500) and both Thanos lists' lands. Against the version-15
values the new set agrees within noise card by card (per value z mean -0.01, sd 0.98; 29 of
14,110 beyond 3, about 38 expected), and on the builder benchmark (version-16 code, seeds 61 /
67 / 71 / 73 / 79 / 83, `data/builder_bench_v16/`) scores +0.08 / +0.21 / +0.58 / -0.26 /
+0.43 / +0.39, mean +0.24. PR 61's pooled own-value rule holds again: the old per-row rule
scores -0.26 / -0.14 / -0.03 / -0.24 against it (seeds 0 / 61 / 67 / 71).


## 6 Dec: S5 stack-window bot rules - `STACK_PROTECT`, `STACK_REMOVAL_RESPONSE` (both off)

The first two rules for the S5 priority windows (PR 74's hooks; plan in
`/mnt/project-files/design/s5_bot_rules_plan.md`). `STACK_PROTECT` (bit 60): while an
opponent's spell or ability with a harmful target on our permanent is on the stack, the
owner casts protection then, not on resolution (`owner_answers` then doesn't ask again).
`STACK_REMOVAL_RESPONSE` (bit 61): when an opponent's helpful spell or ability targets
their creature (a pump, a counter, protection), kill that creature in response with
instant removal, so the help fizzles. Measured on the hooks as first sent (8c8a18d),
policy_ab, 12,000 paired games per deck, seven decks (Thanos S5, Thanos S6, Drake, Will,
JD, Andrew, Spencer), data/ plus research/s5_setup/; rows in `research/data/results.tsv`.

| Rule | One seat (seed 4242001) | Every seat, one stops | One seat (seed 77001) |
|---|---|---|---|
| `STACK_PROTECT` | +0.000 ± 0.003 | -0.000 ± 0.003 | +0.004 ± 0.003 |
| `STACK_REMOVAL_RESPONSE` | +0.001 ± 0.009 | -0.005 ± 0.009 | +0.010 ± 0.010 |

Both are flat, so both stay off. With both on for every seat each acts about once per 20
to 40 games (a counter build on JD, Spencer, Andrew, Will). Protection already comes on
resolution, so `STACK_PROTECT` mostly moves the same play earlier; instant removal is
scarce in the pool. Not built: a counter war (the only counterspell in the pool is Refute)
and answering abilities on the stack (the same scarce removal). Because `exp::WINDOW_RULES`
now names these two bits, the engine asks a seat in each window, and the seat declines
while the rules are off: the same games (baseline checksum) as main.

## 7 Dec: `WARD_WORTH` (bit 62, off) - weighing a ward before an "up to" target

SIM 17 makes Celebrate the Mountain-king's per-opponent targets pay ward (CR 702.21a),
which looked like it cost Thanos S5 about 0.37 points (stack thread, 20k games, unpaired,
se 0.31). Bots weighed a ward only as payable or not (`Game::ward_payable`). `WARD_WORTH`:
for an "up to" harmful target the bot drops a warded candidate when the ward's price
(`ai::ward_price`: `pay_price`'s rates, life as `life_cost` weighs it) is at least what
hitting it is worth, and in the one-target-per-opponent loop the mana of wards already
chosen counts against the next (otherwise the last ward trigger can go unpaid and counter
the whole ability). Two tests in `ai_exp_tests.rs`, each fails without the flag. policy_ab
on main 78a86f0 (SIM 17), 12,000 paired games per deck, seven decks:

| Pass | Mean | Thanos S5 | Thanos S6 |
|---|---|---|---|
| One seat (4242001) | +0.005 ± 0.003 | +0.02 ± 0.01 | +0.01 ± 0.01 |
| Every seat, one stops | -0.005 ± 0.003 | -0.02 ± 0.01 | -0.01 ± 0.01 |
| One seat (77001) | -0.001 ± 0.001 | -0.01 ± 0.01 | -0.01 ± 0.01 |

Other decks 0.00. The first seed's small gain doesn't repeat on the fresh seed (the same
on the pre-merge batch a4d6563: +0.006 / -0.006 / -0.002), so it stays off. Overpaying
wards is not where the SIM 17 drop comes from; that is the real cost of wards now owed.

## 7 Dec: one campaign is one draw; card values now pooled across campaigns

The SIM_VERSION 17 campaign (`data/campaign_78a86f0/`, new seeds 21-23, then a fourth stage,
seed 24, so every card has at least 3,500 games) scored below the stale v16 values on every
benchmark seed: -0.52 / -0.94 / -0.94 / -1.46 after three stages, -0.85 / -0.28 / -0.52 /
-1.17 after four (seeds 97 / 101 / 103 / 107), although card by card it agreed with v16 within
noise and PR 78 changed no builder code. Per-deck mean shifts v16 to v17 mirrored v15 to v16:
deck-wide offsets shared by a campaign's cards. Giving v17 the v16 deck means recovered about
a third of the gap; centring each deck cost v16 0.41 / 0.11. Pooling v15, v16 and v17 per card
and deck beat every single set on all five seeds tried (+0.22 / +0.23 / +0.49 / +0.14 / +0.76
over v16). So the shipped values are limited by games per card, a campaign's values carry
about a point of benchmark luck, and simulator bumps since 15 moved too few cards to see. By
Brom's decision the export now pools campaigns (`export_values.py --pool`, an older value left
out when more than 3 se from the newest); shipped pooled v17+v16+v15 values: +0.47 / +0.03 /
+0.56 / +0.26 over v16 on fresh seeds 113 / 127 / 131 / 137 (`data/builder_bench_v17/`).

## 7 Dec: version 18 joins the pooled card values

Campaign `research/data/campaign_bd64a7a/` (SIM_VERSION 18, seeds 31-33, stages 1-3 and lands)
pooled with the v17, v16 and v15 campaigns (37 / 28 / 16 older values left out as changed by
more than 3 se). Against the previous pooled values on version-18 code, seeds 157 / 163 / 167 /
173 / 179 / 181: +0.41 / -0.07 / +0.59 / -0.37 / +0.39 / +0.59, and on the review's seeds 191 /
193 / 197: -0.13 / +0.05 / -0.45; over the nine, +0.11 ± 0.13, flat within noise
(`data/builder_bench_v18/`). Adding a fourth campaign to a pool of three gains little on the
benchmark: the pool's values are now limited less by games per card.


## 10 Dec: `FREE_HELD` adopted at SIM_VERSION 20 - removal counts what it frees

**Self-review first.** `bot_regret` on Thanos Session 5, SIM 18: 450 games, 8 sampled decisions
a game, every option played out 30 times with the same luck (`GAP=0 SCREEN=30`), about 1,700
decisions, rated one value per decision. Raw files are in
`/mnt/project-files/pilot_ab/self_review_sim18/`. No kind of decision loses clearly. Attacks
(-1.8 ± 0.8 for the average alternative), main phases (-0.6 ± 0.6) and responses are where
they should be. Keeping Thanos out of the command zone is right (-10.9 ± 3.3 for the other
answer). The few leads at about 2 se were: which creature to sacrifice, scry 1 keeping a
wrath on top, and Murdock's Crusade. The bot always took the creature mode of Murdock's
Crusade. In two games the enchantment mode won 28 and 23 more play-outs of 30, because an
opponent's Prayer of Binding or Celebrate the Mountain-king held our cards.

**The rule.** `choose_victims` already counted the cards that an exile-until permanent holds
of ours, but a spell's (or mode's) value didn't. So the holder rated as an enchantment that
does nothing, and `worth_removing` dropped it. With `FREE_HELD` (bit 63), removal's value for
such a target adds those cards. Each is rated as `perm_value` would rate it back on the
battlefield (a creature by power + 0.6 toughness, otherwise its card value), times 2
(`MSH_FREE_HELD`; half of `OWN_MASS_LOSS`). A holder of ours is always worth removing. The test
in `ai_exp_tests.rs` fails without it.

policy_ab, 12,000 paired games per run, one seat changed (table 30% + peer field 70%),
measured on main 827ba02 (SIM 18):

| Deck | One seat, 8 seeds (mean ± se) | Every seat, one stops |
|---|---|---|
| Thanos S5 | +0.11 ± 0.07 (+0.20, -0.28, +0.22, +0.22, +0.03, -0.04, +0.35, +0.21) | -0.33 ± 0.19 |
| Thanos S6 | +0.22 ± 0.05 (+0.08, +0.15, +0.43, -0.00, +0.28, +0.03, +0.37, +0.43) | +0.08 ± 0.15 |
| Drake, Will, JD, Andrew, Spencer | -0.01 to +0.09 (one seed and the fresh seed) | -0.06 to +0.02 |

Over seven decks: one seat +0.060 ± 0.038, every seat -0.047 ± 0.038, fresh seed -0.019 ± 0.038.
At card level, Murdock's Crusade gains +0.45 on average (measure_commander, 2,000 games;
S5 +0.35 / +2.65 / +0.05, S6 +1.15 / -0.70 / -0.80), which is noisy. Thanos pooled over
both lists is about +0.16 ± 0.04. Adopted; the bit now plays the old way.

Re-checked on main 1957dad (SIM 19) with the rule adopted, one seat switching it off (so a
negative number means the rule helps), seeds 4242001 / 77001 / 77002: Thanos S5 -0.33 / -0.14 /
-0.34, Thanos S6 +0.08 / -0.26 / -0.56 (se 0.19 and 0.15 a run).

Not adopted on the way (patches in `/mnt/project-files/pilot_ab/`): `BITE_PUMP_AHEAD`
(Bite Down's victim picked for the power after Primeval Bounty's counters; flat on seven
decks, -0.13 at card level) and `HOLDER_VALUE` (sacrifice choices count a holder's cards;
flat, -0.27 for Celebrate at card level).

## 11 Dec: the table treats our seat as its archenemy (SIM_VERSION 21)

League session 10: Will won both games; Drake held counterspells up for Brom and both Will
and Drake aimed their removal at him. The simulated field spread its attention evenly: in
1,000 logged pods of Thanos S5, Will, Drake and JD (seed 7001), Will aimed 32% of its
removal at Thanos, Drake 37% and JD 39%, about a third each, and Thanos won 68%. The real
record is 3 wins in 8 games.

`policy_ab`, Thanos S5, 4,000 games, our seat's weight for every opponent multiplied by k
(table / peer field): k 1.25 -11.2 ± 0.6 (-12.7 / -10.6), k 1.5 -20.0 ± 0.6 (-23.0 /
-18.8), k 2 -27.9 ± 0.6 (-32.6 / -25.9). In the logged pod at k 1.5 Thanos won 42% (Will
6.7% to 15.3%, JD 19% to 33%). The removal shares hardly move (27-37%): the drop comes
mostly from attacks, which read the same weight.

Not kept: leader focus for every seat (the likeliest winner weighed `1 + 2 exp(2 x behind)`
against `1 + exp(behind)`): the field playing it moved Thanos +1.8 ± 0.6, so the in-game
leader is not what real tables punish. Gear stacked on evasive carriers for Will (no -1.5
per piece already worn): +0.11 ± 0.09 and +0.03 ± 0.09 on two seeds, flat on the
simulated Will list (5 Equipment, about 3 equips a game, mostly onto Smaug). Thanos's
removal takes the equipped creature over the gear about 9 times in 10.

ADOPTED, Brom's "fill in the blanks" (11 Dec): `Rules::focus_us` 1.5 by default (was 1.0;
`lab focus` still 2.5). It scales our seat in `ai::weight`, so every opponent-directed choice reads it (attacks, targets,
counters, symmetric effects, attack taxes, blocks). It applies wherever our seat is known: `lab::play_all` (card
values, the builder, `policy_ab`), `playtest::win_rate` and `examples/baseline --hero`.
A rules file used to load it as 0 (it is never saved): it now loads the default. Win rates
(`baseline --hero`, 20,000 games, seed 16, nine league decks): S5 74.97 to 50.41, S6 73.72
to 50.74 (S6, which carries more protection, now edges S5). Card values measured on the
old field are stale; the next campaign measures them against this one.

Calibrated on the rebuilt Will and Drake stand-ins (PR 93), `baseline --hero` Thanos S5,
10,000 games, seed 16, nine league decks, by focus: 1.0 61.7%, 1.15 55.1%, 1.25 50.4%,
1.35 46.1%, 1.5 39.6%, 1.65 34.7%; S6 1.0 58.2%, 1.5 38.2%. The real record is 3 wins in 8
(37.5%, a 95% range of about 9-76%): 1.5 lands 1-2 points from it and stays the default.
At 1.5 Will leads the field (47.9% in these pods) and, in the session 10 pod alone (S5,
Will, Drake, JD), Will wins 34.6%, Drake 26.7%, Thanos 24.7%, JD 14.0%, as Brom saw it.

## 11 Dec: control builds dropped Thanos's good cards as "filler"

The SIM 20 card values (PR 91, held) scored -0.20 ± 0.08 over 18 benchmark seeds. Per deck
(three seeds): 36 of 44 builds swap 1-5 cards among near-ties; no single card or deck explains
it, and `--zmax 2` doesn't fix it. An error floor on how far the builder trusts a measured
value (0.3 / 0.5 points added in quadrature) lost 0.3 to 3 points: trusting values less hurts.

Builder gate on Brom's pool: auto-build was 2.6 to 3.6 points behind the tested Thanos lists.
Cause: a control build (`cohesion::without_filler`) drops cards that do no job unless measured
clearly above a vanilla 3-drop, and it read the value pooled over all 22 campaign decks.
Rapid Rescue (+0.41 ± 0.08 pooled, +1.3 for Thanos), She-Hulk, Jade Defender and Dependable
Quinjet fell under the floor as campaigns added non-Thanos decks, so they never reached
Thanos's pool. Judged by the commander's own value (`analysis::measured_power`) the gap is
Session 5 -2.61 -> -1.20 ± 0.37 (12,000 games) and Session 6 -3.63 -> -0.15; the panel is flat
(-0.10 / -0.05, only the Thanos and Storm builds change). Adopted; variant 4 puts the pooled
rule back (`research/data/builder_gate_filler_2026-12-11/`).


## 11 Dec: SIM 21 card values (+0.86) and why Pet Avengers reads high

- The SIM 21 campaign (campaign_a61a571) pooled with the v18-v15 campaigns beats the pooled v18
  values by **+0.86 ± 0.07 on ten fresh benchmark seeds (359-419) and +0.55 ± 0.10 on the review's eight (421-461): +0.73 ± 0.07 over 18, ahead on every seed**. Unlike the
  flat SIM 18 and SIM 20 campaigns, SIM 21 changed the whole table (archenemy focus 1.5 and the
  rebuilt Will / Drake stand-ins), and the gain sits in the decks that moved most (Doom, Tatyova,
  Bard); Thanos flat. Lesson: re-measure when the table changes, not at every engine bump.
- Pet Avengers ({3}{G} 4/4 reach, Brom: "hugely overvalued"): not noise and not pooling. In
  Thanos S6 it was measured 12 times over five campaigns, about +0.9 on average (range +0.2 to
  +3.1), and the new pooled value is +1.03. A direct probe (examples/vanilla_probe, 3,000 games)
  put it at +0.40 ± 0.56 against a vanilla 4/4 at +0.10 and a 5/5 at +0.90: the sim credits it
  as a solid 4-mana body. The vanilla cost curve the values sit on is itself noisy (6/6 +0.03,
  7/7 -0.07). With 5 typical real cards of each cost as the baseline instead
  (`measure_commander --typical 5`), Pet Avengers came out +0.17 ± 0.47 in the same deck
  (Rapid Rescue +1.66, Red Hulk +0.87). The full typical-card campaign is campaign_07f4923.

## 12 Dec: typical-card baseline and the 75-card values

- Measuring each card against the average of 5 real cards of its cost from the deck's colours, instead
  of a vanilla N/N, beat the vanilla baseline by **+2.23 ± 0.18 builder-bench points** on SIM 21 (one
  campaign each, same decks, seeds 463-509, 8/8 ahead). The vanilla curve credited raw bodies (Pet
  Avengers) and its cost adjustment was noisy.
- On the 75-card format (SIM 22) the typical campaign alone was -0.54 against the stale SIM 21 pool,
  because one campaign's per-deck zero points move with its 5 sampled baseline cards (King T'Challa
  -0.9 mean, its builds -8). Pooled with the earlier campaigns it was +2.09 ± 0.20 (4/4), but the
  Thanos gate on Brom's pool got worse: the export kept only the newest campaign's decks and dropped
  main's Thanos S5/S6 rows. Shipped instead: S6 rows aliased to the 75 list, older campaigns aligned
  per deck with their tau^2 added (60 vs 75: tau 0.37-0.46; typical SIM 21: 0.20), each deck centred
  on independent baselines. Chosen on selection seeds, then **+1.99 ± 0.14 on 8 held-out seeds (8/8)**
  and Thanos gate +0.5 over main on 3 held-out gate seeds. Lesson: a per-deck zero shift alone moves
  builds, because the filler floor is an absolute level.
  The centring was chosen after the first gate failed (forking paths); the guard is the held-out runs:
  author seeds 571-593 and gate seeds 2-4, reviewer seeds 601-617 (+2.05 ± 0.08, 8/8) and SIM 25 gate
  seeds 101/202/303 (+0.26 ± 0.34 over main). Follow-up: make the filler floor relative to the baseline.
- Done (12 Dec): the filler floor is now 0.23 above the commander's deck level (`SimValues::level`, the
  mean of its spell values) instead of 0.5 above zero (variant 1024 = old). Behaviour-neutral on the shipped
  values: 0 of 44 panel builds change on seeds 619/621/623, the Thanos gate build is identical (seed 404).
  It keeps the next campaign's zero point from moving cards in or out of the pool.
- Reality Fracture cards (rf/ notes in /mnt/project-files): Ghalta the Immovable ranks in the top 5% of
  most white decks; Protege's Awakening in the top 10% of most blue decks (Thanos, Drake, John, Bilbo).
  No RF package shows synergy (Jace empower, prepared, scry, noncreature: all interactions within noise).

## 12 Dec: the bots' win predictor refitted for 75 cards (`WIN_REFIT`, bit 64)

Thread "Strengthen the AI pilot", SIM_VERSION 22 code, 75-card singleton.

**Where the pilot loses at 75 cards.** `bot_regret` on 120 games of the Thanos 75 list
against Will, Drake and JD (SEED 22101, GAP 8, 114 points confirmed at 160 play-outs) found
single large mistakes: a tapped dual played on the turn the untapped land would have paid for
Sol Ring, Thanos and his power-up (+57 points); Captain Marvel or Zetalpa cast after combat
onto a leading board, then a sweeper or Confiscate + River's Rebuke (+47, +16); a burn
trigger not aimed at a player in reach. The unbiased averages (every option of every sampled
point) said passing late in main phase 2 beat the bot's cast by +7.1 ± 3.3 (14 points) and
another land beat the bot's by +0.75 ± 0.76 (+0.73 ± 0.27 at SIM 18). Built as rules, both
lost (`policy_ab`, Thanos 75 one seat, SEED 77001, 4,000-6,000 games, game SE):

- OVEREXTEND (a leading board's next creature valued without its body): -0.03 ± 0.22
  (lead 1.3x), -0.43 (any lead), -2.67 ± 0.36 (double cut); post-combat from round 7 only:
  -1.99 ± 0.32, from round 9 -1.88, half cut -0.74 ± 0.25. Committing creatures is right
  far more often than the anecdotes suggest.
- LAND_PLAN (the land drop also counts a power-up cast, an unused power-up and a Sol Ring's
  extra mana): -0.25 ± 0.19.

Neither was kept. Lesson: the play-out averages of a single decision kind are not a rule's
value; only `policy_ab` is.

**Old rules at 75 cards** (screen, one seat, 4,000 games, SEED 55001, game SE). Every
adopted rule still holds (turning it off: NO_HOLD_MID Thanos -1.83 / Will -0.85 / Drake
-1.92; RACE_HOLD off -0.63 / -0.31 / -0.91; CMDR_LETHAL off -0.09 / -0.26 / +0.06; MULL_OLD
-0.22 / -0.98 / -0.01 / JD +0.15). No rule that is off wins across decks: WIPE_LATER Thanos
+0.55 ± 0.26 but Will -0.41 ± 0.15; WIN_SCORE_V2 (60-card fit) Thanos +0.70, Drake +0.78,
Will -0.07, JD -0.32.

**The win predictor is stale.** `ai::win_score` (life, hand, power, lands, board), which
sets every table weight - who is attacked, who removal and symmetric effects aim at - was
fitted at SIM_VERSION 10 with 60-card decks. Refitted with `research/tools/win_fit.py` on
`examples/win_fit` positions (20,000 games, SEED 2212, table + peer field, no archenemy
focus, rounds 3-30; disjoint from every evaluation game below), the old fit names the
held-out winner 43.9% of the time with log-loss 1.453; the refit 44.6%, 1.135. The old fit
rates a point of life at 0.089 (refit 0.007) and lands at 0.133 (0.054); power now carries a
negative weight (-0.038: the table already aims at big boards). `WIN_REFIT` (bit 64, off)
reads the refitted five terms in `weight`. `WIN_SCORE_V2`'s ten terms were refitted the same
way (held out 45.3%, 1.129); it stays off.

Screening, one seat, 8,000 / 10,000 games (seeds 71001 and 72001, game SE): Thanos 75
+1.05 ± 0.28 / +0.55 ± 0.26, Will +0.33 / +0.33, Drake +0.28 / +0.15, Thomas +0.34 / +0.09,
John +0.55 / -0.05, JD -0.31 / -0.29, Andrew +0.04 / -0.12, Spencer -0.08 / -0.10; mean
+0.17. Every seat playing it (seed 72001), a seat that stops: Thanos -1.14 ± 0.21, John
-0.25, Drake -0.18, Will -0.12, JD -0.06, Thomas -0.02, Andrew +0.01, Spencer +0.03.

**Confirmation (pre-stated design, research/METHODOLOGY.md).** Panel mean of the one-seat
gain (Thanos 75, Drake, Will, JD, Andrew, Spencer), seed as the unit, 6,000 games per deck
and seed. Author, SIM 22 code, seeds 81001-81008: +0.256 ± 0.017 (SE, k=8), 95% CI [+0.217,
+0.295]; Thanos 75 +0.97, Drake +0.41, JD +0.10, Will +0.09, Andrew -0.01, Spencer -0.03.
Reviewer, SIM 24 code, seeds 89001-89008: +0.195 ± 0.042 (k=8), CI [+0.094, +0.295], every
seed positive; Thanos 75 +0.81. Every seat playing it, a seat that stops: -0.123 ± 0.027
(k=4, 81001-81004; Thanos -0.60). Archenemy focus 1.0: Thanos 75 +1.78 / +0.95 (81001-81002).
On the adopting SIM 25 code (rule on, its bit turns it off), a seat going back to the old fit:
-0.127 ± 0.019 (k=3, 91001-91003), Thanos S5 -0.40 / -0.99 (91004-91005). The screening
seeds 71001/72001 are kept out of these numbers (they picked the rule among 28 screened).

**Shape, not just scale.** The old fit times one constant fitted for log-loss (0.19) has
held-out log-loss 1.143 (refit 1.135, old 1.453). As a rule (one seat, seeds 81001-81003,
same panel; k=3, no CI): refit +0.33 / +0.26 / +0.29, old x 0.19 +0.02 / +0.03 / +0.14. Flatter weights
alone give little; the refitted relative weights (life down, lands down, power negative) carry
the gain.

**Interaction with the archenemy focus.** The table weight is (1 + exp(score - max) + grudge +
low) x focus. The refit's scores are about 5x flatter, so the fixed x1.5 on our seat
dominates the opponents' aiming. `baseline --hero` (SIM 25 code, 10,000 games, seed 25025,
the 8 league decks), refit on vs off at every seat: focus 1.5 Thanos S5 33.01 vs 40.01, T75
25.53 vs 30.57; focus 1.0 S5 61.13 vs 61.50, T75 52.50 vs 51.08. With the refit, S5 at focus
1.3 = 38.11 ± 0.49 and 1.4 = 35.25 (the real figure the 1.5 was set to is 37.5%), so the
focus moves to 1.3 with the adoption (calibrated to 8 real games; see METHODOLOGY §7). League round robin without a hero (seed 25026): Will
46.39 -> 41.32 (real 38), Drake 51.73 -> 50.89 (real 38), the rest within two points.
Feedback caveat: the fit describes games played with the old weights; `policy_ab` (one seat
and every seat) is the arbiter. A second refit on games played with the rule on is a
possible follow-up.

**Does the refit converge?** Refitted again on 20,000 games played with WIN_REFIT adopted
(SIM 25 code at 4051097, SEED 2213, rounds 3-30): life 0.0089, hand 0.0668, power -0.0367,
lands 0.0587, board 0.0216 (in use: 0.0070, 0.0760, -0.0379, 0.0542, 0.0226). Every term
within 15% and with the same sign, held-out log-loss 1.106: one round of feedback moves
nothing that matters, so the coefficients stay.

## 12 Dec: round-2 self-review at 75 cards; two blind spots fixed (`CMDR_BLOCK`, `COPY_AURA_HOST`)

Self-review (bot_regret on SIM 25, GAP=8, 60 games each for Will, Drake, JD and Thanos 75,
seeds 93001/93101/93201/93301) looked for the decisions with the largest regret. Holding up
instant-speed interaction was already near the best play-out choice. Two cases were
real blind spots in what the bots score:

- **Blocks ignored commander damage at high life.** The survival plan (chump blocks first)
  skipped every attacker while life stayed above the danger line. At 89 life Will's Smaug
  blocked Red Hulk, and Thanos's six unblocked damage made 24 commander damage (game 9,
  round 13). `CMDR_BLOCK` (bit 65) also takes an attacking commander whose damage would make
  21 commander damage (CR 903.10a), first, at any life.
- **Secret Invasion went on the best creature.** "Enchanted creature becomes a copy" throws
  the host's own body away, but the Aura chose its host like a pump (our best creature):
  Drake turned a 21/21 Verdant Kraken into a copy of Kang. `COPY_AURA_HOST` (bit 66) puts
  such an Aura on our least valuable creature.

Pre-stated before the confirming runs: seeds 96001-96008 (ledger), 6,000 games per deck
and seed, SIM 25, seed as the unit, 95% t-interval; adopt if the interval is above 0.
`COPY_AURA_HOST`: mean over the decks that hold the card (Drake, John; every other deck is
unchanged by construction). `CMDR_BLOCK`: mean over the panel (T75, Drake, Will, JD,
Andrew, Spencer). Every seat on 96001-96004 ("a seat that stops": negative = rule holds).

| rule | screen | one seat (k=8) | 95% CI | range | every seat (k=4) |
|---|---|---|---|---|---|
| COPY_AURA_HOST | Drake +0.72/+0.59, John +0.28/+0.29 (95101-2) | **+0.411 ± 0.026** (Drake +0.55, John +0.27) | +0.350..+0.472 | +0.31..+0.53 | -0.351 ± 0.017 |
| CMDR_BLOCK | Will +0.10, rest ~0 (95001) | **+0.015 ± 0.001** (Will +0.05, T75 +0.016, Drake +0.014, JD +0.011, Andrew/Spencer 0) | +0.012..+0.018 | +0.01..+0.02 | -0.013 ± 0.001 |

Reviewer replication (PR 127, seeds 97001-97008, same protocol): COPY_AURA_HOST +0.454 ± 0.031
(every seed positive), CMDR_BLOCK +0.016 ± 0.002; both every-seat tests hold.

Both pass. `CMDR_BLOCK` is a rules-correctness fix, not a strength gain (1.6 wins per 10,000
games; its SE is small only because the arms are paired and it rarely fires), so it is not
counted on the scoreboard. It is tiny because the situation is rare (a commander one hit from 21
while the defender is healthy), but it never loses and it is the correct play. Adoption:
add both to `exp::ADOPTED` in the next SIM bump. Neither relies on the Will/Drake stand-ins
being as strong as they are (one is a rules fact, the other a card any deck can hold).

### Lookahead for the highest-regret decisions: not within the speed floor

The largest regrets were combat (attacks and blocks). Could a bounded lookahead or
play-outs choose them instead of the hand rules?

- Copying a game is a small change: every field of `Game` can derive `Clone` except the
  PRNG (`analysis::Rng`, a plain `u64`, can derive it too) and the human seat
  (`Option<Box<HumanLink>>`, which a search copy would drop).
- Cost: one play-out to the end costs about one game (~8 ms at 7,100-7,600 games/min/core;
  bot_regret measured ~10 ms). The floor is 2,000 games/min/core, 30 ms per whole game.
  A game has ~50 attack/block decisions over four seats with ~3 sensible options each, so
  one play-out per option is ~150 games per game, and a usable estimate needs 20+ play-outs
  per option (one play-out's result is a coin flip). Full rollouts are 1,000x or more over
  the floor; even depth-limited ones are 100x.
- A one-ply combat lookahead (copy, resolve combat, score) is cheap, but the block planner
  already computes that outcome analytically (`clash`: damage through, deaths). Both fixes
  this round were blind spots in what is scored, not a lack of depth.

Conclusion: no online search for the bots. Play-outs stay offline (bot_regret finds the
mistakes, policy_ab judges the fixes). They would fit a hero-only "advise me" mode in the
app, where about a second per decision is fine; that needs `Rng: Clone` and a search copy
of `Game` without the human seat.

## 12 Dec: why a 4/4 reach over-performs in the sim (`CHUMP_OPEN`, bit 67)

Brom reports Pet Avengers is badly overrated. The builder thread found the card plays as
printed and the values pipeline is consistent: the sim's own paired games reward any reach
4/4 (Magnigoth Sentry, a vanilla 4/4 reach, is ~+0.4 over a vanilla 4/4; data in
/mnt/project-files/pet_avengers/). Bot side:

- **Echo lead ranked last.** Bots responding to their own abilities on the stack would only
  touch Echo, Perceptive Prodigy (Andrew's deck); Echo's whole card value at SIM 26 is
  -0.00 ± 0.09 (measure_commander, 4,000 games, seed 99001). Not built.
- **The attack hold treated a chump blocker as a real block.** Its "free attack" check and
  its race check (an attack's damage counts half if blockable) asked only whether the
  defender *could* block. A lone 4/4 reach kept a 5/5 flier home, though the block planner
  predicts no block there (a 4/4 dies to it for nothing).

Screens (seed 99101, 6,000 games, one seat): counting a chump-only block as no block in both
checks loses (-0.08 mean; Thanos 75 -0.43). Only in the race check (`CHUMP_OPEN`): +0.06,
5 of 6 decks up. The free-attack half was the losing part, so the rule is race-only.

Pre-stated: seeds 99201-99208, 6,000 games, SIM 26 (b4e1a55 + rule), panel mean one-seat
gain, adopt if the 95% t-interval is above 0; every seat on 99201-99204.

- One seat: **+0.080 ± 0.012** (k=8, CI +0.051..+0.109, range +0.05..+0.16): Drake +0.20,
  JD +0.13, T75 +0.07, Will +0.06, Spencer +0.02, Andrew 0.00.
- Every seat (a seat that stops): -0.087 ± 0.003, the rule holds.

Effect on the reach credit (secondary, not a decision; pod_compare 20,000 games, seed
99102, all seats with the rule vs without; gain over the Dec 17 list with Red Hulk replaced):

| pod | Pet Avengers | Magnigoth Sentry | Ordinary Bear |
|---|---|---|---|
| Will/Drake/JD, off | +0.49 | +0.14 | -0.22 |
| Will/Drake/JD, on | +0.30 | -0.01 | -0.22 |
| Andrew/Spencer/John, off | +0.71 | +0.48 | -0.09 |
| Andrew/Spencer/John, on | +0.54 | +0.31 | -0.33 |

Pet's edge over the base list fell by ~0.2 in both pods, but SE of each entry is ~0.15-0.18,
and the reviewer's replication (Will/Drake/JD pod, seed 99309, 20,000 games) did **not**
reproduce it: rule off Pet +0.33 ± 0.16, rule on +0.39 ± 0.16 (Magnigoth -0.00/+0.02, Bear
-0.11/-0.16). So CHUMP_OPEN is a correct attack rule, **not** a fix for the Pet Avengers
overvaluation, which needs another cause.

Reviewer (PR 127 thread, SIM 27 build): one seat +0.079 ± 0.015 on seeds 99301-99306 (CI
+0.041..+0.118, 6/6 positive; mostly at the table, +0.13 vs peer +0.06); every seat -0.100 ±
0.030 (99301-99302), so it is also a best response against a field that uses it. Forking
paths: the race-only/free-attack split (MSH_CHUMP_MODE on seed 99101) was one extra
comparison; the pre-chosen confirmation seeds and the reviewer's fresh seeds both hold it.

## 13 Dec: decision-quality audit across all league decks; planeswalkers killed themselves (`PW_KEEP`, bit 68)

Self-review (bot_regret on SIM 29 main 0c521c1, 50 games for each of the 9 league decks, GAP=5,
seeds 99401-99409; classifier /mnt/project-files/pilot_ab/audit_sim29/classify.py). Confirmed
points (gap >= 2 se), summed regret per 100 games, by decision type:

| type | points | pts per 100 games |
|---|---|---|
| targeting / threat assessment | 10 | 0.4 |
| attacks | 9 | 0.3 |
| planeswalker ability choice | 7 | 0.3 |
| other choices (copies, free casts, scry) | 13 | 0.4 |
| pass / hold timing | 8 | 0.2 |
| counter or not, instant responses | 5 | 0.1 |
| discard, Thanos odd/even | 4 | 0.1 |

The table ranks types; it is not an absolute regret level: the 2-se filter keeps only
positive outliers (each sum is biased upward) and GAP=5 samples only a fraction of decisions
(the totals understate full regret). "pts per 100 games" is sum of gaps / games, win-rate points.
The tool samples no mulligan decisions, so mulligans (Forge-comparison P4) are not covered
here. Reading the cases:

- **Planeswalkers.** The bots fired a minus ability that took their own planeswalker to 0:
  Ajani Unrelenting at 3 used its -3 (+43 for the +1), The Theorist at 2 used its -2 (+34).
  Dying cost a flat 2 in the bots' scoring. `PW_KEEP`: dying costs the planeswalker's value
  as a permanent. A planeswalker token keeps the flat cost: an empowered Jace token is meant to
  be spent (with the token included, Thanos 75 lost -0.17 ± 0.07 on 99510-99517).
- **Targeting.** The largest single case (+83): Thor's 4 damage went to creatures while the
  runaway player was at 5 and one more point of damage was coming that turn. Too rare to
  build alone; noted for a "finish a player in reach" rule.
- **Attacks.** Several cases "should have swung everything at the Thanos seat" or at a
  planeswalker. `WALKER_ATTACK` (a planeswalker an attack kills is worth its real value)
  screened flat (all six panel decks within ±0.03, seed 99502): dropped.

`PW_KEEP` confirmation (pre-stated; one seat, panel T75/Drake/Will/JD/Andrew/Spencer, 6,000
games, adopt if the 95% t-interval is above 0 and Thanos 75 is not below 0):

- First version (tokens included), seeds 99510-99517: panel +0.833 ± 0.018 (CI +0.791..+0.875);
  Drake +2.45, JD +2.28, Will +0.42, Andrew/Spencer +0.02, **T75 -0.17** (fails the T75 condition).
  Every seat (99510-99513, Drake/JD/Will): -1.683 ± 0.047, holds. Secondary: Javi +0.03, Thomas +0.13.
- Refined (tokens keep the flat cost), fresh seeds 99520-99527: **panel +0.870 ± 0.023** (k=8,
  CI +0.816..+0.923, range +0.78..+0.97): Drake +2.49, JD +2.30, Will +0.41, Spencer +0.01,
  Andrew +0.01, **T75 0.000 on every seed** (unchanged). Passes.

Reviewer (PR 147): fresh seeds 99530-99537 +0.904 ± 0.021 (8/8; T75 0.00 every seed); every
seat with the refined rule -1.35 (99530-99531), so it holds as a best response. Field effect:
with PW_KEEP on for every seat, Thanos 75 as hero falls 28.74 -> 27.46 (20k, seed 9401),
because Drake's and JD's planeswalkers stop dying: a more accurate field, not a regression;
note it in the SIM bump. builder_gate (seed 1011): on -0.03 ± 0.41 vs off -0.19 ± 0.42.

The gain sits in The Theorist, Jace Beleren decks (Drake, JD): its -2 at 2 loyalty was a
regular suicide. Adoption: add `PW_KEEP` to `exp::ADOPTED` in the next SIM bump, and add bit 68
to the `pilot_vs_ref_pts` reference set (METHODOLOGY 1a).

## 13 Dec: burn reach, mulligans and commander timing: no headroom found

Follow-ups to the decision-quality audit above. None produced a rule; all three say the
pilot's remaining one-decision and timing mistakes are small.

- **Burn that finishes a player in reach** (`BURN_REACH`, tried as bit 69, code not kept):
  aim burn at a player when its damage plus our drains on the stack plus, before combat on our
  turn, the attack that gets through their blockers covers their life (the audit's Thor case,
  +83 on one decision). Screen, seed 99540, one seat, 6,000 games, 9 league decks: every deck
  within ±0.05 and most exactly 0.000. It almost never fires. Dropped.
- **Mulligans** (pre-registered: `research/ai/mulligan_audit.md`). New: `bot_regret
  KINDS=mulligan` plays each keep/mulligan question out both ways, with every library
  reshuffled right after the answer, so a mulligan draws a fresh hand in each play-out.
  9 decks x 200 games, seeds 99601-99609, 60 play-outs a question, 2,476 questions. Pooled by
  hand number x lands x the bot's answer, the bot's answer is never behind beyond noise:
  shipping 0-1 landers (other answer -4.8 ± 0.6) and the strict two-land rule (-2.3 ± 0.4) are
  right; keeping 3-5 landers is even (-0.4 to 0.0 ± 0.3-0.6). Cost per game with gaps over
  2 SE: 0 to 0.8 win-rate points by deck, noise-inflated. One of 76 tested deck classes
  (n >= 10) passed z >= 3 (JD, first hand, 5 lands, kept: mulligan +5.3 ± 1.6 over 15
  hands). At z >= 3 one-sided, 76 tests expect about 0.1 chance hits (about a 10% chance of
  any), so the hit was unlikely to be chance alone; the fresh-seed re-test is what rules it
  out: seed 99610 (600 games), +0.3 ± 0.7 over 72 hands. Did not replicate. No rule.
  Not covered: which cards go to the bottom after a mulligan (a separate choice the audit
  skips; MULL_BOTTOM measured flat on 3 Dec). The tool reviews mulligans only with
  `KINDS=mulligan`; its default sampling is unchanged, so earlier audits reproduce.
- **Commander timing** (sizing probe, seed 99541, one seat, 6,000 games, panel T75 / Drake /
  Will / JD / Andrew / Spencer, main 598276c = SIM 30). Two throwaway flags:
  - "cast the commander first, first cast or re-cast, every round": T75 -2.00 ± 0.32, Drake
    -2.77 ± 0.37, JD -1.45 ± 0.28, Will -1.11 ± 0.27, Andrew -0.25 ± 0.09, Spencer -0.01.
  - "first cast one round past its mana value": Drake -1.06 ± 0.36, Will -0.21 ± 0.38,
    Spencer -0.11, T75 -0.05 (the power-up wait already waits), Andrew -0.01, JD 0.000
    (never on curve anyway).

  Both directions lose, so the current timing (power-up wait for Thanos, plan value for the
  rest) sits at or near a local optimum on these axes. Neither flag was kept. Calibration:
  nothing adopted, so Thanos's sim-vs-real calibration does not move. (The probe also
  confirms that Thanos's timing matters a lot: casting him eagerly costs 2 points.)

## 14 Dec: SIM 32 values campaign not shipped; ties the values can't break

Campaign campaign_a043502 (SIM 32) lives on branch `claude/values-sim32-1797197765` (PR 171, closed).
Its README, PREREG_flips.md and exports A, A' and B are there.

**Result.** Values A (stages 1+2) beat main on the builder bench: +0.49 ± 0.11 on seeds 747-754, and the
reviewer got +0.24 on 755-758. Pooled over 12 seeds that is +0.41 ± 0.08. They fail the Thanos 75 gate,
read paired (same seed in both arms): A minus main is -0.53 ± 0.09 on 1028-1031. The cut-line top-up (B)
added nothing (+0.02 ± 0.04 over A). The pre-registered rank-flip top-up (A', stage 4) built the same
draft and failed too: -0.49 ± 0.10 on 1032-1035. Main keeps its values. A stays parked for a later revisit.

**Cause.** One pick: A's Thanos draft plays Super Villain Lockup in place of Ghalta the Unstoppable.
- The two values tie. For Thanos, A gives Ghalta 0.47 ± 0.13 and Lockup 0.39 ± 0.13; A' gives 0.40 vs 0.39.
  Main had Ghalta at 0.68.
- Play prefers Ghalta. Paired over 9 gate seeds A minus main is -0.41 ± 0.11, and in the field the
  swap measures -0.32 ± 0.17.
- The role/removal bonus is not the cause: the draft score is about 98% measured value.
- The filler pre-filter is asymmetric. A card with no job must clear level + 0.23 after subtracting 1 se,
  while a card with a job (Lockup's Lock) skips the test. A symmetric version was tried as a local patch.
  It kept Ghalta in the pool but did not change the draft, because the 0.3-point edge is under the
  upgrade pass's 0.5 noise margin. The app's refine stage does not swap the pair either.
  Notes: research/data/filler_benefit/NOTES.md.

**Same pattern elsewhere.** In SIM 32 Ninja of the Hand plays about like a basic land in Brom's Thanos
list (Ninja -> Swamp +0.24, trade-targets thread), yet the values keep it. That is another tie the
values can't break at their current precision.

**For the next values campaign.** Weight games toward the Thanos list. Its cards sit within about 0.1
of each other near the cut line, at se 0.13-0.23, so a campaign spread evenly over 21 decks can't rank
them. Pre-register extra games on owner_Thanos_75: the draft-vs-list differences and the cards around
its cut (for example Ghalta the Unstoppable, Super Villain Lockup, Ninja of the Hand), and read the
gate paired.

## 15 Dec: a blink valued a paid ETB it couldn't pay (`ETB_PAYABLE`, bit 72)

Brom's Play tab game: at his end step The Mind Stone's blink suggested Lich's Relic over
Stony-Voiced Goblins with no mana open. The Relic's enters ability is "you may pay {2}. When
you do, for each opponent, destroy up to one target creature or planeswalker that player
controls": without the {2} it does nothing, so no targets were offered. `blink_gain` read the
card's enters effects at their fixed value (`arrival_value`), whatever the board.

The Relic itself plays to the rules: with {2} open it pays, and the Play tab asks one target
per opponent (4-player test `an_unpayable_may_pay_says_so`).

Fix (`arrival_now`, adopted; the bit turns it off): a blink or a copy of our own legend counts
the part of an enters ability behind an optional "you may pay ..." only when that cost can
be paid now (mana, life or a discard: costs that don't depend on the arriving permanent).
The Play tab's question now says "you can't pay {2} now" instead of a bare "pay the cost?".

Measurement (one seat with the bit off, sign flipped; 6,000 games per seed, seeds
99650-99657, panel per METHODOLOGY, decision rule: adopt as a correctness fix if the
panel mean is not negative beyond noise and Thanos 75 doesn't drop):
- Thanos 75: +0.108 ± 0.029 (t 95% CI +0.04 to +0.18; 7 of 8 seeds positive).
- Will: -0.007 ± 0.005 (tiny; Will's deck has Lich's Relic but no blink). Drake, JD, Andrew,
  Spencer: exactly 0 on every seed (Spencer's Mind Stone has no paid enters ability to see).
- Panel mean per seed: +0.017 ± 0.005 (CI +0.006 to +0.028).
Measured on main fc08a6e (before SIM 34's trample fix); author's seeds. Reviewer (PR 179, fresh
seeds): Thanos 75 +0.130 ± 0.024, merged as SIM 36.
Games changed vs main fc08a6e: 187 of 10k league games (seed 7001), 0 of 10k peer (7002).

## 15 Dec: the other Play-tab fixes (SIM 34, 35, 37) and FLICKER_KEEP (not adopted)

Written up in the 17 Dec audit; the numbers are the ones in `simvalues.rs` and the seed ledger.
- SIM 34 (PR 177), trample lethal damage (CR 702.19b, 702.2c): counts damage other attackers
  assign to the same blocker, and deathtouch needs 0 more for an already-lethal blocker. 2 of
  10k league and 1 of 10k peer games change (reviewer fresh seeds: 1 and 3).
- SIM 35 (PR 178), `SAC_HOLD` (bit 73): a sacrifice counts the cards the permanent holds in
  exile "until it leaves". Thanos 75 one seat +0.036 ± 0.015 (99710-99717); reviewer +0.027
  ± 0.012 (99630-99637); every seat flat.
- SIM 37 (PR 180), `LETHAL_KW` (bit 74): the lethal predictors count a deathtouch trampler's 1
  per blocker and both double-strike hits. Thanos 75 +0.018 ± 0.017 (99730-99737); reviewer
  -0.004 ± 0.012 (99649-99656). Adopted as a correctness fix (not negative beyond noise).
- `FLICKER_KEEP` (bit 75, PR 181): a sacrifice keeps the blink's best target. Thanos 75
  -0.011 ± 0.007 (author) and -0.012 ± 0.004 (reviewer, 99659-99666, CI wholly below 0), so it
  ships off and main stays SIM 37.

## 23 Dec: keeping attackers' mana (BODY_MANA, not adopted)

The bots tap Verdant Kraken's Tentacles (land creatures) for mana before combat when a plan
needs it, so they attack less. `BODY_MANA` (tried locally, not in the code) kept the mana of
creatures the attack planner would send unless the plan gained 0.35 for each point of power.
John's list, one seat: -0.220 ± 0.120 (seed 99901, 4,000 games a field), +0.032 ± 0.093 (99902)
and +0.060 ± 0.103 (99903, 6,000 each); pooled -0.02 ± 0.06. Stronger settings on 99901 were
worse: -0.222 ± 0.149 at 1.0 and -0.508 ± 0.166 at 3.0. Flat, so the bots stay as they are.

## 23 Dec: a commander's Adventure from the command zone (`CMDR_ADVENTURE`, adopted)

The engine never offered it, though the rules allow it (CR 716.3a, 903.8). Andrew's Gandalf,
Goblins' Bane casts Flameshape first (two cards to play later), then comes from exile without
the tax. A seat that drops the rule, John's and the other league commanders having no Adventure:
- Andrew: -0.412 ± 0.117 (seed 99904) and -0.185 ± 0.106 (99905), 6,000 games a field.

Planeswalkers' starting loyalty had been guessed as their mana value, held between 3 and 6. Four
of the pool's 13 were wrong: Ajani Resolute 2 (not 3), Ajani, Caller of the Pride 4 (not 3), The
Theorist, Jace Beleren 3 (not 4) and Ajani Unrelenting 5 (not 6). Values of cards that hold them
measured before SIM 71 are a little off.

## 23 Dec: does Thanos's best list depend on the table, the focus or the bot? (methodology audit)

106 one-card swaps in the 75-card list (each of its 41 own spells out for Kree Sentinel, and 65
spare cards in for Ninja of the Hand), 4,000 paired games each at five tables, SIM 70, seeds
50011-50016. Correlations and slopes are of the true gains (noise removed,
`tools/swap_scenarios.py`); raw files are in the project folder `audit/swap_scenarios/`.

| Table | list wins | true SD of the swaps | true correlation with "rebuilt" |
|---|---|---|---|
| rebuilt opponents (PR 236 draft), focus 1.3 | 44.7% | 0.92 | |
| the same, no focus on Thanos | 66.3% | 0.88 | 1.0 (slope 1.0) |
| stronger versions of them | 26.5% | 0.56 | 0.92 |
| old opponents | 19.8% | 0.41 | 0.78 |
| peer decks | 15.0% | 0.47 | 0.65 |

- **Focus** moves the win rate, not the ranking, so it needs no scenario of its own. The 8 real
  games can't pin it: log-likelihood -7.4 at 1.0, -5.6 at 1.3, -5.1 at 2 and at 3.
- **Opponents' decks** move both. Values measured against the old table are on another scale, so
  they are not pooled with new ones (PR 240).
- **The look-ahead bot** (62cf854b, Thanos's seat only, seeds 50031-50032, 39 of the swaps,
  1,000 games each, rebuilt opponents) wins about 63% with the same list and ranks the swaps as
  today's bot does: raw correlation 0.82, slope 0.98 ± 0.11. So screens can use today's bot, which is
  about 20 times faster. The 39 were chosen for being far apart, which raises the raw correlation
  but not the slope. This is one deck.
- **Shipped card values** predict these gains well at the old and peer tables (correlation 0.72
  and 0.86 over own cards), weakly at the rebuilt one (0.34).
- **Table and peer weights for Thanos**: from the same data, 50/50 is expected to match every
  table at least about as well as today's 30/70 (rebuilt 0.86 for 0.76, peer 0.75 for 0.79, at
  6,000 games). The weight was picked on this data, so PR 240 tests it on fresh seeds.

No single swap is confirmed here; the leads went to the Thanos list work.

## Creatures first (24 Dec 2026, SIM 78)

`exp::CREATURES_FIRST`: a creature spell from hand worth casting gets +50 in the turn's plan, so
creatures come before every other play. With it, a power-up commander's deck no longer puts card
draw first (`NO_POWERUP_DRAW`). The play guide thread saw it first (+4.1 ± 0.2, its own seeds);
this is the replication, with the rule and seeds written down before the runs. One seat, paired.

| Test | Gain | Seeds above 0 |
|---|---|---|
| **Thanos 75, realistic table, focus 1.3** (150002-150009, 6,000 games each) | **+3.79 ± 0.17** | 8 of 8 |
| Thanos 75, stress table (150011-150014, 4,000) | +0.88 ± 0.37 | 4 of 4 |
| **Mean of the 8 league decks at league tables** (150041-150048, 1,500 a deck) | **+1.77 ± 0.13** | 8 of 8 |
| 60 decks built from random pools against each other (150051, 500 a deck) | +0.64 ± 0.27 | one seed |
| Mean of the 12 peer decks against the peer field (150071-150074, 800 a deck) | +0.70 ± 0.26 | 4 of 4 |
| Thanos 75 against the peer field (same) | +0.8 ± 0.8 | 3 of 4 |
| Every seat plays it, one league seat stops (150061-150064) | -1.68 ± 0.15 | 0 of 4 |

- By league deck: Andrew +4.5, John +3.9, Drake +2.0, JD +1.7, Javi +1.4, Thomas +1.3, Will +0.4,
  Spencer -0.9 ± 0.4. When everyone plays it Spencer's win rate falls from 13.7% to 11.1%, mostly
  because the others improve: his own loss **didn't hold up** (reviewer, fresh seeds: -0.10 ± 0.18).
- **Reviewer's fresh seeds (the headline)**: Thanos 75 +3.91 ± 0.37 realistic (8 of 8 seeds),
  +0.92 ± 0.33 stress (6 of 8); mean of the eight league decks +1.53 ± 0.14 (8 of 8). For Thanos,
  creatures first alone gives +1.47 and no draw-first alone +1.75. Builder gate no worse.
- Win rates with every seat changed (10,000 league games, seed 7001) otherwise move by 1.5 points at most;
  Thanos 69.9 to 70.0.
- A smaller bonus (2, 5, 10) or stopping after round 6 or 10 screened no better (seed 150031,
  2,000 games a deck), so the simplest form was kept.
- **Not adopted: a commander that stops waiting for its power-up mana** (`NO_POWERUP_WAIT`). On top
  it gives the Thanos 75 list +1.70 ± 0.09 more (8 of 8) and +0.7 ± 0.4 at the stress table, but
  JD -0.16, and four built power-up decks -0.2 to -1.8 (one seed). It is a step of its own.
- The every-seat runs had that second change on too; it only matters for JD (Thanos is not in the mean).
- Earlier "hand rules are at their ceiling" was wrong. That audit replayed one decision at a time with
  the old bot playing on; this habit pays only when it is kept up all game.

## 24 Dec: which opening hands to keep (`examples/mulligan_study.rs`, SIM 72)

**The league doesn't play this rule** (see "The league's opening draw" at the end): everything here is
under London mulligans, the first one free. The advice doesn't apply to league games.

Random hands of a deck, 192 games each, against what a mulligan is worth (24,000 games; the
bot's rule decides from the next hand on). Thanos 75 at `brom_top_table.tsv`, focus 1.3; Will, Drake
and JD each against Thanos and the other two, focus 1. Seeds 75001-75006. "Ceiling": the better answer
picked on half of a hand's games and scored on the other half, minus the bot's rule.
"Features": a linear rule on lands, rocks, colours, plays up to mana value 3 and big cards,
scored on held-out hands (10-fold). Points of win rate per hand.

| Deck, hand | Hands | Mulligan worth | Ceiling | Features |
| --- | --- | --- | --- | --- |
| Thanos, first (free mulligan) | 1,000 | 41.8 | +2.88 ± 0.19 | +1.00 ± 0.20 |
| Thanos, second | 400 | 34.8 | +1.86 ± 0.28 | +0.64 ± 0.26 |
| Thanos, third | 300 | 27.0 | +1.83 ± 0.32 | +0.92 ± 0.33 |
| Drake, first | 300 | 19.3 | +1.26 ± 0.19 | +0.67 ± 0.19 |
| JD, first | 300 | 9.3 | +0.74 ± 0.14 | +0.34 ± 0.15 |
| Will, first | 300 | 6.1 | +0.55 ± 0.10 | +0.43 ± 0.10 |

- The bot is not picky enough while the mulligan is free. Thanos, first hand, 3-5 lands: no mana
  rock -2.0 ± 0.5 against a mulligan, one rock +7.5 ± 0.7, two +13.9 ± 2.0. Two lands: no rock
  -8.1 ± 1.2, one +3.1 ± 1.3. Once a mulligan costs a card, 3-5 lands is a clear keep.
- Repeated with bots that cast creatures first (SIM 78, fresh seeds 75007-75008, same list and
  table): the advice holds. Thanos, first hand, 3-5 lands: no mana rock -1.5 ± 0.5 (399 hands),
  one +9.0 ± 0.7 (207), two +13.5 ± 1.8 (34); two lands: no rock -9.1 ± 1.0 (123), one
  +4.8 ± 1.2 (97). Four lands without a rock is a toss-up (-0.4 ± 1.0, 144 hands). A mulligan
  is worth 45.7% (was 41.8) and the next one 37.7% (was 34.8). On the second hand 3-5 lands
  without a rock is still a keep (+5.6 ± 0.8). The ceiling over the bot's rule is unchanged:
  +2.76 ± 0.19 a first hand.
- On the five-swap list Brom chose (24 Dec), realistic table, focus 1.3. Points against taking the
  mulligan; ± here includes the mulligan's own error. Raw output, plans and script: project folder,
  `mulligan/sim81/` and `sim82/`.

  | Hand | First, SIM 81 | First, SIM 82 | Second, SIM 82 | Third, SIM 82 |
  | --- | --- | --- | --- | --- |
  | Mulligan worth | 54.6 | 58.8 | 50.5 | 40.7 |
  | 3-5 lands, no rock | -1.3 ± 0.6 | -1.4 ± 0.6 | +6.8 ± 0.6 | +7.7 ± 0.8 |
  | 3-5 lands, one rock | +5.2 ± 0.7 | +5.4 ± 0.7 | +15.0 ± 0.7 | +11.2 ± 1.2 |
  | 2 lands, no rock | -7.0 ± 1.1 | -7.1 ± 0.9 | +2.8 ± 1.0 | +4.5 ± 1.6 |
  | 2 lands, one rock | +1.4 ± 1.2 | +2.2 ± 1.1 | +11.0 ± 1.0 | +15.2 ± 1.9 |

  Seeds 75009, 75014, 75012, 75013 (1,000, 1,000, 1,000 and 400 hands). One piece of the advice
  changes: two lands with a rock is a close call on the first hand, no longer a clear keep (the
  Dec 17 list on the same SIM 81 bots, seed 75011: +3.2 ± 1.2). The play guide's test, another
  method (each deal both kept and shipped, 48,000 deals, seed 70391), gives +1.2 ± 1.1 there. After
  a mulligan 3-5 lands and two lands with a rock are clear keeps. Two lands without a rock leans keep:
  z = 2.7 and 2.8 against a bar of 2.8 set for ten readings. The Dec 17 list was not repeated on
  SIM 82, nor was the stress table played.
- Again with the learned bots at every seat (SIM 87, a222ce44; same list, table and method; seeds
  75015, 1,000 first hands, and 75016, 600 second hands; raw output in `mulligan/sim87/`). First hand,
  mulligan worth 57.5: 3-5 lands no rock -1.4 ± 0.5 (five lands -5.4 ± 1.0), one rock +7.5 ± 0.7;
  two lands no rock -6.9 ± 1.0, **one rock +4.3 ± 1.1**. Second hand, mulligan worth 49.1: 3-5 lands
  no rock +7.6 ± 0.6; two lands no rock +2.7 ± 0.9, one rock +13.1 ± 1.5. Bar set beforehand: 2.7 SE
  for seven readings. Both earlier close
  calls now pass as keeps. Two lands with a rock on the first hand (z 4.1) moved from +1.4 and +2.2;
  against those two pooled the change is z 1.9, so the new bot may have helped, which is not shown.
  Two lands without a rock after a mulligan (z 3.2) did not move (+2.8 on SIM 82): it confirms the
  earlier lean. The five-land figure is extra, not one of the seven readings.
- This does not contradict the 13 Dec audit (`ai/mulligan_audit.md`): that compared averages by
  land count, where good and bad hands with the same lands cancel out.
- A lead, not a rule: the features were chosen after seeing these hands. A bot rule needs
  `policy_ab` on fresh seeds (pilot thread).

## 24 Dec: last try for the new card values: closed, main keeps its values

`data/values_without_league_rows/RESULT_confirm.md`, SIM 88. The same file as in the next section, judged by the new Thanos rule (`METHODOLOGY.md` §4b).

- **Thanos from Brom's pool at the stress tables: -0.46 ± 0.12, fails.** At the realistic tables +6.11 ± 0.09.
- Thanos from 32 fresh pools: +13.42 ± 0.57 realistic, +1.40 ± 0.45 stress, passes. The peer-field gate, for information: -0.92 ± 0.13.
- 256 other commanders, played by the reviewer: +0.98 ± 0.20 (t 4.8), passes. All parts had to pass, so nothing ships.
- Stress results depend on whom the table aims at: on us +0.11, on nobody -0.64, on Will -0.86. Judge drafts at all three.

## 24 Dec: the same values without the league decks' own rows: better on average, but the Thanos gate says no

A separate test with its own rule (`data/values_without_league_rows/`, SIM 87). **Not shipped: main keeps its values.**

- 256 commanders outside the bench panel: +1.06 ± 0.16 (t 6.8, bar 3.34). The panel's 22: +0.56 ± 0.10. Ahead on all 16 seeds; 170 of the
  256 commanders and 10 of the 22 gained.
- Thanos gate, paired: **-0.65 ± 0.07, behind on all 6 seeds: fails.** The same two drafts at Brom's realistic tables: +7.30 ± 0.16; at
  the stress tables -0.05 ± 0.27. The gate and the realistic tables disagree on Thanos.
- Elrond, Ramos, Super-Skrull, Gandalf and Thorin, who lost their own rows, gained 2 to 17 points (one seed each). All the other
  values changed too, so that can't be pinned on the own rows; only Smaug's were tested apart (PR 306).

## 24 Dec: new card values (SIM 72 campaign): fail the bench, main keeps its values

Plan `card_values_campaign_plan.md`, everything else in `data/campaign_582c316/README.md`. 15,200 measurements in 21 decks,
half of the games at the rebuilt table. Judged on SIM 82 with rules fixed before.

- **Bench +0.12 ± 0.14 over 8 seeds (t 0.83, bar 2.84): not shipped.** Thanos gate, paired: +0.32 ± 0.19, passes.
- Smaug's builds lose 8.1 ± 0.6 points (about 7 of them from his own rows, the reviewer found): his own rows came from one round at the table only and still led his deck. A commander's own
  rows need as much care as Thanos's, or none at all.
- Main's Thanos draft is 10.85 ± 0.19 points behind the new values' draft at Brom's own table mix, yet level on the referee (30%
  table, 70% peer field). The referee hardly sees what wins at his table.
- **Tool flaw:** the table opponents' trade picks are slotted in by card score, so two values files met slightly different opponents
  (`builder_bench`, `builder_gate`). One seed read +0.89 instead of +0.51. Set `REF_VALUES` to one data folder for both. Earlier
  values benches had it too; they weren't played again.
- The league decks win 0.05-2.5% against the peer field, so card values measured there shrink to a precise zero.
- A switch to creatures first (SIM 78) hardly moved card values: creatures -0.15 ± 0.07 against other cards, on 120 cards.

## 24 Dec: does the bot waste removal, counterspells and wipes? (SIM 82)

Asked because the whole-deck search kept swapping removal for creatures. Everything here is one seat
on top of creatures first (SIM 78); Thanos 75 at the realistic and stress tables with focus 1.3, the
league decks at league tables. Seeds and plan: `metrics/seeds/2026-12-24-removal-habits.tsv`.

- **Not any more.** With the old bot Thanos won as often when he might not cast his removal
  spells. With creatures first, forbidding them costs 2.2 ± 0.5, 1.6 ± 0.5 and 1.8 ± 0.4 points at the
  realistic table and 2.3 ± 0.6 at the stress table. The look-ahead bot gets the same from them
  (+12.4 with, +10.7 without, each ± 0.7; 6,000 games).
- Never wiping costs Thanos 3.9 ± 0.4 (stress 1.5 ± 0.4). Never countering costs Drake 1.8 ± 0.5 and
  Andrew 1.6 ± 0.3.
- **Headline (reviewer's fresh seeds, 125008-125015, both rules against neither): +0.21 ± 0.05 over
  nine decks, 8 of 8 seeds; Thanos +0.59 ± 0.18 realistic, +0.23 ± 0.29 stress.** The author's
  numbers below ran higher, as a rule picked from 18 habits does.
- **Adopted: removal last, at the leader** (`REMOVAL_LAST`). Eight pre-stated seeds, 4,000 games a
  deck: mean of nine decks +0.32 ± 0.03, 8 of 8. Thanos +0.91 ± 0.19 realistic, +0.20 ± 0.21 stress;
  Andrew +0.72, Javi +0.39, Spencer +0.31, Will +0.27, John +0.19, JD +0.15, Thomas +0.10,
  Drake -0.13 ± 0.11. Last alone +0.13, the leader alone +0.17. Every seat: a seat that stops -0.23 ± 0.09.
- **Fixed: lethal spells are countered** (`COUNTER_LETHAL`). A counterspell never looked at its
  holder's life. Rare: 1 game in 5,000 changed for Andrew, none for Drake or John.
- Screened with no clear gain (one or two seeds each): removal worth 1.5 times as much, no hold-back,
  only from round 6, only big targets, instants kept for the opponent's turn, only after combat, only
  what threatens us, commanders counted less, wipes at 0.5 or 1.5 times, counters more or less often.
- These are fixed habits. A smarter choice in single cases could still gain something.

## 24 Dec: a pickier first hand, tried and not kept (SIM 82)

The first mulligan is free, so the bot might send slow first hands back: with 3-5 lands and no mana
rock, keep only up to four lands with two castable plays of mana value 3 or less. The rule came from
the opening-hands work (seeds 75001, 75004-75006). Below, ± is the 95% interval over the seeds, six
decks, 6,000 games a deck and seed.

| | Six decks | Thanos 75 | Thanos 75 at the table |
|---|---|---|---|
| SIM 72, one seat (8 seeds) | +0.085 ± 0.034 | +0.32 ± 0.17 | |
| SIM 82, one seat (8 seeds) | +0.041 ± 0.048 | +0.26 ± 0.22 | +0.57 ± 0.28 |
| SIM 82, every seat, one goes back to the old rule (4 seeds) | -0.037 ± 0.123 | +0.02 ± 0.91 | -0.09 ± 0.91 |

It passed the pre-stated one-seat test (mean above 0, one-sided lower bound at least -0.25, Thanos not
lower), but it stays out, a choice made after seeing the numbers: on the new bot the average gain is no
longer clear of zero, and with every seat using it nothing shows. That is too little for a new
simulator version. For a person playing Thanos the advice on the Opening hands page still stands.

## 24 Dec: Deep optimise races one-card swaps (`src/race.rs`): +1.3 points over the old search

The old search modelled 480 many-swap versions of a deck. The new one plays one-card swaps on paired
games, keeps one joint belief about every card's worth and gives the next games to the swaps that
could still be best (Thompson sampling). Each stage checks its proposal in several sizes on fresh
games. Plan, rule and every number: `interaction/RACE_PLAN.md`.

Win-rate points on opponents neither search saw, seven commanders, starting from the app's refined
auto-build:

| Run | Seeds | New minus old | New over start | Old over start | Minutes a deck, new / old |
|---|---|---|---|---|---|
| Reviewer (headline), SIM 82 | 4 | **+1.07 ± 0.17** | +4.16 | +3.08 | 26.6 / 33.7 |
| Author, SIM 78 | 4 | +1.48 ± 0.26 | +4.42 | +2.94 | 25.8 / 31.7 |
| Both | 8 | +1.28 ± 0.16 | +4.29 | +3.01 | 26.2 / 32.7 |
| Check with the learned bot, SIM 87 | 2 | +1.37 | +4.14 | +2.77 | 27.4 / 34.1 |
| Phone plans, SIM 87 | 2 | +1.02 | +1.67 | +0.65 | 6.5 / 10.6 |

- Eight swaps together gain 4 to 8 points less than their one-card gains add up to; two to four add
  up. That is why each stage checks small, medium and large sets of its swaps.
- The result depends on the start: two weakened Thanos lists ended in different decks.
- The search climbs in one-card steps, so it can miss a theme that pays only once most of it is in.

## The league's opening draw (24 Dec 2026, SIM 89)

Brom: "we have a mulligan rule where you draw 10, can put any number of cards to the bottom of your
library and then redraw to 7", "only once and yes youre stuck with whatever you draw". Until SIM 88
every game used London mulligans with the first one free. Now `Rules::opening` is the league's rule
by default; London is a setting and plays exactly SIM 88's games (seeds 7001 and 7002, 10,000 logs
each, all the same as at 1385c698).

**What a hand is worth.** `examples/hand_data` dealt every seat seven random cards that nobody could
change and noted who won: 350,000 games of the nine league decks and 150,000 of the twelve peer
decks. `research/tools/hand_fit.py` fitted the log-odds of winning by lands with mana rocks, colours
made and the spells' mana value and types, one set of numbers for every deck. Against three lands and
no rock, one land costs 0.36, five lands 0.16, and a rock with three lands adds 0.15 (about 4 points
of win rate in an even two-way game). Decks differ (Spencer's wants five lands, JD's one or two), and
numbers fitted to one deck would be better for it; the shared ones hold on decks left out of the fit
(550 of the 605 units of gain), Javi's excepted, which they don't help.

**The choice** (`dig::choose`): keep the cards whose finished hand is worth most on average over what
could be drawn. It reads the number of lands left in the library, not the cards.

**Check, the reviewer's seeds** (76104-76110; the rule for passing was written before the games, and
the version merged was the one tested). Points the bot's choice is ahead of a typical player's / of
the first seven cards: Thanos 75 +7.5 ± 0.4 / +10.2 at the realistic table and +3.3 ± 0.4 / +5.4 at
the stress table (24,000 deals each); 8,000 each at league tables: Will +7.0 ± 0.5 / +4.7, Drake
+6.9 ± 0.7 / +9.2, JD +11.6 ± 0.6 / +7.2, Andrew +8.5 ± 0.6 / +4.0, Spencer +5.8 ± 0.5 / +3.3. It also
beats a player who keeps only spells of mana value 4 or less and draws anew for the rest, by 3.6 to
11.6 everywhere.

**The author's check** (`examples/opening_ten ab`, fresh seeds; one seat, the same first ten cards, tables and
shuffles; the other seats use the bot's choice). "Typical" keeps up to four lands, the rocks and the
cheapest spells up to seven cards; "first seven" keeps the first seven cards drawn. Win-rate points
the bot's choice is ahead by:

| Deck, table | Games each | Bot wins | over typical | over first seven | Put down |
|---|---|---|---|---|---|
| Thanos 75, realistic, focus 1.3 | 24,000 | 58.7 | +5.7 ± 0.4 | +8.2 ± 0.4 | 4.0 |
| JD, league | 12,000 | 31.0 | +11.4 ± 0.5 | +6.8 ± 0.5 | 5.5 |
| Andrew, league | 12,000 | 28.9 | +8.6 ± 0.5 | +4.1 ± 0.5 | 4.9 |
| Drake, league | 12,000 | 16.3 | +3.2 ± 0.4 | +4.2 ± 0.4 | 5.8 |
| Will, league | 12,000 | 4.3 | +1.8 ± 0.2 | +1.1 ± 0.2 | 4.7 |

These decks were also in the fit (on other games). After the runs, `best` was changed to try every set
of rocks (it kept them in hand order, whatever their colours): a few hands choose differently.

The league pool's win rates move little between the rules (seed 7002, 10,000 games): JD +2.7, Thanos
-2.4, the others within 2. Games are no slower. Opening-hand advice from before SIM 89 is void.

**Advice for the five-swap Thanos list, the reviewer's seeds** (76131-76134). The rule for a person
below beats a typical player by +4.8 at the realistic and +5.5 at the stress table (30,000 deals each),
and is -1.8 / +1.8 against the bot's own choice. All 13 cards named below repeat with the same sign
(two tables averaged, ± 1.0): Sol Ring +13.9, Arcane Signet +9.8, Storm +9.2, Zetalpa +5.7, Dáin +3.5,
The Mind Stone +3.2, Dependable Quinjet +2.8; Thor, God of Thunder -2.1, HULK SMASH! -2.4, Extended
Absence -3.7, Web Up -5.1, Lich's Relic -5.3, Saheeli -5.6. Dáin's gain is all at the realistic table.

**The same, the author's numbers** (plan written before the runs; focus 1.3;
realistic / stress table). The same ten cards played with different choices, the rest of each choice
the bot's best (`opening_ten cards`, `lands`, `spells`, seeds 76121-76124).

- Lands: two, three or four kept are about equal. The fifth costs 4 to 11 points at the realistic
  table (less at stress). With a rock in the ten, a fourth costs about 3 there; at stress it doesn't.
- Spells other than rocks: the first is worth +2.7 to +4.3 at the realistic table, the third nothing,
  the fourth costs 2 to 11 and the fifth 7 to 15. Most of the fourth's cost at stress shows only with
  a rock.
- Cards, kept minus put down, the two tables averaged (± 0.9), past 3 standard errors with one sign:
  Sol Ring +12.4, Arcane Signet +9.2, Storm +9.0, Zetalpa +6.8, Dáin +4.3, The Mind Stone +3.7,
  Dependable Quinjet +2.7; Saheeli -5.1, Thor, God of Thunder -3.9, Lich's Relic -3.5, Extended
  Absence -3.2, HULK SMASH! -3.0, Web Up -2.8. The bot's estimate knows types and keywords, not cards:
  it nearly always keeps Thor, and often Saheeli.
- One rule for a person: up to four lands (three with a rock), most colours first; every rock; Storm,
  Zetalpa, Dáin, then Captain Marvel, Attercop, Vampire Nighthawk, Ravening Warg, Doctor Doom up to
  three spells; the rest down, five cards on average. On fresh deals (76125, 76126, 30,000 each) it wins
  57.9 / 28.2, a typical player 53.0 / 23.4, the bot's choice 59.4 / 26.6 (differences ± 0.3).

**Two or more mana rocks in the ten: keep them, but not Thought Vessel beside Sol Ring** (author's
numbers; `opening_ten rocks`; plan written before each run). A second early rock had looked weak in the
synergy work. By the rule for a person, on 60,000 tens a table with two or more rocks (76141, 76142),
keeping them all beats putting the weakest down by +4.1 ± 0.2 at both tables, and beats keeping only
the best of three or more by +10.6 ± 0.5. Of the ten pairs none passed the bar for putting one down
(3 standard errors, one sign). The nearest, Sol Ring with Thought Vessel (-1.5 ± 0.5), was then tested
alone on 40,000 fresh tens a table (76143, 76144): keeping the Vessel loses 1.06 ± 0.27 at the
realistic and 0.69 ± 0.28 at the stress table. Arcane Signet with Dependable Quinjet (-0.1 ± 0.5) or with Thought
Vessel (+0.8 ± 0.5) makes no clear difference; every other pair gains 2 to 13.

## 24 Dec: card synergies with Thanos (SIM 89, `research/SYNERGY_ROADMAP.md`)

The place of two cards in the shuffled library is the treatment, so long games don't flatter a pair. Thanos 24 Dec list, realistic / stress
tables, focus 1.3. A planted pair was found first of 820 before any counted game. Reviewer 1's seeds unless marked.

- **Thanos's power-up is worth 9.4 ± 0.3 points.** All our creatures even, costs unchanged: +2.9 ± 0.2 (+1.9 / +3.9). All odd: +1.4 ± 0.2
  (+3.3 / -0.4). Those are ceilings, since a real deck has to cut better cards to get there.
- **Ramp helps big creatures; a second rock and a second big creature add less.** The ten strongest of 820 pairs all hold on fresh seeds (dealt test, both
  cards in the first 17): Arcane Signet + Quinjet -6.3, Attercop + Sol Ring -4.8, Sol Ring + Thought Vessel -4.7, Captain Marvel + Zetalpa -2.9,
  Storm + Zetalpa -2.7, Doom + Massacre Wurm -1.7; Sol Ring + Zetalpa +4.4, Doom + Sol Ring +3.8, Signet + Zetalpa +3.4, Quinjet +
  Zetalpa +2.5 (each ± 0.5). A given pair is there in 5% of games, so the largest is worth about 0.3 points on the deck.
- **Fumigate doesn't clash with our creatures** (author's games only): +0.22 ± 0.20 on the deck, an upper reading.
- **No theme pack beats the list.** Ten themes from Brom's cards, 14 sizes with a gain to measure. In the screen all 14 read below zero (author, 80,000 games
  a deck). The six closest got a last try with better cuts, on 8 seeds: artifacts 8 (one swap, Iron Man for Thor, God of Thunder) -0.26 ± 0.10, Jace 4 -0.75 ±
  0.15, legends 8 (one swap, Óin for Arbiter of Woe) -0.76 ± 0.10, legends 16 -0.96 ± 0.16, even 16 -1.30 ± 0.16, odd 16 -3.53 ± 0.18. One-sided 95% upper
  limits: artifacts 8 -0.09, the others below -0.5. The claim is that none of the tested packs, made from cards he owns, improves this list. It isn't that synergy
  never pays: his spare cards of these kinds are weaker than what they replace.
- Method: the all-pairs test ranks pairs well but reads sizes 15-25% too large on every set tried. Take sizes from the dealt test.

## Tapped lands on quiet turns (24 Dec 2026, SIM 91)

The owner's rule: play the land that enters tapped when another mana wouldn't help this turn. The bots
had a weak form of it: a missing colour outweighed it, so an untapped Plains came down before a tapped
dual on turns with nothing to cast. It also took "enters tapped unless you control a planeswalker"
(Dedicated Commons, Theorix Annex) for an untapped land, and didn't count power-ups, paid abilities,
counterspells to hold or Sol Ring's own mana as uses of the extra mana.

`choose_land` now asks what each untapped land's mana gets done this turn. Something: the land that gets
the most done. Nothing: a tapped land, the one with the most needed colours (`exp::TAPPED_LAND_TIMING`,
bit 98 turns it off).

**Reviewer's numbers (the headline)**, one seat, 8 fresh seeds, ± is SE: Thanos 75 realistic +1.57 ± 0.13 (8 of 8
up), stress +0.48 ± 0.12 (7 of 8), eight league decks +0.21 ± 0.05 (8 of 8). Exploratory, 6 seeds: with every
seat using the rule Thanos moves +0.4 ± 0.2 realistic and -0.7 ± 0.2 stress, as the stress opponents gain more
than he does. With the bit off, 8,000 games have the same logs as main.

SIM 92 corrects two mistakes the review found: a creature with a power-up counted twice among the uses of the mana
(alone and with its power-up), and "enters tapped unless you control two or more other lands" read as tapped with
exactly two lands out. One seat on SIM 92 against SIM 91's choice (author, 8 seeds): Thanos realistic 0.00 ± 0.02,
stress -0.02 ± 0.02, league decks +0.01 ± 0.00. Reviewer, 4 seeds:
-0.03 ± 0.01, +0.03 ± 0.02, -0.01 ± 0.01. No measurable change in win rate; the plays are right now.

Author's numbers, plan written before the runs (one seat with the rule against the same seat without,
`flag_ab`, SIM 89, ± is SE over 8 seeds):

| Seat, table | Games a seed | Without | Gain | Seeds up |
|---|---|---|---|---|
| Thanos 75 (Dec 24), realistic, focus 1.3 | 10,000 | 59.7 | +1.64 ± 0.16 | 8 of 8 |
| Thanos 75 (Dec 24), stress, focus 1.3 | 10,000 | 26.9 | +0.80 ± 0.16 | 8 of 8 |
| Eight league decks, league tables | 2,000 a deck | 18.3 | +0.14 ± 0.07 | 6 of 8 |

The league mean is "no worse, probably a little better": its 95% interval just touches zero (-0.01 to
+0.30). Thanos probably gains most because his five-colour list is full of tapped lands (not tested).

Deck by deck: Drake +0.42 ± 0.22, Spencer +0.38 ± 0.25, Thomas +0.22 ± 0.09, JD +0.08 ± 0.10, John +0.07 ± 0.06, Javi +0.01 ± 0.22, Will -0.01 ± 0.13, Andrew -0.04 ± 0.14.
