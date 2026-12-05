# Card groups (research/ROADMAP.md, "Cards that gain value together")

- `card_mechanics.tsv`: `examples/card_mechanics` output - the rules-text reader's payoff and
  enabler reading of every nonland card, per mechanic.
- `nominated_2026-12-05.tsv`: `tools/group_nominate.py` on the full campaign (stages 1-2, 22
  decks): payoff cards whose value across decks rises with the deck's enabler count (slope z
  >= 2.5), each with two portable enablers and the decks where all three are legal.
  Nomination only - correlation across 22 decks, not yet a test.
- Not yet run: `examples/group_measure` (2x2 on the same games) for each group in every legal
  deck, 2,000 games, then a fresh-seed set for groups that pass (interaction positive in at
  least two thirds of the decks, pooled >= 3 se). Waiting on the owner's decision about
  merging the engine session's rules fixes first, so the groups are measured once, on the
  final simulator.
