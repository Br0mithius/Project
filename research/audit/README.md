# Card audit, second round (the 842 cards not in play), 2026-11-29

- findings_0..5.md: first round (424 in-play cards), fixed on 2026-11-28 (67 of 76).
- findings_6..14.md: second round, batches 6-14 (639 cards), 130 findings, NOT FIXED YET.
  Batch 6 first: cards played by the field decks or with distorted values (Valkyrie's Call,
  Bilbo Thief in the Night, Loki God of Mischief, The Wondrous Wasp, Evil's Thrall; bot
  misplays on Imprisoned in the Moon, Identity Echo, M.O.D.O.K., Solitary Cell).
- not_reviewed_batch_15..17.txt: 203 cards not reviewed yet (the reviewers were cut off).
- fixer_partial_UNTESTED.patch: the fixer's unfinished work on findings_6 (Valkyrie's Call,
  Bilbo, Loki, Evil's Thrall and tests). NOT applied: with it 4 tests fail (probe snapshot,
  Bilbo, Evil's Thrall, Loki). Start from it or from scratch.
- BRIEF.md / FIXER.md: the briefs given to reviewers and fixers. Reviewer inputs are made
  with `examples/probe_cards` and data/scryfall_rulings.json.
