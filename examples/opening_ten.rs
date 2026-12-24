//! The league's opening draw (ten cards, any number to the bottom, back up to seven): what the
//! bots' choice is worth, and which choices win.
//!
//! `cargo run --release --example opening_ten -- ab <data dir> <deck file> <deals> <seed>
//! [table]`: each deal once with the bots' choice, once with a typical player's (four lands at
//! most, mana rocks, then the cheapest spells up to seven cards), once with a digger's (four
//! lands at most, rocks, and only spells of mana value 4 or less) and once with the first seven
//! cards, on the same shuffles.
//!
//! `... -- tens <data dir> <deck file> <tens> <games> <choices> <seed> [table]`: random tens, the
//! most promising choices of each played out `games` times on the same shuffles, one row a
//! choice: ten, choice, wins of its first and second half, lands and rocks seen, kept, what
//! went down.
//!
//! `[table]`: `--mix <pod_compare file>` or `--opp <deck file>...`, `--focus <x>` (default the
//! rules'); without one, the peer field.

use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::playtest::opening::{self, Bench, Opening};
use msh_deckbuilder::playtest::{Prepared, dig};
use msh_deckbuilder::{db, deck, league, table};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn par<T: Send>(n: u64, f: impl Fn(u64) -> T + Sync) -> Vec<T> {
    let next = AtomicU64::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut all: Vec<(u64, T)> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        if i >= n {
                            return out;
                        }
                        out.push((i, f(i)));
                    }
                })
            })
            .collect();
        work.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    all.sort_by_key(|x| x.0);
    all.into_iter().map(|x| x.1).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[1]);
    let mut cards = db::CardDb::load(&dir.join("cards.json")).expect("cards.json");
    cards.attach_ratings(&dir);
    let mut rules = league::app_rules(&dir, None);
    let at = |f: &str| a.iter().position(|x| x == f);
    if let Some(i) = at("--focus") {
        rules.focus_us = a[i + 1].parse().expect("focus");
    }
    let load = |f: &str| {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| panic!("{f}: {e}"));
        let d = deck::Deck::from_text(f, &text, &cards);
        assert!(d.commander.is_some(), "{f}: no commander");
        Prepared::new(&d, &cards)
    };
    let hero = load(&a[2]);
    // (weight, table), as `pod_compare --mix` reads them.
    let tables: Vec<(f64, Vec<Prepared>)> = if let Some(i) = at("--mix") {
        let text = std::fs::read_to_string(&a[i + 1]).expect("mix file");
        text.lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let mut f = l.split('\t');
                let w = f.next().unwrap().trim().parse().expect("weight");
                (w, f.map(|x| load(x.trim())).collect())
            })
            .collect()
    } else if let Some(i) = at("--opp") {
        vec![(1.0, a[i + 1..].iter().take_while(|x| !x.starts_with("--")).map(|f| load(f)).collect())]
    } else {
        vec![(1.0, table::peer_field(&cards, &rules))]
    };
    let total: f64 = tables.iter().map(|t| t.0).sum();
    let seed: u64 = a[if a[0] == "ab" { 4 } else { 6 }].parse().expect("seed");
    let pick = |rng: &mut Rng| -> &Vec<Prepared> {
        let mut x = (rng.next() >> 11) as f64 / (1u64 << 53) as f64 * total;
        for (w, t) in &tables {
            x -= w;
            if x < 0.0 {
                return t;
            }
        }
        &tables[tables.len() - 1].1
    };
    let deal = |rng: &mut Rng| -> Vec<u16> {
        let mut lib: Vec<u16> = (0..hero.library_size()).map(|i| hero.library_card(i)).collect();
        rng.shuffle(&mut lib);
        lib[..rules.dig.draw as usize].to_vec()
    };
    let bench = |t, seed| Bench { deck: &hero, table: t, rules: &rules, seat: None, seed };
    if a[0] == "ab" {
        let n: u64 = a[3].parse().expect("deals");
        let rows = par(n, |i| {
            let mut rng = Rng::new((seed << 32) ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let t = pick(&mut rng);
            let first = deal(&mut rng);
            let typical = |most: u8, fill: bool| -> Vec<usize> {
                let kind = |c: u16| dig::kind(&hero.cards[c as usize]);
                let mut order: Vec<usize> = (0..first.len()).collect();
                order.sort_by_key(|&i| kind(first[i]));
                let (mut lands, mut keep) = (0, Vec::new());
                for i in order {
                    let (k, mv) = kind(first[i]);
                    lands += (k == 0) as u32;
                    if keep.len() < 7 && !(k == 0 && lands > 4) && (k < 2 || fill || mv <= most) {
                        keep.push(i);
                    }
                }
                (0..first.len()).filter(|i| !keep.contains(i)).collect()
            };
            let arms = [
                opening::promising(&hero, &rules, &first, 1).remove(0),
                typical(0, true),
                typical(4, false),
                (7..first.len()).collect(),
            ];
            let b = bench(t, seed);
            arms.map(|down| (down.len(), b.game(i, &Opening::Dig { first: first.clone(), down }).wins as f64))
        });
        for (k, name) in ["bot", "typical", "digger", "first seven"].iter().enumerate() {
            let m = rows.iter().map(|r| r[k].1).sum::<f64>() / n as f64;
            let down = rows.iter().map(|r| r[k].0).sum::<usize>() as f64 / n as f64;
            let d: Vec<f64> = rows.iter().map(|r| r[0].1 - r[k].1).collect();
            let mean = d.iter().sum::<f64>() / n as f64;
            let se = (d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64 / n as f64).sqrt();
            println!("{name}\twins {:.2}\tdown {down:.2}\tbot better by {:+.2} +- {:.2}", 100.0 * m, 100.0 * mean, 100.0 * se);
        }
        return;
    }
    let (tens, games, choices): (u64, u64, usize) =
        (a[3].parse().expect("tens"), a[4].parse().expect("games"), a[5].parse().expect("choices"));
    println!("ten\tchoice\twins1\twins2\tgames\tlands\trocks\tkept\tkept_lands\tkept_rocks\tkeep\tdown");
    let rows = par(tens, |i| {
        let mut rng = Rng::new((seed << 32) ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let first = deal(&mut rng);
        let names = |v: &[usize]| {
            v.iter().map(|&k| hero.cards[first[k] as usize].name.as_str()).collect::<Vec<_>>().join("; ")
        };
        let count = |v: &[usize], k: u8| v.iter().filter(|&&i| dig::kind(&hero.cards[first[i] as usize]).0 == k).count();
        let all: Vec<usize> = (0..first.len()).collect();
        // The same tables and shuffles for every choice.
        let plays: Vec<&Vec<Prepared>> = (0..games).map(|_| pick(&mut rng)).collect();
        let mut text = String::new();
        for (c, down) in opening::promising(&hero, &rules, &first, choices).into_iter().enumerate() {
            let keep: Vec<usize> = all.iter().copied().filter(|k| !down.contains(k)).collect();
            let o = Opening::Dig { first: first.clone(), down: down.clone() };
            let mut w = [0u32; 2];
            for (g, t) in plays.iter().enumerate() {
                w[(g % 2) as usize] += bench(t, seed).game(i * 1_000_000 + g as u64, &o).wins;
            }
            text += &format!(
                "{i}\t{c}\t{}\t{}\t{games}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                w[0], w[1], count(&all, 0), count(&all, 1), keep.len(), count(&keep, 0), count(&keep, 1), names(&keep), names(&down)
            );
        }
        text
    });
    print!("{}", rows.concat());
}
