//! Regression tests from the Forge cross-reference audit: casting costs, free casts, cleanup, extra main phases, mana pools, summoning-sick lands.

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

fn noncreature_tax() -> Card {
    card(
        "Taxer",
        "{3}{W}",
        "Creature — Human Soldier",
        "Noncreature spells your opponents cast cost {1} more to cast.",
        Some(("3", "2")),
    )
}

/// CR 601.2f: increases are added before reductions are taken off (finding 1.4): an
/// opponent's "{1} more" and your "{1} less" on a {W} instant cost {W}, not {1}{W}.
#[test]
fn cost_increases_before_reductions() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        noncreature_tax(),
        card(
            "Sprite",
            "{1}{U}",
            "Creature — Faerie",
            "Instant and sorcery spells you cast cost {1} less to cast.",
            Some(("1", "1")),
        ),
        card(
            "Swords",
            "{W}",
            "Instant",
            "Exile target creature. Its controller gains life equal to its power.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 1);
    put(&mut g, 0, 2);
    g.players[0].hand.push(3);
    let m = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!((m.total(), m.generic, m.pips[0]), (1, 0, 1), "{:?}", m);
}

/// Convoke pays the final cost, the tax included (finding 1.4).
#[test]
fn convoke_pays_the_tax() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        noncreature_tax(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Gather",
            "{2}",
            "Sorcery",
            "Convoke\nYou gain 3 life.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 1);
    for _ in 0..3 {
        put(&mut g, 0, 2);
    }
    g.players[0].hand.push(3);
    let opts = CastOpts {
        convoke: true,
        ..Default::default()
    };
    let full = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(full.total(), 3);
    assert_eq!(g.cast_cost(0, Src::Hand(0), opts).unwrap().total(), 0);
    assert!(g.cast(0, Src::Hand(0), opts));
    assert_eq!(g.players[0].life, 33);
    assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 3);
}

/// Kicker is added before reductions (finding 1.4): {R} kicked for {2} with "{2} less"
/// costs {R}, not {2}{R}.
#[test]
fn kicker_then_reduction() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Sprite",
            "{1}{U}",
            "Creature — Faerie",
            "Instant and sorcery spells you cast cost {2} less to cast.",
            Some(("1", "1")),
        ),
        card(
            "Zap",
            "{R}",
            "Instant",
            "Kicker {2}\nZap deals 2 damage to any target. If this spell was kicked, it deals 4 damage instead.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    g.players[0].hand.push(2);
    let kicked = CastOpts {
        kicker: true,
        ..Default::default()
    };
    assert_eq!(g.cast_cost(0, Src::Hand(0), kicked).unwrap().total(), 1);
    let plain = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(plain.total(), 1);
}

fn free() -> CastOpts {
    CastOpts {
        free: true,
        ..Default::default()
    }
}

/// "Without paying its mana cost" (finding 1.5): X is 0 (CR 107.3b), taxes are still paid
/// (CR 118.9d), the commander tax too, and additional costs (CR 118.9).
#[test]
fn free_casts_pay_x_zero_taxes_and_extras() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        noncreature_tax(),
        card(
            "Blast",
            "{X}{R}",
            "Sorcery",
            "Blast deals X damage to any target.",
            None,
        ),
        card(
            "Offering",
            "{B}",
            "Sorcery",
            "As an additional cost to cast this spell, sacrifice a creature.\nDraw two cards.",
            None,
        ),
        card(
            "Boss",
            "{1}{R}",
            "Legendary Creature — Villain",
            "Haste",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'R');
    g.players[0].hand = vec![2, 3];
    // X is 0.
    let (m, x, _) = g.cast_plan(0, Src::Hand(0), free()).unwrap();
    assert_eq!((m.total(), x), (0, Some(0)));
    // No creature to sacrifice: it can't be cast, free or not.
    assert!(g.cast_plan(0, Src::Hand(1), free()).is_none());
    // An opponent's tax is still paid.
    put(&mut g, 1, 1);
    assert_eq!(g.cast_cost(0, Src::Hand(0), free()).unwrap().total(), 1);
    // The commander tax too.
    g.players[0].command = vec![(4, 1)];
    g.players[0].casts[1] = 1;
    let cmd = g.cast_cost(0, Src::Command(0), free()).unwrap();
    assert_eq!(cmd.total(), 2);
    // With nothing to pay the tax with, it can't be cast.
    for x in g.perms.iter_mut().filter(|x| x.ctrl == 0) {
        x.tapped = true;
    }
    assert!(!g.can_cast(0, Src::Hand(0), free()));
}

