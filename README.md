# Commander League Deck Optimizer

(Formerly "MSH Deckbuilder". The program files keep their old names, `MSH Deckbuilder.exe`, `msh-deckbuilder`,
`msh-cli` and the `MSH-Deckbuilder` folder in the zips, so existing installs, shortcuts and scripts keep working when
you unzip a new build over them.)

A deck builder for the **Mulligans Island Commander League (Season 2)**: build a commander deck from your
league pool, with official card images, league rules, a draft helper and trade planning. The card database covers
every set in the Season 2 rules: **Marvel Super Heroes**, **The Hobbit**, **Reality Fracture**, **Foundations** (the
Public Pool starter kit - the booster set plus its Starter Collection / Beginner Box / precon reprints, marked
"product-only" so pack odds ignore them), the league staples and Shop cards, and **Nauctis: The Sunken Realms** once it is released
(Settings > "Update card database").

The app ships with the owner's league pool (his Mana Mixer pool plus his Reality Fracture cards); a pool you have
changed is never overwritten by an update. To use your own, import it from Mana Mixer: drag the export file onto the app window, or paste it into the
Pool page's import box with Ctrl+V, then press "Replace my pool" or "Add to my pool", or with `import <file> [replace]` in the command-line app. Lines like
`1 Red Hulk (MSH) 149`, `2x Web Up`, two-faced names like `Bilbo Baggins, Burglar // Take a Glance`, and CSV files
with Name and Quantity columns are understood (exports use the same Mana Mixer format, "Front // Back" names included); "replace" keeps a
copy of the old pool in `data/collection.backup.txt`.

## Install

### Download a build (easiest)

