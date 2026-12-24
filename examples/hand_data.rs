//! What an opening hand is worth: games in which every seat plays seven random cards, nobody
//! allowed to change them, one row a seat. `research/tools/hand_fit.py` fits a hand's worth to
//! them, which the bots choose by under the league's opening draw (`playtest::dig`).
//!
//! `cargo run --release --example hand_data -- <data dir> <games> <seed> <out> <deck file>...`
//! plays four different decks of the list a game (the peer field too, with `--peers`). Writes
//! `<out>.cards` (deck, card number, name and what a hand's worth is worked out from) and
//! `<out>.hands` (deck, seat, won, the seven card numbers).

use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::playtest::{Prepared, dig};
use msh_deckbuilder::{db, deck, league, table};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let (games, seed): (u64, u64) = (a[1].parse().expect("games"), a[2].parse().expect("seed"));
    let mut cards = db::CardDb::load(&dir.join("cards.json")).expect("cards.json");
    cards.attach_ratings(&dir);
    let rules = league::app_rules(&dir, None);
    let mut decks: Vec<(String, Prepared)> = a[4..]
        .iter()
        .filter(|f| !f.starts_with("--"))
        .map(|f| {
            let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"));
            let d = deck::Deck::from_text(f, &text, &cards);
            assert!(d.commander.is_some(), "{f}: no commander");
            (f.clone(), Prepared::new(&d, &cards))
        })
        .collect();
    if a.iter().any(|x| x == "--peers") {
        let field = table::peer_field(&cards, &rules);
        decks.extend(field.into_iter().enumerate().map(|(i, d)| (format!("peer {i}"), d)));
    }
    let mut out = std::io::BufWriter::new(std::fs::File::create(format!("{}.cards", a[3])).unwrap());
    for (k, (name, d)) in decks.iter().enumerate() {
        writeln!(out, "# {k}\t{name}").unwrap();
        for line in dig::describe(d) {
            writeln!(out, "{k}\t{line}").unwrap();
        }
    }
    drop(out);
    let next = AtomicU64::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let parts: Vec<String> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut text = String::new();
                    loop {
                        let g = next.fetch_add(1, Relaxed);
                        if g >= games {
                            return text;
                        }
                        let mut rng = Rng::new((seed << 32) ^ g.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                        let mut order: Vec<usize> = (0..decks.len()).collect();
                        rng.shuffle(&mut order);
                        let seats: Vec<&Prepared> = order[..4].iter().map(|&i| &decks[i].1).collect();
                        let (hands, won) = dig::random_hands(&seats, &rules, Rng::new(rng.next()));
                        for (p, h) in hands.iter().enumerate() {
                            text += &format!("{}\t{p}\t{}", order[p], (won == p) as u8);
                            for c in h {
                                text += &format!("\t{c}");
                            }
                            text.push('\n');
                        }
                    }
                })
            })
            .collect();
        work.into_iter().map(|w| w.join().unwrap()).collect()
    });
    std::fs::write(format!("{}.hands", a[3]), parts.concat()).unwrap();
}
