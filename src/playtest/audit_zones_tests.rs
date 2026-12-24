//! Regression tests from the Forge cross-reference audit: simultaneous deaths, token-copy dies triggers, legend rule, commander zone choice, blink of commanders, SBAs (empty library, attachments, sagas).

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

// ------------------------------------------------------------ 3.3 empty library

/// Drawing from an empty library loses at the next state-based action check, not at once
/// (CR 704.5b), and "can't lose" is asked then.
#[test]
fn drawing_from_an_empty_library_loses_at_the_next_sba_check() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Angel",
            "{7}",
            "Artifact Creature — Angel",
            "Flying\nYou can't lose the game and your opponents can't win the game.",
            Some(("4", "4")),
        ),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.players[0].library.clear();
    g.draw(0, 1);
    assert!(
        g.players[0].alive,
        "not until state-based actions are checked"
    );
    g.sba();
    assert!(!g.players[0].alive);

    // Can't lose at the time of the check: the attempted draw is forgotten after it.
    g.players[1].library.clear();
    let angel = put(&mut g, 1, 1);
    g.draw(1, 1);
    g.sba();
    assert!(g.players[1].alive);
    let i = g.idx(angel).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.sba();
    assert!(g.players[1].alive, "the earlier draw doesn't lose later");
}

// ------------------------------------------------------------ 3.5 sagas

fn saga() -> Card {
    card(
        "Tale",
        "{1}{W}",
        "Enchantment — Saga",
        "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)\n\
         I — You gain 1 life.\nII — You gain 2 life.\nIII — You gain 5 life.",
        None,
    )
}

/// A Saga proliferated to its last chapter is sacrificed once that chapter has resolved
/// (a state-based action, CR 715.4), not on its controller's next turn - and not while the
/// chapter is still waiting.
#[test]
fn a_saga_at_its_last_chapter_is_sacrificed_as_a_state_based_action() {
    let d = prep(&[Card::basic_land("Plains", 'W'), saga()]);
    let mut g = game(&[&d, &d]);
    let s = put(&mut g, 0, 1);
    assert_eq!(perm(&g, s).other_counters, 1);
    let life = g.players[0].life;
    let i = g.idx(s).unwrap();
    g.add_other_counters(i, 2);
    g.sba();
    assert!(
        g.idx(s).is_some(),
        "chapters II and III haven't resolved yet"
    );
    g.run_pending();
    assert_eq!(g.players[0].life, life + 7, "both chapters resolved");
    assert!(g.idx(s).is_none(), "sacrificed after its last chapter");
    assert!(g.players[0].graveyard.contains(&1));
}

// ------------------------------------------------------------ 3.4 attachments

/// Card `idx` of player `p` onto the battlefield attached to `host`.
fn attach(g: &mut Game, p: usize, idx: u16, host: u32) -> u32 {
    let i = g.enter_card(p, idx, p, false).unwrap();
    g.perms[i].attached = Some(host);
    let id = g.perms[i].id;
    g.run_pending();
    id
}

/// An Aura on something it can no longer enchant goes to the graveyard; Equipment on a
/// non-creature becomes unattached and stays (CR 704.5m, 704.5n).
#[test]
fn illegal_attachments_fall_off_as_state_based_actions() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Might",
            "{G}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +2/+2.",
            None,
        ),
        card(
            "Blade",
            "{1}",
            "Artifact — Equipment",
            "Equipped creature gets +1/+1.\nEquip {1}",
            None,
        ),
        card(
            "Blessing",
            "{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +1/+1.",
            None,
        ),
        card(
            "Knight",
            "{W}{W}",
            "Creature — Knight",
            "Protection from green",
            Some(("2", "2")),
        ),
        card(
            "Wild Growth",
            "{G}",
            "Enchantment — Aura",
            "Enchant land\nEnchanted land has \"{T}: Add two mana of any one color.\"",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 1);
    let land = put(&mut g, 0, 0);
    let aura = attach(&mut g, 0, 2, bear);
    let blade = attach(&mut g, 0, 3, bear);
    let growth = attach(&mut g, 0, 6, land);
    g.sba();
    assert!(g.idx(aura).is_some() && g.idx(blade).is_some() && g.idx(growth).is_some());
    // The Bear stops being a creature: the Aura falls off, the Equipment stays unattached.
    let b = g.idx(bear).unwrap();
    g.perms[b].types = T_ARTIFACT;
    g.sba();
    assert!(g.idx(aura).is_none(), "an Aura on a non-creature goes");
    assert!(g.players[0].graveyard.contains(&2));
    assert_eq!(
        perm(&g, blade).attached,
        None,
        "the Equipment is unattached"
    );
    assert!(
        g.idx(growth).is_some(),
        "an Aura on a land it may enchant stays"
    );

    // Protection from the Aura's colour: it falls off.
    let knight = put(&mut g, 1, 5);
    let might2 = attach(&mut g, 1, 2, knight);
    let blessing = attach(&mut g, 1, 4, knight);
    g.sba();
    assert!(g.idx(blessing).is_some(), "the white Aura stays");
    assert!(
        g.idx(might2).is_none(),
        "the green Aura falls off protection from green"
    );
}

