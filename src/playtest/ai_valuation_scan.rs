//! The valuation scan: does the bot's value of a card respond to the thing that makes the
//! card good? For every card in `data/cards.json` it asks the planner's own functions
//! (`options`, `spell_value`, `ability_now`) on small boards that differ in one thing (the
//! X paid, the creatures / graveyard / lands / life counted, the kicker affordable) and
//! lists the cards whose value doesn't move. Re-run with
//! `cargo test --release --lib valuation_scan -- --ignored --nocapture`; the list is
//! written to `research/audit/bot_valuation_scan.txt`.
//! Below it, the unit tests of the ratings the scan led to.

use super::super::*;
use super::*;
use crate::card::Card;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;

const BEAR: u16 = 1;
const OGRE: u16 = 2;
const KNIGHT: u16 = 3;
const DRAGON: u16 = 4;
const RELIC: u16 = 5;
const BANNER: u16 = 6;
const LANDS: u16 = 7;

fn filler(name: &str, cost: &str, ty: &str, text: &str, pt: Option<(&str, &str)>) -> Card {
    Card {
        name: name.into(),
        mana_cost: cost.into(),
        cmc: crate::card::symbols_in(cost)
            .iter()
            .map(|s| s.parse::<f32>().unwrap_or(1.0))
            .sum(),
        type_line: ty.into(),
        oracle_text: text.into(),
        power: pt.map(|x| x.0.into()),
        toughness: pt.map(|x| x.1.into()),
        ..Default::default()
    }
}

/// The probed card (index 0) and the probe board's fillers.
pub(super) fn deck(cards: &[Card]) -> Prepared {
    let mut all = vec![
        cards[0].clone(),
        filler("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        filler("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        filler(
            "Knight",
            "{2}{W}{W}",
            "Creature — Human Knight",
            "",
            Some(("4", "4")),
        ),
        filler(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        filler("Relic", "{1}", "Artifact", "", None),
        filler("Banner", "{1}{W}", "Enchantment", "", None),
    ];
    for (name, c) in [
        ("Plains", 'W'),
        ("Island", 'U'),
        ("Swamp", 'B'),
        ("Mountain", 'R'),
        ("Forest", 'G'),
    ] {
        all.push(Card::basic_land(name, c));
    }
    all.extend(cards[1..].iter().cloned());
    Prepared {
        family: crate::playtest::new_family(),
        cards: all.iter().map(compile).collect(),
        library: Vec::new(),
        commanders: Vec::new(),
        ai_flags: 0,
        ai_profile: 0,
    }
}

/// What a scan board holds: our creatures, each opponent's, cards in every graveyard, our
/// lands, our life, our artifacts, each opponent's, our enchantments, and the Bears in
/// every hand.
#[derive(Clone, Copy)]
pub(super) struct Cfg {
    pub mine: usize,
    pub theirs: usize,
    pub gy: usize,
    pub lands: usize,
    pub life: i32,
    pub arts: usize,
    pub their_arts: usize,
    pub ench: usize,
    pub hand: usize,
}

pub(super) const BASE: Cfg = Cfg {
    mine: 3,
    theirs: 3,
    gy: 3,
    lands: 10,
    life: 40,
    arts: 1,
    their_arts: 1,
    ench: 1,
    hand: 3,
};

/// A four-player board in round 5, our main phase: creatures cycle 2/2, 3/3, 4/4, 6/6 flyer;
/// graveyards cycle Dragon, Ogre, Relic, Bear; each opponent has five lands; libraries hold
/// 30 cards (basics and Ogres alternating). The probed card is not on it yet.
pub(super) fn board<'a>(d: &'a Prepared, cfg: Cfg) -> Game<'a> {
    let rules = Rules {
        starting_life: 40,
        ..Rules::default()
    };
    let mut g = Game::new(&[d, d, d, d], &rules, Rng::new(11));
    g.round = 5;
    g.active = 0;
    for p in 0..4 {
        let pl = &mut g.players[p];
        pl.hand = vec![BEAR; cfg.hand];
        pl.library = (0..30)
            .map(|k| {
                if k % 2 == 0 {
                    LANDS + (k / 2) % 5
                } else {
                    OGRE
                }
            })
            .collect();
        pl.graveyard = (0..cfg.gy)
            .map(|k| [DRAGON, OGRE, RELIC, BEAR][k % 4])
            .collect();
        pl.command.clear();
        let (creatures, arts, ench, lands) = if p == 0 {
            (cfg.mine, cfg.arts, cfg.ench, cfg.lands)
        } else {
            (cfg.theirs, cfg.their_arts, 1, 5)
        };
        let mut put = |idx: u16| {
            let i = g.enter_card(p, idx, p, false).unwrap();
            g.perms[i].sick = false;
        };
        for k in 0..creatures {
            put([BEAR, OGRE, KNIGHT, DRAGON][k % 4]);
        }
        for _ in 0..arts {
            put(RELIC);
        }
        for _ in 0..ench {
            put(BANNER);
        }
        for k in 0..lands {
            put(LANDS + (k % 5) as u16);
        }
    }
    g.players[0].life = cfg.life;
    g.pending.clear();
    g.recalc();
    g.begin_turn_extra();
    g
}

