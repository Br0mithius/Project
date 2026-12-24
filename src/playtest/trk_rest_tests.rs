//! The last Star Trek cards, each against its printed text, in play.

use super::league_cards_tests::*;
use super::tests::*;
use super::trk_card_tests::{at, plain};
use super::trk_limit_tests::pending_of;
use super::trk_tests::deck_and;
use super::*;

fn announced(g: &Game, who: &str) -> usize {
    let line = format!("targets {who}");
    let times = |l: &String| {
        l.rsplit_once("(x")
            .and_then(|x| x.1.trim_end_matches(')').parse().ok())
            .unwrap_or(1)
    };
    g.log
        .as_ref()
        .unwrap()
        .iter()
        .filter(|l| l.contains(&line) && !l.contains("(friendly)"))
        .map(times)
        .sum()
}

/// Subcommander T'Pol counters an opponent's ability under hers on the stack, triggered or
/// activated; with none of theirs there, a bot taps something instead.
#[test]
fn tpol_counters_an_ability() {
    let d = deck_and(
        &["Subcommander T'Pol"],
        vec![card(
            "Healer",
            "{1}{W}",
            "Creature — Cleric",
            "When this creature enters, you gain 5 life.\n{1}: You gain 3 life.",
            Some(("1", "1")),
        )],
    );
    for (what, owner, active) in [
        ("enters", 1, 1),
        ("{1}: ", 1, 1),
        ("enters", 0, 1),
        ("enters", 1, 0),
    ] {
        let mut g = table(&d, 0);
        let healer = put(&mut g, owner, 8);
        let before = life(&g, owner);
        g.active = active;
        let k = ability_of(&g, healer, |a| a.text.contains(what));
        let card = perm(&g, healer).card.unwrap();
        // (Both wait at once: the active player's goes on the stack first, under the other.)
        g.enter_card(0, 7, 0, false).unwrap();
        g.pending.push(Pending {
            ctrl: owner as u8,
            ..pending_of(healer, card, k as u16)
        });
        g.run_pending();
        g.sba();
        let countered = owner == 1 && active == 1;
        assert_eq!(
            life(&g, owner) == before,
            countered,
            "{what} P{owner} {active}: {:?}",
            g.log
        );
        assert_eq!(
            perm(&g, healer).stun > 0,
            !countered && owner == 1,
            "{:?}",
            g.log
        );
        assert!(g.ext.later.countered.is_empty() && g.ext.later.ability_target.is_empty());
        // The next one resolves.
        g.active = 0;
        fire(&mut g, healer, k);
        assert!(life(&g, owner) > before);
    }
}

/// Species 8472 can't be the target of abilities of opponents' artifacts; of spells, of
/// other abilities and of its controller's artifacts it can.
#[test]
fn species_8472_shrugs_off_artifacts() {
    let zap = "{1}: This permanent deals 7 damage to target creature.";
    let d = deck_and(
        &["Species 8472"],
        vec![
            card("Gun", "{2}", "Artifact", zap, None),
            card("Sparky", "{2}", "Creature — Wizard", zap, Some(("1", "20"))),
            card(
                "Robot",
                "{2}",
                "Artifact Creature — Robot",
                zap,
                Some(("1", "20")),
            ),
            card("Doom", "{B}", "Sorcery", "Destroy target creature.", None),
        ],
    );
    for (src, owner, legal) in [(8, 1, false), (10, 1, false), (9, 1, true), (8, 0, true)] {
        let mut g = table(&d, 0);
        let bug = put(&mut g, 0, 7);
        let gun = put(&mut g, owner, src);
        let k = ability_of(&g, gun, |a| a.text.contains("damage"));
        let c = g.card(perm(&g, gun).card.unwrap());
        let ab = &c.abilities[k];
        let ctx = super::resolve::Ctx {
            ctrl: owner,
            ..g.target_ctx(owner, Some(c), Some(gun), ab, &ab.text)
        };
        let t = crate::abilities::target_of("creature", false);
        assert_eq!(g.legal_now(&ctx, &t, bug), legal, "{} of P{owner}", c.name);
        // (With no abilities it has lost that one too.)
        let i = g.idx(bug).unwrap();
        g.perms[i].no_abilities = true;
        assert!(g.legal_now(&ctx, &t, bug));
    }
    let mut g = table(&d, 1);
    let bug = put(&mut g, 1, 7);
    cast(&mut g, 11, plain());
    assert!(g.idx(bug).is_none(), "a spell: {:?}", g.log);
    let mut g = table(&d, 1);
    let bug = put(&mut g, 1, 7);
    let gun = put(&mut g, 0, 8);
    let k = ability_of(&g, gun, |a| a.text.contains("damage"));
    g.activate(0, gun, k);
    g.run_pending();
    g.sba();
    assert!(g.idx(bug).is_some(), "{:?}", g.log);
}

