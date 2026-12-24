//! Conformance tests behind the coverage audit (`coverage_audit.rs`): one or more tests per
//! audited ability that the coverage report calls exact, each checking the card's own
//! printed text against what the simulator does. Real cards from `data/cards.json`.

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

/// Real cards by name; basic land names are basics.
fn deck(db: &CardDb, names: &[&str]) -> Prepared {
    let basics = [
        ("Plains", 'W'),
        ("Island", 'U'),
        ("Swamp", 'B'),
        ("Mountain", 'R'),
        ("Forest", 'G'),
    ];
    let cards: Vec<Card> = names
        .iter()
        .map(|n| match basics.iter().find(|b| b.0 == *n) {
            Some(b) => Card::basic_land(b.0, b.1),
            None => db
                .get(n)
                .unwrap_or_else(|| panic!("{} not in db", n))
                .clone(),
        })
        .collect();
    prep(&cards)
}

/// Fires ability `k` of permanent `id` as if it triggered or was activated.
fn fire(g: &mut Game, id: u32, k: usize) {
    let i = g.idx(id).expect("on the battlefield");
    let p = g.perms[i].ctrl;
    g.pending.push(Pending {
        ctrl: p,
        source: Some(id),
        card: g.perms[i].card.unwrap(),
        back: g.perms[i].transformed,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    g.sba();
}

fn bear(name: &str, ty: &str) -> Card {
    card(name, "{1}{G}", ty, "", Some(("2", "2")))
}

fn hand_cost(g: &Game, p: usize, h: usize) -> u32 {
    g.cast_cost(p, Src::Hand(h), CastOpts::default())
        .expect("castable")
        .total()
}

// ------------------------------------------------------------ Dig: look at the top N

/// Avengers Tower: the top three, a Hero card among them to hand, the rest to the bottom.
#[test]
fn avengers_tower_takes_only_a_hero_from_the_top_three() {
    let db = db();
    let d = prep(&[
        db.get("Avengers Tower").unwrap().clone(),
        bear("Hero", "Creature — Human Hero"),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'G');
    let tower = put(&mut g, 0, 0);
    // Top (end of the list) three: Dragon, Hero, Dragon; a Forest under them.
    g.players[0].library = vec![3, 2, 1, 2].into();
    let k = ability_of(&g, tower, |a| a.text.contains("look at the top three"));
    fire(&mut g, tower, k);
    assert_eq!(
        g.players[0].hand,
        vec![1],
        "the Hero, not the better Dragon"
    );
    assert_eq!(g.players[0].library.len(), 3);
    assert_eq!(
        *g.players[0].library.last().unwrap(),
        3,
        "the rest went under: the Forest is on top now"
    );
    // No Hero among the three: nothing to hand.
    g.players[0].library = vec![1, 2, 3, 2].into();
    g.players[0].hand.clear();
    fire(&mut g, tower, k);
    assert!(
        g.players[0].hand.is_empty(),
        "the Hero was fourth from the top"
    );
    assert_eq!(*g.players[0].library.last().unwrap(), 1);
}

/// Vivien Reid [+1]: a creature or land card from the top four, the rest to the bottom.
#[test]
fn vivien_reid_takes_a_creature_or_land_card() {
    let db = db();
    let d = prep(&[
        db.get("Vivien Reid").unwrap().clone(),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        card("Relic", "{3}", "Artifact", "", None),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    let viv = put(&mut g, 0, 0);
    g.players[0].library = vec![1, 2, 3, 2].into();
    let k = ability_of(&g, viv, |a| a.text.starts_with("[+1]"));
    fire(&mut g, viv, k);
    assert_eq!(
        g.players[0].hand,
        vec![3],
        "the land, not the instant or the artifact"
    );
    assert_eq!(g.players[0].library.len(), 3);
}

// ------------------------------------------------------------ attack taxes

/// Dáin, Lord of the Iron Hills: {1} per attacker only while his controller has an
/// enduring story; Propaganda's {2} always.
#[test]
fn dain_taxes_attacks_only_with_an_enduring_story() {
    let db = db();
    let d = deck(&db, &["Dáin, Lord of the Iron Hills", "Propaganda"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert_eq!(g.attack_tax(0), 0, "no enduring story yet");
    g.players[0].enduring_story = true;
    assert_eq!(g.attack_tax(0), 1);
    assert_eq!(
        g.attack_tax(1),
        0,
        "attacks on the other player cost nothing"
    );
    put(&mut g, 0, 1);
    assert_eq!(g.attack_tax(0), 3, "Propaganda's {{2}} on top");
}

// ------------------------------------------------------------ plan counters

/// Political Triumph: each creature entering scries 1 and adds a plan counter; the fourth
/// sacrifices it, draws a card and puts a +1/+1 counter on each creature you control.
#[test]
fn political_triumph_goes_off_on_its_fourth_plan_counter() {
    let db = db();
    let d = prep(&[
        db.get("Political Triumph").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    let plan = put(&mut g, 0, 0);
    let mut bears = Vec::new();
    for _ in 0..3 {
        bears.push(put(&mut g, 0, 1));
    }
    assert_eq!(perm(&g, plan).other_counters, 3);
    assert!(g.players[0].hand.is_empty());
    bears.push(put(&mut g, 0, 1));
    assert!(g.idx(plan).is_none(), "sacrificed on the fourth");
    assert_eq!(g.players[0].hand.len(), 1, "drew a card");
    for b in bears {
        assert_eq!(perm(&g, b).counters, 1, "a +1/+1 counter on each creature");
    }
}

/// Death to Our Enemies: a tapped Treasure and a plan counter per noncreature spell; the
/// fourth sacrifices it and deals 7 damage divided among one or two targets.
#[test]
fn death_to_our_enemies_makes_treasure_and_deals_seven_on_the_fourth() {
    let db = db();
    let d = deck(&db, &["Death to Our Enemies", "Mountain"]);
    let mut g = game(&[&d, &d]);
    let plan = put(&mut g, 0, 0);
    let k = ability_of(&g, plan, |a| a.text.contains("treasure"));
    for _ in 0..3 {
        fire(&mut g, plan, k);
    }
    let treasures: Vec<&Perm> = g.perms.iter().filter(|x| x.is_token()).collect();
    assert_eq!(treasures.len(), 3);
    assert!(treasures.iter().all(|x| x.tapped), "tapped Treasures");
    let life = g.players[1].life;
    fire(&mut g, plan, k);
    assert!(g.idx(plan).is_none(), "sacrificed on the fourth");
    assert_eq!(g.players[1].life, life - 7, "7 damage to the opponent");
}

/// Doom Reigns Supreme: a Villain entering drains 1 and adds a plan counter; the fifth
/// sacrifices it, target opponent exiles their top five, and up to two spells are cast free.
#[test]
fn doom_reigns_supreme_casts_two_of_the_opponents_top_five() {
    let db = db();
    let d = prep(&[
        db.get("Doom Reigns Supreme").unwrap().clone(),
        card(
            "Doombot",
            "{2}",
            "Artifact Creature — Robot Villain",
            "",
            Some(("2", "2")),
        ),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    let doom = put(&mut g, 0, 0);
    for _ in 0..4 {
        put(&mut g, 0, 1);
    }
    assert_eq!(perm(&g, doom).other_counters, 4);
    assert_eq!((g.players[0].life, g.players[1].life), (34, 26));
    put(&mut g, 0, 2);
    assert_eq!(perm(&g, doom).other_counters, 4, "a Bear isn't a Villain");
    g.players[1].library = vec![2, 2, 2, 2, 2, 2].into();
    put(&mut g, 0, 1);
    assert!(g.idx(doom).is_none(), "sacrificed on the fifth");
    let stolen = g
        .perms
        .iter()
        .filter(|x| x.owner == 1 && x.ctrl == 0)
        .count();
    assert_eq!(stolen, 2, "two of the five cast, under our control");
    assert_eq!(g.players[1].library.len(), 1);
}

// ------------------------------------------------------------ counters

/// Captain Marvel's power-up: a +1/+1 counter and an indestructible counter.
#[test]
fn captain_marvel_power_up_adds_an_indestructible_counter() {
    let db = db();
    let d = deck(&db, &["Captain Marvel, Earth's Protector", "Plains"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 7, 'W');
    let cm = put(&mut g, 0, 0);
    let k = ability_of(&g, cm, |a| a.text.contains("indestructible counter"));
    assert!(g.activate(0, cm, k));
    let x = perm(&g, cm);
    assert_eq!(x.counters, 1);
    assert!(x.has(INDESTRUCTIBLE));
}

/// Captain America, Super-Soldier enters with a shield counter.
#[test]
fn captain_america_enters_with_a_shield_counter() {
    let db = db();
    let d = deck(&db, &["Captain America, Super-Soldier"]);
    let mut g = game(&[&d, &d]);
    let cap = put(&mut g, 0, 0);
    assert_eq!(perm(&g, cap).shield, 1);
    assert!(g.player_hexproof(0));
}

/// Sting, Bilbo's Sword: a hone counter for each creature target opponent controls, and it
/// attaches to a creature of ours (each hone counter: +1/+0).
#[test]
fn sting_hones_for_each_opposing_creature_and_attaches() {
    let db = db();
    let d = prep(&[
        db.get("Sting, Bilbo's Sword").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    let b = put(&mut g, 0, 1);
    for _ in 0..3 {
        put(&mut g, 1, 1);
    }
    let sting = put(&mut g, 0, 0);
    assert_eq!(perm(&g, sting).hone, 3);
    assert_eq!(perm(&g, sting).attached, Some(b));
    assert_eq!(perm(&g, b).p, 5, "2 + three hone counters");
}

/// Beorn the Fierce: a trample counter on a creature of ours, which becomes a Bear (and
/// gets Beorn's +2/+2 for other Bears).
#[test]
fn beorn_gives_a_trample_counter_and_makes_a_bear() {
    let db = db();
    let d = prep(&[
        db.get("Beorn the Fierce").unwrap().clone(),
        bear("Elf", "Creature — Elf"),
    ]);
    let mut g = game(&[&d, &d]);
    let beorn = put(&mut g, 0, 0);
    let elf = put(&mut g, 0, 1);
    let k = ability_of(&g, beorn, |a| a.text.contains("trample counter"));
    fire(&mut g, beorn, k);
    let x = perm(&g, elf);
    assert!(x.has(TRAMPLE), "the counter goes where trample is new");
    assert!(x.subtypes.iter().any(|s| s == "bear"));
    assert_eq!(x.p, 4, "another Bear: +2/+2");
}

/// Hapatra, the Desert Frost: for each opponent, up to one creature tapped with a stun
/// counter.
#[test]
fn hapatra_taps_and_stuns_one_creature_per_opponent() {
    let db = db();
    let d = prep(&[
        db.get("Hapatra, the Desert Frost").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d, &d]);
    let a = put(&mut g, 1, 1);
    let b = put(&mut g, 1, 1);
    let c = put(&mut g, 2, 1);
    put(&mut g, 0, 0);
    let stunned: Vec<u32> = [a, b, c]
        .into_iter()
        .filter(|&id| perm(&g, id).tapped && perm(&g, id).stun == 1)
        .collect();
    assert_eq!(stunned.len(), 2, "one per opponent");
    assert!(stunned.contains(&c), "the second opponent's only creature");
}

/// Chandra, Chill of Compliance [-X]: taps the target and puts X stun counters on it.
#[test]
fn chandra_chill_minus_x_taps_and_stuns_x() {
    let db = db();
    let d = prep(&[
        db.get("Chandra, Chill of Compliance").unwrap().clone(),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let ch = put(&mut g, 0, 0);
    let dragon = put(&mut g, 1, 1);
    let k = ability_of(&g, ch, |a| a.text.starts_with("[-x]"));
    let i = g.idx(ch).unwrap();
    g.perms[i].loyalty = 5;
    g.pending.push(Pending {
        ctrl: 0,
        source: Some(ch),
        card: (0, 0),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: Some(3),
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    let x = perm(&g, dragon);
    assert!(x.tapped);
    assert_eq!(x.stun, 3);
}

// ------------------------------------------------------------ characteristic-defining P/T

/// Super-Adaptoid's power is the number of legendary creatures you control (itself too);
/// Enigma Drake's the instants and sorceries in your graveyard; Mirkwood Pathmaker's power
/// and toughness the lands you control.
#[test]
fn power_set_by_counting() {
    let db = db();
    let d = prep(&[
        db.get("Super-Adaptoid").unwrap().clone(),
        card(
            "Hero",
            "{1}{W}",
            "Legendary Creature — Human",
            "",
            Some(("2", "2")),
        ),
        db.get("Enigma Drake").unwrap().clone(),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        db.get("Mirkwood Pathmaker").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        bear("Bear", "Creature — Bear"),
        card(
            "Heroine",
            "{1}{W}",
            "Legendary Creature — Human",
            "",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let sa = put(&mut g, 0, 0);
    assert_eq!(perm(&g, sa).p, 1, "itself");
    put(&mut g, 0, 1);
    put(&mut g, 0, 7);
    put(&mut g, 0, 6);
    put(&mut g, 1, 1);
    assert_eq!(
        perm(&g, sa).p,
        3,
        "two more of ours; not the Bear, not theirs"
    );
    let drake = put(&mut g, 0, 2);
    g.players[0].graveyard = vec![3, 3, 6];
    g.recalc();
    assert_eq!(perm(&g, drake).p, 2);
    // (With no lands it would enter as a 0/0 and die.)
    lands(&mut g, 0, 2, 'G');
    lands(&mut g, 1, 2, 'G');
    let path = put(&mut g, 0, 4);
    lands(&mut g, 0, 1, 'G');
    let x = perm(&g, path);
    assert_eq!((x.p, x.t), (3, 3));
}

// ------------------------------------------------------------ costs

/// The Ghaltas and The Lord of the Eagles cost {X} less: the greatest toughness, the
/// greatest power, the total power, the total power of fliers among creatures you control.
#[test]
fn ghaltas_and_the_lord_of_the_eagles_cost_x_less() {
    let db = db();
    let d = prep(&[
        db.get("Ghalta the Immovable").unwrap().clone(),
        db.get("Ghalta the Unstoppable").unwrap().clone(),
        db.get("Ghalta, Primal Hunger").unwrap().clone(),
        db.get("The Lord of the Eagles").unwrap().clone(),
        card(
            "Wall",
            "{1}{W}",
            "Creature — Wall",
            "Defender",
            Some(("0", "5")),
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Bird",
            "{1}{U}",
            "Creature — Bird",
            "Flying",
            Some(("2", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![0, 1, 2, 3];
    let full: Vec<u32> = (0..4).map(|h| hand_cost(&g, 0, h)).collect();
    put(&mut g, 0, 4);
    put(&mut g, 0, 5);
    put(&mut g, 0, 6);
    put(&mut g, 1, 5);
    let now: Vec<u32> = (0..4).map(|h| hand_cost(&g, 0, h)).collect();
    assert_eq!(full[0] - now[0], 5, "Immovable: the Wall's toughness");
    assert_eq!(full[1] - now[1], 3, "Unstoppable: the Ogre's power");
    assert_eq!(full[2] - now[2], 5, "Primal Hunger: 0 + 3 + 2, not theirs");
    assert_eq!(full[3] - now[3], 2, "Lord of the Eagles: the Bird only");
}

/// Hulk, Gamma Goliath: other creatures' power-up abilities cost {3} less, not his own.
#[test]
fn hulk_reduces_other_creatures_power_up() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Hulk, Gamma Goliath",
            "Captain Marvel, Earth's Protector",
            "Plains",
        ],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 8, 'W');
    let cm = put(&mut g, 0, 1);
    let i = g.idx(cm).unwrap();
    // (Not the turn she entered: that turn her mana cost comes off too.)
    g.perms[i].entered_turn = false;
    let k = ability_of(&g, cm, |a| a.text.contains("indestructible counter"));
    let before = g.activation_cost(0, i, k).expect("payable").total();
    let hulk = put(&mut g, 0, 0);
    let hi = g.idx(hulk).unwrap();
    g.perms[hi].entered_turn = false;
    let i = g.idx(cm).unwrap();
    let after = g.activation_cost(0, i, k).expect("payable").total();
    assert_eq!(before - after, 3);
    let hi = g.idx(hulk).unwrap();
    let hk = ability_of(&g, hulk, |a| a.text.contains("five +1/+1 counters"));
    let own = g.activation_cost(0, hi, hk).map(|c| c.total());
    assert!(
        own.is_none_or(|c| c == 8),
        "not his own power-up: {:?}",
        own
    );
}

/// Traxos, Academy Guardian costs {2} less once a noncreature spell was cast this turn.
#[test]
fn traxos_costs_two_less_after_a_noncreature_spell() {
    let db = db();
    let d = deck(&db, &["Traxos, Academy Guardian"]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![0];
    let full = hand_cost(&g, 0, 0);
    g.players[0].noncreature_spells_turn = 1;
    assert_eq!(full - hand_cost(&g, 0, 0), 2);
}

// ------------------------------------------------------------ rules statics

/// Koma and Ruric Thar can't be countered.
#[test]
fn koma_and_ruric_thar_cant_be_countered() {
    let db = db();
    let d = deck(
        &db,
        &["Koma, World-Eater", "Ruric Thar, Magecrusher", "Swamp"],
    );
    let g = game(&[&d, &d]);
    for k in 0..2 {
        assert!(g.uncounterable(0, &g.players[0].cards[k], T_CREATURE));
    }
}

/// Garruk, Veiled Butcher: an opponent's creature that would die is exiled instead; ours
/// still die.
#[test]
fn garruk_exiles_opponents_dying_creatures() {
    let db = db();
    let d = prep(&[
        db.get("Garruk, Veiled Butcher").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let theirs = put(&mut g, 1, 1);
    let ours = put(&mut g, 0, 1);
    for id in [theirs, ours] {
        let i = g.idx(id).unwrap();
        g.damage_perm(i, 5, false);
    }
    g.sba();
    assert!(g.idx(theirs).is_none() && g.idx(ours).is_none());
    assert_eq!(g.players[1].exile, vec![1]);
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(g.players[0].graveyard, vec![1], "ours dies as usual");
}

/// Captain Mar-Vell: spells at instant speed only once an opponent has cast a spell this
/// turn.
#[test]
fn captain_mar_vell_gives_flash_after_an_opponents_spell() {
    let db = db();
    let d = prep(&[
        db.get("Captain Mar-Vell, Space-Born").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let bear_card = g.players[0].cards[1].clone();
    assert!(!ai::has_flash(&g, 0, &bear_card));
    g.players[0].spells_this_turn = 1;
    assert!(
        !ai::has_flash(&g, 0, &bear_card),
        "our own spell doesn't count"
    );
    g.players[1].spells_this_turn = 1;
    assert!(ai::has_flash(&g, 0, &bear_card));
    assert!(!ai::has_flash(&g, 1, &bear_card), "not for the opponent");
}

/// Thranduil's Company: an extra land drop only while you control another Elf; Loot,
/// Exuberant Explorer: always.
#[test]
fn extra_land_drops_with_and_without_a_condition() {
    let db = db();
    let d = prep(&[
        db.get("Thranduil's Company").unwrap().clone(),
        bear("Elf", "Creature — Elf"),
        db.get("Loot, Exuberant Explorer").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert_eq!(g.land_drops(0), 1, "no other Elf");
    put(&mut g, 0, 1);
    assert_eq!(g.land_drops(0), 2);
    put(&mut g, 0, 2);
    assert_eq!(g.land_drops(0), 3);
    assert_eq!(g.land_drops(1), 1);
}

/// Surveillance Phantasm attacks despite defender only once you've scried or surveilled
/// this turn.
#[test]
fn surveillance_phantasm_attacks_after_a_scry() {
    let db = db();
    let d = deck(&db, &["Surveillance Phantasm"]);
    let mut g = game(&[&d, &d]);
    let ph = put(&mut g, 0, 0);
    let i = g.idx(ph).unwrap();
    assert!(!g.can_attack(i));
    ai::scry(&mut g, 0, 1, false);
    let i = g.idx(ph).unwrap();
    assert!(g.can_attack(i));
}

// ------------------------------------------------------------ damage doublers

/// Mjölnir: the equipped creature's damage is doubled, nobody else's.
#[test]
fn mjolnir_doubles_only_the_equipped_creatures_damage() {
    let db = db();
    let d = prep(&[
        db.get("Mjölnir, Hammer of Thor").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 1);
    let m = put(&mut g, 0, 0);
    let i = g.idx(m).unwrap();
    g.perms[i].attached = Some(a);
    g.recalc();
    let at = |id: u32| Attack {
        attacker: id,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    };
    g.damage_step(0, &[at(a), at(b)], false);
    assert_eq!(g.players[1].life, 30 - 4 - 2);
}

// ------------------------------------------------------------ impulse draws

/// Daredevil: on an attack the top card is exiled, playable this turn; a Hero card gives
/// him +2/+1.
#[test]
fn daredevil_exiles_the_top_card_and_grows_for_a_hero() {
    let db = db();
    let d = prep(&[
        db.get("Daredevil, Man Without Fear").unwrap().clone(),
        bear("Hero", "Creature — Human Hero"),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let dd = put(&mut g, 0, 0);
    let k = ability_of(&g, dd, |a| a.text.contains("whenever you attack"));
    let (p, t) = (perm(&g, dd).p, perm(&g, dd).t);
    g.players[0].library = vec![2, 1].into();
    fire(&mut g, dd, k);
    assert_eq!(g.players[0].playable.len(), 1);
    assert_eq!((perm(&g, dd).p, perm(&g, dd).t), (p + 2, t + 1), "a Hero");
    g.cleanup(0);
    g.recalc();
    assert!(g.players[0].playable.is_empty(), "this turn only");
    fire(&mut g, dd, k);
    assert_eq!(
        (perm(&g, dd).p, perm(&g, dd).t),
        (p, t),
        "the Bear isn't a Hero"
    );
}

/// Thor, God of Thunder: the graveyard card stays playable until the end of our next turn.
#[test]
fn thor_card_is_playable_until_the_end_of_the_next_turn() {
    let db = db();
    let d = deck(
        &db,
        &["Thor, God of Thunder", "Lightning Strike", "Mountain"],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].graveyard = vec![1];
    put(&mut g, 0, 0);
    assert_eq!(g.players[0].playable.len(), 1);
    g.cleanup(0);
    assert_eq!(
        g.players[0].playable.len(),
        1,
        "still this round's next turn"
    );
    g.active = 1;
    g.cleanup(1);
    g.round += 1;
    g.active = 0;
    assert_eq!(
        g.players[0].playable.len(),
        1,
        "playable during the next turn"
    );
    g.cleanup(0);
    assert!(g.players[0].playable.is_empty(), "gone after it");
}

/// Chandra, Flameshaper [+2]: {R}{R}{R}, and one of the top three exiled cards playable
/// this turn.
#[test]
fn chandra_flameshaper_plus_two_makes_one_of_three_playable() {
    let db = db();
    let d = deck(
        &db,
        &["Chandra, Flameshaper", "Lightning Strike", "Mountain"],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ch = put(&mut g, 0, 0);
    g.players[0].library = vec![2, 1, 2, 2].into();
    let k = ability_of(&g, ch, |a| a.text.starts_with("[+2]"));
    fire(&mut g, ch, k);
    assert_eq!(g.players[0].exile.len(), 3);
    assert_eq!(g.players[0].playable.len(), 1, "choose one");
    assert_eq!(g.players[0].pool, 3);
}

/// Chandra, Torch of Defiance [+1]: the top card is exiled; cast it, or 2 damage to each
/// opponent.
#[test]
fn chandra_torch_casts_the_top_card_or_deals_two() {
    let db = db();
    let d = deck(
        &db,
        &["Chandra, Torch of Defiance", "Mountain", "Lightning Strike"],
    );
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let ch = put(&mut g, 0, 0);
    let k = ability_of(&g, ch, |a| a.text.starts_with("[+1]: exile"));
    // A land can't be cast: 2 damage to each opponent.
    g.players[0].library = vec![1].into();
    fire(&mut g, ch, k);
    assert_eq!((g.players[1].life, g.players[2].life), (28, 28));
    assert_eq!(g.players[0].exile, vec![1], "the land stays exiled");
}

// ------------------------------------------------------------ reveal until

/// Spinner of Souls: another nontoken creature of ours dying reveals until a creature card,
/// which goes to hand, the rest to the bottom.
#[test]
fn spinner_of_souls_finds_the_next_creature_card() {
    let db = db();
    let d = prep(&[
        db.get("Spinner of Souls").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let b = put(&mut g, 0, 1);
    g.players[0].library = vec![2, 1, 2, 2].into();
    let i = g.idx(b).unwrap();
    g.damage_perm(i, 5, false);
    g.sba();
    g.run_pending();
    assert_eq!(g.players[0].hand, vec![1]);
    assert_eq!(
        g.players[0].library.len(),
        3,
        "the two Forests went to the bottom"
    );
    assert_eq!(*g.players[0].library.last().unwrap(), 2);
}

// ------------------------------------------------------------ onto the battlefield

/// Loot, Exuberant Explorer: a creature card from the top six with mana value up to the
/// lands you control onto the battlefield; the rest to the bottom.
#[test]
fn loot_puts_a_creature_no_bigger_than_your_lands_onto_the_battlefield() {
    let db = db();
    let d = prep(&[
        db.get("Loot, Exuberant Explorer").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'G');
    let loot = put(&mut g, 0, 0);
    g.players[0].library = vec![1, 3, 1, 2, 2, 1, 2].into();
    let k = ability_of(&g, loot, |a| a.text.contains("top six"));
    fire(&mut g, loot, k);
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 3))),
        "the Bear (2 <= 6)"
    );
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 2))),
        "not a Dragon (7 > 6)"
    );
    assert_eq!(g.players[0].library.len(), 6);
    assert_eq!(
        *g.players[0].library.last().unwrap(),
        1,
        "the seventh card is on top now"
    );
}

/// Part in Friendship: reveal until a creature card; onto the battlefield if its mana value
/// is at most your lands, otherwise into your hand.
#[test]
fn part_in_friendship_puts_the_creature_into_play_or_hand() {
    let db = db();
    let d = prep(&[
        db.get("Part in Friendship").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'G');
    let pif = put(&mut g, 0, 0);
    let k = ability_of(&g, pif, |a| a.text.contains("until you reveal"));
    g.players[0].library = vec![1, 3, 1].into();
    fire(&mut g, pif, k);
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 3))),
        "the Bear: 2 lands"
    );
    assert_eq!(g.players[0].library, vec![1, 1], "the Forest went under");
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'G');
    let pif = put(&mut g, 0, 0);
    g.players[0].library = vec![3, 2, 1].into();
    fire(&mut g, pif, k);
    assert_eq!(g.players[0].hand, vec![2], "the Dragon is too big: to hand");
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 3))),
        "it stopped at the Dragon"
    );
}

/// Cosmic Cube: a spell from the top six with mana value up to the greatest power among
/// our attackers, cast free; the rest to the bottom.
#[test]
fn cosmic_cube_casts_a_spell_no_bigger_than_the_attackers_power() {
    let db = db();
    let d = prep(&[
        db.get("Cosmic Cube").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cube = put(&mut g, 0, 0);
    let ogre = put(&mut g, 0, 1);
    let i = g.idx(ogre).unwrap();
    g.perms[i].attacking = true;
    g.players[0].library = vec![2, 2, 1, 2].into();
    let k = ability_of(&g, cube, |a| a.text.contains("top six"));
    fire(&mut g, cube, k);
    let ogres = g.perms.iter().filter(|x| x.card == Some((0, 1))).count();
    assert_eq!(ogres, 2, "the Ogre (3 <= 3) cast free");
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 2))),
        "not a Dragon"
    );
    assert_eq!(g.players[0].library.len(), 3, "the rest to the bottom");
}

// ------------------------------------------------------------ odd statics

/// Leyline Axe: in the opening hand, it starts the game on the battlefield.
#[test]
fn leyline_axe_begins_the_game_on_the_battlefield() {
    let db = db();
    let mut d = deck(&db, &["Leyline Axe", "Plains"]);
    d.library = (0..40).map(|k| if k < 20 { 0 } else { 1 }).collect();
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    for seed in 0..5 {
        let g = Game::new(&[&d, &d], &rules, Rng::new(seed));
        for p in 0..2 {
            let in_hand = g.players[p].hand.iter().filter(|&&c| c == 0).count();
            let on = g
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.card == Some((p as u8, 0)))
                .count();
            assert_eq!(in_hand, 0, "every Axe in the opening hand starts in play");
            assert!(
                on + g.players[p].hand.len() >= 7 - 2,
                "seed {} p{}",
                seed,
                p
            );
        }
    }
}

/// Kíli the Resourceful: with an enduring story, the first equip each turn costs {0}.
#[test]
fn kili_makes_the_first_equip_each_turn_free_with_an_enduring_story() {
    let db = db();
    let d = prep(&[
        db.get("Kíli the Resourceful").unwrap().clone(),
        card(
            "Sword",
            "{2}",
            "Artifact — Equipment",
            "Equipped creature gets +2/+0.\nEquip {3}",
            None,
        ),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let sword = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 2);
    let cost = |g: &Game| g.equip_cost(0, sword, b).unwrap().0.total();
    assert_eq!(cost(&g), 3, "no enduring story");
    g.players[0].enduring_story = true;
    assert_eq!(cost(&g), 0);
    g.players[0].equips_turn = 1;
    assert_eq!(cost(&g), 3, "only the first equip each turn");
}

/// Bard, King of Dale: tokens created under your control are doubled, not the opponent's.
#[test]
fn bard_doubles_our_tokens_only() {
    let db = db();
    let d = deck(&db, &["Bard, King of Dale"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert_eq!(g.tokens_made(0, 3, true), 6);
    assert_eq!(
        g.tokens_made(0, 1, false),
        2,
        "any token, not only creatures"
    );
    assert_eq!(g.tokens_made(1, 3, true), 3);
}

/// Captain America's Shield: "tap target creature" only taps (no stun, no lock).
#[test]
fn captain_americas_shield_only_taps() {
    let db = db();
    let d = deck(&db, &["Captain America's Shield", "Ultron Drone"]);
    let mut g = game(&[&d, &d]);
    let att = put(&mut g, 0, 1);
    let shield = put(&mut g, 0, 0);
    let i = g.idx(shield).unwrap();
    g.perms[i].attached = Some(att);
    let def = put(&mut g, 1, 1);
    let i = g.idx(att).unwrap();
    g.perms[i].attacking = true;
    g.ext.attack_def = vec![(att, 1)];
    let snap = perm(&g, att).clone();
    g.emit_about(Ev::EachAttacker, 0, &snap);
    g.run_pending();
    let x = perm(&g, def);
    assert!(x.tapped);
    assert_eq!(x.stun, 0, "a tap, not a stun");
}

/// Secluded Courtyard: the chosen type's creature spells may use its coloured mana; others
/// only its {C}.
#[test]
fn secluded_courtyard_mana_pays_only_for_the_chosen_type() {
    let db = db();
    let d = prep(&[
        db.get("Secluded Courtyard").unwrap().clone(),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
    ]);
    let mut d = d;
    // A deck of Elves: Elf is the type chosen.
    d.library = vec![1, 1, 1, 1, 2];
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    let mut g = Game::new(&[&d, &d], &rules, Rng::new(3));
    for p in g.players.iter_mut() {
        p.hand.clear();
    }
    g.perms.clear();
    g.round = 3;
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1, 2];
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()), "an Elf");
    assert!(
        !g.can_cast(0, Src::Hand(1), CastOpts::default()),
        "a Rat isn't the chosen type"
    );
}

// ------------------------------------------------------------ cards no deck plays yet

/// "~ can't be countered" (Curator of Destinies, Gigantic Big Bear, Sphinx of the Final
/// Word) and the Sphinx's "instant and sorcery spells you control can't be countered".
#[test]
fn more_spells_that_cant_be_countered() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Curator of Destinies",
            "Gigantic Big Bear",
            "Sphinx of the Final Word",
            "Lightning Strike",
        ],
    );
    let mut g = game(&[&d, &d]);
    for k in 0..3 {
        assert!(g.uncounterable(0, &g.players[0].cards[k], T_CREATURE));
    }
    let strike = g.players[0].cards[3].clone();
    assert!(!g.uncounterable(0, &strike, T_INSTANT));
    put(&mut g, 0, 2);
    assert!(g.uncounterable(0, &strike, T_INSTANT));
    assert!(
        !g.uncounterable(1, &strike, T_INSTANT),
        "not the opponent's"
    );
}

/// Spells of a kind cost {1} less: Archmage of Runes and Mocking Sprite (instants and
/// sorceries), Geist of Saint Thalia (noncreature), Ballyrush Banneret (Kithkin and
/// Soldiers), Baron Strucker (Villains), Dragonlord's Servant (Dragons), Shuri (artifacts),
/// Tam (planeswalkers); Dreaded Bat-Cloud costs {3} less after a creature died this turn.
#[test]
fn spells_of_a_kind_cost_one_less() {
    let db = db();
    let reducers = [
        "Archmage of Runes",
        "Mocking Sprite",
        "Geist of Saint Thalia",
        "Ballyrush Banneret",
        "Baron Strucker, HYDRA Overlord",
        "Dragonlord's Servant",
        "Shuri, Wakandan Inventor",
        "Tam, the Possibility",
    ];
    let mut cards: Vec<Card> = reducers
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    let spells = [
        card(
            "Bolt",
            "{2}{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        card("Relic", "{3}", "Artifact", "", None),
        card(
            "Soldier",
            "{2}{W}",
            "Creature — Human Soldier",
            "",
            Some(("2", "2")),
        ),
        card(
            "Villain",
            "{2}{B}",
            "Creature — Human Villain",
            "",
            Some(("2", "2")),
        ),
        card(
            "Dragon",
            "{3}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("4", "4")),
        ),
        card(
            "Walker",
            "{3}{G}",
            "Legendary Planeswalker — Test",
            "[+1]: You gain 1 life.",
            None,
        ),
        bear("Bear", "Creature — Bear"),
    ];
    cards.extend(spells.iter().cloned());
    cards.push(db.get("Dreaded Bat-Cloud").unwrap().clone());
    let d = prep(&cards);
    let n = reducers.len() as u16;
    // Which of the spells (Bolt, Relic, Soldier, Villain, Dragon, Walker, Bear) each one
    // makes cheaper.
    let expect: [[bool; 7]; 8] = [
        [true, false, false, false, false, false, false],
        [true, false, false, false, false, false, false],
        [true, true, false, false, false, true, false],
        [false, false, true, false, false, false, false],
        [false, false, false, true, false, false, false],
        [false, false, false, false, true, false, false],
        [false, true, false, false, false, false, false],
        [false, false, false, false, false, true, false],
    ];
    for (r, row) in expect.iter().enumerate() {
        let mut g = game(&[&d, &d]);
        g.players[0].hand = (n..n + 7).collect();
        let full: Vec<u32> = (0..7).map(|h| hand_cost(&g, 0, h)).collect();
        put(&mut g, 0, r as u16);
        g.players[0].hand = (n..n + 7).collect();
        for h in 0..7 {
            let less = full[h] - hand_cost(&g, 0, h);
            assert_eq!(less, row[h] as u32, "{} on spell {}", reducers[r], h);
        }
    }
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![n + 7];
    let full = hand_cost(&g, 0, 0);
    g.died_this_turn = 1;
    assert_eq!(full - hand_cost(&g, 0, 0), 3, "Dreaded Bat-Cloud");
}

/// Power and toughness set by a count: Consuming Aberration (cards in opponents'
/// graveyards), Esgaroth Garrison (creatures you control), Namor (Merfolk you control),
/// Fblthp (basic land types among your lands), Tarmogoyf (card types in all graveyards).
#[test]
fn more_power_set_by_counting() {
    let db = db();
    let d = prep(&[
        db.get("Consuming Aberration").unwrap().clone(),
        db.get("Esgaroth Garrison").unwrap().clone(),
        db.get("Namor the Sub-Mariner").unwrap().clone(),
        db.get("Fblthp, Knows the Way").unwrap().clone(),
        db.get("Tarmogoyf").unwrap().clone(),
        card("Merfolk", "{U}", "Creature — Merfolk", "", Some(("1", "1"))),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Island", 'U'),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        card(
            "Relic",
            "{3}",
            "Artifact Creature — Golem",
            "",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[1].graveyard = vec![8, 8, 6];
    g.players[0].graveyard = vec![8, 9];
    lands(&mut g, 0, 2, 'G');
    lands(&mut g, 0, 1, 'U');
    let ab = put(&mut g, 0, 0);
    assert_eq!(
        (perm(&g, ab).p, perm(&g, ab).t),
        (3, 3),
        "the opponent's three only"
    );
    let fb = put(&mut g, 0, 3);
    assert_eq!(perm(&g, fb).p, 2, "Forest and Island");
    let goyf = put(&mut g, 0, 4);
    // Instant, land, artifact, creature.
    assert_eq!((perm(&g, goyf).p, perm(&g, goyf).t), (4, 5));
    let namor = put(&mut g, 0, 2);
    assert_eq!(perm(&g, namor).p, 1, "Namor is a Merfolk himself");
    put(&mut g, 0, 5);
    put(&mut g, 1, 5);
    assert_eq!(perm(&g, namor).p, 2);
    let eg = put(&mut g, 0, 1);
    let ours = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is_creature())
        .count() as i16;
    assert!(
        ours >= 6,
        "itself and five more (and its recruit token, if one was made)"
    );
    assert_eq!(perm(&g, eg).p, ours);
}

/// "Attacks each combat if able": Ares, Flamewake Phoenix, Juggernaut.
#[test]
fn creatures_that_attack_each_combat_must_attack() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Ares, God of War",
            "Flamewake Phoenix",
            "Juggernaut",
            "Kree Commandos",
        ],
    );
    let mut g = game(&[&d, &d]);
    for k in 0..4 {
        let id = put(&mut g, 0, k);
        let i = g.idx(id).unwrap();
        assert_eq!(g.must_attack(i), k < 3, "card {}", k);
    }
}

/// "Doesn't untap during your untap step": Slumbering Cerberus, Traxos, and Bombur unless
/// you have an enduring story.
#[test]
fn creatures_that_dont_untap() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Slumbering Cerberus",
            "Traxos, Scourge Eternal",
            "Bombur, Gentle Dreamer",
            "Kree Commandos",
        ],
    );
    let ids_tapped_after_untap = |story: bool| {
        let mut g = game(&[&d, &d]);
        g.players[0].enduring_story = story;
        let ids: Vec<u32> = (0..4).map(|k| put(&mut g, 0, k)).collect();
        for &id in &ids {
            let i = g.idx(id).unwrap();
            g.perms[i].tapped = true;
        }
        g.players[0].library = vec![3; 10].into();
        g.take_turn(0, false);
        ids.iter()
            .map(|&id| g.idx(id).is_some_and(|i| g.perms[i].tapped))
            .collect::<Vec<bool>>()
    };
    let t = ids_tapped_after_untap(false);
    assert!(
        t[0] && t[1] && t[2],
        "Cerberus, Traxos, Bombur stay tapped: {:?}",
        t
    );
    // (Untapped, Bombur may attack during the turn and be tapped again: asked before.)
    let mut g = game(&[&d, &d]);
    g.players[0].enduring_story = true;
    let bombur = put(&mut g, 0, 2);
    let i = g.idx(bombur).unwrap();
    g.perms[i].tapped = true;
    g.players[0].library = vec![3; 10].into();
    g.take_turn(0, false);
    let x = perm(&g, bombur);
    assert!(
        !x.tapped || x.attacked_turn,
        "Bombur untaps with an enduring story"
    );
}

/// Hand sizes: Ms. Marvel and Niv-Mizzet (no maximum), The Ten Rings (ten).
#[test]
fn maximum_hand_size_statics() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Ms. Marvel, Kamala Khan",
            "Niv-Mizzet, Visionary",
            "The Ten Rings",
            "Swamp",
        ],
    );
    for (k, keep) in [(0u16, 12usize), (1, 12), (2, 10)] {
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, k);
        g.players[0].hand = vec![3; 12];
        g.cleanup(0);
        assert_eq!(g.players[0].hand.len(), keep, "card {}", k);
    }
}

/// Look at the top N, a card of the kind named to hand: Dáin's Company (a Dwarf or
/// Equipment), Squad Rallier (a creature card with power 2 or less), Tony Stark (an
/// artifact card).
#[test]
fn more_looks_at_the_top_four_take_the_kind_named() {
    let db = db();
    let d = prep(&[
        db.get("Dáin's Company").unwrap().clone(),
        db.get("Squad Rallier").unwrap().clone(),
        db.get("Tony Stark").unwrap().clone(),
        card("Dwarf", "{1}{R}", "Creature — Dwarf", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        card("Relic", "{3}", "Artifact", "", None),
        Card::basic_land("Plains", 'W'),
    ]);
    // Dáin's Company: the Dwarf, not the Dragon or the artifact.
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![6, 4, 5, 3, 4].into();
    put(&mut g, 0, 0);
    assert_eq!(g.players[0].hand, vec![3]);
    // Squad Rallier: the 2-power Dwarf, not the 8-power Dragon.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'W');
    let sr = put(&mut g, 0, 1);
    g.players[0].library = vec![4, 3, 4, 5].into();
    let k = ability_of(&g, sr, |a| a.text.contains("power 2 or less"));
    fire(&mut g, sr, k);
    assert_eq!(g.players[0].hand, vec![3]);
    // Tony Stark: the artifact.
    let mut g = game(&[&d, &d]);
    let ts = put(&mut g, 0, 2);
    g.players[0].library = vec![4, 5, 3, 4].into();
    let k = ability_of(&g, ts, |a| a.text.contains("artifact card"));
    fire(&mut g, ts, k);
    assert_eq!(g.players[0].hand, vec![5]);
}

/// Mill N, then a card of the kind named from among them: Cantankerous Keepers (all Elf
/// cards), Speak Secrets (an instant or sorcery card), Rick Jones (a Hero or enchantment
/// card), Something Worth Saving (a permanent card), Silvan Rally (up to two land cards).
#[test]
fn more_mills_take_the_kind_named() {
    let db = db();
    let d = prep(&[
        db.get("Cantankerous Keepers").unwrap().clone(),
        db.get("Rick Jones, Destined Sidekick").unwrap().clone(),
        db.get("Something Worth Saving").unwrap().clone(),
        card(
            "Speak Secrets",
            "{1}{U}",
            "Sorcery",
            "Mill four cards, then put an instant or sorcery card from among them into your hand.",
            None,
        ),
        card(
            "Silvan Rally",
            "{1}{G}{G}",
            "Sorcery",
            "Mill four cards, then put up to two land cards from among them into your hand.",
            None,
        ),
        bear("Elf", "Creature — Elf"),
        bear("Hero", "Creature — Human Hero"),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        Card::basic_land("Forest", 'G'),
    ]);
    let hand_after = |lib: Vec<u16>, idx: u16| {
        let mut g = game(&[&d, &d]);
        g.players[0].library = lib.into();
        if d.cards[idx as usize].is(T_CREATURE) {
            let id = put(&mut g, 0, idx);
            if idx == 1 {
                let k = ability_of(&g, id, |a| a.text.contains("mill four"));
                fire(&mut g, id, k);
            }
        } else {
            fire_card(&mut g, idx, 0, None);
        }
        let mut h = g.players[0].hand.clone();
        h.sort();
        h
    };
    assert_eq!(hand_after(vec![6, 5, 7, 5, 8], 0), vec![5, 5], "both Elves");
    assert_eq!(hand_after(vec![5, 7, 6, 8], 1), vec![6], "the Hero");
    assert_eq!(
        hand_after(vec![7, 7, 8, 7], 2),
        vec![8],
        "a permanent card: the land"
    );
    assert_eq!(hand_after(vec![8, 5, 7, 8], 3), vec![7], "the instant");
    assert_eq!(
        hand_after(vec![8, 8, 8, 5], 4),
        vec![8, 8],
        "two of the three lands"
    );
}

/// Face-down and face-up piles (Riddles in the Dark): the opponent hands over one pile,
/// the other goes to the graveyard; all four cards are accounted for.
#[test]
fn riddles_in_the_dark_splits_four_cards_into_hand_and_graveyard() {
    let db = db();
    let d = prep(&[
        db.get("Riddles in the Dark").unwrap().clone(),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![1; 6].into();
    let k = ability(&d, 0, "pile");
    fire_card(&mut g, 0, k, None);
    let (h, gy) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    assert_eq!(h + gy, 4, "hand {} graveyard {}", h, gy);
    assert!(h >= 1, "a pile of at least one card");
    assert_eq!(g.players[0].library.len(), 2);
}

/// Impulse draws: Crimson Operative and Gundabad Opportunist (until the end of your next
/// turn), Strongbox Raider (two, choose one, only if you attacked).
#[test]
fn impulse_draws_play_for_the_time_named() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Crimson Operative",
            "Gundabad Opportunist",
            "Strongbox Raider",
            "Mountain",
        ],
    );
    for k in [0u16, 1] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        put(&mut g, 0, k);
        assert_eq!(g.players[0].playable.len(), 1);
        g.cleanup(0);
        assert_eq!(
            g.players[0].playable.len(),
            1,
            "until the end of the next turn"
        );
    }
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 2);
    assert!(
        g.players[0].playable.is_empty(),
        "Strongbox Raider: no attack yet"
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].attacked_this_turn = true;
    put(&mut g, 0, 2);
    assert_eq!(g.players[0].exile.len(), 2);
    assert_eq!(g.players[0].playable.len(), 1, "choose one of the two");
}

/// Ka-Zar (lands) and Vizier of the Menagerie (creature spells) play from the top of the
/// library.
#[test]
fn playing_from_the_top_of_the_library() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Ka-Zar of the Savage Land",
            "Vizier of the Menagerie",
            "Forest",
            "Kree Commandos",
        ],
    );
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert!(g.rules[0] & R_LANDS_FROM_TOP != 0);
    assert!(g.rules[0] & R_CREATURES_FROM_TOP == 0);
    put(&mut g, 0, 1);
    assert!(g.rules[0] & R_CREATURES_FROM_TOP != 0);
    assert!(g.rules[1] & (R_LANDS_FROM_TOP | R_CREATURES_FROM_TOP) == 0);
}

/// Taps: Quake, Raft Security Officer, Velvetwing Butterflies only tap; Grappling Kraken
/// and Cryotheory Adept tap and stun; Pacifism stops attacks and blocks.
#[test]
fn tap_and_stun_effects() {
    let db = db();
    let d = prep(&[
        db.get("Quake, Agent of S.H.I.E.L.D.").unwrap().clone(),
        db.get("Grappling Kraken").unwrap().clone(),
        // (Velvetwing Butterflies' Adventure, Gaze in Wonder.)
        card(
            "Gaze in Wonder",
            "{1}{W}",
            "Instant",
            "Tap one or two target creatures.",
            None,
        ),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        db.get("Pacifism").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    let q = put(&mut g, 0, 0);
    let dragon = put(&mut g, 1, 3);
    let k = ability_of(&g, q, |a| a.text.contains("tap target creature or land"));
    fire(&mut g, q, k);
    assert!(perm(&g, dragon).tapped);
    assert_eq!(perm(&g, dragon).stun, 0);
    let mut g = game(&[&d, &d]);
    let kr = put(&mut g, 0, 1);
    let dragon = put(&mut g, 1, 3);
    let k = ability_of(&g, kr, |a| a.text.contains("stun counter"));
    fire(&mut g, kr, k);
    assert!(perm(&g, dragon).tapped);
    assert_eq!(perm(&g, dragon).stun, 1);
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 1, 3);
    let b = put(&mut g, 1, 3);
    fire_card(&mut g, 2, 0, None);
    assert!(perm(&g, a).tapped && perm(&g, b).tapped, "two targets");
    let mut g = game(&[&d, &d]);
    let dragon = put(&mut g, 1, 3);
    let i = g.enter_card(0, 4, 0, false).unwrap();
    let pac = g.perms[i].id;
    g.attach_aura(i, dragon);
    g.run_pending();
    g.sba();
    g.recalc();
    assert_eq!(perm(&g, pac).attached, Some(dragon));
    let i = g.idx(dragon).unwrap();
    g.perms[i].sick = false;
    assert!(!g.can_attack(i));
    let att = put(&mut g, 0, 3);
    let (i, a) = (g.idx(dragon).unwrap(), g.idx(att).unwrap());
    assert!(!g.can_block(i, a));
}

/// Loyalty counters from triggers: Ajani Resolute (on itself when you gain life), Kaito
/// (on itself on combat damage), Way of the Mentor / Way of the Necromancer (on each
/// planeswalker you control).
#[test]
fn loyalty_counters_from_triggers() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Ajani Resolute",
            "Kaito, Cunning Infiltrator",
            "Way of the Mentor",
            "Way of the Necromancer",
        ],
    );
    let mut g = game(&[&d, &d]);
    let ajani = put(&mut g, 0, 0);
    let kaito = put(&mut g, 0, 1);
    let (a0, k0) = (perm(&g, ajani).loyalty, perm(&g, kaito).loyalty);
    let k = ability_of(&g, ajani, |a| a.text.starts_with("whenever you gain life"));
    fire(&mut g, ajani, k);
    assert_eq!(perm(&g, ajani).loyalty, a0 + 1);
    assert_eq!(perm(&g, kaito).loyalty, k0, "only on Ajani");
    let k = ability_of(&g, kaito, |a| a.text.contains("deals combat damage"));
    fire(&mut g, kaito, k);
    assert_eq!(perm(&g, kaito).loyalty, k0 + 1);
    for (idx, what) in [
        (2u16, "whenever you gain life"),
        (3, "whenever a creature you control dies"),
    ] {
        let w = put(&mut g, 0, idx);
        let (a1, k1) = (perm(&g, ajani).loyalty, perm(&g, kaito).loyalty);
        let k = ability_of(&g, w, |a| a.text.starts_with(what));
        fire(&mut g, w, k);
        assert_eq!(perm(&g, ajani).loyalty, a1 + 1, "{}", what);
        assert_eq!(perm(&g, kaito).loyalty, k1 + 1, "{}", what);
    }
}

