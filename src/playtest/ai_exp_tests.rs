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
        family: crate::playtest::new_family(),
        cards: cards.iter().map(compile).collect(),
        library: Vec::new(),
        commanders: Vec::new(),
        ai_flags: 0,
        ai_profile: 0,
    }
}

/// An empty game at 30 life in round 3 (no hands, nothing on the battlefield); seat 0
/// plays with `flags`, by the hand-written rules alone (they are what is tested here).
fn game<'a>(decks: &[&'a Prepared], flags: exp::Bits) -> Game<'a> {
    let rules = Rules {
        starting_life: 30,
        ..Rules::default()
    };
    let mut g = Game::new(decks, &rules, Rng::new(7));
    for p in g.players.iter_mut() {
        p.hand.clear();
        p.library = vec![0; 30].into();
        p.command.clear();
    }
    g.round = 3;
    g.players[0].ai_flags = flags | exp::LEARNED;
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

/// `exp::REMOVAL_LAST`: with mana for one of them, the bot plays its body and keeps the
/// removal; with mana for both it does both, and aims at the opponent likeliest to win.
#[test]
fn removal_comes_last_and_hits_the_leader() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Murder", "{1}{B}{B}", "Sorcery", "Destroy target creature.", None),
        card("Relic", "{3}", "Artifact", "{T}: Draw a card.", None),
        vanilla("Giant", "{4}{B}", "6", "6"),
        vanilla("Ogre", "{3}{B}", "5", "5"),
    ]);
    let play = |flags: exp::Bits, n: usize| {
        let mut g = game(&[&d, &d, &d], flags);
        lands(&mut g, 0, n);
        g.players[0].hand = vec![1, 2];
        // Seat 1 has the biggest creature; seat 2 is far ahead on everything else.
        let giant = put(&mut g, 1, 3);
        let ogres = [put(&mut g, 2, 4), put(&mut g, 2, 4), put(&mut g, 2, 4)];
        g.players[1].life = 5;
        main_phase(&mut g, 0, false);
        let relic = on_board(&g, 0, "Relic");
        let gone = |id: u32| g.idx(id).is_none();
        (relic, gone(giant), ogres.iter().any(|&o| gone(o)))
    };
    assert_eq!(play(0, 3), (true, false, false), "the Relic first");
    assert_eq!(play(0, 6), (true, false, true), "then the leader's Ogre");
    let old = play(exp::REMOVAL_LAST, 6);
    assert!(old.1 && !old.2, "the old rule: the biggest creature, whoever has it: {old:?}");
}

/// `exp::COUNTER_LETHAL`: a counterspell answers what would take the last of our life.
#[test]
fn a_counterspell_answers_a_lethal_spell() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card("Cancel", "{1}{U}{U}", "Instant", "Counter target spell.", None),
        card(
            "Drain All",
            "{X}{U}{U}",
            "Sorcery",
            "Each opponent loses X life. You gain life equal to the life lost this way.",
            None,
        ),
        card("Zap", "{U}", "Instant", "Zap deals 3 damage to any target.", None),
        card(
            "Charm",
            "{U}",
            "Instant",
            "Charm deals 3 damage to target player or planeswalker.",
            None,
        ),
    ]);
    // Did seat 0 use its counterspell against `spell` (with `x`) at these life totals?
    let countered = |flags: exp::Bits, spell: u16, x: Option<u16>, life: [i16; 3]| {
        let mut g = game(&[&d, &d, &d], flags);
        lands(&mut g, 0, 3);
        lands(&mut g, 1, 8);
        for (p, l) in life.iter().enumerate() {
            g.players[p].life = (*l).into();
        }
        g.active = 1;
        g.players[0].hand = vec![1];
        g.players[1].hand = vec![spell];
        assert!(g.cast(1, Src::Hand(0), CastOpts { x, ..Default::default() }));
        g.players[0].hand.is_empty()
    };
    let old = exp::COUNTER_LETHAL;
    assert!(countered(0, 2, Some(6), [6, 30, 30]), "exactly our last 6 life");
    assert!(!countered(old, 2, Some(6), [6, 30, 30]), "the old rule let it resolve");
    assert!(!countered(0, 2, Some(2), [6, 30, 30]), "not lethal");
    assert!(countered(0, 3, None, [3, 30, 30]), "burn aimed at us");
    assert!(countered(0, 4, None, [3, 30, 30]), "burn that can only hit a player");
    assert!(!countered(0, 3, None, [3, 30, 2]), "burn aimed at someone else");
}

