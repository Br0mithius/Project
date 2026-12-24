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
//! `... -- cards|lands|spells <data dir> <deck file> <deals> <seed> [table]`: each deal played with
//! the best choice (by the bot's estimate) that keeps one random nonland card and with the best
//! that puts it down; or with the best that keep exactly 0, 1, 2, ... lands (or spells other than
//! rocks). One row a deal: the card, or rocks in the ten and how many; then won?, for each choice.
//!
//! `... -- rule <data dir> <deck file> <deals> <seed> [table] --great <names;...> --good <names;...>`:
//! `ab` with a rule for a person in the digger's place: up to four lands (three with a rock), those
//! that make the most colours first; every rock; the great spells; good ones up to three spells.
//!
//! `... -- rocks <data dir> <deck file> <deals> <seed> [table] --great ... --good ... --rocks
//! <names;...>`: tens with two or more mana rocks, by the rule for a person: every rock kept, the
//! weakest put down (the last by `--rocks`), only the best kept. One row a deal: the rocks, best
//! first, and won? for each. `--only <names;...>`: just the tens with exactly these.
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
    let seed: u64 = a[if a[0] == "tens" { 6 } else { 4 }].parse().expect("seed");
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
    if ["ab", "rule", "rocks"].contains(&a[0].as_str()) {
        let n: u64 = a[3].parse().expect("deals");
        let listed = |f: &str| -> Vec<String> {
            at(f).map_or(Vec::new(), |i| a[i + 1].split(';').map(|x| x.trim().to_string()).collect())
        };
        let (great, good) = (listed("--great"), listed("--good"));
        for x in great.iter().chain(&good) {
            assert!(hero.cards.iter().any(|c| c.name == *x), "{x} isn't in the deck");
        }
        let person = |first: &[u16]| -> Vec<usize> {
            let card = |i: usize| &hero.cards[first[i] as usize];
            let kind = |i: usize| dig::kind(card(i)).0;
            let colours = |i: usize| if card(i).mana_identity { 5 } else { (card(i).produces & 31).count_ones() };
            let all = 0..first.len();
            let rocks: Vec<usize> = all.clone().filter(|&i| kind(i) == 1).collect();
            let mut lands: Vec<usize> = all.clone().filter(|&i| kind(i) == 0).collect();
            lands.sort_by_key(|&i| std::cmp::Reverse(colours(i)));
            lands.truncate(if rocks.is_empty() { 4 } else { 3 });
            let from = |v: &[String]| -> Vec<usize> {
                let mut c: Vec<usize> = all.clone().filter(|&i| kind(i) == 2 && v.contains(&card(i).name)).collect();
                c.sort_by_key(|&i| v.iter().position(|n| *n == card(i).name));
                c
            };
            let mut spells = from(&great);
            spells.extend(from(&good));
            spells.truncate(3);
            let mut keep = [lands, rocks, spells].concat();
            keep.truncate(7);
            all.filter(|i| !keep.contains(i)).collect()
        };
        if a[0] == "rocks" {
            let order = listed("--rocks");
            let only = listed("--only");
            let rows = par(n, |i| {
                let mut rng = Rng::new((seed << 32) ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                let t = pick(&mut rng);
                let name = |c: u16| hero.cards[c as usize].name.as_str();
                let (first, rocks) = loop {
                    let first = deal(&mut rng);
                    let mut rocks: Vec<usize> =
                        (0..first.len()).filter(|&k| dig::kind(&hero.cards[first[k] as usize]).0 == 1).collect();
                    if rocks.len() >= 2 {
                        rocks.sort_by_key(|&k| order.iter().position(|x| x == name(first[k])).expect("a rock not in --rocks"));
                        if only.is_empty() || rocks.iter().map(|&k| name(first[k])).eq(only.iter().map(|x| x.as_str())) {
                            break (first, rocks);
                        }
                    }
                };
                let all = person(&first);
                let play = |more: &[usize]| {
                    let mut down = [&all[..], more].concat();
                    down.sort();
                    down.dedup();
                    bench(t, seed).game(i, &Opening::Dig { first: first.clone(), down }).wins
                };
                let names: Vec<&str> = rocks.iter().map(|&k| name(first[k])).collect();
                format!("{}\t{}\t{}\t{}\n", names.join("; "), play(&[]), play(&rocks[rocks.len() - 1..]), play(&rocks[1..]))
            });
            print!("{}", rows.concat());
            return;
        }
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
                if a[0] == "rule" { person(&first) } else { typical(4, false) },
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
    if a[0] != "tens" {
        let n: u64 = a[3].parse().expect("deals");
        let rows = par(n, |i| {
            let mut rng = Rng::new((seed << 32) ^ i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let t = pick(&mut rng);
            let first = deal(&mut rng);
            let kind = |k: usize| dig::kind(&hero.cards[first[k] as usize]).0;
            let count = |f: &dyn Fn(usize) -> bool| (0..first.len()).filter(|&k| f(k)).count();
            // Every choice, most promising first (`promising` stops when it has them all).
            let all = opening::promising(&hero, &rules, &first, usize::MAX);
            let b = bench(t, seed);
            let play = |down: &Vec<usize>| b.game(i, &Opening::Dig { first: first.clone(), down: down.clone() }).wins;
            if a[0] == "cards" {
                let own: Vec<usize> = (0..first.len()).filter(|&k| kind(k) != 0).collect();
                if own.is_empty() {
                    return String::new();
                }
                let c = own[(rng.next() >> 33) as usize % own.len()];
                let keep = play(all.iter().find(|d| !d.contains(&c)).unwrap());
                let down = play(all.iter().find(|d| d.contains(&c)).unwrap());
                let bot = all[0].contains(&c) as u8;
                return format!("{}\t{keep}\t{down}\t{bot}\t{}\n", hero.cards[first[c] as usize].name, count(&|k| kind(k) == 0));
            }
            let which = if a[0] == "lands" { 0 } else { 2 };
            let mut row = format!("{}\t{}", count(&|k| kind(k) == 0), count(&|k| kind(k) == 1));
            for n in 0..=count(&|k| kind(k) == which).min(6) {
                let d = all.iter().find(|d| count(&|k| kind(k) == which && !d.contains(&k)) == n).unwrap();
                row += &format!("\t{}", play(d));
            }
            row + "\n"
        });
        print!("{}", rows.concat());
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
