//! The edges of the last Star Trek cards: the reviewer's planted faults that no test noticed.

use super::league_cards_tests::*;
use super::state::{StackItem, WhileOn, WhileWhat};
use super::tests::*;
use super::trk_card_tests::{library, plain};
use super::trk_limit_tests::pending_of;
use super::trk_simple_tests::set;
use super::trk_tests::{deck, deck_and};
use super::*;

/// Two of each land for seats 0 and 1.
fn both(d: &Prepared) -> Game<'_> {
    let mut g = table(d, 2);
    for l in 0..10 {
        put(&mut g, 1, l % 5);
    }
    g
}

/// A bot doesn't phase out the Georgiou that alone keeps it in the game.
#[test]
fn a_bot_keeps_the_georgiou_it_lives_by() {
    let d = deck(&["The City on the Edge of Forever", "Georgiou, Terran Emperor"]);
    // (With the better board of its own it doesn't phase that out either.)
    for (its_life, foes, cast) in [(-5, 9, false), (30, 9, true), (30, 0, false)] {
        let mut g = table(&d, 2);
        put(&mut g, 0, 8);
        for _ in 0..foes {
            put(&mut g, 1, CUB);
        }
        g.players[0].life = its_life;
        g.players[0].hand = vec![7];
        library(&mut g, 0, &[0; 9]);
        untap(&mut g);
        super::ai::main_phase(&mut g, 0, false);
        g.sba();
        assert!(g.players[0].alive, "{:?}", g.log);
        assert_eq!(g.players[0].hand.is_empty(), cast, "at {its_life}: {:?}", g.log);
    }
}

/// Phasing out in combat: out of it for good. Keywords lent while the lender is there end;
/// goad ends on what is phased out too.
#[test]
fn what_phasing_out_ends() {
    let d = deck(&["The City on the Edge of Forever"]);
    let mut g = table(&d, 0);
    let (lender, foe) = (put(&mut g, 0, CUB), put(&mut g, 1, CUB));
    set(&mut g, foe, |x| x.kw |= FLYING);
    g.ext.while_on.push(WhileOn { src: lender, target: foe, what: WhileWhat::Kw(FLYING), ts: 1 });
    set(&mut g, lender, |x| x.attacking = true);
    g.ext.attack_def.push((lender, 1));
    g.phase_out(vec![lender]);
    assert!(g.ext.while_on.is_empty() && !perm(&g, foe).has(FLYING));
    assert!(g.ext.attack_def.is_empty());
    g.phase_in(0);
    assert!(!perm(&g, lender).attacking);
    // Goaded by seat 0 until its next turn.
    let mut g = game(&[&d, &d, &d]);
    let (a, b) = (put(&mut g, 1, CUB), put(&mut g, 2, CUB));
    for id in [a, b] {
        set(&mut g, id, |x| x.goad = 1);
    }
    g.phase_out(vec![a, b]);
    for p in 0..3 {
        library(&mut g, p, &[0; 9]);
    }
    g.phase_in(1);
    assert_eq!(perm(&g, a).goad, 1);
    g.take_turn(0, false);
    g.phase_in(2);
    assert_eq!((perm(&g, a).goad, perm(&g, b).goad), (0, 0));
}

/// Q's card: not while its name or the combat is shut; a copy of a commander isn't one.
#[test]
fn q_copies_under_locks() {
    let d = deck_and(
        &["Q, Stacking the Deck"],
        vec![
            card("Troll", "{G}", "Legendary Creature — Troll", "", Some(("3", "3"))),
            card("Glass", "{2}", "Artifact", "As this artifact enters, look at an opponent's hand, then choose any card name.\nActivated abilities of sources with the chosen name can't be activated unless they're mana abilities.", None),
            card("Truce", "{2}", "Enchantment", "During combat, players can't cast spells or activate abilities that aren't mana abilities.", None),
        ],
    );
    let (troll, glass, truce) = (8, 9, 10);
    let with = || {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[troll]);
        put(&mut g, 0, 7);
        g.players[0].hand = vec![0];
        assert!(g.can_copy_exiled(0, 0));
        g
    };
    let mut g = with();
    let lens = put(&mut g, 1, glass);
    for (named, open) in [(troll, false), (7, true)] {
        set(&mut g, lens, |x| x.named = Some((0, named)));
        assert_eq!(g.can_copy_exiled(0, 0), open, "{named}");
    }
    let mut g = with();
    put(&mut g, 1, truce);
    assert!(g.can_copy_exiled(0, 0));
    g.in_combat = true;
    assert!(!g.can_copy_exiled(0, 0));
    let mut g = with();
    g.players[0].px.commander_away.push((troll, 1, true));
    assert!(g.copy_exiled(0, 0));
    let copy = g.perms.iter().find(|x| x.card == Some((0, troll))).unwrap();
    assert_eq!((copy.is_token(), copy.commander), (true, 0));
    assert_eq!(g.players[0].px.commander_away.len(), 1, "the commander is still in exile");
}

