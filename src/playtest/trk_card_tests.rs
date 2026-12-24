//! Star Trek cards whose effects are their own (`special`, `later`), each against its printed
//! text, in play.

use super::compile::Phase;
use super::league_cards_tests::*;
use super::tests::*;
use super::trk_tests::deck_and;
use super::*;

/// The Star Trek test deck, then a few plain cards.
fn deck(names: &[&str]) -> Prepared {
    deck_and(names, Vec::new())
}

pub(super) fn plain() -> CastOpts {
    CastOpts::default()
}

/// Card `name`'s place in a deck of `names`.
pub(super) fn at(names: &[&str], name: &str) -> u16 {
    7 + names.iter().position(|n| n.starts_with(name)).unwrap() as u16
}

pub(super) fn phase(g: &mut Game, p: usize, phase: Phase) {
    g.phase_triggers(p, phase);
    g.run_pending();
    g.sba();
}

/// Player `p`'s permanents that are card `idx`.
fn ids(g: &Game, p: usize, idx: u16) -> Vec<u32> {
    let mine = |x: &&Perm| x.ctrl as usize == p && x.card.is_some_and(|c| c.1 == idx) && !x.is_token();
    g.perms.iter().filter(mine).map(|x| x.id).collect()
}

pub(super) fn library(g: &mut Game, p: usize, top_last: &[u16]) {
    g.players[p].library = top_last.to_vec().into();
}

#[test]
fn removal_and_tricks() {
    let names = ["70,000 Light-Years from Home", "A Good Day to Die", "Planetary Bombardment", "Khaaaaaaaaaaaannn!", "Suurok-Class Science Vessel"];
    let d = deck(&names);
    // 70,000 Light-Years: exiled, and its controller finds a basic.
    let mut g = table(&d, 1);
    let theirs = put(&mut g, 1, CUB);
    library(&mut g, 1, &[RITE, 2, CUB]);
    cast(&mut g, 7, plain());
    assert!(g.idx(theirs).is_none());
    assert_eq!((g.players[1].exile.clone(), g.players[1].hand.clone()), (vec![CUB], vec![2]));
    // ... a Spacecraft that isn't a creature too.
    let mut g = table(&d, 1);
    let ship = put(&mut g, 1, 11);
    cast(&mut g, 7, plain());
    assert!(g.idx(ship).is_none());

    // A Good Day to Die: +2/+0; a card when it dies this turn, not after.
    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 8, plain());
    assert_eq!((pt(&g, cub), drawn(&g, 0)), ((4, 2), 0));
    kill(&mut g, cub);
    assert_eq!(drawn(&g, 0), 1);
    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 8, plain());
    g.cleanup(0);
    assert_eq!(pt(&g, cub), (2, 2));
    kill(&mut g, cub);
    assert_eq!(drawn(&g, 0), 0, "the next turn");

    // Planetary Bombardment: 2, or 4 once a creature died this turn.
    let mut g = table(&d, 2);
    let big = put(&mut g, 1, CUB);
    g.perms.iter_mut().find(|x| x.id == big).unwrap().counters = 3;
    g.recalc();
    cast(&mut g, 9, plain());
    assert_eq!(perm(&g, big).damage, 2);
    let small = put(&mut g, 1, CUB);
    kill(&mut g, small);
    g.perms.iter_mut().find(|x| x.id == big).unwrap().damage = 0;
    cast(&mut g, 9, plain());
    assert_eq!(perm(&g, big).damage, 4);

    // Khaaan: twice X, and exile if it would die this turn.
    let mut g = table(&d, 1);
    let theirs = put(&mut g, 1, CUB);
    cast(&mut g, 10, plain());
    assert!(g.idx(theirs).is_none(), "{:?}", g.log);
    assert_eq!((g.players[1].exile.clone(), g.players[1].graveyard.clone()), (vec![CUB], vec![]));
}

