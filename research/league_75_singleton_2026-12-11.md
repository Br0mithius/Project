# The league moves to 75-card singleton (11 Dec 2026, SIM_VERSION 22)

The owner wrote on 11 Dec: "the league is moving to 75 card singleton immediately". The
schedule had 60-card singleton for Sessions 6-9 and 75 cards from Session 10.

## Assumptions (owner's standing rule: assume, don't ask)

- 75 cards in all, the commander included (as the 60 was).
- Singleton: at most one copy of each card, basic lands excepted.
- From Session 6 (17 Dec) on. Sessions 1-5 keep 60 cards, duplicates allowed.
- Every other league rule is unchanged: 40 life, colour identity, pool-only, The Prismatic
  Piper free, unlimited basics.
- Opponents grow their decks from the same pools their 60-card lists came from (below).

## What changed

- `src/league.rs`: `Session::deck_rules` gives (75, singleton) from Session 6. A saved
  `rules.json` for a league session takes its deck size and singleton from the schedule
  (`refresh_deck_rules`, so files saved for Session 6-9 at 60 cards now say 75). The window
  and `msh-cli` move a saved session that has passed on to the next one
  (`app_rules_live`): a file saved for Session 5 builds Session 6's 75-card decks. Research
  tools keep `app_rules`, which does not depend on today's date.
- `research/s5_setup/rules.json` and `s6_setup/rules.json`: 75 cards, singleton, session 6.
  `s5_setup` keeps its name (tools, campaigns and notes point to it). Both `table.json`
  files now equal `league_data/table.json` (the research copies still had the older Javi
  and John stand-ins).
- Opponent decks, all grown from 60 to 75 cards by `examples/build_standin` with every
  nonbasic card of the 60-card list kept (`--with` and `--keep`), seed 22; the builder adds
  about 9 spells and 6 lands (26 to 32-33 lands, the league's scaled land goal):
  - `league_data/decks/{Andrew,Drake,JD,Javi,John,Spencer,Thomas,Will}.txt`,
  - the eight opponents of `league_data/table.json` (shipped with the app) and the research
    copies,
  - the twelve decks of `data/peer_field.txt`.
  Will (Smaug Voltron) and Drake (Tatyova counterspells) keep the assumption of PR 93: any
  league card in their colours (`--pool 400 100`), Will built as Voltron. Every other deck
  grows from its usual sampled pool (66 commons/uncommons per colour, 14 rares and mythics)
  plus its own cards. A few decks (JD, Javi, Spencer, Thanos in the field) had weak
  guildgates and taplands replaced by better lands of their pool, because the builder does not
  pin lands. Every deck passes `deck_check` under the new rules; Will keeps all 12
  equipment and Drake all 9 counterspells.
- `src/paths.rs`: `LEAGUE_DATA_VERSION` moved on, so the app installs the 75-card opponents
  once (the old table is kept as `table.before-update.json`).
- `examples/build_standin --own`: builds from the data folder's own collection (used for the
  owner's list).
- `SIM_VERSION` 22: every simulated game now uses 75-card decks. Card values measured at 60
  cards are stale; the app keeps them (newest older value) and says so until re-measured.
- CI's checked-build games (`research/tools/checked_games.sh`) play the new 75-card Thanos
  list. The baseline scripts keep their recorded inputs.
- App text: `msh-cli`'s banner and the creature-count hint scale with the deck size; the
  README's format table. The builder, land range (31-34 at 75, goal 32), curve targets,
  archetype packages, colour packs and the control quotas already scaled with deck size.

## Effect on the owner's table (pod Will / Drake / JD, focus 1.5, 3,000 games, seed 1217)

| Thanos list | opponents at 60 | opponents at 75 |
|---|---|---|
| Session 6 singleton, 60 cards (tested) | 23.4% | 19.6% |
| 75-card build (below) | 16.1% | 12.9% |

Both effects are as expected for this pool: the opponents' deeper pools fill 15 more slots
with good cards, while the owner's pool has only about 29 spare cards, so his 15 extra slots
are weaker than his 60. The Reality Fracture cards he opened on 11 Dec are the next lever.

## The 75-card Thanos list (first pass, before the Reality Fracture cards)

`league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt`: the tested 60-card
singleton list kept whole (Quinjet and the Island too, which the builder dropped but tests
favoured), plus what auto-build adds from the pool (Alien Invasion, Kree Commandos,
Moonstone, Mortify, Ninja of the Hand, Pet Avengers, Serpent Specialist, She-Hulk, Thor
Odinson) and 33 lands. Land count, 8,000 paired games (seed 4401): 33 lands best, 32 -0.34 ±
0.26, 34 +0.19 ± 0.27 (even), pure auto-build -0.80 ± 0.39.
