//! Why auto-build leaves a card out: builds the commander's deck from the data folder's
//! pool and prints the best cards left out and the weakest cards in, with their scores.
//!
//! `cargo run --release --example build_why -- <data dir> "<commander>"`
use msh_deckbuilder::db::{CardDb, Collection};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let cmd = db.get(&a[1]).expect("commander").clone();
    let (deck, short, arch) =
        msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None);
    println!("archetype: {:?}, short {short}", arch.map(|x| x.name));
    let colors = deck.identity(&db);
    println!("best left out:");
    for s in msh_deckbuilder::analysis::suggestions_within(&deck, &db, &coll, &rules, colors)
        .into_iter()
        .take(10)
    {
        println!("  {:6.2}  {}", s.score, s.card.name);
    }
    println!("weakest in:");
    for s in msh_deckbuilder::analysis::weakest(&deck, &db, &rules)
        .into_iter()
        .take(10)
    {
        println!(
            "  {:6.2}  {}  keep={}",
            s.score,
            s.card.name,
            rules.keeps(&s.card.name)
        );
    }
}