/// Brazen Bluff can't answer split second, and a counterspell it casts can't counter a spell
/// that can't be countered.
#[test]
fn brazen_bluff_against_the_uncounterable() {
    use super::human::{Answer, Ask};
    let d = deck_and(
        &["Brazen Bluff"],
        vec![
            card("Rush", "{6}{G}{G}", "Sorcery", "You gain 20 life.", None),
            card("Torrent", "{6}{G}{G}", "Sorcery", "You gain 20 life.", None),
            card("Surety", "{6}{G}{G}", "Sorcery", "This spell can't be countered.\nYou gain 20 life.", None),
            card("Negation", "{U}{U}", "Instant", "Counter target spell.", None),
            card("Hurry", "{2}", "Enchantment", "Instant and sorcery spells you control have split second.", None),
        ],
    );
    let (rush, torrent, surety, negation, hurry) = (8, 9, 10, 11, 12);
    for (spell, bluffed, gained, left) in [(rush, false, 20, 2), (torrent, true, 0, 0), (surety, true, 20, 1)] {
        let mut g = both(&d);
        g.players[0].hand = vec![7, negation];
        g.players[1].hand = vec![spell];
        g.active = 1;
        if spell == rush {
            put(&mut g, 1, hurry);
        }
        let asks = super::human_tests::human(&mut g, |a, _| match a {
            Ask::YesNo { .. } => Answer::Yes(true),
            _ => Answer::Auto,
        });
        g.cast(1, Src::Hand(0), CastOpts::default());
        let asks = format!("{:?}", asks.borrow());
        assert_eq!(asks.contains("Cast Brazen Bluff?"), bluffed, "{asks}");
        assert_eq!((life(&g, 1), g.players[0].hand.len()), (gained, left), "{asks} {:?}", g.log);
    }
}

/// Sunburst counts colours: a coloured symbol's own once, and only for the spell itself.
#[test]
fn sunburst_counts_each_color_once() {
    let d = deck_and(
        &["Engineered Explosives"],
        vec![card("Gem", "{1}{G}", "Artifact", "Sunburst", None)],
    );
    let gem = 8;
    let burst = |g: &Game| g.perms.iter().find(|x| x.is(T_ARTIFACT)).map(|x| x.other_counters);
    for (lands, n) in [([0, 0], 1), ([0, 1], 2)] {
        let mut g = table(&d, 0);
        for l in lands {
            put(&mut g, 0, l);
        }
        // (The bot wants two: the Cub's mana value.)
        put(&mut g, 1, CUB);
        cast(&mut g, gem, plain());
        assert_eq!(burst(&g), Some(n), "{:?}", g.log);
    }
    // Left over from one that was countered: the next is put onto the battlefield, not cast.
    let mut g = table(&d, 0);
    g.ext.later.sunburst = Some(((0, gem), 2));
    let e = put(&mut g, 0, gem);
    assert_eq!(perm(&g, e).other_counters, 0, "{:?}", g.log);
}

/// Subcommander T'Pol counters abilities, not what a spell does.
#[test]
fn a_spells_own_effect_is_no_ability() {
    let d = deck_and(
        &["Subcommander T'Pol"],
        vec![card("Healer", "{1}{W}", "Creature — Cleric", "When this creature enters, you gain 5 life.", Some(("1", "1")))],
    );
    let mut g = table(&d, 0);
    let healer = put(&mut g, 1, 8);
    for (card, found) in [((1, RITE), false), ((1, 8), true)] {
        let what = Pending { ctrl: 1, ..pending_of(healer, card, 0) };
        g.stack.push(StackItem { id: 900, ctrl: 1, kind: StackKind::Ability(what) });
        assert_eq!(g.ability_to_counter(0), found, "{card:?}");
        g.stack.clear();
    }
}

