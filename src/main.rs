//! Commander League Deck Optimizer - windowed app.
// No console window behind the app on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = msh_deckbuilder::paths::data_dir(&args);
    if let Err(e) = msh_deckbuilder::gui::run(dir) {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

/// The web build (trunk serves it with web/index.html): the app starts in the page.
#[cfg(target_arch = "wasm32")]
fn main() {
    // Only the page starts the app; the worker pool's threads load the same module.
    if web_sys::window().is_some() {
        msh_deckbuilder::gui::start_web();
    }
}