// ------------------------------------------------------------ 1.7 legend rule

/// The legend rule is a state-based action: gaining control of a same-name legend applies
/// it, token copies count, and the bot keeps its commander (CR 704.5j).
#[test]
fn the_legend_rule_is_a_state_based_action() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Chief",
            "{1}{G}",
            "Legendary Creature — Bear",
            "",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let mine = put(&mut g, 0, 1);
    let theirs = put(&mut g, 1, 1);
    assert!(
        g.idx(mine).is_some() && g.idx(theirs).is_some(),
        "different controllers"
    );
    // Gaining control of theirs: one of the two goes - the newest by default.
    let t = g.idx(theirs).unwrap();
    g.perms[t].ctrl = 0;
    g.sba();
    assert!(g.idx(mine).is_none());
    assert!(g.idx(theirs).is_some());
    assert!(g.players[0].graveyard.contains(&1), "to the graveyard");

    // A token copy of the commander: the commander is kept.
    let cmd = put(&mut g, 1, 1);
    let c = g.idx(cmd).unwrap();
    g.perms[c].commander = 1;
    let k = g.new_perm(1, 1, Some((1, 1)), Tok::Other);
    let copy = g.perms[k].id;
    g.sba();
    assert!(g.idx(copy).is_none(), "the token copy goes");
    assert!(g.idx(cmd).is_some(), "the commander stays");

    // Indestructible doesn't help: it isn't destroyed.
    let ai = g.enter_card(1, 1, 1, false).unwrap();
    let a = g.perms[ai].id;
    g.perms[ai].kw |= INDESTRUCTIBLE;
    g.run_pending();
    g.sba();
    assert!(g.idx(a).is_none(), "the indestructible one goes too");
    assert!(g.idx(cmd).is_some());
}

// ------------------------------------------------------------ 2.6 commander zone choice

fn chief_deck() -> Prepared {
    prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Chief",
            "{1}{G}",
            "Legendary Creature — Bear",
            "",
            Some(("2", "2")),
        ),
        card(
            "Reanimate",
            "{B}",
            "Sorcery",
            "Put target creature card from a graveyard onto the battlefield under your control.",
            None,
        ),
        card(
            "Jailer",
            "{2}{W}",
            "Creature — Human",
            "When this creature enters, exile target creature an opponent controls until this creature leaves the battlefield.",
            Some(("2", "2")),
        ),
    ])
}

/// A commander put into a graveyard goes to the command zone at the next state-based action
/// check, as its owner's choice (CR 903.9a): the bot takes it; left there (here by hand), it
/// is still the commander when it comes back.
#[test]
fn a_dead_commander_goes_to_the_command_zone_as_a_state_based_action() {
    let d = chief_deck();
    let mut g = game(&[&d, &d]);
    let cmd = put(&mut g, 0, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    g.destroy(i);
    assert!(
        g.players[0].graveyard.contains(&1),
        "in the graveyard until the check"
    );
    g.sba();
    assert_eq!(g.players[0].command, vec![(1, 1)]);
    assert!(!g.players[0].graveyard.contains(&1));

    // Left in the graveyard (the owner said no), then returned: still the commander.
    g.players[0].command.clear();
    let cmd = put(&mut g, 0, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    g.destroy(i);
    g.players[0].px.commander_away[0].2 = true;
    g.sba();
    assert!(g.players[0].command.is_empty());
    assert!(g.players[0].graveyard.contains(&1));
    let k = g.players[0]
        .graveyard
        .iter()
        .rposition(|&c| c == 1)
        .unwrap();
    g.players[0].graveyard.remove(k);
    let j = g.enter_card(0, 1, 0, false).unwrap();
    assert_eq!(
        g.perms[j].commander, 1,
        "reanimated, it is the commander again"
    );
    assert!(g.players[0].px.commander_away.is_empty());
}

/// Exiled "until ~ leaves the battlefield", the bot leaves its commander in exile; it comes
/// back as the commander when the exiler leaves.
#[test]
fn a_commander_exiled_until_the_exiler_leaves_waits_in_exile() {
    let d = chief_deck();
    let mut g = game(&[&d, &d]);
    let cmd = put(&mut g, 1, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    let jailer = put(&mut g, 0, 3);
    assert!(g.idx(cmd).is_none(), "exiled by the Jailer");
    g.sba();
    assert!(g.players[1].command.is_empty(), "it stays in exile");
    assert!(g.players[1].exile.contains(&1));
    let j = g.idx(jailer).unwrap();
    g.leave(j, Zone::Graveyard, false);
    g.sba();
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((1, 1)))
        .expect("back on the battlefield");
    assert_eq!(back.commander, 1);
}

// ------------------------------------------------------------ 1.11 blink of a commander

fn blink_deck() -> Prepared {
    prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Phaser",
            "{1}{W}",
            "Legendary Creature — Spirit",
            "Whenever you gain life, exile ~, then return it to the battlefield under its owner's control.",
            Some(("2", "2")),
        ),
        card(
            "Drifter",
            "{1}{W}",
            "Legendary Creature — Spirit",
            "Whenever you gain life, exile ~. Return it to the battlefield under its owner's control at the beginning of the next end step.",
            Some(("2", "2")),
        ),
    ])
}

