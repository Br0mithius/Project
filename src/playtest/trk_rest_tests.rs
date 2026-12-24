//! The last Star Trek cards, each against its printed text, in play.

use super::league_cards_tests::*;
use super::tests::*;
use super::trk_card_tests::{at, library, plain};
use super::trk_limit_tests::pending_of;
use super::trk_simple_tests::set;
use super::trk_tests::{deck, deck_and};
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

/// Kai Winn, Faithless Leader: 3 life for activating an ability of a source with the chosen
/// name, whatever kind of ability it is; not for her controller, nor another name.
#[test]
fn kai_winn_watches_abilities() {
    let d = deck_and(
        &["Kai Winn, Faithless Leader"],
        vec![
            card("Tent", "{3}", "Artifact", "{T}: Add {C}.\n{1}, {T}: Draw a card.", None),
            card("Knife", "{3}", "Artifact — Equipment", "Equipped creature gets +1/+0.\nEquip {1}", None),
            card("Cart", "{3}", "Artifact — Vehicle", "Crew 1", Some(("3", "3"))),
            card("Ghost", "{3}{W}", "Creature — Spirit", "Exile this card from your graveyard: Draw a card.", Some(("1", "1"))),
            card("Fish", "{3}{U}", "Creature — Fish", "Cycling {1}", Some(("1", "1"))),
        ],
    );
    // Seat 0's Kai Winn has named `c`, which seat 1 had on the battlefield.
    let named = |c: u16| {
        let mut g = table(&d, 0);
        let seen = put(&mut g, 1, c);
        put(&mut g, 0, 7);
        assert_eq!(g.ext.later.name.len(), 1);
        for land in [0, 1, 2] {
            put(&mut g, 1, land);
        }
        untap(&mut g);
        g.active = 1;
        g.ext.step = super::priority::Step::Main1;
        (g, seen)
    };
    let lost = |g: &mut Game| {
        g.run_pending();
        g.sba();
        (life(g, 0), life(g, 1))
    };
    let (mut g, tent) = named(8);
    let before = lost(&mut g);
    let k = ability_of(&g, tent, |a| a.text.contains("draw a card"));
    assert!(g.activate(1, tent, k));
    assert_eq!(lost(&mut g), (before.0, before.1 - 3), "{:?}", g.log);
    // For mana.
    let (mut g, _) = named(8);
    let before = lost(&mut g);
    assert!(g.pay(1, &Mana::generic(4)));
    assert_eq!(lost(&mut g), (before.0, before.1 - 3), "{:?}", g.log);
    let (mut g, _) = named(9);
    assert!(g.pay(1, &Mana::generic(3)));
    assert_eq!(lost(&mut g), before, "an Equipment, and lands tapped");
    let foe = put(&mut g, 1, CUB);
    untap(&mut g);
    let knife = g.perms.iter().find(|x| x.is(T_EQUIPMENT)).unwrap().id;
    assert!(g.equip(1, knife, foe));
    assert_eq!(lost(&mut g).1, before.1 - 3, "{:?}", g.log);
    let (mut g, cart) = named(10);
    put(&mut g, 1, CUB);
    assert!(g.crew(1, cart));
    assert_eq!(lost(&mut g).1, before.1 - 3, "{:?}", g.log);
    let (mut g, _) = named(11);
    g.players[1].graveyard = vec![11];
    let k = d.cards[11].abilities.iter().position(|a| a.text.contains("draw a card")).unwrap();
    assert!(g.activate_from_graveyard(1, 0, k));
    assert_eq!(lost(&mut g).1, before.1 - 3, "{:?}", g.log);
    let (mut g, _) = named(12);
    g.players[1].hand = vec![12];
    assert!(g.cycle(1, 0));
    assert_eq!(lost(&mut g).1, before.1 - 3, "{:?}", g.log);
    // Her controller's own, another name, and after she is gone.
    for case in 0..3 {
        let (mut g, tent) = named(if case == 1 { 9 } else { 8 });
        let tent = if case == 0 {
            put(&mut g, 0, 0);
            put(&mut g, 0, 8)
        } else if case == 1 {
            put(&mut g, 1, 8)
        } else {
            let kai = g.perms.iter().find(|x| x.card == Some((0, 7))).unwrap().id;
            kill(&mut g, kai);
            tent
        };
        untap(&mut g);
        let p = perm(&g, tent).ctrl as usize;
        g.active = p;
        let k = ability_of(&g, tent, |a| a.text.contains("draw a card"));
        assert!(g.activate(p, tent, k));
        assert_eq!(lost(&mut g), before, "{case}: {:?}", g.log);
    }
}

