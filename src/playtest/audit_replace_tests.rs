//! Regression tests from the Forge cross-reference audit: doublers, counters, token replacement, enters-with counters, graveyard-exile replacement, regeneration, life-gain rules, P/T layer details.

#![allow(unused_imports)]
use super::combat::{Attack, Def};
use super::tests::*;
use super::*;
use crate::card::Card;
use crate::db::CardDb;

const PARALLEL_LIVES: &str = "If one or more creature tokens would be created under your control, twice that many of those tokens are created instead.";
const ANOINTED_PROCESSION: &str = "If an effect would create one or more tokens under your control, it creates twice that many of those tokens instead.";
const HARDENED_SCALES: &str = "If one or more +1/+1 counters would be put on a creature you control, that many plus one +1/+1 counters are put on it instead.";
const CORPSEJACK: &str = "If one or more +1/+1 counters would be put on a creature you control, twice that many +1/+1 counters are put on it instead.";
const DIVINE_VISITATION: &str = "If one or more creature tokens would be created under your control, that many 4/4 white Angel creature tokens with flying are created instead.";
const OJER_TAQ: &str = "Vigilance\nIf one or more creature tokens would be created under your control, three times that many of those tokens are created instead.";

fn bear() -> Card {
    card("Bear", "{1}{G}", "Creature — Bear", "", Some(("2", "2")))
}

fn ench(name: &str, text: &str) -> Card {
    card(name, "{2}{G}", "Enchantment", text, None)
}

fn sorcery(name: &str, text: &str) -> Card {
    card(name, "{0}", "Sorcery", text, None)
}

/// Casts player 0's card `idx` (a free sorcery) from hand.
fn cast_free(g: &mut Game, idx: u16) {
    g.active = 0;
    g.players[0].hand = vec![idx];
    assert!(g.cast(0, Src::Hand(0), CastOpts::default()), "cast");
    g.run_pending();
    g.sba();
}

fn tokens_of(g: &Game, p: usize) -> usize {
    g.perms
        .iter()
        .filter(|x| x.ctrl as usize == p && x.is_token())
        .count()
}

