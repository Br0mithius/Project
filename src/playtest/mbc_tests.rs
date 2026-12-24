//! Cards of the Mystery Booster: Commander Edition (MBC), and of the Nauctis (NAU) and
//! Darkhold Destiny (MDD) previews, against their printed text. The sets aren't in the card
//! pool: these tests read their own files, `sets/*.json`.

use super::league_cards_tests::*;
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

pub(super) fn sets() -> &'static CardDb {
    static DB: std::sync::OnceLock<CardDb> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        CardDb::load_with_sets(&dir.join("cards.json"), &["MBC", "NAU", "MDD"]).unwrap()
    })
}

/// The test deck of `league_cards_tests::deck` (basics 0-4, Cub 5, Rite 6), then the cards
/// `names` from 7, then `more`.
pub(super) fn deck_and(names: &[&str], more: Vec<Card>) -> Prepared {
    let db = sets();
    let mut cards: Vec<Card> = ["Forest", "Plains", "Island", "Swamp", "Mountain"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))));
    cards.push(card("Rite", "{2}", "Sorcery", "You gain 0 life.", None));
    cards.extend(names.iter().map(|n| db.get(n).unwrap_or_else(|| panic!("{n}")).clone()));
    cards.extend(more);
    prep(&cards)
}

#[test]
#[ignore]
fn dump() {
    let db = sets();
    let want = std::env::var("CARDS").unwrap_or_default();
    for c in db.cards.iter().filter(|c| ["MBC", "NAU", "MDD"].contains(&c.set.as_str())) {
        if !want.is_empty() && !want.split('|').any(|w| c.name.contains(w)) {
            continue;
        }
        let p = crate::abilities::parse(c);
        println!("=== {} {} {}", c.name, c.mana_cost, c.type_line);
        println!("{}", c.oracle_text);
        println!("  kw {:?}", p.keywords);
        println!("  UNPARSED {:?}", p.unparsed);
        let s = compile(c);
        let mut face = Some(&s.abilities);
        let mut back = s.back.as_ref();
        while let Some(f) = face {
            for a in f {
                println!("  - {:?} | cond {:?} opt {} once {} 1/t {}\n      {:?}\n      {:?}", a.trig, a.cond, a.optional, a.once, a.once_per_turn, a.effects, a.text);
            }
            face = back.take().map(|b| { println!("  BACK"); &b.abilities });
        }
    }
}

fn plain() -> CastOpts {
    CastOpts::default()
}

/// The test deck of these cards.
fn deck(names: &[&str]) -> Prepared {
    deck_and(names, Vec::new())
}

fn phase(g: &mut Game, p: usize, phase: super::compile::Phase) {
    g.phase_triggers(p, phase);
    g.run_pending();
    g.sba();
}

/// The top of the library last.
fn library(g: &mut Game, p: usize, cards: &[u16]) {
    g.players[p].library = cards.to_vec().into();
}

fn named<'g>(g: &'g Game, p: usize, idx: u16) -> Vec<&'g Perm> {
    g.perms.iter().filter(|x| x.ctrl as usize == p && x.card.is_some_and(|c| c.1 == idx)).collect()
}

// ---------------------------------------------------------------- Nauctis

#[test]
fn calmwater_mentor_finds_two_small_creatures() {
    let big = card("Ox", "{3}{G}", "Creature — Ox", "", Some(("3", "3")));
    let d = deck_and(&["Calmwater Mentor"], vec![big]);
    let mut g = table(&d, 2);
    library(&mut g, 0, &[CUB, 8, RITE, CUB, 0]);
    cast(&mut g, 7, plain());
    assert_eq!(g.players[0].hand, [CUB, CUB], "not the 3/3, the spell or the land");
    assert_eq!(g.players[0].library.len(), 3);
    // One there: one found.
    let mut g = table(&d, 2);
    library(&mut g, 0, &[8, CUB, 0]);
    cast(&mut g, 7, plain());
    assert_eq!(g.players[0].hand, [CUB]);
}