/// Starfleet Academy: {5} and itself for as much mana of one colour as there are creature
/// types among your creatures that aren't Borg.
#[test]
fn starfleet_academy_makes_mana_of_one_color() {
    let bear = |n: &str, t: &str| card(n, "{1}", &format!("Creature — {t}"), "", Some(("1", "1")));
    let d = deck_and(
        &["Starfleet Academy"],
        vec![
            bear("Crowd", "Elf Druid Scout Bard"),
            bear("Drone", "Borg Zombie"),
            card("Reds", "{R}{R}{R}{R}", "Sorcery", "You gain 9 life.", None),
            card("Mixed", "{R}{R}{G}{G}", "Sorcery", "You gain 9 life.", None),
            card(
                "Big",
                "{2}{U}{U}{U}{U}",
                "Sorcery",
                "You gain 9 life.",
                None,
            ),
        ],
    );
    let can = |g: &mut Game, c: u16| {
        g.players[0].hand = vec![c];
        g.cast_cost(0, Src::Hand(0), plain())
            .is_some_and(|m| g.can_pay(0, &m))
    };
    let mut g = table(&d, 0);
    let academy = put(&mut g, 0, 7);
    // Five Plains to pay for it.
    for _ in 0..5 {
        put(&mut g, 0, 1);
    }
    put(&mut g, 0, 9);
    assert!(!can(&mut g, 10), "a Borg counts for nothing");
    put(&mut g, 1, 8);
    assert!(!can(&mut g, 10), "nor does an opponent's creature");
    put(&mut g, 0, 8);
    assert!(can(&mut g, 10), "four types, four mana");
    assert!(!can(&mut g, 11), "of one colour");
    assert!(!can(&mut g, 12), "and no more than four");
    assert!(!g.perms.iter().any(|x| x.tapped));
    cast(&mut g, 10, plain());
    assert_eq!(
        (life(&g, 0), g.perms.iter().filter(|x| x.tapped).count()),
        (9, 6),
        "{:?}",
        g.log
    );
    // Alone, or with too little, it taps for {C}.
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    assert_eq!(
        g.sources(0).iter().map(|s| (s.1, s.2)).collect::<Vec<_>>(),
        [(COLORLESS, 1)]
    );
    assert!(!can(&mut g, 10));
    let _ = academy;
}