/// Puts card `idx` of ours onto the battlefield without its enters triggers.
pub(super) fn enter(g: &mut Game, idx: u16) -> Option<u32> {
    let i = g.enter_card(0, idx, 0, false)?;
    g.perms[i].sick = false;
    let id = g.perms[i].id;
    g.pending.clear();
    g.recalc();
    Some(id)
}

/// The planner's casts of the card at hand slot `h`: (value, mana, X).
pub(super) fn casts(g: &Game, h: usize) -> Vec<(f32, u32, Option<u16>)> {
    options(g, 0, false)
        .into_iter()
        .filter_map(|(v, m, act)| match act {
            Act::Cast(Src::Hand(k), o) if k == h && !o.back => Some((v, m, o.x)),
            _ => None,
        })
        .collect()
}

/// The planner's activation of ability `k` of permanent `id`: (value, mana).
fn activation(g: &Game, id: u32, k: usize) -> Option<(f32, u32)> {
    options(g, 0, false)
        .into_iter()
        .find_map(|(v, m, act)| match act {
            Act::Activate(i, a) if i == id && a == k => Some((v, m)),
            _ => None,
        })
}

fn valued_now(t: &Trig) -> bool {
    matches!(
        t,
        Trig::Spell
            | Trig::Enters
            | Trig::Activated { .. }
            | Trig::PowerUp(_)
            | Trig::Loyalty(_)
            | Trig::Chapter(_)
    )
}

fn from_play(t: &Trig) -> bool {
    matches!(
        t,
        Trig::Activated { .. } | Trig::PowerUp(_) | Trig::Loyalty(_)
    )
}

fn f(v: f32) -> String {
    format!("{:.2}", v)
}

fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.005
}

const DIMS: [&str; 9] = [
    "my creatures 1/6",
    "their creatures 1/6",
    "graveyards 1/8",
    "my lands 2/8",
    "my life 20/60",
    "artifacts 0/5",
    "my enchantments 0/5",
    "hands 1/6",
    "everything",
];

fn dim_cfgs(d: usize) -> (Cfg, Cfg) {
    let (mut lo, mut hi) = (BASE, BASE);
    let all = d == 8;
    if d == 0 || all {
        (lo.mine, hi.mine) = (1, 6);
    }
    if d == 1 || all {
        (lo.theirs, hi.theirs) = (1, 6);
    }
    if d == 2 || all {
        (lo.gy, hi.gy) = (1, 8);
    }
    if d == 3 || all {
        (lo.lands, hi.lands) = (2, 8);
    }
    if d == 4 || all {
        (lo.life, hi.life) = (20, 60);
    }
    if d == 5 || all {
        (lo.arts, hi.arts) = (0, 5);
        (lo.their_arts, hi.their_arts) = (0, 5);
    }
    if d == 6 || all {
        (lo.ench, hi.ench) = (0, 5);
    }
    if d == 7 || all {
        (lo.hand, hi.hand) = (1, 6);
    }
    (lo, hi)
}

const PHRASES: [&str; 5] = [
    "for each",
    "equal to the number of",
    "x is the number",
    "where x is",
    "equal to",
];

/// The board dimensions the text after a scaling phrase counts.
fn dims_of(text: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for ph in PHRASES {
        for (at, _) in text.match_indices(ph) {
            let tail: String = text[at + ph.len()..].chars().take(70).collect();
            let tail = tail.replace("nonland", "");
            let tail = tail.split('.').next().unwrap_or("");
            let has = |ws: &[&str]| ws.iter().any(|w| tail.contains(w));
            if has(&["graveyard"]) {
                out.push(2);
            } else if has(&["creature", "power", "toughness"]) {
                out.extend([0, 1]);
            } else if has(&[
                "land", "forest", "swamp", "island", "mountain", "plains", "basic",
            ]) {
                out.push(3);
            } else if has(&["artifact", "equipment", "treasure"]) {
                out.push(5);
            } else if has(&["enchantment", "aura"]) {
                out.push(6);
            } else if has(&["life"]) {
                out.push(4);
            } else if has(&["hand"]) {
                out.push(7);
            } else if has(&["permanent"]) {
                out.extend([0, 5]);
            }
        }
    }
    out.sort();
    out.dedup();
    if out.is_empty() {
        out.push(8);
    }
    out
}

fn deck_names(path: &std::path::Path) -> HashSet<String> {
    crate::vfs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let (n, name) = l.split_once(' ')?;
            n.parse::<u32>().ok().map(|_| name.trim().to_string())
        })
        .collect()
}

