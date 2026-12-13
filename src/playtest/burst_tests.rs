//! Burst turns: the combat multipliers Brom's real opponents spike with (13 Dec 2026). Will's
//! Desert Were-Worm (an extra combat once the team swings for 12) and Dáin Ironfoot (equipped
//! attackers gain double strike), Drake's toughness doubling and trample (World War Hulk III,
//! Overrun). Each test plays the printed text through the real engine and checks the numbers
//! the Comprehensive Rules give. Real cards from `data/cards.json`.

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;

fn will_deck(db: &crate::db::CardDb) -> Prepared {
    prep_db(
        db,
        &[
            "Mountain",
            "Desert Were-Worm",
            "Dáin Ironfoot",
            "Smaug, Wicked Worm",
            "Overrun",
            "World War Hulk",
            "Forest",
        ],
    )
}

/// The whole Will burst turn, through the bots' own attack: Smaug, Dáin (Axe on a creature)
/// and the Were-Worm with five Mountains (10/5). The first swing has 12+ power, so the
/// attackers untap and a second combat follows (CR 505.1a: no main phase between, the card
/// grants none); Dáin's attack trigger gives every equipped attacker double strike in each
/// combat (CR 702.4b: it deals first-strike and regular damage).
#[test]
fn will_burst_turn_swings_twice_with_double_strike() {
    let db = db();
    let d = will_deck(&db);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[1].life = 200;
    lands(&mut g, 0, 5, 'R');
    let smaug = put(&mut g, 0, 3);
    let dain = put(&mut g, 0, 2);
    let worm = put(&mut g, 0, 1);
    g.recalc();
    assert_eq!(perm(&g, worm).p, 10, "+2/+0 for each of five Mountains");
    let axe_on = g
        .perms
        .iter()
        .find(|x| x.attached.is_some() && x.ctrl == 0)
        .and_then(|x| x.attached)
        .expect("Dáin's Axe is attached");
    assert!(axe_on == smaug || axe_on == dain || axe_on == worm);
    let power = |g: &Game, id: u32| perm(g, id).p;
    let mut per_combat = 0;
    for id in [smaug, dain, worm] {
        // The Axe's +1/+0 is already in the power; the equipped one hits twice.
        let p = power(&g, id) as i32;
        per_combat += if id == axe_on { 2 * p } else { p };
    }
    g.main_turn(0, false);
    assert_eq!(
        200 - g.players[1].life,
        2 * per_combat,
        "two combats, the equipped attacker double striking in both"
    );
    assert_eq!(g.players[0].extra_combats, 0, "the extra combat was used");
}

/// Under 12 power the Were-Worm gives nothing: one combat, no untap.
#[test]
fn were_worm_needs_twelve_power() {
    let db = db();
    let d = will_deck(&db);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[1].life = 200;
    lands(&mut g, 0, 2, 'R');
    let worm = put(&mut g, 0, 1); // 4/5
    let smaug = put(&mut g, 0, 3); // 5/5
    g.recalc();
    let total = (perm(&g, worm).p + perm(&g, smaug).p) as i32;
    assert!(total < 12);
    g.main_turn(0, false);
    assert_eq!(200 - g.players[1].life, total, "one combat only");
}

/// World War Hulk III: "double its power and toughness and it gains trample": doubling is
/// +X/+X where X is the power (toughness) as it resolves (CR 701.10d), applied in layer 7c
/// in timestamp order, so a later +1/+1 still adds on top; trample is layer 6.
#[test]
fn world_war_hulk_doubles_and_grants_trample() {
    let db = db();
    let d = will_deck(&db);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'G');
    let worm = put(&mut g, 0, 1); // 0/5 (no Mountains)
    let i = g.idx(worm).unwrap();
    g.add_counters(i, 2); // 2/7
    g.recalc();
    assert_eq!((perm(&g, worm).p, perm(&g, worm).t), (2, 7));
    let saga = put(&mut g, 0, 5);
    for _ in 0..2 {
        if let Some(i) = g.idx(saga) {
            g.add_other_counters(i, 1);
            g.run_pending();
            g.sba();
        }
    }
    g.recalc();
    // Chapter II put three counters on our only creature (5/10); chapter III doubled it.
    let x = perm(&g, worm);
    assert_eq!((x.p, x.t), (10, 20), "5/10 doubled");
    assert!(x.has(TRAMPLE), "and it gains trample");
    assert!(g.idx(saga).is_none(), "sacrificed after III");
}

/// Overrun: +3/+3 and trample for the whole team until end of turn.
#[test]
fn overrun_pumps_and_tramples_the_team() {
    let db = db();
    let d = will_deck(&db);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'G');
    let a = put(&mut g, 0, 1); // 0/5
    let b = token(&mut g, 0, 2);
    g.players[0].hand.push(4);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.recalc();
    assert_eq!((perm(&g, a).p, perm(&g, a).t), (3, 8));
    assert_eq!((perm(&g, b).p, perm(&g, b).t), (5, 5));
    assert!(perm(&g, a).has(TRAMPLE) && perm(&g, b).has(TRAMPLE));
}

/// Double strike and trample together (CR 702.19c/e, 510.1c): a 6/6 double striker with
/// trample blocked by a 2/2 assigns 2 to it and 4 to the player first, then, the blocker
/// dead, all 6 to the player in the regular step: 10 damage.
#[test]
fn double_strike_trample_over_a_chump() {
    let db = db();
    let d = will_deck(&db);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[1].life = 100;
    let big = token(&mut g, 0, 6);
    let chump = token(&mut g, 1, 2);
    let i = g.idx(big).unwrap();
    g.perms[i].temp_kw |= DOUBLE_STRIKE | TRAMPLE;
    g.recalc();
    let at = vec![Attack {
        attacker: big,
        def: Def::Player(1),
        blockers: vec![chump],
        blocked: true,
    }];
    g.damage_steps(0, &[1], &at);
    g.sba();
    assert!(g.idx(chump).is_none(), "the blocker died in the first step");
    assert_eq!(g.players[1].life, 90, "4 + 6 trampled over");
}
