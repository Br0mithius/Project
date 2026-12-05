//! Regression tests from the Forge cross-reference audit: combat (damage steps, eliminated players, goad, attack taxes, blocking, removal from combat, infect/wither).

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

fn blocked(attacker: u32, d: usize, blockers: &[u32]) -> Attack {
    Attack {
        attacker,
        def: Def::Player(d),
        blockers: blockers.to_vec(),
        blocked: true,
    }
}

fn vanilla(name: &str, text: &str, p: &str, t: &str) -> Card {
    card(name, "{2}", "Creature — Beast", text, Some((p, t)))
}

/// 1.8 (CR 800.4a): a player who left the game is dealt no combat damage - no commander
/// damage, lifelink or "deals combat damage to a player" either.
#[test]
fn no_combat_damage_to_a_player_who_left() {
    let d = prep(&[vanilla("Leech", "Lifelink", "3", "3")]);
    let mut g = game(&[&d, &d, &d]);
    let x = put(&mut g, 0, 0);
    let i = g.idx(x).unwrap();
    g.perms[i].commander = 1;
    g.players[1].alive = false;
    let (life0, life1) = (g.players[0].life, g.players[1].life);
    g.damage_step(0, &attack_on(&[x], 1), false);
    assert_eq!(g.players[1].life, life1);
    assert_eq!(g.players[1].cmd_damage[0][1], 0, "no commander damage");
    assert_eq!(g.players[0].life, life0, "no lifelink");
    assert_eq!(perm(&g, x).hit_turn, 0, "no hit");
}

/// 1.9 (CR 510.4, 702.7c, 702.4d): the regular step is for creatures that had neither first
/// strike nor double strike as the first-strike step began, plus those with double strike
/// now.
#[test]
fn regular_damage_step_remembers_first_strikers() {
    let d = prep(&[
        vanilla("Striker", "First strike", "2", "2"),
        vanilla("Bear", "", "2", "2"),
        vanilla("Twin", "Double strike", "2", "2"),
    ]);
    // Losing first strike after striking doesn't strike again.
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 0);
    let life = g.players[1].life;
    let at = attack_on(&[s], 1);
    g.damage_step(0, &at, true);
    let i = g.idx(s).unwrap();
    g.perms[i].kw &= !FIRST_STRIKE;
    g.recalc();
    assert!(!perm(&g, s).has(FIRST_STRIKE));
    g.damage_step(0, &at, false);
    assert_eq!(g.players[1].life, life - 2, "first striker hits once");
    // Gaining first strike after the first-strike step still deals regular damage.
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 0);
    let b = put(&mut g, 0, 1);
    let life = g.players[1].life;
    let at = attack_on(&[s, b], 1);
    g.damage_step(0, &at, true);
    let i = g.idx(b).unwrap();
    g.perms[i].temp_kw |= FIRST_STRIKE;
    g.recalc();
    g.damage_step(0, &at, false);
    assert_eq!(g.players[1].life, life - 4, "the bear still hits");
    // Losing double strike after the first-strike step: no second hit.
    let mut g = game(&[&d, &d]);
    let t = put(&mut g, 0, 2);
    let life = g.players[1].life;
    let at = attack_on(&[t], 1);
    g.damage_step(0, &at, true);
    let i = g.idx(t).unwrap();
    g.perms[i].kw &= !DOUBLE_STRIKE;
    g.recalc();
    g.damage_step(0, &at, false);
    assert_eq!(g.players[1].life, life - 2, "lost double strike: one hit");
    // Gaining double strike after the first-strike step: hits in the regular step too.
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 0);
    let life = g.players[1].life;
    let at = attack_on(&[s], 1);
    g.damage_step(0, &at, true);
    let i = g.idx(s).unwrap();
    g.perms[i].temp_kw |= DOUBLE_STRIKE;
    g.recalc();
    g.damage_step(0, &at, false);
    assert_eq!(
        g.players[1].life,
        life - 4,
        "gained double strike: hits again"
    );
}

