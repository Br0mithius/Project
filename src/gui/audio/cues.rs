//! Which sound goes with what happens in a game (`events::Event`), and when: the battle
//! effects (`gui::fx`) say when each thing starts to move and when it lands.

use super::{Audio, Hue, Sfx};
use crate::gui::events::{Event, Hit, Zone};
use crate::gui::fx::{Fx, Level};
use crate::playtest::human::GameView;
use std::collections::{HashMap, HashSet};

/// Damage to a player, or a creature's power, from which it sounds big.
const BIG: i32 = 6;

/// One event's sounds: as it starts, and when it lands (a card touches the table, a blow
/// strikes).
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub struct Cue {
    pub start: Option<Sfx>,
    pub hit: Option<Sfx>,
    /// A second sound as it lands.
    pub also: Option<Sfx>,
}

fn start(s: Sfx) -> Cue {
    Cue { start: Some(s), ..Cue::default() }
}

fn hit(s: Sfx) -> Cue {
    Cue { hit: Some(s), ..Cue::default() }
}

/// The sounds of `e`, one of `all` that are happening, with the table as it is now.
pub fn cue(e: &Event, all: &[&Event], v: &GameView) -> Cue {
    let you = v.seat;
    match e {
        Event::GameStart => start(Sfx::Shuffle),
        Event::TurnStart { seat, .. } => start(if *seat == you { Sfx::YourTurn } else { Sfx::OtherTurn }),
        Event::Draw { seat, .. } if *seat == you => start(Sfx::Draw),
        Event::Cast { colors, .. } => start(Sfx::Cast(Hue::of(*colors))),
        Event::Trigger { .. } => start(Sfx::Trigger),
        // (A permanent spell is heard landing instead.)
        Event::Resolved { name, .. }
            if !all.iter().any(|x| matches!(x, Event::Enter { from: Zone::Stack, name: n, .. } if n == name)) =>
        {
            start(Sfx::Resolve)
        }
        Event::Countered { .. } => start(Sfx::Countered),
        Event::Enter { commander: true, .. } => {
            Cue { start: Some(Sfx::CommanderRise), hit: Some(Sfx::CommanderLand), also: None }
        }
        Event::Enter { token: true, .. } => hit(Sfx::Token),
        Event::Enter { id, .. } => {
            if all.iter().any(|x| matches!(x, Event::Land { id: l, .. } if l == id)) {
                return hit(Sfx::Land);
            }
            let big = v.perms.iter().any(|x| x.id == *id && x.creature && x.p as i32 >= BIG);
            hit(if big { Sfx::EnterBig } else { Sfx::Enter })
        }
        Event::Leave { to, .. } => start(match to {
            Zone::Graveyard | Zone::Nowhere => Sfx::Death,
            Zone::Exile => Sfx::Exile,
            _ => Sfx::ToHand,
        }),
        Event::Attack { .. } => start(Sfx::Attack),
        Event::Block { .. } => hit(Sfx::Block),
        Event::Damage { to, amount, combat, .. } => Cue {
            start: combat.then_some(Sfx::Whoosh),
            hit: Some(if matches!(to, Hit::Seat(_)) && *amount >= BIG { Sfx::HitBig } else { Sfx::Hit }),
            // (A scratch is only heard as the blow.)
            also: (*to == Hit::Seat(you) && *amount >= 3).then_some(Sfx::LifeLoss),
        },
        Event::Life { by, .. } if *by > 0 => start(Sfx::LifeGain),
        Event::Life { seat, by, .. } if *seat == you && *by < 0 => hit(Sfx::LifeLoss),
        Event::Counters { by, .. } if *by > 0 => start(Sfx::Counters),
        // Only your own cards: three opponents paying for spells would never stop ticking.
        Event::Tap { id } if yours(v, *id) => start(Sfx::Tap),
        Event::Untap { id } if yours(v, *id) => start(Sfx::Untap),
        // (The end of the game has the last word.)
        Event::Out { .. } if !all.iter().any(|x| matches!(x, Event::GameOver { .. })) => start(Sfx::PlayerOut),
        Event::GameOver { you_won: true, .. } => start(Sfx::Win),
        Event::GameOver { winner: Some(_), .. } => start(Sfx::Lose),
        Event::GameOver { .. } => start(Sfx::PlayerOut),
        _ => Cue::default(),
    }
}

