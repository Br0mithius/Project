//! Where Star Trek cards stop: what they don't touch, what ends with the turn, and what
//! happens only once. (Each of these was wrong, or could have been without a test failing.)

use super::combat::Def;
use super::compile::Phase;
use super::league_cards_tests::*;
use super::tests::*;
use super::trk_card_tests::{at, library, phase, plain};
use super::trk_tests::{deck, deck_and};
use super::*;
use crate::card::Card;

/// Creature `id` attacks `def`.
fn attacks(g: &mut Game, id: u32, def: Def, d: u8) {
    let i = g.idx(id).unwrap();
    g.perms[i].attacking = true;
    g.in_combat = true;
    g.ext.attack_def.push((id, d));
    if matches!(def, Def::Walker(_)) {
        g.ext.later.at_walker.push(id);
    }
}

/// Red Alert! costs {2} less only for the player who is attacked.
#[test]
fn red_alert_is_cheap_only_for_the_player_attacked() {
    let d = deck(&["Red Alert!"]);
    for (def, who, cost) in [(Def::Player(2), 2, 3), (Def::Player(0), 0, 1), (Def::Walker(99), 0, 3)] {
        let mut g = game(&[&d, &d, &d]);
        g.active = 1;
        let a = put(&mut g, 1, CUB);
        attacks(&mut g, a, def, who);
        g.players[0].hand = vec![7];
        let price = |g: &Game| g.cast_cost(0, Src::Hand(0), plain()).unwrap().total();
        assert_eq!(price(&g), cost, "attacked: {def:?}");
        // An attacker that is no longer attacking doesn't count, though combat goes on.
        let i = g.idx(a).unwrap();
        g.perms[i].attacking = false;
        assert_eq!(price(&g), 3, "removed from combat");
        g.end_combat();
        for x in g.perms.iter_mut() {
            x.attacking = false;
        }
        assert_eq!(price(&g), 3, "after combat");
    }
}

/// O'Brien counts a token returned to your hand, and not what goes to someone else's.
#[test]
fn obrien_counts_tokens_and_only_your_hand() {
    let d = deck(&["Miles O'Brien, Transporter Ops"]);
    for (owner, cards) in [(0, 1), (1, 0)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        let t = token(&mut g, owner, 1);
        let i = g.idx(t).unwrap();
        g.leave(i, Zone::Hand, false);
        phase(&mut g, 0, Phase::End);
        assert_eq!(drawn(&g, 0), cards, "P{owner}'s token");
    }
}

/// Sulu asks whether a ship entered this turn, not whether it is still there.
#[test]
fn sulu_counts_a_ship_that_has_left() {
    let d = deck(&["Sulu, Space Swashbuckler", "D-7 Battle Cruiser"]);
    let tap = |g: &mut Game, s: u32| {
        let i = g.idx(s).unwrap();
        g.perms[i].tapped = true;
        g.became_tapped(s);
        g.run_pending();
    };
    for (owner, gone, cards) in [(0, false, 1), (0, true, 1), (1, false, 0)] {
        let mut g = table(&d, 0);
        let s = put(&mut g, 0, 7);
        let ship = put(&mut g, owner, 8);
        if gone {
            kill(&mut g, ship);
        }
        tap(&mut g, s);
        assert_eq!(drawn(&g, 0), cards, "P{owner}'s, gone: {gone}");
        g.begin_turn_extra();
        tap(&mut g, s);
        assert_eq!(drawn(&g, 0), cards, "the next turn");
    }
}