/// Kai Winn watches the name of the face that is up.
#[test]
fn kai_winn_and_the_other_face() {
    let db = crate::db::CardDb::load(&std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data/cards.json")).unwrap();
    let d = deck_and(&["Kai Winn, Faithless Leader"], vec![db.get("Bruce Banner").unwrap().clone()]);
    assert!(d.cards[8].back.is_some());
    let mut g = table(&d, 0);
    put(&mut g, 1, 8);
    put(&mut g, 0, 7);
    let before = life(&g, 1);
    for (up, lost) in [(true, 0), (false, 3)] {
        g.named_source(1, Some((1, 8)), up);
        g.run_pending();
        assert_eq!(before - life(&g, 1), lost, "back face up: {up}");
    }
}

/// Gwyndala changes Equipment tokens, not Equipment cards.
#[test]
fn gwyndala_leaves_equipment_cards_alone() {
    let d = deck_and(
        &["Gwyndala, the Progeny"],
        vec![
            card("Sword", "{3}", "Artifact — Equipment", "Equipped creature gets +3/+2 and has trample.\nEquip {1}", None),
            card("Stick", "{1}", "Artifact — Equipment", "Equipped creature gets +0/+1.\nEquip {1}", None),
        ],
    );
    let mut g = table(&d, 1);
    let gwyn = put(&mut g, 0, 7);
    let heir = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    let cards = [put(&mut g, 0, 8), put(&mut g, 0, 9)];
    act(&mut g, gwyn, "becomes a copy");
    assert_eq!(perm(&g, heir).card, Some((0, 8)), "{:?}", g.log);
    assert_eq!(cards.map(|c| perm(&g, c).card), [Some((0, 8)), Some((0, 9))]);
}

/// CR 714.3a, 707.5: a token copy of a Saga enters with its lore counter, and chapter I
/// triggers at once, once; the copy of a creature with living weapon brings its Germ.
#[test]
fn a_token_copy_of_a_saga_starts_at_chapter_one() {
    let d = deck_and(
        &["Q, Stacking the Deck"],
        vec![
            card("Tale", "{G}", "Enchantment — Saga", "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)\nI — You gain 4 life.\nII, III — You gain 1 life.", None),
            card("Skull", "{G}", "Artifact — Equipment", "Living weapon (When this Equipment enters, create a 0/0 black Phyrexian Germ creature token, then attach this Equipment to it.)\nEquipped creature gets +2/+2.\nEquip {5}", None),
        ],
    );
    for (c, gained, germs) in [(8, 4, 0), (9, 0, 1)] {
        let mut g = table(&d, 2);
        library(&mut g, 0, &[c]);
        put(&mut g, 0, 7);
        g.players[0].hand = vec![0];
        let before = life(&g, 0);
        assert!(g.copy_exiled(0, 0));
        let copy = g.perms.iter().find(|x| x.card == Some((0, c))).unwrap();
        assert!(copy.is_token());
        assert_eq!((life(&g, 0) - before, copy.other_counters), (gained, i16::from(c == 8)), "{:?}", g.log);
        assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Germ).count(), germs);
        if c == 8 {
            library(&mut g, 0, &[0; 9]);
            g.take_turn(0, false);
            assert_eq!(life(&g, 0) - before, 5, "chapter II: {:?}", g.log);
        }
    }
}

/// A bot at -5 life doesn't destroy the Georgiou it lives by, nor phase her out for free.
#[test]
fn a_bot_regrets_what_would_lose_it_the_game() {
    let d = deck_and(
        &["The City on the Edge of Forever", "Georgiou, Terran Emperor", "Crystalline Entity"],
        vec![card("Doom", "{2}{B}{B}", "Sorcery", "Destroy all creatures.", None)],
    );
    let (city, georgiou, entity, doom) = (7, 8, 9, 10);
    for (its_life, fine) in [(-5, false), (30, true)] {
        for c in [city, entity, doom] {
            let mut g = table(&d, 2);
            put(&mut g, 0, georgiou);
            for _ in 0..9 {
                put(&mut g, 1, CUB);
            }
            g.players[0].life = its_life;
            untap(&mut g);
            assert_eq!(g.free_cast_useful(0, (0, c)), fine, "{} at {its_life}", d.cards[c as usize].name);
            g.players[0].hand = vec![c];
            super::ai::main_phase(&mut g, 0, false);
            g.sba();
            assert!(g.players[0].alive, "{:?}", g.log);
            // (Doom isn't worth Georgiou to it at 30 life either.)
            assert_eq!(g.players[0].hand.is_empty(), fine && c != doom, "{} at {its_life}: {:?}", d.cards[c as usize].name, g.log);
        }
    }
}

