//! Whose it is: the player a trigger is about, the owner a card goes back to, and a stolen
//! creature's prepare spell (tables of three, where picking "an opponent" can be wrong).

use super::tests::*;
use super::*;
use super::human::{Answer, Ask};
use crate::card::Card;

fn real(n: &str) -> Card {
    db().get(n).unwrap_or_else(|| panic!("{n}")).clone()
}

fn beast(name: &str, power: &str) -> Card {
    card(name, "{3}{G}", "Creature — Beast", "", Some((power, power)))
}

/// Three players with card `lib` as library and `hand` cards of it in hand.
fn table<'a>(d: &'a Prepared, lib: u16, hand: usize) -> Game<'a> {
    let mut g = game(&[d, d, d]);
    g.active = 0;
    for p in 0..3 {
        g.players[p].library = vec![lib; 40].into();
        g.players[p].hand = vec![lib; hand];
    }
    g
}

fn lives(g: &Game) -> Vec<i32> {
    g.players.iter().map(|p| p.life).collect()
}

fn steal(g: &mut Game, id: u32) {
    let i = g.idx(id).unwrap();
    g.gain_control(i, 0, state::ControlEnds::Never);
    g.recalc();
}

/// Scrawling Crawler: "whenever an opponent draws a card, that player loses 1 life", with
/// both opponents drawing seven for Dragon Mage (CR 603.7c).
#[test]
fn each_draw_costs_the_player_who_drew() {
    let d = prep(&[real("Scrawling Crawler"), real("Dragon Mage"), Card::basic_land("Island", 'U')]);
    let mut g = table(&d, 2, 2);
    put(&mut g, 0, 0);
    let mage = put(&mut g, 0, 1);
    g.damage_step(0, &attack_on(&[mage], 1), false);
    g.run_pending();
    assert_eq!(lives(&g), [30, 30 - 5 - 7, 30 - 7]);
}

/// "... deals N damage to that player": the opponent whose creature entered (Gideon), who
/// used a planeswalker (Gideon) or cast the spell (Mindsparker), not the bot's pick.
#[test]
fn damage_to_that_player_hits_the_one_it_is_about() {
    let d = prep(&[
        real("Gideon the Oathless"),
        real("Mindsparker"),
        beast("Ape", "3"),
        card("Walk", "{2}{W}", "Legendary Planeswalker — Karn", "[+1]: Surveil 1.", None),
        card("Muse", "{U}", "Instant", "Draw a card.", None),
        Card::basic_land("Island", 'U'),
    ]);
    // (Whoever is lower on life is the usual pick, so try both.)
    for (who, low) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
        let start = |k: u16| {
            let mut g = table(&d, 5, 0);
            put(&mut g, 0, k);
            g.players[low].life = 12;
            g
        };
        let expect = |g: &Game, before: &[i32], n: i32, what: &str| {
            let lost: Vec<i32> = lives(g).iter().zip(before).map(|(a, b)| b - a).collect();
            let mut want = vec![0; 3];
            want[who] = n;
            assert_eq!(lost, want, "{what}: player {who}, {low} is low");
        };
        let mut g = start(0);
        let before = lives(&g);
        put(&mut g, who, 2);
        expect(&g, &before, 1, "a creature enters");

        let mut g = start(0);
        g.active = who;
        let w = put(&mut g, who, 3);
        let i = g.idx(w).unwrap();
        g.perms[i].loyalty = 3;
        let before = lives(&g);
        assert!(g.activate(who, w, 0));
        g.run_pending();
        expect(&g, &before, 1, "a loyalty ability");

        let mut g = start(1);
        let before = lives(&g);
        g.players[who].hand = vec![4];
        let free = CastOpts { free: true, ..Default::default() };
        assert!(g.cast(who, Src::Hand(0), free));
        g.run_pending();
        expect(&g, &before, 2, "a blue instant");
    }
}

