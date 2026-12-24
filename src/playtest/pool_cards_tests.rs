//! Cards of the wider pool against their printed text (`league_cards_tests` has the ones in
//! league and peer decks): those whose text has a count, a condition or a choice that the
//! coverage report can't show to be read right.

use super::compile::Phase;
use super::league_cards_tests::*;
use super::tests::*;
use super::*;

fn has(g: &Game, id: u32, kw: u32) -> bool {
    perm(g, id).has(kw)
}
fn hand(g: &mut Game, p: usize, cards: &[u16]) {
    g.players[p].hand = cards.to_vec();
}
fn attacking(g: &mut Game, ids: &[u32]) {
    g.in_combat = true;
    g.perms.iter_mut().filter(|x| ids.contains(&x.id)).for_each(|x| x.attacking = true);
    g.recalc();
}
fn plain() -> CastOpts {
    CastOpts::default()
}

#[test]
fn little_bear_counters_the_bear_it_untaps() {
    let d = deck(&["Little Bear", "Pelakka Wurm"]);
    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    g.perms[0].tapped = true;
    let bear = put(&mut g, 0, 7);
    assert_eq!((pt(&g, cub), pt(&g, bear), perm(&g, cub).tapped), ((3, 3), (3, 2), false));
    let mut g = table(&d, 0);
    let wurm = put(&mut g, 0, 8);
    g.perms[0].tapped = true;
    let bear = put(&mut g, 0, 7);
    assert_eq!((pt(&g, wurm), pt(&g, bear), perm(&g, wurm).tapped), ((7, 7), (3, 2), false), "not a Bear");
}

#[test]
fn mass_returns_from_the_graveyard() {
    let d = deck(&["Raise the Past", "Return to the Light Realms", "Pelakka Wurm", "Hedron Archive"]);
    let mut g = table(&d, 2);
    g.players[0].graveyard = vec![CUB, 9, CUB, RITE, 10];
    cast(&mut g, 7, plain());
    assert_eq!((count(&g, 0, CUB), count(&g, 0, 9), count(&g, 0, 10)), (2, 0, 0));
    let mut g = table(&d, 2);
    g.players[0].graveyard = vec![CUB, 9, 0, RITE, 10];
    cast(&mut g, 8, plain());
    assert_eq!((count(&g, 0, CUB), count(&g, 0, 9), count(&g, 0, 10), count(&g, 0, 0)), (1, 1, 1, 2));
}

#[test]
fn removal_with_conditions() {
    let d = deck(&["Make Your Move", "Mortify", "Hedron Archive", "Pelakka Wurm", "Cruel Alliance", "Impact Tremors", "Seismic Rupture", "Serra Angel"]);
    // Make Your Move: artifact, enchantment or power 4 or greater.
    for (theirs, dies) in [(CUB, false), (9, true), (10, true), (12, true)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, theirs);
        hand(&mut g, 0, &[7]);
        let cast = g.cast(0, Src::Hand(0), plain());
        g.run_pending();
        assert_eq!((cast, count(&g, 1, theirs) == 0), (dies, dies), "{theirs}");
    }
    for (theirs, dies) in [(CUB, true), (9, false), (12, true)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, theirs);
        hand(&mut g, 0, &[8]);
        g.cast(0, Src::Hand(0), plain());
        g.run_pending();
        assert_eq!(count(&g, 1, theirs) == 0, dies, "Mortify {theirs}");
    }
    for (theirs, team, dies) in [(CUB, false, true), (10, false, false), (10, true, true)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, theirs);
        put(&mut g, 0, CUB);
        hand(&mut g, 0, &[11]);
        g.cast(0, Src::Hand(0), CastOpts { teamwork: team, ..plain() });
        g.run_pending();
        assert_eq!(count(&g, 1, theirs) == 0, dies, "Cruel Alliance {theirs}");
        assert_eq!(life(&g, 0), if team { 3 } else { 0 });
    }
    let mut g = table(&d, 1);
    put(&mut g, 1, CUB);
    let angel = put(&mut g, 1, 14);
    let wurm = put(&mut g, 0, 10);
    cast(&mut g, 13, plain());
    assert_eq!((count(&g, 1, CUB), perm(&g, angel).damage, perm(&g, wurm).damage), (0, 0, 2));
}

#[test]
fn counts_of_x() {
    let d = deck(&["Ashroot Animist", "Captain America, Wings of Freedom", "Brave Brawler", "Craterclaw Colossus", "Hedron Archive", "Eagle of the Great Shelf", "Jazal Goldmane", "Arni, Renowned Champion", "War Machine, Legacy of Iron"]);
    let mut g = table(&d, 0);
    let a = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    trigger(&mut g, a, "attacks");
    assert_eq!((pt(&g, cub), pt(&g, a), has(&g, cub, TRAMPLE)), ((6, 6), (4, 4), true));

    let mut g = table(&d, 0);
    let cap = put(&mut g, 0, 8);
    let hero = put(&mut g, 0, 9);
    let cub = put(&mut g, 0, CUB);
    let i = g.idx(cap).unwrap();
    g.perms[i].counters = 2;
    g.recalc();
    trigger(&mut g, cap, "attacks");
    assert_eq!((pt(&g, hero), pt(&g, cub), pt(&g, cap)), ((5, 4), (2, 2), (5, 3)), "toughness 3");

    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, 11);
    let c = put(&mut g, 0, 10);
    assert_eq!((pt(&g, cub), pt(&g, c), has(&g, cub, TRAMPLE)), ((4, 2), (7, 5), true), "itself an artifact");

    let mut g = table(&d, 0);
    let e = put(&mut g, 0, 12);
    put(&mut g, 0, CUB);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    trigger(&mut g, e, "attacks");
    assert_eq!(pt(&g, e), (4, 7));

    let mut g = table(&d, 2);
    let j = put(&mut g, 0, 13);
    let cub = put(&mut g, 0, CUB);
    let home = put(&mut g, 0, CUB);
    attacking(&mut g, &[j, cub]);
    act(&mut g, j, "attacking creatures");
    assert_eq!((pt(&g, j), pt(&g, cub), pt(&g, home)), ((6, 6), (4, 4), (2, 2)));

    let mut g = table(&d, 0);
    let arni = put(&mut g, 0, 14);
    put(&mut g, 1, CUB);
    put(&mut g, 0, 7);
    assert_eq!(pt(&g, arni), (5, 5));

    let mut g = table(&d, 0);
    let wm = put(&mut g, 0, 15);
    let cub = put(&mut g, 0, CUB);
    let i = g.idx(wm).unwrap();
    g.perms[i].counters = 2;
    g.recalc();
    g.phase_triggers(0, Phase::Combat);
    assert_eq!((pt(&g, cub), pt(&g, wm)), ((5, 2), (3, 5)));
}

#[test]
fn thresholds_and_graveyard_counts() {
    let d = deck(&["Cephalid Inkmage", "Dark Matter Manipulator", "Ghitu Lavarunner", "Winter, Tormented Loner", "Way of the Paradox", "Billowing Shriekmass"]);
    let mut g = table(&d, 0);
    let ink = put(&mut g, 0, 7);
    let run = put(&mut g, 0, 9);
    let man = put(&mut g, 0, 8);
    let shriek = put(&mut g, 0, 12);
    for (n, block, bonus, big) in [(6, false, 0, (2, 3)), (7, true, 2, (4, 4)), (14, true, 4, (4, 4))] {
        g.players[0].graveyard = vec![0; n];
        g.recalc();
        assert_eq!((has(&g, ink, UNBLOCKABLE), pt(&g, man), pt(&g, shriek)), (block, (1 + bonus, 2), big), "{n}");
        assert_eq!((pt(&g, run), has(&g, run, HASTE)), ((1, 2), false));
    }
    g.players[0].graveyard = vec![RITE, RITE];
    g.recalc();
    assert_eq!((pt(&g, run), has(&g, run, HASTE)), ((2, 2), true));

    let mut g = table(&d, 0);
    g.players[0].graveyard = vec![CUB, RITE, 0, CUB];
    put(&mut g, 1, CUB);
    let w = put(&mut g, 0, 10);
    assert_eq!(pt(&g, w), (2, 3), "two creature cards");
    assert_eq!(count(&g, 1, CUB), 1, "nothing sacrificed, nothing happens");
}

#[test]
fn turn_dependent_keywords() {
    let d = deck(&["Inspiring Paladin", "Skilled Battlecarver", "Quick-Draw Katana", "Kargan Dragonrider", "Shivan Dragon", "Twinblade Paladin", "Whiplash Wordsmith"]);
    let mut g = table(&d, 1);
    let pal = put(&mut g, 0, 7);
    let carver = put(&mut g, 0, 8);
    let cub = put(&mut g, 0, CUB);
    let kat = put(&mut g, 0, 9);
    let i = g.idx(cub).unwrap();
    g.perms[i].counters = 1;
    g.recalc();
    let first = |g: &Game| [pal, carver, cub].map(|c| has(g, c, FIRST_STRIKE));
    assert_eq!(first(&g), [true, true, true]);
    assert!(g.equip(0, kat, cub));
    g.recalc();
    assert_eq!(pt(&g, cub), (5, 3));
    g.active = 1;
    g.recalc();
    assert_eq!((first(&g), pt(&g, cub)), ([false; 3], (3, 3)), "not on their turn");

    let mut g = table(&d, 0);
    let k = put(&mut g, 0, 10);
    put(&mut g, 1, 11);
    assert!(!has(&g, k, FLYING));
    put(&mut g, 0, 11);
    assert!(has(&g, k, FLYING));
    let t = put(&mut g, 0, 12);
    g.players[0].life = 24;
    g.recalc();
    assert!(!has(&g, t, DOUBLE_STRIKE));
    g.gain_life(0, 1);
    g.run_pending();
    g.recalc();
    assert_eq!((has(&g, t, DOUBLE_STRIKE), pt(&g, t)), (true, (4, 4)));
}