/// 1.3: token doublers stack (CR 616.1); Parallel Lives doubles only creature tokens;
/// Ojer Taq triples; Divine Visitation replaces one for one.
#[test]
fn token_doublers_stack_and_respect_their_wording() {
    let d = prep(&[
        ench("Parallel Lives", PARALLEL_LIVES),
        ench("Anointed Procession", ANOINTED_PROCESSION),
        sorcery("Raise", "Create a 1/1 white Soldier creature token."),
        sorcery("Loot", "Create a Treasure token."),
        ench("Divine Visitation", DIVINE_VISITATION),
        card(
            "Ojer Taq",
            "{4}{W}{W}",
            "Legendary Creature — God",
            OJER_TAQ,
            Some(("6", "6")),
        ),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    cast_free(&mut g, 2);
    assert_eq!(tokens_of(&g, 0), 4, "two doublers: four Soldiers");
    let before = tokens_of(&g, 0);
    cast_free(&mut g, 3);
    assert_eq!(
        tokens_of(&g, 0) - before,
        2,
        "a Treasure is doubled by Anointed Procession only"
    );
    // Ojer Taq triples creature tokens, and stacks with the doublers.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 5);
    cast_free(&mut g, 2);
    assert_eq!(tokens_of(&g, 0), 6, "x2 x3");
    // Divine Visitation: one 4/4 flying Angel per token, not a doubler.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 4);
    cast_free(&mut g, 2);
    assert_eq!(tokens_of(&g, 0), 1, "not doubled");
    let a = g.perms.iter().find(|x| x.is_token()).unwrap();
    assert_eq!((a.p, a.t), (4, 4));
    assert!(a.has(FLYING));
}

/// 1.3: counter replacements apply one after another: Hardened Scales' +1 per copy first,
/// then each doubler again; -1/-1 counters are doubled for the creature's controller.
#[test]
fn counter_replacements_stack_in_the_controllers_order() {
    let db = db();
    let d = prep(&[
        db.get("Doubling Season").unwrap().clone(),
        ench("Hardened Scales", HARDENED_SCALES),
        ench("Corpsejack Menace", CORPSEJACK),
        bear(),
        sorcery(
            "Grow",
            "Put a +1/+1 counter on target creature you control.",
        ),
        sorcery("Wither", "Put a -1/-1 counter on target creature."),
        card("Relic", "{3}", "Artifact", "", None),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 2);
    let b = put(&mut g, 0, 3);
    cast_free(&mut g, 4);
    assert_eq!(
        perm(&g, b).counters,
        4,
        "Doubling Season and Corpsejack: x4"
    );
    // Two Hardened Scales and a Doubling Season: (1 + 2) * 2.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    put(&mut g, 0, 1);
    let b = put(&mut g, 0, 3);
    cast_free(&mut g, 4);
    assert_eq!(perm(&g, b).counters, 6, "+1 +1 then doubled");
    // Corpsejack only doubles +1/+1 counters on creatures.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 2);
    let r = put(&mut g, 0, 6);
    let i = g.idx(r).unwrap();
    assert_eq!(g.counters_put(0, false, CounterKind::Plus, 1), 1);
    assert_eq!(g.counters_put(0, true, CounterKind::Other, 1), 1);
    assert_eq!(g.counters_put(0, true, CounterKind::Plus, 1), 2);
    let _ = i;
    // -1/-1 counters on a creature under Doubling Season: doubled.
    let mut g = game(&[&d, &d]);
    put(&mut g, 1, 0);
    let b = put(&mut g, 1, 3);
    cast_free(&mut g, 5);
    assert!(g.idx(b).is_none(), "two -1/-1 counters kill the 2/2");
}

/// 3.9: "Your opponents can't gain life" (Erebos) stops only the opponents.
#[test]
fn your_opponents_cant_gain_life_is_per_player() {
    let d = prep(&[card(
        "Archfiend",
        "{5}{B}{B}",
        "Creature — Demon",
        "Flying\nYour opponents can't gain life.",
        Some(("6", "6")),
    )]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    g.gain_life(1, 3);
    assert_eq!(g.players[1].life, 30, "the opponent gains nothing");
    g.gain_life(0, 3);
    assert_eq!(g.players[0].life, 33, "its controller still gains life");
}

/// 3.10: "-1/-1 until your next turn" lasts through the opponents' turns and ends as its
/// controller's next turn begins.
#[test]
fn shrink_until_your_next_turn_lasts_until_then() {
    let d = prep(&[
        Card::basic_land("Swamp", 'B'),
        sorcery(
            "Pall",
            "Creatures your opponents control get -1/-1 until your next turn.",
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let mut g = game(&[&d, &d]);
    let o = put(&mut g, 1, 2);
    cast_free(&mut g, 1);
    assert_eq!((perm(&g, o).p, perm(&g, o).t), (2, 2));
    g.cleanup(0);
    g.recalc();
    assert_eq!(
        (perm(&g, o).p, perm(&g, o).t),
        (2, 2),
        "still -1/-1 after this turn ends"
    );
    g.take_turn(1, false);
    g.recalc();
    assert_eq!(perm(&g, o).t, 2, "and through the opponent's turn");
    g.take_turn(0, false);
    g.recalc();
    assert_eq!(perm(&g, o).t, 3, "gone at the start of my next turn");
}

/// 3.11: a set base P/T overrides a characteristic-defining P/T (Tarmogoyf under "base
/// power and toughness 4/4" is 4/4); an Aura's base P/T (Eaten by Piranhas) keeps
/// counters and "until your next turn" modifiers.
#[test]
fn set_base_pt_overrides_cda_and_keeps_other_modifiers() {
    let db = db();
    let d = prep(&[
        db.get("Tarmogoyf").unwrap().clone(),
        Card::basic_land("Forest", 'G'),
        bear(),
        db.get("Eaten by Piranhas").unwrap().clone(),
    ]);
    let mut g = game(&[&d, &d]);
    g.players[0].graveyard = vec![1, 2];
    let goyf = put(&mut g, 0, 0);
    g.recalc();
    assert_eq!(
        (perm(&g, goyf).p, perm(&g, goyf).t),
        (2, 3),
        "land + creature"
    );
    let i = g.idx(goyf).unwrap();
    g.perms[i].temp_base = Some((4, 4));
    g.recalc();
    assert_eq!(
        (perm(&g, goyf).p, perm(&g, goyf).t),
        (4, 4),
        "the set base replaces the CDA"
    );
    // Eaten by Piranhas on a Bear with a +1/+1 counter and +2/+2 until your next turn.
    let b = put(&mut g, 0, 2);
    let i = g.idx(b).unwrap();
    g.perms[i].counters = 1;
    g.until_next_turn(i, 2, 2, 0);
    let ai = g.enter_card(0, 3, 0, false).unwrap();
    let aura = g.perms[ai].id;
    g.perms[ai].attached = Some(b);
    g.recalc();
    assert_eq!(
        (perm(&g, b).p, perm(&g, b).t),
        (4, 4),
        "1/1 + counter + 2/2"
    );
    // On Tarmogoyf: 1/1, no CDA on top.
    let ai = g.idx(aura).unwrap();
    g.perms[ai].attached = Some(goyf);
    let i = g.idx(goyf).unwrap();
    g.perms[i].temp_base = None;
    g.recalc();
    assert_eq!((perm(&g, goyf).p, perm(&g, goyf).t), (1, 1));
}

/// 3.12: "that much damage plus 1" (Tomik) with a doubler (Twinflame Tyrant): the damaged
/// player orders them and takes 2n+1, not (n+1)*2.
#[test]
fn damage_plus_one_and_doubling_take_the_smaller_order() {
    let db = db();
    let d = prep(&[
        db.get("Tomik, Izzet Sparkmage").unwrap().clone(),
        db.get("Twinflame Tyrant").unwrap().clone(),
        sorcery(
            "Quake",
            "Quake deals 1 damage to each creature and each player.",
        ),
        card("Giant", "{5}{W}", "Creature — Giant", "", Some(("1", "9"))),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 0, 1);
    let giant = put(&mut g, 1, 3);
    cast_free(&mut g, 2);
    assert_eq!(g.players[1].life, 27, "1 doubled, plus 1");
    assert_eq!(perm(&g, giant).damage, 3);
    assert_eq!(g.players[0].life, 29, "its controller: neither");
}

const REST_IN_PEACE: &str = "When Rest in Peace enters, exile all graveyards.\nIf a card or token would be put into a graveyard from anywhere, exile it instead.";
const LEYLINE_OF_THE_VOID: &str = "If Leyline of the Void is in your opening hand, you may begin the game with it on the battlefield.\nIf a card would be put into an opponent's graveyard from anywhere, exile it instead.";

/// 2.2: Rest in Peace exiles what would go to any graveyard: a destroyed creature (which
/// then doesn't die), a token, a resolved spell, milled and discarded cards; a commander
/// still goes to the command zone. Leyline of the Void: only the opponents' cards.
#[test]
fn rest_in_peace_exiles_everything_headed_to_a_graveyard() {
    let d = prep(&[
        ench("Rest in Peace", REST_IN_PEACE),
        bear(),
        card(
            "Watcher",
            "{1}{B}",
            "Creature — Zombie",
            "Whenever a creature dies, you gain 1 life.",
            Some(("1", "1")),
        ),
        sorcery("Raise", "Create a 1/1 white Soldier creature token."),
        ench("Leyline of the Void", LEYLINE_OF_THE_VOID),
    ]);
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 0);
    put(&mut g, 1, 2);
    let b = put(&mut g, 1, 1);
    g.destroy(g.idx(b).unwrap());
    g.run_pending();
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(g.players[1].exile, vec![1]);
    assert_eq!(g.players[1].life, 30, "exiled instead: it didn't die");
    // The spell card and its token.
    cast_free(&mut g, 3);
    assert_eq!(g.players[0].exile, vec![3], "the resolved sorcery");
    let t = g.perms.iter().find(|x| x.is_token()).unwrap().id;
    g.destroy(g.idx(t).unwrap());
    g.run_pending();
    assert_eq!(g.players[1].life, 30, "the token didn't die either");
    // Mill and discard.
    g.players[1].library = vec![1, 2].into();
    g.mill(1, 2);
    g.players[1].hand = vec![3];
    g.put_discarded(1, 3);
    g.players[1].hand.clear();
    assert!(g.players[1].graveyard.is_empty());
    assert_eq!(g.players[1].exile.len(), 4);
    // A commander still goes to the command zone.
    let c = put(&mut g, 1, 1);
    let i = g.idx(c).unwrap();
    g.perms[i].commander = 1;
    g.destroy(i);
    // (Its owner's choice is made as a state-based action, CR 903.9a.)
    g.sba();
    assert!(g.players[1].command.iter().any(|&(k, _)| k == 1));
    // Leyline of the Void: the opponents' cards only.
    let mut g = game(&[&d, &d]);
    put(&mut g, 0, 4);
    let theirs = put(&mut g, 1, 1);
    let mine = put(&mut g, 0, 1);
    g.destroy(g.idx(theirs).unwrap());
    g.destroy(g.idx(mine).unwrap());
    assert_eq!(g.players[1].exile, vec![1]);
    assert_eq!(g.players[0].graveyard, vec![1]);
}

/// 2.3: regeneration (CR 701.19). A bot pays "{G}: Regenerate ~" when its creature would be
/// destroyed (a destroy spell, lethal combat damage): it's tapped, its damage removed and
/// it leaves combat. Not against "can't be regenerated", sacrifice or 0 toughness; a shield
/// lasts until the turn ends.
#[test]
fn regeneration_replaces_destruction() {
    let d = prep(&[
        Card::basic_land("Forest", 'G'),
        card(
            "River Boa",
            "{1}{G}",
            "Creature — Snake",
            "Islandwalk\n{G}: Regenerate River Boa.",
            Some(("2", "1")),
        ),
        sorcery("Murder", "Destroy target creature."),
        sorcery(
            "Pongify",
            "Destroy target creature. It can't be regenerated.",
        ),
        card("Ogre", "{2}{R}", "Creature — Ogre", "", Some(("3", "3"))),
    ]);
    let k = d.cards[1]
        .abilities
        .iter()
        .position(|a| a.text.contains("regenerate ~"))
        .expect("the regeneration ability");
    assert!(
        d.cards[1].abilities[k]
            .effects
            .iter()
            .any(|e| matches!(e, crate::abilities::Effect::Rule(l) if l == "regenerates"))
    );
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 2, 'G');
    let boa = put(&mut g, 1, 1);
    cast_free(&mut g, 2);
    let x = perm(&g, boa);
    assert!(x.tapped, "regenerated: tapped");
    assert_eq!(x.regen, 0, "the shield is used up");
    // Lethal combat damage: regenerated again with the second Forest, out of combat.
    let i = g.idx(boa).unwrap();
    g.perms[i].tapped = false;
    let ogre = put(&mut g, 0, 4);
    let at = vec![Attack {
        attacker: ogre,
        def: Def::Player(1),
        blockers: vec![boa],
        blocked: true,
    }];
    g.damage_step(0, &at, false);
    g.sba();
    // (Out of the combat damage step again: P0 casts the next destroy as a sorcery.)
    g.ext.step = super::priority::Step::Setup;
    let x = perm(&g, boa);
    assert!(x.tapped && x.damage == 0 && !x.blocking);
    assert!(g.idx(ogre).is_some(), "the Boa dealt its 2");
    // No mana left: it dies to the next destroy.
    cast_free(&mut g, 2);
    assert!(g.idx(boa).is_none());
    // "It can't be regenerated".
    let mut g = game(&[&d, &d]);
    lands(&mut g, 1, 1, 'G');
    let boa = put(&mut g, 1, 1);
    cast_free(&mut g, 3);
    assert!(g.idx(boa).is_none(), "Pongify: no regeneration");
    // A shield ends at cleanup; it doesn't stop sacrifice or 0 toughness.
    let mut g = game(&[&d, &d]);
    let boa = put(&mut g, 0, 1);
    let i = g.idx(boa).unwrap();
    g.perms[i].regen = 1;
    g.cleanup(0);
    assert_eq!(perm(&g, boa).regen, 0);
    let i = g.idx(boa).unwrap();
    g.perms[i].regen = 1;
    g.perms[i].temp_t = -1;
    g.recalc();
    g.sba();
    assert!(g.idx(boa).is_none(), "0 toughness isn't destruction");
    let boa = put(&mut g, 0, 1);
    let i = g.idx(boa).unwrap();
    g.perms[i].regen = 1;
    g.sacrifice(i);
    assert!(g.idx(boa).is_none(), "sacrifice isn't destruction");
}
