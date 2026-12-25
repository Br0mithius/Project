//! How long a round takes too, by round and by the creatures in play as it starts.
//! `attack_stats <data dir> <games> <seed> <flags one seat> <flags the rest> <deck>...`: how games end.
use msh_deckbuilder::{analysis::Rng, db::CardDb, deck::Deck, playtest::{MAX_ROUNDS, Prepared, play_observed, state::Game}};
use std::sync::{Mutex, atomic::{AtomicU64, Ordering::Relaxed}};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.sim_values = msh_deckbuilder::playtest::simvalues::SimValues::load(&dir);
    let (games, seed, one, rest): (u64, u64, u128, u128) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap(), a[4].parse().unwrap());
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let decks: Vec<[Prepared; 2]> = a[5..].iter().map(|f| {
        let d = Deck::load(std::path::Path::new(f), &db).unwrap();
        [one, rest].map(|x| { let mut p = Prepared::new(&d, &db); p.ai_flags = x; p })
    }).collect();
    let next = AtomicU64::new(0);
    let sum = Mutex::new([0f64; 6]);
    let rounds = Mutex::new([[(0f64, 0f64, 0f64, 0f64); 26]; 2]);
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| loop {
        let k = next.fetch_add(1, Relaxed);
        if k >= games { break; }
        let mut rng = Rng::new((seed * 1_000_003 + k).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let mut picks: Vec<usize> = (0..decks.len()).collect();
        rng.shuffle(&mut picks);
        let seat = (k % 4) as usize;
        let table: Vec<&Prepared> = (0..4).map(|i| &decks[picks[i]][usize::from(i != seat)]).collect();
        let mut g = Game::new(&table, &rules, Rng::new(rng.next()));
        // Each round: when it started, its number, creatures in play, players left.
        let mut at: Vec<(std::time::Instant, usize, usize, usize)> = Vec::with_capacity(26);
        let w = play_observed(&mut g, &mut |g| {
            let n = g.perms.iter().filter(|x| x.is_creature()).count();
            at.push((std::time::Instant::now(), g.round as usize, n, g.players.iter().filter(|p| p.alive).count()));
        });
        let end = std::time::Instant::now();
        {
            let mut t = rounds.lock().unwrap();
            for (k, x) in at.iter().enumerate() {
                let us = (at.get(k + 1).map_or(end, |y| y.0) - x.0).as_secs_f64() * 1e6;
                for (table, i) in [(0, x.1), (1, (x.2 / 5).min(25))] {
                    let row = &mut t[table][i];
                    (row.0, row.1, row.2, row.3) = (row.0 + 1.0, row.1 + us, row.2 + x.2 as f64, row.3 + x.3 as f64);
                }
            }
        }
        let alive = g.players.iter().filter(|p| p.alive).count();
        let cut = g.round >= MAX_ROUNDS && alive > 1;
        let won = f64::from(w == seat);
        let mut t = sum.lock().unwrap();
        for (x, v) in t.iter_mut().zip([won, f64::from(cut), won * f64::from(!cut), g.round as f64, f64::from(g.players[seat].alive), 1.0]) { *x += v; }
    }); });
    let t = sum.into_inner().unwrap();
    println!("won {:.2}% | round limit {:.2}% | won before it {:.2}% (of those games {:.2}%) | rounds {:.2} | alive {:.2}%", 100.0 * t[0] / t[5], 100.0 * t[1] / t[5], 100.0 * t[2] / t[5], 100.0 * t[2] / (t[5] - t[1]), t[3] / t[5], 100.0 * t[4] / t[5]);
    for (name, table) in ["round", "creatures from"].iter().zip(rounds.into_inner().unwrap()) {
        for (i, r) in table.iter().enumerate().filter(|x| x.1.0 > 0.0) {
            println!("{name}\t{}\t{}\t{:.0} us\t{:.1} creatures\t{:.2} players", if *name == "round" { i } else { i * 5 }, r.0, r.1 / r.0, r.2 / r.0, r.3 / r.0);
        }
    }
}