#[test]
fn draws_that_depend() {
    let d = deck(&["Cemetery Recruitment", "Hungry Ghoul", "Karn, Gilded Guardian", "Machinesmith Automaton", "Hedron Archive", "Mentor of the Meek", "Pelakka Wurm", "Fateful Discovery", "Marwyn, the Clearcutter"]);
    for (card, n) in [(CUB, 0), (8, 1)] {
        let mut g = table(&d, 1);
        g.players[0].graveyard = vec![card];
        cast(&mut g, 7, plain());
        assert_eq!((g.players[0].hand.contains(&card), drawn(&g, 0)), (true, n), "only for a Zombie");
    }
    let mut g = table(&d, 0);
    put(&mut g, 0, 11);
    put(&mut g, 0, 9);
    assert_eq!(drawn(&g, 0), 0, "a colourless artifact; Karn himself doesn't count");
    put(&mut g, 0, 10);
    let mut h = table(&d, 0);
    put(&mut h, 0, 10);
    put(&mut h, 0, 9);
    assert_eq!(drawn(&h, 0), 1, "a red one");

    let mut g = table(&d, 1);
    put(&mut g, 0, 12);
    put(&mut g, 0, 13);
    let wurm = drawn(&g, 0);
    let free = g.mana_available(0);
    put(&mut g, 0, CUB);
    assert_eq!((drawn(&g, 0), g.mana_available(0)), (wurm + 1, free - 1));
    assert_eq!(wurm, 0, "power 7");
    put(&mut g, 0, 14);
    put(&mut g, 0, 11);
    put(&mut g, 0, 0);
    assert_eq!(drawn(&g, 0), 2, "an artifact");
    let mut g = table(&d, 1);
    let m = put(&mut g, 0, 15);
    let k = ability_of(&g, m, |a| a.text.contains("draw a card"));
    assert!(g.activation_plan(0, g.idx(m).unwrap(), k).is_some(), "a land will do");
}

#[test]
fn deaths_and_returns() {
    let d = deck(&["Infernal Vessel", "Midnight Reaper", "Sphinx of False Conclusions", "Edgar, Ancient Bloodlord", "Death Baron", "Hungry Ghoul", "Skeleton Archer", "Tom, Bert, and William", "Pelakka Wurm"]);
    let mut g = table(&d, 0);
    let v = put(&mut g, 0, 7);
    kill(&mut g, v);
    let back = g.perms.iter().find(|x| x.card == Some((0, 7))).expect("returned");
    let id = back.id;
    assert_eq!((pt(&g, id), perm(&g, id).subtypes.iter().any(|s| s == "demon")), ((4, 3), true));
    kill(&mut g, id);
    assert_eq!(count(&g, 0, 7), 0, "it was a Demon");

    let mut g = table(&d, 0);
    put(&mut g, 0, 8);
    let cub = put(&mut g, 0, CUB);
    let t = token(&mut g, 0, 1);
    kill(&mut g, cub);
    assert_eq!((drawn(&g, 0), life(&g, 0)), (1, -1));
    kill(&mut g, t);
    assert_eq!(drawn(&g, 0), 1, "a token");

    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 9);
    kill(&mut g, s);
    assert_eq!(tokens(&g, 0), [(4, 2)]);
    let t = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    kill(&mut g, t);
    assert_eq!(tokens(&g, 0), []);

    let mut g = table(&d, 0);
    let baron = put(&mut g, 0, 11);
    let z = put(&mut g, 0, 12);
    let s = put(&mut g, 0, 13);
    let cub = put(&mut g, 0, CUB);
    assert_eq!([baron, z, s, cub].map(|i| pt(&g, i)), [(2, 2), (3, 3), (4, 4), (2, 2)]);
    assert_eq!([baron, z, s, cub].map(|i| has(&g, i, DEATHTOUCH)), [false, true, true, false]);

    let mut g = table(&d, 0);
    let tbw = put(&mut g, 0, 14);
    kill(&mut g, tbw);
    let x = g.perms.iter().find(|x| x.card == Some((0, 14))).expect("returned");
    assert!(x.is(T_ARTIFACT) && !x.is_creature(), "an artifact, no longer a creature");
    let id = x.id;
    kill(&mut g, id);
    assert_eq!(count(&g, 0, 14), 0);
    let mut g = table(&d, 1);
    let tbw = put(&mut g, 0, 14);
    token(&mut g, 0, 3);
    let had = drawn(&g, 0);
    act(&mut g, tbw, "sacrificed creature's power");
    assert_eq!((drawn(&g, 0) - had, g.players[0].hand.len()), (3, 2));
}

#[test]
fn tribes_and_mana() {
    let d = deck(&["Elvish Archdruid", "Druid of the Cowl", "Tempest Djinn", "Loot, the Nexus", "Woodland Weavemaster", "Krenko, Mob Boss", "Volley Veteran", "The Notary Hobbits", "Pelakka Wurm", "Three Tree Mascot"]);
    let amount = |g: &Game, id: u32| g.sources(0).iter().find(|s| g.perms[s.0].id == id).map(|s| s.2);
    let mut g = table(&d, 0);
    let arch = put(&mut g, 0, 7);
    let elf = put(&mut g, 0, 8);
    put(&mut g, 0, CUB);
    put(&mut g, 1, 8);
    assert_eq!((amount(&g, arch), pt(&g, elf), pt(&g, arch)), (Some(2), (2, 4), (2, 2)));

    let mut g = table(&d, 2);
    let j = put(&mut g, 0, 9);
    put(&mut g, 1, 2);
    assert_eq!(pt(&g, j), (2, 4), "two Islands of ours");

    let mut g = table(&d, 0);
    let loot = put(&mut g, 0, 10);
    put(&mut g, 0, CUB);
    assert_eq!(amount(&g, loot), Some(1), "both power 2");
    put(&mut g, 0, 15);
    assert_eq!(amount(&g, loot), Some(2));

    let mut g = table(&d, 0);
    let weave = put(&mut g, 0, 11);
    put(&mut g, 0, 8);
    put(&mut g, 0, CUB);
    assert_eq!(pt(&g, weave), (2, 3));

    let mut g = table(&d, 0);
    let k = put(&mut g, 0, 12);
    act(&mut g, k, "goblin");
    assert_eq!(tokens(&g, 0).len(), 1);
    untap(&mut g);
    act(&mut g, k, "goblin");
    assert_eq!(tokens(&g, 0).len(), 3);
    let wurm = put(&mut g, 1, 15);
    put(&mut g, 0, 13);
    assert_eq!(perm(&g, wurm).damage, 5, "Krenko, three tokens and the Veteran");

    let mut g = table(&d, 0);
    let n = put(&mut g, 0, 14);
    assert_eq!(tokens(&g, 0), [(1, 1), (1, 1)]);
    assert_eq!(amount(&g, n), Some(3));
}

#[test]
fn everyone_and_opponents() {
    let d = deck(&["Slagstorm", "Pelakka Wurm", "Mindsparker", "Monologue Tax", "Taurean Mauler", "Fulminous Forte", "Koth of the Homestead", "Kindred Judgment", "Viashino Pyromancer"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 8);
    let had = life(&g, 0);
    g.players[1].life = 3;
    cast(&mut g, 7, plain());
    assert!(g.players[1].life <= 0, "lethal: each player");
    assert_eq!(life(&g, 0), had - 3, "ours too");

    let mut g = table(&d, 1);
    put(&mut g, 1, 9);
    put(&mut g, 1, 10);
    let m = put(&mut g, 1, 11);
    cast(&mut g, RITE, plain());
    assert_eq!((life(&g, 0), pt(&g, m)), (0, (3, 3)), "a colourless spell");
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), 0);
    cast(&mut g, RITE, plain());
    assert_eq!((g.perms.iter().filter(|x| x.tok == Tok::Treasure && x.ctrl == 1).count(), pt(&g, m)), (1, (4, 4)));

    let mut g = table(&d, 2);
    let a = put(&mut g, 0, CUB);
    let wurm = put(&mut g, 1, 8);
    put(&mut g, 1, 8);
    put(&mut g, 1, 8);
    cast(&mut g, 14, plain());
    assert!(g.idx(a).is_some() && g.idx(wurm).is_none(), "the type chosen is ours: {:?}", g.log);

    let mut g = table(&d, 0);
    put(&mut g, 0, 15);
    assert_eq!((life(&g, 0), life(&g, 1)), (0, -2));
}

#[test]
fn counters_and_targets() {
    let d = deck(&["Predictive Preparations", "Hulkling, Burgeoning Bruiser", "Mabel, Valley Hero", "Invisible Woman, Sue Storm", "Brave Brawler", "Gallia, the Merrymaker", "Kid Loki", "Needletooth Pack", "Pelakka Wurm"]);
    for n in [1, 2, 3] {
        let mut g = table(&d, 1);
        for _ in 0..n {
            put(&mut g, 0, CUB);
        }
        cast(&mut g, 7, plain());
        let total: i32 = g.perms.iter().map(|x| x.counters as i32).sum();
        assert_eq!(total, n.min(2));
        assert!(g.perms.iter().all(|x| x.counters <= 1));
    }
    let mut g = table(&d, 0);
    let h = put(&mut g, 0, 8);
    put(&mut g, 0, CUB);
    assert_eq!(pt(&g, h), (2, 3), "2/2 isn't greater");
    put(&mut g, 0, 15);
    assert_eq!(pt(&g, h), (3, 4));

    let mut g = table(&d, 0);
    let old = put(&mut g, 0, CUB);
    g.perms[0].entered_turn = false;
    let m = put(&mut g, 0, 9);
    assert_eq!((pt(&g, old), pt(&g, m)), ((2, 2), (2, 3)), "one that entered this turn");

    let mut g = table(&d, 1);
    put(&mut g, 0, 10);
    let cub = put(&mut g, 0, CUB);
    let hero = put(&mut g, 0, 11);
    let i = g.idx(cub).unwrap();
    g.add_counters(i, 1);
    g.run_pending();
    assert_eq!(tokens(&g, 0), [], "a Cub is no Hero");
    let i = g.idx(hero).unwrap();
    g.add_counters(i, 1);
    g.run_pending();
    assert_eq!(tokens(&g, 0), [(0, 4)]);

    let mut g = table(&d, 1);
    let old = put(&mut g, 0, CUB);
    g.perms.iter_mut().for_each(|x| x.entered_turn = false);
    let gal = put(&mut g, 0, 12);
    let new = put(&mut g, 0, CUB);
    act(&mut g, gal, "entered this turn");
    assert_eq!((pt(&g, old), pt(&g, new) == (3, 3) || pt(&g, gal) == (3, 2)), ((2, 2), true));

    let mut g = table(&d, 0);
    put(&mut g, 0, 13);
    let a = put(&mut g, 0, CUB);
    let b = put(&mut g, 0, CUB);
    let i = g.idx(a).unwrap();
    g.add_counters(i, 1);
    g.run_pending();
    g.recalc();
    assert_eq!((has(&g, a, HEXPROOF), has(&g, b, HEXPROOF)), (true, false));

    let mut g = table(&d, 0);
    let p = put(&mut g, 0, 14);
    g.phase_triggers(0, Phase::End);
    assert_eq!(pt(&g, p), (4, 5), "nothing died");
    let c = put(&mut g, 1, CUB);
    kill(&mut g, c);
    g.phase_triggers(0, Phase::End);
    assert_eq!(pt(&g, p), (6, 7));
}

