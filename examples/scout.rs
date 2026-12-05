//! Scouting the table: for each opponent deck at the data folder's next table, which of its
//! cards hurt this deck most, what of ours they take off the battlefield, which of our cards
//! answer them, and this deck's win rate in the games each card was cast against the games
//! it wasn't (a pointer, not a measurement: a card cast often is also a card from a game
//! that went long).
//!
//! `cargo run --release --example scout -- <data dir> <deck file> <games> <out file>
//! [--session N]`
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::audit::CardEvent;
use msh_deckbuilder::playtest::{self, Prepared};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

#[derive(Default)]
struct OppCard {
    /// Games it was cast in (at least once), and how many of those we won.
    games_cast: u32,
    won_cast: u32,
    casts: u32,
    damage_to_us: i64,
    /// Our permanents it took off the battlefield (or pointed harm at), by name.
    removed: BTreeMap<String, u32>,
    harmed: u32,
    /// Our cards that removed it, by name.
    answered_by: BTreeMap<String, u32>,
    /// It dealt the last life loss when we were knocked out.
    killed_us: u32,
}

#[derive(Default)]
struct OppDeck {
    commander: String,
    games: u32,
    we_won: u32,
    they_won: u32,
    cards: BTreeMap<String, OppCard>,
    knocked_us_out: u32,
}

