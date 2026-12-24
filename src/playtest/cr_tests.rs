//! Tests by rule: each names the rule of the Comprehensive Rules (6 November 2026) it checks.

use super::state::ControlEnds;
use super::tests::*;
use super::*;
use crate::card::Card;

fn beast(name: &str, text: &str, size: &str) -> Card {
    card(name, "{3}{G}", "Creature — Beast", text, Some((size, size)))
}

fn at(g: &Game, id: u32) -> usize {
    g.idx(id).expect("on the battlefield")
}

/// Player `p` casts card `idx` for free.
fn cast(g: &mut Game, p: usize, idx: u16) {
    g.players[p].hand = vec![idx];
    assert!(g.cast(p, Src::Hand(0), CastOpts { free: true, ..Default::default() }), "castable");
    g.run_pending();
    g.sba();
}

/// Player `p` loses the game.
fn knock_out(g: &mut Game, p: usize) {
    g.lose_life(p, 100);
    g.sba();
    assert!(!g.players[p].alive);
}

/// CR 800.4a, 800.4c: a player leaves the game. What they stole goes back to whoever controls it
/// without them; what they put onto the battlefield from another player's graveyard is
/// exiled, now or once somebody else's control of it ends.
#[test]
fn a_player_leaves_the_game() {
    let db = db();
    let d = prep(&[beast("Ape", "", "3"), db.get("Rise of the Dark Realms").unwrap().clone()]);
    // Stolen by player 1, and by player 2 from player 1.
    let mut g = game(&[&d, &d, &d]);
    let ape = put(&mut g, 0, 0);
    let i = at(&g, ape);
    g.gain_control(i, 1, ControlEnds::Never);
    knock_out(&mut g, 1);
    assert_eq!(perm(&g, ape).ctrl, 0, "back to its owner");
    let mut g = game(&[&d, &d, &d]);
    let ape = put(&mut g, 0, 0);
    let i = at(&g, ape);
    g.gain_control(i, 2, ControlEnds::Never);
    g.gain_control(i, 1, ControlEnds::Never);
    knock_out(&mut g, 1);
    assert_eq!(perm(&g, ape).ctrl, 2, "the older effect holds it");
    // Player 1 returned it from player 0's graveyard.
    for taken in [false, true] {
        let mut g = game(&[&d, &d, &d]);
        g.active = 1;
        g.players[0].graveyard = vec![0];
        cast(&mut g, 1, 1);
        let ape = g.perms.iter().find(|x| x.owner == 0).expect("returned").id;
        assert_eq!(perm(&g, ape).ctrl, 1);
        if taken {
            let i = at(&g, ape);
            g.gain_control(i, 2, ControlEnds::Cleanup { player: None, skip: false });
        }
        knock_out(&mut g, 1);
        if taken {
            assert_eq!(perm(&g, ape).ctrl, 2, "player 2's for the turn");
            g.cleanup(1);
        }
        assert!(g.idx(ape).is_none(), "exiled");
        assert_eq!((g.players[0].exile.as_slice(), g.players[0].graveyard.len()), (&[0][..], 0));
    }
}

/// CR 122.1c: a shield counter is removed instead of destruction by an effect, and prevents
/// damage. It heals nothing, and doesn't stop state-based actions.
#[test]
fn shield_counters() {
    let d = prep(&[
        beast("Ape", "", "3"),
        card("Doom", "{B}", "Sorcery", "Destroy target creature.", None),
        card("Doomsday", "{B}", "Sorcery", "Destroy all creatures.", None),
        card("Zap", "{R}", "Sorcery", "Zap deals 9 damage to target creature.", None),
    ]);
    for (spell, marked) in [(1, 2), (2, 2), (3, 2)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ape = put(&mut g, 1, 0);
        let i = at(&g, ape);
        (g.perms[i].shield, g.perms[i].damage) = (1, marked);
        cast(&mut g, 0, spell);
        assert_eq!((perm(&g, ape).shield, perm(&g, ape).damage), (0, marked), "{spell}");
        cast(&mut g, 0, spell);
        assert!(g.idx(ape).is_none());
    }
    // Two damage on it, and it shrinks to toughness 2: lethal damage, no effect destroys it.
    let mut g = game(&[&d, &d]);
    let ape = put(&mut g, 1, 0);
    let i = at(&g, ape);
    (g.perms[i].shield, g.perms[i].damage, g.perms[i].temp_t) = (1, 2, -1);
    g.sba();
    assert!(g.idx(ape).is_none());
}

/// CR 120.3c, 120.3e, 704.5i: damage to a planeswalker that is also a creature takes loyalty
/// and is marked; at 0 loyalty it dies, whatever its toughness.
#[test]
fn a_creature_planeswalker_is_dealt_damage_both_ways() {
    let db = db();
    let d = prep(&[db.get("Ajani, Caller of the Pride").unwrap().clone()]);
    for (loyalty, toughness, dies) in [(4, 5, false), (3, 5, true), (4, 3, true)] {
        let mut g = game(&[&d, &d]);
        let ajani = put(&mut g, 1, 0);
        let i = at(&g, ajani);
        let x = &mut g.perms[i];
        (x.loyalty, x.temp_creature, x.temp_base) = (loyalty, true, Some((5, toughness)));
        g.sba();
        assert!(perm(&g, ajani).is_creature());
        let i = at(&g, ajani);
        g.damage_perm(i, 3, false);
        assert_eq!((perm(&g, ajani).loyalty, perm(&g, ajani).damage), (loyalty - 3, 3));
        g.sba();
        assert_eq!(g.idx(ajani).is_none(), dies, "{loyalty} {toughness}");
    }
}