/// Blinking a commander exiles it - also another player's commander: returned at once it
/// is still the commander; returned at the next end step under its owner's control, the bot
/// leaves it in exile meanwhile and it comes back as the commander (CR 903.9a).
#[test]
fn a_blinked_commander_is_exiled_and_returns_as_the_commander() {
    let d = blink_deck();
    let mut g = game(&[&d, &d]);
    // P1's commander, controlled by P0: P0's blink returns it to P1.
    let cmd = put(&mut g, 1, 1);
    let i = g.idx(cmd).unwrap();
    g.perms[i].commander = 1;
    g.perms[i].ctrl = 0;
    g.gain_life(0, 1);
    g.run_pending();
    g.sba();
    assert!(g.idx(cmd).is_none(), "it was exiled");
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((1, 1)))
        .expect("returned at once");
    assert_eq!(back.ctrl, 1, "under its owner's control");
    assert_eq!(back.commander, 1, "still the commander");
    assert!(g.players[1].command.is_empty());

    // A delayed return: exiled now, back at the end step.
    let late = put(&mut g, 0, 2);
    let i = g.idx(late).unwrap();
    g.perms[i].commander = 1;
    g.gain_life(0, 1);
    g.run_pending();
    g.sba();
    assert!(g.idx(late).is_none(), "exiled");
    assert!(g.players[0].command.is_empty(), "the bot waits for it");
    assert!(g.players[0].exile.contains(&2));
    g.run_delayed(Phase::End);
    g.sba();
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 2)))
        .expect("returned at the end step");
    assert_eq!(back.commander, 1, "still the commander");
}

/// CR 704.3: state-based actions found by one check are performed at the same time, as one
/// event. A legend-rule victim and a creature with lethal damage go together: each "whenever
/// ~ or another creature dies" sees both, and "one or more creatures die" triggers once.
#[test]
fn state_based_actions_are_performed_together() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Chief",
            "{1}{B}",
            "Legendary Creature — Vampire",
            "Whenever Chief or another creature dies, target player loses 1 life and you gain 1 life.",
            Some(("2", "2")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Watcher",
            "{1}{W}",
            "Enchantment",
            "Whenever one or more creatures die, you gain 1 life.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 3);
    let bear = put(&mut g, 0, 2);
    let c1 = put(&mut g, 0, 1);
    g.sba();
    // A second Chief (put without a check in between) and lethal damage on the Bear.
    let k = g.new_perm(0, 0, Some((0, 1)), Tok::Other);
    let c2 = g.perms[k].id;
    let i = g.idx(bear).unwrap();
    g.perms[i].damage = 2;
    let (l0, l1) = (g.players[0].life, g.players[1].life);
    g.sba();
    g.run_pending();
    assert!(g.idx(bear).is_none());
    assert_eq!(
        [c1, c2].iter().filter(|&&c| g.idx(c).is_some()).count(),
        1,
        "the legend rule"
    );
    // The Chief that went saw itself and the Bear; the one that stayed saw both too.
    assert_eq!(g.players[1].life, l1 - 4);
    assert_eq!(
        g.players[0].life,
        l0 + 4 + 1,
        "four drains, one 'one or more'"
    );
}

