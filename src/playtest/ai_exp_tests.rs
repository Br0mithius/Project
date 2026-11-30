//! One small position per candidate rule of `ai::exp` (bits 128 and up): the seat's
//! `ai_flags` flips the bot's choice there, and without the flag the default stands.

use super::super::*;
use super::*;
use crate::card::Card;

fn card(name: &str, cost: &str, ty: &str, text: &str, pt: Option<(&str, &str)>) -> Card {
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

fn vanilla(name: &str, cost: &str, p: &str, t: &str) -> Card {
    card(name, cost, "Creature — Beast", "", Some((p, t)))
}

fn prep(cards: &[Card]) -> Prepared {
    Prepared {
        cards: cards.iter().map(compile).collect(),
        library: Vec::new(),
        commanders: Vec::new(),
        ai_flags: 0,
    }
}

/// An empty game at 30 life in round 3 (no hands, nothing on the battlefield); seat 0
/// plays with `flags`.
fn game<'a>(decks: &[&'a Prepared], flags: u32) -> Game<'a> {
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    let mut g = Game::new(decks, &rules, Rng::new(7));
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![0; 30];
        p.command.clear();
    }
    g.round = 3;
    g.players[0].ai_flags = flags;
    g
}

fn put(g: &mut Game, p: usize, idx: u16) -> u32 {
    let i = g.enter_card(p, idx, p, false).unwrap();
    g.perms[i].sick = false;
    let id = g.perms[i].id;
    g.run_pending();
    g.sba();
    id
}

fn lands(g: &mut Game, p: usize, n: usize) {
    for _ in 0..n {
        put(g, p, 0);
    }
}

fn on_board(g: &Game, p: usize, name: &str) -> bool {
    g.perms
        .iter()
        .any(|x| x.ctrl as usize == p && g.perm_name(x) == name)
}

fn attack_on(attackers: &[u32], d: usize) -> Vec<Attack> {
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
fn mulligan_flags_move_the_two_land_keep() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        vanilla("Big", "{6}{G}", "6", "6"),
        vanilla("Bear", "{1}{G}", "2", "2"),
        card("Rock", "{2}", "Artifact", "{T}: Add {C}.", None),
    ]);
    let keeps = |flags: u32, hand: &[u16]| {
        let mut g = Game::new(&[&d, &d], &Rules::default(), Rng::new(1));
        g.players[0].ai_flags = flags;
        g.players[0].hand = hand.to_vec();
        keepable(&g, 0, 0)
    };
    let two_drop = [0, 0, 2, 1, 1, 1, 1];
    let rock_only = [0, 0, 3, 1, 1, 1, 1];
    let rock_and_drop = [0, 0, 3, 2, 1, 1, 1];
    let nothing = [0, 0, 1, 1, 1, 1, 1];
    let old = exp::MULL_OLD;
    assert!(keeps(old, &two_drop) && keeps(old, &rock_only) && !keeps(old, &nothing));
    assert!(!keeps(0, &two_drop), "default: no rock");
    assert!(!keeps(0, &rock_only), "default: no early play");
    assert!(keeps(0, &rock_and_drop), "default: both");
    assert!(keeps(0, &[0, 0, 0, 1, 1, 1, 1]), "3 lands");
    assert!(!keeps(0, &[0, 1, 1, 1, 1, 1, 1]), "1 land");
}

#[test]
fn wipe_flags_move_the_advantage_a_wipe_needs() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Wrath",
            "{2}{W}{W}",
            "Sorcery",
            "Destroy all creatures.",
            None,
        ),
        vanilla("Ogre", "{2}{R}", "3", "3"),
    ]);
    // True if the wipe was cast with `mine` 3/3s of ours against `theirs`.
    let run = |flags: u32, mine: usize, theirs: usize| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 4);
        g.players[0].hand = vec![1];
        for _ in 0..mine {
            put(&mut g, 0, 2);
        }
        for _ in 0..theirs {
            put(&mut g, 1, 2);
        }
        g.active = 0;
        main_phase(&mut g, 0, true);
        g.players[0].hand.is_empty()
    };
    assert!(!run(0, 1, 1), "default: one for one, no");
    assert!(!run(0, 2, 3), "default (4x): two for three, no");
    assert!(run(0, 1, 6), "default: one for six, yes");
    assert!(!run(exp::WIPE_LATER, 2, 3), "later (4x): two for three, no");
}

// ---- Third batch (2026-11-30).

/// Runs `f` with experiment tunable `name` set to `v` (as `MSH_...=v` would).
fn tuned_at<T>(name: &'static str, v: f32, f: impl FnOnce() -> T) -> T {
    TUNE_TEST.with(|t| t.borrow_mut().push((name, v)));
    let out = f();
    TUNE_TEST.with(|t| t.borrow_mut().pop());
    out
}

