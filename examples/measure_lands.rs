//! Measures every nonbasic land a deck plays and every owned nonbasic land in its colour
//! identity that it doesn't (`simvalues::measure_lands`): win-rate points over the deck's
//! most common basic, on paired games against the real table (30%) and the peer field (70%).
//! Rows are added to `<out dir>/sim_card_values.tsv` under `<label>`.
//!
//! `cargo run --release --example measure_lands -- <data dir> <deck file> <games> <out dir> <label>`
use msh_deckbuilder::card::Card;
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::simvalues::{SimValues, measure_lands};
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u32 = a[2].parse().expect("games");
    let out = std::path::PathBuf::from(&a[3]);
    let label = &a[4];
    std::fs::create_dir_all(&out).unwrap();
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let id = deck.identity(&db);
    let outside: Vec<Card> = coll
        .counts
        .keys()
        .filter_map(|n| db.get(n))
        .filter(|c| {
            c.is_land()
                && !c.is_basic()
                && deck.count_of(&c.name) == 0
                && id.is_none_or(|i| c.identity().is_subset_of(i))
        })
        .cloned()
        .collect();
    let refs: Vec<&Card> = outside.iter().collect();
    eprintln!("{} outside lands", refs.len());
    let prepared = Prepared::new(&deck, &db);
    let peer = msh_deckbuilder::table::peer_field(&db, &rules);
    let table = msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db);
    let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let mut ms = measure_lands(
        label,
        &prepared,
        &refs,
        &peer,
        &rules,
        games,
        0x1A2D_5EED,
        &done,
        &cancel,
    );
    if !table.is_empty() {
        let t = measure_lands(
            label,
            &prepared,
            &refs,
            &table,
            &rules,
            games,
            0x1A2D_7AB1,
            &done,
            &cancel,
        );
        let w = msh_deckbuilder::optimize::DEFAULT_TABLE_WEIGHT;
        for m in ms.iter_mut() {
            if let Some(x) = t.iter().find(|x| x.card == m.card) {
                m.value = w * x.value + (1.0 - w) * m.value;
                m.se = ((w * x.se).powi(2) + ((1.0 - w) * m.se).powi(2)).sqrt();
                m.games += x.games;
            }
        }
    }
    ms.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap());
    for m in &ms {
        let inside = deck.count_of(&m.card) > 0;
        println!(
            "{:+6.2} ± {:.2}  {}{}",
            m.value,
            m.se,
            m.card,
            if inside { "  (in the deck)" } else { "" }
        );
    }
    let mut v = SimValues::load_own(&out);
    v.add(ms);
    v.save(&out).expect("save");
}
