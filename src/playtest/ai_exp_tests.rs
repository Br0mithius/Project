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
fn finish_weak_goes_for_the_player_closest_to_dying() {
    let d = prep(&[vanilla("Ogre", "{2}{R}", "3", "3")]);
    let run = |flags: u32| {
        let mut g = game(&[&d, &d, &d], flags);
        let ogre = put(&mut g, 0, 0);
        g.players[2].life = 12;
        let face = choose_opponent(&g, 0, 0);
        let attacks = declare_attacks(&g, 0);
        assert_eq!(attacks.len(), 1, "the Ogre attacks: {:?}", attacks);
        assert_eq!(attacks[0].0, ogre);
        (face, attacks[0].1)
    };
    assert_eq!(
        run(0),
        (Some(1), Def::Player(1)),
        "default: the likeliest winner (30 life)"
    );
    assert_eq!(
        run(exp::FINISH_WEAK),
        (Some(2), Def::Player(2)),
        "the flag: the player at 12 life"
    );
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
    assert!(keeps(exp::MULL_LOOSE, &nothing), "loose: any two-lander");
    assert!(!keeps(exp::MULL_LOOSE, &[0, 1, 1, 1, 1, 1, 1]), "1 land");
}

#[test]
fn attack_margin_flags_move_who_stays_home() {
    let d = prep(&[
        vanilla("Bear", "{1}{G}", "2", "2"),
        vanilla("Giant", "{5}{R}", "6", "6"),
    ]);
    // P1 is open; P2's four 6/6s could swing back.
    let run = |flags: u32, life: i32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 0);
        put(&mut g, 0, 0);
        for _ in 0..4 {
            put(&mut g, 2, 1);
        }
        g.players[0].life = life;
        declare_attacks(&g, 0).len()
    };
    assert_eq!(run(0, 15), 2, "default at 15 life: both attack");
    assert_eq!(run(exp::CAUTIOUS_ATTACK, 15), 1, "cautious: one stays");
    assert_eq!(run(0, 12), 1, "default at 12 life: one stays home");
}

#[test]
fn counter_flags_move_the_bar() {
    let mut cards = vec![
        Card::basic_land("Island", 'U'),
        card(
            "Cancel",
            "{1}{U}{U}",
            "Instant",
            "Counter target spell.",
            None,
        ),
    ];
    for n in 1..=9 {
        let (s, cost) = (n.to_string(), format!("{{{}}}{{G}}", n + 1));
        cards.push(vanilla(&format!("Beast {}", n), &cost, &s, &s));
    }
    for (p, t) in [
        (2, 1),
        (1, 2),
        (3, 1),
        (1, 3),
        (2, 3),
        (3, 2),
        (4, 3),
        (3, 4),
    ] {
        let name = format!("Beast {}/{}", p, t);
        cards.push(vanilla(&name, "{2}{G}", &p.to_string(), &t.to_string()));
    }
    let d = prep(&cards);
    // Seat 0 holds the counter; seat 1 casts creature `idx`.
    let counters = |flags: u32, idx: u16| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        g.players[0].hand = vec![1];
        g.active = 1;
        respond_to_spell(&mut g, 1, (1, idx), false)
    };
    let all: Vec<u16> = (2..cards.len() as u16).collect();
    assert!(
        all.iter().any(|&i| !counters(0, i)) && all.iter().any(|&i| counters(0, i)),
        "default: the small ones resolve, the big ones are countered"
    );
    assert!(
        all.iter()
            .any(|&i| !counters(0, i) && counters(exp::COUNTER_EAGER, i)),
        "eager: counters a spell the default lets resolve"
    );
    assert!(
        all.iter()
            .any(|&i| counters(0, i) && !counters(exp::COUNTER_PICKY, i)),
        "picky: lets a spell resolve the default counters"
    );
    assert!(
        all.iter()
            .all(|&i| !counters(0, i) || counters(exp::COUNTER_EAGER, i))
            && all
                .iter()
                .all(|&i| counters(0, i) || !counters(exp::COUNTER_PICKY, i)),
        "and never the other way round"
    );
}