fn thanos_deck() -> Prepared {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
    prep(&[
        db.get("Thanos, the Mad Titan").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Swamp", 'B'),
        vanilla("Titan", "{6}{R}", "8", "8"),
    ])
}

/// Thanos in the command zone with exactly his mana (no power-up, no second play) and a
/// spell in hand to wait for: true if he was cast.
fn thanos_cast(d: &Prepared, flags: u32, round: u32, recasts: u8) -> bool {
    let mut g = game(&[d, d], flags);
    for k in 1..=3 {
        put(&mut g, 0, k);
    }
    for _ in 0..2 * recasts {
        put(&mut g, 0, 3);
    }
    g.round = round;
    g.players[0].command = vec![(0, 0)];
    g.players[0].casts[0] = recasts;
    g.players[0].hand = vec![4];
    g.active = 0;
    main_phase(&mut g, 0, false);
    main_phase(&mut g, 0, true);
    g.perms.iter().any(|x| x.card == Some((0, 0)))
}

#[test]
fn threat_retaliate_turns_on_whoever_removed_our_permanents() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Slay",
            "{1}{B}{B}",
            "Sorcery",
            "Destroy target creature.",
            None,
        ),
        vanilla("Giant", "{3}{R}", "4", "4"),
    ]);
    // P1 is a land ahead; P2 kills our Giant with a sorcery.
    let run = |flags: u32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 2);
        lands(&mut g, 1, 4);
        lands(&mut g, 2, 3);
        g.players[2].hand = vec![1];
        g.active = 2;
        main_phase(&mut g, 2, false);
        main_phase(&mut g, 2, true);
        assert!(!on_board(&g, 0, "Giant"), "the Giant is destroyed");
        (g.players[0].hurt[2] > 0.0, choose_opponent(&g, 0, 0))
    };
    assert_eq!(run(0), (false, Some(1)), "default: the leader");
    assert_eq!(
        run(exp::THREAT_RETALIATE),
        (true, Some(2)),
        "the flag: the player who killed the Giant"
    );
}

#[test]
fn draw_first_puts_card_draw_ahead() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card("Divination", "{2}{U}", "Sorcery", "Draw two cards.", None),
        vanilla("Brute", "{2}{U}", "6", "6"),
    ]);
    let run = |flags: u32, round: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        g.round = round;
        g.players[0].hand = vec![1, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        on_board(&g, 0, "Brute")
    };
    assert!(run(0, 3), "default: the 6/6 for three mana");
    assert!(!run(exp::DRAW_FIRST, 3), "the flag: the two cards");
    assert!(run(exp::DRAW_FIRST, 7), "the flag: not after round 6");
}

#[test]
fn powerup_commander_waits_by_default() {
    let d = thanos_deck();
    assert!(!thanos_cast(&d, 0, 8, 0), "default: waits in round 8");
    assert!(thanos_cast(&d, 0, 10, 0), "default: no wait in round 10");
    assert!(!thanos_cast(&d, 0, 5, 1), "default: the re-cast waits too");
    assert!(
        thanos_cast(&d, exp::NO_POWERUP_WAIT, 5, 0),
        "the off-switch: cast at once"
    );
}

// ---- Fourth batch (2026-11-30): deck-aware rules.

/// Thanos (card 0) and the cards the fourth-batch positions need.
fn engine_deck() -> Prepared {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
    prep(&[
        db.get("Thanos, the Mad Titan").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
        Card::basic_land("Plains", 'W'),
        Card::basic_land("Swamp", 'B'),
        vanilla("Titan", "{6}{R}", "8", "8"),
        vanilla("Ogre", "{2}{R}", "3", "3"),
        vanilla("Colossus", "{9}{R}", "12", "12"),
        vanilla("Bear", "{1}{G}", "2", "2"),
        card("Prism", "", "Land", "{T}: Add one mana of any color.", None),
        card("Waste", "", "Land", "{T}: Add {C}.", None),
        card(
            "Wrath",
            "{2}{W}{W}",
            "Sorcery",
            "Destroy all creatures.",
            None,
        ),
        card("Rock", "{2}", "Artifact", "{T}: Add {C}.", None),
        card("Insight", "{2}{W}", "Sorcery", "Draw two cards.", None),
        card(
            "Asp",
            "{1}{G}",
            "Creature — Snake",
            "Deathtouch",
            Some(("2", "2")),
        ),
        vanilla("Giant", "{5}{R}", "7", "7"),
        card(
            "Cleric",
            "{2}{W}",
            "Creature — Cleric",
            "Lifelink",
            Some(("3", "3")),
        ),
        vanilla("Sprat", "{G}", "1", "1"),
        vanilla("Glass", "{1}{R}", "4", "1"),
    ])
}

