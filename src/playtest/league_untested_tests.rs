//! League deck cards that no test named (counted 24 Dec 2026): what each does as it enters,
//! resolves, is activated, attacks, and dies under a player who isn't its owner.

use super::tests::*;
use super::*;
use crate::card::Card;

const CARDS: &[&str] = &[
    "Ant-Man's Army", "Long Lake Nuisance", "Patient Instructor", "Mindseeker Oculus",
    "Red Room Recruit", "Rampart Hunter", "Well-Worn Spatula", "Pia, Determined Rebuilder",
    "Make a Stand", "Restore with Empathy", "Fearsome Goblin Pair", "Lake-town Lookout",
    "Serpent Specialist", "Screeching Soulbreaker", "Blessed Ghoul", "Vibranium Energy Daggers",
];

/// A plain land (card 0), a 5/5 Ox (card 1), a Mountain and a Forest, then `CARDS`.
fn deck() -> Prepared {
    let db = db();
    let mut v = vec![
        Card::basic_land("Plains", 'W'),
        card("Ox", "{4}{G}", "Creature — Ox", "", Some(("5", "5"))),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Swamp", 'B'),
    ];
    v.extend(CARDS.iter().map(|n| db.get(n).unwrap_or_else(|| panic!("{n}")).clone()));
    prep(&v)
}

fn at(name: &str) -> u16 {
    5 + CARDS.iter().position(|n| *n == name).unwrap() as u16
}

fn table(d: &Prepared) -> Game<'_> {
    let mut g = game(&[d, d, d]);
    g.active = 0;
    g.ext.step = priority::Step::Main1;
    for p in 0..3 {
        g.players[p].library = vec![0; 30].into();
        g.players[p].hand.clear();
    }
    g
}

fn cast(g: &mut Game, name: &str) {
    g.players[0].hand = vec![at(name)];
    let free = CastOpts { free: true, ..Default::default() };
    assert!(g.cast(0, Src::Hand(0), free), "{name}");
    g.run_pending();
    g.sba();
    g.recalc();
}

/// "P0 Ox 5/5, ..." for everything but lands, then player 0's life, hand and graveyard.
fn sum(g: &Game) -> String {
    let on: Vec<String> = g
        .perms
        .iter()
        .filter(|x| !x.is(T_LAND))
        .map(|x| format!("P{} {} {}/{}", x.ctrl, g.perm_name(x), x.p, x.t))
        .collect();
    let me = &g.players[0];
    format!("{} | {} {} {}", on.join(", "), me.life, me.hand.len(), me.graveyard.len())
}

fn activate(g: &mut Game, id: u32, text: &str) -> bool {
    let k = g.activatable(perm(g, id)).find(|(_, a)| a.text.contains(text)).map(|x| x.0);
    let done = k.is_some_and(|k| g.activate(0, id, k));
    g.run_pending();
    g.sba();
    g.recalc();
    done
}

/// Cast with an Ox in play, only lands to draw: a recruit or a connive discards a land, so
/// neither makes a Soldier or a counter.
#[test]
fn what_they_do_as_they_enter_or_resolve() {
    let d = deck();
    for (name, want) in [
        ("Ant-Man's Army", "P0 Ox 5/5, P0 Ant-Man's Army 3/2, P0 Treasure 0/0 | 30 0 0"),
        ("Long Lake Nuisance", "P0 Ox 5/5, P0 Long Lake Nuisance 3/1 | 30 0 1"),
        ("Patient Instructor", "P0 Ox 5/5, P0 Patient Instructor 2/2 | 30 0 1"),
        ("Mindseeker Oculus", "P0 Ox 5/5, P0 Mindseeker Oculus 2/1, P0 Jace 0/0 | 30 0 0"),
        ("Red Room Recruit", "P0 Ox 5/5, P0 Red Room Recruit 1/2 | 30 0 1"),
        ("Rampart Hunter", "P0 Ox 7/7, P0 Rampart Hunter 3/3 | 30 0 0"),
        ("Well-Worn Spatula", "P0 Ox 5/5, P0 Well-Worn Spatula 0/0 | 32 0 0"),
        (
            "Pia, Determined Rebuilder",
            "P0 Ox 5/5, P0 Pia, Determined Rebuilder 2/2, P0 Thopter token 1/1 | 30 0 0",
        ),
        ("Make a Stand", "P0 Ox 6/5 | 30 0 1"),
    ] {
        let mut g = table(&d);
        let ox = put(&mut g, 0, 1);
        cast(&mut g, name);
        assert_eq!(sum(&g), want);
        assert_eq!(perm(&g, ox).has(INDESTRUCTIBLE), name == "Make a Stand");
        assert_eq!(perm(&g, ox).has(DEATHTOUCH), name == "Rampart Hunter");
        if name == "Mindseeker Oculus" {
            assert_eq!(g.perms.iter().find(|x| x.is(T_PLANESWALKER)).unwrap().loyalty, 4);
        }
    }
    // Any permanent card comes back, not only a creature.
    let mut g = table(&d);
    g.players[0].graveyard = vec![1];
    cast(&mut g, "Restore with Empathy");
    assert_eq!((g.players[0].hand.clone(), g.players[0].life), (vec![1], 34));
}

