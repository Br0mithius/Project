//! Practice decks for `teach_games`: `teach_decks <data dir> <out dir> <count> <seed>` builds
//! decks for commanders drawn at random, each from a pool a league player could own.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::table::{name_seed, realistic_pool};
use std::sync::atomic::{AtomicUsize, Ordering};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let out = std::path::PathBuf::from(&a[1]);
    let _ = std::fs::create_dir_all(&out);
    let (count, seed): (usize, u64) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let mut cmds: Vec<_> = db.cards.iter().filter(|c| c.can_be_commander()).collect();
    eprintln!("{} commanders", cmds.len());
    Rng::new(seed).shuffle(&mut cmds);
    // (Optional: `count` decks for each of these commanders, `|` between names.)
    if let Some(names) = a.get(4) {
        cmds = names
            .split('|')
            .flat_map(|n| vec![db.get(n).unwrap_or_else(|| panic!("{n}")); count])
            .collect();
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                if k >= if a.len() > 4 { cmds.len() } else { count.min(cmds.len()) } {
                    break;
                }
                let pool = realistic_pool(cmds[k], &db, 66, 14, name_seed(&cmds[k].name) ^ seed.wrapping_add(k as u64 * u64::from(a.len() > 4)));
                let (d, _, _) =
                    msh_deckbuilder::archetypes::autobuild(cmds[k], &db, &pool, &rules, None, None);
                std::fs::write(out.join(format!("{k:03}.txt")), d.to_text()).unwrap();
            });
        }
    });
}
