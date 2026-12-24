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
        // (A set that has joined the league is there already.)
        let mut codes = vec!["MBC", "NAU", "MDD"];
        codes.retain(|c| crate::sets::known(&dir).iter().any(|s| s.code == *c));
        CardDb::load_with_sets(&dir.join("cards.json"), &codes).unwrap()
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
    let made: Vec<Card> = serde_json::from_str(include_str!("mbc_made.json")).unwrap();
    let want = std::env::var("CARDS").unwrap_or_default();
    for c in db.cards.iter().filter(|c| ["MBC", "NAU", "MDD"].contains(&c.set.as_str())).chain(&made) {
        if !want.is_empty() && !want.split('|').any(|w| c.name.contains(w)) {
            continue;
        }
        let p = crate::abilities::parse(c);
        println!("=== {} {} {}", c.name, c.mana_cost, c.type_line);
        println!("{}", c.oracle_text);
        println!("  kw {:?}", p.keywords);
        println!("  UNPARSED {:?}", p.unparsed);
        let s = compile(c);
        for a in &s.abilities {
            println!("  targets: {:?}", super::compile::announce_slots_or_gap(a).map(|v| v.len()));
        }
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
    // Two lands at once: one trigger, one land. A creature card alone: none.
    g.players[0].graveyard.clear();
    g.players[0].hand = vec![0, 1];
    g.discard(0);
    g.discard(0);
    assert_eq!(g.pending.len(), 1, "one or more");
    g.run_pending();
    assert_eq!((g.players[0].graveyard.len(), g.players[0].exile.len()), (1, 1));
    g.players[0].exile.clear();
    g.players[0].hand = vec![CUB];
    g.discard(0);
    assert!(g.pending.is_empty(), "not a land");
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

// ------------------------------------------ Mystery Booster: Commander Edition

fn hand_names(g: &Game, p: usize) -> Vec<String> {
    let pl = &g.players[p];
    pl.hand.iter().map(|&c| pl.cards[c as usize].name.clone()).collect()
}

/// Permanents of player `p` that are the card or a token of it.
fn called<'g>(g: &'g Game, p: usize, name: &str) -> Vec<&'g Perm> {
    g.perms.iter().filter(|x| x.ctrl as usize == p && x.card.is_some_and(|r| g.card(r).name == name)).collect()
}

fn loyalty(g: &mut Game, id: u32, n: i16) {
    let i = g.idx(id).unwrap();
    g.perms[i].loyalty = n;
    g.perms[i].loyalty_turn = 0;
    g.players[0].loyalty_turn = false;
}

/// A combat of player 0's: these attack player 1 (who blocks as a bot does), nobody else.
#[track_caller]
fn swing(g: &mut Game, ids: &[u32]) {
    for x in g.perms.iter_mut().filter(|x| x.ctrl == 0 && x.is_creature()) {
        x.tapped = !ids.contains(&x.id);
        x.sick = false;
        x.attacked_turn = false;
    }
    g.combat(0);
    let went = ids.iter().all(|&id| g.idx(id).is_none_or(|i| g.perms[i].attacked_turn));
    assert!(went, "not all attacked: {:?}", g.log);
}

fn gone(g: &mut Game, id: u32) {
    let i = g.idx(id).unwrap();
    g.sacrifice(i);
    g.run_pending();
    g.sba();
}

#[test]
fn ruby_collector_conjures_once_for_three_attackers() {
    let d = deck(&["Ruby Collector"]);
    let mut g = table(&d, 1);
    let r = put(&mut g, 0, 7);
    let cubs = [CUB; 2].map(|c| put(&mut g, 0, c));
    let ids = [r, cubs[0], cubs[1]];
    for &id in &ids {
        let i = g.idx(id).unwrap();
        g.perms[i].sick = false;
    }
    swing(&mut g, &ids[..2]);
    assert!(hand_names(&g, 0).is_empty(), "two attackers");
    for &id in &ids {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = false;
    }
    swing(&mut g, &ids);
    assert_eq!(hand_names(&g, 0), ["Mox Ruby"]);
    for &id in &ids {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = false;
    }
    swing(&mut g, &ids);
    assert_eq!(hand_names(&g, 0).len(), 1, "only once");
    act(&mut g, r, "+1/+0");
    assert_eq!((pt(&g, r), pt(&g, cubs[0])), ((2, 1), (3, 2)));
    // The Mox makes red.
    let mut g = table(&d, 0);
    let c = g.made_own(0, "Mox Ruby").unwrap();
    cast(&mut g, c, plain());
    assert!(g.can_pay(0, &Mana::parse("{R}")) && !g.can_pay(0, &Mana::parse("{G}")));
}

#[test]
fn emerald_collector_conjures_at_the_third_card() {
    let d = deck(&["Emerald Collector"]);
    let mut g = table(&d, 1);
    let e = put(&mut g, 0, 7);
    library(&mut g, 0, &[0; 9]);
    g.draw(0, 2);
    g.run_pending();
    assert_eq!(g.players[0].hand.len(), 2);
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(hand_names(&g, 0).last().unwrap(), "Mox Emerald");
    g.draw(0, 1);
    g.players[0].drawn_this_turn = 2;
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(hand_names(&g, 0).iter().filter(|n| *n == "Mox Emerald").count(), 1);
    let n = g.players[0].hand.len();
    swing(&mut g, &[e]);
    assert_eq!(g.players[0].hand.len(), n + 1);
    act(&mut g, e, "base power and toughness 4/4");
    assert_eq!(pt(&g, e), (4, 4));
}

#[test]
fn oracle_of_the_alpha_conjures_the_power_nine() {
    let d = deck(&["Oracle of the Alpha"]);
    let mut g = table(&d, 1);
    library(&mut g, 0, &[0; 5]);
    cast(&mut g, 7, plain());
    let pl = &g.players[0];
    let mut names: Vec<&str> = pl.library.iter().filter(|&&c| c != 0).map(|&c| pl.cards[c as usize].name.as_str()).collect();
    names.sort_unstable();
    let nine = ["Ancestral Recall", "Black Lotus", "Mox Emerald", "Mox Jet", "Mox Pearl", "Mox Ruby", "Mox Sapphire", "Time Walk", "Timetwister"];
    assert_eq!((names, pl.library.len()), (nine.to_vec(), 14));
    // What they do.
    let made = |n: &str| g.made_own(0, n).unwrap();
    let (recall, walk, twister, lotus) = (made("Ancestral Recall"), made("Time Walk"), made("Timetwister"), made("Black Lotus"));
    untap(&mut g);
    cast(&mut g, recall, plain());
    assert_eq!(g.players[0].hand.len(), 3);
    untap(&mut g);
    cast(&mut g, walk, plain());
    assert_eq!(g.players[0].extra_turns, 1);
    untap(&mut g);
    g.players[1].hand = vec![0, 0];
    library(&mut g, 1, &[1; 9]);
    let all = g.players[0].library.len() + g.players[0].hand.len() + g.players[0].graveyard.len();
    cast(&mut g, twister, plain());
    assert_eq!((g.players[0].hand.len(), g.players[1].hand.len()), (7, 7));
    assert_eq!((g.players[0].graveyard.clone(), g.players[0].library.len()), (vec![twister], all - 7));
    let mut g = table(&d, 0);
    cast(&mut g, lotus, plain());
    assert_eq!(g.mana_available(0), 3);
    assert!(!g.can_pay(0, &Mana::parse("{G}{U}")) && g.pay(0, &Mana::parse("{U}{U}{U}")));
    assert_eq!((g.perms.len(), g.players[0].graveyard.clone()), (0, vec![lotus]));
}

#[test]
fn pearl_and_jet_collectors_look_at_the_second_main_phase() {
    use super::compile::Phase;
    let d = deck(&["Pearl Collector", "Jet Collector"]);
    let mut g = table(&d, 2);
    let p = put(&mut g, 0, 7);
    let j = put(&mut g, 0, 8);
    g.gain_life(0, 3);
    g.players[0].graveyard = vec![RITE, RITE, RITE];
    phase(&mut g, 0, Phase::SecondMain);
    assert!(hand_names(&g, 0).is_empty());
    g.gain_life(0, 1);
    g.players[0].graveyard = vec![RITE, RITE, CUB, 8];
    phase(&mut g, 0, Phase::Main);
    assert!(hand_names(&g, 0).is_empty(), "not the first main phase");
    phase(&mut g, 0, Phase::SecondMain);
    let mut got = hand_names(&g, 0);
    got.sort();
    assert_eq!(got, ["Mox Jet", "Mox Pearl"]);
    phase(&mut g, 0, Phase::SecondMain);
    assert_eq!(g.players[0].hand.len(), 2, "each only once");
    // Lifelink for good, even after another cast.
    act(&mut g, p, "perpetually gains lifelink");
    let who = perm(&g, j);
    assert!(who.has(LIFELINK));
    let i = g.idx(j).unwrap();
    g.leave(i, state::Zone::Hand, false);
    g.players[0].hand = vec![];
    untap(&mut g);
    cast(&mut g, 8, plain());
    assert!(called(&g, 0, "Jet Collector")[0].has(LIFELINK));
    // {X}{B}: the Cub, X = 2, with a finality counter.
    untap(&mut g);
    let j = called(&g, 0, "Jet Collector")[0].id;
    g.players[0].graveyard = vec![CUB, RITE];
    act(&mut g, j, "mana value x");
    let back = named(&g, 0, CUB);
    assert_eq!(back.len(), 1);
    assert!(back[0].finality);
}

#[test]
fn sapphire_collector_conjures_and_gives_flashback() {
    let d = deck(&["Sapphire Collector"]);
    let mut g = table(&d, 3);
    let s = put(&mut g, 0, 7);
    cast(&mut g, RITE, plain());
    assert!(hand_names(&g, 0).is_empty());
    assert_eq!(pt(&g, s), (4, 4), "prowess");
    cast(&mut g, RITE, plain());
    assert_eq!(hand_names(&g, 0), ["Mox Sapphire"]);
    g.players[0].hand.clear();
    act(&mut g, s, "gains flashback");
    let k = g.players[0].graveyard.iter().position(|&c| c == RITE).unwrap();
    let mana = g.mana_available(0);
    assert!(g.cast(0, Src::Graveyard(k), plain()), "{:?}", g.log);
    g.run_pending();
    assert_eq!((g.players[0].exile.clone(), g.mana_available(0)), (vec![RITE], mana - 2));
}

#[test]
fn perforator_crocodile_wounds_every_opposing_creature() {
    let big = card("Ox", "{3}{G}", "Creature — Ox", "", Some(("4", "4")));
    let d = deck_and(&["Perforator Crocodile"], vec![big]);
    let mut g = table(&d, 2);
    let mine = put(&mut g, 0, CUB);
    let small = put(&mut g, 1, CUB);
    let ox = put(&mut g, 1, 8);
    untap(&mut g);
    for _ in 0..3 {
        put(&mut g, 0, 3);
    }
    cast(&mut g, 7, plain());
    assert!(g.idx(small).is_none());
    assert_eq!((pt(&g, ox), pt(&g, mine)), ((2, 2), (2, 2)));
    let w = called(&g, 0, "Stab Wound");
    assert_eq!((w.len(), w[0].attached), (1, Some(ox)));
    let before = g.players[1].life;
    phase(&mut g, 1, super::compile::Phase::Upkeep);
    assert_eq!(g.players[1].life, before - 2);
}

#[test]
fn overcooked_makes_food_or_a_food_fight() {
    use super::compile::Phase;
    let d = deck(&["Overcooked"]);
    let mut g = table(&d, 2);
    let o = put(&mut g, 0, 7);
    g.gain_life(0, 3);
    assert_eq!(life(&g, 0), 0, "nobody gains life");
    for x in 0..g.perms.len() {
        g.perms[x].entered_turn = false;
    }
    phase(&mut g, 0, Phase::End);
    let food = g.perms.iter().filter(|x| x.tok == Tok::Food).count();
    assert_eq!((food, called(&g, 0, "Food Fight").len()), (1, 0));
    // (The Food entered this turn; a land doesn't count.)
    g.enter_card(0, 0, 0, false);
    phase(&mut g, 0, Phase::End);
    assert_eq!(called(&g, 0, "Food Fight").len(), 0);
    put(&mut g, 0, CUB);
    let n = g.perms.len();
    g.perms[n - 1].entered_turn = true;
    phase(&mut g, 0, Phase::End);
    assert_eq!(called(&g, 0, "Food Fight").len(), 1);
    // {2}, sacrifice an artifact: 1 plus one Food Fight.
    let f = called(&g, 0, "Food Fight")[0].id;
    let before = g.players[1].life;
    act(&mut g, f, "deals damage to any target");
    assert_eq!(g.players[1].life, before - 2);
    let _ = o;
}

#[test]
fn case_of_the_lost_witness_conjures_fblthps_and_is_solved() {
    use super::compile::Phase;
    let d = deck(&["Case of the Lost Witness"]);
    let mut g = table(&d, 3);
    let had = g.players[0].library.len();
    cast(&mut g, 7, plain());
    let f = g.made_own(0, "Fblthp, the Lost").unwrap();
    let all = g.players[0].library.len() + g.players[0].hand.len();
    assert_eq!((all, g.players[0].hand.len()), (had + 4, 1));
    // Cast from the hand: one card.
    g.players[0].hand.clear();
    library(&mut g, 0, &[0; 6]);
    cast(&mut g, f, plain());
    assert_eq!(g.players[0].hand.len(), 1);
    // Not solved yet: nothing from the library.
    library(&mut g, 0, &[0, 0, 0, f]);
    assert!(!g.can_cast(0, Src::Top, plain()));
    phase(&mut g, 0, Phase::End);
    assert!(g.can_cast(0, Src::Top, plain()), "solved");
    let old = called(&g, 0, "Fblthp, the Lost")[0].id;
    gone(&mut g, old);
    let n = g.players[0].hand.len();
    assert!(g.cast(0, Src::Top, plain()));
    g.run_pending();
    assert_eq!(g.players[0].hand.len(), n + 2, "cast from the library: two cards");
}

