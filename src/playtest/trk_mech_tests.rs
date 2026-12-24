//! Star Trek's mechanics in play: dilemmas, beam me up, missions, cards leaving graveyards.

use super::league_cards_tests::{cast, drawn, kill, life, pt, table, tokens, trigger, CUB, RITE};
use super::tests::*;
use super::trk_tests::*;
use super::*;
use crate::card::Card;

/// "Choose one or both" (one dilemma, however many modes), and a plain land-free cantrip.
fn choice() -> Card {
    card(
        "Crossroads",
        "{1}",
        "Sorcery",
        "Choose one or both —\n• You gain 1 life.\n• Draw a card.",
        None,
    )
}

/// Casts card `k` of player 0's graveyard, which must be `idx`.
fn cast_grave(g: &mut Game, idx: u16) -> bool {
    let k = g.players[0].graveyard.iter().position(|&c| c == idx).expect("in the graveyard");
    let ok = g.cast(0, Src::Graveyard(k), CastOpts::default());
    g.run_pending();
    g.sba();
    ok
}

fn countp(g: &Game, p: usize, f: impl Fn(&Perm) -> bool) -> usize {
    g.perms.iter().filter(|x| x.ctrl as usize == p && f(x)).count()
}

fn others(g: &Game, id: u32) -> i16 {
    perm(g, id).other_counters
}

#[test]
fn choosing_modes_is_facing_a_dilemma() {
    let names = [
        "Elim Garak, Simple Tailor",
        "Jett Reno, Problem Solver",
        "Melkotian Adjudicator",
        "Obsidian Order Operative",
        "Seven of Nine",
        "Tell Me What You See",
        "Gabriel Lorca, Mirror Menace",
        "Captain Benjamin Sisko",
        "The Caretaker",
    ];
    let d = deck_and(&names, vec![choice()]);
    let modal = 7 + names.len() as u16;

    // Garak: each opponent loses 2, once for both modes; nothing for a plain spell, nor
    // when an opponent chooses.
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!((life(&g, 0), life(&g, 1)), (0, 0));
    cast(&mut g, modal, CastOpts::default());
    assert_eq!((life(&g, 0), life(&g, 1)), (3, -2), "2 from Garak, 1 from the spell: {:?}", g.log);
    assert_eq!(drawn(&g, 0), 1, "both modes");
    g.players[1].hand.push(modal);
    put(&mut g, 1, 0);
    g.active = 1;
    let h = g.players[1].hand.iter().position(|&c| c == modal).unwrap();
    assert!(g.cast(1, Src::Hand(h), CastOpts::default()));
    g.run_pending();
    assert_eq!((life(&g, 0), life(&g, 1)), (3, -1), "their dilemma isn't ours");

    // The trigger resolves before the spell that caused it.
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    cast(&mut g, modal, CastOpts::default());
    let log = g.log.clone().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:?}"));
    assert!(at("resolves Elim Garak") < at("resolves Crossroads"));

    // Reno and the Adjudicator grow; the Operative drains 1; Seven draws.
    let mut g = table(&d, 2);
    let (reno, adj) = (put(&mut g, 0, 8), put(&mut g, 0, 9));
    put(&mut g, 0, 10);
    put(&mut g, 0, 11);
    cast(&mut g, modal, CastOpts::default());
    assert_eq!((pt(&g, reno), pt(&g, adj)), ((2, 3), (3, 2)));
    assert_eq!((life(&g, 0), life(&g, 1)), (2, -1));
    assert_eq!(drawn(&g, 0), 2, "Seven and the spell");

    // Tell Me What You See may return to its owner's hand: a bot does when it can use it again.
    let mut g = table(&d, 2);
    let tell = put(&mut g, 0, 12);
    let k = ability_of(&g, tell, |a| a.text.contains("return ~ to its owner's hand"));
    assert!(g.abilities_of(perm(&g, tell))[k].optional);

    // Lorca comes back from the graveyard for {B}, and only from there.
    let mut g = table(&d, 2);
    g.players[0].graveyard.push(13);
    cast(&mut g, modal, CastOpts::default());
    assert!(g.players[0].hand.contains(&13), "{:?}", g.log);
    assert!(!g.players[0].graveyard.contains(&13));
    assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), 2, "{{1}} and {{B}}");
    let mut g = table(&d, 0);
    put(&mut g, 0, 0);
    g.players[0].graveyard.push(13);
    cast(&mut g, modal, CastOpts::default());
    assert!(g.players[0].graveyard.contains(&13), "no black mana");

    // Sisko: an Officer at the end step for each dilemma this turn.
    let mut g = table(&d, 2);
    let sisko = put(&mut g, 0, 14);
    for _ in 0..3 {
        cast(&mut g, modal, CastOpts::default());
    }
    trigger(&mut g, sisko, "at the beginning of your end step");
    assert_eq!(tokens(&g, 0), vec![(1, 1); 3]);
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.subtypes == ["officer"] && x.colors == 1 << 3));
    g.begin_turn_extra();
    trigger(&mut g, sisko, "at the beginning of your end step");
    assert_eq!(tokens(&g, 0).len(), 3, "a new turn: none faced yet");

    // The Caretaker: only after a dilemma; the opponent exiles down to a nonland card, cast free.
    let mut g = table(&d, 0);
    put(&mut g, 0, 0);
    let care = put(&mut g, 0, 15);
    g.players[1].library = vec![CUB, CUB, 0, 1].into();
    trigger(&mut g, care, "at the beginning of each end step");
    assert_eq!(g.players[1].library.len(), 4, "no dilemma");
    cast(&mut g, modal, CastOpts::default());
    trigger(&mut g, care, "at the beginning of each end step");
    assert_eq!(g.players[1].library, [CUB], "two lands and a Cub: {:?}", g.log);
    let cub = g.perms.iter().find(|x| x.card == Some((1, CUB)));
    assert!(cub.is_some_and(|x| x.ctrl == 0 && x.owner == 1), "{:?}", g.log);
}

