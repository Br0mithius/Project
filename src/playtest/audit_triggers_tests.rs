//! Regression tests from the Forge cross-reference audit: trigger ordering (APNAP, newest first).

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

fn artist() -> Card {
    card(
        "Artist",
        "{1}{B}",
        "Creature — Vampire",
        "Whenever Artist or another creature dies, target player loses 1 life and you gain 1 life.",
        Some(("0", "1")),
    )
}

fn bear() -> Card {
    card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))
}

/// 1.1: "Destroy all creatures" destroys them at the same time (CR 603.10a): a dying
/// "whenever another creature dies" sees every death, and "whenever one or more creatures
/// die" triggers once.
#[test]
fn mass_destroy_is_simultaneous() {
    let d0 = prep(&[
        Card::basic_land("Swamp", 'B'),
        artist(),
        bear(),
        card(
            "Watcher",
            "{1}{W}",
            "Enchantment",
            "Whenever one or more creatures die, you gain 1 life.",
            None,
        ),
    ]);
    let d1 = prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Wrath",
            "{2}{W}{W}",
            "Sorcery",
            "Destroy all creatures.",
            None,
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    lands(&mut g, 1, 4, 'W');
    g.players[1].hand.push(1);
    let (l0, l1) = (g.players[0].life, g.players[1].life);
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    assert!(!g.perms.iter().any(|x| x.is_creature()));
    assert_eq!(g.players[1].life, l1 - 5, "Artist saw all five deaths");
    assert_eq!(
        g.players[0].life,
        l0 + 5 + 1,
        "five drains, one 'one or more'"
    );
}