/// Dominion Saboteur as a copy of tokens, and with counters of every kind.
#[test]
fn dominion_saboteur_copies_tokens_and_counters() {
    let d = deck_and(
        &["Dominion Saboteur"],
        vec![card("Hero", "{6}{W}", "Legendary Planeswalker — Hero", "[+1]: You gain 1 life.", None)],
    );
    // A Treasure: the card isn't a token, and works like one.
    let mut g = table(&d, 0);
    g.make_item(1, "treasure");
    let sab = put(&mut g, 0, 7);
    if g.perms.iter().all(|x| x.id != sab || x.tok != Tok::Treasure) {
        // (A bot would rather have the 3/3: the copy itself.)
        let of = g.perms.iter().find(|x| x.tok == Tok::Treasure).unwrap().clone();
        let i = g.idx(sab).unwrap();
        g.become_item_copy(i, &of, CopyEnds::Never);
    }
    let x = perm(&g, sab);
    assert!(x.is(T_ARTIFACT) && !x.is_creature() && !x.is_token() && x.own_card() == Some((0, 7)));
    assert!(g.pay(0, &Mana::generic(1)));
    assert_eq!((g.idx(sab), g.players[0].graveyard.clone()), (None, vec![7]), "{:?}", g.log);
    // A big creature token, which the bot does copy, with counters.
    let mut g = table(&d, 0);
    let i = g.make_token(1, 7, 7, TRAMPLE, vec!["beast".into()]).unwrap();
    let big = g.perms[i].id;
    set(&mut g, big, |x| {
        (x.counters, x.shield, x.stun, x.finality) = (2, 1, 1, true);
        x.kw |= FLYING;
        x.kw_counters = FLYING;
    });
    let sab = put(&mut g, 0, 7);
    let x = perm(&g, sab);
    assert_eq!((pt(&g, sab), x.shield, x.stun, x.finality), ((9, 9), 1, 1, true), "{:?}", g.log);
    assert!(x.has(TRAMPLE) && x.has(FLYING) && x.kw_counters == FLYING && !x.is_token() && x.subtypes == ["beast"]);
    assert_eq!(x.ctrl, 0);
    // Bounced, it is the card again.
    set(&mut g, sab, |x| x.finality = false);
    let i = g.idx(sab).unwrap();
    g.leave(i, Zone::Hand, false);
    assert_eq!(g.players[0].hand, [7]);
    // A planeswalker that is a creature this turn: a planeswalker, with its loyalty and the
    // loyalty counters the other has.
    let mut g = table(&d, 0);
    let hero = put(&mut g, 1, 8);
    let own = d.cards[8].loyalty;
    set(&mut g, hero, |x| {
        x.loyalty = 9;
        x.temp_creature = true;
        (x.base_p, x.base_t) = (8, 8);
    });
    g.recalc();
    let sab = put(&mut g, 0, 7);
    let x = perm(&g, sab);
    assert_eq!((x.is(T_PLANESWALKER), x.is_creature(), x.loyalty), (true, false, own + 9), "{:?}", g.log);
}

/// Mirror Universe Intrusion, kicked: the opponent is chosen as it is cast.
#[test]
fn mirror_universe_intrusion_targets_an_opponent() {
    let d = deck_and(
        &["Mirror Universe Intrusion"],
        vec![
            card("Ox", "{3}{G}", "Creature — Ox", "", Some(("5", "9"))),
            card("Wall", "{G}", "Creature — Wall", "Hexproof", Some(("0", "4"))),
        ],
    );
    let kicked = CastOpts { kicker: true, ..plain() };
    let mut g = table(&d, 3);
    for c in [8, 9] {
        put(&mut g, 1, c);
    }
    let i = g.make_token(1, 3, 1, 0, vec!["cat".into()]).unwrap();
    assert!(g.perms[i].is_token());
    put(&mut g, 0, CUB);
    cast(&mut g, 7, kicked);
    assert_eq!(announced(&g, "P1"), 1, "{:?}", g.log);
    let mut t = tokens(&g, 0);
    t.sort();
    // (The creatures aren't targets: hexproof doesn't save them.)
    assert_eq!(t, [(0, 4), (3, 1), (5, 9)], "{:?}", g.log);
    assert!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).all(|x| x.has(MENACE)));
    // Not kicked, it needs a creature it can target; kicked, only an opponent.
    for (opts, ok) in [(plain(), false), (kicked, true)] {
        let mut g = table(&d, 3);
        put(&mut g, 1, 9);
        g.players[0].hand = vec![7];
        assert_eq!(g.cast(0, Src::Hand(0), opts), ok, "{:?}", g.log);
    }
}