/// Engineered Explosives: a counter for each colour of mana spent, not for each mana.
#[test]
fn engineered_explosives_counts_colors() {
    let d = deck_and(
        &["Engineered Explosives"],
        vec![card("Ox", "{2}{G}", "Creature — Ox", "", Some(("5", "9")))],
    );
    let boom = |lands: &[u16], x: u8, foes: &[u16]| {
        let mut g = table(&d, 0);
        for &l in lands {
            put(&mut g, 0, l);
        }
        for &c in foes {
            put(&mut g, 1, c);
        }
        cast(
            &mut g,
            7,
            CastOpts {
                x: Some(x as _),
                ..plain()
            },
        );
        g
    };
    let made = |g: &Game| {
        g.perms
            .iter()
            .find(|x| x.is(T_ARTIFACT))
            .map(|x| x.other_counters)
    };
    // Three colours for the Ox, two for the Cub: what the bot spends depends on what's there.
    assert_eq!(made(&boom(&[0, 1, 2, 3], 3, &[8])), Some(3));
    assert_eq!(
        made(&boom(&[0, 1, 2, 3], 3, &[CUB])),
        Some(2),
        "two of one colour and one of another"
    );
    assert_eq!(made(&boom(&[0, 0, 0, 0], 3, &[8])), Some(1), "one colour");
    assert_eq!(made(&boom(&[0, 1], 2, &[8])), Some(2));
    // Not cast: no counters.
    let mut g = table(&d, 0);
    let e = put(&mut g, 0, 7);
    assert_eq!(perm(&g, e).other_counters, 0);
    // {2}, sacrifice it: everything with that mana value, lands and others stay.
    let mut g = boom(&[0, 1, 2, 3, 4], 3, &[8, CUB, 0]);
    put(&mut g, 0, 8);
    untap(&mut g);
    let e = g.perms.iter().find(|x| x.is(T_ARTIFACT)).unwrap().id;
    act(&mut g, e, "destroy each nonland permanent");
    assert_eq!(
        (
            count(&g, 0, 8),
            count(&g, 1, 8),
            count(&g, 1, CUB),
            count(&g, 1, 0)
        ),
        (0, 0, 1, 1),
        "{:?}",
        g.log
    );
    assert!(g.idx(e).is_none());
}

/// Gwyndala's Equipment, and every Equipment token as a copy of another until end of turn.
#[test]
fn gwyndala_copies_equipment() {
    let d = deck_and(
        &["Gwyndala, the Progeny"],
        vec![card(
            "Sword",
            "{3}",
            "Artifact — Equipment",
            "Equipped creature gets +3/+2 and has trample.\nEquip {1}",
            None,
        )],
    );
    let mut g = table(&d, 1);
    let gwyn = put(&mut g, 0, 7);
    let heir = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert!(heir.is(T_EQUIPMENT) && heir.colors == 0 && heir.attached == Some(gwyn));
    let heir = heir.id;
    assert_eq!(pt(&g, gwyn), (2, 2));
    let theirs = g.make_item(1, "equipment +1/+1").unwrap();
    let sword = put(&mut g, 0, 8);
    act(&mut g, gwyn, "becomes a copy");
    g.recalc();
    let x = perm(&g, heir);
    assert_eq!(
        (x.card, x.is_token(), x.attached),
        (Some((0, 8)), true, Some(gwyn)),
        "{:?}",
        g.log
    );
    assert_eq!(
        (pt(&g, gwyn), perm(&g, gwyn).has(TRAMPLE)),
        ((4, 3), true),
        "the sword's bonus, not both"
    );
    assert_eq!(
        (perm(&g, theirs).card, perm(&g, sword).card),
        (None, Some((0, 8)))
    );
    g.cleanup(0);
    g.recalc();
    assert_eq!(
        (
            pt(&g, gwyn),
            perm(&g, heir).card,
            perm(&g, gwyn).has(TRAMPLE)
        ),
        ((2, 2), None, false)
    );
    // The other way round: a token copy of the Sword becomes the Heirloom.
    let i = g.new_token(0, 0, Some((0, 8)), Tok::Other).unwrap();
    let twin = g.perms[i].id;
    g.attach_to(i, gwyn);
    g.recalc();
    assert_eq!(pt(&g, gwyn), (5, 4));
    let model = perm(&g, heir).clone();
    let i = g.idx(twin).unwrap();
    g.become_item_copy(i, &model, CopyEnds::Cleanup);
    g.recalc();
    assert_eq!((pt(&g, gwyn), perm(&g, gwyn).has(TRAMPLE)), ((3, 3), false));
    g.cleanup(0);
    g.recalc();
    assert_eq!(pt(&g, gwyn), (5, 4));
}

