//! The learned attack (`ai::attack`): its network file, that the board it works on and the
//! attack it declares are the same, and that it plays by default.
use super::ai::attack::{self, CAND, STATE, Way};
use super::ai::{declare_attacks, exp};
use super::combat::Def;
use super::state::Game;
use super::human::{Answer, Ask};
use super::human_tests::human;
use super::tests::{card, prep, put};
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
    let learned = |log: &[String]| log.iter().filter(|l| l.contains("attack: has learned a better one")).count();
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

/// Three seats: ours (seat 0) is a 5/5 and a 2/2, both opponents
/// have a 3/3 and a 4/4.
fn clash(d: &Prepared) -> (Game<'_>, Vec<(u32, Def)>) {
    let mut g = super::tests::game(&[d, d, d]);
    g.active = 0;
    let big = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    for p in [1, 2] {
        put(&mut g, p, 2);
        put(&mut g, p, 3);
    }
    (g, vec![(big, Def::Player(1))])
}

fn clash_deck() -> Prepared {
    let c = |n: &str, s: &str| card(n, "{3}{G}", "Creature — Beast", "", Some((s, s)));
    prep(&[c("Ape", "5"), c("Cub", "2"), c("Boar", "3"), c("Elk", "4")])
}

/// What the network is told of the blocks to expect and of the damage that could come back, in
/// a position worked out by hand.
#[test]
fn the_network_is_told_of_blocks_and_the_damage_back() {
    let d = clash_deck();
    let (mut g, own) = clash(&d);
    g.players[0].life = 10;
    let told = |g: &Game, way| attack::told(g, 0, &own, way).0;
    let (nobody, one, all) = (told(&g, Way::Nobody), told(&g, Way::Own), told(&g, Way::All(1)));
    // Nobody dies, nobody blocks and nothing gets through when nobody attacks.
    assert_eq!([nobody[11], nobody[14], nobody[15], nobody[17]], [0.0; 4]);
    // Everyone at player 1: one block, on our 2/2, which dies. The 5/5 would only eat its blocker,
    // so its 5 damage gets through.
    assert!((all[17] - 0.1).abs() < 1e-6, "blocks {}", all[17]);
    assert!((all[11] - 0.25).abs() < 1e-6, "through {}", all[11]);
    assert!((all[16] - 0.2).abs() < 1e-6, "lost {}", all[16]);
    assert!(all[14] > 0.0);
    // The more stay home and the fewer are hit, the less comes back.
    assert!(nobody[19] < one[19] && one[19] < all[19], "{} {} {}", nobody[19], one[19], all[19]);
    // At 3 life it is deadly.
    assert_eq!(all[20], 0.0);
    g.players[0].life = 3;
    assert_eq!(told(&g, Way::All(1))[20], 1.0);
}

/// The shipped network's ratings of one position: they change with the network, or with anything
/// it is told. (After a new network or input on purpose: put in the new numbers.)
#[test]
fn ratings_of_one_position_stay_the_same() {
    let d = clash_deck();
    let (g, own) = clash(&d);
    let ways = [Way::Own, Way::Nobody, Way::Move(2), Way::All(1), Way::Half(1)];
    let got = ways.map(|w| attack::told(&g, 0, &own, w).1);
    let want = [-10.838242f32, -18.03684, -12.075321, -39.03051, -20.973516];
    assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?}");
}

/// At 0 life or less, the creature whose "you can't lose the game" keeps us in stays home in every
/// attack made up here (`exp::HERALD_SAFE`).
#[test]
fn the_lifeline_stays_home_in_every_attack() {
    let text = "Flying\nYou can't lose the game and your opponents can't win the game.";
    let herald = card("Herald of Eternal Dawn", "{4}{W}{W}{W}", "Creature — Angel", text, Some(("6", "6")));
    let d = prep(&[herald, card("Ape", "{3}{G}", "Creature — Ape", "", Some(("5", "5")))]);
    for (life, goes) in [(-5, false), (5, true)] {
        let mut g = super::tests::game(&[&d, &d, &d]);
        g.active = 0;
        let h = put(&mut g, 0, 0);
        let ape = put(&mut g, 0, 1);
        g.players[0].life = life;
        let own = [(ape, Def::Player(1))];
        for w in [Way::All(1), Way::Past(1), Way::Half(1), Way::More(h, 1)] {
            let a = attack::attackers(&g, 0, &own, w);
            assert_eq!(a.iter().any(|x| x.0 == h), goes, "{w:?} at {life} life");
        }
    }
}

/// The Play tab suggests the network's attack, also where the bot's own was another.
#[test]
fn the_play_tab_suggests_the_learned_attack() {
    let mut other = 0;
    for seed in 1..4 {
        game(0, seed, |g| {
            let p = g.active;
            // (`human` sits at seat 0.)
            if p != 0 {
                return;
            }
            let mut g = g.copy();
            let own = declare_attacks(&g, p);
            let best = attack::choose(&g, p, own.clone());
            if best == own {
                return;
            }
            other += 1;
            human(&mut g, |ask, _| match ask {
                Ask::Attack { .. } => Answer::Auto,
                _ => Answer::Pass,
            });
            assert_eq!(g.human_attacks(p), best);
        });
    }
    assert!(other > 5, "{other} attacks where the two differ");
}
