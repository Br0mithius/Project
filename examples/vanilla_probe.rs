//! Values of named cards and of vanilla N/N creatures for {N} in one deck, on the same games
//! (`simvalues::measure`): how much the simulator pays for raw stats.
//! `cargo run --release --example vanilla_probe -- <data dir> <deck file> <games> [card]...`
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::{simvalues, Prepared};
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let deck = msh_deckbuilder::deck::Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let games: u32 = a[2].parse().expect("games");
    let prepared = Prepared::new(&deck, &db);
    let mut extra: Vec<msh_deckbuilder::card::Card> =
        a[3..].iter().map(|n| db.get(n).expect("card").clone()).collect();
    for mv in 2..=7 {
        extra.push(simvalues::vanilla(mv));
    }
    let refs: Vec<&msh_deckbuilder::card::Card> = extra.iter().collect();
    let table = msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db);
    let peer = msh_deckbuilder::table::peer_field(&db, &rules);
    let (d, c) = (AtomicUsize::new(0), AtomicBool::new(false));
    let w = msh_deckbuilder::optimize::DEFAULT_TABLE_WEIGHT;
    let gt = ((games as f32) * w).round() as u32;
    let t = simvalues::measure_opts("probe", &prepared, &refs, &table, &rules, gt, 7, &d, &c, &|_| false);
    let p = simvalues::measure_opts("probe", &prepared, &refs, &peer, &rules, games - gt, 8, &d, &c, &|_| false);
    for (x, y) in t.iter().zip(&p) {
        let v = w * x.value + (1.0 - w) * y.value;
        let se = ((w * x.se).powi(2) + ((1.0 - w) * y.se).powi(2)).sqrt();
        println!("{:<40} {:+.2} ± {:.2}  (table {:+.2}, peer {:+.2})", x.card, v, se, x.value, y.value);
    }
}
