//! League and peer-field cards against their printed text: the most played cards that no
//! other test names, each from a real cast, entering, dying or phase where it can be.

use super::compile::Phase;
use super::tests::*;
use super::*;
use crate::card::Card;

/// A deck: Forest (0), Plains (1), Island (2), Swamp (3), Mountain (4), a plain 2/2 (5), a
/// noncreature spell that does nothing here (6), then `names` from 7.
pub(super) fn deck(names: &[&str]) -> Prepared {
    let db = db();
    let mut cards: Vec<Card> = ["Forest", "Plains", "Island", "Swamp", "Mountain"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))));
    cards.push(card("Rite", "{2}", "Sorcery", "You gain 0 life.", None));
    cards.extend(names.iter().map(|n| db.get(n).unwrap_or_else(|| panic!("{n}")).clone()));
    prep(&cards)
}
pub(super) const CUB: u16 = 5;
pub(super) const RITE: u16 = 6;

/// Player 0's turn, with `n` lands of each colour.
pub(super) fn table<'a>(d: &'a Prepared, n: usize) -> Game<'a> {
    let mut g = game(&[d, d]);
    g.active = 0;
    g.log = Some(Vec::new());
    for idx in 0..5 {
        for _ in 0..n {
            put(&mut g, 0, idx);
        }
    }
    g
}

/// Casts card `idx` from player 0's hand (just put there).
#[track_caller]
pub(super) fn cast(g: &mut Game, idx: u16, opts: CastOpts) {
    g.players[0].hand.push(idx);
    let h = g.players[0].hand.len() - 1;
    assert!(g.cast(0, Src::Hand(h), opts), "cast {}: {:?}", g.players[0].cards[idx as usize].name, g.log);
    g.run_pending();
    g.sba();
}

#[track_caller]
pub(super) fn act(g: &mut Game, id: u32, what: &str) {
    let k = ability_of(g, id, |a| a.text.contains(what));
    assert!(g.activate(0, id, k), "{what}: {:?}", g.log);
    g.run_pending();
    g.sba();
}

#[track_caller]
pub(super) fn trigger(g: &mut Game, id: u32, what: &str) {
    let k = ability_of(g, id, |a| a.text.contains(what));
    fire(g, id, k);
}

#[track_caller]
pub(super) fn kill(g: &mut Game, id: u32) {
    let i = g.idx(id).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    g.sba();
}

pub(super) fn tokens(g: &Game, p: usize) -> Vec<(i32, i32)> {
    g.perms
        .iter()
        .filter(|x| x.is_token() && x.ctrl as usize == p)
        .map(|x| (x.p as i32, x.t as i32))
        .collect()
}
#[track_caller]
pub(super) fn pt(g: &Game, id: u32) -> (i32, i32) {
    (perm(g, id).p as i32, perm(g, id).t as i32)
}
/// Cards drawn since the library held 30 (nothing else here touches it).
pub(super) fn drawn(g: &Game, p: usize) -> usize {
    30 - g.players[p].library.len()
}
pub(super) fn life(g: &Game, p: usize) -> i32 {
    g.players[p].life as i32 - 30
}
pub(super) fn count(g: &Game, p: usize, idx: u16) -> usize {
    g.perms.iter().filter(|x| x.ctrl as usize == p && x.card == Some((p as u8, idx))).count()
}

#[test]
fn landfall_and_cast_payoffs() {
    let d = deck(&["Primeval Bounty", "Attercop", "Rampaging Baloths", "Koth of the Homestead"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    cast(&mut g, CUB, CastOpts::default());
    assert_eq!(tokens(&g, 0), [(3, 3)], "Primeval Bounty: a Beast for a creature spell");
    cast(&mut g, RITE, CastOpts::default());
    let counters: i32 = g.perms.iter().map(|x| x.counters as i32).sum();
    assert_eq!(counters, 3, "three counters for a noncreature spell");
    assert_eq!(tokens(&g, 0).len(), 1);
    put(&mut g, 0, 0);
    assert_eq!(life(&g, 0), 3);

    let mut g = table(&d, 0);
    let cop = put(&mut g, 0, 8);
    put(&mut g, 0, 9);
    put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    assert_eq!(pt(&g, cop), (3, 2), "Attercop: its controller's land only");
    assert_eq!(tokens(&g, 0), [(4, 4)], "Rampaging Baloths");
    g.cleanup(0);
    assert_eq!(pt(&g, cop), (2, 1));

    let mut g = table(&d, 0);
    let koth = put(&mut g, 0, 10);
    put(&mut g, 0, 0);
    assert_eq!((life(&g, 0), pt(&g, koth)), (1, (2, 3)), "a Forest: life only");
    put(&mut g, 0, 1);
    assert_eq!((life(&g, 0), pt(&g, koth)), (2, (3, 4)), "a Plains: a counter too");
}

#[test]
fn doctor_doom_has_his_doombots() {
    let d = deck(&["Doctor Doom"]);
    let mut g = table(&d, 0);
    let doom = put(&mut g, 0, 7);
    assert_eq!(tokens(&g, 0), [(3, 3), (3, 3)]);
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.is(T_ARTIFACT) && x.is_creature()));
    assert!(perm(&g, doom).has(INDESTRUCTIBLE));
    g.phase_triggers(1, Phase::End);
    assert_eq!(drawn(&g, 0), 0, "not in the opponent's end step");
    g.phase_triggers(0, Phase::End);
    assert_eq!((drawn(&g, 0), life(&g, 0)), (1, -1));
    for id in g.perms.iter().filter(|x| x.is_token()).map(|x| x.id).collect::<Vec<_>>() {
        kill(&mut g, id);
    }
    assert!(!perm(&g, doom).has(INDESTRUCTIBLE), "no artifact creature or Plan left");
}

#[test]
fn super_skrull_has_four_powers() {
    let d = deck(&["Super-Skrull"]);
    let mut g = table(&d, 4);
    let skrull = put(&mut g, 0, 7);
    let cub = put(&mut g, 1, CUB);
    act(&mut g, skrull, "0/4");
    assert_eq!(tokens(&g, 0), [(0, 4)]);
    assert!(g.perms.iter().find(|x| x.is_token()).unwrap().has(DEFENDER));
    act(&mut g, skrull, "+4/+4");
    assert_eq!(pt(&g, skrull), (8, 9));
    act(&mut g, skrull, "4 damage");
    assert!(g.idx(cub).is_none());
    act(&mut g, skrull, "draws four");
    assert_eq!(drawn(&g, 0), 4);
}

#[test]
fn draw_spells_and_artifacts_draw_what_they_say() {
    let d = deck(&["Plunder the Trollshaws", "Hedron Archive", "Futurist Forge", "Commander's Sphere", "Think Twice", "Quick Study", "Seize the Spoils", "Rage into the Valley", "Lunar Insight"]);
    let mut g = table(&d, 4);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(drawn(&g, 0), 1);
    let at = g.players[0].graveyard.iter().position(|&c| c == 7).unwrap();
    assert!(g.cast(0, Src::Graveyard(at), CastOpts::default()));
    assert_eq!(drawn(&g, 0), 3, "two from the graveyard");
    assert!(g.players[0].exile.contains(&7), "flashback exiles it");

    for (idx, enters, sac) in [(8, 0, 2), (9, 1, 2), (10, 0, 1)] {
        let mut g = table(&d, 2);
        let id = put(&mut g, 0, idx);
        assert_eq!(drawn(&g, 0), enters);
        act(&mut g, id, "sacrifice ~: draw");
        assert_eq!(drawn(&g, 0), enters + sac);
        assert!(g.idx(id).is_none());
    }
    for (idx, n) in [(11, 1), (12, 2)] {
        let mut g = table(&d, 2);
        cast(&mut g, idx, CastOpts::default());
        assert_eq!(drawn(&g, 0), n);
    }
    let mut g = table(&d, 2);
    g.players[0].hand = vec![CUB];
    cast(&mut g, 13, CastOpts::default());
    assert_eq!((drawn(&g, 0), g.players[0].graveyard.contains(&CUB)), (2, true), "Seize the Spoils discards first");
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), 1);

    let mut g = table(&d, 2);
    cast(&mut g, 14, CastOpts::default());
    assert_eq!((drawn(&g, 0), life(&g, 0), tokens(&g, 0)), (1, -1, vec![(2, 2)]), "Rage into the Valley");

    // Lands have mana value 0 but aren't counted: Cub 2, Archive 4, Forge 2.
    let mut g = table(&d, 2);
    put(&mut g, 0, CUB);
    put(&mut g, 0, 8);
    put(&mut g, 0, 9);
    let before = drawn(&g, 0);
    cast(&mut g, 15, CastOpts::default());
    assert_eq!(drawn(&g, 0) - before, 2, "Lunar Insight: mana values 2 and 4");
}

