use super::super::play::anchors::{Look, SeatAnchors};
use super::schedule::Telling;
use super::*;
use egui::pos2;

const FULL: Telling = Telling { level: Level::Full, at_once: false, me: 0 };

fn hit(from: u32, to: Hit, amount: i32) -> Event {
    Event::Damage { source: Some(from), to, amount, combat: true }
}

fn anchors() -> Anchors {
    let mut a = Anchors { table: Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)), ..Anchors::default() };
    a.seats = vec![SeatAnchors::default(); 2];
    for id in [1u32, 2] {
        a.perms.insert(id, Rect::from_min_size(pos2(100.0 * id as f32, 300.0), vec2(60.0, 84.0)));
        a.looks.insert(id, Look { name: "Thanos, the Mad Titan".into(), creature: true, power: 6, ..Look::default() });
    }
    a
}

/// Runs frames of a sixtieth of a second from `from`, and returns the time after them.
fn frames(fx: &mut Fx, ctx: &egui::Context, a: &Anchors, from: f64, n: u32) -> f64 {
    let mut t = from;
    super::super::theme::install(ctx);
    for _ in 0..n {
        t += 1.0 / 60.0;
        let input = egui::RawInput { time: Some(t), ..Default::default() };
        ctx.run_ui(input, |ui| fx.paint(ui.painter(), a)).textures_delta.clear();
    }
    t
}

fn every_event() -> Vec<Event> {
    let enter = |id, from, token, commander| Event::Enter { id, seat: 0, name: "X".into(), from, token, commander };
    let mut v = vec![
        Event::TurnStart { seat: 0, round: 3 },
        Event::TurnStart { seat: 1, round: 3 },
        Event::Phase { step: Step::Main1 },
        Event::Draw { seat: 0, n: 2 },
        Event::Land { seat: 0, id: 2, name: "Swamp".into() },
        Event::Cast { seat: 1, name: "Bolt".into(), colors: 8, commander: false },
        Event::Trigger { seat: 0, name: "Thanos, the Mad Titan".into() },
        Event::Resolved { seat: 1, name: "Bolt".into() },
        Event::Countered { seat: 1, name: "Bolt".into() },
        enter(1, Zone::Command, false, true),
        enter(2, Zone::Hand, false, false),
        enter(2, Zone::Nowhere, true, false),
        enter(99, Zone::Hand, false, false),
        Event::Tap { id: 1 },
        Event::Untap { id: 1 },
        Event::Attack { id: 1, at: 1 },
        Event::Block { id: 2, attacker: 1 },
        hit(1, Hit::Perm(2), 3),
        hit(99, Hit::Seat(0), 40),
        Event::Damage { source: None, to: Hit::Seat(7), amount: 0, combat: false },
        Event::Damage { source: Some(1), to: Hit::Perm(2), amount: 3, combat: false },
        Event::Life { seat: 0, by: 3, now: 30 },
        Event::Life { seat: 1, by: -3, now: 30 },
        Event::Counters { id: 1, by: 2 },
        Event::Counters { id: 2, by: -1 },
        Event::Out { seat: 1 },
        Event::GameOver { winner: Some(0), you_won: true },
        Event::GameOver { winner: Some(1), you_won: false },
        Event::GameOver { winner: None, you_won: false },
    ];
    for to in [Zone::Graveyard, Zone::Exile, Zone::Hand, Zone::Library, Zone::Command, Zone::Nowhere] {
        v.push(Event::Leave { id: 2, seat: 0, name: String::new(), to });
    }
    v
}

#[test]
fn every_event_draws_at_every_level_and_then_the_table_is_quiet() {
    for level in [Level::Full, Level::Reduced, Level::Off] {
        let (ctx, a) = (egui::Context::default(), anchors());
        let mut fx = Fx { level, ..Fx::default() };
        let t = frames(&mut fx, &ctx, &a, 0.0, 2);
        fx.feed(&every_event());
        assert!(fx.playing());
        frames(&mut fx, &ctx, &a, t, 60 * 8);
        assert!(!fx.playing(), "{:?}", level);
        assert!(!fx.hidden(1) && !fx.away(1));
        assert_eq!(fx.shake(), Vec2::ZERO);
    }
}

