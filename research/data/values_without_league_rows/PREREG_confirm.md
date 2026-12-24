# One last try for the same values file (plan written 24 Dec 2026, before any game of it)

**This overrides a promise.** `PREREG.md` said: if any test fails, main keeps its values, and no other export of this campaign is
tested. The Thanos gate failed (-0.65 ± 0.07, behind on all 6 seeds; `RESULT.md`), and that result stands as a fail. This plan tests
the same file once more all the same, because the goal was redefined after that result: Thanos is now judged at Brom's tables and
not by a gate that is 70% peer field (`METHODOLOGY.md` §4b). The coordinator decided that; reviewer 1 accepted one try on the terms
below. Any write-up of a pass must say this and show the -0.65 beside it.

**File**: L, unchanged (sha256 starts 5a148b587d9c0ee9; made as `PREREG.md` says), against main's values file. Nothing is tuned.
**Commit for all runs**: main right after the pull request with this plan has merged, noted in `RESULT_confirm.md` before the first game.
**Opponents**: the two mix files and their decks, frozen (sha256 list in `tables.sha256`); they don't depend on card values. For part 3,
`REF_VALUES` = main's.

## Three parts, all must pass
± and bounds are over the unit named; every bound is one-sided 95%. A table's value is the plain mean of three focus settings: on us
(`--focus 1.3`), on nobody (`--focus 1`), on Will (`--focus 1.3 --focus-opp 0`). All differences are L's draft minus main's, on the same games.

1. **Brom's pool.** Both drafts made anew at the commit. 16 seeds (56921-56936), 10,000 games per deck, seed, table and focus. The seed is the unit.
   - Realistic (`brom_top_table`): lower bound above 0 (mean - 1.75 se > 0).
   - Stress (`stress_table`): mean >= 0 and lower bound >= -0.25 (mean - 1.75 se), §4b's rule. The stricter of the two versions discussed: a softer one
     would have been chosen after seeing -0.05 there.
   This deck pair was already seen (+7.30 and -0.05, focus on us only), so part 1 alone would prove little. Hence part 2.
2. **Thanos from 32 fresh pools.** `builder_bench`'s realistic pools (seed 1061, pools 1-32), a draft with each file, 2,000 games per deck, table and focus;
   pool k plays on seed 57000 + k. The pool is the unit. Mean >= 0 at **each** table, and lower bound >= -0.25 (mean - 1.70 se) for the
   **average** of the two. The bound isn't asked per table, as §4b does, because one pool varies far more than one seed: a bound per table
   would fail nearly any level draft. This is the part with real news.
3. **Test 1 again, played by reviewer 1 only**: the eight lists of 32 commanders, new pools, 8 fresh seeds claimed by the reviewer, bar **t >= 3.50**
   (2.5% split over five tries). The 7 commanders nobody has played yet are reported apart if that is cheap. The panel isn't replayed.

If all three pass, reviewer 1 replicates part 2 on 32 other pools, which must meet part 2's rule too. The reviewer's numbers are the headline.

`builder_gate` is run too (6,000 games, seeds 1331-1336) and reported beside the result, not decided on.

All games are played whatever the first ones say. A crashed run is repeated on the same seed. Parts 1 and 2 run from `run_confirm.sh` and are
read with `analyse_confirm.py`, both committed with this plan and tried out on main's file against itself (60 games, all differences 0). **If any part fails, main keeps its values and this file is closed: there's no further
try, whatever the reason.** If all three and the reviewer's
replication pass, a pull request ships L.
