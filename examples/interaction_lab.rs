//! The card-interaction optimiser (`interact`) on one commander: auto-builds it from the data
//! folder's pool, runs design-model-search-confirm rounds, and with a tested deck judges the
//! auto-build and the optimised deck against it on the builder gate's games.
//!
//! `cargo run --release --example interaction_lab -- <data dir> <commander | tested deck file> [rounds]`
//!
//! Env: `IX_VARIANTS`, `IX_SWAPS`, `IX_BENCH`, `IX_GAMES`, `IX_CONFIRM`, `IX_SEED` (the
//! `interact::Plan`), `IX_GATE_GAMES` (games for the gate comparison, default 8000),
//! `IX_KAPPA` (the search's lower bound), `IX_OBS=<file>` (append every observation: commander, round, gain, se, cards out, cards
//! in - data for a model across commanders), `IX_REFINE=1` (start from the value-refined
//! auto-build; `IX_REFINE=app`: the app's whole refine stage), `IX_THOROUGH=1` (also judge the
//! app's thorough playtest optimiser from the same start; `IX_THOROUGH_BUDGET=<n|web>` with the
//! app's budget), `IX_APP=quick` (0 rounds: the optimised deck is the app's quick optimiser's,
//! `IX_APP_BUDGET`), `IX_DECK=<file>` (start from this deck instead), `IX_RACE=<plans>` (also
//! judge `race::optimize`'s decks from the same start, one per comma-separated plan: `full` and
//! `small` as the app runs them, or a number of deck-games).
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::interact::{Obs, Plan, design_for, finish, measure, variants};
use msh_deckbuilder::lab::Progress;
use msh_deckbuilder::optimize::{Opponents, compare};

