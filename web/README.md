# The web version

The same egui app, compiled to WebAssembly and served as a static page (GitHub Pages,
`.github/workflows/pages.yml`). It installs on a phone's home screen ("Add to Home Screen"
on iPhone, "Install app" on Android) through `manifest.webmanifest`.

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
- Threads (`src/par.rs`): none yet. Background jobs run at once on the page's thread, so
  long ones (commander ranking, Playtest Lab) pause the page; the ranking plays 100 games
  per option instead of 600. Moving them to web workers is the next step.
- Network (`src/net.rs`): off. Card images show drawn stand-ins; rating updates are
  desktop-only.
- Time: `web-time` (the browser clock) instead of `std::time`.
- Dropped files can't be read yet; paste a list instead.
- Playing a game by hand (Play tab) is desktop-only: its engine waits on a second thread
  for your moves.

`research/tools/wasm_games.sh` (CI job `wasm`) proves the engine compiled to wasm plays the
same games as the native build.