#[test]
fn a_life_total_waits_for_the_hit_and_counts_it_once() {
    let (ctx, a) = (egui::Context::default(), anchors());
    let mut fx = Fx::default();
    let t = frames(&mut fx, &ctx, &a, 0.0, 2);
    // 40 before; 6 combat damage, reported again as a life change, and 2 lost besides.
    fx.feed(&[hit(1, Hit::Seat(1), 6), Event::Life { seat: 1, by: -8, now: 30 }]);
    assert_eq!(fx.life_shown(1, 32), 40);
    assert_eq!(fx.life_shown(0, 40), 40);
    frames(&mut fx, &ctx, &a, t, 60 * 2);
    assert_eq!(fx.life_shown(1, 32), 32);
}

#[test]
fn a_creature_dies_after_its_own_strike() {
    let cues = schedule::plan(
        &[hit(1, Hit::Perm(2), 3), hit(2, Hit::Perm(1), 3), Event::Leave { id: 2, seat: 1, name: String::new(), to: Zone::Graveyard }],
        0.0,
        FULL,
        0,
        &HashMap::new(),
    );
    assert!(cues[2].at >= cues[1].hit + schedule::GO_HOME - 1e-9);
    assert!(cues[0].strikes && cues[1].strikes);
}

#[test]
fn hurrying_moves_the_times_but_not_the_ids() {
    let (ctx, a) = (egui::Context::default(), anchors());
    let mut fx = Fx::default();
    let t = frames(&mut fx, &ctx, &a, 0.0, 2);
    fx.feed(&[Event::Enter { id: 1, seat: 0, name: String::new(), from: Zone::Command, token: false, commander: true }]);
    let (id, was, lead) = {
        let c = fx.cues().next().unwrap();
        (c.id, c.hit, fx.lead())
    };
    assert!(fx.hidden(1) && (was - t - lead).abs() < 1e-6);
    fx.hurry();
    let c = fx.cues().next().unwrap();
    assert_eq!(c.id, id);
    assert!((c.hit - t - lead / HURRY).abs() < 1e-6);
    frames(&mut fx, &ctx, &a, t, 18);
    assert!(!fx.hidden(1));
}

#[test]
fn a_long_batch_is_squeezed() {
    let many: Vec<Event> = (0..40).map(|k| hit(k, Hit::Seat(1), 2)).collect();
    let cues = schedule::plan(&many, 10.0, FULL, 0, &HashMap::new());
    assert!(cues.iter().all(|c| c.at >= 10.0 && c.hit <= 11.7 && c.end - c.hit > 0.3));
}

#[test]
fn without_animation_sounds_come_at_once() {
    for level in [Level::Reduced, Level::Off] {
        assert!(schedule::plan(&every_event(), 0.0, Telling { level, ..FULL }, 0, &HashMap::new()).iter().all(|c| c.hit == c.at));
    }
}

#[test]
fn a_fight_shows_both_blows_even_when_one_creature_died() {
    let blocks = HashMap::from([(2, 1)]);
    let dead = Event::Leave { id: 2, seat: 1, name: String::new(), to: Zone::Graveyard };
    let hurt = Event::Damage { source: None, to: Hit::Perm(1), amount: 3, combat: true };
    let cues = schedule::plan(&[hurt, dead.clone()], 0.0, FULL, 0, &blocks);
    let blow = |from, to, amount| Event::Damage { source: Some(from), to: Hit::Perm(to), amount, combat: true };
    let shown: Vec<Event> = cues.iter().map(|c| c.event.clone()).collect();
    assert_eq!(shown, [blow(2, 1, 3), blow(1, 2, 0), dead.clone()]);
    // Destroyed by a spell: nobody struck it.
    assert_eq!(schedule::plan(&[dead], 0.0, FULL, 0, &blocks).len(), 1);
}