fn yours(v: &GameView, id: u32) -> bool {
    v.perms.iter().any(|x| x.id == id && x.ctrl == v.seat)
}

/// The least time from a sound's start to its landing (without animations both are at once).
fn lead(e: &Event) -> f64 {
    match e {
        Event::Enter { commander: true, .. } => 0.45,
        Event::Damage { .. } => 0.15,
        _ => 0.0,
    }
}

/// How far ahead sounds are handed over while the page keeps drawing: enough for an exact
/// start, and the player can still speed up the rest.
const AHEAD: f64 = 0.12;
/// The same with effects off, when the page is drawn only now and then. No longer, or a new
/// game would begin with the last one's sounds.
const AHEAD_OFF: f64 = 1.0;
/// A sound this late is left out, while there is an animation it would lag behind.
const LATE: f64 = -0.25;
/// The commander's approach swells for this long before the landing.
const RISE: f64 = 0.6;

/// What is known of the events still being shown, by id.
#[derive(Default)]
pub struct Done {
    /// Their sounds, settled when an event is first seen: what came with it (a land played, a
    /// spell resolved) may be over before it lands.
    sounds: HashMap<u64, Cue>,
    /// Whose start and landing were handed over already.
    start: HashSet<u64>,
    hit: HashSet<u64>,
}