#[test]
fn sagas_draw_exile_and_give_back() {
    let names = ["All Good Things...", "The Measure of a Man", "The Naked Time", "The Wrath of Khan", "The Inner Light", "Those Old Scientists"];
    let d = deck(&names);
    // All Good Things: three chapters of two cards for one; 10 life if they share a type.
    for (hand, gained) in [(vec![CUB, CUB, CUB], 10), (vec![RITE, CUB, 0], 0)] {
        let mut g = table(&d, 0);
        g.players[0].hand.clear();
        let saga = put(&mut g, 0, 7);
        g.players[0].exile.clear();
        g.ext.later.exiled.clear();
        for (k, &c) in hand.iter().enumerate() {
            library(&mut g, 0, &[c, c]);
            g.players[0].hand.clear();
            trigger(&mut g, saga, if k == 0 { "i, ii, iii" } else { "i, ii, iii" });
            assert_eq!((g.players[0].hand.len(), g.players[0].exile.len()), (1, k + 1), "{:?}", g.log);
        }
        let before = life(&g, 0);
        trigger(&mut g, saga, "iv — ");
        assert_eq!(life(&g, 0) - before, gained);
    }

    // The Measure of a Man: a nontoken artifact or creature, back in chapter III with 2 life.
    let mut g = table(&d, 0);
    let theirs = put(&mut g, 1, CUB);
    let saga = put(&mut g, 0, 8);
    assert!(g.idx(theirs).is_none());
    assert_eq!(g.players[1].exile, [CUB]);
    trigger(&mut g, saga, "ii — ");
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Clue).count(), 1);
    trigger(&mut g, saga, "iii — ");
    assert_eq!((count(&g, 1, CUB), life(&g, 0)), (1, 2), "its owner's");
    // Not a token.
    let mut g = table(&d, 0);
    let t = token(&mut g, 1, 5);
    put(&mut g, 0, 8);
    assert!(g.idx(t).is_some());

    // The Naked Time: a basic Mountain; counters and haste this turn; a land gone.
    let mut g = table(&d, 0);
    library(&mut g, 0, &[RITE, 4, 0]);
    let saga = put(&mut g, 0, 9);
    assert_eq!(count(&g, 0, 4), 1);
    assert!(g.perms.iter().find(|x| x.is(T_LAND)).unwrap().tapped);
    trigger(&mut g, saga, "ii — ");
    let cub = put(&mut g, 0, CUB);
    assert_eq!((pt(&g, cub), perm(&g, cub).has(HASTE)), ((3, 3), true));
    let not_mine = put(&mut g, 1, CUB);
    assert_eq!(pt(&g, not_mine), (2, 2));
    trigger(&mut g, saga, "iii — ");
    assert_eq!(count(&g, 0, 4), 0);
    g.cleanup(0);
    let cub = put(&mut g, 0, CUB);
    assert_eq!(pt(&g, cub), (2, 2), "only that turn");

    // The Wrath of Khan: 4 damage, and what survives is taken at combat.
    let mut g = table(&d, 0);
    let big = put(&mut g, 1, CUB);
    g.perms.iter_mut().find(|x| x.id == big).unwrap().counters = 4;
    g.perms.iter_mut().find(|x| x.id == big).unwrap().tapped = true;
    g.recalc();
    let saga = put(&mut g, 0, 10);
    assert_eq!((perm(&g, big).damage, perm(&g, big).ctrl), (4, 1));
    phase(&mut g, 0, Phase::Combat);
    let x = perm(&g, big);
    assert_eq!((x.ctrl, x.tapped, x.has(HASTE)), (0, false, true), "{:?}", g.log);
    g.cleanup(0);
    assert_eq!(perm(&g, big).ctrl, 1);
    g.players[0].hand = vec![0];
    trigger(&mut g, saga, "ii — ");
    assert_eq!((g.players[0].exile.clone(), drawn(&g, 0)), (vec![0], 1));
    trigger(&mut g, saga, "iii — ");
    assert_eq!(count(&g, 1, CUB), 0);

    // The Inner Light: a green or white creature back; cards for combat damage; life.
    let mut g = table(&d, 0);
    g.players[0].graveyard = vec![CUB];
    let saga = put(&mut g, 0, 11);
    let cub = ids(&g, 0, CUB)[0];
    trigger(&mut g, saga, "ii — ");
    g.later_hit(cub, 2);
    g.run_pending();
    assert_eq!(drawn(&g, 0), 2);
    let before = life(&g, 0);
    trigger(&mut g, saga, "iii — ");
    assert_eq!(life(&g, 0) - before, 2);
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), 1);

    // Those Old Scientists: loot two; an artifact, instant or sorcery back; two cards away.
    let mut g = table(&d, 0);
    let saga = put(&mut g, 0, 12);
    assert_eq!((drawn(&g, 0), g.players[0].graveyard.len()), (2, 2));
    g.players[0].hand.clear();
    g.players[0].graveyard = vec![CUB, RITE, 0];
    trigger(&mut g, saga, "ii — ");
    assert_eq!(g.players[0].hand, [RITE]);
    g.players[0].graveyard = vec![CUB, RITE, 0];
    let before = g.players[0].library.len();
    trigger(&mut g, saga, "iii — ");
    assert_eq!((g.players[0].graveyard.len(), g.players[0].library.len()), (1, before + 2));
}

