//! Which cards win more together? Plays a deck with a known library order (`playtest::dealt`)
//! and writes every game down, for research/tools/synergy/*.py to read.
//!
//! `cargo run --profile ci --example synergy_lab -- <data dir> <deck file> <games> <out file>
//! --mix <tables file> [--seed N] [--focus K] [--variant <spec>]...`
//!
//! Every variant plays the same games in the same order of slots; the first is the deck itself.
//! A spec is a comma-separated list of changes:
//!   `card=other`   the card replaced by another
//!   `nopower`      the commander's odd-or-even power-up removed
//!   `odd`, `even`  every other creature we own has an odd (even) mana value for effects that ask
//!                  (its cost stays)
//!   `halves`       half of them odd, half even
//!   `deck=<file>`  another deck list of the same size and commander, as swaps
//!   `plant=A/B`    A and B replaced by a made-up pair that is only good together
//!   `plant0=A/B`   the same two cards, where neither cares about the other
//!
//! `--force A/B`: each game is played four times, with A and B both dealt into the first
//! `--top` cards (17), only A, only B, neither.
//!
//! `--split A=X/B=Y/...`: a pack test. Four decks a game: none of the swaps (A stays), all of them
//! (X for A, Y for B, ...), a random half of them, and the other half. Then
//! none + all - half - other half has every card's own value cancelled. What is left is how the
//! swaps work together: the new cards with each other, plus the pushed-out cards with each other,
//! minus new with pushed-out. Times 2(n-1)/n (n even) it is the whole pack, whatever each card is worth
//! alone. Variants come after these four.
//!
//! Out: a line of JSON (cards by slot, variants, tables), then one record a game: table (1 byte),
//! the order (a byte a slot), and won and depth per variant and deal.
use msh_deckbuilder::card::Card;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::Prepared;
use msh_deckbuilder::playtest::compile::{SimCard, T_CREATURE, compile};
use msh_deckbuilder::playtest::dealt;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// A made-up card for {2}: a vanilla 1/1 of type `sub`, or with `of` an enchantment that makes our
/// creatures of that type 10/10s that are hard to stop.
fn planted(like: &Card, name: &str, sub: &str, of: Option<&str>) -> SimCard {
    let mut c = like.clone();
    c.roles_cache = Default::default();
    c.text_cache = Default::default();
    c.parsed_cache = Default::default();
    c.name = name.to_string();
    c.mana_cost = "{2}".into();
    c.cmc = 2.0;
    c.type_line = match of {
        Some(_) => "Enchantment".into(),
        None => format!("Creature — {sub}"),
    };
    c.oracle_text = of.map_or(String::new(), |t| {
        format!("{t}s you control get +9/+9 and have flying, haste, hexproof and indestructible.")
    });
    c.power = of.is_none().then(|| "1".into());
    c.toughness = of.is_none().then(|| "1".into());
    compile(&c)
}

