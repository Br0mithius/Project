//! How every card of a deck is played by the bot, and how the other bots answer it.
//!
//! Plays the deck against the data folder's table (its gauntlet) and the peer field, with
//! per-card statistics on (`audit::CardEvent`; statistics never change the game), and
//! writes one section per card of the deck:
//!
//! - drawn / cast / still in hand at the end; the turn it is cast on and mana left after;
//! - what it targets (own or opponents', which cards, and how often a better-scored
//!   candidate was passed over), "finds no target";
//! - activations, damage and life it causes;
//! - as a permanent: how long it stays and how it leaves (and to which opposing cards);
//!   as a creature: attacks, blocked, chump-blocked, blocks;
//! - countered (and by what), targeted by opposing cards.
//!
//! Then the opposing cards that answer this deck's cards most, and a list of flags worth a
//! look (cards cast rarely, held often, harmful effects pointed at our own things...).
//!
//! `cargo run --release --example card_play -- <data dir> <deck file> <table games>
//! <peer games> <out file> [--check]`
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::deck::Deck;
use msh_deckbuilder::playtest::audit::CardEvent;
use msh_deckbuilder::playtest::{self, Prepared};
use std::collections::BTreeMap;
use std::fmt::Write as _;

#[derive(Default)]
struct Card {
    copies: u32,
    seen: u32,
    held: u32,
    casts: u32,
    cast_turns: Vec<u32>,
    mana_left: Vec<u32>,
    instant: u32,
    from: BTreeMap<&'static str, u32>,
    /// (kind, harmful, whose: "own"/"opp"/"none") -> count.
    targets: BTreeMap<(String, bool, &'static str), u32>,
    target_names: BTreeMap<String, u32>,
    passed_better: Vec<f32>,
    activations: BTreeMap<u8, u32>,
    damage_opp: i64,
    damage_own: i64,
    combat_dmg: i64,
    gained: i64,
    entered_left: u32,
    rounds: Vec<u32>,
    left_how: BTreeMap<String, u32>,
    left_by: BTreeMap<String, u32>,
    attacks: u32,
    blocked: u32,
    chumped_by_opp: u32,
    blocks: u32,
    chump_blocks: u32,
    countered: u32,
    countered_by: BTreeMap<String, u32>,
    targeted_by: BTreeMap<String, u32>,
    tokens_left: u32,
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

/// One decimal, or "-" when there is nothing to average.
fn f1(x: f64) -> String {
    if x.is_nan() {
        "-".into()
    } else {
        format!("{:.1}", x)
    }
}

fn avg_u(v: &[u32]) -> f64 {
    if v.is_empty() {
        f64::NAN
    } else {
        v.iter().map(|&x| x as f64).sum::<f64>() / v.len() as f64
    }
}

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let check = all.iter().any(|a| a == "--check");
    let session = msh_deckbuilder::league::session_arg(&all);
    let a: Vec<&String> = all
        .iter()
        .enumerate()
        .filter(|(i, x)| !x.starts_with("--") && (*i == 0 || all[i - 1] != "--session"))
        .map(|(_, x)| x)
        .collect();
    let dir = std::path::PathBuf::from(a[0]);
    let mut db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    db.attach_ratings(&dir);
    let deck = Deck::load(std::path::Path::new(a[1]), &db).expect("deck");
    let table_games: u64 = a[2].parse().expect("table games");
    let peer_games: u64 = a[3].parse().expect("peer games");
    let out = std::path::PathBuf::from(a[4]);
    let rules = msh_deckbuilder::league::app_rules(&dir, session);
    let me = Prepared::new(&deck, &db);
    let table = msh_deckbuilder::table::gauntlet(&msh_deckbuilder::table::Table::load(&dir), &db);
    let peers = msh_deckbuilder::table::peer_field(&db, &rules);
    let deck_names: Vec<String> = deck.cards.keys().cloned().collect();
    let mut cards: BTreeMap<String, Card> = BTreeMap::new();
    for (n, c) in &deck.cards {
        cards.entry(n.clone()).or_default().copies = *c;
    }
    if let Some(c) = &deck.commander {
        cards.entry(c.clone()).or_default().copies = 1;
    }
    // Opposing cards: what they did to ours.
    let mut opp_removal: BTreeMap<String, u32> = BTreeMap::new();
    let mut opp_kills: BTreeMap<String, u32> = BTreeMap::new();
    let mut opp_blockers: BTreeMap<String, u32> = BTreeMap::new();
    let mut games = 0u32;
    let mut wins = 0u32;
    let mut own_harm_examples: BTreeMap<String, u32> = BTreeMap::new();
    for k in 0..table_games + peer_games {
        let (pool, seed_base) = if k < table_games {
            (&table, 0x7AB1_0000u64)
        } else {
            (&peers, 0x9EE2_0000u64)
        };
        let mut picks: Vec<usize> = (0..pool.len()).collect();
        Rng::new(seed_base + k).shuffle(&mut picks);
        let seat = (k % 4) as usize;
        let mut decks: Vec<&Prepared> = picks.iter().take(3).map(|&i| &pool[i]).collect();
        decks.insert(seat, &me);
        let mut g =
            playtest::state::Game::new_audited(&decks, &rules, Rng::new(4000 + k), false, true);
        let w = playtest::play(&mut g);
        if check {
            let mut plain = playtest::state::Game::new(&decks, &rules, Rng::new(4000 + k));
            let w2 = playtest::play(&mut plain);
            let l1: Vec<i32> = g.players.iter().map(|p| p.life).collect();
            let l2: Vec<i32> = plain.players.iter().map(|p| p.life).collect();
            assert!(
                w == w2 && g.round == plain.round && l1 == l2,
                "game {} differs with statistics on",
                k
            );
        }
        games += 1;
        if w == seat {
            wins += 1;
        }
        let s = g.stats.take().unwrap();
        let ours = |x: u8| x as usize == seat;
        // Seen = not still in the library at the end (per copy).
        let mut unseen: BTreeMap<&str, u32> = BTreeMap::new();
        for e in &s.cards {
            if let CardEvent::Unseen { seat: p, name } = e {
                if ours(*p) {
                    *unseen.entry(name.as_str()).or_default() += 1;
                }
            }
        }
        for n in &deck_names {
            let c = cards.get_mut(n).unwrap();
            let u = unseen.get(n.as_str()).copied().unwrap_or(0);
            c.seen += c.copies.saturating_sub(u);
        }
        for e in &s.cards {
            match e {
                CardEvent::Cast {
                    seat: p,
                    name,
                    own_turn,
                    mana_left,
                    instant,
                    from,
                } if ours(*p) => {
                    if let Some(c) = cards.get_mut(name) {
                        c.casts += 1;
                        c.cast_turns.push(*own_turn);
                        c.mana_left.push(*mana_left);
                        c.instant += *instant as u32;
                        *c.from.entry(from).or_default() += 1;
                    }
                }
                CardEvent::Held { seat: p, name } if ours(*p) => {
                    if let Some(c) = cards.get_mut(name) {
                        c.held += 1;
                    }
                }
                CardEvent::Target {
                    seat: p,
                    src,
                    kind,
                    harmful,
                    target,
                    passed_better,
                    ..
                } => {
                    if ours(*p) {
                        if let Some(c) = cards.get_mut(src) {
                            let whose = match target {
                                None => "none",
                                Some((t, _)) if ours(*t) => "own",
                                Some(_) => "opp",
                            };
                            *c.targets
                                .entry((kind.to_string(), *harmful, whose))
                                .or_default() += 1;
                            if let Some((_, tn)) = target {
                                *c.target_names
                                    .entry(format!(
                                        "{}{}",
                                        if whose == "own" { "own " } else { "" },
                                        tn
                                    ))
                                    .or_default() += 1;
                                c.passed_better.push(*passed_better);
                            }
                            if *harmful && whose == "own" {
                                let t = target.as_ref().map(|t| t.1.clone()).unwrap_or_default();
                                *own_harm_examples
                                    .entry(format!("{} ({}) -> own {}", src, kind, t))
                                    .or_default() += 1;
                            }
                        }
                    } else if let Some((t, tn)) = target {
                        if ours(*t) && *harmful {
                            if let Some(c) = cards.get_mut(tn) {
                                *c.targeted_by
                                    .entry(format!("{} ({})", src, kind))
                                    .or_default() += 1;
                            }
                            *opp_removal.entry(src.clone()).or_default() += 1;
                        }
                    }
                }
                CardEvent::Activate {
                    seat: p,
                    name,
                    ability,
                } if ours(*p) => {
                    if let Some(c) = cards.get_mut(name) {
                        *c.activations.entry(*ability).or_default() += 1;
                    }
                }
                CardEvent::Life {
                    seat: p,
                    src,
                    to,
                    amount,
                    gain,
                    combat,
                } if ours(*p) => {
                    if let Some(c) = cards.get_mut(src) {
                        if *gain {
                            c.gained += *amount as i64;
                        } else if ours(*to) {
                            c.damage_own += *amount as i64;
                        } else {
                            c.damage_opp += *amount as i64;
                            if *combat {
                                c.combat_dmg += *amount as i64;
                            }
                        }
                    }
                }
                CardEvent::Leave {
                    seat: p,
                    name,
                    token,
                    why,
                    by,
                    rounds,
                    ..
                } if ours(*p) => {
                    let key = name.trim_end_matches(" token");
                    if let Some(c) = cards.get_mut(key) {
                        if *token {
                            c.tokens_left += 1;
                            continue;
                        }
                        c.entered_left += 1;
                        if let Some(r) = rounds {
                            c.rounds.push(*r);
                        }
                        *c.left_how.entry(why.to_string()).or_default() += 1;
                        if let Some((bs, bn)) = by {
                            let who = if ours(*bs) {
                                format!("own {}", bn)
                            } else {
                                bn.clone()
                            };
                            *c.left_by.entry(who).or_default() += 1;
                            if !ours(*bs) {
                                *opp_kills.entry(bn.clone()).or_default() += 1;
                            }
                        }
                    }
                }
                CardEvent::Attack {
                    seat: p,
                    name,
                    blockers,
                    blocker_seat,
                    chump,
                    ..
                } => {
                    if ours(*p) {
                        if let Some(c) = cards.get_mut(name) {
                            c.attacks += 1;
                            if !blockers.is_empty() {
                                c.blocked += 1;
                                for b in blockers {
                                    *opp_blockers.entry(b.clone()).or_default() += 1;
                                }
                            }
                            c.chumped_by_opp += *chump as u32;
                        }
                    } else if blocker_seat.is_some_and(ours) {
                        for b in blockers {
                            if let Some(c) = cards.get_mut(b) {
                                c.blocks += 1;
                                c.chump_blocks += *chump as u32;
                            }
                        }
                    }
                }
                CardEvent::Countered {
                    seat: p,
                    name,
                    by,
                    paid_off,
                    ..
                } if ours(*p) && !paid_off => {
                    if let Some(c) = cards.get_mut(name) {
                        c.countered += 1;
                        *c.countered_by.entry(by.clone()).or_default() += 1;
                    }
                }
                _ => {}
            }
        }
    }
    // Leaves at the game's end are not recorded: whatever is still out stayed.
    let mut o = String::new();
    let g = games as f64;
    writeln!(
        o,
        "# How {} is played ({} games: {} vs the table, {} vs the peer field; won {:.1}%)\n",
        deck.commander.as_deref().unwrap_or("the deck"),
        games,
        table_games,
        peer_games,
        100.0 * wins as f64 / g
    )
    .unwrap();
    let mut flags: Vec<String> = Vec::new();
    let mut order: Vec<&String> = cards.keys().collect();
    order.sort_by_key(|n| {
        let land = db.get(n).is_some_and(|c| c.is_land());
        (land, (*n).clone())
    });
    for n in order {
        let c = &cards[n];
        let card = db.get(n);
        let land = card.is_some_and(|c| c.is_land());
        let is_cmd = deck.commander.as_deref() == Some(n.as_str());
        let seen = if is_cmd { games } else { c.seen };
        writeln!(
            o,
            "## {}{}",
            n,
            if c.copies > 1 {
                format!(" (x{})", c.copies)
            } else {
                String::new()
            }
        )
        .unwrap();
        if let Some(cd) = card {
            writeln!(
                o,
                "{} | MV {} | {}",
                cd.type_line,
                cd.cmc,
                cd.oracle_text.replace('\n', " / ")
            )
            .unwrap();
        }
        if land {
            writeln!(
                o,
                "seen {:.2}/game; on the battlefield leaves: {}",
                seen as f64 / g,
                top(&c.left_how, 4)
            )
            .unwrap();
            if c.activations.values().sum::<u32>() > 0 {
                writeln!(o, "activations: {:?}", c.activations).unwrap();
            }
            writeln!(o).unwrap();
            continue;
        }
        let cast_rate = c.casts as f64 / seen.max(1) as f64;
        writeln!(o, "seen {:.2}/game | cast {} ({:.0}% of copies seen{}; over 100% = recast after bounce or flicker) | held at end {} ({:.0}% of seen) | cast on own turn {} avg, {} mana left, {:.0}% at instant speed{}",
            seen as f64 / g, c.casts, 100.0 * cast_rate,
            if is_cmd { ", incl. recasts" } else { "" },
            c.held, 100.0 * c.held as f64 / seen.max(1) as f64,
            f1(avg_u(&c.cast_turns)), f1(avg_u(&c.mana_left)),
            100.0 * c.instant as f64 / c.casts.max(1) as f64,
            if c.from.len() > 1 || c.from.keys().any(|k| *k != "hand") { format!(" | from {:?}", c.from) } else { String::new() }).unwrap();
        if c.countered > 0 {
            writeln!(
                o,
                "countered {} ({:.1}% of casts): {}",
                c.countered,
                100.0 * c.countered as f64 / c.casts.max(1) as f64,
                top(&c.countered_by, 4)
            )
            .unwrap();
        }
        if !c.targets.is_empty() {
            let t: Vec<String> = c
                .targets
                .iter()
                .map(|((k, h, w), n)| {
                    format!("{}{} {}: {}", k, if *h { "" } else { " (friendly)" }, w, n)
                })
                .collect();
            let pb = &c.passed_better;
            let worse = pb.iter().filter(|&&x| x > 0.5).count();
            writeln!(
                o,
                "targets: {} | most: {} | a better-scored candidate passed over {} of {} ({:.0}%)",
                t.join("; "),
                top(&c.target_names, 6),
                worse,
                pb.len(),
                100.0 * worse as f64 / pb.len().max(1) as f64
            )
            .unwrap();
            let none = c
                .targets
                .iter()
                .filter(|(k, _)| k.2 == "none")
                .map(|(_, n)| n)
                .sum::<u32>();
            let own_harm = c
                .targets
                .iter()
                .filter(|(k, _)| k.1 && k.2 == "own")
                .map(|(_, n)| n)
                .sum::<u32>();
            if own_harm > 0 {
                flags.push(format!(
                    "{}: harmful effect on our own permanent {} times",
                    n, own_harm
                ));
            }
            if none as f64 > 0.25 * c.casts.max(1) as f64 && none >= 5 {
                flags.push(format!(
                    "{}: found no target {} times ({} casts)",
                    n, none, c.casts
                ));
            }
        }
        if !c.activations.is_empty() {
            writeln!(
                o,
                "activations (ability index: count): {:?} ({:.2} per game seen)",
                c.activations,
                c.activations.values().sum::<u32>() as f64 / seen.max(1) as f64
            )
            .unwrap();
        }
        if c.damage_opp + c.damage_own + c.gained > 0 {
            writeln!(o, "damage/life loss to opponents {:.2}/game ({:.2} combat), to us {:.2}/game, life gained {:.2}/game",
                c.damage_opp as f64 / g, c.combat_dmg as f64 / g, c.damage_own as f64 / g, c.gained as f64 / g).unwrap();
        }
        if c.entered_left > 0
            || card.is_some_and(|cd| {
                !cd.type_line.contains("Instant") && !cd.type_line.contains("Sorcery")
            })
        {
            let stayed = c.casts.saturating_sub(c.entered_left + c.countered);
            writeln!(o, "on the battlefield: left {} times (avg {:.1} rounds), stayed to the end ~{} | how: {} | by: {}",
                c.entered_left, avg_u(&c.rounds), stayed, top(&c.left_how, 6), top(&c.left_by, 6)).unwrap();
        }
        if c.tokens_left > 0 {
            writeln!(o, "its tokens left the battlefield {} times", c.tokens_left).unwrap();
        }
        if c.attacks + c.blocks > 0 || card.is_some_and(|cd| cd.is_creature()) {
            writeln!(o, "combat: {} attacks ({:.2} per cast), blocked {:.0}%, chump-blocked {} | blocks {} (chump {})",
                c.attacks, c.attacks as f64 / c.casts.max(1) as f64,
                100.0 * c.blocked as f64 / c.attacks.max(1) as f64, c.chumped_by_opp, c.blocks, c.chump_blocks).unwrap();
        }
        if !c.targeted_by.is_empty() {
            writeln!(
                o,
                "targeted by opponents {} times: {}",
                c.targeted_by.values().sum::<u32>(),
                top(&c.targeted_by, 6)
            )
            .unwrap();
        }
        writeln!(o).unwrap();
        if seen >= 30 && cast_rate < 0.5 && !is_cmd {
            flags.push(format!(
                "{}: cast only {:.0}% of the times seen (held at end {})",
                n,
                100.0 * cast_rate,
                c.held
            ));
        }
    }
    writeln!(o, "# Opposing cards that answer ours\n").unwrap();
    writeln!(
        o,
        "harmful targets on our things: {}\n",
        top(&opp_removal, 15)
    )
    .unwrap();
    writeln!(
        o,
        "removed / killed our permanents: {}\n",
        top(&opp_kills, 15)
    )
    .unwrap();
    writeln!(o, "blocked our attackers: {}\n", top(&opp_blockers, 15)).unwrap();
    writeln!(o, "# Flags\n").unwrap();
    for f in &flags {
        writeln!(o, "- {}", f).unwrap();
    }
    if !own_harm_examples.is_empty() {
        writeln!(
            o,
            "\nharmful effects on our own permanents: {}",
            top(&own_harm_examples, 20)
        )
        .unwrap();
    }
    std::fs::write(&out, &o).expect("write");
    println!("{}", o);
}
