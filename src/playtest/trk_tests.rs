//! Star Trek (TRK) cards against their printed text. The set isn't in the card pool: these
//! tests read its own file, `sets/TRK.json`.

use super::compile::Phase;
use super::league_cards_tests::{act, cast, count, drawn, kill, life, pt, table, tokens, trigger, CUB, RITE};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

pub(super) fn trk() -> &'static CardDb {
    static DB: std::sync::OnceLock<CardDb> = std::sync::OnceLock::new();
    DB.get_or_init(|| {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sets");
        CardDb::load(&dir.join("TRK.json")).unwrap()
    })
}

/// The test deck of `league_cards_tests::deck` (basics 0-4, Cub 5, Rite 6), then the Star
/// Trek cards `names` from 7, then `more`.
pub(super) fn deck_and(names: &[&str], more: Vec<Card>) -> Prepared {
    let db = trk();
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

pub(super) fn deck(names: &[&str]) -> Prepared {
    deck_and(names, Vec::new())
}

pub(super) fn charge(g: &mut Game, id: u32, n: i16) {
    let i = g.idx(id).unwrap();
    g.add_other_counters_raw(i, n);
    g.run_pending();
    g.recalc();
}

/// Taps creature `with` to station `ship` (every other creature is tapped for it).
pub(super) fn station(g: &mut Game, ship: u32, with: u32) {
    let tapped: Vec<(u32, bool)> = g.perms.iter().map(|x| (x.id, x.tapped)).collect();
    for x in g.perms.iter_mut().filter(|x| x.is_creature() && x.id != with) {
        x.tapped = true;
    }
    act(g, ship, "put charge counters equal to its power");
    for (id, t) in tapped {
        if let Some(i) = g.idx(id).filter(|_| id != with) {
            g.perms[i].tapped = t;
        }
    }
}

pub(super) fn has_station(g: &Game, p: usize, id: u32) -> bool {
    let i = g.idx(id).unwrap();
    let k = ability_of(g, id, |a| a.text.contains("put charge counters equal to its power"));
    g.activation_cost(p, i, k).is_some()
}

#[test]
fn station_makes_a_spacecraft_a_creature_at_its_level() {
    let d = deck_and(
        &["Suurok-Class Science Vessel"],
        vec![
            card("Ox", "{3}{G}", "Creature — Ox", "", Some(("3", "3"))),
            card("Wall", "{1}{G}", "Creature — Wall", "", Some(("0", "4"))),
        ],
    );
    let mut g = table(&d, 2);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(drawn(&g, 0), 1, "it draws a card as it enters");
    let ship = g.perms.last().unwrap().id;
    assert!(!perm(&g, ship).is_creature() && !perm(&g, ship).has(FLYING));
    assert!(!has_station(&g, 0, ship), "it can't tap itself, and there is no other creature");
    // A creature that arrived this turn can station (CR 702.184a: no {T} in the cost).
    let ox = put(&mut g, 0, 8);
    let i = g.idx(ox).unwrap();
    g.perms[i].sick = true;
    station(&mut g, ship, ox);
    assert!(perm(&g, ox).tapped);
    assert_eq!(perm(&g, ship).other_counters, 3);
    assert!(!perm(&g, ship).is_creature(), "3 of 5 counters");
    assert!(!has_station(&g, 0, ship), "the Ox is tapped");
    // An opponent's turn: only as a sorcery.
    let cub = put(&mut g, 0, CUB);
    g.active = 1;
    assert!(!has_station(&g, 0, ship));
    g.active = 0;
    station(&mut g, ship, cub);
    assert_eq!(perm(&g, ship).other_counters, 5);
    let x = perm(&g, ship);
    assert!(x.is_creature() && x.is(T_ARTIFACT) && x.has(FLYING));
    assert_eq!(pt(&g, ship), (3, 2));
    // A creature with no power adds nothing.
    let wall = put(&mut g, 0, 9);
    station(&mut g, ship, wall);
    assert!(perm(&g, wall).tapped);
    assert_eq!(perm(&g, ship).other_counters, 5);
    // Back in play it's a new object with no counters.
    kill(&mut g, ship);
    let again = put(&mut g, 0, 7);
    assert!(!perm(&g, again).is_creature());
}

/// The level at which each ship becomes a creature, its size and its keywords.
#[test]
fn every_ship_has_its_printed_level_size_and_keywords() {
    let ships: [(&str, i16, (i32, i32), u32); 15] = [
        ("Borg Cube", 12, (6, 6), FLYING),
        ("Class-F Shuttlecraft", 6, (2, 4), FLYING | VIGILANCE),
        ("D-7 Battle Cruiser", 8, (3, 3), FLYING),
        ("Enterprise NX-01", 6, (4, 3), FLYING | VIGILANCE),
        ("H.M.S. Bounty, Unlikely Timeship", 8, (3, 4), FLYING),
        ("Oberth-Class Starship", 6, (2, 2), FLYING),
        ("Romulan Bird-of-Prey", 8, (4, 4), FLYING),
        ("Sarcophagus, Ship of the Dead", 10, (4, 4), FLYING),
        ("Suurok-Class Science Vessel", 5, (3, 2), FLYING),
        ("U.S.S. Cerritos, Following Up", 6, (4, 4), FLYING),
        ("U.S.S. Discovery, at Black Alert", 6, (5, 5), FLYING),
        ("U.S.S. Enterprise-A, Free Spirit", 6, (5, 5), FLYING | LIFELINK),
        ("U.S.S. Enterprise-D, Galaxy-Class", 7, (4, 5), FLYING | VIGILANCE),
        ("U.S.S. Excelsior, Cutting Edge", 8, (4, 4), FLYING),
        ("U.S.S. Voyager, Lone Wanderer", 8, (3, 3), FLYING | VIGILANCE),
    ];
    for (name, level, size, kws) in ships {
        let d = deck(&[name]);
        let mut g = table(&d, 0);
        let ship = put(&mut g, 0, 7);
        charge(&mut g, ship, level - 1);
        let x = perm(&g, ship);
        assert!(!x.is_creature() && x.eff_kw & kws == 0, "{name} at {} counters", level - 1);
        charge(&mut g, ship, 1);
        let x = perm(&g, ship);
        assert!(x.is_creature() && x.eff_kw & kws == kws, "{name} at {level} counters");
        assert_eq!(x.eff_kw & !kws & (FLYING | VIGILANCE | LIFELINK), 0, "{name}");
        assert_eq!(pt(&g, ship), size, "{name}");
        assert_eq!(count(&g, 0, 7), 1);
    }
}

#[test]
fn ships_do_their_work_as_they_enter() {
    let d = deck(&[
        "Class-F Shuttlecraft",
        "Enterprise NX-01",
        "Oberth-Class Starship",
        "U.S.S. Cerritos, Following Up",
        "U.S.S. Enterprise-A, Free Spirit",
        "U.S.S. Excelsior, Cutting Edge",
        "U.S.S. Voyager, Lone Wanderer",
    ]);
    // Class-F Shuttlecraft: one mana of any colour.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!(g.sources(0).len(), 1);
    assert_eq!(g.sources(0)[0].1 & 0b11111, 0b11111);

    // Enterprise NX-01: an opponent's creature is tapped with a stun counter.
    let mut g = table(&d, 0);
    let mine = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    put(&mut g, 0, 8);
    assert!(perm(&g, theirs).tapped && perm(&g, theirs).stun == 1);
    assert!(!perm(&g, mine).tapped);

    // Oberth-Class Starship: a basic Plains to hand.
    let mut g = table(&d, 0);
    g.players[0].library = vec![0, 2, 1, 3, 4].into();
    put(&mut g, 0, 9);
    assert_eq!(g.players[0].hand, [1]);
    assert_eq!(g.players[0].library.len(), 4);
    let mut g = table(&d, 0);
    g.players[0].library = vec![0, 2, 3, 4].into();
    put(&mut g, 0, 9);
    assert!(g.players[0].hand.is_empty(), "only a Plains");

    // Two and three 1/1 red Officers.
    for (idx, n) in [(10, 2), (11, 3)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, idx);
        assert_eq!(tokens(&g, 0), vec![(1, 1); n]);
        for x in g.perms.iter().filter(|x| x.is_token()) {
            assert_eq!(x.colors, 1 << 3, "red");
            assert_eq!(x.subtypes, ["officer"]);
        }
    }
    let mut g = table(&d, 0);
    let a = put(&mut g, 0, 11);
    assert_eq!(perm(&g, a).ward, 2);

    // U.S.S. Excelsior: a tapped creature an opponent controls.
    let mut g = table(&d, 0);
    let up = put(&mut g, 1, CUB);
    put(&mut g, 0, 12);
    assert!(g.idx(up).is_some(), "it's untapped");
    let mine = put(&mut g, 0, CUB);
    let down = put(&mut g, 1, CUB);
    for id in [mine, down] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
    }
    put(&mut g, 0, 12);
    assert!(g.idx(down).is_none() && g.idx(up).is_some() && g.idx(mine).is_some());

    // U.S.S. Voyager: the next two lands onto the battlefield tapped, the rest to the bottom.
    let mut g = table(&d, 0);
    g.players[0].library = vec![3, CUB, 0, RITE, 2, CUB].into();
    // (The top of the library is its end.)
    put(&mut g, 0, 13);
    let lands: Vec<_> = g.perms.iter().filter(|x| x.is(T_LAND)).collect();
    assert_eq!(lands.len(), 2, "{:?}", g.log);
    assert!(lands.iter().all(|x| x.tapped));
    assert_eq!((count(&g, 0, 0), count(&g, 0, 2)), (1, 1));
    assert_eq!(g.players[0].library.len(), 4);
    assert_eq!(g.players[0].library[2..], [3, CUB], "the revealed cards went under the rest");
}