#[test]
fn enters_effects() {
    let names = [
        "Andromedan Automatons",
        "Captain Kathryn Janeway",
        "Constable Odo",
        "Dr. Leonard \"Bones\" McCoy",
        "Ensign Pavel Chekov",
        "Salt Vampire",
        "Sylvia Tilly, Joy of Discovery",
        "Temporal Conqueror",
        "Deanna Troi, Psychic Counsel",
        "Genesis Device",
        "V'Ger, the Intruder",
        "Tea, Earl Grey, Hot",
    ];
    let d = deck(&names);
    let n = |name| at(&names, name);
    // Andromedan Automatons: every other copy.
    let mut g = table(&d, 0);
    library(&mut g, 0, &[7, CUB, 7, 0]);
    put(&mut g, 0, 7);
    assert_eq!((g.players[0].hand.clone(), g.players[0].library.len()), (vec![7, 7], 2));

    // Janeway explores as she enters, and so does another creature: a land to hand, or a
    // +1/+1 counter.
    let mut g = table(&d, 0);
    library(&mut g, 0, &[RITE, 0]);
    let jane = put(&mut g, 0, n("Captain K"));
    assert_eq!((g.players[0].hand.clone(), pt(&g, jane)), (vec![0], (2, 3)));
    let cub = put(&mut g, 0, CUB);
    assert_eq!((pt(&g, cub), pt(&g, jane)), ((3, 3), (2, 3)), "{:?}", g.log);
    let theirs = put(&mut g, 1, CUB);
    assert_eq!(pt(&g, theirs), (2, 2));

    // Odo: tapped with two stun counters, or two Clues.
    let mut g = table(&d, 0);
    put(&mut g, 0, n("Constable"));
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Clue).count(), 2);
    let mut g = table(&d, 0);
    let big = token(&mut g, 1, 8);
    let k = put(&mut g, 0, n("Constable"));
    let clues = g.perms.iter().filter(|x| x.tok == Tok::Clue).count();
    let x = perm(&g, big);
    assert!(g.idx(k).is_some() && (x.tapped && x.stun == 2) != (clues == 2), "one mode: {:?}", g.log);

    // Bones: a permanent card that isn't a Doctor comes back to hand.
    let mut g = table(&d, 0);
    g.players[0].graveyard = vec![RITE, n("Dr. L"), CUB];
    put(&mut g, 0, n("Dr. L"));
    assert_eq!(g.players[0].hand, [CUB], "{:?}", g.log);

    // Chekov: five land names, five cards from each opponent; one land of theirs to play.
    let mut g = table(&d, 1);
    library(&mut g, 1, &[RITE, RITE, CUB, 0, CUB, CUB, 3]);
    put(&mut g, 0, n("Ensign"));
    assert_eq!((g.players[1].exile.len(), g.players[1].library.len()), (5, 2));
    let may: Vec<_> = g.players[0].playable.iter().map(|x| x.card).collect();
    assert_eq!(may.len(), 1);
    assert!(may[0].0 == 1 && [0, 3].contains(&may[0].1));
    phase(&mut g, 0, Phase::End);
    g.cleanup(0);
    assert_eq!(g.players[0].playable.len(), 1, "for as long as it remains exiled");

    // Salt Vampire: a nonland card from their hand, and they draw.
    let mut g = table(&d, 0);
    g.players[1].hand = vec![0, CUB];
    put(&mut g, 0, n("Salt"));
    assert_eq!((g.players[1].exile.clone(), g.players[1].hand.len(), drawn(&g, 1)), (vec![CUB], 2, 1));

    // Tilly: {1} and a graveyard card for a counter.
    let mut g = table(&d, 1);
    let tilly = put(&mut g, 0, n("Sylvia"));
    g.players[0].graveyard = vec![RITE];
    phase(&mut g, 0, Phase::Combat);
    assert_eq!((g.players[0].graveyard.len(), g.players[0].exile.clone()), (0, vec![RITE]), "{:?}", g.log);
    assert_eq!(pt(&g, tilly), (3, 3));
    phase(&mut g, 0, Phase::Combat);
    assert_eq!(pt(&g, tilly), (3, 3), "no card to exile");

    // Temporal Conqueror: a land from the graveyard, or a Treasure.
    for (top, hand, treasure) in [([CUB, 0, CUB], vec![0], 0), ([CUB, RITE, CUB], vec![], 1)] {
        let mut g = table(&d, 0);
        library(&mut g, 0, &top);
        put(&mut g, 0, n("Temporal"));
        assert_eq!(g.players[0].hand, hand);
        assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), treasure);
    }

    // Deanna Troi: others, with a counter more.
    let mut g = table(&d, 0);
    let troi = put(&mut g, 0, n("Deanna"));
    let cub = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    assert_eq!((pt(&g, troi), pt(&g, cub), pt(&g, theirs)), ((2, 2), (3, 3), (2, 2)));
    let t = token(&mut g, 0, 1);
    let i = g.idx(t).unwrap();
    g.after_enter(i);
    assert_eq!(pt(&g, t), (2, 2), "tokens too");

    // V'Ger: a card, or their creatures smaller until your next turn.
    let mut g = table(&d, 0);
    let theirs = put(&mut g, 1, CUB);
    put(&mut g, 0, n("V'Ger"));
    assert!((drawn(&g, 0) == 1) != (pt(&g, theirs) == (1, 2)), "one of the two");

    // Tea: a card; then 2 damage or 3 life.
    let mut g = table(&d, 1);
    let tea = put(&mut g, 0, n("Tea"));
    assert_eq!(drawn(&g, 0), 1);
    act(&mut g, tea, "choose one");
    assert!(g.idx(tea).is_none());
    assert!((life(&g, 1) == -2) != (life(&g, 0) == 3), "{:?}", g.log);
}