#[test]
fn a_whole_round_at_once_is_told_briefly() {
    let turn = |seat| Event::TurnStart { seat, round: 4 };
    let life = |seat, by, now| Event::Life { seat, by, now };
    let come = Event::Enter { id: 1, seat: 1, name: String::new(), from: Zone::Command, token: false, commander: true };
    let mut round = vec![turn(1), come.clone(), hit(1, Hit::Seat(0), 9), life(0, -9, 31), turn(0)];
    for k in 0..4 {
        round.insert(4, life(1, -(k + 1), 30 + k));
        round.insert(4, hit(2, Hit::Seat(1), k + 1));
    }
    let shown: Vec<Event> = schedule::plan(&round, 0.0, FULL, 0, &HashMap::new()).into_iter().map(|c| c.event).collect();
    assert_eq!(shown.iter().filter(|e| matches!(e, Event::Damage { .. })).count(), 3);
    assert_eq!(shown.iter().filter(|e| matches!(e, Event::TurnStart { .. })).count(), 1);
    assert!(!shown.contains(&come) && shown.contains(&turn(0)));
    // The totals still add up: what isn't shown as a hit is shown as a change.
    let cues = schedule::plan(&round, 0.0, FULL, 0, &HashMap::new());
    let of = |seat| -> i32 {
        let mine = |c: &&Cue| {
            matches!(c.event, Event::Life { seat: s, .. } | Event::Damage { to: Hit::Seat(s), .. } if s == seat)
        };
        cues.iter().filter(mine).map(|c| c.life).sum()
    };
    assert_eq!((of(0), of(1)), (-9, -10));
    // One move of your own at that setting: shown, without the grand entrance.
    let one = schedule::plan(&[come], 0.0, Telling { at_once: true, ..FULL }, 0, &HashMap::new());
    assert!(matches!(one[0].event, Event::Enter { commander: false, .. }));
}

#[test]
fn a_turn_banner_makes_way_for_the_next() {
    let (ctx, a) = (egui::Context::default(), anchors());
    let mut fx = Fx::default();
    let t = frames(&mut fx, &ctx, &a, 0.0, 2);
    fx.feed(&[Event::TurnStart { seat: 1, round: 3 }]);
    frames(&mut fx, &ctx, &a, t, 30);
    fx.feed(&[Event::TurnStart { seat: 2, round: 3 }]);
    let (old, new) = (&fx.cues[0], &fx.cues[1]);
    assert!((old.end - (new.at + scenes::BANNER_OUT)).abs() < 1e-9, "{} {}", old.end, new.at);
    assert!(new.end > new.at + 1.0);
}

#[test]
fn with_effects_off_nothing_waits() {
    let (ctx, a) = (egui::Context::default(), anchors());
    let mut fx = Fx { level: Level::Off, ..Fx::default() };
    let t = frames(&mut fx, &ctx, &a, 0.0, 2);
    fx.feed(&[hit(1, Hit::Seat(1), 6), Event::GameOver { winner: Some(0), you_won: true }]);
    assert_eq!(fx.life_shown(1, 34), 34);
    assert!(!fx.result_on());
    // One late frame is enough to be done with it.
    frames(&mut fx, &ctx, &a, t, 1);
    frames(&mut fx, &ctx, &a, t + 10.0, 1);
    assert!(!fx.playing());
}

#[test]
fn the_result_waits_for_victory_or_a_tap() {
    let (ctx, a) = (egui::Context::default(), anchors());
    let mut fx = Fx::default();
    let mut t = frames(&mut fx, &ctx, &a, 0.0, 2);
    let won = Event::GameOver { winner: Some(0), you_won: true };
    fx.feed(&[won.clone()]);
    t = frames(&mut fx, &ctx, &a, t, 60);
    assert!(fx.result_on());
    t = frames(&mut fx, &ctx, &a, t, 75);
    assert!(!fx.result_on() && fx.playing());
    frames(&mut fx, &ctx, &a, t, 60);
    assert!(!fx.playing());
    fx.feed(&[won]);
    assert!(fx.result_on());
    fx.skip_result();
    assert!(!fx.result_on());
}
