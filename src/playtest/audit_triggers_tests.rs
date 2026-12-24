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
    let plain = g.make_token(0, 1, 1, 0, vec!["spirit".into()]).unwrap();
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

/// Stack step S3a: a board for the announced-target tests. Player 0 holds Murder ("destroy
/// target creature") with `lands` Swamps; player 1 has a Bear with `bear_text` and, with
/// `alarm`, an enchantment that makes a 4/4 whenever an opponent casts a spell.
fn murder_game(
    bear_text: &str,
    alarm: bool,
    swamps: usize,
) -> (Game<'static>, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Murder", "{1}{B}{B}", "Instant", "Destroy target creature.", None),
        card("Bear", "{1}{G}", "Creature — Bear", bear_text, Some(("2", "2"))),
        card(
            "Alarm",
            "{1}{G}",
            "Enchantment",
            "Whenever an opponent casts a spell, create a 4/4 green Beast creature token.",
            None,
        ),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, swamps, 'B');
    let bear = put(&mut g, 1, 2);
    if alarm {
        put(&mut g, 1, 3);
    }
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, bear)
}

/// CR 601.2c: the target is chosen as the spell is cast. A better target that appears
/// while the spell is on the stack (the Alarm's 4/4, made by its cast trigger) is not the
/// one destroyed.
#[test]
fn a_spell_keeps_the_target_chosen_as_it_was_cast() {
    let (mut g, bear) = murder_game("", true, 3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_none(), "the Bear, chosen on announcement, is destroyed");
    assert!(g.perms.iter().any(|x| x.ctrl == 1 && x.p == 4), "the 4/4 made in response lives");
    let log = g.log.take().unwrap();
    let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap();
    assert!(at("destroy targets Bear") < at("resolves Alarm"), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.spell_targets.is_none() && g.ext.stored_targets.is_none());
}

/// CR 608.2b: a target that is illegal when the spell resolves is not affected; with its
/// only target illegal the spell does nothing and goes to the graveyard. Here the Bear
/// gains hexproof from its own "becomes the target" trigger, which resolves above the spell.
#[test]
fn a_spell_whose_announced_target_became_illegal_does_nothing() {
    let text = "Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.";
    let (mut g, bear) = murder_game(text, false, 3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_some(), "hexproof in response: the Bear is no legal target");
    assert_eq!(g.players[0].graveyard, vec![1], "the spell still left the stack");
    assert!(g.log.take().unwrap().iter().any(|l| l.contains("it doesn't resolve")));
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none());
}

/// Ward triggers when the permanent becomes the target (CR 702.21a), so it is paid as the
/// spell is cast, and the warded permanent is still a legal target on resolution although
/// the caster could not pay again.
#[test]
fn ward_is_paid_when_the_target_is_announced() {
    let (mut g, bear) = murder_game("Ward {2}", false, 5);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_none(), "ward paid, the Bear is destroyed");
    let log = g.log.take().unwrap();
    let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap();
    assert!(at("pays the ward") < at("resolves Murder"), "{log:#?}");
    assert!(g.perms.iter().filter(|x| x.ctrl == 0).all(|x| x.tapped), "3 for Murder, 2 for ward");
}

/// Which spells choose on announcement: one "destroy target", "exile target" or "deals N
/// damage to (any) target" effect, also with the target's namesakes destroyed along with it
/// (Maelstrom Pulse); not a wipe, and not a permanent spell for its own trigger's target.
#[test]
fn only_plain_destroy_exile_and_damage_spells_are_announced_so_far() {
    let d = prep(&[
        card("Murder", "{1}{B}{B}", "Instant", "Destroy target creature.", None),
        card("Journey", "{1}{W}", "Instant", "Exile target creature.", None),
        card("Wrath", "{2}{W}{W}", "Sorcery", "Destroy all creatures.", None),
        card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
        card("Pulse", "{1}{B}{G}", "Sorcery", "Destroy target nonland permanent and all other permanents with the same name as that permanent.", None),
        card("Slayer", "{2}{B}", "Creature — Human", "When Slayer enters, destroy target creature.", Some(("2", "2"))),
    ]);
    let announced: Vec<bool> = d.cards.iter().map(|c| announced_spell(c).is_some()).collect();
    assert_eq!(announced, [true, true, false, true, true, false]);
}

/// What makes an announced target illegal on resolution is the rules only (CR 608.2b),
/// not the bot's caution: `candidates` spares big creatures when a target has a narrowing
/// the reader doesn't model, and a creature pumped in response must not read as "no
/// longer a legal target".
#[test]
fn legality_on_resolution_ignores_the_bots_caution() {
    use crate::abilities::{Kind, Target, Whose};
    let (mut g, bear) = murder_game("", false, 3);
    let i = g.idx(bear).unwrap();
    g.perms[i].temp_p = 3;
    g.perms[i].temp_t = 3;
    g.perms[i].mv = 4;
    g.recalc();
    let t = Target {
        kind: Kind::Creature,
        whose: Whose::Any,
        mass: false,
        other: false,
        restricted: true,
        count: 1,
        restr: Default::default(),
    };
    let ctx = resolve::Ctx {
        ctrl: 0,
        src: None,
        snap: None,
        card: None,
        card_ref: None,
        subject: None,
        text: "destroy target creature.",
        until_eot: false,
        overload: false,
        card_restr: Default::default(),
        x: None,
        paid: None,
        teamwork: false,
        about: None,
    };
    assert!(!g.candidates(&ctx, &t, true).contains(&i), "the bot would not choose the 5/5");
    assert!(g.legal_now(&ctx, &t, bear), "but it is a legal target");
    assert!(!g.ext.legal_check.get());
    assert!(!g.legal_now(&ctx, &t, u32::MAX - 7), "a permanent that is gone is not");
}

/// Stack step S3a, damage: player 0 holds Bolt ("3 damage to any target") with three
/// Mountains; player 1 has a Bear with `bear_text`, `life` life and the Alarm that makes
/// a 3/3 whenever an opponent casts a spell.
fn bolt_game(bear_text: &str, life: i32) -> (Game<'static>, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
        card("Bear", "{1}{G}", "Creature — Bear", bear_text, Some(("2", "2"))),
        card(
            "Alarm",
            "{1}{G}",
            "Enchantment",
            "Whenever an opponent casts a spell, create a 3/3 green Beast creature token.",
            None,
        ),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    let bear = put(&mut g, 1, 2);
    put(&mut g, 1, 3);
    g.players[1].life = life;
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, bear)
}

/// A damage spell's target is chosen as it is cast too: the Bear, not the 3/3 that the
/// Alarm makes in response.
#[test]
fn a_damage_spell_keeps_the_target_chosen_as_it_was_cast() {
    let (mut g, bear) = bolt_game("", 30);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_none(), "the Bear, announced, takes the 3 damage");
    assert!(g.perms.iter().any(|x| x.ctrl == 1 && x.p == 3), "the 3/3 made in response lives");
    assert_eq!(g.players[1].life, 30);
    let log = g.log.take().unwrap();
    let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap();
    assert!(at("damage targets Bear") < at("resolves Alarm"), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none());
    assert!(g.ext.announce_out.is_empty() && !g.ext.announcing);
}

/// A player can be the announced target: lethal damage is aimed at the player as the
/// spell is cast and dealt when it resolves.
#[test]
fn a_damage_spell_announces_a_player_as_its_target() {
    let (mut g, bear) = bolt_game("", 3);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert_eq!(g.players[1].life, 0);
    assert!(g.idx(bear).is_some() || !g.players[1].alive, "the Bear was not the target");
    let log = g.log.take().unwrap();
    let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap();
    assert!(at("damage aimed at P1") < at("resolves Alarm"), "{log:#?}");
}

/// The announced target of a damage spell is checked like any other (CR 608.2b), and ward
/// is paid as it is announced.
#[test]
fn a_damage_spell_checks_its_announced_target() {
    let text = "Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.";
    let (mut g, bear) = bolt_game(text, 30);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_some(), "hexproof in response: no damage");
    assert_eq!(g.players[1].life, 30, "and it is not aimed anywhere else");
    assert!(g.perms.iter().any(|x| x.ctrl == 1 && x.p == 3), "nor at the 3/3");
    assert!(g.log.take().unwrap().iter().any(|l| l.contains("it doesn't resolve")));

    let (mut g, bear) = bolt_game("Ward {2}", 30);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(bear).is_none(), "ward paid on announcement, 3 damage dealt");
    let log = g.log.take().unwrap();
    let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap();
    assert!(at("pays the ward") < at("resolves Bolt"), "{log:#?}");
}

/// A trigger that the announcement itself sets off resolves for real, not in "announcing"
/// mode: "whenever you cast a spell that targets a creature, deal 1 damage to any target"
/// chooses and deals its damage while the spell that set it off is still being announced
/// (it used to be taken for that spell's own choice and dealt nothing).
#[test]
fn a_trigger_set_off_by_an_announced_target_resolves_for_real() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Pinger",
            "{1}{R}",
            "Enchantment",
            "Whenever you cast a spell that targets a creature, Pinger deals 1 damage to any target.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("resolves Pinger")), "{log:#?}");
    assert_eq!(g.players[1].life, 29, "the Pinger's trigger dealt its 1 damage: {log:#?}");
    assert!(g.idx(bear).is_none(), "and the Bolt its 3 to the Bear it announced: {log:#?}");
    assert!(!g.ext.announcing && g.ext.announce_out.is_empty());
}

/// S3t (design 3.4): a trigger set off by a target chosen as the spell is announced waits and
/// goes on the stack above the spell with the other cast triggers (CR 603.3, 603.3b): the
/// active player's go on first and so resolve last. Resolved on the spot, as before, the
/// Pinger always came first.
#[test]
fn a_targeting_trigger_waits_on_the_stack_in_apnap_order() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Bolt", "{R}", "Instant", "Bolt deals 3 damage to any target.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Pinger",
            "{1}{R}",
            "Enchantment",
            "Whenever you cast a spell that targets a creature, Pinger deals 1 damage to any target.",
            None,
        ),
        card(
            "Alarm",
            "{1}{G}",
            "Enchantment",
            "Whenever an opponent casts a spell, create a 3/3 green Beast creature token.",
            None,
        ),
    ]);
    for active in [0usize, 1] {
        let mut g = game(&[&d, &d]);
        g.active = active;
        lands(&mut g, 0, 3, 'R');
        put(&mut g, 0, 3);
        let bear = put(&mut g, 1, 2);
        put(&mut g, 1, 4);
        g.players[0].hand = vec![1];
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let log = g.log.take().unwrap();
        let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap_or_else(|| panic!("{what}: {log:#?}"));
        assert!(at("damage targets Bear") < at("resolves Pinger"), "chosen before it resolves: {log:#?}");
        if active == 0 {
            assert!(at("resolves Alarm") < at("resolves Pinger"), "caster active: {log:#?}");
        } else {
            assert!(at("resolves Pinger") < at("resolves Alarm"), "opponent active: {log:#?}");
        }
        assert!(g.idx(bear).is_none(), "{log:#?}");
        assert!(g.stack.is_empty() && g.pending.is_empty() && !g.ext.announcing);
    }
}

fn pump_game(spell: &str, bear_text: &str) -> (Game<'static>, u32, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Forest", 'G'),
        card("Trick", "{G}", "Instant", spell, None),
        card("Bear", "{1}{G}", "Creature — Bear", bear_text, Some(("2", "2"))),
        card("Ox", "{2}{G}", "Creature — Ox", "", Some(("3", "3"))),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'G');
    let ox = put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, ox, bear)
}

/// Pump and grant spells announce their target (step S3a, part 5). "Gets +3/+3 and gains
/// trample" is two effects on one target: it is chosen once, as the spell is cast, and both
/// effects land on it.
#[test]
fn a_pump_spell_announces_its_one_target() {
    let text = "Target creature gets +3/+3 and gains trample until end of turn.";
    let (mut g, ox, _) = pump_game(text, "");
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert_eq!(log.iter().filter(|l| l.contains("targets Ox")).count(), 1, "{log:#?}");
    let at = |what: &str| log.iter().position(|l| l.contains(what)).unwrap();
    assert!(at("targets Ox") < at("resolves Trick"), "{log:#?}");
    let x = &g.perms[g.idx(ox).unwrap()];
    assert_eq!((x.p, x.t), (6, 6));
    assert!(x.has(TRAMPLE));
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none());
}

/// CR 608.2b: the announced creature is destroyed in response, so the spell doesn't
/// resolve; it does not go looking for another creature.
#[test]
fn a_pump_spell_whose_target_is_gone_does_not_resolve() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "Trick",
            "{G}",
            "Instant",
            "Target creature gets +3/+3 and gains trample until end of turn.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Ox", "{2}{G}", "Creature — Ox", "", Some(("3", "3"))),
        card(
            "Snare",
            "{1}{B}",
            "Enchantment",
            "Whenever an opponent casts a spell, destroy target creature.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'G');
    let ox = put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    put(&mut g, 1, 4);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(ox).is_none(), "the Snare destroyed the announced Ox: {log:#?}");
    assert!(log.iter().any(|l| l.contains("doesn't resolve")), "{log:#?}");
    let x = &g.perms[g.idx(bear).unwrap()];
    assert_eq!((x.p, x.t), (2, 2), "{log:#?}");
    assert!(!x.has(TRAMPLE));
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none());
}

/// A -N/-N spell announces its target too (part 6), with the same aim as before: the best
/// creature it kills on the board as the spell is cast. The 3/3 the Alarm makes in response
/// is not considered.
#[test]
fn a_shrink_spell_announces_the_creature_it_kills() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Gasp", "{1}{B}", "Instant", "Target creature gets -3/-3 until end of turn.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Alarm",
            "{1}{G}",
            "Enchantment",
            "Whenever an opponent casts a spell, create a 3/3 green Beast creature token.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'B');
    let bear = put(&mut g, 1, 2);
    put(&mut g, 1, 3);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let beast = g.perms.iter().any(|x| x.ctrl == 1 && x.p == 3);
    assert!(g.idx(bear).is_none(), "the announced Bear dies: {log:#?}");
    assert!(beast, "the 3/3 made in response lives: {log:#?}");
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap();
    assert!(at("targets Bear") < at("resolves Alarm"), "{log:#?}");
}

/// "Put a +1/+1 counter on target creature you control. It gains hexproof until end of
/// turn": one target, chosen once; "it" is that creature.
#[test]
fn a_counter_and_it_gains_spell_announces_one_target() {
    let text = "Put a +1/+1 counter on target creature you control. It gains hexproof until end of turn.";
    let (mut g, ox, bear) = pump_game(text, "");
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert_eq!(log.iter().filter(|l| l.contains("targets Ox")).count(), 1, "{log:#?}");
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap();
    assert!(at("targets Ox") < at("resolves Trick"), "chosen as it is cast: {log:#?}");
    let x = &g.perms[g.idx(ox).unwrap()];
    assert_eq!((x.p, x.t), (4, 4), "{log:#?}");
    assert!(x.has(HEXPROOF), "{log:#?}");
    assert!(!g.perms[g.idx(bear).unwrap()].has(HEXPROOF));
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none());
}

