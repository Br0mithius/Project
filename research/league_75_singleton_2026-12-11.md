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
- `src/db.rs` (12 Dec, owner: "make sure you change the app to default to 75 card
  singleton now"): the built-in rules, used for a new data folder before a session is set
  and whenever a rules.json can't be read, are 75 cards, singleton, Session 6 (were 60
  cards, duplicates, custom). 60 cards with duplicates stays available as custom rules
  (`rules deck_size 60`, `rules singleton false`, or the window's custom size). The real
  opponents' trade picks are merged under these rules too; their decks come out identical.
- `research/s5_setup/rules.json` and `s6_setup/rules.json`: 75 cards, singleton, session 6.
  `s5_setup` keeps its name (tools, campaigns and notes point to it). Both `table.json`
  files now equal `league_data/table.json` (the research copies still had the older Javi
  and John stand-ins).
- Opponent decks, all grown from 60 to 75 cards by `examples/build_standin` with every
  nonbasic card of the 60-card list kept (`--with` and `--keep`), seed 22:
  - `league_data/decks/{Andrew,Drake,JD,Javi,John,Spencer,Thomas,Will}.txt`,
  - the eight opponents of `league_data/table.json` (shipped with the app) and the research
    copies,
  - the twelve decks of `data/peer_field.txt`.
  **Pool assumption (follow-up to PR 97):** every player opened about the same packs, so an
  opponent's collection is about as deep as the owner's (129 cards after his Reality Fracture
  packs, about 70 beyond his 60-card list). Each deck grows from its own 60 cards, its known
  trade picks, and 70 cards drawn at pack rates (10 common : 3 uncommon : 7/8 rare : 1/8
  mythic) from every league card, of which only those in its colours are kept
  (`build_standin --spares 70`; a two-colour deck keeps about half). PR 97 first grew them from
  every common and uncommon in their colours plus sampled rares (Will and Drake: every
  league card in their colours), 4-10x the owner's depth: an upper bound that made every
  opponent stronger at 75 (JD +9 points) and is no longer used. Will is still built as
  Voltron and keeps all 12 equipment; Drake keeps all 9 counterspells. No deck loses a card
  of its 60. Every deck passes `deck_check` under the new rules.
  Draws are uniform over every card of a rarity in `cards.json` (other sets included), not
  by the league's pack schedule: an approximation.

  To rebuild a deck (data dir = `data/*` + `research/s5_setup/*`, the owner's pool as
  `collection.txt`; the pool sample does not read it), with `<list>` the deck's 60-card
  nonbasic cards joined by `;` and `<picks>` its player's picks in `table.json`:

      build_standin <dir> "<commander>" <colours> <Voltron for Will, else none> 22 out.txt \
        --with "<list>;<picks>" --keep "<list>" --spares 70 [--piper <colour>]

  Colours are those of the 60-card list's nonland cards plus its Prismatic Piper colour:
  Andrew UR (Piper U), Drake UG, JD WUBRG, Javi WUBRG, John UG (Piper G), Spencer WUBRG,
  Thomas WR, Will BR; peer decks likewise (no picks). The script used is a loop over these
  (decks taken from main before PR 97).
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

## Effect on the owner's table

Mixed pods (`baseline`, 6,000 games, the 60- and 75-card version of each deck seated at random
together): with Brom-sized pools the opponents hold their strength at 75 (Will 29.9 -> 29.6%,
Drake 24.6 -> 26.6%, JD 14.1 -> 13.8%), while the owner's 75-card Thanos before the Reality
Fracture cards fell 36.0 -> 25.6%. With PR 97's deep pools the opponents gained (Will +3.9,
Drake +7.6, JD +9.0). So the drop is in the owner's list: his extra 15 slots come from much
weaker spares than his tuned 60.

Pod Will / Drake / JD, focus 1.5, 6,000 games (seed 5501), Thanos against:

| Thanos list | 60-card opponents | 75, deep pools (PR 97) | 75, Brom-sized pools |
|---|---|---|---|
| Session 6 singleton, 60 cards | 23.7% | | |
| 75-card build before Reality Fracture | 15.8% | 13.2% | 16.3% |

PR 94's archenemy focus (1.5) was calibrated at 60 cards against Brom's real record; it is not
re-fit here.

## The 75-card Thanos list (with the Reality Fracture cards)

`league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt` (also
`/mnt/project-files/decks/Thanos - 75-card singleton for Dec 17.txt`). It keeps the whole tested
60-card singleton list, and the 15 slots added go to what auto-build takes from the owner's
129-card pool (PR 98's Reality Fracture cards included): Artifist Acumen, Dedicated Commons,
Extended Absence, Ghalta the Immovable, Hexhaven Dueling Arena, Lich's Relic, Ninja of the
Hand, Protege's Awakening, Saheeli, Jewel of Avishkar, She-Hulk and Theorix Annex. Dependable
Quinjet, the Island and the Mountain stay in (the builder dropped them, but tests favour
them). 33 lands.

Checks on main 2d9adfa (SIM 22), pod Will / Drake / JD (PR 99's), focus 1.5:
- Against the build before Reality Fracture (8,000 paired games, seed 9303): +1.42 ± 0.53
  (18.25% vs 16.82%). Against pure auto-build: +0.3 to +1.2 in earlier rounds.
- Lands: 33 beat 32 (+0.64 ± 0.30, seed 7701).
- Swap screen: every spare card (66) in place of Ninja of the Hand, 2,000 games each (seed 9101).
  The top six plus Serpent Specialist for four other cuts were re-run on 8,000 fresh games
  (seed 9202). Nothing held (best Vigorbloom Vanguard +0.34 ± 0.29, Serpent Specialist +0.14
  ± 0.27), so the list stays as is. (A full `slot_scan` against table plus peer field ran
  more than 2 h without finishing and was stopped.)

## The owner's pool ships with the app (12 Dec)

Owner: "bake in my updated card pool into the app". `data/collection.txt` (compiled in as the
default collection) now holds his pool: the Mana Mixer collection (102 cards, checked against
the live collection on 12 Dec: nothing there is missing) plus the 41 Reality Fracture cards,
the same as `league_data/brom_pool_after_round4.txt` (a test keeps the two equal). A new data
folder starts with it. An existing folder's pool is replaced only if it is the empty starter
(no card lines) or exactly the pool shipped before (`league_data/brom_pool_before_reality_fracture.txt`),
after a backup to `collection.before-update.txt` (`-2`, `-3`... if taken); anyone else's pool is
never touched. Running from the repo, `data/collection.txt` is tracked: a friend who imported
their own pool into it gets a `git pull` conflict on that file (not a silent overwrite).
Research tools that read `collection.txt` from a plain `data/` folder now see this pool instead of
an empty one; `sim_bench` then benches the first owned commander's build instead of the first
peer deck, so its speed reference (82.4M instructions a game) needs re-recording.
No simulated game changes (research data folders already used this pool), so no SIM bump.