/// Kai Winn, for a person: any nonland name of their opponents' decks, seen or not.
#[test]
fn kai_winn_names_any_card() {
    use super::human::{Answer, Ask};
    let d = deck_and(&["Kai Winn, Faithless Leader"], vec![card("Rare", "{9}", "Artifact", "", None)]);
    let mut g = table(&d, 0);
    put(&mut g, 1, CUB);
    let asks = super::human_tests::human(&mut g, |a, _| match a {
        Ask::Pick { options, .. } => Answer::Pick(vec![options.iter().position(|o| o == "Rare").unwrap()]),
        _ => Answer::Pass,
    });
    put(&mut g, 0, 7);
    let asked = asks.borrow().iter().any(|a| matches!(a, Ask::Pick { options, suggested, .. }
        if options[0] == "Cub" && suggested == &[0] && !options.iter().any(|o| o == "Forest")));
    assert!(asked, "{:?}", asks.borrow());
    let (_, r) = g.ext.later.name[0];
    assert_eq!(r.1, 8);
}

/// The City on the Edge of Forever: phased out, artifacts and creatures don't exist, and
/// haven't left either; they come back as their controllers untap, once the Human is gone.
#[test]
fn the_city_on_the_edge_of_forever_phases_everything_out() {
    let d = deck_and(
        &["The City on the Edge of Forever"],
        vec![
            card(
                "Porter",
                "{2}",
                "Creature — Robot",
                "When this creature enters, you gain 5 life.\nWhen this creature leaves the battlefield, you gain 7 life.",
                Some(("2", "2")),
            ),
            card("Relic", "{2}", "Artifact", "", None),
            card("Oath", "{W}", "Enchantment", "", None),
            card("Bless", "{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets +2/+2.", None),
            card("Blade", "{1}", "Artifact — Equipment", "Equipped creature gets +1/+0.\nEquip {1}", None),
        ],
    );
    let (city, porter, relic, oath, bless, blade) = (7, 8, 9, 10, 11, 12);
    let mut g = table(&d, 0);
    let mine = put(&mut g, 0, porter);
    let foe = put(&mut g, 1, porter);
    let away = [put(&mut g, 1, relic), put(&mut g, 0, blade)];
    let stays = [put(&mut g, 1, oath), put(&mut g, 0, 0)];
    let i = g.enter_card(0, bless, 0, false).unwrap();
    let aura = g.perms[i].id;
    g.attach_to(i, foe);
    let i = g.idx(away[1]).unwrap();
    g.attach_to(i, foe);
    let i = g.make_token(1, 3, 3, 0, vec!["ox".into()]).unwrap();
    let ox = g.perms[i].id;
    g.run_pending();
    g.recalc();
    assert_eq!(pt(&g, foe), (5, 4));
    set(&mut g, foe, |x| {
        (x.counters, x.damage, x.temp_p) = (1, 3, 2);
        x.tapped = true;
    });
    let before = (life(&g, 0), life(&g, 1));
    // I: it enters.
    let saga = put(&mut g, 0, city);
    let mut left: Vec<u32> = g.perms.iter().map(|x| x.id).collect();
    left.sort();
    let human = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert_eq!((human.ctrl, human.colors, human.subtypes.clone()), (0, 1, vec!["human".to_string()]));
    let human = human.id;
    assert_eq!(pt(&g, human), (0, 1));
    let mut want = vec![stays[0], stays[1], saga, human];
    want.sort();
    assert_eq!(left, want, "{:?}", g.log);
    assert_eq!((life(&g, 0), life(&g, 1)), before, "nothing left the battlefield");
    assert!(g.players.iter().all(|p| p.graveyard.is_empty() && p.exile.is_empty()));
    // The turn ends for them too; and nothing phases in while the Human is there.
    g.cleanup(0);
    g.phase_in(1);
    assert!(g.idx(foe).is_none() && g.ext.later.phased.len() == 6, "{:?}", g.log);
    // II: two cards, and 2 life from each.
    library(&mut g, 0, &[CUB, RITE, CUB]);
    trigger(&mut g, saga, "ii — ");
    assert_eq!(g.players[0].hand.len(), 2, "{:?}", g.log);
    assert_eq!((life(&g, 0), life(&g, 1)), (before.0 - 2, before.1 - 2));
    // III: a creature token, for 5 life.
    trigger(&mut g, saga, "iii — ");
    assert_eq!((g.idx(human), life(&g, 0)), (None, before.0 + 3), "{:?}", g.log);
    // Each player's come back in their own untap step, with what was attached to them.
    g.phase_in(0);
    assert!(g.idx(mine).is_some() && [foe, ox, aura, away[0], away[1]].iter().all(|&x| g.idx(x).is_none()));
    g.phase_in(1);
    assert!([foe, ox, aura, away[0], away[1]].iter().all(|&x| g.idx(x).is_some()), "{:?}", g.log);
    let x = perm(&g, foe);
    assert_eq!((pt(&g, foe), x.damage, x.counters, x.tapped), ((6, 5), 0, 1, true));
    assert_eq!((perm(&g, aura).attached, perm(&g, away[1]).attached), (Some(foe), Some(foe)));
    assert_eq!((life(&g, 0), life(&g, 1)), (before.0 + 3, before.1 - 2), "nothing entered");
    assert!(g.ext.later.phased.is_empty() && g.ext.later.phased_by.is_empty());
    // Without a creature token, no life; its controller's other creatures are safe.
    let mut g = table(&d, 0);
    let saga = put(&mut g, 0, city);
    let human = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    kill(&mut g, human);
    let cub = put(&mut g, 0, CUB);
    trigger(&mut g, saga, "iii — ");
    assert_eq!((life(&g, 0), g.idx(cub).is_some()), (0, true), "{:?}", g.log);
}