/// CR 608.2b: when the one target is gone, the whole spell does nothing, including the life
/// it would gain. (Chosen on resolution, the old way, the life was gained anyway.)
#[test]
fn a_spell_whose_target_is_gone_gains_no_life_either() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Craving",
            "{B}",
            "Instant",
            "Target creature gets -2/-2 until end of turn. You gain 2 life.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Snare",
            "{1}{B}",
            "Enchantment",
            "Whenever you cast a spell, destroy target creature an opponent controls.",
            None,
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'B');
    put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_none(), "{log:#?}");
    let life = g.players[0].life;
    assert_eq!(life, 30, "the spell doesn't resolve: {log:#?}");
    assert!(log.iter().any(|l| l.contains("doesn't resolve")), "{log:#?}");
}

fn aura_game(bear_text: &str, other: &str, other_mine: bool) -> (Game<'static>, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Plains", 'W'),
        card(
            "Jail",
            "{1}{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature can't attack or block.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", bear_text, Some(("2", "2"))),
        card("Other", "{1}{G}", "Enchantment", other, None),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 5, 'W');
    let bear = put(&mut g, 1, 2);
    if !other.is_empty() {
        put(&mut g, if other_mine { 0 } else { 1 }, 3);
    }
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, bear)
}

/// Step S3a, part 7: an Aura spell targets what it will enchant (CR 303.4a), so it chooses
/// as it is cast: the Bear, not the 4/4 the Alarm makes in response (which the old choice,
/// made as the Aura entered, takes).
#[test]
fn an_aura_spell_chooses_what_it_enchants_as_it_is_cast() {
    let alarm = "Whenever an opponent casts a spell, create a 4/4 green Beast creature token.";
    let (mut g, bear) = aura_game("", alarm, false);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let jail = g.perms.iter().find(|x| x.is(T_AURA)).unwrap_or_else(|| panic!("{log:#?}"));
    assert_eq!(jail.attached, Some(bear), "{log:#?}");
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("aura targets Bear") < at("resolves Other"), "{log:#?}");
    assert!(g.stack.is_empty());
}

/// CR 608.3b: the Aura's target is destroyed in response, so the Aura spell doesn't
/// resolve: it goes to the graveyard without entering (no "enters" trigger, nothing for
/// state-based actions to do).
#[test]
fn an_aura_spell_whose_target_is_gone_does_not_enter() {
    let snare = "Whenever you cast a spell, destroy target creature an opponent controls.";
    let (mut g, bear) = aura_game("", snare, true);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_none(), "{log:#?}");
    assert!(!g.perms.iter().any(|x| x.is(T_AURA)), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("doesn't resolve")), "{log:#?}");
    assert!(!log.iter().any(|l| l.contains("Jail") && l.contains("enters")), "{log:#?}");
    assert_eq!(g.players[0].graveyard, vec![1], "{log:#?}");
    assert!(g.stack.is_empty());
}

/// Ward is paid as the Aura is cast; unpaid, the Aura spell is countered and never enters.
#[test]
fn an_aura_spell_pays_ward_as_it_is_cast() {
    let (mut g, bear) = aura_game("Ward {2}", "", false);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("aura targets Bear") < at("pays the ward"), "{log:#?}");
    let jail = g.perms.iter().find(|x| x.is(T_AURA)).unwrap();
    assert_eq!(jail.attached, Some(bear));

    let (mut g, bear) = aura_game("Ward {4}", "", false);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(!g.perms.iter().any(|x| x.is(T_AURA)), "{log:#?}");
    assert!(g.idx(bear).is_some());
    assert!(log.iter().any(|l| l.contains("Jail is countered")), "{log:#?}");
}

fn inferno_game(snare: bool, pinger: bool, tithe: bool) -> (Game<'static>, u32, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Inferno",
            "{R}",
            "Instant",
            "Inferno deals 6 damage to target creature an opponent controls. Put a +1/+1 counter on up to one target creature you control.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Ox", "{2}{G}", "Creature — Ox", "", Some(("3", "3"))),
        card(
            "Snare",
            "{1}{B}",
            "Enchantment",
            "Whenever you cast a spell, destroy target creature an opponent controls.",
            None,
        ),
        card(
            "Pinger",
            "{1}{R}",
            "Enchantment",
            "Whenever you cast a spell that targets a creature, Pinger deals 1 damage to any target.",
            None,
        ),
        card(
            "Purge",
            "{1}{B}",
            "Enchantment",
            "Whenever you cast a spell, destroy target creature you control.",
            None,
        ),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    let ox = put(&mut g, 0, 3);
    if tithe {
        put(&mut g, 0, 6);
    }
    let bear = put(&mut g, 1, 2);
    if snare {
        put(&mut g, 0, 4);
    }
    if pinger {
        put(&mut g, 0, 5);
    }
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, ox, bear)
}

/// Step S3a, part 8: a spell with two targets chooses both as it is cast, in the order its
/// text gives, before anything that targeting sets off resolves (design 3.4): the second
/// choice sees the board as it was.
#[test]
fn a_two_target_spell_chooses_both_before_its_triggers_resolve() {
    let (mut g, ox, bear) = inferno_game(false, true, false);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Bear") < at("targets Ox"), "in the text's order: {log:#?}");
    assert!(at("targets Ox") < at("resolves Pinger"), "both before the trigger: {log:#?}");
    assert!(g.idx(bear).is_none(), "{log:#?}");
    let x = &g.perms[g.idx(ox).unwrap()];
    assert_eq!((x.p, x.t), (4, 4), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none() && !g.ext.announcing);
}

/// CR 608.2b: one target illegal, the other legal: the spell resolves and does what it
/// can. The Bear is gone before the spell resolves; the Ox still gets its counter. Every
/// stored target is used up and cleared, also the one that was no longer there.
#[test]
fn a_spell_with_one_illegal_target_of_two_still_resolves_for_the_other() {
    let (mut g, ox, bear) = inferno_game(true, false, false);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Bear") < at("resolves Snare"), "{log:#?}");
    assert!(g.idx(bear).is_none(), "{log:#?}");
    assert!(!log.iter().any(|l| l.contains("doesn't resolve")), "{log:#?}");
    let x = &g.perms[g.idx(ox).unwrap()];
    assert_eq!((x.p, x.t), (4, 4), "the legal target still gets its counter: {log:#?}");
    assert_eq!(g.players[1].life, 30, "no damage goes anywhere else: {log:#?}");
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none(), "stored targets cleared");
}

/// And when both of its targets are illegal, it doesn't resolve at all (the Bear is
/// and the Ox are both destroyed in response).
#[test]
fn a_spell_whose_two_targets_are_both_illegal_does_not_resolve() {
    let (mut g, ox, bear) = inferno_game(true, false, true);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_none() && g.idx(ox).is_none(), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("doesn't resolve")), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.stored_targets.is_none());
}

/// An Aura spell targets (CR 303.4a), so announcing it sets off "becomes the target of a
/// spell" abilities like any other announced target (review of PR 42). The trigger waits on
/// the stack above the Aura and resolves first.
#[test]
fn an_aura_spell_sets_off_becomes_the_target() {
    let bear = "Whenever this creature becomes the target of a spell an opponent controls, put a +1/+1 counter on it.";
    let (mut g, bear) = aura_game(bear, "", false);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let x = &g.perms[g.idx(bear).unwrap()];
    assert_eq!((x.p, x.t), (3, 3), "the Bear's trigger resolved: {log:#?}");
    let jail = g.perms.iter().find(|x| x.is(T_AURA)).unwrap();
    assert_eq!(jail.attached, Some(bear));
    assert!(log.iter().any(|l| l.contains("aura") && l.contains("targets Bear")), "{log:#?}");
    assert!(g.stack.is_empty());
}

fn assassin_game(assassin: &str, answer: &str) -> (Game<'static>, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Assassin", "{1}{B}", "Creature — Human Assassin", assassin, Some(("1", "1"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Answer", "{1}{G}", "Enchantment", answer, None),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'B');
    let bear = put(&mut g, 1, 2);
    put(&mut g, 1, 3);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, bear)
}

/// Step S3a, part 9: a triggered ability chooses its targets as it is put on the stack (CR
/// 603.3d). The Assassin's trigger and the opponent's go on the stack together, the active
/// player's first (CR 603.3b), so the opponent's resolves first and makes a 4/4; the
/// Assassin's trigger had already chosen the Bear. (Chosen on resolution, the old way, it
/// takes the 4/4.)
#[test]
fn a_triggered_ability_chooses_its_target_as_it_goes_on_the_stack() {
    let kill = "When this creature enters, destroy target creature an opponent controls.";
    let alarm = "Whenever a creature an opponent controls enters, create a 4/4 green Beast creature token.";
    let (mut g, bear) = assassin_game(kill, alarm);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let beast = g.perms.iter().any(|x| x.ctrl == 1 && x.p == 4);
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(g.idx(bear).is_none() && beast, "{log:#?}");
    assert!(at("targets Bear") < at("resolves Answer"), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty());
    assert!(g.ext.ability_stored.is_none() && g.ext.stored_targets.is_none());
}

/// CR 608.2b for a triggered ability: its one target gained hexproof before it resolved,
/// so it doesn't resolve; the life it would gain isn't gained either.
#[test]
fn a_triggered_ability_whose_target_became_illegal_does_not_resolve() {
    let burn = "When this creature enters, it deals 3 damage to target creature an opponent controls. You gain 3 life.";
    let veil = "Whenever a creature an opponent controls enters, target creature you control gains hexproof until end of turn.";
    let (mut g, bear) = assassin_game(burn, veil);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_some(), "{log:#?}");
    assert!(g.perms[g.idx(bear).unwrap()].has(HEXPROOF), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("doesn't resolve")), "{log:#?}");
    assert_eq!(g.players[0].life, 30, "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty());
}

/// Step S3a, part 10: an activated ability chooses its target as it is activated (CR
/// 602.2b), so the target's ward is paid then, before the ability resolves; chosen on
/// resolution (the old way), ward is paid as it resolves.
#[test]
fn an_activated_ability_chooses_its_target_as_it_is_activated() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Pinger",
            "{R}",
            "Creature — Goblin",
            "{1}: This creature deals 1 damage to target creature an opponent controls.",
            Some(("1", "1")),
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "Ward {1}", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'R');
    let pinger = put(&mut g, 0, 1);
    let bear = put(&mut g, 1, 2);
    g.log = Some(Vec::new());
    assert!(g.activate(0, pinger, 0));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert_eq!(g.perms[g.idx(bear).unwrap()].damage, 1, "{log:#?}");
    assert!(at("pays the ward") < at("resolves Pinger"), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty());
}

/// An Aura spell with nothing it could enchant can't be cast (CR 303.4a, 601.2c): refused
/// before anything is paid, the card stays in hand. (Chosen as it entered, the old way, it
/// was cast, entered and went to the graveyard. Instants and sorceries already had this
/// check in `cast_plan`: the Shield can't be cast with no creature on the battlefield.)
#[test]
fn a_spell_with_no_legal_target_cant_be_cast() {
    let shield = "Put a +1/+1 counter on target creature. It gains lifelink and indestructible until end of turn.";
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card("Shield", "{W}", "Instant", shield, None),
        card(
            "Jail",
            "{1}{W}",
            "Enchantment — Aura",
            "Enchant creature\nEnchanted creature can't attack or block.",
            None,
        ),
    ]);
    for k in [1u16, 2] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 3, 'W');
        g.players[0].hand = vec![k];
        g.log = Some(Vec::new());
        let cast = g.cast(0, Src::Hand(0), CastOpts::default());
        let log = g.log.take().unwrap();
        assert!(!cast, "card {k}: {log:#?}");
        assert_eq!(g.players[0].hand, vec![k]);
        assert!(g.perms.iter().all(|x| !x.tapped), "nothing paid: {log:#?}");
    }
}

/// CR 603.3d: a triggered ability with no legal target is removed from the stack, so the
/// life it would also gain isn't gained. (Chosen on resolution, the old way, it was.)
#[test]
fn a_triggered_ability_with_no_legal_target_is_removed_from_the_stack() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Assassin",
            "{1}{B}",
            "Creature — Human Assassin",
            "When this creature enters, it deals 3 damage to target creature an opponent controls. You gain 3 life.",
            Some(("1", "1")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'B');
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert_eq!(g.players[0].life, 30, "{log:#?}");
    assert!(log.iter().any(|l| l.contains("removed from the stack")), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty());
}

/// Review of step S3a part 11 (CR 603.3d, 115.1): what removes a triggered ability is that
/// no legal target exists, not what the bot would like to hit. "Destroy target creature"
/// with only the controller's own Bear must destroy the Bear; "destroy target creature an
/// opponent controls" with only an indestructible one still targets it; "up to one target
/// creature" with no creature at all may choose none and stays on the stack.
#[test]
fn a_triggered_ability_must_target_when_a_legal_target_exists() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        card(
            "Bomb",
            "{1}",
            "Artifact",
            "When this artifact enters, destroy target creature.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card(
            "Golem",
            "{1}",
            "Artifact",
            "When this artifact enters, destroy target creature an opponent controls.",
            None,
        ),
        card(
            "Wall",
            "{1}",
            "Creature — Wall",
            "Indestructible",
            Some(("0", "4")),
        ),
        card(
            "Hammer",
            "{1}",
            "Artifact",
            "When this artifact enters, it deals 4 damage to up to one target creature.",
            None,
        ),
        card(
            "Rebuke",
            "{1}",
            "Instant",
            "Destroy target creature.",
            None,
        ),
    ]);
    let setup = |hand: u16| {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 2, 'B');
        g.players[0].hand = vec![hand];
        g.log = Some(Vec::new());
        g
    };
    // Only our own creature: the Bomb destroys it.
    let mut g = setup(1);
    let bear = put(&mut g, 0, 2);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_none(), "{log:#?}");
    assert!(!log.iter().any(|l| l.contains("removed from the stack")), "{log:#?}");
    // Only an indestructible creature of the opponent's: targeted, survives.
    let mut g = setup(3);
    let wall = put(&mut g, 1, 4);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(wall).is_some());
    assert!(!log.iter().any(|l| l.contains("removed from the stack")), "{log:#?}");
    // No creature at all, "up to one": stays on the stack, does nothing.
    let mut g = setup(5);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(!log.iter().any(|l| l.contains("removed from the stack")), "{log:#?}");
    assert!(g.stack.is_empty() && g.ext.ability_targets.is_empty());
    // A spell isn't forced (review of PR 53): "destroy target creature" cast with only our
    // own Bear about is the bot's choice, and it doesn't take its own Bear.
    let mut g = setup(6);
    let bear = put(&mut g, 0, 2);
    g.cast(0, Src::Hand(0), CastOpts::default());
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_some(), "{log:#?}");
}

/// Step S3b: ward is a triggered ability (CR 702.21a). Set off as the Aura spell targets the
/// Bear, it goes on the stack above the spell with the cast triggers, in APNAP order: the
/// Bear's controller is not the active player, so their ward goes on top and resolves (is
/// paid) before the caster's own "whenever you cast" trigger.
#[test]
fn ward_is_a_trigger_on_the_stack_above_the_spell() {
    let gain = "Whenever you cast a spell, you gain 1 life.";
    let (mut g, bear) = aura_game("Ward {2}", gain, true);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("aura targets Bear") < at("pays the ward"), "{log:#?}");
    assert!(at("pays the ward") < at("resolves Other"), "{log:#?}");
    let jail = g.perms.iter().find(|x| x.is(T_AURA)).unwrap();
    assert_eq!(jail.attached, Some(bear));
}

