# Close-call nomination (variant 65536): results, 13 Dec (SIM 30)

Pre-registration: PREREG_close_calls.md (and its amendment: the first bench, seeds 729-736, was
invalid because builder_bench reused arm 0's value_refine result; the cache is now keyed by the
bits value_refine reads).

**Bench** (cloud run 49123005397, `research/data/refine_close_calls2/`, BENCH_REFINE=3, 1,000 games,
all 22 commanders in two halves, seeds 737-744). Per seed (mean of the two halves):
737 -0.28, 738 +0.22, 739 -0.06, 740 -0.19, 741 +0.31, 742 +0.49, 743 -0.32, 744 -0.18.
**Mean -0.00 ± 0.11 over 8 seeds (z -0.0).** 75 of 176 refined decks changed, so the variant
really ran this time (it changed 43% of decks against 0% in the invalid run).

**Thanos gate** (seeds 1025-1027, builder_gate --refine, 6,000 games): arm 0 -0.27 / -0.35 / +0.64,
65536 +0.01 / +0.39 / +1.11; paired +0.50 on average, ahead on all three seeds. It kept Artifist
Acumen for Infinite Coursework and Ravening Warg for Red Hulk.

**Verdict by the pre-registered rule: NO EFFECT, 65536 stays off.** The gate is "not worse" but
the bench is flat. Nominating close calls makes refine accept many more swaps (43% of decks), and
across commanders they net to zero. That is what you expect when refine's acceptance step (1.5 se
singles on budgeted games, then z >= 2 on fresh games) is near its power limit: some accepted close
calls are real and some are noise. Thanos's +0.50 on 3 gate seeds is within that spread.

**What this means for the draft gap.** Four refine-side levers have now been tested
(4096, 8192, 32768, 65536) and none moves the bench. The Thanos draft gap is real and located:
three spell slots plus the 33rd land, worth +0.48 ± 0.29 for the hand list at Brom's tables
(mix_31121.txt, the new seating-rule mix) and +1.01 ± 0.23 for the three spells alone. But
fixing it needs card values precise enough to rank cards 0.5 apart, not more refine search. The
cheapest real lever is more games where it matters: a values top-up for the cards on each
commander's cut line, to run after the "burst turns" SIM bump, as the next campaign.
