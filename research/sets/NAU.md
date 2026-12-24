# Nauctis: The Sunken Realm (NAU): what the simulator plays

Written by `examples/set_import.rs`; cards fetched 2026-12-24, set out 2027-02-05 (previews only).
Off by default (`data/sets_on.txt`).

| | Cards |
|---|---|
| Read in full, each part played exactly | 2 |
| Partly played | 4 |
| Not played at all | 0 |
| Already in the league database | 0 |
| Total | 6 |

"Read in full" is the parser's own verdict. Each card still needs a test against its printed text
before it counts as exact.

## New mechanics, most cards first

- **descend** (1): Abyssal Lotus

## What stops the other cards, most cards first

- approximated: static, effect not known (2): Salinae, the Ocean Mother; Tecton, Malignant Ruin
- approximated: activated ability, OtherCounters (1): Shimmering Citadel
- approximated: event: Cast, Copy (1): Salinae, the Ocean Mother

## Read in full

- Calmwater Mentor
- Goramou the Coral-Taken

## Partly played

- Salinae, the Ocean Mother: "~ costs {x} less to cast, where x is your devotion to blue.": no parsed effect; simulator reads the text ("costs {x} less to cast"); "whenever you cast an artifact or creature spell, copy it, except the copy is a 1/1 fish creature in addition to its other types.": Copy: token copy of a creature; spell copies repeat your last instant/sorcery; "becomes a copy" takes size and keywords
- Tecton, Malignant Ruin: "~ costs {1} less to cast for each permanent card in your graveyard.": no parsed effect; simulator reads the text (" in your graveyard")
- Abyssal Lotus: new mechanic: descend
- Shimmering Citadel: "{3}{w}{u}, {t}: you draw two cards and gain 1 life. put a depletion counter on ~.": OtherCounters: shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals

## Not played at all


## Already in the league database