/// An unpaid ward counters the whole spell (CR 702.21a): neither its damage nor its life.
/// On P1's turn P0 casts Zap at the Bear (ward: pay 4 life, payable with 10 life as it is
/// cast). P0's own cast trigger (2 life) goes on the stack above the ward, P1's, the
/// active player's, so it resolves first; then the bot declines the ward (paying 4 of 8
/// life is legal, CR 119.4, but `ward_payable` keeps 5 life above the cost): no 3 life
/// gained, no damage to the Bear.
#[test]
fn an_unpaid_ward_counters_all_of_the_spell() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card(
            "Zap",
            "{R}",
            "Instant",
            "Zap deals 2 damage to target creature an opponent controls. You gain 3 life.",
            None,
        ),
        card("Bear", "{1}{G}", "Creature — Bear", "Ward—Pay 4 life.", Some(("2", "2"))),
        card("Toll", "{1}{B}", "Enchantment", "Whenever you cast a spell, you lose 2 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 0, 1, 'R');
    put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.players[0].life = 10;
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("doesn't pay the ward")), "{log:#?}");
    assert_eq!(g.players[0].life, 8, "{log:#?}");
    assert_eq!(perm(&g, bear).damage, 0);
}

/// CR 602.2a, 602.2i: an activated ability is on the stack before anything its costs set
/// off. P1 (not the active player) sacrifices the Altar's creature to its ability; P0's
/// "whenever a creature dies" trigger goes on the stack above it and resolves first, though
/// the active player's triggers otherwise go lowest (PR 48 review).
#[test]
fn an_activated_ability_goes_on_the_stack_before_its_cost_triggers() {
    let d = prep(&[
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        card("Altar", "{2}", "Artifact", "{1}, Sacrifice another creature: You gain 2 life.", None),
        Card::basic_land("Swamp", 'B'),
        card("Watcher", "{1}{B}", "Enchantment", "Whenever a creature dies, you gain 1 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 3);
    let altar = put(&mut g, 1, 1);
    put(&mut g, 1, 0);
    lands(&mut g, 1, 1, 'B');
    g.log = Some(Vec::new());
    let k = g.abilities_of(&g.perms[g.idx(altar).unwrap()])
        .iter()
        .position(|a| matches!(a.trig, Trig::Activated { .. }))
        .unwrap();
    assert!(g.activate(1, altar, k));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("resolves Watcher") < at("resolves Altar"), "{log:#?}");
}

/// CR 113.7a: a ward trigger keeps the cost it triggered with. The Bear loses its ward
/// after the trigger (here: by hand); the trigger still asks for {2} (review of PR 69).
#[test]
fn a_ward_trigger_keeps_its_cost_when_the_permanent_loses_ward() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card("Bear", "{1}{G}", "Creature — Bear", "Ward {2}", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'W');
    let bear = put(&mut g, 1, 1);
    let i = g.idx(bear).unwrap();
    // A ward trigger set off by the stack object 99 (an ability of P0's).
    g.ext.announcing = true;
    g.ext.announcing_id = Some(99);
    assert!(g.ward_target(0, i));
    g.ext.announcing = false;
    g.ext.announcing_id = None;
    let ward = g.pending.pop().expect("the ward trigger");
    assert_eq!(ward.ability, WARD_TRIGGER);
    g.stack.push(StackItem { id: 99, ctrl: 0, kind: StackKind::Ability(ward.clone()) });
    let i = g.idx(bear).unwrap();
    g.perms[i].ward = 0;
    g.resolve_ward(&ward);
    assert_eq!(g.mana_available(0), 0, "paid {{2}}, the ward it had");
}

/// A fight chooses its target as the spell is cast (S3a, CR 601.2c), judging the creature
/// with the counters the spell puts on it first: Troll Negotiations makes the 2/2 a 4/4,
/// which fights the 3/3 and survives (the 1/1 was the fight a 2/2 wins).
#[test]
fn a_fight_is_announced_with_the_counters_put_first() {
    let d0 = prep(&[
        card("Troll Negotiations", "{G}", "Sorcery", "Put two +1/+1 counters on target creature you control. Then it fights target creature an opponent controls.", None),
        Card::basic_land("Forest", 'G'),
        card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let d1 = prep(&[
        card("Ogre", "{3}", "Creature — Ogre", "", Some(("3", "3"))),
        card("Rat", "{1}", "Creature — Rat", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.log = Some(Vec::new());
    lands(&mut g, 0, 1, 'G');
    let bear = put(&mut g, 0, 2);
    let ogre = put(&mut g, 1, 0);
    let rat = put(&mut g, 1, 1);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(ogre).is_none(), "the 4/4 fought the 3/3");
    assert!(g.idx(rat).is_some() && g.idx(bear).is_some());
}

/// The fight's target is the one announced: the Ogre gains hexproof from its own "becomes
/// the target" trigger, so the fight doesn't happen (CR 608.2b), and no other creature is
/// fought instead; the counters, with a legal target, are still put on.
#[test]
fn an_announced_fight_whose_target_became_illegal_fights_nothing() {
    let d0 = prep(&[
        card("Troll Negotiations", "{G}", "Sorcery", "Put two +1/+1 counters on target creature you control. Then it fights target creature an opponent controls.", None),
        Card::basic_land("Forest", 'G'),
        card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let d1 = prep(&[
        card("Ogre", "{3}", "Creature — Ogre", "Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.", Some(("3", "3"))),
        card("Rat", "{1}", "Creature — Rat", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    lands(&mut g, 0, 1, 'G');
    let bear = put(&mut g, 0, 2);
    let ogre = put(&mut g, 1, 0);
    let rat = put(&mut g, 1, 1);
    g.players[0].hand = vec![0];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(ogre).is_some() && g.idx(rat).is_some(), "nothing was fought");
    let b = &g.perms[g.idx(bear).unwrap()];
    assert_eq!((b.p, b.damage), (4, 0), "the Bear got its counters and took no damage");
}

/// An unpaid ward counters the spell (CR 702.21a, 701.6a): it goes to the graveyard as a
/// countered spell and is recorded as not resolving. One that can't be countered resolves
/// (CR 101.2).
#[test]
fn an_unpaid_ward_counters_the_spell_unless_it_cant_be_countered() {
    for uncounterable in [false, true] {
        let extra = if uncounterable { " Zap can't be countered." } else { "" };
        let d = prep(&[
            Card::basic_land("Mountain", 'R'),
            card("Zap", "{R}", "Instant", &format!("Zap deals 2 damage to target creature an opponent controls.{extra}"), None),
            card("Bear", "{1}{G}", "Creature — Bear", "Ward—Pay 4 life.", Some(("2", "2"))),
            card("Toll", "{1}{B}", "Enchantment", "Whenever you cast a spell, you lose 2 life.", None),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 1;
        lands(&mut g, 0, 1, 'R');
        put(&mut g, 0, 3);
        let bear = put(&mut g, 1, 2);
        g.players[0].hand = vec![1];
        // (As in the test above: the caster's own cast trigger leaves the bot short of the
        // life it keeps in hand to pay, after it chose the target.)
        g.players[0].life = 10;
        g.log = Some(Vec::new());
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let log = g.log.take().unwrap();
        assert_eq!(g.players[0].graveyard, vec![1], "{log:#?}");
        if uncounterable {
            assert!(g.idx(bear).is_none(), "it resolved: {log:#?}");
            assert!(g.ext.unresolved.is_empty());
        } else {
            assert!(log.iter().any(|l| l.contains("Zap is countered")), "{log:#?}");
            assert_eq!(perm(&g, bear).damage, 0);
            assert_eq!(g.ext.unresolved.len(), 1);
        }
        assert!(g.stack.is_empty());
    }
}

/// A spell countered by an unpaid ward leaves the stack, but its cast triggers, which are
/// independent of it, still resolve (CR 702.21a counters only the spell): P0's Shrine
/// trigger sits below the ward and above the spell (review of the ward patch).
#[test]
fn a_spell_countered_by_ward_keeps_its_cast_triggers() {
    let d = prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Zap", "{R}", "Instant", "Zap deals 2 damage to target creature an opponent controls.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "Ward—Pay 4 life.", Some(("2", "2"))),
        card("Shrine", "{1}{W}", "Enchantment", "Whenever you cast a spell, you gain 1 life.", None),
        card("Leech", "{1}{B}", "Enchantment", "Whenever an opponent casts a spell, that player loses 2 life.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 1, 'R');
    put(&mut g, 0, 3);
    put(&mut g, 1, 4);
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.players[0].life = 10;
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("Zap is countered")), "{log:#?}");
    assert_eq!(perm(&g, bear).damage, 0);
    assert_eq!(g.players[0].life, 9, "lost 2, gained 1: {log:#?}");
    assert!(g.stack.is_empty() && g.pending.is_empty());
}

/// "When ~ enters, you may destroy target artifact or enchantment": the target is chosen as
/// the trigger goes on the stack (CR 603.3d), the "may" as it resolves. The Relic gains
/// hexproof from its own "becomes the target" trigger, so nothing is destroyed, and the
/// other artifact is not chosen instead (CR 608.2b).
#[test]
fn an_optional_trigger_chooses_its_target_as_it_goes_on_the_stack() {
    let d0 = prep(&[card("Sage", "{2}{G}", "Creature — Elf", "When this creature enters, you may destroy target artifact or enchantment.", Some(("2", "1")))]);
    let d1 = prep(&[
        card("Relic", "{4}", "Artifact", "Whenever this artifact becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.\n{T}: Draw a card.", None),
        card("Pebble", "{1}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d0, &d1]);
    let relic = put(&mut g, 1, 0);
    let pebble = put(&mut g, 1, 1);
    put(&mut g, 0, 0);
    assert!(g.idx(relic).is_some(), "the Relic, targeted, gained hexproof first");
    assert!(g.idx(pebble).is_some(), "and nothing else was destroyed");
}

/// "Put two +1/+1 counters on target Elf you control": a target of a creature type is
/// chosen as the ability is activated (CR 602.2b), among the Elves only.
#[test]
fn a_target_of_a_creature_type_is_chosen_on_activation() {
    let d = prep(&[
        card("Halls", "{0}", "Land", "{T}, Sacrifice this land: Put two +1/+1 counters on target Elf you control.", None),
        card("Bear", "{2}", "Creature — Bear", "", Some(("3", "3"))),
        card("Archer", "{1}{G}", "Creature — Elf Archer", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.log = Some(Vec::new());
    let halls = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    let elf = put(&mut g, 0, 2);
    assert!(g.activate(0, halls, 0));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Archer") < at("resolves Halls"), "{log:#?}");
    assert_eq!(perm(&g, elf).p, 3);
    assert_eq!(perm(&g, bear).p, 3);
}

/// With only our own artifact on the battlefield the optional trigger must target it (CR
/// 603.3d), and the bot then declines the "may": the Rock stays (review of shape part 1).
#[test]
fn an_optional_trigger_forced_onto_our_own_permanent_is_declined() {
    let d = prep(&[
        card("Sage", "{2}{G}", "Creature — Elf", "When this creature enters, you may destroy target artifact or enchantment.", Some(("2", "1"))),
        card("Rock", "{1}", "Artifact", "{T}: Add {C}{C}.", None),
    ]);
    let mut g = game(&[&d, &d]);
    let rock = put(&mut g, 0, 1);
    put(&mut g, 0, 0);
    assert!(g.idx(rock).is_some(), "the bot didn't destroy its own Rock");
}

/// "It deals damage equal to its power to target creature or planeswalker", from a creature
/// sacrificed to pay for it: the target is chosen on activation, with the amount the
/// ability will deal (the sacrificed creature's last power, 3), so it kills the 3/3 and
/// not the bigger 5/5 it can't kill.
#[test]
fn damage_equal_to_power_is_announced_with_its_amount() {
    let d0 = prep(&[
        card("Immolator", "{1}{R}", "Creature — Human Wizard", "{R}, Sacrifice this creature: It deals damage equal to its power to target creature or planeswalker.", Some(("3", "3"))),
        Card::basic_land("Mountain", 'R'),
    ]);
    let d1 = prep(&[
        card("Ogre", "{3}", "Creature — Ogre", "", Some(("3", "3"))),
        card("Giant", "{5}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d0, &d1]);
    g.log = Some(Vec::new());
    lands(&mut g, 0, 1, 'R');
    let imm = put(&mut g, 0, 0);
    let ogre = put(&mut g, 1, 0);
    let giant = put(&mut g, 1, 1);
    assert!(g.activate(0, imm, 0));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Ogre") < at("resolves Immolator"), "{log:#?}");
    assert!(g.idx(ogre).is_none() && g.idx(giant).is_some(), "{log:#?}");
}

/// "Exile target creature an opponent controls until this creature leaves the battlefield":
/// the target is chosen as the trigger goes on the stack (CR 603.3d), and the card comes
/// back when the source leaves (CR 610.3).
#[test]
fn an_exile_until_it_leaves_is_announced() {
    let d0 = prep(&[card("Snare", "{1}{W}", "Creature — Human", "When this creature enters, exile target creature an opponent controls until this creature leaves the battlefield.", Some(("2", "1")))]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d1]);
    g.log = Some(Vec::new());
    let giant = put(&mut g, 1, 0);
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Giant") < at("resolves Snare"), "{log:#?}");
    assert!(g.idx(giant).is_none(), "the Giant is exiled");
}

/// If the source of "exile ... until this creature leaves the battlefield" leaves before
/// the ability resolves, nothing is exiled (CR 610.3b): the Giant, targeted, kills the
/// Snare first and stays.
#[test]
fn an_exile_until_it_leaves_does_nothing_once_its_source_is_gone() {
    let d0 = prep(&[card("Snare", "{1}{W}", "Creature — Human", "When this creature enters, exile target creature an opponent controls until this creature leaves the battlefield.", Some(("2", "1")))]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "Whenever this creature becomes the target of a spell or ability an opponent controls, this creature deals 2 damage to each creature.", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d1]);
    g.log = Some(Vec::new());
    let giant = put(&mut g, 1, 0);
    let snare = put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(g.idx(snare).is_none(), "the Snare died first: {log:#?}");
    assert!(g.idx(giant).is_some(), "and the Giant stays: {log:#?}");
}

/// Paying "Ward—Sacrifice a permanent" for "exile ... until this creature leaves the
/// battlefield", the bot keeps the Snare (with it gone nothing would be exiled, CR 610.3b)
/// and gives up an Ogre, though the Snare is worth less.
#[test]
fn a_sacrifice_ward_is_paid_without_the_source_of_an_exile_until_it_leaves() {
    let d0 = prep(&[
        card("Snare", "{1}{W}", "Creature — Human", "When this creature enters, exile target creature an opponent controls until this creature leaves the battlefield.", Some(("2", "1"))),
        card("Ogre", "{4}", "Creature — Ogre", "", Some(("4", "4"))),
    ]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "Ward—Sacrifice a permanent.", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d1]);
    g.log = Some(Vec::new());
    let giant = put(&mut g, 1, 0);
    let ogres: Vec<u32> = (0..3).map(|_| put(&mut g, 0, 1)).collect();
    let snare = put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let gone = ogres.iter().filter(|&&p| g.idx(p).is_none()).count();
    assert!(g.idx(snare).is_some() && gone == 1, "{log:#?}");
    assert!(g.idx(giant).is_none(), "the Giant is exiled: {log:#?}");
}

/// "For each opponent, exile up to one target nonland permanent that player controls until
/// this enchantment leaves the battlefield": one target for each opponent, chosen as the
/// trigger goes on the stack (CR 603.3d).
#[test]
fn one_target_per_opponent_is_announced() {
    let d0 = prep(&[card("Mountain-king", "{2}{W}", "Enchantment", "When this enchantment enters, for each opponent, exile up to one target nonland permanent that player controls until this enchantment leaves the battlefield.", None)]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5")))]);
    let d2 = prep(&[card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4")))]);
    let mut g = game(&[&d0, &d1, &d2]);
    g.log = Some(Vec::new());
    let giant = put(&mut g, 1, 0);
    let ogre = put(&mut g, 2, 0);
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Giant") < at("resolves Mountain-king"), "{log:#?}");
    assert!(g.idx(giant).is_none() && g.idx(ogre).is_none(), "both exiled: {log:#?}");
}

/// "Target villain you control connives": the villain is chosen as the ability is activated
/// (CR 602.2b), and the +1/+1 counter for a nonland card discarded goes on it (CR 702.157).
#[test]
fn a_target_that_connives_is_chosen_on_activation() {
    let d = prep(&[
        card("Hideout", "{0}", "Land", "{T}: Target villain you control connives.", None),
        card("Henchman", "{1}{B}", "Creature — Human Villain", "", Some(("1", "1"))),
        card("Bear", "{2}", "Creature — Bear", "", Some(("3", "3"))),
        card("Scheme", "{5}{B}{B}", "Sorcery", "Draw a card.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].library = vec![3; 30].into();
    g.log = Some(Vec::new());
    let hideout = put(&mut g, 0, 0);
    let villain = put(&mut g, 0, 1);
    let bear = put(&mut g, 0, 2);
    assert!(g.activate(0, hideout, 0));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Henchman") < at("resolves Hideout"), "{log:#?}");
    assert_eq!(perm(&g, villain).p, 2, "{log:#?}");
    assert_eq!(perm(&g, bear).p, 3);
}

/// One target per opponent: each target's ward triggers, and one left unpaid counters the
/// whole instant (CR 702.21a), so the Ogre, the other opponent's target, stays too.
#[test]
fn an_unpaid_ward_on_one_per_opponent_target_counters_the_spell() {
    let d = prep(&[
        Card::basic_land("Plains", 'W'),
        card("Banish", "{W}", "Instant", "For each opponent, exile up to one target nonland permanent that player controls.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "Ward—Pay 4 life.", Some(("2", "2"))),
        card("Toll", "{1}{B}", "Enchantment", "Whenever you cast a spell, you lose 2 life.", None),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
    ]);
    let mut g = game(&[&d, &d, &d]);
    // (P1's turn: the ward trigger goes on the stack first, under the Toll trigger.)
    g.active = 1;
    lands(&mut g, 0, 1, 'W');
    put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    let ogre = put(&mut g, 2, 4);
    g.players[0].hand = vec![1];
    // (The caster's own cast trigger leaves the bot short of the life it keeps in hand to
    // pay, after it chose the targets.)
    g.players[0].life = 10;
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("targets Bear")), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("Banish is countered")), "{log:#?}");
    assert!(g.idx(bear).is_some() && g.idx(ogre).is_some(), "{log:#?}");
}

/// One target per opponent with a single target chosen in all is a "single target": Bolt
/// Bend may change it, but only to a permanent the same player controls ("that player
/// controls"), so the owner moves it from its Giant to its Ogre.
#[test]
fn a_lone_per_opponent_target_is_redirected_only_within_its_controller() {
    let d0 = prep(&[
        Card::basic_land("Plains", 'W'),
        card("Banish", "{W}", "Sorcery", "For each opponent, exile up to one target nonland permanent that player controls.", None),
        card("Knight", "{1}{W}", "Creature — Human Knight", "", Some(("4", "4"))),
    ]);
    let d1 = prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Bend", "{R}", "Instant", "Change the target of target spell or ability with a single target.", None),
        card("Giant", "{6}{G}", "Creature — Giant", "Trample", Some(("8", "8"))),
        card("Ogre", "{3}{R}", "Creature — Ogre", "", Some(("4", "4"))),
    ]);
    let d2 = prep(&[Card::basic_land("Forest", 'G')]);
    let mut g = game(&[&d0, &d1, &d2]);
    lands(&mut g, 0, 1, 'W');
    let knight = put(&mut g, 0, 2);
    lands(&mut g, 1, 1, 'R');
    let giant = put(&mut g, 1, 2);
    let ogre = put(&mut g, 1, 3);
    g.players[1].hand = vec![1];
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("targets Giant")), "{log:#?}");
    assert!(g.idx(giant).is_some() && g.idx(ogre).is_none(), "{log:#?}");
    assert!(g.idx(knight).is_some(), "{log:#?}");
}

/// "Return target creature card from your graveyard to the battlefield": the card is
/// chosen as the spell is cast (CR 601.2c), the best one there.
#[test]
fn a_graveyard_card_target_is_chosen_as_the_spell_is_cast() {
    let d = prep(&[
        card("Raise", "{1}{B}", "Sorcery", "Return target creature card from your graveyard to the battlefield.", None),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 2, 'B');
    g.players[0].graveyard = vec![2, 1];
    g.players[0].hand = vec![0];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Giant in P0's graveyard") < at("resolves Raise"), "{log:#?}");
    assert!(g.perms.iter().any(|x| x.p == 5), "the Giant is back: {log:#?}");
    assert_eq!(g.players[0].graveyard.len(), 2, "the Rat and the Raise: {log:#?}");
}

/// The card targeted as the trigger went on the stack has left the graveyard when it
/// resolves: the ability doesn't resolve (CR 608.2b), and no other card returns.
#[test]
fn a_graveyard_card_target_gone_returns_nothing() {
    let d0 = prep(&[
        card("Regrower", "{2}{G}", "Creature — Elf", "When this creature enters, return target permanent card from your graveyard to your hand.", Some(("2", "2"))),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
    ]);
    let d1 = prep(&[card("Warden", "{2}{B}", "Creature — Human", "Whenever a creature an opponent controls enters, exile each opponent's graveyard.", Some(("2", "2")))]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 1, 0);
    g.players[0].graveyard = vec![2, 1];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Giant in P0's graveyard") < at("none of its targets is legal"), "{log:#?}");
    assert!(g.players[0].hand.is_empty(), "{log:#?}");
}

/// A card that left the graveyard and came back is a new object (CR 400.7): no longer the
/// card a target announced before it left stands for, though the same card of the list.
#[test]
fn a_graveyard_card_that_left_and_came_back_is_a_new_object() {
    use super::state::card_subject;
    let d0 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d0]);
    g.players[0].grave_push(0);
    let id = card_subject(0, 0, g.players[0].grave_stamp(0));
    assert_eq!(g.card_target_now(id), Some((0, 0)));
    g.players[0].graveyard.clear();
    assert_eq!(g.card_target_now(id), None, "gone");
    g.players[0].grave_push(0);
    assert_eq!(g.card_target_now(id), None, "back, but a new object");
}

const THUNDERER: &str = "When this creature enters, exile target Equipment, instant, or sorcery card from your graveyard. Until the end of your next turn, you may play that card.";

/// "When Thor enters, exile target Equipment, instant, or sorcery card from your graveyard.
/// Until the end of your next turn, you may play that card": the card is a target, chosen
/// as the trigger goes on the stack (CR 603.3d), then exiled and playable.
#[test]
fn a_graveyard_card_to_play_is_chosen_as_the_trigger_goes_on_the_stack() {
    let d = prep(&[
        card("Thunderer", "{3}{R}{R}", "Creature — God", THUNDERER, Some(("5", "5"))),
        card("Zap", "{R}", "Instant", "Zap deals 1 damage to any target.", None),
        card("Rat", "{B}", "Creature — Rat", "", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].graveyard = vec![2, 1];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    at("targets Zap in P0's graveyard");
    assert_eq!(g.players[0].graveyard, vec![2], "only the Rat stays: {log:#?}");
    assert_eq!(g.players[0].exile, vec![1], "{log:#?}");
    assert!(g.players[0].playable.iter().any(|p| p.card == (0, 1)), "{log:#?}");
}

/// Two such triggers at once (two Thors entering): the second targets another card than
/// the first while there is one (`ai::exp::SPOKEN_FOR`), so both cards become playable.
#[test]
fn two_graveyard_cards_to_play_are_two_different_targets() {
    let twice = format!("{THUNDERER}\n{THUNDERER}");
    let d = prep(&[
        card("Thunderer", "{3}{R}{R}", "Creature — God", &twice, Some(("5", "5"))),
        card("Zap", "{R}", "Instant", "Zap deals 1 damage to any target.", None),
        card("Jolt", "{R}", "Instant", "Jolt deals 2 damage to any target.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].graveyard = vec![1, 2];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(g.players[0].graveyard.is_empty(), "{log:#?}");
    assert_eq!(g.players[0].playable.len(), 2, "{log:#?}");
}

/// The card Thor targeted has left the graveyard when the trigger resolves: nothing is
/// exiled and nothing becomes playable (CR 608.2b).
#[test]
fn a_graveyard_card_to_play_gone_exiles_nothing() {
    let d0 = prep(&[
        card("Thunderer", "{3}{R}{R}", "Creature — God", THUNDERER, Some(("5", "5"))),
        card("Zap", "{R}", "Instant", "Zap deals 1 damage to any target.", None),
        card("Jolt", "{R}", "Instant", "Jolt deals 2 damage to any target.", None),
    ]);
    let d1 = prep(&[card("Warden", "{2}{B}", "Creature — Human", "Whenever a creature an opponent controls enters, exile each opponent's graveyard.", Some(("2", "2")))]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 1, 0);
    g.players[0].graveyard = vec![1, 2];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("in P0's graveyard") < at("none of its targets is legal"), "{log:#?}");
    assert!(g.players[0].playable.is_empty(), "{log:#?}");
}

/// "Exile up to one target creature you control. If you do, return it to the battlefield
/// under its owner's control at the beginning of the next end step" (a Saga chapter): the
/// creature is chosen as the chapter ability goes on the stack (CR 603.3d, 715.2), and it
/// becomes a target then.
#[test]
fn a_blink_target_is_chosen_as_the_chapter_goes_on_the_stack() {
    let d = prep(&[
        card("Spin", "{0}", "Sorcery", "Exile up to one target creature you control. If you do, return it to the battlefield under its owner's control at the beginning of the next end step.", None),
        card("Seer", "{2}{U}", "Creature — Human Wizard", "When this creature enters, draw a card.", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let seer = put(&mut g, 0, 1);
    g.players[0].hand = vec![0];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("blink targets Seer") < at("resolves Spin"), "{log:#?}");
    assert!(g.idx(seer).is_none(), "the Seer is exiled until the end step: {log:#?}");
}

/// An Aura that comes back from exile with nothing to enchant stays in exile (CR 303.4g):
/// it doesn't enter, trigger and go to the graveyard. With a creature around it comes back
/// on it (CR 303.4f).
#[test]
fn an_aura_back_from_exile_with_nothing_to_enchant_stays_in_exile() {
    for with_bear in [false, true] {
        let d = prep(&[
            card("Snare", "{1}{W}", "Enchantment", "", None),
            card("Blessing", "{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets +1/+1.", None),
            card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        ]);
        let mut g = game(&[&d, &d]);
        let snare = put(&mut g, 0, 0);
        let bear = with_bear.then(|| put(&mut g, 1, 2));
        // The Snare holds P1's Blessing, exiled "until the Snare leaves the battlefield".
        g.players[1].exile.push(1);
        let i = g.idx(snare).unwrap();
        g.perms[i].holding.push((1, (1, 1)));
        g.log = Some(Vec::new());
        g.leave(i, Zone::Graveyard, false);
        g.run_pending();
        g.sba();
        let log = g.log.take().unwrap();
        if let Some(bear) = bear {
            assert_eq!(perm(&g, bear).p, 3, "back on the Bear: {log:#?}");
        } else {
            assert_eq!(g.players[1].exile, vec![1], "{log:#?}");
            assert!(g.players[1].graveyard.is_empty(), "{log:#?}");
        }
    }
}

/// Coming back from exile, an Aura isn't cast and doesn't target (CR 303.4f): an opponent's
/// hexproof creature, the only creature there is, is still something it must enchant.
#[test]
fn an_aura_back_from_exile_may_enchant_a_hexproof_creature() {
    let d = prep(&[
        card("Snare", "{1}{W}", "Enchantment", "", None),
        card("Blessing", "{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets +1/+1.", None),
        card("Wisp", "{1}{G}", "Creature — Spirit", "Hexproof", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let snare = put(&mut g, 0, 0);
    let wisp = put(&mut g, 1, 2);
    // The Snare holds P0's Blessing; only P1's hexproof Wisp is left to enchant.
    g.players[0].exile.push(1);
    let i = g.idx(snare).unwrap();
    g.perms[i].holding.push((0, (0, 1)));
    g.log = Some(Vec::new());
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    g.sba();
    let log = g.log.take().unwrap();
    assert_eq!(perm(&g, wisp).p, 3, "the Blessing is on the Wisp: {log:#?}");
}

/// "Enchant creature you control" coming back from exile with only an opponent's creature
/// around: nothing it can legally enchant, so it stays in exile (CR 303.4g; review of the
/// Aura return patch, Secret Invasion in league game 124).
#[test]
fn an_aura_back_from_exile_enchants_only_what_its_enchant_line_allows() {
    let d = prep(&[
        card("Snare", "{1}{W}", "Enchantment", "", None),
        card("Mandate", "{U}", "Enchantment — Aura", "Enchant creature you control\nEnchanted creature gets +1/+1.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let snare = put(&mut g, 0, 0);
    let bear = put(&mut g, 1, 2);
    g.players[0].exile.push(1);
    let i = g.idx(snare).unwrap();
    g.perms[i].holding.push((0, (0, 1)));
    g.log = Some(Vec::new());
    g.leave(i, Zone::Graveyard, false);
    g.run_pending();
    g.sba();
    let log = g.log.take().unwrap();
    assert_eq!(g.players[0].exile, vec![1], "{log:#?}");
    assert_eq!(perm(&g, bear).p, 2, "{log:#?}");
}

/// The Mind Stone's "∞ — At the beginning of your end step, exile up to one other target
/// nonland permanent you control, then return that card": once harnessed, the permanent is
/// chosen as the trigger goes on the stack; not harnessed, the ability doesn't exist and
/// nothing is targeted (the condition is checked before targets are chosen, CR 603.4).
#[test]
fn the_mind_stone_targets_only_once_harnessed() {
    let db = db();
    let d = prep_db(&db, &["The Mind Stone", "Plains", "Angel of Finality"]);
    let mut g = game(&[&d, &d]);
    let ms = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    g.log = Some(Vec::new());
    g.phase_triggers(0, Phase::End);
    let log = g.log.take().unwrap();
    assert!(!log.iter().any(|l| l.contains("blink targets")), "not harnessed: {log:#?}");
    let i = g.idx(ms).unwrap();
    g.perms[i].powered = true;
    g.log = Some(Vec::new());
    g.phase_triggers(0, Phase::End);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("blink targets Angel of Finality") < at("resolves The Mind Stone"), "{log:#?}");
}

fn beast_game(bear_text: &str) -> (Game<'static>, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Forest", 'G'),
        card("Beastly", "{2}{G}", "Instant", "Destroy target permanent. Its controller creates a 3/3 green Beast creature token.", None),
        card("Bear", "{1}{G}", "Creature — Bear", bear_text, Some(("2", "2"))),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, bear)
}

/// "Destroy target permanent. Its controller creates a 3/3 green Beast creature token"
/// (Beast Within): the permanent is chosen as the spell is cast, and the token goes to its
/// controller.
#[test]
fn a_destroy_that_gives_a_token_chooses_as_it_is_cast() {
    let (mut g, bear) = beast_game("");
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Bear") < at("resolves Beastly"), "{log:#?}");
    assert!(g.idx(bear).is_none(), "{log:#?}");
    assert!(g.perms.iter().any(|x| x.ctrl == 1 && x.p == 3 && x.t == 3), "{log:#?}");
}

/// Its target became illegal (hexproof in response to being targeted): the spell doesn't
/// resolve, so no one gets the token either (CR 608.2b).
#[test]
fn a_destroy_that_gives_a_token_gives_none_when_it_does_not_resolve() {
    let (mut g, bear) = beast_game("Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.");
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_some(), "{log:#?}");
    assert!(!g.perms.iter().any(|x| x.p == 3 && x.t == 3), "no Beast: {log:#?}");
    assert!(log.iter().any(|l| l.contains("it doesn't resolve")), "{log:#?}");
}

/// "When this creature enters, target opponent loses 2 life" and "... target player mills
/// three cards": the player is chosen as the trigger goes on the stack (CR 603.3d) and
/// becomes a target then.
#[test]
fn a_target_player_is_chosen_as_the_trigger_goes_on_the_stack() {
    let d = prep(&[
        card("Leech", "{2}{B}", "Creature — Leech", "When this creature enters, target opponent loses 2 life.", Some(("2", "2"))),
        card("Sifter", "{2}{U}", "Creature — Human", "When this creature enters, target player mills three cards.", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[1].library = vec![0, 1, 0, 1, 0].into();
    let life = g.players[1].life;
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let log = g.log.take().unwrap();
    let all = |w: &str| log.iter().enumerate().filter(|(_, l)| l.contains(w)).map(|(k, _)| k).collect::<Vec<_>>();
    let (aims, resolves) = (all("targets P1"), all("resolves"));
    assert_eq!(aims.len(), 2, "{log:#?}");
    assert!(aims[0] < resolves[0] && aims[1] < resolves[1], "{log:#?}");
    assert_eq!(g.players[1].life, life - 2, "{log:#?}");
    assert_eq!(g.players[1].library.len(), 2, "{log:#?}");
}

/// A target player who gains hexproof before the ability resolves is no longer a legal
/// target (CR 608.2b): the opponent's trigger, put on the stack after ours, resolves first
/// and gives its player hexproof, so our drain does nothing.
#[test]
fn a_target_player_who_gained_hexproof_is_no_longer_a_target() {
    let d0 = prep(&[card("Leech", "{2}{B}", "Creature — Leech", "When this creature enters, target opponent loses 2 life.", Some(("2", "2")))]);
    let d1 = prep(&[card(
        "Warden",
        "{1}{W}",
        "Creature — Human",
        "Whenever a creature an opponent controls enters, put a shield counter on this creature.\nAs long as this creature has a shield counter on it, you have hexproof.",
        Some(("1", "1")),
    )]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    put(&mut g, 1, 0);
    assert!(!g.player_hexproof(1));
    let life = g.players[1].life;
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(g.player_hexproof(1), "{log:#?}");
    assert!(log.iter().any(|l| l.contains("targets P1")), "{log:#?}");
    assert_eq!(g.players[1].life, life, "{log:#?}");
}

/// "Enchant creature you control" and "enchant artifact or non-Aura enchantment" hold for
/// the state-based check too (CR 704.5m: an Aura attached to something it can't enchant
/// goes to the graveyard), as they do for an Aura entering without being cast.
#[test]
fn an_aura_of_your_own_creature_cant_enchant_an_opponents() {
    let d0 = prep(&[
        card("Pact", "{1}{W}", "Enchantment — Aura", "Enchant creature you control\nEnchanted creature gets +1/+1.", None),
        card("Crafting", "{1}{U}", "Enchantment — Aura", "Enchant artifact or non-Aura enchantment\nEnchanted permanent is a 3/3 creature.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Charm", "{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature gets +1/+0.", None),
        card("Relic", "{2}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d0, &d0]);
    let at = |g: &Game, id: u32| g.perms[g.idx(id).unwrap()].clone();
    let (mine, theirs, relic) = (put(&mut g, 0, 2), put(&mut g, 1, 2), put(&mut g, 1, 4));
    // (The Auras as they enter, before state-based actions look at them.)
    let mut aura = |k: u16| {
        let i = g.enter_card(0, k, 0, false).unwrap();
        g.perms[i].clone()
    };
    let (pact, craft, charm) = (aura(0), aura(1), aura(3));
    assert!(g.can_enchant(&pact, &at(&g, mine)));
    assert!(!g.can_enchant(&pact, &at(&g, theirs)), "not a creature its controller controls");
    assert!(g.can_enchant(&craft, &at(&g, relic)));
    assert!(!g.can_enchant(&craft, &charm), "an Aura");
    assert!(g.can_enchant(&charm, &at(&g, theirs)));
}

/// A player with hexproof isn't chosen as a target to begin with (CR 702.11c): the
/// graveyard exile skips the opponent whose Warden has a shield counter.
#[test]
fn a_player_with_hexproof_is_not_chosen_as_a_target() {
    let d0 = prep(&[card("Bog", "{2}{B}", "Creature — Horror", "When this creature enters, exile all cards from target player's graveyard.", Some(("1", "1")))]);
    let d1 = prep(&[card(
        "Warden",
        "{1}{W}",
        "Creature — Human",
        "As long as this creature has a shield counter on it, you have hexproof.",
        Some(("1", "1")),
    )]);
    let mut g = game(&[&d0, &d1, &d1]);
    g.active = 0;
    let w = put(&mut g, 1, 0);
    let i = g.idx(w).unwrap();
    g.perms[i].shield = 1;
    assert!(g.player_hexproof(1) && !g.player_hexproof(2));
    g.players[1].graveyard = vec![0, 0, 0];
    g.players[2].graveyard = vec![0];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(!log.iter().any(|l| l.contains("targets P1")), "{log:#?}");
    assert_eq!(g.players[1].graveyard.len(), 3, "{log:#?}");
    assert!(g.players[2].graveyard.is_empty(), "{log:#?}");
}

/// "Exile all cards from target player's graveyard", "target opponent creates a 5/5 ...
/// token" and "target player draws two cards": the player is chosen as the trigger goes on
/// the stack, then the effect happens to that player.
#[test]
fn more_target_players_are_chosen_as_the_trigger_goes_on_the_stack() {
    let d = prep(&[
        card("Bog", "{2}{B}", "Creature — Horror", "When this creature enters, exile all cards from target player's graveyard.", Some(("1", "1"))),
        card("Herald", "{3}{W}", "Creature — Human", "When this creature enters, target opponent creates a 5/5 black Horror creature token with flying.", Some(("3", "3"))),
        card("Sage", "{2}{U}", "Creature — Human", "When this creature enters, target player draws two cards.", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[1].graveyard = vec![0, 1];
    g.players[0].library = vec![0, 1, 2].into();
    let hand = g.players[0].hand.len();
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 2);
    let log = g.log.take().unwrap();
    let all = |w: &str| log.iter().enumerate().filter(|(_, l)| l.contains(w)).map(|(k, _)| k).collect::<Vec<_>>();
    let (aims, resolves) = (all(" targets P"), all("resolves"));
    assert_eq!(aims.len(), 3, "{log:#?}");
    assert!((0..3).all(|k| aims[k] < resolves[k]), "{log:#?}");
    assert!(g.players[1].graveyard.is_empty(), "{log:#?}");
    assert!(g.perms.iter().any(|x| x.ctrl == 1 && x.p == 5 && x.t == 5), "{log:#?}");
    assert_eq!(g.players[0].hand.len(), hand + 2, "{log:#?}");
}

/// The same with targets chosen on resolution (a wording that doesn't announce yet: the
/// exiled card's controller may search, `ANNOUNCE_NOT_YET`): the ward is paid then, and the bot still keeps the Snare (PR 78 review:
/// Prayer of Binding sacrificed itself and exiled nothing).
#[test]
fn a_sacrifice_ward_paid_on_resolution_keeps_the_source_of_an_exile_until_it_leaves() {
    let d0 = prep(&[
        card("Snare", "{1}{W}", "Creature — Human", "When this creature enters, exile target creature an opponent controls until this creature leaves the battlefield. Its controller may search their library for a basic land card.", Some(("2", "1"))),
        card("Ogre", "{4}", "Creature — Ogre", "", Some(("4", "4"))),
    ]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "Ward—Sacrifice a permanent.", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d1]);
    g.log = Some(Vec::new());
    let giant = put(&mut g, 1, 0);
    let ogres: Vec<u32> = (0..3).map(|_| put(&mut g, 0, 1)).collect();
    let snare = put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let gone = ogres.iter().filter(|&&p| g.idx(p).is_none()).count();
    assert!(g.idx(snare).is_some() && gone == 1, "{log:#?}");
    assert!(g.idx(giant).is_none(), "the Giant is exiled: {log:#?}");
}

/// "Exile up to one target nonland permanent an opponent controls until ~ leaves the
/// battlefield. You gain 2 life" (Prayer of Binding): the life gain doesn't keep the exile
/// from being announced.
#[test]
fn an_exile_until_with_life_gain_is_announced() {
    let d0 = prep(&[card("Prayer", "{3}{W}", "Enchantment", "When this enchantment enters, exile up to one target nonland permanent an opponent controls until this enchantment leaves the battlefield. You gain 2 life.", None)]);
    let d1 = prep(&[card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5")))]);
    let mut g = game(&[&d0, &d1]);
    let giant = put(&mut g, 1, 0);
    let life = g.players[0].life;
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Giant") < at("resolves Prayer"), "{log:#?}");
    assert!(g.idx(giant).is_none(), "{log:#?}");
    assert_eq!(g.players[0].life, life + 2, "{log:#?}");
}

/// "Each" in a trigger condition doesn't keep the target player from announcing ("whenever
/// you draw your second card each turn, target player mills three cards": Master's
/// Councillors). An X counted from the target ("draw X cards, where X is the number of cards
/// put into target player's graveyard ...": Cruel Calculations) announces that player too.
#[test]
fn which_target_player_wordings_announce() {
    let slots = |text: &str| {
        let c = compile::compile(&card("Probe", "{2}", "Artifact", text, None));
        let ab = c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone();
        compile::announce_slots_or_gap(&ab).map(|s| s.len()).ok()
    };
    assert_eq!(slots("Whenever you draw your second card each turn, target player mills three cards."), Some(1));
    // (Two players: one slot of both, Gleaming Splendor.)
    assert_eq!(slots("{2}{W}: Two target players each draw a card."), Some(1));
    assert_eq!(slots("{T}: Draw X cards, where X is the number of cards that were put into target player's graveyard from their library this turn."), Some(1));
}

fn bite_game(victim_text: &str, spell: &str) -> (Game<'static>, u32, u32) {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Forest", 'G'),
        card("Bite", "{1}{G}", "Instant", spell, None),
        card("Bear", "{1}{G}", "Creature — Bear", victim_text, Some(("2", "2"))),
        card("Wurm", "{4}{G}", "Creature — Wurm", "", Some(("5", "5"))),
    ])));
    let mut g = game(&[d, d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    let wurm = put(&mut g, 0, 3);
    let bear = put(&mut g, 1, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, wurm, bear)
}

const QUARREL: &str = "Target creature you control deals damage equal to its power to target creature an opponent controls.";

/// A bite: both targets, ours and theirs, are chosen as the spell is cast (CR 601.2c).
#[test]
fn a_bite_chooses_both_targets_as_it_is_cast() {
    let (mut g, wurm, bear) = bite_game("", QUARREL);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("bite targets Wurm") < at("damage targets Bear"), "{log:#?}");
    assert!(at("damage targets Bear") < at("resolves Bite"), "{log:#?}");
    assert_eq!(log.iter().filter(|l| l.contains("damage targets")).count(), 1, "{log:#?}");
    assert!(g.idx(bear).is_none() && g.idx(wurm).is_some(), "{log:#?}");
}

/// Its creature of theirs became an illegal target (hexproof in response): no damage, as
/// its only other target is ours (CR 608.2b: the bite resolves, but deals no damage).
#[test]
fn a_bite_whose_victim_gained_hexproof_deals_no_damage() {
    let (mut g, _, bear) = bite_game(
        "Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.",
        QUARREL,
    );
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(bear).is_some(), "{log:#?}");
}

/// "Target creature you control gets +X/+X until end of turn. Then it fights up to one
/// target creature you don't control" (Primal Might): the creature it fights is chosen as
/// the spell is cast, so its "becomes the target" hexproof resolves first, and on
/// resolution it is no longer a legal target: the pump happens, the fight doesn't.
#[test]
fn a_pump_then_fight_chooses_both_as_it_is_cast() {
    let (mut g, wurm, bear) = bite_game(
        "Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.",
        "Target creature you control gets +1/+1 until end of turn. Then it fights up to one target creature you don't control.",
    );
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let w = g.idx(wurm).unwrap();
    assert_eq!(g.perms[w].p, 6, "pumped: {log:#?}");
    assert!(g.idx(bear).is_some(), "hexproof in response, no fight: {log:#?}");
}

/// Super-Adaptoid's "choose another target creature" is a target, chosen as the trigger
/// goes on the stack (CR 603.3d): what its targeting sets off resolves first. Here the
/// creature gains hexproof in response and is no longer a legal target, so no keyword is
/// copied (CR 608.2b). Before, nothing was targeted and it copied flying.
#[test]
fn super_adaptoid_targets_the_creature_whose_keywords_it_copies() {
    let db = db();
    let d0 = prep(&[db.get("Super-Adaptoid").unwrap().clone()]);
    let d1 = prep(&[card(
        "Sprite",
        "{1}{U}",
        "Creature — Faerie",
        "Flying\nWhenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.",
        Some(("1", "1")),
    )]);
    let mut g = game(&[&d0, &d1]);
    put(&mut g, 1, 0);
    g.log = Some(Vec::new());
    let a = put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("copies the keywords of target Sprite") < at("resolves Sprite"), "{log:#?}");
    assert!(at("resolves Sprite") < at("none of its targets is legal"), "{log:#?}");
    assert!(!perm(&g, a).has(FLYING), "{log:#?}");
}

/// Garruk, Veiled Butcher's "+2: up to one target creature gets -4/-1 until your next
/// turn" chooses its target as it is activated (CR 602.2b): the creature's "becomes the
/// target" hexproof resolves first, and on resolution it is no longer a legal target.
#[test]
fn garruks_plus_two_chooses_its_target_as_it_is_activated() {
    let db = db();
    let d0 = prep(&[db.get("Garruk, Veiled Butcher").unwrap().clone()]);
    let d1 = prep(&[card(
        "Ox",
        "{2}{G}",
        "Creature — Ox",
        "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.",
        Some(("3", "3")),
    )]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let ox = put(&mut g, 1, 0);
    let garruk = put(&mut g, 0, 0);
    let plus = super::tests::ability_of(&g, garruk, |a| a.trig == Trig::Loyalty(2));
    g.log = Some(Vec::new());
    assert!(g.activate(0, garruk, plus));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("targets Ox")), "{log:#?}");
    assert_eq!(perm(&g, ox).p, 3, "{log:#?}");
}

/// Demolition Field's "destroy target nonbasic land an opponent controls. That land's
/// controller may search ..." chooses its target as it is activated: the land's "becomes
/// the target" hexproof resolves first, and the land survives.
#[test]
fn demolition_field_chooses_its_land_as_it_is_activated() {
    let db = db();
    let d0 = prep(&[db.get("Demolition Field").unwrap().clone(), Card::basic_land("Forest", 'G')]);
    let d1 = prep(&[card(
        "Vault",
        "",
        "Land",
        "{T}: Add {C}.\nWhenever this land becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.",
        None,
    )]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let vault = put(&mut g, 1, 0);
    let field = put(&mut g, 0, 0);
    lands(&mut g, 0, 2, 'G');
    let k = super::tests::ability_of(&g, field, |a| a.text.contains("destroy target nonbasic land"));
    g.log = Some(Vec::new());
    assert!(g.activate(0, field, k));
    let log = g.log.take().unwrap();
    assert!(log.iter().any(|l| l.contains("targets Vault")), "{log:#?}");
    assert!(g.idx(vault).is_some(), "{log:#?}");
}


/// More one-player effects choose their player on announcement (CR 601.2c, 603.3d):
/// "target opponent discards", "target opponent sacrifices", a drain followed by "you gain
/// N life", and "another" in the trigger condition doesn't hold them back. A removal
/// spell's own surveil or Food comes along. A player chosen from what the ability reveals
/// ("that player discards that card") or life gained from what was sacrificed still choose
/// on resolution.
#[test]
fn which_one_player_effects_and_removal_riders_announce() {
    let slots = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        let ab = c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone();
        compile::announce_slots_or_gap(&ab).map(|s| s.len()).ok()
    };
    let art = "Artifact";
    assert_eq!(slots(art, "When this artifact enters, target opponent discards two cards."), Some(1));
    assert_eq!(slots(art, "When this artifact enters, target opponent sacrifices a creature of their choice."), Some(1));
    assert_eq!(
        slots(art, "Whenever another artifact you control is put into a graveyard from the battlefield, target opponent loses 1 life and you gain 1 life."),
        Some(1)
    );
    assert_eq!(slots("Instant", "Destroy target creature. Surveil 1."), Some(1));
    assert_eq!(slots("Instant", "Destroy target creature. Create a Food token."), Some(1));
    assert_eq!(
        slots("Sorcery", "Target opponent reveals their hand. You choose a nonland card from it. That player discards that card."),
        Some(1)
    );
    assert_eq!(
        slots("Sorcery", "Target opponent sacrifices a creature. You gain life equal to that creature's toughness."),
        Some(1) // (since batch 3: the gain reads what was sacrificed)
    );
    // (Since batch 3, "another target creature you control" announces too.)
    assert_eq!(slots(art, "{T}: Another target creature you control gains flying until end of turn."), Some(1));
}

fn player_trigger_game(text: &str) -> (Game<'static>, u32) {
    let d0: &'static Prepared =
        Box::leak(Box::new(prep(&[card("Blade", "{2}{B}", "Artifact", text, None)])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
        card("Opt", "{U}", "Instant", "Draw a card.", None),
    ])));
    let mut g = game(&[d0, d1]);
    let giant = put(&mut g, 1, 0);
    g.players[1].hand = vec![1, 1];
    g.log = Some(Vec::new());
    (g, giant)
}

/// "When ~ enters, target opponent sacrifices a creature of their choice" (Crude Bent
/// Blade): the opponent is chosen as the trigger goes on the stack, then sacrifices.
#[test]
fn an_edict_trigger_announces_its_opponent() {
    let (mut g, giant) = player_trigger_game(
        "When this artifact enters, target opponent sacrifices a creature of their choice.",
    );
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets P1") < at("resolves Blade"), "{log:#?}");
    assert!(g.idx(giant).is_none(), "{log:#?}");
}

/// "When ~ enters, target opponent discards two cards" (HYDRA Infiltration): chosen as the
/// trigger goes on the stack; a player who has left the game by then is no legal target.
#[test]
fn a_discard_trigger_announces_its_opponent() {
    let (mut g, _) =
        player_trigger_game("When this artifact enters, target opponent discards two cards.");
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets P1") < at("resolves Blade"), "{log:#?}");
    assert!(g.players[1].hand.is_empty(), "{log:#?}");
}

/// Taps and attaches choose on announcement too: "tap target creature" (Quake), "... and
/// put a stun counter on it" (Grappling Kraken), "attach it to target creature you control"
/// (Iron Man Armor) with "that creature gains ..." after it. A tap that counts its targets
/// ("one or two", "that many") or an attach followed by its own target ("untap that
/// creature", which the reader takes for a new one) still chooses on resolution.
#[test]
fn which_taps_and_attaches_announce() {
    let slots = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        let ab = c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone();
        compile::announce_slots_or_gap(&ab).map(|s| s.len()).ok()
    };
    let gear = "Artifact — Equipment";
    assert_eq!(slots("Instant", "Tap target creature."), Some(1));
    assert_eq!(
        slots("Creature — Kraken", "Whenever a land you control enters, tap target creature an opponent controls and put a stun counter on it."),
        Some(1)
    );
    assert_eq!(slots(gear, "When this Equipment enters, attach it to target creature you control.\nEquip {2}"), Some(1));
    assert_eq!(
        slots(gear, "When this Equipment enters, attach it to target creature you control. That creature gains indestructible until end of turn.\nEquip {2}"),
        Some(1)
    );
    assert_eq!(slots("Instant", "Tap one or two target creatures."), Some(1)); // (since SIM 42 part 2)
    assert_eq!(slots(gear, "When this Equipment enters, attach it to target creature you control. Untap that creature.\nEquip {2}"), Some(1)); // (since batch 4)
}

/// The creature an Equipment's enters trigger attaches it to is chosen as the trigger goes
/// on the stack (CR 603.3d), and on resolution it must still be ours (CR 608.2b).
#[test]
fn an_attach_trigger_announces_its_creature() {
    let d: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Armor", "{3}", "Artifact — Equipment", "When this Equipment enters, attach it to target creature you control.\nEquipped creature gets +2/+1.\nEquip {2}", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ])));
    let mut g = game(&[d, d]);
    let bear = put(&mut g, 0, 1);
    g.log = Some(Vec::new());
    let armor = put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Bear") < at("resolves Armor"), "{log:#?}");
    let a = g.idx(armor).unwrap();
    assert_eq!(g.perms[a].attached, Some(bear), "{log:#?}");
    assert_eq!(perm(&g, bear).p, 4, "{log:#?}");
}

/// A tap trigger chooses its creature as it goes on the stack; a creature that gains
/// hexproof in response is no longer a legal target and stays untapped.
#[test]
fn a_tap_trigger_announces_its_creature() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Tapper",
        "{2}{U}",
        "Creature — Wizard",
        "When this creature enters, tap target creature an opponent controls.",
        Some(("1", "1")),
    )])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Shy",
        "{1}{G}",
        "Creature — Elf",
        "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.",
        Some(("2", "2")),
    )])));
    let mut g = game(&[d0, d1]);
    let shy = put(&mut g, 1, 0);
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Shy") < at("resolves Shy"), "{log:#?}");
    assert!(at("resolves Shy") < at("none of its targets is legal"), "{log:#?}");
    assert!(!perm(&g, shy).tapped, "hexproof in response: {log:#?}");
}

/// Batch 2 of S3a's long tail: a graveyard return with a mana value limit (Rewrite Regrets),
/// a reveal-and-discard of target opponent (Duress), a tap named in an Equipment's attack
/// trigger (Captain America's Shield), "create a token that's a copy of target creature"
/// (Self-Reflection) and "target creature becomes prepared" (Hexhaven Dueling Arena) choose
/// on announcement. The census leaves out counterspells (they are cast at the spell they
/// counter) and "target" in a trigger ("whenever you cast a spell that targets ...").
#[test]
fn which_batch_two_wordings_announce() {
    let ability = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone()
    };
    let slots = |kind: &str, text: &str| compile::announce_slots_or_gap(&ability(kind, text)).map(|s| s.len()).ok();
    assert_eq!(slots("Sorcery", "Return target creature or planeswalker card with mana value 6 or less from your graveyard to the battlefield."), Some(1));
    assert_eq!(slots("Sorcery", "Return up to one target creature card from your graveyard to your hand."), Some(1));
    assert_eq!(slots("Sorcery", "Target opponent reveals their hand. You choose a noncreature, nonland card from it. That player discards that card."), Some(1));
    assert_eq!(slots("Artifact — Equipment", "Whenever equipped creature attacks, tap target creature defending player controls.\nEquip {2}"), Some(1));
    assert_eq!(slots("Sorcery", "Create a token that's a copy of target creature you control."), Some(1));
    assert_eq!(slots("Land", "{4}, {T}: Target creature becomes prepared."), Some(1));
    assert_eq!(slots("Sorcery", "Create a token that's a copy of target nonland permanent."), None);
    assert!(!compile::targets_on_its_own(&ability("Instant", "Counter target spell.")));
    assert!(!compile::targets_on_its_own(&ability("Creature — Human", "Whenever you cast a spell that targets one or more creatures, those creatures gain flying until end of turn.")));
    assert!(compile::targets_on_its_own(&ability("Instant", "Destroy target creature.")));
}

/// "Create a token that's a copy of target creature" chooses the creature as it is cast;
/// one that gained hexproof in response is no longer a legal target and nothing is copied
/// (CR 608.2b). (Before, the copy was chosen on resolution, ignoring hexproof.)
#[test]
fn a_copy_of_target_creature_is_announced() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Island", 'U'),
        card("Mirror", "{U}", "Sorcery", "Create a token that's a copy of target creature.", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Shy",
        "{1}{G}",
        "Creature — Elf",
        "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.",
        Some(("4", "4")),
    )])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Shy") < at("resolves Shy"), "{log:#?}");
    assert!(at("resolves Shy") < at("none of its targets is legal"), "{log:#?}");
    assert_eq!(g.perms.iter().filter(|x| x.is_creature()).count(), 1, "nothing copied: {log:#?}");
}

/// Batch 3 of S3a: "another target creature you control" (`Game::candidates` keeps the
/// source out), bounce and blink triggers in more wordings, "if it was kicked" enter
/// triggers, removal riders on the removed permanent, "its owner puts it on the top or
/// bottom", and spells whose other abilities choose nothing.
#[test]
fn which_batch_three_wordings_announce() {
    let ability = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone()
    };
    let slots = |kind: &str, text: &str| compile::announce_slots_or_gap(&ability(kind, text)).map(|s| s.len()).ok();
    let cr = "Creature — Human";
    assert_eq!(slots(cr, "{2}, {T}: Another target creature you control gets +2/+0 until end of turn."), Some(1));
    assert_eq!(slots(cr, "{1}, {T}: Another target creature you control with power 2 or less can't be blocked this turn."), Some(1));
    assert_eq!(slots(cr, "When this creature enters, return up to one other target permanent you control to its owner's hand."), Some(1));
    assert_eq!(slots(cr, "Whenever you cast a creature spell, exile up to one other target creature you control, then return that card to the battlefield under its owner's control."), Some(1));
    assert_eq!(slots("Artifact", "When this artifact enters, exile up to one target creature you control. Return that card to the battlefield under its owner's control."), Some(1));
    assert_eq!(slots(cr, "Kicker {4}\nWhen this creature enters, if it was kicked, target player sacrifices a creature."), Some(1));
    assert_eq!(slots(cr, "Kicker {3}\nWhen this creature enters, if it was kicked, return target creature card from your graveyard to the battlefield."), Some(1));
    assert_eq!(slots("Sorcery", "Destroy target creature or enchantment an opponent controls. You lose life equal to that permanent's mana value."), Some(1));
    assert_eq!(slots("Instant", "Destroy target creature. If it wasn't attacking, its controller draws a card."), Some(1));
    assert_eq!(slots("Instant", "Target creature's owner puts it on their choice of the top or bottom of their library."), Some(1));
    // (Our fighter and its opponent, one slot of two ids: Yoshimaru.)
    assert_eq!(slots(cr, "When this creature enters, another target creature you control fights up to one target creature an opponent controls."), Some(1));
    // A spell whose other abilities choose nothing announces its first.
    let two = compile::compile(&card("Probe", "{2}{R}", "Sorcery", "Probe deals 2 damage to target creature.\nYou may discard a card. If you do, draw a card.", None));
    assert!(two.abilities.iter().filter(|a| matches!(a.trig, Trig::Spell)).count() > 1);
    assert!(compile::announced_spell(&two).is_some());
    let both = compile::compile(&card("Probe", "{2}{R}", "Sorcery", "Probe deals 2 damage to target creature.\nYou may discard a card. If you do, Probe deals 1 damage to target creature.", None));
    assert!(compile::announced_spell(&both).is_none());
}

/// A spell with a second ability that targets nothing ("... deals 2 damage to target
/// creature. You may discard a card. If you do, draw a card"): the target is chosen as it
/// is cast, and when that target is no longer legal the whole spell doesn't resolve - the
/// second ability doesn't happen either (CR 608.2b).
#[test]
fn a_spell_with_an_untargeted_second_ability_announces_and_fizzles_whole() {
    fizzles_whole("Blast deals 2 damage to target creature.\nYou may discard a card. If you do, draw a card.");
    // (A mandatory second ability too: the bot can't just decline it.)
    fizzles_whole("Blast deals 2 damage to target creature.\nDraw a card.");
}

fn fizzles_whole(blast: &str) {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Blast", "{R}", "Sorcery", blast, None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Shy",
        "{1}{G}",
        "Creature — Elf",
        "Whenever this creature becomes the target of a spell or ability an opponent controls, it gains hexproof until end of turn.",
        Some(("4", "4")),
    )])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'R');
    put(&mut g, 1, 0);
    g.players[0].hand = vec![1, 0];
    g.players[0].library = vec![0, 0, 0].into();
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Shy") < at("resolves Shy"), "{log:#?}");
    assert!(at("resolves Shy") < at("none of its targets is legal"), "{log:#?}");
    assert_eq!(g.players[0].library.len(), 3, "no loot: {log:#?}");
    assert_eq!(g.perms.iter().find(|x| x.is_creature()).map(|x| x.damage), Some(0), "{log:#?}");
}

/// The bot's copy-of-target pick passes over a creature it can't target (hexproof) to the
/// best one it can, instead of copying nothing.
#[test]
fn a_copy_of_target_creature_skips_a_hexproof_best_pick() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Island", 'U'),
        card("Mirror", "{U}", "Sorcery", "Create a token that's a copy of target creature.", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Warded", "{5}{G}", "Creature — Wurm", "Hexproof", Some(("8", "8"))),
        card("Plain", "{1}{G}", "Creature — Elf", "", Some(("3", "3"))),
    ])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    put(&mut g, 1, 0);
    put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let mine: Vec<(i16, i16)> = g.perms.iter().filter(|x| x.ctrl == 0 && x.is_creature()).map(|x| (x.p, x.t)).collect();
    assert_eq!(mine, vec![(3, 3)], "{log:#?}");
}

/// Batch 4 of S3a: one graveyard card exiled, a Saga chapter's discard, riders that choose
/// nothing after a bounce or a return, counters on two targets, "you may pay {B}. If you
/// do, target player ...", "attach it ... Untap that creature".
#[test]
fn which_batch_four_wordings_announce() {
    let ability = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone()
    };
    let slots = |kind: &str, text: &str| compile::announce_slots_or_gap(&ability(kind, text)).map(|s| s.len()).ok();
    let cr = "Creature — Human";
    assert_eq!(slots(cr, "When this creature enters, exile up to one target card from a graveyard."), Some(1));
    assert_eq!(slots("Artifact", "{G}: Exile target card from a graveyard. If it was a creature card, put a +1/+1 counter on this artifact and you gain 1 life."), Some(1));
    assert_eq!(slots("Enchantment — Saga", "(As this Saga enters and after your draw step, add a lore counter.)\nI — Target opponent reveals their hand. You choose a nonland card from it. That player discards that card.\nII — You gain 2 life."), Some(1));
    assert_eq!(slots(cr, "When this creature enters, return up to one other target permanent you control to its owner's hand. If you do, put a +1/+1 counter on this creature."), Some(1));
    assert_eq!(slots(cr, "{T}: Return another target permanent you control to its owner's hand. Activate only during your turn."), Some(1));
    assert_eq!(slots("Sorcery", "Return target permanent card from your graveyard to your hand. You gain 4 life."), Some(1));
    assert_eq!(slots("Sorcery", "Put a +1/+1 counter on each of one or two target creatures."), Some(1));
    assert_eq!(slots(cr, "Whenever this creature dies, you may pay {B}. If you do, target player loses 2 life and you gain 2 life."), Some(1));
    assert_eq!(slots("Artifact — Equipment", "When this Equipment enters, attach it to target creature you control. Untap that creature.\nEquip {2}"), Some(1));
    // (A sacrifice paid as it resolves still chooses then.)
    assert_eq!(slots(cr, "When this creature enters, you may sacrifice another creature. If you do, target player loses 2 life."), None);
}

/// "Put a +1/+1 counter on each of one or two target creatures": both chosen as it is
/// cast, both get a counter.
#[test]
fn counters_on_two_targets_are_announced() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Forest", 'G'),
        card("Twin", "{G}", "Sorcery", "Put a +1/+1 counter on each of one or two target creatures.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1")))])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'G');
    put(&mut g, 0, 2);
    put(&mut g, 0, 2);
    put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets") < at("resolves Twin"), "{log:#?}");
    let bears: Vec<i16> = g.perms.iter().filter(|x| x.ctrl == 0 && x.is_creature()).map(|x| x.counters).collect();
    assert_eq!(bears, vec![1, 1], "{log:#?}");
}

/// "When ~ enters, you may pay {B}. If you do, target player loses 2 life": the player is
/// chosen as the trigger goes on the stack (CR 603.3d), the payment happens on resolution.
/// With a spare Swamp it pays and the target loses 2; with no mana nothing happens.
#[test]
fn a_pay_trigger_announces_its_player_and_pays_on_resolution() {
    for swamps in [1, 0] {
        let d0: &'static Prepared = Box::leak(Box::new(prep(&[
            card(
                "Blade",
                "{2}{B}",
                "Artifact",
                "When this artifact enters, you may pay {B}. If you do, target player loses 2 life.",
                None,
            ),
            Card::basic_land("Swamp", 'B'),
        ])));
        let d1: &'static Prepared = Box::leak(Box::new(prep(&[card(
            "Giant",
            "{4}{G}",
            "Creature — Giant",
            "",
            Some(("5", "5")),
        )])));
        let mut g = game(&[d0, d1]);
        lands(&mut g, 0, swamps, 'B');
        let life = g.players[1].life;
        g.log = Some(Vec::new());
        put(&mut g, 0, 0);
        let log = g.log.take().unwrap();
        let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
        assert!(at("targets P1") < at("resolves Blade"), "{swamps}: {log:#?}");
        let want = if swamps == 1 { life - 2 } else { life };
        assert_eq!(g.players[1].life, want, "{swamps}: {log:#?}");
    }
}

/// The several-target shapes (SIM 42): a player and a creature (Panther Pounce), three
/// damage targets none twice (Drakuseth), one -X/-X pick per opponent with X from the
/// game (Hapatra), and the damaged player's permanent (Trygon Predator).
#[test]
fn which_several_target_wordings_announce() {
    let ability = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone()
    };
    let slots = |kind: &str, text: &str| compile::announce_slots_or_gap(&ability(kind, text)).map(|s| s.len()).ok();
    let cr = "Creature — Dragon";
    assert_eq!(slots("Instant", "Target player investigates. Target creature gets +1/+0 and gains flying until end of turn. Untap it."), Some(3));
    assert_eq!(slots(cr, "Whenever this creature attacks, it deals 4 damage to any target and 3 damage to each of up to two other targets."), Some(3));
    assert_eq!(slots(cr, "When this creature enters, for each opponent, put X -1/-1 counters on up to one target creature that player controls, where X is the greatest mana value among cards in your graveyard."), Some(1));
    assert_eq!(slots(cr, "Whenever this creature deals combat damage to a player, you may destroy target artifact or enchantment that player controls."), Some(1));
    // (Not a player the source hit: still chosen on resolution.)
    assert_eq!(slots(cr, "Whenever a creature you control deals combat damage to a player, destroy target artifact that player controls."), None);
    // (Damage divided among targets is one amount: not yet.)
    assert_eq!(slots("Sorcery", "This spell deals 5 damage divided as you choose among any number of targets."), None);
}

/// "Target player investigates. Target creature gets +1/+0 and gains flying until end of
/// turn. Untap it." (Panther Pounce): both chosen as it is cast (CR 601.2c); the Clue is
/// the targeted player's.
#[test]
fn a_player_and_a_creature_are_announced_together() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Plains", 'W'),
        card("Pounce", "{W}", "Instant", "Target player investigates. Target creature gets +1/+0 and gains flying until end of turn. Untap it.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ])));
    let mut g = game(&[d0, d0]);
    g.active = 0;
    lands(&mut g, 0, 1, 'W');
    let bear = put(&mut g, 0, 2);
    let i = g.idx(bear).unwrap();
    g.perms[i].tapped = true;
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets P0") < at("resolves Pounce"), "{log:#?}");
    assert!(at("targets Bear") < at("resolves Pounce"), "{log:#?}");
    let b = perm(&g, bear);
    assert!(b.p == 3 && b.has(FLYING) && !b.tapped, "{log:#?}");
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count(), 1, "a Clue: {log:#?}");
}

/// "It deals 4 damage to any target and 3 damage to each of up to two other targets"
/// (Drakuseth): three different targets, all chosen as the trigger goes on the stack.
#[test]
fn three_damage_targets_are_announced_none_twice() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Drake",
        "{4}{R}{R}{R}",
        "Creature — Dragon",
        "When this creature enters, it deals 4 damage to any target and 3 damage to each of up to two other targets.",
        Some(("4", "4")),
    )])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))])));
    let mut g = game(&[d0, d1]);
    let ogres: Vec<u32> = (0..3).map(|_| put(&mut g, 1, 0)).collect();
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let resolves = log.iter().position(|l| l.contains("resolves Drake")).unwrap_or_else(|| panic!("{log:#?}"));
    // (The log folds repeated lines: "(x3)".)
    let announced: usize = log[..resolves]
        .iter()
        .filter(|l| l.contains("targets Ogre"))
        .map(|l| l.split("(x").nth(1).and_then(|r| r.trim_end_matches(')').parse().ok()).unwrap_or(1))
        .sum();
    assert_eq!(announced, 3, "{log:#?}");
    assert!(ogres.iter().all(|&o| g.idx(o).is_none()), "each Ogre took one share: {log:#?}");
}

