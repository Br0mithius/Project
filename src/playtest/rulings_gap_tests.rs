//! What the two batches of rulings (`rulings_tests`, `rulings_marvel_tests`) left without a test:
//! Taskmaster's copies, and what their reviewer could break unseen.

use super::league_cards_tests::*;
use super::rulings_marvel_tests::vraska;
use super::rulings_tests::{at, cost, settle};
use super::tests::*;
use super::*;
use crate::card::Card;

/// Fires the trigger of Taskmaster, permanent `t`: the bot copies the biggest body there is.
fn mimic(g: &mut Game, t: u32) {
    trigger(g, t, "becomes a copy");
}

/// "Taskmaster copies exactly what was printed on the target creature or card and nothing else":
/// not whether it is tapped, its counters, its Auras and Equipment, or what changed its power.
/// His own counters stay.
#[test]
fn taskmaster_copies_only_whats_printed() {
    let d = deck(&["Taskmaster, Mercenary Mimic", "Ghalta, Primal Hunger", "Hawkeye's Bow"]);
    let mut g = table(&d, 0);
    let t = put(&mut g, 0, 7);
    let big = put(&mut g, 0, 8);
    let bow = put(&mut g, 0, 9);
    let i = at(&g, bow);
    g.perms[i].attached = Some(big);
    let i = at(&g, big);
    let x = &mut g.perms[i];
    (x.counters, x.temp_p, x.tapped, x.damage) = (3, 2, true, 4);
    let i = at(&g, t);
    g.perms[i].counters = 1;
    g.recalc();
    assert_eq!(pt(&g, big), (18, 15));
    mimic(&mut g, t);
    let x = perm(&g, t);
    assert_eq!((pt(&g, t), x.tapped, x.damage, x.counters), ((13, 13), false, 0, 1), "{:?}", g.log);
    assert!(x.has(TRAMPLE) && !x.has(REACH));
    assert_eq!(perm(&g, bow).attached, Some(big));
}

/// "If the copied creature is a token, Taskmaster copies the original characteristics of that
/// token as stated by the effect that created it."
#[test]
fn taskmaster_copies_a_token() {
    let d = deck(&["Taskmaster, Mercenary Mimic"]);
    let mut g = table(&d, 0);
    let t = put(&mut g, 0, 7);
    let i = g.make_token(1, 6, 6, FLYING, vec!["dragon".into()]).unwrap();
    g.perms[i].counters = 2;
    g.recalc();
    mimic(&mut g, t);
    let x = perm(&g, t);
    assert_eq!((pt(&g, t), x.has(FLYING)), ((6, 6), true), "{:?}", g.log);
    assert!(x.is(T_LEGENDARY) && !x.is_token(), "still a legendary card");
    assert!(x.subtypes.iter().any(|s| s == "mercenary") && !x.subtypes.iter().any(|s| s == "dragon"));
}

/// "If the copied creature is copying something else, then Taskmaster becomes a copy of whatever
/// that permanent copied."
#[test]
fn taskmaster_copies_what_a_copy_copies() {
    let d = deck(&["Taskmaster, Mercenary Mimic", "Ghalta, Primal Hunger"]);
    let mut g = table(&d, 0);
    let other = put(&mut g, 1, 7);
    let big = put(&mut g, 1, 8);
    mimic(&mut g, other);
    assert_eq!(pt(&g, other), (12, 12), "{:?}", g.log);
    let i = at(&g, big);
    g.leave(i, Zone::Exile, false);
    let t = put(&mut g, 0, 7);
    mimic(&mut g, t);
    assert_eq!((pt(&g, t), perm(&g, t).has(TRAMPLE)), ((12, 12), true), "{:?}", g.log);
}