#[test]
fn spells_that_draw_and_find() {
    let names = [
        "Branching Timeline",
        "Deep Space Scan",
        "Live Long and Prosper",
        "First Contact",
        "Rules of Acquisition",
        "Dathon and Picard at El-Adrel",
        "Genesis Device",
        "Infinite Diversity",
        "Vulcan",
    ];
    let d = deck(&names);
    // Branching Timeline: the top five (five land names), permanents onto the battlefield tapped.
    let mut g = table(&d, 2);
    library(&mut g, 0, &[CUB, RITE, CUB, 0, RITE, CUB]);
    let lands_before = count(&g, 0, 0);
    cast(&mut g, 7, plain());
    let cubs = ids(&g, 0, CUB);
    assert_eq!((cubs.len(), count(&g, 0, 0) - lands_before, g.players[0].library.len()), (2, 1, 3));
    assert!(cubs.iter().all(|&c| perm(&g, c).tapped));
    assert!(g.players[0].library.last() == Some(&CUB), "the sixth card is on top now");

    // Deep Space Scan: five cards, and no maximum hand size until your next turn.
    let mut g = table(&d, 2);
    g.players[0].hand = vec![CUB; 5];
    cast(&mut g, 8, plain());
    assert_eq!((drawn(&g, 0), g.players[0].hand.len()), (5, 10));
    g.cleanup(0);
    assert_eq!(g.players[0].hand.len(), 10);

    // Live Long and Prosper: life doubled, as many cards as in hand.
    let mut g = table(&d, 2);
    g.players[0].hand = vec![CUB; 3];
    cast(&mut g, 9, plain());
    assert_eq!((g.players[0].life, drawn(&g, 0), g.players[0].hand.len()), (60, 3, 6));

    // First Contact: a permanent card among four; 2 life only for the first spell of the game.
    let mut g = table(&d, 4);
    library(&mut g, 0, &[RITE, RITE, CUB, RITE, RITE]);
    cast(&mut g, 10, plain());
    assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard.len(), life(&g, 0)), (vec![CUB], 4, 2), "{:?}", g.log);
    library(&mut g, 0, &[RITE, RITE, CUB, RITE, RITE]);
    cast(&mut g, 10, plain());
    assert_eq!(life(&g, 0), 2, "the second spell");

    // Rules of Acquisition: theirs for three cards.
    let mut g = table(&d, 2);
    let big = token(&mut g, 1, 9);
    cast(&mut g, 11, plain());
    assert_eq!((perm(&g, big).ctrl, drawn(&g, 1), drawn(&g, 0)), (0, 3, 0), "{:?}", g.log);

    // Dathon and Picard: each opponent's nontoken artifact or enchantment, or +3/+3.
    let mut g = table(&d, 2);
    let device = put(&mut g, 1, 13);
    cast(&mut g, 12, plain());
    assert!(g.idx(device).is_none(), "{:?}", g.log);

    // Genesis Device: a land onto the battlefield; later, any number of lands for as many.
    let mut g = table(&d, 2);
    library(&mut g, 0, &[RITE, 15, 15, 15]);
    let device = put(&mut g, 0, 13);
    assert_eq!(count(&g, 0, 15), 1);
    let before = g.perms.iter().filter(|x| x.is(T_LAND)).count();
    let k = ability_of(&g, device, |a| a.text.contains("sacrifice any number of lands"));
    assert!(g.activate(0, device, k));
    g.run_pending();
    g.sba();
    let after = g.perms.iter().filter(|x| x.is(T_LAND)).count();
    assert_eq!((after, g.idx(device)), (before, None), "{:?}", g.log);
}

