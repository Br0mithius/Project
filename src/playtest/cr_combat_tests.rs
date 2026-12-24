//! Tests by rule of declaring attackers (CR 508); see `audit_combat_tests` for blocks and
//! damage and `cr_tests` for the rest.

use super::human::{Answer, Ask};
use super::human_tests::human;
use super::tests::*;
use crate::card::Card;

/// CR 508.1f, 508.1i: attackers tap before the attack tax is paid, so an attacking mana
/// creature doesn't pay for it. One with vigilance stays untapped, and may.
#[test]
fn an_attacker_doesnt_pay_the_attack_tax() {
    let elf = |kw: &str| card("Elf", "{G}", "Creature — Elf", &format!("{kw}{{T}}: Add {{G}}."), Some(("1", "1")));
    for (kw, attacks) in [("", false), ("Vigilance\n", true)] {
        let d = prep(&[Card::basic_land("Forest", 'G'), elf(kw), db().get("Propaganda").unwrap().clone()]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 1, 'G');
        let elf = put(&mut g, 0, 1);
        put(&mut g, 1, 2);
        human(&mut g, move |ask, _| match ask {
            Ask::Attack { .. } => Answer::Attacks(vec![(elf, 0)]),
            _ => Answer::Auto,
        });
        let life = g.players[1].life;
        g.combat(0);
        assert_eq!(life - g.players[1].life, attacks as i32, "{kw}");
        let tapped = g.perms.iter().filter(|x| x.ctrl == 0 && x.tapped).count();
        assert_eq!(tapped, if attacks { 2 } else { 0 }, "an unpaid tax costs nothing");
    }
}

/// A bot that can't pay for every attacker keeps its mana creature home and pays with it.
#[test]
fn a_bot_pays_the_tax_with_what_stays_home() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card("Elf", "{G}", "Creature — Elf", "{T}: Add {G}.", Some(("1", "1"))),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("9", "9"))),
        db().get("Propaganda").unwrap().clone(),
    ]);
    for giant_first in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 1, 'G');
        for idx in if giant_first { [2, 1] } else { [1, 2] } {
            put(&mut g, 0, idx);
        }
        put(&mut g, 1, 3);
        // Both together are lethal, so the bot wants both.
        g.players[1].life = 10;
        g.combat(0);
        assert_eq!(g.players[1].life, 1, "the Giant attacks, the Elf pays");
        assert!(g.perms.iter().filter(|x| x.ctrl == 0).all(|x| x.tapped));
    }
}
