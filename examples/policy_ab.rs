//! Measures experimental AI behaviours (`ai::exp` flags): the deck played with each set of
//! flags against itself with none, on the same games (same opponents, seats and
//! shuffles), so only that seat's play differs. Win-rate points, against the peer field
//! and the data folder's next table, weighted as the optimiser does.
//!
//! `cargo run --release --example policy_ab -- <data dir> <deck file> <games> <flags>...`
//! `SEED=<n>` plays another set of games. (`MSH_AI_EXP=<flags>` turns a behaviour on for every seat, the opponents included.)
//! `OPP=league` seats the deck with the other decks of `league_data/decks` instead (three drawn
//! at random each game; run from the repo root). Use it for every league deck but Brom's: since
//! SIM 72 rebuilt them they win 0.2-2% against the peer field, where a rule's effect and its error
//! both shrink to nothing, so the usual blend shows about a third of the effect.
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::optimize::DEFAULT_TABLE_WEIGHT;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::lab::play_all;
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.sim_values = msh_deckbuilder::playtest::simvalues::SimValues::load(&dir);
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let games: u32 = a[2].parse().expect("games");
    let flags: Vec<u128> = a[3..].iter().map(|f| f.parse().expect("flags")).collect();
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    // `SEED=<n>`: another set of games (to confirm a result on fresh ones).
    let seed: u64 = std::env::var("SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4_242_001);
    let table = msh_deckbuilder::table::Table::load(&dir);
    let gauntlets = match std::env::var("OPP").as_deref() {
        Ok("league") => vec![("league", league(&deck, &db))],
        Ok(o) => panic!("OPP={o}: only `league` is known"),
        Err(_) => vec![
            ("table", msh_deckbuilder::table::gauntlet(&table, &db)),
            (
                "peer field",
                msh_deckbuilder::table::peer_field(&db, &rules),
            ),
        ],
    };
    let base = Prepared::new(&deck, &db);
    let mut preps = vec![base.with_swaps(&[])];
    for &f in &flags {
        let mut p = base.with_swaps(&[]);
        p.ai_flags = f;
        preps.push(p);
    }
    let refs: Vec<&Prepared> = preps.iter().collect();
    let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let mut res = Vec::new();
    for (name, g) in &gauntlets {
        if g.is_empty() {
            continue;
        }
        let o = play_all(&refs, g, &rules, games, seed, &done, &cancel);
        println!(
            "{} ({} games): base win rate {:.2}%",
            name,
            games,
            o.win_rate(0) * 100.0
        );
        if o.win_rate(0) < 0.05 {
            println!("  (too few wins to show what the flags do there: for a league deck use OPP=league)");
        }
        res.push((*name, o));
    }
    for (k, f) in flags.iter().enumerate() {
        let i = k + 1;
        let parts: Vec<String> = res
            .iter()
            .map(|(n, o)| {
                let m = o.diff(i, 0);
                format!("{} {:+.3} ± {:.3}", n, m.gain * 100.0, m.stderr * 100.0)
            })
            .collect();
        // Weighted as the optimiser weighs the table against the peer field.
        let w = if res.len() == 2 {
            DEFAULT_TABLE_WEIGHT
        } else {
            1.0
        };
        let (mut g, mut v) = (0.0, 0.0);
        for (j, (_, o)) in res.iter().enumerate() {
            let m = o.diff(i, 0);
            let wt = if res.len() == 2 {
                if j == 0 { w } else { 1.0 - w }
            } else {
                1.0
            };
            g += wt * m.gain;
            v += (wt * m.stderr).powi(2);
        }
        println!(
            "flags {}: {:+.3} ± {:.3} win-rate pts  ({})",
            f,
            g * 100.0,
            v.sqrt() * 100.0,
            parts.join(", ")
        );
    }
}

/// The league's decks without `deck` (by commander); of Brom's lists, the one for the next session.
fn league(deck: &Deck, db: &CardDb) -> Vec<Prepared> {
    let mut files: Vec<_> = std::fs::read_dir("league_data/decks")
        .expect("league_data/decks (run from the repo root)")
        .map(|e| e.unwrap().path())
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy();
            n.ends_with(".txt") && (!n.starts_with("Brom") || n.contains("Dec 17"))
        })
        .collect();
    files.sort();
    files
        .iter()
        .map(|f| Deck::load(f, db).expect("league deck"))
        .filter(|d| d.commander != deck.commander)
        .map(|d| Prepared::new(&d, db))
        .collect()
}
