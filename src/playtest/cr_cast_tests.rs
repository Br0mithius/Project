//! Tests by rule of casting spells, their costs and copies (CR 107.3, 117-122, 601, 701, 702,
//! 707.10); see `cr_tests` for the rest.

use super::tests::*;
use super::*;
use crate::card::Card;

fn real(n: &str) -> Card {
    db().get(n).unwrap_or_else(|| panic!("{n}")).clone()
}

fn beast(name: &str, text: &str, size: &str) -> Card {
    card(name, "{3}{G}", "Creature — Beast", text, Some((size, size)))
}

fn cast(g: &mut Game, p: usize, idx: u16, opts: CastOpts) -> bool {
    g.players[p].hand = vec![idx];
    let ok = g.cast(p, Src::Hand(0), opts);
    g.run_pending();
    g.sba();
    ok
}

const FREE: CastOpts = CastOpts {
    back: false,
    free: true,
    teamwork: false,
    gift: false,
    offspring: false,
    convoke: false,
    kicker: false,
    overload: false,
    sneak: false,
    copies: None,
    x: None,
    full_cost: false,
};

/// CR 707.10, 107.3: a copy of a spell copies the choices made for it, X and whether it was
/// kicked; the copy isn't cast.
#[test]
fn a_copy_of_a_spell_keeps_its_choices() {
    let d = prep(&[
        real("Teach by Example"),
        real("Exsanguinate"),
        real("Burst Lightning"),
        card("Choir", "{W}", "Enchantment", "Whenever you cast an instant or sorcery spell, put a +1/+1 counter on Choir.", None),
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Mountain", 'R'),
    ]);
    // Exsanguinate for three.
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    let choir = put(&mut g, 0, 3);
    lands(&mut g, 0, 5, 'B');
    assert!(cast(&mut g, 0, 0, FREE));
    let life: Vec<_> = g.players.iter().map(|p| p.life).collect();
    assert!(cast(&mut g, 0, 1, CastOpts { x: Some(3), ..Default::default() }));
    let change: Vec<_> = g.players.iter().zip(life).map(|(p, l)| p.life - l).collect();
    assert_eq!(change, [12, -6, -6], "{:#?}", g.log);
    assert_eq!(perm(&g, choir).counters, 2, "cast twice, copied once");
    // Kicked Burst Lightning.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'R');
    assert!(cast(&mut g, 0, 0, FREE));
    let life = g.players[1].life;
    assert!(cast(&mut g, 0, 2, CastOpts { kicker: true, ..Default::default() }));
    assert_eq!(life - g.players[1].life, 8);
}

/// CR 601.2f, 903.8: the total cost is the mana cost or an alternative cost (flashback), plus
/// additional costs (kicker, the commander tax) and increases, less reductions, which only
/// take generic mana.
#[test]
fn the_total_cost_of_a_spell() {
    let d = prep(&[
        real("Thalia, the Survivor"),
        real("Burst Lightning"),
        real("Bulk Up"),
        card("Rite", "{2}{B}", "Sorcery", "You gain 1 life.", None),
        card("Scholar", "{2}{U}", "Creature — Human Wizard", "Instant and sorcery spells you cast cost {3} less to cast.", Some(("2", "2"))),
        beast("Ape", "", "3"),
    ]);
    let cost = |g: &mut Game, idx: u16, opts: CastOpts| {
        g.players[0].hand = vec![idx];
        g.cast_cost(0, Src::Hand(0), opts).unwrap().total()
    };
    let kicked = CastOpts { kicker: true, ..Default::default() };
    for (thalia, scholar, rite, bolt, big_bolt, bulk, ape) in [
        (None, false, 3, 1, 5, 6, 4),
        (Some(1), false, 4, 2, 6, 7, 4),
        (Some(0), false, 3, 1, 5, 6, 4),
        (None, true, 1, 1, 2, 3, 4),
        (Some(1), true, 1, 1, 3, 4, 4),
    ] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        put(&mut g, 0, 5);
        if let Some(p) = thalia {
            put(&mut g, p, 0);
        }
        if scholar {
            put(&mut g, 0, 4);
        }
        let what = format!("{thalia:?} {scholar}");
        assert_eq!(cost(&mut g, 3, CastOpts::default()), rite, "Rite, {what}");
        assert_eq!(cost(&mut g, 1, CastOpts::default()), bolt, "Burst Lightning, {what}");
        assert_eq!(cost(&mut g, 1, kicked), big_bolt, "kicked, {what}");
        assert_eq!(cost(&mut g, 5, CastOpts::default()), ape, "Ape, {what}");
        g.players[0].graveyard = vec![2];
        assert_eq!(g.cast_cost(0, Src::Graveyard(0), CastOpts::default()).unwrap().total(), bulk, "flashback, {what}");
    }
}

