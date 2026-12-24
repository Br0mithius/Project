//! Simulator tests: rules pieces with real league cards, then whole-game sanity checks.

use super::combat::{Attack, Def};
use super::*;
use crate::card::Card;
use crate::db::CardDb;

pub(super) fn db() -> CardDb {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    CardDb::load(&dir.join("cards.json")).unwrap()
}

pub(super) fn card(name: &str, cost: &str, ty: &str, text: &str, pt: Option<(&str, &str)>) -> Card {
    Card {
        name: name.into(),
        mana_cost: cost.into(),
        cmc: crate::card::symbols_in(cost)
            .iter()
            .map(|s| s.parse::<f32>().unwrap_or(1.0))
            .sum(),
        type_line: ty.into(),
        oracle_text: text.into(),
        power: pt.map(|x| x.0.into()),
        toughness: pt.map(|x| x.1.into()),
        ..Default::default()
    }
}

/// A deck of these cards (each once), nothing in the library.
pub(super) fn prep(cards: &[Card]) -> Prepared {
    Prepared {
        family: crate::playtest::new_family(),
        cards: {
            let mut all = cards.iter().map(compile).collect();
            mbc::add_made(&mut all);
            all
        },
        library: Vec::new(),
        commanders: Vec::new(),
        ai_flags: 0,
        ai_profile: 0,
    }
}

pub(super) fn prep_db(db: &CardDb, names: &[&str]) -> Prepared {
    let cards: Vec<Card> = names
        .iter()
        .map(|n| {
            db.get(n)
                .unwrap_or_else(|| panic!("{} not in db", n))
                .clone()
        })
        .collect();
    prep(&cards)
}

/// An empty two-player game (no hands, no libraries) to set up by hand.
pub(super) fn game<'a>(decks: &[&'a Prepared]) -> Game<'a> {
    // The test board: 30 life (the league's own 40 is `league::LEAGUE_LIFE`; the life
    // totals asserted below are from 30).
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    let mut g = Game::new(decks, &rules, Rng::new(7));
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![0; 30].into(); // something to draw
        p.command.clear();
    }
    g.round = 3;
    g
}

/// Puts card `idx` of player `p`'s list onto the battlefield, ready to act.
pub(super) fn put(g: &mut Game, p: usize, idx: u16) -> u32 {
    let i = g.enter_card(p, idx, p, false).unwrap();
    g.perms[i].sick = false;
    let id = g.perms[i].id;
    g.run_pending();
    g.sba();
    id
}

pub(super) fn lands(g: &mut Game, p: usize, n: usize, color: char) {
    let list: &[SimCard] = g.players[p].cards;
    let idx = list
        .iter()
        .position(|c| c.is(T_LAND) && c.produces == crate::card::ColorSet::from_char(color).0)
        .expect("land in deck") as u16;
    for _ in 0..n {
        put(g, p, idx);
    }
}

#[track_caller]
pub(super) fn perm<'g>(g: &'g Game, id: u32) -> &'g Perm {
    &g.perms[g.idx(id).expect("still on the battlefield")]
}

#[test]
fn mana_is_paid_with_the_right_colours() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    assert!(g.can_pay(0, &Mana::parse("{W}{U}")));
    assert!(!g.can_pay(0, &Mana::parse("{U}{U}")));
    assert!(g.can_pay(0, &Mana::parse("{1}{W}")));
    assert!(!g.can_pay(0, &Mana::parse("{2}{W}")));
    g.make_item(0, "treasure");
    assert!(
        g.can_pay(0, &Mana::parse("{U}{U}")),
        "a Treasure makes any colour"
    );
    assert!(g.pay(0, &Mana::parse("{U}{U}")));
    assert!(
        !g.perms.iter().any(|x| x.tok == Tok::Treasure),
        "the Treasure was sacrificed"
    );
}

#[test]
fn combat_keywords() {
    let d = prep(&[
        card(
            "Striker",
            "{1}{W}",
            "Creature — Soldier",
            "First strike",
            Some(("2", "2")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Viper",
            "{G}",
            "Creature — Snake",
            "Deathtouch",
            Some(("1", "1")),
        ),
        card(
            "Giant",
            "{4}{G}",
            "Creature — Giant",
            "Trample",
            Some(("5", "5")),
        ),
        card(
            "Leech",
            "{1}{B}",
            "Creature — Bat",
            "Lifelink",
            Some(("3", "1")),
        ),
    ]);
    // First strike: the 2/2 first striker kills a 2/2 blocker and survives.
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 0);
    let b = put(&mut g, 1, 1);
    let at = vec![Attack {
        attacker: s,
        def: Def::Player(1),
        blockers: vec![b],
        blocked: true,
    }];
    g.damage_step(0, &at, true);
    g.damage_step(0, &at, false);
    assert!(g.idx(s).is_some() && g.idx(b).is_none());
    // Deathtouch: a 1/1 kills a 5/5.
    let v = put(&mut g, 1, 2);
    let giant = put(&mut g, 0, 3);
    let at = vec![Attack {
        attacker: giant,
        def: Def::Player(1),
        blockers: vec![v],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    assert!(g.idx(giant).is_none(), "deathtouch kills");
    let life = g.players[1].life;
    // Trample: 5/5 blocked by a 2/2 deals 3 to the player.
    let giant = put(&mut g, 0, 3);
    let b2 = put(&mut g, 1, 1);
    let at = vec![Attack {
        attacker: giant,
        def: Def::Player(1),
        blockers: vec![b2],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(g.players[1].life, life - 3, "trample");
    // Lifelink: unblocked 3 power gains 3.
    let leech = put(&mut g, 0, 4);
    let mine = g.players[0].life;
    let at = vec![Attack {
        attacker: leech,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(g.players[0].life, mine + 3);
}

#[test]
fn evasion_and_blocking_rules() {
    let d = prep(&[
        card(
            "Bird",
            "{1}{U}",
            "Creature — Bird",
            "Flying",
            Some(("2", "2")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Spider",
            "{1}{G}",
            "Creature — Spider",
            "Reach",
            Some(("1", "3")),
        ),
        card(
            "Brute",
            "{2}{R}",
            "Creature — Ogre",
            "Menace",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let bird = put(&mut g, 0, 0);
    let bear = put(&mut g, 1, 1);
    let spider = put(&mut g, 1, 2);
    let (bi, be, sp) = (
        g.idx(bird).unwrap(),
        g.idx(bear).unwrap(),
        g.idx(spider).unwrap(),
    );
    assert!(!g.can_block(be, bi), "ground creatures can't block flyers");
    assert!(g.can_block(sp, bi), "reach blocks flyers");
    // Menace: a single blocker is dropped by the combat rules; the AI double-blocks or not at all.
    let brute = put(&mut g, 0, 3);
    let at = vec![Attack {
        attacker: brute,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    let blocks = ai::declare_blocks(&g, 1, &at);
    assert!(blocks.len() != 1, "menace needs two blockers: {:?}", blocks);
}

#[test]
fn ai_blocks_for_value_and_chumps_only_to_survive() {
    let d = prep(&[
        card("Ox", "{3}{W}", "Creature — Ox", "", Some(("2", "6"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Giant", "{5}{R}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 1);
    let ox = put(&mut g, 1, 0);
    let at = vec![Attack {
        attacker: bear,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    let blocks = ai::declare_blocks(&g, 1, &at);
    assert!(
        blocks.contains(&(ox, bear)) || blocks.is_empty(),
        "the 2/6 eats the 2/2 or holds back"
    );
    // A 7/7 at 30 life: no chump. At 6 life: chump.
    let giant = put(&mut g, 0, 2);
    let bear2 = put(&mut g, 1, 1);
    let at = vec![Attack {
        attacker: giant,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    let blocks = ai::declare_blocks(&g, 1, &at);
    assert!(
        !blocks.iter().any(|(b, _)| *b == bear2),
        "no chump at high life"
    );
    g.players[1].life = 6;
    let blocks = ai::declare_blocks(&g, 1, &at);
    assert!(!blocks.is_empty(), "chumps to survive");
}

pub(super) fn attack_on(attackers: &[u32], d: usize) -> Vec<Attack> {
    attackers
        .iter()
        .map(|&a| Attack {
            attacker: a,
            def: Def::Player(d),
            blockers: vec![],
            blocked: false,
        })
        .collect()
}

#[test]
fn ai_makes_free_blocks() {
    let d = prep(&[
        card("Wall", "{2}{W}", "Creature — Wall", "", Some(("1", "12"))),
        card("Brute", "{3}{R}", "Creature — Ogre", "", Some(("3", "6"))),
    ]);
    let mut g = game(&[&d, &d]);
    let brute = put(&mut g, 0, 1);
    let wall = put(&mut g, 1, 0);
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[brute], 1));
    assert_eq!(
        blocks,
        vec![(wall, brute)],
        "the 1/12 stops the 3/6 for free"
    );
}

#[test]
fn ai_blocks_the_big_hitters_first_when_the_swing_is_lethal() {
    let d = prep(&[
        card("Giant", "{5}{R}", "Creature — Giant", "", Some(("7", "7"))),
        card("Ogre", "{4}{R}", "Creature — Ogre", "", Some(("6", "6"))),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let giant = put(&mut g, 0, 0);
    let ogre = put(&mut g, 0, 1);
    let rat1 = put(&mut g, 0, 2);
    let rat2 = put(&mut g, 0, 2);
    put(&mut g, 1, 3);
    put(&mut g, 1, 3);
    g.players[1].life = 13;
    // Eating the two 1/1s with the bears (the value blocks) would let 13 through.
    let at = attack_on(&[giant, ogre, rat1, rat2], 1);
    let blocks = ai::declare_blocks(&g, 1, &at);
    let through: i32 = [(giant, 7), (ogre, 6), (rat1, 1), (rat2, 1)]
        .iter()
        .filter(|(a, _)| !blocks.iter().any(|(_, x)| x == a))
        .map(|(_, p)| *p)
        .sum();
    assert!(
        through < 13,
        "survives: {} gets through ({:?})",
        through,
        blocks
    );
}

#[test]
fn ai_chumps_to_stay_out_of_danger() {
    let d = prep(&[
        card("Ogre", "{4}{R}", "Creature — Ogre", "", Some(("6", "6"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let ogre = put(&mut g, 0, 0);
    let bear = put(&mut g, 1, 1);
    let at = attack_on(&[ogre], 1);
    assert!(
        ai::declare_blocks(&g, 1, &at).is_empty(),
        "no chump at 40 life"
    );
    g.players[1].life = 8;
    assert_eq!(
        ai::declare_blocks(&g, 1, &at),
        vec![(bear, ogre)],
        "at 8 life the 2/2 chumps rather than going to 2"
    );
}

#[test]
fn ai_sends_only_what_lethal_needs_when_others_remain() {
    let d = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("3", "3"))),
        card("Giant", "{5}{R}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    for _ in 0..4 {
        put(&mut g, 0, 0);
    }
    g.players[1].life = 3;
    for _ in 0..2 {
        put(&mut g, 2, 1);
    }
    let attacks = ai::declare_attacks(&g, 0);
    let at_p1 = attacks.iter().filter(|(_, d)| *d == Def::Player(1)).count();
    assert!(
        (1..=2).contains(&at_p1),
        "one bear kills P1, plus a spare: {:?}",
        attacks
    );
}

#[test]
fn ai_keeps_defenders_home_against_a_lethal_crack_back() {
    let d = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Giant", "{5}{R}", "Creature — Giant", "", Some(("6", "6"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    let bears = [put(&mut g, 0, 0), put(&mut g, 0, 0)];
    for _ in 0..4 {
        put(&mut g, 2, 1);
    }
    // P1 is open; P2's four 6/6s could swing back at our 10 life.
    g.players[0].life = 10;
    let attacks = ai::declare_attacks(&g, 0);
    assert!(
        attacks.len() < bears.len(),
        "a bear stays home: {:?}",
        attacks
    );
    g.players[0].life = 40;
    let attacks = ai::declare_attacks(&g, 0);
    assert_eq!(attacks.len(), 2, "at 40 life both attack the open player");
}

#[test]
fn ai_stacks_chump_blockers_in_front_of_a_trampler() {
    let d = prep(&[
        card(
            "Thing",
            "{6}{G}",
            "Creature — Golem",
            "Trample",
            Some(("13", "13")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let thing = put(&mut g, 0, 0);
    for _ in 0..4 {
        put(&mut g, 1, 1);
    }
    g.players[1].life = 10;
    // One chump soaks 2 of the 13: only a stack of blockers keeps us alive.
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[thing], 1));
    let soak: i32 = blocks
        .iter()
        .filter(|(_, a)| *a == thing)
        .map(|(b, _)| perm(&g, *b).t as i32)
        .sum();
    assert!(13 - soak < 10, "survives the trampler: {:?}", blocks);
}

#[test]
fn ai_gang_blocks_a_big_threat_with_three() {
    let d = prep(&[
        card(
            "Behemoth",
            "{6}{G}",
            "Creature — Beast",
            "",
            Some(("9", "10")),
        ),
        card(
            "Drone",
            "{3}",
            "Artifact Creature — Drone",
            "",
            Some(("4", "5")),
        ),
        card(
            "Dragon",
            "{4}{R}",
            "Creature — Dragon",
            "",
            Some(("5", "5")),
        ),
        card("Eagle", "{2}{W}", "Creature — Bird", "", Some(("2", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    let behemoth = put(&mut g, 0, 0);
    let mine = [put(&mut g, 1, 1), put(&mut g, 1, 2), put(&mut g, 1, 3)];
    // No two of them can kill the 9/10; all three can, and it takes only one with it.
    let blocks = ai::declare_blocks(&g, 1, &attack_on(&[behemoth], 1));
    for b in mine {
        assert!(blocks.contains(&(b, behemoth)), "gang block: {:?}", blocks);
    }
}

#[test]
fn ai_lethal_swing_pays_the_attack_tax() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Sprite",
            "{U}",
            "Creature — Faerie",
            "Flying",
            Some(("1", "1")),
        ),
        card("Giant", "{4}{R}", "Creature — Giant", "", Some(("5", "5"))),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
        db.get("Propaganda").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'R');
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    put(&mut g, 1, 4);
    g.players[1].life = 10;
    // {2} per attacker and four mana: the two 5/5s are lethal, the 1/1 flier isn't needed;
    // and main phase 1 keeps that mana rather than casting the Ogre.
    g.players[0].hand = vec![3];
    ai::main_phase(&mut g, 0, false);
    assert_eq!(
        tapped_lands(&g, 0),
        0,
        "the tax mana is kept: {:?}",
        g.players[0].hand
    );
    g.combat(0);
    assert!(
        g.players[1].life <= 0,
        "lethal (life {})",
        g.players[1].life
    );
}

#[test]
fn ai_rechecks_the_attack_after_keeping_some_home() {
    let d = prep(&[
        card("Giant", "{5}{R}", "Creature — Giant", "", Some(("7", "7"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Guard",
            "{3}{W}",
            "Creature — Soldier",
            "",
            Some(("3", "8")),
        ),
        card("Ogre", "{4}{R}", "Creature — Ogre", "", Some(("6", "6"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    let giant = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    put(&mut g, 1, 2);
    for _ in 0..4 {
        put(&mut g, 2, 3);
    }
    g.players[0].life = 12;
    // Together, the Guard holds off the 7/7 and the Bear gets in. The crack-back keeps the
    // Giant home; alone, the Bear would just die to the Guard.
    let attacks = ai::declare_attacks(&g, 0);
    let sent = |id: u32| attacks.iter().any(|(x, _)| *x == id);
    assert!(sent(giant) || !sent(bear), "{:?}", attacks);
}

#[test]
fn combat_removal_only_where_it_kills_and_swings_the_fight() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Swamp", 'B'),
        db.get("Scorching Dragonfire").unwrap().clone(),
        db.get("Bilbo's Deadly Slice").unwrap().clone(),
        card("Giant", "{5}{R}", "Creature — Giant", "", Some(("6", "6"))),
        card(
            "Knight",
            "{2}{W}",
            "Creature — Knight",
            "",
            Some(("3", "3")),
        ),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
    ]);
    // 3 damage can't kill the 6/6 that attacks us: the card stays in hand.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 2, 'R');
    g.players[1].hand = vec![2];
    g.players[1].life = 12;
    let giant = put(&mut g, 0, 4);
    let at = attack_on(&[giant], 1);
    ai::before_blocks(&mut g, 1, &at);
    assert_eq!(g.players[1].hand, vec![2], "no Dragonfire at a 6/6");
    // After blocks: our 3/3 runs into a 4/4; destroying the blocker saves it.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'B');
    g.players[0].hand = vec![3];
    let knight = put(&mut g, 0, 5);
    let ogre = put(&mut g, 1, 6);
    let at = vec![Attack {
        attacker: knight,
        def: Def::Player(1),
        blockers: vec![ogre],
        blocked: true,
    }];
    ai::combat_tricks(&mut g, 0, &at);
    assert!(g.idx(ogre).is_none(), "the blocker is destroyed");
    assert!(g.idx(knight).is_some());
}

#[test]
fn combat_removal_is_kept_for_a_bigger_target() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Hero's Downfall").unwrap().clone(),
        card(
            "Knight",
            "{2}{W}",
            "Creature — Knight",
            "",
            Some(("3", "3")),
        ),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
    ]);
    let fight = |dragon: bool| {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, 3, 'B');
        g.players[0].hand = vec![1];
        let knight = put(&mut g, 0, 2);
        let ogre = put(&mut g, 1, 3);
        if dragon {
            put(&mut g, 1, 4);
        }
        let at = vec![Attack {
            attacker: knight,
            def: Def::Player(1),
            blockers: vec![ogre],
            blocked: true,
        }];
        ai::combat_tricks(&mut g, 0, &at);
        g.idx(ogre).is_none()
    };
    assert!(fight(false), "the blocker is the best target: destroyed");
    // Saving the 3/3 and killing the 4/4 is worth less than the 8/8 flier the card can
    // kill in the main phase.
    assert!(!fight(true), "Hero's Downfall waits for the Dragon");
}

#[test]
fn hawkeye_attacks_for_his_trick_arrows() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Hawkeye, Master Marksman").unwrap().clone(),
        card(
            "Wall",
            "{1}{W}",
            "Creature — Wall",
            "Defender",
            Some(("0", "5")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let hawkeye = put(&mut g, 0, 1);
    put(&mut g, 1, 2);
    // The wall stops his 2 damage for free: with no mana for arrows, attacking gains nothing.
    assert!(ai::declare_attacks(&g, 0).is_empty());
    // With mana for arrows, tapping him to attack shoots them.
    lands(&mut g, 0, 3, 'R');
    let attacks = ai::declare_attacks(&g, 0);
    assert!(attacks.iter().any(|(x, _)| *x == hawkeye), "{:?}", attacks);
}

#[test]
fn counterspells_stop_big_threats() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample\nWhen this creature enters, draw two cards.",
            Some(("8", "8")),
        ),
    ]);
    let d1 = prep_db(&db, &["Island", "Cancel"]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 6, 'G');
    lands(&mut g, 1, 3, 'U');
    g.players[0].hand.push(1);
    g.players[1].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 1))),
        "the wurm was countered"
    );
    assert!(g.players[0].graveyard.contains(&1));
    assert!(g.players[1].graveyard.contains(&1), "Cancel was used");
}

#[test]
fn removal_targets_the_biggest_threat_and_respects_hexproof_and_ward() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Murder",
            "{1}{B}{B}",
            "Instant",
            "Destroy target creature.",
            None,
        ),
    ]);
    let d1 = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        card(
            "Shy Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying, hexproof",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 3, 'B');
    let bear = put(&mut g, 1, 0);
    let dragon = put(&mut g, 1, 1);
    let shy = put(&mut g, 1, 2);
    g.players[0].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(dragon).is_none(), "Murder hits the dragon");
    assert!(g.idx(shy).is_some(), "hexproof can't be targeted");
    assert!(g.idx(bear).is_some());
}

#[test]
fn equipment_and_auras() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Sword",
            "{2}",
            "Artifact — Equipment",
            "Equipped creature gets +2/+2.\nEquip {2}",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Pacifism",
            "{1}{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature can't attack or block.",
            None,
        ),
    ]);
    let _ = db;
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'W');
    let sword = put(&mut g, 0, 1);
    let bear = put(&mut g, 0, 2);
    assert!(g.equip(0, sword, bear));
    assert_eq!((perm(&g, bear).p, perm(&g, bear).t), (4, 4));
    // Pacifism on the opponent's creature locks it.
    let foe = put(&mut g, 1, 2);
    g.players[0].hand.push(3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.recalc();
    let fi = g.idx(foe).unwrap();
    assert!(g.perms[fi].locked, "Pacifism locks the opponent's creature");
    assert!(!g.can_attack(fi));
}

#[test]
fn commander_rules() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Boss",
            "{1}{R}",
            "Legendary Creature — Villain",
            "Haste",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'R');
    g.players[0].command = vec![(1, 1)];
    let base = g
        .cast_cost(0, Src::Command(0), CastOpts::default())
        .unwrap()
        .total();
    assert!(g.cast(0, Src::Command(0), CastOpts::default()));
    let i = g.perms.iter().position(|x| x.commander == 1).unwrap();
    // Dies: back to the command zone, and the next cast costs {2} more.
    g.destroy(i);
    g.sba();
    assert_eq!(g.players[0].command.len(), 1);
    let again = g
        .cast_cost(0, Src::Command(0), CastOpts::default())
        .unwrap()
        .total();
    assert_eq!(again, base + 2);
    // 21 commander damage from one commander kills, whatever the life total.
    g.players[1].cmd_damage[0][1] = 21;
    g.sba();
    assert!(!g.players[1].alive);
}

#[test]
fn poison_and_life_end_the_game() {
    let d = prep(&[card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    )]);
    let mut g = game(&[&d, &d, &d]);
    g.players[1].poison = 10;
    g.players[2].life = 0;
    g.sba();
    assert!(!g.players[1].alive && !g.players[2].alive && g.players[0].alive);
}

#[test]
fn sagas_plans_and_jace() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Island",
            "Armor Wars",
            "Academic Ascent",
            "Forest",
            "Claim the Kingdom",
            "Plains",
        ],
    );
    let bears = prep(&[card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    )]);
    let mut g = game(&[&d, &bears]);
    // (Academic Ascent's "target creature" needs a creature to target.)
    put(&mut g, 1, 0);
    lands(&mut g, 0, 6, 'U');
    lands(&mut g, 0, 2, 'W');
    // Saga: chapter I on entering; it's gone after its last chapter.
    let saga = put(&mut g, 0, 1);
    assert_eq!(perm(&g, saga).other_counters, 1);
    for _ in 0..3 {
        if let Some(i) = g.idx(saga) {
            g.add_other_counters(i, 1);
            g.run_pending();
            g.sba();
        }
    }
    assert!(
        g.idx(saga).is_none(),
        "the Saga is sacrificed after its last chapter"
    );
    // Empower Jace: a Jace token with loyalty, whose abilities can be used.
    g.players[0].hand.push(2);
    let h = g.players[0].hand.len() - 1;
    assert!(g.cast(0, Src::Hand(h), CastOpts::default()));
    let jace = g
        .perms
        .iter()
        .find(|x| x.tok == Tok::Jace)
        .expect("Jace token");
    assert_eq!(jace.loyalty, 2);
    // Plans: Claim the Kingdom goes off on its fourth plan counter.
    let plan = put(&mut g, 0, 4);
    let pi = g.idx(plan).unwrap();
    g.add_other_counters(pi, 3);
    g.run_pending();
    assert!(g.idx(plan).is_some(), "three counters aren't enough");
    let pi = g.idx(plan).unwrap();
    g.add_other_counters(pi, 1);
    g.run_pending();
    assert!(
        g.idx(plan).is_none(),
        "a Plan is sacrificed when it goes off"
    );
}

#[test]
fn adventures_and_power_up() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Island",
            "Bilbo Baggins, Burglar",
            "Mountain",
            "Plains",
            "Swamp",
            "Thanos, the Mad Titan",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    g.players[0].hand.push(1);
    // The Adventure first: the card goes on an adventure, then the creature can be cast.
    assert!(g.cast(
        0,
        Src::Hand(0),
        CastOpts {
            back: true,
            ..Default::default()
        }
    ));
    assert_eq!(g.players[0].adventure, vec![1]);
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    assert!(g.cast(0, Src::Adventure(0), CastOpts::default()));
    assert!(g.perms.iter().any(|x| x.card == Some((0, 1))));
    // Power-up costs less the turn the creature entered.
    lands(&mut g, 0, 2, 'R');
    let thanos = put(&mut g, 0, 5);
    let i = g.idx(thanos).unwrap();
    let k = g
        .abilities_of(&g.perms[i])
        .iter()
        .position(|a| matches!(a.trig, Trig::PowerUp(_)))
        .unwrap();
    let today = g.activation_cost(0, i, k).unwrap().total();
    g.perms[i].entered_turn = false;
    let later = g.activation_cost(0, i, k).unwrap().total();
    assert_eq!(
        later,
        today + 3,
        "power-up is {{3}} cheaper the turn Thanos entered"
    );
}

#[test]
fn thanos_power_up_needs_its_colours_and_picks_the_better_parity() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Thanos, the Mad Titan",
            "Island",
            "Forest",
            "Cryptic Caves",
            "K'un-Lun Warrior",
            "Madame Masque",
            "Misty Knight, Hero for Hire",
            "Swamp",
        ],
    );
    let mut g = game(&[&d, &d]);
    // Me: Thanos (3) and K'un-Lun Warrior (2). Opponent: Madame Masque (5), Misty Knight (2).
    let thanos = put(&mut g, 0, 0);
    let kunlun = put(&mut g, 0, 4);
    let masque = put(&mut g, 1, 5);
    let misty = put(&mut g, 1, 6);
    let i = g.idx(thanos).unwrap();
    let k = g
        .abilities_of(&g.perms[i])
        .iter()
        .position(|a| matches!(a.trig, Trig::PowerUp(_)))
        .unwrap();
    // The turn he enters it costs {C}{U}{G}: black mana alone can't pay it.
    lands(&mut g, 0, 3, 'B');
    assert!(
        !g.activate(0, thanos, k),
        "needs colourless, blue and green"
    );
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    assert!(g.activate(0, thanos, k));
    g.run_pending();
    g.sba();
    // Odd kills only the opponent's Madame Masque; even would cost my Warrior for their Misty.
    assert!(g.idx(masque).is_none(), "odd-cost Madame Masque destroyed");
    assert!(g.idx(kunlun).is_some(), "my even-cost creature spared");
    assert!(g.idx(misty).is_some(), "even-cost creatures spared");
    assert!(
        g.idx(thanos).is_some(),
        "\"each other creature\" spares Thanos"
    );
}

#[test]
fn mulligans_keep_playable_hands() {
    let lands_only = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut d = lands_only;
    d.library = [vec![0u16; 25], vec![1u16; 35]].concat();
    let london = Rules { opening: crate::db::OpeningRule::London, ..Rules::default() };
    for seed in 0..20 {
        let g = Game::new(&[&d, &d], &london, Rng::new(seed));
        let pl = &g.players[0];
        let lands = pl
            .hand
            .iter()
            .filter(|&&c| pl.cards[c as usize].is(T_LAND))
            .count();
        assert!(
            pl.mulligans == 2 || (2..=5).contains(&lands),
            "kept {} lands",
            lands
        );
        assert!(pl.hand.len() >= 6, "first mulligan is free");
    }
}

#[test]
fn keep_rule_matches_a_typical_player() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Big", "{6}{G}", "Creature — Beast", "", Some(("6", "6"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Rock", "{2}", "Artifact", "{T}: Add {C}.", None),
    ]);
    let mut g = Game::new(&[&d, &d], &Rules::default(), Rng::new(1));
    let mut keeps = |hand: &[u16], attempt: u8| {
        g.players[0].hand = hand.to_vec();
        ai::keepable(&g, 0, attempt)
    };
    assert!(
        keeps(&[0, 0, 0, 1, 1, 1, 1], 0),
        "3 lands, nothing early: keep"
    );
    // Two lands: only with a mana rock and a play by turn two (measured better than
    // keeping on either alone, on eight decks).
    assert!(!keeps(&[0, 0, 2, 1, 1, 1, 1], 0), "2 lands and a 2-drop");
    assert!(!keeps(&[0, 0, 3, 1, 1, 1, 1], 0), "2 lands and a mana rock");
    assert!(
        keeps(&[0, 0, 3, 2, 1, 1, 1], 0),
        "2 lands, a mana rock and a 2-drop: keep"
    );
    assert!(!keeps(&[0, 0, 1, 1, 1, 1, 1], 0), "2 lands, only 7-drops");
    assert!(!keeps(&[0, 2, 2, 3, 1, 1, 1], 0), "1 land");
    assert!(
        !keeps(&[0, 0, 0, 0, 0, 0, 1], 0),
        "6 lands: the free mulligan"
    );
    assert!(keeps(&[0, 0, 0, 0, 0, 0, 1], 1), "6 lands after a mulligan");
}

/// A double striker's doubled power is worked out wide enough. (Before stats were capped
/// at `STAT_CAP`, a power past 16,383 doubled into a negative `i16`, which read as "no
/// attack coming", and the Fog stayed in hand.)
#[test]
fn fog_answers_a_huge_double_striker() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Fog",
            "{G}",
            "Instant",
            "Prevent all combat damage that would be dealt this turn.",
            None,
        ),
        card(
            "Colossus",
            "{4}{G}",
            "Creature — Giant",
            "Double strike",
            Some(("20000", "20000")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'G');
    g.players[1].hand.push(1);
    let colossus = put(&mut g, 0, 2);
    let i = g.idx(colossus).unwrap();
    assert_eq!(g.perms[i].p, state::STAT_CAP, "a printed 20,000 is capped");
    assert!(g.perms[i].has(DOUBLE_STRIKE));
    let at = vec![Attack {
        attacker: colossus,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    ai::before_blocks(&mut g, 1, &at);
    assert!(g.fog, "Fogs the lethal double strike");
}

/// Stats don't wrap: counters, damage and the power and toughness `recalc` works out stay
/// at `STAT_CAP` once sums pass it (counter doublers get there in real games; an `i16`
/// used to wrap negative at 32,768 and kill the creature).
#[test]
fn stats_are_capped_instead_of_wrapping() {
    let cap = state::STAT_CAP;
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("9", "9"))),
    ]);
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 1);
    let giant = put(&mut g, 0, 2);
    let i = g.idx(bear).unwrap();
    // 20,000 counters, twice: 40,000 doesn't fit an i16.
    g.add_counters(i, 20_000);
    g.add_counters(i, 20_000);
    g.recalc();
    let i = g.idx(bear).expect("the Bear is alive: nothing wrapped negative");
    assert_eq!(g.perms[i].counters, cap);
    assert_eq!((g.perms[i].p, g.perms[i].t), (cap, cap), "base plus counters, capped");
    // A boost on top stays at the cap; a shrink comes off the capped number.
    g.perms[i].temp_p = 30_000;
    g.perms[i].temp_t = -100;
    g.recalc();
    assert_eq!((g.perms[i].p, g.perms[i].t), (cap, cap - 98));
    // The bot's "biggest creature" compares power * 2 + toughness, which at the cap
    // doesn't fit an i16 either.
    g.perms[i].temp_t = 0;
    g.recalc();
    assert_eq!(ai::best_fighter(&g, 0), Some(i), "the capped Bear, not the 9/9");
    assert_eq!(ai::best_of(&g, &g.own_creatures(0, Some(giant))), Some(i));
    // Damage adds up to the cap, not past it.
    g.damage_perm_kw(i, 16_000, 0);
    g.damage_perm_kw(i, 16_000, 0);
    g.damage_perm_kw(i, 16_000, 0);
    assert_eq!(g.perms[i].damage, cap);
    // A wide number is capped, not cut to its low 16 bits: a 70,000/70,000 token (70,000
    // as an i16 is 4,464).
    let tok = g.make_token(0, 70_000, 70_000, 0, vec![]).unwrap();
    assert_eq!((g.perms[tok].p, g.perms[tok].base_t), (cap, cap));
}

#[test]
fn hand_size_and_fog() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Fog",
            "{G}",
            "Instant",
            "Prevent all combat damage that would be dealt this turn.",
            None,
        ),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("9", "9"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'G');
    g.players[1].hand.push(1);
    g.players[1].life = 8;
    let giant = put(&mut g, 0, 2);
    let at = vec![Attack {
        attacker: giant,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    ai::before_blocks(&mut g, 1, &at);
    assert!(g.fog, "Fogs a lethal attack");
    // Cleanup discards down to seven.
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![0; 10];
    g.take_turn(0, true);
    assert!(g.players[0].hand.len() <= 7);
}

// ------------------------------------------------------------ costs and conditions

/// Fires ability `k` of permanent `id` as if its trigger happened.
pub(super) fn fire(g: &mut Game, id: u32, k: usize) {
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

/// The first ability of permanent `id` that `f` picks.
#[track_caller]
pub(super) fn ability_of(g: &Game, id: u32, f: impl Fn(&SimAbility) -> bool) -> usize {
    let i = g.idx(id).expect("on the battlefield");
    g.abilities_of(&g.perms[i])
        .iter()
        .position(f)
        .expect("ability")
}

pub(super) fn token(g: &mut Game, p: usize, power: i32) -> u32 {
    let i = g.make_token(p, power, power, 0, vec![]).unwrap();
    g.perms[i].sick = false;
    g.perms[i].id
}

#[test]
fn additional_costs_to_cast_are_paid() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Eaten Alive",
            "Mountain",
            "Thrill of Possibility",
            "Arbiter of Woe",
        ],
    );
    // Eaten Alive: "sacrifice a creature or pay {3}{B}".
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    let foe = put(&mut g, 1, 4);
    g.players[0].hand.push(1);
    assert!(
        !g.can_cast(0, Src::Hand(0), CastOpts::default()),
        "{{B}} and {{3}}{{B}} with two Swamps and nothing to sacrifice"
    );
    let spare = token(&mut g, 0, 1);
    assert_eq!(
        g.cast_cost(0, Src::Hand(0), CastOpts::default())
            .unwrap()
            .total(),
        1,
        "a spare token pays the additional cost"
    );
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(spare).is_none(), "the token was sacrificed");
    assert!(g.idx(foe).is_none(), "and the creature exiled");
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'B');
    put(&mut g, 1, 4);
    g.players[0].hand.push(1);
    assert_eq!(
        g.cast_cost(0, Src::Hand(0), CastOpts::default())
            .unwrap()
            .total(),
        5,
        "no creature to spare: {{B}} plus {{3}}{{B}}"
    );
    // Thrill of Possibility: discard a card, draw two.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![3];
    assert!(
        !g.can_cast(0, Src::Hand(0), CastOpts::default()),
        "nothing to discard"
    );
    g.players[0].hand = vec![3, 0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 2, "one discarded, two drawn");
    assert!(
        g.players[0].graveyard.contains(&0),
        "the Swamp was discarded"
    );
    // Arbiter of Woe: "sacrifice a creature" is required.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'B');
    g.players[0].hand.push(4);
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()));
    let spare = token(&mut g, 0, 1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(spare).is_none());
    assert!(g.perms.iter().any(|x| x.card == Some((0, 4))));
}

#[test]
fn costs_paid_as_abilities_resolve() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Crossway Troublemakers",
            "Vampire Gourmand",
            "Killmonger, Scourge of Wakanda",
            "Lich's Relic",
            "Guiding Hydra",
            "Fishing Pole",
        ],
    );
    // Crossway Troublemakers: "you may pay 2 life. If you do, draw a card."
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let v = put(&mut g, 0, 2);
    let i = g.idx(v).unwrap();
    g.destroy(i);
    g.run_pending();
    assert_eq!(g.players[0].life, 28, "paid 2 life");
    assert_eq!(g.players[0].hand.len(), 1, "and drew");
    // At low life it isn't worth it: no payment, no card.
    g.players[0].life = 6;
    let v = put(&mut g, 0, 2);
    let i = g.idx(v).unwrap();
    g.destroy(i);
    g.run_pending();
    assert_eq!(
        (g.players[0].life, g.players[0].hand.len()),
        (6, 1),
        "declined at 6 life"
    );
    // Killmonger: "you may sacrifice another creature. When you do, destroy ...".
    let mut g = game(&[&d, &d]);
    let foe = put(&mut g, 1, 1);
    put(&mut g, 0, 3);
    assert!(
        g.idx(foe).is_some(),
        "nothing sacrificed, nothing destroyed"
    );
    let mut g = game(&[&d, &d]);
    let foe = put(&mut g, 1, 1);
    let spare = token(&mut g, 0, 1);
    put(&mut g, 0, 3);
    assert!(g.idx(spare).is_none(), "the token was sacrificed");
    assert!(
        g.idx(foe).is_none(),
        "so the opponent's creature is destroyed"
    );
    // Lich's Relic: "you may pay {2}. When you do, destroy ...".
    let mut g = game(&[&d, &d]);
    let foe = put(&mut g, 1, 1);
    put(&mut g, 0, 4);
    assert!(g.idx(foe).is_some(), "no mana, no destruction");
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    let foe = put(&mut g, 1, 1);
    put(&mut g, 0, 4);
    assert!(g.idx(foe).is_none());
    assert!(
        g.perms.iter().filter(|x| x.is(T_LAND) && x.tapped).count() == 2,
        "{{2}} was paid"
    );
    // Guiding Hydra: "you may remove a +1/+1 counter from it. If you do, put a +1/+1
    // counter on each other creature you control."
    let mut g = game(&[&d, &d]);
    let i = g.enter_card(0, 5, 0, false).unwrap();
    g.perms[i].counters = 3;
    let hydra = g.perms[i].id;
    g.pending.clear();
    let other = put(&mut g, 0, 1);
    let k = ability_of(&g, hydra, |a| matches!(a.trig, Trig::Phase { .. }));
    fire(&mut g, hydra, k);
    assert_eq!(perm(&g, hydra).counters, 2, "the Hydra paid a counter");
    assert_eq!(perm(&g, other).counters, 1, "the other creature got one");
    // Fishing Pole: "remove a bait counter from it. If you do, create a Fish."
    let mut g = game(&[&d, &d]);
    let pole = put(&mut g, 0, 6);
    let k = ability_of(&g, pole, |a| matches!(a.trig, Trig::Event(..)));
    fire(&mut g, pole, k);
    assert!(
        !g.perms.iter().any(|x| x.tok == Tok::Creature),
        "no bait, no Fish"
    );
    let i = g.idx(pole).unwrap();
    g.perms[i].other_counters = 1;
    fire(&mut g, pole, k);
    assert!(g.perms.iter().any(|x| x.tok == Tok::Creature), "a Fish");
    assert_eq!(perm(&g, pole).other_counters, 0, "the bait counter is gone");
}

#[test]
fn activated_ability_costs_are_paid() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Drake Hatcher",
            "Jessica Jones, Private Eye",
            "Lathril, Blade of the Elves",
            "Feldon's Cane",
            "Suspicious Shambler",
            "Gallia, Tragic Host",
            "Island",
            "Bruce Banner",
            "Myojin of Night's Reach",
        ],
    );
    let act = |a: &SimAbility| matches!(a.trig, Trig::Activated { .. });
    // Drake Hatcher: "Remove three incubation counters from it: create a Drake."
    let mut g = game(&[&d, &d]);
    let hatcher = put(&mut g, 0, 1);
    let k = ability_of(&g, hatcher, act);
    let i = g.idx(hatcher).unwrap();
    assert!(
        g.activation_cost(0, i, k).is_none(),
        "no counters to remove"
    );
    g.perms[i].other_counters = 3;
    assert!(g.activate(0, hatcher, k));
    assert_eq!(perm(&g, hatcher).other_counters, 0);
    assert!(g.perms.iter().any(|x| x.tok == Tok::Creature && x.p == 2));
    // Jessica Jones: "{T}, put a stun counter on her".
    let jess = put(&mut g, 0, 2);
    let k = ability_of(&g, jess, act);
    assert!(g.activate(0, jess, k));
    assert_eq!(perm(&g, jess).stun, 1);
    // Lathril: "{T}, tap ten untapped Elves you control".
    let lathril = put(&mut g, 0, 3);
    let k = ability_of(&g, lathril, act);
    let i = g.idx(lathril).unwrap();
    assert!(g.activation_cost(0, i, k).is_none(), "no ten Elves");
    // Feldon's Cane: "{T}, exile it".
    let cane = put(&mut g, 0, 4);
    let k = ability_of(&g, cane, act);
    assert!(g.activate(0, cane, k));
    assert!(g.idx(cane).is_none() && g.players[0].exile.contains(&4));
    // Suspicious Shambler works only from the graveyard, exiling itself.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'B');
    let shambler = put(&mut g, 0, 5);
    let k = ability_of(&g, shambler, act);
    let i = g.idx(shambler).unwrap();
    assert!(
        g.activation_cost(0, i, k).is_none(),
        "not from the battlefield"
    );
    g.leave(i, state::Zone::Graveyard, false);
    let gk = g.players[0].graveyard.iter().position(|&c| c == 5).unwrap();
    assert!(g.activate_from_graveyard(0, gk, k));
    assert!(g.players[0].exile.contains(&5), "exiled as the cost");
    assert_eq!(
        g.perms.iter().filter(|x| x.tok == Tok::Creature).count(),
        2,
        "two Zombies"
    );
    // Gallia: "{4}{B}, exile another creature card from your graveyard: return her".
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'B');
    g.players[0].graveyard = vec![6];
    assert!(
        g.graveyard_activation_cost(0, 0, 1).is_none(),
        "no other creature card to exile"
    );
    g.players[0].graveyard = vec![6, 2];
    let k = d.cards[6]
        .abilities
        .iter()
        .position(|a| matches!(a.trig, Trig::Activated { .. }))
        .unwrap();
    assert!(g.activate_from_graveyard(0, 0, k));
    let gallia = g.perms.iter().find(|x| x.card == Some((0, 6))).unwrap();
    assert!(gallia.tapped && gallia.counters == 1);
    assert_eq!(g.players[0].exile, vec![2]);
    // Bruce Banner: "{X}{X}, {T}: Draw X cards" - four lands make X = 2.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'U');
    let bruce = put(&mut g, 0, 8);
    let k = ability_of(&g, bruce, act);
    assert!(g.activate(0, bruce, k));
    assert_eq!(g.players[0].hand.len(), 2);
    // Myojin of Night's Reach: cast from hand, it has a divinity counter (and so
    // indestructible); removing it makes each opponent discard their hand.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 8, 'B');
    g.players[0].hand.push(9);
    g.players[1].hand = vec![0, 0, 0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let myojin = g.perms.iter().find(|x| x.card == Some((0, 9))).unwrap().id;
    assert_eq!(perm(&g, myojin).other_counters, 1);
    assert!(perm(&g, myojin).has(INDESTRUCTIBLE));
    let k = ability_of(&g, myojin, act);
    assert!(g.activate(0, myojin, k));
    assert!(g.players[1].hand.len() < 3, "the opponent discarded");
    assert!(!perm(&g, myojin).has(INDESTRUCTIBLE));
    let i = g.idx(myojin).unwrap();
    assert!(g.activation_cost(0, i, k).is_none(), "one use");
}

#[test]
fn conditions_are_checked_not_guessed() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Hidetsugu's Second Rite",
            "Burst Lightning",
            "Island",
            "Finale of Revelation",
            "Knight of Grace",
            "Kitesail Corsair",
            "Leonin Vanguard",
            "Garna, Bloodfist of Keld",
            "Agent 13, Sharon Carter",
            "Arbiter of Woe",
        ],
    );
    let bear = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Knight",
            "{2}{W}{W}",
            "Creature — Knight",
            "",
            Some(("4", "4")),
        ),
    ]);
    // Hidetsugu's Second Rite: only the player at exactly 10 life.
    let mut g = game(&[&d, &bear, &bear]);
    lands(&mut g, 0, 4, 'R');
    g.players[1].life = 5;
    g.players[2].life = 10;
    g.players[0].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.sba();
    assert_eq!(g.players[1].life, 5);
    assert!(!g.players[2].alive, "10 damage to the player at 10");
    let mut g = game(&[&d, &bear]);
    lands(&mut g, 0, 4, 'R');
    g.players[0].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 30, "nobody at 10 life: nothing");
    // Burst Lightning: 2 damage, or 4 if kicked.
    let mut g = game(&[&d, &bear]);
    lands(&mut g, 0, 5, 'R');
    let b = put(&mut g, 1, 0);
    let k = put(&mut g, 1, 1);
    g.players[0].hand.push(2);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        g.idx(b).is_none() && g.idx(k).is_some(),
        "2 damage kills the Bear"
    );
    g.players[0].hand.push(2);
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    let kicked = CastOpts {
        kicker: true,
        ..Default::default()
    };
    assert!(g.cast(0, Src::Hand(0), kicked));
    assert!(g.idx(k).is_none(), "kicked, 4 damage kills the Knight");
    // Finale of Revelation with X = 2: draws two, not four.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'U');
    g.players[0].hand.push(4);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 2);
    // Knight of Grace: +1/+0 only while someone controls a black permanent.
    let mut g = game(&[&d, &d]);
    let knight = put(&mut g, 0, 5);
    assert_eq!(perm(&g, knight).p, 2);
    put(&mut g, 1, 10);
    g.recalc();
    assert_eq!(perm(&g, knight).p, 3, "Arbiter of Woe is black");
    // Kitesail Corsair flies only while attacking.
    let corsair = put(&mut g, 0, 6);
    assert!(!perm(&g, corsair).has(FLYING));
    let i = g.idx(corsair).unwrap();
    g.perms[i].attacking = true;
    g.recalc();
    assert!(perm(&g, corsair).has(FLYING));
    // Leonin Vanguard: only with three or more creatures.
    let mut g = game(&[&d, &d]);
    let vanguard = put(&mut g, 0, 7);
    let k = ability_of(&g, vanguard, |a| matches!(a.trig, Trig::Phase { .. }));
    fire(&mut g, vanguard, k);
    assert_eq!(g.players[0].life, 30, "one creature: nothing");
    put(&mut g, 0, 5);
    put(&mut g, 0, 5);
    fire(&mut g, vanguard, k);
    assert_eq!(g.players[0].life, 31, "three creatures: +1/+1 and 1 life");
    // Garna: draw if the creature that died was attacking, otherwise 1 damage to each
    // opponent.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 8);
    let a = put(&mut g, 0, 5);
    let i = g.idx(a).unwrap();
    g.perms[i].attacking = true;
    g.destroy(i);
    g.run_pending();
    assert_eq!((g.players[0].hand.len(), g.players[1].life), (1, 30));
    let b = put(&mut g, 0, 5);
    let i = g.idx(b).unwrap();
    g.destroy(i);
    g.run_pending();
    assert_eq!((g.players[0].hand.len(), g.players[1].life), (1, 29));
    // Agent 13: "whenever a creature you control attacks alone".
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 9);
    let a = put(&mut g, 0, 5);
    let b = put(&mut g, 0, 5);
    for id in [a, b] {
        let i = g.idx(id).unwrap();
        g.perms[i].attacking = true;
    }
    g.emit(Ev::OthersAttack, 0, None);
    g.run_pending();
    assert!(!g.perms.iter().any(|x| x.tok == Tok::Clue), "two attackers");
    let i = g.idx(b).unwrap();
    g.perms[i].attacking = false;
    g.emit(Ev::OthersAttack, 0, Some(a));
    g.run_pending();
    assert!(
        g.perms.iter().any(|x| x.tok == Tok::Clue),
        "one attacker: a Clue"
    );
}

#[test]
fn ward_costs_life_or_a_card() {
    let db = db();
    let d0 = prep_db(&db, &["Zul Ashur, Lich Lord", "Gideon the Oathless"]);
    let d1 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Murder",
            "{1}{B}{B}",
            "Instant",
            "Destroy target creature.",
            None,
        ),
    ]);
    // Zul Ashur: "Ward—Pay 2 life".
    let mut g = game(&[&d0, &d1]);
    let zul = put(&mut g, 0, 0);
    lands(&mut g, 1, 3, 'B');
    g.players[1].hand.push(1);
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(zul).is_none());
    assert_eq!(g.players[1].life, 28, "ward took 2 life");
    // Gideon: "Ward—Discard a card": with an empty hand he can't be targeted.
    let mut g = game(&[&d0, &d1]);
    let gideon = put(&mut g, 0, 1);
    lands(&mut g, 1, 3, 'B');
    g.players[1].hand.push(1);
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(gideon).is_some(), "no card to discard for ward");
}

#[test]
fn self_reductions_equip_flashback_and_modes() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Forest",
            "Ghalta the Unstoppable",
            "Island",
            "Falcon's Wing Harness",
            "My Precious",
            "Twinned Vision",
            "Swamp",
            "Vraska's Final Mercy",
            "Hulk, Gamma Goliath",
            "Viv Vision, Teen Synthezoid",
        ],
    );
    let big = prep(&[card(
        "Wurm",
        "{5}{G}",
        "Creature — Wurm",
        "",
        Some(("6", "6")),
    )]);
    // Ghalta the Unstoppable costs {X} less, X = the greatest power among your creatures.
    let mut g = game(&[&d, &big]);
    g.players[0].hand.push(1);
    let full = g
        .cast_cost(0, Src::Hand(0), CastOpts::default())
        .unwrap()
        .total();
    let i = g.enter_card(1, 0, 0, false).unwrap();
    g.perms[i].sick = false;
    let less = g
        .cast_cost(0, Src::Hand(0), CastOpts::default())
        .unwrap()
        .total();
    assert_eq!((full, less), (9, 3), "a 6/6 makes it cost 6 less");
    // Hulk: other creatures' power-ups cost {3} less ({7} -> {4}); spells don't.
    let mut g = game(&[&d, &d]);
    let viv = put(&mut g, 0, 9);
    let i = g.idx(viv).unwrap();
    g.perms[i].entered_turn = false;
    let k = ability_of(&g, viv, |a| matches!(a.trig, Trig::PowerUp(_)));
    assert_eq!(g.activation_cost(0, i, k).unwrap().total(), 7);
    put(&mut g, 0, 8);
    let i = g.idx(viv).unwrap();
    assert_eq!(g.activation_cost(0, i, k).unwrap().total(), 4);
    assert!(
        d.cards[8].cost_reduction.is_none() && d.cards[8].power_up_less == 3,
        "creature spells aren't 3 cheaper"
    );
    // Falcon's Wing Harness: Equip {2}{U} needs blue.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'G');
    let harness = put(&mut g, 0, 3);
    let w = put(&mut g, 0, 1);
    let i = g.idx(harness).unwrap();
    g.perms[i].attached = None;
    assert!(!g.equip(0, harness, w), "no blue mana");
    lands(&mut g, 0, 1, 'U');
    assert!(g.equip(0, harness, w));
    // My Precious: "Equip—{2}, Pay 2 life".
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'G');
    let ring = put(&mut g, 0, 4);
    let w = put(&mut g, 0, 1);
    assert!(g.equip(0, ring, w));
    assert_eq!(g.players[0].life, 28);
    // Twinned Vision's flashback: "{1}{U/R}{U/R}, Discard a card"; from the graveyard it
    // draws two.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    g.players[0].graveyard = vec![5];
    assert!(
        !g.can_cast(0, Src::Graveyard(0), CastOpts::default()),
        "nothing to discard"
    );
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Graveyard(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 2, "discarded one, drew two");
    assert!(g.players[0].exile.contains(&5));
    // Vraska's Final Mercy: each mode is "you lose 2 life" and its effect.
    let mut g = game(&[&d, &big]);
    lands(&mut g, 0, 2, 'B');
    let wurm = g.enter_card(1, 0, 1, false).map(|i| g.perms[i].id).unwrap();
    g.players[0].hand.push(7);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(wurm).is_none());
    assert_eq!(g.players[0].life, 28);
}

// ------------------------------------------------------------ whole games

fn league_decks(db: &CardDb) -> Vec<Prepared> {
    gauntlet(db, &Rules::default(), 99)
}

#[test]
fn games_finish_and_basics_lose() {
    let db = db();
    let opp = league_decks(&db);
    assert!(opp.len() >= 3);
    let mut basics = crate::deck::Deck::new("basics");
    basics.add("Forest", 30);
    basics.add("Mountain", 30);
    let wr = win_rate(&basics, &opp, &db, &Rules::default(), 200, 3);
    assert!(wr < 0.02, "a pile of lands won {:.0}%", wr * 100.0);
}

#[test]
fn mirror_matches_are_even_and_better_decks_win_more() {
    let db = db();
    let decks = league_decks(&db);
    let rules = Rules::default();
    // A deck against three copies of itself: ~25%.
    let mut rng = Rng::new(5);
    let me = &decks[0];
    let mut wins = 0;
    let n = 800;
    for k in 0..n {
        let seat = k % 4;
        let table: Vec<&Prepared> = vec![me, me, me, me];
        if play_game(&table, &rules, &mut rng) == seat {
            wins += 1;
        }
    }
    let wr = wins as f32 / n as f32;
    assert!((0.17..=0.33).contains(&wr), "mirror win rate {:.2}", wr);
    // Half the deck replaced with lands is clearly worse.
    let mut weak = Prepared {
        family: crate::playtest::new_family(),
        cards: me.cards.clone(),
        library: me.library.clone(),
        commanders: me.commanders.clone(),
        ai_flags: 0,
        ai_profile: 0,
    };
    let land = weak.cards.iter().position(|c| c.is(T_LAND)).unwrap() as u16;
    for (k, c) in weak.library.iter_mut().enumerate() {
        if k % 2 == 0 {
            *c = land;
        }
    }
    // Same opponents, same shuffles: the original against the weakened copy.
    let rate = |deck: &Prepared| {
        let mut rng = Rng::new(11);
        let mut wins = 0;
        for k in 0..n {
            let seat = k % 4;
            let mut table: Vec<&Prepared> = vec![&decks[1], &decks[2], &decks[3]];
            table.insert(seat, deck);
            if play_game(&table, &rules, &mut rng) == seat {
                wins += 1;
            }
        }
        wins as f32 / n as f32
    };
    let (strong_wr, weak_wr) = (rate(me), rate(&weak));
    assert!(
        strong_wr - weak_wr >= 0.05,
        "original {:.2} vs weakened {:.2}",
        strong_wr,
        weak_wr
    );
}

#[test]
fn instant_speed_plays_at_end_of_turn_and_in_combat() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Ambusher",
            "{1}{G}",
            "Creature — Cat",
            "Flash",
            Some(("3", "2")),
        ),
        card(
            "Bolt",
            "{G}",
            "Instant",
            "Bolt deals 4 damage to target creature an opponent controls.",
            None,
        ),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("4", "4"))),
    ]);
    // A flash creature is cast at the end of the turn before ours.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 3, 'G');
    g.players[1].hand.push(1);
    ai::end_of_turn(&mut g, 1, true);
    assert!(
        g.perms
            .iter()
            .any(|x| x.ctrl == 1 && x.card == Some((1, 1))),
        "flash creature cast at end of turn"
    );
    // Instant removal on a big attacker.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'G');
    g.players[1].hand.push(2);
    let giant = put(&mut g, 0, 3);
    let at = vec![Attack {
        attacker: giant,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    ai::before_blocks(&mut g, 1, &at);
    assert!(g.idx(giant).is_none(), "removal on the attacker");
}

/// Removal's target floor: Hour of Defeat isn't spent on a 2/2 token - not in the main
/// phase, not at the end of the turn, not on the token attacking - and waits in hand until
/// a threat worth it shows up, then kills that.
fn removal_floor_game(floor_off: bool) -> (bool, bool) {
    let db = db();
    let d = deck(&db, &["Swamp", "Hour of Defeat"]);
    let foes = prep(&[card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "",
        Some(("6", "6")),
    )]);
    ai::FLOOR_OFF.with(|f| f.set(if floor_off { 1 } else { 0 }));
    let mut g = game(&[&d, &foes]);
    lands(&mut g, 0, 4, 'B');
    g.players[0].hand.push(1);
    let small = token(&mut g, 1, 2);
    g.recalc();
    g.active = 0;
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    g.active = 1;
    let at = vec![Attack {
        attacker: small,
        def: Def::Player(0),
        blockers: vec![],
        blocked: false,
    }];
    ai::before_blocks(&mut g, 0, &at);
    ai::end_of_turn(&mut g, 0, true);
    let held = g.idx(small).is_some() && g.players[0].hand.len() == 1;
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    let giant = put(&mut g, 1, 0);
    ai::end_of_turn(&mut g, 0, true);
    let fired = g.idx(giant).is_none() && g.idx(small).is_some();
    ai::FLOOR_OFF.with(|f| f.set(0));
    (held, fired)
}

#[test]
fn removal_waits_for_a_threat_worth_it() {
    let (held, fired) = removal_floor_game(false);
    assert!(
        held,
        "Hour of Defeat stays in hand while a 2/2 token is all there is"
    );
    assert!(fired, "and kills the 6/6 when it arrives");
    let (held, _) = removal_floor_game(true);
    assert!(!held, "without the floor it goes at the token");
}

// ------------------------------------------------------------ card readings (league cards)

/// Resolves ability `k` of card `idx` (player 0's list) as if it triggered or was activated
/// from permanent `src` (None: from nowhere / the graveyard).
pub(super) fn fire_card(g: &mut Game, idx: u16, k: usize, src: Option<u32>) {
    g.pending.push(Pending {
        ctrl: 0,
        source: src,
        card: (0, idx),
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
    g.run_pending();
    g.sba();
}

/// The index of the first ability of card `idx` whose text contains `what`.
pub(super) fn ability(d: &Prepared, idx: u16, what: &str) -> usize {
    d.cards[idx as usize]
        .abilities
        .iter()
        .position(|a| a.text.contains(what))
        .unwrap_or_else(|| panic!("no ability with {:?}", what))
}

#[test]
fn cards_that_return_themselves_from_the_graveyard() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Reassembling Skeleton",
            "Hellcat, Undying Vigilante",
            "Heroes' Bane",
            "Gallia, Tragic Host",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'B');
    // Reassembling Skeleton: "{1}{B}: Return ~ from your graveyard to the battlefield
    // tapped" - from the graveyard only, and it brings back itself, not the best creature.
    let skel = put(&mut g, 0, 1);
    let i = g.idx(skel).unwrap();
    let k = ability(&d, 1, "from your graveyard");
    assert!(
        g.activation_cost(0, i, k).is_none(),
        "not activated on the battlefield"
    );
    g.destroy(i);
    g.players[0].graveyard.push(3); // a better creature card (Heroes' Bane) is there too
    let gy = g.players[0].graveyard.iter().position(|&c| c == 1).unwrap();
    assert!(g.graveyard_activation_cost(0, gy, k).is_some());
    assert!(g.activate_from_graveyard(0, gy, k));
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("Skeleton is back");
    assert!(back.tapped, "it returns tapped");
    assert_eq!(g.players[0].graveyard, vec![3], "Heroes' Bane stays put");
    // Gallia needs another creature card to exile as part of the cost.
    g.players[0].graveyard = vec![4];
    let k = ability(&d, 4, "from your graveyard");
    assert!(
        g.graveyard_activation_cost(0, 0, k).is_none(),
        "no other creature card to exile"
    );
    // Hellcat: dies -> returns with a +1/+1 counter, no abilities but haste; the second time
    // she stays dead.
    let cat = put(&mut g, 0, 2);
    g.destroy(g.idx(cat).unwrap());
    g.run_pending();
    g.sba();
    let i = g
        .perms
        .iter()
        .position(|x| x.card == Some((0, 2)))
        .expect("Hellcat returned");
    let x = &g.perms[i];
    assert_eq!((x.p, x.t), (3, 3));
    assert!(x.no_abilities && x.has(HASTE));
    g.destroy(i);
    g.run_pending();
    g.sba();
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 2))),
        "without her abilities she doesn't come back again"
    );
}

#[test]
fn spell_copies_and_token_copies() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Pyromancer's Goggles",
            "Lightning Strike",
            "Electroduplicate",
            "Guttersnipe",
            "Loki Laufeyson",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'R');
    // Pyromancer's Goggles: its mana casting a red instant copies it (3 + 3 damage).
    put(&mut g, 0, 1);
    let life = g.players[1].life;
    g.players[0].hand.push(2);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, life - 6, "Lightning Strike and its copy");
    // The Goggles' own ability makes no token copy of a creature.
    assert!(!g.perms.iter().any(|x| x.tok == Tok::Other));
    // Electroduplicate: a token copy of our creature, with haste, gone at the end step.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'R');
    let ogre = put(&mut g, 0, 4);
    g.players[0].hand.push(3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let copy = g
        .perms
        .iter()
        .find(|x| x.tok == Tok::Other && x.card == Some((0, 4)))
        .expect("a token copy of the creature");
    assert!(copy.has(HASTE) && copy.sac_at_end);
    assert_eq!(copy.p, perm(&g, ogre).p);
    // Loki: "when you next cast an instant or sorcery spell ... copy that spell".
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'R');
    let loki = put(&mut g, 0, 5);
    let k = ability(&d, 5, "next cast");
    fire_card(&mut g, 5, k, Some(loki));
    assert_eq!(
        g.players[0].copy_next,
        vec![(2, Some(loki))],
        "up to Loki's power"
    );
    assert!(
        !g.perms.iter().any(|x| x.tok != Tok::None),
        "no token copy of a creature"
    );
}

#[test]
fn counters_on_entering_and_counted_power() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Forest",
            "Heroes' Bane",
            "Guiding Hydra",
            "Crusader of Odric",
            "Tarmogoyf",
            "Blanchwood Armor",
            "Brass's Bounty",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'G');
    // "Enters with four +1/+1 counters" on a 0/0: it lives.
    let bane = put(&mut g, 0, 1);
    assert_eq!(perm(&g, bane).p, 4);
    // "Enters with X +1/+1 counters": the X paid.
    g.entering_x = Some(3);
    let hydra = put(&mut g, 0, 2);
    assert_eq!(perm(&g, hydra).p, 4, "1/0 with three counters");
    // Crusader of Odric: P/T = creatures you control (Bane, Hydra and itself).
    let crusader = put(&mut g, 0, 3);
    assert_eq!((perm(&g, crusader).p, perm(&g, crusader).t), (3, 3));
    // Tarmogoyf: card types among cards in all graveyards (a land and an instant: 2/3).
    g.players[1].graveyard = vec![0, 6];
    let goyf = put(&mut g, 0, 4);
    assert_eq!((perm(&g, goyf).p, perm(&g, goyf).t), (2, 3));
    // Blanchwood Armor: +1/+1 for each Forest you control (two).
    let ai = g.enter_card(0, 5, 0, false).unwrap();
    g.perms[ai].attached = Some(bane);
    g.sba();
    assert_eq!(perm(&g, bane).p, 6);
    // Brass's Bounty: a Treasure for each land you control.
    g.players[0].hand.push(6);
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    lands(&mut g, 0, 5, 'G');
    let n_lands = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is(T_LAND))
        .count();
    let k = ability(&d, 6, "for each land");
    fire_card(&mut g, 6, k, None);
    let treasures = g.perms.iter().filter(|x| x.tok == Tok::Treasure).count();
    assert_eq!(treasures, n_lands);
}

#[test]
fn end_step_sacrifice_and_untap_rules() {
    let db = db();
    let d = prep_db(
        &db,
        &["Mountain", "Ball Lightning", "Traxos, Scourge Eternal"],
    );
    let mut g = game(&[&d, &d]);
    let ball = put(&mut g, 0, 1);
    g.phase_triggers(0, Phase::End);
    assert!(
        g.idx(ball).is_none(),
        "sacrificed at the beginning of the end step"
    );
    // Traxos doesn't untap during its controller's untap step.
    let traxos = put(&mut g, 0, 2);
    let i = g.idx(traxos).unwrap();
    g.perms[i].tapped = true;
    g.take_turn(0, false);
    assert!(perm(&g, traxos).tapped);
}

#[test]
fn land_searches_and_lands_without_mana() {
    let db = db();
    let d = prep_db(&db, &["Forest", "Evolving Wilds", "Cultivate", "Island"]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![0, 3, 0, 3, 0].into();
    // Evolving Wilds makes no mana; it fetches a basic.
    let wilds = put(&mut g, 0, 1);
    assert_eq!(g.mana_available(0), 0, "no mana ability, no mana");
    let k = ability(&d, 1, "search your library");
    assert!(g.activate(0, wilds, k));
    assert_eq!(
        g.perms.iter().filter(|x| x.is(T_LAND)).count(),
        1,
        "Wilds sacrificed, a basic fetched"
    );
    // Cultivate: one basic onto the battlefield, the other into the hand.
    let hand = g.players[0].hand.len();
    let lands_before = g.perms.iter().filter(|x| x.is(T_LAND)).count();
    fire_card(&mut g, 2, 0, None);
    assert_eq!(g.players[0].hand.len(), hand + 1);
    assert_eq!(
        g.perms.iter().filter(|x| x.is(T_LAND)).count(),
        lands_before + 1
    );
}

#[test]
fn hands_life_and_the_game() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Dragon Mage",
            "Demonic Pact",
            "Feed the Swarm",
            "Chart a Course",
            "Herald of Eternal Dawn",
        ],
    );
    let mut g = game(&[&d, &d]);
    // Dragon Mage: each player discards their hand, then draws seven.
    g.players[0].hand = vec![0, 0];
    g.players[1].hand = vec![0, 0, 0];
    let mage = put(&mut g, 0, 1);
    let k = ability(&d, 1, "discards their hand");
    fire_card(&mut g, 1, k, Some(mage));
    assert_eq!(g.players[0].hand.len(), 7);
    assert_eq!(g.players[1].hand.len(), 7);
    assert_eq!(
        g.players[1].graveyard.len(),
        3,
        "the old hand was discarded"
    );
    // Chart a Course: draw two, then discard one (no attack this turn).
    let (hand, gy) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    fire_card(&mut g, 4, 0, None);
    assert_eq!(g.players[0].hand.len(), hand + 1);
    assert_eq!(g.players[0].graveyard.len(), gy + 1);
    // Feed the Swarm: you lose life equal to the destroyed permanent's mana value.
    let target = put(&mut g, 1, 1);
    let life = g.players[0].life;
    fire_card(&mut g, 3, 0, None);
    assert!(g.idx(target).is_none());
    assert_eq!(g.players[0].life, life - 7, "Dragon Mage's mana value");
    // Demonic Pact: each mode once ("deals 4 damage and you gain 4 life" is one mode); the
    // last one left loses the game.
    let pact = put(&mut g, 0, 2);
    let k = ability(&d, 2, "upkeep");
    assert_eq!(d.cards[2].abilities[k].mode_groups().len(), 4, "four modes");
    for _ in 0..3 {
        fire_card(&mut g, 2, k, Some(pact));
    }
    assert!(g.players[0].alive);
    let i = g.idx(pact).unwrap();
    assert_eq!(g.perms[i].modes_used, 0b0111, "the three good modes first");
    fire_card(&mut g, 2, k, Some(pact));
    assert!(!g.players[0].alive, "the fourth mode: you lose the game");
    // Herald of Eternal Dawn: you can't lose the game.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 5);
    g.players[0].life = 0;
    g.sba();
    assert!(g.players[0].alive);
}

#[test]
fn trigger_timing_and_filters() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Guttersnipe",
            "Lightning Strike",
            "Scrawling Crawler",
            "The Theorist, Jace Beleren",
            "Gardenize",
        ],
    );
    // Guttersnipe triggers on an instant (no "Orc" read in "sorcery").
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    put(&mut g, 0, 1);
    let life = g.players[1].life;
    g.players[0].hand.push(2);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.players[1].life <= life - 2, "Guttersnipe's 2 damage");
    // Scrawling Crawler: an opponent's draws cost them life, ours don't.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 3);
    let (mine, theirs) = (g.players[0].life, g.players[1].life);
    g.draw(0, 1);
    g.draw(1, 1);
    g.run_pending();
    assert_eq!(g.players[0].life, mine);
    assert_eq!(g.players[1].life, theirs - 1);
    // The Theorist: "each opponent's draw step" - not on our own turn.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 4);
    let hand = g.players[0].hand.len();
    g.phase_triggers(0, Phase::Draw);
    assert_eq!(g.players[0].hand.len(), hand);
    g.phase_triggers(1, Phase::Draw);
    assert_eq!(g.players[0].hand.len(), hand + 1);
    // Gardenize: "at the beginning of your first main phase", not the upkeep.
    let k = ability(&d, 5, "main phase");
    assert!(matches!(
        d.cards[5].abilities[k].trig,
        Trig::Phase {
            phase: Phase::Main,
            ..
        }
    ));
}

#[test]
fn cast_targets_discards_and_punishers() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Plains",
            "Colleen Wing, Street Samurai",
            "Smaug's Fury",
            "Lightning Strike",
            "Titanbones, Towering Heart",
            "Painful Quandary",
        ],
    );
    // Colleen Wing: "whenever you cast a spell that targets a creature you control" - a pump
    // on her counts, Lightning Strike at the opponent doesn't.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'R');
    let colleen = put(&mut g, 0, 2);
    g.players[0].hand.push(3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    assert_eq!(perm(&g, colleen).counters, 1, "Smaug's Fury targets her");
    g.players[0].hand.push(4);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    assert_eq!(perm(&g, colleen).counters, 1, "Lightning Strike doesn't");
    // Titanbones: "when you discard this card, you gain 3 life".
    g.players[0].hand = vec![5];
    let life = g.players[0].life;
    g.discard(0);
    g.run_pending();
    assert_eq!(g.players[0].life, life + 3);
    assert_eq!(g.players[0].graveyard.last(), Some(&5));
    // Painful Quandary: an opponent with no card to discard loses 5 life.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 6);
    lands(&mut g, 1, 2, 'R');
    g.players[1].hand = vec![4];
    let life = g.players[1].life;
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    assert_eq!(g.players[1].life, life - 5);
}

#[test]
fn resolution_counts_and_delayed_triggers() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Plains",
            "Belladonna Took",
            "Nine-Lives Familiar",
            "The Eagles Are Coming!",
        ],
    );
    // Belladonna Took: life the first time, a card the second, counters the third.
    let mut g = game(&[&d, &d]);
    let bella = put(&mut g, 0, 2);
    let k = ability(&d, 2, "first time");
    let (life, hand) = (g.players[0].life, g.players[0].hand.len());
    fire_card(&mut g, 2, k, Some(bella));
    assert_eq!(
        (g.players[0].life, g.players[0].hand.len()),
        (life + 1, hand)
    );
    fire_card(&mut g, 2, k, Some(bella));
    assert_eq!(
        (g.players[0].life, g.players[0].hand.len()),
        (life + 1, hand + 1)
    );
    assert_eq!(perm(&g, bella).counters, 0);
    fire_card(&mut g, 2, k, Some(bella));
    assert_eq!(perm(&g, bella).counters, 1);
    assert_eq!(g.players[0].life, life + 1);
    // Nine-Lives Familiar: cast, it has eight revival counters; when it dies it comes back
    // at the next end step with seven.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'B');
    g.players[0].hand.push(3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let cat = g.perms.iter().position(|x| x.card == Some((0, 3))).unwrap();
    assert_eq!(g.perms[cat].other_counters, 8);
    g.destroy(cat);
    g.run_pending();
    g.sba();
    assert!(!g.perms.iter().any(|x| x.card == Some((0, 3))), "not yet");
    g.run_delayed(Phase::End);
    g.run_pending();
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 3)))
        .expect("back at the end step");
    assert_eq!(back.other_counters, 7);
    // The Eagles Are Coming!: the creature goes back to the hand now, a 4/4 flier arrives at
    // the next upkeep.
    let mut g = game(&[&d, &d]);
    let bella = put(&mut g, 0, 2);
    fire_card(&mut g, 4, 0, None);
    assert!(g.idx(bella).is_none());
    assert!(g.players[0].hand.contains(&2));
    assert!(!g.perms.iter().any(|x| x.tok != Tok::None));
    g.run_delayed(Phase::Upkeep);
    g.run_pending();
    assert!(
        g.perms
            .iter()
            .any(|x| x.tok != Tok::None && x.ctrl == 0 && x.p == 4 && x.has(FLYING))
    );
}

#[test]
fn life_thresholds_sacrifices_and_amass() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Swamp",
            "Hidetsugu's Second Rite",
            "Liliana, Dreadhorde General",
            "Chief Warg's Company",
            "Azog, Moria's Ruin",
            "Tribute to Hunger",
            "Maelstrom Pulse",
        ],
    );
    // Hidetsugu's Second Rite: only at exactly 10 life.
    let mut g = game(&[&d, &d]);
    g.players[1].life = 11;
    fire_card(&mut g, 2, 0, None);
    assert_eq!(g.players[1].life, 11);
    g.players[1].life = 10;
    fire_card(&mut g, 2, 0, None);
    assert!(g.players[1].life <= 0);
    // Liliana -9: the opponent keeps one permanent of each type.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 3, 'B');
    put(&mut g, 1, 4);
    put(&mut g, 1, 4);
    let lili = put(&mut g, 0, 3);
    let k = ability(&d, 3, "each permanent type");
    fire_card(&mut g, 3, k, Some(lili));
    let theirs = |g: &Game, t: u16| g.perms.iter().filter(|x| x.ctrl == 1 && x.is(t)).count();
    assert_eq!((theirs(&g, T_CREATURE), theirs(&g, T_LAND)), (1, 1));
    // Azog: the destroyed creature's controller amasses Goblins equal to its power; no card
    // for us (we didn't control it).
    let mut g = game(&[&d, &d]);
    let chief = put(&mut g, 1, 4);
    let hand = g.players[0].hand.len();
    put(&mut g, 0, 5);
    assert!(g.idx(chief).is_none());
    let army = g
        .perms
        .iter()
        .find(|x| x.ctrl == 1 && x.subtypes.iter().any(|s| s == "army"))
        .expect("their Army");
    assert_eq!(army.p, 5);
    assert_eq!(g.players[0].hand.len(), hand);
    // Tribute to Hunger: life equal to the sacrificed creature's toughness.
    let mut g = game(&[&d, &d]);
    let chief = put(&mut g, 1, 4);
    let life = g.players[0].life;
    fire_card(&mut g, 6, 0, None);
    assert!(g.idx(chief).is_none());
    assert_eq!(g.players[0].life, life + 3);
    // Maelstrom Pulse: everything with the same name goes too; the land stays.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'B');
    put(&mut g, 1, 4);
    put(&mut g, 1, 4);
    fire_card(&mut g, 7, 0, None);
    assert_eq!((theirs(&g, T_CREATURE), theirs(&g, T_LAND)), (0, 1));
    // Each one is destroyed or saved on its own: with a shield counter on both, the target
    // surviving doesn't spare the other - both lose their counter.
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 1, 4);
    let b = put(&mut g, 1, 4);
    for id in [a, b] {
        let i = g.idx(id).unwrap();
        g.perms[i].shield = 1;
    }
    fire_card(&mut g, 7, 0, None);
    for id in [a, b] {
        let i = g.idx(id).expect("saved by its shield counter");
        assert_eq!(g.perms[i].shield, 0, "its own shield counter was used");
    }
    // One shielded, one not: whichever is the target, only the shielded one survives.
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 1, 4);
    let b = put(&mut g, 1, 4);
    let i = g.idx(b).unwrap();
    g.perms[i].shield = 1;
    fire_card(&mut g, 7, 0, None);
    assert!(g.idx(a).is_none(), "destroyed");
    let i = g.idx(b).expect("saved by its shield counter");
    assert_eq!(g.perms[i].shield, 0);
    // Tokens share a name with each other (CR 111.4), not with a card: both tokens go, the
    // creature card stays.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'B');
    let t1 = token(&mut g, 1, 6);
    let t2 = token(&mut g, 1, 6);
    g.focus = Some(t1);
    fire_card(&mut g, 7, 0, None);
    g.focus = None;
    assert!(g.idx(t1).is_none() && g.idx(t2).is_none(), "both tokens");
    assert_eq!(theirs(&g, T_LAND), 1);
}

#[test]
fn spending_restrictions_cast_conditions_and_odd_costs() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Forest",
            "Shang-Chi, Master of Kung Fu",
            "Swamp",
            "Proft, Sinister Mastermind",
            "Mjölnir, Hammer of Thor",
            "Colleen Wing, Street Samurai",
            "Key to the Side-Door",
            "Chief Warg's Company",
        ],
    );
    // Shang-Chi's mana: only for abilities of creature sources.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let chief = put(&mut g, 0, 7);
    let spell = Purpose::Spell {
        card: (0, 3),
        from_hand: true,
    };
    assert!(!g.can_pay_for(0, &Mana::generic(2), spell));
    assert!(g.can_pay_for(0, &Mana::generic(2), Purpose::Ability { src: chief }));
    // Proft, Sinister Mastermind: can't be cast without seven cards in the graveyard.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'B');
    g.players[0].hand = vec![3];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()));
    g.players[0].graveyard = vec![0; 7];
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()));
    // Mjölnir: "equip worthy {1}" - a legendary non-Villain red or white creature only.
    let mut g = game(&[&d, &d]);
    let mj = put(&mut g, 0, 4);
    let colleen = put(&mut g, 0, 5);
    let chief = put(&mut g, 0, 7);
    assert_eq!(g.equip_cost(0, mj, colleen), Some((Mana::generic(1), 0)));
    assert_eq!(g.equip_cost(0, mj, chief), None);
    // Key to the Side-Door: discard a legendary card with the same name as a legendary
    // permanent you control.
    let k = ability(&d, 6, "discard a legendary card");
    let text = &d.cards[6].abilities[k].text;
    g.players[0].hand = vec![5];
    assert_eq!(g.discard_for_cost(0, text), Some(Some(0)));
    g.players[0].hand = vec![3];
    assert_eq!(
        g.discard_for_cost(0, text),
        None,
        "no Proft on the battlefield"
    );
}

#[test]
fn attack_restrictions_and_granted_ward() {
    let db = db();
    let d = prep_db(&db, &["Forest", "Chief Warg's Company", "Super Strength"]);
    // Chief Warg's Company can't attack until there are two other Wolves (its upkeep tokens).
    let mut g = game(&[&d, &d]);
    let chief = put(&mut g, 0, 1);
    assert!(!g.can_attack(g.idx(chief).unwrap()));
    g.phase_triggers(0, Phase::Upkeep);
    assert!(!g.can_attack(g.idx(chief).unwrap()), "one Wolf");
    g.phase_triggers(0, Phase::Upkeep);
    assert!(g.can_attack(g.idx(chief).unwrap()), "two Wolves");
    // Super Strength: enchanted creature gets +4/+4 and has ward {1}.
    let ss = g.enter_card(0, 2, 0, false).unwrap();
    g.perms[ss].attached = Some(chief);
    g.sba();
    assert_eq!(perm(&g, chief).p, 9);
    assert_eq!(perm(&g, chief).ward, 1);
}

// ------------------------------------------------------------ mechanisms: transform, turns,
// other zones, cost modifiers, rule-changing statics, characteristics

fn untap_all(g: &mut Game) {
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
}

#[test]
fn transforming_cards_turn_into_their_back_face() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Bruce Banner",
            "King T'Challa",
            "Jennifer Walters",
            "Lightning Strike",
            "Forest",
            "Plains",
            "Island",
        ],
    );
    let mut g = game(&[&d, &d]);
    // ({2}{R}{R}{G}{G} and {4}{W}{U}: the colours are paid as such.)
    lands(&mut g, 0, 4, 'R');
    lands(&mut g, 0, 2, 'G');
    let bruce = put(&mut g, 0, 1);
    // Only the front face is cast.
    g.players[0].hand.push(1);
    let back = CastOpts {
        back: true,
        ..Default::default()
    };
    assert!(g.cast_cost(0, Src::Hand(0), back).is_none());
    g.players[0].hand.clear();
    let k = ability(&d, 1, "transform");
    assert!(g.activate(0, bruce, k));
    let x = perm(&g, bruce);
    assert!(x.transformed);
    assert_eq!((x.p, x.t), (8, 8), "The Incredible Hulk is an 8/8");
    assert!(x.has(TRAMPLE) && x.has(REACH));
    // The Hulk's own abilities: enrage puts a +1/+1 counter on him.
    let i = g.idx(bruce).unwrap();
    g.damage_perm(i, 1, false);
    g.run_pending();
    assert_eq!(perm(&g, bruce).counters, 1);
    // Black Panther: double strike, and all damage to him is prevented.
    untap_all(&mut g);
    lands(&mut g, 0, 1, 'W');
    lands(&mut g, 0, 1, 'U');
    let tc = put(&mut g, 0, 2);
    let k = ability(&d, 2, "transform");
    assert!(g.activate(0, tc, k));
    let i = g.idx(tc).unwrap();
    assert!(g.perms[i].has(DOUBLE_STRIKE));
    g.damage_perm(i, 5, false);
    g.sba();
    assert_eq!(
        perm(&g, tc).damage,
        0,
        "damage to Black Panther is prevented"
    );
    // Jennifer Walters: her controller's opponents can't cast spells during their turn.
    put(&mut g, 0, 3);
    lands(&mut g, 1, 2, 'R');
    g.players[1].hand.push(4);
    g.active = 0;
    assert!(g.cast_cost(1, Src::Hand(0), CastOpts::default()).is_none());
    g.active = 1;
    assert!(g.cast_cost(1, Src::Hand(0), CastOpts::default()).is_some());
}

#[test]
fn extra_turns_and_ending_the_turn() {
    let db = db();
    let mut cards: Vec<Card> = ["Island", "Kang the Conqueror", "Time Stop"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "",
        Some(("5", "5")),
    ));
    let d = prep(&cards);
    // Kang's power-up: an extra turn after this one, in which power-ups can't be activated.
    let mut g = game(&[&d, &d]);
    let kang = put(&mut g, 0, 1);
    let k = ability(&d, 1, "extra turn");
    fire_card(&mut g, 1, k, Some(kang));
    assert_eq!(g.players[0].extra_turns, 1);
    let library = g.players[0].library.len();
    g.take_turns(0, false);
    assert_eq!(
        g.players[0].library.len(),
        library - 2,
        "two turns, two draws"
    );
    assert_eq!(g.players[0].extra_turns, 0);
    let i = g.idx(kang).unwrap();
    g.perms[i].powered = false;
    g.players[0].no_powerups = true;
    assert!(g.activation_cost(0, i, k).is_none());
    // Time Stop in answer to a lethal attack: the turn ends, no damage is dealt.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 3);
    lands(&mut g, 1, 6, 'U');
    g.players[1].hand.push(2);
    g.players[1].life = 4;
    g.active = 0;
    g.combat(0);
    assert!(g.end_turn, "Time Stop ended the turn");
    assert_eq!(g.players[1].life, 4);
    assert!(g.players[1].hand.is_empty());
}

#[test]
fn free_casts_and_casting_from_other_zones() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Island",
            "Omniscience",
            "Omnipresence",
            "Tolarian Terror",
            "Helpful Hunter",
            "Muldrotha, the Gravetide",
            "Gleaming Barrier",
            "Mole Man, Moloid Master",
            "Thor, God of Thunder",
            "Lightning Strike",
            "Tinybones, Bauble Burglar",
            "Mountain",
            "Jessica Jones, Private Eye",
            "Plains",
        ],
    );
    // Omniscience: spells from hand are free.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    g.players[0].hand.push(3);
    assert_eq!(
        g.cast_cost(0, Src::Hand(0), CastOpts::default())
            .unwrap()
            .total(),
        0
    );
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.perms.iter().any(|x| x.card == Some((0, 3))));
    // Omnipresence: free up to the number of creatures you control.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 2);
    put(&mut g, 0, 6);
    put(&mut g, 0, 6);
    g.players[0].hand = vec![4, 3];
    let cost = |g: &Game, h: usize| {
        g.cast_cost(0, Src::Hand(h), CastOpts::default())
            .unwrap()
            .total()
    };
    assert_eq!(cost(&g, 0), 0, "Helpful Hunter (MV 2) with two creatures");
    assert_eq!(cost(&g, 1), 7, "Tolarian Terror (MV 7) isn't free");
    // Muldrotha: one permanent of each type from the graveyard on your turn.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 8, 'W');
    put(&mut g, 0, 5);
    g.active = 0;
    g.players[0].graveyard = vec![4, 4, 6];
    assert!(g.cast(0, Src::Graveyard(0), CastOpts::default()));
    assert!(
        g.cast_cost(0, Src::Graveyard(0), CastOpts::default())
            .is_none(),
        "a second creature can't come from the graveyard this turn"
    );
    assert!(
        g.cast(0, Src::Graveyard(1), CastOpts::default()),
        "Gleaming Barrier is an artifact too: it uses the artifact type"
    );
    g.players[0].graveyard = vec![4];
    g.players[0].gy_types_used = 0;
    g.active = 1;
    assert!(
        g.cast_cost(0, Src::Graveyard(0), CastOpts::default())
            .is_none()
    );
    // Mole Man: a land from the graveyard.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 7);
    g.active = 0;
    g.players[0].graveyard = vec![0];
    ai::main_phase(&mut g, 0, false);
    assert!(g.players[0].graveyard.is_empty());
    assert!(g.perms.iter().any(|x| x.card == Some((0, 0))));
    // Thor: an instant from the graveyard to exile, playable until the end of the next turn.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    g.players[0].graveyard = vec![9];
    g.active = 0;
    put(&mut g, 0, 8);
    assert_eq!(g.players[0].playable.len(), 1);
    assert!(g.players[0].graveyard.is_empty());
    assert!(g.cast(0, Src::Exile(0), CastOpts::default()));
    assert!(g.players[0].playable.is_empty());
    assert!(g.players[0].graveyard.contains(&9));
    // Tinybones: an opponent's discarded card is stashed, castable on our turn with any
    // mana; it stays its owner's card.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'U');
    put(&mut g, 0, 10);
    g.players[1].hand = vec![9];
    g.discard(1);
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(g.players[0].playable.len(), 1);
    g.active = 1;
    assert!(g.cast_cost(0, Src::Exile(0), CastOpts::default()).is_none());
    g.active = 0;
    assert_eq!(
        g.cast_cost(0, Src::Exile(0), CastOpts::default()),
        Some(Mana::generic(2)),
        "any type of mana: Islands pay for Lightning Strike"
    );
    assert!(g.cast(0, Src::Exile(0), CastOpts::default()));
    assert!(g.players[1].graveyard.contains(&9), "back to its owner");
    // Jessica Jones: exile the top X (her power) cards, playable this turn only.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let jj = put(&mut g, 0, 12);
    let k = ability(&d, 12, "exile the top");
    assert!(g.activate(0, jj, k));
    assert_eq!(g.players[0].playable.len(), 2);
    assert_eq!(perm(&g, jj).stun, 1);
    g.cleanup(0);
    assert!(g.players[0].playable.is_empty(), "only this turn");
}

#[test]
fn cost_taxes_and_reductions() {
    let db = db();
    let mut cards: Vec<Card> = [
        "Island",
        "Thalia, the Survivor",
        "Lightning Strike",
        "Tolarian Terror",
        "The Scarlet Witch",
        "Arcane Epiphany",
        "Radagast of Rhosgobel",
        "Cantankerous Keepers",
        "Propaganda",
    ]
    .iter()
    .map(|n| db.get(n).unwrap().clone())
    .collect();
    cards.push(card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))));
    let d = prep(&cards);
    let cost = |g: &Game, p: usize| {
        g.cast_cost(p, Src::Hand(0), CastOpts::default())
            .unwrap()
            .total()
    };
    // Thalia, the Survivor: opponents' noncreature spells cost {1} more.
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 1);
    g.players[0].hand = vec![2];
    assert_eq!(cost(&g, 0), 3);
    g.players[0].hand = vec![9];
    assert_eq!(cost(&g, 0), 1, "creature spells aren't taxed");
    g.players[1].hand = vec![2];
    assert_eq!(cost(&g, 1), 2, "not her controller's spells");
    // Tolarian Terror: {1} less per instant and sorcery card in your graveyard.
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![3];
    g.players[0].graveyard = vec![2, 2, 2, 9];
    assert_eq!(cost(&g, 0), 4);
    // The Scarlet Witch: instants and sorceries of mana value 4+ cost {X} less (her power).
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 4);
    g.players[0].hand = vec![5];
    assert_eq!(cost(&g, 0), 3, "Arcane Epiphany 5 - 2");
    g.players[0].hand = vec![2];
    assert_eq!(cost(&g, 0), 2, "Lightning Strike is under mana value 4");
    // Radagast: the first creature spell each turn costs {2} less (and he's a Wizard, so
    // Arcane Epiphany costs {1} less).
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 6);
    g.players[0].hand = vec![3];
    assert_eq!(cost(&g, 0), 5);
    g.players[0].creature_spells_turn = 1;
    assert_eq!(cost(&g, 0), 7);
    g.players[0].hand = vec![5];
    assert_eq!(cost(&g, 0), 4);
    // Cantankerous Keepers: affinity for Elves.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 9);
    put(&mut g, 0, 9);
    g.players[0].hand = vec![7];
    assert_eq!(cost(&g, 0), 4);
    // Propaganda: each attacker costs {2}; what can't be paid for doesn't attack.
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 8);
    put(&mut g, 0, 9);
    put(&mut g, 0, 9);
    lands(&mut g, 0, 2, 'U');
    g.players[1].life = 1;
    g.active = 0;
    g.combat(0);
    assert!(g.players[1].life <= 0, "one Elf paid for and connected");
    let attacked = g.perms.iter().filter(|x| x.attacked_turn).count();
    assert_eq!(attacked, 1, "only one attacker could be paid for");
    assert!(
        g.perms
            .iter()
            .filter(|x| x.is(T_LAND) && x.ctrl == 0)
            .all(|x| x.tapped)
    );
}

#[test]
fn rule_changing_statics() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Island",
            "Karn, Argent Defender",
            "Helpful Hunter",
            "Ghalta the Immovable",
            "Gleaming Barrier",
            "Loot, the Anomaly",
            "Sorcerous Spyglass",
            "Bruce Banner",
        ],
    );
    // Karn: creatures entering trigger nothing.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    assert!(g.players[0].hand.is_empty(), "Helpful Hunter drew nothing");
    // Ghalta: defenders attack and toughness assigns the damage.
    let mut g = game(&[&d, &d]);
    let wall = put(&mut g, 0, 4);
    let i = g.idx(wall).unwrap();
    assert!(!g.can_attack(i));
    put(&mut g, 0, 3);
    let i = g.idx(wall).unwrap();
    assert!(g.can_attack(i));
    assert_eq!(g.combat_power(&g.perms[i].clone()), 4);
    // Loot: negative power deals damage as though it were positive.
    let loot = put(&mut g, 1, 5);
    let i = g.idx(loot).unwrap();
    assert_eq!(g.perms[i].p, -2);
    assert_eq!(g.combat_power(&g.perms[i].clone()), 2);
    // Sorcerous Spyglass names Bruce Banner: his activated abilities stop. (On his
    // controller's turn: the transform is activated only as a sorcery.)
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 1, 6, 'U');
    let bruce = put(&mut g, 1, 7);
    let i = g.idx(bruce).unwrap();
    let k = ability_of(&g, bruce, |a| a.text.contains("transform"));
    assert!(g.activation_cost(1, i, k).is_some());
    let glass = put(&mut g, 0, 6);
    assert_eq!(perm(&g, glass).named, Some((1, 7)));
    let i = g.idx(bruce).unwrap();
    assert!(g.activation_cost(1, i, k).is_none());
}

#[test]
fn characteristic_changes_and_odd_effects() {
    let db = db();
    let mut cards: Vec<Card> = [
        "Island",
        "Eaten by Piranhas",
        "Puppet Crafting",
        "Sower of Chaos",
        "Knight of Grace",
        "Bilbo's Deadly Slice",
        "The Sentry, Golden Guardian",
        "Wishclaw Talisman",
        "Undying Malice",
        "Gandalf, Wandering Wizard",
        "Ajani Resolute",
        "Garruk, Veiled Butcher",
        "Chandra, Chill of Compliance",
    ]
    .iter()
    .map(|n| db.get(n).unwrap().clone())
    .collect();
    cards.push(card(
        "Drake",
        "{2}{U}",
        "Creature — Drake",
        "Flying",
        Some(("3", "3")),
    ));
    cards.push(card("Relic", "{1}", "Artifact", "", None));
    let d = prep(&cards);
    const DRAKE: u16 = 13;
    const RELIC: u16 = 14;
    // Eaten by Piranhas: a 1/1 with no abilities that can still attack and block.
    let mut g = game(&[&d, &d]);
    let drake = put(&mut g, 1, DRAKE);
    let i = g.enter_card(0, 1, 0, false).unwrap();
    g.perms[i].attached = Some(drake);
    g.recalc();
    let x = perm(&g, drake);
    assert_eq!((x.p, x.t), (1, 1));
    assert!(!x.has(FLYING) && x.blank && !x.locked);
    // Puppet Crafting: an artifact becomes a 5/5 creature.
    let relic = put(&mut g, 0, RELIC);
    let i = g.enter_card(0, 2, 0, false).unwrap();
    g.perms[i].attached = Some(relic);
    g.recalc();
    let x = perm(&g, relic);
    assert!(x.is_creature() && (x.p, x.t) == (5, 5));
    // Sower of Chaos: target creature can't block this turn.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let sower = put(&mut g, 0, 3);
    let blocker = put(&mut g, 1, DRAKE);
    let k = ability(&d, 3, "can't block");
    fire_card(&mut g, 3, k, Some(sower));
    let (b, a) = (g.idx(blocker).unwrap(), g.idx(sower).unwrap());
    assert!(!g.can_block(b, a));
    // Knight of Grace: hexproof from black.
    let mut g = game(&[&d, &d]);
    let knight = put(&mut g, 1, 4);
    fire_card(&mut g, 5, 0, None);
    assert!(g.idx(knight).is_some(), "black removal can't target it");
    let drake = put(&mut g, 1, DRAKE);
    fire_card(&mut g, 5, 0, None);
    assert!(g.idx(drake).is_none());
    // The Sentry: an opponent gets The Void, a 5/5 flying indestructible token.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 6);
    let void = g
        .perms
        .iter()
        .find(|x| x.ctrl == 1 && x.is_token())
        .unwrap();
    assert_eq!((void.p, void.t), (5, 5));
    assert!(void.has(FLYING) && void.has(INDESTRUCTIBLE));
    // Wishclaw Talisman: after the search, an opponent gains control of it.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'U');
    g.active = 0;
    let claw = put(&mut g, 0, 7);
    let k = ability(&d, 7, "search");
    assert!(g.activate(0, claw, k));
    assert_eq!(perm(&g, claw).ctrl, 1);
    // Undying Malice: the creature comes back tapped with a +1/+1 counter.
    let mut g = game(&[&d, &d]);
    let drake = put(&mut g, 0, DRAKE);
    fire_card(&mut g, 8, 0, None);
    let i = g.idx(drake).unwrap();
    g.destroy(i);
    g.run_pending();
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, DRAKE)))
        .expect("returned");
    assert!(back.tapped && back.counters == 1);
    // Gandalf, Wandering Wizard: shuffled into his owner's library, three cards drawn.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'U');
    let gandalf = put(&mut g, 0, 9);
    let library = g.players[0].library.len();
    let k = ability(&d, 9, "shuffles");
    assert!(g.activate(0, gandalf, k));
    assert!(g.idx(gandalf).is_none());
    assert_eq!(g.players[0].hand.len(), 3);
    assert_eq!(g.players[0].library.len(), library - 2);
    // Ajani Resolute's emblem: creatures you control get +2/+2, new ones too.
    let mut g = game(&[&d, &d]);
    let ajani = put(&mut g, 0, 10);
    let k = ability(&d, 10, "emblem");
    fire_card(&mut g, 10, k, Some(ajani));
    let drake = put(&mut g, 0, DRAKE);
    assert_eq!(perm(&g, drake).p, 5);
    assert_eq!(g.players[0].emblems.len(), 1);
    // Chandra's emblem: whenever you cast a spell, draw a card.
    let chandra = put(&mut g, 0, 12);
    let k = ability(&d, 12, "emblem");
    fire_card(&mut g, 12, k, Some(chandra));
    lands(&mut g, 0, 1, 'U');
    g.players[0].hand = vec![RELIC];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 1, "the emblem drew a card");
    // Garruk: -4/-1 until Garruk's controller's next turn.
    let mut g = game(&[&d, &d]);
    let garruk = put(&mut g, 0, 11);
    let drake = put(&mut g, 1, DRAKE);
    let k = ability(&d, 11, "-4/-1");
    fire_card(&mut g, 11, k, Some(garruk));
    assert_eq!(perm(&g, drake).p, -1);
    g.cleanup(0);
    g.recalc();
    assert_eq!(perm(&g, drake).p, -1, "still during the opponent's turn");
    // (Garruk goes, so the turn doesn't use him again.)
    let i = g.idx(garruk).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.take_turn(0, false);
    assert_eq!(perm(&g, drake).p, 3, "gone at our next turn");
}

#[test]
fn delayed_returns_and_aura_hosts() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Island",
            "Helpful Hunter",
            "S.H.I.E.L.D. Flying Car",
            "Puppet Crafting",
            "Gleaming Barrier",
            "Forest",
        ],
    );
    // S.H.I.E.L.D. Flying Car: the creature comes back at the beginning of the next end
    // step (and enters again: Helpful Hunter draws again).
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    let hand = g.players[0].hand.len();
    put(&mut g, 0, 2);
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 1))),
        "exiled until the end step"
    );
    assert_eq!(g.ext.delayed.len(), 1);
    g.take_turn(0, false);
    assert!(g.perms.iter().any(|x| x.card == Some((0, 1))));
    assert!(g.players[0].hand.len() >= hand + 1);
    // Puppet Crafting goes on one of our non-creature artifacts, not a creature.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'G');
    put(&mut g, 0, 1);
    let relic = put(&mut g, 0, 4);
    let i = g.idx(relic).unwrap();
    g.perms[i].types &= !T_CREATURE;
    g.players[0].hand = vec![3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let x = perm(&g, relic);
    assert!(x.is_creature() && (x.p, x.t) == (5, 5));
}

#[test]
fn mechanism_cards_play_whole_games() {
    let db = db();
    let names = [
        "Bruce Banner",
        "Jennifer Walters",
        "King T'Challa",
        "Monica Rambeau",
        "Tony Stark",
        "Kang the Conqueror",
        "Time Stop",
        "Omniscience",
        "Omnipresence",
        "Muldrotha, the Gravetide",
        "Thor, God of Thunder",
        "Tinybones, Bauble Burglar",
        "Mole Man, Moloid Master",
        "Thalia, the Survivor",
        "Propaganda",
        "Tolarian Terror",
        "The Scarlet Witch",
        "Radagast of Rhosgobel",
        "Herald of Eternal Dawn",
        "Karn, Argent Defender",
        "Ghalta the Immovable",
        "Loot, the Anomaly",
        "Sorcerous Spyglass",
        "Eaten by Piranhas",
        "Perfected Theory",
        "Puppet Crafting",
        "The Sentry, Golden Guardian",
        "Wishclaw Talisman",
        "Undying Malice",
        "Fblthp, Impossibly Lost",
        "Gandalf, Wandering Wizard",
        "Frenzied Goblin",
        "Sower of Chaos",
        "Ajani Resolute",
        "Chandra, Torch of Defiance",
        "Garruk, Veiled Butcher",
        "Jessica Jones, Private Eye",
        "Inside Information",
        "Soulstone Sanctuary",
        "S.H.I.E.L.D. Flying Car",
    ];
    let mut deck = crate::deck::Deck::new("mechanisms");
    for n in names {
        deck.add(n, 1);
    }
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        deck.add(land, 8);
    }
    let me = Prepared::new(&deck, &db);
    assert_eq!(me.library.len(), names.len() + 40);
    let opp = league_decks(&db);
    let rules = Rules::default();
    let mut rng = Rng::new(21);
    for k in 0..40 {
        let mut table: Vec<&Prepared> = vec![&opp[0], &opp[1], &opp[2]];
        table.insert(k % 4, &me);
        let w = play_game(&table, &rules, &mut rng);
        assert!(w < 4 || w == super::NO_WINNER);
    }
}

#[test]
fn free_spells_from_the_top_of_libraries() {
    let db = db();
    let d = prep_db(&db, &["Island", "Etali, Primal Storm", "Helpful Hunter"]);
    // Etali: the top card of each player's library, cast free: the opponent's creature is
    // ours to control, still theirs to own; a land just stays exiled.
    let mut g = game(&[&d, &d]);
    let etali = put(&mut g, 0, 1);
    g.players[1].library.push(2);
    let k = ability(&d, 1, "each player's library");
    fire_card(&mut g, 1, k, Some(etali));
    let hunter = g
        .perms
        .iter()
        .find(|x| x.card == Some((1, 2)))
        .expect("cast from Opp's library");
    assert_eq!((hunter.ctrl, hunter.owner), (0, 1));
    assert_eq!(g.players[0].exile.len(), 1, "our Island stays exiled");
}

#[test]
fn copies_go_on_the_right_permanent() {
    let db = db();
    let mut cards: Vec<Card> = ["Island", "Secret Invasion", "Shuri, Wakandan Inventor"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card(
        "Drake",
        "{2}{U}",
        "Creature — Drake",
        "Flying",
        Some(("2", "2")),
    ));
    cards.push(card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "Trample",
        Some(("5", "5")),
    ));
    cards.push(card("Relic", "{1}", "Artifact", "", None));
    cards.push(card(
        "Golem",
        "{3}",
        "Artifact Creature — Golem",
        "",
        Some(("3", "3")),
    ));
    let d = prep(&cards);
    // Secret Invasion: the opponent's Giant is exiled and our enchanted Drake becomes a copy
    // of it (not the Aura).
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    let drake = put(&mut g, 0, 3);
    let giant = put(&mut g, 1, 4);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(giant).is_none(), "exiled until the Aura leaves");
    let x = perm(&g, drake);
    assert_eq!((x.p, x.t), (5, 5));
    assert!(x.has(TRAMPLE));
    // Shuri: our least valuable artifact becomes a copy of the best other one this turn.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'U');
    let shuri = put(&mut g, 0, 2);
    let relic = put(&mut g, 0, 5);
    put(&mut g, 0, 6);
    let k = ability(&d, 2, "becomes a copy");
    assert!(g.activate(0, shuri, k));
    let x = perm(&g, relic);
    assert!(x.is_creature() && (x.p, x.t) == (3, 3));
    g.cleanup(0);
    g.recalc();
    assert!(!perm(&g, relic).is_creature(), "until end of turn");
}

/// CR 707.2: "becomes a copy" takes every copiable value of the original (name, types,
/// abilities, P/T), not only its body, and ends when the effect says (CR 707.9b exceptions).
/// Secret Invasion: the enchanted creature is the exiled creature, named and with its
/// abilities, until the Aura leaves; then it is itself again and the exiled card comes back.
#[test]
fn secret_invasion_copies_the_whole_creature_until_the_aura_leaves() {
    let db = db();
    let mut cards: Vec<Card> = ["Island", "Secret Invasion"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card("Drake", "{2}{U}", "Creature — Drake", "Flying", Some(("2", "2"))));
    cards.push(card(
        "Giant",
        "{4}{G}",
        "Creature — Giant Warrior",
        "Trample\nWhenever this creature attacks, draw a card.",
        Some(("5", "5")),
    ));
    let d = prep(&cards);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    let drake = put(&mut g, 0, 2);
    let giant = put(&mut g, 1, 3);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(giant).is_none());
    let x = perm(&g, drake);
    assert_eq!(g.card(x.card.unwrap()).name, "Giant", "it has the Giant's name");
    assert!(x.subtypes.iter().any(|s| s == "warrior") && !x.has(FLYING));
    assert!(g.abilities_of(x).iter().any(|a| a.text.contains("draw a card")), "and its abilities");
    // The Aura leaves: the Drake is a Drake again and the Giant returns to its owner.
    let i = g.perms.iter().position(|p| p.subtypes.iter().any(|s| s == "aura")).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    g.sba();
    let x = perm(&g, drake);
    assert_eq!(g.card(x.card.unwrap()).name, "Drake");
    assert!(x.has(FLYING) && (x.p, x.t) == (2, 2));
    assert!(g.abilities_of(x).iter().all(|a| !a.text.contains("draw a card")));
    assert!(g.perms.iter().any(|p| p.ctrl == 1 && p.base_p == 5), "the Giant is back");
}

/// Shuri: the artifact becomes a copy "except it isn't legendary" (so no legend rule with
/// the original) until end of turn, then it is itself again.
#[test]
fn shuri_makes_a_nonlegendary_copy_for_the_turn() {
    let db = db();
    let mut cards: Vec<Card> = ["Island", "Shuri, Wakandan Inventor"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card("Relic", "{1}", "Artifact", "", None));
    cards.push(card(
        "Crown",
        "{4}",
        "Legendary Artifact",
        "{T}: Draw a card.",
        None,
    ));
    let d = prep(&cards);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'U');
    let shuri = put(&mut g, 0, 1);
    let relic = put(&mut g, 0, 2);
    let crown = put(&mut g, 0, 3);
    let k = ability(&d, 1, "becomes a copy");
    assert!(g.activate(0, shuri, k));
    g.sba();
    assert!(g.idx(crown).is_some(), "the copy isn't legendary: no legend rule");
    let x = perm(&g, relic);
    assert_eq!(g.card(x.card.unwrap()).name, "Crown");
    assert!(!x.is(T_LEGENDARY));
    assert!(g.abilities_of(x).iter().any(|a| a.text.contains("draw a card")));
    g.cleanup(0);
    g.recalc();
    let x = perm(&g, relic);
    assert_eq!(g.card(x.card.unwrap()).name, "Relic", "until end of turn");
    assert!(g.abilities_of(x).is_empty());
}

/// Taskmaster: a copy of the target "except his name is Taskmaster, Mercenary Mimic and he's
/// a legendary Human Mercenary Villain creature": the copied abilities, his own name for
/// the legend rule, and the listed types replace the creature types.
#[test]
fn taskmaster_has_the_copied_abilities_but_keeps_his_name() {
    let db = db();
    let d = prep(&[
        db.get("Taskmaster, Mercenary Mimic").unwrap().clone(),
        card(
            "Sphinx",
            "{4}{U}",
            "Creature — Sphinx",
            "Flying\nWhenever this creature attacks, draw a card.",
            Some(("6", "6")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let task = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    let k = ability(&d, 0, "becomes a copy");
    fire(&mut g, task, k);
    let x = perm(&g, task);
    assert!(g.abilities_of(x).iter().any(|a| a.text.contains("draw a card")));
    assert!(x.is(T_LEGENDARY));
    assert!(x.subtypes.iter().any(|s| s == "mercenary") && !x.subtypes.iter().any(|s| s == "sphinx"));
    // A second, real Taskmaster would meet the legend rule with him: his name is his own.
    let other = put(&mut g, 0, 0);
    g.sba();
    assert!(g.idx(task).is_none() || g.idx(other).is_none(), "legend rule by his own name");
}

/// CR 707.10: a copy of a spell copies the choices made as it was cast - its X and whether
/// it was kicked (Thousand-Year Storm, Fin Fang Foom, Loki, Pyromancer's Goggles).
#[test]
fn spell_copies_keep_x_and_kicker() {
    let db = db();
    let mut cards: Vec<Card> = ["Thousand-Year Storm", "Burst Lightning", "Mountain"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card("Knight", "{3}{W}", "Creature — Knight", "", Some(("4", "4"))));
    cards.push(card(
        "Blaze",
        "{X}{R}",
        "Instant",
        "Blaze deals X damage to target player.",
        None,
    ));
    let d = prep(&cards);
    // Kicked Burst Lightning, copied once: two 4-damage instances kill both 4/4 Knights.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    lands(&mut g, 0, 5, 'R');
    let k1 = put(&mut g, 1, 3);
    let k2 = put(&mut g, 1, 3);
    g.players[0].inst_sorc_this_turn = 1;
    g.players[0].hand = vec![1];
    let kicked = CastOpts {
        kicker: true,
        ..Default::default()
    };
    assert!(g.cast(0, Src::Hand(0), kicked));
    g.sba();
    assert!(g.idx(k1).is_none() && g.idx(k2).is_none(), "the copy is kicked too");
    // Blaze with X = 3, copied once: 6 damage, not 3.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    lands(&mut g, 0, 4, 'R');
    g.players[0].inst_sorc_this_turn = 1;
    g.players[0].hand = vec![4];
    let x3 = CastOpts {
        x: Some(3),
        ..Default::default()
    };
    assert!(g.cast(0, Src::Hand(0), x3));
    assert_eq!(g.players[1].life, 24, "the copy's X is 3 too");
}

#[test]
fn more_rule_statics_and_turn_cost_changes() {
    let db = db();
    let mut cards: Vec<Card> = [
        "Island",
        "Authority of the Consuls",
        "Yoshimaru, Beloved Companion",
        "Head of the Hunt",
        "World War Hulk",
        "Armor Wars",
        "Lightning Strike",
    ]
    .iter()
    .map(|n| db.get(n).unwrap().clone())
    .collect();
    cards.push(card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "",
        Some(("5", "5")),
    ));
    cards.push(card("Relic", "{3}", "Artifact", "", None));
    let d = prep(&cards);
    const GIANT: u16 = 7;
    const RELIC: u16 = 8;
    let mut g = game(&[&d, &d]);
    // Authority of the Consuls: an opponent's creature enters tapped, ours doesn't.
    put(&mut g, 0, 1);
    let theirs = put(&mut g, 1, GIANT);
    let ours = put(&mut g, 0, GIANT);
    assert!(perm(&g, theirs).tapped && !perm(&g, ours).tapped);
    // Yoshimaru: one more +1/+1 counter.
    put(&mut g, 0, 2);
    let i = g.idx(ours).unwrap();
    g.add_counters(i, 1);
    assert_eq!(perm(&g, ours).counters, 2);
    // Head of the Hunt: an opponent's creature that would die is exiled.
    put(&mut g, 0, 3);
    let i = g.idx(theirs).unwrap();
    g.destroy(i);
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(g.players[1].exile, vec![GIANT]);
    // World War Hulk I: the next red or green creature spell this turn is free.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let hulk = put(&mut g, 0, 4);
    let k = ability(&d, 4, "without paying");
    fire_card(&mut g, 4, k, Some(hulk));
    g.players[0].hand = vec![GIANT, GIANT];
    let cost = |g: &Game, h: usize| {
        g.cast_cost(0, Src::Hand(h), CastOpts::default())
            .unwrap()
            .total()
    };
    assert_eq!(cost(&g, 0), 0);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(cost(&g, 0), 5, "only the next one");
    // Armor Wars II: artifact spells cost {1} less this turn.
    let saga = put(&mut g, 0, 5);
    let k = ability(&d, 5, "this turn cost");
    fire_card(&mut g, 5, k, Some(saga));
    g.players[0].hand = vec![RELIC, 6];
    assert_eq!(cost(&g, 0), 2);
    assert_eq!(cost(&g, 1), 2, "not other spells");
    g.take_turn(1, false);
    g.players[0].hand = vec![RELIC];
    assert_eq!(cost(&g, 0), 3, "only that turn");
}

#[test]
fn attack_modifiers_until_your_next_turn() {
    let db = db();
    let mut cards: Vec<Card> = ["Island", "Jace, Reality Sculptor", "Garruk, Curse Breaker"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "",
        Some(("5", "5")),
    ));
    let d = prep(&cards);
    // Jace: creatures attacking us get -5/-0 until our next turn.
    let mut g = game(&[&d, &d]);
    let jace = put(&mut g, 0, 1);
    let k = ability(&d, 1, "attacks you");
    fire_card(&mut g, 1, k, Some(jace));
    put(&mut g, 1, 3);
    g.players[0].life = 4;
    g.active = 1;
    g.combat(1);
    assert_eq!(g.players[0].life, 4, "the Giant hits for 0");
    // Garruk: our attackers get +2/+2 and trample until our next turn.
    let mut g = game(&[&d, &d]);
    let garruk = put(&mut g, 0, 2);
    let k = ability(&d, 2, "one or more creatures attack");
    fire_card(&mut g, 2, k, Some(garruk));
    put(&mut g, 0, 3);
    g.players[1].life = 7;
    g.active = 0;
    g.combat(0);
    assert!(g.players[1].life <= 0, "a 7/7 trampler");
}

#[test]
fn ramos_counters_pay_for_spells_once_each_turn() {
    let db = db();
    let d = prep_db(&db, &["Ramos, Dragon Engine"]);
    let mut g = game(&[&d, &d]);
    let ramos = put(&mut g, 0, 0);
    let ten = Mana::parse("{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}");
    assert!(!g.can_pay(0, &ten), "no counters, no mana");
    let i = g.idx(ramos).unwrap();
    g.perms[i].counters = 6;
    g.perms[i].tapped = true;
    assert!(
        g.can_pay(0, &ten),
        "five counters make ten mana, even while tapped"
    );
    assert!(g.pay(0, &ten));
    assert_eq!(perm(&g, ramos).counters, 1, "five counters removed");
    let i = g.idx(ramos).unwrap();
    g.perms[i].counters = 6;
    assert!(!g.can_pay(0, &Mana::parse("{W}")), "only once each turn");
}

#[test]
fn ronin_sacrifices_only_its_own_equipment() {
    let db = db();
    let mut cards = vec![db.get("Ronin, Shadow Stalker").unwrap().clone()];
    cards.push(card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    ));
    cards.push(card(
        "Blade",
        "{1}",
        "Artifact — Equipment",
        "Equipped creature gets +1/+0.\nEquip {1}",
        None,
    ));
    let d0 = prep(&cards);
    let d1 = prep(&[card(
        "Dragon",
        "{4}{R}{R}",
        "Creature — Dragon",
        "Flying",
        Some(("4", "4")),
    )]);
    let mut g = game(&[&d0, &d1]);
    let ronin = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    let dragon = put(&mut g, 1, 0);
    let i = g.idx(ronin).unwrap();
    let k = g
        .abilities_of(&g.perms[i])
        .iter()
        .position(|a| matches!(a.trig, Trig::Activated { tap: true, .. }))
        .unwrap();
    assert!(
        !g.activate(0, ronin, k),
        "no Equipment attached: the -4/-4 can't be paid for with the Bear"
    );
    assert!(g.idx(bear).is_some(), "the Bear isn't sacrificed");
    let blade = put(&mut g, 0, 2);
    let b = g.idx(blade).unwrap();
    g.perms[b].attached = Some(ronin);
    assert!(g.activate(0, ronin, k));
    g.run_pending();
    g.sba();
    assert!(
        g.idx(blade).is_none(),
        "the attached Equipment is sacrificed"
    );
    assert!(g.idx(bear).is_some(), "the Bear survives");
    assert!(g.idx(dragon).is_none(), "the 4/4 gets -4/-4");
}

// ------------------------------------------------------------ rules audit regressions

/// Real cards by name; "Plains", "Island", "Swamp", "Mountain" and "Forest" are basics.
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

/// The index of the first ability of permanent `id` whose text contains `what`.
fn ab_with(g: &Game, id: u32, what: &str) -> usize {
    let x = perm(g, id);
    g.abilities_of(x)
        .iter()
        .position(|a| a.text.contains(what))
        .unwrap_or_else(|| panic!("no ability with {:?}", what))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is(T_LAND) && x.tapped)
        .count()
}

#[test]
fn whenever_you_attack_triggers_once_per_combat() {
    let db = db();
    // Misty Mountains Raider: "whenever you attack, amass Goblins 2" - one attack, one Army
    // with two counters (it was amassed twice).
    let d = deck(&db, &["Misty Mountains Raider", "Agent 13, Sharon Carter"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.combat(0);
    assert!(g.players[0].attacked_this_turn);
    let army: Vec<&Perm> = g.perms.iter().filter(|x| x.tok == Tok::Army).collect();
    assert_eq!(army.len(), 1);
    assert_eq!(army[0].counters, 2, "amassed 2 once");
    // Agent 13: "whenever a creature you control attacks alone, investigate" - one Clue.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    g.combat(0);
    assert!(g.players[0].attacked_this_turn);
    let clues = g.perms.iter().filter(|x| x.tok == Tok::Clue).count();
    assert_eq!(clues, 1);
}

#[test]
fn activated_abilities_cost_their_colours() {
    let db = db();
    // The Mind Stone: "{5}{W}, {T}: Harness ~" needs white mana, and the Stone taps for
    // the cost, so its own {W} can't pay for it.
    let d = deck(&db, &["The Mind Stone", "Mountain", "Plains"]);
    let mut g = game(&[&d, &d]);
    let ms = put(&mut g, 0, 0);
    for _ in 0..6 {
        put(&mut g, 0, 1);
    }
    let k = ab_with(&g, ms, "harness");
    let cost = g.activation_cost(0, g.idx(ms).unwrap(), k).unwrap();
    assert_eq!((cost.generic, cost.pips), (5, [1, 0, 0, 0, 0]));
    assert!(!g.activate(0, ms, k), "six Mountains and the Stone itself");
    assert_eq!(tapped_lands(&g, 0), 0, "nothing was paid");
    assert!(!perm(&g, ms).tapped);
    put(&mut g, 0, 2);
    assert!(g.activate(0, ms, k));
    assert!(perm(&g, ms).powered && perm(&g, ms).tapped);
    assert_eq!(tapped_lands(&g, 0), 6, "{{5}}{{W}} from the lands");
}

#[test]
fn filter_lands_command_tower_and_conditional_lands() {
    let db = db();
    let mut d = deck(
        &db,
        &[
            "Command Tower",
            "Surveillance Room",
            "Baxter Building",
            "Gleaming Bastion",
            "Forest",
            "Misty Knight, Hero for Hire",
        ],
    );
    d.commanders = vec![(5, 1)];
    let mut g = game(&[&d, &d]);
    // Command Tower: the commander's colours (Misty Knight: red) only.
    let t = put(&mut g, 0, 0);
    assert!(g.can_pay(0, &Mana::parse("{R}")));
    assert!(!g.can_pay(0, &Mana::parse("{U}")));
    let i = g.idx(t).unwrap();
    g.perms[i].tapped = true;
    // Filters: {C} alone; "{1}, {T}: Add one mana of any color" isn't free fixing.
    let s = put(&mut g, 0, 1);
    assert!(g.can_pay(0, &Mana::parse("{1}")));
    assert!(!g.can_pay(0, &Mana::parse("{B}")));
    let i = g.idx(s).unwrap();
    g.perms[i].tapped = true;
    let b = put(&mut g, 0, 2);
    assert!(g.can_pay(0, &Mana::parse("{C}")));
    assert!(!g.can_pay(0, &Mana::parse("{G}")));
    let i = g.idx(b).unwrap();
    g.perms[i].tapped = true;
    // Gleaming Bastion: {W}/{U} the turn it entered or with a basic land.
    let gb = put(&mut g, 0, 3);
    assert!(g.can_pay(0, &Mana::parse("{W}")), "entered this turn");
    let i = g.idx(gb).unwrap();
    g.perms[i].entered_turn = false;
    assert!(
        !g.can_pay(0, &Mana::parse("{W}")),
        "a later turn, no basic land"
    );
    assert!(g.can_pay(0, &Mana::parse("{C}")));
    put(&mut g, 0, 4);
    assert!(g.can_pay(0, &Mana::parse("{W}")), "with a Forest");
    // A colourless commander: Command Tower makes nothing.
    let mut d2 = deck(&db, &["Command Tower", "Ultron Drone"]);
    d2.commanders = vec![(1, 1)];
    let mut g = game(&[&d2, &d2]);
    put(&mut g, 0, 0);
    assert!(!g.can_pay(0, &Mana::generic(1)));
}

#[test]
fn nobody_skips_the_first_draw_in_multiplayer() {
    assert!(!skips_first_draw(4, 1, 0));
    assert!(!skips_first_draw(3, 1, 0));
    assert!(skips_first_draw(2, 1, 0), "the two-player starting player");
    assert!(!skips_first_draw(2, 1, 1));
    assert!(!skips_first_draw(2, 2, 0));
}

#[test]
fn bifur_doubles_dwarf_triggers_with_an_enduring_story() {
    let db = db();
    let d = deck(&db, &["Bifur, Melodic Rider", "Ultron Drone"]);
    let counters = |g: &Game| -> i16 {
        g.perms
            .iter()
            .filter(|x| x.ctrl == 0)
            .map(|x| x.counters)
            .sum()
    };
    // Without an enduring story: Bifur's "when ~ enters, put a +1/+1 counter on target
    // creature" once.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    put(&mut g, 0, 0);
    assert!(!g.players[0].enduring_story);
    assert_eq!(counters(&g), 1);
    // Three artifacts: an enduring story, and the Dwarf's trigger happens twice.
    let mut g = game(&[&d, &d]);
    for _ in 0..3 {
        put(&mut g, 0, 1);
    }
    // (Not before a permanent with storied is there: ruling 2026-06-29.)
    assert!(!g.players[0].enduring_story);
    put(&mut g, 0, 0);
    assert!(g.players[0].enduring_story);
    assert_eq!(counters(&g), 2);
}

#[test]
fn dwalins_hone_counters_grant_power() {
    let db = db();
    let d = deck(&db, &["Dwalin, Weaponmaster", "Captain America's Shield"]);
    let mut g = game(&[&d, &d]);
    let shield = put(&mut g, 0, 1);
    let dwalin = put(&mut g, 0, 0);
    assert_eq!(perm(&g, shield).hone, 1, "a hone counter on each Equipment");
    let i = g.idx(shield).unwrap();
    g.perms[i].attached = Some(dwalin);
    g.recalc();
    let x = perm(&g, dwalin);
    assert_eq!((x.p, x.t), (3, 9), "2/1 +1/+0 (hone) +0/+8 (Shield)");
}

#[test]
fn an_additional_combat_phase_happens() {
    let db = db();
    // Aurelia: "whenever ~ attacks for the first time each turn, ... after this phase,
    // there is an additional combat phase" - she hits twice.
    let d = deck(&db, &["Aurelia, the Warleader", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![1; 30].into();
    put(&mut g, 0, 0);
    let life = g.players[1].life;
    g.take_turn(0, false);
    assert_eq!(life - g.players[1].life, 6);
}

#[test]
fn counts_read_from_the_game_not_typical_values() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Ramos, Dragon Engine",
            "Ultron Drone",
            "Lightning Strike",
            "Misty Knight, Hero for Hire",
            "Mountain",
            "Stature, Size Shifter",
            "Island",
        ],
    );
    // Ramos: a counter per colour of the spell (colourless: none).
    let mut g = game(&[&d, &d]);
    let r = put(&mut g, 0, 0);
    g.on_cast(0, &d.cards[1]);
    g.run_pending();
    assert_eq!(perm(&g, r).counters, 0);
    g.on_cast(0, &d.cards[2]);
    g.run_pending();
    assert_eq!(perm(&g, r).counters, 1);
    // Misty Knight: "draw a card for each card you've discarded this turn" - one.
    let mut g = game(&[&d, &d]);
    let mk = put(&mut g, 0, 3);
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![4];
    let k = ab_with(&g, mk, "discard a card");
    assert!(g.activate(0, mk, k));
    assert_eq!(g.players[0].hand.len(), 1);
    // Stature: power-up {X}{U}{U} pays X and puts X counters.
    let mut g = game(&[&d, &d]);
    let st = put(&mut g, 0, 5);
    let i = g.idx(st).unwrap();
    g.perms[i].entered_turn = false;
    lands(&mut g, 0, 2, 'U');
    let k = ab_with(&g, st, "put x");
    assert!(g.activation_cost(0, i, k).is_none(), "X = 0 does nothing");
    lands(&mut g, 0, 2, 'U');
    assert!(g.activate(0, st, k));
    assert_eq!(perm(&g, st).counters, 2);
    assert_eq!(tapped_lands(&g, 0), 4);
}

#[test]
fn balin_deals_the_cards_discarded() {
    let db = db();
    let d = deck(&db, &["Balin, Loremaster", "Ultron Drone", "Mountain"]);
    for (hand, dealt) in [(vec![2u16, 2, 2], 3), (vec![2u16], 0)] {
        let mut g = game(&[&d, &d]);
        for _ in 0..2 {
            put(&mut g, 0, 1);
        }
        g.players[0].hand = hand;
        let life = g.players[1].life;
        put(&mut g, 0, 0);
        assert!(g.players[0].enduring_story);
        assert_eq!(life - g.players[1].life, dealt);
    }
}

#[test]
fn connive_counts_only_nonland_discards() {
    let db = db();
    let d = deck(
        &db,
        &[
            "A.I.M. Scientists",
            "Island",
            "Ultron Drone",
            "Trickster's Stratagem",
        ],
    );
    // Draws an Island and discards it: no counter.
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![1; 10].into();
    let a = put(&mut g, 0, 0);
    assert_eq!(perm(&g, a).counters, 0);
    // Draws a Drone and discards it: a counter.
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![2; 10].into();
    let a = put(&mut g, 0, 0);
    assert_eq!(perm(&g, a).counters, 1);
    // "Up to one target creature you control connives" with no creature: no loot.
    let mut g = game(&[&d, &d]);
    let foe = put(&mut g, 1, 2);
    lands(&mut g, 0, 4, 'U');
    g.players[0].hand = vec![3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(foe).is_none());
    assert_eq!(
        (g.players[0].hand.len(), g.players[0].library.len()),
        (0, 30)
    );
}

#[test]
fn magnificent_end_cast_for_less_hits_a_tapped_creature() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Magnificent End",
            "Plains",
            "Ultron Drone",
            "Ramos, Dragon Engine",
        ],
    );
    let mut g = game(&[&d, &d]);
    let drone = put(&mut g, 1, 2);
    let ramos = put(&mut g, 1, 3);
    let i = g.idx(drone).unwrap();
    g.perms[i].tapped = true;
    lands(&mut g, 0, 2, 'W');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{{1}}{{W}}");
    assert!(g.idx(drone).is_none(), "the tapped creature");
    assert!(g.idx(ramos).is_some(), "not the untapped one");
}

#[test]
fn doc_samson_adds_one_counter_of_each_kind() {
    let db = db();
    let d = deck(&db, &["Doc Samson, Super Psychiatrist", "Ultron Drone"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let drone = put(&mut g, 0, 1);
    let i = g.idx(drone).unwrap();
    g.add_counters(i, 2);
    assert_eq!(perm(&g, drone).counters, 3);
    let i = g.idx(drone).unwrap();
    g.add_other_counters(i, 1);
    assert_eq!(perm(&g, drone).other_counters, 2);
    // Not on an opponent's permanent.
    let theirs = put(&mut g, 1, 1);
    let i = g.idx(theirs).unwrap();
    g.add_counters(i, 2);
    assert_eq!(perm(&g, theirs).counters, 2);
}

#[test]
fn robot_domination_sees_creature_cards_from_anywhere() {
    let db = db();
    let d = deck(&db, &["Robot Domination", "Ultron Drone", "Island"]);
    let mut g = game(&[&d, &d]);
    let rd = put(&mut g, 0, 0);
    let life = g.players[0].life;
    // A creature card discarded: draw, lose 1 life, a plan counter.
    g.put_discarded(0, 1);
    g.run_pending();
    assert_eq!(g.players[0].hand.len(), 1);
    assert_eq!(g.players[0].life, life - 1);
    assert_eq!(perm(&g, rd).other_counters, 1);
    // Milled: a land does nothing, a creature card does.
    g.players[0].library.push(2);
    g.mill(0, 1);
    g.run_pending();
    assert_eq!(perm(&g, rd).other_counters, 1);
    g.players[0].library.push(1);
    g.mill(0, 1);
    g.run_pending();
    assert_eq!(perm(&g, rd).other_counters, 2);
}

#[test]
fn the_masters_of_evil_tutors_a_plan_from_the_hand() {
    let db = db();
    let d = deck(
        &db,
        &[
            "The Masters of Evil",
            "Robot Domination",
            "Ultron Drone",
            "Swamp",
            "Mountain",
        ],
    );
    assert_eq!(d.cards[0].cycling, Some((2, "plan".to_string())));
    // On the battlefield the ability can't be used.
    let mut g = game(&[&d, &d]);
    let m = put(&mut g, 0, 0);
    lands(&mut g, 0, 3, 'B');
    let k = ab_with(&g, m, "search your library");
    assert!(g.activation_cost(0, g.idx(m).unwrap(), k).is_none());
    // From the hand: {1}{B}, the card itself, a Plan.
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![2, 1, 2, 2].into();
    g.players[0].hand = vec![0];
    lands(&mut g, 0, 2, 'R');
    assert!(!g.cycle(0, 0), "no black mana");
    lands(&mut g, 0, 1, 'B');
    assert!(g.cycle(0, 0));
    assert_eq!(g.players[0].hand, vec![1]);
    assert_eq!(g.players[0].graveyard, vec![0]);
}

#[test]
fn captain_americas_shield_taps_a_defending_players_creature() {
    let db = db();
    let d = deck(
        &db,
        &["Captain America's Shield", "Ultron Drone", "Red Hulk"],
    );
    let mut g = game(&[&d, &d, &d]);
    let att = put(&mut g, 0, 1);
    let shield = put(&mut g, 0, 0);
    let i = g.idx(shield).unwrap();
    g.perms[i].attached = Some(att);
    let small = put(&mut g, 1, 1);
    let hulk = put(&mut g, 2, 2);
    let i = g.idx(att).unwrap();
    g.perms[i].attacking = true;
    g.ext.attack_def = vec![(att, 1)];
    let snap = perm(&g, att).clone();
    g.emit_about(Ev::EachAttacker, 0, &snap);
    g.run_pending();
    assert!(perm(&g, small).tapped, "the defending player's creature");
    assert!(!perm(&g, hulk).tapped, "not another player's");
}

#[test]
fn desolation_of_smaugs_mana_is_only_for_dragons() {
    let db = db();
    let d = deck(&db, &["Desolation of Smaug", "Mountain", "Ultron Drone"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'R');
    g.players[0].hand = vec![0, 2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.players[0].pool, 0,
        "no mana left for anything but a Dragon"
    );
    assert_eq!(g.players[0].hand, vec![2]);
}

#[test]
fn spells_need_their_targets() {
    let db = db();
    let d = deck(&db, &["Helicarrier Strike", "Plains", "Ultron Drone"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![0];
    let foe = put(&mut g, 1, 2);
    assert!(
        !g.can_cast(0, Src::Hand(0), CastOpts::default()),
        "no attacking or blocking creature"
    );
    let i = g.idx(foe).unwrap();
    g.perms[i].attacking = true;
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()));
}

#[test]
fn tokens_keep_their_quoted_abilities() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Redcap Gutter-Dweller",
            "Ka-Zar of the Savage Land",
            "Forest",
        ],
    );
    let mut g = game(&[&d, &d]);
    // "Create two 1/1 black Rat creature tokens with 'This creature can't block.'"
    put(&mut g, 0, 0);
    let rats: Vec<&Perm> = g.perms.iter().filter(|x| x.tok == Tok::Creature).collect();
    assert_eq!(rats.len(), 2);
    assert!(rats.iter().all(|x| x.has(CANT_BLOCK)));
    // Zabu: legendary, and grows on landfall.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let zabu = |g: &Game| -> Vec<u32> {
        g.perms
            .iter()
            .filter(|x| x.tok == Tok::Creature && x.is(T_LEGENDARY))
            .map(|x| x.id)
            .collect()
    };
    let z = zabu(&g);
    assert_eq!(z.len(), 1);
    put(&mut g, 0, 2);
    assert_eq!(perm(&g, z[0]).counters, 1, "landfall");
    // A second Ka-Zar: the legend rule keeps one Zabu.
    put(&mut g, 0, 1);
    assert_eq!(zabu(&g).len(), 1);
}

#[test]
fn hawkeyes_arrows_cost_mana() {
    let db = db();
    let d = deck(&db, &["Hawkeye, Master Marksman", "Mountain"]);
    let mut g = game(&[&d, &d]);
    let h = put(&mut g, 0, 0);
    let life = g.players[1].life;
    let i = g.idx(h).unwrap();
    g.perms[i].tapped = true;
    g.emit(Ev::Tapped, 0, Some(h));
    g.run_pending();
    assert_eq!(g.players[1].life, life, "no mana: no arrows");
    lands(&mut g, 0, 1, 'R');
    g.emit(Ev::Tapped, 0, Some(h));
    g.run_pending();
    assert_eq!(tapped_lands(&g, 0), 1, "{{1}} paid for an arrow");
}

#[test]
fn enrage_triggers_once_per_combat_damage_step() {
    let db = db();
    let d = deck(&db, &["Red Hulk", "Ultron Drone"]);
    let mut g = game(&[&d, &d]);
    let hulk = put(&mut g, 0, 0);
    let a = put(&mut g, 1, 1);
    let b = put(&mut g, 1, 1);
    let at = vec![Attack {
        attacker: hulk,
        def: Def::Player(1),
        blockers: vec![a, b],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    g.run_pending();
    assert_eq!(
        perm(&g, hulk).counters,
        1,
        "dealt damage once (two blockers)"
    );
}

#[test]
fn lifelink_on_two_blockers_is_one_life_gain() {
    // Thanos (lifelink) double-blocked gains his life once: Drogskol Reaver draws one card.
    let db = db();
    let d = deck(
        &db,
        &["Thanos, the Mad Titan", "Ultron Drone", "Drogskol Reaver"],
    );
    let mut g = game(&[&d, &d]);
    let thanos = put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    let a = put(&mut g, 1, 1);
    let b = put(&mut g, 1, 1);
    let at = vec![Attack {
        attacker: thanos,
        def: Def::Player(1),
        blockers: vec![a, b],
        blocked: true,
    }];
    let hand = g.players[0].hand.len();
    let life = g.players[0].life;
    g.damage_step(0, &at, false);
    g.run_pending();
    assert_eq!(g.players[0].life, life + 4, "all four damage gained");
    assert_eq!(g.players[0].hand.len(), hand + 1, "one life gain, one card");
}

#[test]
fn two_piles_give_the_lesser_half_of_the_cards_looked_at() {
    // Riddles in the Dark: the top four cards in two piles, an opponent picks the pile we
    // get. Dragon, Bear, Bear, Forest: the split is Dragon against the rest or close to it,
    // and we never get both the Dragon and a Bear with nothing from cards five to eight.
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Riddles in the Dark").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    // (The top of the library is the end of the list.)
    g.players[0].library = vec![3, 3, 3, 3, 0, 2, 2, 3].into();
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    let pl = &g.players[0];
    assert_eq!(
        pl.library,
        vec![3, 3, 3, 3],
        "only the top four are touched"
    );
    let mut seen: Vec<u16> = pl.hand.iter().chain(pl.graveyard.iter()).copied().collect();
    seen.sort_unstable();
    assert_eq!(seen, vec![0, 1, 2, 2, 3], "the four cards and the spell");
    let worth = |c: &u16| ai::card_worth(&g, 0, &pl.cards[*c as usize]).max(0.1);
    let hand: f32 = pl.hand.iter().map(worth).sum();
    let gy: f32 = pl.graveyard.iter().filter(|c| **c != 1).map(worth).sum();
    assert!(!pl.hand.is_empty(), "a pile, not nothing");
    assert!(hand <= gy, "the opponent hands over the lesser pile");
}

#[test]
fn too_evil_to_stay_dead_taps_for_teamwork_to_reach_the_big_creature() {
    // Only a 7-mana Dragon in the graveyard: without teamwork there is no creature card of
    // mana value 4 or less to return, with it (an untapped 4/4) the Dragon comes back.
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Too Evil to Stay Dead").unwrap().clone(),
        card(
            "Knight",
            "{3}{W}",
            "Creature — Knight",
            "",
            Some(("4", "4")),
        ),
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
    lands(&mut g, 0, 3, 'B');
    g.players[0].graveyard = vec![3];
    g.players[0].hand = vec![1];
    ai::main_phase(&mut g, 0, false);
    assert_eq!(g.players[0].hand, vec![1], "not cast: no helper, no target");
    g.players[0].hand = vec![1];
    g.players[0].graveyard = vec![3];
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    let knight = put(&mut g, 0, 2);
    ai::main_phase(&mut g, 0, false);
    g.run_pending();
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 3))),
        "the Dragon is back"
    );
    assert!(
        perm(&g, knight).tapped,
        "the Knight was tapped for teamwork"
    );
}

#[test]
fn a_token_copy_of_our_legend_meets_the_legend_rule() {
    // Self-Reflection: a copy of Zetalpa and Zetalpa are two legends of one name - one
    // goes. The bot copies the plain Knight instead when it has one.
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Self-Reflection").unwrap().clone(),
        db.get("Zetalpa, Primal Dawn").unwrap().clone(),
        card(
            "Knight",
            "{3}{W}",
            "Creature — Knight",
            "",
            Some(("4", "4")),
        ),
    ]);
    let zetalpas = |g: &Game| {
        g.perms
            .iter()
            .filter(|x| x.ctrl == 0 && x.card == Some((0, 2)))
            .count()
    };
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'U');
    put(&mut g, 0, 2);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    g.sba();
    assert_eq!(zetalpas(&g), 1, "the legend rule leaves one Zetalpa");
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'U');
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    g.sba();
    assert_eq!(zetalpas(&g), 1);
    let knights = g.perms.iter().filter(|x| x.card == Some((0, 3))).count();
    assert_eq!(knights, 2, "the Knight is the one worth copying");
    // And the spell is worth casting for the Knight (it was rated a flat 0.5).
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'U');
    put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    g.run_pending();
    let knights = g.perms.iter().filter(|x| x.card == Some((0, 3))).count();
    assert_eq!(knights, 2, "cast for a second Knight");
}

#[test]
fn a_blink_prefers_a_new_arrival_to_exiling_the_same_card_again() {
    // The Mind Stone's blink: Web Up holding the opponents' best permanent only gives it
    // back and takes it again; Cloudblazer draws two more cards.
    let db = db();
    let d = prep(&[
        db.get("Web Up").unwrap().clone(),
        db.get("Cloudblazer").unwrap().clone(),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 2);
    put(&mut g, 1, 3);
    let web = put(&mut g, 0, 0);
    g.run_pending();
    assert!(
        !g.perms.iter().any(|x| x.card == Some((1, 2))),
        "Web Up took the Dragon"
    );
    let blazer = put(&mut g, 0, 1);
    let pick = ai::blink_choice_now(&g, 0, None, !T_LAND).map(|i| g.perms[i].id);
    assert_eq!(pick, Some(blazer), "not Web Up ({}) again", web);
    // With nothing caught (the Dragon's owner got it back some other way), Web Up is the
    // better blink again.
    let i = g.idx(web).unwrap();
    g.perms[i].holding.clear();
    put(&mut g, 1, 2);
    let pick = ai::blink_choice_now(&g, 0, None, !T_LAND).map(|i| g.perms[i].id);
    assert_eq!(pick, Some(web));
}

#[test]
fn a_protection_spell_answers_a_board_wipe() {
    // Fumigate against a player holding Undying Malice with a Swamp untapped: their Dragon
    // comes back. Thanos's odd-or-even is answered the same way, before the parity is known.
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Fumigate").unwrap().clone(),
        db.get("Undying Malice").unwrap().clone(),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        Card::basic_land("Swamp", 'B'),
        db.get("Thanos, the Mad Titan").unwrap().clone(),
    ]);
    let dragons = |g: &Game| g.perms.iter().filter(|x| x.card == Some((1, 3))).count();
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'W');
    lands(&mut g, 1, 1, 'B');
    put(&mut g, 1, 3);
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    g.sba();
    assert!(g.players[1].hand.is_empty(), "Undying Malice was cast");
    assert_eq!(dragons(&g), 1, "the Dragon died and came back");
    // Without the mana for it, the Dragon just dies.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'W');
    put(&mut g, 1, 3);
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    g.sba();
    assert_eq!((dragons(&g), g.players[1].hand.len()), (0, 1));
    // Thanos's power-up (the Dragon's mana value is 7: odd goes).
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'B');
    put(&mut g, 1, 3);
    let thanos = put(&mut g, 0, 5);
    g.players[1].hand = vec![2];
    let k = ability(&d, 5, "odd or even");
    fire_card(&mut g, 5, k, Some(thanos));
    g.run_pending();
    g.sba();
    assert!(g.players[1].hand.is_empty(), "answered before the parity");
    assert_eq!(dragons(&g), 1);
}

#[test]
fn nick_fury_uses_his_power_up() {
    // A commander's power-up that only builds isn't "saved for a real effect": with the
    // five colours to pay for it, Nick Fury powers up.
    let db = db();
    let d = deck(
        &db,
        &[
            "Nick Fury, Agent of S.H.I.E.L.D.",
            "Plains",
            "Island",
            "Swamp",
            "Mountain",
            "Forest",
        ],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 30].into();
    for k in 1..=5 {
        put(&mut g, 0, k);
    }
    let fury = put(&mut g, 0, 0);
    let i = g.idx(fury).unwrap();
    g.perms[i].commander = 1;
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    g.run_pending();
    assert_eq!(perm(&g, fury).counters, 2, "powered up");
}

/// Nick Fury's power-up: "If it's a double-faced card, you may transform it." Bruce Banner
/// found in the top seven enters as The Incredible Hulk.
#[test]
fn nick_fury_transforms_the_double_faced_hero_he_finds() {
    let db = db();
    let d = prep_db(&db, &["Nick Fury, Agent of S.H.I.E.L.D.", "Bruce Banner", "Plains"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![2, 2, 2, 1, 2, 2, 2].into();
    let fury = put(&mut g, 0, 0);
    let k = ability(&d, 0, "top seven");
    fire(&mut g, fury, k);
    let hulk = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("Bruce Banner is put onto the battlefield");
    assert!(hulk.transformed, "he transforms");
    assert_eq!((hulk.base_p, hulk.base_t), (8, 8));
}

#[test]
fn the_master_of_lake_town_mills_whoever_lost_life() {
    let db = db();
    let d = deck(&db, &["The Master of Lake-town", "Island"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.lose_life(1, 2);
    g.run_pending();
    assert_eq!(g.players[1].library.len(), 28, "that player, that many");
    assert_eq!(g.players[0].library.len(), 30);
}

#[test]
fn combat_damage_bookkeeping() {
    let d = prep(&[
        card(
            "Leech",
            "{1}{B}",
            "Creature — Bat",
            "Lifelink",
            Some(("3", "1")),
        ),
        card("Ox", "{3}{W}", "Creature — Ox", "", Some(("2", "6"))),
        card(
            "Sage",
            "{3}{U}",
            "Legendary Planeswalker — Sage",
            "+1: Draw a card.",
            None,
        ),
    ]);
    // Lifelink: damage a shield counter prevents gains nothing.
    let mut g = game(&[&d, &d, &d]);
    let leech = put(&mut g, 0, 0);
    let ox = put(&mut g, 1, 1);
    let i = g.idx(ox).unwrap();
    g.perms[i].shield = 1;
    let life = g.players[0].life;
    let at = vec![Attack {
        attacker: leech,
        def: Def::Player(1),
        blockers: vec![ox],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(g.players[0].life, life, "prevented: no life");
    // A planeswalker hit by a lifelinker: loyalty down, life up.
    let mut g = game(&[&d, &d, &d]);
    let leech = put(&mut g, 0, 0);
    let sage = put(&mut g, 1, 2);
    let (life, loyalty) = (g.players[0].life, perm(&g, sage).loyalty);
    let at = vec![Attack {
        attacker: leech,
        def: Def::Walker(sage),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(g.players[0].life, life + 3);
    assert_eq!(perm(&g, sage).loyalty, loyalty - 3);
    // Commander damage counts for the commander's owner, whoever controls it.
    let mut g = game(&[&d, &d, &d]);
    let cmd = put(&mut g, 0, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    g.perms[i].ctrl = 1;
    let at = vec![Attack {
        attacker: cmd,
        def: Def::Player(2),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(1, &at, false);
    assert_eq!(g.players[2].cmd_damage[0][1], 2, "P0's commander");
    assert_eq!(g.players[2].cmd_damage[1][1], 0);
}

/// A commander returned to its owner's hand stays the commander: it is tracked in the hand
/// (as Command Beacon's is), so the next cast keeps its slot and its next death goes to the
/// command zone.
#[test]
fn a_bounced_commander_is_still_the_commander() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Chief",
            "{1}{G}",
            "Legendary Creature — Bear",
            "",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let cmd = put(&mut g, 0, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    let card_idx = g.perms[i].card.unwrap().1;
    g.leave(i, Zone::Hand, false);
    assert!(g.players[0].hand.contains(&card_idx));
    assert_eq!(g.players[0].px.commander_in_hand, vec![(card_idx, 1)]);
    // An ordinary creature bounced the same way is not tracked.
    let other = put(&mut g, 1, 1);
    let j = g.idx(other).unwrap();
    g.leave(j, Zone::Hand, false);
    assert!(g.players[1].px.commander_in_hand.is_empty());
}

/// The whole trip: bounced, cast from the hand (no tax, same slot), killed - back in the
/// command zone, with the tax only the casts from the command zone raised.
#[test]
fn a_bounced_commander_recast_from_hand_dies_to_the_command_zone() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Chief",
            "{1}{G}",
            "Legendary Creature — Bear",
            "",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'G');
    g.players[0].command = vec![(1, 1)];
    assert!(g.cast(0, Src::Command(0), CastOpts::default()));
    let casts = g.players[0].casts;
    assert_eq!(casts[1], 1);
    let i = g.perms.iter().position(|x| x.commander == 1).unwrap();
    g.leave(i, Zone::Hand, false);
    g.sba();
    assert!(g.players[0].command.is_empty());
    let h = g.players[0].hand.iter().position(|&c| c == 1).unwrap();
    // From the hand it costs its printed cost: no tax.
    let cost = g
        .cast_cost(0, Src::Hand(h), CastOpts::default())
        .unwrap()
        .total();
    assert_eq!(cost, 2);
    for l in g.perms.iter_mut() {
        l.tapped = false;
    }
    assert!(g.cast(0, Src::Hand(h), CastOpts::default()));
    assert_eq!(
        g.players[0].casts, casts,
        "no tax for the cast from the hand"
    );
    assert!(g.players[0].px.commander_in_hand.is_empty());
    let i = g
        .perms
        .iter()
        .position(|x| x.commander == 1)
        .expect("still the commander");
    g.destroy(i);
    g.sba();
    assert_eq!(g.players[0].command, vec![(1, 1)]);
    assert!(!g.players[0].graveyard.contains(&1));
    assert_eq!(g.players[0].casts, casts);
}

/// A commander discarded from the hand goes to the command zone, and its hand entry goes
/// with it; one put into the library from the hand likewise.
#[test]
fn a_commander_leaving_the_hand_uncast_goes_to_the_command_zone() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Chief",
            "{1}{G}",
            "Legendary Creature — Bear",
            "",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let cmd = put(&mut g, 0, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    g.leave(i, Zone::Hand, false);
    let h = g.players[0].hand.iter().position(|&c| c == 1).unwrap();
    g.discard_slot(0, h);
    g.run_pending();
    g.sba();
    assert_eq!(g.players[0].command, vec![(1, 1)]);
    assert!(!g.players[0].graveyard.contains(&1));
    assert!(g.players[0].px.commander_in_hand.is_empty());
    // Hand -> library (a wheel): the same.
    g.players[0].command.clear();
    g.players[0].hand.push(1);
    g.players[0].px.commander_in_hand.push((1, 1));
    let hand = std::mem::take(&mut g.players[0].hand);
    g.players[0].library.extend(hand);
    g.sba();
    assert_eq!(g.players[0].command, vec![(1, 1)]);
    assert!(!g.players[0].library.contains(&1));
    // Put onto the battlefield from the hand uncast: the permanent is the commander.
    g.players[0].command.clear();
    g.players[0].hand.push(1);
    g.players[0].px.commander_in_hand.push((1, 1));
    g.players[0].hand.pop();
    let id = put(&mut g, 0, 1);
    assert_eq!(perm(&g, id).commander, 1);
    assert!(g.players[0].px.commander_in_hand.is_empty());
}

#[test]
fn infinity_stone_and_graveyard_hate() {
    let db = db();
    let d = deck(
        &db,
        &[
            "The Mind Stone",
            "Plains",
            "Angel of Finality",
            "Ultron Drone",
        ],
    );
    // The Mind Stone's "∞" end step flicker needs it harnessed, and never takes a land.
    let mut g = game(&[&d, &d]);
    let ms = put(&mut g, 0, 0);
    let land = put(&mut g, 0, 1);
    let angel = put(&mut g, 0, 2);
    g.players[1].graveyard = vec![3, 3];
    g.phase_triggers(0, Phase::End);
    assert!(g.idx(angel).is_some(), "not harnessed: nothing happens");
    let i = g.idx(ms).unwrap();
    g.perms[i].powered = true;
    g.phase_triggers(0, Phase::End);
    assert!(g.idx(land).is_some(), "a land isn't a nonland permanent");
    assert!(g.idx(angel).is_none(), "the Angel was flickered");
    // Angel of Finality: "exile target player's graveyard".
    assert!(g.players[1].graveyard.is_empty());
}

#[test]
fn enters_tapped_doesnt_untap_and_vehicles() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Whiplash, Vengeful Engineer",
            "Enchanted River's Grasp",
            "Ultron Drone",
            "Great Gilded Boat",
        ],
    );
    let mut g = game(&[&d, &d]);
    // "Whiplash enters tapped."
    let i = g.enter_card(0, 0, 0, false).unwrap();
    assert!(g.perms[i].tapped);
    // Enchanted River's Grasp: the creature loses its abilities and stays tapped.
    let drone = put(&mut g, 1, 2);
    let i = g.enter_card(0, 1, 0, false).unwrap();
    g.perms[i].attached = Some(drone);
    g.run_pending();
    g.sba();
    let x = perm(&g, drone);
    assert!(x.tapped);
    assert!(x.blank && g.abilities_of(x).is_empty());
    assert!(!x.locked, "it can still block");
    // A Vehicle that arrived this turn, crewed, still can't attack.
    let boat = g.enter_card(0, 3, 0, false).unwrap();
    let boat = g.perms[boat].id;
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    assert!(g.crew(0, boat));
    let i = g.idx(boat).unwrap();
    assert!(g.perms[i].is_creature() && !g.can_attack(i));
}

// ------------------------------------------------------------ casting and mana decisions

fn dump_log(g: &Game) {
    for l in g.log.iter().flatten() {
        eprintln!("{}", l);
    }
}

#[test]
fn ai_plays_the_tapped_land_on_a_quiet_turn() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Bloodfell Caves").unwrap().clone(),
        card("Ogre", "{3}{B}", "Creature — Ogre", "", Some(("4", "4"))),
        card("Bear", "{2}{B}", "Creature — Bear", "", Some(("3", "3"))),
        card("Elf", "{2}{G}", "Creature — Elf", "", Some(("3", "3"))),
    ]);
    // Two lands out, a 4-drop and an off-colour 3-drop in hand: an untapped land's mana
    // would go unused.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    g.players[0].hand = vec![0, 1, 2, 4];
    ai::main_phase(&mut g, 0, false);
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 1))),
        "Bloodfell Caves played on the quiet turn"
    );
    // With a 3-drop to cast, the untapped land comes down and the Bear is cast.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    g.players[0].hand = vec![0, 1, 3];
    ai::main_phase(&mut g, 0, true);
    assert!(g.perms.iter().any(|x| x.card == Some((0, 3))), "Bear cast");
    assert!(g.players[0].hand.contains(&1), "the tapped land waits");
}

#[test]
fn ai_saves_the_untapped_land_when_its_mana_does_nothing() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Blossoming Sands").unwrap().clone(),
        db.get("Dedicated Commons").unwrap().clone(),
        card("Zombie", "{3}{B}{B}", "Creature — Zombie", "", Some(("5", "5"))),
        card("Bear", "{2}{B}", "Creature — Bear", "", Some(("3", "3"))),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        db.get("Sol Ring").unwrap().clone(),
        card("Golem", "{3}", "Artifact Creature — Golem", "", Some(("4", "4"))),
        Card::basic_land("Plains", 'W'),
    ]);
    let played = |lands_out: usize, hand: Vec<u16>| {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, lands_out, 'W');
        g.players[0].hand = hand;
        ai::main_phase(&mut g, 0, true);
        g
    };
    let out = |g: &Game, c: u16| g.perms.iter().any(|x| x.card == Some((0, c)));
    // The Swamp brings the missing black, but nothing can be cast with it this turn.
    let g = played(1, vec![0, 1, 3]);
    assert!(out(&g, 1), "Blossoming Sands on the quiet turn");
    // With no planeswalker, Dedicated Commons would enter tapped too.
    let g = played(1, vec![0, 2, 3]);
    assert!(out(&g, 2), "Dedicated Commons on the quiet turn");
    // The Swamp's mana casts the Bear, or the Rat for its colour alone.
    let g = played(2, vec![0, 1, 4]);
    assert!(out(&g, 0) && out(&g, 4), "Swamp, then the Bear");
    let g = played(1, vec![0, 1, 5]);
    assert!(out(&g, 0) && out(&g, 5), "Swamp, then the Rat");
    // One land for Sol Ring, whose mana casts the Golem with a second land.
    let g = played(1, vec![0, 1, 6, 7]);
    assert!(out(&g, 0) && out(&g, 7), "Swamp, Sol Ring, Golem");
}

#[test]
fn ai_counts_a_power_up_creature_once_and_the_land_itself() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Blossoming Sands").unwrap().clone(),
        db.get("Overgrown Farmland").unwrap().clone(),
        db.get("Serpent Specialist").unwrap().clone(),
        card("Bear", "{2}{G}", "Creature — Bear", "", Some(("3", "3"))),
    ]);
    let played = |lands_out: usize, hand: Vec<u16>| {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, lands_out, 'G');
        g.players[0].hand = hand;
        ai::main_phase(&mut g, 0, true);
        g
    };
    let out = |g: &Game, c: u16| g.perms.iter().any(|x| x.card == Some((0, c)));
    // A fifth mana does nothing for the Specialist: it can't be cast alone and with its
    // power-up as well.
    let g = played(4, vec![0, 1, 3]);
    assert!(out(&g, 1), "Blossoming Sands, not the Forest");
    // With two lands out the Farmland enters untapped: the third mana casts the Bear.
    let g = played(2, vec![1, 2, 4]);
    assert!(out(&g, 2) && out(&g, 4), "Overgrown Farmland, then the Bear");
}

#[test]
fn ai_casts_with_its_mana_creature_instead_of_attacking() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Swamp", 'B'),
        db.get("Undercover Skrull").unwrap().clone(),
        card("Bear", "{2}{B}", "Creature — Bear", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'G');
    lands(&mut g, 0, 1, 'B');
    put(&mut g, 0, 2);
    g.players[0].hand = vec![3];
    // Before combat: the 3-drop needs the Skrull's mana, so it's cast now (the Skrull
    // would otherwise attack and the Bear stay in hand).
    ai::main_phase(&mut g, 0, false);
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 3))),
        "Bear cast before combat with the Skrull's mana"
    );
}

#[test]
fn ai_pays_big_costs_from_big_sources_and_floats_the_rest() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Doc Samson, Super Psychiatrist").unwrap().clone(),
        card(
            "Imp",
            "{1}",
            "Artifact Creature — Imp",
            "",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'B');
    let doc = put(&mut g, 0, 1);
    // {1}: the Swamp pays, not Doc Samson's five.
    assert!(g.pay(0, &Mana::generic(1)));
    assert!(!perm(&g, doc).tapped, "Doc Samson isn't tapped for {{1}}");
    // {2} needs Doc Samson (X = his power): what's left over floats in the pool.
    let made = perm(&g, doc).p as u8;
    assert!(made >= 3);
    assert!(g.pay(0, &Mana::generic(2)));
    assert_eq!(g.players[0].pool, made - 2, "surplus mana floats");
    assert!(g.can_pay(0, &Mana::generic(made as u32 - 2)));
}

#[test]
fn ai_uses_thanos_power_up_the_turn_he_enters() {
    let db = db();
    let d = prep(&[
        db.get("Thanos, the Mad Titan").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Wastes", 'C'),
        card("Troll", "{2}{G}", "Creature — Troll", "", Some(("4", "4"))),
        card(
            "Golem",
            "{3}",
            "Artifact Creature — Golem",
            "",
            Some(("4", "4")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    for k in 1..=6 {
        put(&mut g, 0, k);
    }
    g.players[0].command = vec![(0, 0)];
    // A 3-drop competes for the mana left after Thanos (it would come first by
    // `CREATURES_FIRST`).
    g.players[0].ai_flags = ai::exp::CREATURES_FIRST;
    g.players[0].hand = vec![8];
    let masque = put(&mut g, 1, 7);
    let masque2 = put(&mut g, 1, 7);
    g.log = Some(Vec::new());
    ai::main_phase(&mut g, 0, false);
    let thanos = g.perms.iter().find(|x| x.card == Some((0, 0)));
    if thanos.is_none_or(|t| !t.powered) {
        dump_log(&g);
    }
    assert!(thanos.is_some_and(|t| t.powered), "cast and powered up");
    assert!(g.idx(masque).is_none() && g.idx(masque2).is_none());
}

#[test]
fn ai_does_not_fire_the_parity_wipe_at_a_net_loss() {
    let db = db();
    let d = prep(&[
        db.get("Thanos, the Mad Titan").unwrap().clone(),
        Card::basic_land("Wastes", 'C'),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Forest", 'G'),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        card("Troll", "{2}{G}", "Creature — Troll", "", Some(("4", "4"))),
    ]);
    let mut g = Game::new(&[&d, &d, &d, &d], &Rules::default(), Rng::new(7));
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![0; 30].into();
        p.command.clear();
    }
    g.round = 6;
    for k in 1..=6 {
        put(&mut g, 0, k);
    }
    let thanos = put(&mut g, 0, 0);
    let i = g.idx(thanos).unwrap();
    g.perms[i].born = 1;
    g.perms[i].entered_turn = false;
    // Odd kills my Troll for one opponent's Rat; even kills nothing (and the power-up still
    // puts two counters on Thanos).
    let troll = put(&mut g, 0, 8);
    let rat = put(&mut g, 1, 7);
    ai::main_phase(&mut g, 0, false);
    assert!(g.idx(troll).is_some(), "no wipe of my 4/4 for a 1/1");
    assert!(g.idx(rat).is_some());
}

#[test]
fn ai_does_not_cast_demonic_pact_without_a_way_out() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Demonic Pact").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'B');
    g.players[0].hand = vec![1];
    ai::main_phase(&mut g, 0, true);
    assert_eq!(g.players[0].hand, vec![1], "Demonic Pact stays in hand");
}

#[test]
fn filter_lands_turn_other_mana_into_any_colour() {
    let db = db();
    let d = prep(&[
        db.get("Surveillance Room").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    let room = put(&mut g, 0, 0);
    assert!(
        !g.can_pay(0, &Mana::parse("{B}")),
        "alone it only makes {{C}}"
    );
    assert!(g.can_pay(0, &Mana::generic(1)));
    let mountain = put(&mut g, 0, 1);
    // The Mountain's {R} pays the filter's {1}: one {B}, and nothing else.
    assert!(g.can_pay(0, &Mana::parse("{B}")));
    assert!(!g.can_pay(0, &Mana::parse("{1}{B}")));
    assert!(g.pay(0, &Mana::parse("{B}")));
    assert!(perm(&g, room).tapped && perm(&g, mountain).tapped);
}

#[test]
fn ai_uses_abilities_that_work_from_the_hand() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Sureshot Sower").unwrap().clone(),
        // (A threat worth a card: one-for-one removal waits for one.)
        card(
            "Drake",
            "{6}{U}{U}",
            "Creature — Drake",
            "Flying",
            Some(("8", "8")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'G');
    let drake = put(&mut g, 1, 2);
    // (`CREATURES_FIRST` and the learned pilot would cast the Sower.)
    g.players[0].ai_flags = ai::exp::CREATURES_FIRST | ai::exp::LEARNED;
    g.players[0].hand = vec![1];
    ai::main_phase(&mut g, 0, false);
    assert!(g.idx(drake).is_none(), "{{3}}{{G}}, discard Sureshot Sower");
    assert!(g.players[0].graveyard.contains(&1));
}

// ------------------------------------------------------------ second rules audit (S2-xx)

#[test]
fn filters_fix_colours_but_never_make_mana() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Mountain",
            "Rugged Highlands",
            "Baxter Building",
            "Swamp",
            "Surveillance Room",
        ],
    );
    // Mountain, Mountain, Rugged Highlands, Baxter: Baxter's {4} needs four OTHER sources, so
    // no black (S2-01: its fee used to come back as floating mana).
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    let rh = put(&mut g, 0, 1);
    let i = g.idx(rh).unwrap();
    g.perms[i].tapped = false;
    put(&mut g, 0, 2);
    assert!(!g.can_pay(0, &Mana::parse("{2}{B}")));
    assert!(!g.can_pay(0, &Mana::parse("{B}")));
    assert!(g.can_pay(0, &Mana::parse("{3}")), "{{C}} from Baxter");
    // Five other sources: four pay the fee, Baxter's four any-colour mana pays {B}{B} (two
    // pips from one filter) and two float.
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    assert!(g.can_pay(0, &Mana::parse("{B}{B}")));
    assert!(!g.can_pay(0, &Mana::parse("{B}{B}{B}{B}{B}")));
    assert!(g.pay(0, &Mana::parse("{B}{B}")));
    assert_eq!(g.players[0].pool, 2);
    assert_eq!(g.mana_available(0), 3, "2 floating + 1 untapped land");
    // Swamp, Mountain, Surveillance Room: {W} through the filter uses two sources, and then
    // {1}{R} can't be paid (it used to: 4 mana from 3 lands).
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 3);
    put(&mut g, 0, 0);
    put(&mut g, 0, 4);
    assert!(g.pay(0, &Mana::parse("{W}")));
    assert_eq!(g.players[0].pool, 0);
    assert!(!g.can_pay(0, &Mana::parse("{1}{R}")));
    assert_eq!(g.mana_available(0), 1);
}

#[test]
fn tapped_treasures_enter_tapped() {
    let db = db();
    let d = deck(&db, &["Long-Bodied Grey Dog"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let t: Vec<&Perm> = g.perms.iter().filter(|x| x.tok == Tok::Treasure).collect();
    assert_eq!(t.len(), 1);
    assert!(t[0].tapped);
    assert!(!g.can_pay(0, &Mana::generic(1)), "not until the next untap");
}

fn bear() -> SimCard {
    compile(&card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    ))
}

#[test]
fn equipment_combat_damage_triggers() {
    let db = db();
    let mut d = deck(&db, &["Goldvein Pick"]);
    d.cards.push(bear());
    let mut g = game(&[&d, &d]);
    let b = put(&mut g, 0, 1);
    let pick = put(&mut g, 0, 0);
    let i = g.idx(pick).unwrap();
    g.perms[i].attached = Some(b);
    // An unequipped attacker doesn't trigger it.
    let other = put(&mut g, 0, 1);
    let at = vec![Attack {
        attacker: other,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), 0);
    let at = vec![Attack {
        attacker: b,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(
        g.perms
            .iter()
            .filter(|x| x.tok == Tok::Treasure && x.ctrl == 0)
            .count(),
        1,
        "Goldvein Pick: a Treasure when the equipped creature connects"
    );
}

#[test]
fn sacrifice_an_artifact_or_discard_a_nonland_card_is_one_or_the_other() {
    let db = db();
    let d = deck(&db, &["Bullseye, Death Dealer", "Mountain", "Ultron Drone"]);
    let mut g = game(&[&d, &d]);
    let b = put(&mut g, 0, 0);
    lands(&mut g, 0, 3, 'R');
    let k = ab_with(&g, b, "{3}");
    // Only a land in hand and no artifact: it can't be activated.
    g.players[0].hand = vec![1];
    assert!(g.activation_cost(0, g.idx(b).unwrap(), k).is_none());
    // A nonland card: it's discarded, nothing sacrificed.
    g.players[0].hand = vec![1, 2];
    let life = g.players[1].life;
    assert!(g.activate(0, b, k));
    assert_eq!(g.players[0].hand, vec![1], "the land stays");
    assert!(g.players[0].graveyard.contains(&2));
    assert_eq!(g.players[1].life, life - 2);
}

#[test]
fn ultron_copies_the_artifact_that_entered() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Ultron, Artificial Malevolence",
            "The Mind Stone",
            "Mountain",
        ],
    );
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'R');
    let stone = put(&mut g, 0, 1);
    assert_eq!(
        g.perms.iter().filter(|x| x.card == Some((0, 0))).count(),
        1,
        "Ultron didn't copy itself"
    );
    // {2} paid: a token Mind Stone that is also a 2/2 Robot Villain creature.
    let copies: Vec<&Perm> = g
        .perms
        .iter()
        .filter(|x| x.card == Some((0, 1)) && x.id != stone)
        .collect();
    assert_eq!(copies.len(), 1);
    assert_eq!(tapped_lands(&g, 0), 2);
    for c in copies {
        assert!(c.is_creature() && c.base_p == 2 && c.base_t == 2);
        assert!(c.subtypes.iter().any(|s| s == "robot"));
        assert!(c.subtypes.iter().any(|s| s == "villain"));
    }
}

#[test]
fn photon_blast_barrage_copies_x_times() {
    let db = db();
    let mut d = deck(&db, &["Photon Blast Barrage", "Mountain"]);
    d.cards.push(compile(&card(
        "Elf",
        "{G}",
        "Creature — Elf",
        "",
        Some(("1", "1")),
    )));
    let mut g = game(&[&d, &d]);
    let elves: Vec<u32> = (0..6).map(|_| put(&mut g, 1, 2)).collect();
    lands(&mut g, 0, 5, 'R');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    // X = 3: the spell and three copies, each on its own target (a copy isn't cast, so it
    // doesn't copy itself again).
    let alive = elves.iter().filter(|&&e| g.idx(e).is_some()).count();
    assert_eq!(alive, 2, "four pings for X = 3");
}

#[test]
fn second_from_the_top_is_not_the_top() {
    let db = db();
    let mut d = deck(&db, &["Trickster's Stratagem", "Island"]);
    d.cards.push(bear());
    let mut g = game(&[&d, &d]);
    let b = put(&mut g, 1, 2);
    g.players[1].library = vec![1, 1, 1].into();
    lands(&mut g, 0, 4, 'U');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(b).is_none());
    let lib = &g.players[1].library;
    assert_eq!(lib.last(), Some(&1), "the old top card is still on top");
    assert_eq!(lib[lib.len() - 2], 2, "the Bear is second from the top");
}

#[test]
fn head_of_the_hunt_makes_a_wolf() {
    let db = db();
    let mut d = deck(&db, &["Head of the Hunt"]);
    d.cards.push(bear());
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 0);
    let b = put(&mut g, 0, 1);
    let i = g.idx(b).unwrap();
    assert!(g.destroy(i));
    g.run_pending();
    assert!(g.players[0].exile.contains(&1), "exiled instead of dying");
    let wolves = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 1 && x.is_token() && x.subtypes.iter().any(|s| s == "wolf"))
        .count();
    assert_eq!(wolves, 1);
}

#[test]
fn required_targets_are_chosen_even_without_a_kill() {
    let db = db();
    let mut d = deck(&db, &["Helicarrier Strike", "Plains"]);
    d.cards.push(compile(&card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "",
        Some(("5", "5")),
    )));
    let mut g = game(&[&d, &d]);
    let giant = put(&mut g, 1, 2);
    let i = g.idx(giant).unwrap();
    g.perms[i].attacking = true;
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, giant).damage, 2);
}

#[test]
fn one_or_both_modes() {
    let db = db();
    let d = deck(
        &db,
        &["Decoy Ploy", "Swamp", "Ultron Drone", "Agent of Atlas"],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    g.players[0].graveyard = vec![2, 3];
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let mut hand = g.players[0].hand.clone();
    hand.sort();
    assert_eq!(hand, vec![2, 3], "the Villain and the Hero");
}

#[test]
fn one_or_more_creatures_dying_at_once_trigger_once() {
    let db = db();
    let mut d = deck(&db, &["Great Fierce Bee"]);
    d.cards.push(bear());
    let mut g = game(&[&d, &d]);
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let bears: Vec<u32> = (0..3).map(|_| put(&mut g, 1, 1)).collect();
    for b in bears {
        let i = g.idx(b).unwrap();
        g.perms[i].damage = 5;
    }
    let before = g.log.as_ref().unwrap().len();
    g.sba();
    g.run_pending();
    let resolved = g.log.as_ref().unwrap()[before..]
        .iter()
        .filter(|l| l.contains("resolves Great Fierce Bee"))
        .count();
    assert_eq!(resolved, 1);
}

#[test]
fn herbie_puts_a_land_onto_the_battlefield() {
    let db = db();
    let d = deck(&db, &["H.E.R.B.I.E. Scout Unit", "Forest"]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1];
    put(&mut g, 0, 0);
    let forests: Vec<&Perm> = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is(T_LAND))
        .collect();
    assert_eq!(forests.len(), 1);
    assert!(forests[0].tapped);
    assert!(!g.players[0].hand.contains(&1));
}

#[test]
fn rummage_discards_before_drawing() {
    let d = prep(&[
        card(
            "Rummage",
            "{R}",
            "Sorcery",
            "Discard a card, then draw a card.",
            None,
        ),
        Card::basic_land("Mountain", 'R'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Dud", "{7}", "Creature — Dud", "", Some(("0", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'R');
    g.players[0].hand = vec![0, 2];
    g.players[0].library = vec![3].into();
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.players[0].hand,
        vec![3],
        "the drawn card can't be discarded"
    );
    assert!(g.players[0].graveyard.contains(&2));
}

#[test]
fn sacrificed_source_counts_its_last_known_counters() {
    let db = db();
    let d = deck(&db, &["Ravenous Amulet", "Swamp"]);
    let mut g = game(&[&d, &d]);
    let a = put(&mut g, 0, 0);
    let i = g.idx(a).unwrap();
    g.perms[i].other_counters = 2;
    lands(&mut g, 0, 4, 'B');
    let k = ab_with(&g, a, "each opponent loses life");
    let life = g.players[1].life;
    assert!(g.activate(0, a, k));
    assert_eq!(g.players[1].life, life - 2);
}

#[test]
fn hydraulic_helper_mana_is_for_artifact_spells_only() {
    let db = db();
    let d = deck(&db, &["Hydraulic Helper", "Ultron Drone", "Agent of Atlas"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let spell = |c: u16| Purpose::Spell {
        card: (0, c),
        from_hand: true,
    };
    assert!(g.can_pay_for(0, &Mana::parse("{U}"), spell(1)));
    assert!(!g.can_pay_for(0, &Mana::parse("{U}"), spell(2)));
}

#[test]
fn activated_abilities_need_a_legal_target() {
    let db = db();
    let mut d = deck(&db, &["Eagle's Rescue", "Plains"]);
    d.cards.push(compile(&card(
        "Giant",
        "{4}{G}",
        "Creature — Giant",
        "",
        Some(("5", "5")),
    )));
    d.cards.push(compile(&card(
        "Squire",
        "{W}",
        "Creature — Human",
        "",
        Some(("1", "2")),
    )));
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'W');
    g.players[0].graveyard = vec![0];
    let k = d.cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains("from your graveyard"))
        .unwrap();
    assert!(
        g.graveyard_activation_cost(0, 0, k).is_none(),
        "no creature"
    );
    put(&mut g, 0, 2);
    assert!(g.graveyard_activation_cost(0, 0, k).is_none(), "power 5");
    put(&mut g, 0, 3);
    assert!(g.graveyard_activation_cost(0, 0, k).is_some());
}

#[test]
fn a_player_who_left_gets_nothing_back() {
    let d = prep(&[card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    )]);
    let mut g = game(&[&d, &d]);
    let jailer = put(&mut g, 0, 0);
    let i = g.idx(jailer).unwrap();
    g.perms[i].holding.push((1, (1, 0)));
    g.players[1].exile.push(0);
    g.players[1].alive = false;
    let i = g.idx(jailer).unwrap();
    g.leave(i, Zone::Graveyard, false);
    assert!(!g.perms.iter().any(|x| x.owner == 1));
}

/// Hawkeye has just attacked player 1 (tapped, attacking): his Trick Arrows trigger is
/// resolved.
fn hawkeye_attacks(g: &mut Game, h: u32) {
    g.active = 0;
    g.in_combat = true;
    let i = g.idx(h).unwrap();
    g.perms[i].tapped = true;
    g.perms[i].attacking = true;
    g.ext.attack_def = vec![(h, 1)];
    g.emit(Ev::Tapped, 0, Some(h));
    g.run_pending();
}

#[test]
fn hawkeyes_net_keeps_the_blocker_out() {
    let db = db();
    let d = prep(&[
        db.get("Hawkeye, Master Marksman").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Wall", "{1}{W}", "Creature — Wall", "", Some(("1", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    let h = put(&mut g, 0, 0);
    lands(&mut g, 0, 1, 'R');
    let wall = put(&mut g, 1, 2);
    let attack = vec![Attack {
        attacker: h,
        def: Def::Player(1),
        blockers: Vec::new(),
        blocked: false,
    }];
    assert!(
        !ai::declare_blocks(&g, 1, &attack).is_empty(),
        "the Wall blocks Hawkeye for free"
    );
    hawkeye_attacks(&mut g, h);
    assert_eq!(tapped_lands(&g, 0), 1, "{{1}} paid for Net");
    assert!(perm(&g, wall).has(CANT_BLOCK), "Net on the blocker");
    assert!(ai::declare_blocks(&g, 1, &attack).is_empty());
}

#[test]
fn hawkeyes_arrows_leave_the_mana_for_the_spell_after_combat() {
    let db = db();
    let d = prep(&[
        db.get("Hawkeye, Master Marksman").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Ogre", "{1}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    let h = put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![2];
    hawkeye_attacks(&mut g, h);
    assert_eq!(tapped_lands(&g, 0), 0, "no arrows: the mana casts the Ogre");
    g.in_combat = false;
    g.end_combat();
    ai::main_phase(&mut g, 0, true);
    assert!(
        g.players[0].hand.is_empty(),
        "the Ogre is cast after combat"
    );
}

#[test]
fn thanos_tax_is_paid_around_the_power_up_colours() {
    let db = db();
    let d = prep(&[
        db.get("Thanos, the Mad Titan").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Wastes", 'C'),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Swamp", 'B'),
        card("Troll", "{2}{G}", "Creature — Troll", "", Some(("4", "4"))),
    ]);
    let mut g = game(&[&d, &d]);
    // The Island, Forest and Wastes come first: a careless payment of Thanos' {2} tax
    // would tap two of them.
    for k in [1, 2, 3, 4, 5, 6, 4, 5] {
        put(&mut g, 0, k);
    }
    g.players[0].command = vec![(0, 0)];
    g.players[0].casts[0] = 1;
    let t1 = put(&mut g, 1, 7);
    let t2 = put(&mut g, 1, 7);
    g.log = Some(Vec::new());
    ai::main_phase(&mut g, 0, false);
    let thanos = g.perms.iter().find(|x| x.card == Some((0, 0)));
    if thanos.is_none_or(|t| !t.powered) {
        dump_log(&g);
    }
    assert!(
        thanos.is_some_and(|t| t.powered),
        "cast for {{2}}{{R}}{{W}}{{B}} and powered up for {{C}}{{U}}{{G}}"
    );
    assert!(g.idx(t1).is_none() && g.idx(t2).is_none());
}

#[test]
fn ai_casts_a_saga() {
    let db = db();
    let d = deck(&db, &["Avengers: Under Siege", "Swamp", "Mountain"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![0];
    ai::main_phase(&mut g, 0, true);
    assert!(g.players[0].hand.is_empty(), "the Saga is cast");
    assert_eq!(
        g.perms
            .iter()
            .filter(|x| x.ctrl == 0 && x.tok == Tok::Creature)
            .count(),
        2,
        "chapter I: two Villains"
    );
}

#[test]
fn removal_waits_for_a_real_threat() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Kill",
            "{3}{B}",
            "Sorcery",
            "Destroy target creature.",
            None,
        ),
        card("Ogre", "{3}{B}", "Creature — Ogre", "", Some(("4", "4"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
    ]);
    // A 2/2 isn't worth the turn: the Ogre comes down.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'B');
    g.players[0].hand = vec![1, 2];
    let bear = put(&mut g, 1, 3);
    ai::main_phase(&mut g, 0, true);
    assert_eq!(g.players[0].hand, vec![1], "the Ogre, not the Kill");
    assert!(g.idx(bear).is_some());
    // Nor is it worth the Kill on its own: it stays in hand.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'B');
    g.players[0].hand = vec![1];
    let bear = put(&mut g, 1, 3);
    ai::main_phase(&mut g, 0, true);
    assert_eq!(g.players[0].hand, vec![1], "the Kill waits");
    assert!(g.idx(bear).is_some());
    // A 6/6 flier is: Kill it (not the Bear next to it).
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'B');
    g.players[0].hand = vec![1];
    let bear = put(&mut g, 1, 3);
    let dragon = put(&mut g, 1, 4);
    ai::main_phase(&mut g, 0, true);
    assert!(g.idx(dragon).is_none(), "the Dragon is killed");
    assert!(g.idx(bear).is_some());
}

#[test]
fn choose_one_or_both_takes_both() {
    let db = db();
    let d = deck(
        &db,
        &[
            "Decoy Ploy",
            "Swamp",
            "Hawkeye, Master Marksman",
            "Madame Masque",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    g.players[0].hand = vec![0];
    g.players[0].graveyard = vec![2, 3];
    ai::main_phase(&mut g, 0, true);
    let hand = &g.players[0].hand;
    assert!(
        hand.contains(&2) && hand.contains(&3),
        "the Hero and the Villain"
    );
}

#[test]
fn ramos_mana_is_not_an_action() {
    let db = db();
    let d = deck(&db, &["Ramos, Dragon Engine"]);
    let mut g = game(&[&d, &d]);
    let r = put(&mut g, 0, 0);
    let i = g.idx(r).unwrap();
    g.perms[i].counters = 6;
    g.recalc();
    ai::main_phase(&mut g, 0, true);
    assert_eq!(perm(&g, r).counters, 6, "nothing to spend ten mana on");
}

#[test]
fn draw_engine_stops_near_an_empty_library() {
    let db = db();
    let d = deck(&db, &["Arcanis the Omnipotent"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.players[0].library = vec![0; 4].into();
    ai::main_phase(&mut g, 0, true);
    assert_eq!(
        g.players[0].library.len(),
        4,
        "no 'draw three' from four cards"
    );
    g.players[0].library = vec![0; 30].into();
    ai::main_phase(&mut g, 0, true);
    assert_eq!(g.players[0].library.len(), 27, "draws with a deep library");
}

/// Hand-checked against the printed text of league pool cards the review found misplayed.
#[test]
fn pool_review_readings() {
    let db = db();
    // Mister Hyde: "Remove a counter from a creature you control. If you do, draw a card":
    // no counter, no card - the upkeep puts a counter on him instead.
    let d = deck(&db, &["Mister Hyde, Monster Within", "Agents of HYDRA"]);
    let mut g = game(&[&d, &d]);
    let hyde = put(&mut g, 0, 0);
    let k = ability_of(&g, hyde, |a| matches!(a.trig, Trig::Phase { .. }));
    fire(&mut g, hyde, k);
    assert!(
        g.players[0].hand.is_empty(),
        "nothing to remove, nothing drawn"
    );
    assert_eq!(perm(&g, hyde).counters, 1);
    let draw_mode = "remove a counter from a creature you control. if you do, draw a card";
    // Paying takes a -1/-1 counter off first (that's a gain), else a +1/+1 counter.
    let agents = put(&mut g, 0, 1);
    let i = g.idx(agents).unwrap();
    g.perms[i].counters = -1;
    assert!(g.pay_mode_cost(0, draw_mode));
    assert_eq!((perm(&g, agents).counters, perm(&g, hyde).counters), (0, 1));
    assert!(g.pay_mode_cost(0, draw_mode));
    assert_eq!(perm(&g, hyde).counters, 0);
    assert!(!g.pay_mode_cost(0, draw_mode), "no counters left");

    // Iron Man, Master of Machines: "if an artifact entered the battlefield under your
    // control this turn" - checked, not a coin flip.
    let d = deck(&db, &["Iron Man, Master of Machines", "Sol Ring"]);
    let mut g = game(&[&d, &d]);
    let im = put(&mut g, 0, 0);
    let i = g.idx(im).unwrap();
    g.perms[i].entered_turn = false;
    g.players[0].px.entered_types = 0;
    let k = ab_with(&g, im, "whenever ~ attacks");
    let cond = g.abilities_of(perm(&g, im))[k].cond.clone();
    assert_eq!(cond, Cond::TypeEnteredThisTurn(T_ARTIFACT));
    assert!(!g.cond_holds(&cond, 0, Some(i)));
    put(&mut g, 0, 1);
    let i = g.idx(im).unwrap();
    assert!(g.cond_holds(&cond, 0, Some(i)), "Sol Ring entered");

    // I Am Iron Man: the target becomes a 4/4 and gains flying - the creature it helps
    // most (the 1/1 without flying, not the 2/1 flyer).
    let d = deck(
        &db,
        &[
            "I Am Iron Man",
            "Island",
            "Agents of HYDRA",
            "Kree Commandos",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    let agents = put(&mut g, 0, 2);
    let kree = put(&mut g, 0, 3);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let a = perm(&g, agents);
    assert_eq!((a.p, a.t), (4, 4));
    assert!(a.has(FLYING));
    assert!(perm(&g, kree).temp_base.is_none(), "only one target");

    // Absorbing Man copies an artifact, enchantment or land and stays a 4/4: Ramos is an
    // artifact, so he copies Ramos (flying, abilities, Dragon subtype) and is still a
    // legendary 4/4 Human Villain with vigilance named Absorbing Man (CR 707.9b).
    let d0 = deck(&db, &["Absorbing Man"]);
    let d1 = deck(&db, &["Ramos, Dragon Engine"]);
    let mut g = game(&[&d0, &d1]);
    let am = put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    let k = ability_of(&g, am, |a| matches!(a.trig, Trig::Phase { .. }));
    fire(&mut g, am, k);
    let x = perm(&g, am);
    assert_eq!((x.p, x.t), (4, 4));
    assert!(x.has(FLYING) && x.has(VIGILANCE));
    assert!(x.is(T_LEGENDARY) && x.subtypes.iter().any(|s| s == "villain"));
    assert_eq!(g.card(x.card.unwrap()).name, "Ramos, Dragon Engine");
    // As his controller's next turn begins, he is Absorbing Man again.
    g.end_copies(|e| e == CopyEnds::NextTurn(0));
    let x = perm(&g, am);
    assert!(!x.has(FLYING));
    assert_eq!(g.card(x.card.unwrap()).name, "Absorbing Man");

    // Nick Fury: "you may put a Hero, Equipment, or Vehicle card from among them onto the
    // battlefield" - not the Villain on top.
    let d = deck(
        &db,
        &[
            "Nick Fury, Agent of S.H.I.E.L.D.",
            "Kree Commandos",
            "Agent of Atlas",
        ],
    );
    let mut g = game(&[&d, &d]);
    let nf = put(&mut g, 0, 0);
    g.players[0].library = vec![2, 1, 1].into();
    let k = ability_of(&g, nf, |a| matches!(a.trig, Trig::PowerUp(_)));
    fire(&mut g, nf, k);
    let on = |g: &Game, idx: u16| g.perms.iter().any(|x| x.card == Some((0, idx)));
    assert!(on(&g, 2), "the Hero");
    assert!(!on(&g, 1), "not the Villain");

    // Vision Quest: an artifact creature card with mana value X or less, entering with X
    // more +1/+1 counters.
    let d = deck(
        &db,
        &[
            "Vision Quest",
            "Island",
            "Mountain",
            "Kree Commandos",
            "Ultron Drone",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'U');
    lands(&mut g, 0, 3, 'R');
    g.players[0].library = vec![4, 3, 3].into();
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(!on(&g, 3), "Kree Commandos isn't an artifact");
    let drone = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 4)))
        .expect("Ultron Drone found");
    assert_eq!(drone.counters, 3, "X = 3 counters");

    // The Black Arrow: "deals 1 damage to any target. If a Dragon is dealt damage this
    // way, destroy it" - aimed at the Dragon.
    let d0 = deck(&db, &["The Black Arrow"]);
    let d1 = deck(&db, &["Ramos, Dragon Engine"]);
    let mut g = game(&[&d0, &d1]);
    let ramos = put(&mut g, 1, 0);
    let life = g.players[1].life;
    put(&mut g, 0, 0);
    assert!(g.idx(ramos).is_none(), "the Dragon is destroyed");
    assert_eq!(g.players[1].life, life);

    // Redcap Gutter-Dweller: its Rats can't block; Redcap itself can.
    let d = deck(&db, &["Redcap Gutter-Dweller"]);
    assert_eq!(d.cards[0].kw & CANT_BLOCK, 0);
}

#[test]
fn milled_and_returned_cards_are_the_kind_named() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Rapid Rescue").unwrap().clone(),
        db.get("Call Damage Control").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Shock",
            "{R}",
            "Instant",
            "Shock deals 2 damage to any target.",
            None,
        ),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
    ]);
    // Rapid Rescue mills two and takes a permanent card from those two, not the top card.
    let rescue = |library: Vec<u16>| {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, 1, 'G');
        g.players[0].library = library.into();
        g.players[0].hand = vec![1];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        (
            g.players[0].hand.clone(),
            g.players[0].library.len(),
            g.players[0].life,
        )
    };
    let (hand, left, life) = rescue(vec![4, 4, 4]);
    assert!(hand.is_empty(), "two instants milled: nothing to take");
    assert_eq!((left, life), (1, 32));
    let (hand, left, _) = rescue(vec![4, 3, 4]);
    assert_eq!((hand, left), (vec![3u16], 1));
    // Call Damage Control ("choose up to two": an artifact, a creature, an enchantment or a
    // land card) returns one card per mode: the Dragon and a land, not the second creature
    // card and not Shock.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'G');
    g.players[0].graveyard = vec![4, 3, 5, 0];
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    let mut hand = g.players[0].hand.clone();
    hand.sort();
    assert_eq!(hand, vec![0, 5], "one creature card and one land card");
    assert!(g.players[0].graveyard.contains(&4), "Shock stays");
    assert!(
        g.players[0].graveyard.contains(&3),
        "only one creature card"
    );
}

/// Deadly Brew: the return needs a permanent of yours sacrificed this way, and takes
/// "another" permanent card - not the one just sacrificed.
#[test]
fn deadly_brew_returns_another_card_only_if_you_sacrificed() {
    let db = db();
    let d = prep(&[
        db.get("Deadly Brew").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Forest", 'G'),
        card(
            "Dragon",
            "{5}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("8", "8")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let brew = |with_creature: bool, graveyard: Vec<u16>| {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 1, 'B');
        lands(&mut g, 0, 1, 'G');
        if with_creature {
            put(&mut g, 0, 3);
        }
        g.players[0].graveyard = graveyard;
        g.players[0].hand = vec![0];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        g.players[0].hand.clone()
    };
    assert!(
        brew(false, vec![4]).is_empty(),
        "nothing sacrificed: no return"
    );
    assert!(
        brew(true, vec![]).is_empty(),
        "the Dragon just sacrificed is not 'another' card"
    );
    assert_eq!(brew(true, vec![4]), vec![4], "another permanent card");
}

#[test]
fn amassed_army_is_a_goblin() {
    let db = db();
    // Goblin-town Flunkies: "when ~ enters, amass Goblins 1"; Dropkick Bomber: "other
    // Goblins you control get +1/+1" - the Army is a Goblin too (CR 701.47a).
    let d = deck(&db, &["Dropkick Bomber", "Goblin-town Flunkies"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let army: Vec<&Perm> = g.perms.iter().filter(|x| x.tok == Tok::Army).collect();
    assert_eq!(army.len(), 1);
    assert!(army[0].subtypes.iter().any(|s| s == "goblin"));
    assert_eq!(army[0].colors, 1 << 2, "a black Army");
    assert_eq!(
        (army[0].p, army[0].t),
        (2, 2),
        "one counter plus the Bomber's +1/+1"
    );
}

#[test]
fn removal_skips_indestructible_and_pays_ward_from_what_is_left() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Murder",
            "{1}{B}{B}",
            "Instant",
            "Destroy target creature.",
            None,
        ),
    ]);
    let d1 = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        card(
            "Warded Wizard",
            "{4}{U}",
            "Creature — Wizard",
            "Ward {3}",
            Some(("4", "5")),
        ),
    ]);
    // An indestructible Dragon (an indestructible counter): Murder takes the Bear instead.
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 3, 'B');
    let bear = put(&mut g, 1, 0);
    let dragon = put(&mut g, 1, 1);
    let i = g.idx(dragon).unwrap();
    g.perms[i].kw |= INDESTRUCTIBLE;
    g.recalc();
    g.players[0].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(dragon).is_some());
    assert!(g.idx(bear).is_none(), "Murder hits what it can destroy");
    // Ward {3} on the only target: castable with 6 mana, not with 5 (the ward is paid
    // from what's left after the spell).
    for (n, ok) in [(5, false), (6, true)] {
        let mut g = game(&[&d0, &d1]);
        lands(&mut g, 0, n, 'B');
        put(&mut g, 1, 2);
        g.players[0].hand.push(1);
        assert_eq!(
            g.can_cast(0, Src::Hand(0), CastOpts::default()),
            ok,
            "{} mana",
            n
        );
    }
}

#[test]
fn abilities_and_modes_need_their_targets() {
    let db = db();
    // Iron Hills: "{2}{R}{W}, {T}, Sacrifice this land: Put two +1/+1 counters on target
    // Dwarf you control" - not without a Dwarf.
    let d = deck(
        &db,
        &["Iron Hills", "Mountain", "Plains", "Dwalin, Weaponmaster"],
    );
    let mut g = game(&[&d, &d]);
    let hills = put(&mut g, 0, 0);
    let i = g.idx(hills).unwrap();
    g.perms[i].tapped = false;
    lands(&mut g, 0, 2, 'R');
    lands(&mut g, 0, 2, 'W');
    let i = g.idx(hills).unwrap();
    let k = g.abilities_of(&g.perms[i]).len() - 1;
    assert!(g.activation_plan(0, i, k).is_none(), "no Dwarf to target");
    put(&mut g, 0, 3);
    let i = g.idx(hills).unwrap();
    assert!(g.activation_plan(0, i, k).is_some(), "Dwalin is a Dwarf");
    // Stone by Sunlight: "destroy target creature with power 4 or greater" or "target
    // creature ... gains indestructible". Against a 2/2 its removal mode can't be chosen,
    // and with nothing of ours to protect it isn't worth casting at the end of a turn.
    let d = deck(&db, &["Stone by Sunlight", "Plains", "Ravening Warg"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'W');
    put(&mut g, 1, 2);
    g.players[0].hand.push(0);
    ai::end_of_turn(&mut g, 0, true);
    assert_eq!(g.players[0].hand.len(), 1, "Stone by Sunlight kept");
}

#[test]
fn survival_blocks_double_up_on_a_trampler() {
    // 12/12 trample, 3/3, 2/1 and 1/4 attack a player at 10 life with a 7/7 and a 3/6:
    // either alone in front of the 12/12 lets 5 or 6 through (dead); both together let
    // nothing through, and the 6 from the rest leaves them alive.
    let d = prep(&[
        card(
            "Hunger",
            "{10}{G}{G}",
            "Creature — Dinosaur",
            "Trample",
            Some(("12", "12")),
        ),
        card("Cat", "{2}{G}", "Creature — Cat", "", Some(("3", "3"))),
        card(
            "Scout",
            "{4}",
            "Artifact Creature — Robot",
            "",
            Some(("2", "1")),
        ),
        card("Kid", "{2}{U}", "Creature — Human", "", Some(("1", "4"))),
        card("Wurm", "{5}{G}{G}", "Creature — Wurm", "", Some(("7", "7"))),
        card(
            "Scrounger",
            "{4}{G}",
            "Creature — Ape",
            "",
            Some(("3", "6")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[1].life = 10;
    let attackers: Vec<u32> = (0..4).map(|k| put(&mut g, 0, k)).collect();
    put(&mut g, 1, 4);
    put(&mut g, 1, 5);
    let at: Vec<Attack> = attackers
        .iter()
        .map(|&id| Attack {
            attacker: id,
            def: Def::Player(1),
            blockers: vec![],
            blocked: false,
        })
        .collect();
    let blocks = ai::declare_blocks(&g, 1, &at);
    let on_hunger = blocks.iter().filter(|b| b.1 == attackers[0]).count();
    assert_eq!(on_hunger, 2, "both block the trampler: {:?}", blocks);
}

#[test]
fn no_maximum_hand_size_keeps_the_hand() {
    let db = db();
    // Ms. Marvel, Kamala Khan: "You have no maximum hand size."
    let d = deck(&db, &["Ms. Marvel, Kamala Khan", "Island"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.players[0].hand = vec![1; 10];
    g.take_turn(0, true);
    assert!(g.players[0].hand.len() >= 9, "no discard down to seven");
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1; 10];
    g.take_turn(0, true);
    assert!(g.players[0].hand.len() <= 7);
}

#[test]
fn exiled_instead_of_dying_this_turn_only() {
    let db = db();
    // Gnashing of Teeth: "-5/-5 until end of turn. If that creature would die this turn,
    // exile it instead" - the 0-toughness death is an exile too.
    let d = deck(
        &db,
        &[
            "Gnashing of Teeth",
            "Swamp",
            "Ravening Warg",
            "Pinecone Strike",
            "Mountain",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'B');
    put(&mut g, 1, 2);
    g.players[0].hand.push(0);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        g.players[1].exile.contains(&2),
        "exiled: {:?}",
        g.players[1]
    );
    assert!(!g.players[1].graveyard.contains(&2));
    // Pinecone Strike's 3 damage on a creature that survives it: dying on a later turn
    // puts it into the graveyard.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    let warg = put(&mut g, 1, 2);
    let i = g.idx(warg).unwrap();
    g.perms[i].counters = 3;
    g.recalc();
    g.players[0].hand.push(3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(warg).is_some(), "a 5/5 survives 3 damage");
    g.cleanup(0);
    let i = g.idx(warg).unwrap();
    g.destroy(i);
    assert!(
        g.players[1].graveyard.contains(&2),
        "the exile ended with the turn"
    );
}

#[test]
fn embiggen_fist_sets_base_power_to_the_hand_size() {
    let db = db();
    // Ms. Marvel: "Whenever you cast a spell that targets a creature you control, draw a
    // card. Until end of turn, Ms. Marvel gains "Ms. Marvel's base power is equal to the
    // number of cards in your hand.""
    let d = deck(
        &db,
        &["Ms. Marvel, Kamala Khan", "Super Intelligence", "Island"],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 1, 'U');
    let marvel = put(&mut g, 0, 0);
    g.players[0].hand = vec![1, 2, 2, 2, 2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    g.recalc();
    let hand = g.players[0].hand.len() as i16;
    assert_eq!(hand, 5, "four Islands and the card drawn");
    assert_eq!(perm(&g, marvel).p, hand);
    g.cleanup(0);
    g.recalc();
    assert_eq!(perm(&g, marvel).p, 1, "until end of turn");
}

#[test]
fn bite_removal_hits_the_creature_it_was_cast_for() {
    let db = db();
    // Punishing Punch: "target creature you control deals damage equal to twice its power to
    // target creature an opponent controls". Cast at an attacker (the AI's focus), it hits
    // that attacker, not the opponent's most valuable creature elsewhere.
    let d0 = deck(&db, &["Punishing Punch", "Forest", "Ravening Warg"]);
    let d1 = prep(&[
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("4", "4")),
        ),
        card("Giant", "{6}{R}", "Creature — Giant", "", Some(("9", "9"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 3, 'G');
    put(&mut g, 0, 2);
    let ogre = put(&mut g, 1, 0);
    let dragon = put(&mut g, 1, 1);
    g.players[0].hand.push(0);
    g.focus = Some(ogre);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert!(g.idx(ogre).is_none(), "the focus died");
    assert!(g.idx(dragon).is_some());
    // A 2/2's bite (4 damage) doesn't take out a 9/9 attacker: not removal for it.
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 3, 'G');
    put(&mut g, 0, 2);
    let giant = put(&mut g, 1, 2);
    let ogre = put(&mut g, 1, 0);
    let c = &g.players[0].cards[0];
    assert!(!ai::removal_kills(&g, 0, c, g.idx(giant).unwrap()));
    assert!(ai::removal_kills(&g, 0, c, g.idx(ogre).unwrap()));
}

#[test]
fn mana_symbols_are_matched_to_sources_as_a_whole() {
    // {C}{U}{G} from Gleaming Bastion ({C}, or {W}/{U} with a basic), a Forest and a
    // Treasure: the Bastion must make the {C} and the Treasure the {U}. Paying {U} first
    // from the Bastion (the cheaper source to lose) left no {C}.
    let db = db();
    let d = prep_db(&db, &["Gleaming Bastion", "Swamp", "Forest"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let swamp = put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    g.make_item(0, "treasure");
    let i = g.idx(swamp).unwrap();
    g.perms[i].tapped = true;
    assert!(g.can_pay(0, &Mana::parse("{C}{U}{G}")));
    assert!(g.pay(0, &Mana::parse("{C}{U}{G}")));
    assert!(g.perms.iter().all(|x| x.tapped || x.tok == Tok::Treasure));
    assert!(!g.perms.iter().any(|x| x.tok == Tok::Treasure));
    assert!(!g.can_pay(0, &Mana::parse("{C}{U}{G}")), "all spent");
}

#[test]
fn a_payment_keeps_the_rest_of_the_turn_plan_payable() {
    // {1} now and {G} next (the rest of the AI's plan, `GameExtra::follow`): the Forest
    // stays untapped for the {G}.
    let db = db();
    let d = prep_db(&db, &["Forest", "Swamp"]);
    let mut g = game(&[&d, &d]);
    let forest = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    g.ext.follow.set(Mana::parse("{G}"));
    assert!(g.pay(0, &Mana::parse("{1}")));
    assert!(!perm(&g, forest).tapped, "the Forest is kept for the {{G}}");
    assert!(g.can_pay(0, &Mana::parse("{G}")));
}

#[test]
fn photon_blast_barrage_puts_two_pings_on_a_two_toughness_creature() {
    // A 2/2 and a 1/1 across the table and six Mountains: X = 2, two instances on the Bear
    // and one on the Elf, and no mana spent on copies with nothing to kill.
    let db = db();
    let mut d = deck(&db, &["Photon Blast Barrage", "Mountain"]);
    d.cards.push(bear());
    d.cards.push(compile(&card(
        "Elf",
        "{G}",
        "Creature — Elf",
        "",
        Some(("1", "1")),
    )));
    let mut g = game(&[&d, &d]);
    let b = put(&mut g, 1, 2);
    let e = put(&mut g, 1, 3);
    lands(&mut g, 0, 6, 'R');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(b).is_none(), "two pings kill the Bear");
    assert!(g.idx(e).is_none(), "one kills the Elf");
    let untapped = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is(T_LAND) && !x.tapped)
        .count();
    assert_eq!(untapped, 2, "X = 2: four of the six Mountains tapped");
}

#[test]
fn a_second_copy_of_a_legend_in_play_is_worth_only_its_arrival() {
    let db = db();
    let d = prep_db(&db, &["Madame Masque", "Swamp"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'B');
    let fresh = ai::spell_value(&g, 0, 0, false, false);
    let masque = put(&mut g, 0, 0);
    let old = ai::perm_value(&g, g.idx(masque).unwrap());
    let again = ai::spell_value(&g, 0, 0, false, false);
    assert!(
        again < fresh - 0.9 * old,
        "the legend rule costs the one in play: {} vs {} - {}",
        again,
        fresh,
        old
    );
}

#[test]
fn teamwork_both_modes_only_with_a_target_for_each() {
    // Murdock's Crusade with teamwork chooses both modes; without an enchantment of mana
    // value 4 or more to exile, it isn't cast that way.
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Murdock's Crusade",
            "Aegis Turtle",
            "Celebrate the Mountain-king",
        ],
    );
    let mut g = game(&[&d, &d]);
    let crusade = &g.players[0].cards[0];
    put(&mut g, 1, 1);
    assert!(!ai::both_modes_targetable(&g, 0, crusade), "no enchantment");
    put(&mut g, 1, 2);
    let crusade = &g.players[0].cards[0];
    assert!(ai::both_modes_targetable(&g, 0, crusade));
}

#[test]
fn removal_frees_our_card_from_an_exiling_enchantment() {
    // Two of the opponent's enchantments alike, one holding our card "until it leaves the
    // battlefield": that's the one to destroy.
    let d = prep(&[
        card("Jail", "{2}{W}", "Enchantment", "", None),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    let empty = put(&mut g, 1, 0);
    let jail = put(&mut g, 1, 0);
    let i = g.idx(jail).unwrap();
    g.perms[i].holding.push((0, (0, 1)));
    g.players[0].exile.push(1);
    let cands: Vec<usize> = [empty, jail].iter().map(|&id| g.idx(id).unwrap()).collect();
    let pick = ai::choose_victims(&g, 0, &cands, 1);
    assert_eq!(pick, vec![g.idx(jail).unwrap()]);
}

#[test]
fn removal_goes_to_the_archenemy_when_the_table_focuses_it() {
    // Two opponents with the same Ogre: removal takes the one whose seat the table treats
    // as its archenemy (`Rules::focus_us`, applied as `GameExtra::hated`).
    assert_eq!(Rules::default().focus_us, crate::db::FOCUS_US);
    // A saved rules file (which never stores it) loads with it too.
    let saved: Rules = serde_json::from_str(&serde_json::to_string(&Rules::default()).unwrap())
        .unwrap();
    assert_eq!(saved.focus_us, crate::db::FOCUS_US);
    assert!(crate::db::FOCUS_US > 1.0);
    let d = prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))]);
    for hated in [1, 2] {
        let mut g = game(&[&d, &d, &d]);
        let a = put(&mut g, 1, 0);
        let b = put(&mut g, 2, 0);
        g.ext.hated = Some((hated, crate::db::FOCUS_US));
        let cands: Vec<usize> = [a, b].iter().map(|&id| g.idx(id).unwrap()).collect();
        let pick = ai::choose_victims(&g, 0, &cands, 1);
        let want = if hated == 1 { a } else { b };
        assert_eq!(pick, vec![g.idx(want).unwrap()], "archenemy P{hated}");
    }
}

#[test]
fn fellwar_stone_makes_the_colours_of_the_opponents_lands() {
    let db = db();
    let d = deck(&db, &["Fellwar Stone", "Swamp", "Island"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert!(!g.can_pay(0, &Mana::parse("{B}")), "no opponent's land yet");
    put(&mut g, 1, 1);
    assert!(g.can_pay(0, &Mana::parse("{B}")), "their Swamp makes {{B}}");
    assert!(
        !g.can_pay(0, &Mana::parse("{U}")),
        "not {{U}}: they have no Island"
    );
    put(&mut g, 1, 2);
    assert!(g.can_pay(0, &Mana::parse("{U}")));
}

#[test]
fn thought_vessel_means_no_maximum_hand_size() {
    let db = db();
    let d = deck(&db, &["Thought Vessel", "Swamp"]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1; 9];
    g.players[1].hand = vec![1; 9];
    put(&mut g, 0, 0);
    g.cleanup(0);
    g.cleanup(1);
    assert_eq!(g.players[0].hand.len(), 9, "Thought Vessel: no maximum");
    assert_eq!(
        g.players[1].hand.len(),
        7,
        "the other player discards to seven"
    );
}

#[test]
fn a_saga_enters_with_doc_samsons_extra_lore_counter() {
    // Doc Samson: "that many plus one" of any counter - Avengers: Under Siege enters with
    // two lore counters, so chapters I and II both trigger.
    let db = db();
    let d = prep_db(
        &db,
        &["Doc Samson, Super Psychiatrist", "Avengers: Under Siege"],
    );
    let mut g = game(&[&d, &d]);
    let life = g.players[1].life;
    put(&mut g, 0, 1);
    assert_eq!(
        g.players[1].life, life,
        "chapter I alone without Doc Samson"
    );
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let siege = put(&mut g, 0, 1);
    assert_eq!(
        g.players[1].life,
        life - 2,
        "chapter II's 2 damage to each opponent"
    );
    assert_eq!(perm(&g, siege).other_counters, 2);
}

#[test]
fn a_flash_creature_is_cast_at_its_full_worth_in_the_main_phase() {
    // Captain Marvel (5/4 flying, lifelink, flash) or a vanilla 5/4 for the same five mana:
    // the flier. (Flash creatures were valued at 0.6 in the main phase, for an instant-speed
    // cast that never came.)
    let db = db();
    let mut d = prep_db(&db, &["Captain Marvel, Earth's Protector", "Plains"]);
    d.cards.push(compile(&card(
        "Brute",
        "{4}{W}",
        "Creature — Giant",
        "",
        Some(("5", "4")),
    )));
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'W');
    g.players[0].hand = vec![0, 2];
    ai::main_phase(&mut g, 0, true);
    assert_eq!(
        g.players[0].hand,
        vec![2],
        "Captain Marvel cast, the Brute kept"
    );
}

#[test]
fn a_filtered_payment_keeps_the_rest_of_the_turn_plan_payable() {
    // {R} now (only a Surveillance Room's "{1}, {T}: Add one mana of any color" makes it),
    // {C} next: the filter's {1} is paid with the Swamp, a Surveillance Room stays for {C}.
    let db = db();
    let d = deck(&db, &["Surveillance Room", "Swamp"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    g.ext.follow.set(Mana::parse("{C}"));
    assert!(g.pay(0, &Mana::parse("{R}")));
    assert!(
        g.can_pay(0, &Mana::parse("{C}")),
        "a Surveillance Room is left for {{C}}"
    );
}

#[test]
fn thor_deals_the_cast_spells_mana_value() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Thor, God of Thunder",
            "Sol Ring",
            "Photon Blast Barrage",
        ],
    );
    // Sol Ring (MV 1): 1 damage, not a default 3.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 8, 'R');
    put(&mut g, 0, 1);
    g.active = 0;
    g.players[0].hand = vec![2];
    let life = g.players[1].life;
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(life - g.players[1].life, 1, "Thor deals Sol Ring's MV 1");
    // Photon Blast Barrage with X = 3 (MV 5 on the stack): 5 damage.
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 8, 'R');
    put(&mut g, 0, 1);
    g.active = 0;
    g.players[0].hand = vec![3];
    let life = g.players[1].life;
    let opts = CastOpts {
        x: Some(3),
        ..CastOpts::default()
    };
    assert!(g.cast(0, Src::Hand(0), opts));
    assert_eq!(
        life - g.players[1].life,
        5,
        "X counts in the spell's mana value"
    );
}

#[test]
fn draw_and_lose_life_is_not_cast_at_a_life_total_it_would_end() {
    let db = db();
    let d = prep_db(&db, &["Swamp", "Visions of Villainy"]);
    let run = |life: i32| {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, 6, 'B');
        g.players[0].hand = vec![1];
        g.players[0].life = life;
        g.active = 0;
        ai::main_phase(&mut g, 0, false);
        ai::main_phase(&mut g, 0, true);
        g.active = 1;
        ai::end_of_turn(&mut g, 0, true);
        (g.players[0].alive, g.players[0].life)
    };
    let (alive, _) = run(2);
    assert!(
        alive,
        "Visions of Villainy (lose 2 life) isn't cast at 2 life"
    );
    let (_, life) = run(20);
    assert_eq!(life, 18, "at 20 life it is cast");
}

// ------------------------------------------------------------ control play

#[test]
fn ai_counterspell_with_a_rider_waits_for_a_spell() {
    // "Counter target spell. If that spell's mana value was 2 or less, recruit": nothing to
    // counter in our main phase or at an end step, so it stays in hand - and still counters.
    let db = db();
    let d0 = prep_db(&db, &["Island", "Sound the Trumpets"]);
    let d1 = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample",
            Some(("8", "8")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 6, 'U');
    g.players[0].hand = vec![1];
    assert_eq!(ai::spell_value(&g, 0, 1, false, false), 0.0);
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    ai::end_of_turn(&mut g, 0, true);
    assert_eq!(g.players[0].hand, vec![1], "not cast for its rider");
    assert_eq!(tapped_lands(&g, 0), 0);
    lands(&mut g, 1, 6, 'G');
    g.players[1].hand = vec![1];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert!(g.players[0].graveyard.contains(&1), "it countered the wurm");
    assert!(!g.perms.iter().any(|x| x.card == Some((1, 1))));
}

#[test]
fn ai_values_and_casts_propaganda() {
    // Its effect is only the attack tax (`SimCard::attack_tax`): worth something to the AI,
    // more with more attackers across the table.
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Propaganda").unwrap().clone(),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'U');
    g.players[0].hand = vec![1];
    let empty = ai::spell_value(&g, 0, 1, false, false);
    assert!(empty > 0.5, "worth something on an empty board: {}", empty);
    put(&mut g, 1, 2);
    put(&mut g, 1, 2);
    let facing = ai::spell_value(&g, 0, 1, false, false);
    assert!(
        facing > empty + 2.0,
        "two 4/4s across the table: {} vs {}",
        facing,
        empty
    );
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    assert!(g.players[0].hand.is_empty(), "Propaganda was cast");
    assert_eq!(g.attack_tax(0), 2);
}

#[test]
fn ai_x_spell_is_valued_and_cast_at_its_x() {
    // Exsanguinate with nothing else to cast: all the mana goes into X (not half of it), and
    // the value the plan used is that X's.
    let db = db();
    let d0 = prep_db(&db, &["Swamp", "Exsanguinate"]);
    let mut g = game(&[&d0, &d0]);
    lands(&mut g, 0, 8, 'B');
    g.players[0].hand = vec![1];
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    assert!(g.players[0].hand.is_empty(), "cast");
    assert_eq!(g.players[1].life, 30 - 6, "X = 6: all eight mana");
    assert_eq!(g.players[0].life, 30 + 6);
}

#[test]
fn ai_holds_up_only_a_counterspell_it_can_pay_for() {
    // A cheap creature or Sound the Trumpets' {1}{U}{U} kept open: with one blue source the
    // counter can't be cast on an opponent's turn, so the mana isn't held for it.
    let db = db();
    let mut cards: Vec<Card> = ["Swamp", "Island", "Sound the Trumpets"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    cards.push(card(
        "Rat",
        "{1}{B}",
        "Creature — Rat",
        "",
        Some(("1", "1")),
    ));
    let d = prep(&cards);
    for (islands, held) in [(1, false), (2, true)] {
        let mut g = game(&[&d, &d]);
        g.round = 10;
        lands(&mut g, 0, 4 - islands, 'B');
        lands(&mut g, 0, islands, 'U');
        g.players[0].hand = vec![2, 3];
        ai::main_phase(&mut g, 0, false);
        ai::main_phase(&mut g, 0, true);
        assert_eq!(
            g.players[0].hand.contains(&3),
            held,
            "{} Island(s): the Rat {}",
            islands,
            if held { "waits" } else { "is cast" }
        );
        assert!(g.players[0].hand.contains(&2), "the counter stays in hand");
    }
}

#[test]
fn ai_wipe_weighs_its_own_losses() {
    // Fumigate with two 4/4s of ours against a 5/5 and a 2/2: not worth it (our losses set
    // us back against the whole table); with the board the other way round, it is.
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Fumigate").unwrap().clone(),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
        card("Giant", "{4}{R}", "Creature — Giant", "", Some(("5", "5"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1];
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    put(&mut g, 1, 3);
    put(&mut g, 1, 4);
    let ahead = ai::spell_value(&g, 0, 1, false, false);
    assert!(ahead < 0.0, "a wipe while ahead: {}", ahead);
    let mut g = game(&[&d, &d]);
    g.players[0].hand = vec![1];
    put(&mut g, 0, 4);
    put(&mut g, 1, 2);
    put(&mut g, 1, 2);
    put(&mut g, 1, 3);
    let behind = ai::spell_value(&g, 0, 1, false, false);
    assert!(behind > 0.0, "a wipe while behind: {}", behind);
}

#[test]
fn confiscate_steals_an_opponents_best_permanent() {
    // "Enchant permanent / You control enchanted permanent": cast on an opponent's best
    // permanent (not one of ours), which becomes ours.
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Confiscate").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let d1 = prep(&[
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample",
            Some(("8", "8")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 6, 'U');
    let ours = put(&mut g, 0, 2);
    let wurm = put(&mut g, 1, 0);
    put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    assert!(ai::spell_value(&g, 0, 1, false, false) > 8.0);
    ai::main_phase(&mut g, 0, false);
    ai::main_phase(&mut g, 0, true);
    assert!(g.players[0].hand.is_empty(), "cast");
    let aura = g.perms.iter().find(|x| x.card == Some((0, 1))).unwrap();
    assert_eq!(aura.attached, Some(wurm));
    assert_eq!(perm(&g, wurm).ctrl, 0, "the wurm is ours");
    assert_eq!(perm(&g, ours).ctrl, 0);
}

#[test]
fn storm_keeps_flyers_off_its_controller() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Plains",
            "Storm, Windrider",
            "Spectral Sailor",
            "Savannah Lions",
        ],
    );
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let flyer = put(&mut g, 1, 2);
    let ground = put(&mut g, 1, 3);
    let my_lions = put(&mut g, 0, 3);
    for x in g.perms.iter_mut() {
        x.sick = false;
    }
    g.recalc();
    let fi = g.idx(flyer).unwrap();
    let gi = g.idx(ground).unwrap();
    assert!(
        !g.may_attack_player(fi, 0),
        "a flyer can't attack Storm's controller"
    );
    assert!(g.may_attack_player(gi, 0), "a ground creature still can");
    let li = g.idx(my_lions).unwrap();
    assert!(
        !g.can_block(fi, li),
        "a flyer can't block Storm's controller's creatures"
    );
    // In combat: the flyer stays home, the ground creature attacks.
    let life = g.players[0].life;
    g.active = 1;
    g.combat(1);
    assert!(
        g.players[0].life >= life - 2,
        "only the 2/1 ground attacker can get through"
    );
}

#[test]
fn bolt_bend_sends_removal_back_at_the_caster() {
    let db = db();
    let d0 = prep_db(&db, &["Swamp", "Hero's Downfall", "Savannah Lions"]);
    let d1 = prep_db(
        &db,
        &[
            "Mountain",
            "Bolt Bend",
            "Desert Were-Worm",
            "Ghalta, Primal Hunger",
        ],
    );
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 3, 'B');
    lands(&mut g, 1, 1, 'R');
    let lions = put(&mut g, 0, 2);
    let worm = put(&mut g, 1, 2);
    let ghalta = put(&mut g, 1, 3);
    // Player 1 holds Bolt Bend ({R} with a power-4 creature out).
    g.players[1].hand.push(1);
    g.players[0].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        g.idx(ghalta).is_some(),
        "Bolt Bend saves the targeted Ghalta"
    );
    assert!(g.idx(worm).is_some());
    assert!(
        g.idx(lions).is_none(),
        "the Downfall hits the caster's creature instead"
    );
    assert!(g.players[1].hand.is_empty(), "Bolt Bend was cast");
}

#[test]
fn duskwatch_hunter_cant_be_blocked_by_tokens() {
    let db = db();
    let d = prep_db(&db, &["Forest", "Duskwatch Hunter", "Savannah Lions"]);
    let mut g = game(&[&d, &d]);
    let hunter = put(&mut g, 0, 1);
    let lions = put(&mut g, 1, 2);
    let tok = token(&mut g, 1, 2);
    let (h, l, t) = (
        g.idx(hunter).unwrap(),
        g.idx(lions).unwrap(),
        g.idx(tok).unwrap(),
    );
    assert!(!g.can_block(t, h), "a token can't block Duskwatch Hunter");
    assert!(g.can_block(l, h), "a nontoken creature can");
}

#[test]
fn cant_be_blocked_by_more_than_one_creature() {
    let d0 = prep(&[card(
        "The Tiger God",
        "{3}{G}",
        "Legendary Creature — Cat God",
        "The Tiger God can't be blocked by more than one creature.",
        Some(("4", "4")),
    )]);
    let d1 = prep(&[card(
        "Ogre",
        "{2}{R}",
        "Creature — Ogre",
        "",
        Some(("3", "3")),
    )]);
    let mut g = game(&[&d0, &d1]);
    let god = put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    put(&mut g, 1, 0);
    // At 4 life the defender must stop it, and two Ogres would kill it.
    g.players[1].life = 4;
    let at = vec![Attack {
        attacker: god,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    let blocks = ai::declare_blocks(&g, 1, &at);
    assert_eq!(blocks.len(), 2, "the AI would like to double-block");
    g.active = 0;
    g.combat(0);
    assert!(
        g.idx(god).is_some(),
        "only one Ogre may block: the god survives"
    );
    assert_eq!(g.players[1].life, 4, "but it is blocked");
}

#[test]
fn vizier_casts_creatures_from_the_top_with_any_mana() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Plains",
            "Vizier of the Menagerie",
            "Gigantosaurus",
            "Mountain",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 5, 'W');
    g.players[0].library = vec![3, 3, 2].into();
    g.active = 0;
    assert!(
        !g.can_cast(0, Src::Top, CastOpts::default()),
        "no casting from the top without Vizier"
    );
    put(&mut g, 0, 1);
    g.recalc();
    assert!(
        g.can_cast(0, Src::Top, CastOpts::default()),
        "Gigantosaurus on top, paid with Plains"
    );
    assert!(g.cast(0, Src::Top, CastOpts::default()));
    assert_eq!(g.players[0].library, vec![3, 3]);
    assert!(g.perms.iter().any(|x| x.card == Some((0, 2))));
    // A land on top isn't a creature spell.
    assert!(!g.can_cast(0, Src::Top, CastOpts::default()));
}

#[test]
fn bards_company_has_flash_with_a_human() {
    let db = db();
    let d = prep_db(&db, &["Plains", "Bard's Company", "Raft Security Officer"]);
    let mut g = game(&[&d, &d]);
    let bard = &d.cards[1];
    assert!(!ai::has_flash(&g, 0, bard), "no Human: no flash");
    put(&mut g, 0, 2);
    assert!(ai::has_flash(&g, 0, bard), "with a Human it has flash");
}

/// Every special rule (`Effect::Rule`) the card reader can name is accounted for: played
/// when it resolves (an arm of `apply_rule`), played elsewhere (combat, casting, compiled
/// statics), or listed as not played with a reason. A new label fails this test until
/// someone decides which.
#[test]
fn every_special_rule_label_is_accounted_for() {
    let src = include_str!("resolve.rs");
    let body = src
        .split("fn apply_rule(")
        .nth(1)
        .expect("apply_rule in resolve.rs");
    for label in resolve::RULES_MODELLED {
        assert!(
            body.contains(&format!("\"{}\"", label)),
            "\"{}\" is in RULES_MODELLED but apply_rule has no arm for it",
            label
        );
    }
    let accounted = |l: &str| {
        resolve::rule_modelled(l)
            || l.starts_with("its controller gets a ")
            || resolve::RULES_ELSEWHERE.iter().any(|r| r.0 == l)
            || resolve::RULES_NOT_PLAYED.iter().any(|r| r.0 == l)
    };
    for (_, label) in crate::abilities::RULES {
        assert!(
            accounted(label),
            "special rule \"{}\" unaccounted for",
            label
        );
    }
    let db = db();
    for card in db.cards.iter().filter(|c| !crate::sets::unfinished(c)) {
        let c = compile(card);
        let back = c.back.iter().flat_map(|b| b.abilities.iter());
        for a in c.abilities.iter().chain(back) {
            for e in &a.effects {
                if let crate::abilities::Effect::Rule(l) = e {
                    assert!(
                        accounted(l),
                        "{}: special rule \"{}\" unaccounted for",
                        card.name,
                        l
                    );
                }
            }
        }
    }
}

#[test]
fn paid_enter_trigger_in_hand_does_not_recurse_in_combat() {
    // Lich's Relic ("When this Equipment enters, you may pay {2}") in hand during our own
    // combat: valuing the rest of the turn values the Relic, whose paid trigger priced its
    // {2} against the rest of the turn again - without end (a stack overflow in real games
    // when Grim Reaper's attack trigger asked what its {3}{B} costs).
    let db = db();
    let mut d = prep_db(&db, &["Lich's Relic", "Grim Reaper, Lethal Legionnaire"]);
    d.cards.push(compile(&Card::basic_land("Swamp", 'B')));
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 7, 'B');
    put(&mut g, 1, 1); // something for the Relic to destroy
    g.players[0].hand.push(0);
    g.active = 0;
    g.in_combat = true;
    let loss = ai::post_combat_loss(&g, 0, 4);
    assert!(loss.is_finite() && loss >= 0.0);
    assert!(!g.ext.planning_rest.get(), "the guard is released");
    // The Relic is still what the rest of the turn would cast: spending all 7 costs it.
    assert!(ai::post_combat_loss(&g, 0, 7) > 0.0);
}

#[test]
fn ai_casts_a_creature_before_combat_when_it_pumps_the_team() {
    // Black Panther, Vanguard: "whenever another nontoken Hero you control enters, ...
    // creatures you control get +1/+1 until end of turn". A Hero in hand is cast before
    // combat (game logs: Heroes held both Heroes until after a full swing that lost two
    // creatures); a non-Hero still waits until after combat.
    let db = db();
    let mut d = prep_db(&db, &["Black Panther, Vanguard"]);
    d.cards.push(compile(&Card::basic_land("Forest", 'G')));
    d.cards.push(compile(&card(
        "Recruit",
        "{1}{G}",
        "Creature — Human Hero",
        "",
        Some(("2", "2")),
    )));
    d.cards.push(compile(&card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    )));
    let on = |g: &Game, idx: u16| {
        g.perms
            .iter()
            .any(|x| x.ctrl == 0 && x.card.is_some_and(|c| c.1 == idx))
    };
    for (idx, before) in [(2u16, true), (3u16, false)] {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, 2, 'G');
        put(&mut g, 0, 0);
        g.active = 0;
        g.players[0].hand = vec![idx];
        ai::main_phase(&mut g, 0, false);
        assert_eq!(on(&g, idx), before, "card {} cast before combat", idx);
    }
}

#[test]
fn ai_casts_an_attack_trigger_creature_before_combat() {
    // Ingris Stingerquill ("whenever a creature you control attacks, that creature deals 1
    // damage to each opponent"): cast before combat, this turn's attackers trigger it.
    let db = db();
    let mut d = prep_db(&db, &["Ingris Stingerquill"]);
    d.cards.push(compile(&Card::basic_land("Mountain", 'R')));
    d.cards.push(compile(&Card::basic_land("Swamp", 'B')));
    d.cards.push(compile(&card(
        "Bear",
        "{1}{G}",
        "Creature — Bear",
        "",
        Some(("2", "2")),
    )));
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    lands(&mut g, 0, 1, 'B');
    put(&mut g, 0, 3);
    g.active = 0;
    g.players[0].hand = vec![0];
    ai::main_phase(&mut g, 0, false);
    assert!(
        g.perms
            .iter()
            .any(|x| x.ctrl == 0 && x.card.is_some_and(|c| c.1 == 0)),
        "Ingris cast before combat"
    );
}

#[test]
fn enters_prepared_creature_is_prepared() {
    // "This creature enters prepared." (Semester Foreseer, Prudent Fateseer, Pyre Rhymer):
    // its spell copy can be cast once it's on the battlefield.
    let db = db();
    let d = prep_db(&db, &["Semester Foreseer", "Woodwork Prodigy"]);
    let mut g = game(&[&d, &d]);
    let id = put(&mut g, 0, 0);
    assert!(perm(&g, id).prepared, "enters prepared");
    let other = put(&mut g, 0, 1);
    assert!(!perm(&g, other).prepared, "only at its upkeep");
}

#[test]
fn symmetric_wheel_counts_the_opponents_refill() {
    // Variable Chaser's prepared Arc of Fortune ("each player may discard their hand and
    // draw seven cards"): with five cards in our hand and three opponents on empty hands it
    // refills them by 21 cards and us by 2 - not cast (it was valued as our drawing seven).
    let db = db();
    let mut d = prep_db(&db, &["Variable Chaser"]);
    d.cards.push(compile(&Card::basic_land("Island", 'U')));
    let mut g = Game::new(&[&d, &d, &d, &d], &Rules::default(), Rng::new(7));
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![1; 30].into();
        p.command.clear();
    }
    g.round = 5;
    lands(&mut g, 0, 3, 'U');
    let id = put(&mut g, 0, 0);
    assert!(perm(&g, id).prepared);
    g.active = 0;
    g.players[0].hand = vec![1; 5];
    ai::main_phase(&mut g, 0, true);
    assert!(perm(&g, id).prepared, "the wheel isn't cast");
    // Our hand empty, theirs full: worth it.
    g.players[0].hand.clear();
    for o in 1..4 {
        g.players[o].hand = vec![1; 7];
    }
    ai::main_phase(&mut g, 0, true);
    assert!(!perm(&g, id).prepared, "the wheel is cast");
}

#[test]
fn ai_casts_a_rock_first_when_its_mana_pays_for_the_rest() {
    // Three lands, Mind Stone ({2}, taps for {C}) and a 2-drop: Mind Stone first, then the
    // 2-drop with the last land and the Stone's own mana (it was planned at its full cost,
    // so only the 2-drop was cast and the Stone waited).
    let db = db();
    let mut d = prep_db(&db, &["Mind Stone"]);
    d.cards.push(compile(&Card::basic_land("Mountain", 'R')));
    d.cards.push(compile(&card(
        "Drake",
        "{1}{R}",
        "Creature — Drake",
        "Flying, haste",
        Some(("3", "3")),
    )));
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'R');
    g.active = 0;
    g.players[0].hand = vec![0, 2];
    ai::main_phase(&mut g, 0, true);
    assert!(
        g.players[0].hand.is_empty(),
        "both cast: {:?}",
        g.players[0].hand
    );
}

#[test]
fn red_hulk_enrage_damage_grows_with_his_counters() {
    let db = db();
    let d = deck(&db, &["Red Hulk", "Island"]);
    let mut g = game(&[&d, &d]);
    let hulk = put(&mut g, 0, 0);
    let life0 = g.players[1].life;
    // Two separate hits: the first leaves one counter (1 damage), the second two (2 damage).
    for _ in 0..2 {
        let i = g.idx(hulk).unwrap();
        g.perms[i].damage = 0;
        g.emit(Ev::Damaged, 0, Some(hulk));
        g.run_pending();
    }
    assert_eq!(perm(&g, hulk).counters, 2);
    let dealt: i32 = (life0 - g.players[1].life)
        + g.perms
            .iter()
            .filter(|x| x.ctrl == 1)
            .map(|x| x.damage as i32)
            .sum::<i32>();
    assert_eq!(dealt, 3, "1 damage, then 2");
}

/// "At the beginning of combat on your turn" is your turn only, even when the rest of the
/// "Whenever you cast a spell that targets one or more creatures" (Storm, Windrider) needs a
/// spell that targets a creature: Visions of Villainy (draw two, no target) set it off.
#[test]
fn storm_needs_a_spell_that_targets_a_creature() {
    let db = crate::db::CardDb::load(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/cards.json"),
    )
    .unwrap();
    let c = compile(db.get("Storm, Windrider").unwrap());
    let targets = c
        .abilities
        .iter()
        .find_map(|a| match &a.trig {
            Trig::Event(_, f) if f.targets != 0 => Some(f.targets),
            _ => None,
        })
        .expect("Storm's cast trigger filters on the spell's targets");
    assert!(targets & (TGT_OWN_CREATURE | TGT_OPP_CREATURE) != 0);
    let visions = compile(db.get("Visions of Villainy").unwrap());
    assert_eq!(
        visions.spell_targets & 0x0F,
        0,
        "Visions of Villainy targets nothing"
    );
}

/// text says "each combat" (Alien Invasion's token "attacks each combat if able" made it
/// fire on every player's combat: four tokens a round).
#[test]
fn combat_on_your_turn_is_yours_only() {
    let db = crate::db::CardDb::load(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/cards.json"),
    )
    .unwrap();
    let c = compile(db.get("Alien Invasion").unwrap());
    let phase = c
        .abilities
        .iter()
        .find_map(|a| match a.trig {
            Trig::Phase { any_player, .. } => Some(any_player),
            _ => None,
        })
        .expect("a beginning-of-combat trigger");
    assert!(!phase, "Alien Invasion triggers on every player's combat");
}

/// Hoarding Dragon: the artifact it finds waits in exile (not in hand), and when the Dragon
/// dies that card - not whatever was exiled last - goes to its owner's hand.
#[test]
fn hoarding_dragon_exiles_the_artifact_until_it_dies() {
    let db = db();
    let d = prep_db(&db, &["Hoarding Dragon", "Mind Stone", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![2, 2, 1, 2].into();
    let dragon = put(&mut g, 0, 0);
    assert!(g.players[0].hand.is_empty(), "the artifact is not in hand");
    assert_eq!(g.players[0].exile, vec![1], "it is exiled");
    assert_eq!(g.players[0].library.len(), 3);
    g.players[0].exile.push(2); // something else exiled later
    g.destroy(g.idx(dragon).unwrap());
    g.run_pending();
    g.sba();
    assert_eq!(g.players[0].hand, vec![1], "the Dragon's card comes back");
    assert_eq!(g.players[0].exile, vec![2], "the other exiled card stays");
}

/// Draconic Visitor: artifact tokens become 5/5 flying Dragons one for one; other tokens
/// are created as usual (it was read as a doubler of every token).
#[test]
fn draconic_visitor_turns_artifact_tokens_into_dragons() {
    let db = db();
    let d = prep_db(&db, &["Draconic Visitor", "Dragon Fodder"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    fire_card(&mut g, 1, 0, None);
    let goblins = g.perms.iter().filter(|x| x.tok != Tok::None).count();
    assert_eq!(goblins, 2, "Goblin tokens are not doubled");
    let id = g.make_item(0, "treasure").unwrap();
    g.recalc();
    let x = perm(&g, id);
    assert!(x.is_creature() && x.has(FLYING), "a Dragon, not a Treasure");
    assert_eq!((x.p, x.t), (5, 5));
    assert_eq!(x.subtypes, vec!["dragon".to_string()]);
    // The opponent's Treasures are still Treasures.
    let id = g.make_item(1, "treasure").unwrap();
    assert!(!perm(&g, id).is_creature());
}

/// Bard, King of Dale: every draw but the first of your own draw step is two cards.
#[test]
fn bard_doubles_draws_except_the_draw_step() {
    let db = db();
    let d = prep_db(&db, &["Mountain", "Bard, King of Dale"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    g.draw(0, 1);
    assert_eq!(g.players[0].hand.len(), 2, "a draw is two cards");
    g.draw(1, 1);
    assert_eq!(g.players[1].hand.len(), 1, "not for the opponent");
    g.players[0].hand.clear();
    let before = g.players[0].library.len();
    g.take_turn(0, false);
    assert_eq!(
        before - g.players[0].library.len(),
        1,
        "the draw step's card is one card"
    );
}

/// Hex Magic: the hand is exiled, that many cards are drawn (it drew a flat three and kept
/// the hand), and the exiled cards may be played until the end of your next turn.
#[test]
fn hex_magic_exiles_the_hand_and_draws_that_many() {
    let db = db();
    let d = prep_db(&db, &["Mountain", "Hex Magic", "Mind Stone"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].hand = vec![2, 2];
    fire_card(&mut g, 1, 0, None);
    assert_eq!(g.players[0].hand, vec![0, 0], "two new cards");
    assert_eq!(g.players[0].exile, vec![2, 2], "the old hand is exiled");
    assert_eq!(g.players[0].playable.len(), 2, "and may be played");
    assert_eq!(g.players[0].playable[0].until.0, g.round + 1);
    // With an empty hand nothing is drawn.
    g.players[0].hand.clear();
    fire_card(&mut g, 1, 0, None);
    assert!(g.players[0].hand.is_empty());
}

/// Desert Were-Worm: "untap all attacking creatures" untaps every attacker (it untapped
/// one), and an attack with less than 12 power doesn't use up the turn's trigger.
#[test]
fn desert_were_worm_untaps_every_attacker() {
    let db = db();
    let d = prep_db(&db, &["Desert Were-Worm", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let worm = put(&mut g, 0, 0);
    let a = token(&mut g, 0, 6);
    let b = token(&mut g, 0, 6);
    let home = token(&mut g, 0, 1);
    g.recalc();
    // A small attack first: no trigger, and it stays available.
    let i = g.idx(a).unwrap();
    g.perms[i].attacking = true;
    g.emit(Ev::OthersAttack, 0, None);
    g.run_pending();
    assert_eq!(perm(&g, worm).fired, 0, "6 power is not 12");
    for id in [a, b, home] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
        g.perms[i].attacking = id != home;
    }
    g.emit(Ev::OthersAttack, 0, None);
    g.run_pending();
    assert!(!perm(&g, a).tapped && !perm(&g, b).tapped, "both attackers");
    assert!(perm(&g, home).tapped, "not the creature that stayed home");
}

/// Captain America, Living Legend: each creature you control untaps the first time it
/// becomes tapped on your turn (every attacker, a creature tapped for a cost), not the
/// second time, and not on other players' turns.
#[test]
fn captain_america_untaps_each_creature_on_its_first_tap() {
    let db = db();
    let d = prep_db(&db, &["Captain America, Living Legend", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let a = token(&mut g, 0, 2);
    let b = token(&mut g, 0, 2);
    for id in [a, b] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
        g.became_tapped(id);
    }
    g.run_pending();
    assert!(!perm(&g, a).tapped && !perm(&g, b).tapped, "both untap");
    let i = g.idx(a).unwrap();
    g.perms[i].tapped = true;
    g.became_tapped(a);
    g.run_pending();
    assert!(perm(&g, a).tapped, "the second tap stays");
    // An opponent's turn: nothing.
    g.active = 1;
    for x in g.perms.iter_mut() {
        x.taps = 0;
    }
    let i = g.idx(b).unwrap();
    g.perms[i].tapped = true;
    g.became_tapped(b);
    g.run_pending();
    assert!(perm(&g, b).tapped, "only during your turn");
}

/// "Untap it" is the creature the effect before targeted (Panther Pounce) or the equipped
/// creature (S.H.I.E.L.D. Spy Kit), not the controller's best tapped creature.
#[test]
fn untap_it_is_the_creature_already_named() {
    let db = db();
    let d = prep_db(&db, &["S.H.I.E.L.D. Spy Kit", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let kit = put(&mut g, 0, 0);
    let small = token(&mut g, 0, 1);
    let big = token(&mut g, 0, 7);
    let i = g.idx(kit).unwrap();
    g.perms[i].attached = Some(small);
    for id in [small, big] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
    }
    let i = g.idx(small).unwrap();
    g.perms[i].attacking = true;
    let k = ability_of(&g, kit, |a| a.text.contains("attacks alone"));
    fire(&mut g, kit, k);
    assert!(!perm(&g, small).tapped, "the equipped creature untaps");
    assert!(perm(&g, big).tapped, "nothing else does");
}

/// Bolg's Company: "{T}, Sacrifice another Goblin: Add {B}{R}" is not a free mana source
/// (it tapped for two mana every turn and sacrificed nothing).
#[test]
fn bolgs_company_is_not_free_mana() {
    let db = db();
    let d = prep_db(&db, &["Bolg's Company", "Mountain"]);
    assert!(!d.cards[0].mana_ability);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    put(&mut g, 0, 0);
    assert_eq!(g.mana_available(0), 2, "only the two lands");
}

/// Powerful Broker: one target gets another counter of each kind, not every permanent.
#[test]
fn powerful_broker_adds_counters_to_one_target() {
    let db = db();
    let d = prep_db(&db, &["Powerful Broker", "Mountain"]);
    let mut g = game(&[&d, &d]);
    let broker = put(&mut g, 0, 0);
    let a = token(&mut g, 0, 2);
    let b = token(&mut g, 0, 2);
    for id in [a, b] {
        let i = g.idx(id).unwrap();
        g.perms[i].counters = 1;
    }
    g.players[1].poison = 1;
    fire(&mut g, broker, 0);
    let total = perm(&g, a).counters + perm(&g, b).counters;
    assert_eq!(total, 3, "one of the two gets a counter");
    assert_eq!(g.players[1].poison, 1, "and the poisoned opponent none");
}

/// Hawkeye, Young Avenger: noncombat damage from your sources to opponents and their
/// permanents is increased by his power.
#[test]
fn hawkeye_young_avenger_adds_his_power_to_noncombat_damage() {
    let db = db();
    let d = prep_db(&db, &["Hawkeye, Young Avenger", "Lightning Strike"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let wall = token(&mut g, 1, 9);
    g.recalc();
    fire_card(&mut g, 1, 0, None);
    let dealt = (30 - g.players[1].life) + perm(&g, wall).damage as i32;
    assert_eq!(dealt, 5, "3 + Hawkeye's power 2");
}

/// Beorn's Hospitality as a Bear: its power and toughness follow the number of lands (they
/// were counted once, when the ability resolved).
#[test]
fn beorns_hospitality_follows_the_land_count() {
    let db = db();
    let d = prep_db(&db, &["Beorn's Hospitality", "Forest"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 3, 'G');
    let bear = put(&mut g, 0, 0);
    let k = ability_of(&g, bear, |a| a.text.contains("becomes a bear"));
    fire(&mut g, bear, k);
    assert!(perm(&g, bear).is_creature());
    assert_eq!((perm(&g, bear).p, perm(&g, bear).t), (3, 3));
    lands(&mut g, 0, 2, 'G');
    g.recalc();
    // (Its own landfall put a +1/+1 counter on it for each of the two.)
    let x = perm(&g, bear);
    assert_eq!(
        (x.p - x.counters, x.t - x.counters),
        (5, 5),
        "two more lands"
    );
}

/// Vow to Erebor: "if it's a Dwarf, you may attach an Equipment you control to it" - not
/// to another kind of creature.
#[test]
fn vow_to_erebor_attaches_only_to_a_dwarf() {
    let db = db();
    let d = prep_db(&db, &["Vow to Erebor", "Basilisk Collar", "Axgard Cavalry"]);
    let mut g = game(&[&d, &d]);
    let collar = put(&mut g, 0, 1);
    let elf = token(&mut g, 0, 3);
    fire_card(&mut g, 0, 0, None);
    assert_eq!(perm(&g, elf).temp_p, 2, "the token is pumped");
    assert_eq!(perm(&g, collar).attached, None, "but it's no Dwarf");
    let mut g = game(&[&d, &d]);
    let collar = put(&mut g, 0, 1);
    let dwarf = put(&mut g, 0, 2);
    fire_card(&mut g, 0, 0, None);
    assert_eq!(perm(&g, collar).attached, Some(dwarf));
}

/// The Sentry's token for an opponent is The Void: legendary, and it attacks each combat
/// if able (it was a plain 5/5 that could stay home).
#[test]
fn the_void_must_attack() {
    let db = db();
    let d = prep_db(&db, &["The Sentry, Golden Guardian"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let i = g
        .perms
        .iter()
        .position(|x| x.ctrl == 1 && x.is_token())
        .expect("The Void");
    assert!(g.must_attack(i), "attacks each combat if able");
    assert!(g.perms[i].is(T_LEGENDARY));
    assert!(g.perms[i].has(FLYING) && g.perms[i].has(INDESTRUCTIBLE));
}

/// Garruk, Veiled Butcher: [-2] makes the Beast only if you sacrificed a creature; [-3]
/// draws a card for each opponent who didn't discard two nonland cards.
#[test]
fn garruk_veiled_butcher_counts_what_happened() {
    let db = db();
    let d = prep_db(&db, &["Garruk, Veiled Butcher", "Swamp", "Mind Stone"]);
    let mut g = game(&[&d, &d]);
    let garruk = put(&mut g, 0, 0);
    let k = ability_of(&g, garruk, |a| a.text.starts_with("[-2]"));
    fire(&mut g, garruk, k);
    assert!(
        !g.perms.iter().any(|x| x.is_token()),
        "no creature sacrificed, no Beast"
    );
    token(&mut g, 0, 1);
    fire(&mut g, garruk, k);
    assert!(g.perms.iter().any(|x| x.is_token() && x.base_p == 4));
    let k = ability_of(&g, garruk, |a| a.text.starts_with("[-3]"));
    g.players[1].hand = vec![2, 2, 2];
    fire(&mut g, garruk, k);
    assert_eq!(g.players[0].hand.len(), 0, "two nonland cards: no card");
    g.players[1].hand = vec![1, 2];
    fire(&mut g, garruk, k);
    assert_eq!(g.players[0].hand.len(), 1, "a land among them: a card");
}

/// Fblthp, Impossibly Lost: with the library empty after the draw you win, even when the
/// draw came from an empty library (that made its controller lose).
#[test]
fn fblthp_wins_with_an_empty_library() {
    let db = db();
    let d = prep_db(&db, &["Fblthp, Impossibly Lost", "Island"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let f = put(&mut g, 0, 0);
    let k = ability_of(&g, f, |a| a.text.contains("you win the game"));
    fire(&mut g, f, k);
    assert!(g.players[1].alive, "cards left in the library: no win");
    let f = put(&mut g, 0, 0);
    g.players[0].library = vec![1].into();
    fire(&mut g, f, k);
    assert!(
        g.players[0].alive,
        "drawing from the empty library doesn't lose"
    );
    assert!(!g.players[1].alive, "you win the game");
}

/// The Mighty Thor, Jane Foster: the exiled card returns to the battlefield tapped.
#[test]
fn mighty_thor_returns_the_card_tapped() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "The Mighty Thor, Jane Foster",
            "The Sentry, Golden Guardian",
        ],
    );
    let mut g = game(&[&d, &d]);
    let thor = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let born = g.perms.iter().map(|x| x.id).max().unwrap();
    let k = ability_of(&g, thor, |a| a.text.contains("whenever ~ attacks"));
    fire(&mut g, thor, k);
    let sentry = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("The Sentry is back");
    assert!(sentry.id > born, "it left and came back");
    assert!(sentry.tapped, "tapped");
}

/// Echo copies an ability on the stack: never one that resolved on an earlier turn.
#[test]
fn echo_forgets_abilities_of_earlier_turns() {
    let db = db();
    let d = prep_db(&db, &["The Sentry, Golden Guardian"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    assert!(g.players[0].last_ability.is_some());
    g.begin_turn_extra();
    assert!(g.players[0].last_ability.is_none());
}

/// Enlightened Confidant: a card surveilled into the graveyard with mana value up to the
/// life gained this turn goes to hand.
#[test]
fn enlightened_confidant_takes_the_surveilled_card() {
    let db = db();
    let d = prep_db(&db, &["Enlightened Confidant", "Plains"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 12, 'W');
    let c = put(&mut g, 0, 0);
    g.players[0].hand = vec![1; 6];
    g.players[0].library = vec![0, 0, 1].into(); // a thirteenth land on top: binned
    g.players[0].life_gained_turn = 2;
    let k = ability_of(&g, c, |a| a.text.contains("surveil"));
    fire(&mut g, c, k);
    assert!(
        g.players[0].graveyard.is_empty(),
        "nothing stays in the graveyard"
    );
    if g.players[0].library.len() == 2 {
        assert_eq!(g.players[0].hand.len(), 7, "the binned card is in hand");
    }
}

/// Dread Summons: a tapped Zombie for each creature card actually milled, from every
/// library (it made X untapped ones).
#[test]
fn dread_summons_counts_the_creature_cards_milled() {
    let db = db();
    let d = prep_db(&db, &["Dread Summons", "Swamp", "Enlightened Confidant"]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![2, 1].into();
    g.players[1].library = vec![2, 2, 1].into();
    fire_card(&mut g, 0, 0, None);
    let zombies: Vec<&Perm> = g.perms.iter().filter(|x| x.is_token()).collect();
    assert_eq!(zombies.len(), 3, "three creature cards were milled");
    assert!(zombies.iter().all(|x| x.tapped && x.ctrl == 0));
}

/// Overwrite the Multiverse: empower Jace by the number of creatures exiled.
#[test]
fn overwrite_the_multiverse_counts_the_exiled_creatures() {
    let db = db();
    let d = prep_db(&db, &["Overwrite the Multiverse", "Swamp"]);
    let mut g = game(&[&d, &d]);
    token(&mut g, 0, 2);
    token(&mut g, 1, 2);
    fire_card(&mut g, 0, 0, None);
    let jace = g
        .perms
        .iter()
        .find(|x| x.tok == Tok::Jace)
        .expect("a Jace token");
    assert_eq!(jace.loyalty, 2, "two creatures were exiled");
}

/// Cloak and Dagger: a card taken from the hand comes back to that hand when they leave.
#[test]
fn cloak_and_dagger_give_the_hand_card_back() {
    let db = db();
    let d = prep_db(
        &db,
        &["Cloak and Dagger, Entwined", "The Sentry, Golden Guardian"],
    );
    let mut g = game(&[&d, &d]);
    g.players[1].hand = vec![1];
    let cd = put(&mut g, 0, 0);
    assert!(g.players[1].hand.is_empty() && g.players[1].exile == vec![1]);
    g.destroy(g.idx(cd).unwrap());
    g.run_pending();
    assert_eq!(g.players[1].hand, vec![1], "back in hand");
    assert!(g.players[1].exile.is_empty());
}

/// Prophesied End: the controller draws only if the creature wasn't attacking.
#[test]
fn prophesied_end_gives_no_card_for_an_attacker() {
    let db = db();
    let d = prep_db(&db, &["Prophesied End", "Plains"]);
    let mut g = game(&[&d, &d]);
    let a = token(&mut g, 1, 4);
    let i = g.idx(a).unwrap();
    g.perms[i].attacking = true;
    fire_card(&mut g, 0, 0, None);
    assert!(g.idx(a).is_none(), "destroyed");
    assert!(g.players[1].hand.is_empty(), "it was attacking: no card");
    token(&mut g, 1, 4);
    fire_card(&mut g, 0, 0, None);
    assert_eq!(g.players[1].hand.len(), 1, "not attacking: a card");
}

/// Spider-Man, To the Rescue: "you may tap him. When you do, another target nonattacking
/// creature you control gains indestructible" - he taps, and an attacker is no target.
#[test]
fn spider_man_taps_to_protect_a_nonattacking_creature() {
    let db = db();
    let d = prep_db(&db, &["Spider-Man, To the Rescue"]);
    let mut g = game(&[&d, &d]);
    let friend = token(&mut g, 0, 4);
    let spidey = put(&mut g, 0, 0);
    assert!(perm(&g, friend).has(INDESTRUCTIBLE));
    assert!(perm(&g, spidey).tapped, "Spider-Man tapped for it");
    let mut g = game(&[&d, &d]);
    let friend = token(&mut g, 0, 4);
    let i = g.idx(friend).unwrap();
    g.perms[i].attacking = true;
    put(&mut g, 0, 0);
    assert!(
        !perm(&g, friend).has(INDESTRUCTIBLE),
        "an attacker is no target"
    );
}

/// Crowd of True Believers needs a creature of yours attacking alone to be activated.
#[test]
fn crowd_of_true_believers_needs_a_lone_attacker() {
    let db = db();
    let d = prep_db(&db, &["Crowd of True Believers"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let crowd = put(&mut g, 0, 0);
    let a = token(&mut g, 0, 2);
    let b = token(&mut g, 0, 2);
    let i = g.idx(crowd).unwrap();
    assert!(g.activation_plan(0, i, 0).is_none(), "nothing attacks");
    for id in [a, b] {
        let j = g.idx(id).unwrap();
        g.perms[j].attacking = true;
    }
    assert!(
        g.activation_plan(0, i, 0).is_none(),
        "two attackers: not alone"
    );
    let j = g.idx(b).unwrap();
    g.perms[j].attacking = false;
    assert!(g.activation_plan(0, i, 0).is_some(), "one attacker");
}

/// Chromatic Lantern: lands you control tap for any colour.
#[test]
fn chromatic_lantern_lets_lands_make_any_colour() {
    let db = db();
    let d = prep_db(&db, &["Chromatic Lantern", "Mountain"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'R');
    assert!(!g.can_pay(0, &Mana::parse("{U}{U}")));
    let lantern = put(&mut g, 0, 0);
    let i = g.idx(lantern).unwrap();
    g.perms[i].tapped = true; // its own mana aside
    g.recalc();
    assert!(
        g.can_pay(0, &Mana::parse("{U}{G}")),
        "two Mountains, any colour"
    );
    assert!(
        !g.can_pay(1, &Mana::parse("{U}")),
        "not the opponent's lands"
    );
}

/// The Invincible Iron Man: an artifact card from hand comes onto the battlefield, and
/// an Equipment is attached to him.
#[test]
fn iron_man_puts_an_artifact_from_hand_onto_the_battlefield() {
    let db = db();
    let d = prep_db(&db, &["Tony Stark", "Basilisk Collar"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let tony = put(&mut g, 0, 0);
    let i = g.idx(tony).unwrap();
    g.perms[i].transformed = true;
    g.recalc();
    g.players[0].hand = vec![1];
    let k = ability_of(&g, tony, |a| {
        a.text.contains("artifact card from your hand")
    });
    fire(&mut g, tony, k);
    assert!(g.players[0].hand.is_empty(), "the Collar left the hand");
    let collar = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("on the battlefield");
    assert_eq!(collar.attached, Some(tony));
}

/// The Thing, Ben Grimm: "deal damage to a player" is any damage, also noncombat.
#[test]
fn the_thing_counts_noncombat_damage_from_heroes() {
    let db = db();
    let d = prep(&[
        db.get("The Thing, Ben Grimm").unwrap().clone(),
        card(
            "Zapper",
            "{R}",
            "Creature — Human Hero",
            "{T}: Zapper deals 1 damage to each opponent.",
            Some(("1", "1")),
        ),
        card(
            "Pinger",
            "{R}",
            "Creature — Human Wizard",
            "{T}: Pinger deals 1 damage to each opponent.",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let thing = put(&mut g, 0, 0);
    let zap = put(&mut g, 0, 1);
    let ping = put(&mut g, 0, 2);
    fire(&mut g, ping, 0);
    assert_eq!(perm(&g, thing).counters, 0, "the Wizard is no Hero");
    fire(&mut g, zap, 0);
    assert_eq!(g.players[1].life, 28);
    assert_eq!(
        perm(&g, thing).counters,
        2,
        "a Hero dealt damage to a player"
    );
}

/// Beast Within gives the Beast to the target's controller, also when the target wasn't
/// destroyed (it went to whoever controlled the last permanent to leave).
#[test]
fn beast_within_token_goes_to_the_targets_controller() {
    let db = db();
    let d = prep_db(&db, &["Beast Within", "Forest"]);
    let mut g = game(&[&d, &d]);
    // Something of ours left the battlefield earlier.
    let gone = token(&mut g, 0, 1);
    g.destroy(g.idx(gone).unwrap());
    let wall = token(&mut g, 1, 5);
    let i = g.idx(wall).unwrap();
    g.perms[i].shield = 1;
    g.recalc();
    fire_card(&mut g, 0, 0, None);
    assert!(g.idx(wall).is_some(), "the shield counter saved it");
    let beasts: Vec<u8> = g
        .perms
        .iter()
        .filter(|x| x.is_token() && x.base_p == 3)
        .map(|x| x.ctrl)
        .collect();
    assert_eq!(beasts, vec![1], "its controller gets the Beast");
}

/// Fake Your Own Death on a token: it can't come back, but the Treasure is still made.
#[test]
fn fake_your_own_death_on_a_token_still_makes_a_treasure() {
    let db = db();
    let d = prep_db(&db, &["Fake Your Own Death", "Swamp"]);
    let mut g = game(&[&d, &d]);
    let t = token(&mut g, 0, 2);
    fire_card(&mut g, 0, 0, None);
    g.destroy(g.idx(t).unwrap());
    g.run_pending();
    assert!(g.perms.iter().any(|x| x.tok == Tok::Treasure));
}

/// Super Intelligence on an opponent's creature: that player draws, in their upkeep.
#[test]
fn super_intelligence_draws_for_the_enchanted_creatures_controller() {
    let db = db();
    let d = prep_db(&db, &["Super Intelligence", "Island"]);
    let mut g = game(&[&d, &d]);
    let theirs = token(&mut g, 1, 2);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(theirs);
    let aura = g.perms[i].id;
    let k = ability_of(&g, aura, |a| a.text.contains("that player draws"));
    fire(&mut g, aura, k);
    assert_eq!(
        g.players[1].hand.len(),
        1,
        "the creature's controller draws"
    );
    assert!(g.players[0].hand.is_empty(), "not the Aura's controller");
}

/// Jiang Yanggu, Alone: a creature that is the only one attacking a player triggers him.
#[test]
fn jiang_yanggu_alone_sees_a_lone_attacker() {
    let db = db();
    let d = prep_db(&db, &["Jiang Yanggu, Alone", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let jiang = put(&mut g, 0, 0);
    let i = g.idx(jiang).unwrap();
    g.perms[i].tapped = true;
    let a = token(&mut g, 0, 7);
    g.recalc();
    g.players[0].hand = vec![1];
    g.combat(0);
    assert_eq!(perm(&g, a).counters, 1, "one card discarded this turn");
    // Two creatures at the same player: neither attacks alone.
    let b = token(&mut g, 0, 7);
    let c = token(&mut g, 0, 7);
    for id in [b, c] {
        let x = perm(&g, id).clone();
        g.perms
            .iter_mut()
            .for_each(|y| y.attacking = y.id == b || y.id == c);
        g.emit_about(Ev::OthersAttack, 0, &x);
    }
    g.run_pending();
    assert_eq!(perm(&g, b).counters + perm(&g, c).counters, 0);
}

/// Path of Ancestry: its mana spent on a creature spell that shares a creature type with
/// the commander scries 1.
#[test]
fn path_of_ancestry_scries_for_a_kindred_creature_spell() {
    let db = db();
    let d = prep_db(&db, &["Path of Ancestry", "Axgard Cavalry", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].px.identity = 0b11111;
    g.players[0].px.commander_types = vec!["elf".to_string()];
    lands(&mut g, 0, 1, 'R');
    let path = put(&mut g, 0, 0);
    let i = g.idx(path).unwrap();
    g.perms[i].tapped = false;
    g.players[0].hand = vec![1];
    g.players[0].scried_turn = false;
    assert!(g.cast(0, Src::Hand(0), Default::default()));
    assert!(
        !g.players[0].scried_turn,
        "an Elf commander: no shared type"
    );
    // A Dwarf commander: the Dwarf spell paid with the Path scries.
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    g.players[0].px.commander_types = vec!["dwarf".to_string()];
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), Default::default()));
    assert!(g.players[0].scried_turn, "scry 1");
}

/// Super Suit: "attach it to target creature you control. Untap that creature" untaps the
/// creature it was attached to.
#[test]
fn super_suit_untaps_the_creature_it_is_attached_to() {
    let db = db();
    let d = prep_db(&db, &["Super Suit"]);
    let mut g = game(&[&d, &d]);
    let a = token(&mut g, 0, 3);
    let i = g.idx(a).unwrap();
    g.perms[i].tapped = true;
    let suit = put(&mut g, 0, 0);
    assert_eq!(perm(&g, suit).attached, Some(a));
    assert!(!perm(&g, a).tapped);
}

// ------------------------------------------------------------ third card audit (batches 0, 2, 5)

/// Surveillance Room: "{1}, {T}: Add one mana of any color". With one other mana it pays a
/// coloured pip nothing else makes - the spell is cast - and two lands still make one mana.
#[test]
fn surveillance_room_casts_a_spell_of_a_colour_no_other_source_makes() {
    let db = db();
    let d = prep(&[
        db.get("Surveillance Room").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        card("Ghoul", "{1}{B}", "Creature — Zombie", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let room = put(&mut g, 0, 0);
    let mountain = put(&mut g, 0, 1);
    assert_eq!(g.mana_available(0), 2, "two lands: two mana, not three");
    g.players[0].hand = vec![3];
    assert!(
        !g.cast(0, Src::Hand(0), CastOpts::default()),
        "{{1}}{{B}} would need three mana through the filter"
    );
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "{{B}}");
    assert!(perm(&g, room).tapped && perm(&g, mountain).tapped);
    assert_eq!(g.mana_available(0), 0);
    assert_eq!(g.players[0].pool, 0, "nothing floats");
    // The bot does it on its own in its main phase.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    g.players[0].hand = vec![2];
    ai::main_phase(&mut g, 0, true);
    assert!(
        g.perms.iter().any(|x| x.ctrl == 0 && x.is_creature()),
        "the Rat is cast through the filter"
    );
}

/// Undercover Skrull: with two creature cards in the graveyard it "is all creature types".
#[test]
fn undercover_skrull_is_all_creature_types_with_two_creatures_in_the_graveyard() {
    let db = db();
    let d = prep(&[
        db.get("Undercover Skrull").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 0);
    let base = perm(&g, s).p;
    assert!(!perm(&g, s).subtypes.iter().any(|t| t == "dwarf"));
    g.players[0].graveyard = vec![1, 1];
    g.recalc();
    assert_eq!(perm(&g, s).p, base + 2);
    for t in ["dwarf", "hero", "villain", "elf"] {
        assert!(perm(&g, s).subtypes.iter().any(|x| x == t), "is a {}", t);
    }
    // The graveyard empties: only its printed types again.
    g.players[0].graveyard.clear();
    g.recalc();
    assert_eq!(perm(&g, s).p, base);
    assert!(!perm(&g, s).subtypes.iter().any(|t| t == "dwarf"));
    assert!(perm(&g, s).subtypes.iter().any(|t| t == "skrull"));
}

/// The other layer 4 path of design step L1 (review of PR 44): Undercover Skrull's "is all
/// creature types" applies before the anthem that reads types, in one `recalc` (CR 613.1d),
/// and stops when the condition does.
#[test]
fn undercover_skrull_gets_a_knight_anthem_in_the_same_recalc() {
    let db = db();
    let d = prep(&[
        db.get("Undercover Skrull").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Captain",
            "{1}{W}",
            "Creature — Human Knight",
            "Other Knights you control get +1/+1.",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    g.recalc();
    let base = perm(&g, s).p;
    assert!(!perm(&g, s).subtypes.iter().any(|t| t == "knight"));
    g.players[0].graveyard = vec![1, 1];
    g.recalc();
    assert!(perm(&g, s).subtypes.iter().any(|t| t == "knight"));
    assert_eq!(perm(&g, s).p, base + 2 + 1, "its own +2 and the Captain's +1 at once");
    g.players[0].graveyard.clear();
    g.recalc();
    assert_eq!(perm(&g, s).p, base);
}

/// Fin Fang Foom: "an instant or sorcery spell that targets an artifact or land" is about
/// what the spell targets as cast - Disenchant aimed at an enchantment isn't one.
#[test]
fn fin_fang_foom_needs_a_spell_that_really_targets_an_artifact_or_land() {
    let db = db();
    let d0 = prep_db(&db, &["Fin Fang Foom", "Disenchant", "Plains"]);
    let d1 = prep(&[
        card("Banner", "{1}", "Enchantment", "", None),
        card("Relic", "{1}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let foom = put(&mut g, 0, 0);
    lands(&mut g, 0, 4, 'W');
    let banner = put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(banner).is_none(), "the enchantment is destroyed");
    assert_eq!(perm(&g, foom).counters, 0, "an enchantment: no trigger");
    let relic = put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(relic).is_none());
    assert_eq!(perm(&g, foom).counters, 2, "an artifact: two counters");
}

/// Gnarlback Rhino: "a spell that targets Gnarlback Rhino" is that very creature, not any
/// creature its controller controls.
#[test]
fn gnarlback_rhino_draws_only_for_spells_that_target_it() {
    let db = db();
    let d = prep_db(&db, &["Gnarlback Rhino", "Giant Growth", "Forest"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let rhino = put(&mut g, 0, 0);
    let other = token(&mut g, 0, 2);
    lands(&mut g, 0, 2, 'G');
    g.players[0].hand = vec![1];
    g.focus = Some(other);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, other).p, 5, "Giant Growth on the token");
    assert_eq!(g.players[0].hand.len(), 0, "another creature: no card");
    g.players[0].hand = vec![1];
    g.focus = Some(rhino);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert_eq!(perm(&g, rhino).p, 7);
    assert_eq!(g.players[0].hand.len(), 1, "the Rhino itself: draw a card");
}

/// Speedball: "whenever a player casts a spell that targets Speedball, he gets +2/+2" - any
/// player's spell, only when Speedball is a target, and before the spell resolves.
#[test]
fn speedball_grows_when_a_spell_targets_him() {
    let db = db();
    let d0 = prep_db(&db, &["Speedball, New Warrior", "Giant Growth", "Forest"]);
    let d1 = prep_db(&db, &["Last Gasp", "Swamp"]);
    let c = compile(db.get("Speedball, New Warrior").unwrap());
    assert!(
        c.abilities.iter().any(
            |a| matches!(&a.trig, Trig::Event(Ev::Cast, f) if f.targets != 0 && f.yours.is_none())
        ),
        "a cast trigger with a target filter, for any player's spell"
    );
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let ball = put(&mut g, 0, 0);
    let other = token(&mut g, 0, 3);
    lands(&mut g, 0, 1, 'G');
    lands(&mut g, 1, 2, 'B');
    // His controller's Giant Growth on another creature: nothing.
    g.players[0].hand = vec![1];
    g.focus = Some(other);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert_eq!(perm(&g, other).p, 6);
    assert_eq!(perm(&g, ball).p, 2, "not targeted: no +2/+2");
    // An opponent's Last Gasp (-3/-3) on him: +2/+2 first, a 1/1 survives.
    g.players[1].hand = vec![0];
    g.focus = Some(ball);
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert_eq!(
        (perm(&g, ball).p, perm(&g, ball).t),
        (1, 1),
        "+2/+2, then -3/-3"
    );
}

/// "A spell that targets a creature you control" (Colleen Wing) and "... an opponent or a
/// creature an opponent controls" (Danitha, Spear of Agony) look at the real target:
/// Lightning Strike ("any target") aimed at an opposing creature is the second, not the first.
#[test]
fn spell_target_triggers_look_at_the_actual_target() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Colleen Wing, Street Samurai",
            "Danitha, Spear of Agony",
            "Lightning Strike",
            "Mountain",
            "Giant Growth",
            "Visions of Villainy",
            "Storm, Windrider",
            "Forest",
            "Swamp",
        ],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let colleen = put(&mut g, 0, 0);
    let danitha = put(&mut g, 0, 1);
    let storm = put(&mut g, 0, 6);
    lands(&mut g, 0, 8, 'R');
    let ogre = token(&mut g, 1, 3);
    g.players[0].hand = vec![2];
    g.focus = Some(ogre);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert!(g.idx(ogre).is_none(), "3 damage to the opposing 3/3");
    assert_eq!(perm(&g, colleen).counters, 0, "not a creature you control");
    assert_eq!(
        perm(&g, danitha).counters,
        1,
        "a creature an opponent controls"
    );
    // Giant Growth on Colleen: hers, not Danitha's; Storm gives the target flying.
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    lands(&mut g, 0, 1, 'G');
    lands(&mut g, 0, 3, 'B');
    let d2 = perm(&g, danitha).counters;
    g.players[0].hand = vec![4];
    g.focus = Some(colleen);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert_eq!(perm(&g, colleen).counters, 1);
    assert_eq!(perm(&g, danitha).counters, d2);
    assert!(
        perm(&g, colleen).has(FLYING),
        "Storm: the target gains flying"
    );
    assert!(!perm(&g, danitha).has(FLYING), "only the target");
    // A spell with no target: nobody triggers.
    g.players[0].hand = vec![5];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, colleen).counters, 1);
    assert_eq!(perm(&g, danitha).counters, d2);
    let _ = storm;
}

/// An Aura spell targets the creature it will enchant (Colleen Wing: a creature you control).
#[test]
fn an_aura_spell_targets_the_creature_it_enchants() {
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Colleen Wing, Street Samurai",
            "Ordeal of Nylea",
            "Pacifism",
            "Forest",
            "Plains",
        ],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let colleen = put(&mut g, 0, 0);
    let ogre = token(&mut g, 1, 3);
    lands(&mut g, 0, 2, 'G');
    lands(&mut g, 0, 2, 'W');
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        g.perms.iter().any(|x| x.attached == Some(ogre)),
        "Pacifism on the opposing creature"
    );
    assert_eq!(perm(&g, colleen).counters, 0, "an opponent's creature");
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.perms.iter().any(|x| x.attached == Some(colleen)));
    assert_eq!(perm(&g, colleen).counters, 1, "her own creature");
}

/// Stolen Stark Tech has flash (official text).
#[test]
fn stolen_stark_tech_has_flash() {
    let db = db();
    let c = compile(db.get("Stolen Stark Tech").unwrap());
    assert!(c.kw & FLASH != 0);
}

/// Ayli's exile ability and Elenda's second bonus need "at least 10 life more than your
/// starting life total" - not just more than it.
#[test]
fn ten_life_above_the_starting_total() {
    let db = db();
    let d = prep_db(&db, &["Ayli, Eternal Pilgrim", "Elenda, Saint of Dusk"]);
    let mut g = game(&[&d, &d]);
    let ayli = put(&mut g, 0, 0);
    let elenda = put(&mut g, 0, 1);
    let k = ability(&d, 0, "exile target nonland permanent");
    let cond = d.cards[0].abilities[k].cond.clone();
    let i = g.idx(ayli);
    g.players[0].life = 31;
    g.recalc();
    assert!(!g.cond_holds(&cond, 0, i), "31 of 30: not ten more");
    assert_eq!((perm(&g, elenda).p, perm(&g, elenda).t), (5, 5), "+1/+1");
    assert!(perm(&g, elenda).has(MENACE));
    g.players[0].life = 39;
    g.recalc();
    assert!(!g.cond_holds(&cond, 0, i));
    assert_eq!((perm(&g, elenda).p, perm(&g, elenda).t), (5, 5));
    g.players[0].life = 40;
    g.recalc();
    assert!(g.cond_holds(&cond, 0, i), "40 of 30");
    assert_eq!(
        (perm(&g, elenda).p, perm(&g, elenda).t),
        (10, 10),
        "an additional +5/+5"
    );
    g.players[0].life = 30;
    g.recalc();
    assert_eq!((perm(&g, elenda).p, perm(&g, elenda).t), (4, 4));
}

/// The Vision: "choose one that hasn't been chosen this turn" - all three again next turn.
#[test]
fn the_vision_chooses_again_each_turn() {
    let db = db();
    let d = prep_db(&db, &["The Vision"]);
    let mut g = game(&[&d, &d]);
    let v = put(&mut g, 0, 0);
    let k = ability(&d, 0, "hasn't been chosen");
    for _ in 0..3 {
        fire_card(&mut g, 0, k, Some(v));
    }
    assert_eq!(perm(&g, v).modes_this_turn, 0b111);
    assert_eq!(g.players[0].hand.len(), 1, "Technopathy once");
    g.take_turn(1, false);
    assert_eq!(perm(&g, v).modes_this_turn, 0, "a new turn");
    let hand = g.players[0].hand.len();
    for _ in 0..3 {
        fire_card(&mut g, 0, k, Some(v));
    }
    assert_eq!(g.players[0].hand.len(), hand + 1, "Technopathy again");
}

/// Wiccan: "another target nonland, nontoken permanent" - never a land.
#[test]
fn wiccan_does_not_exile_lands() {
    let db = db();
    let c = compile(db.get("Wiccan, Rising Magician").unwrap());
    let a = c
        .abilities
        .iter()
        .find(|a| a.text.contains("exile another target"))
        .unwrap();
    assert_eq!(blink_types(&a.text) & T_LAND, 0);
    assert!(blink_types(&a.text) & T_CREATURE != 0);
}

/// Drakuseth: 4 damage to any target and 3 damage to each of up to two OTHER targets -
/// three different targets.
#[test]
fn drakuseth_hits_three_different_targets() {
    let db = db();
    let d = prep(&[
        db.get("Drakuseth, Maw of Flames").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    let drak = put(&mut g, 0, 0);
    let k = ability(&d, 0, "attacks");
    let ogres = [put(&mut g, 1, 1), put(&mut g, 1, 1), put(&mut g, 1, 1)];
    fire_card(&mut g, 0, k, Some(drak));
    assert!(
        ogres.iter().all(|&o| g.idx(o).is_none()),
        "4 to one 3/3, 3 to each of the other two"
    );
    assert_eq!(g.players[1].life, 30);
    // One creature: 4 to it, one 3 to its controller - the last 3 has no other target left
    // (the creature and the player are taken).
    let a = put(&mut g, 1, 1);
    fire_card(&mut g, 0, k, Some(drak));
    assert!(g.idx(a).is_none());
    assert_eq!(g.players[1].life, 27, "3 to the player once");
    // Nothing but the player: 4, and no 3 at the same player again.
    fire_card(&mut g, 0, k, Some(drak));
    assert_eq!(g.players[1].life, 23);
}

/// Emrakul, the Exigent Doom: "when you cast this spell, untap all lands you control".
#[test]
fn emrakul_untaps_your_lands_when_cast() {
    let db = db();
    let d = prep_db(&db, &["Emrakul, the Exigent Doom", "Forest"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 10, 'G');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.perms.iter().any(|x| x.ctrl == 0 && x.is_creature()));
    assert!(
        g.perms.iter().filter(|x| x.is(T_LAND)).all(|x| !x.tapped),
        "all ten lands untap"
    );
}

/// Ajani Unrelenting's -3: 4 damage to each creature "except for tokens you control".
#[test]
fn ajani_unrelenting_spares_your_tokens() {
    let db = db();
    let d = prep(&[
        db.get("Ajani Unrelenting").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let ajani = put(&mut g, 0, 0);
    let k = ability(&d, 0, "[-3]");
    let mine = token(&mut g, 0, 2);
    let bear = put(&mut g, 0, 1);
    let theirs = token(&mut g, 1, 2);
    fire_card(&mut g, 0, k, Some(ajani));
    assert!(g.idx(mine).is_some(), "your token is spared");
    assert!(g.idx(bear).is_none(), "your nontoken creature isn't");
    assert!(g.idx(theirs).is_none(), "nor an opponent's token");
}

/// The Super Hero Civil War, chapter I: up to two creatures with total mana value 6 or less,
/// for as long as the Saga remains on the battlefield.
#[test]
fn super_hero_civil_war_takes_two_creatures_while_it_remains() {
    let db = db();
    let d0 = prep_db(&db, &["The Super Hero Civil War"]);
    let d1 = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Knight",
            "{3}{W}",
            "Creature — Knight",
            "",
            Some(("4", "4")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let ids = [put(&mut g, 1, 0), put(&mut g, 1, 1), put(&mut g, 1, 2)];
    let saga = put(&mut g, 0, 0);
    let taken: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| perm(&g, id).ctrl == 0)
        .collect();
    assert_eq!(taken.len(), 2, "up to two targets");
    let total: u32 = taken.iter().map(|&id| perm(&g, id).mv as u32).sum();
    assert!(total <= 6, "total mana value {} is 6 or less", total);
    // The Saga leaves: they go back.
    let i = g.idx(saga).unwrap();
    g.sacrifice(i);
    g.run_pending();
    assert!(ids.iter().all(|&id| perm(&g, id).ctrl == 1), "control ends");
}

/// Fog Bank: combat damage dealt to it and by it is prevented - not other damage.
#[test]
fn fog_bank_prevents_its_combat_damage() {
    let db = db();
    let d = prep_db(&db, &["Fog Bank", "Lightning Strike", "Mountain"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let fog = put(&mut g, 1, 0);
    let ogre = token(&mut g, 0, 3);
    let at = vec![Attack {
        attacker: ogre,
        def: Def::Player(1),
        blockers: vec![fog],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    g.sba();
    assert!(g.idx(fog).is_some(), "3 combat damage to it is prevented");
    // Pumped: the damage it would deal is prevented too.
    let i = g.idx(fog).unwrap();
    g.perms[i].counters = 5;
    g.recalc();
    g.damage_step(0, &at, false);
    g.sba();
    assert!(g.idx(ogre).is_some(), "5 combat damage by it is prevented");
    // Lightning Strike isn't combat damage.
    let i = g.idx(fog).unwrap();
    g.perms[i].counters = 0;
    g.recalc();
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![1];
    g.focus = Some(fog);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.focus = None;
    assert!(g.idx(fog).is_none(), "3 noncombat damage kills the 0/2");
}

/// Fleeting Flight: "prevent all combat damage that would be dealt to it this turn".
#[test]
fn fleeting_flight_prevents_combat_damage_to_its_target() {
    let db = db();
    let d = prep_db(&db, &["Fleeting Flight", "Plains"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let mine = token(&mut g, 0, 1);
    let ogre = token(&mut g, 1, 3);
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, mine).counters, 1);
    let at = vec![Attack {
        attacker: ogre,
        def: Def::Player(0),
        blockers: vec![mine],
        blocked: true,
    }];
    g.damage_step(1, &at, false);
    g.sba();
    assert!(
        g.idx(mine).is_some(),
        "3 combat damage to the 2/2 is prevented"
    );
    assert_eq!(perm(&g, ogre).damage, 2, "it still deals its own");
}

/// Gratuitous Violence doubles the damage of creatures you control, not of your spells.
#[test]
fn gratuitous_violence_doubles_only_creatures_damage() {
    let db = db();
    let d = prep_db(
        &db,
        &["Gratuitous Violence", "Lightning Strike", "Mountain"],
    );
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 27, "Lightning Strike: 3, not 6");
    let bear = token(&mut g, 0, 2);
    let at = vec![Attack {
        attacker: bear,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    g.recalc();
    g.damage_step(0, &at, false);
    assert_eq!(g.players[1].life, 23, "a creature's 2 is doubled");
}

/// The Lonely Mountain: "this ability costs {1} less to activate for each Equipment you
/// control".
#[test]
fn the_lonely_mountain_costs_less_for_each_equipment() {
    let db = db();
    let d = prep_db(&db, &["The Lonely Mountain", "Basilisk Collar"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let m = put(&mut g, 0, 0);
    let i = g.idx(m).unwrap();
    g.perms[i].tapped = false;
    let k = ability(&d, 0, "create a 2/2 red dwarf");
    assert_eq!(g.activation_cost(0, i, k).map(|c| c.total()), Some(5));
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    let i = g.idx(m).unwrap();
    assert_eq!(
        g.activation_cost(0, i, k).map(|c| c.total()),
        Some(3),
        "{{2}}{{R}} with two Equipment"
    );
}

/// Drake Hatcher: "put that many incubation counters on it" - the combat damage dealt.
#[test]
fn drake_hatcher_gets_a_counter_for_each_damage() {
    let db = db();
    let d = prep_db(&db, &["Drake Hatcher"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let h = put(&mut g, 0, 0);
    let i = g.idx(h).unwrap();
    g.perms[i].counters = 2;
    g.recalc();
    assert_eq!(perm(&g, h).p, 3);
    let at = vec![Attack {
        attacker: h,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(0, &at, false);
    g.run_pending();
    assert_eq!(perm(&g, h).other_counters, 3, "3 damage: three counters");
}

/// Silvan Rally (Thranduil's Adventure): "put up to two land cards from among them into
/// your hand".
#[test]
fn silvan_rally_takes_up_to_two_lands() {
    let db = db();
    let d = prep_db(&db, &["Thranduil, Sindarin Liege", "Forest", "Island"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    g.players[0].library = vec![1, 1, 2, 2, 1, 2].into();
    g.players[0].hand = vec![0];
    assert!(g.cast(
        0,
        Src::Hand(0),
        CastOpts {
            back: true,
            ..Default::default()
        }
    ));
    assert_eq!(g.players[0].hand.len(), 2, "two of the four milled lands");
    assert_eq!(g.players[0].graveyard.len(), 2);
}

/// Trygon Predator: "target artifact or enchantment that player controls" - the player it
/// dealt combat damage to, not any opponent.
#[test]
fn trygon_predator_destroys_only_the_damaged_players_permanent() {
    let db = db();
    let d = prep(&[
        db.get("Trygon Predator").unwrap().clone(),
        card("Relic", "{1}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let t = put(&mut g, 0, 0);
    let relic2 = put(&mut g, 2, 1);
    let at = vec![Attack {
        attacker: t,
        def: Def::Player(1),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(0, &at, false);
    g.run_pending();
    assert!(g.idx(relic2).is_some(), "player 2 wasn't dealt damage");
    let relic1 = put(&mut g, 1, 1);
    g.damage_step(0, &at, false);
    g.run_pending();
    assert!(g.idx(relic1).is_none(), "player 1's artifact");
    assert!(g.idx(relic2).is_some());
}

/// Flameshape (Gandalf, Goblins' Bane): "you may play them if you control a Wizard".
#[test]
fn flameshape_cards_need_a_wizard() {
    let db = db();
    let d = prep(&[
        db.get("Gandalf, Goblins' Bane").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Mage",
            "{R}",
            "Creature — Human Wizard",
            "",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'R');
    g.players[0].library = vec![1, 1, 2, 2].into();
    g.players[0].hand = vec![0];
    assert!(g.cast(
        0,
        Src::Hand(0),
        CastOpts {
            back: true,
            ..Default::default()
        }
    ));
    assert_eq!(g.players[0].playable.len(), 2);
    assert!(
        g.cast_cost(0, Src::Exile(0), CastOpts::default()).is_none(),
        "no Wizard: the exiled cards can't be played"
    );
    put(&mut g, 0, 3);
    assert!(g.cast_cost(0, Src::Exile(0), CastOpts::default()).is_some());
}

/// Darksteel Colossus: put into a graveyard from anywhere, it is shuffled into its owner's
/// library instead.
#[test]
fn darksteel_colossus_is_shuffled_into_the_library() {
    let db = db();
    let d = prep_db(&db, &["Darksteel Colossus"]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![].into();
    let c = put(&mut g, 0, 0);
    let i = g.idx(c).unwrap();
    g.sacrifice(i);
    g.run_pending();
    assert!(g.players[0].graveyard.is_empty(), "never in the graveyard");
    assert_eq!(g.players[0].library, vec![0]);
    // Discarded: the same.
    g.players[0].library.clear();
    g.players[0].hand = vec![0];
    g.discard(0);
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.players[0].library, vec![0]);
    // Milled: the same.
    g.mill(0, 1);
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.players[0].library, vec![0]);
}

/// Old Fat Spider Can't See Me, chapter I: hexproof "for as long as this Saga remains on the
/// battlefield".
#[test]
fn old_fat_spider_hexproof_ends_with_the_saga() {
    let db = db();
    let d = prep(&[
        db.get("Old Fat Spider Can't See Me").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let bear = put(&mut g, 0, 1);
    let saga = put(&mut g, 0, 0);
    assert!(perm(&g, bear).has(HEXPROOF), "chapter I");
    let i = g.idx(saga).unwrap();
    g.sacrifice(i);
    g.run_pending();
    g.recalc();
    assert!(!perm(&g, bear).has(HEXPROOF), "the Saga left");
}

/// Heraldic Banner: one colour, chosen as it enters, for its mana and for its +1/+0.
#[test]
fn heraldic_banner_keeps_the_colour_chosen_as_it_enters() {
    let db = db();
    let d = prep(&[
        db.get("Heraldic Banner").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        db.get("Uncharted Haven").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let bear = put(&mut g, 0, 1);
    let banner = put(&mut g, 0, 0);
    assert_eq!(
        perm(&g, banner).chosen_color,
        1 << 4,
        "green: the Bear's colour"
    );
    assert_eq!(perm(&g, bear).p, 3);
    assert!(g.can_pay(0, &Mana::parse("{G}")));
    assert!(!g.can_pay(0, &Mana::parse("{B}")), "only the chosen colour");
    // Two Rats later: still green.
    let rat = put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    assert_eq!(perm(&g, bear).p, 3);
    assert_eq!(perm(&g, rat).p, 1, "black isn't the chosen colour");
    assert!(!g.can_pay(0, &Mana::parse("{B}")));
    // Uncharted Haven: one colour too.
    let mut g = game(&[&d, &d]);
    let haven = put(&mut g, 0, 3);
    let i = g.idx(haven).unwrap();
    g.perms[i].tapped = false;
    let made = (0..5)
        .filter(|&c| {
            let mut m = Mana::default();
            m.pips[c] = 1;
            g.can_pay(0, &m)
        })
        .count();
    assert_eq!(made, 1, "one chosen colour");
}

/// Garruk, Curse Breaker's -4: creatures attacking one of his controller's OPPONENTS get
/// +2/+2 and trample - anyone's creatures, and not those attacking a planeswalker.
#[test]
fn garruk_bonus_is_for_creatures_attacking_his_controllers_opponents() {
    let db = db();
    let d = prep_db(&db, &["Garruk, Curse Breaker"]);
    let mut g = game(&[&d, &d, &d]);
    g.players[0].attack_bonus = Some((2, 2, TRAMPLE));
    let walker = put(&mut g, 1, 0);
    assert_eq!(g.attack_bonus_for(Def::Player(1)), Some((2, 2, TRAMPLE)));
    assert_eq!(g.attack_bonus_for(Def::Player(2)), Some((2, 2, TRAMPLE)));
    assert_eq!(g.attack_bonus_for(Def::Player(0)), None, "attacking him");
    assert_eq!(g.attack_bonus_for(Def::Walker(walker)), None);
}

/// The Eagles Are Coming!, kicked: any number of creatures you own, a Bird for each.
#[test]
fn the_eagles_are_coming_kicked_returns_several_creatures() {
    let db = db();
    let d = prep(&[
        db.get("The Eagles Are Coming!").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        card(
            "Scout",
            "{W}",
            "Creature — Human Scout",
            "",
            Some(("1", "1")),
        ),
        card("Squire", "{1}{W}", "Creature — Human", "", Some(("2", "2"))),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'W');
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    let giant = put(&mut g, 0, 4);
    g.players[0].hand = vec![0];
    assert!(g.cast(
        0,
        Src::Hand(0),
        CastOpts {
            kicker: true,
            ..Default::default()
        }
    ));
    assert_eq!(g.players[0].hand.len(), 2, "both small creatures come back");
    assert!(g.idx(giant).is_some(), "the 7/7 stays");
    g.phase_triggers(1, Phase::Upkeep);
    let birds = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 0 && x.is_token())
        .count();
    assert_eq!(birds, 2, "a 4/4 Bird for each");
    // Not kicked: one creature.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'W');
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 1);
}

/// Old Fat Spider Can't See Me, chapter II: one creature deals no damage while the Saga
/// remains on the battlefield.
#[test]
fn old_fat_spider_chapter_two_prevents_a_creatures_damage() {
    let db = db();
    let d = prep(&[
        db.get("Old Fat Spider Can't See Me").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ogre = put(&mut g, 1, 1);
    let saga = put(&mut g, 0, 0);
    let k = d.cards[0]
        .abilities
        .iter()
        .position(|a| a.text.starts_with("ii "))
        .unwrap();
    fire_card(&mut g, 0, k, Some(saga));
    let at = vec![Attack {
        attacker: ogre,
        def: Def::Player(0),
        blockers: vec![],
        blocked: false,
    }];
    g.damage_step(1, &at, false);
    assert_eq!(g.players[0].life, 30, "its damage is prevented");
    let i = g.idx(saga).unwrap();
    g.sacrifice(i);
    g.run_pending();
    g.recalc();
    g.damage_step(1, &at, false);
    assert_eq!(g.players[0].life, 27, "the Saga left");
}

/// Emrakul, the Exigent Doom's hand ability: a land taps for {C}{C} until Emrakul is cast
/// from exile, and Emrakul may be cast from exile.
#[test]
fn emrakul_exiled_from_the_hand_can_be_cast_and_a_land_makes_two() {
    let db = db();
    let d = prep_db(&db, &["Emrakul, the Exigent Doom", "Forest"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 9, 'G');
    g.players[0].hand = vec![0];
    let k = ability(&d, 0, "exile ~ from your hand");
    assert!(g.activate_from_hand(0, 0, k));
    assert_eq!(g.players[0].exile, vec![0]);
    assert_eq!(g.players[0].playable.len(), 1, "castable from exile");
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    g.players[0].pool = 0;
    assert_eq!(g.mana_available(0), 10, "nine lands, one of them for two");
    assert!(g.cast(0, Src::Exile(0), CastOpts::default()));
    assert!(g.perms.iter().any(|x| x.ctrl == 0 && x.is_creature()));
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    g.players[0].pool = 0;
    assert_eq!(
        g.mana_available(0),
        9,
        "cast from exile: the land is as it was"
    );
}

/// "At the beginning of each opponent's draw step" (The Theorist) is the draw step;
/// "at the beginning of the end step" (Frostbite Pyromental) is every turn's end step.
#[test]
fn draw_step_and_the_end_step_triggers() {
    let db = db();
    let d = prep_db(&db, &["The Theorist, Jace Beleren", "Frostbite Pyromental"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let hand = g.players[0].hand.len();
    g.phase_triggers(1, Phase::Upkeep);
    assert_eq!(g.players[0].hand.len(), hand, "not in the upkeep");
    g.phase_triggers(1, Phase::Draw);
    assert_eq!(g.players[0].hand.len(), hand + 1);
    g.phase_triggers(0, Phase::Draw);
    assert_eq!(g.players[0].hand.len(), hand + 1, "not its controller's");
    let f = put(&mut g, 0, 1);
    g.phase_triggers(1, Phase::End);
    assert!(
        g.idx(f).is_none(),
        "sacrificed at an opponent's end step too"
    );
}

/// Circuitous Route: "up to two basic land cards and/or Gate cards".
#[test]
fn circuitous_route_finds_gates() {
    let db = db();
    let d = prep_db(&db, &["Circuitous Route", "Forest", "Izzet Guildgate"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'G');
    g.players[0].library = vec![2, 2, 0, 0].into();
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let gates = g
        .perms
        .iter()
        .filter(|x| x.subtypes.iter().any(|s| s == "gate"))
        .count();
    assert_eq!(gates, 2, "the only lands in the library are Gates");
}

/// Witness Protection: the creature is a green and white Citizen - it loses its other
/// colours and creature types - until the Aura leaves.
#[test]
fn witness_protection_changes_colours_and_types() {
    let db = db();
    let d = prep(&[
        db.get("Witness Protection").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card(
            "Ogre",
            "{2}{R}",
            "Creature — Ogre Warrior",
            "",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    let ogre = put(&mut g, 1, 2);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.recalc();
    let x = perm(&g, ogre);
    assert_eq!((x.p, x.t), (1, 1));
    assert_eq!(x.colors, 0b10001, "green and white");
    assert_eq!(x.subtypes, vec!["citizen".to_string()]);
    let aura = g
        .perms
        .iter()
        .find(|y| y.attached == Some(ogre))
        .unwrap()
        .id;
    let i = g.idx(aura).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.recalc();
    let x = perm(&g, ogre);
    assert_eq!(x.colors, 0b01000, "red again");
    assert!(x.subtypes.iter().any(|s| s == "ogre"));
}

/// Mole Man: the "may" in the Moloid token's quoted ability doesn't make the landfall
/// trigger optional.
#[test]
fn a_may_inside_a_quoted_ability_does_not_make_the_trigger_optional() {
    let db = db();
    let c = compile(db.get("Mole Man, Moloid Master").unwrap());
    let a = c
        .abilities
        .iter()
        .find(|a| a.text.contains("create a 1/1 green minion"))
        .unwrap();
    assert!(!a.optional);
}

/// Valkyrie's Call: the returned creature "is an Angel in addition to its other types", so
/// the Call (non-Angel creatures only) doesn't return it a second time.
#[test]
fn valkyries_call_returns_a_creature_once_as_an_angel() {
    let db = db();
    let d = prep(&[
        db.get("Valkyrie's Call").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let ogre = put(&mut g, 0, 1);
    g.destroy(g.idx(ogre).unwrap());
    g.run_pending();
    g.sba();
    let i = g
        .perms
        .iter()
        .position(|x| x.card == Some((0, 1)))
        .expect("the Ogre returned");
    let x = &g.perms[i];
    assert_eq!((x.p, x.t), (4, 4));
    assert!(x.has(FLYING));
    assert!(x.subtypes.iter().any(|s| s == "angel"), "it is an Angel");
    assert!(x.subtypes.iter().any(|s| s == "ogre"));
    g.destroy(i);
    g.run_pending();
    g.sba();
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 1))),
        "an Angel now: the Call doesn't return it again"
    );
}

/// Bilbo, Thief in the Night: "spells you cast from anywhere other than your hand cost {1}
/// less" - not spells cast from the hand; and his attack trigger may pick an artifact.
#[test]
fn bilbo_only_reduces_spells_cast_from_outside_the_hand() {
    let db = db();
    let d = prep(&[
        db.get("Bilbo, Thief in the Night").unwrap().clone(),
        card("Bolt", "{2}{R}", "Instant", "You gain 1 life.", None),
        Card::basic_land("Mountain", 'R'),
        card("Relic", "{3}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 3, 'R');
    g.players[0].hand = vec![1];
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 3, "from the hand: the full cost");
    g.players[0].graveyard = vec![1];
    g.players[0].recast.push(1);
    let cost = g
        .cast_cost(0, Src::Graveyard(0), CastOpts::default())
        .unwrap();
    assert_eq!(cost.total(), 2, "from the graveyard: {{1}} less");
    // The attack trigger: an artifact card may be cast from the graveyard too.
    g.players[0].graveyard = vec![3];
    g.players[0].recast.clear();
    let k = ability(&d, 0, "whenever ~ attacks");
    fire_card(&mut g, 0, k, None);
    assert!(
        g.players[0].recast.contains(&3) || g.perms.iter().any(|x| x.card == Some((0, 3))),
        "the artifact may be cast from the graveyard"
    );
}

/// Loki, God of Mischief: "whenever a player or permanent becomes the target of an ability
/// you control" - not a spell, and not an opponent's ability.
#[test]
fn loki_draws_only_for_targets_of_his_controllers_abilities() {
    let db = db();
    let d = prep(&[
        db.get("Loki, God of Mischief").unwrap().clone(),
        card(
            "Shock",
            "{R}",
            "Instant",
            "Target creature gets +1/+1 until end of turn.",
            None,
        ),
        Card::basic_land("Mountain", 'R'),
        card(
            "Pinger",
            "{1}{R}",
            "Creature — Wizard",
            "{T}: Target creature gets +1/+1 until end of turn.",
            Some(("1", "1")),
        ),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 1, 'R');
    lands(&mut g, 1, 1, 'R');
    put(&mut g, 1, 4);
    let mine = put(&mut g, 0, 3);
    let theirs = put(&mut g, 1, 3);
    put(&mut g, 0, 4);
    // Its controller's spell: no card.
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 0, "a spell is not an ability");
    // An opponent's ability: no card.
    let k = ability(&d, 3, "gets +1/+1");
    assert!(g.activate(1, theirs, k));
    assert_eq!(
        g.players[0].hand.len(),
        0,
        "not an ability Loki's player controls"
    );
    // Its controller's ability: a card, once a turn.
    assert!(g.activate(0, mine, k));
    assert_eq!(g.players[0].hand.len(), 1);
}

/// The Wondrous Wasp: the target is tapped once and loses all abilities while the Wasp
/// remains on the battlefield; it isn't locked down, and gets its abilities back.
#[test]
fn wondrous_wasp_taps_once_and_blanks_while_it_remains() {
    let db = db();
    let d = prep(&[
        db.get("The Wondrous Wasp").unwrap().clone(),
        card(
            "Drake",
            "{2}{U}",
            "Creature — Drake",
            "Flying",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let drake = put(&mut g, 1, 1);
    let wasp = put(&mut g, 0, 0);
    g.recalc();
    let x = perm(&g, drake);
    assert!(x.tapped, "tapped");
    assert!(!x.has(FLYING), "it has lost its abilities");
    assert!(
        !x.locked && !x.lock_effect,
        "it may untap, attack and block"
    );
    let i = g.idx(wasp).unwrap();
    g.destroy(i);
    g.run_pending();
    g.recalc();
    assert!(perm(&g, drake).has(FLYING), "the Wasp left");
}

/// Evil's Thrall: control lasts until end of turn - or until the end of your next turn if
/// you control a Villain with greater mana value than the creature.
#[test]
fn evils_thrall_keeps_the_creature_longer_with_a_bigger_villain() {
    let db = db();
    let d = prep(&[
        db.get("Evil's Thrall").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Mastermind",
            "{3}{B}",
            "Creature — Human Villain",
            "",
            Some(("3", "3")),
        ),
    ]);
    for villain in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 3, 'R');
        let ogre = put(&mut g, 1, 2);
        if villain {
            put(&mut g, 0, 3);
        }
        g.players[0].hand = vec![0];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        assert_eq!(perm(&g, ogre).ctrl, 0);
        g.cleanup(0);
        assert_eq!(
            perm(&g, ogre).ctrl,
            if villain { 0 } else { 1 },
            "at the end of this turn"
        );
        g.cleanup(1);
        g.cleanup(0);
        assert_eq!(perm(&g, ogre).ctrl, 1, "at the end of the next turn");
    }
}

/// Imprisoned in the Moon ("enchanted permanent is a colorless land ... and loses all other
/// card types and abilities") goes on an opponent's creature, which loses its abilities.
#[test]
fn imprisoned_in_the_moon_goes_on_an_opponents_creature() {
    let db = db();
    let d = prep(&[
        db.get("Imprisoned in the Moon").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
    ]);
    assert!(d.cards[0].harmful_aura);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'U');
    let mine = put(&mut g, 0, 2);
    let theirs = put(&mut g, 1, 2);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.recalc();
    let aura = g.perms.iter().find(|x| x.is(T_AURA)).expect("the Aura");
    assert_eq!(aura.attached, Some(theirs), "not on its own Dragon");
    assert!(perm(&g, mine).has(FLYING));
    let x = perm(&g, theirs);
    assert!(!x.has(FLYING), "it has no abilities");
    assert!(x.locked, "and no longer attacks or blocks");
}

/// Identity Echo ("exile target creature or planeswalker you control" for a random one):
/// the bot gives up its least valuable creature, not its best.
#[test]
fn identity_echo_exiles_the_least_valuable_creature() {
    let db = db();
    let d = prep(&[
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        db.get("Identity Echo").unwrap().clone(),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        card("Squire", "{W}", "Creature — Human", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let echo = put(&mut g, 0, 1);
    let dragon = put(&mut g, 0, 2);
    let squire = put(&mut g, 0, 3);
    let k = ability_of(&g, echo, |a| a.text.contains("exile target creature"));
    fire(&mut g, echo, k);
    assert!(g.idx(dragon).is_some(), "the Dragon stays");
    assert!(g.idx(squire).is_none(), "the Squire is exiled");
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 0))),
        "an Ogre from the library"
    );
}

/// M.O.D.O.K. ("Pay 3 life: ~ connives"): the life payment is priced against the life
/// total, so the bot stops paying when life runs low.
#[test]
fn modok_stops_paying_life_when_it_is_low() {
    let db = db();
    let d = prep(&[
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        db.get("M.O.D.O.K.").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    g.players[0].life = 7;
    ai::main_phase(&mut g, 0, false);
    assert_eq!(g.players[0].life, 7, "no life paid at 7");
}

/// Solitary Cell ("{1}, {T}, Discard a legendary card: Draw a card"): priced by the
/// legendary card it would discard, not by the worst card in hand.
#[test]
fn solitary_cell_does_not_throw_away_a_good_legendary_card() {
    let db = db();
    let d = prep(&[
        db.get("Solitary Cell").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card(
            "Ancient Dragon",
            "{5}{G}{G}",
            "Legendary Creature — Dragon",
            "Flying, trample\nWhen Ancient Dragon enters, draw three cards.",
            Some(("8", "8")),
        ),
        card("Pebble", "{7}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'R');
    g.players[0].hand = vec![2, 3];
    ai::main_phase(&mut g, 0, false);
    assert!(
        g.players[0].hand.contains(&2),
        "the legendary Dragon is kept"
    );
}

/// Mirkwood Nurturer ("return up to one other target permanent you control to its owner's
/// hand"): the bot never returns its best permanent; a cheap one, or nothing.
#[test]
fn mirkwood_nurturer_does_not_bounce_the_best_permanent() {
    let db = db();
    let d = prep(&[
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        db.get("Mirkwood Nurturer").unwrap().clone(),
        card(
            "Scout",
            "{G}",
            "Creature — Elf",
            "When this creature enters, you gain 1 life.",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let dragon = put(&mut g, 0, 0);
    let nurturer = put(&mut g, 0, 1);
    assert!(g.idx(dragon).is_some(), "the Dragon stays");
    assert_eq!(
        perm(&g, nurturer).counters,
        0,
        "nothing returned: no counter"
    );
    // With a cheap creature worth replaying: that one.
    let scout = put(&mut g, 0, 2);
    let k = ability(&d, 1, "return up to one");
    fire(&mut g, nurturer, k);
    assert!(g.idx(dragon).is_some());
    assert!(g.idx(scout).is_none(), "the Scout is returned");
    assert!(g.players[0].hand.contains(&2));
    assert_eq!(perm(&g, nurturer).counters, 1);
}

/// Last Gasp ("target creature gets -3/-3 until end of turn"): the bot aims at the best
/// creature it kills, not at a bigger one that survives.
#[test]
fn last_gasp_kills_what_it_can() {
    let db = db();
    let d = prep(&[
        db.get("Last Gasp").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        card(
            "Giant",
            "{5}{W}{W}",
            "Creature — Giant",
            "Vigilance",
            Some(("7", "7")),
        ),
        card(
            "Knight",
            "{1}{W}",
            "Creature — Knight",
            "",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    let giant = put(&mut g, 1, 2);
    let knight = put(&mut g, 1, 3);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(knight).is_none(), "the Knight dies");
    assert_eq!(perm(&g, giant).temp_t, 0, "not wasted on the Giant");
}

/// The Sensational She-Hulk: "whenever a creature you control is dealt damage, ... deal
/// that much damage to any target" - only her controller's creatures, and that much.
#[test]
fn she_hulk_answers_damage_to_her_controllers_creatures_with_that_much() {
    let db = db();
    let d = prep(&[
        db.get("Jennifer Walters").unwrap().clone(),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let jen = put(&mut g, 0, 0);
    let i = g.idx(jen).unwrap();
    g.perms[i].transformed = true;
    g.recalc();
    let mine = put(&mut g, 0, 1);
    let theirs = put(&mut g, 1, 1);
    let hurt = |g: &Game| (30 - g.players[1].life) + g.perms[g.idx(theirs).unwrap()].damage as i32;
    // An opponent's creature is dealt damage: nothing.
    let i = g.idx(theirs).unwrap();
    g.damage_perm(i, 1, false);
    g.run_pending();
    g.sba();
    assert_eq!(hurt(&g), 1, "not a creature She-Hulk's player controls");
    // Her controller's creature is dealt 2 damage: 2 damage to any target.
    let i = g.idx(mine).unwrap();
    g.damage_perm(i, 2, false);
    g.run_pending();
    g.sba();
    assert_eq!(hurt(&g), 3, "that much damage (2)");
}

/// Icy Reception: "counter target creature or legendary spell" - not any spell.
#[test]
fn icy_reception_only_counters_creature_or_legendary_spells() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Insight", "{4}{G}{G}", "Sorcery", "Draw four cards.", None),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample\nWhen this creature enters, draw two cards.",
            Some(("8", "8")),
        ),
    ]);
    let d1 = prep_db(&db, &["Island", "Icy Reception"]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 6, 'G');
    lands(&mut g, 1, 2, 'U');
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        g.players[1].hand.contains(&1),
        "a nonlegendary sorcery can't be countered by it"
    );
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        !g.players[1].hand.contains(&1),
        "a creature spell can be countered"
    );
}

/// Inspiring Call: "draw a card for each creature you control with a +1/+1 counter on it".
#[test]
fn inspiring_call_draws_for_each_creature_with_a_counter() {
    let db = db();
    let d = prep(&[
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        db.get("Inspiring Call").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    for k in 0..3 {
        let id = put(&mut g, 0, 0);
        if k < 2 {
            let i = g.idx(id).unwrap();
            g.add_counters(i, 1);
        }
    }
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 2, "two creatures with counters");
}

/// Duress: "you choose a noncreature, nonland card from it".
#[test]
fn duress_cannot_take_a_creature_card() {
    let db = db();
    let d = prep(&[
        db.get("Duress").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        card("Sip", "{W}", "Sorcery", "You gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'B');
    g.players[0].hand = vec![0];
    g.players[1].hand = vec![2, 3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].hand, vec![2], "the sorcery, not the Dragon");
}

/// Namor the Sub-Mariner: "create that many" Merfolk - one per blue mana symbol in the
/// cost of the noncreature spell cast.
#[test]
fn namor_makes_a_merfolk_for_each_blue_symbol() {
    let db = db();
    let d = prep(&[
        db.get("Namor the Sub-Mariner").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card("Twin Sip", "{U}{U}", "Sorcery", "You gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'U');
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let merfolk = g
        .perms
        .iter()
        .filter(|x| x.is_token() && x.subtypes.iter().any(|s| s == "merfolk"))
        .count();
    assert_eq!(merfolk, 2, "two blue symbols: two Merfolk");
}

/// The Ruinous Wrecking Crew: "choose up to X" - as many different modes as X allows.
#[test]
fn ruinous_wrecking_crew_chooses_up_to_x_modes() {
    let db = db();
    let d = prep(&[db.get("The Ruinous Wrecking Crew").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let crew = put(&mut g, 0, 0);
    let tok = token(&mut g, 1, 1);
    let k = ability(&d, 0, "choose up to x");
    g.pending.push(Pending {
        ctrl: 0,
        source: Some(crew),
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
    g.sba();
    assert!(g.players[1].life <= 28, "the opponent loses 2 life");
    assert!(g.idx(tok).is_none(), "and the token is destroyed");
}

/// Roads Go Ever, Ever On: chapter I exiles up to two basic Plains (only Plains), linked
/// to the Saga; chapters II and III each put one of them into its owner's hand.
#[test]
fn roads_go_ever_on_exiles_plains_and_returns_them_one_by_one() {
    let db = db();
    let d = prep(&[
        db.get("Roads Go Ever, Ever On").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![2, 2, 1, 1, 1, 2, 2].into();
    let saga = put(&mut g, 0, 0);
    if g.players[0].exile.is_empty() {
        let k = ability(&d, 0, "search your library");
        fire(&mut g, saga, k);
    }
    assert_eq!(g.players[0].exile, vec![1, 1], "two Plains, no Forest");
    let k = ability(&d, 0, "ii, iii");
    fire(&mut g, saga, k);
    assert_eq!(g.players[0].hand, vec![1], "chapter II: one Plains");
    assert_eq!(g.players[0].exile, vec![1]);
    fire(&mut g, saga, k);
    assert_eq!(g.players[0].hand, vec![1, 1], "chapter III: the other");
}

/// Scientist Supreme of A.I.M.: copies an ability "from an artifact source", not the last
/// ability of a creature.
#[test]
fn scientist_supreme_copies_an_artifacts_ability() {
    let db = db();
    let d = prep(&[
        db.get("Scientist Supreme of A.I.M.").unwrap().clone(),
        card("Idol", "{2}", "Artifact", "{T}: You gain 2 life.", None),
        card(
            "Cleric",
            "{1}{W}",
            "Creature — Cleric",
            "{T}: You gain 5 life.",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let sci = put(&mut g, 0, 0);
    let idol = put(&mut g, 0, 1);
    let cleric = put(&mut g, 0, 2);
    fire(&mut g, idol, ability(&d, 1, "gain 2 life"));
    fire(&mut g, cleric, ability(&d, 2, "gain 5 life"));
    assert_eq!(g.players[0].life, 37);
    fire(&mut g, sci, ability(&d, 0, "copy target"));
    assert_eq!(g.players[0].life, 39, "the Idol's ability is copied");
}

/// Soul-Shackled Zombie drains only "if at least one creature card was exiled this way".
#[test]
fn soul_shackled_zombie_drains_only_for_a_creature_card() {
    let db = db();
    let d = prep(&[
        db.get("Soul-Shackled Zombie").unwrap().clone(),
        card("Sip", "{W}", "Sorcery", "You gain 1 life.", None),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    for creature in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[1].graveyard = if creature { vec![1, 2] } else { vec![1] };
        put(&mut g, 0, 0);
        assert!(g.players[1].graveyard.is_empty());
        let (me, opp) = if creature { (32, 28) } else { (30, 30) };
        assert_eq!((g.players[0].life, g.players[1].life), (me, opp));
    }
}

/// Soul-Guide Lantern: "exile each opponent's graveyard" - every opponent's.
#[test]
fn soul_guide_lantern_exiles_every_opponents_graveyard() {
    let db = db();
    let d = prep(&[
        db.get("Soul-Guide Lantern").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let lantern = put(&mut g, 0, 0);
    g.players[0].graveyard = vec![1];
    g.players[1].graveyard = vec![1, 1];
    g.players[2].graveyard = vec![1, 1];
    fire(&mut g, lantern, ability(&d, 0, "each opponent's graveyard"));
    assert!(g.players[1].graveyard.is_empty() && g.players[2].graveyard.is_empty());
    assert_eq!(g.players[0].graveyard, vec![1], "not its controller's");
}

/// Quilled Greatwurm: "whenever a creature you control deals combat damage during your
/// turn, put that many +1/+1 counters on it" - any combat damage, that many counters.
#[test]
fn quilled_greatwurm_counts_the_combat_damage_dealt() {
    let db = db();
    let d = prep(&[
        db.get("Quilled Greatwurm").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Wall",
            "{1}{W}",
            "Creature — Wall",
            "Defender",
            Some(("0", "4")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    let wall = put(&mut g, 1, 2);
    // Blocked: 2 damage to the Wall.
    let at = vec![Attack {
        attacker: bear,
        def: Def::Player(1),
        blockers: vec![wall],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    assert_eq!(perm(&g, bear).counters, 2, "2 combat damage to a creature");
    // Unblocked, now a 4/4: 4 damage to the player.
    let at = attack_on(&[bear], 1);
    g.damage_step(0, &at, false);
    assert_eq!(
        perm(&g, bear).counters,
        6,
        "4 more for 4 damage to a player"
    );
}

/// Cat Collector: "whenever you gain life for the first time during each of your turns" -
/// not a later gain, even if the Collector wasn't there for the first.
#[test]
fn cat_collector_only_sees_the_first_life_gain_of_the_turn() {
    let db = db();
    let d = prep(&[db.get("Cat Collector").unwrap().clone()]);
    let cats = |g: &Game| {
        g.perms
            .iter()
            .filter(|x| x.is_token() && x.subtypes.iter().any(|s| s == "cat"))
            .count()
    };
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.gain_life(0, 1);
    put(&mut g, 0, 0);
    g.gain_life(0, 1);
    g.run_pending();
    assert_eq!(cats(&g), 0, "the second life gain of the turn");
    g.players[0].gained_life_turn = false; // a new turn
    for x in g.perms.iter_mut() {
        x.fired = 0;
    }
    g.gain_life(0, 1);
    g.run_pending();
    assert_eq!(cats(&g), 1, "the first life gain of the turn");
}

/// Wrath of the Bloodmane costs {1} less "if you control a legendary creature" - not for
/// any legendary permanent.
#[test]
fn wrath_of_the_bloodmane_needs_a_legendary_creature() {
    let db = db();
    let d = prep(&[
        db.get("Wrath of the Bloodmane").unwrap().clone(),
        card("Crown", "{2}", "Legendary Artifact", "", None),
        card(
            "King",
            "{2}{W}",
            "Legendary Creature — Human Noble",
            "",
            Some(("2", "2")),
        ),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    put(&mut g, 1, 2);
    g.players[0].hand = vec![0];
    put(&mut g, 0, 1);
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(
        cost.total(),
        3,
        "a legendary artifact isn't a legendary creature"
    );
    put(&mut g, 0, 2);
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 2);
}

/// Tam, the Possibility: "proliferate X times, where X is the number of planeswalker types
/// among planeswalkers you control".
#[test]
fn tam_proliferates_once_for_each_planeswalker_type() {
    let db = db();
    let d = prep(&[
        db.get("Tam, the Possibility").unwrap().clone(),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
        db.get("Chandra, Flameshaper").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let tam = put(&mut g, 0, 0);
    let ogre = put(&mut g, 0, 3);
    let i = g.idx(ogre).unwrap();
    g.add_counters(i, 1);
    let k = ability(&d, 0, "proliferate x times");
    fire(&mut g, tam, k);
    assert_eq!(perm(&g, ogre).counters, 1, "no planeswalkers: zero times");
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    fire(&mut g, tam, k);
    assert_eq!(perm(&g, ogre).counters, 3, "Ajani and Chandra: twice");
}

/// Thirst for Knowledge: "discard two cards unless you discard an artifact card".
#[test]
fn thirst_for_knowledge_may_discard_one_artifact_card() {
    let db = db();
    let d = prep(&[
        db.get("Thirst for Knowledge").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        card("Relic", "{3}", "Artifact", "", None),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'U');
    g.players[0].library = vec![3; 10].into();
    g.players[0].hand = vec![0, 2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.players[0].hand,
        vec![3, 3, 3],
        "only the Relic is discarded"
    );
    assert!(g.players[0].graveyard.contains(&2));
}

/// Guerrilla Gorilla: "destroy target noncreature artifact or noncreature enchantment".
#[test]
fn guerrilla_gorilla_can_destroy_a_noncreature_enchantment() {
    let db = db();
    let d = prep(&[
        db.get("Guerrilla Gorilla").unwrap().clone(),
        card("Glory", "{1}{W}", "Enchantment", "", None),
        card(
            "Golem",
            "{3}",
            "Artifact Creature — Golem",
            "",
            Some(("3", "3")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ape = put(&mut g, 0, 0);
    let golem = put(&mut g, 1, 2);
    let k = ability(&d, 0, "destroy target");
    fire(&mut g, ape, k);
    assert!(
        g.idx(golem).is_some(),
        "an artifact creature isn't a target"
    );
    let glory = put(&mut g, 1, 1);
    fire(&mut g, ape, k);
    assert!(g.idx(glory).is_none(), "the enchantment is destroyed");
}

/// Ajani, Caller of the Pride: "create X 2/2 Cats, where X is your life total" - all 30.
#[test]
fn ajani_makes_a_cat_for_each_point_of_life() {
    let db = db();
    let d = prep(&[db.get("Ajani, Caller of the Pride").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ajani = put(&mut g, 0, 0);
    let k = ability(&d, 0, "x is your life total");
    fire(&mut g, ajani, k);
    let cats = g.perms.iter().filter(|x| x.is_token()).count();
    assert_eq!(cats, 30);
}

/// Infestation Sage's token is an Insect creature (the card text had lost "creature").
#[test]
fn infestation_sage_leaves_an_insect() {
    let db = db();
    let d = prep(&[db.get("Infestation Sage").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let sage = put(&mut g, 0, 0);
    g.destroy(g.idx(sage).unwrap());
    g.run_pending();
    g.sba();
    let tok = g.perms.iter().find(|x| x.is_token()).expect("a token");
    assert!(tok.subtypes.iter().any(|s| s == "insect"));
    assert!(tok.is_creature() && tok.has(FLYING));
}

/// Rewrite History: "whenever one or more creatures you control become tapped" - for any
/// reason, once for creatures tapped together.
#[test]
fn rewrite_history_sees_creatures_becoming_tapped() {
    let db = db();
    let d = prep(&[
        db.get("Rewrite History").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let plan = put(&mut g, 0, 0);
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 1);
    for id in [a, b] {
        let i = g.idx(id).unwrap();
        g.perms[i].tapped = true;
        g.became_tapped(id);
    }
    g.run_pending();
    assert_eq!(
        perm(&g, plan).other_counters,
        1,
        "two tapped together: once"
    );
    let theirs = put(&mut g, 1, 1);
    let i = g.idx(theirs).unwrap();
    g.perms[i].tapped = true;
    g.became_tapped(theirs);
    g.run_pending();
    assert_eq!(
        perm(&g, plan).other_counters,
        1,
        "not an opponent's creature"
    );
}

/// Kiora of Salt and Sand: "untap target attacking creature. It can't be blocked this
/// turn" - "it" is the target, not Kiora.
#[test]
fn kiora_makes_the_untapped_attacker_unblockable() {
    let db = db();
    let d = prep(&[
        db.get("Kiora of Salt and Sand").unwrap().clone(),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("7", "7"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let kiora = put(&mut g, 0, 0);
    let giant = put(&mut g, 0, 1);
    let i = g.idx(giant).unwrap();
    g.perms[i].attacking = true;
    g.perms[i].tapped = true;
    g.players[0].loyalty_turn = true;
    let k = ability(&d, 0, "whenever you attack");
    fire(&mut g, kiora, k);
    assert!(
        perm(&g, giant).has(UNBLOCKABLE),
        "the attacker can't be blocked"
    );
    assert!(!perm(&g, giant).tapped);
    assert!(!perm(&g, kiora).has(UNBLOCKABLE), "not Kiora herself");
}

/// Medic's Kitesail: the equipped creature has "whenever this creature attacks, you gain 1
/// life" - played as the Equipment's trigger for the creature it is attached to.
#[test]
fn medics_kitesail_gives_its_quoted_attack_trigger() {
    let db = db();
    let d = prep(&[
        db.get("Medic's Kitesail").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let kite = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    let other = put(&mut g, 0, 1);
    let i = g.idx(kite).unwrap();
    g.perms[i].attached = Some(bear);
    g.recalc();
    let k = ability_of(&g, kite, |a| {
        a.text.contains("you gain 1 life") && a.trig != Trig::Static
    });
    assert!(matches!(
        d.cards[0].abilities[k].trig,
        Trig::Event(Ev::EachAttacker, _)
    ));
    // The creature without the Kitesail attacks: nothing. The equipped one: 1 life.
    let snap = perm(&g, other).clone();
    g.emit_about(Ev::EachAttacker, 0, &snap);
    g.run_pending();
    assert_eq!(g.players[0].life, 30);
    let snap = perm(&g, bear).clone();
    g.emit_about(Ev::EachAttacker, 0, &snap);
    g.run_pending();
    assert_eq!(g.players[0].life, 31);
}

/// Crystal Barricade ("you have hexproof"): an opponent's "target opponent" finds no one.
#[test]
fn crystal_barricade_gives_its_controller_hexproof() {
    let db = db();
    let d = prep(&[
        db.get("Crystal Barricade").unwrap().clone(),
        card(
            "Drainer",
            "{2}{B}",
            "Creature — Vampire",
            "When this creature enters, target opponent loses 3 life.",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 1, 0);
    assert!(g.player_hexproof(1) && !g.player_hexproof(0));
    put(&mut g, 0, 1);
    assert_eq!(g.players[1].life, 30, "can't be targeted");
    put(&mut g, 1, 1);
    assert_eq!(
        g.players[0].life, 27,
        "its own controller's abilities target freely"
    );
}

/// Captain America, Super-Soldier: "you and other Heroes you control have hexproof" while
/// he has a shield counter.
#[test]
fn captain_america_super_soldier_gives_his_player_hexproof() {
    let db = db();
    let d = prep(&[db.get("Captain America, Super-Soldier").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cap = put(&mut g, 1, 0);
    assert!(g.player_hexproof(1));
    let i = g.idx(cap).unwrap();
    g.perms[i].shield = 0;
    assert!(!g.player_hexproof(1), "no shield counter: no hexproof");
}

/// Super-Soldier Serum: "whenever enchanted creature attacks or blocks" - also on a block.
#[test]
fn super_soldier_serum_attaches_equipment_on_a_block() {
    let db = db();
    let d = prep(&[
        db.get("Super-Soldier Serum").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Blade",
            "{1}",
            "Artifact — Equipment",
            "Equipped creature gets +1/+1.\nEquip {2}",
            None,
        ),
        card(
            "Berserker",
            "{1}{R}",
            "Creature — Human Berserker",
            "This creature attacks each combat if able.",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let bear = put(&mut g, 0, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(bear);
    let blade = put(&mut g, 0, 2);
    let i = g.idx(blade).unwrap();
    g.perms[i].attached = None;
    g.recalc();
    put(&mut g, 1, 3);
    g.combat(1);
    assert!(g.players[0].life == 30, "the Bear blocked");
    assert_eq!(
        perm(&g, blade).attached,
        Some(bear),
        "attached on the block"
    );
}

/// Chandra, Flameshaper: "8 damage divided as you choose among any number of target
/// creatures and/or planeswalkers" - not all 8 on one.
#[test]
fn chandra_flameshaper_divides_her_damage() {
    let db = db();
    let d = prep(&[
        db.get("Chandra, Flameshaper").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let chandra = put(&mut g, 0, 0);
    let foes = [put(&mut g, 1, 1), put(&mut g, 1, 1), put(&mut g, 1, 2)];
    let k = ability(&d, 0, "8 damage divided");
    fire(&mut g, chandra, k);
    assert!(
        foes.iter().all(|&id| g.idx(id).is_none()),
        "3 + 3 + 2: all three die"
    );
}

/// Myojin of Night's Reach: the divinity counter only "if you cast it from your hand";
/// "each opponent discards their hand" is a discard of each card.
#[test]
fn myojin_needs_the_hand_and_discards_card_by_card() {
    let db = db();
    let d = prep(&[
        db.get("Myojin of Night's Reach").unwrap().clone(),
        card(
            "Grudge",
            "{3}{B}",
            "Creature — Spirit",
            "When you discard this card, you gain 3 life.",
            Some(("2", "2")),
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.ext.entering_cast = true;
    let i = g.enter_card(0, 0, 0, false).unwrap();
    assert_eq!(g.perms[i].other_counters, 0, "cast, but not from the hand");
    g.ext.entering_from_hand = true;
    let i = g.enter_card(0, 0, 0, false).unwrap();
    assert_eq!(g.perms[i].other_counters, 1, "cast from the hand");
    g.ext.entering_cast = false;
    g.ext.entering_from_hand = false;
    let myojin = g.perms[i].id;
    g.players[1].hand = vec![1, 2];
    let k = ability(&d, 0, "each opponent discards their hand");
    fire(&mut g, myojin, k);
    assert!(g.players[1].hand.is_empty());
    assert_eq!(g.players[1].life, 33, "the discarded card's own ability");
}

/// Loki Laufeyson: "mana value less than or equal to Loki's power" is checked as the
/// spell is cast, not when his ability resolved.
#[test]
fn loki_laufeyson_checks_his_power_when_the_spell_is_cast() {
    let db = db();
    let d = prep(&[
        db.get("Loki Laufeyson").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        card("Feast", "{2}{W}", "Instant", "You gain 3 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let loki = put(&mut g, 0, 0);
    lands(&mut g, 0, 3, 'W');
    let k = ability(&d, 0, "when you next cast an instant or sorcery");
    fire(&mut g, loki, k);
    let i = g.idx(loki).unwrap();
    g.add_counters(i, 2);
    g.recalc();
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.players[0].life, 36,
        "power 4 now: the 3-mana spell is copied"
    );
}

/// Wonder Man, Hollywood Hero: "each power-up ability of permanents you control can be
/// activated an additional time".
#[test]
fn wonder_man_allows_a_second_power_up() {
    let db = db();
    let d = prep(&[
        db.get("Wonder Man, Hollywood Hero").unwrap().clone(),
        db.get("Loki Laufeyson").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let loki = put(&mut g, 0, 1);
    lands(&mut g, 0, 15, 'R');
    let k = ability_of(&g, loki, |a| matches!(a.trig, Trig::PowerUp(_)));
    assert!(g.activate(0, loki, k));
    assert!(g.activate(0, loki, k), "a second time with Wonder Man");
    assert!(!g.activate(0, loki, k), "not a third");
    assert_eq!(perm(&g, loki).counters, 4);
}

/// Tomik, Orzhov Lawmage: no more than one creature can attack each planeswalker of his
/// controller.
#[test]
fn tomik_lets_only_one_creature_attack_a_planeswalker() {
    let db = db();
    let d = prep(&[
        db.get("Tomik, Orzhov Lawmage").unwrap().clone(),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ajani = put(&mut g, 1, 1);
    let a = put(&mut g, 0, 2);
    let b = put(&mut g, 0, 2);
    let c = put(&mut g, 0, 2);
    let all = vec![
        (a, Def::Walker(ajani)),
        (b, Def::Walker(ajani)),
        (c, Def::Player(1)),
    ];
    let mut declared = all.clone();
    g.limit_walker_attackers(&mut declared);
    assert_eq!(declared.len(), 3, "without Tomik: all attack");
    put(&mut g, 1, 0);
    let mut declared = all.clone();
    g.limit_walker_attackers(&mut declared);
    assert_eq!(declared.len(), 2, "one at Ajani, one at the player");
    assert!(declared.iter().any(|x| x.0 == a) && declared.iter().any(|x| x.0 == c));
}

/// Wilt-Leaf Liege: discarded because of an opponent's spell, it is put onto the
/// battlefield instead.
#[test]
fn wilt_leaf_liege_enters_when_an_opponent_makes_you_discard_it() {
    let db = db();
    let d = prep(&[
        db.get("Wilt-Leaf Liege").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        card(
            "Rot",
            "{2}{B}",
            "Sorcery",
            "Target opponent discards two cards.",
            None,
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'B');
    g.players[0].hand = vec![2];
    g.players[1].hand = vec![0, 3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.players[1].hand.is_empty());
    assert!(
        g.perms
            .iter()
            .any(|x| x.card == Some((1, 0)) && x.ctrl == 1),
        "the Liege is on the battlefield"
    );
    assert!(!g.players[1].graveyard.contains(&0));
    // Its owner's own discard: to the graveyard.
    g.players[1].hand = vec![0];
    g.discard(1);
    assert!(g.players[1].graveyard.contains(&0));
}

/// Adaptive Automaton "is the chosen type in addition to its other types": the type most
/// of its controller's creatures share.
#[test]
fn adaptive_automaton_is_the_chosen_type() {
    let db = db();
    let d = prep(&[
        db.get("Adaptive Automaton").unwrap().clone(),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    let elf = put(&mut g, 0, 1);
    let robot = put(&mut g, 0, 0);
    g.recalc();
    assert!(perm(&g, robot).subtypes.iter().any(|s| s == "elf"));
    assert_eq!(perm(&g, elf).p, 2, "the other Elves still get +1/+1");
    assert_eq!(perm(&g, robot).p, 2, "not itself");
}

/// Roads Go Ever, Ever On, chapter IV: "whenever you attack this turn, target creature you
/// control gets +1/+1 until end of turn for each Plains you control".
#[test]
fn roads_go_ever_on_chapter_four_pumps_an_attacker() {
    let db = db();
    let d = prep(&[
        db.get("Roads Go Ever, Ever On").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![2; 10].into();
    let saga = put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'W');
    put(&mut g, 0, 2);
    let k = ability(&d, 0, "whenever you attack this turn");
    fire(&mut g, saga, k);
    g.combat(0);
    assert_eq!(
        g.players[1].life, 26,
        "2 power and +1/+1 for each of two Plains"
    );
}

/// Niv-Mizzet, Visionary: "you draw that many cards" - the noncombat damage dealt.
#[test]
fn niv_mizzet_visionary_draws_the_damage_dealt() {
    let db = db();
    let d = prep(&[
        db.get("Niv-Mizzet, Visionary").unwrap().clone(),
        card(
            "Ping",
            "{R}",
            "Sorcery",
            "Ping deals 2 damage to each opponent.",
            None,
        ),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 1, 'R');
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 28);
    assert_eq!(g.players[0].hand.len(), 2, "two damage: two cards");
}

/// Hexhaven Invigorator: "up to that many land cards" - the damage it was dealt.
#[test]
fn hexhaven_invigorator_fetches_as_many_lands_as_the_damage() {
    let db = db();
    let d = prep(&[
        db.get("Hexhaven Invigorator").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 10].into();
    let hex = put(&mut g, 0, 0);
    let i = g.idx(hex).unwrap();
    g.damage_perm(i, 3, false);
    g.run_pending();
    g.sba();
    let lands = g.perms.iter().filter(|x| x.is(T_LAND)).count();
    assert_eq!(lands, 3, "three damage: three lands");
}

/// Heroic Feast: "choose up to that many target creatures" - the life gained.
#[test]
fn heroic_feast_counters_as_many_creatures_as_life_gained() {
    let db = db();
    let d = prep(&[
        db.get("Heroic Feast").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    for _ in 0..3 {
        put(&mut g, 0, 1);
    }
    let counters = |g: &Game| g.perms.iter().map(|x| x.counters as i32).sum::<i32>();
    g.gain_life(0, 1);
    g.run_pending();
    g.sba();
    assert_eq!(counters(&g), 1, "one life: one creature");
    g.gain_life(0, 2);
    g.run_pending();
    g.sba();
    assert_eq!(counters(&g), 3, "two life: two creatures");
}

/// Sylvan Scavenging: the Raccoon mode only "if you control a creature with power 4 or
/// greater".
#[test]
fn sylvan_scavenging_makes_a_raccoon_only_with_a_big_creature() {
    let db = db();
    let d = prep(&[
        db.get("Sylvan Scavenging").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let s = put(&mut g, 0, 0);
    let k = ability(&d, 0, "choose one");
    fire(&mut g, s, k);
    assert_eq!(g.perms.len(), 1, "no creature with power 4: no Raccoon");
    let giant = put(&mut g, 0, 1);
    let i = g.idx(giant).unwrap();
    g.perms[i].counters = 0;
    fire(&mut g, s, k);
    assert!(
        g.perms.len() == 3 || perm(&g, giant).counters == 1,
        "with one: a Raccoon or a counter"
    );
    let text = d.cards[0].abilities[k].mode_text(1).0;
    assert!(g.mode_condition_holds(0, text));
    g.perms.retain(|x| x.id != giant);
    assert!(!g.mode_condition_holds(0, text));
}

/// Settle the Wreckage: the player whose attackers were exiled fetches that many basic
/// lands, tapped.
#[test]
fn settle_the_wreckage_gives_basic_lands_for_the_exiled_attackers() {
    let db = db();
    let d = prep(&[
        db.get("Settle the Wreckage").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 0, 4, 'W');
    g.players[1].library = vec![1; 10].into();
    let a = put(&mut g, 1, 2);
    let b = put(&mut g, 1, 2);
    put(&mut g, 1, 2);
    for id in [a, b] {
        let i = g.idx(id).unwrap();
        g.perms[i].attacking = true;
    }
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(a).is_none() && g.idx(b).is_none());
    let theirs: Vec<&Perm> = g
        .perms
        .iter()
        .filter(|x| x.ctrl == 1 && x.is(T_LAND))
        .collect();
    assert_eq!(theirs.len(), 2, "two attackers exiled: two basic lands");
    assert!(theirs.iter().all(|x| x.tapped));
}

/// Zul Ashur, Lich Lord: "you may cast target Zombie creature card from your graveyard
/// this turn" - a Zombie creature card, and only this turn.
#[test]
fn zul_ashur_lets_a_zombie_be_cast_from_the_graveyard_this_turn() {
    let db = db();
    let d = prep(&[
        db.get("Zul Ashur, Lich Lord").unwrap().clone(),
        card("Ghoul", "{1}{B}", "Creature — Zombie", "", Some(("2", "2"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let zul = put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'B');
    g.players[0].graveyard = vec![1, 2, 3];
    let k = ability(&d, 0, "you may cast target zombie");
    assert!(g.activate(0, zul, k));
    assert_eq!(g.players[0].recast, vec![1], "the Zombie, not the instant");
    g.cleanup(0);
    assert!(g.players[0].recast.is_empty(), "only this turn");
    let i = g.idx(zul).unwrap();
    g.perms[i].tapped = false;
    assert!(g.activate(0, zul, k));
    assert!(g.cast(0, Src::Graveyard(0), CastOpts::default()));
    assert!(g.perms.iter().any(|x| x.card == Some((0, 1))));
}

/// Developer aid: `CARD="Name;Name" cargo test --release --lib dump_card -- --ignored
/// --nocapture` prints how cards compile.
#[test]
#[ignore]
fn dump_card() {
    let db = db();
    for name in std::env::var("CARD").unwrap_or_default().split(';') {
        let Some(c) = db.get(name) else { continue };
        let s = compile(c);
        println!("## {} cost {:?} kw {:#x}", s.name, s.cost, s.kw);
        for a in &s.abilities {
            println!(
                "  [{:?} | {:?} | opt {} | once/turn {}] {}\n      {:?}",
                a.trig, a.cond, a.optional, a.once_per_turn, a.text, a.effects
            );
        }
    }
}

/// Ordeal of Nylea: sacrificed once the creature has three +1/+1 counters, and only its own
/// sacrifice fetches the two basic lands.
#[test]
fn ordeal_of_nylea_is_sacrificed_at_three_counters_and_fetches_lands() {
    let db = db();
    let d = prep(&[
        db.get("Ordeal of Nylea").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![2; 10].into();
    let bear = put(&mut g, 0, 1);
    let other = put(&mut g, 0, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(bear);
    let ordeal = g.perms[i].id;
    g.run_pending();
    let lands = |g: &Game| g.perms.iter().filter(|x| x.is(T_LAND)).count();
    // Another permanent is sacrificed: not the Ordeal's trigger.
    let i = g.idx(other).unwrap();
    g.sacrifice(i);
    g.run_pending();
    assert_eq!(lands(&g), 0, "only when the Ordeal itself is sacrificed");
    let k = ability(&d, 0, "whenever enchanted creature attacks");
    let attack = |g: &mut Game| {
        let i = g.idx(ordeal).unwrap();
        g.pending.push(Pending {
            ctrl: 0,
            source: Some(ordeal),
            card: g.perms[i].card.unwrap(),
            back: false,
            ability: k as u16,
            snapshot: None,
            subject: Some(bear),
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
    };
    attack(&mut g);
    attack(&mut g);
    assert_eq!(perm(&g, bear).counters, 2);
    assert!(g.idx(ordeal).is_some(), "two counters: it stays");
    attack(&mut g);
    assert_eq!(perm(&g, bear).counters, 3);
    assert!(g.idx(ordeal).is_none(), "three counters: sacrificed");
    assert_eq!(lands(&g), 2, "two basic lands");
    assert!(g.perms.iter().filter(|x| x.is(T_LAND)).all(|x| x.tapped));
}

/// Inspired Tethermage: "whenever you put one or more loyalty counters on a planeswalker" -
/// empowering Jace and a plus loyalty ability, not +1/+1 counters.
#[test]
fn inspired_tethermage_grows_with_loyalty_counters() {
    let db = db();
    let d = prep(&[
        db.get("Inspired Tethermage").unwrap().clone(),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let mage = put(&mut g, 0, 0);
    lands(&mut g, 0, 6, 'G');
    let k = ability(&d, 0, "empower jace 2");
    assert!(g.activate(0, mage, k));
    assert_eq!(perm(&g, mage).counters, 1, "Jace got loyalty counters");
    let ajani = put(&mut g, 0, 1);
    assert_eq!(
        perm(&g, mage).counters,
        1,
        "entering with loyalty is not putting"
    );
    let plus = ability_of(&g, ajani, |a| matches!(a.trig, Trig::Loyalty(n) if n > 0));
    assert!(g.activate(0, ajani, plus));
    // Ajani's +1 puts a +1/+1 counter on a creature (the Tethermage): one more besides.
    let c = perm(&g, mage).counters;
    assert_eq!(c, 3, "Ajani's counter and one for his +1 loyalty");
    let i = g.idx(ajani).unwrap();
    g.add_counters(i, 1);
    g.run_pending();
    assert_eq!(perm(&g, mage).counters, c, "not for +1/+1 counters");
}

/// Thranduil's Decree: a countered permanent spell is exiled and the Decree's player may
/// cast that card for free; nothing is cast for free from the hand.
#[test]
fn thranduils_decree_exiles_the_countered_permanent_spell() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample\nWhen this creature enters, draw two cards.",
            Some(("8", "8")),
        ),
    ]);
    let d1 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Thranduil's Decree").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 6, 'G');
    lands(&mut g, 1, 6, 'U');
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![1, 2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(!g.perms.iter().any(|x| x.card == Some((0, 1))), "countered");
    assert!(
        g.players[0].exile.contains(&1),
        "exiled, not in the graveyard"
    );
    assert!(!g.players[0].graveyard.contains(&1));
    assert_eq!(g.players[1].hand, vec![2], "no free spell from the hand");
    // The Decree's player casts the exiled card without paying.
    assert_eq!(g.players[1].playable.len(), 1);
    g.active = 1;
    assert!(g.cast(1, Src::Exile(0), CastOpts::default()));
    assert!(
        g.perms
            .iter()
            .any(|x| x.card == Some((0, 1)) && x.ctrl == 1),
        "cast from exile for free"
    );
    assert!(
        g.perms.iter().filter(|x| x.ctrl == 1 && x.tapped).count() <= 6,
        "only the Decree was paid for"
    );
}

/// Bilbo's Gambit: "return target spell to its owner's hand".
#[test]
fn bilbos_gambit_returns_the_spell_to_its_owners_hand() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample\nWhen this creature enters, draw two cards.",
            Some(("8", "8")),
        ),
    ]);
    let d1 = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Bilbo's Gambit").unwrap().clone(),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 6, 'G');
    lands(&mut g, 1, 2, 'W');
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(!g.perms.iter().any(|x| x.card == Some((0, 1))));
    assert_eq!(g.players[0].hand, vec![1], "back in its owner's hand");
    assert!(g.players[1].graveyard.contains(&1), "the Gambit was used");
}

/// Master of Barbs: "whenever one or more opponents are dealt noncombat damage" - once for
/// a spell that damages each opponent.
#[test]
fn master_of_barbs_triggers_once_for_damage_to_each_opponent() {
    let db = db();
    let d = prep(&[
        db.get("Master of Barbs").unwrap().clone(),
        card(
            "Ping",
            "{R}",
            "Sorcery",
            "Ping deals 1 damage to each opponent.",
            None,
        ),
        Card::basic_land("Mountain", 'R'),
    ]);
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    let mut g = Game::new(&[&d, &d, &d], &rules, Rng::new(7));
    g.round = 3;
    g.active = 0;
    let barbs = put(&mut g, 0, 0);
    lands(&mut g, 0, 1, 'R');
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 29);
    assert_eq!(g.players[2].life, 29);
    assert_eq!(perm(&g, barbs).p, 3, "+1/+0 once, not once per opponent");
}

/// "Sacrifice an artifact or creature" (Kingpin's Enforcers, Gollum the Abandoned) takes a
/// creature too; "sacrifice another creature or planeswalker: ~ gets -2/-0" (Loot).
#[test]
fn sacrifice_costs_naming_two_kinds_take_either() {
    let db = db();
    let d = prep(&[
        db.get("Kingpin's Enforcers").unwrap().clone(),
        db.get("Gollum the Abandoned").unwrap().clone(),
        db.get("Loot, the Anomaly").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'B');
    let enforcers = put(&mut g, 0, 0);
    let t = token(&mut g, 0, 1);
    let k = ability(&d, 0, "sacrifice an artifact or creature");
    let hand = g.players[0].hand.len();
    assert!(g.activate(0, enforcers, k), "a creature pays for it");
    assert!(g.idx(t).is_none());
    assert_eq!(g.players[0].hand.len(), hand + 1);
    // Gollum, from the graveyard.
    g.players[0].graveyard = vec![1];
    let k = ability(&d, 1, "sacrifice an artifact or creature");
    assert!(
        g.graveyard_activation_cost(0, 0, k).is_none(),
        "nothing to sacrifice"
    );
    token(&mut g, 0, 1);
    assert!(g.graveyard_activation_cost(0, 0, k).is_some());
    // Loot: his power goes down by 2.
    let loot = put(&mut g, 0, 2);
    g.players[0].graveyard = vec![3; 7];
    let k = ability(&d, 2, "sacrifice another creature or planeswalker");
    assert!(g.activate(0, loot, k));
    g.recalc();
    assert_eq!(perm(&g, loot).p, -4, "-2/-0 until end of turn");
}

/// Wolverine, Fierce Fighter: each time he is dealt damage, the damage already on him is
/// healed.
#[test]
fn wolverine_heals_earlier_damage_when_dealt_damage() {
    let db = db();
    let d = prep(&[db.get("Wolverine, Fierce Fighter").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    let w = put(&mut g, 0, 0);
    let i = g.idx(w).unwrap();
    g.damage_perm(i, 3, false);
    g.damage_perm(i, 4, false);
    g.sba();
    assert_eq!(perm(&g, w).damage, 4, "only the last damage stays");
}

/// Lyra, Tolarian Archangel: "{3}{U}{U}: until end of turn, whenever Lyra deals combat
/// damage to a player, draw two cards" - a trigger for later hits, nothing at once.
#[test]
fn lyra_draws_when_she_hits_after_the_activation() {
    let db = db();
    let d = prep(&[
        db.get("Lyra, Tolarian Archangel").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let lyra = put(&mut g, 0, 0);
    lands(&mut g, 0, 10, 'U');
    let k = ability(&d, 0, "draw two cards");
    // Activated twice before combat: nothing yet.
    assert!(g.activate(0, lyra, k));
    assert!(g.activate(0, lyra, k));
    assert_eq!(g.players[0].hand.len(), 0, "no cards until she hits");
    g.combat(0);
    assert_eq!(g.players[1].life, 27);
    assert_eq!(g.players[0].hand.len(), 4, "two cards per activation");
    // Activated after the damage: nothing; and the trigger ends with the turn.
    g.players[0].hand.clear();
    for i in 0..g.perms.len() {
        g.perms[i].tapped = false;
    }
    assert!(g.activate(0, lyra, k));
    assert_eq!(g.players[0].hand.len(), 0, "she already hit: nothing");
    g.cleanup(0);
    assert!(g.ext.eot_hit_triggers.is_empty());
}

/// The bot activates Lyra's ability once she attacks unblocked, with the mana to spare.
#[test]
fn the_bot_activates_lyra_when_she_is_unblocked() {
    let db = db();
    let d = prep(&[
        db.get("Lyra, Tolarian Archangel").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 5, 'U');
    g.combat(0);
    assert_eq!(g.players[1].life, 27);
    assert_eq!(g.players[0].hand.len(), 2);
}

/// Thunderbolts Conspiracy: has flash; "return it" is the Villain that died (not another
/// creature card, and nothing for a token), back as a Hero with a finality counter.
#[test]
fn thunderbolts_conspiracy_returns_the_villain_that_died() {
    let db = db();
    let d = prep(&[
        db.get("Thunderbolts Conspiracy").unwrap().clone(),
        card(
            "Thug",
            "{1}{B}",
            "Creature — Human Villain",
            "",
            Some(("2", "2")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    assert!(d.cards[0].kw & FLASH != 0, "flash (official text)");
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    // A Villain token dies: no card returns.
    g.players[0].graveyard = vec![2];
    let t = token(&mut g, 0, 1);
    let i = g.idx(t).unwrap();
    g.perms[i].subtypes.push("villain".into());
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 2))),
        "a token died: the Bear stays in the graveyard"
    );
    // The Thug dies, and other cards land on top of it.
    let thug = put(&mut g, 0, 1);
    let i = g.idx(thug).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.players[0].graveyard.extend([2, 2]);
    g.run_pending();
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("the Thug is back");
    assert!(back.finality);
    assert!(back.subtypes.iter().any(|s| s == "hero"));
    assert!(!g.perms.iter().any(|x| x.card == Some((0, 2))));
}

/// Ferocity of the Hunt: "when enchanted creature dies, return that card" - that creature's
/// card, and only when it died.
#[test]
fn ferocity_of_the_hunt_returns_the_enchanted_creature() {
    let db = db();
    let d = prep(&[
        db.get("Ferocity of the Hunt").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ogre = put(&mut g, 0, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(ogre);
    let aura = g.perms[i].id;
    g.run_pending();
    // The Aura alone is destroyed: nothing returns.
    g.players[0].graveyard = vec![2];
    let i = g.idx(aura).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    g.sba();
    assert!(!g.perms.iter().any(|x| x.card == Some((0, 2))));
    // The enchanted creature dies, with other creature cards above it in the graveyard.
    g.players[0].graveyard.clear();
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(ogre);
    g.run_pending();
    let i = g.idx(ogre).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.players[0].graveyard.extend([2, 2]);
    g.sba();
    g.run_pending();
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("the Ogre is back");
    assert!(back.tapped);
    assert!(!g.perms.iter().any(|x| x.card == Some((0, 2))));
}

/// Multiply by Zero: "target creature has base power and toughness 0/0 until end of turn" -
/// +1/+1 counters still count.
#[test]
fn multiply_by_zero_sets_only_the_base_size() {
    let db = db();
    let d = prep(&[
        db.get("Multiply by Zero").unwrap().clone(),
        Card::basic_land("Swamp", 'B'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    let bear = put(&mut g, 1, 2);
    let i = g.idx(bear).unwrap();
    g.add_counters(i, 2);
    g.recalc();
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.sba();
    let x = perm(&g, bear);
    assert_eq!((x.p, x.t), (2, 2), "0/0 with two +1/+1 counters");
    // A creature with nothing else dies.
    let plain = put(&mut g, 1, 2);
    let i = g.idx(bear).unwrap();
    g.leave(i, Zone::Exile, false);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.sba();
    assert!(g.idx(plain).is_none(), "a 0/0 dies");
}

/// Twinflame Tyrant: doubles damage only to opponents and their permanents, doubles fight
/// damage, and two Tyrants double twice.
#[test]
fn twinflame_tyrant_doubles_damage_to_opponents_only() {
    let db = db();
    let d = prep(&[
        db.get("Twinflame Tyrant").unwrap().clone(),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("2", "9"))),
        card(
            "Quake",
            "{R}",
            "Sorcery",
            "Quake deals 1 damage to each creature and each player.",
            None,
        ),
        Card::basic_land("Mountain", 'R'),
        card(
            "Brawl",
            "{G}",
            "Sorcery",
            "Target creature you control fights target creature you don't control.",
            None,
        ),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let tyrant = put(&mut g, 0, 0);
    let mine = put(&mut g, 0, 1);
    let theirs = put(&mut g, 1, 1);
    lands(&mut g, 0, 1, 'R');
    lands(&mut g, 0, 1, 'G');
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, mine).damage, 1, "my own creature: not doubled");
    assert_eq!(perm(&g, tyrant).damage, 1);
    assert_eq!(g.players[0].life, 29, "myself: not doubled");
    assert_eq!(
        perm(&g, theirs).damage,
        2,
        "an opponent's creature: doubled"
    );
    assert_eq!(g.players[1].life, 28);
    // A fight: my creature's damage is doubled, theirs is not.
    let i = g.idx(tyrant).unwrap();
    g.leave(i, Zone::Exile, false);
    for id in [mine, theirs] {
        let i = g.idx(id).unwrap();
        g.perms[i].damage = 0;
    }
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    let i = g.idx(mine).unwrap();
    assert_eq!(g.damage_times(0, Some(g.perms[i].id), 1), 4, "two Tyrants");
    assert_eq!(g.damage_times(0, Some(g.perms[i].id), 0), 1);
    g.players[0].hand = vec![4];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        perm(&g, theirs).damage == 8 || perm(&g, theirs).damage == 12,
        "fight damage is doubled twice: {}",
        perm(&g, theirs).damage
    );
}

/// Harbinger of the Tides: castable at instant speed for {2} more, always.
#[test]
fn harbinger_of_the_tides_has_flash_for_two_more() {
    let db = db();
    let d = prep(&[
        db.get("Harbinger of the Tides").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].hand = vec![0];
    for _ in 0..8 {
        assert!(ai::has_flash(&g, 0, &d.cards[0]), "always, not a coin flip");
    }
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 2, "as a sorcery: {{U}}{{U}}");
    g.active = 1;
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 4, "on another player's turn: {{2}} more");
    g.active = 0;
    g.in_combat = true;
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 4, "during combat: {{2}} more");
}

/// Chandra, Chill of Compliance: "[+1]: Surveil 1. If you put a noncreature, nonland card
/// into your graveyard this way, put that card into your hand."
#[test]
fn chandra_chill_of_compliance_takes_the_surveilled_spell() {
    let db = db();
    let d = prep(&[
        db.get("Chandra, Chill of Compliance").unwrap().clone(),
        card(
            "Bolt",
            "{R}",
            "Instant",
            "Bolt deals 3 damage to any target.",
            None,
        ),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let chandra = put(&mut g, 0, 0);
    g.players[0].library = vec![2, 2, 1].into();
    let k = ability_of(&g, chandra, |a| a.text.contains("surveil 1"));
    assert!(g.activate(0, chandra, k));
    assert_eq!(g.players[0].hand, vec![1], "the instant goes to hand");
    assert_eq!(g.players[0].library.len(), 2);
    assert!(g.players[0].graveyard.is_empty());
    // A land on top: an ordinary surveil.
    let i = g.idx(chandra).unwrap();
    g.perms[i].loyalty_turn = 0;
    assert!(g.activate(0, chandra, k));
    assert_eq!(g.players[0].hand, vec![1], "a land is not taken");
}

/// Dropkick Bomber: the Goblin gains flying and "when this creature deals combat damage,
/// sacrifice it" until end of turn.
#[test]
fn dropkick_bombers_goblin_is_sacrificed_after_combat_damage() {
    let db = db();
    let d = prep(&[
        db.get("Dropkick Bomber").unwrap().clone(),
        card("Grunt", "{R}", "Creature — Goblin", "", Some(("1", "1"))),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let bomber = put(&mut g, 0, 0);
    let grunt = put(&mut g, 0, 1);
    lands(&mut g, 0, 1, 'R');
    let k = ability(&d, 0, "gains flying");
    assert!(g.activate(0, bomber, k));
    assert!(perm(&g, grunt).has(FLYING));
    g.combat(0);
    assert!(
        g.players[1].life <= 28,
        "the Goblin hit (2/2 with the Bomber)"
    );
    assert!(
        g.idx(grunt).is_none(),
        "sacrificed after dealing combat damage"
    );
    assert!(g.idx(bomber).is_some());
}

/// Gollum, Riddle Master: odd or even is chosen as he enters; only spells of that parity
/// set him off.
#[test]
fn gollum_riddle_master_triggers_on_the_chosen_parity() {
    let db = db();
    let d = prep(&[
        db.get("Gollum, Riddle Master").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    // The opponent has shown two even cards: even is chosen.
    put(&mut g, 1, 1);
    put(&mut g, 1, 1);
    lands(&mut g, 1, 6, 'G');
    let gollum = put(&mut g, 0, 0);
    assert_eq!(g.ext.parity_chosen, vec![(gollum, false)]);
    let state = |g: &Game| {
        (
            perm(g, gollum).counters as i32,
            g.players[0].hand.len() as i32,
            g.players[0].life,
        )
    };
    let before = state(&g);
    for _ in 0..3 {
        g.players[1].hand = vec![2];
        assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    }
    assert_eq!(state(&g), before, "odd spells: never");
    g.players[1].hand = vec![1];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert_ne!(state(&g), before, "an even spell: one of the modes");
}

/// Finale of Revelation: exiled after resolving; with X of 10 or more the graveyard is
/// shuffled back first, up to five lands untap and the hand size limit is gone.
#[test]
fn finale_of_revelation_exiles_itself_and_does_everything_at_ten() {
    let db = db();
    let d = prep(&[
        db.get("Finale of Revelation").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'U');
    g.players[0].hand = vec![0];
    let x = |n| CastOpts {
        x: Some(n),
        ..CastOpts::default()
    };
    assert!(g.cast(0, Src::Hand(0), x(3)));
    assert_eq!(g.players[0].hand.len(), 3, "X = 3");
    assert!(g.players[0].exile.contains(&0), "exiled");
    assert!(!g.players[0].graveyard.contains(&0));
    assert_eq!(g.players[0].px.no_max_hand, 0);
    // X = 10.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 12, 'U');
    g.players[0].library = vec![1; 6].into();
    g.players[0].graveyard = vec![1; 6];
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), x(10)));
    assert_eq!(
        g.players[0].hand.len(),
        10,
        "ten cards: the graveyard was shuffled in"
    );
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.players[0].library.len(), 2);
    assert_eq!(
        g.perms.iter().filter(|x| !x.tapped).count(),
        5,
        "five lands untapped"
    );
    assert_ne!(g.players[0].px.no_max_hand, 0);
    g.cleanup(0);
    assert_eq!(g.players[0].hand.len(), 10, "no maximum hand size");
}

/// 'Planeswalkers you control have "[-4]: Create a 4/4 green Beast creature token with
/// trample."' (Way of the Wildspeaker): a planeswalker pays the loyalty, once a turn.
#[test]
fn way_of_the_wildspeaker_grants_its_loyalty_ability() {
    let db = db();
    let d = prep(&[db.get("Way of the Wildspeaker").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let way = put(&mut g, 0, 0);
    let jace = g
        .perms
        .iter()
        .find(|x| x.tok == Tok::Jace)
        .expect("empower Jace 7")
        .id;
    assert_eq!(perm(&g, jace).loyalty, 7);
    let k = ability_of(&g, way, |a| a.trig == Trig::Loyalty(-4));
    assert!(g.activate(0, way, k));
    assert_eq!(perm(&g, jace).loyalty, 3, "Jace paid");
    let beast = g
        .perms
        .iter()
        .find(|x| x.is_creature())
        .expect("a Beast token");
    assert_eq!((beast.p, beast.t), (4, 4));
    assert!(beast.has(TRAMPLE));
    assert!(!g.activate(0, way, k), "one loyalty ability a turn");
    // Next turn Jace has 3 loyalty: -4 can't be paid.
    let i = g.idx(jace).unwrap();
    g.perms[i].loyalty_turn = 0;
    assert!(!g.activate(0, way, k));
    // The bot uses it when a planeswalker can pay.
    g.perms[i].loyalty = 9;
    ai::main_phase(&mut g, 0, false);
    assert_eq!(
        g.perms.iter().filter(|x| x.is_creature()).count(),
        2,
        "the bot makes another Beast"
    );
    assert_eq!(perm(&g, jace).loyalty, 5);
}

/// Blasphemous Edict: {B} instead of its mana cost with thirteen or more creatures on the
/// battlefield.
#[test]
fn blasphemous_edict_costs_one_black_with_thirteen_creatures() {
    let db = db();
    let d = prep(&[db.get("Blasphemous Edict").unwrap().clone()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].hand = vec![0];
    for _ in 0..12 {
        token(&mut g, 1, 1);
    }
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 5, "twelve creatures: the full cost");
    token(&mut g, 0, 1);
    let cost = g.cast_cost(0, Src::Hand(0), CastOpts::default()).unwrap();
    assert_eq!(cost.total(), 1, "thirteen: just {{B}}");
    assert_eq!(cost.pips[2], 1);
}

/// Face Yourself: the target player's plain creature tokens are copied too, and the copies
/// are sacrificed at the end step only "if you don't control a planeswalker".
#[test]
fn face_yourself_copies_tokens_and_keeps_them_with_a_planeswalker() {
    let db = db();
    let d = prep(&[
        db.get("Face Yourself").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
    ]);
    let cast = |walker: bool| {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 7, 'R');
        put(&mut g, 1, 2);
        token(&mut g, 1, 2);
        if walker {
            put(&mut g, 0, 3);
        }
        g.players[0].hand = vec![0];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let mine = |g: &Game| {
            g.perms
                .iter()
                .filter(|x| x.ctrl == 0 && x.is_creature())
                .count()
        };
        assert_eq!(mine(&g), 2, "a copy of the Ogre and of the token");
        g.sacrifice_end_step_tokens();
        mine(&g)
    };
    assert_eq!(cast(false), 0, "no planeswalker: sacrificed");
    assert_eq!(cast(true), 2, "with a planeswalker: they stay");
}

/// Taskmaster, Mercenary Mimic: each copy lasts until his controller's next turn (keywords
/// don't pile up), and a creature card in a graveyard can be copied.
#[test]
fn taskmaster_copies_anew_each_turn() {
    let db = db();
    let d = prep(&[
        db.get("Taskmaster, Mercenary Mimic").unwrap().clone(),
        card(
            "Drake",
            "{4}{U}",
            "Creature — Drake",
            "Flying",
            Some(("5", "5")),
        ),
        card(
            "Wurm",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample",
            Some(("7", "7")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let task = put(&mut g, 0, 0);
    let drake = put(&mut g, 1, 1);
    let k = ability(&d, 0, "becomes a copy");
    fire(&mut g, task, k);
    let x = perm(&g, task);
    assert_eq!((x.base_p, x.base_t), (5, 5));
    assert!(x.has(FLYING));
    // Next turn the Drake is gone and a Wurm is in a graveyard: a copy of the Wurm, and no
    // more flying.
    // (As a copy of the Drake he has the Drake's abilities, not his own trigger, CR 707.2:
    // the copy ends as his controller's next turn begins.)
    assert!(g.abilities_of(x).iter().all(|a| !a.text.contains("becomes a copy")));
    let i = g.idx(drake).unwrap();
    g.leave(i, Zone::Exile, false);
    g.players[1].graveyard = vec![2];
    g.end_copies(|e| e == CopyEnds::NextTurn(0));
    fire(&mut g, task, k);
    let x = perm(&g, task);
    assert_eq!(
        (x.base_p, x.base_t),
        (7, 7),
        "the creature card in a graveyard"
    );
    assert!(x.has(TRAMPLE) && !x.has(FLYING), "the earlier copy ended");
    // Nothing to copy: his printed self.
    g.players[1].graveyard.clear();
    g.end_copies(|e| e == CopyEnds::NextTurn(0));
    fire(&mut g, task, k);
    let x = perm(&g, task);
    assert_eq!((x.base_p, x.base_t), (3, 5));
    assert!(!x.has(TRAMPLE));
}

/// Teyo, Lightshield Expert / Teyo, Diamondblade Mage: "put a +1/+1 counter on it if it's a
/// creature. Put a loyalty counter on it if it's a planeswalker."
#[test]
fn teyo_gives_each_kind_of_permanent_its_own_counter() {
    let db = db();
    for name in ["Teyo, Lightshield Expert", "Teyo, Diamondblade Mage"] {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
            db.get("Ajani, Caller of the Pride").unwrap().clone(),
        ]);
        // A creature: a +1/+1 counter, no loyalty.
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ogre = put(&mut g, 0, 1);
        put(&mut g, 0, 0);
        assert_eq!(perm(&g, ogre).counters, 1, "{}", name);
        assert_eq!(
            perm(&g, ogre).loyalty,
            0,
            "{}: no loyalty on a creature",
            name
        );
        // A planeswalker: a loyalty counter, no +1/+1 counter.
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ajani = put(&mut g, 0, 2);
        put(&mut g, 0, 0);
        assert_eq!(
            perm(&g, ajani).counters,
            0,
            "{}: no +1/+1 counter on it",
            name
        );
    }
}

/// Moment of Glory cast with flashback: one counter on the target and one on each *other*
/// creature - not two on the target.
#[test]
fn moment_of_glory_from_the_graveyard_counters_each_creature_once() {
    let db = db();
    let d = prep(&[
        db.get("Moment of Glory").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'W');
    let a = put(&mut g, 0, 2);
    let b = put(&mut g, 0, 2);
    g.players[0].graveyard = vec![0];
    assert!(g.cast(0, Src::Graveyard(0), CastOpts::default()));
    assert_eq!(
        (perm(&g, a).counters, perm(&g, b).counters),
        (1, 1),
        "one counter each"
    );
}

/// Frozen in Ice: the enchanted creature "can't become untapped" - not by an untap effect
/// either.
#[test]
fn frozen_in_ice_stops_untap_effects() {
    let db = db();
    let d = prep(&[
        db.get("Frozen in Ice").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card(
            "Wake",
            "{G}",
            "Instant",
            "Untap target creature you control.",
            None,
        ),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let ogre = put(&mut g, 1, 1);
    lands(&mut g, 1, 2, 'G');
    let i = g.idx(ogre).unwrap();
    g.perms[i].tapped = true;
    g.players[1].hand = vec![2];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert!(!perm(&g, ogre).tapped, "without the Aura it untaps");
    let i = g.idx(ogre).unwrap();
    g.perms[i].tapped = true;
    let a = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[a].attached = Some(ogre);
    g.run_pending();
    g.players[1].hand = vec![2];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert!(perm(&g, ogre).tapped, "frozen: it stays tapped");
}

/// Raft Security Officer: {1} less when the ability targets a creature with power 3 or
/// less (here: when every opposing creature is that small).
#[test]
fn raft_security_officer_is_cheaper_against_small_creatures() {
    let db = db();
    let d = prep(&[
        db.get("Raft Security Officer").unwrap().clone(),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
        card("Giant", "{4}{R}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let officer = put(&mut g, 0, 0);
    put(&mut g, 1, 1);
    let i = g.idx(officer).unwrap();
    let k = ability(&d, 0, "tap target creature");
    assert_eq!(g.activation_cost(0, i, k).unwrap().total(), 1);
    put(&mut g, 1, 2);
    assert_eq!(g.activation_cost(0, i, k).unwrap().total(), 2);
}

/// Elrond, Moon-Reader: tapping a creature for mana is activating an ability of a creature.
#[test]
fn elrond_draws_when_a_creature_is_tapped_for_mana() {
    let db = db();
    let d = prep(&[
        db.get("Elrond, Moon-Reader").unwrap().clone(),
        card(
            "Mystic",
            "{G}",
            "Creature — Elf Druid",
            "{T}: Add {G}.",
            Some(("1", "1")),
        ),
        card("Bear", "{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 1, "Elrond draws a card");
}

/// Baron Helmut Zemo connives for a black spell cast "from your hand" only.
#[test]
fn baron_zemo_connives_only_for_spells_cast_from_hand() {
    let db = db();
    let d = prep(&[
        db.get("Baron Helmut Zemo").unwrap().clone(),
        card("Ghoul", "{B}", "Creature — Zombie", "", Some(("1", "1"))),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let zemo = put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'B');
    // From the graveyard (a permission to cast it from there): no connive.
    g.players[0].graveyard = vec![1];
    g.players[0].recast.push(1);
    let lib = g.players[0].library.len();
    assert!(g.cast(0, Src::Graveyard(0), CastOpts::default()));
    assert_eq!(g.players[0].library.len(), lib, "not from the hand");
    assert_eq!(perm(&g, zemo).counters, 0);
    // From the hand: he connives (draws, then discards).
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].library.len(), lib - 1, "connive draws a card");
}

/// Fiery Annihilation: also exiles an Equipment attached to the damaged creature.
#[test]
fn fiery_annihilation_exiles_an_equipment_on_its_target() {
    let db = db();
    let d = prep(&[
        db.get("Fiery Annihilation").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("4", "4"))),
        card(
            "Blade",
            "{1}",
            "Artifact — Equipment",
            "Equipped creature gets +1/+1.\nEquip {1}",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    let giant = put(&mut g, 1, 2);
    let blade = put(&mut g, 1, 3);
    let loose = put(&mut g, 1, 3);
    let i = g.idx(blade).unwrap();
    g.perms[i].attached = Some(giant);
    g.recalc();
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.sba();
    assert!(g.idx(giant).is_none(), "5 damage kills the 5/5");
    assert!(g.players[1].exile.contains(&2), "exiled instead of dying");
    assert!(g.idx(blade).is_none(), "the attached Equipment is exiled");
    assert!(g.players[1].exile.contains(&3));
    assert!(
        g.idx(loose).is_some(),
        "not an Equipment that isn't attached to it"
    );
}

/// Stone by Sunlight, second mode: the creature is also an artifact until end of turn.
#[test]
fn stone_by_sunlight_makes_the_creature_an_artifact_this_turn() {
    let db = db();
    let d = prep(&[
        db.get("Stone by Sunlight").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let bear = put(&mut g, 0, 1);
    let ab = &d.cards[0].abilities[0];
    let ctx = super::resolve::Ctx {
        ctrl: 0,
        src: None,
        snap: None,
        card: Some(&d.cards[0]),
        card_ref: Some((0, 0)),
        subject: None,
        text: ab.mode_text(1).0,
        until_eot: ab.until_eot,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    g.apply(&ctx, &ab.effects[1]);
    g.recalc();
    assert!(perm(&g, bear).has(INDESTRUCTIBLE));
    assert!(perm(&g, bear).is(T_ARTIFACT), "an artifact too");
    g.cleanup(0);
    assert!(!perm(&g, bear).is(T_ARTIFACT), "until end of turn");
}

/// Zimone, Paradox Sculptor doubles each kind of counter, on creatures and artifacts only.
#[test]
fn zimone_doubles_each_kind_of_counter_on_creatures_and_artifacts() {
    let db = db();
    let d = prep(&[
        db.get("Zimone, Paradox Sculptor").unwrap().clone(),
        card("Relic", "{2}", "Artifact", "", None),
        card("Shrine", "{1}{W}", "Enchantment", "", None),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let zimone = put(&mut g, 0, 0);
    let relic = put(&mut g, 0, 1);
    let shrine = put(&mut g, 0, 2);
    lands(&mut g, 0, 1, 'G');
    lands(&mut g, 0, 1, 'U');
    let i = g.idx(relic).unwrap();
    g.perms[i].other_counters = 3;
    let i = g.idx(shrine).unwrap();
    g.perms[i].other_counters = 5;
    let k = ability(&d, 0, "double the number of each kind of counter");
    assert!(g.activate(0, zimone, k));
    assert_eq!(
        perm(&g, relic).other_counters,
        6,
        "charge counters double too"
    );
    assert_eq!(perm(&g, shrine).other_counters, 5, "not an enchantment");
}

/// Troll Negotiations ("put two +1/+1 counters on target creature you control. Then it
/// fights ...") and Felling Blow ("then that creature deals damage equal to its power"):
/// the creature that got the counters is the one that fights or bites.
#[test]
fn the_creature_that_got_the_counters_fights() {
    let db = db();
    for name in ["Troll Negotiations", "Felling Blow"] {
        let d = prep(&[
            db.get(name).unwrap().clone(),
            Card::basic_land("Forest", 'G'),
            card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
            card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
            card(
                "Guard",
                "{2}{W}",
                "Creature — Soldier",
                "",
                Some(("1", "4")),
            ),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 4, 'G');
        put(&mut g, 0, 2);
        put(&mut g, 0, 3);
        let guard = put(&mut g, 1, 4);
        g.players[0].hand = vec![0];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let countered: Vec<&Perm> = g
            .perms
            .iter()
            .filter(|x| x.ctrl == 0 && x.counters > 0)
            .collect();
        assert_eq!(countered.len(), 1, "{}", name);
        let hit = g.idx(guard).map_or(countered[0].p, |i| g.perms[i].damage);
        assert_eq!(
            hit, countered[0].p,
            "{}: the damage is the countered creature's power",
            name
        );
    }
}

/// Bushwhack's fight: the bot picks a creature its own creature kills and survives, not the
/// most valuable one whatever the outcome.
#[test]
fn the_bot_fights_a_creature_it_beats() {
    let db = db();
    let d = prep(&[
        db.get("Bushwhack").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        card("Wurm", "{4}{G}{G}", "Creature — Wurm", "", Some(("6", "6"))),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let wurm = put(&mut g, 0, 2);
    let dragon = put(&mut g, 1, 3);
    let ogre = put(&mut g, 1, 4);
    let ab = &d.cards[0].abilities[0];
    let ctx = super::resolve::Ctx {
        ctrl: 0,
        src: None,
        snap: None,
        card: Some(&d.cards[0]),
        card_ref: Some((0, 0)),
        subject: None,
        text: ab.mode_text(1).0,
        until_eot: false,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let fight = ab
        .effects
        .iter()
        .find(|e| matches!(e, crate::abilities::Effect::Fight(_)))
        .unwrap();
    g.apply(&ctx, fight);
    g.sba();
    assert!(g.idx(wurm).is_some(), "the Wurm survives");
    assert!(g.idx(ogre).is_none(), "it fought the Ogre");
    assert!(g.idx(dragon).is_some());
}

/// Uncover the Moon-Letters: X is the mana actually spent on the spell - nothing for a spell
/// cast for free.
#[test]
fn uncover_the_moon_letters_counts_the_mana_spent() {
    let db = db();
    let d = prep(&[
        db.get("Uncover the Moon-Letters").unwrap().clone(),
        card("Rite", "{3}{U}", "Sorcery", "You gain 1 life.", None),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 4, 'U');
    g.players[0].hand = vec![1];
    let lib = g.players[0].library.len();
    let free = CastOpts {
        free: true,
        ..CastOpts::default()
    };
    assert!(g.cast(0, Src::Hand(0), free));
    assert_eq!(g.players[0].library.len(), lib, "no mana spent: no cards");
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].library.len(), lib - 4, "four mana spent");
}

/// Plan for All Outcomes: "your first noncreature spell each turn" - not a later one in the
/// turn the Plan itself was the first.
#[test]
fn plan_for_all_outcomes_counts_spells_cast_before_it() {
    let db = db();
    let d = prep(&[
        db.get("Plan for All Outcomes").unwrap().clone(),
        card("Rite", "{U}", "Sorcery", "You gain 1 life.", None),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'U');
    g.players[0].hand = vec![0, 1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        !g.perms.iter().any(|x| x.tok == Tok::Jace),
        "the Plan was this turn's first noncreature spell"
    );
    // Next turn: the first noncreature spell empowers Jace, the second doesn't.
    g.players[0].noncreature_spells_turn = 0;
    g.players[0].spells_this_turn = 0;
    for x in g.perms.iter_mut() {
        x.tapped = false;
        x.fired = 0;
    }
    g.players[0].hand = vec![1, 1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).expect("Jace");
    assert_eq!(jace.loyalty, 1, "empowered once");
}

/// Last Light of Durin's Day: at six quest counters it is sacrificed and a Dragon card from
/// the hand or the library is put onto the battlefield.
#[test]
fn last_light_of_durins_day_finds_a_dragon_in_hand_or_library() {
    let db = db();
    let d = prep(&[
        db.get("Last Light of Durin's Day").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        card(
            "Dragon",
            "{4}{R}{R}",
            "Creature — Dragon",
            "Flying",
            Some(("6", "6")),
        ),
    ]);
    for in_hand in [true, false] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![1, 1, 2, 1].into();
        g.players[0].hand = if in_hand { vec![2] } else { vec![] };
        let light = put(&mut g, 0, 0);
        lands(&mut g, 0, 5, 'R');
        assert!(g.idx(light).is_some(), "five counters: it stays");
        lands(&mut g, 0, 1, 'R');
        assert!(g.idx(light).is_none(), "six: sacrificed");
        assert!(
            g.perms.iter().any(|x| x.card == Some((0, 2))),
            "a Dragon is put onto the battlefield"
        );
        if in_hand {
            assert!(g.players[0].hand.is_empty(), "the one from the hand");
            assert_eq!(g.players[0].library.len(), 4);
        } else {
            assert_eq!(g.players[0].library.len(), 3, "from the library");
        }
    }
}

/// Blazing Crescendo: exiling the top card is not optional (only playing it is).
#[test]
fn blazing_crescendo_always_exiles_the_top_card() {
    let db = db();
    let c = compile(db.get("Blazing Crescendo").unwrap());
    let exile = c
        .abilities
        .iter()
        .find(|a| a.text.starts_with("exile the top card"))
        .unwrap();
    assert!(!exile.optional);
}

/// Spider-Woman, Secret Agent: "tap target creature an opponent controls. That creature
/// can't become untapped for as long as you control Spider-Woman."
#[test]
fn spider_woman_keeps_the_creature_tapped_while_she_is_controlled() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Spider-Woman, Secret Agent").unwrap().clone(),
    ]);
    let d1 = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Wall",
            "{1}{G}",
            "Creature — Wall",
            "Defender",
            Some(("0", "4")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let wall = put(&mut g, 1, 1);
    let spider = put(&mut g, 0, 1);
    assert!(perm(&g, wall).tapped, "tapped");
    assert!(!perm(&g, wall).lock_effect, "not locked for good");
    g.take_turn(1, false);
    assert!(perm(&g, wall).tapped, "it doesn't untap while she's there");
    let i = g.idx(spider).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.take_turn(1, false);
    assert!(!perm(&g, wall).tapped, "she left: it untaps");
}

/// Flourishing Grapple: the target loses all abilities until end of turn (and is then dealt
/// the damage). Gaze in Wonder (Velvetwing Butterflies) taps one or two target creatures.
#[test]
fn flourishing_grapple_blanks_and_gaze_in_wonder_taps_two() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Flourishing Grapple").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Velvetwing Butterflies").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
    ]);
    let d1 = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Imp",
            "{2}{R}",
            "Creature — Imp",
            "Flying",
            Some(("1", "5")),
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'G');
    lands(&mut g, 0, 2, 'W');
    put(&mut g, 0, 2);
    let imp = put(&mut g, 1, 1);
    let ogre = put(&mut g, 1, 2);
    assert!(perm(&g, imp).has(FLYING));
    g.players[0].hand = vec![1, 3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, imp).damage, 2, "the Bear's damage");
    assert!(!perm(&g, imp).has(FLYING), "no abilities until end of turn");
    assert!(!perm(&g, imp).lock_effect);
    assert!(g.cast(
        0,
        Src::Hand(0),
        CastOpts {
            back: true,
            ..Default::default()
        }
    ));
    assert!(perm(&g, imp).tapped && perm(&g, ogre).tapped, "both tapped");
}

/// Seasoned Cryomancer: "when you discard one or more nonland cards this way, tap up to
/// that many target creatures and put a stun counter on each of them."
#[test]
fn seasoned_cryomancer_taps_as_many_as_nonland_cards_discarded() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Seasoned Cryomancer").unwrap().clone(),
        card("Junk", "{9}", "Sorcery", "You gain 1 life.", None),
    ]);
    let d1 = prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let tapped = |g: &Game| g.perms.iter().filter(|x| x.ctrl == 1 && x.tapped).count();
    // Two lands discarded: nothing is tapped.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    for _ in 0..3 {
        put(&mut g, 1, 1);
    }
    put(&mut g, 0, 1);
    assert_eq!(g.players[0].graveyard.len(), 2);
    assert_eq!(tapped(&g), 0, "no nonland card discarded");
    // Two nonland cards: two creatures, a stun counter on each.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    g.players[0].library = vec![2; 30].into();
    for _ in 0..3 {
        put(&mut g, 1, 1);
    }
    put(&mut g, 0, 1);
    assert_eq!(tapped(&g), 2);
    assert_eq!(
        g.perms
            .iter()
            .filter(|x| x.ctrl == 1 && x.stun == 1)
            .count(),
        2
    );
}

/// Codie, Ravenous Codex: copies only prepared spells; its ability prepares each creature
/// you control that has a prepare spell. Hexhaven Dueling Arena prepares a target creature,
/// not itself. Infinite Coursework unprepares the creature it enchants.
#[test]
fn codie_and_hexhaven_prepare_creatures_with_prepare_spells() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Codie, Ravenous Codex").unwrap().clone(),
        db.get("Stingerquill Voxmancer").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Island", 'U'),
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Forest", 'G'),
        card(
            "Ping",
            "{R}",
            "Sorcery",
            "Ping deals 1 damage to each opponent.",
            None,
        ),
        db.get("Hexhaven Dueling Arena").unwrap().clone(),
    ]);
    let d1 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Infinite Coursework").unwrap().clone(),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    for c in ['W', 'U', 'B', 'G'] {
        lands(&mut g, 0, 1, c);
    }
    let codie = put(&mut g, 0, 1);
    let v1 = put(&mut g, 0, 2);
    let v2 = put(&mut g, 0, 2);
    g.players[0].hand = vec![7];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 29, "an ordinary spell isn't copied");
    let i = g.idx(v1).unwrap();
    g.perms[i].prepared = true;
    assert!(g.cast(0, Src::Prepared(v1), CastOpts::default()));
    assert_eq!(g.players[1].life, 27, "the prepared spell is copied");
    assert!(!perm(&g, v1).prepared);
    let k = ability_of(&g, codie, |a| a.text.contains("becomes prepared"));
    assert!(g.activate(0, codie, k));
    assert!(perm(&g, v1).prepared && perm(&g, v2).prepared);
    assert!(!perm(&g, codie).prepared, "Codie has no prepare spell");
    // Hexhaven Dueling Arena.
    for x in g.perms.iter_mut() {
        x.tapped = false;
        x.prepared = false;
    }
    let arena = put(&mut g, 0, 8);
    let k = ability_of(&g, arena, |a| {
        a.text
            .starts_with("{4}, {t}: target creature becomes prepared")
    });
    assert!(g.activate(0, arena, k));
    assert!(!perm(&g, arena).prepared, "not the land");
    assert_eq!(
        g.perms.iter().filter(|x| x.prepared).count(),
        1,
        "one Voxmancer"
    );
    // "Target creature that attacked this turn": the other one hasn't.
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    let k = ability_of(&g, arena, |a| a.text.contains("that attacked this turn"));
    g.activate(0, arena, k);
    assert_eq!(g.perms.iter().filter(|x| x.prepared).count(), 1);
    // Infinite Coursework: tapped and unprepared.
    let pv = g.perms.iter().find(|x| x.prepared).unwrap().id;
    g.active = 1;
    lands(&mut g, 1, 3, 'U');
    g.players[1].hand = vec![1];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    let aura = g.perms.iter().find(|x| x.card == Some((1, 1))).unwrap();
    let host = aura.attached.expect("attached");
    assert!(perm(&g, host).tapped);
    assert!(!perm(&g, host).prepared, "unprepared");
    let _ = pv;
}

/// An Offer You Can't Refuse: the countered spell's controller creates two Treasures.
/// Voracious Greatshark: cast with flash in answer to an artifact or creature spell, its
/// enters trigger counters it.
#[test]
fn an_offer_gives_treasures_and_greatshark_counters() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Wrath",
            "{2}{W}{W}",
            "Sorcery",
            "Destroy all creatures.",
            None,
        ),
        card(
            "Huge",
            "{4}{W}{W}",
            "Creature — Wurm",
            "Trample\nWhen this creature enters, draw two cards.",
            Some(("8", "8")),
        ),
    ]);
    let d1 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("An Offer You Can't Refuse").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("4", "4"))),
        db.get("Voracious Greatshark").unwrap().clone(),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 6, 'W');
    lands(&mut g, 1, 1, 'U');
    for _ in 0..3 {
        put(&mut g, 1, 2);
    }
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.perms.iter().filter(|x| x.is_creature()).count(),
        3,
        "the Wrath was countered"
    );
    assert_eq!(
        g.perms
            .iter()
            .filter(|x| x.ctrl == 0 && x.tok == Tok::Treasure)
            .count(),
        2,
        "its controller got two Treasures"
    );
    // Greatshark.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 6, 'W');
    lands(&mut g, 1, 5, 'U');
    g.players[0].hand = vec![2];
    g.players[1].hand = vec![3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(
        !g.perms.iter().any(|x| x.card == Some((0, 2))),
        "the creature spell was countered"
    );
    assert!(g.players[0].graveyard.contains(&2));
    assert!(g.perms.iter().any(|x| x.card == Some((1, 3))), "the Shark");
}

/// Command the Stage: back to hand only if an opponent was dealt noncombat damage last
/// turn (not for any life loss). Massacre Girl, Most Wanted: damage an opponent deals to
/// themselves counts.
#[test]
fn command_the_stage_needs_noncombat_damage_last_turn() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Command the Stage").unwrap().clone(),
        card(
            "Ping",
            "{R}",
            "Sorcery",
            "Ping deals 1 damage to each opponent.",
            None,
        ),
        db.get("Massacre Girl, Most Wanted").unwrap().clone(),
    ]);
    let d1 = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Quake",
            "{R}",
            "Sorcery",
            "Quake deals 1 damage to each player.",
            None,
        ),
    ]);
    // Life lost another way: it stays in the graveyard.
    let mut g = game(&[&d0, &d1]);
    g.players[0].graveyard = vec![1];
    g.active = 1;
    g.lose_life(1, 3);
    g.take_turn(0, false);
    assert!(g.players[0].graveyard.contains(&1), "no noncombat damage");
    // Noncombat damage: it comes back.
    let mut g = game(&[&d0, &d1]);
    g.players[0].graveyard = vec![1];
    g.active = 1;
    lands(&mut g, 0, 1, 'R');
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 29);
    g.take_turn(0, false);
    assert!(g.players[0].hand.contains(&1), "returned to hand");
    // Massacre Girl.
    let mut g = game(&[&d0, &d1]);
    g.active = 1;
    let girl = put(&mut g, 0, 3);
    lands(&mut g, 1, 1, 'R');
    g.players[1].hand = vec![1];
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 29);
    assert_eq!(perm(&g, girl).counters, 1, "her opponent was dealt damage");
}

/// Rick Jones, Destined Sidekick: mills four, then a Hero or enchantment card from among
/// them may go to hand. Angel of Vitality: each life gain is one more.
#[test]
fn rick_jones_takes_a_hero_and_angel_of_vitality_adds_one() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Rick Jones, Destined Sidekick").unwrap().clone(),
        db.get("Agent Maria Hill").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Angel of Vitality").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    let rick = put(&mut g, 0, 1);
    g.players[0].library = vec![3, 3, 3, 2, 3, 3].into();
    let k = ability_of(&g, rick, |a| a.text.contains("mill four"));
    assert!(g.activate(0, rick, k));
    assert_eq!(g.players[0].library.len(), 2);
    assert_eq!(g.players[0].hand, vec![2], "the Hero card");
    assert_eq!(g.players[0].graveyard.len(), 3);
    // No Hero or enchantment among them: nothing is taken.
    let i = g.idx(rick).unwrap();
    g.perms[i].tapped = false;
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    g.players[0].library = vec![3; 6].into();
    g.players[0].hand.clear();
    assert!(g.activate(0, rick, k));
    assert!(g.players[0].hand.is_empty());
    // Angel of Vitality.
    put(&mut g, 0, 4);
    put(&mut g, 0, 4);
    g.gain_life(0, 2);
    assert_eq!(g.players[0].life, 34, "2 plus 1 for each Angel");
}

/// New Horizons enchants a land, which then taps for two mana of any one colour. Maze's
/// End wins with ten Gates with different names.
#[test]
fn new_horizons_enchants_a_land_and_mazes_end_wins() {
    let db = db();
    let gates = [
        "Azorius Guildgate",
        "Boros Guildgate",
        "Dimir Guildgate",
        "Golgari Guildgate",
        "Gruul Guildgate",
        "Izzet Guildgate",
        "Orzhov Guildgate",
        "Rakdos Guildgate",
        "Selesnya Guildgate",
        "Simic Guildgate",
    ];
    let mut cards = vec![
        Card::basic_land("Forest", 'G'),
        db.get("New Horizons").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Maze's End").unwrap().clone(),
    ];
    for n in gates {
        cards.push(db.get(n).unwrap().clone());
    }
    let d = prep(&cards);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    let bear = put(&mut g, 0, 2);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let aura = g.perms.iter().find(|x| x.card == Some((0, 1))).unwrap();
    let host = aura.attached.expect("attached");
    assert!(perm(&g, host).is(T_LAND), "on a land");
    assert_eq!(perm(&g, bear).counters, 1);
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    assert!(
        g.can_pay(0, &Mana::parse("{2}{R}{R}")),
        "two Forests and two mana of any one colour"
    );
    assert!(!g.can_pay(0, &Mana::parse("{3}{R}{R}")));
    // Maze's End: nine Gates on the battlefield, the tenth fetched.
    for k in 0..9 {
        put(&mut g, 0, 4 + k);
    }
    let maze = put(&mut g, 0, 3);
    g.players[0].library = vec![0, 13, 0].into();
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    let k = ability_of(&g, maze, |a| {
        a.text.contains("search your library for a gate")
    });
    assert!(g.activate(0, maze, k));
    assert!(g.perms.iter().any(|x| x.card == Some((0, 13))));
    assert!(!g.players[1].alive, "ten Gates: the game is won");
}

/// Vision Quest searches the graveyard too.
#[test]
fn vision_quest_finds_a_card_in_the_graveyard() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Vision Quest").unwrap().clone(),
        card(
            "Golem",
            "{3}",
            "Artifact Creature — Golem",
            "",
            Some(("3", "3")),
        ),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'U');
    lands(&mut g, 0, 1, 'R');
    g.players[0].graveyard = vec![2];
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let golem = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 2)))
        .expect("the Golem from the graveyard");
    assert!(golem.counters >= 3);
    assert!(!g.players[0].graveyard.contains(&2));
}

/// The other loyalty abilities granted to planeswalkers (Way of the Pyromancer, Healer,
/// Warlord, Deathbringer, Cryomancer; Avatar of Burgeoning Echoes) work like Way of the
/// Wildspeaker's.
#[test]
fn granted_loyalty_abilities_of_the_other_ways() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Way of the Pyromancer").unwrap().clone(),
        db.get("Way of the Healer").unwrap().clone(),
        db.get("Way of the Warlord").unwrap().clone(),
        db.get("Way of the Deathbringer").unwrap().clone(),
        db.get("Way of the Cryomancer").unwrap().clone(),
        db.get("Avatar of Burgeoning Echoes").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Ping",
            "{R}",
            "Sorcery",
            "Ping deals 1 damage to each opponent.",
            None,
        ),
    ]);
    let jace = |g: &Game| g.perms.iter().find(|x| x.tok == Tok::Jace).unwrap().id;
    // Pyromancer: [+1]: Add {R}.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let way = put(&mut g, 0, 1);
    let j = jace(&g);
    assert_eq!(perm(&g, j).loyalty, 2);
    let k = ability_of(&g, way, |a| a.trig == Trig::Loyalty(1));
    assert!(g.activate(0, way, k));
    assert_eq!(perm(&g, j).loyalty, 3);
    assert!(g.can_pay(0, &Mana::parse("{1}")), "the mana is in the pool");
    // Healer: [-2]: a Cadet and surveil 1.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let way = put(&mut g, 0, 2);
    let j = jace(&g);
    let k = ability_of(&g, way, |a| a.trig == Trig::Loyalty(-2));
    assert!(g.activate(0, way, k));
    assert_eq!(perm(&g, j).loyalty, 3);
    let cadet = g.perms.iter().find(|x| x.is_creature()).expect("a Cadet");
    assert_eq!((cadet.p, cadet.t), (2, 2));
    // Warlord: [-4]: 2 damage to a creature or planeswalker and 2 to a player.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let way = put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 7);
    let j = jace(&g);
    let k = ability_of(&g, way, |a| a.trig == Trig::Loyalty(-4));
    assert!(g.activate(0, way, k));
    assert_eq!(perm(&g, j).loyalty, 1);
    assert!(g.idx(bear).is_none(), "the Bear took 2");
    assert_eq!(g.players[1].life, 28);
    // Deathbringer: [-2]: you may sacrifice a creature; if you do, a 4/4 Beast.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let way = put(&mut g, 0, 4);
    let j = jace(&g);
    let k = ability_of(&g, way, |a| a.trig == Trig::Loyalty(-2));
    assert!(g.activate(0, way, k));
    assert_eq!(perm(&g, j).loyalty, 3);
    assert!(
        !g.perms.iter().any(|x| x.is_creature()),
        "nothing to sacrifice: no Beast"
    );
    let i = g.idx(j).unwrap();
    g.perms[i].loyalty_turn = 0;
    let bear = token(&mut g, 0, 1);
    assert!(g.activate(0, way, k));
    assert!(g.idx(bear).is_none(), "the 1/1 token was sacrificed");
    let beast = g.perms.iter().find(|x| x.is_creature()).expect("a Beast");
    assert_eq!((beast.p, beast.t), (4, 4));
    // Cryomancer: [-3]: the next instant or sorcery this turn is copied.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let way = put(&mut g, 0, 5);
    lands(&mut g, 0, 1, 'R');
    let k = ability_of(&g, way, |a| a.trig == Trig::Loyalty(-3));
    assert!(g.activate(0, way, k));
    g.players[0].hand = vec![8, 8];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 28, "copied once");
    // Avatar of Burgeoning Echoes: [-10]: a +1/+1 counter for each land you control.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let avatar = put(&mut g, 0, 6);
    lands(&mut g, 0, 5, 'R');
    let j = jace(&g);
    assert_eq!(perm(&g, j).loyalty, 10, "empower Jace 2 for each land");
    let bear = put(&mut g, 0, 7);
    let k = ability_of(&g, avatar, |a| a.trig == Trig::Loyalty(-10));
    assert!(g.activate(0, avatar, k));
    assert!(g.idx(j).is_none(), "Jace is spent");
    let most = g
        .perms
        .iter()
        .filter(|x| x.is_creature())
        .map(|x| x.counters)
        .max()
        .unwrap();
    assert_eq!(most, 5);
    let _ = bear;
}

/// "Whenever you put a +1/+1 counter on a creature" (Ant-Man, Knight of Wundagore) is about
/// who puts it; Beast flies only when his controller put the counters. Wildwood Scourge
/// sees a creature entering with +1/+1 counters and ignores other kinds.
#[test]
fn counters_are_put_by_the_player_whose_effect_it_is() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Knight of Wundagore").unwrap().clone(),
        card(
            "Bolster",
            "{G}",
            "Sorcery",
            "Put a +1/+1 counter on target creature.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Beast, Erudite Aerialist").unwrap().clone(),
        db.get("Wildwood Scourge").unwrap().clone(),
        db.get("Graft Surgeon").unwrap().clone(),
        card(
            "Shielder",
            "{W}",
            "Sorcery",
            "Put a shield counter on target creature you control.",
            None,
        ),
        Card::basic_land("Plains", 'W'),
    ]);
    // P1 puts a counter on P0's Bear: P0's Knight doesn't grow, P1's does.
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let k0 = put(&mut g, 0, 1);
    let k1 = put(&mut g, 1, 1);
    let bear = put(&mut g, 0, 3);
    let i = g.idx(bear).unwrap();
    g.ext.effect_ctrl = Some(1);
    g.add_counters(i, 1);
    g.ext.effect_ctrl = None;
    g.run_pending();
    assert_eq!(perm(&g, bear).counters, 1);
    assert_eq!(
        perm(&g, k0).counters,
        0,
        "its controller didn't put the counter"
    );
    assert_eq!(perm(&g, k1).counters, 1, "the player who put it");
    // Beast: only counters his controller put.
    let beast = put(&mut g, 0, 4);
    let i = g.idx(beast).unwrap();
    g.ext.effect_ctrl = Some(1);
    g.add_counters(i, 1);
    g.ext.effect_ctrl = None;
    g.recalc();
    assert!(!perm(&g, beast).has(FLYING));
    let i = g.idx(beast).unwrap();
    g.add_counters(i, 1);
    g.recalc();
    assert!(perm(&g, beast).has(FLYING));
    // Wildwood Scourge: a Graft Surgeon entering with its counter; not a shield counter.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.entering_x = Some(2);
    let scourge = put(&mut g, 0, 5);
    assert_eq!(perm(&g, scourge).counters, 2);
    let surgeon = put(&mut g, 0, 6);
    assert_eq!(perm(&g, surgeon).counters, 1);
    assert_eq!(perm(&g, scourge).counters, 3, "it entered with a counter");
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![7];
    let bear = put(&mut g, 0, 3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.perms.iter().map(|x| x.shield as i32).sum::<i32>(),
        1,
        "a shield counter"
    );
    assert_eq!(perm(&g, scourge).counters, 3, "not a +1/+1 counter");
    // Graft Surgeon dies: all its counters move.
    let i = g.idx(surgeon).unwrap();
    g.perms[i].shield = 1;
    g.perms[i].stun = 0;
    let before: i32 = g.perms.iter().map(|x| x.shield as i32).sum();
    let i = g.idx(surgeon).unwrap();
    g.perms[i].shield = 0;
    g.perms[i].other_counters = 2;
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    let got = g
        .perms
        .iter()
        .find(|x| x.is_creature() && x.other_counters == 2)
        .expect("the other counters moved too");
    assert!(got.counters >= 1);
    let _ = (bear, before);
    // Skyknight Squire is a Knight while it has three or more +1/+1 counters.
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Skyknight Squire").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    let squire = put(&mut g, 0, 1);
    assert!(!perm(&g, squire).subtypes.iter().any(|s| s == "knight"));
    let i = g.idx(squire).unwrap();
    g.add_counters(i, 3);
    g.recalc();
    assert!(perm(&g, squire).subtypes.iter().any(|s| s == "knight"));
    assert!(perm(&g, squire).has(FLYING));
    let i = g.idx(squire).unwrap();
    g.perms[i].counters = 1;
    g.recalc();
    assert!(!perm(&g, squire).subtypes.iter().any(|s| s == "knight"));
}

/// Doubling Season doubles loyalty a planeswalker enters with and other kinds of counters.
#[test]
fn doubling_season_doubles_every_kind_of_counter() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Doubling Season").unwrap().clone(),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
        card(
            "Shielder",
            "{W}",
            "Sorcery",
            "Put a shield counter on target creature you control.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Way of the Healer").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    let ajani = put(&mut g, 0, 2);
    assert_eq!(
        perm(&g, ajani).loyalty,
        2 * d.cards[2].loyalty,
        "twice its printed loyalty"
    );
    let bear = put(&mut g, 0, 4);
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![3];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, bear).shield, 2);
    put(&mut g, 0, 5);
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).unwrap();
    assert_eq!(jace.loyalty, 10, "empower Jace 5, doubled");
}

/// Danitha draws for an Equipment that is also a creature spell. The Queen of Dale recruits
/// for each opponent's first noncreature spell. Tinybones, Pocket Nuisance deals 1 damage
/// once for a player who discards two cards at once.
#[test]
fn cast_and_discard_triggers_count_the_right_events() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        db.get("Danitha, Sword of Hope").unwrap().clone(),
        card(
            "Living Blade",
            "{1}",
            "Artifact Creature — Equipment Construct",
            "Equip {2}",
            Some(("1", "1")),
        ),
        db.get("The Queen of Dale").unwrap().clone(),
        card("Hymn", "{W}", "Sorcery", "You gain 1 life.", None),
        db.get("Tinybones, Pocket Nuisance").unwrap().clone(),
        card(
            "Mind Rot",
            "{W}",
            "Sorcery",
            "Target opponent discards two cards.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 1, "Danitha drew a card");
    // The Queen of Dale: two opponents each cast their first noncreature spell.
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    let mut g = Game::new(&[&d, &d, &d], &rules, Rng::new(7));
    g.round = 3;
    g.active = 1;
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![4; 30].into();
    }
    put(&mut g, 0, 3);
    for p in 1..3 {
        lands(&mut g, p, 2, 'W');
        g.players[p].hand = vec![4, 4];
        assert!(g.cast(p, Src::Hand(0), CastOpts::default()));
        assert!(g.cast(p, Src::Hand(0), CastOpts::default()));
    }
    assert_eq!(
        g.players[0].graveyard.len(),
        2,
        "recruited once for each opponent's first noncreature spell"
    );
    // Tinybones: two cards discarded at once are one event.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 5);
    assert_eq!(g.players[1].life, 30, "nothing to discard on entering");
    lands(&mut g, 0, 1, 'W');
    g.players[0].hand = vec![6];
    g.players[1].hand = vec![0, 0, 0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].hand.len(), 1);
    assert_eq!(g.players[1].life, 29, "one trigger for the two cards");
}

/// A flashback spell that is countered is exiled. Solve for Disappointment takes a nonland
/// permanent card only. Speed's creature can still be blocked by creatures with haste.
#[test]
fn countered_flashback_is_exiled_and_solve_takes_a_permanent() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Wrath",
            "{2}{B}{B}",
            "Sorcery",
            "Destroy all creatures.\nFlashback {2}{B}{B}",
            None,
        ),
        db.get("Solve for Disappointment").unwrap().clone(),
        db.get("Speed, Young Avenger").unwrap().clone(),
        card(
            "Dash",
            "{B}",
            "Sorcery",
            "Target creature with haste can't be blocked this turn except by creatures with haste.",
            None,
        ),
        Card::basic_land("Mountain", 'R'),
    ]);
    let d1 = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Cancel",
            "{1}{U}{U}",
            "Instant",
            "Counter target spell.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("4", "4"))),
        card(
            "Edict",
            "{9}",
            "Sorcery",
            "Each player sacrifices thirteen creatures.",
            None,
        ),
        card(
            "Raider",
            "{1}{R}",
            "Creature — Goblin",
            "Haste",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    lands(&mut g, 1, 3, 'U');
    for _ in 0..3 {
        put(&mut g, 1, 2);
    }
    g.players[0].graveyard = vec![1];
    g.players[1].hand = vec![1];
    assert!(g.cast(0, Src::Graveyard(0), CastOpts::default()));
    assert_eq!(g.perms.iter().filter(|x| x.is_creature()).count(), 3);
    assert!(
        g.players[0].exile.contains(&1),
        "exiled, not back in the graveyard"
    );
    assert!(g.players[0].graveyard.is_empty());
    // Solve for Disappointment: the sorcery in hand is worth more but isn't a permanent.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    g.players[0].hand = vec![2];
    g.players[1].hand = vec![3, 0, 2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(
        g.players[1].hand,
        vec![3, 0],
        "the creature card was discarded"
    );
    // Speed: only creatures with haste may block.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let speed = put(&mut g, 0, 3);
    lands(&mut g, 0, 1, 'B');
    lands(&mut g, 0, 1, 'R');
    let bear = put(&mut g, 1, 2);
    let raider = put(&mut g, 1, 4);
    g.players[0].hand = vec![4];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let (s, b, r) = (
        g.idx(speed).unwrap(),
        g.idx(bear).unwrap(),
        g.idx(raider).unwrap(),
    );
    assert!(!g.perms[s].has(UNBLOCKABLE));
    assert!(!g.can_block(b, s), "no haste: can't block");
    assert!(g.can_block(r, s), "a creature with haste can");
}

/// Gardenize adds nothing without charge counters; Koth adds {R} only for a Mountain;
/// Angelic Destiny returns only when its creature dies; Dryad Militant exiles instants and
/// sorceries bound for a graveyard.
#[test]
fn gardenize_koth_angelic_destiny_and_dryad_militant() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Gardenize").unwrap().clone(),
        db.get("Koth, the Geomancer").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        db.get("Angelic Destiny").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Dryad Militant").unwrap().clone(),
        card("Hymn", "{G}", "Sorcery", "You gain 1 life.", None),
    ]);
    // Gardenize: no counters, no mana.
    let mut g = game(&[&d, &d]);
    let garden = put(&mut g, 0, 1);
    let k = ability_of(&g, garden, |a| a.text.contains("first main phase"));
    let ab = &g.abilities_of(perm(&g, garden))[k];
    let ctx = resolve::Ctx {
        ctrl: 0,
        src: Some(garden),
        snap: None,
        card: None,
        card_ref: Some((0, 1)),
        subject: None,
        text: &ab.text,
        until_eot: false,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    g.apply(&ctx, &ab.effects[0]);
    assert_eq!(g.players[0].pool, 0, "no charge counters: no mana");
    let i = g.idx(garden).unwrap();
    g.perms[i].other_counters = 2;
    g.apply(&ctx, &ab.effects[0]);
    assert_eq!(g.players[0].pool, 2);
    // Koth: a Forest gives no mana, a Mountain does.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 2);
    put(&mut g, 0, 0);
    assert_eq!(g.players[1].life, 29);
    assert_eq!(g.players[0].pool, 0, "not a Mountain");
    put(&mut g, 0, 3);
    assert_eq!(g.players[1].life, 28);
    assert_eq!(g.players[0].pool, 1, "a Mountain");
    // Angelic Destiny: destroyed alone, it stays in the graveyard.
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 5);
    let a = g.enter_card(0, 4, 0, false).unwrap();
    g.perms[a].attached = Some(bear);
    g.run_pending();
    let a = g.perms.iter().position(|x| x.card == Some((0, 4))).unwrap();
    g.leave(a, Zone::Graveyard, false);
    g.run_pending();
    assert!(g.players[0].graveyard.contains(&4));
    assert!(g.players[0].hand.is_empty());
    // ... and it returns when the creature dies.
    g.players[0].graveyard.clear();
    let a = g.enter_card(0, 4, 0, false).unwrap();
    g.perms[a].attached = Some(bear);
    g.run_pending();
    let b = g.idx(bear).unwrap();
    g.leave(b, Zone::Graveyard, false);
    g.sba();
    g.run_pending();
    assert_eq!(g.players[0].hand, vec![4], "back in its owner's hand");
    // Dryad Militant: a resolved sorcery, a discarded and a milled one are exiled.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 1, 6);
    lands(&mut g, 0, 1, 'G');
    g.players[0].hand = vec![7, 7, 5];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].exile, vec![7]);
    let c = g.players[0].hand.remove(0);
    g.put_discarded(0, c);
    assert_eq!(g.players[0].exile, vec![7, 7]);
    g.players[0].library = vec![5, 7].into();
    g.mill(0, 2);
    assert_eq!(g.players[0].exile, vec![7, 7, 7]);
    assert_eq!(g.players[0].graveyard, vec![5], "the creature card stays");
}

/// Null Summoner's exiled card can be cast with threshold; Vindictive Triumph returns a
/// cheap permanent under its caster's control until the end step; Mabel removes up to
/// three counters from a creature or planeswalker with counters.
#[test]
fn null_summoner_vindictive_triumph_and_mabel() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Null Summoner").unwrap().clone(),
        db.get("Vindictive Triumph").unwrap().clone(),
        db.get("Mabel, Bitter Recluse").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Island", 'U'),
    ]);
    let d1 = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
        db.get("Ajani, Caller of the Pride").unwrap().clone(),
    ]);
    // Null Summoner.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    lands(&mut g, 0, 2, 'U');
    g.players[0].hand = vec![1];
    g.players[1].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].exile, vec![1], "the Bear card is exiled");
    assert_eq!(g.players[0].playable.len(), 1);
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    assert!(
        !g.can_cast(0, Src::Exile(0), CastOpts::default()),
        "no threshold"
    );
    g.players[0].graveyard = vec![0; 7];
    assert!(g.cast(0, Src::Exile(0), CastOpts::default()));
    assert!(
        g.perms
            .iter()
            .any(|x| x.card == Some((1, 1)) && x.ctrl == 0),
        "cast with mana of any type"
    );
    // Vindictive Triumph.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    lands(&mut g, 0, 1, 'W');
    let bear = put(&mut g, 1, 1);
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_none());
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((1, 1)))
        .expect("returned");
    assert!(back.ctrl == 0 && back.tapped);
    g.sacrifice_end_step_tokens();
    assert!(!g.perms.iter().any(|x| x.card == Some((1, 1))));
    assert_eq!(g.players[1].exile, vec![1], "exiled at the end step");
    // ... a bigger one stays exiled.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    lands(&mut g, 0, 1, 'W');
    put(&mut g, 1, 2);
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(!g.perms.iter().any(|x| x.card == Some((1, 2))));
    // Mabel: the planeswalker loses three loyalty; the Giant without counters is left.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let giant = put(&mut g, 1, 2);
    let ajani = put(&mut g, 1, 3);
    let i = g.idx(ajani).unwrap();
    g.perms[i].loyalty = 5;
    put(&mut g, 0, 3);
    assert_eq!(perm(&g, ajani).loyalty, 2);
    assert_eq!(perm(&g, giant).counters, 0);
    // ... or the stun counters on one of her controller's own creatures.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let mine = put(&mut g, 0, 1);
    let i = g.idx(mine).unwrap();
    g.perms[i].stun = 2;
    put(&mut g, 0, 3);
    assert_eq!(perm(&g, mine).stun, 0);
}

/// Fblthp finds basics with different names; Elven Passage untaps the land with an Elf to
/// behold; Command Beacon puts the commander into the hand; Extrapolate the Impossible
/// finds nothing; Recursive Recruitment's flashback counters; Wizard's Staff doubles a
/// trigger; Wilderland Scrounger needs power 4 as it attacks.
#[test]
fn fblthp_elven_passage_command_beacon_and_more() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Fblthp, Knows the Way").unwrap().clone(),
        Card::basic_land("Island", 'U'),
        db.get("Elven Passage").unwrap().clone(),
        db.get("Beast-Kin Ranger").unwrap().clone(),
        db.get("Command Beacon").unwrap().clone(),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample",
            Some(("8", "8")),
        ),
        db.get("Extrapolate the Impossible").unwrap().clone(),
        db.get("Recursive Recruitment").unwrap().clone(),
        db.get("Wizard's Staff").unwrap().clone(),
        card(
            "Herald",
            "{1}{G}",
            "Creature — Elf",
            "When this creature enters, you gain 2 life.",
            Some(("1", "1")),
        ),
        Card::basic_land("Swamp", 'B'),
    ]);
    // Fblthp: X = 3, but only two names among the basics.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![0, 0, 2, 0, 6].into();
    g.entering_x = Some(3);
    g.cur_x = Some(3);
    put(&mut g, 0, 1);
    g.cur_x = None;
    let mut hand = g.players[0].hand.clone();
    hand.sort_unstable();
    assert_eq!(hand, vec![0, 2], "one Forest and one Island");
    // Elven Passage: the land stays tapped without an Elf, untaps with one.
    for elf in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![0, 0].into();
        let passage = put(&mut g, 0, 3);
        if elf {
            g.players[0].hand = vec![4];
        }
        let k = ability_of(&g, passage, |a| a.text.contains("search your library"));
        assert!(g.activate(0, passage, k));
        let land = g.perms.iter().find(|x| x.is(T_LAND)).expect("the basic");
        assert_eq!(land.tapped, !elf);
    }
    // Command Beacon.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].command = vec![(6, 1)];
    g.players[0].casts[1] = 2;
    let beacon = put(&mut g, 0, 5);
    lands(&mut g, 0, 6, 'G');
    let k = ability_of(&g, beacon, |a| a.text.contains("put your commander"));
    assert!(g.activate(0, beacon, k));
    assert!(g.idx(beacon).is_none());
    assert!(g.players[0].command.is_empty());
    assert_eq!(g.players[0].hand, vec![6]);
    assert!(
        g.cast(0, Src::Hand(0), CastOpts::default()),
        "no commander tax"
    );
    let huge = g.perms.iter().find(|x| x.card == Some((0, 6))).unwrap();
    assert_eq!(huge.commander, 1, "still the commander");
    // Extrapolate the Impossible: no card from nowhere.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    g.players[0].hand = vec![7];
    let lib = g.players[0].library.len();
    g.cast(0, Src::Hand(0), CastOpts::default());
    assert_eq!(g.players[0].library.len(), lib);
    assert!(!g.players[0].hand.contains(&0));
    // Recursive Recruitment from the graveyard, six other cards there: two counters each.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    lands(&mut g, 0, 4, 'U');
    g.players[0].graveyard = vec![0, 0, 0, 0, 0, 0, 8];
    assert!(g.cast(0, Src::Graveyard(6), CastOpts::default()));
    let cadets: Vec<&Perm> = g.perms.iter().filter(|x| x.is_creature()).collect();
    assert_eq!(cadets.len(), 2);
    assert!(cadets.iter().all(|x| x.counters == 2 && x.p == 4));
    // Wizard's Staff: the equipped creature's attack trigger happens twice.
    let d2 = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Wizard's Staff").unwrap().clone(),
        card(
            "Raider",
            "{1}{G}",
            "Creature — Elf",
            "Whenever this creature attacks, you gain 2 life.",
            Some(("2", "2")),
        ),
        db.get("Wilderland Scrounger").unwrap().clone(),
    ]);
    let mut g = game(&[&d2, &d2]);
    g.active = 0;
    let raider = put(&mut g, 0, 2);
    let staff = put(&mut g, 0, 1);
    let i = g.idx(staff).unwrap();
    g.perms[i].attached = Some(raider);
    g.recalc();
    g.combat(0);
    assert_eq!(g.players[0].life, 34, "triggered twice");
    // Wilderland Scrounger (3/3) alone: no creature with power 4, no counters.
    let mut g = game(&[&d2, &d2]);
    g.active = 0;
    let wolf = put(&mut g, 0, 3);
    g.combat(0);
    assert_eq!(perm(&g, wolf).counters, 0);
}

/// The Jace token's -1 surveils (the card may go to the graveyard). Perforating Artist: at
/// 30 life the bot takes 3 rather than give up a creature. Rescue Girl doesn't bounce her
/// controller's best permanent.
#[test]
fn jace_token_surveils_and_small_bot_choices() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Way of the Healer").unwrap().clone(),
        db.get("Perforating Artist").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
        db.get("Rescue Girl, First Responder").unwrap().clone(),
        card("Junk", "{9}", "Sorcery", "You gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).unwrap().id;
    let k = ability_of(&g, jace, |a| a.trig == Trig::Loyalty(-1));
    assert!(g.abilities_of(perm(&g, jace))[k].text.contains("surveil"));
    // Perforating Artist.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let artist = put(&mut g, 0, 2);
    let giant = put(&mut g, 1, 3);
    g.players[1].hand = vec![3];
    g.players[0].attacked_this_turn = true;
    let k = ability_of(&g, artist, |a| a.text.contains("loses 3 life unless"));
    let ab = &g.abilities_of(perm(&g, artist))[k];
    let ctx = resolve::Ctx {
        ctrl: 0,
        src: Some(artist),
        snap: None,
        card: None,
        card_ref: Some((0, 2)),
        subject: None,
        text: &ab.text,
        until_eot: false,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    for e in &ab.effects {
        g.apply(&ctx, e);
    }
    assert_eq!(g.players[1].life, 27, "took the 3");
    assert!(g.idx(giant).is_some());
    assert_eq!(g.players[1].hand.len(), 1);
    // ... at low life it gives something up instead.
    g.players[1].life = 8;
    for e in &ab.effects {
        g.apply(&ctx, e);
    }
    assert_eq!(g.players[1].life, 8);
    // Rescue Girl: the Giant stays.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let girl = put(&mut g, 0, 4);
    let giant = put(&mut g, 0, 3);
    let k = ability_of(&g, girl, |a| a.text.contains("return another target"));
    g.activate(0, girl, k);
    assert!(
        g.idx(giant).is_some(),
        "not her controller's best permanent"
    );
}

/// Kellan keeps the trigger he gained as a Detective after becoming a Rogue; Soulstone
/// Sanctuary gets every creature type; Banner of Kinship keeps the type chosen as it
/// entered; Carnivorous Cultivator's Enroot is a sorcery.
#[test]
fn kellan_soulstone_sanctuary_and_banner_of_kinship() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        db.get("Kellan, Planar Trailblazer").unwrap().clone(),
        db.get("Soulstone Sanctuary").unwrap().clone(),
        db.get("Banner of Kinship").unwrap().clone(),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
        card("Goblin", "{R}", "Creature — Goblin", "", Some(("1", "1"))),
        db.get("Carnivorous Cultivator").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'R');
    let kellan = put(&mut g, 0, 1);
    let k1 = ability_of(&g, kellan, |a| a.text.contains("if ~ is a scout"));
    let k2 = ability_of(&g, kellan, |a| a.text.contains("if ~ is a detective"));
    g.activate(0, kellan, k2);
    assert!(
        !perm(&g, kellan).subtypes.iter().any(|s| s == "rogue"),
        "not a Detective yet"
    );
    for x in g.perms.iter_mut() {
        x.tapped = false;
    }
    assert!(g.activate(0, kellan, k1));
    assert!(perm(&g, kellan).subtypes.iter().any(|s| s == "detective"));
    assert!(g.activate(0, kellan, k2));
    let x = perm(&g, kellan);
    assert!(x.subtypes.iter().any(|s| s == "rogue"));
    assert!(!x.subtypes.iter().any(|s| s == "detective"));
    assert_eq!((x.p, x.t), (3, 2));
    assert!(x.has(DOUBLE_STRIKE));
    let i = g.idx(kellan).unwrap();
    let trig = g
        .abilities_of(&g.perms[i])
        .iter()
        .find(|a| a.trig == Trig::CombatDamage)
        .expect("the gained trigger");
    assert!(
        g.cond_holds(&trig.cond, 0, Some(i)),
        "the Rogue keeps what the Detective gained"
    );
    // Soulstone Sanctuary.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'R');
    let land = put(&mut g, 0, 2);
    let k = ability_of(&g, land, |a| a.text.contains("becomes a 3/3"));
    assert!(g.activate(0, land, k));
    let x = perm(&g, land);
    assert!(x.is_creature() && x.subtypes.iter().any(|s| s == "elf"));
    // Banner of Kinship: two Elves when it enters; three Goblins later don't change it.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let elf = put(&mut g, 0, 4);
    put(&mut g, 0, 4);
    let banner = put(&mut g, 0, 3);
    assert_eq!(perm(&g, banner).other_counters, 2);
    assert_eq!(perm(&g, elf).p, 3);
    let goblin = put(&mut g, 0, 5);
    put(&mut g, 0, 5);
    put(&mut g, 0, 5);
    g.recalc();
    assert_eq!(perm(&g, elf).p, 3, "Elves are still the chosen type");
    assert_eq!(perm(&g, goblin).p, 1);
    // Enroot.
    let back = d.cards[6].back.as_ref().expect("a back face");
    assert!(back.types & T_SORCERY != 0 && back.types & T_INSTANT == 0);
}

/// Progenitus: no blocker, no target, no damage. Joraga Invocation: creatures must be
/// blocked if able.
#[test]
fn progenitus_and_joraga_invocation() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Progenitus").unwrap().clone(),
        db.get("Joraga Invocation").unwrap().clone(),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
        card(
            "Charm",
            "{G}",
            "Instant",
            "Target creature you control gets +2/+2 until end of turn.",
            None,
        ),
    ]);
    let d1 = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Golem",
            "{3}",
            "Artifact Creature — Golem",
            "",
            Some(("3", "3")),
        ),
        card(
            "Zap",
            "{2}",
            "Artifact",
            "{T}: This artifact deals 5 damage to target creature.",
            None,
        ),
        card(
            "Wall",
            "{1}{B}",
            "Creature — Wall",
            "Defender",
            Some(("0", "9")),
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let prog = put(&mut g, 0, 1);
    let golem = put(&mut g, 1, 1);
    let (p, b) = (g.idx(prog).unwrap(), g.idx(golem).unwrap());
    assert!(!g.can_block(b, p), "a colourless creature can't block it");
    // An opponent's colourless source can't target it.
    let zap = put(&mut g, 1, 2);
    let k = ability_of(&g, zap, |a| a.text.contains("deals 5 damage"));
    g.active = 1;
    g.activate(1, zap, k);
    assert_eq!(perm(&g, prog).damage, 0);
    // Nor can its controller's spell.
    g.active = 0;
    lands(&mut g, 0, 1, 'G');
    g.players[0].hand = vec![4];
    g.cast(0, Src::Hand(0), CastOpts::default());
    assert_eq!(perm(&g, prog).p, 10);
    // Joraga Invocation: the Wall would never block a 4/4 Elf by itself.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 6, 'G');
    let elf = put(&mut g, 0, 3);
    let wall = put(&mut g, 1, 3);
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(perm(&g, elf).p, 4);
    let i = g.idx(wall).unwrap();
    g.perms[i].base_t = 1;
    g.recalc();
    g.combat(0);
    assert!(
        g.idx(wall).is_none(),
        "the 0/1 Wall had to block the 4/4 and died"
    );
    assert_eq!(g.players[1].life, 30);
}

/// Samut gives instants and sorceries split second: no protection spell in answer. Yuriko:
/// no spells or abilities during combat. Carnelian Orb of Dragonkind: the Dragon cast with
/// its mana has haste. Thorin attaches the free Equipment and his creature deals damage;
/// Winter Soldier's Equipment goes on him.
#[test]
fn samut_yuriko_carnelian_orb_thorin_and_winter_soldier() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Samut, Tyrant of Naktamun").unwrap().clone(),
        card(
            "Murder",
            "{1}{B}{B}",
            "Sorcery",
            "Destroy target creature.",
            None,
        ),
        db.get("Yuriko, Blade of the Mighty").unwrap().clone(),
        db.get("Carnelian Orb of Dragonkind").unwrap().clone(),
        db.get("Ancestor Dragon").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        db.get("Thorin, Mountain-king").unwrap().clone(),
        db.get("Basilisk Collar").unwrap().clone(),
        db.get("Winter Soldier, Icy Assassin").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let d1 = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Huge",
            "{4}{G}{G}",
            "Creature — Wurm",
            "Trample",
            Some(("8", "8")),
        ),
        card(
            "Shelter",
            "{G}",
            "Instant",
            "Target creature you control gains hexproof and indestructible until end of turn.",
            None,
        ),
        card(
            "Pinger",
            "{1}{G}",
            "Creature — Elf",
            "{T}: You gain 1 life.",
            Some(("1", "1")),
        ),
    ]);
    // Without Samut the Wurm is protected; with her it isn't.
    for samut in [false, true] {
        let mut g = game(&[&d0, &d1]);
        g.active = 0;
        lands(&mut g, 0, 3, 'B');
        lands(&mut g, 1, 1, 'G');
        if samut {
            put(&mut g, 0, 1);
        }
        let wurm = put(&mut g, 1, 1);
        g.players[0].hand = vec![2];
        g.players[1].hand = vec![2];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        assert_eq!(g.idx(wurm).is_none(), samut, "split second: no answer");
    }
    // Yuriko: during combat nothing can be cast or activated.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    put(&mut g, 0, 3);
    lands(&mut g, 1, 1, 'G');
    let pinger = put(&mut g, 1, 3);
    g.players[1].hand = vec![2];
    let k = ability_of(&g, pinger, |a| a.text.contains("you gain 1 life"));
    assert!(g.can_cast(1, Src::Hand(0), CastOpts::default()));
    assert!(g.activation_plan(1, g.idx(pinger).unwrap(), k).is_some());
    g.in_combat = true;
    assert!(!g.can_cast(1, Src::Hand(0), CastOpts::default()));
    assert!(g.activation_plan(1, g.idx(pinger).unwrap(), k).is_none());
    assert!(
        g.can_pay(1, &Mana::parse("{G}")),
        "mana abilities still work"
    );
    g.in_combat = false;
    // Carnelian Orb of Dragonkind.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 5, 'W');
    let orb = put(&mut g, 0, 4);
    g.players[0].hand = vec![5];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(perm(&g, orb).tapped, "the Orb's mana was needed");
    assert!(!perm(&g, orb).has(HASTE));
    let dragon = g.perms.iter().find(|x| x.card == Some((0, 5))).unwrap();
    assert!(dragon.has(HASTE), "the Dragon has haste");
    // Thorin: the Collar goes on his controller's creature, which deals damage.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let collar = put(&mut g, 0, 8);
    let elf = put(&mut g, 1, 3);
    let thorin = put(&mut g, 0, 7);
    assert!(perm(&g, collar).attached.is_some(), "attached");
    assert!(g.idx(elf).is_none(), "that creature dealt damage");
    let _ = thorin;
    // ... with no Equipment nothing is dealt.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let elf = put(&mut g, 1, 3);
    put(&mut g, 0, 7);
    assert!(g.idx(elf).is_some());
    // Winter Soldier returns and takes the free Equipment himself, not the Bear.
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 3, 'W');
    lands(&mut g, 0, 2, 'B');
    put(&mut g, 0, 10);
    let collar = put(&mut g, 0, 8);
    g.players[0].graveyard = vec![9];
    let k = d0.cards[9]
        .abilities
        .iter()
        .position(|a| a.text.contains("return ~ from your graveyard"))
        .unwrap();
    assert!(g.activate_from_graveyard(0, 0, k));
    let soldier = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 9)))
        .expect("returned")
        .id;
    assert_eq!(perm(&g, collar).attached, Some(soldier));
    assert_eq!(perm(&g, soldier).p, 4, "+2/+0 for the Equipment");
}

// Other decks' audit (3 Dec 2026): `research/audit/other_decks_audit.md`.

#[test]
fn audit_garruk_draws_for_its_own_beast() {
    // R9: "Whenever a creature you control with power 4 or greater enters, draw a card."
    let db = db();
    let d = prep_db(&db, &["Forest", "Garruk, Curse Breaker"]);
    let mut g = game(&[&d, &d]);
    let gk = put(&mut g, 0, 1);
    let before = g.players[0].hand.len();
    let i = g.make_token(0, 4, 4, 0, vec![]).unwrap();
    g.after_enter(i);
    g.run_pending();
    assert_eq!(
        g.players[0].hand.len(),
        before + 1,
        "a 4/4 token draws a card"
    );
    let k = ability_of(&g, gk, |a| a.text.contains("create a 4/4 green beast"));
    fire(&mut g, gk, k);
    assert_eq!(
        g.players[0].hand.len(),
        before + 2,
        "so does Garruk's own Beast"
    );
}

#[test]
fn audit_dictate_of_kruphix_draws_for_the_active_player_only() {
    // R1: "At the beginning of each player's draw step, that player draws an additional card."
    let db = db();
    let d = prep_db(&db, &["Island", "Dictate of Kruphix"]);
    let mut g = game(&[&d, &d, &d]);
    let dk = put(&mut g, 0, 1);
    g.active = 1;
    let hands: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
    let k = ability_of(&g, dk, |a| a.text.contains("draw step"));
    fire(&mut g, dk, k);
    let now: Vec<usize> = g.players.iter().map(|p| p.hand.len()).collect();
    assert_eq!(now, vec![hands[0], hands[1] + 1, hands[2]]);
}

#[test]
fn audit_bloodthirsty_conqueror_gains_the_life_lost() {
    // R2: "Whenever an opponent loses life, you gain that much life."
    let db = db();
    let d = prep_db(&db, &["Swamp", "Bloodthirsty Conqueror"]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let before = g.players[0].life;
    g.lose_life(1, 5);
    g.run_pending();
    assert_eq!(g.players[0].life, before + 5);
}

#[test]
fn audit_fynn_poisons_the_player_dealt_damage() {
    // R8: "... deals combat damage to a player, that player gets two poison counters."
    let db = db();
    let d = prep_db(&db, &["Forest", "Fynn, the Fangbearer"]);
    let mut g = game(&[&d, &d, &d]);
    let fynn = put(&mut g, 0, 1);
    let i = g.idx(fynn).unwrap();
    g.perms[i].hit_turn = 1 << 2;
    let k = ability_of(&g, fynn, |a| a.text.contains("poison"));
    g.pending.push(Pending {
        ctrl: 0,
        source: Some(fynn),
        card: g.perms[i].card.unwrap(),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: Some(fynn),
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
    assert_eq!(g.players[2].poison, 2, "the player it hit");
    assert_eq!(g.players[1].poison, 0);
}

#[test]
fn audit_thorin_gives_ward_with_an_enduring_story() {
    // R5: "As long as you have an enduring story, artifacts and creatures you control have
    // ward {1}."
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Mountain",
            "Thorin Oakenshield",
            "Sol Ring",
            "Arcane Signet",
        ],
    );
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let tok = token(&mut g, 0, 2);
    let foe = token(&mut g, 1, 2);
    g.recalc();
    assert_eq!(perm(&g, tok).ward, 0, "no story yet");
    let ring = put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.recalc();
    assert!(g.players[0].enduring_story);
    assert_eq!(perm(&g, tok).ward, 1);
    assert_eq!(perm(&g, ring).ward, 1, "artifacts too");
    assert_eq!(perm(&g, foe).ward, 0, "not the opponent's");
}

#[test]
fn audit_lathliss_one_token_per_dragon_entering_together() {
    // R12: "Whenever another nontoken Dragon you control enters, create a 5/5 red Dragon
    // creature token with flying." Rise of the Dark Realms returns Lathliss with two other
    // Dragons (and Bolg, whose amass makes a token later): two Dragon tokens.
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Swamp",
            "Rise of the Dark Realms",
            "Lathliss, Dragon Queen",
            "Drakuseth, Maw of Flames",
            "Twinflame Tyrant",
            "Bolg of the North",
            "Dwarven Provisioner",
        ],
    );
    // (Also with the creatures in an opponent's graveyard: they enter under our control,
    // owned by someone else - the logged game.)
    for (with_bolg, theirs) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, 9, 'B');
        token(&mut g, 1, 1);
        let gy = if theirs { 1 } else { 0 };
        g.players[gy].graveyard.extend([2, 3, 4]);
        if with_bolg {
            g.players[gy].graveyard.extend([5, 6]);
        }
        g.players[0].hand.push(1);
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        g.sba();
        let dragons = g
            .perms
            .iter()
            .filter(|x| {
                x.ctrl == 0
                    && x.card.is_none()
                    && x.subtypes.iter().any(|s| s.eq_ignore_ascii_case("dragon"))
            })
            .count();
        assert_eq!(
            dragons, 2,
            "two Dragon tokens (with Bolg: {}, from an opponent's graveyard: {})",
            with_bolg, theirs
        );
    }
}

#[test]
fn audit_rivers_rebuke_returns_auras_with_their_creature() {
    // R4: "Return all nonland permanents target player controls to their owner's hand": an
    // Aura on one of them goes to hand too, not to the graveyard.
    let db = db();
    let d = prep_db(
        &db,
        &[
            "Island",
            "River's Rebuke",
            "Super Intelligence",
            "Dwarven Provisioner",
        ],
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 6, 'U');
    let bear = put(&mut g, 1, 3);
    let ai = g.enter_card(1, 2, 1, false).unwrap();
    g.perms[ai].attached = Some(bear);
    g.run_pending();
    g.sba();
    g.players[0].hand.push(1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    g.sba();
    assert!(g.players[1].hand.contains(&2), "the Aura is back in hand");
    assert!(g.players[1].hand.contains(&3), "with its creature");
    assert!(!g.players[1].graveyard.contains(&2));
}

#[test]
fn audit_an_equipment_that_is_a_creature_falls_off() {
    // R6: an Equipment that is also a creature can't equip a creature (CR 301.5c): Ultron's
    // 2/2 token copy of Stolen Stark Tech becomes unattached.
    let db = db();
    let d = prep_db(
        &db,
        &["Mountain", "Stolen Stark Tech", "Dwarven Provisioner"],
    );
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 2);
    let ei = g.enter_card(0, 1, 0, false).unwrap();
    let gear = g.perms[ei].id;
    g.run_pending();
    g.sba();
    let ei = g.idx(gear).unwrap();
    g.perms[ei].attached = Some(bear);
    g.sba();
    assert_eq!(perm(&g, gear).attached, Some(bear), "an Equipment stays on");
    let ei = g.idx(gear).unwrap();
    g.perms[ei].types |= T_CREATURE;
    g.perms[ei].base_p = 2;
    g.perms[ei].base_t = 2;
    g.sba();
    assert_eq!(
        perm(&g, gear).attached,
        None,
        "a creature Equipment falls off"
    );
}

fn recalc_skips() -> u64 {
    super::state::RECALC_SKIPS.with(|n| n.get())
}

/// `recalc` skips its work when nothing it reads has changed since a run that changed nothing,
/// and does the work again after a write to the battlefield or to a value it reads. (In tests
/// every skip also does the work and panics if the board would have changed.)
#[test]
fn recalc_skips_only_an_unchanged_board() {
    let d = prep(&[
        card(
            "Banner",
            "{1}{W}",
            "Enchantment",
            "Creatures you control get +1/+1.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    g.recalc();
    g.recalc();
    assert_eq!((perm(&g, bear).p, perm(&g, bear).t), (3, 3));
    let n = recalc_skips();
    g.recalc();
    g.recalc();
    assert_eq!(
        recalc_skips(),
        n + 2,
        "an unchanged board is not worked out again"
    );
    // A write to a permanent, straight through `perms`: the next recalc sees it.
    let i = g.idx(bear).unwrap();
    g.perms[i].base_p = 5;
    g.recalc();
    assert_eq!(recalc_skips(), n + 2);
    assert_eq!(perm(&g, bear).p, 6);
    // A write that changes nothing still counts as a touch (the cautious side).
    let same = g.perms[i].base_p;
    g.perms[i].base_p = same;
    g.recalc();
    assert_eq!(recalc_skips(), n + 2);
    g.recalc();
    assert_eq!(recalc_skips(), n + 3);
    // A life total, a graveyard and the turn: nothing on this board reads them.
    g.players[0].life -= 1;
    g.recalc();
    g.players[1].graveyard.push(0);
    g.recalc();
    g.active = 1;
    g.recalc();
    assert_eq!(recalc_skips(), n + 6, "nothing in play reads what changed");
    // A new permanent.
    let t = token(&mut g, 0, 1);
    g.recalc();
    assert_eq!(recalc_skips(), n + 6);
    assert_eq!(perm(&g, t).p, 2);
}

/// A board with a static ability that reads something other than permanents is worked out again
/// when that changes, and only then (`SimCard::static_reads`).
#[test]
fn recalc_runs_when_what_a_card_reads_changes() {
    let creature = |name, text| card(name, "{1}{W}", "Creature — Bear", text, Some(("2", "2")));
    let d = prep(&[
        creature("Turner", "During your turn, ~ gets +1/+1."),
        creature("Healthy", "As long as you have 30 or more life, ~ gets +1/+1."),
        creature("Digger", "~ gets +1/+1 for each creature card in your graveyard."),
        creature("Cheap", "~ costs {1} less to cast if you've drawn two or more cards this turn."),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    // (The card, a change it reads, its power before and after; then a change it doesn't.)
    type Change = fn(&mut Game);
    let turn: Change = |g| g.active = 1 - g.active;
    let life: Change = |g| g.players[0].life = 20;
    let grave: Change = |g| g.players[0].graveyard.push(4);
    let drawn: Change = |g| g.players[0].drawn_this_turn += 2;
    for (k, reads, before, after, other) in [
        (0, turn, 3, 2, Some(life)),
        (1, life, 3, 2, Some(turn)),
        (2, grave, 2, 3, None),
        (3, drawn, 2, 2, Some(grave)),
    ] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].life = 40;
        let id = put(&mut g, 0, k);
        g.recalc();
        g.recalc();
        g.recalc();
        assert_eq!(perm(&g, id).p, before, "card {k}");
        if let Some(other) = other {
            let n = recalc_skips();
            other(&mut g);
            g.recalc();
            assert_eq!(recalc_skips(), n + 1, "card {k} doesn't read it");
        }
        let n = recalc_skips();
        reads(&mut g);
        g.recalc();
        // (A cost isn't the board's business: that card reads nothing here.)
        assert_eq!(recalc_skips(), n + (k == 3) as u64, "card {k}");
        assert_eq!(perm(&g, id).p, after, "card {k}");
    }
}

/// The same for what whole games can't show, since something nearly always touches the board
/// at the same moment: an enduring story, "this turn" facts, emblems and the lists of effects
/// `Game::lists_read` watches.
#[test]
fn recalc_runs_for_stories_emblems_and_lasting_effects() {
    let d = prep_db(
        &db(),
        &["Thorin Oakenshield", "Whiplash Wordsmith", "Forest", "Fíli the Pathfinder"],
    );
    // Changes something (`change`) on a settled board and says how many recalcs were skipped
    // in the one call after it.
    fn skipped(g: &mut Game, change: impl Fn(&mut Game)) -> u64 {
        for _ in 0..3 {
            g.recalc();
        }
        let n = recalc_skips();
        change(g);
        g.recalc();
        recalc_skips() - n
    }
    // The condition alone (Fíli: +1/+1 with an enduring story), then Thorin's wards.
    let mut g = game(&[&d, &d]);
    let fili = put(&mut g, 0, 3);
    let p = perm(&g, fili).p;
    assert_eq!(skipped(&mut g, |g| g.players[0].enduring_story = true), 0);
    assert_eq!(perm(&g, fili).p, p + 1);

    let mut g = game(&[&d, &d]);
    let thorin = put(&mut g, 0, 0);
    let vampire = put(&mut g, 0, 1);
    assert_eq!(perm(&g, vampire).ward, 0);
    assert_eq!(skipped(&mut g, |g| g.players[0].enduring_story = true), 0);
    assert_eq!((perm(&g, thorin).ward, perm(&g, vampire).ward), (1, 1), "ward {{1}}");

    assert!(!perm(&g, vampire).has(FLYING));
    let hurt = |g: &mut Game| g.players[1].px.noncombat_damaged_turn = true;
    assert_eq!(skipped(&mut g, hurt), 0);
    assert!(perm(&g, vampire).has(FLYING), "an opponent was dealt noncombat damage");

    // On a board whose cards read nothing: each list is seen as it fills, as what it reads
    // changes, and as it empties.
    let mut g = game(&[&d, &d]);
    let land = put(&mut g, 0, 2);
    let bear = token(&mut g, 0, 1);
    assert_eq!(skipped(&mut g, |g| g.players[0].hand.push(2)), 1, "nothing reads a hand");
    assert_eq!(skipped(&mut g, |g| g.ext.hand_power.push(bear)), 0);
    assert_eq!(perm(&g, bear).p, 1);
    assert_eq!(skipped(&mut g, |g| g.players[0].hand.extend([2, 2])), 0);
    assert_eq!(perm(&g, bear).p, 3);
    assert_eq!(skipped(&mut g, |g| g.ext.hand_power.clear()), 0);
    assert_eq!(skipped(&mut g, |g| g.ext.land_pt.push(bear)), 0);
    assert_eq!((perm(&g, bear).p, perm(&g, bear).t), (1, 1), "one land");
    assert_eq!(skipped(&mut g, |g| g.ext.land_pt.clear()), 0);
    let asleep = |g: &mut Game| {
        g.ext.while_on.push(WhileOn { src: land, target: bear, what: WhileWhat::NoAbilities, ts: 1 })
    };
    assert_eq!(skipped(&mut g, asleep), 0);
    assert!(perm(&g, bear).blank);
    assert_eq!(skipped(&mut g, |g| g.ext.while_on.clear()), 0);
    assert!(!perm(&g, bear).blank);
}

/// An emblem ("creatures you control get +2/+2", Ajani Resolute): the board is worked out again
/// when a player gets it, and when it is gone.
#[test]
fn recalc_runs_when_a_player_gets_an_emblem() {
    let d = prep_db(&db(), &["Ajani Resolute"]);
    assert_eq!(d.cards[0].emblems.len(), 1);
    let mut g = game(&[&d, &d]);
    let bear = token(&mut g, 0, 1);
    let p = perm(&g, bear).p;
    for _ in 0..3 {
        g.recalc();
    }
    let n = recalc_skips();
    g.players[0].emblems.push(((0, 0), 0));
    g.recalc();
    assert_eq!((recalc_skips(), perm(&g, bear).p), (n, p + 2));
    g.recalc();
    let n = recalc_skips();
    g.players[0].emblems.clear();
    g.recalc();
    assert_eq!((recalc_skips(), perm(&g, bear).p), (n, p));
}

/// Whole league games with every skipped `recalc` checked against doing the work.
#[test]
fn recalc_skips_change_no_whole_game() {
    let db = db();
    let decks = league_decks(&db);
    let rules = Rules::default();
    let mut rng = Rng::new(20261205);
    let n = recalc_skips();
    for k in 0..24 {
        let table: Vec<&Prepared> = (0..4).map(|s| &decks[(k + s * 3) % decks.len()]).collect();
        let w = play_game(&table, &rules, &mut rng);
        assert!(w < 4 || w == super::NO_WINNER);
    }
    let skipped = recalc_skips() - n;
    assert!(
        skipped > 24 * 200,
        "only {} recalcs were skipped in 24 games",
        skipped
    );
}

/// `token_abilities` answers "none" early for the token kinds without an entry in its table:
/// the kinds it lets through are exactly the ones the table holds.
#[test]
fn token_ability_table_matches_its_shortcut() {
    let db = db();
    let d = prep_db(&db, &["Forest"]);
    let mut g = game(&[&d, &d]);
    let kinds = [
        (Tok::Treasure, false),
        (Tok::Food, true),
        (Tok::Clue, true),
        (Tok::Map, true),
        (Tok::Blood, true),
        (Tok::Jace, true),
        (Tok::Army, false),
        (Tok::Germ, false),
        (Tok::Other, false),
        (Tok::Heartwood, false),
        (Tok::Lotus, false),
        (Tok::NewPlanet, false),
        (Tok::Equip(1, 0), false),
    ];
    for (tok, has) in kinds {
        let i = g.make_token(0, 1, 1, 0, vec![]).unwrap();
        g.perms[i].tok = tok;
        g.perms[i].card = None;
        let n = g.abilities_of(&g.perms[i]).len();
        assert_eq!(n > 0, has, "{:?} has {} abilities", tok, n);
    }
}

/// Necrodominance: its controller skips their draw step, pays life at their end step to
/// draw that many cards, keeps at most five, and their cards and tokens going to their
/// graveyard are exiled instead; an opponent's cards still reach their graveyard.
#[test]
fn necrodominance() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        db.get("Necrodominance").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    // A whole turn: no card in the draw step, then life paid for cards at the end step and
    // the hand cut to five in the cleanup step.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    g.players[0].hand = vec![];
    g.players[0].library = vec![0; 20].into();
    g.players[0].life = 30;
    g.take_turn(0, false);
    let paid = 30 - g.players[0].life;
    assert!(paid > 0, "pays life at the end step");
    assert_eq!(g.players[0].hand.len(), 5, "refilled to five");
    assert!(g.players[0].exile.is_empty(), "no card paid for and discarded");
    assert_eq!(
        20 - g.players[0].library.len() as i32,
        paid,
        "draws only what it paid for: the draw step was skipped"
    );
    // ... it pays nothing when its life is low.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    g.players[0].hand = vec![];
    g.players[0].library = vec![0; 20].into();
    g.players[0].life = 8;
    g.take_turn(0, false);
    assert_eq!(g.players[0].life, 8);
    assert_eq!(g.players[0].library.len(), 20);
    // The replacement: our dying creature is exiled, the opponent's goes to their graveyard.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let ours = put(&mut g, 0, 2);
    let theirs = put(&mut g, 1, 2);
    let i = g.idx(ours).unwrap();
    g.leave(i, Zone::Graveyard, false);
    let i = g.idx(theirs).unwrap();
    g.leave(i, Zone::Graveyard, false);
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.players[0].exile, vec![2]);
    assert_eq!(g.players[1].graveyard, vec![2]);
    // ... and a discarded card too.
    g.players[0].hand = vec![2];
    let c = g.players[0].hand.remove(0);
    g.put_discarded(0, c);
    assert_eq!(g.players[0].exile, vec![2, 2]);
}

/// Arc of Fortune: "each player may discard their hand and draw seven cards" - a player
/// holding a full hand keeps it (and draws nothing); the others take seven new cards.
#[test]
fn arc_of_fortune_each_player_chooses() {
    let db = db();
    let mut d = prep_db(&db, &["Variable Chaser"]);
    d.cards.push(compile(&Card::basic_land("Island", 'U')));
    let mut g = Game::new(&[&d, &d, &d], &Rules::default(), Rng::new(7));
    for p in g.players.iter_mut() {
        p.library = vec![1; 30].into();
        p.command.clear();
        p.graveyard.clear();
    }
    g.active = 0;
    g.players[0].hand = vec![1; 2];
    g.players[1].hand = vec![1; 7];
    g.players[2].hand = vec![1; 1];
    let id = put(&mut g, 0, 0);
    lands(&mut g, 0, 3, 'U');
    assert!(perm(&g, id).prepared);
    assert!(g.cast(0, Src::Prepared(id), CastOpts::default()));
    assert_eq!(g.players[0].hand.len(), 7, "the caster wheels");
    assert_eq!(g.players[1].hand.len(), 7, "a full hand is kept");
    assert!(g.players[1].graveyard.is_empty(), "... not discarded");
    assert_eq!(g.players[1].library.len(), 30, "... and draws nothing");
    assert_eq!(g.players[2].hand.len(), 7);
    assert_eq!(g.players[2].graveyard.len(), 1);
}

/// Unsummon chooses its target as it is cast (CR 601.2c) and returns it as it resolves.
#[test]
fn unsummon_announces_its_target() {
    let db = db();
    let c = compile(db.get("Unsummon").unwrap());
    assert!(crate::playtest::compile::announce_slots(&c.abilities[0]).is_some());
    let d0 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Unsummon").unwrap().clone(),
    ]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    let giant = put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(giant).is_none());
    assert_eq!(g.players[1].hand, vec![0], "back in its owner's hand");
}

/// A creature tapped under Infinite Coursework can't attack or block: the bots value it
/// like a locked one, so removal goes elsewhere.
#[test]
fn a_creature_held_down_by_infinite_coursework_is_worth_little() {
    let db = db();
    let d0 = prep(&[
        Card::basic_land("Island", 'U'),
        db.get("Infinite Coursework").unwrap().clone(),
    ]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "", Some(("9", "9")))]);
    let mut g = game(&[&d0, &d1]);
    let giant = put(&mut g, 1, 0);
    let before = ai::perm_value(&g, g.idx(giant).unwrap());
    let aura = g.enter_card(0, 1, 0, false).unwrap();
    g.perms[aura].attached = Some(giant);
    g.run_pending();
    let i = g.idx(giant).unwrap();
    g.perms[i].tapped = true;
    g.recalc();
    g.tick += 1;
    let after = ai::perm_value(&g, g.idx(giant).unwrap());
    assert!(after < before * 0.3, "{} -> {}", before, after);
}

/// Boughside Wanderers: "you may reveal a permanent card from among them" - the artifact,
/// not one of the instants (fails before the SIM 23 fix: any card was taken).
#[test]
fn boughside_wanderers_takes_only_a_permanent_card() {
    let db = db();
    let d = prep(&[
        db.get("Boughside Wanderers").unwrap().clone(),
        card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
        card("Relic", "{3}", "Artifact", "", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![3, 1, 1, 2, 1].into();
    put(&mut g, 0, 0);
    assert_eq!(g.players[0].hand, vec![2], "the artifact: the only permanent card");
    assert_eq!(*g.players[0].library.last().unwrap(), 3, "the Bear was fifth");
}