#[test]
fn beam_me_up_casts_from_the_graveyard_for_a_creature_returned() {
    let names = [
        "Adversary by Algorithm",
        "Boarding Action",
        "Energize",
        "Federation Resupply",
        "Final Frontier",
        "Open Communications",
        "Pattern Buffer Preservation",
        "Pure Energy",
        "There's Coffee in that Nebula",
        "Transporter Malfunction",
        "Class-F Shuttlecraft",
        "Marooned",
        "Scotty, Miracle Worker",
    ];
    let d = deck_and(&names, vec![card("Zap", "{R}", "Instant", "Zap deals 2 damage to any target.", None)]);

    // (cost of the card, of its beam me up)
    let costs = [(3, 4), (2, 3), (2, 4), (2, 4), (3, 2), (1, 3), (2, 2), (2, 3), (2, 3), (2, 6)];
    for (k, (plain, beam)) in costs.into_iter().enumerate() {
        let idx = 7 + k as u16;
        let name = names[k];
        let mut g = table(&d, 3);
        let theirs = put(&mut g, 1, CUB);
        g.players[0].library = vec![RITE, RITE, 17, 1, 0].into();
        g.players[0].graveyard.push(idx);
        assert!(!cast_grave(&mut g, idx), "{name}: no creature to return");
        let cub = put(&mut g, 0, CUB);
        let two = put(&mut g, 0, CUB);
        let mana = |g: &Game| g.perms.iter().filter(|x| x.is(T_LAND) && x.ctrl == 0 && x.tapped).count();
        assert!(cast_grave(&mut g, idx), "{name}: {:?}", g.log);
        // (Final Frontier's land enters tapped.)
        assert_eq!(mana(&g), beam + (k == 4) as usize, "{name}");
        assert_eq!(g.idx(cub).is_some() as u8 + g.idx(two).is_some() as u8, 1, "{name}: one returned");
        assert!(g.players[0].hand.contains(&CUB), "{name}");
        assert!(g.players[0].exile.contains(&idx) && !g.players[0].graveyard.contains(&idx), "{name}: exiled");
        let hand = g.players[0].hand.len() - 1;
        match k {
            0 => assert_eq!(tokens(&g, 0), [(3, 3)]),
            1 => assert!(tokens(&g, 0) == [(2, 1)] && g.perms.iter().any(|x| x.is_token() && x.has(HASTE))),
            2 => assert!(g.idx(theirs).is_none() && g.players[1].hand.contains(&CUB)),
            3 => assert!(g.players[0].hand.contains(&17), "the Spacecraft"),
            4 => assert_eq!(countp(&g, 0, |x| x.is(T_LAND)), 16),
            5 => assert_eq!(hand, 1),
            6 => assert!(hand == 1 && g.players[0].graveyard.len() == 1),
            7 => assert_eq!(g.perms.iter().map(|x| x.counters).sum::<i16>(), 2),
            8 => assert_eq!(hand, 1),
            _ => assert!(g.idx(theirs).is_none() || life(&g, 1) == -3),
        }
        // From the hand: the printed cost, no creature, and then the graveyard.
        let mut g = table(&d, 3);
        put(&mut g, 1, CUB);
        g.players[0].library = vec![RITE, RITE, 17, 1, 0].into();
        put(&mut g, 0, CUB);
        cast(&mut g, idx, CastOpts::default());
        assert_eq!(mana(&g), plain + (k == 4) as usize, "{name}");
        assert_eq!(countp(&g, 0, |x| x.is_creature() && !x.is_token()), 1, "{name}");
        assert!(g.players[0].graveyard.contains(&idx), "{name}");
    }

    // Countered, it's exiled too; and it can be cast only as a sorcery.
    let mut g = table(&d, 2);
    put(&mut g, 0, CUB);
    g.players[0].graveyard.push(12);
    assert!(g.beam_cost(0, g.card((0, 12))).is_some());

    // Marooned: the creature stays tapped and can't be the one returned.
    let mut g = table(&d, 2);
    let cub = put(&mut g, 0, CUB);
    let i = g.enter_card(0, 18, 0, false).unwrap();
    g.attach_to(i, cub);
    g.recalc();
    g.players[0].graveyard.push(12);
    assert!(!cast_grave(&mut g, 12), "the only creature can't be beamed up");
    put(&mut g, 0, CUB);
    assert!(cast_grave(&mut g, 12));
    assert!(g.idx(cub).is_some());

    // Scotty: any instant or sorcery card in the graveyard for its mana cost, in the main
    // phase, and never by returning him.
    let zap = 7 + names.len() as u16;
    let mut g = table(&d, 2);
    let scotty = put(&mut g, 0, 19);
    g.players[0].graveyard = vec![zap, CUB, zap];
    assert!(!cast_grave(&mut g, zap), "only Scotty to return");
    let cub = put(&mut g, 0, CUB);
    g.active = 1;
    assert!(!cast_grave(&mut g, zap), "not our main phase");
    g.active = 0;
    assert!(!cast_grave(&mut g, CUB), "only instants and sorceries");
    assert!(cast_grave(&mut g, zap), "{:?}", g.log);
    assert!(g.idx(cub).is_none() && g.idx(scotty).is_some());
    assert_eq!(life(&g, 1), -2);
    assert_eq!(g.players[0].exile, [zap]);
    // An opponent's Scotty gives us nothing.
    let mut g = table(&d, 2);
    put(&mut g, 1, 19);
    put(&mut g, 0, CUB);
    g.players[0].graveyard = vec![zap];
    assert!(!cast_grave(&mut g, zap));
}