/// Developer aid: the bot-valuation scan (see the module docs).
#[test]
#[ignore]
fn valuation_scan() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let db = crate::db::CardDb::load(&root.join("data/cards.json")).unwrap();
    let decks = root.join("league_data/decks");
    let mut thanos = deck_names(&decks.join("Brom - Thanos Session 5 (tested).txt"));
    thanos.extend(deck_names(
        &decks.join("Brom - Thanos Session 6 singleton (tested).txt"),
    ));
    let mut table = HashSet::new();
    for n in ["Drake.txt", "Will.txt", "JD.txt"] {
        table.extend(deck_names(&decks.join(n)));
    }
    let field = deck_names(&root.join("data/peer_field.txt"));
    let trade = crate::vfs::read_to_string(root.join("research/TRADE_TARGETS.md")).unwrap_or_default();
    let marks = |name: &str| {
        let mut m = String::new();
        if thanos.contains(name) {
            m.push_str("THANOS ");
        }
        if table.contains(name) {
            m.push_str("TABLE ");
        }
        if field.contains(name) {
            m.push_str("FIELD ");
        }
        if trade.contains(name) {
            m.push_str("TRADE ");
        }
        if m.is_empty() {
            "-".to_string()
        } else {
            m.trim().to_string()
        }
    };
    let mut cards: Vec<&Card> = db.cards.iter().collect();
    cards.sort_by(|a, b| a.name.cmp(&b.name));
    cards.dedup_by(|a, b| a.name == b.name);

    // Section -> lines; flagged counts.
    let mut sec: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut kinds: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut n_x = 0;
    for card in &cards {
        let d = deck(&[(*card).clone()]);
        let c = &d.cards[0];
        if c.is(T_LAND) && c.abilities.is_empty() {
            continue;
        }
        let text = card.oracle_text.replace('\n', " / ");
        let tail = format!("[{}] {}", marks(&card.name), text);
        let head = format!("{} {}", card.name, card.mana_cost);
        let in_hand = |cfg: Cfg| {
            let mut g = board(&d, cfg);
            g.players[0].hand.push(0);
            g
        };
        let h = BASE.hand;

        // (a) X in the cost.
        if c.cost.x && !c.is(T_LAND) {
            n_x += 1;
            if c.is_permanent() {
                let vals: Vec<String> = [2, 6, 12]
                    .iter()
                    .map(|extra| {
                        let g = in_hand(Cfg {
                            lands: c.cost.total() as usize + extra,
                            ..BASE
                        });
                        casts(&g, h)
                            .first()
                            .map_or("n/a".into(), |x| format!("{} for {} mana", f(x.0), x.1))
                    })
                    .collect();
                let nums: Vec<&str> = vals
                    .iter()
                    .filter(|v| *v != "n/a")
                    .filter_map(|v| v.split(' ').next())
                    .collect();
                let flat = nums.len() < 2 || nums.iter().all(|n| *n == nums[0]);
                sec.entry("a2 X PERMANENTS (spare mana 2 / 6 / 12; the engine pays half on X)")
                    .or_default()
                    .push(format!(
                        "{} | {} | {} | {}",
                        if flat { "FLAT" } else { "ok  " },
                        head,
                        vals.join(" ; "),
                        tail
                    ));
            } else {
                // (Two creatures of ours, four of each opponent's: a 6/6 to reach for.)
                let g = in_hand(Cfg {
                    lands: 15,
                    mine: 2,
                    theirs: 4,
                    ..BASE
                });
                let v: Vec<f32> = [1, 3, 6]
                    .iter()
                    .map(|&x| {
                        let outer = g.ext.value_x.replace(Some(x));
                        let v = spell_value(&g, 0, 0, false, false);
                        g.ext.value_x.set(outer);
                        v
                    })
                    .collect();
                let g2 = in_hand(Cfg {
                    lands: c.cost.total() as usize + 6,
                    mine: 2,
                    theirs: 4,
                    ..BASE
                });
                let offered = casts(&g2, h);
                let sized_by_engine = offered.iter().all(|o| o.2.is_none());
                let status = if sized_by_engine {
                    "ENGINE-SIZED"
                } else if same(v[0], v[1]) && same(v[1], v[2]) {
                    "FLAT"
                } else if v[2] < v[0] - 0.005 || v[1] < v[0] - 0.005 {
                    "DECREASES"
                } else if (v[2] - v[0]) / 5.0 < 0.3 {
                    "WEAK (<0.3 a mana)"
                } else {
                    "ok"
                };
                let plan: Vec<String> = offered
                    .iter()
                    .map(|o| format!("X={:?}: {} for {}", o.2.unwrap_or(0), f(o.0), o.1))
                    .collect();
                sec.entry("a1 X SPELLS (value at X = 1 / 3 / 6; then what the planner is offered with 6 spare mana)")
                    .or_default()
                    .push(format!(
                        "{} | {} | {} / {} / {} | planner: {} | {}",
                        status,
                        head,
                        f(v[0]),
                        f(v[1]),
                        f(v[2]),
                        plan.join(", "),
                        tail
                    ));
            }
        }
        // X in an activated ability's cost.
        for (k, a) in c.abilities.iter().enumerate() {
            let Trig::Activated { extra, .. } = &a.trig else {
                continue;
            };
            if extra.x == 0 || extra.from_graveyard || extra.from_hand {
                continue;
            }
            n_x += 1;
            let vals: Vec<Option<(f32, u32)>> = [4, 8, 13]
                .iter()
                .map(|&lands| {
                    let mut g = board(&d, Cfg { lands, ..BASE });
                    let id = enter(&mut g, 0)?;
                    activation(&g, id, k)
                })
                .collect();
            let nums: Vec<f32> = vals.iter().flatten().map(|x| x.0).collect();
            let flat = nums.len() < 2 || nums.iter().all(|&x| same(x, nums[0]));
            let shown: Vec<String> = vals
                .iter()
                .map(|x| x.map_or("n/a".into(), |x| format!("{} for {} mana", f(x.0), x.1)))
                .collect();
            sec.entry("a3 X ABILITIES (4 / 8 / 13 lands; the engine pays all spare mana on X)")
                .or_default()
                .push(format!(
                    "{} | {} | {} | ability: {} | {}",
                    if flat { "FLAT" } else { "ok  " },
                    head,
                    shown.join(" ; "),
                    a.text,
                    tail
                ));
        }

        // (b) Scaling effects.
        let lower = card.oracle_text.to_lowercase();
        if PHRASES.iter().any(|p| lower.contains(p)) && !c.is(T_LAND) {
            let mut any_valued = false;
            for (k, a) in c.abilities.iter().enumerate() {
                if !PHRASES.iter().any(|p| a.text.contains(p)) || !valued_now(&a.trig) {
                    continue;
                }
                any_valued = true;
                let dims = dims_of(&a.text);
                let mut shown = Vec::new();
                let mut moved = false;
                for &dm in &dims {
                    let (lo, hi) = dim_cfgs(dm);
                    let val = |cfg: Cfg| -> Option<f32> {
                        if from_play(&a.trig) {
                            let mut g = board(&d, cfg);
                            let id = enter(&mut g, 0)?;
                            Some(ability_now(
                                &g,
                                0,
                                &g.players[0].cards[0].abilities[k],
                                Some(id),
                            ))
                        } else {
                            let g = in_hand(cfg);
                            Some(spell_value(&g, 0, 0, false, false))
                        }
                    };
                    match (val(lo), val(hi)) {
                        (Some(x), Some(y)) => {
                            moved |= !same(x, y);
                            shown.push(format!("{}: {} -> {}", DIMS[dm], f(x), f(y)));
                        }
                        _ => shown.push(format!("{}: n/a", DIMS[dm])),
                    }
                }
                let key = if moved {
                    "b2 SCALING, value moves (for reference)"
                } else {
                    "b1 SCALING EFFECTS WHOSE VALUE DOES NOT MOVE with the thing counted"
                };
                sec.entry(key).or_default().push(format!(
                    "{} | {} | ability: {} | {}",
                    head,
                    shown.join(" ; "),
                    a.text,
                    tail
                ));
            }
            if !any_valued && c.is_permanent() {
                // Statics and triggers: the cast is valued by the card's fixed engine value.
                let v: Vec<String> = [0usize, 8]
                    .iter()
                    .map(|&dm| {
                        let (lo, hi) = dim_cfgs(dm);
                        let x = spell_value(&in_hand(lo), 0, 0, false, false);
                        let y = spell_value(&in_hand(hi), 0, 0, false, false);
                        format!("{}: {} -> {}", DIMS[dm], f(x), f(y))
                    })
                    .collect();
                sec.entry("b3 SCALING in a static or trigger of a permanent (cast value is the card's fixed engine value)")
                    .or_default()
                    .push(format!("{} | {} | {}", head, v.join(" ; "), tail));
            }
        }

        // (c) Effects rated by the catch-all.
        {
            let mut g = board(&d, BASE);
            let src = if c.is_permanent() {
                enter(&mut g, 0)
            } else {
                None
            };
            let mut total = 0;
            CATCH_ALL.with(|x| *x.borrow_mut() = Some(Vec::new()));
            let back: &[SimAbility] = c.back.as_ref().map_or(&[], |b| &b.abilities);
            for a in c.abilities.iter().chain(back.iter()) {
                if valued_now(&a.trig) && !mana_only(a) {
                    total += a.effects.len();
                    ability_now(&g, 0, a, src);
                }
            }
            let hits = CATCH_ALL
                .with(|x| x.borrow_mut().take())
                .unwrap_or_default();
            if !hits.is_empty() {
                let mut sig = hits.clone();
                sig.sort();
                sig.dedup();
                for s in &sig {
                    kinds.entry(s.clone()).or_default().push(card.name.clone());
                }
                let key = if hits.len() >= total {
                    "c1 EVERY effect valued now falls to the catch-all (flat whatever the board)"
                } else {
                    "c2 SOME effects fall to the catch-all (for reference)"
                };
                sec.entry(key).or_default().push(format!(
                    "{} | {} of {} effects: {} | {}",
                    head,
                    hits.len(),
                    total,
                    sig.join(", "),
                    tail
                ));
            }
        }

        // Every card's values on the standard board, to compare two runs.
        if !c.is(T_LAND) {
            let cast = spell_value(&in_hand(BASE), 0, 0, false, false);
            let mut line = format!("{} | cast {}", card.name, f(cast));
            if c.is_permanent() {
                let mut g = board(&d, BASE);
                if let Some(id) = enter(&mut g, 0) {
                    for (k, a) in g.players[0].cards[0].abilities.iter().enumerate() {
                        if from_play(&a.trig) && !mana_only(a) {
                            write!(line, " | #{} {}", k, f(ability_now(&g, 0, a, Some(id))))
                                .unwrap();
                        }
                    }
                }
            }
            sec.entry(
                "z EVERY CARD on the standard board (cast value; each ability's value from play)",
            )
            .or_default()
            .push(line);
        }

        // (d) Kicker, overload, modes.
        for (what, extra) in [("kicker", c.kicker), ("overload", c.overload)] {
            let Some(extra) = extra else { continue };
            let v0 = spell_value(&in_hand(Cfg { lands: 1, ..BASE }), 0, 0, false, false);
            let g = in_hand(Cfg { lands: 15, ..BASE });
            let v1 = spell_value(&g, 0, 0, false, false);
            let planned = casts(&g, h)
                .first()
                .map_or("n/a".into(), |x| format!("{} for {} mana", f(x.0), x.1));
            let key = if same(v0, v1) {
                "d1 KICKER / OVERLOAD: same value with and without"
            } else {
                "d3 KICKER / OVERLOAD, value moves (for reference)"
            };
            sec.entry(key).or_default().push(format!(
                "{} | {} {}: unaffordable {} / affordable {} (planner: {}) | {}",
                head,
                what,
                extra.total(),
                f(v0),
                f(v1),
                planned,
                tail
            ));
        }
        for a in c
            .abilities
            .iter()
            .filter(|a| a.modal && valued_now(&a.trig))
        {
            let mut g = board(&d, BASE);
            let src = if c.is_permanent() {
                enter(&mut g, 0)
            } else {
                None
            };
            let groups = a.mode_groups();
            if groups.len() < 2 {
                continue;
            }
            let vals: Vec<f32> = groups
                .into_iter()
                .enumerate()
                .map(|(m, r)| {
                    let (t, cr) = a.mode_text(m);
                    a.effects[r]
                        .iter()
                        .map(|e| effect_now_with(&g, 0, e, t, src, cr, false))
                        .sum()
                })
                .collect();
            if vals.iter().all(|&x| same(x, vals[0])) {
                sec.entry("d2 MODES: every mode has the same value")
                    .or_default()
                    .push(format!(
                        "{} | modes {} | {}",
                        head,
                        vals.iter().map(|&x| f(x)).collect::<Vec<_>>().join(" / "),
                        tail
                    ));
            }
        }
    }

    let mut out = String::new();
    writeln!(
        out,
        "BOT VALUATION SCAN ({} cards; {} with X in a cost)\n\
         Re-run: cargo test --release --lib valuation_scan -- --ignored --nocapture\n\
         Marks: THANOS = in a Thanos list, TABLE = Drake / Will / JD, FIELD = data/peer_field.txt, \
         TRADE = named in research/TRADE_TARGETS.md.\n\
         Board: 4 players at 40 life, round 5, each with 3 creatures (2/2, 3/3, 4/4), an artifact, \
         an enchantment, 3 cards in hand and 3 in the graveyard; we have 10 lands unless said.\n",
        cards.len(),
        n_x
    )
    .unwrap();
    writeln!(out, "COUNTS").unwrap();
    for (k, v) in &sec {
        let flagged = if k.contains("for reference") || k.starts_with("z ") {
            0
        } else {
            v.iter()
                .filter(|l| !l.starts_with("ok") && !l.starts_with("ENGINE-SIZED"))
                .count()
        };
        writeln!(out, "  {:4} lines, {:4} flagged | {}", v.len(), flagged, k).unwrap();
    }
    writeln!(out, "\nCATCH-ALL EFFECT KINDS (cards)").unwrap();
    let mut ks: Vec<_> = kinds.iter().collect();
    ks.sort_by_key(|k| std::cmp::Reverse(k.1.len()));
    for (k, v) in ks {
        let some: Vec<&str> = v.iter().take(4).map(|s| s.as_str()).collect();
        writeln!(out, "  {:4} | {} | e.g. {}", v.len(), k, some.join("; ")).unwrap();
    }
    for (k, v) in &sec {
        writeln!(out, "\n== {} ({})", k, v.len()).unwrap();
        let mut v = v.clone();
        // The owner's cards first.
        v.sort_by_key(|l| {
            if l.contains("[THANOS") {
                0
            } else if l.contains("TABLE") {
                1
            } else if l.contains("FIELD") || l.contains("TRADE") {
                2
            } else {
                3
            }
        });
        for l in v {
            writeln!(out, "{}", l).unwrap();
        }
    }
    let path = root.join("research/audit/bot_valuation_scan.txt");
    crate::vfs::write(&path, &out).unwrap();
    println!("{}", out);
}