/// 1.10 (CR 701.15b): goad from several players, each until that player's next turn; the
/// creature attacks a player other than all its goaders if able.
#[test]
fn goad_from_several_players() {
    let d = prep(&[
        vanilla("Bear", "", "2", "2"),
        card("Goad It", "{R}", "Sorcery", "Goad target creature.", None),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d, &d, &d]);
    let x = put(&mut g, 0, 0);
    for p in [1, 2] {
        lands(&mut g, p, 1, 'R');
        g.players[p].hand.push(1);
        assert!(g.cast(p, Src::Hand(0), CastOpts::default()));
    }
    assert_eq!(perm(&g, x).goad, 0b110, "goaded by P1 and P2");
    assert!(g.must_attack(g.idx(x).unwrap()));
    // Declared at a goader: it attacks the player who didn't goad it.
    let mut declared = vec![(x, Def::Player(1))];
    g.goad_targets(0, &mut declared);
    assert_eq!(declared[0].1, Def::Player(3));
    let bot = ai::declare_attacks(&g, 0);
    assert_eq!(bot, vec![(x, Def::Player(3))], "the bot sends it at P3");
    // P1's goad ends at P1's next turn; P2's stays.
    let i = g.idx(x).unwrap();
    g.perms[i].goad &= !(1 << 1);
    // (as `take_turn` does for P1)
    assert_eq!(perm(&g, x).goad, 0b100);
    // Goaded by every opponent: it may attack any of them.
    let i = g.idx(x).unwrap();
    g.perms[i].goad = 0b1110;
    let mut declared = vec![(x, Def::Player(1))];
    g.goad_targets(0, &mut declared);
    assert_eq!(declared[0].1, Def::Player(1));
}

/// 1.10: the goad bit clears at the goader's next turn only.
#[test]
fn goad_ends_at_each_goaders_turn() {
    let d = prep(&[vanilla("Bear", "", "2", "2")]);
    let mut g = game(&[&d, &d, &d]);
    let x = put(&mut g, 0, 0);
    let i = g.idx(x).unwrap();
    g.perms[i].goad = 0b110;
    g.take_turn(1, false);
    if let Some(i) = g.idx(x) {
        assert_eq!(g.perms[i].goad, 0b100, "P1's goad ended, P2's stays");
    }
}

/// 2.1 (CR 702.90, 702.80): infect and wither deal damage to creatures as -1/-1 counters;
/// infect deals damage to players as poison counters. Lifelink still counts it.
#[test]
fn infect_and_wither() {
    let d = prep(&[
        vanilla("Plaguer", "Infect, lifelink", "2", "2"),
        vanilla("Witherer", "Wither", "2", "2"),
        vanilla("Ox", "", "1", "5"),
        card(
            "Pinger",
            "{2}",
            "Creature — Beast",
            "Infect\nWhen this creature enters, it deals 2 damage to target creature an opponent controls.",
            Some(("1", "1")),
        ),
        card(
            "Phyrexian Lord",
            "{2}",
            "Creature — Horror",
            "Creatures you control have infect.",
            Some(("1", "1")),
        ),
    ]);
    assert!(compile(&vanilla("Plague Rat", "Infect", "1", "1")).kw & INFECT != 0);
    assert!(compile(&vanilla("Shade", "Wither", "1", "1")).kw & WITHER != 0);
    // Infect to a player: poison, no life loss; lifelink gains.
    let mut g = game(&[&d, &d]);
    let x = put(&mut g, 0, 0);
    let (life0, life1) = (g.players[0].life, g.players[1].life);
    g.damage_step(0, &attack_on(&[x], 1), false);
    assert_eq!(g.players[1].life, life1, "no life loss");
    assert_eq!(g.players[1].poison, 2);
    assert_eq!(g.players[0].life, life0 + 2, "lifelink");
    // Infect and wither to creatures: -1/-1 counters, not damage.
    let mut g = game(&[&d, &d]);
    let w = put(&mut g, 0, 1);
    let ox = put(&mut g, 1, 2);
    g.damage_step(0, &[blocked(w, 1, &[ox])], false);
    let o = perm(&g, ox);
    assert_eq!((o.counters, o.damage, o.t), (-2, 0, 3), "wither: counters");
    assert_eq!(perm(&g, w).damage, 1, "ordinary damage back");
    // Noncombat: an infect source's damage to a creature.
    let mut g = game(&[&d, &d]);
    let ox = put(&mut g, 1, 2);
    put(&mut g, 0, 3);
    let o = perm(&g, ox);
    assert_eq!(
        (o.counters, o.damage),
        (-2, 0),
        "noncombat infect: counters"
    );
    // Granted infect.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 4);
    let ox = put(&mut g, 0, 2);
    assert!(
        perm(&g, ox).has(INFECT),
        "creatures you control have infect"
    );
    let life1 = g.players[1].life;
    g.damage_step(0, &attack_on(&[ox], 1), false);
    assert_eq!((g.players[1].life, g.players[1].poison), (life1, 1));
    assert_eq!(
        super::coverage::keyword_base("infect"),
        Some("infect"),
        "the coverage report knows infect is played"
    );
    assert_eq!(super::coverage::keyword_base("wither"), Some("wither"));
}

