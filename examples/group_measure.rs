//! Do two groups of cards gain value together in one deck? A 2x2 on the same games, as the
//! per-commander campaign plays (research/ROADMAP.md, "Cards that gain value together"):
//! the deck with both groups, with group A replaced by vanilla stand-ins of its mana values,
//! with group B replaced, and with both replaced; against the real table and the peer field
//! separately (30% / 70% of the games, both kept, the blend written too).
//!
//! `cargo run --release --example group_measure -- <data dir> <deck file> <games> <out.tsv>
//! --a <card>... --b <card>...`
//!
//! Group cards the deck lacks go in for its spell nearest their mana value (never a group
//! card; a spell gives its slot once). Interaction = both - A out - B out + neither (win-rate
//! points; > 0: the groups are worth more together than apart). Also each group's value with
//! and without the other. `SEED=<n>` plays a fresh set. One row is appended per call.
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::compile::{T_LAND, compile};
use msh_deckbuilder::playtest::lab::{Outcomes, play_all};
use msh_deckbuilder::playtest::simvalues::{SIM_VERSION, vanilla};
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u32 = a[2].parse().expect("games");
    let out = std::path::PathBuf::from(&a[3]);
    let (mut ga, mut gb) = (Vec::<String>::new(), Vec::<String>::new());
    let mut list = 0;
    for x in &a[4..] {
        match x.as_str() {
            "--a" => list = 1,
            "--b" => list = 2,
            _ if list == 1 => ga.push(x.clone()),
            _ if list == 2 => gb.push(x.clone()),
            _ => panic!("unexpected argument {}", x),
        }
    }
    assert!(!ga.is_empty() && !gb.is_empty(), "--a and --b need cards");
    let seed: u64 = std::env::var("SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    let name = deck
        .commanders()
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(" + ");
    let base = Prepared::new(&deck, &db);
    let group: Vec<String> = ga.iter().chain(gb.iter()).cloned().collect();
    for n in &group {
        let c = db.get(n).unwrap_or_else(|| panic!("unknown card {}", n));
        assert!(!c.is_land(), "{} is a land", n);
    }

    // Group cards the deck lacks, each in for the nearest spell by mana value.
    let mut used: Vec<u16> = Vec::new();
    let mut inserts = Vec::new();
    let mut notes = Vec::new();
    for n in &group {
        if base.card_index(n).is_some() {
            continue;
        }
        let c = db.get(n).unwrap();
        let mv = c.cmc.round() as i32;
        let donor = (0..base.library_len())
            .map(|i| base.library_card(i))
            .filter(|&i| {
                let d = &base.cards[i as usize];
                !d.is(T_LAND) && !group.contains(&d.name) && !used.contains(&i)
            })
            .min_by_key(|&i| ((base.cards[i as usize].mv as i32 - mv).abs(), i))
            .expect("a spell to swap out");
        used.push(donor);
        notes.push(format!("{} for {}", n, base.cards[donor as usize].name));
        inserts.push((donor, compile(c)));
    }
    let both = base.with_swaps(&inserts);
    let out_of = |from: &Prepared, cards: &[String]| -> Prepared {
        let mut swaps = Vec::new();
        for n in cards {
            let i = from.card_index(n).expect("group card in the deck");
            let mv = from.cards[i as usize].mv as u32;
            for _ in 0..from.copies(i) {
                swaps.push((i, compile(&vanilla(mv.clamp(1, 7)))));
            }
        }
        from.with_swaps(&swaps)
    };
    let a_out = out_of(&both, &ga);
    let b_out = out_of(&both, &gb);
    let neither = out_of(&a_out, &gb);
    let variants = [&both, &a_out, &b_out, &neither];

    let peer = msh_deckbuilder::table::peer_field(&db, &rules);
    let table = msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db);
    assert!(!table.is_empty(), "no table in {}", dir.display());
    let w = msh_deckbuilder::optimize::DEFAULT_TABLE_WEIGHT;
    let g_table = ((games as f32) * w).round() as u32;
    let g_peer = games - g_table;
    let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let s = seed.wrapping_mul(1_000_003) ^ 0x6A0_0F;
    eprintln!(
        "{}: A [{}] B [{}] {}; {} games ({} table / {} peer), seed {}",
        name,
        ga.join(", "),
        gb.join(", "),
        if notes.is_empty() {
            "nothing swapped in".to_string()
        } else {
            notes.join("; ")
        },
        games,
        g_table,
        g_peer,
        seed
    );
    let po = play_all(
        &variants,
        &peer,
        &rules,
        g_peer,
        0xC0_33AD ^ s,
        &done,
        &cancel,
    );
    let to = play_all(
        &variants,
        &table,
        &rules,
        g_table,
        0x7AB1E ^ s,
        &done,
        &cancel,
    );
    // (value, se) in win-rate points of a contrast over the four variants.
    let c = |o: &Outcomes, t: &[(usize, f64)]| {
        let m = o.contrast(t);
        (m.gain * 100.0, m.stderr * 100.0)
    };
    let inter = [(0, 1.0), (1, -1.0), (2, -1.0), (3, 1.0)];
    let a_with = [(0, 1.0), (1, -1.0)];
    let a_without = [(2, 1.0), (3, -1.0)];
    let b_with = [(0, 1.0), (2, -1.0)];
    let b_without = [(1, 1.0), (3, -1.0)];
    let blend = |t: &[(usize, f64)]| {
        let (tv, ts) = c(&to, t);
        let (pv, ps) = c(&po, t);
        (
            w * tv + (1.0 - w) * pv,
            ((w * ts).powi(2) + ((1.0 - w) * ps).powi(2)).sqrt(),
        )
    };
    let (ti, tis) = c(&to, &inter);
    let (pi, pis) = c(&po, &inter);
    let (bi, bis) = blend(&inter);
    let new_file = !out.exists();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out)
        .expect("out file");
    if new_file {
        writeln!(
            f,
            "deck\tcommander\ta\tb\tswapped_in\ttable_inter\ttable_se\tpeer_inter\tpeer_se\tinter\tse\ta_with\ta_without\tb_with\tb_without\tgames\tseed\tsim\tdate"
        )
        .unwrap();
    }
    let v = |t: &[(usize, f64)]| {
        let (m, s) = blend(t);
        format!("{:.2}+-{:.2}", m, s)
    };
    writeln!(
        f,
        "{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        std::path::Path::new(&a[1])
            .file_stem()
            .map_or(a[1].clone(), |s| s.to_string_lossy().into_owned()),
        name,
        ga.join(" | "),
        gb.join(" | "),
        notes.join("; "),
        ti,
        tis,
        pi,
        pis,
        bi,
        bis,
        v(&a_with),
        v(&a_without),
        v(&b_with),
        v(&b_without),
        games,
        seed,
        SIM_VERSION,
        msh_deckbuilder::ratings::today()
    )
    .unwrap();
    eprintln!(
        "interaction {:+.2} +- {:.2} (table {:+.2}, peer {:+.2})",
        bi, bis, ti, pi
    );
}