/// Layer step L0: the counter `recalc` keeps when it is switched on. Off by default; a
/// board of plain creatures and counters is all fast path; a stolen creature, one whose
/// base power and toughness an effect sets, and one that lost its abilities are counted,
/// each under its kind.
#[test]
fn the_layer_counter_tells_the_fast_path_from_the_rest() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    assert!(g.ext.layer_count.is_none(), "off in play");
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 1);
    let c = put(&mut g, 1, 1);
    let i = g.idx(a).unwrap();
    g.perms[i].counters = 3;
    g.ext.layer_count = Some(Default::default());
    g.recalc();
    let n = g.perms.len() as u64;
    let seen = g.ext.layer_count.as_deref().unwrap().clone();
    assert_eq!((seen.calls, seen.perms), (1, n));
    assert_eq!(
        (seen.general_calls, seen.general_perms),
        (0, 0),
        "counters stay on the fast path"
    );
    // One permanent of three kinds, one of one kind.
    let (i, j, k) = (g.idx(a).unwrap(), g.idx(b).unwrap(), g.idx(c).unwrap());
    g.perms[i].temp_base = Some((0, 1));
    g.perms[i].temp_blank = true;
    g.perms[k].ctrl = 0;
    g.recalc();
    let seen = g.ext.layer_count.as_deref().unwrap().clone();
    assert_eq!((seen.calls, seen.perms), (2, 2 * n));
    assert_eq!((seen.general_calls, seen.general_perms), (1, 2));
    assert_eq!(
        seen.perms_by_kind,
        [1, 0, 0, 1, 1],
        "control, type, colour, abilities, base"
    );
    assert_eq!(seen.calls_by_kind, [1, 0, 0, 1, 1]);
    // Counting changes nothing: the same board without the counter.
    let with = (g.perms[i].p, g.perms[i].t, g.perms[j].p, g.perms[k].p);
    g.ext.layer_count = None;
    g.recalc();
    assert_eq!(
        with,
        (g.perms[i].p, g.perms[i].t, g.perms[j].p, g.perms[k].p)
    );
    assert_eq!(with, (3, 4, 2, 2));
}

/// Design step L1, CR 613.1d before 613.1f-g: a static ability that changes a creature's
/// type applies in layer 4, before the statics that read types in layers 6 and 7. One
/// `recalc` makes the Squire a Knight and gives it the Captain's +1/+1; before, the anthem
/// was collected first and missed it until a later run.
#[test]
fn a_type_change_applies_before_the_anthem_that_reads_it() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Squire",
            "{W}",
            "Creature — Human Soldier",
            "As long as this creature has three or more +1/+1 counters on it, it has flying and is a Knight in addition to its other types.",
            Some(("1", "1")),
        ),
        card(
            "Captain",
            "{1}{W}",
            "Creature — Human Knight",
            "Other Knights you control get +1/+1.",
            Some(("2", "2")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let squire = put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    g.recalc();
    let i = g.idx(squire).unwrap();
    assert_eq!((g.perms[i].p, g.perms[i].t), (1, 1));
    g.perms[i].counters = 3;
    g.recalc();
    let x = &g.perms[g.idx(squire).unwrap()];
    assert!(x.subtypes.iter().any(|s| s == "knight"), "{:?}", x.subtypes);
    assert_eq!(
        (x.p, x.t),
        (5, 5),
        "1/1, three counters, and the Captain's +1/+1 at once"
    );
}

/// Design step L1, CR 613.6: a static ability's layer 4 part still applies when the
/// permanent loses its abilities in layer 6. A Squire with three counters that loses all
/// abilities until end of turn is still a Knight (and gets the Captain's +1/+1) but has no
/// flying. An Aura that makes it "a black Skeleton creature" sets its types with a later
/// timestamp (CR 613.7) and wins: then it is no Knight.
#[test]
fn a_type_change_survives_losing_the_ability_that_makes_it() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Squire",
            "{W}",
            "Creature — Human Soldier",
            "As long as this creature has three or more +1/+1 counters on it, it has flying and is a Knight in addition to its other types.",
            Some(("1", "1")),
        ),
        card(
            "Captain",
            "{1}{W}",
            "Creature — Human Knight",
            "Other Knights you control get +1/+1.",
            Some(("2", "2")),
        ),
        card(
            "Piranhas",
            "{1}{U}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature loses all abilities and is a black Skeleton creature with base power and toughness 1/1.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let squire = put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    let i = g.idx(squire).unwrap();
    g.perms[i].counters = 3;
    g.perms[i].temp_blank = true;
    g.recalc();
    let x = &g.perms[g.idx(squire).unwrap()];
    assert!(x.blank);
    assert!(x.subtypes.iter().any(|s| s == "knight"), "{:?}", x.subtypes);
    assert_eq!((x.p, x.t), (5, 5), "still a Knight: the Captain's +1/+1");
    assert!(!x.has(FLYING), "the flying is gone with its abilities");
    // Twice in a row changes nothing.
    g.recalc();
    let x = &g.perms[g.idx(squire).unwrap()];
    assert!(x.subtypes.iter().any(|s| s == "knight"));
    assert_eq!((x.p, x.t), (5, 5));

    let i = g.idx(squire).unwrap();
    g.perms[i].temp_blank = false;
    let a = g.enter_card(1, 3, 1, false).unwrap();
    g.perms[a].attached = Some(squire);
    g.recalc();
    g.recalc();
    let x = &g.perms[g.idx(squire).unwrap()];
    assert_eq!(x.subtypes, vec!["skeleton".to_string()]);
    assert_eq!(
        (x.p, x.t),
        (4, 4),
        "base 1/1 and three counters, no Captain's bonus"
    );
}

