//! Marvel Super Heroes cards against the set's release notes (data/scryfall_rulings.json), after
//! the first batch in `rulings_tests`. Each test says the ruling it checks.

use super::league_cards_tests::*;
use super::rulings_tests::{at, cost, draw, settle, three};
use super::tests::*;
use super::combat::{Attack, Def};
use super::*;

fn blocked(attacker: u32, by: Vec<u32>) -> Vec<Attack> {
    let mut a = attack_on(&[attacker], 1);
    (a[0].blockers, a[0].blocked) = (by, true);
    a
}

/// "Damage dealt to Doctor Doom is tracked even if he has indestructible: if he then loses it,
/// he'll be destroyed." Deathtouch damage counts only the first time it is checked.
#[test]
fn doctor_doom_loses_his_protection() {
    let d = deck(&["Doctor Doom"]);
    for (n, deathtouch, dies) in [(3, false, true), (1, true, false), (2, false, false)] {
        let mut g = table(&d, 0);
        let doom = put(&mut g, 0, 7);
        let i = at(&g, doom);
        g.damage_perm(i, n, deathtouch);
        settle(&mut g);
        assert!(g.idx(doom).is_some());
        let bots: Vec<u32> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.id).collect();
        g.destroy_all(&bots);
        settle(&mut g);
        assert_eq!(g.idx(doom).is_none(), dies, "{n} {deathtouch} {:?}", g.log);
    }
}

/// Hulkling: counters a creature enters with are considered; power is compared with power and
/// toughness with toughness; the comparison is made again as the ability resolves.
#[test]
fn hulkling_compares_twice() {
    let d = deck(&["Hulkling, Burgeoning Bruiser", "Beorn the Fierce", "Doctor Doom"]);
    let mut g = table(&d, 0);
    let h = put(&mut g, 0, 7);
    put(&mut g, 0, CUB);
    assert_eq!(perm(&g, h).counters, 0, "2/2 is not greater than 2/3");
    // Two 3/3 Doombots: the first makes him 3/4, so the second does nothing.
    let mut g = table(&d, 0);
    let h = put(&mut g, 0, 7);
    g.players[0].hand.clear();
    put(&mut g, 0, 9);
    assert_eq!(perm(&g, h).counters, 1, "{:?}", g.log);
}

