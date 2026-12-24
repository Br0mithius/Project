//! How long the browser's Play tab blocks after each answer: it plays the whole game again
//! up to the next question (`human::WebGame`), so the wait grows with the game, and tougher
//! opponents (`PlayOptions::tougher_bots`) add their look-ahead. Prints the spread of waits
//! by options, all answers left to the bot.
//!
//! `cargo run --release --example web_answer_time -- <data dir> <games> <deck> <deck> <deck> <deck>`
//! (Native time on one core: a phone's browser takes several times longer.)
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::human::{PlayOptions, Setup, web_waits};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u64 = a[1].parse().expect("games");
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let decks: Vec<(String, String)> = a[2..6]
        .iter()
        .map(|f| (f.clone(), std::fs::read_to_string(f).expect("deck file")))
        .collect();
    for tougher_bots in [false, true] {
        let mut all: Vec<f64> = Vec::new();
        let mut late: Vec<f64> = Vec::new();
        for g in 0..games {
            let setup = Setup {
                seed: 5000 + g,
                seat: 0,
                opts: PlayOptions {
                    tougher_bots,
                    ..Default::default()
                },
                rules: rules.clone(),
                decks: decks.clone(),
                looked: Default::default(),
            };
            let w = web_waits(&setup, &db);
            late.extend(&w[w.len() * 3 / 4..]);
            all.extend(w);
        }
        for (name, v) in [("all answers", &mut all), ("last quarter", &mut late)] {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let at = |q: f64| v[((v.len() - 1) as f64 * q) as usize] * 1000.0;
            println!(
                "tougher {tougher_bots:5} {name:13} n {:5}  median {:6.1} ms  90% {:6.1}  99% {:6.1}  max {:6.1}",
                v.len(),
                at(0.5),
                at(0.9),
                at(0.99),
                at(1.0)
            );
        }
    }
}