#[test]
fn euru_forages_for_a_chitterspitter() {
    let d = deck(&["Euru, Acorn Scrounger"]);
    let mut g = table(&d, 2);
    g.players[0].graveyard = vec![RITE, RITE];
    cast(&mut g, 7, plain());
    assert_eq!(called(&g, 0, "Chitterspitter").len(), 0, "two cards and no Food");
    let e = called(&g, 0, "Euru, Acorn Scrounger")[0].id;
    gone(&mut g, e);
    g.players[0].graveyard = vec![RITE, RITE, RITE];
    untap(&mut g);
    cast(&mut g, 7, plain());
    let c = called(&g, 0, "Chitterspitter");
    assert_eq!((c.len(), g.players[0].exile.len()), (1, 3));
    let c = c[0].id;
    untap(&mut g);
    act(&mut g, c, "squirrel creature token");
    let e = called(&g, 0, "Euru, Acorn Scrounger")[0].id;
    assert_eq!(pt(&g, e), (3, 3));
    // A Food to sacrifice for an acorn counter: Squirrels get bigger.
    g.make_item(0, "food");
    let i = g.idx(e).unwrap();
    g.perms[i].sick = false;
    swing(&mut g, &[e]);
    assert_eq!((pt(&g, e), perm(&g, c).other_counters), ((4, 4), 1), "{:?}", g.log);
}

#[test]
fn walkers_make_tokens_of_named_cards() {
    let d = deck(&["Worzel, the Protector", "Dyfed, the Guiding Hand", "Thomil, the Destroyer", "Greensleeves", "Arzakon", "Feroz, Ulgrotha's Warden"]);
    // Worzel.
    let mut g = table(&d, 1);
    let w = put(&mut g, 0, 7);
    loyalty(&mut g, w, 4);
    act(&mut g, w, "white cat");
    let cat = called(&g, 0, "Cat")[0];
    assert_eq!((cat.p, cat.t, cat.colors, cat.is_token()), (1, 1, 1, true));
    let cat = cat.id;
    let i = g.idx(cat).unwrap();
    g.perms[i].sick = false;
    act(&mut g, cat, "loyalty counter on each planeswalker");
    assert_eq!(perm(&g, w).loyalty, 5);
    loyalty(&mut g, w, 9);
    act(&mut g, w, "scryb sprites");
    let s = called(&g, 0, "Scryb Sprites");
    assert_eq!(s.len(), 10);
    assert!(s.iter().all(|x| (x.p, x.t) == (1, 1) && x.has(FLYING)));
    library(&mut g, 0, &[1, 0, 0, 1, 0, 0, 0]);
    loyalty(&mut g, w, 4);
    act(&mut g, w, "look at the top six");
    assert_eq!((g.players[0].hand.clone(), g.players[0].library.len()), (vec![1], 6), "a basic Plains");
    // Dyfed.
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 8);
    loyalty(&mut g, w, 4);
    act(&mut g, w, "powerstone");
    let ps: Vec<u32> = called(&g, 0, "Powerstone").iter().map(|x| x.id).collect();
    assert_eq!((ps.len(), ps.iter().all(|&p| perm(&g, p).tapped)), (2, true));
    loyalty(&mut g, w, 5);
    act(&mut g, w, "untap x target artifacts");
    assert!(ps.iter().all(|&p| !perm(&g, p).tapped));
    assert_eq!(perm(&g, w).loyalty, 3);
    g.players[0].hand = vec![CUB];
    assert!(!g.can_cast(0, Src::Hand(0), plain()), "not for a nonartifact spell");
    loyalty(&mut g, w, 6);
    let lotus = g.made_own(0, "Black Lotus").unwrap();
    library(&mut g, 0, &[0, lotus, CUB]);
    act(&mut g, w, "artifact card");
    assert_eq!(called(&g, 0, "Black Lotus").len(), 1);
    // Thomil.
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 9);
    loyalty(&mut g, w, 4);
    act(&mut g, w, "zombie");
    assert_eq!(toks(&g, 0).iter().map(|x| (x.p, x.t)).collect::<Vec<_>>(), [(2, 2)]);
    loyalty(&mut g, w, 5);
    act(&mut g, w, "lord of the pit");
    let l = called(&g, 0, "Lord of the Pit")[0];
    assert!((l.p, l.t) == (7, 7) && l.has(FLYING) && l.has(TRAMPLE));
    let l = l.id;
    let before = g.players[0].life;
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!((toks(&g, 0).len(), g.players[0].life), (1, before), "the Zombie");
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!((g.idx(l).is_some(), g.players[0].life), (true, before - 7));
    // A creature for three mana when it casts something.
    let w = put(&mut g, 0, 9);
    gone(&mut g, l);
    put(&mut g, 0, CUB);
    loyalty(&mut g, w, 4);
    g.players[0].hand = vec![RITE];
    act(&mut g, w, "you may sacrifice a creature");
    assert_eq!((named(&g, 0, CUB).len(), g.players[0].pool), (0, 3));
    // Greensleeves.
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 10);
    loyalty(&mut g, w, 5);
    act(&mut g, w, "giant badger");
    let b = called(&g, 0, "Giant Badger")[0].id;
    assert_eq!(pt(&g, b), (2, 2));
    library(&mut g, 0, &[0, CUB, RITE, 0]);
    loyalty(&mut g, w, 5);
    act(&mut g, w, "mill three");
    let mut hand = g.players[0].hand.clone();
    hand.sort_unstable();
    assert_eq!((hand, g.players[0].graveyard.clone()), (vec![0, CUB], vec![RITE]));
    loyalty(&mut g, w, 8);
    act(&mut g, w, "8/8");
    assert!(pt(&g, b) == (8, 8) && perm(&g, b).has(TRAMPLE));
    // Arzakon.
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 11);
    loyalty(&mut g, w, 4);
    let before = g.players[1].life;
    act(&mut g, w, "3 damage");
    assert_eq!(g.players[1].life, before - 3);
    loyalty(&mut g, w, 4);
    act(&mut g, w, "black lotus");
    assert!(called(&g, 0, "Black Lotus")[0].is_token());
    loyalty(&mut g, w, 7);
    g.players[1].hand = vec![0];
    library(&mut g, 0, &[0; 8]);
    library(&mut g, 1, &[0; 8]);
    act(&mut g, w, "shuffles their hand");
    assert_eq!((g.players[0].hand.len(), g.players[1].hand.len()), (7, 7));
    // Feroz.
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 12);
    loyalty(&mut g, w, 5);
    act(&mut g, w, "bird");
    assert!(toks(&g, 0).len() == 2 && toks(&g, 0).iter().all(|x| x.has(FLYING) && (x.p, x.t) == (1, 1)));
    loyalty(&mut g, w, 5);
    g.players[0].hand = vec![CUB, RITE];
    library(&mut g, 0, &[RITE]);
    act(&mut g, w, "mana value 4 or less");
    assert_eq!((named(&g, 0, CUB).len(), g.players[0].hand.clone()), (1, vec![RITE, RITE]));
    loyalty(&mut g, w, 7);
    act(&mut g, w, "ban token");
    g.players[1].hand = vec![CUB, RITE];
    assert_eq!(g.cast_cost(1, Src::Hand(0), plain()).unwrap().total(), 4);
    assert_eq!(g.cast_cost(1, Src::Hand(1), plain()).unwrap().total(), 2);
}

#[test]
fn balefang_gives_a_goaded_angel() {
    let d = deck(&["Balefang the Unslayable"]);
    let mut g = table(&d, 2);
    cast(&mut g, 7, plain());
    let a = called(&g, 1, "Baneslayer Angel")[0];
    assert!((a.p, a.t) == (5, 5) && a.tapped && a.goad == 1 && a.is_token());
    let (a, b) = (a.id, called(&g, 0, "Balefang the Unslayable")[0].id);
    g.gain_life(0, 5);
    assert_eq!(life(&g, 0), 0);
    g.mbc_turn(0);
    assert_eq!(perm(&g, a).goad, 1);
    let (i, j) = (g.idx(a).unwrap(), g.idx(b).unwrap());
    g.perms[i].tapped = false;
    assert!(!g.can_block(i, j), "protection from Angels");
    assert!(!g.can_block(j, i), "protection from Dragons");
}

/// "Goaded for the rest of the game": the goad outlasts its player's turns.
#[test]
fn the_angel_stays_goaded() {
    let d = deck(&["Balefang the Unslayable"]);
    let mut g = table(&d, 2);
    cast(&mut g, 7, plain());
    let a = called(&g, 1, "Baneslayer Angel")[0].id;
    let c = put(&mut g, 1, CUB);
    let i = g.idx(c).unwrap();
    g.perms[i].goad = 1;
    for p in 0..2 {
        library(&mut g, p, &[0; 30]);
    }
    g.take_turn(0, false);
    assert_eq!((perm(&g, a).goad, perm(&g, c).goad), (1, 0), "an ordinary goad ends with your next turn");
}

/// Protection from Dragons: their damage is prevented, targeted or not (CR 702.16e), in a
/// fight and in combat too.
#[test]
fn protection_from_a_type_stops_its_damage() {
    let more = vec![
        card("Burner", "{1}", "Creature — Dragon", "When Burner enters, it deals 3 damage to each other creature.", Some(("2", "9"))),
        card("Imp", "{1}", "Creature — Goblin", "When Imp enters, it deals 3 damage to each other creature.", Some(("2", "9"))),
        card("Brawl", "{1}", "Sorcery", "Target creature you control fights target creature you don't control.", None),
    ];
    let d = deck_and(&["Balefang the Unslayable"], more);
    let angel = |g: &mut Game| {
        put(g, 0, 7);
        g.run_pending();
        called(g, 1, "Baneslayer Angel")[0].id
    };
    for (idx, hurt) in [(8, 0), (9, 3)] {
        let mut g = table(&d, 0);
        let a = angel(&mut g);
        g.enter_card(0, idx, 0, false).unwrap();
        g.run_pending();
        assert_eq!(perm(&g, a).damage, hurt, "{idx}");
    }
    // A fight, and combat: an attacking Dragon blocked by the Angel.
    for (idx, hurt) in [(8, 0), (9, 2)] {
        let mut g = table(&d, 0);
        let a = angel(&mut g);
        let b = put(&mut g, 0, idx);
        for x in g.perms.iter_mut() {
            x.damage = 0;
        }
        g.damage_steps(0, &[1], &[super::combat::Attack { attacker: b, def: super::combat::Def::Player(1), blockers: vec![a], blocked: true }]);
        assert_eq!((perm(&g, a).damage, perm(&g, b).damage), (hurt, 5), "{idx} in combat");
    }
    for (idx, hurt) in [(8, 0), (9, 2)] {
        let mut g = table(&d, 0);
        let a = angel(&mut g);
        let balefang = called(&g, 0, "Balefang the Unslayable")[0].id;
        gone(&mut g, balefang);
        let b = put(&mut g, 0, idx);
        for x in g.perms.iter_mut() {
            x.damage = 0;
        }
        for _ in 0..2 {
            put(&mut g, 0, 0);
        }
        cast(&mut g, 10, plain());
        assert_eq!((perm(&g, a).damage, perm(&g, b).damage), (hurt, 5), "{idx} fights");
    }
}

#[test]
fn nivea_becomes_akroma() {
    let d = deck(&["Nivea, Beloved Battlemage"]);
    let mut g = table(&d, 3);
    let n = put(&mut g, 0, 7);
    act(&mut g, n, "akroma");
    assert!(g.idx(n).is_none());
    let a = called(&g, 0, "Akroma, Angel of Wrath")[0];
    assert!((a.p, a.t) == (6, 6) && a.has(FLYING) && a.has(FIRST_STRIKE) && a.has(VIGILANCE) && a.has(TRAMPLE) && a.has(HASTE));
    assert_eq!(a.protection & 0b01100, 0b01100, "from black and from red");
}

/// A creature of these types, 2/2.
fn bear(name: &str, cost: &str, types: &str) -> Card {
    card(name, cost, types, "", Some(("2", "2")))
}

fn power(g: &mut Game, id: u32, p: i16, t: i16) {
    let i = g.idx(id).unwrap();
    (g.perms[i].base_p, g.perms[i].base_t) = (p, t);
    g.recalc();
}

fn counters(g: &Game, id: u32) -> i16 {
    perm(g, id).counters
}