impl Audio {
    /// The sounds of what the battle effects are showing. `now`: the screen's clock. Returns
    /// in how many seconds it must be called again for the next sound.
    pub fn game(&mut self, fx: &Fx, v: &GameView, now: f64) -> Option<f64> {
        let mut cues: Vec<_> = fx.cues().collect();
        let live: HashSet<u64> = cues.iter().map(|c| c.id).collect();
        self.done.sounds.retain(|id, _| live.contains(id));
        self.done.start.retain(|id| live.contains(id));
        self.done.hit.retain(|id| live.contains(id));
        if cues.is_empty() {
            return None;
        }
        let (ahead, late) = if fx.level == Level::Off { (AHEAD_OFF, f64::MIN) } else { (AHEAD, LATE) };
        let mut next: Option<f64> = None;
        // What the ear must not miss goes first: a crowded moment drops the rest.
        cues.sort_by_key(|c| matches!(c.event, Event::Tap { .. } | Event::Untap { .. } | Event::Counters { .. }));
        let all: Vec<&Event> = cues.iter().map(|c| c.event).collect();
        for c in &cues {
            let s = *self.done.sounds.entry(c.id).or_insert_with(|| cue(c.event, &all, v));
            let hit = c.hit.max(c.at + lead(c.event)) - now;
            let start = if s.start == Some(Sfx::CommanderRise) { (c.at - now).max(hit - RISE) } else { c.at - now };
            let pan = c.pan * 2.0 - 1.0;
            if start < ahead && self.done.start.insert(c.id) && start > late {
                if let Some(s) = s.start {
                    self.play_at(s, start as f32, pan);
                }
            }
            if hit < ahead && self.done.hit.insert(c.id) && hit > late {
                for s in [s.hit, s.also].into_iter().flatten() {
                    self.play_at(s, hit as f32, pan);
                }
            }
            for t in [start, hit].into_iter().filter(|t| *t >= ahead) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        // (Half way into the time ahead: early enough, whatever the page is doing.)
        next.map(|t| t - ahead / 2.0)
    }
}

/// How heated the game is, 0 to 1, for the music: how much of your life the strongest board
/// against you could take, more while you are attacked, and never calm once two are left.
pub fn heat(v: &GameView) -> f32 {
    let Some(me) = v.players.get(v.seat) else { return 0.0 };
    if !me.alive {
        return 0.0;
    }
    let power = |k: usize| -> i32 {
        v.perms.iter().filter(|x| x.ctrl == k && x.creature).map(|x| x.p.max(0) as i32).sum()
    };
    let others = || (0..v.players.len()).filter(|&k| k != v.seat && v.players[k].alive);
    let threat = others().map(power).max().unwrap_or(0) as f32 / me.life.max(1) as f32;
    let mut heat = (threat - 0.25) / 0.75;
    if v.perms.iter().any(|x| x.attacking && x.attack_target == Some(v.seat)) {
        heat = heat.max(0.6);
    }
    if others().count() == 1 {
        heat = heat.max(0.5);
    }
    heat.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playtest::human::{PermView, PlayerView};

    fn table() -> GameView {
        let player = PlayerView { life: 40, alive: true, ..Default::default() };
        GameView { seat: 0, players: vec![player; 4], ..Default::default() }
    }

    fn creature(id: u32, ctrl: usize, p: i16) -> PermView {
        PermView { id, ctrl, p, creature: true, ..Default::default() }
    }

    fn refs(all: &[Event]) -> Vec<&Event> {
        all.iter().collect()
    }

    fn enter(id: u32, from: Zone, commander: bool) -> Event {
        Event::Enter { id, seat: 1, name: "X".into(), from, token: false, commander }
    }

    #[test]
    fn each_thing_is_heard_once() {
        let v = table();
        let land = [Event::Land { seat: 0, id: 7, name: "Swamp".into() }, enter(7, Zone::Hand, false)];
        assert_eq!(cue(&land[1], &refs(&land), &v), hit(Sfx::Land));
        assert_eq!(cue(&land[0], &refs(&land), &v), Cue::default());
        let spell = [Event::Resolved { seat: 1, name: "X".into() }, enter(8, Zone::Stack, true)];
        assert_eq!(cue(&spell[0], &refs(&spell), &v), Cue::default());
        assert_eq!(cue(&spell[1], &refs(&spell), &v).hit, Some(Sfx::CommanderLand));
        let end = [Event::Out { seat: 2 }, Event::GameOver { winner: Some(0), you_won: true }];
        assert_eq!(cue(&end[0], &refs(&end), &v), Cue::default());
        assert_eq!(cue(&end[1], &refs(&end), &v), start(Sfx::Win));
    }

    #[test]
    fn size_and_seat_matter() {
        let mut v = table();
        v.perms = vec![creature(1, 1, 2), creature(2, 1, 7)];
        let one = |e: Event| cue(&e, &[&e], &v);
        assert_eq!(one(enter(1, Zone::Stack, false)), hit(Sfx::Enter));
        assert_eq!(one(enter(2, Zone::Stack, false)), hit(Sfx::EnterBig));
        assert_eq!(one(Event::Draw { seat: 1, n: 1 }), Cue::default());
        assert_eq!(one(Event::Life { seat: 1, by: -3, now: 37 }), Cue::default());
        assert_eq!(one(Event::Life { seat: 0, by: -3, now: 37 }), hit(Sfx::LifeLoss));
        assert_eq!(one(Event::Cast { seat: 1, name: "X".into(), colors: 0b1001, commander: false }), start(Sfx::Cast(Hue::Gold)));
    }

    #[test]
    fn small_change_stays_quiet() {
        let mut v = table();
        v.perms = vec![creature(1, 0, 2), creature(2, 1, 2)];
        let one = |e: Event| cue(&e, &[&e], &v);
        assert_eq!(one(Event::Tap { id: 1 }), start(Sfx::Tap));
        assert_eq!(one(Event::Tap { id: 2 }), Cue::default());
        let blow = |seat: usize, n: i32| {
            let c = one(Event::Damage { to: Hit::Seat(seat), amount: n, combat: true, source: None });
            (c.hit, c.also)
        };
        assert_eq!(blow(0, 1), (Some(Sfx::Hit), None));
        assert_eq!(blow(0, 8), (Some(Sfx::HitBig), Some(Sfx::LifeLoss)));
        assert_eq!(blow(1, 8), (Some(Sfx::HitBig), None));
    }

    /// Runs events through the effects, frame by frame, and returns when each sound is due.
    fn heard(events: &[Event], level: Level, hurry_at: Option<usize>) -> Vec<(Sfx, f64)> {
        let frames: Vec<f64> = (0..150).map(|k| k as f64 / 60.0).collect();
        heard_at(&frames, events, level, hurry_at)
    }

    /// The same with the page drawn at `frames`; the events come just before the second.
    fn heard_at(frames: &[f64], events: &[Event], level: Level, hurry_at: Option<usize>) -> Vec<(Sfx, f64)> {
        let mut audio = Audio { set: super::super::SoundSettings::default(), ..Default::default() };
        audio.log = Some(Vec::new());
        let ctx = eframe::egui::Context::default();
        let (v, a) = (table(), Default::default());
        let mut fx = Fx::default();
        fx.level = level;
        let mut out = Vec::new();
        for (k, &now) in frames.iter().enumerate() {
            let input = eframe::egui::RawInput { time: Some(now), ..Default::default() };
            if k == 1 {
                fx.feed(events);
            }
            if hurry_at == Some(k) {
                fx.hurry();
            }
            ctx.run_ui(input, |ui| fx.paint(ui.painter(), &a)).textures_delta.clear();
            audio.game(&fx, &v, now);
            out.extend(audio.log.as_mut().unwrap().drain(..).map(|(s, d)| (s, now + d as f64)));
        }
        out
    }

    #[test]
    fn sounds_follow_the_animations_and_play_once() {
        let blow = Event::Damage { to: Hit::Seat(0), amount: 8, combat: true, source: None };
        let events = [enter(5, Zone::Command, true), blow];
        let names = [Sfx::CommanderRise, Sfx::CommanderLand, Sfx::Whoosh, Sfx::HitBig, Sfx::LifeLoss];
        for level in [Level::Full, Level::Reduced, Level::Off] {
            let h = heard(&events, level, None);
            let mut got: Vec<Sfx> = h.iter().map(|x| x.0).collect();
            got.sort_by_key(|s| names.iter().position(|n| n == s));
            assert_eq!(got, names, "{level:?}");
            let at = |s: Sfx| h.iter().find(|x| x.0 == s).unwrap().1;
            assert!(at(Sfx::CommanderRise) + 0.4 < at(Sfx::CommanderLand), "{level:?} {h:?}");
            assert!(at(Sfx::Whoosh) + 0.1 < at(Sfx::HitBig), "{level:?} {h:?}");
        }
        // Moving on brings the rest forward.
        let end = |h: Vec<(Sfx, f64)>| h.iter().map(|x| x.1).fold(0.0, f64::max);
        assert!(end(heard(&events, Level::Full, Some(6))) + 0.4 < end(heard(&events, Level::Full, None)));
    }

    #[test]
    fn a_land_is_heard_once_however_long_it_flies() {
        let land = [Event::Land { seat: 0, id: 7, name: "X".into() }, enter(7, Zone::Hand, false)];
        for level in [Level::Full, Level::Off] {
            let h = heard(&land, level, None);
            assert!(matches!(h[..], [(Sfx::Land, _)]), "{level:?} {h:?}");
        }
    }

    #[test]
    fn nothing_is_lost_after_a_quiet_moment() {
        let land = [Event::Land { seat: 0, id: 7, name: "X".into() }, enter(7, Zone::Hand, false)];
        for level in [Level::Full, Level::Reduced, Level::Off] {
            for quiet in [0.016, 0.5, 3.0, 60.0] {
                let mut frames = vec![0.0];
                frames.extend((0..90).map(|k| quiet + k as f64 / 60.0));
                let h = heard_at(&frames, &land, level, None);
                assert!(matches!(h[..], [(Sfx::Land, _)]), "{level:?} after {quiet} s: {h:?}");
            }
        }
        // With effects off one drawing is enough.
        assert_eq!(heard_at(&[0.0, 3.0], &land, Level::Off, None).len(), 1);
    }

    #[test]
    fn the_music_heats_up_with_the_danger() {
        let mut v = table();
        assert_eq!(heat(&v), 0.0);
        v.perms = vec![creature(1, 2, 25)];
        let some = heat(&v);
        v.players[0].life = 20;
        assert!(some > 0.2 && some < heat(&v) && heat(&v) == 1.0);
        // Your own army is no danger to you.
        v.perms[0].ctrl = 0;
        assert_eq!(heat(&v), 0.0);
        v.players[2].alive = false;
        v.players[3].alive = false;
        assert_eq!(heat(&v), 0.5);
    }
}