/// Phased-out permanents over turns: they untap as they phase in (and can attack), a borrowed creature goes
/// home as the turn ends, and a player who leaves takes theirs along.
#[test]
fn phased_out_permanents_and_the_turn() {
    let d = deck(&["The City on the Edge of Forever"]);
    let mut g = game(&[&d, &d, &d]);
    g.log = Some(Vec::new());
    g.active = 0;
    let (a, b, c) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB), put(&mut g, 2, CUB));
    let lent = put(&mut g, 1, CUB);
    let kept = put(&mut g, 2, CUB);
    for (id, ends) in [(lent, ControlEnds::Cleanup { player: None, skip: false }), (kept, ControlEnds::Never)] {
        let i = g.idx(id).unwrap();
        g.gain_control(i, 0, ends);
    }
    for id in [a, b] {
        set(&mut g, id, |x| x.tapped = true);
    }
    g.phase_out(vec![a, b, c, lent, kept]);
    assert!(g.perms.is_empty());
    g.cleanup(0);
    for p in 0..3 {
        library(&mut g, p, &[0; 9]);
    }
    g.take_turn(1, false);
    assert!(g.idx(b).is_some_and(|i| g.perms[i].attacked_turn), "{:?}", g.log);
    assert_eq!([a, c, lent, kept].map(|x| g.idx(x)), [None; 4]);
    // Player 2 leaves: what they own is gone, wherever it is.
    g.players[2].life = 0;
    g.sba();
    assert_eq!(g.ext.later.phased.iter().map(|x| x.id).collect::<Vec<_>>(), [a, lent]);
    g.take_turn(0, false);
    let who = |g: &Game, x: u32| g.idx(x).map(|i| g.perms[i].ctrl);
    assert_eq!([a, b, c, lent, kept].map(|x| who(&g, x)), [Some(0), Some(1), None, Some(1), None], "{:?}", g.log);
    // What a player who left controlled comes back for its owner, on the next one's turn.
    let mut g = game(&[&d, &d, &d]);
    let x = put(&mut g, 0, CUB);
    let i = g.idx(x).unwrap();
    g.gain_control(i, 1, ControlEnds::Never);
    g.phase_out(vec![x]);
    g.players[1].life = 0;
    g.sba();
    g.phase_in(0);
    assert!(g.idx(x).is_none());
    g.phase_in(2);
    g.sba();
    assert_eq!(g.idx(x).map(|i| g.perms[i].ctrl), Some(0));
}

