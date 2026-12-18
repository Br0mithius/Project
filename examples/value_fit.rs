//! Positions for fitting a learned permanent value (`research/ai/learned-evaluator.md`):
//! four-player games between the league decks and the peer field, every living player's
//! `ai::value_features_peek` at the start of each round, and whether that player went on
//! to win. Like `examples/win_fit`, with the board split into the parts of
//! `ai::perm_features_peek`.
//!
//! `cargo run --release --example value_fit -- <data dir> <games> <out.tsv>` (`SEED=<n>`)
//! Columns: game, round, seat, deck, won, then the features.
//! `research/tools/value_fit.py` fits the model.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::{self, Prepared, ai};
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u64 = a[1].parse().expect("games");
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.sim_values = msh_deckbuilder::playtest::simvalues::SimValues::load(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let seed: u64 = std::env::var("SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20_261_205);
    // The pool: the data folder's table and the peer field.
    let table = msh_deckbuilder::table::Table::load(&dir);
    let mut pool: Vec<Prepared> = msh_deckbuilder::table::gauntlet(&table, &db);
    pool.extend(msh_deckbuilder::table::peer_field(&db, &rules));
    assert!(pool.len() >= 4, "at least four decks");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[2]).expect("out file"));
    writeln!(
        out,
        "game\tround\tseat\tdeck\twon\t{}",
        ai::VALUE_FEATURE_NAMES.join("\t")
    )
    .unwrap();
    let mut pick = Rng::new(seed);
    for k in 0..games {
        // Four different decks in shuffled seats.
        let mut ids: Vec<usize> = (0..pool.len()).collect();
        for i in 0..4 {
            let j = i + (pick.next() % (ids.len() - i) as u64) as usize;
            ids.swap(i, j);
        }
        let seats: Vec<&Prepared> = ids[..4].iter().map(|&i| &pool[i]).collect();
        let mut g = playtest::state::Game::new(&seats, &rules, Rng::new(seed ^ (k + 1) * 0x9E37));
        let mut rows: Vec<(u32, usize, [f32; ai::VALUE_FEATURES])> = Vec::new();
        let w = playtest::play_observed(&mut g, &mut |g| {
            for p in 0..4 {
                if g.players[p].alive {
                    rows.push((g.round, p, ai::value_features_peek(g, p)));
                }
            }
        });
        for (round, p, f) in rows {
            let fs: Vec<String> = f.iter().map(|x| format!("{:.2}", x)).collect();
            writeln!(
                out,
                "{}\t{}\t{}\t{}\t{}\t{}",
                k,
                round,
                p,
                ids[p],
                (p == w) as u8,
                fs.join("\t")
            )
            .unwrap();
        }
    }
}
