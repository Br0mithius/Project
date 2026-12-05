//! Regression tests from the Forge cross-reference audit: keywords we play only in part
//! (noncombat lifelink/deathtouch/infect from any source, Amass on any Army, protection).

use super::tests::*;
use super::*;
use crate::card::Card;

/// Lifelink and deathtouch apply to all damage a source deals, not only a creature's
/// (CR 702.15b, 702.2b): here a noncreature artifact's ability.
#[test]
fn noncombat_lifelink_and_deathtouch_from_a_noncreature() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Vial",
            "{2}",
            "Artifact",
            "Lifelink, deathtouch\nWhen Vial enters, it deals 1 damage to target creature an opponent controls.",
            None,
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let k = ability(&d, 1, "deals 1 damage");
    let mut g = game(&[&d, &d]);
    let ogre = put(&mut g, 1, 2);
    let vial = put(&mut g, 0, 1);
    // (The enter trigger ran in `put`; fire it again in case its target was chosen early.)
    if g.idx(ogre).is_some() {
        fire_card(&mut g, 1, k, Some(vial));
    }
    assert!(g.idx(ogre).is_none(), "deathtouch: 1 damage is lethal");
    assert!(
        g.players[0].life > 30,
        "lifelink: its controller gains life"
    );
}

/// Amass puts its counters on an Army you already control, a nontoken (changeling) one too
/// (CR 701.47a), rather than making a new token.
#[test]
fn amass_uses_a_nontoken_army() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Shapeshifter",
            "{2}",
            "Creature — Shapeshifter",
            "Changeling",
            Some(("1", "1")),
        ),
        card("Horde", "{1}{B}", "Sorcery", "Amass Orcs 2.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let army = put(&mut g, 0, 1);
    fire_card(&mut g, 2, 0, None);
    assert!(
        !g.perms.iter().any(|x| x.tok == Tok::Army),
        "no new Army token"
    );
    assert_eq!(perm(&g, army).counters, 2);
}

/// Protection from a colour: its own controller's spells of that colour can't target it
/// either (CR 702.16b).
#[test]
fn protection_stops_its_controllers_spells_too() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Paladin",
            "{1}{W}",
            "Creature — Human Knight",
            "Protection from red",
            Some(("2", "2")),
        ),
        card(
            "Rage",
            "{R}",
            "Instant",
            "Target creature you control gets +3/+0 until end of turn.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let paladin = put(&mut g, 0, 1);
    fire_card(&mut g, 2, 0, None);
    assert_eq!(perm(&g, paladin).p, 2, "a red spell can't target it");
}
