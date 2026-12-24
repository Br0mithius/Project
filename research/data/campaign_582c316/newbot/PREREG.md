# Do the card values survive the coming bot change (SIM 76)? Written 24 Dec 2026, 01:36 UTC, before any game
SIM 76 makes the bot cast creatures before other spells and stops it from drawing first. The campaign is pinned to
the old bot. This decides whether it goes on or starts over on the new one.

- **Bots:** campaign commit 582c316a plus the play guide's rule (bit 109: a castable creature spell worth more
  than 0.3 gets +50). Old = no flags. New = every seat with bits 109 and 1024 (`MSH_AI_EXP`), as SIM 76 will be.
  One binary for both.
- **Amended 01:48 UTC**, no new-bot game played yet: SIM 76 will also drop the commander's wait for its power-up (bit 27), so
  New = bits 109, 1024 and 27. The last two only touch decks whose commander has a power-up.
- **Cards:** 40 per deck, drawn at random by kind (seed 20261224; rules text sorts them): 14 creatures, 10 removal
  spells, 10 card draw spells, 6 mana rocks (`cards.tsv`). Decks: Brom's list, King T'Challa (WU), Elenda (WB).
- **Games:** `measure_commander`, campaign inputs and options, 6,000 games per card (half table, half peers), seed 104,
  Brom's list first. Value = the 30/70 blend.
- **Read:** shift = new - old per card. Card values are above a baseline, so only differences between kinds count.
  Errors: spread of the shifts within a kind.

**Start over if any of these holds** (the real spread of card values in a deck is about 0.6, and the
builder's close calls are about 0.3 apart):
1. Creatures against all other kinds move apart by 0.30 or more, with a 95% interval that leaves out 0, in Brom's
   list or on average over the three decks.
2. Any one kind against the rest moves by 0.40 or more, with |z| >= 2.6, in Brom's list or on average.
3. The two bots' values, corrected for their errors, correlate less than 0.85 over the cards of all three decks
   (each deck's mean removed).

If rule 1 lands between 0.20 and 0.30 in Brom's list, his 40 cards play another 12,000 games (seed 105), pooled, and the
rules are read once more. Otherwise the campaign goes on.

**Amended 02:15 UTC**, after Brom's list was read with bit 27 (no rule met, correlation about 1.0) and before any new-bot
result of the other decks was read: SIM 76 keeps the commander's wait after all. Brom's list plays the new bot again
without bit 27 (same seed, files `newb_*`), and that decides; the first read stays as an extra. Decks whose commander
has no power-up play the same either way.

**Added 02:35 UTC**, after all three decks were read: the corrected correlation came out above 1, because both bots played
the same deals, so their errors are partly shared and the correction overstates the agreement. The uncorrected 0.81
understates it. So rule 3 is read against the old bot on fresh deals (seed 105, 3,000 games, all three decks; files
`fresh_*`): errors are then independent. Rules 1 and 2 don't change.