#[test]
fn additional_costs_and_reductions() {
    let d = deck(&["Silence the Echo", "Stir Up Trouble", "Truck Toss", "Cultivator's Caravan", "Pelakka Wurm", "Titania, Rugged Rumbler", "Blasphemous Act"]);
    // Silence the Echo: {1}{B} and a sacrifice, or {3} more.
    for (spell, pay) in [(7, 5), (8, 5)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, 11);
        cast(&mut g, spell, plain());
        assert_eq!((count(&g, 1, 11), 5 - g.mana_available(0)), (0, pay), "nothing to sacrifice");
    }
    for (car, cost) in [(false, 4), (true, 2)] {
        let mut g = table(&d, 1);
        if car {
            put(&mut g, 0, 10);
        }
        put(&mut g, 1, CUB);
        put(&mut g, 0, 4);
        let had = g.mana_available(0);
        cast(&mut g, 9, plain());
        assert_eq!(had - g.mana_available(0), cost);
    }
    let mut g = table(&d, 1);
    cast(&mut g, 12, plain());
    assert_eq!(g.mana_available(0), 0, "{{2}} with no card to discard");
    let mut g = table(&d, 1);
    for _ in 0..4 {
        put(&mut g, 1, CUB);
    }
    cast(&mut g, 13, plain());
    assert_eq!((count(&g, 1, CUB), g.mana_available(0)), (0, 0), "{{4}} less");
}

#[test]
fn eye_tome_and_mountains() {
    let d = deck(&["Eye of Jace", "Mazemind Tome", "The Misty Mountains Cold", "Mild-Mannered Librarian", "Germinate Recruits", "Goblin Negotiation", "Revenge of the Rats"]);
    for (n, gone) in [(5, false), (7, true)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        g.players[0].graveyard = vec![0; n];
        g.phase_triggers(0, Phase::Upkeep);
        assert_eq!((count(&g, 0, 7) == 0, life(&g, 0), life(&g, 1)), if gone { (true, 2, -2) } else { (false, 0, 0) });
    }
    let mut g = table(&d, 1);
    let t = put(&mut g, 0, 8);
    for n in 1..=4 {
        untap(&mut g);
        act(&mut g, t, "draw a card");
        assert_eq!((drawn(&g, 0), count(&g, 0, 8), life(&g, 0)), (n, usize::from(n < 4), if n < 4 { 0 } else { 4 }));
    }
    assert!(g.players[0].graveyard.is_empty() && g.players[0].exile == [8]);

    let mut g = table(&d, 0);
    for _ in 0..2 {
        g.make_item(0, "treasure");
    }
    let s = put(&mut g, 0, 9);
    assert_eq!(count(&g, 0, 9), 1, "three Treasures");
    let i = g.idx(s).unwrap();
    g.add_other_counters(i, 1);
    g.run_pending();
    g.sba();
    assert_eq!((count(&g, 0, 9), tokens(&g, 0).contains(&(6, 6))), (0, true));

    let mut g = table(&d, 2);
    let l = put(&mut g, 0, 10);
    act(&mut g, l, "becomes a werewolf");
    assert_eq!((pt(&g, l), drawn(&g, 0)), ((3, 3), 1));
    assert!(perm(&g, l).subtypes.iter().any(|s| s == "werewolf"));
    let k = ability_of(&g, l, |a| a.text.contains("werewolf"));
    assert!(!g.activate(0, l, k), "only once");

    let mut g = table(&d, 1);
    g.gain_life(0, 3);
    cast(&mut g, 11, plain());
    assert_eq!(tokens(&g, 0), [(2, 2); 3]);

    let mut g = table(&d, 0);
    for _ in 0..6 {
        put(&mut g, 0, 4);
    }
    put(&mut g, 1, CUB);
    cast(&mut g, 12, CastOpts { x: Some(4), ..plain() });
    assert_eq!((count(&g, 1, CUB), tokens(&g, 0)), (0, vec![(1, 1); 2]), "X is 4, two in excess: {:#?}", g.log);

    let mut g = table(&d, 2);
    g.players[0].graveyard = vec![CUB, RITE, CUB];
    cast(&mut g, 13, plain());
    assert_eq!(tokens(&g, 0), [(1, 1); 2]);
    assert!(g.perms.iter().filter(|x| x.is_token()).all(|x| x.tapped));
}

#[test]
fn searches_and_land_effects() {
    let d = deck(&["Burnished Hart", "Campus Guide", "Troop of Ponies", "Loyal Tutor", "Chandra, Flameshaper", "Mystical Teachings", "Counterspell", "Vile Entomber", "Pia, Aether Ascetic", "Impact Tremors", "Pelakka Wurm", "Silvan Reveler", "Avengers Disassembled"]);
    let landed = |g: &Game, p: usize| g.perms.iter().filter(|x| x.is(T_LAND) && x.ctrl as usize == p).count();
    let mut g = table(&d, 1);
    let h = put(&mut g, 0, 7);
    act(&mut g, h, "two basic land");
    assert_eq!((landed(&g, 0), count(&g, 0, 7), g.mana_available(0)), (7, 0, 2));

    let mut g = table(&d, 0);
    g.players[0].library = vec![CUB, 0, CUB].into();
    put(&mut g, 0, 8);
    assert_eq!((g.players[0].library.last(), g.players[0].library.len()), (Some(&0), 3));

    let mut g = table(&d, 1);
    let t = put(&mut g, 0, 9);
    act(&mut g, t, "two basic land");
    assert_eq!((landed(&g, 0), g.players[0].hand.len()), (6, 1));

    let mut g = table(&d, 1);
    g.players[0].library = vec![0, 11, 0, 0].into();
    cast(&mut g, 10, plain());
    assert_eq!((g.players[0].library.last(), g.players[0].hand.len()), (Some(&11), 0));

    let mut g = table(&d, 1);
    g.players[0].library = vec![CUB, 17, 13, RITE].into();
    cast(&mut g, 12, plain());
    assert_eq!(g.players[0].hand, [13], "the instant");

    let mut g = table(&d, 0);
    put(&mut g, 0, 14);
    assert_eq!(g.players[0].graveyard.len(), 1, "any card");

    let mut g = table(&d, 0);
    g.players[0].library = vec![CUB, 16, 0].into();
    put(&mut g, 0, 15);
    assert!(g.players[0].hand.is_empty(), "nothing to discard");
    hand(&mut g, 0, &[0]);
    put(&mut g, 0, 15);
    assert!(g.players[0].hand == [16] && g.players[0].graveyard.contains(&0) || g.players[0].hand == [0], "{:?}", g.players[0].hand);

    let mut g = table(&d, 2);
    put(&mut g, 1, 1);
    hand(&mut g, 0, &[]);
    cast(&mut g, 19, plain());
    assert!(landed(&g, 1) == 1, "destroyed and replaced, or untouched: {:?}", g.log);
}

#[test]
fn bodies_with_conditions() {
    let d = deck(&["Tetsuko Umezawa, Fugitive", "Pelakka Wurm", "Venom Connoisseur", "Tragic Banshee", "Okoye, Dora Milaje Leader", "Knight of Malice", "Serra Angel", "HYDRA Troopers", "Goblin Plate Mail", "Edgar, Moonlit Sovereign"]);
    let mut g = table(&d, 0);
    let t = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    assert_eq!((has(&g, t, UNBLOCKABLE), has(&g, cub, UNBLOCKABLE)), (true, false));

    let mut g = table(&d, 0);
    let v = put(&mut g, 0, 9);
    let a = put(&mut g, 0, CUB);
    assert_eq!((has(&g, v, DEATHTOUCH), has(&g, a, DEATHTOUCH)), (true, false));
    put(&mut g, 0, CUB);
    assert!(has(&g, a, DEATHTOUCH), "the second time");

    for (died, left) in [(false, true), (true, false)] {
        let mut g = table(&d, 0);
        let c = put(&mut g, 1, CUB);
        if died {
            kill(&mut g, c);
        }
        let w = put(&mut g, 1, 8);
        put(&mut g, 0, 10);
        assert_eq!(g.idx(w).is_some(), left);
        if left {
            assert_eq!(pt(&g, w), (6, 6));
        }
    }

    let mut g = table(&d, 0);
    let ok = put(&mut g, 0, 11);
    let t = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    assert_eq!(tokens(&g, 0), [(1, 1); 2]);
    assert!(!has(&g, t, FIRST_STRIKE));
    attacking(&mut g, &[ok, t]);
    assert_eq!((has(&g, t, FIRST_STRIKE), has(&g, ok, FIRST_STRIKE)), (true, false));

    let mut g = table(&d, 0);
    let k = put(&mut g, 0, 12);
    assert_eq!(pt(&g, k), (2, 2));
    put(&mut g, 1, 13);
    assert_eq!(pt(&g, k), (3, 2), "any player's white permanent");

    for (n, made, milled) in [(1, 0, 2), (2, 1, 0)] {
        let mut g = table(&d, 0);
        g.players[0].graveyard = vec![CUB; n];
        put(&mut g, 0, 14);
        assert_eq!((tokens(&g, 0).len(), drawn(&g, 0)), (made, milled));
    }

    let mut g = table(&d, 0);
    put(&mut g, 0, 15);
    let army = g.perms.iter().find(|x| x.is_token()).expect("an Army").id;
    assert_eq!((pt(&g, army), has(&g, army, MENACE)), ((2, 1), true), "attached to it");

    let mut g = table(&d, 1);
    let e = put(&mut g, 0, 16);
    g.phase_triggers(0, Phase::End);
    assert_eq!(pt(&g, e), (6, 6));
    let cub = put(&mut g, 0, CUB);
    act(&mut g, e, "each creature you control");
    assert_eq!((pt(&g, e), pt(&g, cub)), ((7, 7), (2, 2)));
}