#[test]
fn shadow_blocks_only_shadow() {
    let more = vec![bear("Sneak", "{B}", "Creature — Rat Ninja"), bear("Hood", "{B}", "Creature — Human Rogue")];
    let d = deck_and(&["Boss Uramon, Shadow's Reach", "Lyna, Veil of Vengeance"], more);
    let mut g = table(&d, 6);
    let (b, l) = (put(&mut g, 0, 7), put(&mut g, 0, 8));
    let (cub, theirs) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
    let i = |g: &Game, id: u32| g.idx(id).unwrap();
    assert!(!g.can_block(i(&g, theirs), i(&g, b)) && !g.can_block(i(&g, b), i(&g, theirs)));
    assert!(g.can_block(i(&g, l), i(&g, b)) && g.can_block(i(&g, theirs), i(&g, cub)));
    // Lyna gives it to another creature, for good.
    act(&mut g, l, "shadow counter");
    let got: Vec<u32> = [b, cub, theirs].into_iter().filter(|&x| perm(&g, x).other_counters == 1).collect();
    assert_eq!(got, [cub], "the one of yours that hasn't it");
    assert!(!g.can_block(i(&g, theirs), i(&g, cub)));
    // The two Rogues and Ninjas with it: one Rat Rogue, and a card for each with shadow.
    let (s, h) = (put(&mut g, 0, 9), put(&mut g, 0, 10));
    library(&mut g, 0, &[0; 9]);
    let before = life(&g, 1);
    kill(&mut g, theirs);
    swing(&mut g, &[b, l, cub, s, h]);
    assert_eq!(life(&g, 1), before - 10);
    assert_eq!(toks(&g, 0).iter().map(|x| (x.p, x.t, x.subtypes.clone())).collect::<Vec<_>>(), [(1, 1, vec!["rogue".to_string(), "rat".into()])]);
    assert_eq!(g.players[0].hand.len(), 3, "Uramon, Lyna and the Cub");
    // Deathtouch while attacking.
    let k = i(&g, h);
    assert!(!perm(&g, h).has(DEATHTOUCH));
    g.perms[k].attacking = true;
    g.recalc();
    assert!(perm(&g, h).has(DEATHTOUCH) && !perm(&g, l).has(DEATHTOUCH));
}

#[test]
fn the_weaver_king_takes_what_was_milled() {
    let d = deck_and(&["The Weaver King"], vec![bear("Ox", "{3}{G}", "Creature — Ox")]);
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 7);
    g.players[1].graveyard = vec![8];
    library(&mut g, 1, &[0, 0, CUB, 0, RITE]);
    swing(&mut g, &[w]);
    assert_eq!(g.players[1].library.len(), 2);
    let cubs = named(&g, 0, CUB);
    assert_eq!((cubs.len(), cubs[0].owner), (1, 1));
    assert!(named(&g, 0, 8).is_empty() && g.players[1].graveyard.contains(&8), "it was there before");
    // Nothing milled now: the older cards stay, however good.
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 7);
    g.players[1].graveyard = vec![8, CUB];
    library(&mut g, 1, &[0; 5]);
    swing(&mut g, &[w]);
    assert_eq!((named(&g, 0, 8).len(), named(&g, 0, CUB).len()), (0, 0));
}

#[test]
fn istvan_is_safe_from_creatures_and_grows() {
    let d = deck(&["Istvan, Butcher of Eln"]);
    let mut g = table(&d, 0);
    let i = put(&mut g, 0, 7);
    let at = g.idx(i).unwrap();
    assert!(g.must_attack(at));
    let theirs = put(&mut g, 1, CUB);
    power(&mut g, theirs, 9, 1);
    let at = g.idx(i).unwrap();
    assert!(g.safe_from_creatures(at));
    swing(&mut g, &[i]);
    assert!(g.idx(i).is_some());
    let theirs = put(&mut g, 1, CUB);
    let n = counters(&g, i);
    kill(&mut g, theirs);
    assert_eq!(counters(&g, i), n + 2);
    let mine = put(&mut g, 0, CUB);
    kill(&mut g, mine);
    assert_eq!(counters(&g, i), n + 2);
}

#[test]
fn nivea_takes_a_blocked_creature_out_of_combat() {
    let d = deck(&["Nivea, Beloved Battlemage"]);
    let mut g = table(&d, 0);
    let n = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    power(&mut g, cub, 4, 4);
    let wall = put(&mut g, 1, CUB);
    power(&mut g, wall, 5, 6);
    let i = g.idx(cub).unwrap();
    g.perms[i].goad = 0b10;
    let before = life(&g, 1);
    swing(&mut g, &[cub]);
    let c = perm(&g, cub);
    assert!(!c.tapped && c.damage == 0 && !c.attacking, "{:?}", g.log);
    assert_eq!((perm(&g, wall).damage, life(&g, 1)), (0, before));
    let _ = n;
}

#[test]
fn joven_and_chandler_grow_and_borrow() {
    let more = vec![card("Rock", "{3}", "Artifact", "", None), bear("Golem", "{4}", "Artifact Creature — Golem")];
    let d = deck_and(&["Joven and Chandler"], more);
    let mut g = table(&d, 3);
    let j = put(&mut g, 0, 7);
    let theirs = put(&mut g, 1, 8);
    kill(&mut g, theirs);
    assert_eq!(counters(&g, j), 3);
    let golem = put(&mut g, 1, 9);
    let i = g.idx(golem).unwrap();
    g.perms[i].tapped = true;
    let k = g.idx(j).unwrap();
    g.perms[k].sick = false;
    act(&mut g, j, "gain control");
    let x = perm(&g, golem);
    assert!(x.ctrl == 0 && !x.tapped && x.has(HASTE));
}

#[test]
fn plain_statics_and_exile() {
    let more = vec![
        bear("Praetor", "{B}", "Creature — Phyrexian"),
        bear("Nut", "{G}", "Creature — Squirrel"),
        card("Rock", "{3}", "Artifact", "", None),
    ];
    let d = deck_and(&["Blor the Impervious", "Valko Indorian", "Dust to Dust", "Meatsqueak, Hoard Lord", "The Muckslinger Gang"], more);
    let mut g = table(&d, 3);
    let b = put(&mut g, 0, 7);
    assert!(perm(&g, b).has(TRAMPLE) && perm(&g, b).has(HEXPROOF) && perm(&g, b).has(INDESTRUCTIBLE));
    put(&mut g, 0, 8);
    let p = put(&mut g, 0, 12);
    assert!(perm(&g, p).has(MENACE) && perm(&g, p).has(LIFELINK) && !perm(&g, b).has(MENACE));
    put(&mut g, 1, 14);
    put(&mut g, 1, 14);
    cast(&mut g, 9, plain());
    assert!(named(&g, 1, 14).is_empty() && g.players[1].exile.len() == 2);
    // Meatsqueak: a Food a turn, and +3/+3 for every seven.
    let mut g = table(&d, 0);
    let m = put(&mut g, 0, 10);
    for (p, n) in [(1, 1), (0, 1)] {
        let c = put(&mut g, p, CUB);
        kill(&mut g, c);
        assert_eq!(toks(&g, 0).len(), n);
    }
    let nut = put(&mut g, 0, 13);
    for (n, s) in [(6, 2), (7, 5), (13, 5), (14, 8)] {
        while toks(&g, 0).len() < n {
            g.make_item(0, "food");
        }
        g.recalc();
        assert_eq!((pt(&g, nut).0, pt(&g, m).0), (s, s), "{n}");
    }
    // The Muckslinger Gang.
    let mut g = table(&d, 0);
    let gang = put(&mut g, 0, 11);
    let (c, o) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
    assert_eq!((pt(&g, gang), pt(&g, c), pt(&g, o)), ((3, 3), (5, 5), (2, 2)));
    let i = g.idx(c).unwrap();
    g.perms[i].attacking = true;
    g.recalc();
    assert_eq!(pt(&g, c), (2, 2));
}

#[test]
fn grizzlegom_counts_each_basic_land_type() {
    let d = deck(&["Grizzlegom, Hurloon Hero"]);
    let mut g = table(&d, 0);
    let z = put(&mut g, 0, 7);
    for (idx, n) in [(0, 1), (1, 2), (2, 3), (3, 4), (4, 5)] {
        for _ in 0..n {
            put(&mut g, 0, idx);
        }
    }
    library(&mut g, 0, &[0; 9]);
    let (l, o) = (life(&g, 0), life(&g, 1));
    trigger(&mut g, z, "whenever ~ attacks");
    assert_eq!((toks(&g, 0).len(), g.players[0].hand.len(), life(&g, 1), counters(&g, z), life(&g, 0)), (2, 3, o - 4, 5, l + 1));
}

#[test]
fn maular_doubles_big_attackers() {
    let d = deck_and(&["Maular, the Next Evolution"], vec![bear("Wurm", "{6}{G}", "Creature — Wurm")]);
    let mut g = table(&d, 0);
    let m = put(&mut g, 0, 7);
    let (w, c) = (put(&mut g, 0, 8), put(&mut g, 0, CUB));
    let before = life(&g, 1);
    let k = g.idx(w).unwrap();
    g.perms[k].counters = 1;
    g.recalc();
    swing(&mut g, &[m, w, c]);
    assert_eq!(before - life(&g, 1), 20 + 6 + 2, "{:?}", g.log);
    assert_eq!(pt(&g, m), (20, 20));
}

#[test]
fn grakk_draws_once_for_auras_on_their_creatures() {
    let more = vec![
        card("Chains", "{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets -1/-0.", None),
        card("Wings", "{W}", "Enchantment — Aura", "Enchant creature you control\nEnchanted creature gets +1/+0.", None),
        card("Jab", "{R}", "Instant", "Jab deals 1 damage to target creature an opponent controls.", None),
    ];
    let d = deck_and(&["Grakk the Pacifist"], more);
    let mut g = table(&d, 6);
    let k = put(&mut g, 0, 7);
    let i = g.idx(k).unwrap();
    g.perms[i].sick = false;
    assert!(!g.can_attack(i));
    let t = put(&mut g, 1, CUB);
    power(&mut g, t, 3, 5);
    let j = g.idx(t).unwrap();
    let i = g.idx(k).unwrap();
    assert!(!g.can_block(i, j));
    cast(&mut g, 10, plain());
    cast(&mut g, 9, plain());
    assert_eq!(drawn(&g, 0), 0, "not an Aura, or not theirs");
    cast(&mut g, 8, plain());
    assert_eq!(drawn(&g, 0), 1);
    cast(&mut g, 8, plain());
    assert_eq!(drawn(&g, 0), 1, "once each turn");
}

#[test]
fn gustha_draws_on_opponents_turns() {
    let more = vec![card("Zap", "{U}", "Instant", "You gain 1 life.", None)];
    let d = deck_and(&["Gustha Ebbasdotter"], more);
    let mut g = table(&d, 4);
    let e = put(&mut g, 0, 7);
    assert_eq!(perm(&g, e).protection, 1 << 3);
    library(&mut g, 0, &[0, 1, 2, 3, 4]);
    cast(&mut g, 8, plain());
    assert!(g.players[0].hand.is_empty(), "your own turn");
    g.active = 1;
    g.players[0].spells_this_turn = 0;
    cast(&mut g, 8, plain());
    assert_eq!((g.players[0].hand.len(), g.players[0].library.len()), (1, 4));
    cast(&mut g, 8, plain());
    assert_eq!(g.players[0].library.len(), 4, "only the first");
}

#[test]
fn goby_makes_merfolk_of_noncreature_spells() {
    let more = vec![card("Gift", "{2}{U}", "Sorcery", "You gain 5 life.", None)];
    let d = deck_and(&["Grandmother Goby"], more);
    let mut g = table(&d, 6);
    put(&mut g, 0, 7);
    let l = life(&g, 0);
    cast(&mut g, 8, plain());
    assert_eq!((life(&g, 0), g.players[0].graveyard.clone()), (l, vec![8]));
    let t = toks(&g, 0);
    assert!(t.len() == 3 && t.iter().all(|x| (x.p, x.t, x.colors) == (1, 1, 2) && x.subtypes == ["merfolk"]));
    cast(&mut g, CUB, plain());
    assert_eq!((named(&g, 0, CUB).len(), toks(&g, 0).len()), (1, 3));
    // Cast for free: nothing was spent.
    g.cast_foreign(0, (0, 8), false);
    assert_eq!((life(&g, 0), toks(&g, 0).len()), (l, 3));
}

/// What else casting the countered spell set off goes on the stack above it or below Goby's
/// trigger, and all of it resolves before the game moves on.
#[test]
fn goby_leaves_the_other_triggers_their_turn() {
    let more = vec![
        card("Gift", "{2}{U}", "Sorcery", "You gain 5 life.", None),
        card("Bard", "{U}", "Creature — Human Bard", "Whenever you cast a noncreature spell, you gain 1 life.", Some(("1", "1"))),
    ];
    let d = deck_and(&["Grandmother Goby"], more);
    for order in [[7, 9, 9], [9, 7, 9], [9, 9, 7]] {
        let mut g = table(&d, 6);
        for c in order {
            put(&mut g, 0, c);
        }
        let l = life(&g, 0);
        cast(&mut g, 8, plain());
        assert_eq!((life(&g, 0), toks(&g, 0).len(), g.players[0].graveyard.clone()), (l + 2, 3, vec![8]), "{order:?}");
        assert!(g.stack.is_empty() && g.pending.is_empty(), "{order:?}");
        // The same for a spell cast without paying.
        g.cast_foreign(0, (0, 8), false);
        assert!(g.stack.is_empty() && g.pending.is_empty(), "{order:?}");
        assert_eq!((life(&g, 0), toks(&g, 0).len()), (l + 4, 3), "{order:?}");
    }
}