#[test]
fn cards_leaving_the_graveyard_set_off_their_watchers() {
    let names = [
        "Blastoneuron",
        "Sela, Tal Shiar Paradox",
        "Hologram Stalker",
        "Vash, Freelance Archaeologist",
    ];
    let d = deck_and(&names, vec![card("Empty", "{1}", "Sorcery", "Return up to two target creature cards from your graveyard to your hand.", None)]);
    // Blastoneuron: its own exile leaves the graveyard, and the copy has haste for a turn.
    let mut g = table(&d, 2);
    g.players[0].graveyard = vec![CUB];
    cast(&mut g, 7, CastOpts::default());
    assert!(g.players[0].exile.contains(&CUB));
    let copy = g.perms.iter().find(|x| x.is_token()).expect("the copy");
    assert!((copy.p, copy.t) == (2, 2) && copy.has(HASTE));
    assert_eq!((life(&g, 0), life(&g, 1)), (1, -1));
    g.sacrifice_end_step_tokens();
    assert!(tokens(&g, 0).is_empty(), "sacrificed at the end step");

    // Sela: the attack exiles a card; once for two cards leaving together; not for an
    // opponent's graveyard.
    let mut g = table(&d, 2);
    let sela = put(&mut g, 0, 8);
    g.players[0].graveyard = vec![CUB, CUB];
    cast(&mut g, 11, CastOpts::default());
    assert_eq!(g.players[0].graveyard, [11], "{:?}", g.log);
    assert_eq!(tokens(&g, 0), [(2, 2)], "one batch");
    assert!(g.perms.iter().any(|x| x.is_token() && x.tapped && x.subtypes == ["romulan"] && x.colors == 1 << 2));
    g.players[0].graveyard.clear();
    g.players[1].graveyard = vec![CUB];
    trigger(&mut g, sela, "whenever ~ attacks");
    assert!(g.players[1].graveyard.is_empty() && g.players[1].exile == [CUB]);
    assert_eq!(tokens(&g, 0).len(), 1, "theirs");

    // The Stalker's own return, and Vash's draw: once each turn.
    let mut g = table(&d, 2);
    let vash = put(&mut g, 0, 10);
    g.players[0].graveyard = vec![0, CUB, RITE];
    cast(&mut g, 9, CastOpts::default());
    assert_eq!(g.players[0].graveyard.len(), 2, "a permanent card returned");
    assert_eq!(tokens(&g, 0), [(3, 3)]);
    assert_eq!(drawn(&g, 0), 1);
    g.players[0].graveyard.push(9);
    g.emit(compile::Ev::LeavesGraveyard, 0, None);
    g.run_pending();
    assert_eq!((tokens(&g, 0).len(), drawn(&g, 0)), (1, 1), "only once each turn");
    g.players[0].library = vec![0, 0, 0].into();
    trigger(&mut g, vash, "at the beginning of your upkeep");
}

