//! Collects main-phase choices scored by the look-ahead (`playtest::learned::teach`):
//! `teach_games <data dir> <out file> <games> <seed> <deck file>...` seats four of the decks at
//! random each game; every seat's choices are written, half the seats following the search.
//! (`playtest::ai`'s `teach_choice`: every play tried on a few deals, played to the end of the game.)
//! The scores go to `<out file>.scores`; with `MSH_TEACH_SCORES=<such a file>` they are
//! read from there (same games, seed, decks and network), which takes seconds: to write them with
//! another `MSH_TEACH_WON`, or after changing only what the network is told about a play.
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
    // `MSH_TEACH_LAST=<flags>`: only the last deck's choices are written, and it plays with these.
    let last: Option<u128> = std::env::var("MSH_TEACH_LAST").ok().map(|x| x.parse().unwrap());
    let decks: Vec<[Prepared; 2]> = a[4..]
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let d = Deck::load(std::path::Path::new(f), &db).expect("deck");
            [exp::TEACH, exp::TEACH | exp::TEACH_FOLLOW].map(|fl| {
                let fl = last.map_or(fl, |x| if i + 5 == a.len() { exp::TEACH | x } else { 0 });
                let mut p = Prepared::new(&d, &db);
                p.ai_flags = fl;
                p
            })
        })
        .collect();
    // By game: its scores.
    let known: Option<std::collections::HashMap<u32, Vec<f32>>> = std::env::var_os("MSH_TEACH_SCORES").map(|f| {
        let words: Vec<[u8; 4]> =
            std::fs::read(f).unwrap().chunks_exact(4).map(|x| x.try_into().unwrap()).collect();
        let (mut at, mut all) = (0, std::collections::HashMap::new());
        while at < words.len() {
            let (game, n) = (u32::from_le_bytes(words[at]), u32::from_le_bytes(words[at + 1]) as usize);
            all.insert(game, words[at + 2..at + 2 + n].iter().map(|&x| f32::from_le_bytes(x)).collect());
            at += 2 + n;
        }
        all
    });
    let scored = Mutex::new(std::io::BufWriter::new(std::fs::File::create(format!("{}.scores", a[1])).unwrap()));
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
                teach::SCORES.with(|s| {
                    *s.borrow_mut() = known.as_ref().map_or_else(Default::default, |all| teach::Scores {
                        all: all[&(k as u32)].clone(),
                        read: Some(0),
                    })
                });
                let mut g = Game::new(&table, &rules, Rng::new(rng.next()));
                play(&mut g);
                let scores = teach::SCORES.with(|s| std::mem::take(&mut s.borrow_mut().all));
                let mut b = scored.lock().unwrap();
                b.write_all(&(k as u32).to_le_bytes()).unwrap();
                b.write_all(&(scores.len() as u32).to_le_bytes()).unwrap();
                for x in scores {
                    b.write_all(&x.to_le_bytes()).unwrap();
                }
                drop(b);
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