#[test]
fn mulligan_flags_move_the_two_land_keep() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        vanilla("Big", "{6}{G}", "6", "6"),
        vanilla("Bear", "{1}{G}", "2", "2"),
        card("Rock", "{2}", "Artifact", "{T}: Add {C}.", None),
    ]);
    let keeps = |flags: exp::Bits, hand: &[u16]| {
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
    let run = |flags: exp::Bits, mine: usize, theirs: usize| {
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
fn thanos_cast(d: &Prepared, flags: exp::Bits, round: u32, recasts: u8) -> bool {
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

/// (Without `CREATURES_FIRST`, which adds as much to the creature.)
#[test]
fn draw_first_puts_card_draw_ahead() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card("Divination", "{2}{U}", "Sorcery", "Draw two cards.", None),
        vanilla("Brute", "{2}{U}", "6", "6"),
    ]);
    let run = |flags: exp::Bits, round: u32| {
        let mut g = game(&[&d, &d], flags | exp::CREATURES_FIRST);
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

/// Three mana for a 1/1 or for a sorcery the bot rates higher: the creature comes first;
/// with mana for both the plan holds both.
#[test]
fn creatures_come_before_other_spells() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card("Insight", "{2}{U}", "Sorcery", "Draw three cards.", None),
        vanilla("Squire", "{2}{U}", "1", "1"),
    ]);
    let run = |flags: exp::Bits, n: usize| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, n);
        g.players[0].hand = vec![1, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        (on_board(&g, 0, "Squire"), !g.players[0].hand.contains(&1))
    };
    assert_eq!(run(0, 3), (true, false), "default: the 1/1");
    assert_eq!(run(exp::CREATURES_FIRST, 3), (false, true), "the bit: the cards");
    assert_eq!(run(0, 6), (true, true), "mana for both: both");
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
    let run = |flags: exp::Bits, powered: bool, blocker: u16| {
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
fn lifelink_swing_goes_through_the_middle_rounds_hold() {
    let d = engine_deck();
    // Round 6: one 3/3, a 1/1 in the way that won't block.
    let run = |flags: exp::Bits, attacker: u16| {
        // The old rounds 5-10 hold this flag changes (RACE_HOLD, adopted, replaces it).
        let mut g = game(&[&d, &d, &d], flags | exp::RACE_HOLD);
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
    let run = |flags: exp::Bits, victim: bool| {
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
    // Five lands: the commander or the 12/12 (without `CREATURES_FIRST`, which adds as much to
    // the 12/12). True if the commander was cast.
    let run = |flags: exp::Bits, commander: u16, round: u32| {
        let mut g = game(&[&d, &d], flags | exp::CREATURES_FIRST);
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
fn powerup_rock_first_puts_the_rock_before_the_draw() {
    let d = engine_deck();
    // Thanos in the command zone, three lands, a rock and a draw spell in hand.
    let run = |flags: exp::Bits, in_command: bool| {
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

// ---- Phase 2 (2026-12-01): deck-specific candidates.

#[test]
fn finale_x_takes_the_draw_bonus_only_at_the_largest_x() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card("Finale", "{X}{U}{U}", "Sorcery", "Draw X cards.", None),
        vanilla("Brute", "{1}{U}", "5", "5"),
        card("Waste", "", "Land", "{T}: Add {C}.", None),
        card(
            "Room",
            "",
            "Land",
            "{T}: Add {C}.\n{1}, {T}: Add one mana of any color.",
            None,
        ),
    ]);
    // Five Islands, the X draw spell and a 2-mana 5/5; true if the 5/5 was cast too.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags | exp::DRAW_FIRST | exp::CREATURES_FIRST);
        lands(&mut g, 0, 5);
        g.players[0].hand = vec![1, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        on_board(&g, 0, "Brute")
    };
    assert!(run(0), "default: X = 1 and the 5/5, the bonus on both Xs");
    assert!(!run(exp::FINALE_X), "the flag: X = 3, the bonus only there");
    // One Island, three Wastes and Surveillance Room's filter: X = 3 can't get the second
    // {U} (the filter spends a Waste), X = 2 can.
    let xs = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        put(&mut g, 0, 0);
        for _ in 0..3 {
            put(&mut g, 0, 3);
        }
        put(&mut g, 0, 4);
        g.players[0].hand = vec![1];
        g.active = 0;
        let mut v: Vec<u16> = options(&g, 0, true)
            .iter()
            .filter_map(|o| match o.2 {
                Act::Cast(_, co) => co.x,
                _ => None,
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        xs(0),
        vec![1],
        "default: X = 3 unpayable, only X = 1 offered"
    );
    assert_eq!(xs(exp::FINALE_X), vec![1, 2], "the flag: X = 2 offered too");
}

#[test]
fn dig_depth_rates_a_dig_by_what_the_library_holds() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Seek",
            "{1}{G}",
            "Sorcery",
            "Look at the top four cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            None,
        ),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    // Two Forests and the dig in hand; true if it was cast.
    let run = |flags: exp::Bits, creatures: bool| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 2);
        if creatures {
            g.players[0].library = vec![2; 30].into();
        }
        g.players[0].hand = vec![1];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        !g.players[0].hand.contains(&1)
    };
    assert!(
        run(0, false),
        "default: a flat 1.0, cast into a library of lands"
    );
    assert!(!run(exp::DIG_DEPTH, false), "the flag: no creature to find");
    assert!(
        run(exp::DIG_DEPTH, true),
        "the flag: a creature is sure to be there"
    );
}

#[test]
fn sac_power_values_the_draw_by_the_fodder() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Altar",
            "{3}",
            "Artifact",
            "{1}, Sacrifice another creature: Draw cards equal to the sacrificed creature's power, then discard a card.",
            None,
        ),
        vanilla("Wall", "{B}", "0", "3"),
        vanilla("Rat", "{B}", "1", "1"),
    ]);
    // The altar, mana and one creature to feed it; true if it was fed.
    let run = |flags: exp::Bits, fodder: u16| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        put(&mut g, 0, 1);
        put(&mut g, 0, fodder);
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        !on_board(&g, 0, if fodder == 2 { "Wall" } else { "Rat" })
    };
    assert!(run(0, 2), "default: a typical amount, the 0/3 is fed");
    assert!(!run(exp::SAC_POWER, 2), "the flag: power 0 draws nothing");
    assert!(run(exp::SAC_POWER, 3), "the flag: the 1/1 draws a card");
}

#[test]
fn kick_choice_offers_the_unkicked_cast() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Kicky",
            "{1}{G}",
            "Creature — Beast",
            "Kicker {3}\nIf Kicky was kicked, it enters with two +1/+1 counters on it.",
            Some(("3", "3")),
        ),
        vanilla("Ogre", "{2}{G}", "3", "3"),
    ]);
    assert!(d.cards[1].kicker.is_some());
    // Five Forests, the kicker creature and a 3-mana 3/3; true if both were cast.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 5);
        g.players[0].hand = vec![1, 2];
        g.active = 0;
        main_phase(&mut g, 0, false);
        main_phase(&mut g, 0, true);
        on_board(&g, 0, "Kicky") && on_board(&g, 0, "Ogre")
    };
    assert!(!run(0), "default: kicked, only one of them");
    assert!(run(exp::KICK_CHOICE), "the flag: unkicked, and the 3/3");
}

#[test]
fn powerup_precombat_clears_the_blocker_before_combat() {
    let d = engine_deck();
    // Thanos in hand, six lands for him and his power-up, our 2/2 ready to attack, their
    // 8/8 (odd) in the way. True if the 8/8 is gone after the main phase before combat.
    let run = |flags: exp::Bits, attacker: bool| {
        let mut g = game(&[&d, &d], flags);
        for _ in 0..5 {
            put(&mut g, 0, 8);
        }
        put(&mut g, 0, 9);
        if attacker {
            put(&mut g, 0, 7);
        }
        put(&mut g, 1, 4);
        g.players[0].hand = vec![0];
        g.active = 0;
        main_phase(&mut g, 0, false);
        !on_board(&g, 1, "Titan")
    };
    assert!(!run(0, true), "default: Thanos waits for after combat");
    assert!(run(exp::POWERUP_PRECOMBAT, true), "the flag: before combat");
    assert!(
        !run(exp::POWERUP_PRECOMBAT, false),
        "the flag: no attacker, no hurry"
    );
}

#[test]
fn herald_safe_keeps_the_lifeline_home() {
    // exp::HERALD_SAFE (adopted: the bit turns it off): at 0 life or less, the creature whose
    // "you can't lose the game" keeps its controller in neither attacks nor blocks.
    let herald = card(
        "Herald of Eternal Dawn",
        "{4}{W}{W}{W}",
        "Creature — Angel",
        "Flying\nYou can't lose the game and your opponents can't win the game.",
        Some(("6", "6")),
    );
    let d = prep(&[vanilla("Plains", "", "0", "0"), herald]);
    for (flags, attacks) in [(0, false), (ai::exp::HERALD_SAFE, true)] {
        let mut g = game(&[&d, &d], flags);
        let h = put(&mut g, 0, 1);
        g.players[0].life = -5;
        g.players[1].life = 10;
        let att = ai::declare_attacks(&g, 0);
        assert_eq!(
            att.iter().any(|(id, _)| *id == h),
            attacks,
            "flags {}: Herald attacks = {}",
            flags,
            attacks
        );
    }
}

#[test]
fn protect_fit_uses_protection_only_where_it_helps() {
    // exp::PROTECT_FIT (adopted: the bit turns it off): indestructible answers "destroy", not
    // "exile".
    let resilience = card(
        "Divine Resilience",
        "{W}",
        "Instant",
        "Target creature you control gains indestructible until end of turn.",
        None,
    );
    let plains = card("Plains", "", "Basic Land — Plains", "{T}: Add {W}.", None);
    let d = prep(&[plains, resilience, vanilla("Big Beast", "{4}", "5", "5")]);
    for (flags, text, cast) in [
        (ai::exp::PROTECT_FIT, "exile target creature.", true),
        (0, "exile target creature.", false),
        (0, "destroy target creature.", true),
    ] {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 2);
        let beast = put(&mut g, 0, 2);
        g.players[0].hand.push(1);
        let done = ai::protect_from(&mut g, 0, beast, "", text);
        assert_eq!(done, cast, "flags {} against {:?}", flags, text);
    }
}

