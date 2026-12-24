//! One seat with each set of `ai::exp` flags against itself with none, on the same games:
//! `flag_ab <data dir> <games> <seed> <focus> <tables> <hero deck,hero deck,...> <flags>...`
//! `<tables>` is a mix file as `pod_compare --mix` reads it (each line its share of the games),
//! or a comma-separated list of deck files to draw opponents from. One line per hero and flag:
//! base win rate, gain and standard error in win-rate points.
//! `OPPONENT_FLAGS=<part of a deck's path>=<flags>` gives an opponent flags of its own.
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::lab::play_all;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.sim_values = msh_deckbuilder::playtest::simvalues::SimValues::load(dir);
    let (games, seed): (u32, u64) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let mut rules = msh_deckbuilder::league::app_rules(dir, None);
    rules.focus_us = a[3].parse().unwrap();
    let theirs: Option<(String, u128)> = std::env::var("OPPONENT_FLAGS").ok().map(|v| {
        let (name, f) = v.rsplit_once('=').expect("<deck>=<flags>");
        (name.into(), f.parse().expect("flags"))
    });
    let load = |f: &str| Prepared::new(&Deck::load(Path::new(f.trim()), &db).expect(f), &db);
    let opponent = |f: &str| {
        let mut d = load(f);
        if let Some((_, flags)) = theirs.as_ref().filter(|t| f.contains(&t.0)) {
            d.ai_flags = *flags;
        }
        d
    };
    let tables: Vec<(f64, Vec<String>)> = if a[4].ends_with(".tsv") {
        std::fs::read_to_string(&a[4])
            .unwrap()
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| {
                let mut t = l.split('\t');
                let w = t.next().unwrap().trim().parse().unwrap();
                (w, t.map(String::from).collect())
            })
            .collect()
    } else {
        vec![(1.0, a[4].split(',').map(String::from).collect())]
    };
    let total: f64 = tables.iter().map(|t| t.0).sum();
    let fields: Vec<(f64, Vec<Prepared>)> = tables
        .iter()
        .map(|(w, t)| (w / total, t.iter().map(|f| opponent(f)).collect()))
        .collect();
    let flags: Vec<u128> = a[6..].iter().map(|f| f.parse().expect("flags")).collect();
    for hero in a[5].split(',') {
        let base = load(hero);
        let mut preps = vec![base.with_swaps(&[])];
        for &f in &flags {
            let mut p = base.with_swaps(&[]);
            p.ai_flags = f;
            preps.push(p);
        }
        let refs: Vec<&Prepared> = preps.iter().collect();
        let mut sums = vec![(0.0f64, 0.0f64); refs.len()];
        for (k, (w, g)) in fields.iter().enumerate() {
            let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
            let n = ((games as f64 * w).round() as u32).max(1);
            let s = seed.wrapping_mul(1009).wrapping_add(k as u64);
            let o = play_all(&refs, g, &rules, n, s, &done, &cancel);
            sums[0].0 += w * o.win_rate(0) as f64;
            for i in 1..refs.len() {
                let m = o.diff(i, 0);
                sums[i].0 += w * m.gain as f64;
                sums[i].1 += (w * m.stderr as f64).powi(2);
            }
        }
        let name = Path::new(hero).file_stem().unwrap().to_string_lossy().into_owned();
        for (i, f) in flags.iter().enumerate() {
            let (g, v) = sums[i + 1];
            println!(
                "{name}\t{seed}\t{f}\t{:.2}\t{:+.3}\t{:.3}",
                sums[0].0 * 100.0,
                g * 100.0,
                v.sqrt() * 100.0
            );
        }
    }
}
