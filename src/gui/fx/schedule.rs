//! When each event of a batch plays. The table feeds one step of the game at a time, but a step
//! can hold a whole combat: events of one kind overlap, a death waits for the damage before it,
//! and a long batch is squeezed.

use super::{Event, Kind, Level, Target};

/// The longest a batch takes, up to its last hit.
const LONGEST: f64 = 1.6;

/// How long an attacker takes back to its place.
pub(super) const GO_HOME: f64 = 0.3;

/// One event on the effects' clock.
#[derive(Clone, Debug)]
pub struct Cue {
    pub id: u64,
    pub event: Event,
    pub at: f64,
    /// When it lands or strikes.
    pub hit: f64,
    pub end: f64,
    /// Varies its scatter.
    pub seed: u32,
    /// The attacker lunges for this one (a creature strikes once, whatever it hits).
    pub strikes: bool,
    /// What it takes from or adds to the player's life total (`Fx::life_shown`).
    pub life: i32,
    /// Where it lands across the table, 0 to 1 (filled in when it is drawn).
    pub pan: f32,
}

impl Cue {
    /// How hard it lands, 0 to 1.
    pub fn weight(&self) -> f32 {
        match &self.event {
            Event::Enter { commander: true, .. } => 0.9,
            Event::Enter { kind: Kind::Creature, power, .. } if *power >= 5 => {
                (*power as f32 / 14.0).min(0.7)
            }
            Event::Damage { amount, to, .. } => {
                let to_player = matches!(to, Target::Player(_));
                (*amount as f32 / if to_player { 12.0 } else { 20.0 }).clamp(0.0, 1.0)
            }
            Event::Out { .. } => 1.0,
            _ => 0.0,
        }
    }
}

/// (how long it plays, when it lands, how soon the next of its kind may start).
fn timing(e: &Event, level: Level) -> (f64, f64, f64) {
    let (len, hit, step) = match e {
        Event::Turn { mine: true, .. } => (1.25, 0.25, 0.5),
        Event::Turn { .. } => (0.9, 0.2, 0.35),
        Event::Draw { .. } => (0.42, 0.36, 0.09),
        Event::Cast { .. } => (0.75, 0.35, 0.3),
        Event::Countered { .. } => (0.7, 0.2, 0.3),
        Event::Enter { commander: true, token: false, .. } => (1.75, 1.1, 1.2),
        Event::Enter { kind: Kind::Creature, .. } => (0.8, 0.32, 0.12),
        Event::Enter { .. } => (0.6, 0.3, 0.09),
        Event::Leave { .. } => (0.75, 0.12, 0.07),
        Event::Attack { .. } => (0.4, 0.15, 0.06),
        Event::Block { .. } => (0.5, 0.15, 0.07),
        Event::Damage { combat: true, .. } => (0.85, 0.24, 0.15),
        Event::Damage { .. } => (0.85, 0.22, 0.1),
        Event::Life { .. } => (0.95, 0.05, 0.08),
        Event::Counters { .. } => (0.7, 0.1, 0.06),
        Event::Out { .. } => (1.4, 0.3, 0.6),
        Event::Over { .. } => (3.0, 0.4, 0.0),
    };
    match level {
        Level::Full => (len, hit, step),
        _ => (len, 0.0, step),
    }
}

/// Lays a batch out from `start` on: events of one kind one close after another, and the next
/// kind once the last of them has landed.
pub(super) fn plan(events: &[Event], start: f64, level: Level, first: u64) -> Vec<Cue> {
    let mut out: Vec<Cue> = Vec::with_capacity(events.len());
    // Damage to each player not yet matched by a life change that reports the same loss.
    let mut dealt: Vec<(usize, i32)> = Vec::new();
    let mut struck: Vec<u32> = Vec::new();
    let (mut at, mut landed) = (0.0f64, 0.0f64);
    let mut kind = None;
    for (k, e) in events.iter().enumerate() {
        let mut life = 0;
        let mut strikes = false;
        match e {
            Event::Damage { from, to, amount, combat } => {
                if let Target::Player(p) = to {
                    life = -amount;
                    dealt.push((*p, *amount));
                }
                if let (Some(f), true) = (from, combat) {
                    strikes = !struck.contains(f);
                    struck.push(*f);
                }
            }
            Event::Life { seat, by } => {
                life = *by;
                // The number was already shown where the damage struck.
                let hits: i32 = dealt.iter().filter(|d| d.0 == *seat).map(|d| d.1).sum();
                dealt.retain(|d| d.0 != *seat);
                life += hits;
                if life == 0 {
                    continue;
                }
            }
            Event::Turn { .. } => struck.clear(),
            _ => {}
        }
        let same = kind == Some(std::mem::discriminant(e));
        if !same {
            at = at.max(landed);
        }
        kind = Some(std::mem::discriminant(e));
        if let Event::Leave { id, .. } = e {
            // It dies back in its place, not on its way home from its own strike.
            let home = |c: &&Cue| c.strikes && matches!(c.event, Event::Damage { from: Some(f), .. } if f == *id);
            at = at.max(out.iter().filter(home).map(|c| c.hit + GO_HOME).fold(0.0, f64::max));
        }
        let (len, hit, step) = timing(e, level);
        landed = landed.max(at + hit);
        let event = match e {
            Event::Life { seat, .. } => Event::Life { seat: *seat, by: life },
            _ => e.clone(),
        };
        out.push(Cue {
            id: first + k as u64,
            event,
            at,
            hit: at + hit,
            end: at + len,
            seed: (first as u32).wrapping_add(k as u32).wrapping_mul(7919),
            strikes,
            life,
            pan: 0.5,
        });
        at += step;
    }
    let total = out.iter().map(|c| c.hit).fold(0.0, f64::max);
    let k = (LONGEST / total.max(LONGEST)).min(1.0);
    for c in &mut out {
        // Squeezed events overlap more, but each stays long enough to be seen.
        let tail = (c.end - c.hit) * k.max(0.6);
        c.at = start + c.at * k;
        c.hit = start + c.hit * k;
        c.end = c.hit + tail;
    }
    out
}
