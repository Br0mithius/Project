# Adding a new set (routine)

How a new league set gets into the app, the engine and the builder. This follows what was done for
Reality Fracture on 11-12 Dec 2026 (PRs 98, 100, 101, 103; report
`research/rules/reality_fracture_packs_2026-12-11.md`). The next set is Nauctis. It is already
listed by name in `src/setdata.rs` (`LEAGUE_SETS`, code found on Scryfall at release) and in the
season schedule in `src/league.rs`.

Each step is one PR, or part of one, with the usual independent review. Steps 3-4 decide whether
there is a SIM bump. Batch that bump with the rules thread's next one.

## 0. A set that isn't in the league: one command

```
cargo run --profile ci --example set_import -- <CODE>
```

It downloads the set from Scryfall (needs `api.scryfall.com`), and writes `sets/<CODE>.json`
(cards), `<CODE>.tokens.tsv` (token art), the set's line in `sets/index.tsv`, and
`research/sets/<CODE>.md`: which cards the simulator reads in full, which partly, which not at
all, and the new mechanics ranked by how many cards use each. "Read in full" is the parser's own
verdict, so each of those cards still needs a test against its text (step 3).

- **Off by default.** `src/sets.rs` leaves the set out of the card database, so out of every pool,
  deck, build and game, until it is turned on: Settings > New sets, `sets on <CODE>` in the
  command-line app, or a `sets_on.txt` naming the code in the data folder. A card the league
  already has keeps its league copy. Tests use `CardDb::load_with_sets(path, &["TRK"])`.
- **On** means everything built from "every card" can use it: strong opponents, the peer field,
  realistic pools. Never leave a `sets_on.txt` in a data folder used for league measurements.
- **Before release** only officially previewed cards are taken, marked as previews. A card
  Scryfall lists without a preview source is left out and named; once you have confirmed where it
  was shown, list it in `research/sets/<CODE>_previewed.txt` and pass `--previewed`. Run it again
  after release: it replaces the files.
- **The whole list is out, the set isn't** (Wizards' card image gallery is complete, usually a
  week before the release): `--all` takes every card without asking for a preview source.
- `--report-only` redoes the report, `--compare` checks a league set against `cards.json`,
  `--from <file>` reads Scryfall JSON from a file.
- `--join-league` moves the set into the league: its cards into `data/cards.json`, its tokens into
  `data/token_art.tsv`, and its own files are removed. A card the league already has keeps its copy.
  The set is listed in `sets/joined_unfinished.txt`: the tests that every league card is read and
  played skip it until its line is taken out, once the report has nothing left to do.
- A card with an `exact` verdict in `research/sets/<CODE>_verdicts.tsv` (its test is named there)
  has what it does counted as played in the report, so the report lists what is still to do.

### The day the list is out (Nauctis: 5 Feb 2027, its list about a week earlier)

1. `cargo run --profile ci --example set_import -- NAU --all --join-league` (leave out `--all` from
   the release day on). Without `--join-league` the set stays a test set that is off.
2. `UPDATE_PROBE_SNAPSHOT=1 cargo test --profile ci --lib probe_snapshot`, then the whole
   `cargo test --profile ci --lib`.
3. Open the pull request. From the merge on the cards are in the app, the pools and the packs of
   the schedule. Cards that enter the bots' pools change games: ask for a SIM number (step 4).
4. The report `research/sets/NAU.md` says which cards play in full, which partly and which not,
   the mechanics most cards wait for first. That is the work list for step 3 below, the only part
   that takes longer than the day. Look up league decks first: a card nobody can own yet waits.
5. Text can change until the release: run `--compare` on the day and correct what differs.

## 1. Card data (`data/cards.json`)

- Repo: `python3 tools/verify_with_forge.py --import-set <CODE> --write` once Forge's edition
  file exists (it reads Forge's card *data*, oracle text and set lists; it never copies Forge code,
  which is GPL-3). Add the set to `EDITIONS` in that script and its code to `LEAGUE_SETS`.
  Before Forge has the set, the app's Settings > "Update card database" (`setdata::update_cards`,
  Scryfall) adds the cards. Check the text of any card added by hand against Scryfall and mark it
  `confidence: verified` only after that.