#[test]
fn commander_late_waits_for_company() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Boss",
            "{3}{R}",
            "Legendary Creature — Villain",
            "",
            Some(("2", "2")),
        ),
        vanilla("Ogre", "{1}{R}", "3", "3"),
        vanilla("Titan", "{6}{R}", "8", "8"),
    ]);
    let run = |flags: u32, n_lands: usize, hand: &[u16]| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, n_lands);
        g.players[0].command = vec![(1, 1)];
        g.players[0].hand = hand.to_vec();
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        on_board(&g, 0, "Boss")
    };
    assert!(
        run(0, 4, &[3]),
        "default: cast as soon as the mana is there"
    );
    assert!(
        !run(exp::COMMANDER_LATE, 4, &[3]),
        "the flag: alone on four lands, it waits"
    );
    assert!(
        run(exp::COMMANDER_LATE, 6, &[2, 3]),
        "with a second play it comes"
    );
    assert!(run(exp::COMMANDER_LATE, 4, &[]), "nothing to wait for");
}

#[test]
fn ramp_first_puts_the_mana_creature_ahead() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Elf",
            "{G}",
            "Creature — Elf Druid",
            "{T}: Add {G}.",
            Some(("1", "1")),
        ),
        vanilla("Brute", "{2}{G}", "6", "6"),
    ]);
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        g.players[0].hand = vec![1, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        (on_board(&g, 0, "Elf"), on_board(&g, 0, "Brute"))
    };
    assert_eq!(run(0), (false, true), "default: the 6/6 for three mana");
    assert_eq!(run(exp::RAMP_FIRST), (true, false), "the flag: the Elf");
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

#[test]
fn holdup_flags_move_the_mana_kept_for_a_counterspell() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Cancel",
            "{1}{U}{U}",
            "Instant",
            "Counter target spell.",
            None,
        ),
        vanilla("Sprat", "{2}{U}", "1", "1"),
        vanilla("Wall", "{2}{U}", "0", "1"),
    ]);
    // Five lands, the counterspell and a three-drop: true if the three-drop was cast.
    let run = |flags: u32, creature: u16| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 5);
        g.players[0].hand = vec![1, creature];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        g.players[0].hand.len() == 1
    };
    assert!(run(0, 2), "default: the 1/1 is worth tapping out for");
    assert!(
        !run(exp::HOLD_UP_INTERACTION, 2),
        "the flag: the counterspell's mana stays open"
    );
    assert!(!run(0, 3), "default: the 0/1 isn't");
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
fn powerup_late_round_moves_the_cut_off() {
    let d = thanos_deck();
    assert!(!thanos_cast(&d, 0, 8, 0), "default: waits in round 8");
    assert!(thanos_cast(&d, 0, 10, 0), "default: no wait in round 10");
    let late = exp::POWERUP_LATE_ROUND;
    assert!(!thanos_cast(&d, late, 10, 0), "the flag: still waiting");
    assert!(thanos_cast(&d, late, 13, 0), "the flag: to round 12");
    assert!(
        tuned_at("MSH_POWERUP_ROUND", 9.0, || thanos_cast(&d, late, 10, 0)),
        "MSH_POWERUP_ROUND=9"
    );
}

#[test]
fn powerup_recast_exempts_a_commander_that_died() {
    let d = thanos_deck();
    assert!(!thanos_cast(&d, 0, 5, 1), "default: the re-cast waits too");
    assert!(
        thanos_cast(&d, exp::POWERUP_RECAST, 5, 1),
        "the flag: back at once"
    );
    assert!(
        !thanos_cast(&d, exp::POWERUP_RECAST, 5, 0),
        "the flag: the first cast still waits"
    );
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
fn kill_commanders_moves_removal_onto_or_off_the_commander() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Boss",
            "{1}{B}",
            "Legendary Creature — Villain",
            "",
            Some(("2", "2")),
        ),
        vanilla("Giant", "{3}{R}", "4", "4"),
    ]);
    // (the commander is the removal's pick, it is worth a removal card)
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        let boss = put(&mut g, 1, 1);
        let giant = put(&mut g, 1, 2);
        let (b, gi) = (g.idx(boss).unwrap(), g.idx(giant).unwrap());
        g.perms[b].commander = 1;
        g.tick += 1;
        let pick = choose_victims(&g, 0, &[b, gi], 1);
        (pick == vec![b], worth_removing(&g, 0, b))
    };
    assert_eq!(
        run(0),
        (false, true),
        "default: the 4/4; a commander is fair"
    );
    let kill = exp::KILL_COMMANDERS;
    assert_eq!(run(kill), (true, true), "the flag: the commander");
    assert_eq!(
        tuned_at("MSH_KILL_COMMANDERS", -3.0, || run(kill)),
        (false, false),
        "negative (SPARE_COMMANDERS): not the commander, nor worth a card"
    );
}