/// Elrond, Moon-Reader and Gone Fishing (Lake-town Mariners): "under their owner's control" gives a stolen
/// creature back.
#[test]
fn a_stolen_creature_blinked_returns_to_its_owner() {
    let d = prep(&[
        real("Elrond, Moon-Reader"),
        beast("Ape", "3"),
        Card::basic_land("Island", 'U'),
        real("Lake-town Mariners"),
    ]);
    let mut g = table(&d, 2, 0);
    g.ext.step = priority::Step::Setup;
    let elrond = put(&mut g, 0, 0);
    let ape = put(&mut g, 1, 1);
    steal(&mut g, ape);
    let text = |g: &Game, id: u32| {
        g.activatable(perm(g, id)).map(|(k, a)| (k, a.text.to_string())).collect::<Vec<_>>()
    };
    let k = text(&g, elrond).iter().find(|x| x.1.contains("up to two")).unwrap().0;
    human_tests::human(&mut g, |ask, _| match ask {
        human::Ask::Pick { options, .. } if options.iter().any(|o| o.contains("Ape")) => {
            let at = options.iter().position(|o| o.contains("Ape")).unwrap();
            human::Answer::Pick(vec![at])
        }
        _ => human::Answer::Auto,
    });
    lands(&mut g, 0, 7, 'U');
    assert!(g.activate(0, elrond, k));
    g.run_pending();
    assert!(g.idx(ape).is_none(), "exiled");
    g.finish_turn(0);
    g.run_pending();
    let back: Vec<u8> = g.perms.iter().filter(|x| g.perm_name(x) == "Ape").map(|x| x.ctrl).collect();
    assert_eq!(back, [1], "Elrond");

    let mut g = table(&d, 2, 0);
    let ape = put(&mut g, 1, 1);
    steal(&mut g, ape);
    // (Gone Fishing takes two: the only two there are.)
    put(&mut g, 0, 2);
    g.players[0].hand = vec![3];
    let fish = CastOpts { back: true, free: true, ..Default::default() };
    assert!(g.cast(0, Src::Hand(0), fish));
    g.run_pending();
    assert!(g.idx(ape).is_none(), "Gone Fishing exiles both");
    let back: Vec<u8> = g.perms.iter().filter(|x| g.perm_name(x) == "Ape").map(|x| x.ctrl).collect();
    assert_eq!(back, [1], "Gone Fishing");
}

/// A stolen prepared creature: whoever controls it may cast its prepare spell (the Play tab
/// crashed on it, its card being in another player's list, and bots never cast it).
#[test]
fn a_stolen_creatures_prepare_spell_can_be_cast() {
    // (Its place in its owner's deck is past the end of the thief's.)
    let mut cards: Vec<Card> = (0..30).map(|k| beast(&format!("Filler {k}"), "2")).collect();
    cards.push(real("Vigorbloom Vanguard"));
    let theirs = prep(&cards);
    let mine = prep(&[Card::basic_land("Forest", 'G')]);
    for person in [false, true] {
        let mut g = game(&[&mine, &theirs]);
        g.active = 0;
        g.ext.step = priority::Step::Main1;
        g.players[0].library = vec![0; 20].into();
        g.players[0].hand.clear();
        let v = put(&mut g, 1, 30);
        steal(&mut g, v);
        lands(&mut g, 0, 2, 'G');
        assert!(perm(&g, v).prepared);
        if person {
            let asks = human_tests::human(&mut g, |_, _| human::Answer::Auto);
            g.human_main(0, false);
            let asks = asks.borrow();
            assert!(asks.iter().any(|a| matches!(a, human::Ask::Act { actions, .. }
                if actions.iter().any(|o| o.label.contains("Seed Suture")))));
        } else {
            ai::main_phase(&mut g, 0, false);
        }
        g.run_pending();
        let x = perm(&g, v);
        assert!(!x.prepared && x.counters == 1, "person: {person}");
        assert_eq!(lives(&g), [31, 30], "person: {person}");
    }
}

/// "That player" is fixed as the ability triggers (CR 603.7c): Gideon's damage goes to the
/// opponent the creature entered under, even if another player takes it in response.
#[test]
fn that_player_stays_when_the_creature_changes_hands() {
    let d = prep(&[real("Gideon the Oathless"), beast("Ape", "3"), Card::basic_land("Island", 'U')]);
    let mut g = table(&d, 2, 0);
    put(&mut g, 0, 0);
    let i = g.enter_card(1, 1, 1, false).unwrap();
    assert!(!g.pending.is_empty(), "triggered, not resolved");
    g.gain_control(i, 2, state::ControlEnds::Never);
    g.recalc();
    g.run_pending();
    assert_eq!(lives(&g), [30, 29, 30]);
}