// ---------------------------------------------------------------------------------------
// The ratings the scan led to: each value moves with what makes the card good.

fn db_deck(name: &str) -> Prepared {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
    deck(&[db.get(name).unwrap().clone()])
}

/// The board with the probed card as our only card in hand.
fn holding<'a>(d: &'a Prepared, cfg: Cfg) -> Game<'a> {
    let mut g = board(d, Cfg { hand: 0, ..cfg });
    g.players[0].hand.push(0);
    g
}

fn cast_value(d: &Prepared, cfg: Cfg) -> f32 {
    spell_value(&holding(d, cfg), 0, 0, false, false)
}

fn value_at_x(g: &Game, x: i32) -> f32 {
    let outer = g.ext.value_x.replace(Some(x));
    let v = spell_value(g, 0, 0, false, false);
    g.ext.value_x.set(outer);
    v
}

/// The value of ability `k` of the probed card, on the battlefield.
fn ability_value(d: &Prepared, cfg: Cfg, k: usize) -> f32 {
    let mut g = board(d, cfg);
    let id = enter(&mut g, 0).unwrap();
    ability_now(&g, 0, &d.cards[0].abilities[k], Some(id))
}

fn off<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    TUNE_TEST.with(|t| t.borrow_mut().push((name, 0.0)));
    let out = f();
    TUNE_TEST.with(|t| t.borrow_mut().pop());
    out
}