#[test]
fn what_lasts_a_turn_ends_with_it() {
    let names = [
        "Gul Dukat, Colonial Prefect",
        "Live Long and Prosper",
        "Zefram Cochrane, Warp Pioneer",
        "Warp Core",
        "Lwaxana Troi, Charming Guest",
        "Jake Sisko, War Correspondent",
    ];
    let d = deck(&names);
    let n = |name| at(&names, name);
    // Dukat: only the life lost this turn.
    let mut g = table(&d, 0);
    put(&mut g, 0, n("Gul"));
    g.lose_life(1, 4);
    g.begin_turn_extra();
    g.lose_life(1, 1);
    phase(&mut g, 1, Phase::End);
    assert_eq!((life(&g, 1), life(&g, 0)), (-6, 1), "{:?}", g.log);

    // Live Long and Prosper: until your next turn, not someone else's.
    let mut g = table(&d, 2);
    cast(&mut g, n("Live"), plain());
    assert_eq!((g.max_hand_size(0), g.max_hand_size(1)), (usize::MAX, 7));
    g.active = 1;
    g.begin_turn_extra();
    assert_eq!(g.max_hand_size(0), usize::MAX);
    g.active = 0;
    g.begin_turn_extra();
    assert_eq!(g.max_hand_size(0), 7);

    // Zefram: once during each of your turns.
    let mut g = table(&d, 3);
    put(&mut g, 0, n("Zefram"));
    let core = n("Warp");
    library(&mut g, 0, &[0, core, core]);
    assert!(g.cast(0, Src::Top, plain()));
    g.run_pending();
    assert!(g.spell_card(0, Src::Top, plain()).is_none());
    g.cleanup(0);
    g.active = 0;
    assert!(g.spell_card(0, Src::Top, plain()).is_some(), "a turn later");

    // Lwaxana: untapped and tapped again, she has let go of the creature she chose.
    let mut g = table(&d, 1);
    let troi = put(&mut g, 0, n("Lwaxana"));
    put(&mut g, 0, n("Jake"));
    act(&mut g, troi, "choose another target creature");
    put(&mut g, 0, 0);
    assert_eq!(life(&g, 0), 2);
    let i = g.idx(troi).unwrap();
    g.perms[i].tapped = false;
    g.perms[i].tapped = true;
    g.became_tapped(troi);
    g.run_pending();
    put(&mut g, 0, 0);
    assert_eq!(life(&g, 0), 3, "{:?}", g.log);
}

/// H.M.S. Bounty: the extra turn is itself an extra turn, so it doesn't give another.
#[test]
fn the_bounty_goes_back_in_time_once() {
    let names = ["H.M.S. Bounty, Unlikely Timeship"];
    let d = deck_and(&names, vec![card("Whale", "{4}{U}", "Creature — Whale", "", Some(("0", "9")))]);
    let mut g = table(&d, 0);
    let ship = put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    let i = g.idx(ship).unwrap();
    g.perms[i].other_counters = 8;
    g.recalc();
    g.players[1].life = 1000;
    let turns = g.ext.turn_no;
    g.take_turns(0, false);
    assert_eq!(g.ext.turn_no - turns, 2, "{:?}", g.log);
    assert!(g.players[1].life < 1000 - 3, "it attacked both times");
}

/// Georgiou dies as the last opponent does: her controller, at 0 life or less, has won (CR
/// 104.2a). With another opponent left, the next check takes them.
#[test]
fn georgiou_dies_as_the_last_opponent_loses() {
    let d = deck(&["Georgiou, Terran Emperor"]);
    for others in [1, 2] {
        let mut g = game(&vec![&d; 1 + others]);
        g.log = Some(Vec::new());
        let emp = put(&mut g, 0, 7);
        g.players[0].life = -13;
        g.sba();
        assert!(g.players[0].alive);
        g.players[1].life = 0;
        let i = g.idx(emp).unwrap();
        g.perms[i].damage = 20;
        g.sba();
        let alive: Vec<bool> = g.players.iter().map(|p| p.alive).collect();
        assert_eq!(alive, if others == 1 { vec![true, false] } else { vec![false, false, true] }, "{:?}", g.log);
    }
}