/// "Until your next turn" of a player who left the game: until that turn would have begun
/// (Garruk, Veiled Butcher's -4/-1), neither at once nor for good.
#[test]
fn until_your_next_turn_ends_when_the_turn_would_have_begun() {
    let d = prep(&[real("Garruk, Veiled Butcher"), beast("Boss", "9"), Card::basic_land("Island", 'U')]);
    for leaves in [false, true] {
        let mut g = table(&d, 2, 0);
        let garruk = put(&mut g, 0, 0);
        let i = g.idx(garruk).unwrap();
        g.perms[i].loyalty = 4;
        let boss = put(&mut g, 1, 1);
        let k = g.activatable(perm(&g, garruk)).find(|(_, a)| a.text.contains("-4/-1")).unwrap().0;
        assert!(g.activate(0, garruk, k));
        g.run_pending();
        let power = |g: &Game| perm(g, boss).p;
        assert_eq!(power(&g), 5);
        // (Garruk himself goes, so that he can't act again; his effect stays.)
        let i = g.idx(garruk).unwrap();
        g.destroy(i);
        g.finish_turn(0);
        if leaves {
            g.players[0].life = 0;
            g.sba();
            assert!(!g.players[0].alive);
        }
        for p in [1, 2] {
            g.take_turn(p, false);
            g.recalc();
            assert_eq!(power(&g), 5, "leaves {leaves}: player {p}'s turn");
        }
        // The round's next turn: player 0's, or player 1's with player 0 gone.
        g.take_turn(leaves as usize, false);
        g.recalc();
        assert_eq!(power(&g), 9, "leaves {leaves}");
    }
}

// Pumps, goads and copies of a player who left (CR 800.4m).

/// Player `p` leaves the game.
fn leaves(g: &mut Game, p: usize) { g.players[p].life = 0; g.sba(); assert!(!g.players[p].alive); }
/// (till, goad, copy) of player 0 still there?
fn lasting(g: &Game, id: u32) -> [bool; 3] {
    let x = perm(g, id);
    [!x.till.is_empty(), x.goad & 1 != 0, x.copy_back.as_ref().is_some_and(|b| b.ends == CopyEnds::NextTurn(0))]
}
/// A creature with a pump, a goad and a copy effect, all until player 0's next turn.
fn set_three(g: &mut Game) -> u32 {
    let src = put(g, 1, 0);
    let k = g.abilities_of(perm(g, src)).iter().position(|a| a.text.contains("becomes a copy")).unwrap();
    put(g, 2, 1);
    fire(g, src, k);
    let i = g.idx(src).unwrap();
    assert!(g.perms[i].copy_back.is_some());
    g.perms[i].copy_back.as_mut().unwrap().ends = CopyEnds::NextTurn(0);
    g.perms[i].goad |= 1;
    g.until_next_turn(i, 1, 1, 0);
    src
}
fn mimics() -> Prepared { prep(&[real("Taskmaster, Mercenary Mimic"), beast("Boss", "9"), Card::basic_land("Island", 'U')]) }
#[test]
fn effects_of_a_player_who_left_in_their_own_turn_end_when_it_comes_round() {
    let d = mimics();
    let mut g = table(&d, 2, 0);
    let s = set_three(&mut g);
    leaves(&mut g, 0);
    assert_eq!(lasting(&g, s), [true; 3]);
    g.take_turn(1, false);
    assert_eq!(lasting(&g, s), [true; 3], "first turn after");
    g.take_turn(1, false);
    assert_eq!(lasting(&g, s), [true; 3], "extra turn");
    g.take_turn(2, false);
    assert_eq!(lasting(&g, s), [true; 3]);
    g.take_turn(2, false);
    assert_eq!(lasting(&g, s), [true; 3], "extra turn, last seat");
    g.take_turn(1, false);
    assert_eq!(lasting(&g, s), [false; 3], "his turn would have begun");
}
#[test]
fn effects_of_a_player_who_left_in_anothers_turn_end_when_theirs_is_due() {
    let d = mimics();
    let mut g = table(&d, 2, 0);
    let s = set_three(&mut g);
    g.take_turn(1, false);
    g.take_turn(2, false);
    assert_eq!(lasting(&g, s), [true; 3]);
    leaves(&mut g, 0);
    g.take_turn(1, false);
    assert_eq!(lasting(&g, s), [false; 3]);
}
#[test]
fn a_copied_game_ends_a_departed_players_effects_too() {
    let d = mimics();
    let mut g = table(&d, 2, 0);
    let s = set_three(&mut g);
    leaves(&mut g, 0);
    g.take_turn(1, false);
    g.take_turn(2, false);
    let mut c = g.copy();
    assert_eq!(c.active, 2);
    c.take_turn(1, false);
    assert_eq!(lasting(&c, s), [false; 3]);
    assert_eq!(lasting(&g, s), [true; 3]);
}

