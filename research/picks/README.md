# The pick and trade helper's quick estimate

League > Picks & trades (`src/picks.rs`) says how many win-rate points a card on offer would add
to the deck: the builder's score of the card less that of the card it replaces, turned into
points and scaled by `QUICK_SCALE`. This is how close that comes to the same swaps played out.

    cargo build --release --example pick_gains
    python3 research/picks/check.py target/release/examples/pick_gains

Played results (no new games were run for this; both sets came from earlier work):

* `swaps_2026-12-23.tsv`: 106 one-card swaps of the Thanos 75 list, from the methodology audit
  (research/METHODOLOGY.md 4a): two runs of 4,000 games at the rebuilt next table and one against
  the peer field. 41 take a deck card out for Kree Sentinel, 65 put a spare in.
* `offers_2026-12-14.tsv`: 408 cards on offer, each in place of Ninja of the Hand, 4,000 games at
  the table of 14 December (the opponents' older decks).

With the values shipped on 24 Dec 2026 (`check.py`; the error has the games' noise taken out):

| Set | r | slope | shift | error |
| --- | --- | --- | --- | --- |
| 106 swaps, table and peer field averaged | 0.54 | 0.91 | -0.20 | 0.54 |
| ... next table only | 0.27 | 0.67 | -0.51 | 0.96 |
| ... peer field only | 0.79 | 1.15 | +0.11 | 0.00 |
| 408 cards on offer | 0.62 | 0.91 | -0.16 | 0.00 |

Picking the 8 best of the 408 by estimate: estimated +1.06, played +0.56 (all 408 played -0.14 on
average, because Ninja of the Hand is a little better than the slot the estimate assumed).

What follows from it:

* `QUICK_SCALE` is 0.7: unscaled, the slopes were 0.62 (deck card cut), 0.85 (spare added) and
  0.63 (cards on offer), so the raw estimate was about a third too big. It was fitted on these
  sets, so it is not held-out evidence.
* `QUICK_SD` is 0.6, the error left against the average of the table and the peer field. The
  estimate is much weaker for the rebuilt next table alone: the shipped values were measured
  against the old decks (SIM 30 and older). The page says so while the values are stale, and its
  test button plays the cards instead.
* It finds good candidates, not the winner: test a short list before spending VP.

When the re-measured card values ship, run `check.py` again and set both constants from it.
