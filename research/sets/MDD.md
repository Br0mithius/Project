# Marvel: Darkhold Destiny (MDD): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2027-04-09 (previews only).
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 6 |
| Partly played | 1 |
| Not played at all | 0 |
| Already in the league database | 0 |
| Total | 7 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

Checked card by card (`MDD_verdicts.tsv`): 7 exact, each named by a test in play; 0 partial; 0 missing.

## New mechanics, most cards first

None.

## What stops the other cards, most cards first

- approximated: beginning of Upkeep, Dig (1): Magik, Illyana Rasputin

## Read in full

- Penance Stare
- The Darkhold
- Hela, Mistress of Darkness
- Hela's Arcanum
- Rise from the Nether
- Temple of Khonshu

## Partly played

- Magik, Illyana Rasputin: "at the beginning of your upkeep, exile the top card of your library. you may play that card this turn.": Dig: look at the top N (3 if unnamed), take the best

## Not played at all


## Already in the league database