/// Stolen creatures that die: whoever controlled them gets the trigger, their owner the card.
#[test]
fn a_stolen_creatures_death_trigger_is_the_thiefs() {
    let d = deck();
    for (name, mine) in [("Fearsome Goblin Pair", "P0 Army token 4/4 | 30 0 0"), ("Lake-town Lookout", " | 30 0 1")] {
        let mut g = table(&d);
        let id = put(&mut g, 1, at(name));
        let i = g.idx(id).unwrap();
        g.gain_control(i, 0, state::ControlEnds::Never);
        g.recalc();
        let i = g.idx(id).unwrap();
        g.destroy(i);
        g.run_pending();
        g.sba();
        g.recalc();
        assert_eq!(sum(&g), mine, "{name}");
        assert_eq!(g.players[1].graveyard, [at(name)], "{name}");
    }
}

#[test]
fn what_they_do_when_activated_or_attacking() {
    let d = deck();
    // Pia: X is the artifacts we control (her Thopter).
    let mut g = table(&d);
    let pia = put(&mut g, 0, at("Pia, Determined Rebuilder"));
    lands(&mut g, 0, 6, 'R');
    assert!(activate(&mut g, pia, "+x/+0"));
    assert_eq!(perm(&g, pia).p, 3);
    // Power-up: once only.
    let mut g = table(&d);
    let snake = put(&mut g, 0, at("Serpent Specialist"));
    let base = perm(&g, snake).p;
    lands(&mut g, 0, 9, 'G');
    assert!(activate(&mut g, snake, "two +1/+1"));
    assert!(!activate(&mut g, snake, "two +1/+1"));
    assert_eq!(perm(&g, snake).p, base + 2);
    // Equipment: +2/+2 on what holds it.
    let mut g = table(&d);
    let (daggers, ox) = (put(&mut g, 0, at("Vibranium Energy Daggers")), put(&mut g, 0, 1));
    let i = g.idx(daggers).unwrap();
    g.attach_to(i, ox);
    g.recalc();
    assert_eq!((perm(&g, ox).p, perm(&g, ox).t), (7, 7));
    assert!(perm(&g, daggers).has(INDESTRUCTIBLE));
    // Blessed Ghoul returns from the graveyard for {2}{W/B}.
    let mut g = table(&d);
    g.players[0].graveyard = vec![at("Blessed Ghoul")];
    lands(&mut g, 0, 3, 'B');
    assert_eq!(g.graveyard_activation_cost(0, 0, 0).map(|c| c.total()), Some(3));
    // Screeching Soulbreaker: each opponent loses 1, not only the one attacked.
    let mut g = table(&d);
    put(&mut g, 0, at("Screeching Soulbreaker"));
    g.combat(0);
    let lives: Vec<i32> = g.players.iter().map(|p| p.life).collect();
    assert_eq!(lives[0], 31);
    assert_eq!(lives[1] + lives[2], 60 - 2 - 1, "1 each, and 1 in combat");
    assert!(lives[1] < 30 && lives[2] < 30);
}