/// "That creature's controller" at a table of three: the player whose creature blocked
/// (Tetsuko Umezawa, Pursuer) or was hit (Repulsor Blast's teamwork, your own included).
#[test]
fn that_creatures_controller_is_the_one_hurt() {
    let d = prep(&[
        real("Tetsuko Umezawa, Pursuer"),
        real("Repulsor Blast"),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        beast("Big", "8"),
        Card::basic_land("Island", 'U'),
    ]);
    // (Whoever is lower on life is the usual pick, so try both.)
    for (who, low) in [(1, 1), (1, 2), (2, 1), (2, 2)] {
        let start = || {
            let mut g = table(&d, 4, 0);
            g.players[low].life = 12;
            g
        };
        let expect = |g: &Game, n: i32, what: &str| {
            for p in 0..3 {
                let full = if p == low { 12 } else { 30 };
                let want = full - if p == who { n } else { 0 };
                assert_eq!(g.players[p].life, want, "{what}: player {p}, {who} hurt, {low} low");
            }
        };
        let mut g = start();
        put(&mut g, 0, 0);
        let rat = put(&mut g, who, 2);
        g.emit(Ev::Blocks, who, Some(rat));
        g.run_pending();
        expect(&g, 1, "Tetsuko");

        let mut g = start();
        put(&mut g, who, 3);
        put(&mut g, 0, 3);
        g.players[0].hand = vec![1];
        let team = CastOpts { free: true, teamwork: true, ..Default::default() };
        assert!(g.cast(0, Src::Hand(0), team));
        g.run_pending();
        expect(&g, 2, "Repulsor Blast");
    }
}

fn blast_deck() -> Prepared {
    prep(&[real("Repulsor Blast"), beast("Big", "8"), beast("Ox", "5"), card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        real("Moment of Glory"), Card::basic_land("Island", 'U'), real("Tetsuko Umezawa, Pursuer")])
}
fn blast(g: &mut Game, team: bool) {
    g.players[0].hand = vec![0];
    let o = CastOpts { free: true, teamwork: team, ..Default::default() };
    assert!(g.cast(0, Src::Hand(0), o));
    g.run_pending(); g.sba(); g.run_pending();
}
#[test]
fn repulsor_blast_hurts_the_controller_of_a_creature_it_kills() {
    let d = blast_deck();
    for who in [1, 2] { for low in [1, 2] { for what in [2u16, 3] { for team in [false, true] {
        let mut g = table(&d, 5, 0);
        g.players[low].life = 12;
        put(&mut g, who, what);
        put(&mut g, 0, 1);
        blast(&mut g, team);
        assert!(g.perms.iter().all(|x| x.ctrl as usize != who), "dies");
        for p in 0..3 { let f = if p == low { 12 } else { 30 };
            assert_eq!(g.players[p].life, f - if p == who && team { 2 } else { 0 }, "who {who} low {low} card {what} team {team} p {p}"); }
    }}}}
}
/// Stolen: its controller, not its owner.
#[test]
fn repulsor_blast_hurts_the_thief_not_the_owner() {
    let d = blast_deck();
    for what in [1u16, 2] {
        let mut g = table(&d, 5, 0);
        g.players[2].life = 12;
        let id = put(&mut g, 2, what);
        let i = g.idx(id).unwrap();
        g.gain_control(i, 1, state::ControlEnds::Never);
        g.recalc();
        put(&mut g, 0, 1);
        blast(&mut g, true);
        assert_eq!(lives(&g), [30, 28, 12], "card {what}");
    }
}
/// Tetsuko's victim is worked out as the ability resolves: a blocker that changed hands in
/// response hurts its new controller.
#[test]
fn tetsuko_hurts_whoever_controls_the_blocker_now() {
    let d = blast_deck();
    let mut g = table(&d, 5, 0);
    put(&mut g, 0, 6);
    let rat = put(&mut g, 1, 3);
    g.emit(Ev::Blocks, 1, Some(rat));
    let i = g.idx(rat).unwrap();
    g.gain_control(i, 2, state::ControlEnds::Never);
    g.recalc();
    g.run_pending();
    assert_eq!(lives(&g), [30, 30, 29]);
}

