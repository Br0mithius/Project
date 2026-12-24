//! Commander League Deck Optimizer: build a league commander deck from your league pool.
//! The windowed app (`msh-deckbuilder`) and the command-line app (`msh-cli`) share this library.

pub mod abilities;
pub mod analysis;
pub mod app;
pub mod archetypes;
pub mod card;
pub mod cohesion;
pub mod colorpacks;
pub mod db;
pub mod deck;
pub mod edhrec;
pub mod gamenight;
pub mod games;
pub mod gui;
pub mod interact;
pub mod lab;
pub mod league;
pub mod mana;
pub mod net;
pub mod opponents;
pub mod optimize;
pub mod packs;
pub mod par;
pub mod paths;
pub mod picks;
pub mod playtest;
pub mod race;
pub mod ranking;
pub mod ratings;
pub mod restate;
pub mod restrict;
pub mod rulebreaker;
pub mod season;
pub mod setdata;
pub mod sets;
pub mod synergy;
pub mod table;
pub mod tags;
pub mod theme_packs;
pub mod ui;
pub mod upgrades;
pub mod vfs;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub mod webjobs;
pub mod value;
#[cfg(any(target_arch = "wasm32", test))]
mod weballoc;

#[cfg(target_arch = "wasm32")]
#[global_allocator]
static ALLOC: weballoc::SmallLists = weballoc::SmallLists::new();

/// About 5% less work per simulated game than with the system's allocator.
#[cfg(not(target_arch = "wasm32"))]
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;