fn variant(base: &Prepared, spec: &str, db: &CardDb) -> Prepared {
    let idx = |n: &str| {
        let n = &db.get(n).unwrap_or_else(|| panic!("unknown card {n}")).name;
        base.card_index(n).unwrap_or_else(|| panic!("{n} isn't in the deck"))
    };
    let mut swaps = Vec::new();
    for s in spec.split(',').filter(|s| !s.is_empty()) {
        if let Some((k, v)) = s.split_once('=') {
            if k == "deck" {
                let d = Deck::load(std::path::Path::new(v), db).expect(v);
                let count = |d: &Prepared| {
                    let mut m = std::collections::BTreeMap::<String, i32>::new();
                    for s in 0..d.library_len() {
                        *m.entry(d.cards[d.library_card(s) as usize].name.clone()).or_default() += 1;
                    }
                    m
                };
                let (x, y) = (count(base), count(&Prepared::new(&d, db)));
                let more = |x: &std::collections::BTreeMap<String, i32>,
                            y: &std::collections::BTreeMap<String, i32>| {
                    x.iter()
                        .flat_map(|(n, k)| {
                            let m = k - y.get(n).copied().unwrap_or(0);
                            std::iter::repeat_n(n.clone(), m.max(0) as usize)
                        })
                        .collect::<Vec<_>>()
                };
                let (out, add) = (more(&x, &y), more(&y, &x));
                assert_eq!(out.len(), add.len(), "{v}: another size");
                swaps.extend(out.iter().zip(&add).map(|(o, n)| (idx(o), compile(db.get(n).unwrap()))));
            } else if k == "plant" || k == "plant0" {
                let (a, b) = v.split_once('/').expect("plant=A/B");
                let any = db.get("Vampire Nighthawk").unwrap();
                let of = if k == "plant" { "Kraken" } else { "Yeti" };
                swaps.push((idx(a), planted(any, "Planted Banner", "", Some(of))));
                swaps.push((idx(b), planted(any, "Planted Kraken", "Kraken", None)));
            } else {
                swaps.push((idx(k), compile(db.get(v).unwrap_or_else(|| panic!("unknown card {v}")))));
            }
        }
    }
    let mut d = base.with_swaps(&swaps);
    let lib: Vec<u16> = (0..d.library_len()).map(|s| d.library_card(s)).collect();
    for s in spec.split(',') {
        match s {
            "nopower" => {
                let mut cut = 0;
                for (i, c) in d.cards.iter_mut().enumerate() {
                    if !lib.contains(&(i as u16)) {
                        let n = c.abilities.len();
                        c.abilities.retain(|a| !a.text.contains("odd or even"));
                        cut += n - c.abilities.len();
                    }
                }
                assert!(cut > 0, "no odd-or-even ability to remove");
            }
            "odd" | "even" | "halves" => {
                let mut k = 0;
                for i in 0..d.cards.len() {
                    if lib.contains(&(i as u16)) && d.cards[i].types & T_CREATURE != 0 {
                        let odd = s == "odd" || (s == "halves" && k % 2 == 0);
                        k += 1;
                        if (d.cards[i].mv % 2 == 1) != odd {
                            d.cards[i].mv += 1;
                        }
                    }
                }
            }
            _ => {}
        }
    }
    d
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u64 = a[2].parse().expect("games");
    let opts = |k: &str| -> Vec<String> {
        (0..a.len()).filter(|&i| a[i] == k).map(|i| a[i + 1].clone()).collect()
    };
    let opt = |k: &str| opts(k).pop();
    let seed: u64 = opt("--seed").expect("--seed").parse().expect("seed");
    let mut rules = msh_deckbuilder::league::app_rules(&dir, None);
    rules.focus_us = opt("--focus").map_or(1.3, |v| v.parse().expect("focus"));
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let load = |f: &str| Deck::load(std::path::Path::new(f), &db).expect(f);
    let deck = load(&a[1]);
    assert_eq!(deck.total_count(&rules), rules.deck_size, "the deck's size");
    let base = Prepared::new(&deck, &db);
    // Tables of every `--mix` file, played in turn: equal weights within a file, and files.
    let mut names: Vec<String> = Vec::new();
    let mut tables: Vec<Vec<Vec<Prepared>>> = Vec::new();
    for f in opts("--mix") {
        let mut v = Vec::new();
        for l in std::fs::read_to_string(&f).expect("mix file").lines() {
            if l.trim().is_empty() || l.starts_with('#') {
                continue;
            }
            let mut p = l.split('\t');
            assert_eq!(p.next().unwrap().trim(), "1", "equal weights only");
            v.push(p.map(|x| Prepared::new(&load(x.trim()), &db)).collect::<Vec<_>>());
        }
        assert!(!v.is_empty(), "{f} has no table");
        names.push(f);
        tables.push(v);
    }
    assert!(!tables.is_empty(), "--mix");
    let split: Vec<(u16, SimCard)> = opt("--split").map_or(Vec::new(), |v| {
        v.split('/')
            .map(|p| {
                let (x, y) = p.split_once('=').expect("--split A=X/B=Y");
                let find = |n: &str| db.get(n).unwrap_or_else(|| panic!("unknown card {n}"));
                let i = base.card_index(&find(x).name);
                (i.unwrap_or_else(|| panic!("{x} isn't in the deck")), compile(find(y)))
            })
            .collect()
    });
    let specs = opts("--variant");
    if !split.is_empty() {
        assert!(opt("--force").is_none(), "--split or --force, not both");
        assert!(split.len() % 2 == 0, "--split needs an even number of swaps");
    }
    let mut decks = vec![base.with_swaps(&[])];
    decks.extend(specs.iter().map(|s| variant(&base, s, &db)));
    let specs: Vec<String> = if split.is_empty() {
        specs
    } else {
        decks.insert(1, base.with_swaps(&split));
        let four = ["all", "half", "other half"].map(String::from);
        four.into_iter().chain(specs).collect()
    };
    let slots = base.library_len();
    let slot_of = |n: &str| {
        let c = base.card_index(&db.get(n).expect("card").name).expect("in the deck");
        (0..slots).find(|&s| base.library_card(s) == c).unwrap() as u8
    };
    let force = opt("--force").map(|f| {
        let (x, y) = f.split_once('/').expect("--force A/B");
        (slot_of(x), slot_of(y))
    });
    let top: usize = opt("--top").map_or(17, |v| v.parse().expect("top"));
    // (Decks by variant; the two halves change every game, so the full pack stands for them.)
    let shown: Vec<&Prepared> = if split.is_empty() {
        decks.iter().collect()
    } else {
        [&decks[0], &decks[1], &decks[1], &decks[1]].into_iter().chain(&decks[2..]).collect()
    };
    let card = |d: &Prepared, s: usize| {
        let c = &d.cards[d.library_card(s) as usize];
        serde_json::json!({"name": c.name, "mv": c.mv, "types": c.types})
    };
    let head = serde_json::json!({
        "slots": slots, "seed": seed, "games": games, "focus": rules.focus_us, "files": names,
        "sim": msh_deckbuilder::playtest::simvalues::SIM_VERSION,
        "variants": std::iter::once(String::new()).chain(specs.clone()).collect::<Vec<_>>(),
        "deals": if force.is_some() { 4 } else { 1 }, "top": top, "force": opt("--force"), "pack": split.len(),
        "cards": shown.iter().map(|d| (0..slots).map(|s| card(d, s)).collect::<Vec<_>>()).collect::<Vec<_>>(),
    });
    let mut out = std::io::BufWriter::new(std::fs::File::create(&a[3]).expect("out file"));
    writeln!(out, "{head}").unwrap();
    let out = Mutex::new(out);
    // Random streams of their own, that no neighbouring seed shares.
    let stream = |salt: u64| seed.wrapping_add(salt.wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let next = AtomicU64::new(0);
    let t0 = std::time::Instant::now();
    const CHUNK: u64 = 64;
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                loop {
                    let from = next.fetch_add(CHUNK, Relaxed);
                    if from >= games {
                        return;
                    }
                    let mut buf: Vec<u8> = Vec::new();
                    for n in from..(from + CHUNK).min(games) {
                        // The seat goes round with `n`, so the table must not move with it.
                        let k = (n / 4) as usize;
                        let f = k % tables.len();
                        let t = (k / tables.len()) % tables[f].len();
                        let ord = dealt::order(slots, seed, n);
                        buf.push((f * 16 + t) as u8);
                        buf.extend(&ord);
                        let deals: Vec<Vec<u8>> = match force {
                            None => vec![ord],
                            Some((x, y)) => {
                                // Where each lands when it is in the top cards, and when not.
                                let rest: Vec<u8> =
                                    ord.iter().copied().filter(|&c| c != x && c != y).collect();
                                let r = |salt: u64, m: usize| {
                                    dealt::order(m, stream(salt), n)[0] as usize
                                };
                                let (hx, hy) = (r(1, top), r(2, top - 1));
                                let (lx, ly) = (top + r(3, slots - top), top + r(4, slots - top - 1));
                                [(hx, hy), (hx, ly), (lx, hy), (lx, ly)]
                                    .iter()
                                    .map(|&(px, py)| {
                                        // y goes into the order without x, then x in its place.
                                        let mut v = rest.clone();
                                        v.insert(py.min(v.len()), y);
                                        v.insert(px.min(v.len()), x);
                                        v
                                    })
                                    .collect()
                            }
                        };
                        let halves: Vec<Prepared> = if split.is_empty() {
                            Vec::new()
                        } else {
                            let pick = dealt::order(split.len(), stream(5), n);
                            let (x, y) = pick.split_at(split.len() / 2);
                            [x, y]
                                .iter()
                                .map(|h| {
                                    let mut h = h.to_vec();
                                    h.sort_unstable();
                                    let sw: Vec<_> =
                                        h.iter().map(|&i| split[i as usize].clone()).collect();
                                    base.with_swaps(&sw)
                                })
                                .collect()
                        };
                        let first = if split.is_empty() { 0 } else { 2 };
                        let all = decks[..first].iter().chain(&halves).chain(&decks[first..]);
                        for d in all {
                            for o in &deals {
                                let r = dealt::game(d, &tables[f][t], &rules, seed, n, o);
                                buf.extend([r.won as u8, r.depth]);
                            }
                        }
                    }
                    out.lock().unwrap().write_all(&buf).unwrap();
                }
            });
        }
    });
    let plays = games * (specs.len() + 1) as u64 * if force.is_some() { 4 } else { 1 };
    let secs = t0.elapsed().as_secs_f64();
    eprintln!("{plays} games in {secs:.0} s ({:.0} a minute)", plays as f64 / secs * 60.0);
}