fn owned_deck() -> Prepared {
    prep(&[real("The Eagles Are Coming!"), real("Charming Prince"), beast("Ox", "5"), beast("Elk", "3"),
        Card::basic_land("Plains", 'W')])
}
/// Puts creature `what` on the battlefield for its owner, and gives `to` control of it.
fn taken(g: &mut Game, owner: usize, what: u16, to: usize) -> u32 {
    let id = put(g, owner, what);
    let i = g.idx(id).unwrap();
    g.gain_control(i, to as _, state::ControlEnds::Never);
    g.recalc();
    id
}
fn cast_owned(g: &mut Game, what: u16, kicked: bool) -> bool {
    g.players[0].hand = vec![what];
    if kicked {
        for _ in 0..9 { put(g, 0, 4); }
    }
    let ok = g.cast(0, Src::Hand(0), CastOpts { free: !kicked, kicker: kicked, ..Default::default() });
    g.run_pending(); g.sba(); g.run_pending(); g.recalc();
    ok
}
/// "Target creature you own" (CR 108.3): not a creature we took, so The Eagles Are Coming!
/// can't be cast for it alone.
#[test]
fn a_creature_we_took_is_not_one_we_own() {
    let d = owned_deck();
    let mut g = table(&d, 4, 0);
    let ox = taken(&mut g, 1, 2, 0);
    assert!(!cast_owned(&mut g, 0, false), "no legal target");
    cast_owned(&mut g, 1, false);
    assert!(g.idx(ox).is_some(), "Charming Prince leaves it");
}
/// ... and one of ours is, whoever controls it: it goes to our hand, or comes back ours.
#[test]
fn a_creature_we_own_can_be_chosen_from_an_opponent() {
    let d = owned_deck();
    for thief in [1, 2] { for kicked in [false, true] {
        let mut g = table(&d, 4, 0);
        let ox = taken(&mut g, 0, 2, thief);
        let elk = kicked.then(|| taken(&mut g, 0, 3, 3 - thief));
        let theirs = put(&mut g, thief, 3);
        assert!(cast_owned(&mut g, 0, kicked), "thief {thief} kicked {kicked}");
        assert!(g.idx(ox).is_none() && g.idx(theirs).is_some());
        assert!(elk.is_none_or(|e| g.idx(e).is_none()), "kicked: both");
        assert_eq!(g.players[0].hand, if kicked { vec![2, 3] } else { vec![2] });
    }}
    for thief in [1, 2] {
        let mut g = table(&d, 4, 0);
        let ox = taken(&mut g, 0, 2, thief);
        assert!(cast_owned(&mut g, 1, false));
        assert!(g.idx(ox).is_none(), "exiled from P{thief}");
        g.phase_triggers(0, Phase::End);
        g.run_pending();
        let back = g.perms.iter().find(|x| x.card == Some((0, 2))).expect("it returns");
        assert_eq!((back.ctrl, back.owner), (0, 0), "under our control");
    }
}
/// The bot's one choice for the Eagles: the creature an opponent holds, not its own cheaper
/// one; the best of two they hold.
#[test]
fn the_eagles_fetch_the_taken_creature_first() {
    let d = owned_deck();
    let mut g = table(&d, 4, 0);
    let own = put(&mut g, 0, 3);
    let elk = taken(&mut g, 0, 3, 2);
    let ox = taken(&mut g, 0, 2, 1);
    assert!(cast_owned(&mut g, 0, false));
    assert!(g.idx(ox).is_none(), "the Ox comes back");
    assert!(g.idx(own).is_some() && g.idx(elk).is_some());
}
/// A creature with hexproof that an opponent controls can't be targeted, ours or not.
#[test]
fn an_opponents_hexproof_protects_a_creature_we_own() {
    let d = owned_deck();
    let mut g = table(&d, 4, 0);
    let ox = taken(&mut g, 0, 2, 1);
    let i = g.idx(ox).unwrap();
    g.perms[i].grant_eot(HEXPROOF, 1);
    g.recalc();
    assert!(!cast_owned(&mut g, 0, false));
    cast_owned(&mut g, 1, false);
    assert!(g.idx(ox).is_some());
}
/// The player at the table is offered exactly the creatures they own.
#[test]
fn the_play_tab_offers_every_creature_we_own() {
    let d = owned_deck();
    for what in [0u16, 1] {
        let mut g = table(&d, 4, 0);
        let mine = put(&mut g, 0, 3);
        let held = taken(&mut g, 0, 2, 1);
        taken(&mut g, 2, 2, 0);
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = seen.clone();
        human_tests::human(&mut g, move |ask, _| {
            let Ask::Pick { perms, prompt, options, .. } = ask else { return Answer::Auto };
            if let Some(k) = options.iter().position(|o| o.contains("you own")) {
                return Answer::Pick(vec![k]); // (the mode)
            }
            if !prompt.contains("which creature you own") {
                return Answer::Auto;
            }
            log.borrow_mut().push(perms.clone());
            Answer::Pick(vec![perms.iter().position(|&p| p == Some(held)).unwrap()])
        });
        assert!(cast_owned(&mut g, what, false));
        assert!(g.idx(held).is_none() && g.idx(mine).is_some());
        assert_eq!(*seen.borrow(), [vec![Some(mine), Some(held)]], "card {what}");
    }
}