/// 1.1: "Each player sacrifices a creature": chosen, then sacrificed at the same time.
#[test]
fn each_player_sacrifices_at_the_same_time() {
    let d0 = prep(&[Card::basic_land("Swamp", 'B'), artist()]);
    let d1 = prep(&[
        Card::basic_land("Swamp", 'B'),
        bear(),
        card(
            "Edict",
            "{1}{B}",
            "Sorcery",
            "Each player sacrifices a creature.",
            None,
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 1, 1);
    put(&mut g, 0, 1);
    lands(&mut g, 1, 2, 'B');
    g.players[1].hand.push(2);
    let l1 = g.players[1].life;
    assert!(g.cast(1, Src::Hand(0), CastOpts::default()));
    g.run_pending();
    assert!(!g.perms.iter().any(|x| x.is_creature()));
    assert_eq!(g.players[1].life, l1 - 2, "Artist saw both sacrifices");
}

/// 1.2: triggers waiting at the same time go on the stack in APNAP order, so the active
/// player's resolve last (CR 603.3b); a trigger made while one resolves goes on top and
/// resolves before older waiting ones (CR 405.5).
#[test]
fn triggers_resolve_apnap_newest_first() {
    let enchantment = |name: &str, text: &str| card(name, "{1}", "Enchantment", text, None);
    let d0 = prep(&[
        bear(),
        enchantment("Alpha", "Whenever a creature dies, you gain 1 life."),
        enchantment(
            "Delta",
            "Whenever another creature enters, you gain 1 life.",
        ),
    ]);
    let d1 = prep(&[
        bear(),
        enchantment(
            "Beta",
            "Whenever a creature dies, create a 1/1 white Spirit creature token.",
        ),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 1, 1);
    let b = put(&mut g, 1, 0);
    g.log = Some(Vec::new());
    let i = g.idx(b).unwrap();
    g.perms[i].damage = 5;
    g.sba();
    g.run_pending();
    let order: Vec<&str> = g
        .log
        .iter()
        .flatten()
        .filter_map(|l| {
            ["Alpha", "Beta", "Delta"]
                .into_iter()
                .find(|n| l.contains(&format!("resolves {}", n)))
        })
        .collect();
    assert_eq!(order, ["Beta", "Delta", "Alpha"]);
}

/// 1.6: a token copy of a card has its "when ~ dies" ability (CR 707.2); a "return it"
/// on it doesn't take the copied card from a graveyard.
#[test]
fn token_copies_have_their_own_dies_triggers() {
    let d0 = prep(&[
        card(
            "Gravecaller",
            "{2}{B}",
            "Creature — Zombie",
            "When Gravecaller dies, you gain 3 life.",
            Some(("2", "2")),
        ),
        card(
            "Homing Shade",
            "{1}{B}",
            "Creature — Shade",
            "When Homing Shade dies, return it to its owner's hand.",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d0, &d0]);
    let life = g.players[0].life;
    let t = g.new_perm(0, 0, Some((0, 0)), Tok::Other);
    g.after_enter(t);
    // A plain creature token dies with it: no trigger of its own.
    let plain = g.make_token(0, 1, 1, 0, vec!["spirit".into()]);
    g.after_enter(plain);
    for x in g.perms.iter_mut() {
        x.damage = 9;
    }
    g.sba();
    g.run_pending();
    assert_eq!(g.players[0].life, life + 3, "the copy's own dies trigger");
    // The copied Shade's card is in the graveyard; the dying copy doesn't return it.
    g.players[0].graveyard.push(1);
    let s = g.new_perm(0, 0, Some((0, 1)), Tok::Other);
    g.after_enter(s);
    let id = g.perms[s].id;
    let i = g.idx(id).unwrap();
    g.perms[i].damage = 9;
    g.sba();
    g.run_pending();
    assert!(g.players[0].graveyard.contains(&1));
    assert!(!g.players[0].hand.contains(&1));
}

/// 1.12: "enters with X +1/+1 counters" are on it before enter triggers look at it (CR
/// 614.1c), and what other permanents' enter triggers see is the permanent with anthems
/// and lords' keywords applied (CR 603.6a).
#[test]
fn enter_triggers_see_counters_and_lord_bonuses() {
    let d0 = prep(&[
        card(
            "Hydra",
            "{X}{G}{G}",
            "Creature — Hydra",
            "Hydra enters with X +1/+1 counters on it.",
            Some(("0", "0")),
        ),
        card(
            "Seer",
            "{2}{G}",
            "Enchantment",
            "Whenever a creature you control with power 4 or greater enters, draw a card.",
            None,
        ),
        card(
            "Sky Lord",
            "{3}{W}",
            "Creature — Bird",
            "Other creatures you control have flying.",
            Some(("2", "2")),
        ),
        card(
            "Wind Watcher",
            "{1}{W}",
            "Enchantment",
            "Whenever a creature you control with flying enters, you gain 1 life.",
            None,
        ),
        bear(),
    ]);
    let mut g = game(&[&d0, &d0]);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    let (hand, life) = (g.players[0].hand.len(), g.players[0].life);
    g.entering_x = Some(5);
    g.enter_card(0, 0, 0, false);
    g.run_pending();
    g.sba();
    assert_eq!(g.players[0].hand.len(), hand + 1, "a 5/5 entered");
    let life2 = g.players[0].life;
    assert_eq!(life2, life + 1, "the Hydra has flying from the lord");
    put(&mut g, 0, 4);
    assert_eq!(
        g.players[0].life,
        life2 + 1,
        "the Bear has flying from the lord"
    );
}

/// Stack, steps S1 and S2 (research/design/stack_priority_layers.md): a spell is an object
/// on `Game::stack` from its casting until it resolves; its cast trigger goes on the stack
/// above it and resolves first; afterwards the stack is empty.
#[test]
fn a_cast_spell_waits_on_the_stack_under_its_cast_trigger() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Herald",
            "{1}{G}",
            "Creature — Elf",
            "When you cast this spell, you gain 3 life.",
            Some(("2", "2")),
        ),
        card(
            "Watcher",
            "{1}{G}",
            "Enchantment",
            "Whenever you gain life, draw a card.",
            None,
        ),
        card(
            "Greeter",
            "{1}{G}",
            "Enchantment",
            "Whenever a creature you control enters, you lose 1 life.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'G');
    put(&mut g, 0, 2);
    put(&mut g, 0, 3);
    g.players[0].hand = vec![1];
    let life = g.players[0].life;
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.stack.is_empty(), "everything resolved");
    assert_eq!(g.players[0].life, life + 3 - 1, "the cast trigger and the Greeter resolved");
    assert!(
        g.perms.iter().any(|x| x.card == Some((0, 1))),
        "then the spell resolved: the creature entered"
    );
    assert!(g.next_stack_id >= 4, "the spell, its cast trigger and the Watcher's trigger");
    // The order is the point: the cast trigger resolves while the spell
    // still waits under it, so the life gain comes before the creature
    // enters (which the Greeter marks in the log).
    let log = g.log.take().unwrap();
    let at = |what: &str| {
        log.iter()
            .position(|l| l.contains(what))
            .unwrap_or_else(|| panic!("no log line with {what:?}"))
    };
    assert!(
        at("gains 3") < at("resolves Greeter"),
        "life gain first, then the creature enters: {log:#?}"
    );
}