/// "For as long as this is on the battlefield" ends as it phases out (CR 702.26f).
#[test]
fn phasing_out_ends_what_lasted_while_it_was_there() {
    let d = deck(&["The City on the Edge of Forever"]);
    let mut g = table(&d, 0);
    let (thief, prey) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
    let i = g.idx(prey).unwrap();
    g.gain_control(i, 0, ControlEnds::WhileOn(thief));
    assert_eq!(perm(&g, prey).ctrl, 0);
    g.phase_out(vec![thief]);
    assert_eq!(perm(&g, prey).ctrl, 1);
    g.phase_in(0);
    assert_eq!(perm(&g, prey).ctrl, 1);
}

/// Q, Stacking the Deck: the first nonland card from a shuffled library, exiled, can be copied
/// for a card from hand on its owner's turn; the copy is cast for its cost.
#[test]
fn q_stacking_the_deck() {
    use super::ai::exile_fodder;
    let d = deck_and(
        &["Q, Stacking the Deck"],
        vec![
            card("Nova", "{1}{G}", "Sorcery", "You gain 4 life.", None),
            card("Flood", "{X}{U}", "Sorcery", "You gain X life.", None),
            card("Troll", "{G}", "Creature — Troll", "Kicker {2}\nWhen this creature enters, if it was kicked, you gain 6 life.", Some(("3", "3"))),
            card("Bolt", "{B}", "Sorcery", "Destroy target creature.", None),
            card("Hydra", "{G}", "Creature — Hydra", "This creature enters with three +1/+1 counters on it.", Some(("1", "1"))),
        ],
    );
    let (nova, flood, troll, bolt, hydra) = (8, 9, 10, 11, 12);
    // Q enters over `lib`; seat 0 has a Forest in hand and two of each land.
    let with = |lib: &[u16]| {
        let mut g = table(&d, 2);
        library(&mut g, 0, lib);
        g.players[0].hand = vec![0];
        put(&mut g, 0, 7);
        g
    };
    let mut g = with(&[1, nova, 2, 3]);
    let ex = g.players[0].exile.clone();
    assert_eq!((ex.last(), ex.len() + g.players[0].library.len()), (Some(&nova), 4), "{:?}", g.log);
    assert!(ex[..ex.len() - 1].iter().all(|&c| c < 5));
    assert_eq!(g.ext.later.copied_from_exile, [(0, nova)]);
    // The worst card pays for it, the copy costs {1}{G}, and the card stays exiled.
    g.players[0].hand = vec![7, 0];
    assert_eq!(exile_fodder(&g, 0), Some(1));
    let mana = g.mana_available(0);
    assert!(g.copy_exiled(0, 0));
    assert_eq!((life(&g, 0), g.players[0].hand.clone(), mana - g.mana_available(0)), (4, vec![7], 2), "{:?}", g.log);
    assert!(g.players[0].exile.contains(&nova) && g.players[0].exile.contains(&0) && g.players[0].graveyard.is_empty());
    assert!(g.players[0].playable.is_empty() && g.ext.later.cast_copy.is_none());
    // Again, as often as there are cards.
    untap(&mut g);
    assert!(g.copy_exiled(0, 0));
    assert_eq!((life(&g, 0), g.copy_exiled(0, 0)), (8, false), "no card in hand");
    // At any time in their turn, a sorcery's copy too (it is cast as the ability resolves).
    g.players[0].hand = vec![0];
    untap(&mut g);
    for x in g.perms.iter_mut().filter(|x| !x.is(T_LAND)) {
        x.tapped = true;
    }
    g.enter_step(Step::Upkeep);
    assert!(g.may_respond(0) && !g.may_respond(1) && g.copy_exiled(0, 0));
    assert_eq!((life(&g, 0), g.may_respond(0)), (12, false), "{:?}", g.log);
    g.enter_step(Step::Main1);
    // Not on another's turn; and not once it has left exile.
    g.players[0].hand = vec![0];
    g.active = 1;
    assert!(!g.copy_exiled(0, 0));
    g.active = 0;
    g.players[0].exile.retain(|&c| c != nova);
    assert!(!g.copy_exiled(0, 0));
    // With no mana for it the card in hand is gone all the same, and nothing is cast.
    let mut g = with(&[nova]);
    for x in g.perms.iter_mut() {
        x.tapped = true;
    }
    assert!(g.copy_exiled(0, 0));
    assert_eq!((life(&g, 0), g.players[0].hand.len(), g.players[0].playable.len()), (0, 0, 0));
    // X and kicker are paid like any spell's; a permanent's copy is a token.
    let mut g = with(&[flood]);
    let mana = g.mana_available(0) as i32;
    assert!(g.copy_exiled(0, 0));
    assert!(life(&g, 0) > 1 && life(&g, 0) == mana - 1 - g.mana_available(0) as i32, "{:?}", g.log);
    let mut g = with(&[troll]);
    assert!(g.copy_exiled(0, 0));
    let t = g.perms.iter().find(|x| x.card == Some((0, troll))).unwrap();
    assert!(t.is_token() && (t.p, t.t) == (3, 3));
    assert_eq!(life(&g, 0), 6, "kicked: {:?}", g.log);
    let mut g = with(&[hydra]);
    assert!(g.copy_exiled(0, 0));
    let t = g.perms.iter().find(|x| x.card == Some((0, hydra))).unwrap();
    assert!(t.is_token() && t.counters == 3, "{} counters", t.counters);
    // No legal target: no copy is cast.
    let mut g = with(&[bolt]);
    let q = g.perms.iter().find(|x| x.is_creature()).unwrap().id;
    let i = g.idx(q).unwrap();
    g.leave(i, Zone::Exile, false);
    assert!(g.copy_exiled(0, 0));
    assert!(g.players[0].playable.is_empty());
    // Bots do it of their own accord, in their main phase.
    let mut g = with(&[troll]);
    g.players[0].hand = vec![0, 0];
    super::ai::main_phase(&mut g, 0, false);
    assert_eq!((count(&g, 0, troll), g.players[0].exile.contains(&troll)), (1, true), "{:?}", g.log);
}

