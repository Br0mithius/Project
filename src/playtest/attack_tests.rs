//! The learned attack (`ai::attack`): its network file, that the board it works on and the
//! attack it declares are the same, and that it plays by default.
use super::ai::attack::{self, CAND, STATE, Way};
use super::ai::{declare_attacks, exp};
use super::combat::Def;
use super::state::Game;
use super::{Prepared, play};
use crate::analysis::Rng;
use crate::db::CardDb;

/// A game's log, after `each` main phase of it was looked at.
fn game(flags: exp::Bits, seed: u64, each: impl FnMut(&Game)) -> Vec<String> {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let decks = crate::table::peer_decks(&db);
    let ds: Vec<Prepared> = decks[..4]
        .iter()
        .map(|d| {
            let mut p = Prepared::new(d, &db);
            p.ai_flags = flags;
            p
        })
        .collect();
    let refs: Vec<&Prepared> = ds.iter().collect();
    let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(seed));
    g.log = Some(Vec::new());
    g.mains = Some(Vec::new());
    play(&mut g);
    g.mains.take().unwrap().iter().for_each(each);
    g.log.take().unwrap()
}

/// The app's network reads whole, and what it says is a number.
#[test]
fn the_shipped_attack_network_reads() {
    let n = attack::net();
    assert!(n.score(&n.start(&[0.5; STATE], &[0.5; CAND]), &[0.5; CAND]).is_finite());
}

/// It plays by default, the bit turns it off, and a game is the same every time.
#[test]
fn the_learned_attack_is_on_and_the_bit_turns_it_off() {
    let learned = |log: &[String]| log.iter().filter(|l| l.contains("has learned a better one")).count();
    let on = game(0, 5, |_| ());
    assert!(learned(&on) > 0);
    assert_eq!(on, game(0, 5, |_| ()));
    assert_eq!(learned(&game(exp::ATTACK_NET, 5, |_| ())), 0);
}

/// Every attack on offer is one the creatures may make, no two are alike, the first is the
/// bot's own, and creatures that must attack are in all of them.
#[test]
fn attacks_on_offer_are_legal_and_different() {
    let mut seen = 0;
    for seed in 1..4 {
        game(0, seed, |g| {
            let p = g.active;
            let own = declare_attacks(g, p);
            let ways = attack::ways(g, p, &own);
            assert!(ways.is_empty() || ways[0] == Way::Own);
            let mut all = Vec::new();
            for &w in &ways {
                let mut a = attack::attackers(g, p, &own, w);
                a.sort_by_key(|x| x.0);
                for &(id, d) in &a {
                    let i = g.idx(id).unwrap();
                    assert!(g.perms[i].ctrl as usize == p && g.can_attack(i));
                    let may = |o: usize| o != p && g.may_attack_player(i, o);
                    assert!(matches!(d, Def::Walker(_)) || matches!(d, Def::Player(o) if may(o)));
                }
                for x in own.iter().filter(|x| g.must_attack(g.idx(x.0).unwrap())) {
                    assert!(a.iter().any(|y| y.0 == x.0));
                }
                assert!(!all.contains(&a), "{w:?} twice");
                all.push(a);
            }
            seen += all.len();
        });
    }
    assert!(seen > 200, "{seen} attacks");
}
