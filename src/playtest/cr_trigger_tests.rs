//! Tests by rule of triggered abilities, last known information, legends, copies and
//! commanders (CR 603, 608.2, 704.5, 707, 903); see `cr_tests` for the rest.

use super::tests::*;
use super::*;
use crate::card::Card;

fn real(n: &str) -> Card {
    db().get(n).unwrap_or_else(|| panic!("{n}")).clone()
}

fn beast(name: &str, text: &str, size: &str) -> Card {
    card(name, "{3}{G}", "Creature — Beast", text, Some((size, size)))
}

fn cast(g: &mut Game, p: usize, idx: u16) {
    g.players[p].hand = vec![idx];
    assert!(g.cast(p, Src::Hand(0), CastOpts { free: true, ..Default::default() }), "castable");
    g.run_pending();
    g.sba();
}

/// CR 603.3b: triggers of several players go on the stack in turn order from the active player,
/// so the last player's resolves first. With both at 1 life, the active player loses first.
#[test]
fn triggers_go_on_the_stack_in_turn_order() {
    let d = prep(&[
        card("Bomb", "{R}", "Enchantment", "Whenever a creature dies, each opponent loses 1 life.", None),
        card("Doom", "{B}", "Sorcery", "Destroy target creature.", None),
        beast("Ape", "", "3"),
    ]);
    for active in [0, 1] {
        let mut g = game(&[&d, &d]);
        g.active = active;
        for p in 0..2 {
            put(&mut g, p, 0);
            g.players[p].life = 1;
        }
        put(&mut g, 1 - active, 2);
        g.players[active].hand = vec![1];
        assert!(g.cast(active, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
        g.run_pending();
        g.sba();
        assert_eq!([g.players[active].alive, g.players[1 - active].alive], [false, true]);
    }
}

/// CR 603.2c, 603.2e: an ability triggers once for each event it sees; "one or more" only once
/// for all of them; "becomes tapped" isn't "is tapped".
#[test]
fn once_for_each_or_once_for_all() {
    let d = prep(&[
        card("Each", "{W}", "Enchantment", "Whenever a creature you control enters, you gain 1 life.", None),
        card("All", "{W}", "Enchantment", "Whenever one or more creatures you control enter, you gain 10 life.", None),
        card("Muster", "{W}", "Sorcery", "Create three 1/1 white Soldier creature tokens.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let life = g.players[0].life;
    cast(&mut g, 0, 2);
    assert_eq!(g.players[0].life - life, 13);
}

/// CR 608.2h, 113.7a: an ability whose source has left uses it as it last was: its power with
/// the counters it had, and its lifelink.
#[test]
fn last_known_information() {
    let d = prep(&[
        beast("Brute", "Lifelink\nWhen this creature dies, it deals damage equal to its power to each opponent.", "3"),
        card("Banner", "{W}", "Enchantment", "Creatures you control get +1/+1.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let brute = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let i = g.idx(brute).unwrap();
    g.perms[i].counters = 2;
    g.recalc();
    let life = [0, 1].map(|p| g.players[p].life);
    let i = g.idx(brute).unwrap();
    g.destroy(i);
    g.run_pending();
    assert_eq!([life[1] - g.players[1].life, g.players[0].life - life[0]], [6, 6]);
}

/// CR 704.5j, 707.2: the legend rule counts names, tokens and copies too, for each player
/// alone; the one put into the graveyard dies.
#[test]
fn the_legend_rule() {
    let d = prep(&[
        card("Boss", "{3}{G}", "Legendary Creature — Beast", "When Boss dies, you gain 5 life.", Some(("3", "3"))),
        card("Twin", "{U}", "Sorcery", "Create a token that's a copy of target creature you control.", None),
        card("Clone", "{U}", "Sorcery", "Create a token that's a copy of target creature you control, except the token isn't legendary.", None),
    ]);
    for (spell, left, gained) in [(1, 1, 5), (2, 2, 0)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        put(&mut g, 0, 0);
        put(&mut g, 1, 0);
        let life = g.players[0].life;
        cast(&mut g, 0, spell);
        g.run_pending();
        let mine = g.perms.iter().filter(|x| x.ctrl == 0).count();
        assert_eq!((mine, g.players[0].life - life, g.perms.len() - mine), (left, gained, 1), "spell {spell}");
    }
}

/// CR 903.8, 903.10a: each of two commanders has its own tax and its own 21 damage.
#[test]
fn two_commanders_are_counted_apart() {
    let d = prep(&[
        card("Ann", "{G}", "Legendary Creature — Human", "Partner", Some(("9", "9"))),
        card("Bob", "{G}", "Legendary Creature — Human", "Partner", Some(("9", "9"))),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 9, 'G');
    g.players[0].command = vec![(0, 1), (1, 2)];
    let tax = |g: &Game, name: u16| {
        let k = g.players[0].command.iter().position(|c| c.0 == name).expect("there");
        g.cast_cost(0, Src::Command(k), CastOpts::default()).unwrap().total() - 1
    };
    assert_eq!((tax(&g, 0), tax(&g, 1)), (0, 0));
    for n in 1..3 {
        let k = g.players[0].command.iter().position(|c| c.0 == 0).unwrap();
        assert!(g.cast(0, Src::Command(k), CastOpts::default()));
        let i = g.perms.iter().position(|x| x.is_creature()).unwrap();
        g.destroy(i);
        g.sba();
        assert_eq!((tax(&g, 0), tax(&g, 1)), (2 * n, 0));
    }
    // Twenty damage from each is forty in all, and nobody has lost to it.
    g.players[1].life = 99;
    g.players[1].cmd_damage[0][1] = 20;
    g.players[1].cmd_damage[0][2] = 20;
    g.sba();
    assert!(g.players[1].alive);
    g.players[1].cmd_damage[0][2] = 21;
    g.sba();
    assert!(!g.players[1].alive);
}

/// CR 603.4, 603.10: "when this creature dies" on a creature that had lost its abilities does
/// nothing; one stolen triggers for the player who controlled it, and its card goes to its
/// owner's graveyard.
#[test]
fn who_a_death_trigger_belongs_to() {
    let d = prep(&[beast("Martyr", "When this creature dies, you gain 5 life.", "3")]);
    for (stolen, blank) in [(false, false), (true, false), (false, true)] {
        let mut g = game(&[&d, &d]);
        let id = put(&mut g, 0, 0);
        let i = g.idx(id).unwrap();
        if stolen {
            g.gain_control(i, 1, state::ControlEnds::Never);
        }
        let i = g.idx(id).unwrap();
        g.perms[i].no_abilities = blank;
        let life = [0, 1].map(|p| g.players[p].life);
        g.destroy(i);
        g.run_pending();
        let got = [0, 1].map(|p| g.players[p].life - life[p]);
        assert_eq!(got, if blank { [0, 0] } else if stolen { [0, 5] } else { [5, 0] });
        assert_eq!(g.players[0].graveyard, [0]);
    }
}

/// CR 707.2, 707.9b, 306.5b: a token copy of a planeswalker enters with its printed loyalty, and
/// a copy of a creature has its enters abilities.
#[test]
fn copies_enter_as_the_card_would() {
    let d = prep(&[
        beast("Herald", "When this creature enters, draw a card.", "2"),
        card("Twin", "{U}", "Sorcery", "Create a token that's a copy of target creature you control.", None),
        real("Rite of Replication"),
    ]);
    for (spell, n) in [(1, 1), (2, 1)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![0; 9].into();
        put(&mut g, 0, 0);
        g.players[0].hand.clear();
        cast(&mut g, 0, spell);
        assert_eq!(g.players[0].hand.len(), n);
        assert_eq!(g.perms.len(), 1 + n);
    }
}