fn top(m: &BTreeMap<String, u32>, n: usize) -> String {
    let mut v: Vec<(&String, &u32)> = m.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    v.iter()
        .take(n)
        .map(|(k, c)| format!("{} {}", k, c))
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() {
    let all: Vec<String> = std::env::args().collect();
    let session = msh_deckbuilder::league::session_arg(&all);
    let a: Vec<&String> = all
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(i, x)| !x.starts_with("--") && all[i - 1] != "--session")
        .map(|(_, x)| x)
        .collect();
    let dir = std::path::PathBuf::from(a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let deck = Deck::load(std::path::Path::new(a[1]), &db).expect("deck");
    let games: u64 = a[2].parse().expect("games");
    let out = std::path::PathBuf::from(a[3]);
    let rules = msh_deckbuilder::league::app_rules(&dir, session);
    let me = Prepared::new(&deck, &db);
    let table = msh_deckbuilder::table::Table::load(&dir);
    let named = table.next_decks(&db);
    let opps: Vec<(String, Prepared)> = named
        .iter()
        .map(|(n, d)| (n.clone(), Prepared::new(d, &db)))
        .collect();
    let mut decks: Vec<OppDeck> = named
        .iter()
        .map(|(_, d)| OppDeck {
            commander: d.commander.clone().unwrap_or_default(),
            ..Default::default()
        })
        .collect();
    let mut wins = 0u32;
    let per_game = 3.min(opps.len());
    for k in 0..games {
        let mut picks: Vec<usize> = (0..opps.len()).collect();
        Rng::new(0x5C07_0000 + k).shuffle(&mut picks);
        picks.truncate(per_game);
        let seat = (k % (per_game as u64 + 1)) as usize;
        // Seat -> table index (None for us).
        let mut who: Vec<Option<usize>> = picks.iter().map(|&i| Some(i)).collect();
        who.insert(seat, None);
        let table_decks: Vec<&Prepared> =
            who.iter().map(|w| w.map_or(&me, |i| &opps[i].1)).collect();
        let mut g = playtest::state::Game::new_audited(
            &table_decks,
            &rules,
            Rng::new(7000 + k),
            false,
            true,
        );
        let w = playtest::play(&mut g);
        let won = w == seat;
        wins += won as u32;
        let s = g.stats.take().unwrap();
        for (p, wi) in who.iter().enumerate() {
            if let Some(i) = wi {
                decks[*i].games += 1;
                decks[*i].we_won += won as u32;
                decks[*i].they_won += (w == p) as u32;
            }
        }
        let opp_of = |x: u8| who.get(x as usize).copied().flatten();
        let mut cast_this_game: BTreeSet<(usize, String)> = BTreeSet::new();
        // The last life loss to us, by seat and card.
        let mut last_hit: Option<(usize, String)> = None;
        for e in &s.cards {
            match e {
                CardEvent::Cast { seat: p, name, .. } => {
                    if let Some(i) = opp_of(*p) {
                        decks[i].cards.entry(name.clone()).or_default().casts += 1;
                        cast_this_game.insert((i, name.clone()));
                    }
                }
                CardEvent::Life {
                    seat: p,
                    src,
                    to,
                    amount,
                    gain: false,
                    ..
                } if *to as usize == seat => {
                    if let Some(i) = opp_of(*p) {
                        decks[i].cards.entry(src.clone()).or_default().damage_to_us +=
                            *amount as i64;
                        last_hit = Some((i, src.clone()));
                    }
                }
                CardEvent::Target {
                    seat: p,
                    src,
                    harmful: true,
                    target: Some((t, tn)),
                    ..
                } if *t as usize == seat => {
                    if let Some(i) = opp_of(*p) {
                        let c = decks[i].cards.entry(src.clone()).or_default();
                        c.harmed += 1;
                        let _ = tn;
                    }
                }
                CardEvent::Leave {
                    seat: p,
                    name,
                    token,
                    by: Some((bs, bn)),
                    ..
                } => {
                    if *p as usize == seat && !token {
                        if let Some(i) = opp_of(*bs) {
                            *decks[i]
                                .cards
                                .entry(bn.clone())
                                .or_default()
                                .removed
                                .entry(name.clone())
                                .or_default() += 1;
                        }
                    } else if *bs as usize == seat {
                        if let Some(i) = opp_of(*p) {
                            let key = name.trim_end_matches(" token").to_string();
                            *decks[i]
                                .cards
                                .entry(key)
                                .or_default()
                                .answered_by
                                .entry(bn.clone())
                                .or_default() += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        for (i, n) in &cast_this_game {
            let c = decks[*i].cards.get_mut(n).unwrap();
            c.games_cast += 1;
            c.won_cast += won as u32;
        }
        if let Some(e) = s.elims.iter().find(|e| e.seat == seat) {
            if let Some(i) = e.by.and_then(|b| opp_of(b as u8)) {
                decks[i].knocked_us_out += 1;
                if let Some((li, card)) = &last_hit {
                    if *li == i {
                        decks[i].cards.entry(card.clone()).or_default().killed_us += 1;
                    }
                }
            }
        }
    }
    let mut o = String::new();
    writeln!(
        o,
        "# Scouting the table for {} ({} games, {} of the table's decks each; won {:.1}%)\n",
        deck.commander.as_deref().unwrap_or("the deck"),
        games,
        per_game,
        100.0 * wins as f64 / games as f64
    )
    .unwrap();
    for (d, (player, _)) in decks.iter().zip(&opps) {
        let g = d.games.max(1) as f64;
        let base = d.we_won as f64 / g;
        writeln!(
            o,
            "## {} - {}\n{} games together: we won {:.1}%, they won {:.1}%; they knocked us out {} times\n",
            player,
            d.commander,
            d.games,
            100.0 * base,
            100.0 * d.they_won as f64 / g,
            d.knocked_us_out
        )
        .unwrap();
        // Ranked by how much the card hurts us: damage, removal and the win-rate gap.
        let mut v: Vec<(&String, &OppCard)> = d.cards.iter().filter(|(_, c)| c.casts > 0).collect();
        let hurt = |c: &OppCard| {
            c.damage_to_us as f64 / g
                + 3.0 * c.removed.values().sum::<u32>() as f64 / g
                + 4.0 * c.killed_us as f64 / g
        };
        v.sort_by(|x, y| hurt(y.1).partial_cmp(&hurt(x.1)).unwrap());
        writeln!(o, "| Card | Cast in % of games | Our win % when cast (vs {:.0}%) | Damage to us /game | Removed of ours | Knockouts | Our answers |", 100.0 * base).unwrap();
        writeln!(o, "|---|---|---|---|---|---|---|").unwrap();
        for (n, c) in v.iter().take(15) {
            let wr_cast = 100.0 * c.won_cast as f64 / c.games_cast.max(1) as f64;
            let not_g = d.games - c.games_cast;
            let wr_not = 100.0 * (d.we_won - c.won_cast) as f64 / not_g.max(1) as f64;
            writeln!(
                o,
                "| {} | {:.0}% | {:.0}% (not cast: {:.0}%) | {:.2} | {} ({}) | {} | {} |",
                n,
                100.0 * c.games_cast as f64 / g,
                wr_cast,
                wr_not,
                c.damage_to_us as f64 / g,
                c.removed.values().sum::<u32>(),
                top(&c.removed, 3),
                c.killed_us,
                top(&c.answered_by, 3)
            )
            .unwrap();
        }
        writeln!(o).unwrap();
    }
    std::fs::write(&out, &o).expect("write");
    println!("{}", o);
}
