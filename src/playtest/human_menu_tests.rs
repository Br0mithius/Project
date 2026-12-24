//! Tests of what the Play tab offers (which ways to cast a spell) and of how its choices name
//! their permanents; see `human_tests` for the rest.

use super::human::{Answer, Ask};
use super::human_tests::human;
use super::tests::*;
use super::*;
use crate::card::Card;

/// The labels offered in a main phase with `board` in play and `hand` in hand.
fn offered(d: &Prepared, board: &[u16], hand: u16) -> Vec<String> {
    let mut g = game(&[d, d]);
    g.active = 0;
    for &c in board {
        put(&mut g, 0, c);
    }
    put(&mut g, 1, 0);
    g.recalc();
    g.players[0].hand = vec![hand];
    let asks = human(&mut g, |_, _| Answer::Pass);
    g.human_main(0, false);
    let asks = asks.borrow();
    asks.iter()
        .find_map(|a| match a {
            Ask::Act { actions, .. } => Some(actions.iter().map(|a| a.label.clone()).collect()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Teamwork, convoke and improvise are offered only with something to tap for them.
#[test]
fn helped_casts_are_offered_only_with_helpers() {
    let ape = |name: &str, p: &str| card(name, "{G}", "Creature — Ape", "", Some((p, p)));
    let d = prep(&[
        ape("Cub", "1"),
        ape("Kodiak", "4"),
        card("Smash", "{0}", "Sorcery", "Teamwork 4\nYou gain 1 life. If this spell was cast using teamwork, you gain 5 life instead.", None),
        card("Rally", "{0}", "Sorcery", "You gain 1 life.", None),
        card("March", "{1}", "Sorcery", "Convoke\nYou gain 1 life.", None),
        card("Wastes", "", "Land", "{T}: Add {C}.", None),
        db().get("Ironheart, Clever Champion").unwrap().clone(),
        card("Bolt", "{1}", "Sorcery", "You gain 1 life.", None),
        card("Idol", "{1}", "Artifact", "", None),
    ]);
    for (board, hand, how, there) in [
        (vec![], 2, "with teamwork", false),
        (vec![0], 2, "with teamwork", false),
        (vec![1], 2, "with teamwork", true),
        (vec![5], 4, "with convoke", false),
        (vec![5, 0], 4, "with convoke", true),
        (vec![5, 8], 7, "with improvise", false),
        (vec![8, 6], 7, "with improvise", true),
        (vec![], 3, "with", false),
    ] {
        let labels = offered(&d, &board, hand);
        assert!(!labels.is_empty() || there, "{board:?} {hand}");
        assert_eq!(labels.iter().any(|l| l.contains(how)), there, "{board:?} {how}: {labels:?}");
    }
}

/// Two creatures that look alike, only one of which can be chosen: the question says which
/// permanent each option is.
#[test]
fn a_choice_names_its_permanents_by_id() {
    let d = prep(&[
        card("Wolf", "{G}", "Creature — Wolf", "", Some(("2", "2"))),
        card("Zap", "{R}", "Sorcery", "Zap deals 2 damage to any target.", None),
        card("Doom", "{B}", "Sorcery", "Destroy target creature.", None),
    ]);
    for spell in [1, 2] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let wolves = [0; 3].map(|_| put(&mut g, 1, 0));
        let i = g.idx(wolves[0]).unwrap();
        g.perms[i].grant_eot(HEXPROOF, 1);
        g.recalc();
        let asks = human(&mut g, move |ask, _| match ask {
            Ask::Pick { perms, .. } => {
                let k = perms.iter().position(|&x| x == Some(wolves[2]));
                Answer::Pick(vec![k.expect("the third Wolf is a choice")])
            }
            _ => Answer::Auto,
        });
        g.players[0].hand = vec![spell];
        assert!(g.cast(0, Src::Hand(0), CastOpts { free: true, ..Default::default() }));
        g.run_pending();
        g.sba();
        assert_eq!(wolves.map(|w| g.idx(w).is_some()), [true, true, false]);
        let asks = asks.borrow();
        let Some(Ask::Pick { options, perms, .. }) = asks.iter().find(|a| matches!(a, Ask::Pick { .. })) else {
            panic!("asked for the target")
        };
        assert_eq!(options.len(), perms.len());
        assert!(!perms.contains(&Some(wolves[0])));
        // (A player isn't a permanent.)
        for (o, x) in options.iter().zip(perms) {
            assert_eq!(x.is_some(), o.starts_with("Wolf"), "{o}");
        }
    }
}

/// Two planeswalkers that look alike: the attack question says which permanent each defender is.
#[test]
fn defenders_name_their_planeswalkers_by_id() {
    let d = prep(&[
        card("Ape", "{G}", "Creature — Ape", "", Some(("2", "2"))),
        card("Sage", "{3}", "Planeswalker — Sage", "+1: You gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ape = put(&mut g, 0, 0);
    let sages = [0; 2].map(|_| {
        let i = g.enter_card(1, 1, 1, false).unwrap();
        g.perms[i].loyalty = 5;
        g.perms[i].id
    });
    human(&mut g, move |ask, _| match ask {
        Ask::Attack { defenders, walkers, .. } => {
            assert_eq!((defenders.len(), walkers[0]), (walkers.len(), None));
            Answer::Attacks(vec![(ape, walkers.iter().position(|&w| w == Some(sages[1])).unwrap())])
        }
        _ => Answer::Auto,
    });
    g.combat(0);
    assert_eq!(sages.map(|s| perm(&g, s).loyalty), [5, 3]);
}

/// "Counter that spell unless its controller pays {2}": a person without the mana isn't asked
/// to pay; one with it is.
#[test]
fn a_tax_that_cant_be_paid_isnt_asked_for() {
    let d = prep(&[Card::basic_land("Island", 'U')]);
    for n in [1, 2] {
        let mut g = game(&[&d, &d]);
        lands(&mut g, 0, n, 'U');
        let asks = human(&mut g, |ask, _| match ask {
            Ask::YesNo { .. } => Answer::Yes(true),
            _ => Answer::Auto,
        });
        assert_eq!(g.pay_soft_counter(0, 1, "Leak", "Ape", 2), n == 2);
        assert_eq!(asks.borrow().is_empty(), n == 1);
    }
}

/// Vizier of the Menagerie: the person is offered the creature on top of their library, and
/// casts it from there; not another card, and not without the Vizier.
#[test]
fn a_creature_on_top_of_the_library_is_offered() {
    let d = prep(&[
        db().get("Vizier of the Menagerie").unwrap().clone(),
        card("Ape", "{G}", "Creature — Ape", "", Some(("2", "2"))),
        card("Rally", "{G}", "Sorcery", "You gain 1 life.", None),
        Card::basic_land("Forest", 'G'),
    ]);
    for (vizier, top, there) in [(true, 1, true), (true, 2, false), (false, 1, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 1, 'G');
        if vizier {
            put(&mut g, 0, 0);
        }
        g.recalc();
        g.players[0].library = vec![3, top].into();
        human(&mut g, |ask, _| match ask {
            Ask::Act { actions, .. } => actions
                .iter()
                .position(|a| a.label.contains("from the top of your library"))
                .map_or(Answer::Pass, Answer::AutoTap),
            _ => Answer::Auto,
        });
        g.human_main(0, false);
        assert_eq!(g.players[0].library.len(), 2 - there as usize, "{vizier} {top}");
        assert_eq!(g.perms.iter().any(|x| g.perm_name(x) == "Ape"), there);
    }
}

/// Hints replay a play by its place in the menu after reshuffling the libraries: a top card
/// the player may look at stays, so the menu does too. Without the Vizier it is shuffled in.
#[test]
fn a_reshuffle_keeps_the_top_card_its_owner_can_see() {
    let d = prep(&[
        db().get("Vizier of the Menagerie").unwrap().clone(),
        card("Ape", "{G}", "Creature — Ape", "", Some(("2", "2"))),
        card("Rally", "{G}", "Sorcery", "You gain 1 life.", None),
        Card::basic_land("Forest", 'G'),
        db().get("Ka-Zar of the Savage Land").unwrap().clone(),
    ]);
    for holder in [None, Some(0), Some(4)] {
        for top in [1, 2, 3] {
            // (Everything else in the library is of the other kinds.)
            let rest: Vec<u16> = [1, 2, 3].into_iter().filter(|&c| c != top).collect();
            let mut library = rest.repeat(10);
            library.push(top);
            let mut kept = 0;
            for seed in 0..20 {
                let mut g = game(&[&d, &d]);
                g.active = 0;
                lands(&mut g, 0, 1, 'G');
                if let Some(h) = holder {
                    put(&mut g, 0, h);
                    put(&mut g, 1, h);
                }
                g.players[0].hand = vec![2];
                for p in 0..2 {
                    g.players[p].library = library.clone().into();
                }
                human(&mut g, |_, _| Answer::Pass);
                let before = g.menu(0);
                g.reshuffle(seed, Some(0));
                assert_eq!(g.players[0].library.len(), library.len());
                if holder.is_some() {
                    assert_eq!(g.menu(0), before, "{holder:?} {top}");
                }
                // (An opponent's top card is theirs to know: always shuffled.)
                kept += (g.players[0].library.last() == Some(&top)) as u32;
                assert_ne!(g.players[1].library.to_vec(), library);
            }
            assert_eq!(kept == 20, holder.is_some(), "{holder:?} {top}: {kept}");
        }
    }
}
