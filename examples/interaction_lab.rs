//! The card-interaction optimiser (`interact`) on one commander: auto-builds it from the data
//! folder's pool, runs design-model-search-confirm rounds, and with a tested deck judges the
//! auto-build and the optimised deck against it on the builder gate's games.
//!
//! `cargo run --release --example interaction_lab -- <data dir> <commander | tested deck file> [rounds]`
//!
//! Env: `IX_VARIANTS`, `IX_SWAPS`, `IX_BENCH`, `IX_GAMES`, `IX_CONFIRM`, `IX_SEED` (the
//! `interact::Plan`), `IX_GATE_GAMES` (games for the gate comparison, default 8000),
//! `IX_OBS=<file>` (append every observation: commander, round, gain, se, cards out, cards
//! in - data for a model across commanders), `IX_REFINE=1` (start from the app's refined
//! auto-build, not the plain one), `IX_DECK=<file>` (start from this deck instead).
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::interact::{Plan, round};
use msh_deckbuilder::lab::Progress;
use msh_deckbuilder::optimize::{Opponents, compare};

fn env<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let rounds: usize = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let mut coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let opp = Opponents::standard(&dir, &db, &rules);
    let path = std::path::Path::new(&a[1]);
    let golden = path
        .is_file()
        .then(|| Deck::load(path, &db).expect("tested deck"));
    let cmd_name = golden
        .as_ref()
        .and_then(|g| g.commander.clone())
        .unwrap_or_else(|| a[1].clone());
    let cmd = db.get(&cmd_name).expect("commander card").clone();
    // `IX_POOL_SEED=<n>`: a realistic league pool for the commander, as `builder_bench`
    // builds them (`IX_POOL=<0|1>` picks its first or second pool), instead of the owner's.
    if let Ok(bs) = std::env::var("IX_POOL_SEED") {
        let bench_seed: u64 = bs.parse().expect("IX_POOL_SEED");
        let s: u64 = env("IX_POOL", 0);
        let seed = msh_deckbuilder::table::name_seed(&cmd.name)
            ^ (s * 0x51ED)
            ^ bench_seed.wrapping_mul(0x9E3779B97F4A7C15);
        coll = msh_deckbuilder::table::realistic_pool(&cmd, &db, 66, 14, seed);
    }
    let def = Plan::default();
    let mut plan = Plan {
        variants: env("IX_VARIANTS", def.variants),
        swaps: env("IX_SWAPS", def.swaps),
        bench: env("IX_BENCH", def.bench),
        games: env("IX_GAMES", def.games),
        confirm_games: env("IX_CONFIRM", def.confirm_games),
        seed: env("IX_SEED", def.seed),
    };
    let t0 = std::time::Instant::now();
    let (built, _, _) =
        msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None);
    let mut start = built.clone();
    if let Ok(f) = std::env::var("IX_DECK") {
        start = Deck::load(std::path::Path::new(&f), &db).expect("IX_DECK");
    } else if std::env::var_os("IX_REFINE").is_some() {
        if let Some(r) = msh_deckbuilder::optimize::value_refine(
            &built,
            &db,
            &coll,
            &rules,
            &opp,
            6000,
            &Progress::new(),
        ) {
            if r.final_gain.is_some_and(|g| g.score.z() >= 2.0) {
                start = r.best;
            }
        }
        eprintln!("refined start in {:.0} s", t0.elapsed().as_secs_f32());
    }
    let progress = Progress::new();
    let mut deck = start.clone();
    for r in 0..rounds {
        let t = std::time::Instant::now();
        let res = round(&deck, &db, &coll, &rules, &opp, &plan, &progress);
        println!(
            "== {} round {} ({:.0} s)",
            cmd.name,
            r + 1,
            t.elapsed().as_secs_f32()
        );
        print!("{}", res.report());
        let singles = res.model.singles(&res.design);
        let mut idx: Vec<usize> = (0..singles.len()).collect();
        idx.sort_by(|x, y| singles[*y].partial_cmp(&singles[*x]).unwrap());
        let show = |i: usize| format!("{} {:+.2}", res.design.cards[i], singles[i]);
        let bench: Vec<String> = idx
            .iter()
            .filter(|&&i| i >= res.design.n_in)
            .take(6)
            .map(|&i| show(i))
            .collect();
        let weak: Vec<String> = idx
            .iter()
            .rev()
            .filter(|&&i| i < res.design.n_in)
            .take(6)
            .map(|&i| show(i))
            .collect();
        println!("  best bench cards (model): {}", bench.join("; "));
        println!("  weakest deck cards (model): {}", weak.join("; "));
        if res.model.gamma > 0.0 {
            let n = res.design.cards.len();
            let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
            for i in 0..n {
                for j in i + 1..n {
                    pairs.push((res.model.pair(&res.design, i, j), i, j));
                }
            }
            pairs.sort_by(|x, y| y.0.abs().partial_cmp(&x.0.abs()).unwrap());
            for (v, i, j) in pairs.iter().take(8) {
                println!(
                    "  pair {:+.2}: {} {} + {} {}",
                    v,
                    if *i < res.design.n_in { "out" } else { "in" },
                    res.design.cards[*i],
                    if *j < res.design.n_in { "out" } else { "in" },
                    res.design.cards[*j]
                );
            }
        }
        if let Ok(f) = std::env::var("IX_OBS") {
            let mut s = String::new();
            for o in &res.obs {
                let names = |v: &[usize]| {
                    v.iter()
                        .map(|&i| res.design.cards[i].clone())
                        .collect::<Vec<_>>()
                        .join(";")
                };
                s += &format!(
                    "{}\t{}\t{:.3}\t{:.3}\t{}\t{}\n",
                    cmd.name,
                    r + 1,
                    o.gain,
                    o.se,
                    names(&o.out),
                    names(&o.add)
                );
            }
            use std::io::Write;
            if let Ok(mut fh) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&f)
            {
                let _ = fh.write_all(s.as_bytes());
            }
        }
        let moved = res.deck.cards != deck.cards;
        deck = res.deck;
        plan.seed = plan.seed.wrapping_add(0x1000);
        if !moved {
            break;
        }
    }
    println!("optimiser took {:.0} s", t0.elapsed().as_secs_f32());
    let gate_games: u32 = env("IX_GATE_GAMES", 8000);
    if let Some(g) = golden {
        let gains = compare(
            &g,
            &[built.clone(), start.clone(), deck.clone()],
            &db,
            &opp,
            &rules,
            gate_games,
            env("IX_GATE_SEED", 0x6A7Eu64),
            &Progress::new(),
        );
        for (label, x) in ["auto-build", "start", "optimised"].iter().zip(&gains) {
            println!(
                "gap to the tested deck, {}: {:+.2} ± {:.2}",
                label,
                x.score.gain * 100.0,
                x.score.stderr * 100.0
            );
        }
    } else if deck.cards != start.cards {
        let x = compare(
            &start,
            std::slice::from_ref(&deck),
            &db,
            &opp,
            &rules,
            gate_games,
            env("IX_GATE_SEED", 0x6A7Eu64),
            &Progress::new(),
        )[0];
        println!(
            "optimised vs start on gate games: {:+.2} ± {:.2}",
            x.score.gain * 100.0,
            x.score.stderr * 100.0
        );
    }
    let mut out = String::new();
    for (n, k) in &deck.cards {
        out += &format!("{} {}\n", k, n);
    }
    println!("final deck ({}):\n{}", cmd.name, out);
}
