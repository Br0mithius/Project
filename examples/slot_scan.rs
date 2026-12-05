//! Every owned card against the deck's weakest slots, in rounds of paired games, then the
//! survivors confirmed on two fresh sets, combined, and the combination checked whole and
//! card by card (leave one out).
//!
//! 1. Screen: each owned card not in the deck (or a spare copy) in place of each of the `K`
//!    weakest spells by measured value, plus basic-land colour swaps and one land more or
//!    fewer, on `G` games.
//! 2. The best `TOP` (at most one per added card) on `4G` fresh games, twice (two seeds).
//!    A swap survives when it gains on both sets and the pooled gain is 2.5+ standard errors.
//! 3. The survivors are combined (best first, each cut and card only as often as owned),
//!    and the combination is played against the deck with every leave-one-out on `8G` fresh
//!    games; a swap whose removal doesn't cost the combination is dropped.
//!
//! `cargo run --release --example slot_scan -- <data dir> <deck file> <K> <G> [TOP]
//! [--session N]` (in a singleton session no card already in the deck is added).
//! `SEED=<n>` plays fresh sets of games throughout.
use msh_deckbuilder::db::{CardDb, Collection};
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::lab::Progress;
use msh_deckbuilder::optimize::{DEFAULT_TABLE_WEIGHT, Gain, Opponents, compare};
use msh_deckbuilder::playtest::lab::Measure;

type Swap = (String, String);

fn apply(deck: &Deck, swaps: &[Swap]) -> Deck {
    let mut d = deck.clone();
    for (out, inn) in swaps {
        assert_eq!(d.remove(out, 1), 1, "{} is not in the deck", out);
        d.add(inn, 1);
    }
    d
}

fn pts(m: &Measure) -> String {
    format!("{:+.2} ± {:.2}", m.gain * 100.0, m.stderr * 100.0)
}

