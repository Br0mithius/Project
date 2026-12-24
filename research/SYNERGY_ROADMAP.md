# Which cards win more together? (synergy roadmap)

Started 24 Dec 2026, after Brom: "certain card groups cluster better together and individually;
this decreases as the deck goes up in size but is still important" and "make a roadmap and get
some agents on it".

**Why again.** Earlier tests (FINDINGS 29 Nov, Reality Fracture packages, the card-interaction
optimiser) found next to nothing. They compared whole decks, where a rare pair hardly shows, and
the bots were much weaker. A null there can mean "no synergy" or "couldn't see it". This time the
test first has to prove it can see a synergy we planted.

## Steps

| | Step | Owner | State |
|---|---|---|---|
| 1 | The test, checked on a planted synergy | Find card synergies that win games | done; all-pairs sizes only rank |
| 2a | Synergy with Thanos himself, first his odd-or-even power-up | same | done |
| 2b | Every pair of cards already in Brom's deck, at once | same | done: ten pairs confirmed |
| 2c | Themes, screened at 8 and 16 cards (Jace at 4) | same | done: none beats the list |
| 2d | Clashes, like Fumigate in a creature deck | same | done: Fumigate null, six clashing pairs confirmed |
| 3 | Packs and a synergy view in the app, from `data/theme_packs.tsv` | Add theme packs to the deck builder | page is in; file holds the null and screened rows |
| 4 | Deep optimise tries a pack as one move | Make the app build stronger decks | closed: no pack confirmed |

All final numbers wait for the league's own mulligan rule (SIM 89): draw 10, bottom any number, end
with 7. Everything before that is a trial of the method and is never quoted as a gain.

## How it is measured

Tools: `examples/synergy_lab.rs` (plays), `src/playtest/dealt.rs` (deals a chosen library order),
`research/tools/synergy/synergy.py` (reads).

**The shuffle is the experiment.** Where a card lands in the shuffled library is pure chance, so
comparing games by the *place* of two cards is a fair test. Comparing games by whether they were
*drawn* is not: long games draw more cards. Three tests use this:

1. **All pairs at once (screen).** One deck, many games, each with a known order. For every pair:
   how much more it wins when both cards lie where a game normally gets to, beyond what each adds
   alone. Each card's average level is taken out, because a pair competes with other pairs, not
   with nothing. One run measures all pairs. The spread of the results, less the spread the same games give
   when their results are shuffled, says how much pair synergy the whole deck holds.
2. **A dealt pair (confirm).** Each game four times: both cards in the top 17, only one, only the
   other, neither. For one pair this needs a bit over half the games of test 1. Top 17 against the rest is worth
   about 0.68 of "both reached" (SIM 88), so the two tests' numbers are compared after that conversion.
3. **A pack test (themes).** Each game four times: a deck with no theme card ("none"), the same deck with the pack's N cards
   for its N weakest, a random half of those swaps, the other half. None + all - half - half cancels each card's own
   value. What is left is how the swaps work together: new cards with each other, *plus* the pushed-out
   cards with each other, *minus* new with pushed-out. Placebo packs, which push out the same cards,
   are what separates the theme from the rest. The factor 2(n-1)/n is exact for pairs; an effect that needs three cards
   counts 1.5 times.
4. **The gain** is a different number: Brom's list with the pack cards it lacks put in for its weakest others, minus
   Brom's list, in the same games. Other theme cards in his list stay, so "size 8" means at least the first 8. This is what a player
   would do and feel. A size his list already has in full gets no gain row.

Synergy is worked out on **log-odds** and printed as points at the table's own win rate. On plain win rates a pack that is
simply 10 points worse than what it replaces, with no synergy at all, would show +1.8 at the stress table. The plain version is
printed beside it.

**How often it matters.** The effect "when both turn up" is always multiplied by how often both do. The
first estimate, 4%, was for turn 8 only. Over a whole game the median Thanos game reaches 23-24 of the 74
cards, and a given pair is reached in about **10%** of games (SIM 88, 8,000 games). So a pair worth
10 points when both turn up is worth about 1 point to the deck. Measured again on SIM 89.

**Commander.** Thanos is always there, so his synergy is a card's value with him minus its value without the
ability in question. For the power-up: Thanos with and without it, times our creatures' mana values
all odd, all even or half and half, with the costs unchanged. That gives the most that building around
odd or even could ever add, before any card is swapped.

