//! Special rules (`Effect::Rule` labels) that the coverage report counts as played exactly:
//! one test per label that had none, with a real card that carries it.

#![allow(unused_imports)]
use super::tests::*;
use super::*;
use crate::card::Card;

fn ogre() -> Card {
    card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3")))
}

/// Bojuka Bog: "exile all cards from target player's graveyard" - one player's, all of it.
#[test]
fn bojuka_bog_exiles_one_players_whole_graveyard() {
    let db = db();
    let d = prep(&[db.get("Bojuka Bog").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d, &d]);
    g.active = 0;
    g.players[1].graveyard = vec![1, 1, 1];
    g.players[2].graveyard = vec![1];
    put(&mut g, 0, 0);
    assert!(g.players[1].graveyard.is_empty(), "the fuller graveyard is exiled");
    assert_eq!(g.players[1].exile.len(), 3);
    assert_eq!(g.players[2].graveyard, vec![1], "only one player's");
}

/// Scavenging Ooze: "exile target card from a graveyard. If it was a creature card, put a
/// +1/+1 counter on ~ and you gain 1 life" - nothing extra for a noncreature card.
#[test]
fn scavenging_ooze_grows_only_on_creature_cards() {
    let db = db();
    let d = prep(&[
        db.get("Scavenging Ooze").unwrap().clone(),
        ogre(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ooze = put(&mut g, 0, 0);
    let k = ability(&d, 0, "exile target card");
    g.players[1].graveyard = vec![2];
    fire(&mut g, ooze, k);
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!((perm(&g, ooze).p, g.players[0].life), (2, 30), "a land: no counter, no life");
    g.players[1].graveyard = vec![1];
    fire(&mut g, ooze, k);
    assert_eq!((perm(&g, ooze).p, g.players[0].life), (3, 31));
}

/// Burrog Befuddler: "target creature an opponent controls gets -1/-0 until end of turn".
#[test]
fn burrog_befuddler_weakens_an_opposing_creature_for_the_turn() {
    let db = db();
    let d = prep(&[db.get("Burrog Befuddler").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let theirs = put(&mut g, 1, 1);
    let mine = put(&mut g, 0, 1);
    put(&mut g, 0, 0);
    assert_eq!(perm(&g, theirs).p, 2);
    assert_eq!(perm(&g, mine).p, 3, "not our own");
    g.cleanup(0);
    assert_eq!(perm(&g, theirs).p, 3, "until end of turn");
}

/// Gate Colossus: "whenever a Gate you control enters, you may put ~ from your graveyard on
/// top of your library" - from the graveyard only, onto the top.
#[test]
fn gate_colossus_goes_from_the_graveyard_to_the_top_of_the_library() {
    let db = db();
    let d = prep(&[
        db.get("Gate Colossus").unwrap().clone(),
        card("Gate", "", "Land — Gate", "{T}: Add {C}.", None),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1, 1].into();
    g.players[0].graveyard = vec![0];
    let k = ability(&d, 0, "top of your library");
    fire_card(&mut g, 0, k, None);
    assert!(g.players[0].graveyard.is_empty());
    assert_eq!(g.players[0].library.last(), Some(&0), "on top (the end is the top)");
}

/// Vivien Reid's emblem: "creatures you control get +2/+2 and have vigilance, trample, and
/// indestructible" - creatures that come later too.
#[test]
fn vivien_reids_emblem_covers_later_creatures() {
    let db = db();
    let d = prep(&[db.get("Vivien Reid").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let viv = put(&mut g, 0, 0);
    let k = ability(&d, 0, "emblem");
    fire(&mut g, viv, k);
    let later = put(&mut g, 0, 1);
    let x = perm(&g, later);
    assert_eq!((x.p, x.t), (5, 5));
    assert!(x.has(VIGILANCE) && x.has(TRAMPLE) && x.has(INDESTRUCTIBLE));
    let theirs = put(&mut g, 1, 1);
    assert_eq!(perm(&g, theirs).p, 3, "only ours");
}

/// Harmless Offering: "target opponent gains control of target permanent you control".
#[test]
fn harmless_offering_gives_a_permanent_away() {
    let db = db();
    let d = prep(&[db.get("Harmless Offering").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let ours = put(&mut g, 0, 1);
    fire_card(&mut g, 0, ability(&d, 0, "gains control"), None);
    assert_eq!(perm(&g, ours).ctrl, 1);
    assert_eq!(perm(&g, ours).owner, 0);
}

/// Mossborn Hydra: "whenever a land you control enters, double the number of +1/+1
/// counters on ~".
#[test]
fn mossborn_hydra_doubles_its_counters_on_landfall() {
    let db = db();
    let d = prep(&[
        db.get("Mossborn Hydra").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let hydra = put(&mut g, 0, 0);
    let c0 = perm(&g, hydra).counters;
    assert!(c0 > 0, "enters with a counter");
    put(&mut g, 0, 1);
    assert_eq!(perm(&g, hydra).counters, c0 * 2);
}

/// Biogenic Upgrade: "distribute three +1/+1 counters among one, two, or three target
/// creatures, then double the number of +1/+1 counters on each of those creatures" - six
/// in all on creatures that had none.
#[test]
fn biogenic_upgrade_distributes_then_doubles() {
    let db = db();
    let d = prep(&[db.get("Biogenic Upgrade").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let a = put(&mut g, 0, 1);
    let b = put(&mut g, 0, 1);
    fire_card(&mut g, 0, ability(&d, 0, "distribute"), None);
    let total = perm(&g, a).counters + perm(&g, b).counters;
    assert_eq!(total, 6);
}

/// Immersturm Predator: "whenever ~ becomes tapped, exile up to one target card from a
/// graveyard and put a +1/+1 counter on ~".
#[test]
fn immersturm_predator_exiles_a_graveyard_card_when_tapped() {
    let db = db();
    let d = prep(&[db.get("Immersturm Predator").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let pred = put(&mut g, 0, 0);
    g.players[1].graveyard = vec![1];
    let i = g.idx(pred).unwrap();
    g.perms[i].tapped = true;
    g.became_tapped(pred);
    g.run_pending();
    g.sba();
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(perm(&g, pred).counters, 1);
}

/// Confiscate: "you control enchanted permanent" - for as long as Confiscate stays on the
/// battlefield; when it leaves, control goes back (CR 611.3a).
#[test]
fn confiscate_gives_control_back_when_it_leaves() {
    let db = db();
    let d = prep(&[db.get("Confiscate").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let theirs = put(&mut g, 1, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.attach_aura(i, theirs);
    g.run_pending();
    g.sba();
    let aura = g.perms[i].id;
    assert_eq!(perm(&g, theirs).ctrl, 0, "stolen");
    let i = g.idx(aura).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.sba();
    assert_eq!(perm(&g, theirs).ctrl, 1, "back to its owner's controller");
}

/// Jace's Machinations at the end of an opponent's turn: empower Jace 8, then the Jace's
/// loyalty ability right away (its "any time you could cast an instant"), once that turn.
#[test]
fn jaces_machinations_lets_the_jace_act_at_instant_speed() {
    let db = db();
    let d = prep(&[
        db.get("Jace's Machinations").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 0, 3, 'U');
    g.players[0].hand = vec![0];
    let library = g.players[0].library.len();
    ai::end_of_turn(&mut g, 0, true);
    let jace = g.perms.iter().find(|x| x.tok == Tok::Jace).expect("Jace");
    assert_eq!(jace.loyalty_turn, g.ext.turn_no + 1, "activated on the opponent's turn");
    assert!(jace.loyalty < 8, "a minus ability: loyalty {}", jace.loyalty);
    assert!(
        g.players[0].library.len() < library || !g.players[0].graveyard.is_empty(),
        "it drew or surveilled"
    );
}

/// Beorn's Hospitality: "becomes a Bear creature in addition to its other types and gains
/// "power and toughness are each equal to the number of lands you control"" - a Bear, and
/// its size follows the lands.
#[test]
fn beorns_hospitality_becomes_a_bear_that_grows_with_lands() {
    let db = db();
    let d = prep(&[
        db.get("Beorn's Hospitality").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 3, 'G');
    let b = put(&mut g, 0, 0);
    fire(&mut g, b, ability(&d, 0, "becomes a bear"));
    let x = perm(&g, b);
    assert!(x.is_creature() && x.subtypes.iter().any(|s| s == "bear"), "{:?}", x.subtypes);
    assert_eq!((x.p, x.t), (3, 3));
    put(&mut g, 0, 1);
    // Four lands, and its own landfall counter on the only creature we have.
    assert_eq!(perm(&g, b).p, 5);
}


// ------------------------------------------------------------ layer 2: control effects

/// Resolves the spell at index `idx` of player `p`'s list as `p`'s.
fn resolve_as(g: &mut Game, p: usize, idx: u16) {
    g.pending.push(Pending {
        ctrl: p as u8,
        source: None,
        card: (p as u8, idx),
        back: false,
        ability: 0,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    g.sba();
}

fn control_deck() -> Prepared {
    let db = db();
    prep(&[
        db.get("Confiscate").unwrap().clone(),
        ogre(),
        card(
            "Act",
            "{2}{R}",
            "Sorcery",
            "Gain control of target creature until end of turn. Untap that creature. It gains haste until end of turn.",
            None,
        ),
    ])
}

/// The latest control effect wins and the earlier one takes over when it ends (CR 613.7):
/// P0 Confiscates P1's Ogre, P1 takes it back until end of turn; at the cleanup it is P0's
/// again, and P1's when Confiscate leaves.
#[test]
fn control_effects_apply_in_timestamp_order() {
    let d = control_deck();
    let mut g = game(&[&d, &d]);
    g.active = 1;
    let ogre = put(&mut g, 1, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    let aura = g.perms[i].id;
    g.attach_aura(i, ogre);
    assert_eq!(perm(&g, ogre).ctrl, 0);
    resolve_as(&mut g, 1, 2);
    assert_eq!(perm(&g, ogre).ctrl, 1, "the later effect wins");
    g.cleanup(1);
    assert_eq!(perm(&g, ogre).ctrl, 0, "until end of turn ended: Confiscate's again");
    let i = g.idx(aura).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.sba();
    assert_eq!(perm(&g, ogre).ctrl, 1, "no effect left: its first controller");
}

/// An earlier effect ending doesn't undo a later one: P0 Confiscates P1's Ogre, P2 takes it
/// until end of turn, Confiscate leaves - P2 keeps it to the cleanup, then P1 has it.
#[test]
fn an_earlier_control_effect_ending_leaves_the_later_one() {
    let d = control_deck();
    let mut g = game(&[&d, &d, &d]);
    g.active = 2;
    let ogre = put(&mut g, 1, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    let aura = g.perms[i].id;
    g.attach_aura(i, ogre);
    resolve_as(&mut g, 2, 2);
    assert_eq!(perm(&g, ogre).ctrl, 2);
    let i = g.idx(aura).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.sba();
    assert_eq!(perm(&g, ogre).ctrl, 2, "the threaten effect still holds");
    g.cleanup(2);
    assert_eq!(perm(&g, ogre).ctrl, 1);
}

/// Once each turn, whoever's turn it is (CR 606.3): a Jace used on our turn can act again
/// on the next opponent's turn with Jace's Machinations.
#[test]
fn a_loyalty_ability_is_once_each_turn_not_once_per_own_turn() {
    let db = db();
    let d = prep(&[
        db.get("Jace's Machinations").unwrap().clone(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 1;
    lands(&mut g, 0, 3, 'U');
    g.players[0].hand = vec![0];
    ai::end_of_turn(&mut g, 0, true);
    let jace = g.perms.iter().position(|x| x.tok == Tok::Jace).expect("Jace");
    let k = g.abilities_of(&g.perms[jace]).iter().position(|a| matches!(a.trig, Trig::Loyalty(_))).unwrap();
    assert!(g.activation_cost(0, jace, k).is_none(), "used this turn");
    g.begin_turn_extra();
    assert!(g.activation_cost(0, jace, k).is_some(), "a new turn, not ours");
    assert!(g.may_respond(0) || g.players[0].px.jace_instant != g.ext.turn_no);
}

/// "Hard to block": "can't be blocked by creatures with power 2 or less" (Old Fat Spider),
/// "by Walls" (Juggernaut), "by tokens" (Duskwatch Hunter).
#[test]
fn hard_to_block_wordings_keep_the_right_blockers_out() {
    let db = db();
    let d = prep(&[
        db.get("Old Fat Spider").unwrap().clone(),
        db.get("Juggernaut").unwrap().clone(),
        db.get("Duskwatch Hunter").unwrap().clone(),
        card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        ogre(),
        card("Wall", "{1}{W}", "Creature — Wall", "Defender", Some(("0", "6"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let spider = put(&mut g, 0, 0);
    let jugg = put(&mut g, 0, 1);
    let hunter = put(&mut g, 0, 2);
    let bear = put(&mut g, 1, 3);
    let ogre_ = put(&mut g, 1, 4);
    let wall = put(&mut g, 1, 5);
    let tok = token(&mut g, 1, 3);
    let can = |g: &Game, b: u32, a: u32| g.can_block(g.idx(b).unwrap(), g.idx(a).unwrap());
    assert!(!can(&g, bear, spider), "power 2: can't block the Spider");
    assert!(can(&g, ogre_, spider), "power 3 can");
    assert!(!can(&g, wall, jugg), "a Wall can't block Juggernaut");
    assert!(can(&g, ogre_, jugg));
    assert!(!can(&g, tok, hunter), "a token can't block Duskwatch Hunter");
    assert!(can(&g, ogre_, hunter));
}

/// "Until end of turn, ~ becomes a Dinosaur Hero with base power and toughness 3/5"
/// (Reptil): the types last until the cleanup too (CR 205.1b, 514.2).
#[test]
fn types_a_permanent_becomes_until_end_of_turn_go_at_the_cleanup() {
    let db = db();
    let d = prep(&[
        db.get("Reptil, Dinomorpher").unwrap().clone(),
        db.get("I Am Iron Man").unwrap().clone(),
        ogre(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let reptil = put(&mut g, 0, 0);
    fire(&mut g, reptil, ability(&d, 0, "3/5"));
    let x = perm(&g, reptil);
    assert_eq!((x.p, x.t), (3, 5));
    assert!(x.subtypes.iter().any(|s| s == "dinosaur") && x.subtypes.iter().any(|s| s == "hero"));
    let ogre_ = put(&mut g, 0, 2);
    fire_card(&mut g, 1, ability(&d, 1, "artifact creature"), None);
    let grown = [reptil, ogre_].into_iter().find(|&id| perm(&g, id).is(T_ARTIFACT));
    assert!(grown.is_some(), "an artifact creature until end of turn");
    g.recalc();
    assert!(grown.is_some_and(|id| perm(&g, id).is(T_ARTIFACT)), "still after a recalc");
    g.cleanup(0);
    let x = perm(&g, reptil);
    assert_eq!((x.p, x.t), (1, 2));
    assert!(!x.subtypes.iter().any(|s| s == "dinosaur"), "{:?}", x.subtypes);
    assert!(x.subtypes.iter().any(|s| s == "hero"), "printed Hero stays");
    assert!(!perm(&g, grown.unwrap()).is(T_ARTIFACT));
}

/// A permanent that is a copy of another player's card, exiled "until the next end step",
/// comes back as its own card (CR 707.2, 400.7): the copied card's reference belongs to
/// another player's card list, so returning it used to read past the end of its owner's
/// list (peer-field panic on SIM 23, Wiccan, Rising Magician blinking a copy).
#[test]
fn a_blinked_copy_comes_back_as_its_own_card() {
    let blink = card(
        "Blink",
        "{0}",
        "Sorcery",
        "Exile up to one target creature you control. If you do, return it to the battlefield under its owner's control at the beginning of the next end step.",
        None,
    );
    let mut cards = vec![blink];
    for k in 0..5 {
        cards.push(card(&format!("Filler {k}"), "{G}", "Creature — Elf", "", Some(("1", "1"))));
    }
    cards.push(card(
        "Big Model",
        "{4}{G}",
        "Creature — Beast",
        "When this creature enters, draw a card.",
        Some(("6", "6")),
    ));
    let d0 = prep(&cards);
    let d1 = prep(&[card("Wisp", "{W}", "Creature — Spirit", "", Some(("0", "1")))]);
    let mut g = game(&[&d0, &d1]);
    g.active = 0;
    let w = put(&mut g, 1, 0);
    let i = g.idx(w).unwrap();
    g.become_copy(i, (0, 6), false, CopyEnds::Never, false);
    g.perms[i].ctrl = 0; // (the bot blinks its own creature)
    g.recalc();
    assert_eq!(perm(&g, w).p, 6, "a copy of the 6/6");
    g.players[0].hand = vec![0];
    g.players[0].library = vec![1; 10].into();
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.idx(w).is_none(), "exiled");
    assert!(g.players[1].exile.contains(&0), "its own card is in its owner's exile");
    g.run_delayed(Phase::End);
    g.sba();
    let back = g.perms.iter().find(|x| x.card == Some((1, 0))).expect("Wisp comes back");
    assert_eq!((back.ctrl, back.p), (1, 0), "as itself, under its owner's control");
    assert!(g.players[1].exile.is_empty());
}

/// Maximum hand size effects apply in timestamp order (CR 402.2, 613.7): the later one
/// decides, whichever is larger. Necrodominance after a "no maximum hand size" artifact
/// makes it five; the artifact after Necrodominance lifts the limit again.
#[test]
fn hand_size_effects_apply_in_timestamp_order() {
    let db = db();
    let d = prep(&[
        db.get("Necrodominance").unwrap().clone(),
        card("Vessel", "{2}", "Artifact", "You have no maximum hand size.", None),
        card("Ringlet", "{2}", "Artifact", "Your maximum hand size is ten.", None),
    ]);
    let mut g = game(&[&d, &d]);
    assert_eq!(g.max_hand_size(0), 7);
    let v = put(&mut g, 0, 1);
    assert_eq!(g.max_hand_size(0), usize::MAX);
    let n = put(&mut g, 0, 0);
    assert_eq!(g.max_hand_size(0), 5, "Necrodominance is later");
    let t = put(&mut g, 0, 2);
    assert_eq!(g.max_hand_size(0), 10, "the latest sets ten");
    for id in [v, n, t] {
        let i = g.idx(id).unwrap();
        g.leave(i, Zone::Graveyard, false);
    }
    let n = put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    assert_eq!(g.max_hand_size(0), usize::MAX, "the artifact is later now");
    let i = g.idx(n).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.players[0].px.no_max_hand = g.stamp();
    put(&mut g, 0, 0);
    assert_eq!(g.max_hand_size(0), 5, "a later Necrodominance beats an earlier spell's effect too");
}

/// Echo copies target ability of ours on the stack (CR 707.10), not the last one that
/// resolved: with the Medic's ability waiting on the stack, the copy gains 3 life, though
/// the Scribe's draw resolved more recently.
#[test]
fn echo_copies_the_ability_on_the_stack() {
    let db = db();
    let d = prep(&[
        db.get("Echo, Perceptive Prodigy").unwrap().clone(),
        card("Medic", "{W}", "Creature — Human Cleric", "{T}: You gain 3 life.", Some(("1", "1"))),
        card("Scribe", "{U}", "Creature — Human Wizard", "{T}: Draw a card.", Some(("1", "1"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 10].into();
    let echo = put(&mut g, 0, 0);
    let medic = put(&mut g, 0, 1);
    let scribe = put(&mut g, 0, 2);
    let draw = ability_of(&g, scribe, |a| a.text.contains("draw a card"));
    fire(&mut g, scribe, draw);
    assert!(g.players[0].last_ability.is_some(), "the Scribe's draw resolved");
    let gain = ability_of(&g, medic, |a| a.text.contains("gain 3 life"));
    let i = g.idx(medic).unwrap();
    let waiting = Pending {
        ctrl: 0,
        source: Some(medic),
        card: g.perms[i].card.unwrap(),
        back: false,
        ability: gain as u16,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    };
    g.stack.push(StackItem { id: 900, ctrl: 0, kind: StackKind::Ability(waiting) });
    let life = g.players[0].life;
    let hand = g.players[0].hand.len();
    let k = ability_of(&g, echo, |a| a.text.contains("copy target"));
    fire(&mut g, echo, k);
    assert_eq!(g.players[0].life, life + 3, "the copy of the Medic's ability");
    assert_eq!(g.players[0].hand.len(), hand, "not the Scribe's");
    assert_eq!(g.stack.len(), 1, "the original still waits");
}

/// 'Planeswalkers you control have "[-2]: ..."' (Way of the Deathbringer, Way of the
/// Wildspeaker): a planeswalker of ours activates the granted loyalty
/// ability, paying its own loyalty, once each turn like its other loyalty abilities
/// (CR 606.3, 613.1f).
#[test]
fn granted_loyalty_abilities_are_paid_by_a_planeswalker() {
    let db = db();
    for (way, cost, what) in [
        ("Way of the Deathbringer", 2, "Beast"),
        ("Way of the Wildspeaker", 4, "Beast"),
    ] {
        let wisp = card("Wisp", "{W}", "Creature — Spirit", "", Some(("1", "1")));
        let d = prep(&[db.get(way).unwrap().clone(), wisp]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        let w = put(&mut g, 0, 0);
        put(&mut g, 0, 1);
        let jace = g
            .perms
            .iter()
            .find(|x| x.is(T_PLANESWALKER))
            .map(|x| x.id)
            .expect("empower made a Jace");
        let before = perm(&g, jace).loyalty;
        let k = ability_of(&g, w, |a| matches!(a.trig, Trig::Loyalty(_)));
        assert!(g.activate(0, w, k), "{way}");
        assert_eq!(perm(&g, jace).loyalty, before - cost, "{way}: the Jace pays");
        assert!(
            g.perms.iter().any(|x| x.ctrl == 0 && g.perm_name(x).contains(what)),
            "{way}: its token: {:?}", g.perms.iter().map(|x| g.perm_name(x).to_string()).collect::<Vec<_>>()
        );
        assert!(g.activation_plan(0, g.idx(w).unwrap(), k).is_none(), "{way}: the Jace has used its loyalty this turn");
    }
}

/// Theorist's Proxy: "{U}, sacrifice ~: the next spell you cast this turn can't be
/// countered" - the opponent's Counterspell can't counter that spell, and can counter the
/// one after it.
#[test]
fn theorists_proxy_protects_the_next_spell() {
    let db = db();
    let d = prep(&[
        db.get("Theorist's Proxy").unwrap().clone(),
        db.get("Counterspell").unwrap().clone(),
        card("Kraken", "{4}{U}{U}", "Creature — Kraken", "", Some(("9", "9"))),
        db.get("Island").unwrap().clone(),
    ]);
    let krakens = |g: &Game| g.perms.iter().filter(|x| g.perm_name(x) == "Kraken").count();
    let setup = |proxy: bool| {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 13, 'U');
        lands(&mut g, 1, 2, 'U');
        g.players[1].hand = vec![1];
        if proxy {
            let p = put(&mut g, 0, 0);
            let k = ability_of(&g, p, |a| a.text.contains("can't be countered"));
            assert!(g.activate(0, p, k));
            assert!(g.idx(p).is_none(), "sacrificed");
        }
        g.players[0].hand = vec![2, 2];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        g
    };
    let g = setup(false);
    assert!(g.players[1].hand.is_empty() && krakens(&g) == 0, "without the Proxy the Kraken is countered");
    let mut g = setup(true);
    assert_eq!(g.players[1].hand, vec![1], "no Counterspell on the protected Kraken");
    assert_eq!(krakens(&g), 1);
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    assert!(g.players[1].hand.is_empty() && krakens(&g) == 1, "the next one can be countered again");

}

/// Old Fat Spider Can't See Me, chapter II: "prevent all damage that would be dealt by up
/// to one target creature for as long as ~ remains on the battlefield" - the opponent's
/// creature deals no damage until the Saga leaves (CR 615.1, 611.2b).
#[test]
fn old_fat_spider_stops_a_creatures_damage_while_it_stays() {
    let db = db();
    let d = prep(&[db.get("Old Fat Spider Can't See Me").unwrap().clone(), ogre()]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let saga = put(&mut g, 0, 0);
    let brute = put(&mut g, 1, 1);
    let k = ability_of(&g, saga, |a| a.text.starts_with("ii"));
    fire(&mut g, saga, k);
    assert!(perm(&g, brute).has(NO_DAMAGE_BY), "its damage is prevented");
    let i = g.idx(saga).unwrap();
    g.leave(i, Zone::Graveyard, false);
    g.recalc();
    assert!(!perm(&g, brute).has(NO_DAMAGE_BY), "until the Saga leaves");
}

/// The Prismatic Piper as a commander is the colour its deck chose (CR 903.3d): Andrew's
/// Gandalf deck picks blue, so the Piper is blue and adds blue to the commanders' colour
/// identity (Command Tower).
#[test]
fn the_prismatic_piper_is_its_chosen_colour() {
    let db = db();
    let mut deck = crate::deck::Deck::new("Piper");
    deck.commander = Some("Gandalf, Goblins' Bane".into());
    deck.partner = Some(crate::deck::PIPER.into());
    deck.piper_color = Some('U');
    deck.cards.insert("Island".into(), 30);
    let d = Prepared::new(&deck, &db);
    let blue = crate::card::ColorSet::from_char('U').0;
    let piper = d.cards.iter().find(|c| c.name == crate::deck::PIPER).unwrap();
    assert_eq!((piper.colors, piper.identity), (blue, blue));
    let g = game(&[&d, &d]);
    assert_ne!(g.players[0].px.identity & blue, 0, "blue is in the identity");
}

/// Sphinx's Approach: "a deck can have any number of cards named ~" - the singleton and
/// copy limits don't apply to it, as for basic lands (CR 903.5b, 100.2a).
#[test]
fn any_number_cards_are_exempt_from_singleton() {
    let db = db();
    let rules = crate::db::Rules { enforce_collection: false, ..crate::db::Rules::default() };
    assert!(rules.singleton);
    let coll = crate::db::Collection::new(std::path::PathBuf::new(), Default::default());
    let mut deck = crate::deck::Deck::new("Sphinx");
    deck.commander = Some("Thanos, the Mad Titan".into());
    deck.add("Sphinx's Approach", 4);
    deck.add("Counterspell", 2);
    let msgs: Vec<String> = deck.validate(&db, &coll, &rules).into_iter().map(|p| p.message).collect();
    assert!(!msgs.iter().any(|m| m.contains("Sphinx's Approach") && m.contains("singleton")), "{msgs:?}");
    assert!(msgs.iter().any(|m| m.contains("Counterspell") && m.contains("singleton")), "{msgs:?}");
}

/// Blasphemous Edict: "you may pay {B} rather than pay this spell's mana cost if there are
/// thirteen or more creatures on the battlefield" (an alternative cost, CR 118.9) - one
/// Swamp casts it with thirteen creatures out, not with twelve.
#[test]
fn blasphemous_edict_costs_b_with_thirteen_creatures() {
    let db = db();
    let d = prep(&[db.get("Blasphemous Edict").unwrap().clone(), ogre(), db.get("Swamp").unwrap().clone()]);
    for (n, castable) in [(12, false), (13, true)] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 1, 'B');
        for k in 0..n {
            put(&mut g, k % 2, 1);
        }
        g.players[0].hand = vec![0];
        assert_eq!(g.can_cast(0, Src::Hand(0), CastOpts::default()), castable, "{n} creatures");
    }
}

/// Yuriko, Blade of the Mighty: "during combat, players can't cast spells or activate
/// abilities that aren't mana abilities" - nobody casts during combat, everyone can after.
#[test]
fn yuriko_stops_spells_during_combat() {
    let db = db();
    let d = prep(&[
        db.get("Yuriko, Blade of the Mighty").unwrap().clone(),
        db.get("Giant Growth").unwrap().clone(),
        db.get("Forest").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    put(&mut g, 0, 0);
    lands(&mut g, 1, 1, 'G');
    g.players[1].hand = vec![1];
    g.in_combat = true;
    assert!(!g.can_cast(1, Src::Hand(0), CastOpts::default()), "not during combat");
    g.in_combat = false;
    assert!(g.can_cast(1, Src::Hand(0), CastOpts::default()), "after combat");
}

/// The other granted loyalty abilities ("planeswalkers you control have \"[+N]/[-N]: ...\""):
/// a planeswalker of ours activates each, paying or gaining its own loyalty, and the effect
/// happens once (CR 606.3, 613.1f).
#[test]
fn every_granted_loyalty_ability_is_activated_by_a_planeswalker() {
    let db = db();
    // (card, loyalty change, what to check)
    for (name, delta) in [
        ("Way of the Healer", -2),
        ("Way of the Pyromancer", 1),
        ("Way of the Warlord", -4),
        ("Way of the Cryomancer", -3),
        ("Sanctum Lurker", 2),
        ("Kiora of Salt and Sand", -8),
        ("Avatar of Burgeoning Echoes", -10),
    ] {
        let wisp = card("Wisp", "{W}", "Creature — Spirit", "", Some(("1", "1")));
        let jace = card("Jace, Tester", "{2}{U}", "Legendary Planeswalker — Jace", "", None);
        let d = prep(&[db.get(name).unwrap().clone(), wisp, jace, Card::basic_land("Forest", 'G')]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 3, 'G');
        let src = put(&mut g, 0, 0);
        put(&mut g, 0, 1);
        let opp = put(&mut g, 1, 1);
        let j = match g.perms.iter().find(|x| x.is(T_PLANESWALKER)).map(|x| x.id) {
            Some(j) => j,
            None => put(&mut g, 0, 2),
        };
        let i = g.idx(j).unwrap();
        g.perms[i].loyalty = 12;
        let life = g.players[1].life;
        let tokens = g.perms.len();
        let k = ability_of(&g, src, |a| matches!(a.trig, Trig::Loyalty(_)));
        assert!(g.activate(0, src, k), "{name}");
        assert_eq!(perm(&g, j).loyalty as i32, 12 + delta, "{name}: the planeswalker pays");
        match name {
            // (A token's name is its subtypes unless it is named; only Cadet is a 2/2
            // colourless Wizard Soldier in the pool, so the same-name test can't confuse it.)
            "Way of the Healer" => assert!(
                g.perms.iter().any(|x| x.ctrl == 0
                    && x.tok != Tok::None
                    && (x.p, x.t) == (2, 2)
                    && x.subtypes.iter().any(|s| s == "wizard")
                    && x.subtypes.iter().any(|s| s == "soldier")),
                "{name}: {:?}",
                g.perms.iter().map(|x| (g.perm_name(x), x.subtypes.clone())).collect::<Vec<_>>()
            ),
            "Way of the Pyromancer" => assert_eq!(g.players[0].pool, 1, "{name}"),
            "Way of the Warlord" => {
                assert_eq!(g.players[1].life, life - 2, "{name}");
                assert!(g.idx(opp).is_none(), "{name}: 2 damage to the 1/1");
            }
            "Way of the Cryomancer" => assert_eq!(g.players[0].copy_next.len(), 1, "{name}"),
            "Sanctum Lurker" => assert_eq!(g.players[1].life, life - 1, "{name}"),
            "Kiora of Salt and Sand" => assert!(g.perms.len() > tokens, "{name}: a token"),
            _ => {}
        }
        assert!(g.activation_plan(0, g.idx(src).unwrap(), k).is_none(), "{name}: once a turn");
    }
}

// ------------------------------------------------------------ layer 7b: base power and toughness

/// "Sets base power/toughness" (CR 613.4b): the new base is layer 7b, so +1/+1 counters and
/// pumps (7c) still apply on top; a later base-setting effect wins (timestamp order); an
/// "until end of turn" one ends at the cleanup, taking the types it added with it.
#[test]
fn base_power_and_toughness_setters_are_layer_7b() {
    let db = db();
    let rock = card("Rock", "{2}", "Artifact", "", None);
    let d = prep(&[
        db.get("Multiply by Zero").unwrap().clone(),
        ogre(),
        db.get("Mirkwood Meditator").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        db.get("Moon Girl and Devil Dinosaur").unwrap().clone(),
        db.get("Reptil, Dinomorpher").unwrap().clone(),
        db.get("I Am Iron Man").unwrap().clone(),
        rock,
        db.get("Puppet Crafting").unwrap().clone(),
        db.get("Galion, Elvenking's Butler").unwrap().clone(),
    ]);

    // Multiply by Zero: 0/0 on the base; a +1/+1 counter keeps it alive as a 1/1.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let a = put(&mut g, 1, 1);
    resolve_as(&mut g, 0, 0);
    assert!(g.idx(a).is_none(), "a 0/0 dies");
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let b = put(&mut g, 1, 1);
    let i = g.idx(b).unwrap();
    g.perms[i].counters = 1;
    g.recalc();
    resolve_as(&mut g, 0, 0);
    assert_eq!((perm(&g, b).p, perm(&g, b).t), (1, 1), "0/0 base plus its counter");
    g.cleanup(0);
    assert_eq!((perm(&g, b).p, perm(&g, b).t), (4, 4), "until end of turn");

    // Mirkwood Meditator: a land entering makes it 4/2 until end of turn.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let m = put(&mut g, 0, 2);
    let base = (perm(&g, m).p, perm(&g, m).t);
    put(&mut g, 0, 3);
    assert_eq!((perm(&g, m).p, perm(&g, m).t), (4, 2), "landfall");
    let i = g.idx(m).unwrap();
    g.perms[i].counters = 1;
    g.recalc();
    assert_eq!((perm(&g, m).p, perm(&g, m).t), (5, 3), "counters apply on top");
    g.cleanup(0);
    assert_eq!((perm(&g, m).p, perm(&g, m).t), (base.0 + 1, base.1 + 1));

    // Moon Girl and Devil Dinosaur: the second card drawn in a turn makes them 6/6 trample.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1, 1, 1].into();
    let mg = put(&mut g, 0, 4);
    g.draw(0, 1);
    g.run_pending();
    assert_ne!((perm(&g, mg).p, perm(&g, mg).t), (6, 6), "one card is not two");
    g.draw(0, 1);
    g.run_pending();
    assert_eq!((perm(&g, mg).p, perm(&g, mg).t), (6, 6), "the second card");
    assert!(perm(&g, mg).has(compile::TRAMPLE));

    // Reptil: {3} 3/5 Dinosaur Hero with vigilance and reach, then {6} 6/6 trample: the
    // later one sets the base, the keywords of both stay.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 9, 'G');
    let r = put(&mut g, 0, 5);
    let k3 = ability(&d, 5, "{3}:");
    let k6 = ability(&d, 5, "{6}:");
    assert!(g.activate(0, r, k3));
    let x = perm(&g, r);
    assert_eq!((x.p, x.t), (3, 5));
    assert!(x.has(compile::VIGILANCE) && x.has(compile::REACH));
    assert!(x.subtypes.iter().any(|s| s == "dinosaur"), "{:?}", x.subtypes);
    assert!(g.activate(0, r, k6));
    let x = perm(&g, r);
    assert_eq!((x.p, x.t), (6, 6), "timestamp order");
    assert!(x.has(compile::TRAMPLE) && x.has(compile::REACH));
    g.cleanup(0);
    assert!(!perm(&g, r).subtypes.iter().any(|s| s == "dinosaur"), "types end too");

    // I Am Iron Man on a noncreature artifact: a 4/4 flying artifact creature this turn.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let rk = put(&mut g, 0, 7);
    resolve_as(&mut g, 0, 6);
    let x = perm(&g, rk);
    assert!(x.is_creature() && x.has(compile::FLYING), "becomes a creature");
    assert_eq!((x.p, x.t), (4, 4));
    g.cleanup(0);
    assert!(!perm(&g, rk).is_creature(), "until end of turn");

    // Puppet Crafting: the enchanted artifact is a 5/5 Construct creature while it stays.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let rk = put(&mut g, 0, 7);
    let i = g.enter_card(0, 8, 0, false).unwrap();
    g.perms[i].attached = Some(rk);
    g.run_pending();
    g.recalc();
    let x = perm(&g, rk);
    assert!(x.is_creature() && x.is(T_ARTIFACT), "in addition to its other types");
    assert_eq!((x.p, x.t), (5, 5));
    assert!(x.subtypes.iter().any(|s| s == "construct"));
    let pc = g.perms[i].id;
    let j = g.idx(pc).unwrap();
    g.perms.remove(j);
    g.recalc();
    let x = perm(&g, rk);
    assert!(!x.is_creature() && !x.subtypes.iter().any(|s| s == "construct"), "gone with the Aura");

    // Galion: the other creature's base becomes Galion's power and toughness as it is then.
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let gal = put(&mut g, 0, 9);
    let o = put(&mut g, 0, 1);
    let i = g.idx(gal).unwrap();
    g.perms[i].counters = 3;
    g.recalc();
    let (gp, gt) = (perm(&g, gal).p, perm(&g, gal).t);
    fire(&mut g, gal, ability(&d, 9, "whenever ~ attacks"));
    assert_eq!((perm(&g, o).p, perm(&g, o).t), (gp, gt), "Galion's power with its counters");
    let i = g.idx(gal).unwrap();
    g.perms[i].counters = 0;
    g.recalc();
    assert_eq!(perm(&g, o).p, gp, "locked in as it resolved");
    g.cleanup(0);
    assert_eq!((perm(&g, o).p, perm(&g, o).t), (3, 3));
}

/// Sorcerous Spyglass: "activated abilities of sources with the chosen name can't be
/// activated unless they're mana abilities" - a source anywhere, not only a permanent: a
/// card with that name can't be cycled from a hand or use its graveyard ability either.
#[test]
fn sorcerous_spyglass_stops_the_named_cards_abilities_in_every_zone() {
    let db = db();
    let cycler = card("Brightwing", "{3}{U}", "Creature — Bird", "Flying\nCycling {2}", Some(("2", "2")));
    let ghoul = card(
        "Gravecrawl Ghoul",
        "{1}{B}",
        "Creature — Zombie",
        "{2}{B}: Return ~ from your graveyard to the battlefield tapped.",
        Some(("2", "1")),
    );
    let d = prep(&[
        db.get("Sorcerous Spyglass").unwrap().clone(),
        cycler,
        ghoul,
        Card::basic_land("Swamp", 'B'),
    ]);
    // A hand ability ("{B}, discard ~: ...") of the named card stops too.
    {
        let proft = db.get("Proft, Sinister Mastermind").unwrap().clone();
        let d = prep(&[
            db.get("Sorcerous Spyglass").unwrap().clone(),
            proft,
            Card::basic_land("Swamp", 'B'),
            ogre(),
        ]);
        let mut g = game(&[&d, &d]);
        g.active = 1;
        lands(&mut g, 1, 2, 'B');
        put(&mut g, 0, 3);
        g.players[1].hand = vec![1];
        let k = ability(&d, 1, "{b}, discard ~");
        assert!(g.hand_activation_cost(1, 0, k).is_some(), "before the Spyglass");
        let glass = put(&mut g, 0, 0);
        let i = g.idx(glass).unwrap();
        g.perms[i].named = Some((1, 1));
        g.recalc();
        assert!(g.hand_activation_cost(1, 0, k).is_none(), "the named card's hand ability");
    }
    for named in [1u16, 2] {
        let mut g = game(&[&d, &d]);
        g.active = 1;
        lands(&mut g, 1, 4, 'B');
        g.players[1].hand = vec![1];
        g.players[1].graveyard = vec![2];
        let k = ability(&d, 2, "{2}{b}: return");
        assert!(g.graveyard_activation_cost(1, 0, k).is_some(), "before the Spyglass");
        let glass = put(&mut g, 0, 0);
        let i = g.idx(glass).unwrap();
        g.perms[i].named = Some((1, named));
        g.recalc();
        if named == 2 {
            assert!(g.graveyard_activation_cost(1, 0, k).is_none(), "the named card's graveyard ability");
        } else {
            assert!(!g.cycle(1, 0), "the named card can't be cycled");
            assert_eq!(g.players[1].hand, vec![1]);
            assert!(g.graveyard_activation_cost(1, 0, k).is_some(), "another name still works");
        }
    }
}

/// Construct a Cosmic Cube: the seventh plan counter sacrifices it, and its controller
/// controls the targeted opponent's next turn (CR 724; the controlling player declines to
/// attack or spend the opponent's cards, a legal line).
#[test]
fn construct_a_cosmic_cube_takes_the_next_turn_at_seven_plans() {
    let db = db();
    let d = prep_db(&db, &["Construct a Cosmic Cube", "Swamp"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let cube = put(&mut g, 0, 0);
    let i = g.idx(cube).unwrap();
    g.perms[i].other_counters = 5;
    g.draw(0, 2);
    g.run_pending();
    g.sba();
    assert_eq!(perm(&g, cube).other_counters, 6);
    assert!(!g.players[1].hijacked, "six plans: nothing yet");
    g.players[0].drawn_this_turn = 0;
    g.draw(0, 2);
    g.run_pending();
    g.sba();
    assert!(g.idx(cube).is_none(), "sacrificed at the seventh");
    assert!(g.players[1].hijacked, "we control their next turn");
}

/// Inside Information: a spell cast from among the exiled cards costs life equal to its
/// mana value instead of its mana cost.
#[test]
fn inside_information_pays_life_instead_of_mana() {
    let db = db();
    let d = prep(&[
        db.get("Inside Information").unwrap().clone(),
        db.get("Swamp").unwrap().clone(),
        card("Giant", "{4}{G}", "Creature — Giant", "", Some(("5", "5"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    g.players[1].library = vec![2, 2, 2, 2, 2].into();
    g.players[0].hand = vec![0];
    let x1 = CastOpts {
        x: Some(1),
        ..Default::default()
    };
    assert!(g.cast(0, Src::Hand(0), x1));
    let life = g.players[0].life;
    let untapped = g.perms.iter().filter(|x| x.ctrl == 0 && x.is(T_LAND) && !x.tapped).count();
    let k = (0..g.players[0].playable.len()).next().expect("an exiled card to play");
    let _ = k;
    assert!(g.cast(0, Src::Exile(0), CastOpts::default()), "the Giant, for life");
    assert_eq!(g.players[0].life, life - 5, "life equal to its mana value");
    let after = g.perms.iter().filter(|x| x.ctrl == 0 && x.is(T_LAND) && !x.tapped).count();
    assert_eq!(after, untapped, "no mana spent");
    assert!(g.perms.iter().any(|x| x.ctrl == 0 && x.p == 5), "the Giant is ours");
}

/// Quoted triggers a permanent gains (Down in the Valley chapter II, Kellan's {1}{R}) work
/// only from the moment they are gained.
#[test]
fn gained_triggers_start_when_they_are_gained() {
    let db = db();
    let d = prep(&[
        db.get("Down in the Valley").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        db.get("Kellan, Planar Trailblazer").unwrap().clone(),
        Card::basic_land("Mountain", 'R'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    g.players[0].library = vec![1; 5].into();
    let v = put(&mut g, 0, 0);
    let elves = |g: &Game| g.perms.iter().filter(|x| x.tok != Tok::None).count();
    put(&mut g, 0, 1);
    assert_eq!(elves(&g), 0, "chapter I: no landfall yet");
    let i = g.idx(v).unwrap();
    g.add_other_counters(i, 1);
    g.run_pending();
    put(&mut g, 0, 1);
    assert_eq!(elves(&g), 1, "chapter II: an Elf for each land");

    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'R');
    let kellan = put(&mut g, 0, 2);
    let i = g.idx(kellan).unwrap();
    let hit = |g: &Game, i: usize| {
        let trig = g
            .abilities_of(&g.perms[i])
            .iter()
            .find(|a| a.trig == Trig::CombatDamage)
            .expect("the quoted trigger")
            .clone();
        g.cond_holds(&trig.cond, 0, Some(i))
    };
    assert!(!hit(&g, i), "a Scout hasn't gained it");
    let k1 = ability_of(&g, kellan, |a| a.text.contains("if ~ is a scout"));
    assert!(g.activate(0, kellan, k1));
    let i = g.idx(kellan).unwrap();
    assert!(g.perms[i].subtypes.iter().any(|s| s == "detective"));
    assert!(hit(&g, i), "gained");
}

/// Paradox Shaper: "{2}: put target card from your graveyard on the bottom of your library".
#[test]
fn paradox_shaper_puts_a_graveyard_card_on_the_bottom() {
    let db = db();
    let d = prep(&[
        db.get("Paradox Shaper").unwrap().clone(),
        ogre(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'U');
    let ps = put(&mut g, 0, 0);
    g.players[0].library = vec![2, 2].into();
    g.players[0].graveyard = vec![1];
    g.players[1].graveyard = vec![1];
    let k = ability_of(&g, ps, |a| a.text.starts_with("{2}: put target card"));
    assert!(g.activate(0, ps, k));
    assert!(g.players[0].graveyard.is_empty(), "our card left the graveyard");
    assert_eq!(g.players[0].library.len(), 3);
    assert_eq!(g.players[0].library, vec![1, 2, 2], "on the bottom (the top is the end)");
    assert_eq!(g.players[1].graveyard, vec![1], "only our graveyard");
}

/// Resolves the back face (an Adventure) of card `idx` as player `p`'s spell.
fn resolve_back_as(g: &mut Game, p: usize, idx: u16) {
    g.pending.push(Pending {
        ctrl: p as u8,
        source: None,
        card: (p as u8, idx),
        back: true,
        ability: 0,
        snapshot: None,
        subject: None,
        teamwork: false,
        gift: false,
        from_graveyard: false,
        kicked: false,
        overloaded: false,
        x: None,
        cast: false,
        that_player: None,
        reflexive: false,
    });
    g.run_pending();
    g.sba();
}

/// Burglar's Plot (Bilbo, Luckwearer's Adventure): "exchange control of two target nonland
/// permanents that share a card type" - both change hands at once (CR 701.12a), for good.
#[test]
fn burglars_plot_exchanges_two_permanents_of_a_shared_type() {
    let db = db();
    let giant = card("Giant", "{4}{G}", "Creature — Giant", "", Some(("6", "6")));
    let d = prep(&[db.get("Bilbo, Luckwearer").unwrap().clone(), ogre(), giant]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let mine = put(&mut g, 0, 1);
    let theirs = put(&mut g, 1, 2);
    resolve_back_as(&mut g, 0, 0);
    assert_eq!(perm(&g, theirs).ctrl, 0, "we take the Giant");
    assert_eq!(perm(&g, mine).ctrl, 1, "they take the Ogre");
    g.cleanup(0);
    assert_eq!((perm(&g, theirs).ctrl, perm(&g, mine).ctrl), (0, 1), "no end to it");
}

/// Grim Reaper: "whenever ~ attacks, you may pay {3}{B}. When you do, return target creature
/// card from your graveyard to the battlefield tapped and attacking with a finality counter
/// on it" - and with that counter it is exiled instead of dying.
#[test]
fn grim_reaper_returns_an_attacker_with_a_finality_counter() {
    let db = db();
    let d = prep(&[
        db.get("Grim Reaper, Lethal Legionnaire").unwrap().clone(),
        ogre(),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    let gr = put(&mut g, 0, 0);
    g.players[0].graveyard = vec![1];
    g.in_combat = true;
    let i = g.idx(gr).unwrap();
    g.perms[i].attacking = true;
    fire(&mut g, gr, ability(&d, 0, "whenever ~ attacks"));
    let back = g
        .perms
        .iter()
        .find(|x| x.card == Some((0, 1)))
        .expect("returned");
    assert!(back.tapped && back.attacking && back.finality, "tapped, attacking, finality: {} {} {}", back.tapped, back.attacking, back.finality);
    assert!(g.players[0].graveyard.is_empty());
    let id = back.id;
    let j = g.idx(id).unwrap();
    g.destroy(j);
    g.run_pending();
    assert!(g.players[0].exile.contains(&1), "exiled instead of dying");
    assert!(!g.players[0].graveyard.contains(&1));
}

/// Perfected Theory: "choose one - target creature has base power and toughness 1/1 until
/// end of turn; or 4/5" - the small mode on an opponent's big creature, the big one on ours.
#[test]
fn perfected_theory_sets_either_base() {
    let db = db();
    let giant = card("Giant", "{4}{G}", "Creature — Giant", "", Some(("6", "6")));
    let elf = card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1")));
    let d = prep(&[db.get("Perfected Theory").unwrap().clone(), giant, elf]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let big = put(&mut g, 1, 1);
    resolve_as(&mut g, 0, 0);
    assert_eq!((perm(&g, big).p, perm(&g, big).t), (1, 1), "their Giant becomes 1/1");
    g.cleanup(0);
    assert_eq!(perm(&g, big).p, 6);
    // (Which mode is the bot's choice; the second mode's own text, on its own card.)
    let grow = card(
        "Growth Theory",
        "{U}",
        "Instant",
        "Target creature has base power and toughness 4/5 until end of turn.",
        None,
    );
    let elf = card("Elf", "{G}", "Creature — Elf", "", Some(("1", "1")));
    let d = prep(&[grow, elf]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let small = put(&mut g, 0, 1);
    let i = g.idx(small).unwrap();
    g.perms[i].counters = 1;
    g.recalc();
    resolve_as(&mut g, 0, 0);
    assert_eq!((perm(&g, small).p, perm(&g, small).t), (5, 6), "our Elf becomes 4/5, plus its counter");
}

/// The creature Grim Reaper returns "tapped and attacking" is in the combat: it deals its
/// combat damage (CR 506.3a).
#[test]
fn a_creature_returned_attacking_deals_combat_damage() {
    let db = db();
    let d = prep(&[
        db.get("Grim Reaper, Lethal Legionnaire").unwrap().clone(),
        ogre(),
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    put(&mut g, 0, 0);
    g.players[0].graveyard = vec![1];
    let life = g.players[1].life;
    g.combat(0);
    assert!(g.players[0].graveyard.is_empty(), "the Ogre came back");
    assert_eq!(g.players[1].life, life - 6, "Grim Reaper's 3 and the Ogre's 3");
}

/// Fishing Pole: 'equipped creature has "{1}, {T}, tap Fishing Pole: put a bait counter on
/// Fishing Pole"' - the creature's {T} (not while summoning sick) and the Pole's tap pay for
/// a bait counter; the creature untapping then makes a Fish.
#[test]
fn fishing_pole_baits_with_the_equipped_creatures_tap() {
    let db = db();
    let d = prep(&[
        db.get("Fishing Pole").unwrap().clone(),
        ogre(),
        Card::basic_land("Island", 'U'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'U');
    let o = put(&mut g, 0, 1);
    let i = g.enter_card(0, 0, 0, false).unwrap();
    g.perms[i].attached = Some(o);
    let pole = g.perms[i].id;
    g.run_pending();
    let k = ability_of(&g, pole, |a| a.text.contains("bait counter on ~") && matches!(a.trig, Trig::Activated { .. }));
    let j = g.idx(o).unwrap();
    g.perms[j].sick = true;
    assert!(g.activation_plan(0, g.idx(pole).unwrap(), k).is_none(), "a summoning-sick creature can't pay {{T}}");
    let j = g.idx(o).unwrap();
    g.perms[j].sick = false;
    assert!(g.activate(0, pole, k));
    assert!(perm(&g, o).tapped && perm(&g, pole).tapped, "both tapped");
    assert_eq!(perm(&g, pole).other_counters, 1, "a bait counter");
    assert!(g.activation_plan(0, g.idx(pole).unwrap(), k).is_none(), "tapped: not again");
}

/// Supper for Spiders: the opponents' creature cards that died this turn come back under our
/// control as Food artifacts - not creatures, with a Food's "{2}, {T}, sacrifice: gain 3
/// life" - and go to their owner's graveyard when eaten.
#[test]
fn supper_for_spiders_brings_back_food() {
    let db = db();
    let watcher = card(
        "Soulwatcher",
        "{1}{W}",
        "Enchantment",
        "Whenever a creature enters, you gain 1 life.",
        None,
    );
    let d = prep(&[
        db.get("Supper for Spiders").unwrap().clone(),
        ogre(),
        Card::basic_land("Swamp", 'B'),
        watcher,
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 2, 'B');
    let o = put(&mut g, 1, 1);
    put(&mut g, 0, 3);
    let before = g.players[0].life;
    let i = g.idx(o).unwrap();
    g.destroy(i);
    g.run_pending();
    assert_eq!(g.players[1].graveyard, vec![1]);
    resolve_as(&mut g, 0, 0);
    let food = g
        .perms
        .iter()
        .find(|x| x.card == Some((1, 1)))
        .expect("back as ours")
        .clone();
    assert_eq!(food.ctrl, 0);
    assert!(!food.is_creature() && food.is(T_ARTIFACT), "a Food artifact, not a creature");
    assert_eq!(food.subtypes, vec!["food".to_string()]);
    assert_eq!(g.players[0].life, before, "it never entered as a creature");
    put(&mut g, 0, 1);
    assert_eq!(g.players[0].life, before + 1, "(a creature entering does trigger it)");
    g.recalc();
    assert!(!perm(&g, food.id).is_creature(), "still not a creature after a recalc");
    let k = ability_of(&g, food.id, |a| a.text.contains("you gain 3 life"));
    let life = g.players[0].life;
    assert!(g.activate(0, food.id, k));
    assert_eq!(g.players[0].life, life + 3);
    assert!(g.idx(food.id).is_none(), "sacrificed");
    assert_eq!(g.players[1].graveyard, vec![1], "to its owner's graveyard");
}

/// Bolt Bend: "change the target of target spell or ability with a single target" - a spell
/// aimed at a player can be sent back too: "target player" at its caster, "target opponent"
/// at another opponent (CR 115.7).
#[test]
fn bolt_bend_redirects_a_spell_aimed_at_a_player() {
    let db = db();
    let spike = card("Searing Spike", "{R}", "Sorcery", "~ deals 3 damage to target player.", None);
    let drain = card("Grim Toll", "{B}", "Sorcery", "Target opponent loses 3 life.", None);
    let d0 = prep(&[Card::basic_land("Mountain", 'R'), spike, drain, Card::basic_land("Swamp", 'B')]);
    let d1 = prep_db(&db, &["Mountain", "Bolt Bend", "Ghalta, Primal Hunger"]);
    for (k, three) in [(1usize, false), (2, true)] {
        let ds: Vec<&Prepared> = if three { vec![&d0, &d1, &d1] } else { vec![&d0, &d1] };
        let mut g = game(&ds);
        g.active = 0;
        lands(&mut g, 0, 1, 'R');
        lands(&mut g, 0, 1, 'B');
        for p in 1..ds.len() {
            lands(&mut g, p, 1, 'R');
            put(&mut g, p, 2); // Ghalta: power 4 makes Bolt Bend cost {R}
        }
        g.players[1].hand.push(1);
        if three {
            g.players[1].life = 10; // the drain's choice: the lowest life
            g.players[2].life = 30;
        }
        let lives: Vec<i32> = g.players.iter().map(|p| p.life).collect();
        g.players[0].hand.push(k as u16);
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        assert!(g.players[1].hand.is_empty(), "Bolt Bend was cast");
        assert_eq!(g.players[1].life, lives[1], "P1 is spared");
        if three {
            assert_eq!(g.players[2].life, lives[2] - 3, "another opponent loses instead");
            assert_eq!(g.players[0].life, lives[0], "not the caster: it must be an opponent");
        } else {
            assert_eq!(g.players[0].life, lives[0] - 3, "the caster takes it");
        }
    }
}

/// Uldaros Theorix: the copies are cast (CR 707.12) - spells on the stack that "whenever
/// you cast" sees - and a copy of a permanent card resolves into a token (CR 111.1).
#[test]
fn uldaros_casts_the_copies_as_spells() {
    let db = db();
    let watcher = card("Echoing Choir", "{1}{W}", "Enchantment", "Whenever you cast a spell, you gain 1 life.", None);
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Uldaros Theorix").unwrap().clone(),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Insight", "{1}{U}", "Sorcery", "Draw a card.", None),
        watcher,
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 1);
    put(&mut g, 0, 5);
    g.players[0].library = vec![0; 10].into();
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![3, 4];
    let (life, hand) = (g.players[0].life, g.players[0].hand.len());
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let cub = g.perms.iter().find(|x| x.card == Some((0, 3))).expect("the Cub's copy");
    assert!(cub.is_token(), "a copy of a permanent card is a token");
    assert_eq!(g.players[0].life, life + 3, "Uldaros and both copies were cast");
    assert_eq!(g.players[0].hand.len(), hand, "the Insight copy drew (Uldaros left the hand)");
    assert!(g.players[0].exile.contains(&3) && g.players[0].exile.contains(&4), "the cards stay exiled");
    assert!(!g.players[0].graveyard.contains(&4), "a copy leaves no card behind");
}

/// Baron Helmut Zemo: the exiled black cards' copies are cast (up to three), so cast
/// triggers see them, and permanent copies resolve into tokens.
#[test]
fn baron_zemo_casts_the_copies_as_spells() {
    let db = db();
    let watcher = card("Echoing Choir", "{1}{W}", "Enchantment", "Whenever you cast a spell, you gain 1 life.", None);
    let terror = card("Night Terror", "{B}{B}{B}{B}{B}", "Creature — Horror", "", Some(("5", "5")));
    let d = prep(&[
        db.get("Baron Helmut Zemo").unwrap().clone(),
        terror,
        Card::basic_land("Swamp", 'B'),
        watcher,
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    let zemo = put(&mut g, 0, 0);
    put(&mut g, 0, 3);
    let i = g.idx(zemo).unwrap();
    g.perms[i].attacked_turn = true;
    g.players[0].attacked_this_turn = true;
    g.players[0].graveyard = vec![1, 1, 1, 1];
    let life = g.players[0].life;
    let k = ability_of(&g, zemo, |a| a.text.starts_with("exile any number of black cards"));
    let i = g.idx(zemo).unwrap();
    g.perms[i].attacked_turn = false;
    assert!(g.activation_plan(0, i, k).is_none(), "another creature attacking isn't enough");
    g.perms[i].attacked_turn = true;
    assert!(g.activate(0, zemo, k), "fifteen black pips among three cards");
    assert!(g.activation_plan(0, g.idx(zemo).unwrap(), k).is_none(), "once each turn");
    let copies = g.perms.iter().filter(|x| x.card == Some((0, 1)) && x.is_token()).count();
    assert_eq!(copies, 3, "up to three copies cast, as tokens");
    assert_eq!(g.players[0].life, life + 3, "each copy was cast");
}

/// Uldaros Theorix: "up to one target nonland card of each card type" - an artifact
/// creature fills one slot, so a creature and an artifact creature can both be copied.
#[test]
fn uldaros_counts_an_artifact_creature_once() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Uldaros Theorix").unwrap().clone(),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        card("Golem", "{2}", "Artifact Creature — Golem", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 1);
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![3, 4];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let tokens = g.perms.iter().filter(|x| x.is_token() && x.ctrl == 0).count();
    assert_eq!(tokens, 2, "the Cub as the creature, the Golem as the artifact");
}

/// Thranduil, the Elvenking: "has all activated abilities of all Elf cards in your
/// graveyard" - only Elf cards, only its controller's graveyard, mana abilities included
/// (as a mana source), and the borrowed ability acts on Thranduil itself.
#[test]
fn thranduil_borrows_elf_abilities_from_the_graveyard() {
    let db = db();
    let d = prep_db(
        &db,
        &["Thranduil, the Elvenking", "Guardian of the Halls", "Llanowar Elves", "Forest"],
    );
    let mut d = d;
    d.cards.push(compile(&ogre()));
    let ogre_idx = (d.cards.len() - 1) as u16;
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let th = put(&mut g, 0, 0);
    let i = g.idx(th).unwrap();
    let borrowed = |g: &Game| {
        let x = &g.perms[g.idx(th).unwrap()];
        g.activatable(x).filter(|(k, _)| *k >= BORROW_BASE).count()
    };
    let source = |g: &Game| g.sources(0).iter().any(|s| s.0 == g.idx(th).unwrap());
    assert_eq!(borrowed(&g), 0);
    assert!(!source(&g));
    // Not an Elf card; an Elf in another player's graveyard.
    g.players[0].graveyard = vec![ogre_idx];
    g.players[1].graveyard = vec![1, 2];
    assert_eq!(borrowed(&g), 0);
    assert!(!source(&g), "the opponent's Llanowar Elves lends nothing");
    // Llanowar Elves in its own graveyard: "{T}: Add {G}" makes Thranduil a source.
    g.players[0].graveyard = vec![2];
    assert!(source(&g));
    assert_eq!(borrowed(&g), 0, "a mana ability isn't listed with the others");
    assert!(!g.may_respond(0), "no option yet");
    // Guardian of the Halls: "{5}{G}{G}: Put three +1/+1 counters on this creature."
    g.players[0].graveyard = vec![1];
    assert_eq!(borrowed(&g), 1);
    assert!(g.may_respond(0), "a borrowed ability is an instant-speed option");
    lands(&mut g, 0, 7, 'G');
    let before = g.perms[i].counters;
    assert!(g.activate(0, th, BORROW_BASE));
    assert_eq!(perm(&g, th).counters, before + 3, "the counters go on Thranduil");
    // Without Thranduil's abilities, nothing is borrowed.
    let i = g.idx(th).unwrap();
    g.perms[i].no_abilities = true;
    assert_eq!(borrowed(&g), 0);
}

/// A free-cast copy is a spell on the stack (CR 707.12): an opponent can counter it, and
/// the countered copy leaves nothing behind (CR 707.10a).
#[test]
fn a_free_cast_copy_can_be_countered() {
    let db = db();
    let terror = card("Night Terror", "{B}{B}{B}{B}{B}", "Creature — Horror", "", Some(("5", "5")));
    let d = prep(&[
        db.get("Baron Helmut Zemo").unwrap().clone(),
        terror,
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Counterspell").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    lands(&mut g, 0, 4, 'B');
    lands(&mut g, 1, 2, 'U');
    g.players[1].hand = vec![4];
    let zemo = put(&mut g, 0, 0);
    let i = g.idx(zemo).unwrap();
    g.perms[i].attacked_turn = true;
    g.players[0].attacked_this_turn = true;
    g.players[0].graveyard = vec![1, 1, 1, 1];
    let k = ability_of(&g, zemo, |a| a.text.starts_with("exile any number of black cards"));
    assert!(g.activate(0, zemo, k));
    assert!(g.players[1].graveyard.contains(&4), "the opponent countered a copy");
    let copies = g.perms.iter().filter(|x| x.card == Some((0, 1)) && x.is_token()).count();
    assert_eq!(copies, 2, "the countered copy never entered");
    assert_eq!(g.players[0].graveyard, vec![1], "a countered copy isn't a card: nothing goes to the graveyard");
}

/// Uldaros Theorix's own pick: an artifact creature chosen first takes one slot, so a
/// separate artifact or creature still fits.
#[test]
fn uldaros_pick_leaves_a_slot_after_an_artifact_creature() {
    let db = db();
    let mut d = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Uldaros Theorix").unwrap().clone(),
        card("Golem", "{2}", "Artifact Creature — Golem", "", Some(("2", "2"))),
        card("Trinket", "{1}", "Artifact", "", None),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    d.cards[3].value = 9.0;
    d.cards[4].value = 1.0;
    d.cards[5].value = 1.0;
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..5 {
        put(&mut g, 0, 0);
    }
    put(&mut g, 0, 1);
    g.players[0].hand = vec![2];
    g.players[0].graveyard = vec![3, 4, 5];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
    let tokens = g.perms.iter().filter(|x| x.is_token() && x.ctrl == 0).count();
    assert_eq!(tokens, 2, "the Golem, then the Trinket or the Cub for the slot it left");
}

/// Face Yourself's copies enter at the same time (CR 111.1, 603.6a): a copied "whenever
/// another creature you control enters" sees the copies made with it, whichever was made
/// first.
#[test]
fn copies_made_together_see_each_other_enter() {
    let db = db();
    let watcher = card(
        "Choir Warden",
        "{1}{W}",
        "Creature — Cleric",
        "Whenever another creature you control enters, you gain 1 life.",
        Some(("1", "1")),
    );
    let d = prep(&[
        db.get("Face Yourself").unwrap().clone(),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
        watcher,
        Card::basic_land("Swamp", 'B'),
    ]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    // The Cubs before the Warden: copied first.
    put(&mut g, 1, 1);
    put(&mut g, 1, 1);
    put(&mut g, 1, 2);
    let life = g.players[0].life;
    resolve_as(&mut g, 0, 0);
    g.run_pending();
    assert_eq!(g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count(), 3);
    assert_eq!(g.players[0].life, life + 2, "the Warden's copy saw both Cub copies enter");
}

/// Homunculus Horde: every copy triggers again, so the tokens double each time; no player
/// gets more than `TOKEN_CAP` tokens (a safety net: builder bench seed 753 reached 17,000).
#[test]
fn self_copying_tokens_stop_at_the_cap() {
    let db = db();
    let d = prep_db(&db, &["Homunculus Horde", "Swamp"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    let horde = put(&mut g, 0, 0);
    let tokens = |g: &Game| g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count();
    let copy = |g: &mut Game| {
        let k = ability_of(g, horde, |a| a.text.contains("copy of"));
        g.pending.push(Pending {
            ctrl: 0,
            source: Some(horde),
            card: (0, 0),
            back: false,
            ability: k as u16,
            snapshot: None,
            subject: None,
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: false,
            that_player: None,
            reflexive: false,
        });
        g.run_pending();
    };
    for _ in 0..resolve::TOKEN_CAP - 1 {
        let t = g.make_token(0, 1, 1, 0, vec!["squirrel".into()]).unwrap();
        g.after_enter(t);
    }
    g.run_pending();
    copy(&mut g);
    assert_eq!(tokens(&g), resolve::TOKEN_CAP, "one more copy, up to the cap");
    copy(&mut g);
    assert_eq!(tokens(&g), resolve::TOKEN_CAP, "none past it");
    // Every other way to make a token stops there too (`Game::new_token`).
    assert!(g.make_item(0, "treasure").is_none());
    assert!(g.make_token(0, 1, 1, 0, vec![]).is_none());
    assert!(g.make_token(1, 1, 1, 0, vec![]).is_some(), "the cap is per player");
}

/// Face Yourself on a board of hundreds of tokens (a Squirrel Girl deck): the copies enter
/// together, so the board is recalculated a fixed number of times, not once or twice per
/// copy (builder bench seed 753 hung on 15,754 copies, each one recalculating the board).
#[test]
fn face_yourself_recalcs_once_for_all_its_copies() {
    let db = db();
    let d = prep_db(&db, &["Face Yourself", "The Unbeatable Squirrel Girl", "Swamp"]);
    let mut g = game(&[&d, &d]);
    g.active = 0;
    for _ in 0..300 {
        let t = g.make_token(1, 1, 1, 0, vec!["squirrel".into()]).unwrap();
        g.after_enter(t);
    }
    g.run_pending();
    let ticks = g.tick;
    resolve_as(&mut g, 0, 0);
    let made = g.perms.iter().filter(|x| x.ctrl == 0 && x.is_token()).count();
    assert_eq!(made, 300, "a copy of each Squirrel");
    let recalcs = g.tick - ticks;
    assert!(recalcs < 30, "{recalcs} recalcs for 300 copies");
}

/// A spell cast without paying needs its targets like any other (CR 601.2c): with no
/// creature to destroy, Zemo's copy of the removal spell isn't cast.
#[test]
fn a_free_cast_needs_a_legal_target() {
    let db = db();
    let bolt = card("Night Knife", "{B}{B}{B}{B}{B}", "Sorcery", "Destroy target creature an opponent controls.", None);
    let watcher = card("Echoing Choir", "{1}{W}", "Enchantment", "Whenever you cast a spell, you gain 1 life.", None);
    let d = prep(&[
        db.get("Baron Helmut Zemo").unwrap().clone(),
        bolt,
        Card::basic_land("Swamp", 'B'),
        watcher,
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    for theirs in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 4, 'B');
        let zemo = put(&mut g, 0, 0);
        put(&mut g, 0, 3);
        let cub = theirs.then(|| put(&mut g, 1, 4));
        let i = g.idx(zemo).unwrap();
        g.perms[i].attacked_turn = true;
        g.players[0].attacked_this_turn = true;
        g.players[0].graveyard = vec![1, 1, 1];
        let life = g.players[0].life;
        let k = ability_of(&g, zemo, |a| a.text.starts_with("exile any number of black cards"));
        assert!(g.activate(0, zemo, k));
        assert_eq!(g.players[0].life > life, theirs, "cast only with a target");
        assert!(cub.is_none_or(|c| g.idx(c).is_none()));
    }
}

/// What a free cast asks of each kind of card: a target for a removal spell, something to
/// enchant for an Aura, a spell for a counterspell, nothing of a creature.
#[test]
fn free_cast_legal_asks_for_each_target() {
    let db = db();
    let aura = card("Iron Bonds", "{1}{W}", "Enchantment — Aura", "Enchant creature\nEnchanted creature can't attack or block.", None);
    let d = prep(&[
        db.get("Counterspell").unwrap().clone(),
        db.get("Icy Reception").unwrap().clone(),
        aura,
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    let mut g = game(&[&d, &d]);
    let legal = |g: &Game| [0, 1, 2, 3].map(|c| g.free_cast_legal(0, (0, c)));
    assert_eq!(legal(&g), [false, false, false, true]);
    put(&mut g, 1, 3);
    assert_eq!(legal(&g), [false, true, true, true]);
}

/// Uldaros Theorix's bot exiles only cards whose copy it can cast.
#[test]
fn uldaros_leaves_a_spell_without_a_target_in_the_graveyard() {
    let db = db();
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        Card::basic_land("Island", 'U'),
        db.get("Uldaros Theorix").unwrap().clone(),
        card("Night Knife", "{1}{B}", "Sorcery", "Destroy target creature an opponent controls.", None),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    for theirs in [false, true] {
        let mut g = game(&[&d, &d]);
        g.active = 0;
        lands(&mut g, 0, 5, 'B');
        put(&mut g, 0, 1);
        if theirs {
            put(&mut g, 1, 4);
        }
        g.players[0].hand = vec![2];
        g.players[0].graveyard = vec![3, 4];
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        assert_eq!(g.players[0].graveyard.contains(&3), !theirs);
        assert!(!g.perms.iter().any(|x| x.ctrl == 1), "the Knife destroys their Cub");
        assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 1, "the Cub's copy");
    }
}

/// Undying Malice, Multiply by Zero and Perfected Theory need a creature to target (CR
/// 601.2c), either side's.
#[test]
fn creature_spells_read_as_rules_need_a_target() {
    let db = db();
    let cards = ["Undying Malice", "Multiply by Zero", "Perfected Theory"];
    let mut list: Vec<Card> = cards.iter().map(|n| db.get(n).unwrap().clone()).collect();
    list.push(card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))));
    let d = prep(&list);
    for side in [None, Some(0), Some(1)] {
        let mut g = game(&[&d, &d]);
        if let Some(p) = side {
            put(&mut g, p, 3);
        }
        for (c, name) in cards.iter().enumerate() {
            assert_eq!(g.free_cast_legal(0, (0, c as u16)), side.is_some(), "{name} {side:?}");
        }
    }
}

/// The side a bot's free cast wants, card by card: worth casting with only its own Cub in
/// play, and with only an opponent's.
#[test]
fn a_bot_wants_a_free_spells_target_on_the_right_side() {
    let db = db();
    let want = [
        ("Giant Growth", true, false),
        ("Swords to Plowshares", false, true),
        ("Pacifism", false, true),
        ("Unflinching Courage", true, false),
        ("Multiply by Zero", false, true),
        ("Perfected Theory", true, true),
        ("Icy Reception", false, true),
        ("Depower", true, true),
        ("I Am Iron Man", true, true),
        ("Rite of Replication", true, true),
        ("Gnashing of Teeth", true, true),
        ("Bolt Bend", false, false),
    ];
    for (name, ours, theirs) in want {
        let d = prep(&[db.get(name).unwrap().clone(), card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))]);
        for (side, useful) in [(0, ours), (1, theirs)] {
            let mut g = game(&[&d, &d]);
            put(&mut g, side, 1);
            assert_eq!(g.free_cast_useful(0, (0, 0)), useful, "{name}, the Cub is player {side}'s");
            assert!(!g.ext.wanted_side.get() && !g.ext.redirecting.get());
        }
    }
    // A bot's free spell from hand is chosen the same way.
    let d = prep(&[
        card("Night Knife", "{1}{B}", "Sorcery", "Destroy target creature.", None),
        card("Cub", "{1}{G}", "Creature — Bear", "", Some(("2", "2"))),
    ]);
    for (side, choice) in [(0, None), (1, Some(0))] {
        let mut g = game(&[&d, &d]);
        put(&mut g, side, 1);
        g.players[0].hand = vec![0];
        assert_eq!(ai::free_spell_choice(&g, 0, 9), choice);
    }
}

/// Charge the Sanctum and Gnashing of Teeth with creatures only on the other side: the bot
/// takes the mode without a target of the wrong side.
#[test]
fn a_bot_avoids_a_mode_whose_target_is_on_the_wrong_side() {
    let db = db();
    for (name, side) in [("Charge the Sanctum", 1), ("Gnashing of Teeth", 0)] {
        let d = prep(&[db.get(name).unwrap().clone(), card("Cub", "{1}{G}", "Creature — Bear", "", Some(("3", "3")))]);
        let mut g = game(&[&d, &d]);
        put(&mut g, side, 1);
        let a = d.cards[0].abilities.iter().position(|a| a.modal).unwrap();
        let ab = &d.cards[0].abilities[a];
        let ctx = g.target_ctx(0, None, None, ab, &ab.text);
        let modes = ai::choose_modes(&g, &ctx, ab, 0);
        let (text, _) = ab.mode_text(modes[0]);
        assert!(!text.contains("target creature"), "{name}: {text}");
    }
}

/// Bolt Bend can't be cast with nothing on the stack to redirect (CR 601.2c).
#[test]
fn bolt_bend_needs_something_to_redirect() {
    let db = db();
    let d = prep_db(&db, &["Mountain", "Bolt Bend"]);
    let mut g = game(&[&d, &d]);
    lands(&mut g, 0, 4, 'R');
    g.players[0].hand = vec![1];
    assert!(!g.can_cast(0, Src::Hand(0), CastOpts::default()));
    g.ext.redirecting.set(true);
    assert!(g.can_cast(0, Src::Hand(0), CastOpts::default()));
}