/// CR 611.2c: "creatures you control get +2/+2 until end of turn" affects the creatures there
/// as it resolves, not one that enters later. (An anthem covers both.)
#[test]
fn a_team_pump_misses_creatures_that_enter_later() {
    let d = prep(&[
        beast("Ape", "", "3"),
        card("Rally", "{G}", "Sorcery", "Creatures you control get +2/+2 and gain trample until end of turn.", None),
        card("Banner", "{G}", "Enchantment", "Creatures you control get +1/+1.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 2);
    let first = put(&mut g, 0, 0);
    cast(&mut g, 0, 1);
    let later = put(&mut g, 0, 0);
    g.recalc();
    assert_eq!([first, later].map(|id| (perm(&g, id).p, perm(&g, id).has(TRAMPLE))), [(6, true), (4, false)]);
    g.cleanup(0);
    g.recalc();
    assert_eq!(perm(&g, first).p, 4);
}

/// CR 104.4a: players who lose at the same time don't win: with everyone gone, a draw.
/// CR 704.3: a life total below 0 that is above 0 again before the check doesn't lose.
#[test]
fn losing_is_checked_for_all_at_once() {
    let d = prep(&[
        card("Pain", "{R}", "Sorcery", "Each player loses 30 life.", None),
        card("Mixed", "{R}", "Sorcery", "You lose 31 life and gain 5 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    cast(&mut g, 0, 0);
    assert_eq!(g.alive_count(), 0);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.lose_life(0, 31);
    g.gain_life(0, 5);
    g.sba();
    assert!(g.players[0].alive && g.players[0].life == 4);
}

/// CR 704.5f, 704.5g, 702.12b: indestructible stops lethal damage and destruction, not 0
/// toughness, a sacrifice or exile.
#[test]
fn indestructible_and_its_limits() {
    let d = prep(&[
        beast("Rock", "Indestructible", "3"),
        card("Doom", "{B}", "Sorcery", "Destroy all creatures.", None),
        card("Zap", "{R}", "Sorcery", "Zap deals 9 damage to target creature.", None),
        card("Shrink", "{B}", "Sorcery", "Target creature gets -3/-3 until end of turn.", None),
        card("Edict", "{B}", "Sorcery", "Each opponent sacrifices a creature.", None),
        card("Banish", "{W}", "Sorcery", "Exile target creature.", None),
    ]);
    for (spell, stays) in [(1, true), (2, true), (3, false), (4, false), (5, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let rock = put(&mut g, 1, 0);
        cast(&mut g, 0, spell);
        assert_eq!(g.idx(rock).is_some(), stays, "{spell}");
        assert_eq!(g.players[1].exile.len(), (spell == 5) as usize);
    }
}

/// CR 603.4: an intervening "if" is checked as the ability would trigger and again as it
/// resolves.
#[test]
fn an_intervening_if_is_checked_twice() {
    let d = prep(&[
        card("Host", "{W}", "Enchantment", "At the beginning of your end step, if you control three or more creatures, draw a card.", None),
        beast("Ape", "", "3"),
    ]);
    for (n, kill, drawn) in [(2, false, 0), (3, false, 1), (3, true, 0)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].library = vec![1; 3].into();
        g.players[0].hand.clear();
        let host = put(&mut g, 0, 0);
        let apes: Vec<u32> = (0..n).map(|_| put(&mut g, 0, 1)).collect();
        let k = ability_of(&g, host, |a| a.text.contains("end step"));
        if kill {
            // (Triggered with three; one is gone as it resolves.)
            let i = at(&g, apes[0]);
            g.destroy(i);
            fire(&mut g, host, k);
        } else {
            g.phase_triggers(0, Phase::End);
        }
        assert_eq!(g.players[0].hand.len(), drawn, "{n} {kill}");
    }
}

/// CR 701.14b, 701.14d: a creature that fights deals damage equal to its power and is dealt the
/// other's; with one of the two gone, neither deals damage. The damage isn't combat damage.
#[test]
fn a_fight_needs_both_creatures() {
    let shy = "Whenever this creature becomes the target of a spell or ability, it gains hexproof until end of turn.";
    let d = prep(&[
        beast("Ape", "", "6"),
        beast("Bat", "", "4"),
        beast("Shade", shy, "4"),
        card("Brawl", "{G}", "Sorcery", "Target creature you control fights target creature you don't control.", None),
    ]);
    for (foe, fought) in [(1, true), (2, false)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ape = put(&mut g, 0, 0);
        let foe = put(&mut g, 1, foe);
        cast(&mut g, 0, 3);
        assert_eq!((g.idx(foe).is_none(), perm(&g, ape).damage), (fought, if fought { 4 } else { 0 }));
    }
}

/// CR 400.7: a permanent that leaves and comes back is a new object: no counters, damage,
/// attachments, or effects on the old one; it is summoning sick (CR 302.6).
#[test]
fn a_flickered_permanent_is_a_new_object() {
    let d = prep(&[
        beast("Ape", "When this creature enters, draw three cards.", "3"),
        card("Blink", "{W}", "Sorcery", "Exile target creature you control, then return it to the battlefield under its owner's control.", None),
        card("Sword", "{1}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {1}", None),
        card("Chains", "{1}{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets -1/-0.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ape = put(&mut g, 0, 0);
    let sword = put(&mut g, 0, 2);
    let i = at(&g, sword);
    g.attach_to(i, ape);
    let i = at(&g, ape);
    let x = &mut g.perms[i];
    (x.counters, x.damage, x.temp_p) = (1, 2, 3);
    g.recalc();
    assert_eq!(perm(&g, ape).p, 9);
    g.log = Some(Vec::new());
    g.players[0].library = vec![0; 9].into();
    cast(&mut g, 0, 1);
    assert!(g.idx(ape).is_none(), "{:#?}", g.log);
    let back = g.perms.iter().find(|x| x.is_creature()).expect("it came back");
    assert_eq!((back.p, back.t, back.damage, back.counters, back.sick), (3, 3, 0, 0, true));
    assert_eq!(perm(&g, sword).attached, None, "the Equipment stays, unattached (CR 704.5n)");
}

/// CR 702.16b-e: protection from a colour: no damage from it, no Aura or Equipment of it
/// attached, no blocking by it, no targeting by it. A mass effect still works.
#[test]
fn protection_does_four_things() {
    let d = prep(&[
        beast("Knight", "Protection from green", "3"),
        beast("Ape", "", "3"),
        card("Vines", "{G}", "Sorcery", "Destroy target creature.", None),
        card("Storm", "{G}", "Sorcery", "Storm deals 5 damage to each creature.", None),
        card("Blight", "{G}", "Sorcery", "Destroy all creatures.", None),
        card("Moss", "{G}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets -1/-1.", None),
    ]);
    let board = || {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let knight = put(&mut g, 1, 0);
        (g, knight)
    };
    let (mut g, knight) = board();
    let ape = put(&mut g, 0, 1);
    assert!(!g.can_block(at(&g, ape), at(&g, knight)));
    assert!(g.can_block(at(&g, knight), at(&g, ape)));
    cast(&mut g, 0, 3);
    assert_eq!((perm(&g, knight).damage, g.idx(ape)), (0, None), "damage is prevented");
    let (g, _) = board();
    assert!(!g.free_cast_legal(0, (0, 2)), "not a target");
    let (mut g, knight) = board();
    let moss = g.enter_card(0, 5, 0, false).unwrap();
    g.perms[moss].attached = Some(knight);
    g.sba();
    assert!(!g.perms.iter().any(|x| x.is(T_AURA)), "the Aura falls off (CR 704.5m)");
    let (mut g, knight) = board();
    cast(&mut g, 0, 4);
    assert!(g.idx(knight).is_none(), "destroyed without targeting");
}

/// CR 716.3d, 903.8: a commander's Adventure may be cast from the command zone, with the tax. It
/// is exiled as it resolves and its creature cast from there without the tax, still the
/// commander; its owner may put it into the command zone instead.
#[test]
fn a_commanders_adventure_is_cast_from_the_command_zone() {
    let db = db();
    let d = prep(&[
        db.get("Gandalf, Goblins' Bane").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
    ]);
    let side = CastOpts { back: true, ..Default::default() };
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].hand.clear();
    g.players[0].library = vec![1; 5].into();
    g.players[0].command = vec![(0, 1)];
    lands(&mut g, 0, 9, 'R');
    assert_eq!(g.cast_cost(0, Src::Command(0), side).unwrap().total(), 2);
    assert!(g.cast(0, Src::Command(0), side));
    g.sba();
    assert_eq!((g.players[0].adventure.as_slice(), g.players[0].command.len()), (&[0][..], 0));
    assert_eq!(g.players[0].playable.len(), 2, "Flameshape's two cards");
    // Not as an Adventure again; no tax from exile, and one more cast counted.
    assert_eq!(g.spell_card(0, Src::Adventure(0), side), Some((0, false)));
    assert_eq!(g.cast_cost(0, Src::Adventure(0), CastOpts::default()).unwrap().total(), 3);
    assert!(g.cast(0, Src::Adventure(0), CastOpts::default()));
    g.sba();
    let gandalf = g.perms.iter().position(|x| x.is_creature()).expect("cast");
    assert_eq!((g.perms[gandalf].commander, g.players[0].casts[1]), (1, 1));
    // It dies: to the command zone, and both halves cost {2} more now.
    g.destroy(gandalf);
    g.sba();
    assert_eq!(g.players[0].command, [(0, 1)]);
    for (opts, cost) in [(side, 4), (CastOpts::default(), 5)] {
        assert_eq!(g.cast_cost(0, Src::Command(0), opts).unwrap().total(), cost);
    }
}

/// The same from the hand (a commander returned there), and for a card played from exile.
#[test]
fn an_adventure_from_hand_or_exile_keeps_the_card_on_it() {
    let db = db();
    let d = prep(&[
        db.get("Gandalf, Goblins' Bane").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
    ]);
    let side = CastOpts { back: true, ..Default::default() };
    for from_hand in [true, false] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].hand.clear();
        g.players[0].library = vec![1; 5].into();
        lands(&mut g, 0, 5, 'R');
        let src = if from_hand {
            g.players[0].hand = vec![0];
            g.players[0].px.commander_in_hand.push((0, 1));
            Src::Hand(0)
        } else {
            g.players[0].exile = vec![0];
            g.players[0].playable.push(state::Playable {
                card: (0, 0),
                until: (99, 0),
                own_turn: false,
                pay_life: false,
                needs_type: None,
                free: false,
                needs_src: None,
            });
            Src::Exile(0)
        };
        assert!(g.cast(0, src, side));
        g.sba();
        assert_eq!(g.players[0].adventure, [0]);
        assert!(g.cast(0, Src::Adventure(0), CastOpts::default()));
        g.sba();
        let x = g.perms.iter().find(|x| x.is_creature()).expect("cast");
        assert_eq!(x.commander, from_hand as u8);
    }
}

/// CR 302.6: a creature that came under its controller's control this turn can't attack or use
/// {T} abilities - an artifact token or a stolen creature too, and one that was a creature
/// only later in the turn. Its other abilities work, and haste lets it.
#[test]
fn summoning_sickness_is_about_control() {
    let d = prep(&[
        beast("Ape", "{T}: You gain 1 life.\n{0}: You gain 1 life.", "3"),
        beast("Hare", "Haste\n{T}: You gain 1 life.", "3"),
        beast("Ox", "", "3"),
        card("Tinker", "{1}", "Sorcery", "Create a Treasure token.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let fresh = |g: &mut Game, p: usize, k: u16| {
        let i = g.enter_card(p, k, p, false).unwrap();
        g.recalc();
        g.perms[i].id
    };
    let (ape, hare, old) = (fresh(&mut g, 0, 0), fresh(&mut g, 0, 1), put(&mut g, 0, 0));
    let taps = |g: &Game, id: u32| g.activation_cost(0, at(g, id), 0).is_some();
    let attacks = |g: &Game, id: u32| g.can_attack(at(g, id));
    assert_eq!([ape, hare, old].map(|x| (taps(&g, x), attacks(&g, x))), [(false, false), (true, true), (true, true)]);
    assert!(g.activation_cost(0, at(&g, ape), 1).is_some(), "no tap symbol in its cost");
    // Player 1's Ox has been there; it is new to us.
    let ox = put(&mut g, 1, 2);
    let i = at(&g, ox);
    g.gain_control(i, 0, ControlEnds::Never);
    assert!(!attacks(&g, ox));
    // A Treasure animated the turn it was made.
    cast(&mut g, 0, 3);
    let t = g.perms.iter().position(|x| x.tok == Tok::Treasure).unwrap();
    assert!(g.sources(0).iter().any(|s| s.0 == t), "its mana ability works at once");
    g.perms[t].temp_creature = true;
    g.recalc();
    assert!(g.perms[t].is_creature() && !g.can_attack(t) && !g.sources(0).iter().any(|s| s.0 == t));
}

/// CR 119.4, 119.8, 118.3b: life paid is life lost; a player can't pay more than they have; one
/// who can't gain life gains none, and nothing triggers.
#[test]
fn paying_and_gaining_life() {
    let d = prep(&[
        card("Altar", "{B}", "Artifact", "Pay 3 life: Draw a card.", None),
        card("Vigil", "{W}", "Enchantment", "Whenever you gain life, draw a card.", None),
        card("Curse", "{R}", "Enchantment", "Players can't gain life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![0; 9].into();
    g.players[0].hand.clear();
    let altar = put(&mut g, 0, 0);
    let k = ability_of(&g, altar, |a| a.text.contains("draw a card"));
    let life = g.players[0].life;
    assert!(g.activate(0, altar, k));
    assert_eq!((g.players[0].life, g.players[0].lost_life_turn, g.players[0].hand.len()), (life - 3, true, 1));
    g.players[0].life = 2;
    assert!(!g.activate(0, altar, k));
    put(&mut g, 0, 1);
    g.gain_life(0, 4);
    g.run_pending();
    assert_eq!((g.players[0].life, g.players[0].hand.len()), (6, 2));
    put(&mut g, 1, 2);
    g.gain_life(0, 4);
    g.run_pending();
    assert_eq!((g.players[0].life, g.players[0].hand.len()), (6, 2));
}

/// CR 510.1c, 702.19b, 702.2b, 702.15: trample over two blockers, deathtouch needing only 1 for
/// each, and lifelink for all the damage dealt.
#[test]
fn trample_deathtouch_and_lifelink_together() {
    let d = prep(&[
        beast("Wurm", "Trample, deathtouch, lifelink", "6"),
        beast("Wall", "", "5"),
        beast("Rhino", "Trample", "9"),
    ]);
    for (who, over, gained, dead) in [(0, 4, 6, 2), (2, 0, 0, 1)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let wurm = put(&mut g, 0, who);
        let walls = [put(&mut g, 1, 1), put(&mut g, 1, 1)];
        let mut attacks = attack_on(&[wurm], 1);
        attacks[0].blockers = walls.to_vec();
        attacks[0].blocked = true;
        let life = [0, 1].map(|p| g.players[p].life);
        g.damage_step(0, &attacks, false);
        g.sba();
        assert_eq!((life[1] - g.players[1].life, g.players[0].life - life[0]), (over, gained));
        assert_eq!(walls.iter().filter(|&&w| g.idx(w).is_none()).count(), dead);
    }
}

/// CR 707.2, 707.9: a copy has the printed values and abilities, not counters, damage or
/// "until end of turn" changes; and a token copy of a token too.
#[test]
fn a_copy_has_only_copiable_values() {
    let d = prep(&[
        beast("Ape", "Flying", "3"),
        card("Twin", "{U}", "Sorcery", "Create a token that's a copy of target creature you control.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ape = put(&mut g, 0, 0);
    let i = at(&g, ape);
    let x = &mut g.perms[i];
    (x.counters, x.damage, x.temp_p, x.temp_kw) = (2, 1, 4, TRAMPLE);
    g.recalc();
    cast(&mut g, 0, 1);
    let twin = g.perms.iter().find(|x| x.is_token()).expect("a token");
    assert_eq!((twin.p, twin.t, twin.counters, twin.damage), (3, 3, 0, 0));
    assert!(twin.has(FLYING) && !twin.has(TRAMPLE));
}

/// CR 509.1h, 510.1c, 702.19e: an attacker whose blockers are all gone stays blocked and deals
/// no damage; with trample, all of it goes to the player.
#[test]
fn a_blocked_attacker_stays_blocked() {
    let d = prep(&[beast("Ape", "", "4"), beast("Rhino", "Trample", "4"), beast("Wall", "", "5")]);
    for (who, dealt) in [(0, 0), (1, 4)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ape = put(&mut g, 0, who);
        let wall = put(&mut g, 1, 2);
        let mut attacks = attack_on(&[ape], 1);
        attacks[0].blockers = vec![wall];
        attacks[0].blocked = true;
        let i = at(&g, wall);
        g.destroy(i);
        let life = g.players[1].life;
        g.damage_step(0, &attacks, false);
        assert_eq!(life - g.players[1].life, dealt);
    }
}

/// CR 514.2: marked damage and "until end of turn" effects end at the same time, so a creature
/// a pump kept alive doesn't die at the cleanup.
#[test]
fn damage_and_pumps_wear_off_together() {
    let d = prep(&[beast("Ape", "", "3")]);
    let mut g = game(&[&d, &d]);
    let ape = put(&mut g, 0, 0);
    let i = at(&g, ape);
    (g.perms[i].temp_p, g.perms[i].temp_t, g.perms[i].damage) = (4, 4, 6);
    g.sba();
    g.cleanup(0);
    g.sba();
    assert_eq!((perm(&g, ape).t, perm(&g, ape).damage), (3, 0));
}

/// CR 108.3, 603.3a, 603.10a, 111.7: a stolen creature goes to its owner's graveyard and its
/// "dies" ability is its last controller's; a token that leaves goes nowhere.
#[test]
fn who_gets_what_leaves() {
    let d = prep(&[
        beast("Ape", "When this creature dies, you gain 5 life.", "3"),
        card("Unsummon", "{U}", "Sorcery", "Return target creature to its owner's hand.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let ape = put(&mut g, 0, 0);
    let i = at(&g, ape);
    g.gain_control(i, 1, ControlEnds::Never);
    let life = [0, 1].map(|p| g.players[p].life);
    let i = at(&g, ape);
    g.destroy(i);
    g.run_pending();
    assert_eq!([0, 1].map(|p| g.players[p].graveyard.len()), [1, 0]);
    assert_eq!([0, 1].map(|p| g.players[p].life - life[p]), [0, 5]);
    // Stolen, then returned to a hand: the owner's.
    let ape = put(&mut g, 1, 0);
    let i = at(&g, ape);
    g.gain_control(i, 0, ControlEnds::Never);
    g.active = 1;
    g.players[0].hand.clear();
    cast(&mut g, 1, 1);
    assert_eq!([0, 1].map(|p| g.players[p].hand.len()), [0, 1]);
    // A token: no hand gets it.
    let tok = token(&mut g, 0, 2);
    g.players[1].hand.clear();
    cast(&mut g, 1, 1);
    assert!(g.idx(tok).is_none());
    assert_eq!([0, 1].map(|p| g.players[p].hand.len()), [0, 0]);
}

/// CR 903.10a, 903.3: 21 combat damage from the same commander loses the game, whoever
/// controls it; other damage from it, and damage from a copy of it, doesn't count.
#[test]
fn commander_damage_is_the_cards_own() {
    let d = prep(&[
        beast("Titan", "", "7"),
        card("Twin", "{U}", "Sorcery", "Create a token that's a copy of target creature you control.", None),
    ]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    for p in 0..3 {
        g.players[p].life = 500;
    }
    let titan = put(&mut g, 0, 0);
    let i = at(&g, titan);
    g.perms[i].commander = 1;
    cast(&mut g, 0, 1);
    let twin = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    let swing = |g: &mut Game, who: u32, by: usize, d: usize| {
        g.active = by;
        g.damage_step(by, &attack_on(&[who], d), false);
        g.sba();
    };
    for _ in 0..4 {
        swing(&mut g, twin, 0, 2);
    }
    assert!(g.players[2].alive, "the copy isn't a commander");
    swing(&mut g, titan, 0, 2);
    swing(&mut g, titan, 0, 2);
    let i = at(&g, titan);
    g.damage_player(0, 2, 7, 0, false);
    assert!(g.players[2].alive, "14 in combat");
    // Player 1 steals it for the last 7.
    g.gain_control(i, 1, ControlEnds::Never);
    swing(&mut g, titan, 1, 2);
    assert!(!g.players[2].alive);
    // Its owner can lose to it too.
    for _ in 0..3 {
        swing(&mut g, titan, 1, 0);
    }
    assert!(!g.players[0].alive);
}

/// CR 712.18, 701.27: a permanent that transforms is the same object: its counters, damage and
/// attachments stay, and it isn't summoning sick again.
#[test]
fn transforming_keeps_everything_on_it() {
    let db = db();
    let d = prep(&[
        db.get("Jennifer Walters").unwrap().clone(),
        card("Sword", "{1}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {1}", None),
        Card::basic_land("Forest", 'G'),
        Card::basic_land("Plains", 'W'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'G');
    lands(&mut g, 0, 4, 'W');
    let jen = put(&mut g, 0, 0);
    let sword = put(&mut g, 0, 1);
    let i = at(&g, sword);
    g.attach_to(i, jen);
    let i = at(&g, jen);
    (g.perms[i].counters, g.perms[i].damage) = (1, 1);
    let k = ability_of(&g, jen, |a| a.text.contains("transform"));
    assert!(g.activate(0, jen, k));
    g.recalc();
    let x = perm(&g, jen);
    assert!(x.transformed && !x.sick);
    assert_eq!((x.p, x.t, x.counters, x.damage), (9, 7, 1, 1));
    assert_eq!(perm(&g, sword).attached, Some(jen));
}

/// CR 209.1, 606.3, 606.6: a planeswalker starts with its printed loyalty, uses one loyalty
/// ability a turn, and no minus it doesn't have the loyalty for.
#[test]
fn loyalty_abilities_once_each_turn() {
    let db = db();
    let d = prep(&[db.get("Ajani, Caller of the Pride").unwrap().clone(), beast("Ape", "", "3")]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 1);
    let a = put(&mut g, 0, 0);
    assert_eq!(perm(&g, a).loyalty, 4);
    let k = |g: &Game, n: i8| ability_of(g, a, |x| x.trig == Trig::Loyalty(n));
    let (plus, minus, last) = (k(&g, 1), k(&g, -3), k(&g, -8));
    let can = |g: &Game, k: usize| g.activation_cost(0, at(g, a), k).is_some();
    assert_eq!([plus, minus, last].map(|k| can(&g, k)), [true, true, false]);
    assert!(g.activate(0, a, plus));
    assert_eq!(perm(&g, a).loyalty, 5);
    assert!(!can(&g, plus) && !can(&g, minus));
}

/// CR 209.1: the printed loyalty is in the card data for every planeswalker of the pool. (The
/// Theorist, Jace Beleren: 3 for four mana.)
#[test]
fn every_planeswalker_has_its_printed_loyalty() {
    let db = db();
    let walkers: Vec<&Card> = db.cards.iter().filter(|c| c.type_line.contains("Planeswalker")).collect();
    assert!(walkers.len() >= 13);
    for c in walkers {
        let printed = c.loyalty.as_deref().and_then(|v| v.parse().ok());
        assert_eq!(Some(compile(c).loyalty), printed, "{}", c.name);
    }
    assert_eq!(compile(db.get("The Theorist, Jace Beleren").unwrap()).loyalty, 3);
}

/// CR 121.2, 121.4, 704.5b: cards are drawn one at a time ("whenever you draw a card" for each),
/// and drawing more than the library holds draws them all and then loses.
#[test]
fn cards_are_drawn_one_at_a_time() {
    let d = prep(&[
        card("Muse", "{U}", "Enchantment", "Whenever you draw a card, you gain 1 life.", None),
        beast("Ape", "", "3"),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.players[0].hand.clear();
    g.players[0].library = vec![1; 3].into();
    let life = g.players[0].life;
    g.draw(0, 2);
    g.run_pending();
    g.sba();
    assert_eq!((g.players[0].life - life, g.players[0].alive), (2, true));
    g.draw(0, 2);
    g.run_pending();
    assert_eq!(g.players[0].hand.len(), 3);
    g.sba();
    assert!(!g.players[0].alive);
}

/// CR 614.12, 614.1c: "enters tapped" and "enters with counters" apply as it enters: no trigger
/// sees it without them.
#[test]
fn as_it_enters() {
    let d = prep(&[
        beast("Hydra", "This creature enters tapped.\nThis creature enters with three +1/+1 counters on it.", "0"),
        card("Host", "{W}", "Enchantment", "Whenever a creature you control enters, if it has power 3 or greater, draw a card.", None),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 1);
    let hydra = put(&mut g, 0, 0);
    let x = perm(&g, hydra);
    assert_eq!((x.tapped, x.p, x.t), (true, 3, 3), "a 0/0 that lives");
}

/// CR 615.1, 702.15, 510.2: prevented damage isn't dealt: no lifelink, no "dealt damage"
/// trigger, no commander damage.
#[test]
fn prevented_damage_does_nothing() {
    let d = prep(&[
        beast("Vamp", "Lifelink\nWhenever this creature deals combat damage to a player, draw a card.", "5"),
        card("Fog", "{G}", "Instant", "Prevent all combat damage that would be dealt this turn.", None),
    ]);
    for fog in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.players[0].hand.clear();
        g.players[0].library = vec![0; 5].into();
        let vamp = put(&mut g, 0, 0);
        let i = at(&g, vamp);
        g.perms[i].commander = 1;
        if fog {
            cast(&mut g, 1, 1);
            assert!(g.fog);
        }
        let life = [0, 1].map(|p| g.players[p].life);
        g.players[1].hand.clear();
        g.combat(0);
        g.run_pending();
        let n = 5 * !fog as i32;
        assert_eq!([g.players[0].life - life[0], life[1] - g.players[1].life], [n, n], "{fog}");
        assert_eq!(g.players[0].hand.len(), !fog as usize);
        assert_eq!(g.players[1].cmd_damage[0][1], n);
    }
}

/// CR 714/715.3, 715.4: a Saga's chapters come one a turn, each once, and it is sacrificed after
/// the last has resolved.
#[test]
fn a_saga_tells_its_chapters_in_order() {
    let d = prep(&[
        card(
            "Tale",
            "{1}{W}",
            "Enchantment — Saga",
            "(As this Saga enters and after your draw step, add a lore counter. Sacrifice after III.)\nI — You gain 1 life.\nII — You gain 10 life.\nIII — You gain 100 life.",
            None,
        ),
        Card::basic_land("Plains", 'W'),
    ]);
    let mut g = game(&[&d, &d]);
    for p in 0..2 {
        g.players[p].library = vec![1; 20].into();
        g.players[p].hand.clear();
    }
    let life = g.players[0].life;
    let tale = put(&mut g, 0, 0);
    let mut seen = vec![g.players[0].life - life];
    for who in [1, 0, 1, 0] {
        g.take_turn(who, false);
        seen.push(g.players[0].life - life);
    }
    assert_eq!(seen, [1, 1, 11, 11, 111]);
    assert!(g.idx(tale).is_none() && g.players[0].graveyard.contains(&0));
}

/// CR 500.7: an extra turn comes right after this one, and the turn order goes on from there.
#[test]
fn an_extra_turn_is_taken_next() {
    let db = db();
    let d = prep(&[
        db.get("Kang the Conqueror").unwrap().clone(),
        card("Clock", "{W}", "Enchantment", "At the beginning of your upkeep, you gain 1 life.", None),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    for p in 0..2 {
        g.players[p].library = vec![2; 20].into();
        g.players[p].hand.clear();
    }
    put(&mut g, 0, 1);
    g.active = 0;
    let kang = put(&mut g, 0, 0);
    fire(&mut g, kang, ability(&d, 0, "extra turn"));
    assert_eq!(g.players[0].extra_turns, 1);
    let life = g.players[0].life;
    g.take_turns(0, false);
    assert_eq!((g.players[0].life - life, g.players[0].extra_turns), (2, 0));
    g.take_turns(0, false);
    assert_eq!(g.players[0].life - life, 3);
}

/// CR 701.9, 701.8: "discard two cards" with one card discards it; each card discarded triggers.
/// CR 101.3: a player does as much as possible.
#[test]
fn as_much_as_possible() {
    let d = prep(&[
        card("Rot", "{B}", "Sorcery", "Target opponent discards two cards.", None),
        card("Edict", "{B}", "Sorcery", "Each opponent sacrifices two creatures.", None),
        card("Grudge", "{B}", "Enchantment", "Whenever an opponent discards a card, you gain 1 life.", None),
        beast("Ape", "", "3"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 2);
    let life = g.players[0].life;
    g.players[1].hand = vec![3; 3];
    cast(&mut g, 0, 0);
    assert_eq!((g.players[1].hand.len(), g.players[0].life - life), (1, 2));
    cast(&mut g, 0, 0);
    assert_eq!((g.players[1].hand.len(), g.players[0].life - life), (0, 3));
    put(&mut g, 1, 3);
    cast(&mut g, 0, 1);
    assert!(!g.perms.iter().any(|x| x.ctrl == 1));
}

/// CR 613.4, 613.7: power and toughness: the set value, then counters and "gets +N/+N", whatever
/// their order; losing all abilities doesn't undo another permanent's bonus.
#[test]
fn power_and_toughness_in_layers() {
    let d = prep(&[
        beast("Ape", "Flying", "3"),
        card("Shrink", "{U}", "Sorcery", "Target creature has base power and toughness 1/1 until end of turn.", None),
        card("Banner", "{W}", "Enchantment", "Creatures you control get +1/+1.", None),
        card("Frog", "{U}", "Enchantment — Aura", "Enchant creature\nEnchanted creature loses all abilities and has base power and toughness 1/1.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let ape = put(&mut g, 0, 0);
    let i = at(&g, ape);
    (g.perms[i].counters, g.perms[i].temp_p) = (2, 4);
    put(&mut g, 0, 2);
    assert_eq!((perm(&g, ape).p, perm(&g, ape).t), (10, 6));
    cast(&mut g, 1, 1);
    assert_eq!((perm(&g, ape).p, perm(&g, ape).t), (8, 4));
    g.cleanup(1);
    g.recalc();
    let frog = g.enter_card(1, 3, 1, false).unwrap();
    g.attach_to(frog, ape);
    g.recalc();
    let x = perm(&g, ape);
    assert_eq!((x.p, x.t, x.has(FLYING)), (4, 4, false), "1/1, two counters, the Banner");
}

/// CR 616.1, 616.1f: when several replacement effects would change one event, the player it
/// happens to (or the affected permanent's controller) picks the order: counters on our creature
/// grow before they double, damage to an opponent doubles before it grows.
#[test]
fn the_affected_player_orders_replacements() {
    let db = db();
    let real = |n: &str| db.get(n).unwrap_or_else(|| panic!("{n}")).clone();
    let d = prep(&[
        beast("Ape", "", "3"),
        real("Doubling Season"),
        real("Yoshimaru, Beloved Companion"),
        real("Twinflame Tyrant"),
        real("Tomik, Izzet Sparkmage"),
        card("Grow", "{G}", "Sorcery", "Put a +1/+1 counter on target creature you control.", None),
        card("Ping", "{R}", "Sorcery", "Ping deals 2 damage to each opponent.", None),
    ]);
    for (with, counters, damage) in
        [(vec![], 1, 2), (vec![1], 2, 2), (vec![2], 2, 2), (vec![1, 2], 4, 2), (vec![3], 1, 4), (vec![4], 1, 3), (vec![4, 3], 1, 5)]
    {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ape = put(&mut g, 0, 0);
        for &c in &with {
            put(&mut g, 0, c);
        }
        let i = at(&g, ape);
        g.perms[i].temp_p = 50; // the best one to grow
        g.recalc();
        cast(&mut g, 0, 5);
        let got: i32 = g.perms.iter().map(|x| x.counters as i32).sum();
        assert_eq!(got, counters, "counters with {with:?}");
        let life = g.players[1].life;
        cast(&mut g, 0, 6);
        assert_eq!(life - g.players[1].life, damage, "damage with {with:?}");
    }
}

/// CR 111.1, 614.16, 616.1: every token doubler applies, and the doubled tokens may be replaced by
/// others.
#[test]
fn token_replacements_multiply() {
    let db = db();
    let real = |n: &str| db.get(n).unwrap_or_else(|| panic!("{n}")).clone();
    let d = prep(&[
        real("Doubling Season"),
        real("Bard, King of Dale"),
        real("Draconic Visitor"),
        card("Hoard", "{R}", "Sorcery", "Create a Treasure token.", None),
        card("Muster", "{R}", "Sorcery", "Create two 1/1 red Goblin creature tokens.", None),
    ]);
    for (with, treasures, dragons, goblins) in
        [(vec![], 1, 0, 2), (vec![0], 2, 0, 4), (vec![0, 1], 4, 0, 8), (vec![2], 0, 1, 2), (vec![0, 1, 2], 0, 4, 8)]
    {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for &c in &with {
            put(&mut g, 0, c);
        }
        cast(&mut g, 0, 3);
        let count = |g: &Game, p: i16| g.perms.iter().filter(|x| x.is_token() && x.is(T_CREATURE) && x.p == p).count();
        let all = g.perms.iter().filter(|x| x.is_token()).count();
        assert_eq!((all - count(&g, 5), count(&g, 5)), (treasures, dragons), "{with:?}");
        cast(&mut g, 0, 4);
        assert_eq!(count(&g, 1), goblins, "{with:?}");
    }
}

/// CR 614.6, 700.4: a creature exiled instead of dying never died; the commander's owner may still
/// put it into the command zone (CR 903.9a).
#[test]
fn exiled_instead_is_not_dying() {
    let db = db();
    let real = |n: &str| db.get(n).unwrap_or_else(|| panic!("{n}")).clone();
    let d = prep(&[
        beast("Martyr", "When this creature dies, you gain 5 life.", "3"),
        real("Garruk, Veiled Butcher"),
        real("Darksteel Colossus"),
    ]);
    for garruk in [false, true] {
        let mut g = game(&[&d, &d]);
        if garruk {
            put(&mut g, 1, 1);
        }
        let x = put(&mut g, 0, 0);
        let life = g.players[0].life;
        let i = at(&g, x);
        g.destroy(i);
        g.run_pending();
        assert_eq!(g.players[0].life - life, 5 * !garruk as i32);
        assert_eq!(g.players[0].graveyard.len(), !garruk as usize);
        // Darksteel Colossus: its controller may choose the library (CR 616.1).
        let mut g = game(&[&d, &d]);
        if garruk {
            put(&mut g, 1, 1);
        }
        g.players[0].library.clear();
        let x = put(&mut g, 0, 2);
        let i = at(&g, x);
        g.sacrifice(i);
        g.run_pending();
        assert_eq!(g.players[0].library, [2], "garruk {garruk}");
    }
}

/// CR 114.1, 114.4, 800.4a: an emblem outlives the planeswalker that made it, works for its
/// owner only, and leaves the game with them.
#[test]
fn emblems() {
    let db = db();
    let d = prep(&[beast("Ape", "", "3"), db.get("Ajani Resolute").unwrap().clone()]);
    let mut g = game(&[&d, &d, &d]);
    let mine = put(&mut g, 0, 0);
    let theirs = put(&mut g, 1, 0);
    let ajani = put(&mut g, 0, 1);
    let k = ability_of(&g, ajani, |a| a.text.contains("emblem"));
    fire(&mut g, ajani, k);
    g.run_pending();
    let i = at(&g, ajani);
    g.destroy(i);
    g.recalc();
    assert_eq!((perm(&g, mine).p, perm(&g, theirs).p), (5, 3));
    let later = put(&mut g, 0, 0);
    assert_eq!(perm(&g, later).t, 5);
}

/// CR 305.2, 305.2b, 505.6b: additional land plays add up; a land put onto the battlefield
/// isn't played.
#[test]
fn land_plays_add_up() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        db.get("Loot, Exuberant Explorer").unwrap().clone(),
        db.get("Way of the Paradox").unwrap().clone(),
    ]);
    for (loots, want) in [(0, 1), (1, 2)] {
        let mut g = game(&[&d, &d]);
        for p in 0..2 {
            g.players[p].library = vec![0; 20].into();
            g.players[p].hand.clear();
        }
        for _ in 0..loots {
            put(&mut g, 0, 1);
        }
        g.players[0].hand = vec![0; 4];
        g.take_turn(0, false);
        let n = g.perms.iter().filter(|x| x.ctrl == 0 && x.is(T_LAND)).count();
        assert_eq!(n, want);
    }
}

/// CR 103.8a, 103.8c: only in a two-player game does the first player skip the first draw.
#[test]
fn the_first_draw() {
    let d = prep(&[Card::basic_land("Forest", 'G')]);
    for n in [2, 3] {
        let mut g = game(&vec![&d; n]);
        g.players[0].library = vec![0; 10].into();
        g.players[0].hand.clear();
        g.take_turn(0, skips_first_draw(n, 1, 0));
        assert_eq!(10 - g.players[0].library.len(), (n > 2) as usize, "{n} players");
    }
}

/// CR 603.10a: creatures that die together see each other die, and those that leave the
/// battlefield some other way don't.
#[test]
fn creatures_that_die_together_see_each_other() {
    let d = prep(&[
        beast("Mourner", "Whenever another creature dies, you gain 1 life.", "3"),
        card("Doom", "{B}", "Sorcery", "Destroy all creatures.", None),
        card("Rift", "{U}", "Sorcery", "Return all creatures to their owners' hands.", None),
    ]);
    for (spell, gained) in [(1, 6), (2, 0)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        for p in [0, 0, 1] {
            put(&mut g, p, 0);
        }
        let life = [0, 1].map(|p| g.players[p].life);
        cast(&mut g, 0, spell);
        assert!(g.perms.is_empty());
        let got: i32 = (0..2).map(|p| g.players[p].life - life[p]).sum();
        assert_eq!(got, gained);
    }
}

/// CR 704.5f, 704.5g, 702.12b: indestructible saves from lethal damage, not from 0 toughness.
#[test]
fn small_creatures_die() {
    let d = prep(&[
        beast("Golem", "Indestructible", "2"),
        card("Wither", "{B}", "Sorcery", "Target creature gets -2/-2 until end of turn.", None),
        card("Blast", "{R}", "Sorcery", "Blast deals 5 damage to target creature.", None),
    ]);
    for (spell, lives) in [(1, false), (2, true)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let x = put(&mut g, 1, 0);
        cast(&mut g, 0, spell);
        assert_eq!(g.idx(x).is_some(), lives);
    }
}

/// CR 506.4, 510.1c: a creature whose controller changes leaves combat; CR 301.5d: Equipment
/// stays attached to a stolen creature, and still belongs to its own controller.
#[test]
fn control_changes_in_combat_and_with_equipment() {
    let d = prep(&[
        beast("Ape", "", "3"),
        card("Axe", "{1}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {1}", None),
        card("Steal", "{R}", "Sorcery", "Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ape = put(&mut g, 1, 0);
    let axe = put(&mut g, 1, 1);
    let a = at(&g, axe);
    g.attach_to(a, ape);
    let i = at(&g, ape);
    (g.perms[i].attacking, g.perms[i].tapped) = (true, true);
    g.recalc();
    cast(&mut g, 0, 2);
    let x = perm(&g, ape);
    assert_eq!((x.ctrl, x.attacking, x.tapped, x.p), (0, false, false, 5));
    assert_eq!(perm(&g, axe).ctrl, 1);
    g.cleanup(0);
    g.recalc();
    assert_eq!((perm(&g, ape).ctrl, perm(&g, ape).p), (1, 5));
}

/// CR 704.5m, 704.5n: when what they are attached to is gone, an Aura goes to its owner's
/// graveyard and an Equipment stays, attached to nothing.
#[test]
fn auras_fall_off_and_equipment_stays() {
    let d = prep(&[
        beast("Ape", "", "3"),
        card("Rage", "{R}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets +2/+2.", None),
        card("Axe", "{1}", "Artifact — Equipment", "Equipped creature gets +2/+0.\nEquip {1}", None),
    ]);
    let mut g = game(&[&d, &d]);
    let ape = put(&mut g, 0, 0);
    let [aura, axe] = [1, 2].map(|c| {
        let i = g.enter_card(0, c, 0, false).unwrap();
        g.attach_to(i, ape);
        g.perms[i].id
    });
    g.recalc();
    assert_eq!((perm(&g, ape).p, perm(&g, ape).t), (7, 5));
    let i = at(&g, ape);
    g.leave(i, Zone::Hand, false);
    g.sba();
    assert!(g.idx(aura).is_none() && g.players[0].graveyard == [1]);
    assert_eq!(perm(&g, axe).attached, None);
}

/// CR 101.2: "can't" wins over "may": life that can't be gained, a creature that must attack
/// but can't.
#[test]
fn cant_beats_can() {
    let d = prep(&[
        card("Drought", "{B}", "Enchantment", "Players can't gain life.", None),
        beast("Cleric", "Lifelink\nWhenever you gain life, draw a card.", "3"),
        card("Balm", "{W}", "Sorcery", "You gain 5 life.", None),
        beast("Berserker", "Defender\nThis creature attacks each combat if able.", "3"),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 5].into();
    put(&mut g, 1, 0);
    put(&mut g, 0, 1);
    let zerk = put(&mut g, 0, 3);
    let life = g.players[0].life;
    cast(&mut g, 0, 2);
    g.combat(0);
    g.run_pending();
    assert_eq!((g.players[0].life, g.players[0].library.len()), (life, 5));
    assert!(!perm(&g, zerk).tapped, "a defender stays home");
}

/// CR 903.10a: 21 combat damage from one commander; noncombat damage from it doesn't count.
/// CR 704.6c.
#[test]
fn only_combat_damage_counts_for_commanders() {
    let d = prep(&[beast("Boss", "When this creature enters, it deals 25 damage to each opponent.", "3")]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[1].life = 60;
    g.players[0].command = vec![(0, 1)];
    assert!(g.cast(0, Src::Command(0), CastOpts { free: true, ..Default::default() }));
    g.run_pending();
    g.sba();
    assert!(g.players[1].alive);
    assert_eq!((g.players[1].life, g.players[1].cmd_damage[0][1]), (35, 0));
}

/// A table where Gandalf's Adventure is all player 0 can pay for ({1}{R}; he costs three),
/// `from` the command zone or exile (where the card is player `owner`'s).
fn gandalf_table<'a>(d: &'a Prepared, command: bool, owner: u8) -> Game<'a> {
    let mut g = game(&[d, d]);
    g.active = 0;
    g.players[0].hand.clear();
    g.players[0].library = vec![1; 5].into();
    lands(&mut g, 0, 2, 'R');
    if command {
        g.players[0].command = vec![(0, 1)];
    } else {
        g.players[owner as usize].exile = vec![0];
        g.players[0].playable.push(state::Playable {
            card: (owner, 0),
            until: (99, 0),
            own_turn: false,
            pay_life: false,
            needs_type: None,
            free: false,
            needs_src: None,
        });
    }
    g
}

fn gandalf_deck() -> Prepared {
    prep(&[db().get("Gandalf, Goblins' Bane").unwrap().clone(), Card::basic_land("Mountain", 'R')])
}

/// CR 716.3d: the Adventure of a commander in the command zone, or of one's own card played
/// from exile, is offered to the player at the table and cast by a bot.
#[test]
fn an_adventure_is_offered_from_the_command_zone_and_exile() {
    let d = gandalf_deck();
    for command in [true, false] {
        let mut g = gandalf_table(&d, command, 0);
        ai::main_phase(&mut g, 0, false);
        assert_eq!(g.players[0].adventure, [0], "the bot, command zone: {command}");
        let mut g = gandalf_table(&d, command, 0);
        let asks = human_tests::human(&mut g, |_, _| human::Answer::Pass);
        g.human_main(0, false);
        let from = if command { "from the command zone" } else { "from exile" };
        let offered = asks.borrow().iter().any(|a| match a {
            human::Ask::Act { actions, .. } => {
                actions.iter().any(|o| o.label.contains("Flameshape") && o.label.contains(from))
            }
            _ => false,
        });
        assert!(offered, "{from}: {:#?}", asks.borrow());
    }
}

/// Only one's own card has the choice here: an opponent's is cast as its front face.
#[test]
fn an_opponents_card_is_cast_as_its_front_face() {
    let d = gandalf_deck();
    let side = CastOpts { back: true, ..Default::default() };
    for owner in [0, 1] {
        let g = gandalf_table(&d, false, owner);
        assert_eq!(g.spell_card(0, Src::Exile(0), side), Some((0, owner == 0)));
    }
}

/// CR 903.9a: a commander exiled on its Adventure may go to the command zone instead; then it
/// isn't on the Adventure any more.
#[test]
fn a_commander_may_go_home_from_its_adventure() {
    let d = gandalf_deck();
    let side = CastOpts { back: true, ..Default::default() };
    for home in [true, false] {
        let mut g = gandalf_table(&d, true, 0);
        human_tests::human(&mut g, move |ask, _| match ask {
            human::Ask::YesNo { prompt, .. } if prompt.contains("command zone") => human::Answer::Yes(home),
            _ => human::Answer::Auto,
        });
        assert!(g.cast(0, Src::Command(0), side));
        g.sba();
        let pl = &g.players[0];
        assert_eq!((pl.command.len(), pl.adventure.len()), (home as usize, !home as usize));
    }
}

/// CR 120.10: excess damage to a creature that is also a planeswalker is the greater of what is
/// beyond its toughness and beyond its loyalty.
#[test]
fn excess_damage_to_a_creature_planeswalker() {
    let d = prep(&[
        db().get("Ajani, Caller of the Pride").unwrap().clone(),
        card("Blast", "{R}", "Sorcery", "Blast deals 6 damage to target creature or planeswalker.", None),
    ]);
    for (loyalty, toughness, excess) in [(4, 5, 2), (5, 2, 4), (4, 9, 2)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let ajani = put(&mut g, 1, 0);
        let i = at(&g, ajani);
        let x = &mut g.perms[i];
        (x.loyalty, x.temp_creature, x.temp_base) = (loyalty, true, Some((5, toughness)));
        g.recalc();
        cast(&mut g, 0, 1);
        assert_eq!(g.last_excess, excess, "loyalty {loyalty}, toughness {toughness}");
    }
}

/// CR 616.1, 111.7, 614.12: Darksteel Colossus's replacement is its controller's to choose, so
/// one that is stolen is exiled if it can be; one that has lost its abilities goes to
/// the graveyard. Only that one dies: a token copy, shuffled away too, doesn't.
#[test]
fn who_shuffles_a_colossus_away() {
    let db = db();
    let real = |n: &str| db.get(n).unwrap_or_else(|| panic!("{n}")).clone();
    let d = prep(&[
        real("Darksteel Colossus"),
        card("Dirge", "{B}", "Enchantment", "Whenever a creature dies, you gain 1 life.", None),
    ]);
    // Where player 0's Colossus goes: library, graveyard, exile; and whether it died.
    let ends = |setup: &dyn Fn(&mut Game, usize)| {
        let mut g = game(&[&d, &d, &d]);
        for p in 0..3 {
            g.players[p].library.clear();
        }
        put(&mut g, 2, 1);
        let life = g.players[2].life;
        let id = put(&mut g, 0, 0);
        let i = at(&g, id);
        setup(&mut g, i);
        let i = at(&g, id);
        g.sacrifice(i);
        g.run_pending();
        g.sba();
        let pl = &g.players[0];
        (pl.library.len(), pl.graveyard.len(), pl.exile.len(), g.players[2].life > life)
    };
    assert_eq!(ends(&|_, _| ()), (1, 0, 0, false));
    assert_eq!(ends(&|g, i| g.perms[i].finality = true), (1, 0, 0, false));
    assert_eq!(ends(&|g, i| g.gain_control(i, 1, ControlEnds::Never)), (1, 0, 0, false));
    let stolen = |g: &mut Game, i: usize| {
        g.gain_control(i, 1, ControlEnds::Never);
        g.perms[i].finality = true;
    };
    assert_eq!(ends(&stolen), (0, 0, 1, false));
    assert_eq!(ends(&|g, i| g.perms[i].tok = Tok::Other), (0, 0, 0, false));
    assert_eq!(ends(&|g, i| g.perms[i].no_abilities = true), (0, 1, 0, true));
}

/// The same from anywhere else (CR 614.1a): surveil, a countered spell, the pile put into the
/// graveyard, whatever Rest in Peace says.
#[test]
fn a_colossus_never_reaches_the_graveyard() {
    let db = db();
    let real = |n: &str| db.get(n).unwrap_or_else(|| panic!("{n}")).clone();
    let d = prep(&[
        real("Darksteel Colossus"),
        card("Peace", "{1}{W}", "Enchantment", "If a card or token would be put into a graveyard from anywhere, exile it instead.", None),
        real("Riddles in the Dark"),
        Card::basic_land("Island", 'U'),
    ]);
    for peace in [false, true] {
        let table = || {
            let mut g = game(&[&d, &d]);
            g.active = 0;
            g.players[0].hand.clear();
            g.players[0].library.clear();
            if peace {
                put(&mut g, 1, 1);
            }
            g
        };
        let gone = |g: &Game| g.players[0].graveyard.contains(&0) || g.players[0].exile.contains(&0);
        // It costs eleven, with no lands: a bot's surveil sends it away.
        let mut g = table();
        g.players[0].library = vec![0].into();
        ai::scry(&mut g, 0, 1, true);
        assert_eq!((g.players[0].library[..].to_vec(), gone(&g)), (vec![0], false), "surveil, {peace}");
        let mut g = table();
        g.spell_to_graveyard(0, 0);
        assert_eq!((g.players[0].library[..].to_vec(), gone(&g)), (vec![0], false), "spell, {peace}");
        // Four of them in two piles: some in hand, the others back in the library.
        let mut g = table();
        g.players[0].library = vec![0; 4].into();
        cast(&mut g, 0, 2);
        let (hand, library) = (g.players[0].hand.len(), g.players[0].library.len());
        assert!(library > 0 && hand + library == 4 && !gone(&g), "piles, {peace}: {hand} {library}");
    }
}

/// CR 702.16b, 601.2c: our own Progenitus can't be chosen for "target creature you control
/// fights" or "deals damage": another creature is, or nobody.
#[test]
fn an_untargetable_creature_of_ours_doesnt_fight() {
    let db = db();
    let spells = [
        "Target creature you control fights target creature you don't control.",
        "Target creature you control deals damage equal to its power to target creature you don't control.",
    ];
    for text in spells {
        let d = prep(&[
            db.get("Progenitus").unwrap().clone(),
            card("Clash", "{G}", "Sorcery", text, None),
            beast("Ape", "", "4"),
            beast("Ox", "", "3"),
        ]);
        for helper in [true, false] {
            let mut g = game(&[&d, &d]);
            g.active = 0;
            let progenitus = put(&mut g, 0, 0);
            let ape = helper.then(|| put(&mut g, 0, 2));
            let ox = put(&mut g, 1, 3);
            g.players[0].hand = vec![1];
            let ok = g.cast(0, Src::Hand(0), CastOpts { free: true, ..Default::default() });
            g.run_pending();
            g.sba();
            assert_eq!((ok, g.idx(ox).is_none()), (helper, helper), "{text}");
            assert_eq!(perm(&g, progenitus).damage, 0);
            if let Some(ape) = ape {
                assert_eq!(perm(&g, ape).damage, if text.contains("fights") { 3 } else { 0 });
            }
        }
    }
}

/// CR 116.1, 716.3d: an instant Adventure gives its player something to do at instant speed
/// from the hand, the command zone and exile (their own card only), so no stop is skipped.
#[test]
fn an_instant_adventure_keeps_priority_stops_in_every_zone() {
    let d = prep(&[
        db().get("Velvetwing Butterflies").unwrap().clone(),
        Card::basic_land("Plains", 'W'),
        beast("Ape", "", "3"),
        Card::basic_land("Mountain", 'R'),
    ]);
    let side = CastOpts { back: true, ..Default::default() };
    for (zone, there) in [("none", false), ("hand", true), ("command", true), ("exile", true), ("theirs", false)] {
        let mut g = if zone == "command" || zone == "exile" || zone == "theirs" {
            gandalf_table(&d, zone == "command", (zone == "theirs") as u8)
        } else {
            game(&[&d, &d])
        };
        if zone == "hand" {
            g.players[0].hand = vec![0];
        }
        g.active = 1;
        g.ext.step = priority::Step::Upkeep;
        assert_eq!(g.may_respond(0), there, "{zone}");
        let src = match zone {
            "hand" => Src::Hand(0),
            "command" => Src::Command(0),
            _ => Src::Exile(0),
        };
        if there {
            lands(&mut g, 0, 2, 'W');
            put(&mut g, 1, 2);
            assert!(g.cast(0, src, side), "{zone}");
        }
    }
}
