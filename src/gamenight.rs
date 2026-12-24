//! A real league game being played at the table: life, commander damage, poison, whose turn
//! it is, notes, and an undo. Every change is written to `game_night.json` in the data folder
//! (the browser's storage on a phone), so a locked phone or a reloaded page picks the game up
//! where it was. A finished game becomes a `games::GameRecord` in the real-games log.
//! The page that draws it is `gui/night.rs`.

use crate::games::{GameLog, GameRecord, Seat};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const FILE: &str = "game_night.json";
/// Combat damage from one commander that loses the game (CR 903.10a).
pub const COMMANDER_DAMAGE: u32 = 21;
/// Poison counters that lose the game (CR 104.3d).
pub const POISON: u32 = 10;
pub const MIN_PLAYERS: usize = 3;
pub const MAX_PLAYERS: usize = 5;
/// Changes that can be undone, at most (fewer in a game with many notes, see `SAVE_MAX`).
const UNDO_MAX: usize = 60;
/// The saved game stays under this many bytes: the browser keeps files of up to 256 KB, and
/// every undo step holds the whole board. The oldest steps go first.
const SAVE_MAX: usize = 200 * 1024;
/// Notes kept in one game, so that the game fits even without undo steps.
const NOTES_MAX: usize = 400;
/// Longest note kept (it is saved with every undo step).
const NOTE_MAX: usize = 160;

/// How a game was won, as offered when it is saved.
pub const HOWS: [&str; 7] = [
    "combat",
    "commander damage",
    "burn or drain",
    "poison",
    "decked",
    "special win",
    "others conceded",
];

/// Who sits in a seat. Seats are in turn order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    /// One, or two with a partner: commander damage counts per commander.
    pub commanders: Vec<String>,
    /// The app's user.
    pub me: bool,
}

/// Why and when a player left the game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Out {
    pub turn: u32,
    pub how: String,
    /// Taken out by hand rather than by the numbers.
    pub by_hand: bool,
}

/// One seat's numbers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Count {
    pub life: i32,
    pub poison: u32,
    /// Damage taken from each commander: `[seat][commander]`.
    pub commander: Vec<[u32; 2]>,
    pub out: Option<Out>,
    /// Kept in the game by hand although the numbers say they lost ("can't lose the game").
    pub stays: bool,
}

/// Everything an undo restores.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Board {
    pub seats: Vec<Count>,
    /// Whose turn it is.
    pub active: usize,
    /// The round: 1 while everyone takes their first turn.
    pub turn: u32,
    pub notes: Vec<String>,
    /// Cards seen from each seat.
    pub seen: Vec<Vec<String>>,
    /// Everyone's life at the end of each round.
    pub life_by_turn: Vec<Vec<i32>>,
}

/// One step that can be undone: what it was, and the board before it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub what: String,
    pub before: Board,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Night {
    pub people: Vec<Person>,
    pub board: Board,
    pub undo: Vec<Step>,
    /// The evening it is played on, and the league session.
    pub date: String,
    pub session: u32,
    /// When it started (seconds since 1970): tells two games of one evening apart.
    pub started: u64,
    /// The list we play: its name and its text.
    pub deck_name: String,
    pub deck: String,
    /// The simulator's win rate for our list at exactly this table.
    pub predicted: Option<f32>,
    /// The record it was logged as, once saved.
    pub saved: Option<GameRecord>,
    /// A game thrown away, until the next one starts: it can be brought back.
    pub thrown: Option<Box<Night>>,
}

/// A name that can stand in the log's rows, where ";" and "=" separate the seats.
pub fn clean_name(s: &str) -> String {
    clean(&s.replace([';', '='], " "))
}

/// The evening `secs` (since 1970) belongs to, as "YYYY-MM-DD". The league plays in New York
/// (UTC-5) in the evening: UTC is already on the next day then, and a game that runs past
/// midnight still belongs to the night it started. The day changes at 4 in the morning.
pub fn evening(secs: u64) -> String {
    crate::ratings::date_of(secs.saturating_sub(9 * 3600))
}

/// The league session scheduled for `date`, if there is one.
pub fn session_on(date: &str) -> Option<u32> {
    crate::league::SESSIONS
        .iter()
        .find(|s| format!("{:04}-{:02}-{:02}", s.date.0, s.date.1, s.date.2) == date)
        .map(|s| s.number)
}