/// CR 107.3b, 118.9: X is 0 in a spell cast without paying its mana cost.
#[test]
fn a_free_spell_has_no_x() {
    let d = prep(&[real("Exsanguinate"), Card::basic_land("Swamp", 'B')]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 6, 'B');
    let life = g.players[1].life;
    g.players[0].hand = vec![0];
    if g.cast(0, Src::Hand(0), FREE) {
        g.run_pending();
    }
    assert_eq!(g.players[1].life, life);
}

/// CR 119.9, 614.5, 616.1f: each source of lifelink is its own life gain, raised once; an event
/// is replaced once by the same effect.
#[test]
fn each_event_is_replaced_once() {
    let d = prep(&[
        real("Angel of Vitality"),
        beast("Cat", "Lifelink", "2"),
        real("Bard, King of Dale"),
        card("Study", "{U}", "Sorcery", "Draw three cards.", None),
        card("Balm", "{W}", "Sorcery", "You gain 0 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    let cats = [put(&mut g, 0, 1), put(&mut g, 0, 1)];
    for id in cats {
        let i = g.idx(id).unwrap();
        g.perms[i].sick = false;
    }
    g.players[1].life = 100;
    let life = g.players[0].life;
    g.combat(0);
    g.run_pending();
    assert_eq!(g.players[0].life - life, 6, "2+1 twice");
    g.ext.step = priority::Step::Setup;
    let life = g.players[0].life;
    assert!(cast(&mut g, 0, 4, FREE));
    assert_eq!(g.players[0].life, life, "no gain, nothing to raise");
    // Bard: three draws are six, not more.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 20].into();
    put(&mut g, 0, 2);
    assert!(cast(&mut g, 0, 3, FREE));
    assert_eq!(g.players[0].hand.len(), 6);
}

/// CR 702.122c, 302.6: a creature that came under its controller's control this turn may crew;
/// the Vehicle itself is then a creature with summoning sickness if it is new.
#[test]
fn summoning_sick_creatures_crew() {
    let d = prep(&[real("Great Gilded Boat"), beast("Ape", "", "3")]);
    for new_boat in [true, false] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![1; 5].into();
        g.players[1].life = 100;
        let boat = put(&mut g, 0, 0);
        let ape = put(&mut g, 0, 1);
        let (b, a) = (g.idx(boat).unwrap(), g.idx(ape).unwrap());
        (g.perms[b].sick, g.perms[a].sick) = (new_boat, true);
        assert!(g.crew(0, boat));
        assert!(perm(&g, ape).tapped && perm(&g, boat).is_creature());
        let i = g.idx(boat).unwrap();
        assert_eq!(g.can_attack(i), !new_boat);
    }
}

/// CR 702.51a, 302.6: tapping a creature for convoke isn't a {T} cost: one that came in this
/// turn may; each pays for {1} or one mana of its colour.
#[test]
fn convoke_taps_new_creatures() {
    let d = prep(&[
        real("Winter, Team Player"),
        card("Imp", "{R}", "Creature — Imp", "", Some(("1", "1"))),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
    ]);
    // {4}{R}: five creatures, one of them red, or none.
    for (red, ok) in [(1, true), (0, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for k in 0..5 {
            let id = put(&mut g, 0, if k < red { 1 } else { 2 });
            let i = g.idx(id).unwrap();
            g.perms[i].sick = true;
        }
        g.players[0].hand = vec![0];
        assert_eq!(g.cast(0, Src::Hand(0), CastOpts { convoke: true, ..Default::default() }), ok, "{red} red");
        let tapped = g.perms.iter().filter(|x| x.tapped).count();
        assert_eq!(tapped, if ok { 5 } else { 0 });
    }
}

/// CR 702.61b, 101.2: nobody can answer a spell with split second; the opponent's counterspell
/// stays in hand.
#[test]
fn split_second_cant_be_answered() {
    let d = prep(&[
        real("Samut, Tyrant of Naktamun"),
        card("Study", "{4}{B}{B}", "Sorcery", "Draw seven cards.", None),
        card("Nope", "{U}{U}", "Instant", "Counter target spell.", None),
        Card::basic_land("Island", 'U'),
    ]);
    for samut in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![1; 20].into();
        lands(&mut g, 1, 4, 'U');
        g.players[1].hand = vec![2];
        if samut {
            put(&mut g, 0, 0);
        }
        g.ext.step = priority::Step::Main1;
        assert!(cast(&mut g, 0, 1, FREE));
        assert_eq!((g.players[0].hand.len(), g.players[1].hand.len()), if samut { (7, 1) } else { (0, 0) });
    }
}

/// CR 701.50c: a creature that connives after leaving the battlefield: its controller draws and
/// discards, and nothing gets a counter. CR 701.50a: no counter for a land.
#[test]
fn conniving() {
    let d = prep(&[
        beast("Spy", "When this creature enters, it connives.", "2"),
        Card::basic_land("Island", 'U'),
        card("Junk", "{9}{B}{B}{B}", "Sorcery", "You gain 1 life.", None),
    ]);
    for (drawn, gone) in [(2, false), (1, false), (2, true)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![drawn; 3].into();
        g.players[0].hand.clear();
        let i = g.enter_card(0, 0, 0, false).unwrap();
        let id = g.perms[i].id;
        if gone {
            g.leave(i, Zone::Exile, false);
        }
        g.run_pending();
        g.sba();
        assert_eq!((g.players[0].hand.len(), g.players[0].graveyard.as_slice()), (0, &[drawn][..]));
        let counters = g.idx(id).map(|i| g.perms[i].counters);
        assert_eq!(counters, (!gone).then_some((drawn == 2) as i16));
    }
}

/// CR 608.2b, 707.10c: a spell with an illegal target at resolution does nothing at all, and its
/// copy keeps its own target.
#[test]
fn a_fizzled_spell_does_nothing() {
    let d = prep(&[
        card("Smash", "{R}", "Sorcery", "Smash deals 3 damage to target creature. You gain 3 life.", None),
        real("Teach by Example"),
        beast("Ape", "", "3"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 1, 2);
    assert!(cast(&mut g, 0, 1, FREE));
    let life = g.players[0].life;
    assert!(cast(&mut g, 0, 0, FREE));
    // The copy kills the only creature; the original has no legal target left.
    assert_eq!(g.players[0].life - life, 3);
    assert!(g.perms.is_empty());
}

/// CR 702.51a, 601.2h: a creature that taps for mana pays once, not as a mana source and for
/// convoke too; nothing is tapped for a spell that can't be paid.
#[test]
fn a_mana_creature_pays_once() {
    let d = prep(&[
        card("Rally", "{1}{G}", "Sorcery", "Convoke\nYou gain 3 life.", None),
        card("Druid", "{G}", "Creature — Elf Druid", "{T}: Add {G}.", Some(("1", "1"))),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
    ]);
    for (creatures, ok) in [(vec![1], false), (vec![1, 1], true), (vec![1, 2], true), (vec![2, 2], true), (vec![2], false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for &c in &creatures {
            put(&mut g, 0, c);
        }
        g.players[0].hand = vec![0];
        let cast = g.cast(0, Src::Hand(0), CastOpts { convoke: true, ..Default::default() });
        assert_eq!(cast, ok, "{creatures:?}");
        assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), if ok { 2 } else { 0 }, "{creatures:?}");
    }
}

/// The same for mana that only some spells can be paid with: a source for those (it pays once),
/// a plain helper for the rest.
#[test]
fn limited_mana_pays_once() {
    let d = prep(&[
        card("Boar", "{1}{G}", "Creature — Boar", "Convoke", Some(("2", "2"))),
        card("Rally", "{1}{G}", "Sorcery", "Convoke\nYou gain 3 life.", None),
        card("Druid", "{G}", "Creature — Elf Druid", "{T}: Add {G}. Spend this mana only to cast a creature spell.", Some(("1", "1"))),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
        real("Gideon's Memorial"),
        real("Ironheart, Clever Champion"),
        card("Ajani", "{1}{W}", "Legendary Planeswalker — Ajani", "+1: You gain 1 life.", None),
    ]);
    for (board, spell, ok) in [
        (vec![2], 0, false),
        (vec![2, 2], 0, true),
        (vec![2, 3], 0, true),
        (vec![2], 1, false),
        (vec![2, 3], 1, true),
        (vec![4, 5], 6, true),
    ] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for &c in &board {
            put(&mut g, 0, c);
        }
        g.recalc();
        g.players[0].hand = vec![spell];
        let opts = CastOpts { convoke: true, ..Default::default() };
        let can = g.can_cast(0, Src::Hand(0), opts);
        let cast = g.cast(0, Src::Hand(0), opts);
        assert_eq!((can, cast), (ok, ok), "{board:?} {spell}");
        assert_eq!(g.perms.iter().filter(|x| x.tapped).count(), if ok { 2 } else { 0 }, "{board:?} {spell}");
    }
}

/// CR 702.126a: an artifact tapped for improvise pays {1}, never a colour, even its own.
#[test]
fn improvise_pays_no_colours() {
    let d = prep(&[
        card("Blast", "{1}{R}", "Sorcery", "Improvise\nYou gain 3 life.", None),
        card("Idol", "{R}", "Artifact", "", None),
        Card::basic_land("Mountain", 'R'),
    ]);
    for (board, ok) in [(vec![1, 1], false), (vec![1, 2], true)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for &c in &board {
            put(&mut g, 0, c);
        }
        g.players[0].hand = vec![0];
        assert_eq!(g.cast(0, Src::Hand(0), CastOpts { convoke: true, ..Default::default() }), ok, "{board:?}");
    }
}
