//! Runs the app's optimiser on a deck file, as the Optimise tab does, and prints its report:
//! `cargo run --release --example opt_run -- <data dir> <deck file> [refine|quick|thorough]`
//! (`refine`: auto-build's second stage - the value-nominated swaps, else the swap search;
//! `lab`: one round of the swap search with its full report).
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::lab::{Effort, Progress};
use msh_deckbuilder::optimize::Opponents;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let cmd = db
        .get(deck.commander.as_deref().expect("commander"))
        .unwrap()
        .clone();
    let opp = Opponents::standard(&dir, &db, &rules);
    let which = a.get(2).map(String::as_str).unwrap_or("refine");
    let p = Progress::new();
    let t = std::time::Instant::now();
    if which == "lab" {
        let gauntlet = opp.mixed();
        let r = msh_deckbuilder::lab::explore_with(
            &cmd,
            &deck,
            &db,
            &coll,
            &rules,
            Effort::REFINE,
            &gauntlet,
            &p,
        );
        println!("{}", r.map_or("(cancelled)".into(), |r| r.text()));
        eprintln!("{:.0} s", t.elapsed().as_secs_f32());
        return;
    }
    let rep = if which == "refine" {
        msh_deckbuilder::optimize::value_refine(&deck, &db, &coll, &rules, &opp, 6000, &p)
            .filter(|r| !r.steps.is_empty())
            .or_else(|| {
                eprintln!("(no value-nominated swap held: swap search)");
                msh_deckbuilder::optimize::optimize(
                    &cmd,
                    &deck,
                    &db,
                    &coll,
                    &rules,
                    &opp,
                    Effort::REFINE,
                    2,
                    &p,
                )
            })
    } else {
        let e = Effort::parse(which).expect("effort");
        let rounds = if e == Effort::THOROUGH { 4 } else { 2 };
        msh_deckbuilder::optimize::optimize(&cmd, &deck, &db, &coll, &rules, &opp, e, rounds, &p)
    };
    match rep {
        Some(r) => println!("{}", r.text()),
        None => println!("(no report)"),
    }
    eprintln!("{:.0} s", t.elapsed().as_secs_f32());
}