fn count(g: &Game, p: usize, name: &str) -> usize {
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.card.is_some_and(|r| g.card(r).name == name))
        .count()
}

/// Primal Might ({X}{G}: +X/+X, then it fights): with a 3/3 as our biggest creature, X = 3
/// kills a 4/4 and survives, X = 6 a 6/6; the planner pays for the 6/6.
#[test]
fn primal_might_is_sized_to_the_creature_it_can_kill() {
    let d = db_deck("Primal Might");
    let cfg = Cfg {
        mine: 2,
        theirs: 4,
        lands: 7,
        ..BASE
    };
    let g = holding(&d, cfg);
    assert!(value_at_x(&g, 3) > value_at_x(&g, 1) + 1.0);
    assert!(value_at_x(&g, 6) > value_at_x(&g, 3) + 1.0);
    assert_eq!(
        off("MSH_FIGHT_X", || value_at_x(&g, 3)),
        off("MSH_FIGHT_X", || value_at_x(&g, 1)),
        "flat before"
    );
    let mut g = holding(&d, cfg);
    let dragons = |g: &Game| (1..4).map(|o| count(g, o, "Dragon")).sum::<usize>();
    assert_eq!(dragons(&g), 3);
    main_phase(&mut g, 0, false);
    main_phase(&mut g, 0, true);
    assert_eq!(dragons(&g), 2, "cast with X = 6 at a 6/6");
}