/// "For each opponent, put X -1/-1 counters on up to one target creature that player
/// controls, where X is the greatest mana value among cards in your graveyard" (Hapatra):
/// one creature of each opponent, chosen as the trigger goes on the stack.
#[test]
fn per_opponent_shrink_with_x_from_the_graveyard_is_announced() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Fang", "{2}{B}{B}{G}", "Creature — Human Cleric", "When this creature enters, for each opponent, put X -1/-1 counters on up to one target creature that player controls, where X is the greatest mana value among cards in your graveyard.", Some(("3", "2"))),
        card("Husk", "{2}{B}", "Creature — Zombie", "", Some(("2", "2"))),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))])));
    let mut g = game(&[d0, d1, d1]);
    g.players[0].graveyard = vec![1];
    let a = put(&mut g, 1, 0);
    let b = put(&mut g, 2, 0);
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Ogre") < at("resolves Fang"), "{log:#?}");
    assert!(g.idx(a).is_none() && g.idx(b).is_none(), "three counters each: {log:#?}");
}

fn spark_game(elf_text: &str) -> (Game<'static>, u32, u32) {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Mountain", 'R'),
        card("Spark", "{R}", "Sorcery", "Spark deals 3 damage divided as you choose among one, two, or three targets.", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Elf", "{G}", "Creature — Elf", elf_text, Some(("1", "1"))),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'R');
    let elf = put(&mut g, 1, 0);
    let bear = put(&mut g, 1, 1);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    (g, elf, bear)
}

/// "3 damage divided as you choose among one, two, or three targets": the targets and the
/// split are chosen as it is cast (CR 601.2d) - 1 to the Elf, 2 to the Bear.
#[test]
fn divided_damage_is_announced_with_its_split() {
    let (mut g, elf, bear) = spark_game("");
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Elf") < at("resolves Spark"), "{log:#?}");
    assert!(at("targets Bear") < at("resolves Spark"), "{log:#?}");
    assert!(g.idx(elf).is_none() && g.idx(bear).is_none(), "{log:#?}");
    assert_eq!(g.players[1].life, 30, "{log:#?}");
}

/// A target of divided damage that is illegal as it resolves gets nothing, and its share
/// isn't dealt to anything else (CR 608.2b): the Elf turns hexproof, the Bear still takes 2.
#[test]
fn an_illegal_divided_target_keeps_its_share() {
    let (mut g, elf, bear) =
        spark_game("Whenever this creature becomes the target of a spell, it gains hexproof until end of turn.");
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    assert!(g.idx(elf).is_some(), "hexproof in response: {log:#?}");
    assert!(g.idx(bear).is_none(), "{log:#?}");
    assert_eq!(g.players[1].life, 30, "the Elf's 1 goes nowhere: {log:#?}");
    assert!(log.iter().any(|l| l.contains("no longer legal")), "{log:#?}");
}

/// SIM 42 part 2 one-offs: one player for a draw and its loss (Ancestral Craving), a counter and
/// "target player gains 2 life" (Meager Meal), a tap of one or two (Gaze in Wonder), a
/// graveyard exile followed by "each opponent loses 2 life" (Gollum the Abandoned), and
/// divided damage (Gandalf, Chandra).
#[test]
fn which_sim_42_part_2_wordings_announce() {
    let ability = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone()
    };
    let slots = |kind: &str, text: &str| compile::announce_slots_or_gap(&ability(kind, text)).map(|s| s.len()).ok();
    let cr = "Creature — Halfling";
    assert_eq!(slots("Instant", "Target player draws three cards and loses 3 life."), Some(2));
    assert_eq!(slots("Sorcery", "Put a +1/+1 counter on up to one target creature. Target player gains 2 life."), Some(2));
    assert_eq!(slots("Instant", "Tap one or two target creatures."), Some(1));
    assert_eq!(slots(cr, "When this creature enters, exile up to one target card from an opponent's graveyard. Each opponent loses 2 life."), Some(1));
    assert_eq!(slots(cr, "When this creature enters, it deals 3 damage divided as you choose among one, two, or three targets."), Some(1));
    assert_eq!(slots("Sorcery", "This spell deals 8 damage divided as you choose among any number of target creatures and/or planeswalkers."), Some(1));
    // (A reflexive "when you do" still chooses as it resolves.)
    assert_eq!(slots(cr, "When this creature enters, you may sacrifice it. When you do, it deals 7 damage divided as you choose among any number of target creatures."), None);
}

/// "Target player draws three cards and loses 3 life": one player, chosen as it is cast,
/// draws and loses (the bot names itself).
#[test]
fn a_draw_and_its_loss_go_to_one_announced_player() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Swamp", 'B'),
        card("Craving", "{B}", "Instant", "Target player draws three cards and loses 3 life.", None),
    ])));
    let mut g = game(&[d0, d0]);
    g.active = 0;
    lands(&mut g, 0, 1, 'B');
    g.players[0].hand = vec![1];
    g.players[0].library = vec![0; 20].into();
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets P0") < at("resolves Craving"), "{log:#?}");
    assert_eq!(g.players[0].hand.len(), 3, "{log:#?}");
    assert_eq!(g.players[0].life, 27, "{log:#?}");
    assert_eq!(g.players[1].life, 30, "{log:#?}");
}