/// Design step L2, CR 613.7d-e: a permanent's timestamp is when it entered, and an Aura or
/// Equipment gets a new one when it becomes attached, later than everything before it.
/// Effects that set base power and toughness carry their own.
#[test]
fn timestamps_follow_entering_and_attaching() {
    let d = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Charm",
            "{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature gets +1/+1.",
            None,
        ),
        card(
            "Shrink",
            "{U}",
            "Instant",
            "Target creature has base power and toughness 1/1 until end of turn.",
            None,
        ),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    let b = put(&mut g, 0, 0);
    let c = put(&mut g, 1, 0);
    let ts = |g: &Game, id| g.perms[g.idx(id).unwrap()].timestamp;
    assert!(ts(&g, b) < ts(&g, c));
    let ai = g.enter_card(0, 1, 0, false).unwrap();
    let a = g.perms[ai].id;
    let entered = ts(&g, a);
    assert!(entered > ts(&g, c));
    g.attach_to(ai, b);
    assert!(ts(&g, a) > entered, "attaching refreshes it");
    // "Has base power and toughness 1/1 until end of turn" records when it was made: after
    // everything above.
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let x = &g.perms[g.idx(c).unwrap()];
    assert_eq!(x.temp_base, Some((1, 1)));
    assert!(x.temp_base_ts > ts(&g, a), "{} {}", x.temp_base_ts, ts(&g, a));
    assert_eq!(g.perms[g.idx(a).unwrap()].attached, Some(b));
}

