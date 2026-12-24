# Nauctis: The Sunken Realm (NAU): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2027-02-05 (previews only).
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 5 |
| Partly played | 1 |
| Not played at all | 0 |
| Already in the league database | 0 |
| Total | 6 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

Checked card by card (`NAU_verdicts.tsv`): 6 exact, each named by a test in play; 0 partial; 0 missing.

## New mechanics, most cards first

None.

## What stops the other cards, most cards first

- approximated: activated ability, OtherCounters (1): Shimmering Citadel

## Read in full

- Calmwater Mentor
- Salinae, the Ocean Mother
- Tecton, Malignant Ruin
- Goramou the Coral-Taken
- Abyssal Lotus

## Partly played

- Shimmering Citadel: "{3}{w}{u}, {t}: you draw two cards and gain 1 life. put a depletion counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals

## Not played at all


## Already in the league database