/// The same for a person: they pick the card to exile, and how the copy is cast.
#[test]
fn q_stacking_the_deck_by_hand() {
    use super::human::{Answer, Ask};
    let d = deck_and(
        &["Q, Stacking the Deck"],
        vec![card("Troll", "{G}", "Creature — Troll", "Kicker {2}\nWhen this creature enters, if it was kicked, you gain 6 life.", Some(("3", "3")))],
    );
    for (how, gained) in [("Troll (", 0), ("kicked", 6), ("", 0)] {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[8]);
        put(&mut g, 0, 7);
        g.players[0].hand = vec![7, CUB];
        let mut did = false;
        let asks = super::human_tests::human(&mut g, move |a, _| match a {
            Ask::Act { actions, .. } if !did => {
                did = true;
                Answer::AutoTap(actions.iter().position(|o| o.label.contains("(exiled)")).unwrap())
            }
            Ask::Pick { prompt, options, .. } if prompt.contains("Exile which") => {
                Answer::Pick(vec![options.iter().position(|o| o.contains("Cub")).unwrap()])
            }
            Ask::Pick { prompt, options, .. } if prompt.contains("Cast the copy") => {
                Answer::Pick(if how.is_empty() { vec![] } else { vec![options.iter().position(|o| o.contains(how)).unwrap()] })
            }
            Ask::Pay { .. } => Answer::Auto,
            _ => Answer::Pass,
        });
        g.human_main(0, false);
        assert_eq!(g.players[0].hand, [7], "{:?}", asks.borrow());
        assert_eq!((count(&g, 0, 8), life(&g, 0)), (usize::from(!how.is_empty()), gained), "{how}: {:?}", g.log);
        assert!(g.players[0].exile.contains(&8) && g.players[0].playable.is_empty());
    }
}

/// The deck of Brazen Bluff's tests: 7 is the Bluff, then these.
fn bluff_deck() -> Prepared {
    deck_and(
        &["Brazen Bluff"],
        vec![
            card("Trickle", "{1}{G}", "Sorcery", "You gain 4 life.", None),
            card("Torrent", "{6}{G}{G}", "Sorcery", "You gain 20 life.", None),
            card("Troll", "{G}", "Creature — Troll", "", Some(("3", "3"))),
            card("Negation", "{U}{U}", "Instant", "Counter target spell.", None),
            card("Bolt", "{B}", "Sorcery", "Destroy target creature.", None),
            card("Relic", "{7}", "Artifact", "Whenever you gain life, draw a card.", None),
            card("Surety", "{1}{G}", "Sorcery", "This spell can't be countered.\nYou gain 4 life.", None),
        ],
    )
}
const TRICKLE: u16 = 8;
const TORRENT: u16 = 9;
const TROLL: u16 = 10;
const NEGATION: u16 = 11;
const BOLT: u16 = 12;
const RELIC: u16 = 13;
const SURETY: u16 = 14;

