//! The deck builder's benchmark: a fixed panel of commanders (the real table's, Thanos and
//! strong builds across archetypes), each auto-built from 2 realistic pools
//! (`table::realistic_pool`), playing the same games against the real table decks and the
//! peer field. With variants (`analysis::BUILD_VARIANT` bit flags), each is built again
//! with the variant and compared deck for deck with the standard build on the same games:
//! the mean paired difference over the panel, in win-rate points.
//!
//! `cargo run --release --example builder_bench -- <data dir> <games> [variant]...`
//! (`BENCH_SEED=<n>`: other pools and games, to confirm a result on fresh ones.)
//! `BENCH_REFINE=<minutes>`: each build then goes through auto-build's second stage as the
//! app runs it (`optimize::run_job` with refine, `Effort::REFINE`, kept only when the gain
//! holds at z >= 2), with that time budget, the variant switched on during it: for variants
//! that change the refine stage rather than the draft. `BENCH_POOLS=<n>`: pools per
//! commander (default 2). `BENCH_PART=k/n`: every n-th commander from the k-th only.
//! `BENCH_PANEL=<file>`: these commanders (one name a line, `#` for notes) instead of the
//! fixed panel, e.g. to judge an idea on commanders it wasn't found on.
use msh_deckbuilder::analysis::BUILD_VARIANT;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use std::sync::atomic::Ordering;

