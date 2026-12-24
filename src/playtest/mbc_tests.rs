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

/// Creature `id` is attacking player `at`.
fn attacks(g: &mut Game, id: u32, at: usize) {
    let i = g.idx(id).unwrap();
    g.perms[i].attacking = true;
    g.ext.attack_def.push((id, at as u8));
}

fn toks<'g>(g: &'g Game, p: usize) -> Vec<&'g Perm> {
    g.perms.iter().filter(|x| x.ctrl as usize == p && x.is_token()).collect()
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
    untap(&mut g);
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
    assert!(g.pay(0, &Mana::parse("{1}{G}{G}")), "all of one colour");
    assert!(g.idx(lotus).is_none());
    assert_eq!((g.players[0].exile.clone(), g.players[0].pool), (vec![7], 0));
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

// -------------------------------------------------------- Darkhold Destiny

#[test]
fn penance_stare_kills_a_small_attacker() {
    let big = card("Ox", "{3}{G}", "Creature — Ox", "", Some(("4", "4")));
    let d = deck_and(&["Penance Stare"], vec![big]);
    let mut g = table(&d, 1);
    let [home, small, ox] = [CUB, CUB, 8].map(|c| put(&mut g, 1, c));
    g.active = 1;
    g.players[0].hand = vec![7];
    assert!(!g.cast(0, Src::Hand(0), plain()), "nothing attacks");
    attacks(&mut g, ox, 0);
    assert!(!g.cast(0, Src::Hand(0), plain()), "mana value 4");
    attacks(&mut g, small, 0);
    assert!(g.cast(0, Src::Hand(0), plain()));
    g.run_pending();
    g.sba();
    assert!(g.idx(small).is_none() && g.idx(home).is_some() && g.idx(ox).is_some());
}

#[test]
fn the_darkhold_counts_sins_and_levels_life() {
    let d = deck(&["The Darkhold"]);
    let mut g = table(&d, 2);
    let book = put(&mut g, 0, 7);
    let start = g.players[0].life;
    act(&mut g, book, "sin counter");
    assert_eq!((drawn(&g, 0), g.players[0].life), (1, start - 1));
    untap(&mut g);
    act(&mut g, book, "sin counter");
    assert_eq!((drawn(&g, 0), g.players[0].life), (3, start - 4), "two sins: two cards, then three in hand");
    untap(&mut g);
    g.players[1].life = 9;
    act(&mut g, book, "lowest life total");
    assert_eq!((g.players[0].life, g.players[1].life), (9, 9));
    assert!(perm(&g, book).tapped);
    // Only as a sorcery.
    untap(&mut g);
    g.active = 1;
    let k = ability_of(&g, book, |a| a.text.contains("lowest life total"));
    let i = g.idx(book).unwrap();
    assert!(!g.activate(0, book, k), "{i}");
    let k = ability_of(&g, book, |a| a.text.contains("sin counter"));
    assert!(g.activate(0, book, k), "the first at any time");
}

#[test]
fn hela_makes_zombies_once_a_turn() {
    let d = deck(&["Hela, Mistress of Darkness"]);
    let mut g = table(&d, 2);
    let hela = put(&mut g, 0, 7);
    g.lose_life(1, 3);
    g.run_pending();
    let z = toks(&g, 0);
    assert_eq!(z.len(), 3);
    assert!(z.iter().all(|x| x.tapped && (x.p, x.t) == (2, 2) && x.colors == 1 << 2 && x.subtypes == ["zombie"]));
    g.lose_life(1, 2);
    g.run_pending();
    assert_eq!(toks(&g, 0).len(), 3, "once each turn");
    g.mbc_cleanup();
    g.lose_life(0, 2);
    g.run_pending();
    assert_eq!(toks(&g, 0).len(), 5, "any player's life");
    g.mbc_cleanup();
    g.active = 1;
    g.lose_life(1, 2);
    g.run_pending();
    assert_eq!(toks(&g, 0).len(), 5, "only during your turn");
    // Dark Tutor, from the graveyard only.
    let mut g = table(&d, 2);
    let back = CastOpts { back: true, ..plain() };
    g.players[0].hand = vec![7];
    assert!(!g.cast(0, Src::Hand(0), back));
    g.players[0].hand.clear();
    g.players[0].graveyard = vec![7];
    library(&mut g, 0, &[0, CUB]);
    let start = g.players[0].life;
    assert!(g.cast(0, Src::Graveyard(0), back), "{:?}", g.log);
    g.run_pending();
    g.sba();
    let found = g.players[0].hand.len() + g.players[0].graveyard.len();
    assert_eq!((found, g.players[0].life, g.players[0].exile.clone()), (1, start - 3, vec![7]));
    let _ = hela;
}