#[test]
fn chump_late_blocks_by_the_life_line() {
    let d = prep(&[
        vanilla("Scout", "{G}", "1", "1"),
        vanilla("Giant", "{5}{R}", "6", "6"),
    ]);
    // Seat 0 has a 1/1; P1 attacks with a 6/6; with `behind`, P2 has four more to come.
    let run = |flags: u32, life: i32, behind: bool| {
        let ds: Vec<&Prepared> = if behind {
            vec![&d, &d, &d]
        } else {
            vec![&d, &d]
        };
        let mut g = game(&ds, flags);
        put(&mut g, 0, 0);
        let giant = put(&mut g, 1, 1);
        if behind {
            for _ in 0..4 {
                put(&mut g, 2, 1);
            }
        }
        g.players[0].life = life;
        g.active = 1;
        !declare_blocks(&g, 0, &attack_on(&[giant], 0)).is_empty()
    };
    assert!(!run(0, 18, false), "default: 18 -> 12 with nothing behind");
    assert!(run(exp::CHUMP_LATE, 18, false), "the flag: 12 is under 15");
    assert!(run(0, 30, true), "default: 30 -> 24 with 24 power behind");
    assert!(!run(exp::CHUMP_LATE, 30, true), "the flag: 24 is over 15");
    assert!(
        tuned_at("MSH_CHUMP_LIFE", 10.0, || !run(exp::CHUMP_LATE, 18, false)),
        "MSH_CHUMP_LIFE=10: 12 is over the line"
    );
}

#[test]
fn land_tempo_plays_the_land_that_casts_a_spell_now() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Thicket",
            "",
            "Land",
            "This land enters tapped.\n{T}: Add {G} or {U}.",
            None,
        ),
        vanilla("Bear", "{1}{G}", "2", "2"),
        vanilla("Kraken", "{6}{U}", "7", "7"),
    ]);
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 1);
        g.players[0].hand = vec![0, 1, 2, 3];
        g.active = 0;
        choose_land(&g, 0)
    };
    assert_eq!(run(0), Some(1), "default: the tapped land with the blue");
    assert_eq!(run(exp::LAND_TEMPO), Some(0), "the flag: Forest, then Bear");
}

#[test]
fn counter_wipes_only_lets_small_spells_resolve() {
    let mut cards = vec![
        Card::basic_land("Island", 'U'),
        card(
            "Cancel",
            "{1}{U}{U}",
            "Instant",
            "Counter target spell.",
            None,
        ),
        card(
            "Wrath",
            "{2}{W}{W}",
            "Sorcery",
            "Destroy all creatures.",
            None,
        ),
    ];
    for n in 1..=9 {
        let (s, cost) = (n.to_string(), format!("{{{}}}{{G}}", n - 1));
        cards.push(vanilla(&format!("Beast {}", n), &cost, &s, &s));
    }
    let d = prep(&cards);
    // Seat 0 holds the counter (and two creatures); seat 1 casts card `idx`, as its
    // commander from the command zone with `cmd`.
    let counters = |flags: u32, idx: u16, cmd: bool| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        put(&mut g, 0, 9);
        put(&mut g, 0, 9);
        g.players[0].hand = vec![1];
        g.players[1].casts[1] = cmd as u8;
        g.active = 1;
        respond_to_spell(&mut g, 1, (1, idx), false)
    };
    let only = exp::COUNTER_WIPES_ONLY;
    let mv = |i: u16| d.cards[i as usize].mv;
    let beasts: Vec<u16> = (3..cards.len() as u16).collect();
    let small: Vec<u16> = beasts
        .iter()
        .copied()
        .filter(|&i| mv(i) < 6 && counters(0, i, false))
        .collect();
    assert!(!small.is_empty(), "default: counters a spell under 6 mana");
    assert!(
        small.iter().all(|&i| !counters(only, i, false)),
        "the flag: they resolve"
    );
    assert!(
        small.iter().all(|&i| counters(only, i, true)),
        "the flag: but not a commander"
    );
    assert!(
        beasts
            .iter()
            .filter(|&&i| mv(i) >= 6)
            .all(|&i| counters(0, i, false) && counters(only, i, false)),
        "six mana and up: countered either way"
    );
    assert!(
        counters(0, 2, false) && counters(only, 2, false),
        "a board wipe: countered either way"
    );
    assert!(
        tuned_at("MSH_COUNTER_MV", 3.0, || counters(only, small[0], false)),
        "MSH_COUNTER_MV=3"
    );
}