/// 2.5 (CR 508.1d): attack taxes on "you or planeswalkers you control", per enchantment,
/// while untapped.
#[test]
fn attack_taxes_on_planeswalkers_too() {
    let ghostly = card(
        "Ghostly Prison",
        "{2}{W}",
        "Enchantment",
        "Creatures can't attack you unless their controller pays {2} for each creature they control that's attacking you.",
        None,
    );
    let sphere = card(
        "Sphere of Safety",
        "{4}{W}",
        "Enchantment",
        "Creatures can't attack you or planeswalkers you control unless their controller pays {X} for each of those creatures, where X is the number of enchantments you control.",
        None,
    );
    let baird = card(
        "Baird, Steward of Argive",
        "{2}{W}{W}",
        "Legendary Creature — Human Soldier",
        "Vigilance\nCreatures can't attack you or planeswalkers you control unless their controller pays {1} for each of those creatures.",
        Some(("2", "4")),
    );
    let tithes = card(
        "Archangel of Tithes",
        "{1}{W}{W}{W}",
        "Creature — Angel",
        "Flying\nAs long as Archangel of Tithes is untapped, creatures can't attack you or planeswalkers you control unless their controller pays {1} for each of those creatures.\nAs long as Archangel of Tithes is attacking, creatures can't block unless their controller pays {1} for each of those creatures.",
        Some(("3", "5")),
    );
    let annex = card(
        "Norn's Annex",
        "{3}{W/P}{W/P}",
        "Artifact",
        "({W/P} can be paid with either {W} or 2 life.)\nCreatures can't attack you or planeswalkers you control unless their controller pays {W/P} for each of those creatures.",
        None,
    );
    let sage = card(
        "Sage",
        "{3}{U}",
        "Legendary Planeswalker — Sage",
        "+1: Draw a card.",
        None,
    );
    for (c, n, how) in [
        (&ghostly, 2, 0),
        (&sphere, 1, TAX_WALKERS | TAX_PER_ENCHANTMENT),
        (&baird, 1, TAX_WALKERS),
        (&tithes, 1, TAX_WALKERS | TAX_UNTAPPED),
        (&annex, 1, TAX_WALKERS),
    ] {
        let s = compile(c);
        assert_eq!(s.attack_tax.as_ref().map(|t| t.0), Some(n), "{}", c.name);
        assert_eq!(s.attack_tax_how, how, "{}", c.name);
        assert!(s.rules & R_ATTACK_TAX != 0, "{}", c.name);
    }
    let d = prep(&[ghostly, sphere, baird, tithes, sage]);
    let mut g = game(&[&d, &d]);
    let w = put(&mut g, 1, 4);
    put(&mut g, 1, 0);
    assert_eq!(g.def_tax(Def::Player(1)), 2);
    assert_eq!(g.def_tax(Def::Walker(w)), 0, "Ghostly Prison: only you");
    put(&mut g, 1, 1);
    // Two enchantments: Sphere asks {2} more, on the planeswalker too.
    assert_eq!(g.def_tax(Def::Player(1)), 4);
    assert_eq!(g.def_tax(Def::Walker(w)), 2);
    put(&mut g, 1, 2);
    assert_eq!(g.def_tax(Def::Walker(w)), 3, "Baird");
    let t = put(&mut g, 1, 3);
    assert_eq!(g.def_tax(Def::Walker(w)), 4, "Archangel untapped");
    let i = g.idx(t).unwrap();
    g.perms[i].tapped = true;
    assert_eq!(g.def_tax(Def::Walker(w)), 3, "Archangel tapped");
}