#[test]
fn animate_attached_keeps_the_armor_on() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        vanilla("Bear", "{1}{W}", "2", "2"),
        card(
            "Iron Man Armor",
            "{3}",
            "Artifact — Equipment",
            "When this Equipment enters, attach it to target creature you control.\nEquipped creature gets +2/+1 and has flying.\n{2}: If this Equipment isn't a creature, it becomes a 0/0 Construct Hero artifact creature with flying and \"This creature gets +1/+1 for each artifact you control\" until end of turn.\nEquip {2}",
            None,
        ),
    ]);
    // Our Bear wearing the Armor, four lands untapped, our main phase. True if the Armor
    // is still on the Bear afterwards.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 4);
        put(&mut g, 0, 1);
        let armor = put(&mut g, 0, 2);
        let i = g.idx(armor).unwrap();
        assert!(
            g.perms[i].attached.is_some(),
            "the Armor attaches on entering"
        );
        g.active = 0;
        main_phase(&mut g, 0, false);
        let i = g.idx(armor).unwrap();
        g.perms[i].attached.is_some() && !g.perms[i].is_creature()
    };
    assert!(run(0), "default (adopted): it stays on");
    assert!(
        !run(exp::ANIMATE_ATTACHED),
        "the bit (off): the Armor animates and falls off"
    );
    // The Armor already animated this turn, unattached, next to our Bear: equipping it now
    // pays {2} for nothing (an Equipment that is a creature can't be attached).
    let equips = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 4);
        lands(&mut g, 0, 2);
        let armor = put(&mut g, 0, 2);
        assert!(g.activate(0, armor, 2), "the animate ability");
        g.run_pending();
        put(&mut g, 0, 1);
        let i = g.idx(armor).unwrap();
        assert!(g.perms[i].is_creature() && g.perms[i].attached.is_none());
        g.active = 0;
        main_phase(&mut g, 0, false);
        g.players[0].equips_turn
    };
    assert_eq!(equips(0), 0, "default (adopted): no equip while a creature");
    assert!(
        equips(exp::ANIMATE_ATTACHED) > 0,
        "the bit (off): equips the animated Armor"
    );
}

#[test]
fn copy_legend_copies_what_adds_a_permanent() {
    let d = prep(&[
        card(
            "Extravagant Replication",
            "{4}{U}{U}",
            "Enchantment",
            "At the beginning of your upkeep, create a token that's a copy of another target nonland permanent you control.",
            None,
        ),
        card(
            "Big Legend",
            "{6}",
            "Legendary Creature — Dinosaur",
            "",
            Some(("8", "8")),
        ),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    // Our upkeep with the Replication, an 8/8 legend and a 2/2: how many Bears after it?
    let bears = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        put(&mut g, 0, 0);
        put(&mut g, 0, 1);
        put(&mut g, 0, 2);
        g.active = 0;
        g.phase_triggers(0, Phase::Upkeep);
        g.run_pending();
        g.sba();
        g.perms
            .iter()
            .filter(|x| x.ctrl == 0 && g.perm_name(x).starts_with("Bear"))
            .count()
    };
    assert_eq!(bears(0), 2, "default (adopted): copies the Bear");
    assert_eq!(
        bears(exp::COPY_LEGEND),
        1,
        "the bit (off): copies the legend (lost to the legend rule)"
    );
}

#[test]
fn act_pay_values_a_resolving_cost() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Way of the Deathbringer",
            "{2}{B}",
            "Legendary Enchantment",
            "When Way of the Deathbringer enters, empower Jace 5. (Put five loyalty counters on a Jace token you control. If you don't control one, first create a blue Jace planeswalker token with \"[-1]: Surveil 1\" and \"[-3]: Draw a card.\")\nPlaneswalkers you control have \"[-2]: You may sacrifice a creature. If you do, create a 4/4 green Beast creature token with trample.\"",
            None,
        ),
        vanilla("Big", "{6}{B}", "7", "7"),
    ]);
    // Way of the Deathbringer and its Jace (5), our 7/7 the only creature: what does the
    // Jace's loyalty end at after our main phase? (-2 for nothing leaves 3.)
    let loyalty = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        put(&mut g, 0, 2);
        put(&mut g, 0, 1);
        g.players[0].library = vec![0; 30].into();
        g.active = 0;
        main_phase(&mut g, 0, false);
        let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).expect("Jace");
        (
            jace.loyalty,
            g.perms
                .iter()
                .filter(|x| x.ctrl == 0 && x.is_creature())
                .count(),
        )
    };
    // Adopted (SIM_VERSION 15): the default plays it, the bit plays the old way.
    let (l0, c0) = loyalty(exp::ACT_PAY);
    let (l1, c1) = loyalty(0);
    assert_eq!((l0, c0), (3, 1), "the bit (old way): -2 paid, nothing sacrificed");
    assert_ne!(l1, 3, "default: the -2 isn't spent for nothing");
    assert_eq!(c1, 1, "default: the 7/7 stays");
}

#[test]
fn draw_engine_deck_counts_the_library() {
    let d = prep(&[card(
        "The Ten Rings",
        "{8}",
        "Legendary Artifact",
        "Your maximum hand size is ten.\nAt the beginning of your end step, if you have fewer than ten cards in hand, draw cards equal to the difference.",
        None,
    )]);
    // The Ten Rings' worth with 12 cards left in the library and with 40.
    let worth = |flags: exp::Bits, lib: usize| {
        let mut g = game(&[&d, &d], flags);
        g.players[0].library = vec![0; lib].into();
        g.players[0].hand = vec![0, 0, 0];
        spell_value(&g, 0, 0, false, false)
    };
    // Adopted (SIM_VERSION 15): the default plays it, the bit plays the old way.
    const OLD: exp::Bits = exp::DRAW_ENGINE_DECK;
    assert_eq!(
        worth(OLD, 12),
        worth(OLD, 40),
        "the bit (old way): the library isn't counted"
    );
    assert!(
        worth(0, 12) < worth(OLD, 12) - 5.0,
        "default: a thin library"
    );
    assert_eq!(worth(0, 40), worth(OLD, 40), "default: a deep one");
}

#[test]
fn cmdr_lethal_finds_the_kill_by_commander_damage() {
    // Adopted (SIM_VERSION 14): the default plays it, the bit turns it off.
    const ON: exp::Bits = 0;
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Warlord",
            "{5}{R}",
            "Legendary Creature — Giant",
            "Trample",
            Some(("8", "8")),
        ),
        vanilla("Sprat", "{G}", "1", "1"),
        vanilla("Brute", "{5}{R}", "8", "8"),
    ]);
    // Round 6 (the middle-rounds hold): our 8/8 commander has dealt P1 `dealt` damage; P1
    // (30 life) has a 1/1 to chump with, P2 is open at 20 life. Who is attacked.
    // Against the old rounds 5-10 hold (the bit of RACE_HOLD), which a kill gets past.
    let run_vs = |flags: exp::Bits, cmdr: u16, dealt: i32, chumps: usize| {
        let mut g = game(&[&d, &d, &d], flags | exp::RACE_HOLD);
        put_commander(&mut g, 0, cmdr);
        for _ in 0..chumps {
            put(&mut g, 1, 2);
        }
        g.players[1].cmd_damage[0][1] = dealt;
        g.players[2].life = 20;
        g.round = 6;
        g.active = 0;
        let mut why = Vec::new();
        let out = declare_attacks_why(&g, 0, Some(&mut why));
        (out.first().map(|x| x.1), why.join("\n"))
    };
    let run = |flags: exp::Bits, cmdr: u16, dealt: i32| run_vs(flags, cmdr, dealt, 1);
    let (def, why) = run(ON, 1, 14);
    assert_eq!(def, Some(Def::Player(1)), "7 tramples over the 1/1: 21\n{why}");
    assert!(why.contains("commander damage reaches 21"), "{why}");
    assert_ne!(run(exp::CMDR_LETHAL, 1, 14).0, Some(Def::Player(1)), "the bit: no kill seen");
    assert_ne!(run(ON, 1, 13).0, Some(Def::Player(1)), "13 + 7 is not 21");
    assert_ne!(
        run(ON, 3, 14).0,
        Some(Def::Player(1)),
        "no trample: the 1/1 chumps the commander"
    );
    // Two 1/1s can both block it: 6 gets through, 20 in all, no kill.
    let (def, why) = run_vs(ON, 1, 14, 2);
    assert!(!why.contains("commander damage reaches 21"), "{why}");
    assert_ne!(def, Some(Def::Player(1)), "a double block soaks 2: 20");
    assert_eq!(
        run_vs(ON, 1, 15, 2).0,
        Some(Def::Player(1)),
        "15 dealt: 6 past the double block is 21"
    );
}