## Rules for calling something real (written before any counted game)

Follows METHODOLOGY 1-4b, with one difference in the unit. Tables: `brom_top_table.tsv` (realistic) and
`stress_table.tsv` (stress), focus 1.3.

- **Unit: the game, pooled over seeds.** The decks here are fixed, and every game has its own random stream, so a seed is
  only a block of games; it doesn't draw new pools or decks as a bench seed does (METHODOLOGY 2). Errors are paired game
  errors and the bars are z values. The seed-by-seed means are printed as a check. Still at least 8 seeds, at least 4 of
  them the reviewer's, and the reviewer's pooled games are the headline.
- **One deciding number per candidate**: the plain mean of the two tables. **Neither table may be below -1.64 SE** (turned
  round for a clash).
- **Screens only nominate.** Fresh seeds confirm, and the bar counts the most candidates a question may send there, fixed
  here whether or not all are used. All bars are two-sided, 5% a question.

| Question | Sent to confirmation, at most | Bar |
|---|---|---|
| Thanos: "all even" and "all odd", the part that needs the power-up | 2 (no screen) | z >= 2.24 |
| Pairs, helping or clashing: the dealt test | 10 | z >= 2.81 |
| Packs: the gain over Brom's list | 6 pack sizes | z >= 2.64 |
| Packs: synergy beyond the placebos | the same 6 | t >= 3.36 on 9 df |
| Wipe clash: Fumigate with creatures | 1 (no screen) | z >= 1.96 |

- **Step 1 passes** when, at both tables pooled: the dealt link (planted minus unlinked, both dealt) has z >= 4; the all-pairs test puts
  planted minus unlinked at z >= 4 and first; its size on the deck is within 2 SE of the plain win-rate difference; and the
  unlinked pair's own interaction stays under z 2.58. **It must pass again on SIM 89 before any counted game**, because with
  ten cards seen and three or more put back, a card's place no longer maps so simply to "reached". If only the size
  check fails, the curve is re-measured and the check repeated on fresh seeds.
- **Thanos.** The power-up's worth (deck minus deck without it) is reported with its 95% interval; it needs no bar. "All even" and "all odd"
  are ceilings, never quoted as a gain. If neither clears its bar, no deck is built around costs. If one does, that
  creature pack goes to confirmation whatever its screen says, inside the 6.
- **Pairs.** The 10 largest |z| in the all-pairs screen go on.
- **Packs.** Screen: every theme at 8 and 16 (Jace, which has 4 cards, at 4), the gain and the synergy. The 6 with the best gain in standard
  errors go on. A confirmed pack's sizes 4 and 12 are then measured on fresh seeds, each at z >= 2.87 (the pack passes
  its own share of the 5% on, split in two), to find the smallest size that pays.
  - "Confirmed" means the gain clears its bar. Cards can be good without synergy; the two numbers are reported apart.
  - 14 theme sizes are already in Brom's list in full (spells, big, enters, even and odd at 8 among them). They have no
    gain to measure and can't be confirmed as a pack; their synergy is still screened, as information.
  - Synergy counts only beyond **10 placebos made for that pack**: random cards from the whole card list, in the same
    slots of the same deck, so the same cards are pushed out; creature for creature, spell for spell, average cost within
    0.3. Theme minus placebo mean, with error sqrt(SE^2 + tau^2 + s^2/10): SE is the theme's own, s^2 the variance of the placebos' results, tau^2 what of it their own errors don't explain (`synergy.py beyond`).
- **Wipe clash.** The average raw interaction of Fumigate with our creatures (`synergy.py pairs --group`), over all games of the all-pairs runs, with card averages left in.
- Nulls are written down with their upper limit ("at most x points"), not as "no synergy". A pack size not tested is
  "not tested", never "doesn't pay".
- Precision: a 16-card pack's synergy has an error of about 2.65 from 2,000 games of each deck, so ±0.6 at one table
  takes 40,000 (the screen) and ±0.3 takes 150,000. The gain's error is a bit over half of that for the same games.

## Themes to test

From Brom's cards: Villains; noncreature spells with prowess, both Thors and Saheeli; artifacts;
legendaries (storied); +1/+1 counters and power-ups; big creatures (power 4+, teamwork); empower Jace;
enters-the-battlefield creatures with The Mind Stone; odd creatures; even creatures. Clash: board wipes with
creatures (one planned test on the all-pairs games, not a pack). The lists are in `research/tools/synergy/themes.tsv` and are frozen at the first counted game.
Other commanders come after Thanos, with the themes that hold up.

