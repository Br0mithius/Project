//! The engine baseline: speed (games a minute) and win rates of fixed deck files, repeatable
//! from a seed. Every game seats four different decks from the pool in shuffled seats; with
//! `--hero`, that deck plays every game and three of the pool join it.
//!
//! `cargo run --release --example baseline -- <data dir> <games> [--seed N] [--threads T]
//! [--hero <deck file>] [--focus K] [--peer] [<deck file>...]`
//! `--focus K`: the table weighs the hero K times (default `Rules::focus_us`, 1.5; 1 = evenly).
//! `--peer` adds the twelve peer-field decks (`data/peer_field.txt`, compiled in) to the pool.
//! `--threads T` (default 1): the results do not depend on it, only the time does.
//!
//! `--log-hash <file>`: every game is played with its log on, and the file gets one line per
//! game, `<game> <seed> <hash of the whole log>`. Two builds of the engine that play the same
//! games write the same file, so `diff` proves a change kept the behaviour (and names the
//! first game that differs: replay it with `--only <game>`, which prints that game's log).
//! Logging costs time: don't read the speed from such a run.
//!
//! `--layer-count`: counts, in every `recalc`, the permanents the planned layer fast path
//! could not take (`LayerCount` in `playtest/state.rs`; design step L0), and prints the
//! shares of games, calls and permanents. The games played are the same.
//!
//! `--announce-targets`: stack step S3a's switch on (targets chosen as a spell is cast, for
//! the abilities that can), to see what S3b will change before it is flipped.
//!
//! Game `g` plays on the seed `mix(seed, g)`, so a run is the same on any machine and any
//! thread count for one build of the engine.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::state::{Game, LAYER_KINDS, LayerCount};
use msh_deckbuilder::playtest::{self, NO_WINNER, Prepared};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// SplitMix64 of the run seed and the game number.
fn mix(seed: u64, g: u64) -> u64 {
    let mut z = seed
        .wrapping_add(g.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// One game's record: the pool decks seated (hero = `usize::MAX`), the winner's seat, rounds.
struct Rec {
    seats: [usize; 4],
    winner: usize,
    rounds: u32,
    /// `--log-hash`: the game's seed and the hash of its log.
    log: (u64, u64),
    /// `--layer-count`: the game's count.
    layers: Option<Box<LayerCount>>,
}

/// FNV-1a over every line of a game's log.
fn log_hash(lines: &[String]) -> u64 {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for l in lines {
        for &b in l.as_bytes() {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
        h = (h ^ 0x0A).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

const HERO: usize = usize::MAX;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&args[1]);
    let games: usize = args[2].parse().expect("games");
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    let (mut seed, mut threads, mut peer) = (20261205u64, 1usize, false);
    let mut hero_file: Option<String> = None;
    let mut hash_file: Option<String> = None;
    let mut only: Option<usize> = None;
    let mut layer_count = false;
    let mut announce = false;
    let mut files: Vec<String> = Vec::new();
    let mut k = 3;
    while k < args.len() {
        match args[k].as_str() {
            "--seed" => seed = args[k + 1].parse().expect("seed"),
            "--threads" => threads = args[k + 1].parse().expect("threads"),
            "--hero" => hero_file = Some(args[k + 1].clone()),
            "--log-hash" => hash_file = Some(args[k + 1].clone()),
            "--only" => only = Some(args[k + 1].parse().expect("game number")),
            // How much the table weighs the hero (`Rules::focus_us`; 1 = like anyone).
            "--focus" => rules.focus_us = args[k + 1].parse().expect("focus"),
            "--peer" => {
                peer = true;
                k += 1;
                continue;
            }
            "--announce-targets" => {
                announce = true;
                k += 1;
                continue;
            }
            "--layer-count" => {
                layer_count = true;
                k += 1;
                continue;
            }
            _ => {
                files.push(args[k].clone());
                k += 1;
                continue;
            }
        }
        k += 2;
    }
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let load = |f: &String| -> (String, Prepared) {
        let d = Deck::load(std::path::Path::new(f), &db).unwrap();
        let stem = std::path::Path::new(f)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let p = Prepared::new(&d, &db);
        (format!("{} [{}]", stem, p.commanders_names().join(" + ")), p)
    };
    let mut pool: Vec<(String, Prepared)> = files.iter().map(load).collect();
    if peer {
        for d in msh_deckbuilder::table::peer_decks(&db) {
            pool.push((d.name.clone(), Prepared::new(&d, &db)));
        }
    }
    let hero = hero_file.as_ref().map(load);
    let others = if hero.is_some() { 3 } else { 4 };
    assert!(pool.len() >= others, "the pool needs {} decks", others);

    let next = AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::with_capacity(games));
    let t = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, games.max(1)) {
            scope.spawn(|| {
                let mut mine: Vec<(usize, Rec)> = Vec::new();
                loop {
                    let g = next.fetch_add(1, Ordering::Relaxed);
                    if g >= games {
                        break;
                    }
                    let mut rng = Rng::new(mix(seed, g as u64));
                    let mut picks: Vec<usize> = (0..pool.len()).collect();
                    rng.shuffle(&mut picks);
                    let mut seats = [0usize; 4];
                    seats[..others].copy_from_slice(&picks[..others]);
                    if hero.is_some() {
                        // The hero's seat rotates so turn order evens out.
                        seats[3] = HERO;
                        seats.swap(3, g % 4);
                    }
                    let table: Vec<&Prepared> = seats
                        .iter()
                        .map(|&i| {
                            if i == HERO {
                                &hero.as_ref().unwrap().1
                            } else {
                                &pool[i].1
                            }
                        })
                        .collect();
                    let game_seed = rng.next();
                    let mut game = Game::new(&table, &rules, Rng::new(game_seed));
                    // The table treats the hero as its archenemy (`Rules::focus_us`).
                    if hero.is_some() && rules.focus_us > 1.0 {
                        game.ext.hated = Some((g % 4, rules.focus_us));
                    }
                    let logged = hash_file.is_some() || only == Some(g);
                    if logged {
                        game.log = Some(Vec::new());
                    }
                    if only.is_some_and(|o| o != g) {
                        continue;
                    }
                    if announce {
                        game.ext.announce_targets = true;
                    }
                    if layer_count {
                        game.ext.layer_count = Some(Default::default());
                    }
                    let winner = playtest::play(&mut game);
                    let lines = game.log.take().unwrap_or_default();
                    if only == Some(g) {
                        for l in &lines {
                            println!("{}", l);
                        }
                    }
                    mine.push((
                        g,
                        Rec {
                            seats,
                            winner,
                            rounds: game.round,
                            log: (game_seed, if logged { log_hash(&lines) } else { 0 }),
                            layers: game.ext.layer_count.take(),
                        },
                    ));
                }
                results.lock().unwrap().extend(mine);
            });
        }
    });
    let secs = t.elapsed().as_secs_f64();
    let mut recs = results.into_inner().unwrap();
    recs.sort_by_key(|r| r.0);
    if let Some(f) = &hash_file {
        let mut out = String::new();
        for (g, r) in &recs {
            out.push_str(&format!("{} {:016x} {:016x}\n", g, r.log.0, r.log.1));
        }
        std::fs::write(f, out).expect("writing the log hashes");
    }

    // Per deck: games seated, wins. The hero is the last row.
    let n = pool.len() + 1;
    let (mut played, mut won) = (vec![0u32; n], vec![0u32; n]);
    let (mut draws, mut limit, mut rounds) = (0u32, 0u32, 0u64);
    let mut seat_wins = [0u32; 4];
    // A checksum of every result in game order: equal sums = the same games.
    let mut sum = 0xCBF2_9CE4_8422_2325u64;
    for (_, r) in &recs {
        for &d in &r.seats {
            played[if d == HERO { n - 1 } else { d }] += 1;
        }
        if r.winner == NO_WINNER {
            draws += 1;
        } else {
            let d = r.seats[r.winner];
            won[if d == HERO { n - 1 } else { d }] += 1;
            seat_wins[r.winner] += 1;
        }
        if r.rounds >= playtest::MAX_ROUNDS {
            limit += 1;
        }
        rounds += r.rounds as u64;
        for v in [r.winner as u64, r.rounds as u64] {
            sum = (sum ^ v).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    let per_min = games as f64 * 60.0 / secs;
    println!(
        "{} games, seed {}, {} thread(s), {} life, pool of {} decks{}",
        games,
        seed,
        threads,
        rules.starting_life,
        pool.len(),
        if hero.is_some() { " + hero" } else { "" }
    );
    println!(
        "time {:.1} s: {:.0} games/min, {:.0} per thread, {:.2} ms/game per thread",
        secs,
        per_min,
        per_min / threads as f64,
        secs * 1000.0 * threads as f64 / games as f64
    );
    println!(
        "mean rounds {:.2}, round-limit games {} ({:.2}%), draws {}, wins by seat {:?}, checksum {:016x}",
        rounds as f64 / games.max(1) as f64,
        limit,
        limit as f64 * 100.0 / games.max(1) as f64,
        draws,
        seat_wins,
        sum
    );
    #[cfg(feature = "recalc-trace")]
    msh_deckbuilder::playtest::state::recalc_trace::report();
    println!("  win%     se  games  deck");
    let mut rows: Vec<usize> = (0..n).filter(|&i| played[i] > 0).collect();
    rows.sort_by(|&a, &b| {
        let f = |i: usize| won[i] as f64 / played[i] as f64;
        f(b).partial_cmp(&f(a)).unwrap()
    });
    for i in rows {
        let p = won[i] as f64 / played[i] as f64;
        let se = (p * (1.0 - p) / played[i] as f64).sqrt();
        let name = if i == n - 1 {
            format!("HERO {}", hero.as_ref().unwrap().0)
        } else {
            pool[i].0.clone()
        };
        println!(
            "{:>6.2}  {:>5.2}  {:>5}  {}",
            p * 100.0,
            se * 100.0,
            played[i],
            name
        );
    }
    if layer_count {
        // Design step L0: how often the layer fast path would not do.
        let mut all = LayerCount::default();
        let (mut general_games, mut games_by_kind) = (0u32, [0u32; 5]);
        for (_, r) in &recs {
            let Some(c) = &r.layers else { continue };
            all.add(c);
            general_games += (c.general_calls > 0) as u32;
            for k in 0..5 {
                games_by_kind[k] += (c.calls_by_kind[k] > 0) as u32;
            }
        }
        let pct = |a: u64, b: u64| a as f64 * 100.0 / b.max(1) as f64;
        let g = recs.len() as u64;
        println!(
            "layers: {} recalc calls ({:.0} a game), {:.1} permanents a call",
            all.calls,
            all.calls as f64 / g.max(1) as f64,
            all.perms as f64 / all.calls.max(1) as f64
        );
        println!("  off the fast path     games%  calls%  perms%");
        println!(
            "  {:<36} {:>6.2}  {:>6.2}  {:>6.3}",
            "any of the kinds below",
            pct(general_games as u64, g),
            pct(all.general_calls, all.calls),
            pct(all.general_perms, all.perms)
        );
        for k in 0..5 {
            println!(
                "  {:<36} {:>6.2}  {:>6.2}  {:>6.3}",
                LAYER_KINDS[k],
                pct(games_by_kind[k] as u64, g),
                pct(all.calls_by_kind[k], all.calls),
                pct(all.perms_by_kind[k], all.perms)
            );
        }
    }
}