#[test]
fn creatures_that_work_each_turn() {
    let names = [
        "Will Riker, First in the Field",
        "Targ Wrangler",
        "Erica Ortegas, Plucky Pilot",
        "Jadzia Dax, Living Legacy",
        "Gul Dukat, Colonial Prefect",
        "Sarek, Federation Ambassador",
        "Dathon, His Heart Open",
        "Jake Sisko, War Correspondent",
        "Captain Benjamin Sisko",
        "The Naked Time",
    ];
    let bears = |n: &str, t: &str| card(n, "{1}", &format!("Creature — {t}"), "", Some(("1", "1")));
    let d = deck_and(&names, vec![bears("A", "Elf Druid Scout"), bears("B", "Goblin Wizard Pirate"), bears("C", "Borg Zombie")]);
    // Riker: two lands from the library at combat, gone at the end of the turn.
    let mut g = table(&d, 0);
    library(&mut g, 0, &[CUB, 0, RITE, 3, CUB]);
    put(&mut g, 0, 7);
    phase(&mut g, 0, Phase::Combat);
    assert_eq!((count(&g, 0, 0), count(&g, 0, 3), g.players[0].library.len()), (1, 1, 3));
    phase(&mut g, 1, Phase::End);
    assert_eq!(count(&g, 0, 0), 1, "not at an opponent's end step");
    phase(&mut g, 0, Phase::End);
    assert_eq!((count(&g, 0, 0), count(&g, 0, 3), g.players[0].graveyard.len()), (0, 0, 2), "{:?}", g.log);

    // Targ Wrangler: only if it attacked, a nonland permanent.
    let mut g = table(&d, 1);
    let targ = put(&mut g, 0, 8);
    let t = token(&mut g, 0, 1);
    phase(&mut g, 0, Phase::End);
    assert!(g.idx(t).is_some() && g.idx(targ).is_some());
    let i = g.idx(targ).unwrap();
    g.perms[i].attacked_turn = true;
    phase(&mut g, 0, Phase::End);
    assert!(g.idx(t).is_none() && g.idx(targ).is_some(), "{:?}", g.log);
    assert_eq!(g.perms.iter().filter(|x| x.is(T_LAND)).count(), 5);

    // Ortegas: a land from hand as she becomes tapped, one back at the end step.
    let mut g = table(&d, 0);
    let erica = put(&mut g, 0, 9);
    g.players[0].hand = vec![0];
    let i = g.idx(erica).unwrap();
    g.perms[i].tapped = true;
    g.became_tapped(erica);
    g.run_pending();
    assert_eq!((count(&g, 0, 0), g.players[0].hand.len()), (1, 0));
    phase(&mut g, 0, Phase::End);
    assert_eq!((count(&g, 0, 0), g.players[0].hand.clone()), (0, vec![0]), "{:?}", g.log);

    // Jadzia: a counter, then {G} for each.
    let mut g = table(&d, 0);
    let jadzia = put(&mut g, 0, 10);
    phase(&mut g, 0, Phase::Main);
    assert_eq!((pt(&g, jadzia), g.players[0].pool), ((1, 2), 1), "{:?}", g.log);
    g.players[0].pool = 0;
    phase(&mut g, 0, Phase::Main);
    assert_eq!((pt(&g, jadzia), g.players[0].pool), ((2, 3), 2));

    // Dukat: what they lost this turn once more, and it is yours. At each end step.
    let mut g = table(&d, 0);
    put(&mut g, 0, 11);
    g.lose_life(1, 4);
    phase(&mut g, 1, Phase::End);
    assert_eq!((life(&g, 1), life(&g, 0)), (-8, 4), "{:?}", g.log);

    // Sarek: his own two types and six more are eight: one card. Borg don't count.
    let mut g = table(&d, 0);
    put(&mut g, 0, 12);
    phase(&mut g, 0, Phase::Combat);
    assert_eq!(drawn(&g, 0), 0, "two types");
    let elf = put(&mut g, 0, 17);
    put(&mut g, 0, 19);
    phase(&mut g, 0, Phase::Combat);
    assert_eq!((drawn(&g, 0), pt(&g, elf)), (1, (1, 1)), "five types, and the Borg's");
    put(&mut g, 0, 18);
    phase(&mut g, 0, Phase::Combat);
    assert_eq!(drawn(&g, 0), 2, "eight");

    // Dathon: a card for an enchantment, and 2 damage for a Saga.
    let mut g = table(&d, 1);
    let dathon = put(&mut g, 0, 13);
    library(&mut g, 0, &[CUB; 10]);
    cast(&mut g, 16, plain());
    assert_eq!((g.players[0].library.len(), life(&g, 1)), (9, -2), "{:?}", g.log);
    // ... and another counter of a kind it has (the Saga's second chapter is due).
    let mut g = table(&d, 1);
    let dathon2 = put(&mut g, 0, 13);
    let saga = put(&mut g, 0, 16);
    let lore = perm(&g, saga).other_counters;
    act(&mut g, dathon2, "put another counter");
    assert_eq!(perm(&g, saga).other_counters, lore + 1);
    let _ = dathon;

    // Jake Sisko: 1 life each time; a Clue the second time only.
    let mut g = table(&d, 0);
    put(&mut g, 0, 14);
    for (k, clues) in [(1, 0), (2, 1), (3, 1)] {
        put(&mut g, 0, 0);
        assert_eq!((life(&g, 0), g.perms.iter().filter(|x| x.tok == Tok::Clue).count()), (k, clues));
    }

    // Captain Sisko: five cards exiled, the spells his Officers' number allows are free.
    let mut g = table(&d, 2);
    let sisko = put(&mut g, 0, 15);
    library(&mut g, 0, &[RITE, 11, CUB, CUB, 0, 11]);
    act(&mut g, sisko, "exile the top five cards");
    assert_eq!((count(&g, 0, CUB), g.players[0].library.len()), (0, 1), "one Officer: mana value 1 or less");
    let mut g = table(&d, 2);
    let sisko = put(&mut g, 0, 15);
    put(&mut g, 0, 7);
    library(&mut g, 0, &[RITE, 11, CUB, CUB, 0, 11]);
    act(&mut g, sisko, "exile the top five cards");
    assert_eq!((count(&g, 0, CUB), count(&g, 0, 11)), (2, 0), "two Officers: {:?}", g.log);
}