#[test]
fn helas_arcanum_kills_the_small_and_saves_one() {
    let big = card("Ox", "{3}{G}", "Creature — Ox", "", Some(("4", "4")));
    let zombie = card("Dead", "{1}{B}", "Creature — Zombie", "", Some(("2", "2")));
    let d = deck_and(&["Hela's Arcanum"], vec![big, zombie]);
    let mut g = table(&d, 2);
    let mine = put(&mut g, 0, CUB);
    let theirs: Vec<u32> = [CUB, CUB, CUB, 8, 9].iter().map(|&c| put(&mut g, 1, c)).collect();
    cast(&mut g, 7, plain());
    let left: Vec<bool> = theirs.iter().map(|&id| g.idx(id).is_some()).collect();
    assert_eq!(left, [false, false, false, true, true], "not power 4, not a Zombie");
    assert!(g.idx(mine).is_none());
    let back = named(&g, 0, CUB);
    assert!(back.len() == 1 && back[0].tapped, "two pawprints brought mine back tapped");
}

#[test]
fn rise_from_the_nether_counts_spells_in_the_graveyard() {
    let d = deck(&["Rise from the Nether"]);
    let mut g = table(&d, 2);
    g.players[0].graveyard = vec![RITE, RITE, CUB, 0];
    g.players[1].graveyard = vec![RITE];
    cast(&mut g, 7, plain());
    let t = toks(&g, 0);
    assert_eq!(t.len(), 2);
    assert!(t.iter().all(|x| (x.p, x.t) == (3, 1) && x.colors == 1 << 2));
}

#[test]
fn magik_transforms_after_two_sacrifices() {
    use super::compile::Phase;
    let d = deck(&["Magik, Illyana Rasputin"]);
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 7);
    library(&mut g, 0, &[0, CUB]);
    phase(&mut g, 0, Phase::Upkeep);
    assert_eq!(g.players[0].playable.len(), 1);
    assert_eq!(g.players[0].exile, [CUB]);
    let one = |g: &mut Game| {
        let c = put(g, 0, CUB);
        let i = g.idx(c).unwrap();
        g.sacrifice(i);
        g.run_pending();
    };
    one(&mut g);
    phase(&mut g, 0, Phase::End);
    assert_eq!(pt(&g, m), (3, 3), "one sacrifice");
    one(&mut g);
    phase(&mut g, 0, Phase::End);
    assert_eq!(pt(&g, m), (4, 4));
    // Darkchild: every card down to a nonland one.
    g.players[0].playable.clear();
    g.players[0].exile.clear();
    library(&mut g, 0, &[CUB, CUB, 1, 0]);
    phase(&mut g, 0, Phase::Upkeep);
    assert_eq!(g.players[0].exile, [0, 1, CUB]);
    assert_eq!(g.players[0].playable.len(), 3);
    let life = g.players[0].life;
    act(&mut g, m, "gains indestructible");
    assert_eq!(g.players[0].life, life - 4);
    assert!(perm(&g, m).has(INDESTRUCTIBLE) && perm(&g, m).tapped);
}

#[test]
fn temple_of_khonshu_wants_a_dimension() {
    let dim = card("Nether", "", "Land — Dimension", "{T}: Add {B}.", None);
    let d = deck_and(&["Temple of Khonshu"], vec![dim]);
    let mut g = table(&d, 0);
    let i = g.enter_card(0, 7, 0, false).unwrap();
    assert!(g.perms[i].tapped);
    put(&mut g, 0, 8);
    let i = g.enter_card(0, 7, 0, false).unwrap();
    assert!(!g.perms[i].tapped);
    g.perms.retain(|x| !x.tapped && x.card.is_some_and(|c| c.1 == 7));
    for (cost, ok) in [("{W}", true), ("{B}", true), ("{G}", false)] {
        assert_eq!(g.can_pay(0, &Mana::parse(cost)), ok, "{cost}");
    }
}