const PANEL: &[&str] = &[
    "Thanos, the Mad Titan",
    "Tatyova, Benthic Druid",
    "Smaug, Wicked Worm",
    "Nick Fury, Agent of S.H.I.E.L.D.",
    "The Sentry, Golden Guardian",
    "Kwia Vigorbloom",
    "Zetalpa, Primal Dawn",
    "Storm, Windrider",
    "Elenda, Saint of Dusk",
    "Dwalin, Weaponmaster",
    "Black Widow, Double Agent",
    "Bard the Bowman",
    "The Lord of the Eagles",
    "Thor Odinson",
    "Vraska, Soul of Stone",
    "Spider-Woman, Secret Agent",
    "King T'Challa",
    "Black Panther, Vanguard",
    "Doctor Doom",
    "Captain Marvel, Earth's Protector",
    "Kykar, Zephyr Awakener",
    "Ghalta the Immovable",
];

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u32 = a[1].parse().expect("games");
    let variants: Vec<u32> = a[2..].iter().map(|v| v.parse().expect("variant")).collect();
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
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
    let referee = msh_deckbuilder::optimize::Opponents::standard(
        &dir,
        ref_db.as_ref().unwrap_or(&db),
        &rules,
    );
    // `BENCH_SEED=<n>`: other pools and other games (to confirm a result on fresh ones).
    let bench_seed: u64 = std::env::var("BENCH_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let pools: u64 = std::env::var("BENCH_POOLS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    // `BENCH_PART=k/n`: only every n-th commander of the panel from the k-th (0-based), to
    // split a long run across machines (each part's panel mean covers its commanders).
    let part: (usize, usize) = std::env::var("BENCH_PART")
        .ok()
        .and_then(|v| {
            let (k, n) = v.split_once('/')?;
            Some((k.parse().ok()?, n.parse().ok()?))
        })
        .filter(|&(k, n): &(usize, usize)| n > 0 && k < n)
        .unwrap_or((0, 1));
    let refine_min: Option<f32> = std::env::var("BENCH_REFINE")
        .ok()
        .and_then(|v| v.parse().ok());
    let panel: Vec<String> = match std::env::var("BENCH_PANEL") {
        Ok(f) => std::fs::read_to_string(&f)
            .expect("BENCH_PANEL")
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect(),
        Err(_) => PANEL.iter().map(|n| n.to_string()).collect(),
    };
    // The value-nominated stage (`optimize::value_refine`) reads none of the variant bits
    // 4096 (lab cut ranking), 8192 (filler floor) or 32768 (search final check), so a deck it
    // already refined is reused across arms that differ only in those (`NOT_NOMINATED_BITS`);
    // every other bit is part of the cache key, so a new bit that value_refine reads can't
    // silently reuse arm 0 (the first close-call bench, seeds 729-736, did that for 65536).
    const NOT_NOMINATED_BITS: u32 = 4096 | 8192 | 32768;
    let nominated_cache: std::sync::Mutex<Vec<(u32, Deck, Option<Deck>)>> = Default::default();
    let nominated_bits = || BUILD_VARIANT.load(Ordering::Relaxed) & !NOT_NOMINATED_BITS;
    let refine = |cmd: &msh_deckbuilder::card::Card,
                  pool: &msh_deckbuilder::db::Collection,
                  d: Deck|
     -> Deck {
        let Some(m) = refine_min else { return d };
        let t0 = std::time::Instant::now();
        let budget = || {
            let p = msh_deckbuilder::lab::Progress::new();
            p.set_budget(msh_deckbuilder::lab::budget_games(m));
            p
        };
        let held = |r: Option<msh_deckbuilder::optimize::OptReport>| {
            r.filter(|r| r.final_gain.is_some_and(|g| g.score.z() >= 2.0))
                .map(|r| r.best)
        };
        let cached = nominated_cache
            .lock()
            .unwrap()
            .iter()
            .find(|(b, k, _)| *b == nominated_bits() && k.cards == d.cards)
            .map(|(_, _, v)| v.clone());
        let nominated = cached.unwrap_or_else(|| {
            let r = msh_deckbuilder::optimize::value_refine(
                &d,
                &db,
                pool,
                &rules,
                &referee,
                6000,
                &budget(),
            )
            .filter(|r| !r.steps.is_empty());
            let v = r.map(|r| held(Some(r)).unwrap_or_else(|| d.clone()));
            nominated_cache
                .lock()
                .unwrap()
                .push((nominated_bits(), d.clone(), v.clone()));
            v
        });
        let out = match nominated {
            Some(n) => n,
            None => held(msh_deckbuilder::optimize::optimize(
                cmd,
                &d,
                &db,
                pool,
                &rules,
                &referee,
                msh_deckbuilder::lab::Effort::REFINE,
                2,
                &budget(),
            ))
            .unwrap_or(d),
        };
        eprintln!(
            "refined {} in {:.0} s",
            out.name,
            t0.elapsed().as_secs_f32()
        );
        out
    };
    let build = |variant: u32| -> Vec<Deck> {
        BUILD_VARIANT.store(variant, Ordering::Relaxed);
        let mut out = Vec::new();
        for (pi, name) in panel.iter().enumerate() {
            if pi % part.1 != part.0 {
                continue;
            }
            let cmd = db
                .get(name)
                .unwrap_or_else(|| panic!("{name} not in the card database"));
            for s in 0..pools {
                let seed = msh_deckbuilder::table::name_seed(&cmd.name)
                    ^ (s * 0x51ED)
                    ^ bench_seed.wrapping_mul(0x9E3779B97F4A7C15);
                let pool = msh_deckbuilder::table::realistic_pool(cmd, &db, 66, 14, seed);
                let (mut d, _, _) =
                    msh_deckbuilder::archetypes::autobuild(cmd, &db, &pool, &rules, None, None);
                d.name = format!("{} #{}", cmd.name, s + 1);
                let d = refine(cmd, &pool, d);
                out.push(d);
            }
        }
        BUILD_VARIANT.store(0, Ordering::Relaxed);
        out
    };
    let base = build(0);
    let mut all: Vec<Deck> = base.clone();
    for &v in &variants {
        all.extend(build(v));
    }
    let preps: Vec<Prepared> = all.iter().map(|d| Prepared::new(d, &db)).collect();
    let refs: Vec<&Prepared> = preps.iter().collect();
    // Each variant deck against its standard build: the standard decks first, then each
    // variant's, all on the same games.
    let res = referee.play(&refs, &rules, games, 0xBE7C4 ^ bench_seed);
    let n = base.len();
    let mean = (0..n).map(|i| res[i].0).sum::<f32>() / n as f32;
    println!(
        "panel: {} decks, {} games each against the table (30%) and the peer field (70%): mean win rate {:.2}%",
        n,
        games,
        mean * 100.0
    );
    // Which card values the builds used (`MSH_STRICT_VALUES=1`: current version only).
    println!("card values: {}", db.sim_values.version_note());
    // `BENCH_DUMP=<file>`: one line per standard deck (name, win rate, stderr, card list),
    // to compare builds deck for deck across value files on the same seed.
    if let Ok(path) = std::env::var("BENCH_DUMP") {
        let mut s = String::new();
        for i in 0..n {
            let cards: Vec<String> = base[i]
                .cards
                .iter()
                .map(|(c, k)| format!("{}x{}", k, c))
                .collect();
            s.push_str(&format!(
                "{}\t{:.4}\t{:.4}\t{}\n",
                base[i].name,
                res[i].0,
                res[i].1.stderr,
                cards.join("|")
            ));
        }
        std::fs::write(&path, s).expect("BENCH_DUMP");
    }
    for (k, &v) in variants.iter().enumerate() {
        let off = n * (k + 1);
        let mut changed = 0;
        let (mut sum, mut var) = (0.0f64, 0.0f64);
        let mut worst = (f32::MAX, String::new());
        let mut best = (f32::MIN, String::new());
        for i in 0..n {
            let same = base[i].cards == all[off + i].cards;
            if !same {
                changed += 1;
            }
            // Paired difference from the standard build of the same commander and pool.
            let (vd, bd) = (res[off + i].1, res[i].1);
            let d = msh_deckbuilder::playtest::lab::Measure {
                gain: vd.gain - bd.gain,
                stderr: (vd.stderr.powi(2) + bd.stderr.powi(2)).sqrt(),
                games: vd.games,
            };
            sum += d.gain as f64;
            var += (d.stderr as f64).powi(2);
            if d.gain < worst.0 {
                worst = (d.gain, base[i].name.clone());
            }
            if d.gain > best.0 {
                best = (d.gain, base[i].name.clone());
            }
        }
        println!(
            "variant {}: {:+.2} ± {:.2} win-rate pts mean over the panel ({} of {} decks changed; best {:+.1} {}, worst {:+.1} {})",
            v,
            sum / n as f64 * 100.0,
            var.sqrt() / n as f64 * 100.0,
            changed,
            n,
            best.0 * 100.0,
            best.1,
            worst.0 * 100.0,
            worst.1
        );
    }
}