#[test]
fn rules_that_stay_on() {
    let names = [
        "Mr. Spock, Science Officer",
        "Kira Nerys, Firebrand",
        "Zefram Cochrane, Warp Pioneer",
        "Lt. Cmdr. Geordi La Forge",
        "Dr. Beverly Crusher",
        "Dr. Joseph M'Benga",
        "Dr. McCoy, Surly Surgeon",
        "Georgiou, Terran Emperor",
        "Brad Boimler, Eager Ensign",
        "Lwaxana Troi, Charming Guest",
        "Dominion Supervisor",
        "Suurok-Class Science Vessel",
        "Warp Core",
        "Jake Sisko, War Correspondent",
    ];
    let d = deck(&names);
    let n = |name| at(&names, name);
    // Spock: two for each, the draw step's too.
    let mut g = table(&d, 0);
    put(&mut g, 0, n("Mr. Spock"));
    g.draw(0, 1);
    assert_eq!(drawn(&g, 0), 2);
    g.draw(1, 1);
    assert_eq!(drawn(&g, 1), 1);
    g.ext.draw_step_first = true;
    g.draw(0, 2);
    assert_eq!(drawn(&g, 0), 6);

    // Kira: what enters while you attack attacks too, and gets +1/+1.
    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, n("Kira"));
    let calm = put(&mut g, 0, CUB);
    assert_eq!((perm(&g, calm).attacking, pt(&g, calm)), (false, (3, 3)));
    g.in_combat = true;
    let i = g.idx(cub).unwrap();
    g.perms[i].attacking = true;
    let fresh = put(&mut g, 0, CUB);
    let x = perm(&g, fresh);
    assert_eq!((x.attacking, x.tapped, pt(&g, fresh)), (true, true, (3, 3)));
    let theirs = put(&mut g, 1, CUB);
    assert!(!perm(&g, theirs).attacking);

    // Zefram: two more charge counters; one artifact a turn from the top, on your turn.
    let mut g = table(&d, 3);
    put(&mut g, 0, n("Zefram"));
    let ship = put(&mut g, 0, n("Suurok"));
    assert_eq!(perm(&g, ship).other_counters, 2);
    let core = n("Warp Core");
    library(&mut g, 0, &[0, core, core]);
    assert!(g.cast(0, Src::Top, plain()));
    g.run_pending();
    assert_eq!(count(&g, 0, core), 1);
    assert!(!g.cast(0, Src::Top, plain()), "once a turn");
    g.cleanup(0);
    g.active = 1;
    assert!(g.spell_card(0, Src::Top, plain()).is_none(), "only on your turn");
    g.active = 0;
    library(&mut g, 0, &[0, CUB]);
    assert!(!g.cast(0, Src::Top, plain()), "not an artifact");

    // Geordi: charge counters on artifacts, twice as many; not other kinds.
    let mut g = table(&d, 1);
    put(&mut g, 0, n("Lt. Cmdr."));
    let ship = put(&mut g, 0, n("Suurok"));
    let core = put(&mut g, 0, core);
    act(&mut g, core, "charge counters on target spacecraft");
    assert_eq!(perm(&g, ship).other_counters, 4);
    let i = g.idx(ship).unwrap();
    assert_eq!((g.others_put(i, "quest", 1), g.others_put(i, "charge", 3)), (1, 6));

    // Crusher: her own counter twice; Jake's land life isn't caused by gaining life.
    let mut g = table(&d, 0);
    let crusher = put(&mut g, 0, n("Dr. Bev"));
    put(&mut g, 0, n("Jake"));
    put(&mut g, 0, 0);
    assert_eq!((life(&g, 0), pt(&g, crusher)), (1, (4, 4)), "{:?}", g.log);

    // M'Benga: twice the counters, and hexproof for the others that have some.
    let mut g = table(&d, 0);
    let doc = put(&mut g, 0, n("Dr. Jos"));
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
    let i = g.idx(a).unwrap();
    g.add_counters(i, 1);
    let i = g.idx(doc).unwrap();
    g.add_counters(i, 1);
    g.recalc();
    assert_eq!((pt(&g, a), pt(&g, doc)), ((4, 4), (5, 5)));
    let hex = |g: &Game, id| perm(g, id).has(HEXPROOF);
    assert_eq!((hex(&g, a), hex(&g, b), hex(&g, doc)), (true, false, false));

    // Dominion Supervisor: trample for those with any counter.
    let mut g = table(&d, 0);
    let sup = put(&mut g, 0, n("Dominion"));
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
    g.perms.iter_mut().for_each(|x| x.counters = 0);
    let i = g.idx(a).unwrap();
    g.perms[i].stun = 1;
    g.recalc();
    assert_eq!([a, b, sup].map(|x| perm(&g, x).has(TRAMPLE)), [true, false, false]);

    // Surly Surgeon: a counter as he enters; destroyed, they lose counters and damage instead.
    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    let doc = put(&mut g, 0, n("Dr. McCoy"));
    assert_eq!(pt(&g, cub), (3, 3));
    let i = g.idx(cub).unwrap();
    g.perms[i].damage = 3;
    g.sba();
    assert_eq!((pt(&g, cub), perm(&g, cub).damage), ((2, 2), 0), "{:?}", g.log);
    let i = g.idx(cub).unwrap();
    assert!(g.destroy(i), "no counter any more");
    let i = g.idx(doc).unwrap();
    g.perms[i].counters = 1;
    assert!(g.destroy(i), "not himself");

    // Georgiou: 0 life isn't the end; ten Officers.
    let mut g = table(&d, 0);
    let emp = put(&mut g, 0, n("Georgiou"));
    g.players[0].life = 4;
    phase(&mut g, 0, Phase::End);
    assert_eq!((g.players[0].life, tokens(&g, 0).len(), drawn(&g, 0)), (1, 0, 1));
    phase(&mut g, 0, Phase::End);
    assert_eq!((g.players[0].life, tokens(&g, 0).len()), (-2, 10), "{:?}", g.log);
    assert!(g.players[0].alive);
    kill(&mut g, emp);
    assert!(!g.players[0].alive);

    // Brad: one more of each counter this turn, for each time he became tapped.
    let mut g = table(&d, 0);
    let brad = put(&mut g, 0, n("Brad"));
    let ship = put(&mut g, 0, n("Suurok"));
    let tap = |g: &mut Game| {
        g.became_tapped(brad);
        g.run_pending();
    };
    tap(&mut g);
    let i = g.idx(brad).unwrap();
    g.add_counters(i, 1);
    g.recalc();
    assert_eq!(pt(&g, brad), (4, 4));
    let i = g.idx(ship).unwrap();
    assert_eq!(g.others_put(i, "charge", 2), 3);
    g.cleanup(0);
    assert_eq!(g.others_put(i, "charge", 2), 2);

    // Lwaxana: the chosen creature's triggers go off twice while she stays tapped.
    let mut g = table(&d, 1);
    let troi = put(&mut g, 0, n("Lwaxana"));
    let jake = put(&mut g, 0, n("Jake"));
    act(&mut g, troi, "choose another target creature");
    assert_eq!(g.ext.later.twice, [(troi, jake)]);
    put(&mut g, 0, 0);
    assert_eq!(life(&g, 0), 2);
    let i = g.idx(troi).unwrap();
    g.perms[i].tapped = false;
    put(&mut g, 0, 0);
    assert_eq!(life(&g, 0), 3);
}