#[test]
fn salinae_counts_blue_mana_symbols_and_copies_as_fish() {
    let more = vec![
        card("Blue", "{1}{U}{U}", "Creature — Bear", "", Some(("2", "2"))),
        card("Hybrid", "{U/B}", "Enchantment", "", None),
        card("Rock", "{3}", "Artifact", "When Rock enters, you gain 2 life.", None),
        card("Hero", "{1}{G}", "Legendary Creature — Bear", "Trample", Some(("4", "4"))),
    ];
    let d = deck_and(&["Salinae, the Ocean Mother"], more);
    let mut g = table(&d, 4);
    let cost = |g: &mut Game| {
        g.players[0].hand = vec![7];
        g.cast_cost(0, Src::Hand(0), plain()).unwrap().total()
    };
    assert_eq!(cost(&mut g), 8);
    put(&mut g, 0, 8);
    assert_eq!(cost(&mut g), 6);
    put(&mut g, 0, 9);
    assert_eq!(cost(&mut g), 5, "a hybrid symbol counts");
    put(&mut g, 1, 8);
    assert_eq!(cost(&mut g), 5, "not an opponent's");
    for _ in 0..4 {
        put(&mut g, 0, 8);
    }
    assert_eq!(cost(&mut g), 2, "{{U}}{{U}} stays");
    g.players[0].hand.clear();

    let mut g = table(&d, 4);
    let s = put(&mut g, 0, 7);
    assert_eq!(pt(&g, s), (5, 7));
    assert!(perm(&g, s).has(TRAMPLE));
    cast(&mut g, 10, plain());
    let rocks = named(&g, 0, 10);
    assert_eq!(rocks.len(), 2);
    let fish = rocks.iter().find(|x| x.is_token()).unwrap();
    assert!(fish.is_creature() && fish.is(T_ARTIFACT) && fish.subtypes.contains(&"fish".to_string()));
    assert_eq!((fish.p, fish.t, life(&g, 0)), (1, 1, 4), "both enter");
    assert!(!rocks.iter().find(|x| !x.is_token()).unwrap().is_creature());
    cast(&mut g, CUB, plain());
    let cubs = named(&g, 0, CUB);
    let fish = cubs.iter().find(|x| x.is_token()).unwrap();
    assert_eq!((cubs.len(), fish.p, fish.t), (2, 1, 1));
    assert!(fish.subtypes.contains(&"bear".to_string()) && fish.subtypes.contains(&"fish".to_string()));
    // Not a sorcery, nor an opponent's spell.
    let n = g.perms.len();
    cast(&mut g, RITE, plain());
    assert_eq!(g.perms.len(), n);
    // A legend and its copy: one is kept.
    cast(&mut g, 11, plain());
    assert_eq!(named(&g, 0, 11).len(), 1);
}

#[test]
fn tecton_costs_less_for_permanent_cards_and_draws_for_sacrifices() {
    let d = deck(&["Tecton, Malignant Ruin"]);
    let mut g = table(&d, 0);
    g.players[0].hand = vec![7];
    g.players[0].graveyard = vec![CUB, 0, RITE, RITE];
    assert_eq!(g.cast_cost(0, Src::Hand(0), plain()).unwrap().total(), 6, "a creature and a land, not the sorceries");
    g.players[0].graveyard = vec![CUB; 9];
    assert_eq!(g.cast_cost(0, Src::Hand(0), plain()).unwrap().total(), 2);
    g.players[1].graveyard = vec![CUB; 9];
    g.players[0].graveyard.clear();
    assert_eq!(g.cast_cost(0, Src::Hand(0), plain()).unwrap().total(), 8);
    let t = put(&mut g, 0, 7);
    assert!(perm(&g, t).has(MENACE) && perm(&g, t).has(DEATHTOUCH));
    let cub = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    for (id, n) in [(cub, 1), (theirs, 1), (t, 1)] {
        let i = g.idx(id).unwrap();
        g.sacrifice(i);
        g.run_pending();
        assert_eq!(drawn(&g, 0), n);
    }
}