pub fn now() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl Night {
    /// A new game: `people` in turn order, everyone at `life`.
    pub fn start(people: Vec<Person>, life: u32, session: u32, started: u64) -> Night {
        let n = people.len();
        let seat = Count {
            life: life as i32,
            commander: vec![[0; 2]; n],
            ..Default::default()
        };
        let date = evening(started);
        Night {
            people,
            board: Board {
                seats: vec![seat; n],
                turn: 1,
                seen: vec![Vec::new(); n],
                ..Default::default()
            },
            session: session_on(&date).unwrap_or(session),
            date,
            started,
            ..Default::default()
        }
    }

    /// A game is being played (started, and not saved yet).
    pub fn playing(&self) -> bool {
        !self.people.is_empty() && self.saved.is_none()
    }

    pub fn load(dir: &Path) -> Night {
        let n: Night = crate::vfs::read_to_string(dir.join(FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if n.sound() && n.thrown.as_ref().is_none_or(|t| t.sound()) {
            n
        } else {
            Night::default()
        }
    }

    /// Every list has an entry for every seat, so the page can index them.
    fn sound(&self) -> bool {
        let n = self.people.len();
        let board = |b: &Board| {
            b.seats.len() == n
                && b.seen.len() == n
                && b.seats.iter().all(|s| s.commander.len() == n)
                && (n == 0 || b.active < n)
        };
        board(&self.board) && self.undo.iter().all(|s| board(&s.before))
    }

    pub fn save(&mut self, dir: &Path) -> Result<(), String> {
        let mut json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        while json.len() > SAVE_MAX && !self.undo.is_empty() {
            self.undo.drain(..self.undo.len().div_ceil(8));
            json = serde_json::to_string(self).map_err(|e| e.to_string())?;
        }
        crate::vfs::write(dir.join(FILE), json).map_err(|e| e.to_string())
    }

    /// The name shown for a seat ("You" for ours).
    pub fn name(&self, i: usize) -> &str {
        if self.people[i].me { "You" } else { &self.people[i].name }
    }

    /// "Your" or "Will's".
    pub fn whose(&self, i: usize) -> String {
        if self.people[i].me { "Your".into() } else { format!("{}'s", self.people[i].name) }
    }

    /// The name used in notes and the log ("me" for ours, as in the rest of the log).
    fn log_name(&self, i: usize) -> &str {
        if self.people[i].me { "me" } else { &self.people[i].name }
    }

    pub fn my_seat(&self) -> Option<usize> {
        self.people.iter().position(|p| p.me)
    }

    pub fn alive(&self) -> Vec<usize> {
        (0..self.people.len())
            .filter(|&i| self.board.seats[i].out.is_none())
            .collect()
    }

    /// The last player left, once the others are out.
    pub fn last_standing(&self) -> Option<usize> {
        match self.alive()[..] {
            [i] => Some(i),
            _ => None,
        }
    }

    /// Makes one change that can be undone. With `join`, a change of the same kind as the
    /// last one (`what` up to the colon) joins it: a run of taps is one step.
    fn change(&mut self, what: String, join: bool, f: impl FnOnce(&mut Board)) {
        let before = self.board.clone();
        f(&mut self.board);
        self.check_out();
        if self.board == before {
            return;
        }
        let kind = |s: &str| s.split(':').next().unwrap_or("").to_string();
        match self.undo.last_mut() {
            Some(last) if join && kind(&last.what) == kind(&what) => last.what = what,
            _ => {
                self.undo.push(Step { what, before });
                if self.undo.len() > UNDO_MAX {
                    self.undo.remove(0);
                }
            }
        }
    }

    pub fn undo(&mut self) -> Option<String> {
        let s = self.undo.pop()?;
        self.board = s.before;
        Some(s.what)
    }

    /// Life goes up or down.
    pub fn life(&mut self, i: usize, by: i32, join: bool) {
        // The step says where a run of taps started, so the undo button can show it.
        let label = format!("{} life", self.whose(i));
        let from = match self.undo.last() {
            Some(s) if join && s.what.starts_with(&format!("{}:", label)) => {
                s.before.seats[i].life
            }
            _ => self.board.seats[i].life,
        };
        let to = self.board.seats[i].life + by;
        self.change(format!("{}: {} to {}", label, from, to), join, |b| {
            b.seats[i].life = to;
        });
    }

    /// Combat damage from a commander: it also comes off their life.
    pub fn commander_damage(&mut self, i: usize, from: usize, which: usize, by: i32, join: bool) {
        let total = (self.board.seats[i].commander[from][which] as i32 + by).max(0);
        let what = format!(
            "{} commander damage from {}: {}",
            self.whose(i),
            self.name(from),
            total
        );
        self.change(what, join, |b| {
            let s = &mut b.seats[i];
            s.life -= total - s.commander[from][which] as i32;
            s.commander[from][which] = total as u32;
        });
    }

    pub fn poison(&mut self, i: usize, by: i32, join: bool) {
        let to = self.board.seats[i].poison.saturating_add_signed(by);
        self.change(format!("{} poison: {}", self.whose(i), to), join, |b| {
            b.seats[i].poison = to;
        });
    }

    /// Takes a player out of the game by hand (conceded, decked), or puts them back.
    pub fn set_out(&mut self, i: usize, out: bool) {
        let what = format!("{}: {}", self.name(i), if out { "out" } else { "back in" });
        self.change(what, false, |b| {
            let turn = b.turn;
            let s = &mut b.seats[i];
            s.stays = !out;
            s.out = out.then(|| Out {
                turn,
                how: "conceded or lost another way".into(),
                by_hand: true,
            });
        });
    }

    /// Why the numbers say a seat has lost.
    fn lost(&self, i: usize) -> Option<String> {
        let s = &self.board.seats[i];
        let by = s
            .commander
            .iter()
            .position(|c| c.iter().any(|d| *d >= COMMANDER_DAMAGE));
        if let Some(from) = by {
            Some(format!("commander damage from {}", self.log_name(from)))
        } else if s.poison >= POISON {
            Some("poison".into())
        } else if s.life <= 0 {
            Some("no life left".into())
        } else {
            None
        }
    }

    /// Players the numbers put out are out; a corrected number brings them back.
    fn check_out(&mut self) {
        for i in 0..self.people.len() {
            let lost = self.lost(i);
            let turn = self.board.turn;
            let s = &mut self.board.seats[i];
            match (lost, &mut s.out) {
                (Some(how), None) if !s.stays => {
                    s.out = Some(Out { turn, how, by_hand: false });
                }
                (Some(how), Some(o)) if !o.by_hand => o.how = how,
                (None, Some(o)) if !o.by_hand => s.out = None,
                // Back above zero: the next loss counts again.
                (None, None) => s.stays = false,
                _ => {}
            }
        }
    }

    /// Who has the turn after the active player, skipping those who are out.
    pub fn next_player(&self) -> usize {
        let n = self.people.len();
        (1..=n)
            .map(|k| (self.board.active + k) % n)
            .find(|&i| self.board.seats[i].out.is_none())
            .unwrap_or(self.board.active)
    }

    /// Passes the turn. Going past the first seat starts the next round.
    pub fn next_turn(&mut self) {
        let next = self.next_player();
        let what = format!("Turn: {}", self.name(next));
        self.change(what, false, |b| {
            if next <= b.active {
                b.end_round();
            }
            b.active = next;
        });
    }

    /// Corrects the turn number (when nobody tapped for a while).
    pub fn set_turn(&mut self, turn: u32) {
        let turn = turn.clamp(1, 99);
        self.change(format!("Turn number: {}", turn), true, |b| {
            while b.turn < turn {
                b.end_round();
            }
            b.turn = turn;
            b.life_by_turn.truncate(turn as usize - 1);
        });
    }

    pub fn note(&mut self, text: &str) {
        let text: String = clean(text).chars().take(NOTE_MAX).collect();
        if text.is_empty() || self.board.notes.len() >= NOTES_MAX {
            return;
        }
        let line = format!("T{} {}", self.board.turn, text);
        self.change("Note".into(), false, |b| b.notes.push(line));
    }

    /// Notes who attacked whom.
    pub fn attacked(&mut self, from: usize, to: usize) {
        let text = format!("{} attacked {}", self.log_name(from), self.log_name(to));
        self.note(&text);
    }

    /// Notes a card a player showed. An opponent's goes into their deck for playtests.
    pub fn played(&mut self, i: usize, card: &str, decided: bool) {
        let line = format!(
            "T{} {} played {}{}",
            self.board.turn,
            self.log_name(i),
            card,
            if decided { " (decided the game)" } else { "" }
        );
        self.change("Card".into(), false, |b| {
            if !b.seen[i].iter().any(|c| c == card) {
                b.seen[i].push(card.to_string());
            }
            if b.notes.len() < NOTES_MAX {
                b.notes.push(line);
            }
        });
    }

    /// The likely way the game was won: how the last player to go out did.
    pub fn guess_how(&self) -> &'static str {
        let last = self
            .board
            .seats
            .iter()
            .filter_map(|s| s.out.as_ref())
            .max_by_key(|o| o.turn);
        match last {
            Some(o) if o.how.starts_with("commander damage") => "commander damage",
            Some(o) if o.how == "poison" => "poison",
            _ => "",
        }
    }

    /// The finished game as a row of the real-games log.
    pub fn record(&self, winner: usize, how: &str, turns: u32, mana: &str) -> GameRecord {
        let b = &self.board;
        let mut notes = b.notes.clone();
        for (i, s) in b.seats.iter().enumerate() {
            if let Some(o) = s.out.as_ref().filter(|_| i != winner) {
                notes.push(format!("{} out on turn {} ({})", self.log_name(i), o.turn, o.how));
            }
        }
        // The list of lives always ends with the board as it was when the game ended.
        let mut life_by_turn = b.life_by_turn.clone();
        life_by_turn.push(b.seats.iter().map(|s| s.life).collect());
        GameRecord {
            date: self.date.clone(),
            session: self.session,
            our_commander: self
                .my_seat()
                .and_then(|i| self.people[i].commanders.first().cloned())
                .unwrap_or_default(),
            opponents: self
                .people
                .iter()
                .enumerate()
                .filter(|(_, p)| !p.me)
                .map(|(i, p)| Seat {
                    player: p.name.clone(),
                    commander: p.commanders.join(" + "),
                    seen: b.seen[i].clone(),
                })
                .collect(),
            won: self.people[winner].me,
            winner: self.log_name(winner).to_string(),
            notes: notes.join("; "),
            turns,
            mana: mana.to_string(),
            predicted: self.predicted,
            our_seat: self.my_seat().map_or(0, |i| i as u32 + 1),
            how: how.to_string(),
            deck_name: self.deck_name.clone(),
            deck: self.deck.clone(),
            started: self.started,
            life_by_turn,
        }
    }

    /// Adds the finished game to the log in `dir`. The game stays, marked as saved, so the
    /// result can be corrected (`reopen`) or the same players can go again (`rematch`).
    pub fn finish(&mut self, dir: &Path, record: GameRecord) -> Result<(), String> {
        let mut log = GameLog::load_to_change(dir)?;
        // A game saved before (from another copy of it) is replaced, not logged twice.
        match log.games.iter_mut().find(|g| g.started == record.started) {
            Some(g) => *g = record.clone(),
            None => log.games.push(record.clone()),
        }
        log.save(dir)?;
        self.saved = Some(record);
        self.save(dir)
    }

    /// Takes the saved game out of the log again and goes back to playing it.
    pub fn reopen(&mut self, dir: &Path) -> Result<(), String> {
        let Some(r) = self.saved.clone() else {
            return Ok(());
        };
        let mut log = GameLog::load_to_change(dir)?;
        // Cards added to it since on the game-log page don't make it another game.
        if let Some(i) = log.games.iter().rposition(|g| g.started == r.started) {
            log.games.remove(i);
            log.save(dir)?;
        }
        self.saved = None;
        self.save(dir)
    }

    /// Throws the game away without logging it. It can be brought back until the next starts.
    pub fn throw_away(&mut self) {
        let mut old = std::mem::take(self);
        old.undo.clear();
        old.thrown = None;
        self.thrown = Some(Box::new(old));
    }

    pub fn bring_back(&mut self) {
        if let Some(old) = self.thrown.take() {
            *self = *old;
        }
    }
}

impl Board {
    fn end_round(&mut self) {
        self.life_by_turn
            .push(self.seats.iter().map(|s| s.life).collect());
        self.turn += 1;
    }
}

/// One line without tabs, so a note can't break the log's rows.
fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(n: usize) -> Night {
        let people = ["Will", "Brom", "Drake", "JD", "Javi"][..n]
            .iter()
            .map(|p| Person {
                name: p.to_string(),
                commanders: vec![format!("{}'s commander", p)],
                me: *p == "Brom",
            })
            .collect();
        // 14 January 2027, 19:30 in New York.
        Night::start(people, 40, 7, 1_799_973_000)
    }

    #[test]
    fn an_evening_game_keeps_its_date() {
        // 00:30 UTC on the 15th is the evening of the 14th; so is 03:30 in New York.
        assert_eq!(evening(1_799_973_000), "2027-01-14");
        assert_eq!(evening(1_799_973_000 + 8 * 3600), "2027-01-14");
        assert_eq!(evening(1_799_973_000 + 9 * 3600), "2027-01-15");
        // A session's own date wins over the session the app has moved on to.
        let s = &crate::league::SESSIONS[6];
        let date = format!("{:04}-{:02}-{:02}", s.date.0, s.date.1, s.date.2);
        assert_eq!(session_on(&date), Some(s.number));
        assert_eq!(session_on("2020-01-01"), None);
    }

    #[test]
    fn a_run_of_taps_undoes_as_one_step() {
        let mut g = game(4);
        g.life(0, -1, false);
        g.life(0, -1, true);
        g.life(0, -5, true);
        assert_eq!(g.board.seats[0].life, 33);
        assert_eq!(g.undo.len(), 1);
        assert_eq!(g.undo[0].what, "Will's life: 40 to 33");
        // Another player's life is another step, even within the same moment.
        g.life(2, -1, true);
        assert_eq!(g.undo.len(), 2);
        g.undo();
        assert_eq!((g.board.seats[2].life, g.board.seats[0].life), (40, 33));
        g.undo();
        assert_eq!(g.board, game(4).board);
        assert_eq!(g.undo(), None);
    }

    #[test]
    fn undo_history_is_bounded() {
        let mut g = game(5);
        for k in 0..200 {
            g.life(k % 5, -1, false);
            g.note(&"x".repeat(1000));
        }
        assert_eq!(g.undo.len(), UNDO_MAX);
        assert!(g.board.notes.iter().all(|n| n.len() < NOTE_MAX + 10));
    }

    #[test]
    fn commander_damage_costs_life_and_counts_per_commander() {
        let mut g = game(4);
        g.commander_damage(1, 0, 0, 20, false);
        g.commander_damage(1, 0, 1, 5, false);
        assert_eq!(g.board.seats[1].life, 15);
        // 25 from two partners, but neither reached 21.
        assert!(g.board.seats[1].out.is_none());
        // Taking back more than was dealt gives back only what was dealt.
        g.commander_damage(1, 0, 1, -9, false);
        assert_eq!((g.board.seats[1].commander[0], g.board.seats[1].life), ([20, 0], 20));
        g.commander_damage(1, 0, 0, 1, false);
        let out = g.board.seats[1].out.clone().unwrap();
        assert_eq!((out.turn, out.how.as_str()), (1, "commander damage from Will"));
        assert_eq!(g.guess_how(), "commander damage");
        // Correcting the number brings them back.
        g.commander_damage(1, 0, 0, -1, false);
        assert!(g.board.seats[1].out.is_none());
    }

    #[test]
    fn losing_and_staying_in() {
        let mut g = game(3);
        g.poison(0, 9, false);
        assert!(g.board.seats[0].out.is_none());
        g.poison(0, 1, false);
        assert_eq!(g.board.seats[0].out.as_ref().unwrap().how, "poison");
        // Kept in by hand ("you can't lose the game"): the numbers don't put them out again...
        g.set_out(0, false);
        g.life(0, -1, false);
        assert!(g.board.seats[0].out.is_none());
        // ...until they were out of danger once.
        g.poison(0, -10, false);
        g.life(0, -60, false);
        assert!(g.board.seats[0].out.is_some());
        // A concession isn't undone by a change of life.
        g.set_out(2, true);
        g.life(2, 3, false);
        assert!(g.board.seats[2].out.is_some());
        assert_eq!(g.last_standing(), Some(1));
    }

    #[test]
    fn turns_skip_who_is_out_and_count_rounds() {
        let mut g = game(4);
        g.set_out(2, true);
        g.next_turn();
        g.next_turn();
        assert_eq!((g.board.active, g.board.turn), (3, 1));
        g.life(3, -4, false);
        g.next_turn();
        assert_eq!((g.board.active, g.board.turn), (0, 2));
        assert_eq!(g.board.life_by_turn, [[40, 40, 40, 36]]);
        // The first player going out doesn't stop the count.
        g.set_out(0, true);
        for _ in 0..3 {
            g.next_turn();
        }
        assert_eq!((g.board.active, g.board.turn), (1, 3));
        g.set_turn(6);
        assert_eq!((g.board.turn, g.board.life_by_turn.len()), (6, 5));
        g.set_turn(2);
        assert_eq!((g.board.turn, g.board.life_by_turn.len()), (2, 1));
    }

    #[test]
    fn survives_a_reload_and_a_damaged_file() {
        let dir = std::env::temp_dir().join(format!("msh_night_{}", std::process::id()));
        crate::vfs::create_dir_all(&dir).unwrap();
        let mut g = game(5);
        g.life(1, -7, false);
        g.next_turn();
        g.save(&dir).unwrap();
        let mut back = Night::load(&dir);
        assert_eq!(back, g);
        assert!(back.playing());
        back.undo();
        back.undo();
        assert_eq!(back.board, game(5).board);
        // A file that doesn't fit together starts fresh instead of crashing the page.
        g.board.seats.pop();
        g.save(&dir).unwrap();
        assert!(!Night::load(&dir).playing());
        crate::vfs::write(dir.join(FILE), "{").unwrap();
        assert!(!Night::load(&dir).playing());
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    /// A folder of its own for one test, emptied first.
    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("msh_night_{}_{}", name, std::process::id()));
        let _ = crate::vfs::remove_dir_all(&dir);
        crate::vfs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_long_game_with_long_notes_still_fits() {
        let dir = folder("long");
        let mut g = game(5);
        g.deck = "1 Some Card Name Here\n".repeat(75);
        for k in 0..NOTES_MAX + 20 {
            g.note(&"\u{e9}".repeat(NOTE_MAX));
            g.life(k % 5, if k % 2 == 0 { -1 } else { 1 }, false);
            if k % 5 == 0 {
                g.save(&dir).unwrap();
            }
        }
        g.save(&dir).unwrap();
        let size = crate::vfs::read_to_string(dir.join(FILE)).unwrap().len();
        assert!(size <= SAVE_MAX, "{size}");
        assert_eq!(g.board.notes.len(), NOTES_MAX);
        assert_eq!(Night::load(&dir), g);
        // An ordinary game keeps every step, and a talkative one keeps the latest.
        let mut g = game(5);
        for k in 0..90 {
            g.note("Will attacked me and Drake countered my best spell again");
            g.life(k % 5, -1, false);
        }
        g.save(&dir).unwrap();
        assert!(g.undo.len() >= 20, "{}", g.undo.len());
        assert!(g.undo().unwrap().contains("life"));
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn a_game_finished_from_two_copies_is_one_row() {
        let dir = folder("copies");
        let mut a = game(4);
        let mut b = a.clone();
        let r = a.record(1, "combat", 8, "");
        a.finish(&dir, r).unwrap();
        let r = b.record(0, "combat", 9, "");
        b.finish(&dir, r).unwrap();
        let log = GameLog::load(&dir);
        assert_eq!(log.games.len(), 1);
        assert_eq!((log.games[0].winner.as_str(), log.games[0].turns), ("Will", 9));
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn correcting_a_game_leaves_the_others() {
        let dir = folder("others");
        let by_hand = GameRecord { winner: "JD".into(), ..Default::default() };
        GameLog { games: vec![by_hand.clone()] }.save(&dir).unwrap();
        let mut old = game(4);
        let r = old.record(0, "", 5, "");
        old.finish(&dir, r).unwrap();
        let mut new = game(4);
        new.started += 7200;
        let r = new.record(2, "", 6, "");
        new.finish(&dir, r.clone()).unwrap();
        old.reopen(&dir).unwrap();
        assert_eq!(GameLog::load(&dir).games, [by_hand, r]);
        // Nothing saved: nothing to take out.
        old.reopen(&dir).unwrap();
        assert_eq!(GameLog::load(&dir).games.len(), 2);
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unreadable_log_is_kept_aside() {
        let dir = folder("bad");
        let bad = "{\"games\":[{\"won\":true},{\"date\":5}]}";
        crate::vfs::write(dir.join(crate::games::FILE), bad).unwrap();
        let mut g = game(4);
        let r = g.record(1, "", 5, "");
        g.finish(&dir, r).unwrap();
        assert_eq!(GameLog::load(&dir).games.len(), 1);
        let copy = crate::vfs::read_to_string(dir.join("games.unreadable.json")).unwrap();
        assert_eq!(copy, bad);
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn a_thrown_away_game_comes_back() {
        let dir = folder("thrown");
        let mut g = game(4);
        g.life(1, -7, false);
        let board = g.board.clone();
        g.throw_away();
        assert!(!g.playing());
        g.save(&dir).unwrap();
        let mut g = Night::load(&dir);
        g.bring_back();
        assert!(g.playing());
        assert_eq!((g.board, g.started, g.thrown), (board, 1_799_973_000, None));
        let _ = crate::vfs::remove_dir_all(&dir);
    }

    #[test]
    fn the_record_holds_everything_about_the_game() {
        let mut g = game(4);
        assert_eq!((g.session, g.date.as_str()), (session_on("2027-01-14").unwrap_or(7), "2027-01-14"));
        // Off the schedule, the session the app is set to counts.
        let people = g.people.clone();
        assert_eq!(Night::start(people, 40, 9, 1_600_000_000).session, 9);
        g.session = 8;
        g.people[1].commanders = vec!["Thanos, the Mad Titan".into()];
        g.people[2].commanders = vec!["Elrond, Moon-Reader".into(), "The Prismatic Piper".into()];
        g.deck_name = "My list".into();
        g.deck = "1 Opt".into();
        g.predicted = Some(0.4);
        let r = g.record(1, "combat", 7, "short");
        assert_eq!(r.our_commander, "Thanos, the Mad Titan");
        assert_eq!(r.opponents[1].commander, "Elrond, Moon-Reader + The Prismatic Piper");
        assert_eq!(r.opponents[0].commander, "Will's commander");
        assert_eq!((r.deck_name.as_str(), r.deck.as_str()), ("My list", "1 Opt"));
        assert_eq!((r.predicted, r.started, r.session), (Some(0.4), 1_799_973_000, 8));
        assert_eq!((r.won, r.winner.as_str(), r.our_seat), (true, "me", 2));
        assert_eq!((r.turns, r.how.as_str(), r.mana.as_str()), (7, "combat", "short"));
        assert_eq!(clean_name(" A;B = C\t"), "A B C");
    }

    #[test]
    fn a_finished_game_reaches_the_log_once() {
        let dir = std::env::temp_dir().join(format!("msh_night_log_{}", std::process::id()));
        crate::vfs::create_dir_all(&dir).unwrap();
        let mut g = game(4);
        g.deck_name = "Thanos".into();
        g.attacked(0, 1);
        g.played(2, "Opt", false);
        g.played(2, "Opt", true);
        g.commander_damage(1, 0, 0, 21, false);
        let r = g.record(0, "commander damage", 8, "fine");
        g.finish(&dir, r).unwrap();
        assert!(!g.playing());
        // A wrong result is corrected in place.
        g.reopen(&dir).unwrap();
        assert!(g.playing() && GameLog::load(&dir).games.is_empty());
        let r = g.record(3, "combat", 9, "");
        g.finish(&dir, r).unwrap();
        let log = GameLog::load(&dir);
        assert_eq!(log.games.len(), 1);
        let r = &log.games[0];
        assert_eq!((r.won, r.winner.as_str(), r.our_seat, r.turns), (false, "JD", 2, 9));
        assert_eq!(r.opponents.len(), 3);
        assert_eq!(log.seen_by("Drake"), ["Opt"]);
        assert_eq!(
            r.notes,
            "T1 Will attacked me; T1 Drake played Opt; T1 Drake played Opt (decided the game); \
             me out on turn 1 (commander damage from Will)"
        );
        assert_eq!(r.life_by_turn, [[40, 19, 40, 40]]);
        // The row keeps the turn order.
        let t = log.to_tsv("Thanos");
        assert!(t.contains("Will=Will.txt;me=Thanos.txt;Drake=Drake.txt;JD=JD.txt\tJD\t"), "{t}");
        let _ = crate::vfs::remove_dir_all(&dir);
    }
}