#[test]
fn attackers_that_draw_or_pay() {
    let d = deck(&["Attuma, Atlantean Warlord", "The Chief Warg", "Luke Cage, Power Man", "Repurposed Enforcer", "Armasaur Guide", "Courageous Goblin", "Pelakka Wurm", "Pulse Tracker", "Kiora, the Rising Tide", "Rhovanion Rampager"]);
    let mut g = table(&d, 0);
    let att = put(&mut g, 0, 7);
    let kiora = put(&mut g, 0, 15);
    let had = drawn(&g, 0);
    assert_eq!((pt(&g, att), pt(&g, kiora)), ((3, 4), (4, 3)), "other Merfolk");
    g.players[1].life = 7;
    g.combat(0);
    assert_eq!((drawn(&g, 0) - had, life(&g, 1)), (1, -30), "one card for both: {:?}", g.log);

    for (big, n) in [(false, 0), (true, 1)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 8);
        if big {
            put(&mut g, 0, 13);
        }
        let (had, was) = (drawn(&g, 0), life(&g, 0));
        g.players[1].life = 1;
        g.combat(0);
        assert_eq!((drawn(&g, 0) - had, was - life(&g, 0)), (n, n as i32), "{:?}", g.log);
    }

    let mut g = table(&d, 0);
    let e = put(&mut g, 0, 10);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    trigger(&mut g, e, "empower jace");
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).unwrap();
    assert_eq!(jace.loyalty, 2, "our two creatures");

    let mut g = table(&d, 0);
    g.players[0].graveyard = vec![0; 6];
    let k = put(&mut g, 0, 15);
    assert_eq!(drawn(&g, 0), 2);
    g.players[0].graveyard.truncate(6);
    trigger(&mut g, k, "attacks");
    assert_eq!(tokens(&g, 0), []);
    g.players[0].graveyard = vec![0; 7];
    trigger(&mut g, k, "attacks");
    assert_eq!(tokens(&g, 0), [(8, 8)]);

    let mut g = table(&d, 0);
    let r = put(&mut g, 0, 16);
    token(&mut g, 0, 1);
    trigger(&mut g, r, "sacrifice another creature");
    assert_eq!((pt(&g, r), tokens(&g, 0).len()), ((4, 3), 0));
    kill(&mut g, r);
    assert_eq!(tokens(&g, 0), [(4, 4)], "amass its power");
}

#[test]
fn modes_and_choices() {
    let d = deck(&["Boros Charm", "Vigorbloom Charm", "Fatehold Charm", "Warg Tactics", "Thorin's Last Stand", "Serra Angel", "Konstrari Charm", "Theorix Charm", "Reverent Howl", "Rise of the Deathbringer", "Go Nuts!", "Widow's Bite", "White Widow, Free Agent", "Stingerquill Charm", "Bejeweled Warg", "Seeker's Folly"]);
    let mut g = table(&d, 1);
    g.players[1].life = 4;
    cast(&mut g, 7, plain());
    assert!(g.players[1].life <= 0, "4 damage");

    let mut g = table(&d, 1);
    put(&mut g, 1, 12);
    cast(&mut g, 10, plain());
    assert_eq!(count(&g, 1, 12), 0, "a creature with flying");
    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    cast(&mut g, 10, plain());
    assert_eq!((count(&g, 1, CUB), pt(&g, cub), has(&g, cub, TRAMPLE), has(&g, cub, HEXPROOF)), (1, (3, 3), true, true));

    let mut g = table(&d, 1);
    put(&mut g, 1, 12);
    cast(&mut g, 13, plain());
    assert_eq!(count(&g, 1, 12), 0, "6 damage to a flyer");

    // Both modes with teamwork.
    let mut g = table(&d, 1);
    let mine = put(&mut g, 0, 12);
    put(&mut g, 1, CUB);
    cast(&mut g, 17, CastOpts { teamwork: true, ..plain() });
    assert_eq!((count(&g, 1, CUB), pt(&g, mine), perm(&g, mine).damage), (0, (5, 5), 2));
    let mut g = table(&d, 1);
    put(&mut g, 0, 12);
    let a = put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    cast(&mut g, 18, CastOpts { teamwork: true, ..plain() });
    let dt = g.perms.iter().any(|x| x.is_creature() && x.has(DEATHTOUCH));
    assert_eq!((count(&g, 1, CUB), g.idx(a).is_some()), (0, true), "{dt} {:?}", g.log);

    let mut g = table(&d, 1);
    let a = put(&mut g, 0, CUB);
    let b = put(&mut g, 0, CUB);
    let w = put(&mut g, 0, 19);
    let up = [a, b, w].iter().filter(|&&x| perm(&g, x).counters == 1).count();
    assert_eq!(up, 2, "up to two");

    let mut g = table(&d, 1);
    g.players[1].hand = vec![0, 0, 0];
    cast(&mut g, 22, plain());
    assert_eq!(g.players[1].hand.len(), 1, "discards two");
}

#[test]
fn life_and_death_tallies() {
    let d = deck(&["Kalastria Highborn", "Bishop's Soldier", "Vengeful Bloodwitch", "Edgar, Ancient Bloodlord", "Stromkirk Bloodthief", "Lyra, Archangel of Dawn", "Serra Angel", "The Sackville-Bagginses", "Bloodline Recollector", "Crossbones, Malicious Mercenary", "HYDRA Assault Robot", "Darklight Phoenix"]);
    let mut g = table(&d, 1);
    put(&mut g, 0, 7);
    let v = put(&mut g, 0, 8);
    let cub = put(&mut g, 0, CUB);
    kill(&mut g, cub);
    assert_eq!(life(&g, 1), 0, "no Vampire");
    let free = g.mana_available(0);
    kill(&mut g, v);
    assert_eq!((life(&g, 0), life(&g, 1), free - g.mana_available(0)), (2, -2, 1));

    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 9);
    put(&mut g, 0, 10);
    let cub = put(&mut g, 0, CUB);
    kill(&mut g, cub);
    assert_eq!((life(&g, 0), life(&g, 1)), (2, -1), "Bloodwitch and Edgar");
    kill(&mut g, w);
    assert_eq!((life(&g, 0), life(&g, 1)), (4, -2), "itself too");

    let mut g = table(&d, 0);
    put(&mut g, 0, 11);
    let cub = put(&mut g, 0, CUB);
    let v = put(&mut g, 0, 8);
    g.phase_triggers(0, Phase::End);
    assert_eq!(g.perms.iter().map(|x| x.counters as i32).sum::<i32>(), 0, "nobody lost life");
    g.lose_life(1, 1);
    g.phase_triggers(0, Phase::End);
    assert_eq!(pt(&g, cub), (2, 2));
    assert_eq!(g.perms.iter().map(|x| x.counters as i32).sum::<i32>(), 1, "a Vampire: {:?}", pt(&g, v));

    let mut g = table(&d, 0);
    let lyra = put(&mut g, 0, 12);
    let a = put(&mut g, 0, 13);
    let cub = put(&mut g, 0, CUB);
    g.gain_life(0, 3);
    g.run_pending();
    g.recalc();
    assert_eq!((pt(&g, lyra), pt(&g, a), pt(&g, cub)), ((4, 4), (5, 5), (2, 2)));

    let mut g = table(&d, 0);
    let had = life(&g, 1);
    put(&mut g, 0, 17);
    let bones = put(&mut g, 0, 16);
    put(&mut g, 0, 17);
    put(&mut g, 0, 17);
    assert_eq!(pt(&g, bones), (4, 4), "once each turn");
    // The first Robot sees three Villains enter, the second one: 4; Crossbones: 2.
    assert_eq!(had - life(&g, 1), 6);

    for (n, back) in [(1, 0), (2, 1)] {
        let mut g = table(&d, 0);
        for _ in 0..n {
            let c = put(&mut g, 1, CUB);
            kill(&mut g, c);
        }
        g.players[0].graveyard = vec![18];
        g.phase_triggers(0, Phase::Combat);
        assert_eq!(count(&g, 0, 18), back, "{n} died");
    }
}

