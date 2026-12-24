//! The gate a deck-builder change must pass before it becomes the default:
//!
//! 1. the golden deck: auto-build from the data folder's pool (the golden deck's commander)
//!    against the playtest-tested best deck, on the standard referee - cards in common and
//!    the paired win-rate gap, which must be within `MAX_GAP` points;
//! 2. (run `builder_bench` for the panel: no worse on average.)
//!
//! `cargo run --release --example builder_gate -- <data dir> <golden deck file> <games> [variant]...`
//! Each variant (`analysis::BUILD_VARIANT` bits; 0 = the standard builder, always run) is
//! built and judged the same way.
use msh_deckbuilder::analysis::BUILD_VARIANT;
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::lab::Progress;
use msh_deckbuilder::optimize::{Opponents, compare};
use std::sync::atomic::Ordering;

/// How far behind the tested deck the auto-build may be (win-rate points).
const MAX_GAP: f32 = 0.5;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u32 = a[2].parse().expect("games");
    let mut variants: Vec<u32> = vec![0];
    variants.extend(a[3..].iter().filter_map(|v| v.parse::<u32>().ok()));
    // `MSH_QUOTAS=locks,answers,draw,ramp`: auto-build's minimum counts for this run
    // (the experiment `quota_lab` runs on the panel), e.g. a lower ramp minimum.
    if let Ok(q) = std::env::var("MSH_QUOTAS") {
        let v: Vec<u32> = q.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if let [l, a, d, r] = v[..] {
            msh_deckbuilder::cohesion::set_quota_counts(Some([l, a, d, r]), false);
            eprintln!("quota minimums: {:?}", [l, a, d, r]);
        }
    }
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let golden = Deck::load(std::path::Path::new(&a[1]), &db).expect("golden deck");
    let cmd = db
        .get(golden.commander.as_deref().expect("commander"))
        .expect("commander card")
        .clone();
    // `REF_VALUES=<data dir>`: the opponents' decks as that folder's card values make them
    // (the table's trade picks are slotted in by card score), so two values files under
    // test meet the same opponents.
    let ref_db = std::env::var("REF_VALUES").ok().map(|d| {
        let mut r = CardDb::load(&dir.join("cards.json")).expect("cards.json");
        r.attach_ratings(std::path::Path::new(&d));
        assert!(
            !r.sim_values.is_empty(),
            "REF_VALUES: no card values in {d}"
        );
        r
    });
    let referee = Opponents::standard(&dir, ref_db.as_ref().unwrap_or(&db), &rules);
    let builds: Vec<Deck> = variants
        .iter()
        .map(|&v| {
            BUILD_VARIANT.store(v, Ordering::Relaxed);
            let (d, _, _) =
                msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None);
            BUILD_VARIANT.store(0, Ordering::Relaxed);
            d
        })
        .collect();
    // `--refine` (as the app's auto-build does): the standard draft after a quick playtest
    // search, judged as variant 9999.
    let mut builds = builds;
    // `REFINE_VARIANTS=<bits>,...`: also refine the draft built with each of those variants,
    // the variant on during the refine stage too, judged as 10000 + bits (paired with 9999
    // on the same games).
    if a.iter().any(|x| x == "--refine") {
        let mut arms: Vec<u32> = vec![0];
        if let Ok(v) = std::env::var("REFINE_VARIANTS") {
            arms.extend(v.split(',').filter_map(|x| x.trim().parse::<u32>().ok()));
        }
        for rv in arms {
            BUILD_VARIANT.store(rv, Ordering::Relaxed);
            // GATE_START=<deck file>: refine that deck instead of the auto-build draft (planted
            // known-answer tests: the tested list with known good cards swapped out).
            let draft = match std::env::var("GATE_START") {
                Ok(f) => Deck::load(std::path::Path::new(&f), &db).expect("GATE_START deck"),
                Err(_) => {
                    msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None).0
                }
            };
            let t0 = std::time::Instant::now();
            // OPT_BUDGET_MIN=<m>: the app's time budget for refine (m minutes of this machine).
            let progress = Progress::new();
            if let Some(m) = std::env::var("OPT_BUDGET_MIN")
                .ok()
                .and_then(|v| v.parse().ok())
            {
                progress.set_budget(msh_deckbuilder::lab::budget_games(m));
            }
            let nominated = msh_deckbuilder::optimize::value_refine(
                &draft,
                &db,
                &coll,
                &rules,
                &referee,
                std::env::var("MSH_REFINE_GAMES")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(6000),
                &progress,
            )
            .filter(|r| !r.steps.is_empty());
            if let Some(r) = &nominated {
                for n in &r.notes {
                    eprintln!("  nominated: {}", n);
                }
            }
            let rep = if nominated.is_some() {
                nominated
            } else {
                msh_deckbuilder::optimize::optimize(
                    &cmd,
                    &draft,
                    &db,
                    &coll,
                    &rules,
                    &referee,
                    msh_deckbuilder::lab::Effort::REFINE,
                    2,
                    &progress,
                )
            };
            if std::env::var_os("GATE_LAB_TEXT").is_some() {
                if let Some(r) = &rep {
                    for n in &r.notes {
                        eprintln!("  [{}] {}", rv, n);
                    }
                    for st in &r.steps {
                        eprintln!("  [{}] step {:?}", rv, st);
                    }
                }
            }
            let refined = match rep {
                Some(r) if r.final_gain.is_some_and(|g| g.score.z() >= 2.0) => r.best,
                _ => draft.clone(),
            };
            BUILD_VARIANT.store(0, Ordering::Relaxed);
            eprintln!(
                "refine stage ({}) took {:.0} s",
                rv,
                t0.elapsed().as_secs_f32()
            );
            builds.push(refined);
            variants.push(if rv == 0 { 9999 } else { 10000 + rv });
        }
    }
    // GATE_SEED replicates the gate on other games (methodology audit, 12 Dec); GATE_SEEDS
    // (comma-separated) judges the same builds on several, without building again.
    let seeds: Vec<u64> = std::env::var("GATE_SEEDS")
        .or_else(|_| std::env::var("GATE_SEED"))
        .ok()
        .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
        .filter(|v: &Vec<u64>| !v.is_empty())
        .unwrap_or_else(|| vec![0x6A7E]);
    let mut pass = true;
    for &seed in &seeds {
        if seeds.len() > 1 {
            println!("gate seed {}", seed);
        }
        let gains = compare(
            &golden,
            &builds,
            &db,
            &referee,
            &rules,
            games,
            // GATE_SEED replicates the gate on other games (methodology audit, 12 Dec).
            seed,
            &Progress::new(),
        );
        let size: u32 = golden.cards.values().sum();
        let mut seed_pass = true;
        for ((v, d), g) in variants.iter().zip(&builds).zip(&gains) {
            let common: u32 = golden
                .cards
                .iter()
                .map(|(n, k)| (*k).min(d.count_of(n)))
                .sum();
            let (gap, se) = (g.score.gain * 100.0, g.score.stderr * 100.0);
            let ok = gap >= -MAX_GAP;
            if *v == 0 || *v == 9999 {
                seed_pass = ok;
            }
            println!(
                "variant {}: {} of {} cards in common, gap to the tested deck {:+.2} ± {:.2} pts -> {}",
                v,
                common,
                size,
                gap,
                se,
                if ok { "PASS" } else { "FAIL" }
            );
            let missing: Vec<String> = golden
                .cards
                .iter()
                .filter(|(n, k)| d.count_of(n) < **k)
                .map(|(n, k)| format!("{} {}", k - d.count_of(n), n))
                .collect();
            let extra: Vec<String> = d
                .cards
                .iter()
                .filter(|(n, k)| golden.count_of(n) < **k)
                .map(|(n, k)| format!("{} {}", k - golden.count_of(n), n))
                .collect();
            println!("    tested deck has, build lacks: {}", missing.join(", "));
            println!("    build has instead:            {}", extra.join(", "));
            // Why: each differing card's builder score (in the build without it) and its
            // measured value.
            let names = golden
                .cards
                .iter()
                .filter(|(n, k)| d.count_of(n) < **k)
                .chain(d.cards.iter().filter(|(n, k)| golden.count_of(n) < **k))
                .map(|(n, _)| n.clone());
            for n in names {
                let Some(c) = db.get(&n).filter(|c| !c.is_land()) else {
                    continue;
                };
                let mut without = d.clone();
                without.remove(&n, 1);
                let (score, why) = msh_deckbuilder::analysis::score_card(c, &without, &db, &rules);
                let p = db.sim_values.power(&c.name);
                println!(
                    "      {:<30} score {:5.2}  measured {}  | {}",
                    n,
                    score,
                    p.map_or("-".to_string(), |p| format!(
                        "{:+.2} ± {:.2}",
                        p.value, p.se
                    )),
                    why.iter().take(4).cloned().collect::<Vec<_>>().join("; ")
                );
            }
        }
        pass &= seed_pass;
    }
    std::process::exit(if pass { 0 } else { 1 });
}
