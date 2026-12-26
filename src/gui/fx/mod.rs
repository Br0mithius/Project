//! Battle effects over the Play table: cards that fly between zones, attacks that strike,
//! deaths, life changes, commander entrances, turn banners, the win and the loss.
//!
//! Presentation only: it reads what happened (`Event`) and where things are drawn
//! (`Anchors`), and never decides or delays anything. The look is cel shading: flat tones
//! with a hard edge between them, and a thick ink outline (`ink`).
//!
//! `feed` turns a batch of events into cues on a clock of its own (`schedule`), `paint` draws
//! the cues that are playing. Every picture is a function of its cue and the time, so nothing
//! has to be stepped, and an idle table asks for no repaints. An answer from the player
//! (`hurry`) plays what is left at several times the speed.

mod ink;
mod scenes;
mod schedule;

use eframe::egui;
use egui::{Color32, FontFamily, Rect, TextureId, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub use schedule::Cue;

/// How much moves (a setting).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Level {
    #[default]
    Full,
    /// Fades, outlines and numbers that stand still: nothing flies, shakes or flashes.
    Reduced,
    Off,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Zone {
    Library,
    Hand,
    Stack,
    Battlefield,
    Graveyard,
    Exile,
    Command,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Target {
    Perm(u32),
    Player(usize),
}

/// What kind of permanent arrives: how heavily it lands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Land,
    Creature,
    Other,
}

/// Something that happened in the game, in order.
#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Turn { seat: usize, mine: bool, text: String },
    Draw { seat: usize },
    /// A spell or ability goes on the stack.
    Cast { seat: usize, name: String, tint: Color32 },
    Countered { seat: usize, name: String },
    Enter { id: u32, seat: usize, from: Zone, kind: Kind, power: i32, token: bool, commander: bool },
    Leave { id: u32, seat: usize, to: Zone },
    Attack { id: u32, defender: usize },
    Block { id: u32, attacker: u32 },
    Damage { from: Option<u32>, to: Target, amount: i32, combat: bool },
    Life { seat: usize, by: i32 },
    Counters { id: u32, by: i32 },
    Out { seat: usize },
    /// The game ended: won, lost, or (None) drawn.
    Over { won: Option<bool> },
}

/// How a card looks: its picture when there is one, else its colour and name.
#[derive(Clone, Debug)]
pub struct Face {
    pub art: Option<TextureId>,
    pub tint: Color32,
    pub name: String,
}

impl Default for Face {
    fn default() -> Face {
        Face { art: None, tint: Color32::from_rgb(178, 188, 196), name: String::new() }
    }
}

/// Where one permanent was drawn.
#[derive(Clone, Debug)]
pub struct Spot {
    pub rect: Rect,
    pub face: Face,
}

/// Where a player's things were drawn. Missing places fall back to the mat.
#[derive(Clone, Debug, Default)]
pub struct Seat {
    pub mat: Option<Rect>,
    pub life: Option<Rect>,
    pub zones: HashMap<Zone, Rect>,
}

/// Where this frame drew everything.
#[derive(Clone, Debug)]
pub struct Anchors {
    pub table: Rect,
    /// The player at this device: hits on them are felt.
    pub me: usize,
    pub seats: Vec<Seat>,
    pub perms: HashMap<u32, Spot>,
}

impl Anchors {
    fn mat(&self, seat: usize) -> Rect {
        self.seats.get(seat).and_then(|s| s.mat).unwrap_or(self.table)
    }

    fn life(&self, seat: usize) -> Rect {
        self.seats.get(seat).and_then(|s| s.life).unwrap_or_else(|| {
            Rect::from_center_size(self.mat(seat).center(), Vec2::splat(30.0))
        })
    }

    fn zone(&self, seat: usize, z: Zone) -> Rect {
        let known = self.seats.get(seat).and_then(|s| s.zones.get(&z)).copied();
        known.unwrap_or_else(|| match z {
            Zone::Stack => Rect::from_center_size(self.table.center(), Vec2::splat(80.0)),
            _ => Rect::from_center_size(self.mat(seat).center_top(), Vec2::splat(24.0)),
        })
    }
}

