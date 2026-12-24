//! Created creature tokens have the colours their text gives them (CR 111.3), so cards that
//! ask for a colour count them.

use super::league_cards_tests::*;
use super::tests::*;
use super::*;

const WHITE: u8 = 1;
const BLUE: u8 = 1 << 1;
const BLACK: u8 = 1 << 2;
const RED: u8 = 1 << 3;
const GREEN: u8 = 1 << 4;

/// The colours of player `p`'s creature tokens, in the order they entered.
fn colors(g: &Game, p: usize) -> Vec<u8> {
    let mine = |x: &&Perm| x.ctrl as usize == p && x.is_token() && x.is_creature();
    g.perms.iter().filter(mine).map(|x| x.colors).collect()
}

#[test]
fn entering_and_dying_creatures_make_tokens_of_their_colour() {
    let names = ["Dragon Trainer", "Infestation Sage", "Heartstring Puller", "Regal Caracal", "Agents of HYDRA"];
    let d = deck(&names);
    let after_enter = |k: u16| {
        let mut g = table(&d, 0);
        let id = put(&mut g, 0, 7 + k);
        (g, id)
    };
    assert_eq!(colors(&after_enter(0).0, 0), [RED]);
    assert_eq!(colors(&after_enter(2).0, 0), [0], "a colorless Cadet");
    assert_eq!(colors(&after_enter(3).0, 0), [WHITE, WHITE]);
    let (mut g, sage) = after_enter(1);
    kill(&mut g, sage);
    assert_eq!(colors(&g, 0), [BLACK | GREEN], "a black and green Insect");
    let (mut g, agents) = after_enter(4);
    kill(&mut g, agents);
    assert_eq!(colors(&g, 0), [BLACK]);
}

#[test]
fn tokens_for_another_player_have_their_colour() {
    let d = deck(&["Pongify", "Stroke of Midnight", "The Sentry, Golden Guardian"]);
    for (k, color) in [(7, GREEN), (8, WHITE)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, CUB);
        cast(&mut g, k, CastOpts::default());
        assert_eq!(colors(&g, 1), [color], "{:?}", g.log);
    }
    let mut g = table(&d, 0);
    put(&mut g, 0, 9);
    assert_eq!(colors(&g, 1), [BLACK], "The Void");
}

#[test]
fn replaced_and_delayed_tokens_have_their_colour() {
    let names = ["Draconic Visitor", "The Eagles Are Coming!", "Head of the Hunt"];
    let d = deck(&names);
    // An artifact token becomes a red Dragon.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    g.make_item(0, "treasure").unwrap();
    assert_eq!(colors(&g, 0), [RED]);
    // Birds at the beginning of the next upkeep.
    let mut g = table(&d, 1);
    put(&mut g, 0, CUB);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!(colors(&g, 0), [0u8; 0]);
    g.phase_triggers(1, super::compile::Phase::Upkeep);
    g.run_pending();
    assert_eq!(colors(&g, 0), [WHITE], "{:?}", g.log);
    // A Wolf for a death that was exile instead.
    let mut g = table(&d, 0);
    put(&mut g, 0, 9);
    let theirs = put(&mut g, 1, CUB);
    kill(&mut g, theirs);
    assert_eq!(colors(&g, 0), [GREEN]);
    // Angels instead of a Dragon.
    let text = "If one or more creature tokens would be created under your control, that many 4/4 white Angel creature tokens with flying are created instead.";
    let d = prep(&[
        card("Visitation", "{3}{W}{W}", "Enchantment", text, None),
        db().get("Dragon Trainer").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    assert_eq!((colors(&g, 0), tokens(&g, 0)), (vec![WHITE], vec![(4, 4)]));
}

#[test]
fn recruited_soldiers_are_white_and_jace_is_blue() {
    let d = deck(&["Esgaroth Garrison", "Hexhaven Battalion"]);
    let mut g = table(&d, 0);
    g.players[0].hand = vec![CUB];
    g.players[0].library = vec![CUB; 5].into();
    put(&mut g, 0, 7);
    assert_eq!(colors(&g, 0), [WHITE], "{:?}", g.log);
    let mut g = table(&d, 2);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!(colors(&g, 0), [0, 0, 0]);
    assert_eq!(g.perms.iter().find(|x| x.tok == Tok::Jace).map(|x| x.colors), Some(BLUE));
}

#[test]
fn cards_that_ask_for_a_colour_see_tokens() {
    let names = ["Heraldic Banner", "Linden, the Steadfast Queen", "Knight of Grace", "Dragon Trainer", "Regal Caracal", "Agents of HYDRA"];
    let d = deck(&names);
    // Heraldic Banner naming red: the Dragon gets +1/+0, a colorless creature doesn't.
    let mut g = table(&d, 0);
    let banner = put(&mut g, 0, 7);
    let b = g.idx(banner).unwrap();
    g.perms[b].chosen_color = RED;
    put(&mut g, 0, 10);
    g.recalc();
    assert_eq!(tokens(&g, 0), [(5, 4)]);
    // Knight of Grace: another player's black token is a black permanent.
    let mut g = table(&d, 0);
    let knight = put(&mut g, 0, 9);
    let agents = put(&mut g, 1, CUB);
    assert_eq!(pt(&g, knight), (2, 2));
    kill(&mut g, agents);
    let agents = put(&mut g, 1, 12);
    let i = g.idx(agents).unwrap();
    g.perms[i].colors = 0;
    kill(&mut g, agents);
    g.recalc();
    assert_eq!(colors(&g, 1), [BLACK]);
    assert_eq!(pt(&g, knight), (3, 2));
    // Linden: a white Cat token attacking gains life, a red Dragon token doesn't.
    for (maker, gained) in [(11, 2), (10, 0)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 8);
        put(&mut g, 0, maker);
        let toks: Vec<u32> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.id).collect();
        let before = life(&g, 0);
        for id in toks {
            let i = g.idx(id).unwrap();
            g.perms[i].attacking = true;
            let x = g.perms[i].clone();
            g.emit_about(super::compile::Ev::EachAttacker, 0, &x);
        }
        g.run_pending();
        assert_eq!(life(&g, 0) - before, gained);
    }
}

#[test]
fn the_right_token_of_the_text_gives_the_colour() {
    let d = deck(&["Way of the Wildspeaker", "Mischievous Mystic", "The Misty Mountains Cold"]);
    // A blue Jace as it enters; its Beast is green.
    let mut g = table(&d, 0);
    let way = put(&mut g, 0, 7);
    let k = ability_of(&g, way, |a| matches!(a.trig, super::compile::Trig::Loyalty(_)));
    assert!(g.activate(0, way, k), "{:?}", g.log);
    assert_eq!(colors(&g, 0), [GREEN], "{:?}", g.log);
    // "Create a Treasure token. Then ... create a 6/6 red Dragon creature token": the Dragon's.
    let mut g = table(&d, 0);
    for _ in 0..3 {
        g.make_item(0, "treasure").unwrap();
    }
    put(&mut g, 0, 9);
    assert_eq!((colors(&g, 0), tokens(&g, 0).last().copied()), (vec![RED], Some((6, 6))), "{:?}", g.log);
    // A Faerie, blue, for the second card drawn in a turn.
    let mut g = table(&d, 0);
    put(&mut g, 0, 8);
    g.draw(0, 2);
    g.run_pending();
    assert_eq!(colors(&g, 0), [BLUE], "{:?}", g.log);
    let faerie = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert_eq!((faerie.subtypes.clone(), faerie.has(FLYING)), (vec!["faerie".to_string()], true));
}