## Output

`data/theme_packs.tsv`: one row per pack, size, commander and table. Columns:
`/mnt/project-files/synergy/pack-file-format.md` (moves into the app's pull request). Screened numbers
never go in as gains; tested packs that don't help do, marked null.

## Counted runs, author's half (fixed 24 Dec 21:25 UTC, before any of these games)

SIM 89, Thanos 24 Dec list, both tables, focus 1.3, main ec653fc.

| Run | Games | Seeds (`synergy_lab`) | Use |
|---|---|---|---|
| Power-up, all even, all odd | 4 seeds x 10,000 games x 8 decks | 160101-160104 | first half of the two planned tests; the reviewer plays the other 4 seeds, which are the headline |
| All pairs, the deck alone | 8 seeds x 60,000 | 160111-160118 | screen for 10 pairs; spread of pair synergy; Fumigate with creatures |
| Pack screen: 9 themes at 8 and 16, Jace at 4 | 80,000 games (40,000 a table) x 4 to 6 decks | 160201-160219 | names at most 6 pack sizes by gain in standard errors |

| Dealt pairs: the 10 below | 4 seeds x 6,000 games x 4 deals a pair | 160221-160224, the same for every pair | first half of the confirmation; the reviewer plays 4 more seeds of the same size, the headline |

| Pack gains: the 6 sizes below | 4 seeds x 20,000 games x 7 decks | 160231-160234 | first half of the confirmation; the reviewer plays 4 more seeds of the same size, the headline |

The 6 pack sizes, fixed 24 Dec 22:41 UTC after the pack screen and before any of their games: artifacts 8, legends 8, Jace 4, even 16, legends 16
(the best five gains in standard errors; none was above zero) and odd 16 (even and odd were promised by the power-up result). **Their cuts changed, and
that is why they get a second try.** The screen's gain decks cut the cards with the lowest general values, which are old and put Patient
Instructor, Kree Commandos, Ravening Warg and Vigorbloom Vanguard last, though the 24 Dec swaps that brought those in won 4 to 5 points at the realistic table. They
now cut the cards worth least in this very deck, read from the all-pairs games (`thanos_worth_sim89.tsv`, `packs.py --cuts`), Saheeli and the
rocks kept as before. The packs and the bar (z >= 2.64, neither table below -1.64 SE) don't change. No placebos are played unless a gain clears its bar.
Added before any result, asked by reviewer 1:

- This is the last try for these packs on this list. If none clears, the answer is "no tested pack beats the list", with upper limits.
- A gain here is a swap, not yet a pack. Artifacts 8 is one swap (Iron Man for Thor, God of Thunder) and so is legends 8 (Óin for Arbiter of Woe):
  whatever comes out, they are called single-card swaps. The cut cards measured worst, so any fair card in their place may gain. If a larger size
  clears, its placebos make the same cuts with random cards coming in, and only the gain beyond them is the pack's.

The 10 pairs, fixed 24 Dec after the all-pairs screen and before any of their dealt games; the sign is the screen's and must hold:
clashes Arcane Signet + Dependable Quinjet, Sol Ring + Thought Vessel, Captain Marvel + Zetalpa, Attercop + Sol Ring, Storm + Zetalpa,
Doctor Doom + Massacre Wurm; helpers Sol Ring + Zetalpa, Doctor Doom + Sol Ring, Dependable Quinjet + Zetalpa, Arcane Signet + Zetalpa.

Fumigate's creature group: the 21 creatures of the list, Thanos aside (he isn't in the library).

## Status

**24 Dec, SIM 88, trial.** Old mulligan rule, so nothing here is a result. Author's output:
`research/data/synergy_trial_2026-12-24.txt`; seeds: `research/metrics/seeds/2026-12-24-synergy-trial.tsv`.
Thanos 24 Dec list, both tables pooled.

| Check | Author | Reviewer 1 |
|---|---|---|
| Dealt pair: the link itself (planted minus unlinked) | +6.9 ± 0.5 | |
| Dealt pair, planted, interaction | +7.5 ± 1.2 | +6.4 ± 1.2 realistic, +5.1 ± 1.2 stress |
| Dealt pair, same cards without the link | +0.9 ± 1.2 | -2.0 ± 1.2 realistic, +0.6 ± 1.1 stress |
| All pairs, planted minus unlinked | first of 820, z 11.1 | z 10.5 |
| Its size on the deck, against the plain difference | +0.61 ± 0.05, +0.55 ± 0.04 | +0.59, +0.52 ± 0.05 |

