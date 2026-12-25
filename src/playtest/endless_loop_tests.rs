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

/// How many Wolves each player has.
fn wolves(g: &Game) -> Vec<usize> {
    (0..g.players.len())
        .map(|p| g.perms.iter().filter(|x| x.is_token() && x.ctrl as usize == p).count())
        .collect()
}

/// One effect replaces a death, so two opposing Heads of the Hunt make one Wolf, not two
/// (CR 616.1). The creature's controller chooses: a Garruk or a Leyline of the Void makes none.
#[test]
fn one_death_makes_one_wolf() {
    let real = |n: &str| db().get(n).unwrap().clone();
    let d = prep(&[
        real("Head of the Hunt"),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        real("Garruk, Veiled Butcher"),
        card(
            "Leyline of the Void",
            "{2}{B}{B}",
            "Enchantment",
            "If a card would be put into an opponent's graveyard from anywhere, exile it instead.",
            None,
        ),
    ]);
    for (other, made) in [(None, 1), (Some(2), 0), (Some(3), 0)] {
        let mut g = game(&[&d, &d, &d, &d]);
        put(&mut g, 2, 0);
        put(&mut g, 3, 0);
        if let Some(c) = other {
            put(&mut g, 0, c);
        }
        let cub = put(&mut g, 1, 1);
        let i = g.idx(cub).unwrap();
        g.destroy(i);
        g.run_pending();
        g.sba();
        assert_eq!(wolves(&g).iter().sum::<usize>(), made, "with {other:?}: {:?}", wolves(&g));
        assert_eq!(g.players[1].exile.len(), 1, "the Cub is exiled in any case");
    }
}

/// Three Heads and two M.O.D.O.K.s: one Wolf goes and one comes, so this loop is seen too.
/// (With a Wolf for every Head they doubled each time, and the game never got to the limit.)
#[test]
fn three_heads_are_a_draw_too() {
    let real = |n: &str| db().get(n).unwrap().clone();
    let d = prep(&[real("M.O.D.O.K."), real("Head of the Hunt"), card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    let mut g = game(&[&d, &d, &d, &d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 1, 0);
    for p in 2..5 {
        put(&mut g, p, 1);
    }
    put(&mut g, 2, 2);
    assert_eq!(g.alive_count(), 0);
}

/// A creature exiled outright wouldn't have died: no Wolf (Swords to Plowshares, or its owner
/// leaving the game).
#[test]
fn an_exile_makes_no_wolf() {
    let real = |n: &str| db().get(n).unwrap().clone();
    let d = prep(&[real("Head of the Hunt"), card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    let mut g = game(&[&d, &d, &d]);
    put(&mut g, 2, 0);
    let cub = put(&mut g, 1, 1);
    put(&mut g, 0, 1);
    let i = g.idx(cub).unwrap();
    g.leave(i, Zone::Exile, true);
    g.players[0].life = 0;
    g.run_pending();
    g.sba();
    assert_eq!(g.players[1].exile.len(), 1);
    assert!(!g.players[0].alive && g.perms.iter().all(|x| x.owner != 0));
    assert_eq!(wolves(&g), [0, 0, 0]);
}
