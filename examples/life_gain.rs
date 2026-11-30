//! How much life a deck gains per game, and from which cards: logged games against the
//! real table and the peer field (seat 0 is the deck).
//! `cargo run --release --example life_gain -- <data dir> <deck file> <games>`
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::{self, Prepared};
use std::collections::HashMap;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let deck = msh_deckbuilder::deck::Deck::load(std::path::Path::new(&a[1]), &db).unwrap();
    let games: u64 = a[2].parse().unwrap();
    let me = Prepared::new(&deck, &db);
    let table = msh_deckbuilder::table::Table::load(&dir);
    for (label, opp) in [
        ("your table", msh_deckbuilder::table::gauntlet(&table, &db)),
        (
            "peer field",
            msh_deckbuilder::table::peer_field(&db, &rules),
        ),
    ] {
        let (mut total, mut wins, mut rounds) = (0i64, 0u64, 0u64);
        let mut by: HashMap<String, i64> = HashMap::new();
        let mut hist = [0u64; 6];
        for k in 0..games {
            let n = opp.len();
            let seats: Vec<&Prepared> = vec![
                &me,
                &opp[k as usize % n],
                &opp[(k as usize + 1) % n],
                &opp[(k as usize + 2) % n],
            ];
            let mut g = playtest::state::Game::new(&seats, &rules, Rng::new(900 + k));
            g.log = Some(Vec::new());
            g.stats = Some(Box::new(playtest::audit::Stats::new(4)));
            let w = playtest::play(&mut g);
            wins += (w == 0) as u64;
            rounds += g.round as u64;
            let mut game = 0i64;
            for l in g.log.take().unwrap_or_default() {
                if let Some(rest) = l.split_once("  P0 gains ").map(|x| x.1) {
                    let n: i64 = rest
                        .split(':')
                        .next()
                        .unwrap_or("0")
                        .trim()
                        .parse()
                        .unwrap_or(0);
                    game += n;
                    let src = rest.rsplit('[').next().unwrap_or("").trim_end_matches(']');
                    // "combat: Thanos, the Mad Titan 6/6 (P0)" -> "combat: Thanos, the Mad Titan"
                    let src = src.trim_end_matches(" (P0)");
                    let src = match src.strip_prefix("combat: ") {
                        Some(c) => {
                            format!("lifelink: {}", c.rsplit_once(' ').map(|x| x.0).unwrap_or(c))
                        }
                        None => src.to_string(),
                    };
                    *by.entry(src).or_default() += n;
                }
            }
            total += game;
            hist[match game {
                0 => 0,
                1..=5 => 1,
                6..=10 => 2,
                11..=20 => 3,
                21..=40 => 4,
                _ => 5,
            }] += 1;
        }
        println!(
            "{}: {} games, {:.1} life gained per game, {:.1} rounds per game, win rate {:.1}%",
            label,
            games,
            total as f64 / games as f64,
            rounds as f64 / games as f64,
            wins as f64 * 100.0 / games as f64
        );
        println!(
            "  games with 0 / 1-5 / 6-10 / 11-20 / 21-40 / 41+ life gained: {:?}",
            hist
        );
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by_key(|x| -x.1);
        for (s, n) in v.iter().take(8) {
            println!("  {:5.2} per game  {}", *n as f64 / games as f64, s);
        }
    }
}