/// "Exile up to one target card from an opponent's graveyard. Each opponent loses 2 life"
/// (Gollum the Abandoned): the card is chosen as the trigger goes on the stack.
#[test]
fn a_graveyard_exile_with_a_drain_is_announced() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Gollum",
        "{2}{B}",
        "Creature — Halfling",
        "When this creature enters, exile up to one target card from an opponent's graveyard. Each opponent loses 2 life.",
        Some(("2", "2")),
    )])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))])));
    let mut g = game(&[d0, d1]);
    g.players[1].graveyard = vec![0];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Ogre in P1's graveyard") < at("resolves Gollum"), "{log:#?}");
    assert!(g.players[1].graveyard.is_empty() && g.players[1].exile.len() == 1, "{log:#?}");
    assert_eq!(g.players[1].life, 28, "{log:#?}");
}

/// "Tap one or two target creatures" (Gaze in Wonder): both chosen as it is cast, both
/// tapped.
#[test]
fn a_tap_of_two_targets_is_announced() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Plains", 'W'),
        card("Gaze", "{W}", "Instant", "Tap one or two target creatures.", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'W');
    let a = put(&mut g, 1, 0);
    let b = put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets") < at("resolves Gaze"), "{log:#?}");
    assert!(perm(&g, a).tapped && perm(&g, b).tapped, "{log:#?}");
}

