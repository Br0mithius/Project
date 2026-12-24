# The web version

The same egui app, compiled to WebAssembly and served as a static page (GitHub Pages,
`.github/workflows/pages.yml`). It installs on a phone's home screen ("Add to Home Screen"
on iPhone, "Install app" on Android) through `manifest.webmanifest`.

Size: about 14.2 MB of WebAssembly, 4.7 MB gzip-compressed over the wire (24 Dec 2026). It
is built with the `web` profile (release in one codegen unit) and `wasm-opt -Oz`; `-O3` and
wasm SIMD were measured too and played no more games a minute. The service worker
(`sw.js`) keeps the page and program files on the device after the first visit, so later
starts are instant and work offline; a new build replaces the old files on the next visit
while online.

Build locally (stable Rust):

```bash
rustup target add wasm32-unknown-unknown
cargo install trunk          # or download a release binary
cd web && trunk build --release   # page in target/web-dist
trunk serve --release             # or serve it at http://127.0.0.1:8080
```

How it differs from the desktop app (all of it behind `cfg(target_arch = "wasm32")`; the
native build is unchanged):

- Files (`src/vfs.rs`): in memory. The card database, the shipped pool, the league table
  and the card values are compiled in and installed each time the page opens; the small
  text files the user makes (pool, decks, rules, settings) are kept in the browser's
  localStorage. A file over 256 KB (for example a large set of your own Lab measurements),
  or any file once the browser's storage is full, lasts only until the page closes; the
  status bar says so when it happens.
- Threads: the page has none (`src/par.rs` runs a job at once). Long jobs run on a pool of
  web workers instead (`src/webjobs.rs`): each worker is its own copy of the program, gets
  its inputs as bincode and posts progress and the result back. The commander ranking is
  split over all workers (100 games per option instead of 600). A Playtest Lab phase is
  split too (`playtest::lab::farm`): every worker replays the playtests measured so far
  and plays its share of the next one's games; the page merges the shares and starts the
  next round. The report is the same as on one worker (a quick Lab on Thanos in headless
  Chromium with 4 workers: 424 s against 1,305 s on one). Card power and the synergy test
  are split the same way (reviewer's run on 4 workers: card power 501 s against 1,226 s on
  one, synergy 29 s against 124 s, identical results). Deep optimise (`race`) is split the same way; phones and low-memory devices run its small plan (120,000 deck-games, about a quarter of the full plan's), and the bar shows the time left. Measured in headless Chromium posing as a phone (4 workers) on the Dec 17 Thanos list: the small plan took about 8 min (native, 4 cores: 4 min). The report is exactly the desktop app's: the bots' threat weighting computes `exp` in f64 because the browser's f32 `expf` differed from the desktop's in the last bit. A phone pauses a page in the background, so the screen must stay on. For checks, browser storage `clo-deep-plan` = `games,check,confirm` runs a sized-down plan, and each worker logs a fingerprint of the job's inputs (`interact::inputs_digest`; `examples/deep_optimise.rs` prints the desktop's; the card one changes as cards' text caches fill). The optimiser (Optimise deck, thoroughly, and auto-build's refine) is split the same way since 13 Dec: each worker builds the whole-deck candidates once (`farm::cached`) instead of on every round,
  and the web budgets as a 4-core desktop (`lab::WEB_BUDGET_CORES`; before, the worker's job had no budget at all and quick took about an hour on one worker), so it gives the same deck as a 4-core desktop. Measured on Brom's Dec 17 Thanos list: quick took about 6.5 min in headless Chromium posing as a phone (4 workers; native 4 workers 203 s, desktop 201 s), so a phone likely takes 10-20 min; thorough (312,000 deck-games) took about 24 min, a phone likely 35-70 min; `examples/opt_farm.rs` times the split natively and checks the answer. Held-out gains: research/interaction/WEB_QUICK_PLAN.md. The forecast
  and the season run on one worker each. Workers load their cards again when a data file changes, and a split job keeps the files it began with: until 24 Dec a worker that had loaded its cards before the Scryfall tags arrived kept them, and a job whose workers then disagreed ended without a result. Up to 8 workers (4 on phones and
  low-memory devices). A stopped job's worker is shut down and replaced; a job that
  crashes says so in the status line.
- Speed: the same games as the desktop, in more time. On the same 4-core machine Chromium
  played about 23,000 league games a minute on 4 workers, the desktop build 27,000 to
  31,000. Two things keep it that close: `playtest::textfind` searches rules texts quickly
  without vector instructions, and `src/weballoc.rs` reuses small pieces of memory. A
  farmed round is cut into up to 4 slices per worker, so quick workers don't wait for slow
  ones (`farm::next_slices`), and a worker reads the opponents' decks once per job.
- Offline (`sw.js`): after one online visit the installed app works in airplane mode: the
  page and program files (service worker cache "clo-app"), the card database, card values
  and league data (compiled in), the pool, decks, settings and Scryfall tags (localStorage),
  and card images (cache "clo-images": the open deck's and then the pool's are downloaded in
  the background at start, at most 1,200 at start; images opened later are cached too, and
  the cache has no size limit or eviction of its own). A new build is stored only once its program files
  are all downloaded, and only then is the old build dropped, so an update cut off half way
  still leaves a working app; the user's data is never touched by an update. The page asks
  for persistent storage (`navigator.storage.persist`) so the browser doesn't clear it.
  If the browser can't draw the app (WebGL off), the page says so instead of staying blank.
- Network (`src/net.rs`): card images, which the page fetches from Scryfall and keeps in
  the browser (drawn stand-ins while offline), and Scryfall tags: "Update ratings now"
  downloads them on a worker (`webjobs::tags`), the only place a request may wait, with a
  synchronous request that Scryfall's API allows from other sites. EDHREC, Playgroup.gg and
  the card database download don't allow web pages and stay desktop-only.
- Time: `web-time` (the browser clock) instead of `std::time`.
- Dropped files can't be read yet; paste a list instead.
- Playing a game by hand (Play tab): the desktop engine waits on a second thread for your
  moves, which a page can't do. In the browser the game is replayed from its seed and
  every answer so far each time you answer (`playtest::human::WebGame`); a replay takes
  milliseconds and shows only what comes after your last answer.

`research/tools/wasm_games.sh` (CI job `wasm`) proves the engine compiled to wasm plays the
same games as the native build.