/// An X creature that "enters with X +1/+1 counters" is worth more at a bigger X, and with
/// nothing else to do the planner puts all its mana into it (the engine alone paid half).
#[test]
fn an_x_creature_is_planned_at_its_x() {
    let d = db_deck("Guiding Hydra");
    let cfg = Cfg { lands: 8, ..BASE };
    let g = holding(&d, cfg);
    let offered = casts(&g, 0);
    assert_eq!(offered.len(), 2, "half the spare mana and all of it");
    assert!(offered[1].0 > offered[0].0 + 4.0, "{:?}", offered);
    assert_eq!(offered[1].2, Some(7));
    let mut g = holding(&d, cfg);
    main_phase(&mut g, 0, false);
    main_phase(&mut g, 0, true);
    let hydra = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 0)))
        .expect("cast");
    assert_eq!(hydra.counters, 7);
    // "When ~ enters, it deals X damage to any target" (Ajani's Anguish): at the planned X.
    let d = db_deck("Ajani's Anguish");
    let g = holding(&d, Cfg { theirs: 4, ..cfg });
    assert!(value_at_x(&g, 6) > value_at_x(&g, 1));
}

/// "{X}{X}, {T}: Draw X cards" (Bruce Banner): valued at the X the mana pays for.
#[test]
fn an_x_ability_is_valued_at_the_x_it_pays() {
    let d = db_deck("Bruce Banner");
    let at = |lands: usize| {
        let mut g = board(&d, Cfg { lands, ..BASE });
        let id = enter(&mut g, 0).unwrap();
        activation(&g, id, 0).unwrap().0
    };
    assert!(at(13) > at(8) + 2.0 && at(8) > at(4) + 2.0);
    assert!(off("MSH_X_ABILITIES", || at(13)) <= off("MSH_X_ABILITIES", || at(4)));
}

