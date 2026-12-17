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

fn growth() -> Card {
    card(
        "Growth",
        "{G}",
        "Instant",
        "Target creature gets +3/+3 until end of turn.",
        None,
    )
}

fn in_combat(g: &mut Game, attackers: &[u32], blockers: &[u32]) {
    for &id in attackers {
        let i = g.idx(id).unwrap();
        g.perms[i].attacking = true;
    }
    for &id in blockers {
        let i = g.idx(id).unwrap();
        g.perms[i].blocking = true;
    }
}

/// 3.14 (CR 510.3, 510.4): players get priority between the first-strike and the regular
/// combat damage step. A blocker hurt by first-strike damage is saved by a pump there, and
/// then deals its (pumped) damage in the regular step.
#[test]
fn tricks_between_first_strike_and_regular_damage() {
    let d = prep(&[
        vanilla("Twin", "Double strike", "2", "2"),
        vanilla("Ogre", "", "3", "3"),
        growth(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let twin = put(&mut g, 0, 0);
    let ogre = put(&mut g, 1, 1);
    lands(&mut g, 1, 1, 'G');
    g.players[1].hand = vec![2];
    in_combat(&mut g, &[twin], &[ogre]);
    g.damage_steps(0, &[1], &[blocked(twin, 1, &[ogre])]);
    g.sba();
    assert!(g.players[1].hand.is_empty(), "the pump was cast in between");
    assert_eq!(perm(&g, ogre).damage, 4, "2 + 2 damage on a 6/6");
    assert!(g.idx(twin).is_none());

    // Without the trick the Ogre dies to the second hit.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let twin = put(&mut g, 0, 0);
    let ogre = put(&mut g, 1, 1);
    g.players[1].hand = vec![2];
    in_combat(&mut g, &[twin], &[ogre]);
    g.damage_steps(0, &[1], &[blocked(twin, 1, &[ogre])]);
    g.sba();
    assert!(g.idx(ogre).is_none());
    assert_eq!(g.players[1].hand.len(), 1, "no mana, no trick");
}

/// 3.14: no first-strike step, no extra window (CR 510.4); and a creature that already
/// dealt first-strike damage isn't worth a pump for the regular step (CR 702.7c).
#[test]
fn the_window_between_damage_steps_needs_a_first_strike_step() {
    let d = prep(&[
        vanilla("Striker", "First strike", "2", "2"),
        vanilla("Bear", "", "2", "2"),
        growth(),
        Card::basic_land("Forest", 'G'),
    ]);
    // Two Bears trade: there is one damage step, and nothing is cast in it.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 1, 1);
    lands(&mut g, 1, 1, 'G');
    g.players[1].hand = vec![2];
    in_combat(&mut g, &[a], &[b]);
    g.damage_steps(0, &[1], &[blocked(a, 1, &[b])]);
    g.sba();
    assert_eq!(g.players[1].hand.len(), 1);
    assert!(g.idx(a).is_none() && g.idx(b).is_none());

    // An unblocked first striker has dealt its damage: pumping it now adds nothing, so the
    // attacker keeps the trick even though 2 + 3 would have been lethal before damage.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let s = put(&mut g, 0, 0);
    lands(&mut g, 0, 1, 'G');
    g.players[0].hand = vec![2];
    g.players[1].life = 5;
    in_combat(&mut g, &[s], &[]);
    g.damage_steps(0, &[1], &attack_on(&[s], 1));
    g.sba();
    assert_eq!(g.players[1].life, 3);
    assert_eq!(g.players[0].hand.len(), 1);

    // Next to it a Bear that hasn't dealt damage yet: the pump makes its hit lethal.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let s = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    lands(&mut g, 0, 1, 'G');
    g.players[0].hand = vec![2];
    g.players[1].life = 7;
    in_combat(&mut g, &[s, bear], &[]);
    g.damage_steps(0, &[1], &attack_on(&[s, bear], 1));
    g.sba();
    assert!(g.players[0].hand.is_empty(), "pump for lethal");
    assert!(!g.players[1].alive, "2 first, then 2 + 3");
}

/// 3.14, the whole combat: the attack, the block, both trick windows and both damage steps
/// (`Game::combat`). A double striker swings for lethal, the defender blocks, and the pump
/// comes between the two hits.
#[test]
fn a_full_combat_goes_through_the_window_between_damage_steps() {
    let d = prep(&[
        vanilla(
            "Twin",
            "Double strike\nTwin attacks each combat if able.",
            "2",
            "2",
        ),
        vanilla("Ogre", "", "3", "3"),
        growth(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let twin = put(&mut g, 0, 0);
    let ogre = put(&mut g, 1, 1);
    lands(&mut g, 1, 1, 'G');
    g.players[0].hand.clear();
    g.players[1].hand = vec![2];
    g.players[1].life = 4;
    g.combat(0);
    assert_eq!(g.players[1].life, 4, "blocked");
    assert!(g.players[1].hand.is_empty(), "the pump was cast");
    assert!(g.idx(ogre).is_some(), "saved between the two hits");
    assert!(g.idx(twin).is_none());

    // A seat with the off-switch passes in that window (`ai::exp::SECOND_STRIKE_TRICK`).
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let twin = put(&mut g, 0, 0);
    let ogre = put(&mut g, 1, 1);
    lands(&mut g, 1, 1, 'G');
    g.players[0].hand.clear();
    g.players[1].hand = vec![2];
    g.players[1].life = 4;
    g.players[1].ai_flags = ai::exp::SECOND_STRIKE_TRICK;
    g.combat(0);
    assert_eq!(g.players[1].life, 4, "blocked");
    assert_eq!(g.players[1].hand.len(), 1, "so the cast above was in that window");
    assert!(g.idx(ogre).is_none() && g.idx(twin).is_none());
}

/// 3.14: what the bots do in the window. Double strike gained there deals regular damage
/// (CR 702.4d); deathtouch gained there kills; a pump doesn't save a creature from
/// deathtouch damage; an attacker saves itself.
#[test]
fn tricks_between_damage_steps_count_what_still_deals_damage() {
    let twice = card(
        "Twice",
        "{G}",
        "Instant",
        "Target creature gains double strike until end of turn.",
        None,
    );
    let venom = card(
        "Venom",
        "{G}",
        "Instant",
        "Target creature gains deathtouch until end of turn.",
        None,
    );
    let d = prep(&[
        vanilla("Striker", "First strike", "2", "2"),
        vanilla("Brute", "", "3", "4"),
        vanilla("Twin", "Double strike", "2", "2"),
        vanilla("Asp", "Deathtouch", "1", "9"),
        vanilla("Ogre", "", "3", "3"),
        twice,
        venom,
        growth(),
        Card::basic_land("Forest", 'G'),
    ]);
    let fight = |att: u16, bl: u16, caster: usize, spell: u16| {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let a = put(&mut g, 0, att);
        let b = put(&mut g, 1, bl);
        lands(&mut g, caster, 1, 'G');
        g.players[0].hand.clear();
        g.players[1].hand.clear();
        g.players[caster].hand = vec![spell];
        in_combat(&mut g, &[a], &[b]);
        g.damage_steps(0, &[1], &[blocked(a, 1, &[b])]);
        g.sba();
        (g.idx(a).is_some(), g.idx(b).is_some(), g.players[caster].hand.len())
    };
    // The Striker hit the Brute for 2 and wouldn't hit again: double strike gained now gives
    // it a second hit, which kills.
    assert_eq!(fight(0, 1, 0, 5), (false, false, 0), "double strike in the window");
    // Deathtouch on the Brute changes nothing: its 3 damage kills the Striker anyway, and
    // the Striker doesn't hit again. The card stays.
    assert_eq!(fight(0, 1, 1, 6), (false, true, 1), "deathtouch changes nothing here");
    // The Twin blocks the Asp (1/9): deathtouch on the Twin kills the Asp in the regular step.
    assert_eq!(fight(3, 2, 1, 6), (false, false, 0), "deathtouch in the window");
    // A pump doesn't save the Twin from the Asp's deathtouch, nor kill a 1/9: kept.
    assert_eq!(fight(3, 2, 1, 7), (true, false, 1), "no pump against deathtouch");
    // The attacking Ogre, hit for 2 by the blocking Twin, saves itself.
    assert_eq!(fight(4, 2, 0, 7), (true, false, 0), "the attacker saves itself");
}

/// Bots: a blocker that can block several creatures also stops a second attacker when it
/// survives both (CR 509.1a).
#[test]
fn the_bot_blocks_several_attackers_with_one_creature() {
    let d = prep(&[
        vanilla("Bear", "", "2", "2"),
        vanilla(
            "Guard",
            "This creature can block an additional creature each combat.",
            "3",
            "6",
        ),
        vanilla("Ogre", "", "5", "5"),
    ]);
    let mut g = game(&[&d, &d]);
    let b1 = put(&mut g, 0, 0);
    let b2 = put(&mut g, 0, 0);
    let gd = put(&mut g, 1, 1);
    g.players[1].life = 3;
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[b1, b2], 1));
    assert!(blocks.contains(&(gd, b1)) && blocks.contains(&(gd, b2)), "{:?}", blocks);

    // A seat with the off-switch blocks one attacker per creature.
    g.players[1].ai_flags = ai::exp::MULTI_BLOCK;
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[b1, b2], 1));
    assert_eq!(blocks.len(), 1, "{:?}", blocks);

    // Not when the two together would kill it: an Ogre and a Bear deal 7 to a 3/6.
    let mut g = game(&[&d, &d]);
    let o = put(&mut g, 0, 2);
    let b = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    g.players[1].life = 30;
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[o, b], 1));
    assert!(blocks.len() <= 1, "{:?}", blocks);

    // A creature without the ability still blocks one.
    let mut g = game(&[&d, &d]);
    let b1 = put(&mut g, 0, 0);
    let b2 = put(&mut g, 0, 0);
    put(&mut g, 1, 2);
    g.players[1].life = 3;
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[b1, b2], 1));
    assert_eq!(blocks.len(), 1);
}

