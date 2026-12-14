//! `deck_compare` against a fixed table: the opponents are deck files (your real pod), all of
//! them in every game, in shuffled seats:
//! `cargo run --release --example pod_compare -- <data dir> <games> [--focus K] [--seed N]
//! --opp <opponent deck>... --decks <deck file>...`
//!
//! `--mix <file>` instead of `--opp`: a probability mix of tables, one per line,
//! `weight<TAB>deck file<TAB>deck file...` (weights are normalised; `#` lines are notes). Each
//! table plays its share of the games (at least 1) on its own seed, and the results are combined
//! with those weights: win rate and paired gain are weighted means, the standard error
//! sqrt(sum w^2 se^2). For leagues that seat you at a table drawn by ranking (13 Dec, Brom: only
//! the top 2 and bottom 3 ranks are pinned; the middle shuffles), e.g.
//! research/tools/pods/brom_top_table.tsv.
//!
//! (deck_compare's notes follow.) Plays several saved decks on the same games (same opponents, seats and shuffles) and
//! prints each one's win rate and its paired difference from the first:
//! `cargo run --release --example deck_compare -- <data dir> <games> [--focus K] [--gseed N]
//! [--seed N] <deck file>...`
//! `--focus K`: every opponent weighs our seat K times as a target (like `lab focus`, K = 2.5).
//! `--focus-opp N` (with `--focus K`): the table's archenemy is opponent deck N instead (0 = the
//! first deck of each `--opp` list or mix line), weighed K times by the other players, us
//! included; `--focus 1` is no focus on anyone.
//! `--gseed N`: the simulated season the opponents come from (default 2026); `--seed N`: the
//! games' seed (default 20261029).
//!
//! A deck with the first one's commanders and size is played as the first deck with its
//! different cards swapped into the same library slots, so each game deals it the same
//! cards in the same places and only the swapped cards change; a deck loaded on its own
//! (the slots shift) shuffles differently, which roughly quadruples the noise of the
//! difference. Decks that can't be swapped that way are loaded on their own (marked).
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::compile::compile;
use msh_deckbuilder::playtest::{self, Prepared};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize};

