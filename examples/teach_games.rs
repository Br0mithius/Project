//! Collects main-phase choices scored by the look-ahead (`playtest::learned::teach`):
//! `teach_games <data dir> <out file> <games> <seed> <deck file>...` seats four of the decks at
//! random each game; every seat's choices are written, half the seats following the search.
//! `research/tools/pilot_net/` trains the network on them.
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::playtest::{Prepared, ai::exp, learned::teach, play, state::Game};
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.sim_values = msh_deckbuilder::playtest::simvalues::SimValues::load(&dir);
    let games: usize = a[2].parse().unwrap();
    let seed: u64 = a[3].parse().unwrap();
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let decks: Vec<[Prepared; 2]> = a[4..]
        .iter()
        .map(|f| {
            let d = Deck::load(std::path::Path::new(f), &db).expect("deck");
            [exp::TEACH, exp::TEACH | exp::TEACH_FOLLOW].map(|fl| {
                let mut p = Prepared::new(&d, &db);
                p.ai_flags = fl;
                p
            })
        })
        .collect();
    let bin = Mutex::new(std::io::BufWriter::new(std::fs::File::create(&a[1]).unwrap()));
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= games {
                    break;
                }
                let mut rng = Rng::new((seed.wrapping_mul(1_000_003) + k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let mut picks: Vec<usize> = (0..decks.len()).collect();
                rng.shuffle(&mut picks);
                let follow = rng.next();
                let table: Vec<&Prepared> = (0..4).map(|i| &decks[picks[i]][(follow >> (i + 7)) as usize & 1]).collect();
                teach::OUT.with(|o| *o.borrow_mut() = Some(Vec::new()));
                let mut g = Game::new(&table, &rules, Rng::new(rng.next()));
                play(&mut g);
                let out = teach::OUT.with(|o| o.borrow_mut().take()).unwrap();
                // A game: how many bytes follow, its number, and the four decks.
                let mut b = bin.lock().unwrap();
                for x in [out.len() as u32 * 4, k as u32, picks[0] as u32, picks[1] as u32, picks[2] as u32, picks[3] as u32] {
                    b.write_all(&x.to_le_bytes()).unwrap();
                }
                for x in out {
                    b.write_all(&x.to_le_bytes()).unwrap();
                }
            });
        }
    });
}