/// The bots don't pick an X spell to cast free: its X would be 0 (finding 1.5).
#[test]
fn free_spell_choice_skips_x_spells() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Blast",
            "{X}{R}",
            "Sorcery",
            "Blast deals X damage to any target.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1];
    assert_eq!(ai::free_spell_choice(&g, 0, 4), None);
}

/// A land creature that came under your control this turn can't tap for mana without haste
/// (CR 302.6, finding 3.1); a land animated after being controlled since the turn began
/// can.
#[test]
fn summoning_sick_land_creature_makes_no_mana() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Arbor",
            "",
            "Land Creature — Forest Dryad",
            "({T}: Add {G}.)",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let i = g.enter_card(0, 1, 0, false).unwrap();
    g.run_pending();
    assert!(g.perms[i].sick && g.perms[i].is_creature());
    assert_eq!(g.mana_available(0), 0);
    g.perms[i].sick = false;
    assert_eq!(g.mana_available(0), 1);
    // A Forest controlled since the turn began, animated now: still taps for mana.
    let f = put(&mut g, 0, 0);
    let j = g.idx(f).unwrap();
    g.perms[j].animated = true;
    assert_eq!(g.mana_available(0), 2);
}

/// Something triggering during cleanup brings another cleanup step (CR 514.3a, finding
/// 3.2): a pump from a discard trigger ends with the turn.
#[test]
fn second_cleanup_after_a_trigger() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Madcap",
            "{1}{G}",
            "Creature — Beast",
            "Whenever you discard a card, target creature you control gets +2/+2 until end of turn.",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let id = put(&mut g, 0, 1);
    g.players[0].hand = vec![0; 8];
    g.cleanup(0);
    assert_eq!(g.players[0].hand.len(), 7);
    let x = perm(&g, id);
    assert_eq!((x.temp_p, x.p), (0, 2));
}

fn extra_combat_deck() -> Prepared {
    prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Spy",
            "{1}{R}",
            "Creature — Human Rogue",
            "Vigilance\nWhenever this creature deals combat damage to a player, draw a card.",
            Some(("1", "1")),
        ),
        card(
            "Raider",
            "{R}",
            "Creature — Goblin",
            "Haste",
            Some(("3", "1")),
        ),
        card(
            "Assault",
            "{2}{R}{R}",
            "Sorcery",
            "Untap all creatures that attacked this turn. After this main phase, there is an additional combat phase followed by an additional main phase.",
            None,
        ),
    ])
}

/// "An additional combat phase followed by an additional main phase" (finding 2.4): the
/// card drawn in the first combat is cast in the main phase between the combats and
/// attacks in the second.
#[test]
fn additional_main_phase_between_combats() {
    let d = extra_combat_deck();
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'R');
    put(&mut g, 0, 1);
    g.players[0].library.push(2);
    g.players[0].extra_combats = 1;
    g.players[0].extra_mains = 1;
    g.main_turn(0, false);
    // Spy twice (1 + 1) and the hasty Raider in the second combat (3).
    assert_eq!(g.players[1].life, 25);
    assert_eq!(
        (g.players[0].extra_combats, g.players[0].extra_mains),
        (0, 0)
    );
}

/// The card grants the main phase; an extra combat without one ("after this phase, there
/// is an additional combat phase") doesn't.
#[test]
fn extra_combat_grants_main_only_when_it_says_so() {
    let d = extra_combat_deck();
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'R');
    g.players[0].hand.push(3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        (g.players[0].extra_combats, g.players[0].extra_mains),
        (1, 1)
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'R');
    put(&mut g, 0, 1);
    g.players[0].library.push(2);
    g.players[0].extra_combats = 1;
    g.main_turn(0, false);
    // Spy twice; the Raider comes in the second main phase.
    assert_eq!(g.players[1].life, 28);
}

/// Every player's mana pool empties between steps and phases (CR 500.4, finding 3.13):
/// mana a bot floated on another player's turn is gone after that step.
#[test]
fn mana_pools_empty_between_steps() {
    let d = extra_combat_deck();
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[1].pool = 3;
    g.players[0].pool = 2;
    g.take_turn(0, false);
    assert_eq!((g.players[0].pool, g.players[1].pool), (0, 0));
    // Floated during the first main phase: gone by combat.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[1].pool = 3;
    g.main_turn(0, false);
    assert_eq!(g.players[1].pool, 0);
}