/// 3.6 (CR 509.1a, 510.1d): "can block an additional creature each combat" / "any number";
/// a creature blocking several attackers divides its damage among them.
#[test]
fn blocking_several_attackers() {
    let d = prep(&[
        vanilla("Bear", "", "2", "2"),
        vanilla(
            "Guard",
            "This creature can block an additional creature each combat.",
            "3",
            "6",
        ),
        vanilla(
            "Wall",
            "This creature can block any number of creatures.",
            "1",
            "9",
        ),
        card(
            "Banner",
            "{2}",
            "Enchantment",
            "Each creature you control can block an additional creature each combat.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let b1 = put(&mut g, 0, 0);
    let b2 = put(&mut g, 0, 0);
    let gd = put(&mut g, 1, 1);
    let wall = put(&mut g, 1, 2);
    let bear = put(&mut g, 1, 0);
    assert_eq!(g.max_blocks(g.idx(gd).unwrap()), 2);
    assert_eq!(g.max_blocks(g.idx(wall).unwrap()), usize::MAX);
    assert_eq!(g.max_blocks(g.idx(bear).unwrap()), 1);
    put(&mut g, 1, 3);
    assert_eq!(g.max_blocks(g.idx(bear).unwrap()), 2, "granted");
    assert_eq!(g.max_blocks(g.idx(gd).unwrap()), 3);
    // The guard blocks both bears: 3 damage divided, lethal to the first, the rest to the
    // second - one bear dies, not both.
    let at = vec![blocked(b1, 1, &[gd]), blocked(b2, 1, &[gd])];
    g.damage_step(0, &at, false);
    let alive = [b1, b2].iter().filter(|&&b| g.idx(b).is_some()).count();
    assert_eq!(alive, 1, "the guard's 3 damage is divided");
    assert_eq!(perm(&g, gd).damage, 4, "both bears hit the guard");
}

/// 3.7 (CR 506.4): an attacker or blocker that changes controller or stops being a creature
/// is removed from combat; a blocked attacker stays blocked.
#[test]
fn removed_from_combat() {
    let d = prep(&[vanilla("Bear", "", "2", "2"), vanilla("Ox", "", "3", "3")]);
    // The blocker changes controller: no damage either way, and the attacker stays blocked.
    let mut g = game(&[&d, &d, &d]);
    let a = put(&mut g, 0, 0);
    let b = put(&mut g, 1, 1);
    let life = g.players[1].life;
    let i = g.idx(b).unwrap();
    g.perms[i].ctrl = 2;
    g.damage_step(0, &[blocked(a, 1, &[b])], false);
    assert!(g.idx(a).is_some(), "the ox no longer deals it damage");
    assert_eq!(perm(&g, b).damage, 0);
    assert_eq!(g.players[1].life, life, "still blocked");
    // The attacker changes controller: it's dealt no damage.
    let mut g = game(&[&d, &d, &d]);
    let a = put(&mut g, 0, 0);
    let b = put(&mut g, 1, 1);
    let i = g.idx(a).unwrap();
    g.perms[i].ctrl = 2;
    g.damage_step(0, &[blocked(a, 1, &[b])], false);
    assert!(g.idx(a).is_some());
    assert_eq!(perm(&g, b).damage, 0);
    // The blocker stops being a creature.
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 0, 0);
    let b = put(&mut g, 1, 1);
    let i = g.idx(b).unwrap();
    g.perms[i].types = T_ARTIFACT;
    g.damage_step(0, &[blocked(a, 1, &[b])], false);
    assert!(g.idx(a).is_some());
    assert_eq!(perm(&g, b).damage, 0);
}

/// 3.8 (CR 120.3f): a lifelinker's combat damage in one step is one life-gain event.
#[test]
fn lifelink_is_one_event_per_source() {
    let d = prep(&[
        vanilla("Leech", "Lifelink, trample", "5", "5"),
        vanilla("Bear", "", "2", "2"),
        card(
            "Vitality",
            "{2}",
            "Enchantment",
            "If you would gain life, you gain that much life plus 1 instead.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let x = put(&mut g, 0, 0);
    let b = put(&mut g, 1, 1);
    put(&mut g, 0, 2);
    let life = g.players[0].life;
    g.damage_step(0, &[blocked(x, 1, &[b])], false);
    assert_eq!(g.players[0].life, life + 6, "5 damage, one event: +1 once");
}