fn env<T: std::str::FromStr>(k: &str, d: T) -> T {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

/// The web app's budget for `effort` (`lab::budget_games` at `WEB_BUDGET_CORES`).
fn web_budget(effort: msh_deckbuilder::lab::Effort) -> usize {
    (effort.budget_minutes()
        * 60.0
        * msh_deckbuilder::lab::DECK_GAMES_PER_CORE_SECOND
        * msh_deckbuilder::lab::WEB_BUDGET_CORES) as usize
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let rounds: usize = a.get(2).and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let mut coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let standard = Opponents::standard(&dir, &db, &rules);
    // `IX_HOLDOUT=1`: the search plays the table and half the peer field (even decks); the
    // other half, and the built-in test gauntlet, are kept for judging the result only.
    let holdout = std::env::var_os("IX_HOLDOUT").is_some();
    let half = |odd: usize| -> Vec<msh_deckbuilder::playtest::Prepared> {
        standard
            .league
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == odd)
            .map(|(_, p)| p.with_swaps(&[]))
            .collect()
    };
    let opp = if holdout {
        Opponents {
            table: standard.table.iter().map(|p| p.with_swaps(&[])).collect(),
            league: half(0),
            table_weight: standard.table_weight,
        }
    } else {
        Opponents {
            table: standard.table.iter().map(|p| p.with_swaps(&[])).collect(),
            league: standard.league.iter().map(|p| p.with_swaps(&[])).collect(),
            table_weight: standard.table_weight,
        }
    };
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
        kappa: env("IX_KAPPA", def.kappa),
    };
    let t0 = std::time::Instant::now();
    let (built, _, _) =
        msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None);
    let mut start = built.clone();
    if let Ok(f) = std::env::var("IX_DECK") {
        start = Deck::load(std::path::Path::new(&f), &db).expect("IX_DECK");
    } else if std::env::var_os("IX_REFINE").is_some() {
        // The app's refine stage, stopped after `IX_REFINE_SECS` (default 3,600 s): on some
        // realistic pools it runs for hours (Kykar and Black Panther, bench seed 701).
        // `IX_REFINE_BUDGET=1`: with the app's time budget for refine (PR 135), as the app runs it today.
        let rp = std::sync::Arc::new(if std::env::var_os("IX_REFINE_BUDGET").is_some() {
            Progress::for_effort(msh_deckbuilder::lab::Effort::REFINE, 1)
        } else {
            Progress::new()
        });
        let limit: u64 = env("IX_REFINE_SECS", 3600);
        let watch = rp.clone();
        std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let mut last = 0;
            while t.elapsed().as_secs() < limit {
                std::thread::sleep(std::time::Duration::from_secs(10));
                let d = watch.done.load(std::sync::atomic::Ordering::Relaxed);
                if std::env::var_os("IX_VERBOSE").is_some() {
                    eprintln!("refine: {} deck-games ({} in 10 s)", d, d - last);
                }
                last = d;
            }
            watch
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
        });
        // `IX_REFINE=app`: exactly the app's auto-build refine (`builder_gate --refine`): the
        // value refine, or when it nominates nothing the swap search at refine effort.
        let nominated =
            msh_deckbuilder::optimize::value_refine(&built, &db, &coll, &rules, &opp, 6000, &rp)
                .filter(|r| !r.steps.is_empty());
        let rep =
            if nominated.is_some() || std::env::var("IX_REFINE").ok().as_deref() != Some("app") {
                nominated
            } else {
                msh_deckbuilder::optimize::optimize(
                    &cmd,
                    &built,
                    &db,
                    &coll,
                    &rules,
                    &opp,
                    msh_deckbuilder::lab::Effort::REFINE,
                    2,
                    &rp,
                )
            };
        if let Some(r) = rep {
            if r.final_gain.is_some_and(|g| g.score.z() >= 2.0) {
                start = r.best;
            }
        }
        let stopped = rp.cancel.load(std::sync::atomic::Ordering::Relaxed);
        println!(
            "refine stage: {:.0} s, {}",
            t0.elapsed().as_secs_f32(),
            if stopped {
                "stopped at the time limit (start = the plain auto-build)"
            } else if start.cards != built.cards {
                "changed the auto-build"
            } else {
                "no change"
            }
        );
    }
    let progress = Progress::new();
    let mut deck = start.clone();
    // `IX_JUDGE=<deck file>` (with `IX_DECK=<start file>`): judge that deck against the start
    // without searching (to re-judge saved decks).
    let judge_only = std::env::var("IX_JUDGE").ok();
    if let Some(f) = &judge_only {
        deck = Deck::load(std::path::Path::new(f), &db).expect("IX_JUDGE deck");
    }
    let rounds = if judge_only.is_some() { 0 } else { rounds };
    // `IX_APP=quick` (with 0 rounds): the optimised deck is the Optimise tab's quick optimiser's
    // (`optimize::run_job`) at `IX_APP_BUDGET` deck-games (default: the web app's budget, a
    // 4-core desktop's 3 minutes), kept when its final check holds at z >= 2 (as the thorough arm).
    if let Some(e) = std::env::var("IX_APP").ok().filter(|_| judge_only.is_none()) {
        let effort = msh_deckbuilder::lab::Effort::parse(&e).expect("IX_APP effort");
        let ap = Progress::new();
        ap.set_budget(env("IX_APP_BUDGET", web_budget(effort)));
        let t = std::time::Instant::now();
        let res = msh_deckbuilder::optimize::run_job(
            &cmd, &start, &db, &coll, &rules, &opp, false, &[], effort, false, &ap,
        );
        let kept = match res {
            msh_deckbuilder::optimize::JobResult::Opt(Some(r))
                if r.final_gain.is_some_and(|g| g.score.z() >= 2.0) =>
            {
                deck = r.best;
                true
            }
            _ => false,
        };
        println!(
            "app {} optimiser: {:.0} s, {} deck-games (budget {}), {}",
            e,
            t.elapsed().as_secs_f32(),
            ap.done.load(std::sync::atomic::Ordering::Relaxed),
            ap.budget.load(std::sync::atomic::Ordering::Relaxed),
            if kept { "changed the start" } else { "no change" }
        );
    }
    for r in 0..rounds {
        let t = std::time::Instant::now();
        let mut design = design_for(&deck, &db, &coll, &rules, plan.bench);
        // `IX_BENCH_FROM=<deck file>` (diagnostic): the features are exactly the cards the two
        // decks don't share, to split the gap between them by card and by pair.
        if let Ok(f) = std::env::var("IX_BENCH_FROM") {
            let other = Deck::load(std::path::Path::new(&f), &db).expect("IX_BENCH_FROM");
            let keep = |n: &String, a: &Deck, b: &Deck| {
                a.count_of(n) > b.count_of(n) && db.get(n).is_some_and(|c| !c.is_land())
            };
            let mut cards: Vec<String> = deck
                .cards
                .keys()
                .filter(|n| keep(n, &deck, &other))
                .cloned()
                .collect();
            let n_in = cards.len();
            cards.extend(
                other
                    .cards
                    .keys()
                    .filter(|n| keep(n, &other, &deck))
                    .cloned(),
            );
            design = msh_deckbuilder::interact::Design::spells(cards, n_in);
        }
        let obs: Vec<Obs> = match std::env::var("IX_OBS_IN").ok().filter(|_| r == 0) {
            // Observations measured elsewhere (`IX_SHARD` jobs) for this deck's design.
            Some(files) => load_obs(&files, &cmd.name, &design.cards),
            None => {
                let mut picks = variants(&design, &deck, &db, plan.variants, plan.swaps, plan.seed);
                let shard: Option<(usize, usize)> = std::env::var("IX_SHARD").ok().map(|v| {
                    let (i, n) = v.split_once('/').expect("IX_SHARD=i/n");
                    (i.parse().unwrap(), n.parse().unwrap())
                });
                if let Some((i, n)) = shard {
                    picks = picks
                        .into_iter()
                        .enumerate()
                        .filter(|(k, _)| k % n == i)
                        .map(|(_, p)| p)
                        .collect();
                }
                // Each shard on games of its own.
                let games_seed = (plan.seed ^ 0xD3).wrapping_add(
                    shard
                        .map_or(0, |(i, _)| i as u64 + 1)
                        .wrapping_mul(0xA5A5_0001),
                );
                let obs = measure(
                    &design, &deck, &picks, &db, &opp, &rules, plan.games, games_seed, &progress,
                );
                if shard.is_some() {
                    write_obs(&cmd.name, 1, &obs, &design.cards);
                    println!(
                        "shard measured {} variants in {:.0} s",
                        obs.len(),
                        t.elapsed().as_secs_f32()
                    );
                    return;
                }
                obs
            }
        };
        let res = finish(&deck, design, obs, &db, &opp, &rules, &plan, &progress);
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
            .filter(|&&i| !res.design.is_out(i))
            .take(6)
            .map(|&i| show(i))
            .collect();
        let weak: Vec<String> = idx
            .iter()
            .rev()
            .filter(|&&i| res.design.is_out(i))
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
                    if res.design.is_out(*i) { "out" } else { "in" },
                    res.design.cards[*i],
                    if res.design.is_out(*j) { "out" } else { "in" },
                    res.design.cards[*j]
                );
            }
        }
        if std::env::var_os("IX_OBS_IN").is_none() || r > 0 {
            write_obs(&cmd.name, r + 1, &res.obs, &res.design.cards);
        }
        let moved = res.deck.cards != deck.cards;
        deck = res.deck;
        plan.seed = plan.seed.wrapping_add(0x1000);
        if !moved {
            break;
        }
    }
    println!("optimiser took {:.0} s", t0.elapsed().as_secs_f32());
    // `IX_RACE=<plans>`: the one-card swap race from the same start, judged alongside.
    let mut raced: Vec<(String, Deck)> = Vec::new();
    let races = std::env::var("IX_RACE").unwrap_or_default();
    for name in races
        .split(',')
        .filter(|n| !n.is_empty() && judge_only.is_none())
    {
        let default = match name {
            "full" => msh_deckbuilder::race::Plan::default(),
            "small" => msh_deckbuilder::race::Plan::small(),
            games => msh_deckbuilder::race::Plan {
                games: games.parse().expect("IX_RACE"),
                ..Default::default()
            },
        };
        let race = msh_deckbuilder::race::Plan {
            seed: plan.seed,
            ..default
        };
        let r = msh_deckbuilder::race::optimize(
            &start,
            &db,
            &coll,
            &rules,
            &opp,
            &race,
            &Progress::new(),
        )
        .expect("not cancelled");
        println!("race {name} took {:.0} s\n{}", r.seconds, r.text());
        raced.push((format!("race {name}"), r.recommended().clone()));
    }
    // The decks are written before judging, so a crash while judging leaves them to
    // judge again.
    if let Ok(dirw) = std::env::var("IX_WRITE") {
        let _ = std::fs::create_dir_all(&dirw);
        let raced = raced.iter().map(|(n, d)| (n.as_str(), d));
        for (tag, d) in [("start", &start), ("optimised", &deck)]
            .into_iter()
            .chain(raced)
        {
            let mut text = format!("Commander\n1 {}\n\nDeck\n", cmd.name);
            for (n, k) in &d.cards {
                text += &format!("{} {}\n", k, n);
            }
            let _ = std::fs::write(format!("{}/{}.txt", dirw, tag), text);
        }
    }
    // Judging, on games of their own (`IX_GATE_SEED`): the optimised deck, the tested deck
    // and any `IX_REF` decks (comma-separated files: hand-built lists to measure against),
    // each against the start, paired where they differ by swaps. 95% intervals are ±1.96 se
    // of the per-game paired difference.
    let gate_games: u32 = env("IX_GATE_GAMES", 8000);
    let gate_seed: u64 = env("IX_GATE_SEED", 0x6A7Eu64);
    let mut judged: Vec<(String, Deck)> = vec![("optimised".into(), deck.clone())];
    judged.extend(raced);
    // `IX_THOROUGH=1`: the app's existing playtest optimiser at its thorough effort (4
    // rounds) from the same start, judged alongside as the method to beat.
    if std::env::var_os("IX_THOROUGH").is_some() {
        let t = std::time::Instant::now();
        // Capped like the refine stage (`IX_THOROUGH_SECS`, default 2,400 s): a run that hits
        // the cap is reported, not dropped.
        let tp = std::sync::Arc::new(Progress::new());
        // `IX_THOROUGH_BUDGET=<deck-games>` (`web`: the web app's): with the app's time budget.
        if let Ok(b) = std::env::var("IX_THOROUGH_BUDGET") {
            tp.set_budget(if b == "web" {
                web_budget(msh_deckbuilder::lab::Effort::THOROUGH)
            } else {
                b.parse().expect("IX_THOROUGH_BUDGET")
            });
        }
        let limit: u64 = env("IX_THOROUGH_SECS", 2400);
        let watch = tp.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(limit));
            watch
                .cancel
                .store(true, std::sync::atomic::Ordering::Relaxed);
        });
        let res = msh_deckbuilder::optimize::optimize(
            &cmd,
            &start,
            &db,
            &coll,
            &rules,
            &opp,
            msh_deckbuilder::lab::Effort::THOROUGH,
            4,
            &tp,
        );
        if res.is_none() {
            println!(
                "thorough swap search: stopped at the time limit ({} s)",
                limit
            );
        }
        if let Some(r) = res {
            let kept = r.final_gain.is_some_and(|g| g.score.z() >= 2.0);
            println!(
                "thorough swap search: {:.0} s, {} deck-games, {}",
                t.elapsed().as_secs_f32(),
                tp.done.load(std::sync::atomic::Ordering::Relaxed),
                if kept {
                    "changed the start"
                } else {
                    "no change"
                }
            );
            if kept {
                judged.push(("thorough swap search".into(), r.best));
            }
        }
    }
    if built.cards != start.cards && std::env::var_os("IX_DECK").is_none() {
        judged.push(("auto-build".into(), built.clone()));
    }
    if let Some(g) = &golden {
        judged.push(("tested deck".into(), g.clone()));
    }
    if let Ok(refs) = std::env::var("IX_REF") {
        for f in refs.split(',') {
            let d = Deck::load(std::path::Path::new(f), &db).expect("IX_REF deck");
            judged.push((format!("reference {}", f), d));
        }
    }
    let decks: Vec<Deck> = judged.iter().map(|(_, d)| d.clone()).collect();
    let none = Vec::new;
    let mut sets: Vec<(&str, Opponents)> = vec![(
        "search opponents",
        Opponents {
            table: opp.table.iter().map(|p| p.with_swaps(&[])).collect(),
            league: opp.league.iter().map(|p| p.with_swaps(&[])).collect(),
            table_weight: opp.table_weight,
        },
    )];
    if holdout {
        sets.push((
            "held-out peer half",
            Opponents {
                table: none(),
                league: half(1),
                table_weight: 0.0,
            },
        ));
        sets.push((
            "built-in test gauntlet",
            Opponents {
                table: none(),
                league: msh_deckbuilder::ranking::TestBed::new(&db, &rules).gauntlet,
                table_weight: 0.0,
            },
        ));
    }
    for (label, o) in &sets {
        let gains = compare(
            &start,
            &decks,
            &db,
            o,
            &rules,
            gate_games,
            gate_seed,
            &Progress::new(),
        );
        for ((name, _), x) in judged.iter().zip(&gains) {
            let part = |m: Option<msh_deckbuilder::playtest::lab::Measure>| {
                m.map_or("-".to_string(), |m| {
                    format!("{:+.2} ± {:.2}", m.gain * 100.0, m.stderr * 100.0)
                })
            };
            println!(
                "judged [{}] {} vs start: {:+.2} ± {:.2} (table {}, league {}; {} games per set)",
                label,
                name,
                x.score.gain * 100.0,
                x.score.stderr * 100.0,
                part(x.table),
                part(x.league),
                gate_games
            );
        }
    }
    let mut out = String::new();
    for (n, k) in &deck.cards {
        out += &format!("{} {}\n", k, n);
    }
    println!("final deck ({}):\n{}", cmd.name, out);
}