#[test]
fn spells_that_ask_who_and_what() {
    let names = [
        "Rules of Acquisition",
        "Impossible Choice",
        "Khaaaaaaaaaaaannn!",
        "In the Pale Moonlight",
        "Dathon and Picard at El-Adrel",
        "Common Goal",
        "First Contact",
        "The Wrath of Khan",
    ];
    let d = deck_and(
        &names,
        vec![
            card("Rock", "{1}", "Artifact", "", None),
            card("Ox", "{3}{G}", "Creature — Ox", "", Some(("5", "9"))),
            card("Leech", "{1}{B}", "Creature — Leech", "Lifelink", Some(("3", "3"))),
            card("Golem", "{7}", "Artifact Creature — Golem", "", Some(("7", "7"))),
            card(
                "Season",
                "{4}{G}",
                "Enchantment",
                "If an effect would create one or more tokens under your control, it creates twice that many of those tokens instead.",
                None,
            ),
        ],
    );
    let n = |name| at(&names, name);
    let (rock, ox, leech, golem, season) = (15, 16, 17, 18, 19);
    let mode = |m| super::trk_simple_tests::mode(m);
    // The 98th Rule: theirs for good, and three cards.
    let mut g = table(&d, 2);
    put(&mut g, 0, rock);
    mode(1);
    cast(&mut g, n("Rules"), plain());
    assert_eq!((count(&g, 0, rock), drawn(&g, 0), drawn(&g, 1)), (0, 3, 0), "{:?}", g.log);
    assert!(g.perms.iter().any(|x| x.card == Some((0, rock)) && x.ctrl == 1));

    // Impossible Choice: the creature's controller gets the Officers.
    let mut g = table(&d, 2);
    let foe = put(&mut g, 1, ox);
    mode(0);
    cast(&mut g, n("Impossible"), plain());
    assert_eq!((g.idx(foe), tokens(&g, 1), tokens(&g, 0)), (None, vec![(1, 1); 2], vec![]), "{:?}", g.log);
    // (Under their control, so it's their Season that counts.)
    for (who, officers) in [(0, 2), (1, 4)] {
        let mut g = table(&d, 2);
        put(&mut g, who, season);
        put(&mut g, 1, ox);
        mode(0);
        cast(&mut g, n("Impossible"), plain());
        assert_eq!(tokens(&g, 1).len(), officers, "P{who}'s Season");
    }

    // Khaaan!: what survives it is exiled if it dies later this turn, but not next turn.
    for later in [false, true] {
        let mut g = table(&d, 1);
        let foe = put(&mut g, 1, ox);
        cast(&mut g, n("Khaa"), CastOpts { x: Some(2), ..plain() });
        assert!(g.idx(foe).is_some_and(|i| g.perms[i].damage < 9 && g.perms[i].damage > 0), "{:?}", g.log);
        if later {
            g.cleanup(0);
        }
        kill(&mut g, foe);
        assert_eq!((g.players[1].exile.len(), g.players[1].graveyard.len()), (!later as usize, later as usize));
    }

    // (Even with X = 0.)
    let mut g = table(&d, 1);
    let foe = put(&mut g, 1, ox);
    cast(&mut g, n("Khaa"), CastOpts { x: Some(0), ..plain() });
    assert_eq!(perm(&g, foe).damage, 0);
    kill(&mut g, foe);
    assert_eq!(g.players[1].exile, [ox], "{:?}", g.log);

    // The opponent gives up a card, not the token they'd rather lose.
    let mut g = table(&d, 0);
    let (t, foe) = (token(&mut g, 1, 1), put(&mut g, 1, ox));
    put(&mut g, 0, n("In the Pale"));
    assert_eq!((g.idx(t).is_some(), g.idx(foe)), (true, None), "{:?}", g.log);
    let mut g = table(&d, 0);
    let saga = put(&mut g, 0, n("The Wrath"));
    let (t, foe) = (token(&mut g, 1, 1), put(&mut g, 1, ox));
    trigger(&mut g, saga, "iii — ");
    assert_eq!((g.idx(t).is_some(), g.idx(foe)), (true, None), "{:?}", g.log);
    let mut g = table(&d, 1);
    let foe = put(&mut g, 1, golem);
    let t = g.make_item(1, "clue").unwrap();
    mode(1);
    cast(&mut g, n("Dathon"), plain());
    assert_eq!((g.idx(t).is_some(), g.idx(foe)), (true, None), "{:?}", g.log);

    // Common Goal: the creature deals the damage, so its lifelink counts.
    let mut g = table(&d, 1);
    put(&mut g, 0, leech);
    let foe = put(&mut g, 1, ox);
    cast(&mut g, n("Common"), plain());
    let hit = perm(&g, foe).damage as i32;
    assert!(hit > 0);
    assert_eq!(life(&g, 0), hit, "{:?}", g.log);

    // First Contact: another spell came first.
    let mut g = table(&d, 4);
    cast(&mut g, RITE, plain());
    cast(&mut g, n("First"), plain());
    assert_eq!(life(&g, 0), 0, "{:?}", g.log);
}

