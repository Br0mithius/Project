# Card values by commander, and cards that gain value together (plan, 3 Dec 2026)

Owner's request: a data folder per commander with each card's value in that commander's
deck; each card's average over commanders compared with its value in each deck; then
groups of cards that gain value together across all or most decks.

## Order (so no measurement mixes simulators)

1. Finish the current rules-fix batch from the other-decks audit (`audit/other_decks_audit.md`),
   tests green, `SIM_VERSION` 9. Nothing is measured for this plan before that: every row
   in it is measured on one simulator version, recorded in each row.
2. Per-commander values (below).
3. Groups that gain value together (below), on the same version.
4. Only then: decide with the owner whether any of it changes what the app ships
   (`data/sim_card_values_default.tsv` is not touched by steps 2-3).

## 2. Per-commander values

- Commanders: Thanos (the owner's Session 5 list), the eight league stand-ins
  (`league_data/decks/*.txt`), and the twelve peer-field commanders (`data/peer_field.txt`):
  21 decks, all in one folder layout `research/values_by_commander/<commander>/`.
- What is measured, per commander: every nonland league card legal in its colour identity,
  played in that commander's deck in place of its spell nearest 3 mana (`measure_all
  --host <deck>`), paired games against the same opponents for every commander (table 30% +
  peer field 70%, as the app's values), same game count per card (planned 1,500 per card
  per deck, about +-0.3 points; cards that matter re-measured to +-0.15).
- Each folder holds: `deck.txt` (the exact list used), `values.tsv` (card, value, se, games,
  sim version, seed, date), `run.txt` (command, commit, data-folder checksum).
- The comparison: `research/values_by_commander/summary.tsv`, one row per card: number of
  commanders measured, inverse-variance mean, random-effects mean and between-deck spread
  (tau, I^2), and per commander the deviation from the mean with its z-score. A deviation
  counts as real only at |z| >= 3 (about 1,000 cards x 21 decks are compared, so smaller z
  happen by chance), and is re-measured on fresh games before it is reported.
- Seeds: one fixed seed per commander, recorded; confirmations on a different seed.

## 3. Groups that gain value together

- Candidates, not guesses: pairs and small packages nominated from (a) the rules-text
  synergy reader (`synergy.rs` / `package_synergy`), (b) cards that appear together in many
  league decks, (c) step 2 outliers (a card worth much more with one commander usually means
  a partner card in that deck).
- Measured with `package_synergy --with` (2x2 on the same games: both, each alone, neither):
  interaction = value together - value of each alone. Each candidate is measured in every
  deck of step 2 where both cards are legal.
- A group "gains value together across most decks" only if the interaction is positive in
  at least two thirds of the decks where it was measured and the pooled interaction is at
  least 3 standard errors above zero; then confirmed on fresh games.
- Output: `research/card_groups.tsv` (group, decks measured, decks positive, pooled
  interaction, se) and a short write-up.

## Protections (same as `OTHER_DECKS_PLAN.md`)

Shipped values, peer field, table, the owner's tested lists and earlier research data are
read-only here. Every number carries its simulator version, seed and game count.
