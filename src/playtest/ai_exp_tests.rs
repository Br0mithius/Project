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