- `data/cards.json` is compiled into the app and the web build (`src/paths.rs`), so a new release
  or Pages deploy is needed before players see the cards without pressing the button.
- Product-only cards (precon or Special Guests, like Necrodominance as set `SPG`) go in with
  their own set code. Leave the collector number empty when it is unknown (no image, nothing else).

## 2. Brom's pool

- Opened cards: append to `league_data/brom_pool_after_round<N>.txt` and to `data/collection.txt`
  (the compiled-in default pool, PR 103; the app upgrades a saved pool only when it is empty or
  exactly the previous default, after a backup).
- Read card lists from photos card by card and get the list confirmed before committing.
- Mana Mixer: never write to it without Brom's yes.

## 3. Engine check (does the simulator play every new card as printed?)

Data dir = `data/*` + `research/s5_setup/*`. Put every new card name in one file.

1. `cargo run --profile ci --example sim_coverage -- <data> --tsv out.tsv`: coverage per card
   (exact / approximate / not played). Add `--gaps <deck>` for a deck of all the new cards.
2. `probe_cards <data> <names file>` (each ability fired on a standard board) and
   `card_cov <data> "<card>"...` for anything unclear.
3. `card_play <data> <Thanos deck with all new cards> 400 400 out.txt --check` (400 games against
   the table, 400 against the peer field): no panic, every card cast or used, targets on the right side.
4. For each gap: fix in the engine with a test in `src/playtest/tests.rs` (or conformance /
   rule-label tests), add the card's entries to `coverage_audit.rs` with the test name, then
   `UPDATE_PROBE_SNAPSHOT=1 cargo test --release probe_snapshot` and commit
   `data/probe_snapshot.txt`.
5. Write `research/rules/<set>_<date>.md`: what was checked, what changed (CR numbers), what is
   still simplified, ranked by impact on Brom's decks.

## 4. SIM bump or not

- Log hashes: `baseline` with `--log-hash` on the league table (seed 7001) and the peer field
  (seed 7002), main vs branch. Equal hashes on both mean no league deck plays differently: no bump
  needed for the league. A changed card that only matters to new decks still needs a bump when
  values will be measured for it.
- Pre-merge checks as in `research/METHODOLOGY.md` (worked examples of log-hash proofs are in
  the step notes of `research/design/stack_priority_layers.md`): lib tests
  (`--profile ci`), hero baseline main vs branch (Thanos 75), peer `policy_ab` on fresh seeds.

## 5. Opponents

- Stand-in opponent decks and pools are Brom-sized (PR 99). If the set is in everyone's packs,
  rebuild the pools with `build_standin --pool <size> <rares>` so the table opens the new set too.
  Write down the assumptions (as in `research/standins_will_drake_2026-12-11.md`).

## 6. Card values and the builder

- New cards have no measured value until a campaign runs. After the bump, run the values
  campaign (`research/tools/campaign/run_campaign.sh`; export with the typical-card baseline,
  `export_values.py --typical 5`) and ship
  through `builder_bench` (general) and the Thanos test at Brom's tables, per METHODOLOGY 3 and 4b.
- Test the new cards for Thanos directly: `slot_test` / swap scan of each new card against the
  Thanos 75 list on fresh seeds (`research/tools/scoreboard.py --seeds`). Report packages
  (archetypes, synergies) separately from single swaps.

## 7. Ratings and the web

- Ratings: "Update ratings now" refreshes Scryfall tags for the new set. EDHREC is thin for new
  sets (half weight for 90 days), so expect weak signals at first.
- Web: the Pages workflow rebuilds on merge to main; check the new cards show up in the browser
  pool and that their images load (Scryfall).

## Checklist

1. cards.json has the set; text verified; `LEAGUE_SETS` / `EDITIONS` updated.
2. Brom's pool files updated (repo); Mana Mixer only with his yes.
3. Coverage, probes and `card_play --check` clean; gaps fixed with tests; probe snapshot updated;
   set report written.
4. Log hashes decide the SIM bump; batched with the rules thread.
5. Opponent pools include the set (assumptions written down).
6. Values campaign after the bump; bench + gate; Thanos swap tests on fresh seeds.
7. Release / Pages rebuilt; new cards visible in both.