/// "If a Villain that's also an artifact enters, HYDRA Assault Robot's ability will trigger only
/// once."
#[test]
fn assault_robot_counts_a_villain_artifact_once() {
    let d = deck(&["HYDRA Assault Robot", "Ultron Drone", "Kingpin's Enforcers"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let mut seen = vec![life(&g, 1)];
    for c in [8, 9, CUB] {
        put(&mut g, 0, c);
        seen.push(life(&g, 1));
    }
    assert_eq!(seen, [0, -1, -2, -2]);
}

/// Human Torch: no other Hero as you draw, no trigger; one trigger for each card.
#[test]
fn human_torch_needs_another_hero() {
    let d = deck(&["Human Torch, Johnny Storm", "Tigra, Feline Fury"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    draw(&mut g, 0, 2);
    assert_eq!(life(&g, 1), 0);
    put(&mut g, 0, 8);
    draw(&mut g, 0, 2);
    assert_eq!(life(&g, 1), -2);
}

/// Whiplash: X is the number of Equipment on him; not equipped, no trigger.
#[test]
fn whiplash_counts_his_equipment() {
    let d = deck(&["Whiplash, Vengeful Engineer", "Hawkeye's Bow", "S.H.I.E.L.D. Spy Kit"]);
    for n in 0..3 {
        let mut g = table(&d, 0);
        let w = put(&mut g, 0, 7);
        assert!(perm(&g, w).tapped);
        for c in 8..8 + n {
            let e = put(&mut g, 0, c);
            let i = at(&g, e);
            g.perms[i].attached = Some(w);
        }
        g.recalc();
        trigger(&mut g, w, "attacks");
        assert_eq!((life(&g, 0), life(&g, 1)), (n as i32, -(n as i32)), "{:?}", g.log);
    }
}

/// Super-Adaptoid takes haste and the listed keywords as counters, not ones it has already, nor
/// hexproof; it keeps them.
#[test]
fn super_adaptoid_learns() {
    let d = deck(&["Super-Adaptoid", "Vampire Nighthawk"]);
    let mut g = table(&d, 0);
    let hawk = put(&mut g, 0, 8);
    let s = put(&mut g, 0, 7);
    for kw in [FLYING, DEATHTOUCH, LIFELINK] {
        assert!(perm(&g, s).has(kw), "{:?}", g.log);
    }
    kill(&mut g, hawk);
    g.cleanup(0);
    g.recalc();
    assert!(perm(&g, s).has(FLYING) && !perm(&g, s).has(TRAMPLE));
    assert_eq!(pt(&g, s), (1, 2), "one legendary creature: itself");
}

/// Spider-Woman's victim "can't become untapped for as long as you control Spider-Woman".
#[test]
fn spider_woman_holds_while_she_stays() {
    let d = deck(&["Spider-Woman, Secret Agent"]);
    let mut g = table(&d, 0);
    let foe = put(&mut g, 1, CUB);
    let s = put(&mut g, 0, 7);
    assert!(perm(&g, foe).tapped);
    g.take_turn(1, false);
    assert!(perm(&g, foe).tapped && g.cant_become_untapped(foe));
    kill(&mut g, s);
    assert!(!g.cant_become_untapped(foe));
}

/// Winter Soldier gets +2/+0 for each Equipment; back with a finality counter, he is exiled the
/// next time he would die.
#[test]
fn winter_soldier_comes_back_once() {
    let d = deck(&["Winter Soldier, Icy Assassin", "Hawkeye's Bow"]);
    let mut g = table(&d, 3);
    let bow = put(&mut g, 0, 8);
    let w = put(&mut g, 0, 7);
    kill(&mut g, w);
    let k = d.cards[7].abilities.iter().position(|a| a.text.contains("from your graveyard")).unwrap();
    assert!(g.activate_from_graveyard(0, 0, k), "{:?}", g.log);
    settle(&mut g);
    let w = g.perms.iter().find(|x| x.card == Some((0, 7))).expect("back").id;
    assert_eq!((perm(&g, bow).attached, perm(&g, w).p, perm(&g, w).finality), (Some(w), 5, true));
    kill(&mut g, w);
    assert_eq!(g.players[0].exile, [7]);
}

/// The Incredible Hulk: "if multiple sources deal damage to him at the same time, his enrage
/// ability will trigger only once"; dead of it, there is still an additional combat phase but no
/// counters.
#[test]
fn the_hulk_is_enraged_once_by_many() {
    let d = deck(&["Bruce Banner"]);
    let mut g = table(&d, 0);
    let b = put(&mut g, 0, 7);
    let i = at(&g, b);
    g.transform(i);
    settle(&mut g);
    let foes: Vec<u32> = (0..3).map(|_| put(&mut g, 1, CUB)).collect();
    g.damage_step(0, &blocked(b, foes), false);
    settle(&mut g);
    assert_eq!((perm(&g, b).counters, perm(&g, b).damage), (1, 6), "{:?}", g.log);
}

/// The Sensational She-Hulk "will deal damage equal to the total amount of damage dealt to that
/// creature" by several blockers: 6 trampling through, then 6 from her.
#[test]
fn she_hulk_returns_the_total() {
    let d = deck(&["Jennifer Walters", "Ghalta, Primal Hunger"]);
    let mut g = table(&d, 0);
    let j = put(&mut g, 0, 7);
    let i = at(&g, j);
    g.transform(i);
    settle(&mut g);
    let big = put(&mut g, 0, 8);
    let foes: Vec<u32> = (0..3).map(|_| put(&mut g, 1, CUB)).collect();
    let before = life(&g, 1);
    g.damage_step(0, &blocked(big, foes), false);
    settle(&mut g);
    assert_eq!(life(&g, 1) - before, -12, "{:?}", g.log);
}

/// Misty Knight and Hawkeye's Bow: an already tapped creature doesn't become tapped.
#[test]
fn a_tapped_creature_doesnt_become_tapped() {
    let d = deck(&["Hawkeye's Bow", "Captain America, Living Legend"]);
    let mut g = table(&d, 0);
    let bow = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    let i = at(&g, bow);
    g.perms[i].attached = Some(cub);
    g.recalc();
    for tap in [true, true] {
        let i = at(&g, cub);
        if tap && !g.perms[i].tapped {
            g.perms[i].tapped = true;
            g.became_tapped(cub);
            settle(&mut g);
        }
    }
    assert_eq!(life(&g, 1), -1);
}

/// Reptil: both abilities in one turn: the last to resolve sets his size, and he has the
/// keywords of both and is no Human.
#[test]
fn reptil_is_both_dinosaurs() {
    let d = deck(&["Reptil, Dinomorpher"]);
    let mut g = table(&d, 3);
    let r = put(&mut g, 0, 7);
    let i = at(&g, r);
    g.perms[i].counters = 1;
    act(&mut g, r, "base power and toughness 3/5");
    assert_eq!(pt(&g, r), (4, 6));
    act(&mut g, r, "base power and toughness 6/6");
    let x = perm(&g, r);
    assert_eq!(((x.p, x.t), x.has(VIGILANCE), x.has(REACH), x.has(TRAMPLE)), ((7, 7), true, true, true), "{:?} {:?}", x.temp_base, g.log);
    assert!(!x.subtypes.iter().any(|s| s == "human") && x.subtypes.iter().any(|s| s == "dinosaur"));
    g.cleanup(0);
    g.recalc();
    let x = perm(&g, r);
    assert_eq!(((x.p, x.t), x.has(TRAMPLE)), ((2, 3), false));
    assert!(x.subtypes.iter().any(|s| s == "human"));
}

/// Hulk, Gamma Goliath reduces only generic mana, and only the others' power-ups.
#[test]
fn hulk_makes_power_ups_cheaper() {
    let d = deck(&["Hulk, Gamma Goliath", "Ultron Drone"]);
    for (hulk, lands, ok) in [(false, 5, false), (false, 6, true), (true, 3, true), (true, 2, false)] {
        let mut g = table(&d, 0);
        for _ in 0..lands {
            put(&mut g, 0, 1);
        }
        let drone = put(&mut g, 0, 8);
        if hulk {
            put(&mut g, 0, 7);
        }
        g.perms.iter_mut().for_each(|x| x.entered_turn = false);
        let k = ability_of(&g, drone, |a| matches!(a.trig, Trig::PowerUp(_)));
        assert_eq!(g.activate(0, drone, k), ok, "{hulk} {lands}");
    }
}

// ---- Cards whose text in data/cards.json wasn't the printed one (checked against Scryfall,
// 24 Dec 2026).

/// "It's not an additional trigger for an activated ability": the Staff and Bifur double
/// triggered abilities only, and still do with the printed words ("a triggered ability").
#[test]
fn triggered_abilities_trigger_twice() {
    let d = deck(&["Wizard's Staff", "Bifur, Melodic Rider", "Cloudblazer"]);
    assert!(d.cards[7].equipped_triggers_twice);
    let mut g = table(&d, 0);
    g.players[0].enduring_story = true;
    let b = put(&mut g, 0, 8);
    assert_eq!(perm(&g, b).counters, 2, "{:?}", g.log);
    put(&mut g, 0, 9);
    assert_eq!(drawn(&g, 0), 2, "not a Dwarf");
}

/// Vraska's Sculpture Treasure: "{T}, Sacrifice this token: Add one mana of any color".
#[test]
fn vraskas_treasures_make_mana() {
    let d = deck(&["Vraska, Soul of Stone"]);
    let mut g = table(&d, 0);
    let v = put(&mut g, 0, 7);
    trigger(&mut g, v, "whenever you cast");
    let t = g.perms.iter().find(|x| x.is_token()).expect("a token").clone();
    assert!(t.is(T_ARTIFACT) && t.is(T_CREATURE) && t.has(VIGILANCE), "{t:?}");
    assert_eq!((t.p, t.t), (1, 1));
    untap(&mut g);
    assert_eq!(g.sources(0).len(), 1);
}

/// Glóin the Mighty: {R}{R} at the first main phase only.
#[test]
fn gloin_adds_mana_once_a_turn() {
    let d = deck(&["Glóin the Mighty"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    g.phase_triggers(0, Phase::Main);
    settle(&mut g);
    assert_eq!(g.players[0].pool, 2, "{:?}", g.log);
}

/// Glamdring, Foe-hammer: instants and sorceries cost less by the equipped creature's power.
#[test]
fn glamdring_makes_spells_cheaper() {
    let d = deck(&["Glamdring, Foe-hammer", "Quick Study"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    assert_eq!(cost(&mut g, 8, CastOpts::default()), 3);
    let c = put(&mut g, 0, CUB);
    let i = at(&g, s);
    g.perms[i].attached = Some(c);
    g.recalc();
    assert_eq!(cost(&mut g, 8, CastOpts::default()), 1);
    assert_eq!(cost(&mut g, CUB, CastOpts::default()), g.players[0].cards[CUB as usize].mv as u32, "a creature");
}

// ---- More of the release notes.

/// Swordsman: every equipped creature that attacks connives, whoever attached what; and "up to
/// one target Equipment" moves to a creature as a Villain enters.
#[test]
fn swordsman_arms_and_connives() {
    let d = deck(&["Swordsman, Sharp Scoundrel", "Hawkeye's Bow", "Kingpin's Enforcers"]);
    let mut g = table(&d, 0);
    let bow = put(&mut g, 0, 8);
    let s = put(&mut g, 0, 7);
    assert_eq!(perm(&g, bow).attached, None, "he doesn't see himself");
    put(&mut g, 0, 9);
    let on = perm(&g, bow).attached.expect("attached");
    g.players[0].hand = vec![CUB];
    let drew = drawn(&g, 0);
    let was = perm(&g, on).counters;
    let k = ability_of(&g, s, |a| a.text.contains("connives"));
    g.pending.push(Pending {
        ctrl: 0,
        source: Some(s),
        card: (0, 7),
        back: false,
        ability: k as u16,
        snapshot: None,
        subject: Some(on),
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
    settle(&mut g);
    assert_eq!(drawn(&g, 0) - drew, 1, "{:?}", g.log);
    assert!(perm(&g, on).counters - was <= 1);
}

/// Captain America, Super-Soldier: damage or destruction takes one shield counter instead; it
/// is no regeneration, and doesn't stop a sacrifice. With it gone, no more hexproof.
#[test]
fn super_soldiers_shield_takes_one_blow() {
    let d = deck(&["Captain America, Super-Soldier"]);
    let mut g = table(&d, 0);
    let c = put(&mut g, 0, 7);
    let i = at(&g, c);
    g.damage_perm(i, 9, true);
    settle(&mut g);
    assert_eq!((perm(&g, c).damage, perm(&g, c).tapped), (0, false));
    g.destroy_all(&[c]);
    settle(&mut g);
    assert!(g.idx(c).is_none(), "{:?}", g.log);
    let c = put(&mut g, 0, 7);
    let i = at(&g, c);
    g.sacrifice(i);
    assert!(g.idx(c).is_none());
}

/// Baron Strucker: "do this only once each turn", for the first Villain it is done for.
#[test]
fn strucker_teaches_one_villain_a_turn() {
    let d = deck(&["Baron Strucker, HYDRA Overlord", "Kingpin's Enforcers"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    g.players[0].hand = vec![CUB; 4];
    put(&mut g, 0, 8);
    put(&mut g, 0, 8);
    assert_eq!(drawn(&g, 0), 1, "{:?}", g.log);
}

/// Jessica Jones, gone as her ability resolves: her power as she last was.
#[test]
fn jessica_jones_looks_with_her_last_power() {
    let d = deck(&["Jessica Jones, Private Eye"]);
    let mut g = table(&d, 0);
    let j = put(&mut g, 0, 7);
    untap(&mut g);
    act(&mut g, j, "stun counter");
    assert_eq!((g.players[0].exile.len(), perm(&g, j).tapped), (2, true), "{:?}", g.log);
    g.take_turn(1, false);
    g.take_turn(0, false);
    assert!(perm(&g, j).tapped, "the stun counter went instead");
}

/// "If one of these lands enters the battlefield at the same time as one or more other lands,
/// it doesn't take those lands into consideration when determining how many other lands you
/// control" (Deserted Beach and its cycle, here from Genesis Wave).
#[test]
fn lands_entering_together_dont_count_each_other() {
    let d = deck(&["Genesis Wave", "Deserted Beach"]);
    for (had, tapped) in [(1, true), (2, false)] {
        let mut g = table(&d, 0);
        for _ in 0..had {
            put(&mut g, 0, 0);
        }
        g.enter_together(|g| {
            for c in [0, 0, 8] {
                put(g, 0, c);
            }
        });
        let beach = g.perms.iter().find(|x| x.card == Some((0, 8))).unwrap();
        assert_eq!(beach.tapped, tapped, "{had} lands before");
    }
}

// ---- What the first batch changed and no test saw (its reviewer broke the code to find out).

/// State-based actions are checked before a trigger resolves (CR 704.3): the enrage counter
/// comes too late to save The Incredible Hulk from lethal burn.
#[test]
fn a_dead_creature_isnt_saved_by_its_own_trigger() {
    let d = deck(&["Bruce Banner", "Lightning Strike"]);
    for (damage, dies) in [(3, false), (5, true), (6, true)] {
        let mut g = table(&d, 3);
        let b = put(&mut g, 1, 7);
        let i = at(&g, b);
        g.transform(i);
        settle(&mut g);
        let i = at(&g, b);
        g.perms[i].damage = damage;
        if !dies {
            g.damage_perm(i, 3, false);
            settle(&mut g);
            assert_eq!(perm(&g, b).counters, 1);
            continue;
        }
        cast(&mut g, 8, CastOpts::default());
        assert!(g.idx(b).is_none(), "{:?}", g.log);
    }
}

/// Avengers Assemble!: a Hero that attacked still counts once it is gone; one that only stayed
/// home doesn't.
#[test]
fn avengers_assemble_remembers_an_attack() {
    let d = deck(&["Avengers Assemble!", "Hulkling, Burgeoning Bruiser"]);
    for attacks in [false, true] {
        let mut g = three(&d);
        put(&mut g, 0, 7);
        let h = put(&mut g, 0, 8);
        g.begin_turn_extra();
        g.players[0].px = Default::default();
        untap(&mut g);
        if attacks {
            g.players[1].life = 1;
            g.combat(0);
        }
        kill(&mut g, h);
        g.phase_triggers(0, Phase::End);
        settle(&mut g);
        assert_eq!(30 - g.players[0].library.len(), attacks as usize, "{:?}", g.log);
    }
}

/// The X chosen counts in a countered spell's mana value (Sound the Trumpets: 12, so no
/// recruit), and the counterspell's own mana value is what its caster's Ovika counts (3).
#[test]
fn a_countered_spells_mana_value_has_its_x() {
    let d = deck(&["Finale of Revelation", "Sound the Trumpets", "Ovika, Enigma Goliath"]);
    let mut g = table(&d, 0);
    for _ in 0..12 {
        put(&mut g, 0, 2);
    }
    for _ in 0..3 {
        put(&mut g, 1, 2);
    }
    put(&mut g, 1, 9);
    g.players[1].hand = vec![8];
    cast(&mut g, 7, CastOpts { x: Some(10), ..Default::default() });
    assert_eq!(drawn(&g, 0), 0, "countered: {:?}", g.log);
    assert_eq!((tokens(&g, 1), drawn(&g, 1)), (vec![(1, 1); 3], 0), "{:?}", g.log);
}

/// Loki copies a spell with mana value up to his power, the chosen X included.
#[test]
fn loki_counts_the_x() {
    let d = deck(&["Loki Laufeyson", "Exsanguinate"]);
    for (x, lost) in [(0, 0), (1, 1), (2, 2)] {
        let mut g = table(&d, 7);
        let l = put(&mut g, 0, 7);
        let i = at(&g, l);
        g.perms[i].counters = 1;
        g.recalc();
        untap(&mut g);
        act(&mut g, l, "when you next cast");
        cast(&mut g, 8, CastOpts { x: Some(x), ..Default::default() });
        // Power 3: X = 1 (mana value 3) is copied, X = 2 (4) isn't.
        assert_eq!(life(&g, 1), -(lost + (x == 1) as i32), "X = {x}: {:?}", g.log);
    }
}

/// Chaos Warp: an Aura it reveals enters attached to something it can enchant.
#[test]
fn chaos_warp_attaches_an_aura() {
    let d = deck(&["Chaos Warp", "Super Speed"]);
    let mut g = table(&d, 3);
    g.players[1].library = vec![8; 5].into();
    let cub = put(&mut g, 1, CUB);
    token(&mut g, 1, 5);
    cast(&mut g, 7, CastOpts::default());
    let aura = g.perms.iter().find(|x| x.card == Some((1, 8))).expect("the Aura");
    assert_eq!(aura.attached, Some(cub), "{:?}", g.log);
}

/// The Eagles Are Coming! takes a creature card back rather than a token, which would only
/// cease to exist.
#[test]
fn the_eagles_prefer_a_card() {
    let d = deck(&["The Eagles Are Coming!"]);
    let mut g = table(&d, 1);
    let t = token(&mut g, 0, 1);
    let cub = put(&mut g, 0, CUB);
    let _ = t;
    cast(&mut g, 7, CastOpts::default());
    assert!(g.idx(cub).is_none() && tokens(&g, 0).len() == 1, "{:?}", g.log);
    assert_eq!(g.players[0].hand, [CUB]);
}

/// Ultron's 2/2 copy of a Signet wasn't a creature as it entered: no creature entered this turn.
#[test]
fn no_creature_entered_with_ultrons_signet() {
    let d = deck(&["Ultron, Artificial Malevolence", "Arcane Signet"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    g.players[0].px = Default::default();
    put(&mut g, 0, 8);
    assert_eq!(tokens(&g, 0), [(2, 2)], "{:?}", g.log);
    assert_eq!(g.players[0].px.entered_types & T_CREATURE, 0);
}

/// A table where player 0's Vraska (card 7) has made one Sculpture Treasure: its id.
pub(super) fn vraska(d: &Prepared) -> (Game<'_>, u32) {
    let mut g = table(d, 0);
    let v = put(&mut g, 0, 7);
    trigger(&mut g, v, "whenever you cast");
    let t = g.perms.iter().find(|x| x.is_token()).expect("a token").id;
    (g, t)
}

/// Vraska's Sculpture Treasure is a creature, so it may convoke while summoning sick (CR
/// 702.51a); once it isn't, it is a source of mana and pays that way, not twice.
#[test]
fn a_sculpture_treasure_can_convoke() {
    let d = deck(&["Vraska, Soul of Stone", "Winter, Team Player"]);
    for sick in [true, false] {
        let (mut g, t) = vraska(&d);
        let i = at(&g, t);
        g.perms[i].sick = sick;
        let c = &d.cards[8];
        assert!(c.convoke);
        let why = Purpose::Spell { card: (0, 8), from_hand: true };
        let (tapped, _) = g.convoke_plan(0, c, Mana::generic(5), why);
        assert_eq!((tapped.contains(&t), g.sources(0).len()), (sick, !sick as usize));
    }
}

/// Paying with a Sculpture Treasure sacrifices it; its {T} waits for summoning sickness.
#[test]
fn paying_sacrifices_the_sculpture() {
    let d = deck(&["Vraska, Soul of Stone"]);
    let (mut g, t) = vraska(&d);
    let i = at(&g, t);
    g.perms[i].sick = true;
    assert!(!g.can_pay(0, &Mana::generic(1)), "summoning sick");
    let i = at(&g, t);
    g.perms[i].sick = false;
    assert!(g.pay(0, &Mana::generic(1)));
    g.run_pending();
    assert!(g.idx(t).is_none(), "sacrificed");
}