#[test]
fn missions_count_quests_before_what_depends_on_them() {
    let names = [
        "Anthropological Mission",
        "Conquest Mission",
        "Exploratory Mission",
        "Support Mission",
        "Vengeance Mission",
        "Peace in Our Time",
        "Beckett Mariner, Impetuous Ensign",
        "Seven of Nine, Unassimilated",
    ];
    let d = deck_and(&names, vec![card("Bot", "{1}", "Artifact", "", None)]);
    let set = |g: &mut Game, id: u32, n: i16| {
        let i = g.idx(id).unwrap();
        g.perms[i].other_counters = n;
    };

    // Anthropological: loot, then a clean draw from the third counter - its own.
    let mut g = table(&d, 3);
    let m = put(&mut g, 0, 7);
    cast(&mut g, CUB, CastOpts::default());
    assert_eq!(others(&g, m), 0, "a creature spell");
    g.players[0].hand = vec![CUB, CUB];
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!((others(&g, m), drawn(&g, 0), g.players[0].hand.len()), (1, 1, 2));
    set(&mut g, m, 2);
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!((others(&g, m), drawn(&g, 0), g.players[0].hand.len()), (3, 2, 3), "three now");

    // Conquest: one Borg, two from the sixth counter; tokens don't count.
    let bot = 7 + names.len() as u16;
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 8);
    set(&mut g, m, 4);
    put(&mut g, 0, bot);
    assert_eq!((others(&g, m), tokens(&g, 0).len()), (5, 1));
    put(&mut g, 0, bot);
    assert_eq!((others(&g, m), tokens(&g, 0).len()), (6, 3));
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.subtypes == ["borg"] && x.is(T_ARTIFACT) && x.colors == 0));

    // Support: one +1/+1 counter, two from the fifth.
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 10);
    set(&mut g, m, 3);
    let a = put(&mut g, 0, CUB);
    let b = put(&mut g, 0, CUB);
    assert_eq!((others(&g, m), pt(&g, a), pt(&g, b)), (5, (3, 3), (4, 4)));
    put(&mut g, 1, CUB);
    assert_eq!(others(&g, m), 5);

    // Vengeance: any creature; 2 life from the seventh.
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 11);
    set(&mut g, m, 5);
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
    kill(&mut g, a);
    assert_eq!((others(&g, m), life(&g, 1)), (6, -1));
    kill(&mut g, b);
    assert_eq!((others(&g, m), life(&g, 1)), (7, -3));

    // Exploratory: impulse the next nonland card; {R}{R} from the fifth counter.
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 9);
    set(&mut g, m, 3);
    g.players[0].library = vec![RITE, CUB, 0, 0, RITE, 1].into();
    put(&mut g, 0, 0);
    assert_eq!((others(&g, m), g.players[0].pool), (4, 0), "{:?}", g.log);
    assert_eq!(g.players[0].exile, [1, RITE]);
    assert_eq!(g.players[0].playable.iter().map(|x| x.card.1).collect::<Vec<_>>(), [RITE]);
    put(&mut g, 0, 0);
    assert_eq!((others(&g, m), g.players[0].pool), (5, 2), "{:?}", g.log);
    assert!(g.players[0].playable.iter().any(|x| x.card.1 == CUB));

    // Peace: the player whose combat it is draws and doesn't attack; twelve counters win.
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 12);
    let cub = put(&mut g, 0, CUB);
    trigger(&mut g, m, "at the beginning of combat");
    assert_eq!((others(&g, m), drawn(&g, 0)), (1, 1));
    assert!(!g.can_attack(g.idx(cub).unwrap()));
    g.begin_turn_extra();
    assert!(g.can_attack(g.idx(cub).unwrap()), "only that turn");
    g.active = 1;
    trigger(&mut g, m, "at the beginning of combat");
    assert_eq!((others(&g, m), drawn(&g, 1)), (2, 1));
    g.active = 0;
    set(&mut g, m, 11);
    trigger(&mut g, m, "at the beginning of your upkeep");
    assert!(g.players[1].alive);
    set(&mut g, m, 12);
    trigger(&mut g, m, "at the beginning of your upkeep");
    assert!(!g.players[1].alive, "{:?}", g.log);

    // Beckett: the third promotion goes off for 2 to each opponent and starts over.
    let mut g = table(&d, 2);
    let b = put(&mut g, 0, 13);
    for want in [(1, 0), (2, 0), (0, -2), (1, -2)] {
        let i = g.idx(b).unwrap();
        g.perms[i].tapped = true;
        g.became_tapped(b);
        g.run_pending();
        assert_eq!((others(&g, b), life(&g, 1)), want);
    }

    // Seven: draws, and discards with fewer than five land names; 7/9 at seven names.
    let mut g = table(&d, 2);
    let i = g.perms.iter().position(|x| x.card == Some((0, 4))).unwrap();
    g.perms.remove(i);
    let i = g.perms.iter().position(|x| x.card == Some((0, 4))).unwrap();
    g.perms.remove(i);
    let seven = put(&mut g, 0, 14);
    g.players[0].hand = vec![CUB];
    trigger(&mut g, seven, "main phase");
    assert_eq!((drawn(&g, 0), g.players[0].hand.len()), (1, 1), "four names");
    put(&mut g, 0, 4);
    trigger(&mut g, seven, "main phase");
    assert_eq!((drawn(&g, 0), g.players[0].hand.len()), (2, 2), "five names");
}

