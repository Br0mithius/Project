//! What the pick and trade helper (`picks`) estimates for a list of cards in a deck, for
//! checking the estimate against games (research/picks/README.md):
//! `cargo run --release --example pick_gains -- <data dir> <deck file> <card list>`
//! Prints tab-separated: card, gain, standard error, basis, card replaced.
//! With `--swaps`, each line of the list is `cut<TAB>add`, judged for exactly that swap:
//! cut, add, gain.
use msh_deckbuilder::{db::CardDb, deck::Deck, league, picks};
use std::path::PathBuf;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let swaps = args.iter().any(|a| a == "--swaps");
    args.retain(|a| a != "--swaps");
    let [dir, deck, list] = &args[..] else {
        eprintln!("usage: pick_gains <data dir> <deck file> <card list> [--swaps]");
        std::process::exit(2);
    };
    let dir = PathBuf::from(dir);
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let rules = league::app_rules(&dir, Some(6));
    let deck = Deck::load(&PathBuf::from(deck), &db).unwrap();
    let judge = picks::Judge::new(&deck, &db, &rules).expect("a deck with a commander");
    for line in std::fs::read_to_string(list).unwrap().lines().filter(|l| !l.trim().is_empty()) {
        if swaps {
            let (cut, add) = line.split_once('\t').expect("cut<TAB>add");
            let gain = judge.swap(cut, add).expect("cards in the database");
            println!("{cut}\t{add}\t{gain:.3}");
            continue;
        }
        let card = db.get(line).unwrap_or_else(|| panic!("no card {line}"));
        if let Some(p) = judge.pick(card, picks::Origin::Pool, 0, &Default::default()) {
            println!("{line}\t{:.3}\t{:.3}\t{:?}\t{}", p.gain, p.se, p.basis, p.cut);
        }
    }
}