#[test]
fn spells_that_look_back() {
    let d = deck(&["Inspiration from Beyond", "Sun-Blessed Healer", "The Mountain-king's Return", "Pelakka Wurm", "Hedron Archive", "Gatekeeper of Malakir", "Nullpriest of Oblivion", "Red Guardian, Super-Soldier", "Gnarlid Colony", "Tidings of War", "Unliving Legionnaire", "Impact Tremors"]);
    let mut g = table(&d, 1);
    g.players[0].library = vec![0, RITE, 0, 0].into();
    cast(&mut g, 7, plain());
    assert_eq!((g.players[0].hand.clone(), g.players[0].graveyard.len()), (vec![RITE], 3));

    for (kicked, back) in [(false, 0), (true, 1)] {
        let mut g = table(&d, 2);
        g.players[0].graveyard = vec![10, RITE, 18, 0];
        cast(&mut g, 8, CastOpts { kicker: kicked, ..plain() });
        assert_eq!((count(&g, 0, 18), count(&g, 0, 10)), (back, 0), "a nonland permanent of mana value 2");
    }
    for (kicked, left) in [(false, 1), (true, 0)] {
        let mut g = table(&d, 3);
        put(&mut g, 1, CUB);
        cast(&mut g, 12, CastOpts { kicker: kicked, ..plain() });
        assert_eq!(count(&g, 1, CUB), left);
        let mut g = table(&d, 2);
        g.players[0].graveyard = vec![10];
        cast(&mut g, 13, CastOpts { kicker: kicked, ..plain() });
        assert_eq!(count(&g, 0, 10), 1 - left);
        let mut g = table(&d, 2);
        cast(&mut g, 15, CastOpts { kicker: kicked, ..plain() });
        let c = g.perms.iter().find(|x| x.card == Some((0, 15))).unwrap();
        assert_eq!((c.p, c.has(TRAMPLE)), if kicked { (4, true) } else { (2, false) });
    }
    for hurt in [false, true] {
        let mut g = table(&d, 0);
        let c = put(&mut g, 1, CUB);
        let i = g.idx(c).unwrap();
        g.perms[i].dealt_damage = hurt;
        put(&mut g, 0, 14);
        assert_eq!(count(&g, 1, CUB), usize::from(!hurt), "dealt damage this turn");
    }
    let mut g = table(&d, 1);
    cast(&mut g, 16, plain());
    assert_eq!(tokens(&g, 0), [(1, 1)]);
    let mut g = table(&d, 1);
    g.players[0].graveyard = vec![16];
    assert!(g.cast(0, Src::Graveyard(0), plain()), "flashback");
    g.run_pending();
    assert_eq!((tokens(&g, 0), g.players[0].exile.clone()), (vec![(3, 3)], vec![16]));
}

#[test]
fn small_engines() {
    let d = deck(&["Proft, Consulting Detective", "Eye of Jace", "Iron Fist, Living Weapon", "Adamant Will", "Mockingbird, Ace Agent", "Jiang Yanggu, Never Alone", "Leader, Super-Genius", "Lake-town Toymaker", "Way of the Mind Sculptor", "Wildborn Preserver", "Druid of the Cowl", "The Astonishing Ant-Man", "Tetsuko Umezawa, Pursuer", "Agent Phil Coulson", "Brave Brawler", "Entrust the Spark", "Hawkeye's Bow", "Heartfire Immolator"]);
    let mut g = table(&d, 1);
    let p = put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    let free = g.mana_available(0);
    g.phase_triggers(0, Phase::Upkeep);
    assert_eq!((pt(&g, p), free - g.mana_available(0)), ((3, 3), 2));

    let mut g = table(&d, 1);
    let bird = put(&mut g, 0, 11);
    cast(&mut g, 10, plain());
    assert_eq!((pt(&g, bird), has(&g, bird, INDESTRUCTIBLE)), ((5, 5), true));

    let mut g = table(&d, 0);
    put(&mut g, 0, 12);
    assert_eq!(tokens(&g, 0), [(3, 3)]);
    g.perms.iter_mut().for_each(|x| x.tapped = true);
    g.phase_triggers(0, Phase::End);
    assert!(g.perms.iter().all(|x| x.tapped != x.is_token()), "tokens only");

    let mut g = table(&d, 0);
    let l = put(&mut g, 0, 13);
    hand(&mut g, 0, &[RITE]);
    g.players[0].library = vec![RITE; 5].into();
    g.phase_triggers(0, Phase::Combat);
    assert_eq!((g.players[0].library.len(), g.players[0].hand.len(), pt(&g, l).0), (3, 2, 2), "a card, then the connive");

    for (n, power) in [(1, 2), (2, 5)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 14);
        let cub = put(&mut g, 0, CUB);
        g.draw(0, n);
        g.run_pending();
        g.phase_triggers(0, Phase::Combat);
        assert_eq!((pt(&g, cub).0, has(&g, cub, FIRST_STRIKE)), (power, n == 2));
    }

    let mut g = table(&d, 1);
    put(&mut g, 0, 15);
    let id = g.perms.iter().find(|x| x.is(T_PLANESWALKER)).unwrap().id;
    let k = ability_of(&g, id, |a| a.text.contains("draw a card"));
    assert!(g.activate(0, id, k));
    g.run_pending();
    assert_eq!(drawn(&g, 0), 2, "its own card and the Way's");

    let mut g = table(&d, 1);
    let w = put(&mut g, 0, 16);
    let free = g.mana_available(0);
    put(&mut g, 0, 17);
    let x = free as i32 - g.mana_available(0) as i32 + i32::from(free > g.mana_available(0));
    assert!(pt(&g, w).0 >= 2, "{x}");
    let paid = pt(&g, w).0 - 2;
    assert!(paid > 0, "the X it can spare: {:?}", g.log);

    let mut g = table(&d, 0);
    let ant = put(&mut g, 0, 18);
    g.draw(0, 3);
    g.run_pending();
    g.recalc();
    assert_eq!(pt(&g, ant), (4, 4));
    for _ in 0..3 {
        put(&mut g, 0, 0);
    }
    act(&mut g, ant, "insect");
    assert_eq!((tokens(&g, 0).len() as i32 + pt(&g, ant).0, tokens(&g, 0).is_empty()), (4, false));

    let mut g = table(&d, 0);
    let c = put(&mut g, 0, 20);
    let hero = put(&mut g, 0, 21);
    let cub = put(&mut g, 0, CUB);
    act(&mut g, c, "each other hero");
    assert_eq!([c, hero, cub].map(|i| perm(&g, i).counters), [0, 1, 0]);

    let mut g = table(&d, 1);
    let t = put(&mut g, 0, 24);
    let foe = put(&mut g, 1, CUB);
    act(&mut g, t, "damage equal to its power");
    assert!(g.idx(foe).is_none() && g.idx(t).is_none());
}

#[test]
fn more_attack_and_combat_triggers() {
    let d = deck(&["Kang, Temporal Tyrant", "Dreadwing Scavenger", "Dauntless Veteran", "Nori, Teller of Tales", "Smaug the Magnificent", "Stone-Giant of High Pass", "Savage Ventmaw", "Ruby, Daring Tracker", "Nighthowl Pursuer", "Pelakka Wurm", "Syr Alin, the Lion's Claw", "Wargling", "Battlesong Berserker", "Stromkirk Noble", "Predator Ooze", "The Kingpin of Crime", "Herald of Faith"]);
    let mut g = table(&d, 0);
    let vet = put(&mut g, 0, 9);
    let cub = put(&mut g, 0, CUB);
    trigger(&mut g, vet, "attacks");
    assert_eq!((pt(&g, vet), pt(&g, cub)), ((3, 3), (3, 3)));
    let alin = put(&mut g, 0, 17);
    trigger(&mut g, alin, "attacks");
    assert_eq!((pt(&g, alin), pt(&g, cub)), ((4, 4), (4, 4)), "others");

    let mut g = table(&d, 0);
    let nori = put(&mut g, 0, 10);
    let cub = put(&mut g, 0, CUB);
    attacking(&mut g, &[cub]);
    trigger(&mut g, nori, "attacks");
    assert!(has(&g, cub, FIRST_STRIKE));

    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 11);
    g.phase_triggers(1, Phase::Upkeep);
    g.phase_triggers(0, Phase::Upkeep);
    g.phase_triggers(0, Phase::Upkeep);
    trigger(&mut g, s, "attacks");
    assert_eq!(life(&g, 1), -2, "two Treasures: {:#?}", g.log);

    let mut g = table(&d, 1);
    let giant = put(&mut g, 0, 12);
    assert_eq!(tokens(&g, 0), [(3, 1)]);
    trigger(&mut g, giant, "attacks");
    assert_eq!(tokens(&g, 0).len(), 2);
    let foe = put(&mut g, 1, CUB);
    act(&mut g, giant, "4 damage");
    assert_eq!((g.idx(foe).is_none() || life(&g, 1) == -4, tokens(&g, 0).len()), (true, 1));

    for (idx, up, base) in [(14, (3, 4), (1, 2)), (15, (3, 3), (1, 1))] {
        let mut g = table(&d, 0);
        let x = put(&mut g, 0, idx);
        g.players[1].life = 1;
        g.combat(0);
        assert_eq!(pt(&g, x), base, "nothing with power 4: {:?}", g.log);
        let mut g = table(&d, 0);
        let x = put(&mut g, 0, idx);
        put(&mut g, 0, 16);
        g.players[1].life = 1;
        g.combat(0);
        assert!(perm(&g, x).tapped);
        assert_eq!(pt(&g, x), up, "{:?}", g.log);
    }

    let mut g = table(&d, 0);
    let o = put(&mut g, 0, 21);
    let ooze = perm(&g, o).clone();
    assert!(ooze.has(INDESTRUCTIBLE));
    trigger(&mut g, o, "attacks");
    assert_eq!(pt(&g, o), (2, 2));
    let foe = put(&mut g, 1, CUB);
    let i = g.idx(foe).unwrap();
    g.perms[i].hurt_by = o;
    kill(&mut g, foe);
    assert_eq!(pt(&g, o), (3, 3), "it dealt damage to what died");
    let foe = put(&mut g, 1, CUB);
    kill(&mut g, foe);
    assert_eq!(pt(&g, o), (3, 3));

    let mut g = table(&d, 0);
    let had = life(&g, 0);
    let k = put(&mut g, 0, 22);
    g.players[1].life = 5;
    g.combat(0);
    assert!(perm(&g, k).tapped && g.players[1].life <= 0, "toughness 5 as damage: {:?}", g.log);
    assert_eq!(had - life(&g, 0), 2);

    // Stromkirk Noble and Humans.
    let d = deck(&["Stromkirk Noble", "Fanatical Firebrand", "Hinterland Sanctifier", "Viashino Pyromancer", "Resolute Reinforcements", "Vampire Interloper", "Brazen Scourge"]);
    for (blocker, may) in [(11, false), (CUB, true), (12, false)] {
        let mut g = table(&d, 0);
        let n = put(&mut g, 0, 7);
        let b = put(&mut g, 1, blocker);
        g.players[1].life = 1;
        let blocks = ai::declare_blocks(&g, 1, &attack_on(&[n], 1));
        assert_eq!(blocks.contains(&(b, n)), may, "{blocker}");
    }
}

