//! Every nonland card's mechanics from the rules-text reader (`analysis::card_mechanics`):
//! one row per card and mechanic it pays off or feeds, for nominating card groups
//! (research/ROADMAP.md, "Cards that gain value together").
//!
//! `cargo run --release --example card_mechanics -- <data dir> > mechanics.tsv`
use msh_deckbuilder::db::CardDb;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("data dir"));
    let db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    println!("card\tmechanic\tpayoff\tfeeds");
    for c in db.cards.iter().filter(|c| !c.is_land()) {
        for (m, p, f) in msh_deckbuilder::analysis::card_mechanics(c) {
            println!("{}\t{}\t{:.2}\t{:.2}", c.name, m, p, f);
        }
    }
}
