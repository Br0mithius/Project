# Marvel: Darkhold Destiny (MDD): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2027-04-09 (previews only).
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 4 |
| Partly played | 3 |
| Not played at all | 0 |
| Already in the league database | 0 |
| Total | 7 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

## New mechanics, most cards first

None.

## What stops the other cards, most cards first

- not played: text the reader skips (2): Hela's Arcanum; Magik, Illyana Rasputin
- approximated: activated ability, OtherCounters (1): The Darkhold
- approximated: beginning of Upkeep, Dig (1): Magik, Illyana Rasputin
- approximated: spell resolves, Rule "grants an ability" (1): Hela's Arcanum
- not played: activated ability, effect not known (1): The Darkhold

## Read in full

- Penance Stare
- Hela, Mistress of Darkness
- Rise from the Nether
- Temple of Khonshu

## Partly played

- The Darkhold: "{t}: put a sin counter on ~. draw a card for each sin counter on it, then you lose 1 life for each card in your hand.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals; "{6}{b}{b}, {t}: each player's life total becomes the lowest life total among all players. activate only as a sorcery.": no parsed effect
- Hela's Arcanum: "{p}{p} — until end of turn, target creature gains "when ~ dies, return it to the battlefield tapped under its owner's control."": Rule "grants an ability": a quoted trigger a permanent gains becomes its own; "base power equal to" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not; "choose up to five {p} worth of modes. you may choose the same mode more than once.": the parser skips "choose up to five {p} worth of modes. you may choose the same mode more than once."
- Magik, Illyana Rasputin: "at the beginning of your upkeep, exile the top card of your library. you may play that card this turn.": Dig: look at the top N (3 if unnamed), take the best; "at the beginning of your upkeep, exile cards from the top of your library until you exile a nonland card. you may play those cards this turn.": Dig: look at the top N (3 if unnamed), take the best; "at the beginning of your end step, if you've sacrificed two or more permanents this turn, you may transform ~.": the parser skips "at the beginning of your end step, if you've sacrificed two or more permanents this turn, you may transform ~."

## Not played at all


## Already in the league database