/// When a cue plays on the screen's clock (`InputState::time`), for sounds. The times move
/// when the player hurries things along; the id stays.
#[derive(Clone, Debug)]
pub struct Timed<'a> {
    pub id: u64,
    pub event: &'a Event,
    /// It starts to move, and it lands or strikes.
    pub at: f64,
    pub hit: f64,
    /// Where on the table it lands: 0 left, 1 right.
    pub pan: f32,
}

/// How much faster the rest plays once the player moved on.
const HURRY: f64 = 5.0;
/// The longest step of the effects' clock per frame: after the page stood still for a moment
/// (the browser replays the game between frames) effects go on where they were.
const MAX_STEP: f64 = 1.0 / 20.0;

pub struct Fx {
    pub level: Level,
    /// The face the big words are written in.
    pub font: FontFamily,
    cues: Vec<Cue>,
    /// The effects' own time, and the screen time it was last moved.
    clock: f64,
    seen: Option<f64>,
    hurry_until: f64,
    /// The last place and look of every permanent, for those that have left.
    last: HashMap<u32, Spot>,
    next: u64,
    /// Average frame time while effects play: a slow device gets fewer particles.
    frame: f32,
}

impl Default for Fx {
    fn default() -> Fx {
        Fx {
            level: Level::Full,
            font: FontFamily::Proportional,
            cues: Vec::new(),
            clock: 0.0,
            seen: None,
            hurry_until: 0.0,
            last: HashMap::new(),
            next: 0,
            frame: 1.0 / 60.0,
        }
    }
}

impl Fx {
    /// Plays what happened, from now on.
    pub fn feed(&mut self, events: &[Event]) {
        let start = self.clock.max(self.hurry_until);
        self.cues.extend(schedule::plan(events, start, self.level, self.next));
        self.next += events.len() as u64;
    }

    /// Seconds until the last thing in flight has landed.
    pub fn lead(&self) -> f64 {
        self.cues.iter().map(|c| self.wait(c.hit)).fold(0.0, f64::max)
    }

