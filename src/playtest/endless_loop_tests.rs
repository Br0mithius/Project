//! Loops of mandatory actions that nobody can stop: the game is a draw (CR 104.4b).
use super::tests::*;
use super::*;

/// Two players with a Head of the Hunt ("if a creature an opponent controls would die, exile it
/// instead. When you do, create a 2/2 Wolf"), while two M.O.D.O.K.s (-1/-1 for each other's
/// opponents' creatures) make every Wolf 0/0: each Wolf that goes brings the other player one.
/// Before, the game never came back from this.
#[test]
fn wolves_that_die_for_ever_are_a_draw() {
    let real = |n: &str| db().get(n).unwrap().clone();
    let d = prep(&[real("M.O.D.O.K."), real("Head of the Hunt"), card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    for modoks in [1, 2] {
        let mut g = game(&[&d, &d, &d, &d]);
        g.active = 0;
        for p in 0..modoks {
            put(&mut g, p, 0);
        }
        put(&mut g, 2, 1);
        put(&mut g, 3, 1);
        let cub = put(&mut g, 2, 2);
        if modoks == 1 {
            // (With one, a Wolf is a 1/1 and stays.)
            let i = g.idx(cub).unwrap();
            g.destroy(i);
            g.run_pending();
            g.sba();
            let wolves = |p: usize| g.perms.iter().filter(|x| x.is_token() && x.ctrl as usize == p).count();
            assert_eq!([0, 1, 2, 3].map(wolves), [0, 0, 0, 1]);
            assert_eq!(g.alive_count(), 4);
        } else {
            assert_eq!(g.alive_count(), 0, "nobody is left, nobody won");
        }
    }
}
