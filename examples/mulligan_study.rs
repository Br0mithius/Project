//! Which opening hands are worth keeping: deals random hands of a deck, plays each one out and
//! compares it with what a mulligan is worth (`playtest::opening`), one row per hand.
//!
//! `cargo run --profile ci --example mulligan_study -- <data dir> <deck file> <hands>
//! <games per hand> [--taken N] [--base N] [--seed N] [--focus K] (--opp <deck>... | --mix
//! <file>)`
//!
//! `--taken`: mulligans already taken (0). `--base`: games for the mulligan's value (20,000).
//! `--mix`: as in `pod_compare` (each table plays its weight's share of every hand's games).
//!
//! Prints `mulligan <wins> <games>`, then per hand: keep wins and games in two halves (one to
//! pick with, the other to score with), short on lands, commander out and board over all of
//! them, the bot's answer, lands, colours the lands make, mana rocks, castable cards of mana
//! value 1-2, 1-3, 7+ total, and the cards.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::compile::T_LAND;
use msh_deckbuilder::playtest::opening::{Bench, Opening, Tally, bot_view};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let (hands, per): (usize, u64) = (a[2].parse().expect("hands"), a[3].parse().expect("games"));
    let opt = |k: &str| a.iter().position(|x| x == k).map(|i| a[i + 1].clone());
    let num = |k: &str, d: u64| opt(k).map_or(d, |v| v.parse().expect(k));
    let (taken, base, seed) = (num("--taken", 0) as u8, num("--base", 20_000), num("--seed", 75_001));
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    rules.focus_us = opt("--focus").map_or(rules.focus_us, |v| v.parse().expect("focus"));
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let load = |f: &str| Prepared::new(&Deck::load(std::path::Path::new(f), &db).expect(f), &db);
    let deck = load(&a[1]);
    let tables: Vec<(f64, Vec<Prepared>)> = match opt("--mix") {
        Some(f) => std::fs::read_to_string(f)
            .expect("mix file")
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let mut p = l.split('\t');
                let w = p.next().unwrap().trim().parse().expect("weight");
                (w, p.map(|f| load(f.trim())).collect())
            })
            .collect(),
        None => {
            let i = a.iter().position(|x| x == "--opp").expect("--opp or --mix");
            let decks = a[i + 1..].iter().take_while(|f| !f.starts_with("--"));
            vec![(1.0, decks.map(|f| load(f)).collect())]
        }
    };
    let wsum: f64 = tables.iter().map(|t| t.0).sum();
    // `n` games from `o`, split over the tables by weight; `at`: the first game number.
    let play = |o: &Opening, at: u64, n: u64| -> Tally {
        let mut t = Tally::default();
        for (i, (w, table)) in tables.iter().enumerate() {
            let bench = Bench {
                deck: &deck,
                table,
                rules: &rules,
                seat: None,
                seed: seed.wrapping_add(i as u64 * 7919),
            };
            for g in 0..(n as f64 * w / wsum).round() as u64 {
                t.add(&bench.game(at + g, o));
            }
        }
        t
    };
    // Runs `f(0..n)` on every core, results in order.
    fn spread<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
        let next = AtomicUsize::new(0);
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
        let mut all: Vec<(usize, T)> = std::thread::scope(|s| {
            let hs: Vec<_> = (0..threads)
                .map(|_| {
                    s.spawn(|| {
                        let mut v = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Relaxed);
                            if i >= n {
                                return v;
                            }
                            v.push((i, f(i)));
                        }
                    })
                })
                .collect();
            hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        all.sort_by_key(|x| x.0);
        all.into_iter().map(|x| x.1).collect()
    }
    let t0 = std::time::Instant::now();
    let mut mull = Tally::default();
    let chunk = 600;
    for t in spread((base / chunk) as usize, |i| {
        play(&Opening::Mulligan { taken }, 50_000_000 + i as u64 * chunk, chunk)
    }) {
        mull.add(&t);
    }
    println!("mulligan\t{}\t{}\t{}\t{}\t{}", mull.wins, mull.games, mull.short, mull.commander, mull.board);
    println!(
        "wins_a\tgames_a\twins_b\tgames_b\tshort\tcommander\tboard\tbot\tlands\tcolours\trocks\tplays2\tplays3\tbig\tcards"
    );
    let rows = spread(hands, |h| {
        let mut rng = Rng::new(seed.wrapping_mul(1_000_003) + h as u64);
        let mut lib: Vec<u16> = (0..deck.library_len()).map(|i| deck.library_card(i)).collect();
        rng.shuffle(&mut lib);
        let hand: Vec<u16> = lib[..7].to_vec();
        let (bot, _) = bot_view(&deck, &rules, &hand, taken);
        let o = Opening::Keep { hand: hand.clone(), taken };
        let half = |k: u64| play(&o, (h as u64 * 2 + k) * per, per / 2);
        let (x, y) = (half(0), half(1));
        let card = |&i: &u16| &deck.cards[i as usize];
        let lands: Vec<_> = hand.iter().map(card).filter(|c| c.is(T_LAND)).collect();
        let colours = lands.iter().fold(0u8, |m, c| m | c.produces) & 0b11111;
        let spells: Vec<_> = hand.iter().map(card).filter(|c| !c.is(T_LAND)).collect();
        let plays = |mv: u8| {
            spells
                .iter()
                .filter(|c| c.mv <= mv && (0..5).all(|k| c.cost.pips[k] == 0 || colours & 1 << k != 0))
                .count()
        };
        let names: Vec<&str> = hand.iter().map(|i| card(i).name.as_str()).collect();
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            x.wins,
            x.games,
            y.wins,
            y.games,
            x.short + y.short,
            x.commander + y.commander,
            x.board + y.board,
            if bot { "keep" } else { "mull" },
            lands.len(),
            colours.count_ones(),
            spells.iter().filter(|c| c.mana_ability && c.mv <= 3).count(),
            plays(2),
            plays(3),
            spells.iter().filter(|c| c.mv >= 6).count(),
            names.join("; ")
        )
    });
    for r in rows {
        println!("{}", r);
    }
    eprintln!("{:.0} s", t0.elapsed().as_secs_f32());
}
