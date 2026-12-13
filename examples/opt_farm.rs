//! The Optimise tab's quick/thorough optimiser (`optimize::run_job`) split the way the web
//! app splits it over its workers (`playtest::lab::farm`), timed per phase: each phase
//! replays the job up to its next unplayed call and plays that call's games, one slice per
//! worker. Prints the phases, the busiest slice's time summed over phases (the wall time on
//! that many workers of this machine's speed), the replay share, and whether the answer is
//! the one the unsplit job gives.
//!
//! `cargo run --profile ci --example opt_farm -- <data dir> <deck file> <quick|thorough|refine>
//!  <budget deck-games, 0 = none> <slices, 0 = unsplit only> [check]` (`check`: also run it
//!  unsplit and compare)
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::lab::{Effort, Progress};
use msh_deckbuilder::optimize::{DEFAULT_TABLE_WEIGHT, JobResult, Opponents};
use msh_deckbuilder::playtest::lab::farm;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let cmd = db
        .get(deck.commander.as_deref().expect("commander"))
        .unwrap()
        .clone();
    // As the web worker builds them (`webjobs`, Job::Opt).
    let opp = Opponents {
        table: msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db),
        league: msh_deckbuilder::table::peer_field(&db, &rules),
        table_weight: DEFAULT_TABLE_WEIGHT,
    };
    let (effort, refine) = match a[2].as_str() {
        "refine" => (Effort::REFINE, true),
        e => (Effort::parse(e).expect("effort"), false),
    };
    let budget: usize = a[3].parse().expect("budget");
    let slices: usize = a[4].parse().expect("slices");
    let check = a.get(5).is_some_and(|s| s == "check");
    let go = || {
        let p = Progress::new();
        p.set_budget(budget);
        let r = msh_deckbuilder::optimize::run_job(
            &cmd,
            &deck,
            &db,
            &coll,
            &rules,
            &opp,
            false,
            &[],
            effort,
            refine,
            &p,
        );
        (r, p.done.load(Relaxed))
    };
    // 0 slices: the unsplit job only (as the desktop runs it), timed.
    if slices == 0 {
        let t = Instant::now();
        let (r, done) = go();
        println!("unsplit: {:.0} s, {} deck-games", t.elapsed().as_secs_f64(), done);
        if let JobResult::Opt(Some(r)) = &r {
            for n in &r.notes {
                println!("note: {n}");
            }
            for l in msh_deckbuilder::optimize::differences(&r.start, &r.best) {
                println!("{l}");
            }
        }
        return;
    }
    let t0 = Instant::now();
    // `OPT_FARM_MEMO=<file>`: start from (and save) the phases' outcomes, to time replays.
    let memo_file = std::env::var("OPT_FARM_MEMO").ok();
    let mut memo: Vec<msh_deckbuilder::playtest::lab::Outcomes> = memo_file
        .as_ref()
        .and_then(|f| std::fs::read(f).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let (mut wall, mut replay) = (0.0f64, 0.0f64);
    let answer = loop {
        let mut parts = Vec::new();
        let mut answer = None;
        let mut slowest = 0.0f64;
        let mut fastest_replay = f64::MAX;
        for slice in 0..slices {
            let t = Instant::now();
            let (r, part) = farm::run(1, memo.clone(), slice, slices, go);
            let s = t.elapsed().as_secs_f64();
            slowest = slowest.max(s);
            match part {
                Some(p) => parts.push(p),
                None => {
                    answer = Some(r);
                    fastest_replay = fastest_replay.min(s);
                }
            }
        }
        wall += slowest;
        if let Some(r) = answer {
            replay += fastest_replay;
            break r;
        }
        let (decks, games) = (parts[0].decks, parts[0].games);
        let m = farm::merge(&parts).expect("parts fit");
        eprintln!(
            "phase {:>3}: {games:>6} games x {decks} decks, busiest slice {slowest:>6.1} s",
            memo.len()
        );
        memo.push(m);
    };
    if let Some(f) = &memo_file {
        std::fs::write(f, serde_json::to_vec(&memo).expect("memo")).expect("save memo");
    }
    // The replay cost alone: the job with every call answered from the memo.
    let t = Instant::now();
    let _ = farm::run(1, memo.clone(), 0, slices, go);
    let full_replay = t.elapsed().as_secs_f64();
    println!(
        "{} {} budget {} on {} slices: {} phases, {} deck-games; wall {:.0} s on {} workers \
         (whole job {:.0} s here); last replay alone {:.1} s",
        cmd.name,
        a[2],
        budget,
        slices,
        memo.len(),
        answer.1,
        wall,
        slices,
        t0.elapsed().as_secs_f64(),
        full_replay
    );
    let _ = replay;
    let text = |r: &JobResult| match r {
        JobResult::Opt(Some(r)) => {
            let mut r = r.clone();
            r.seconds = 0.0;
            format!("{r:?}")
        }
        other => format!("{other:?}"),
    };
    if let JobResult::Opt(Some(r)) = &answer.0 {
        for l in msh_deckbuilder::optimize::differences(&r.start, &r.best) {
            println!("{l}");
        }
    }
    if check {
        let t = Instant::now();
        let direct = go();
        println!(
            "unsplit: {:.0} s, {} deck-games; same answer: {}",
            t.elapsed().as_secs_f64(),
            direct.1,
            text(&direct.0) == text(&answer.0) && direct.1 == answer.1
        );
    }
}
