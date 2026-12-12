//! Plays a saved deck against many differently-seeded simulated leagues to shake out
//! simulator crashes: `cargo run --release --example sim_fuzz -- <data dir> <deck file> [seeds] [games] [--more-sessions] [--threads N]`.
//! The first pass plays the league the app uses for that data folder (rules.json or the upcoming
//! session, with its imported pool and pins); `--more-sessions` adds pure simulations of
//! Sessions 3 and 5 (other deck rules). League seeds are shared out over `--threads` workers
//! (default: all cores); a game that panics prints its session, league seed and game seed and
//! the run exits non-zero. The last line is the total ("N games, 0 crashes"), the record the
//! roadmap's M2 criterion (1M games without a crash) asks for.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::*;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::{self, Prepared};
use std::sync::atomic::{AtomicU64, Ordering};

fn main() {
    let all: Vec<String> = std::env::args().collect();
    let more = all.iter().any(|a| a == "--more-sessions");
    let threads: usize = all
        .iter()
        .position(|a| a == "--threads")
        .and_then(|i| all.get(i + 1))
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let mut args: Vec<&String> = Vec::new();
    let mut skip = false;
    for a in all.iter() {
        if skip {
            skip = false;
            continue;
        }
        if a == "--threads" {
            skip = true;
            continue;
        }
        if !a.starts_with("--") {
            args.push(a);
        }
    }
    if args.len() < 3 {
        eprintln!("usage: sim_fuzz <data dir> <deck file> [seeds] [games] [--more-sessions] [--threads N]");
        std::process::exit(2);
    }
    let dir = std::path::PathBuf::from(args[1]);
    let seeds: u64 = args.get(3).and_then(|g| g.parse().ok()).unwrap_or(20);
    let games: u64 = args.get(4).and_then(|g| g.parse().ok()).unwrap_or(500);
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let deck = Deck::load(std::path::Path::new(args[2]), &db).unwrap();
    let me = Prepared::new(&deck, &db);
    let app = msh_deckbuilder::league::app_rules(&dir, None);
    let mut leagues = vec![app];
    if more {
        for session in [3u32, 5] {
            // Pure simulations: the imported pool belongs to the app's session only.
            let mut r = Rules::default();
            let _ = msh_deckbuilder::league::apply_session(&mut r, session);
            leagues.push(r);
        }
    }
    let start = std::time::Instant::now();
    let played = AtomicU64::new(0);
    let crashes = AtomicU64::new(0);
    // (A panic's own message still goes to stderr; the game that caused it is named below.)
    for rules in &leagues {
        let session = rules.session;
        let next = AtomicU64::new(0);
        std::thread::scope(|sc| {
            for _ in 0..threads.max(1) {
                sc.spawn(|| loop {
                    let s = next.fetch_add(1, Ordering::Relaxed);
                    if s >= seeds {
                        break;
                    }
                    let gauntlet = playtest::gauntlet(&db, rules, 7000 + s);
                    let n = gauntlet.len();
                    for k in 0..games {
                        let mut table: Vec<&Prepared> =
                            (0..3).map(|i| &gauntlet[(k as usize + i) % n]).collect();
                        table.insert(k as usize % 4, &me);
                        let seed = s * 100_000 + k;
                        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                            let mut g = playtest::state::Game::new(&table, rules, Rng::new(seed));
                            playtest::play(&mut g);
                        }))
                        .is_ok();
                        played.fetch_add(1, Ordering::Relaxed);
                        if !ok {
                            crashes.fetch_add(1, Ordering::Relaxed);
                            eprintln!(
                                "CRASH: session {} league seed {} game seed {}",
                                session,
                                7000 + s,
                                seed
                            );
                        }
                    }
                });
            }
        });
        println!(
            "session {} done ({} games so far, {:.1} min)",
            session,
            played.load(Ordering::Relaxed),
            start.elapsed().as_secs_f64() / 60.0
        );
    }
    let (n, c) = (played.load(Ordering::Relaxed), crashes.load(Ordering::Relaxed));
    println!(
        "{} games, {} crashes, {} threads, {:.1} min",
        n,
        c,
        threads,
        start.elapsed().as_secs_f64() / 60.0
    );
    if c > 0 {
        std::process::exit(1);
    }
}