#[test]
fn d7_battle_cruiser_makes_a_warrior_each_combat_from_three_counters() {
    let d = deck(&["D-7 Battle Cruiser"]);
    let mut g = table(&d, 0);
    let ship = put(&mut g, 0, 7);
    charge(&mut g, ship, 2);
    g.phase_triggers(0, Phase::Combat);
    assert!(tokens(&g, 0).is_empty());
    charge(&mut g, ship, 1);
    g.phase_triggers(1, Phase::Combat);
    assert!(tokens(&g, 0).is_empty(), "only on its controller's turn");
    g.phase_triggers(0, Phase::Combat);
    assert_eq!(tokens(&g, 0), [(2, 1)]);
    let w = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert!(w.has(HASTE) && w.colors == 1 << 3);
    assert_eq!(w.subtypes, ["warrior", "klingon"]);
    g.sacrifice_end_step_tokens();
    assert!(tokens(&g, 0).is_empty(), "sacrificed at the end step");
    assert_eq!(perm(&g, ship).other_counters, 3);
}

#[test]
fn romulan_bird_of_prey_hides_and_charges_until_it_is_a_creature() {
    let d = deck(&["Romulan Bird-of-Prey"]);
    let mut g = table(&d, 6);
    let ship = put(&mut g, 0, 7);
    assert!(perm(&g, ship).has(HEXPROOF));
    cast(&mut g, CUB, CastOpts::default());
    assert_eq!(perm(&g, ship).other_counters, 0, "a creature spell");
    for n in 1..=4 {
        cast(&mut g, RITE, CastOpts::default());
        assert_eq!(perm(&g, ship).other_counters, 2 * n);
    }
    let x = perm(&g, ship);
    assert!(x.is_creature() && x.has(FLYING) && !x.has(HEXPROOF));
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!(perm(&g, ship).other_counters, 8, "a creature now");
}