#[test]
fn attacking_with_total_power_eight() {
    let names = [
        "Tactical Officer",
        "Hologram Janeway",
        "Worf, Honor-Bound Warrior",
        "Kirk, Commanding Officer",
        "La'An Noonien-Singh, Security",
        "Una Chin-Riley, Number One",
        "Cantankerous Captain",
    ];
    let d = deck(&names);
    let start = |k: u16, power: i32| {
        let mut g = table(&d, 0);
        let id = put(&mut g, 0, 7 + k);
        let base = pt(&g, id).0;
        let big = token(&mut g, 0, power - base);
        let foe = put(&mut g, 1, CUB);
        g.active = 0;
        library(&mut g, 0, &[CUB, RITE]);
        g.players[1].hand.clear();
        for x in g.perms.iter_mut().filter(|x| x.id == id) {
            x.tapped = k == 0;
        }
        g.in_combat = true;
        for x in g.perms.iter_mut().filter(|x| x.id == big) {
            x.attacking = true;
        }
        g.recalc();
        g.emit(super::compile::Ev::OthersAttack, 0, Some(big));
        g.run_pending();
        g.recalc();
        (g, id, big, foe)
    };
    // (The attack itself doesn't count again: the total is of the creatures you control.)
    let (g, id, ..) = start(0, 7);
    assert_eq!((pt(&g, id), perm(&g, id).tapped), ((2, 1), true));
    let (g, id, ..) = start(0, 8);
    assert_eq!((pt(&g, id), perm(&g, id).tapped), ((3, 2), false), "{:?}", g.log);
    let (g, ..) = start(1, 8);
    assert_eq!(g.perms.iter().map(|x| x.counters as i32).sum::<i32>(), 1);
    let (g, id, ..) = start(2, 8);
    assert_eq!(pt(&g, id), (2, 1));
    let (g, ..) = start(3, 8);
    assert_eq!((g.players[0].exile.clone(), g.players[0].playable.len()), (vec![RITE], 1), "{:?}", g.log);
    let (g, _, _, foe) = start(4, 8);
    assert!(perm(&g, foe).has(CANT_BLOCK), "{:?}", g.log);
    let (g, _, big, _) = start(5, 8);
    assert_eq!((pt(&g, big).0, perm(&g, big).has(FIRST_STRIKE)), (8 - 4 + 2, true));
    // Cantankerous Captain: +1/+0 first, then the total is counted.
    for (power, menace) in [(6, false), (7, true)] {
        let mut g = table(&d, 0);
        let cap = put(&mut g, 0, 13);
        let big = token(&mut g, 0, power - 2);
        phase(&mut g, 0, Phase::Combat);
        let who = if pt(&g, big).0 == power - 1 { big } else { cap };
        assert_eq!(perm(&g, who).has(MENACE), menace, "{:?}", g.log);
    }
}