/// Puts card `idx` onto `p`'s battlefield as its commander.
fn put_commander(g: &mut Game, p: usize, idx: u16) -> u32 {
    let id = put(g, p, idx);
    let i = g.idx(id).unwrap();
    g.perms[i].commander = 1;
    g.recalc();
    id
}

#[test]
fn engine_loss_flags_move_what_the_commander_dies_for() {
    let d = engine_deck();
    // P1 at 4 life must block Thanos (4/4 deathtouch) with its one creature: both die.
    // (attackers, what losing Thanos counts)
    let run = |flags: u32, powered: bool, blocker: u16| {
        let mut g = game(&[&d, &d], flags);
        let thanos = put_commander(&mut g, 0, 0);
        for _ in 0..6 {
            put(&mut g, 0, 1);
        }
        put(&mut g, 1, blocker);
        g.players[1].life = 4;
        let i = g.idx(thanos).unwrap();
        g.perms[i].powered = powered;
        g.recalc();
        g.active = 0;
        (declare_attacks(&g, 0).len(), engine_loss(&g, i))
    };
    // Unused power-up, a 12/12 to trade with.
    assert_eq!(run(0, false, 6), (1, 1.0), "default: Thanos for a 12/12");
    assert_eq!(
        run(exp::ENGINE_PRECIOUS, false, 6),
        (0, 2.5),
        "precious: he stays home"
    );
    assert_eq!(
        run(exp::ENGINE_PRECIOUS | exp::NO_POWERUP_STYLE, true, 6),
        (1, 1.0),
        "precious: not once the power-up is used"
    );
    // Used power-up, a 4/1 to trade with.
    assert_eq!(
        run(exp::NO_POWERUP_STYLE, true, 17),
        (0, 1.0),
        "the old rule: not for a 4/1"
    );
    assert_eq!(
        run(0, true, 17).1,
        0.4,
        "default: the spent commander counts 0.4"
    );
    assert_eq!(
        tuned_at("MSH_ENGINE_REARM", 0.1, || run(exp::ENGINE_REARM, true, 17)),
        (1, 0.1),
        "re-arm: the spent commander trades (dying re-arms the power-up)"
    );
    assert_eq!(
        run(exp::ENGINE_REARM, false, 17),
        (0, 1.0),
        "re-arm: not with the power-up unused"
    );
}

#[test]
fn engine_safe_attack_keeps_the_commander_from_a_trick() {
    let d = engine_deck();
    // P1: a 2/2 that wouldn't block a 4/4 deathtouch, two lands open and a card in hand.
    let run = |flags: u32, hand: bool| {
        let mut g = game(&[&d, &d], flags);
        put_commander(&mut g, 0, 0);
        put(&mut g, 1, 7);
        for _ in 0..2 {
            put(&mut g, 1, 1);
        }
        if hand {
            g.players[1].hand = vec![7];
        }
        g.active = 0;
        declare_attacks(&g, 0).len()
    };
    assert_eq!(run(0, true), 1, "default: Thanos attacks");
    assert_eq!(
        run(exp::ENGINE_SAFE_ATTACK, true),
        0,
        "the flag: 2 power and a trick's 2 could kill a 4/4"
    );
    assert_eq!(
        run(exp::ENGINE_SAFE_ATTACK, false),
        1,
        "no card in hand: no trick, he attacks"
    );
}

#[test]
fn life_floor_cap_stops_the_margin_growing_with_life() {
    let d = engine_deck();
    // Two Bears, P1 open, P2 with eighteen 7/7s that could swing back; we are at 60.
    let run = |flags: u32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 7);
        put(&mut g, 0, 7);
        for _ in 0..18 {
            put(&mut g, 2, 14);
        }
        g.players[0].life = 60;
        g.active = 0;
        declare_attacks(&g, 0).len()
    };
    assert_eq!(
        run(0),
        1,
        "default: a quarter of 60 is kept, one stays home"
    );
    assert_eq!(run(exp::LIFE_FLOOR_CAP), 2, "the flag: a quarter of 40");
}