/// Amounts counted from the board are valued at what the board counts.
#[test]
fn counted_amounts_follow_the_board() {
    // "For each land you control, create a Treasure token."
    let d = db_deck("Brass's Bounty");
    let (few, many) = (
        cast_value(&d, Cfg { lands: 2, ..BASE }),
        cast_value(&d, Cfg { lands: 8, ..BASE }),
    );
    assert!(many > few + 4.0, "{} {}", few, many);
    // "Create X tapped Treasure tokens, where X is the number of artifacts your opponents
    // control."
    let d = db_deck("Smaug, Wicked Worm");
    let none = cast_value(
        &d,
        Cfg {
            their_arts: 0,
            ..BASE
        },
    );
    let lots = cast_value(
        &d,
        Cfg {
            their_arts: 5,
            ..BASE
        },
    );
    assert!(lots > none + 10.0, "{} {}", none, lots);
    let flat = |n: usize| {
        off("MSH_COUNTED_AMOUNTS", || {
            cast_value(
                &d,
                Cfg {
                    their_arts: n,
                    ..BASE
                },
            )
        })
    };
    assert_eq!(flat(0), flat(5), "flat before");
    // "{T}: Create X 1/1 Goblins, where X is the number of Goblins you control": Krenko alone
    // makes one.
    let d = db_deck("Krenko, Mob Boss");
    assert!(ability_value(&d, BASE, 0) < 2.0);
    // "When ~ enters, it deals damage ... equal to the number of Goblins you control": the
    // card itself counts once it has entered; "other creatures named ~" doesn't.
    let veteran = db_deck("Volley Veteran");
    let a = &veteran.cards[0].abilities[0];
    assert!(counts_itself(&veteran.cards[0], &a.text));
    let hare = db_deck("Hare Apparent");
    assert!(!counts_itself(
        &hare.cards[0],
        &hare.cards[0].abilities[0].text
    ));
    // A count known only as it resolves keeps the typical estimate.
    let d = db_deck("Tom, Bert, and William");
    let k = d.cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains("sacrificed creature's power"))
        .unwrap();
    assert_eq!(
        ability_value(&d, BASE, k),
        off("MSH_COUNTED_AMOUNTS", || ability_value(&d, BASE, k))
    );
}

/// A bite is worth what our biggest creature's power kills: nothing worth the card with a
/// 2/2, a 4/4 with a 6/6.
#[test]
fn a_bite_is_valued_at_our_biggest_power() {
    for name in ["Bite Down", "Felling Blow"] {
        let d = db_deck(name);
        let small = cast_value(&d, Cfg { mine: 1, ..BASE });
        let big = cast_value(&d, Cfg { mine: 4, ..BASE });
        assert!(big > small + 5.0, "{}: {} {}", name, small, big);
    }
    // No creature of ours: nothing.
    let d = db_deck("Bite Down");
    assert_eq!(cast_value(&d, Cfg { mine: 0, ..BASE }), 0.0);
    // Twice its power: a 3/3 kills a 6/6.
    let d = db_deck("Punishing Punch");
    let cfg = Cfg {
        mine: 2,
        theirs: 4,
        ..BASE
    };
    assert!(cast_value(&d, cfg) > off("MSH_BITE_POWER", || cast_value(&d, cfg)));
}

/// "For each opponent, exile up to one target nonland permanent that player controls": one
/// of each opponent's, three times the best single target.
#[test]
fn one_exile_for_each_opponent_counts_each() {
    let d = db_deck("Celebrate the Mountain-king");
    let each = cast_value(&d, BASE);
    let one = off("MSH_EXILE_EACH_OPP", || cast_value(&d, BASE));
    assert!(each > one + 5.0, "{} {}", one, each);
}