    /// Every cue that is playing or waiting, in screen time.
    pub fn cues(&self) -> impl Iterator<Item = Timed<'_>> {
        let now = self.seen.unwrap_or(0.0);
        self.cues.iter().map(move |c| Timed {
            id: c.id,
            event: &c.event,
            at: now + self.wait(c.at),
            hit: now + self.wait(c.hit),
            pan: c.pan,
        })
    }

    /// Screen seconds from now to a time on the effects' clock (negative: gone by).
    fn wait(&self, t: f64) -> f64 {
        let quick = (t.min(self.hurry_until) - self.clock).max(0.0);
        t - self.clock - quick + quick / HURRY
    }

    /// The player moved on: play the rest quickly.
    pub fn hurry(&mut self) {
        let end = self.cues.iter().map(|c| c.hit).fold(0.0, f64::max);
        self.hurry_until = self.hurry_until.max(end);
    }

    /// A new game: nothing is left over from the last one.
    pub fn clear(&mut self) {
        self.cues.clear();
        self.last.clear();
        self.hurry_until = 0.0;
    }

    pub fn playing(&self) -> bool {
        !self.cues.is_empty()
    }

    /// This permanent is still on its way: the table leaves its place empty.
    pub fn hidden(&self, id: u32) -> bool {
        self.level == Level::Full
            && self.cues.iter().any(|c| {
                matches!(c.event, Event::Enter { id: e, .. } if e == id) && self.clock < c.hit
            })
    }

    /// This permanent is striking just now: it is drawn in flight, not in its place.
    pub fn away(&self, id: u32) -> bool {
        self.level == Level::Full
            && self.cues.iter().any(|c| {
                c.strikes && matches!(c.event, Event::Damage { from: Some(f), .. } if f == id)
                    && c.at <= self.clock && self.clock < c.hit + schedule::GO_HOME
            })
    }

    /// The life total to show: hits still on their way haven't counted yet.
    pub fn life_shown(&self, seat: usize, life: i32) -> i32 {
        let ahead: i32 = self
            .cues
            .iter()
            .filter(|c| self.clock < c.hit)
            .map(|c| match c.event {
                Event::Life { seat: s, .. } if s == seat => c.life,
                Event::Damage { to: Target::Player(s), .. } if s == seat => c.life,
                _ => 0,
            })
            .sum();
        life - ahead
    }

    /// How far the table is knocked aside by the hits landing now.
    pub fn shake(&self) -> Vec2 {
        if self.level != Level::Full {
            return Vec2::ZERO;
        }
        let mut force = 0.0f32;
        for c in &self.cues {
            let age = (self.clock - c.hit) as f32;
            if (0.0..0.35).contains(&age) {
                force = force.max(c.weight() * (1.0 - age / 0.35).powi(2));
            }
        }
        let t = self.clock as f32;
        vec2((t * 71.0).sin(), (t * 89.0 + 1.0).sin()) * force * 7.0
    }

    /// Moves the clock and draws what is playing, over the table. Call it once a frame, after
    /// the table is drawn.
    pub fn paint(&mut self, ctx: &egui::Context, a: &Anchors) {
        let now = ctx.input(|i| i.time);
        if !self.cues.is_empty() {
            self.advance(now);
            let keep: HashSet<u32> = self.leaving().collect();
            self.remember(a, &keep);
            for c in &mut self.cues {
                let x = scenes::place(&c.event, a, &self.last).x;
                c.pan = ((x - a.table.left()) / a.table.width().max(1.0)).clamp(0.0, 1.0);
            }
            if self.level != Level::Off {
                let id = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("battle_fx"));
                let painter = ctx.layer_painter(id);
                let mut scene = scenes::Scene {
                    ink: ink::Ink::new(&painter),
                    a,
                    last: &self.last,
                    font: self.font.clone(),
                    clock: self.clock,
                    detail: if self.frame > 1.0 / 35.0 { 0.45 } else { 1.0 },
                    reduced: self.level == Level::Reduced,
                };
                scene.ghosts(&self.cues);
                for c in self.cues.iter().filter(|c| c.at <= self.clock) {
                    scene.cue(c);
                }
                scene.ink.flush();
            }
            ctx.request_repaint();
        } else {
            // Kept up to date, so the first cue of a quiet table starts now.
            self.seen = Some(now);
            self.remember(a, &HashSet::new());
        }
    }

    /// Permanents whose departure hasn't begun: they stay on screen until then.
    fn leaving(&self) -> impl Iterator<Item = u32> + '_ {
        self.cues.iter().filter_map(|c| match c.event {
            Event::Leave { id, .. } => Some(id),
            _ => None,
        })
    }

    fn advance(&mut self, now: f64) {
        let dt = self.seen.map_or(0.0, |s| (now - s).max(0.0));
        self.seen = Some(now);
        if dt > 0.0 && dt < 0.25 {
            self.frame += (dt as f32 - self.frame) * 0.08;
        }
        let mut step = dt.min(MAX_STEP);
        if self.clock < self.hurry_until {
            step = (step * HURRY).min(self.hurry_until - self.clock + step);
        }
        self.clock += step;
        self.cues.retain(|c| c.end > self.clock);
    }

    fn remember(&mut self, a: &Anchors, keep: &HashSet<u32>) {
        self.last.retain(|id, _| a.perms.contains_key(id) || keep.contains(id));
        for (id, s) in &a.perms {
            match self.last.get_mut(id) {
                Some(l) => {
                    l.rect = s.rect;
                    if l.face.art != s.face.art {
                        l.face = s.face.clone();
                    }
                }
                None => {
                    self.last.insert(*id, s.clone());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