#[test]
fn life_gain_payoffs_and_their_turn_limits() {
    let d = deck(&["Kwia Vigorbloom", "Marauding Blight-Priest", "Exemplar of Light", "Bloombrute"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    let ex = put(&mut g, 0, 9);
    put(&mut g, 0, 10);
    for _ in 0..2 {
        g.gain_life(0, 1);
        g.run_pending();
    }
    assert_eq!(tokens(&g, 0).len(), 1, "Kwia: one Lotus each turn");
    assert_eq!(life(&g, 1), -2, "the Blight-Priest: every time");
    assert_eq!(perm(&g, ex).counters, 2);
    assert_eq!(drawn(&g, 0), 2, "Exemplar and Bloombrute: once each");
}

#[test]
fn token_makers_on_phases() {
    let d = deck(&["Verdant Kraken", "Dragonmaster Outcast", "Desecration Demon"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    g.phase_triggers(0, Phase::Upkeep);
    g.phase_triggers(1, Phase::Upkeep);
    assert_eq!(tokens(&g, 0), [(3, 3), (3, 3)], "each player's upkeep, ours both");
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.is(T_LAND) && x.is_creature()));
    assert_eq!(g.mana_available(0), 0, "summoning sick");
    g.perms.iter_mut().for_each(|x| x.sick = false);
    let mut plain = (0.0, 0.0, 0.0, 0.0);
    assert_eq!(g.sources(0).iter().map(|s| (s.1, s.2)).collect::<Vec<_>>(), [(0b10000, 1); 2], "each taps for green");
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.subtypes == ["tentacle", "forest"]));
    let t = g.perms.iter().position(|x| x.is_token()).unwrap();
    g.perms[t].no_abilities = true;
    assert_eq!(g.sources(0).len(), 1, "one that lost its abilities makes no mana");
    g.perms[t].no_abilities = false;
    // Paid with the Forest first: a creature that can attack is tapped last.
    let forest = put(&mut g, 0, 0);
    let cub = g.players[0].cards[CUB as usize].cost.clone();
    let cost = Mana { generic: 0, ..cub };
    assert!(g.pay(0, &cost));
    assert!(perm(&g, forest).tapped);
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| !x.tapped));
    // As threatening as other 3/3s, and lands besides.
    for types in [0, T_LAND] {
        let mut h = table(&d, 0);
        for _ in 0..4 {
            let t = token(&mut h, 1, 3);
            let i = h.idx(t).unwrap();
            h.perms[i].types |= types;
        }
        h.recalc();
        let f = ai::win_features_peek(&h, 1);
        // (Creature power, lands, the board's value, nonland mana permanents.)
        let v = (ai::threat(&h, 1), f[2], f[4], f[7]);
        assert_eq!(f[3], if types == 0 { 0.0 } else { 4.0 }, "and lands too");
        if types == 0 {
            plain = v;
        } else {
            assert_eq!(v, plain, "land creatures are creatures");
        }
    }

    let mut g = table(&d, 1);
    put(&mut g, 0, 8);
    g.phase_triggers(0, Phase::Upkeep);
    assert_eq!(tokens(&g, 0), [], "five lands");
    put(&mut g, 0, 0);
    g.phase_triggers(0, Phase::Upkeep);
    assert_eq!(tokens(&g, 0), [(5, 5)]);
}

#[test]
fn deaths_that_draw() {
    let d = deck(&["High-Society Hunter", "Simulacrum Shaper", "Solemn Simulacrum", "Pelakka Wurm"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let t = token(&mut g, 0, 1);
    kill(&mut g, t);
    assert_eq!(drawn(&g, 0), 0, "a token");
    let theirs = put(&mut g, 1, CUB);
    kill(&mut g, theirs);
    assert_eq!(drawn(&g, 0), 1, "anyone's nontoken creature");

    for (idx, gain) in [(8, 0), (9, 0), (10, 7)] {
        let mut g = table(&d, 0);
        g.players[0].library = vec![0; 30].into();
        let id = put(&mut g, 0, idx);
        let lands = g.perms.iter().filter(|x| x.is(T_LAND)).count();
        assert_eq!(lands, usize::from(idx != 10), "a tapped basic for the two fetchers");
        assert!(g.perms.iter().filter(|x| x.is(T_LAND)).all(|x| x.tapped));
        let n = g.players[0].library.len();
        kill(&mut g, id);
        assert_eq!((n - g.players[0].library.len(), life(&g, 0)), (1, gain));
    }
}

#[test]
fn enters_abilities_with_a_condition() {
    let d = deck(&["Hero in Training", "Bloodtithe Collector", "Skyship Buccaneer", "Archway Angel"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!((drawn(&g, 0), life(&g, 0)), (1, 0), "no other Hero");
    put(&mut g, 0, 7);
    assert_eq!((drawn(&g, 0), life(&g, 0)), (2, 2));

    for lost in [false, true] {
        let mut g = table(&d, 0);
        g.players[1].hand = vec![0, 0];
        if lost {
            g.lose_life(1, 1);
        }
        put(&mut g, 0, 8);
        assert_eq!(g.players[1].hand.len(), 2 - usize::from(lost));
        g.players[0].attacked_this_turn = lost;
        put(&mut g, 0, 9);
        assert_eq!(drawn(&g, 0), usize::from(lost), "raid");
    }
    let mut g = table(&d, 0);
    put(&mut g, 0, 10);
    assert_eq!(life(&g, 0), 0, "no Gate");
}

#[test]
fn mister_fantastic_draws_once_for_tokens_entering_together() {
    let d = deck(&["Mister Fantastic, Reed Richards", "Goblin Surprise", "Rapacious Dragon"]);
    let mut g = table(&d, 3);
    put(&mut g, 0, 7);
    let modes = d.cards[8].abilities.iter().any(|a| a.modal);
    assert!(modes);
    put(&mut g, 0, 9);
    assert_eq!(drawn(&g, 0), 1, "two Treasures at once");
    g.active = 1;
    put(&mut g, 1, 9);
    assert_eq!(drawn(&g, 0), 1, "not for an opponent's");
}

#[test]
fn second_draw_each_turn() {
    let d = deck(&["Master's Councillors", "Mischievous Mystic"]);
    let mut g = table(&d, 0);
    let c = put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(tokens(&g, 0), []);
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(tokens(&g, 0), [(1, 1)]);
    let milled = g.players[0].graveyard.len() + g.players[1].graveyard.len();
    assert_eq!(milled, 3);
    g.draw(0, 2);
    g.run_pending();
    assert_eq!(tokens(&g, 0).len(), 1, "only the second");
    g.players[0].graveyard = vec![0; 6];
    g.players[1].graveyard = vec![0; 7];
    g.recalc();
    assert_eq!(pt(&g, c), (3, 3), "one graveyard with seven");
    g.players[0].graveyard = vec![0; 7];
    g.recalc();
    assert_eq!(pt(&g, c), (5, 3), "both");
}

#[test]
fn vraska_and_saheeli_and_ovika_see_noncreature_spells() {
    let d = deck(&["Vraska, Soul of Stone", "Saheeli, Jewel of Avishkar", "Ovika, Enigma Goliath", "Quick Study"]);
    for (idx, want, kw) in [(7, vec![(1, 1)], VIGILANCE), (8, vec![(1, 1)], FLYING | HASTE), (9, vec![(1, 1); 3], HASTE)] {
        let mut g = table(&d, 3);
        put(&mut g, 0, idx);
        cast(&mut g, CUB, CastOpts::default());
        assert_eq!(tokens(&g, 0), [], "a creature spell");
        cast(&mut g, 10, CastOpts::default());
        assert_eq!(tokens(&g, 0), want, "card {idx}");
        let t = g.perms.iter().find(|x| x.is_token()).unwrap();
        assert_eq!(t.eff_kw & kw | t.temp_kw & kw, kw, "card {idx}");
        assert_eq!(t.is(T_ARTIFACT), idx != 9);
    }
}

#[test]
fn removal_does_all_it_says() {
    let d = deck(&["Stroke of Midnight", "Extended Absence", "Terminal Criticism", "Bake into a Pie", "Day of Judgment", "Broken Wings", "Angelic Edict", "Into the Roil", "Thor Odinson"]);
    let mut g = table(&d, 2);
    let cub = put(&mut g, 1, CUB);
    cast(&mut g, 7, CastOpts::default());
    assert!(g.idx(cub).is_none());
    assert_eq!((tokens(&g, 0), tokens(&g, 1)), (vec![], vec![(1, 1)]), "the Human is its controller's");

    let mut g = table(&d, 2);
    put(&mut g, 1, CUB);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!((g.players[1].exile.contains(&CUB), life(&g, 0), life(&g, 1)), (true, 1, -1));

    let mut g = table(&d, 2);
    put(&mut g, 1, CUB);
    g.players[0].hand = vec![9];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()), "a green creature isn't blue or red");
    let thor = put(&mut g, 1, 15);
    g.players[0].hand.clear();
    cast(&mut g, 9, CastOpts::default());
    assert!(g.idx(thor).is_none() && life(&g, 0) == 1);

    let mut g = table(&d, 2);
    let cub = put(&mut g, 1, CUB);
    g.players[0].hand = vec![12];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()), "Broken Wings: it doesn't fly");
    g.players[0].hand.clear();
    cast(&mut g, 10, CastOpts::default());
    assert!(g.idx(cub).is_none());
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.tok == Tok::Food).count(), 1);

    let mut g = table(&d, 2);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    cast(&mut g, 11, CastOpts::default());
    assert!(!g.perms.iter().any(|x| x.is_creature()));

    for kicked in [false, true] {
        let mut g = table(&d, 3);
        put(&mut g, 1, CUB);
        cast(&mut g, 14, CastOpts { kicker: kicked, ..Default::default() });
        assert_eq!((g.players[1].hand.as_slice(), drawn(&g, 0)), (&[CUB][..], usize::from(kicked)));
    }
}