Every push to `main` builds the app on GitHub for Windows, Linux and macOS and puts the zips on the
[**Latest build** release](https://github.com/Br0mithius/Project/releases/tag/latest)
(workflow: `.github/workflows/release.yml`), so the download is always current.

- **Windows:** download `MSH-Deckbuilder-windows.zip`, unzip it, double-click **MSH Deckbuilder.exe**. If Windows shows
  "Windows protected your PC", click "More info" then "Run anyway" (the program isn't code-signed). Tour: `dist/README-windows.txt`.
- **Linux:** download `MSH-Deckbuilder-linux.zip`, unzip, run `./msh-deckbuilder`. Needs glibc 2.39 or newer (Ubuntu 24.04+);
  on older systems build from source.
- **macOS (Apple silicon):** download `MSH-Deckbuilder-macos.zip`, unzip, then in Terminal inside the folder run
  `xattr -dr com.apple.quarantine .` once (the program isn't signed) and `./msh-deckbuilder`.

To update, unzip the new build over the old folder: your pool, decks and downloaded data stay.

Numbered versions (the window title shows the version) are on the [Releases page](https://github.com/Br0mithius/Project/releases).
To make one: raise `version` in `Cargo.toml` in a pull request; when it merges, the release workflow
makes the release and its tag (`v0.3.0`) by itself. A tag pushed by hand must match `Cargo.toml`.
The builds are not code-signed (that needs paid Windows and Apple certificates), hence the first-run warnings.

### Build from source

1. Install Rust with [rustup](https://rustup.rs) (Windows: run `rustup-init.exe` and accept the defaults; it also offers
   the Visual Studio C++ build tools it needs).
2. Get the code: `git clone https://github.com/Br0mithius/Project.git` (Windows: from [Git Bash](https://git-scm.com/download/win)), then `cd Project`.
3. Linux only, the GUI libraries: `sudo apt install libxkbcommon-dev libwayland-dev libgtk-3-dev` (Debian/Ubuntu).
4. Run it:

```bash
cargo run --release                 # the windowed app (first build takes several minutes)
cargo run --release --bin msh-cli   # the same tools as a typed command line
```

To update later: `git pull` and the same `cargo run --release`. To build the Windows zip from Linux: `tools/build-windows.sh`.

## The app

The sections are Home, Play, Deck, Lab, League and Pool: along the top on a computer, along the bottom on a
phone. The deck menu (name, save, open, export), the session you build for, recent messages and Settings are in the
top bar on every page.

| Page | What it does |
| --- | --- |
| Home | Your deck with its forecast against your next table, the way into a game, the next session, what needs doing, and your real record |
| Deck > Builder | Pool browser (filters by colour, type, role, mana value), deck as card stacks or a list, card inspector, auto-build, basic-land controls, suggestions |
| Lab > Playtest & optimise | Starts by itself when you choose a commander or auto-build: playtests what each card in the deck is worth, the best additions from your pool, one land more or fewer and the other colour sets, then shows - separately from your deck - the best combination of swaps the games support, with an "Apply" button (undoable) |
| Play | Play your deck by hand against three simulated league opponents, with the same rules engine: you tap your own mana (or press Auto-tap), choose targets, attacks and blocks, and the bot's suggestion is always shown. Right-click a card to fix the game state by hand. "Report bug" saves the log, the full game state and every answer to `data/bug_reports/`, so the game can be replayed to that moment (`cargo run --release --example replay_bug -- data <report>`) |
| Deck > Packs & synergy | How your deck's cards work together, read from their text: which ones reward what and which supply it, board wipes that would hit your own creatures, and themes you're a few cards short of. Packs are groups of cards that won more games in tests, with the measured gain, what you own and what to take out; a pack without a confirmed gain is never suggested. |
| Lab > Opening hands | Your league's opening draw: ten cards, any number to the bottom, back up to seven, once. Practise on hands dealt from your deck, or tap in the ten cards you really drew: the simulator plays the most promising choices, and yours, out against your next table and shows which wins most, with the win chance of each. Also land odds over 20,000 hands. With the standard mulligan chosen on League > Season & table, this page asks keep or mulligan instead (London, the first one free) |
| Deck > Commanders | Every legendary creature you own, ranked 0-100 by the deck your pool gives it (eight weighted parts you can adjust, including simulated 4-player games and EDHREC), with a preview of the ranking once singleton starts; one-click build, Prismatic Piper option |
| League > Draft helper | Type a pack's cards and get them ranked for your deck - or, with no commander yet, for your top-ranked commanders' decks (fit, upgrade over the weakest card, VP value, raw strength); "I took it" adds to your pool |
| League > Picks & trades | The best cards to get this round (trade pool, Shop, Skill Tree) and the spares to trade in for them: how many win-rate points each gains, the deck card it replaces, and the best way to spend a number of VP within the league's rules (10 VP minimum, rarity floor, one Shop item). A button plays the leading cards in your deck. Also VP prices and the odds of helpful cards in packs still to come |
| Deck > Stats & mana | Mana curve vs. targets, colour sources, roles, weakest cards |
| League > Game night | For a real league game at the table, made for a phone: life for 3 to 5 players, commander damage from each commander, poison, turns, quick notes and an undo; every change is saved, so a locked phone or a reload picks the game up again. Saving the result adds it to the real-games log with the seats, the winner, the turn and the list you played |
| League > Season & table | The Season 2 schedule; picking a session sets deck size (60 through Session 5, 75 from Session 6) and singleton; the simulated opponents' decks and season logs, with pinning of their real commanders |
| Pool | Import from Mana Mixer, add/remove cards you own, copy your pool for Mana Mixer |

Card images (full art, high resolution) come from [Scryfall](https://scryfall.com). Each one is downloaded the first
time it's needed and saved in the `images` folder next to the program (`Card Name (MSH 123).jpg`); after that it is
always read from disk. Grids use smooth reduced-size copies, the full-resolution image loads when you rest the mouse on
a card (hover zoom) or inspect it, and only a few images are sent to the graphics card per frame so scrolling stays
smooth. If an image can't be fetched, the app draws a stand-in card face.

## Online data (downloaded once, re-pulled only on request)

| Source | Used for | When it's downloaded |
| --- | --- | --- |
| [Playgroup.gg](https://playgroup.gg) | Commander win rates in recorded multiplayer games | Once, on first start; then only via Settings > "Update ratings now" (one gentle request at a time, stops early if the site doesn't answer) |
| [EDHREC](https://edhrec.com) | Each card's EDHREC rank (read from Scryfall, which publishes it, 75 cards per request) and, for each commander you own, the cards EDHREC players run with it | Only via "Update ratings now" (one request per commander, a second apart; commanders without a page aren't asked again until the next update). If EDHREC's shield refuses the JSON address, the app retries once with a plain user agent, then reads the same data from the commander's edhrec.com page, and follows EDHREC's renamed-page redirects |
| [Scryfall Tagger](https://scryfall.com/docs/tagger-tags) | Community tags for what cards do (removal, ramp, sacrifice outlet...) | Only via "Update ratings now": the tag list page, then one search per useful tag, limited to the league sets |
| [Scryfall](https://scryfall.com) | Card images; new league cards | Each image once, then read from `images/`; cards only via "Update card database" |

Everything downloaded is saved in `data/` (`commander_stats.json`, `edhrec.json`,
`scryfall_tags.json`), so the app never asks the sites for the same data twice unless you press a button.

## Command line and research tools

Command-line examples (`cargo run --release --bin msh-cli`): `commanders`, `auto madame hydra`, `lab` / `lab thorough` (then `lab apply`), `season 6`, `draft red hulk; web up; truck toss`,
`trade 10 rare`, `export mixer`, `import pool.txt`, `ratings`, `update-cards`, `why red hulk`, `upgrades`,
`publicpool pool.txt`, `roster`, `opponents`, `opponent 3 commander Gandalf, Wandering Wizard`, `help`.
`cargo run --release --example testbed_timing -- data` times building the simulated opponents (fresh and cached) and
prints one opponent's season log. `cargo run --release --example rank_timing -- data` times the ranking's parts;
`cargo run --release --example weight_audit -- data` measures each ranking part's spread, noise and overlap on your pool;
`card_calibration` (`list`, `score`, `measure`, `colors`, `rank`) measures what each pool card is worth in paired
simulated games against a vanilla creature of its mana value, next to the builder's score, and checks the ranking
weights against an independent playtest;
`compare_builds -- data "Thanos, the Mad Titan" WBR WUBRG` playtests one commander in several colour sets (win rate,
mana sources, opening hands); `score_cards -- data "<commander>" "<card>"...` shows how cards score for that deck;
`review_cards -- data <list.txt>` prints each card's rules text beside the app's reading, for checking misreads;
`probe_cards -- data <list.txt>` fires every ability of each card on a standard three-player board in the real
simulator and lists exactly what changed (who lost what, counters, tokens, life, cards), which is the quickest way to
see whether a card plays the way its text says. Add `COMPARE_GAMES=4800` before `compare_builds` for closer calls.

## Files

| File | What it is |
| --- | --- |
| `data/cards.json` | Card database (cost, type, rules text, P/T, rarity, colour identity). |
| `data/collection.txt` | The cards you own, one `count name` per line (the shipped pool until you import yours). Edit by hand or with `own` / `unown`. |
| `data/commander_stats.json` | Saved Playgroup.gg data. |
| `data/edhrec.json`, `data/scryfall_tags.json` | Saved EDHREC ranks and commander pages, and Scryfall Tagger tags. `data/edhrec_log.txt` lists every EDHREC request of the last update and how it went. |
| `data/theme_packs.tsv` | The measured card packs (built into the program), one row per pack, size, commander and table. `src/theme_packs.rs` reads it and its tests refuse rows that claim more than was measured. |
| `data/public_pool.txt` | The league's Public Pool, pasted from Mana Mixer (Picks & trades page or `publicpool <file>`). |
| `data/rules.json` | Format rules, created when you change one with `rules <key> <value>`. |
| `data/opponents.json` | What you know about other players (real commanders, decklists), set with `opponent`. |
| `data/gauntlet_cache.json` | The simulated opponents' seasons, cached (safe to delete; `opponents refresh`). |
| `decks/*.txt` | Saved decks (`decks/_current.txt` is the auto-saved working deck). |

## Format rules (defaults - change with `rules`)

| Rule | Default |
| --- | --- |
| `deck_size` | 75 from Session 6 (60 through Session 5) |
| `commander_counts_toward_size` | true (the commander is one of the 75) |
| `singleton` | true from Session 6 (basic lands excepted) |
| `piper_free` | true (The Prismatic Piper needn't be in your pool) |
| `max_copies` | 0 = only limited by what you own |
| `unlimited_basics` | true |
| `enforce_color_identity` | true |
| `enforce_collection` | true |
| `starting_life` | 30 |

## Card data accuracy

Every card's rules text, cost, type and power/toughness is checked against the
[Forge](https://github.com/Card-Forge/forge) card database, with collector numbers and rarities from its set lists.
After adding new cards to `data/cards.json`, re-check them with:

```bash
python3 tools/verify_with_forge.py           # show differences
python3 tools/verify_with_forge.py --write   # apply them
python3 tools/verify_with_forge.py --import-set HOB --write   # add a whole league set
```

A `?` after a card name in the app means its text hasn't been verified (for example, a card typed in by hand with
`newcard`).

## How the advice works

* **Card reading** (`src/abilities.rs`): every card's rules text is read into structured abilities following the
  Comprehensive Rules' ability types - keywords (702), static (604), triggered "when/whenever/at" with intervening
  "if" clauses (603), activated "[cost]: [effect]" (602), loyalty abilities, Saga chapters, modal "choose" spells, and
  the league sets' mechanics: Power-up (702.193 - once, cheaper the turn it enters), Teamwork (702.194), Plans,
  Storied (702.195), Recruit, Amass, Empower Jace, prepared (722) and Adventures. Each ability records when it
  happens, what it does and what it can hit, so removal is graded by what it actually answers (unconditional exile >
  conditional > damage-based > fight > lockdown > bounce; "for each opponent" removal counts extra), board wipes are
  told apart from single-target spells, once-only and sacrifice abilities aren't counted as repeatable, and tokens
  given to an opponent (Beast Within) aren't counted as yours. Every rules line in the card database (2,329 lines) is
  read; one-off rule changes ("can't be countered", replacement effects with "instead") are named rather than skipped.
  The card inspector's "How the app reads this card" (and `show <card>`) shows the reading and marks anything it
  couldn't read with "?". `cargo run --release --example parse_report -- data` reports coverage (`--card "Name"`,
  `--removal`, `--roles`, `--synergy "Commander"` for details).

* **Card strength** starts every card as average, nudged a little by rarity (mythic +0.5 over common). 17Lands draft
  win rates were used here before; they come from 2-player 40-card draft games, so they've been dropped (and any
  saved copy is deleted). Roles from the card reading (graded removal, card draw, board wipes, "each opponent"
  effects that are better with 4 players, repeatable engines...), curve fit and synergy are added on top.
* **Creatures** are rated on body, keywords and abilities on one scale (`src/value.rs`; 1 point is about 1 power).
  Keywords count for more when the creature can use them (flying on a 4-power creature), and abilities that matter in
  4-player games (removal, card draw, repeating engines, effects on every opponent) count for more than ones that
  don't. Mana abilities count as ramp, and returning only itself from the graveyard as resilience. The score weighs
  the body twice and abilities other than removal half, plus a little for value for the cost: simulated games
  measure big bodies (Thor Odinson, Kree Sentinel) well above cheap creatures whose worth is a rider (see
  `card_calibration` below). Abilities count only as far as the deck can use them: "if he's equipped" and "sacrifice
  an Equipment" against the deck's Equipment (about 6 wanted), "other Villains you control get +2/+1" against its
  Villains (about 12). The card's "why" shows e.g. "156% of fair value for 3 mana (2/3 body, 2 damage to any
  target)"; `cargo run --release --example creature_values -- data --pool` lists your creatures this way.
* **Token spells** count their creature tokens' bodies (half what the same bodies score on a creature card), and
  only cards that *care* about Heroes, Villains or Robots ("other Villains", "if you control a Villain") get the
  tribal bonus - making a Villain token isn't caring about Villains.
* **EDHREC** adds two things. A card's EDHREC rank, compared with the rest of its set, moves it up to ±0.4 - less
  for new sets, which haven't been in many decks yet (half weight 90 days after release). And when its commander has
  an EDHREC page, cards real players run with that commander get up to +1.5 (from inclusion rate and synergy),
  trusted more the more decks the page is built on (half at 200 decks). The card inspector shows both.
* **Scryfall Tagger tags** are a second opinion next to the card reading: a tag adds a role the reading missed
  (a "removal" tag on a card the reader sees as bounce stays bounce), and tags like "sacrifice-outlet" or "self-mill"
  count a card as an enabler for a commander that needs one.
* **Synergy** pairs what a commander rewards with what a card provides, about 25 mechanics read from both cards:
  tokens, +1/+1 counters, deaths and sacrifice, graveyard, instants/sorceries, artifacts, Equipment, Vehicles, Plans,
  landfall, life gain, drawing a second card, discard, attacking, enters-the-battlefield, Storied, planeswalkers/Jace,
  Teamwork, noncombat damage, big creatures, mana for expensive abilities, Enrage and Armies - plus the creature types
  the commander cares about. The same check runs against the rest of the deck being built: a card scores higher when
  it feeds payoffs already in the deck, when the deck's cards feed its own payoff, or when other cards in the deck
  care about its creature type.
* **Deck plans**: each commander's cost, body and rules text decide what kind of deck it wants - aggro (cheap
  attackers, combat triggers: lower curve, 18-24 creatures), midrange, big mana (expensive payoffs: higher curve, fewer
  small creatures) or spells (instant/sorcery payoffs: 9-14 creatures, more removal and draw). Auto-build, the
  Stats page's curve targets and the ranking all use that plan.
* **Commander ranking** auto-builds a full deck for each commander (and each mono-colour commander with The Prismatic
  Piper in its two best extra colours) and grades it on eight parts - Cards, Curve, Creatures, Interaction, Mana,
  Commander (Playgroup.gg win rate, abilities, cost), Playtest and EDHREC (how much of the deck is what EDHREC
  players run with that commander; middle when there's no page or one built on under 20 decks). Parts are put on one
  scale (how far above or below your middle option, using the median so one freak option can't distort the rest), the
  sliders set how much each part counts, and the total runs 0-100 with 50 = your middle option.
  The default weights come from measuring each part on a real 64-option pool (`weight_audit`):

  | Part | Weight | Why |
  | --- | --- | --- |
  | Cards | 1.0 | Broadest, most data-backed measure |
  | Curve | 0.25 | Follows Cards closely (rank correlation 0.82) - a deep pool fills the curve too - and the playtest already plays the curve out |
  | Creatures | 0.5 | Mostly a penalty for too few creatures (8 distinct values across 64 options) |
  | Interaction | 0.6 | Also follows Cards (0.81) |
  | Mana | 0.2 | Opening-hand checks; the full game simulator pays coloured mana exactly and disagrees with it (-0.62; -0.31 against an independent playtest), finding three-colour decks win more than this part says |
  | Commander | 0.8 | Independent, but partly heuristics and small samples |
  | Playtest | 3.0 | The only part that plays full 4-player games against league-like decks (noise ±0.017 at 600 games, reliability 0.97) |
  | EDHREC | 0.4 | Real decks, but 100-card constructed with every card available, and thin for new sets |

  Checked against an independent playtest of every option's deck (opponents from other simulated pools, 3,000
  games each, 58 options; `card_calibration rank`), the total's rank correlation with it rose from 0.59 (playtest
  1.5, mana 0.6, curve 0.5) to 0.78 with these weights.
  Playgroup.gg win rates count for less than before (half trust at 300 games, at most ±0.6), and EDHREC's commander
  popularity isn't used (it tracks fans of the character more than strength in a league pool). Settings still on an
  earlier version's defaults move to these automatically; weights you changed are kept. A commander's ability only counts as much as its
  deck can feed it: each mechanic it depends on (Equipment, token makers, instants and sorceries, Villains...) is
  counted in its built deck against how many it wants, and abilities that do little without them ("if he's
  equipped", "whenever a token enters") are scaled down - the "Why?" notes say e.g. "needs Equipment: 1 in this deck
  (wants ~6) - ability rarely works". The same check marks other payoff cards in a deck as weak when their enablers
  are missing, and in the playtest "if equipped" abilities only work when Equipment is attached. Before Session 6 the same ranking is also run
  under singleton rules as a preview. `why <commander>` in the command line shows the breakdown.
* **Playtest** (`src/playtest/`) plays each deck in 600 full 4-player Commander games against the other seven
  players' decks from two independent simulations of their season so far (see **Simulated opponents** below), so
  one lucky or unlucky draw of the other players' packs can't swing it. Every deck faces the same opponents and
  shuffles.
  - **The game:** library, hand, graveyard, exile and command zone; colour-exact mana from each land and rock;
    commander tax and 21 commander damage; 40 life; The Prismatic Piper as a second commander; attackable
    planeswalkers; Sagas, Plans (and taking over an opponent's turn), Equipment, Auras, Vehicles; hand size 7;
    the league's opening draw (ten cards, any number to the bottom, back up to seven), or the London mulligan
    with a free first one if you choose it in the settings.
  - **The cards:** every effect the card reader understands is played - 1,888 of the 2,106 effects in the database
    exactly, 206 approximated (copies, free spells, doublers, unusual counters...) and 12 with no effect in a
    simplified game (naming a card, redirecting a spell...). Every trigger fires, every keyword works (flash, ward,
    protection, toxic, cycling, crew, convoke, extort, flashback, kicker...) and the league mechanics work: Power-up,
    Teamwork, Storied, Recruit, Amass, Empower Jace, prepared, Adventures. Conditions ("if you attacked this turn",
    "as long as you have an enduring story") are checked in the game; the 44 it can't check are decided by chance.
    `cargo run --release --example sim_coverage -- data` lists how every effect, trigger, keyword and rule is played.
  - **The AI** plays each seat like an above-average player: it works out who the biggest threat is (and remembers who
    attacked it), plans its whole turn's mana, holds up counters and instant-speed answers when that's worth more than
    tapping out, counters by threat, aims removal at the most dangerous thing on the table, wipes the board when it's
    behind, attacks as a group after predicting the defenders' blocks (keeping enough back to survive the crack-back,
    going for lethal when it's there, hitting planeswalkers), blocks for value (kill-and-survive, good trades, double
    blocks, chump only against lethal, wary of open mana), and uses combat tricks, Fogs, flash blockers and protection
    in response to removal. It also equips, crews, picks loyalty abilities, cycles dead cards and chooses well for
    scry, discard, sacrifice and tutors. Its rules are kept or dropped only by paired win rate (one seat changed,
    then every seat changed): among those adopted, a commander with a power-up waits for its power-up mana, draws
    first early, saves the power-up for a real effect and trades freely once it is spent; board wipes weigh the
    caster's own losses four times; two-land hands are kept only with a mana rock and an early play; small attacks
    are held back in the middle rounds. About 45 other candidate rules were measured and dropped; each is recorded
    with its numbers in `pub mod exp` (`src/playtest/ai.rs`).
  - **Audits:** every card's play was compared with its printed text and official rulings in two rounds (about 210
    fixes), the bots' card ratings were scanned for values that ignore X or the board
    (`research/audit/bot_valuation_scan.txt`), and 40 logged games per deck were read card by card
    (`research/audit/bot_play_audit.md`).
  - **Checks:** an all-basic-lands deck wins under 2%; a deck against copies of itself lands near 25%; a deck with half
    its spells swapped for lands wins clearly less. One game takes about 2.5 ms; a full ranking with the singleton
    preview takes under a minute on 4 cores. `sim_bench`, `sim_log` (one game, move by move) and `sim_decks` are in
    `examples/`.
* **Card values from playtests** (`data/sim_card_values_default.tsv`, `src/playtest/simvalues.rs`): each card's
  worth in win-rate points, measured by swapping it into decks against the league table and a field of tuned
  league-style decks (`data/peer_field.txt`). The values carry the simulator version (`SIM_VERSION`) they were measured
  with. When the simulator changes, a card keeps its newest older measurement until it is measured again; the app
  and the tools' output say when such stale values are in use (`MSH_STRICT_VALUES=1` counts current ones only, for
  research that must not mix simulator versions). Auto-build trusts a measured value as far as it
  is precise. The research behind the current numbers, and what is left, is in `research/` (start with
  `research/STATE.md`).
* **Playtest lab** (`src/lab.rs`, Lab page, `lab` in the command line). Auto-build picks cards by their
  score, and a score can be wrong: a card can look strong and still lose games (and fitting it in costs the cards it
  pushes out). The lab checks the deck by playing it instead. It never changes your deck by itself; its suggestion is
  shown separately and applied only when you press "Apply best combination" (`lab apply`; Undo takes it back).
  - **Paired playtests** (`src/playtest/lab.rs`): every game has its own seed, which fixes the opponents, your seat
    and every shuffle. A changed deck keeps the library's layout and only changes which card one library slot is, so it
    plays exactly the same games as your deck until the swapped card turns up. Comparing the two game by game ("did
    the change win a game the deck lost, or lose one it won?") cancels most of the luck that separate win rates
    carry: the same accuracy needs several times fewer games. Results are the same on any number of CPU cores.
  - **What each card is worth:** each nonland card is replaced by the best card left on your bench (by score), and
    the win rate lost is the card's worth. When the best bench card is strong, swapping almost anything for it helps,
    so "dead weight" marks the cards whose swap helped clearly more (two standard errors) than the deck's typical card.
  - **Additions:** bench cards, each tried in place of the cards measured least valuable: mostly the best-scoring
    ones, plus the biggest creatures (body and keywords) the builder ranks lower and the best cards in a colour the
    deck doesn't cast yet but its lands already make (3+ sources); and one land more (the weakest spell becomes a
    basic) or fewer (a basic becomes the best bench card).
  - **Best combination:** the swaps that measured well are combined, biggest first (each card cut or added only as
    often as you have it). The combination is then **confirmed on fresh games** - different seeds, several times as
    many - and each swap is checked by playing the combination without it; swaps that don't hold up are dropped (and
    what's left is measured again on new games). Choosing the best of many noisy measurements picks lucky ones (the
    winner's curse); measuring the winner again on games that didn't choose it gives an honest number. The
    combination is reported only if its confirmed gain is more than two standard errors; otherwise the lab says no
    change beats the current build.
  - **Colour sets:** for commanders with a choice of colours (Thanos: WBR, WUBR, WBRG, WUBRG), the deck is rebuilt in
    each and played against the same opponents and seats ("Use this build" switches to one). Auto-build itself plays
    at most the commander's cost colours (two at least) - or, when the commander's own abilities cost more colours
    (Thanos's power-up costs all five), up to its whole identity, each extra colour picked only if the pool's best
    cards gain more than 0.1 average score from it.
  - **Reading the numbers:** win-rate points (+2.0 = wins 2% more of its games; 25% is even in a 4-player game) ±
    one standard error. Within about ±2 standard errors is noise; green and red mark changes clearly better or worse.
    Card worths and additions are screening numbers (fewer games); the best combination's numbers are confirmed ones.
  - **Effort:** *quick* (800 games per card, 600 per addition, 3,000 to confirm, 2,000 per colour set) or *thorough*
    (3,000 / 2,400 / 10,000 / 6,000, more additions and cut candidates). Each has a time budget, in games this
    machine's cores play in a fixed time (about 65 deck-games per core per second at 75 cards): quick 3 minutes,
    the optimiser's refine 10, thorough 20. When the full effort would not fit, the stages play fewer games (never
    below 400 per card, 600 per addition, 2,000 to confirm), the swap search stops after the rounds that fit and
    says so, and the final check keeps its share. Run it again to keep searching from the result.
    On fresh games the 10-minute refine gives up about 1 win-rate point against an unlimited one (King T'Challa:
    +3.7 instead of +4.6 over the start deck, 39 minutes unlimited); thorough's 20 minutes recovers it. The budget
    counts games, not seconds, so busy or slower cores take longer, and the same seed gives the same deck only on
    the same number of cores.
    The app runs a thorough lab in the background when you choose a commander (the Lab page can switch this
    to quick or off) and stops it if you change commander.
* **Pack odds** use Play Booster contents: 7 commons, 3 uncommons, a rare or mythic (mythic about 1 in 7),
  plus a wildcard and a foil of any rarity at typical published rates. "Your table" means the card is opened at your
  4-player draft table (so it's in your face-up draft) - you plus 3 of the other 7 players, any seating equally likely;
  "league" means any of the 8 players opens it. Who opens Marvel or Hobbit packs comes from **League starter packs**
  (League > Season & table, or `roster` in the command line), set by default to the Season 2 mix: you and one other player
  all Marvel, one player 3 Marvel / 6 Hobbit at kickoff, five all Hobbit. That's why Hobbit cards can show up as
  upgrades for a Marvel player: they can be drafted from a table-mate's pack. The same mix shapes the simulated
  opponents in playtests (one deck per other player, from their own packs).
* **Simulated opponents** (`src/season.rs`, `src/opponents.rs`) keep up with the league instead of staying on their
  kickoff packs. The other seven players' season is played out together, session by session, up to the session
  you're building for:
  - **Packs** on the schedule (kickoff, Reality Fracture, Nauctis once it's in the database). Sessions 2-4 are
    **table drafts**: everyone (you as an extra seat) is seated at random in pods of four, opens their weekly pack
    and picks in turn, each player taking the top of the Draft Helper's ranking for their current deck.
  - **A rebuild after every session**: a player keeps their commander unless another one's pool quality is 15%
    better, swaps new cards in for their weakest ones while it's an upgrade, and rebuilds from scratch for a new
    commander, or the 75-card singleton decks (from Session 6).
  - **A trading round every session** against one shared simulated Public Pool, which starts as the Foundations
    starter kit (one of each card) and grows with everyone's trade-ins. Players take turns claiming (who goes first
    rotates each session), up to 3 claims each, best upgrade for their deck first (it must beat their weakest card);
    each claim costs 2x its VP, a rare needs a rare and a mythic a mythic or two rares traded in that same round, one
    copy per card, and claimed cards leave the pool. Spare cards are traded in cheapest-loss first (the Trades tab's
    planner), always at least 10 VP; unspent VP is banked, and the next Skill Tree staple (5, 7, 9... VP) is bought
    when it beats the deck's weakest card. Traded-in cards join the pool after the round.
  - **This session's claims use your real Public Pool** when you've imported it (Picks & trades page or `publicpool`).
  - The `opponents` command (or **League > Season & table > Simulated opponents**) lists each opponent's deck and a
    session-by-session log: packs and notable openings, draft picks, cards in and cut, trade-ins, claims, staples, VP.
  - **Pin what you know**: `opponent <player> commander <card>` (player by name or number from `roster`) makes the
    simulation build that player around their real commander from the kickoff on; `opponent <player> deck <file>`
    uses their real decklist as-is (its commander is simulated too); `opponent <player> clear` goes back to the
    simulation. In the app, type the commander under the player and press Pin. Pins are kept in `data/opponents.json`.
  - Simulating takes a moment the first time on 4 cores (about 1 s for Session 2's two opponent sets, 4-7 s mid-season,
    12 s for the finale), then the decks come from `data/gauntlet_cache.json` in about 50 ms. The cache is keyed by
    everything the result depends on (session and rules, seed, roster, pins, the imported Public Pool, the card
    data), so it rebuilds by itself when any of them change; `opponents refresh` (or "Simulate again") forces it.
    Everything is deterministic for a seed, and nothing goes online.
* **Lands**: the league's 25-27 at 60 cards (scaled for 75): its goal of 26, 25 for cheap curves (never more than 26
  for a high curve: the lab measured a 27th land at no gain); basics are split by coloured pips.
* **Simulation** shuffles the deck thousands of times to estimate opening-hand land counts, land drops by turn, and the
  odds of casting your commander on curve.

## Development

```bash
cargo test --release
```

`data/probe_snapshot.txt` pins what the simulator does with every card in the database (the `probe_cards` output).
If a change makes any card play differently, the `probe_snapshot` test fails and shows each card's old and new
behaviour. Check every listed card against its rules text, then accept the changes with
`UPDATE_PROBE_SNAPSHOT=1 cargo test --release probe_snapshot`.

Card-reading accuracy is measured with blind audits: a random 200 league cards are probed and every result is
compared with the card's rules text. October 2026: 48.5% of cards had some misplay and 10.5% a serious one; after
three rounds of fixes, 4.5% and 1%.