#[test]
fn lifelink_swing_goes_through_the_middle_rounds_hold() {
    let d = engine_deck();
    // Round 6: one 3/3, a 1/1 in the way that won't block.
    let run = |flags: u32, attacker: u16| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, attacker);
        put(&mut g, 1, 16);
        put(&mut g, 2, 16);
        g.round = 6;
        g.active = 0;
        declare_attacks(&g, 0).len()
    };
    assert_eq!(run(0, 15), 0, "default: held, it would only chip");
    assert_eq!(run(exp::LIFELINK_SWING, 15), 1, "the flag: lifelink goes");
    assert_eq!(run(exp::LIFELINK_SWING, 5), 0, "no lifelink: still held");
}

#[test]
fn save_powerup_waits_for_something_to_destroy() {
    let d = engine_deck();
    // Thanos out with six lands for the power-up; true if he used it.
    let run = |flags: u32, victim: bool| {
        let mut g = game(&[&d, &d], flags);
        let thanos = put_commander(&mut g, 0, 0);
        for _ in 0..5 {
            put(&mut g, 0, 8);
        }
        put(&mut g, 0, 9);
        if victim {
            put(&mut g, 1, 4);
        }
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        g.idx(thanos).is_some_and(|i| g.perms[i].powered)
    };
    let old = exp::NO_POWERUP_STYLE;
    assert!(
        run(old, false),
        "the old rule: six mana for the two counters"
    );
    assert!(!run(0, false), "default: saved");
    assert!(run(0, true), "default: an 8/8 to destroy");
}

#[test]
fn parity_commander_discounts_the_commander_that_comes_back() {
    let d = engine_deck();
    // P1: an 8/8 commander of odd mana value and a 7/7 of even mana value.
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        put_commander(&mut g, 1, 4);
        put(&mut g, 1, 14);
        best_parity(&g, 0, None).0
    };
    assert!(run(0), "default: odd, the commander");
    assert!(!run(exp::PARITY_COMMANDER), "the flag: even, the 7/7");
    assert!(
        tuned_at("MSH_PARITY_CMDR", 1.5, || run(exp::PARITY_COMMANDER)),
        "MSH_PARITY_CMDR=1.5: a premium, odd"
    );
}

#[test]
fn wipe_before_engine_clears_the_way_for_the_commander() {
    let d = engine_deck();
    // Two 3/3s of ours against three; true if the wipe was cast.
    let run = |flags: u32, in_command: bool| {
        let mut g = game(&[&d, &d], flags);
        for _ in 0..4 {
            put(&mut g, 0, 2);
        }
        if in_command {
            g.players[0].command = vec![(0, 1)];
        }
        g.round = 9;
        g.players[0].hand = vec![10];
        for _ in 0..2 {
            put(&mut g, 0, 5);
        }
        for _ in 0..3 {
            put(&mut g, 1, 5);
        }
        g.active = 0;
        main_phase(&mut g, 0, true);
        g.players[0].hand.is_empty()
    };
    assert!(!run(0, true), "default (4x): two for three, no");
    let flag = exp::WIPE_BEFORE_ENGINE;
    assert!(
        tuned_at("MSH_WIPE_CMDR_AWAY", 1.0, || run(flag, true)),
        "the flag: Thanos is in the command zone, the wipe goes"
    );
    assert!(
        !tuned_at("MSH_WIPE_CMDR_AWAY", 1.0, || run(flag, false)),
        "no power-up commander waiting: as ever"
    );
}

#[test]
fn engine_early_casts_the_engine_commander_first() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Island", 'U'),
        db.get("Tatyova, Benthic Druid").unwrap().clone(),
        vanilla("Colossus", "{4}{G}", "12", "12"),
        card(
            "Boss",
            "{3}{G}{U}",
            "Legendary Creature — Villain",
            "",
            Some(("3", "3")),
        ),
    ]);
    assert!(engine_card(&d.cards[2]) && !engine_card(&d.cards[4]));
    // Five lands: the commander or the 12/12. True if the commander was cast.
    let run = |flags: u32, commander: u16, round: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        for _ in 0..2 {
            put(&mut g, 0, 1);
        }
        g.round = round;
        g.players[0].command = vec![(commander, 1)];
        g.players[0].hand = vec![3];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        g.perms.iter().any(|x| x.card == Some((0, commander)))
    };
    assert!(!run(0, 2, 3), "default: the 12/12");
    assert!(run(exp::ENGINE_EARLY, 2, 3), "the flag: Tatyova");
    assert!(!run(exp::ENGINE_EARLY, 2, 7), "not after round 6");
    assert!(!run(exp::ENGINE_EARLY, 4, 3), "not a vanilla commander");
}