#[test]
fn exile_until_it_leaves() {
    let d = deck(&["Stasis Snare", "Memory Trap"]);
    for idx in [7, 8] {
        let mut g = table(&d, 0);
        put(&mut g, 1, CUB);
        let snare = put(&mut g, 0, idx);
        assert_eq!(count(&g, 1, CUB), 0);
        kill(&mut g, snare);
        assert_eq!(count(&g, 1, CUB), 1, "back under its owner's control");
    }
}

#[test]
fn land_searches_find_what_they_say() {
    let d = deck(&["Wood Elves", "Springbloom Druid", "Grow from the Ashes"]);
    let mut g = table(&d, 0);
    g.players[0].library = vec![1, 0, 1].into();
    put(&mut g, 0, 7);
    assert_eq!((count(&g, 0, 0), count(&g, 0, 1)), (1, 0), "a Forest card");
    assert!(g.fetchable(&g.players[0].cards[1], true), "the next search finds a Plains again");
    assert!(g.perms.iter().filter(|x| x.is(T_LAND)).all(|x| !x.tapped));

    let mut g = table(&d, 1);
    put(&mut g, 0, 8);
    let lands: Vec<bool> = g.perms.iter().filter(|x| x.is(T_LAND)).map(|x| x.tapped).collect();
    assert_eq!((lands.len(), lands.iter().filter(|t| **t).count()), (6, 2), "one sacrificed, two tapped basics");

    for kicked in [false, true] {
        let mut g = table(&d, 2);
        cast(&mut g, 9, CastOpts { kicker: kicked, ..Default::default() });
        assert_eq!(g.perms.iter().filter(|x| x.is(T_LAND)).count(), 11 + usize::from(kicked));
    }
}

#[test]
fn searches_for_cards() {
    let d = deck(&["Rune-Scarred Demon", "Micromancer", "Fierce Empath", "Curse-Marred Demon", "Pelakka Wurm", "Swords to Plowshares", "Quick Study"]);
    for (idx, find) in [(8, 12), (9, 11)] {
        let mut g = table(&d, 0);
        g.players[0].library = vec![0, CUB, 11, 12, 13].into();
        put(&mut g, 0, idx);
        assert_eq!(g.players[0].hand, [find], "card {idx}");
    }
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!((g.players[0].hand.len(), g.players[0].library.len()), (1, 29));
    let mut g = table(&d, 0);
    put(&mut g, 0, 10);
    assert_eq!((g.players[0].hand.len(), g.players[0].graveyard.len(), g.players[0].library.len()), (0, 1, 29));
}

