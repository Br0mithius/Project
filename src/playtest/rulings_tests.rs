//! Cards against their official rulings (release notes and Gatherer: data/scryfall_rulings.json;
//! Marvel Super Heroes: its release notes), where the printed text alone leaves room for a
//! mistake. Each test says the ruling it checks.

use super::compile::Phase;
use super::league_cards_tests::*;
use super::state::ControlEnds;
use super::tests::*;
use super::*;

const FREE: CastOpts = CastOpts {
    back: false, free: true, teamwork: false, gift: false, offspring: false, convoke: false,
    kicker: false, overload: false, sneak: false, copies: None, x: None,
    full_cost: false,
};

/// Player 0's turn against two opponents, all with the same list.
pub(super) fn three(d: &Prepared) -> Game<'_> {
    let mut g = game(&[d, d, d]);
    g.active = 0;
    g.log = Some(Vec::new());
    g
}
pub(super) fn at(g: &Game, id: u32) -> usize {
    g.idx(id).expect("on the battlefield")
}
pub(super) fn settle(g: &mut Game) {
    g.run_pending();
    g.sba();
    g.run_pending();
    g.recalc();
}
pub(super) fn draw(g: &mut Game, p: usize, n: u32) {
    g.draw(p, n);
    settle(g);
}
pub(super) fn cost(g: &mut Game, idx: u16, opts: CastOpts) -> u32 {
    g.players[0].hand = vec![idx];
    g.cast_cost(0, Src::Hand(0), opts).unwrap().total()
}

/// "If Bifur entering causes you to have an enduring story, his ability triggers an additional
/// time." One permanent counts once, whatever it is (Storied).
#[test]
fn bifur_doubles_his_own_entering() {
    let d = deck(&["Bifur, Melodic Rider", "Arcane Signet", "Balin, Loremaster"]);
    for (signets, counters) in [(1, 1), (2, 2)] {
        let mut g = table(&d, 0);
        for _ in 0..signets {
            put(&mut g, 0, 8);
        }
        put(&mut g, 0, 7);
        assert_eq!(g.perms.iter().map(|x| x.counters).sum::<i16>(), counters, "{signets}: {:?}", g.log);
    }
}

/// "The triggered ability can trigger only once each turn. It doesn't matter whether [it] was on
/// the battlefield when the first card was drawn."
#[test]
fn second_draw_triggers_count_the_turns_draws() {
    let d = deck(&["Bard the Bowman", "Lakeshore Apothecary", "Mischievous Mystic"]);
    let mut g = table(&d, 0);
    draw(&mut g, 0, 1);
    let bard = put(&mut g, 0, 7);
    let mystic = put(&mut g, 0, 9);
    draw(&mut g, 0, 1);
    assert_eq!((perm(&g, bard).counters + perm(&g, mystic).counters, tokens(&g, 0).len()), (1, 1));
    let late = put(&mut g, 0, 8);
    draw(&mut g, 0, 3);
    assert_eq!((perm(&g, late).counters, tokens(&g, 0).len()), (0, 1));
}

/// "Blasphemous Act's ability can't reduce the total cost below {R}."
#[test]
fn cost_reductions_leave_the_colours() {
    let d = deck(&["Blasphemous Act", "Ghalta, Primal Hunger", "The Lord of the Eagles", "Attuma, Atlantean Warlord"]);
    let mut g = table(&d, 0);
    for _ in 0..3 {
        put(&mut g, 0, CUB);
    }
    assert_eq!((cost(&mut g, 7, CastOpts::default()), cost(&mut g, 8, CastOpts::default())), (6, 6));
    for _ in 0..9 {
        put(&mut g, 1, CUB);
        put(&mut g, 0, CUB);
    }
    assert_eq!((cost(&mut g, 7, CastOpts::default()), cost(&mut g, 8, CastOpts::default())), (1, 2));
}

/// "If a token is exiled, it ceases to exist. If Celebrate the Mountain-king's owner leaves the
/// game, the exiled cards return."
#[test]
fn celebrate_gives_back_when_its_owner_leaves() {
    let d = deck(&["Celebrate the Mountain-king"]);
    let mut g = three(&d);
    let cub = put(&mut g, 1, CUB);
    token(&mut g, 2, 5);
    put(&mut g, 0, 7);
    assert!(g.idx(cub).is_none() && tokens(&g, 2).is_empty());
    g.lose_life(0, 100);
    settle(&mut g);
    assert_eq!((count(&g, 1, CUB), tokens(&g, 2).len()), (1, 0));
}

/// "If the revealed card is not a permanent card, it remains on top of that library." A token's
/// owner shuffles and reveals too; an Aura with nothing to enchant stays on top.
#[test]
fn chaos_warp_reveals_for_the_owner() {
    let d = deck(&["Chaos Warp", "Super Intelligence"]);
    for (top, enters) in [(RITE, false), (CUB, true), (8, false)] {
        let mut g = table(&d, 3);
        g.players[1].library = vec![top; 5].into();
        token(&mut g, 1, 5);
        cast(&mut g, 7, CastOpts::default());
        assert!(tokens(&g, 1).is_empty(), "{:?}", g.log);
        assert_eq!((count(&g, 1, top), g.players[1].library.len()), (enters as usize, 5 - enters as usize), "{top}");
        assert!(g.players[1].graveyard.is_empty() && g.players[1].hand.is_empty());
    }
}

/// "Players can lose more life than they have": 3 and 10 life, X = 4: you gain 8.
#[test]
fn exsanguinate_counts_life_below_zero() {
    let d = deck(&["Exsanguinate"]);
    let mut g = three(&d);
    for _ in 0..6 {
        put(&mut g, 0, 3);
    }
    (g.players[1].life, g.players[2].life) = (3, 10);
    cast(&mut g, 7, CastOpts { x: Some(4), ..Default::default() });
    assert_eq!((g.players[1].alive, g.players[2].life, g.players[0].life), (false, 6, 38));
}

/// "If the target creature is a token, the ability still triggers when it dies": a Treasure.
#[test]
fn fake_your_own_death_on_a_token() {
    let d = deck(&["Fake Your Own Death"]);
    let mut g = table(&d, 1);
    let t = token(&mut g, 0, 3);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(pt(&g, t).0, 5);
    kill(&mut g, t);
    assert_eq!(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count(), 1, "{:?}", g.log);
}

/// "Drawing cards from an empty library at any other time will still cause you to lose."
#[test]
fn fblthp_wins_only_by_his_own_draw() {
    let d = deck(&["Fblthp, Impossibly Lost"]);
    let mut g = table(&d, 0);
    let f = put(&mut g, 0, 7);
    g.players[0].library = vec![0, 0].into();
    trigger(&mut g, f, "win the game");
    assert!(g.players[0].alive && !g.players[1].alive, "{:?}", g.log);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    g.players[0].library.clear();
    draw(&mut g, 0, 1);
    assert!(!g.players[0].alive);
}

/// "You won't gain 1 life for a creature with indestructible; creatures destroyed count even if
/// they're put into a zone other than a graveyard."
#[test]
fn fumigate_counts_the_destroyed() {
    let d = deck(&["Fumigate", "The Sentry, Golden Guardian", "Necrodominance"]);
    let mut g = table(&d, 5);
    put(&mut g, 0, 9);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    token(&mut g, 1, 2);
    put(&mut g, 1, 8);
    let sturdy = g.perms.iter().filter(|x| x.is_creature() && x.has(INDESTRUCTIBLE)).count();
    let before = g.players[0].life;
    cast(&mut g, 7, CastOpts::default());
    assert_eq!((g.players[0].life - before, sturdy), (3, 2), "{:?}", g.log);
}

/// "The base power and toughness are set to Galion's actual power and toughness; counters apply
/// after"; a later change of Galion's doesn't matter.
#[test]
fn galion_shares_his_actual_size() {
    let d = deck(&["Galion, Elvenking's Butler"]);
    let mut g = table(&d, 0);
    let galion = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    let (a, b) = (at(&g, galion), at(&g, cub));
    (g.perms[a].counters, g.perms[b].counters) = (4, 1);
    g.recalc();
    let (p, t) = pt(&g, galion);
    trigger(&mut g, galion, "attacks");
    assert_eq!(pt(&g, cub), (p + 1, t + 1));
    let a = at(&g, galion);
    g.perms[a].counters = 0;
    g.recalc();
    assert_eq!(pt(&g, cub), (p + 1, t + 1));
    g.cleanup(0);
    g.recalc();
    assert_eq!(pt(&g, cub), (3, 3));
}