/// Fumigate's life comes before the look at who has lost: at -5 with ten creatures dying it
/// saves the bot, at -10 it doesn't.
#[test]
fn a_wipe_that_gains_enough_life_is_no_regret() {
    let d = deck_and(
        &["Georgiou, Terran Emperor"],
        vec![card("Fumes", "{3}{W}{W}", "Sorcery", "Destroy all creatures. You gain 1 life for each creature destroyed this way.", None)],
    );
    for (its_life, regret) in [(-5, false), (-10, true), (-9, false)] {
        let mut g = table(&d, 2);
        put(&mut g, 0, 7);
        for _ in 0..9 {
            put(&mut g, 1, CUB);
        }
        g.players[0].life = its_life;
        assert_eq!(super::ai::regrets(&g, 0, &d.cards[8]), regret, "at {its_life}");
        cast(&mut g, 8, CastOpts { free: true, ..plain() });
        assert_eq!(g.players[0].alive, !regret, "at {its_life}: {:?}", g.log);
    }
}

/// CR 707.5: a token created as a copy enters as the card would: with its counters, tapped,
/// with its loyalty, and a Saga with its lore counter.
#[test]
fn created_copies_enter_as_the_card_would() {
    let d = prep(&[
        card("Forest", "", "Basic Land — Forest", "", None),
        card("Hydra", "{G}", "Creature — Hydra", "This creature enters with three +1/+1 counters on it.", Some(("1", "1"))),
        card("Sloth", "{G}", "Creature — Sloth", "This creature enters tapped.", Some(("4", "4"))),
        crate::card::Card { loyalty: Some("4".into()), ..card("Hero", "{3}", "Legendary Planeswalker — Hero", "[+1]: You gain 1 life.", None) },
        card("Tale", "{G}", "Enchantment — Saga", "I — You gain 4 life.\nII, III — You gain 1 life.", None),
        card("Mirror", "{U}", "Sorcery", "Create a token that's a copy of target nonland permanent you control, except it isn't legendary.", None),
    ]);
    for c in 1..5u16 {
        let mut g = table(&d, 0);
        let first = put(&mut g, 0, c);
        // (The first one's own chapter I and counters are not the copy's.)
        set(&mut g, first, |x| (x.counters, x.tapped) = (0, false));
        let before = life(&g, 0);
        cast(&mut g, 5, CastOpts { free: true, ..plain() });
        let copy = g.perms.iter().find(|x| x.is_token()).unwrap_or_else(|| panic!("{c}: {:?}", g.log));
        let want = match c {
            1 => (3, false, 0, 0),
            2 => (0, true, 0, 0),
            3 => (0, false, 4, 0),
            _ => (0, false, 0, 1),
        };
        assert_eq!((copy.counters, copy.tapped, copy.loyalty, copy.other_counters), want, "{c}: {:?}", g.log);
        assert_eq!(life(&g, 0) - before, if c == 4 { 4 } else { 0 });
    }
}

/// CR 614.12a: tokens created together don't count one another as they enter.
#[test]
fn copies_created_together_dont_see_one_another() {
    let d = prep(&[
        card("Forest", "", "Basic Land — Forest", "", None),
        card("Speaker", "{2}{G}{U}", "Creature — Merfolk", "This creature enters with X +1/+1 counters on it, where X is the greatest power among other creatures you control.", Some(("1", "1"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("4", "4"))),
        card("Rite", "{2}{U}{U}", "Sorcery", "Create five tokens that are copies of target creature.", None),
    ]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 2);
    let first = put(&mut g, 0, 1);
    assert_eq!(perm(&g, first).counters, 4);
    // (The first one is 1/1 again: the Bear's 4 is the greatest power.)
    set(&mut g, first, |x| x.counters = 0);
    let i = g.idx(first).unwrap();
    g.perms[i].damage = 0;
    g.players[0].hand = vec![3];
    let _asks = super::human_tests::human(&mut g, |a, _| match a {
        super::human::Ask::Pick { options, .. } => {
            super::human::Answer::Pick(options.iter().position(|o| o.contains("Speaker")).into_iter().collect())
        }
        _ => super::human::Answer::Auto,
    });
    g.cast(0, Src::Hand(0), CastOpts { free: true, ..plain() });
    g.run_pending();
    g.sba();
    let made: Vec<i16> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.counters).collect();
    assert_eq!(made, [4; 5], "{:?}", g.log);
}