#[test]
fn goramou_brings_a_discarded_land_back_tapped() {
    let d = deck(&["Goramou the Coral-Taken"]);
    let mut g = table(&d, 1);
    cast(&mut g, 7, plain());
    let blood = g.perms.iter().filter(|x| x.tok == Tok::Blood).count();
    assert_eq!(blood, 1);
    let lands = g.perms.iter().filter(|x| x.is(T_LAND)).count();
    // Not a creature card.
    g.players[0].hand = vec![CUB];
    g.discard(0);
    g.run_pending();
    assert_eq!(g.players[0].graveyard, [CUB]);
    g.players[0].hand = vec![0];
    g.discard(0);
    g.run_pending();
    assert_eq!((g.players[0].graveyard.clone(), g.players[0].exile.clone()), (vec![CUB], vec![0]));
    phase(&mut g, 0, super::compile::Phase::End);
    assert_eq!(g.perms.iter().filter(|x| x.is(T_LAND)).count(), lands + 1);
    assert!(g.perms.last().unwrap().tapped);
    assert!(g.players[0].exile.is_empty());
    // An opponent's discard isn't yours.
    g.players[1].hand = vec![0];
    g.discard(1);
    g.run_pending();
    assert!(g.players[1].exile.is_empty() && g.players[0].exile.is_empty());
}

#[test]
fn abyssal_lotus_needs_eight_permanent_cards() {
    let d = deck(&["Abyssal Lotus"]);
    let mut g = table(&d, 0);
    let lotus = {
        let i = g.enter_card(0, 7, 0, false).unwrap();
        g.perms[i].id
    };
    assert!(perm(&g, lotus).tapped);
    let i = g.idx(lotus).unwrap();
    g.perms[i].tapped = false;
    let k = ability_of(&g, lotus, |a| a.text.contains("add three mana"));
    g.players[0].graveyard = vec![CUB, CUB, CUB, CUB, 0, 0, 0, RITE, RITE];
    assert!(g.activation_cost(0, i, k).is_none(), "seven permanent cards");
    assert_eq!(g.mana_available(0), 0);
    g.players[0].graveyard.push(0);
    assert_eq!(g.mana_available(0), 3, "a source of three mana for the bots");
    act(&mut g, lotus, "add three mana");
    assert!(g.idx(lotus).is_none());
    assert_eq!((g.players[0].exile.clone(), g.players[0].pool), (vec![7], 3));
}

#[test]
fn shimmering_citadel_draws_two_once() {
    let d = deck(&["Shimmering Citadel"]);
    let mut g = table(&d, 2);
    let c = {
        let i = g.enter_card(0, 7, 0, false).unwrap();
        g.perms[i].id
    };
    assert!(perm(&g, c).tapped);
    let i = g.idx(c).unwrap();
    g.perms[i].tapped = false;
    act(&mut g, c, "you draw two cards");
    assert_eq!((drawn(&g, 0), life(&g, 0)), (2, 1));
    assert!(perm(&g, c).tapped && perm(&g, c).other_counters == 1);
    untap(&mut g);
    let k = ability_of(&g, c, |a| a.text.contains("you draw two cards"));
    let i = g.idx(c).unwrap();
    assert!(g.activation_cost(0, i, k).is_none(), "exhausted");
    // It taps for white or blue.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let i = g.idx(g.perms[0].id).unwrap();
    g.perms[i].tapped = false;
    for (cost, ok) in [("{W}", true), ("{U}", true), ("{B}", false)] {
        assert_eq!(g.can_pay(0, &Mana::parse(cost)), ok, "{cost}");
    }
}