#[test]
fn homer_mills_for_crabs() {
    let d = deck_and(&["Homer, the Hermit"], vec![bear("Claw", "{U}", "Creature — Lobster")]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    for p in 0..2 {
        library(&mut g, p, &[0; 10]);
    }
    g.enter_card(0, 0, 0, false).unwrap();
    g.run_pending();
    assert_eq!([0, 1].map(|p| g.players[p].graveyard.len()), [0, 4]);
}

#[test]
fn rikala_has_tides() {
    let d = deck(&["Rikala, Homarid King"]);
    let mut g = table(&d, 0);
    let r = put(&mut g, 0, 7);
    let (c, o) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
    for n in [1, 2, 3, 0, 1] {
        phase(&mut g, 0, super::compile::Phase::Upkeep);
        assert_eq!((perm(&g, r).other_counters, pt(&g, c), pt(&g, r), pt(&g, o)), (n, (2 + n as i32, 2), (n as i32, 4), (2, 2)));
    }
}

#[test]
fn uugguu_copies_dead_oozes() {
    let more = vec![card("Slime", "{3}{G}", "Legendary Creature — Ooze", "Trample\nWhen Slime enters, you gain 1 life.", Some(("4", "5")))];
    let d = deck_and(&["Uugguu, the Omniplasm"], more);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let s = put(&mut g, 0, 8);
    let l = life(&g, 0);
    kill(&mut g, s);
    let t = toks(&g, 0);
    assert!(t.len() == 2 && t.iter().all(|x| (x.p, x.t) == (2, 2) && x.has(TRAMPLE) && !x.is(T_LEGENDARY)));
    assert_eq!(life(&g, 0), l + 2);
    let id = t[0].id;
    kill(&mut g, id);
    assert_eq!(toks(&g, 0).len(), 1, "not a token");
}

#[test]
fn nephilim_epochal_leads_nephilim() {
    let more = vec![
        bear("Witch", "{W}{U}{B}{R}", "Creature — Nephilim"),
        bear("Gold", "{W}{U}", "Creature — Bear"),
        bear("Robot", "{2}", "Artifact Creature — Robot"),
    ];
    let d = deck_and(&["Nephilim Epochal"], more);
    let mut g = table(&d, 4);
    library(&mut g, 0, &[0, 8, CUB]);
    cast(&mut g, 7, plain());
    assert_eq!(g.players[0].hand, [8]);
    let n = called(&g, 0, "Nephilim Epochal")[0].id;
    assert_eq!(pt(&g, n), (4, 4));
    let w = put(&mut g, 0, 8);
    let _ = put(&mut g, 0, 8);
    assert_eq!((pt(&g, n), pt(&g, w)), ((6, 6), (4, 4)));
    let foes = [CUB, 9, 10].map(|c| put(&mut g, 1, c));
    let i = |g: &Game, id: u32| g.idx(id).unwrap();
    assert_eq!(foes.map(|f| g.can_block(i(&g, f), i(&g, w))), [false, true, true]);
}

#[test]
fn olag_and_miau_befriend_cats_and_zombies() {
    let more = vec![bear("Tom", "{W}", "Creature — Cat"), bear("Rot", "{B}", "Creature — Zombie")];
    let d = deck_and(&["Olag and Miau, New Friends"], more);
    let mut g = table(&d, 6);
    let o = put(&mut g, 0, 7);
    cast(&mut g, 9, plain());
    assert_eq!(counters(&g, o), 1, "a Zombie: on a Cat");
    let z = named(&g, 0, 9)[0].id;
    cast(&mut g, 8, plain());
    assert_eq!(counters(&g, o) + counters(&g, z), 2, "a Cat: on a Zombie");
    for id in [o, z] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
    }
    let (a, b) = (life(&g, 0), life(&g, 1));
    phase(&mut g, 0, super::compile::Phase::End);
    assert_eq!((life(&g, 0), life(&g, 1)), (a, b - 2));
}

#[test]
fn davvol_turns_creatures_into_mana() {
    let d = deck(&["Davvol, Evincar of Rath"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    let l = life(&g, 0);
    let pool = g.players[0].pool;
    cast(&mut g, CUB, plain());
    assert_eq!((life(&g, 0), g.players[0].pool), (l - 1, pool + 1));
}

#[test]
fn ekthi_gives_equipment_germs() {
    let more = vec![card("Blade", "{2}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {2}", None)];
    let d = deck_and(&["Ekthi, Contaminator Priest"], more);
    let mut g = table(&d, 3);
    let e = put(&mut g, 0, 7);
    cast(&mut g, 8, plain());
    let t = toks(&g, 0);
    assert_eq!((t.len(), t[0].p, t[0].t, pt(&g, e)), (1, 3, 1, (3, 3)));
    let id = t[0].id;
    assert_eq!(named(&g, 0, 8)[0].attached, Some(id));
    cast(&mut g, RITE, plain());
    assert_eq!(toks(&g, 0).len(), 1);
}

#[test]
fn seluma_brings_back_angels() {
    let d = deck_and(&["Seluma, Light of Aysen"], vec![bear("Halo", "{4}{W}", "Creature — Angel")]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    assert!(perm(&g, s).has(FLYING));
    g.players[0].graveyard = vec![CUB, 8];
    swing(&mut g, &[s]);
    assert_eq!((named(&g, 0, 8).len(), g.players[0].graveyard.clone()), (1, vec![CUB]));
}

#[test]
fn tolabow_makes_otters_with_prowess() {
    let d = deck(&["Tolabow, Loch Rascal"]);
    let mut g = table(&d, 4);
    put(&mut g, 0, 7);
    cast(&mut g, RITE, plain());
    cast(&mut g, CUB, plain());
    let t = toks(&g, 0);
    assert_eq!((t.len(), t[0].p, t[0].t, t[0].colors), (1, 1, 1, 0b01010));
    assert_eq!(t[0].subtypes, ["otter"]);
    let id = t[0].id;
    cast(&mut g, RITE, plain());
    assert_eq!((pt(&g, id), toks(&g, 0).len()), ((2, 2), 2));
}

#[test]
fn kuroki_offers_four_cards() {
    let more = vec![card("Gift", "{4}{U}", "Sorcery", "You gain 5 life.", None)];
    let d = deck_and(&["Kuroki, Thief of Talents"], more);
    let mut g = table(&d, 0);
    let k = put(&mut g, 0, 7);
    library(&mut g, 1, &[0; 12]);
    g.players[1].hand = vec![8];
    let l = life(&g, 0);
    phase(&mut g, 0, super::compile::Phase::End);
    assert_eq!((life(&g, 0), g.players[1].hand.len(), counters(&g, k)), (l + 5, 4, 0));
    assert_eq!(g.players[1].graveyard, [8]);
    phase(&mut g, 0, super::compile::Phase::End);
    assert_eq!((g.players[1].hand.len(), counters(&g, k)), (4, 2), "a full hand: no");
}

/// The spell cast from their hand can be any kind, with targets and enter triggers of its own.
#[test]
fn kuroki_casts_any_kind_of_spell() {
    let more = vec![
        card("Hound", "{4}{R}", "Creature — Dog", "When Hound enters, it deals 2 damage to target creature an opponent controls.", Some(("5", "5"))),
        card("Bolt", "{4}{R}", "Instant", "Bolt deals 2 damage to target creature.", None),
        card("Bell", "{5}", "Artifact", "When Bell enters, target opponent loses 3 life.", None),
    ];
    let d = deck_and(&["Kuroki, Thief of Talents"], more);
    for idx in [8, 9, 10] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        let theirs = put(&mut g, 1, CUB);
        library(&mut g, 1, &[0; 12]);
        g.players[1].hand = vec![idx];
        let l = life(&g, 1);
        phase(&mut g, 0, super::compile::Phase::End);
        assert!(!g.players[1].hand.contains(&idx), "{idx}: cast");
        if idx == 10 {
            assert_eq!(life(&g, 1), l - 3);
        } else {
            assert!(g.idx(theirs).is_none(), "{idx}: the Cub died");
        }
        assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty(), "{idx}");
    }
}

/// Jabs has a stolen Kuroki's ability trigger twice: the first spell is cast while the second
/// time still waits.
#[test]
fn a_stolen_kuroki_with_jabs_asks_twice() {
    let more = vec![card("Bell", "{5}", "Artifact", "When Bell enters, target opponent loses 3 life.", None)];
    let jabs = sets().cards.iter().find(|c| c.name.starts_with("Jabs")).unwrap().name.clone();
    let d = deck_and(&["Kuroki, Thief of Talents", &jabs], more);
    let mut g = table(&d, 0);
    let k = put(&mut g, 0, 7);
    let i = g.idx(k).unwrap();
    g.perms[i].owner = 1;
    put(&mut g, 0, 8);
    library(&mut g, 1, &[0; 20]);
    g.players[1].hand = vec![9];
    let l = life(&g, 1);
    phase(&mut g, 0, super::compile::Phase::End);
    assert_eq!((life(&g, 1), counters(&g, k)), (l - 6, 2), "four cards and their Bell (twice too), then a full hand");
    assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty());
}

#[test]
fn miss_highwater_collects_when_they_lose() {
    let more = vec![card("Rock", "{3}", "Artifact", "", None)];
    let d = deck_and(&["Miss Highwater"], more);
    let mut g = table(&d, 0);
    let m = put(&mut g, 0, 7);
    library(&mut g, 1, &[0; 30]);
    g.players[1].hand = vec![CUB];
    g.players[1].life = 20;
    let i = g.idx(m).unwrap();
    g.perms[i].hit_turn = 0b10;
    let k = ability_of(&g, m, |a| a.text.contains("contract"));
    let r = g.perms[i].card.unwrap();
    for n in [7, 7] {
        let mut q = g.pending_of(0, r, k as u16);
        q.source = Some(m);
        q.that_player = Some(1);
        g.pending.push(q);
        g.run_pending();
        assert_eq!((g.players[1].hand.len(), g.players[1].graveyard.clone()), (n, vec![CUB]), "once");
    }
    for c in [8, CUB, 0] {
        put(&mut g, 1, c);
    }
    g.make_item(1, "treasure");
    g.lose_life(1, 99);
    g.sba();
    let mut got: Vec<Option<u16>> = toks(&g, 0).iter().map(|x| x.card.map(|c| c.1)).collect();
    got.sort_unstable();
    assert_eq!(got, [None, Some(CUB), Some(8)]);
}

#[test]
fn olinda_leaves_a_smell() {
    let d = deck(&["Olinda the Oblivious"]);
    let mut g = table(&d, 4);
    let (a, b) = (put(&mut g, 1, CUB), put(&mut g, 1, CUB));
    cast(&mut g, 7, plain());
    let o = named(&g, 0, 7)[0].id;
    let smell = |g: &Game| [a, b].iter().filter(|&&x| perm(g, x).other_counters == 1).count();
    assert_eq!(smell(&g), 1);
    trigger(&mut g, o, "enters or attacks");
    assert_eq!(smell(&g), 2);
    trigger(&mut g, o, "enters or attacks");
    assert_eq!(smell(&g), 2, "one counter each");
    gone(&mut g, o);
    let (l, m) = (life(&g, 1), life(&g, 0));
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    g.mbc_upkeep(0);
    g.run_pending();
    assert_eq!((life(&g, 1), life(&g, 0)), (l, m));
    g.mbc_upkeep(1);
    g.run_pending();
    assert_eq!((life(&g, 1), life(&g, 0)), (l - 4, m));
}