/// "{5}{G}{G}: ~ becomes a Bear creature ... power and toughness each equal to the number
/// of lands you control" (Beorn's Hospitality): a body as big as our lands, for good.
#[test]
fn a_lasting_body_is_worth_its_size() {
    let d = db_deck("Beorn's Hospitality");
    let k = d.cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains("becomes a bear"))
        .unwrap();
    let (seven, twelve) = (
        ability_value(&d, Cfg { lands: 7, ..BASE }, k),
        ability_value(&d, Cfg { lands: 12, ..BASE }, k),
    );
    // (Rated at 0.15 of its size: at 0.8 the bot paid for the Bear too readily and the
    // Session 5 Thanos list lost 0.8 points; at 0.15 it costs nothing and gains in Session 6.)
    assert!(seven > 1.2 && twelve > seven + 0.9, "{} {}", seven, twelve);
    // With ten lands (two Forests) and nothing else to do, the planner pays for it.
    let mut g = board(
        &d,
        Cfg {
            lands: 10,
            hand: 0,
            ..BASE
        },
    );
    let id = enter(&mut g, 0).unwrap();
    main_phase(&mut g, 0, false);
    main_phase(&mut g, 0, true);
    let i = g.idx(id).unwrap();
    assert!(g.perms[i].is_creature());
    assert_eq!((g.perms[i].p, g.perms[i].t), (10, 10));
    // Already a creature: nothing more to gain.
    assert!(ability_now(&g, 0, &d.cards[0].abilities[k], Some(id)) < 0.5);
}

/// Token copies are worth what they copy.
#[test]
fn token_copies_are_worth_what_they_copy() {
    // The best creature on the table (a 6/6 flyer), five of it when kicked.
    let d = db_deck("Rite of Replication");
    let cfg = Cfg { theirs: 4, ..BASE };
    let plain = cast_value(&d, Cfg { lands: 4, ..cfg });
    let kicked = cast_value(&d, Cfg { lands: 9, ..cfg });
    assert!(plain > 4.0, "{}", plain);
    assert!((kicked - 5.0 * plain).abs() < 0.01, "{} {}", plain, kicked);
    // One of each of our nontoken creatures.
    let d = db_deck("Multiversal Incursion");
    let (one, six) = (
        cast_value(&d, Cfg { mine: 1, ..BASE }),
        cast_value(&d, Cfg { mine: 6, ..BASE }),
    );
    assert!(six > one + 10.0, "{} {}", one, six);
    // Sacrificed at the end of the turn: clearly less than one that stays. (Self-Reflection
    // has its own rating from the log audit - a copy of our own legend only replaces it -
    // so the two are no longer in a fixed ratio.)
    let lasting = cast_value(&db_deck("Self-Reflection"), BASE);
    let brief = cast_value(&db_deck("Electroduplicate"), BASE);
    assert!(
        brief > 0.0 && brief < lasting * 0.6,
        "{} {}",
        lasting,
        brief
    );
}

/// "Each opponent discards their hand" is worth the cards they hold.
#[test]
fn a_hand_discard_counts_the_hands() {
    let d = db_deck("Myojin of Night's Reach");
    let k = d.cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains("discards their hand"))
        .unwrap();
    let (one, six) = (
        ability_value(&d, Cfg { hand: 1, ..BASE }, k),
        ability_value(&d, Cfg { hand: 6, ..BASE }, k),
    );
    assert!(
        (one - 1.5).abs() < 0.01 && (six - 9.0).abs() < 0.01,
        "{} {}",
        one,
        six
    );
}

/// A kicker's bonus counts only when the kicker can be paid.
#[test]
fn a_kicker_counts_only_when_affordable() {
    // "When ~ enters, if it was kicked, return target creature card from your graveyard to
    // the battlefield."
    let d = db_deck("Nullpriest of Oblivion");
    let (short, rich) = (
        cast_value(&d, Cfg { lands: 2, ..BASE }),
        cast_value(&d, Cfg { lands: 6, ..BASE }),
    );
    assert!(rich > short + 3.0, "{} {}", short, rich);
    // "If this spell was kicked, instead search ... for two basic land cards": two lands,
    // not the unkicked one as well.
    let d = db_deck("Grow from the Ashes");
    let (plain, kicked) = (
        cast_value(&d, Cfg { lands: 3, ..BASE }),
        cast_value(&d, Cfg { lands: 5, ..BASE }),
    );
    assert_eq!(kicked, 2.0 * plain);
    // "If this spell was kicked, it deals 4 damage instead": one of the two.
    let d = db_deck("Burst Lightning");
    let v = cast_value(&d, Cfg { lands: 5, ..BASE });
    assert!(
        v < off("MSH_KICKED_ETB_AFFORDABLE", || cast_value(
            &d,
            Cfg { lands: 5, ..BASE }
        ))
    );
}

/// Vandalblast with its overload cost in reach is valued for every artifact the opponents
/// control.
#[test]
fn overload_counts_each_target() {
    let d = db_deck("Vandalblast");
    let cfg = Cfg {
        their_arts: 4,
        ..BASE
    };
    let one = cast_value(&d, Cfg { lands: 2, ..cfg });
    let all = cast_value(&d, Cfg { lands: 5, ..cfg });
    assert!(all > one + 1.0, "{} {}", one, all);
}
