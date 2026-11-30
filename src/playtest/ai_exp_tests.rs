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
fn hit_leader_attacks_the_biggest_board() {
    let d = prep(&[
        vanilla("Ogre", "{2}{R}", "3", "3"),
        vanilla("Giant", "{3}{R}", "4", "4"),
    ]);
    let run = |flags: u32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 0);
        // P1 is nearly dead with nothing; P2 has the board (tapped: it can't block).
        g.players[1].life = 5;
        for _ in 0..2 {
            let id = put(&mut g, 2, 1);
            let i = g.idx(id).unwrap();
            g.perms[i].tapped = true;
        }
        let attacks = declare_attacks(&g, 0);
        assert_eq!(attacks.len(), 1, "the Ogre attacks: {:?}", attacks);
        attacks[0].1
    };
    assert_eq!(run(0), Def::Player(1), "default: the player at 5 life");
    assert_eq!(run(exp::HIT_LEADER), Def::Player(2), "the flag: the board");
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
    assert!(keeps(0, &two_drop) && keeps(0, &rock_only) && !keeps(0, &nothing));
    assert!(!keeps(exp::MULL_STRICT, &two_drop), "strict: no rock");
    assert!(
        !keeps(exp::MULL_STRICT, &rock_only),
        "strict: no early play"
    );
    assert!(keeps(exp::MULL_STRICT, &rock_and_drop), "strict: both");
    assert!(keeps(exp::MULL_STRICT, &[0, 0, 0, 1, 1, 1, 1]), "3 lands");
    assert!(keeps(exp::MULL_LOOSE, &nothing), "loose: any two-lander");
    assert!(!keeps(exp::MULL_LOOSE, &[0, 1, 1, 1, 1, 1, 1]), "1 land");
}

#[test]
fn block_flags_move_the_trade() {
    let d = prep(&[
        vanilla("Bear", "{1}{G}", "2", "2"),
        vanilla("Raider", "{2}{R}", "3", "2"),
    ]);
    // (the defender is seat 0: blocks with a Raider or a Bear against an attacking Bear)
    let run = |flags: u32, blocker: u16, life: i32| {
        let mut g = game(&[&d, &d], flags);
        let mine = put(&mut g, 0, blocker);
        let bear = put(&mut g, 1, 0);
        g.players[0].life = life;
        g.active = 1;
        let blocks = declare_blocks(&g, 0, &attack_on(&[bear], 0));
        assert!(blocks.is_empty() || blocks == vec![(mine, bear)]);
        !blocks.is_empty()
    };
    // A 3/2 for a 2/2: a point down.
    assert!(!run(0, 1, 30), "default: no trade down");
    assert!(run(exp::BLOCK_TRADE, 1, 30), "the flag trades a point down");
    // A 2/2 for a 2/2: even, and two damage saved.
    assert!(run(0, 0, 30), "default: the even trade");
    assert!(!run(exp::BLOCK_SHY, 0, 30), "shy: nothing of ours dies");
    assert!(run(exp::BLOCK_SHY, 0, 2), "shy: blocks to survive");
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
    assert_eq!(run(exp::BOLD_ATTACK, 12), 2, "bold: both attack");
}

#[test]
fn removal_flags_move_the_target_floor() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Slay",
            "{1}{B}{B}",
            "Sorcery",
            "Destroy target creature.",
            None,
        ),
        vanilla("Ogre", "{2}{R}", "3", "3"),
        vanilla("Giant", "{3}{R}", "4", "4"),
        vanilla("Titan", "{6}{R}", "8", "8"),
        card(
            "Idol",
            "{6}",
            "Artifact Creature — Golem",
            "Indestructible",
            Some(("8", "8")),
        ),
    ]);
    // The floor itself: a 3/3 and a 4/4 beside the table's biggest creature.
    let floor = |flags: u32, idx: u16| {
        let mut g = game(&[&d, &d], flags);
        let id = put(&mut g, 1, idx);
        put(&mut g, 1, 4);
        worth_removing(&g, 0, g.idx(id).unwrap())
    };
    assert!(!floor(0, 2) && floor(0, 3), "default: the 4/4, not the 3/3");
    assert!(floor(exp::REMOVAL_EAGER, 2), "eager: the 3/3 too");
    assert!(!floor(exp::REMOVAL_PICKY, 3), "picky: not the 4/4");
    // And the play: a 3/3 is all the spell can kill.
    let slays = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        g.players[0].hand = vec![1];
        let ogre = put(&mut g, 1, 2);
        put(&mut g, 1, 5);
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        g.idx(ogre).is_none()
    };
    assert!(!slays(0), "default: the removal waits for a better target");
    assert!(slays(exp::REMOVAL_EAGER), "eager: spent on the 3/3");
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
fn commander_first_casts_it_over_a_better_plan() {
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
    ]);
    let run = |flags: u32| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 4);
        g.players[0].command = vec![(1, 1)];
        g.players[0].hand = vec![2, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        (on_board(&g, 0, "Boss"), g.players[0].hand.len())
    };
    assert_eq!(run(0), (false, 0), "default: the two 3/3s for the mana");
    assert_eq!(
        run(exp::COMMANDER_FIRST),
        (true, 2),
        "the flag: the commander"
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
    assert!(
        run(exp::WIPE_SOONER, 2, 3),
        "sooner (own losses 2x): two for three, yes"
    );
    assert!(!run(0, 2, 3), "default (3x): two for three, no");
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
    assert!(run(exp::TAP_OUT, 3), "tap out: nothing is held up");
}

#[test]
fn focus_fire_keeps_the_second_attacker_off_another_player() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        vanilla("Giant", "{4}{G}", "5", "5"),
        vanilla("Scout", "{G}", "1", "1"),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    let run = |flags: u32| {
        let mut g = game(&[&d, &d, &d], flags);
        let giant = put(&mut g, 0, 1);
        let scout = put(&mut g, 0, 2);
        // P1 is ahead (lands) and has a Bear that eats the Scout; P2 is open.
        lands(&mut g, 1, 6);
        put(&mut g, 1, 3);
        let attacks = declare_attacks(&g, 0);
        assert!(
            attacks.contains(&(giant, Def::Player(1))),
            "the Giant goes at the leader: {:?}",
            attacks
        );
        attacks.iter().find(|x| x.0 == scout).map(|x| x.1)
    };
    assert_eq!(run(0), Some(Def::Player(2)), "default: the Scout pokes P2");
    assert_eq!(run(exp::FOCUS_FIRE), None, "the flag: it stays home");
}