#[test]
fn permanents_that_ask_how_many_and_whose() {
    let names = [
        "Sarek, Federation Ambassador",
        "The Naked Time",
        "The Inner Light",
        "Kira Nerys, Firebrand",
        "Worf, Honor-Bound Warrior",
        "Peace in Our Time",
        "Dr. McCoy, Surly Surgeon",
        "Vengeance Mission",
    ];
    let kinds = ["Elf Druid Scout Bard", "Goblin Wizard Pirate Monk", "Human Knight Rogue Bear Cat"];
    let mut more: Vec<Card> =
        kinds.iter().map(|t| card(&t[..4], "{1}", &format!("Creature — {t}"), "", Some(("1", "1")))).collect();
    more.push(card("Angel", "{5}", "Enchantment", "You can't lose the game and your opponents can't win the game.", None));
    let d = deck_and(&names, more);
    let n = |name| at(&names, name);
    // Sarek: two types himself, ten in all are two cards; fifteen are three, and the counters.
    let mut g = table(&d, 0);
    let sarek = put(&mut g, 0, n("Sarek"));
    put(&mut g, 0, 15);
    put(&mut g, 0, 16);
    phase(&mut g, 0, Phase::Combat);
    assert_eq!((drawn(&g, 0), pt(&g, sarek)), (2, (0, 5)), "{:?}", g.log);
    put(&mut g, 0, 17);
    phase(&mut g, 0, Phase::Combat);
    assert_eq!((drawn(&g, 0), pt(&g, sarek)), (5, (2, 7)), "{:?}", g.log);

    // The Naked Time II and The Inner Light II go off each time, that turn.
    let mut g = table(&d, 0);
    let saga = put(&mut g, 0, n("The Naked"));
    trigger(&mut g, saga, "ii — ");
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
    assert_eq!([pt(&g, a), pt(&g, b)], [(3, 3); 2]);
    let mut g = table(&d, 0);
    let saga = put(&mut g, 0, n("The Inner"));
    let cub = put(&mut g, 0, CUB);
    trigger(&mut g, saga, "ii — ");
    for cards in [2, 5] {
        g.later_hit(cub, cards - drawn(&g, 0) as i32);
        g.run_pending();
        assert_eq!(drawn(&g, 0), cards as usize);
    }

    // Kira: an opponent's attacker isn't yours.
    let mut g = table(&d, 0);
    put(&mut g, 0, n("Kira"));
    let theirs = put(&mut g, 1, CUB);
    g.active = 1;
    attacks(&mut g, theirs, Def::Player(0), 0);
    let fresh = put(&mut g, 0, CUB);
    assert_eq!((perm(&g, fresh).attacking, perm(&g, fresh).tapped), (false, false));

    // Worf doubles the power he has, counters included.
    let mut g = table(&d, 0);
    let worf = put(&mut g, 0, n("Worf"));
    let i = g.idx(worf).unwrap();
    g.add_counters(i, 3);
    let big = token(&mut g, 0, 4);
    g.recalc();
    assert_eq!(pt(&g, worf), (4, 4));
    g.in_combat = true;
    let i = g.idx(big).unwrap();
    g.perms[i].attacking = true;
    g.emit(super::compile::Ev::OthersAttack, 0, Some(big));
    g.run_pending();
    g.recalc();
    assert_eq!(pt(&g, worf), (8, 4), "{:?}", g.log);

    // Peace in Our Time: no win against someone who can't lose.
    let mut g = table(&d, 0);
    let m = put(&mut g, 0, n("Peace"));
    let i = g.idx(m).unwrap();
    g.perms[i].other_counters = 12;
    put(&mut g, 1, 18);
    trigger(&mut g, m, "at the beginning of your upkeep");
    assert!(g.players[1].alive, "{:?}", g.log);

    // McCoy: healed of deathtouch too, so the next point of damage doesn't kill.
    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, n("Dr. McCoy"));
    let i = g.idx(cub).unwrap();
    (g.perms[i].damage, g.perms[i].deathtouched) = (1, true);
    g.sba();
    assert_eq!((pt(&g, cub), perm(&g, cub).damage), ((2, 2), 0), "{:?}", g.log);
    let i = g.idx(cub).unwrap();
    g.perms[i].damage = 1;
    g.sba();
    assert!(g.idx(cub).is_some(), "{:?}", g.log);

    // Vengeance Mission: its only target gained hexproof, so not even the counter happens.
    for hexproof in [false, true] {
        let mut g = table(&d, 0);
        let m = put(&mut g, 0, n("Vengeance"));
        let first = ability_of(&g, m, |a| a.text.contains("put a quest counter on ~"));
        let slots = [vec![super::state::player_subject(1)]].into();
        g.ext.step_now = vec![(first as u16 + 1, Announced { slots, ..Default::default() })];
        if hexproof {
            g.ext.later.shielded = 1 << 1;
        }
        let card = g.perms[g.idx(m).unwrap()].card.unwrap();
        g.resolve_pending(pending_of(m, card, first as u16));
        let i = g.idx(m).unwrap();
        assert_eq!((g.perms[i].other_counters, life(&g, 1)), if hexproof { (0, 0) } else { (1, -1) }, "{:?}", g.log);
    }
}

/// Ability `k` of permanent `id`, on its way to resolve.
pub(super) fn pending_of(id: u32, card: CardRef, k: u16) -> Pending {
    Pending {
        ctrl: 0,
        source: Some(id),
        card,
        back: false,
        ability: k,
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