#[test]
fn danger_weighted_counts_an_opponent_by_who_it_would_attack() {
    let d = engine_deck();
    // P1 attacks us (P0) with a 3/3; P2, with a 12/12, acts before our next turn. `lead`
    // has two more 12/12s (untapped only for us), so P2 would rather hurt that player.
    // What P2's power counts for, and whether our 2/2 chumps the 3/3 at `life`.
    let run = |flags: exp::Bits, lead: Option<usize>, life: i32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 7);
        let ogre = put(&mut g, 1, 5);
        put(&mut g, 2, 6);
        if let Some(p) = lead {
            for _ in 0..2 {
                let id = put(&mut g, p, 6);
                let i = g.idx(id).unwrap();
                g.perms[i].tapped = p != 0;
            }
        }
        g.players[0].life = life;
        g.active = 1;
        let at = vec![Attack {
            attacker: ogre,
            def: Def::Player(0),
            blockers: vec![],
            blocked: false,
        }];
        (danger_before_turn(&g, 0, 1), declare_blocks(&g, 0, &at).len())
    };
    assert_eq!(run(0, None, 30).0, 9, "default: four fifths of 12");
    assert_eq!(run(0, Some(1), 30).0, 9, "default: whoever P2 would rather hit");
    let even = run(exp::DANGER_WEIGHTED, None, 30).0;
    let other = run(exp::DANGER_WEIGHTED, Some(1), 30).0;
    let us = run(exp::DANGER_WEIGHTED, Some(0), 30).0;
    assert!(other < even && even < us, "{other} {even} {us}");
    assert!(us <= 12, "never more than all of it");
    // A life total where the default chumps to stay out of P2's reach and the weighted
    // danger (P2 wants P1) doesn't.
    let flips: Vec<i32> = (4..=20)
        .filter(|&l| run(0, Some(1), l).1 == 1 && run(exp::DANGER_WEIGHTED, Some(1), l).1 == 0)
        .collect();
    assert!(!flips.is_empty(), "the flag changes a block");
}

#[test]
fn race_hold_asks_about_the_race_not_the_round() {
    let d = engine_deck();
    // One attacker of ours, a 1/1 of P1's that could block it, and P2's creature (if any)
    // that could hit us back while ours is tapped.
    let run_at = |flags: exp::Bits, round: u32, attacker: u16, threat: Option<u16>, p1_life: i32| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, attacker);
        put(&mut g, 1, 16);
        g.players[1].life = p1_life;
        if let Some(t) = threat {
            put(&mut g, 2, t);
        }
        g.round = round;
        g.active = 0;
        declare_attacks(&g, 0).len()
    };
    let run = |flags: exp::Bits, round: u32, attacker: u16, threat: Option<u16>| {
        run_at(flags, round, attacker, threat, 30)
    };
    // Adopted (SIM_VERSION 14): the default plays it; the bit plays the old rounds 5-10 hold.
    let f = 0;
    let old = exp::RACE_HOLD;
    // A 3/3 with a 7/7 waiting: tapping it exposes us for a chip.
    assert_eq!(run(old, 3, 5, Some(14)), 1, "old hold: no hold in round 3");
    assert_eq!(run(f, 3, 5, Some(14)), 0, "race: held in any round");
    assert_eq!(run(f, 12, 5, Some(14)), 0, "race: and late");
    // The defender at 6 life: the attack takes far more of its life than it risks of ours.
    assert_eq!(run_at(old, 6, 5, None, 6), 0, "old hold: held in round 6");
    assert_eq!(
        run_at(f, 6, 5, None, 6),
        1,
        "race: we win it, the attack goes"
    );
    // A 3/3 lifelink gains more than the 7/7 is expected to deal us.
    assert_eq!(
        run(old, 6, 15, Some(14)),
        0,
        "old hold: lifelink held (no power-up deck)"
    );
    assert_eq!(
        run(f, 6, 15, Some(14)),
        1,
        "race: the life gained covers it"
    );
    assert_eq!(
        run(f | exp::NO_HOLD_MID, 3, 5, Some(14)),
        1,
        "no hold at all"
    );
}

#[test]
fn win_score_v2_reads_the_refitted_predictor() {
    let d = engine_deck();
    // P1 has two mana rocks and two cards more in hand, P2 a 12/12 and 8 more life: who
    // seat 0 wants to hurt more.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 1, 11);
        put(&mut g, 1, 11);
        g.players[1].hand = vec![4, 4];
        put(&mut g, 2, 6);
        g.players[2].life = 38;
        (weight(&g, 0, 1), weight(&g, 0, 2))
    };
    // (WIN_REFIT is adopted: its bit turns it off, back to the old fit.)
    let (w1, w2) = run(exp::WIN_REFIT);
    assert!(w2 > w1, "old fit: life and power lead ({w1} {w2})");
    let (v1, v2) = run(exp::WIN_SCORE_V2);
    assert!(v1 > v2, "refit: mana and cards lead ({v1} {v2})");
}

#[test]
fn win_refit_rates_life_lower() {
    let d = engine_deck();
    // P1 at 40 life, P2 at 20 and three cards more in hand: the old fit singles out the
    // healthy player, the refit (life 0.007 a point, not 0.089) leans to the cards.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d, &d], flags);
        g.players[1].life = 40;
        g.players[2].life = 20;
        g.players[1].hand = vec![4];
        g.players[2].hand = vec![4, 4, 4, 4];
        (weight(&g, 0, 1), weight(&g, 0, 2))
    };
    // (Adopted at SIM 25: on by default, its bit turns it off.)
    let (w1, w2) = run(exp::WIN_REFIT);
    assert!(w1 > w2, "old fit: the healthy player leads ({w1} {w2})");
    let (r1, r2) = run(0);
    assert!(r2 > r1, "refit: three cards outweigh 20 life ({r1} {r2})");
}

