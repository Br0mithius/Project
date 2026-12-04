//! League-rule check of deck files (size, land cap, singleton, colour identity...), the
//! collection not enforced: `Deck::validate` on each file given.
//!
//! `cargo run --release --example deck_check -- <data dir> <deck file>...`
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    rules.enforce_collection = false;
    let coll = Collection::new(dir.join("none.txt"), Default::default());
    for f in &a[1..] {
        let deck = Deck::load(std::path::Path::new(f), &db).expect("deck");
        let problems = deck.validate(&db, &coll, &rules);
        let name = std::path::Path::new(f)
            .file_stem()
            .unwrap()
            .to_string_lossy();
        if problems.is_empty() {
            println!("{}: ok", name);
        }
        for p in problems {
            println!("{}: {:?} {}", name, p.severity, p.message);
        }
    }
}