/// "He's neither entering nor leaving the battlefield. Any enters or leaves-the-battlefield
/// abilities won't trigger."
#[test]
fn taskmaster_doesnt_enter() {
    let d = deck(&["Taskmaster, Mercenary Mimic", "Pelakka Wurm", "Impact Tremors"]);
    let mut g = table(&d, 0);
    let t = put(&mut g, 0, 7);
    put(&mut g, 0, 9);
    g.players[1].graveyard = vec![8];
    let before = (life(&g, 0), life(&g, 1));
    mimic(&mut g, t);
    settle(&mut g);
    assert_eq!(pt(&g, t), (7, 7), "{:?}", g.log);
    assert_eq!((life(&g, 0), life(&g, 1)), before, "no 7 life, no Tremors");
    assert_eq!(g.players[1].graveyard, [8], "the card stays where it is");
}

// ---- Vraska's Sculpture Treasure, everywhere a Treasure is asked about.

/// The player at the table taps it for mana: it is sacrificed then too.
#[test]
fn a_players_sculpture_is_sacrificed() {
    let d = deck(&["Vraska, Soul of Stone"]);
    let (mut g, t) = vraska(&d);
    untap(&mut g);
    super::human_tests::human(&mut g, |_, _| super::human::Answer::Auto);
    g.human_tap(0, t, 3);
    g.run_pending();
    assert!(g.idx(t).is_none(), "{:?}", g.log);
}

/// "Treasures you control" are any permanents with that subtype: Smaug the Magnificent and The
/// Misty Mountains Cold count Sculptures.
#[test]
fn sculptures_count_as_treasures() {
    let d = deck(&["Vraska, Soul of Stone", "The Misty Mountains Cold"]);
    for (sculptures, dragon) in [(2, false), (3, true)] {
        let (mut g, _) = vraska(&d);
        let v = g.perms.iter().find(|x| x.card == Some((0, 7))).unwrap().id;
        for _ in 1..sculptures {
            trigger(&mut g, v, "whenever you cast");
        }
        // Its first chapter makes one more.
        put(&mut g, 0, 8);
        settle(&mut g);
        assert_eq!(tokens(&g, 0).contains(&(6, 6)), dragon, "{sculptures}: {:?}", g.log);
        assert_eq!(count(&g, 0, 8), !dragon as usize);
        assert!(g.cond_holds(&Cond::Treasures(sculptures as u8 + 1), 0, None));
        assert!(!g.cond_holds(&Cond::Treasures(sculptures as u8 + 2), 0, None));
    }
}

/// One that lost all its abilities (Frozen in Ice) makes no mana, but is a Treasure still.
#[test]
fn a_frozen_sculpture_makes_no_mana() {
    let d = deck(&["Vraska, Soul of Stone", "Frozen in Ice"]);
    let (mut g, t) = vraska(&d);
    untap(&mut g);
    assert!(g.can_pay(0, &Mana::generic(1)));
    // Losing them by another effect is the same.
    let i = at(&g, t);
    g.perms[i].no_abilities = true;
    assert!(!g.can_pay(0, &Mana::generic(1)));
    g.perms[i].no_abilities = false;
    assert!(g.can_pay(0, &Mana::generic(1)));
    let i = g.enter_card(1, 8, 1, false).unwrap();
    g.perms[i].attached = Some(t);
    g.recalc();
    untap(&mut g);
    assert!(perm(&g, t).blank && !g.can_pay(0, &Mana::generic(1)), "{:?}", g.log);
    assert!(g.cond_holds(&Cond::Treasures(1), 0, None), "a Treasure still");
}

/// Rok-Tahk gives your creatures "{T}: Add {G}{G}": a Sculpture tapped for that isn't sacrificed,
/// whether the bot pays with it or a player taps it.
#[test]
fn a_sculpture_tapped_for_green_stays() {
    let more = [
        db().get("Vraska, Soul of Stone").unwrap().clone(),
        super::trk_tests::trk().get("Rok-Tahk, Budding Scientist").unwrap().clone(),
    ];
    let d = super::trk_tests::deck_and(&[], more.to_vec());
    for by_hand in [false, true] {
        let (mut g, t) = vraska(&d);
        put(&mut g, 0, 8);
        g.ext.later.on = true;
        untap(&mut g);
        for x in g.perms.iter_mut().filter(|x| x.id != t) {
            x.tapped = true;
        }
        if by_hand {
            super::human_tests::human(&mut g, |_, _| super::human::Answer::Auto);
            g.human_tap(0, t, 4);
        } else {
            assert!(g.pay(0, &Mana::generic(2)), "{:?}", g.log);
        }
        settle(&mut g);
        assert!(g.idx(t).is_some_and(|i| g.perms[i].tapped), "{by_hand}: {:?}", g.log);
    }
}