/// "Whenever ~ deals combat damage to a player, you may destroy target artifact or
/// enchantment that player controls" (Trygon Predator): "that player" is the one it hit
/// as the ability triggered (CR 603.7c), not any player it hit earlier this turn (a first
/// combat, before an extra one).
#[test]
fn that_player_is_the_one_hit_as_it_triggered() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Trygon",
        "{1}{G}{U}",
        "Creature — Beast",
        "Flying\nWhenever this creature deals combat damage to a player, you may destroy target artifact or enchantment that player controls.",
        Some(("2", "3")),
    )])));
    // (P1's is worth more to the bot: only "that player" keeps it off P1's.)
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Relic", "{6}", "Artifact", "{T}: Draw a card.", None)])));
    let d2: &'static Prepared = Box::leak(Box::new(prep(&[card("Trinket", "{1}", "Artifact", "", None)])));
    let mut g = game(&[d0, d1, d2]);
    let trygon = put(&mut g, 0, 0);
    let r1 = put(&mut g, 1, 0);
    let r2 = put(&mut g, 2, 0);
    let i = g.idx(trygon).unwrap();
    // It hit P1 in the first combat; this trigger is for P2, in the second.
    g.perms[i].hit_turn = 0b110;
    let ability = g.players[0].cards[0]
        .abilities
        .iter()
        .position(|a| a.text.contains("that player controls"))
        .unwrap() as u16;
    g.log = Some(Vec::new());
    g.pending.push(Pending {
        ctrl: 0,
        source: Some(trygon),
        card: (0, 0),
        back: false,
        ability,
        snapshot: None,
        subject: Some(trygon),
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: Some(2),
        reflexive: false,
    });
    g.run_pending();
    let log = g.log.take().unwrap();
    assert!(g.idx(r1).is_some(), "not P1's: {log:#?}");
    assert!(g.idx(r2).is_none(), "P2's: {log:#?}");
}

