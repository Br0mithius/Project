//! Choosing blocks (`ai::block`): copies play on from them as the game does, the ones on offer are
//! legal, and what the network is told of them is what comes of them.
use super::ai::block::{self, CAND, SEEN, STATE, WAYS, told};
use super::ai::{declare_blocks, exp};
use super::combat::Attack;
use super::human::{Answer, Ask};
use super::human_tests::human;
use super::state::Game;
use super::tests::{attack_on, card, prep, put};
use super::{Prepared, play};
use crate::analysis::Rng;
use crate::db::CardDb;

/// A copy made while blocks are chosen, given the same blocks, ends as the game does, also when it is
/// the second defender's turn to block (five seats, league decks: that comes up).
#[test]
fn a_copy_plays_on_from_the_blocks() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let db = CardDb::load(&dir.join("data/cards.json")).unwrap();
    let mut files: Vec<_> = std::fs::read_dir(dir.join("league_data/decks")).unwrap().map(|x| x.unwrap().path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "txt"));
    files.sort();
    let ds: Vec<Prepared> = files.iter().map(|f| Prepared::new(&crate::deck::Deck::load(f, &db).unwrap(), &db)).collect();
    let (mut all, mut second) = (0, 0);
    for seed in 0..8 {
        let refs: Vec<&Prepared> = (0..5).map(|k| &ds[(seed * 3 + k * 2) % ds.len()]).collect();
        let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(seed as u64));
        SEEN.set(Some(Vec::new()));
        let won = play(&mut g);
        for (n, (at, x)) in SEEN.take().unwrap().into_iter().enumerate() {
            assert_eq!(x, (Some(won), g.round, g.next_id, g.tick), "game {seed}, choice {n}");
            all += 1;
            second += usize::from(at > 0);
        }
    }
    assert!(all > 50 && second > 3, "{all}, {second} of them the second defender's");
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
            let a = g.active;
            // (Nobody is left once the game is won.)
            let Some(&d) = g.opponents(a).first() else { continue };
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
    put(&mut g, 1, 1);
    let bear = put(&mut g, 1, 2);
    let ways = told(&g, 1, &attack_on(&[giant], 1), &Vec::new());
    let of = |b: &[(u32, u32)]| ways.iter().find(|x| x.0 == b).unwrap_or_else(|| panic!("{b:?}")).1;
    // Nobody blocks: 7 damage at 7 life, nothing dies.
    let none = of(&[]);
    assert_eq!([none[7], none[8], none[9], none[11], none[13]], [0.35, 1.0, 1.0, 0.0, 0.0]);
    // The bear jumps in front: nothing gets through, it dies for nothing, the ox is left.
    let chump = of(&[(bear, giant)]);
    assert_eq!([chump[7], chump[9], chump[12], chump[13], chump[26], chump[36]], [0.0, 0.0, 0.2, 0.0, 0.1, 0.2]);
    assert_eq!([chump[40], chump[46], chump[48], chump[49]], [0.7, 0.2, 1.0, 0.0]);
}

/// The app's network reads whole, plays by default, and the bit turns it off.
#[test]
fn the_learned_blocks_are_on_and_the_bit_turns_them_off() {
    let n = block::net();
    assert!(n.score(&n.start(&[0.5; STATE], &[0.5; CAND]), &[0.5; CAND]).is_finite());
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let log = |flags| {
        let deck = |d| {
            let mut p = Prepared::new(d, &db);
            p.ai_flags = flags;
            p
        };
        let ds: Vec<Prepared> = crate::table::peer_decks(&db)[..4].iter().map(deck).collect();
        let refs: Vec<&Prepared> = ds.iter().collect();
        let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(5));
        g.log = Some(Vec::new());
        play(&mut g);
        g.log.take().unwrap()
    };
    let learned = |log: &[String]| log.iter().filter(|l| l.contains("block: has learned a better one")).count();
    let on = log(0);
    assert!(learned(&on) > 0);
    assert_eq!(on, log(0));
    assert_eq!(learned(&log(exp::BLOCK_NET)), 0);
}