/// Two of each land for seats 0 and 1.
fn both(d: &Prepared) -> Game<'_> {
    let mut g = table(d, 2);
    for l in 0..10 {
        put(&mut g, 1, l % 5);
    }
    g
}

/// Brazen Bluff: the spell's player exiles it, or the Bluff's player casts one free.
#[test]
fn brazen_bluff() {
    // (Card 7 is Brazen Bluff.)
    let d = bluff_deck();
    // Seat 0 casts `spell` into seat 1's hand of `hand`.
    let play = |spell: u16, hand: &[u16]| {
        let mut g = both(&d);
        g.players[1].hand = hand.to_vec();
        g.players[0].hand = vec![spell];
        g.active = 0;
        g.cast(0, Src::Hand(0), CastOpts::default());
        assert!(g.stack.is_empty() && g.ext.later.bluff.is_none() && g.ext.later.free_counter.is_none());
        g
    };
    // A cheap spell isn't worth letting them have a free one: it is exiled, nobody casts.
    let g = play(TRICKLE, &[7, TORRENT, 0, 0, 0]);
    assert_eq!((life(&g, 0), life(&g, 1)), (0, 0), "{:?}", g.log);
    assert!(g.players[0].exile == [TRICKLE] && g.players[0].graveyard.is_empty());
    assert!(g.players[0].playable.is_empty() && g.players[1].playable.is_empty());
    assert_eq!((g.players[1].hand.clone(), g.players[1].graveyard.clone()), (vec![TORRENT, 0, 0, 0], vec![7]));
    assert_eq!(g.mana_available(1), 8, "it costs {{R}}{{R}}");
    // With one card left in their hand it is let through: they cast that free, first.
    let g = play(TORRENT, &[7, TORRENT]);
    assert_eq!((life(&g, 0), life(&g, 1)), (20, 20), "{:?}", g.log);
    assert_eq!((g.mana_available(1), g.players[1].graveyard.clone()), (8, vec![TORRENT, 7]));
    assert_eq!(g.players[0].graveyard, [TORRENT]);
    // An artifact is a noncreature spell too, on both sides.
    let g = play(RELIC, &[7, RELIC]);
    assert_eq!((count(&g, 0, RELIC), count(&g, 1, RELIC)), (1, 1), "{:?}", g.log);
    // A creature spell can't be its target.
    let g = play(TROLL, &[7, TORRENT]);
    assert_eq!((count(&g, 0, TROLL), g.players[1].hand.clone()), (1, vec![7, TORRENT]));
    // Creatures and lands aren't cast free, nor a spell without a target.
    let mut g = both(&d);
    for (hand, free) in [(vec![TROLL, 0], None), (vec![BOLT], None), (vec![TROLL, TRICKLE, TORRENT], Some(2))] {
        g.players[1].hand = hand;
        assert_eq!(super::ai::free_noncreature(&g, 1), free);
    }
    // A spell that can't be countered can still be exiled by its own player.
    let g = play(SURETY, &[7, TORRENT, 0, 0, 0]);
    assert_eq!((life(&g, 0), g.players[0].exile.clone()), (0, vec![SURETY]), "{:?}", g.log);
    // Two of them: the second answers the first, whose player exiles it or not.
    let mut g = both(&d);
    g.players[0].hand = vec![TORRENT, 7];
    g.players[1].hand = vec![7, TORRENT];
    g.active = 0;
    g.cast(0, Src::Hand(0), CastOpts::default());
    assert!(g.stack.is_empty() && life(&g, 0) == 20, "{:?}", g.log);
    // Not castable with nothing to answer, nor at one's own spell.
    let mut g = both(&d);
    g.players[0].hand = vec![7, TRICKLE];
    g.active = 0;
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()));
    g.cast(0, Src::Hand(1), CastOpts::default());
    assert_eq!((g.players[0].hand.clone(), life(&g, 0)), (vec![7], 4));
}