fn label(s: &[Swap]) -> String {
    s.iter()
        .map(|(o, i)| format!("{} -> {}", o, i))
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() {
    let all: Vec<String> = std::env::args().collect();
    let session = msh_deckbuilder::league::session_arg(&all);
    let a: Vec<String> = all
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(i, x)| !x.starts_with("--") && all[i - 1] != "--session")
        .map(|(_, x)| x.clone())
        .collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    db.sim_values = msh_deckbuilder::playtest::simvalues::SimValues::load(&dir);
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let k: usize = a[2].parse().expect("K");
    let g: u32 = a[3].parse().expect("G");
    let top: usize = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(16);
    let coll = Collection::load(&dir.join("collection.txt")).expect("collection");
    let rules = msh_deckbuilder::league::app_rules(&dir, session);
    let opp = Opponents {
        table: msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db),
        league: msh_deckbuilder::table::peer_field(&db, &rules),
        table_weight: DEFAULT_TABLE_WEIGHT,
    };
    let cmd = deck.commander.clone();
    let id = deck.identity(&db);
    let value = |n: &str| {
        msh_deckbuilder::analysis::measured_power(&db, n, cmd.as_deref()).map_or(0.0, |p| p.value)
    };
    // The weakest spells by measured value.
    let mut spells: Vec<(f32, String)> = deck
        .cards
        .keys()
        .filter_map(|n| db.get(n))
        .filter(|c| !c.is_land())
        .map(|c| (value(&c.name), c.name.clone()))
        .collect();
    spells.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let cuts: Vec<String> = spells.iter().take(k).map(|s| s.1.clone()).collect();
    println!(
        "session {} ({}), cuts tried: {}",
        rules.session,
        if rules.singleton {
            "singleton"
        } else {
            "not singleton"
        },
        cuts.join(", ")
    );
    // Owned cards with a copy to spare.
    let outside: Vec<String> = coll
        .counts
        .iter()
        .filter(|(n, c)| **c > deck.count_of(n) && !(rules.singleton && deck.count_of(n) > 0))
        .filter_map(|(n, _)| db.get(n))
        .filter(|c| {
            !c.is_land()
                && cmd.as_deref() != Some(c.name.as_str())
                && id.is_none_or(|i| c.identity().is_subset_of(i))
        })
        .map(|c| c.name.clone())
        .collect();
    let mut cands: Vec<Vec<Swap>> = Vec::new();
    for add in &outside {
        for cut in &cuts {
            cands.push(vec![(cut.clone(), add.clone())]);
        }
    }
    // Basics: colour swaps, one land fewer (for the best-measured outside spell) and one more.
    let basics: Vec<String> = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
        .iter()
        .filter(|b| {
            db.get(b)
                .is_some_and(|c| id.is_none_or(|i| c.identity().is_subset_of(i)))
        })
        .map(|b| b.to_string())
        .collect();
    let mut best_out: Vec<(f32, String)> = outside.iter().map(|n| (value(n), n.clone())).collect();
    best_out.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    for from in basics.iter().filter(|b| deck.count_of(b) > 0) {
        for to in basics.iter().filter(|b| *b != from) {
            cands.push(vec![(from.clone(), to.clone())]);
        }
        for (_, add) in best_out.iter().take(3) {
            cands.push(vec![(from.clone(), add.clone())]);
        }
    }
    for cut in cuts.iter().take(3) {
        for b in &basics {
            cands.push(vec![(cut.clone(), b.clone())]);
        }
    }
    println!(
        "{} candidates ({} owned cards x {} cuts, plus lands), {} games each",
        cands.len(),
        outside.len(),
        cuts.len(),
        g
    );
    let base: u64 = std::env::var("SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let run = |list: &[Vec<Swap>], games: u32, seed: u64| -> Vec<Gain> {
        let seed = seed ^ base;
        let decks: Vec<Deck> = list.iter().map(|s| apply(&deck, s)).collect();
        compare(
            &deck,
            &decks,
            &db,
            &opp,
            &rules,
            games,
            seed,
            &Progress::new(),
        )
    };
    // 1. Screen.
    let s1 = run(&cands, g, 0x5CA1_0001);
    let mut order: Vec<usize> = (0..cands.len()).collect();
    order.sort_by(|&x, &y| s1[y].score.gain.partial_cmp(&s1[x].score.gain).unwrap());
    println!("\nSCREEN (best 40):");
    for &i in order.iter().take(40) {
        println!("  {:<60} {}", label(&cands[i]), pts(&s1[i].score));
    }
    let mut picked: Vec<usize> = Vec::new();
    for &i in &order {
        let add = &cands[i][0].1;
        if picked.len() >= top {
            break;
        }
        if s1[i].score.gain > 0.0 && !picked.iter().any(|&j| cands[j][0].1 == *add) {
            picked.push(i);
        }
    }
    // 2. Two fresh sets.
    let list: Vec<Vec<Swap>> = picked.iter().map(|&i| cands[i].clone()).collect();
    let s2 = run(&list, 4 * g, 0x5CA1_0002);
    let s3 = run(&list, 4 * g, 0x5CA1_0003);
    println!("\nCONFIRM (two fresh sets of {} games):", 4 * g);
    let mut held: Vec<(Swap, Measure)> = Vec::new();
    for (j, s) in list.iter().enumerate() {
        let (b, c) = (s2[j].score, s3[j].score);
        let p = b.pool(&c);
        let ok = b.gain > 0.0 && c.gain > 0.0 && p.z() >= 2.5;
        let t = s2[j].table.zip(s3[j].table).map(|(x, y)| x.pool(&y));
        println!(
            "  {:<60} {}  {}  pooled {}{}  {}",
            label(s),
            pts(&b),
            pts(&c),
            pts(&p),
            t.map_or(String::new(), |t| format!(" (table {})", pts(&t))),
            if ok { "HOLDS" } else { "" }
        );
        if ok {
            held.push((s[0].clone(), p));
        }
    }
    if held.is_empty() {
        println!("\nNo swap held on both fresh sets: keep the deck.");
        return;
    }
    // 3. Combine, best first, within what is owned.
    held.sort_by(|x, y| y.1.gain.partial_cmp(&x.1.gain).unwrap());
    let mut combo: Vec<Swap> = Vec::new();
    for (s, _) in &held {
        let cuts_used = combo.iter().filter(|x| x.0 == s.0).count() as u32;
        let adds_used = combo.iter().filter(|x| x.1 == s.1).count() as u32;
        let owned = coll.counts.get(&s.1).copied().unwrap_or(99);
        let single_ok = !rules.singleton
            || db.get(&s.1).is_some_and(|c| c.type_line.contains("Basic"))
            || deck.count_of(&s.1) + adds_used == 0;
        if cuts_used < deck.count_of(&s.0) && deck.count_of(&s.1) + adds_used < owned && single_ok {
            combo.push(s.clone());
        }
    }
    let mut variants: Vec<Vec<Swap>> = vec![combo.clone()];
    if combo.len() > 1 {
        for i in 0..combo.len() {
            let mut v = combo.clone();
            v.remove(i);
            variants.push(v);
        }
    }
    let s4 = run(&variants, 8 * g, 0x5CA1_0004);
    println!(
        "\nCOMBINATION on {} fresh games: {}  {}",
        8 * g,
        label(&combo),
        pts(&s4[0].score)
    );
    if let (Some(t), Some(l)) = (s4[0].table, s4[0].league) {
        println!("  table {}, peer field {}", pts(&t), pts(&l));
    }
    for (i, s) in combo.iter().enumerate().take(variants.len() - 1) {
        let without = s4[i + 1].score;
        println!(
            "  without {:<50} {}  (this swap adds {:+.2})",
            label(std::slice::from_ref(s)),
            pts(&without),
            (s4[0].score.gain - without.gain) * 100.0
        );
    }
}
