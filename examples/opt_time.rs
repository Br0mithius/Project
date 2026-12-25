//! Times the app's optimiser stages on a realistic league pool, as builder_bench builds it:
//! `opt_time <data dir> <commander> <bench seed> [refine|thorough|quick] [pool 0|1]`
//! (set `MSH_STAGE_LOG=1` for each stage's start time and game count; `OPT_BUDGET_MIN=<m>`:
//! the app's time budget, `m` minutes of this machine's cores; `OPT_OUT=<prefix>`: save the
//! start and best decks as `<prefix>_start.txt` and `<prefix>_best.txt`).
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::lab::{Effort, Progress};
use msh_deckbuilder::optimize::Opponents;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let cmd = db.get(&a[1]).expect("commander").clone();
    let bench_seed: u64 = a[2].parse().expect("seed");
    let which = a.get(3).map(String::as_str).unwrap_or("refine");
    let pool: u64 = a.get(4).map_or(0, |s| s.parse().expect("pool"));
    let seed = msh_deckbuilder::table::name_seed(&cmd.name)
        ^ (pool * 0x51ED)
        ^ bench_seed.wrapping_mul(0x9E3779B97F4A7C15);
    let coll = msh_deckbuilder::table::realistic_pool(&cmd, &db, 66, 14, seed);
    let opp = Opponents::standard(&dir, &db, &rules);
    let t = std::time::Instant::now();
    let (deck, _, _) = msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None);
    eprintln!("autobuild {:.1} s", t.elapsed().as_secs_f32());
    let p = Progress::new();
    if let Ok(m) = std::env::var("OPT_BUDGET_MIN") {
        p.set_budget(msh_deckbuilder::lab::budget_games(m.parse().expect("minutes")));
    }
    let t = std::time::Instant::now();
    let rep = match which {
        "refine" => msh_deckbuilder::optimize::value_refine(&deck, &db, &coll, &rules, &opp, 6000, &p)
            .filter(|r| !r.steps.is_empty())
            .or_else(|| {
                eprintln!("[{:.1} s, {} games] value_refine: nothing held, swap search", t.elapsed().as_secs_f32(), p.done.load(std::sync::atomic::Ordering::Relaxed));
                msh_deckbuilder::optimize::optimize(&cmd, &deck, &db, &coll, &rules, &opp, Effort::REFINE, 2, &p)
            }),
        w => {
            let e = Effort::parse(w).expect("effort");
            let rounds = if e == Effort::THOROUGH { 4 } else { 2 };
            msh_deckbuilder::optimize::optimize(&cmd, &deck, &db, &coll, &rules, &opp, e, rounds, &p)
        }
    };
    let secs = t.elapsed().as_secs_f32();
    if let Ok(prefix) = std::env::var("OPT_OUT") {
        deck.save(std::path::Path::new(&format!("{prefix}_start.txt"))).expect("save");
        let best = rep.as_ref().map_or(deck.clone(), |r| r.recommended().clone());
        best.save(std::path::Path::new(&format!("{prefix}_best.txt"))).expect("save");
    }
    if let Some(r) = &rep {
        for n in &r.notes {
            eprintln!("note: {n}");
        }
    }
    let games = p.done.load(std::sync::atomic::Ordering::Relaxed);
    println!(
        "{} {} seed {} {}: {:.0} s, {} deck-games ({:.0}/s), {} steps",
        cmd.name, which, bench_seed, pool, secs, games, games as f32 / secs,
        rep.map_or(0, |r| r.steps.len())
    );
}