/// Design step L2, CR 613.4b and 613.7: effects that set base power and toughness apply
/// in timestamp order, so the latest wins, and counters still add on top (7c). A Bear
/// under a "base power and toughness 0/4" Aura that later gets "base 4/5 until end of
/// turn" is 4/5; the same effect made before the Aura is attached loses to it; of two such
/// Auras, the one attached last wins.
#[test]
fn set_power_and_toughness_effects_apply_in_timestamp_order() {
    let d = prep(&[
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Wall Aura",
            "{U}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature has base power and toughness 0/4.",
            None,
        ),
        card(
            "Small Aura",
            "{U}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature has base power and toughness 1/1.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 0);
    let pt = |g: &Game| {
        let x = &g.perms[g.idx(bear).unwrap()];
        (x.p, x.t)
    };
    let i = g.idx(bear).unwrap();
    g.perms[i].counters = 1;
    let wall = g.enter_card(1, 1, 1, false).unwrap();
    g.attach_to(wall, bear);
    g.recalc();
    assert_eq!(pt(&g), (1, 5), "0/4 and a counter");
    // A newer "base 4/5 until end of turn" wins over the Aura.
    let ts = g.stamp();
    let i = g.idx(bear).unwrap();
    g.perms[i].temp_base = Some((4, 5));
    g.perms[i].temp_base_ts = ts;
    g.recalc();
    assert_eq!(pt(&g), (5, 6), "4/5 and a counter");
    // Attached again, the Aura is newer and wins.
    let w = g.perms.iter().position(|x| x.card.is_some_and(|r| r.1 == 1)).unwrap();
    g.attach_to(w, bear);
    g.recalc();
    assert_eq!(pt(&g), (1, 5));
    // A second Aura attached later wins over the first.
    let small = g.enter_card(1, 2, 1, false).unwrap();
    g.attach_to(small, bear);
    g.recalc();
    assert_eq!(pt(&g), (2, 2), "1/1 and a counter");
}

/// Design step L2, CR 611.2a: "until your next turn" effects of different players on one
/// creature each end on their own player's turn (one slot used to hold them all, ending
/// on the last one's turn).
#[test]
fn until_your_next_turn_effects_end_on_their_own_players_turns() {
    let d = prep(&[card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    let mut g = game(&[&d, &d, &d]);
    let bear = put(&mut g, 0, 0);
    let i = g.idx(bear).unwrap();
    g.until_next_turn(i, -1, -1, 1);
    g.until_next_turn(i, 3, 0, 2);
    g.until_next_turn(i, 0, 2, 1);
    g.recalc();
    let pt = |g: &Game| {
        let x = &g.perms[g.idx(bear).unwrap()];
        (x.p, x.t)
    };
    assert_eq!(pt(&g), (4, 3), "2/2, -1/+1 from P1 and +3/+0 from P2");
    let i = g.idx(bear).unwrap();
    g.perms[i].end_till(1 << 1);
    g.recalc();
    assert_eq!(pt(&g), (5, 2), "P1's end on P1's turn, P2's stays");
    let i = g.idx(bear).unwrap();
    g.perms[i].end_till(1 << 2);
    g.recalc();
    assert_eq!(pt(&g), (2, 2));
}

/// Design step L2, CR 613.7: in layer 6, "loses all abilities" takes away keyword grants
/// older than it and leaves newer ones. A Bear that loses its abilities to an Aura after
/// Aggressive Mammoth arrived has no trample; one that lost them before the Mammoth
/// arrived gets the Mammoth's trample.
#[test]
fn losing_all_abilities_removes_older_grants_and_keeps_newer_ones() {
    let db = db();
    let d = prep(&[
        db.get("Aggressive Mammoth").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Enchanted River's Grasp").unwrap().clone(),
    ]);
    // Mammoth first, then the Aura on the Bear.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    let a = g.enter_card(1, 2, 1, false).unwrap();
    g.attach_to(a, bear);
    g.recalc();
    assert!(perm(&g, bear).blank);
    assert!(!perm(&g, bear).has(TRAMPLE), "the older grant is taken away");
    // The Aura first, then the Mammoth.
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 1);
    let a = g.enter_card(1, 2, 1, false).unwrap();
    g.attach_to(a, bear);
    put(&mut g, 0, 0);
    g.recalc();
    assert!(perm(&g, bear).blank);
    assert!(perm(&g, bear).has(TRAMPLE), "the newer grant stays");
}

/// Design step L2, CR 613.7: the same for keywords granted until end of turn. Haste given
/// before "loses all abilities until end of turn" is gone; haste given after it stays.
#[test]
fn losing_all_abilities_removes_older_until_end_of_turn_grants() {
    let d = prep(&[card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
    let mut g = game(&[&d, &d]);
    let bear = put(&mut g, 0, 0);
    let haste = |g: &mut Game| {
        let ts = g.stamp();
        let i = g.idx(bear).unwrap();
        g.perms[i].grant_eot(HASTE, ts);
    };
    let blank = |g: &mut Game| {
        let ts = g.stamp();
        let i = g.idx(bear).unwrap();
        g.perms[i].temp_blank = true;
        g.perms[i].temp_blank_ts = ts;
    };
    haste(&mut g);
    blank(&mut g);
    g.recalc();
    assert!(perm(&g, bear).blank && !perm(&g, bear).has(HASTE), "older haste is gone");
    haste(&mut g);
    g.recalc();
    assert!(perm(&g, bear).has(HASTE), "newer haste stays");
}

/// Design 5.2 (L3 scan), CR 613.8a: the pool's one same-layer dependency. A "loses all
/// abilities" Aura on Aggressive Mammoth ("other creatures you control have trample")
/// removes the grant whatever the timestamps say, because the grant's existence depends on
/// the removal. `recalc` works out lost abilities before it collects static grants, so it
/// gets this right without a dependency check.
#[test]
fn losing_all_abilities_also_ends_what_the_creature_grants_others() {
    let db = db();
    let d = prep(&[
        db.get("Aggressive Mammoth").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        db.get("Enchanted River's Grasp").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    let mammoth = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    g.recalc();
    assert!(perm(&g, bear).has(TRAMPLE));
    let a = g.enter_card(1, 2, 1, false).unwrap();
    g.attach_to(a, mammoth);
    g.recalc();
    assert!(perm(&g, mammoth).blank);
    assert!(!perm(&g, mammoth).has(TRAMPLE));
    assert!(!perm(&g, bear).has(TRAMPLE), "the grant is gone with the Mammoth's abilities");
}

/// Enchanted River's Grasp: "remove all counters from it" takes every kind, stun counters
/// included (CR 122.1d), not only +1/+1, shield and generic ones.
#[test]
fn enchanted_rivers_grasp_removes_stun_counters_too() {
    let db = db();
    let d = prep(&[
        db.get("Island").unwrap().clone(),
        db.get("Enchanted River's Grasp").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'U');
    let giant = put(&mut g, 1, 2);
    let i = g.idx(giant).unwrap();
    g.perms[i].counters = 2;
    g.perms[i].stun = 3;
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let x = perm(&g, giant);
    assert!(x.tapped && x.attached.is_none());
    assert_eq!((x.counters, x.stun), (0, 0), "all counters, stun counters too");
}

/// An Unexpected Party: "As this enchantment enters, choose a creature type." The type is
/// chosen as it enters and kept (CR 614.12): Elves entering later don't change it, and with
/// no creature out the bot names its deck's most common type instead of leaving the bonus
/// to follow whatever arrives later.
#[test]
fn an_unexpected_party_keeps_the_type_chosen_as_it_enters() {
    let db = db();
    let d = prep(&[
        db.get("An Unexpected Party").unwrap().clone(),
        card("Dwarf", "{1}{R}", "Creature — Dwarf", "", Some(("2", "2"))),
        card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1"))),
    ]);
    // A Dwarf out: Dwarf is chosen, and three Elves later don't take the bonus.
    let mut g = game(&[&d, &d]);
    let dwarf = put(&mut g, 0, 1);
    put(&mut g, 0, 0);
    let elves: Vec<u32> = (0..3).map(|_| put(&mut g, 0, 2)).collect();
    g.recalc();
    assert_eq!(perm(&g, dwarf).p, 4);
    assert!(elves.iter().all(|&e| perm(&g, e).p == 1), "the type was fixed as it entered");
    // Nothing out: the deck's type (Dwarves in the library) is chosen.
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![1; 10].into();
    g.players[0].px.chosen_type = g.most_common_type(0);
    put(&mut g, 0, 0);
    let elves: Vec<u32> = (0..3).map(|_| put(&mut g, 0, 2)).collect();
    let dwarf = put(&mut g, 0, 1);
    g.recalc();
    assert_eq!(perm(&g, dwarf).p, 4);
    assert!(elves.iter().all(|&e| perm(&g, e).p == 1));
}

/// "Activate only during your turn" (Snowslope Hunter) and "activate only as a sorcery"
/// (Shuri) on a permanent: not on another player's turn (CR 602.5d).
#[test]
fn turn_limited_activations_wait_for_their_controllers_turn() {
    let db = db();
    let d = prep(&[
        db.get("Snowslope Hunter").unwrap().clone(),
        card("Wisp", "{W}", "Creature — Spirit", "", Some(("0", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let h = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let k = ability_of(&g, h, |a| a.text.contains("exile the top card"));
    assert!(!g.activate(0, h, k), "not on the opponent's turn");
    g.active = 0;
    assert!(g.activate(0, h, k));
}

/// Improvise (CR 702.126a) taps any untapped artifact, artifact creatures included:
/// Ironheart helps pay for a noncreature spell.
#[test]
fn improvise_taps_artifact_creatures_too() {
    let db = db();
    let d = prep(&[
        db.get("Ironheart, Clever Champion").unwrap().clone(),
        card("Bauble", "{1}", "Artifact", "", None),
        card("Tome", "{3}", "Sorcery", "Draw two cards.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 10].into();
    let iron = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    let tap = CastOpts {
        convoke: true,
        ..Default::default()
    };
    g.players[0].hand = vec![2];
    assert!(g.cast(0, Src::Hand(0), tap), "two Baubles and Ironheart pay {{3}}");
    assert!(perm(&g, iron).tapped);
}

/// "Remove all counters" also takes keyword counters (CR 122.1b) and a finality counter:
/// once Enchanted River's Grasp is gone, the creature doesn't have its counter's double
/// strike back, and it dies normally.
#[test]
fn remove_all_counters_takes_keyword_and_finality_counters() {
    let db = db();
    let d = prep(&[
        db.get("Island").unwrap().clone(),
        db.get("Enchanted River's Grasp").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "Trample", Some(("5", "5"))),
        db.get("Quicksilver, Brash Blur").unwrap().clone(),
        db.get("Mountain").unwrap().clone(),
    ]);
    // A keyword counter is recorded as one (Quicksilver's power-up).
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'R');
    let q = put(&mut g, 0, 3);
    let k = ability_of(&g, q, |a| a.text.contains("double strike counter"));
    assert!(g.activate(0, q, k));
    assert_eq!(perm(&g, q).kw_counters & DOUBLE_STRIKE, DOUBLE_STRIKE);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'U');
    let giant = put(&mut g, 1, 2);
    let i = g.idx(giant).unwrap();
    g.perms[i].kw |= DOUBLE_STRIKE;
    g.perms[i].kw_counters |= DOUBLE_STRIKE;
    g.perms[i].finality = true;
    g.players[0].hand = vec![1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let aura = g.perms.iter().position(|p| p.subtypes.iter().any(|s| s == "aura")).unwrap();
    g.leave(aura, Zone::Graveyard, false);
    g.recalc();
    let x = perm(&g, giant);
    assert!(!x.has(DOUBLE_STRIKE), "the double strike counter is gone");
    assert!(x.has(TRAMPLE), "its printed keyword stays");
    assert!(!x.finality, "and the finality counter");
}

/// "Activate only as a sorcery" needs its controller's main phase and an empty stack
/// (CR 307.1, 602.5d), not just their turn: no activating in their own combat.
#[test]
fn sorcery_speed_activations_wait_for_a_main_phase() {
    use super::priority::Step;
    let d = prep(&[
        card(
            "Drill",
            "{1}",
            "Artifact",
            "{T}: Draw a card. Activate only as a sorcery.",
            None,
        ),
        card("Wisp", "{W}", "Creature — Spirit", "", Some(("0", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 10].into();
    let t = put(&mut g, 0, 0);
    let k = ability_of(&g, t, |a| a.text.contains("draw a card"));
    // (`activation_plan`, not `activate`: an instant-speed activation the bot isn't
    // allowed to make trips the R2 debug check before it is refused.)
    let i = g.perms.iter().position(|x| x.id == t).unwrap();
    g.ext.step = Step::DeclareAttackers;
    assert!(g.activation_plan(0, i, k).is_none(), "not in combat");
    g.ext.step = Step::Main2;
    assert!(g.activation_plan(0, i, k).is_some());
    assert!(g.activate(0, t, k), "in a main phase with an empty stack");
}

/// CR 707.10: a copy of a spell is a spell on the stack, so a counterspell can counter it,
/// and a countered copy leaves no card behind (707.10a). Thousand-Year Storm copies a
/// big sorcery; the opponent's one Counterspell meets the copy first (it is on top).
#[test]
fn a_spell_copy_is_a_spell_a_counterspell_can_counter() {
    let db = db();
    let d = prep(&[
        db.get("Thousand-Year Storm").unwrap().clone(),
        db.get("Counterspell").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Tide", "{3}{U}", "Sorcery", "Draw four cards.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 4, 'U');
    lands(&mut g, 1, 2, 'U');
    g.players[1].hand = vec![1];
    g.players[0].inst_sorc_this_turn = 1;
    g.players[0].hand = vec![3];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(
        log.iter().any(|l| l.contains("copy of Tide is countered")),
        "the copy is countered: {log:#?}"
    );
    assert_eq!(g.players[0].hand.len(), 4, "the original resolves");
    assert_eq!(g.players[0].graveyard, vec![3], "one Tide card, no card for the copy");
}

/// A copy that resolves does what it says and then ceases to exist (CR 707.10a): no card
/// moves for it, not the copier's first card in hand, and the original goes to the
/// graveyard as usual.
#[test]
fn a_resolved_spell_copy_moves_no_card() {
    let db = db();
    let d = prep(&[
        db.get("Thousand-Year Storm").unwrap().clone(),
        db.get("Counterspell").unwrap().clone(),
        db.get("Island").unwrap().clone(),
        card("Tide", "{3}{U}", "Sorcery", "Draw four cards.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 0, 4, 'U');
    g.players[0].inst_sorc_this_turn = 1;
    g.players[0].library = vec![2; 20].into();
    g.players[0].hand = vec![3, 1];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[0].graveyard, vec![3], "only the original Tide");
    assert_eq!(g.players[0].hand.len(), 1 + 8, "the Counterspell kept, four cards twice");
    assert_eq!(g.players[0].hand[0], 1, "the first card in hand stays");
}