#[test]
fn sarcophagus_charges_as_creatures_die() {
    let d = deck(&["Sarcophagus, Ship of the Dead"]);
    let mut g = table(&d, 0);
    let ship = put(&mut g, 0, 7);
    let mine = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    g.recalc();
    assert_eq!((pt(&g, mine), pt(&g, theirs)), ((3, 2), (2, 2)));
    kill(&mut g, theirs);
    kill(&mut g, mine);
    assert_eq!(perm(&g, ship).other_counters, 2, "anyone's creature");
    charge(&mut g, ship, 8);
    assert_eq!(pt(&g, ship), (4, 4), "other creatures only");
    let mine = put(&mut g, 0, CUB);
    kill(&mut g, mine);
    assert_eq!(perm(&g, ship).other_counters, 10, "a creature now");
}

/// "Strange new worlds" counts lands with different names, "federation" creature types among
/// non-Borg creatures (each ability word means nothing by itself).
#[test]
fn land_names_and_creature_types_are_counted() {
    let d = deck_and(
        &[
            "The Traveler",
            "Captain Pike, Fullness of Time",
            "Species 8472",
            "Excalbian Gamemaster",
            "Deep Space Scan",
            "Pah-Wraith",
            "The Destruction of Praxis",
            "Sarek, Federation Ambassador",
            "Captain Jonathan Archer",
            "Class-F Shuttlecraft",
        ],
        vec![
            card("Drone", "{1}", "Artifact Creature — Borg Human", "", Some(("1", "1"))),
            card("Pair", "{1}{G}", "Creature — Vulcan Human", "", Some(("1", "9"))),
        ],
    );
    let mut g = table(&d, 2); // ten lands, five names
    let (traveler, pike) = (put(&mut g, 0, 7), put(&mut g, 0, 8));
    g.recalc();
    assert_eq!((pt(&g, traveler), pt(&g, pike)), ((5, 3), (5, 5)));
    g.make_item(0, "planet");
    g.make_item(0, "planet");
    put(&mut g, 1, 0);
    g.recalc();
    assert_eq!((pt(&g, traveler), pt(&g, pike)), ((6, 3), (6, 6)), "New Planet is one name");
    put(&mut g, 0, 9);
    assert_eq!(life(&g, 0), 6, "Species 8472");

    let mut g = table(&d, 2);
    put(&mut g, 0, 10);
    assert_eq!(tokens(&g, 0), vec![(1, 1); 5], "Excalbian Gamemaster");

    let mut g = table(&d, 2);
    cast(&mut g, 11, CastOpts::default());
    assert_eq!(drawn(&g, 0), 5, "Deep Space Scan");

    // Pah-Wraith: +X/+0 for the whole team as it attacks.
    let mut g = table(&d, 1);
    let wraith = put(&mut g, 0, 12);
    let cub = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    trigger(&mut g, wraith, "whenever ~ attacks");
    assert_eq!((pt(&g, wraith), pt(&g, cub), pt(&g, theirs)), ((9, 4), (7, 2), (2, 2)));
    g.cleanup(0);
    g.recalc();
    assert_eq!(pt(&g, cub), (2, 2));

    // The Destruction of Praxis: -X/-X for all creatures; Warriors only when X is 6 or more.
    let mut g = table(&d, 2);
    let (tough, cub) = (put(&mut g, 0, 18), put(&mut g, 1, CUB));
    cast(&mut g, 13, CastOpts::default());
    assert!(g.idx(cub).is_none());
    assert_eq!(pt(&g, tough), (-4, 4));
    assert!(tokens(&g, 0).is_empty(), "X is 5");
    let mut g = table(&d, 2);
    g.make_item(0, "planet");
    cast(&mut g, 13, CastOpts::default());
    assert_eq!(tokens(&g, 0).iter().filter(|t| **t == (2, 1)).count(), 2, "X is 6");
    assert!(g.perms.iter().filter(|x| x.is_token() && x.is_creature()).all(|x| x.has(HASTE)));

    // Creature types: Sarek (Vulcan Advisor), a Vulcan Human, a Bear; the Borg don't count
    // and "Spacecraft" isn't a creature type.
    let mut g = table(&d, 0);
    let sarek = put(&mut g, 0, 14);
    let n = |g: &Game, id| g.count_of(0, Some(id), "creature types among non-borg creatures you control");
    let own = n(&g, sarek).unwrap();
    put(&mut g, 0, 17);
    assert_eq!(n(&g, sarek), Some(own));
    put(&mut g, 0, CUB);
    put(&mut g, 0, CUB);
    let ship = put(&mut g, 0, 16);
    charge(&mut g, ship, 6);
    assert!(perm(&g, ship).is_creature());
    assert_eq!(n(&g, sarek), Some(own + 1));
    let vulcan = perm(&g, sarek).subtypes.iter().any(|s| s == "vulcan");
    put(&mut g, 0, 18);
    assert_eq!(n(&g, sarek), Some(own + 2 + !vulcan as i32));
}