#[test]
fn x_size_plans_one_size_of_x() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Drain",
            "{X}{B}{B}",
            "Sorcery",
            "Each opponent loses X life. You gain life equal to the life lost this way.",
            None,
        ),
        vanilla("Rat", "{2}{B}", "2", "2"),
    ]);
    // Seven lands, the X spell and a three-drop: (life the opponent lost, Rat cast).
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 7);
        g.players[0].hand = vec![1, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        (30 - g.players[1].life, on_board(&g, 0, "Rat"))
    };
    assert_eq!(run(0), (2, true), "default: X=2 and the Rat");
    assert_eq!(run(exp::X_SIZE), (5, false), "the flag: all of it on X");
    assert_eq!(
        tuned_at("MSH_X_SHARE", 33.0, || run(exp::X_SIZE)),
        (1, true),
        "MSH_X_SHARE=33: a third"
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
fn reserve_ahead_keeps_the_last_creature_card() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        vanilla("Ogre", "{2}{R}", "3", "3"),
    ]);
    // `mine` Ogres against one; `n` Ogres in hand and the lands for them: cards left.
    let run = |flags: u32, mine: usize, n: usize| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3 * n);
        for _ in 0..mine {
            put(&mut g, 0, 1);
        }
        put(&mut g, 1, 1);
        g.players[0].hand = vec![1; n];
        g.active = 0;
        main_phase(&mut g, 0, true);
        g.players[0].hand.len()
    };
    assert_eq!(run(0, 3, 1), 0, "default: cast");
    assert_eq!(run(exp::RESERVE_AHEAD, 3, 1), 1, "the flag: kept back");
    assert_eq!(run(exp::RESERVE_AHEAD, 3, 2), 1, "of two, one is cast");
    assert_eq!(run(exp::RESERVE_AHEAD, 1, 1), 0, "not ahead: cast");
}

#[test]
fn duel_mode_drops_the_table_rules_heads_up() {
    let d = prep(&[
        vanilla("Giant", "{4}{G}", "5", "5"),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    // Round 6, a 5/5 against a Bear on each opponent: (attackers, removal discount).
    let run = |flags: u32, players: usize| {
        let ds: Vec<&Prepared> = vec![&d; players];
        let mut g = game(&ds, flags);
        put(&mut g, 0, 0);
        let mut bear = 0;
        for o in 1..players {
            bear = put(&mut g, o, 1);
        }
        g.round = 6;
        g.active = 0;
        let i = g.idx(bear).unwrap();
        (declare_attacks(&g, 0).len(), removal_discount(&g, 0, i))
    };
    assert_eq!(run(0, 2), (0, 0.75), "default: held in round 6, 0.75");
    assert_eq!(run(exp::DUEL_MODE, 2), (1, 1.0), "the flag: heads-up");
    assert_eq!(run(exp::DUEL_MODE, 3), (0, 0.75), "three players: as ever");
}

#[test]
fn enemy_of_enemy_spares_the_player_fighting_our_enemy() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        vanilla("Giant", "{3}{G}", "4", "4"),
        vanilla("Titan", "{6}{G}", "8", "8"),
    ]);
    // P1 leads (eight lands and a 4/4); P2 has the 8/8 and is looking at P1 too.
    let run = |flags: u32| {
        let mut g = game(&[&d, &d, &d], flags);
        lands(&mut g, 1, 8);
        let giant = put(&mut g, 1, 1);
        let titan = put(&mut g, 2, 2);
        assert_eq!((archenemy(&g, 0), archenemy(&g, 2)), (Some(1), Some(1)));
        let (gi, ti) = (g.idx(giant).unwrap(), g.idx(titan).unwrap());
        let mut wts = [1.0, 1.0];
        attack_bias(&g, 0, &[1, 2], &mut wts);
        (choose_victims(&g, 0, &[gi, ti], 1) == vec![ti], wts[1])
    };
    assert_eq!(run(0), (true, 1.0), "default: removal takes the 8/8");
    assert_eq!(
        run(exp::ENEMY_OF_ENEMY),
        (false, 0.6),
        "the flag: the leader's 4/4; P2 weighs 0.6x in attacks"
    );
}