#[test]
fn deck_profile_flips_a_rule_for_that_deck_only() {
    fn refs(v: &[String]) -> Vec<&str> {
        v.iter().map(String::as_str).collect()
    }
    let names = |text: &str| -> Vec<String> {
        let mut in_deck = false;
        let mut v = Vec::new();
        for l in text.lines().map(str::trim) {
            if l == "Deck" {
                in_deck = true;
            } else if in_deck {
                if let Some((_, n)) = l.split_once(' ') {
                    v.push(n.to_string());
                }
            }
        }
        v
    };
    let s5 = names(include_str!(
        "../../league_data/decks/Brom - Thanos Session 5 (tested).txt"
    ));
    let s6 = names(include_str!(
        "../../league_data/decks/Brom - Thanos Session 6 singleton (tested).txt"
    ));
    let t = "Thanos, the Mad Titan";
    assert_eq!(
        deck_profile(t, &refs(&s5)),
        exp::WIN_SCORE_V2,
        "Session 5 list"
    );
    assert_eq!(
        deck_profile(t, &refs(&s6)),
        exp::WIN_SCORE_V2,
        "Session 6 list"
    );
    assert_eq!(
        deck_profile("Smaug, Wicked Worm", &refs(&s5)),
        0,
        "another commander"
    );
    // The peer field's Thanos list: same commander, another deck.
    let peer = include_str!("../../data/peer_field.txt")
        .split("===")
        .find(|d| d.contains("1 Thanos, the Mad Titan\n\nDeck"))
        .expect("peer Thanos");
    assert_eq!(
        deck_profile(t, &refs(&names(peer))),
        0,
        "the peer field's Thanos"
    );
    // A close variant (eight cards swapped) keeps it.
    let mut variant = s5.clone();
    for (i, c) in variant.iter_mut().take(8).enumerate() {
        *c = format!("Swap {i}");
    }
    assert_eq!(
        deck_profile(t, &refs(&variant)),
        exp::WIN_SCORE_V2,
        "a close variant"
    );
    let mut thanos = engine_deck();
    thanos.ai_profile = deck_profile(t, &refs(&s5));
    let other = engine_deck();
    // Seat 0 plays the Thanos list, seat 1 another deck; both seats get the same flags.
    let on = |flags: exp::Bits, seat: usize| {
        let mut g = game(&[&thanos, &other, &other], flags);
        g.players[1].ai_flags = flags;
        exp_on(&g, seat, exp::WIN_SCORE_V2)
    };
    assert!(!on(0, 0), "off by default: the deck's settings wait for the switch");
    assert!(on(exp::DECK_PROFILE, 0), "the switch: the Thanos seat reads the refit");
    assert!(!on(exp::DECK_PROFILE, 1), "and no other seat does");
    assert!(on(exp::WIN_SCORE_V2, 1), "the rule's own flag still turns it on anywhere");
    assert!(
        !on(exp::DECK_PROFILE | exp::WIN_SCORE_V2, 0),
        "a flag flips: on a deck that has the rule it turns it off (on against off)"
    );
}

#[test]
fn help_target_fits_keeps_a_creature_shield_off_an_artifact() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Shield",
            "{1}{W}",
            "Instant",
            "Put a +1/+1 counter on target creature. It gains lifelink and indestructible until end of turn.",
            None,
        ),
        card(
            "Bow",
            "{4}",
            "Legendary Artifact",
            "Creatures you control get +2/+2 and have flying.",
            None,
        ),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    // P1's Murder-like spell targets something of P0's; P0 holds the Shield and two Plains.
    // P1 has a creature, P0 has none unless `bear`.
    let run = |flags: exp::Bits, target_bow: bool, bear: bool| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 0);
        put(&mut g, 0, 0);
        let bow = put(&mut g, 0, 2);
        let mine = bear.then(|| put(&mut g, 0, 3));
        put(&mut g, 1, 3);
        g.players[0].hand = vec![1];
        let id = if target_bow { bow } else { mine.unwrap() };
        let cast = protect_from(&mut g, 0, id, "", "destroy target permanent.");
        (cast, g.players[0].hand.is_empty())
    };
    let f = exp::HELP_TARGET_FITS;
    // (Adopted at SIM 16: on by default, the bit plays the old way.)
    assert_eq!(run(f, true, false), (true, true), "the bit: cast for the Bow, aimed elsewhere");
    assert_eq!(run(0, true, false), (false, false), "default: kept, it can't target the Bow");
    assert_eq!(run(0, true, true), (false, false), "nor for the Bow with a Bear of ours");
    assert_eq!(run(0, false, true), (true, true), "the Bear itself: cast");
}

#[test]
fn destroy_needs_victim_keeps_murder_with_only_indestructible_targets() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Murder", "{1}{B}{B}", "Instant", "Destroy target creature.", None),
        card("Wall", "{2}", "Creature — Wall", "Indestructible", Some(("0", "4"))),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    // P1 has an indestructible Wall, and a Bear when `bear`; P0 holds Murder with mana.
    let run = |flags: exp::Bits, bear: bool| {
        let mut g = game(&[&d, &d, &d], flags);
        for _ in 0..3 {
            put(&mut g, 0, 0);
        }
        put(&mut g, 1, 2);
        if bear {
            put(&mut g, 1, 3);
        }
        g.players[0].hand = vec![1];
        do_act(&mut g, 0, Act::Cast(Src::Hand(0), CastOpts::default()))
    };
    let f = exp::DESTROY_NEEDS_VICTIM;
    // (Adopted at SIM 16: on by default, the bit plays the old way.)
    assert!(run(f, false), "the bit: cast at the Wall, it does nothing");
    assert!(!run(0, false), "default: kept");
    assert!(run(0, true), "a Bear to destroy: cast");
}

#[test]
fn destroy_needs_victim_holds_at_instant_speed_too() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Murder", "{1}{B}{B}", "Instant", "Destroy target creature.", None),
        card("Wall", "{2}", "Creature — Wall", "Indestructible", Some(("0", "4"))),
    ]);
    // P0's end-of-turn play and its removal on an attacker, with only the Wall to aim at.
    let eot = |flags: exp::Bits| {
        let mut g = game(&[&d, &d, &d], flags);
        for _ in 0..3 {
            put(&mut g, 0, 0);
        }
        put(&mut g, 1, 2);
        g.players[0].hand = vec![1];
        end_of_turn(&mut g, 0, false);
        g.players[0].hand.len()
    };
    let instant = |flags: exp::Bits| {
        let mut g = game(&[&d, &d, &d], flags);
        for _ in 0..3 {
            put(&mut g, 0, 0);
        }
        put(&mut g, 1, 2);
        g.players[0].hand = vec![1];
        cast_instant(&mut g, 0, 0, None, "test")
    };
    let f = exp::DESTROY_NEEDS_VICTIM;
    assert!(instant(f), "the bit: cast at the Wall");
    assert!(!instant(0), "default: kept at instant speed");
    assert_eq!(eot(0), 1, "default: kept at end of turn");
}

#[test]
fn spoken_for_keeps_two_stacked_kills_off_one_creature() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Tower",
            "{3}{B}",
            "Enchantment",
            "Whenever a land you control enters, destroy target creature an opponent controls.",
            None,
        ),
        vanilla("Brute", "{5}{R}", "8", "8"),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    // Two Towers of P0's: one land, two triggers on the stack at once. P1 has a Brute and
    // a Bear. How many of P1's creatures are left.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        put(&mut g, 0, 1);
        put(&mut g, 0, 1);
        put(&mut g, 1, 2);
        put(&mut g, 1, 3);
        put(&mut g, 0, 0);
        g.perms.iter().filter(|x| x.ctrl == 1 && x.is_creature()).count()
    };
    // (Adopted at SIM 16: on by default, the bit plays the old way.)
    assert_eq!(run(exp::SPOKEN_FOR), 1, "the bit: both aim at the Brute, the Bear lives");
    assert_eq!(run(0), 0, "default, spoken for: the second takes the Bear");
}