#[test]
fn abilities_cost_less_for_each_land_name() {
    let d = deck(&["Suus Mahna Practitioner", "Astute Terraformer", "Warp Speed", "Cloak and Phaser"]);
    let mut g = table(&d, 1);
    let ids = [put(&mut g, 0, 7), put(&mut g, 0, 8), put(&mut g, 0, 9)];
    let cost = |g: &Game, id: u32, what: &str| {
        let k = ability_of(g, id, |a| a.text.contains(what));
        g.activation_cost(0, g.idx(id).unwrap(), k).map(|c| c.total())
    };
    let theirs = put(&mut g, 1, CUB);
    // Five names: {4}{U} is {U} (coloured mana stays), {6} is {1}, {7}{U}{U} is {2}{U}{U}.
    assert_eq!(cost(&g, ids[0], "tap target creature"), Some(1));
    assert_eq!(cost(&g, ids[1], "+2/+2"), Some(1));
    assert_eq!(cost(&g, ids[2], "draw two cards"), Some(4));
    act(&mut g, ids[0], "tap target creature");
    assert!(perm(&g, theirs).tapped);
    act(&mut g, ids[1], "+2/+2");
    assert_eq!(pt(&g, ids[1]), (4, 4));
    assert_eq!(cost(&g, ids[1], "+2/+2"), None, "only once each turn");

    // Cloak and Phaser, {8}{U}: {3}{U} with five names.
    let mut g = table(&d, 0);
    g.players[0].hand.push(10);
    let c = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(c.total(), 9);
    for i in 0..5 {
        put(&mut g, 0, i);
    }
    let c = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(c.total(), 4);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    assert_eq!(tokens(&g, 0), [(2, 2), (2, 2)]);
    let x = g.perms.last().unwrap();
    assert_eq!((x.colors, &x.subtypes[..]), (1 << 2, &["romulan".to_string()][..]));
}