/// What the simulator makes of a card: `CARDS="A|B" ... -- --ignored read_cards --nocapture`.
#[test]
#[ignore]
fn read_cards() {
    for n in std::env::var("CARDS").unwrap().split('|') {
        let card = trk().get(n).unwrap_or_else(|| panic!("{n}"));
        let c = compile(card);
        println!("## {n}: kw {:x} rules {:x} self_reduce {:?}", c.kw, c.rules, c.self_reduce);
        println!("  produces {:b} unread {:?}", c.produces, crate::abilities::parse(card).unparsed);
        for a in &c.abilities {
            println!(
                "  {:?} [{:?}{}{}] {:?}\n     {:?}\n     slots {:?}",
                a.trig,
                a.cond,
                if a.optional { " may" } else { "" },
                a.pay.as_ref().map_or(String::new(), |p| format!(" pay {p:?}")),
                a.text,
                a.effects,
                compile::announce_slots_or_gap(a).map(|v| v.iter().map(|s| format!("{:?}", s.kind)).collect::<Vec<_>>()),
            );
            for v in &a.mode_views {
                println!("       mode {:?} {:?}", v.text, v.effects);
            }
        }
    }
}

/// Every line of the set as the reader sees it (`!` in front of one it can't read).
#[test]
#[ignore]
fn all_lines() {
    for c in trk().cards.iter() {
        let p = crate::abilities::parse(c);
        for a in &p.abilities {
            println!("{} | {} | {:?}", c.name, a.text, a.effects.len());
            for m in &a.mode_texts {
                println!("{} |    • {m}", c.name);
            }
        }
        for u in &p.unparsed {
            println!("{} | ! {u}", c.name);
        }
    }
}
#[test]
#[ignore]
fn read_targets() {
    for t in std::env::var("CARDS").unwrap_or_default().split('|') {
        eprintln!("{t} => {:?}", crate::abilities::read_target(t, false));
    }
}