#[test]
fn blocker_removal_aims_at_what_kills_the_commander() {
    let d = engine_deck();
    // P1: a 2/2 deathtouch and a 3/3. (removal picks the deathtouch creature, it is worth
    // a removal card)
    let run = |flags: u32, thanos: bool| {
        let mut g = game(&[&d, &d], flags);
        if thanos {
            put_commander(&mut g, 0, 0);
        }
        let asp = put(&mut g, 1, 13);
        let ogre = put(&mut g, 1, 5);
        let (a, o) = (g.idx(asp).unwrap(), g.idx(ogre).unwrap());
        (
            choose_victims(&g, 0, &[a, o], 1) == vec![a],
            removal_discount(&g, 0, a) > 1.0,
        )
    };
    let flag = exp::BLOCKER_REMOVAL;
    assert_eq!(run(0, true), (false, false), "default: the 3/3");
    assert_eq!(
        tuned_at("MSH_BLOCKER_PREMIUM", 3.0, || run(flag, true)),
        (true, true),
        "the flag: the deathtouch blocker"
    );
    assert_eq!(
        tuned_at("MSH_BLOCKER_PREMIUM", 3.0, || run(flag, false)),
        (false, false),
        "no commander out: as ever"
    );
}

#[test]
fn eot_draw_waits_for_the_end_of_the_turn_before_ours() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card("Insight", "{2}{U}", "Instant", "Draw two cards.", None),
    ]);
    // (in hand after our main phases, in hand after the end step before our turn)
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 4);
        g.round = 8;
        g.players[0].lands_played = 1;
        g.players[0].hand = vec![1];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        let kept = g.players[0].hand.contains(&1);
        g.active = 1;
        end_of_turn(&mut g, 0, true);
        (kept, g.players[0].hand.contains(&1))
    };
    assert_eq!(run(0), (false, false), "default: cast in the main phase");
    assert_eq!(
        run(exp::EOT_DRAW),
        (true, false),
        "the flag: at the end of the turn before ours"
    );
}

#[test]
fn deathtouch_sentry_stays_home_to_guard() {
    let d = engine_deck();
    // Our one creature, P1 open, P2 with a 7/7.
    let run = |flags: u32, ours: u16, second: bool| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, ours);
        if second {
            let id = put(&mut g, 0, 7);
            let i = g.idx(id).unwrap();
            g.perms[i].sick = true;
        }
        put(&mut g, 2, 14);
        g.active = 0;
        declare_attacks(&g, 0).len()
    };
    assert_eq!(run(0, 13, false), 1, "default: the 2/2 deathtouch attacks");
    assert_eq!(
        run(exp::DEATHTOUCH_SENTRY, 13, false),
        0,
        "the flag: it stays to block the 7/7"
    );
    assert_eq!(
        run(exp::DEATHTOUCH_SENTRY, 7, false),
        1,
        "no deathtouch: attacks"
    );
    assert_eq!(
        run(exp::DEATHTOUCH_SENTRY, 13, true),
        1,
        "another blocker stays home: attacks"
    );
}

#[test]
fn powerup_rock_first_puts_the_rock_before_the_draw() {
    let d = engine_deck();
    // Thanos in the command zone, three lands, a rock and a draw spell in hand.
    let run = |flags: u32, in_command: bool| {
        let mut g = game(&[&d, &d], flags);
        for k in 1..=3 {
            put(&mut g, 0, k);
        }
        if in_command {
            g.players[0].command = vec![(0, 1)];
        }
        g.players[0].hand = vec![11, 12];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        on_board(&g, 0, "Rock")
    };
    assert!(!run(0, true), "default: the two cards first");
    assert!(run(exp::POWERUP_ROCK_FIRST, true), "the flag: the rock");
    assert_eq!(
        run(exp::POWERUP_ROCK_FIRST, false),
        run(0, false),
        "no power-up commander: as ever"
    );
}

#[test]
fn rich_no_chump_keeps_the_blocker_at_high_life() {
    let d = engine_deck();
    // P1's 12/12 attacks us at `life`; P2's four 12/12s act before our next turn. We have
    // a 2/2 and a 3/3 lifelink. Blocks made.
    let run = |flags: u32, life: i32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 7);
        put(&mut g, 0, 15);
        let big = put(&mut g, 1, 6);
        for _ in 0..4 {
            put(&mut g, 2, 6);
        }
        g.players[0].life = life;
        g.active = 1;
        declare_blocks(&g, 0, &attack_on(&[big], 0)).len()
    };
    assert_eq!(run(0, 50), 1, "default: a chump block at 50 life");
    assert_eq!(
        run(exp::RICH_NO_CHUMP, 50),
        0,
        "the flag: the damage is taken"
    );
    assert_eq!(
        run(exp::RICH_NO_CHUMP, 40),
        1,
        "under 30 after the hit: chump"
    );
}
