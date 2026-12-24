//! Shortcuts of the engine whose mistakes whole games rarely show: what `Game::recalc` may
//! leave out, the wordings remembered per text, and the list of mana sources.

use super::compile::*;
use super::resolve::{aim, aim_words};
use super::state::{Tok, token_abilities};
use super::tests::*;
use super::*;

/// `static_work` marks a card for what only its back face does. (No card we have does that yet,
/// so this one is made up.)
#[test]
fn a_back_faces_static_ability_is_work_for_recalc() {
    let d = prep(&[
        card(
            "Clerk",
            "{1}{W}",
            "Creature — Human",
            "{3}: Transform ~.\n// Back face: Captain\nCreature — Human Hero 3/3\nOther creatures you control get +1/+1.",
            Some(("1", "1")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let c = &d.cards[0];
    assert!(c.abilities.iter().all(|a| a.static_effects().is_empty()));
    assert!(c.static_work & WORK_EFFECTS != 0);
    let mut g = game(&[&d, &d]);
    let clerk = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    g.recalc();
    assert_eq!(perm(&g, bear).p, 2);
    let i = g.idx(clerk).unwrap();
    g.perms[i].transformed = true;
    g.recalc();
    assert_eq!(perm(&g, bear).p, 3, "the back face's ability");
}

/// `recalc_reset` marks no token for its own static abilities: no kind has one.
#[test]
fn no_token_kind_has_a_static_ability() {
    use Tok::*;
    for t in [
        None,
        Creature,
        Treasure,
        Food,
        Clue,
        Map,
        Blood,
        Jace,
        Army,
        Germ,
        Other,
        Heartwood,
        Lotus,
        NewPlanet,
        Equip(1, 0),
    ] {
        assert!(
            token_abilities(t).iter().all(|a| a.trig != Trig::Static),
            "{t:?}"
        );
        // (A new kind doesn't compile until it is listed here: add it above too.)
        match t {
            None | Creature | Treasure | Food | Clue | Map | Blood | Jace | Army | Germ | Other
            | Heartwood | Lotus | NewPlanet | Equip(..) => {}
        }
    }
}

/// Molten Tide: "until end of turn, whenever you tap a Mountain for mana, add an additional
/// {R}": Mountains only, that player's only, this turn only.
#[test]
fn a_mountain_makes_one_more_under_molten_tide() {
    let db = db();
    let d = prep_db(&db, &["Mountain", "Island"]);
    let mut g = game(&[&d, &d]);
    for p in 0..2 {
        put(&mut g, p, 0);
        put(&mut g, p, 1);
    }
    let makes = |g: &Game, p: usize| {
        let mut v: Vec<(u8, u8)> = g.sources(p).iter().map(|s| (s.1, s.2)).collect();
        v.sort();
        v
    };
    let (blue, red) = (0b00010, 0b01000);
    g.ext.turn_no = 5;
    assert_eq!(makes(&g, 0), [(blue, 1), (red, 1)]);
    g.players[0].px.mountain_bonus = 5;
    assert_eq!(makes(&g, 0), [(blue, 1), (red, 2)]);
    assert_eq!(g.mana_available(0), 3);
    assert_eq!(makes(&g, 1), [(blue, 1), (red, 1)], "not the opponent's");
    g.ext.turn_no = 6;
    assert_eq!(makes(&g, 0), [(blue, 1), (red, 1)], "until end of turn");
}

/// Each wording `Game::candidates` looks for sets its own bit, and nothing else does.
#[test]
fn every_target_wording_is_found() {
    for (text, bits) in [
        ("destroy target creature.", 0),
        (
            "whenever ~ deals combat damage to a player, destroy target artifact that player controls.",
            aim::HIT_PLAYERS,
        ),
        ("destroy target artifact that player controls.", 0),
        (
            "destroy each creature except for tokens you control.",
            aim::EXCEPT_TOKENS,
        ),
        (
            "put a +1/+1 counter on each other creature you control.",
            aim::EACH_OTHER,
        ),
        ("destroy all other creatures.", aim::EACH_OTHER),
        ("destroy target equipment.", aim::EQUIPMENT),
        (
            "another target creature gets +1/+1 until end of turn.",
            aim::ANOTHER,
        ),
        ("sacrifice another creature: tap target creature.", 0),
        (
            "whenever equipped creature attacks, equipped creature gets +1/+0 until end of turn.",
            aim::ATTACHED,
        ),
        // (Named by the trigger alone.)
        (
            "whenever equipped creature attacks, tap target creature.",
            0,
        ),
        (
            "tap target creature defending player controls.",
            aim::DEFENDING,
        ),
    ] {
        // (Twice: worked out, then remembered.)
        assert_eq!(aim_words(text), bits, "{text}");
        assert_eq!(aim_words(text), bits, "{text}");
    }
    let both = aim_words("destroy target creature other than enchanted creature.");
    assert!(both & aim::OTHER_THAN != 0);
    let drakuseth = aim_words(
        "~ deals 4 damage to any target and 3 damage to each of up to two other targets.",
    );
    assert!(drakuseth & aim::ANY_TARGET_AND != 0);
    let plan = aim_words("exile up to one other target nonland permanent.");
    assert!(plan & aim::ONE_OTHER != 0);
}
