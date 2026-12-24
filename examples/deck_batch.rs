//! Plays many whole decks, a few games each: the engine under a whole-deck search
//! (research/tools/deck_search.py), where the information comes from many unlike decks
//! rather than many games of one.
//! `cargo run --release --example deck_batch -- <data dir> <decks file> <commander>
//! --focus K --seed N --table <games per deck> <mix file> [--table <games> <mix file>]...`
//!
//! The decks file has one deck a line, `count name|count name|...`, commander left out. Each
//! `--table` is a mix file like research/tools/pods/brom_top_table.tsv with equal weights. A
//! deck's games there come in blocks of four, one in each seat: deck `i`'s first block is at
//! the file's table `i mod n`, the next at `i + 1`, and so on. Prints one line per deck: the wins at each
//! `--table`, tab-separated. Deck `i` plays its own seeds, so the errors of two decks are
//! independent. Compare the best few with `pod_compare`, on seeds the search never used.
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::{self, Prepared};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A game number's seat is `game % 4`, so games are dealt to tables in blocks of four.
const BLOCK: u32 = 4;

/// One mix file: its tables, and how many blocks of games each deck plays over them.
struct Mix {
    tables: Vec<Vec<Prepared>>,
    blocks: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&args[1]);
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let load = |f: &str| Prepared::new(&Deck::load(std::path::Path::new(f), &db).unwrap(), &db);
    let mut seed = 1u64;
    let mut mixes: Vec<Mix> = Vec::new();
    let mut k = 4;
    while k < args.len() {
        match args[k].as_str() {
            "--focus" => rules.focus_us = args[k + 1].parse().expect("focus"),
            "--seed" => seed = args[k + 1].parse().expect("seed"),
            "--table" => {
                let games: u32 = args[k + 1].parse().expect("games");
                assert_eq!(games % BLOCK, 0, "games must be a multiple of {BLOCK}");
                let (mut weights, mut tables) = (Vec::new(), Vec::new());
                for l in std::fs::read_to_string(&args[k + 2])
                    .expect("mix file")
                    .lines()
                    .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
                {
                    let mut p = l.split('\t');
                    weights.push(p.next().unwrap().trim().parse::<f64>().expect("weight"));
                    tables.push(p.map(|s| load(s.trim())).collect());
                }
                assert!(
                    !weights.is_empty() && weights.iter().all(|w| *w == weights[0]),
                    "every table in a mix must weigh the same"
                );
                mixes.push(Mix {
                    tables,
                    blocks: (games / BLOCK) as usize,
                });
                k += 1;
            }
            a => panic!("unknown argument {a}"),
        }
        k += 2;
    }
    let text = std::fs::read_to_string(&args[2]).expect("decks file");
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let results: Vec<std::sync::OnceLock<Vec<u32>>> =
        lines.iter().map(|_| std::sync::OnceLock::new()).collect();
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(line) = lines.get(i) else { break };
                let mut deck = Deck::new("candidate");
                deck.commander = Some(args[3].clone());
                for part in line.split('|') {
                    let (n, name) = part.split_once(' ').expect("count name");
                    assert!(db.get(name).is_some(), "no such card: {name}");
                    deck.add(name, n.parse().expect("count"));
                }
                // A short deck draws its best cards more often: no comparison.
                assert_eq!(
                    deck.total_count(&rules),
                    rules.deck_size,
                    "deck {i} has the wrong size"
                );
                let prep = Prepared::new(&deck, &db);
                let mut block = 0u64;
                let wins = mixes
                    .iter()
                    .map(|m| {
                        let mut w = 0;
                        for b in 0..m.blocks {
                            block += 1;
                            let o = playtest::lab::play_all_threads(
                                &[&prep],
                                &m.tables[(i + b) % m.tables.len()],
                                &rules,
                                BLOCK,
                                seed.wrapping_mul(1_000_003)
                                    .wrapping_add(i as u64 * 104_729 + block * 7919),
                                &AtomicUsize::new(0),
                                &AtomicBool::new(false),
                                1,
                            );
                            w += (o.win_rate(0) * BLOCK as f32).round() as u32;
                        }
                        w
                    })
                    .collect();
                results[i].set(wins).unwrap();
            });
        }
    });
    for r in &results {
        let w: Vec<String> = r.get().unwrap().iter().map(|w| w.to_string()).collect();
        println!("{}", w.join("\t"));
    }
}