/// `deck` as `base` with swaps (same commanders and size), or None.
fn swapped(base: &Deck, base_prep: &Prepared, deck: &Deck, db: &CardDb) -> Option<Prepared> {
    if base.commanders() != deck.commanders() {
        return None;
    }
    let canon = |d: &Deck| -> Option<BTreeMap<String, i64>> {
        let mut m = BTreeMap::new();
        for (n, &k) in &d.cards {
            *m.entry(db.get(n)?.name.clone()).or_insert(0) += k as i64;
        }
        Some(m)
    };
    let (a, b) = (canon(base)?, canon(deck)?);
    let mut out: Vec<&String> = Vec::new();
    let mut add: Vec<&String> = Vec::new();
    for n in a.keys().chain(b.keys()) {
        let d = b.get(n).copied().unwrap_or(0) - a.get(n).copied().unwrap_or(0);
        if d < 0 && !out.contains(&n) {
            out.extend(std::iter::repeat_n(n, (-d) as usize));
        } else if d > 0 && !add.contains(&n) {
            add.extend(std::iter::repeat_n(n, d as usize));
        }
    }
    if out.len() != add.len() {
        return None;
    }
    let swaps: Vec<(u16, _)> = out
        .iter()
        .zip(&add)
        .map(|(o, n)| Some((base_prep.card_index(o)?, compile(db.get(n)?))))
        .collect::<Option<_>>()?;
    Some(base_prep.with_swaps(&swaps))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&args[1]);
    let games: u32 = args[2].parse().expect("games");
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    let (mut gseed, mut seed) = (2026u64, 20261029u64);
    let mut files = Vec::new();
    let mut opp_files: Vec<String> = Vec::new();
    let mut mix_file: Option<String> = None;
    let mut into_opp = false;
    let mut k = 3;
    while k < args.len() {
        match args[k].as_str() {
            "--focus" => rules.focus_us = args[k + 1].parse().expect("focus"),
            "--focus-opp" => rules.focus_opp = Some(args[k + 1].parse().expect("focus-opp")),
            "--gseed" => gseed = args[k + 1].parse().expect("gseed"),
            "--seed" => seed = args[k + 1].parse().expect("seed"),
            "--mix" => mix_file = Some(args[k + 1].clone()),
            "--opp" => {
                into_opp = true;
                k += 1;
                continue;
            }
            "--decks" => {
                into_opp = false;
                k += 1;
                continue;
            }
            _ if into_opp => {
                opp_files.push(args[k].clone());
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
    let loaded: Vec<Deck> = files
        .iter()
        .map(|f| Deck::load(std::path::Path::new(f), &db).unwrap())
        .collect();
    // Same size or it's no comparison: a short deck draws its best cards more often.
    for (f, d) in files.iter().zip(&loaded) {
        let n = d.total_count(&rules);
        if n != rules.deck_size {
            eprintln!(
                "{} has {} cards, not {}: fix it before comparing.",
                f, n, rules.deck_size
            );
            std::process::exit(2);
        }
    }
    let base = Prepared::new(&loaded[0], &db);
    let mut paired = vec![true];
    let mut decks = vec![base.with_swaps(&[])];
    for d in &loaded[1..] {
        match swapped(&loaded[0], &base, d, &db) {
            Some(p) => decks.push(p),
            None => {
                paired.push(false);
                decks.push(Prepared::new(d, &db));
                continue;
            }
        }
        paired.push(true);
    }
    let _ = gseed;
    // One table (`--opp`) or a weighted mix (`--mix`).
    if mix_file.is_some() && !opp_files.is_empty() {
        eprintln!("give the opponents with --opp or --mix, not both");
        std::process::exit(2);
    }
    let tables: Vec<(f64, Vec<String>)> = match &mix_file {
        Some(f) => std::fs::read_to_string(f)
            .expect("mix file")
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
            .map(|l| {
                let mut p = l.split('\t');
                let w: f64 = p.next().unwrap().trim().parse().expect("weight");
                (w, p.map(|s| s.trim().to_string()).collect())
            })
            .collect(),
        None => vec![(1.0, opp_files.clone())],
    };
    assert!(
        !tables.is_empty() && tables.iter().all(|t| !t.1.is_empty()),
        "give the opponents with --opp or --mix"
    );
    let wsum: f64 = tables.iter().map(|t| t.0).sum();
    let refs: Vec<&Prepared> = decks.iter().collect();
    let n = files.len();
    let (mut wr, mut gain, mut var) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    for (t, (w, opps)) in tables.iter().enumerate() {
        let w = w / wsum;
        let gauntlet: Vec<Prepared> = opps
            .iter()
            .map(|f| Prepared::new(&Deck::load(std::path::Path::new(f), &db).unwrap(), &db))
            .collect();
        let g = if tables.len() == 1 {
            games
        } else {
            ((games as f64 * w).round() as u32).max(1)
        };
        let o = playtest::lab::play_all(
            &refs,
            &gauntlet,
            &rules,
            g,
            seed.wrapping_add(t as u64 * 7919),
            &AtomicUsize::new(0),
            &AtomicBool::new(false),
        );
        if tables.len() > 1 {
            eprintln!("table {} (weight {:.3}, {} games): {}", t, w, g, opps.join(", "));
        }
        for i in 0..n {
            let d = o.diff(i, 0);
            wr[i] += w * o.win_rate(i) as f64;
            gain[i] += w * d.gain as f64;
            var[i] += w * w * (d.stderr as f64).powi(2);
        }
    }
    let focus_on = match rules.focus_opp {
        Some(n) => format!(" on opponent deck {}", n),
        None => String::new(),
    };
    match &mix_file {
        Some(f) => println!(
            "{} games each vs a mix of {} tables ({}), focus {}{}, seed {}",
            games,
            tables.len(),
            f,
            rules.focus_us,
            focus_on,
            seed
        ),
        None => println!(
            "{} games each vs a fixed table of {} decks, focus {}{}, seed {}",
            games,
            opp_files.len(),
            rules.focus_us,
            focus_on,
            seed
        ),
    }
    for (i, f) in files.iter().enumerate() {
        println!(
            "{:>6.2}%  {:+.2} ± {:.2} vs the first  {}{}",
            wr[i] * 100.0,
            gain[i] * 100.0,
            var[i].sqrt() * 100.0,
            f,
            if paired[i] {
                ""
            } else {
                "  (loaded on its own: not slot-paired)"
            }
        );
    }
}