// ---- Types until end of turn.

/// Reptil becomes a Dinosaur Hero twice in a turn: the same two types, and exactly his own again
/// after the cleanup.
#[test]
fn reptils_types_come_back_exactly() {
    let d = deck(&["Reptil, Dinomorpher"]);
    let mut g = table(&d, 4);
    let r = put(&mut g, 0, 7);
    let types = |g: &Game| {
        let mut v = perm(g, r).subtypes.clone();
        v.sort();
        v
    };
    let was = types(&g);
    for what in ["base power and toughness 3/5", "base power and toughness 6/6"] {
        act(&mut g, r, what);
        assert_eq!(types(&g), ["dinosaur", "hero"]);
    }
    g.cleanup(0);
    g.recalc();
    assert_eq!(types(&g), was);
}

/// What a creature becomes "in addition to its other types" replaces none of them, and the
/// types of a land, an artifact or an enchantment aren't taken for creature types.
#[test]
fn types_that_arent_replaced() {
    let d = prep(&[card(
        "Shifter",
        "{G}",
        "Creature — Elf",
        "{0}: Until end of turn, Shifter becomes a Bear in addition to its other types with base power and toughness 4/4.",
        Some(("1", "1")),
    )]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let s = put(&mut g, 0, 0);
    act(&mut g, s, "base power and toughness 4/4");
    let x = perm(&g, s);
    assert_eq!(pt(&g, s), (4, 4));
    assert!(["elf", "bear"].iter().all(|w| x.subtypes.iter().any(|t| t == w)), "{:?}", x.subtypes);

    // A type gained this turn and replaced later this turn doesn't come back.
    let i = at(&g, s);
    g.perms[i].lose_types_eot(&["wolf".into()]);
    g.perms[i].add_types_eot(0, &["wolf".into()]);
    assert_eq!(perm(&g, s).subtypes, ["wolf"]);
    g.cleanup(0);
    assert_eq!(perm(&g, s).subtypes, ["elf"]);

    let d = deck(&["Hawkeye's Bow"]);
    let mut g = table(&d, 0);
    let bow = put(&mut g, 0, 7);
    let i = at(&g, bow);
    g.perms[i].lose_types_eot(&["construct".into()]);
    assert_eq!(perm(&g, bow).subtypes, ["equipment"]);
}

// ---- And two more.

/// Glamdring: the equipped creature's power as it is, counters included, not its printed one.
#[test]
fn glamdring_reads_the_power_as_it_is() {
    let d = deck(&["Glamdring, Foe-hammer", "Finale of Revelation"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    let c = put(&mut g, 0, CUB);
    let (i, k) = (at(&g, s), at(&g, c));
    g.perms[i].attached = Some(c);
    g.perms[k].counters = 3;
    g.recalc();
    // {X}{U}{U} with X = 7, less 5.
    assert_eq!(cost(&mut g, 8, CastOpts { x: Some(7), ..Default::default() }), 4);
}

/// Ultron's copy of a Signet isn't a creature token as it is created: what doubles creature
/// tokens doesn't double it, but does double the copy of an artifact creature.
#[test]
fn ultrons_signet_isnt_a_creature_token() {
    let db = db();
    let d = prep(&[
        card(
            "Twins",
            "{G}",
            "Enchantment",
            "If one or more creature tokens would be created under your control, twice that many of those tokens are created instead.",
            None,
        ),
        db.get("Ultron, Artificial Malevolence").unwrap().clone(),
        db.get("Arcane Signet").unwrap().clone(),
        db.get("Machinesmith Automaton").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    for (c, copies) in [(2, 1), (3, 2)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.log = Some(Vec::new());
        for _ in 0..4 {
            put(&mut g, 0, 4);
        }
        put(&mut g, 0, 0);
        put(&mut g, 0, 1);
        put(&mut g, 0, c);
        assert_eq!(tokens(&g, 0).len(), copies, "{:?}", g.log);
    }
}

// ---- An ability on the stack exists independently of its source (CR 113.7a).

/// Permanent `t`'s one trigger, set off by what just happened, waits to go on the stack.
#[track_caller]
fn waits(g: &Game, t: u32) {
    assert!(matches!(&g.pending[..], [q] if q.source == Some(t)), "{:?}", g.log);
}

/// A Sculpture that is a copy of Kykar stops being one while his "choose one" trigger waits:
/// it is still Kykar's trigger, not the Sculpture's own ability (which has no second mode, a
/// crash in the deck builder's benchmark).
#[test]
fn a_copys_trigger_outlives_the_copy() {
    let d = deck(&["Vraska, Soul of Stone", "Kykar, Zephyr Awakener", "Lightning Strike"]);
    for ends in [false, true] {
        let (mut g, t) = vraska(&d);
        let v = g.perms.iter().position(|x| x.card == Some((0, 7))).unwrap();
        g.leave(v, Zone::Exile, false);
        settle(&mut g);
        let i = at(&g, t);
        g.become_copy(i, (0, 8), false, CopyEnds::Never, false);
        let before = tokens(&g, 0).len();
        g.on_cast(0, &d.cards[9]);
        waits(&g, t);
        if ends {
            let i = at(&g, t);
            g.end_copy(i);
        }
        g.run_pending();
        g.sba();
        assert!(perm(&g, t).is_token());
        assert_eq!(tokens(&g, 0).len(), before + 1, "copy ended: {ends}, {:?}", g.log);
    }
}

/// King T'Challa transforms while "whenever a player draws their second card each turn" waits: it
/// still does what his front face says (here gains life, for his back face has a "draw a card").
#[test]
fn a_trigger_outlives_a_transformation() {
    let mut king = db().get("King T'Challa").unwrap().clone();
    king.oracle_text = king.oracle_text.replace("each turn, you draw a card", "each turn, you gain 2 life");
    let d = prep(&[card("Forest", "", "Basic Land — Forest", "", None), king]);
    for transforms in [false, true] {
        let mut g = game(&[&d, &d]);
        g.players[0].library = vec![0; 30].into();
        let t = put(&mut g, 0, 1);
        let before = life(&g, 0);
        g.draw(0, 2);
        waits(&g, t);
        if transforms {
            let i = at(&g, t);
            g.transform(i);
            assert!(perm(&g, t).transformed);
        }
        g.run_pending();
        assert_eq!(life(&g, 0), before + 2, "transforms: {transforms}, {:?}", g.log);
    }
}

/// A transformed permanent's combat triggers are its back face's (King T'Challa's front face
/// gains life here instead of drawing, to tell the two apart).
#[test]
fn a_back_faces_combat_triggers() {
    for when in ["deals combat damage to a player", "attacks"] {
        let mut king = db().get("King T'Challa").unwrap().clone();
        king.oracle_text = king
            .oracle_text
            .replace("each turn, you draw a card", "each turn, you gain 2 life")
            .replace("deals combat damage to a player", when);
        let d = prep(&[card("Forest", "", "Basic Land — Forest", "", None), king]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![0; 30].into();
        g.players[1].library = vec![0; 30].into();
        let t = put(&mut g, 0, 1);
        let i = at(&g, t);
        g.transform(i);
        g.perms[i].sick = false;
        g.combat(0);
        // (Double strike: two hits, one attack.)
        let cards = if when == "attacks" { 1 } else { 2 };
        assert_eq!(drawn(&g, 0), cards, "{when}: {:?}", g.log);
    }
}
