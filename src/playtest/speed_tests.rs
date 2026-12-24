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

/// `may_have` says yes to an upkeep ability on the back face only, and the ability triggers.
#[test]
fn a_back_faces_upkeep_ability_is_looked_for() {
    let d = prep(&[
        card(
            "Clerk",
            "{1}{W}",
            "Creature — Human",
            "{3}: Transform ~.\n// Back face: Captain\nCreature — Human Hero 3/3\nAt the beginning of your upkeep, you gain 2 life.",
            Some(("1", "1")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    assert_eq!(d.cards[0].scans, SCAN_PHASE);
    assert_eq!(d.cards[1].scans, 0);
    let mut g = game(&[&d, &d]);
    let clerk = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    let i = g.idx(clerk).unwrap();
    assert!(g.may_have(&g.perms[i], SCAN_PHASE) && !g.may_have(perm(&g, bear), SCAN_PHASE));
    g.perms[i].transformed = true;
    g.recalc();
    g.active = 0;
    let life = g.players[0].life;
    g.phase_triggers(0, Phase::Upkeep);
    assert_eq!(g.players[0].life, life + 2);
}

/// The one number generic mana sources are ordered by puts them where the five separate
/// questions would.
#[test]
fn sources_are_spent_in_the_same_order() {
    let reserve = 0b00100;
    let mut all = Vec::new();
    for colors in [0u8, 0b00001, 0b00100, 0b00110, 0b11111, 0b111111] {
        for amount in [0u8, 1, 2, 5, 255] {
            for sacrificed in [false, true] {
                for multi in [false, true] {
                    all.push(((0, colors, amount, sacrificed), multi));
                }
            }
        }
    }
    let key = |(s, multi): &((usize, u8, u8, bool), bool)| {
        (s.3, s.1 & reserve != 0, *multi, s.2, s.1.count_ones())
    };
    for a in &all {
        let one = super::state::spend_order(&a.0, reserve, a.1);
        assert_eq!(one & 0xffff, 0, "the low bits are the place in the list");
        for b in &all {
            let other = super::state::spend_order(&b.0, reserve, b.1);
            assert_eq!(one.cmp(&other), key(a).cmp(&key(b)), "{a:?} {b:?}");
        }
    }
}

/// `weight` scores all opponents from one look at the battlefield; `weight_peek` one by one.
#[test]
fn a_seats_weights_are_the_same_from_one_look() {
    let d = prep(&[
        card("Mountain", "", "Basic Land — Mountain", "", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Angel",
            "{3}{W}{W}",
            "Creature — Angel",
            "Flying, vigilance",
            Some(("4", "4")),
        ),
        card("Rock", "{1}", "Artifact", "{T}: Add {C}{C}.", None),
    ]);
    let mut g = game(&[&d, &d, &d, &d]);
    for (p, cards) in [(0, &[0u16, 1][..]), (1, &[2, 2, 0]), (2, &[3, 1]), (3, &[])] {
        for &c in cards {
            put(&mut g, p, c);
        }
    }
    g.players[1].life = 7;
    g.recalc();
    let look =
        |g: &Game| -> Vec<f32> { (0..16).map(|k| ai::weight_peek(g, k / 4, k % 4)).collect() };
    let before = look(&g);
    let filled: Vec<f32> = (0..16).map(|k| ai::weight(&g, k / 4, k % 4)).collect();
    assert_eq!(before, filled);
    // (Not all alike, or the test says nothing.)
    assert!(before[1] != before[2] && before[2] != before[3]);
    g.players[2].alive = false;
    g.recalc();
    let before = look(&g);
    let filled: Vec<f32> = (0..16).map(|k| ai::weight(&g, k / 4, k % 4)).collect();
    assert_eq!(before, filled);
}

/// The mana sources remembered while a turn is planned are each player's own.
#[test]
fn remembered_mana_is_each_players_own() {
    let d = prep(&[card("Mountain", "", "Basic Land — Mountain", "", None)]);
    let mut g = game(&[&d, &d]);
    for (p, n) in [(0, 3), (1, 1)] {
        for _ in 0..n {
            put(&mut g, p, 0);
        }
    }
    g.recalc();
    let _on = g.ext.sources_memo.scope();
    for _ in 0..2 {
        assert!(g.can_pay(0, &Mana::generic(3)) && !g.can_pay(0, &Mana::generic(4)));
        assert!(g.can_pay(1, &Mana::generic(1)) && !g.can_pay(1, &Mana::generic(2)));
    }
}

/// Two creatures with different wards: each is a target only if its own amount can be paid.
#[test]
fn each_ward_is_paid_at_its_own_amount() {
    let d = prep(&[
        card("Mountain", "", "Basic Land — Mountain", "", None),
        card(
            "Small Ward",
            "{1}{G}",
            "Creature — Bear",
            "Ward {1}",
            Some(("2", "2")),
        ),
        card(
            "Big Ward",
            "{1}{G}",
            "Creature — Bear",
            "Ward {3}",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 0);
    let theirs = [1, 2, 1].map(|c| put(&mut g, 1, c));
    g.recalc();
    let ctx = resolve::Ctx {
        ctrl: 0,
        src: None,
        snap: None,
        card: None,
        card_ref: None,
        subject: None,
        text: "destroy target creature.",
        until_eot: false,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    let any_creature = crate::abilities::Target {
        kind: crate::abilities::Kind::Creature,
        whose: crate::abilities::Whose::Any,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: Default::default(),
    };
    let ids: Vec<u32> = g
        .candidates(&ctx, &any_creature, true)
        .iter()
        .map(|&i| g.perms[i].id)
        .collect();
    assert_eq!(ids, [theirs[0], theirs[2]]);
}
