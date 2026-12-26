//! Choosing blocks (`ai::block`): copies play on from them as the game does, the ones on offer are
//! legal, and what the network is told of them is what comes of them.
use super::ai::block::{SEEN, WAYS, told};
use super::ai::declare_blocks;
use super::state::Game;
use super::tests::{attack_on, card, prep, put};
use super::{Prepared, play};
use crate::analysis::Rng;
use crate::db::CardDb;

/// A copy made while blocks are chosen, given the same blocks, ends as the game does.
#[test]
fn a_copy_plays_on_from_the_blocks() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let ds: Vec<Prepared> = crate::table::peer_decks(&db)[..4].iter().map(|d| Prepared::new(d, &db)).collect();
    let refs: Vec<&Prepared> = ds.iter().collect();
    let mut all = 0;
    for seed in 0..6 {
        let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(seed));
        SEEN.set(Some(Vec::new()));
        let won = play(&mut g);
        for (n, x) in SEEN.take().unwrap().into_iter().enumerate() {
            assert_eq!(x, (Some(won), g.round, g.next_id, g.tick), "game {seed}, choice {n}");
            all += 1;
        }
    }
    assert!(all > 50, "{all}");
}

/// Every set of blocks on offer can be made, no two are alike, and the first is the bot's own.
#[test]
fn blocks_on_offer_are_legal_and_different() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let ds: Vec<Prepared> = crate::table::peer_decks(&db)[..4].iter().map(|d| Prepared::new(d, &db)).collect();
    let refs: Vec<&Prepared> = ds.iter().collect();
    let mut seen = 0;
    for seed in 1..4 {
        let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(seed));
        g.mains = Some(Vec::new());
        play(&mut g);
        // (Whoever is to play attacks the next player with everything.)
        for g in g.mains.take().unwrap() {
            let (a, d) = (g.active, g.opponents(g.active)[0]);
            let all: Vec<u32> = (0..g.perms.len()).filter(|&i| g.perms[i].ctrl as usize == a && g.can_attack(i)).map(|i| g.perms[i].id).collect();
            let attacks = attack_on(&all, d);
            let mut own = declare_blocks(&g, d, &attacks);
            own.sort_unstable();
            let ways = told(&g, d, &attacks, &own);
            assert!(ways.len() <= WAYS);
            let mut sets = Vec::new();
            for (k, (mut b, f)) in ways.into_iter().enumerate() {
                b.sort_unstable();
                assert!(k > 0 || b == own);
                assert!(f.iter().all(|x| x.is_finite()));
                for &(x, y) in &b {
                    assert!(g.perms[g.idx(x).unwrap()].ctrl as usize == d && g.can_block(g.idx(x).unwrap(), g.idx(y).unwrap()));
                    assert!(b.iter().filter(|z| z.0 == x).count() <= g.max_blocks(g.idx(x).unwrap()));
                }
                assert!(!sets.contains(&b), "{b:?} twice");
                sets.push(b);
            }
            seen += sets.len();
        }
    }
    assert!(seen > 200, "{seen} sets of blocks");
}

/// What the network is told of a 7/7 coming at a 2/6 and a 2/2, by hand.
#[test]
fn the_network_is_told_what_the_blocks_come_to() {
    let c = |n: &str, p: &str, t: &str| card(n, "{3}{G}", "Creature — Beast", "", Some((p, t)));
    let d = prep(&[c("Giant", "7", "7"), c("Ox", "2", "6"), c("Bear", "2", "2")]);
    let mut g = super::tests::game(&[&d, &d, &d]);
    g.active = 0;
    g.players[1].life = 7;
    let giant = put(&mut g, 0, 0);
    let (ox, bear) = (put(&mut g, 1, 1), put(&mut g, 1, 2));
    let ways = told(&g, 1, &attack_on(&[giant], 1), &Vec::new());
    let of = |b: &[(u32, u32)]| ways.iter().find(|x| x.0 == b).unwrap_or_else(|| panic!("{b:?}")).1;
    // Nobody blocks: 7 damage at 7 life, nothing dies.
    let none = of(&[]);
    assert_eq!([none[7], none[8], none[9], none[11], none[13]], [0.35, 1.0, 1.0, 0.0, 0.0]);
    // The bear jumps in front: nothing gets through, it dies for nothing, the ox is left.
    let chump = of(&[(bear, giant)]);
    assert_eq!([chump[7], chump[9], chump[12], chump[13], chump[26], chump[36]], [0.0, 0.0, 0.2, 0.0, 0.1, 0.2]);
    assert_eq!([chump[40], chump[46], chump[48], chump[49]], [0.7, 0.2, 1.0, 0.0]);
    let _ = ox;
}
