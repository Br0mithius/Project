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
use super::events::{Event, Hit, Step, Zone};
use super::play::anchors::Anchors;
use egui::{Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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

/// Where a player's cards of a zone are, or near it.
fn zone(a: &Anchors, seat: usize, z: Zone) -> Rect {
    let s = a.seats.get(seat);
    let known = s.and_then(|s| match z {
        Zone::Library => s.library,
        Zone::Hand => s.hand,
        Zone::Graveyard => s.graveyard,
        Zone::Exile => s.exile,
        Zone::Command => s.command,
        Zone::Stack | Zone::Nowhere => None,
    });
    known.unwrap_or_else(|| match z {
        Zone::Stack => a.stack.last().copied().unwrap_or_else(|| {
            Rect::from_center_size(a.table.center(), Vec2::splat(80.0))
        }),
        _ => Rect::from_center_size(mat(a, seat).center_top(), Vec2::splat(24.0)),
    })
}

fn mat(a: &Anchors, seat: usize) -> Rect {
    a.seats.get(seat).and_then(|s| s.mat).unwrap_or(a.table)
}

fn life(a: &Anchors, seat: usize) -> Rect {
    let r = a.seats.get(seat).and_then(|s| s.life);
    r.unwrap_or_else(|| Rect::from_center_size(mat(a, seat).center(), Vec2::splat(30.0)))
}

/// When a cue plays on the screen's clock (`InputState::time`), for sounds. The times move
/// when the player hurries things along; the id stays.
#[derive(Clone, Debug)]
#[allow(dead_code)] // for the sounds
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
/// How long VICTORY or DEFEAT stands before the result's window opens over it.
const RESULT_READ: f64 = 2.0;

pub struct Fx {
    pub level: Level,
    /// The person's seat: hits on them are felt, their turn is announced across the table.
    pub me: usize,
    /// The players' names, for the turn banners.
    pub names: Vec<String>,
    /// How fast it all plays: 1 is normal.
    pub pace: f64,
    /// The bots' moves come all at once: only what matters of them is shown.
    pub at_once: bool,
    cues: Vec<Cue>,
    /// The effects' own time, and the screen time it was last moved.
    clock: f64,
    seen: Option<f64>,
    /// Events came since then.
    fresh: bool,
    hurry_until: f64,
    /// Who blocks whom in this combat (blocker, attacker): the game doesn't say what dealt
    /// combat damage to a creature.
    blocks: HashMap<u32, u32>,
    next: u64,
    /// The person tapped VICTORY or DEFEAT away.
    result_read: bool,
    /// Average frame time while effects play: a slow device gets fewer particles.
    frame: f32,
}

impl Default for Fx {
    fn default() -> Fx {
        Fx {
            level: Level::Full,
            me: 0,
            names: Vec::new(),
            pace: 1.0,
            at_once: false,
            cues: Vec::new(),
            clock: 0.0,
            seen: None,
            fresh: false,
            hurry_until: 0.0,
            blocks: HashMap::new(),
            next: 0,
            result_read: false,
            frame: 1.0 / 60.0,
        }
    }
}

impl Fx {
    /// Plays what happened, from now on.
    pub fn feed(&mut self, events: &[Event]) {
        let start = self.clock.max(self.hurry_until);
        for e in events {
            match e {
                Event::GameStart => self.clear(),
                Event::GameOver { .. } => self.result_read = false,
                Event::Phase { .. } | Event::TurnStart { .. } if !matches!(e, Event::Phase { step: Step::Blockers }) => {
                    self.blocks.clear()
                }
                Event::Block { id, attacker } => {
                    self.blocks.insert(*id, *attacker);
                }
                _ => {}
            }
        }
        let how = schedule::Telling { level: self.level, at_once: self.at_once, me: self.me };
        self.cues.extend(schedule::plan(events, start, how, self.next, &self.blocks));
        self.next += events.len() as u64 * 2;
        // They start at the next frame, however long ago the page was last drawn.
        self.fresh = true;
        self.one_banner();
    }

    /// Turns that follow quickly: a turn's banner slides away as the next one comes in.
    fn one_banner(&mut self) {
        let mut next: Option<f64> = None;
        for c in self.cues.iter_mut().rev().filter(|c| matches!(c.event, Event::TurnStart { .. })) {
            if let Some(at) = next {
                c.end = c.end.min(at + scenes::BANNER_OUT);
            }
            next = Some(c.at);
        }
    }

    /// Seconds until the last thing in flight has landed.
    pub fn lead(&self) -> f64 {
        self.cues.iter().map(|c| self.wait(c.hit)).fold(0.0, f64::max)
    }

    /// Every cue that is playing or waiting, in screen time.
    #[allow(dead_code)] // for the sounds (gui::audio)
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
        (t - self.clock - quick + quick / HURRY) / self.pace
    }

    /// The player moved on: play the rest quickly.
    pub fn hurry(&mut self) {
        let end = self.cues.iter().map(|c| c.hit).fold(0.0, f64::max);
        self.hurry_until = self.hurry_until.max(end);
    }

    /// A new game: nothing is left over from the last one.
    pub fn clear(&mut self) {
        self.cues.clear();
        self.blocks.clear();
        self.hurry_until = 0.0;
    }

    #[cfg(test)]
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
                c.strikes && matches!(c.event, Event::Damage { source: Some(f), .. } if f == id)
                    && c.at <= self.clock && self.clock < c.hit + schedule::GO_HOME
            })
    }

    /// VICTORY or DEFEAT is still to come or being read: the game's result waits for it.
    pub fn result_on(&self) -> bool {
        self.level != Level::Off
            && !self.result_read
            && self.cues.iter().any(|c| matches!(c.event, Event::GameOver { .. }) && self.clock < c.at + RESULT_READ)
    }

    /// The person doesn't want to wait for it.
    pub fn skip_result(&mut self) {
        self.result_read = true;
    }

    /// The life total to show: hits still on their way haven't counted yet.
    pub fn life_shown(&self, seat: usize, life: i32) -> i32 {
        if self.level == Level::Off {
            return life;
        }
        let ahead: i32 = self
            .cues
            .iter()
            .filter(|c| self.clock < c.hit)
            .map(|c| match c.event {
                Event::Life { seat: s, .. } if s == seat => c.life,
                Event::Damage { to: Hit::Seat(s), .. } if s == seat => c.life,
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

    /// Moves the clock and draws what is playing with the table's own painter: over the table,
    /// under every window. Call it once a frame, after the table is drawn.
    pub fn paint(&mut self, painter: &egui::Painter, a: &Anchors) {
        let ctx = painter.ctx();
        let now = ctx.input(|i| i.time);
        if !self.cues.is_empty() {
            self.advance(now);
            for c in &mut self.cues {
                let x = scenes::place(&c.event, a).x;
                c.pan = ((x - a.table.left()) / a.table.width().max(1.0)).clamp(0.0, 1.0);
            }
            if self.level != Level::Off {
                let painter = painter.with_clip_rect(ctx.content_rect());
                let mut scene = scenes::Scene {
                    ink: ink::Ink::new(&painter),
                    a,
                    me: self.me,
                    names: &self.names,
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
            if self.level == Level::Off {
                // Only the sounds use the cues, and they know the times ahead.
                let end = self.cues.iter().map(|c| self.wait(c.end)).fold(0.0, f64::max);
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(end));
            } else {
                ctx.request_repaint();
            }
        } else {
            // Kept up to date, so the first cue of a quiet table starts now.
            self.seen = Some(now);
        }
    }

    fn advance(&mut self, now: f64) {
        let last = self.seen.filter(|_| !std::mem::take(&mut self.fresh));
        let dt = last.map_or(0.0, |s| (now - s).max(0.0));
        self.seen = Some(now);
        if dt > 0.0 && dt < 0.25 {
            self.frame += (dt as f32 - self.frame) * 0.08;
        }
        // With nothing drawn there is nothing to miss.
        let longest = if self.level == Level::Off { f64::MAX } else { MAX_STEP };
        let mut step = dt.min(longest) * self.pace;
        if self.clock < self.hurry_until {
            step = (step * HURRY).min(self.hurry_until - self.clock + step);
        }
        self.clock += step;
        self.cues.retain(|c| c.end > self.clock);
    }
}

#[cfg(test)]
mod tests;
