use super::*;
use egui::pos2;

fn hit(from: u32, to: Target, amount: i32) -> Event {
    Event::Damage { from: Some(from), to, amount, combat: true }
}

fn anchors() -> Anchors {
    let spot = |x: f32| Spot { rect: Rect::from_min_size(pos2(x, 300.0), vec2(60.0, 84.0)), face: Face::default() };
    Anchors {
        table: Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0)),
        me: 0,
        seats: vec![Seat::default(); 2],
        perms: [(1, spot(100.0)), (2, spot(200.0))].into(),
    }
}

/// Runs frames of a sixtieth of a second from `from`, and returns the time after them.
fn frames(fx: &mut Fx, ctx: &egui::Context, a: &Anchors, from: f64, n: u32) -> f64 {
    let mut t = from;
    for _ in 0..n {
        t += 1.0 / 60.0;
        let input = egui::RawInput { time: Some(t), ..Default::default() };
        ctx.run_ui(input, |ui| fx.paint(ui.ctx(), a)).textures_delta.clear();
    }
    t
}

fn every_event() -> Vec<Event> {
    let enter = |id, kind, from, token, commander| Event::Enter { id, seat: 0, from, kind, power: 6, token, commander };
    let mut v = vec![
        Event::Turn { seat: 0, mine: true, text: "Your turn".into() },
        Event::Turn { seat: 1, mine: false, text: String::new() },
        Event::Draw { seat: 0 },
        Event::Cast { seat: 1, name: "Bolt".into(), tint: Color32::RED },
        Event::Countered { seat: 1, name: "Bolt".into() },
        enter(1, Kind::Creature, Zone::Command, false, true),
        enter(2, Kind::Land, Zone::Hand, false, false),
        enter(2, Kind::Other, Zone::Stack, true, false),
        enter(99, Kind::Creature, Zone::Hand, false, false),
        Event::Attack { id: 1, defender: 1 },
        Event::Block { id: 2, attacker: 1 },
        hit(1, Target::Perm(2), 3),
        hit(99, Target::Player(0), 40),
        Event::Damage { from: None, to: Target::Player(7), amount: 0, combat: false },
        Event::Damage { from: Some(1), to: Target::Perm(2), amount: 3, combat: false },
        Event::Life { seat: 0, by: 3 },
        Event::Life { seat: 1, by: -3 },
        Event::Counters { id: 1, by: 2 },
        Event::Counters { id: 2, by: -1 },
        Event::Out { seat: 1 },
        Event::Over { won: Some(true) },
        Event::Over { won: Some(false) },
        Event::Over { won: None },
    ];
    for to in [Zone::Graveyard, Zone::Exile, Zone::Hand, Zone::Library, Zone::Command] {
        v.push(Event::Leave { id: 2, seat: 0, to });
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
    fx.feed(&[hit(1, Target::Player(1), 6), Event::Life { seat: 1, by: -8 }]);
    assert_eq!(fx.life_shown(1, 32), 40);
    assert_eq!(fx.life_shown(0, 40), 40);
    frames(&mut fx, &ctx, &a, t, 60 * 2);
    assert_eq!(fx.life_shown(1, 32), 32);
}

#[test]
fn a_creature_dies_after_its_own_strike() {
    let cues = schedule::plan(
        &[hit(1, Target::Perm(2), 3), hit(2, Target::Perm(1), 3), Event::Leave { id: 2, seat: 1, to: Zone::Graveyard }],
        0.0,
        Level::Full,
        0,
    );
    assert!(cues[2].at >= cues[1].hit + schedule::GO_HOME - 1e-9);
    assert!(cues[0].strikes && cues[1].strikes);
}

#[test]
fn hurrying_moves_the_times_but_not_the_ids() {
    let (ctx, a) = (egui::Context::default(), anchors());
    let mut fx = Fx::default();
    let t = frames(&mut fx, &ctx, &a, 0.0, 2);
    fx.feed(&[Event::Enter { id: 1, seat: 0, from: Zone::Command, kind: Kind::Creature, power: 6, token: false, commander: true }]);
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
    let many: Vec<Event> = (0..40).map(|k| hit(k, Target::Player(1), 2)).collect();
    let cues = schedule::plan(&many, 10.0, Level::Full, 0);
    assert!(cues.iter().all(|c| c.at >= 10.0 && c.hit <= 11.7 && c.end - c.hit > 0.3));
}

#[test]
fn without_animation_sounds_come_at_once() {
    for level in [Level::Reduced, Level::Off] {
        assert!(schedule::plan(&every_event(), 0.0, level, 0).iter().all(|c| c.hit == c.at));
    }
}
