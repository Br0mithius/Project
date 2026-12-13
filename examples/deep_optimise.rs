//! The app's Deep optimise (`interact::optimize`) without the window, as the app runs it:
//! the data folder's next table at 30% and the peer field, the full plan (or the small one).
//! Prints the report (seconds left out) so it can be compared with the web app's.
//!
//! `cargo run --release --example deep_optimise -- <data dir> <deck file> [small]`
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::interact::{self, Plan};
use msh_deckbuilder::lab::Progress;
use msh_deckbuilder::optimize::{DEFAULT_TABLE_WEIGHT, Opponents};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let opp = Opponents {
        table: msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db),
        league: msh_deckbuilder::table::peer_field(&db, &rules),
        table_weight: DEFAULT_TABLE_WEIGHT,
    };
    // `small`: the phone plan; `variants,games,confirm`: a sized-down plan (checks).
    let (plan, rounds) = match a.get(2).map(String::as_str) {
        Some("small") => (Plan::small(), interact::SMALL_ROUNDS),
        Some(spec) => {
            let v: Vec<usize> = spec
                .split(',')
                .map(|x| x.parse().expect("variants,games,confirm"))
                .collect();
            (
                Plan {
                    variants: v[0],
                    games: v[1] as u32,
                    confirm_games: v[2] as u32,
                    ..Plan::default()
                },
                1,
            )
        }
        None => (Plan::default(), interact::ROUNDS),
    };
    eprintln!(
        "deep optimise inputs: {}",
        interact::inputs_digest(&deck, &db, &coll, &rules, &opp)
    );
    let t = web_time::Instant::now();
    let go = || {
        interact::optimize(
            &deck,
            &db,
            &coll,
            &rules,
            &opp,
            &plan,
            rounds,
            &Progress::new(),
        )
    };
    // `DEEP_FARM=n`: split the way the web app splits it over n workers (`lab::farm`).
    let mut r = match std::env::var("DEEP_FARM").ok().and_then(|v| v.parse().ok()) {
        Some(n) => msh_deckbuilder::playtest::lab::farm::simulate(n, go),
        None => go(),
    };
    eprintln!("took {:.0} s", t.elapsed().as_secs_f32());
    if let Some(r) = r.as_mut() {
        r.seconds = 0.0;
        for l in msh_deckbuilder::optimize::differences(&r.start, &r.best) {
            println!("{l}");
        }
        println!(
            "final gain: {:?}",
            r.final_gain
                .as_ref()
                .map(|g| (g.score.gain * 100.0, g.score.stderr * 100.0))
        );
        println!("notes: {:?}", r.notes);
    }
    println!("{:?}", r);
}