#[test]
fn may_draw_x_refuses_one_card_for_two() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Uncover the Moon-Letters",
            "{3}{U}",
            "Enchantment",
            "Whenever you cast a noncreature spell, you may draw X cards, where X is the amount of mana spent to cast that spell. If you do, discard two cards.",
            None,
        ),
        card("Peek", "{U}", "Instant", "Scry 1.", None),
        vanilla("Big", "{4}{U}", "5", "5"),
    ]);
    // Uncover the Moon-Letters out, a one-mana spell cast with two good cards in hand: how
    // many cards are in the graveyard afterwards (the spell, plus two if the draw is taken)?
    let yard = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 2);
        put(&mut g, 0, 1);
        g.players[0].library = vec![3; 30].into();
        g.players[0].hand = vec![2, 3, 3];
        g.active = 0;
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        g.players[0].graveyard.len()
    };
    // Adopted (SIM_VERSION 15): the default plays it, the bit plays the old way.
    assert_eq!(yard(exp::MAY_DRAW_X), 3, "the bit (old way): one card drawn, two discarded");
    assert_eq!(yard(0), 1, "default: not for one card");
}

#[test]
fn wheel_hand_keeps_a_castable_hand() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Balin, Loremaster",
            "{3}{R}{R}",
            "Legendary Creature — Dwarf Bard",
            "Storied (If you control three or more artifacts, legendaries, and/or Sagas, you have an enduring story for the rest of the game.)\nWhenever Balin or another Dwarf you control enters, you may discard your hand. Draw X cards, where X is the number of cards discarded this way. If you have an enduring story, Balin deals X damage to each opponent.",
            Some(("4", "4")),
        ),
        vanilla("Bear", "{1}{R}", "2", "2"),
        vanilla("Giant", "{7}{R}{R}", "9", "9"),
    ]);
    // Balin enters with five lands out: is the hand (card index `held`, three copies) wheeled?
    let wheeled = |flags: exp::Bits, held: u16| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 5);
        g.players[0].library = vec![0; 30].into();
        g.players[0].hand = vec![held; 3];
        put(&mut g, 0, 1);
        !g.players[0].graveyard.is_empty()
    };
    // Adopted (SIM_VERSION 15): the default plays it, the bit plays the old way.
    assert!(wheeled(exp::WHEEL_HAND, 2), "the bit (old way): three castable Bears wheeled away");
    assert!(!wheeled(0, 2), "default: a castable hand is kept");
    assert!(wheeled(0, 3), "default: nine-drops go back for new cards");
}

#[test]
fn copy_next_cast_needs_a_spell_to_copy() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Way of the Cryomancer",
            "{2}{U}",
            "Legendary Enchantment",
            "When Way of the Cryomancer enters, empower Jace 5. (Put five loyalty counters on a Jace token you control. If you don't control one, first create a blue Jace planeswalker token with \"[-1]: Surveil 1\" and \"[-3]: Draw a card.\")\nPlaneswalkers you control have \"[-3]: When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy.\"",
            None,
        ),
        vanilla("Big", "{5}{U}", "6", "6"),
    ]);
    // Way of the Cryomancer and its Jace (5), our 6/6 out, no instant or sorcery in hand:
    // after our main phase, was the -3 "copy the next spell" spent (loyalty 2, nothing drawn)?
    let wasted = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        lands(&mut g, 0, 3);
        put(&mut g, 0, 2);
        put(&mut g, 0, 1);
        g.players[0].library = vec![0; 30].into();
        g.active = 0;
        main_phase(&mut g, 0, false);
        let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).expect("Jace");
        jace.loyalty == 2 && g.players[0].library.len() == 30
    };
    // Adopted (SIM_VERSION 15): the default plays it, the bit plays the old way.
    assert!(wasted(exp::COPY_NEXT_CAST), "the bit (old way): -3 for a copy of nothing");
    assert!(!wasted(0), "default: not without a spell to copy");
}

#[test]
fn stack_protect_answers_removal_on_the_stack() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card("Murder", "{W}", "Instant", "Destroy target creature.", None),
        card(
            "Shield",
            "{W}",
            "Instant",
            "Target creature you control gains hexproof and indestructible until end of turn.",
            None,
        ),
        vanilla("Bear", "{4}{G}{G}", "6", "6"),
    ]);
    // P0 has a Bear, a Plains and the Shield; P1 casts Murder at the Bear.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 0);
        put(&mut g, 0, 3);
        g.players[0].hand = vec![2];
        for _ in 0..3 {
            put(&mut g, 1, 0);
        }
        g.players[1].hand = vec![1];
        g.active = 1;
        let bear = g.perms.iter().find(|x| x.ctrl == 0 && x.is_creature()).unwrap().id;
        g.focus = Some(bear);
        assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        let alive = g.idx(bear).is_some();
        let shield_used = g.players[0].hand.is_empty();
        (alive, shield_used, g.ext.unresolved.len())
    };
    let (a0, s0, u0) = run(0);
    let (a1, s1, u1) = run(exp::STACK_PROTECT);
    assert!(a0 && s0, "default: protected inside the resolution");
    assert!(a1 && s1, "the flag: protected in response");
    assert_eq!(u0, 0, "default: Murder resolves (its target protected as it does)");
    assert_eq!(u1, 1, "the flag: Murder's only target is hexproof when it would resolve");
}

#[test]
fn stack_removal_response_kills_the_creature_a_pump_aims_at() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card("Murder", "{W}", "Instant", "Destroy target creature.", None),
        card(
            "Growth",
            "{W}",
            "Instant",
            "Put a +1/+1 counter on target creature you control.",
            None,
        ),
        vanilla("Giant", "{4}{G}{G}", "6", "6"),
    ]);
    // P1 has a Giant and pumps it; P0 holds Murder with a Plains.
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d, &d], flags);
        put(&mut g, 0, 0);
        g.players[0].hand = vec![1];
        put(&mut g, 1, 0);
        put(&mut g, 1, 3);
        g.players[1].hand = vec![2];
        g.active = 1;
        let giant = g.perms.iter().find(|x| x.ctrl == 1 && x.is_creature()).unwrap().id;
        g.focus = Some(giant);
        assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        (g.idx(giant).is_some(), g.ext.unresolved.len())
    };
    assert_eq!(run(0), (true, 0), "default: the Giant is pumped and lives");
    assert_eq!(
        run(exp::STACK_REMOVAL_RESPONSE),
        (false, 1),
        "the flag: Murder in response, the pump has no target"
    );
}

fn mountain_king() -> Card {
    card(
        "Mountain-king",
        "{2}{W}",
        "Enchantment",
        "When this enchantment enters, for each opponent, exile up to one target nonland permanent that player controls until this enchantment leaves the battlefield.",
        None,
    )
}

/// `exp::WARD_WORTH`, mana: P0 has 4 lands and each opponent a 5/5 with ward {3}. Each ward
/// alone is payable, so by default both are targeted, the second ward goes unpaid and the
/// whole trigger is countered (CR 702.21a): nothing is exiled. With the flag the first
/// ward's 3 mana counts against the second, so only one is targeted, and it is exiled.
#[test]
fn ward_worth_counts_the_mana_of_wards_already_chosen() {
    let d0 = prep(&[Card::basic_land("Plains", 'W'), mountain_king()]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "Ward {3}", Some(("5", "5")))]);
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d0, &d1, &d1], flags);
        lands(&mut g, 0, 4);
        let a = put(&mut g, 1, 0);
        let b = put(&mut g, 2, 0);
        g.log = Some(Vec::new());
        put(&mut g, 0, 1);
        let gone = [a, b].iter().filter(|&&id| g.idx(id).is_none()).count();
        (gone, g.log.take().unwrap())
    };
    let (gone, log) = run(0);
    assert_eq!(gone, 0, "{log:#?}");
    let (gone, log) = run(exp::WARD_WORTH);
    assert_eq!(gone, 1, "{log:#?}");
}