#[test]
fn sifa_grent_plays_their_cards() {
    let d = deck(&["Sifa Grent"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    loyalty(&mut g, s, 6);
    let (a, b) = (life(&g, 0), life(&g, 1));
    let c = put(&mut g, 0, CUB);
    kill(&mut g, c);
    assert_eq!((life(&g, 0), life(&g, 1)), (a + 1, b - 1));
    let theirs = [CUB; 3].map(|c| put(&mut g, 1, c));
    act(&mut g, s, "goad up to two");
    assert_eq!(theirs.iter().filter(|&&x| perm(&g, x).goad == 1).count(), 2);
    loyalty(&mut g, s, 6);
    library(&mut g, 1, &[0, CUB, 0]);
    act(&mut g, s, "exiles the top two");
    assert_eq!((g.players[1].library.len(), g.players[0].playable.len()), (1, 2));
    let k = g.players[0].playable.iter().position(|p| p.card.1 == CUB).unwrap();
    assert!(g.cast(0, Src::Exile(k), plain()), "free");
    assert_eq!(named(&g, 0, CUB).len(), 1);
}

#[test]
fn venser_blinks_and_adds_counters() {
    let more = vec![card("Seer", "{1}{U}", "Creature — Wizard", "When Seer enters, draw two cards.", Some(("1", "1")))];
    let d = deck_and(&["Venser, Visionary Traveler"], more);
    let mut g = table(&d, 3);
    let v = put(&mut g, 0, 7);
    loyalty(&mut g, v, 4);
    cast(&mut g, CUB, plain());
    let c = named(&g, 0, CUB)[0].id;
    assert_eq!(counters(&g, c), 0, "cast from the hand");
    g.players[0].graveyard = vec![CUB];
    let i = g.enter_card(0, CUB, 0, false).unwrap();
    assert_eq!(g.perms[i].counters, 2);
    let i = g.make_token(0, 1, 1, 0, Vec::new()).unwrap();
    g.after_enter(i);
    assert_eq!(g.perms[i].counters, 0);
    // Cast, but from the command zone.
    g.players[0].command.push((CUB, 0));
    let old: Vec<u32> = named(&g, 0, CUB).iter().map(|x| x.id).collect();
    assert!(g.cast(0, Src::Command(0), plain()));
    g.run_pending();
    let new = named(&g, 0, CUB).iter().find(|x| !old.contains(&x.id)).unwrap().counters;
    assert_eq!(new, 2, "cast from elsewhere");
    library(&mut g, 0, &[0; 9]);
    let s = put(&mut g, 0, 8);
    act(&mut g, v, "exile up to one");
    assert!(g.idx(s).is_none(), "{:?}", g.log);
    g.run_delayed(super::compile::Phase::End);
    g.run_pending();
    assert_eq!((named(&g, 0, 8)[0].counters, g.players[0].hand.len()), (2, 4), "{:?}", g.log);
    loyalty(&mut g, v, 4);
    put(&mut g, 1, CUB);
    put(&mut g, 1, CUB);
    act(&mut g, v, "for each opponent");
    assert_eq!((named(&g, 1, CUB).len(), g.players[1].hand.len()), (1, 1));
}

#[test]
fn tresserhorns_lord_wants_three_creatures() {
    let d = deck(&["Tresserhorn's Lord, Returned"]);
    let mut g = table(&d, 6);
    library(&mut g, 0, &[0; 9]);
    cast(&mut g, 7, plain());
    assert!(named(&g, 0, 7).is_empty(), "nothing to pay with");
    let hand = |g: &Game, p: usize| g.players[p].hand.len();
    assert_eq!((hand(&g, 0), hand(&g, 1)), (1, 0), "a creature sacrificed: a card");
    let mut g = table(&d, 6);
    for _ in 0..3 {
        put(&mut g, 0, CUB);
    }
    library(&mut g, 0, &[0; 9]);
    library(&mut g, 1, &[0; 9]);
    g.players[0].life = 20;
    cast(&mut g, 7, plain());
    let l = named(&g, 0, 7)[0];
    assert!((l.p, l.t) == (10, 4) && l.has(TRAMPLE) && l.has(INDESTRUCTIBLE));
    assert_eq!((named(&g, 0, CUB).len(), life(&g, 0) + 20, hand(&g, 0), hand(&g, 1)), (0, 20 + life(&g, 0), 3, 3));
    assert_eq!(g.players[0].life, 17);
}

#[test]
fn land_creatures_and_islands_make_more() {
    let d = deck(&["Autumn Willow, Harmony", "Rikala, Homarid King"]);
    let mut g = table(&d, 2);
    cast(&mut g, 7, plain());
    let a = named(&g, 0, 7)[0].id;
    assert!(perm(&g, a).has(HEXPROOF));
    let t = toks(&g, 0)[0].id;
    assert!(perm(&g, t).is(T_LAND) && perm(&g, t).is_creature() && pt(&g, t) == (1, 1));
    untap(&mut g);
    let i = g.idx(t).unwrap();
    g.perms[i].sick = true;
    assert_eq!(g.mana_available(0), 10, "summoning sick");
    let i = g.idx(t).unwrap();
    g.perms[i].sick = false;
    assert_eq!(g.mana_available(0), 12, "the Dryad makes {{G}}{{G}}");
    let mut g = table(&d, 2);
    let r = put(&mut g, 0, 8);
    let i = g.idx(r).unwrap();
    for (c, n) in [(2, 10), (3, 12)] {
        g.perms[i].other_counters = c;
        assert_eq!(g.mana_available(0), n, "two Islands");
    }
}

#[test]
fn whtz_is_free_with_a_big_deck() {
    let small = deck(&["Whtz, the Bibliophile"]);
    // (Two hundred cards of a few names.)
    let mut big = deck(&["Whtz, the Bibliophile"]);
    big.library = vec![2; 200];
    for (d, spent) in [(&small, 3), (&big, 0)] {
        let mut g = table(d, 1);
        let w = put(&mut g, 0, 7);
        let i = g.idx(w).unwrap();
        g.perms[i].sick = false;
        let (l, m) = (life(&g, 0), g.mana_available(0));
        act(&mut g, w, "draw a card");
        assert_eq!((life(&g, 0), g.players[0].hand.len(), m - g.mana_available(0)), (l + 1, 1, spent));
    }
}

#[test]
fn ashayas_bond_discovers_what_was_spent() {
    let more = vec![bear("Ox", "{3}{G}", "Creature — Ox"), bear("Hero", "{G}", "Legendary Creature — Bear")];
    let d = deck_and(&["Ashaya's Enduring Bond"], more);
    let mut g = table(&d, 3);
    g.players[0].hand = vec![7];
    assert!(!g.can_cast(0, Src::Hand(0), plain()), "no legend");
    put(&mut g, 0, 9);
    g.players[0].hand.clear();
    library(&mut g, 0, &[0, CUB, 8, 0]);
    cast(&mut g, 7, plain());
    assert_eq!((named(&g, 0, CUB).len(), named(&g, 0, 8).len(), g.players[0].library.len()), (1, 0, 3));
}

#[test]
fn the_everforger_copies_once_a_turn() {
    let more = vec![
        bear("Robot", "{2}", "Artifact Creature — Robot"),
        card("Blade", "{2}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {2}", None),
        card("Rock", "{2}", "Artifact", "", None),
    ];
    let d = deck_and(&["The Everforger"], more);
    let mut g = table(&d, 6);
    put(&mut g, 0, 7);
    cast(&mut g, 10, plain());
    cast(&mut g, CUB, plain());
    assert!(toks(&g, 0).is_empty());
    cast(&mut g, 8, plain());
    assert_eq!(named(&g, 0, 8).len(), 2);
    cast(&mut g, 9, plain());
    assert_eq!(named(&g, 0, 9).len(), 1, "once a turn");
    g.mbc_cleanup();
    cast(&mut g, 9, plain());
    assert_eq!(named(&g, 0, 9).len(), 3);
}

#[test]
fn elda_demonstrates_the_first_plain_creature() {
    let d = deck_and(&["Elda, Conjurer of Spectacle"], vec![bear("Hero", "{G}", "Legendary Creature — Bear")]);
    let mut g = table(&d, 4);
    put(&mut g, 0, 7);
    cast(&mut g, 8, plain());
    assert!(toks(&g, 0).is_empty());
    cast(&mut g, CUB, plain());
    assert_eq!((named(&g, 0, CUB).len(), named(&g, 1, CUB).len()), (2, 1));
    cast(&mut g, CUB, plain());
    assert_eq!((named(&g, 0, CUB).len(), named(&g, 1, CUB).len()), (3, 1));
}

#[test]
fn selenia_doubles_life_and_curses() {
    let d = deck(&["Selenia, the Cursed Heart"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    assert!(perm(&g, s).has(FLYING) && perm(&g, s).has(LIFELINK));
    let (a, b) = (life(&g, 0), life(&g, 1));
    g.gain_life(0, 3);
    g.gain_life(1, 3);
    assert_eq!((life(&g, 0), life(&g, 1)), (a + 6, b + 3));
    kill(&mut g, s);
    let c = called(&g, 0, "Selenia's Curse");
    assert!(c.len() == 1 && c[0].is_token() && c[0].is(T_LEGENDARY) && c[0].colors == 4);
    let c = c[0].id;
    g.sba();
    assert!(g.idx(c).is_some(), "attached to a player");
    g.lose_life(1, 2);
    g.lose_life(0, 2);
    g.damage_player(0, 1, 1, 0, false);
    assert_eq!((life(&g, 0), life(&g, 1)), (a + 4, b + 3 - 6));
    gone(&mut g, c);
    g.lose_life(1, 2);
    assert_eq!(life(&g, 1), b + 3 - 8);
}

#[test]
fn dragons_smile_exiles_and_plays_one_free() {
    let more = vec![bear("Ox", "{7}{G}", "Creature — Ox"), bear("Elk", "{7}{G}", "Creature — Elk")];
    let d = deck_and(&["Dragon's Smile"], more);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    let i = g.idx(s).unwrap();
    g.perms[i].hit_amount = 3;
    library(&mut g, 1, &[CUB, 0, 8, 9]);
    let k = ability_of(&g, s, |a| a.text.contains("combat damage"));
    let mut q = g.pending_of(0, (0, 7), k as u16);
    (q.source, q.that_player) = (Some(s), Some(1));
    g.pending.push(q);
    g.run_pending();
    assert_eq!((g.players[1].exile.clone(), g.players[0].playable.len()), (vec![9, 8, 0], 3));
    let at = |g: &Game, c: u16| Src::Exile(g.players[0].playable.iter().position(|x| x.card == (1, c)).unwrap());
    let src = at(&g, 8);
    g.active = 1;
    assert!(!g.can_cast(0, src, plain()), "only in your turn");
    g.active = 0;
    assert!(g.cast(0, src, plain()), "for {{0}}");
    assert_eq!(called(&g, 0, "Ox").len(), 1);
    let src = at(&g, 9);
    assert!(!g.can_cast(0, src, plain()), "once a turn");
    g.mbc_cleanup();
    assert!(g.can_cast(0, src, plain()));
    // In a real combat: 4 damage, four cards.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
    library(&mut g, 1, &[CUB; 9]);
    let s = called(&g, 0, "Dragon's Smile")[0].id;
    untap(&mut g);
    assert!(g.crew(0, s) && perm(&g, a).tapped && perm(&g, b).tapped);
    g.combat(0);
    assert_eq!((life(&g, 1), g.players[1].library.len()), (-4, 5));
}

#[test]
fn jabs_doubles_what_was_stolen() {
    let elf = card("Elf", "{G}", "Creature — Elf", "Whenever you gain life, draw a card.", Some(("1", "1")));
    let d = deck_and(&["Jabs, Mistress of Mockery"], vec![elf]);
    let mut g = table(&d, 0);
    let e = put(&mut g, 0, 8);
    let j = put(&mut g, 0, 7);
    let drew = |g: &mut Game| {
        let n = g.players[0].hand.len();
        g.gain_life(0, 1);
        g.run_pending();
        g.players[0].hand.len() - n
    };
    assert_eq!(drew(&mut g), 1, "your own");
    let i = g.idx(e).unwrap();
    g.perms[i].owner = 1;
    assert_eq!(drew(&mut g), 2);
    gone(&mut g, j);
    assert_eq!(drew(&mut g), 1);
}

#[test]
fn zagorka_gives_sanctums_for_peace() {
    let d = deck(&["Zagorka, Mother of Sanctum"]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let z = put(&mut g, 0, 7);
    assert!(perm(&g, z).has(VIGILANCE) && perm(&g, z).has(TRAMPLE));
    let c = put(&mut g, 1, CUB);
    phase(&mut g, 0, super::compile::Phase::End);
    for p in 0..3 {
        let s = called(&g, p, "Sanctum");
        assert!(s.len() == 1 && s[0].tapped && s[0].is(T_LAND) && s[0].is_token(), "P{p}");
    }
    untap(&mut g);
    assert!([0, 1, 2, 3, 4].iter().all(|&k| g.can_pay(1, &Mana::parse(["{W}", "{U}", "{B}", "{R}", "{G}"][k]))));
    let i = g.idx(c).unwrap();
    assert!(!g.may_attack_player(i, 0) && g.may_attack_player(i, 2));
    g.mbc_cleanup();
    let i = g.idx(c).unwrap();
    assert!(!g.may_attack_player(i, 0), "player 0's turn ends");
    g.active = 1;
    g.mbc_cleanup();
    assert!(g.may_attack_player(i, 0), "their next turn is over");
}

#[test]
fn tsagan_starts_the_engines() {
    let d = deck(&["Tsagan, Raider Warlord"]);
    let mut g = table(&d, 0);
    let t = put(&mut g, 0, 7);
    let c = put(&mut g, 0, CUB);
    g.sba();
    assert_eq!(g.ext.mbc.speed[..2], [1, 0]);
    g.active = 1;
    g.lose_life(1, 1);
    g.lose_life(0, 1);
    assert_eq!(g.ext.mbc.speed[0], 1, "not your turn");
    g.active = 0;
    for want in 2..=4 {
        g.lose_life(0, 1);
        assert_eq!(g.ext.mbc.speed[0], want - 1);
        assert!(!perm(&g, t).has(DEATHTOUCH) && !perm(&g, c).has(FIRST_STRIKE));
        g.lose_life(1, 1);
        g.lose_life(1, 1);
        assert_eq!(g.ext.mbc.speed[0], want, "once a turn");
        g.mbc_cleanup();
    }
    g.lose_life(1, 1);
    assert_eq!(g.ext.mbc.speed[0], 4);
    g.recalc();
    let (t1, c1) = (perm(&g, t), perm(&g, c));
    assert!(t1.has(DEATHTOUCH) && t1.has(DOUBLE_STRIKE) && !t1.has(FIRST_STRIKE));
    assert!(c1.has(FIRST_STRIKE) && !c1.has(DEATHTOUCH));
    trigger(&mut g, t, "whenever ~ attacks");
    assert_eq!((pt(&g, t), pt(&g, c)), ((3, 4), (4, 2)), "two of them: +2/+0");
}

#[test]
fn itazura_sells_to_the_highest_number() {
    let big = card("Ox", "{4}{G}", "Creature — Ox", "", Some(("5", "5")));
    let d = deck_and(&["Itazura, Lingering Wick"], vec![big]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    library(&mut g, 0, &[0, 0, CUB, 8]);
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!((life(&g, 1), called(&g, 1, "Ox").len()), (-5, 1), "the bot bids its mana value");
    let p = &g.players[0];
    assert_eq!((p.hand.clone(), p.exile.clone(), p.library.len()), (vec![0], vec![CUB], 1), "no land in play: the land");
    let ox = called(&g, 1, "Ox")[0];
    assert_eq!((ox.owner, ox.ctrl), (0, 1));
    // Nothing to want: 0, and no damage.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    library(&mut g, 0, &[0, 0, 0]);
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!((life(&g, 1), g.players[0].hand.len(), g.players[0].exile.len()), (0, 1, 2));
}

#[test]
fn massimo_teaches_a_spell() {
    let bolt = card("Zap", "{R}", "Instant", "Zap deals 3 damage to target player.", None);
    let two = card("Zap Two", "{1}{R}", "Instant", "Zap Two deals 3 damage to target player.", None);
    let d = deck_and(&["Massimo, the Magician"], vec![bolt, two]);
    let mut g = table(&d, 3);
    g.players[0].graveyard = vec![9, 8, CUB];
    cast(&mut g, 7, plain());
    let m = named(&g, 0, 7)[0].id;
    assert_eq!((g.players[0].graveyard.clone(), g.players[0].exile.clone()), (vec![9, CUB], vec![8]), "mana value 1");
    g.players[0].graveyard.push(8);
    cast(&mut g, CUB, plain());
    let c = named(&g, 0, CUB)[0].id;
    assert_eq!(g.players[0].exile, [8, 8]);
    cast(&mut g, CUB, plain());
    assert_eq!(g.players[0].exile.len(), 2, "none left");
    swing(&mut g, &[m, c]);
    assert_eq!(life(&g, 1), -3 - 2 - 6, "each its own copy");
    assert_eq!(g.players[0].exile.len(), 2, "the card stays");
}

#[test]
fn the_chief_magistrate_and_the_monarch() {
    let d = deck(&["Chief Magistrate of Mercadia"]);
    let mut g = table(&d, 2);
    cast(&mut g, 7, plain());
    assert_eq!(g.ext.mbc.monarch, Some(0));
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!(tokens(&g, 0), [(2, 1); 2]);
    assert!(toks(&g, 0).iter().all(|x| x.has(HASTE) && x.colors == 8 && x.subtypes == ["goblin"]));
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!(tokens(&g, 0).len(), 6);
    let n = g.players[0].hand.len();
    g.mbc_end_step(0);
    g.mbc_end_step(1);
    g.run_pending();
    assert_eq!((g.players[0].hand.len() - n, g.players[1].hand.len()), (1, 0));
    // Combat damage takes the crown.
    let c = put(&mut g, 1, CUB);
    g.mbc_hit(c, 1, Some(0));
    assert_eq!(g.ext.mbc.monarch, Some(1));
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!(tokens(&g, 0).len(), 7, "only the Goblin");
    let gob = toks(&g, 0)[0].id;
    let i = g.idx(c).unwrap();
    g.leave(i, Zone::Graveyard, false);
    swing(&mut g, &[gob]);
    assert_eq!(g.ext.mbc.monarch, Some(0), "in a real combat");
}

/// CR 725.4: when the monarch leaves the game, the active player is the monarch, or the next
/// one in turn order if that is who left.
#[test]
fn a_lost_monarchs_crown_goes_to_the_active_player() {
    let d = deck(&["Chief Magistrate of Mercadia"]);
    for (monarch, active, next) in [(1, 0, 0), (0, 2, 2), (2, 2, 0), (0, 0, 1)] {
        let mut g = game(&[&d, &d, &d]);
        g.active = active;
        g.ext.mbc.monarch = Some(monarch as u8);
        g.players[monarch].life = 0;
        g.sba();
        assert!(!g.players[monarch].alive);
        assert_eq!(g.ext.mbc.monarch, Some(next), "P{monarch} lost in P{active}'s turn");
    }
}

#[test]
fn matoc_wants_exactly_two() {
    let more = vec![
        card("Zap", "{R}", "Instant", "Zap deals 2 damage to target player.", None),
        card("Zip", "{R}", "Instant", "Zip deals 3 damage to target player.", None),
        card("Quake", "{R}", "Sorcery", "Quake deals 2 damage to each creature.", None),
    ];
    let d = deck_and(&["Matoc, Lavamancer"], more);
    let mut g = table(&d, 4);
    let m = put(&mut g, 0, 7);
    power(&mut g, m, 2, 9);
    let can = |g: &Game| g.players[0].playable.len();
    for (spell, want) in [(8, 1), (9, 1)] {
        cast(&mut g, spell, plain());
        assert_eq!(can(&g), want, "spell {spell}");
    }
    for _ in 0..3 {
        put(&mut g, 1, CUB);
    }
    cast(&mut g, 10, plain());
    assert_eq!(can(&g), 2, "one source, at once: one trigger");
    let until = g.players[0].playable[0].until;
    assert_eq!(until, g.play_until(0, true, false));
    swing(&mut g, &[m]);
    assert_eq!(can(&g), 3, "combat damage");
    g.active = 1;
    let b = put(&mut g, 1, CUB);
    g.damage_player(1, 0, 2, 0, false);
    g.mbc_dealt(1, Some(b), Some(0), 2);
    g.run_pending();
    assert_eq!(can(&g), 3, "their source");
    // Its own ability: 2 damage for two cards of the graveyard.
    g.active = 0;
    untap(&mut g);
    g.players[0].graveyard = vec![CUB, CUB, RITE];
    let l = life(&g, 1);
    act(&mut g, m, "to any other target");
    assert_eq!((g.players[0].graveyard.len(), can(&g)), (1, 4));
    assert!(life(&g, 1) == l - 2 || g.idx(b).is_none());
    untap(&mut g);
    let k = ability_of(&g, m, |a| a.text.contains("to any other target"));
    assert!(g.activation_cost(0, g.idx(m).unwrap(), k).is_none(), "one card left");
}

#[test]
fn sahir_grows_from_a_single_point() {
    let more = vec![
        card("Ache", "{B}", "Sorcery", "You lose 1 life.", None),
        card("Woe", "{B}", "Sorcery", "You lose 2 life.", None),
        card("Prick", "{B}", "Sorcery", "Each player loses 1 life.", None),
        card("Scorch", "{R}", "Sorcery", "Scorch deals 3 damage to you.", None),
    ];
    let d = deck_and(&["Sahir, Visitor in Darkness"], more);
    let mut g = table(&d, 4);
    let s = put(&mut g, 0, 7);
    phase(&mut g, 0, super::compile::Phase::Upkeep);
    assert_eq!((life(&g, 0), counters(&g, s), drawn(&g, 0)), (-1, 1, 0));
    cast(&mut g, 8, plain());
    assert_eq!((life(&g, 0), counters(&g, s), drawn(&g, 0)), (-2, 2, 1), "the second time: a card");
    cast(&mut g, 9, plain());
    assert_eq!((life(&g, 0), counters(&g, s), drawn(&g, 0)), (-4, 2, 1), "two life");
    cast(&mut g, 10, plain());
    assert_eq!((life(&g, 0), counters(&g, s), drawn(&g, 0)), (-5, 3, 1));
    // Three damage from your own source: neither 1 damage nor 1 life.
    cast(&mut g, 11, plain());
    assert_eq!((life(&g, 0), counters(&g, s)), (-8, 3), "three damage");
    g.damage_player(1, 0, 1, 0, false);
    g.mbc_dealt(1, None, Some(0), 1);
    g.lose_life(0, 1);
    g.run_pending();
    assert_eq!(counters(&g, s), 3, "not yours");
    // From the command zone: the damage, no counter.
    let mut g = table(&d, 0);
    g.players[0].command.push((7, 0));
    g.mbc_upkeep(0);
    g.run_pending();
    assert_eq!(life(&g, 0), -1);
    g.mbc_upkeep(1);
    g.run_pending();
    assert_eq!(life(&g, 0), -1, "your upkeep");
}

#[test]
fn the_unluckiest_planeswalker_loves_auras() {
    let aura = card("Strap", "{1}{G}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets +1/+1.", None);
    let d = deck_and(&["The Unluckiest Planeswalker", "Selenia, the Cursed Heart"], vec![aura]);
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 7);
    let c = put(&mut g, 0, CUB);
    loyalty(&mut g, w, 4);
    act(&mut g, w, "add one mana of any color");
    assert_eq!((perm(&g, w).loyalty, g.players[0].pool), (5, 1));
    put(&mut g, 0, 0);
    cast(&mut g, 9, plain());
    assert_eq!(tokens(&g, 0), [(1, 1)]);
    assert!(toks(&g, 0)[0].subtypes == ["gremlin"] && toks(&g, 0)[0].colors == 8 && pt(&g, c) == (3, 3));
    // Another spell: none.
    loyalty(&mut g, w, 4);
    act(&mut g, w, "add one mana of any color");
    put(&mut g, 0, 0);
    cast(&mut g, CUB, plain());
    assert_eq!(g.players[0].pool, 0);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    cast(&mut g, 9, plain());
    assert_eq!(tokens(&g, 0).len(), 1);
    // [-3]: a hand for the Auras you control, and a curse passed on.
    let s = put(&mut g, 1, 8);
    kill(&mut g, s);
    let curse = called(&g, 1, "Selenia's Curse")[0].id;
    assert_eq!(g.ext.mbc.curses, [(curse, 0)]);
    g.players[0].hand = vec![CUB; 3];
    loyalty(&mut g, w, 4);
    act(&mut g, w, "discard your hand");
    let p = &g.players[0];
    assert_eq!((p.hand.len(), p.graveyard.iter().filter(|&&c| c == CUB).count()), (4, 3), "two Auras");
    assert_eq!(g.ext.mbc.curses, [(curse, 1)]);
}

#[test]
fn glava_makes_x_five() {
    let more = vec![
        card("Hydra", "{X}{G}", "Creature — Hydra", "Hydra enters with X +1/+1 counters on it.", Some(("0", "1"))),
        card("Well", "{0}", "Artifact", "{X}, {T}: You gain X life.", None),
        card("Boon", "{X}{G}", "Sorcery", "You gain X life.", None),
    ];
    let d = deck_and(&["Glava, Five-Advents Mage"], more);
    let mut g = table(&d, 1);
    put(&mut g, 0, 7);
    let x = |n| CastOpts { x: Some(n), ..plain() };
    cast(&mut g, 10, x(1));
    assert_eq!(life(&g, 0), 1, "not a permanent spell");
    untap(&mut g);
    cast(&mut g, 8, x(1));
    assert_eq!(counters(&g, named(&g, 0, 8)[0].id), 5);
    untap(&mut g);
    cast(&mut g, 8, x(1));
    assert_eq!(counters(&g, named(&g, 0, 8)[1].id), 1, "once a turn");
    g.mbc_cleanup();
    let w = put(&mut g, 0, 9);
    untap(&mut g);
    for i in 0..2 {
        g.perms[i].tapped = true;
    }
    act(&mut g, w, "you gain x life");
    assert_eq!(life(&g, 0), 6, "from 3");
}

#[test]
fn the_madcap_jester_plays_what_was_exiled() {
    let more = vec![
        card("Peek", "{1}", "Sorcery", "Exile the top card of your library. You may play it this turn.", None),
        bear("Angel", "{W}{W}", "Creature — Angel"),
    ];
    let d = deck_and(&["The Madcap Jester"], more);
    let mut g = table(&d, 0);
    for _ in 0..3 {
        put(&mut g, 0, 4);
    }
    let j = put(&mut g, 0, 7);
    library(&mut g, 1, &[CUB, 9]);
    trigger(&mut g, j, "whenever ~ attacks");
    assert_eq!((g.players[1].exile.clone(), g.players[1].library.len()), (vec![9], 1));
    let p = &g.players[0].playable;
    assert_eq!((p.len(), p[0].card, p[0].until), (1, (1, 9), g.play_until(0, true, false)));
    assert!(g.can_cast(0, Src::Exile(0), plain()), "red mana for {{W}}{{W}}");
    // Your own library doesn't count.
    library(&mut g, 0, &[0, 0, 0]);
    cast(&mut g, 8, plain());
    assert_eq!(g.players[0].playable.len(), 2, "only by the spell itself");
}

#[test]
fn jeweled_amulet_keeps_a_mana() {
    let d = deck(&["Jeweled Amulet"]);
    let mut g = table(&d, 0);
    let a = put(&mut g, 0, 7);
    assert_eq!(g.mana_available(0), 0);
    let l = put(&mut g, 0, 4);
    act(&mut g, a, "charge ~");
    assert!(perm(&g, l).tapped && perm(&g, a).tapped && perm(&g, a).other_counters == 1);
    assert_eq!(g.mana_available(0), 0, "tapped");
    untap(&mut g);
    let k = ability_of(&g, a, |x| x.text.contains("charge ~"));
    assert!(g.activation_cost(0, g.idx(a).unwrap(), k).is_none(), "it has a counter");
    assert_eq!(g.mana_available(0), 2);
    gone(&mut g, l);
    assert!(g.can_pay(0, &Mana::parse("{R}")) && !g.can_pay(0, &Mana::parse("{G}")), "red was spent");
    assert!(g.pay(0, &Mana::parse("{R}")));
    assert!(perm(&g, a).tapped && perm(&g, a).other_counters == 0);
    untap(&mut g);
    assert_eq!(g.mana_available(0), 0);
}

#[test]
fn chira_likes_a_gamble() {
    let d = deck(&["Chira, All In", "Curse-Marred Demon"]);
    let mut g = table(&d, 0);
    let c = put(&mut g, 0, 7);
    g.players[0].hand = vec![CUB, CUB];
    g.discard(0);
    g.run_pending();
    assert_eq!(counters(&g, c), 0, "chosen");
    cast(&mut g, 8, CastOpts { free: true, ..plain() });
    assert_eq!(counters(&g, c), 1);
    let t = toks(&g, 0);
    assert!(t.len() == 1 && t[0].tok == Tok::Treasure && t[0].tapped);
}

#[test]
fn yume_shares_the_first_spell() {
    let d = deck(&["Yume, Chronicler of Valor"]);
    let mut g = table(&d, 1);
    put(&mut g, 0, 7);
    for _ in 0..2 {
        put(&mut g, 1, 1);
    }
    let hands = |g: &Game| [g.players[0].hand.len(), g.players[1].hand.len()];
    cast(&mut g, CUB, plain());
    assert_eq!((hands(&g), g.mana_available(0), g.mana_available(1)), ([1, 1], 4, 1), "they paid the {{1}}");
    untap(&mut g);
    cast(&mut g, CUB, plain());
    assert_eq!((hands(&g), g.mana_available(1)), ([1, 1], 2), "the second spell");
    // Alone, or with nobody to pay: no cards.
    let mut g = table(&d, 1);
    put(&mut g, 0, 7);
    cast(&mut g, CUB, plain());
    assert_eq!(hands(&g), [0, 0]);
    // Not in another player's turn.
    let flash = card("Pounce", "{1}{G}", "Creature — Cat", "Flash", Some(("2", "2")));
    let d = deck_and(&["Yume, Chronicler of Valor"], vec![flash]);
    let mut g = table(&d, 1);
    put(&mut g, 0, 7);
    put(&mut g, 1, 1);
    put(&mut g, 1, 1);
    g.active = 1;
    cast(&mut g, 8, plain());
    assert_eq!(hands(&g), [0, 0]);
}

#[test]
fn flitwing_makes_clues_instead() {
    let more = vec![
        card("Snack", "{1}", "Sorcery", "Create two Food tokens.", None),
        card("Muster", "{1}", "Sorcery", "Create two 2/2 white Knight creature tokens.", None),
    ];
    let d = deck_and(&["Flitwing, Lyev Detective"], more);
    let mut g = table(&d, 1);
    let kinds = |g: &Game| toks(g, 0).iter().map(|x| x.tok.clone()).collect::<Vec<_>>();
    cast(&mut g, 8, plain());
    assert_eq!(kinds(&g), [Tok::Food, Tok::Food]);
    let f = put(&mut g, 0, 7);
    assert!(perm(&g, f).has(FLYING));
    cast(&mut g, 8, plain());
    assert_eq!(kinds(&g)[2..], [Tok::Clue, Tok::Clue]);
    cast(&mut g, 9, plain());
    assert_eq!(tokens(&g, 0).iter().filter(|t| **t == (2, 2)).count(), 2, "a bot keeps its Knights");
    // ... but it may have Clues for them: said yes to for this effect.
    g.ext.effect_serial += 1;
    let n = g.mbc_tokens(0, 2, &Tok::Food);
    assert_eq!((n, kinds(&g).iter().filter(|k| **k == Tok::Clue).count()), (0, 4));
    assert_eq!(g.mbc_tokens(1, 2, &Tok::Food), 2, "another player's");
}

#[test]
fn jandor_saddles_beasts() {
    let more = vec![bear("Mare", "{1}{G}", "Creature — Horse"), bear("Page", "{G}", "Creature — Human")];
    let d = deck_and(&["Jandor, Fortuned Traveler"], more);
    let mut g = table(&d, 0);
    let j = put(&mut g, 0, 7);
    let (mare, page) = (put(&mut g, 0, 8), put(&mut g, 0, 9));
    untap(&mut g);
    assert!(g.saddlers(0, page).is_empty(), "a Human is no Mount");
    assert!(g.saddle(0, mare));
    let tapped = [j, page].map(|id| perm(&g, id).tapped);
    assert_eq!(tapped.iter().filter(|t| **t).count(), 1, "power 2 is enough");
    g.mbc_cleanup();
    untap(&mut g);
    g.players[1].life = 30;
    for id in [j, page] {
        let i = g.idx(id).unwrap();
        g.perms[i].sick = true;
    }
    g.combat(0);
    assert_eq!((life(&g, 1), g.players[0].hand.len()), (-4, 1), "the bot saddled it: 4/4 and a card");
    assert!(toks(&g, 0).iter().any(|x| x.tok == Tok::Food));
    g.mbc_cleanup();
    assert!(g.ext.mbc.saddled.is_empty());
    untap(&mut g);
    g.active = 1;
    assert!(g.saddlers(0, mare).is_empty(), "only as a sorcery");
}

#[test]
fn sash_and_waistcoat_manifest_for_everyone() {
    let more = vec![card("Titan", "{1}{G}", "Creature — Giant", "When Titan enters, you gain 9 life.", Some(("6", "6")))];
    let d = deck_and(&["Sash and Waistcoat, Unmen"], more);
    let mut g = table(&d, 1);
    let s = put(&mut g, 0, 7);
    library(&mut g, 0, &[0, RITE, 8]);
    act(&mut g, s, "manifest the top card");
    let down = |g: &Game, p: usize| g.perms.iter().filter(|x| x.ctrl as usize == p && g.face_down(x)).map(|x| x.id).collect::<Vec<_>>();
    let t = down(&g, 0)[0];
    let x = perm(&g, t);
    assert!((x.p, x.t, x.colors, x.is_token()) == (2, 2, 0, false) && x.subtypes.is_empty() && !x.is(T_LEGENDARY));
    assert_eq!(life(&g, 0), 0);
    // (Any time you have priority, so its controller is asked at instant speed too.)
    assert!(g.may_respond(0) && !g.may_respond(1));
    // Face up for its mana cost.
    untap(&mut g);
    assert!(g.turn_up(0, t));
    let titan = perm(&g, t);
    assert_eq!((titan.p, titan.t, titan.card, life(&g, 0), g.mana_available(0)), (6, 6, Some((0, 8)), 0, 3), "it didn't enter");
    // A sorcery stays down; it goes to the graveyard as itself.
    untap(&mut g);
    act(&mut g, s, "manifest the top card");
    let r = down(&g, 0)[0];
    untap(&mut g);
    assert!(!g.turn_up(0, r));
    // Unblockable against your opponents, whoever attacks with it.
    let wall = put(&mut g, 1, CUB);
    for x in g.perms.iter_mut() {
        x.sick = false;
        x.tapped = x.id != r && x.id != wall;
    }
    let i = g.idx(r).unwrap();
    g.perms[i].goad = 0b10;
    g.combat(0);
    assert_eq!(life(&g, 1), -2);
    let i = g.idx(r).unwrap();
    g.leave(i, Zone::Graveyard, false);
    assert_eq!(g.players[0].graveyard, [RITE]);
    // An opponent's bot manifests with it in its second main phase.
    for _ in 0..3 {
        put(&mut g, 1, 1);
    }
    untap(&mut g);
    library(&mut g, 1, &[8; 20]);
    let k = ability_of(&g, s, |a| a.text.contains("manifest the top card"));
    let i = g.idx(s).unwrap();
    assert!(g.activation_plan(1, i, k).is_none(), "not in your turn");
    g.active = 1;
    g.ext.step = super::priority::Step::Main2;
    g.mbc_after_main(1, true);
    assert_eq!((down(&g, 1).len(), g.players[1].library.len(), g.mana_available(1)), (1, 19, 0));
}

/// "Shy", hexproof once an opponent targets it.
const SHY: &str = "Whenever Shy becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.";

fn shy() -> Card {
    card("Shy", "{1}{G}", "Creature — Elf", SHY, Some(("3", "3")))
}

/// Player 0 is a person who picks the options that contain one of `picks`, the first of those
/// first (else none, or as many as they must), and says yes to a question that names one.
/// Returns what they were asked.
fn picks(g: &mut Game, picks: &'static [&'static str]) -> std::rc::Rc<std::cell::RefCell<Vec<String>>> {
    use super::human::{Answer, Ask};
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = asked.clone();
    super::human_tests::human(g, move |ask, _| match ask {
        Ask::Pick { prompt, options, min, max, .. } => {
            log.borrow_mut().push(format!("{prompt} {options:?}"));
            let named = |o: &String| picks.iter().any(|n| o.contains(n));
            let mut out: Vec<usize> =
                picks.iter().flat_map(|n| (0..options.len()).filter(move |&k| options[k].contains(n))).take(*max).collect();
            out.extend((0..options.len()).filter(|k| !named(&options[*k])).take(min.saturating_sub(out.len())));
            Answer::Pick(out)
        }
        Ask::YesNo { prompt, .. } => {
            log.borrow_mut().push(prompt.clone());
            Answer::Yes(picks.iter().any(|n| prompt.contains(n)))
        }
        _ => Answer::Auto,
    });
    asked
}

/// The first line of the log with `what`.
#[track_caller]
fn line(g: &Game, what: &str) -> usize {
    let log = g.log.as_ref().unwrap();
    log.iter().position(|l| l.contains(what)).unwrap_or_else(|| panic!("{what}: {log:#?}"))
}

#[test]
fn homers_players_are_targets() {
    let d = deck(&["Homer, the Hermit"]);
    let mut g = game(&[&d, &d, &d, &d]);
    put(&mut g, 0, 7);
    for p in 0..4 {
        library(&mut g, p, &[0; 10]);
    }
    g.log = Some(Vec::new());
    let asked = picks(&mut g, &["target P1", "target P3"]);
    g.enter_card(0, 0, 0, false).unwrap();
    g.run_pending();
    assert_eq!([0, 1, 2, 3].map(|p| g.players[p].graveyard.len()), [0, 2, 0, 2]);
    assert_eq!(asked.borrow().iter().filter(|a| a.contains("Mill 2")).count(), 4, "asked once, on the stack");
    assert!(line(&g, "targets P1") < line(&g, "targets P3"));
    assert!(line(&g, "targets P3") < line(&g, "P1 mills"));
    // Nobody at all.
    g.human = None;
    picks(&mut g, &["nobody"]);
    g.enter_card(0, 0, 0, false).unwrap();
    g.run_pending();
    assert_eq!([0, 1, 2, 3].map(|p| g.players[p].graveyard.len()), [0, 2, 0, 2]);
}

#[test]
fn olindas_creatures_are_targets() {
    let d = deck_and(&["Olinda the Oblivious"], vec![shy()]);
    let mut g = game(&[&d, &d, &d]);
    g.log = Some(Vec::new());
    let a = put(&mut g, 1, 8);
    let b = put(&mut g, 2, CUB);
    let o = put(&mut g, 0, 7);
    assert_eq!([a, b].map(|x| perm(&g, x).other_counters), [0, 1], "one turned hexproof in response: {:#?}", g.log);
    assert!(line(&g, "targets Cub") < line(&g, "resolves Olinda"));
    // The other creature leaves first: nothing for its owner's others.
    let c = put(&mut g, 2, CUB);
    let k = ability_of(&g, o, |a| a.text.contains("enters or attacks"));
    let mut q = g.pending_of(0, (0, 7), k as u16);
    q.source = Some(o);
    g.pending.push(q);
    g.run_pending();
    assert_eq!(perm(&g, c).other_counters, 1);
}

#[test]
fn jet_collectors_card_is_a_target() {
    let d = deck_and(&["Jet Collector"], vec![card("Ox", "{3}{G}", "Creature — Ox", "", Some(("4", "4")))]);
    let mut g = table(&d, 8);
    g.log = Some(Vec::new());
    let j = put(&mut g, 0, 7);
    // A bot: the best it can pay for.
    g.players[0].graveyard = vec![CUB, 8, RITE];
    act(&mut g, j, "mana value x");
    assert_eq!(named(&g, 0, 8).len(), 1);
    assert!(line(&g, "targets Ox in P0's graveyard") > 0);
    // A person picks the card, and with it X.
    untap(&mut g);
    g.players[0].graveyard = vec![CUB, 8, RITE];
    let asked = picks(&mut g, &["Cub"]);
    act(&mut g, j, "mana value x");
    assert_eq!((named(&g, 0, 8).len(), named(&g, 0, CUB).len()), (1, 1), "{:?}", asked.borrow());
    assert!(asked.borrow()[0].contains("Ox") && !asked.borrow()[0].contains("Rite"));
    // Nothing it can pay for.
    let mut g = table(&d, 0);
    let j = put(&mut g, 0, 7);
    lands_of(&mut g, 3, 4);
    g.players[0].graveyard = vec![8];
    picks(&mut g, &["Ox"]);
    let k = ability_of(&g, j, |a| a.text.contains("mana value x"));
    assert!(!g.activate(0, j, k) && named(&g, 0, 8).is_empty());
}

#[test]
fn dyfed_pays_for_each_target_first() {
    let rock = card("Rock", "{3}", "Artifact", "", None);
    let d = deck_and(&["Dyfed, the Guiding Hand"], vec![rock]);
    let mut g = table(&d, 0);
    g.log = Some(Vec::new());
    let w = put(&mut g, 0, 7);
    let rocks = [0, 0, 1].map(|p| put(&mut g, p, 8));
    for &r in &rocks {
        let i = g.idx(r).unwrap();
        g.perms[i].tapped = true;
    }
    loyalty(&mut g, w, 3);
    picks(&mut g, &["Rock"]);
    act(&mut g, w, "untap x target artifacts");
    assert!(g.idx(w).is_none(), "X was all its loyalty");
    assert!(rocks.iter().all(|&r| !perm(&g, r).tapped), "still untapped");
    assert!(line(&g, "targets Rock") < line(&g, "resolves"), "{:#?}", g.log);
}

#[test]
fn ekthis_living_weapon_is_the_equipments() {
    let blade = card("Blade", "{2}", "Artifact — Equipment", "Equipped creature gets +1/+1.\nEquip {2}", None);
    let d = deck_and(&["Ekthi, Contaminator Priest"], vec![blade]);
    let mut g = table(&d, 0);
    let e = put(&mut g, 0, 7);
    g.enter_card(0, 8, 0, false).unwrap();
    let blade = named(&g, 0, 8)[0].id;
    assert_eq!(g.pending.iter().map(|q| q.source).collect::<Vec<_>>(), [Some(blade)]);
    // Ekthi gone, the trigger is still there.
    let i = g.idx(e).unwrap();
    g.leave(i, state::Zone::Graveyard, false);
    g.run_pending();
    let t = toks(&g, 0);
    assert_eq!((t.len(), Some(t[0].id)), (1, perm(&g, blade).attached));
    // Not an opponent's, nor another artifact.
    put(&mut g, 0, 7);
    put(&mut g, 1, 8);
    assert_eq!((toks(&g, 0).len(), toks(&g, 1).len()), (1, 0));
}

#[test]
fn joven_and_chandler_count_artifacts_that_die_at_once() {
    let more = vec![card("Rock", "{3}", "Artifact", "", None), bear("Golem", "{4}", "Artifact Creature — Golem"), card("Ring", "{1}", "Artifact", "", None)];
    let d = deck_and(&["Joven and Chandler"], more);
    let mut g = table(&d, 0);
    let j = put(&mut g, 0, 7);
    let all: Vec<u32> = [(0, 8), (1, 9), (1, 10), (1, CUB)].iter().map(|&(p, c)| put(&mut g, p, c)).collect();
    g.destroy_all(&all);
    g.run_pending();
    assert_eq!(counters(&g, j), 3 + 4 + 1);
}

#[test]
fn the_weaver_king_takes_cards_from_the_library_any_way() {
    let more = vec![
        bear("Ox", "{3}{G}", "Creature — Ox"),
        card("Dig", "{B}", "Sorcery", "Look at the top two cards of your library. Put one of them into your hand and the other into your graveyard.", None),
    ];
    let d = deck_and(&["The Weaver King"], more);
    let mut g = table(&d, 1);
    let w = put(&mut g, 0, 7);
    // Put there by a surveil.
    g.players[1].graveyard.clear();
    g.put_in_graveyard(1, 8);
    library(&mut g, 1, &[0; 5]);
    swing(&mut g, &[w]);
    assert_eq!(named(&g, 0, 8).len(), 1);
    // Milled, back on the battlefield, and dead: not from the library any more.
    let mut g = table(&d, 1);
    let w = put(&mut g, 0, 7);
    library(&mut g, 1, &[0, 0, 0, 0, 0, 8]);
    g.mill(1, 1);
    g.players[1].graveyard.clear();
    let ox = put(&mut g, 1, 8);
    kill(&mut g, ox);
    assert_eq!(g.players[1].graveyard, [8]);
    swing(&mut g, &[w]);
    assert!(named(&g, 0, 8).is_empty());
}

#[test]
fn dragons_smile_is_kept_for_a_later_spell() {
    let more = vec![bear("Ox", "{7}{G}", "Creature — Ox"), bear("Elk", "{1}{G}", "Creature — Elk")];
    let d = deck_and(&["Dragon's Smile"], more);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    let until = g.play_until(0, false, false);
    g.may_play_exiled(0, (1, 8), until);
    g.may_play_exiled(0, (1, 9), until);
    g.players[1].exile = vec![8, 9];
    let at = |g: &Game, c: u16| Src::Exile(g.players[0].playable.iter().position(|x| x.card == (1, c)).unwrap());
    let paid = CastOpts { full_cost: true, ..plain() };
    let (ox, elk) = (at(&g, 8), at(&g, 9));
    assert_eq!([plain(), paid].map(|o| g.cast_cost(0, elk, o).unwrap().total()), [0, 2]);
    assert_eq!(g.cast_cost(0, ox, plain()).unwrap().total(), 0);
    // The person at the table is offered both ways, until one was free.
    picks(&mut g, &[]);
    let ways = |g: &Game, what: &str| {
        let all = g.human_labels(0);
        (all.iter().filter(|l| l.contains(what)).count(), all.iter().filter(|l| l.contains(what) && l.contains("for its mana cost")).count())
    };
    assert_eq!((ways(&g, "Elk"), ways(&g, "Ox").1 <= 1), ((2, 1), true));
    assert!(g.cast(0, elk, paid));
    assert_eq!(called(&g, 0, "Elk").len(), 1);
    let ox = at(&g, 8);
    assert!(g.cast(0, ox, plain()), "still free");
    assert_eq!(called(&g, 0, "Ox").len(), 1);
}

#[test]
fn helas_arcanum_chooses_as_it_is_cast() {
    let big = card("Whale", "{3}{G}", "Creature — Whale", "", Some(("5", "5")));
    let d = deck_and(&["Hela's Arcanum"], vec![shy(), big]);
    // The only target turns illegal: no wipe either.
    let mut g = table(&d, 0);
    g.log = Some(Vec::new());
    lands_of(&mut g, 3, 5);
    let (s, c) = (put(&mut g, 1, 8), put(&mut g, 1, CUB));
    let asked = picks(&mut g, &["(3)", "(2)", "Shy"]);
    cast(&mut g, 7, plain());
    assert!(g.idx(s).is_some() && g.idx(c).is_some(), "{:#?}", g.log);
    assert!(line(&g, "targets Shy") < line(&g, "none of its targets is legal"));
    assert_eq!(asked.borrow().iter().filter(|a| a.contains("Which mode")).count(), 2, "{:?}", asked.borrow());
    // Only the wipe: no target needed.
    g.human = None;
    picks(&mut g, &["(3)"]);
    lands_of(&mut g, 3, 5);
    let whale = put(&mut g, 1, 9);
    cast(&mut g, 7, plain());
    assert!(g.idx(s).is_none() && g.idx(c).is_none() && g.idx(whale).is_some());
    // The same mode more than once, and a copy with the same modes.
    let mut g = table(&d, 0);
    lands_of(&mut g, 3, 5);
    let w = put(&mut g, 0, 9);
    let asked = picks(&mut g, &["(1)", "Whale"]);
    cast(&mut g, 7, plain());
    assert_eq!(pt(&g, w), (10, 5));
    assert!(perm(&g, w).has(DEATHTOUCH));
    let modes = asked.borrow().iter().filter(|a| a.contains("Which mode")).count();
    g.copy_spell_as(0, ((0, 7), false), (None, false, false), None);
    assert_eq!(pt(&g, w), (15, 5));
    assert_eq!(asked.borrow().iter().filter(|a| a.contains("Which mode")).count(), modes, "a copy has the same modes");
}

/// `n` untapped lands of kind `c` (0-4) for player 0.
fn lands_of(g: &mut Game, c: u16, n: usize) {
    for _ in 0..n {
        put(g, 0, c);
    }
}

#[test]
fn helas_targets_stay_with_their_modes() {
    // Two for Shy (turns hexproof), one for the Whale: the Whale's bonus stays its own.
    let big = card("Whale", "{3}{G}", "Creature — Whale", "", Some(("5", "5")));
    let d = deck_and(&["Hela's Arcanum"], vec![shy(), big]);
    let mut g = table(&d, 0);
    g.log = Some(Vec::new());
    lands_of(&mut g, 3, 5);
    let (s, w) = (put(&mut g, 1, 8), put(&mut g, 0, 9));
    let (n, m) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    super::human_tests::human(&mut g, move |ask, _| match ask {
        super::human::Ask::Pick { prompt, options, .. } => {
            let want = if prompt.contains("Which mode") {
                if m.replace(m.get() + 1) == 0 { "(2)" } else { "(1)" }
            } else if n.replace(n.get() + 1) == 0 {
                "Shy"
            } else {
                "Whale"
            };
            super::human::Answer::Pick(options.iter().position(|o| o.contains(want)).into_iter().collect())
        }
        _ => super::human::Answer::Auto,
    });
    cast(&mut g, 7, plain());
    assert_eq!((pt(&g, s), pt(&g, w)), ((3, 3), (7, 5)), "{:#?}", g.log);
}

#[test]
fn helas_arcanum_pays_ward_and_may_choose_nothing() {
    let warded = card("Warden", "{3}{G}", "Creature — Whale", "Ward {5}", Some(("2", "2")));
    let d = deck_and(&["Hela's Arcanum"], vec![warded]);
    let mut g = table(&d, 0);
    g.log = Some(Vec::new());
    lands_of(&mut g, 3, 5);
    let (s, c) = (put(&mut g, 1, 8), put(&mut g, 1, CUB));
    picks(&mut g, &["(3)", "(1)", "Warden"]);
    cast(&mut g, 7, plain());
    assert!(g.idx(s).is_some() && g.idx(c).is_some(), "countered: {:#?}", g.log);
    // No modes at all.
    lands_of(&mut g, 3, 5);
    g.human = None;
    picks(&mut g, &["nothing"]);
    cast(&mut g, 7, plain());
    assert!(g.idx(s).is_some() && g.idx(c).is_some());
}

#[test]
fn ekthi_does_nothing_for_equipment_already_there() {
    let blade = card("Blade", "{2}", "Artifact — Equipment", "Equipped creature gets +1/+1.\nEquip {2}", None);
    let d = deck_and(&["Ekthi, Contaminator Priest"], vec![blade]);
    let mut g = table(&d, 0);
    g.enter_card(0, 8, 0, false).unwrap();
    g.run_pending();
    assert_eq!(toks(&g, 0).len(), 0);
    put(&mut g, 0, 7);
    assert_eq!(toks(&g, 0).len(), 0, "an Equipment already there made nothing");
    g.enter_card(0, 8, 0, false).unwrap();
    g.run_pending();
    assert_eq!(toks(&g, 0).len(), 1);
}

#[test]
fn dyfed_pays_no_more_loyalty_than_there_is() {
    let rock = card("Rock", "{3}", "Artifact", "", None);
    let d = deck_and(&["Dyfed, the Guiding Hand"], vec![rock]);
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 7);
    let rocks = [0, 0, 0, 1].map(|p| put(&mut g, p, 8));
    for &r in &rocks {
        let i = g.idx(r).unwrap();
        g.perms[i].tapped = true;
    }
    loyalty(&mut g, w, 4);
    act(&mut g, w, "untap x target artifacts");
    assert_eq!(perm(&g, w).loyalty, 2);
    assert_eq!(rocks.iter().filter(|&&r| !perm(&g, r).tapped).count(), 2);
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 7);
    let rocks = [0, 0, 0, 1].map(|p| put(&mut g, p, 8));
    for &r in &rocks {
        let i = g.idx(r).unwrap();
        g.perms[i].tapped = true;
    }
    loyalty(&mut g, w, 2);
    picks(&mut g, &["Rock"]);
    act(&mut g, w, "untap x target artifacts");
    assert!(g.idx(w).is_none());
    assert_eq!(rocks.iter().filter(|&&r| !perm(&g, r).tapped).count(), 2);
}

#[test]
fn a_hexproof_player_is_not_milled_by_homer() {
    let d = deck_and(&["Homer, the Hermit"], vec![card("Veil", "{W}", "Enchantment", "You have hexproof.", None)]);
    let mut g = game(&[&d, &d, &d]);
    put(&mut g, 0, 7);
    for p in 0..3 {
        library(&mut g, p, &[0; 10]);
    }
    put(&mut g, 2, 8);
    assert!(g.player_hexproof(2));
    let asked = picks(&mut g, &["target P"]);
    g.enter_card(0, 0, 0, false).unwrap();
    g.run_pending();
    assert_eq!([1, 2].map(|p| g.players[p].graveyard.len()), [2, 0]);
    assert!(!asked.borrow().iter().any(|a| a.contains("target P2")));
}

#[test]
fn jet_collector_offers_what_can_be_paid_for() {
    let more = vec![bear("Ox", "{3}{G}", "Creature — Ox"), bear("Elk", "{1}{G}", "Creature — Elk")];
    let d = deck_and(&["Jet Collector"], more);
    let mut g = table(&d, 0);
    let j = put(&mut g, 0, 7);
    lands_of(&mut g, 3, 3);
    g.players[0].graveyard = vec![8, 9, CUB];
    let asked = picks(&mut g, &["Elk"]);
    act(&mut g, j, "mana value x");
    assert_eq!(named(&g, 0, 9).len(), 1);
    assert!(asked.borrow().iter().all(|a| !a.contains("Ox")), "{:?}", asked.borrow());
    assert_eq!(g.ext.mbc.x_wanted, None);
}

#[test]
fn two_ekthis_make_two_germs() {
    let more = vec![
        card("Blade", "{2}", "Artifact — Equipment", "Equipped creature gets +1/+1.\nEquip {2}", None),
        card("Twin", "{3}{W}", "Creature — Phyrexian", "Each Equipment you control has living weapon.", Some(("2", "2"))),
    ];
    let d = deck_and(&["Ekthi, Contaminator Priest"], more);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 9);
    g.enter_card(0, 8, 0, false).unwrap();
    assert_eq!(g.pending.len(), 2);
    g.run_pending();
    let blade = named(&g, 0, 8)[0].attached;
    assert!(blade.is_some_and(|c| g.idx(c).is_some()));
}

/// research/sets/{MBC,NAU,MDD}_verdicts.tsv have every card of those sets that the league
/// lacks, and each names a test here that has the card.
#[test]
fn every_card_has_a_verdict_and_a_test() {
    let own = include_str!("mbc_tests.rs");
    let lists = [
        ("MBC", 72, include_str!("../../research/sets/MBC_verdicts.tsv")),
        ("NAU", 6, include_str!("../../research/sets/NAU_verdicts.tsv")),
        ("MDD", 7, include_str!("../../research/sets/MDD_verdicts.tsv")),
    ];
    for (set, n, list) in lists {
        let rows: Vec<Vec<&str>> = list.lines().skip(1).map(|l| l.split('\t').collect()).collect();
        assert_eq!(rows.len(), n, "{set}");
        for row in rows {
            let [name, verdict, test, left] = row[..] else { panic!("{row:?}") };
            assert!(sets().get(name).is_some_and(|c| c.set == set), "{name}");
            assert!(verdict == "exact" && left.is_empty() || verdict == "partial" && !left.is_empty(), "{name}: {verdict}");
            let test = test.strip_prefix("mbc_tests::").unwrap();
            let body = own.split(&format!("fn {test}(")).nth(1).unwrap_or_else(|| panic!("{name}: {test}"));
            assert!(body.split("\n}\n").next().unwrap().contains(&format!("\"{name}\"")), "{name}: not in {test}");
        }
    }
}