/// Rite of Replication kicked, as printed: five copies that enter together (CR 603.6a), beside
/// a creature as big as the number of creatures its controller has. With three such 3/3s in
/// play each Speaker gets three counters, and each Angel beside Giada one.
#[test]
fn a_kicked_rites_five_copies_enter_together() {
    let mut cards = vec![
        card("Speaker", "{2}{G}{U}", "Creature — Merfolk", "This creature enters with X +1/+1 counters on it, where X is the greatest power among other creatures you control.", Some(("1", "1"))),
        card("Horde", "{1}{G}", "Creature — Bear", "Horde's power and toughness are each equal to the number of creatures you control.", Some(("*", "*"))),
    ];
    cards.push(card("Seraph", "{W}", "Creature — Angel", "", Some(("1", "1"))));
    cards.extend(["Rite of Replication", "Giada, Font of Hope"].map(|n| db().get(n).unwrap().clone()));
    let d = deck_and(&[], cards);
    let at = |n: &str| d.cards.iter().position(|c| c.name == n).unwrap() as u16;
    for (of, beside, n, kicker, want) in [
        ("Speaker", "Horde", 3, true, vec![3; 5]),
        ("Speaker", "Horde", 3, false, vec![3]),
        ("Seraph", "Giada, Font of Hope", 1, true, vec![1; 5]),
    ] {
        let mut g = table(&d, 2);
        for _ in 0..n {
            put(&mut g, 0, at(beside));
        }
        put(&mut g, 1, at(of));
        let _asks = super::human_tests::human(&mut g, move |a, _| match a {
            super::human::Ask::Pick { options, .. } => {
                super::human::Answer::Pick(options.iter().position(|o| o.contains(of)).into_iter().collect())
            }
            _ => super::human::Answer::Auto,
        });
        cast(&mut g, at("Rite of Replication"), CastOpts { free: true, kicker, ..plain() });
        let made: Vec<i16> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.counters).collect();
        assert_eq!(made, want, "{of}: {:?}", g.log);
    }
}

/// CR 707.5: the offspring token enters as the card would, and so do the tokens the Mystery
/// Booster cards make; two made together don't count one another.
#[test]
fn offspring_and_made_tokens_enter_as_the_card_would() {
    let d = deck_and(
        &[],
        vec![
            card("Kit", "{G}", "Creature — Cat", "Offspring {1}\nThis creature enters with two +1/+1 counters on it.", Some(("1", "1"))),
            card("Speaker", "{2}{G}{U}", "Creature — Merfolk", "This creature enters with X +1/+1 counters on it, where X is the greatest power among other creatures you control.", Some(("1", "1"))),
        ],
    );
    let mut g = table(&d, 2);
    cast(&mut g, 7, CastOpts { offspring: true, ..CastOpts::default() });
    let kits: Vec<(bool, i16)> = g.perms.iter().filter(|x| x.is_creature()).map(|x| (x.is_token(), x.counters)).collect();
    assert_eq!(kits.len(), 2, "{:?}", g.log);
    assert!(kits.iter().all(|k| k.1 == 2) && kits.iter().any(|k| k.0), "{kits:?}: {:?}", g.log);

    let mut g = table(&d, 0);
    put(&mut g, 0, CUB);
    let made = g.tokens_of_card(0, (0, 8), 3, |_| {});
    let counters: Vec<i16> = made.iter().map(|&id| perm(&g, id).counters).collect();
    assert_eq!(counters, [2; 3], "{:?}", g.log);
}

