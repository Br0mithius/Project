# Machine learning and data techniques for the deck builder (1 Dec 2026)

What the literature offers, and what each idea would change here. Ranked by expected gain
for the effort, given what this project already has: a fast simulator (about 270 deck-games
a second on 4 cores), paired games on the same shuffles (common random numbers), measured
card values, and the owner's PC for long jobs.

## 1. Spend games where they matter: best-arm identification (highest value, cheapest)

Choosing the best swap from a list of candidates is a "best-arm identification" problem.
Two standard families:
- **Sequential halving** (fixed budget): play every candidate a little, drop the worse
  half, double the games for the rest, repeat. The budget is fixed in advance, which suits
  the app's "5-minute test".
- **Racing** (fixed confidence): play all candidates in rounds and drop one as soon as it is
  clearly behind.

The optimiser today gives every candidate the same 4,000 games and tries only 2 cuts. With
halving, the same budget covers about 4 times as many candidates. Most of them are dropped
after 1,000 games, and the leaders get 10,000+ games, enough to see a half-point swap.
The paired games we already use (CRN) make every round much more precise than separate
runs would.

## 2. Variance reduction beyond pairing

- **Common random numbers**: already used (the deck and the changed deck play the same
  games). This is the main reason our ± values are small.
- **Skipping games that can't differ** (23 Dec): the simulator remembers which library cards were
  looked at (`src/playtest/library.rs`). When no swapped card was, the changed deck's game is the
  base deck's game and is not played again (`lab::one_game`). Exact, not an approximation.
- **Control variates**: correct each game's result by something known to predict it but
  unrelated to the change, e.g. the opening hand's land count, or who went first. The
  textbook figures are large (a control variate cut the standard deviation to 16% of the
  raw estimate in one example). For us, perhaps 10-30% fewer games for the same precision.
  This one needs a measurement before it's adopted.

## 3. Learn the deck's value from the games already played: surrogate models

Every paired game is data. A model of "win probability given the deck" could be trained
on the games the search already plays, and then rank millions of decks without
simulating them:
- **Linear / logistic model on card inclusion** (each card a coefficient), the simplest
  surrogate. This is what our card values already are, measured one card at a time.
- **Pairwise interactions** (factorisation machines or a small neural net): capture "the
  tenth removal spell is worth less" and "Doombots help Visions" directly. This is the
  principled replacement for hand-set minimums.
- **Deep surrogate assisted search** (Zhang et al., GECCO 2022, Hearthstone): a neural net
  trained online on the search's own games predicts which candidate decks are worth
  simulating, and needs far fewer simulator runs than search alone.

The plan: log every (deck, opponents, result) the optimiser plays, fit an interaction
model, use it to propose swaps, and still confirm every proposal on paired games.

## 4. Search the deck space itself: evolutionary / quality-diversity

- **MAP-Elites** (Fontaine et al. 2019, Hearthstone) keeps the best deck in each "niche"
  (e.g. by curve and creature count), not one single best. That shows options, such as a
  faster or a more controlling build, each the best of its kind.
- **Evolutionary deckbuilding** (García-Sánchez et al. 2016) mutates decks by swaps and
  keeps winners, which is close to what our swap search does one swap at a time.
Useful for whole-deck alternatives, but heavier than 1-3. Mostly worth it with a surrogate
(3) to filter candidates first.

## 5. Better play: search-based bots

- **Information-set Monte Carlo tree search** (Cowling, Powley, Whitehouse 2012) handles
  hidden cards and shuffles; it was applied to Magic with fixed decks and beat simple MCTS
  clearly.
- Our bots are rule-based with scored options. Using ISMCTS for a few key decisions
  (attacks, wipes, the power-up's odd/even choice) would make play less exploitable and
  the simulator closer to real games. It's expensive: each decision runs many short
  simulations, so games get slower. Best limited to the decisions the audits show matter.

## 6. Learned card representations (drafting research)

Draft models trained on 17lands-scale human data (Ward et al. 2020; Bertram et al. 2021,
2024; statisticaldrafting.com) predict human picks with neural nets and card embeddings.
They don't optimise win rate, and our league's cards and 4-player 40-life format differ, so
they're useful mainly as an idea: card embeddings from rules text could give an unmeasured
card a sensible starting value instead of "average".

## 7. Checking against reality (data interpretation)

- **Calibration**: compare predicted win rates with real results by pod, e.g. a
  calibration plot. If games the simulator calls 70% are won 50% of the time, something
  is off, and the per-game logs show where.
- **Ratings across decks**: a Bradley-Terry / Elo-style model fits each deck's strength
  from many pod results, and works with the few real games we have.
- **Multiple comparisons**: when 30 swaps are screened, the top one reads high by luck
  (the "winner's curse"). We already confirm on fresh games; halving (1) handles this too.

## What to build, in order

1. Sequential halving in the optimiser (replaces the fixed 4,000-game screen and the
   2-cut limit). Measurable on the builder gate right away.
2. Log every game the optimiser plays; fit a card-plus-interactions model on the owner's PC;
   use it to propose swaps and to replace hand-set minimums.
3. A control-variate test (opening-hand lands, seat order) on existing paired data.
4. Calibration against real results, once the owner logs games.
5. Search-based play for the few decisions the audits flag, if 1-4 leave the simulator
   as the weak link.

## Sources

- Fontaine et al., "Mapping Hearthstone Deck Spaces through MAP-Elites with Sliding Boundaries" (2019): https://arxiv.org/abs/1904.10656
- Zhang, Fontaine, Hoover, Nikolaidis, "Deep Surrogate Assisted MAP-Elites for Automated Hearthstone Deckbuilding" (GECCO 2022): https://arxiv.org/abs/2112.03534
- "Evolving the Hearthstone Meta" (2019): https://arxiv.org/abs/1907.01623
- Q-DeckRec, fast deck recommendation for collectible card games: https://arxiv.org/pdf/1806.09771
- "Evolutionary Machine Learning and Games" (survey): https://arxiv.org/pdf/2311.16172
- Karnin et al. sequential halving, and fixed-deadline variants: https://arxiv.org/pdf/2106.03221 , https://par.nsf.gov/servlets/purl/10310422
- Optimal best-arm identification with fixed confidence: https://arxiv.org/pdf/1602.04589
- Yang and Nelson, CRN and control variates in multiple comparisons (Operations Research 1991): https://pubsonline.informs.org/doi/epdf/10.1287/opre.39.4.583
- MIT OCW lecture on variance reduction: https://ocw.mit.edu/courses/15-066j-system-optimization-and-analysis-for-manufacturing-summer-2003/407143d4965c8ae08b62c4be766a43db_lec21_advanced_topics.pdf
- Cowling, Powley, Whitehouse, information set MCTS (2012): https://eprints.whiterose.ac.uk/75048/1/CowlingPowleyWhitehouse2012.pdf
- Cowling, Ward, Powley, ensemble determinization in Magic: https://eprints.whiterose.ac.uk/75050/1/EnsDetMagic.pdf
- Ward et al., AI solutions for drafting in Magic (2020): https://arxiv.org/pdf/2009.00655
- Bertram et al., generalised card representations for Magic (2024): https://arxiv.org/pdf/2407.05879