**Step 1 again on SIM 89** (author, seeds 160051 and 160061, `research/data/synergy_step1_sim89.txt`): the signs, ranks and z values pass,
the size check **fails**. The dealt link reads +5.7 ± 0.3 (z 17.5); all pairs puts planted minus unlinked first of 820 at z 11.9; without
the link -0.5 ± 0.9. Its size on the deck is +0.57 by all pairs against +0.46 by plain win rates: +0.11 ± 0.03, because the two
come from the same games (correlation 0.81; reviewer 1 found the same on SIM 88, +0.09 ± 0.04, and +0.09 ± 0.03 on SIM 89, seed 161030). The first reading here, 1.8 SE, took them as
independent and was wrong.

**So all-pairs sizes are never quoted as a gain** (changed after that result, before the all-pairs screen was read; agreed with
reviewer 1). They read 15-25% too large on both SIM versions. Putting the true chance that both places are reached in the place of the product
makes it worse (+11%), so that isn't the cause; a guess, not tested, is that a pair reached late is worth less than one reached early.
The test only ranks: a pair's size comes from the dealt test on fresh seeds, and the spread of pair synergies and Fumigate's number are upper readings.

**Thanos's power-up, odd and even: done** (SIM 89, 8 seeds x 10,000 games a deck; first number the reviewer's 4 seeds, the headline, second the author's).

| Against the 24 Dec list | Reviewer | Author | Reviewer, realistic / stress |
|---|---|---|---|
| Without the power-up | -9.4 ± 0.3 | -9.8 ± 0.3 | -9.6 / -9.3 |
| All creatures even | +2.9 ± 0.2 | +2.2 ± 0.2 | +1.9 / +3.9 |
| All creatures odd | +1.4 ± 0.2 | +1.5 ± 0.2 | +3.3 / -0.4 |
| Half and half, a control | +0.5 ± 0.2 | +0.1 ± 0.2 | +0.9 / +0.1 |
| The part of "all even" that needs the power-up | +3.0 ± 0.2, z 13.3 | +2.0 ± 0.2 | +2.2 / +3.8 |
| The part of "all odd" that needs the power-up | +2.0 ± 0.3, z 7.5 | +2.1 ± 0.3 | +3.5 / +0.4 |
| The same part of the control | +1.2 ± 0.3 | +1.0 ± 0.3 | +1.3 / +1.2 |

Both clear z 2.24, so the even and odd creature packs go to confirmation. They are ceilings: they change every creature's mana value for free.
Real decks have to give up better cards to get there.

The matching itself, read as the power-up part minus the control's (a comparison chosen by reviewer 1 after seeing the data, so a reading and not the test):

| | Reviewer | Author | Reviewer, realistic / stress |
|---|---|---|---|
| Even | +1.7 ± 0.3 | +1.1 ± 0.3 | +0.9 / +2.6 |
| Odd | +0.8 ± 0.2 | +1.1 ± 0.2 | +2.3 / -0.8 |

Odd is worse than half and half at the stress table, so it isn't a build for both tables. Even helps at both.

**All pairs: screen done** (480,000 games, seeds 160111-160118, `research/data/synergy_pairs_sim89.txt`). Two given cards are both reached in
10.4% of games. The spread of true pair synergies is 0.80 points when both are reached (shuffled games: 0.00), an upper reading:
under 0.1 on the deck for a typical pair. At least 30 of 820 pairs clear z 4.01, and the pattern is the curve: rocks help the big creatures,
rocks get in each other's way, and so do two big creatures. **Fumigate doesn't clash with our
creatures**: +0.22 ± 0.20 on the deck over all 21, z 1.1 where a clash would be negative.

**The 10 pairs: all ten hold** on the reviewer's seeds and the author's, both tables pointing the same way each time. Points, beyond what the two cards
add alone, when both are among the first 17 cards of the shuffled library:

