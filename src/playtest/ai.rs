//! The players: how each seat decides what to do. The aim is a careful, above-average
//! Commander player: it judges who's the biggest threat at the table, plans its mana each
//! turn, keeps up counterspells and instant-speed answers when they're worth more than
//! tapping out, points removal at what matters, attacks where it pays off without leaving
//! itself dead on the crack-back, blocks for value (and chumps only to survive), and uses
//! tricks, Fogs and flash creatures at the right moments.

use super::combat::{Attack, Def};
use super::compile::*;
use super::library::Question;
use super::resolve::Ctx;
use super::state::*;
use super::textfind::Txt;
use super::{CastOpts, ExtraPay, FROM_LIBRARY_TOP, Src};
use crate::abilities::{Effect, Kind, Whose};
use crate::has;
use crate::restrict::{Dyn, Restr};

// ------------------------------------------------------------ values

/// `tune` with its own cell: `tuned!("MSH_X", 1.0)`.
macro_rules! tuned {
    ($name:literal, $default:expr) => {{
        static CELL: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
        tune($name, $default, &CELL)
    }};
}

#[path = "attack.rs"]
pub mod attack;
#[path = "block.rs"]
pub mod block;

fn kw_value(kw: u32, p: f32) -> f32 {
    let mut v = 0.0;
    let has = |b: u32| kw & b != 0;
    if has(FLYING) {
        v += 0.5 + 0.35 * p;
    }
    if has(TRAMPLE) {
        v += 0.12 * p;
    }
    if has(MENACE) {
        v += 0.3 + 0.2 * p;
    }
    if has(UNBLOCKABLE) {
        v += 0.5 + 0.45 * p;
    }
    if has(DOUBLE_STRIKE) {
        v += 0.8 * p;
    } else if has(FIRST_STRIKE) {
        v += 0.3 + 0.2 * p;
    }
    if has(DEATHTOUCH) {
        v += 1.0;
    }
    if has(LIFELINK) {
        v += 0.3 * p;
    }
    if has(HEXPROOF | SHROUD) {
        v += 0.8;
    }
    if has(INDESTRUCTIBLE) {
        v += 1.5;
    }
    if has(VIGILANCE) {
        v += 0.3;
    }
    if has(REACH) {
        v += 0.3;
    }
    if has(FEAR | INTIMIDATE | SKULK) {
        v += 0.3 + 0.25 * p;
    }
    if has(DEFENDER) {
        v -= 0.6 * p;
    }
    v
}

/// What a permanent's abilities keep doing for its controller (beyond arrival effects).
fn engine_value(abilities: &[SimAbility]) -> f32 {
    let mut v = 0.0;
    for a in abilities {
        // Used from the hand ("{3}{G}, Discard this card: ..."): not something the
        // permanent does.
        if matches!(&a.trig, Trig::Activated { extra, .. } if extra.from_hand) {
            continue;
        }
        // "Choose one that hasn't been chosen": every mode happens in turn - including
        // "you lose the game" (Demonic Pact).
        let e: f32 = if a.modal && has!(a.text, "hasn't been chosen") {
            if a.effects
                .iter()
                .any(|e| matches!(e, Effect::Rule(r) if r.contains("lose the game")))
            {
                -15.0
            } else {
                a.effects.iter().map(effect_value).sum()
            }
        } else if a.modal {
            let best = a.effects.iter().map(effect_value).fold(0.0, f32::max);
            // Hawkeye's Trick Arrows: each mode is paid for ({1}), at half a point a mana.
            match paid_modes(a) {
                Some((n, _)) => (best - 0.5 * n as f32).max(0.0),
                None => best,
            }
        } else {
            a.effects.iter().map(effect_value).sum()
        };
        let times = match &a.trig {
            Trig::Phase { .. } => 2.5,
            Trig::Event(..) => 1.5,
            Trig::Attacks | Trig::CombatDamage => 1.2,
            // Paid by removing +1/+1 counters it has to build up first (Ramos' five for
            // ten mana): an occasional burst that also shrinks it, not a repeatable
            // ability (as the deck builder rates it, `value::ability_value`). Measured: at
            // the usual activated rate Ramos' mana counted 8 points (two 4/4s' worth): game
            // logs showed it cast ahead of the commander and first in line for the table's
            // removal, and Ramos played 1.4 win-rate points worse than the same Dragon
            // without the mana ability (0.35 with this rate).
            Trig::Activated { extra, .. } if extra.remove_plus && extra.remove >= 3 => 0.35,
            Trig::Activated {
                sac_self: false,
                mana,
                ..
            } => (1.6 - 0.15 * *mana as f32).max(0.4),
            Trig::Activated { .. } => 0.7,
            Trig::Loyalty(_) => 0.8,
            Trig::Static => 1.5,
            Trig::PowerUp(_) => 0.6,
            Trig::Then => 1.5,
            _ => 0.0,
        };
        v += e
            * times
            * if matches!(a.cond, Cond::Always) {
                1.0
            } else {
                0.6
            };
    }
    v
}

/// What a permanent is worth to its controller right now (cached until the board changes).
pub fn perm_value(g: &Game, i: usize) -> f32 {
    let id = g.perms[i].id;
    if let Some(&(t, cid, v)) = g.vcache.borrow().get(i) {
        if t == g.tick && cid == id {
            return v;
        }
    }
    let v = perm_value_uncached(g, i);
    let mut c = g.vcache.borrow_mut();
    if c.len() <= i {
        c.resize(i + 1, (0, 0, 0.0));
    }
    c[i] = (g.tick, id, v);
    v
}

/// `perm_value` without filling the cache (for logs and statistics: they must not change
/// what the AI later reads from it).
pub fn perm_value_peek(g: &Game, i: usize) -> f32 {
    if let Some(&(t, cid, v)) = g.vcache.borrow().get(i) {
        if t == g.tick && cid == g.perms[i].id {
            return v;
        }
    }
    perm_value_uncached(g, i)
}

/// `threat` without filling caches.
pub fn threat_peek(g: &Game, o: usize) -> f32 {
    threat_parts_peek(g, o).0
}

/// (`threat`, `win_score`) without filling caches.
fn threat_parts_peek(g: &Game, o: usize) -> (f32, f32) {
    if !g.players[o].alive {
        return (0.0, f32::MIN);
    }
    if o < 8 {
        let (t, v, s) = g.tcache.borrow()[o];
        if t == g.tick {
            return (v, s);
        }
    }
    threat_parts_uncached(g, o, perm_value_peek)
}

/// `weight` without filling caches.
pub fn weight_peek(g: &Game, me: usize, o: usize) -> f32 {
    if o == me || !g.players[o].alive {
        return 0.0;
    }
    if me < 8 && o < 8 {
        let (t, v) = g.wcache.borrow()[me][o];
        if t == g.tick {
            return v;
        }
    }
    let v2 = exp_on(g, me, exp::WIN_SCORE_V2);
    let refit = exp_on(g, me, exp::WIN_REFIT);
    let score = |q: usize| {
        if v2 {
            win_score_v2(g, q, perm_value_peek)
        } else if refit {
            win_score_refit(g, q, perm_value_peek)
        } else {
            win_score_peek(g, q)
        }
    };
    let max = g
        .opponents(me)
        .iter()
        .map(|&q| score(q))
        .fold(f32::MIN, f32::max);
    weight_from(g, me, o, score(o) - max)
}

/// `weight`, given how `o`'s win score compares with the likeliest opponent's.
fn weight_from(g: &Game, me: usize, o: usize, behind: f32) -> f32 {
    let low = if g.players[o].life <= 10 { 0.4 } else { 0.0 };
    // The odds `o` wins, against those of the likeliest winner among our opponents: early on
    // they're all about even, and one who merely developed first isn't singled out.
    let pl = &g.players[me];
    let grudge = (pl.grudge[o] / 15.0).min(0.5);
    // `exp` in f64, rounded to f32: the f32 `expf` of the browser build's maths library can
    // differ from the desktop's in the last bit and flip a close threat pick. The f64 result
    // rounded to f32 is the same on every platform (except at near-halfway cases); it can
    // differ from a platform's own `expf` by one bit (SIM 31).
    1.0 + (behind as f64).exp() as f32 + grudge + low
}

fn perm_value_uncached(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let abilities = g.abilities_of(x);
    let mut v = match x.tok {
        Tok::Treasure => return 0.8,
        Tok::Clue => return 1.0,
        Tok::Food | Tok::Map => return 0.5,
        Tok::Blood => return 0.4,
        Tok::Heartwood => return 1.5,
        Tok::Lotus => return 1.5,
        Tok::Equip(p, t) => return 0.5 + 0.8 * p as f32 + 0.4 * t as f32,
        Tok::Jace => return 1.0 + x.loyalty as f32 * 0.5,
        _ => 0.0,
    };
    if x.is(T_LAND) && !x.is_creature() {
        let lands = g
            .perms
            .iter()
            .filter(|y| y.ctrl == x.ctrl && y.is(T_LAND))
            .count();
        return if lands <= 4 { 1.8 } else { 1.0 };
    }
    if x.is_creature() {
        let p = x.p.max(0) as f32;
        v += p + 0.6 * x.t.max(0) as f32 + kw_value(x.eff_kw, p);
        // Tapped under an Aura that keeps it from untapping ("Enchanted creature loses all
        // abilities and doesn't untap during its controller's untap step": Infinite
        // Coursework) it can't attack or block either: worth no more than a locked one, so
        // no one spends removal or attention on it.
        let held_down = x.tapped
            && g.perms.iter().any(|y| {
                y.attached == Some(x.id)
                    && !y.no_abilities
                    && y.card.is_some_and(|r| g.card(r).attached_no_untap)
            });
        if x.locked || held_down {
            v *= 0.25;
        }
    }
    if x.is(T_PLANESWALKER) {
        v += 2.0 + x.loyalty.max(0) as f32 * 0.6;
    }
    let engine = if x.powered {
        // A used power-up does nothing more.
        abilities
            .iter()
            .filter(|a| !matches!(a.trig, Trig::PowerUp(_)))
            .map(|a| engine_value(std::slice::from_ref(a)))
            .sum()
    } else {
        engine_value(abilities)
    };
    v += engine * if x.locked { 0.5 } else { 1.0 };
    // A Saga: the chapters still to come.
    if x.is(T_SAGA) {
        v += saga_value(g, x.ctrl as usize, abilities, x.other_counters.max(1));
    }
    if x.card.is_some_and(|r| g.card(r).mana_ability) && !x.is(T_LAND) {
        v += 1.5;
    }
    // An attack tax (Propaganda), by the mana it asks for each attacker now
    // (`attack_tax_rate`; `attack_tax_value` reads the table's weights, which read this).
    if let Some(c) = x.card.map(|r| g.card(r)).filter(|c| c.attack_tax.is_some()) {
        if !x.no_abilities && !x.blank {
            v += 1.0 + 0.5 * attack_tax_rate(g, x.ctrl as usize, c, false) as f32;
        }
    }
    if x.commander > 0 {
        v += 2.5;
    }
    // Equipment and Auras are worth what they give.
    if x.is(T_EQUIPMENT) && x.attached.is_none() {
        v += 0.5;
    }
    v.max(0.2)
}

/// How threatening a player is to the rest of the table: its board's value, hand and life.
pub fn threat(g: &Game, o: usize) -> f32 {
    threat_parts(g, o).0
}

/// How likely player `o` is to win, as a score (log-odds, up to a constant): life, cards in
/// hand, creature power, lands and the board's value, weighted as fitted (conditional logit)
/// to who went on to win from the start of rounds 3-9 of simulated league games. It names
/// the eventual winner more often than the board value alone from round 5 on.
pub fn win_score(g: &Game, o: usize) -> f32 {
    threat_parts(g, o).1
}

/// `win_score` without filling caches.
pub fn win_score_peek(g: &Game, o: usize) -> f32 {
    threat_parts_peek(g, o).1
}

/// (`threat`, `win_score`), cached until the board changes.
fn threat_parts(g: &Game, o: usize) -> (f32, f32) {
    if !g.players[o].alive {
        return (0.0, f32::MIN);
    }
    if o < 8 {
        let (t, v, s) = g.tcache.borrow()[o];
        if t == g.tick {
            return (v, s);
        }
    }
    let parts = threat_parts_uncached(g, o, perm_value);
    if o < 8 {
        g.tcache.borrow_mut()[o] = (g.tick, parts.0, parts.1);
    }
    parts
}

fn threat_parts_uncached(g: &Game, o: usize, value: fn(&Game, usize) -> f32) -> (f32, f32) {
    let pl = &g.players[o];
    let (mut board, mut power, mut lands) = (0.0f32, 0i32, 0i32);
    for (i, x) in g.perms.iter().enumerate() {
        if x.ctrl as usize != o {
            continue;
        }
        if x.is(T_LAND) {
            lands += 1;
        }
        // (A land that is a creature too - Verdant Kraken's Tentacles - counts as both.)
        if !x.is(T_LAND) || x.is_creature() {
            board += value(g, i);
        }
        if x.is_creature() {
            power += x.p.max(0) as i32;
        }
    }
    let threat = board + pl.hand.len() as f32 * 0.4 + pl.life as f32 * 0.05;
    let score = 0.0893 * pl.life as f32
        + 0.0779 * pl.hand.len() as f32
        + 0.0391 * power as f32
        + 0.1328 * lands as f32
        + 0.0363 * board;
    (threat, score)
}

/// Number of `win_features`.
pub const WIN_FEATURES: usize = 10;
/// Their names, in order (the header of `examples/win_fit`'s output).
pub const WIN_FEATURE_NAMES: [&str; WIN_FEATURES] = [
    "life", "hand", "power", "lands", "board", "evasive", "cmd_taken", "rocks", "cmdr_out",
    "creatures",
];

/// What the win predictor reads of player `o`: life, cards in hand, creature power, lands,
/// the board's value (`value` of each nonland permanent), the power of its fliers and
/// unblockables, the most commander damage it has taken from one commander, its nonland
/// mana permanents, its commanders on the battlefield, and its creatures.
fn win_features(g: &Game, o: usize, value: fn(&Game, usize) -> f32) -> [f32; WIN_FEATURES] {
    let mut f = [[0.0f32; WIN_FEATURES]];
    win_features_of(g, &[o], &mut f, value);
    f[0]
}

/// `win_features` of each player in `who`, going through the battlefield once: added to `all`,
/// which starts at zero.
pub(super) fn win_features_of(
    g: &Game,
    who: &[usize],
    all: &mut [[f32; WIN_FEATURES]],
    value: fn(&Game, usize) -> f32,
) {
    for (i, x) in g.perms.iter().enumerate() {
        let o = x.ctrl as usize;
        let Some(f) = who.iter().position(|&q| q == o).map(|k| &mut all[k]) else {
            continue;
        };
        if x.is(T_LAND) {
            f[3] += 1.0;
        }
        if !x.is(T_LAND) || x.is_creature() {
            f[4] += value(g, i);
            if !x.is(T_LAND) && x.card.is_some_and(|r| g.card(r).mana_ability) {
                f[7] += 1.0;
            }
        }
        if x.is_creature() {
            let p = x.p.max(0) as f32;
            f[2] += p;
            f[9] += 1.0;
            if x.has(FLYING | UNBLOCKABLE) {
                f[5] += p;
            }
        }
        if x.commander > 0 && x.owner as usize == o {
            f[8] += 1.0;
        }
    }
    for (&o, f) in who.iter().zip(all) {
        let pl = &g.players[o];
        f[0] = pl.life as f32;
        f[1] = pl.hand.len() as f32;
        f[6] = pl.cmd_damage.iter().flatten().copied().max().unwrap_or(0) as f32;
    }
}

/// (`exp::WIN_SCORE_V2`) How likely `o` is to win, as log-odds up to a constant: the
/// conditional logit of `research/tools/win_fit.py` on `examples/win_fit` positions (30,000
/// four-player games of the table and peer-field decks at SIM_VERSION 12, rounds 3-12;
/// held-out winner named 37.7% of the time, log-loss 1.278). Refitted 12 Dec at
/// SIM_VERSION 22 (75 cards; 20,000 games, SEED 2212, rounds 3-30, early to round 6):
/// held-out 45.3%, log-loss 1.129 (the five-term `WIN_REFIT_TERMS` 44.6%, 1.135).
const WIN_V2_EARLY: [f32; WIN_FEATURES] = [
    0.0177, 0.1270, 0.0104, 0.2472, 0.0111, 0.0310, -0.0064, 0.2406, -0.1607, -0.1204,
];
const WIN_V2_LATE: [f32; WIN_FEATURES] = [
    0.0070, 0.0744, -0.0438, 0.0441, 0.0208, -0.0003, -0.0150, 0.0714, 0.0216, 0.0656,
];

/// (`exp::WIN_REFIT`) `win_score`'s five terms (life, hand, power, lands, board) refitted
/// by `research/tools/win_fit.py` on `examples/win_fit` positions at SIM_VERSION 22 (20,000
/// games, SEED 2212, rounds 3-30): names the held-out winner 44.6% of the time, log-loss
/// 1.135 (the SIM 10 fit: 43.9%, 1.453).
const WIN_REFIT_TERMS: [f32; 5] = [0.0070, 0.0760, -0.0379, 0.0542, 0.0226];

fn win_score_refit(g: &Game, o: usize, value: fn(&Game, usize) -> f32) -> f32 {
    if !g.players[o].alive {
        return f32::MIN;
    }
    win_refit_of(&win_features(g, o, value))
}

/// `win_score_refit` from a player's `win_features`.
fn win_refit_of(f: &[f32; WIN_FEATURES]) -> f32 {
    f[..5].iter().zip(&WIN_REFIT_TERMS).map(|(x, c)| x * c).sum()
}

fn win_score_v2(g: &Game, o: usize, value: fn(&Game, usize) -> f32) -> f32 {
    if !g.players[o].alive {
        return f32::MIN;
    }
    win_v2_of(g, &win_features(g, o, value))
}

/// `win_score_v2` from a player's `win_features`.
fn win_v2_of(g: &Game, f: &[f32; WIN_FEATURES]) -> f32 {
    let b = if g.round <= 6 {
        &WIN_V2_EARLY
    } else {
        &WIN_V2_LATE
    };
    f.iter().zip(b).map(|(x, c)| x * c).sum()
}

/// The win predictor's log-odds for `o`, up to a constant shared by the table (`search`).
pub fn win_odds(g: &Game, o: usize) -> f32 {
    win_score_v2(g, o, perm_value)
}

/// `win_features` without filling caches (for collecting positions to fit the predictor).
pub fn win_features_peek(g: &Game, o: usize) -> [f32; WIN_FEATURES] {
    win_features(g, o, perm_value_peek)
}

/// Number of `value_features`.
pub const VALUE_FEATURES: usize = 18;
/// Their names, in order (the header of `examples/value_fit`'s output): sums over the
/// player's nonland permanents of `perm_features`, then the player's own terms.
pub const VALUE_FEATURE_NAMES: [&str; VALUE_FEATURES] = [
    "creatures", "power", "toughness", "kw", "evasive_p", "engine", "pw", "rocks", "cmdr",
    "tokens", "locked", "noncreature", "pv", "life", "hand", "lands", "cmd_taken", "poison",
];
/// Number of `perm_features`.
pub const PERM_FEATURES: usize = 13;

/// The parts of a nonland permanent's worth, for fitting a learned value
/// (`research/ai/learned-evaluator.md`): creature, power, toughness, the keywords' value
/// (`kw_value`), the power of an evasive creature, its abilities' `engine_value`, a
/// planeswalker's loyalty + 1, a mana rock, a commander, a token, locked, a noncreature, and
/// `perm_value` itself. Reads no caches.
pub fn perm_features_peek(g: &Game, i: usize) -> [f32; PERM_FEATURES] {
    let x = &g.perms[i];
    let mut f = [0.0f32; PERM_FEATURES];
    if x.is_creature() {
        let p = x.p.max(0) as f32;
        f[0] = 1.0;
        f[1] = p;
        f[2] = x.t.max(0) as f32;
        f[3] = kw_value(x.eff_kw, p);
        if x.eff_kw & (FLYING | UNBLOCKABLE | MENACE | FEAR | INTIMIDATE | SKULK) != 0 {
            f[4] = p;
        }
    } else {
        f[11] = 1.0;
    }
    let abilities = g.abilities_of(x);
    f[5] = if x.powered {
        abilities
            .iter()
            .filter(|a| !matches!(a.trig, Trig::PowerUp(_)))
            .map(|a| engine_value(std::slice::from_ref(a)))
            .sum()
    } else {
        engine_value(abilities)
    };
    if x.is(T_PLANESWALKER) {
        f[6] = 1.0 + x.loyalty.max(0) as f32;
    }
    if x.card.is_some_and(|r| g.card(r).mana_ability) {
        f[7] = 1.0;
    }
    f[8] = (x.commander > 0) as u8 as f32;
    f[9] = x.is_token() as u8 as f32;
    f[10] = x.locked as u8 as f32;
    f[12] = perm_value_peek(g, i);
    f
}

/// What a learned value reads of player `o` (`VALUE_FEATURE_NAMES`): `perm_features_peek`
/// summed over its nonland permanents, then life, hand, lands, the most commander damage
/// taken from one commander, and poison. Reads no caches.
pub fn value_features_peek(g: &Game, o: usize) -> [f32; VALUE_FEATURES] {
    let mut f = [0.0f32; VALUE_FEATURES];
    for (i, x) in g.perms.iter().enumerate() {
        if x.ctrl as usize != o {
            continue;
        }
        if x.is(T_LAND) && !x.is_creature() {
            f[15] += 1.0;
            continue;
        }
        for (a, b) in f.iter_mut().zip(perm_features_peek(g, i)) {
            *a += b;
        }
    }
    let pl = &g.players[o];
    f[13] = pl.life as f32;
    f[14] = pl.hand.len() as f32;
    f[16] = pl.cmd_damage.iter().flatten().copied().max().unwrap_or(0) as f32;
    f[17] = pl.poison as f32;
    f
}

/// How much `me` wants to hurt opponent `o`: the biggest threat, whoever attacked it, and
/// whoever is close to dead.
/// Mana value of a permanent for "odd or even" checks (tokens are 0; token copies keep the
/// copied card's).
pub fn perm_mv(g: &Game, x: &Perm) -> u8 {
    x.card.map(|r| g.card(r).mv).unwrap_or(0)
}

/// What a permanent of `p`'s own lost to `p`'s mass effect (a board wipe, Thanos's odd/even)
/// costs, per point of its worth. An opponent's loss is worth its `weight` x 0.8 (the
/// table's threats count most), but a wipe hits all three opponents and us at once: our
/// losses set us back against every one of them, theirs help us against one each (and the
/// other two as much). Counted at 1 (as a single opponent's at weight 1.25), wipes went off
/// while we were far ahead (game logs: Fumigate killing Thanos 7/7 and four more of ours for
/// four of theirs, at 39 life against 9, 18 and 22). Measured, one seat changed against a
/// table at 1 (16,000 paired games each, a Thanos deck with Fumigate / the control build /
/// the base build): 1.25 +0.16/+0.10/+0.10, 1.5 +0.33/+0.19/+0.17, 2 +0.64/+0.34/+0.31,
/// 3 +0.82/+0.62/+0.39 (± 0.15-0.2), 5 +0.02/+0.23/-0.37 win-rate points.
/// 2026-11-29, 40 life and the tuned field: 3 against 2, one seat changed - the Thanos
/// Session 5 list +1.32 ± 0.23 (8,000 paired games), the twelve field decks +0.55 on
/// average over the eight it changes (5,000 games each; best Vraska +1.10, Storm +1.06,
/// worst Bard, King of Dale -0.30 ± 0.20); with every seat at 3 and the power-up wait, a
/// Thanos seat that goes back loses 3.12 ± 0.41 / 2.15 ± 0.40.
/// Then 4 against 3 (8,000 paired games, one seat): Session 5 +0.46 ± 0.23, Session 6
/// +0.39 ± 0.23, field T'Challa +0.25, Vraska +0.24, Storm +1.13 ± 0.24, Bard King of
/// Dale +0.18. Now 4.
const OWN_MASS_LOSS: f32 = 4.0;

/// Thanos's power-up: "Choose odd or even. Destroy each other creature with mana value of the
/// chosen quality." The parity (true = odd) that's best for `p` - opponents' creatures lost,
/// weighted by how threatening their controller is, minus `p`'s own (`OWN_MASS_LOSS`) - and
/// its net value.
pub fn best_parity(g: &Game, p: usize, src: Option<u32>) -> (bool, f32) {
    let own = own_mass_loss(g, p);
    let net = |odd: bool| -> f32 {
        g.perms
            .iter()
            .enumerate()
            .filter(|(_, x)| x.is_creature() && Some(x.id) != src && !x.has(INDESTRUCTIBLE))
            .filter(|(_, x)| (perm_mv(g, x) % 2 == 1) == odd)
            .map(|(i, x)| {
                let o = x.ctrl as usize;
                if o == p {
                    -perm_value(g, i) * own
                } else {
                    perm_value(g, i) * weight(g, p, o) * 0.8
                }
            })
            .sum()
    };
    let (odd, even) = (net(true), net(false));
    if odd >= even {
        (true, odd)
    } else {
        (false, even)
    }
}

/// The nets `best_parity` weighs (odd, even), read without filling caches (for logs).
pub fn parity_values_peek(g: &Game, p: usize, src: Option<u32>) -> (f32, f32) {
    let net = |odd: bool| -> f32 {
        g.perms
            .iter()
            .enumerate()
            .filter(|(_, x)| x.is_creature() && Some(x.id) != src && !x.has(INDESTRUCTIBLE))
            .filter(|(_, x)| (perm_mv(g, x) % 2 == 1) == odd)
            .map(|(i, x)| {
                let o = x.ctrl as usize;
                if o == p {
                    -perm_value_peek(g, i)
                } else {
                    perm_value_peek(g, i) * weight_peek(g, p, o) * 0.8
                }
            })
            .sum()
    };
    (net(true), net(false))
}

pub fn weight(g: &Game, me: usize, o: usize) -> f32 {
    if o == me || !g.players[o].alive {
        return 0.0;
    }
    if me < 8 && o < 8 {
        let (t, v) = g.wcache.borrow()[me][o];
        if t == g.tick {
            return v;
        }
    }
    let v = weight_uncached(g, me, o);
    if me < 8 && o < 8 {
        g.wcache.borrow_mut()[me][o] = (g.tick, v);
    }
    v
}

fn weight_uncached(g: &Game, me: usize, o: usize) -> f32 {
    let v2 = exp_on(g, me, exp::WIN_SCORE_V2);
    let refit = exp_on(g, me, exp::WIN_REFIT);
    let opps = g.opponents(me);
    // (All of them from one look at the battlefield, remembered while a scope is open.)
    let memo = &g.ext.sources_memo;
    let held = memo.on.get().then(|| memo.rivals.take()).flatten().filter(|x| x.0 == me);
    let mut all = held.map_or_else(smallvec::SmallVec::new, |x| x.1);
    if (v2 || refit) && all.is_empty() {
        all.resize(opps.len(), [0.0; WIN_FEATURES]);
        win_features_of(g, &opps, &mut all, perm_value);
    }
    #[cfg(any(test, feature = "verify-facts"))]
    if v2 || refit {
        let mut now: smallvec::SmallVec<[[f32; WIN_FEATURES]; 8]> = smallvec::smallvec![[0.0; WIN_FEATURES]; opps.len()];
        win_features_of(g, &opps, &mut now, perm_value);
        assert_eq!(all, now, "remembered win features went stale");
    }
    let score = |q: usize| {
        if v2 {
            match opps.iter().position(|&x| x == q) {
                Some(k) => win_v2_of(g, &all[k]),
                None => win_score_v2(g, q, perm_value),
            }
        } else if refit {
            match opps.iter().position(|&x| x == q) {
                Some(k) => win_refit_of(&all[k]),
                None => win_score_refit(g, q, perm_value),
            }
        } else {
            win_score(g, q)
        }
    };
    let max = opps.iter().map(|&q| score(q)).fold(f32::MIN, f32::max);
    let w = weight_from(g, me, o, score(o) - max);
    if memo.on.get() {
        memo.rivals.set(Some((me, all)));
    }
    // `lab focus`: the table ganging up on our seat.
    match g.ext.hated {
        Some((seat, k)) if seat == o && seat != me => w * k,
        _ => w,
    }
}

pub fn choose_opponent(g: &Game, me: usize, n: i32) -> Option<usize> {
    // "You have hexproof" (Crystal Barricade, Captain America, Super-Soldier): that player
    // can't be chosen.
    let opps: Vec<usize> = g
        .opponents(me)
        .into_iter()
        .filter(|&o| !g.player_hexproof(o))
        .collect();
    if n > 0 {
        if let Some(&o) = opps
            .iter()
            .filter(|&&o| g.players[o].life <= n)
            .min_by_key(|&&o| g.players[o].life)
        {
            return Some(o);
        }
    }
    opps.into_iter()
        .max_by(|&a, &b| weight(g, me, a).partial_cmp(&weight(g, me, b)).unwrap())
}

/// What a permanent of `p`'s own lost to its mass effect costs, per point of its worth:
/// `OWN_MASS_LOSS`, or the experiments' (`exp::WIPE_SOONER`, `exp::WIPE_LATER`).
fn own_mass_loss(g: &Game, p: usize) -> f32 {
    if exp_on(g, p, exp::WIPE_SOONER) {
        3.0
    } else if exp_on(g, p, exp::WIPE_LATER) {
        // `MSH_WIPE_LATER=<weight>` tries another weight without a rebuild.
        static W: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
        *W.get_or_init(|| {
            std::env::var("MSH_WIPE_LATER")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(5.5)
        })
    } else {
        OWN_MASS_LOSS
    }
}

// ------------------------------------------------------------ targets

pub fn choose_victims(g: &Game, me: usize, cands: &[usize], n: usize) -> Vec<usize> {
    let discount = RemovalDiscount::new(g, me);
    let mut v: Vec<(f32, usize)> = cands
        .iter()
        .map(|&i| {
            let owner = g.perms[i].ctrl as usize;
            let focus = if g.focus == Some(g.perms[i].id) {
                100.0
            } else {
                0.0
            };
            let w = if owner == me {
                -1.0
            } else if g.ext.destroying && g.perms[i].has(INDESTRUCTIBLE) {
                // "Destroy target creature" does nothing to an indestructible one.
                0.0
            } else if g.ext.shrinking.is_some_and(|n| {
                let x = &g.perms[i];
                x.is_creature() && x.t - x.damage > n
            }) {
                // "-3/-3 until end of turn" on a creature that survives it: only when
                // there is nothing it kills (Last Gasp, Dark Deed).
                0.2 * weight(g, me, owner) * discount.of(i)
            } else {
                // As removal is valued: less on a commander or a player about to die.
                weight(g, me, owner) * discount.of(i)
            };
            // Cards it holds exiled "until ~ leaves the battlefield" (Banishing Light,
            // Celebrate the Mountain-king) come back: ours are ours again.
            let back: f32 = g.perms[i]
                .holding
                .iter()
                .filter(|(owner, _)| *owner as usize == me)
                .map(|&(_, r)| g.card(r).value.max(0.0))
                .sum();
            let burst = if owner != me && exp_on(g, me, exp::BURST_THREAT) {
                burst_potential(g, i)
            } else {
                0.0
            };
            (focus + (perm_value(g, i) + burst) * w + back, i)
        })
        .collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    v.into_iter()
        .filter(|(s, _)| *s > 0.0)
        .take(n)
        .map(|(_, i)| i)
        .collect()
}

/// `exp::BURST_THREAT`: what permanent `i` adds to its controller's next swing as a combat
/// multiplier, half of it (the swing may not come): the power of the creatures its attack
/// trigger gives double strike (the equipped ones if it says so), or the whole team's power
/// for an additional combat phase or doubled power (scaled down while the team is short of a
/// "total power N" threshold). 0 for anything else.
pub(crate) fn burst_potential(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let p = x.ctrl as usize;
    let mine = || {
        g.perms
            .iter()
            .filter(move |y| y.ctrl as usize == p && y.is_creature() && !y.has(DEFENDER))
    };
    let team: i32 = mine().map(|y| y.p.max(0) as i32).sum();
    let mut best = 0.0f32;
    for ab in g.abilities_of(x) {
        let t = &ab.text;
        let add = if t.contains("double strike") && t.contains("attacking") {
            let eq = t.contains("equipped");
            mine()
                .filter(|y| !y.has(DOUBLE_STRIKE))
                .filter(|y| {
                    !eq || g.perms.iter().any(|z| z.attached == Some(y.id) && z.is(T_EQUIPMENT))
                })
                .map(|y| y.p.max(0) as i32)
                .sum::<i32>() as f32
        } else if t.contains("additional combat phase") {
            let need = t
                .split("total power ")
                .nth(1)
                .and_then(|s| s.split(' ').next())
                .and_then(|n| n.parse::<i32>().ok())
                .unwrap_or(0);
            let reach = if need > 0 { (team as f32 / need as f32).min(1.0) } else { 1.0 };
            team as f32 * reach
        } else if t.contains("double the power") && t.contains("each creature you control") {
            team as f32
        } else {
            0.0
        };
        best = best.max(add);
    }
    0.5 * best
}

/// What `me` gives up paying the ward of permanent `i`, on the scale of `perm_value`
/// (`pay_price`'s rates; life as `life_cost` weighs it). None: it can't be paid, the mana
/// of wards already chosen (`GameExtra::ward_extra`) included.
pub(crate) fn ward_price(g: &Game, me: usize, i: usize) -> Option<f32> {
    let x = &g.perms[i];
    let w = x.card.map(|r| g.card(r).ward_cost).unwrap_or_default();
    if !g.ward_payable(me, x) {
        return None;
    }
    let pl = &g.players[me];
    let mana = x.ward as f32 * 0.3;
    let card = || {
        discard_choice(g, me)
            .map(|h| card_worth(g, me, &pl.cards[pl.hand[h] as usize]) * 0.5)
            .unwrap_or(1.0)
    };
    if w.discard_or_mana {
        return Some(if g.can_pay(me, &Mana::generic(x.ward as u32 + g.ext.ward_extra.get())) {
            mana
        } else {
            card()
        });
    }
    let mut price = mana;
    if w.discard {
        price += card();
    }
    if w.life > 0 {
        let danger = danger_before_turn(g, me, me).max(6);
        price += life_cost(pl.life, pl.life - w.life as i32, danger);
    }
    if w.poison > 0 {
        price += w.poison as f32 * (1.0 + pl.poison as f32 * 0.2);
    }
    if w.sacrifice > 0 {
        let mut v: Vec<f32> = g
            .perms
            .iter()
            .enumerate()
            .filter(|(_, y)| y.ctrl as usize == me && y.commander == 0)
            .map(|(j, _)| perm_value(g, j))
            .collect();
        v.sort_by(|a, b| a.total_cmp(b));
        price += v.iter().take(w.sacrifice as usize).sum::<f32>() * 0.8;
    }
    Some(price)
}

/// `exp::WARD_WORTH`: of the candidates for an "up to" harmful target, the ones worth
/// their ward (no ward, or hitting it is worth more than the ward costs).
pub(crate) fn ward_worth(g: &Game, me: usize, cands: &[usize]) -> Vec<usize> {
    cands
        .iter()
        .copied()
        .filter(|&i| {
            let x = &g.perms[i];
            let owner = x.ctrl as usize;
            let warded = x.ward > 0
                || x.card.is_some_and(|r| g.card(r).ward_cost != Default::default());
            if owner == me || !warded {
                return true;
            }
            let worth = perm_value(g, i) * weight(g, me, owner) * removal_discount(g, me, i);
            ward_price(g, me, i).is_some_and(|price| worth > price)
        })
        .collect()
}

/// (`exp::FLICKER_KEEP`) What losing permanent `i` costs its controller's repeatable blink:
/// how much the best target's `blink_gain` drops without it, times the blink's weight (1 for
/// a blink that works now, 0.5 for an Infinity Stone's not yet harnessed). 0 without such a
/// blink or for a permanent a blink can't take (a token, a land).
fn flicker_loss(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let me = x.ctrl as usize;
    if x.tok != Tok::None || x.card.is_none() || x.is(T_LAND) {
        return 0.0;
    }
    let w = (0..g.perms.len())
        .filter(|&k| k != i && g.perms[k].ctrl as usize == me)
        .flat_map(|k| {
            let y = &g.perms[k];
            g.abilities_of(y).iter().filter_map(move |a| {
                let repeat = !matches!(a.trig, Trig::Enters | Trig::Spell);
                (repeat && a.effects.contains(&Effect::Blink)).then(|| {
                    if matches!(a.cond, Cond::Harnessed) && !y.powered {
                        0.5
                    } else {
                        1.0
                    }
                })
            })
        })
        .fold(0.0, f32::max);
    if w == 0.0 {
        return 0.0;
    }
    let gain = |k: usize| {
        let y = &g.perms[k];
        if y.ctrl as usize == me
            && y.tok == Tok::None
            && y.card.is_some()
            && !y.is(T_LAND)
            && (y.commander == 0 || y.owner as usize == me)
        {
            blink_gain(g, k).max(0.0)
        } else {
            0.0
        }
    };
    let with = gain(i);
    let without = (0..g.perms.len())
        .filter(|&k| k != i)
        .map(gain)
        .fold(0.0, f32::max);
    w * (with - without).max(0.0)
}

/// What a card held in exile would be worth back on the battlefield: a creature by its
/// power and toughness, else its card value (as `held_back` rates it, without the factor).
fn held_card_worth(c: &SimCard) -> f32 {
    let body = if c.is(T_CREATURE) {
        c.power.max(0) as f32 + 0.6 * c.toughness.max(0) as f32
    } else {
        0.0
    };
    body.max(c.value).max(0.0)
}

/// What giving up permanent `i` (a sacrifice) costs its controller: its worth, and with
/// `exp::SAC_HOLD` what it holds exiled until it leaves (others' cards go back to them,
/// ours come back to us).
pub(crate) fn sac_value(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let me = x.ctrl as usize;
    let v = perm_value(g, i)
        + if exp_on(g, me, exp::FLICKER_KEEP) {
            flicker_loss(g, i)
        } else {
            0.0
        };
    if !exp_on(g, me, exp::SAC_HOLD) || (x.holding.is_empty() && x.holding_hand.is_empty()) {
        return v;
    }
    let sign = |owner: u8| if owner as usize == me { -1.0 } else { 1.0 };
    let held: f32 = x
        .holding
        .iter()
        .map(|&(owner, r)| sign(owner) * held_card_worth(g.card(r)))
        .sum::<f32>()
        + x.holding_hand
            .iter()
            .map(|&(owner, c)| {
                let pl = &g.players[owner as usize];
                sign(owner) * 0.5 * card_worth(g, owner as usize, &pl.cards[c as usize])
            })
            .sum::<f32>();
    (v + held).max(0.0)
}

/// Our cards that permanent `i` holds exiled until it leaves, which come back to us when it
/// goes (`exp::FREE_HELD`): each as `perm_value` would rate it back on the battlefield
/// (a creature by its power and toughness, else its card value), times `MSH_FREE_HELD`
/// (2: half of what losing one of ours to our own mass removal costs, `OWN_MASS_LOSS`).
pub(crate) fn held_back(g: &Game, me: usize, i: usize) -> f32 {
    let k = tuned!("MSH_FREE_HELD", 2.0);
    g.perms[i]
        .holding
        .iter()
        .filter(|(owner, _)| *owner as usize == me)
        .map(|&(_, r)| {
            let c = g.card(r);
            let body = if c.is(T_CREATURE) {
                c.power.max(0) as f32 + 0.6 * c.toughness.max(0) as f32
            } else {
                0.0
            };
            body.max(c.value).max(0.0) * k
        })
        .sum()
}

pub fn choose_friends(g: &Game, me: usize, cands: &[usize], n: usize) -> Vec<usize> {
    // One of our own permanents to give up: the least valuable, not the best.
    if g.ext.own_pick != 0 {
        let cheap = g.ext.own_pick == 2;
        let mut v: Vec<(f32, usize)> = cands
            .iter()
            .filter(|&&i| {
                let x = &g.perms[i];
                x.ctrl as usize == me
                    && (!cheap || !x.is_token() && !x.is(T_LAND) && x.mv <= 2 && x.commander == 0)
            })
            .map(|&i| (perm_value(g, i), i))
            .collect();
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        return v.into_iter().take(n).map(|(_, i)| i).collect();
    }
    let mut v: Vec<(f32, usize)> = cands
        .iter()
        .map(|&i| {
            let x = &g.perms[i];
            let focus = if g.focus == Some(x.id) { 100.0 } else { 0.0 };
            let mine = if x.ctrl as usize == me { 0.0 } else { -50.0 };
            let ready = if x.is_creature() && !x.tapped {
                0.5
            } else {
                0.0
            };
            (focus + mine + perm_value(g, i) + ready, i)
        })
        .collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    v.into_iter().take(n).map(|(_, i)| i).collect()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hit {
    Player(usize),
    Perm(u32),
    None,
}

/// Where to point N damage: a lethal burn to a player, the best creature or planeswalker it
/// kills, or the biggest threat's face.
pub fn damage_target(g: &Game, ctx: &Ctx, to: &crate::abilities::Target, n: i32) -> Hit {
    let me = ctx.ctrl;
    let face_ok = to.kind.takes_both() || to.kind == Kind::Player;
    if face_ok {
        if let Some(o) = g
            .opponents(me)
            .into_iter()
            .find(|&o| g.players[o].life <= n && !g.player_hexproof(o))
        {
            return Hit::Player(o);
        }
    }
    let t1 = crate::abilities::Target { count: 1, ..*to };
    let cands = g.candidates(ctx, &t1, true);
    // The creature the spell was cast for (instant removal on an attacker), when this kills
    // it: a bite cast at an attacker took a creature that wasn't in the fight instead.
    if let Some(i) = g
        .focus
        .and_then(|id| g.idx(id))
        .filter(|i| cands.contains(i))
    {
        let x = &g.perms[i];
        if x.ctrl as usize != me
            && x.is_creature()
            && !x.has(INDESTRUCTIBLE)
            && x.damage < x.t
            && x.t - x.damage <= n as i16
        {
            return Hit::Perm(x.id);
        }
    }
    let best = cands
        .iter()
        .filter(|&&i| {
            let x = &g.perms[i];
            x.ctrl as usize != me
                && ((x.is(T_PLANESWALKER) && !x.is_creature())
                    || (!x.has(INDESTRUCTIBLE) && x.t - x.damage <= n as i16))
                // (Already dealt lethal damage, by an earlier part of the same spell.)
                && !(x.is_creature() && x.damage >= x.t)
        })
        .map(|&i| {
            (
                perm_value(g, i) * weight(g, me, g.perms[i].ctrl as usize),
                i,
            )
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    match best {
        Some((v, i)) if v >= n as f32 * 0.6 || !face_ok => Hit::Perm(g.perms[i].id),
        _ if face_ok => choose_opponent(g, me, 0)
            .map(Hit::Player)
            .unwrap_or(Hit::None),
        Some((_, i)) => Hit::Perm(g.perms[i].id),
        None => Hit::None,
    }
}

/// A target for `n` damage that must be aimed at something though `damage_target` wants
/// nothing: an opponent's permanent (no ward to pay if there is a choice, then the most
/// valuable), or one of ours (one that survives it if there is one, then the least valuable),
/// or ourselves.
pub fn least_bad_damage_target(g: &Game, ctx: &Ctx, to: &crate::abilities::Target, n: i32) -> Hit {
    let me = ctx.ctrl;
    let t1 = crate::abilities::Target { count: 1, ..*to };
    let warded = |x: &Perm| x.ward > 0 || x.card.is_some_and(|r| g.card(r).ward_cost != Default::default());
    let survives = |x: &Perm| {
        let left = if x.is_creature() { x.t - x.damage } else { x.loyalty };
        x.is_creature() && x.has(INDESTRUCTIBLE) || left as i32 > n
    };
    // (A ward we can't pay counters the ability, which suits us: such a target counts too.)
    g.ext.legal_check.set(true);
    let all = g.candidates(ctx, &t1, true);
    g.ext.legal_check.set(false);
    let theirs = all
        .into_iter()
        .filter(|&i| g.perms[i].ctrl as usize != me)
        .max_by(|&a, &b| {
            // (No ward; else one we can't pay, which costs nothing.)
            let key = |i: usize| {
                let x = &g.perms[i];
                (!warded(x), !g.ward_payable(me, x), perm_value(g, i))
            };
            let (a, b) = (key(a), key(b));
            (a.0, a.1).cmp(&(b.0, b.1)).then(a.2.total_cmp(&b.2))
        });
    let ours = || {
        g.candidates(ctx, &t1, false)
            .into_iter()
            .filter(|&i| g.perms[i].ctrl as usize == me)
            .max_by(|&a, &b| {
                let key = |i: usize| (survives(&g.perms[i]), -perm_value(g, i));
                let (a, b) = (key(a), key(b));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
    };
    if let Some(i) = theirs {
        return Hit::Perm(g.perms[i].id);
    }
    let ours = ours();
    // ("Any target" is also ourselves: rather some life than a permanent that would die.)
    let survives = ours.is_some_and(|i| survives(&g.perms[i]));
    if to.kind.takes_both() && !survives && (ours.is_none() || g.players[me].life > n + 5) {
        return Hit::Player(me);
    }
    ours.map_or(Hit::None, |i| Hit::Perm(g.perms[i].id))
}

/// "Target creature can't block this turn" during `p`'s combat, before blocks: the
/// defender's creature whose block costs `p` the most (`blocker_to_stop`, as the attack
/// planner predicts it) and what keeping it out of the fight is worth (None outside that
/// window, or when no predicted block matters).
pub fn net_target(g: &Game, p: usize) -> Option<(u32, f32)> {
    if !g.in_combat || g.active != p || g.ext.attack_def.is_empty() {
        return None;
    }
    // Blocks are declared once: a creature already blocking means it's too late.
    if g.perms.iter().any(|x| x.blocking) {
        return None;
    }
    let id = blocker_to_stop(g, p)?;
    let b = g.idx(id)?;
    let d = g.perms[b].ctrl as usize;
    // What that block costs our attack (as `group_value` counts damage and trades).
    let attacks: Vec<Attack> = g
        .ext
        .attack_def
        .iter()
        .filter(|x| x.1 as usize == d && g.idx(x.0).is_some())
        .map(|x| Attack {
            attacker: x.0,
            def: Def::Player(d),
            blockers: Vec::new(),
            blocked: false,
        })
        .collect();
    let blocks = declare_blocks(g, d, &attacks);
    let w = weight(g, p, d);
    let outcome = |a: usize, bl: &[usize]| -> f32 {
        let at = &g.perms[a];
        if bl.is_empty() || at.has(MENACE) && bl.len() == 1 {
            return (dmg_of(g, at) + g.players[d].attacked_power as i32).max(0) as f32 * 0.6 * w;
        }
        let c = clash(g, a, bl);
        let killed: f32 = c.dead.iter().map(|&x| perm_value(g, x)).sum();
        killed + c.through as f32 * 0.6 * w - if c.att_dies { perm_value(g, a) } else { 0.0 }
    };
    let (_, att) = blocks.iter().find(|x| x.0 == id)?;
    let a = g.idx(*att)?;
    let bl: Vec<usize> = blocks
        .iter()
        .filter(|x| x.1 == *att)
        .filter_map(|x| g.idx(x.0))
        .collect();
    let rest: Vec<usize> = bl.iter().copied().filter(|&x| x != b).collect();
    Some((id, (outcome(a, &rest) - outcome(a, &bl)).max(0.0)))
}

/// The biggest of these creatures (board indices): who fights or bites.
pub fn best_of(g: &Game, mine: &[usize]) -> Option<usize> {
    mine.iter().copied().max_by_key(|&i| g.perms[i].p as i32 * 2 + g.perms[i].t as i32)
}

/// The biggest creature `me` controls that a spell of theirs could target (not a Progenitus:
/// protection from everything).
pub fn best_fighter(g: &Game, me: usize) -> Option<usize> {
    let mut mine = g.own_creatures(me, None);
    mine.retain(|&i| g.perms[i].protection & PROT_ALL == 0 && !g.perms[i].has(SHROUD));
    best_of(g, &mine)
}

pub fn sacrifice_choice(g: &Game, o: usize, types: u16) -> Option<usize> {
    sacrifice_choice_r(g, o, types, &Restr::default())
}

/// The permanent player `o` sacrifices when it must also meet `r` ("a creature with the
/// greatest mana value among creatures they control").
pub fn sacrifice_choice_r(g: &Game, o: usize, types: u16, r: &Restr) -> Option<usize> {
    let d = g.dyn_values(r, None, o, None);
    let mut cands: Vec<usize> = (0..g.perms.len())
        .filter(|&i| {
            g.perms[i].ctrl as usize == o
                && g.perms[i].fits_types(types)
                && g.perm_ok(r, &g.perms[i], &d)
        })
        .collect();
    g.keep_greatest(r, &mut cands);
    cands
        .into_iter()
        .min_by(|&a, &b| sac_value(g, a).partial_cmp(&sac_value(g, b)).unwrap())
}

/// The opponent a "target opponent sacrifices a creature" should hit: the one whose
/// creature it takes is worth most to us (their least valuable one, weighted by how much we
/// want to hurt them); none when nobody has a creature.
pub fn edict_victim(g: &Game, me: usize, r: &Restr) -> Option<usize> {
    g.opponents(me)
        .into_iter()
        .filter_map(|o| {
            sacrifice_choice_r(g, o, T_CREATURE, r)
                .map(|i| (perm_value(g, i) * weight(g, me, o), o))
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|x| x.1)
        .or_else(|| choose_opponent(g, me, 0))
}

pub fn fodder(g: &Game, p: usize, types: u16, src_id: u32) -> Option<usize> {
    (0..g.perms.len())
        .filter(|&i| {
            let x = &g.perms[i];
            x.ctrl as usize == p
                && x.id != src_id
                && x.commander == 0
                && x.fits_types(types)
        })
        .filter(|&i| sac_value(g, i) < 3.0 || g.perms[i].is_token())
        .min_by(|&a, &b| sac_value(g, a).partial_cmp(&sac_value(g, b)).unwrap())
}

/// What `p` sacrifices to pay a cost that must be paid ("as an additional cost to cast this
/// spell, sacrifice a creature"): spare fodder, else the least valuable one (never the
/// commander).
pub fn sac_for_cost(g: &Game, p: usize, types: u16) -> Option<usize> {
    let spent_ok = exp_on(g, p, exp::SAC_SPENT_CMDR);
    let pick = |fodder_only: bool| {
        (0..g.perms.len())
            .filter(|&i| {
                let x = &g.perms[i];
                x.ctrl as usize == p
                    && (x.commander == 0 || spent_ok && sac_cost_value(g, i) < perm_value(g, i))
                    && x.fits_types(types)
                    && (!fodder_only || x.commander != 0 || sac_value(g, i) < 3.0 || x.is_token())
            })
            .min_by(|&a, &b| {
                sac_cost_value(g, a)
                    .partial_cmp(&sac_cost_value(g, b))
                    .unwrap()
            })
    };
    if spent_ok {
        return pick(true).or_else(|| pick(false));
    }
    fodder(g, p, types, u32::MAX).or_else(|| pick(false))
}

/// What sacrificing permanent `i` to pay a cost costs its controller: its worth, and for a
/// power-up commander whose power-up is spent (`exp::SAC_SPENT_CMDR`) only the share
/// `engine_loss` counts when it dies (the re-cast re-arms the power-up).
pub(crate) fn sac_cost_value(g: &Game, i: usize) -> f32 {
    let v = sac_value(g, i);
    let x = &g.perms[i];
    if x.commander != 0 && x.powered && exp_on(g, x.ctrl as usize, exp::SAC_SPENT_CMDR) {
        v * engine_loss(g, i)
    } else {
        v
    }
}

pub fn untap_choice(g: &Game, me: usize, cands: &[usize]) -> Option<usize> {
    let tapped: Vec<usize> = cands
        .iter()
        .copied()
        .filter(|&i| g.perms[i].tapped && g.perms[i].ctrl as usize == me)
        .collect();
    tapped
        .iter()
        .copied()
        .find(|&i| g.perms[i].is(T_LAND))
        .or_else(|| {
            tapped
                .iter()
                .copied()
                .max_by(|&a, &b| perm_value(g, a).partial_cmp(&perm_value(g, b)).unwrap())
        })
}

pub fn best_to_copy(g: &Game, me: usize, any: bool) -> Option<usize> {
    (0..g.perms.len())
        .filter(|&i| {
            g.perms[i].is_creature()
                && g.perms[i].card.is_some()
                && (any || g.perms[i].ctrl as usize == me)
        })
        .max_by(|&a, &b| {
            copy_gain(g, me, a)
                .partial_cmp(&copy_gain(g, me, b))
                .unwrap()
        })
}

/// What a token copy of creature `i` is worth to `me`: the creature again - but a copy of
/// our own legend only replaces it (the legend rule): its arrival again, nothing more. Not
/// a spent power-up back, as a blink gives: the original goes, and a commander replaced by
/// a token of itself is a commander to cast again (valued with the power-up, the bot copied
/// Thanos in 25 of 33 casts of Self-Reflection and the card cost 2.7 points of win rate).
pub fn copy_gain(g: &Game, me: usize, i: usize) -> f32 {
    let x = &g.perms[i];
    if x.ctrl as usize == me && x.is(T_LEGENDARY) {
        if x.commander > 0 {
            return 0.0;
        }
        x.card.map_or(0.0, |r| arrival_now(g, me, g.card(r)))
    } else {
        perm_value(g, i)
    }
}

fn arrival_value(c: &SimCard) -> f32 {
    c.abilities
        .iter()
        .filter(|a| matches!(a.trig, Trig::Enters))
        .flat_map(|a| a.effects.iter())
        .map(effect_value)
        .sum()
}

/// `arrival_value` for a card entering under `p` now: an enters ability's part behind a
/// "you may pay ..." that `p` can't (or wouldn't) pay now counts nothing. The Mind Stone, at
/// the end step with no mana open, blinked Lich's Relic ("When this Equipment enters, you
/// may pay {2}. When you do, for each opponent, destroy ...": nothing without the {2}) over
/// Stony-Voiced Goblins (each opponent discards). With `exp::ETB_PAYABLE` off: as before.
fn arrival_now(g: &Game, p: usize, c: &SimCard) -> f32 {
    if !exp_on(g, p, exp::ETB_PAYABLE) {
        return arrival_value(c);
    }
    c.abilities
        .iter()
        .filter(|a| matches!(a.trig, Trig::Enters))
        .flat_map(|a| {
            // (Only costs that don't depend on the arriving permanent itself: mana, life, a
            // discard.)
            let unpaid = a.pay.as_ref().is_some_and(|pc| {
                pc.optional
                    && matches!(
                        pc.cost,
                        ResCost::Mana(_) | ResCost::Life(_) | ResCost::LifeAny | ResCost::Discard
                    )
                    && pay_price(g, p, None, pc).is_none()
            });
            let upto = match (&a.pay, unpaid) {
                (Some(pc), true) => pc.first as usize,
                _ => a.effects.len(),
            };
            a.effects.iter().take(upto)
        })
        .map(effect_value)
        .sum()
}

pub fn blink_choice(g: &Game, me: usize, not: Option<u32>, types: u16) -> Option<usize> {
    blink_pick(g, me, not, types, false, &[])
}

/// `blink_choice` for a blink that returns the card at once: a commander may go too (its
/// owner leaves it in exile, and it comes back as a commander).
pub fn blink_choice_now(g: &Game, me: usize, not: Option<u32>, types: u16) -> Option<usize> {
    blink_pick(g, me, not, types, true, &[])
}

/// What blinking permanent `i` is worth: its arrival again, and - for a once-only power-up
/// already used (Thanos) - that power-up back, less the counters it loses.
fn blink_gain(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let c = g.card(x.card.unwrap());
    let mut v = arrival_now(g, x.ctrl as usize, c);
    // "Exile target ... until ~ leaves the battlefield" (Web Up, Stasis Snare, Celebrate the
    // Mountain-king) gives its catch back first: only a better catch is a gain. (The Mind
    // Stone blinked Web Up to exile the same creature again in 14 of 30 such blinks.)
    let held: f32 = x
        .holding
        .iter()
        .filter(|(owner, _)| *owner != x.ctrl)
        .map(|&(_, r)| g.card(r).value.max(0.0))
        .sum();
    if held > 0.0 {
        let until: f32 = c
            .abilities
            .iter()
            .filter(|a| matches!(a.trig, Trig::Enters))
            .flat_map(|a| a.effects.iter())
            .filter(|e| matches!(e, Effect::Exile { until: true, .. }))
            .map(effect_value)
            .sum();
        let best = |o: usize| {
            (0..g.perms.len())
                .filter(|&k| g.perms[k].ctrl as usize == o && !g.perms[k].is(T_LAND))
                .map(|k| perm_value(g, k))
                .fold(0.0, f32::max)
        };
        let opps = g.opponents(x.ctrl as usize);
        let now: f32 = if x.holding.len() > 1 {
            opps.iter().map(|&o| best(o)).sum()
        } else {
            opps.iter().map(|&o| best(o)).fold(0.0, f32::max)
        };
        v -= until * (1.0 - ((now - held) / now.max(0.1)).clamp(0.0, 1.0));
    }
    if x.powered {
        // Paid again at full cost on a later turn: about half of what it would do now.
        v += c
            .abilities
            .iter()
            .filter(|a| matches!(a.trig, Trig::PowerUp(_)))
            .map(|a| ability_now(g, x.ctrl as usize, a, Some(x.id)).max(0.0) * 0.5)
            .sum::<f32>();
    }
    v - 0.8 * x.counters.max(0) as f32 - 0.3 * x.other_counters.max(0) as f32
}

/// The best blink, but not `not` (the source) nor any of `skip` (chosen already: the other
/// target of a blink of two). `cmdr`: a commander may go too.
pub fn blink_pick(
    g: &Game,
    me: usize,
    not: Option<u32>,
    types: u16,
    cmdr: bool,
    skip: &[u32],
) -> Option<usize> {
    (0..g.perms.len())
        .filter(|&i| {
            let x = &g.perms[i];
            x.ctrl as usize == me
                && x.tok == Tok::None
                && (x.commander == 0 || cmdr && x.owner as usize == me)
                && x.card.is_some()
                && Some(x.id) != not
                && !skip.contains(&x.id)
                && (x.is(types) || types & T_CREATURE != 0 && x.is_creature())
                // ("Nonland": a basic land's other type bits don't make it one.)
                && (types & T_LAND != 0 || !x.is(T_LAND))
        })
        .map(|i| (blink_gain(g, i), i))
        .filter(|(v, _)| *v > 0.0)
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, i)| i)
}

/// The best of `cands`, creatures `me` owns, to exile and return under `me`'s control
/// (Charming Prince), and its worth: one an opponent controls is worth itself as well, our
/// own as `blink_pick` rates it.
pub(crate) fn owned_blink(g: &Game, me: usize, cands: &[usize], now: bool) -> Option<(f32, usize)> {
    cands
        .iter()
        .copied()
        .filter(|&i| {
            let x = &g.perms[i];
            x.tok == Tok::None && x.card.is_some() && (x.commander == 0 || now || x.ctrl as usize != me)
        })
        .map(|i| {
            let back = if g.perms[i].ctrl as usize == me { 0.0 } else { perm_value(g, i).max(0.1) };
            (blink_gain(g, i).max(-0.5 * back) + back, i)
        })
        .filter(|(v, _)| *v > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

pub fn best_preparable(g: &Game, me: usize) -> Option<usize> {
    (0..g.perms.len()).find(|&i| {
        let x = &g.perms[i];
        x.ctrl as usize == me
            && !x.prepared
            && x.card.is_some_and(|r| {
                g.card(r)
                    .back
                    .as_ref()
                    .is_some_and(|b| b.kind == BackKind::Prepare)
            })
    })
}

pub fn unattached_equipment(g: &Game, me: usize) -> Option<usize> {
    (0..g.perms.len()).find(|&i| {
        g.perms[i].ctrl as usize == me
            && g.perms[i].is(T_EQUIPMENT)
            && g.perms[i].attached.is_none()
    })
}

/// The creature an Equipment should go on: evasive, big, ready to attack, not already
/// carrying gear.
pub fn equip_target(g: &Game, me: usize, equip_id: u32) -> Option<usize> {
    (0..g.perms.len())
        .filter(|&i| {
            let x = &g.perms[i];
            x.ctrl as usize == me
                && x.is_creature()
                && !x.has(DEFENDER)
                && !x.locked
                && x.protection & PROT_ALL == 0
        })
        .map(|i| {
            let x = &g.perms[i];
            let geared = g
                .perms
                .iter()
                .filter(|e| e.is(T_EQUIPMENT) && e.attached == Some(x.id) && e.id != equip_id)
                .count() as f32;
            let evasive = if x.has(FLYING | UNBLOCKABLE | MENACE | TRAMPLE) {
                2.0
            } else {
                0.0
            };
            let lifelink_bonus = if x.has(DOUBLE_STRIKE) { 2.0 } else { 0.0 };
            (
                x.p as f32 + evasive + lifelink_bonus
                    - geared * 1.5
                    - if x.sick { 0.5 } else { 0.0 },
                i,
            )
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
        .map(|(_, i)| i)
}

/// An Aura that steals what it enchants (`STEALS_ATTACHED`): Some(true) when it may enchant
/// any permanent ("you control enchanted permanent"), Some(false) for creatures only.
pub(crate) fn steals_attached(c: &SimCard) -> Option<bool> {
    c.abilities.iter().find_map(|a| {
        a.effects
            .iter()
            .any(|e| matches!(e, Effect::Rule(r) if r == STEALS_ATTACHED))
            .then(|| has!(a.text, "enchanted permanent"))
    })
}

pub fn aura_target(g: &Game, p: usize, card: CardRef) -> Option<usize> {
    let c = g.card(card);
    // "Enchanted permanent is a Construct creature with base power and toughness 5/5"
    // (Puppet Crafting): one of our artifacts or enchantments that isn't a creature yet.
    if c.attached_sets.is_some_and(|s| s.creature && !s.blank) {
        return (0..g.perms.len())
            .filter(|&i| {
                let x = &g.perms[i];
                x.ctrl as usize == p
                    && x.is(T_ARTIFACT | T_ENCHANTMENT)
                    && !x.is(T_AURA)
                    && !x.is_creature()
            })
            .min_by(|&a, &b| perm_value(g, a).partial_cmp(&perm_value(g, b)).unwrap());
    }
    // "Enchant land" with a mana ability for the land (New Horizons): one of our own lands,
    // an untapped basic first.
    if c.enchant_land {
        return (0..g.perms.len())
            .filter(|&i| {
                let x = &g.perms[i];
                x.ctrl as usize == p
                    && x.is(T_LAND)
                    && !g.perms.iter().any(|y| y.attached == Some(x.id))
            })
            .max_by_key(|&i| {
                let x = &g.perms[i];
                (!x.is_creature(), x.is(T_BASIC), !x.tapped)
            });
    }
    // "Enchant permanent / You control enchanted permanent" (Confiscate): any nonland
    // permanent of an opponent's will do.
    let any = steals_attached(c) == Some(true);
    let creatures: Vec<usize> = (0..g.perms.len())
        .filter(|&i| {
            let x = &g.perms[i];
            (x.is_creature() || any && !x.is(T_LAND))
                && x.protection & PROT_ALL == 0
                && !(x.ctrl as usize != p
                    && (x.has(HEXPROOF | SHROUD) || x.hexproof_from & c.colors != 0))
        })
        .collect();
    if !c.harmful_aura
        && exp_on(g, p, exp::COPY_AURA_HOST)
        && c.abilities.iter().any(|a| a.text.contains("enchanted creature becomes a copy"))
    {
        return creatures
            .iter()
            .copied()
            .filter(|&i| g.perms[i].ctrl as usize == p)
            .min_by(|&a, &b| perm_value(g, a).partial_cmp(&perm_value(g, b)).unwrap());
    }
    if c.harmful_aura {
        choose_victims(
            g,
            p,
            &creatures
                .into_iter()
                .filter(|&i| g.perms[i].ctrl as usize != p)
                .collect::<Vec<_>>(),
            1,
        )
        .first()
        .copied()
    } else {
        choose_friends(
            g,
            p,
            &creatures
                .into_iter()
                .filter(|&i| g.perms[i].ctrl as usize == p)
                .collect::<Vec<_>>(),
            1,
        )
        .first()
        .copied()
    }
}

// ------------------------------------------------------------ hand, library, graveyard

fn lands_total(g: &Game, p: usize) -> usize {
    let pl = &g.players[p];
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is(T_LAND))
        .count()
        + pl.hand
            .iter()
            .filter(|&&c| pl.cards[c as usize].is(T_LAND))
            .count()
}

/// Colours the lands in `p`'s hand make.
fn hand_land_colours(g: &Game, p: usize) -> u8 {
    let pl = &g.players[p];
    pl.hand
        .iter()
        .map(|&c| &pl.cards[c as usize])
        .filter(|c| c.is(T_LAND))
        .fold(0, |m, c| m | c.produces)
}

fn lands_in_play(g: &Game, p: usize) -> usize {
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is(T_LAND))
        .count()
}

/// How much a card in hand (or library) is worth to its owner now.
pub fn card_worth(g: &Game, p: usize, c: &SimCard) -> f32 {
    if c.is(T_LAND) {
        // A land is worth more while the hand holds spells the lands can't cast yet.
        let inplay = lands_in_play(g, p);
        if inplay >= 7 {
            return 0.3;
        }
        let pl = &g.players[p];
        let waiting = pl
            .hand
            .iter()
            .map(|&k| &pl.cards[k as usize])
            .filter(|x| !x.is(T_LAND) && x.mv as usize > inplay)
            .count() as f32;
        return if lands_total(g, p) >= 7 && waiting == 0.0 {
            0.3
        } else {
            (2.5 + 0.8 * waiting).min(5.0)
        };
    }
    // A spell that draws two or more is a card that makes cards.
    if c.abilities.iter().any(|a| {
        matches!(a.trig, Trig::Spell)
            && a.effects
                .iter()
                .any(|e| matches!(e, Effect::Draw { amount, you: true } if amount.n >= 2))
    }) {
        return c.value.max(5.0) - (c.mv as f32 - lands_in_play(g, p) as f32 - 1.0).max(0.0);
    }
    // Colours its lands can't make, and mana it's far from, make a card worth less.
    let (mut lands, mut have) = (0.0f32, 0u8);
    for x in g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is(T_LAND))
    {
        lands += 1.0;
        have |= x.card.map_or(0, |r| g.card(r).produces);
    }
    let offcolour = lands >= 3.0 && pip_mask(&c.cost) & !have != 0;
    c.value * if offcolour { 0.6 } else { 1.0 } - (c.mv as f32 - lands - 1.0).max(0.0)
}

pub fn discard_choice(g: &Game, p: usize) -> Option<usize> {
    let pl = &g.players[p];
    (0..pl.hand.len()).min_by(|&a, &b| {
        let va = card_worth(g, p, &pl.cards[pl.hand[a] as usize]);
        let vb = card_worth(g, p, &pl.cards[pl.hand[b] as usize]);
        va.partial_cmp(&vb).unwrap()
    })
}

pub fn best_card_in_hand(g: &Game, o: usize) -> Option<usize> {
    let pl = &g.players[o];
    (0..pl.hand.len())
        .filter(|&h| !pl.cards[pl.hand[h] as usize].is(T_LAND))
        .max_by(|&a, &b| {
            pl.cards[pl.hand[a] as usize]
                .value
                .partial_cmp(&pl.cards[pl.hand[b] as usize].value)
                .unwrap()
        })
}

/// Colours the player's hand needs that its mana can't make yet.
pub fn missing_colors(g: &Game, p: usize) -> u8 {
    let pl = &g.players[p];
    let have = g.sources(p).iter().fold(0u8, |m, s| m | s.1)
        | g.perms
            .iter()
            .filter(|x| x.ctrl as usize == p && x.is(T_LAND))
            .filter_map(|x| x.card)
            .fold(0u8, |m, r| m | g.card(r).produces);
    let mut need = 0u8;
    for &c in pl.hand.iter().chain(pl.command.iter().map(|(c, _)| c)) {
        for (i, &n) in pl.cards[c as usize].cost.pips.iter().enumerate() {
            if n > 0 {
                need |= 1 << i;
            }
        }
    }
    // Power-ups still to use ({C}{W}{U}{B}{R}{G}: Thanos), on the battlefield or on the
    // commander waiting in the command zone.
    let pu = |c: &SimCard| {
        c.abilities.iter().fold(0u8, |m, a| match &a.trig {
            Trig::PowerUp(full) => {
                m | pip_mask(full) | if full.colorless > 0 { COLORLESS } else { 0 }
            }
            _ => m,
        })
    };
    for x in g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize == p && !x.powered)
    {
        if let Some(r) = x.card {
            need |= pu(g.card(r));
        }
    }
    for &(c, _) in &pl.command {
        need |= pu(&pl.cards[c as usize]);
    }
    need & !have
}

pub fn land_to_fetch(g: &Game, p: usize, basic_only: bool) -> Option<usize> {
    let pl = &g.players[p];
    let missing = missing_colors(g, p);
    // (`fetchable` cards are lands: the others only have to say that they aren't.)
    let library = pl.library.ask(Question::Lands);
    (0..library.len())
        .filter(|&k| {
            let c = &pl.cards[library[k] as usize];
            g.fetchable(c, basic_only)
        })
        .max_by_key(|&k| {
            let c = &pl.cards[library[k] as usize];
            (
                (c.produces & missing).count_ones() * 4 + c.produces.count_ones(),
                !c.enters_tapped,
            )
        })
}

/// Scry / surveil: keep what the next turns need, send the rest away.
pub fn scry(g: &mut Game, p: usize, k: usize, surveil: bool) {
    let lands_now = lands_total(g, p);
    let n = g.players[p].library.len();
    let k = k.min(n);
    let mut keep = Vec::new();
    let mut away = Vec::new();
    for _ in 0..k {
        let c = g.players[p].library.pop().unwrap();
        let card = &g.players[p].cards[c as usize];
        let good = if card.is(T_LAND) {
            lands_now
                + keep
                    .iter()
                    .filter(|&&x: &&u16| g.players[p].cards[x as usize].is(T_LAND))
                    .count()
                < 6
        } else {
            card.mv as usize <= lands_now + 2
        };
        if good { keep.push(c) } else { away.push(c) }
    }
    for c in keep.into_iter().rev() {
        g.players[p].library.push(c);
    }
    for c in away {
        if surveil {
            g.put_in_graveyard(p, c);
        } else {
            g.players[p].library.insert(0, c);
        }
    }
    g.players[p].scried_turn = true;
    g.emit(Ev::Scry, p, None);
}

/// Look at the top N, take the best (of the kind `r` allows: "you may reveal a Hero card
/// from among them"), the rest go to the bottom.
pub fn dig(g: &mut Game, p: usize, n: usize, lands_ok: bool, r: &Restr) {
    let n = n.min(g.players[p].library.len());
    if n == 0 {
        return;
    }
    let len = g.players[p].library.len();
    let top: Vec<u16> = g.players[p].library.drain(len - n..).collect();
    let d = g.dyn_values(r, None, p, None);
    let best = (0..top.len())
        .filter(|&k| Game::card_ok(r, &g.players[p].cards[top[k] as usize], &d))
        .max_by(|&a, &b| {
            let ca = &g.players[p].cards[top[a] as usize];
            let cb = &g.players[p].cards[top[b] as usize];
            let va = if ca.is(T_LAND) && !lands_ok {
                -1.0
            } else {
                card_worth(g, p, ca)
            };
            let vb = if cb.is(T_LAND) && !lands_ok {
                -1.0
            } else {
                card_worth(g, p, cb)
            };
            va.partial_cmp(&vb).unwrap()
        });
    for (i, c) in top.into_iter().enumerate() {
        if Some(i) == best {
            g.players[p].hand.push(c);
        } else {
            g.players[p].library.insert(0, c);
        }
    }
}

pub fn tutor_choice(g: &Game, p: usize, text: &str, r: &Restr) -> Option<usize> {
    if (text.contains("land card") || text.contains("basic land")) && !text.contains("creature") {
        return land_to_fetch(g, p, text.contains("basic"));
    }
    let pl = &g.players[p];
    tutor_candidates(g, p, text, r)
        .into_iter()
        .max_by(|&a, &b| {
            card_worth(g, p, &pl.cards[pl.library[a] as usize])
                .partial_cmp(&card_worth(g, p, &pl.cards[pl.library[b] as usize]))
                .unwrap()
        })
}

/// The library cards (indices) a "search your library for ..." may find.
pub fn tutor_candidates(g: &Game, p: usize, text: &str, r: &Restr) -> Vec<usize> {
    let pl = &g.players[p];
    // "Search your library for a Plan card": a card of that subtype only.
    let sub = text
        .split("search your library for a")
        .nth(1)
        .map(|s| s.trim_start_matches('n').trim_start())
        .and_then(|s| s.split(" card").next())
        .filter(|w| !w.is_empty() && !w.contains(' ') && !w.starts_with("card"))
        .filter(|w| {
            ![
                "creature",
                "land",
                "artifact",
                "equipment",
                "enchantment",
                "instant",
                "sorcery",
                "planeswalker",
                "basic",
                "legendary",
                "permanent",
                "nonland",
            ]
            .contains(w)
        });
    // The card type the text names (0: any card). Read once, not once per library card.
    let want_type = if text.contains("creature card") {
        T_CREATURE
    } else if text.contains("land card") || text.contains("basic land") {
        T_LAND
    } else if text.contains("artifact card") {
        T_ARTIFACT
    } else if text.contains("equipment card") {
        T_EQUIPMENT
    } else if text.contains("enchantment card") {
        T_ENCHANTMENT
    } else if text.contains("instant or sorcery") {
        T_INSTANT | T_SORCERY
    } else {
        0
    };
    let want = |c: &SimCard| match sub {
        Some(s) => c.has_subtype(s),
        None => want_type == 0 || c.is(want_type),
    };
    if (text.contains("land card") || text.contains("basic land")) && !text.contains("creature") {
        let basic = text.contains("basic");
        return (0..pl.library.len())
            .filter(|&k| {
                let c = &pl.cards[pl.library[k] as usize];
                c.is(T_LAND) && (!basic || c.is(T_BASIC))
            })
            .collect();
    }
    let d = g.dyn_values(r, None, p, None);
    (0..pl.library.len())
        .filter(|&k| want(&pl.cards[pl.library[k] as usize]))
        .filter(|&k| Game::card_ok(r, &pl.cards[pl.library[k] as usize], &d))
        .collect()
}

pub fn reanimate_choice(
    g: &Game,
    me: usize,
    any: bool,
    r: &Restr,
    d: &Dyn,
) -> Option<(usize, usize)> {
    let mut best: Option<(f32, usize, usize)> = None;
    // "Return target creature card" unless the text names other cards ("permanent card").
    let creature = r.any_types == 0 && r.not_types & T_LAND == 0;
    for o in 0..g.players.len() {
        if !any && o != me {
            continue;
        }
        let pl = &g.players[o];
        for (k, &c) in pl.graveyard.iter().enumerate() {
            let card = &pl.cards[c as usize];
            let fits = if creature {
                card.is(T_CREATURE)
            } else {
                card.is_permanent()
            };
            if fits && Game::card_ok(r, card, d) && best.is_none_or(|b| card.value > b.0) {
                best = Some((card.value, o, k));
            }
        }
    }
    best.map(|(_, o, k)| (o, k))
}

pub fn regrowth_choice(g: &Game, me: usize, creature: bool, r: &Restr, d: &Dyn) -> Option<usize> {
    regrowth_choice_but(g, me, creature, r, d, None)
}

/// `regrowth_choice`, but not the card at `not` (chosen already: the other of two targets).
pub fn regrowth_choice_but(
    g: &Game,
    me: usize,
    creature: bool,
    r: &Restr,
    d: &Dyn,
    not: Option<usize>,
) -> Option<usize> {
    let pl = &g.players[me];
    (0..pl.graveyard.len())
        .filter(|&k| Some(k) != not)
        .filter(|&k| !creature || pl.cards[pl.graveyard[k] as usize].is(T_CREATURE))
        .filter(|&k| Game::card_ok(r, &pl.cards[pl.graveyard[k] as usize], d))
        .max_by(|&a, &b| {
            pl.cards[pl.graveyard[a] as usize]
                .value
                .partial_cmp(&pl.cards[pl.graveyard[b] as usize].value)
                .unwrap()
        })
}

pub fn recast_choice(g: &Game, me: usize, types: u16) -> Option<usize> {
    let pl = &g.players[me];
    (0..pl.graveyard.len())
        .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(types))
        .max_by(|&a, &b| {
            pl.cards[pl.graveyard[a] as usize]
                .value
                .partial_cmp(&pl.cards[pl.graveyard[b] as usize].value)
                .unwrap()
        })
}

pub fn free_spell_choice(g: &Game, me: usize, limit: u8) -> Option<usize> {
    let pl = &g.players[me];
    (0..pl.hand.len())
        .filter(|&h| {
            let c = &pl.cards[pl.hand[h] as usize];
            // Cast free, X is 0 (CR 107.3b): an X spell is a poor pick; and taxes or
            // additional costs may still be unpayable.
            !c.is(T_LAND)
                && c.mv <= limit
                && !c.cost.x
                && !is_reactive_only(c)
                && g.can_cast(
                    me,
                    Src::Hand(h),
                    CastOpts {
                        free: true,
                        ..Default::default()
                    },
                )
                && g.free_cast_useful(me, (me as u8, pl.hand[h]))
        })
        .max_by(|&a, &b| {
            pl.cards[pl.hand[a] as usize]
                .value
                .partial_cmp(&pl.cards[pl.hand[b] as usize].value)
                .unwrap()
        })
}

// ------------------------------------------------------------ mulligan

/// Landcycling or a "search for a land" cycling cost: the card finds a land.
fn finds_land(find: &str) -> bool {
    find == "land" || ["plains", "island", "swamp", "mountain", "forest"].contains(&find)
}

/// A cheap mana rock or mana creature.
pub(crate) fn is_rock(c: &SimCard) -> bool {
    !c.is(T_LAND) && c.mana_ability && c.mv <= 3
}

/// A keepable hand: 3-5 lands (tapped or not); 2 lands with a mana rock AND a play by turn
/// two (until 2026-11-30 a rock, a landcycler or a castable 1-3 drop was enough, as a typical
/// player keeps - `exp::MULL_OLD` - which measured worse on every deck tried); 6 lands only
/// once a mulligan has been taken. (The old rule also wanted an untapped land and a castable early play on
/// the free hand: 25% of a 26-land deck's hands went back, against ~15% for a human.)
pub(crate) fn keepable(g: &Game, p: usize, attempt: u8) -> bool {
    let pl = &g.players[p];
    let hand: Vec<&SimCard> = pl.hand.iter().map(|&c| &pl.cards[c as usize]).collect();
    let lands: Vec<&&SimCard> = hand.iter().filter(|c| c.is(T_LAND)).collect();
    let colours = lands.iter().fold(0u8, |m, c| m | c.produces);
    let castable = |c: &SimCard| pip_mask(&c.cost) & !colours == 0;
    match lands.len() {
        3..=5 => true,
        6 => attempt > 0,
        2 if !exp_on(g, p, exp::MULL_OLD) => hand.iter().enumerate().any(|(i, r)| {
            is_rock(r)
                && hand
                    .iter()
                    .enumerate()
                    .any(|(j, c)| j != i && !c.is(T_LAND) && c.mv <= 2 && castable(c))
        }),
        2 => hand.iter().any(|c| {
            !c.is(T_LAND)
                && (c.mana_ability && c.mv <= 3
                    || c.cycling.as_ref().is_some_and(|(_, f)| finds_land(f))
                    || c.mv <= 3 && castable(c))
        }),
        _ => false,
    }
}

/// London mulligan (CR 103.5), with the first mulligan free as in multiplayer Commander.
pub fn mulligan(g: &mut Game, p: usize) {
    mulligan_from(g, p, 0);
}

/// `mulligan` from hand number `first` (0: the opening hand) on: a seat that already took
/// `first` mulligans. The third hand, or a later first one, is kept whatever it is.
pub(crate) fn mulligan_from(g: &mut Game, p: usize, first: u8) {
    let last = first.max(2);
    for attempt in first..=last {
        if attempt > first {
            let hand = std::mem::take(&mut g.players[p].hand);
            g.players[p].library.extend(hand);
            let mut lib = std::mem::take(&mut g.players[p].library);
            lib.shuffle(&mut g.rng);
            g.players[p].library = lib;
        }
        for _ in 0..7 {
            if let Some(c) = g.players[p].library.pop() {
                g.players[p].hand.push(c);
            }
        }
        g.players[p].mulligans = attempt;
        let keep = keepable(g, p, attempt);
        if g.log.is_some() {
            let pl = &g.players[p];
            let lands = pl
                .hand
                .iter()
                .filter(|&&c| pl.cards[c as usize].is(T_LAND))
                .count();
            let early = pl
                .hand
                .iter()
                .filter(|&&c| {
                    let card = &pl.cards[c as usize];
                    !card.is(T_LAND) && card.mv as usize <= lands.max(2) + 1
                })
                .count();
            let names: Vec<String> = pl
                .hand
                .iter()
                .map(|&c| pl.cards[c as usize].name.clone())
                .collect();
            let verdict = if keep {
                "keepable"
            } else if attempt == last {
                "not keepable, kept anyway (third hand)"
            } else {
                "not keepable (needs 3-5 lands, 6 after a mulligan, or 2 with a mana rock and a \
                 play by turn two): mulligan"
            };
            g.note(|| {
                format!(
                    "P{} opening hand #{}: {} lands, {} early plays -> {} | {}",
                    p,
                    attempt + 1,
                    lands,
                    early,
                    verdict,
                    names.join("; ")
                )
            });
        }
        if keep || attempt == last {
            bottom_cards(g, p, attempt);
            let kept = g.players[p].hand.len() as u8;
            if let Some(s) = g.stats.as_mut() {
                s.players[p].mulligans = attempt;
                s.players[p].kept = kept;
            }
            g.note(|| format!("P{} keeps {} cards after {} mulligan(s)", p, kept, attempt));
            return;
        }
    }
}

/// One card to the bottom per mulligan after the free one: the worst for the hand. Returns
/// the cards put there.
pub(crate) fn bottom_cards(g: &mut Game, p: usize, mulligans: u8) -> Vec<u16> {
    let mut out = Vec::new();
    for _ in 0..mulligans.saturating_sub(1) {
        if let Some(h) = discard_choice(g, p) {
            let c = g.players[p].hand.remove(h);
            if g.log.is_some() {
                let name = g.players[p].cards[c as usize].name.clone();
                g.note(|| format!("P{} puts {} on the bottom", p, name));
            }
            g.players[p].library.insert(0, c);
            out.push(c);
        }
    }
    out
}

// ------------------------------------------------------------ spell analysis

pub(super) fn spell_abilities(c: &SimCard, back: bool) -> &[SimAbility] {
    if back {
        c.back
            .as_ref()
            .map(|b| b.abilities.as_slice())
            .unwrap_or(&[])
    } else {
        &c.abilities
    }
}

fn effects_of(c: &SimCard, back: bool) -> impl Iterator<Item = &Effect> {
    spell_abilities(c, back)
        .iter()
        .filter(|a| matches!(a.trig, Trig::Spell))
        .flat_map(|a| a.effects.iter())
}

pub(crate) fn is_counter(c: &SimCard) -> bool {
    c.is(T_INSTANT) && effects_of(c, false).any(|e| *e == Effect::CounterSpell)
}

/// A creature with flash and "when ~ enters, counter target ... spell" (Voracious
/// Greatshark): cast in answer to a spell, its trigger counters it.
fn is_flash_counter(c: &SimCard) -> bool {
    c.is(T_CREATURE)
        && c.kw & FLASH != 0
        && c.abilities
            .iter()
            .any(|a| matches!(a.trig, Trig::Enters) && a.effects.contains(&Effect::CounterSpell))
}

fn is_fog(c: &SimCard) -> bool {
    // (Time Stop ends the turn: no combat damage either.)
    c.is(T_INSTANT)
        && effects_of(c, false)
            .any(|e| *e == Effect::Fog || matches!(e, Effect::Rule(l) if l == "ends the turn"))
}

/// Experimental behaviours (bit flags), off in the standard AI: a seat plays one when its
/// deck's `Prepared::ai_flags` has it, or every seat when `MSH_AI_EXP` (a number) does.
pub mod exp {
    /// The bits of the experiments: one per rule (u128 since 10 Dec, when the 64 of a u64
    /// ran out); a seat's `ai_flags` and `MSH_AI_EXP` hold them.
    pub type Bits = u128;

    // ---- Retired candidates (code and tests deleted; the bit went to a new flag, so old
    // result files that name these numbers mean the retired rule). Measured 2026-11-30 on
    // the Session 5 Thanos list, 10,000 paired games, one seat changed, new defaults
    // (`research/data/bot_rules_2026-11-29.txt`):
    //   HIT_LEADER (256): attacks weigh the biggest board 1.5x.            -0.04 ± 0.28
    //   BLOCK_TRADE (2048): blocks trade up to 1.5 points down.           -0.04 ± 0.14
    //   BLOCK_SHY (4096): blocks only when nothing dies or to survive.    -5.07 ± 0.31
    //   BOLD_ATTACK (16384): half the crack-back margin.                  -0.01 ± 0.08
    //   REMOVAL_PICKY (32768): the removal target floor a third higher.   +0.00 ± 0.04
    //   REMOVAL_EAGER (65536): that floor a third lower.                  -0.02 ± 0.03
    //   COMMANDER_FIRST (1 << 19): the commander before any other spell.  -3.97 ± 0.34
    //   TAP_OUT (1 << 25): no mana held up for instant-speed cards.       -0.17 ± 0.09
    //   FOCUS_FIRE (1 << 26): all non-lethal attackers at one opponent.   -0.08 ± 0.13
    // Lesson: thresholds on who to attack, block trades, the removal bar and the attack
    // margin are flat; a rule must be conditioned on what the card or the position is.
    //
    // Second and third batch, retired 2026-11-30. Measured on the owner's PC, 12,000 paired
    // games, one seat changed, the Session 5 Thanos list first (`research/pc_results/
    // 10_bot_rules/result.txt`; "mean" is over Session 5, Session 6, Drake, Will, JD,
    // Andrew, Spencer):
    //   FINISH_WEAK (128): attacks and "target opponent" at the player closest to dying
    //     (15 life or less).                                +0.16 ± 0.14, mean -0.08
    //   KILL_COMMANDERS (256): removal counts an opposing commander 2 points dearer
    //     (`MSH_KILL_COMMANDERS`; -3 spares them).          +0.18 ± 0.22, mean -0.06;
    //     spared -0.02 ± 0.13, mean +0.03
    //   CHUMP_LATE (2048): chump blocks only at 15 life or less (`MSH_CHUMP_LIFE`).
    //                                                       +0.14 ± 0.09, mean +0.08
    //   LAND_TEMPO (4096): the land that gets the most cast this turn first.
    //                                                       -0.17 ± 0.23, mean -0.09
    //   CAUTIOUS_ATTACK (8192): 1.5x the crack-back margin. +0.02 ± 0.10
    //   COUNTER_WIPES_ONLY (16384): counterspells only for wipes, commanders and spells of
    //     mana value 6 or more.      0.00 (no counterspell); Drake -0.07, Andrew -0.13 ± 0.09
    //   X_SIZE (32768): X spells at one size, all or a third of the spare mana
    //     (`MSH_X_SHARE`).           0.00 (no X spell); Drake -0.09 ± 0.09 / +0.20 ± 0.08
    //   COUNTER_PICKY (1 << 17): the counter bar a third higher.   0.00; Andrew +0.03
    //   COUNTER_EAGER (1 << 18): that bar a third lower.           0.00; Andrew +0.08 ± 0.05
    //   RESERVE_AHEAD (1 << 19): far ahead on board, the last creature card stays in hand.
    //                                                       -0.49 ± 0.13, mean -0.24
    //   COMMANDER_LATE (1 << 20): every commander waits for its power-up or a second play.
    //     Thanos +1.30 ± 0.37, Will's Smaug -1.33 ± 0.26, Drake's Tatyova -0.57 ± 0.17
    //     (8,000 games): adopted for power-up commanders only (`NO_POWERUP_WAIT`).
    //   RAMP_FIRST (1 << 21): rocks and ramp before every other spell in rounds 1-4.
    //                                         +0.12 ± 0.15; Session 6 -0.28 ± 0.14
    //   HOLD_UP_INTERACTION (1 << 24): a held counterspell's or removal's readiness counted
    //     in full against the turn's plays.                 +0.02 ± 0.01
    //   DUEL_MODE (1 << 25): heads-up, no multiplayer removal discount and no middle-rounds
    //     attack hold.                                      -0.09 ± 0.05, mean +0.05
    //   ENEMY_OF_ENEMY (1 << 26): an opponent aiming at our main enemy counts 0.6x for
    //     removal and attacks.                              +0.12 ± 0.24, mean +0.06
    //   POWERUP_LATE_ROUND (1 << 28): the power-up wait to round 12 instead of 8.
    //                                         +0.17 ± 0.12, Session 6 +0.12 ± 0.13, mean +0.05
    //   POWERUP_RECAST (1 << 29): a re-cast commander doesn't wait for its power-up.
    //                                         -0.35 ± 0.16, Session 6 -0.14 ± 0.16
    // Lesson: no general rule is positive across decks. What was adopted is conditioned on
    // the deck: the power-up wait, own wipe losses at 4x, strict two-land keeps, and a
    // power-up commander's deck drawing first.
    //
    // Retired 2026-12-01 (code and tests deleted; their bits are free now, so a result file
    // that names one of these numbers means the retired rule). The first four measured with
    // `policy_ab` on the Session 5 Thanos list, our seat changed, against the peer field and
    // the table; the rest in `research/data/bot_rules_2026-11-29.txt` and FINDINGS:
    //   WAIT_FOR_TARGET (1): instant-speed removal is only spent on a target worth a removal
    //     card.                       +0.01 ± 0.03 (40,000 games): it almost never isn't.
    //   HOLD_SPARE (2): instant-speed removal whose mana the turn leaves unused is held for
    //     an attacker or the end of the turn before ours.
    //                                 -0.24 ± 0.14 (table -0.68 ± 0.18): the threat gets
    //                                 three turns to act first.
    //   RESPOND_KILL (4): kill a creature in response to an Aura, an equip or a trick aimed
    //     at it by its controller.    -0.01 ± 0.01 (40,000 games): in 200 logged games the
    //                                 seat never had the removal and the mana at the time.
    //   HOLD_FOR_RESPONSE (8): removal's mana kept open through the opponents' turns when an
    //     opponent has an Equipment (`MSH_HOLD_TOL` card points of the turn's plan).
    //                                 +0.01 ± 0.01 at 1.5, -0.02 ± 0.02 at 4; holding
    //                                 whenever a window is possible -0.65 ± 0.06.
    //   EARLY_ENGINE (32): an "at the beginning of your ..." engine rated up to round 7 and
    //     down after round 10.        Session 5 +0.15 ± 0.07, Session 6 -0.07 ± 0.06, Drake
    //                                 -0.05, Will +0.09, JD +0.02 (30,000 games); every seat
    //                                 casting engines early -2.30 ± 0.19.
    //   THREAT_RETALIATE (1 << 30): the grudge also counts the worth of our permanents an
    //     opponent's spells and abilities removed (`Player::hurt`), +1 weight per 6 points up
    //     to 1.5.                     Session 5 -0.19 ± 0.32, Session 6 -0.43 ± 0.31, JD -0.40
    //                                 ± 0.19, mean -0.19 (12,000 games).
    //   MULL_LOOSE: any hand with 2-5 lands kept.
    //                                 -0.16 ± 0.08, 0.00, -0.08 against the old keep rule
    //                                 for Session 5, Will, JD.
    //   Fourth batch, Session 5 list, 8,000 paired games:
    //   ENGINE_SAFE_ATTACK (2048): a power-up commander stays home when the defender's two
    //     strongest blockers (and a trick's 2 with a card and two mana open) or a deathtouch
    //     creature could kill it.     -2.00 ± 0.26
    //   LIFE_FLOOR_CAP (4096): the crack-back margin a quarter of min(life, 40), not of all
    //     of it.                      +0.01 ± 0.01 (no game changed at 40)
    //   PARITY_COMMANDER (32768): the odd/even counts an opposing commander 0.6x.
    //                                 -0.19 ± 0.26
    //   WIPE_BEFORE_ENGINE (1 << 17): own losses to our wipe count 2.5x, not 4x, while our
    //     power-up commander waits in the command zone.
    //                                 -0.12 ± 0.15
    //   BLOCKER_REMOVAL (1 << 19): a creature that kills our power-up commander when it
    //     blocks him counts 1.5x as a removal target and is always worth the card.
    //                                 -0.12 ± 0.21
    //   EOT_DRAW (1 << 20): a draw-only instant waits for the end of the turn before ours
    //     once the land drop is made. -0.44 ± 0.25
    //   DEATHTOUCH_SENTRY (1 << 21): a deathtouch creature stays home when its attack leaves
    //     us no untapped blocker against an opposing 5-power attacker.
    //                                 -1.29 ± 0.30
    //   RICH_NO_CHUMP (1 << 25): with a lifelink creature and 30+ life after the hit, no
    //     block that costs the blocker is made just to save life.
    //                                 -0.20 ± 0.09
    // Lesson: holding removal for a better moment and keeping the engine safe both lose;
    // the bot's tempo is worth more than the ambush, and Thanos dying re-arms his power-up.
    //   Fifth, 2 Dec (from the per-card report, `examples/card_play`), Session 5 list,
    //   10,000 paired games each:
    //   BLINK_NO_CMDR (1): The Mind Stone never blinks the commander.
    //                                 -0.59 ± 0.18 (table -0.37, peer field -0.68)
    //   BLINK_CMDR_LAST (2): it blinks the commander only when nothing else gains.
    //                                 -0.37 ± 0.17
    // Lesson (again): re-arming Thanos's power-up beats a second arrival of Massacre Wurm
    // or Arbiter of Woe; `blink_gain` already weighs it.

    //   Sixth, 3 Dec, both lists, 8,000 paired games:
    //   SAGA_NOW (2): a Saga's later chapters rated by `ability_now` on today's board, less
    //     20% a turn.                 -0.36 ± 0.24
    //   From the per-decision self-review (`bot_regret`, all seats), 16,000 paired games:
    //   CMDR_TARGET (2): removal counts an opposing commander 0.5x, not 0.85x.
    //                                 Session 5 -0.37 ± 0.22, Session 6 -0.09 ± 0.21
    //   MULL_BOTTOM (4): the mulligan bottoms by an opening-hand rule (lands to four, rocks
    //     kept) instead of the discard rule.
    //                                 Session 5 -0.14 ± 0.07, Session 6 +0.12 ± 0.07
    // Lesson: the self-review's apparent gains were a counting error (each alternative was
    // compared with the same one playout batch of the bot's choice); counted once per
    // decision, none was beyond noise.
    // ---- Sixth batch, 3 Dec (per-card report and self-review of both Thanos lists).

    /// A cost that sacrifices a creature (Arbiter of Woe) may take our power-up commander
    /// once its power-up is spent and the lands can pay the re-cast: it counts only
    /// `engine_loss` of its worth (as in combat, `ENGINE_REARM`), so it goes before a
    /// creature worth more than that. Default: never the commander.
    pub const SAC_SPENT_CMDR: Bits = 1;
    /// An activated ability that sacrifices another permanent ("{3}, {T}, Sacrifice an
    /// artifact: create a 3/3 Doombot" - Castle Doom) counts what it sacrifices (as the
    /// sacrifice of the source itself already does). Default: only the effect counts, so a
    /// Doombot was traded for a summoning-sick Doombot and mana rocks were sacrificed for a
    /// 3/3 (other decks' audit, 3 Dec: 409 Arcane Signets in 4,000 games of one deck).
    pub const SAC_OTHER_COST: Bits = 2;
    /// A creature whose "you can't lose the game" (Herald of Eternal Dawn) is all that keeps
    /// its controller in the game (life 0 or less, ten poison, 21 commander damage) neither
    /// attacks nor blocks. Default: it fights like any creature (other decks' audit, 3 Dec:
    /// attacked at -88 life and died to a block, and double-blocked a 10/10; both games lost).
    pub const HERALD_SAFE: Bits = 4;
    /// Copy abilities valued for what they copy: "copy target activated or triggered
    /// ability you control" (Echo, Scientist Supreme) is worth nothing with no ability of
    /// ours resolved this turn, and "becomes a copy of a second target artifact you control"
    /// (Shuri) nothing without two artifacts. Default: valued as a token copy of the best
    /// creature (Echo v8.5 with nothing to copy; other decks' audit, 3 Dec).
    pub const COPY_VALUE: Bits = 8;
    /// A hand ability that exiles the card where it can still be cast ("You may cast this
    /// card for as long as it remains exiled" - Emrakul, the Exigent Doom's land ramp)
    /// costs no card, and early ramp is worth something. Default: charged 30% of the card
    /// as if discarded (Emrakul's ability always rated negative, never used).
    pub const EXILE_KEEP: Bits = 4096;
    /// A protection spell is used only where it stops what is coming (indestructible against
    /// "destroy" or damage, not exile, bounce or -X/-X; not on what already has it) and is
    /// held otherwise, not cast at the end of a turn. Default: any protection spell answers
    /// any targeting (Divine Resilience against exile, on an indestructible creature).
    pub const PROTECT_FIT: Bits = 1 << 17;
    /// Putting lands onto the battlefield counts what each land sets off on our side
    /// (landfall: Tatyova draws, Rampaging Baloths makes a 4/4, Thranduil an Elf), and "up to
    /// two basic land cards" is two lands. Default: a flat 2.5 a land early, one land for
    /// "up to two" (other decks' audit, 3 Dec: Burnished Hart rated negative with Tatyova and
    /// Beorn's Hospitality out, activated 0 times in 20 games; Circuitous Route cast 38%).
    pub const LANDFALL_VALUE: Bits = 1 << 19;
    /// A permanent's "when this dies" ability counts when it is cast, at half its effect (it
    /// has to die first). Default: not at all - no valuation looks at death triggers
    /// (other decks' audit, 3 Dec: Fearsome Goblin Pair, a 1/1 whose death amasses 4, rated
    /// 1.6-2.6 and cast in 48% of games it was seen).
    pub const DIES_VALUE: Bits = 1 << 32;
    /// "When you cast your next instant or sorcery spell this turn, copy that spell" (Teach
    /// by Example) is worth the best instant or sorcery in hand the mana left can still
    /// cast, or nothing. Default: valued as a token copy of the best creature (rated 4-8;
    /// 0 copies in 5 casts; other decks' audit, 3 Dec).
    pub const COPY_SPELL_VALUE: Bits = 1 << 33;
    /// "If a creature you control would deal damage ..., it deals double that damage"
    /// (Gratuitous Violence) is worth what our creatures' power adds. Default: a flat rating
    /// whatever the board (v3.0 in all 24 option rows; other decks' audit, 3 Dec).
    pub const DOUBLE_DAMAGE_VALUE: Bits = 1 << 34;
    /// The turn's land waits while the turn is planned: when the plan's first play is a
    /// permanent with landfall that the mana already pays for, it is cast before the land
    /// (so the land triggers it); otherwise the land goes first as usual. Unlike
    /// `LANDFALL_FIRST` (which casts the landfall card whatever the plan: Drake +1.7, Javi
    /// -1.1, the Thanos list -0.8 / +0.0), it never changes what is played, only the order.
    pub const LANDFALL_PLANNED: Bits = 1 << 35;
    /// An Equipment or Aura that can become a creature until end of turn ("{2}: If this
    /// Equipment isn't a creature, it becomes a 0/0 Construct ..." - Iron Man Armor) is not
    /// animated while it is attached to a creature: becoming a creature unattaches it (CR
    /// 301.5c), so the wearer loses its bonus and the equip cost is paid again; and an
    /// animated Equipment is not equipped that turn (it can't be attached while it is a
    /// creature). ADOPTED (numbers below); before: rated as any one-turn attacker and equipped
    /// for nothing (campaign audit, 4 Dec: Iron Man Armor animated 3.5 times a game, below the
    /// vanilla stand-in in 13 of 16 decks, down to -6).
    pub const ANIMATE_ATTACHED: Bits = 1 << 36;
    /// "Create a token that's a copy of another target nonland permanent you control"
    /// (Extravagant Replication) picks by what the copy adds (`copy_gain`: a copy of our own
    /// legend only replaces it), so a mana rock or a nonlegendary creature beats a legend.
    /// ADOPTED (numbers below); before: the most valuable permanent (campaign audit, 4 Dec: Extravagant Replication
    /// -7.6 +- 2.8 in the Bard the Bowman deck; logs: it copied Koma, Zetalpa and Bard the
    /// Bowman each upkeep and the legend rule took the copy or the original).
    pub const COPY_LEGEND: Bits = 1 << 38;
    /// An activated or loyalty ability with a cost paid as it resolves ("[-2]: You may
    /// sacrifice a creature. If you do, create a 4/4 ..." - the planeswalker ability Way of
    /// the Deathbringer grants) is valued as casting values such a cost: the gain less the
    /// price, and nothing when it wouldn't be paid. Default: valued as if paid for free
    /// (campaign audit, 4 Dec: Way of the Deathbringer -2.5 +- 1.0 in Black Widow's deck;
    /// logs: -2 activated with nothing worth sacrificing, the bot then declined, and the
    /// Jace token's own draw was never used).
    pub const ACT_PAY: Bits = 1 << 39;
    /// A permanent that refills the hand every turn ("At the beginning of your end step, if
    /// you have fewer than ten cards in hand, draw cards equal to the difference" - The Ten
    /// Rings) loses worth when the library can't feed it four more turns: a 60-card deck
    /// draws itself out. Default: rated as any engine (campaign audit, 4 Dec: The Ten Rings
    /// -8.5 +- 1.1 in Bard, King of Dale's deck on both stages; logs: decked at 50 life with
    /// ten cards in hand).
    pub const DRAW_ENGINE_DECK: Bits = 1 << 40;
    // Bit 41 was DRAW_DOUBLE_COUNT (card draw valued at the cards a draw-doubling
    // replacement makes it, for Bard, King of Dale). Retired 6 Dec after the old branch
    // measured it negative (-1.16 / -0.08 on two seeds, old-branch commit 125a9e8). Left
    // unused so old result files that name bit 41 stay readable.

    /// Between the first-strike and the regular combat damage step (CR 510.3, 510.4) the
    /// bot casts a pump or protection trick that changes what the regular step does
    /// (`second_strike_tricks`). Default since the window exists (rules item 3.14, 5 Dec);
    /// the bit plays without it: the seat passes in that window. A seat that drops it
    /// (`policy_ab`, 8,000 paired games, seed 11): JD -0.23 ± 0.06, Spencer -0.03 ± 0.01;
    /// 0.00 for Andrew, both Thanos lists, Javi and John (no trick in that window).
    pub const SECOND_STRIKE_TRICK: Bits = 1 << 42;

    /// Blocking: a creature that can block more than one attacker (CR 509.1a: "can block an
    /// additional creature", "any number of creatures") and already blocks also stops
    /// another attacker's damage when it survives them all (`Blocking::extra_blocks`).
    /// Default since 5 Dec; the bit plays without it (one attacker per blocker). Not
    /// measured: no pool card has such an ability, so `policy_ab` reads 0 today. Measure it
    /// when the first one enters the pool (the test
    /// `no_pool_card_blocks_several_attackers_yet` fails then).
    pub const MULTI_BLOCK: Bits = 1 << 43;

    /// The experiment rules adopted as defaults (each kept with its numbers above). For
    /// these the bit is an off-switch: a seat or `MSH_AI_EXP` with the bit plays without it.
    /// The rules that act in the priority windows (`ai::respond`): the engine asks a seat
    /// only when one of them is on for it. None yet (S5: the pilot thread adds them).
    pub const WINDOW_RULES: Bits = STACK_PROTECT | STACK_REMOVAL_RESPONSE;

    pub const ADOPTED: Bits = HERALD_SAFE
        | ATTACK_NET
        | BLOCK_NET
        | CMDR_ADVENTURE
        | COPY_VALUE
        | SAC_OTHER_COST
        | PROTECT_FIT
        | DIES_VALUE
        | COPY_SPELL_VALUE
        | DOUBLE_DAMAGE_VALUE
        | LANDFALL_VALUE
        | LANDFALL_PLANNED
        | EXILE_KEEP
        | ANIMATE_ATTACHED
        | COPY_LEGEND
        | SECOND_STRIKE_TRICK
        | MULTI_BLOCK
        | CMDR_LETHAL
        | RACE_HOLD
        | ACT_PAY
        | DRAW_ENGINE_DECK
        | MAY_DRAW_X
        | WHEEL_HAND
        | COPY_NEXT_CAST
        | HELP_TARGET_FITS
        | DESTROY_NEEDS_VICTIM
        | SPOKEN_FOR
        | FREE_HELD
        | WIN_REFIT
        | CMDR_BLOCK
        | COPY_AURA_HOST
        | CHUMP_OPEN
        | PW_KEEP
        | ETB_PAYABLE
        | SAC_HOLD
        | LETHAL_KW
        | CREATURES_FIRST
        | LEARNED
        | REMOVAL_LAST
        | COUNTER_LETHAL
        | TAPPED_LAND_TIMING
        | NO_POWERUP_DRAW;
    // TAPPED_LAND_TIMING adopted at SIM_VERSION 91 (24 Dec; the owner's own rule of thumb), one
    // seat: Thanos 75 +1.64 +- 0.16 at the realistic and +0.80 +- 0.16 at the stress table (8 of
    // 8 pre-stated seeds each, 160011-160018), reviewer +1.57 and +0.48; league decks in research/FINDINGS.md.
    // LEARNED adopted at SIM_VERSION 87 (24 Dec; research/ai/learned-pilot.md), one seat: Thanos 75
    // +2.33 +- 0.26 at the realistic and +2.38 +- 0.41 at the stress table, mean of the eight
    // league decks +1.68 +- 0.21, 20 practice decks with commanders it never trained on +3.02 +-
    // 0.11 (8 of 8 seeds each, 150211-150218); Will -0.4 +- 0.15 (reviewer). Every seat, a seat that stops:
    // -2.25, -2.16, -1.99, -3.34 (150221-150224). Speed: a few percent.
    // REMOVAL_LAST adopted at SIM_VERSION 82 (24 Dec; pilot), measured on top of
    // CREATURES_FIRST, one seat: mean of nine decks +0.32 +- 0.03 (8 of 8 pre-stated seeds,
    // 110121-110128): Thanos 75 +0.91 +- 0.19 at the realistic table, +0.20 +- 0.21 at the
    // stress table, Andrew +0.72, Javi +0.39, Spencer +0.31, Drake -0.13 +- 0.11. Its parts
    // alone: last +0.13, the leader +0.17. Every seat: a seat that stops -0.23 +- 0.09.
    // COUNTER_LETHAL adopted with it: a correctness fix (rulings thread: Sound the Trumpets let
    // an Exsanguinate for exactly lethal resolve); it comes up in about 1 game in 5,000.
    // CREATURES_FIRST adopted at SIM_VERSION 78 (24 Dec; look-ahead training thread, first
    // seen by the play guide thread), and with it NO_POWERUP_DRAW: a power-up commander's deck
    // no longer draws first through round 6. One seat, both changes: Thanos 75 +3.79 +- 0.17
    // at the realistic table (8 of 8 seeds, 150002-150009) and +0.88 +- 0.37 at the stress
    // table; mean of the eight league decks at league tables +1.77 +- 0.13 (8 of 8,
    // 150041-150048; Andrew +4.5, John +3.9, Spencer -0.9); 60 built decks +0.64 +- 0.27;
    // every seat, a league seat that stops -1.68 +- 0.15 (4 seeds). A bonus of 2, 5 or 10 and
    // stopping after round 6 or 10 screened no better (seed 150031).
    // FLICKER_KEEP (bit 75, 15 Dec; pilot) NOT adopted: Thanos 75 -0.012 +- 0.004 over 16
    // fresh seeds (reviewer CI wholly below 0, pre-registered rule): keeping the Mind
    // Stone's target sacrificed something worth more on the board. Off by default.
    // LETHAL_KW adopted at SIM_VERSION 37 (15 Dec; pilot): the lethal predictors count a
    // deathtouch trampler's 1 per blocker and both hits of double strike. A correctness fix
    // (trample thread, PR 177); flat on 8 decks, Thanos 75 +0.018 +- 0.017 (8 fresh seeds).
    // SAC_HOLD adopted at SIM_VERSION 35 (15 Dec; pilot): a sacrifice counts the cards the
    // permanent holds exiled until it leaves. A correctness fix from a real game (Brom's
    // Play tab); flat on 8 decks, Thanos 75 +0.036 +- 0.015 (8 fresh seeds).
    // ETB_PAYABLE adopted at SIM_VERSION 36 (15 Dec; Brom's Play tab): a blink counts a paid
    // enters ability only when payable now. Thanos 75 one seat +0.108 +- 0.029, others 0.
    // PW_KEEP adopted at SIM_VERSION 30 (13 Dec; pilot, PR 147): no minus ability that kills
    // our own non-token planeswalker unless it's worth the planeswalker; +0.87 author /
    // +0.90 +- 0.02 reviewer on fresh seeds, mostly in Drake's and JD's decks.
    // CHUMP_OPEN adopted at SIM_VERSION 28 (12 Dec; pilot, PR 134): a chump-only block
    // doesn't halve the race, +0.080 +- 0.012 on 8 fresh seeds (reviewer confirmed).
    // CMDR_BLOCK and COPY_AURA_HOST adopted at SIM_VERSION 26 (12 Dec; pilot, PR 127, seeds
    // 96001-96008): COPY_AURA_HOST +0.41 (author, 96001-96008) / +0.45 (reviewer,
    // 97001-97008) one seat over Drake and John, the decks with Secret Invasion; CMDR_BLOCK a
    // correctness fix, about +0.016.
    // WIN_REFIT adopted at SIM_VERSION 25 (12 Dec): table weights read win_score refitted at
    // SIM 22; one seat, panel mean +0.256 +- 0.017 over 8 fresh seeds 81001-81008 (Thanos 75
    // +0.97), every seat a seat that stops -0.12 (FINDINGS 12 Dec; PR 116 comment).
    // FREE_HELD adopted at SIM_VERSION 20 (10 Dec): Thanos S5 +0.11 +- 0.07 and S6 +0.22 +- 0.05
    // over eight seeds each (one seat, 12,000 games), other decks flat (FINDINGS).
    // ACT_PAY .. COPY_NEXT_CAST adopted at SIM_VERSION 15 (6 Dec): card-level re-measure on
    // the old branch's decks, +1.0 to +2.4 a card; Thomas's deck +0.27 +- 0.11 (FINDINGS).

    // Other decks' audit, 4 Dec - adopted (in `ADOPTED`; numbers in research/data/results.tsv,
    // 8,000 paired games, one seat on two seeds / every seat with one seat reverting):
    //   HERALD_SAFE Thomas +0.67/+0.65 (-0.60); COPY_VALUE JD +0.71/+0.58, Andrew +0.16/+0.29;
    //   SAC_OTHER_COST JD +1.21/+1.19, others 0 to +0.3; PROTECT_FIT JD +0.67/+0.26, Spencer
    //   +0.14/+0.04; DIES_VALUE Will +0.30/+0.37 (-0.54), others 0; COPY_SPELL_VALUE Andrew
    //   +0.11/+0.03; DOUBLE_DAMAGE_VALUE Andrew +0.21/+0.19; LANDFALL_VALUE Drake +0.25/+0.40,
    //   Thranduil deck +0.07/+0.09; LANDFALL_PLANNED Drake +0.76/+0.82, Thanos S5 +0.32/+0.06,
    //   S6 +0.01/+0.12; EXILE_KEEP Thomas +0.34/+0.52, John +0.07/+0.02.
    //   Campaign audit, 4 Dec: ANIMATE_ATTACHED measured on Iron Man Armor's value (in no
    //   deck; 2,000 games, every seat with / without, seeds 11 / 12): Storm +2.00/+3.85,
    //   Kwia +0.65/+0.55, Bilbo +2.30/+2.55, Will +0.55/+0.65, Bard the Bowman +1.75/+0.65,
    //   Thomas +0.20/+0.40. COPY_LEGEND (8,000 paired games): Bard the Bowman +4.08/+3.85
    //   (-4.14 every seat), Bilbo +1.14, Thor +3.38 (one seed each).
    // Retired (code removed):
    //   EDICT_COUNT (32): an edict counted every creature each player loses (Liliana's -4
    //                     counting both). Will -0.24/-0.14 (+0.16 to drop it): the -4 is worth
    //                     firing even at the cost of Smaug.
    //   LANDFALL_FIRST (2048): a castable landfall permanent before the land, whatever the
    //                     plan. Drake +1.70/+1.75 but the Thranduil deck -1.14/-0.72, Thanos S5
    //                     +0.02/-0.77: it changed what was played. LANDFALL_PLANNED (order only)
    //                     replaced it.
    //   SAGA_DRAW_LATE (32768): the draw-first bonus counts a Saga's draw only on chapter I. 0
    //                     in every deck but JD (-0.10/-0.02).
    //   BLINK_ATTACKER (1 << 37): a blink never picks one of our attacking creatures (The
    //                     Mighty Thor, Jane Foster blinked an attacking Archive Arbiter for
    //                     4 life). Thor peer deck -0.17/-0.57 (+0.39 to drop it): the second
    //                     arrival is worth more than the lost damage more often than not.

    // ---- Not behaviours.

    /// Not a behaviour: a seat with this bit plays the standard rules even when `MSH_AI_EXP`
    /// turns experimental ones on for everyone else.
    pub const STANDARD: Bits = 1 << 31;
    /// Not a behaviour of its own: this seat rates cards as before the valuation audit of
    /// 2026-12-01 (the eleven `MSH_...` rating switches off for it), so the audit's ratings
    /// can be judged one seat against the rest like any rule.
    pub const OLD_RATINGS: Bits = 1 << 29;

    // ---- Off-switches of the default rules.

    /// Turns OFF the middle-rounds hold (on by default): in rounds 5-10 an attack with one
    /// to three tapping attackers that can't kill a player is not made (vigilance and
    /// must-attack creatures still go). Found by the bot self-review at 40 life (675 attacks:
    /// staying home +1.3 +/- 0.3 points on average, +2.0 to +3.4 in rounds 5-10 and with one
    /// to three attackers; worse with four or more and from round 11). Measured as a rule
    /// (`policy_ab`, the seat changed, 12,000 paired games): Thanos list +1.98 +/- 0.35, Will
    /// +1.50 +/- 0.25, Drake +1.32 +/- 0.16, JD +1.27 +/- 0.29, Andrew +1.04 +/- 0.14. Rounds
    /// 4-10 and up to five attackers measure the same; rounds 3-14 or 5-12 and up to two
    /// attackers measure worse (`MSH_HOLD_MID=from,to,most`).
    /// With every seat holding, a seat that stopped GAINED (Thanos +1.81, Will +1.00): when
    /// nobody swings back, a small attack is free. So an attack nothing of the defender's
    /// can block still goes (`MSH_HOLD_FREE`). With that, and every seat holding, a seat
    /// that stops no longer gains (10,000 paired games: Thanos -0.38 +/- 0.34, Will -0.09,
    /// Drake -0.61 +/- 0.15, JD +0.11 +/- 0.27): the rule is stable.
    pub const NO_HOLD_MID: Bits = 64;
    /// The keep rule until 2026-11-30: a two-land hand is kept with a mana rock, a
    /// landcycler or any castable 1-3 drop. The default now keeps a two-lander only with a
    /// mana rock (mana value 3 or less) AND another spell of mana value 2 or less the lands
    /// can cast. Measured, the stricter keep on one seat (10,000 paired games; Session 5 on
    /// three sets of games): Session 5 +0.67 / +0.46 / +0.48, Session 6 +0.27, Will +0.13,
    /// Drake +0.27, JD +0.09, field T'Challa +0.86, Storm +0.58, Elenda +0.63 (each ± 0.1 to
    /// 0.2): positive on all eight. With every seat strict, a seat going back: Session 5
    /// -0.28 ± 0.22, Will -0.17 ± 0.13, JD +0.05 ± 0.17.
    pub const MULL_OLD: Bits = 512;
    /// Turns OFF the power-up wait (on by default since 2026-11-29): up to round 8, and
    /// while the hand holds another spell, a commander WITH a power-up (Thanos) is only cast
    /// with its power-up the same turn or when another play also fits the mana.
    /// For every commander (COMMANDER_LATE) it measured +1.30 +/- 0.37 for the Thanos list
    /// but -1.33 +/- 0.26 for Will's Smaug and -0.57 +/- 0.17 for Drake's Tatyova (8,000
    /// paired games): a commander that is its deck's engine wants to be out early. For
    /// power-up commanders only: Session 5 list +1.30 +/- 0.37, Session 6 +0.54 +/- 0.37,
    /// the field's Thanos deck +1.75 +/- 0.51, no change to any deck without a power-up;
    /// with the wipe weight at 3 as well +2.51 +/- 0.41 and +1.73 +/- 0.40, and with every
    /// seat playing both, a Thanos seat that goes back loses 3.12 +/- 0.41 / 2.15 +/- 0.40.
    pub const NO_POWERUP_WAIT: Bits = 1 << 27;
    /// Turns OFF "a power-up commander's deck draws first" (ADOPTED at SIM 78 with
    /// `CREATURES_FIRST`: the bit now brings that rule back; the rule was the default from
    /// 2026-11-30): through round 6, a deck whose commander has a power-up rates its
    /// card-drawing plays first (as DRAW_FIRST does for every deck). The commander is
    /// waiting for its power-up mana anyway, so digging costs it nothing. DRAW_FIRST for
    /// every deck measured Session 5 +1.85 ± 0.33 / +1.08 ± 0.36, Session 6 +0.78 / +0.83,
    /// the field's Thanos deck +0.71 ± 0.31, but King T'Challa -1.38 ± 0.44, Andrew -0.15,
    /// Spencer -0.06 (decks that want their commander out early); with every seat drawing
    /// first, a Thanos seat that stops loses 2.01 ± 0.37 / 1.68 ± 0.33.
    pub const NO_POWERUP_DRAW: Bits = 1024;
    /// Turns OFF three defaults adopted 2026-11-30 for a deck whose commander has a
    /// power-up: the spent commander trades freely (ENGINE_REARM), the power-up is saved for
    /// a real effect (SAVE_POWERUP), and the middle-rounds hold lets a lifelink attacker of
    /// power 3+ swing (LIFELINK_SWING, which stays a flag for every other deck: it measured
    /// -0.28 ± 0.14 for King T'Challa and -0.33 ± 0.14 for JD, +0.33 for Elenda, zero
    /// elsewhere). One seat, 10,000 paired games: re-arm Session 5 +0.50 ± 0.21 / +0.47,
    /// Session 6 +0.19, the field's Thanos +1.78 ± 0.20; lifelink swing +0.60 / +0.62,
    /// +0.57, +1.14; save power-up +0.40 / +0.41, +0.48, +0.13; all three +1.15 ± 0.34,
    /// +1.27 ± 0.34, +2.30 ± 0.32. Every seat playing them, a Thanos seat going back:
    /// -1.43 ± 0.34 and -1.51 ± 0.34. (The cautious opposites lost: keeping the commander
    /// home from double blocks -2.00 ± 0.26, a deathtouch sentry -1.29 ± 0.30.)
    pub const NO_POWERUP_STYLE: Bits = 1 << 28;

    // ---- Measured, kept as tools and baselines. Tunable numbers are read once from the
    // environment (`tune`), so a sweep needs no rebuild.

    /// A wide attack accepts its losses: the whole group, with the attackers that die to
    /// blocks, is a plan too when its total is worth it - in a multiplayer game as well as
    /// heads-up. Without it a single blocker that kills safely (a deathtouch creature, a
    /// big body) vetoes a whole board of small attackers: the blocker moves to the next
    /// attacker each time one is dropped, and after four rounds no plan is left.
    /// Measured (`policy_ab`, 20,000 paired games, the seat changed): Drake's token deck
    /// -0.16 +/- 0.07, Javi's elves -0.13 +/- 0.07, the Thanos deck -0.21 +/- 0.08. In a
    /// four-player game the caution wins more: the creatures lost are also the defence
    /// against the other two players. Off; `MSH_AI_EXP=16` makes every seat swing wide, to
    /// test a card's value against opponents who attack through blockers.
    pub const WIDE_SWING: Bits = 16;
    /// Board wipes (and Thanos's odd/even) are cast at a smaller advantage: our own losses
    /// to our mass effect count 3x their worth instead of 4x (`OWN_MASS_LOSS`), measured
    /// worse (as was 2x, the default until 2026-11-29).
    pub const WIPE_SOONER: Bits = 1 << 22;
    /// Board wipes wait for a bigger advantage: our own losses count 5.5x (or
    /// `MSH_WIPE_LATER`). Measured (12,000 paired games): Session 5 +0.31 ± 0.20 (table
    /// -0.39, peer field +0.61), Session 6 +0.12 ± 0.20, Andrew +0.17 ± 0.06, mean +0.08.
    pub const WIPE_LATER: Bits = 1 << 23;
    /// In rounds 1 to `MSH_DRAW_ROUND` (default 6) a spell or permanent that draws its
    /// controller cards comes before every other spell of the turn (as `RAMP_FIRST` did
    /// for ramp): cards beat board early in a four-player game. Measured (12,000 paired
    /// games): Session 5 +1.85 ± 0.33, Session 6 +0.78 ± 0.30, Drake +0.30 ± 0.11, Andrew
    /// -0.15, field T'Challa -1.38 ± 0.44: on by default for power-up commanders only
    /// (`NO_POWERUP_DRAW`). `MSH_DRAW_ROUND` (read once per process) moves the last round.
    pub const DRAW_FIRST: Bits = 65536;

    // ---- Fourth batch (2026-11-30): rules conditioned on what the deck or the card is.
    // From six logged games of the Session 5 Thanos list against Drake, Will and JD (seeds
    // 1-6): Thanos died in combat seven times - six of them as an attacker (three to double
    // blocks, once as a 10/10 with five counters for a 3.4-point attack) - and was cast
    // seventeen times, five in one game; every re-cast re-armed his once-only power-up at
    // the reduced cost (fifteen power-ups in all). Three of these rules are defaults for a
    // power-up commander's deck now; the others stay as flags.

    /// (Protecting the engine.) Our own commander with a power-up it has NOT used yet
    /// (Thanos before his odd/even) counts `MSH_ENGINE_PRECIOUS` (default 2.5) times its
    /// worth when combat would kill it: as an attacker in the block prediction
    /// (`group_value`) and as a blocker (`Blocking::term`). The default counts it like
    /// any creature, so a trade against two blockers of the same worth is taken.
    /// Measured (Session 5 list, 8,000 paired games): +0.06 ± 0.08, flat.
    pub const ENGINE_PRECIOUS: Bits = 128;
    /// (The opposite, for the other state.) Our own power-up commander whose power-up is
    /// USED counts only `MSH_ENGINE_REARM` (default 0.4) of its worth when combat would
    /// kill it, while our lands pay for the re-cast with the power-up at its reduced cost
    /// (the power-up's full cost plus the commander tax): dying re-arms the once-only
    /// power-up, so the spent commander trades freely. On by default for a power-up
    /// commander's deck (see `NO_POWERUP_STYLE` for the numbers).
    pub const ENGINE_REARM: Bits = 256;
    /// A commander's once-only power-up is saved for a real effect: neither the cast with
    /// the power-up nor the activation is an option while the power-up is worth less than
    /// `MSH_POWERUP_MIN` (default 8) card points now. The default pays Thanos's six mana
    /// for the two +1/+1 counters alone when nothing better fits the mana, and the
    /// odd/even is gone until he is re-cast or blinked. On by default for a power-up
    /// commander's deck (see `NO_POWERUP_STYLE` for the numbers).
    pub const SAVE_POWERUP: Bits = 16384;
    /// The middle-rounds attack hold (`NO_HOLD_MID`) doesn't hold an attack that has a
    /// lifelink attacker of power `MSH_LIFELINK_POWER` (default 3) or more: its chip is a
    /// swing of twice its power, not "only a chip". On by default for a power-up
    /// commander's deck; for other decks it measured flat to negative (see `NO_POWERUP_STYLE`).
    pub const LIFELINK_SWING: Bits = 8192;
    /// A power-up commander's deck casts its mana rocks and mana creatures before its card
    /// draw up to round `MSH_ROCK_ROUND` (default 5): the rock brings the turn of the
    /// commander with his power-up forward, the cards don't. (The default rates the draw
    /// first: three mana for two cards in round 3 with Arcane Signet left in hand. For
    /// every deck and ahead of every spell, the retired RAMP_FIRST was flat.)
    /// Measured: Session 5 list +0.26 ± 0.24 (8,000 paired games); +0.15 ± 0.21, Session 6
    /// +0.24 ± 0.22, the field's Thanos +0.34 ± 0.24 (10,000): small and positive on all,
    /// not adopted. Again (1 Dec, audited simulator, 12,000 each): +0.27 ± 0.20, +0.09 ±
    /// 0.21, the field's Thanos -0.10 ± 0.22: not adopted.
    pub const POWERUP_ROCK_FIRST: Bits = 1 << 24;
    /// A commander that is an engine - a repeating trigger ("whenever", "at the beginning
    /// of") that draws its controller cards or makes mana: Tatyova, Smaug - is cast as
    /// soon as the mana pays for it, ahead of a higher-rated play, up to round
    /// `MSH_ENGINE_EARLY_ROUND` (default 6). The opposite of the power-up wait, and unlike
    /// the retired COMMANDER_FIRST (-3.97) only for commanders that are engines.
    /// Measured (1 Dec, 12,000 paired games, Drake's Tatyova): +0.20 ± 0.10 (table +0.57,
    /// field +0.04). Only the table's deck can use it; not adopted (it would only make an
    /// opponent of the owner stronger in the simulator than the default bot plays it).
    pub const ENGINE_EARLY: Bits = 1 << 18;

    // ---- Phase 2 (2026-12-01): deck-specific candidates from the bot play audit and the
    // valuation scan (`research/audit/`). Bits reused from retired rules (see above).

    /// An X spell that draws (Finale of Revelation): the draw-first bonus (`DRAW_FIRST`,
    /// the power-up deck's default) goes only to its largest affordable X, so it is not
    /// taken at X = 1 on turn 4 because +50 lifts every X alike; and an X the mana can't
    /// pay at "all the spare mana" (a filter land such as Surveillance Room spends two
    /// sources for one coloured mana) is offered one smaller, down to the next size, not
    /// dropped (5 mana offered only X = 1).
    /// Measured (1 Dec, 12,000, a Session 6 copy with Finale): +0.03 ± 0.12. Not adopted.
    pub const FINALE_X: Bits = 1 << 30;
    /// "Look at the top N ... reveal a [kind] card from among them and put it into your
    /// hand" / "mill N, put a [kind] card from among them" / "exile the top X cards ... you
    /// may play them this turn" (Jessica Jones) / "look at the top six ... put a creature
    /// card ... onto the battlefield" (Loot, Exuberant Explorer) / "exile target instant or
    /// sorcery card from your graveyard. You may play it" (Thor, God of Thunder): rated by
    /// the chance a qualifying card is there (1 - (1 - share)^N from the library's share
    /// of such cards; for the graveyard, whether one is there) times a drawn card's worth
    /// (`draw_value`; onto the battlefield, the qualifying cards' average worth), not the
    /// flat 1.0 (2.5 for Loot). (Riddles in the Dark's piles already scale with N.)
    /// Measured (1 Dec, 12,000): Session 5 -0.16 ± 0.21, Session 6 -0.50 ± 0.21, the
    /// field's Thanos +0.37 ± 0.17. Not adopted.
    pub const DIG_DEPTH: Bits = 1 << 26;
    /// Amounts "equal to the sacrificed creature's power / toughness" (Tom, Bert, and
    /// William; Ayli, Eternal Pilgrim; Bolg of the North): valued with the power of the
    /// creature the sacrifice would actually take (`Game::sac_fodder`), not the reader's
    /// typical amount; nothing to sacrifice or power 0: worth nothing.
    /// Measured (1 Dec, 12,000, a deck copy with the three): -0.16 ± 0.13. Not adopted.
    pub const SAC_POWER: Bits = 1 << 25;
    /// A spell with kicker or overload is offered unkicked / un-overloaded too, next to
    /// the kicked one (`cast_opts` kicks whenever the mana is there): planned as twins, so
    /// the cheaper cast wins when the mana is better spent on another spell.
    /// Measured (1 Dec, 12,000, a deck copy with kicker and overload cards): -0.31 ± 0.17.
    /// Not adopted.
    pub const KICK_CHOICE: Bits = 1 << 21;
    /// A power-up (Thanos's odd/even) that destroys an opposing creature able to block one
    /// of our creatures that can attack now is done before combat: the cast from hand
    /// with the power-up no longer waits for after combat like other creature spells,
    /// and either it or the activation is done first of the turn's plan.
    /// Measured (1 Dec, 12,000): Session 5 -0.01 ± 0.13, Session 6 +0.09 ± 0.12, the
    /// field's Thanos +0.24 ± 0.15. Not adopted (no gain on the owner's lists).
    pub const POWERUP_PRECOMBAT: Bits = 1 << 20;

    // ---- Pilot proposals from `research/ai/forge-ai-comparison.md` (5 Dec).

    /// P2. The lethal search of the attack planner also finds a kill by commander damage
    /// (CR 903.10a: 21 or more combat damage from the same commander over the game): a
    /// commander of ours whose damage gets past a block by everything that could block it
    /// (unblockable by what they have, or trample over all of their toughness), and with
    /// what it has already dealt that player reaches 21, attacks that player like any
    /// lethal swing, and the middle-rounds hold lets it go. Default: attacks look for a
    /// kill against life only (blocks already count lethal commander damage).
    /// Measured before the double-block fix of the same day (the rule then let only the
    /// toughest blocker soak a trampler, so it announced some kills a double block stops;
    /// the re-run on the fixed rule is owed before adoption): 5 Dec, `policy_ab`,
    /// 12,000 paired games a deck, seven decks; rows in
    /// research/data/results.tsv, raw output in research/data/pilot_ab/): one seat, mean
    /// +0.02 ± 0.01 (Session 5 +0.03, Session 6 +0.01, Will +0.08 ± 0.03, Spencer +0.02,
    /// Drake -0.01, JD and Andrew 0); fresh seed +0.03 ± 0.01 (+0.05, +0.03, Will +0.07);
    /// every seat playing it, a seat that stops -0.02 ± 0.01 (Will -0.08), never ahead by
    /// more than +0.01. It fires in 15 of 1,000 games of the Session 5 Thanos list (kills
    /// by commander damage 34 -> 37 per 1,000), 14 of Will's Smaug (16 -> 22), 3 of Drake's.
    /// Speed: +0.2% instructions a game (callgrind, `sim_bench` 400 games; the wall-clock
    /// runs differed by 5% among themselves and can't show a 2% gate).
    /// Re-run on the fixed rule (same recipe, raw output research/data/pilot_ab/
    /// CMDR_LETHAL_FIX_*): one seat +0.018 ± 0.006 (Will +0.07, Session 5 +0.03, Spencer
    /// +0.03, Session 6 +0.01, Drake -0.01, JD and Andrew 0); fresh seed +0.028 ± 0.007;
    /// every seat, a seat that stops -0.020 ± 0.006. Clears the near-free bar of the report:
    /// adopted with SIM_VERSION 14 (in `ADOPTED`; the bit turns it off).
    pub const CMDR_LETHAL: Bits = 1 << 48;

    /// P5. The damage that may come at us before our next turn (`danger_before_turn`: it
    /// prices life in blocks and removal) counts each opponent's power by how likely that
    /// opponent is to pick us: its attack weight for us (`weight` plus `alarm`, what its
    /// own attack planner uses) as a share of its weights for all its opponents, scaled so
    /// that an even table gives today's four fifths, at most all of it. Default: four
    /// fifths of every such opponent's power, whoever they would rather attack.
    /// Measured (5 Dec, `policy_ab`, 12,000 paired games a deck, seven decks, commit
    /// 3f896a1; rows in research/data/results.tsv): one seat, mean +0.02 ± 0.02 (Session
    /// 5 +0.14 ± 0.06, Will +0.05 ± 0.02, Session 6 0.00, Spencer +0.01, JD -0.02, Andrew
    /// -0.03, Drake -0.04 ± 0.04); every seat, a seat that stops -0.01 ± 0.01 (Session 5
    /// -0.11, Will -0.04, JD +0.05, Drake +0.04); fresh seed, three decks before the run
    /// was cut short: Session 5 +0.02 ± 0.06, Session 6 0.00, Drake +0.03. Not shown: the
    /// pooled gain is one standard error from zero and Session 5 did not repeat. Off.
    pub const DANGER_WEIGHTED: Bits = 1 << 49;

    /// P1. The attack hold asks about the race instead of the round: in any round, a small
    /// attack (one to `MSH_RACE_MOST`, default 3, tapping attackers) that can't kill and can
    /// be blocked is not made when the share of our life it exposes (the extra crack-back
    /// with those creatures tapped, less what our lifelink attackers gain) is more than
    /// `MSH_RACE_K` (default 0.2) times the share of the defenders' life it takes. Replaces
    /// the rounds 5-10 window of the middle-rounds hold and its lifelink exception (the
    /// life gained counts in our side of the race). `NO_HOLD_MID` still turns all holding off.
    /// Measured (5 Dec, `policy_ab`, 12,000 paired games a deck, commit 6953240; rows in
    /// research/data/results.tsv, raw output in research/data/pilot_ab/), against today's
    /// default hold: one seat, mean of seven decks +0.39 ± 0.06 (Session 5 +1.24 ± 0.23,
    /// Session 6 +1.02 ± 0.22, JD +0.24, Drake +0.18 ± 0.10, Andrew +0.13, Will +0.01,
    /// Spencer -0.08 ± 0.07); fresh seed +0.35 ± 0.06 (+1.35, +0.75, JD -0.05, Drake +0.17,
    /// Andrew +0.15, Will +0.08, Spencer 0.00); every seat playing it, a seat that goes back
    /// to today's hold -0.25 ± 0.06 (Session 5 -0.84, Session 6 -1.00, Drake -0.30, JD
    /// +0.02, Andrew +0.04, Spencer +0.13 ± 0.07, Will +0.21 ± 0.13). Against no hold at all
    /// (`NO_HOLD_MID` on the same games): Session 5 no hold -0.69, race hold +1.24; Drake
    /// -0.46 and +0.18; Will -0.19 and +0.01. Tuning on Session 5 (3,000 games): `MSH_RACE_K` 1 -0.3, 0.5 +0.7,
    /// 0.2 +1.5, 0.1 +1.6, 0 +1.6; without the limit of three attackers +1.3. So the
    /// defender's side of the race adds little: what counts is that tapping exposes us at all.
    /// Speed: with every seat playing it games last 1.8% more rounds (17.02 -> 17.32) and
    /// cost 4.5% more instructions (callgrind, `sim_bench` 400 games): over the report's
    /// 2% gate. Clears the win-rate bar. Adopted with SIM_VERSION 14, slowdown accepted
    /// (the gate guards the 2,000 games a minute floor; we run about three times that per
    /// core); the new per-game cost is the next speed-gate baseline. The bit turns it off.
    pub const RACE_HOLD: Bits = 1 << 50;

    /// P3. Who is likeliest to win (`weight`: who gets attacked, targeted and countered) is
    /// read from the predictor refitted on SIM_VERSION 12 games (`win_score_v2`: ten terms,
    /// separate coefficients to round 6 and after) instead of the five-term fit made before
    /// the rules audits. Default: the old fit.
    /// Fitted on 30,000 games of the seven decks (`examples/win_fit.rs` writes the
    /// positions, `research/tools/win_fit.py` fits them): on held-out games the leader it
    /// names goes on to win 37.7% of the time against 34.5% for the old fit (log loss
    /// 1.278 against 1.430).
    /// Measured (5 Dec, `policy_ab`, 12,000 paired games a deck, seven decks, SIM_VERSION
    /// 12 code; rows in research/data/results.tsv, raw output in research/data/pilot_ab/):
    /// one seat, mean +0.25 ± 0.08 (Session 5 +0.61 ± 0.32, Session 6 +0.71 ± 0.31, JD
    /// +0.52 ± 0.20, Drake +0.06, Andrew +0.02, Will -0.04, Spencer -0.12 ± 0.08); fresh
    /// seed +0.16 ± 0.08 (Session 5 +0.57, Session 6 +0.68, JD +0.15, Spencer +0.12, Drake
    /// -0.05, Andrew -0.08, Will -0.28 ± 0.16); every seat playing it, a seat that goes
    /// back -0.04 ± 0.08 (Session 5 -0.37, Drake -0.22, JD -0.17, Session 6 -0.03, Spencer
    /// +0.10, Andrew +0.15, Will +0.25 ± 0.16). Not shown: under the +0.3 bar on both
    /// seeds, and a table that all plays it gives a seat nothing for staying with it. Both
    /// Thanos lists gain about +0.6 as the one seat on both seeds, each two standard
    /// errors from zero. Off.
    pub const WIN_SCORE_V2: Bits = 1 << 51;

    /// A deck plays with its own settings (`deck_profile`: rules of this module flipped
    /// for the seat of that deck, each on that deck's own measurements). Default: every
    /// deck is played by the same rules. Kept off at SIM_VERSION 14: with `RACE_HOLD`
    /// adopted, the only entry (Thanos, `WIN_SCORE_V2`) is worth about nothing (review of
    /// the adoption, six runs: dropping it costs 0.07 ± 0.14); the two rules overlap. An
    /// entry is measured with the adopted rules on (see `deck_profile`).
    pub const DECK_PROFILE: Bits = 1 << 53;

    /// A protection spell answers removal only when it can target what is threatened (its
    /// target is that kind of permanent, and not only an opponent's): Take Up the Shield
    /// ("target creature") is not cast to save an artifact. Default: any protection spell
    /// in hand answers, whatever it can target; when nothing of ours fits, its target is
    /// then an opponent's creature (with announced targets, CR 601.2c) or nothing (design
    /// 3.5, item 2). Adopted at SIM 16 (`ADOPTED`: the bit now turns it off).
    pub const HELP_TARGET_FITS: Bits = 1 << 54;

    /// A "destroy target ..." spell from hand is not cast when no candidate is one the bot
    /// would pick (`choose_victims`: an opponent's, and not indestructible). Default: cast
    /// when its value says so; with every opposing candidate indestructible (Captain Marvel,
    /// Earth's Protector; The Sentry; indestructible tokens) the spell then does nothing, and
    /// with announced targets it must take one of them anyway (CR 601.2c; design 3.5).
    /// Adopted at SIM 16.
    pub const DESTROY_NEEDS_VICTIM: Bits = 1 << 55;

    /// With targets announced (CR 603.3d), a harmful target that destroys, exiles or
    /// bounces avoids what an ability of the same player already on the stack has announced
    /// as its target (a "spoken for" set, design 3.5 item 1): two such triggers put on the
    /// stack together don't both aim at one creature, which leaves the second with nothing
    /// to do. When every candidate is spoken for, it picks among them as usual. Default:
    /// each chooses on its own (before announcing, the second chose after the first had
    /// resolved). Adopted at SIM 16. Also a graveyard card a trigger exiles to play
    /// (Thor, God of Thunder's ETB): several Thors entering at once target different cards
    /// while there are enough (`Game::impulse`; with the next SIM bump).
    pub const SPOKEN_FOR: Bits = 1 << 56;

    // Ported from the old default branch (claude/optimistic-einstein-bj2n3p, 6 Dec), where
    // they were measured on its engine; re-measured on SIM_VERSION 15 and adopted with
    // ACT_PAY and DRAW_ENGINE_DECK (research/FINDINGS.md, 6 Dec): the bits play the old way.

    /// "You may draw X cards ... If you do, discard two cards" (Uncover the Moon-Letters, X
    /// the mana spent on the spell just cast) is taken at the X it really is: three or more
    /// cards, or two when the hand holds two lands to throw away; never one for two.
    /// Default: judged at a typical X of three, so always taken (old branch 303893c: one
    /// card drawn and River's Rebuke and Swords to Plowshares discarded).
    pub const MAY_DRAW_X: Bits = 1 << 57;
    /// "You may discard your hand. Draw X cards, where X is the number of cards discarded
    /// this way" (Balin, Loremaster) is taken when at most half the hand is spells the lands
    /// can cast by next turn, and never into a library it would empty; the damage an
    /// enduring story adds is no reason on its own. Default: whenever the hand has two cards
    /// (old branch 94a3af9, 560b7ad: a kept hand of five wheeled away on turn 5).
    pub const WHEEL_HAND: Bits = 1 << 58;
    /// `COPY_SPELL_VALUE` for the other wording of the same effect: "When you next cast an
    /// instant or sorcery spell this turn, copy that spell" (the planeswalker ability Way of
    /// the Cryomancer grants; a loyalty cost, so all the mana is left for the spell).
    /// Default: valued as a token copy of the best creature (old branch 92e650e).
    pub const COPY_NEXT_CAST: Bits = 1 << 59;

    // S5 window rules (design 4.3): uses of the new priority windows, in `respond`; each is
    // in `WINDOW_RULES` so the engine asks a seat that plays one.

    /// Protection (and regeneration or a sacrifice for value, whatever `protect_from` would
    /// do) is used in response, while the removal that aims at our permanent is on the stack
    /// (CR 117.3), instead of inside the removal's resolution. The caster and the other
    /// players then get priority after it. Default: inside the resolution, where nobody can
    /// answer it.
    pub const STACK_PROTECT: Bits = 1 << 60;

    /// Instant removal in response to an opponent's spell or ability that helps one of their
    /// creatures (an Aura, an equip, a pump, "target creature gains"): the creature dies with
    /// the help on the stack, which then has no legal target and doesn't resolve (CR
    /// 608.2b). Only on a creature worth removing anyway. Default: removal only in the
    /// fixed windows (blocks, end of turn).
    pub const STACK_REMOVAL_RESPONSE: Bits = 1 << 61;

    /// An "up to" harmful target with ward (Celebrate the Mountain-king's one per opponent,
    /// CR 702.21a): skipped when the ward costs more than hitting it is worth, and the mana
    /// of wards already chosen counts against the next one, so the last ward trigger isn't
    /// left unpaid (which counters the whole ability). Default: any ward it can pay alone.
    pub const WARD_WORTH: Bits = 1 << 62;

    /// Removal rated with what it frees: an opponent's permanent holding our cards exiled
    /// "until ~ leaves the battlefield" (Prayer of Binding, Celebrate the Mountain-king,
    /// Stasis Snare on our Thanos) is worth, as a removal target, its own value plus the
    /// cards that come back, and is worth removing whatever its own value. `choose_victims`
    /// already counts them; the spell's (or mode's) value didn't, so a modal spell picked
    /// the creature mode (Murdock's Crusade) and removal stayed in hand. Adopted (SIM 20):
    /// the bit plays the old way, its own value only.
    pub const FREE_HELD: Bits = 1 << 63;
    /// The table weights read a win predictor refitted to today's games (`WIN_REFIT_TERMS`:
    /// the same five terms as `win_score`, fitted on 20,000 four-player games at
    /// SIM_VERSION 22, 75 cards, rounds 3-30). The old fit (SIM_VERSION 10, 60 cards) is
    /// overconfident now: held-out log-loss 1.453 against 1.135, and it rates life twelve
    /// times higher (0.089 against 0.007 a point), so the bots chased the healthiest player.
    pub const WIN_REFIT: Bits = 1 << 64;
    /// Blocks see commander damage when life is high: the survival plan (chump blocks first)
    /// also takes an attacking commander whose combat damage would bring its commander
    /// damage to 21 (CR 903.10a), whatever our life. It skipped every attacker while life
    /// stayed above the danger line, so at 89 life Smaug blocked Red Hulk and Thanos's six
    /// unblocked damage made 24 commander damage (self-review at SIM 25: +60 points).
    pub const CMDR_BLOCK: Bits = 1 << 65;
    /// An Aura whose enchanted creature "becomes a copy" of another (Secret Invasion) goes on
    /// our least valuable creature: the host's own body is overwritten, so a big host is
    /// thrown away. (Drake enchanted a 21/21 Verdant Kraken to copy Kang: self-review, +117.)
    pub const COPY_AURA_HOST: Bits = 1 << 66;
    /// The race check of the attack hold counts an attack as unblocked (all its damage, not
    /// half) when the defender's only possible blockers would die without killing it (a
    /// chump) and the defender isn't low enough to chump: a lone 4/4 reach held back a 5/5
    /// flier, though the block planner predicts no block there.
    pub const CHUMP_OPEN: Bits = 1 << 67;
    /// A loyalty ability that takes its planeswalker to 0 loyalty costs the planeswalker
    /// (its value as a permanent), not a flat 2: Ajani at 3 fired its -3 and died where its
    /// +1 kept it (self-review at SIM 29: +43; The Theorist at 2 did the same with its -2, +34).
    /// Not for a planeswalker token (an empowered Jace is spent and made again: Thanos 75 lost
    /// 0.17 when its Jace token was kept).
    pub const PW_KEEP: Bits = 1 << 68;
    /// The attack plan prices the burst a group sets off (13 Dec, Brom's league: decks
    /// "spike out of nowhere"): an attacker whose attack trigger gives the attacking (or
    /// equipped attacking) creatures double strike (Dáin Ironfoot) is worth the extra damage
    /// those attackers then deal, so it isn't dropped as "dying for less"; and a group that
    /// sets off an additional combat phase ("whenever you attack with creatures with total
    /// power 12 or greater", Desert Were-Worm; "whenever ~ attacks for the first time each
    /// turn", Aurelia) is worth a second swing. Before: the trigger was valued with nobody
    /// attacking yet (about 0), so Dáin stayed home and the Worm's threshold was ignored.
    pub const BURST_PLAN: Bits = 1 << 69;
    /// Removal sees combat multipliers: an opponent's permanent that gives its team double
    /// strike when it attacks (Dáin Ironfoot: the equipped attackers), an additional combat
    /// phase (Desert Were-Worm, Aurelia) or doubled power (Unnatural Growth) is worth, as a
    /// removal target, half the damage it adds to its controller's next swing
    /// (`burst_potential`). Before: Dáin was rated as a 1/4.
    pub const BURST_THREAT: Bits = 1 << 70;
    /// A patient, one-shot attack style (Drake, 13 Dec, in his own words via Brom: "I rarely
    /// attack unless I can make it worthwhile and my wincon is to 1 shot people"; he chips
    /// when the crack-back is small, and goes all in when the swing kills a player or leaves
    /// them low enough for the players after him to finish before their next turn). The race
    /// hold (`RACE_HOLD`) judges every attack, not only small ones, with `MSH_PATIENT_K`
    /// (default 0.1) for `MSH_RACE_K`; and when everything we have, through that player's
    /// blockers, plus `MSH_PATIENT_FINISH` (0.5) of the power of the players who act between
    /// us and them, reaches their life, every attacker goes at them (`patient_all_in`). A
    /// deck-profile rule (`deck_profile`), for Drake's list only.
    pub const PATIENT: Bits = 1 << 71;
    /// A blink (The Mind Stone's end-step blink, any "exile ..., then return it") or a copy
    /// of our own legend counts an enters ability's paid part only when the cost can be paid
    /// now (`arrival_now`): with no mana open, Lich's Relic's "you may pay {2}. When you do,
    /// destroy ..." does nothing, so Stony-Voiced Goblins (each opponent discards) is the
    /// better blink (Brom's Play tab game, 15 Dec). ADOPTED (a correctness fix); the bit
    /// turns it off.
    pub const ETB_PAYABLE: Bits = 1 << 72;
    /// (Adopted: on by default, the bit turns it off.) A sacrifice counts what the permanent
    /// holds exiled "until ~ leaves the battlefield":
    /// opponents' cards go back to them (a loss), ours come back (a gain), each as
    /// `held_card_worth` rates it. Without it, Celebrate the Mountain-king (its enter
    /// abilities spent, worth the 0.2 floor) went before a 1/1 token, handing each opponent
    /// back the permanent it had exiled (Brom's Play tab, 15 Dec). Measured flat on 8 league
    /// decks (seed 99701, the spot is rare); Thanos 75 +0.036 ± 0.015 over 8 seeds.
    pub const SAC_HOLD: Bits = 1 << 73;
    /// (Adopted: on by default, the bit turns it off.) The lethal predictors
    /// (`lethal_through`, `cmdr_through`) count a trampler's damage
    /// past its blockers as the rules do: a deathtouch trampler needs to assign only 1 to
    /// each blocker (CR 702.19c, 702.2c), and a double striker deals its damage twice (the
    /// second hit tramples past a blocker the first one killed). Without it a blocker soaked
    /// its full toughness against Super-Adaptoid with deathtouch and trample, and double
    /// strike counted once (trample thread, PR 177).
    pub const LETHAL_KW: Bits = 1 << 74;
    /// (Off by default, the bit turns it on.) A sacrifice counts what the permanent is
    /// worth as a target of our repeatable blink
    /// (The Mind Stone's end-step blink, half while the Stone isn't harnessed yet): the best
    /// blink's gain with it minus the best without it (`blink_gain`). Brom's Play tab game
    /// (15 Dec): Celebrate the Mountain-king was the Stone's flicker target. Measured
    /// -0.012 +- 0.004 for Thanos 75 over 16 fresh seeds: not adopted.
    pub const FLICKER_KEEP: Bits = 1 << 75;
    /// (Off by default, the bit turns it on.) Look-ahead: in its first main phase the bot
    /// plays its best few actions, and stopping, out on copies of the game for about a round
    /// before it picks one (`playtest::search`). Many times slower than the ordinary bot.
    pub const LOOKAHEAD: Bits = 1 << 77;
    /// (Off by default, the bit turns it on.) `LOOKAHEAD` with more tries that go on for two
    /// rounds: stronger, and about three times slower still.
    pub const LOOKAHEAD_DEEP: Bits = 1 << 78;
    /// (Adopted: on by default, the bit turns it off.) A bot may cast its commander's
    /// Adventure from the command zone, and the Adventure of a card it may play from exile
    /// (the rules always allowed it, CR 716.3a, 903.8; the engine didn't): Gandalf, Goblins'
    /// Bane exiles two cards to play first, and is then cast from exile without the tax.
    pub const CMDR_ADVENTURE: Bits = 1 << 76;
    /// (Adopted: on by default, the bit turns it off.) Creature spells from hand that are worth
    /// casting come before every other play of the turn (`CREATURES_FIRST_BONUS` each in the
    /// turn's plan): a body played now attacks, blocks and draws attention away for the rest of
    /// the game, which its value alone didn't show.
    pub const CREATURES_FIRST: Bits = 1 << 79;
    /// (Adopted: on by default, the bit turns it off.) Before combat a small network trained on
    /// the look-ahead's choices picks the play (`learned`), among the plan's own, stopping and
    /// the other plays worth most.
    pub const LEARNED: Bits = 1 << 80;
    /// (Tool) The look-ahead scores every play before combat and the scores are written down
    /// (`learned::teach`); the seat plays on as it would have, with `TEACH_FOLLOW` the search's
    /// choice.
    pub const TEACH: Bits = 1 << 81;
    /// (Experiment) The look-ahead chooses the attack (`attack::look`).
    pub const ATTACK_LOOK: Bits = 1 << 84;
    /// (Adopted: on by default, the bit turns it off.) A small network picks the attack, among the
    /// bot's own and others like it (`attack::choose`).
    pub const ATTACK_NET: Bits = 1 << 85;
    pub const TEACH_FOLLOW: Bits = 1 << 82;
    /// (Experiment) The look-ahead chooses the blocks (`block::declare`).
    pub const BLOCK_LOOK: Bits = 1 << 86;
    /// (Adopted: on by default, the bit turns it off.) A small network picks the blocks, among the
    /// bot's own and others like them (`block::choose`).
    pub const BLOCK_NET: Bits = 1 << 88;
    /// (Adopted: on by default, the bit turns it off.) One-for-one removal spells are cast after
    /// everything else the turn can pay for (`REMOVAL_LAST_SHARE` of their worth), and removal
    /// aimed at anyone but the opponent likeliest to win counts `REMOVAL_NOT_LEADER` of its
    /// worth. In a four-player game removal pays for the whole table; a board pays for us.
    pub const REMOVAL_LAST: Bits = 1 << 96;
    /// (Adopted: on by default, the bit turns it off.) A counterspell answers any spell about to
    /// take the last of its holder's life (`deadly_to`), whatever the card is worth.
    pub const COUNTER_LETHAL: Bits = 1 << 97;
    /// (Adopted: on by default, the bit turns it off.) `choose_land`: a land that enters tapped is played whenever one more mana
    /// gets nothing more done this turn, whatever colours the untapped lands would bring.
    pub const TAPPED_LAND_TIMING: Bits = 1 << 98;
}

/// `exp::CREATURES_FIRST`: what a creature spell from hand adds to its value in the plan.
const CREATURES_FIRST_BONUS: f32 = 50.0;

/// `exp::REMOVAL_LAST`: the share of its worth a removal spell keeps in the turn's plan.
const REMOVAL_LAST_SHARE: f32 = 0.15;
/// `exp::REMOVAL_LAST`: the share of its worth removal keeps on an opponent who isn't the
/// likeliest to win.
const REMOVAL_NOT_LEADER: f32 = 0.2;

/// A tunable number of an experiment, read once from the environment (`MSH_...=<n>`) so
/// it can be swept without a rebuild. (Tests set one for their thread with `TUNE_TEST`.)
fn tune(name: &'static str, default: f32, cell: &std::sync::OnceLock<f32>) -> f32 {
    #[cfg(test)]
    if let Some(v) = TUNE_TEST.with(|t| {
        let t = t.borrow();
        t.iter().rev().find(|x| x.0 == name).map(|x| x.1)
    }) {
        return v;
    }
    *cell.get_or_init(|| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    })
}

#[cfg(test)]
thread_local! {
    /// Tests: experiment tunables for this thread (name, value), instead of the environment.
    pub static TUNE_TEST: std::cell::RefCell<Vec<(&'static str, f32)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub fn exp_on(g: &Game, p: usize, bit: exp::Bits) -> bool {
    static ALL: std::sync::OnceLock<exp::Bits> = std::sync::OnceLock::new();
    let all = *ALL.get_or_init(|| {
        std::env::var("MSH_AI_EXP")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    // A seat with `exp::STANDARD` ignores `MSH_AI_EXP`: the one standard bot at a table
    // where every other seat plays the experimental rules (does a seat that stops gain?).
    let own = g.players[p].ai_flags;
    let on = if own & exp::STANDARD != 0 {
        own
    } else {
        own | all
    };
    // Adopted rules (`exp::ADOPTED`) are on by default; their bit then turns them off, so
    // results measured under the bit keep their meaning (on vs off) and one run with all of
    // them checks the batch.
    let mut on = on ^ exp::ADOPTED;
    // A deck's own play settings flip rules for its seat (`deck_profile`).
    if on & exp::DECK_PROFILE != 0 {
        on ^= g.players[p].ai_profile;
    }
    on & bit & !exp::STANDARD != 0
}

/// Some decks need to be played differently: the rules of `exp` that are flipped for the
/// seat of this deck while `exp::DECK_PROFILE` is on (a rule that is off for the table plays
/// for this deck; one that is on would stop). `cards` are the main deck's card names. A rule
/// gets in for a deck only on that deck's own measurement, repeated on fresh games
/// (`research/FINDINGS.md`) with the adopted rules on (an entry measured against older
/// defaults can overlap a rule adopted since), and only for the lists it was measured on
/// and close variants of them: other decks with the same commander (the peer field's, a
/// builder's fresh build) play like every deck.
pub fn deck_profile(commander: &str, cards: &[&str]) -> exp::Bits {
    // WIN_SCORE_V2, one seat, 12,000 paired games a seed (see FINDINGS, "some decks need to
    // be played differently"); as a rule for every deck it was not shown (Will -0.17).
    const THANOS_LISTS: [&str; 2] = [
        include_str!("../../league_data/decks/Brom - Thanos Session 5 (tested).txt"),
        include_str!("../../league_data/decks/Brom - Thanos Session 6 singleton (tested).txt"),
    ];
    if commander == "Thanos, the Mad Titan" && THANOS_LISTS.iter().any(|l| close_to(cards, l)) {
        return exp::WIN_SCORE_V2;
    }
    0
}

/// `cards` is one of the measured lists or a close variant: at least three quarters of the
/// distinct card names on each side are on the other (Brom's Session 5 and Session 6 lists
/// share 47 of 48 and 54; the peer field's Thanos list shares 15 of 59 with either).
fn close_to(cards: &[&str], list: &str) -> bool {
    let mut names: Vec<&str> = Vec::new();
    let mut in_deck = false;
    for line in list.lines().map(str::trim) {
        match line {
            "Deck" => in_deck = true,
            "Commander" | "Sideboard" => in_deck = false,
            _ if in_deck => {
                if let Some((n, name)) = line.split_once(' ') {
                    if n.parse::<u32>().is_ok() && !names.contains(&name) {
                        names.push(name);
                    }
                }
            }
            _ => {}
        }
    }
    let mut mine: Vec<&str> = cards.to_vec();
    mine.sort_unstable();
    mine.dedup();
    let shared = mine.iter().filter(|c| names.contains(c)).count();
    !names.is_empty() && shared * 4 >= names.len() * 3 && shared * 4 >= mine.len() * 3
}

/// Can `p` cast card `c` at instant speed right now: flash, or a rule that gives it (High
/// Fae Trickster, Captain Mar-Vell after an opponent's spell, Radagast's first creature).
pub fn has_flash(g: &Game, p: usize, c: &SimCard) -> bool {
    if c.kw & FLASH != 0 {
        return true;
    }
    // "You may cast ~ as though it had flash if you control a Human" (Bard's Company).
    // "... if you pay {2} more to cast it" (Harbinger of the Tides): always, for the extra
    // mana (`Game::cast_cost`).
    if c.abilities.iter().any(|a| {
        matches!(a.trig, Trig::Static)
            && has!(a.text, "cast ~ as though it had flash if")
            && (has!(a.text, "as though it had flash if you pay {")
                || g.cond_holds(&a.cond, p, None))
    }) {
        return true;
    }
    let r = g.rules[p % 8];
    r & R_FLASH_SPELLS != 0
        || r & R_FLASH_AFTER_OPPONENT != 0 && g.cond_holds(&Cond::OpponentCastSpell, p, None)
        || r & R_FIRST_CREATURE_FLASH != 0
            && c.is(T_CREATURE)
            && g.players[p].creature_spells_turn == 0
}

fn is_protection(c: &SimCard) -> bool {
    c.is(T_INSTANT)
        && effects_of(c, false).any(|e| match e {
            // "Target creature gains 'when ~ dies, return it to the battlefield'" (Undying
            // Malice, Fake Your Own Death): cast in answer to removal. (Audit: drawn 19
            // times in 41 games of an equipment deck, cast 4 times.)
            Effect::Rule(l) => l == "returns when it dies",
            Effect::Grant { keywords, to, .. } => {
                !to.mass
                    && to.whose != Whose::Theirs
                    && keywords.iter().any(|k| {
                        k == "hexproof"
                            || k == "indestructible"
                            || k.starts_with("protection")
                            || k == "shroud"
                    })
            }
            _ => false,
        })
}

/// A protection spell that saves a creature from "destroy": it comes back when it dies
/// (Undying Malice, Fake Your Own Death) or it is indestructible (Divine Resilience, Take Up
/// the Shield) - not hexproof, which a board wipe ignores.
fn saves_from_destroy(c: &SimCard) -> bool {
    c.is(T_INSTANT)
        && effects_of(c, false).any(|e| match e {
            Effect::Rule(l) => l == "returns when it dies",
            Effect::Grant { keywords, to, .. } => {
                !to.mass
                    && to.whose != Whose::Theirs
                    && keywords.iter().any(|k| k == "indestructible")
            }
            _ => false,
        })
}

/// A board wipe of `caster`'s is about to destroy the creatures `ids` ("destroy all
/// creatures", Thanos's odd or even - the parity not chosen yet): each other player saves
/// their best one of them with a protection spell in hand, as they would a targeted one
/// (`protect`). Not a commander (it has the command zone) or a token. (Game logs: against a
/// deck of board wipes, Undying Malice and Fake Your Own Death were cast in 11 of 94 games
/// they were drawn, only ever in answer to a target.) `MSH_WIPE_PROTECT`: the least such a
/// creature is worth; 0 turns the answer off.
pub fn protect_from_wipe(g: &mut Game, caster: usize, ids: &[u32], by: &str) {
    let min = tuned!("MSH_WIPE_PROTECT", 6.0);
    if min <= 0.0 || g.ext.split_second {
        return;
    }
    let n = g.players.len();
    for k in 1..n {
        let o = (caster + k) % n;
        if !g.players[o].alive {
            continue;
        }
        let best = ids
            .iter()
            .filter_map(|&id| g.idx(id))
            .filter(|&i| {
                let x = &g.perms[i];
                x.ctrl as usize == o
                    && x.is_creature()
                    && x.commander == 0
                    && !x.is_token()
                    && !x.has(INDESTRUCTIBLE)
                    && x.shield == 0
            })
            .max_by(|&a, &b| perm_value(g, a).partial_cmp(&perm_value(g, b)).unwrap());
        let Some(i) = best.filter(|&i| perm_value(g, i) >= min) else {
            continue;
        };
        let Some(h) = hand_find(g, o, saves_from_destroy) else {
            continue;
        };
        let id = g.perms[i].id;
        if g.is_human(o) {
            let prompt = format!(
                "{} is about to destroy your {}. Protect it with {}?",
                by,
                g.perm_desc(&g.perms[i]),
                g.players[o].cards[g.players[o].hand[h] as usize].name
            );
            if !g.h_yes(o, &prompt, true) {
                continue;
            }
        }
        cast_instant(g, o, h, Some(id), "save it from a board wipe");
    }
}

fn is_trick(c: &SimCard) -> bool {
    c.is(T_INSTANT)
        && effects_of(c, false).any(|e| match e {
            Effect::Pump {
                to,
                until_eot: true,
                power,
                ..
            } => !to.mass && *power > 0,
            Effect::Grant {
                to,
                until_eot: true,
                keywords,
            } => {
                !to.mass
                    && keywords.iter().any(|k| {
                        k == "first strike"
                            || k == "deathtouch"
                            || k == "indestructible"
                            || k == "double strike"
                    })
            }
            _ => false,
        })
}

/// A flash permanent that removes a creature as it enters (Stasis Snare, Super Villain
/// Lockup): instant-speed removal in all but card type, so it can be held up and cast on
/// an attacker. (Measured, every seat changed, 12,000 games against the peer field:
/// +0.2 ± 0.7 win-rate points - no measurable change; the bot still casts most of them in
/// its own main phase, which earlier tests found the better default.)
fn is_flash_lock(c: &SimCard) -> bool {
    c.kw & FLASH != 0 && !c.is(T_CREATURE | T_INSTANT | T_SORCERY)
}

/// The effects `c` has when cast as removal: a spell's own, or a flash lock's "when ~
/// enters" ones.
fn removal_effects(c: &SimCard) -> impl Iterator<Item = &Effect> {
    let lock = is_flash_lock(c);
    c.abilities
        .iter()
        .filter(move |a| matches!(a.trig, Trig::Spell) || lock && matches!(a.trig, Trig::Enters))
        .flat_map(|a| a.effects.iter())
}

fn is_instant_removal(c: &SimCard) -> bool {
    (c.is(T_INSTANT) || is_flash_lock(c))
        && removal_effects(c).any(|e| match e {
            Effect::Destroy(t) | Effect::Exile { target: t, .. } | Effect::Bounce(t) => {
                t.hits_their_creatures() && !t.mass
            }
            Effect::Damage { to, .. } | Effect::Shrink { to, .. } => {
                to.hits_their_creatures() && !to.mass
            }
            Effect::Fight(_) => true,
            _ => false,
        })
}

/// A spell whose point is to remove one creature or permanent of an opponent.
fn is_spot_removal(c: &SimCard) -> bool {
    c.is(T_INSTANT | T_SORCERY)
        && effects_of(c, false).any(|e| match e {
            Effect::Destroy(t) | Effect::Exile { target: t, .. } => {
                t.hits_their_creatures() && !t.mass
            }
            Effect::Damage { to, .. } => to.hits_their_creatures() && !to.mass,
            _ => false,
        })
        && !copies_x_times(c)
}

/// Cards worth casting only in response (counters, Fogs, protection, combat tricks).
/// A counterspell whose other effects ride on the counter ("Counter target spell. If that
/// spell's mana value was 2 or less, recruit": Sound the Trumpets) needs a spell to target:
/// it isn't cast in a main phase or at an end step for its rider. (Game logs: 30 of 43 Sound
/// the Trumpets cast in a main phase with nothing to counter, often with the very mana
/// `holdup` had kept open for it. Measured, one seat changed: +0.26 ± 0.07 win-rate points
/// in 16,000 paired games.) A modal one ("choose one - counter target spell; or draw a
/// card") still has its other modes.
pub(crate) fn is_reactive_only(c: &SimCard) -> bool {
    c.is(T_INSTANT)
        && (spell_abilities(c, false).iter().any(|a| {
            matches!(a.trig, Trig::Spell) && !a.modal && a.effects.contains(&Effect::CounterSpell)
        }) || effects_of(c, false).all(|e| {
            matches!(e, Effect::CounterSpell | Effect::Fog)
                || matches!(e, Effect::Pump { until_eot: true, to, .. } | Effect::Grant { until_eot: true, to, .. } if !to.mass)
        }))
}

#[cfg(test)]
thread_local! {
    /// Tests: seats (a bit each) playing without the removal target floor.
    pub static FLOOR_OFF: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn floor_on(p: usize) -> bool {
    FLOOR_OFF.with(|f| f.get() & (1 << p) == 0)
}

#[cfg(not(test))]
fn floor_on(_: usize) -> bool {
    true
}

/// When the target floor gives way: a card that would otherwise rot - a full hand (the
/// next draw discards), the late game - or when `p` is fighting for its life.
fn floor_relaxed(g: &Game, p: usize) -> bool {
    g.players[p].hand.len() >= 7 || g.round >= 10 || g.players[p].life <= 8
}

/// Removal's target floor: is permanent `i` (an opponent's) worth one of `p`'s removal
/// cards? A commander or planeswalker; a big body (4+ power, or worth a vanilla 4/4); an
/// evasive attacker; an engine (a permanent whose abilities keep paying off); a creature
/// that threatens a real chunk of our life; or the table's biggest threat. Anything else
/// (a 1/1 token, a vanilla 2/2) isn't: the card waits in hand for a target worth it.
/// When the card would rot (`floor_relaxed`), anything but small fry is fair game.
///
/// It applies to removal spells in hand (which can wait), not to "when ~ enters" triggers
/// (now or never). Measured (one seat with the floor against three without, 2 x 20,000
/// paired games, a Thanos deck with five removal spells): +0.06 ± 0.03 win-rate points -
/// the old valuation already held most removal for bigger targets; the floor stops the
/// rest (a removal spell on a 2/2 token at the end of a turn, or on a small attacker).
/// (Removal itself is valued at 0.6 of the victim's worth: see `removal_discount`.)
pub(crate) fn worth_removing(g: &Game, p: usize, i: usize) -> bool {
    if !floor_on(p) {
        return true;
    }
    let x = &g.perms[i];
    let v = perm_value(g, i);
    let cmd = x.commander > 0;
    if floor_relaxed(g, p) {
        return v >= 2.5 || cmd;
    }
    if cmd || x.is(T_PLANESWALKER) || v >= 6.0 {
        return true;
    }
    let abilities = g.abilities_of(x);
    if x.is_creature() {
        let power = x.p.max(0) as i32 * if x.has(DOUBLE_STRIKE) { 2 } else { 1 };
        let evasive = x.has(FLYING | MENACE | UNBLOCKABLE | FEAR | INTIMIDATE | SKULK);
        let life = g.players[p].life;
        if power >= 4
            || evasive && power >= 2
            || engine_value(abilities) >= 2.0
            || power >= 3 && power * 5 >= life
        {
            return true;
        }
    } else if engine_value(abilities) >= 1.5 {
        return true;
    }
    // The table's biggest threat: the most valuable permanent any opponent has.
    v >= 4.0
        && !g.perms.iter().enumerate().any(|(j, y)| {
            j != i
                && y.ctrl as usize != p
                && !y.is(T_LAND)
                && g.players[y.ctrl as usize].alive
                && perm_value(g, j) > v
        })
}

/// Removing permanent `i` is worth less when it's a commander (it comes back, for more
/// mana) or its controller is about to die anyway.
fn removal_discount(g: &Game, p: usize, i: usize) -> f32 {
    RemovalDiscount::new(g, p).of(i)
}

/// `removal_discount` for many permanents of one board: what depends on their controller
/// alone is worked out once for each.
struct RemovalDiscount<'g, 'a> {
    g: &'g Game<'a>,
    p: usize,
    /// By controller: (their controller isn't the leader, or is about to die).
    seats: [std::cell::Cell<Option<(bool, bool)>>; 8],
}

impl<'g, 'a> RemovalDiscount<'g, 'a> {
    fn new(g: &'g Game<'a>, p: usize) -> Self {
        RemovalDiscount { g, p, seats: Default::default() }
    }

    fn of(&self, i: usize) -> f32 {
        let x = &self.g.perms[i];
        let o = x.ctrl as usize;
        let (behind, dying) = match self.seats.get(o) {
            Some(seat) => seat.get().unwrap_or_else(|| {
                let now = self.seat(o);
                seat.set(Some(now));
                now
            }),
            None => self.seat(o),
        };
        let mut f = 1.0;
        if behind {
            f *= REMOVAL_NOT_LEADER;
        }
        if x.commander > 0 {
            // It comes back, but for two more mana each time: a real tempo gain still.
            f *= 0.85;
        }
        if dying {
            f *= 0.5;
        }
        // A one-for-one in a four-player game: the creature removed was hurting one of three
        // opponents' victims, and the card and mana could have gone on our own board instead.
        // Every seat plays this, so it is tuned as a table-wide equilibrium (a Thanos deck with
        // Hero's Downfall, 30,000-40,000 paired games per test, one seat changed against a
        // table at the current setting): from 0.375, 0.6 for one seat gained +0.32 win-rate
        // points; with the table at 0.6, 0.75 gained +0.2 more (and halving the hold-back in
        // `options` +0.17); with the table at 0.75 and half the hold-back, no single seat
        // gains from changing either (0.6, 1.0, full or quarter hold-back: all within
        // ±0.15). An older test that changed every seat at once read higher values as worse,
        // because the opponents' removal got better too.
        f * 0.75
    }

    /// Is somebody else ahead of `o`, and is `o` about to die?
    fn seat(&self, o: usize) -> (bool, bool) {
        let (g, p) = (self.g, self.p);
        let behind = exp_on(g, p, exp::REMOVAL_LAST)
            && (0..g.players.len()).any(|q| {
                q != p && g.players[q].alive && win_score(g, q) > win_score(g, o)
            });
        // Our creatures that can attack now, against their life.
        let clock = || -> i32 {
            g.perms
                .iter()
                .filter(|y| y.ctrl as usize == p && y.is_creature() && !y.tapped && !y.sick)
                .map(|y| y.p.max(0) as i32)
                .sum()
        };
        let life = g.players[o].life;
        let dying = life <= 3 || g.active == p && !g.in_combat && clock() >= life * 2;
        (behind, dying)
    }
}

/// What an effect would do for player `p` right now (card points).
pub(crate) fn effect_now(
    g: &Game,
    p: usize,
    e: &Effect,
    text: &str,
    src: Option<u32>,
    card_restr: Restr,
) -> f32 {
    effect_now_with(g, p, e, text, src, card_restr, false)
}

/// `effect_now`; with `floor`, one-for-one removal counts only targets worth a removal card
/// (`worth_removing`).
fn effect_now_with(
    g: &Game,
    p: usize,
    e: &Effect,
    text: &str,
    src: Option<u32>,
    card_restr: Restr,
    floor: bool,
) -> f32 {
    let ctx = Ctx {
        ctrl: p,
        src,
        snap: None,
        card: None,
        card_ref: None,
        subject: None,
        text,
        until_eot: false,
        overload: false,
        card_restr,
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let text = Txt(text);
    let d = g.dyn_values(&card_restr, Some(&ctx), p, src);
    // An amount the text counts from the board ("draw a card for each creature you
    // control"): what it counts now, in place of the typical 3.
    let mut counted = counted_now(g, &ctx, e);
    // (Experiment) "equal to the sacrificed creature's power": the fodder's.
    if counted.is_none() && exp_on(g, p, exp::SAC_POWER) {
        if let Some(n) = sac_amount(g, p, e, &text, src) {
            if n <= 0 {
                return 0.0;
            }
            let mut out = e.clone();
            match &mut out {
                Effect::Draw { amount, .. }
                | Effect::Mill { amount }
                | Effect::Tokens { amount, .. }
                | Effect::PlusCounters { amount, .. }
                | Effect::Damage { amount, .. }
                | Effect::Shrink { amount, .. }
                | Effect::Drain { amount, .. }
                | Effect::Scry(amount)
                | Effect::GainLife(amount)
                | Effect::AddMana(amount) => amount.n = n,
                _ => {}
            }
            counted = Some(out);
        }
    }
    let e = counted.as_ref().unwrap_or(e);
    // Removal (not theft or locks): see `removal_discount`.
    let removal = matches!(
        e,
        Effect::Destroy(_)
            | Effect::Exile { .. }
            | Effect::Damage { .. }
            | Effect::Shrink { .. }
            | Effect::Bounce(_)
            | Effect::Fight(_)
    );
    let discount = RemovalDiscount::new(g, p);
    let opp_value = |t: &crate::abilities::Target, kill: &dyn Fn(&Perm) -> bool| -> f32 {
        let cands = g.candidates(&ctx, t, true);
        if t.mass {
            // (Never what alone keeps us from losing.)
            let dies = |x: &Perm| kill(x) && cands.iter().any(|&i| g.perms[i].id == x.id);
            // (Fumigate: 1 life for each, before anyone looks who has lost.)
            let gain = if text.contains("you gain 1 life for each creature destroyed this way") {
                g.perms.iter().filter(|x| dies(x)).count() as i32
            } else {
                0
            };
            if kept_alive_by(g, p, gain, dies) {
                return -1000.0;
            }
            let own = own_mass_loss(g, p);
            cands
                .iter()
                .filter(|&&i| kill(&g.perms[i]))
                .map(|&i| {
                    let o = g.perms[i].ctrl as usize;
                    if o == p {
                        -perm_value(g, i) * own
                    } else {
                        perm_value(g, i) * weight(g, p, o) * 0.8
                    }
                })
                .sum()
        } else {
            // A removal spell only counts a target worth the card (`worth_removing`).
            let free = exp_on(g, p, exp::FREE_HELD);
            cands
                .iter()
                .filter(|&&i| {
                    g.perms[i].ctrl as usize != p
                        && kill(&g.perms[i])
                        && !(removal
                            && floor
                            && !worth_removing(g, p, i)
                            && !(free && held_back(g, p, i) > 0.0))
                })
                .map(|&i| {
                    perm_value(g, i)
                        * weight(g, p, g.perms[i].ctrl as usize)
                        * 0.8
                        * if removal {
                            discount.of(i)
                        } else {
                            1.0
                        }
                        + if free && removal { held_back(g, p, i) } else { 0.0 }
                })
                .fold(0.0, f32::max)
        }
    };
    match e {
        Effect::Destroy(_) if text.contains("odd or even") => best_parity(g, p, src).1,
        Effect::Destroy(t) => opp_value(t, &|x| !x.has(INDESTRUCTIBLE)),
        // "For each opponent, exile up to one target nonland permanent that player controls"
        // (Celebrate the Mountain-king): the best of each opponent, not of the table.
        Effect::Exile { target, .. }
            if !target.mass
                && text.contains("for each opponent, exile up to one target")
                && (tuned!("MSH_EXILE_EACH_OPP", 1.0) != 0.0
                    && !exp_on(g, p, exp::OLD_RATINGS)) =>
        {
            let cands = g.candidates(&ctx, target, true);
            g.opponents(p)
                .into_iter()
                .map(|o| {
                    cands
                        .iter()
                        .filter(|&&i| g.perms[i].ctrl as usize == o)
                        .map(|&i| {
                            perm_value(g, i) * weight(g, p, o) * 0.8 * discount.of(i)
                        })
                        .fold(0.0, f32::max)
                })
                .sum()
        }
        Effect::Exile { target, .. } => opp_value(target, &|_| true),
        Effect::Damage { amount, to } => {
            // A bite ("target creature you control deals damage equal to its power to ..."):
            // our biggest creature's power (as `resolve` picks it), twice it for "twice its
            // power", one more after "put a +1/+1 counter on" it; nothing without a creature.
            let n = match bite_power(g, p, &text) {
                Some(n) => n,
                None => amount.n.max(1) as i16,
            };
            if n <= 0 {
                return 0.0;
            }
            let creatures = opp_value(to, &|x| {
                x.is_creature() && x.t - x.damage <= n && !x.has(INDESTRUCTIBLE)
                    || x.is(T_PLANESWALKER) && x.loyalty <= n
            });
            let face = if to.kind.takes_both()
                || to.kind == Kind::Player
                || text.contains("each opponent")
            {
                n as f32
                    * 0.35
                    * if text.contains("each opponent") {
                        g.opponents(p).len() as f32
                    } else {
                        1.0
                    }
            } else {
                0.0
            };
            creatures.max(face) + if to.mass { face } else { 0.0 }
        }
        Effect::Shrink { amount, to, .. } => {
            let n = amount.n as i16;
            opp_value(to, &|x| x.t <= n)
        }
        // "Two target creatures controlled by different players" (Run Away Together): the best
        // of two opponents, or of the only one with a creature less our own cheapest.
        Effect::Bounce(t) if super::compile::bounces_two_players_creatures(&text) => {
            let theirs = g.candidates(&ctx, t, true);
            let mut best: Vec<f32> = g
                .opponents(p)
                .into_iter()
                .filter_map(|o| {
                    theirs
                        .iter()
                        .filter(|&&i| g.perms[i].ctrl as usize == o)
                        .map(|&i| perm_value(g, i) * weight(g, p, o) * 0.8 * 0.4)
                        .max_by(f32::total_cmp)
                })
                .collect();
            best.sort_by(|a, b| b.total_cmp(a));
            match best.as_slice() {
                [] => 0.0,
                [one] => {
                    let ours = g
                        .candidates(&ctx, t, false)
                        .into_iter()
                        .filter(|&i| g.perms[i].ctrl as usize == p)
                        .map(|i| perm_value(g, i) * 0.4)
                        .min_by(f32::total_cmp);
                    ours.map_or(0.0, |v| (one - v).max(0.0))
                }
                [a, b, ..] => a + b,
            }
        }
        Effect::Bounce(t) => opp_value(t, &|x| x.is_token() || x.card.is_some()) * 0.4,
        Effect::Lock { target, lasting } => {
            opp_value(target, &|x| x.is_creature()) * if *lasting { 0.8 } else { 0.2 }
        }
        Effect::Fight(t) => {
            let Some(f) = best_fighter(g, p) else {
                return 0.0;
            };
            let mine = g.perms[f].p;
            // "Target creature you control gets +X/+X until end of turn. Then it fights up
            // to one target creature you don't control" (Primal Might): it fights X bigger,
            // at the X the cast is planned with, and (as `resolve` picks the fight) only a
            // creature it kills and survives.
            if text.contains("gets +x/+x until end of turn. then it fights up to one")
                && (tuned!("MSH_FIGHT_X", 1.0) != 0.0 && !exp_on(g, p, exp::OLD_RATINGS))
            {
                let x = g.ext.value_x.get().unwrap_or(3).max(0) as i16;
                let (power, tough) = (mine + x, g.perms[f].t - g.perms[f].damage + x);
                return opp_value(t, &|y| y.t - y.damage <= power && y.p < tough);
            }
            if mine <= 0 {
                0.0
            } else {
                opp_value(t, &|x| x.t <= mine)
            }
        }
        Effect::Edict { each_opponent } => {
            let hit = |o: usize| {
                sacrifice_choice_r(g, o, T_CREATURE, &card_restr)
                    .map_or(0.0, |i| perm_value(g, i) * weight(g, p, o) * 0.8)
            };
            let theirs = if *each_opponent {
                g.opponents(p).into_iter().map(hit).sum()
            } else {
                // "Target opponent sacrifices": the one it hurts most.
                edict_victim(g, p, &card_restr).map_or(0.0, |o| hit(o))
            };
            let mine = if text.contains("each player sacrifices") {
                sacrifice_choice_r(g, p, T_CREATURE, &card_restr).map_or(0.0, |i| perm_value(g, i))
            } else {
                0.0
            };
            theirs - mine
        }
        Effect::CounterSpell | Effect::Fog => 0.0,
        // "Each player may discard their hand and draw seven cards" (Variable Chaser's Arc
        // of Fortune): a hand refilled to N for us, and for every opponent short of N.
        Effect::Draw { amount, .. } if text.contains("each player may discard their hand") => {
            let n = amount.n.max(1);
            let refill = |q: usize| (n - g.players[q].hand.len() as i32).max(0);
            let theirs: f32 = g
                .opponents(p)
                .into_iter()
                .filter(|&o| wheels(g, o, p))
                .map(|o| 2.5 * refill(o) as f32 * 0.4 * weight(g, p, o))
                .sum();
            draw_value(g, p, refill(p)) - theirs
        }
        Effect::Draw { amount, you: true } => draw_value(g, p, amount.n.max(1)),
        Effect::Draw { amount, .. } => {
            2.5 * amount.n.max(1) as f32
                + if g.players[p].hand.len() <= 1 {
                    0.6
                } else {
                    0.0
                }
        }
        // "Create a 4/4 Bird for each creature returned to your hand this way" (The Eagles
        // Are Coming!): one, for the cheapest creature of ours to replay (see the bounce in
        // `resolve`) - worth its mana spent again less.
        Effect::Tokens {
            power, toughness, ..
        } if text.contains("returned to your hand this way") => {
            let cheapest = g
                .perms
                .iter()
                .filter(|x| {
                    x.ctrl as usize == p
                        && x.owner as usize == p
                        && x.is_creature()
                        && !x.is_token()
                        && x.commander == 0
                })
                .map(|x| x.mv)
                .min();
            cheapest.map_or(0.0, |mv| {
                0.4 + (*power + *toughness).max(0) as f32 * 0.5 - 0.6 * mv as f32
            })
        }
        Effect::Tokens {
            amount,
            power,
            toughness,
            ..
        } => amount.n.max(1) as f32 * (0.4 + (*power + *toughness).max(0) as f32 * 0.5),
        Effect::PlusCounters { amount, to } => {
            let mine = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_creature())
                .count() as f32;
            if to.kind == Kind::It {
                amount.n as f32 * 0.8
            } else if mine == 0.0 {
                0.0
            } else {
                amount.n as f32 * if to.mass { 0.6 * mine } else { 0.8 }
            }
        }
        Effect::Pump {
            power,
            toughness,
            to,
            until_eot,
        } => {
            let mine = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_creature())
                .count() as f32;
            let base = (*power + *toughness).max(0) as f32;
            if *until_eot && !to.mass {
                0.0 // a combat trick: used in combat
            } else if to.mass {
                base * 0.4 * mine
            } else {
                base * 0.5
            }
        }
        // "Target creature gains indestructible until end of turn": nothing without a
        // creature of ours to get it.
        Effect::Grant { to, .. }
            if to.whose != Whose::Theirs
                && to.kind != Kind::It
                && !g
                    .perms
                    .iter()
                    .any(|x| x.ctrl as usize == p && x.is_creature()) =>
        {
            0.0
        }
        Effect::GainLife(n) => n.n as f32 * if g.players[p].life < 12 { 0.3 } else { 0.08 },
        Effect::Drain { amount, each } => {
            amount.n as f32
                * if *each {
                    0.8 * g.opponents(p).len() as f32
                } else {
                    0.6
                }
        }
        Effect::FetchLand { battlefield } => {
            if *battlefield {
                // "Search your library for two basic land cards, put them onto the
                // battlefield" (Grow from the Ashes, kicked): two lands.
                let lands = if text
                    .contains("for two basic land cards, put them onto the battlefield")
                {
                    2.0
                } else if exp_on(g, p, exp::LANDFALL_VALUE) && text.contains("up to two basic land")
                {
                    2.0
                } else {
                    1.0
                };
                // (Experiment) what each land sets off on our side (landfall).
                let landfall = if exp_on(g, p, exp::LANDFALL_VALUE) {
                    landfall_worth(g, p)
                } else {
                    0.0
                };
                lands * (if g.round <= 6 { 2.5 } else { 1.0 } + landfall)
            } else if lands_total(g, p) < 5 {
                1.2
            } else {
                0.3
            }
        }
        // "If this spell was cast using teamwork, instead choose target creature card" (Too
        // Evil to Stay Dead): cast that way, any creature card.
        Effect::Reanimate if g.ext.value_teamwork.get() && text.starts_with("choose target") => {
            reanimate_choice(g, p, false, &Default::default(), &d)
                .map(|(o, k)| g.players[o].cards[g.players[o].graveyard[k] as usize].value)
                .unwrap_or(0.0)
        }
        Effect::Reanimate => reanimate_choice(g, p, text.contains("a graveyard"), &card_restr, &d)
            .map(|(o, k)| g.players[o].cards[g.players[o].graveyard[k] as usize].value)
            .unwrap_or(0.0),
        Effect::Regrowth => regrowth_choice(g, p, text.contains("creature card"), &card_restr, &d)
            .map(|k| g.players[p].cards[g.players[p].graveyard[k] as usize].value * 0.6)
            .unwrap_or(0.0),
        Effect::GainControl(t) => {
            opp_value(t, &|_| true)
                * if text.contains("until end of turn") {
                    0.4
                } else {
                    1.6
                }
        }
        Effect::AddMana(n) => n.n as f32 * 0.3,
        Effect::Blink if super::compile::targets_what_you_own(&text) => {
            let now = !text.contains("at the beginning of the next end step");
            owned_blink(g, p, &g.owned_targets(&ctx), now).map_or(0.0, |(v, _)| v * 0.8)
        }
        Effect::Blink => {
            let not = src.filter(|_| text.contains("target"));
            if text.contains("at the beginning of the next end step") {
                blink_choice(g, p, not, blink_types(&text))
            } else {
                blink_choice_now(g, p, not, blink_types(&text))
            }
            .map(|i| blink_gain(g, i) * 0.8)
            .unwrap_or(0.0)
        }
        // "Create a token that's a copy of target creature (you control)" (Self-Reflection,
        // Electroduplicate, Rite of Replication): the creature it would copy; little of it
        // if the token is sacrificed at end of turn. (Rated as a flat 0.5 "item token", the
        // spell was cast only when nothing else was: 7 of 26 games.)
        Effect::ItemTokens { amount, kind }
            if kind == "copy" && text.contains("copy of target creature") =>
        {
            let fleeting =
                text.contains("at the beginning of the end step") && text.contains("sacrifice");
            best_to_copy(g, p, !text.contains("you control"))
                .map(|i| {
                    copy_gain(g, p, i)
                        * amount.n.clamp(1, 5) as f32
                        * if fleeting { 0.3 } else { 0.7 }
                })
                .unwrap_or(0.0)
        }
        // "Copy target activated or triggered ability you control from a creature source"
        // (Echo, Perceptive Prodigy): the ability copied is the last one of ours that resolved
        // this turn - nothing to copy, nothing gained (audit 3 Dec: rated as a creature copy,
        // v8.5, it was activated with nothing to copy).
        Effect::Copy
            if text.contains("activated or triggered ability") && exp_on(g, p, exp::COPY_VALUE) =>
        {
            let last = if text.contains("from an artifact source") {
                &g.players[p].last_artifact_ability
            } else {
                &g.players[p].last_ability
            };
            if last.is_some() { 2.0 } else { 0.0 }
        }
        // "Target artifact you control becomes a copy of a second target artifact you control
        // until end of turn" (Shuri, Wakandan Inventor): needs two artifacts of ours, and
        // gives little for a turn (audit 3 Dec: activated with one artifact, rated as a
        // creature copy).
        Effect::Copy
            if text.contains("second target artifact you control")
                && exp_on(g, p, exp::COPY_VALUE) =>
        {
            let mine = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is(T_ARTIFACT))
                .count();
            if mine >= 2 { 0.3 } else { 0.0 }
        }
        // (Experiment) "copy your next instant or sorcery this turn": the best one the mana
        // left can cast after this (2 for itself).
        Effect::Copy
            if text.contains("your next instant or sorcery")
                && exp_on(g, p, exp::COPY_SPELL_VALUE)
                || text.contains("you next cast an instant or sorcery")
                    && exp_on(g, p, exp::COPY_NEXT_CAST) =>
        {
            let pl = &g.players[p];
            // (Teach by Example costs two mana; the loyalty ability costs none.)
            let own_cost = if text.contains("your next instant or sorcery") {
                2
            } else {
                0
            };
            let left = g.mana_available(p).saturating_sub(own_cost);
            pl.hand
                .iter()
                .filter_map(|&idx| {
                    let c = &pl.cards[idx as usize];
                    (c.is(T_INSTANT | T_SORCERY)
                        && c.cost.total() <= left
                        && !c
                            .abilities
                            .iter()
                            .any(|a| has!(a.text, "your next instant or sorcery")))
                    .then(|| spell_value(g, p, idx, false, false))
                })
                .fold(0.0f32, f32::max)
                * 0.9
        }
        Effect::Copy => best_to_copy(g, p, true)
            .map(|i| perm_value(g, i) * 0.7)
            .unwrap_or(0.5),
        Effect::Goad => {
            opp_value(
                &crate::abilities::Target {
                    kind: Kind::Creature,
                    whose: Whose::Theirs,
                    mass: false,
                    other: false,
                    restricted: false,
                    restr: Default::default(),
                    count: 1,
                },
                &|x| x.is_creature(),
            ) * 0.3
        }
        Effect::Untap(_) => 0.4,
        // Nothing to find, nothing gained.
        Effect::Tutor if tutor_choice(g, p, &text, &card_restr).is_none() => 0.0,
        // "~ becomes a Bear creature in addition to its other types and gains 'power and
        // toughness are each equal to the number of lands you control'" (Beorn's Hospitality),
        // "becomes a 3/3 creature ... It's still a land" (Soulstone Sanctuary): a body for
        // the rest of the game, valued as a creature spell's body is (`spell_value`), less
        // for the removal it now answers to. Rated as a one-turn attacker (1.0), a
        // seven-mana 8/8 was never worth its mana.
        Effect::Rule(l)
            if l == "becomes a creature"
                && !text.contains("until end of turn")
                && (tuned!("MSH_LASTING_BODY", 0.15) > 0.0 && !exp_on(g, p, exp::OLD_RATINGS)) =>
        {
            let Some(x) = src.and_then(|id| g.idx(id)).map(|i| &g.perms[i]) else {
                return 0.0;
            };
            if x.is_creature() {
                return 0.0;
            }
            let rest = text.split(" become").nth(1).unwrap_or("");
            let (bp, bt) = match rest.split("equal to the number of ").nth(1) {
                Some(what) => {
                    let n = g.count_of(p, src, what).unwrap_or(0) as f32;
                    (n, n)
                }
                None => rest
                    .split_whitespace()
                    .find_map(|w| {
                        let (a, b) = w.split_once('/')?;
                        Some((a.parse::<f32>().ok()?, b.parse::<f32>().ok()?))
                    })
                    .unwrap_or((0.0, 0.0)),
            };
            (bp + 0.6 * bt) * tuned!("MSH_LASTING_BODY", 0.15)
        }
        // "Create a token that's a copy of target creature" (Rite of Replication), "for each
        // nontoken creature you control, create a token that's a copy of that creature"
        // (Multiversal Incursion): what is copied, as `Effect::Copy` values it - a quarter
        // of that for a token sacrificed at the end of the turn. (They were a flat half
        // point a token.)
        Effect::ItemTokens { amount, kind }
            if kind == "copy"
                && (tuned!("MSH_COPY_TOKENS", 1.0) != 0.0 && !exp_on(g, p, exp::OLD_RATINGS))
                && copy_models(g, p, &text).is_some() =>
        {
            let models = copy_models(g, p, &text).unwrap_or_default();
            let temp = if text.contains("at the beginning of the end step")
                && text.contains("sacrifice")
            {
                0.25
            } else {
                1.0
            };
            let each = if text.contains("for each") {
                1.0
            } else {
                amount.n.max(1) as f32
            };
            models.iter().map(|&i| perm_value(g, i) * 0.7).sum::<f32>() * each * temp
        }
        // "Each opponent discards their hand" (Myojin of Night's Reach): every card they
        // hold, not the flat point of "each opponent discards a card".
        Effect::Discard { opponents: true }
            if text.contains("discards their hand")
                && !text.contains("each player")
                && (tuned!("MSH_HAND_DISCARD_CARD", 0.5) > 0.0
                    && !exp_on(g, p, exp::OLD_RATINGS)) =>
        {
            let lost = |o: usize| g.players[o].hand.len() as f32;
            let cards: f32 = if text.contains("each opponent") {
                g.opponents(p).into_iter().map(lost).sum()
            } else {
                g.opponents(p).into_iter().map(lost).fold(0.0, f32::max)
            };
            cards * tuned!("MSH_HAND_DISCARD_CARD", 0.5)
        }
        Effect::Rule(l) => rule_now(g, p, l, src),
        Effect::Attach => {
            if equip_target(g, p, 0).is_some() {
                0.8
            } else {
                0.0
            }
        }
        // "Target creature / each creature you control becomes prepared" (Hexhaven Dueling
        // Arena, Codie): nothing without an unprepared creature with a prepare spell.
        Effect::Prepared
            if text.contains("target creature") || text.contains("each creature you control") =>
        {
            let attacked = text.contains("target creature that attacked this turn");
            let any = (0..g.perms.len()).any(|i| {
                let x = &g.perms[i];
                x.ctrl as usize == p
                    && !x.prepared
                    && x.is_creature()
                    && (!attacked || x.attacked_turn)
                    && x.card.is_some_and(|r| {
                        g.card(r)
                            .back
                            .as_ref()
                            .is_some_and(|b| b.kind == BackKind::Prepare)
                    })
            });
            if any { effect_value(e) } else { 0.0 }
        }
        // "Exile the top X cards of target opponent's library. You may play those cards this
        // turn ... pay life equal to its mana value rather than pay its mana cost" (Inside
        // Information): worth more with every card exiled, as far as our life pays for them
        // (about 3.5 life a spell, keeping 15). Rated flat, the bot cast it at X = 1 or 2
        // with mana left over, at 60+ life.
        Effect::Dig
            if super::resolve::impulse_of(&text)
                .is_some_and(|i| i.n == 0 && i.opponent && g.ext.value_x.get().is_some()) =>
        {
            let x = g.ext.value_x.get().unwrap_or(1).max(1) as f32;
            let pays = super::resolve::impulse_of(&text).is_some_and(|i| i.pay_life);
            let afford = if pays {
                ((g.players[p].life - 15).max(0) as f32 / 3.5).max(1.0)
            } else {
                x
            };
            x.min(afford) * tuned!("MSH_IMPULSE_CARD", 2.2)
        }
        // "Look at the top four cards ... separate them into a face-down pile and a face-up
        // pile. An opponent chooses one of the piles. Put that pile into your hand": about
        // half of them, the lesser half (Riddles in the Dark). Rated as a flat "dig" (one
        // card's worth) it sat in hand under every one-card cantrip.
        Effect::Dig if text.contains(" pile") && text.contains("into your hand") => {
            let n = ["two", "three", "four", "five", "six", "seven"]
                .iter()
                .position(|w| text.contains(&format!("top {} cards", w)))
                .map_or(4, |k| k as i32 + 2);
            draw_value(g, p, (n / 2).max(1)) * tuned!("MSH_PILE_SHARE", 0.8)
        }
        // (Experiment) a dig rated by the chance it finds what it looks for.
        Effect::Dig | Effect::FreeSpell
            if exp_on(g, p, exp::DIG_DEPTH) && dig_depth_value(g, p, e, &text, src).is_some() =>
        {
            dig_depth_value(g, p, e, &text, src).unwrap_or(0.0)
        }
        _ => {
            note_catch_all(e);
            effect_value(e)
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The valuation scan (`ai_valuation_scan.rs`): the effects rated by the catch-all of
    /// `effect_now_with` / `rule_now` (a flat number whatever the board) while it is `Some`.
    pub(crate) static CATCH_ALL: std::cell::RefCell<Option<Vec<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// Records an effect that fell to the flat catch-all rating (tests only: the valuation scan).
#[cfg(test)]
fn note_catch_all(e: &Effect) {
    CATCH_ALL.with(|c| {
        if let Some(v) = c.borrow_mut().as_mut() {
            v.push(match e {
                Effect::Rule(l) => format!("Rule:{}", l),
                other => {
                    let d = format!("{:?}", other);
                    d.split([' ', '(', '{']).next().unwrap_or("").to_string()
                }
            });
        }
    });
}

#[cfg(not(test))]
#[inline(always)]
fn note_catch_all(_: &Effect) {}

/// An effect whose amount the text counts from the game ("for each creature you control",
/// "where X is the number of artifacts your opponents control", "equal to your life
/// total"), with the amount as it counts now (`Game::x_value`, what resolving it would
/// use) in place of the reader's typical 3. `None` when the amount is fixed, is already the
/// count, or isn't known before the effect happens (cards discarded "this way", "that
/// creature's power", the X a spell is being planned with).
fn counted_now(g: &Game, ctx: &Ctx, e: &Effect) -> Option<Effect> {
    let text = ctx.text;
    let amount = match e {
        Effect::Draw { amount, .. }
        | Effect::Mill { amount }
        | Effect::Tokens { amount, .. }
        | Effect::PlusCounters { amount, .. }
        | Effect::Damage { amount, .. }
        | Effect::Shrink { amount, .. }
        | Effect::Drain { amount, .. }
        | Effect::Scry(amount)
        | Effect::GainLife(amount)
        | Effect::AddMana(amount)
        | Effect::Amass(amount) => *amount,
        Effect::ItemTokens { amount, kind } if kind != "copy" => *amount,
        Effect::Pump { .. } if text.contains("+x/") || text.contains("/+x") => {
            crate::abilities::Amount { n: 3, x: true }
        }
        _ => return None,
    };
    if !amount.x {
        return None;
    }
    if g.ext.value_x.get().is_some()
        || (tuned!("MSH_COUNTED_AMOUNTS", 1.0) == 0.0 || exp_on(g, ctx.ctrl, exp::OLD_RATINGS))
    {
        return None;
    }
    if !["for each ", "number of ", "where x is ", " equal to "]
        .iter()
        .any(|w| text.contains(w))
    {
        return None;
    }
    // Known only as it resolves, or of a thing that isn't there yet.
    if [
        "this way",
        "sacrificed",
        "that creature",
        "that spell",
        "that permanent",
        "that card",
        "that player",
        "that many",
        "excess",
        "exiled with",
    ]
    .iter()
    .any(|w| text.contains(w))
    {
        return None;
    }
    // Of the permanent itself, before it is one (a spell in hand).
    if ctx.src.and_then(|id| g.idx(id)).is_none()
        && [
            " on ~", " on it", "attached", "~'s ", " its ", " his ", " her ",
        ]
        .iter()
        .any(|w| text.contains(w))
    {
        return None;
    }
    let mut n = g.x_value(ctx, &amount);
    // "When ~ enters, ... for each Goblin you control", valued from the hand: the card
    // itself will be there to count.
    if let Some(r) = g.ext.value_card.get() {
        if text.starts_with("when ~ enters") && counts_itself(g.card(r), text) {
            n += if text.contains("for each ") {
                (amount.n / 3).max(1)
            } else {
                1
            };
        }
    }
    let mut out = e.clone();
    match &mut out {
        Effect::ItemTokens { amount, .. } => amount.n = n,
        other => crate::abilities::set_x(other, n, text),
    }
    (out != *e).then_some(out)
}

/// Would the permanent `c` be one of the things its own "for each <things> you control" /
/// "the number of <things> you control" counts once it is on the battlefield? Only for a
/// plain phrase: card types, "legendary", "nontoken" and creature types, nothing "other",
/// "with ..." or "among ...".
fn counts_itself(c: &SimCard, text: &str) -> bool {
    let Some(rest) = text
        .split("for each ")
        .nth(1)
        .or_else(|| text.split("number of ").nth(1))
    else {
        return false;
    };
    let phrase = rest.split(['.', ',', ';']).next().unwrap_or("");
    let Some(noun) = phrase.strip_suffix(" you control") else {
        return false;
    };
    let mut words = noun.split_whitespace().peekable();
    if words.peek().is_none() {
        return false;
    }
    words.all(|w| {
        let w = w.strip_suffix('s').unwrap_or(w);
        match w {
            "creature" => c.is(T_CREATURE),
            "artifact" => c.is(T_ARTIFACT),
            "enchantment" => c.is(T_ENCHANTMENT),
            "permanent" | "nontoken" => true,
            "legendary" => c.is(T_LEGENDARY),
            "other" | "another" | "with" | "among" | "named" => false,
            sub => c.has_subtype(sub),
        }
    })
}

/// A bite's damage ("target creature you control deals damage equal to its power to target
/// creature you don't control"): the power of our biggest creature, which `resolve` has
/// deal it. `None` for other damage.
fn bite_power(g: &Game, p: usize, text: &str) -> Option<i16> {
    if !(text.contains("creature you control deals damage equal to")
        || text.contains("that creature deals damage equal to its power"))
        || text.contains("planeswalker you control deals")
        || (tuned!("MSH_BITE_POWER", 1.0) == 0.0 || exp_on(g, p, exp::OLD_RATINGS))
    {
        return None;
    }
    let Some(i) = best_fighter(g, p) else {
        return Some(0);
    };
    let mut n = g.perms[i].p.max(0);
    if text.contains("put a +1/+1 counter on target creature you control. then that creature") {
        n += 1;
    }
    if text.contains("twice its power") {
        n *= 2;
    }
    Some(n)
}

/// (`exp::SAC_POWER`) An amount "equal to the sacrificed creature's power / toughness"
/// ("sacrifice another creature. When you do, ... equal to that creature's power"): the
/// power (toughness) of the creature the sacrifice would take, 0 with none. `None` for
/// other amounts.
fn sac_amount(g: &Game, p: usize, e: &Effect, text: &str, src: Option<u32>) -> Option<i32> {
    let x = match e {
        Effect::Draw { amount, .. }
        | Effect::Mill { amount }
        | Effect::Tokens { amount, .. }
        | Effect::PlusCounters { amount, .. }
        | Effect::Damage { amount, .. }
        | Effect::Shrink { amount, .. }
        | Effect::Drain { amount, .. }
        | Effect::Scry(amount)
        | Effect::GainLife(amount)
        | Effect::AddMana(amount) => amount.x,
        _ => false,
    };
    // ("Draw cards equal to ..., then discard a card" is read as one card; `resolve` draws
    // the sacrificed creature's power.)
    let x = x || matches!(e, Effect::Draw { .. }) && text.contains("draw cards equal to");
    if !x || !(text.contains("sacrifice another creature") || text.contains("sacrifice a creature"))
    {
        return None;
    }
    let toughness = [
        "sacrificed creature's toughness",
        "that creature's toughness",
    ]
    .iter()
    .any(|w| text.contains(w));
    let power = ["sacrificed creature's power", "that creature's power"]
        .iter()
        .any(|w| text.contains(w));
    if !toughness && !power {
        return None;
    }
    let Some(i) = g.sac_fodder(p, src.unwrap_or(u32::MAX), text) else {
        return Some(0);
    };
    let x = &g.perms[i];
    Some(if power { x.p } else { x.t }.max(0) as i32)
}

/// The creatures a "create a token that's a copy of ..." effect would copy for `p` (as
/// `Game::token_copies` picks them), or `None` when it copies something not on the
/// battlefield yet (the card itself, a card in a graveyard).
fn copy_models(g: &Game, p: usize, text: &str) -> Option<Vec<usize>> {
    let creatures = |o: usize, tokens: bool| -> Vec<usize> {
        (0..g.perms.len())
            .filter(|&i| {
                let x = &g.perms[i];
                x.ctrl as usize == o && x.is_creature() && (tokens || !x.is_token())
            })
            .collect()
    };
    if text.contains("for each nontoken creature you control") {
        Some(creatures(p, false))
    } else if text.contains("for each creature target player controls") {
        let worth = |v: &Vec<usize>| v.iter().map(|&i| perm_value(g, i)).sum::<f32>();
        (0..g.players.len())
            .filter(|&o| g.players[o].alive)
            .map(|o| creatures(o, true))
            .max_by(|a, b| worth(a).total_cmp(&worth(b)))
    } else if (text.contains("copy of target") || text.contains("copies of target"))
        && !text.contains("nonland permanent")
        && !text.contains("card")
    {
        Some(
            best_to_copy(g, p, !text.contains("you control"))
                .into_iter()
                .collect(),
        )
    } else {
        None
    }
}

/// Drawing `n` cards now: 2.5 a card while the library is deep and the hand has room. Cards
/// past a full hand are mostly discarded (a little filtering), a thin library makes each
/// card dearer to lose than to draw, and drawing more than it holds loses the game.
fn draw_value(g: &Game, p: usize, n: i32) -> f32 {
    let pl = &g.players[p];
    let lib = pl.library.len() as i32;
    if n > lib {
        return -30.0;
    }
    // Library left after the draw: full value from 15 cards, nothing at 3 or fewer.
    let deep = ((lib - n - 3) as f32 / 12.0).clamp(0.0, 1.0);
    // Room in hand (a card or two get played before the end of the turn).
    let room = (9 - pl.hand.len() as i32).max(0);
    let kept = n.min(room) as f32;
    let spill = (n - room).max(0) as f32;
    let v = (2.5 * kept + 0.5 * spill) * deep;
    v + if pl.hand.len() <= 1 { 0.6 * deep } else { 0.0 } - if deep == 0.0 { 1.0 } else { 0.0 }
}

/// Does card `c` fit a kind phrase of rules text ("equipment, instant, or sorcery",
/// "creature", "dwarf or equipment"): any one of the kinds named, as types or subtypes.
fn of_kinds(c: &SimCard, phrase: &str) -> bool {
    let kinds: Vec<&str> = phrase
        .split([',', '/'])
        .flat_map(|s| s.split(" or "))
        .map(|s| {
            s.trim()
                .trim_start_matches("and ")
                .trim_start_matches("or ")
                .trim_start_matches("an ")
                .trim_start_matches("a ")
                .trim()
        })
        .filter(|s| !s.is_empty())
        .collect();
    kinds.is_empty()
        || kinds.iter().any(|k| match *k {
            "card" => true,
            "creature" => c.is(T_CREATURE),
            "artifact" => c.is(T_ARTIFACT),
            "enchantment" => c.is(T_ENCHANTMENT),
            "land" => c.is(T_LAND),
            "nonland" => !c.is(T_LAND),
            "planeswalker" => c.is(T_PLANESWALKER),
            "instant" => c.is(T_INSTANT),
            "sorcery" => c.is(T_SORCERY),
            "permanent" => c.is_permanent(),
            "legendary" => c.is(T_LEGENDARY),
            k => c.has_subtype(k),
        })
}

/// (`exp::DIG_DEPTH`) A dig rated by its chance to find what it looks for: `None` for a
/// dig this doesn't read (the default rating stands).
fn dig_depth_value(g: &Game, p: usize, e: &Effect, text: &str, src: Option<u32>) -> Option<f32> {
    let pl = &g.players[p];
    let word = |w: &str| -> Option<usize> {
        Some(match w {
            "a" | "one" | "card" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "six" => 6,
            "seven" => 7,
            "eight" => 8,
            "ten" => 10,
            d => d.parse().ok()?,
        })
    };
    let n_after = |key: &str| {
        text.split(key)
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .and_then(word)
    };
    // The chance that one of the top `n` cards fits.
    let hit = |n: usize, fits: &dyn Fn(&SimCard) -> bool| -> f32 {
        let lib = pl.library.len();
        if lib == 0 || n == 0 {
            return 0.0;
        }
        let k = pl
            .library
            .iter()
            .filter(|&&c| fits(&pl.cards[c as usize]))
            .count();
        let share = k as f32 / lib as f32;
        1.0 - (1.0 - share).powi(n.min(lib) as i32)
    };
    let one = draw_value(g, p, 1).max(0.0);
    match e {
        Effect::Dig => {
            if let Some(imp) = super::resolve::impulse_of(text) {
                if imp.opponent {
                    return None;
                }
                // "Exile target Equipment, instant, or sorcery card from your graveyard. You
                // may play that card" (Thor): is there one?
                if imp.from_graveyard {
                    let phrase = text
                        .split("exile target ")
                        .nth(1)?
                        .split(" card from your graveyard")
                        .next()?;
                    let any = pl
                        .graveyard
                        .iter()
                        .any(|&c| of_kinds(&pl.cards[c as usize], phrase));
                    return Some(if any { one } else { 0.0 });
                }
                // "Exile the top X cards ..., where X is ~'s power. You may play those cards
                // this turn" (Jessica Jones): a card playable this turn among them.
                if imp.lasting || imp.next_turn {
                    return None;
                }
                let n = if imp.n == 0 {
                    if !text.contains("where x is ~'s power") {
                        return None;
                    }
                    g.perms[src.and_then(|id| g.idx(id))?].p.max(0) as usize
                } else {
                    imp.n
                };
                let mana = g.mana_available(p) as u8;
                let land_ok = pl.lands_played < g.land_drops(p);
                return Some(
                    hit(n, &|c: &SimCard| {
                        if c.is(T_LAND) { land_ok } else { c.mv <= mana }
                    }) * one,
                );
            }
            if text.contains(" pile") || text.contains("until you reveal") {
                return None;
            }
            // "Mill four cards, then put a creature card from among them into your hand".
            if text.contains("mill ") && text.contains("from among") {
                let n = n_after("mill ")?;
                let phrase = if text.contains("put all ") {
                    text.split("put all ")
                        .nth(1)
                        .and_then(|r| r.split(" cards from among").next())
                        .unwrap_or("")
                } else {
                    text.split(" card from among")
                        .next()
                        .and_then(|h| h.rsplit("put a").next())
                        .filter(|_| text.contains(" card from among"))
                        .unwrap_or("")
                        .trim_start_matches("n ")
                };
                if text.contains("put all") {
                    let lib = pl.library.len().max(1);
                    let k = pl
                        .library
                        .iter()
                        .filter(|&&c| of_kinds(&pl.cards[c as usize], phrase))
                        .count();
                    return Some(n.min(lib) as f32 * k as f32 / lib as f32 * one);
                }
                return Some(hit(n, &|c: &SimCard| of_kinds(c, phrase)) * one);
            }
            // "Look at the top N cards ... you may reveal a [kind] card from among them and
            // put it into your hand" (as `resolve` reads it).
            if text.contains("look at the top ") && text.contains("into your hand") {
                let n = n_after("look at the top ")?;
                let reveal = text
                    .split("you may reveal ")
                    .nth(1)
                    .and_then(|r| r.split(" from among").next())
                    .map(Restr::read)
                    .unwrap_or_default();
                let d = g.dyn_values(&reveal, None, p, None);
                return Some(hit(n, &|c: &SimCard| Game::card_ok(&reveal, c, &d)) * one);
            }
            None
        }
        // "Look at the top six cards of your library. You may reveal a creature card with
        // mana value less than or equal to the number of lands you control from among them
        // and put it onto the battlefield" (Loot): the fitting cards' average worth.
        Effect::FreeSpell
            if text.contains("onto the battlefield")
                && text.contains("cards of your library")
                && text.contains("look at the top ")
                && !text.contains("without paying") =>
        {
            let n = n_after("look at the top ")?;
            let types = if text.contains("land card") {
                T_LAND
            } else if text.contains("creature or planeswalker card") {
                T_CREATURE | T_PLANESWALKER
            } else if text.contains("creature card") {
                T_CREATURE
            } else {
                !(T_INSTANT | T_SORCERY)
            };
            let limit: u8 =
                if text.contains("less than or equal to the number of lands you control") {
                    lands_in_play(g, p) as u8
                } else if text.contains("mana value x or less") {
                    return None;
                } else {
                    n_after("mana value ").map_or(u8::MAX, |m| m as u8)
                };
            let fits = |c: &SimCard| c.types & types != 0 && c.mv <= limit;
            let found: Vec<f32> = pl
                .library
                .iter()
                .map(|&c| &pl.cards[c as usize])
                .filter(|c| fits(c))
                .map(|c| card_worth(g, p, c).max(0.0))
                .collect();
            if found.is_empty() {
                return Some(0.0);
            }
            let avg = found.iter().sum::<f32>() / found.len() as f32;
            Some(hit(n, &fits) * avg)
        }
        _ => None,
    }
}

/// What a special rule (`Effect::Rule`) the simulator plays is worth to `p` now.
fn rule_now(g: &Game, p: usize, label: &str, src: Option<u32>) -> f32 {
    let me = src.and_then(|id| g.idx(id));
    match label {
        // The back face's body and abilities against what it is now.
        "transforms" => {
            let Some(i) = me else { return 0.0 };
            let x = &g.perms[i];
            let Some(b) = x
                .card
                .and_then(|r| g.card(r).back.as_ref())
                .filter(|_| !x.transformed)
            else {
                return 0.0;
            };
            let now = x.p.max(0) as f32
                + 0.6 * x.t.max(0) as f32
                + kw_value(x.eff_kw, x.p.max(0) as f32)
                + engine_value(g.abilities_of(x));
            let p2 = (b.power + x.counters).max(0) as f32;
            let then = p2
                + 0.6 * (b.toughness + x.counters).max(0) as f32
                + kw_value(b.kw, p2)
                + engine_value(&b.abilities);
            then - now
        }
        "extra turn" => 6.0,
        // (Never what alone keeps it from losing: Georgiou, at 0 life or less.)
        super::later::PHASE_OUT if kept_alive_by(g, p, 0, |x| x.is(T_ARTIFACT) || x.is_creature()) => -1000.0,
        // (Two turns or so without them: an opponent's board on average, less our own.)
        super::later::PHASE_OUT => {
            let mut worth = [0.0f32; 8];
            for x in g.perms.iter().enumerate().filter(|(_, x)| x.is(T_ARTIFACT) || x.is_creature()) {
                worth[x.1.ctrl as usize % 8] += perm_value(g, x.0);
            }
            let foes = g.opponents(p);
            let theirs = foes.iter().map(|&o| worth[o % 8]).sum::<f32>() / foes.len().max(1) as f32;
            (0.4 * (theirs - worth[p % 8])).clamp(-8.0, 8.0)
        }
        // No sideboard: Extrapolate the Impossible finds nothing.
        "fetches a card from outside the game" => 0.0,
        // Command Beacon: worth its land once the commander tax is {4} or more.
        "commander to hand" => match g.players[p].command.first() {
            Some(&(_, slot)) => 1.2 * g.players[p].casts[slot as usize % 3] as f32 - 2.0,
            None => -2.0,
        },
        // An Infinity Stone's "∞" ability, for the rest of the game.
        "harness (turns on its infinity ability)" => me
            .filter(|&i| !g.perms[i].powered)
            .map(|i| {
                g.abilities_of(&g.perms[i])
                    .iter()
                    .filter(|a| matches!(a.cond, Cond::Harnessed))
                    .map(|a| engine_value(std::slice::from_ref(a)) / 0.6)
                    .sum()
            })
            .unwrap_or(0.0),
        // Worth it before our attack, when an opponent has a blocker to stop.
        // In our combat before blocks: what taking the defender's key blocker away gains.
        "can't block this turn" if g.in_combat => net_target(g, p).map_or(0.0, |x| x.1.min(8.0)),
        "can't block this turn" => {
            let attackers = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_creature() && !x.tapped && !x.sick)
                .count();
            let blockers = g
                .perms
                .iter()
                .any(|x| x.ctrl as usize != p && x.is_creature() && !x.tapped);
            if g.active == p && !g.in_combat && attackers > 0 && blockers {
                0.8
            } else {
                0.0
            }
        }
        "shuffles itself into its library" | "gives itself to an opponent" => {
            -me.map_or(1.0, |i| perm_value(g, i) * 0.6)
        }
        "ends the turn" => 0.0,
        // Regeneration: paid for when the creature would be destroyed
        // (`Game::regenerates`), not ahead of time.
        "regenerates" => 0.0,
        "spells cost less this turn" | "the next spell this turn is free" => 1.0,
        "attacks change until your next turn" => 1.5,
        // A land or artifact that becomes a creature: worth it to attack with this turn.
        "becomes a creature" => {
            let ready = me.is_some_and(|i| {
                let x = &g.perms[i];
                !x.is_creature() && !x.tapped && !x.sick
            });
            if ready && g.active == p && !g.in_combat {
                1.0
            } else {
                0.0
            }
        }
        // An ultimate: lasts the rest of the game.
        "you get an emblem" => 6.0,
        "gets +N/+N until your next turn" => 1.2,
        // The Kingpin of Crime: the extra damage from creatures tougher than they're strong.
        "assigns combat damage by toughness" => {
            let combat = g.in_combat;
            g.perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_creature() && (!combat || x.attacking))
                .map(|x| (x.t - x.p.max(0)).max(0) as f32 * 0.3)
                .sum()
        }
        // A 5/5 flier for an opponent.
        "an opponent creates a creature token" => -3.0,
        // "You draw two cards and lose 2 life" (Visions of Villainy): never at a life total
        // it would end.
        l if l.starts_with("you lose ") && l.ends_with(" life") => {
            let n: i32 = l["you lose ".len()..l.len() - " life".len()]
                .trim()
                .parse()
                .unwrap_or(1);
            if g.players[p].life <= n {
                -100.0
            } else {
                -0.15 * n as f32
            }
        }
        _ => {
            let e = Effect::Rule(label.to_string());
            note_catch_all(&e);
            effect_value(&e)
        }
    }
}

/// "Remove a counter from a creature you control. If you do, draw a card" (Mister Hyde's
/// second mode): the creature `p` would take the counter from, and what that costs (a
/// -1/-1 or stun counter is a gain), or `None` when no creature of theirs has a counter.
pub fn counter_to_remove(g: &Game, p: usize) -> Option<(usize, f32)> {
    (0..g.perms.len())
        .filter(|&i| g.perms[i].ctrl as usize == p && g.perms[i].is_creature())
        .filter_map(|i| {
            let x = &g.perms[i];
            if x.counters < 0 || x.stun > 0 {
                Some((i, -0.5))
            } else if x.other_counters > 0 {
                Some((i, 0.2))
            } else if x.counters > 0 {
                Some((i, 0.8 + 0.02 * perm_value(g, i).max(0.0)))
            } else {
                None
            }
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
}

/// A mode whose effects need a counter removed first ("remove a counter from a creature
/// you control. If you do, ..."): what paying costs, `None` if it can't be paid; 0 for other
/// modes.
pub fn mode_cost(g: &Game, p: usize, mode_text: &str) -> Option<f32> {
    if mode_text.contains("remove a counter from a creature you control. if you do") {
        counter_to_remove(g, p).map(|(_, c)| c)
    } else {
        Some(0.0)
    }
}

/// Value of an ability's effects for `p` now (modal: the best mode).
fn ability_now(g: &Game, p: usize, a: &SimAbility, src: Option<u32>) -> f32 {
    ability_now_with(g, p, a, src, false)
}

/// `ability_now`; with `floor`, one-for-one removal counts only targets worth a removal
/// card (`worth_removing`) - for a spell cast from the hand, which can wait for one.
fn ability_now_with(g: &Game, p: usize, a: &SimAbility, src: Option<u32>, floor: bool) -> f32 {
    if a.modal {
        let two = has!(a.text, "choose two");
        let mut v: Vec<f32> = a
            .mode_groups()
            .into_iter()
            .enumerate()
            .map(|(m, r)| {
                let (text, cr) = a.mode_text(m);
                // A mode with no legal target can't be chosen (CR 700.2a).
                let legal = g.effects_targets_exist(p, None, src, a, text, &a.effects[r.clone()]);
                match mode_cost(g, p, text).filter(|_| legal) {
                    Some(c) => {
                        a.effects[r]
                            .iter()
                            .map(|e| effect_now_with(g, p, e, text, src, cr, floor))
                            .sum::<f32>()
                            - c
                    }
                    None => -100.0,
                }
            })
            .collect();
        // (A triggered ability with no mode it can choose does nothing, CR 603.3c: Fateshaper
        // Aspirant and Giant-Sized Flying Ant are still worth their bodies.)
        let casts = matches!(a.trig, Trig::Spell | Trig::Activated { .. });
        if !casts && !v.is_empty() && v.iter().all(|x| *x <= -100.0) {
            return 0.0;
        }
        v.sort_by(|a, b| b.partial_cmp(a).unwrap());
        if any_number_of_modes(a) {
            // Every mode worth something (at least the best one).
            return v.first().copied().unwrap_or(0.0)
                + v.iter().skip(1).filter(|x| **x > 0.0).sum::<f32>();
        }
        v.iter().take(if two { 2 } else { 1 }).sum()
    } else {
        a.effects
            .iter()
            .map(|e| effect_now_with(g, p, e, &a.text, src, a.card_restr, floor))
            .sum()
    }
}

/// The modes a modal ability picks: the best one, or two (`used`: a bit per mode already
/// chosen, for "choose one that hasn't been chosen").
pub fn choose_modes(g: &Game, ctx: &Ctx, ab: &SimAbility, used: u32) -> Vec<usize> {
    // "Choose one. If this spell was cast using teamwork, choose both instead."
    if ctx.teamwork && has!(ab.text, "choose both instead") {
        return (0..ab.mode_groups().len()).collect();
    }
    let two = has!(ab.text, "choose two");
    let groups = ab.mode_groups();
    let mut v: Vec<(f32, usize)> = groups
        .iter()
        .enumerate()
        .filter(|(m, _)| *m >= 32 || used & (1 << m) == 0)
        .map(|(m, r)| {
            let (text, cr) = ab.mode_text(m);
            // A mode with no legal target can't be chosen (CR 700.2a).
            let legal = g.effects_targets_exist(
                ctx.ctrl,
                ctx.card,
                ctx.src,
                ab,
                text,
                &ab.effects[r.clone()],
            );
            // "... if you control a creature with power 4 or greater": nothing otherwise.
            let legal = legal && g.mode_condition_holds(ctx.ctrl, text);
            let val = match mode_cost(g, ctx.ctrl, text).filter(|_| legal) {
                Some(c) => {
                    ab.effects[r.clone()]
                        .iter()
                        .map(|e| effect_now(g, ctx.ctrl, e, text, ctx.src, cr))
                        .sum::<f32>()
                        - c
                }
                None => -100.0,
            };
            // A target only on the wrong side (Charge the Sanctum's "target creature gets +2/+0"
            // with no creature of ours): worse than a mode that does nothing.
            let useful = !legal || {
                let outer = g.ext.wanted_side.replace(true);
                let ok = g.effects_targets_exist(ctx.ctrl, ctx.card, ctx.src, ab, text, &ab.effects[r.clone()]);
                g.ext.wanted_side.set(outer);
                ok
            };
            let val = if useful { val } else { val.min(0.0) - 0.5 };
            (val, m)
        })
        .collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    // "Choose one or both" / "one or more" (Decoy Ploy, Pinecone Strike): the best mode and
    // every other one that does something.
    // (Captain James T. Kirk: "choose one. If you have no cards in hand, choose one or more".)
    // (Cast to counter a spell: `respond_to_spell` counters it, that mode comes first.)
    if two && g.ext.later.countering {
        let counters = |m: &usize| ab.effects[groups[*m].clone()].contains(&Effect::CounterSpell);
        if let Some(m) = (0..groups.len()).find(counters) {
            let other = v.iter().find(|x| x.1 != m && x.0 > -100.0).map(|x| x.1);
            return std::iter::once(m).chain(other).collect();
        }
    }
    let empty_hand = has_empty_hand_modes(ab) && !g.players[ctx.ctrl].hand.is_empty();
    let any_number = any_number_of_modes(ab) && !empty_hand;
    // "Choose up to X —" (The Ruinous Wrecking Crew): up to X different modes, each only
    // if it does something.
    if has!(ab.text, "choose up to x") {
        let x = ctx.x.or(g.cur_x).unwrap_or(1).max(0) as usize;
        return v
            .into_iter()
            .take(x)
            .filter(|(val, _)| *val > 0.0)
            .map(|(_, m)| m)
            .collect();
    }
    let chosen: Vec<usize> = v
        .into_iter()
        .enumerate()
        .take_while(|(k, (val, _))| *k < if two { 2 } else { 1 } || any_number && *val > 0.0)
        .map(|(_, (_, m))| m)
        .collect();
    chosen
}

/// "Choose one or both" / "choose one or more": any number of the modes, at least one.
pub(crate) fn has_empty_hand_modes(a: &SimAbility) -> bool {
    a.text.contains("choose one. if you have no cards in hand, choose one or more instead")
}

fn any_number_of_modes(a: &SimAbility) -> bool {
    [
        "choose one or both",
        "choose one or more",
        "choose any number",
    ]
    .iter()
    .any(|w| a.text.contains(w))
}

pub fn wants_optional(g: &Game, ctx: &Ctx, ab: &SimAbility) -> bool {
    let t = ab.text.as_str();
    if t.contains("you may sacrifice") {
        return fodder(g, ctx.ctrl, T_CREATURE | T_ARTIFACT, ctx.src.unwrap_or(0)).is_some();
    }
    if t.contains("you may discard your hand. draw x cards") && exp_on(g, ctx.ctrl, exp::WHEEL_HAND)
    {
        let pl = &g.players[ctx.ctrl];
        let n = pl.hand.len();
        // (Balin doubles nothing, but a draw-doubler would: count what is really drawn.)
        if n < 2 || (n as i32) << g.draw_doublers(ctx.ctrl) > pl.library.len() as i32 - 6 {
            return false;
        }
        let lands_next = g
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == ctx.ctrl && x.is(T_LAND))
            .count() as u32
            + 1;
        let useful = pl
            .hand
            .iter()
            .filter(|&&c| {
                let k = &pl.cards[c as usize];
                !k.is(T_LAND) && k.mv as u32 <= lands_next
            })
            .count();
        return useful * 2 <= n;
    }
    if t.contains("you may discard") {
        return g.players[ctx.ctrl].hand.len() >= 2;
    }
    if t.contains("you may pay") {
        return g.players[ctx.ctrl].life > 10 || !t.contains("life");
    }
    if let Some(ok) = may_draw_x(g, ctx, t) {
        return ok;
    }
    ability_now(g, ctx.ctrl, ab, ctx.src) >= 0.0
}

/// `exp::MAY_DRAW_X`: "you may draw X cards ... If you do, discard two cards" at the X it is
/// now; `None` when the rule is off or the text is something else.
fn may_draw_x(g: &Game, ctx: &Ctx, t: &str) -> Option<bool> {
    if !(t.contains("you may draw x cards")
        && t.contains("if you do, discard two cards")
        && exp_on(g, ctx.ctrl, exp::MAY_DRAW_X))
    {
        return None;
    }
    let pl = &g.players[ctx.ctrl];
    let x =
        g.x_value(ctx, &crate::abilities::Amount { n: 3, x: true }) << g.draw_doublers(ctx.ctrl);
    let lands = pl
        .hand
        .iter()
        .filter(|&&c| pl.cards[c as usize].is(T_LAND))
        .count();
    Some(x <= pl.library.len() as i32 - 3 && (x >= 3 || x == 2 && lands >= 2))
}

/// Is paying a cost while an ability resolves ("you may sacrifice another creature. If you
/// do, ...") worth what it gets?
pub fn wants_to_pay(g: &Game, ctx: &Ctx, ab: &SimAbility, pc: &PayCost) -> bool {
    if let Some(ok) = may_draw_x(g, ctx, ab.text.as_str()) {
        return ok;
    }
    let p = ctx.ctrl;
    let mut gain: f32 = ab
        .effects
        .iter()
        .skip(pc.first as usize)
        .map(|e| effect_now(g, p, e, &ab.text, ctx.src, ab.card_restr))
        .sum();
    // "Create a token that's a copy of it" about the permanent that just entered (Ultron):
    // worth that permanent, plus a 2/2 body when "it becomes a 2/2 ... creature".
    if has!(ab.text, "copy of it") {
        if let Some(i) = ctx
            .subject
            .filter(|&s| Some(s) != ctx.src)
            .and_then(|s| g.idx(s))
        {
            let body = if !g.perms[i].is_creature() && has!(ab.text, "it becomes a 2/2") {
                2.0
            } else {
                0.0
            };
            gain = gain.max(perm_value(g, i) + body);
        }
    }
    match pay_price(g, p, ctx.src, pc) {
        Some(None) => gain >= 0.0,
        Some(Some(price)) => gain > price,
        None => false,
    }
}

/// "Each player may discard their hand and draw seven cards" (Arc of Fortune): does player
/// `p` take the new seven? Its caster always does (it chose to cast it); another player when
/// seven new cards are clearly more than what they hold - four or fewer cards in hand.
pub fn wheels(g: &Game, p: usize, caster: usize) -> bool {
    p == caster || g.players[p].hand.len() <= 4
}

/// "You may pay any amount of life. If you do, draw that many cards" (Necrodominance):
/// enough to refill the hand to the maximum of five (a sixth card would be discarded in the
/// cleanup step: a life paid for nothing), keeping a cushion of life that grows with the
/// life the opponents' boards threaten (0: pay nothing).
pub fn life_amount(g: &Game, p: usize) -> i32 {
    let pl = &g.players[p];
    let threat: i32 = g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize != p && x.is_creature())
        .map(|x| x.p.max(0) as i32)
        .sum();
    let cushion = 10 + threat / 2;
    let want = 5 - pl.hand.len() as i32;
    want.min(pl.life - cushion).clamp(0, 5)
}

/// What paying a resolving ability's cost would cost `p` (None: can't pay; Some(None):
/// costs nothing worth counting).
fn pay_price(g: &Game, p: usize, src_id: Option<u32>, pc: &PayCost) -> Option<Option<f32>> {
    let src = src_id.unwrap_or(u32::MAX);
    let pl = &g.players[p];
    let price = match &pc.cost {
        ResCost::Free | ResCost::SacrificeSelf | ResCost::ExileSelf | ResCost::ExileNamed(_) => {
            return Some(None);
        }
        // "You may tap him": only while untapped (weighed as free, as before).
        ResCost::TapSelf => {
            return g
                .perms
                .iter()
                .any(|x| x.id == src && !x.tapped)
                .then_some(None);
        }
        ResCost::Sacrifice { types, other } => {
            perm_value(
                g,
                fodder(g, p, *types, if *other { src } else { u32::MAX })?,
            ) * 0.8
        }
        ResCost::SacrificeOrDiscard(types, nonland) => {
            match g.sac_or_discard(p, fodder(g, p, *types, src), *nonland)? {
                Ok(i) => perm_value(g, i) * 0.8,
                Err(h) => card_worth(g, p, &pl.cards[pl.hand[h] as usize]).max(1.0),
            }
        }
        ResCost::Mana(m) => {
            if !g.can_pay(p, m) {
                return None;
            }
            let flat = m.total() as f32 * 0.3;
            // In our own combat the mana may be what the post-combat plan casts.
            if g.in_combat && g.active == p {
                flat.max(post_combat_loss(g, p, m.total()))
            } else {
                flat
            }
        }
        ResCost::Life(n) => {
            if pl.life <= *n as i32 + 5 {
                return None;
            }
            *n as f32 * if pl.life < 15 { 0.3 } else { 0.1 }
        }
        ResCost::LifeAny => {
            let n = life_amount(g, p);
            if n <= 0 {
                return None;
            }
            n as f32 * if pl.life < 15 { 0.3 } else { 0.1 }
        }
        ResCost::Discard => {
            if pl.hand.is_empty() {
                return None;
            }
            discard_choice(g, p)
                .map(|h| card_worth(g, p, &pl.cards[pl.hand[h] as usize]) * 0.5)
                .unwrap_or(1.0)
        }
        ResCost::RemoveCounter { plus } => {
            let x = src_id.and_then(|id| g.idx(id)).map(|i| &g.perms[i])?;
            if *plus {
                // Not the last counter keeping it alive.
                if x.counters < 1 || x.t <= 1 {
                    return None;
                }
                0.8
            } else {
                if x.other_counters < 1 {
                    return None;
                }
                0.0
            }
        }
    };
    Some(Some(price))
}

/// What casting a spell is worth to `p` right now.
pub(crate) fn spell_value(g: &Game, p: usize, idx: u16, back: bool, commander: bool) -> f32 {
    spell_value_of(g, p, (p as u8, idx), back, commander)
}

/// `spell_value` of a card in anyone's list (a stolen creature's prepare spell).
fn spell_value_of(g: &Game, p: usize, card: CardRef, back: bool, commander: bool) -> f32 {
    let c = g.card(card);
    if is_reactive_only(c) && !back {
        return 0.0;
    }
    // (Experiment) a protection spell waits for something to protect from.
    if !back && is_protection(c) && exp_on(g, p, exp::PROTECT_FIT) {
        return 0.0;
    }
    if !back && regrets(g, p, c) {
        return -1000.0;
    }
    let mut v = 0.0;
    let permanent = !back && c.is_permanent();
    if permanent {
        if c.is(T_CREATURE) {
            v += c.power.max(0) as f32
                + 0.6 * c.toughness.max(0) as f32
                + kw_value(c.kw, c.power.max(0) as f32);
            // Behind on board: bodies matter more.
            let mine = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_creature())
                .count();
            let theirs = g
                .opponents(p)
                .iter()
                .map(|&o| {
                    g.perms
                        .iter()
                        .filter(|x| x.ctrl as usize == o && x.is_creature())
                        .count()
                })
                .max()
                .unwrap_or(0);
            if mine < theirs {
                v += 1.0;
            }
        }
        if c.is(T_PLANESWALKER) {
            v += 2.5 + c.loyalty as f32 * 0.5;
        }
        v += engine_value(&c.abilities);
        // `exp::DRAW_ENGINE_DECK`: a hand refill every turn against the library left.
        if exp_on(g, p, exp::DRAW_ENGINE_DECK)
            && c.abilities.iter().any(|a| {
                matches!(a.trig, Trig::Phase { .. })
                    && has!(a.text, "draw cards equal to the difference")
            })
        {
            let pl = &g.players[p];
            let per_turn = (10 - pl.hand.len().saturating_sub(1) as i32).max(4) as f32
                * (1u32 << g.draw_doublers(p)) as f32;
            let runway = pl.library.len() as f32 / per_turn;
            if runway < 4.0 {
                v -= (4.0 - runway) * 4.0;
            }
        }
        // (Experiment) doubled creature damage: what our creatures' power adds, in place of
        // the static's flat rating.
        if exp_on(g, p, exp::DOUBLE_DAMAGE_VALUE) {
            for a in c.abilities.iter().filter(|a| {
                matches!(a.trig, Trig::Static)
                    && has!(a.text, "if a creature you control would deal damage")
                    && has!(a.text, "double")
            }) {
                let power: i32 = g
                    .perms
                    .iter()
                    .filter(|x| x.ctrl as usize == p && x.is_creature())
                    .map(|x| x.p.max(0) as i32)
                    .sum();
                v += 0.4 * power as f32 - engine_value(std::slice::from_ref(a));
            }
        }
        // (Experiment) "when this dies": half its effect.
        if exp_on(g, p, exp::DIES_VALUE) {
            for a in c.abilities.iter().filter(|a| matches!(a.trig, Trig::Dies)) {
                v += 0.5 * a.effects.iter().map(effect_value).sum::<f32>();
            }
        }
        // An X permanent planned at an X (`x_variants`): "enters with X +1/+1 counters"
        // was counted at the typical 3 above; each counter more or less is a point of power
        // and of toughness (as a body is valued).
        let planned_x = g.ext.value_x.get().filter(|_| c.cost.x);
        if let Some(x) = planned_x {
            if c.abilities.iter().any(|a| {
                matches!(a.trig, Trig::Static) && has!(a.text, "enters with x +1/+1 counter")
            }) {
                v += 1.6 * (x as f32 - 3.0);
            }
        }
        // Abilities about Equipment (Ronin's mana for Equipment, "sacrifice an Equipment
        // attached to ~") do nothing for a player without any.
        let no_gear =
            true && c.abilities.iter().any(|a| has!(a.text, "equipment")) && !has_equipment(g, p);
        if no_gear {
            for a in c.abilities.iter().filter(|a| has!(a.text, "equipment")) {
                v -= engine_value(std::slice::from_ref(a));
            }
        }
        if c.mana_ability && !c.is(T_LAND) && !(no_gear && c.spend_only.is_some()) {
            v += if g.round <= 5 { 3.0 } else { 1.2 };
        }
        // "Creatures can't attack you unless their controller pays {2} for each" (Propaganda):
        // its effect lives outside the ability list (`SimCard::attack_tax`).
        if let Some((_, cond)) = &c.attack_tax {
            let now = if g.cond_holds(cond, p, None) {
                1.0
            } else {
                0.4
            };
            v += now * attack_tax_value(g, p, attack_tax_rate(g, p, c, true));
        }
        if c.is(T_EQUIPMENT) {
            let has_creature = g
                .perms
                .iter()
                .any(|x| x.ctrl as usize == p && x.is_creature());
            v += if has_creature { 1.0 } else { 0.3 };
        }
        if c.is(T_AURA) {
            if aura_target(g, p, card).is_none() {
                return 0.0;
            }
            if c.harmful_aura {
                if let Some(t) = aura_target(g, p, card) {
                    v += if steals_attached(c).is_some() {
                        // Theirs becomes ours: as a lasting `GainControl` is valued.
                        perm_value(g, t) * weight(g, p, g.perms[t].ctrl as usize) * 0.8 * 1.6
                    } else {
                        perm_value(g, t) * 0.8
                    };
                }
            }
        }
        // "When ~ enters, if it was kicked, ...": only when the kicker can be paid too (as a
        // kicked spell is valued below, and as `cast_opts` kicks). Counted always, a
        // Nullpriest of Oblivion cast for two mana was valued with its reanimation.
        let kick_ok = !g.ext.value_plain.get()
            && (c
                .kicker
                .is_some_and(|k| g.mana_available(p) >= c.cost.total() + k.total())
                || (tuned!("MSH_KICKED_ETB_AFFORDABLE", 1.0) == 0.0
                    || exp_on(g, p, exp::OLD_RATINGS)));
        for a in c
            .abilities
            .iter()
            .filter(|a| matches!(a.trig, Trig::Enters))
        {
            if g.cond_holds(&a.cond, p, None)
                || matches!(a.cond, Cond::Teamwork | Cond::Gift | Cond::Chance(_))
                || a.cond == Cond::Kicked && kick_ok
            {
                // "When ~ enters, it deals X damage" (Ajani's Anguish): at the planned X.
                let at_x;
                let a = match planned_x {
                    Some(x) => {
                        let mut c = a.clone();
                        for e in c.effects.iter_mut() {
                            crate::abilities::set_x(e, x, &a.text);
                        }
                        at_x = c;
                        &at_x
                    }
                    None => a,
                };
                // (What its text counts includes the card itself, once it has entered.)
                let outer = g.ext.value_card.replace(Some(card));
                let now = ability_now(g, p, a, None);
                g.ext.value_card.set(outer);
                // A cost paid as it resolves: counted only if it would be paid.
                v += match &a.pay {
                    Some(pc) => match pay_price(g, p, None, pc) {
                        Some(None) => now.max(0.0),
                        Some(Some(price)) if now > price => now - price,
                        _ => 0.0,
                    },
                    None => now,
                };
            }
        }
        // A Saga's chapters: the first happens now, the others one turn apart.
        if c.is(T_SAGA) {
            v += saga_value(g, p, &c.abilities, 0);
        }
        if commander {
            v += 1.5;
        }
        // A second copy of a legend we control (or of our commander, which the deck may also
        // hold while the league isn't singleton): the legend rule puts the one in play into
        // the graveyard, so only what the new one adds is gained (its arrival, mostly).
        if c.is(T_LEGENDARY) {
            if let Some(old) = g.perms.iter().position(|x| {
                x.ctrl as usize == p
                    && x.tok == Tok::None
                    && x.card.is_some_and(|r| g.card(r).name == c.name)
            }) {
                v -= perm_value(g, old);
            }
        }
    } else if !back && copies_x_times(c) {
        // "Copy it X times" (Photon Blast Barrage): what the mana's instances kill.
        let spare = g.mana_available(p).saturating_sub(c.cost.total());
        v += barrage_plan(g, p, c, spare + 1).1;
    } else {
        for a in spell_abilities(c, back)
            .iter()
            .filter(|a| matches!(a.trig, Trig::Spell))
        {
            let ok = match &a.cond {
                Cond::Teamwork => c
                    .teamwork
                    .is_some_and(|n| !teamwork_tappers(g, p, n as i16).is_empty()),
                Cond::Gift => c.gift,
                Cond::CastFromGraveyard => false,
                Cond::Kicked => {
                    !g.ext.value_plain.get()
                        && c.kicker
                            .is_some_and(|k| g.mana_available(p) >= c.cost.total() + k.total())
                        && spare_for_kicker(g, p, c)
                }
                // "If this spell was kicked, ... instead": not both halves (Rite of
                // Replication counted six copies).
                Cond::Not(inner)
                    if **inner == Cond::Kicked
                        && (tuned!("MSH_KICKED_ETB_AFFORDABLE", 1.0) != 0.0
                            && !exp_on(g, p, exp::OLD_RATINGS)) =>
                {
                    g.ext.value_plain.get()
                        || !c
                            .kicker
                            .is_some_and(|k| g.mana_available(p) >= c.cost.total() + k.total())
                }
                other => g.cond_holds(other, p, None),
            };
            if ok {
                // Removal waits for a target worth the card - one whose ward can be paid
                // after casting it.
                let outer = g.ext.ward_extra.replace(c.cost.total());
                // An X spell valued at the X it would be cast with (`x_variants`).
                match g.ext.value_x.get().filter(|_| c.cost.x) {
                    Some(x) => {
                        let mut at_x = a.clone();
                        for e in at_x.effects.iter_mut() {
                            crate::abilities::set_x(e, x, &a.text);
                        }
                        v += ability_now_with(g, p, &at_x, None, true);
                    }
                    // Cast for its overload cost (as `cast_opts` does when the mana is
                    // there): "target" reads "each" (Vandalblast: every artifact the
                    // opponents control, not the best one).
                    None if !g.ext.value_plain.get()
                        && c.overload
                            .is_some_and(|ov| g.mana_available(p) >= ov.total())
                        && (tuned!("MSH_OVERLOAD_MASS", 1.0) != 0.0
                            && !exp_on(g, p, exp::OLD_RATINGS)) =>
                    {
                        let mut each = a.clone();
                        each.text = each.text.replace("target", "each").into();
                        for e in each.effects.iter_mut() {
                            match e {
                                Effect::Destroy(t)
                                | Effect::Bounce(t)
                                | Effect::Exile { target: t, .. }
                                | Effect::Damage { to: t, .. }
                                | Effect::Shrink { to: t, .. } => t.mass = true,
                                _ => {}
                            }
                        }
                        v += ability_now_with(g, p, &each, None, true);
                    }
                    None => v += ability_now_with(g, p, a, None, true),
                }
                g.ext.ward_extra.set(outer);
            }
        }
        // Card advantage aside, a sorcery that does nothing now waits.
    }
    // "As an additional cost to cast this spell, sacrifice a creature / discard a card".
    let extra = if back {
        c.back.as_ref().and_then(|b| b.extra_cost.as_ref())
    } else {
        c.extra_cost.as_ref()
    };
    if let Some(e) = extra {
        match g.extra_payment(p, e, &c.cost, true) {
            Some(ExtraPay::Sacrifice(id)) => {
                v -= g.idx(id).map(|i| sac_cost_value(g, i)).unwrap_or(0.0);
            }
            Some(ExtraPay::Discard) => v -= 1.0,
            Some(_) => {}
            None => return 0.0,
        }
    }
    v
}

/// What a tax of `n` mana per creature attacking `p` (Propaganda) is worth to `p`: the
/// damage it turns away each turn - every opponent's creatures, a creature turned away for
/// up to `n + 1` of its power (a bigger one is worth paying for), times the share of that
/// opponent's attacks that would come at `p` (how much it wants to hurt `p` among its own
/// opponents, `weight`) - at 0.3 a point of life (as `GainLife` values it when life is
/// short) over the ~5 turns a game has left when Propaganda comes down (1.5 a point turned
/// away each turn), more at low life, plus the creatures still to come.
/// Without it the card was worth nothing to the AI and never cast (game logs: 0 casts in
/// 93 games that drew it). Measured, one seat changed (16,000 paired games, the base Thanos
/// build with Propaganda for a creature): +4.0 win-rate points at 0.9 a point, +5.3 at 1.8,
/// +2.7 at 0.3; with it in play the share of opponents' attackers sent at us fell from 38%
/// to 22%.
/// The mana an attack-tax card of `p`'s asks for each attacker: its printed number, or for
/// "{X}, where X is the number of enchantments you control" (Sphere of Safety) that count -
/// with the card itself when it is still to be cast (`cast`) and is an enchantment.
pub(crate) fn attack_tax_rate(g: &Game, p: usize, c: &SimCard, cast: bool) -> u32 {
    let Some((n, _)) = &c.attack_tax else {
        return 0;
    };
    if c.attack_tax_how & super::compile::TAX_PER_ENCHANTMENT == 0 {
        return *n as u32;
    }
    let mine = g
        .perms
        .iter()
        .filter(|y| y.ctrl as usize == p && y.is(T_ENCHANTMENT))
        .count() as u32;
    *n as u32 * (mine + (cast && c.is(T_ENCHANTMENT)) as u32)
}

pub(crate) fn attack_tax_value(g: &Game, p: usize, n: u32) -> f32 {
    let mut turned_away = 0.0;
    for o in g.opponents(p) {
        let power: i32 = g
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == o && x.is_creature() && !x.has(DEFENDER))
            .map(|x| (x.p.max(0) as i32).min(n as i32 + 1))
            .sum();
        if power == 0 {
            continue;
        }
        let total: f32 = g.opponents(o).iter().map(|&q| weight(g, o, q)).sum();
        if total > 0.0 {
            turned_away += power as f32 * weight(g, o, p) / total;
        }
    }
    let low = if g.players[p].life <= 12 { 1.5 } else { 1.0 };
    1.0 + 1.5 * turned_away * low
}

/// "When you cast this spell, copy it X times."
pub fn copies_x_times(c: &SimCard) -> bool {
    c.abilities
        .iter()
        .any(|a| matches!(a.trig, Trig::Spell) && has!(a.text, "copy it x times"))
}

/// For a "deals N damage to target creature" spell copied X times (Photon Blast Barrage):
/// the opponents' creatures its `budget` instances kill - one instance for each that N
/// kills, several on a tougher one - best value per instance first, and what they're worth.
/// Each creature's id is listed once per instance it takes (`GameExtra::barrage`).
pub fn barrage_plan(g: &Game, p: usize, c: &SimCard, budget: u32) -> (Vec<u32>, f32) {
    let Some(n) = c
        .abilities
        .iter()
        .filter(|a| matches!(a.trig, Trig::Spell) && !has!(a.text, "copy it"))
        .flat_map(|a| a.effects.iter())
        .find_map(|e| match e {
            Effect::Damage { amount, .. } => Some(amount.n.max(1) as i16),
            _ => None,
        })
    else {
        return (Vec::new(), 0.0);
    };
    let mut cands: Vec<(f32, u32, u32)> = g
        .perms
        .iter()
        .enumerate()
        .filter(|(_, x)| {
            // (Not a creature with ward: each instance would pay it again.)
            x.ctrl as usize != p
                && x.is_creature()
                && !x.has(INDESTRUCTIBLE | HEXPROOF | SHROUD)
                && x.ward == 0
                && x.card
                    .is_none_or(|r| g.card(r).ward_cost == WardCost::default())
        })
        .map(|(i, x)| {
            let need = ((x.t - x.damage).max(1) as u32).div_ceil(n as u32);
            let v =
                perm_value(g, i) * weight(g, p, x.ctrl as usize) * 0.8 * removal_discount(g, p, i);
            (v, need, x.id)
        })
        // Worth a mana or so for each instance it takes.
        .filter(|&(v, need, _)| v >= 0.35 * need as f32)
        .collect();
    cands.sort_by(|a, b| (b.0 / b.1 as f32).total_cmp(&(a.0 / a.1 as f32)));
    let mut left = budget;
    let mut plan = Vec::new();
    let mut total = 0.0;
    for (v, need, id) in cands {
        if need <= left {
            left -= need;
            total += v;
            plan.extend(std::iter::repeat_n(id, need as usize));
        }
    }
    (plan, total)
}

/// The X for a "copy it X times" spell: enough copies for the creatures worth killing
/// (`barrage_plan`), no more than `spare` mana pays for.
pub fn copies_x(g: &Game, p: usize, c: &SimCard, spare: u32) -> u32 {
    (barrage_plan(g, p, c, spare + 1).0.len() as u32).saturating_sub(1)
}

/// What a Saga's chapters after the `done` first ones are worth to `p`: the next one at what
/// it would do now when it's chapter I (it triggers as the Saga enters), the later ones at
/// their usual worth, less for each turn they're away.
fn saga_value(g: &Game, p: usize, abilities: &[SimAbility], done: i16) -> f32 {
    abilities
        .iter()
        .filter_map(|a| match a.trig {
            Trig::Chapter(n) if n as i16 > done => Some((n, a)),
            _ => None,
        })
        .map(|(n, a)| {
            if n == 1 {
                // (The chapter happens whether it helps or not. Everything phasing out, our
                // own first of all, is the one chapter that can cost this much.)
                let phases = a.effects.iter().any(|e| matches!(e, Effect::Rule(l) if l == super::later::PHASE_OUT));
                ability_now(g, p, a, None).max(if phases { f32::MIN } else { 0.0 })
            } else {
                let e: f32 = a.effects.iter().map(effect_value).sum();
                e * 0.8f32.powi(n as i32 - 1 - done as i32)
            }
        })
        .sum()
}

/// Does `p` have an Equipment on the battlefield, in hand or in its library?
fn has_equipment(g: &Game, p: usize) -> bool {
    let pl = &g.players[p];
    g.perms
        .iter()
        .any(|x| x.ctrl as usize == p && x.is(T_EQUIPMENT))
        || pl
            .hand
            .iter()
            .chain(pl.library.ask(Question::Equipment))
            .any(|&k| pl.cards[k as usize].is(T_EQUIPMENT))
}

/// Value of keeping a reactive card ready, and its cost.
fn reactive_value(g: &Game, p: usize, c: &SimCard) -> f32 {
    let opp_power: i32 = g
        .opponents(p)
        .iter()
        .map(|&o| {
            g.perms
                .iter()
                .filter(|x| x.ctrl as usize == o && x.is_creature())
                .map(|x| x.p.max(0) as i32)
                .sum::<i32>()
        })
        .max()
        .unwrap_or(0);
    // Early on, opponents cast little worth an answer: developing the board matters more.
    let stage = (0.8 + 0.4 * g.round as f32).min(4.0);
    if is_counter(c) {
        stage
    } else if is_instant_removal(c) {
        if opp_power > 0 { stage.min(3.5) } else { 1.0 }
    } else if is_fog(c) {
        if opp_power * 2 >= g.players[p].life {
            4.0
        } else {
            1.0
        }
    } else if c.is(T_CREATURE) && has_flash(g, p, c) {
        c.value * 0.8
    } else if is_protection(c) {
        // (Experiment) held for an answer it fits, not spent at the end of a turn.
        if exp_on(g, p, exp::PROTECT_FIT) {
            0.0
        } else {
            2.0
        }
    } else if is_trick(c) {
        1.5
    } else {
        0.0
    }
}

// ------------------------------------------------------------ main phase

#[derive(Debug, Clone, Copy)]
pub(crate) enum Act {
    Cast(Src, CastOpts),
    Activate(u32, usize),
    /// An ability of a card in the graveyard: (graveyard slot, ability).
    ActivateGy(usize, usize),
    Equip(u32, u32),
    Cycle(usize),
    /// An ability of a card in hand that works from there: (hand slot, ability).
    ActivateHand(usize, usize),
    /// An exiled card's ability to copy it, for a card from hand: (its place in
    /// `Later::copied_from_exile`).
    CopyExiled(usize),
}

/// Value of the best set of spells (value, mana, colours needed) castable with `budget` mana
/// of colours `have`.
fn spells_worth(spells: &[(f32, u32, u8)], budget: u32, have: u8) -> f32 {
    let each: Vec<[(f32, u32, u8); 1]> = spells.iter().map(|&s| [s]).collect();
    ways_worth(&each, budget, have)
}

/// The same with several ways to do each thing, at most one of which is done.
fn ways_worth<W: AsRef<[(f32, u32, u8)]>>(things: &[W], budget: u32, have: u8) -> f32 {
    let b = budget.min(20) as usize;
    let mut dp = vec![0.0f32; b + 1];
    for ways in things {
        // (From the most mana down: what is read below `m` is still without this thing.)
        for m in (0..=b).rev() {
            let done = ways
                .as_ref()
                .iter()
                .filter(|w| w.2 & !have == 0 && w.1 as usize <= m)
                .map(|w| dp[m - w.1 as usize] + w.0)
                .fold(dp[m], f32::max);
            dp[m] = done;
        }
    }
    dp[b]
}

/// Would this land from `p`'s hand give no mana the turn it is played? ("Enters tapped unless
/// you control a planeswalker" as the table stands; a land that only fetches a tapped one.)
fn land_comes_tapped(g: &Game, p: usize, c: &SimCard) -> bool {
    if g.controls_static(p, None, |t| has!(t, "lands you control enter untapped")) {
        return c.produces == 0;
    }
    match &c.enters_tapped_unless {
        // ("Two or more other lands" is stored as three, this one among them: it isn't here yet.)
        Some(Cond::ControlLands(n)) => {
            let out = g.perms.iter().filter(|x| x.ctrl as usize == p && x.is(T_LAND)).count();
            return out + 1 < *n as usize;
        }
        Some(cond) => return !g.cond_holds(cond, p, None),
        None => {}
    }
    if c.behold_untapped && g.cond_holds(&Cond::CanBeholdJace, p, None) {
        return false;
    }
    c.enters_tapped || c.produces == 0
}

/// `exp::TAPPED_LAND_TIMING`: what `p` could spend mana on this turn (value, mana, colours):
/// spells, a creature with its power-up at once, power-ups and other paid abilities on the
/// battlefield, and counterspells to hold. Only one of each inner list can be done (a creature
/// alone, or with its power-up).
fn mana_uses(g: &Game, p: usize) -> Vec<smallvec::SmallVec<[(f32, u32, u8); 2]>> {
    let pl = &g.players[p];
    let mut uses = Vec::new();
    let mut spell = |src: Src, idx: u16, commander: bool| {
        let c = &pl.cards[idx as usize];
        let Some(cost) = g.cast_cost(p, src, CastOpts::default()) else { return };
        let v = if is_reactive_only(c) {
            reactive_value(g, p, c) * 0.5
        } else {
            // (Instants and flash spells as the main phase values them: they wait.)
            let waits = c.kw & FLASH != 0 || c.is(T_INSTANT);
            spell_value(g, p, idx, false, commander) * if waits { 0.6 } else { 1.0 }
        };
        let mut ways = smallvec::smallvec![(v, cost.total(), pip_mask(&cost))];
        for a in &c.abilities {
            if let Trig::PowerUp(full) = &a.trig {
                let pu = powerup_cost_on_entry(g, p, c, full);
                let worth = ability_now(g, p, a, None).max(0.0);
                ways.push((v + worth, cost.total() + pu.total(), pip_mask(&cost) | pip_mask(&pu)));
            }
        }
        uses.push(ways);
    };
    for (h, &idx) in pl.hand.iter().enumerate() {
        if !pl.cards[idx as usize].is(T_LAND) {
            spell(Src::Hand(h), idx, false);
        }
    }
    for (k, &(idx, _)) in pl.command.iter().enumerate() {
        spell(Src::Command(k), idx, true);
    }
    for x in g.perms.iter().filter(|x| x.ctrl as usize == p) {
        for a in g.abilities_of(x).iter() {
            let cost = match &a.trig {
                Trig::PowerUp(full) if !x.powered => full,
                // (Not a land's own ability: it costs that land's mana as well.)
                Trig::Activated { cost, sac_self: false, sac_other: false, discard: false, .. }
                    if cost.total() > 0 && !x.is(T_LAND) && !mana_only(a) => cost,
                _ => continue,
            };
            let worth = ability_now(g, p, a, Some(x.id));
            uses.push(smallvec::smallvec![(worth, cost.total(), pip_mask(cost))]);
        }
    }
    uses
}

/// Lands (`exp::TAPPED_LAND_TIMING`). If one more mana, or one more colour, gets more done
/// this turn, the land that gets the most done. If not, a land that enters tapped: it costs
/// nothing now, and the untapped one is kept for a turn that needs it, even when the untapped
/// one brings the missing colour (it still brings it next turn, ready to use).
fn choose_land(g: &Game, p: usize) -> Option<usize> {
    if !exp_on(g, p, exp::TAPPED_LAND_TIMING) {
        return choose_land_colours_first(g, p);
    }
    let pl = &g.players[p];
    let lands: Vec<(usize, bool)> = (0..pl.hand.len())
        .map(|h| (h, &pl.cards[pl.hand[h] as usize]))
        .filter(|(_, c)| c.is(T_LAND))
        .map(|(h, c)| (h, land_comes_tapped(g, p, c)))
        .collect();
    if lands.len() <= 1 {
        return lands.first().map(|l| l.0);
    }
    let _sources = g.ext.sources_memo.scope();
    let missing = missing_colors(g, p);
    let colours = |h: usize| {
        let made = pl.cards[pl.hand[h] as usize].produces;
        (made & missing).count_ones() * 10 + made.count_ones()
    };
    let mut gain = vec![0.0f32; lands.len()];
    if lands.iter().any(|l| !l.1) {
        let mana = g.mana_available(p);
        let have = g.sources(p).iter().fold(0u8, |m, s| m | s.1);
        let uses = mana_uses(g, p);
        // Untapped rocks to cast first: (mana they cost, mana they give back at once).
        let rocks: Vec<(u32, u32)> = pl
            .hand
            .iter()
            .enumerate()
            .filter(|&(_, &i)| {
                let c = &pl.cards[i as usize];
                c.is(T_ARTIFACT)
                    && !c.is(T_CREATURE | T_LAND)
                    && c.mana_ability
                    && c.mana_count.is_none()
                    && !c.enters_tapped
            })
            .filter_map(|(h, &i)| {
                let cost = g.cast_cost(p, Src::Hand(h), CastOpts::default())?.total();
                let gives = pl.cards[i as usize].mana_amount as u32;
                (gives > cost).then_some((cost, gives))
            })
            .collect();
        let worth = |mut mana: u32, have: u8| {
            // (A rock that makes more than it costs, Sol Ring: its mana counts too.)
            for &(cost, gives) in &rocks {
                if cost <= mana {
                    mana += gives;
                }
            }
            ways_worth(&uses, mana, have)
        };
        let now = worth(mana, have);
        for (k, &(h, tapped)) in lands.iter().enumerate() {
            if !tapped {
                let c = &pl.cards[pl.hand[h] as usize];
                gain[k] = worth(mana + c.mana_amount.max(1) as u32, have | c.produces) - now;
            }
        }
    }
    let best = gain.iter().copied().fold(0.0, f32::max);
    let busy = best > 0.3;
    (0..lands.len())
        .filter(|&k| !busy || gain[k] >= best - 0.3)
        .max_by_key(|&k| (!busy && lands[k].1, colours(lands[k].0)))
        .map(|k| lands[k].0)
}

/// Lands without `exp::TAPPED_LAND_TIMING`: the one that fixes what the hand needs. A tapped land is held back when an untapped
/// one would get something cast this turn, and played on a turn whose extra mana wouldn't be
/// used (it costs nothing then).
fn choose_land_colours_first(g: &Game, p: usize) -> Option<usize> {
    let pl = &g.players[p];
    let lands: Vec<usize> = (0..pl.hand.len())
        .filter(|&h| pl.cards[pl.hand[h] as usize].is(T_LAND))
        .collect();
    if lands.len() <= 1 {
        return lands.first().copied();
    }
    let _sources = g.ext.sources_memo.scope();
    let missing = missing_colors(g, p);
    let mana = g.mana_available(p);
    let have = g.sources(p).iter().fold(0u8, |m, s| m | s.1);
    // What the hand (and command zone) could cast, with the colours it needs.
    let mut spells: Vec<(f32, u32, u8)> = Vec::new();
    for (h, &idx) in pl.hand.iter().enumerate() {
        let c = &pl.cards[idx as usize];
        if c.is(T_LAND) || is_reactive_only(c) {
            continue;
        }
        if let Some(cost) = g.cast_cost(p, Src::Hand(h), CastOpts::default()) {
            // (Instants and flash spells as the main phase values them: they wait.)
            let later = true && (c.kw & FLASH != 0 || c.is(T_INSTANT));
            spells.push((
                spell_value(g, p, idx, false, false) * if later { 0.6 } else { 1.0 },
                cost.total(),
                pip_mask(&cost),
            ));
        }
    }
    for (k, &(idx, _)) in pl.command.iter().enumerate() {
        if let Some(cost) = g.cast_cost(p, Src::Command(k), CastOpts::default()) {
            spells.push((
                spell_value(g, p, idx, false, true),
                cost.total(),
                pip_mask(&cost),
            ));
        }
    }
    let now = spells_worth(&spells, mana, have);
    let busy = lands.iter().any(|&h| {
        let c = &pl.cards[pl.hand[h] as usize];
        !c.enters_tapped
            && spells_worth(
                &spells,
                mana + c.mana_amount.max(1) as u32,
                have | c.produces,
            ) > now + 0.3
    });
    lands.into_iter().max_by_key(|&h| {
        let c = &pl.cards[pl.hand[h] as usize];
        let fixes = (c.produces & missing).count_ones() as i32 * 10;
        let tapped = match (c.enters_tapped, busy) {
            (true, true) => -6,
            (true, false) => 3,
            _ => 0,
        };
        fixes + tapped + c.produces.count_ones() as i32
    })
}

/// A land `p` may play from outside the hand: (true, graveyard slot) with Mole Man or
/// Muldrotha, (false, playable slot) from exile.
pub(crate) fn other_zone_land(g: &Game, p: usize) -> Option<(bool, usize)> {
    let pl = &g.players[p];
    if g.rules[p % 8] & R_LANDS_FROM_GY != 0 && g.active == p {
        let best = (0..pl.graveyard.len())
            .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(T_LAND))
            .max_by_key(|&k| pl.cards[pl.graveyard[k] as usize].produces.count_ones());
        if let Some(k) = best {
            return Some((true, k));
        }
    }
    // Ka-Zar: a land on top of the library is a free card.
    if (g.rules[p % 8] & R_LANDS_FROM_TOP != 0 || g.top_any(p))
        && g.active == p
        && pl
            .library
            .last()
            .is_some_and(|&c| pl.cards[c as usize].is(T_LAND))
    {
        return Some((false, FROM_LIBRARY_TOP));
    }
    (0..pl.playable.len())
        .find(|&k| {
            let x = &pl.playable[k];
            x.card.0 as usize == p
                && pl.cards[x.card.1 as usize].is(T_LAND)
                && (!x.own_turn || g.active == p)
                && g.playable_ok(p, k)
        })
        .map(|k| (false, k))
}

/// "Choose one. If this spell was cast using teamwork, choose both instead" (Murdock's
/// Crusade): cast that way only when every mode has a legal target - both must be chosen,
/// and a mode without one can't be (CR 700.2a) - else the creatures are tapped for nothing.
pub(crate) fn both_modes_targetable(g: &Game, p: usize, c: &SimCard) -> bool {
    c.abilities
        .iter()
        .filter(|a| matches!(a.trig, Trig::Spell) && a.modal && has!(a.text, "choose both instead"))
        .all(|a| {
            a.mode_groups().into_iter().enumerate().all(|(m, r)| {
                let (text, restr) = a.mode_text(m);
                let one = SimAbility {
                    modal: false,
                    modes: Vec::new(),
                    mode_texts: Vec::new(),
                    mode_restr: Vec::new(),
                    mode_views: Vec::new(),
                    modes_announce: false,
                    effects: a.effects[r].to_vec(),
                    text: text.into(),
                    card_restr: restr,
                    ..a.clone()
                };
                g.ability_targets_exist(p, Some(c), None, &one)
            })
        })
}

/// "Choose target creature card in your graveyard with mana value 4 or less. If this spell
/// was cast using teamwork, instead choose target creature card" (Too Evil to Stay Dead):
/// is the creature teamwork reaches worth clearly more than the one it reaches without?
/// Then the creatures are tapped for it before combat too. (Teamwork was only ever used
/// after combat and the spell was valued without it: 0 of 13 casts used it, and the card
/// stayed in hand with only big creatures in the graveyard.)
fn teamwork_reaches_more(g: &Game, p: usize, c: &SimCard) -> bool {
    c.abilities
        .iter()
        .filter(|a| {
            matches!(a.trig, Trig::Spell)
                && a.text.starts_with("choose target")
                && a.effects.iter().any(|e| matches!(e, Effect::Reanimate))
        })
        .any(|a| {
            let d = g.dyn_values(&a.card_restr, None, p, None);
            let worth = |r: &Restr| {
                reanimate_choice(g, p, false, r, &d)
                    .map(|(o, k)| g.players[o].cards[g.players[o].graveyard[k] as usize].value)
            };
            match (worth(&Default::default()), worth(&a.card_restr)) {
                (Some(any), Some(small)) => any >= small + tuned!("MSH_TEAMWORK_REANIMATE", 2.0),
                (Some(_), None) => true,
                _ => false,
            }
        })
}

fn cast_opts(g: &Game, p: usize, idx: u16, back: bool, post: bool) -> CastOpts {
    let c = &g.players[p].cards[idx as usize];
    let teamwork = c.teamwork.is_some_and(|n| {
        (post || teamwork_reaches_more(g, p, c))
            && !teamwork_tappers(g, p, n as i16).is_empty()
            && both_modes_targetable(g, p, c)
    });
    let mut o = CastOpts {
        back,
        teamwork,
        gift: c.gift,
        ..Default::default()
    };
    if c.offspring.is_some()
        && g.mana_available(p) >= c.mv as u32 + c.offspring.unwrap_or(0) as u32 + 1
    {
        o.offspring = true;
    }
    if (c.convoke || g.improvises(p, c)) && post {
        o.convoke = true;
    }
    let mana = g.mana_available(p);
    if let Some(k) = c.kicker {
        if mana >= c.cost.total() + k.total() && spare_for_kicker(g, p, c) {
            o.kicker = true;
        }
    }
    if let Some(ov) = c.overload {
        if mana >= ov.total() {
            o.overload = true;
        }
    }
    o
}

/// Does `p` have something to spare for a kicker that is a sacrifice (Eject the Warp Core)?
/// Yes for any other kicker.
fn spare_for_kicker(g: &Game, p: usize, c: &SimCard) -> bool {
    match c.kick_extra.as_deref() {
        Some(super::compile::ExtraCost::Sacrifice(t)) => fodder(g, p, *t, u32::MAX).is_some(),
        _ => true,
    }
}

/// Which unblocked attacker to return for a sneak cost (CR 702.190a): the one with the
/// least power, so the least combat damage is lost.
pub(crate) fn sneak_returns(g: &Game, p: usize) -> Option<(u32, Def)> {
    g.ext
        .unblocked
        .iter()
        .copied()
        .filter(|&(id, _)| g.idx(id).is_some_and(|i| g.perms[i].ctrl as usize == p))
        .min_by_key(|&(id, _)| g.idx(id).map_or(i16::MAX, |i| g.perms[i].p))
}

/// What returning permanent `i` to its owner's hand costs its controller: a token is gone;
/// a card is only the mana to cast it again, less what its arrival does a second time.
fn beam_loss(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let worth = perm_value(g, i).max(0.0);
    let Some(c) = x.card.filter(|_| !x.is_token()).map(|r| g.card(r)) else {
        return worth;
    };
    let arrives: f32 = c
        .abilities
        .iter()
        .filter(|a| matches!(a.trig, Trig::Enters))
        .flat_map(|a| a.effects.iter())
        .map(effect_value)
        .sum();
    0.35 * worth + 0.15 * c.mv as f32 + 0.3 * x.counters.max(0) as f32 - 0.5 * arrives
}

/// Which creature to return for a beam me up cost (CR 702.196a): the one missed least.
pub(crate) fn beam_returns(g: &Game, p: usize, given: bool) -> Option<usize> {
    g.beamable(p, given)
        .into_iter()
        .min_by(|&a, &b| beam_loss(g, a).total_cmp(&beam_loss(g, b)))
}

/// Sneak (CR 702.190): in the declare blockers step, cast a creature from hand for its
/// sneak cost, trading an unblocked attacker for it (it enters tapped and attacking), when
/// the creature hits at least as hard as the one returned.
fn sneak_casts(g: &mut Game, p: usize) {
    for _ in 0..3 {
        let Some((back, _)) = sneak_returns(g, p) else {
            return;
        };
        let returned = g.idx(back).map_or(0, |i| g.perms[i].p);
        let opts = CastOpts {
            sneak: true,
            ..Default::default()
        };
        let pl = &g.players[p];
        let Some(h) = (0..pl.hand.len()).find(|&h| {
            let c = &pl.cards[pl.hand[h] as usize];
            c.sneak.is_some()
                && c.is(T_CREATURE)
                && c.power >= returned
                && g.can_cast(p, Src::Hand(h), opts)
        }) else {
            return;
        };
        if !g.cast(p, Src::Hand(h), opts) {
            return;
        }
    }
}

/// A once-only power-up worth saving for a better board (`SAVE_POWERUP`): one that removes
/// something (Thanos's odd or even). One that only builds (Nick Fury: two counters and a
/// Hero, Equipment or Vehicle from the top seven) gains nothing by waiting - held to the
/// same 8 points, Fury's was never used: 0 activations in 120 games of JD's deck.
fn powerup_worth_saving(a: &SimAbility) -> bool {
    a.effects.iter().any(|e| {
        matches!(
            e,
            Effect::Destroy(_)
                | Effect::Exile { .. }
                | Effect::Damage { .. }
                | Effect::Shrink { .. }
                | Effect::Bounce(_)
                | Effect::Edict { .. }
                | Effect::GainControl(_)
                | Effect::Fight(_)
        )
    })
}

/// A power-up's cost the turn its creature entered (reduced by the creature's mana cost:
/// its coloured pips off matching pips, the rest off generic; Hulk's discount too).
fn powerup_cost_on_entry(g: &Game, p: usize, c: &SimCard, full: &Mana) -> Mana {
    let mut cost = *full;
    let own = c.cost;
    let mut spare = own.generic as u32;
    for i in 0..5 {
        let off = own.pips[i].min(cost.pips[i]);
        cost.pips[i] -= off;
        spare += (own.pips[i] - off) as u32;
    }
    let less: u32 = g
        .perms
        .iter()
        .filter(|y| y.ctrl as usize == p)
        .filter_map(|y| y.card)
        .map(|r| g.card(r).power_up_less as u32)
        .sum();
    cost.minus_generic(spare + less)
}

/// The Xs to plan a spell with X in its cost at: about half the mana to spare (the engine's
/// default) and all of it (one if they're the same). Empty for other spells, "copy it X
/// times" (`barrage_plan`) and an X the engine sizes itself ("mana value X or less").
/// (X permanents too: a Hydra that "enters with X +1/+1 counters" was valued the same at
/// any X and always cast with half the mana.)
fn x_variants(g: &Game, p: usize, src: Src, idx: u16, back: bool, opts: CastOpts) -> Vec<u32> {
    let c = &g.players[g.spell_list(p, src)].cards[idx as usize];
    if back
        || !c.cost.x
        || c.is_permanent()
            && (tuned!("MSH_X_PERMANENTS", 1.0) == 0.0 || exp_on(g, p, exp::OLD_RATINGS))
        || opts.x.is_some()
        || copies_x_times(c)
        || c.abilities
            .iter()
            .any(|a| matches!(a.trig, Trig::Spell) && has!(a.text, "mana value x or less"))
    {
        return Vec::new();
    }
    let Some(base) = g.cast_cost(p, src, CastOpts { x: Some(0), ..opts }) else {
        return Vec::new();
    };
    let spare = g.mana_available(p).saturating_sub(base.total());
    let (half, all) = ((spare / 2).max(1), spare.max(1));
    if half == all {
        vec![all]
    } else {
        vec![half, all]
    }
}

/// Everything `p` could do at sorcery speed, with its value and mana.
fn options(g: &Game, p: usize, post: bool) -> Vec<(f32, u32, Act)> {
    // (The board stays as it is while the options are listed: its mana sources are worked
    // out once per player and purpose, not once per card weighed.)
    let _sources = g.ext.sources_memo.scope();
    let mut out = Vec::new();
    let pl = &g.players[p];
    let push_cast =
        |out: &mut Vec<(f32, u32, Act)>, src: Src, idx: u16, back: bool, commander: bool| {
            let opts = cast_opts(g, p, idx, back, post);
            let Some(cost) = g.cast_cost(p, src, opts) else {
                return;
            };
            let why = Purpose::Spell {
                card: (p as u8, idx),
                from_hand: matches!(src, Src::Hand(_)),
            };
            if !g.can_pay_for(p, &cost, why) {
                // Try without the extras.
                let plain = CastOpts {
                    back,
                    ..Default::default()
                };
                match g.cast_cost(p, src, plain) {
                    Some(c2) if g.can_pay_for(p, &c2, why) => {
                        let v = spell_value(g, p, idx, back, commander);
                        out.push((v, c2.total(), Act::Cast(src, plain)));
                    }
                    _ => {}
                }
                return;
            }
            let c = &pl.cards[idx as usize];
            let adjust = |mut v: f32| {
                // Instants are worth more cast at instant speed (end of the turn before ours,
                // or in combat), so the main phase only uses them if there's nothing better
                // to do with the mana. Not a flash creature: its body is worth as much now,
                // and it was rarely cast later (Captain Marvel, Earth's Protector: 0 of 38
                // casts at instant speed, held up to 13 turns; cast at full worth, the
                // planned Thanos deck won 1.3-1.6 points more in 20,000 games on each of
                // two seeds).
                let spot = !back && is_spot_removal(c);
                if spot && exp_on(g, p, exp::REMOVAL_LAST) {
                    return v * REMOVAL_LAST_SHARE;
                }
                if !back && c.is(T_INSTANT) {
                    v *= 0.6;
                }
                // One-for-one removal is kept for a target worth it: a bigger threat may
                // come (half the old hold-back: see `removal_discount`).
                if spot {
                    v -= (0.75 + 0.2 * g.round as f32).min(2.75);
                }
                v
            };
            // An X spell (Exsanguinate, Finale of Revelation): with about half the spare
            // mana on X (what `Game::cast_plan` would pay) and with all of it, each valued
            // at its own X, planned as twins (`plan_turn` keeps the better plan). Valued at
            // the card's estimated X instead, Exsanguinate counted as X=3 and was then cast
            // for X=1 (game logs: 28 of 53 casts at X=1, after the turn's other spells).
            // Measured, one seat changed (16,000 paired games): +0.99 ± 0.14 win-rate points
            // with Exsanguinate, +0.08 ± 0.12 with Finale of Revelation.
            let xs = x_variants(g, p, src, idx, back, opts);
            if !xs.is_empty() {
                // (Experiment) an X the mana can't pay is tried one smaller, down to the
                // size offered before it.
                let step_down = exp_on(g, p, exp::FINALE_X);
                let mut prev = 0;
                for x0 in xs {
                    let mut x = x0;
                    let paid = loop {
                        let o = CastOpts {
                            x: Some(x as u16),
                            ..opts
                        };
                        let cx = g.cast_cost(p, src, o).filter(|m| g.can_pay_for(p, m, why));
                        if cx.is_some() || !step_down || x <= prev + 1 {
                            break cx.map(|m| (o, m));
                        }
                        x -= 1;
                    };
                    let Some((o, cx)) = paid else {
                        continue;
                    };
                    prev = x;
                    let outer = g.ext.value_x.replace(Some(x as i32));
                    let v = spell_value(g, p, idx, back, commander);
                    g.ext.value_x.set(outer);
                    out.push((adjust(v), cx.total(), Act::Cast(src, o)));
                }
                return;
            }
            let outer = g.ext.value_teamwork.replace(opts.teamwork);
            let v = adjust(spell_value(g, p, idx, back, commander));
            g.ext.value_teamwork.set(outer);
            out.push((v, cost.total(), Act::Cast(src, opts)));
            // (Experiment) also without the kicker / overload, planned as its twin.
            if (opts.kicker || opts.overload)
                && exp_on(g, p, exp::KICK_CHOICE)
                && !copies_x_times(c)
                && !c
                    .abilities
                    .iter()
                    .any(|a| matches!(a.trig, Trig::PowerUp(_)))
            {
                let plain = CastOpts {
                    kicker: false,
                    overload: false,
                    ..opts
                };
                if let Some(cp) = g
                    .cast_cost(p, src, plain)
                    .filter(|m| g.can_pay_for(p, m, why) && m.total() < cost.total())
                {
                    let outer = g.ext.value_teamwork.replace(plain.teamwork);
                    let was = g.ext.value_plain.replace(true);
                    let vp = adjust(spell_value(g, p, idx, back, commander));
                    g.ext.value_plain.set(was);
                    g.ext.value_teamwork.set(outer);
                    out.push((vp, cp.total(), Act::Cast(src, plain)));
                }
            }
            // "Copy it X times" (Photon Blast Barrage): also with only the copies for the
            // best kill, the rest of the mana left for other spells (planned as a twin of
            // the cast above, like a power-up).
            if !back && copies_x_times(c) {
                let spare = g.mana_available(p).saturating_sub(c.cost.total());
                let (all, _) = barrage_plan(g, p, c, spare + 1);
                let first = all
                    .iter()
                    .take_while(|&&id| Some(&id) == all.first())
                    .count();
                if first >= 1 && first < all.len() {
                    let (_, worth) = barrage_plan(g, p, c, first as u32);
                    let small = CastOpts {
                        copies: Some((first - 1) as u8),
                        ..opts
                    };
                    if let Some(cs) = g.cast_cost(p, src, small) {
                        out.push((worth, cs.total(), Act::Cast(src, small)));
                    }
                }
            }
            // Cast it and use its power-up the same turn, at the reduced cost (planned as
            // one action; `plan_turn` keeps it apart from the plain cast).
            if !back && c.is(T_CREATURE) {
                for a in c.abilities.iter() {
                    let Trig::PowerUp(full) = &a.trig else {
                        continue;
                    };
                    let reduced = powerup_cost_on_entry(g, p, c, full);
                    let both = mana_sum(cost, &reduced);
                    if !g.can_pay_for(p, &both, why) {
                        continue;
                    }
                    let now = ability_now(g, p, a, None);
                    // (Experiment) a commander's once-only power-up waits for a real effect.
                    if commander
                        && powerup_worth_saving(a)
                        && (exp_on(g, p, exp::SAVE_POWERUP) || !exp_on(g, p, exp::NO_POWERUP_STYLE))
                        && now < tuned!("MSH_POWERUP_MIN", 8.0)
                    {
                        continue;
                    }
                    let pu = now + 0.7 * full.total().saturating_sub(reduced.total()) as f32;
                    if pu > 1.0 {
                        out.push((v + pu, both.total(), Act::Cast(src, opts)));
                    }
                }
            }
        };
    for (h, &idx) in pl.hand.iter().enumerate() {
        let c = &pl.cards[idx as usize];
        if c.is(T_LAND) {
            continue;
        }
        push_cast(&mut out, Src::Hand(h), idx, false, false);
        // Abilities that work from the hand ("{3}{G}, Discard this card: ..."): the card
        // is spent on it.
        for (k, ab) in c.abilities.iter().enumerate() {
            let Some(cost) = g.hand_activation_cost(p, h, k) else {
                continue;
            };
            if g.can_pay(p, &cost) {
                // (Experiment) exiled where it can still be cast: no card spent.
                let keeps = exp_on(g, p, exp::EXILE_KEEP)
                    && c.abilities
                        .iter()
                        .any(|a| has!(a.text, "for as long as it remains exiled"));
                let spent = if keeps {
                    // Ramp now: an extra mana a turn early on.
                    -(if g.round <= 8 { 1.5 } else { 0.5 })
                } else {
                    0.3 * card_worth(g, p, c).max(0.0)
                };
                let v = ability_now(g, p, ab, None) - 0.1 * cost.total() as f32 - spent;
                out.push((v, cost.total(), Act::ActivateHand(h, k)));
            }
        }
        if c.back_castable() {
            push_cast(&mut out, Src::Hand(h), idx, true, false);
        }
        // Cycling a dead card.
        if let Some((cost, find)) = &c.cycling {
            let lands = lands_total(g, p);
            let land_kind = finds_land(find);
            // Cycle when the card is dead now: short on lands (land-finders: under five lands
            // in play and hand, or under seven while a colour the hand or the commander needs
            // is missing), or too expensive early.
            let short =
                lands < 5 || lands < 7 && missing_colors(g, p) & !hand_land_colours(g, p) != 0;
            let dead = if land_kind {
                short && !c.is(T_LAND) || c.is(T_LAND) && lands >= 6
            } else {
                c.mv as usize > lands_in_play(g, p) + 3 && g.round <= 4
                    || c.is(T_LAND) && lands >= 6
            };
            // Typecycling for a card type (The Masters of Evil's "search for a Plan card"):
            // only while the library holds one and the hand doesn't already.
            let kind_ok = land_kind || find.is_empty() || {
                let is = |k: &u16| {
                    let lc = &pl.cards[*k as usize];
                    lc.has_subtype(find) || lc.name.to_lowercase() == *find
                };
                pl.library.iter().any(is) && !pl.hand.iter().any(is)
            };
            let pay = c
                .cycling_mana
                .unwrap_or_else(|| Mana::generic(*cost as u32));
            if dead && kind_ok && g.can_pay(p, &pay) {
                out.push((1.2, *cost as u32, Act::Cycle(h)));
            }
        }
    }
    for (k, &(idx, _)) in pl.command.iter().enumerate() {
        push_cast(&mut out, Src::Command(k), idx, false, true);
        // `exp::CMDR_ADVENTURE`: its Adventure too.
        if pl.cards[idx as usize].back_castable() && exp_on(g, p, exp::CMDR_ADVENTURE) {
            push_cast(&mut out, Src::Command(k), idx, true, true);
        }
    }
    for (k, &idx) in pl.adventure.iter().enumerate() {
        let commander = pl.px.commander_away.iter().any(|x| x.0 == idx);
        push_cast(&mut out, Src::Adventure(k), idx, false, commander);
    }
    // Vizier of the Menagerie: a creature on top of the library.
    // (Or an artifact: Zefram Cochrane.)
    let artifact = |g: &Game| g.players[p].library.last().is_some_and(|&c| g.top_artifact(p, &g.players[p].cards[c as usize]));
    if g.rules[p % 8] & R_CREATURES_FROM_TOP != 0 || g.ext.later.on && artifact(g) {
        if let Some(&idx) = pl.library.last() {
            push_cast(&mut out, Src::Top, idx, false, false);
        }
    }
    // Cards in exile we may play (Thor's card, impulse draws, stashed cards).
    for (k, x) in pl.playable.iter().enumerate() {
        let (list, idx) = (x.card.0 as usize, x.card.1);
        let c = &g.players[list].cards[idx as usize];
        if list == p {
            if c.is(T_LAND) {
                continue;
            }
            push_cast(&mut out, Src::Exile(k), idx, false, false);
            if c.back_castable() && exp_on(g, p, exp::CMDR_ADVENTURE) {
                push_cast(&mut out, Src::Exile(k), idx, true, false);
            }
        } else if !c.is(T_LAND) {
            // An opponent's card: worth about what it is.
            if let Some(cost) = g.cast_cost(p, Src::Exile(k), CastOpts::default()) {
                if g.can_pay(p, &cost) {
                    out.push((
                        c.value,
                        cost.total(),
                        Act::Cast(Src::Exile(k), CastOpts::default()),
                    ));
                }
            }
        }
    }
    // Q, Stacking the Deck: a copy of the exiled card for its cost and the worst card in hand.
    for (k, &r) in g.ext.later.copied_from_exile.iter().enumerate() {
        if !g.can_copy_exiled(p, k) {
            continue;
        }
        let c = g.card(r);
        let why = Purpose::Spell { card: r, from_hand: false };
        let legal = c.is_permanent() || g.targets_exist(p, c, &c.abilities);
        if !legal || is_reactive_only(c) || !g.can_pay_for(p, &c.cost, why) {
            continue;
        }
        if let Some(h) = exile_fodder(g, p) {
            let fodder = &pl.cards[pl.hand[h] as usize];
            let v = spell_value(g, p, r.1, false, false) - card_worth(g, p, fodder).max(0.0);
            out.push((v, c.cost.total(), Act::CopyExiled(k)));
        }
    }
    for (k, &idx) in pl.graveyard.iter().enumerate() {
        let c = &pl.cards[idx as usize];
        if c.grave_back() {
            push_cast(&mut out, Src::Graveyard(k), idx, true, false);
        }
        if pl.recast.contains(&idx)
            || c.flashback.is_some()
            || g.graveyard_type_free(p, c).is_some()
        {
            push_cast(&mut out, Src::Graveyard(k), idx, false, false);
        } else if let Some((_, given)) = g.beam_cost(p, c) {
            // Beam me up: less what returning the creature loses.
            let from = out.len();
            push_cast(&mut out, Src::Graveyard(k), idx, false, false);
            let lost = beam_returns(g, p, given).map_or(0.0, |i| beam_loss(g, i));
            for e in &mut out[from..] {
                e.0 -= lost;
            }
        }
        // Abilities that work from the graveyard ("{3}{B}, Exile this card from your
        // graveyard: ...", Gallia returning herself).
        for (a, ab) in pl.cards[idx as usize].abilities.iter().enumerate() {
            let Some(cost) = g.graveyard_activation_cost(p, k, a) else {
                continue;
            };
            if g.can_pay(p, &cost) {
                let v = if has!(ab.text, "return ~ from your graveyard") {
                    // The card itself comes back (to the battlefield, or to hand).
                    pl.cards[idx as usize].value
                        * if ab.effects.contains(&Effect::Reanimate) {
                            1.0
                        } else {
                            0.6
                        }
                } else {
                    ability_now(g, p, ab, None)
                };
                out.push((
                    v - 0.1 * cost.total() as f32,
                    cost.total(),
                    Act::ActivateGy(k, a),
                ));
            }
        }
    }
    // Mana each untapped source makes (an ability that taps it costs that mana too).
    let srcs = g.sources(p);
    for (i, x) in g.perms.iter().enumerate() {
        if x.ctrl as usize != p {
            continue;
        }
        if x.prepared {
            if let Some(r) = x.card {
                let src = Src::Prepared(x.id);
                if let Some(cost) = g.cast_cost(
                    p,
                    src,
                    CastOpts {
                        back: true,
                        ..Default::default()
                    },
                ) {
                    let why = Purpose::Spell {
                        card: r,
                        from_hand: false,
                    };
                    if g.can_pay_for(p, &cost, why) {
                        out.push((
                            spell_value_of(g, p, r, true, false),
                            cost.total(),
                            Act::Cast(
                                src,
                                CastOpts {
                                    back: true,
                                    ..Default::default()
                                },
                            ),
                        ));
                    }
                }
            }
        }
        // Planeswalkers: one loyalty ability, the best that keeps it alive.
        let mut best_loyalty: Option<(f32, usize)> = None;
        for (k, a) in g.activatable(x) {
            // Mana abilities are paid from when something needs the mana, never done for
            // their own sake (Ramos' counters would be thrown away).
            if mana_only(a) {
                continue;
            }
            // `exp::ANIMATE_ATTACHED`: an attached Equipment isn't animated off its creature.
            if x.attached.is_some()
                && a.until_eot
                && a.effects
                    .iter()
                    .any(|e| matches!(e, Effect::Rule(l) if l == "becomes a creature"))
                && exp_on(g, p, exp::ANIMATE_ATTACHED)
            {
                continue;
            }
            let Some(cost) = g.activation_cost(p, i, k) else {
                continue;
            };
            if !g.can_pay_for(p, &cost, Purpose::Ability { src: x.id }) {
                continue;
            }
            // An ability with {X} in its cost: valued at the X it would be paid with (all the
            // spare mana, `Game::choose_x`), not at the typical 3 - "{X}{X}, {T}: Draw X
            // cards" (Bruce Banner) counted as three cards at any X, for all the mana.
            let at_x;
            let a = match (&a.trig, g.activation_plan(p, i, k).and_then(|pl| pl.1)) {
                (Trig::Activated { extra, .. }, Some(n))
                    if extra.x > 0
                        && (tuned!("MSH_X_ABILITIES", 1.0) != 0.0
                            && !exp_on(g, p, exp::OLD_RATINGS)) =>
                {
                    let mut c = a.clone();
                    for e in c.effects.iter_mut() {
                        crate::abilities::set_x(e, n, &a.text);
                    }
                    at_x = c;
                    &at_x
                }
                _ => a,
            };
            // (Combat AI: a team pump until end of turn only helps the creatures that attack.)
            let mut v =
                ability_now(g, p, a, Some(x.id)) - unused_team_pump(g, p, a, Some(x.id), post);
            // `exp::ACT_PAY`: a cost paid as it resolves, counted as `spell_value` counts it.
            if let Some(pc) = a.pay.as_ref().filter(|_| exp_on(g, p, exp::ACT_PAY)) {
                match pay_price(g, p, Some(x.id), pc) {
                    Some(None) => {}
                    Some(Some(price)) if v > price => v -= price,
                    _ => v = v.min(0.0),
                }
            }
            let mut plan_cost = cost.total();
            if matches!(&a.trig, Trig::Activated { extra, .. } if extra.station) {
                if let Some((v, _)) = station_pick(g, p, x.id) {
                    out.push((v, 0, Act::Activate(x.id, k)));
                }
                continue;
            }
            match &a.trig {
                // A loyalty ability this permanent grants to planeswalkers: paid by the
                // one with the most loyalty, when it does something worth it.
                Trig::Loyalty(n) if !x.is(T_PLANESWALKER) => {
                    let Some(h) = g.loyalty_host(p, *n) else {
                        continue;
                    };
                    let after = g.perms[h].loyalty + *n as i16;
                    v += if *n > 0 {
                        0.8 * *n as f32
                    } else if after == 0 {
                        if exp_on(g, p, exp::PW_KEEP) && g.perms[h].tok == Tok::None { -perm_value(g, h).max(2.0) } else { -2.0 }
                    } else {
                        0.0
                    };
                    if v > 0.3 {
                        out.push((v, 0, Act::Activate(x.id, k)));
                    }
                    continue;
                }
                Trig::Loyalty(n) => {
                    let after = x.loyalty + *n as i16;
                    v += if *n > 0 {
                        0.8 * *n as f32
                    } else if after == 0 {
                        if exp_on(g, p, exp::PW_KEEP) && x.tok == Tok::None { -perm_value(g, i).max(2.0) } else { -2.0 }
                    } else {
                        0.0
                    };
                    if best_loyalty.is_none_or(|b| v > b.0) {
                        best_loyalty = Some((v, k));
                    }
                    continue;
                }
                Trig::Activated {
                    sorcery: _,
                    sac_self,
                    sac_other,
                    extra,
                    tap,
                    discard,
                    ..
                } => {
                    // (Experiment) what a "sacrifice another permanent" cost gives up.
                    if *sac_other && exp_on(g, p, exp::SAC_OTHER_COST) {
                        if let Some(f) = g.sac_fodder_pub(p, x.id, &a.text) {
                            v -= sac_cost_value(g, f);
                        }
                    }
                    // A card discarded to pay for it is a card lost.
                    if *discard {
                        let pl = &g.players[p];
                        // ("Discard a legendary card": that card, not the worst in hand -
                        // Solitary Cell.)
                        let slot = match g.discard_for_cost(p, &a.text) {
                            Some(Some(h)) => Some(h),
                            _ => discard_choice(g, p),
                        };
                        v -= slot
                            .map(|h| card_worth(g, p, &pl.cards[pl.hand[h] as usize]) * 0.8)
                            .unwrap_or(0.0);
                    }
                    if *tap {
                        plan_cost += srcs
                            .iter()
                            .filter(|s| s.0 == i && !s.3)
                            .map(|s| s.2 as u32)
                            .sum::<u32>();
                    }
                    if *sac_self || extra.exile_self || extra.return_self {
                        // Clues and Food when there's mana to spare; other sacrifices when worth it.
                        v -= perm_value(g, i) * 0.5;
                    }
                    if has!(a.text, "pay") && has!(a.text, "life") {
                        // Life is cheap while plentiful and dear when low ("Pay 3 life: ~
                        // connives" - M.O.D.O.K. - mustn't be paid down to nothing).
                        let life_now = g.players[p].life;
                        let danger = danger_before_turn(g, p, p).max(6);
                        v -= match &a.trig {
                            Trig::Activated { life, .. } if *life > 0 => {
                                life_cost(life_now, life_now - *life as i32, danger).max(0.5)
                            }
                            _ => 0.5,
                        };
                    }
                    // Tapping helpers and spending counters aren't free either.
                    v -= 0.3 * (extra.tap_others + extra.tap_host as u8) as f32
                        + 0.2 * extra.remove as f32;
                }
                Trig::PowerUp(full) => {
                    // (Experiment) a commander's once-only power-up waits for a real effect.
                    if x.commander > 0
                        && powerup_worth_saving(a)
                        && (exp_on(g, p, exp::SAVE_POWERUP) || !exp_on(g, p, exp::NO_POWERUP_STYLE))
                        && v < tuned!("MSH_POWERUP_MIN", 8.0)
                    {
                        continue;
                    }
                    // Cheapest the turn it enters: worth the mana it saves.
                    if x.entered_turn {
                        v += 0.7 * full.total().saturating_sub(cost.total()) as f32;
                    }
                }
                _ => {}
            }
            out.push((
                v - 0.1 * cost.total() as f32,
                plan_cost,
                Act::Activate(x.id, k),
            ));
        }
        if let Some((v, k)) = best_loyalty {
            out.push((v.max(0.3), 0, Act::Activate(x.id, k)));
        }
        // Equip: move gear to the best attacker.
        // (`exp::ANIMATE_ATTACHED`: not while it is a creature - it can't be attached then.)
        if x.is(T_EQUIPMENT)
            && (!post || x.attached.is_none())
            && !(x.is_creature() && exp_on(g, p, exp::ANIMATE_ATTACHED))
        {
            // Where it can go and what that costs ("Equip worthy {1}" only on a worthy one).
            let fits = |t: usize| g.equip_cost(p, x.id, g.perms[t].id);
            let target = equip_target(g, p, x.id)
                .filter(|&t| fits(t).is_some())
                .or_else(|| {
                    (0..g.perms.len())
                        .filter(|&t| {
                            let y = &g.perms[t];
                            y.ctrl as usize == p && y.is_creature() && fits(t).is_some()
                        })
                        .max_by_key(|&t| g.perms[t].p)
                });
            let gear = target.and_then(|t| fits(t).map(|(m, l)| (m, l, x.card, t)));
            if let Some((cost, life, r, t)) = gear {
                let tid = g.perms[t].id;
                if x.attached != Some(tid)
                    && x.attached.is_none_or(|a| g.idx(a).is_none())
                    && g.can_pay_for(p, &cost, Purpose::Ability { src: x.id })
                    && (life == 0 || g.players[p].life > life + 5)
                {
                    let bonus = match (r, x.tok) {
                        (Some(r), _) => g
                            .card(r)
                            .abilities
                            .iter()
                            .filter(|a| matches!(a.trig, Trig::Static) || has!(a.text, "equipped"))
                            .flat_map(|a| a.effects.iter())
                            .map(effect_value)
                            .sum::<f32>(),
                        (None, Tok::Equip(p, t)) => p as f32 + 0.5 * t as f32,
                        _ => 0.0,
                    };
                    out.push((1.0 + bonus, cost.total(), Act::Equip(x.id, tid)));
                }
            }
        }
    }
    out
}

/// An activated ability that only makes mana.
pub(crate) fn mana_only(a: &SimAbility) -> bool {
    matches!(a.trig, Trig::Activated { .. })
        && !a.effects.is_empty()
        && a.effects.iter().all(|e| matches!(e, Effect::AddMana(_)))
}

/// A mana rock in hand (untapped, not a creature, making less than it costs: `main_phase`
/// casts the others outright) that the turn's plan loses nothing by casting first: the
/// plan for the mana left plus the rock's own mana is worth at least the plan without it
/// (game logs: a Dwarves deck on three lands held Mind Stone for turns behind its 2-drops,
/// planned at its full cost).
fn rock_first(g: &Game, p: usize, post: bool) -> Option<usize> {
    let _sources = g.ext.sources_memo.scope();
    let pl = &g.players[p];
    let h = (0..pl.hand.len()).find(|&h| {
        let c = &pl.cards[pl.hand[h] as usize];
        c.is(T_ARTIFACT)
            && !c.is(T_CREATURE)
            && c.mana_ability
            && c.mana_count.is_none()
            && !c.enters_tapped
            && c.mana_amount >= 1
            && (c.mana_amount as u32) < c.cost.total()
            // Free, unrestricted mana: not a filter ("{1}, {T}: Add one mana", Giant's
            // Boulder) nor "spend this mana only to cast a planeswalker spell".
            && c.abilities.iter().any(|a| {
                mana_only(a)
                    && matches!(a.trig, Trig::Activated { mana: 0, tap: true, .. })
                    && !has!(a.text, "spend this mana only")
            })
            && g.cast_cost(p, Src::Hand(h), CastOpts::default())
                .is_some_and(|m| g.can_pay(p, &m))
    })?;
    let c = &pl.cards[pl.hand[h] as usize];
    let opts = options(g, p, post);
    let i = opts
        .iter()
        .position(|o| matches!(o.2, Act::Cast(Src::Hand(k), _) if k == h))?;
    let avail = g.mana_available(p);
    let cost = opts[i].1;
    let after_mana = (avail + c.mana_amount as u32).saturating_sub(cost);
    let full = plan_payable(g, p, &opts, avail, Vec::new()).map_or(0.0, |x| x.1);
    let (set, rest) = plan_payable(g, p, &opts, after_mana, vec![i]).unwrap_or_default();
    if opts[i].0 <= 0.3 || rest + opts[i].0 < full {
        return None;
    }
    // The rock's mana is colourless: the rest's generic costs take it, and the rock plus the
    // rest's coloured part must be payable from what we have now.
    let mut need = set
        .iter()
        .filter_map(|&k| act_cost(g, p, &opts[k].2))
        .fold(Mana::default(), |a, m| mana_sum(a, &m));
    let amount = c.mana_amount as u32;
    if !set.is_empty() && (need.generic as u32) < amount {
        return None;
    }
    need.generic = (need.generic as u32).saturating_sub(amount) as _;
    let rock = g.cast_cost(p, Src::Hand(h), CastOpts::default())?;
    g.can_pay(p, &mana_sum(need, &rock)).then_some(h)
}

/// Picks the set of actions worth the most for the mana (a small knapsack); returns the
/// best one to do first.
/// Creature spells that don't help this turn's combat wait until after it (they can't attack
/// yet, and holding them hides information and keeps mana up for tricks).
pub(super) fn waits_for_combat(g: &Game, p: usize, act: &Act) -> bool {
    let Act::Cast(src, opts) = act else {
        return false;
    };
    let Some((idx, back)) = g.spell_card(p, *src, *opts) else {
        return false;
    };
    let c = &g.players[g.spell_list(p, *src)].cards[idx as usize];
    if back || !c.is(T_CREATURE) || c.kw & HASTE != 0 || matches!(src, Src::Command(_)) {
        return false;
    }
    !c.abilities.iter().any(|a| {
        matches!(a.trig, Trig::Enters) && a.effects.iter().any(|e| effect_value(e) >= 2.5)
            || matches!(a.trig, Trig::Static)
                && a.effects.iter().any(
                    |e| matches!(e, Effect::Pump { to, .. } | Effect::Grant { to, .. } if to.mass),
                )
            // "Whenever a creature you control attacks / deals combat damage to a player"
            // (Ingris Stingerquill): this turn's attackers trigger it already.
            || matches!(&a.trig, Trig::Event(Ev::EachAttacker | Ev::OthersAttack | Ev::CombatDamageAny, f)
                if f.yours != Some(false) && !a.effects.is_empty())
    }) && !pumps_team_on_entry(g, p, c)
}

/// One of `p`'s permanents pumps the team until end of turn when creature `c` is cast or
/// enters ("whenever another nontoken Hero you control enters, ... creatures you control get
/// +1/+1 until end of turn": Black Panther, Vanguard): cast before combat, the attack gets it.
fn pumps_team_on_entry(g: &Game, p: usize, c: &SimCard) -> bool {
    g.perms.iter().filter(|x| x.ctrl as usize == p).any(|x| {
        g.abilities_of(x).iter().any(|a| {
            let Trig::Event(Ev::OtherEnters | Ev::Cast, f) = &a.trig else {
                return false;
            };
            f.yours != Some(false)
                && (f.types == 0 || f.types & c.types != 0)
                && f.not_types & c.types == 0
                && !f.token
                && f.subtype
                    .as_ref()
                    .is_none_or(|sub| c.subtypes.iter().any(|t| t == sub))
                && a.effects.iter().any(|e| {
                    matches!(e, Effect::Pump { until_eot: true, to, power, .. } if to.mass && *power > 0)
                })
        })
    })
}

/// The best set of actions for the mana (a small knapsack): the chosen options and their
/// total value. Options in `skip` are left out.
fn plan_set(options: &[(f32, u32, Act)], budget: u32, skip: &[usize]) -> Option<(Vec<usize>, f32)> {
    let items: Vec<usize> = (0..options.len())
        .filter(|&i| options[i].0 > 0.3 && !skip.contains(&i))
        .collect();
    if items.is_empty() {
        return None;
    }
    let b = budget.min(30) as usize;
    let mut dp: Vec<(f32, u64)> = vec![(0.0, 0); b + 1];
    for (k, &i) in items.iter().enumerate().take(64) {
        let (v, cost, _) = options[i];
        let cost = cost as usize;
        if cost > b {
            continue;
        }
        for m in (cost..=b).rev() {
            let cand = dp[m - cost].0 + v;
            if cand > dp[m].0 {
                dp[m] = (cand, dp[m - cost].1 | (1 << k));
            }
        }
    }
    let (total, mask) = dp[b];
    if mask == 0 {
        return None;
    }
    let chosen = items
        .iter()
        .enumerate()
        .take(64)
        .filter(|(k, _)| mask & (1 << k) != 0)
        .map(|(_, &i)| i)
        .collect();
    Some((chosen, total))
}

/// The total value of `plan_set`'s best set (0 for none), without option `skip`.
pub(super) fn plan_worth(options: &[(f32, u32, Act)], budget: u32, skip: Option<usize>) -> f32 {
    let b = budget.min(30) as usize;
    let mut best = [0.0f32; 31];
    let items = options.iter().enumerate().filter(|&(i, o)| o.0 > 0.3 && Some(i) != skip);
    for (_, &(v, cost, _)) in items.take(64).filter(|(_, o)| o.1 as usize <= b) {
        for m in (cost as usize..=b).rev() {
            best[m] = best[m].max(best[m - cost as usize] + v);
        }
    }
    best[b]
}

/// The mana an action costs (pips included), as it would be paid now.
fn act_cost(g: &Game, p: usize, act: &Act) -> Option<Mana> {
    match *act {
        Act::Cast(src, opts) => g.cast_cost(p, src, opts),
        Act::Activate(id, k) => g.idx(id).and_then(|i| g.activation_cost(p, i, k)),
        Act::ActivateGy(gk, k) => g.graveyard_activation_cost(p, gk, k),
        Act::Equip(e, t) => g.equip_cost(p, e, t).map(|c| c.0),
        Act::ActivateHand(h, k) => g.hand_activation_cost(p, h, k),
        // (What casting the copy costs.)
        Act::CopyExiled(k) => Some(g.card(*g.ext.later.copied_from_exile.get(k)?).cost),
        Act::Cycle(h) => {
            let pl = &g.players[p];
            pl.hand
                .get(h)
                .and_then(|&c| pl.cards[c as usize].cycling.as_ref())
                .map(|(n, _)| Mana::generic(*n as u32))
        }
    }
}

/// Two costs paid together.
fn mana_sum(a: Mana, b: &Mana) -> Mana {
    let mut m = a;
    m.generic = m.generic.saturating_add(b.generic);
    m.colorless = m.colorless.saturating_add(b.colorless);
    for i in 0..5 {
        m.pips[i] = m.pips[i].saturating_add(b.pips[i]);
    }
    for &h in b.hybrid.iter().filter(|&&h| h != 0) {
        match m.hybrid.iter().position(|&x| x == 0) {
            Some(s) => m.hybrid[s] = h,
            None => m.generic = m.generic.saturating_add(1),
        }
    }
    m
}

/// Colours an action's cost needs (pips; a bit per colour).
fn pip_mask(m: &Mana) -> u8 {
    (0..5)
        .filter(|&i| m.pips[i] > 0)
        .fold(0u8, |a, i| a | 1 << i)
}

/// `exp::DESTROY_NEEDS_VICTIM`: the spell `c` from hand destroys one target, and nothing it
/// could target is a permanent `choose_victims` would pick.
fn destroy_finds_no_victim(g: &Game, p: usize, c: &SimCard) -> bool {
    let Some(ab) = announced_spell(c) else {
        return false;
    };
    let Some(slots) = announce_slots(ab) else {
        return false;
    };
    let Some(t) = slots
        .first()
        .filter(|sl| sl.harmful && sl.kind == SlotKind::Destroy)
        .map(|sl| sl.target)
    else {
        return false;
    };
    if t.mass {
        return false;
    }
    let ctx = Ctx {
        ctrl: p,
        src: None,
        snap: None,
        card: Some(c),
        card_ref: None,
        subject: None,
        text: &ab.text,
        until_eot: ab.until_eot,
        overload: false,
        card_restr: ab.card_restr,
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    !g.candidates(&ctx, t, true).iter().any(|&i| {
        let x = &g.perms[i];
        x.ctrl as usize != p && !x.has(INDESTRUCTIBLE)
    })
}

/// `exp::DESTROY_NEEDS_VICTIM` for a cast of hand slot `h`, on every path the bot casts
/// from hand (main phase, instant speed, end of turn): true keeps the card.
fn keeps_destroy(g: &mut Game, p: usize, h: usize) -> bool {
    if !destroy_kept(g, p, &g.players[p].cards[g.players[p].hand[h] as usize]) {
        return false;
    }
    let name = g.players[p].cards[g.players[p].hand[h] as usize].name.clone();
    g.note(|| format!("   P{} keeps {}: nothing it would destroy", p, name));
    true
}

/// `keeps_destroy` without the log line, for a loop that holds the game borrowed.
fn destroy_kept(g: &Game, p: usize, c: &SimCard) -> bool {
    exp_on(g, p, exp::DESTROY_NEEDS_VICTIM) && destroy_finds_no_victim(g, p, c)
}

/// The hand slot of the card `p` misses least, to exile it for a copy.
pub(crate) fn exile_fodder(g: &Game, p: usize) -> Option<usize> {
    let pl = &g.players[p];
    let worth = |h: usize| card_worth(g, p, &pl.cards[pl.hand[h] as usize]);
    (0..pl.hand.len()).min_by(|&a, &b| worth(a).total_cmp(&worth(b)))
}

/// Casts the copy in place `k` of `p`'s playable cards (`Game::cast_copy_of`), the best way.
pub(crate) fn cast_the_copy(g: &mut Game, p: usize, k: usize) {
    let mut ways = options(g, p, true);
    ways.retain(|w| matches!(w.2, Act::Cast(Src::Exile(j), _) if j == k));
    let best = ways.iter().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|w| w.0 > 0.0);
    if let Some(&(_, _, act)) = best {
        do_act(g, p, act);
    }
}

fn do_act(g: &mut Game, p: usize, act: Act) -> bool {
    if let Act::Cast(Src::Hand(h), _) = act {
        if keeps_destroy(g, p, h) {
            return false;
        }
    }
    match act {
        Act::Cast(src, opts) => g.cast(p, src, opts),
        Act::Activate(id, k) => g.activate(p, id, k),
        Act::ActivateGy(gk, k) => g.activate_from_graveyard(p, gk, k),
        Act::Equip(e, t) => g.equip(p, e, t),
        Act::Cycle(h) => g.cycle(p, h),
        Act::ActivateHand(h, k) => g.activate_from_hand(p, h, k),
        Act::CopyExiled(k) => g.copy_exiled(p, k),
    }
}

/// Mana to keep open for counterspells and instant-speed answers, if that's worth more
/// than what it would cost to tap out.
/// Mana to keep open for the best instant-speed card in hand, and that card's hand slot.
fn holdup(g: &Game, p: usize, opts: &[(f32, u32, Act)], avail: u32) -> (u32, Option<usize>) {
    let _sources = g.ext.sources_memo.scope();
    let pl = &g.players[p];
    let rmhold = false;
    // Only a card the untapped mana can pay for, colours included: a counterspell's {U}{U}
    // from a tapped (or missing) blue source was "held up" for nothing (game logs: Sound
    // the Trumpets held up in 101 turn cycles, castable on opponents' turns in 24). Measured,
    // one seat changed (16,000 paired games): +0.41 ± 0.13 win-rate points for the control
    // build (Stasis Snare, Super Villain Lockup, instant removal), +0.09 ± 0.09 for the base
    // build with Sound the Trumpets. (Keeping the held card's colours untapped while the
    // rest of the turn is paid, or the hold for the whole turn once decided, measured
    // -0.1 and -0.2: holding up more costs more development than the counters win.)
    let best = (0..pl.hand.len())
        .map(|h| (h, pl.hand[h], &pl.cards[pl.hand[h] as usize]))
        .filter(|(_, _, c)| c.is(T_INSTANT) || has_flash(g, p, c))
        .filter_map(|(h, idx, c)| {
            g.ext.for_later.set(true);
            let cost = g.cast_cost(p, Src::Hand(h), CastOpts::default());
            g.ext.for_later.set(false);
            let cost = cost?;
            let why = Purpose::Spell {
                card: (p as u8, idx),
                from_hand: true,
            };
            if !g.can_pay_for(p, &cost, why) {
                return None;
            }
            let mut v = reactive_value(g, p, c);
            // Instant removal: what it would kill now (it's cast before blocks or at the
            // end of the turn before ours, not left to rot in hand).
            if rmhold && is_instant_removal(c) {
                v = v.max(spell_value(g, p, idx, false, false));
            }
            Some((v, cost, h))
        })
        .filter(|(v, _, _)| *v >= 1.5)
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let Some((value, cost, slot)) = best else {
        return (0, None);
    };
    let n = cost.total();
    if n > avail {
        return (0, None);
    }
    // The held card itself isn't part of the turn's plan while its mana is kept open:
    // casting it in the main phase with the other mana left the reserve held for nothing.
    // (Game logs: Mortify cast in the main phase with half the mana while the other half
    // stayed "held" for it, and no blocker cast. Measured, every seat changed, 8,000 games:
    // +0.3 ± 0.6 win-rate points - no measurable change, kept because it is the correct play.)
    let skip: Vec<usize> = (0..opts.len())
        .filter(|&k| matches!(opts[k].2, Act::Cast(Src::Hand(h), _) if h == slot))
        .collect();
    let full = plan_set(opts, avail, &[]).map(|x| x.1).unwrap_or(0.0);
    let held = plan_set(opts, avail - n, &skip).map(|x| x.1).unwrap_or(0.0);
    if held + value * 0.6 >= full {
        (n, Some(slot))
    } else {
        (0, None)
    }
}

/// `holdup` with no other plays to weigh it against, for tests.
#[cfg(test)]
pub(crate) fn holdup_alone(g: &Game, p: usize, avail: u32) -> (u32, Option<usize>) {
    holdup(g, p, &[], avail)
}

/// What an action is, for the log.
fn act_name(g: &Game, p: usize, act: &Act) -> String {
    match *act {
        Act::Cast(src, opts) => {
            let Some((idx, back)) = g.spell_card(p, src, opts) else {
                return format!("{:?}", act);
            };
            let c = &g.players[g.spell_list(p, src)].cards[idx as usize];
            let name = match (&c.back, back) {
                (Some(b), true) => b.name.clone(),
                _ => c.name.clone(),
            };
            match src {
                Src::Hand(_) => name,
                Src::Command(_) => format!("{} (cmdr)", name),
                Src::Graveyard(_) => format!("{} (gy)", name),
                Src::Exile(_) => format!("{} (exile)", name),
                Src::Top => format!("{} (library top)", name),
                Src::Adventure(_) => format!("{} (adventure)", name),
                Src::Prepared(_) => format!("{} (prepared)", name),
            }
        }
        Act::Activate(id, k) => match g.idx(id) {
            Some(i) => {
                let x = &g.perms[i];
                let text: String = g
                    .abilities_of(x)
                    .get(k)
                    .map(|a| a.text.chars().take(40).collect())
                    .unwrap_or_default();
                format!("{}: {}", g.perm_name(x), text)
            }
            None => format!("{:?}", act),
        },
        Act::ActivateGy(gk, _) => g.players[p]
            .graveyard
            .get(gk)
            .map(|&c| format!("{} (gy ability)", g.players[p].cards[c as usize].name))
            .unwrap_or_else(|| format!("{:?}", act)),
        Act::Equip(e, t) => match (g.idx(e), g.idx(t)) {
            (Some(e), Some(t)) => format!(
                "equip {} -> {}",
                g.perm_name(&g.perms[e]),
                g.perm_name(&g.perms[t])
            ),
            _ => format!("{:?}", act),
        },
        Act::Cycle(h) => g.players[p]
            .hand
            .get(h)
            .map(|&c| format!("cycle {}", g.players[p].cards[c as usize].name))
            .unwrap_or_else(|| format!("{:?}", act)),
        Act::ActivateHand(h, _) => g.players[p]
            .hand
            .get(h)
            .map(|&c| format!("{} (hand ability)", g.players[p].cards[c as usize].name))
            .unwrap_or_else(|| format!("{:?}", act)),
        Act::CopyExiled(k) => match g.ext.later.copied_from_exile.get(k) {
            Some(&r) => format!("copy {} (exiled)", g.card(r).name),
            None => format!("{:?}", act),
        },
    }
}

/// `p`'s commander (in the command zone or on the battlefield) has a power-up.
fn powerup_commander(g: &Game, p: usize) -> bool {
    let has = |c: &SimCard| {
        c.abilities
            .iter()
            .any(|a| matches!(a.trig, Trig::PowerUp(_)))
    };
    let pl = &g.players[p];
    pl.command.iter().any(|&(c, _)| has(&pl.cards[c as usize]))
        || g.perms.iter().any(|x| {
            x.ctrl as usize == p && x.commander > 0 && x.card.is_some_and(|r| has(g.card(r)))
        })
}

/// Permanent `i` is its controller's own commander and has a power-up (Thanos).
fn powerup_engine(g: &Game, i: usize) -> bool {
    let x = &g.perms[i];
    x.commander > 0
        && x.owner == x.ctrl
        && x.card.is_some_and(|r| {
            g.card(r)
                .abilities
                .iter()
                .any(|a| matches!(a.trig, Trig::PowerUp(_)))
        })
}

/// (`exp::ENGINE_PRECIOUS`, `exp::ENGINE_REARM`) how much losing permanent `i` in combat
/// counts for its controller, per point of its worth: 1 unless it is that seat's power-up
/// commander and the seat plays one of the experiments.
fn engine_loss(g: &Game, i: usize) -> f32 {
    let x = &g.perms[i];
    let p = x.ctrl as usize;
    let precious = exp_on(g, p, exp::ENGINE_PRECIOUS);
    let rearm = exp_on(g, p, exp::ENGINE_REARM) || !exp_on(g, p, exp::NO_POWERUP_STYLE);
    if !(precious || rearm) || !powerup_engine(g, i) {
        return 1.0;
    }
    if !x.powered {
        return if precious {
            tuned!("MSH_ENGINE_PRECIOUS", 2.5)
        } else {
            1.0
        };
    }
    if !rearm {
        return 1.0;
    }
    // Used: dying re-arms it when the lands pay for the re-cast with the power-up at its
    // reduced cost (together the power-up's full cost) and the tax.
    let full = x
        .card
        .and_then(|r| {
            g.card(r).abilities.iter().find_map(|a| match &a.trig {
                Trig::PowerUp(full) => Some(full.total()),
                _ => None,
            })
        })
        .unwrap_or(0);
    let lands = g
        .perms
        .iter()
        .filter(|y| y.ctrl as usize == p && y.is(T_LAND))
        .count() as u32;
    let recast = full + 2 * g.players[p].casts[x.commander as usize % 3] as u32;
    if lands >= recast {
        tuned!("MSH_ENGINE_REARM", 0.4)
    } else {
        1.0
    }
}

/// (`exp::ENGINE_EARLY`) a card with a repeating trigger that draws its controller cards
/// or makes mana (Tatyova's landfall, Smaug's Treasure spells).
fn engine_card(c: &SimCard) -> bool {
    c.abilities.iter().any(|a| {
        matches!(a.trig, Trig::Event(..) | Trig::Phase { .. })
            && a.effects
                .iter()
                .any(|e| matches!(e, Effect::Draw { you: true, .. } | Effect::AddMana(_)))
    })
}

/// (`exp::POWERUP_ROCK_FIRST`) casting a mana rock or a mana creature.
fn is_rock_act(g: &Game, p: usize, act: &Act) -> bool {
    let Act::Cast(src, opts) = *act else {
        return false;
    };
    let Some((idx, back)) = g.spell_card(p, src, opts) else {
        return false;
    };
    let c = &g.players[g.spell_list(p, src)].cards[idx as usize];
    !back && !c.is(T_LAND) && c.mana_ability
}

/// (`exp::DRAW_FIRST`) casting a card that draws its controller cards: as a spell, as it
/// enters, or with an ability of the permanent.
fn is_draw_act(g: &Game, p: usize, act: &Act) -> bool {
    let Act::Cast(src, opts) = *act else {
        return false;
    };
    let Some((idx, back)) = g.spell_card(p, src, opts) else {
        return false;
    };
    let c = &g.players[g.spell_list(p, src)].cards[idx as usize];
    !c.is(T_LAND)
        && spell_abilities(c, back).iter().any(|a| {
            (c.is_permanent() || matches!(a.trig, Trig::Spell))
                && a.effects
                    .iter()
                    .any(|e| matches!(e, Effect::Draw { you: true, .. }))
        })
}

/// The turn's plan: the best set of actions whose colours the mana can pay, and the one to
/// do first (the most valuable). Before combat, creature spells wait for after it - unless
/// the plan needs the mana of creatures, which would otherwise attack and not make it.
fn plan_turn(
    g: &Game,
    p: usize,
    post: bool,
    opts: &[(f32, u32, Act)],
    budget: u32,
) -> Option<(usize, f32)> {
    let _sources = g.ext.sources_memo.scope();
    // A creature cast with its power-up is listed twice (with and without the power-up):
    // plan with each version and keep the better plan.
    let mut twins: Vec<(usize, usize)> = Vec::new();
    for i in 1..opts.len() {
        // (The two versions are listed one after the other.)
        if let (Act::Cast(s1, o1), Act::Cast(s2, o2)) = (opts[i - 1].2, opts[i].2) {
            if s1 == s2 && o1.back == o2.back {
                twins.push((i - 1, i));
            }
        }
    }
    let (set, total) = if twins.is_empty() {
        plan_payable(g, p, opts, budget, Vec::new())?
    } else {
        let plain = plan_payable(g, p, opts, budget, twins.iter().map(|t| t.1).collect());
        let both = plan_payable(g, p, opts, budget, twins.iter().map(|t| t.0).collect());
        match (plain, both) {
            (Some(a), Some(b)) => {
                if b.1 > a.1 {
                    b
                } else {
                    a
                }
            }
            (a, b) => a.or(b)?,
        }
    };
    let creature_mana = !post && {
        let cost: u32 = set.iter().map(|&i| opts[i].1).sum();
        let other: u32 = g
            .sources(p)
            .iter()
            .filter(|s| !g.perms[s.0].is_creature())
            .map(|s| s.2 as u32)
            .sum::<u32>()
            + g.players[p].pool as u32;
        cost > other
    };
    // (Experiment) a power-up that clears a blocker goes first, before combat.
    let clearing = (!post && exp_on(g, p, exp::POWERUP_PRECOMBAT))
        .then(|| {
            set.iter().copied().find(|&i| {
                let cast = twins.iter().any(|t| t.1 == i);
                powerup_clears_blocker(g, p, &opts[i].2, cast)
            })
        })
        .flatten();
    let first = match clearing {
        Some(i) => i,
        None => set
            .iter()
            .copied()
            .filter(|&i| post || creature_mana || !waits_for_combat(g, p, &opts[i].2))
            .max_by(|&a, &b| opts[a].0.partial_cmp(&opts[b].0).unwrap())?,
    };
    // Colours the rest of the plan needs: generic costs are paid from other sources.
    let rest: Vec<Mana> = set
        .iter()
        .filter(|&&i| i != first)
        .filter_map(|&i| act_cost(g, p, &opts[i].2))
        .collect();
    let mut keep = rest.iter().fold(0u8, |a, m| a | pip_mask(m));
    let mut follow = rest.iter().fold(Mana::default(), |a, m| mana_sum(a, m));
    // A creature cast to use its power-up at once: the power-up's colours (and {C}) stay
    // untapped while the spell is paid.
    if twins.iter().any(|t| t.1 == first) {
        if let Some(r) = twin_powerup_cost(g, p, &opts[first].2) {
            keep |= pip_mask(&r) | if r.colorless > 0 { COLORLESS } else { 0 };
            follow = mana_sum(follow, &r);
        }
    }
    g.ext.reserve.set(keep);
    g.ext.follow.set(follow);
    Some((first, total))
}

/// (`exp::POWERUP_PRECOMBAT`) Would this power-up - the cast with it (`cast`) or the
/// activation - destroy an opposing creature that could block one of our creatures able
/// to attack now?
fn powerup_clears_blocker(g: &Game, p: usize, act: &Act, cast: bool) -> bool {
    let (a, src): (&SimAbility, Option<u32>) = match *act {
        Act::Cast(s, o) if cast => {
            let Some((idx, false)) = g.spell_card(p, s, o) else {
                return false;
            };
            let c = &g.players[g.spell_list(p, s)].cards[idx as usize];
            let Some(a) = c
                .abilities
                .iter()
                .find(|a| matches!(a.trig, Trig::PowerUp(_)))
            else {
                return false;
            };
            (a, None)
        }
        Act::Activate(id, k) => {
            let Some(i) = g.idx(id) else { return false };
            let Some(a) = g.abilities_of(&g.perms[i]).get(k) else {
                return false;
            };
            if !matches!(a.trig, Trig::PowerUp(_)) {
                return false;
            }
            (a, Some(id))
        }
        _ => return false,
    };
    let attackers: Vec<usize> = (0..g.perms.len())
        .filter(|&i| g.perms[i].ctrl as usize == p && Some(g.perms[i].id) != src && g.can_attack(i))
        .collect();
    if attackers.is_empty() {
        return false;
    }
    let blocks = |b: usize| attackers.iter().any(|&at| g.can_block(b, at));
    let theirs = |i: usize| {
        let x = &g.perms[i];
        x.ctrl as usize != p && x.is_creature() && !x.has(INDESTRUCTIBLE) && Some(x.id) != src
    };
    let text = a.text.as_str();
    if text.contains("odd or even") {
        let (odd, _) = best_parity(g, p, src);
        return (0..g.perms.len())
            .filter(|&i| theirs(i) && (perm_mv(g, &g.perms[i]) % 2 == 1) == odd)
            .any(blocks);
    }
    a.effects.iter().any(|e| match e {
        Effect::Destroy(t) | Effect::Exile { target: t, .. } if t.kind == Kind::Creature => {
            (0..g.perms.len()).any(|i| theirs(i) && blocks(i))
        }
        _ => false,
    })
}

/// The reduced power-up cost of the creature a cast action puts onto the battlefield.
fn twin_powerup_cost(g: &Game, p: usize, act: &Act) -> Option<Mana> {
    let Act::Cast(src, o) = *act else {
        return None;
    };
    let (idx, back) = g.spell_card(p, src, o)?;
    if back {
        return None;
    }
    let c = &g.players[g.spell_list(p, src)].cards[idx as usize];
    c.abilities.iter().find_map(|a| match &a.trig {
        Trig::PowerUp(full) => Some(powerup_cost_on_entry(g, p, c, full)),
        _ => None,
    })
}

/// `plan_set`, dropping the action worth least for its mana while the set's colours can't
/// be paid together.
fn plan_payable(
    g: &Game,
    p: usize,
    opts: &[(f32, u32, Act)],
    budget: u32,
    mut skip: Vec<usize>,
) -> Option<(Vec<usize>, f32)> {
    let fixed = skip.len();
    loop {
        let (set, total) = plan_set(opts, budget, &skip)?;
        if set.len() < 2 || skip.len() >= fixed + 3 {
            return Some((set, total));
        }
        let costs: Option<Vec<Mana>> = set.iter().map(|&i| act_cost(g, p, &opts[i].2)).collect();
        let fits = costs.is_some_and(|c| {
            let sum = c.iter().fold(Mana::default(), |a, m| mana_sum(a, m));
            g.can_pay(p, &sum)
        });
        if fits {
            return Some((set, total));
        }
        // Drop the action worth the least for its mana and plan again.
        let worst = set
            .iter()
            .copied()
            .min_by(|&a, &b| {
                let r = |i: usize| opts[i].0 / opts[i].1.max(1) as f32;
                r(a).partial_cmp(&r(b)).unwrap()
            })
            .unwrap();
        skip.push(worst);
    }
}

/// What spending `k` of `p`'s mana now (in combat, on a trigger or a tax) costs the rest of
/// the turn: the post-combat plan's value with all the mana, minus with `k` less. (Not our
/// turn, or nothing left to cast: nothing.)
pub fn post_combat_loss(g: &Game, p: usize, k: u32) -> f32 {
    if k == 0 || g.active != p {
        return 0.0;
    }
    let _sources = g.ext.sources_memo.scope();
    let avail = g.mana_available(p);
    if k > avail {
        return 1000.0;
    }
    // Already valuing the rest of the turn (a spell in that plan whose paid enter trigger
    // would price its mana against the same plan): the flat price only.
    if g.ext.planning_rest.replace(true) {
        return 0.0;
    }
    let opts = options(g, p, true);
    let worth = |b: u32| plan_payable(g, p, &opts, b, Vec::new()).map_or(0.0, |x| x.1);
    let full = worth(avail);
    let loss = if full <= 0.0 {
        0.0
    } else {
        (full - worth(avail - k)).max(0.0)
    };
    g.ext.planning_rest.set(false);
    loss
}

/// How many of these optional paid modes (their values, best first; `n` mana each) to pay
/// for: the count whose total beats what that mana would have cast later in the turn.
pub fn modes_worth_paying(g: &Game, p: usize, vals: &[f32], n: u32) -> usize {
    if g.active != p {
        return vals.len();
    }
    let _sources = g.ext.sources_memo.scope();
    let avail = g.mana_available(p);
    let opts = options(g, p, true);
    let worth = |b: u32| plan_payable(g, p, &opts, b, Vec::new()).map_or(0.0, |x| x.1);
    let full = worth(avail);
    let mut best = (0.0f32, 0usize);
    let mut sum = 0.0;
    for (k, v) in vals.iter().enumerate() {
        let paid = n * (k as u32 + 1);
        if paid > avail {
            break;
        }
        sum += v;
        let net = sum - (full - worth(avail - paid)).max(0.0);
        if net > best.0 {
            best = (net, k + 1);
        }
    }
    best.1
}

/// A main phase: land, then the best plan for the mana, re-planned after each action.
pub fn main_phase(g: &mut Game, p: usize, post: bool) {
    g.ext.at.new_main();
    main_phase_on(g, p, post);
}

/// The rest of a main phase, from where `GameExtra::at` says it is (`Game::play_on`).
pub(crate) fn main_phase_on(g: &mut Game, p: usize, post: bool) {
    if !g.ext.at.done {
        main_phase_inner(g, p, post);
    }
    g.ext.reserve.set(0);
    g.ext.follow.set(Mana::default());
    // Mana empties from the pool between steps and phases.
    g.players[p].pool = 0;
}

/// What one land entering under `p`'s control sets off on `p`'s side: the landfall
/// abilities of `p`'s permanents ("whenever a land you control enters"), each as its
/// effect is worth now (`exp::LANDFALL_VALUE`).
fn landfall_worth(g: &Game, p: usize) -> f32 {
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p)
        .flat_map(|x| {
            g.abilities_of(x)
                .iter()
                .filter(|a| {
                    has!(a.text, "whenever a land you control enters")
                        || has!(a.text, "whenever one or more lands you control enter")
                        || a.text.starts_with("landfall")
                })
                .map(|a| ability_now(g, p, a, None).max(0.0))
                .collect::<Vec<f32>>()
        })
        .sum()
}

/// A permanent with landfall in hand or the command zone that the mana pays for now
/// (`exp::LANDFALL_PLANNED`): the most valuable one.
fn landfall_castable(g: &Game, p: usize) -> Option<Src> {
    let landfall = |c: &SimCard| {
        c.is_permanent()
            && c.abilities.iter().any(|a| {
                has!(a.text, "whenever a land you control enters")
                    || has!(a.text, "whenever one or more lands you control enter")
                    || a.text.starts_with("landfall")
            })
    };
    let pl = &g.players[p];
    let mut cands: Vec<(Src, f32)> = Vec::new();
    for (h, &idx) in pl.hand.iter().enumerate() {
        let c = &pl.cards[idx as usize];
        if !c.is(T_LAND) && landfall(c) {
            cands.push((Src::Hand(h), card_worth(g, p, c)));
        }
    }
    for (k, &(idx, _)) in pl.command.iter().enumerate() {
        let c = &pl.cards[idx as usize];
        if landfall(c) {
            cands.push((Src::Command(k), card_worth(g, p, c)));
        }
    }
    cands
        .into_iter()
        .filter(|(src, _)| {
            g.cast_cost(p, *src, CastOpts::default())
                .is_some_and(|m| g.can_pay(p, &m))
        })
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
        .map(|(src, _)| src)
}

/// (`exp::LOOKAHEAD`) The action to take now, or None to end the main phase: the plan's
/// `pick`, stopping, and the other affordable actions worth most by the bot's own numbers,
/// each tried on copies of the game (`search::best`).
fn look_ahead(
    g: &mut Game,
    p: usize,
    opts: &[(f32, u32, Act)],
    pick: Option<usize>,
    cfg: super::search::Config,
) -> Option<usize> {
    let avail = g.mana_available(p);
    let mut rest: Vec<usize> = (0..opts.len())
        .filter(|&k| Some(k) != pick && opts[k].1 <= avail)
        .collect();
    rest.sort_by(|&a, &b| opts[b].0.partial_cmp(&opts[a].0).unwrap());
    let mut moves = vec![pick];
    if pick.is_some() {
        moves.push(None);
    }
    moves.extend(rest.into_iter().map(Some));
    moves.truncate(cfg.width);
    // (One action or none: scored over 430 decisions, the search gained nothing there.)
    if moves.len() < 3 {
        return pick;
    }
    let make = |c: &mut Game, m: usize| match moves[m] {
        Some(k) => {
            // (Only the plan's own first action has mana set aside for what follows it.)
            if m > 0 {
                c.ext.reserve.set(0);
                c.ext.follow.set(Mana::default());
            }
            take_act(c, p, opts[k].2);
        }
        None => c.end_main_phase(),
    };
    // (In the Play tab a game played again takes what it chose before.)
    let best = g.looked(super::search::deal_seed(g, p, 0), || {
        super::search::best(g, p, moves.len(), cfg, make)
    });
    let best = if best < moves.len() { best } else { 0 };
    if best > 0 {
        g.ext.reserve.set(0);
        g.ext.follow.set(Mana::default());
        if g.log.is_some() {
            let name = |m: Option<usize>| m.map_or("nothing".into(), |k| act_name(g, p, &opts[k].2));
            let (took, own) = (name(moves[best]), name(pick));
            g.note(|| format!("AI P{} looks ahead: {} instead of {}", p, took, own));
        }
    }
    moves[best]
}

/// The plays the network weighs: the plan's `pick`, stopping, and the other affordable
/// actions worth most by the bot's own numbers.
fn learned_moves(ch: &super::learned::Choice, pick: Option<usize>) -> Vec<Option<usize>> {
    let mut rest: Vec<usize> = (0..ch.opts.len())
        .filter(|&k| Some(k) != pick && ch.opts[k].1 <= ch.avail && ch.opts[k].0 > 0.3)
        .collect();
    rest.sort_by(|&a, &b| ch.opts[b].0.partial_cmp(&ch.opts[a].0).unwrap());
    let mut moves = vec![pick];
    if pick.is_some() {
        moves.push(None);
    }
    moves.extend(rest.into_iter().map(Some));
    moves.truncate(8);
    moves
}

/// (`exp::LEARNED`) The action to take now, or None to end the main phase, by the network.
fn learned_choice(
    g: &mut Game,
    ch: &mut super::learned::Choice,
    pick: Option<usize>,
) -> Option<usize> {
    let moves = learned_moves(ch, pick);
    // (One action or none: it learned nothing about those.)
    if moves.len() < 3 {
        return pick;
    }
    ch.plan = plan_worth(ch.opts, ch.budget, None);
    let best = super::learned::best(g, ch, &moves);
    if best > 0 {
        // (Only the plan's own first action has mana set aside for what follows it.)
        g.ext.reserve.set(0);
        g.ext.follow.set(Mana::default());
        if g.log.is_some() {
            let name = |m: Option<usize>| m.map_or("nothing".into(), |k| act_name(g, ch.p, &ch.opts[k].2));
            let (took, own) = (name(moves[best]), name(pick));
            g.note(|| format!("AI P{} has learned: {} instead of {}", ch.p, took, own));
        }
    }
    moves[best]
}

/// (`exp::TEACH`) Tries every play of a third of the choices on `MSH_TEACH_DEALS` deals, each
/// played to the end of the game, and writes them down: how many plays, the seat, the round,
/// the board, and for each play its lead over the bot's own and that lead's standard error, and
/// its numbers. The lead is `MSH_TEACH_WON` parts games won (1 or 0) and the rest the win chance
/// `MSH_TEACH_ROUNDS` rounds on: the chance alone misjudges some plays, games won alone are
/// noisy. With `TEACH_FOLLOW` it returns the play with the best chance. Scores worked out
/// before are taken from there (`teach::scores`).
fn teach_choice(
    g: &mut Game,
    ch: &mut super::learned::Choice,
    pick: Option<usize>,
) -> Option<Option<usize>> {
    use super::learned::{self, teach};
    let p = ch.p;
    let moves = learned_moves(ch, pick);
    let one_in = tuned!("MSH_TEACH_ONE_IN", 3.0) as u64;
    if moves.len() < 3
        || !teach::on()
        || !(g.tick / 7 + g.next_id as u64 * 5 + g.round as u64).is_multiple_of(one_in)
    {
        return None;
    }
    ch.plan = plan_worth(ch.opts, ch.budget, None);
    let deals = tuned!("MSH_TEACH_DEALS", 3.0) as u32;
    let rounds = tuned!("MSH_TEACH_ROUNDS", 2.0) as u32;
    let share = tuned!("MSH_TEACH_WON", 0.5) as f64;
    let mut t = teach::scores(moves.len(), || {
        let make = |c: &mut Game, m: usize| match moves[m] {
            Some(k) => {
                if m > 0 {
                    c.ext.reserve.set(0);
                    c.ext.follow.set(Mana::default());
                }
                take_act(c, p, ch.opts[k].2);
            }
            None => c.end_main_phase(),
        };
        super::search::table(g, p, moves.len(), deals, rounds, make)
    });
    let won = t.split_off(t.len() / 2);
    teach::put(&[moves.len() as f32, p as f32, g.round as f32]);
    teach::put(&learned::state(g, ch));
    let d = t.len() as f64;
    let mut best = (0, 0.0);
    // Mean and its standard error.
    let stat = |leads: &[f64]| {
        let mean = leads.iter().sum::<f64>() / d;
        let sq = leads.iter().map(|x| x * x).sum::<f64>() / d;
        (mean, ((sq - mean * mean).max(0.0) / (d - 1.0)).sqrt())
    };
    for (m, &k) in moves.iter().enumerate() {
        let chance: Vec<f64> = t.iter().map(|r| r[m] - r[0]).collect();
        let (mean, se) = stat(&chance);
        if mean > se && mean > best.1 {
            best = (m, mean);
        }
        let both = won.iter().zip(chance).map(|(r, c)| share * (r[m] - r[0]) + (1.0 - share) * c);
        let (lead, se) = stat(&both.collect::<Vec<_>>());
        teach::put(&[lead as f32, se as f32]);
        teach::put(&learned::cand(g, ch, k, m == 0));
    }
    if best.0 == 0 || !exp_on(g, p, exp::TEACH_FOLLOW) {
        return None;
    }
    g.ext.reserve.set(0);
    g.ext.follow.set(Mana::default());
    Some(moves[best.0])
}

fn main_phase_inner(g: &mut Game, p: usize, post: bool) {
    // (How many actions were taken and which failed is kept in the game, for its copies.)
    while g.ext.at.actions < 30 {
        // (After a question asked during the last action: the hint's play-outs mustn't know
        // the rest of this hand.)
        g.fork_check(false);
        g.keep_copy();
        g.ext.at.actions += 1;
        if !g.players[p].alive || g.alive_count() <= 1 {
            return;
        }
        // (Experiment) the land waits for the plan when a landfall permanent is affordable.
        let land_left = g.land_left(p);
        let defer_land = land_left
            && exp_on(g, p, exp::LANDFALL_PLANNED)
            && landfall_castable(g, p).is_some()
            && choose_land(g, p).is_some();
        if land_left && !defer_land {
            // Lands from the graveyard (Mole Man, Muldrotha) or exile first: they're free
            // cards; the hand's lands wait.
            if let Some(k) = other_zone_land(g, p) {
                g.play_land_from(p, k);
                continue;
            }
            if let Some(h) = choose_land(g, p) {
                g.play_land(p, h);
                continue;
            }
        }
        // A rock that makes more than it costs (Sol Ring): cast first, it pays for itself
        // and leaves more mana for the rest of the turn.
        if let Some(h) = (0..g.players[p].hand.len()).find(|&h| {
            let c = &g.players[p].cards[g.players[p].hand[h] as usize];
            c.is(T_ARTIFACT)
                && !c.is(T_CREATURE)
                && c.mana_ability
                && !c.enters_tapped
                && c.mana_amount as u32 > c.cost.total()
                && g.cast_cost(p, Src::Hand(h), CastOpts::default())
                    .is_some_and(|m| g.can_pay(p, &m))
        }) {
            if g.cast(p, Src::Hand(h), CastOpts::default()) {
                continue;
            }
        }
        // A rock that makes mana the turn it enters (Mind Stone, Commander's Sphere) costs
        // only the difference this turn: cast first when the rest of the turn still fits.
        if let Some(h) = rock_first(g, p, post) {
            if g.cast(p, Src::Hand(h), CastOpts::default()) {
                continue;
            }
        }
        if !post && g.stats.is_some() {
            g.audit_mana_avail(p);
        }
        let mut opts: Vec<(f32, u32, Act)> = options(g, p, post);
        if !g.ext.at.failed.is_empty() {
            opts.retain(|o| !g.ext.at.failed.contains(&format!("{:?}", o.2)));
        }
        if opts.is_empty() {
            return;
        }
        let avail = g.mana_available(p);
        // A commander with a power-up waits for a turn it comes with the power-up or another
        // play.
        if !exp_on(g, p, exp::NO_POWERUP_WAIT) && g.round <= 8 {
            let is_cmd = |o: &(f32, u32, Act)| matches!(o.2, Act::Cast(Src::Command(_), _));
            let pl = &g.players[p];
            let waits_for = pl.hand.iter().any(|&c| !pl.cards[c as usize].is(T_LAND));
            let keep: Vec<bool> = (0..opts.len())
                .map(|k| {
                    let o = &opts[k];
                    if !is_cmd(o) || !waits_for {
                        return true;
                    }
                    let Act::Cast(src, _) = o.2 else {
                        return true;
                    };
                    // Only a commander that has a power-up waits.
                    if twin_powerup_cost(g, p, &o.2).is_none() {
                        return true;
                    }
                    // Listed twice: the second is the cast with its power-up.
                    let twin = opts
                        .iter()
                        .filter(|x| matches!(x.2, Act::Cast(s, _) if s == src))
                        .count()
                        >= 2;
                    twin || opts
                        .iter()
                        .any(|x| !is_cmd(x) && x.0 > 0.3 && x.1 + o.1 <= avail)
                })
                .collect();
            let mut k = 0;
            opts.retain(|_| {
                k += 1;
                keep[k - 1]
            });
            if opts.is_empty() {
                return;
            }
        }
        // (Combat AI: mana for the attack taxes our planned swing pays.)
        let tax_keep = if post { 0 } else { attack_tax_reserve(g, p) };
        let (hold, held_slot) = holdup(g, p, &opts, avail);
        if let Some(slot) = held_slot {
            opts.retain(|o| !matches!(o.2, Act::Cast(Src::Hand(h), _) if h == slot));
            if opts.is_empty() {
                return;
            }
        }
        let reserve = hold + tax_keep;
        if reserve > 0 {
            g.note(|| format!("AI P{} holds up {} mana", p, reserve));
        }
        // The whole turn is planned together; before combat, only its pre-combat parts happen.
        let budget = avail.saturating_sub(reserve);
        // (Experiment) an engine commander comes as early as the mana allows.
        if exp_on(g, p, exp::ENGINE_EARLY)
            && g.round <= tuned!("MSH_ENGINE_EARLY_ROUND", 6.0) as u32
        {
            let pl = &g.players[p];
            for o in opts.iter_mut() {
                if let Act::Cast(Src::Command(k), _) = o.2 {
                    let engine = pl
                        .command
                        .get(k)
                        .is_some_and(|&(c, _)| engine_card(&pl.cards[c as usize]));
                    if o.0 > 0.3 && engine {
                        o.0 += 50.0;
                    }
                }
            }
        }
        // (`MSH_DRAW_CMD=1`: not on a turn the commander can be cast - it keeps its place.)
        let cmd_now = tuned!("MSH_DRAW_CMD", 0.0) > 0.0
            && opts
                .iter()
                .any(|o| o.0 > 0.3 && matches!(o.2, Act::Cast(Src::Command(_), _)));
        let draw_first = (exp_on(g, p, exp::DRAW_FIRST)
            || (!exp_on(g, p, exp::NO_POWERUP_DRAW) && powerup_commander(g, p)))
            && !cmd_now
            && g.round <= tuned!("MSH_DRAW_ROUND", 6.0) as u32;
        if draw_first {
            // (Experiment) an X draw spell's bonus only at its largest affordable X.
            let small_x: Vec<bool> = if exp_on(g, p, exp::FINALE_X) {
                let biggest = |src: Src, back: bool| {
                    opts.iter()
                        .filter(|o| o.1 <= budget)
                        .filter_map(|o| match o.2 {
                            Act::Cast(s, co) if s == src && co.back == back => co.x,
                            _ => None,
                        })
                        .max()
                };
                opts.iter()
                    .map(|o| match o.2 {
                        Act::Cast(s, co) => {
                            co.x.is_some_and(|x| biggest(s, co.back).is_some_and(|m| x < m))
                        }
                        _ => false,
                    })
                    .collect()
            } else {
                vec![false; opts.len()]
            };
            for (k, o) in opts.iter_mut().enumerate() {
                if o.0 > 0.3 && !small_x[k] && is_draw_act(g, p, &o.2) {
                    o.0 += tuned!("MSH_DRAW_BONUS", 50.0);
                }
            }
        }
        // (Experiment) a power-up commander's deck: mana rocks before the card draw.
        if exp_on(g, p, exp::POWERUP_ROCK_FIRST)
            && g.round <= tuned!("MSH_ROCK_ROUND", 5.0) as u32
            && powerup_commander(g, p)
        {
            for o in opts.iter_mut() {
                if o.0 > 0.3 && is_rock_act(g, p, &o.2) {
                    o.0 += 100.0;
                }
            }
        }
        // (The learned pilot reads the values without that bonus.)
        let learned = !post && exp_on(g, p, exp::LEARNED);
        let teaching = !post && !g.ext.playout && exp_on(g, p, exp::TEACH) && tuned!("MSH_TEACH_BLOCKS", 0.0) == 0.0;
        let attacks_only = teaching && tuned!("MSH_TEACH_ATTACK", 0.0) > 0.0;
        let raw = if learned || teaching { opts.clone() } else { Vec::new() };
        if exp_on(g, p, exp::CREATURES_FIRST) {
            let pl = &g.players[p];
            for o in opts.iter_mut().filter(|o| o.0 > 0.3) {
                if let Act::Cast(Src::Hand(h), _) = o.2 {
                    if pl.cards[pl.hand[h] as usize].is(T_CREATURE) {
                        o.0 += CREATURES_FIRST_BONUS;
                    }
                }
            }
        }
        let pick = plan_turn(g, p, post, &opts, budget);
        if g.log.is_some() {
            let mut order: Vec<usize> = (0..opts.len()).collect();
            order.sort_by(|&a, &b| opts[b].0.partial_cmp(&opts[a].0).unwrap());
            let list: Vec<String> = order
                .iter()
                .take(8)
                .map(|&k| {
                    format!(
                        "{} v{:.1} c{}",
                        act_name(g, p, &opts[k].2),
                        opts[k].0,
                        opts[k].1
                    )
                })
                .collect();
            let more = opts.len().saturating_sub(8);
            let chosen = match pick {
                Some((i, total)) => {
                    format!("{} (plan worth {:.1})", act_name(g, p, &opts[i].2), total)
                }
                None if post => "nothing (no plan worth it)".into(),
                None => "nothing before combat".into(),
            };
            g.note(|| {
                format!(
                    "AI P{} {} options ({} mana{}): {}{} -> {}",
                    p,
                    if post { "post-combat" } else { "main" },
                    avail,
                    if reserve > 0 {
                        format!(", holding {}", reserve)
                    } else {
                        String::new()
                    },
                    list.join(" | "),
                    if more > 0 {
                        format!(" | +{} more", more)
                    } else {
                        String::new()
                    },
                    chosen
                )
            });
        }
        // (Experiment) a deferred land: the landfall permanent first if the plan starts with
        // it, else the land now (and plan again with its mana).
        let landfall_first = defer_land
            && pick.is_some_and(|(i, _)| match opts[i].2 {
                Act::Cast(src, co) => g
                    .spell_card(p, src, co)
                    .map(|(idx, _)| &g.players[g.spell_list(p, src)].cards[idx as usize])
                    .is_some_and(|c| {
                        c.is_permanent()
                            && c.abilities.iter().any(|a| {
                                has!(a.text, "whenever a land you control enters")
                                    || has!(a.text, "whenever one or more lands you control enter")
                                    || a.text.starts_with("landfall")
                            })
                    }),
                _ => false,
            });
        if defer_land && !landfall_first {
            if let Some(h) = choose_land(g, p) {
                g.play_land(p, h);
                continue;
            }
        }
        let mut pick = pick.map(|(i, _)| i);
        if learned || teaching {
            // (`plan` is worked out once there is something to choose.)
            let mut ch = super::learned::Choice { p, opts: &raw, avail, budget, plan: 0.0 };
            // (Training scores every play against the ordinary bot's, the network playing on.)
            let taught = if teaching && !attacks_only { teach_choice(g, &mut ch, pick) } else { None };
            pick = match taught {
                Some(t) => t,
                None if learned => learned_choice(g, &mut ch, pick),
                None => pick,
            };
        }
        // (After combat the search gained nothing; a copy never searches itself.)
        if !post && !g.ext.playout {
            let cfg = if exp_on(g, p, exp::LOOKAHEAD_DEEP) {
                Some(super::search::DEEP)
            } else {
                exp_on(g, p, exp::LOOKAHEAD).then_some(super::search::QUICK)
            };
            if let Some(cfg) = cfg {
                pick = look_ahead(g, p, &opts, pick, cfg);
            }
        }
        let Some(i) = pick else {
            if !post && !g.ext.playout && exp_on(g, p, exp::ATTACK_LOOK) {
                attack::look(g, p);
            }
            if teaching && attacks_only {
                attack::teach_attack(g, p);
            }
            return;
        };
        take_act(g, p, opts[i].2);
    }
}

/// Does what the main phase picked; an action that couldn't be done isn't tried again in
/// this main phase.
pub(crate) fn take_act(g: &mut Game, p: usize, act: Act) {
    let ok = do_act(g, p, act);
    g.ext.reserve.set(0);
    g.ext.follow.set(Mana::default());
    if !ok {
        g.note(|| format!("   P{} couldn't do {:?}", p, act));
        g.ext.at.failed.push(format!("{:?}", act));
    }
}

// ------------------------------------------------------------ instant speed

/// Casts an instant from hand aimed at `focus` (if any). True if it was cast.
/// "Change the target of target spell or ability with a single target" (Bolt Bend) for a
/// harmful spell or ability aimed at player `owner`: cast if it's in hand and castable;
/// true if it resolved (the caller moves the target to player `alt`). The player at the
/// table is asked, told that `by` is what targets them.
pub fn redirect_player(g: &mut Game, owner: usize, caster: usize, alt: usize, by: &str) -> bool {
    if g.ext.split_second || owner == caster {
        return false;
    }
    let Some(h) = redirect_in_hand(g, owner) else {
        return false;
    };
    if g.is_human(owner) {
        let name = &g.players[owner].cards[g.players[owner].hand[h] as usize].name;
        let prompt = format!("{by} targets you. Cast {name} to make its target P{alt}?");
        if !g.h_yes(owner, &prompt, true) {
            return false;
        }
    }
    g.ext.redirected = false;
    if !cast_redirect(g, owner, h, None, "redirect the spell or ability aimed at it") {
        return false;
    }
    std::mem::take(&mut g.ext.redirected)
}

fn cast_instant(g: &mut Game, p: usize, h: usize, focus: Option<u32>, why: &str) -> bool {
    if g.log.is_some() {
        let name = g.players[p].cards[g.players[p].hand[h] as usize]
            .name
            .clone();
        let at = focus
            .map(|id| format!(" at {}", g.id_desc(id)))
            .unwrap_or_default();
        g.note(|| format!("AI P{} instant-speed {}{} ({})", p, name, at, why));
    }
    if keeps_destroy(g, p, h) {
        return false;
    }
    g.focus = focus;
    let ok = g.cast(p, Src::Hand(h), CastOpts::default());
    g.focus = None;
    ok
}

/// Would `p` lose the game at once without the permanents that `gone` tells? (0 life or less,
/// ten poison counters or 21 commander damage, and something that holds the loss off.) `gain`:
/// the life it gets as they go.
fn kept_alive_by(g: &Game, p: usize, gain: i32, gone: impl Fn(&super::state::Perm) -> bool) -> bool {
    let pl = &g.players[p];
    let out = pl.poison >= 10 || pl.cmd_damage.iter().flatten().any(|&d| d >= 21);
    if !out && pl.life as i32 + gain > 0 {
        return false;
    }
    let stays = |f: &dyn Fn(&super::state::Perm) -> bool| g.perms.iter().any(|x| x.ctrl as usize == p && !gone(x) && f(x));
    let never = |x: &super::state::Perm| g.perm_rules(x) & super::compile::R_CANT_LOSE != 0;
    let no_life = |x: &super::state::Perm| {
        let says = |a: &SimAbility| matches!(a.trig, Trig::Static) && a.text.contains("you don't lose the game for having 0 or less life");
        g.abilities_of(x).iter().any(says)
    };
    !stays(&never) && (out || !stays(&no_life))
}

/// Would `p` be sorry to cast `c`, even for free: a Saga whose first chapter costs it more
/// than the rest is worth, or a spell that destroys what alone keeps it from losing?
pub(crate) fn regrets(g: &Game, p: usize, c: &SimCard) -> bool {
    if c.is(T_SAGA) && saga_value(g, p, &c.abilities, 0) < 0.0 {
        return true;
    }
    kept_alive_by(g, p, 0, |_| true)
        && c.abilities
            .iter()
            .any(|a| matches!(a.trig, Trig::Spell | Trig::Enters) && ability_now(g, p, a, None) < -500.0)
}

/// The noncreature spell `p` would cast for free (Brazen Bluff), the best in hand.
pub(crate) fn free_noncreature(g: &Game, p: usize) -> Option<usize> {
    let pl = &g.players[p];
    let free = CastOpts { free: true, ..Default::default() };
    let worth = |h: usize| pl.cards[pl.hand[h] as usize].value;
    (0..pl.hand.len())
        .filter(|&h| {
            let c = &pl.cards[pl.hand[h] as usize];
            !c.is(T_LAND | T_CREATURE)
                && !c.cost.x
                && !is_reactive_only(c)
                && g.can_cast(p, Src::Hand(h), free)
                && g.free_cast_useful(p, (p as u8, pl.hand[h]))
        })
        .max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
}

/// Does `p` answer the spell `s` with the Brazen Bluff in hand slot `h`? For a good spell to
/// cast instead, or a spell worth stopping if there is a hand to bluff with.
pub(crate) fn would_bluff(g: &Game, p: usize, s: &super::later::Bluffed) -> bool {
    let pl = &g.players[p];
    let free = free_noncreature(g, p).map_or(0.0, |k| pl.cards[pl.hand[k] as usize].value);
    let threat = spell_threat(g, p, s.caster as usize, s.card, s.back);
    let counter = !s.safe && pl.hand.iter().any(|&c| is_counter(&pl.cards[c as usize]));
    free >= 2.0 || threat >= 4.5 && (counter || pl.hand.len() > 2)
}

/// Does its caster exile the spell `s` rather than let `p` cast one for free? They don't know
/// `p`'s hand: the more cards, the likelier a good one.
pub(crate) fn yields_to_bluff(g: &Game, p: usize, s: &super::later::Bluffed) -> bool {
    let feared = 0.6 * g.players[p].hand.len().min(5) as f32;
    g.card(s.card).value < feared
}

fn hand_find(g: &Game, p: usize, f: impl Fn(&SimCard) -> bool) -> Option<usize> {
    hand_find_with(g, p, CastOpts::default(), f)
}

fn hand_find_with(g: &Game, p: usize, opts: CastOpts, f: impl Fn(&SimCard) -> bool) -> Option<usize> {
    let pl = &g.players[p];
    (0..pl.hand.len()).find(|&h| {
        let c = &pl.cards[pl.hand[h] as usize];
        f(c) && g.can_cast(p, Src::Hand(h), opts)
    })
}

/// How bad it would be for `o` if the spell resolves.
fn spell_threat(g: &Game, o: usize, caster: usize, card: CardRef, back: bool) -> f32 {
    let c = g.card(card);
    let w = weight(g, o, caster);
    if !back && c.is_permanent() {
        return c.value * w * 0.8;
    }
    let mut v = 0.0;
    for e in effects_of(c, back) {
        match e {
            Effect::Destroy(t) | Effect::Exile { target: t, .. } if t.mass => {
                let mine: f32 = (0..g.perms.len())
                    .filter(|&i| g.perms[i].ctrl as usize == o && g.perms[i].is_creature())
                    .map(|i| perm_value(g, i))
                    .sum();
                v += mine;
            }
            Effect::Destroy(t) | Effect::Exile { target: t, .. } | Effect::Bounce(t)
                if t.hits_their_creatures() =>
            {
                // Would it hit my best thing?
                let best = (0..g.perms.len())
                    .filter(|&i| g.perms[i].ctrl as usize != caster)
                    .max_by(|&a, &b| perm_value(g, a).partial_cmp(&perm_value(g, b)).unwrap());
                if best.is_some_and(|i| g.perms[i].ctrl as usize == o) {
                    v += best.map(|i| perm_value(g, i)).unwrap_or(0.0);
                }
            }
            Effect::Draw { amount, .. } => v += amount.n as f32 * 0.8 * w,
            Effect::ExtraCombat | Effect::GainControl(_) | Effect::Reanimate => v += 4.0 * w,
            e => v += effect_value(e) * 0.5 * w,
        }
    }
    v
}

/// Would the spell `card` that `caster` is casting take the last of `o`'s life as it
/// resolves: a drain or burn at each opponent, or at `o` as its announced target?
fn deadly_to(g: &Game, o: usize, caster: usize, card: CardRef, back: bool) -> bool {
    let c = g.card(card);
    if !back && c.is_permanent() {
        return false;
    }
    let targets = match g.stack.last().map(|top| &top.kind) {
        Some(super::state::StackKind::Spell(s)) if (s.list as u8, s.idx) == card => {
            s.targets.as_ref()
        }
        _ => None,
    };
    let aimed = targets
        .is_some_and(|t| t.slots.iter().flatten().any(|&id| subject_player(id) == Some(o)));
    let mut loss = 0;
    for a in spell_abilities(c, back).iter().filter(|a| matches!(a.trig, Trig::Spell)) {
        let ctx = Ctx {
            ctrl: caster,
            src: None,
            snap: None,
            card: Some(c),
            card_ref: Some(card),
            subject: None,
            text: &a.text,
            until_eot: false,
            overload: false,
            card_restr: a.card_restr,
            x: None,
            paid: None,
            teamwork: false,
            about: None,
        };
        for e in &a.effects {
            match e {
                Effect::Drain { amount, each } if *each || aimed => loss += g.x_value(&ctx, amount),
                Effect::Damage { amount, to }
                    if aimed && (to.kind.takes_both() || to.kind == Kind::Player) =>
                {
                    loss += g.x_value(&ctx, amount)
                }
                _ => {}
            }
        }
    }
    loss > 0 && loss >= g.players[o].life as i32
}

/// "Counter target spell unless its controller pays {N}": N (None for a hard counter).
fn soft_counter_tax(text: &str) -> Option<u32> {
    let i = text.find("unless its controller pays {")?;
    text[i + 28..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse()
        .ok()
}

/// The text of a counterspell's "counter target ..." part: the mode that says it for a
/// modal spell (Icy Reception), else the ability with the effect.
fn counter_text(c: &SimCard) -> &str {
    c.abilities
        .iter()
        .find(|a| a.effects.contains(&Effect::CounterSpell))
        .map(|a| {
            a.mode_texts
                .iter()
                .find(|m| m.contains("counter target"))
                .map_or(a.text.as_str(), |m| m.as_str())
        })
        .unwrap_or("")
}

/// Opponents may counter a spell `caster` just cast. True if it was countered.
/// Opponents may counter the spell `card` (whose card list it's in, index) `caster` cast.
pub fn respond_to_spell(g: &mut Game, caster: usize, card: CardRef, back: bool) -> bool {
    let n = g.players.len();
    let spell = g.card(card);
    let spell_types = if back {
        spell.back.as_ref().map(|b| b.types).unwrap_or(T_SORCERY)
    } else {
        spell.types
    };
    let spell_colors = spell.colors;
    // (The X chosen for the spell counts in its mana value: CR 202.3e.)
    let countered_x = g
        .cur_x
        .filter(|_| g.casting == Some((card, back)))
        .map_or(0, |x| x.clamp(0, 100) as u8);
    // (Brazen Bluff: this player only, for free, and no creature.)
    let free = g.ext.later.free_counter;
    let plain = CastOpts { free: free.is_some(), ..CastOpts::default() };
    for k in 1..n {
        let o = (caster + k) % n;
        if !g.players[o].alive || free.is_some_and(|p| p as usize != o) {
            continue;
        }
        let Some(h) = hand_find_with(g, o, plain, |c| {
            if !is_counter(c) && (free.is_some() || !is_flash_counter(c)) {
                return false;
            }
            let t = Txt(counter_text(c));
            if t.contains("noncreature spell") && spell_types & T_CREATURE != 0 {
                return false;
            }
            // "Counter target artifact or creature spell" (Voracious Greatshark).
            if t.contains("artifact or creature spell") {
                if spell_types & (T_ARTIFACT | T_CREATURE) == 0 {
                    return false;
                }
            } else if t.contains("creature spell")
                && !t.contains("noncreature")
                && spell_types & T_CREATURE == 0
            {
                return false;
            }
            if t.contains("instant or sorcery spell") && spell_types & (T_INSTANT | T_SORCERY) == 0
            {
                return false;
            }
            // "Counter target creature or legendary spell" (Icy Reception).
            if t.contains("counter target creature or legendary spell")
                && spell_types & (T_CREATURE | T_LEGENDARY) == 0
            {
                return false;
            }
            // "Counter target red or green spell" (Flashfreeze): only a spell of a named
            // colour. (Audit: it was countering spells of any colour.)
            if let Some(i) = t.find("counter target ") {
                let rest = &t[i + 15..];
                let before = &rest[..rest.find(" spell").unwrap_or(0)];
                let named = ["white", "blue", "black", "red", "green"]
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| before.split_whitespace().any(|x| x == **w))
                    .fold(0u8, |m, (k, _)| m | 1 << k);
                if named != 0 && spell_colors & named == 0 {
                    return false;
                }
            }
            !t.contains("activated or triggered ability") || t.contains("spell")
        }) else {
            continue;
        };
        // "Counter target spell with mana value 2 or less. If this spell was kicked, instead
        // counter target spell" (Highly Illogical): only small spells, or with the kicker.
        let kicker = {
            let c = &g.players[o].cards[g.players[o].hand[h] as usize];
            let most = counter_text(c)
                .split_once("counter target spell with mana value ")
                .and_then(|(_, n)| n.split(' ').next()?.parse::<i32>().ok());
            let mv = match (&spell.back, back) {
                (Some(b), true) => b.cost.total() as i32,
                _ => spell.mv as i32,
            } + g.cur_x.unwrap_or(0).max(0);
            most.is_some_and(|n| mv > n)
        };
        if kicker {
            let c = (o as u8, g.players[o].hand[h]);
            let why = Purpose::Spell { card: c, from_hand: true };
            let opts = CastOpts { kicker, ..plain };
            let can = g.card(c).kicker.is_some()
                && g.cast_cost(o, Src::Hand(h), opts).is_some_and(|m| g.can_pay_for(o, &m, why));
            if !can {
                continue;
            }
        }
        let counters_in_hand = g.players[o]
            .hand
            .iter()
            .filter(|&&c| {
                let c = &g.players[o].cards[c as usize];
                is_counter(c) || is_flash_counter(c)
            })
            .count();
        let mut threshold = if counters_in_hand > 1 { 3.5 } else { 4.5 };
        // "Counter target spell unless its controller pays {N}" (N 4 with teamwork when
        // there are creatures to tap): useless against a caster who can still pay.
        let (unless, teamwork) = {
            let c = &g.players[o].cards[g.players[o].hand[h] as usize];
            let text = counter_text(c);
            let n = soft_counter_tax(text);
            let tw = c.teamwork.filter(|_| text.contains("cast using teamwork"));
            match (n, tw) {
                (Some(_), Some(k)) if !teamwork_tappers(g, o, k as i16).is_empty() => {
                    (Some(4), Some(k))
                }
                (n, _) => (n, None),
            }
        };
        if unless.is_some_and(|n| g.mana_available(caster) >= n) && !g.is_human(o) {
            g.note(|| {
                format!(
                    "  AI P{} holds its counter: P{} could pay for it",
                    o, caster
                )
            });
            continue;
        }
        // A lone counter is kept for something bigger than a cheap spell.
        if counters_in_hand <= 1 && g.card(card).mv <= 2 {
            threshold += 1.0;
        }
        if free.is_some() {
            threshold = 1.0;
        }
        let threat_v = if exp_on(g, o, exp::COUNTER_LETHAL) && deadly_to(g, o, caster, card, back) {
            1000.0
        } else {
            spell_threat(g, o, caster, card, back)
        };
        if g.log.is_some() {
            let cname = g.players[o].cards[g.players[o].hand[h] as usize]
                .name
                .clone();
            let verdict = if threat_v < threshold {
                "lets it resolve"
            } else {
                "counters"
            };
            g.note(|| {
                format!(
                    "  AI P{} holds {}: spell threat {:.1} vs threshold {:.1} -> {}",
                    o, cname, threat_v, threshold, verdict
                )
            });
        }
        let go = if g.is_human(o) {
            let cname = g.players[o].cards[g.players[o].hand[h] as usize]
                .name
                .clone();
            let yes = g.h_counter(o, caster, &spell.name, &cname, threat_v >= threshold);
            // (A hint's play-outs mustn't know whether the other seats hold a counterspell.
            // This seat's own hand, and so `h`, stays as it is.)
            g.fork_check(false);
            yes
        } else {
            threat_v >= threshold
        };
        if !go {
            continue;
        }
        let counter_idx = g.players[o].hand[h];
        let counter = &g.players[o].cards[counter_idx as usize];
        // The flash creature is cast like any spell (it may be countered itself); its
        // enters trigger counters this one while it's on the battlefield.
        if !is_counter(counter) {
            g.note(|| format!("AI P{} casts {} to counter it", o, counter.name));
            let before = g.next_id;
            g.ext.later.countering = g.ext.later.on;
            let cast = g.cast(o, Src::Hand(h), CastOpts::default());
            g.ext.later.countering = false;
            if !cast {
                continue;
            }
            let entered = g
                .perms
                .iter()
                .any(|x| x.id >= before && x.card == Some((o as u8, counter_idx)));
            if !entered {
                continue;
            }
            g.ext.counter_how = None;
            return true;
        }
        let text = counter_text(counter).to_string();
        let how = CastOpts { kicker, ..plain };
        let Some(cost) = g.cast_cost(o, Src::Hand(h), how) else {
            continue;
        };
        let why = Purpose::Spell {
            card: (o as u8, counter_idx),
            from_hand: true,
        };
        if !g.pay_for(o, &cost, why) {
            continue;
        }
        // Statistics: a counterspell is paid here, not through `cast`, so record the cast
        // (statistics never change the game; the per-card report counted no casts for
        // counterspells - other decks' audit, 3 Dec).
        if g.stats.is_some() {
            g.audit_cast(
                o,
                Src::Hand(h),
                (o, counter_idx),
                false,
                &cost,
                None,
                CastOpts::default(),
                0,
            );
        }
        // Teamwork: tap the helpers (the tax goes up to {4}).
        if let Some(k) = teamwork {
            for id in teamwork_tappers(g, o, k as i16) {
                if let Some(i) = g.idx(id) {
                    g.perms[i].tapped = true;
                    let snap = g.perms[i].clone();
                    g.emit_about(Ev::TeamworkTapped, o, &snap);
                    g.became_tapped(id);
                }
            }
        }
        g.players[o].hand.remove(h);
        g.spell_to_graveyard(o, counter_idx);
        // "If that spell's mana value was 2 or less, recruit" (Sound the Trumpets).
        g.ext.countered_mv = Some(spell.face_mv(back) + countered_x);
        g.ext.counter_how = if text.starts_with("return target spell to its owner's hand") {
            Some((1, o as u8))
        } else if text.contains("if a permanent spell is countered this way, exile it instead") {
            Some((2, o as u8))
        } else {
            None
        };
        // "Its controller creates two Treasure tokens" (An Offer You Can't Refuse).
        g.ext.countered_caster = Some(caster as u8);
        g.ext.casting_from_hand = true;
        // (What it is and what was paid for it, for the triggers that ask.)
        let outer = (g.casting, g.cur_x, g.ext.mana_spent_cast);
        (g.casting, g.cur_x, g.ext.mana_spent_cast) =
            (Some(((o as u8, counter_idx), false)), None, cost.total() as i32);
        g.on_cast(o, counter);
        (g.casting, g.cur_x, g.ext.mana_spent_cast) = outer;
        g.ext.casting_from_hand = false;
        // Other effects on the counterspell (draw a card, etc.).
        for (k2, a) in counter.abilities.iter().enumerate() {
            // A modal counterspell used its counter mode.
            if a.modal && a.effects.contains(&Effect::CounterSpell) {
                continue;
            }
            if matches!(a.trig, Trig::Spell) && a.effects.iter().any(|e| *e != Effect::CounterSpell)
            {
                g.pending.push(Pending {
                    ctrl: o as u8,
                    source: None,
                    card: (o as u8, counter_idx),
                    back: false,
                    ability: k2 as u16,
                    snapshot: None,
                    subject: None,
                    teamwork: false,
                    gift: false,
                    from_graveyard: false,
                    kicked: false,
                    overloaded: false,
                    x: None,
                    cast: false,
                    that_player: None,
                    reflexive: false,
                });
            }
        }
        g.note(|| format!("AI P{} casts {} to counter it", o, counter.name));
        let mut paid_off = false;
        // "Unless its controller pays {N}".
        if let Some(i) = text.find("pays {") {
            let n: u32 = text[i + 6..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse()
                .unwrap_or(2);
            let n = if teamwork.is_some() { 4 } else { n };
            // (A person at the table chooses: pay, or let the spell be countered. As it
            // stands a bot holds such a counter whenever the caster could pay - see above.)
            let (cn, sn) = (counter.name.clone(), spell.name.clone());
            paid_off = g.pay_soft_counter(caster, o, &cn, &sn, n);
        }
        if g.stats.is_some() {
            let opps = g.opponents(o);
            let tc = threat_peek(g, caster);
            let leader = opps.iter().all(|&q| threat_peek(g, q) <= tc);
            let mv = g.ext.countered_mv.unwrap_or(0);
            if let Some(s) = g.stats.as_mut() {
                s.cards.push(super::audit::CardEvent::Countered {
                    seat: caster as u8,
                    name: spell.name.clone(),
                    by_seat: o as u8,
                    by: counter.name.clone(),
                    paid_off,
                });
                s.players[o].counters.push(super::audit::CounterUse {
                    caster: caster as u8,
                    mv,
                    permanent: !back && spell.is_permanent(),
                    caster_threat_leader: leader,
                    paid_off,
                });
            }
        }
        if paid_off {
            return false;
        }
        return true;
    }
    false
}

/// A castable Bolt Bend in `p`'s hand, for the spell or ability aimed at them now.
fn redirect_in_hand(g: &Game, p: usize) -> Option<usize> {
    let outer = g.ext.redirecting.replace(true);
    let h = hand_find(g, p, is_redirect);
    g.ext.redirecting.set(outer);
    h
}

/// Casts it (`redirect_in_hand`).
fn cast_redirect(g: &mut Game, p: usize, h: usize, focus: Option<u32>, why: &str) -> bool {
    let outer = g.ext.redirecting.replace(true);
    let ok = cast_instant(g, p, h, focus, why);
    g.ext.redirecting.set(outer);
    ok
}

fn is_redirect(c: &SimCard) -> bool {
    c.is(T_INSTANT)
        && effects_of(c, false).any(|e| matches!(e, Effect::Rule(l) if l == "redirects a spell"))
}

/// The owner of permanent `id`, which `caster`'s harmful single-target spell or ability is
/// aimed at, answers with "change the target of target spell or ability with a single
/// target" (Bolt Bend): the new target is the most valuable of `alts` (legal targets not the
/// owner's), the caster's own counting a bit more. The new target's id, if it did. The
/// player at the table picks it from `alts` (any legal target), or none to keep the card;
/// `by` is what targets their permanent.
pub fn redirect(
    g: &mut Game,
    owner: usize,
    caster: usize,
    id: u32,
    alts: &[usize],
    by: &str,
) -> Option<u32> {
    let i = g.idx(id)?;
    let person = g.is_human(owner);
    if perm_value(g, i) < 3.0 && !person || g.ext.split_second {
        return None;
    }
    let h = redirect_in_hand(g, owner)?;
    let score = |g: &Game, j: usize| {
        perm_value(g, j)
            * if g.perms[j].ctrl as usize == caster {
                1.2
            } else {
                1.0
            }
    };
    let best = alts
        .iter()
        .copied()
        .filter(|&j| j != i && (!person || g.perms[j].ctrl as usize != owner))
        .max_by(|&a, &b| score(g, a).partial_cmp(&score(g, b)).unwrap());
    // Worth the card only if the new target matters (else keep it for a better moment).
    let best = best.filter(|&j| perm_value(g, j) >= 2.0);
    let best = if person {
        let others: Vec<usize> = alts.iter().copied().filter(|&j| j != i).collect();
        if others.is_empty() {
            return None;
        }
        let name = &g.players[owner].cards[g.players[owner].hand[h] as usize].name;
        let prompt = format!(
            "{} targets your {}. Cast {} to change its target to which? (or none, to keep the card)",
            by,
            g.perm_desc(&g.perms[i]),
            name
        );
        let suggested = best.filter(|_| perm_value(g, i) >= 3.0);
        g.h_pick(owner, &others, &prompt, suggested, true)?
    } else {
        best?
    };
    let new_id = g.perms[best].id;
    g.ext.redirected = false;
    if !cast_redirect(g, owner, h, Some(id), "redirect the spell or ability") {
        return None;
    }
    // (Countered: the original target stays.)
    if !std::mem::take(&mut g.ext.redirected) {
        return None;
    }
    let new_id = g.idx(new_id).map(|j| g.perms[j].id)?;
    if g.log.is_some() {
        let d = g.id_desc(new_id);
        g.note(|| format!("  -> its target becomes {}", d));
    }
    Some(new_id)
}

/// Does `p` hold a "change the target" spell at all (`redirect_single` asks if they can cast it)?
pub fn holds_redirect(g: &Game, p: usize) -> bool {
    let pl = &g.players[p];
    pl.hand.iter().any(|&c| is_redirect(&pl.cards[c as usize]))
}

/// `owner`, or their permanent, is the single target `now` of `caster`'s harmful spell or
/// ability (`amount`: the damage it deals, when the card says): they may cast Bolt Bend to
/// make it one of `alts` (permanents and players, `state::player_subject`). The new target,
/// if they did. A bot answers for a permanent worth it, not for damage that permanent
/// survives nor for 1 or 2 to the face it can take; it picks the most valuable permanent of another
/// player's (the caster's own counting a bit more), or for itself the caster, else the
/// opponent with the most life, else a permanent of its own worth much less. The player at the
/// table picks, or none to keep the card.
pub fn redirect_single(
    g: &mut Game,
    owner: usize,
    caster: usize,
    now: u32,
    alts: &[u32],
    amount: Option<i32>,
    by: &str,
) -> Option<u32> {
    if g.ext.split_second || alts.is_empty() {
        return None;
    }
    let h = redirect_in_hand(g, owner)?;
    let player = subject_player(now);
    let worth = match (player, g.idx(now)) {
        (Some(o), _) => amount.is_none_or(|n| n >= 3 || n >= g.players[o].life as i32),
        (None, Some(i)) => {
            let x = &g.perms[i];
            let dies = amount.is_none_or(|n| !x.is_creature() || x.damage as i32 + n >= x.t as i32);
            dies && perm_value(g, i) >= 3.0
        }
        _ => return None,
    };
    let score = |id: u32| {
        g.idx(id).map_or(0.0, |j| {
            perm_value(g, j) * if g.perms[j].ctrl as usize == caster { 1.2 } else { 1.0 }
        })
    };
    let perm = alts
        .iter()
        .copied()
        .filter(|_| player.is_none())
        .filter(|&id| {
            g.idx(id).is_some_and(|j| g.perms[j].ctrl as usize != owner && perm_value(g, j) >= 2.0)
        })
        .max_by(|&a, &b| score(a).total_cmp(&score(b)));
    let face = || {
        let mut them = alts.iter().copied().filter(|&id| subject_player(id).is_some_and(|o| o != owner));
        them.clone().find(|&id| subject_player(id) == Some(caster)).or_else(|| {
            them.by_ref().max_by_key(|&id| subject_player(id).map_or(0, |o| g.players[o].life))
        })
    };
    // ("... that player controls", or nobody else has one: a permanent of its own it values
    // much less.)
    let least = || {
        let floor = g.idx(now).map_or(0.0, |i| perm_value(g, i)) - 3.0;
        alts.iter()
            .copied()
            .filter(|&id| {
                g.idx(id).is_some_and(|j| g.perms[j].ctrl as usize == owner && perm_value(g, j) < floor)
            })
            .min_by(|&a, &b| score(a).total_cmp(&score(b)))
    };
    let best = perm.or_else(face).or_else(least).filter(|_| worth);
    let new = if g.is_human(owner) {
        let desc = |id: u32| match subject_player(id) {
            Some(o) => format!("P{o}"),
            None => g.id_desc(id),
        };
        let what = match player {
            Some(_) => "you".to_string(),
            None => format!("your {}", desc(now)),
        };
        let prompt = format!(
            "{} targets {}. Cast {} to change its target to which? (or none, to keep the card)",
            by,
            what,
            g.players[owner].cards[g.players[owner].hand[h] as usize].name
        );
        let k = g.h_choose(
            owner,
            &prompt,
            || alts.iter().map(|&id| desc(id)).collect(),
            best.and_then(|b| alts.iter().position(|&id| id == b)),
            true,
        )?;
        alts[k]
    } else {
        best?
    };
    g.ext.redirected = false;
    let focus = player.is_none().then_some(now);
    if !cast_redirect(g, owner, h, focus, "redirect the spell or ability") {
        return None;
    }
    // (Countered, or the new target gone meanwhile: the original target stays.)
    if !std::mem::take(&mut g.ext.redirected)
        || subject_player(new).is_none() && g.idx(new).is_none()
    {
        return None;
    }
    if g.log.is_some() {
        let d = match subject_player(new) {
            Some(o) => format!("P{o}"),
            None => g.id_desc(new),
        };
        g.note(|| format!("  -> its target becomes {}", d));
    }
    Some(new)
}

/// The owner of a targeted permanent answers with a protection spell if it's worth it.
/// (`by`: what is aiming at it, for the question a person at the table is asked - like a
/// counterspell, their protection spell is theirs to cast or keep.)
/// Does protection spell `c` stop an effect of rules text `text` aimed at permanent `x`
/// (`exp::PROTECT_FIT`)? Hexproof, shroud and protection stop any targeting; indestructible
/// only "destroy" and damage, on something not indestructible already; "return it when it
/// dies" only what kills (not exile or bounce).
fn protection_fits(c: &SimCard, text: &str, x: &Perm) -> bool {
    let kills = text.contains("destroy") || text.contains("damage");
    let removes =
        text.contains("exile") || text.contains("owner's hand") || text.contains("library");
    effects_of(c, false).any(|e| match e {
        Effect::Rule(l) => l == "returns when it dies" && !removes,
        Effect::Grant { keywords, to, .. } if !to.mass && to.whose != Whose::Theirs => {
            keywords.iter().any(|k| {
                k == "hexproof"
                    || k == "shroud"
                    || k.starts_with("protection")
                    || k == "indestructible" && kills && !removes && !x.has(INDESTRUCTIBLE)
            })
        }
        _ => false,
    })
}

/// The protection spell `c` can target `x` for its controller: the kind its target names
/// takes `x`, and the target is not "an opponent controls" (`exp::HELP_TARGET_FITS`).
fn protection_can_target(c: &SimCard, x: &Perm) -> bool {
    let slot = announced_spell(c)
        .and_then(announce_slots)
        .and_then(|s| s.first().map(|sl| (sl.target.kind, sl.target.whose, sl.target.mass)));
    let grant = || {
        effects_of(c, false).find_map(|e| match e {
            Effect::Grant { to, .. } => Some((to.kind, to.whose, to.mass)),
            _ => None,
        })
    };
    match slot.or_else(grant) {
        Some((kind, whose, false)) => whose != Whose::Theirs && Game::kind_ok(x, kind),
        // ("Target creature gains 'when it dies, return it'": a creature.)
        _ => x.is_creature(),
    }
}

pub fn protect(g: &mut Game, owner: usize, id: u32, by: &str) -> bool {
    protect_from(g, owner, id, by, "")
}

/// `protect`, knowing the rules text of what targets it (for `exp::PROTECT_FIT`).
pub fn protect_from(g: &mut Game, owner: usize, id: u32, by: &str, text: &str) -> bool {
    if g.ext.split_second {
        return false;
    }
    let Some(i) = g.idx(id) else { return false };
    let fit = exp_on(g, owner, exp::PROTECT_FIT) && !text.is_empty();
    let x = g.perms[i].clone();
    let aims = exp_on(g, owner, exp::HELP_TARGET_FITS);
    if g.is_human(owner) {
        let Some(h) = hand_find(g, owner, is_protection) else {
            return false;
        };
        let prompt = format!(
            "{} targets your {}. Protect it with {}?",
            by,
            g.perm_desc(&g.perms[i]),
            g.players[owner].cards[g.players[owner].hand[h] as usize].name
        );
        return g.h_yes(owner, &prompt, perm_value(g, i) >= 3.5)
            && cast_instant(g, owner, h, Some(id), "protect a targeted permanent");
    }
    if perm_value(g, i) < 3.5 {
        return false;
    }
    let Some(h) = hand_find(g, owner, |c| {
        is_protection(c)
            && (!fit || protection_fits(c, text, &x))
            && (!aims || protection_can_target(c, &x))
    }) else {
        return false;
    };
    cast_instant(g, owner, h, Some(id), "protect a targeted permanent")
}

/// Defender's window after attacks are declared: Fog a lethal swing, kill a dangerous
/// attacker, flash in a blocker.
pub fn before_blocks(g: &mut Game, d: usize, attacks: &[Attack]) {
    // (In i32: a double striker's doubled power doesn't fit an i16 past 16,383.)
    let incoming: Vec<(u32, i32)> = attacks
        .iter()
        .filter(|at| g.def_player(at.def) == Some(d))
        .filter_map(|at| {
            g.idx(at.attacker).map(|i| {
                (
                    at.attacker,
                    g.perms[i].p as i32 * if g.perms[i].has(DOUBLE_STRIKE) { 2 } else { 1 },
                )
            })
        })
        .collect();
    let total: i32 = incoming.iter().map(|x| x.1.max(0)).sum();
    if total == 0 {
        return;
    }
    let blockers = g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize == d && x.is_creature() && !x.tapped)
        .count();
    let life = g.players[d].life;
    if total >= life || (total * 2 >= life && blockers == 0) {
        if let Some(h) = hand_find(g, d, is_fog) {
            cast_instant(g, d, h, None, "fog: the attack would be lethal or near it");
            return;
        }
    }
    // Instant removal on the attacker whose death helps most: its value plus how much
    // better our blocks get without it (a lethal swing counts for a lot). Only an attacker
    // the spell really takes out of the fight (3 damage doesn't stop a 6/6).
    let cards = removal_in_hand(g, d);
    if !cards.is_empty() {
        let mine: Vec<Attack> = attacks
            .iter()
            .filter(|at| g.def_player(at.def) == Some(d))
            .cloned()
            .collect();
        let base = plan_blocks(g, d, &mine, false, None).map_or(0.0, |x| x.0);
        let mut best: Option<(f32, usize, u32)> = None;
        for at in &mine {
            let Some(i) = g.idx(at.attacker) else {
                continue;
            };
            // Only at a target worth the card, unless the swing takes a third of our life.
            if !worth_removing(g, d, i) && total * 3 < life {
                continue;
            }
            let pl = &g.players[d];
            let Some(&h) = cards
                .iter()
                .find(|&&h| removal_kills(g, d, &pl.cards[pl.hand[h] as usize], i))
            else {
                continue;
            };
            let rest: Vec<Attack> = mine
                .iter()
                .filter(|x| x.attacker != at.attacker)
                .cloned()
                .collect();
            let without = plan_blocks(g, d, &rest, false, None).map_or(0.0, |x| x.0);
            let gain = without - base + perm_value(g, i);
            if best.is_none_or(|b| gain > b.0) {
                best = Some((gain, h, at.attacker));
            }
        }
        if let Some((gain, h, id)) = best {
            // Only when that beats what the card would kill at sorcery speed instead (see
            // `combat_removal`).
            let c = &g.players[d].cards[g.players[d].hand[h] as usize];
            let kept = g.idx(id).map_or(0.0, |t| removal_elsewhere(g, d, c, t));
            if gain >= 4.5 && gain >= kept {
                cast_instant(g, d, h, Some(id), "removal on the attacker that hurts most");
            }
        }
    }
    // Flash creatures as surprise blockers.
    if let Some(h) = hand_find(g, d, |c| c.is(T_CREATURE) && has_flash(g, d, c)) {
        g.note(|| format!("AI P{} flashes in a surprise blocker", d));
        g.cast(d, Src::Hand(h), CastOpts::default());
    }
}

/// The instant removal `p` can cast now: hand slots, the least valuable card first (the
/// one to spend when several do the job).
fn removal_in_hand(g: &Game, p: usize) -> Vec<usize> {
    let pl = &g.players[p];
    let mut v: Vec<usize> = (0..pl.hand.len())
        .filter(|&h| {
            is_instant_removal(&pl.cards[pl.hand[h] as usize])
                && g.can_cast(p, Src::Hand(h), CastOpts::default())
        })
        .collect();
    v.sort_by(|&x, &y| {
        let c = |h: usize| pl.cards[pl.hand[h] as usize].value;
        c(x).partial_cmp(&c(y)).unwrap()
    });
    v
}

/// After blocks: instant removal where it swings a fight or stops the most damage - the
/// blocker that would kill our attacker, the attacker that would kill our blocker or hurt
/// us most (a lethal hit counts in full). Only on creatures the spell really removes, and
/// only when that's worth more than keeping the card. True if it cast one.
fn combat_removal(g: &mut Game, p: usize, attacks: &[Attack]) -> bool {
    let cards = removal_in_hand(g, p);
    if cards.is_empty() {
        return false;
    }
    // Damage coming at us now, and what it costs.
    let attacker_ctrl = attacks
        .first()
        .and_then(|at| g.idx(at.attacker))
        .map_or(p, |i| g.perms[i].ctrl as usize);
    let danger = danger_before_turn(g, p, attacker_ctrl);
    let through_me: Vec<(usize, i32)> = attacks
        .iter()
        .filter(|at| g.def_player(at.def) == Some(p))
        .filter_map(|at| {
            let a = g.idx(at.attacker)?;
            let bl: Vec<usize> = at.blockers.iter().filter_map(|b| g.idx(*b)).collect();
            Some((
                a,
                if at.blocked && bl.is_empty() {
                    0
                } else {
                    clash(g, a, &bl).through
                },
            ))
        })
        .collect();
    let life = g.players[p].life;
    let total: i32 = through_me.iter().map(|x| x.1).sum();
    let mut best: Option<(f32, usize, u32)> = None;
    let consider = |g: &Game, gain: f32, target: usize, best: &mut Option<(f32, usize, u32)>| {
        // A target below the floor only when the fight swings a lot on it (a creature of
        // ours saved, much damage kept off us).
        if gain < 6.0 && !worth_removing(g, p, target) {
            return;
        }
        let pl = &g.players[p];
        if let Some(&h) = cards
            .iter()
            .find(|&&h| removal_kills(g, p, &pl.cards[pl.hand[h] as usize], target))
        {
            if best.is_none_or(|b| gain > b.0) {
                *best = Some((gain, h, g.perms[target].id));
            }
        }
    };
    for at in attacks {
        let Some(a) = g.idx(at.attacker) else {
            continue;
        };
        let bl: Vec<usize> = at.blockers.iter().filter_map(|b| g.idx(*b)).collect();
        if g.perms[a].ctrl as usize == p {
            // Our attacker: kill a blocker that would kill it (or that it can't get past).
            if bl.is_empty() {
                continue;
            }
            let c = clash(g, a, &bl);
            for &b in &bl {
                let rest: Vec<usize> = bl.iter().copied().filter(|&x| x != b).collect();
                let c2 = clash(g, a, &rest);
                let mut gain = if c.dead.contains(&b) {
                    0.0
                } else {
                    perm_value(g, b)
                };
                if c.att_dies && !c2.att_dies {
                    gain += perm_value(g, a);
                }
                gain += c2
                    .dead
                    .iter()
                    .filter(|x| !c.dead.contains(x))
                    .map(|&x| perm_value(g, x))
                    .sum::<f32>();
                consider(g, gain, b, &mut best);
            }
        } else if g.def_player(at.def) == Some(p) {
            // An attacker on us: it dies, our blockers live, its damage stays off us.
            let c = clash(g, a, &bl);
            let mut gain = if c.att_dies { 0.0 } else { perm_value(g, a) };
            gain += c.dead.iter().map(|&b| perm_value(g, b)).sum::<f32>();
            if c.through > 0 {
                gain += life_cost(life, life - total, danger)
                    - life_cost(life, life - total + c.through, danger);
            }
            consider(g, gain, a, &mut best);
        }
    }
    // Kept, the card would kill another target at sorcery speed (`removal_elsewhere`): the
    // swing must beat that, not just a fixed bar. With only `gain >= 4`, game logs showed
    // Hero's Downfall spent mid-combat on a 2/2 token or a 1/4 while a 4/4 or a commander
    // was on the table - the one place the instant plays differently from the same card as
    // a sorcery, and a net loss (switching this use off altogether gained +0.11 to +0.20).
    // Measured (a Thanos deck with Hero's Downfall, 2 x 40,000 paired games each): our seat
    // changed +0.09 ± 0.02 win-rate points at focus 1, +0.01 ± 0.01 at focus 2.5; every
    // seat changed +0.12 ± 0.06 at focus 1, +0.01 ± 0.04 at focus 2.5.
    match best {
        Some((gain, h, id))
            if gain >= 4.0 && {
                let c = &g.players[p].cards[g.players[p].hand[h] as usize];
                gain >= g.idx(id).map_or(0.0, |t| removal_elsewhere(g, p, c, t))
            } =>
        {
            cast_instant(g, p, h, Some(id), "removal after blocks: swings the fight")
        }
        _ => false,
    }
}

/// What removal card `c` is worth to `p` kept for sorcery speed: its best target other
/// than creature `not` - an opponent's creature it removes and that's worth a removal card -
/// at what `spell_value` counts for it.
fn removal_elsewhere(g: &Game, p: usize, c: &SimCard, not: usize) -> f32 {
    (0..g.perms.len())
        .filter(|&i| {
            let x = &g.perms[i];
            i != not
                && x.ctrl as usize != p
                && x.is_creature()
                && !x.has(HEXPROOF | SHROUD)
                && removal_kills(g, p, c, i)
                && worth_removing(g, p, i)
        })
        .map(|i| {
            perm_value(g, i)
                * weight(g, p, g.perms[i].ctrl as usize)
                * 0.8
                * removal_discount(g, p, i)
        })
        .fold(0.0, f32::max)
}

/// Would instant removal `c`, cast by `d`, take creature `i` out of the fight? Damage and
/// -N/-N must be enough for its toughness; a fight needs a creature of ours that can kill it.
pub(crate) fn removal_kills(g: &Game, d: usize, c: &SimCard, i: usize) -> bool {
    let x = &g.perms[i];
    let hp = (x.t - x.damage) as i32;
    let tough = x.has(INDESTRUCTIBLE);
    // "Destroy target creature with power 4 or greater" (Stone by Sunlight): only a creature
    // the spell may target.
    let legal = |t: &crate::abilities::Target| {
        t.restr.is_empty() || g.perm_ok(&t.restr, x, &g.dyn_values(&t.restr, None, d, None))
    };
    // Its ward is paid on top of the spell (or the spell is countered).
    if x.ctrl as usize != d && x.ward > 0 {
        let outer = g.ext.ward_extra.replace(c.cost.total());
        let ok = g.ward_payable(d, x);
        g.ext.ward_extra.set(outer);
        if !ok {
            return false;
        }
    }
    removal_effects(c).any(|e| match e {
        Effect::Destroy(t) if !legal(t) => false,
        Effect::Exile { target: t, .. } | Effect::Bounce(t) if !legal(t) => false,
        Effect::Damage { to: t, .. } | Effect::Shrink { to: t, .. } if !legal(t) => false,
        Effect::Destroy(t) => t.hits_their_creatures() && !t.mass && !tough,
        Effect::Exile { target: t, .. } | Effect::Bounce(t) => t.hits_their_creatures() && !t.mass,
        Effect::Damage { amount, to } => {
            // A bite ("target creature you control deals damage equal to (twice) its
            // power"): what our biggest creature deals, not any X.
            let bite = c
                .abilities
                .iter()
                .find(|a| {
                    matches!(a.trig, Trig::Spell)
                        && has!(a.text, "you control deals damage equal to")
                })
                .map(|a| {
                    let p = best_fighter(g, d).map_or(0, |b| g.perms[b].p.max(0) as i32);
                    if has!(a.text, "equal to twice its power") {
                        2 * p
                    } else {
                        p
                    }
                });
            to.hits_their_creatures()
                && !to.mass
                && !tough
                && !x.has(NO_DAMAGE)
                && match bite {
                    Some(n) => n >= hp,
                    None => amount.x || amount.n >= hp,
                }
        }
        Effect::Shrink { amount, to, .. } => {
            to.hits_their_creatures() && !to.mass && (amount.x || amount.n >= x.t as i32)
        }
        Effect::Fight(_) => {
            !tough
                && !x.has(NO_DAMAGE)
                && g.perms.iter().any(|y| {
                    y.ctrl as usize == d
                        && y.is_creature()
                        && (g.combat_power(y) as i32 >= hp || y.has(DEATHTOUCH))
                })
        }
        _ => false,
    })
}

/// End of another player's turn: use mana that would otherwise go to waste.
pub fn end_of_turn(g: &mut Game, p: usize, next: bool) {
    if !next {
        return;
    }
    if g.log.is_some() && std::env::var("MSH_SIM_DEBUG").is_ok() {
        let pl = &g.players[p];
        let inst: Vec<String> = pl
            .hand
            .iter()
            .map(|&c| &pl.cards[c as usize])
            .filter(|c| c.is(T_INSTANT) || has_flash(g, p, c))
            .map(|c| c.name.clone())
            .collect();
        let mana = g.mana_available(p);
        g.note(|| {
            format!(
                "   P{} end of turn: {} mana, instant-speed cards: {}",
                p,
                mana,
                inst.join(", ")
            )
        });
    }
    for _ in 0..4 {
        // Flash creatures and instants that do something now.
        let pl = &g.players[p];
        let mut best: Option<(f32, usize)> = None;
        for h in 0..pl.hand.len() {
            let c = &pl.cards[pl.hand[h] as usize];
            let instant_speed = c.is(T_INSTANT) || has_flash(g, p, c);
            if !instant_speed
                || is_reactive_only(c)
                || is_protection(c) && exp_on(g, p, exp::PROTECT_FIT)
            {
                continue;
            }
            if !g.can_cast(p, Src::Hand(h), CastOpts::default()) {
                continue;
            }
            let v = spell_value(g, p, pl.hand[h], false, false);
            if v > 1.0 && best.is_none_or(|b| v > b.0) && !destroy_kept(g, p, c) {
                best = Some((v, h));
            }
        }
        if let Some((_, h)) = best {
            g.note(|| format!("AI P{} end-of-turn play", p));
            if g.cast(p, Src::Hand(h), CastOpts::default()) {
                continue;
            }
        }
        // Instant-speed abilities: card draw, Clues, mana sinks.
        let mut acted = false;
        for i in 0..g.perms.len() {
            if i >= g.perms.len()
                || g.perms[i].ctrl as usize != p
                || !g
                    .activatable(&g.perms[i])
                    .any(|(_, a)| matches!(a.trig, Trig::Activated { .. } | Trig::Loyalty(_)))
            {
                continue;
            }
            let x = g.perms[i].clone();
            // Jace's Machinations: its Jaces' loyalty abilities at instant speed this turn.
            let jace_now = g.players[p].px.jace_instant == g.ext.turn_no
                && x.is(T_PLANESWALKER)
                && x.subtypes.iter().any(|s| s == "jace")
                && x.loyalty_turn != g.ext.turn_no + 1;
            for (k, a) in g.activatable(&x) {
                if let (true, Trig::Loyalty(n)) = (jace_now, &a.trig) {
                    if g.activation_cost(p, i, k).is_none() {
                        continue;
                    }
                    let v = ability_now(g, p, a, Some(x.id))
                        + if *n > 0 { 0.8 * *n as f32 } else if x.loyalty + *n as i16 == 0 { -2.0 } else { 0.0 };
                    if v > 0.6 && g.activate(p, x.id, k) {
                        acted = true;
                        break;
                    }
                    continue;
                }
                if !matches!(a.trig, Trig::Activated { sorcery: false, .. }) || mana_only(a) {
                    continue;
                }
                let Some(cost) = g.activation_cost(p, i, k) else {
                    continue;
                };
                if !g.can_pay_for(p, &cost, Purpose::Ability { src: x.id }) {
                    continue;
                }
                let v = ability_now(g, p, a, Some(x.id))
                    - if matches!(a.trig, Trig::Activated { sac_self: true, .. }) {
                        perm_value(g, i) * 0.5
                    } else {
                        0.0
                    };
                if v > 0.6 && g.activate(p, x.id, k) {
                    acted = true;
                    break;
                }
            }
            if acted {
                break;
            }
        }
        if !acted {
            return;
        }
    }
}

/// Creatures to tap for Teamwork: total power N from creatures that aren't needed.
pub fn teamwork_tappers(g: &Game, p: usize, n: i16) -> Vec<u32> {
    let mut c: Vec<&Perm> = g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is_creature() && !x.tapped)
        .collect();
    c.sort_by_key(|x| (!x.sick, x.p + x.t));
    let mut out = Vec::new();
    let mut total = 0;
    for x in c {
        if total >= n {
            break;
        }
        out.push(x.id);
        total += x.p.max(0);
    }
    if total >= n { out } else { Vec::new() }
}

pub fn crew_tappers(g: &Game, p: usize, need: i16, vehicle_id: u32) -> Vec<u32> {
    let mut c: Vec<&Perm> = g
        .perms
        .iter()
        .filter(|x| {
            x.ctrl as usize == p && x.is_creature() && !x.tapped && x.id != vehicle_id && !x.crewed
        })
        .collect();
    // Summoning-sick and small creatures crew first.
    c.sort_by_key(|x| (!x.sick, x.p));
    let mut out = Vec::new();
    let mut total = 0;
    for x in c {
        if total >= need {
            break;
        }
        out.push(x.id);
        total += x.p.max(0);
    }
    if total >= need { out } else { Vec::new() }
}

/// The creature `p` should tap to station the Spacecraft `ship` now, and what that is worth:
/// the counters it brings towards the next level against the attack and the block it gives
/// up. None when no creature is worth it.
pub fn station_pick(g: &Game, p: usize, ship: u32) -> Option<(f32, u32)> {
    let s = &g.perms[g.idx(ship)?];
    let card = g.card(s.card?);
    let goal = *card.station.iter().find(|&&n| s.other_counters < n)?;
    let need = goal - s.other_counters;
    let prize = if goal == card.station_at {
        s.base_p as f32 + 0.6 * s.base_t as f32 + 2.0
    } else {
        5.0
    };
    let attacks_left = g.ext.step != super::priority::Step::Main2;
    let safe = g.players[p].life > 2 * danger_before_turn(g, p, p) + 5;
    let worth = |x: &Perm| {
        // Two creatures that don't get there leave counters for the next turn.
        let mut v = prize * (x.p.min(need) as f32 / need as f32);
        if attacks_left && !x.sick && !x.has(DEFENDER) {
            v -= 0.8 * x.p as f32 + 0.3;
        }
        v -= (x.p as f32 + 0.6 * x.t as f32) * if safe { 0.1 } else { 0.6 };
        // The least power that does it.
        v - 0.05 * (x.p - need).max(0) as f32
    };
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.id != ship && x.is_creature() && !x.tapped && x.p > 0)
        .map(|x| (worth(x), x.id))
        .filter(|w| w.0 > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0))
}

pub fn crew_for_combat(g: &mut Game, a: usize) {
    let vehicles: Vec<u32> = g
        .perms
        .iter()
        .filter(|x| {
            // (A Vehicle that arrived this turn can't attack even crewed.)
            x.ctrl as usize == a
                && x.is(T_VEHICLE)
                && !x.crewed
                && !x.tapped
                && !(x.sick && !x.has(HASTE))
                && x.base_p >= 3
        })
        .map(|x| x.id)
        .collect();
    for v in vehicles {
        let Some(vi) = g.idx(v) else { continue };
        let need = g.perms[vi]
            .card
            .map(|r| g.card(r).crew.unwrap_or(2))
            .unwrap_or(2) as i16;
        let helpers = crew_tappers(g, a, need, v);
        // Crew only with creatures that would attack for less.
        let helper_power: i16 = helpers
            .iter()
            .filter_map(|id| g.idx(*id))
            .filter(|&i| !g.perms[i].sick)
            .map(|i| g.perms[i].p)
            .sum();
        // The crew stay tapped through every opponent's turn: no blocking until our next
        // untap. Only give up those blockers when the table isn't threatening our life.
        let danger = danger_before_turn(g, a, a);
        let safe = g.players[a].life > 2 * danger + 5;
        if !helpers.is_empty() && helper_power < g.perms[vi].base_p && safe {
            g.crew(a, v);
        }
    }
}

// ------------------------------------------------------------ combat

/// (attacker dies, blocker dies) if `a` attacks into `b` (no tricks).
pub(crate) fn fight(a: &Perm, b: &Perm) -> (bool, bool) {
    let a_first = a.has(FIRST_STRIKE | DOUBLE_STRIKE) && !b.has(FIRST_STRIKE | DOUBLE_STRIKE);
    let b_first = b.has(FIRST_STRIKE | DOUBLE_STRIKE) && !a.has(FIRST_STRIKE | DOUBLE_STRIKE);
    let kills = |s: &Perm, t: &Perm| {
        s.p > 0
            && !t.has(INDESTRUCTIBLE | NO_DAMAGE)
            && (s.has(DEATHTOUCH) || s.p >= t.t - t.damage)
    };
    let a_kills = kills(a, b);
    let b_kills = kills(b, a);
    let blocker_dies = a_kills && !(b_first && b_kills);
    let attacker_dies = b_kills && !(a_first && a_kills);
    (attacker_dies, blocker_dies)
}

/// Blocker `b` survives attacker `a` even after a small pump (a +2 trick), or can't be hurt.
fn safe_margin(a: &Perm, b: &Perm) -> bool {
    b.t - b.damage - a.p >= 2 || b.has(FIRST_STRIKE | DEATHTOUCH | INDESTRUCTIBLE | NO_DAMAGE)
}

fn dmg_of(g: &Game, x: &Perm) -> i32 {
    g.combat_power(x).max(0) as i32 * if x.has(DOUBLE_STRIKE) { 2 } else { 1 }
}

/// What happens when attacker `a` is blocked by `bl` (no tricks): whether the attacker dies,
/// which blockers die (the attacker assigns its damage to kill the most valuable blockers it
/// can, first strike and double strike included), and the damage that tramples over.
/// Unblocked, all of its damage goes through.
pub(crate) struct Clash {
    pub att_dies: bool,
    pub dead: smallvec::SmallVec<[usize; 4]>,
    pub through: i32,
}

pub(crate) fn clash(g: &Game, a: usize, bl: &[usize]) -> Clash {
    let at = &g.perms[a];
    let total = dmg_of(g, at);
    if bl.is_empty() {
        return Clash {
            att_dies: false,
            dead: Default::default(),
            through: total,
        };
    }
    let first = |x: &Perm| x.has(FIRST_STRIKE | DOUBLE_STRIKE);
    let immune = |x: &Perm| x.has(INDESTRUCTIBLE | NO_DAMAGE);
    let pw = |x: &Perm| g.combat_power(x).max(0) as i32;
    let a_hp = (at.t - at.damage).max(1) as i32;
    let need = |x: &Perm| {
        if at.has(DEATHTOUCH) {
            1
        } else {
            (x.t - x.damage).max(1) as i32
        }
    };
    // Blockers that strike first may kill the attacker before it deals any damage.
    if !first(at) && !immune(at) {
        let (sum, dt) = bl
            .iter()
            .map(|&b| &g.perms[b])
            .filter(|x| first(x) && pw(x) > 0)
            .fold((0, false), |(s, d), x| (s + pw(x), d || x.has(DEATHTOUCH)));
        if sum >= a_hp || dt {
            return Clash {
                att_dies: true,
                dead: Default::default(),
                through: 0,
            };
        }
    }
    // One blocker: the same as below, without the lists.
    if let [b] = *bl {
        let x = &g.perms[b];
        let n = need(x);
        let kills = n <= total && !immune(x);
        // Killed in the first-strike step: it never hits back.
        let silenced = kills && first(at) && n <= pw(at) && !first(x);
        let hit = if silenced { 0 } else { pw(x) * if x.has(DOUBLE_STRIKE) { 2 } else { 1 } };
        let mut dead = smallvec::SmallVec::new();
        if kills {
            dead.push(b);
        }
        return Clash {
            att_dies: !immune(at) && (!silenced && hit >= a_hp || x.has(DEATHTOUCH) && hit > 0),
            dead,
            through: if at.has(TRAMPLE) { (total - n).max(0) } else { 0 },
        };
    }
    // The attacker kills the most valuable blockers it can.
    let mut order: smallvec::SmallVec<[(f32, usize); 8]> = bl.iter().map(|&b| (0.0, b)).collect();
    order.iter_mut().for_each(|x| x.0 = perm_value(g, x.1));
    order.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    let mut budget = total;
    let mut first_hit = if first(at) { pw(at) } else { 0 };
    let mut dead: smallvec::SmallVec<[usize; 4]> = Default::default();
    let mut silenced: smallvec::SmallVec<[usize; 4]> = Default::default();
    for (_, b) in order {
        let x = &g.perms[b];
        let n = need(x);
        if n <= budget {
            budget -= n;
            if !immune(x) {
                dead.push(b);
                // Killed in the first-strike step: it never hits back.
                if n <= first_hit && !first(x) {
                    first_hit -= n;
                    silenced.push(b);
                }
            }
        }
    }
    let through = if at.has(TRAMPLE) {
        (total - bl.iter().map(|&b| need(&g.perms[b])).sum::<i32>()).max(0)
    } else {
        0
    };
    let (sum, dt) = bl
        .iter()
        .filter(|b| !silenced.contains(b))
        .map(|&b| &g.perms[b])
        .fold((0, false), |(s, d), x| {
            let p = pw(x) * if x.has(DOUBLE_STRIKE) { 2 } else { 1 };
            (s + p, d || (x.has(DEATHTOUCH) && p > 0))
        });
    Clash {
        att_dies: !immune(at) && (sum >= a_hp || dt),
        dead,
        through,
    }
}

/// The order in which attacker `a` deals damage to its blockers `bl`: the most valuable
/// blockers it can kill first (as `clash` predicts), then the rest.
pub fn damage_order(g: &Game, a: usize, bl: &[usize]) -> Vec<usize> {
    let mut order = clash(g, a, bl).dead.into_vec();
    let mut rest: Vec<usize> = bl.iter().copied().filter(|b| !order.contains(b)).collect();
    rest.sort_by(|&x, &y| perm_value(g, y).partial_cmp(&perm_value(g, x)).unwrap());
    order.extend(rest);
    order
}

/// Damage that may come at `d` from the opponents who act between the active player `active`
/// and `d`'s next turn (most of each one's power: they may well pick us).
fn danger_before_turn(g: &Game, d: usize, active: usize) -> i32 {
    let n = g.players.len();
    let weighted = exp_on(g, d, exp::DANGER_WEIGHTED);
    let mut sum = 0;
    let mut wsum = 0.0;
    let mut o = (active + 1) % n;
    while o != d && o != active {
        if g.players[o].alive {
            let power = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == o && x.is_creature() && !x.has(DEFENDER))
                .map(|x| dmg_of(g, x))
                .sum::<i32>();
            sum += power;
            if weighted && power > 0 {
                wsum += power as f32 * picks_us(g, o, d);
            }
        }
        o = (o + 1) % n;
    }
    if weighted {
        return wsum.round() as i32;
    }
    sum * 4 / 5
}

/// (`exp::DANGER_WEIGHTED`) The share of `o`'s power that may come at `d`: four fifths when
/// `o` is as keen on each of its opponents, more (up to all of it) when `d` is the one it
/// wants to hurt, less when it would rather attack someone else.
fn picks_us(g: &Game, o: usize, d: usize) -> f32 {
    let wt = |q: usize| weight(g, o, q) + alarm(g, q);
    let opps = g.opponents(o);
    let total: f32 = opps.iter().map(|&q| wt(q)).sum();
    if total <= 0.0 {
        return 0.8;
    }
    (0.8 * wt(d) * opps.len() as f32 / total).min(1.0)
}

/// The cost of going from `life` down to `after`: life is cheap while it's plentiful and
/// dear once the next round's damage could finish us (`danger`).
fn life_cost(life: i32, after: i32, danger: i32) -> f32 {
    if after <= 0 {
        return 1000.0 + (life - after) as f32;
    }
    let t = danger.max(3);
    // Points lost within (lo, hi].
    let lost = |lo: i32, hi: i32| (hi.min(life) - lo.max(after)).max(0) as f32;
    1.5 * lost(0, t) + 0.5 * lost(t, 2 * t) + 0.15 * lost(2 * t, i32::MAX)
}

/// A block assignment being planned: (blocker, attacker) perm indices, and the reasons.
#[derive(Clone, Default)]
struct BlockPlan {
    pairs: Vec<(usize, usize)>,
    why: Vec<String>,
}

impl BlockPlan {
    fn used(&self, b: usize) -> bool {
        self.pairs.iter().any(|p| p.0 == b)
    }
    fn blocked(&self, a: usize) -> bool {
        self.pairs.iter().any(|p| p.1 == a)
    }
}

/// One to four blockers for one attacker.
#[derive(Clone, Copy)]
struct Pick {
    b: [usize; 4],
    n: usize,
}

impl Pick {
    fn list(&self) -> &[usize] {
        &self.b[..self.n]
    }
}

/// Everything the blocking AI needs about one combat.
struct Blocking<'g, 'a> {
    g: &'g Game<'a>,
    d: usize,
    /// Attackers coming at `d`, most valuable first.
    atts: Vec<usize>,
    blockers: Vec<usize>,
    /// Which blocker can block which attacker (`atts` x `blockers`, row by row).
    able: Vec<bool>,
    /// The attacker has mana and cards: maybe a trick.
    wary: bool,
    danger: i32,
    log: bool,
}

impl Blocking<'_, '_> {
    fn name(&self, i: usize) -> String {
        self.g.perm_name(&self.g.perms[i])
    }

    fn can(&self, plan: &BlockPlan, a: usize) -> Vec<usize> {
        let nb = self.blockers.len();
        let row = self.atts.iter().position(|&x| x == a).unwrap_or(0) * nb;
        self.blockers
            .iter()
            .enumerate()
            .filter(|&(j, &b)| self.able[row + j] && !plan.used(b))
            .map(|(_, &b)| b)
            .collect()
    }

    /// What attacker `a` blocked by `bl` does: (creature value won minus lost, damage to
    /// us, poison, lethal commander damage).
    fn term(&self, a: usize, bl: &[usize]) -> (f32, i32, i32, bool) {
        let g = self.g;
        let x = &g.perms[a];
        let c = if x.has(MENACE) && bl.len() == 1 {
            clash(g, a, &[])
        } else {
            clash(g, a, bl)
        };
        let mut value = if c.att_dies { perm_value(g, a) } else { 0.0 };
        value -= c
            .dead
            .iter()
            .map(|&b| perm_value(g, b) * engine_loss(g, b))
            .sum::<f32>();
        if c.through == 0 {
            return (value, 0, 0, false);
        }
        let pl = &g.players[self.d];
        // Damage from a source with infect is poison counters, not life loss (CR 702.90b);
        // toxic adds its counters to the damage (CR 702.164c).
        let infect = x.has(INFECT);
        let poison =
            x.card.map_or(0, |r| g.card(r).toxic as i32) + if infect { c.through } else { 0 };
        // (Commander damage is counted for the commander's owner; infect damage counts too.)
        let cmd = x.commander > 0
            && pl.cmd_damage[x.owner as usize % 8][x.commander as usize % 3] + c.through >= 21;
        (value, if infect { 0 } else { c.through }, poison, cmd)
    }

    fn terms(&self, plan: &BlockPlan) -> Vec<(f32, i32, i32, bool)> {
        let mut bl = Vec::new();
        self.atts
            .iter()
            .map(|&a| {
                bl.clear();
                bl.extend(plan.pairs.iter().filter(|p| p.1 == a).map(|p| p.0));
                self.term(a, &bl)
            })
            .collect()
    }

    /// (creature value won minus lost, our life afterwards, lethal) from the attackers' terms.
    fn total(&self, terms: &[(f32, i32, i32, bool)]) -> (f32, i32, bool) {
        self.total_with(terms, usize::MAX, (0.0, 0, 0, false))
    }

    /// `total` with attacker `k`'s term replaced by `tk`.
    fn total_with(
        &self,
        terms: &[(f32, i32, i32, bool)],
        k: usize,
        tk: (f32, i32, i32, bool),
    ) -> (f32, i32, bool) {
        let pl = &self.g.players[self.d];
        let (mut value, mut dmg, mut poison, mut cmd) = (0.0, 0, 0, false);
        for (j, t) in terms.iter().enumerate() {
            let t = if j == k { &tk } else { t };
            value += t.0;
            dmg += t.1;
            poison += t.2;
            cmd |= t.3;
        }
        let after = pl.life - dmg;
        (
            value,
            after,
            after <= 0 || pl.poison as i32 + poison >= 10 || cmd,
        )
    }

    fn outcome(&self, plan: &BlockPlan) -> (f32, i32, bool) {
        self.total(&self.terms(plan))
    }

    fn score_of(&self, terms: &[(f32, i32, i32, bool)]) -> f32 {
        self.score_with(terms, usize::MAX, (0.0, 0, 0, false))
    }

    /// `score_of` with attacker `k`'s term replaced by `tk`.
    fn score_with(
        &self,
        terms: &[(f32, i32, i32, bool)],
        k: usize,
        tk: (f32, i32, i32, bool),
    ) -> f32 {
        self.score_at(terms, k, tk, self.danger)
    }

    /// `score_with`, life priced as if `danger` could come at us before our next turn.
    fn score_at(
        &self,
        terms: &[(f32, i32, i32, bool)],
        k: usize,
        tk: (f32, i32, i32, bool),
        danger: i32,
    ) -> f32 {
        let (value, after, lethal) = self.total_with(terms, k, tk);
        let life = self.g.players[self.d].life;
        value - life_cost(life, after, danger) - if lethal { 1000.0 } else { 0.0 }
    }

    /// Value blocks on `atts` (most valuable first): kill and survive, good trades, double
    /// blocks on big threats, free blocks.
    fn value_pass(&self, plan: &mut BlockPlan, atts: &[usize]) {
        let g = self.g;
        let wary = self.wary;
        // (attacker dies, blocker dies) when `b` alone blocks `a` (the same combat model as
        // everywhere else: combat power, double strike).
        let duel = |a: usize, b: usize| -> (bool, bool) {
            let bits = g.duel_memo(a, b, || {
                let c = clash(g, a, &[b]);
                c.att_dies as u8 | (c.dead.contains(&b) as u8) << 1
            });
            (bits & 1 != 0, bits & 2 != 0)
        };
        for &a in atts {
            let at = &g.perms[a];
            let menace = at.has(MENACE);
            let can = self.can(plan, a);
            // 1. Kill it and live (with a margin if they might have a trick).
            let safe = can
                .iter()
                .copied()
                .filter(|&b| {
                    let (ad, bd) = duel(a, b);
                    let margin_ok = !wary
                        || g.perms[b].t - at.p >= 2
                        || g.perms[b].has(FIRST_STRIKE | DEATHTOUCH);
                    ad && !bd && margin_ok
                })
                .min_by(|&x, &y| perm_value(g, x).partial_cmp(&perm_value(g, y)).unwrap());
            if let (Some(b), false) = (safe, menace) {
                if self.log {
                    plan.why.push(format!(
                        "{} blocked by {}: kills it and survives",
                        self.name(a),
                        self.name(b)
                    ));
                }
                plan.pairs.push((b, a));
                continue;
            }
            // 2. A trade that favours us.
            let av = perm_value(g, a);
            let trade = can
                .iter()
                .copied()
                .filter(|&b| {
                    let (ad, _) = duel(a, b);
                    ad && perm_value(g, b) + 0.5 <= av
                })
                .min_by(|&x, &y| perm_value(g, x).partial_cmp(&perm_value(g, y)).unwrap());
            if let (Some(b), false) = (trade, menace) {
                if self.log {
                    plan.why.push(format!(
                        "{} (v{:.1}) blocked by {} (v{:.1}): a trade in our favour",
                        self.name(a),
                        av,
                        self.name(b),
                        perm_value(g, b)
                    ));
                }
                plan.pairs.push((b, a));
                continue;
            }
            // 3. Double block a big threat (also answers menace).
            if av >= 5.0 && can.len() >= 2 {
                let mut pair: Option<(usize, usize, f32)> = None;
                for (x, &b1) in can.iter().enumerate() {
                    for &b2 in &can[x + 1..] {
                        // Can they kill it at all (before the full simulation)?
                        let (x1, x2) = (&g.perms[b1], &g.perms[b2]);
                        let hit = |x: &Perm| {
                            g.combat_power(x).max(0) as i32
                                * if x.has(DOUBLE_STRIKE) { 2 } else { 1 }
                        };
                        if hit(x1) + hit(x2) < (at.t - at.damage) as i32
                            && !x1.has(DEATHTOUCH)
                            && !x2.has(DEATHTOUCH)
                        {
                            continue;
                        }
                        let c = clash(g, a, &[b1, b2]);
                        if !c.att_dies {
                            continue;
                        }
                        // The attacker kills what it can (the most valuable first); the
                        // block is worth the attacker plus the damage it stops, now and on
                        // its next swing.
                        let loss: f32 = c.dead.iter().map(|&b| perm_value(g, b)).sum();
                        let credit = dmg_of(g, at) as f32 * 1.2;
                        if loss < av + credit && pair.is_none_or(|p| loss < p.2) {
                            pair = Some((b1, b2, loss));
                        }
                    }
                }
                if let Some((b1, b2, loss)) = pair {
                    if self.log {
                        plan.why.push(format!(
                            "{} (v{:.1}) double-blocked by {} and {} (risking v{:.1})",
                            self.name(a),
                            av,
                            self.name(b1),
                            self.name(b2),
                            loss
                        ));
                    }
                    plan.pairs.push((b1, a));
                    plan.pairs.push((b2, a));
                    continue;
                }
                // 3b. No pair can: gang-block a big threat with three of the cheapest seven.
                if av >= 8.0 && can.len() >= 3 {
                    if let Some((bl, loss)) = self.gang_block(a, &can, av) {
                        if self.log {
                            plan.why.push(format!(
                                "{} (v{:.1}) gang-blocked by {}, {} and {} (risking v{:.1})",
                                self.name(a),
                                av,
                                self.name(bl[0]),
                                self.name(bl[1]),
                                self.name(bl[2]),
                                loss
                            ));
                        }
                        for b in bl {
                            plan.pairs.push((b, a));
                        }
                        continue;
                    }
                }
            }
            // 4. A free block: the blocker survives the fight (with the trick margin), so
            // the damage stays off us at no cost.
            let free = can
                .iter()
                .copied()
                .filter(|&b| !menace && dmg_of(g, at) > 0 && !duel(a, b).1)
                .filter(|&b| !wary || safe_margin(at, &g.perms[b]))
                .min_by(|&x, &y| perm_value(g, x).partial_cmp(&perm_value(g, y)).unwrap());
            if let Some(b) = free {
                if self.log {
                    plan.why.push(format!(
                        "{} ({} power) blocked by {}: a free block (the blocker survives)",
                        self.name(a),
                        dmg_of(g, at),
                        self.name(b)
                    ));
                }
                plan.pairs.push((b, a));
                continue;
            }
            if self.log {
                plan.why.push(format!(
                    "{} (v{:.1}, {} power) not blocked: {} possible blocker(s), no safe kill, good trade or free block{}",
                    self.name(a),
                    av,
                    dmg_of(g, at),
                    can.len(),
                    if menace { " (menace)" } else { "" }
                ));
            }
        }
    }

    /// Three blockers (of the seven cheapest in `can`) that kill attacker `a` (worth `av`)
    /// for the least loss, if that loss is under its value plus the damage it stops.
    fn gang_block(&self, a: usize, can: &[usize], av: f32) -> Option<([usize; 3], f32)> {
        let g = self.g;
        let at = &g.perms[a];
        let mut c3: Vec<usize> = can.to_vec();
        c3.sort_by(|&x, &y| perm_value(g, x).partial_cmp(&perm_value(g, y)).unwrap());
        c3.truncate(7);
        let hp = (at.t - at.damage) as i32;
        let credit = dmg_of(g, at) as f32 * 1.2;
        let mut best: Option<([usize; 3], f32)> = None;
        for i in 0..c3.len() {
            for j in i + 1..c3.len() {
                for k in j + 1..c3.len() {
                    let bl = [c3[i], c3[j], c3[k]];
                    // Can they kill it at all (before the full simulation)?
                    if bl.iter().map(|&b| dmg_of(g, &g.perms[b])).sum::<i32>() < hp
                        && !bl.iter().any(|&b| g.perms[b].has(DEATHTOUCH))
                    {
                        continue;
                    }
                    let c = clash(g, a, &bl);
                    if !c.att_dies {
                        continue;
                    }
                    let loss: f32 = c.dead.iter().map(|&b| perm_value(g, b)).sum();
                    if loss < av + credit && best.is_none_or(|p| loss < p.1) {
                        best = Some((bl, loss));
                    }
                }
            }
        }
        best
    }

    /// Blocks for one unblocked attacker that change the outcome: each single blocker, or
    /// the two cheapest against menace; against a trampler, also stacks of two to four
    /// chump blockers (each one soaks its toughness).
    fn options(&self, plan: &BlockPlan, a: usize) -> Vec<Pick> {
        let g = self.g;
        let mut can = self.can(plan, a);
        let menace = g.perms[a].has(MENACE);
        let mut v: Vec<Pick> = if menace {
            Vec::new()
        } else {
            can.iter().map(|&b| Pick { b: [b; 4], n: 1 }).collect()
        };
        if can.len() < 2 {
            return v;
        }
        if g.perms[a].has(TRAMPLE) {
            // Most toughness for the value first.
            can.sort_by(|&x, &y| {
                let k =
                    |i: usize| perm_value(g, i) / (g.perms[i].t - g.perms[i].damage).max(1) as f32;
                k(x).partial_cmp(&k(y)).unwrap()
            });
            for n in 2..=can.len().min(4) {
                let mut b = [can[0]; 4];
                b[..n].copy_from_slice(&can[..n]);
                v.push(Pick { b, n });
            }
            return v;
        }
        if menace {
            can.sort_by(|&x, &y| perm_value(g, x).partial_cmp(&perm_value(g, y)).unwrap());
            v.push(Pick {
                b: [can[0], can[1], can[1], can[1]],
                n: 2,
            });
        }
        v
    }

    /// Chump blocks and trades that keep us alive and out of danger: for each unblocked
    /// attacker (most damage first), the block that improves the plan's score the most.
    fn protect_pass(&self, plan: &mut BlockPlan) -> Vec<(f32, i32, i32, bool)> {
        let g = self.g;
        let mut open: Vec<usize> = self
            .atts
            .iter()
            .copied()
            .filter(|&a| !plan.blocked(a))
            .collect();
        open.sort_by_key(|&a| -dmg_of(g, &g.perms[a]));
        let mut terms = self.terms(plan);
        let mut cur = self.score_of(&terms);
        for a in open {
            let k = self.atts.iter().position(|&x| x == a).unwrap();
            let mut best: Option<(f32, Pick, (f32, i32, i32, bool))> = None;
            for bl in self.options(plan, a) {
                let t = self.term(a, bl.list());
                let s = self.score_with(&terms, k, t);
                if best.as_ref().is_none_or(|x| s > x.0) {
                    best = Some((s, bl, t));
                }
            }
            match best {
                Some((s, bl, t)) if s > cur => {
                    if self.log {
                        let (_, before, lethal) = self.outcome(plan);
                        let names: Vec<String> = bl.list().iter().map(|&b| self.name(b)).collect();
                        plan.why.push(format!(
                            "{} ({} power) blocked by {}: {} (life {} -> {}, danger {})",
                            self.name(a),
                            dmg_of(g, &g.perms[a]),
                            names.join(" and "),
                            if lethal {
                                "the unblocked damage would be lethal"
                            } else {
                                "keeps our life out of danger"
                            },
                            g.players[self.d].life,
                            before,
                            self.danger
                        ));
                    }
                    for &b in bl.list() {
                        plan.pairs.push((b, a));
                    }
                    terms[k] = t;
                    cur = s;
                }
                _ => {
                    if self.log && self.outcome(plan).2 {
                        plan.why.push(format!(
                            "{} would be lethal but can't be blocked usefully",
                            self.name(a)
                        ));
                    }
                }
            }
        }
        self.stack_on_tramplers(plan, &mut terms, &mut cur);
        terms
    }

    /// Blockers that can block more than one creature (CR 509.1a: "can block an additional
    /// creature", "any number of creatures"; `Game::max_blocks`): one that already blocks
    /// also stops another attacker's damage when it survives all of them together and the
    /// score improves. It is counted as a wall there: no kill is claimed for its damage,
    /// which it deals to the attackers the other passes gave it.
    /// True if it added a block. Skipped in games without such a card
    /// (`GameExtra::multi_block_cards`) and for a seat with `exp::MULTI_BLOCK`.
    fn extra_blocks(&self, plan: &mut BlockPlan) -> bool {
        let g = self.g;
        let nb = self.blockers.len();
        if !g.ext.multi_block_cards
            || !exp_on(g, self.d, exp::MULTI_BLOCK)
            || !self.blockers.iter().any(|&b| g.max_blocks(b) > 1)
        {
            return false;
        }
        let mut added = false;
        let mut terms = self.terms(plan);
        let mut cur = self.score_of(&terms);
        let mut by_dmg: Vec<usize> = (0..self.atts.len()).collect();
        by_dmg.sort_by_key(|&k| -dmg_of(g, &g.perms[self.atts[k]]));
        for (j, &b) in self.blockers.iter().enumerate() {
            let max = g.max_blocks(b);
            if max <= 1 || !plan.used(b) {
                continue;
            }
            let bx = &g.perms[b];
            let immune = bx.has(INDESTRUCTIBLE | NO_DAMAGE);
            for &k in &by_dmg {
                let a = self.atts[k];
                let mine: Vec<usize> = plan.pairs.iter().filter(|p| p.0 == b).map(|p| p.1).collect();
                if mine.len() >= max {
                    break;
                }
                let at = &g.perms[a];
                if mine.contains(&a)
                    || !self.able[k * nb + j]
                    || at.has(MENACE) && !plan.blocked(a)
                    || terms[k].1 == 0 && terms[k].2 == 0 && !terms[k].3
                {
                    continue;
                }
                // It must survive everything it blocks.
                let foes = || mine.iter().chain(std::iter::once(&a)).map(|&f| &g.perms[f]);
                let taken: i32 = foes().map(|f| dmg_of(g, f)).sum();
                if !immune
                    && (taken >= (bx.t - bx.damage) as i32
                        || foes().any(|f| f.has(DEATHTOUCH) && dmg_of(g, f) > 0))
                {
                    continue;
                }
                let mut bl: Vec<usize> = plan.pairs.iter().filter(|p| p.1 == a).map(|p| p.0).collect();
                bl.push(b);
                let t = self.term(a, &bl);
                let t = (terms[k].0, t.1, t.2, t.3);
                let s = self.score_with(&terms, k, t);
                if s > cur {
                    if self.log {
                        plan.why.push(format!(
                            "{} also blocks {} (it can block {} creatures)",
                            self.name(b),
                            self.name(a),
                            if max == usize::MAX { "any number of".into() } else { max.to_string() }
                        ));
                    }
                    plan.pairs.push((b, a));
                    terms[k] = t;
                    cur = s;
                    added = true;
                }
            }
        }
        added
    }

    /// Tramplers that are already blocked but still push damage through: add one to three
    /// more chump blockers (most toughness for the value first) when that improves the score.
    fn stack_on_tramplers(
        &self,
        plan: &mut BlockPlan,
        terms: &mut [(f32, i32, i32, bool)],
        cur: &mut f32,
    ) {
        let g = self.g;
        for (k, &a) in self.atts.iter().enumerate() {
            if !g.perms[a].has(TRAMPLE) || !plan.blocked(a) || terms[k].1 == 0 {
                continue;
            }
            let mut can = self.can(plan, a);
            if can.is_empty() {
                continue;
            }
            can.sort_by(|&x, &y| {
                let k =
                    |i: usize| perm_value(g, i) / (g.perms[i].t - g.perms[i].damage).max(1) as f32;
                k(x).partial_cmp(&k(y)).unwrap()
            });
            let mut bl: Vec<usize> = plan
                .pairs
                .iter()
                .filter(|p| p.1 == a)
                .map(|p| p.0)
                .collect();
            let have = bl.len();
            let mut best: Option<(f32, usize, (f32, i32, i32, bool))> = None;
            for n in 1..=can.len().min(3) {
                bl.truncate(have);
                bl.extend_from_slice(&can[..n]);
                let t = self.term(a, &bl);
                let s = self.score_with(terms, k, t);
                if s > *cur && best.as_ref().is_none_or(|x| s > x.0) {
                    best = Some((s, n, t));
                }
            }
            if let Some((s, n, t)) = best {
                if self.log {
                    let names: Vec<String> = can[..n].iter().map(|&b| self.name(b)).collect();
                    plan.why.push(format!(
                        "{} (trample) also blocked by {}: soaks more of its damage",
                        self.name(a),
                        names.join(" and ")
                    ));
                }
                for &b in &can[..n] {
                    plan.pairs.push((b, a));
                }
                terms[k] = t;
                *cur = s;
            }
        }
    }

    /// Survival first: block the biggest hitters (with the blocker that loses least) until
    /// the rest can't put us in danger, then value blocks with what's left.
    fn survival_plan(&self) -> (BlockPlan, Vec<(f32, i32, i32, bool)>) {
        let g = self.g;
        let life = g.players[self.d].life;
        let mut plan = BlockPlan::default();
        let mut by_dmg = self.atts.clone();
        by_dmg.sort_by_key(|&a| -dmg_of(g, &g.perms[a]));
        // (`exp::CMDR_BLOCK`) a commander whose damage would be lethal commander damage is
        // blocked first, at any life.
        let pl = &g.players[self.d];
        let cmd_lethal = |a: usize| {
            let x = &g.perms[a];
            x.commander > 0
                && pl.cmd_damage[x.owner as usize % 8][x.commander as usize % 3]
                    + dmg_of(g, x).max(0)
                    >= 21
        };
        let cmd_block = exp_on(g, self.d, exp::CMDR_BLOCK);
        if cmd_block {
            by_dmg.sort_by_key(|&a| !cmd_lethal(a));
        }
        let mut rem: i32 = by_dmg.iter().map(|&a| dmg_of(g, &g.perms[a])).sum();
        let mut rest = Vec::new();
        for a in by_dmg {
            let dmg = dmg_of(g, &g.perms[a]);
            if life - rem > self.danger.max(3) && !(cmd_block && cmd_lethal(a)) {
                rest.push(a);
                continue;
            }
            let mut best: Option<(f32, Pick, i32)> = None;
            for bl in self.options(&plan, a) {
                let c = clash(g, a, bl.list());
                let net = if c.att_dies { perm_value(g, a) } else { 0.0 }
                    - c.dead.iter().map(|&b| perm_value(g, b)).sum::<f32>();
                // The block that keeps the most damage off us, then the cheapest: a 12/12
                // trampler double-blocked by a 7/7 and a 3/6 lets nothing through, either
                // alone lets 5 or 6 through (game logs: a player died to a swing they could
                // have survived at 1 life).
                if best
                    .as_ref()
                    .is_none_or(|x| c.through < x.2 || c.through == x.2 && net > x.0)
                {
                    best = Some((net, bl, c.through));
                }
            }
            match best {
                Some((_, bl, through)) => {
                    if self.log {
                        let names: Vec<String> = bl.list().iter().map(|&b| self.name(b)).collect();
                        plan.why.push(format!(
                            "survival first: {} ({} power) blocked by {}",
                            self.name(a),
                            dmg,
                            names.join(" and ")
                        ));
                    }
                    for &b in bl.list() {
                        plan.pairs.push((b, a));
                    }
                    rem -= dmg - through;
                }
                None => rest.push(a),
            }
        }
        rest.sort_by(|&x, &y| perm_value(g, y).partial_cmp(&perm_value(g, x)).unwrap());
        self.value_pass(&mut plan, &rest);
        let terms = self.protect_pass(&mut plan);
        (plan, terms)
    }
}

/// How `d` blocks: kill-and-survive first, good trades, double blocks on big threats, free
/// blocks; then chump blocks and trades when the damage would kill us or leave us in reach
/// of the next round's attacks (or, when that isn't enough, survival first: the biggest
/// hitters get blocked before value blocks). Careful about tricks when the attacker has
/// mana up.
pub fn declare_blocks(g: &Game, d: usize, attacks: &[Attack]) -> Vec<(u32, u32)> {
    declare_blocks_why(g, d, attacks, None)
}

/// `declare_blocks`, with the reasons written to `why` (for the game log).
pub fn declare_blocks_why(
    g: &Game,
    d: usize,
    attacks: &[Attack],
    why: Option<&mut Vec<String>>,
) -> Vec<(u32, u32)> {
    let Some((_, mut plan)) = plan_blocks(g, d, attacks, why.is_some(), None) else {
        return Vec::new();
    };
    if let Some(w) = why {
        w.append(&mut plan.why);
    }
    plan.pairs
        .iter()
        .map(|&(b, a)| (g.perms[b].id, g.perms[a].id))
        .collect()
}

/// The blocking AI's plan against `attacks` (None when nothing attacks), with its score.
/// `skip`: a creature of `d`'s that won't block (one the attacker plans to stop, see
/// `group_value`).
fn plan_blocks(
    g: &Game,
    d: usize,
    attacks: &[Attack],
    log: bool,
    skip: Option<usize>,
) -> Option<(f32, BlockPlan)> {
    let _board = g.ext.sources_memo.scope();
    let mut atts: Vec<usize> = attacks.iter().filter_map(|at| g.idx(at.attacker)).collect();
    if atts.is_empty() {
        return None;
    }
    atts.sort_by(|&x, &y| perm_value(g, y).partial_cmp(&perm_value(g, x)).unwrap());
    let blockers: Vec<usize> = (0..g.perms.len())
        .filter(|&i| {
            let x = &g.perms[i];
            x.ctrl as usize == d
                && x.is_creature()
                && !x.tapped
                && !x.locked
                && !x.has(CANT_BLOCK)
                && skip != Some(i)
                && !lifeline(g, i)
        })
        .collect();
    let attacker_ctrl = g.perms[atts[0]].ctrl as usize;
    let wary = !g.players[attacker_ctrl].hand.is_empty() && g.mana_available(attacker_ctrl) >= 2;
    let mut able = Vec::with_capacity(atts.len() * blockers.len());
    atts.iter().for_each(|&a| able.extend(g.who_can_block(&blockers, a)));
    let bk = Blocking {
        g,
        d,
        atts,
        blockers,
        able,
        wary,
        danger: danger_before_turn(g, d, attacker_ctrl),
        log,
    };
    let mut plan = BlockPlan::default();
    bk.value_pass(&mut plan, &bk.atts);
    let terms = bk.protect_pass(&mut plan);
    let mut score = bk.score_of(&terms);
    let (_, after, lethal) = bk.total(&terms);
    if lethal || after <= bk.danger.max(3) {
        let (alt, terms) = bk.survival_plan();
        let s = bk.score_of(&terms);
        if s > score + 0.5 {
            plan = alt;
            score = s;
        }
    }
    if bk.extra_blocks(&mut plan) {
        score = score.max(bk.score_of(&bk.terms(&plan)));
    }
    Some((score, plan))
}

/// Damage `group` gets through to `o` if `o` blocks the biggest blockable attackers with
/// its untapped creatures, one each (chump blocks; trample carries over).
fn lethal_through(g: &Game, o: usize, group: &[usize], blockers: &[i16]) -> i32 {
    let mut through: i32 = 0;
    let mut nb = blockers.len();
    for &a in group {
        let at = &g.perms[a];
        let kw = exp_on(g, at.ctrl as usize, exp::LETHAL_KW);
        // Damage a trampler gets past blockers of toughness `t` (`exp::LETHAL_KW`).
        let past = |t: &[i16]| -> i32 {
            if kw {
                let soak: i32 = t
                    .iter()
                    .map(|&x| if at.has(DEATHTOUCH) { x.clamp(0, 1) } else { x.max(0) } as i32)
                    .sum();
                (dmg_of(g, at) - soak).max(0)
            } else {
                (at.p - t.iter().copied().sum::<i16>()).max(0) as i32
            }
        };
        // A menace attacker takes two blockers.
        if at.has(MENACE) && nb >= 2 && !evades_all(g, o, a) {
            nb -= 2;
            if at.has(TRAMPLE) {
                through += past(&blockers[nb..(nb + 2).min(blockers.len())]);
            }
            continue;
        }
        if evades_all(g, o, a) || nb == 0 || (at.has(MENACE) && nb < 2) {
            through += (dmg_of(g, at) + g.players[o].attacked_power as i32).max(0);
        } else {
            nb -= 1;
            if at.has(TRAMPLE) {
                through += past(&blockers[nb..(nb + 1).min(blockers.len())]);
            }
        }
    }
    through
}

/// Combat damage commander `a` gets through to `o` however `o` blocks it: all of it when
/// nothing of `o`'s can block it (or menace and one blocker); otherwise nothing without
/// trample, and with trample what is left after every creature that could block it has
/// soaked its toughness (the defender may put them all in front of it).
fn cmdr_through(g: &Game, o: usize, a: usize) -> i32 {
    let at = &g.perms[a];
    let tough: Vec<i16> = (0..g.perms.len())
        .filter(|&b| {
            let x = &g.perms[b];
            x.ctrl as usize == o && x.is_creature() && !x.tapped && g.can_block(b, a)
        })
        .map(|b| g.perms[b].t)
        .collect();
    let need = if at.has(MENACE) { 2 } else { 1 };
    if tough.len() < need {
        return (dmg_of(g, at) + g.players[o].attacked_power as i32).max(0);
    }
    if !at.has(TRAMPLE) {
        return 0;
    }
    // A deathtouch trampler need assign each blocker only 1 (`exp::LETHAL_KW`).
    let dt = at.has(DEATHTOUCH) && exp_on(g, at.ctrl as usize, exp::LETHAL_KW);
    let soak: i32 = tough
        .iter()
        .map(|&t| if dt { t.clamp(0, 1) } else { t.max(0) } as i32)
        .sum();
    (dmg_of(g, at) - soak).max(0)
}

/// (`exp::CMDR_LETHAL`) Does commander `a`, attacking `o`, bring its commander damage to
/// that player to 21 (CR 903.10a) even if `o` blocks it with everything that can?
fn cmdr_kills(g: &Game, o: usize, a: usize) -> bool {
    let x = &g.perms[a];
    x.commander > 0
        && g.players[o].cmd_damage[x.owner as usize % 8][x.commander as usize % 3]
            + cmdr_through(g, o, a)
            >= 21
}

/// No creature of `o` can block attacker `a` (flying, unblockable, ...).
fn evades_all(g: &Game, o: usize, a: usize) -> bool {
    g.perms[a].has(FLYING | UNBLOCKABLE)
        && !(0..g.perms.len()).any(|b| g.perms[b].ctrl as usize == o && g.can_block(b, a))
}

/// How close `o` is to winning: 1 when its board could kill someone next turn (fliers and
/// unblockables in full, the rest at half), plus 0.6 when it is far ahead of the table.
fn alarm(g: &Game, o: usize) -> f32 {
    let clock: i32 = g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize == o && x.is_creature() && !x.has(DEFENDER))
        .map(|x| {
            let d = dmg_of(g, x);
            if x.has(FLYING | UNBLOCKABLE) {
                d
            } else {
                d / 2
            }
        })
        .sum();
    let weakest = g
        .opponents(o)
        .iter()
        .map(|&p| g.players[p].life)
        .min()
        .unwrap_or(i32::MAX);
    let mut a = if clock >= weakest { 1.0 } else { 0.0 };
    let mut ts: Vec<f32> = (0..g.players.len())
        .filter(|&p| g.players[p].alive)
        .map(|p| threat(g, p))
        .collect();
    ts.sort_by(|x, y| y.partial_cmp(x).unwrap());
    if ts.len() >= 2 && threat(g, o) >= ts[0] && ts[0] >= 1.6 * ts[1].max(1.0) {
        a += 0.6;
    }
    a
}

/// "You may pay {N} up to three (two) times. When you do, choose up to that many" (Hawkeye's
/// Trick Arrows): (N, most modes), else None.
pub(crate) fn paid_modes(ab: &SimAbility) -> Option<(u32, usize)> {
    let rest = ab.text.split("you may pay {").nth(1)?;
    let most = if has!(ab.text, "up to three times") {
        3
    } else if has!(ab.text, "up to two times") {
        2
    } else {
        return None;
    };
    let n = rest
        .split('}')
        .next()
        .and_then(|d| d.parse().ok())
        .unwrap_or(1);
    Some((n, most))
}

/// A mode that stops a blocker ("target creature can't block this turn").
fn stops_a_blocker(ab: &SimAbility, r: &std::ops::Range<usize>) -> bool {
    ab.effects[r.clone()]
        .iter()
        .any(|e| matches!(e, Effect::Rule(l) if l == "can't block this turn"))
}

/// What attacking with `a` is worth through its own triggers - "whenever ~ attacks" and,
/// without vigilance, "whenever ~ becomes tapped" - with `mana` to pay for them (Hawkeye's
/// Trick Arrows: the paid modes worth their mana, as the resolver picks them, less what
/// that mana would have cast after combat - the price `modes_worth_paying` weighs).
///
/// A mode that stops a blocker (Net) isn't counted on: the resolver uses it when the attack
/// meets a blocker worth stopping (`net_target`). Measured on a Thanos deck, 20,000 paired
/// games on each of two seeds: Hawkeye played 1.2 win-rate points worse than the same 2/2
/// first strike, reach without arrows while the attack plan priced the arrows at a flat
/// half point a mana and predicted the blocks without the blocker its Net would stop; 0.5
/// worse with the arrows priced as the resolver prices them; level (+0.0) with the Net
/// left out of the plan too.
pub(crate) fn attack_trigger_value(g: &Game, a: usize, mana: u32) -> f32 {
    let x = &g.perms[a];
    let p = x.ctrl as usize;
    let mut v = 0.0;
    for (k, ab) in g.abilities_of(x).iter().enumerate() {
        let fires = match &ab.trig {
            Trig::Attacks => !(ab.once_per_turn && k < 32 && x.fired & (1 << k) != 0),
            Trig::Event(Ev::Tapped, _) => {
                !x.has(VIGILANCE) && has!(ab.text, "whenever ~") && !has!(ab.text, "whenever ~ or")
            }
            _ => false,
        };
        if !fires {
            continue;
        }
        let Some((n, most)) = paid_modes(ab).filter(|_| ab.modal) else {
            v += ability_now(g, p, ab, Some(x.id)).max(0.0);
            continue;
        };
        let mut ranked: Vec<f32> = Vec::new();
        for (m, r) in ab.mode_groups().iter().enumerate() {
            if stops_a_blocker(ab, r) {
                continue;
            }
            let (t, cr) = ab.mode_text(m);
            let mv: f32 = ab.effects[r.clone()]
                .iter()
                .map(|e| effect_now(g, p, e, t, Some(x.id), cr))
                .sum();
            if mv >= 0.5 * n as f32 {
                ranked.push(mv);
            }
        }
        ranked.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let afford = ((mana / n.max(1)) as usize).min(most);
        // The modes worth their mana: what paying for `k` of them costs is the spells that
        // mana would have cast after combat (and half a point a mana at least).
        let (mut best, mut sum) = (0.0f32, 0.0f32);
        for (i, mv) in ranked.iter().take(afford).enumerate() {
            sum += mv;
            let m = n * (i as u32 + 1);
            best = best.max(sum - post_combat_loss(g, p, m).max(0.5 * m as f32));
        }
        v += best;
    }
    v
}

/// The value of sending `group` at opponent `o`, predicting `o`'s blocks with the blocking
/// AI: damage that gets through (weighted by how much we want to hurt `o`), creatures
/// killed on each side. Also the attackers that would die for less than they take
/// (`bad`), and how many blocks were predicted. `w`: how much we want to hurt `o`.
fn group_value(g: &Game, o: usize, w: f32, group: &[usize]) -> (f32, Vec<usize>, usize) {
    if group.is_empty() {
        return (0.0, Vec::new(), 0);
    }
    let attacks: Vec<Attack> = group
        .iter()
        .map(|&a| Attack {
            attacker: g.perms[a].id,
            def: Def::Player(o),
            blockers: Vec::new(),
            blocked: false,
        })
        .collect();
    // An open board blocks nothing (no need to ask the blocking AI).
    let open = !g.perms.iter().any(|x| {
        x.ctrl as usize == o && x.is_creature() && !x.tapped && !x.locked && !x.has(CANT_BLOCK)
    });
    // The attackers' own attack triggers.
    let me = g.perms[group[0]].ctrl as usize;
    let mut trig = vec![0.0; group.len()];
    if group.iter().any(|&a| {
        g.abilities_of(&g.perms[a])
            .iter()
            .any(|ab| matches!(ab.trig, Trig::Attacks | Trig::Event(Ev::Tapped, _)))
    }) {
        let mana = g.mana_available(me);
        for (k, &a) in group.iter().enumerate() {
            trig[k] = attack_trigger_value(g, a, mana);
        }
    }
    // Damage counts for how much it shortens the defender's clock (as at 20 life: x1; at
    // 10: x1.33; at 40: x0.83).
    let w = w * (1.0 + 10.0 / g.players[o].life.max(1) as f32) / 1.5;
    let blocks = if open {
        Vec::new()
    } else {
        declare_blocks(g, o, &attacks)
    };
    let mut value = 0.0;
    let mut bad = Vec::new();
    for (k, &a) in group.iter().enumerate() {
        let at = &g.perms[a];
        let mut bl: Vec<usize> = blocks
            .iter()
            .filter(|(_, x)| *x == at.id)
            .filter_map(|(b, _)| g.idx(*b))
            .collect();
        if at.has(MENACE) && bl.len() == 1 {
            bl.clear();
        }
        if bl.is_empty() {
            value += (dmg_of(g, at) + g.players[o].attacked_power as i32).max(0) as f32 * 0.6 * w
                + trig[k];
            continue;
        }
        // Blocked: what dies on each side, and what tramples over.
        let c = clash(g, a, &bl);
        let killed: f32 = c.dead.iter().map(|&b| perm_value(g, b)).sum();
        // (`engine_loss`: experiments on a power-up commander's worth; otherwise 1.)
        let net = killed + c.through as f32 * 0.6 * w + trig[k]
            - if c.att_dies {
                perm_value(g, a) * engine_loss(g, a)
            } else {
                0.0
            };
        if c.att_dies && net < 0.0 && !g.must_attack(a) {
            bad.push(a);
        }
        value += net;
    }
    // `exp::BURST_PLAN`: the double strike and extra combat the group sets off.
    if exp_on(g, me, exp::BURST_PLAN) {
        let (bonus, keep) = burst_value(g, me, o, group, &blocks, w);
        if bonus > 0.0 {
            value += bonus;
            // A burst enabler that dies is still worth sending.
            bad.retain(|a| !keep.contains(a));
        }
    }
    (value, bad, blocks.len())
}

/// `exp::BURST_PLAN`: what `group` attacking `o` gains from combat multipliers beyond its
/// printed damage, given the predicted `blocks`: the second strike of attackers an
/// attacking enabler gives double strike to (Dáin Ironfoot: the equipped ones), and a second
/// combat set off by the attack (Desert Were-Worm's total power 12, Aurelia's first attack):
/// about the first swing's unblocked damage again. Also the enablers, which shouldn't be
/// dropped from the group for dying. `w`: the damage weight `group_value` uses.
fn burst_value(
    g: &Game,
    me: usize,
    o: usize,
    group: &[usize],
    blocks: &[(u32, u32)],
    w: f32,
) -> (f32, Vec<usize>) {
    let unblocked = |a: usize| -> i32 {
        let id = g.perms[a].id;
        let bl: Vec<usize> = blocks
            .iter()
            .filter(|(_, x)| *x == id)
            .filter_map(|(b, _)| g.idx(*b))
            .collect();
        if bl.is_empty() || (g.perms[a].has(MENACE) && bl.len() == 1) {
            g.combat_power(&g.perms[a]).max(0) as i32
        } else {
            clash(g, a, &bl).through.max(0) / if g.perms[a].has(DOUBLE_STRIKE) { 2 } else { 1 }
        }
    };
    let equipped = |a: usize| {
        let id = g.perms[a].id;
        g.perms.iter().any(|x| x.attached == Some(id) && x.is(T_EQUIPMENT))
    };
    let mut bonus = 0.0;
    let mut keep = Vec::new();
    // Double strike for the attackers (once, however many enablers).
    let enabler = group.iter().copied().find_map(|e| {
        g.abilities_of(&g.perms[e]).iter().find_map(|ab| {
            (matches!(ab.trig, Trig::Attacks)
                && ab.text.contains("double strike")
                && ab.text.contains("attacking"))
            .then(|| (e, ab.text.contains("equipped")))
        })
    });
    let mut ds = 0;
    if let Some((e, only_equipped)) = enabler {
        for &a in group {
            if g.perms[a].has(DOUBLE_STRIKE) || (only_equipped && !equipped(a)) {
                continue;
            }
            ds += unblocked(a);
        }
        if ds > 0 {
            bonus += ds as f32 * 0.6 * w;
            keep.push(e);
        }
    }
    // An additional combat phase.
    let total: i32 = group.iter().map(|&a| g.perms[a].p.max(0) as i32).sum();
    let extra = g.perms.iter().enumerate().any(|(i, x)| {
        x.ctrl as usize == me
            && g.abilities_of(x).iter().enumerate().any(|(k, ab)| {
                if !ab.text.contains("additional combat phase")
                    || (ab.once_per_turn || ab.text.contains("first time each turn"))
                        && k < 32
                        && x.fired & (1 << k) != 0
                {
                    return false;
                }
                match ab.trig {
                    Trig::Attacks => group.contains(&i),
                    Trig::Event(Ev::OthersAttack, _) => {
                        let need = ab
                            .text
                            .split("total power ")
                            .nth(1)
                            .and_then(|t| t.split(' ').next())
                            .and_then(|n| n.parse::<i32>().ok())
                            .unwrap_or(0);
                        total >= need
                    }
                    _ => false,
                }
            })
    });
    if extra && g.players[me].extra_combats == 0 {
        let first: i32 = group.iter().map(|&a| unblocked(a)).sum::<i32>() + ds;
        // The blockers are untapped again, so a bit less gets through the second time.
        bonus += first as f32 * 0.6 * w * tuned!("MSH_BURST_EXTRA", 0.7);
    }
    let _ = o;
    (bonus, keep)
}

/// During our combat, before blocks: the creature of a player we attack whose not blocking
/// helps our attack most (for "target creature can't block this turn", Hawkeye's Net), as
/// `group_value` predicts it. None when no blocker matters.
pub fn blocker_to_stop(g: &Game, me: usize) -> Option<u32> {
    let mut best: Option<(f32, u32)> = None;
    let mut defs: Vec<usize> = g.ext.attack_def.iter().map(|x| x.1 as usize).collect();
    defs.sort_unstable();
    defs.dedup();
    for o in defs {
        let attacks: Vec<Attack> = g
            .ext
            .attack_def
            .iter()
            .filter(|x| x.1 as usize == o && g.idx(x.0).is_some())
            .map(|x| Attack {
                attacker: x.0,
                def: Def::Player(o),
                blockers: Vec::new(),
                blocked: false,
            })
            .collect();
        let Some((base, plan)) = plan_blocks(g, o, &attacks, false, None) else {
            continue;
        };
        let mut used: Vec<usize> = plan.pairs.iter().map(|p| p.0).collect();
        used.sort_unstable();
        used.dedup();
        for b in used {
            // The defender's score drops the most without it.
            let s = plan_blocks(g, o, &attacks, false, Some(b)).map_or(base, |x| x.0);
            let gain = (base - s) * weight(g, me, o).max(0.3);
            if gain > 0.0 && best.is_none_or(|x| gain > x.0) {
                best = Some((gain, g.perms[b].id));
            }
        }
    }
    best.map(|x| x.1)
}

/// The creatures the opponents in `opps` could attack with next time around: (damage, index).
fn swings(g: &Game, opps: &[usize]) -> Vec<(i32, usize)> {
    g.perms
        .iter()
        .enumerate()
        .filter(|(_, x)| opps.contains(&(x.ctrl as usize)) && x.is_creature() && !x.has(DEFENDER))
        .map(|(i, x)| (dmg_of(g, x), i))
        .filter(|x| x.0 > 0)
        .collect()
}

/// Damage the opponents' `swings` could deal `me` before `me`'s next turn if the creatures
/// in `out` (without vigilance) are tapped: each one weighted by the chance its controller
/// picks us, minus what our untapped creatures can block (one attacker each).
fn crack_back(
    g: &Game,
    me: usize,
    swings: &[(i32, usize)],
    out: &[(u32, Def)],
    hand_def: &[bool],
) -> f32 {
    // Our defenders (untapped, staying home): whether each can block fliers.
    let mut defenders: Vec<bool> = g
        .perms
        .iter()
        .filter(|x| {
            x.ctrl as usize == me
                && x.is_creature()
                && !x.has(CANT_BLOCK)
                && !x.tapped
                && (x.has(VIGILANCE) || !out.iter().any(|(id, _)| *id == x.id))
        })
        .map(|x| x.has(FLYING | REACH))
        .collect();
    // Creatures we can still cast after combat block too.
    defenders.extend_from_slice(hand_def);
    // An opponent we hit this turn is more likely to hit back, and a player with no
    // blockers left is the table's favourite target.
    let (mut wh, mut wo) = (0.5, 0.25);
    if defenders.is_empty() {
        (wh, wo) = (0.75, 0.375);
    }
    let mut threats: Vec<(f32, usize)> = swings
        .iter()
        .map(|&(d, i)| {
            let o = g.perms[i].ctrl as usize;
            let hit = out.iter().any(|&(_, x)| g.def_player(x) == Some(o));
            (d as f32 * if hit { wh } else { wo }, i)
        })
        .collect();
    threats.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap());
    // Ground blockers first, so fliers and reach are left for the fliers.
    defenders.sort();
    let mut used = vec![false; defenders.len()];
    let mut sum = 0.0;
    for (v, i) in threats {
        let t = &g.perms[i];
        let fits = |k: usize, used: &[bool]| {
            !used[k] && !t.has(UNBLOCKABLE) && !(t.has(FLYING) && !defenders[k])
        };
        let Some(k) = (0..defenders.len()).find(|&k| fits(k, &used)) else {
            sum += v;
            continue;
        };
        // A menace attacker takes two blockers.
        if t.has(MENACE) {
            match (k + 1..defenders.len()).find(|&k2| fits(k2, &used)) {
                Some(k2) => {
                    used[k] = true;
                    used[k2] = true;
                }
                None => sum += v,
            }
            continue;
        }
        used[k] = true;
    }
    sum
}

/// What paying `tax` more mana in attack taxes (after `spent` already) costs `me`: at least
/// 0.35 a mana, or what that mana would have cast after combat.
fn tax_price(g: &Game, me: usize, spent: u32, tax: u32) -> f32 {
    // (`MSH_TAX_PRICE=<per mana>`, every seat: 0 makes attackers ignore the tax's cost - a
    // check on how much a Propaganda's measured value rests on this price.)
    let price = tuned!("MSH_TAX_PRICE", 0.35);
    if price <= 0.0 {
        return 0.0;
    }
    let flat = tax as f32 * price;
    if tax == 0 {
        return flat;
    }
    let lost = post_combat_loss(g, me, spent + tax) - post_combat_loss(g, me, spent);
    flat.max(lost)
}

/// The part of ability `a`'s value (as `ability_now` counts it) that is an until-end-of-turn
/// pump or keyword grant for all of `p`'s creatures and would go to creatures that won't
/// attack: all of it after combat, and before combat whatever the attack planner (asked now)
/// keeps home. 0 for anything else.
fn unused_team_pump(g: &Game, p: usize, a: &SimAbility, src: Option<u32>, post: bool) -> f32 {
    let team: f32 = a
        .effects
        .iter()
        .filter(|e| {
            matches!(e, Effect::Pump { until_eot: true, to, .. } | Effect::Grant { until_eot: true, to, .. } if to.mass)
        })
        .map(|e| effect_now(g, p, e, &a.text, src, a.card_restr))
        .sum();
    if team <= 0.0 || a.modal {
        return 0.0;
    }
    if post || g.active != p || g.in_combat {
        return team;
    }
    let mine = g
        .perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is_creature())
        .count()
        .max(1);
    let attackers = declare_attacks(g, p).len().min(mine);
    team * (mine - attackers) as f32 / mine as f32
}

/// Mana to keep for attack taxes (Propaganda, Dáin) before combat: what the lethal swings
/// the attack planner finds now would cost. 0 when no opponent taxes attacks.
pub fn attack_tax_reserve(g: &Game, me: usize) -> u32 {
    if !g.rule_anywhere(R_ATTACK_TAX) {
        return 0;
    }
    let mana = g.mana_available(me);
    let mut ready: Vec<usize> = (0..g.perms.len())
        .filter(|&i| g.perms[i].ctrl as usize == me && g.can_attack(i))
        .collect();
    ready.sort_by(|&x, &y| g.perms[y].p.cmp(&g.perms[x].p));
    for o in g.opponents(me) {
        let tax = g.attack_tax(o);
        if tax == 0 {
            continue;
        }
        let blockers = blocker_toughness(g, o);
        let mut order = ready.clone();
        order.sort_by_key(|&a| !evades_all(g, o, a));
        let order = best_k(g, o, &order, (mana / tax) as usize, &blockers);
        let life = g.players[o].life;
        if let Some(k) =
            (1..=order.len()).find(|&k| lethal_through(g, o, &order[..k], &blockers) >= life)
        {
            return tax * (k + 1).min(order.len()) as u32;
        }
    }
    0
}

/// The `k` attackers of `order` (evasive first, then the biggest) that get the most damage
/// through `o`'s `blockers`: the best split between evasive and other attackers, biggest
/// first in each; in `order`'s order.
fn best_k(g: &Game, o: usize, order: &[usize], k: usize, blockers: &[i16]) -> Vec<usize> {
    if k >= order.len() {
        return order.to_vec();
    }
    let (ev, rest): (Vec<usize>, Vec<usize>) = order.iter().partition(|&&a| evades_all(g, o, a));
    let by_dmg = |v: &[usize]| {
        let mut v = v.to_vec();
        v.sort_by_key(|&a| -dmg_of(g, &g.perms[a]));
        v
    };
    let (ev, rest) = (by_dmg(&ev), by_dmg(&rest));
    let mut best: Option<(i32, Vec<usize>)> = None;
    for e in 0..=k.min(ev.len()) {
        if k - e > rest.len() {
            continue;
        }
        let set: Vec<usize> = order
            .iter()
            .copied()
            .filter(|a| ev[..e].contains(a) || rest[..k - e].contains(a))
            .collect();
        let t = lethal_through(g, o, &set, blockers);
        if best.as_ref().is_none_or(|b| t > b.0) {
            best = Some((t, set));
        }
    }
    best.map_or_else(Vec::new, |b| b.1)
}

/// The toughness of each creature `o` could block with, lowest first.
fn blocker_toughness(g: &Game, o: usize) -> Vec<i16> {
    let mut blockers: Vec<i16> = (0..g.perms.len())
        .filter(|&b| {
            g.perms[b].ctrl as usize == o
                && g.perms[b].is_creature()
                && !g.perms[b].tapped
                && !g.perms[b].has(CANT_BLOCK)
        })
        .map(|b| g.perms[b].t)
        .collect();
    blockers.sort();
    blockers
}

/// The creature cards in `me`'s hand that the mana we have now can cast after combat
/// (cheapest first): whether each can block fliers.
fn castable_blockers(g: &Game, me: usize) -> Vec<bool> {
    let pl = &g.players[me];
    let mut c: Vec<(u32, bool)> = (0..pl.hand.len())
        .filter_map(|h| {
            let card = &pl.cards[pl.hand[h] as usize];
            (card.is(T_CREATURE) && g.can_cast(me, Src::Hand(h), CastOpts::default()))
                .then(|| (card.cost.total(), card.kw & (FLYING | REACH) != 0))
        })
        .collect();
    if c.is_empty() {
        return Vec::new();
    }
    c.sort();
    let mut mana = g.mana_available(me);
    c.into_iter()
        .take_while(|&(cost, _)| {
            let ok = cost <= mana;
            mana = mana.saturating_sub(cost);
            ok
        })
        .map(|x| x.1)
        .collect()
}

/// Attacks for the active player: lethal swings first, then every attack that pays off,
/// keeping enough back to survive the next turn around the table.
pub fn declare_attacks(g: &Game, me: usize) -> Vec<(u32, Def)> {
    declare_attacks_why(g, me, None)
}

/// `declare_attacks`, with the reasons written to `why` (for the game log).
pub fn declare_attacks_why(g: &Game, me: usize, why: Option<&mut Vec<String>>) -> Vec<(u32, Def)> {
    declare_attacks_mid(g, me, why)
}

/// Is permanent `i` all that keeps its controller in the game ("you can't lose the game"
/// while they would have lost)? See `exp::HERALD_SAFE`.
fn lifeline(g: &Game, i: usize) -> bool {
    let x = &g.perms[i];
    let p = x.ctrl as usize;
    let pl = &g.players[p];
    let lost =
        pl.life <= 0 || pl.poison >= 10 || pl.cmd_damage.iter().any(|d| d.iter().any(|&n| n >= 21));
    lost && exp_on(g, p, exp::HERALD_SAFE) && g.perm_rules(x) & R_CANT_LOSE != 0
}

/// `exp::PATIENT`: every attacker we have at the one opponent this swing kills, or leaves
/// low enough for the players acting before that opponent's next turn to finish (half of
/// their creatures' power, `MSH_PATIENT_FINISH`); the one with the most to spare. None
/// when no opponent is that low, or attacking them costs a tax.
fn patient_all_in(g: &Game, me: usize, why: Option<&mut Vec<String>>) -> Option<Vec<(u32, Def)>> {
    let ready: Vec<usize> = (0..g.perms.len())
        .filter(|&i| g.perms[i].ctrl as usize == me && g.can_attack(i))
        .collect();
    if ready.is_empty() {
        return None;
    }
    let n = g.players.len();
    let mut best: Option<(i32, usize, i32, i32)> = None;
    for o in g.opponents(me) {
        if g.attack_tax(o) > 0 {
            continue;
        }
        let mut order: Vec<usize> = ready
            .iter()
            .copied()
            .filter(|&a| g.may_attack_player(a, o))
            .collect();
        if order.is_empty() {
            continue;
        }
        order.sort_by(|&x, &y| g.perms[y].p.cmp(&g.perms[x].p));
        order.sort_by_key(|&a| !evades_all(g, o, a));
        let through = lethal_through(g, o, &order, &blocker_toughness(g, o));
        if through <= 0 {
            continue;
        }
        // The players after us and before `o`, in seat order.
        let mut others = 0.0f32;
        let mut k = (me + 1) % n;
        while k != o && k != me {
            if g.players[k].alive {
                others += g
                    .perms
                    .iter()
                    .filter(|x| x.ctrl as usize == k && x.is_creature() && !x.has(DEFENDER))
                    .map(|x| x.p.max(0) as f32)
                    .sum::<f32>();
            }
            k = (k + 1) % n;
        }
        let others = (others * tuned!("MSH_PATIENT_FINISH", 0.5)) as i32;
        let spare = through + others - g.players[o].life;
        if spare >= 0 && best.is_none_or(|b| spare > b.0) {
            best = Some((spare, o, through, others));
        }
    }
    let (_, o, through, others) = best?;
    if let Some(w) = why {
        w.push(format!(
            "all in on P{} (patient): {} gets through, the next players add about {}, vs life {}",
            o, through, others, g.players[o].life
        ));
    }
    Some(
        ready
            .iter()
            .filter(|&&a| g.may_attack_player(a, o))
            .map(|&a| (g.perms[a].id, Def::Player(o)))
            .collect(),
    )
}

/// The attack plan, less the middle-rounds hold (see `exp::NO_HOLD_MID`).
fn declare_attacks_mid(g: &Game, me: usize, mut why: Option<&mut Vec<String>>) -> Vec<(u32, Def)> {
    let mut out = declare_attacks_inner(g, me, why.as_deref_mut());
    // (Experiment) our "can't lose" creature stays home while it is all that keeps us in.
    out.retain(|(id, _)| g.idx(*id).is_none_or(|i| !lifeline(g, i)));
    let patient = exp_on(g, me, exp::PATIENT);
    if patient {
        if let Some(all) = patient_all_in(g, me, why.as_deref_mut()) {
            return all;
        }
    }
    if exp_on(g, me, exp::NO_HOLD_MID) {
        return out;
    }
    // (from, to, most attackers): `MSH_HOLD_MID=5,10,3`.
    static P: std::sync::OnceLock<(u32, u32, usize)> = std::sync::OnceLock::new();
    let (from, to, most) = *P.get_or_init(|| {
        let v: Vec<u32> = std::env::var("MSH_HOLD_MID")
            .ok()
            .map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect())
            .unwrap_or_default();
        (
            v.first().copied().unwrap_or(5),
            v.get(1).copied().unwrap_or(10),
            v.get(2).copied().unwrap_or(3) as usize,
        )
    });
    // (Experiment) the race decides, not the round.
    let race = exp_on(g, me, exp::RACE_HOLD) || patient;
    if !race && (g.round < from || g.round > to) {
        return out;
    }
    let most = if patient {
        usize::MAX
    } else if race {
        tuned!("MSH_RACE_MOST", 3.0) as usize
    } else {
        most
    };
    // The attackers that tap (vigilance stays to block) and aren't forced.
    let taps = |id: u32| {
        g.idx(id)
            .is_some_and(|i| !g.perms[i].has(VIGILANCE) && !g.must_attack(i))
    };
    let n = out.iter().filter(|(id, _)| taps(*id)).count();
    if n == 0 || n > most {
        return out;
    }
    // An attack that can kill its player goes ahead.
    let kills = g.opponents(me).iter().any(|&o| {
        let dmg: i32 = out
            .iter()
            .filter(|(_, d)| g.def_player(*d) == Some(o))
            .filter_map(|(id, _)| g.idx(*id))
            .map(|i| g.perms[i].p.max(0) as i32)
            .sum();
        dmg >= g.players[o].life
            || (exp_on(g, me, exp::CMDR_LETHAL)
                && out.iter().any(|(id, d)| {
                    g.def_player(*d) == Some(o) && g.idx(*id).is_some_and(|i| cmdr_kills(g, o, i))
                }))
    });
    if kills {
        return out;
    }
    // (Experiment) a lifelink attacker's chip is a swing of twice its power: it goes.
    if !race
        && (exp_on(g, me, exp::LIFELINK_SWING)
            || (!exp_on(g, me, exp::NO_POWERUP_STYLE) && powerup_commander(g, me)))
    {
        let min = tuned!("MSH_LIFELINK_POWER", 3.0) as i32;
        let swing = |id: u32| {
            g.idx(id)
                .is_some_and(|i| g.perms[i].has(LIFELINK) && dmg_of(g, &g.perms[i]) >= min)
        };
        if out.iter().any(|(id, _)| taps(*id) && swing(*id)) {
            return out;
        }
    }
    // An attack nothing can block is free damage (`MSH_HOLD_FREE=0` turns this off).
    static FREE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let free_ok = *FREE.get_or_init(|| std::env::var("MSH_HOLD_FREE").map_or(true, |v| v != "0"));
    let open_k = |id: u32, d: Def, k: u32| {
        let (Some(i), Some(o)) = (g.idx(id), g.def_player(d)) else {
            return false;
        };
        // (`exp::CHUMP_OPEN`: in the race only; as a free attack it lost, -0.08.)
        let chump_open = k == 2
            && exp_on(g, me, exp::CHUMP_OPEN)
            && g.players[o].life > 2 * dmg_of(g, &g.perms[i]).max(0);
        !g.perms.iter().enumerate().any(|(b, x)| {
            x.ctrl as usize == o
                && x.is_creature()
                && !x.tapped
                && g.can_block(b, i)
                && (!chump_open || {
                    let c = clash(g, i, &[b]);
                    c.att_dies || !c.dead.contains(&b)
                })
        })
    };
    let open = |id: u32, d: Def| open_k(id, d, 1);
    if free_ok
        && out
            .iter()
            .filter(|(id, _)| taps(*id))
            .all(|(id, d)| open(*id, *d))
    {
        return out;
    }
    if race {
        // Our side of the race: the extra damage we may take before our next turn with the
        // tapping attackers out, less our lifelink, as a share of our life.
        let sw = swings(g, &g.opponents(me));
        let hand_def = castable_blockers(g, me);
        let stay: Vec<(u32, Def)> = out.iter().copied().filter(|(id, _)| !taps(*id)).collect();
        let (mut gain, mut theirs) = (0.0, 0.0);
        for &(id, d) in out.iter().filter(|(id, _)| taps(*id)) {
            let (Some(i), Some(o)) = (g.idx(id), g.def_player(d)) else {
                continue;
            };
            let dmg = dmg_of(g, &g.perms[i]) as f32;
            if g.perms[i].has(LIFELINK) {
                gain += dmg;
            }
            // Their side: what the attack takes of the defender's life (half if blockable).
            let through = if open_k(id, d, 2) { 1.0 } else { 0.5 };
            theirs += dmg * through / g.players[o].life.max(1) as f32;
        }
        let exposed = crack_back(g, me, &sw, &out, &hand_def)
            - crack_back(g, me, &sw, &stay, &hand_def)
            - gain;
        let ours = exposed / g.players[me].life.max(1) as f32;
        let k = if patient {
            tuned!("MSH_PATIENT_K", 0.1)
        } else {
            tuned!("MSH_RACE_K", 0.2)
        };
        if ours <= k * theirs {
            return out;
        }
        if let Some(wh) = why.as_deref_mut() {
            wh.push(format!(
                "holds back: {} attacker(s) would lose the race (exposes {:.0}% of our life, takes {:.0}% of theirs)",
                n,
                ours * 100.0,
                theirs * 100.0
            ));
        }
        return stay;
    }
    if let Some(wh) = why.as_deref_mut() {
        wh.push(format!(
            "holds back: {} attacker(s) in round {} would only chip",
            n, g.round
        ));
    }
    out.into_iter().filter(|(id, _)| !taps(*id)).collect()
}

fn declare_attacks_inner(
    g: &Game,
    me: usize,
    mut why: Option<&mut Vec<String>>,
) -> Vec<(u32, Def)> {
    let _board = g.ext.sources_memo.scope();
    let name = |i: usize| g.perm_name(&g.perms[i]);
    let mut ready: Vec<usize> = (0..g.perms.len())
        .filter(|&i| g.perms[i].ctrl as usize == me && g.can_attack(i))
        .collect();
    if ready.is_empty() {
        return Vec::new();
    }
    ready.sort_by(|&x, &y| g.perms[y].p.cmp(&g.perms[x].p));
    let mut opps = g.opponents(me);
    let mut out: Vec<(u32, Def)> = Vec::new();
    let mana = g.mana_available(me);
    // Attack tax paid by the lethal swings.
    let mut lethal_spent: u32 = 0;
    // The lethal swings' spares (sent in case of a surprise blocker).
    let mut spares: Vec<u32> = Vec::new();
    // Lethal: the attackers we can best afford to lose whose damage gets through a player's
    // blocks, plus a spare if the kill relies on blockable attackers (everything at the last
    // opponent). The rest attack or stay home as usual.
    'lethal: loop {
        for &o in &opps {
            let blockers = blocker_toughness(g, o);
            let life = g.players[o].life;
            // Evasive attackers first, then the biggest.
            let mut order: Vec<usize> = ready
                .iter()
                .copied()
                .filter(|&a| g.may_attack_player(a, o))
                .collect();
            order.sort_by_key(|&a| !evades_all(g, o, a));
            // Attack tax: only the attackers the mana pays for.
            let ltax = g.attack_tax(o);
            if ltax > 0 {
                let k = (mana.saturating_sub(lethal_spent) / ltax) as usize;
                order = best_k(g, o, &order, k, &blockers);
            }
            if lethal_through(g, o, &order, &blockers) < life {
                // (Experiment) no kill against life: 21 commander damage kills too.
                if exp_on(g, me, exp::CMDR_LETHAL) {
                    if let Some(&c) = order.iter().find(|&&a| cmdr_kills(g, o, a)) {
                        lethal_spent += ltax;
                        if let Some(w) = why.as_deref_mut() {
                            w.push(format!(
                                "lethal on P{}: commander damage reaches 21 -> [{}] attacks P{}",
                                o,
                                name(c),
                                o
                            ));
                        }
                        out.push((g.perms[c].id, Def::Player(o)));
                        ready.retain(|&a| a != c);
                        opps.retain(|&x| x != o);
                        if opps.is_empty() || (ready.is_empty() && spares.is_empty()) {
                            return out;
                        }
                        continue 'lethal;
                    }
                }
                if ltax > 0 && lethal_through(g, o, &ready, &blockers) >= life {
                    if let Some(w) = why.as_deref_mut() {
                        w.push(format!(
                            "no lethal on P{}: the attack tax ({} each) pays for only {} attacker(s)",
                            o,
                            ltax,
                            order.len()
                        ));
                    }
                }
                continue;
            }
            let take = if opps.len() == 1 {
                order.len()
            } else {
                // Kill with what we can best afford to lose: leave out the most valuable
                // attackers (commanders first) while the rest still get enough through.
                let mut by_value = order.clone();
                by_value.sort_by(|&x, &y| {
                    let k =
                        |i: usize| perm_value(g, i) + 4.0 * (g.perms[i].commander > 0) as u8 as f32;
                    k(y).partial_cmp(&k(x)).unwrap()
                });
                let mut set = order.clone();
                for a in by_value {
                    let rest: Vec<usize> = set.iter().copied().filter(|&x| x != a).collect();
                    if !rest.is_empty() && lethal_through(g, o, &rest, &blockers) >= life {
                        set = rest;
                    }
                }
                // A spare only when the kill relies on attackers that can be blocked: the
                // cheapest one left.
                if set.iter().any(|&a| !evades_all(g, o, a)) {
                    if let Some(&s) = order
                        .iter()
                        .filter(|a| !set.contains(a))
                        .min_by(|&&x, &&y| perm_value(g, x).partial_cmp(&perm_value(g, y)).unwrap())
                    {
                        set.push(s);
                        spares.push(g.perms[s].id);
                    }
                }
                // Keep `order`'s order (evasive first, then the biggest).
                order.retain(|a| set.contains(a));
                order.len()
            };
            lethal_spent += ltax * take as u32;
            if let Some(w) = why.as_deref_mut() {
                let names: Vec<String> = order[..take].iter().map(|&a| name(a)).collect();
                w.push(format!(
                    "lethal on P{}: {} damage gets through vs life {} -> [{}] attack P{}",
                    o,
                    lethal_through(g, o, &order[..take], &blockers),
                    life,
                    names.join(", "),
                    o
                ));
            }
            for &a in &order[..take] {
                out.push((g.perms[a].id, Def::Player(o)));
            }
            ready.retain(|a| !order[..take].contains(a));
            opps.retain(|&x| x != o);
            if opps.is_empty() || (ready.is_empty() && spares.is_empty()) {
                return out;
            }
            continue 'lethal;
        }
        break;
    }
    // The lethal swings' attackers never stay home, except a spare (the crack-back may keep
    // it, first of all).
    let lethal_ids: Vec<u32> = out
        .iter()
        .map(|x| x.0)
        .filter(|id| !spares.contains(id))
        .collect();
    // A goaded creature attacks a player other than all its goaders if it can (CR 701.15b).
    let all_opps = g.opponents(me);
    let goad_ok = |a: usize, o: usize| {
        let m = g.perms[a].goad;
        let goader = |p: usize| m & (1 << (p % 8)) != 0;
        g.may_attack_player(a, o)
            && (!goader(o)
                || all_opps
                    .iter()
                    .all(|&p| goader(p) || !g.may_attack_player(a, p)))
    };
    // Group plan: send a group at one opponent, predict their blocks with the blocking AI,
    // drop attackers that would just die, and keep the best opponent's plan.
    let mut best_plan: Option<(f32, usize, Vec<usize>)> = None;
    // (opponent, attacker) pairs the group plan dropped as dying for less.
    let mut dropped: Vec<(usize, usize)> = Vec::new();
    // Attack taxes (Propaganda): only as many attackers as the mana pays for, and the mana
    // isn't free.
    let mana = mana.saturating_sub(lethal_spent);
    let tax_of = |o: usize| g.attack_tax(o);
    // How much we want to hurt each opponent: the usual target weight, plus the alarm when
    // they're about to win.
    let wt = |o: usize| weight(g, me, o) + alarm(g, o);
    let wts: Vec<f32> = opps.iter().map(|&o| wt(o)).collect();
    let w_of = |o: usize| wts[opps.iter().position(|&x| x == o).unwrap_or(0)];
    for &o in &opps {
        let w = w_of(o);
        let mut group: Vec<usize> = ready.iter().copied().filter(|&a| goad_ok(a, o)).collect();
        let tax = tax_of(o);
        if tax > 0 {
            group.truncate((mana / tax) as usize);
        }
        for it in 0..4 {
            if group.is_empty() {
                break;
            }
            let (mut value, bad, blocked) = group_value(g, o, w, &group);
            value -= tax_price(g, me, 0, tax * group.len() as u32);
            // Heads-up, the whole team at once is a candidate too, losses and all: one or two
            // good blockers shouldn't veto every attack.
            if !bad.is_empty()
                && (it == 0 && opps.len() == 1 || exp_on(g, me, exp::WIDE_SWING))
                && value > 0.2
                && best_plan.as_ref().is_none_or(|b| value > b.0)
            {
                if let Some(wh) = why.as_deref_mut() {
                    wh.push(format!(
                        "group vs P{}: the full swing is a candidate (value {:.1})",
                        o, value
                    ));
                }
                best_plan = Some((value, o, group.clone()));
            }
            if bad.is_empty() {
                if let Some(wh) = why.as_deref_mut() {
                    let names: Vec<String> = group.iter().map(|&a| name(a)).collect();
                    wh.push(format!(
                        "group vs P{} (life {}, threat {:.1}, weight {:.2}): [{}] predicted {} block(s), plan value {:.1}{}",
                        o,
                        g.players[o].life,
                        threat_peek(g, o),
                        w,
                        names.join(", "),
                        blocked,
                        value,
                        if value > 0.2 { "" } else { " (not worth it)" }
                    ));
                }
                if value > 0.2 && best_plan.as_ref().is_none_or(|b| value > b.0) {
                    best_plan = Some((value, o, group.clone()));
                }
                break;
            }
            if let Some(wh) = why.as_deref_mut() {
                let names: Vec<String> = bad.iter().map(|&a| name(a)).collect();
                wh.push(format!(
                    "group vs P{}: drops [{}] (would die for less)",
                    o,
                    names.join(", ")
                ));
            }
            dropped.extend(bad.iter().map(|&a| (o, a)));
            group.retain(|a| !bad.contains(a));
        }
    }
    let mut gains: Vec<(f32, usize)> = spares
        .iter()
        .filter_map(|&id| g.idx(id))
        .map(|i| (f32::MIN, i))
        .collect();
    // Attackers sent at each opponent so far (by the group plan and the alone pass).
    let mut sent: Vec<(usize, Vec<usize>, f32)> = Vec::new();
    if let Some((v, o, group)) = &best_plan {
        if let Some(wh) = why.as_deref_mut() {
            wh.push(format!("chosen group plan: P{} (value {:.1})", o, v));
        }
        let each = v / group.len().max(1) as f32;
        for &a in group {
            out.push((g.perms[a].id, Def::Player(*o)));
            gains.push((each, a));
        }
        sent.push((*o, group.clone(), *v));
    }
    // Everyone else: one at a time, at another player or a planeswalker, valued with the
    // same block prediction as the group plan (the attacker joins what's already sent there).
    let mut spent: u32 = best_plan
        .as_ref()
        .map_or(0, |(_, o, group)| tax_of(*o) * group.len() as u32);
    for &a in &ready {
        if out.iter().any(|(id, _)| *id == g.perms[a].id) {
            continue;
        }
        let at = &g.perms[a];
        let choices: Vec<usize> = opps.iter().copied().filter(|&o| goad_ok(a, o)).collect();
        let mut best: Option<(f32, Def)> = None;
        let mut gains_s: Vec<String> = Vec::new();
        for &o in &choices {
            let tax = tax_of(o);
            let (base, mut with) = match sent.iter().find(|s| s.0 == o) {
                Some(s) => (s.2, s.1.clone()),
                None => (0.0, Vec::new()),
            };
            with.push(a);
            let v = if dropped.contains(&(o, a)) && !g.must_attack(a) {
                // The block prediction already said it dies for less there.
                -1.0
            } else {
                group_value(g, o, w_of(o), &with).0 - base - tax_price(g, me, spent, tax)
            };
            if why.is_some() {
                gains_s.push(format!("P{} {:.1}", o, v));
            }
            if (tax == 0 || spent + tax <= mana) && best.is_none_or(|b| v > b.0) {
                best = Some((v, Def::Player(o)));
            }
            // Their planeswalkers.
            for wk in g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == o && x.is(T_PLANESWALKER) && !x.is_creature())
            {
                let wv = 2.0 + wk.loyalty as f32 * 0.6;
                let kill = at.p >= wk.loyalty;
                let v2 = if v >= 0.0 {
                    if kill { wv } else { at.p as f32 * 0.6 }
                } else {
                    -1.0
                };
                if best.is_none_or(|b| v2 > b.0) {
                    best = Some((v2, Def::Walker(wk.id)));
                }
            }
        }
        if let Some(wh) = why.as_deref_mut() {
            let verdict = match best {
                Some((v, d)) if v > 0.2 || g.must_attack(a) => format!(
                    "attacks {}{}",
                    match d {
                        Def::Player(o) => format!("P{}", o),
                        Def::Walker(id) => g.id_desc(id),
                    },
                    if v > 0.2 { "" } else { " (must attack)" }
                ),
                _ => "stays home".into(),
            };
            wh.push(format!(
                "alone: {} gains [{}] -> {}",
                name(a),
                gains_s.join(", "),
                verdict
            ));
        }
        if let Some((v, d)) = best {
            if v > 0.2 || g.must_attack(a) {
                if let Def::Player(o) = d {
                    spent += tax_of(o);
                    match sent.iter_mut().find(|s| s.0 == o) {
                        Some(s) => {
                            s.1.push(a);
                            s.2 += v;
                        }
                        None => sent.push((o, vec![a], v)),
                    }
                }
                out.push((at.id, d));
                gains.push((v, a));
            }
        }
    }
    // Crack-back safety: what could hit us before our next turn.
    let my_life = g.players[me].life;
    let sw = swings(g, &opps);
    // Keep creatures home (least useful attackers first) until the crack-back leaves us
    // above a quarter of our life (at least 5), counting what our lifelinkers gain. When even
    // keeping everyone home can't do that, keep home just what stops a lethal swing; when
    // nothing can, keep no one home. Then the attackers left are checked again (the
    // blockers the others drew are free now).
    let committed: Vec<(u32, Def)> = out
        .iter()
        .copied()
        .filter(|(id, _)| lethal_ids.contains(id) || g.idx(*id).is_some_and(|i| g.must_attack(i)))
        .collect();
    // Our lifelink attackers' gains: in full when nothing of theirs can block it.
    let lifelink = |out: &[(u32, Def)]| -> f32 {
        out.iter()
            .filter_map(|(id, d)| g.idx(*id).map(|i| (i, *d)))
            .filter(|(i, _)| g.perms[*i].has(LIFELINK))
            .map(|(i, d)| {
                let o = g.def_player(d).unwrap_or(me);
                let open = !g.perms.iter().enumerate().any(|(b, x)| {
                    x.ctrl as usize == o && x.is_creature() && !x.tapped && g.can_block(b, i)
                });
                dmg_of(g, &g.perms[i]) as f32 * if open { 1.0 } else { 0.3 }
            })
            .sum()
    };
    // Creatures we can cast after combat will block too.
    let hand_def = castable_blockers(g, me);
    // (Experiment) life above the starting total is spare: the margin stops growing.
    let mut floor = 5f32.max(my_life as f32 * 0.25);
    let worst =
        my_life as f32 + lifelink(&committed) - crack_back(g, me, &sw, &committed, &hand_def);
    if worst < floor {
        floor = 1.0;
    }
    if worst < 1.0 {
        // Even keeping everyone home can't stop the expected crack-back: holding back only
        // slows our race.
        floor = f32::MIN;
        if let Some(wh) = why.as_deref_mut() {
            wh.push(format!(
                "no holding back: crack-back {:.1} beats life {} anyway",
                crack_back(g, me, &sw, &committed, &hand_def),
                my_life
            ));
        }
    }
    gains.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let mut k = 0;
    let before_trim = out.len();
    while k < gains.len() {
        let incoming = crack_back(g, me, &sw, &out, &hand_def) - lifelink(&out);
        if my_life as f32 - incoming >= floor {
            break;
        }
        let a = gains[k].1;
        let id = g.perms[a].id;
        if !g.must_attack(a) && !lethal_ids.contains(&id) {
            if let Some(wh) = why.as_deref_mut() {
                wh.push(format!(
                    "keeps {} home: crack-back {:.1} vs life {}",
                    name(a),
                    incoming,
                    my_life
                ));
            }
            out.retain(|(x, _)| *x != id);
        }
        k += 1;
    }
    if out.len() < before_trim {
        // Some attackers stayed home, so the blockers they would have drawn are free again:
        // check the rest of each group against the new block prediction.
        loop {
            let mut changed = false;
            for &o in &opps {
                let group: Vec<usize> = out
                    .iter()
                    .filter(|(id, d)| {
                        *d == Def::Player(o) && !lethal_ids.contains(id) && !spares.contains(id)
                    })
                    .filter_map(|(id, _)| g.idx(*id))
                    .collect();
                if group.is_empty() {
                    continue;
                }
                let (_, bad, _) = group_value(g, o, w_of(o), &group);
                for a in bad {
                    let id = g.perms[a].id;
                    if let Some(wh) = why.as_deref_mut() {
                        wh.push(format!(
                            "re-check: {} would now die for less, stays home too",
                            name(a)
                        ));
                    }
                    out.retain(|(x, _)| *x != id);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }
    out
}

/// ---- Priority windows (design 4.3, S5). The engine gives the bots priority in every step
/// that has it and with every triggered ability on the stack (`Game::bot_priority`), but
/// only for a seat with one of these rules on, so with `exp::WINDOW_RULES` empty nothing
/// is asked and no game changes. A window rule gets an `exp` bit like every other rule, is
/// added to `exp::WINDOW_RULES`, and acts in `respond`.
///
/// Some window rule could act for seat `p` (one constant test while there are none).
#[inline]
pub(crate) fn window_rules_any() -> bool {
    #[cfg(test)]
    if TEST_RESPONDER.with(|r| r.get().is_some()) {
        return true;
    }
    exp::WINDOW_RULES != 0
}

/// One of the window rules is on for seat `p`.
pub(crate) fn window_rules_on(g: &Game, p: usize) -> bool {
    #[cfg(test)]
    if TEST_RESPONDER.with(|r| r.get().is_some()) {
        return true;
    }
    exp::WINDOW_RULES != 0 && exp_on(g, p, exp::WINDOW_RULES)
}

/// Seat `p` has priority in window `w` (the step is `g.ext.step`; on the stack, the ability
/// about to resolve is `g.stack.last()`): take at most one action (cast, activate) and
/// return true, or pass with false. The player could act (`Game::may_respond`). The
/// engine performs state-based actions and puts triggers on the stack afterwards.
pub(crate) fn respond(g: &mut Game, p: usize, w: super::priority::Window) -> bool {
    #[cfg(test)]
    if let Some(f) = TEST_RESPONDER.with(|r| r.get()) {
        return f(g, p, w);
    }
    if w == super::priority::Window::Step {
        // An empty stack: whatever was weighed for objects now gone is spent.
        g.ext.protect_offered.retain(|e| e.0 as usize != p);
    } else if exp_on(g, p, exp::STACK_PROTECT) && stack_protect(g, p) {
        return true;
    } else if exp_on(g, p, exp::STACK_REMOVAL_RESPONSE) && stack_removal_response(g, p) {
        return true;
    }
    false
}

/// `exp::STACK_PROTECT`: the object on top of the stack is an opponent's and has announced
/// a harmful target that is our permanent; weigh protection for it now (`protect_from`).
/// Each target weighed is recorded so its resolution doesn't ask again.
fn stack_protect(g: &mut Game, p: usize) -> bool {
    let Some(top) = g.stack.last() else {
        return false;
    };
    if top.ctrl as usize == p {
        return false;
    }
    let (ab, ann) = match &top.kind {
        StackKind::Spell(s) => {
            let card = &g.players[s.list].cards[s.idx as usize];
            match (super::compile::announced_face_as(card, s.back, s.cast_as()), s.targets.as_ref()) {
                (Some(ab), Some(a)) => (ab, a),
                _ => return false,
            }
        }
        StackKind::Ability(pend) => {
            let Some(ab) = g.pending_ability(pend) else {
                return false;
            };
            match g.ext.ability_targets.iter().find(|e| e.0 == top.id) {
                Some((_, a)) => (ab, a),
                None => return false,
            }
        }
    };
    let Some(slots) = super::compile::announced_slots(ab, ann) else {
        return false;
    };
    let mine: Vec<u32> = slots
        .iter()
        .zip(ann.slots.iter())
        .filter(|(sl, _)| sl.harmful)
        .flat_map(|(_, ids)| ids.iter().copied())
        .filter(|&id| g.idx(id).is_some_and(|i| g.perms[i].ctrl as usize == p))
        .collect();
    // (A modal spell's text is that of the modes chosen.)
    let text = match &ann.modes {
        Some(modes) => modes.iter().map(|&(m, _)| ab.mode_text(m).0).collect::<Vec<_>>().join(" "),
        None => ab.text.to_string(),
    };
    for id in mine {
        if g.ext.protect_offered.contains(&(p as u8, id)) {
            continue;
        }
        g.ext.protect_offered.push((p as u8, id));
        if protect_from(g, p, id, "", &text) {
            return true;
        }
    }
    false
}

/// The opponent's object on top of the stack, its ability and its announced targets
/// (`None` if it is `p`'s own, or announced nothing), as (controller, harmful, target ids)
/// per slot.
fn top_slots(g: &Game, p: usize) -> Option<(usize, Vec<(bool, Vec<u32>)>)> {
    let top = g.stack.last()?;
    if top.ctrl as usize == p {
        return None;
    }
    let (ab, ann) = match &top.kind {
        StackKind::Spell(s) => {
            let card = &g.players[s.list].cards[s.idx as usize];
            (super::compile::announced_face_as(card, s.back, s.cast_as())?, s.targets.as_ref()?)
        }
        StackKind::Ability(pend) => (
            g.pending_ability(pend)?,
            &g.ext.ability_targets.iter().find(|e| e.0 == top.id)?.1,
        ),
    };
    let slots = super::compile::announced_slots(ab, ann)?;
    Some((
        top.ctrl as usize,
        slots
            .iter()
            .zip(ann.slots.iter())
            .map(|(sl, ids)| (sl.harmful, ids.clone()))
            .collect(),
    ))
}

/// `exp::STACK_REMOVAL_RESPONSE`: kill the opponent's creature their spell or ability on
/// the stack is about to help.
fn stack_removal_response(g: &mut Game, p: usize) -> bool {
    let Some((ctrl, slots)) = top_slots(g, p) else {
        return false;
    };
    let cards = removal_in_hand(g, p);
    if cards.is_empty() {
        return false;
    }
    for id in slots.iter().filter(|s| !s.0).flat_map(|s| s.1.iter().copied()) {
        let Some(i) = g.idx(id) else { continue };
        if g.perms[i].ctrl as usize != ctrl || !g.perms[i].is_creature() || !worth_removing(g, p, i) {
            continue;
        }
        let pl = &g.players[p];
        if let Some(&h) = cards
            .iter()
            .find(|&&h| removal_kills(g, p, &pl.cards[pl.hand[h] as usize], i))
        {
            return cast_instant(g, p, h, Some(id), "removal in response to its help");
        }
    }
    false
}

/// `exp::STACK_PROTECT`: `p` already weighed protecting `id` against the removal now
/// resolving, while it was on the stack (the entry is used up).
pub(crate) fn protect_was_offered(g: &mut Game, p: usize, id: u32) -> bool {
    if !exp_on(g, p, exp::STACK_PROTECT) {
        return false;
    }
    match g.ext.protect_offered.iter().position(|&e| e == (p as u8, id)) {
        Some(k) => {
            g.ext.protect_offered.swap_remove(k);
            true
        }
        None => false,
    }
}

#[cfg(test)]
thread_local! {
    /// Tests: stands in for the window rules on this thread (every seat asked).
    pub static TEST_RESPONDER: std::cell::Cell<Option<fn(&mut Game, usize, super::priority::Window) -> bool>> =
        const { std::cell::Cell::new(None) };
}

/// After blocks: pump or protect a creature to win a fight, or push lethal damage.
pub fn combat_tricks(g: &mut Game, p: usize, attacks: &[Attack]) {
    // "Until end of turn, whenever ~ deals combat damage to a player, draw two cards" (Lyra,
    // Tolarian Archangel): activated once she is attacking a player unblocked.
    for at in attacks {
        if !at.blockers.is_empty() || g.def_player(at.def).is_none() {
            continue;
        }
        let Some(i) = g
            .idx(at.attacker)
            .filter(|&i| g.perms[i].ctrl as usize == p)
        else {
            continue;
        };
        let k = g.abilities_of(&g.perms[i]).iter().position(|a| {
            matches!(a.trig, Trig::Activated { .. })
                && has!(
                    a.text,
                    ": until end of turn, whenever ~ deals combat damage to a player, "
                )
        });
        if let Some(k) = k {
            g.activate(p, at.attacker, k);
        }
    }
    combat_removal(g, p, attacks);
    if g.sneak_window(p) {
        sneak_casts(g, p);
    }
    let pl = &g.players[p];
    let tricks: Vec<usize> = (0..pl.hand.len())
        .filter(|&h| {
            is_trick(&pl.cards[pl.hand[h] as usize])
                && g.can_cast(p, Src::Hand(h), CastOpts::default())
        })
        .collect();
    for h in tricks {
        if try_trick(g, p, h, attacks) {
            return;
        }
    }
}

/// Casts the trick in hand slot `h` if it wins a fight or pushes lethal damage.
fn try_trick(g: &mut Game, p: usize, h: usize, attacks: &[Attack]) -> bool {
    let c = &g.players[p].cards[g.players[p].hand[h] as usize];
    let (dp, dt, kw) = effects_of(c, false).fold((0i16, 0i16, 0u32), |acc, e| match e {
        Effect::Pump {
            power,
            toughness,
            until_eot: true,
            ..
        } => (acc.0 + *power as i16, acc.1 + *toughness as i16, acc.2),
        Effect::Grant {
            keywords,
            until_eot: true,
            ..
        } => (acc.0, acc.1, acc.2 | keyword_bits(keywords)),
        _ => acc,
    });
    for at in attacks {
        let Some(a) = g.idx(at.attacker) else {
            continue;
        };
        let blockers: Vec<usize> = at.blockers.iter().filter_map(|b| g.idx(*b)).collect();
        let a_mine = g.perms[a].ctrl as usize == p;
        for &b in &blockers {
            let (mine, theirs) = if a_mine {
                (a, b)
            } else if g.perms[b].ctrl as usize == p {
                (b, a)
            } else {
                continue;
            };
            let before = if a_mine {
                fight(&g.perms[mine], &g.perms[theirs])
            } else {
                let (x, y) = fight(&g.perms[theirs], &g.perms[mine]);
                (y, x)
            };
            let mut boosted = g.perms[mine].clone();
            boosted.p += dp;
            boosted.t += dt;
            boosted.eff_kw |= kw;
            let after = if a_mine {
                fight(&boosted, &g.perms[theirs])
            } else {
                let (x, y) = fight(&g.perms[theirs], &boosted);
                (y, x)
            };
            // (my creature dies, theirs dies)
            let better = (before.0 && !after.0) || (!before.1 && after.1);
            if better && perm_value(g, theirs) + perm_value(g, mine) >= 3.0 {
                let id = g.perms[mine].id;
                cast_instant(g, p, h, Some(id), "combat trick: wins the fight");
                return true;
            }
        }
        // Unblocked: pump for lethal.
        if a_mine && blockers.is_empty() && dp > 0 {
            if let Some(d) = g.def_player(at.def) {
                let total: i32 = attacks
                    .iter()
                    .filter(|x| x.blockers.is_empty() && g.def_player(x.def) == Some(d))
                    .filter_map(|x| g.idx(x.attacker))
                    .map(|i| dmg_of(g, &g.perms[i]))
                    .sum();
                if total < g.players[d].life && total + dp as i32 >= g.players[d].life {
                    let id = g.perms[a].id;
                    cast_instant(g, p, h, Some(id), "combat trick: pump for lethal");
                    return true;
                }
            }
        }
    }
    false
}

/// Between the first-strike and the regular combat damage step (CR 510.3, 510.4): a pump
/// or protection trick that changes what the regular step does - saves a creature of ours,
/// kills theirs, or makes an unblocked hit lethal. Only creatures that didn't deal
/// first-strike damage, or that have double strike, deal damage now (CR 702.7c, 702.4d),
/// and the damage already marked counts. (Instant-speed removal isn't cast here.)
pub fn second_strike_tricks(g: &mut Game, p: usize, attacks: &[Attack]) {
    let Some(struck) = g.ext.first_struck.clone() else {
        return;
    };
    if !exp_on(g, p, exp::SECOND_STRIKE_TRICK) {
        return;
    }
    let pl = &g.players[p];
    let tricks: Vec<usize> = (0..pl.hand.len())
        .filter(|&h| {
            is_trick(&pl.cards[pl.hand[h] as usize])
                && g.can_cast(p, Src::Hand(h), CastOpts::default())
        })
        .collect();
    for h in tricks {
        if try_second_strike_trick(g, p, h, attacks, &struck) {
            return;
        }
    }
}

fn try_second_strike_trick(
    g: &mut Game,
    p: usize,
    h: usize,
    attacks: &[Attack],
    struck: &[u32],
) -> bool {
    let c = &g.players[p].cards[g.players[p].hand[h] as usize];
    let (dp, dt, kw) = effects_of(c, false).fold((0i16, 0i16, 0u32), |acc, e| match e {
        Effect::Pump {
            power,
            toughness,
            until_eot: true,
            ..
        } => (acc.0 + *power as i16, acc.1 + *toughness as i16, acc.2),
        Effect::Grant {
            keywords,
            until_eot: true,
            ..
        } => (acc.0, acc.1, acc.2 | keyword_bits(keywords)),
        _ => acc,
    });
    // Does `x` deal damage in the regular step? Double strike gained now counts (CR
    // 702.4d); first strike gained now changes nothing.
    let strikes = |x: &Perm| !struck.contains(&x.id) || x.has(DOUBLE_STRIKE);
    // Would `t` die to `n` damage from sources of which one has deathtouch (`touch`)?
    let dies = |t: &Perm, n: i32, touch: bool| {
        n > 0 && !t.has(INDESTRUCTIBLE | NO_DAMAGE) && (touch || n >= (t.t - t.damage) as i32)
    };
    // The damage `xs` deal now, and whether any of it is deathtouch damage.
    let hit = |g: &Game, xs: &[&Perm]| {
        xs.iter()
            .filter(|x| strikes(x))
            .map(|x| (g.combat_power(x).max(0) as i32, x.has(DEATHTOUCH)))
            .filter(|x| x.0 > 0)
            .fold((0, false), |(s, d), (n, t)| (s + n, d || t))
    };
    for at in attacks {
        let Some(a) = g.idx(at.attacker) else {
            continue;
        };
        if !g.perms[a].attacking {
            continue;
        }
        let blockers: Vec<usize> = at
            .blockers
            .iter()
            .filter_map(|b| g.idx(*b))
            .filter(|&b| g.perms[b].blocking)
            .collect();
        let a_mine = g.perms[a].ctrl as usize == p;
        let mine: Vec<usize> = if a_mine {
            vec![a]
        } else {
            blockers
                .iter()
                .copied()
                .filter(|&b| g.perms[b].ctrl as usize == p)
                .collect()
        };
        for &m in &mine {
            let mut boosted = g.perms[m].clone();
            boosted.p += dp;
            boosted.t += dt;
            boosted.eff_kw |= kw;
            // What hits my creature (an attacker facing several blockers may split its
            // damage; assume it all lands here), and the one creature mine would kill.
            let foes: Vec<&Perm> = if a_mine {
                blockers.iter().map(|&b| &g.perms[b]).collect()
            } else {
                vec![&g.perms[a]]
            };
            let (n, touch) = hit(g, &foes);
            let saved = dies(&g.perms[m], n, touch) && !dies(&boosted, n, touch);
            let duel = (blockers.len() == 1).then(|| if a_mine { blockers[0] } else { a });
            let kills = duel.is_some_and(|f| {
                let foe = &g.perms[f];
                let (n0, t0) = hit(g, &[&g.perms[m]]);
                let (n1, t1) = hit(g, &[&boosted]);
                !dies(foe, n0, t0) && dies(foe, n1, t1)
            });
            let worth = perm_value(g, m) + duel.map_or(0.0, |f| perm_value(g, f));
            if (saved || kills) && worth >= 3.0 {
                let id = g.perms[m].id;
                cast_instant(g, p, h, Some(id), "combat trick: wins the regular damage step");
                return true;
            }
        }
        // Unblocked: pump for lethal with what still deals damage.
        if a_mine && !at.blocked && dp > 0 && strikes(&g.perms[a]) {
            if let Some(d) = g.def_player(at.def) {
                let total: i32 = attacks
                    .iter()
                    .filter(|x| !x.blocked && g.def_player(x.def) == Some(d))
                    .filter_map(|x| g.idx(x.attacker))
                    .filter(|&i| g.perms[i].attacking && strikes(&g.perms[i]))
                    .map(|i| g.combat_power(&g.perms[i]).max(0) as i32)
                    .sum();
                if total < g.players[d].life && total + dp as i32 >= g.players[d].life {
                    let id = g.perms[a].id;
                    cast_instant(g, p, h, Some(id), "combat trick: pump for lethal");
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
#[path = "ai_exp_tests.rs"]
mod exp_tests;

#[cfg(test)]
#[path = "ai_valuation_scan.rs"]
mod valuation_scan;