#[test]
fn planets_and_anomalies() {
    let planets: [(&str, u8); 10] = [
        ("Andoria", 0b01010),
        ("Bajor", 0b01001),
        ("Cardassia Prime", 0b00101),
        ("Earth, Sector 001", 0b10010),
        ("Ferenginar", 0b10100),
        ("Orion", 0b11000),
        ("Qo'noS", 0b01100),
        ("Risa", 0b10001),
        ("Romulus", 0b00110),
        ("Vulcan", 0b00011),
    ];
    for (name, colors) in planets {
        let d = deck(&[name]);
        let mut g = table(&d, 0);
        let id = put(&mut g, 0, 7);
        assert!(perm(&g, id).tapped, "{name}");
        assert_eq!(life(&g, 0), 1, "{name}");
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = false;
        assert_eq!(g.sources(0), [(0, colors, 1, false)], "{name}");
        assert_eq!(perm(&g, id).subtypes, ["planet"]);
    }

    // Each Anomaly: {C}, then its effect and a tapped New Planet that taps for any colour.
    let names = ["Artificial Anomaly", "Gaseous Anomaly", "Spatial Anomaly", "Subspace Anomaly", "Temporal Anomaly"];
    let d = deck(&names);
    for (k, name) in names.iter().enumerate() {
        let mut g = table(&d, 2);
        let land = put(&mut g, 0, 7 + k as u16);
        let cub = put(&mut g, 1, CUB);
        assert!(g.sources(0).iter().any(|s| s.1 == COLORLESS), "{name}");
        if k == 4 {
            g.players[0].library = vec![0, RITE, RITE, CUB, RITE].into();
        }
        act(&mut g, land, "create a tapped planet");
        assert!(g.idx(land).is_none(), "{name} is sacrificed");
        let new: Vec<&Perm> = g.perms.iter().filter(|x| x.is_token() && x.is(T_LAND)).collect();
        assert_eq!(new.len(), 1, "{name}: {:?}", g.log);
        assert!(new[0].tapped && new[0].subtypes == ["planet"], "{name}");
        assert_eq!(g.perm_name(new[0]), "New Planet");
        match k {
            0 => assert_eq!((life(&g, 0), life(&g, 1)), (2, -2)),
            1 => assert_eq!(drawn(&g, 0), 2),
            2 => assert!(g.idx(cub).is_none()),
            3 => assert_eq!(tokens(&g, 0).iter().filter(|t| **t == (1, 1)).count(), 2),
            _ => {
                assert_eq!(g.players[0].hand, [CUB], "the only permanent card milled");
                assert_eq!(g.players[0].graveyard.len(), 4, "three Rites and the Anomaly");
            }
        }
        for x in g.perms.iter_mut() {
            x.tapped = false;
        }
        assert!(g.sources(0).iter().any(|s| g.perms[s.0].is_token() && s.1 == 0b11111 && !s.3));
    }
}

