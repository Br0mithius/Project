//! One builder-benchmark deck built two ways, and what differs: the pool `builder_bench`
//! uses for a commander (`#1`/`#2`, `BENCH_SEED`), auto-built with variant 0 and with a
//! variant, and the cards each has that the other lacks.
//!
//! `cargo run --release --example bench_deck_diff -- <data dir> "<commander>" <1|2> <variant>`
use msh_deckbuilder::analysis::BUILD_VARIANT;
use msh_deckbuilder::db::CardDb;
use std::sync::atomic::Ordering;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let cmd = db.get(&a[1]).expect("commander").clone();
    let s: u64 = a[2].parse::<u64>().expect("1 or 2") - 1;
    let variant: u32 = a[3].parse().expect("variant");
    let bench_seed: u64 = std::env::var("BENCH_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let seed = msh_deckbuilder::table::name_seed(&cmd.name)
        ^ (s * 0x51ED)
        ^ bench_seed.wrapping_mul(0x9E3779B97F4A7C15);
    let pool = msh_deckbuilder::table::realistic_pool(&cmd, &db, 66, 14, seed);
    let build = |v: u32| {
        BUILD_VARIANT.store(v, Ordering::Relaxed);
        let (d, _, _) =
            msh_deckbuilder::archetypes::autobuild(&cmd, &db, &pool, &rules, None, None);
        BUILD_VARIANT.store(0, Ordering::Relaxed);
        d
    };
    let (d0, dv) = (build(0), build(variant));
    let names = |d: &msh_deckbuilder::deck::Deck| -> Vec<(String, u32)> {
        d.cards.iter().map(|(n, k)| (n.clone(), *k)).collect()
    };
    let (n0, nv) = (names(&d0), names(&dv));
    let count = |v: &Vec<(String, u32)>, n: &str| v.iter().find(|x| x.0 == n).map_or(0, |x| x.1);
    let mut all: Vec<String> = n0.iter().chain(nv.iter()).map(|x| x.0.clone()).collect();
    all.sort();
    all.dedup();
    println!(
        "{} #{} (bench seed {}): variant 0 vs variant {}",
        cmd.name,
        s + 1,
        bench_seed,
        variant
    );
    for n in all {
        let (x, y) = (count(&n0, &n), count(&nv, &n));
        if x != y {
            println!("  {:<36} v0 {}  v{} {}", n, x, variant, y);
        }
    }
}