#[test]
fn hapatra_and_zegana_count_right() {
    let d = deck(&["Hapatra, the Desert Fang", "Prime Speaker Zegana", "Pelakka Wurm"]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    g.players[0].graveyard = vec![0, CUB, RITE, 0];
    let a = put(&mut g, 1, 9);
    let b = put(&mut g, 2, 9);
    put(&mut g, 0, 7);
    assert_eq!((pt(&g, a), pt(&g, b)), ((5, 5), (5, 5)), "X is 2, for each opponent");
    g.cleanup(0);
    assert_eq!(pt(&g, a), (5, 5), "counters stay");

    let mut g = table(&d, 0);
    put(&mut g, 0, CUB);
    put(&mut g, 1, 9);
    let z = put(&mut g, 0, 8);
    assert_eq!((pt(&g, z), drawn(&g, 0)), ((3, 3), 3), "our Cub's power 2, not their Wurm's 7");
}

#[test]
fn elves_and_dwarves() {
    let d = deck(&["Imperious Perfect", "Dwynen, Gilt-Leaf Daen", "Druid of the Cowl", "Fíli the Pathfinder", "Diviner of Victory"]);
    let mut g = table(&d, 1);
    let perfect = put(&mut g, 0, 7);
    let mine = put(&mut g, 0, 9);
    let theirs = put(&mut g, 1, 9);
    let cub = put(&mut g, 0, CUB);
    assert_eq!((pt(&g, perfect), pt(&g, mine), pt(&g, theirs), pt(&g, cub)), ((2, 2), (2, 4), (1, 3), (2, 2)));
    act(&mut g, perfect, "elf warrior creature token");
    assert_eq!(tokens(&g, 0), [(2, 2)], "the token is an Elf too");
    put(&mut g, 0, 8);
    assert_eq!((pt(&g, perfect), pt(&g, mine)), ((3, 3), (3, 5)));

    let mut g = table(&d, 0);
    put(&mut g, 0, 10);
    assert_eq!(tokens(&g, 0).len(), 1, "Fíli himself; the token Dwarf makes no other");
    put(&mut g, 0, 11);
    assert_eq!(tokens(&g, 0).len(), 2, "another nontoken Dwarf");
    put(&mut g, 0, CUB);
    assert_eq!(tokens(&g, 0).len(), 2);
}

#[test]
fn small_death_triggers() {
    let d = deck(&["Front Porch Sentries", "The Serpent Society", "Attercop", "Apex Witchstalker"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    let cub = put(&mut g, 1, CUB);
    kill(&mut g, s);
    assert_eq!(pt(&g, cub), (1, 1));
    g.cleanup(0);
    assert_eq!(pt(&g, cub), (2, 2), "until end of turn");

    let mut g = table(&d, 0);
    put(&mut g, 0, 8);
    let cop = put(&mut g, 0, 9);
    let plain = put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    token(&mut g, 1, 1);
    kill(&mut g, plain);
    assert_eq!(count(&g, 1, CUB), 1, "no deathtouch");
    kill(&mut g, cop);
    assert_eq!((count(&g, 1, CUB), tokens(&g, 1).len()), (0, 1), "a nontoken creature");

    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 10);
    kill(&mut g, w);
    assert_eq!(life(&g, 0), 4, "enters and dies");
}

#[test]
fn wardens_of_the_cycle_need_a_death() {
    let d = deck(&["Wardens of the Cycle"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let cub = put(&mut g, 1, CUB);
    g.phase_triggers(0, Phase::End);
    assert_eq!((life(&g, 0), drawn(&g, 0)), (0, 0));
    kill(&mut g, cub);
    g.phase_triggers(0, Phase::End);
    assert!([(2, 0), (-1, 1)].contains(&(life(&g, 0), drawn(&g, 0))));
}

#[test]
fn sagas_of_the_league() {
    let d = deck(&["Burn, Burn, Tree and Fern", "Origin of the Avengers", "Hero in Training", "Pelakka Wurm", "Hedron Archive", "Pet Avengers", "Captain America, Super-Soldier"]);
    let mut g = table(&d, 0);
    let wurm = put(&mut g, 1, 10);
    let archive = put(&mut g, 1, 11);
    let saga = put(&mut g, 0, 7);
    assert_eq!(perm(&g, wurm).damage, 6);
    trigger(&mut g, saga, "destroy target artifact");
    assert!(g.idx(archive).is_none());

    let mut g = table(&d, 0);
    let saga = put(&mut g, 0, 8);
    g.players[0].hand = vec![CUB, 9];
    trigger(&mut g, saga, "hero creature card");
    assert_eq!((count(&g, 0, 9), count(&g, 0, CUB)), (1, 0), "a Hero of mana value 3");
    let n = drawn(&g, 0);
    g.players[0].hand = vec![CUB, 12];
    trigger(&mut g, saga, "hero creature card");
    assert_eq!((drawn(&g, 0), count(&g, 0, 12)), (n + 1, 0), "a Hero of mana value 4: a card");
    trigger(&mut g, saga, "each creature you control");
    assert_eq!(g.perms.iter().filter(|x| x.is_creature() && x.counters == 1).count(), 1);
    // The bot takes its best Hero, wherever it is in the hand.
    let value = |i: usize| table(&d, 0).players[0].cards[i].value;
    let best = if value(9) > value(13) { 9 } else { 13 };
    assert_ne!(value(9), value(13));
    for hand in [vec![9, 13], vec![13, 9]] {
        let mut g = table(&d, 0);
        let saga = put(&mut g, 0, 8);
        g.players[0].hand = hand;
        trigger(&mut g, saga, "hero creature card");
        assert_eq!(count(&g, 0, best), 1);
    }
}

#[test]
fn sacrifice_and_mana_abilities() {
    let d = deck(&["Budding Insurgent", "Giant's Boulder", "Goblin Firebomb", "Omniscience", "Hedron Archive", "The Arkenstone", "Gilded Lotus"]);
    for (target, legend) in [(11, false), (12, false)] {
        let mut g = table(&d, 0);
        let i = put(&mut g, 0, 7);
        let t = put(&mut g, 1, target);
        act(&mut g, i, "sacrifice ~: destroy");
        assert!(g.idx(t).is_none() && g.idx(i).is_none());
        assert_eq!(drawn(&g, 0), usize::from(legend));
    }
    for idx in [8, 9] {
        let mut g = table(&d, 2);
        let i = put(&mut g, 0, idx);
        let t = put(&mut g, 1, 12);
        act(&mut g, i, "destroy target permanent");
        assert!(g.idx(t).is_none() && g.idx(i).is_none());
    }
    let mut g = table(&d, 0);
    put(&mut g, 0, 13);
    assert_eq!(g.mana_available(0), 3, "Gilded Lotus");
}

#[test]
fn creature_spells_blink_with_flickering_hound() {
    let d = deck(&["Flickering Hound", "Inspiring Overseer"]);
    let mut g = table(&d, 3);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    assert_eq!((drawn(&g, 0), life(&g, 0)), (1, 1));
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!(drawn(&g, 0), 1);
    cast(&mut g, CUB, CastOpts::default());
    assert_eq!((drawn(&g, 0), life(&g, 0)), (2, 2), "the Overseer entered again");
}

#[test]
fn craftwork_crusher_chooses_two() {
    let d = deck(&["Craftwork Crusher"]);
    let mut g = table(&d, 0);
    put(&mut g, 1, CUB);
    put(&mut g, 0, 7);
    let did = [count(&g, 1, CUB) == 0, tokens(&g, 0) == [(2, 2)], drawn(&g, 0) == 1];
    assert_eq!(did.iter().filter(|x| **x).count(), 2, "{did:?}");
}

#[test]
fn steel_hellkite_destroys_by_mana_value() {
    let d = deck(&["Steel Hellkite", "Hedron Archive"]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    let kite = put(&mut g, 0, 7);
    put(&mut g, 1, CUB);
    put(&mut g, 1, 8);
    put(&mut g, 2, CUB);
    let i = g.idx(kite).unwrap();
    g.perms[i].hit_turn = 1 << 1;
    let k = ability_of(&g, kite, |a| a.text.contains("mana value x"));
    assert!(g.activate(0, kite, k), "{:?}", g.log);
    let left = (count(&g, 1, CUB), count(&g, 1, 8), count(&g, 2, CUB));
    assert!(left == (0, 1, 1) || left == (1, 0, 1), "one mana value, the damaged player only: {left:?}");
    assert!(g.activation_plan(0, g.idx(kite).unwrap(), k).is_none(), "once each turn");
}

#[test]
fn small_static_and_opponent_triggers() {
    let d = deck(&["Solarium Sentry", "Gideon's Memorial", "Anthem of Champions", "The Arkenstone", "Swiftfoot Boots", "Fireshrieker"]);
    let mut g = table(&d, 0);
    put(&mut g, 1, 7);
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    cast(&mut g, CUB, CastOpts::default());
    assert_eq!(life(&g, 1), 2, "an opponent's spell of mana value 2");

    let mut g = table(&d, 0);
    let t = token(&mut g, 0, 1);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, 8);
    assert_eq!((pt(&g, t), pt(&g, cub)), ((2, 1), (2, 2)), "tokens only");
    assert!(perm(&g, t).has(VIGILANCE) && !perm(&g, cub).has(VIGILANCE));
    put(&mut g, 0, 9);
    put(&mut g, 0, 10);
    assert_eq!((pt(&g, t), pt(&g, cub)), ((4, 3), (4, 4)));
    g.phase_triggers(0, Phase::End);
    assert_eq!(drawn(&g, 0), 1, "The Arkenstone");
}

#[test]
fn discards_from_the_rats() {
    let d = deck(&["Burglar Rat", "Rank Rat"]);
    for idx in [7, 8] {
        let mut g = game(&[&d, &d, &d]);
        for p in 0..3 {
            g.players[p].hand = vec![0, 0];
        }
        put(&mut g, 0, idx);
        assert_eq!([0, 1, 2].map(|p| g.players[p].hand.len()), [2, 1, 1]);
    }
}

/// Colours (WUBRG bits) and amount of each untapped mana source of player 0.
pub(super) fn mana(g: &Game) -> Vec<(u8, u8)> {
    g.sources(0).iter().map(|s| (s.1, s.2)).collect()
}
const W: u8 = 1;
const U: u8 = 2;
const B: u8 = 4;
const R: u8 = 8;
const G: u8 = 16;

/// Uses up the summoning sickness and tapping of player 0's permanents.
pub(super) fn untap(g: &mut Game) {
    g.perms.iter_mut().for_each(|x| (x.tapped, x.sick) = (false, false));
}

#[test]
fn tapped_lands_that_gain_a_life() {
    for (name, colors) in [
        ("Thornwood Falls", G | U),
        ("Blossoming Sands", G | W),
        ("Jungle Hollow", B | G),
        ("Hell's Kitchen", B | R),
        ("Birnin Zana Plaza", G | W),
        ("Pym Technologies", G | U),
        ("Asgardian Citadel", R | W),
        ("Avengers Hangar", W | U),
        ("Tranquil Cove", W | U),
        ("Scoured Barrens", W | B),
        ("Wind-Scarred Crag", R | W),
        ("Fisk Tower", W | B),
        ("Swiftwater Cliffs", U | R),
        ("Dismal Backwater", U | B),
        ("Stark Industries", U | R),
        ("A.I.M. Labs", U | B),
    ] {
        let d = deck(&[name]);
        let mut g = table(&d, 0);
        let id = put(&mut g, 0, 7);
        assert!(perm(&g, id).tapped, "{name}");
        assert_eq!((life(&g, 0), life(&g, 1), mana(&g).len()), (1, 0, 0), "{name}");
        untap(&mut g);
        assert_eq!(mana(&g), [(colors, 1)], "{name}");
    }
}

#[test]
fn temples_scry_one() {
    for (name, colors) in [
        ("Temple of Epiphany", U | R),
        ("Temple of Mystery", G | U),
        ("Temple of Enlightenment", W | U),
        ("Temple of Malice", B | R),
        ("Temple of Silence", W | B),
        ("Temple of Plenty", G | W),
        ("Temple of Triumph", R | W),
    ] {
        let d = deck(&[name, "Pelakka Wurm"]);
        let mut g = table(&d, 1);
        // Short of lands with an expensive card on top: it goes to the bottom, unseen by the
        // hand and graveyard.
        g.perms.clear();
        g.players[0].library = vec![0, 0, 0, 8].into();
        let id = put(&mut g, 0, 7);
        assert!(perm(&g, id).tapped, "{name}");
        assert_eq!(g.players[0].library, [8, 0, 0, 0], "{name}");
        assert!(g.players[0].graveyard.is_empty() && g.players[0].hand.is_empty());
        untap(&mut g);
        assert_eq!(mana(&g), [(colors, 1)], "{name}");
    }
}

#[test]
fn lands_untapped_on_a_condition() {
    for (name, colors) in [
        ("Innovative Commons", U | R),
        ("Fatehold Annex", W | U),
        ("Dedicated Commons", R | W),
        ("Vigorbloom Annex", G | W),
        ("Meticulous Commons", W | B),
        ("Transformative Commons", G | U),
        ("Stingerquill Annex", B | R),
        ("Formidable Commons", B | G),
        ("Theorix Annex", U | B),
        ("Konstrari Annex", R | G),
    ] {
        let d = deck(&[name, "Way of the Paradox"]);
        let mut g = table(&d, 1);
        let id = put(&mut g, 0, 7);
        assert!(perm(&g, id).tapped, "{name}");
        put(&mut g, 1, 8);
        let id = put(&mut g, 0, 7);
        assert!(perm(&g, id).tapped, "{name}: an opponent's Jace doesn't help");
        put(&mut g, 0, 8);
        let id = put(&mut g, 0, 7);
        assert!(!perm(&g, id).tapped, "{name}");
        g.perms.retain(|x| x.id == id);
        assert_eq!(mana(&g), [(colors, 1)], "{name}");
    }
    for (name, colors) in [
        ("Overgrown Farmland", G | W),
        ("Haunted Ridge", B | R),
        ("Deserted Beach", W | U),
    ] {
        let d = deck(&[name]);
        let mut g = table(&d, 0);
        for tapped in [true, true, false] {
            let id = put(&mut g, 0, 7);
            assert_eq!(perm(&g, id).tapped, tapped, "{name}");
        }
        untap(&mut g);
        assert_eq!(mana(&g), [(colors, 1); 3], "{name}");
    }
    for (name, colors) in [
        ("Training Compound", R | G),
        ("Dark Fortress", B | R),
        ("Hidden Lair", U | B),
        ("Gathering Place", G | W),
    ] {
        let d = deck(&[name]);
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        assert_eq!(mana(&g)[0].0 & 0b11111, colors, "{name}: it entered this turn");
        g.perms[0].entered_turn = false;
        put(&mut g, 1, 0);
        assert_eq!(mana(&g)[0].0 & 0b11111, 0, "{name}: colourless only");
        let f = put(&mut g, 0, 0);
        g.perms.iter_mut().filter(|x| x.id == f).for_each(|x| x.tapped = true);
        assert_eq!(mana(&g)[0].0 & 0b11111, colors, "{name}: with a basic land");
    }
}

#[test]
fn lands_with_more_to_them() {
    let d = deck(&["Castle Doom", "Hedron Archive", "Theorist's Sanctum", "Way of the Paradox", "Roiling Canopy"]);
    let mut g = table(&d, 1);
    let doom = put(&mut g, 0, 7);
    let last = |g: &Game| g.sources(0).iter().find(|s| g.perms[s.0].id == doom).map(|s| s.1 & 0b11111);
    assert_eq!(last(&g), Some(0), "colours for artifact spells only");
    let k = ability_of(&g, doom, |a| a.text.contains("doombot"));
    assert!(!g.activate(0, doom, k), "no artifact");
    g.make_item(0, "food");
    act(&mut g, doom, "doombot");
    assert_eq!(tokens(&g, 0), [(3, 3)], "the Food is gone");
    let bot = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert!(bot.is(T_ARTIFACT) && bot.subtypes.iter().any(|s| s == "robot"));
    assert!(perm(&g, doom).tapped);

    let mut g = table(&d, 1);
    let s = put(&mut g, 0, 9);
    assert!(perm(&g, s).tapped, "no Jace");
    assert!(perm(&g, s).subtypes.iter().any(|s| s == "island"));
    put(&mut g, 0, 10);
    let s = put(&mut g, 0, 9);
    assert!(!perm(&g, s).tapped);
    let jace = |g: &Game| g.perms.iter().filter(|x| x.is(T_PLANESWALKER)).map(|x| x.loyalty as i32).collect::<Vec<_>>();
    assert_eq!(jace(&g), [5]);
    act(&mut g, s, "empower jace 2");
    assert_eq!(jace(&g), [7]);

    let mut g = table(&d, 0);
    let c = put(&mut g, 0, 11);
    assert!(perm(&g, c).tapped);
    let cub = put(&mut g, 0, CUB);
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    assert_eq!(pt(&g, cub), (2, 2), "four other Forests at most");
    put(&mut g, 0, 0);
    assert_eq!(pt(&g, cub), (5, 5));
    g.cleanup(0);
    assert_eq!(pt(&g, cub), (2, 2));
}

#[test]
fn lands_that_are_sacrificed() {
    let d = deck(&["Hobbit Hole", "Elvenking's Halls", "Druid of the Cowl", "Room of Refuge", "Bilbo Baggins, Burglar"]);
    let mut g = table(&d, 0);
    let hole = put(&mut g, 0, 7);
    g.players[0].library = vec![7, 7, 1].into();
    act(&mut g, hole, "search your library");
    assert_eq!((count(&g, 0, 7), count(&g, 0, 1)), (0, 1));
    assert!(g.perms[0].tapped);

    let mut g = table(&d, 1);
    g.players[0].hand = vec![7];
    g.players[0].library = vec![CUB, 11, 0].into();
    assert!(g.cycle(0, 0));
    g.run_pending();
    assert_eq!(g.players[0].hand, [11], "a Halfling card");

    let mut g = table(&d, 1);
    let halls = put(&mut g, 0, 8);
    assert!(perm(&g, halls).tapped);
    untap(&mut g);
    let wolf = put(&mut g, 0, CUB);
    let elf = put(&mut g, 0, 9);
    let before = pt(&g, elf);
    act(&mut g, halls, "target elf");
    assert_eq!((pt(&g, elf), pt(&g, wolf)), ((before.0 + 2, before.1 + 2), (2, 2)));
    assert_eq!(count(&g, 0, 8), 0);

    let mut g = table(&d, 1);
    let room = put(&mut g, 0, 10);
    assert!(perm(&g, room).tapped);
    untap(&mut g);
    let at = g.idx(room).unwrap();
    let made = g.sources(0).iter().find(|s| s.0 == at).unwrap().1;
    assert_eq!(made.count_ones(), 1, "the chosen colour only");
    let cub = put(&mut g, 0, CUB);
    act(&mut g, room, "two +1/+1 counters");
    assert_eq!((pt(&g, cub), count(&g, 0, 10)), ((4, 4), 0));
}

#[test]
fn exotic_orchard_copies_the_opponents_colours() {
    let d = deck(&["Exotic Orchard"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!(mana(&g), [], "no opposing land");
    put(&mut g, 1, 1);
    put(&mut g, 1, 4);
    assert_eq!(mana(&g), [(W | R, 1)]);
}

#[test]
fn creatures_with_keywords_and_pumps() {
    let d = deck(&["Treetop Snarespinner", "Sire of Seven Deaths", "Thornweald Archer", "Dawnwing Marshal", "Wrecking Gecko", "Ingenious Leonin", "Inspiring Overseer"]);
    let mut g = table(&d, 2);
    let spider = put(&mut g, 0, 7);
    assert!(perm(&g, spider).has(REACH) && perm(&g, spider).has(DEATHTOUCH));
    act(&mut g, spider, "target creature you control");
    assert_eq!(pt(&g, spider), (2, 5));
    g.active = 1;
    let i = g.idx(spider).unwrap();
    let k = ability_of(&g, spider, |a| a.text.contains("target creature you control"));
    assert!(!g.activate(0, g.perms[i].id, k), "only as a sorcery");

    let mut g = table(&d, 0);
    let sire = put(&mut g, 0, 8);
    for kw in [FIRST_STRIKE, VIGILANCE, MENACE, TRAMPLE, REACH, LIFELINK] {
        assert!(perm(&g, sire).has(kw), "{kw:b}");
    }
    assert_eq!(pt(&g, sire), (7, 7));
    let archer = put(&mut g, 0, 9);
    assert!(perm(&g, archer).has(REACH) && perm(&g, archer).has(DEATHTOUCH));

    let mut g = table(&d, 1);
    let cat = put(&mut g, 0, 10);
    let mine = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    assert!(perm(&g, cat).has(FLYING));
    act(&mut g, cat, "get +1/+1");
    assert_eq!((pt(&g, cat), pt(&g, mine), pt(&g, theirs)), ((3, 3), (3, 3), (2, 2)));

    let mut g = table(&d, 2);
    let gecko = put(&mut g, 0, 11);
    assert!(!perm(&g, gecko).has(TRAMPLE));
    act(&mut g, gecko, "+4/+4");
    assert_eq!((pt(&g, gecko), perm(&g, gecko).has(TRAMPLE)), ((9, 9), true));
    g.cleanup(0);
    assert_eq!((pt(&g, gecko), perm(&g, gecko).has(TRAMPLE)), ((5, 5), false));

    // Ingenious Leonin: another attacker; first strike for a Cat only.
    for (idx, first) in [(CUB, false), (10, true)] {
        let mut g = table(&d, 1);
        let leonin = put(&mut g, 0, 12);
        let friend = put(&mut g, 0, idx);
        let k = ability_of(&g, leonin, |a| a.text.contains("another target attacking"));
        assert!(!g.activate(0, leonin, k), "nothing attacks");
        g.in_combat = true;
        g.perms.iter_mut().filter(|x| x.is_creature()).for_each(|x| x.attacking = true);
        act(&mut g, leonin, "another target attacking");
        assert_eq!((pt(&g, friend), perm(&g, friend).has(FIRST_STRIKE)), ((3, 3), first));
        assert_eq!(pt(&g, leonin), (4, 4));
    }
}

#[test]
fn creatures_that_watch_the_board() {
    let d = deck(&["Greenhouse Propagator", "Hinterland Sanctifier", "Black Widow, Double Agent", "Crypt Feaster"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!(life(&g, 0), 0, "not itself");
    put(&mut g, 0, 8);
    assert_eq!(life(&g, 0), 1);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    put(&mut g, 0, 0);
    assert_eq!(life(&g, 0), 3, "both, for our creature only");
    assert_eq!(mana(&g), [(G, 1), (G, 1)], "the Propagator taps for green");

    for others in [0, 1] {
        let mut g = table(&d, 0);
        let widow = put(&mut g, 0, 9);
        let cub = put(&mut g, 0, CUB);
        assert!(perm(&g, widow).has(DEATHTOUCH) && !perm(&g, widow).has(MENACE));
        g.players[1].life = 2;
        if others == 1 {
            // Two attackers: neither alone.
            g.players[1].life = 5;
        }
        g.combat(0);
        let both = perm(&g, cub).tapped && perm(&g, widow).tapped;
        let x = [widow, cub].map(|id| perm(&g, id).clone());
        for y in &x {
            assert_eq!(y.has(MENACE) && y.has(FIRST_STRIKE), y.tapped && !both, "{:?}", g.log);
        }
    }

    for (cards, power) in [(6, 3), (7, 5)] {
        let mut g = table(&d, 0);
        let z = put(&mut g, 0, 10);
        assert!(perm(&g, z).has(MENACE));
        g.players[0].graveyard = vec![0; cards];
        trigger(&mut g, z, "seven or more cards");
        assert_eq!(pt(&g, z), (power, 4));
    }
}

#[test]
fn removal_on_entering_and_power_ups() {
    let d = deck(&["Reclamation Sage", "Hedron Archive", "Meteor Golem", "She-Hulk, Jade Defender", "Ninja of the Hand"]);
    let mut g = table(&d, 0);
    put(&mut g, 1, 8);
    put(&mut g, 1, CUB);
    put(&mut g, 0, 7);
    assert_eq!((count(&g, 1, 8), count(&g, 1, CUB)), (0, 1));
    put(&mut g, 0, 8);
    put(&mut g, 0, 7);
    assert_eq!(count(&g, 0, 8), 1, "may: our own stays");

    let mut g = table(&d, 0);
    put(&mut g, 0, 8);
    put(&mut g, 1, 0);
    put(&mut g, 0, 9);
    assert_eq!((count(&g, 0, 8), count(&g, 1, 0)), (1, 1), "no land, nothing of ours");
    put(&mut g, 1, CUB);
    put(&mut g, 0, 9);
    assert_eq!(count(&g, 1, CUB), 0);

    let mut g = table(&d, 2);
    let hulk = put(&mut g, 0, 10);
    assert!(perm(&g, hulk).has(REACH) && perm(&g, hulk).has(TRAMPLE));
    put(&mut g, 1, 8);
    let k = ability_of(&g, hulk, |a| a.text.contains("destroy up to one"));
    let cost = |g: &Game| g.activation_cost(0, g.idx(hulk).unwrap(), k).unwrap().total();
    let now = cost(&g);
    let i = g.idx(hulk).unwrap();
    g.perms[i].entered_turn = false;
    assert_eq!((now, cost(&g)), (2, 6), "{{4}}{{G}}{{G}} less {{3}}{{G}}");
    g.perms[i].entered_turn = true;
    act(&mut g, hulk, "destroy up to one");
    assert_eq!((pt(&g, hulk), count(&g, 1, 8)), ((5, 5), 0));
    assert!(!g.activate(0, hulk, k), "once only");

    let mut g = table(&d, 1);
    let ninja = put(&mut g, 0, 11);
    assert!(perm(&g, ninja).has(DEATHTOUCH));
    g.players[0].hand = vec![0];
    g.players[1].hand = vec![0, 1];
    act(&mut g, ninja, "each opponent discards");
    assert_eq!((g.players[0].hand.len(), g.players[1].hand.len(), pt(&g, ninja)), (1, 1, (3, 3)));
}

#[test]
fn returns_and_looks() {
    let d = deck(&["Shipwreck Dowser", "Elvish Regrower", "Lightshell Duo", "Wary Thespian", "Pelakka Wurm"]);
    let mut g = table(&d, 1);
    g.players[0].graveyard = vec![CUB, RITE, 0];
    let dowser = put(&mut g, 0, 7);
    assert_eq!((&g.players[0].hand[..], &g.players[0].graveyard[..]), (&[RITE][..], &[CUB, 0][..]));
    g.players[0].hand.clear();
    let duo = put(&mut g, 0, 9);
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!((pt(&g, dowser), pt(&g, duo)), ((4, 4), (4, 5)), "prowess");
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    cast(&mut g, CUB, CastOpts::default());
    assert_eq!((pt(&g, dowser), pt(&g, duo)), ((4, 4), (4, 5)), "not for a creature spell");
    g.cleanup(0);
    assert_eq!((pt(&g, dowser), pt(&g, duo)), ((3, 3), (3, 4)));

    let mut g = table(&d, 0);
    g.players[0].graveyard = vec![RITE, 11];
    put(&mut g, 0, 8);
    assert_eq!((&g.players[0].hand[..], &g.players[0].graveyard[..]), (&[11][..], &[RITE][..]), "a permanent card");

    // Short of lands: expensive cards go to the graveyard, lands stay.
    let mut g = table(&d, 0);
    g.players[0].library = vec![0, 11, 11].into();
    put(&mut g, 0, 9);
    assert_eq!((&g.players[0].library[..], &g.players[0].graveyard[..]), (&[0][..], &[11, 11][..]));
    let mut g = table(&d, 0);
    g.players[0].library = vec![0, 11, 11, 11].into();
    let t = put(&mut g, 0, 10);
    assert_eq!(g.players[0].graveyard, [11]);
    kill(&mut g, t);
    assert_eq!((g.players[0].graveyard.len(), g.players[0].library.len()), (3, 2), "again as it dies");
}

#[test]
fn equipment_and_vehicles() {
    let d = deck(&["Ragged Short Spear", "Orcrist, Goblin-cleaver", "Dependable Quinjet", "Cultivator's Caravan", "Worn Powerstone", "Pelakka Wurm"]);
    let mut g = table(&d, 1);
    let spear = put(&mut g, 0, 7);
    assert_eq!(drawn(&g, 0), 0, "nothing to discard");
    g.players[0].hand = vec![0];
    put(&mut g, 0, 7);
    let (gone, new) = (g.players[0].graveyard.len(), drawn(&g, 0));
    assert!((gone, new) == (1, 2) || (gone, new) == (0, 0), "{gone} {new}");
    let cub = put(&mut g, 0, CUB);
    assert!(g.equip(0, spear, cub));
    g.recalc();
    assert_eq!((pt(&g, cub), g.mana_available(0)), ((4, 2), 2));

    let mut g = table(&d, 1);
    let sword = put(&mut g, 0, 8);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, CUB);
    put(&mut g, 0, 12);
    assert!(g.equip(0, sword, cub));
    g.recalc();
    assert_eq!((pt(&g, cub), perm(&g, cub).has(TRAMPLE)), ((4, 4), true));
    trigger(&mut g, sword, "choose a creature type");
    let treasures = g.perms.iter().filter(|x| x.tok == Tok::Treasure).count();
    assert_eq!(treasures, 2, "the Bears, not the Wurm");

    for (idx, need) in [(9, 4), (10, 3)] {
        let mut g = table(&d, 0);
        let v = put(&mut g, 0, idx);
        assert!(!perm(&g, v).is_creature());
        assert_eq!(mana(&g), [(0b11111, 1)]);
        let a = put(&mut g, 0, CUB);
        assert!(!g.crew(0, v), "power 2 of {need}");
        let b = put(&mut g, 0, CUB);
        assert!(g.crew(0, v));
        g.recalc();
        assert!(perm(&g, v).is_creature() && perm(&g, a).tapped && perm(&g, b).tapped);
        assert_eq!(pt(&g, v), if idx == 9 { (3, 3) } else { (5, 5) });
        assert_eq!(perm(&g, v).has(FLYING), idx == 9);
    }

    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 11);
    assert!(perm(&g, s).tapped);
    untap(&mut g);
    assert_eq!(mana(&g), [(COLORLESS, 2)]);
}

#[test]
fn jace_cards_and_small_spells() {
    let d = deck(&["Way of the Paradox", "Protege's Awakening", "Pym Particles", "Artifist Acumen", "Take Up the Shield", "Sure Strike"]);
    let jace = |g: &Game| g.perms.iter().filter(|x| x.is(T_PLANESWALKER)).map(|x| x.loyalty as i32).collect::<Vec<_>>();
    let mut g = table(&d, 2);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!((jace(&g), life(&g, 0)), (vec![5], 0));
    let id = g.perms.iter().find(|x| x.is(T_PLANESWALKER)).unwrap().id;
    let k = ability_of(&g, id, |a| a.text.contains("draw a card"));
    assert!(g.activate(0, id, k), "{:?}", g.log);
    g.run_pending();
    assert_eq!((jace(&g), life(&g, 0), drawn(&g, 0)), (vec![2], 1, 1), "a life for a loyalty ability");
    let mut g = table(&d, 2);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!((jace(&g), drawn(&g, 0)), (vec![6], 1));

    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    let other = put(&mut g, 1, CUB);
    cast(&mut g, 9, CastOpts::default());
    assert!(perm(&g, cub).has(VIGILANCE) && perm(&g, cub).has(UNBLOCKABLE));
    assert_eq!(drawn(&g, 0), 1);
    cast(&mut g, 10, CastOpts::default());
    assert!(perm(&g, cub).has(FIRST_STRIKE) && !perm(&g, other).has(FIRST_STRIKE));
    assert_eq!(drawn(&g, 0), 2);
    g.cleanup(0);
    assert!(![VIGILANCE, UNBLOCKABLE, FIRST_STRIKE].iter().any(|&k| perm(&g, cub).has(k)));

    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 11, CastOpts::default());
    let has = |g: &Game| (perm(g, cub).has(LIFELINK), perm(g, cub).has(INDESTRUCTIBLE));
    assert_eq!((pt(&g, cub), has(&g)), ((3, 3), (true, true)));
    g.cleanup(0);
    assert_eq!((pt(&g, cub), has(&g)), ((3, 3), (false, false)));
    untap(&mut g);
    cast(&mut g, 12, CastOpts::default());
    assert_eq!((pt(&g, cub), perm(&g, cub).has(FIRST_STRIKE)), ((6, 3), true));
}

#[test]
fn extra_land_and_the_tax_on_targets() {
    let d = deck(&["Ruric Thar, Biomagus", "Luminous Rebuke", "Kiora of Fire and Ashes", "Way of the Paradox"]);
    let mut g = table(&d, 1);
    let ruric = put(&mut g, 1, 7);
    assert!(perm(&g, ruric).has(FLYING));
    let i = g.idx(ruric).unwrap();
    g.perms[i].tapped = true;
    let free = g.mana_available(0);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!((count(&g, 1, 7), drawn(&g, 1)), (0, 1), "its controller drew for the target");
    assert_eq!(free - g.mana_available(0), 2, "{{3}} less for a tapped creature");

    let mut g = table(&d, 1);
    put(&mut g, 1, CUB);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!((count(&g, 1, CUB), g.mana_available(0)), (0, 0), "full price");

    let mut g = table(&d, 1);
    let ruric = put(&mut g, 0, 7);
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!(pt(&g, ruric), (6, 8), "prowess twice");

    let mut g = table(&d, 2);
    let kiora = put(&mut g, 0, 9);
    assert_eq!(tokens(&g, 0), [(5, 5)]);
    let k = ability_of(&g, kiora, |a| matches!(a.trig, Trig::Activated { .. }));
    assert!(g.activate(0, kiora, k), "{:?}", g.log);
    g.run_pending();
    assert_eq!(tokens(&g, 0), [(5, 5), (5, 5)]);
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.has(FLYING)));
}

#[test]
fn roll_roll_roll_roll_blinks() {
    let d = deck(&["Roll-Roll-Roll-Roll", "Inspiring Overseer"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 8);
    assert_eq!(drawn(&g, 0), 1);
    let saga = put(&mut g, 0, 7);
    if drawn(&g, 0) == 1 && count(&g, 0, 8) == 1 {
        trigger(&mut g, saga, "exile up to one");
    }
    assert_eq!(count(&g, 0, 8), 0, "{:?}", g.log);
    g.phase_triggers(0, Phase::End);
    g.run_pending();
    assert_eq!((count(&g, 0, 8), drawn(&g, 0)), (1, 2), "back at the end step, entering again: {:?}", g.log);
}

/// Each counterspell on a spell it may target and on one it may not.
#[test]
fn counterspells_stop_what_they_name() {
    for (name, spell, countered) in [
        ("Refute", 8, true),
        ("Refute", 9, true),
        ("Negate", 8, false),
        ("Negate", 9, true),
        ("Essence Scatter", 8, true),
        ("Essence Scatter", 9, false),
        ("Flashfreeze", 8, true),
        ("Flashfreeze", 10, false),
    ] {
        let d = deck(&[name, "Pelakka Wurm", "Overwrite the Multiverse", "Serra Angel"]);
        let mut g = table(&d, 3);
        for _ in 0..4 {
            put(&mut g, 1, 2);
        }
        put(&mut g, 0, CUB);
        put(&mut g, 1, CUB);
        g.players[0].hand = vec![spell];
        g.players[1].hand = vec![7];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{name}");
        g.run_pending();
        assert_eq!(g.players[1].hand.contains(&7), !countered, "{name} {spell}: {:?}", g.log);
        if countered {
            assert!(g.players[0].graveyard.contains(&spell) && count(&g, 0, spell) == 0);
        }
        if name == "Refute" {
            assert_eq!((drawn(&g, 1), g.players[1].graveyard.len()), (1, 2), "draws, then discards");
        }
    }
}

/// We Say Thee Nay!: {2}, or {4} with two power of creatures tapped for teamwork.
#[test]
fn we_say_thee_nay_taxes_more_with_teamwork() {
    let d = deck(&["We Say Thee Nay!", "Pelakka Wurm"]);
    for (team, spare, countered) in [(false, 1, true), (false, 2, false), (true, 3, true), (true, 4, false)] {
        let mut g = table(&d, 0);
        for _ in 0..7 + spare {
            put(&mut g, 0, 0);
        }
        put(&mut g, 1, 2);
        put(&mut g, 1, 2);
        let cub = put(&mut g, 1, CUB);
        g.perms.iter_mut().filter(|x| x.id == cub).for_each(|x| x.tapped = !team);
        g.players[0].hand = vec![8];
        g.players[1].hand = vec![7];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        // (A bot doesn't cast it at a spell whose controller can pay.)
        assert_eq!(count(&g, 0, 8) == 0, countered, "{team} {spare}: {:?}", g.log);
        if countered {
            assert_eq!(perm(&g, cub).tapped, true, "{team} {spare}: {:?}", g.log);
        }
    }
}

/// A cost of these symbols (W, U, B, R, G) and generic mana.
fn cost_of(pips: [u8; 5], generic: u8) -> Mana {
    let mut m = Mana::generic(generic as u32);
    m.pips = pips;
    m
}

/// "Add three mana of any one color" pays several symbols of one colour, and no second colour.
#[test]
fn several_mana_of_one_color() {
    let d = deck(&["Gilded Lotus", "Doc Samson, Super Psychiatrist", "Ramos, Dragon Engine", "New Horizons", "Hedron Archive"]);
    let can = |g: &Game, pips, generic| g.can_pay(0, &cost_of(pips, generic));
    let mut g = table(&d, 0);
    let lotus = put(&mut g, 0, 7);
    assert!(can(&g, [0, 3, 0, 0, 0], 0), "{{U}}{{U}}{{U}}");
    assert!(can(&g, [0, 0, 0, 0, 2], 1), "{{1}}{{G}}{{G}}");
    assert!(!can(&g, [0, 1, 0, 0, 1], 0), "{{U}}{{G}}");
    assert!(!can(&g, [0, 3, 0, 0, 0], 1), "only three mana");
    // Each of two Lotuses has its own colour; with a Forest the right one is found.
    let other = put(&mut g, 0, 7);
    assert!(can(&g, [0, 2, 0, 0, 2], 2));
    assert!(can(&g, [0, 1, 0, 3, 0], 1));
    assert!(!can(&g, [0, 1, 1, 0, 1], 0), "three colours");
    assert!(!can(&g, [0, 4, 0, 0, 1], 0), "four and one");
    let forest = put(&mut g, 0, 0);
    assert!(can(&g, [0, 3, 0, 2, 1], 0));
    assert!(can(&g, [3, 0, 0, 0, 4], 0), "the Forest and a Lotus make {{G}}");
    assert!(g.pay(0, &cost_of([0, 2, 0, 0, 0], 1)));
    assert_eq!([lotus, other].iter().filter(|&&i| perm(&g, i).tapped).count(), 1, "one Lotus pays it all");
    assert!(!perm(&g, forest).tapped);

    let mut g = table(&d, 0);
    let doc = put(&mut g, 0, 8);
    untap(&mut g);
    let n = perm(&g, doc).p as u8;
    assert!(can(&g, [0, 0, 0, 0, n], 0) && !can(&g, [0, 0, 1, 0, 1], 0), "Doc Samson's {n}");

    // Ramos: two of each colour, not ten of one.
    let mut g = table(&d, 0);
    let ramos = put(&mut g, 0, 9);
    let i = g.idx(ramos).unwrap();
    g.perms[i].counters = 5;
    assert!(can(&g, [2, 2, 2, 2, 2], 0) && can(&g, [0, 0, 0, 0, 2], 8));
    assert!(!can(&g, [0, 0, 0, 0, 3], 0));
    put(&mut g, 0, 0);
    assert!(can(&g, [1, 0, 0, 0, 3], 0), "a Forest makes the third");

    // {C}{C} from one source.
    let mut g = table(&d, 0);
    put(&mut g, 0, 11);
    let mut two = cost_of([0; 5], 0);
    two.colorless = 2;
    assert!(g.can_pay(0, &two));
    two.colorless = 3;
    assert!(!g.can_pay(0, &two));
}

/// The land under New Horizons: "add two mana of any one color".
#[test]
fn new_horizons_makes_one_color() {
    let d = deck(&["New Horizons"]);
    let mut g = table(&d, 0);
    let lands: Vec<u32> = (0..3).map(|_| put(&mut g, 0, 0)).collect();
    cast(&mut g, 7, CastOpts::default());
    let host = g.perms.iter().find_map(|x| x.attached).expect("on a land");
    // Only the enchanted land is left untapped.
    for x in g.perms.iter_mut().filter(|x| lands.contains(&x.id)) {
        x.tapped = x.id != host;
    }
    assert_eq!(mana(&g), [(W | U | B | R | G, 2)]);
    assert!(g.can_pay(0, &cost_of([0, 2, 0, 0, 0], 0)));
    assert!(!g.can_pay(0, &cost_of([0, 1, 0, 1, 0], 0)));
}

/// Baxter Building's "{4}, {T}: Add four mana in any combination of colors" pays every coloured
/// symbol, so the lands are free for its {4}.
#[test]
fn baxter_building_pays_all_the_symbols() {
    let d = deck(&["Baxter Building"]);
    // {U}{B}: both from the filter, not from the lands its {4} needs.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let lands: Vec<u32> = [1, 1, 3, 3].map(|c| put(&mut g, 0, c)).to_vec();
    let srcs = g.sources(0);
    let filtered = g.plan_payment_from(0, &cost_of([0, 1, 1, 0, 0], 0), &srcs).expect("{U}{B}");
    assert_eq!(filtered.0.len(), 1 + lands.len());
    for (land, pips) in [(1, [1, 0, 1, 1, 0]), (3, [1, 0, 1, 1, 0]), (0, [0, 0, 0, 2, 2])] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        for _ in 0..3 {
            put(&mut g, 0, land);
        }
        assert!(!g.can_pay(0, &cost_of(pips, 0)), "three lands can't pay its {{4}}");
        put(&mut g, 0, land);
        assert!(g.can_pay(0, &cost_of(pips, 0)));
        assert!(!g.can_pay(0, &cost_of(pips, 2)));
        assert!(g.pay(0, &cost_of(pips, 0)));
        assert!(g.perms.iter().all(|x| x.tapped));
    }
}