| Pair | Reviewer | z | Author | Reviewer, realistic / stress |
|---|---|---|---|---|
| Arcane Signet + Dependable Quinjet | -6.3 ± 0.5 | -12.4 | -6.3 | -7.9 / -4.7 |
| Attercop + Sol Ring | -4.8 ± 0.5 | -9.6 | -2.8 | -5.7 / -3.9 |
| Sol Ring + Thought Vessel | -4.7 ± 0.5 | -9.3 | -5.1 | -6.0 / -3.4 |
| Captain Marvel + Zetalpa | -2.9 ± 0.5 | -5.9 | -3.2 | -4.3 / -1.5 |
| Storm + Zetalpa | -2.7 ± 0.5 | -5.4 | -3.0 | -2.6 / -2.7 |
| Doctor Doom + Massacre Wurm | -1.7 ± 0.5 | -3.4 | -1.9 | -1.2 / -2.2 |
| Sol Ring + Zetalpa | +4.4 ± 0.5 | +8.8 | +4.1 | +5.4 / +3.4 |
| Doctor Doom + Sol Ring | +3.8 ± 0.5 | +7.5 | +2.3 | +3.8 / +3.8 |
| Arcane Signet + Zetalpa | +3.4 ± 0.5 | +6.9 | +2.7 | +4.9 / +1.9 |
| Dependable Quinjet + Zetalpa | +2.5 ± 0.5 | +5.1 | +2.6 | +3.1 / +1.9 |

- Both cards are in the first 17 of 74 in 5% of games, so even the largest is about 0.3 points on the deck. No pair is a reason to change a slot by itself.
- The pattern is the finding: ramp helps the big creatures; a second rock and a second big creature add less. These are the
  ten strongest of 820, so their size isn't typical.
- A clash doesn't make a card bad: Sol Ring and Arcane Signet are the two best cards of the deck. But a second rock early can be worse than an average card:
  with Sol Ring among the first 17, adding Thought Vessel takes the deck from 70.6% to 67.2% at the realistic table and 35.3% to 33.5% at stress (both halves pooled).

**Pack screen: done** (19 sizes, 80,000 games a deck, seeds 160201-160219, `research/data/synergy/screen_sim89/`). **No pack improved the list.** The 14
sizes with a gain to measure all read below zero, from -0.3 ± 0.15 (artifacts 8) to -7.0 ± 0.2 (villains 16). Pack synergy, unmatched to placebos and so
only a hint: villains 16 +1.8 ± 0.4, artifacts 16 +1.3 ± 0.5, villains 8 +1.0 ± 0.3; and against itself, legends 16 -7.2 ± 0.5, big creatures 16 -4.6 ± 0.5
and 8 -3.5 ± 0.3, even 16 -2.4 ± 0.5. Villains do work together, but Brom's extra ones are too weak to pay for it.

**The last try: null for all six** (8 seeds x 20,000 games, both tables, `research/data/synergy/gains_sim89/`). Gain over the list, points:

| Pack | Reviewer | Author | Reviewer, realistic / stress |
|---|---|---|---|
| Artifacts 8 (one swap: Iron Man for Thor, God of Thunder) | -0.26 ± 0.10 | -0.20 ± 0.10 | -0.32 / -0.19 |
| Jace 4 | -0.75 ± 0.15 | -1.21 ± 0.15 | -0.88 / -0.63 |
| Legends 8 (one swap: Óin for Arbiter of Woe) | -0.76 ± 0.10 | -0.90 ± 0.10 | -0.49 / -1.03 |
| Legends 16 | -0.96 ± 0.16 | -1.11 ± 0.16 | -0.81 / -1.11 |
| Even 16 | -1.30 ± 0.16 | -1.37 ± 0.16 | -0.99 / -1.61 |
| Odd 16 | -3.53 ± 0.18 | -3.76 ± 0.18 | -2.29 / -4.76 |

One-sided 95% upper limits (reviewer): artifacts 8 -0.09, the others below -0.5. No placebos were played, since no gain cleared. **None of the tested packs, made from
cards Brom owns, improves this list.** That isn't "synergy never pays": the even and odd ceilings show it exists, but his spare cards of those
kinds are weaker than what they replace.

`data/theme_packs.tsv` (`rows.py`) holds the six as null and the other eight measured sizes as screened. Sizes 4 and 12 were not tested (Jace
has only 4), nor were the sizes his list already holds in full. The confirmed pairs are not in the file: at 0.3 points on the deck they are no
reason to change a slot. Step 4, packs as moves in Deep optimise, stays closed.

Worth another look when Brom gets new cards of a kind (Villains first: they showed the most synergy, unmatched to placebos), or for other commanders.