#[test]
fn more_enters_and_statics() {
    let d = deck(&["Arahbo, the First Fang", "Ajani's Pridemate", "Prideful Parent", "Ant-Man, Colony Commander", "Regal Caracal", "Felidar Savior", "Crude Bent Blade", "Dwarven Mattock", "Dori, Bearer of Friends", "Pirate's Cutlass", "Corsair Captain", "Empyrean Eagle", "Serra Angel", "Multiversal Incursion", "Banishing Light", "Training Regimen", "Great Ugly-Looking Goblin", "Nessian Hornbeetle", "Surrak, the Hunt Caller"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    assert_eq!(tokens(&g, 0), [(2, 2)], "Arahbo himself; the token gets +1/+1");
    let parent = put(&mut g, 0, 9);
    assert_eq!((pt(&g, parent), tokens(&g, 0).len()), ((3, 3), 3), "its own token and one for a nontoken Cat");

    let mut g = table(&d, 0);
    put(&mut g, 0, 10);
    let cub = put(&mut g, 0, CUB);
    for n in [1, 1] {
        let i = g.idx(cub).unwrap();
        g.add_counters(i, 1);
        g.run_pending();
        assert_eq!(tokens(&g, 0).len(), n, "once each turn");
    }

    let mut g = table(&d, 0);
    let cat = put(&mut g, 0, 8);
    let car = put(&mut g, 0, 11);
    assert_eq!((pt(&g, cat), pt(&g, car), tokens(&g, 0)), ((3, 3), (3, 3), vec![(2, 2); 2]));
    assert_eq!((has(&g, cat, LIFELINK), has(&g, car, LIFELINK)), (true, false));

    for n in [1, 3] {
        let mut g = table(&d, 0);
        let ids: Vec<u32> = (0..n).map(|_| put(&mut g, 0, CUB)).collect();
        let s = put(&mut g, 0, 12);
        let up: i32 = ids.iter().map(|&i| perm(&g, i).counters as i32).sum();
        assert_eq!((up, perm(&g, s).counters), (n.min(2), 0));
    }

    let mut g = table(&d, 0);
    put(&mut g, 1, CUB);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, 13);
    assert_eq!((count(&g, 1, CUB), pt(&g, cub)), (0, (2, 2)));

    for (gear, body, size) in [(14, 15, (5, 4)), (16, 17, (4, 3))] {
        let mut g = table(&d, 0);
        let cub = put(&mut g, 0, CUB);
        let e = put(&mut g, 0, gear);
        assert_eq!((perm(&g, e).attached, pt(&g, cub)), (None, (2, 2)), "neither a Dwarf nor a Pirate");
        let b = put(&mut g, 0, body);
        let e = put(&mut g, 0, gear);
        assert_eq!((perm(&g, e).attached, pt(&g, b)), (Some(b), size));
    }

    let mut g = table(&d, 0);
    let e = put(&mut g, 0, 18);
    let a = put(&mut g, 0, 19);
    let cub = put(&mut g, 0, CUB);
    assert_eq!((pt(&g, e), pt(&g, a), pt(&g, cub)), ((2, 3), (5, 5), (2, 2)));

    let mut g = table(&d, 2);
    put(&mut g, 0, 19);
    put(&mut g, 0, CUB);
    token(&mut g, 0, 1);
    put(&mut g, 1, CUB);
    cast(&mut g, 20, plain());
    assert_eq!(tokens(&g, 0).len(), 3, "a copy of each nontoken creature: {:?}", tokens(&g, 0));

    let mut g = table(&d, 0);
    put(&mut g, 1, 19);
    let l = put(&mut g, 0, 21);
    assert_eq!(count(&g, 1, 19), 0);
    kill(&mut g, l);
    assert_eq!(count(&g, 1, 19), 1);

    let mut g = table(&d, 0);
    let a = put(&mut g, 0, CUB);
    let b = put(&mut g, 0, CUB);
    put(&mut g, 0, 22);
    put(&mut g, 0, 23);
    g.phase_triggers(0, Phase::Combat);
    let both = [a, b].map(|i| (perm(&g, i).counters > 0, has(&g, i, TRAMPLE), has(&g, i, MENACE)));
    assert!(both.iter().all(|x| x.0 == x.1 && x.0 == x.2), "{both:?}");

    for (big, up) in [(false, 0), (true, 1)] {
        let mut g = table(&d, 0);
        let h = put(&mut g, 0, 24);
        if big {
            put(&mut g, 0, 19);
        }
        g.phase_triggers(0, Phase::Combat);
        assert_eq!(perm(&g, h).counters, up);
    }
    for (n, haste) in [(1, false), (2, true)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 25);
        for _ in 0..n {
            put(&mut g, 0, CUB);
        }
        g.perms.iter_mut().for_each(|x| x.sick = true);
        g.phase_triggers(0, Phase::Combat);
        assert_eq!(g.perms.iter().any(|x| x.has(HASTE)), haste, "power {}", 5 + 2 * n);
    }
}

#[test]
fn more_spells() {
    let d = deck(&["Bulk Up", "Obliterating Bolt", "Precise Redaction", "Uncharted Voyage", "Uneasy Partings", "Vandalblast", "Hedron Archive", "Team Tactics", "Devout Decree", "Serra Angel", "Shivan Dragon", "Zombify", "Pelakka Wurm", "Refute Destiny", "Joust Through", "Quarrel", "Tethermage's Advantage", "Crash Through", "Claws Out", "Prideful Parent", "Vision of Love"]);
    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, 19);
    cast(&mut g, 7, plain());
    assert_eq!(pt(&g, cub), (14, 7), "doubled");

    let mut g = table(&d, 1);
    put(&mut g, 1, CUB);
    cast(&mut g, 8, plain());
    assert_eq!((count(&g, 1, CUB), g.players[1].exile.clone(), g.players[1].graveyard.len()), (0, vec![CUB], 0));

    for (tapped, cost) in [(true, 3), (false, 4)] {
        let mut g = table(&d, 1);
        let a = put(&mut g, 1, 16);
        if tapped {
            attacking(&mut g, &[a]);
        }
        let free = g.mana_available(0);
        cast(&mut g, 11, plain());
        assert_eq!((count(&g, 1, 16), free - g.mana_available(0)), (0, cost), "an attacker: {tapped}");
        assert!(g.players[1].library.contains(&16));
    }
    let mut g = table(&d, 1);
    put(&mut g, 1, 16);
    cast(&mut g, 10, plain());
    assert!(g.players[1].library.contains(&16));

    let mut g = table(&d, 1);
    put(&mut g, 0, 13);
    put(&mut g, 1, 13);
    put(&mut g, 1, 13);
    cast(&mut g, 12, CastOpts { overload: true, ..plain() });
    assert_eq!((count(&g, 0, 13), count(&g, 1, 13)), (1, 0));
    let mut g = table(&d, 1);
    put(&mut g, 1, 13);
    put(&mut g, 1, 13);
    cast(&mut g, 12, plain());
    assert_eq!(count(&g, 1, 13), 1);

    for team in [false, true] {
        let mut g = table(&d, 1);
        let a = put(&mut g, 0, 16);
        put(&mut g, 0, CUB);
        cast(&mut g, 14, CastOpts { teamwork: team, ..plain() });
        let x = g.perms.iter().find(|x| x.has(DOUBLE_STRIKE)).expect("one creature");
        assert_eq!(x.has(TRAMPLE), team, "{a}");
    }

    // Devout Decree: black or red; Refute Destiny: green or blue.
    for (spell, target, ok) in [(15, 17, true), (15, 16, false), (20, 19, true), (20, 17, false)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, target);
        hand(&mut g, 0, &[spell]);
        g.cast(0, Src::Hand(0), plain());
        g.run_pending();
        assert_eq!(count(&g, 1, target) == 0, ok, "{spell} {target}");
    }

    let mut g = table(&d, 1);
    g.players[0].graveyard = vec![RITE, 19, 0];
    cast(&mut g, 18, plain());
    assert_eq!(count(&g, 0, 19), 1);

    // Joust Through: an attacker or blocker only.
    let mut g = table(&d, 1);
    let c = put(&mut g, 1, CUB);
    hand(&mut g, 0, &[21]);
    assert!(!g.cast(0, Src::Hand(0), plain()));
    attacking(&mut g, &[c]);
    assert!(g.cast(0, Src::Hand(0), plain()));
    g.run_pending();
    g.sba();
    assert_eq!((count(&g, 1, CUB), life(&g, 0)), (0, 1));

    let mut g = table(&d, 1);
    let w = put(&mut g, 0, 19);
    let a = put(&mut g, 1, 16);
    cast(&mut g, 22, plain());
    assert_eq!((g.idx(a), perm(&g, w).damage), (None, 0), "one-sided");

    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    g.perms.iter_mut().filter(|x| x.id == cub).for_each(|x| x.tapped = true);
    cast(&mut g, 23, plain());
    assert_eq!((pt(&g, cub), has(&g, cub, REACH), perm(&g, cub).tapped), ((4, 4), true, false));

    let mut g = table(&d, 1);
    put(&mut g, 0, 26);
    let free = g.mana_available(0);
    for i in 0..4 {
        put(&mut g, 0, i);
    }
    let _ = free;
    let had = g.mana_available(0);
    cast(&mut g, 25, plain());
    assert_eq!((had - g.mana_available(0), tokens(&g, 0)), (3, vec![(3, 3)]), "two Cats: {{2}} less");

    for (h, n) in [(vec![], 0), (vec![0], 2)] {
        let mut g = table(&d, 1);
        hand(&mut g, 0, &h);
        cast(&mut g, 27, plain());
        assert_eq!(drawn(&g, 0), n);
    }

    for (spell, countered) in [(16, true), (17, false)] {
        let mut g = table(&d, 2);
        put(&mut g, 1, 2);
        put(&mut g, 1, 2);
        hand(&mut g, 0, &[spell]);
        hand(&mut g, 1, &[9]);
        assert!(g.cast(0, Src::Hand(0), plain()));
        g.run_pending();
        assert_eq!(count(&g, 0, spell) == 0, countered, "a white or black spell");
    }
}

