//! Card values for one commander's deck, for the per-commander campaign
//! (research/ROADMAP.md, "Card values by commander"): every spell of the deck, and every
//! nonland league card legal in its identity played in place of its spell nearest 3 mana,
//! each against a vanilla stand-in of its cost (`simvalues::measure`) - on paired games
//! against the real table and the peer field SEPARATELY, both kept, so any weighting can
//! be computed later without playing again (the blend 30% table + 70% peer is written too).
//!
//! `cargo run --release --example measure_commander -- <data dir> <deck file> <games> <out.tsv> [--only <names file>] [--colours <WUBRG>]`
//!
//! `--typical <K> [--typical-seed <n>]` measures against K typical cards of each cost (real
//! league cards of the deck's colours, not in it, picked at random once per deck and seed
//! `n`, default 1) instead of the vanilla stand-in (`simvalues::measure_typical`).
//!
//! `<games>` is the total per card, split 30% table / 70% peer field, or `--table-share <s>`
//! table. The share only moves games: `value` is always the 30/70 blend. `SEED=<n>` plays a
//! fresh set (stage 2 and confirmations). `--only` measures just the cards listed (one name
//! per line). Resumable: cards already in `<out.tsv>` with the same seed are skipped; rows
//! are appended every 100 cards.
use msh_deckbuilder::card::Card;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::simvalues::{self, SIM_VERSION};
use std::collections::BTreeSet;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicUsize};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u32 = a[2].parse().expect("games");
    let out = std::path::PathBuf::from(&a[3]);
    let only: Option<BTreeSet<String>> = a.iter().position(|x| x == "--only").map(|i| {
        std::fs::read_to_string(&a[i + 1])
            .expect("names file")
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    });
    let seed: u64 = std::env::var("SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let deck = Deck::load(std::path::Path::new(&a[1]), &db).expect("deck");
    // `--colours WBG`: only the colours the deck plays (Super-Skrull's identity is WUBRG; a
    // black-green-white deck can't cast the other colours, so they're not measured there).
    let identity = match a.iter().position(|x| x == "--colours") {
        Some(i) => msh_deckbuilder::card::ColorSet::parse(&a[i + 1]).expect("colours"),
        None => deck.identity(&db).expect("deck identity"),
    };
    let name = deck
        .commanders()
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(" + ");
    let prepared = Prepared::new(&deck, &db);
    let peer = msh_deckbuilder::table::peer_field(&db, &rules);
    let table = msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db);
    assert!(!table.is_empty(), "no table in {}", dir.display());
    let share: f32 = match a.iter().position(|x| x == "--table-share") {
        Some(i) => a[i + 1].parse().expect("--table-share"),
        None => msh_deckbuilder::optimize::DEFAULT_TABLE_WEIGHT,
    };
    assert!(
        share > 0.0 && share < 1.0,
        "--table-share is between 0 and 1"
    );
    let g_table = ((games as f32) * share).round() as u32;
    let g_peer = games - g_table;

    // Already measured with this seed (resume).
    let done_cards: BTreeSet<String> = std::fs::read_to_string(&out)
        .unwrap_or_default()
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("card\t"))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() > 11 && f[11] == seed.to_string()).then(|| f[0].to_string())
        })
        .collect();
    let wanted = |n: &str| only.as_ref().is_none_or(|o| o.contains(n)) && !done_cards.contains(n);
    let outside: Vec<&Card> = db
        .cards
        .iter()
        .filter(|c| {
            !c.is_land()
                && c.set != "CMR"
                && deck.count_of(&c.name) == 0
                && !deck.commanders().iter().any(|n| **n == c.name)
                && c.identity().is_subset_of(identity)
                && wanted(&c.name)
        })
        .collect();
    let own: BTreeSet<String> = deck
        .cards
        .iter()
        .filter_map(|(n, _)| db.get(n))
        .filter(|c| !c.is_land())
        .map(|c| c.name.clone())
        .filter(|n| wanted(n))
        .collect();
    eprintln!(
        "{}: {} outside cards, {} own spells, {} games each ({} table / {} peer), seed {}",
        name,
        outside.len(),
        own.len(),
        games,
        g_table,
        g_peer,
        seed
    );
    // Typical cards of each cost (1..=7, 7 = 7 or more), for `--typical`.
    let k_typ: usize = a
        .iter()
        .position(|x| x == "--typical")
        .map(|i| a[i + 1].parse().expect("--typical K"))
        .unwrap_or(0);
    let typ_seed: u64 = a
        .iter()
        .position(|x| x == "--typical-seed")
        .map(|i| a[i + 1].parse().expect("--typical-seed n"))
        .unwrap_or(1);
    let typical: Vec<Vec<Card>> = (1..=7u32)
        .map(|m| {
            if k_typ == 0 {
                return Vec::new();
            }
            let mut pool: Vec<&Card> = db
                .cards
                .iter()
                .filter(|c| {
                    !c.is_land()
                        && c.set != "CMR"
                        && deck.count_of(&c.name) == 0
                        && !deck.commanders().iter().any(|n| **n == c.name)
                        && c.identity().is_subset_of(identity)
                        && (c.cmc.round() as u32).clamp(1, 7) == m
                })
                .collect();
            pool.sort_by(|x, y| x.name.cmp(&y.name));
            pool.dedup_by(|x, y| x.name == y.name);
            // Fisher-Yates with a small LCG: the same picks for the same deck and seed.
            let mut r = typ_seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(m as u64 * 1442695040888963407);
            for i in (1..pool.len()).rev() {
                r = r
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                let j = ((r >> 33) % (i as u64 + 1)) as usize;
                pool.swap(i, j);
            }
            pool.into_iter().take(k_typ).cloned().collect()
        })
        .collect();
    if k_typ > 0 {
        for (m, b) in typical.iter().enumerate() {
            eprintln!(
                "  typical {}-drops: {}",
                m + 1,
                b.iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    let new_file = !out.exists();
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&out)
        .expect("out file");
    if new_file {
        writeln!(
            f,
            "# measure_commander: {} - deck {} - SIM_VERSION {}",
            name, a[1], SIM_VERSION
        )
        .unwrap();
        if k_typ > 0 {
            writeln!(
                f,
                "# baseline: average of {} typical cards of each cost (seed {}): {}",
                k_typ,
                typ_seed,
                typical
                    .iter()
                    .map(|b| b
                        .iter()
                        .map(|c| c.name.as_str())
                        .collect::<Vec<_>>()
                        .join(" | "))
                    .collect::<Vec<_>>()
                    .join(" || ")
            )
            .unwrap();
        }
        writeln!(
            f,
            "card\tkind\ttable_value\ttable_se\ttable_games\tpeer_value\tpeer_se\tpeer_games\tvalue\tse\tsim\tseed\tdate"
        )
        .unwrap();
    }
    let (progress, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
    let w = msh_deckbuilder::optimize::DEFAULT_TABLE_WEIGHT;
    // Chunks of outside cards; the deck's own spells come with every call and are kept from
    // the first only. With nothing outside left, one call for the own spells.
    let chunks: Vec<&[&Card]> = if outside.is_empty() {
        vec![&[]]
    } else {
        outside.chunks(100).collect()
    };
    let t0 = std::time::Instant::now();
    for (k, chunk) in chunks.iter().enumerate() {
        let s = seed.wrapping_mul(1_000_003) ^ (k as u64 * 7907);
        // Only the own spells asked for are played, and in the first chunk only
        // (`measure_opts`: every other value is the same either way).
        let own_here = |n: &str| k == 0 && own.contains(n);
        let peer_ms = simvalues::measure_typical(
            &name,
            &prepared,
            chunk,
            &peer,
            &rules,
            g_peer,
            0xC0_33AD ^ s,
            &progress,
            &cancel,
            &own_here,
            &typical,
        );
        let table_ms = simvalues::measure_typical(
            &name,
            &prepared,
            chunk,
            &table,
            &rules,
            g_table,
            0x7AB1E ^ s,
            &progress,
            &cancel,
            &own_here,
            &typical,
        );
        for p in &peer_ms {
            let is_chunk = chunk.iter().any(|c| c.name == p.card);
            let is_own = own.contains(&p.card) && k == 0;
            if !is_chunk && !is_own {
                continue;
            }
            let Some(t) = table_ms.iter().find(|t| t.card == p.card) else {
                continue;
            };
            let value = w * t.value + (1.0 - w) * p.value;
            let se = ((w * t.se).powi(2) + ((1.0 - w) * p.se).powi(2)).sqrt();
            writeln!(
                f,
                "{}\t{}\t{:.3}\t{:.3}\t{}\t{:.3}\t{:.3}\t{}\t{:.3}\t{:.3}\t{}\t{}\t{}",
                p.card,
                if is_chunk { "outside" } else { "own" },
                t.value,
                t.se,
                t.games,
                p.value,
                p.se,
                p.games,
                value,
                se,
                SIM_VERSION,
                seed,
                p.date
            )
            .unwrap();
        }
        f.flush().unwrap();
        eprintln!(
            "  chunk {}/{} done ({:.0} min)",
            k + 1,
            chunks.len(),
            t0.elapsed().as_secs_f32() / 60.0
        );
    }
}