/// Our 2/6 and 2/2 (seat 1) facing a 7/7 and a 3/3.
fn facing(d: &Prepared) -> (Game<'_>, Vec<Attack>) {
    let mut g = super::tests::game(&[d, d, d]);
    g.active = 0;
    let atts = [put(&mut g, 0, 0), put(&mut g, 0, 3)];
    put(&mut g, 1, 1);
    put(&mut g, 1, 2);
    (g, attack_on(&atts, 1))
}

fn facing_deck() -> Prepared {
    let c = |n: &str, p: &str, t: &str| card(n, "{3}{G}", "Creature — Beast", "", Some((p, t)));
    prep(&[c("Giant", "7", "7"), c("Ox", "2", "6"), c("Bear", "2", "2"), c("Boar", "3", "3")])
}

/// The shipped network's ratings of one position: they change with the network, or with anything
/// it is told. (After a new network or input on purpose: put in the new numbers.)
#[test]
fn ratings_of_one_position_stay_the_same() {
    let d = facing_deck();
    let (g, atts) = facing(&d);
    let got = block::rated(&g, 1, &atts, &Vec::new());
    let want = [22.22277, 21.602037, 7.8337836, -3.9678354, 6.6259875, 30.45162, 2.6561427];
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-4), "{got:?}");
}

