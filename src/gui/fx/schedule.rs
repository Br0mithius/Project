//! When each event of a batch plays. The table feeds one step of the game at a time, but a step
//! can hold a whole combat: events of one kind overlap, a death waits for the damage before it,
//! and a long batch is squeezed.

use super::{Event, Hit, Level, Zone};
use std::collections::HashMap;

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
            Event::Enter { commander: true, token: false, .. } => 0.9,
            Event::Damage { amount, to, .. } => {
                let to_player = matches!(to, Hit::Seat(_));
                (*amount as f32 / if to_player { 12.0 } else { 20.0 }).clamp(0.0, 1.0)
            }
            Event::Out { .. } => 1.0,
            _ => 0.0,
        }
    }
}

/// Nothing is drawn for it.
fn silent(e: &Event) -> bool {
    use Event::*;
    matches!(e, GameStart | Phase { .. } | Land { .. } | Resolved { .. } | Tap { .. } | Untap { .. })
}

/// (how long it plays, when it lands, how soon the next of its kind may start).
fn timing(e: &Event, level: Level) -> (f64, f64, f64) {
    let (len, hit, step) = match e {
        Event::TurnStart { .. } => (1.25, 0.25, 0.5),
        Event::Draw { .. } => (0.55, 0.36, 0.09),
        Event::Cast { .. } => (0.75, 0.35, 0.3),
        Event::Trigger { .. } => (0.5, 0.1, 0.15),
        Event::Countered { .. } => (0.7, 0.2, 0.3),
        Event::Enter { commander: true, token: false, .. } => (1.75, 1.1, 1.2),
        Event::Enter { .. } => (0.8, 0.32, 0.12),
        Event::Leave { .. } => (0.75, 0.12, 0.07),
        Event::Attack { .. } => (0.4, 0.15, 0.06),
        Event::Block { .. } => (0.5, 0.15, 0.07),
        Event::Damage { combat: true, .. } => (0.85, 0.24, 0.15),
        Event::Damage { .. } => (0.85, 0.22, 0.1),
        Event::Life { .. } => (0.95, 0.05, 0.08),
        Event::Counters { .. } => (0.7, 0.1, 0.06),
        Event::Out { .. } => (1.4, 0.3, 0.6),
        Event::GameOver { .. } => (3.0, 0.4, 0.0),
        // Not drawn, but on the clock for sounds.
        Event::GameStart | Event::Phase { .. } | Event::Land { .. } | Event::Resolved { .. }
        | Event::Tap { .. } | Event::Untap { .. } => (0.15, 0.0, 0.0),
    };
    match level {
        Level::Full => (len, hit, step),
        _ => (len, 0.0, step),
    }
}

/// The batch with its combat damage traced to who struck: a creature that blocks, or is blocked,
/// was hit by the other. One that died in the same fight took a blow too, though the game only
/// tells that it left (as damage of 0: no number is shown).
fn with_blows(events: &[Event], blocks: &HashMap<u32, u32>) -> Vec<Event> {
    let foe = |id: u32| {
        let blocker = || blocks.iter().filter(|b| *b.1 == id).map(|b| *b.0).min();
        blocks.get(&id).copied().or_else(blocker)
    };
    let fight = events.iter().any(|e| matches!(e, Event::Damage { combat: true, .. }));
    let mut out = Vec::with_capacity(events.len());
    for e in events {
        match e {
            Event::Damage { to: Hit::Perm(id), amount, combat: true, source: None } => {
                out.push(Event::Damage { to: Hit::Perm(*id), amount: *amount, combat: true, source: foe(*id) });
                continue;
            }
            Event::Leave { id, to: Zone::Graveyard | Zone::Nowhere, .. } if fight && foe(*id).is_some() => {
                let blow = Event::Damage { to: Hit::Perm(*id), amount: 0, combat: true, source: foe(*id) };
                // Before the first departure, with the other blows.
                let at = out.iter().position(|e| matches!(e, Event::Leave { .. })).unwrap_or(out.len());
                out.insert(at, blow);
            }
            _ => {}
        }
        out.push(e.clone());
    }
    out
}