/// `exp::WARD_WORTH`, life: at 13 life, a 1/1 whose ward is "pay 7 life" isn't worth
/// exiling. By default P0 pays the 7 life; with the flag it takes no target.
#[test]
fn ward_worth_skips_a_target_not_worth_its_ward() {
    let d0 = prep(&[Card::basic_land("Plains", 'W'), mountain_king()]);
    let d1 = prep(&[card("Imp", "{B}", "Creature — Imp", "Ward—Pay 7 life.", Some(("1", "1")))]);
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d0, &d1], flags);
        let imp = put(&mut g, 1, 0);
        g.players[0].life = 13;
        g.log = Some(Vec::new());
        put(&mut g, 0, 1);
        (g.idx(imp).is_none(), g.players[0].life, g.log.take().unwrap())
    };
    let (gone, life, log) = run(0);
    assert!(gone && life == 6, "{log:#?}");
    let (gone, life, log) = run(exp::WARD_WORTH);
    assert!(!gone && life == 13, "{log:#?}");
}

/// `exp::FREE_HELD` (adopted): P1 has a 4/4 Ogre and a Binding (mana value 4) that holds
/// P0's Giant exiled until it leaves. P0 casts a "choose one" spell: exile a creature with
/// toughness 4 or greater, or an enchantment with mana value 4 or greater. The bot counts
/// the Giant that comes back and exiles the Binding; with the bit (the old way) it rates the
/// Binding on its own (an enchantment that does nothing) and exiles the Ogre.
#[test]
fn free_held_removes_the_permanent_that_holds_our_card() {
    let d0 = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Justice",
            "{1}{W}",
            "Instant",
            "Choose one —\n• Exile target creature with toughness 4 or greater.\n• Exile target enchantment with mana value 4 or greater.",
            None,
        ),
        vanilla("Giant", "{4}{G}{G}", "6", "6"),
    ]);
    let mut d0 = d0;
    d0.cards[2].value = 6.0;
    let d1 = prep(&[
        vanilla("Ogre", "{3}{R}", "4", "4"),
        card("Binding", "{3}{W}", "Enchantment", "Flash", None),
    ]);
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d0, &d1], flags);
        lands(&mut g, 0, 2);
        let ogre = put(&mut g, 1, 0);
        let binding = put(&mut g, 1, 1);
        let i = g.idx(binding).unwrap();
        g.perms[i].holding.push((0, (0, 2)));
        g.players[0].hand = vec![1];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g.run_pending();
        (g.idx(ogre).is_none(), g.idx(binding).is_none(), g.log.take().unwrap())
    };
    let (ogre, binding, log) = run(0);
    assert!(!ogre && binding, "default (adopted): the Binding: {log:#?}");
    let (ogre, binding, log) = run(exp::FREE_HELD);
    assert!(ogre && !binding, "the bit, the old way: the Ogre: {log:#?}");
}

#[test]
fn cmdr_block_blocks_the_commander_about_to_kill() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Warlord",
            "{5}{R}",
            "Legendary Creature — Giant",
            "",
            Some(("8", "8")),
        ),
        vanilla("Bear", "{1}{G}", "4", "4"),
        vanilla("Cub", "{2}{G}", "3", "3"),
    ]);
    // P0 at 30 life with a 4/4; P1 attacks with a 3/3 and its 8/8 commander, which has
    // dealt `dealt` commander damage already. Whether P0's block goes on the commander.
    let run = |flags: exp::Bits, dealt: i32| {
        let mut g = game(&[&d, &d], flags);
        put(&mut g, 0, 2);
        let w = put_commander(&mut g, 1, 1);
        let c = put(&mut g, 1, 3);
        g.players[0].cmd_damage[1][1] = dealt;
        g.active = 1;
        let at = [w, c].map(|a| Attack {
            attacker: a,
            def: Def::Player(0),
            blockers: vec![],
            blocked: false,
        });
        declare_blocks(&g, 0, &at)
            .iter()
            .any(|b| b.1 == w || b.0 == w)
    };
    // (Adopted at SIM 26: on by default, its bit turns it off.)
    assert!(!run(exp::CMDR_BLOCK, 14), "old play: 30 life, the 4/4 eats the 3/3");
    assert!(run(0, 14), "14 + 8 is lethal commander damage: chump it");
    assert!(!run(0, 12), "12 + 8 is not 21");
}

#[test]
fn copy_aura_host_overwrites_the_cheapest_creature() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Secret Invasion",
            "{1}{U}{U}",
            "Enchantment — Aura",
            "Enchant creature you control\nWhen this Aura enters, exile up to one target creature other than enchanted creature until this Aura leaves the battlefield. Enchanted creature becomes a copy of that creature until this Aura leaves the battlefield.\nEnchanted creature has ward {2}.",
            None,
        ),
        vanilla("Kraken", "{5}{U}{U}", "9", "9"),
        vanilla("Sprat", "{U}", "1", "1"),
    ]);
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        put(&mut g, 0, 2);
        put(&mut g, 0, 3);
        let host = aura_target(&g, 0, (0, 1)).unwrap();
        g.perm_name(&g.perms[host]).to_string()
    };
    // (Adopted at SIM 26: on by default, its bit turns it off.)
    assert_eq!(run(exp::COPY_AURA_HOST), "Kraken", "old play: the best friend");
    assert_eq!(
        run(0),
        "Sprat",
        "the host's body is thrown away"
    );
}

#[test]
fn chump_open_races_past_a_chump_blocker() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bird", "{4}{U}", "Creature — Bird", "Flying", Some(("5", "5"))),
        card("Sentry", "{3}{G}", "Creature — Spider", "Reach", Some(("4", "4"))),
    ]);
    // Our 5/5 flier against three players with a 4/4 reach each: a block only chumps.
    // (`life`: theirs.)
    let run = |flags: exp::Bits, life: i32| {
        let mut g = game(&[&d, &d, &d, &d], flags);
        put(&mut g, 0, 1);
        for p in 1..4 {
            put(&mut g, p, 2);
            g.players[p].life = life;
        }
        g.players[0].life = 60;
        g.active = 0;
        declare_attacks(&g, 0).len()
    };
    // We're at 60, they're at 12: the race counts the 5 as half (2.5 of 12) by default.
    // (Adopted at SIM 28: the bit now turns the rule off.)
    assert_eq!(run(0, 12), 1, "a chump blocker doesn't halve the race");
    assert_eq!(run(exp::CHUMP_OPEN, 12), 0, "off: half its damage, it stays home");
    assert_eq!(run(0, 30), 0, "5 of 30 still loses the race");
}

#[test]
fn pw_keep_keeps_the_planeswalker_alive() {
    let d = prep(&[
        Card::basic_land("Island", 'U'),
        card(
            "Sage",
            "{3}{U}",
            "Legendary Planeswalker — Sage",
            "[+1]: Draw a card.\n[−2]: Draw three cards.",
            None,
        ),
    ]);
    // Our planeswalker at `loyalty`: does the bot take the minus ability?
    let run = |flags: exp::Bits, loyalty: i16| {
        let mut g = game(&[&d, &d], flags);
        let id = put(&mut g, 0, 1);
        let i = g.idx(id).unwrap();
        g.perms[i].loyalty = loyalty;
        g.active = 0;
        let minus: Vec<usize> = g
            .activatable(&g.perms[i])
            .into_iter()
            .filter(|(_, a)| matches!(a.trig, Trig::Loyalty(n) if n < 0))
            .map(|(k, _)| k)
            .collect();
        options(&g, 0, false)
            .iter()
            .any(|(_, _, a)| matches!(a, Act::Activate(x, k) if *x == id && minus.contains(k)))
    };
    // (Adopted at SIM 30: the bit now turns the rule off.)
    assert!(!run(0, 2), "dying costs the planeswalker: +1 instead");
    assert!(run(exp::PW_KEEP, 2), "off: the -2 kills it for three cards");
    assert!(run(0, 5), "at 5 the -2 leaves it alive");
}