/// CR 614.12a: the number an entering permanent counts leaves out what enters with it.
#[test]
fn a_count_leaves_out_what_enters_at_the_same_time() {
    let mut cards = vec![card("Flock", "{2}{G}", "Creature — Bird", "This creature enters with a +1/+1 counter on it for each creature you control.", Some(("1", "1")))];
    cards.push(card("Quintet", "{2}{U}{U}", "Sorcery", "Create five tokens that are copies of target creature.", None));
    let d = deck_and(&[], cards);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let alone = {
        let id = put(&mut g, 0, 7);
        let n = perm(&g, id).counters;
        g.perms.retain(|x| x.id != id);
        n
    };
    g.recalc();
    cast(&mut g, 8, CastOpts { free: true, ..plain() });
    let made: Vec<i16> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.counters).collect();
    assert_eq!(made, vec![alone; 5], "{:?}", g.log);
}

/// A wipe gains no life for the creatures it can't destroy: of five, two are indestructible,
/// and the life for three is not enough at -4.
#[test]
fn a_wipe_counts_only_what_it_destroys() {
    let d = deck_and(
        &["Georgiou, Terran Emperor"],
        vec![
            card("Fumes", "{3}{W}{W}", "Sorcery", "Destroy all creatures. You gain 1 life for each creature destroyed this way.", None),
            card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("4", "4"))),
            card("Statue", "{2}", "Artifact Creature — Golem", "Indestructible", Some(("1", "4"))),
        ],
    );
    // (Georgiou and two Ogres die.)
    for (its_life, regret) in [(-2, false), (-4, true)] {
        let mut g = table(&d, 2);
        put(&mut g, 0, 7);
        for _ in 0..2 {
            put(&mut g, 1, 9);
            put(&mut g, 1, 10);
        }
        g.players[0].life = its_life;
        assert_eq!(super::ai::regrets(&g, 0, &d.cards[8]), regret, "at {its_life}");
    }
}

/// Copies created with a Star Trek board: each Spacecraft gets Zefram Cochrane's two charge
/// counters, each creature Deanna Troi's +1/+1 counter; copies of Troi herself give one
/// another nothing, as they enter together.
#[test]
fn created_copies_get_the_boards_counters() {
    let d = deck(&["Zefram Cochrane, Warp Pioneer", "Deanna Troi, Psychic Counsel", "D-7 Battle Cruiser"]);
    for (lord, of, want) in [(7, 9, (0, 2)), (8, CUB, (1, 0)), (8, 8, (1, 0))] {
        let mut g = table(&d, 0);
        g.ext.later.on = true;
        put(&mut g, 0, lord);
        if of != lord {
            put(&mut g, 0, of);
        }
        let made = g.tokens_of_card(0, (0, of), 3, |x| x.types &= !T_LEGENDARY);
        for id in made {
            let x = perm(&g, id);
            assert_eq!((x.counters, x.other_counters), want, "{of}: {:?}", g.log);
        }
    }
}

/// Five copies doubled twice are twenty.
#[test]
fn a_kicked_rite_beside_two_doublers_makes_twenty() {
    let mut cards = vec![card("Season", "{4}{G}", "Enchantment", "If an effect would create one or more tokens under your control, it creates twice that many of those tokens instead.", None)];
    cards.push(db().get("Rite of Replication").unwrap().clone());
    let d = deck_and(&[], cards);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    put(&mut g, 0, 7);
    put(&mut g, 0, CUB);
    cast(&mut g, 8, CastOpts { free: true, kicker: true, ..plain() });
    assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 20, "{:?}", g.log);
}

/// CR 614.12a: Zefram Cochrane and a Spacecraft that enter together: he wasn't there yet, so
/// it gets no charge counters. The same for "if you control" on the counters it enters with.
#[test]
fn what_enters_with_a_card_gives_it_no_counters() {
    let d = deck_and(
        &["Zefram Cochrane, Warp Pioneer", "D-7 Battle Cruiser"],
        vec![
            card("Scion", "{G}", "Creature — Elf", "This creature enters with two +1/+1 counters on it if you control an artifact.", Some(("1", "1"))),
        ],
    );
    let entered = |first: &[u16], cards: &[u16]| {
        let mut g = table(&d, 0);
        g.ext.later.on = true;
        for &c in first {
            put(&mut g, 0, c);
        }
        let (ids, _) = g.enter_all(0, cards, false);
        let x = perm(&g, *ids.last().unwrap());
        (x.counters, x.other_counters)
    };
    assert_eq!(entered(&[7], &[8]), (0, 2));
    assert_eq!(entered(&[], &[7, 8]), (0, 0));
    assert_eq!(entered(&[8], &[9]), (2, 0));
    assert_eq!(entered(&[], &[8, 9]), (0, 0));
}
