//! What just happened in the game, one thing at a time, for everything that shows it:
//! animations, sounds, the table itself. The engine shows the game after each thing that
//! happens (`FromEngine::Step`); `diff` reads the difference between two such views.
//!
//! Seats are player indices (`GameView::seat` is the person), permanents go by their id.
//! Nothing here is hidden from the person: a bot's draw is a number, never a card.

use crate::playtest::human::{GameView, PermView, StackView};

/// Where a card comes from or goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    Library,
    Hand,
    Stack,
    Battlefield,
    Graveyard,
    Exile,
    Command,
    /// A token made or gone, or a place the view doesn't show.
    Nowhere,
}

/// The parts of a turn the table shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Step {
    Upkeep,
    Draw,
    Main1,
    Combat,
    Attackers,
    Blockers,
    Main2,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hit {
    Seat(usize),
    Perm(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The first view of a new game.
    GameStart,
    TurnStart { seat: usize, round: u32 },
    Phase { step: Step },
    Draw { seat: usize, n: usize },
    /// Played as a land (its `Enter` comes with it).
    Land { seat: usize, id: u32, name: String },
    /// A spell went on the stack. `colors`: WUBRG = bits 0-4; none for a colourless one.
    Cast { seat: usize, name: String, colors: u8, commander: bool },
    /// A triggered or activated ability went on the stack.
    Trigger { seat: usize, name: String },
    Resolved { seat: usize, name: String },
    Countered { seat: usize, name: String },
    Enter { id: u32, seat: usize, name: String, from: Zone, token: bool, commander: bool },
    Leave { id: u32, seat: usize, name: String, to: Zone },
    /// `at`: the player attacked (or whose planeswalker).
    Attack { id: u32, at: usize },
    Block { id: u32, attacker: u32 },
    /// `source`: the permanent it came from, when that is certain.
    Damage { to: Hit, amount: i32, combat: bool, source: Option<u32> },
    /// Every change of a life total, damage included (after its `Damage`).
    Life { seat: usize, by: i32, now: i32 },
    /// +1/+1 counters, loyalty or other counters changed by this many.
    Counters { id: u32, by: i32 },
    Tap { id: u32 },
    Untap { id: u32 },
    Out { seat: usize },
    /// `winner`: none for a draw.
    GameOver { winner: Option<usize>, you_won: bool },
}

impl Event {
    /// How long the table holds this before showing the next thing, in seconds at normal
    /// speed. Things that happen together (untapping, combat damage) share one view, so the
    /// longest of a view's events counts.
    pub fn hold(&self) -> f32 {
        match self {
            Event::TurnStart { .. } => 0.55,
            Event::Cast { .. } => 0.75,
            Event::Trigger { .. } => 0.35,
            Event::Resolved { .. } => 0.15,
            Event::Countered { .. } => 0.6,
            Event::Attack { .. } => 0.65,
            Event::Block { .. } => 0.55,
            Event::Damage { .. } => 0.45,
            Event::Life { .. } => 0.3,
            Event::Enter { .. } => 0.3,
            Event::Leave { .. } => 0.4,
            Event::Land { .. } => 0.35,
            Event::Out { .. } => 1.0,
            Event::Draw { .. } => 0.15,
            Event::Counters { .. } => 0.2,
            Event::GameStart | Event::Phase { .. } | Event::Tap { .. } | Event::Untap { .. } | Event::GameOver { .. } => 0.0,
        }
    }
}

/// The step an engine phase text means ("Declare attackers step (P2's turn)").
pub fn step_of(phase: &str) -> Option<Step> {
    let p = phase.to_lowercase();
    // Most specific first: "after blockers" is the blockers step, not "combat".
    [
        ("main phase 2", Step::Main2),
        ("postcombat main", Step::Main2),
        ("main phase 1", Step::Main1),
        ("precombat main", Step::Main1),
        ("block", Step::Blockers),
        ("attack", Step::Attackers),
        ("damage", Step::Blockers),
        ("upkeep", Step::Upkeep),
        ("start of game", Step::Upkeep),
        ("draw", Step::Draw),
        ("combat", Step::Combat),
        ("end", Step::End),
    ]
    .iter()
    .find(|(k, _)| p.contains(k))
    .map(|(_, s)| *s)
}

fn count(v: &[String], name: &str) -> usize {
    v.iter().filter(|n| *n == name).count()
}

/// The zone a card named `name` of player `p` turned up in between the views.
fn went_to(old: &GameView, new: &GameView, p: usize, name: &str) -> Option<Zone> {
    let (o, n) = (old.players.get(p)?, new.players.get(p)?);
    let command = |v: &crate::playtest::human::PlayerView| v.command.iter().filter(|c| c.0 == name).count();
    if count(&n.graveyard, name) > count(&o.graveyard, name) {
        Some(Zone::Graveyard)
    } else if count(&n.exile, name) > count(&o.exile, name) {
        Some(Zone::Exile)
    } else if command(n) > command(o) {
        Some(Zone::Command)
    } else if n.hand_count > o.hand_count {
        Some(Zone::Hand)
    } else if n.library > o.library {
        Some(Zone::Library)
    } else {
        None
    }
}

/// The zone it came from: `went_to` the other way round.
fn came_from(old: &GameView, new: &GameView, x: &PermView) -> Zone {
    if x.token {
        return Zone::Nowhere;
    }
    let on_stack = |v: &GameView| v.stack.iter().filter(|s| !s.ability && s.name == x.name).count();
    if on_stack(old) > on_stack(new) {
        return Zone::Stack;
    }
    went_to(new, old, x.owner, &x.name).unwrap_or(Zone::Stack)
}

/// The spell a log line announces, by the name of the face cast, and whose it is.
fn announced(line: &str) -> Option<(usize, String)> {
    let (seat, name) = super::play::cast_of(line)?;
    let name = match name.split_once(" (back face: ") {
        Some((_, back)) => back.trim_end_matches(')').to_string(),
        None => name.split(" (").next().unwrap_or(&name).to_string(),
    };
    Some((seat, name))
}

/// The moment in between when a spell was cast and resolved within one step (nobody could
/// respond): the table as it was, with the spell on the stack.
pub fn cast_between(old: &GameView, new: &GameView, line: &str) -> Option<GameView> {
    let (seat, name) = announced(line)?;
    let there = |v: &GameView| v.stack.iter().any(|s| !s.ability && s.ctrl == seat && s.name == name);
    if there(old) || there(new) {
        return None;
    }
    let mut v = old.clone();
    let p = v.players.get_mut(seat)?;
    let card = super::play::cast_of(line)?.1;
    let card = card.split(" (").next().unwrap_or(&card);
    if line.contains("from the command zone") {
        p.command.retain(|c| c.0 != card);
    } else if new.players.get(seat).is_some_and(|n| n.hand_count < p.hand_count) {
        p.hand_count -= 1;
        if let Some(k) = p.hand.iter().position(|h| h == card) {
            p.hand.remove(k);
        }
    }
    v.stack.push(StackView { ctrl: seat, name, ability: false });
    Some(v)
}

/// The permanent a damage line names as its source: "... [combat: Attercop 2/1 (P0)]".
fn source_of(v: &GameView, line: &str) -> Option<u32> {
    let s = line.rsplit_once('[')?.1.trim_end_matches(']');
    let s = s.strip_prefix("combat: ").unwrap_or(s);
    let (what, who) = s.rsplit_once(" (P")?;
    let ctrl: usize = who.trim_end_matches(')').parse().ok()?;
    let mut fit = v.perms.iter().filter(|x| x.ctrl == ctrl && what.strip_prefix(x.name.as_str()).is_some_and(|r| r.is_empty() || r.starts_with(' ')));
    // (One of two alike: whichever attacks.)
    let first = fit.next()?;
    Some(if first.attacking { first.id } else { fit.find(|x| x.attacking).unwrap_or(first).id })
}

/// What changed from `old` to `new`, in the order to show it. `line` and `next` are the log
/// lines before and at `new` (`FromEngine::Step`); `colors` gives a card's colours (WUBRG
/// bits).
pub fn diff(old: &GameView, new: &GameView, line: &str, next: &str, colors: &dyn Fn(&str) -> u8) -> Vec<Event> {
    let mut out = Vec::new();
    let countered = [line, next].into_iter().find_map(|l| Some(l.split_once(" is countered (")?.0.to_string()));
    if old.phase != new.phase {
        if let Some(step) = step_of(&new.phase).filter(|s| step_of(&old.phase) != Some(*s)) {
            out.push(Event::Phase { step });
        }
    }
    // The stack: what both views share at the bottom stayed; the rest left, then arrived.
    let same = old
        .stack
        .iter()
        .zip(&new.stack)
        .take_while(|(a, b)| (a.ctrl, &a.name, a.ability) == (b.ctrl, &b.name, b.ability))
        .count();
    for s in old.stack[same..].iter().rev() {
        let (seat, name) = (s.ctrl, s.name.clone());
        out.push(if countered.as_ref().is_some_and(|c| c.ends_with(&s.name)) {
            Event::Countered { seat, name }
        } else {
            Event::Resolved { seat, name }
        });
    }
    for s in &new.stack[same..] {
        let (seat, name) = (s.ctrl, s.name.clone());
        out.push(if s.ability {
            Event::Trigger { seat, name }
        } else {
            let commander = old.players.get(seat).is_some_and(|o| {
                let left = |p: &crate::playtest::human::PlayerView| p.command.iter().filter(|c| c.0 == name).count();
                left(o) > new.players.get(seat).map_or(0, left)
            });
            Event::Cast { seat, colors: colors(&name), name, commander }
        });
    }
    // An ability that resolved without a stop on the stack: "P1 resolves Doctor Doom: when ~
    // enters ..." (a spell's own effect reads the same, but it isn't in play).
    if new.stack.len() <= same {
        let told = line.split_once(" resolves ").or_else(|| line.split_once(" activates "));
        if let Some(x) = told.and_then(|(_, r)| new.perms.iter().find(|x| r.starts_with(x.name.as_str()))) {
            if !out.iter().any(|e| matches!(e, Event::Resolved { name, .. } if *name == x.name)) {
                out.push(Event::Trigger { seat: x.ctrl, name: x.name.clone() });
            }
        }
    }
    // Permanents that came.
    let was: std::collections::HashMap<u32, &PermView> = old.perms.iter().map(|x| (x.id, x)).collect();
    let is: std::collections::HashMap<u32, &PermView> = new.perms.iter().map(|x| (x.id, x)).collect();
    for x in new.perms.iter().filter(|x| !was.contains_key(&x.id)) {
        let from = came_from(old, new, x);
        if x.land && !x.token && from == Zone::Hand {
            out.push(Event::Land { seat: x.ctrl, id: x.id, name: x.name.clone() });
        }
        out.push(Event::Enter {
            id: x.id,
            seat: x.ctrl,
            name: x.name.clone(),
            from,
            token: x.token,
            commander: x.commander,
        });
    }
    // What happened to those that stayed.
    let (mut taps, mut untaps) = (Vec::new(), Vec::new());
    let mut hits: Vec<Event> = Vec::new();
    let told = |k: &str| next.contains(k) || line.contains(k);
    let combat = told("combat damage");
    for x in &new.perms {
        let Some(o) = was.get(&x.id) else {
            if x.attacking {
                if let Some(at) = x.attack_target {
                    out.push(Event::Attack { id: x.id, at });
                }
            }
            continue;
        };
        if x.tapped != o.tapped {
            if x.tapped { taps.push(Event::Tap { id: x.id }) } else { untaps.push(Event::Untap { id: x.id }) }
        }
        if let Some(at) = x.attack_target.filter(|_| o.attack_target.is_none()) {
            out.push(Event::Attack { id: x.id, at });
        }
        if let Some(attacker) = x.blocks.filter(|_| o.blocks != x.blocks) {
            out.push(Event::Block { id: x.id, attacker });
        }
        if x.damage > o.damage {
            hits.push(Event::Damage {
                to: Hit::Perm(x.id),
                amount: (x.damage - o.damage) as i32,
                combat,
                source: None,
            });
        }
        let by = (x.counters - o.counters) + (x.other_counters - o.other_counters) + (x.loyalty - o.loyalty);
        if by != 0 {
            out.push(Event::Counters { id: x.id, by: by as i32 });
        }
    }
    out.extend(taps);
    // Players.
    for (seat, (o, n)) in old.players.iter().zip(&new.players).enumerate() {
        let by = n.life - o.life;
        let hit = format!("P{} takes ", seat);
        if by < 0 && (next.contains(&hit) || line.contains(&hit)) {
            let source = source_of(old, if next.contains(&hit) { next } else { line });
            hits.push(Event::Damage { to: Hit::Seat(seat), amount: -by, combat, source });
        }
        if by != 0 {
            hits.push(Event::Life { seat, by, now: n.life });
        }
        if n.hand_count > o.hand_count && n.library < o.library {
            out.push(Event::Draw { seat, n: (n.hand_count - o.hand_count).min(o.library - n.library) });
        }
    }
    out.extend(hits);
    // Permanents that left.
    for x in old.perms.iter().filter(|x| !is.contains_key(&x.id)) {
        let to = if x.token { Zone::Nowhere } else { went_to(old, new, x.owner, &x.name).unwrap_or(Zone::Nowhere) };
        out.push(Event::Leave { id: x.id, seat: x.ctrl, name: x.name.clone(), to });
    }
    for (seat, (o, n)) in old.players.iter().zip(&new.players).enumerate() {
        if o.alive && !n.alive {
            out.push(Event::Out { seat });
        }
    }
    // The next turn, once what ended the last one is told.
    if (old.round, old.active) != (new.round, new.active) {
        out.push(Event::TurnStart { seat: new.active, round: new.round });
    }
    out.extend(untaps);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playtest::human::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Someone watching a game whose every question the bot answers.
    struct Watcher(Rc<RefCell<Vec<FromEngine>>>);
    impl HumanIo for Watcher {
        fn send(&self, msg: FromEngine) {
            self.0.borrow_mut().push(msg);
        }
        fn recv(&self) -> ToEngine {
            ToEngine::Answer(Answer::Auto)
        }
        fn wants_steps(&self) -> bool {
            true
        }
    }

    fn watched(seed: u64) -> Vec<FromEngine> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let db = crate::db::CardDb::load(&dir.join("data/cards.json")).unwrap();
        let deck = |n: &str| (n.to_string(), std::fs::read_to_string(dir.join(format!("league_data/decks/{n}.txt"))).unwrap());
        let setup = Setup {
            seed,
            seat: 0,
            opts: PlayOptions::default(),
            rules: Default::default(),
            decks: vec![deck("Brom - Thanos 75-card singleton (Dec 24)"), deck("Drake"), deck("John"), deck("Will")],
            looked: Default::default(),
        };
        let msgs = Rc::new(RefCell::new(Vec::new()));
        play_with(&setup, &db, Box::new(Watcher(msgs.clone())));
        msgs.take()
    }

    #[test]
    fn every_name_of_a_main_phase_is_one() {
        assert_eq!(step_of("Precombat main phase"), Some(Step::Main1));
        assert_eq!(step_of("Postcombat main phase"), Some(Step::Main2));
        assert_eq!(step_of("Beginning of combat"), Some(Step::Combat));
        assert_eq!(step_of("After blockers (combat tricks)"), Some(Step::Blockers));
    }

    #[test]
    fn the_steps_of_a_game_add_up() {
        let (mut casts, mut told) = (0, 0);
        for seed in 1..=3 {
            let msgs = watched(seed);
            let dump = std::env::var_os("DUMP_EVENTS").is_some();
            let mut last: Option<GameView> = None;
            let mut life: Vec<i32> = Vec::new();
            let mut gone: std::collections::HashSet<u32> = Default::default();
            for m in &msgs {
                let (line, next, v) = match m {
                    FromEngine::Step { line, next, view } => (line.as_str(), next.as_str(), view),
                    FromEngine::Ask { view, .. } | FromEngine::Over { view, .. } => ("", "", view),
                    _ => continue,
                };
                if let Some(o) = &last {
                    let mut ev = Vec::new();
                    let mid = cast_between(o, v, line);
                    if let Some(mid) = &mid {
                        ev = diff(o, mid, "", "", &|_| 0);
                    }
                    ev.extend(diff(mid.as_ref().unwrap_or(o), v, line, next, &|_| 0));
                    if dump && seed == 1 {
                        println!("{line}\n        {ev:?}");
                    }
                    if crate::gui::play::cast_of(line).is_some() {
                        told += 1;
                    }
                    for e in ev {
                        match e {
                            Event::Life { seat, by, now } => {
                                life[seat] += by;
                                assert_eq!(life[seat], now);
                            }
                            Event::Cast { .. } => casts += 1,
                            Event::Leave { id, .. } => {
                                gone.insert(id);
                            }
                            // (A step in the middle of a change would show the board without
                            // what comes back a moment later.)
                            Event::Enter { id, ref name, .. } => {
                                assert!(!gone.contains(&id), "{name} {id} left and came back: {line}")
                            }
                            _ => {}
                        }
                    }
                } else {
                    life = v.players.iter().map(|p| p.life).collect();
                }
                last = Some((**v).clone());
            }
            println!("seed {seed}: {} messages", msgs.len());
        }
        println!("{casts} casts seen, {told} told");
        assert!(casts * 10 >= told * 9, "{casts} casts seen of {told}");
    }
}