/// Many turns at once (the bots' moves are shown "at once", or skipped): where it all ended up.
/// The person's own turn, the last few hits, each life total's change, and who is out.
fn calm(events: &[Event], me: usize) -> Vec<Event> {
    const HITS: usize = 3;
    let hits = events.iter().filter(|e| matches!(e, Event::Damage { amount: 1.., .. })).count();
    let mut skip = hits.saturating_sub(HITS);
    let mut out = Vec::new();
    let mut life: Vec<(usize, i32, i32)> = Vec::new();
    for e in events {
        match e {
            Event::Damage { amount: 1.., .. } if skip > 0 => skip -= 1,
            Event::Damage { amount: 1.., .. } | Event::Out { .. } => out.push(e.clone()),
            Event::Life { seat, by, now } => match life.iter_mut().find(|l| l.0 == *seat) {
                Some(l) => (l.1, l.2) = (l.1 + by, *now),
                None => life.push((*seat, *by, *now)),
            },
            _ => {}
        }
    }
    // After the hits, which are part of the change. (Also a change of 0: the hits shown were
    // made good since.)
    out.extend(life.into_iter().map(|(seat, by, now)| Event::Life { seat, by, now }));
    out.extend(events.iter().filter(|e| matches!(e, Event::GameOver { .. })).cloned());
    out.extend(events.iter().rev().find(|e| matches!(e, Event::TurnStart { seat, .. } if *seat == me)).cloned());
    out
}

/// How a batch is told.
#[derive(Clone, Copy)]
pub(super) struct Telling {
    pub level: Level,
    /// The table shows the bots' moves without a pause between them.
    pub at_once: bool,
    pub me: usize,
}

/// The events to show of a batch.
fn told(events: &[Event], how: Telling, blocks: &HashMap<u32, u32>) -> Vec<Event> {
    let mut all = with_blows(events, blocks);
    let turns = events.iter().filter(|e| matches!(e, Event::TurnStart { .. })).count();
    if turns > 1 || how.at_once && events.len() > 12 {
        return calm(&all, how.me);
    }
    if how.at_once {
        for e in &mut all {
            // It just comes in, like any card.
            if let Event::Enter { commander, .. } = e {
                *commander = false;
            }
        }
        all.retain(|e| !matches!(e, Event::TurnStart { seat, .. } if *seat != how.me));
    }
    all
}

/// Lays a batch out from `start` on: events of one kind one close after another, and the next
/// kind once the last of them has landed.
pub(super) fn plan(events: &[Event], start: f64, how: Telling, first: u64, blocks: &HashMap<u32, u32>) -> Vec<Cue> {
    let mut out: Vec<Cue> = Vec::with_capacity(events.len());
    // Damage to each player not yet matched by a life change that reports the same loss.
    let mut dealt: Vec<(usize, i32)> = Vec::new();
    let mut struck: Vec<u32> = Vec::new();
    let (mut at, mut landed) = (0.0f64, 0.0f64);
    let mut kind = None;
    let events = &told(events, how, blocks);
    for (k, e) in events.iter().enumerate() {
        let mut life = 0;
        let mut strikes = false;
        match e {
            Event::Damage { source, to, amount, combat } => {
                if let Hit::Seat(p) = to {
                    life = -amount;
                    dealt.push((*p, *amount));
                }
                if let (Some(f), true) = (source, combat) {
                    strikes = !struck.contains(f);
                    struck.push(*f);
                }
            }
            Event::Life { seat, by, .. } => {
                life = *by;
                // The number was already shown where the damage struck.
                let hits: i32 = dealt.iter().filter(|d| d.0 == *seat).map(|d| d.1).sum();
                dealt.retain(|d| d.0 != *seat);
                life += hits;
                if life == 0 {
                    continue;
                }
            }
            Event::TurnStart { .. } => struck.clear(),
            _ => {}
        }
        // What isn't drawn takes no time.
        if !silent(e) {
            if kind != Some(std::mem::discriminant(e)) {
                at = at.max(landed);
            }
            kind = Some(std::mem::discriminant(e));
        }
        if let Event::Leave { id, .. } = e {
            // It dies back in its place, not on its way home from its own strike.
            let home = |c: &&Cue| c.strikes && matches!(c.event, Event::Damage { source: Some(f), .. } if f == *id);
            at = at.max(out.iter().filter(home).map(|c| c.hit + GO_HOME).fold(0.0, f64::max));
        }
        let (len, hit, step) = timing(e, how.level);
        landed = landed.max(at + hit);
        let event = match e {
            Event::Life { seat, now, .. } => Event::Life { seat: *seat, by: life, now: *now },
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
