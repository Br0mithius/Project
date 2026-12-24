//! Copies of a game in progress (`playtest::copy`): proves that they play on as the game they
//! were taken from, and times them.
//!
//! `cargo run --release --example copy_bench -- <data dir> <games> [--seed N] [--threads T]
//! [--time] [<deck file>...]` (the peer field without deck files; `--time` skips the proof).
//!
//! Each game is copied at bot main phase decisions (`Game::mains`). The proof: every
//! copy, played to the end, has the winner and the last round of its game; exit status 1 if
//! one differs. The timing, on one thread: a copy, and play-outs of several lengths.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::copy::{Place, Until};
use msh_deckbuilder::playtest::state::Game;
use msh_deckbuilder::playtest::{self, Prepared};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&args[1]);
    let games: usize = args[2].parse().expect("games");
    let (mut seed, mut threads, mut time) = (1u64, 1usize, false);
    let mut files: Vec<String> = Vec::new();
    let mut it = args[3..].iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seed" => seed = it.next().expect("seed").parse().expect("seed"),
            "--threads" => threads = it.next().expect("threads").parse().expect("threads"),
            "--time" => time = true,
            _ => files.push(a.clone()),
        }
    }
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let pool: Vec<Prepared> = if files.is_empty() {
        msh_deckbuilder::table::peer_decks(&db)
            .iter()
            .map(|d| Prepared::new(d, &db))
            .collect()
    } else {
        files
            .iter()
            .map(|f| Prepared::new(&Deck::load(std::path::Path::new(f), &db).unwrap(), &db))
            .collect()
    };
    let table = |g: usize| -> (Vec<&Prepared>, u64) {
        let mut rng = Rng::new(seed.wrapping_mul(1_000_003).wrapping_add(g as u64));
        let mut picks: Vec<usize> = (0..pool.len()).collect();
        rng.shuffle(&mut picks);
        (picks[..4].iter().map(|&i| &pool[i]).collect(), rng.next())
    };
    if time {
        timing(&rules, games, &table);
        return;
    }
    // Every `EVERY`-th decision, and every decision in the rare places.
    const EVERY: usize = 7;
    let next = AtomicUsize::new(0);
    let total = Mutex::new([0usize; 7]);
    std::thread::scope(|s| {
        for _ in 0..threads.max(1) {
            s.spawn(|| {
                loop {
                    let g = next.fetch_add(1, Ordering::Relaxed);
                    if g >= games {
                        break;
                    }
                    let (seats, game_seed) = table(g);
                    let mut game = Game::new(&seats, &rules, Rng::new(game_seed));
                    // (`spare` is used again from an unrelated position each time.)
                    let mut spare = game.copy();
                    game.mains = Some(Vec::new());
                    let w = playtest::play(&mut game);
                    let mut ends = Vec::new();
                    for (k, m) in game.mains.take().unwrap().iter().enumerate() {
                        let at = &m.ext.at;
                        let extra_turn = m.players[m.active].no_powerups;
                        let rare = at.place == Place::Between || at.combats > 1 || extra_turn;
                        if (k + g) % EVERY != 0 && !rare {
                            continue;
                        }
                        m.copy_into(&mut spare);
                        let end = spare.play_on(Until::GameOver);
                        ends.push((at.place as usize, extra_turn, end, spare.round));
                    }
                    let mut t = total.lock().unwrap();
                    for (place, extra, cw, round) in ends {
                        t[place] += 1;
                        t[5] += extra as usize;
                        if cw != Some(w) || round != game.round {
                            t[6] += 1;
                            println!(
                                "game {g} (seed {game_seed:016x}): a copy ended {cw:?} in round {round}, the game {w} in round {}",
                                game.round
                            );
                        }
                    }
                }
            });
        }
    });
    let t = total.into_inner().unwrap();
    println!(
        "{} games: copies played on from {} first, {} additional and {} last main phases and {} turns an opponent ran ({} in extra turns): {} differ",
        games, t[1], t[2], t[3], t[4], t[5], t[6]
    );
    if t[6] > 0 {
        std::process::exit(1);
    }
}

fn timing<'a>(
    rules: &msh_deckbuilder::db::Rules,
    games: usize,
    table: &dyn Fn(usize) -> (Vec<&'a Prepared>, u64),
) {
    let lens = [
        Until::TurnEnd,
        Until::Turns(4),
        Until::Turns(8),
        Until::GameOver,
    ];
    let (mut n, mut t_copy, mut t_fresh) = (0u32, 0.0f64, 0.0f64);
    let mut t_play = [0.0f64; 4];
    let mut decisions = 0usize;
    for g in 0..games {
        let (seats, game_seed) = table(g);
        let mut game = Game::new(&seats, rules, Rng::new(game_seed));
        let mut spare = game.copy();
        game.mains = Some(Vec::new());
        playtest::play(&mut game);
        for (k, m) in game.mains.take().unwrap().iter().enumerate() {
            decisions += 1;
            if (k + g) % 5 != 0 {
                continue;
            }
            n += 1;
            const REPS: u32 = 20;
            // (Once unmeasured: the position itself may be out of the processor's cache.)
            m.copy_into(&mut spare);
            let t = Instant::now();
            for _ in 0..REPS {
                m.copy_into(std::hint::black_box(&mut spare));
            }
            t_copy += t.elapsed().as_secs_f64() / REPS as f64;
            let t = Instant::now();
            for _ in 0..REPS {
                std::hint::black_box(m.copy());
            }
            t_fresh += t.elapsed().as_secs_f64() / REPS as f64;
            for (i, &until) in lens.iter().enumerate() {
                m.copy_into(&mut spare);
                spare.hide_from(m.active, k as u64);
                let t = Instant::now();
                std::hint::black_box(spare.play_on(until));
                t_play[i] += t.elapsed().as_secs_f64();
            }
        }
    }
    let us = |t: f64| t * 1e6 / n.max(1) as f64;
    println!(
        "{games} games, {:.0} bot main phase decisions a game, {n} timed (microseconds each):",
        decisions as f64 / games.max(1) as f64
    );
    println!("  copy_into {:.2}, copy {:.2}", us(t_copy), us(t_fresh));
    for (l, t) in lens.iter().zip(t_play) {
        println!("  play_on {:?}: {:.0}", l, us(t));
    }
}
