//! Debug: why auto-build leaves cards out. `explain_build <data dir> <commander> <card>...`
//! Prints the in-context score of each named card against the auto-built deck and the
//! deck's weakest spells, with reasons.
use msh_deckbuilder::analysis;
use msh_deckbuilder::db::{CardDb, Collection};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let cmd = db.get(&a[1]).expect("commander").clone();
    let (deck, _, arch) =
        msh_deckbuilder::archetypes::autobuild(&cmd, &db, &coll, &rules, None, None);
    println!("archetype: {:?}", arch.map(|x| x.name));
    for (c, _) in analysis::resolved(&deck, &db) {
        let j = msh_deckbuilder::cohesion::jobs(c);
        if !j.is_empty() {
            println!("JOB {:<30} {:?}", c.name, j);
        }
    }
    println!(
        "quotas {:?}",
        msh_deckbuilder::cohesion::build_quotas()
            .iter()
            .map(|q| (q.0, q.1))
            .collect::<Vec<_>>()
    );
    for name in &a[2..] {
        let c = db.get(name).expect("card");
        let (s, why) = analysis::score_card(c, &deck, &db, &rules);
        println!("OUT {:<32} {:6.2}  {}", name, s, why.join("; "));
    }
    for v in [0u32, 8192, 131072] {
        analysis::BUILD_VARIANT.store(v, std::sync::atomic::Ordering::Relaxed);
        println!(
            "variant {} level {:.3}",
            v,
            db.sim_values.level(Some(cmd.name.as_str()))
        );
        for name in &a[2..] {
            let c = db.get(name).expect("card");
            let p = analysis::measured_power(&db, name, Some(cmd.name.as_str()));
            println!(
                "  {:<28} power {:?} jobs {:?} filler {}",
                name,
                p.map(|p| (p.value, p.se)),
                msh_deckbuilder::cohesion::jobs(c),
                msh_deckbuilder::cohesion::is_filler_for(c, &db, Some(cmd.name.as_str()))
            );
        }
    }
    analysis::BUILD_VARIANT.store(0, std::sync::atomic::Ordering::Relaxed);
    if std::env::var("EXPLAIN_LAB").is_ok() {
        let referee = msh_deckbuilder::optimize::Opponents::standard(&dir, &db, &rules);
        let g = referee.mixed();
        let p = msh_deckbuilder::lab::Progress::new();
        if let Some(r) = msh_deckbuilder::lab::explore_with(
            &cmd,
            &deck,
            &db,
            &coll,
            &rules,
            if std::env::var("EXPLAIN_THOROUGH").is_ok() {
                msh_deckbuilder::lab::Effort::THOROUGH
            } else {
                msh_deckbuilder::lab::Effort::REFINE
            },
            &g,
            &p,
        ) {
            for pk in &r.packages {
                println!(
                    "PKG {} cards {} worth {:+.2} ± {:.2} protected {}",
                    pk.label,
                    pk.cards,
                    pk.worth.gain * 100.0,
                    pk.worth.stderr * 100.0,
                    pk.protected
                );
            }
            for w in r.worth.iter().rev().take(12) {
                println!("WORTH {:?}", w);
            }
            for a in r.additions.iter().take(15) {
                println!(
                    "ADD {:<28} for {:<28} {:+.2} ± {:.2}",
                    a.add,
                    a.cut,
                    a.gain.gain * 100.0,
                    a.gain.stderr * 100.0
                );
            }
            if let Some(b) = &r.best {
                println!(
                    "BEST {:?}",
                    b.swaps
                        .iter()
                        .map(|(s, m)| (s, m.gain * 100.0))
                        .collect::<Vec<_>>()
                );
            }
            if let Some(b) = &r.rejected {
                println!(
                    "REJ {:?} gain {:+.2}",
                    b.swaps
                        .iter()
                        .map(|(s, m)| (s, m.gain * 100.0))
                        .collect::<Vec<_>>(),
                    b.gain.gain * 100.0
                );
            }
            for n in &r.notes {
                println!("NOTE {}", n);
            }
        }
    }
    for w in analysis::weakest(&deck, &db, &rules).iter().take(14) {
        println!(
            "IN  {:<32} {:6.2}  {}",
            w.card.name,
            w.score,
            w.reasons.join("; ")
        );
    }
}