/// Two Trygon triggers, each for the player its Trygon hit: the second to resolve checks
/// its target with its own "that player", not the one the first left behind (CR 608.2b).
#[test]
fn each_trigger_checks_its_target_with_its_own_that_player() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Trygon",
        "{1}{G}{U}",
        "Creature — Beast",
        "Flying\nWhenever this creature deals combat damage to a player, you may destroy target artifact or enchantment that player controls.",
        Some(("2", "3")),
    )])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Relic", "{3}", "Artifact", "", None)])));
    let mut g = game(&[d0, d1, d1]);
    let a = put(&mut g, 0, 0);
    let b = put(&mut g, 0, 0);
    let r1 = put(&mut g, 1, 0);
    let r2 = put(&mut g, 2, 0);
    let ability = g.players[0].cards[0]
        .abilities
        .iter()
        .position(|x| x.text.contains("that player controls"))
        .unwrap() as u16;
    for (src, p) in [(a, 1u8), (b, 2u8)] {
        let i = g.idx(src).unwrap();
        g.perms[i].hit_turn = 1 << p;
        g.pending.push(Pending {
            ctrl: 0,
            source: Some(src),
            card: (0, 0),
            back: false,
            ability,
            snapshot: None,
            subject: Some(src),
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: false,
            that_player: Some(p),
            reflexive: false,
        });
    }
    g.log = Some(Vec::new());
    g.run_pending();
    let log = g.log.take().unwrap();
    assert!(g.idx(r1).is_none() && g.idx(r2).is_none(), "both destroyed: {log:#?}");
    assert_eq!(g.ext.that_player, None, "nothing left behind: {log:#?}");
}

