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
| 1 | The test, checked on a planted synergy | Find card synergies that win games | see Status |
| 2a | Synergy with Thanos himself, first his odd-or-even power-up | same | see Status |
| 2b | Every pair of cards already in Brom's deck, at once | same | see Status |
| 2c | Themes at 4, 8, 12 and 16 cards | same | see Status |
| 2d | Clashes, like Fumigate in a creature deck | same | see Status |
| 3 | Packs and a synergy view in the app, from `data/theme_packs.tsv` | Add theme packs to the deck builder | building on an empty file |
| 4 | Deep optimise tries a pack as one move | Make the app build stronger decks | only if step 2 confirms a pack |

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
   with nothing. One run measures all pairs, and the spread of the results, minus the noise, says how
   much pair synergy the whole deck holds, even when no single pair stands out.
2. **A dealt pair (confirm).** Each game four times: both cards near the top, only one, only the
   other, neither. For one pair this needs about a third of the games of test 1.
3. **A pack test (themes).** Each game four times: no theme card, all N of them, a random half, the
   other half. None + all - half - half is what the cards add to *each other*. No card's own value has to
   be measured, and cards that are simply good don't look like synergy. The gain against the deck's
   own cards comes from the same games. Each pack plays the deck's own best other cards in the
   slots it takes (`research/tools/synergy/packs.py`); the lists are in `research/tools/synergy/themes.tsv`.

**How often it matters.** The effect "when both turn up" is always multiplied by how often both do. The
first estimate, 4%, was for turn 8 only. Over a whole game the median Thanos game reaches 23-24 of the 74
cards, and a given pair is reached in about **10%** of games (SIM 88, 8,000 games). So a pair worth
10 points when both turn up is worth about 1 point to the deck. Measured again on SIM 89.

**Commander.** Thanos is always there, so his synergy is a card's value with him minus its value without the
ability in question. For the power-up: Thanos with and without it, times our creatures' mana values
all odd, all even or half and half, with the costs unchanged. That gives the most that building around
odd or even could ever add, before any card is swapped.

## Rules for calling something real (written before any final run)

Follows METHODOLOGY 1-4b. Tables: `brom_top_table.tsv` (realistic) and `stress_table.tsv` (stress),
focus 1.3, read separately. The seed is the unit; the reviewer's fresh seeds are the headline.

- **The test itself passes** if a planted pair (an enchantment that turns a plain 1/1 into a 10/10 flier) is
  found by the dealt-pair test at z >= 3, the same two bodies without the link show nothing (|z| < 2),
  and the all-pairs test ranks the planted pair first and agrees with the dealt test within 2 SE.
- **Pairs.** The screen names at most 10 pairs. Each is confirmed on fresh seeds with the dealt test,
  bar z >= 2.81 for 10 (Bonferroni), and must not point the other way at either table beyond noise.
- **Themes.** The list below is fixed before the games. Every theme and size counts as a test. A pack is
  "confirmed" when, on at least 8 fresh seeds with at least 4 of the reviewer's, its gain over Brom's own cards
  clears the Bonferroni bar at one table and isn't below 0 beyond noise at the other. A pack can be worth playing
  because its cards are good, without synergy; the two numbers are reported apart.
- **Placebo.** Packs of random cards with the same mix of costs and types run beside the themes. A theme's
  synergy counts only beyond theirs.
- **Clashes.** Same as pairs or packs, with the sign turned.
- Nulls are written down with their upper limit ("at most x points"), not as "no synergy".

## Themes to test

From Brom's cards: Villains; noncreature spells with prowess, both Thors and Saheeli; artifacts;
legendaries (storied); +1/+1 counters and power-ups; big creatures (power 4+, teamwork); empower Jace;
enters-the-battlefield creatures with The Mind Stone; odd creatures; even creatures. Clash: board wipes with
creatures. The lists are in `research/tools/synergy/themes.tsv` and are frozen at the first counted game.
Other commanders come after Thanos, with the themes that hold up.

## Output

`data/theme_packs.tsv`: one row per pack, size, commander and table. Columns:
`/mnt/project-files/synergy/pack-file-format.md` (moves into the app's pull request). Screened numbers
never go in as gains; tested packs that don't help do, marked null.

## Status

**24 Dec, SIM 88, author's trial on one seed per test.** Old mulligan rule, so nothing here is a result.
Output: `research/data/synergy_trial_2026-12-24.txt`; seeds: `research/metrics/seeds/2026-12-24-synergy-trial.tsv`.
Thanos 24 Dec list, realistic / stress table.

| Check | Result |
|---|---|
| Dealt pair, planted link | +8.1 ± 1.8 / +7.0 ± 1.6 when both are dealt: found at both tables |
| Dealt pair, same cards without the link | -0.8 ± 1.7 / +2.9 ± 1.6: nothing clear |
| All pairs, planted link | ranked 1st of 820, z 5.1 (55,680 games) |
| Link alone, all-pairs test against the plain win-rate difference | +0.57 on the deck against +0.54 ± 0.05: agree |
| All pairs with the results shuffled between games (12 times) | spread 0.02 to 0.12 ± 0.08: close to none, as it should be |

So step 1 works, pending review. First hints, to be tested on fresh seeds and SIM 89:

- **The power-up is worth about 9 / 10 points** to the deck. If every creature of ours had an even cost and nothing else
  changed, it would add +1.1 ± 0.5 / +3.2 ± 0.5; all odd +1.4 ± 0.5 / -0.4 ± 0.5. That is the ceiling: a real
  deck can only move a few creatures and pays for it in card quality. The list is split 12 even, 9 odd.
- **Pairs are small.** The spread of true pair synergies is about 0.7 points when both turn up, under 0.1 on the
  deck for a typical pair. The strongest is a clash: Arcane Signet with Dependable Quinjet (-0.6 on the deck, z -4.5),
  two mana sources that overlap.
- Themes (test 3) have only had a smoke run. `packs.py` writes the decks: 10 themes and 5 placebos.
  A whole pack's synergy is noisy: about ±0.3 at one table takes 90,000 games of each deck. So the screen plays sizes 8
  and 16 first, and 4 and 12 only for themes that show something.

Next: SIM 89, then the all-pairs run and the odd-or-even arms on 8 fresh seeds, then themes with their placebos, then
confirmations with the reviewer. The large runs go to GitHub after the coordinator has given a slot.