/// The Play tab suggests the network's blocks, also where the bot's own were others.
#[test]
fn the_play_tab_suggests_the_learned_blocks() {
    let d = facing_deck();
    let mut other = 0;
    for life in [3, 5, 8, 12, 20, 30, 40] {
        let (mut g, atts) = facing(&d);
        g.players[1].life = life;
        let own = declare_blocks(&g, 1, &atts);
        let best = block::choose(&g, 1, &atts, own.clone());
        other += usize::from(best != own);
        // (`human` sits at seat 0: the blocks asked for are seat 1's.)
        human(&mut g, |ask, _| match ask {
            Ask::Block { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        assert_eq!(g.human_blocks(1, &atts), best, "at {life} life");
    }
    assert!(other > 0, "never another than the bot's own");
}

/// At low life, against everything the player to play has, blocks that let us die are never picked
/// where the bot's own keep us alive. (The network alone does in game 2, at 9 life.)
#[test]
fn the_network_never_gives_up_a_life_the_bot_would_save() {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
    let db = CardDb::load(&dir.join("cards.json")).unwrap();
    let ds: Vec<Prepared> = crate::table::peer_decks(&db)[..4].iter().map(|d| Prepared::new(d, &db)).collect();
    let refs: Vec<&Prepared> = ds.iter().collect();
    let sorted = |b: &[(u32, u32)]| {
        let mut b = b.to_vec();
        b.sort_unstable();
        b
    };
    let mut changed = 0;
    for seed in 1..5 {
        let mut g = Game::new(&refs, &crate::db::Rules::default(), Rng::new(seed));
        g.mains = Some(Vec::new());
        play(&mut g);
        for mut g in g.mains.take().unwrap() {
            let a = g.active;
            let all: Vec<u32> = (0..g.perms.len()).filter(|&i| g.perms[i].ctrl as usize == a && g.can_attack(i)).map(|i| g.perms[i].id).collect();
            for (d, life) in g.opponents(a).into_iter().flat_map(|d| [(d, 2), (d, 5), (d, 9)]) {
                g.players[d].life = life;
                let attacks = attack_on(&all, d);
                let own = declare_blocks(&g, d, &attacks);
                let picked = block::choose(&g, d, &attacks, own.clone());
                if picked == own {
                    continue;
                }
                changed += 1;
                let ways = told(&g, d, &attacks, &own);
                // (Out of life, or 21 damage from a commander.)
                let dies = |b: &[(u32, u32)]| {
                    let f = ways.iter().find(|x| sorted(&x.0) == sorted(b)).unwrap().1;
                    f[block::LETHAL] + f[block::OTHER_LETHAL] > 0.0
                };
                assert!(!dies(&picked) || dies(&own), "game {seed}, round {}, seat {d} at {life} life", g.round);
            }
        }
    }
    assert!(changed > 200, "{changed}");
}

/// Damage a commander has already done counts, and so do poison counters: a hit that would be the end
/// is blocked, by the bot as by the network.
#[test]
fn earlier_commander_damage_and_poison_count() {
    let c = |n: &str, text: &str, s: &str| card(n, "{3}{G}", "Creature — Beast", text, Some((s, s)));
    let d = prep(&[c("Giant", "", "7"), c("Bear", "", "2"), c("Infector", "Infect", "4")]);
    for (attacker, poison) in [(0, 0), (2, 7)] {
        let mut g = super::tests::game(&[&d, &d, &d]);
        g.active = 0;
        let x = put(&mut g, 0, attacker);
        put(&mut g, 1, 1);
        let i = g.idx(x).unwrap();
        if attacker == 0 {
            g.perms[i].commander = 1;
            g.players[1].cmd_damage[0][1] = 15;
        }
        g.players[1].poison = poison;
        let attacks = attack_on(&[x], 1);
        let own = declare_blocks(&g, 1, &attacks);
        let ways = told(&g, 1, &attacks, &own);
        let dies = |b: usize| ways.iter().find(|w| w.0.len() == b).unwrap().1[block::OTHER_LETHAL];
        assert_eq!((dies(0), dies(1)), (1.0, 0.0), "attacker {attacker}");
        assert_eq!(block::choose(&g, 1, &attacks, own).len(), 1, "attacker {attacker}");
        // Infect takes no life.
        assert_eq!(ways.iter().find(|w| w.0.is_empty()).unwrap().1[7], if attacker == 0 { 0.35 } else { 0.0 });
    }
}

/// An attacker that only one creature may block never gets a second one.
#[test]
fn one_blocker_where_only_one_may_block() {
    let c = |n: &str, text: &str, p: &str, t: &str| card(n, "{3}{G}", "Creature — Beast", text, Some((p, t)));
    let d = prep(&[c("Tiger", "Tiger can't be blocked by more than one creature.", "5", "5"), c("Giant", "", "7", "7"), c("Ox", "", "4", "6")]);
    for life in [3, 10, 20, 40] {
        let mut g = super::tests::game(&[&d, &d, &d]);
        g.active = 0;
        g.players[1].life = life;
        let tiger = put(&mut g, 0, 0);
        put(&mut g, 1, 1);
        put(&mut g, 1, 2);
        let attacks = attack_on(&[tiger], 1);
        let own = declare_blocks(&g, 1, &attacks);
        assert!(block::choose(&g, 1, &attacks, own).len() < 2, "at {life} life");
    }
}

/// The highest rated is what is declared, and letting an attacker through takes away its blockers alone.
#[test]
fn the_highest_rated_blocks_are_declared() {
    let d = facing_deck();
    let mut less = 0;
    for life in [4, 8, 12, 20, 30, 40] {
        let (mut g, attacks) = facing(&d);
        g.players[1].life = life;
        // (Two blocks to start from, whatever the bot would do.)
        let of = |g: &Game, p: u8| -> Vec<u32> { g.perms.iter().filter(|x| x.ctrl == p).map(|x| x.id).collect() };
        let (them, us) = (of(&g, 0), of(&g, 1));
        let own = vec![(us[0], them[0]), (us[1], them[1])];
        let ways = told(&g, 1, &attacks, &own);
        for x in [&own[..1], &own[1..]] {
            less += usize::from(ways.iter().any(|w| w.0 == x && w.1[2] == 1.0));
        }
        let rates = block::rated(&g, 1, &attacks, &own);
        let safe = |w: &[f32; CAND]| w[block::LETHAL] + w[block::OTHER_LETHAL] == 0.0;
        let best = (0..ways.len())
            .filter(|&k| safe(&ways[k].1) || !safe(&ways[0].1))
            .max_by(|&x, &y| rates[x].total_cmp(&rates[y]))
            .unwrap();
        assert_eq!(block::choose(&g, 1, &attacks, own.clone()), ways[best].0, "at {life} life");
    }
    assert_eq!(less, 12);
}