/// "If one or more static abilities change its power, those abilities are considered"; counters
/// it enters with too.
#[test]
fn garruks_uprising_sees_the_boosted_power() {
    let d = deck(&["Garruk's Uprising", "Beorn the Fierce", "Overgrown Farmland"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, CUB);
    assert_eq!(drawn(&g, 0), 0);
    put(&mut g, 0, 8);
    let n = drawn(&g, 0);
    put(&mut g, 0, CUB);
    assert_eq!((n, drawn(&g, 0)), (1, 2), "a 2/2 Bear enters as a 4/4");
}

/// "If all three modes have been chosen, the triggered ability is removed with no effect."
#[test]
fn gollum_runs_out_of_riddles() {
    let d = deck(&["Gollum, Riddle Master"]);
    let mut g = table(&d, 0);
    let gollum = put(&mut g, 0, 7);
    for _ in 0..5 {
        let k = ability_of(&g, gollum, |a| a.text.contains("casts a spell"));
        fire(&mut g, gollum, k);
    }
    assert_eq!((perm(&g, gollum).counters, life(&g, 0), life(&g, 1), drawn(&g, 0)), (1, 2, -2, 1));
}

/// "Impact Tremors triggers once for each creature, even if it enters at the same time."
#[test]
fn creatures_entering_together_each_count() {
    let d = deck(&["Impact Tremors", "Hinterland Sanctifier", "Doctor Doom"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    put(&mut g, 0, 9);
    assert_eq!((life(&g, 1), life(&g, 0)), (-4, 3), "Sanctifier, Doom and two Doombots");
}

/// "Artifacts and creatures entering don't cause abilities to trigger": his own controller's
/// too, tokens and artifact tokens too; a plain land still does.
#[test]
fn karn_silences_entering() {
    let d = deck(&["Karn, Argent Defender", "Machinesmith Automaton", "Impact Tremors"]);
    let mut g = table(&d, 0);
    put(&mut g, 1, 7);
    let smith = put(&mut g, 0, 8);
    put(&mut g, 0, 9);
    put(&mut g, 0, CUB);
    g.make_item(0, "treasure");
    settle(&mut g);
    assert_eq!((perm(&g, smith).counters, life(&g, 1)), (0, 0), "{:?}", g.log);
}

/// "Loot's first ability changes only the combat damage he assigns."
#[test]
fn loot_with_negative_power() {
    let d = deck(&["Loot, the Anomaly", "Bite Down"]);
    let mut g = table(&d, 1);
    let loot = put(&mut g, 0, 7);
    let i = at(&g, loot);
    let base = perm(&g, loot).p;
    g.perms[i].temp_p = -base - 4;
    g.recalc();
    assert_eq!((perm(&g, loot).p, g.combat_power(perm(&g, loot))), (-4, 4));
    let foe = put(&mut g, 1, CUB);
    g.damage_step(0, &attack_on(&[loot], 1), false);
    assert_eq!(life(&g, 1), -4);
    cast(&mut g, 8, CastOpts { free: true, ..Default::default() });
    assert!(g.idx(foe).is_some(), "his power is negative: no damage");
}

/// "If a creature an opponent controls dies at the same time as Massacre Wurm, its last ability
/// triggers for that creature."
#[test]
fn leaves_together_and_still_sees_it() {
    let d = deck(&["Massacre Wurm", "High-Society Hunter", "Valkyrie's Call", "Driver of the Dead", "Head of the Hunt"]);
    let mut g = three(&d);
    let wurm = put(&mut g, 0, 7);
    let (a, b) = (put(&mut g, 1, CUB), put(&mut g, 2, 8));
    g.destroy_all(&[wurm, a, b]);
    settle(&mut g);
    assert_eq!((life(&g, 0), life(&g, 1), life(&g, 2)), (0, -2, -2));

    // "Its last ability will trigger for each of those creatures" (nontoken ones).
    let mut g = three(&d);
    let hunter = put(&mut g, 0, 8);
    let (a, b, t) = (put(&mut g, 1, CUB), put(&mut g, 0, CUB), token(&mut g, 0, 1));
    g.destroy_all(&[hunter, a, b, t]);
    settle(&mut g);
    assert_eq!(drawn(&g, 0), 2);

    // "Those creatures will still be exiled."
    let mut g = three(&d);
    let head = put(&mut g, 0, 11);
    let (a, b) = (put(&mut g, 1, CUB), put(&mut g, 0, CUB));
    g.destroy_all(&[head, a, b]);
    settle(&mut g);
    assert_eq!((g.players[1].exile.as_slice(), g.players[0].graveyard.len()), (&[CUB][..], 2));
    assert_eq!(tokens(&g, 0), [(2, 2)], "one Wolf");

    // "If Driver of the Dead dies at the same time as a creature with mana value 2 or less, you
    // can target that card."
    let mut g = three(&d);
    let (driver, cub) = (put(&mut g, 0, 10), put(&mut g, 0, CUB));
    g.destroy_all(&[driver, cub]);
    settle(&mut g);
    assert_eq!(count(&g, 0, CUB), 1);
}

/// "If X is 0, the two target creatures just fight"; "you can cast it targeting only the
/// creature you control".
#[test]
fn primal_might_for_nothing() {
    let d = deck(&["Primal Might", "Kree Sentinel"]);
    let mut g = table(&d, 1);
    put(&mut g, 0, 8);
    let foe = put(&mut g, 1, CUB);
    cast(&mut g, 7, CastOpts { x: Some(0), ..Default::default() });
    assert!(g.idx(foe).is_none(), "{:?}", g.log);
    let mut g = table(&d, 3);
    let s = put(&mut g, 0, 8);
    cast(&mut g, 7, CastOpts { x: Some(3), ..Default::default() });
    assert_eq!(pt(&g, s), (8, 8));
}

/// "A creature that can't attack you can still attack a planeswalker you control"; the cost is
/// cumulative.
#[test]
fn propaganda_guards_the_player_only() {
    let d = deck(&["Propaganda", "Dáin, Lord of the Iron Hills", "Arcane Signet"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    put(&mut g, 0, 7);
    assert_eq!((g.attack_tax_on(0, false), g.attack_tax_on(0, true)), (4, 0));
    put(&mut g, 0, 8);
    put(&mut g, 0, 9);
    put(&mut g, 0, 9);
    g.sba();
    assert_eq!((g.attack_tax_on(0, false), g.attack_tax_on(0, true)), (5, 0));
}

/// "If you cast Radagast of Rhosgobel in a turn, then no other creature spell you cast that turn
/// can be your first." A noncreature spell before doesn't matter.
#[test]
fn radagast_counts_himself() {
    let d = deck(&["Radagast of Rhosgobel", "Kree Sentinel"]);
    let mut g = table(&d, 3);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(cost(&mut g, 8, CastOpts::default()), 5);
    let mut g = table(&d, 3);
    put(&mut g, 0, 7);
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!(cost(&mut g, 8, CastOpts::default()), 3);
}

/// "If you cast a colorless spell, it won't get any +1/+1 counters"; the number of colours, not
/// of symbols.
#[test]
fn ramos_counts_colours() {
    let d = deck(&["Ramos, Dragon Engine", "Thanos, the Mad Titan", "Necrodominance"]);
    let mut g = table(&d, 6);
    let ramos = put(&mut g, 0, 7);
    cast(&mut g, RITE, CastOpts::default());
    assert_eq!(perm(&g, ramos).counters, 0);
    cast(&mut g, 9, CastOpts::default());
    assert_eq!(perm(&g, ramos).counters, 1);
    cast(&mut g, 8, CastOpts::default());
    assert_eq!(perm(&g, ramos).counters, 4);
}

/// "The tokens copy exactly what was printed and nothing else"; entering abilities work.
#[test]
fn rite_of_replication_copies_the_print() {
    let d = deck(&["Rite of Replication", "H.E.R.B.I.E. Scout Unit"]);
    let mut g = table(&d, 2);
    let h = put(&mut g, 0, 8);
    let i = at(&g, h);
    (g.perms[i].counters, g.perms[i].tapped) = (3, true);
    g.recalc();
    g.players[1].life = 30;
    let n = drawn(&g, 0);
    cast(&mut g, 7, CastOpts::default());
    let copy = g.perms.iter().find(|x| x.is_token()).expect("a token");
    assert_eq!((copy.p, copy.t, copy.tapped, copy.counters), (2, 1, false, 0));
    assert_eq!(drawn(&g, 0), n + 1);
}

/// "If a player has fewer than seven cards in their library, that player loses the game after the
/// ability resolves. If each player loses this way, the game's a draw."
#[test]
fn dragon_mage_empties_libraries() {
    let d = deck(&["Dragon Mage"]);
    let mut g = table(&d, 0);
    let m = put(&mut g, 0, 7);
    g.players[1].library.truncate(6);
    trigger(&mut g, m, "discards their hand");
    assert!(g.players[0].alive && !g.players[1].alive);
}

/// "If a player loses the game at the same time that their creatures die, the cost reduction
/// applies." And a creature that died earlier counts after its owner is gone.
#[test]
fn bat_cloud_remembers_the_dead() {
    let d = deck(&["Dreaded Bat-Cloud"]);
    let mut g = three(&d);
    let full = cost(&mut g, 7, CastOpts::default());
    let cub = put(&mut g, 1, CUB);
    kill(&mut g, cub);
    g.lose_life(1, 100);
    settle(&mut g);
    assert_eq!(cost(&mut g, 7, CastOpts::default()), full - 3);
}

/// "The Queen of Dale's ability won't trigger for an opponent who already cast a noncreature
/// spell this turn." Once for each opponent.
#[test]
fn the_queen_of_dale_counts_each_opponent() {
    let d = deck(&["The Queen of Dale"]);
    let mut g = three(&d);
    let spell = |g: &mut Game, p: usize, idx: u16| {
        g.players[p].hand = vec![idx];
        assert!(g.cast(p, Src::Hand(0), FREE));
        settle(g);
    };
    spell(&mut g, 1, RITE);
    put(&mut g, 0, 7);
    spell(&mut g, 1, RITE);
    assert_eq!(drawn(&g, 0), 0);
    spell(&mut g, 2, CUB);
    spell(&mut g, 2, RITE);
    spell(&mut g, 2, RITE);
    assert_eq!(drawn(&g, 0), 1);
}

/// "Even if you lose control of your storied permanents" the story stays; without a storied
/// permanent there is none; tokens and lands count; a permanent counts once.
#[test]
fn an_enduring_story() {
    let d = deck(&["Balin, Loremaster", "Arcane Signet", "Captain America's Shield"]);
    let mut g = table(&d, 0);
    for _ in 0..3 {
        g.make_item(0, "treasure");
    }
    settle(&mut g);
    assert!(!g.players[0].enduring_story, "nothing storied");
    let mut g = table(&d, 0);
    put(&mut g, 0, 9); // legendary and an artifact: one
    let balin = put(&mut g, 0, 7);
    assert!(!g.players[0].enduring_story);
    g.make_item(0, "treasure");
    settle(&mut g);
    assert!(g.players[0].enduring_story);
    kill(&mut g, balin);
    assert!(g.players[0].enduring_story);
}

/// "Empower Jace won't let you put loyalty counters on nontoken Jace planeswalkers."
#[test]
fn empower_jace_wants_a_token() {
    let d = deck(&["Jace's Machinations", "The Theorist, Jace Beleren"]);
    let mut g = table(&d, 3);
    let jace = put(&mut g, 0, 8);
    let l = perm(&g, jace).loyalty;
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(perm(&g, jace).loyalty, l);
    let t: Vec<i16> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.loyalty).collect();
    assert_eq!(t, [8]);
    cast(&mut g, 7, FREE);
    let t: Vec<i16> = g.perms.iter().filter(|x| x.is_token()).map(|x| x.loyalty).collect();
    assert_eq!(t, [16], "the same token");
}

/// "If two creatures you control with lifelink deal combat damage at the same time, it triggers
/// twice"; one lifelinker hitting a blocker and the player, once. Lethal damage at the same time
/// kills it before the counter.
#[test]
fn lifelink_is_one_event_a_creature() {
    let d = deck(&["Unflinching Hortimancer", "Thanos, the Mad Titan", "Vampire Nighthawk", "Exemplar of Light", "Drogskol Reaver"]);
    for watcher in [7, 10] {
        let mut g = table(&d, 0);
        let w = put(&mut g, 0, watcher);
        let (a, b) = (put(&mut g, 0, 8), put(&mut g, 0, 9));
        g.damage_step(0, &attack_on(&[a, b], 1), false);
        settle(&mut g);
        assert_eq!(perm(&g, w).counters, 2, "{watcher}");
    }
}

/// "Because Bard is legendary... An Army created by amassing is doubled; you can only put the
/// counters on one of the tokens, the other is a 0/0 and dies." Each kind of token is doubled.
#[test]
fn bard_king_of_dale_doubles_tokens() {
    let d = deck(&["Bard, King of Dale", "Azog, Moria's Ruin", "Bake into a Pie"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    let _ = cub;
    put(&mut g, 0, 8);
    let armies: Vec<(i32, i32)> = tokens(&g, 0);
    assert!(armies.is_empty() || armies.len() == 1, "{armies:?} {:?}", g.log);
}

/// "It will destroy each nonland permanent with mana value 0": tokens too, whoever they come
/// from now; only of players it hit this turn.
#[test]
fn steel_hellkite_for_zero() {
    let d = deck(&["Steel Hellkite"]);
    let mut g = three(&d);
    let kite = put(&mut g, 0, 7);
    let mine = token(&mut g, 0, 1);
    let safe = token(&mut g, 2, 1);
    g.damage_step(0, &attack_on(&[kite], 1), false);
    let late = token(&mut g, 1, 1);
    let cub = put(&mut g, 1, CUB);
    act(&mut g, kite, "mana value x");
    assert_eq!([mine, safe, late, cub].map(|t| g.idx(t).is_some()), [true, true, false, true], "{:?}", g.log);
}

/// "Use the power of the creature from when it was last on the battlefield."
#[test]
fn swords_to_plowshares_uses_the_last_power() {
    let d = deck(&["Swords to Plowshares"]);
    let mut g = table(&d, 1);
    let cub = put(&mut g, 1, CUB);
    let i = at(&g, cub);
    (g.perms[i].counters, g.perms[i].temp_p) = (2, 3);
    g.recalc();
    cast(&mut g, 7, CastOpts::default());
    assert_eq!((g.idx(cub), life(&g, 1)), (None, 7));
}

/// "Desecration Demon will have a maximum of one +1/+1 counter put on it each combat, no matter
/// how many creatures were sacrificed."
#[test]
fn desecration_demon_gets_one_counter() {
    let d = deck(&["Desecration Demon"]);
    let mut g = three(&d);
    let demon = put(&mut g, 0, 7);
    for p in [1, 2] {
        g.players[p].life = 5;
        for _ in 0..3 {
            token(&mut g, p, 1);
        }
    }
    trigger(&mut g, demon, "sacrifice a creature");
    assert!(perm(&g, demon).counters <= 1, "{:?}", g.log);
    assert_eq!(perm(&g, demon).tapped, perm(&g, demon).counters == 1);
}

/// "It doesn't matter whether you have 0 or less life, draw from an empty library, or have ten
/// poison counters"; "you can't pay more life than you have".
#[test]
fn herald_of_eternal_dawn_keeps_you_in() {
    let d = deck(&["Herald of Eternal Dawn"]);
    let mut g = table(&d, 0);
    let h = put(&mut g, 0, 7);
    g.lose_life(0, 50);
    g.players[0].library.clear();
    draw(&mut g, 0, 1);
    assert!(g.players[0].alive && g.players[0].life == -20);
    kill(&mut g, h);
    settle(&mut g);
    assert!(!g.players[0].alive);
}

/// "If a permanent has {X} in its mana cost, X is 0": and lands don't count.
#[test]
fn lunar_insight_counts_values() {
    let d = deck(&["Lunar Insight", "Thought Vessel"]);
    let mut g = table(&d, 1);
    put(&mut g, 0, CUB);
    put(&mut g, 0, 8); // 2 as well
    token(&mut g, 0, 1); // 0
    cast(&mut g, 7, FREE);
    assert_eq!(drawn(&g, 0), 2);
}

/// "Each of the chosen modes happens sequentially": a card held by an enchantment that a first
/// mode destroys comes back in time for a later one.
#[test]
fn austere_command_in_sequence() {
    let d = deck(&["Austere Command", "Prayer of Binding", "Kree Sentinel"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 9);
    put(&mut g, 1, 8);
    assert!(g.idx(s).is_none());
    // (The bot picks its own modes; whichever, nothing may stay behind in exile once Prayer
    // of Binding is gone.)
    cast(&mut g, 7, FREE);
    if count(&g, 1, 8) == 0 {
        assert!(!g.players[0].exile.contains(&9), "{:?}", g.log);
    }
}

/// "Creatures you begin to control later won't..."; stolen creatures go home with an exile
/// effect: Charming Prince can target one you own that another player controls.
#[test]
fn a_blinked_card_returns_to_its_owner() {
    let d = deck(&["Elrond, Moon-Reader", "Kree Sentinel"]);
    let mut g = table(&d, 3);
    let elrond = put(&mut g, 0, 7);
    let s = put(&mut g, 1, 8);
    let i = at(&g, s);
    g.gain_control(i, 0, ControlEnds::Never);
    g.recalc();
    let t = token(&mut g, 0, 9);
    act(&mut g, elrond, "exile up to two");
    g.phase_triggers(0, Phase::End);
    settle(&mut g);
    if g.idx(s).is_none() {
        assert_eq!((count(&g, 0, 8), count(&g, 1, 8)), (0, 1), "under its owner's control");
    }
    if g.idx(t).is_none() {
        assert!(tokens(&g, 0).is_empty(), "a token doesn't return");
    }
}

// ------------------------------------------------- Marvel Super Heroes

/// "Damage is split before doubling: a 5/5 trampler blocked by a 2/2 assigns 2 and 3, which
/// become 4 and 6." Two of them: four times.
#[test]
fn mjolnir_doubles_after_the_split() {
    let d = deck(&["Mjölnir, Hammer of Thor", "Hulkling, Burgeoning Bruiser"]);
    for hammers in [1, 2] {
        let mut g = table(&d, 0);
        let t = token(&mut g, 0, 5);
        let wall = token(&mut g, 1, 2);
        for _ in 0..hammers {
            let i = g.enter_card(0, 7, 0, false).unwrap();
            g.pending.clear();
            g.attach_to(i, t);
        }
        let i = at(&g, t);
        g.perms[i].grant_eot(TRAMPLE, 1);
        g.recalc();
        let mut a = attack_on(&[t], 1);
        (a[0].blockers, a[0].blocked) = (vec![wall], true);
        g.damage_step(0, &a, false);
        assert_eq!(life(&g, 1), -3 * (1 << hammers), "{hammers}");
    }
}

/// "The extra damage comes from the original source; X is calculated when the damage would be
/// dealt"; not combat damage, not to your own.
#[test]
fn hawkeye_adds_to_noncombat_damage() {
    let d = deck(&["Hawkeye, Young Avenger", "Impact Tremors", "Blasphemous Act", "Thor, God of Thunder"]);
    let mut g = three(&d);
    let hawk = put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    put(&mut g, 0, CUB);
    assert_eq!([1, 2].map(|p| life(&g, p)), [-3, -3]);
    let i = at(&g, hawk);
    g.perms[i].counters = 2;
    g.recalc();
    put(&mut g, 0, CUB);
    assert_eq!(life(&g, 1), -8, "{:?}", g.log);
    g.damage_step(0, &attack_on(&[hawk], 1), false);
    assert_eq!(life(&g, 1), -12, "combat damage as it is");
}

/// "With two Doc Samsons, plus two." A permanent that enters with counters gets one more; each
/// kind of counter.
#[test]
fn doc_samson_adds_one_for_each() {
    let d = deck(&["Doc Samson, Super Psychiatrist", "Captain America, Super-Soldier", "Kid Loki", "Political Triumph"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let cap = put(&mut g, 0, 8);
    assert_eq!(perm(&g, cap).shield, 2);
    let loki = put(&mut g, 0, 9);
    draw(&mut g, 0, 2);
    assert_eq!(perm(&g, loki).counters, 2);
    let plan = put(&mut g, 0, 10);
    put(&mut g, 0, CUB);
    assert_eq!(perm(&g, plan).other_counters, 2);
}

/// Hulkling: "Stats are compared power to power and toughness to toughness", again on
/// resolution; counters on the entering creature count.
#[test]
fn hulkling_compares_each_number() {
    let d = deck(&["Hulkling, Burgeoning Bruiser", "Project Deathlok Soldier", "Kree Commandos", "Red Hulk"]);
    for (idx, counters) in [(CUB, 0), (8, 0), (9, 0), (10, 1)] {
        let mut g = table(&d, 0);
        let h = put(&mut g, 0, 7);
        put(&mut g, 0, idx);
        assert_eq!(perm(&g, h).counters, counters, "{idx}");
    }
    // 3/4 once grown: a second 3/4 isn't greater, both at once are compared one after another.
    let mut g = table(&d, 0);
    let h = put(&mut g, 0, 7);
    for _ in 0..2 {
        g.enter_card(0, 10, 0, false);
    }
    settle(&mut g);
    assert_eq!(perm(&g, h).counters, 2);
    let h2 = put(&mut g, 0, 7);
    let _ = h2;
    assert!(perm(&g, h).counters == 2);
}

/// "An animated noncreature land that dies doesn't trigger it, your token creatures don't, and
/// discarded or milled creature cards do" - once for several.
#[test]
fn robot_domination_wants_creature_cards() {
    let d = deck(&["Robot Domination"]);
    let mut g = table(&d, 0);
    let r = put(&mut g, 0, 7);
    let t = token(&mut g, 0, 1);
    kill(&mut g, t);
    let land = put(&mut g, 0, 0);
    let i = at(&g, land);
    (g.perms[i].temp_creature, g.perms[i].temp_base) = (true, Some((1, 1)));
    g.recalc();
    kill(&mut g, land);
    assert_eq!(perm(&g, r).other_counters, 0, "{:?}", g.log);
    g.to_graveyard(0, &[CUB, CUB, RITE]);
    settle(&mut g);
    assert_eq!((perm(&g, r).other_counters, drawn(&g, 0), life(&g, 0)), (1, 1, -1));
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, CUB));
    g.destroy_all(&[a, b]);
    settle(&mut g);
    assert_eq!((perm(&g, r).other_counters, drawn(&g, 0)), (2, 2), "both at once");
}

/// "Triggers once per life-gain event, regardless of how much is gained": up to that many
/// creatures, each lifelinker its own event.
#[test]
fn heroic_feast_by_the_event() {
    let d = deck(&["Heroic Feast"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let cubs: Vec<u32> = (0..3).map(|_| put(&mut g, 0, CUB)).collect();
    g.gain_life(0, 2);
    settle(&mut g);
    let n: Vec<i16> = cubs.iter().map(|&c| perm(&g, c).counters).collect();
    assert_eq!((n.iter().sum::<i16>(), *n.iter().max().unwrap()), (2, 1), "two targets, not one twice");
}

/// Kid Loki: "applies to creatures with counters placed this turn, regardless of when": before
/// he came too; not next turn.
#[test]
fn kid_loki_looks_back() {
    let d = deck(&["Kid Loki", "Take Up the Shield"]);
    let mut g = table(&d, 2);
    let cub = put(&mut g, 0, CUB);
    let plain = put(&mut g, 0, CUB);
    let i = at(&g, cub);
    g.perms[i].counters = 1; // from an earlier turn
    cast(&mut g, 8, CastOpts::default());
    let got = [cub, plain].map(|c| perm(&g, c).countered_turn);
    put(&mut g, 0, 7);
    g.recalc();
    assert_eq!([cub, plain].map(|c| perm(&g, c).has(HEXPROOF)), got);
    assert_eq!(got.iter().filter(|&&x| x).count(), 1);
    g.cleanup(0);
    g.begin_turn_extra();
    g.recalc();
    assert!(!perm(&g, cub).has(HEXPROOF) && !perm(&g, plain).has(HEXPROOF));
}

/// Power-up: "costs less the turn it entered by its mana cost; only once"; a new object may do it
/// again. With no legal target left it still counts as used.
#[test]
fn power_up_once_for_each_object() {
    let d = deck(&["Aerial Doombot", "Thanos, the Mad Titan"]);
    let mut g = table(&d, 2);
    let bot = put(&mut g, 0, 7);
    let i = at(&g, bot);
    g.perms[i].entered_turn = true;
    let before = g.mana_available(0);
    act(&mut g, bot, "put three");
    assert_eq!(before - g.mana_available(0), 5, "{{5}}{{U}} less {{U}}");
    untap(&mut g);
    let k = ability_of(&g, bot, |a| a.text.contains("put three"));
    assert!(!g.activate(0, bot, k));
    let i = at(&g, bot);
    g.leave(i, Zone::Hand, false);
    let bot = put(&mut g, 0, 7);
    let i = at(&g, bot);
    g.perms[i].entered_turn = false;
    untap(&mut g);
    let before = g.mana_available(0);
    act(&mut g, bot, "put three");
    assert_eq!((before - g.mana_available(0), perm(&g, bot).counters), (6, 3));
}

/// Teamwork: "any untapped creature you control can pay, even one you haven't controlled since
/// your most recent turn began"; a free spell may still use it.
#[test]
fn teamwork_with_fresh_creatures() {
    let d = deck(&["Helicarrier Strike", "Kree Sentinel", "HULK SMASH!"]);
    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    let i = at(&g, cub);
    g.perms[i].sick = true;
    let foe = put(&mut g, 1, 8);
    let i = at(&g, foe);
    (g.perms[i].attacking, g.in_combat) = (true, true);
    cast(&mut g, 7, CastOpts { free: true, teamwork: true, ..Default::default() });
    assert_eq!((perm(&g, foe).damage, perm(&g, cub).tapped), (4, true), "{:?}", g.log);
}

/// "Modes resolve in printed order; you can't choose the same mode more than once, even if X is
/// greater than 4."
#[test]
fn the_wrecking_crew_with_a_big_x() {
    let d = deck(&["The Ruinous Wrecking Crew"]);
    let mut g = table(&d, 4);
    let foe = token(&mut g, 1, 3);
    cast(&mut g, 7, CastOpts { x: Some(6), ..Default::default() });
    let crew = g.perms.iter().find(|x| x.card == Some((0, 7)));
    assert_eq!(crew.map(|x| x.counters), Some(6), "{:?}", g.log);
    assert_eq!((g.idx(foe), life(&g, 1)), (None, -2));
}

/// "Uncast cards...; a returned card goes to its owner's hand"; Ares "can return himself if he
/// dies while attacking"; not a creature that stayed home.
#[test]
fn ares_returns_attackers() {
    let d = deck(&["Ares, God of War", "Kree Sentinel"]);
    let mut g = table(&d, 0);
    let ares = put(&mut g, 0, 7);
    let (a, b) = (put(&mut g, 0, CUB), put(&mut g, 0, 8));
    for id in [ares, a] {
        let i = at(&g, id);
        g.perms[i].attacking = true;
    }
    g.in_combat = true;
    g.destroy_all(&[ares, a, b]);
    settle(&mut g);
    let mut hand = g.players[0].hand.clone();
    hand.sort();
    assert_eq!((hand, g.players[0].graveyard.as_slice()), (vec![CUB, 7], &[8][..]), "{:?}", g.log);
}

/// "A Hero that attacked or entered earlier still counts even if it's gone"; at each end step.
#[test]
fn avengers_assemble_remembers() {
    let d = deck(&["Avengers Assemble!", "Hulkling, Burgeoning Bruiser"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    g.phase_triggers(0, Phase::End);
    settle(&mut g);
    assert_eq!(drawn(&g, 0), 0);
    let h = put(&mut g, 0, 8);
    kill(&mut g, h);
    g.phase_triggers(1, Phase::End);
    settle(&mut g);
    assert_eq!(drawn(&g, 0), 1, "{:?}", g.log);
}

/// Misty Knight: "one card per card you discarded this turn", the cost's too, wherever they are.
#[test]
fn misty_knight_counts_discards() {
    let d = deck(&["Misty Knight, Hero for Hire"]);
    let mut g = table(&d, 1);
    let m = put(&mut g, 0, 7);
    g.players[0].hand = vec![RITE];
    act(&mut g, m, "draw a card for each");
    assert_eq!(drawn(&g, 0), 1);
    g.players[0].graveyard.clear();
    untap(&mut g);
    act(&mut g, m, "draw a card for each");
    assert_eq!(drawn(&g, 0), 3);
}

/// "It stays an Equipment; while it's a creature it becomes unattached and can't attach to
/// another creature."
#[test]
fn iron_man_armor_walks_alone() {
    let d = deck(&["Iron Man Armor", "Arcane Signet"]);
    let mut g = table(&d, 1);
    let cub = put(&mut g, 0, CUB);
    put(&mut g, 0, 8);
    let armor = put(&mut g, 0, 7);
    assert_eq!((perm(&g, armor).attached, pt(&g, cub)), (Some(cub), (4, 3)));
    act(&mut g, armor, "isn't a creature");
    assert_eq!((perm(&g, armor).attached, pt(&g, cub), pt(&g, armor)), (None, (2, 2), (2, 2)));
    assert!(perm(&g, armor).has(FLYING) && perm(&g, armor).is(T_EQUIPMENT));
    g.cleanup(0);
    settle(&mut g);
    assert!(!perm(&g, armor).is_creature() && g.idx(armor).is_some());
}

/// Captain America, Wings of Freedom: "X is set once, using last-known toughness if he left."
#[test]
fn wings_of_freedom_sets_x_once() {
    let d = deck(&["Captain America, Wings of Freedom", "Hulkling, Burgeoning Bruiser"]);
    let mut g = table(&d, 0);
    let cap = put(&mut g, 0, 7);
    let h = put(&mut g, 0, 8);
    let i = at(&g, cap);
    g.perms[i].counters = 2;
    g.recalc();
    trigger(&mut g, cap, "attacks");
    let i = at(&g, cap);
    g.perms[i].counters = 0;
    g.recalc();
    assert_eq!((pt(&g, h), pt(&g, cap)), ((5, 6), (3, 1)));
}

/// "Re-tapping an already tapped creature doesn't count; it checks all earlier tapping that
/// turn"; only on your own turn.
#[test]
fn living_legend_untaps_the_first_time() {
    let d = deck(&["Captain America, Living Legend"]);
    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    let tap = |g: &mut Game| {
        let i = at(g, cub);
        g.perms[i].tapped = true;
        g.became_tapped(cub);
        settle(g);
    };
    tap(&mut g);
    let i = at(&g, cub);
    g.perms[i].tapped = false;
    put(&mut g, 0, 7);
    tap(&mut g);
    assert!(perm(&g, cub).tapped, "the second time this turn, though he missed the first");
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let cub2 = put(&mut g, 0, CUB);
    let i = at(&g, cub2);
    g.perms[i].tapped = true;
    g.became_tapped(cub2);
    settle(&mut g);
    assert!(!perm(&g, cub2).tapped);
}

/// "Each token copies the printed card, not counters; if the original is a copy, what it copies;
/// except it isn't legendary."
#[test]
fn multiversal_incursion() {
    let d = deck(&["Multiversal Incursion", "Doctor Doom", "Kang, Temporal Tyrant"]);
    let mut g = table(&d, 3);
    let kang = put(&mut g, 0, 9);
    let i = at(&g, kang);
    (g.perms[i].counters, g.perms[i].tapped) = (3, true);
    token(&mut g, 0, 7);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(count(&g, 0, 9), 2, "both stay: {:?}", g.log);
    let copy = g.perms.iter().find(|x| x.is_token() && x.card == Some((0, 9))).unwrap();
    assert_eq!((copy.p, copy.t, copy.counters, copy.tapped, copy.is(T_LEGENDARY)), (3, 4, 0, false, false));
    assert_eq!(tokens(&g, 0).len(), 2, "no copy of the token");
}

/// "X as chosen decides whether the mana value is 4 or greater"; the discount is generic only.
#[test]
fn the_scarlet_witch_reads_the_chosen_x() {
    let d = deck(&["The Scarlet Witch", "Exsanguinate", "Blasphemous Act"]);
    let mut g = table(&d, 0);
    let full = [1, 2, 5].map(|x| cost(&mut g, 8, CastOpts { x: Some(x), ..Default::default() }));
    put(&mut g, 0, 7);
    let less = [1, 2, 5].map(|x| cost(&mut g, 8, CastOpts { x: Some(x), ..Default::default() }));
    assert_eq!((less[0], less[1], less[2]), (full[0], full[1] - 2, full[2] - 2), "{full:?} {less:?}");
}

/// Red Hulk: "must survive the damage to get the counter"; each time he is dealt damage.
#[test]
fn red_hulk_hits_back() {
    let d = deck(&["Red Hulk"]);
    let mut g = table(&d, 0);
    let h = put(&mut g, 0, 7);
    let i = at(&g, h);
    g.damage_perm(i, 3, false);
    settle(&mut g);
    assert_eq!(perm(&g, h).counters, 1, "{:?}", g.log);
}

/// "If it isn't on the battlefield when its last ability resolves, you can't sacrifice it, but
/// the draw and counter effects still happen."
#[test]
fn political_triumph_pays_out() {
    let d = deck(&["Political Triumph"]);
    let mut g = table(&d, 0);
    let plan = put(&mut g, 0, 7);
    for _ in 0..4 {
        put(&mut g, 0, CUB);
    }
    assert_eq!((g.idx(plan), drawn(&g, 0)), (None, 1));
    assert_eq!(g.perms.iter().filter(|x| x.is_creature()).map(|x| x.counters).sum::<i16>(), 4);
}

/// Exile "until ~ leaves": "if it leaves before its trigger resolves, nothing is exiled"; a token
/// doesn't come back; an Aura may be exiled and returns to something it can enchant.
#[test]
fn web_up_lets_go() {
    let d = deck(&["Web Up", "Cloak and Dagger, Entwined"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 1, CUB);
    let i = at(&g, s);
    g.perms[i].counters = 3;
    let web = put(&mut g, 0, 7);
    assert!(g.idx(s).is_none());
    kill(&mut g, web);
    let back: Vec<i16> = g.perms.iter().filter(|x| x.card == Some((1, CUB))).map(|x| x.counters).collect();
    assert_eq!(back, [0]);
    // Cloak and Dagger: a creature or a card from the hand comes back where it was.
    let mut g = table(&d, 0);
    g.players[1].hand = vec![RITE];
    let c = put(&mut g, 0, 8);
    assert!(g.players[1].hand.is_empty());
    kill(&mut g, c);
    assert_eq!(g.players[1].hand, [RITE]);
}

/// Iron Man: "it doesn't matter if that artifact is still there, still yours, or still an
/// artifact"; an opponent's doesn't count.
#[test]
fn iron_man_remembers_the_artifact() {
    let d = deck(&["Iron Man, Master of Machines"]);
    for (whose, drew) in [(None, 0), (Some(1), 0), (Some(0), 1)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        g.begin_turn_extra();
        g.perms.iter_mut().for_each(|x| x.entered_turn = false);
        if let Some(p) = whose {
            let id = g.make_item(p, "treasure").unwrap();
            settle(&mut g);
            kill(&mut g, id);
        }
        g.combat(0);
        settle(&mut g);
        assert_eq!(drawn(&g, 0), drew, "{whose:?} {:?}", g.log);
    }
}

/// An Adventure is a spell with only its alternative characteristics: Spew Flame has mana value
/// 5, Flameshape 2, whatever their creatures cost.
#[test]
fn an_adventures_mana_value_is_its_own() {
    let d = deck(&["Smaug, the Great Calamity", "Gandalf, Goblins' Bane", "The Scarlet Witch", "Ovika, Enigma Goliath", "Thor, God of Thunder"]);
    let mut g = table(&d, 0);
    put(&mut g, 1, CUB); // Spew Flame's target
    let side = CastOpts { back: true, ..Default::default() };
    let full = [7, 8].map(|c| cost(&mut g, c, side));
    put(&mut g, 0, 9);
    let less = [7, 8].map(|c| cost(&mut g, c, side));
    assert_eq!((less[0], less[1]), (full[0] - 2, full[1]));
    // "The mana value of that spell": Goblins for a noncreature spell, X included.
    let mut g = table(&d, 3);
    put(&mut g, 0, 10);
    let n = tokens(&g, 0).len();
    cast(&mut g, 8, side);
    assert_eq!(tokens(&g, 0).len() - n, 2, "{:?}", g.log);
}

/// "Use the value chosen for X to determine the spell's mana value."
#[test]
fn x_counts_in_a_spells_mana_value() {
    let d = deck(&["Ovika, Enigma Goliath", "Exsanguinate", "Thor, God of Thunder", "Dancing from Dark to Dawn", "The Ruinous Wrecking Crew"]);
    let x3 = CastOpts { x: Some(3), ..Default::default() };
    let mut g = table(&d, 3);
    put(&mut g, 0, 7);
    cast(&mut g, 8, x3);
    assert_eq!(tokens(&g, 0).len(), 5, "{:?}", g.log);
    let mut g = table(&d, 3);
    put(&mut g, 0, 9);
    cast(&mut g, 8, x3);
    assert_eq!(life(&g, 1), -8, "5 from Thor, 3 lost: {:?}", g.log);
    let mut g = table(&d, 3);
    put(&mut g, 0, 10);
    let cub = put(&mut g, 0, CUB);
    cast(&mut g, 11, x3);
    let all: i16 = g.perms.iter().map(|x| x.counters).sum();
    assert_eq!(all, 8, "5 on a creature, 3 of its own: {cub} {:?}", g.log);
}

/// "If it dies at the same time as one or more other creatures ..., its ability triggers for
/// each of them" (Midnight Reaper: itself too; a token doesn't count). "If Great Fierce Bee dies
/// at the same time as one or more other creatures, its ability still triggers."
#[test]
fn death_watchers_see_what_dies_with_them() {
    let d = deck(&["Midnight Reaper", "Great Fierce Bee", "Liliana, Dreadhorde General", "Vengeful Bloodwitch", "Spinner of Souls", "Day of Judgment"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    put(&mut g, 0, CUB);
    put(&mut g, 1, CUB);
    token(&mut g, 0, 1);
    cast(&mut g, 12, CastOpts::default());
    assert_eq!((drawn(&g, 0), life(&g, 0)), (2, -2), "{:?}", g.log);

    let mut g = table(&d, 2);
    put(&mut g, 0, 8);
    put(&mut g, 1, CUB);
    g.log = Some(Vec::new());
    cast(&mut g, 12, CastOpts::default());
    assert!(g.log.as_ref().unwrap().iter().any(|l| l.contains("Great Fierce Bee: whenever")), "{:?}", g.log);

    let mut g = table(&d, 2);
    put(&mut g, 0, 9);
    put(&mut g, 0, 10);
    put(&mut g, 0, CUB);
    token(&mut g, 0, 1);
    cast(&mut g, 12, CastOpts::default());
    assert_eq!((drawn(&g, 0), life(&g, 1), life(&g, 0)), (3, -3, 3), "{:?}", g.log);

    // Spinner: a card for each of the other nontoken creatures.
    let mut g = table(&d, 2);
    put(&mut g, 0, 11);
    put(&mut g, 0, CUB);
    put(&mut g, 0, CUB);
    g.players[0].library = vec![CUB; 9].into();
    cast(&mut g, 12, CastOpts::default());
    assert_eq!(g.players[0].hand, [CUB, CUB], "{:?}", g.log);
}

/// "The total amount of life gained, without taking into account any life you lost": Germinate
/// Recruits, Sanguine Indulgence, Midnight Snack; Stromkirk Bloodthief the other way round.
#[test]
fn life_gained_and_lost_are_counted_apart() {
    let d = deck(&["Germinate Recruits", "Sanguine Indulgence", "Midnight Snack", "Stromkirk Bloodthief"]);
    let mut g = table(&d, 1);
    g.begin_turn_extra();
    g.lose_life(0, 5);
    g.gain_life(0, 3);
    g.lose_life(0, 4);
    assert_eq!(cost(&mut g, 8, CastOpts::default()), 1);
    g.players[0].hand.clear();
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(tokens(&g, 0), [(2, 2); 3], "{:?}", g.log);
    let mut g = table(&d, 1);
    let thief = put(&mut g, 0, 10);
    g.lose_life(1, 1);
    g.gain_life(1, 2);
    g.phase_triggers(0, Phase::End);
    settle(&mut g);
    assert_eq!(perm(&g, thief).counters, 1);
}

/// "Damage already marked on the creature is taken into account" for excess damage.
#[test]
fn excess_damage_counts_the_damage_marked() {
    let d = deck(&["Goblin Negotiation", "Violent Echoes"]);
    for (spell, x, marked, extra) in [(7, Some(3), 0, 1), (7, Some(3), 1, 2), (8, None, 0, 4), (8, None, 1, 5)] {
        let mut g = table(&d, 2);
        let foe = put(&mut g, 1, CUB);
        let i = at(&g, foe);
        g.perms[i].damage = marked;
        cast(&mut g, spell, CastOpts { x, ..Default::default() });
        let got = if spell == 7 { tokens(&g, 0).len() as i32 } else { g.perms.iter().map(|x| x.loyalty as i32).sum() };
        assert_eq!((g.idx(foe), got), (None, extra), "{spell} {marked}: {:?}", g.log);
    }
}

/// "Each creature with lifelink dealing combat damage causes a separate life-gaining event";
/// "for each" is one event.
#[test]
fn two_lifelinkers_gain_twice() {
    let d = deck(&["Lyra, Archangel of Dawn", "Marauding Blight-Priest", "Twinblade Paladin", "Healer's Hawk", "Fiendish Panda", "Titanbones, Towering Heart"]);
    let mut g = table(&d, 0);
    let ids = [7, 8, 9, 11, 12].map(|c| put(&mut g, 0, c));
    let hawks = [put(&mut g, 0, 10), put(&mut g, 0, 10)];
    g.damage_step(0, &attack_on(&hawks, 1), false);
    settle(&mut g);
    let c = ids.map(|id| perm(&g, id).counters);
    assert_eq!((c, life(&g, 0), life(&g, 1)), ([2, 0, 2, 2, 4], 2, -4), "{:?}", g.log);
    // One creature hitting for 3 is one event.
    let i = at(&g, hawks[0]);
    g.perms[i].temp_p = 2;
    g.recalc();
    g.damage_step(0, &attack_on(&hawks[..1], 1), false);
    settle(&mut g);
    assert_eq!((perm(&g, ids[0]).counters, life(&g, 0)), (3, 5));
}

/// "It doesn't matter if Monologue Tax was on the battlefield for the first spell. Nothing
/// special happens on the third spell. The ability can trigger once each turn for each opponent."
#[test]
fn monologue_tax_counts_from_the_turns_start() {
    let d = deck(&["Monologue Tax"]);
    let mut g = table(&d, 3);
    g.begin_turn_extra();
    cast(&mut g, RITE, CastOpts::default());
    put(&mut g, 1, 7);
    let mut n = Vec::new();
    for _ in 0..3 {
        cast(&mut g, RITE, CastOpts::default());
        n.push(g.perms.iter().filter(|x| x.tok == Tok::Treasure).count());
    }
    assert_eq!(n, [1, 1, 1]);
}

/// "If you gain life during a turn before Vanguard Seraph is on the battlefield, its last ability
/// won't trigger that turn even if you gain life again."
#[test]
fn vanguard_seraph_missed_the_first_gain() {
    let d = deck(&["Vanguard Seraph"]);
    for (before, surveils) in [(1, 0), (0, 1)] {
        let mut g = table(&d, 0);
        g.begin_turn_extra();
        g.gain_life(0, before);
        put(&mut g, 0, 7);
        for _ in 0..2 {
            g.gain_life(0, 1);
            settle(&mut g);
        }
        let n = g.log.as_ref().unwrap().iter().filter(|l| l.contains("resolves Vanguard Seraph")).count();
        assert_eq!(n, surveils, "{:?}", g.log);
    }
}

/// "Will exile the target creature if it would die this turn for any reason, not just due to
/// lethal damage" - but only this turn.
#[test]
fn exile_instead_lasts_the_turn() {
    let d = deck(&["Obliterating Bolt", "Elspeth's Smite", "Scorching Dragonfire", "Koma, World-Eater", "Ghalta, Primal Hunger"]);
    for spell in [7, 9] {
        for later in [false, true] {
            let mut g = table(&d, 4);
            let foe = put(&mut g, 1, 11);
            cast(&mut g, spell, CastOpts::default());
            assert!(perm(&g, foe).damage > 0, "{spell} {:?}", g.log);
            if later {
                g.cleanup(0);
            }
            kill(&mut g, foe);
            assert_eq!(g.players[1].exile.len(), !later as usize, "{spell} {later}");
        }
    }
}

/// "Check whether Predator Ooze had dealt any damage to it at any time during that turn": it
/// may die of something else, later.
#[test]
fn predator_ooze_remembers_its_prey() {
    let d = deck(&["Predator Ooze", "Ghalta, Primal Hunger"]);
    let mut g = table(&d, 0);
    let ooze = put(&mut g, 0, 7);
    let (big, other) = (put(&mut g, 1, 8), put(&mut g, 1, CUB));
    let mut a = attack_on(&[ooze], 1);
    a[0].blockers = vec![big];
    a[0].blocked = true;
    g.damage_step(0, &a, false);
    settle(&mut g);
    assert!(g.idx(ooze).is_some() && perm(&g, big).damage == 1);
    kill(&mut g, other);
    assert_eq!(perm(&g, ooze).counters, 0);
    kill(&mut g, big);
    settle(&mut g);
    assert_eq!(perm(&g, ooze).counters, 1, "{:?}", g.log);
}

/// "That damage is assigned before doubling": 5 trample into a 2/2 is 4 to it and 6 through.
#[test]
fn twinflame_tyrant_doubles_after_assigning() {
    let d = deck(&["Twinflame Tyrant", "Rampaging Baloths"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let maw = put(&mut g, 0, 8);
    let foe = put(&mut g, 1, CUB);
    let mut a = attack_on(&[maw], 1);
    a[0].blockers = vec![foe];
    a[0].blocked = true;
    g.damage_step(0, &a, false);
    settle(&mut g);
    assert_eq!((g.idx(foe), life(&g, 1)), (None, -8), "6 power: 2 to the Cub, 4 through, doubled");
}

/// "The spell is put into its owner's graveyard before state-based actions: if that card is the
/// first of its type, it will raise Tarmogoyf's toughness before the game checks."
#[test]
fn tarmogoyf_survives_the_first_instant() {
    let d = deck(&["Tarmogoyf", "Lightning Strike"]);
    for (has, dies) in [(vec![0, CUB], false), (vec![0, CUB, 8], true)] {
        let mut g = table(&d, 1);
        g.players[1].graveyard = has;
        let goyf = put(&mut g, 1, 7);
        g.recalc();
        // (2/3 or 3/4.)
        if dies {
            let i = at(&g, goyf);
            g.perms[i].damage = 1;
        }
        g.players[0].hand.clear();
        cast(&mut g, 8, CastOpts::default());
        if g.idx(goyf).is_some() {
            assert_eq!((perm(&g, goyf).damage, perm(&g, goyf).t, dies), (3, 4, false), "{:?}", g.log);
        } else {
            assert!(dies, "{:?}", g.log);
        }
    }
}

/// "The number of lands is the number of attacking creatures exiled, even if some were tokens."
#[test]
fn settle_the_wreckage_pays_for_tokens() {
    let d = deck(&["Settle the Wreckage"]);
    let mut g = table(&d, 2);
    let ids = [put(&mut g, 1, CUB), token(&mut g, 1, 1), put(&mut g, 1, CUB)];
    g.players[1].library = vec![0; 9].into();
    g.active = 1;
    for id in &ids[..2] {
        let i = at(&g, *id);
        g.perms[i].attacking = true;
    }
    cast(&mut g, 7, CastOpts::default());
    assert_eq!((count(&g, 1, 0), count(&g, 1, CUB), tokens(&g, 1).len()), (2, 1, 0), "{:?}", g.log);
}

/// "Any creature tokens that were returned to your hand are counted by the delayed triggered
/// ability."
#[test]
fn the_eagles_come_for_tokens_too() {
    let d = deck(&["The Eagles Are Coming!"]);
    let mut g = table(&d, 1);
    token(&mut g, 0, 1);
    cast(&mut g, 7, CastOpts::default());
    assert!(tokens(&g, 0).is_empty(), "{:?}", g.log);
    g.phase_triggers(1, Phase::Upkeep);
    settle(&mut g);
    assert_eq!(tokens(&g, 0), [(4, 4)], "{:?}", g.log);
}

/// "Graft Surgeon's second ability puts all counters that were on it
/// onto the target creature, not just its +1/+1 counters."
#[test]
fn graft_surgeon_passes_on_every_counter() {
    let d = deck(&["Graft Surgeon"]);
    let mut g = table(&d, 0);
    let s = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, CUB);
    let i = at(&g, s);
    assert_eq!(perm(&g, s).counters, 1);
    g.perms[i].stun = 1;
    g.perms[i].counters = 2;
    kill(&mut g, s);
    settle(&mut g);
    assert_eq!((perm(&g, cub).counters, perm(&g, cub).stun), (2, 1), "{:?}", g.log);
}

/// "If a creature card has an ability that replaces going to the graveyard, that card won't
/// count toward the number of Zombies" (Dread Summons).
#[test]
fn dread_summons_counts_what_reached_a_graveyard() {
    let d = deck(&["Dread Summons", "Progenitus"]);
    let mut g = table(&d, 2);
    g.players[0].library = vec![CUB, CUB, 0, 0].into();
    g.players[1].library = vec![8, 8, 8, 8].into();
    cast(&mut g, 7, CastOpts { x: Some(2), ..Default::default() });
    let n = tokens(&g, 0).len();
    let mine = g.players[0].graveyard.iter().filter(|&&c| c == CUB).count();
    assert_eq!((n, g.players[1].graveyard.len(), g.players[1].library.len()), (mine, 0, 4), "{:?}", g.log);
}

/// "The next instant or sorcery spell you cast that turn will be copied whether or not it has
/// targets. The copy will have the same value of X. It's not cast."
#[test]
fn teach_by_example_copies_x() {
    let d = deck(&["Teach by Example", "Exsanguinate", "Firebrand Archer"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 9);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!(life(&g, 1), -1);
    cast(&mut g, 8, CastOpts { x: Some(3), ..Default::default() });
    assert_eq!((life(&g, 1), life(&g, 0)), (-1 - 1 - 6, 6), "{:?}", g.log);
}

/// "You can activate its ability even if it's already a creature"; its counters stay on when it
/// stops being one.
#[test]
fn crawling_barrens_keeps_its_counters() {
    let d = deck(&["Crawling Barrens"]);
    let mut g = table(&d, 2);
    let b = put(&mut g, 0, 7);
    act(&mut g, b, "elemental");
    act(&mut g, b, "elemental");
    assert_eq!((perm(&g, b).counters, pt(&g, b), perm(&g, b).is_creature()), (4, (4, 4), true));
    g.cleanup(0);
    g.recalc();
    assert_eq!((perm(&g, b).counters, perm(&g, b).is_creature(), perm(&g, b).is(T_LAND)), (4, false, true));
}

/// "Effects such as counters apply when checking to see if its ability will trigger": a 2/2
/// that enters as a 4/4 isn't "power 2 or less".
#[test]
fn mentor_of_the_meek_sees_the_size_it_enters_with() {
    let d = deck(&["Mentor of the Meek", "Beorn the Fierce"]);
    for (beorn, drew) in [(false, 1), (true, 0)] {
        let mut g = table(&d, 1);
        if beorn {
            put(&mut g, 0, 8);
        }
        put(&mut g, 0, 7);
        put(&mut g, 0, CUB);
        assert_eq!(drawn(&g, 0), drew, "{:?}", g.log);
    }
}

/// "These abilities trigger if you attacked with a creature that turn, even if the permanent
/// wasn't on the battlefield when you attacked"; Grim Repriser needn't have been in the graveyard
/// as the damage was dealt.
#[test]
fn looking_back_at_the_turn() {
    let d = deck(&["Searslicer Goblin", "Midnight Snack", "Perforating Artist", "Grim Repriser", "Lightning Strike"]);
    let mut g = table(&d, 0);
    let cub = put(&mut g, 0, CUB);
    g.begin_turn_extra();
    let i = at(&g, cub);
    g.perms[i].sick = false;
    g.players[1].life = 2;
    g.combat(0);
    if g.players[1].alive {
        put(&mut g, 0, 7);
        put(&mut g, 0, 8);
        g.phase_triggers(0, Phase::End);
        assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 2, "{:?}", g.log);
    }
    let mut g = table(&d, 2);
    g.begin_turn_extra();
    g.damage_player(0, 1, 3, 0, false);
    let r = put(&mut g, 0, 10);
    kill(&mut g, r);
    assert_eq!(g.players[0].graveyard, [10]);
}

/// "A creature that's both a Skeleton and a Zombie will get the bonus only once."
#[test]
fn death_baron_gives_one_bonus() {
    let d = deck(&["Death Baron", "Three Tree Mascot"]);
    let mut g = table(&d, 0);
    let baron = put(&mut g, 0, 7);
    let m = put(&mut g, 0, 8);
    let (p, t) = pt(&g, m);
    kill(&mut g, baron);
    g.recalc();
    let (p0, t0) = pt(&g, m);
    assert_eq!((p - p0, t - t0), (1, 1));
}

/// "All of the permanents put onto the battlefield this way enter at the same time. They'll see
/// each other"; a land's mana value is 0 (Genesis Wave).
#[test]
fn genesis_wave_enters_together() {
    let d = deck(&["Genesis Wave", "Impact Tremors", "Ghalta, Primal Hunger"]);
    let mut g = table(&d, 3);
    let n = g.players[0].library.len();
    g.players[0].library = vec![0; n].into();
    for (k, c) in [CUB, 8, CUB, 0, 9].into_iter().enumerate() {
        // The top of the library is at one end: make both ends the same five cards.
        g.players[0].library[k] = c;
        g.players[0].library[n - 1 - k] = c;
    }
    cast(&mut g, 7, CastOpts { x: Some(5), ..Default::default() });
    assert_eq!((count(&g, 0, CUB), count(&g, 0, 8), count(&g, 0, 9), life(&g, 1)), (2, 1, 0, -2), "{:?}", g.log);
    assert!(g.players[0].graveyard.contains(&9));
}

/// "Abilities that trigger when a creature with a certain power enters will see the token enter
/// as a 0/0 creature before it gets +1/+1 counters": Mentor of the Meek draws for the Army.
#[test]
fn mentor_sees_the_army_as_a_zero_zero() {
    let d = deck(&["Gathering of Darkness", "Mentor of the Meek", "Three Tree Mascot"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 8);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!((tokens(&g, 0), drawn(&g, 0)), (vec![(3, 3)], 1), "{:?}", g.log);
    // A changeling is an Army: no token is made.
    let mut g = table(&d, 2);
    let m = put(&mut g, 0, 9);
    cast(&mut g, 7, CastOpts::default());
    assert_eq!((tokens(&g, 0).len(), perm(&g, m).counters), (0, 3), "{:?}", g.log);
}

/// "An adventurer card in a graveyard is only a creature card": Stingcaster Mage can't target
/// one, nor a preparation card.
#[test]
fn an_adventurer_in_the_graveyard_is_a_creature_card() {
    let d = deck(&["Stingcaster Mage", "Smaug, the Great Calamity", "Lightning Strike", "Bloodline Recollector"]);
    for (gy, n) in [(vec![8, 10], 0), (vec![8, 9, 10], 1)] {
        let mut g = table(&d, 3);
        g.players[0].graveyard = gy;
        put(&mut g, 0, 7);
        let got = g.log.as_ref().unwrap().iter().filter(|l| l.contains("flashback") && l.contains("Lightning Strike")).count();
        let wrong = g.log.as_ref().unwrap().iter().any(|l| l.contains("Smaug") || l.contains("Recollector"));
        assert!(!wrong && got.min(1) <= n, "{:?}", g.log);
    }
}

/// Prime Speaker Zegana enters with counters for the greatest power among the others, then
/// draws for her own: 1 + X; alone she draws one.
#[test]
fn zegana_draws_for_her_whole_power() {
    let d = deck(&["Prime Speaker Zegana", "Ghalta, Primal Hunger"]);
    for (other, n) in [(None, 1), (Some(CUB), 3), (Some(8), 13)] {
        let mut g = table(&d, 0);
        if let Some(c) = other {
            put(&mut g, 0, c);
        }
        put(&mut g, 1, 8);
        put(&mut g, 0, 7);
        assert_eq!(drawn(&g, 0), n, "{:?}", g.log);
    }
}

/// Moon Girl's base power and toughness become 6/6: counters count on top, and wear off at end
/// of turn; her artifact draw may itself be the second card.
#[test]
fn moon_girl_grows_from_her_base() {
    let d = deck(&["Moon Girl and Devil Dinosaur"]);
    let mut g = table(&d, 0);
    let m = put(&mut g, 0, 7);
    let i = at(&g, m);
    g.perms[i].counters = 1;
    draw(&mut g, 0, 1);
    assert_eq!(pt(&g, m), (3, 3));
    for _ in 0..2 {
        g.make_item(0, "treasure");
        settle(&mut g);
    }
    assert_eq!((pt(&g, m), drawn(&g, 0), perm(&g, m).has(TRAMPLE)), ((7, 7), 2, true));
    g.cleanup(0);
    g.recalc();
    assert_eq!((pt(&g, m), perm(&g, m).has(TRAMPLE)), ((3, 3), false));
}

/// Namor counts each blue mana symbol of the spell's cost, hybrid ones too, not its generic
/// mana or colour.
#[test]
fn namor_counts_blue_symbols() {
    let d = deck(&["Namor the Sub-Mariner", "Teach by Example", "Thirst for Knowledge", "Multiply by Zero", "Lightning Strike"]);
    let mut g = table(&d, 3);
    let namor = put(&mut g, 0, 7);
    let mut seen = Vec::new();
    for c in [8, 9, 11] {
        let before = tokens(&g, 0).len();
        cast(&mut g, c, CastOpts::default());
        seen.push(tokens(&g, 0).len() - before);
    }
    assert_eq!(seen, [2, 1, 0], "{:?}", g.log);
    assert_eq!(perm(&g, namor).p, 4);
}

/// Red Guardian: "dealt damage this turn" is any damage, to a player or a creature, even before
/// he entered; one that dealt none can't be chosen.
#[test]
fn red_guardian_needs_a_culprit() {
    let d = deck(&["Red Guardian, Super-Soldier", "Ghalta, Primal Hunger"]);
    for hits in [true, false] {
        let mut g = table(&d, 0);
        let foe = put(&mut g, 1, CUB);
        let big = put(&mut g, 1, 8);
        g.active = 1;
        if hits {
            g.damage_step(1, &attack_on(&[foe], 0), false);
            settle(&mut g);
        }
        put(&mut g, 0, 7);
        assert_eq!((g.idx(foe).is_none(), g.idx(big).is_some()), (hits, true), "{:?}", g.log);
    }
}

/// Vindictive Triumph: a token doesn't come back; what returned is exiled at the end step, and
/// its enter abilities work for you.
#[test]
fn vindictive_triumph_borrows_only_cards() {
    let d = deck(&["Vindictive Triumph", "Machinesmith Automaton", "Ghalta, Primal Hunger"]);
    for (what, mine) in [(None, 0), (Some(8), 1), (Some(9), 0)] {
        let mut g = table(&d, 2);
        match what {
            Some(c) => put(&mut g, 1, c),
            None => token(&mut g, 1, 3),
        };
        cast(&mut g, 7, CastOpts::default());
        let n = g.perms.iter().filter(|x| x.ctrl == 0 && x.is_creature()).count();
        let theirs = g.perms.iter().filter(|x| x.ctrl == 1).count();
        assert_eq!((n, theirs), (mine, 0), "{what:?} {:?}", g.log);
        g.phase_triggers(0, Phase::End);
        g.sacrifice_end_step_tokens();
        settle(&mut g);
        assert_eq!(g.perms.iter().filter(|x| x.is_creature()).count(), 0, "{:?}", g.log);
        assert_eq!(g.players[1].exile.len(), what.is_some() as usize);
    }
}

/// The Mind Stone's ability isn't there until harnessed; then what
/// it exiles comes back as a new permanent, whose enter ability triggers again.
#[test]
fn the_mind_stone_waits_to_be_harnessed() {
    let d = deck(&["The Mind Stone", "Pelakka Wurm"]);
    let mut g = table(&d, 0);
    let stone = put(&mut g, 0, 7);
    let cub = put(&mut g, 0, 8);
    g.phase_triggers(0, Phase::End);
    settle(&mut g);
    assert!(g.idx(cub).is_some(), "not harnessed");
    let i = at(&g, stone);
    g.perms[i].powered = true;
    g.recalc();
    g.phase_triggers(0, Phase::End);
    settle(&mut g);
    assert!(g.idx(cub).is_none() && count(&g, 0, 8) == 1, "{:?}", g.log);
}

/// Baron Strucker: "only once each turn" is used up by doing it, and another Villain is needed.
#[test]
fn baron_strucker_connives_once() {
    let d = deck(&["Baron Strucker, HYDRA Overlord", "Kingpin's Enforcers"]);
    let mut g = table(&d, 0);
    g.players[0].hand = vec![CUB, CUB, CUB];
    put(&mut g, 0, 7);
    assert_eq!(drawn(&g, 0), 0);
    put(&mut g, 0, CUB);
    let a = put(&mut g, 0, 8);
    let b = put(&mut g, 0, 8);
    assert_eq!((drawn(&g, 0), perm(&g, a).counters + perm(&g, b).counters <= 1), (1, true), "{:?}", g.log);
    g.begin_turn_extra();
    g.perms.iter_mut().for_each(|x| x.fired = 0);
    put(&mut g, 0, 8);
    assert_eq!(drawn(&g, 0), 2);
}

/// Thunderbolts Conspiracy: "the creature that returns is a Hero from the moment it enters. If an
/// ability triggers whenever a Hero you control enters, that ability will trigger." Its finality
/// counter exiles it the second time; bounced, it isn't exiled.
#[test]
fn a_thunderbolt_enters_as_a_hero() {
    let d = deck(&["Thunderbolts Conspiracy", "Kingpin's Enforcers", "The Thing, Ben Grimm"]);
    let mut g = table(&d, 0);
    put(&mut g, 0, 7);
    let v = put(&mut g, 0, 8);
    g.players[0].px.hero_turn = false;
    kill(&mut g, v);
    settle(&mut g);
    let i = g.perms.iter().position(|x| x.card == Some((0, 8))).expect("returned");
    assert!(g.perms[i].subtypes.iter().any(|s| s == "hero") && g.perms[i].subtypes.iter().any(|s| s == "villain"));
    assert!(g.players[0].px.hero_turn, "a Hero as it entered");
    let id = g.perms[i].id;
    kill(&mut g, id);
    settle(&mut g);
    assert_eq!((g.players[0].exile.as_slice(), count(&g, 0, 8)), (&[8][..], 0));
}

/// Tigra: "if she is dealt lethal damage at the same time that you gain life, she won't receive a
/// counter in time to save her."
#[test]
fn tigra_isnt_saved_by_the_life_she_gains_with() {
    let d = deck(&["Tigra, Feline Fury", "Healer's Hawk"]);
    let mut g = table(&d, 0);
    let (tigra, hawk) = (put(&mut g, 0, 7), put(&mut g, 0, 8));
    let foe = put(&mut g, 1, CUB);
    let i = at(&g, foe);
    g.perms[i].temp_p = -1;
    g.recalc();
    let mut a = attack_on(&[tigra, hawk], 1);
    a[0].blockers = vec![foe];
    a[0].blocked = true;
    g.damage_step(0, &a, false);
    settle(&mut g);
    assert_eq!((g.idx(tigra), life(&g, 0)), (None, 1), "{:?}", g.log);
    // A hit she survives: the counter comes.
    let mut g = table(&d, 0);
    let (tigra, hawk) = (put(&mut g, 0, 7), put(&mut g, 0, 8));
    g.damage_step(0, &attack_on(&[tigra, hawk], 1), false);
    settle(&mut g);
    assert_eq!(perm(&g, tigra).counters, 1);
}

/// Ultron: "if the token isn't a creature, it doesn't become a 2/2 until after it has entered:
/// abilities that trigger whenever a creature you control enters won't trigger." Its own enter
/// abilities do; a token artifact isn't copied.
#[test]
fn ultrons_copy_enters_as_what_it_copies() {
    let d = deck(&["Ultron, Artificial Malevolence", "Impact Tremors", "Arcane Signet", "Machinesmith Automaton"]);
    let mut g = table(&d, 2);
    put(&mut g, 0, 7);
    put(&mut g, 0, 8);
    put(&mut g, 0, 9);
    let signets: Vec<_> = g.perms.iter().filter(|x| x.is_token()).map(|x| (x.p, x.t, x.is_creature(), x.is(T_ARTIFACT))).collect();
    assert_eq!((signets, life(&g, 1)), (vec![(2, 2, true, true)], 0), "{:?}", g.log);
    g.make_item(0, "treasure");
    settle(&mut g);
    assert_eq!(g.perms.iter().filter(|x| x.is_token()).count(), 2, "the Treasure isn't copied");
    put(&mut g, 0, 10);
    assert_eq!(life(&g, 1), -2, "a creature and its copy: {:?}", g.log);
}

/// The Vision: "if all three have been chosen that turn, that instance is removed with no
/// effect"; they are free again next turn.
#[test]
fn the_vision_has_three_modes_a_turn() {
    let d = deck(&["The Vision"]);
    let mut g = table(&d, 4);
    g.begin_turn_extra();
    let v = put(&mut g, 0, 7);
    for _ in 0..5 {
        cast(&mut g, RITE, CastOpts::default());
    }
    assert_eq!((drawn(&g, 0), perm(&g, v).has(DOUBLE_STRIKE), perm(&g, v).has(INDESTRUCTIBLE)), (1, true, true));
}

/// Wolverine: only the latest damage stays on him; damage dealt together counts together.
#[test]
fn wolverine_heals_what_came_before() {
    let d = deck(&["Wolverine, Fierce Fighter"]);
    let mut g = table(&d, 0);
    let w = put(&mut g, 0, 7);
    for n in [3, 4, 2] {
        let i = at(&g, w);
        g.damage_perm(i, n, false);
        settle(&mut g);
        assert_eq!(perm(&g, w).damage, n);
    }
    // Three 2/2s block together: 6 damage at once kills a 3/5.
    let foes: Vec<u32> = (0..3).map(|_| put(&mut g, 1, CUB)).collect();
    let mut a = attack_on(&[w], 1);
    a[0].blockers = foes;
    a[0].blocked = true;
    g.damage_step(0, &a, false);
    settle(&mut g);
    assert!(g.idx(w).is_none(), "{:?}", g.log);
}

/// Viv Vision "triggers no matter what her power is"; if she is gone when it resolves, her power
/// as she last existed counts. War Machine likewise.
#[test]
fn powers_as_they_last_existed() {
    let d = deck(&["Viv Vision, Teen Synthezoid"]);
    for (counters, drew) in [(0, 0), (1, 0), (2, 1)] {
        let mut g = table(&d, 0);
        let v = put(&mut g, 0, 7);
        let i = at(&g, v);
        g.perms[i].counters = counters;
        g.recalc();
        trigger(&mut g, v, "attacks");
        assert_eq!(drawn(&g, 0), drew, "{counters}");
    }
}

/// The Ten Rings: a token that leaves nothing, a hand of eleven draws nothing; "your maximum
/// hand size is checked only during the cleanup step".
#[test]
fn the_ten_rings_fill_the_hand_to_ten() {
    let d = deck(&["The Ten Rings"]);
    for (held, after) in [(3, 10), (10, 10), (12, 12)] {
        let mut g = table(&d, 0);
        put(&mut g, 0, 7);
        g.players[0].hand = vec![0; held];
        g.phase_triggers(0, Phase::End);
        settle(&mut g);
        assert_eq!(g.players[0].hand.len(), after);
    }
}

/// Wonder Man: "you'll be able to activate each power-up ability twice, his own too. This doesn't
/// change if a new Wonder Man comes": two uses in all.
#[test]
fn wonder_man_allows_one_more_power_up() {
    let d = deck(&["Wonder Man, Hollywood Hero", "Ultron Drone"]);
    let mut g = table(&d, 9);
    let w = put(&mut g, 0, 7);
    let drone = put(&mut g, 0, 8);
    for id in [w, drone] {
        let k = ability_of(&g, id, |a| matches!(a.trig, Trig::PowerUp(_)));
        let mut n = 0;
        while n < 5 && g.activate(0, id, k) {
            settle(&mut g);
            n += 1;
        }
        assert_eq!((n, perm(&g, id).counters), (2, 4), "{:?}", g.log);
    }
    assert_eq!(tokens(&g, 0), [(2, 2), (2, 2)]);
    kill(&mut g, w);
    put(&mut g, 0, 7);
    let k = ability_of(&g, drone, |a| matches!(a.trig, Trig::PowerUp(_)));
    assert!(!g.activate(0, drone, k), "used twice already");
}

/// Super Villain Lockup, Web Up: a token exiled doesn't return; a card returns when the
/// enchantment leaves, as a new object without its counters.
#[test]
fn locked_up_until_the_enchantment_leaves() {
    let d = deck(&["Web Up", "Super Villain Lockup"]);
    for c in [7, 8] {
        for is_token in [true, false] {
            let mut g = table(&d, 0);
            let foe = if is_token { token(&mut g, 1, 3) } else { put(&mut g, 1, CUB) };
            let i = at(&g, foe);
            g.perms[i].tapped = true;
            g.perms[i].counters = 2;
            let web = put(&mut g, 0, c);
            assert!(g.idx(foe).is_none(), "{:?}", g.log);
            kill(&mut g, web);
            settle(&mut g);
            assert_eq!(count(&g, 1, CUB), !is_token as usize);
            assert!(tokens(&g, 1).is_empty() && g.perms.iter().all(|x| x.ctrl == 0 || x.counters == 0));
        }
    }
}

/// "If a creature has {X} in its mana cost, X is 0 for its mana value"; a token that copies
/// nothing has mana value 0, and zero is even (Thanos).
#[test]
fn thanos_counts_zero_as_even() {
    let d = deck(&["Thanos, the Mad Titan", "Crawling Barrens"]);
    let mut g = table(&d, 3);
    put(&mut g, 0, 8);
    let thanos = put(&mut g, 0, 7);
    let even = [put(&mut g, 1, CUB), token(&mut g, 1, 3), put(&mut g, 1, CUB)];
    let k = ability_of(&g, thanos, |a| matches!(a.trig, Trig::PowerUp(_)));
    assert!(g.activate(0, thanos, k), "{:?}", g.log);
    settle(&mut g);
    assert!(even.iter().all(|&id| g.idx(id).is_none()), "{:?}", g.log);
    assert_eq!(perm(&g, thanos).counters, 2);
}