/// Bots: unblocked damage from an infect creature is poison, not life (CR 702.90b): at
/// seven poison counters a 3/3 infect attacker is lethal and gets a chump block; the same
/// attacker without infect is let through at 40 life.
#[test]
fn the_bot_counts_infect_damage_as_poison() {
    let d = prep(&[
        vanilla("Plaguer", "Infect", "3", "3"),
        vanilla("Ogre", "", "3", "3"),
        vanilla("Cub", "", "1", "1"),
    ]);
    let mut g = game(&[&d, &d]);
    let p = put(&mut g, 0, 0);
    let cub = put(&mut g, 1, 2);
    g.players[1].poison = 7;
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[p], 1));
    assert_eq!(blocks, vec![(cub, p)], "chumps: three more counters would be ten");

    let mut g = game(&[&d, &d]);
    let o = put(&mut g, 0, 1);
    put(&mut g, 1, 2);
    g.players[1].poison = 7;
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[o], 1));
    assert!(blocks.is_empty(), "plain damage at 40 life: no chump");
}

/// Bots price an attack tax at what it asks now: Sphere of Safety's {X} is the number of
/// its controller's enchantments (itself included once cast), not a flat {1}.
#[test]
fn attack_tax_is_priced_at_its_real_rate() {
    let d = prep(&[
        card(
            "Sphere of Safety",
            "{4}{W}",
            "Enchantment",
            "Creatures can't attack you or planeswalkers you control unless their controller pays {X} for each of those creatures, where X is the number of enchantments you control.",
            None,
        ),
        card(
            "Propaganda",
            "{2}{U}",
            "Enchantment",
            "Creatures can't attack you unless their controller pays {2} for each creature they control that's attacking you.",
            None,
        ),
        vanilla("Ogre", "", "5", "5"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    let (sphere, prop) = (&g.players[0].cards[0], &g.players[0].cards[1]);
    assert_eq!(ai::attack_tax_rate(&g, 0, prop, true), 2);
    assert_eq!(ai::attack_tax_rate(&g, 0, sphere, true), 3, "two in play and itself");
    assert_eq!(ai::attack_tax_rate(&g, 1, sphere, true), 1, "theirs: itself only");
    // In play: worth more to its controller the more enchantments stand next to it.
    put(&mut g, 1, 2);
    let s = put(&mut g, 0, 0);
    let i = g.idx(s).unwrap();
    let three = ai::perm_value(&g, i);
    assert_eq!(g.attack_tax(0), 2 + 2 + 3);
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 2);
    let s = put(&mut g, 0, 0);
    let i = g.idx(s).unwrap();
    assert!(three > ai::perm_value(&g, i), "{{3}} beats {{1}}");
}

/// `ai::exp::MULTI_BLOCK` (the bot's extra blocks) is on by default but was never measured:
/// no card in the pool lets a creature block more than one attacker. When the first one
/// arrives this test fails: measure the rule with `policy_ab` on a deck that plays the
/// card, record the numbers at the flag, then list the card here.
#[test]
fn no_pool_card_blocks_several_attackers_yet() {
    let db = db();
    let measured: [&str; 0] = [];
    let found: Vec<String> = db
        .cards
        .iter()
        .filter(|c| {
            let t = c.oracle_text.to_lowercase();
            t.contains("can block an additional") || t.contains("can block any number of creatures")
        })
        .map(|c| c.name.clone())
        .filter(|n| !measured.contains(&n.as_str()))
        .collect();
    assert!(found.is_empty(), "measure ai::exp::MULTI_BLOCK with {:?}", found);
}

/// CR 702.190: sneak is cast in the declare blockers step (not in the second main phase),
/// returning an unblocked attacker to hand; the creature enters tapped and attacking what
/// that attacker attacked, and deals its combat damage (Elektra, Daughter of the Hand).
#[test]
fn sneak_is_cast_in_the_declare_blockers_step() {
    let db = db();
    let d = prep_db(&db, &["Swamp", "Elektra, Daughter of the Hand"]);
    let foes = prep(&[vanilla("Bear", "", "2", "2"), vanilla("Scout", "", "1", "1")]);
    let mut g = game(&[&d, &foes]);
    lands(&mut g, 0, 3, 'B');
    g.players[0].hand = vec![1];
    // P0's attacker is the opponent's Scout card stolen (a 1/1, power below Elektra's).
    let scout = put(&mut g, 1, 1);
    let i = g.idx(scout).unwrap();
    g.perms[i].ctrl = 0;
    let bear = put(&mut g, 1, 0);
    let i = g.idx(bear).unwrap();
    g.perms[i].tapped = true; // can't block
    // Not offered outside the declare blockers step.
    let opts = CastOpts { sneak: true, ..Default::default() };
    assert!(g.cast_cost(0, Src::Hand(0), opts).map_or(true, |m| m.total() == 4), "full cost outside the window");
    let life = g.players[1].life;
    g.enter_step(super::priority::Step::BeginCombat);
    g.combat(0);
    let elektra = g.perms.iter().find(|x| x.ctrl == 0 && x.card == Some((0, 1)));
    assert!(elektra.is_some(), "Elektra cast for sneak");
    assert!(g.idx(bear).is_none(), "her enter trigger destroyed the Bear");
    assert!(g.idx(scout).is_none(), "the Scout went back to hand");
    assert_eq!(g.players[1].life, life - 3, "Elektra dealt combat damage, the Scout didn't");
    assert!(g.players[0].hand.is_empty() && g.players[1].hand.contains(&1), "the Scout is in its owner's hand");
    // Combat damage: Elektra attacks P1 (CR 702.190), and the returned Scout no longer attacks.
    let ad = super::priority::attacks_at_damage();
    let eid = g.perms.iter().find(|x| x.card == Some((0, 1))).unwrap().id;
    assert_eq!(ad, vec![(eid, 1)], "only Elektra attacks, and she attacks P1");
}

/// Trample with deathtouch (CR 702.19b, 702.2c): 1 damage is lethal to each blocker, the
/// rest goes to the player; and a blocker that already has lethal damage marked (here an
/// indestructible one) needs none, not even the 1.
#[test]
fn trample_deathtouch_lethal_is_one_and_none_once_marked() {
    let d = prep(&[
        vanilla("Adaptoid", "Deathtouch, trample", "5", "5"),
        vanilla("Wall", "", "4", "4"),
        vanilla("Golem", "Indestructible", "4", "4"),
    ]);
    let mut g = game(&[&d, &d]);
    let x = put(&mut g, 0, 0);
    let wall = put(&mut g, 1, 1);
    let life = g.players[1].life;
    g.damage_step(0, &[blocked(x, 1, &[wall])], false);
    assert_eq!(life - g.players[1].life, 4, "1 to the blocker, 4 through");
    assert!(g.idx(wall).is_none(), "1 deathtouch damage kills");

    let mut g = game(&[&d, &d]);
    let x = put(&mut g, 0, 0);
    let golem = put(&mut g, 1, 2);
    let i = g.idx(golem).unwrap();
    g.perms[i].damage = 4;
    let life = g.players[1].life;
    g.damage_step(0, &[blocked(x, 1, &[golem])], false);
    assert_eq!(life - g.players[1].life, 5, "already lethal: all 5 through");
}

/// Trample with double strike (CR 702.19b, 702.4): the damage marked in the first-strike step
/// counts toward lethal in the regular step, and a blocker that died then leaves nothing to
/// soak the second hit (CR 702.19d).
#[test]
fn double_strike_trample_counts_first_strike_damage() {
    let d = prep(&[
        vanilla("Axe", "Double strike, trample", "3", "3"),
        vanilla("Wall", "", "5", "5"),
        vanilla("Bear", "", "2", "2"),
    ]);
    let mut g = game(&[&d, &d]);
    let x = put(&mut g, 0, 0);
    let wall = put(&mut g, 1, 1);
    let life = g.players[1].life;
    let at = [blocked(x, 1, &[wall])];
    g.damage_step(0, &at, true);
    assert_eq!(g.players[1].life, life, "3 of 5 lethal: nothing through yet");
    g.damage_step(0, &at, false);
    assert_eq!(life - g.players[1].life, 1, "2 more is lethal, 1 through");

    let mut g = game(&[&d, &d]);
    let x = put(&mut g, 0, 0);
    let bear = put(&mut g, 1, 2);
    let life = g.players[1].life;
    let at = [blocked(x, 1, &[bear])];
    g.damage_step(0, &at, true);
    g.sba();
    assert!(g.idx(bear).is_none());
    g.damage_step(0, &at, false);
    assert_eq!(life - g.players[1].life, 1 + 3, "1 over the bear, then all 3");
}

/// Lethal counts the combat damage other creatures are assigning to the same blocker in the
/// same step (CR 702.19b), deathtouch damage included (CR 702.2c): a creature blocking two
/// attackers soaks lethal damage once, not once per attacker.
#[test]
fn trample_lethal_counts_damage_other_attackers_assign() {
    let d = prep(&[
        vanilla("Brute", "Trample", "3", "3"),
        vanilla("Viper", "Deathtouch", "1", "1"),
        vanilla("Wall", "", "4", "4"),
        vanilla("Ogre", "Trample", "5", "5"),
    ]);
    // Two 3/3 tramplers, both blocked by one 4/4: 3 + 1 is lethal, 2 tramples over.
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 0, 0);
    let b = put(&mut g, 0, 0);
    let wall = put(&mut g, 1, 2);
    let life = g.players[1].life;
    g.damage_step(0, &[blocked(a, 1, &[wall]), blocked(b, 1, &[wall])], false);
    assert_eq!(life - g.players[1].life, 2);
    // A deathtouch 1/1 and a 5/5 trampler on one 4/4: the viper's 1 is lethal, all 5 over.
    let mut g = game(&[&d, &d]);
    let v = put(&mut g, 0, 1);
    let o = put(&mut g, 0, 3);
    let wall = put(&mut g, 1, 2);
    let life = g.players[1].life;
    g.damage_step(0, &[blocked(v, 1, &[wall]), blocked(o, 1, &[wall])], false);
    assert_eq!(life - g.players[1].life, 5);
}