#[test]
fn etb_payable_blinks_what_does_something_with_no_mana_open() {
    // The Mind Stone's end-step blink with no mana open (Brom's Play tab game, 15 Dec): Lich's
    // Relic's "you may pay {2}. When you do, for each opponent, destroy ..." does nothing, so
    // Stony-Voiced Goblins (each opponent discards) is the blink. With mana open, the Relic.
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
    let cards: Vec<Card> = ["Swamp", "Lich's Relic", "Stony-Voiced Goblins", "Vampire Nighthawk"]
        .iter()
        .map(|n| db.get(n).unwrap().clone())
        .collect();
    let d = prep(&cards);
    let nonland = 0xFFFF & !T_LAND;
    let pick = |flags: exp::Bits, open: usize| {
        let mut g = game(&[&d, &d, &d, &d], flags);
        for p in 1..4 {
            put(&mut g, p, 3);
        }
        let relic = put(&mut g, 0, 1);
        let goblins = put(&mut g, 0, 2);
        lands(&mut g, 0, open);
        let i = ai::blink_choice(&g, 0, None, nonland).expect("a blink");
        let id = g.perms[i].id;
        assert!(id == relic || id == goblins);
        id == relic
    };
    assert!(!pick(0, 0), "no mana open: the Goblins");
    assert!(pick(exp::ETB_PAYABLE, 0), "the bit off: the Relic, as before");
    assert!(pick(0, 2), "{{2}} open: the Relic's removal");
}

/// `SAC_HOLD`: told to sacrifice a permanent, the bot keeps the enchantment that holds an
/// opponent's 6/6 exiled until it leaves and gives up a 1/1 (Celebrate the Mountain-king
/// over a Soldier token, Brom's Play tab, 15 Dec).
#[test]
fn sac_hold_keeps_the_jailer() {
    let d = prep(&[
        card(
            "Jailer",
            "{3}{W}",
            "Enchantment",
            "When this enchantment enters, for each opponent, exile up to one target nonland permanent that player controls until this enchantment leaves the battlefield.",
            None,
        ),
        vanilla("Soldier", "{W}", "1", "1"),
        vanilla("Giant", "{4}{G}{G}", "6", "6"),
    ]);
    let run = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        let jailer = put(&mut g, 0, 0);
        let soldier = put(&mut g, 0, 1);
        let i = g.idx(jailer).unwrap();
        g.perms[i].holding.clear();
        g.perms[i].holding.push((1, (1, 2)));
        let pick = sacrifice_choice(&g, 0, T_ENCHANTMENT | T_CREATURE).map(|k| g.perms[k].id);
        (pick, jailer, soldier)
    };
    let (pick, _, soldier) = run(0);
    assert_eq!(pick, Some(soldier), "default (adopted): the 6/6 would go back, so the 1/1");
    let (pick, jailer, _) = run(exp::SAC_HOLD);
    assert_eq!(pick, Some(jailer), "the bit, the old way: the jailer (worth the 0.2 floor)");
}

/// `LETHAL_KW`: the lethal predictor counts a deathtouch trampler's damage past a big
/// blocker (1 is lethal to it) and a double-striking trampler's second hit.
#[test]
fn lethal_kw_counts_deathtouch_and_double_strike_trample() {
    let d = prep(&[
        card(
            "Adaptoid",
            "{3}{B}",
            "Creature — Construct",
            "Deathtouch, trample",
            Some(("3", "3")),
        ),
        card(
            "Duelist",
            "{3}{R}",
            "Creature — Human",
            "Double strike, trample",
            Some(("3", "3")),
        ),
        vanilla("Wall", "{4}{G}", "5", "5"),
        vanilla("Bear", "{1}{G}", "2", "2"),
        vanilla("Wall of Wood", "{G}", "0", "5"),
    ]);
    let run = |flags: exp::Bits, attacker: u16, blocker: u16| {
        let mut g = game(&[&d, &d], flags);
        let a = put(&mut g, 0, attacker);
        put(&mut g, 1, blocker);
        g.recalc();
        let blockers = blocker_toughness(&g, 1);
        lethal_through(&g, 1, &[g.idx(a).unwrap()], &blockers)
    };
    assert_eq!(run(0, 0, 2), 2, "default (adopted): deathtouch, 1 is lethal, 2 tramples over");
    assert_eq!(run(exp::LETHAL_KW, 0, 2), 0, "the bit, the old way: the 5/5 soaks all 3");
    assert_eq!(run(0, 1, 3), 4, "default (adopted): both hits, 6 less the 2/2's 2");
    assert_eq!(run(exp::LETHAL_KW, 1, 3), 1, "the bit, the old way: double strike once");
    // `cmdr_through`: a deathtouch trampler against a 0/5 that can block it.
    let cmdr = |flags: exp::Bits| {
        let mut g = game(&[&d, &d], flags);
        let a = put(&mut g, 0, 0);
        put(&mut g, 1, 4);
        g.recalc();
        cmdr_through(&g, 1, g.idx(a).unwrap())
    };
    assert_eq!(cmdr(0), 2, "default (adopted): 1 to the 0/5, 2 through");
    assert_eq!(cmdr(exp::LETHAL_KW), 0, "the bit, the old way: the 0/5 soaks 5");
}

/// `FLICKER_KEEP`: with an end-step blink on our board, a sacrifice keeps the creature whose
/// arrival draws two (the blink's target) and gives up a vanilla 2/2; without the blink, the
/// cheaper 1/1 goes as before.
#[test]
fn flicker_keep_keeps_the_blink_target() {
    let d = prep(&[
        card(
            "Stone",
            "{1}{W}",
            "Artifact",
            "At the beginning of your end step, exile up to one other target nonland permanent you control, then return that card to the battlefield under its owner's control.",
            None,
        ),
        card(
            "Seer",
            "{2}{U}",
            "Creature — Human",
            "When this creature enters, draw two cards.",
            Some(("1", "1")),
        ),
        vanilla("Bear", "{1}{G}", "2", "2"),
    ]);
    let run = |flags: exp::Bits, stone: bool| {
        let mut g = game(&[&d, &d], flags);
        if stone {
            put(&mut g, 0, 0);
        }
        let seer = put(&mut g, 0, 1);
        let bear = put(&mut g, 0, 2);
        let pick = sacrifice_choice(&g, 0, T_CREATURE).map(|k| g.perms[k].id);
        (pick, seer, bear)
    };
    let (pick, seer, _) = run(exp::FLICKER_KEEP, false);
    assert_eq!(pick, Some(seer), "no blink: the 1/1");
    let (pick, seer, _) = run(0, true);
    assert_eq!(pick, Some(seer), "default (off): the 1/1 even with the blink");
    let (pick, _, bear) = run(exp::FLICKER_KEEP, true);
    assert_eq!(pick, Some(bear), "the bit: the blink's target stays, the 2/2 goes");
}