#[test]
fn sagas_tokens_and_the_rest() {
    let d = deck(&["The Coming of Galactus", "Down, Down to Goblin-town", "White Tiger, Ava Ayala", "Falcon, Winged Wonder", "U.S.Agent, John Walker", "Liliana the Repentant", "Pelakka Wurm", "Yuriko, Hope from the Shadows", "Ori, Keeper of Songs", "Arni, Humble Scribe", "Storm Fleet Spy", "Goblin Boarders", "Phyrexian Arena", "Avengers Assemble!", "Brave Brawler", "Arnim Zola, Bio-Fanatic", "Vampire Soulcaller", "Hawkeye's Bow", "Saheeli, Consul of Oversight", "Clinquant Skymage", "Balmor, Battlemage Captain", "Ajani's Anguish"]);
    let mut g = table(&d, 0);
    put(&mut g, 1, CUB);
    let s = put(&mut g, 0, 7);
    assert_eq!(count(&g, 1, CUB), 0);
    for want in [-2, -4] {
        let i = g.idx(s).unwrap();
        g.add_other_counters(i, 1);
        g.run_pending();
        assert_eq!(life(&g, 1), want);
    }
    let i = g.idx(s).unwrap();
    g.add_other_counters(i, 1);
    g.run_pending();
    g.sba();
    assert_eq!((tokens(&g, 0), count(&g, 0, 7)), (vec![(16, 16)], 0));
    let gal = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    assert!(has(&g, gal, FLYING) && has(&g, gal, TRAMPLE));
    put(&mut g, 1, 0);
    g.perms.iter_mut().for_each(|x| x.sick = false);
    g.combat(0);
    assert!(perm(&g, gal).tapped);
    assert_eq!(count(&g, 1, 0), 0, "{:?}", g.log);

    let mut g = table(&d, 0);
    g.players[1].hand = vec![0, 13];
    let s = put(&mut g, 0, 8);
    assert_eq!(g.players[1].hand, [0], "a nonland card");
    let i = g.idx(s).unwrap();
    g.add_other_counters(i, 1);
    g.run_pending();
    assert_eq!(tokens(&g, 0), [(1, 1)]);

    let mut g = table(&d, 2);
    let t = put(&mut g, 0, 9);
    act(&mut g, t, "tiger god");
    assert_eq!((pt(&g, t), tokens(&g, 0)), ((3, 3), vec![(4, 4)]));

    let mut g = table(&d, 0);
    put(&mut g, 0, 10);
    let red = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    assert_eq!((pt(&g, red), has(&g, red, FLYING), perm(&g, red).is(T_LEGENDARY)), ((1, 1), true, true));

    let mut g = table(&d, 0);
    let a = put(&mut g, 0, 11);
    assert_eq!(pt(&g, a), (4, 4), "with his shield");

    let mut g = table(&d, 2);
    let l = put(&mut g, 0, 12);
    put(&mut g, 0, CUB);
    assert_eq!(g.players[0].graveyard.len(), 2);
    g.players[0].graveyard.push(13);
    act(&mut g, l, "return target creature or planeswalker");
    assert_eq!((count(&g, 0, 13), pt(&g, l)), (1, (3, 3)));

    let mut g = table(&d, 1);
    let ar = put(&mut g, 0, 16);
    g.perms.iter_mut().filter(|x| x.id == ar).for_each(|x| x.tapped = true);
    token(&mut g, 0, 1);
    g.run_pending();
    assert!(perm(&g, ar).tapped);
    put(&mut g, 0, CUB);
    assert!(!perm(&g, ar).tapped);

    for raid in [false, true] {
        let mut g = table(&d, 0);
        g.players[0].attacked_this_turn = raid;
        put(&mut g, 0, 17);
        let b = put(&mut g, 0, 18);
        assert_eq!((drawn(&g, 0), pt(&g, b)), if raid { (1, (4, 3)) } else { (0, (3, 2)) });
    }

    let mut g = table(&d, 0);
    put(&mut g, 0, 19);
    g.phase_triggers(0, Phase::Upkeep);
    g.phase_triggers(1, Phase::Upkeep);
    assert_eq!((drawn(&g, 0), life(&g, 0)), (1, -1));

    let mut g = table(&d, 0);
    put(&mut g, 0, 20);
    g.phase_triggers(1, Phase::End);
    assert_eq!(drawn(&g, 0), 0);
    let h = put(&mut g, 0, 21);
    assert_eq!(pt(&g, h), (4, 3));
    g.phase_triggers(1, Phase::End);
    assert_eq!(drawn(&g, 0), 1, "a Hero entered");

    let mut g = table(&d, 2);
    let z = put(&mut g, 0, 22);
    let k = ability_of(&g, z, |a| a.text.contains("create a tapped"));
    g.players[0].graveyard = vec![CUB];
    assert!(!g.activate(0, z, k));
    g.players[0].graveyard = vec![CUB, CUB];
    assert!(g.activate(0, z, k));
    g.run_pending();
    let v = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert!((v.p, v.t, v.tapped, v.has(MENACE)) == (2, 1, true, true));

    let mut g = table(&d, 0);
    let b = put(&mut g, 0, 26);
    g.draw(0, 2);
    g.run_pending();
    assert_eq!(pt(&g, b), (3, 3), "each card");

    let mut g = table(&d, 1);
    let b = put(&mut g, 0, 27);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, RITE, plain());
    assert_eq!((pt(&g, b), pt(&g, cub), has(&g, cub, TRAMPLE)), ((2, 3), (3, 2), true));

    let mut g = table(&d, 1);
    let foe = put(&mut g, 1, 13);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 28, CastOpts { x: Some(3), ..plain() });
    let hit = perm(&g, foe).damage as i32 - life(&g, 1) + i32::from(g.idx(foe).is_none());
    assert!(has(&g, cub, TRAMPLE));
    assert_eq!(hit, 3 - 7, "X damage (their Wurm gained them 7): {:?}", g.log);
}

/// Payoffs whose recorded effect (`probe_snapshot`) can't show what they leave out.
#[test]
fn triggers_that_leave_things_out() {
    let d = deck(&["Firespitter Whelp", "Dragon Trainer", "Dancing from Dark to Dawn", "Rite of the Dragoncaller", "Hedron Archive", "Madame Hydra", "Yellowjacket, Heartless Marauder", "Youthful Valkyrie", "Serra Angel", "Liliana the Faultless", "Keeper of the Quiet Hour", "Denzilore Fatehold", "Wakandan Drone Flock", "Terror of Mount Velus", "Stab"]);
    // A noncreature or Dragon spell.
    for (spell, hurts) in [(CUB, false), (RITE, true), (20, true), (8, false)] {
        let mut g = table(&d, 3);
        put(&mut g, 0, 7);
        cast(&mut g, spell, plain());
        assert_eq!(life(&g, 1), -i32::from(hurts), "Firespitter Whelp {spell}");
    }
    let mut g = table(&d, 2);
    put(&mut g, 0, 9);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 8, plain());
    assert_eq!(perm(&g, cub).counters, 5, "the Trainer's mana value: {:?}", g.log);
    put(&mut g, 0, 0);
    assert!(tokens(&g, 0).contains(&(2, 2)));
    let mut g = table(&d, 2);
    put(&mut g, 0, 10);
    cast(&mut g, 11, plain());
    assert_eq!(tokens(&g, 0), [], "an artifact spell");
    cast(&mut g, RITE, plain());
    assert_eq!(tokens(&g, 0), [(5, 5)]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 12);
    let y = put(&mut g, 0, 13);
    assert_eq!(pt(&g, y), (1, 2), "not cast, and not itself");
    cast(&mut g, CUB, plain());
    assert_eq!((tokens(&g, 0).len(), pt(&g, y)), (0, (1, 2)));
    let mut g = table(&d, 1);
    let v = put(&mut g, 0, 14);
    put(&mut g, 1, 15);
    put(&mut g, 0, CUB);
    assert_eq!(pt(&g, v), (1, 3), "their Angel, our Bear");
    put(&mut g, 0, 15);
    assert_eq!(pt(&g, v), (2, 4));
    // Another creature or planeswalker.
    let mut g = table(&d, 0);
    put(&mut g, 0, 16);
    assert_eq!(life(&g, 0), 0, "not herself");
    put(&mut g, 0, 11);
    assert_eq!(life(&g, 0), 0, "an artifact");
    put(&mut g, 0, 17);
    assert_eq!(life(&g, 0), 2, "the Keeper and its Jace token");
    // Scry and surveil, once each.
    let mut g = table(&d, 0);
    let f = put(&mut g, 0, 18);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, 19);
    assert_eq!((perm(&g, f).counters, perm(&g, cub).counters), (1, 1), "scry 2 is one scry");
}