/// The same with a person at either end of it.
#[test]
fn brazen_bluff_by_hand() {
    use super::human::{Answer, Ask};
    let d = bluff_deck();
    // They cast it at a bot's spell (`hand` beside it), or decline; `pick` is the free card.
    let answer = |spell: u16, hand: &[u16], bluff: bool, pick: &'static str| {
        let mut g = both(&d);
        g.players[0].hand = [&[7], hand].concat();
        g.players[1].hand = vec![spell];
        g.active = 1;
        let asks = super::human_tests::human(&mut g, move |a, _| match a {
            Ask::YesNo { prompt, .. } if prompt.contains("Cast Brazen Bluff?") => Answer::Yes(bluff),
            Ask::YesNo { .. } => Answer::Yes(true),
            Ask::Pick { options, .. } => {
                Answer::Pick(options.iter().position(|o| !pick.is_empty() && o.contains(pick)).into_iter().collect())
            }
            _ => Answer::Auto,
        });
        g.cast(1, Src::Hand(0), CastOpts::default());
        let asks = format!("{:?}", asks.borrow());
        assert!(g.stack.is_empty() && g.ext.later.bluff.is_none() && g.ext.later.free_counter.is_none());
        (g, asks)
    };
    let (g, asks) = answer(TORRENT, &[TRICKLE, TROLL, BOLT, 0], false, "");
    assert_eq!((life(&g, 1), g.players[0].hand.len()), (20, 5), "{asks}");
    // Torrent is worth more than the free spell the bot fears.
    let (g, asks) = answer(TORRENT, &[TRICKLE, TROLL, BOLT], true, "Trickle");
    assert_eq!((life(&g, 0), life(&g, 1)), (4, 20), "{asks} {:?}", g.log);
    assert_eq!((g.players[0].hand.clone(), g.mana_available(0)), (vec![TROLL, BOLT], 8));
    // They need not cast one.
    let (g, _) = answer(TORRENT, &[TRICKLE], true, "");
    assert_eq!((life(&g, 0), g.players[0].hand.clone()), (0, vec![TRICKLE]));
    // A counterspell cast free counters the same spell; not one that can't be countered.
    let (g, asks) = answer(TORRENT, &[NEGATION], true, "");
    assert_eq!((life(&g, 1), g.players[1].graveyard.clone()), (0, vec![TORRENT]), "{asks} {:?}", g.log);
    assert_eq!((g.players[0].graveyard.clone(), g.mana_available(0)), (vec![NEGATION, 7], 8), "{asks}");
    // Never asked about a creature spell, their own spell, or without {R}{R}.
    let (_, asks) = answer(TROLL, &[TORRENT], true, "");
    assert!(!asks.contains("Brazen Bluff?"), "{asks}");
    // A bot answers their spell: they exile it, or keep it.
    for (exile, gained, theirs) in [(true, 0, 0), (false, 4, 20)] {
        let mut g = both(&d);
        g.players[0].hand = vec![TRICKLE];
        g.players[1].hand = vec![7, TORRENT];
        g.active = 0;
        let asks = super::human_tests::human(&mut g, move |a, _| match a {
            Ask::YesNo { prompt, .. } if prompt.contains("Exile Trickle?") => Answer::Yes(exile),
            _ => Answer::Auto,
        });
        g.cast(0, Src::Hand(0), CastOpts::default());
        assert_eq!((life(&g, 0), life(&g, 1)), (gained, theirs), "{:?} {:?}", asks.borrow(), g.log);
        assert_eq!(g.players[0].exile.len(), usize::from(exile));
    }
}

/// A commander exiled this way is back in the command zone; a copy of a spell can be
/// answered too, and ceases to exist.
#[test]
fn brazen_bluff_at_a_commander_and_a_copy() {
    let d = bluff_deck();
    let with = || {
        let mut g = both(&d);
        g.players[1].hand = vec![7, TORRENT, 0, 0, 0];
        g.active = 0;
        g
    };
    let mut g = with();
    g.players[0].command = vec![(TRICKLE, 1)];
    assert!(g.cast(0, Src::Command(0), CastOpts::default()));
    assert_eq!((g.players[0].command.clone(), g.players[0].exile.len()), (vec![(TRICKLE, 1)], 0), "{:?}", g.log);
    assert_eq!((life(&g, 0), g.players[1].graveyard.clone()), (0, vec![7]));
    let mut g = with();
    g.copy_spell_as(0, ((0, TRICKLE), false), (None, false, false), None);
    assert_eq!((life(&g, 0), g.players[1].graveyard.clone()), (0, vec![7]), "{:?}", g.log);
    assert!(g.stack.is_empty() && g.players[0].exile.is_empty() && g.players[0].graveyard.is_empty());
}