/// "When ~ enters, you may discard a card. When you do, ~ deals 2 damage to any target"
/// (Tether Technician): once the card is discarded, the reflexive trigger goes on the
/// stack and chooses its target then (CR 603.12), and deals its damage as it resolves.
#[test]
fn a_reflexive_trigger_announces_after_the_payment() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Tech", "{2}{R}", "Creature — Human", "When this creature enters, you may discard a card. When you do, this creature deals 2 damage to any target.", Some(("2", "2"))),
        card("Junk", "{5}", "Artifact", "", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Elf", "{G}", "Creature — Elf", "{T}: Add {G}.", Some(("2", "2")))])));
    let mut g = game(&[d0, d1]);
    let elf = put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    let paid = at("reflexive trigger");
    let aimed = log.iter().rposition(|l| l.contains("targets Elf") || l.contains("damage aimed at")).unwrap_or_else(|| panic!("{log:#?}"));
    let resolves = log.iter().rposition(|l| l.contains("resolves Tech: when you do") || l.contains("resolves Tech")).unwrap();
    assert!(paid < aimed && aimed < resolves, "{log:#?}");
    assert!(g.players[0].hand.is_empty(), "discarded: {log:#?}");
    assert!(g.idx(elf).is_none() || g.players[1].life == 28, "2 damage dealt: {log:#?}");
}

/// Declined (nothing to discard): no reflexive trigger, nothing chosen, nothing dealt.
#[test]
fn an_unpaid_reflexive_trigger_never_triggers() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Tech",
        "{2}{R}",
        "Creature — Human",
        "When this creature enters, you may discard a card. When you do, this creature deals 2 damage to any target.",
        Some(("2", "2")),
    )])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Elf", "{G}", "Creature — Elf", "", Some(("2", "2")))])));
    let mut g = game(&[d0, d1]);
    let elf = put(&mut g, 1, 0);
    g.players[0].hand.clear();
    g.log = Some(Vec::new());
    put(&mut g, 0, 0);
    let log = g.log.take().unwrap();
    assert!(!log.iter().any(|l| l.contains("reflexive trigger")), "{log:#?}");
    assert!(g.idx(elf).is_some() && g.players[1].life == 30, "{log:#?}");
}

/// Reflexive triggers (CR 603.12) whose part after "when you do" announces: after a cost
/// paid as it resolves, after effects, and the plan counters' own.
#[test]
fn which_reflexive_parts_announce() {
    let view = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        let a = c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone();
        compile::reflexive_view(&a).map(|v| compile::announce_slots_or_gap(&v).map(|s| s.len()))
    };
    let cr = "Creature — Human";
    assert_eq!(view(cr, "Whenever this creature attacks, you may pay {1}. When you do, put a +1/+1 counter on target creature."), Some(Ok(1)));
    assert_eq!(view(cr, "When this creature enters, you may discard a card. When you do, this creature deals 2 damage to any target."), Some(Ok(1)));
    assert_eq!(view(cr, "Whenever this creature is dealt damage, put a +1/+1 counter on it. When you do, it deals damage equal to the number of +1/+1 counters on it to any other target."), Some(Ok(1)));
    assert_eq!(view("Instant", "Create two 1/1 blue Faerie creature tokens with flying. When you do, tap target creature an opponent controls."), Some(Ok(1)));
    // (The sacrificed creature's power: carried by the trigger, Bolg of the North.)
    assert_eq!(view(cr, "When this creature enters, you may sacrifice another creature. When you do, this creature deals damage equal to that creature's power to another target creature."), Some(Ok(1)));
    // (Anything else of what was paid: still all on resolution.)
    assert_eq!(view(cr, "When this creature enters, you may sacrifice another creature. When you do, this creature deals damage equal to the sacrificed creature's toughness to any target."), None);
    // (The plan counters' reflexive abilities are abilities of their own.)
    let plan = |text: &str| {
        let c = compile::compile(&card("Plan", "{2}", "Enchantment — Plan", text, None));
        let a = c.abilities.iter().find(|a| a.text.contains("target")).unwrap().clone();
        compile::announce_slots_or_gap(&a).map(|s| s.len()).ok()
    };
    assert_eq!(plan("Whenever a land you control enters, put a plan counter on this enchantment.\nWhen the fourth plan counter is put on this enchantment, sacrifice it. When you do, put an indestructible counter on target creature you control."), Some(1));
    assert_eq!(plan("Whenever you cast a noncreature spell, put a plan counter on this enchantment.\nWhen the fourth plan counter is put on this enchantment, sacrifice it. When you do, it deals 7 damage divided as you choose among one or two targets."), Some(1));
}

/// "Create two 1/1 Faerie tokens with flying. When you do, tap target creature an opponent
/// controls" (Faebloom Trick): the tokens first, then the reflexive trigger chooses the
/// creature as it goes on the stack and taps it.
#[test]
fn a_reflexive_trigger_after_effects_announces() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Island", 'U'),
        card("Trick", "{U}", "Instant", "Create two 1/1 blue Faerie creature tokens with flying. When you do, tap target creature an opponent controls.", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))])));
    let mut g = game(&[d0, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    let ogre = put(&mut g, 1, 0);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("reflexive trigger") < at("targets Ogre"), "{log:#?}");
    assert!(perm(&g, ogre).tapped, "{log:#?}");
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count(), 2, "{log:#?}");
}

/// "When the fourth plan counter is put on ~, sacrifice it. When you do, put an
/// indestructible counter on target creature you control" (Claim the Kingdom): chosen once
/// it is sacrificed, as its trigger goes on the stack.
#[test]
fn a_plan_counter_reflexive_announces_its_creature() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        card("Claim", "{1}{G}", "Enchantment — Plan", "Whenever a land you control enters, put a plan counter on this enchantment.\nWhen the fourth plan counter is put on this enchantment, sacrifice it. When you do, put an indestructible counter on target creature you control.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ])));
    let mut g = game(&[d0, d0]);
    let claim = put(&mut g, 0, 0);
    let bear = put(&mut g, 0, 1);
    g.log = Some(Vec::new());
    let i = g.idx(claim).unwrap();
    g.add_other_counters_raw(i, 4);
    g.run_pending();
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(g.idx(claim).is_none(), "sacrificed: {log:#?}");
    assert!(at("targets Bear") < at("resolves Claim"), "{log:#?}");
    assert!(perm(&g, bear).has(INDESTRUCTIBLE), "{log:#?}");
}

/// League one-offs in SIM 43: River's Rebuke (one player, all their nonland permanents),
/// Old Fat Spider's chapter I (hexproof while the Saga stays), Beorn's trample counter,
/// Rite of Replication kicked (five copies of one target).
#[test]
fn which_league_one_offs_announce() {
    let ability = |kind: &str, text: &str| {
        let c = compile::compile(&card("Probe", "{2}", kind, text, None));
        c.abilities.iter().filter(|a| a.text.contains("target")).last().unwrap().clone()
    };
    let slots = |kind: &str, text: &str| compile::announce_slots_or_gap(&ability(kind, text)).map(|s| s.len()).ok();
    assert_eq!(slots("Sorcery", "Return all nonland permanents target player controls to their owner's hand."), Some(1));
    assert_eq!(slots("Enchantment — Saga", "(As this Saga enters and after your draw step, add a lore counter.)\nI — Target creature you control gains hexproof for as long as this Saga remains on the battlefield.\nII — Draw a card."), Some(1));
    assert_eq!(slots("Creature — Bear", "At the beginning of combat on your turn, put a trample counter on up to one target creature you control. It becomes a Bear in addition to its other types."), Some(1));
    assert_eq!(slots("Sorcery", "Kicker {5}\nCreate a token that's a copy of target creature. If this spell was kicked, create five of those tokens instead."), Some(5));
    assert_eq!(slots("Enchantment — Saga", "(As this Saga enters and after your draw step, add a lore counter.)\nI — Draw a card.\nII — Draw a card.\nIII — Choose target creature you control. Until end of turn, double its power and toughness and it gains trample."), Some(1));
    assert_eq!(slots("Creature — Human Wizard", "Whenever you cast a noncreature spell, exile another target nonland, nontoken permanent. Return that card to the battlefield under its owner's control at the beginning of the next end step."), Some(1));
    assert_eq!(slots("Legendary Creature — Snake Wizard", "When Hapatra enters, for each opponent, tap up to one target creature that player controls. Put a stun counter on each of those creatures. (If a permanent with a stun counter would become untapped, remove one from it instead.)"), Some(1));
}

/// "Return all nonland permanents target player controls to their owner's hand": the
/// player is chosen as it is cast, and only that player's permanents go.
#[test]
fn a_mass_bounce_announces_its_player() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Island", 'U'),
        card("Rebuke", "{U}", "Sorcery", "Return all nonland permanents target player controls to their owner's hand.", None),
    ])));
    let d1: &'static Prepared = Box::leak(Box::new(prep(&[card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))])));
    let mut g = game(&[d0, d1, d1]);
    g.active = 0;
    lands(&mut g, 0, 1, 'U');
    let a = put(&mut g, 1, 0);
    let b = put(&mut g, 2, 0);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    let p = if g.idx(a).is_none() { 1 } else { 2 };
    assert!(at(&format!("targets P{p}")) < at("resolves Rebuke"), "{log:#?}");
    assert!(g.idx(a).is_none() != g.idx(b).is_none(), "one player's only: {log:#?}");
}

/// Rite of Replication kicked: one target, announced as it is cast; five copies of it.
#[test]
fn a_kicked_copy_spell_announces_one_target_for_five() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[
        Card::basic_land("Island", 'U'),
        card("Rite", "{U}", "Sorcery", "Kicker {1}\nCreate a token that's a copy of target creature. If this spell was kicked, create five of those tokens instead.", None),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ])));
    let mut g = game(&[d0, d0]);
    g.active = 0;
    lands(&mut g, 0, 2, 'U');
    put(&mut g, 0, 2);
    g.players[0].hand = vec![1];
    g.log = Some(Vec::new());
    assert!(g.cast(0, Src::Hand(0), CastOpts { kicker: true, ..Default::default() }));
    let log = g.log.take().unwrap();
    let at = |w: &str| log.iter().position(|l| l.contains(w)).unwrap_or_else(|| panic!("{w}: {log:#?}"));
    assert!(at("targets Bear") < at("resolves Rite"), "{log:#?}");
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count(), 5, "{log:#?}");
}

/// A reflexive trigger triggers only if its action was performed (CR 603.12): no counter
/// can go on a creature that died, so "when you do" never triggers.
#[test]
fn a_reflexive_trigger_needs_its_action_done() {
    let d0: &'static Prepared = Box::leak(Box::new(prep(&[card(
        "Brute",
        "{2}{R}",
        "Creature — Ogre",
        "When this creature dies, put a +1/+1 counter on this creature. When you do, it deals 3 damage to target opponent.",
        Some(("3", "3")),
    )])));
    let mut g = game(&[d0, d0]);
    let b = put(&mut g, 0, 0);
    let life = g.players[1].life;
    g.log = Some(Vec::new());
    let i = g.idx(b).unwrap();
    g.destroy(i);
    g.run_pending();
    g.sba();
    let log = g.log.take().unwrap();
    assert_eq!(g.players[1].life, life, "no counter, no trigger: {log:#?}");
    assert!(!log.iter().any(|l| l.contains("reflexive trigger")), "{log:#?}");
}