/// Cards with several targets choose them as they are cast: "Common Goal", "Dominion
/// Infiltration" and "Worf, Intelligence Contractor".
#[test]
fn several_targets_are_chosen_on_the_stack() {
    let names = [
        "Common Goal",
        "Dominion Infiltration",
        "Worf, Intelligence Contractor",
    ];
    let shy = "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.";
    let d = deck_and(
        &names,
        vec![
            card("Ox", "{3}{G}", "Creature — Ox", "", Some(("5", "9"))),
            card("Shy", "{1}{G}", "Creature — Elf", shy, Some(("4", "4"))),
            card(
                "Wall",
                "{G}",
                "Creature — Wall",
                "Hexproof",
                Some(("0", "4")),
            ),
        ],
    );
    let n = |name| at(&names, name);
    let (ox, shy, wall) = (10, 11, 12);
    // Common Goal: both of yours and the one they hit.
    let mut g = table(&d, 1);
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
    let foe = put(&mut g, 1, ox);
    cast(&mut g, n("Common"), plain());
    assert_eq!(
        (announced(&g, "Cub"), announced(&g, "Ox")),
        (2, 1),
        "{:?}",
        g.log
    );
    assert_eq!(perm(&g, foe).damage, 4);
    assert!(g.idx(a).is_some() && g.idx(b).is_some());
    // None of yours to do it, or none of theirs: it can't be cast.
    for (mine, theirs) in [
        (vec![], vec![ox]),
        (vec![CUB], vec![]),
        (vec![CUB], vec![wall]),
    ] {
        let mut g = table(&d, 1);
        for &c in &mine {
            put(&mut g, 0, c);
        }
        for &c in &theirs {
            put(&mut g, 1, c);
        }
        g.players[0].hand = vec![n("Common")];
        assert!(!g.cast(0, Src::Hand(0), plain()), "{mine:?} {theirs:?}");
    }
    // Its victim slips away: nothing is hit.
    let mut g = table(&d, 1);
    put(&mut g, 0, CUB);
    let foe = put(&mut g, 1, shy);
    cast(&mut g, n("Common"), plain());
    assert_eq!(perm(&g, foe).damage, 0, "{:?}", g.log);

    // Dominion Infiltration: X different creatures, no more than there are.
    let mut g = table(&d, 3);
    for c in [CUB, ox, shy, wall] {
        put(&mut g, 1, c);
    }
    cast(
        &mut g,
        n("Dominion"),
        CastOpts {
            x: Some(3),
            ..plain()
        },
    );
    assert_eq!(
        ["Cub", "Ox", "Shy", "Wall"].map(|c| announced(&g, c)),
        [1, 1, 1, 0],
        "{:?}",
        g.log
    );
    let mut t = tokens(&g, 0);
    t.sort();
    assert_eq!(
        t,
        [(2, 2), (5, 9)],
        "the Shy one is no longer a target: {:?}",
        g.log
    );
    let mut g = table(&d, 3);
    put(&mut g, 1, CUB);
    g.players[0].hand = vec![n("Dominion")];
    assert!(!g.cast(
        0,
        Src::Hand(0),
        CastOpts {
            x: Some(2),
            ..plain()
        }
    ));

    // Worf: one of each opponent's, mana value 3 or less.
    let mut g = game(&[&d, &d, &d]);
    g.log = Some(Vec::new());
    g.active = 0;
    let (one, big, two) = (put(&mut g, 1, CUB), put(&mut g, 1, ox), put(&mut g, 2, CUB));
    let coy = put(&mut g, 2, wall);
    put(&mut g, 0, n("Worf"));
    assert_eq!(announced(&g, "Cub"), 2, "{:?}", g.log);
    assert_eq!([one, big, two, coy].map(|x| perm(&g, x).ctrl), [0, 1, 0, 2]);
    assert!(perm(&g, one).has(HASTE) && perm(&g, one).subtypes.iter().any(|s| s == "warrior"));
    g.cleanup(0);
    assert_eq!([one, two].map(|x| perm(&g, x).ctrl), [1, 2]);
    let mut g = table(&d, 0);
    let foe = put(&mut g, 1, shy);
    put(&mut g, 0, n("Worf"));
    assert_eq!(perm(&g, foe).ctrl, 1, "gone from under him: {:?}", g.log);
}