/// Appends observations to `IX_OBS` (commander, round, gain, se, cards out, cards in).
fn write_obs(cmd: &str, round: usize, obs: &[Obs], cards: &[String]) {
    let Ok(f) = std::env::var("IX_OBS") else {
        return;
    };
    let names = |v: &[usize]| {
        v.iter()
            .map(|&i| cards[i].clone())
            .collect::<Vec<_>>()
            .join(";")
    };
    let mut s = String::new();
    for o in obs {
        s += &format!(
            "{}\t{}\t{:.3}\t{:.3}\t{}\t{}\n",
            cmd,
            round,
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

/// Round-1 observations of `cmd` from comma-separated `IX_OBS` files, as indices into
/// `cards` (rows naming a card outside the design are skipped).
fn load_obs(files: &str, cmd: &str, cards: &[String]) -> Vec<Obs> {
    let mut out = Vec::new();
    let mut skipped = 0;
    let idx = |n: &str| cards.iter().position(|c| c == n);
    for f in files.split(',') {
        let text = std::fs::read_to_string(f).expect("IX_OBS_IN file");
        for line in text.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() < 6 || p[0] != cmd || p[1] != "1" {
                continue;
            }
            let list = |s: &str| -> Option<Vec<usize>> {
                s.split(';').filter(|x| !x.is_empty()).map(idx).collect()
            };
            match (list(p[4]), list(p[5])) {
                (Some(o), Some(a)) => out.push(Obs {
                    out: o,
                    add: a,
                    gain: p[2].parse().unwrap(),
                    se: p[3].parse().unwrap(),
                }),
                _ => skipped += 1,
            }
        }
    }
    eprintln!("loaded {} observations ({} skipped)", out.len(), skipped);
    out
}
