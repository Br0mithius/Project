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