#[test]
fn threshold_and_other_standing_conditions() {
    let d = deck(&["Theorix Metamage", "Void Extrapolator", "Giant Cindermaw", "Vampire Spawn", "Vigorbloom Vanguard", "Samut, Hazoret's Champion", "Óin the Brave", "Hedron Archive", "Nasty Little Rabbit", "Pelakka Wurm", "Agents of S.H.I.E.L.D."]);
    for (n, meta, void, flies) in [(6, (2, 3), (2, 2), false), (7, (3, 3), (3, 3), true)] {
        let mut g = table(&d, 0);
        g.players[0].graveyard = vec![CUB; n];
        g.players[1].graveyard = vec![CUB; 9];
        let a = put(&mut g, 0, 7);
        let b = put(&mut g, 0, 8);
        g.recalc();
        assert_eq!((pt(&g, a), pt(&g, b), has(&g, a, FLYING)), (meta, void, flies), "{n} cards");
    }
    let mut g = table(&d, 0);
    let c = put(&mut g, 1, 9);
    put(&mut g, 0, 10);
    assert_eq!((life(&g, 0), life(&g, 1)), (0, -2), "no player gains life");
    kill(&mut g, c);
    put(&mut g, 0, 10);
    assert_eq!((life(&g, 0), life(&g, 1)), (2, -4));

    let mut g = table(&d, 0);
    let v = put(&mut g, 0, 11);
    let cub = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    for id in [cub, theirs] {
        let i = g.idx(id).unwrap();
        g.perms[i].counters = 1;
    }
    g.recalc();
    assert_eq!([v, cub, theirs].map(|i| has(&g, i, VIGILANCE)), [false, true, false]);

    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    let theirs = put(&mut g, 1, CUB);
    let s = put(&mut g, 0, 12);
    assert!(has(&g, cub, HASTE) && has(&g, s, HASTE) && !has(&g, theirs, HASTE));
    kill(&mut g, s);
    assert!(!has(&g, cub, HASTE));

    // Storied: three artifacts, legendaries and Sagas, then for the rest of the game.
    let mut g = table(&d, 0);
    let o = put(&mut g, 0, 13);
    let a = put(&mut g, 0, 14);
    assert_eq!((pt(&g, o), has(&g, o, HASTE)), ((1, 3), false), "two");
    put(&mut g, 0, 14);
    assert_eq!((pt(&g, o), has(&g, o, HASTE)), ((2, 3), true));
    kill(&mut g, a);
    assert_eq!(pt(&g, o), (2, 3), "the story endures");

    for (friend, grows) in [(CUB, 0), (16, 1)] {
        let mut g = table(&d, 0);
        let r = put(&mut g, 0, 15);
        put(&mut g, 0, friend);
        put(&mut g, 1, 16);
        g.phase_triggers(0, Phase::Combat);
        g.phase_triggers(1, Phase::Combat);
        assert_eq!(perm(&g, r).counters, grows, "Nasty Little Rabbit with {friend}");
    }
    for others in [0, 1] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 17);
        let ids: Vec<u32> = (0..=others).map(|_| put(&mut g, 0, 16)).collect();
        g.perms.iter_mut().filter(|x| x.card == Some((0, 17))).for_each(|x| x.tapped = true);
        g.combat(0);
        assert_eq!(life(&g, 1), if others == 0 { -8 } else { -14 }, "alone or not ({ids:?})");
    }
}

#[test]
fn worlds_within_worlds_swaps_the_board_for_hands() {
    let d = deck(&["Worlds Within Worlds", "Pelakka Wurm", "Hedron Archive"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    token(&mut g, 1, 3);
    put(&mut g, 1, 9);
    hand(&mut g, 0, &[8, 9]);
    hand(&mut g, 1, &[8, RITE]);
    cast(&mut g, 7, plain());
    assert_eq!((count(&g, 0, 8), count(&g, 1, 8)), (1, 1), "from both hands: {:?}", g.log);
    assert_eq!((count(&g, 0, CUB), count(&g, 1, CUB), tokens(&g, 1).len()), (0, 0, 0));
    assert_eq!(count(&g, 1, 9), 1, "not a creature");
    assert!(g.players[0].hand.contains(&CUB) && g.players[1].hand.contains(&CUB), "back in their owners' hands");
    assert!(g.players[0].exile.contains(&7) && !g.players[0].graveyard.contains(&7));
}

#[test]
fn lasts_until_end_of_turn_only() {
    let d = deck(&["Crawling Barrens", "Desolation Prowler", "Undulating Witness", "Afterthought Sentry", "Super Speed", "Celestial Armor", "Hercules, Prince of Power", "Heroic Reinforcements"]);
    let mut g = table(&d, 1);
    let b = put(&mut g, 0, 7);
    act(&mut g, b, "put two +1/+1 counters");
    assert!(perm(&g, b).is_creature() && perm(&g, b).is(T_LAND));
    assert_eq!(pt(&g, b), (2, 2));
    g.cleanup(0);
    assert!(!perm(&g, b).is_creature());
    assert_eq!(perm(&g, b).counters, 2, "the counters stay");

    let mut g = table(&d, 0);
    let p = put(&mut g, 0, 8);
    act(&mut g, p, "pay 2 life");
    assert_eq!((pt(&g, p), life(&g, 0)), ((4, 4), -2));
    let k = ability_of(&g, p, |a| a.text.contains("pay 2 life"));
    assert!(!g.activate(0, p, k), "once each turn");
    g.cleanup(0);
    assert_eq!(pt(&g, p), (2, 2));

    let mut g = table(&d, 1);
    let w = put(&mut g, 0, 9);
    act(&mut g, w, "+1/-1");
    act(&mut g, w, "+1/-1");
    assert_eq!(pt(&g, w), (5, 3));

    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 11, plain());
    assert_eq!((pt(&g, cub), has(&g, cub, HASTE), has(&g, cub, FIRST_STRIKE)), ((3, 2), true, true));
    g.cleanup(0);
    assert_eq!((pt(&g, cub), has(&g, cub, HASTE), has(&g, cub, FIRST_STRIKE)), ((3, 2), true, false));

    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 12, plain());
    assert_eq!((pt(&g, cub), has(&g, cub, FLYING), has(&g, cub, INDESTRUCTIBLE)), ((4, 2), true, true));
    g.cleanup(0);
    assert_eq!((pt(&g, cub), has(&g, cub, FLYING), has(&g, cub, INDESTRUCTIBLE)), ((4, 2), true, false));

    // The two Soldiers get the bonus too; a creature that comes later doesn't.
    let mut g = table(&d, 1);
    cast(&mut g, 14, plain());
    assert_eq!(tokens(&g, 0), [(2, 2), (2, 2)]);
    let late = put(&mut g, 0, CUB);
    assert_eq!((pt(&g, late), has(&g, late, HASTE)), ((2, 2), false));
    g.cleanup(0);
    assert_eq!(tokens(&g, 0), [(1, 1), (1, 1)]);
}

#[test]
fn restricted_targets_and_mana() {
    let d = deck(&["Your Fate Ends Here", "Eardrum Rattler", "Pelakka Wurm", "Heartwood Crafter", "Rogue's Passage", "Stark Industries Executive", "Felidar Cub", "Hedron Archive", "Impact Tremors", "The Echoverse Fulcrum", "Vampiric Rites", "Incinerating Blast"]);
    for (theirs, dies) in [(CUB, false), (9, true)] {
        let mut g = table(&d, 1);
        put(&mut g, 1, theirs);
        hand(&mut g, 0, &[7]);
        g.cast(0, Src::Hand(0), plain());
        g.run_pending();
        assert_eq!(count(&g, 1, theirs) == 0, dies, "mana value 3 or greater: {theirs}");
    }
    // Another creature of ours with power 2 or less.
    let mut g = table(&d, 1);
    let r = put(&mut g, 0, 8);
    let wurm = put(&mut g, 0, 9);
    let k = ability_of(&g, r, |a| a.text.contains("can't be blocked"));
    assert!(!g.activate(0, r, k), "only itself and the Wurm");
    let cub = put(&mut g, 0, CUB);
    assert!(g.activate(0, r, k));
    g.run_pending();
    assert_eq!([r, wurm, cub].map(|i| has(&g, i, UNBLOCKABLE)), [false, false, true]);
    // The Crafter's {C} isn't for spells from hand, but is for abilities.
    let mut g = table(&d, 0);
    put(&mut g, 0, 10);
    put(&mut g, 0, 0);
    hand(&mut g, 0, &[RITE]);
    assert!(!g.cast(0, Src::Hand(0), plain()), "{{2}} from a Forest and the Crafter");
    let e = put(&mut g, 0, 12);
    act(&mut g, e, "create a treasure token");
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), 1);

    let mut g = table(&d, 0);
    let c = put(&mut g, 0, 13);
    put(&mut g, 1, 14);
    let k = ability_of(&g, c, |a| a.text.contains("destroy target enchantment"));
    assert!(!g.activate(0, c, k), "an artifact only");
    put(&mut g, 1, 15);
    assert!(g.activate(0, c, k));
    g.run_pending();
    assert_eq!((count(&g, 1, 15), count(&g, 1, 14), count(&g, 0, 13)), (0, 1, 0));

    let mut g = table(&d, 1);
    hand(&mut g, 0, &[0]);
    let f = put(&mut g, 0, 16);
    put(&mut g, 0, CUB);
    put(&mut g, 1, 9);
    put(&mut g, 1, 14);
    act(&mut g, f, "destroy all creatures");
    assert_eq!((count(&g, 0, CUB), count(&g, 1, 9), count(&g, 1, 14)), (0, 0, 1));
    assert!(g.players[0].exile.contains(&16));

    // "You may discard a card. If you do, draw": nothing to discard, nothing drawn.
    let mut g = table(&d, 1);
    put(&mut g, 1, 9);
    cast(&mut g, 18, plain());
    assert_eq!((count(&g, 1, 9), drawn(&g, 0)), (1, 0), "6 damage on a 7/7");
}

/// "Put the rest on the bottom in a random order" is about the rest: Loot's creature is the
/// best of those found, whatever the dice say.
#[test]
fn a_random_order_for_the_rest_leaves_the_choice() {
    let d = deck(&["Loot, Exuberant Explorer", "Kree Sentinel", "Hero in Training"]);
    for seed in 0..8 {
        let mut g = table(&d, 6);
        g.rng = Rng::new(seed);
        let loot = put(&mut g, 0, 7);
        g.players[0].library = vec![0, 0, 9, 9, 8, 9, 9].into();
        act(&mut g, loot, "look at the top six");
        let found = |c| g.perms.iter().filter(|x| x.card == Some((0, c))).count();
        assert_eq!((found(8), found(9)), (1, 0), "seed {seed}");
    }
}