/// Alien Invasion: an Alien token with a +1/+1 counter per invasion counter, then one more
/// invasion counter.
#[test]
fn alien_invasion_tokens_grow_with_its_invasion_counters() {
    let db = db();
    let d = deck(&db, &["Alien Invasion"]);
    let mut g = game(&[&d, &d]);
    let inv = put(&mut g, 0, 0);
    let k = ability_of(&g, inv, |a| a.text.contains("invasion counter"));
    for n in 0..3i16 {
        fire(&mut g, inv, k);
        let newest = g.perms.iter().filter(|x| x.is_token()).last().unwrap();
        assert_eq!(newest.counters, n, "token {}", n);
        assert!(newest.has(HASTE));
        assert_eq!(perm(&g, inv).other_counters, n + 1);
    }
}

/// Flash from statics: Bard's Company (if you control a Human), High Fae Trickster (all
/// your spells).
#[test]
fn flash_from_statics() {
    let db = db();
    let d = prep(&[
        db.get("Bard's Company").unwrap().clone(),
        db.get("High Fae Trickster").unwrap().clone(),
        card("Human", "{W}", "Creature — Human", "", Some(("1", "1"))),
        bear("Bear", "Creature — Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    let bc = g.players[0].cards[0].clone();
    let b = g.players[0].cards[3].clone();
    assert!(!ai::has_flash(&g, 0, &bc));
    put(&mut g, 0, 2);
    assert!(ai::has_flash(&g, 0, &bc), "a Human");
    assert!(!ai::has_flash(&g, 0, &b));
    put(&mut g, 0, 1);
    assert!(ai::has_flash(&g, 0, &b), "High Fae Trickster");
    assert!(!ai::has_flash(&g, 1, &b));
}

/// Doubling Season doubles tokens created under your control.
#[test]
fn doubling_season_doubles_tokens() {
    let db = db();
    let d = deck(&db, &["Doubling Season", "Bard, King of Dale"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert_eq!(g.tokens_made(0, 2, true), 4);
    assert_eq!(g.tokens_made(1, 2, true), 2);
    put(&mut g, 0, 1);
    assert_eq!(g.tokens_made(0, 2, false), 8, "two doublers: four times");
}

/// Quicksilver's power-up: a +1/+1 counter and a double strike counter.
#[test]
fn quicksilver_power_up_adds_a_double_strike_counter() {
    let db = db();
    let d = deck(&db, &["Quicksilver, Brash Blur", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'R');
    let q = put(&mut g, 0, 0);
    let k = ability_of(&g, q, |a| a.text.contains("double strike counter"));
    assert!(g.activate(0, q, k));
    let x = perm(&g, q);
    assert_eq!(x.counters, 1);
    assert!(x.has(DOUBLE_STRIKE));
}

// ---- Approximated entries checked after the first audit (12 Dec, second pass) ----

/// Cryotheory Adept: "{3}{U}, Exile this card from your graveyard: Tap target creature and
/// put a stun counter on it. Activate only as a sorcery."
#[test]
fn cryotheory_adept_taps_and_stuns_from_the_graveyard() {
    let db = db();
    let d = prep(&[
        db.get("Cryotheory Adept").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'U');
    let giant = put(&mut g, 1, 2);
    g.players[0].graveyard = vec![0];
    let k = d.cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains("exile ~ from your graveyard"))
        .unwrap();
    assert!(g.activate_from_graveyard(0, 0, k));
    let x = perm(&g, giant);
    assert!(x.tapped && x.stun == 1);
    assert!(g.players[0].graveyard.is_empty() && g.players[0].exile == vec![0]);
    // Only as a sorcery: not on the opponent's turn.
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 0, 4, 'U');
    put(&mut g, 1, 2);
    g.players[0].graveyard = vec![0];
    assert!(g.graveyard_activation_cost(0, 0, k).is_none());
}

/// Grim Repriser and Proctor of Potential: back from the graveyard with a finality counter,
/// only once their condition holds.
#[test]
fn finality_returns_need_their_condition() {
    let db = db();
    let d = prep(&[
        db.get("Grim Repriser").unwrap().clone(),
        db.get("Proctor of Potential").unwrap().clone(),
        db.get("Plains").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        db.get("Mountain").unwrap().clone(),
    ]);
    let ret = |c: u16| {
        d.cards[c as usize]
            .abilities
            .iter()
            .position(|a| a.text.contains("return ~ from your graveyard"))
            .unwrap()
    };
    // Grim Repriser: an opponent dealt noncombat damage this turn.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'B');
    lands(&mut g, 0, 1, 'R');
    g.players[0].graveyard = vec![0];
    assert!(g.graveyard_activation_cost(0, 0, ret(0)).is_none(), "no noncombat damage yet");
    g.players[1].px.noncombat_damaged_turn = true;
    assert!(g.activate_from_graveyard(0, 0, ret(0)));
    let x = g.perms.iter().find(|x| x.card == Some((0, 0))).unwrap();
    assert!(x.finality);
    // Proctor of Potential: once you've scried or surveilled this turn.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'W');
    lands(&mut g, 0, 1, 'U');
    g.players[0].graveyard = vec![1];
    assert!(g.graveyard_activation_cost(0, 0, ret(1)).is_none(), "no surveil yet");
    g.players[0].scried_turn = true;
    assert!(g.activate_from_graveyard(0, 0, ret(1)));
    let x = g.perms.iter().find(|x| x.card == Some((0, 1))).unwrap();
    assert!(x.finality);
}

/// Crystal Barricade: noncombat damage to our other creatures is prevented; to the
/// Barricade itself and to the opponent's creatures it isn't.
#[test]
fn crystal_barricade_prevents_noncombat_damage_to_our_other_creatures() {
    let db = db();
    let d = prep(&[
        db.get("Crystal Barricade").unwrap().clone(),
        card("Sweep", "{1}{R}", "Sorcery", "Sweep deals 2 damage to each creature.", None),
        db.get("Mountain").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let wall = put(&mut g, 0, 0);
    let ours = put(&mut g, 0, 3);
    let theirs = put(&mut g, 1, 3);
    lands(&mut g, 1, 2, 'R');
    g.players[1].hand = vec![1];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.sba();
    assert!(g.idx(theirs).is_none(), "the opponent's Bear isn't protected");
    assert!(g.idx(ours).is_some_and(|i| g.perms[i].damage == 0), "ours is");
    assert_eq!(perm(&g, wall).damage, 2, "only other creatures");
}

/// Diamond Mare: the colour is chosen as it enters; a spell of that colour gains 1 life,
/// another colour doesn't.
#[test]
fn diamond_mare_gains_life_for_the_chosen_colour() {
    let db = db();
    let d = prep(&[
        db.get("Diamond Mare").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Imp", "{1}{B}", "Creature — Imp", "", Some(("2", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![3; 20].into();
    let mare = put(&mut g, 0, 0);
    assert_eq!(perm(&g, mare).chosen_color, 1 << 4, "green: what its deck casts");
    lands(&mut g, 0, 2, 'G');
    lands(&mut g, 0, 2, 'B');
    let life = g.players[0].life;
    g.players[0].hand = vec![4];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].life, life, "a black spell: nothing");
    g.players[0].hand = vec![3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].life, life + 1, "a green spell: 1 life");
}

/// Dwarven Mauler: an equip that targets it costs {2} less; Warrior's Blades: equip {3},
/// {1} less for each +1/+1 counter on the creature it targets.
#[test]
fn equip_discounts_by_target() {
    let db = db();
    let d = prep(&[
        db.get("Dwarven Mauler").unwrap().clone(),
        db.get("Warrior's Blades").unwrap().clone(),
        card("Sword", "{2}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {3}", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let mauler = put(&mut g, 0, 0);
    let blades = put(&mut g, 0, 1);
    let sword = put(&mut g, 0, 2);
    let bear = put(&mut g, 0, 3);
    let cost = |g: &Game, e: u32, t: u32| g.equip_cost(0, e, t).unwrap().0.total();
    assert_eq!(cost(&g, sword, mauler), 1, "{{3}} less {{2}}");
    assert_eq!(cost(&g, sword, bear), 3);
    assert_eq!(cost(&g, blades, bear), 3);
    let i = g.idx(bear).unwrap();
    g.perms[i].counters = 2;
    assert_eq!(cost(&g, blades, bear), 1, "{{1}} less for each +1/+1 counter");
}

/// Giada, Font of Hope: each other Angel enters with an extra +1/+1 counter for each Angel
/// we already control.
#[test]
fn giada_counts_the_angels_already_here() {
    let db = db();
    let d = prep(&[
        db.get("Giada, Font of Hope").unwrap().clone(),
        card("Angel", "{3}{W}", "Creature — Angel", "Flying", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let a1 = put(&mut g, 0, 1);
    assert_eq!(perm(&g, a1).counters, 1, "Giada: one Angel");
    let a2 = put(&mut g, 0, 1);
    assert_eq!(perm(&g, a2).counters, 2, "Giada and the first Angel");
    let theirs = put(&mut g, 1, 1);
    assert_eq!(perm(&g, theirs).counters, 0, "only ours");
}

/// Genesis Wave with X = 3: permanent cards with mana value 3 or less onto the battlefield,
/// everything else revealed into the graveyard.
#[test]
fn genesis_wave_puts_small_permanents_down_and_bins_the_rest() {
    let db = db();
    let d = prep(&[
        db.get("Genesis Wave").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Wurm", "{5}{G}", "Creature — Wurm", "", Some(("6", "6"))),
        card("Growth", "{G}", "Instant", "Target creature gets +1/+1 until end of turn.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'G');
    // Top three (the end of the Vec): Bear, Wurm, Growth; a Forest under them.
    g.players[0].library = vec![1, 4, 3, 2].into();
    g.players[0].hand = vec![0];
    let x3 = CastOpts {
        x: Some(3),
        ..Default::default()
    };
    assert!(g.cast(0, Src::Hand(0), x3));
    let mine = |c: u16| g.perms.iter().any(|x| x.card == Some((0, c)) && x.ctrl == 0);
    assert!(mine(2), "the Bear (mana value 2)");
    assert!(!mine(3), "not the Wurm (6)");
    assert!(g.players[0].graveyard.contains(&3) && g.players[0].graveyard.contains(&4));
    assert_eq!(g.players[0].library, vec![1], "only the top three");
}

/// Through the Forest Gate: every land card of the top twenty onto the battlefield tapped,
/// then shuffle, and 8 life.
#[test]
fn through_the_forest_gate_puts_down_every_land_tapped() {
    let db = db();
    let d = prep(&[
        db.get("Through the Forest Gate").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 8, 'G');
    let before = g.perms.len();
    g.players[0].library = vec![2, 2, 2, 2, 2, 1, 2, 1, 2, 1].into();
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let new: Vec<&Perm> = g.perms[before..].iter().collect();
    assert_eq!(new.len(), 3);
    assert!(new.iter().all(|x| x.is(T_LAND) && x.tapped));
    assert_eq!(g.players[0].library.len(), 7);
    assert_eq!(g.players[0].life, 38);
}

/// Earth's Mightiest Heroes: one creature card of the top eight onto the battlefield, the
/// rest into the graveyard.
#[test]
fn earths_mightiest_heroes_puts_one_creature_down() {
    let db = db();
    let d = prep(&[
        db.get("Earth's Mightiest Heroes").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'G');
    let before = g.perms.len();
    g.players[0].library = vec![1, 1, 2, 1, 2, 1, 2, 1, 1, 1].into();
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let new = g.perms[before..].iter().filter(|x| x.card == Some((0, 2))).count();
    assert_eq!(new, 1, "one creature without teamwork");
    assert_eq!(g.players[0].library.len(), 2);
    assert_eq!(g.players[0].graveyard.iter().filter(|&&c| c != 0).count(), 7);
}

/// Getaway Barrel: when it goes to the graveyard, a creature card of the top thirteen onto
/// the battlefield, the rest on the bottom.
#[test]
fn getaway_barrel_finds_a_creature_when_it_dies() {
    let db = db();
    let d = prep(&[
        db.get("Getaway Barrel").unwrap().clone(),
        db.get("Mountain").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let barrel = put(&mut g, 0, 0);
    let mut lib = vec![1u16; 20];
    lib[15] = 2;
    g.players[0].library = lib.into();
    let i = g.idx(barrel).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    assert!(g.perms.iter().any(|x| x.card == Some((0, 2))), "the Bear among the top thirteen");
    assert_eq!(g.players[0].library.len(), 19);
}

/// Sanctum Lurker: our planeswalkers at 0 loyalty stay on the battlefield.
#[test]
fn sanctum_lurker_keeps_our_planeswalkers_at_zero() {
    let db = db();
    let d = prep(&[
        db.get("Sanctum Lurker").unwrap().clone(),
        card("Walker", "{3}", "Legendary Planeswalker — Test", "[+1]: You gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let w = put(&mut g, 0, 1);
    let theirs = put(&mut g, 1, 1);
    for id in [w, theirs] {
        let i = g.idx(id).unwrap();
        g.perms[i].loyalty = 0;
    }
    g.sba();
    assert!(g.idx(w).is_some(), "ours stays");
    assert!(g.idx(theirs).is_none(), "theirs doesn't");
}

/// Starlight Snare: taps the enchanted creature as it enters, and it doesn't untap.
#[test]
fn starlight_snare_taps_and_holds_down() {
    let db = db();
    let d = prep(&[
        db.get("Starlight Snare").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'U');
    let giant = put(&mut g, 1, 2);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(perm(&g, giant).tapped);
    g.take_turn(1, false);
    assert!(perm(&g, giant).tapped, "doesn't untap in its controller's untap step");
}

/// Faebloom Trick: two 1/1 flying Faeries, and when we do, tap an opponent's creature.
#[test]
fn faebloom_trick_makes_faeries_then_taps() {
    let db = db();
    let d = prep(&[
        db.get("Faebloom Trick").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 0, 3, 'U');
    let giant = put(&mut g, 1, 2);
    let ours = put(&mut g, 0, 2);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let faeries = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is_token() && x.has(FLYING) && (x.p, x.t) == (1, 1))
        .count();
    assert_eq!(faeries, 2);
    assert!(perm(&g, giant).tapped && !perm(&g, ours).tapped);
}

/// The modal tap/untap creatures (Divining Duelist, Giant-Sized Flying Ant, Elven
/// Raft-Steerer): on the opponent's turn the bot taps the opponent's attacker-to-be.
#[test]
fn modal_tappers_tap_an_opponents_creature() {
    let db = db();
    let d = prep(&[
        db.get("Divining Duelist").unwrap().clone(),
        db.get("Giant-Sized Flying Ant").unwrap().clone(),
        db.get("Elven Raft-Steerer").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    for c in [0u16, 1] {
        let mut g = game(&[&d, &d]);
        g.active = 1;
        let giant = put(&mut g, 1, 4);
        put(&mut g, 0, c);
        g.run_pending();
        assert!(perm(&g, giant).tapped, "card {c}");
    }
    // Raft-Steerer: landfall.
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let giant = put(&mut g, 1, 4);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.run_pending();
    assert!(perm(&g, giant).tapped);
}

/// Shang-Chi: creatures we control activate their {T} abilities as though they had haste.
#[test]
fn shang_chi_lets_new_creatures_tap() {
    let db = db();
    let d = prep(&[
        db.get("Shang-Chi, Master of Kung Fu").unwrap().clone(),
        card("Elf", "{G}", "Creature — Elf", "{T}: You gain 2 life.", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let elf = put(&mut g, 0, 1);
    let i = g.idx(elf).unwrap();
    g.perms[i].sick = true;
    let k = ability_of(&g, elf, |a| a.text.contains("gain 2 life"));
    assert!(!g.activate(0, elf, k), "summoning sick");
    put(&mut g, 0, 0);
    assert!(g.activate(0, elf, k), "with Shang-Chi");
    assert_eq!(g.players[0].life, 32);
}

/// Ravenous Amulet: sacrifice a creature to draw and add a soul counter (sorcery speed);
/// sacrifice the Amulet: each opponent loses a life for each soul counter.
#[test]
fn ravenous_amulet_counts_souls() {
    let db = db();
    let d = prep(&[
        db.get("Ravenous Amulet").unwrap().clone(),
        db.get("Plains").unwrap().clone(),
        card("Wisp", "{W}", "Creature — Spirit", "", Some(("0", "1"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'W');
    let amulet = put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    let sac = ability_of(&g, amulet, |a| a.text.contains("sacrifice a creature"));
    let boom = ability_of(&g, amulet, |a| a.text.contains("sacrifice ~"));
    let hand = g.players[0].hand.len();
    assert!(g.activate(0, amulet, sac));
    assert_eq!(g.players[0].hand.len(), hand + 1);
    assert_eq!(perm(&g, amulet).other_counters, 1);
    let i = g.idx(amulet).unwrap();
    g.perms[i].tapped = false;
    g.perms[i].other_counters = 3;
    assert!(g.activate(0, amulet, boom));
    assert_eq!((g.players[1].life, g.players[2].life), (27, 27));
}

/// Robot Domination: creature cards put into our graveyard draw a card, cost 1 life and add
/// a plan counter; at the third, three 2/2 Robots.
#[test]
fn robot_domination_plans_on_creature_cards_in_the_graveyard() {
    let db = db();
    let d = prep(&[
        db.get("Robot Domination").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let rd = put(&mut g, 0, 0);
    for k in 1..=3 {
        let b = put(&mut g, 0, 1);
        let i = g.idx(b).unwrap();
        g.leave(i, Zone::Graveyard, false);
        g.run_pending();
        g.sba();
        if k < 3 {
            assert_eq!(perm(&g, rd).other_counters, k);
        }
    }
    assert_eq!(g.players[0].life, 27);
    assert!(g.idx(rd).is_none(), "sacrificed at the third");
    let robots = g.perms.iter().filter(|x| x.is_token() && x.ctrl == 0 && (x.p, x.t) == (2, 2)).count();
    assert_eq!(robots, 3);
}

/// The Great Goblin: another Goblin of ours dies, the top card is exiled and playable until
/// the end of our next turn.
#[test]
fn the_great_goblin_impulses_on_a_goblins_death() {
    let db = db();
    let d = prep(&[
        db.get("The Great Goblin").unwrap().clone(),
        card("Grunt", "{R}", "Creature — Goblin", "", Some(("1", "1"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 2);
    let i = g.idx(bear).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    assert!(g.players[0].playable.is_empty(), "not a Goblin");
    let grunt = put(&mut g, 0, 1);
    let i = g.idx(grunt).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    assert_eq!(g.players[0].playable.len(), 1);
    g.cleanup(0);
    assert_eq!(g.players[0].playable.len(), 1, "until the end of the next turn");
}

/// Snowslope Hunter: sacrifice another creature or artifact to exile the top card, playable
/// until the end of our next turn; once each turn. ("Only during your turn" is the SIM 23
/// patch's.)
#[test]
fn snowslope_hunter_impulses_once_on_our_turn() {
    let db = db();
    let d = prep(&[
        db.get("Snowslope Hunter").unwrap().clone(),
        card("Wisp", "{W}", "Creature — Spirit", "", Some(("0", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let h = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    let k = ability_of(&g, h, |a| a.text.contains("exile the top card"));
    assert!(g.activate(0, h, k));
    assert_eq!(g.players[0].playable.len(), 1);
    assert!(!g.activate(0, h, k), "once each turn");
}

/// Construct a Cosmic Cube: the second card drawn each turn makes a 2/1 menace Villain and
/// adds a plan counter; the first and third don't.
#[test]
fn construct_a_cosmic_cube_triggers_on_the_second_draw() {
    let db = db();
    let d = deck(&db, &["Construct a Cosmic Cube", "Swamp"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cube = put(&mut g, 0, 0);
    let tokens = |g: &Game| g.perms.iter().filter(|x| x.is_token() && x.ctrl == 0).count();
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(tokens(&g), 0);
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(tokens(&g), 1);
    let t = g.perms.iter().find(|x| x.is_token() && x.ctrl == 0).unwrap();
    assert!((t.p, t.t) == (2, 1) && t.has(MENACE));
    assert_eq!(perm(&g, cube).other_counters, 1);
    g.draw(0, 1);
    g.run_pending();
    assert_eq!(tokens(&g), 1, "only the second card");
}

/// Moonstone: a discarded card may be exiled and played until the end of our next turn.
#[test]
fn moonstone_replays_a_discarded_card() {
    let db = db();
    let d = prep(&[
        db.get("Moonstone, Harsh Mistress").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1];
    g.discard_slot(0, 0);
    g.run_pending();
    assert_eq!(g.players[0].exile, vec![1]);
    assert_eq!(g.players[0].playable.len(), 1);
    g.cleanup(0);
    assert_eq!(g.players[0].playable.len(), 1, "until the end of the next turn");
}

/// Redcap Gutter-Dweller: at upkeep it may sacrifice another creature (a Rat) for a +1/+1
/// counter and the top card, playable this turn.
#[test]
fn redcap_gutter_dweller_eats_a_rat_at_upkeep() {
    let db = db();
    let d = deck(&db, &["Redcap Gutter-Dweller", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let r = put(&mut g, 0, 0);
    g.run_pending();
    let rats = |g: &Game| g.perms.iter().filter(|x| x.is_token() && x.ctrl == 0).count();
    assert_eq!(rats(&g), 2);
    g.phase_triggers(0, Phase::Upkeep);
    g.run_pending();
    assert_eq!(rats(&g), 1, "a Rat sacrificed");
    assert_eq!(perm(&g, r).counters, 1);
    assert_eq!(g.players[0].playable.len(), 1);
    g.cleanup(0);
    assert!(g.players[0].playable.is_empty(), "this turn only");
}

/// Inside Information: the opponent's top X cards exiled; we may play them this turn,
/// paying life equal to a spell's mana value instead of its mana cost.
#[test]
fn inside_information_plays_the_opponents_cards_for_life() {
    let db = db();
    let d = prep(&[
        db.get("Inside Information").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    g.players[1].library = vec![2, 2, 2, 2, 2].into();
    g.players[0].hand = vec![0];
    let x2 = CastOpts {
        x: Some(2),
        ..Default::default()
    };
    assert!(g.cast(0, Src::Hand(0), x2));
    assert_eq!(g.players[1].library.len(), 3);
    assert_eq!(g.players[1].exile.len(), 2);
    assert_eq!(g.players[0].playable.len(), 2);
}

/// Ironheart: our noncreature spells have improvise - each artifact tapped pays {1}.
#[test]
fn ironheart_gives_noncreature_spells_improvise() {
    let db = db();
    let d = prep(&[
        db.get("Ironheart, Clever Champion").unwrap().clone(),
        card("Bauble", "{1}", "Artifact", "", None),
        card("Tome", "{3}", "Sorcery", "Draw two cards.", None),
        card("Ox", "{3}", "Creature — Ox", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 10].into();
    put(&mut g, 0, 0);
    for _ in 0..3 {
        put(&mut g, 0, 1);
    }
    // Three artifacts pay the Tome's {3}.
    let tap = CastOpts {
        convoke: true,
        ..Default::default()
    };
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), tap), "improvise pays it");
    assert_eq!(g.players[0].hand.len(), 2);
    // A creature spell has no improvise.
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    g.players[0].hand = vec![3];
    assert!(!g.cast(0, Src::Hand(0), tap), "the Ox can't be improvised");
}

// ------------------------------------------------- SIM 43: targets announced on the stack

fn logged(g: &mut Game) -> Vec<String> {
    g.log.take().unwrap_or_default()
}

fn at(log: &[String], w: &str) -> usize {
    log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"))
}

/// Justice, Vance Astrovik: "up to one target nonland, nontoken permanent", announced as
/// the trigger goes on the stack; a noncreature permanent is a legal target too.
#[test]
fn justice_announces_and_bounces_a_noncreature_permanent() {
    let db = db();
    let d = prep(&[
        db.get("Justice, Vance Astrovik").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    let relic = put(&mut g, 1, 1);
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = logged(&mut g);
    assert!(g.idx(relic).is_none(), "bounced: {log:#?}");
    assert!(at(&log, "targets Relic") < at(&log, "resolves"), "{log:#?}");
}

/// The Black Arrow: the opponents' Dragon is announced as the target and destroyed by the
/// 1 damage.
#[test]
fn the_black_arrow_announces_a_dragon_and_destroys_it() {
    let db = db();
    let d = prep(&[
        db.get("The Black Arrow").unwrap().clone(),
        card("Dragon", "{4}{R}{R}", "Creature — Dragon", "Flying", Some(("6", "6"))),
    ]);
    let mut g = game(&[&d, &d]);
    let dragon = put(&mut g, 1, 1);
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = logged(&mut g);
    assert!(g.idx(dragon).is_none(), "destroyed: {log:#?}");
    assert!(at(&log, "targets Dragon") < at(&log, "resolves"), "{log:#?}");
}

/// Extravagant Replication: another nonland permanent of ours, announced at upkeep, and a
/// token copy of it.
#[test]
fn extravagant_replication_announces_its_copy() {
    let db = db();
    let d = prep(&[
        db.get("Extravagant Replication").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    let er = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let k = ability_of(&g, er, |a| a.text.contains("copy of another target"));
    g.log = Some(Vec::new());
    fire(&mut g, er, k);
    let log = logged(&mut g);
    let relics = g.perms.iter().filter(|x| x.ctrl == 0 && !x.is_creature() && x.id != er).count();
    assert_eq!(relics, 2, "{log:#?}");
    assert!(at(&log, "targets Relic") < at(&log, "resolves"), "{log:#?}");
}

/// Gleaming Splendor: two target players, both announced (never the same one twice), each
/// draws a card.
#[test]
fn gleaming_splendor_announces_two_players() {
    let db = db();
    let d = prep(&[
        db.get("Gleaming Splendor").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Plains", 'W'),
    ]);
    let mut g = game(&[&d, &d, &d]);
    let gs = put(&mut g, 0, 0);
    for p in 0..3 {
        g.players[p].library = vec![1, 2, 3].into();
        g.players[p].hand.clear();
    }
    let k = ability_of(&g, gs, |a| a.text.contains("two target players"));
    g.log = Some(Vec::new());
    fire(&mut g, gs, k);
    let log = logged(&mut g);
    let hands: Vec<usize> = (0..3).map(|p| g.players[p].hand.len()).collect();
    assert_eq!(hands.iter().sum::<usize>(), 2, "{hands:?} {log:#?}");
    assert_eq!(hands[0], 1, "{log:#?}");
    assert_eq!(log.iter().filter(|l| l.contains(" targets P")).count(), 2, "{log:#?}");
    assert!(at(&log, "targets P0") < at(&log, "resolves"), "{log:#?}");
}

/// Elrond, Moon-Reader's {5}{U}{U}: up to two other nonland permanents of ours leave and
/// come back at the next end step (it was read as exiling them for good).
#[test]
fn elrond_blinks_two_until_the_end_step() {
    let db = db();
    let d = prep(&[
        db.get("Elrond, Moon-Reader").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "When Relic enters, draw a card.", None),
        card("Idol", "{6}", "Artifact", "When Idol enters, draw a card.", None),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    let el = put(&mut g, 0, 0);
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 2);
    let isl = put(&mut g, 0, 3);
    let k = ability_of(&g, el, |a| a.text.contains("exile up to two"));
    fire(&mut g, el, k);
    assert!(g.idx(a).is_none() && g.idx(b).is_none(), "both exiled");
    assert!(g.idx(isl).is_some(), "a land is not a nonland permanent");
    assert!(g.idx(el).is_some(), "not Elrond itself");
    g.run_delayed(Phase::End);
    g.run_pending();
    let back = g.perms.iter().filter(|x| x.ctrl == 0 && x.is(T_ARTIFACT)).count();
    assert_eq!(back, 2, "both back at the end step");
}

/// Wiccan, Rising Magician: another nonland, nontoken permanent, announced as the trigger
/// goes on the stack, back at the next end step.
#[test]
fn wiccan_announces_its_blink() {
    let db = db();
    let d = prep(&[
        db.get("Wiccan, Rising Magician").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "When Relic enters, you gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let w = put(&mut g, 0, 0);
    let relic = put(&mut g, 0, 1);
    let k = ability_of(&g, w, |a| a.text.contains("exile another target"));
    g.log = Some(Vec::new());
    fire(&mut g, w, k);
    let log = logged(&mut g);
    assert!(g.idx(relic).is_none(), "exiled: {log:#?}");
    assert!(at(&log, "targets Relic") < at(&log, "resolves"), "{log:#?}");
    g.run_delayed(Phase::End);
    g.run_pending();
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && !x.is_creature()).count(), 1);
}

/// Secret Invasion: the creature it exiles is announced as the trigger goes on the stack,
/// never the enchanted one; the enchanted creature becomes a copy of it.
#[test]
fn secret_invasion_announces_the_creature_it_exiles() {
    let db = db();
    let d = prep(&[
        db.get("Island").unwrap().clone(),
        db.get("Secret Invasion").unwrap().clone(),
        card("Drake", "{2}{U}", "Creature — Drake", "Flying", Some(("2", "2"))),
        card("Giant", "{4}{G}", "Creature — Giant", "Trample", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    let drake = put(&mut g, 0, 2);
    let giant = put(&mut g, 1, 3);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(g.idx(giant).is_none(), "{log:#?}");
    assert_eq!((perm(&g, drake).p, perm(&g, drake).t), (5, 5), "{log:#?}");
    assert!(at(&log, "targets Giant") < at(&log, "exile up to one target creature other"), "{log:#?}");
}

/// Secret Invasion with no other creature to exile ("up to one"): the enchanted creature
/// stays itself, and doesn't copy whatever left the battlefield last.
#[test]
fn secret_invasion_with_nothing_exiled_copies_nothing() {
    let db = db();
    let d = prep(&[
        db.get("Island").unwrap().clone(),
        db.get("Secret Invasion").unwrap().clone(),
        card("Drake", "{2}{U}", "Creature — Drake", "Flying", Some(("2", "2"))),
        card("Giant", "{4}{G}", "Creature — Giant", "Trample", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    let drake = put(&mut g, 0, 2);
    let giant = put(&mut g, 1, 3);
    let i = g.idx(giant).unwrap();
    g.destroy(i);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!((perm(&g, drake).p, perm(&g, drake).t), (2, 2), "still a Drake");
}

/// Old Fat Spider Can't See Me, chapter II: its creature is announced with the trigger.
#[test]
fn old_fat_spider_chapter_two_announces_its_creature() {
    let db = db();
    let d = prep(&[
        db.get("Old Fat Spider Can't See Me").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    let ogre = put(&mut g, 1, 1);
    let saga = put(&mut g, 0, 0);
    let k = ability_of(&g, saga, |a| a.text.starts_with("ii "));
    g.log = Some(Vec::new());
    fire(&mut g, saga, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Ogre") < at(&log, "ii \u{2014} prevent all damage"), "{log:#?}");
    assert!(perm(&g, ogre).kw & compile::NO_DAMAGE_BY != 0, "{log:#?}");
}

/// I Am Iron Man: its artifact or creature is announced as it is cast. With nothing of ours
/// it can go on, it still needs a target: the opponent's creature it shrinks.
#[test]
fn i_am_iron_man_announces_its_target() {
    let db = db();
    let d = prep(&[
        db.get("Island").unwrap().clone(),
        db.get("I Am Iron Man").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "", None),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    for ours in [true, false] {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, 3, 'U');
        let giant = put(&mut g, 1, 3);
        let relic = ours.then(|| put(&mut g, 0, 2));
        g.players[0].hand = vec![1];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let log = logged(&mut g);
        let (id, name) = relic.map_or((giant, "Giant"), |r| (r, "Relic"));
        let x = perm(&g, id);
        assert!(x.is_creature() && x.has(FLYING) && (x.p, x.t) == (4, 4), "{log:#?}");
        assert!(at(&log, &format!("targets {name}")) < at(&log, "resolves I Am Iron Man"), "{log:#?}");
    }
}

/// A spell needs a legal target to be cast (CR 601.2c), also where the effect itself holds
/// no target: I Am Iron Man (an artifact or creature), a copy of target creature.
#[test]
fn a_spell_with_no_legal_target_cannot_be_cast() {
    let db = db();
    for spell in [
        db.get("I Am Iron Man").unwrap().clone(),
        card("Mirror", "{2}{U}", "Sorcery", "Create a token that's a copy of target creature.", None),
    ] {
        let name = spell.name.clone();
        let d = prep(&[
            db.get("Island").unwrap().clone(),
            spell,
            card("Wall", "{4}{G}", "Creature — Giant", "Hexproof", Some(("7", "7"))),
            card("Giant", "{4}{G}", "Creature — Giant", "", Some(("7", "7"))),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 3, 'U');
        g.players[0].hand = vec![1];
        assert!(!g.cast(0, Src::Hand(0), CastOpts::default()), "{name}: empty board");
        put(&mut g, 1, 2);
        assert!(!g.cast(0, Src::Hand(0), CastOpts::default()), "{name}: only a hexproof one");
        put(&mut g, 1, 3);
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{name}: a legal one");
    }
}

// ------------------------------------------------- SIM 45: the last league announcements

/// Elrond's {5}{U}{U}: both permanents are announced as it is activated.
#[test]
fn elrond_announces_both_permanents() {
    let db = db();
    let d = prep(&[
        db.get("Elrond, Moon-Reader").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "When Relic enters, draw a card.", None),
        card("Idol", "{6}", "Artifact", "When Idol enters, draw a card.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let el = put(&mut g, 0, 0);
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 2);
    let k = ability_of(&g, el, |a| a.text.contains("exile up to two"));
    g.log = Some(Vec::new());
    fire(&mut g, el, k);
    let log = logged(&mut g);
    assert!(g.idx(a).is_none() && g.idx(b).is_none(), "{log:#?}");
    let done = at(&log, "resolves Elrond");
    assert!(at(&log, "targets Relic") < done && at(&log, "targets Idol") < done, "{log:#?}");
}

/// Emrakul's hand ability: its land is announced as it is activated.
#[test]
fn emrakul_announces_its_land() {
    let db = db();
    let d = prep(&[
        db.get("Emrakul, the Exigent Doom").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'G');
    g.players[0].hand = vec![0];
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("target land gains")).unwrap();
    g.log = Some(Vec::new());
    assert!(g.activate_from_hand(0, 0, k));
    let log = logged(&mut g);
    assert_eq!(g.perms.iter().filter(|x| x.cc_until_cast.is_some()).count(), 1, "{log:#?}");
    assert!(at(&log, "targets Forest") < at(&log, "resolves Emrakul"), "{log:#?}");
}

/// Powerful Broker: a permanent with counters is announced; with none, a poisoned player.
#[test]
fn powerful_broker_announces_a_permanent_or_a_player() {
    let db = db();
    let d = prep(&[db.get("Powerful Broker").unwrap().clone(), bear("Cub", "Creature \u{2014} Bear")]);
    for poison in [false, true] {
        let mut g = game(&[&d, &d]);
        let br = put(&mut g, 0, 0);
        let cub = put(&mut g, 0, 1);
        if poison {
            g.players[1].poison = 1;
        } else {
            let i = g.idx(cub).unwrap();
            g.add_counters(i, 1);
        }
        let k = ability_of(&g, br, |a| a.text.contains("for each kind of counter"));
        g.log = Some(Vec::new());
        fire(&mut g, br, k);
        let log = logged(&mut g);
        let what = if poison { "targets P1" } else { "targets Cub" };
        assert!(at(&log, what) < at(&log, "resolves Powerful Broker"), "{log:#?}");
        let want = if poison { (0, 2) } else { (2, 0) };
        assert_eq!((perm(&g, cub).counters as i32, g.players[1].poison as i32), want, "{log:#?}");
    }
}

/// Face Yourself: the player is announced as it is cast; that player's creatures are copied.
#[test]
fn face_yourself_announces_its_player() {
    let db = db();
    let d = prep(&[
        db.get("Face Yourself").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature \u{2014} Giant", "", Some(("7", "7"))),
        db.get("Island").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        db.get("Mountain").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for c in ['U', 'B', 'R'] {
        lands(&mut g, 0, 5, c);
    }
    put(&mut g, 1, 1);
    g.players[0].hand = vec![0];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(at(&log, "targets P1") < at(&log, "resolves Face Yourself"), "{log:#?}");
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_creature()).count(), 1, "{log:#?}");
}

/// Triggered and activated abilities that chose their target on resolution before: each
/// names it before it resolves, and does what it says to it.
#[test]
fn more_permanents_announce_their_targets() {
    let db = db();
    type Check = fn(&Game, u32, u32) -> bool;
    // (Card, the ability, what it targets, what became of our Cub and their Ox.)
    let cases: &[(&str, &str, &str, Check)] = &[
        ("The Theorist, Jace Beleren", "for each opponent, return", "Ox", |g, _, ox| g.idx(ox).is_none()),
        ("Sower of Chaos", "can't block this turn", "Ox", |g, _, ox| perm(g, ox).has(CANT_BLOCK)),
        ("Chandra, Chill of Compliance", "stun counters on it", "Ox", |g, _, ox| perm(g, ox).tapped),
        ("Vraska, the Cutting Glare", "destroy target permanent", "Ox", |g, _, ox| g.idx(ox).is_none()),
        ("Kaito, Cunning Infiltrator", "can't be blocked this turn", "Cub", |g, cub, _| {
            perm(g, cub).has(UNBLOCKABLE)
        }),
        ("Halana and Alena, Partners", "where x is ~'s power", "Cub", |g, cub, _| {
            perm(g, cub).counters == 2 && perm(g, cub).has(HASTE)
        }),
        ("Claim the Kingdom", "and a plan counter on ~", "Cub", |g, cub, _| perm(g, cub).counters == 1),
        ("Teyo, Lightshield Expert", "gains hexproof", "", |g, _, _| {
            g.perms.iter().any(|x| x.has(HEXPROOF) && x.temp_kw & HEXPROOF != 0)
        }),
        ("Galion, Elvenking's Butler", "become equal to ~'s", "", |_, _, _| true),
        ("Living Library", "choose target creature or planeswalker", "Ox", |g, _, ox| g.idx(ox).is_none()),
        ("Identity Echo", "exile target creature or planeswalker you control", "", |g, _, ox| g.idx(ox).is_some()),
        ("Raft Security Officer", "tap target creature", "Ox", |g, _, ox| perm(g, ox).tapped),
        ("Mabel, Bitter Recluse", "remove up to three", "Ox", |g, _, ox| perm(g, ox).counters == 1),
        ("Human Torch, Johnny Storm", "1 damage to target opponent", "P1", |g, _, _| g.players[1].life == 29),
    ];
    for &(name, words, target, check) in cases {
        let mut cub = bear("Cub", "Legendary Creature \u{2014} Human Hero");
        cub.power = Some("5".into());
        let d = prep(&[
            db.get(name).unwrap().clone(),
            cub,
            card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
            db.get("Forest").unwrap().clone(),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 6, 'G');
        let src = put(&mut g, 0, 0);
        let cub = put(&mut g, 0, 1);
        let ox = put(&mut g, 1, 2);
        if name.starts_with("Mabel") {
            let i = g.idx(ox).unwrap();
            g.add_counters(i, 4);
        }
        let k = ability_of(&g, src, |a| a.text.contains(words));
        g.log = Some(Vec::new());
        fire(&mut g, src, k);
        let log = logged(&mut g);
        let label = name.split(',').next().unwrap();
        assert!(at(&log, &format!("targets {target}")) < at(&log, &format!("resolves {label}")), "{name}: {log:#?}");
        assert!(check(&g, cub, ox), "{name}: {log:#?}");
    }
}

/// Spells that chose their target on resolution before: each names it as it is cast.
#[test]
fn more_spells_announce_their_targets() {
    let db = db();
    type Check = fn(&Game, u32) -> bool;
    let cases: &[(&str, &str, Check)] = &[
        ("Evil's Thrall", "Ox", |g, ox| perm(g, ox).ctrl == 0 && perm(g, ox).has(HASTE)),
        ("Involuntary Employment", "Ox", |g, ox| perm(g, ox).ctrl == 0),
        ("Violent Echoes", "Ox", |g, ox| g.idx(ox).is_none()),
        ("Maelstrom Pulse", "Ox", |g, ox| g.idx(ox).is_none()),
        ("Vindictive Triumph", "Ox", |g, ox| g.idx(ox).is_none()),
        ("Chaos Warp", "Ox", |g, ox| g.idx(ox).is_none()),
        ("Multiply by Zero", "Ox", |g, ox| g.idx(ox).is_none()),
        ("Undying Malice", "Cub", |g, _| g.perms.iter().any(|x| x.ctrl == 0 && x.returns_on_death != 0)),
        ("Fake Your Own Death", "Cub", |g, _| {
            g.perms.iter().any(|x| x.ctrl == 0 && x.returns_on_death != 0 && x.p == 4)
        }),
        ("Fleeting Flight", "Cub", |g, _| {
            g.perms.iter().any(|x| x.counters == 1 && x.has(FLYING) && x.temp_kw & NO_COMBAT_DAMAGE_TO != 0)
        }),
        ("Tam's Resistance", "Cub", |g, _| g.perms.iter().any(|x| x.counters == 1 && x.has(VIGILANCE))),
    ];
    for &(name, target, check) in cases {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            bear("Cub", "Creature \u{2014} Bear"),
            card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
            db.get("Command Tower").unwrap().clone(),
            db.get("Forest").unwrap().clone(),
            db.get("Swamp").unwrap().clone(),
            db.get("Mountain").unwrap().clone(),
            db.get("Plains").unwrap().clone(),
            db.get("Island").unwrap().clone(),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for c in ['G', 'B', 'R', 'W', 'U'] {
            lands(&mut g, 0, 3, c);
        }
        put(&mut g, 0, 1);
        let ox = put(&mut g, 1, 2);
        g.players[0].hand = vec![0];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{name}");
        let log = logged(&mut g);
        assert!(at(&log, &format!("targets {target}")) < at(&log, &format!("resolves {name}")), "{name}: {log:#?}");
        assert!(check(&g, ox), "{name}: {log:#?}");
    }
}

/// Night Nurse: the card put into the graveyard this turn is announced; gone from it by the
/// time the trigger resolves, nothing is returned in its place.
#[test]
fn night_nurse_announces_a_card_put_there_this_turn() {
    let db = db();
    let d = prep(&[
        db.get("Night Nurse, Healer of Heroes").unwrap().clone(),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let nurse = put(&mut g, 0, 0);
    let cub = put(&mut g, 0, 1);
    g.destroy_all(&[cub]);
    assert_eq!(g.players[0].graveyard, vec![1]);
    let k = ability_of(&g, nurse, |a| a.text.contains("put there from anywhere this turn"));
    g.log = Some(Vec::new());
    fire(&mut g, nurse, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Cub") < at(&log, "resolves Night Nurse"), "{log:#?}");
    assert_eq!(g.players[0].hand, vec![1]);
}

/// The Mighty Thor, Jane Foster: the artifact or creature is announced as Thor attacks, and
/// comes back tapped.
#[test]
fn jane_foster_announces_her_blink() {
    let db = db();
    let d = prep(&[
        db.get("The Mighty Thor, Jane Foster").unwrap().clone(),
        card("Relic", "{6}", "Artifact", "When Relic enters, draw a card.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let thor = put(&mut g, 0, 0);
    let relic = put(&mut g, 0, 1);
    let k = ability_of(&g, thor, |a| a.text.contains("nontoken artifact or creature"));
    g.log = Some(Vec::new());
    fire(&mut g, thor, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Relic") < at(&log, "resolves The Mighty Thor"), "{log:#?}");
    assert!(g.idx(relic).is_none(), "a new object");
    assert!(g.perms.iter().any(|x| x.is(T_ARTIFACT) && x.tapped), "{log:#?}");
}

/// "A copy of target creature you control" (Self-Reflection) needs one of ours: an
/// opponent's creature is no legal target, so it can't be cast (CR 601.2c).
#[test]
fn self_reflection_needs_a_creature_of_its_own() {
    let db = db();
    let d = prep(&[
        db.get("Island").unwrap().clone(),
        db.get("Self-Reflection").unwrap().clone(),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 7, 'U');
    g.players[0].hand = vec![1];
    put(&mut g, 1, 2);
    assert!(!g.cast(0, Src::Hand(0), CastOpts::default()), "only their creature");
    put(&mut g, 0, 2);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count(), 1);
}

/// Powerful Broker: a poisoned player who has hexproof is no legal target (CR 702.11c).
#[test]
fn powerful_broker_spares_a_hexproof_player() {
    let db = db();
    let d = prep(&[
        db.get("Powerful Broker").unwrap().clone(),
        card("Aegis", "{2}", "Artifact", "You have hexproof.", None),
    ]);
    for hexproof in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let broker = put(&mut g, 0, 0);
        if hexproof {
            put(&mut g, 1, 1);
        }
        g.players[1].poison = 1;
        let k = ability_of(&g, broker, |a| a.text.contains("for each kind of counter on target"));
        fire(&mut g, broker, k);
        assert_eq!(g.players[1].poison, if hexproof { 1 } else { 2 });
    }
}

/// Cards in the graveyard chosen as the ability goes on the stack: Stingcaster Mage's
/// flashback, Zul Ashur's Zombie, Too Evil to Stay Dead's creature, Alesha's.
#[test]
fn more_graveyard_cards_are_announced() {
    let db = db();
    let names = ["Stingcaster Mage", "Zul Ashur, Lich Lord", "Alesha, Who Laughs at Fate"];
    for name in names {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
            bear("Ghoul", "Creature \u{2014} Zombie"),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].attacked_this_turn = true;
        let src = put(&mut g, 0, 0);
        g.players[0].graveyard = vec![1, 2];
        let k = ability_of(&g, src, |a| a.text.contains("target") && a.text.contains("your graveyard"));
        let want = if name.starts_with("Sting") { "Bolt" } else { "Ghoul" };
        g.log = Some(Vec::new());
        fire(&mut g, src, k);
        let log = logged(&mut g);
        let label = name.split(',').next().unwrap();
        assert!(at(&log, &format!("targets {want}")) < at(&log, &format!("resolves {label}")), "{log:#?}");
        if name.starts_with("Alesha") {
            assert_eq!(g.players[0].graveyard, vec![1], "{log:#?}");
        } else {
            assert_eq!(g.players[0].recast, vec![if want == "Bolt" { 1 } else { 2 }], "{log:#?}");
        }
    }
    let d = prep(&[
        db.get("Too Evil to Stay Dead").unwrap().clone(),
        bear("Ghoul", "Creature \u{2014} Zombie"),
        db.get("Swamp").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'B');
    g.players[0].graveyard = vec![1];
    g.players[0].hand = vec![0];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(at(&log, "targets Ghoul") < at(&log, "resolves Too Evil"), "{log:#?}");
    assert!(g.perms.iter().any(|x| x.is_creature()), "{log:#?}");
}

/// The SIM 46 cards the tables above leave out: each names its target before it resolves.
#[test]
fn the_other_sim_46_cards_announce_their_targets() {
    let db = db();
    type Check = fn(&Game, u32, u32) -> bool;
    let cases: &[(&str, &str, &str, Check)] = &[
        ("Frenzied Goblin", "can't block this turn", "Ox", |g, _, ox| perm(g, ox).has(CANT_BLOCK)),
        ("Armor Wars", "damage to target opponent", "P1", |g, _, _| g.players[1].life == 24),
        ("Midnight Snack", "target opponent loses x life", "P1", |g, _, _| g.players[1].life == 26),
        ("Avatar of Burgeoning Echoes", "[-10]: put a", "Cub", |g, cub, _| perm(g, cub).counters == 6),
        ("Sphinx of Forgotten Lore", "gains flashback", "Bolt", |g, _, _| g.players[0].recast == vec![4]),
    ];
    for &(name, words, target, check) in cases {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            card("Cub", "{1}{G}", "Creature \u{2014} Bear", "", Some(("9", "9"))),
            card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
            db.get("Mountain").unwrap().clone(),
            card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
            card("Relic", "{6}", "Artifact", "", None),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 6, 'R');
        let src = put(&mut g, 0, 0);
        let cub = put(&mut g, 0, 1);
        put(&mut g, 0, 5);
        let ox = put(&mut g, 1, 2);
        g.players[0].graveyard = vec![4];
        g.gain_life(0, 4);
        let k = ability_of(&g, src, |a| a.text.contains(words) && !a.text.contains("have \""));
        g.log = Some(Vec::new());
        fire(&mut g, src, k);
        let log = logged(&mut g);
        let label = name.split(',').next().unwrap();
        assert!(at(&log, &format!("targets {target}")) < at(&log, &format!("resolves {label}")), "{name}: {log:#?}");
        assert!(check(&g, cub, ox), "{name}: {log:#?}");
    }
}

/// Player 0's Moose attacks player 1, whose creatures are `theirs` (and an Alarm that makes
/// a 6/6 as an opponent casts a spell, with `alarm`); player 0 casts Stumble.
fn stumble_in_combat(theirs: &[Card], alarm: bool) -> (Vec<(String, bool)>, Vec<String>) {
    let mut cards = vec![
        Card::basic_land("Mountain", 'R'),
        card("Stumble", "{R}", "Instant", "Target creature can't block this turn.", None),
        card("Moose", "{4}{G}", "Creature \u{2014} Elk", "", Some(("5", "5"))),
        card(
            "Alarm",
            "{1}{G}",
            "Enchantment",
            "Whenever an opponent casts a spell, create a 6/6 green Beast creature token.",
            None,
        ),
    ];
    cards.extend(theirs.iter().cloned());
    let d = prep(&cards);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let moose = put(&mut g, 0, 2);
    for k in 0..theirs.len() {
        put(&mut g, 1, 4 + k as u16);
    }
    if alarm {
        put(&mut g, 1, 3);
    }
    g.players[0].hand = vec![1];
    g.players[1].life = 5;
    g.in_combat = true;
    g.ext.attack_def = vec![(moose, 1)];
    let i = g.idx(moose).unwrap();
    g.perms[i].attacking = true;
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let out = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 1 && x.is_creature())
        .map(|x| (g.perm_name(x), x.temp_kw & CANT_BLOCK != 0))
        .collect();
    (out, logged(&mut g))
}

/// "Target creature can't block this turn" in combat: the bot aims at the blocker that
/// costs it most among the legal targets, not one with hexproof (CR 702.11b), and a better
/// one made in response doesn't replace the one it chose (CR 601.2c).
#[test]
fn cant_block_takes_a_legal_target_and_keeps_it() {
    let kodiak = |text: &str| card("Kodiak", "{4}{G}", "Creature \u{2014} Bear", text, Some(("6", "6")));
    let cub = card("Cub", "{1}{G}", "Creature \u{2014} Bear", "", Some(("2", "2")));
    let (stopped, log) = stumble_in_combat(&[kodiak("Hexproof"), cub.clone()], false);
    assert_eq!(stopped, [("Kodiak".to_string(), false), ("Cub".to_string(), true)], "{log:#?}");
    let (stopped, log) = stumble_in_combat(&[cub], true);
    assert_eq!(stopped.len(), 2, "{log:#?}");
    assert_eq!(stopped[0], ("Cub".to_string(), true), "{log:#?}");
    assert!(!stopped[1].1, "{log:#?}");
}

/// Multiply by Zero: a target that gains hexproof in response is not made 0/0, and no
/// other creature is picked instead (CR 608.2b).
#[test]
fn multiply_by_zero_picks_no_second_target() {
    let db = db();
    let shy = "Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.";
    let d = prep(&[
        db.get("Multiply by Zero").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        card("Shy", "{4}{G}", "Creature \u{2014} Bear", shy, Some(("7", "7"))),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'U');
    lands(&mut g, 0, 4, 'B');
    let shy = put(&mut g, 1, 3);
    let cub = put(&mut g, 1, 4);
    g.players[0].hand = vec![0];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(log.iter().any(|l| l.contains("targets Shy")), "{log:#?}");
    assert!(g.idx(shy).is_some() && g.idx(cub).is_some(), "{log:#?}");
}

/// Galion's base power and toughness go on the creature announced, though a creature that
/// would grow more arrives before the trigger resolves (CR 603.3d).
#[test]
fn galion_keeps_the_creature_he_chose() {
    let db = db();
    let nurse = "Whenever this creature becomes the target of an ability, create a 0/1 green Plant creature token.";
    let d = prep(&[
        db.get("Galion, Elvenking's Butler").unwrap().clone(),
        card("Cub", "{G}", "Creature \u{2014} Bear", nurse, Some(("0", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let galion = put(&mut g, 0, 0);
    let cub = put(&mut g, 0, 1);
    let k = ability_of(&g, galion, |a| a.text.contains("become equal to ~'s"));
    g.log = Some(Vec::new());
    fire(&mut g, galion, k);
    let log = logged(&mut g);
    let want = (perm(&g, galion).p, perm(&g, galion).t);
    assert_eq!((perm(&g, cub).p, perm(&g, cub).t), want, "{log:#?}");
    let plant = g.perms.iter().find(|x| x.is_token()).expect("the Plant came first");
    assert_eq!((plant.p, plant.t), (0, 1), "{log:#?}");
}

/// An announced player who has hexproof as the spell resolves is no legal target, unless
/// it is the caster (CR 608.2b, 702.11c).
#[test]
fn an_announced_player_with_hexproof_is_no_legal_target() {
    let d = prep(&[card("Aegis", "{2}", "Artifact", "You have hexproof.", None)]);
    let mut g = game(&[&d, &d]);
    let t = &*crate::playtest::compile::ANY_PERMANENT;
    let ctx = crate::playtest::resolve::Ctx {
        ctrl: 0,
        src: None,
        snap: None,
        card: None,
        card_ref: None,
        subject: None,
        text: "target player loses 2 life.",
        until_eot: false,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let subject = crate::playtest::player_subject;
    assert!(g.target_legal_now(&ctx, t, subject(1)));
    put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    assert!(!g.target_legal_now(&ctx, t, subject(1)));
    assert!(g.target_legal_now(&ctx, t, subject(0)));
}

// ------------------------------------------------- SIM 47: two targets in one slot

/// Sanguine Indulgence and Macabre Waltz: both cards are announced as the spell is cast;
/// with one gone from the graveyard, only the other returns (CR 608.2b).
#[test]
fn two_graveyard_cards_are_announced() {
    let db = db();
    for name in ["Sanguine Indulgence", "Macabre Waltz"] {
        for raider in [false, true] {
            let raid = "Whenever an opponent casts a spell, exile target creature card from an opponent's graveyard.";
            let d = prep(&[
                db.get(name).unwrap().clone(),
                db.get("Swamp").unwrap().clone(),
                card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
                bear("Cub", "Creature \u{2014} Bear"),
                card("Moth", "{G}", "Creature \u{2014} Insect", "", Some(("1", "1"))),
                card("Raider", "{2}", "Artifact", raid, None),
            ]);
            let mut g = game(&[&d, &d]);
            g.active = 0;
            lands(&mut g, 0, 5, 'B');
            if raider {
                put(&mut g, 1, 5);
            }
            g.players[0].graveyard = vec![4, 3, 2];
            g.players[0].hand = vec![0];
            g.log = Some(Vec::new());
            assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{name}");
            let log = logged(&mut g);
            let done = at(&log, &format!("resolves {name}"));
            assert!(at(&log, "targets Ox in") < done && at(&log, "targets Cub in") < done, "{log:#?}");
            // Never the Moth, the card nobody targeted.
            assert!(g.players[0].graveyard.contains(&4), "{log:#?}");
            let back = 2 - raider as usize - (name == "Macabre Waltz") as usize;
            assert_eq!(g.players[0].hand.len(), back, "{name} {raider}: {log:#?}");
        }
    }
}

/// Yoshimaru: another creature of ours and its opponent are both announced; if our fighter
/// is gone, there is no fight and no other creature takes its place.
#[test]
fn yoshimaru_announces_both_fighters() {
    let db = db();
    for frail in [false, true] {
        let text = if frail {
            "Whenever this creature becomes the target of a spell or ability an opponent controls, destroy target creature an opponent controls."
        } else {
            ""
        };
        let d = prep(&[
            db.get("Yoshimaru, Scrappy Stray").unwrap().clone(),
            card("Moose", "{4}{G}", "Creature \u{2014} Elk", "", Some(("6", "6"))),
            card("Ox", "{4}{G}", "Creature \u{2014} Ox", text, Some(("5", "5"))),
            card("Elk", "{4}{G}", "Creature \u{2014} Elk", "", Some(("5", "6"))),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let dog = put(&mut g, 0, 0);
        let moose = put(&mut g, 0, 1);
        let spare = put(&mut g, 0, 3);
        let ox = put(&mut g, 1, 2);
        let k = ability_of(&g, dog, |a| a.text.contains("fights up to one"));
        g.log = Some(Vec::new());
        fire(&mut g, dog, k);
        let log = logged(&mut g);
        assert_eq!(g.idx(moose).is_none(), frail, "{log:#?}");
        assert_eq!(g.idx(ox).is_none(), !frail, "{log:#?}");
        assert_eq!(perm(&g, spare).damage, 0, "{log:#?}");
        if !frail {
            assert!(at(&log, "targets Moose") < at(&log, "resolves Yoshimaru"), "{log:#?}");
            assert_eq!(perm(&g, moose).damage, 5, "{log:#?}");
        }
    }
}

/// Iron Hills Stalwart and Swordsman: the Equipment and the creature are both announced.
#[test]
fn equipment_and_its_creature_are_announced() {
    let db = db();
    for name in ["Iron Hills Stalwart", "Swordsman, Sharp Scoundrel"] {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            card("Axe", "{1}", "Artifact \u{2014} Equipment", "Equipped creature gets +2/+0.\nEquip {2}", None),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let src = put(&mut g, 0, 0);
        let axe = put(&mut g, 0, 1);
        let k = ability_of(&g, src, |a| a.text.contains("target equipment"));
        g.log = Some(Vec::new());
        fire(&mut g, src, k);
        let log = logged(&mut g);
        let label = name.split(',').next().unwrap();
        assert!(at(&log, "targets Axe") < at(&log, &format!("resolves {label}")), "{log:#?}");
        assert_eq!(perm(&g, axe).attached, Some(src), "{log:#?}");
    }
}

/// Stinging Vitriol: the player it damages is the one whose hand is revealed.
#[test]
fn stinging_vitriol_takes_both_from_one_player() {
    let db = db();
    let d = prep(&[
        db.get("Stinging Vitriol").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        db.get("Mountain").unwrap().clone(),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'B');
    lands(&mut g, 0, 3, 'R');
    g.players[0].hand = vec![0];
    let life: Vec<i32> = [1, 2].map(|p| g.players[p].life as i32).into();
    for p in [1, 2] {
        g.players[p].hand = vec![3];
    }
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    for p in [1, 2] {
        let hurt = life[p - 1] - g.players[p].life as i32 == 2;
        assert_eq!(hurt, g.players[p].hand.is_empty(), "P{p}: {log:#?}");
    }
    assert_eq!([1, 2].iter().filter(|&&p| g.players[p].hand.is_empty()).count(), 1);
}

/// Klaw names the player, Absorbing Man and Hall of Echoes what they copy, before the
/// ability resolves.
#[test]
fn klaw_and_the_copiers_announce_their_target() {
    let db = db();
    for (name, words, target) in [
        ("Klaw, Sonic Subjugator", "reveals a number of cards", "P1"),
        ("Absorbing Man", "becomes a copy of up to one target", "Relic"),
        ("Hall of Echoes", "becomes a copy of target creature", "Ox"),
    ] {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
            card("Relic", "{6}", "Artifact", "{T}: Draw a card.", None),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let src = put(&mut g, 0, 0);
        put(&mut g, 0, 1);
        put(&mut g, 0, 2);
        g.players[1].hand = vec![1];
        let k = ability_of(&g, src, |a| a.text.contains(words));
        g.log = Some(Vec::new());
        fire(&mut g, src, k);
        let log = logged(&mut g);
        let label = name.split(',').next().unwrap();
        assert!(at(&log, &format!("targets {target}")) < at(&log, &format!("resolves {label}")), "{log:#?}");
        let x = perm(&g, src);
        match name {
            "Hall of Echoes" => assert!(x.is_creature() && x.p == 5, "{log:#?}"),
            "Absorbing Man" => assert!(x.copy_back.is_some() && x.is(T_ARTIFACT), "{log:#?}"),
            _ => assert!(g.players[1].hand.is_empty(), "{log:#?}"),
        }
    }
}

/// "Another" in a trigger's condition or a cost doesn't keep the source from being the
/// target; in what the ability does, it does (CR 115.1, 603.1).
#[test]
fn another_in_a_trigger_condition_allows_the_source() {
    let d = prep(&[
        card("Scout", "{G}", "Creature \u{2014} Elf", "Whenever another creature you control enters, put a +1/+1 counter on target creature you control.", Some(("1", "1"))),
        card("Guide", "{G}", "Creature \u{2014} Elf", "Whenever Guide attacks, put a +1/+1 counter on another target creature you control.", Some(("1", "1"))),
    ]);
    for (idx, grows) in [(0u16, true), (1, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let src = put(&mut g, 0, idx);
        let k = ability_of(&g, src, |a| a.text.contains("+1/+1 counter"));
        fire(&mut g, src, k);
        assert_eq!(perm(&g, src).counters, grows as i16);
    }
}

/// Absorbing Man never targets a permanent with hexproof (CR 702.11b): the best one he can
/// target is chosen instead.
#[test]
fn absorbing_man_passes_over_a_hexproof_permanent() {
    let db = db();
    let d = prep(&[
        db.get("Absorbing Man").unwrap().clone(),
        card("Idol", "{8}", "Artifact", "Hexproof\n{T}: Draw two cards.", None),
        card("Relic", "{2}", "Artifact", "{T}: Add {C}.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let man = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    put(&mut g, 1, 2);
    g.log = Some(Vec::new());
    let k = ability_of(&g, man, |a| a.text.contains("becomes a copy of up to one target"));
    fire(&mut g, man, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Relic") < at(&log, "resolves"), "{log:#?}");
}

/// "Another counter of that kind" (Powerful Broker) and "if that creature is another Hero"
/// (Wakandan Royal Guard) don't keep the source from being the target.
#[test]
fn another_counter_or_hero_allows_the_source() {
    let db = db();
    for (name, words) in [("Powerful Broker", "another counter"), ("Wakandan Royal Guard", "+1/+1 counter on target creature")] {
        let d = prep(&[db.get(name).unwrap().clone()]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let src = put(&mut g, 0, 0);
        let i = g.idx(src).unwrap();
        g.perms[i].counters = 1;
        g.log = Some(Vec::new());
        let k = ability_of(&g, src, |a| a.text.contains(words));
        fire(&mut g, src, k);
        let log = logged(&mut g);
        assert_eq!(perm(&g, src).counters, 2, "{name}: {log:#?}");
    }
}

/// Yoshimaru's opponent gains hexproof in response: no fight, and no other creature of
/// theirs takes its place.
#[test]
fn yoshimaru_does_not_pick_a_second_opponent() {
    let db = db();
    let shy = "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.";
    let d = prep(&[
        db.get("Yoshimaru, Scrappy Stray").unwrap().clone(),
        card("Moose", "{4}{G}", "Creature \u{2014} Elk", "", Some(("6", "6"))),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", shy, Some(("5", "5"))),
        card("Runt", "{G}", "Creature \u{2014} Ox", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let dog = put(&mut g, 0, 0);
    let moose = put(&mut g, 0, 1);
    let ox = put(&mut g, 1, 2);
    let runt = put(&mut g, 1, 3);
    g.log = Some(Vec::new());
    let k = ability_of(&g, dog, |a| a.text.contains("fights up to one"));
    fire(&mut g, dog, k);
    let log = logged(&mut g);
    assert!(log.iter().any(|l| l.contains("resolves Ox")), "{log:#?}");
    assert!(g.idx(ox).is_some() && g.idx(runt).is_some(), "{log:#?}");
    assert_eq!(perm(&g, moose).damage, 0, "{log:#?}");
}

/// The creature the Equipment was to go on is gone: the Equipment stays where it is.
#[test]
fn equipment_does_not_move_to_a_second_creature() {
    let db = db();
    let frail = "Whenever this creature becomes the target of a spell or ability, sacrifice this creature.";
    let d = prep(&[
        db.get("Iron Hills Stalwart").unwrap().clone(),
        card("Axe", "{1}", "Artifact \u{2014} Equipment", "Equipped creature gets +2/+0.\nEquip {2}", None),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", frail, Some(("9", "9"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let src = put(&mut g, 0, 0);
    let axe = put(&mut g, 0, 1);
    let ox = put(&mut g, 0, 2);
    g.log = Some(Vec::new());
    let k = ability_of(&g, src, |a| a.text.contains("target equipment"));
    fire(&mut g, src, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Ox") < at(&log, "resolves Iron Hills Stalwart"), "{log:#?}");
    assert!(g.idx(ox).is_none(), "{log:#?}");
    assert_eq!(perm(&g, axe).attached, None, "{log:#?}");
}

/// Garruk untaps two target lands (not one), chosen as his ability is activated; Paradox
/// Shaper and Immersturm Predator choose their graveyard card as the ability goes on the stack.
#[test]
fn garruk_shaper_and_predator_announce() {
    let db = db();
    let d = prep(&[
        db.get("Garruk, Curse Breaker").unwrap().clone(),
        db.get("Paradox Shaper").unwrap().clone(),
        db.get("Immersturm Predator").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let garruk = put(&mut g, 0, 0);
    let woods: Vec<u32> = (0..3).map(|_| put(&mut g, 0, 3)).collect();
    for &w in &woods {
        let i = g.idx(w).unwrap();
        g.perms[i].tapped = true;
    }
    g.log = Some(Vec::new());
    let k = ability_of(&g, garruk, |a| a.text.contains("two target lands"));
    fire(&mut g, garruk, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Forest (P0) (x2)") < at(&log, "resolves"), "{log:#?}");
    let up = woods.iter().filter(|&&w| !g.perms[g.idx(w).unwrap()].tapped).count();
    assert_eq!(up, 2, "{log:#?}");

    let shaper = put(&mut g, 0, 1);
    g.players[0].graveyard = vec![4];
    g.log = Some(Vec::new());
    let k = ability_of(&g, shaper, |a| a.text.contains("on the bottom of your library"));
    fire(&mut g, shaper, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Ox in P0's graveyard") < at(&log, "resolves"), "{log:#?}");
    assert!(g.players[0].graveyard.is_empty() && g.players[0].library[0] == 4, "{log:#?}");

    let drake = put(&mut g, 0, 2);
    for any in [true, false] {
        g.players[1].graveyard = if any { vec![4] } else { vec![] };
        let before = g.perms[g.idx(drake).unwrap()].counters;
        g.log = Some(Vec::new());
        let k = ability_of(&g, drake, |a| a.text.contains("becomes tapped"));
        fire(&mut g, drake, k);
        let log = logged(&mut g);
        if any {
            assert!(at(&log, "targets Ox in P1's graveyard") < at(&log, "resolves"), "{log:#?}");
        }
        assert!(g.players[1].graveyard.is_empty(), "{log:#?}");
        // ("Up to one": the counter comes without a card too.)
        assert_eq!(g.perms[g.idx(drake).unwrap()].counters, before + 1, "{any}: {log:#?}");
    }
}

/// Run Away Together: two creatures of different players, chosen as it is cast; Gone
/// Fishing (Lake-town Mariners): two of ours. One gone in response, the other still moves.
#[test]
fn two_permanents_are_announced() {
    let db = db();
    let fishing = "Exile two target creatures and/or lands you control, then return them to the battlefield under their owner's control.";
    let d = prep(&[
        db.get("Run Away Together").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        bear("Cub", "Creature \u{2014} Bear"),
        card("Fishing", "{1}{U}", "Instant", fishing, None),
        card("Hawk", "{1}", "Artifact", "Whenever an opponent casts a spell, destroy target creature an opponent controls.", None),
        card("Elf", "{1}{G}", "Creature \u{2014} Elf", "When this creature enters, you gain 3 life.", Some(("2", "2"))),
    ]);
    for hawk in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 5, 'U');
        let cub = put(&mut g, 0, 3);
        let ox = put(&mut g, 1, 2);
        let ox2 = put(&mut g, 1, 2);
        if hawk {
            put(&mut g, 1, 5);
        }
        g.players[0].hand = vec![0];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let log = logged(&mut g);
        let done = at(&log, "resolves Run Away Together");
        assert!(at(&log, "targets Cub") < done && at(&log, "targets Ox") < done, "{log:#?}");
        assert!(g.idx(cub).is_none(), "{log:#?}");
        // One Ox only: never two of the same player's.
        assert_eq!([ox, ox2].iter().filter(|&&x| g.idx(x).is_some()).count(), 1, "{log:#?}");
        assert_eq!(g.players[0].hand.contains(&3), !hawk, "{log:#?}");

        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 5, 'U');
        let elf = put(&mut g, 0, 6);
        if hawk {
            put(&mut g, 1, 5);
        }
        let life = g.players[0].life;
        g.players[0].hand = vec![4];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let log = logged(&mut g);
        let done = at(&log, "resolves Fishing");
        assert!(at(&log, "targets Elf") < done && at(&log, "targets Island") < done, "{log:#?}");
        assert!(g.idx(elf).is_none(), "{log:#?}");
        assert_eq!(g.players[0].life, life + if hawk { 0 } else { 3 }, "{log:#?}");
    }
}

/// Two targets of different kinds, all chosen as the spell or ability goes on the stack:
/// Twisted Fates, Way of the Warlord, Harmless Offering, Felling Blow, Settle the Wreckage.
#[test]
fn a_permanent_and_a_player_are_announced() {
    let db = db();
    let warlord = "{T}: This creature deals 2 damage to up to one target creature or planeswalker and 2 damage to target player.";
    let d = prep(&[
        db.get("Twisted Fates").unwrap().clone(),
        db.get("Harmless Offering").unwrap().clone(),
        db.get("Felling Blow").unwrap().clone(),
        db.get("Settle the Wreckage").unwrap().clone(),
        card("Warlord", "{4}", "Creature \u{2014} Golem", warlord, Some(("1", "9"))),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        bear("Cub", "Creature \u{2014} Bear"),
        card("Hawk", "{1}", "Artifact", "Whenever an opponent casts a spell, destroy target creature an opponent controls.", None),
        card("Mite", "{W}", "Creature \u{2014} Insect", "", Some(("0", "1"))),
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Plains", 'W'),
    ]);
    let set = |hawk: bool, mine: &[u16], theirs: &[u16]| {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for c in ['B', 'R', 'G', 'W'] {
            lands(&mut g, 0, 4, c);
        }
        let a: Vec<u32> = mine.iter().map(|&c| put(&mut g, 0, c)).collect();
        let b: Vec<u32> = theirs.iter().map(|&c| put(&mut g, 1, c)).collect();
        if hawk {
            put(&mut g, 1, 7);
        }
        g.log = Some(Vec::new());
        (g, a, b)
    };
    let cast = |g: &mut Game, c: u16| {
        g.players[0].hand = vec![c];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        logged(g)
    };
    // Twisted Fates: their Ox, and us for the counters.
    let (mut g, a, b) = set(false, &[6], &[5]);
    let log = cast(&mut g, 0);
    let done = at(&log, "resolves Twisted Fates");
    assert!(at(&log, "targets Ox") < done && at(&log, "targets P0") < done, "{log:#?}");
    assert!(g.idx(b[0]).is_none() && g.perms[g.idx(a[0]).unwrap()].counters == 1, "{log:#?}");

    // Harmless Offering: the Mite to player 1; nothing else if the Mite is gone by then.
    for hawk in [false, true] {
        let (mut g, a, _) = set(hawk, &[8], &[]);
        let log = cast(&mut g, 1);
        let done = at(&log, "resolves Harmless Offering");
        assert!(at(&log, "targets Mite") < done && at(&log, "targets P1") < done, "{log:#?}");
        assert_eq!(g.idx(a[0]).map(|i| g.perms[i].ctrl), (!hawk).then_some(1), "{log:#?}");
        assert!(!g.perms.iter().any(|x| hawk && x.ctrl == 1 && x.owner == 0), "{log:#?}");
    }

    // Felling Blow: our Ox with its counter deals 6 to theirs; without it, no other of our
    // creatures deals the damage.
    for hawk in [false, true] {
        let (mut g, a, b) = set(hawk, &[5, 6], &[5]);
        let log = cast(&mut g, 2);
        let done = at(&log, "resolves Felling Blow");
        assert!(log[..done].iter().filter(|l| l.contains("Ox")).count() >= 1, "{log:#?}");
        assert_eq!(g.idx(a[0]).is_some(), !hawk, "{log:#?}");
        assert_eq!(g.idx(b[0]).is_some(), hawk, "{log:#?}");
    }

    // Settle the Wreckage: the player is chosen as it is cast; their attackers go.
    let (mut g, _, b) = set(false, &[6], &[5, 5]);
    g.active = 1;
    let i = g.idx(b[0]).unwrap();
    g.perms[i].attacking = true;
    let log = cast(&mut g, 3);
    assert!(at(&log, "targets P1") < at(&log, "resolves Settle"), "{log:#?}");
    assert!(g.idx(b[0]).is_none() && g.idx(b[1]).is_some(), "{log:#?}");

    // Way of the Warlord's ability: a creature and a player, or only a player.
    for cub in [true, false] {
        let (mut g, a, b) = set(false, &[4], if cub { &[6] } else { &[] });
        let life = g.players[1].life;
        let k = ability_of(&g, a[0], |x| x.text.contains("target player"));
        fire(&mut g, a[0], k);
        let log = logged(&mut g);
        assert!(at(&log, "targets P1") < at(&log, "resolves"), "{log:#?}");
        assert_eq!(g.players[1].life, life - 2, "{log:#?}");
        assert!(!b.iter().any(|&x| g.idx(x).is_some()), "{log:#?}");
    }
}

/// Tomik gives flying to a creature with a +1/+1 counter (never one without); Desperate
/// Futurescribe picks another creature as the trigger goes on the stack, either way.
#[test]
fn tomik_and_futurescribe_pick_their_creature_first() {
    let db = db();
    let d = prep(&[
        db.get("Tomik, Orzhov Lawmage").unwrap().clone(),
        db.get("Desperate Futurescribe").unwrap().clone(),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let tomik = put(&mut g, 0, 0);
    let ox = put(&mut g, 0, 2);
    let cub = put(&mut g, 0, 3);
    let i = g.idx(cub).unwrap();
    g.perms[i].counters = 1;
    g.recalc();
    g.log = Some(Vec::new());
    let k = ability_of(&g, tomik, |a| a.text.contains("gains flying"));
    fire(&mut g, tomik, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Cub") < at(&log, "resolves"), "{log:#?}");
    assert!(g.perms[g.idx(cub).unwrap()].has(FLYING), "{log:#?}");
    assert!(!g.perms[g.idx(ox).unwrap()].has(FLYING), "{log:#?}");

    for scried in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].scried_turn = scried;
        let scribe = put(&mut g, 0, 1);
        let cub = put(&mut g, 0, 3);
        g.log = Some(Vec::new());
        let k = ability_of(&g, scribe, |a| a.text.contains("instead") == scried);
        fire(&mut g, scribe, k);
        let log = logged(&mut g);
        assert!(at(&log, "targets Cub") < at(&log, "resolves"), "{log:#?}");
        let x = &g.perms[g.idx(cub).unwrap()];
        assert_eq!((x.p, x.counters), (3, scried as i16), "{log:#?}");
    }
}

/// "Sacrifices a nonland permanent" (Perforating Artist): never a basic land.
#[test]
fn a_basic_land_is_not_a_nonland_permanent() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert_eq!(ai::sacrifice_choice_r(&g, 0, T_NONLAND, &Default::default()), None);
    assert_eq!(ai::fodder(&g, 0, T_NONLAND, u32::MAX), None);
    let cub = put(&mut g, 0, 1);
    let pick = ai::sacrifice_choice_r(&g, 0, T_NONLAND, &Default::default());
    assert_eq!(pick, g.idx(cub));
}

/// CR 601.2c: a spell needs a legal choice for each of its targets. Run Away Together needs
/// two players' creatures, Harmless Offering an opponent without hexproof, Felling Blow and
/// Bite Down a creature on each side.
#[test]
fn a_spell_needs_all_of_its_targets() {
    let db = db();
    let d = prep(&[
        db.get("Run Away Together").unwrap().clone(),
        db.get("Harmless Offering").unwrap().clone(),
        db.get("Felling Blow").unwrap().clone(),
        db.get("Bite Down").unwrap().clone(),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        card("Leyline", "{2}", "Enchantment", "You have hexproof.", None),
    ]);
    // (card, ours, theirs, castable)
    let ox: &[u16] = &[4];
    let cases: [(usize, &[u16], &[u16], bool); 11] = [
        (0, &[], &[4, 4], false),
        (0, &[4, 4], &[], false),
        (0, ox, ox, true),
        (1, ox, &[5], false),
        (1, ox, &[], true),
        (2, ox, &[], false),
        (2, &[], ox, false),
        (2, ox, ox, true),
        (3, ox, &[], false),
        (3, &[], ox, false),
        (3, ox, ox, true),
    ];
    for (c, mine, theirs, ok) in cases {
        let mut g = game(&[&d, &d]);
        for &x in mine {
            put(&mut g, 0, x);
        }
        for &x in theirs {
            put(&mut g, 1, x);
        }
        let card = &d.cards[c];
        assert_eq!(g.targets_exist(0, card, &card.abilities), ok, "{} {mine:?} {theirs:?}", card.name);
    }
}

/// Run Away Together leaves the creature that gained hexproof in response (CR 608.2b); Felling
/// Blow aims at what its creature kills with the counter on it.
#[test]
fn run_away_and_felling_blow_judge_their_targets() {
    let db = db();
    let shy = "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.";
    let d = prep(&[
        db.get("Run Away Together").unwrap().clone(),
        db.get("Felling Blow").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Forest", 'G'),
        bear("Cub", "Creature \u{2014} Bear"),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", shy, Some(("5", "5"))),
        card("Imp", "{1}{G}", "Creature \u{2014} Imp", "", Some(("3", "3"))),
        card("Elk", "{6}{G}", "Creature \u{2014} Elk", "", Some(("4", "4"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'U');
    let cub = put(&mut g, 0, 4);
    let ox = put(&mut g, 1, 5);
    g.players[0].hand = vec![0];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(at(&log, "targets Ox") < at(&log, "resolves Run Away Together"), "{log:#?}");
    assert!(g.idx(ox).is_some() && g.idx(cub).is_none(), "{log:#?}");

    // Felling Blow: our 3/3 will be a 4/4 as it bites, so the 4/4 is worth aiming at.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'G');
    put(&mut g, 0, 6);
    let elk = put(&mut g, 1, 7);
    let cub = put(&mut g, 1, 4);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(g.idx(elk).is_none() && g.idx(cub).is_some(), "{log:#?}");
}

/// Kiora, Zimone, Null Summoner, Clash of Elements and Trickster's Stratagem choose their
/// targets as they go on the stack, and do what they say to those.
#[test]
fn five_more_cards_announce() {
    let db = db();
    let d = prep(&[
        db.get("Kiora of Salt and Sand").unwrap().clone(),
        db.get("Zimone, Paradox Sculptor").unwrap().clone(),
        db.get("Null Summoner").unwrap().clone(),
        db.get("Clash of Elements").unwrap().clone(),
        db.get("Trickster's Stratagem").unwrap().clone(),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        bear("Cub", "Creature \u{2014} Bear"),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Swamp", 'B'),
    ]);
    let new = || {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for c in ['U', 'R', 'B'] {
            lands(&mut g, 0, 5, c);
        }
        g
    };
    let mut g = new();
    let kiora = put(&mut g, 0, 0);
    let ox = put(&mut g, 0, 5);
    let cub = put(&mut g, 0, 6);
    let i = g.idx(ox).unwrap();
    (g.perms[i].attacking, g.perms[i].tapped) = (true, true);
    g.players[0].loyalty_turn = true;
    g.log = Some(Vec::new());
    let k = ability_of(&g, kiora, |a| a.text.contains("untap target attacking"));
    fire(&mut g, kiora, k);
    let log = logged(&mut g);
    assert!(at(&log, "targets Ox") < at(&log, "resolves"), "{log:#?}");
    assert!(!perm(&g, ox).tapped && perm(&g, ox).has(UNBLOCKABLE), "{log:#?}");
    assert!(!perm(&g, cub).has(UNBLOCKABLE) && !perm(&g, kiora).has(UNBLOCKABLE), "{log:#?}");

    let mut g = new();
    let zimone = put(&mut g, 0, 1);
    let ids = [put(&mut g, 0, 5), put(&mut g, 0, 6)];
    for (id, n) in ids.into_iter().zip([3, 2]) {
        let i = g.idx(id).unwrap();
        g.perms[i].counters = n;
    }
    g.log = Some(Vec::new());
    let k = ability_of(&g, zimone, |a| a.text.contains("double the number"));
    fire(&mut g, zimone, k);
    let log = logged(&mut g);
    let done = at(&log, "resolves");
    assert!(at(&log, "targets Ox") < done && at(&log, "targets Cub") < done, "{log:#?}");
    assert_eq!(ids.map(|x| perm(&g, x).counters), [6, 4], "{log:#?}");

    let mut g = new();
    g.players[0].hand = vec![2];
    g.players[1].hand = vec![5];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(at(&log, "targets P1") < at(&log, "resolves Null Summoner: when"), "{log:#?}");
    assert!(g.players[1].hand.is_empty(), "{log:#?}");

    let mut g = new();
    let ox = put(&mut g, 1, 5);
    g.players[0].hand = vec![3];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    assert!(at(&log, "targets Ox") < at(&log, "resolves Clash"), "{log:#?}");
    assert!(g.idx(ox).is_none(), "{log:#?}");

    // The Cub connives: a nonland card discarded, so a counter - on it, not lost.
    let mut g = new();
    let ox = put(&mut g, 1, 5);
    let cub = put(&mut g, 0, 6);
    g.players[0].hand = vec![4];
    g.players[0].library = vec![5; 5].into();
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = logged(&mut g);
    let done = at(&log, "resolves Trickster");
    assert!(at(&log, "targets Ox") < done && at(&log, "targets Cub") < done, "{log:#?}");
    assert!(g.idx(ox).is_none() && perm(&g, cub).counters == 1, "{log:#?}");
}

/// A board for the modal tests: lands of every colour for player 0, and `cards` from the
/// database followed by a 5/5 Ox, a 2/2 Cub, a 3-mana Relic and a 4-mana Shrine.
fn modal_deck(db: &CardDb, cards: &[&str]) -> Prepared {
    let mut v: Vec<Card> = cards.iter().map(|n| db.get(n).unwrap().clone()).collect();
    v.extend([
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        bear("Cub", "Creature \u{2014} Bear"),
        card("Relic", "{3}", "Artifact", "", None),
        card("Shrine", "{3}{W}", "Enchantment", "", None),
    ]);
    v.extend([('W', "Plains"), ('U', "Island"), ('B', "Swamp"), ('R', "Mountain"), ('G', "Forest")].map(|(c, n)| Card::basic_land(n, c)));
    prep(&v)
}

fn modal_game(d: &Prepared) -> Game<'_> {
    let mut g = game(&[d, d]);
    g.active = 0;
    for c in ['W', 'U', 'B', 'R', 'G'] {
        lands(&mut g, 0, 4, c);
    }
    g.log = Some(Vec::new());
    g
}

/// Every modal card of the pool with a mode that targets chooses its modes and targets as it
/// goes on the stack (CR 601.2b-c, 603.3c), except Hawkeye's, paid for as it resolves.
#[test]
fn modal_cards_announce_their_modes() {
    let db = db();
    let mut late = Vec::new();
    let mut n = 0;
    for c in db.cards.iter().filter(|c| !crate::sets::unfinished(c)) {
        let sc = compile::compile(c);
        for a in sc.abilities.iter().chain(sc.back.iter().flat_map(|b| b.abilities.iter())) {
            if a.modal && a.mode_views.iter().any(|v| v.text.contains("target")) {
                n += 1;
                if !a.modes_announce {
                    late.push(c.name.clone());
                }
            }
        }
    }
    assert!(n >= 49, "{n}");
    for known in ["HULK SMASH!", "Murdock's Crusade", "Archive Arbiter", "Charming Prince", "Kykar, Zephyr Awakener", "Valorous Stance"] {
        assert!(!late.iter().any(|l| l == known), "{late:?}");
    }
    late.retain(|l| l != "Hawkeye, Master Marksman");
    assert!(late.is_empty(), "{late:?}");
}

/// The mode and the target are known before the spell or ability resolves, and the mode does
/// what it says to that target.
#[test]
fn a_modal_spell_chooses_its_mode_and_target_as_it_is_cast() {
    let db = db();
    let d = modal_deck(&db, &["HULK SMASH!", "Murdock's Crusade", "Valorous Stance", "Bushwhack", "Gnashing of Teeth", "Vraska's Final Mercy"]);
    let ox = 6;
    for (k, name) in ["HULK SMASH!", "Murdock's Crusade", "Valorous Stance", "Bushwhack", "Vraska's Final Mercy"].iter().enumerate() {
        let hand = if k == 4 { 5 } else { k as u16 };
        let mut g = modal_game(&d);
        put(&mut g, 0, ox);
        let mine = put(&mut g, 0, ox);
        let mine = g.idx(mine).unwrap();
        g.perms[mine].counters = 2;
        g.recalc();
        let theirs = put(&mut g, 1, ox);
        g.players[0].hand = vec![hand];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{name}");
        let log = logged(&mut g);
        let done = at(&log, "P0 resolves ");
        assert!(at(&log, " chooses: ") < done, "{name}: {log:#?}");
        assert!(log[..done].iter().any(|l| l.contains("targets Ox")), "{name}: {log:#?}");
        assert!(g.idx(theirs).is_none(), "{name}: {log:#?}");
    }
}

/// Casts `card` of player 0's deck `d` with mode `m` of its (modal) ability, or triggers it
/// for permanent `src`: announced, then `between` happens, then it resolves.
fn play_mode(g: &mut Game, d: &Prepared, card: u16, m: usize, src: Option<u32>, between: impl FnOnce(&mut Game, &Announced)) -> Vec<String> {
    let k = d.cards[card as usize].abilities.iter().position(|a| a.modal).unwrap();
    let a = g.players[0].cards[card as usize].abilities[k].clone();
    let ctx = resolve::Ctx {
        ctrl: 0,
        src,
        snap: None,
        card: Some(&d.cards[card as usize]),
        card_ref: Some((0, card)),
        subject: None,
        text: &a.text,
        until_eot: false,
        overload: false,
        card_restr: a.card_restr,
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let ann = g.announce_modes(&ctx, &a, Some(vec![(m, 0)]), ((0, card), false));
    between(g, &ann);
    if src.is_none() {
        g.ext.spell_targets = Some(ann);
    } else {
        g.ext.ability_stored = Some(ann);
    }
    g.resolve_pending(Pending {
        ctrl: 0,
        source: src,
        card: (0, card),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: src.is_none(),
        that_player: None,
        reflexive: false,
    });
    g.sba();
    logged(g)
}

/// The modes that didn't choose as they are cast before: each keeps the target it announced.
#[test]
fn each_kind_of_mode_keeps_its_announced_target() {
    let db = db();
    let d = modal_deck(&db, &["Gnashing of Teeth", "Compel Brutality", "Icy Reception", "Atlantis Attacks", "Epic Fight", "The Ruinous Wrecking Crew", "Charming Prince", "Charge the Sanctum", "Kaito, Cunning Infiltrator", "Archive Arbiter"]);
    let (ox, cub, relic) = (10, 11, 12);
    let one = |a: &Announced, id: u32| assert_eq!(a.slots, [vec![id]]);

    // "Creatures target player controls get -1/-1": that player's, whoever has more later.
    let mut g = modal_game(&d);
    let ours = put(&mut g, 0, cub);
    let theirs = [put(&mut g, 1, cub), put(&mut g, 1, ox)];
    let log = play_mode(&mut g, &d, 0, 1, None, |_, a| one(a, state::player_subject(1)));
    assert_eq!(theirs.map(|x| perm(&g, x).t), [1, 4], "{log:#?}");
    assert_eq!(perm(&g, ours).t, 2);

    // "Target planeswalker you control deals damage equal to its loyalty".
    let mut g = modal_game(&d);
    let kaito = put(&mut g, 0, 8);
    let theirs = put(&mut g, 1, ox);
    let i = g.idx(kaito).unwrap();
    g.perms[i].loyalty = 5;
    let log = play_mode(&mut g, &d, 1, 1, None, |_, a| assert_eq!(a.slots, [vec![kaito], vec![theirs]]));
    assert!(g.idx(theirs).is_none(), "{log:#?}");
    // (The planeswalker gone: no damage.)
    let mut g = modal_game(&d);
    let kaito = put(&mut g, 0, 8);
    let theirs = put(&mut g, 1, cub);
    let log = play_mode(&mut g, &d, 1, 1, None, |g, _| {
        let i = g.idx(kaito).unwrap();
        g.destroy(i);
    });
    assert_eq!(perm(&g, theirs).damage, 0, "{log:#?}");

    // "Target creature gets -5/-0".
    let mut g = modal_game(&d);
    let theirs = put(&mut g, 1, ox);
    play_mode(&mut g, &d, 2, 1, None, |_, a| one(a, theirs));
    g.recalc();
    assert_eq!(perm(&g, theirs).p, 0);

    // "Return one or two target nonland permanents": two of them in one slot.
    let mut g = modal_game(&d);
    let two = [put(&mut g, 1, ox), put(&mut g, 1, relic)];
    let log = play_mode(&mut g, &d, 3, 1, None, |_, a| assert_eq!(a.slots[0].len(), 2));
    assert!(two.iter().all(|&x| g.idx(x).is_none()), "{log:#?}");

    // "Target creature you control fights target creature an opponent controls".
    let mut g = modal_game(&d);
    let (a, b) = (put(&mut g, 0, ox), put(&mut g, 1, cub));
    let log = play_mode(&mut g, &d, 4, 1, None, |_, x| assert_eq!(x.slots, [vec![a, b]]));
    assert!(g.idx(b).is_none() && perm(&g, a).damage == 2, "{log:#?}");
    // (Ours gone: nobody else fights for it.)
    let mut g = modal_game(&d);
    let (a, b) = (put(&mut g, 0, ox), put(&mut g, 1, cub));
    let other = put(&mut g, 0, cub);
    let log = play_mode(&mut g, &d, 4, 1, None, |g, _| {
        let i = g.idx(a).unwrap();
        g.destroy(i);
    });
    assert!(perm(&g, b).damage == 0 && perm(&g, other).damage == 0, "{log:#?}");

    // "Destroy target token".
    let mut g = modal_game(&d);
    let crew = put(&mut g, 0, 5);
    put(&mut g, 1, ox);
    let tok = token(&mut g, 1, 3);
    g.log = Some(Vec::new());
    let log = play_mode(&mut g, &d, 5, 2, Some(crew), |_, a| one(a, tok));
    assert!(g.idx(tok).is_none(), "{log:#?}");

    // "Exile another target creature you own. Return it ... at the next end step".
    let mut g = modal_game(&d);
    let prince = put(&mut g, 0, 6);
    let arbiter = put(&mut g, 0, 9);
    let log = play_mode(&mut g, &d, 6, 2, Some(prince), |g, a| {
        assert_eq!(a.slots, [vec![arbiter]]);
        g.log = Some(Vec::new());
    });
    assert!(g.idx(arbiter).is_none(), "{log:#?}");

    // "... gains first strike until end of turn. Put a +1/+1 counter on it."
    let mut g = modal_game(&d);
    let ours = put(&mut g, 0, cub);
    let log = play_mode(&mut g, &d, 7, 1, None, |_, a| assert_eq!(a.slots, [vec![ours], vec![ours]]));
    g.recalc();
    assert!(perm(&g, ours).counters == 1 && perm(&g, ours).p == 5 && perm(&g, ours).has(FIRST_STRIKE), "{log:#?}");
}

/// Two modes at once (teamwork, "choose one or both") keep each other's targets apart: one
/// target gone, the other mode still happens to its own (CR 608.2b).
#[test]
fn two_modes_keep_their_own_targets() {
    let db = db();
    let d = modal_deck(&db, &["HULK SMASH!", "Pinecone Strike"]);
    for gone in [None, Some(0), Some(1)] {
        let mut g = modal_game(&d);
        let ours = put(&mut g, 0, 2);
        let relic = put(&mut g, 1, 4);
        let theirs = put(&mut g, 1, 3);
        let k = d.cards[0].abilities.iter().position(|a| a.modal).unwrap();
        g.players[0].hand = vec![0];
        g.log = Some(Vec::new());
        let a = g.players[0].cards[0].abilities[k].clone();
        let ctx = resolve::Ctx {
            ctrl: 0,
            src: None,
            snap: None,
            card: Some(&d.cards[0]),
            card_ref: Some((0, 0)),
            subject: None,
            text: &a.text,
            until_eot: false,
            overload: false,
            card_restr: a.card_restr,
            x: None,
            paid: None,
            teamwork: true,
            about: None,
        };
        let ann = g.announce_modes(&ctx, &a, None, ((0, 0), false));
        assert_eq!(ann.modes, Some(vec![(0, 1), (1, 2)]));
        assert_eq!(ann.slots, [vec![relic], vec![ours], vec![theirs]]);
        if let Some(n) = gone {
            let i = g.idx([relic, theirs][n]).unwrap();
            g.destroy(i);
        }
        g.ext.spell_targets = Some(ann);
        g.resolve_pending(Pending {
            ctrl: 0,
            source: None,
            card: (0, 0),
            back: false,
            ability: k as u16,
            snapshot: None,
            subject: None,
            teamwork: true,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: true,
            that_player: None,
            reflexive: false,
        });
        g.sba();
        let log = logged(&mut g);
        assert!(g.idx(relic).is_none() && g.idx(theirs).is_none(), "{gone:?} {log:#?}");
    }
}

/// A copy of a modal spell has the modes chosen for the original (CR 707.10), whatever
/// would be best now, and chooses its own targets.
#[test]
fn a_copy_of_a_modal_spell_keeps_its_modes() {
    let db = db();
    let d = modal_deck(&db, &["Abrade"]);
    let mut g = modal_game(&d);
    put(&mut g, 1, 1);
    let relics = [put(&mut g, 1, 3), put(&mut g, 1, 3)];
    let cub = put(&mut g, 1, 2);
    g.log = Some(Vec::new());
    g.copy_spell_as(0, ((0, 0), false), (None, false, false), Some(vec![(1, 1)]));
    let log = logged(&mut g);
    assert_eq!(relics.iter().filter(|&&r| g.idx(r).is_none()).count(), 1, "{log:#?}");
    assert_eq!(perm(&g, cub).damage, 0, "{log:#?}");
}

/// The mode chosen as the spell was cast stays chosen: its target gone, the spell doesn't
/// resolve and no other mode happens instead (CR 608.2b, 700.2).
#[test]
fn a_modal_spell_whose_target_is_gone_does_nothing() {
    let db = db();
    let d = modal_deck(&db, &["Abrade"]);
    let mut g = modal_game(&d);
    // Both modes could hit something; the artifact mode is the one announced.
    let relic = put(&mut g, 1, 3);
    let cub = put(&mut g, 1, 2);
    let log = play_mode(&mut g, &d, 0, 1, None, |g, a| {
        assert_eq!(a.slots, [vec![relic]]);
        let i = g.idx(relic).unwrap();
        g.destroy(i);
    });
    at(&log, "none of its targets is legal any more");
    assert!(g.idx(cub).is_some_and(|i| g.perms[i].damage == 0), "{log:#?}");
}

/// A bite or a planeswalker's damage as a mode needs a creature (a planeswalker) of ours.
#[test]
fn a_mode_without_a_target_of_ours_cannot_be_chosen() {
    let db = db();
    let d = modal_deck(&db, &["HULK SMASH!", "Compel Brutality"]);
    for hand in [0, 1] {
        let mut g = modal_game(&d);
        put(&mut g, 1, 2);
        g.players[0].hand = vec![hand];
        assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()), "no creature of ours: {hand}");
        put(&mut g, 0, 3);
        assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()), "{hand}");
    }
}

/// Trickster's Stratagem: "up to one" is only its second target; the first is needed.
#[test]
fn an_up_to_after_the_first_target_leaves_the_first_required() {
    let db = db();
    let d = modal_deck(&db, &["Trickster's Stratagem", "Restorative Technique"]);
    let mut g = modal_game(&d);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![0, 1];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()), "no creature of an opponent's");
    // ("Target player gains 2 life ... up to one target creature".)
    assert!(g.can_cast(0, Src::Hand(1), CastOpts::default()));
    put(&mut g, 1, 3);
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()));
}

/// Garruk's lands, Zimone's creatures and Harmless Offering's gift: one that left since it
/// was announced gets nothing, and no other takes its place (CR 608.2b).
#[test]
fn an_announced_target_that_left_is_not_replaced() {
    let db = db();
    let d = modal_deck(&db, &["Garruk, Curse Breaker", "Zimone, Paradox Sculptor", "Harmless Offering"]);
    let (ox, cub) = (3, 4);
    let ctx = |a: &'_ SimAbility, card: u16, src| resolve::Ctx {
        ctrl: 0,
        src,
        snap: None,
        card: Some(&d.cards[card as usize]),
        card_ref: Some((0, card)),
        subject: None,
        text: Box::leak(a.text.to_string().into_boxed_str()),
        until_eot: a.until_eot,
        overload: false,
        card_restr: a.card_restr,
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let run = |g: &mut Game, card: u16, k: usize, src: Option<u32>, lose: fn(&Announced) -> u32| {
        let a = g.players[0].cards[card as usize].abilities[k].clone();
        let slots = compile::announce_slots(&a).unwrap();
        let ann = g.announce_targets_of(&ctx(&a, card, src), &a, &slots, ((0, card), false));
        let i = g.idx(lose(&ann)).unwrap();
        g.destroy(i);
        if src.is_none() {
            g.ext.spell_targets = Some(ann.clone());
        } else {
            g.ext.ability_stored = Some(ann.clone());
        }
        g.resolve_pending(Pending {
            ctrl: 0,
            source: src,
            card: (0, card),
            back: false,
            ability: k as u16,
            snapshot: None,
            subject: None,
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: src.is_none(),
            that_player: None,
            reflexive: false,
        });
        ann
    };
    let which = |card: u16, w: &str| d.cards[card as usize].abilities.iter().position(|a| a.text.contains(w)).unwrap();

    let mut g = modal_game(&d);
    let garruk = put(&mut g, 0, 0);
    for x in g.perms.iter_mut() {
        x.tapped = x.is(T_LAND);
    }
    run(&mut g, 0, which(0, "untap"), Some(garruk), |a| a.slots[0][0]);
    assert_eq!(g.perms.iter().filter(|x| x.is(T_LAND) && !x.tapped).count(), 1, "{:#?}", g.log);

    let mut g = modal_game(&d);
    let zimone = put(&mut g, 0, 1);
    let ids = [put(&mut g, 0, ox), put(&mut g, 0, cub), put(&mut g, 0, cub)];
    for (n, id) in ids.iter().enumerate() {
        let i = g.idx(*id).unwrap();
        g.perms[i].counters = 4 - n as i16;
    }
    let ann = run(&mut g, 1, which(1, "double the number"), Some(zimone), |a| a.slots[0][0]);
    let gone = ann.slots[0][0];
    for (n, id) in ids.iter().enumerate().filter(|(_, id)| **id != gone) {
        let times = 1 + ann.slots[0].contains(id) as i16;
        assert_eq!(perm(&g, *id).counters, (4 - n as i16) * times, "{:#?}", g.log);
    }

    let mut g = modal_game(&d);
    put(&mut g, 0, ox);
    put(&mut g, 0, cub);
    let mine = g.perms.iter().filter(|x| x.ctrl == 0).count();
    let pick = |a: &Announced| *a.slots.iter().flatten().find(|&&id| state::subject_player(id).is_none()).unwrap();
    run(&mut g, 2, 0, None, pick);
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0).count(), mine - 1, "{:#?}", g.log);
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 1).count(), 0, "{:#?}", g.log);
}

/// What an ability does "when you do" needs no target before it is done (CR 603.12), and a
/// text's untargeted creatures are no targets (CR 601.2c counts "target"s).
#[test]
fn only_the_targets_named_are_needed() {
    let d = prep(&[
        card("Gift", "{G}", "Sorcery", "Destroy target artifact. Put a +1/+1 counter on a creature you control.", None),
        card("Relic", "{3}", "Artifact", "", None),
        card("Forest", "", "Basic Land \u{2014} Forest", "{T}: Add {G}.", None),
        card("Rite", "{G}", "Sorcery", "Destroy target artifact. When you do, destroy target enchantment.", None),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'G');
    g.players[0].hand = vec![0];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()), "no artifact");
    put(&mut g, 1, 1);
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()), "a creature of ours isn't a target");
    g.players[0].hand = vec![3];
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()), "the enchantment is chosen later");
}

/// Announces ability `words` of player 0's card `card` (from the battlefield as `src`, or as
/// a spell), lets `between` happen, then resolves it. With `x` and `kicked` as cast.
fn announce_then(
    g: &mut Game,
    card: u16,
    words: &str,
    src: Option<u32>,
    (x, kicked): (Option<i32>, bool),
    between: impl FnOnce(&mut Game, &mut Announced),
) -> Vec<String> {
    let cards = g.players[0].cards;
    let c = &cards[card as usize];
    let k = c.abilities.iter().position(|a| a.text.contains(words)).unwrap_or_else(|| panic!("{}: {words}", c.name));
    let a = &c.abilities[k];
    let view = compile::reflexive_view(a);
    let ab = view.unwrap_or(a);
    let ctx = resolve::Ctx {
        ctrl: 0,
        src,
        snap: None,
        card: Some(c),
        card_ref: Some((0, card)),
        subject: None,
        text: &ab.text,
        until_eot: ab.until_eot,
        overload: false,
        card_restr: ab.card_restr,
        x,
        paid: None,
        teamwork: false,
        about: None,
    };
    let slots = compile::announce_slots(ab).unwrap_or_else(|| panic!("{} chooses late: {}", c.name, ab.text));
    let mut ann = g.announce_targets_of(&ctx, ab, &slots, ((0, card), false));
    between(g, &mut ann);
    if src.is_none() {
        g.ext.spell_targets = Some(ann);
    } else {
        g.ext.ability_stored = Some(ann);
    }
    g.resolve_pending(Pending {
        ctrl: 0,
        source: src,
        card: (0, card),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked,
        overloaded: false,
        x,
        cast: src.is_none(),
        that_player: None,
        reflexive: view.is_some(),
    });
    g.sba();
    logged(g)
}

const PLAIN: (Option<i32>, bool) = (None, false);

/// The cards whose own wording names their targets (`compile::one_card_slots`), as they are in
/// the database: every one of them chooses as it goes on the stack.
#[test]
fn cards_with_a_wording_of_their_own_announce() {
    let db = db();
    for (name, words) in [
        ("Shuri, Wakandan Inventor", "becomes a copy of a second"),
        ("The Eagles Are Coming!", "each chosen creature"),
        ("Hidetsugu's Second Rite", "exactly 10 life"),
        ("Cruel Calculations", "target player's graveyard"),
        ("Sting, Bilbo's Sword", "hone counter on ~ for each"),
        ("Vow to Erebor", "untap target creature"),
        ("Flourishing Grapple", "loses all abilities"),
        ("Primal Witchstalker", "land card from your graveyard"),
        ("Grim Reaper, Lethal Legionnaire", "tapped and attacking"),
        ("Construct a Cosmic Cube", "during their next turn"),
        ("Doom Reigns Supreme", "exiles the top five"),
        ("Inside Information", "top x cards"),
        ("Restorative Technique", "searches their library"),
        ("Cloak and Dagger, Entwined", "choose target opponent"),
        ("Heroic Feast", "up to that many target"),
        ("Divine Resilience", "any number of target"),
        ("The Super Hero Civil War", "total mana value"),
        ("Eagle's Rescue", "attached to target"),
        ("Abyssal Harvester", "put there this turn"),
        ("Fiery Annihilation", "target equipment"),
        ("Soul-Shackled Zombie", "from a single graveyard"),
    ] {
        let c = compile::compile(db.get(name).unwrap());
        let a = c.abilities.iter().find(|a| a.text.contains(words)).unwrap_or_else(|| panic!("{name}"));
        let view = compile::reflexive_view(a);
        let gap = compile::announce_slots_or_gap(view.unwrap_or(a)).err();
        assert!(gap.is_none(), "{name}: {gap:?}");
    }
    let c = compile::compile(db.get("Bilbo, Luckwearer").unwrap());
    let plot = c.back.as_ref().unwrap().abilities.iter().find(|a| a.text.contains("exchange control")).unwrap();
    assert_eq!(compile::announce_slots(plot).unwrap().len(), 1);
}

/// Shuri's two artifacts are chosen as she is activated: the second gone, the first stays
/// what it was and copies nothing else.
#[test]
fn shuri_names_both_artifacts_at_once() {
    let db = db();
    let d = modal_deck(&db, &["Shuri, Wakandan Inventor", "Basilisk Collar", "Mind Stone"]);
    for gone in [false, true] {
        let mut g = modal_game(&d);
        let shuri = put(&mut g, 0, 0);
        let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2), put(&mut g, 0, 5)];
        let mut pair = [0; 2];
        let log = announce_then(&mut g, 0, "becomes a copy", Some(shuri), PLAIN, |g, a| {
            pair = [a.slots[0][0], a.slots[0][1]];
            assert!(a.slots.len() == 1 && a.slots[0].len() == 2 && pair.iter().all(|p| ids.contains(p)) && pair[0] != pair[1]);
            if gone {
                let i = g.idx(pair[1]).unwrap();
                g.destroy(i);
            }
        });
        let changed: Vec<u32> = ids.into_iter().filter(|&id| g.idx(id).is_some_and(|i| g.perms[i].copy_back.is_some())).collect();
        assert_eq!(changed, if gone { vec![] } else { vec![pair[0]] }, "{log:#?}");
    }
}

/// The Eagles Are Coming!, kicked: every creature chosen as it is cast; one that died since
/// makes no Bird, and an unkicked one has a single target.
#[test]
fn the_eagles_choose_their_creatures_as_cast() {
    let db = db();
    let d = modal_deck(&db, &["The Eagles Are Coming!"]);
    for kicked in [false, true] {
        let mut g = modal_game(&d);
        let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2)];
        g.ext.resolving_kicked = kicked;
        let mut left = 0;
        let log = announce_then(&mut g, 0, "each chosen creature", None, (None, kicked), |g, a| {
            assert!(a.slots[0].iter().all(|id| ids.contains(id)));
            left = a.slots[0].len();
            assert!(if kicked { left >= 1 } else { left == 1 }, "{:?}", a.slots);
            if left > 1 {
                let i = g.idx(a.slots[0][0]).unwrap();
                g.destroy(i);
                left -= 1;
            }
        });
        assert_eq!(g.players[0].hand.len(), left, "{log:#?}");
    }
}

/// Hidetsugu's Second Rite: the player is chosen whatever their life, and their life is
/// checked as it resolves.
#[test]
fn second_rite_checks_the_life_as_it_resolves() {
    let db = db();
    let d = modal_deck(&db, &["Hidetsugu's Second Rite"]);
    for (before, after, dies) in [(10, 10, true), (10, 11, false), (12, 10, true)] {
        let mut g = modal_game(&d);
        g.players[1].life = before;
        let log = announce_then(&mut g, 0, "exactly 10", None, PLAIN, |g, a| {
            assert_eq!(a.slots, [vec![state::player_subject(1)]]);
            g.players[1].life = after;
        });
        assert_eq!(g.players[1].life, if dies { 0 } else { after }, "{log:#?}");
    }
}

/// Cruel Calculations draws for the player named, not for whoever milled the most since.
#[test]
fn cruel_calculations_counts_the_named_players_cards() {
    let db = db();
    let d = modal_deck(&db, &["Cruel Calculations"]);
    let mut g = game(&[&d, &d, &d]);
    g.log = Some(Vec::new());
    g.players[0].library = vec![1; 9].into();
    g.players[1].px.milled_turn = 3;
    let log = announce_then(&mut g, 0, "draw x", None, PLAIN, |g, a| {
        assert_eq!(a.slots, [vec![state::player_subject(1)]]);
        g.players[2].px.milled_turn = 7;
    });
    assert_eq!(g.players[0].hand.len(), 3, "{log:#?}");
}

/// Sting: the opponent and the creature are chosen as it enters; a creature gone leaves the
/// counters for that player's creatures, and Sting unattached.
#[test]
fn sting_keeps_its_player_when_its_creature_is_gone() {
    let db = db();
    let d = modal_deck(&db, &["Sting, Bilbo's Sword"]);
    let mut g = game(&[&d, &d, &d]);
    let sting = put(&mut g, 0, 0);
    let i = g.idx(sting).unwrap();
    g.perms[i].hone = 0;
    let mine = put(&mut g, 0, 1);
    let other = put(&mut g, 0, 2);
    for _ in 0..2 {
        put(&mut g, 1, 2);
    }
    g.log = Some(Vec::new());
    let log = announce_then(&mut g, 0, "hone counter on ~ for each", Some(sting), PLAIN, |g, a| {
        assert_eq!(a.slots, [vec![state::player_subject(1)], vec![mine]]);
        let i = g.idx(mine).unwrap();
        g.destroy(i);
        // (More creatures than the player named has.)
        for _ in 0..4 {
            put(g, 2, 2);
        }
    });
    let s = perm(&g, sting);
    assert_eq!((s.hone, s.attached), (2, None), "{log:#?}");
    assert!(g.idx(other).is_some());
}

/// Flourishing Grapple with its victim gone hurts nothing else.
#[test]
fn flourishing_grapple_hits_only_its_target() {
    let d = {
        let db = db();
        let mut cards = vec![db.get("Flourishing Grapple").unwrap().clone()];
        cards.push(card("Goblin", "{R}", "Creature \u{2014} Goblin", "Haste", Some(("2", "4"))));
        cards.push(bear("Cub", "Creature \u{2014} Bear"));
        prep(&cards)
    };
    for gone in [false, true] {
        let mut g = modal_game_of(&d);
        let mine = put(&mut g, 0, 2);
        let goblins = [put(&mut g, 1, 1), put(&mut g, 1, 1)];
        let log = announce_then(&mut g, 0, "loses all abilities", None, PLAIN, |g, a| {
            assert!(a.slots.len() == 2 && goblins.contains(&a.slots[0][0]) && a.slots[1] == [mine]);
            if gone {
                let i = g.idx(a.slots[0][0]).unwrap();
                g.destroy(i);
            }
        });
        let hurt: i32 = goblins.iter().filter_map(|&id| g.idx(id)).map(|i| g.perms[i].damage as i32).sum();
        assert_eq!(hurt, if gone { 0 } else { 2 }, "{log:#?}");
    }
}

fn modal_game_of(d: &Prepared) -> Game<'_> {
    let mut g = game(&[d, d]);
    g.active = 0;
    g.log = Some(Vec::new());
    g
}

/// Restorative Technique's player and creature are two targets: the creature gone, the
/// player still gains 2 life and gets the land.
#[test]
fn restorative_technique_has_a_player_and_a_creature() {
    let db = db();
    let d = modal_deck(&db, &["Restorative Technique"]);
    let mut g = modal_game_of(&d);
    let cub = put(&mut g, 0, 2);
    g.players[0].library = vec![2, 9, 2].into();
    let life = g.players[0].life;
    let log = announce_then(&mut g, 0, "searches their library", None, PLAIN, |g, a| {
        assert_eq!(a.slots, [vec![state::player_subject(0)], vec![cub]]);
        let i = g.idx(cub).unwrap();
        g.destroy(i);
    });
    assert_eq!(g.players[0].life, life + 2, "{log:#?}");
    let land = g.perms.iter().find(|x| x.card == Some((0, 9))).expect("the Forest");
    assert!(land.tapped && land.ctrl == 0);
    assert_eq!(g.players[0].library.len(), 2);
}

/// Cloak and Dagger: the creature named is the only one they may exile.
#[test]
fn cloak_and_dagger_name_the_creature_as_they_enter() {
    let db = db();
    let d = modal_deck(&db, &["Cloak and Dagger, Entwined"]);
    for gone in [false, true] {
        let mut g = modal_game_of(&d);
        let cd = put(&mut g, 0, 0);
        let ids = [put(&mut g, 1, 1), put(&mut g, 1, 2)];
        g.log = Some(Vec::new());
        let log = announce_then(&mut g, 0, "choose target opponent", Some(cd), PLAIN, |g, a| {
            assert_eq!(a.slots, [vec![state::player_subject(1), ids[0]]]);
            if gone {
                let i = g.idx(ids[0]).unwrap();
                g.destroy(i);
            }
        });
        assert!(g.idx(ids[0]).is_none() && g.idx(ids[1]).is_some(), "{log:#?}");
        assert_eq!(perm(&g, cd).holding.len(), !gone as usize, "{log:#?}");
    }
}

/// Heroic Feast: up to as many creatures as life gained, chosen as it triggers.
#[test]
fn heroic_feast_names_its_creatures_as_it_triggers() {
    let db = db();
    let d = modal_deck(&db, &["Heroic Feast"]);
    let mut g = modal_game_of(&d);
    let feast = put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2), put(&mut g, 0, 2)];
    let mut named = Vec::new();
    let log = announce_then(&mut g, 0, "up to that many", Some(feast), (Some(2), false), |g, a| {
        assert_eq!(a.slots[0].len(), 2);
        named.clone_from(&a.slots[0]);
        let i = g.idx(named[0]).unwrap();
        g.destroy(i);
    });
    let grown: Vec<u32> = ids.into_iter().filter(|&id| g.idx(id).is_some_and(|i| g.perms[i].counters == 1)).collect();
    assert_eq!(grown, [named[1]], "{log:#?}");
}

/// Divine Resilience, kicked: the creatures there as it is cast, not one that comes later.
#[test]
fn divine_resilience_protects_the_creatures_named() {
    let db = db();
    let d = modal_deck(&db, &["Divine Resilience"]);
    let mut g = modal_game_of(&d);
    let ids = [put(&mut g, 0, 1), put(&mut g, 0, 2)];
    let mut late = 0;
    let log = announce_then(&mut g, 0, "any number of target", None, (None, true), |g, a| {
        assert_eq!(a.slots[0].len(), 2);
        late = put(g, 0, 2);
    });
    g.recalc();
    assert!(ids.iter().all(|&id| perm(&g, id).has(INDESTRUCTIBLE)), "{log:#?}");
    assert!(!perm(&g, late).has(INDESTRUCTIBLE), "{log:#?}");
    g.cleanup(0);
    g.recalc();
    assert!(!perm(&g, ids[0]).has(INDESTRUCTIBLE), "until end of turn");
}

/// The Super Hero Civil War I: both creatures are named as the chapter triggers.
#[test]
fn civil_war_takes_only_the_creatures_named() {
    let db = db();
    let d = modal_deck(&db, &["The Super Hero Civil War"]);
    let mut g = modal_game_of(&d);
    let saga = put(&mut g, 0, 0);
    let cubs = [put(&mut g, 1, 2), put(&mut g, 1, 2), put(&mut g, 1, 2)];
    let mut named = Vec::new();
    let log = announce_then(&mut g, 0, "total mana value", Some(saga), PLAIN, |g, a| {
        named.clone_from(&a.slots[0]);
        let i = g.idx(named[0]).unwrap();
        g.destroy(i);
    });
    assert_eq!(named.len(), 2);
    let taken: Vec<u32> = cubs.into_iter().filter(|&id| g.idx(id).is_some_and(|i| g.perms[i].ctrl == 0)).collect();
    assert_eq!(taken, [named[1]], "{log:#?}");
}

/// Eagle's Rescue: its creature is named as it is activated; grown past power 1, it is no
/// longer legal and the Aura stays in the graveyard.
#[test]
fn eagles_rescue_returns_to_the_creature_named() {
    let db = db();
    let mut cards = vec![db.get("Eagle's Rescue").unwrap().clone()];
    cards.push(card("Squire", "{W}", "Creature \u{2014} Human", "", Some(("1", "2"))));
    let d = prep(&cards);
    for grown in [false, true] {
        let mut g = modal_game_of(&d);
        let ids = [put(&mut g, 0, 1), put(&mut g, 0, 1)];
        g.players[0].graveyard = vec![0];
        let mut named = 0;
        let k = d.cards[0].abilities.iter().position(|a| a.text.contains("attached to target")).unwrap();
        let a = &g.players[0].cards[0].abilities[k];
        let ctx = resolve::Ctx {
            ctrl: 0,
            src: None,
            snap: None,
            card: Some(&d.cards[0]),
            card_ref: Some((0, 0)),
            subject: None,
            text: &a.text,
            until_eot: false,
            overload: false,
            card_restr: a.card_restr,
            x: None,
            paid: None,
            teamwork: false,
            about: None,
        };
        let slots = compile::announce_slots(a).unwrap();
        let ann = g.announce_targets_of(&ctx, a, &slots, ((0, 0), false));
        assert_eq!(ann.slots[0].len(), 1);
        named += ann.slots[0][0];
        assert!(ids.contains(&named));
        if grown {
            let i = g.idx(named).unwrap();
            g.perms[i].counters = 1;
            g.recalc();
        }
        g.ext.ability_stored = Some(ann);
        g.resolve_pending(Pending {
            ctrl: 0,
            source: None,
            card: (0, 0),
            back: false,
            ability: k as u16,
            snapshot: None,
            subject: None,
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: false,
            that_player: None,
            reflexive: false,
        });
        g.sba();
        let log = logged(&mut g);
        let aura = g.perms.iter().find(|x| x.card == Some((0, 0)));
        assert_eq!(aura.map(|x| x.attached), (!grown).then_some(Some(named)), "{log:#?}");
        assert_eq!(g.players[0].graveyard.len(), grown as usize);
    }
}

/// Abyssal Harvester: a creature card put into any graveyard this turn - not an older one -
/// named as it is activated.
#[test]
fn abyssal_harvester_needs_a_card_put_there_this_turn() {
    let db = db();
    let d = modal_deck(&db, &["Abyssal Harvester"]);
    let mut g = modal_game_of(&d);
    let src = put(&mut g, 0, 0);
    let i = g.idx(src).unwrap();
    g.perms[i].sick = false;
    let k = ability_of(&g, src, |a| a.text.contains("put there this turn"));
    // (An Ox that has been there since before the turn; another creature died this turn.)
    g.players[1].graveyard = vec![1];
    g.players[1].px.gy_start = vec![1];
    g.died_this_turn = 1;
    assert!(g.fresh_creature_card().is_none());
    assert!(!g.activate(0, src, k), "no legal target");
    // A milled Cub counts: "put there", from anywhere.
    g.players[1].graveyard.push(2);
    assert_eq!(g.fresh_creature_card(), Some((1, 1)));
    let log = announce_then(&mut g, 0, "put there this turn", Some(src), PLAIN, |_, a| {
        assert_eq!(state::subject_card(a.slots[0][0]).map(|c| (c.0, c.1)), Some((1, 2)));
    });
    assert_eq!((g.players[1].graveyard.clone(), g.players[1].exile.clone()), (vec![1], vec![2]), "{log:#?}");
    assert!(g.perms.iter().any(|x| x.is_token() && x.ctrl == 0 && x.subtypes.iter().any(|s| s == "nightmare")), "{log:#?}");
}

/// Fiery Annihilation: the Equipment on the creature is a target of its own, chosen as the
/// spell is cast; moved to another creature since, it stays.
#[test]
fn fiery_annihilation_names_the_equipment() {
    let db = db();
    let d = modal_deck(&db, &["Fiery Annihilation", "Basilisk Collar"]);
    for moved in [false, true] {
        let mut g = modal_game_of(&d);
        let (ox, cub) = (put(&mut g, 1, 2), put(&mut g, 1, 3));
        let collar = put(&mut g, 1, 1);
        g.attach_to(g.idx(collar).unwrap(), ox);
        g.recalc();
        g.log = Some(Vec::new());
        let log = announce_then(&mut g, 0, "target equipment", None, PLAIN, |g, a| {
            assert_eq!(a.slots, [vec![ox], vec![collar]]);
            if moved {
                g.attach_to(g.idx(collar).unwrap(), cub);
            }
        });
        assert_eq!(g.idx(collar).is_some(), moved, "{log:#?}");
        assert!(g.idx(ox).is_none(), "{log:#?}");
    }
}

/// Soul-Shackled Zombie: both cards are named as it enters; the creature card gone since,
/// the other is exiled and nobody is drained.
#[test]
fn soul_shackled_zombie_names_both_cards() {
    let db = db();
    let d = modal_deck(&db, &["Soul-Shackled Zombie"]);
    let mut g = modal_game_of(&d);
    let z = put(&mut g, 0, 0);
    g.players[1].graveyard = vec![3, 2, 3];
    let life = g.players[1].life;
    let log = announce_then(&mut g, 0, "single graveyard", Some(z), PLAIN, |g, a| {
        assert_eq!(a.slots[0].len(), 2, "two different cards");
        assert_ne!(a.slots[0][0], a.slots[0][1]);
        g.players[1].graveyard.retain(|&c| c != 2);
    });
    assert_eq!(g.players[1].exile.len(), 1, "{log:#?}");
    assert_eq!(g.players[1].life, life, "{log:#?}");
}

/// A mode whose only target isn't there can't be chosen (CR 700.2a): a token, a card in the
/// graveyard; and it can once there is one.
#[test]
fn modes_without_a_token_or_a_graveyard_card_have_no_target() {
    let db = db();
    let d = modal_deck(&db, &["The Ruinous Wrecking Crew", "Decoy Ploy", "Deadly Plot"]);
    let legal = |g: &Game, card: u16, words: &str| {
        let c = &g.players[0].cards[card as usize];
        let a = c.abilities.iter().find(|a| a.modal).unwrap();
        let groups = a.mode_groups();
        let m = (0..groups.len()).find(|&m| a.mode_text(m).0.contains(words)).unwrap_or_else(|| panic!("{}: {words}", c.name));
        g.effects_targets_exist(0, Some(c), None, a, a.mode_text(m).0, &a.effects[groups[m].clone()])
    };
    let mut g = modal_game_of(&d);
    put(&mut g, 1, 3);
    assert!(!legal(&g, 0, "target token"));
    token(&mut g, 1, 2);
    assert!(legal(&g, 0, "target token"));
    for (card, words) in [(1, "from your graveyard"), (2, "from your graveyard")] {
        g.players[0].graveyard.clear();
        assert!(!legal(&g, card, words), "an empty graveyard");
        // (A Relic is no creature card.)
        g.players[0].graveyard = vec![5];
        assert!(!legal(&g, card, words), "no creature card");
    }
}

/// The Vision with all three modes used this turn: its trigger is removed from the stack (CR
/// 603.3c), and the modes chosen are remembered as they are chosen.
#[test]
fn the_vision_with_every_mode_used_leaves_the_stack() {
    let db = db();
    let d = deck(&db, &["The Vision"]);
    let mut g = modal_game_of(&d);
    let v = put(&mut g, 0, 0);
    let k = ability_of(&g, v, |a| a.text.contains("hasn't been chosen"));
    for n in 1..=3 {
        fire(&mut g, v, k);
        assert_eq!(perm(&g, v).modes_this_turn.count_ones(), n);
    }
    g.log = Some(Vec::new());
    fire(&mut g, v, k);
    let log = logged(&mut g);
    at(&log, "no mode left to choose");
    assert!(!log.iter().any(|l| l.contains(" chooses: ")), "{log:#?}");
}

/// Gnashing of Teeth shrinks the creatures of the player named, of three players.
#[test]
fn gnashing_shrinks_only_the_named_players_creatures() {
    let db = db();
    let d = modal_deck(&db, &["Gnashing of Teeth"]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let ids = [put(&mut g, 0, 2), put(&mut g, 1, 2), put(&mut g, 2, 2)];
    put(&mut g, 1, 1);
    g.log = Some(Vec::new());
    let mut named = 0;
    let log = play_mode(&mut g, &d, 0, 1, None, |g, a| {
        named = state::subject_player(a.slots[0][0]).unwrap();
        // (The other opponent has the bigger board by the time it resolves.)
        for _ in 0..3 {
            put(g, 3 - named, 1);
        }
    });
    assert!(named == 1 || named == 2);
    let left: [i16; 3] = std::array::from_fn(|p| if p == named { 1 } else { 2 });
    assert_eq!(ids.map(|x| perm(&g, x).t), left, "{log:#?}");
}

/// Atlantis Attacks' bounce has two targets: one gone, the other still returns; both gone,
/// it doesn't resolve.
#[test]
fn a_mode_with_two_targets_needs_one_of_them() {
    let db = db();
    let d = modal_deck(&db, &["Atlantis Attacks"]);
    for lost in [1, 2] {
        let mut g = modal_game(&d);
        let ids = [put(&mut g, 1, 1), put(&mut g, 1, 3)];
        let log = play_mode(&mut g, &d, 0, 1, None, |g, a| {
            assert_eq!(a.slots[0].len(), 2);
            for id in &a.slots[0][..lost] {
                let i = g.idx(*id).unwrap();
                g.destroy(i);
            }
        });
        assert!(ids.iter().all(|&x| g.idx(x).is_none()), "{log:#?}");
        assert_eq!(g.players[1].hand.len(), 2 - lost, "{log:#?}");
        assert_eq!(log.iter().any(|l| l.contains("none of its targets is legal any more")), lost == 2, "{log:#?}");
    }
}

/// "Target creature you control fights up to one other target creature" (The Super Hero
/// Civil War III): only the first is needed.
#[test]
fn a_fight_with_up_to_one_other_creature_needs_only_ours() {
    let db = db();
    let d = modal_deck(&db, &["The Super Hero Civil War"]);
    let mut g = modal_game_of(&d);
    let c = &g.players[0].cards[0];
    let a = c.abilities.iter().find(|a| a.text.contains("fights up to one")).unwrap();
    let ok = |g: &Game| g.effects_targets_exist(0, Some(c), None, a, &a.text, &a.effects);
    put(&mut g, 1, 2);
    assert!(!ok(&g), "no creature of ours");
    let mut g = modal_game_of(&d);
    put(&mut g, 0, 2);
    assert!(ok(&g), "nobody to fight, but that target is optional");
}

/// With one opponent's creature to return, Run Away Together is worth that creature less our
/// own cheapest, which has to go too.
#[test]
fn run_away_together_costs_us_a_creature_too() {
    let db = db();
    let d = modal_deck(&db, &["Run Away Together"]);
    let worth = |ours: &[u16]| {
        let mut g = modal_game_of(&d);
        put(&mut g, 1, 1);
        for &c in ours {
            put(&mut g, 0, c);
        }
        ai::spell_value(&g, 0, 0, false, false)
    };
    let (cub, ox, both) = (worth(&[2]), worth(&[1]), worth(&[1, 2]));
    assert!(cub > ox, "{cub} {ox}");
    assert!((cub - both).abs() < 0.01, "the cheaper goes: {cub} {both}");
}

/// Too Evil to Stay Dead with only a big creature card in the graveyard has a target only
/// when creatures can be tapped for its teamwork.
#[test]
fn too_evil_to_stay_dead_reaches_a_big_creature_only_with_teamwork() {
    let db = db();
    let mut cards = vec![db.get("Too Evil to Stay Dead").unwrap().clone()];
    cards.push(card("Dragon", "{5}{R}{R}", "Creature \u{2014} Dragon", "Flying", Some(("8", "8"))));
    cards.push(card("Knight", "{3}{W}", "Creature \u{2014} Knight", "", Some(("4", "4"))));
    let d = prep(&cards);
    let mut g = modal_game_of(&d);
    let c = &g.players[0].cards[0];
    let ok = |g: &Game| g.ability_targets_exist(0, Some(c), None, &c.abilities[0]);
    g.players[0].graveyard = vec![1];
    assert!(!ok(&g), "mana value 7, no teamwork");
    put(&mut g, 0, 2);
    assert!(ok(&g), "the Knight's teamwork");
    g.players[0].graveyard.clear();
    assert!(!ok(&g), "an empty graveyard");
}

/// A second face cast as a spell (an Adventure, a prepare spell) announces like any other:
/// every one in the database that targets, except those that answer a spell.
#[test]
fn back_face_spells_announce() {
    let db = db();
    let (mut n, mut late) = (0, Vec::new());
    for c in &db.cards {
        let sc = compile::compile(c);
        let Some(b) = &sc.back else { continue };
        if b.types & (T_INSTANT | T_SORCERY) == 0
            || !b.abilities.iter().any(|a| matches!(a.trig, Trig::Spell) && compile::targets_on_its_own(a))
        {
            continue;
        }
        n += 1;
        if compile::announced_face_as(&sc, true, Default::default()).is_none() {
            late.push(format!("{}: {}", c.name, b.name));
        }
    }
    assert!(n >= 14, "{n}");
    assert!(late.is_empty(), "{late:#?}");
}

/// Burglar's Plot, cast from the hand as Bilbo's Adventure: both permanents are targets
/// before it resolves, and one that gains hexproof in between keeps the exchange from
/// happening (CR 608.2b).
#[test]
fn burglars_plot_targets_as_it_is_cast() {
    let db = db();
    for shy in [false, true] {
        let theirs = card(
            "Shade",
            "{4}{G}",
            "Creature \u{2014} Spirit",
            if shy { "Whenever this creature becomes the target of a spell or ability, it gains hexproof until end of turn." } else { "" },
            Some(("6", "6")),
        );
        let mut cards = vec![db.get("Bilbo, Luckwearer").unwrap().clone(), theirs, bear("Cub", "Creature \u{2014} Bear")];
        cards.extend([('W', "Plains"), ('U', "Island"), ('B', "Swamp"), ('R', "Mountain"), ('G', "Forest")].map(|(c, n)| Card::basic_land(n, c)));
        let d = prep(&cards);
        let mut g = modal_game(&d);
        let mine = put(&mut g, 0, 2);
        let shade = put(&mut g, 1, 1);
        g.players[0].hand = vec![0];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts { back: true, ..Default::default() }));
        let log = logged(&mut g);
        assert!(at(&log, "targets Shade") < at(&log, "P0 resolves "), "{log:#?}");
        let after = (perm(&g, mine).ctrl, perm(&g, shade).ctrl);
        assert_eq!(after, if shy { (0, 1) } else { (1, 0) }, "{log:#?}");
    }
}

/// Shuri needs two artifacts, Burglar's Plot two nonland permanents that share a type.
#[test]
fn two_targets_need_two_permanents() {
    let db = db();
    let d = modal_deck(&db, &["Shuri, Wakandan Inventor", "Bilbo, Luckwearer"]);
    let (cub, relic, shrine, forest) = (3, 4, 5, 10);
    let ok = |g: &Game, card: usize, back: bool| {
        let c = &g.players[0].cards[card];
        let abilities = if back { &c.back.as_ref().unwrap().abilities } else { &c.abilities };
        let a = abilities.iter().find(|a| compile::copies_a_second_target(&a.text) || compile::exchanges_two_targets(&a.text)).unwrap();
        g.ability_targets_exist(0, Some(c), None, a)
    };
    let mut g = modal_game_of(&d);
    put(&mut g, 0, relic);
    put(&mut g, 1, relic);
    assert!(!ok(&g, 0, false), "one artifact of ours");
    put(&mut g, 0, relic);
    assert!(ok(&g, 0, false));
    let mut g = modal_game_of(&d);
    put(&mut g, 0, cub);
    put(&mut g, 0, forest);
    put(&mut g, 1, forest);
    put(&mut g, 1, shrine);
    assert!(!ok(&g, 1, true), "a creature and an enchantment; lands don't count");
    put(&mut g, 1, cub);
    assert!(ok(&g, 1, true));
}

/// Shuri's artifacts must both still be ours as she resolves (CR 608.2b).
#[test]
fn shuri_copies_nothing_once_a_target_changes_hands() {
    let db = db();
    let d = modal_deck(&db, &["Shuri, Wakandan Inventor", "Basilisk Collar"]);
    let mut g = modal_game_of(&d);
    let shuri = put(&mut g, 0, 0);
    let ids = [put(&mut g, 0, 1), put(&mut g, 0, 4)];
    let log = announce_then(&mut g, 0, "becomes a copy", Some(shuri), PLAIN, |g, a| {
        let i = g.idx(a.slots[0][1]).unwrap();
        g.gain_control(i, 1, state::ControlEnds::Never);
    });
    assert!(ids.iter().all(|&id| perm(&g, id).copy_back.is_none()), "{log:#?}");
}

/// Second Rite looks at the life of the player it targets, not at another's.
#[test]
fn second_rite_ignores_another_player_at_ten() {
    let db = db();
    let d = modal_deck(&db, &["Hidetsugu's Second Rite"]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    (g.players[1].life, g.players[2].life) = (12, 10);
    g.log = Some(Vec::new());
    let log = announce_then(&mut g, 0, "exactly 10", None, PLAIN, |_, a| {
        a.slots[0] = vec![state::player_subject(1)];
    });
    assert_eq!((g.players[1].life, g.players[2].life), (12, 10), "{log:#?}");
}

/// Restorative Technique aimed at an opponent: their life, their library, their land.
#[test]
fn restorative_technique_searches_the_targets_library() {
    let db = db();
    let d = modal_deck(&db, &["Restorative Technique"]);
    let mut g = modal_game_of(&d);
    for p in [0, 1] {
        g.players[p].library = vec![2, 9, 2].into();
    }
    let life = [g.players[0].life, g.players[1].life];
    let log = announce_then(&mut g, 0, "searches their library", None, PLAIN, |_, a| {
        a.slots[0] = vec![state::player_subject(1)];
    });
    assert_eq!([g.players[0].life, g.players[1].life], [life[0], life[1] + 2], "{log:#?}");
    assert_eq!([g.players[0].library.len(), g.players[1].library.len()], [3, 2], "{log:#?}");
    assert!(g.perms.iter().any(|x| x.card == Some((1, 9)) && x.ctrl == 1 && x.tapped), "{log:#?}");
}

/// The Eagles return only creatures we own, not one we took.
#[test]
fn the_eagles_leave_a_stolen_creature() {
    let db = db();
    let d = modal_deck(&db, &["The Eagles Are Coming!"]);
    let mut g = modal_game_of(&d);
    let stolen = put(&mut g, 1, 1);
    g.gain_control(g.idx(stolen).unwrap(), 0, state::ControlEnds::Never);
    let ours = put(&mut g, 0, 2);
    let log = announce_then(&mut g, 0, "each chosen creature", None, PLAIN, |_, a| {
        assert_eq!(a.slots, [vec![ours]], "only ours can be chosen");
        a.slots[0] = vec![stolen];
    });
    assert!(g.idx(stolen).is_some() && g.players[1].hand.is_empty(), "{log:#?}");
}

/// The Super Hero Civil War I never names more than 6 total mana value.
#[test]
fn civil_war_keeps_to_a_total_of_six() {
    let db = db();
    let mut cards = vec![db.get("The Super Hero Civil War").unwrap().clone()];
    cards.push(card("Four", "{3}{G}", "Creature \u{2014} Elk", "", Some(("4", "4"))));
    cards.push(card("Three", "{2}{G}", "Creature \u{2014} Elk", "", Some(("3", "3"))));
    let d = prep(&cards);
    for (theirs, most) in [(vec![1, 1], 1), (vec![1, 2], 1), (vec![2, 2, 2], 2)] {
        let mut g = modal_game_of(&d);
        let saga = put(&mut g, 0, 0);
        for &c in &theirs {
            put(&mut g, 1, c);
        }
        announce_then(&mut g, 0, "total mana value", Some(saga), PLAIN, |g, a| {
            let total: u32 = a.slots[0].iter().map(|&id| perm(g, id).mv as u32).sum();
            assert!(a.slots[0].len() == most && total <= 6, "{theirs:?}: {total}");
        });
    }
}

/// Cloak and Dagger with only the player no longer a legal target: no hand is seen, the
/// creature still goes (CR 608.2b).
#[test]
fn cloak_and_dagger_still_take_the_creature_of_a_hexproof_player() {
    let db = db();
    let d = modal_deck(&db, &["Cloak and Dagger, Entwined", "Captain America, Super-Soldier"]);
    let mut g = modal_game_of(&d);
    let cd = put(&mut g, 0, 0);
    let ox = put(&mut g, 1, 2);
    g.players[1].hand = vec![2];
    let log = announce_then(&mut g, 0, "choose target opponent", Some(cd), PLAIN, |g, a| {
        assert_eq!(a.slots, [vec![state::player_subject(1), ox]]);
        put(g, 1, 1);
        assert!(g.player_hexproof(1));
    });
    assert!(g.idx(ox).is_none() && g.players[1].hand == [2], "{log:#?}");
    assert_eq!(perm(&g, cd).holding.len(), 1);
}

/// Theoretical Necromancer returns another card: alone in the graveyard it has no target.
#[test]
fn theoretical_necromancer_needs_another_creature_card() {
    let db = db();
    let d = modal_deck(&db, &["Theoretical Necromancer"]);
    let mut g = modal_game(&d);
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("another target creature card")).unwrap();
    g.players[0].graveyard = vec![0];
    assert!(g.graveyard_activation_cost(0, 0, k).is_none(), "only itself");
    g.players[0].graveyard = vec![0, 2];
    assert!(g.graveyard_activation_cost(0, 0, k).is_some());
}

/// A creature whose enters modes have no target yet is still worth casting.
#[test]
fn a_body_is_worth_casting_without_a_target_for_its_modes() {
    let db = db();
    let d = modal_deck(&db, &["Fateshaper Aspirant", "Giant-Sized Flying Ant"]);
    for c in [0, 1] {
        let g = modal_game_of(&d);
        let v = ai::spell_value(&g, 0, c, false, false);
        assert!(v > 0.0, "{}: {v}", d.cards[c as usize].name);
    }
}

/// A 6/6 that gains hexproof as soon as it is targeted: only what targets it before it
/// resolves can fail on it.
fn shade() -> Card {
    card(
        "Shade",
        "{4}{G}",
        "Creature \u{2014} Spirit",
        "Whenever this creature becomes the target of a spell or ability, it gains hexproof until end of turn.",
        Some(("6", "6")),
    )
}

fn blade() -> Card {
    card("Blade", "{1}", "Artifact \u{2014} Equipment", "Equipped creature gets +1/+1.\nEquip {2}", None)
}

/// `names`, then Shade, Blade, Ox (5/5), Cub (2/2) and a basic of each kind (WUBRG).
fn late_deck(db: &CardDb, names: &[&str]) -> Prepared {
    let mut v: Vec<Card> = names.iter().map(|n| db.get(n).unwrap().clone()).collect();
    v.extend([
        shade(),
        blade(),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        bear("Cub", "Creature \u{2014} Bear"),
    ]);
    v.extend([('W', "Plains"), ('U', "Island"), ('B', "Swamp"), ('R', "Mountain"), ('G', "Forest")].map(|(c, n)| Card::basic_land(n, c)));
    prep(&v)
}

/// An Adventure goes to exile, its creature castable later, only if it resolved (CR 715.3d);
/// with its only target illegal it goes to the graveyard (CR 608.2b).
#[test]
fn an_adventure_that_fizzles_goes_to_the_graveyard() {
    let db = db();
    for (name, target, resolves) in [
        ("Smaug, the Great Calamity", 1, false),
        ("Smaug, the Great Calamity", 4, true),
        ("Velvetwing Butterflies", 1, false),
        ("Velvetwing Butterflies", 4, true),
    ] {
        let d = late_deck(&db, &[name]);
        let mut g = modal_game(&d);
        put(&mut g, 1, target);
        g.players[0].hand = vec![0];
        assert!(g.cast(0, Src::Hand(0), CastOpts { back: true, ..Default::default() }));
        let pl = &g.players[0];
        let want: (&[u16], &[u16]) = if resolves { (&[0], &[]) } else { (&[], &[0]) };
        assert_eq!((&pl.adventure[..], &pl.graveyard[..]), want, "{name}: {:#?}", g.log);
    }
}

/// The cards that chose their targets last of all: every one announces now, the reflexive
/// part (CR 603.12) by itself.
#[test]
fn the_last_late_cards_announce() {
    let db = db();
    for (name, words, reflexive) in [
        ("Uldaros Theorix", "of each card type", false),
        ("Super-Soldier Serum", "attach any number", false),
        ("Thorin, Mountain-king", "attach any number", false),
        ("Thorin, Mountain-king", "attach any number", true),
        ("Taskmaster, Mercenary Mimic", "becomes a copy", false),
        ("Biogenic Upgrade", "distribute", false),
        ("Bolg of the North", "sacrifice another", true),
        ("Seasoned Cryomancer", "discard two cards", true),
    ] {
        let c = compile::compile(db.get(name).unwrap());
        let a = c.abilities.iter().find(|a| a.text.contains(words)).unwrap();
        let view = compile::reflexive_view(a);
        assert_eq!(view.is_some(), reflexive || name.starts_with("Thorin"), "{name}");
        let ab = if reflexive { view.as_ref().unwrap() } else { a };
        assert_eq!(compile::announce_slots(ab).map(|s| s.len()), Some(1), "{name}: {}", ab.text);
    }
}

/// Bolg: the damage is a reflexive trigger's (CR 603.12), equal to the power of the creature
/// sacrificed, and its target is chosen as it goes on the stack.
#[test]
fn bolg_hits_with_the_sacrificed_power() {
    let db = db();
    let d = late_deck(&db, &["Bolg of the North"]);
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("sacrifice another")).unwrap();
    let hits = |target: u16| {
        let mut g = modal_game_of(&d);
        let bolg = put(&mut g, 0, 0);
        let foe = put(&mut g, 1, target);
        g.log = Some(Vec::new());
        g.pending.push(Pending { source: Some(bolg), x: Some(5), reflexive: true, ..plain_pending(k) });
        g.run_pending();
        g.sba();
        let army = g.perms.iter().find(|x| x.tok == state::Tok::Army).map(|x| x.p);
        (g.idx(foe).is_some(), army, logged(&mut g))
    };
    let (alive, army, log) = hits(4);
    assert!(!alive && army == Some(3), "5 damage to a 2/2, amass 3: {army:?} {log:#?}");
    let (alive, army, log) = hits(1);
    assert!(alive && army.is_none(), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("none of its targets is legal")), "{log:#?}");
}

/// A trigger of player 0's card 0, ability `k`.
fn plain_pending(k: usize) -> Pending {
    Pending {
        ctrl: 0,
        source: None,
        card: (0, 0),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    }
}

/// Seasoned Cryomancer: the taps are a reflexive trigger's, as many targets as nonland cards
/// were discarded, chosen as it goes on the stack.
#[test]
fn seasoned_cryomancer_targets_as_it_triggers() {
    let db = db();
    let d = late_deck(&db, &["Seasoned Cryomancer"]);
    for (library, targets) in [(vec![4; 9], 2), (vec![4, 4, 4, 4, 9, 4], 1), (vec![9; 9], 0)] {
        let mut g = modal_game_of(&d);
        let foes = [put(&mut g, 1, 1), put(&mut g, 1, 3), put(&mut g, 1, 4)];
        g.players[0].library = library.into();
        g.players[0].hand = vec![];
        g.log = Some(Vec::new());
        put(&mut g, 0, 0);
        let log = logged(&mut g);
        // (The Shade, the best of them, gets away.)
        let stunned: Vec<bool> = foes.iter().map(|&f| perm(&g, f).stun == 1 && perm(&g, f).tapped).collect();
        assert_eq!(stunned, [false, targets == 2, false], "{targets}: {log:#?}");
        assert_eq!(log.iter().any(|l| l.contains("a reflexive trigger")), targets > 0, "{log:#?}");
    }
}

/// Thorin: the creature and the Equipment are targets of his trigger; an Equipment that
/// changed hands stays, a creature that did gets none; the damage is a trigger of its own,
/// only if something became attached (CR 603.12).
#[test]
fn thorin_targets_the_creature_and_the_equipment() {
    let db = db();
    let d = late_deck(&db, &["Thorin, Mountain-king"]);
    for case in ["both", "gear gone", "one gear gone", "creature gone"] {
        let mut g = modal_game_of(&d);
        let ox = put(&mut g, 0, 3);
        let gear = [put(&mut g, 0, 2), put(&mut g, 0, 2)];
        let foe = put(&mut g, 1, 4);
        // (One he wears already: not one that becomes attached.)
        let worn = put(&mut g, 0, 2);
        let i = g.idx(worn).unwrap();
        g.perms[i].attached = Some(ox);
        let mut on = 0;
        let log = announce_first(&mut g, "attach any number", None, |g, a| {
            assert_eq!(a.slots, [vec![ox, gear[0], gear[1]]]);
            let gone: &[u32] = match case {
                "both" => &[],
                "gear gone" => &gear,
                "one gear gone" => &gear[..1],
                _ => &[ox],
            };
            on = if case == "creature gone" { 0 } else { 2 - gone.len() };
            for &id in gone {
                let i = g.idx(id).unwrap();
                g.perms[i].ctrl = 1;
            }
        });
        let n = gear.iter().filter(|&&id| perm(&g, id).attached == Some(ox)).count();
        assert_eq!(n, on, "{case}: {log:#?}");
        g.run_pending();
        g.sba();
        assert_eq!(g.idx(foe).is_none(), on > 0, "{case}");
    }
}

/// Thorin's second trigger targets as it goes on the stack, and its damage is dealt by the
/// equipped creature as it last was if it has died (CR 608.2h).
#[test]
fn thorins_damage_is_a_trigger_of_its_own() {
    let db = db();
    let d = late_deck(&db, &["Thorin, Mountain-king"]);
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("attach any number")).unwrap();
    for (target, dies, hurt) in [(4, false, true), (4, true, true), (1, false, false)] {
        let mut g = modal_game_of(&d);
        let ox = put(&mut g, 0, 3);
        let foe = put(&mut g, 1, target);
        if dies {
            let i = g.idx(ox).unwrap();
            g.destroy(i);
        }
        g.log = Some(Vec::new());
        // (No Equipment any more: the condition was the first trigger's.)
        g.pending.push(Pending { subject: Some(ox), reflexive: true, ..plain_pending(k) });
        g.run_pending();
        g.sba();
        let log = logged(&mut g);
        assert_eq!(g.idx(foe).is_none_or(|i| g.perms[i].damage > 0), hurt, "{log:#?}");
    }
}

/// `announce_then` for an ability with a reflexive part: its first part.
fn announce_first(
    g: &mut Game,
    words: &str,
    src: Option<u32>,
    between: impl FnOnce(&mut Game, &mut Announced),
) -> Vec<String> {
    let cards = g.players[0].cards;
    let c = &cards[0];
    let k = c.abilities.iter().position(|a| a.text.contains(words)).unwrap();
    let ab = &c.abilities[k];
    let ctx = resolve::Ctx {
        ctrl: 0,
        src,
        snap: None,
        card: Some(c),
        card_ref: Some((0, 0)),
        subject: None,
        text: &ab.text,
        until_eot: ab.until_eot,
        overload: false,
        card_restr: ab.card_restr,
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let slots = compile::announce_slots(ab).unwrap();
    let mut ann = g.announce_targets_of(&ctx, ab, &slots, ((0, 0), false));
    between(g, &mut ann);
    g.ext.ability_stored = Some(ann);
    g.resolve_pending(Pending { source: src, ..plain_pending(k) });
    logged(g)
}

/// Super-Soldier Serum: the Equipment are targets; one that changed hands stays where it is.
#[test]
fn super_soldier_serum_targets_the_equipment() {
    let db = db();
    let d = late_deck(&db, &["Super-Soldier Serum"]);
    let mut g = modal_game_of(&d);
    let ox = put(&mut g, 0, 3);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(ox);
    let serum = g.perms[i].id;
    let gear = [put(&mut g, 0, 2), put(&mut g, 0, 2)];
    let log = announce_then(&mut g, 0, "attach any number", Some(serum), PLAIN, |g, a| {
        assert_eq!(a.slots, [gear.to_vec()]);
        let i = g.idx(gear[0]).unwrap();
        g.perms[i].ctrl = 1;
    });
    assert_eq!(gear.map(|id| perm(&g, id).attached), [None, Some(ox)], "{log:#?}");
}

/// Taskmaster: the creature, or the card in a graveyard, is a target of his trigger; gone, he
/// copies nothing, even with another big creature around.
#[test]
fn taskmaster_targets_what_he_copies() {
    let db = db();
    let d = late_deck(&db, &["Taskmaster, Mercenary Mimic"]);
    let size = |g: &Game, id: u32| (perm(g, id).base_p, perm(g, id).base_t);
    for gone in [false, true] {
        // On the battlefield.
        let mut g = modal_game_of(&d);
        let task = put(&mut g, 0, 0);
        let own = size(&g, task);
        let shade = put(&mut g, 1, 1);
        put(&mut g, 1, 3);
        announce_then(&mut g, 0, "becomes a copy", Some(task), PLAIN, |g, a| {
            assert_eq!(a.slots, [vec![shade]]);
            // (What targeting it set off hasn't resolved.)
            g.pending.clear();
            if gone {
                let i = g.idx(shade).unwrap();
                g.destroy(i);
            }
        });
        assert_eq!(size(&g, task), if gone { own } else { (6, 6) }, "gone: {gone}");
        // In a graveyard.
        let mut g = modal_game_of(&d);
        let task = put(&mut g, 0, 0);
        put(&mut g, 1, 3);
        g.players[1].graveyard = vec![1];
        announce_then(&mut g, 0, "becomes a copy", Some(task), PLAIN, |g, a| {
            assert!(state::subject_card(a.slots[0][0]).is_some());
            if gone {
                g.players[1].graveyard.clear();
            }
        });
        assert_eq!(size(&g, task), if gone { own } else { (6, 6) }, "gone: {gone}");
    }
    // Hexproof: not a legal target.
    let mut g = modal_game_of(&d);
    let task = put(&mut g, 0, 0);
    let shade = put(&mut g, 1, 1);
    let ox = put(&mut g, 1, 3);
    let i = g.idx(shade).unwrap();
    g.perms[i].kw |= HEXPROOF;
    g.recalc();
    announce_then(&mut g, 0, "becomes a copy", Some(task), PLAIN, |_, a| assert_eq!(a.slots, [vec![ox]]));
}

/// Uldaros Theorix: the cards are targets of the trigger; one that has left the graveyard
/// isn't copied, and nothing takes its place.
#[test]
fn uldaros_targets_the_cards() {
    let db = db();
    let d = late_deck(&db, &["Uldaros Theorix"]);
    let mut g = modal_game_of(&d);
    let uld = put(&mut g, 0, 0);
    g.ext.last_cast_perm = Some(uld);
    g.players[0].graveyard = vec![4, 2, 4];
    let log = announce_then(&mut g, 0, "of each card type", Some(uld), PLAIN, |g, a| {
        assert_eq!(a.slots[0].len(), 2, "the Cub and the Blade");
        g.players[0].graveyard.retain(|&c| c != 2);
    });
    let tokens: Vec<_> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.card).collect();
    assert_eq!(tokens, [Some((0, 4))], "{log:#?}");
    assert_eq!((g.players[0].graveyard.len(), g.players[0].exile.len()), (1, 1));
}

/// Biogenic Upgrade: the targets and the split are announced (CR 601.2d); the share of a
/// target that is gone is lost, and the rest is doubled.
#[test]
fn biogenic_upgrade_announces_the_split() {
    let db = db();
    let d = late_deck(&db, &["Biogenic Upgrade"]);
    let mut g = modal_game_of(&d);
    let (ox, cub) = (put(&mut g, 0, 3), put(&mut g, 0, 4));
    let log = announce_then(&mut g, 0, "distribute", None, PLAIN, |g, a| {
        assert_eq!((a.slots.len(), a.slots[0].len(), &a.division[..]), (1, 1, &[3][..]));
        // As a player at the table may split them.
        a.slots[0] = vec![ox, cub];
        a.division = vec![1, 2];
        let i = g.idx(ox).unwrap();
        g.destroy(i);
    });
    assert_eq!(perm(&g, cub).counters, 4, "{log:#?}");
    // Its only target gone: it does nothing, though another creature is there.
    let mut g = modal_game_of(&d);
    let (ox, cub) = (put(&mut g, 0, 3), put(&mut g, 0, 4));
    announce_then(&mut g, 0, "distribute", None, PLAIN, |g, a| {
        let i = g.idx(a.slots[0][0]).unwrap();
        g.destroy(i);
    });
    let left = if g.idx(ox).is_some() { ox } else { cub };
    assert_eq!(perm(&g, left).counters, 0);
}

/// Taskmaster's target is "up to one", for one turn cycle: the bot pays no ward for it, and
/// copies the next best body instead.
#[test]
fn the_bots_taskmaster_pays_no_ward() {
    let db = db();
    let giant = card("Giant", "{6}{G}", "Creature \u{2014} Giant", "Ward \u{2014} Pay 1 life.", Some(("9", "9")));
    let d = prep(&[db.get("Taskmaster, Mercenary Mimic").unwrap().clone(), giant, card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5")))]);
    let mut g = modal_game_of(&d);
    let task = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    let ox = put(&mut g, 1, 2);
    let life = g.players[0].life;
    announce_then(&mut g, 0, "becomes a copy", Some(task), PLAIN, |_, a| assert_eq!(a.slots, [vec![ox]]));
    assert_eq!(g.players[0].life, life);
    // One of his controller's own has no ward to pay.
    let mine = put(&mut g, 0, 1);
    announce_then(&mut g, 0, "becomes a copy", Some(task), PLAIN, |_, a| assert_eq!(a.slots, [vec![mine]]));
}

/// Bolg's reflexive trigger must have a target when one is legal (CR 603.3d): his own
/// controller's creature if it is the only one, one that survives if there is a choice.
#[test]
fn bolg_must_target_even_our_own_creature() {
    let db = db();
    let d = late_deck(&db, &["Bolg of the North"]);
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("sacrifice another")).unwrap();
    let hit = |ours: &[u16], theirs: &[u16], n: i32| {
        let mut g = modal_game_of(&d);
        let bolg = put(&mut g, 0, 0);
        let ids: Vec<u32> = ours.iter().map(|&c| put(&mut g, 0, c)).collect();
        let foes: Vec<u32> = theirs.iter().map(|&c| put(&mut g, 1, c)).collect();
        g.pending.push(Pending { source: Some(bolg), x: Some(n), reflexive: true, ..plain_pending(k) });
        g.run_pending();
        g.sba();
        let hurt = |g: &Game, id: u32| g.idx(id).is_none_or(|i| g.perms[i].damage > 0);
        assert!(!hurt(&g, bolg), "another target creature");
        (ids.iter().map(|&i| hurt(&g, i)).collect::<Vec<_>>(), foes.iter().map(|&i| hurt(&g, i)).collect::<Vec<_>>())
    };
    assert_eq!(hit(&[4], &[], 3), (vec![true], vec![]), "the only one");
    assert_eq!(hit(&[4, 3], &[], 3), (vec![false, true], vec![]), "the Ox survives it");
    assert_eq!(hit(&[4], &[3], 3), (vec![false], vec![true]), "theirs, though it survives");
}

/// Which one, when the damage helps nobody: the least valuable of ours, theirs without a ward
/// to pay, and ourselves only with life to spare.
#[test]
fn a_forced_damage_target_is_the_least_bad_one() {
    let d = prep(&[
        card("Spark", "{2}{R}", "Creature \u{2014} Wizard", "When this creature enters, it deals 3 damage to target creature.", Some(("1", "9"))),
        card("Flare", "{2}{R}", "Creature \u{2014} Wizard", "When this creature enters, it deals 3 damage to any target.", Some(("1", "1"))),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        card("Titan", "{6}{G}{G}", "Creature \u{2014} Giant", "Trample", Some(("9", "9"))),
        card("Sentry", "{6}{G}{G}", "Creature \u{2014} Giant", "Trample\nWard {2}", Some(("9", "9"))),
        card("Aegis", "{2}{W}", "Enchantment", "You have hexproof.", None),
        Card::basic_land("Forest", 'G'),
        card("Wall", "{1}{G}", "Creature \u{2014} Wall", "Defender\nWard {3}", Some(("0", "4"))),
    ]);
    let damage = |g: &Game, id: u32| g.idx(id).map_or(99, |i| g.perms[i].damage);
    // Ours: the Spark itself (1/9) is worth the least of the three.
    let mut g = modal_game_of(&d);
    let ours = [put(&mut g, 0, 3), put(&mut g, 0, 2)];
    let spark = put(&mut g, 0, 0);
    assert_eq!((damage(&g, spark), damage(&g, ours[1]), damage(&g, ours[0])), (3, 0, 0), "{:#?}", g.log);
    // Theirs: the Sentry whose ward we can't pay (the damage is countered) rather than ours.
    let mut g = modal_game_of(&d);
    let (sentry, ox) = (put(&mut g, 1, 4), put(&mut g, 0, 2));
    let spark = put(&mut g, 0, 0);
    assert_eq!((damage(&g, sentry), damage(&g, ox), damage(&g, spark)), (0, 0, 0), "{:#?}", g.log);
    // Of two with ward, the one we can't pay for: it costs nothing.
    let mut g = modal_game_of(&d);
    lands(&mut g, 0, 2, 'G');
    let (sentry, wall) = (put(&mut g, 1, 4), put(&mut g, 1, 7));
    put(&mut g, 0, 0);
    assert_eq!((damage(&g, sentry), damage(&g, wall)), (0, 0), "{:#?}", g.log);
    assert!(g.perms.iter().all(|x| !x.is(T_LAND) || !x.tapped), "no ward paid");
    // The Ox, though the Sentry is worth more and its ward could be paid.
    let mut g = modal_game_of(&d);
    lands(&mut g, 0, 4, 'G');
    let (sentry, ox) = (put(&mut g, 1, 4), put(&mut g, 1, 2));
    put(&mut g, 0, 0);
    assert_eq!((damage(&g, sentry), damage(&g, ox)), (0, 3), "{:#?}", g.log);
    // Ourselves, or at a low life total the Flare that dies.
    for (life, dies) in [(30, false), (4, true)] {
        let mut g = modal_game_of(&d);
        put(&mut g, 1, 5);
        g.players[0].life = life;
        let flare = put(&mut g, 0, 1);
        g.sba();
        assert_eq!((g.idx(flare).is_none(), g.players[0].life), (dies, if dies { life } else { life - 3 }), "{:#?}", g.log);
    }
}

/// "Any target" with every opponent out of reach is still a target of ours (CR 603.3d): a
/// creature that survives it, or else its controller, not a creature that would die.
#[test]
fn any_target_may_be_ourselves() {
    let d = prep(&[
        card("Spark", "{2}{R}", "Creature \u{2014} Wizard", "When this creature enters, it deals 3 damage to any target.", Some(("1", "1"))),
        card("Ox", "{4}{G}", "Creature \u{2014} Ox", "", Some(("5", "5"))),
        card("Aegis", "{2}{W}", "Enchantment", "You have hexproof.", None),
    ]);
    for ox in [false, true] {
        let mut g = modal_game_of(&d);
        put(&mut g, 1, 2);
        assert!(g.player_hexproof(1));
        let ours = ox.then(|| put(&mut g, 0, 1));
        let life = g.players[0].life;
        let spark = put(&mut g, 0, 0);
        assert!(g.idx(spark).is_some(), "{:#?}", g.log);
        assert_eq!(life - g.players[0].life, if ox { 0 } else { 3 }, "{:#?}", g.log);
        assert_eq!(ours.map(|id| perm(&g, id).damage), ox.then_some(3));
    }
}

/// Drakuseth with one opponent dead to the 4 and the other hexproof: a bot's 3s go to
/// creatures, not at the hexproof player and not nowhere.
#[test]
fn drakuseths_threes_skip_a_player_with_hexproof() {
    let db = db();
    let d = prep(&[
        db.get("Drakuseth, Maw of Flames").unwrap().clone(),
        card("Aegis", "{2}{W}", "Enchantment", "You have hexproof.", None),
        card("Ogre", "{2}{R}", "Creature \u{2014} Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    let drak = put(&mut g, 0, 0);
    put(&mut g, 2, 1);
    let ogres = [put(&mut g, 2, 2), put(&mut g, 2, 2)];
    g.players[1].life = 3;
    let life = g.players[2].life;
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("attacks")).unwrap();
    g.pending.push(Pending { source: Some(drak), ..plain_pending(k) });
    g.run_pending();
    g.sba();
    assert!(!g.players[1].alive, "{:#?}", g.log);
    assert!(ogres.iter().all(|&o| g.idx(o).is_none()), "{:#?}", g.log);
    assert_eq!(g.players[2].life, life);
}

/// Divided damage aimed at a player who has gained hexproof since: their share goes nowhere
/// (CR 608.2b), the other target takes its own.
#[test]
fn a_player_who_gained_hexproof_takes_no_divided_damage() {
    let d = prep(&[
        card("Blast", "{2}{R}", "Creature \u{2014} Wizard", "When this creature enters, it deals 7 damage divided as you choose among one or two targets.", Some(("1", "1"))),
        card("Colossus", "{9}", "Creature \u{2014} Giant", "", Some(("9", "9"))),
        card("Aegis", "{2}{W}", "Enchantment", "You have hexproof.", None),
    ]);
    let k = d.cards[0].abilities.iter().position(|a| a.text.contains("divided")).unwrap();
    for shield in [false, true] {
        let mut g = game(&[&d, &d]);
        let blast = put(&mut g, 0, 0);
        let big = put(&mut g, 1, 1);
        if shield {
            put(&mut g, 1, 2);
        }
        let life = g.players[1].life;
        g.ext.ability_stored = Some(state::Announced {
            slots: [vec![state::player_subject(1), big]].into(),
            division: vec![5, 2],
            ..Default::default()
        });
        g.resolve_pending(Pending { source: Some(blast), ..plain_pending(k) });
        assert_eq!((life - g.players[1].life, perm(&g, big).damage), (if shield { 0 } else { 5 }, 2), "{:#?}", g.log);
    }
}

/// Fleeting Distraction, "target creature gets -1/-0", cast by a bot: theirs if there is one,
/// else its own; with no creature at all it can't be cast (CR 601.2c).
#[test]
fn a_weakening_spell_needs_a_target() {
    let db = db();
    let d = prep(&[
        db.get("Fleeting Distraction").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card("Cub", "{2}", "Creature \u{2014} Bear", "", Some(("2", "2"))),
    ]);
    for (ours, theirs) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut g = modal_game_of(&d);
        lands(&mut g, 0, 1, 'U');
        let a = ours.then(|| put(&mut g, 0, 2));
        let b = theirs.then(|| put(&mut g, 1, 2));
        g.players[0].hand = vec![0];
        g.players[0].library = vec![1; 5].into();
        assert_eq!(g.cast(0, Src::Hand(0), CastOpts::default()), ours || theirs);
        let weak = |id: Option<u32>| id.is_some_and(|id| perm(&g, id).temp_p < 0);
        assert_eq!((weak(a), weak(b)), (!theirs && ours, theirs), "{:#?}", g.log);
    }
}

/// Magnificent End, {3} less "if it targets a tapped creature", in a bot's hand: a tapped
/// creature that can't be the target doesn't make it cheaper.
#[test]
fn an_untargetable_creature_earns_no_discount() {
    let db = db();
    let d = prep(&[
        db.get("Magnificent End").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        card("Cub", "{2}", "Creature \u{2014} Bear", "", Some(("2", "2"))),
        card("Ghost", "{4}", "Creature \u{2014} Spirit", "Hexproof", Some(("4", "4"))),
        card("Shade", "{4}", "Creature \u{2014} Spirit", "Shroud", Some(("4", "4"))),
    ]);
    for (c, cheap) in [(2, true), (3, false), (4, false)] {
        let mut g = modal_game_of(&d);
        lands(&mut g, 0, 2, 'W');
        put(&mut g, 1, 2);
        let id = put(&mut g, 1, c);
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
        g.players[0].hand = vec![0];
        assert_eq!(g.can_cast(0, Src::Hand(0), CastOpts::default()), cheap, "{c}");
    }
}

/// Fleeting Distraction with only a bot's own creatures to weaken: the least valuable.
#[test]
fn a_bot_weakens_its_least_valuable_creature() {
    let db = db();
    let d = prep(&[
        db.get("Fleeting Distraction").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card("Cub", "{2}", "Creature \u{2014} Bear", "", Some(("2", "2"))),
        card("Titan", "{8}", "Creature \u{2014} Giant", "Flying", Some(("9", "9"))),
    ]);
    for order in [[2, 3], [3, 2]] {
        let mut g = modal_game_of(&d);
        lands(&mut g, 0, 1, 'U');
        let ids = order.map(|c| put(&mut g, 0, c));
        g.players[0].hand = vec![0];
        g.players[0].library = vec![1; 5].into();
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        assert_eq!(ids.map(|id| perm(&g, id).temp_p < 0), order.map(|c| c == 2), "{:#?}", g.log);
    }
}

/// Burrog Befuddler, "target creature an opponent controls gets -1/-0": nothing of its own
/// controller's, not even itself.
#[test]
fn burrog_befuddler_never_weakens_its_own_side() {
    let db = db();
    let d = prep(&[
        db.get("Burrog Befuddler").unwrap().clone(),
        card("Cub", "{2}", "Creature \u{2014} Bear", "", Some(("2", "2"))),
    ]);
    for theirs in [false, true] {
        let mut g = modal_game_of(&d);
        put(&mut g, 0, 1);
        let foe = theirs.then(|| put(&mut g, 1, 1));
        put(&mut g, 0, 0);
        let weak: Vec<u32> = g.perms.iter().filter(|x| x.temp_p < 0).map(|x| x.id).collect();
        assert_eq!(weak, foe.into_iter().collect::<Vec<_>>(), "{:#?}", g.log);
    }
}

/// Icy Reception, "counter target creature or legendary spell ..." or "target creature gets
/// -5/-0": with an empty stack and no creature, neither mode can be chosen (CR 601.2c).
#[test]
fn a_modal_counterspell_needs_a_spell_or_its_other_target() {
    let db = db();
    let d = prep(&[
        db.get("Icy Reception").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card("Cub", "{2}", "Creature \u{2014} Bear", "", Some(("2", "2"))),
        card("Titan", "{8}", "Creature \u{2014} Giant", "Flying", Some(("9", "9"))),
    ]);
    let c = &d.cards[0];
    let mut g = modal_game_of(&d);
    assert!(!g.ability_targets_exist(0, Some(c), None, &c.abilities[0]), "nothing to aim at");
    // (An ability on the stack is no spell.)
    g.stack.push(StackItem { id: 9999, ctrl: 1, kind: StackKind::Ability(plain_pending(0)) });
    assert!(!g.ability_targets_exist(0, Some(c), None, &c.abilities[0]), "nor an ability");
    g.stack.clear();
    put(&mut g, 1, 2);
    assert!(g.ability_targets_exist(0, Some(c), None, &c.abilities[0]), "the second mode");
    // With a creature spell on the stack and no creature in play, a bot counters it.
    let mut g = modal_game_of(&d);
    lands(&mut g, 0, 8, 'U');
    lands(&mut g, 1, 4, 'U');
    g.players[0].hand = vec![3];
    g.players[1].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.perms.iter().all(|x| !x.is_creature()), "{:#?}", g.log);
    assert!(g.players[1].hand.is_empty(), "{:#?}", g.log);
}

/// Icy Reception with an empty stack and an empty board can't be cast, but a bot still keeps
/// its mana open for the spells to come.
#[test]
fn a_modal_counterspell_is_held_with_nothing_to_target() {
    let db = db();
    let d = prep(&[db.get("Icy Reception").unwrap().clone(), Card::basic_land("Island", 'U')]);
    let mut g = modal_game_of(&d);
    lands(&mut g, 0, 2, 'U');
    g.players[0].hand = vec![0];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(ai::holdup_alone(&g, 0, 2), (2, Some(0)));
    assert!(!g.ext.for_later.get());
}

/// More than 255 creatures dying in one turn still count as creatures having died.
#[test]
fn a_huge_board_dying_is_still_counted() {
    let d = prep(&[card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    let mut g = game(&[&d, &d]);
    for _ in 0..256 {
        let id = put(&mut g, 1, 0);
        let i = g.idx(id).unwrap();
        g.leave(i, Zone::Graveyard, false);
    }
    assert_eq!(g.died_this_turn, 255);
}