#[test]
fn land_makers_and_finders() {
    let d = deck(&[
        "David and Carol Marcus, Creators",
        "Stable Wormhole",
        "Saurian Explorer",
        "Genesis Effect",
        "Warp Speed",
        "Genesis Device",
        "Warp Core",
        "Vulcan",
        "Romulan Bird-of-Prey",
    ]);
    let planets = |g: &Game| g.perms.iter().filter(|x| x.is_token() && x.is(T_LAND)).count();
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!(planets(&g), 1);

    // Saurian Explorer: landfall sees the token it makes.
    let mut g = table(&d, 2);
    let saur = put(&mut g, 0, 9);
    let size = pt(&g, saur);
    act(&mut g, saur, "create a tapped planet");
    assert_eq!(planets(&g), 1);
    assert_eq!(pt(&g, saur), (size.0 + 2, size.1 + 2));

    // Genesis Effect: 6 damage, a land of its controller's, a New Planet.
    let mut g = table(&d, 1);
    let theirs = put(&mut g, 1, 9);
    let their_land = put(&mut g, 1, 0);
    cast(&mut g, 10, CastOpts::default());
    assert!(g.idx(theirs).is_none() && g.idx(their_land).is_some());
    assert_eq!(planets(&g), 1);
    assert_eq!(g.perms.iter().filter(|x| x.is(T_LAND) && x.ctrl == 0).count(), 5);

    // Warp Speed: a basic or a Planet card to hand; lands enter untapped.
    let mut g = table(&d, 0);
    g.players[0].library = vec![RITE, 14, CUB].into();
    put(&mut g, 0, 11);
    assert_eq!(g.players[0].hand, [14]);
    let vulcan = put(&mut g, 0, 14);
    assert!(!perm(&g, vulcan).tapped);
    let theirs = put(&mut g, 1, 14);
    assert!(perm(&g, theirs).tapped, "only its controller's lands");

    // Genesis Device: onto the battlefield tapped.
    let mut g = table(&d, 0);
    g.players[0].library = vec![RITE, 3, CUB].into();
    put(&mut g, 0, 12);
    assert!(g.perms.iter().any(|x| x.card == Some((0, 3)) && x.tapped));

    // Warp Core: a basic only, then two charge counters on a Spacecraft.
    let mut g = table(&d, 1);
    g.players[0].library = vec![RITE, 14, CUB].into();
    let ship = put(&mut g, 0, 15);
    let core = put(&mut g, 0, 13);
    assert!(g.players[0].hand.is_empty(), "a Planet card isn't a basic land");
    act(&mut g, core, "charge counters on target spacecraft");
    assert_eq!(perm(&g, ship).other_counters, 2);
}

/// research/sets/TRK_verdicts.tsv has every card of the set, and each one called exact names
/// a test that is here.
#[test]
fn every_card_has_a_verdict_and_every_exact_one_a_test() {
    let list = include_str!("../../research/sets/TRK_verdicts.tsv");
    let files = [
        ("trk_tests", include_str!("trk_tests.rs")),
        ("trk_card_tests", include_str!("trk_card_tests.rs")),
        ("trk_simple_tests", include_str!("trk_simple_tests.rs")),
        ("trk_mech_tests", include_str!("trk_mech_tests.rs")),
        ("trk_limit_tests", include_str!("trk_limit_tests.rs")),
        ("trk_rest_tests", include_str!("trk_rest_tests.rs")),
    ];
    let cards: Vec<Vec<&str>> = list.lines().skip(1).map(|l| l.split('\t').collect()).collect();
    assert_eq!(cards.len(), 306);
    for row in cards {
        let [name, verdict, test, left] = row[..] else { panic!("{row:?}") };
        match verdict {
            "exact" => {
                let (file, test) = test.split_once("::").unwrap();
                let text = files.iter().find(|f| f.0 == file).unwrap().1;
                let body = text.split(&format!("fn {test}(")).nth(1).unwrap_or_else(|| panic!("{name}: {test}"));
                let body = body.split("\n}\n").next().unwrap();
                let front = name.split(" // ").next().unwrap().replace('"', "\\\"");
                assert!(body.contains(&front), "{name}: not in {test}");
            }
            "partial" | "missing" => assert!(!left.is_empty(), "{name}"),
            _ => panic!("{name}: {verdict}"),
        }
    }
}
