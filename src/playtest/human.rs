//! Playing one seat by hand against the AI (the Play tab), with the same rules engine.
//!
//! The game runs on its own thread (`start`). Whenever the human seat has a decision to
//! make, the engine sends an `Ask` with a snapshot of the game (`GameView`) and waits for an
//! `Answer`. Every other seat is played by the AI as in simulated games, and with no human
//! seat (`Game::human` = None) nothing here runs, so simulations are unchanged.
//!
//! Mana is tapped by hand: the human taps lands and rocks into a mana pool (`Answer::Tap`,
//! `Answer::Filter`), which empties at the end of each step and phase; spells and abilities
//! are paid from the pool, and when it falls short the engine asks for more (`Ask::Pay`), or
//! pays the rest itself on request ("Auto-tap").
//!
//! Every answer is recorded (`HumanLink::transcript`), so a game can be replayed exactly from
//! its seed, decks and answers (`Report`, `replay`) - the way bug reports are reproduced.

use super::ai;
use super::audit::Cause;
use super::combat::{Attack, Def};
use super::compile::*;
use super::dig;
use super::resolve::Ctx;
use super::state::*;
use super::{CastOpts, ExtraPay, Game, Prepared, Src};
use crate::abilities::{Kind, Target};
use crate::analysis::Rng;
use crate::db::{CardDb, Rules};
use crate::deck::Deck;
use crate::restrict::{Dyn, Restr};
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender};

/// Indices from here up in a payment plan's sources are mana in the human's pool, not
/// permanents (`Game::pool_units`).
pub const POOL_SRC: usize = usize::MAX / 2;
/// The pool's slots: W, U, B, R, G, then colourless.
pub const POOL_NAMES: [&str; 6] = ["W", "U", "B", "R", "G", "C"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayOptions {
    /// Stop (a "Continue" prompt) whenever a bot casts a spell.
    pub stop_on_bot_spells: bool,
    /// Stop when a bot attacks and at the end of each bot's turn.
    pub step_bot_turns: bool,
    /// Show the bots' hands (for checking what the AI does).
    pub show_bot_hands: bool,
    /// Ask at every instant-speed window, even with nothing to cast.
    pub stop_every_window: bool,
    /// Pay costs automatically from your lands (no manual tapping).
    pub auto_mana: bool,
    /// The bots look ahead in their main phases (`ai::exp::LOOKAHEAD`): stronger, and slower.
    #[serde(default)]
    pub tougher_bots: bool,
}

/// One thing the human may do now (main phase or an instant-speed window).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ActOption {
    pub label: String,
    /// The mana it costs, as symbols ("{2}{U}"); empty when it costs none.
    pub cost: String,
    /// The pool already pays for it.
    pub payable: bool,
    /// What the pool still lacks ("{1}{G}"), when it doesn't.
    pub missing: String,
    /// The engine can pay for it from untapped sources ("Auto-tap & do it").
    pub auto_ok: bool,
    /// The card it's about (for showing it), if any.
    pub card: Option<String>,
    /// The permanent whose ability it is (the table finds it by id: tokens such as a Jace
    /// planeswalker have no card, and two permanents may share a name).
    #[serde(default)]
    pub perm: Option<u32>,
}

/// A question for the human.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Ask {
    /// Keep this hand? (`Answer::Yes(true)` keeps.)
    Mulligan {
        hand: Vec<String>,
        mulligans: u8,
        suggest_keep: bool,
    },
    /// Main phase (`window` false) or an instant-speed window: do one of these, or pass.
    Act {
        phase: String,
        actions: Vec<ActOption>,
        window: bool,
        suggested: Option<usize>,
    },
    /// Choose between `min` and `max` of these.
    Pick {
        prompt: String,
        options: Vec<String>,
        min: usize,
        max: usize,
        suggested: Vec<usize>,
        /// The permanent each option is, by id (`None`: a player, a card elsewhere): two alike
        /// have the same description. Empty when no option is one.
        #[serde(default)]
        perms: Vec<Option<u32>>,
    },
    YesNo {
        prompt: String,
        suggested: bool,
    },
    Number {
        prompt: String,
        min: i32,
        max: i32,
        suggested: i32,
    },
    /// Declare attackers: each creature (id, description) may attack one defender.
    Attack {
        attackers: Vec<(u32, String)>,
        defenders: Vec<String>,
        suggested: Vec<(u32, usize)>,
        /// The planeswalker each defender is, by id (`None`: a player).
        #[serde(default)]
        walkers: Vec<Option<u32>>,
    },
    /// Declare blockers: each of our creatures (id, description, attackers it can block).
    Block {
        attackers: Vec<(u32, String)>,
        blockers: Vec<(u32, String, Vec<u32>)>,
        suggested: Vec<(u32, u32)>,
    },
    /// A cost the pool can't pay yet: tap more mana, auto-tap, or cancel.
    Pay {
        prompt: String,
        cost: String,
        missing: String,
        auto_ok: bool,
    },
    /// Just a stop to look at the game.
    Continue {
        prompt: String,
    },
}

/// A sandbox correction to the game state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Edit {
    /// Move a card (or a permanent) to another zone.
    Move {
        from: Loc,
        to: Dest,
    },
    /// Tap or untap a permanent.
    Tap {
        id: u32,
    },
    SetLife {
        player: usize,
        life: i32,
    },
    /// Add (or remove, negative) +1/+1 counters and other counters.
    Counters {
        id: u32,
        plus: i16,
        other: i16,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Loc {
    Perm(u32),
    Hand(usize, usize),
    Graveyard(usize, usize),
    Exile(usize, usize),
    LibraryTop(usize),
    Command(usize, usize),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum Dest {
    Battlefield,
    Hand,
    Graveyard,
    Exile,
    LibraryTop,
    LibraryBottom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Answer {
    /// Let the AI decide this one (for a main phase: the AI plays the rest of it).
    Auto,
    Pick(Vec<usize>),
    /// Do action `n` of an `Ask::Act`, paying automatically.
    AutoTap(usize),
    Pass,
    Yes(bool),
    Num(i32),
    Attacks(Vec<(u32, usize)>),
    Blocks(Vec<(u32, u32)>),
    Continue,
    Cancel,
    /// Tap a mana source for mana of one colour (0-4 WUBRG, 5 colourless).
    Tap {
        id: u32,
        color: u8,
    },
    /// Use a filter ("{1}, {T}: Add one mana of any color"): its cost from the pool, these
    /// colours made.
    Filter {
        id: u32,
        colors: Vec<u8>,
    },
    Edit(Edit),
    Concede,
}

/// What the GUI sends the engine.
#[derive(Debug, Clone)]
pub enum ToEngine {
    Answer(Answer),
    /// Send back a full state dump (`FromEngine::Dump`).
    Dump,
}

/// What the engine sends the GUI.
#[derive(Debug, Clone)]
pub enum FromEngine {
    Ask {
        ask: Ask,
        view: Box<GameView>,
        /// Sandbox edits and manual tapping can be applied now.
        edits_ok: bool,
    },
    /// The game between questions, after each thing that happened: for showing the bots'
    /// turns move by move. Some log lines announce a thing (a cast) and some tell of one
    /// done (damage): the view is what the game looks like after `line` and at `next`. (The
    /// log itself still comes with the next question: the view's `new_log` is empty, and so
    /// are its `sources`.)
    Step {
        line: String,
        next: String,
        view: Box<GameView>,
    },
    /// The state dump, and every answer used so far (for a replayable report).
    Dump {
        text: String,
        answers: Vec<Answer>,
    },
    Over {
        winner: usize,
        view: Box<GameView>,
        transcript: Vec<Answer>,
    },
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct PermView {
    pub id: u32,
    pub name: String,
    pub owner: usize,
    pub ctrl: usize,
    pub p: i16,
    pub t: i16,
    pub creature: bool,
    pub land: bool,
    pub planeswalker: bool,
    pub tapped: bool,
    pub sick: bool,
    pub counters: i16,
    pub other_counters: i16,
    pub loyalty: i16,
    pub damage: i16,
    pub attached: Option<u32>,
    pub attacking: bool,
    pub blocking: bool,
    /// The player an attacker attacks (or whose planeswalker), and the attacker a blocker
    /// blocks.
    pub attack_target: Option<usize>,
    pub blocks: Option<u32>,
    pub token: bool,
    pub commander: bool,
    pub keywords: String,
}

#[derive(Debug, Clone, Default)]
pub struct PlayerView {
    pub name: String,
    pub life: i32,
    pub poison: u8,
    pub alive: bool,
    /// Card names (only for the human, or every player with `show_bot_hands`).
    pub hand: Vec<String>,
    pub hand_count: usize,
    pub library: usize,
    pub graveyard: Vec<String>,
    pub exile: Vec<String>,
    /// Command zone: (name, commander tax).
    pub command: Vec<(String, u32)>,
    /// Mana floating in the engine's pool (from rituals and the like; any colour).
    pub floating: u8,
    pub commander_damage: Vec<String>,
}

/// A mana source the human can tap.
#[derive(Debug, Clone, Default)]
pub struct SourceView {
    pub id: u32,
    pub name: String,
    /// Colour bits (WUBRG = 0-4, colourless = 5).
    pub colors: u8,
    pub amount: u8,
    /// A filter ability: (mana it costs, mana of any colour it makes).
    pub filter: Option<(u32, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct GameView {
    pub round: u32,
    pub active: usize,
    pub seat: usize,
    pub phase: String,
    pub players: Vec<PlayerView>,
    pub perms: Vec<PermView>,
    /// The human's mana pool: W, U, B, R, G, C.
    pub pool: [u8; 6],
    pub sources: Vec<SourceView>,
    /// Log lines since the previous view.
    pub new_log: Vec<String>,
    /// The stack, bottom first (what waits to resolve while you're asked).
    pub stack: Vec<StackView>,
}

/// A spell or ability on the stack, for the table.
#[derive(Debug, Clone, Default)]
pub struct StackView {
    pub ctrl: usize,
    /// The card's name (the face cast).
    pub name: String,
    /// A triggered or activated ability of `name`, not the spell itself.
    pub ability: bool,
}

/// How the engine talks to whoever plays the human seat.
pub trait HumanIo {
    fn send(&self, msg: FromEngine);
    /// The next message; never returns if the player is gone (unwinds with `Quit`).
    fn recv(&self) -> ToEngine;
    /// True once the rest of the game no longer matters (the browser's replays): the game
    /// stops at the end of the current turn.
    fn finished(&self) -> bool {
        false
    }
    /// Wants a `FromEngine::Step` after each thing that happens (only someone watching does).
    fn wants_steps(&self) -> bool {
        false
    }
}

/// Unwinds the engine thread when the GUI closed the game (caught in `start`).
pub struct Quit;

/// The GUI's channels.
pub struct ChannelIo {
    pub tx: Sender<FromEngine>,
    pub rx: Receiver<ToEngine>,
}

impl HumanIo for ChannelIo {
    fn send(&self, msg: FromEngine) {
        let _ = self.tx.send(msg);
    }
    fn recv(&self) -> ToEngine {
        match self.rx.recv() {
            Ok(m) => m,
            Err(_) => std::panic::resume_unwind(Box::new(Quit)),
        }
    }
    fn wants_steps(&self) -> bool {
        true
    }
}

/// Scripted answers (tests and replays). When they run out: `Answer::Auto` every time, or
/// (`stop_when_done`) the game stops there with the asks so far recorded.
#[derive(Default)]
pub struct ScriptIo {
    pub answers: RefCell<VecDeque<Answer>>,
    pub asks: RefCell<Vec<Ask>>,
    pub stop_when_done: bool,
    /// The last view sent (what the game looked like at the last question).
    pub last_view: RefCell<Option<GameView>>,
    pub log: RefCell<Vec<String>>,
    /// With `stop_when_done`: the full state dump taken where the answers ran out.
    pub dump: RefCell<Option<String>>,
    /// The log's length when each question was asked (one entry per ask).
    pub log_at: RefCell<Vec<usize>>,
}

impl ScriptIo {
    pub fn new(answers: Vec<Answer>) -> ScriptIo {
        ScriptIo {
            answers: RefCell::new(answers.into()),
            ..Default::default()
        }
    }
}

impl HumanIo for ScriptIo {
    fn send(&self, msg: FromEngine) {
        match msg {
            FromEngine::Ask { ask, view, .. } => {
                self.log.borrow_mut().extend(view.new_log.iter().cloned());
                self.log_at.borrow_mut().push(self.log.borrow().len());
                self.asks.borrow_mut().push(ask);
                *self.last_view.borrow_mut() = Some(*view);
            }
            FromEngine::Over { view, .. } => {
                self.log.borrow_mut().extend(view.new_log.iter().cloned());
                *self.last_view.borrow_mut() = Some(*view);
            }
            FromEngine::Dump { text, .. } => *self.dump.borrow_mut() = Some(text),
            _ => {}
        }
    }
    fn recv(&self) -> ToEngine {
        match self.answers.borrow_mut().pop_front() {
            Some(a) => ToEngine::Answer(a),
            // Out of answers: take a state dump, then stop.
            None if self.stop_when_done && self.dump.borrow().is_none() => ToEngine::Dump,
            None if self.stop_when_done => std::panic::resume_unwind(Box::new(Quit)),
            None => ToEngine::Answer(Answer::Auto),
        }
    }
}

/// A `ScriptIo` kept by the caller too (to read its asks and log afterwards).
pub struct SharedIo(pub std::rc::Rc<ScriptIo>);

impl HumanIo for SharedIo {
    fn send(&self, msg: FromEngine) {
        self.0.send(msg)
    }
    fn recv(&self) -> ToEngine {
        self.0.recv()
    }
}

/// The answers up to a question (`inspect_at`). There the game has shown what it was played
/// for: it is over at the end of the turn, without unwinding, which a browser can't do.
struct UpToIo {
    answers: RefCell<VecDeque<Answer>>,
    there: Cell<bool>,
}

impl HumanIo for UpToIo {
    fn send(&self, _: FromEngine) {}
    fn recv(&self) -> ToEngine {
        ToEngine::Answer(self.answers.borrow_mut().pop_front().unwrap_or_else(|| {
            self.there.set(true);
            Answer::Auto
        }))
    }
    fn finished(&self) -> bool {
        self.there.get()
    }
}

/// Answers from a function of the question and the game (tests and fuzzing).
pub struct FnIo {
    pub f: RefCell<Box<dyn FnMut(&Ask, &GameView) -> Answer>>,
    last: RefCell<Option<(Ask, GameView)>>,
    pub asks: std::rc::Rc<RefCell<Vec<Ask>>>,
}

impl FnIo {
    pub fn new(f: impl FnMut(&Ask, &GameView) -> Answer + 'static) -> FnIo {
        FnIo {
            f: RefCell::new(Box::new(f)),
            last: RefCell::new(None),
            asks: Default::default(),
        }
    }
}

impl HumanIo for FnIo {
    fn send(&self, msg: FromEngine) {
        if let FromEngine::Ask { ask, view, .. } = msg {
            self.asks.borrow_mut().push(ask.clone());
            *self.last.borrow_mut() = Some((ask, *view));
        }
    }
    fn recv(&self) -> ToEngine {
        let last = self.last.borrow();
        match last.as_ref() {
            Some((ask, view)) => ToEngine::Answer((self.f.borrow_mut())(ask, view)),
            None => ToEngine::Answer(Answer::Auto),
        }
    }
}

/// The human seat of a game.
pub struct HumanLink {
    pub seat: usize,
    pub opts: PlayOptions,
    pub io: Box<dyn HumanIo>,
    /// Manual mana pool: W, U, B, R, G, C.
    pool: Cell<[u8; 6]>,
    log_sent: Cell<usize>,
    /// Pay the current action's costs automatically ("Auto-tap & cast").
    auto_pay: Cell<bool>,
    phase: RefCell<String>,
    /// Every answer the engine used, in order (replays the game with the same seed).
    pub transcript: RefCell<Vec<Answer>>,
    /// Decision review (`review`): once this many answers are in - right before the next
    /// question, or right after its answer where a new deal can't come sooner - the game takes a new random seed and every
    /// library is reshuffled: the same position played out with different luck
    /// (`Game::fork_check`). Before the decision, so that whatever each choice draws or
    /// rolls comes after the reshuffle in every line (after it, a line that draws this turn
    /// would draw the recorded game's cards every time and the others random ones).
    pub fork: Cell<Option<(usize, u64)>>,
    /// The fork also hides what this seat can't see: every other player's hand goes back
    /// into their library before the reshuffle and as many cards are drawn again (the deep
    /// hint, `review::deep_hint`, must not read the opponents' hands).
    pub fork_fair: Cell<bool>,
    /// A look at the game at question number `.0` (before the fork and the answer), once:
    /// `inspect_at`.
    #[allow(clippy::type_complexity)]
    pub probe: RefCell<Option<(usize, Box<dyn FnMut(&Game)>)>>,
    /// "Sacrifice a creature or pay {3}{B}": how the player said they pay it for the spell
    /// being cast (the card, and true to sacrifice) - `Game::h_extra_pref`.
    sac_pref: Cell<Option<((usize, u16), bool)>>,
    /// `Setup::looked`.
    looked: Looked,
}

impl HumanLink {
    pub fn new(seat: usize, opts: PlayOptions, io: Box<dyn HumanIo>) -> HumanLink {
        HumanLink {
            seat,
            opts,
            io,
            pool: Cell::new([0; 6]),
            fork_fair: Cell::new(false),
            probe: RefCell::new(None),
            log_sent: Cell::new(0),
            auto_pay: Cell::new(false),
            phase: RefCell::new("Start of game".into()),
            transcript: RefCell::new(Vec::new()),
            fork: Cell::new(None),
            sac_pref: Cell::new(None),
            looked: Looked::default(),
        }
    }
}

/// What the human chose to do.
#[derive(Debug, Clone, Copy)]
pub(super) enum HAct {
    Land(usize),
    LandFrom((bool, usize)),
    Cast(Src, CastOpts),
    Activate(u32, usize),
    /// A loyalty ability permanent `.0` grants (ability `.1`), activated by planeswalker `.2`.
    ActivateVia(u32, usize, u32),
    ActivateGy(usize, usize),
    ActivateHand(usize, usize),
    /// An exiled card's ability to copy it (`Game::copy_exiled`).
    CopyExiled(usize),
    Equip(u32, u32),
    Cycle(usize),
    Crew(u32),
    /// Saddles a Mount, turns a face-down creature up.
    Saddle(u32),
    TurnUp(u32),
}

/// "{2}{U}{U}" for a cost.
pub fn mana_str(m: &Mana) -> String {
    let mut s = String::new();
    if m.x {
        s += "{X}";
    }
    if m.generic > 0 {
        s += &format!("{{{}}}", m.generic);
    }
    for _ in 0..m.colorless {
        s += "{C}";
    }
    for (c, &n) in m.pips.iter().enumerate() {
        for _ in 0..n {
            s += &format!("{{{}}}", POOL_NAMES[c]);
        }
    }
    for &h in m.hybrid.iter().filter(|&&h| h != 0) {
        let names: Vec<&str> = (0..5)
            .filter(|&c| h & (1 << c) != 0)
            .map(|c| POOL_NAMES[c])
            .collect();
        s += &format!("{{{}}}", names.join("/"));
    }
    if s.is_empty() { "{0}".into() } else { s }
}

/// "{G}{G}{C}" for a pool.
pub fn pool_str(pool: &[u8; 6]) -> String {
    let mut s = String::new();
    for (c, &n) in pool.iter().enumerate() {
        for _ in 0..n {
            s += &format!("{{{}}}", POOL_NAMES[c]);
        }
    }
    if s.is_empty() { "empty".into() } else { s }
}

/// Pays as much of `cost` as `pool` (and `floating` mana of any colour, for generic) can:
/// the pool and floating mana left, and the part of the cost still unpaid.
pub fn cover(pool: [u8; 6], floating: u8, cost: &Mana) -> ([u8; 6], u8, Mana) {
    let mut pool = pool;
    let mut floating = floating;
    let mut rest = Mana { x: false, ..*cost };
    for c in 0..5 {
        let k = pool[c].min(rest.pips[c]);
        pool[c] -= k;
        rest.pips[c] -= k;
    }
    let k = pool[5].min(rest.colorless);
    pool[5] -= k;
    rest.colorless -= k;
    for h in rest.hybrid.iter_mut().filter(|h| **h != 0) {
        if let Some(c) = (0..5)
            .filter(|&c| *h & (1 << c) != 0 && pool[c] > 0)
            .max_by_key(|&c| pool[c])
        {
            pool[c] -= 1;
            *h = 0;
        }
    }
    // Generic: colourless first, then the colours there's most of, then floating mana.
    while rest.generic > 0 {
        let c = if pool[5] > 0 {
            Some(5)
        } else {
            (0..5).filter(|&c| pool[c] > 0).max_by_key(|&c| pool[c])
        };
        match c {
            Some(c) => pool[c] -= 1,
            None if floating > 0 => floating -= 1,
            None => break,
        }
        rest.generic -= 1;
    }
    (pool, floating, rest)
}

/// Where the cards of a choice are (`Game::h_card`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Pile {
    Hand,
    Graveyard,
    Library,
}

impl<'a> Game<'a> {
    pub fn is_human(&self, p: usize) -> bool {
        self.human.as_ref().is_some_and(|h| h.seat == p)
    }

    /// See `HumanLink::fork`. Called where the human seat is about to be asked for an action
    /// (`asking`), and as soon as the game can take a new deal after another question (a
    /// target, a card to discard): at every step, between a bot's actions and before a new
    /// hand. There the fork waits until its question has been answered: a new deal before it
    /// would change the bots' turns up to the question, and so the question. True if the
    /// game forked.
    pub(crate) fn fork_check(&mut self, asking: bool) -> bool {
        let Some(h) = &self.human else { return false };
        let due = h
            .probe
            .borrow()
            .as_ref()
            .is_some_and(|(k, _)| asking && h.transcript.borrow().len() == *k);
        if due {
            let probe = h.probe.borrow_mut().take();
            if let Some((_, mut f)) = probe {
                f(self);
            }
        }
        let Some(h) = &self.human else { return false };
        let Some((k, seed)) = h.fork.get() else {
            return false;
        };
        let answered = h.transcript.borrow().len();
        if answered < k || answered == k && !asking {
            return false;
        }
        h.fork.set(None);
        let hide = h.fork_fair.get().then_some(h.seat);
        // (What follows is a play-out: nobody looks ahead in it.)
        self.ext.playout = true;
        self.reshuffle(seed, hide);
        true
    }

    /// The choice a bot made by looking ahead at this position, `find` making it the first
    /// time (`Setup::looked`). `seed`: names the position between two answers.
    pub(crate) fn looked(&self, seed: u64, find: impl FnOnce() -> usize) -> usize {
        let Some(h) = &self.human else {
            return find();
        };
        // (The browser plays on past its question to the end of the turn, and shows none of it.)
        if h.io.finished() {
            return 0;
        }
        let mut key = seed ^ 0xCBF2_9CE4_8422_2325;
        for b in serde_json::to_vec(&*h.transcript.borrow()).unwrap_or_default() {
            key = (key ^ b as u64).wrapping_mul(0x0000_0100_0000_01B3);
        }
        let known = h.looked.0.lock().unwrap().get(&key).copied();
        if let Some(m) = known {
            return m as usize;
        }
        let m = find();
        h.looked.0.lock().unwrap().insert(key, m as u8);
        m
    }

    /// The same position with different luck: a new random seed, every library reshuffled
    /// and, with `hide`, every hand but that seat's put back into its library first and
    /// drawn again. A top card the deciding seat may look at (Vizier of the Menagerie) stays
    /// on top: they know it, and its place in the menu has to be the same in every play-out.
    pub(crate) fn reshuffle(&mut self, seed: u64, hide: Option<usize>) {
        self.rng = Rng::new(seed);
        let knows = hide.or(self.human.as_ref().map(|h| h.seat));
        for p in 0..self.players.len() {
            let mut lib = std::mem::take(&mut self.players[p].library);
            let top = if knows == Some(p) && self.sees_own_top(p) {
                lib.pop()
            } else {
                None
            };
            // (Hands are card indices into the player's own list, like the library.) Only
            // hands are re-dealt: other hidden cards (face-down exile, e.g. foretold) stay
            // where they are, so the play-outs still know those.
            let hidden = if hide.is_some_and(|seat| p != seat) {
                let hand = std::mem::take(&mut self.players[p].hand);
                let n = hand.len();
                lib.extend(hand);
                n
            } else {
                0
            };
            // (From a fixed order, so that the deal can't depend on the real one.)
            lib.sort_unstable();
            lib.shuffle(&mut self.rng);
            for _ in 0..hidden {
                if let Some(c) = lib.pop() {
                    self.players[p].hand.push(c);
                }
            }
            lib.extend(top);
            self.players[p].library = lib;
        }
    }

    /// May player `p` look at, or play, the top card of their library at any time (Vizier of
    /// the Menagerie, Ka-Zar, Zefram Cochrane)?
    fn sees_own_top(&self, p: usize) -> bool {
        self.controls_static(p, None, |t| {
            t.contains("look at the top card of your library any time")
                || t.contains("from the top of your library")
        })
    }

    pub(crate) fn link(&self) -> &HumanLink {
        self.human.as_ref().expect("a human seat")
    }

    fn set_phase(&self, s: &str) {
        if let Some(h) = &self.human {
            *h.phase.borrow_mut() = s.to_string();
        }
    }

    /// Asks the human and waits. `edits_ok`: sandbox edits and manual tapping may be applied
    /// at this question (the caller handles them).
    pub(crate) fn ask(&self, ask: Ask, edits_ok: bool) -> Answer {
        let h = self.link();
        h.io.send(FromEngine::Ask {
            ask: ask.clone(),
            view: Box::new(self.view()),
            edits_ok,
        });
        loop {
            match h.io.recv() {
                ToEngine::Dump => h.io.send(FromEngine::Dump {
                    text: self.dump(),
                    answers: h.transcript.borrow().clone(),
                }),
                ToEngine::Answer(a) => {
                    let side = matches!(
                        a,
                        Answer::Edit(_) | Answer::Tap { .. } | Answer::Filter { .. }
                    );
                    if side && !edits_ok {
                        continue;
                    }
                    h.transcript.borrow_mut().push(a.clone());
                    return a;
                }
            }
        }
    }

    /// Applies a sandbox edit or a mana tap given at a question. True if it was one.
    fn side_answer(&mut self, p: usize, a: &Answer) -> bool {
        match a {
            Answer::Tap { id, color } => {
                self.human_tap(p, *id, *color);
                true
            }
            Answer::Filter { id, colors } => {
                self.human_filter(p, *id, colors);
                true
            }
            Answer::Edit(e) => {
                self.apply_edit(e);
                true
            }
            _ => false,
        }
    }

    /// A stop for the human to look at the game.
    pub(crate) fn checkpoint(&mut self, prompt: String) {
        let Some(seat) = self.human.as_ref().map(|h| h.seat) else {
            return;
        };
        loop {
            let a = self.ask(
                Ask::Continue {
                    prompt: prompt.clone(),
                },
                true,
            );
            if !self.side_answer(seat, &a) {
                return;
            }
        }
    }

    // ------------------------------------------------------------ the view

    pub fn view(&self) -> GameView {
        let h = self.link();
        let log = self.log.as_deref().unwrap_or(&[]);
        let from = h.log_sent.get().min(log.len());
        h.log_sent.set(log.len());
        let mut v = self.table_view();
        v.new_log = log[from..].to_vec();
        v.sources = self
            .sources(h.seat)
            .into_iter()
            .filter(|s| s.0 < self.perms.len())
            .map(|s| SourceView {
                id: self.perms[s.0].id,
                name: self.perm_name(&self.perms[s.0]),
                colors: if s.1 == 0 { COLORLESS } else { s.1 },
                amount: s.2,
                filter: self.filter_of(s.0),
            })
            .collect();
        v
    }

    /// Shows the game as the latest log line left it to someone watching (`note`, before it
    /// adds the `next` one: by then what the line announced has happened).
    pub(super) fn show_step(&self, next: &str) {
        let Some(h) = self.human.as_ref().filter(|h| h.io.wants_steps()) else {
            return;
        };
        let Some(line) = self.log.as_ref().and_then(|l| l.last()) else {
            return;
        };
        h.io.send(FromEngine::Step {
            line: line.clone(),
            next: next.to_string(),
            view: Box::new(self.table_view()),
        });
    }

    /// The table as the person sees it (`view` adds the log and their mana sources).
    fn table_view(&self) -> GameView {
        let h = self.link();
        let seat = h.seat;
        let players = (0..self.players.len())
            .map(|p| {
                let pl = &self.players[p];
                let names = |v: &[u16]| -> Vec<String> {
                    v.iter()
                        .map(|&c| pl.cards[c as usize].name.clone())
                        .collect()
                };
                let show = p == seat || h.opts.show_bot_hands;
                PlayerView {
                    name: pl
                        .command
                        .iter()
                        .map(|&(c, _)| pl.cards[c as usize].name.clone())
                        .chain(
                            self.perms
                                .iter()
                                .filter(|x| x.owner as usize == p && x.commander > 0)
                                .map(|x| self.perm_name(x)),
                        )
                        .collect::<Vec<_>>()
                        .join(" + "),
                    life: pl.life,
                    poison: pl.poison,
                    alive: pl.alive,
                    hand: if show { names(&pl.hand) } else { Vec::new() },
                    hand_count: pl.hand.len(),
                    library: pl.library.len(),
                    graveyard: names(&pl.graveyard),
                    exile: names(&pl.exile),
                    command: pl
                        .command
                        .iter()
                        .map(|&(c, slot)| {
                            (
                                pl.cards[c as usize].name.clone(),
                                2 * pl.casts[(slot as usize).min(2)] as u32,
                            )
                        })
                        .collect(),
                    floating: pl.pool,
                    commander_damage: (0..self.players.len())
                        .flat_map(|o| {
                            pl.cmd_damage[o % 8]
                                .iter()
                                .filter(|&&d| d > 0)
                                .map(move |d| format!("{} from P{}", d, o))
                        })
                        .collect(),
                }
            })
            .collect();
        let perms = self
            .perms
            .iter()
            .map(|x| PermView {
                id: x.id,
                name: self.perm_name(x),
                owner: x.owner as usize,
                ctrl: x.ctrl as usize,
                p: x.p,
                t: x.t,
                creature: x.is_creature(),
                land: x.is(T_LAND),
                planeswalker: x.is(T_PLANESWALKER),
                tapped: x.tapped,
                sick: x.sick && x.is_creature() && !x.has(HASTE),
                counters: x.counters,
                other_counters: x.other_counters,
                loyalty: x.loyalty,
                damage: x.damage,
                attached: x.attached,
                attacking: x.attacking,
                blocking: x.blocking,
                attack_target: self
                    .ext
                    .attack_def
                    .iter()
                    .find(|a| a.0 == x.id)
                    .map(|a| a.1 as usize),
                blocks: self.ext.block_of.iter().find(|b| b.0 == x.id).map(|b| b.1),
                token: x.is_token(),
                commander: x.commander > 0,
                keywords: super::probe::kw_names(x.eff_kw),
            })
            .collect();
        GameView {
            round: self.round,
            active: self.active,
            seat,
            phase: h.phase.borrow().clone(),
            players,
            perms,
            pool: h.pool.get(),
            sources: Vec::new(),
            new_log: Vec::new(),
            stack: self
                .stack
                .iter()
                .map(|it| {
                    let (r, back, ability) = match &it.kind {
                        super::state::StackKind::Spell(sp) => {
                            ((sp.list as u8, sp.idx), sp.back, false)
                        }
                        // An ability of a token without a card (a Jace planeswalker token's
                        // "[-1]: Surveil 1"): named after the token.
                        super::state::StackKind::Ability(pe) if pe.card.1 == NO_CARD => {
                            let name = pe
                                .source
                                .and_then(|id| self.idx(id))
                                .map(|i| &self.perms[i])
                                .or(pe.snapshot.as_ref())
                                .map_or_else(|| "Token".to_string(), |x| self.perm_name(x));
                            return StackView {
                                ctrl: it.ctrl as usize,
                                name,
                                ability: true,
                            };
                        }
                        super::state::StackKind::Ability(pe) => (pe.card, pe.back, true),
                    };
                    let c = self.card(r);
                    let name = match (&c.back, back) {
                        (Some(b), true) => b.name.clone(),
                        _ => c.name.clone(),
                    };
                    StackView {
                        ctrl: it.ctrl as usize,
                        name,
                        ability,
                    }
                })
                .collect(),
        }
    }

    /// Everything about the game, for a bug report: every zone of every player and every
    /// permanent with all its fields.
    pub fn dump(&self) -> String {
        let mut s = String::new();
        s += &format!(
            "Round {}, active P{}, tick {}, in combat {}, pending triggers {}\n",
            self.round,
            self.active,
            self.tick,
            self.in_combat,
            self.pending.len()
        );
        if let Some(h) = &self.human {
            s += &format!(
                "Human seat P{} ({}), pool {}, options {:?}\n",
                h.seat,
                h.phase.borrow(),
                pool_str(&h.pool.get()),
                h.opts
            );
        }
        for (p, pl) in self.players.iter().enumerate() {
            let names = |v: &[u16]| -> String {
                v.iter()
                    .map(|&c| pl.cards[c as usize].name.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            };
            s += &format!(
                "\n== P{} life {} poison {} alive {} floating {} lands played {} mulligans {} \
                 casts {:?} cmd damage {:?}\n",
                p,
                pl.life,
                pl.poison,
                pl.alive,
                pl.pool,
                pl.lands_played,
                pl.mulligans,
                pl.casts,
                &pl.cmd_damage[..self.players.len().min(8)]
            );
            s += &format!("  hand: {}\n", names(&pl.hand));
            s += &format!(
                "  library ({}), top first: {}\n",
                pl.library.len(),
                pl.library
                    .iter()
                    .rev()
                    .map(|&c| pl.cards[c as usize].name.as_str())
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            s += &format!("  graveyard: {}\n", names(&pl.graveyard));
            s += &format!("  exile: {}\n", names(&pl.exile));
            s += &format!(
                "  command: {}\n",
                pl.command
                    .iter()
                    .map(|&(c, k)| format!("{} (slot {})", pl.cards[c as usize].name, k))
                    .collect::<Vec<_>>()
                    .join("; ")
            );
            s += &format!("  adventure: {}\n", names(&pl.adventure));
            s += &format!(
                "  playable from exile: {}\n",
                pl.playable
                    .iter()
                    .map(|x| self.card(x.card).name.clone())
                    .collect::<Vec<_>>()
                    .join("; ")
            );
        }
        s += "\n== Battlefield\n";
        for x in &self.perms {
            s += &format!("  {}\n    {:?}\n", self.perm_desc(x), x);
        }
        s
    }

    // ------------------------------------------------------------ mana

    /// The human's pool as payment sources (1 mana each), for `can_pay` and payment plans.
    pub(crate) fn pool_units(&self, p: usize) -> Vec<(usize, u8, u8, bool)> {
        match &self.human {
            Some(h) if h.seat == p => {
                let pool = h.pool.get();
                let mut out = Vec::new();
                for (c, &n) in pool.iter().enumerate() {
                    let mask = if c < 5 { 1 << c } else { COLORLESS };
                    for _ in 0..n {
                        out.push((POOL_SRC + out.len(), mask, 1, false));
                    }
                }
                out
            }
            _ => Vec::new(),
        }
    }

    /// Takes the pool mana a payment plan used (`pay_planned`).
    pub(crate) fn spend_pool_units(&mut self, p: usize, idxs: &[usize]) {
        let units = self.pool_units(p);
        let Some(h) = &self.human else { return };
        let mut pool = h.pool.get();
        for &i in idxs.iter().filter(|&&i| i >= POOL_SRC) {
            if let Some(u) = units.get(i - POOL_SRC) {
                let c = if u.1 == COLORLESS {
                    5
                } else {
                    u.1.trailing_zeros() as usize
                };
                pool[c] = pool[c].saturating_sub(1);
            }
        }
        h.pool.set(pool);
    }

    pub(crate) fn pool_get(&self) -> [u8; 6] {
        self.human.as_ref().map_or([0; 6], |h| h.pool.get())
    }

    fn pool_set(&self, pool: [u8; 6]) {
        if let Some(h) = &self.human {
            h.pool.set(pool);
        }
    }

    /// Mana empties from the human's pool at the end of a step or phase.
    pub(crate) fn empty_pool(&mut self) {
        let Some(h) = &self.human else { return };
        let pool = h.pool.get();
        let seat = h.seat;
        if pool.iter().any(|&n| n > 0) {
            h.pool.set([0; 6]);
            self.note(|| format!("P{} mana pool empties ({} unused)", seat, pool_str(&pool)));
        }
        self.players[seat].pool = 0;
    }

    /// Tap source `id` for mana of `color`.
    pub(super) fn human_tap(&mut self, p: usize, id: u32, color: u8) {
        let Some(i) = self.idx(id) else { return };
        let Some(s) = self.sources(p).into_iter().find(|s| s.0 == i) else {
            let n = self.id_desc(id);
            self.note(|| format!("  (can't tap {} for mana now)", n));
            return;
        };
        let mask = if s.1 == 0 { COLORLESS } else { s.1 };
        let bit = if color < 5 { 1 << color } else { COLORLESS };
        if mask & bit == 0 {
            let n = self.id_desc(id);
            self.note(|| {
                format!(
                    "  ({} can't make {{{}}})",
                    n,
                    POOL_NAMES[color.min(5) as usize]
                )
            });
            return;
        }
        let name = self.id_desc(id);
        // Ramos, Dragon Engine makes two of each colour, whichever one was asked for.
        let each = self.perms[i].card.is_some_and(|r| self.card(r).counter_mana.is_some());
        let mut made = [0u8; 6];
        if each && s.2 >= 5 {
            made[..5].fill(s.2 / 5);
        } else {
            made[color.min(5) as usize] = s.2;
        }
        self.mana_source_used(i);
        let mut pool = self.pool_get();
        for (have, more) in pool.iter_mut().zip(made) {
            *have = have.saturating_add(more);
        }
        self.pool_set(pool);
        self.note(|| {
            let mana: String = POOL_NAMES
                .iter()
                .zip(made)
                .flat_map(|(c, n)| std::iter::repeat_n(format!("{{{}}}", c), n as usize))
                .collect();
            format!("P{} taps {} for {}", p, name, mana)
        });
    }

    /// A source made its mana: tapped, sacrificed (Treasure) or its counters used (Ramos).
    fn mana_source_used(&mut self, i: usize) {
        let x = &self.perms[i];
        self.named_source(x.ctrl as usize, x.card, x.transformed);
        if let Some(to) = self.spent_for_mana(i) {
            self.leave_why = super::audit::LeaveWhy::ManaCost;
            self.leave(i, to, to == Zone::Graveyard);
        } else if let Some((need, ..)) = self.perms[i]
            .card
            .and_then(|r| self.card(r).counter_mana)
            .filter(|_| self.perms[i].fired & COUNTER_MANA_USED == 0)
            .filter(|(need, ..)| self.perms[i].counters >= *need)
        {
            self.perms[i].counters = stat_add(self.perms[i].counters, -(need as i32));
            self.perms[i].fired |= COUNTER_MANA_USED;
            self.recalc();
        } else {
            self.perms[i].tapped = true;
            self.mbc_tapped_for_mana(i);
        }
    }

    /// A filter: pays its cost from the pool, makes mana of the chosen colours.
    fn human_filter(&mut self, p: usize, id: u32, colors: &[u8]) {
        let Some(i) = self.idx(id) else { return };
        let Some((fee, made)) = self.filter_of(i) else {
            return;
        };
        let (pool, floating, rest) =
            cover(self.pool_get(), self.players[p].pool, &Mana::generic(fee));
        if rest.total() > 0 {
            self.note(|| format!("  (the filter costs {{{}}}: tap that much mana first)", fee));
            return;
        }
        self.pool_set(pool);
        self.players[p].pool = floating;
        let one = self.one_color_filter(i);
        self.perms[i].tapped = true;
        self.named_source(p, self.perms[i].card, self.perms[i].transformed);
        let mut pool = self.pool_get();
        for k in 0..made as usize {
            let c = colors
                .get(if one { 0 } else { k })
                .or(colors.first())
                .copied()
                .unwrap_or(5)
                .min(5);
            pool[c as usize] += 1;
        }
        self.pool_set(pool);
        let name = self.id_desc(id);
        let got = pool_str(&pool);
        self.note(|| format!("P{} uses {}'s filter: pool now {}", p, name, got));
    }

    /// Pays `cost` for the human: from the pool, asking for more mana when it's short.
    pub(crate) fn human_pay(&mut self, p: usize, cost: &Mana) -> bool {
        let mut auto = self.link().auto_pay.get() || self.link().opts.auto_mana;
        loop {
            let (pool, floating, rest) = cover(self.pool_get(), self.players[p].pool, cost);
            if rest.total() == 0 {
                self.pool_set(pool);
                self.players[p].pool = floating;
                return true;
            }
            if auto {
                // The pool first, the rest from untapped sources.
                let real = self.sources(p);
                if self.plan_from_sources(p, &rest, &real).is_none() {
                    return false;
                }
                self.pool_set(pool);
                self.players[p].pool = floating;
                return self.pay_planned(p, &rest);
            }
            let auto_ok = {
                let real = self.sources(p);
                self.plan_from_sources(p, &rest, &real).is_some()
            };
            let what = match self.ext.paying.get() {
                Purpose::Spell { card, .. } => format!("Pay for {}", self.card(card).name),
                Purpose::Ability { src } => format!("Pay for {}'s ability", self.id_desc(src)),
                _ => "Pay a cost".to_string(),
            };
            let a = self.ask(
                Ask::Pay {
                    prompt: what,
                    cost: mana_str(cost),
                    missing: mana_str(&rest),
                    auto_ok,
                },
                true,
            );
            match a {
                Answer::Auto | Answer::AutoTap(_) | Answer::Continue => auto = true,
                Answer::Cancel | Answer::Pass | Answer::Concede => return false,
                a => {
                    if !self.side_answer(p, &a) {
                        auto = true;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ mulligans

    pub(crate) fn human_mulligan(&mut self, p: usize) {
        self.set_phase("Mulligan");
        for attempt in 0..7u8 {
            if attempt > 0 {
                let hand = std::mem::take(&mut self.players[p].hand);
                self.players[p].library.extend(hand);
                let mut lib = std::mem::take(&mut self.players[p].library);
                lib.shuffle(&mut self.rng);
                self.players[p].library = lib;
            }
            for _ in 0..7 {
                if let Some(c) = self.players[p].library.pop() {
                    self.players[p].hand.push(c);
                }
            }
            self.players[p].mulligans = attempt;
            let hand: Vec<String> = self.players[p]
                .hand
                .iter()
                .map(|&c| self.players[p].cards[c as usize].name.clone())
                .collect();
            let suggest = ai::keepable(self, p, attempt) || attempt >= 2;
            let names = hand.join("; ");
            self.note(|| format!("P{} opening hand #{}: {}", p, attempt + 1, names));
            let keep = match self.ask(
                Ask::Mulligan {
                    hand,
                    mulligans: attempt,
                    suggest_keep: suggest,
                },
                false,
            ) {
                Answer::Yes(k) => k,
                _ => suggest,
            } || attempt == 6;
            // A review's fork at this hand reshuffles here, so a mulligan draws a fresh hand
            // (no-op otherwise: `fork` is unset outside reviews).
            self.fork_check(false);
            if !keep {
                self.note(|| format!("P{} mulligans", p));
                continue;
            }
            // One card to the bottom per mulligan after the free one (as the AI does).
            let bottom = (attempt.saturating_sub(1) as usize).min(self.players[p].hand.len());
            if bottom > 0 {
                let mut sug = Vec::new();
                let mut left: Vec<usize> = (0..self.players[p].hand.len()).collect();
                for _ in 0..bottom {
                    // The AI's worst cards.
                    if let Some(k) = left.iter().copied().min_by(|&a, &b| {
                        let pl = &self.players[p];
                        let va = ai::card_worth(self, p, &pl.cards[pl.hand[a] as usize]);
                        let vb = ai::card_worth(self, p, &pl.cards[pl.hand[b] as usize]);
                        va.partial_cmp(&vb).unwrap_or(std::cmp::Ordering::Equal)
                    }) {
                        sug.push(k);
                        left.retain(|&x| x != k);
                    }
                }
                let options = self.players[p]
                    .hand
                    .iter()
                    .map(|&c| self.players[p].cards[c as usize].name.clone())
                    .collect();
                let pick = match self.ask(
                    Ask::Pick {
                        prompt: format!("Put {} card(s) on the bottom of your library", bottom),
                        options,
                        min: bottom,
                        max: bottom,
                        suggested: sug.clone(),
                        perms: Vec::new(),
                    },
                    false,
                ) {
                    Answer::Pick(v) if v.len() == bottom => v,
                    _ => sug,
                };
                let mut pick = pick;
                pick.sort();
                pick.dedup();
                for &h in pick.iter().rev() {
                    if h < self.players[p].hand.len() {
                        let c = self.players[p].hand.remove(h);
                        let name = self.players[p].cards[c as usize].name.clone();
                        self.note(|| format!("P{} puts {} on the bottom", p, name));
                        self.players[p].library.insert(0, c);
                    }
                }
            }
            let kept = self.players[p].hand.len() as u8;
            if let Some(s) = self.stats.as_mut() {
                s.players[p].mulligans = attempt;
                s.players[p].kept = kept;
            }
            self.note(|| format!("P{} keeps {} cards after {} mulligan(s)", p, kept, attempt));
            return;
        }
    }

    /// The league's opening draw (`dig`) with the choices the player's.
    pub(crate) fn human_dig(&mut self, p: usize, rule: &crate::db::Dig) {
        self.set_phase("Opening hand");
        let names = |g: &Self| -> Vec<String> {
            let pl = &g.players[p];
            pl.hand.iter().map(|&c| pl.cards[c as usize].name.clone()).collect()
        };
        dig::draw_to(self, p, rule.draw);
        let options = names(self);
        let n = options.len();
        let min = n.saturating_sub(rule.hand as usize);
        self.note(|| format!("P{} opening hand, first {}: {}", p, n, options.join("; ")));
        if rule.draw > rule.hand {
            let suggested = dig::choose(self, p, rule);
            let ask = Ask::Pick {
                prompt: format!(
                    "Opening hand: put {} or more cards on the bottom of your library, then draw back up to {}",
                    min, rule.hand
                ),
                options,
                min,
                max: n,
                suggested: suggested.clone(),
                perms: Vec::new(),
            };
            let mut down = match self.ask(ask, false) {
                Answer::Pick(v) => v,
                _ => suggested.clone(),
            };
            down.sort();
            down.dedup();
            if down.len() < min || down.last().is_some_and(|&k| k >= n) {
                down = suggested;
            }
            // (As in `human_mulligan`: a review's fork draws other cards.)
            self.fork_check(false);
            dig::put_down(self, p, &down, rule);
        }
        dig::kept(self, p);
    }

    // ------------------------------------------------------------ actions

    fn act_option(
        &self,
        p: usize,
        label: String,
        cost: Option<Mana>,
        why: Purpose,
        card: Option<String>,
    ) -> ActOption {
        let cost = cost.unwrap_or_default();
        let (_, _, rest) = cover(self.pool_get(), self.players[p].pool, &cost);
        ActOption {
            label,
            cost: if cost.total() == 0 && !cost.x {
                String::new()
            } else {
                mana_str(&cost)
            },
            payable: rest.total() == 0,
            missing: if rest.total() == 0 {
                String::new()
            } else {
                mana_str(&rest)
            },
            auto_ok: self.can_pay_for(p, &cost, why),
            card,
            perm: None,
        }
    }

    /// The main phase menu's labels, in order.
    #[cfg(test)]
    pub(super) fn menu(&self, p: usize) -> Vec<String> {
        self.human_actions(p, true).into_iter().map(|a| a.0.label).collect()
    }

    /// Everything the human may do now: in a main phase (`main`) or at instant speed.
    pub(super) fn human_actions(&self, p: usize, main: bool) -> Vec<(ActOption, HAct)> {
        let mut out: Vec<(ActOption, HAct)> = Vec::new();
        let pl = &self.players[p];
        let instant_ok = |c: &SimCard, back: bool| {
            main || if back {
                c.back.as_ref().is_some_and(|b| b.types & T_INSTANT != 0)
            } else {
                c.is(T_INSTANT) || ai::has_flash(self, p, c)
            }
        };
        // Lands.
        if main && pl.lands_played < self.land_drops(p) {
            for (h, &idx) in pl.hand.iter().enumerate() {
                let c = &pl.cards[idx as usize];
                if c.is(T_LAND) {
                    let label = format!("Play land: {}", c.name);
                    out.push((
                        ActOption {
                            label,
                            payable: true,
                            auto_ok: true,
                            card: Some(c.name.clone()),
                            ..Default::default()
                        },
                        HAct::Land(h),
                    ));
                }
            }
            if let Some(k) = ai::other_zone_land(self, p) {
                out.push((
                    ActOption {
                        label: "Play a land from another zone (graveyard, library top or exile)"
                            .into(),
                        payable: true,
                        auto_ok: true,
                        ..Default::default()
                    },
                    HAct::LandFrom(k),
                ));
            }
        }
        // Spells.
        let cast =
            |out: &mut Vec<(ActOption, HAct)>, src: Src, idx: u16, back: bool, from: &str| {
                let list = self.spell_list(p, src);
                let c = &self.players[list].cards[idx as usize];
                if !instant_ok(c, back) {
                    return;
                }
                let name = if back {
                    c.back
                        .as_ref()
                        .map(|b| format!("{} (other face)", b.name))
                        .unwrap_or_else(|| c.name.clone())
                } else {
                    c.name.clone()
                };
                let why = Purpose::Spell {
                    card: (list as u8, idx),
                    from_hand: matches!(src, Src::Hand(_)),
                };
                let mut variants = vec![(
                    CastOpts {
                        back,
                        ..Default::default()
                    },
                    String::new(),
                )];
                if !back {
                    let base = CastOpts::default();
                    if c.kicker.is_some() {
                        variants.push((
                            CastOpts {
                                kicker: true,
                                ..base
                            },
                            " kicked".into(),
                        ));
                    }
                    if c.overload.is_some() {
                        variants.push((
                            CastOpts {
                                overload: true,
                                ..base
                            },
                            " with overload".into(),
                        ));
                    }
                    if c.sneak.is_some() {
                        variants.push((
                            CastOpts {
                                sneak: true,
                                ..base
                            },
                            " with sneak".into(),
                        ));
                    }
                    // (Only when enough power is there to tap; without it the spell is cast
                    // the plain way.)
                    if c.teamwork.is_some_and(|n| !ai::teamwork_tappers(self, p, n as i16).is_empty()) {
                        variants.push((
                            CastOpts {
                                teamwork: true,
                                ..base
                            },
                            " with teamwork".into(),
                        ));
                    }
                    if c.gift {
                        variants.push((
                            CastOpts { gift: true, ..base },
                            " promising the gift".into(),
                        ));
                    }
                    if c.offspring.is_some() {
                        variants.push((
                            CastOpts {
                                offspring: true,
                                ..base
                            },
                            " with offspring".into(),
                        ));
                    }
                    let given = matches!(src, Src::Exile(k) if self.players[p].playable[k].free);
                    if self.smiles(p, src) && !given {
                        variants.push((CastOpts { full_cost: true, ..base }, " for its mana cost".into()));
                    }
                    // (Only when something can be tapped to help.)
                    let helped = CastOpts { convoke: true, ..base };
                    if (c.convoke || self.improvises(p, c))
                        && self.cast_cost(p, src, helped).map(|m| m.total())
                            != self.cast_cost(p, src, base).map(|m| m.total())
                    {
                        let how = if c.convoke { " with convoke" } else { " with improvise" };
                        variants.push((helped, how.into()));
                    }
                }
                for (opts, how) in variants {
                    let Some(cost) = self.cast_cost(p, src, opts) else {
                        continue;
                    };
                    // The X is chosen when it's cast: list the cost without it.
                    let shown = if c.cost.x && !back {
                        Mana {
                            x: true,
                            ..self
                                .cast_cost(p, src, CastOpts { x: Some(0), ..opts })
                                .unwrap_or(cost)
                        }
                    } else {
                        cost
                    };
                    let o = self.act_option(
                        p,
                        format!("Cast {}{}{}", name, how, from),
                        Some(shown),
                        why,
                        Some(c.name.clone()),
                    );
                    if o.payable || o.auto_ok {
                        out.push((o, HAct::Cast(src, opts)));
                    }
                }
            };
        for (h, &idx) in pl.hand.iter().enumerate() {
            let c = &pl.cards[idx as usize];
            if !c.is(T_LAND) {
                cast(&mut out, Src::Hand(h), idx, false, "");
            }
            if c.back_castable() {
                cast(&mut out, Src::Hand(h), idx, true, "");
            }
        }
        // Vizier of the Menagerie, Zefram Cochrane: the top card of the library.
        if let Some((idx, false)) = self.spell_card(p, Src::Top, CastOpts::default()) {
            cast(&mut out, Src::Top, idx, false, " from the top of your library");
        }
        for (k, &(idx, _)) in pl.command.iter().enumerate() {
            cast(
                &mut out,
                Src::Command(k),
                idx,
                false,
                " from the command zone",
            );
            if pl.cards[idx as usize].back_castable() {
                cast(&mut out, Src::Command(k), idx, true, " from the command zone");
            }
        }
        for (k, &idx) in pl.adventure.iter().enumerate() {
            cast(
                &mut out,
                Src::Adventure(k),
                idx,
                false,
                " from its adventure",
            );
        }
        for (k, x) in pl.playable.iter().enumerate() {
            let c = self.card(x.card);
            if !c.is(T_LAND) {
                cast(&mut out, Src::Exile(k), x.card.1, false, " from exile");
                if x.card.0 as usize == p && c.back_castable() {
                    cast(&mut out, Src::Exile(k), x.card.1, true, " from exile");
                }
            }
        }
        for (k, &idx) in pl.graveyard.iter().enumerate() {
            let c = &pl.cards[idx as usize];
            if c.grave_back() {
                cast(&mut out, Src::Graveyard(k), idx, true, " from your graveyard");
            }
            if pl.recast.contains(&idx)
                || c.flashback.is_some()
                || self.graveyard_type_free(p, c).is_some()
            {
                cast(
                    &mut out,
                    Src::Graveyard(k),
                    idx,
                    false,
                    " from your graveyard",
                );
            } else if self.beam_cost(p, c).is_some() {
                cast(
                    &mut out,
                    Src::Graveyard(k),
                    idx,
                    false,
                    " from your graveyard (beam me up: return a creature you control to its owner's hand)",
                );
            }
        }
        for x in self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == p && x.prepared)
        {
            if let Some(r) = x.card {
                cast(&mut out, Src::Prepared(x.id), r.1, true, " (prepared)");
            }
        }
        // Yuriko, Blade of the Mighty: nothing but mana abilities during combat.
        let locked = self.combat_lock();
        // (Q, Stacking the Deck.)
        for (k, &r) in self.ext.later.copied_from_exile.iter().enumerate() {
            if self.can_copy_exiled(p, k) {
                let name = self.card(r).name.clone();
                let label = format!("{name} (exiled): exile a card from your hand to copy it");
                out.push((self.act_option(p, label, None, Purpose::Any, Some(name)), HAct::CopyExiled(k)));
            }
        }
        // Abilities of cards in hand and graveyard, cycling.
        for (h, &idx) in pl.hand.iter().enumerate() {
            if locked {
                break;
            }
            let c = &pl.cards[idx as usize];
            for (k, ab) in c.abilities.iter().enumerate() {
                if let Some(cost) = self.hand_activation_cost(p, h, k) {
                    let o = self.act_option(
                        p,
                        format!("{} (from hand): {}", c.name, short(&ab.text)),
                        Some(cost),
                        Purpose::Any,
                        Some(c.name.clone()),
                    );
                    if o.payable || o.auto_ok {
                        out.push((o, HAct::ActivateHand(h, k)));
                    }
                }
            }
            if let Some((n, _)) = &c.cycling {
                let cost = c.cycling_mana.unwrap_or(Mana::generic(*n as u32));
                let o = self.act_option(
                    p,
                    format!("Cycle {}", c.name),
                    Some(cost),
                    Purpose::Any,
                    Some(c.name.clone()),
                );
                if o.payable || o.auto_ok {
                    out.push((o, HAct::Cycle(h)));
                }
            }
        }
        for (gk, &idx) in pl.graveyard.iter().enumerate() {
            if locked {
                break;
            }
            let c = &pl.cards[idx as usize];
            for (k, ab) in c.abilities.iter().enumerate() {
                if let Some(cost) = self.graveyard_activation_cost(p, gk, k) {
                    let o = self.act_option(
                        p,
                        format!("{} (from graveyard): {}", c.name, short(&ab.text)),
                        Some(cost),
                        Purpose::Any,
                        Some(c.name.clone()),
                    );
                    if o.payable || o.auto_ok {
                        out.push((o, HAct::ActivateGy(gk, k)));
                    }
                }
            }
        }
        // Abilities of permanents, equip, crew.
        for (i, x) in self.perms.iter().enumerate() {
            if x.ctrl as usize != p && !self.open_to_all(x) {
                continue;
            }
            let name = self.perm_name(x);
            if self.ext.later.on && x.ctrl as usize == p {
                if main && !locked && !self.ext.mbc.saddled.contains(&x.id) && !self.saddlers(p, x.id).is_empty() {
                    out.push((
                        ActOption {
                            label: format!("Saddle {} (taps creatures with power 2)", name),
                            payable: true,
                            auto_ok: true,
                            perm: Some(x.id),
                            ..Default::default()
                        },
                        HAct::Saddle(x.id),
                    ));
                }
                if let Some(cost) = self.turn_up_cost(p, i) {
                    let real = x.own_card().map(|r| self.card(r).name.clone());
                    let label = format!("Turn {} face up", real.clone().unwrap_or_default());
                    let mut o = self.act_option(p, label, Some(cost), Purpose::Any, real);
                    o.perm = Some(x.id);
                    if o.payable || o.auto_ok {
                        out.push((o, HAct::TurnUp(x.id)));
                    }
                }
            }
            // Jace's Machinations: this turn, a Jace's loyalty abilities at instant speed.
            let jace_now = self.players[p].px.jace_instant == self.ext.turn_no
                && x.is(T_PLANESWALKER)
                && x.subtypes.iter().any(|s| s == "jace");
            for (k, a) in self.activatable(x) {
                let sorcery_speed = match &a.trig {
                    Trig::Activated { sorcery, .. } => *sorcery,
                    // A loyalty ability a non-planeswalker grants (Sanctum Lurker) is the
                    // planeswalkers' own: listed on each of them below.
                    Trig::Loyalty(_) if !x.is(T_PLANESWALKER) => continue,
                    Trig::Loyalty(_) => !jace_now,
                    Trig::PowerUp(_) => true,
                    _ => continue,
                };
                if ai::mana_only(a) || sorcery_speed && !main {
                    continue;
                }
                let Some(cost) = self.activation_cost(p, i, k) else {
                    continue;
                };
                let mut o = self.act_option(
                    p,
                    format!("{}: {}", name, short(&a.text)),
                    Some(cost),
                    Purpose::Ability { src: x.id },
                    x.card.map(|r| self.card(r).name.clone()),
                );
                o.perm = Some(x.id);
                if o.payable || o.auto_ok {
                    out.push((o, HAct::Activate(x.id, k)));
                }
            }
            // Loyalty abilities other permanents grant this planeswalker ('Planeswalkers you
            // control have "[+2]: ..."'): its own, at sorcery speed (or Jace's Machinations'),
            // once per turn with the rest of its loyalty abilities.
            if main || jace_now {
                for (gid, j) in self.granted_loyalty(x) {
                    let Some(gi) = self.idx(gid) else { continue };
                    let Some(a) = self.abilities_of(&self.perms[gi]).get(j) else { continue };
                    let Trig::Loyalty(n) = a.trig else { continue };
                    if !self.can_host(p, i, n) {
                        continue;
                    }
                    let Some(cost) = self.activation_cost(p, gi, j) else {
                        continue;
                    };
                    let mut o = self.act_option(
                        p,
                        format!("{}: {}", name, short(&a.text)),
                        Some(cost),
                        Purpose::Ability { src: x.id },
                        x.card.map(|r| self.card(r).name.clone()),
                    );
                    o.perm = Some(x.id);
                    if o.payable || o.auto_ok {
                        out.push((o, HAct::ActivateVia(gid, j, x.id)));
                    }
                }
            }
            if main && x.is(T_EQUIPMENT) {
                for y in self
                    .perms
                    .iter()
                    .filter(|y| y.ctrl as usize == p && y.is_creature())
                {
                    if x.attached == Some(y.id) {
                        continue;
                    }
                    if let Some((cost, _life)) = self.equip_cost(p, x.id, y.id) {
                        let mut o = self.act_option(
                            p,
                            format!("Equip {} to {}", name, self.perm_name(y)),
                            Some(cost),
                            Purpose::Ability { src: x.id },
                            x.card.map(|r| self.card(r).name.clone()),
                        );
                        o.perm = Some(x.id);
                        if o.payable || o.auto_ok {
                            out.push((o, HAct::Equip(x.id, y.id)));
                        }
                    }
                }
            }
            if !locked && !x.crewed && x.card.is_some_and(|r| self.card(r).crew.is_some()) {
                let need = x.card.and_then(|r| self.card(r).crew).unwrap_or(2) as i16;
                if !ai::crew_tappers(self, p, need, x.id).is_empty() {
                    out.push((
                        ActOption {
                            label: format!("Crew {} (taps creatures with power {})", name, need),
                            payable: true,
                            auto_ok: true,
                            perm: Some(x.id),
                            ..Default::default()
                        },
                        HAct::Crew(x.id),
                    ));
                }
            }
        }
        out
    }

    /// The human may cast the copy in place `k` of their playable cards (`Game::cast_copy_of`).
    pub(crate) fn human_cast_copy(&mut self, p: usize, k: usize) {
        let mut ways = self.human_actions(p, true);
        ways.retain(|w| matches!(w.1, HAct::Cast(Src::Exile(j), _) if j == k));
        let labels = || ways.iter().map(|w| format!("{} {}", w.0.label.replace(" from exile", " (a copy)"), w.0.cost)).collect();
        let bot = (!ways.is_empty()).then_some(0);
        if let Some(n) = self.h_choose(p, "Cast the copy?", labels, bot, true) {
            let auto = self.link().opts.auto_mana;
            self.human_do(p, ways[n].1, auto);
        }
    }

    /// Does what the human chose; `auto`: costs paid from untapped sources.
    fn human_do(&mut self, p: usize, act: HAct, auto: bool) -> bool {
        self.link().auto_pay.set(auto);
        let ok = match act {
            HAct::Cast(src, mut opts) => {
                let x_spell = self
                    .spell_card(p, src, opts)
                    .map(|(idx, back)| {
                        !back
                            && self.players[self.spell_list(p, src)].cards[idx as usize]
                                .cost
                                .x
                    })
                    .unwrap_or(false);
                if x_spell && opts.x.is_none() {
                    let base = self
                        .cast_cost(p, src, CastOpts { x: Some(0), ..opts })
                        .map_or(0, |m| m.total());
                    let have = {
                        let (pool, fl, _) = (self.pool_get(), self.players[p].pool, ());
                        let pool_n: u32 = pool.iter().map(|&n| n as u32).sum::<u32>() + fl as u32;
                        if auto || self.link().opts.auto_mana {
                            self.mana_available(p)
                        } else {
                            pool_n.max(self.mana_available(p))
                        }
                    };
                    let max = have.saturating_sub(base) as i32;
                    let suggested = self
                        .cast_plan(p, src, opts)
                        .and_then(|(_, x, _)| x)
                        .unwrap_or(0)
                        .min(max);
                    let n = match self.ask(
                        Ask::Number {
                            prompt: "Choose X".into(),
                            min: 0,
                            max: max.max(0),
                            suggested,
                        },
                        false,
                    ) {
                        Answer::Num(n) => n.clamp(0, max.max(0)),
                        _ => suggested,
                    };
                    opts.x = Some(n as u16);
                }
                self.ask_sacrifice_or_pay(p, src, opts);
                let ok = self.cast(p, src, opts);
                self.link().sac_pref.set(None);
                ok
            }
            act => self.do_act(p, act),
        };
        self.link().auto_pay.set(false);
        self.run_pending();
        self.sba();
        if !ok {
            self.note(|| "  (that couldn't be done: not paid, or no longer legal)".into());
        }
        ok
    }

    /// Carries out one of `human_actions` as a bot would: with no person at the table every
    /// choice on the way is the bot's.
    fn do_act(&mut self, p: usize, act: HAct) -> bool {
        match act {
            HAct::Land(h) => {
                self.play_land(p, h);
                true
            }
            HAct::LandFrom(k) => {
                self.play_land_from(p, k);
                true
            }
            HAct::Cast(src, opts) => self.cast(p, src, opts),
            HAct::Activate(id, k) => self.activate(p, id, k),
            HAct::ActivateVia(id, k, host) => self.activate_via(p, id, k, Some(host)),
            HAct::ActivateGy(gk, k) => self.activate_from_graveyard(p, gk, k),
            HAct::ActivateHand(h, k) => self.activate_from_hand(p, h, k),
            HAct::CopyExiled(k) => self.copy_exiled(p, k),
            HAct::Equip(e, t) => self.equip(p, e, t),
            HAct::Cycle(h) => self.cycle(p, h),
            HAct::Crew(v) => self.crew(p, v),
            HAct::Saddle(id) => self.saddle(p, id),
            HAct::TurnUp(id) => self.turn_up(p, id),
        }
    }

    /// Does `act` on a copy that plays on without its person (the play hint). False if it
    /// couldn't be done.
    pub(super) fn try_act(&mut self, p: usize, act: HAct) -> bool {
        let ok = self.do_act(p, act);
        self.run_pending();
        self.sba();
        ok
    }

    /// "As an additional cost to cast this spell, sacrifice a creature or pay {3}{B}": when
    /// the player at the table could do either, they say which before the spell is cast
    /// (the plan is fixed, and the mana paid, before the sacrifice is asked for).
    fn ask_sacrifice_or_pay(&mut self, p: usize, src: Src, opts: CastOpts) {
        let Some((idx, back)) = self.spell_card(p, src, opts) else {
            return;
        };
        let list = self.spell_list(p, src);
        let c = &self.players[list].cards[idx as usize];
        let extra = if back {
            c.back.as_ref().and_then(|b| b.extra_cost.as_ref())
        } else {
            c.extra_cost.as_ref()
        };
        let Some(ExtraCost::SacrificeOrPay(t, m)) = extra else {
            return;
        };
        if ai::sac_for_cost(self, p, *t).is_none() {
            return;
        }
        let bot_sacrifices = matches!(
            self.cast_plan(p, src, opts),
            Some((_, _, Some(ExtraPay::Sacrifice(_))))
        );
        // Could the mana be paid as well?
        let card = (list, idx);
        self.link().sac_pref.set(Some((card, false)));
        let why = Purpose::Spell {
            card: (list as u8, idx),
            from_hand: matches!(src, Src::Hand(_)),
        };
        let with_mana = self
            .cast_cost(p, src, opts)
            .map(|cost| self.act_option(p, String::new(), Some(cost), why, None))
            .is_some_and(|o| o.payable || o.auto_ok);
        self.link().sac_pref.set(None);
        if !with_mana {
            return;
        }
        let prompt = format!(
            "{}: sacrifice a permanent rather than pay {}?",
            c.name,
            mana_str(m)
        );
        let sac = self.h_yes(p, &prompt, bot_sacrifices);
        self.link().sac_pref.set(Some((card, sac)));
    }

    /// "Counter target spell unless its controller pays {N}" (P`o`'s `counter` against
    /// `caster`'s `spell`): a bot pays whenever it can; a person at the table who can pay
    /// says whether they do. True if it was paid.
    pub(crate) fn pay_soft_counter(
        &mut self,
        caster: usize,
        o: usize,
        counter: &str,
        spell: &str,
        n: u32,
    ) -> bool {
        // (A person who can't afford it isn't asked for the mana.)
        let short = self.is_human(caster) && self.mana_available(caster) < n;
        let pays = !self.is_human(caster)
            || short
            || self.h_yes(
                caster,
                &format!(
                    "P{}'s {} counters {} unless you pay {{{}}}. Pay?",
                    o, counter, spell, n
                ),
                true,
            );
        let paid = pays && !short && self.pay(caster, &Mana::generic(n));
        self.note(|| {
            format!(
                "  P{} {} {{{}}}",
                caster,
                if paid {
                    "pays"
                } else if pays {
                    "can't pay"
                } else {
                    "doesn't pay"
                },
                n
            )
        });
        paid
    }

    /// "Sacrifice an artifact or discard a (nonland) card" as a cost: the bot's way (`how`,
    /// `Game::sac_or_discard`), or what the player at the table gives up.
    pub(crate) fn h_sac_or_discard(
        &self,
        p: usize,
        src_id: u32,
        types: u16,
        nonland: bool,
        how: Option<Result<usize, usize>>,
    ) -> Option<Result<usize, usize>> {
        if !self.is_human(p) || how.is_none() {
            return how;
        }
        let pl = &self.players[p];
        let mut ways: Vec<Result<usize, usize>> = Vec::new();
        let mut options = Vec::new();
        for (i, x) in self.perms.iter().enumerate() {
            if x.ctrl as usize == p
                && x.id != src_id
                && x.fits_types(types)
            {
                ways.push(Ok(i));
                options.push((format!("Sacrifice {}", self.perm_desc(x)), Some(x.id)));
            }
        }
        for h in 0..pl.hand.len() {
            let c = &pl.cards[pl.hand[h] as usize];
            if !nonland || !c.is(T_LAND) {
                ways.push(Err(h));
                options.push((format!("Discard {}", c.name), None));
            }
        }
        let bot = how.and_then(|w| ways.iter().position(|x| *x == w));
        match self.h_choose_of(p, "Pay the cost how?", || options, bot, false) {
            Some(k) => ways.get(k).copied().or(how),
            None => how,
        }
    }

    /// Teamwork ("tap any number of creatures you control with total power N or more"):
    /// the creatures the bot would tap, or the ones the player at the table taps.
    pub(crate) fn h_teamwork(&self, p: usize, n: i16, helpers: Vec<u32>) -> Vec<u32> {
        if !self.is_human(p) || helpers.is_empty() {
            return helpers;
        }
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                x.ctrl as usize == p && x.is_creature() && !x.tapped
            })
            .collect();
        let bot: Vec<usize> = helpers.iter().filter_map(|&id| self.idx(id)).collect();
        let picks = self.h_pick_n(
            p,
            &cands,
            &format!("Teamwork: tap which creatures? (total power {} or more)", n),
            &bot,
            1,
            cands.len(),
        );
        let total: i16 = picks.iter().map(|&i| self.perms[i].p.max(0)).sum();
        if total < n {
            return helpers;
        }
        picks.into_iter().map(|i| self.perms[i].id).collect()
    }

    /// "Look at the top N cards of your library. Put one of them into your hand and the
    /// rest on the bottom" for the player at the table (`ai::dig` for a bot): they pick
    /// among the cards that fit (none of them, when the card says "you may").
    pub(crate) fn h_dig(&mut self, p: usize, n: usize, lands_ok: bool, r: &Restr, may: bool) {
        let n = n.min(self.players[p].library.len());
        if n == 0 {
            return;
        }
        let len = self.players[p].library.len();
        let top: Vec<u16> = self.players[p].library.drain(len - n..).collect();
        let d = self.dyn_values(r, None, p, None);
        let fit: Vec<usize> = (0..top.len())
            .filter(|&k| Game::card_ok(r, &self.players[p].cards[top[k] as usize], &d))
            .collect();
        let worth = |k: usize| {
            let c = &self.players[p].cards[top[k] as usize];
            if c.is(T_LAND) && !lands_ok {
                -1.0
            } else {
                ai::card_worth(self, p, c)
            }
        };
        let best = fit
            .iter()
            .copied()
            .max_by(|&a, &b| worth(a).partial_cmp(&worth(b)).unwrap());
        let pick = self
            .h_choose(
                p,
                if may {
                    "Put which of these cards into your hand? (or none)"
                } else {
                    "Put which of these cards into your hand?"
                },
                || {
                    fit.iter()
                        .map(|&k| self.players[p].cards[top[k] as usize].name.clone())
                        .collect()
                },
                best.and_then(|b| fit.iter().position(|&k| k == b)),
                may,
            )
            .and_then(|k| fit.get(k).copied());
        for (i, c) in top.into_iter().enumerate() {
            if Some(i) == pick {
                self.players[p].hand.push(c);
            } else {
                self.players[p].library.insert(0, c);
            }
        }
    }

    /// Combat damage of the attacker `x` (power `power`) among its `blockers` (board
    /// indices, in the bot's order), one amount each: the player at the table divides it
    /// (CR 510.1c). With trample what isn't assigned goes on to the defender, once every
    /// blocker has lethal damage (`lethal`, one each: `combat::assign_lethal`, so 1 with
    /// deathtouch and less for damage already marked or assigned, CR 702.19b, 702.2c); the
    /// excess may stay on the blockers instead. Without trample, or short of lethal on any
    /// blocker, the last blocker takes what is left.
    pub(crate) fn h_combat_damage(
        &self,
        x: &Perm,
        blockers: &[usize],
        lethal: &[i16],
        power: i16,
    ) -> Vec<i16> {
        let trample = x.has(TRAMPLE);
        let mut left = power;
        let mut all_lethal = true;
        let mut out: Vec<i16> = Vec::new();
        for (k, &bi) in blockers.iter().enumerate() {
            let b = &self.perms[bi];
            let lethal = lethal[k];
            let last = k + 1 == blockers.len();
            let give = if left <= 0 {
                0
            } else if last && (!trample || !all_lethal) {
                left
            } else {
                let bot = left.min(lethal);
                match self.ask(
                    Ask::Number {
                        prompt: format!(
                            "{}: combat damage to {} ({} left to assign, {} is lethal{})",
                            self.perm_name(x),
                            self.perm_desc(b),
                            left,
                            lethal,
                            if last { "; the rest tramples over" } else { "" }
                        ),
                        min: 0,
                        max: left as i32,
                        suggested: bot as i32,
                    },
                    false,
                ) {
                    Answer::Num(n) => n.clamp(0, left as i32) as i16,
                    _ => bot,
                }
            };
            if give < lethal {
                all_lethal = false;
            }
            out.push(give);
            left -= give;
        }
        // Trample without lethal damage on every blocker: nothing goes through.
        if trample && !all_lethal && left > 0 {
            if let Some(g) = out.last_mut() {
                *g += left;
            }
        }
        out
    }

    /// How the player at the table said they pay a "sacrifice or pay" cost
    /// (`ask_sacrifice_or_pay`); the engine's plan `how` otherwise.
    pub(crate) fn h_extra_pref(
        &self,
        p: usize,
        card: (usize, u16),
        e: &ExtraCost,
        how: ExtraPay,
    ) -> ExtraPay {
        let Some(h) = self.human.as_ref().filter(|h| h.seat == p) else {
            return how;
        };
        match (e, h.sac_pref.get()) {
            (ExtraCost::SacrificeOrPay(t, m), Some((c, sac))) if c == card => {
                match ai::sac_for_cost(self, p, *t) {
                    Some(i) if sac => ExtraPay::Sacrifice(self.perms[i].id),
                    _ => ExtraPay::Mana(*m),
                }
            }
            _ => how,
        }
    }

    /// The human's main phase (`post`: after combat).
    pub(crate) fn human_main(&mut self, p: usize, post: bool) {
        // (A copy taken now plays the phase as a bot: from its start.)
        self.ext.at.new_main();
        let phase = if post { "Main phase 2" } else { "Main phase 1" };
        self.set_phase(phase);
        for _ in 0..500 {
            if !self.players[p].alive || self.alive_count() <= 1 {
                break;
            }
            self.fork_check(true);
            let acts = self.human_actions(p, true);
            let a = self.ask(
                Ask::Act {
                    phase: phase.into(),
                    actions: acts.iter().map(|a| a.0.clone()).collect(),
                    window: false,
                    suggested: None,
                },
                true,
            );
            match a {
                Answer::Pass | Answer::Continue | Answer::Cancel => break,
                Answer::Auto => {
                    self.note(|| format!("(P{} lets the bot play the rest of this phase)", p));
                    ai::main_phase(self, p, post);
                    break;
                }
                Answer::Concede => {
                    self.concede(p);
                    break;
                }
                Answer::Pick(v) => {
                    if let Some(&(_, act)) = v.first().and_then(|&i| acts.get(i)) {
                        self.human_do(p, act, false);
                    }
                }
                Answer::AutoTap(i) => {
                    if let Some(&(_, act)) = acts.get(i) {
                        self.human_do(p, act, true);
                    }
                }
                a => {
                    self.side_answer(p, &a);
                }
            }
        }
        self.ext.reserve.set(0);
        self.ext.follow.set(Mana::default());
        self.empty_pool();
    }

    /// An instant-speed window for the human (`what`: "end of P2's turn"). `bot` is what the
    /// AI would do in this window, for "let the bot decide".
    pub(crate) fn human_window(&mut self, p: usize, what: &str, bot: impl FnOnce(&mut Game<'a>)) {
        self.fork_check(false);
        self.set_phase(what);
        let mut bot = Some(bot);
        for _ in 0..200 {
            if !self.players[p].alive || self.alive_count() <= 1 {
                break;
            }
            let mut acts = self.human_actions(p, false);
            let pool_empty = self.pool_get().iter().all(|&n| n == 0);
            if acts.is_empty() && pool_empty && !self.link().opts.stop_every_window {
                break;
            }
            // (A new deal can change what the top of the library allows.)
            if self.fork_check(true) {
                acts = self.human_actions(p, false);
            }
            let a = self.ask(
                Ask::Act {
                    phase: what.into(),
                    actions: acts.iter().map(|a| a.0.clone()).collect(),
                    window: true,
                    suggested: None,
                },
                true,
            );
            match a {
                Answer::Pass | Answer::Continue | Answer::Cancel => break,
                Answer::Auto => {
                    if let Some(f) = bot.take() {
                        f(self);
                    }
                    break;
                }
                Answer::Concede => {
                    self.concede(p);
                    break;
                }
                Answer::Pick(v) => {
                    if let Some(&(_, act)) = v.first().and_then(|&i| acts.get(i)) {
                        self.human_do(p, act, false);
                    }
                }
                Answer::AutoTap(i) => {
                    if let Some(&(_, act)) = acts.get(i) {
                        self.human_do(p, act, true);
                    }
                }
                a => {
                    self.side_answer(p, &a);
                }
            }
        }
        self.empty_pool();
    }

    fn concede(&mut self, p: usize) {
        self.note(|| format!("P{} concedes", p));
        self.players[p].alive = false;
        self.players[p].life = 0;
    }

    // ------------------------------------------------------------ combat

    pub(crate) fn human_attacks(&mut self, a: usize) -> Vec<(u32, Def)> {
        self.set_phase("Declare attackers");
        let cands: Vec<(u32, String)> = (0..self.perms.len())
            .filter(|&i| {
                self.perms[i].ctrl as usize == a
                    && self.perms[i].is_creature()
                    && self.can_attack(i)
            })
            .map(|i| {
                let must = if self.must_attack(i) {
                    " (must attack)"
                } else {
                    ""
                };
                (
                    self.perms[i].id,
                    format!("{}{}", self.perm_desc(&self.perms[i]), must),
                )
            })
            .collect();
        if cands.is_empty() {
            return Vec::new();
        }
        self.fork_check(true);
        let mut defs: Vec<Def> = Vec::new();
        let mut labels = Vec::new();
        for o in self.opponents(a) {
            defs.push(Def::Player(o));
            labels.push(format!(
                "P{} {} ({} life)",
                o,
                self.commander_label(o),
                self.players[o].life
            ));
            for x in self
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == o && x.is(T_PLANESWALKER))
            {
                defs.push(Def::Walker(x.id));
                labels.push(format!("planeswalker {}", self.perm_desc(x)));
            }
        }
        let walkers: Vec<Option<u32>> = defs
            .iter()
            .map(|d| match *d {
                Def::Walker(id) => Some(id),
                Def::Player(_) => None,
            })
            .collect();
        let own = ai::declare_attacks(self, a);
        let ai_pick = ai::attack::choose(self, a, own);
        let suggested: Vec<(u32, usize)> = ai_pick
            .iter()
            .filter_map(|(id, d)| defs.iter().position(|x| x == d).map(|k| (*id, k)))
            .collect();
        // "Attacks each combat if able" (and goaded creatures): these attack whatever the
        // player declares - where the player sends them, or where the bot would if left out.
        // (The bot's declaration leaves one home only when it isn't able: an attack tax.)
        let forced: Vec<(u32, Def)> = ai_pick
            .iter()
            .filter(|(id, _)| self.idx(*id).is_some_and(|i| self.must_attack(i)))
            .copied()
            .collect();
        let with_forced = |mut v: Vec<(u32, Def)>| {
            for f in &forced {
                if !v.iter().any(|x| x.0 == f.0) {
                    v.push(*f);
                }
            }
            v
        };
        loop {
            match self.ask(
                Ask::Attack {
                    attackers: cands.clone(),
                    defenders: labels.clone(),
                    suggested: suggested.clone(),
                    walkers: walkers.clone(),
                },
                true,
            ) {
                Answer::Attacks(v) => {
                    return with_forced(
                        v.into_iter()
                            .filter(|(id, _)| cands.iter().any(|c| c.0 == *id))
                            .filter_map(|(id, k)| defs.get(k).map(|&d| (id, d)))
                            .collect(),
                    );
                }
                Answer::Auto => return ai_pick,
                Answer::Pass | Answer::Cancel | Answer::Continue => return with_forced(Vec::new()),
                x => {
                    if !self.side_answer(a, &x) {
                        return Vec::new();
                    }
                }
            }
        }
    }

    fn commander_label(&self, p: usize) -> String {
        let pl = &self.players[p];
        pl.cards
            .iter()
            .enumerate()
            .find(|(k, _)| {
                pl.command.iter().any(|&(c, _)| c as usize == *k)
                    || self.perms.iter().any(|x| {
                        x.commander > 0
                            && x.owner as usize == p
                            && x.card == Some((p as u8, *k as u16))
                    })
            })
            .map(|(_, c)| c.name.clone())
            .unwrap_or_default()
    }

    pub(crate) fn human_blocks(&mut self, d: usize, attacks: &[Attack]) -> Vec<(u32, u32)> {
        self.set_phase("Declare blockers");
        let atts: Vec<(u32, String)> = attacks
            .iter()
            .filter_map(|at| {
                self.idx(at.attacker)
                    .map(|i| (at.attacker, self.perm_desc(&self.perms[i])))
            })
            .collect();
        let blockers: Vec<(u32, String, Vec<u32>)> = (0..self.perms.len())
            .filter(|&b| self.perms[b].ctrl as usize == d && self.perms[b].is_creature())
            .filter_map(|b| {
                let can: Vec<u32> = attacks
                    .iter()
                    .filter(|at| {
                        self.idx(at.attacker)
                            .is_some_and(|ai_| self.can_block(b, ai_))
                    })
                    .map(|at| at.attacker)
                    .collect();
                (!can.is_empty()).then(|| (b, can))
            })
            // A creature that can block more than one attacker (CR 509.1a) is listed once
            // for each block it may make.
            .flat_map(|(b, can)| {
                let n = self.max_blocks(b).min(can.len());
                let (id, desc) = (self.perms[b].id, self.perm_desc(&self.perms[b]));
                (0..n).map(move |k| {
                    let desc = if k == 0 {
                        desc.clone()
                    } else {
                        format!("{} (block {})", desc, k + 1)
                    };
                    (id, desc, can.clone())
                })
            })
            .collect();
        if blockers.is_empty() || atts.is_empty() {
            return Vec::new();
        }
        self.fork_check(true);
        let own = ai::declare_blocks(self, d, attacks);
        let ai_pick = ai::block::choose(self, d, attacks, own);
        loop {
            match self.ask(
                Ask::Block {
                    attackers: atts.clone(),
                    blockers: blockers.clone(),
                    suggested: ai_pick.clone(),
                },
                true,
            ) {
                Answer::Blocks(v) => return v,
                Answer::Auto => return ai_pick,
                Answer::Pass | Answer::Cancel | Answer::Continue => return Vec::new(),
                x => {
                    if !self.side_answer(d, &x) {
                        return Vec::new();
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ choices while resolving

    pub(crate) fn source_label(&self, ctx: &Ctx) -> String {
        ctx.card
            .map(|c| c.name.clone())
            .or_else(|| ctx.src.map(|id| self.id_desc(id)))
            .unwrap_or_else(|| "An ability".into())
    }

    /// May none be chosen for the target asked for now ("up to one", "any number of")?
    pub(crate) fn may_skip_target(&self, ctx: &Ctx) -> bool {
        !self.ext.needs_target && (ctx.text.contains("up to") || ctx.text.contains("any number of"))
    }

    /// Targets among `cands` (permanent indices): the AI's pick, or the human's, who may
    /// also name one of `more` (`Game::other_legal_targets`).
    pub(crate) fn h_targets(
        &self,
        ctx: &Ctx,
        cands: &[usize],
        more: &[usize],
        n: usize,
        harmful: bool,
    ) -> Vec<usize> {
        let up_to = self.may_skip_target(ctx);
        // `exp::WARD_WORTH`: an "up to" target the bot may skip isn't worth every ward.
        let worth;
        let cands = if harmful
            && up_to
            && !self.is_human(ctx.ctrl)
            && ai::exp_on(self, ctx.ctrl, ai::exp::WARD_WORTH)
        {
            worth = ai::ward_worth(self, ctx.ctrl, cands);
            &worth[..]
        } else {
            cands
        };
        let mut ai_pick = if harmful {
            ai::choose_victims(self, ctx.ctrl, cands, n)
        } else {
            ai::choose_friends(self, ctx.ctrl, cands, n)
        };
        // Step S3a: a triggered ability's target that isn't "up to" must be chosen when one
        // is legal (CR 603.3d), even one the bot would rather not hit: an opponent's
        // permanent first (the most valuable when harmful), then its own (the least
        // valuable). Only as its targets are announced (`GameExtra::forced_pick`); spells
        // and activated abilities stay the bot's choice, and the old resolution-time choice
        // is left as it was until S3b.
        if self.ext.forced_pick && !up_to && ai_pick.len() < n.min(cands.len()) {
            let mut rest: Vec<(bool, f32, usize)> = cands
                .iter()
                .filter(|i| !ai_pick.contains(i))
                .map(|&i| {
                    let mine = self.perms[i].ctrl as usize == ctx.ctrl;
                    let v = ai::perm_value(self, i);
                    // Harmful: theirs before ours; helpful: ours before theirs. The
                    // preferred side by most value, the other by least.
                    let first = mine != harmful;
                    (first, if first { -v } else { v }, i)
                })
                .collect();
            rest.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.total_cmp(&b.1)));
            let want = n.min(cands.len()) - ai_pick.len();
            ai_pick.extend(rest.into_iter().take(want).map(|x| x.2));
        }
        if !self.is_human(ctx.ctrl) || cands.is_empty() && more.is_empty() {
            return ai_pick;
        }
        // ("You may" with nothing the bots would aim at: it can be left alone.)
        let up_to = up_to || cands.is_empty() && ctx.text.contains("you may");
        let cands = &[cands, more].concat()[..];
        let max = n.min(cands.len());
        // "Tap one or two target creatures" (Gaze in Wonder): at least one.
        let min = if up_to {
            0
        } else if ctx.text.contains("one or two target") {
            max.min(1)
        } else {
            max
        };
        let options: Vec<String> = cands
            .iter()
            .map(|&i| self.perm_desc(&self.perms[i]))
            .collect();
        let suggested: Vec<usize> = ai_pick
            .iter()
            .filter_map(|i| cands.iter().position(|c| c == i))
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: format!(
                    "{}: \"{}\" - choose {}{} target(s)",
                    self.source_label(ctx),
                    short(ctx.text),
                    if up_to { "up to " } else { "" },
                    max
                ),
                options,
                min,
                max,
                suggested,
                perms: self.option_perms(cands),
            },
            false,
        ) {
            Answer::Pick(v) => {
                let mut v: Vec<usize> = v.into_iter().filter(|&k| k < cands.len()).collect();
                v.dedup();
                v.truncate(max);
                if v.len() < min {
                    return ai_pick;
                }
                v.into_iter().map(|k| cands[k]).collect()
            }
            _ => ai_pick,
        }
    }

    /// Which unblocked attacker returns to hand for a sneak cost (CR 702.190a): the
    /// player's choice for the human seat, the bot's rule (`ai::sneak_returns`) otherwise.
    pub(crate) fn h_sneak_returns(&self, p: usize) -> Option<(u32, Def)> {
        let ai_pick = ai::sneak_returns(self, p);
        if !self.is_human(p) {
            return ai_pick;
        }
        let cands: Vec<(u32, Def)> = self
            .ext
            .unblocked
            .iter()
            .copied()
            .filter(|&(id, _)| self.idx(id).is_some_and(|i| self.perms[i].ctrl as usize == p))
            .collect();
        if cands.len() <= 1 {
            return ai_pick;
        }
        let options: Vec<String> = cands
            .iter()
            .map(|&(id, _)| self.id_desc(id))
            .collect();
        let suggested: Vec<usize> = ai_pick
            .iter()
            .filter_map(|x| cands.iter().position(|c| c.0 == x.0))
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: "Sneak: return an unblocked attacker to your hand".into(),
                options,
                min: 1,
                max: 1,
                suggested,
                perms: cands.iter().map(|&(id, _)| Some(id)).collect(),
            },
            false,
        ) {
            Answer::Pick(v) => v.first().and_then(|&k| cands.get(k).copied()).or(ai_pick),
            _ => ai_pick,
        }
    }

    /// Which creature returns to its owner's hand for a beam me up cost.
    pub(crate) fn h_beam_returns(&self, p: usize, given: bool) -> Option<usize> {
        let ai_pick = ai::beam_returns(self, p, given);
        let cands = self.beamable(p, given);
        self.h_pick(
            p,
            &cands,
            "Beam me up: return which creature to its owner's hand?",
            ai_pick,
            false,
        )
    }

    /// Where damage goes ("deals 3 damage to any target").
    pub(crate) fn h_damage_target(
        &self,
        ctx: &Ctx,
        to: &Target,
        n: i32,
        taken: &[ai::Hit],
    ) -> ai::Hit {
        // ("Up to one target": none is a choice, CR 601.2c.)
        let optional = self.ext.announcing && self.may_skip_target(ctx);
        let mut ai_pick = ai::damage_target(self, ctx, to, n);
        // A triggered ability's target that isn't "up to" must be chosen when one is legal
        // (CR 603.3d), even if the damage does nothing useful (`h_targets`).
        if ai_pick == ai::Hit::None && self.ext.forced_pick && !optional {
            ai_pick = ai::least_bad_damage_target(self, ctx, to, n);
        }
        if !self.is_human(ctx.ctrl) {
            return ai_pick;
        }
        let mut hits: Vec<ai::Hit> = Vec::new();
        let mut options = Vec::new();
        if to.kind.takes_both() || to.kind == Kind::Player {
            for o in self.opponents(ctx.ctrl) {
                // (Not one with hexproof, CR 702.11c, or one an earlier part already targets.)
                if self.player_hexproof(o) || taken.contains(&ai::Hit::Player(o)) {
                    continue;
                }
                hits.push(ai::Hit::Player(o));
                options.push(format!("P{} ({} life)", o, self.players[o].life));
            }
        }
        let t1 = Target { count: 1, ..*to };
        // (Theirs first; "target creature" may be one of ours too.)
        let mut all = self.candidates(ctx, &t1, true);
        all.extend(self.other_legal_targets(ctx, &t1, &all));
        for i in all {
            hits.push(ai::Hit::Perm(self.perms[i].id));
            options.push(self.perm_desc(&self.perms[i]));
        }
        if to.kind.takes_both() && !taken.contains(&ai::Hit::Player(ctx.ctrl)) {
            hits.push(ai::Hit::Player(ctx.ctrl));
            options.push(format!("You ({} life)", self.players[ctx.ctrl].life));
        }
        if hits.is_empty() {
            return ai_pick;
        }
        let suggested: Vec<usize> = hits
            .iter()
            .position(|h| *h == ai_pick)
            .into_iter()
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: format!(
                    "{}: {} damage - choose the target",
                    self.source_label(ctx),
                    n
                ),
                options,
                min: !optional as usize,
                max: 1,
                suggested,
                perms: hits
                    .iter()
                    .map(|h| match h {
                        ai::Hit::Perm(id) => Some(*id),
                        _ => None,
                    })
                    .collect(),
            },
            false,
        ) {
            Answer::Pick(v) if v.is_empty() && optional => ai::Hit::None,
            Answer::Pick(v) => v
                .first()
                .and_then(|&k| hits.get(k).copied())
                .unwrap_or(ai_pick),
            _ => ai_pick,
        }
    }

    /// Any number of these permanents: the bot's choice, or what a person picks.
    pub(crate) fn h_pick_many(
        &self,
        me: usize,
        cands: &[usize],
        prompt: &str,
        ai_picks: &[usize],
    ) -> Vec<usize> {
        if !self.is_human(me) || cands.is_empty() {
            return ai_picks.to_vec();
        }
        let options: Vec<String> = cands
            .iter()
            .map(|&i| self.perm_desc(&self.perms[i]))
            .collect();
        let suggested: Vec<usize> = ai_picks
            .iter()
            .filter_map(|i| cands.iter().position(|c| c == i))
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: prompt.to_string(),
                options,
                min: 0,
                max: cands.len(),
                suggested,
                perms: self.option_perms(cands),
            },
            false,
        ) {
            Answer::Pick(v) => v.iter().filter_map(|&k| cands.get(k).copied()).collect(),
            _ => ai_picks.to_vec(),
        }
    }

    /// "As ~ enters, choose a color": the bot's colour, or the one a person picks.
    pub(crate) fn h_choose_color(&self, me: usize, c: &SimCard) -> u8 {
        let ai_pick = self.color_for(me, c);
        if !self.is_human(me) {
            return ai_pick;
        }
        let options: Vec<String> = ["White", "Blue", "Black", "Red", "Green"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let suggested = vec![ai_pick.trailing_zeros() as usize % 5];
        match self.ask(
            Ask::Pick {
                prompt: format!("{}: choose a color", c.name),
                options,
                min: 1,
                max: 1,
                suggested,
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v.first().map_or(ai_pick, |&k| 1u8 << (k % 5)),
            _ => ai_pick,
        }
    }

    /// "Target opponent" / "choose an opponent".
    /// `target`: the opponent is targeted, so one with hexproof can't be named (the bots
    /// never name one either way).
    pub(crate) fn h_choose_opponent(&self, me: usize, n: i32, target: bool) -> Option<usize> {
        let ai_pick = ai::choose_opponent(self, me, n);
        if !self.is_human(me) {
            return ai_pick;
        }
        let mut opps = self.opponents(me);
        if target {
            opps.retain(|&o| !self.player_hexproof(o));
        }
        if opps.len() <= 1 {
            return ai_pick;
        }
        let options = opps
            .iter()
            .map(|&o| {
                format!(
                    "P{} {} ({} life)",
                    o,
                    self.commander_label(o),
                    self.players[o].life
                )
            })
            .collect();
        let suggested = ai_pick
            .and_then(|o| opps.iter().position(|&x| x == o))
            .into_iter()
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: "Choose an opponent".into(),
                options,
                min: 1,
                max: 1,
                suggested,
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v.first().and_then(|&k| opps.get(k).copied()).or(ai_pick),
            _ => ai_pick,
        }
    }

    /// An opponent the bots pick by a rule of their own (`ai_pick`): the player at the table
    /// names one (`target`: not one with hexproof).
    pub(crate) fn h_opponent_or(
        &self,
        me: usize,
        ai_pick: Option<usize>,
        prompt: &str,
        target: bool,
    ) -> Option<usize> {
        if !self.is_human(me) {
            return ai_pick;
        }
        let mut opps = self.opponents(me);
        if target {
            opps.retain(|&o| !self.player_hexproof(o));
        }
        if opps.len() <= 1 {
            return ai_pick;
        }
        self.h_choose(
            me,
            prompt,
            || {
                opps.iter()
                    .map(|&o| {
                        format!(
                            "P{} {} ({} life)",
                            o,
                            self.commander_label(o),
                            self.players[o].life
                        )
                    })
                    .collect()
            },
            ai_pick.and_then(|o| opps.iter().position(|&x| x == o)),
            false,
        )
        .and_then(|k| opps.get(k).copied())
        .or(ai_pick)
    }

    /// Thanos: odd (true) or even.
    pub(crate) fn h_parity(&self, me: usize, src: Option<u32>) -> (bool, f32) {
        let ai_pick = ai::best_parity(self, me, src);
        if !self.is_human(me) {
            return ai_pick;
        }
        let count = |odd: bool| -> String {
            let mut mine = 0;
            let mut theirs = 0;
            for x in self
                .perms
                .iter()
                .filter(|x| x.is_creature() && Some(x.id) != src && !x.has(INDESTRUCTIBLE))
            {
                if (ai::perm_mv(self, x) % 2 == 1) == odd {
                    if x.ctrl as usize == me {
                        mine += 1;
                    } else {
                        theirs += 1;
                    }
                }
            }
            format!("{} of theirs, {} of yours", theirs, mine)
        };
        match self.ask(
            Ask::Pick {
                prompt: "Choose odd or even: destroy each other creature with mana value of that \
                         quality"
                    .into(),
                options: vec![
                    format!("Odd ({})", count(true)),
                    format!("Even ({})", count(false)),
                ],
                min: 1,
                max: 1,
                suggested: vec![if ai_pick.0 { 0 } else { 1 }],
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) if v.first() == Some(&0) => (true, ai_pick.1),
            Answer::Pick(v) if v.first() == Some(&1) => (false, ai_pick.1),
            _ => ai_pick,
        }
    }

    /// "You may ...".
    pub(crate) fn h_may(&self, ctx: &Ctx, ab: &SimAbility) -> bool {
        let ai_pick = ai::wants_optional(self, ctx, ab);
        if !self.is_human(ctx.ctrl) {
            return ai_pick;
        }
        // "You may put a Hero creature card ... onto the battlefield. If you don't, draw a
        // card" (Origin of the Avengers): the card pick asks it, and declining it draws.
        if ab.text.contains("from your hand onto the battlefield. if you don't, draw") {
            return true;
        }
        // "Mill two cards. You may put a permanent card from among them into your hand. You
        // gain 2 life" (Rapid Rescue): the ability happens, and what is optional is asked as
        // it comes up.
        if !super::compile::may_comes_first(&ab.text) {
            return true;
        }
        match self.ask(
            Ask::YesNo {
                prompt: format!(
                    "{}: \"{}\" - do it?",
                    self.source_label(ctx),
                    short(&ab.text)
                ),
                suggested: ai_pick,
            },
            false,
        ) {
            Answer::Yes(b) => b,
            _ => ai_pick,
        }
    }

    /// The optional last effect of an ability that has already done the rest
    /// (`compile::optional_last_effect`).
    pub(crate) fn h_may_finish(&self, ctx: &Ctx, ab: &SimAbility) -> bool {
        let part = ab.text.find("you may ").map_or(ab.text.as_str(), |k| &ab.text[k..]);
        let prompt = format!("{}: \"{}\" - do it?", self.source_label(ctx), short(part));
        self.h_yes(ctx.ctrl, &prompt, true)
    }

    /// "You may pay ...".
    pub(crate) fn h_pay_ok(&self, ctx: &Ctx, ab: &SimAbility, pc: &PayCost) -> bool {
        let ai_pick = ai::wants_to_pay(self, ctx, ab, pc);
        if !self.is_human(ctx.ctrl) {
            return ai_pick;
        }
        // A mana cost the player can't pay now (Lich's Relic blinked at the end step with no
        // mana open): the question says so, instead of a bare "pay the cost?" whose yes
        // ends in nothing (no targets offered).
        let short_of = match &pc.cost {
            ResCost::Mana(m) if !m.x && !self.can_pay(ctx.ctrl, m) => Some(mana_str(m)),
            _ => None,
        };
        // ("Draw two cards. Then you may exile ~ ...": the part that is optional.)
        let part = match ab.text.find("you may ") {
            Some(k) if !super::compile::may_comes_first(&ab.text) => &ab.text[k..],
            _ => ab.text.as_str(),
        };
        match self.ask(
            Ask::YesNo {
                prompt: match &short_of {
                    Some(cost) => format!(
                        "{}: \"{}\" - you can't pay {} now (not enough untapped mana), so this \
                         does nothing. Try to pay anyway?",
                        self.source_label(ctx),
                        short(part),
                        cost
                    ),
                    None => format!(
                        "{}: \"{}\" - pay the cost?",
                        self.source_label(ctx),
                        short(part)
                    ),
                },
                suggested: ai_pick,
            },
            false,
        ) {
            Answer::Yes(b) => b,
            _ => ai_pick,
        }
    }

    /// "Each player may discard their hand and draw seven cards": does `p` do it?
    pub(crate) fn h_wheels(&self, p: usize, caster: usize) -> bool {
        let ai_pick = ai::wheels(self, p, caster);
        if !self.is_human(p) {
            return ai_pick;
        }
        match self.ask(
            Ask::YesNo {
                prompt: "Discard your hand and draw seven cards?".into(),
                suggested: ai_pick,
            },
            false,
        ) {
            Answer::Yes(b) => b,
            _ => ai_pick,
        }
    }

    /// "You may pay any amount of life" (Necrodominance): how much.
    pub(crate) fn h_life_amount(&self, p: usize) -> i32 {
        let ai_pick = ai::life_amount(self, p);
        if !self.is_human(p) {
            return ai_pick;
        }
        let max = (self.players[p].life - 1).max(0);
        match self.ask(
            Ask::Number {
                prompt: "Pay how much life (draw that many cards)?".into(),
                min: 0,
                max,
                suggested: ai_pick.min(max),
            },
            false,
        ) {
            Answer::Num(n) => n.clamp(0, max),
            _ => ai_pick.min(max),
        }
    }

    /// Modes of a modal ability.
    pub(crate) fn h_modes(&self, ctx: &Ctx, ab: &SimAbility, used: u32) -> Vec<usize> {
        let ai_pick = ai::choose_modes(self, ctx, ab, used);
        if !self.is_human(ctx.ctrl) || ab.mode_texts.is_empty() {
            return ai_pick;
        }
        let t = ab.text.to_lowercase();
        let all = ab.mode_texts.len();
        let one_only = ai::has_empty_hand_modes(ab) && !self.players[ctx.ctrl].hand.is_empty();
        let (min, max) = if one_only {
            (1, 1)
        } else if t.contains("one or more") || t.contains("any number") {
            (1, all)
        } else if t.contains("one or both") {
            (1, 2.min(all))
        } else if t.contains("choose up to x") {
            (
                0,
                (ctx.x.or(self.cur_x).unwrap_or(1).max(0) as usize).min(all),
            )
        } else if t.contains("up to two") {
            (0, 2.min(all))
        } else if t.contains("up to three") {
            (0, 3.min(all))
        } else if t.contains("choose two") {
            (2.min(all), 2.min(all))
        } else if t.contains("choose three") {
            (3.min(all), 3.min(all))
        } else {
            (1, 1)
        }
        .clone();
        // Bound by what the AI's reading allows too (teamwork/both modes, "hasn't been chosen").
        let max = max.max(ai_pick.len()).min(all);
        // A mode with no legal target can't be chosen (CR 700.2a).
        let groups = ab.mode_groups();
        let legal: Vec<bool> = (0..all)
            .map(|m| {
                groups.get(m).is_none_or(|r| {
                    let (text, _) = ab.mode_text(m);
                    self.effects_targets_exist(ctx.ctrl, ctx.card, ctx.src, ab, text, &ab.effects[r.clone()])
                })
            })
            .collect();
        let options: Vec<String> = (0..all)
            .map(|m| {
                let s = super::resolve::mode_names(ab, &[m]);
                if used & (1 << m) != 0 {
                    format!("{} (already chosen)", s)
                } else if !legal[m] {
                    format!("{} (no legal target)", s)
                } else {
                    s
                }
            })
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: format!("{}: choose the mode(s)", self.source_label(ctx)),
                options,
                min: min.min(max),
                max,
                suggested: ai_pick.clone(),
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => {
                let v: Vec<usize> = v
                    .into_iter()
                    .filter(|&m| m < all && used & (1 << m) == 0 && legal[m])
                    .collect();
                if v.is_empty() && min > 0 { ai_pick } else { v }
            }
            _ => ai_pick,
        }
    }

    /// "Discard a card", with what makes you: the hand limit, or the card that is acting
    /// (the spell being cast, for a cost).
    fn discard_prompt(&self, p: usize) -> String {
        match self.cause {
            Cause::Rule("hand size") => format!(
                "Discard a card (your turn is over: down to {} cards)",
                self.max_hand_size(p)
            ),
            Cause::Card(r, _) if r.1 != super::NO_CARD => {
                format!("{}: discard a card", self.card(r).name)
            }
            _ => "Discard a card".into(),
        }
    }

    /// A card to discard (hand slot).
    pub(crate) fn h_discard(&self, p: usize) -> Option<usize> {
        let ai_pick = ai::discard_choice(self, p);
        if !self.is_human(p) || self.players[p].hand.is_empty() {
            return ai_pick;
        }
        let pl = &self.players[p];
        let options = pl
            .hand
            .iter()
            .map(|&c| pl.cards[c as usize].name.clone())
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: self.discard_prompt(p),
                options,
                min: 1,
                max: 1,
                suggested: ai_pick.into_iter().collect(),
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v
                .first()
                .copied()
                .filter(|&h| h < pl.hand.len())
                .or(ai_pick),
            _ => ai_pick,
        }
    }

    /// One of the hand slots `cands` of player `p` (or none): the bot's pick, or the
    /// player's own at the table.
    pub(crate) fn h_hand_card(
        &self,
        p: usize,
        cands: &[usize],
        prompt: &str,
        ai_pick: Option<usize>,
    ) -> Option<usize> {
        if !self.is_human(p) || cands.is_empty() {
            return ai_pick;
        }
        let pl = &self.players[p];
        let options = cands
            .iter()
            .map(|&h| pl.cards[pl.hand[h] as usize].name.clone())
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: prompt.into(),
                options,
                min: 0,
                max: 1,
                suggested: ai_pick
                    .and_then(|h| cands.iter().position(|&c| c == h))
                    .into_iter()
                    .collect(),
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v.first().and_then(|&k| cands.get(k).copied()),
            _ => ai_pick,
        }
    }

    /// Between `min` and `max` of the hand slots `cands` of player `p`: the bot's picks, or
    /// the player's own at the table.
    pub(crate) fn h_hand_cards(
        &self,
        p: usize,
        cands: &[usize],
        prompt: &str,
        ai_picks: &[usize],
        min: usize,
        max: usize,
    ) -> Vec<usize> {
        if !self.is_human(p) || cands.is_empty() {
            return ai_picks.to_vec();
        }
        let pl = &self.players[p];
        let max = max.min(cands.len());
        let min = min.min(max);
        let options = cands
            .iter()
            .map(|&h| pl.cards[pl.hand[h] as usize].name.clone())
            .collect();
        let suggested = ai_picks
            .iter()
            .filter_map(|h| cands.iter().position(|c| c == h))
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: prompt.into(),
                options,
                min,
                max,
                suggested,
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => {
                let mut out: Vec<usize> = Vec::new();
                for h in v.iter().filter_map(|&k| cands.get(k).copied()) {
                    if !out.contains(&h) && out.len() < max {
                        out.push(h);
                    }
                }
                if out.len() < min {
                    return ai_picks.to_vec();
                }
                out
            }
            _ => ai_picks.to_vec(),
        }
    }

    /// A permanent player `o` sacrifices (it must meet `r`).
    pub(crate) fn h_sacrifice(&self, o: usize, types: u16, r: &Restr) -> Option<usize> {
        let ai_pick = ai::sacrifice_choice_r(self, o, types, r);
        if !self.is_human(o) {
            return ai_pick;
        }
        let d = self.dyn_values(r, None, o, None);
        let mut cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                self.perms[i].ctrl as usize == o
                    && self.perms[i].fits_types(types)
                    && self.perm_ok(r, &self.perms[i], &d)
            })
            .collect();
        self.keep_greatest(r, &mut cands);
        self.pick_perm(&cands, "Sacrifice a permanent", ai_pick, false)
    }

    /// What to sacrifice for a cost paid as an ability resolves (None: don't).
    pub(crate) fn h_fodder(&self, p: usize, types: u16, src_id: u32) -> Option<usize> {
        let ai_pick = ai::fodder(self, p, types, src_id);
        if !self.is_human(p) {
            return ai_pick;
        }
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                x.ctrl as usize == p
                    && x.id != src_id
                    && x.fits_types(types)
            })
            .collect();
        self.pick_perm(
            &cands,
            "Sacrifice a permanent to pay the cost (or none)",
            ai_pick,
            true,
        )
    }

    /// Which permanent a flicker ("exile ... you control, then return it") takes. The player
    /// at the table picks among everything legal, or nothing when the text says "up to one".
    pub(crate) fn h_blink(
        &self,
        me: usize,
        src: Option<u32>,
        types: u16,
        now: bool,
        optional: bool,
        skip: &[u32],
        any_owner: bool,
    ) -> Option<usize> {
        let ai_pick = ai::blink_pick(self, me, src, types, now, skip);
        if !self.is_human(me) {
            return ai_pick;
        }
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                (x.ctrl as usize == me || any_owner && x.tok == Tok::None && x.card.is_some())
                    && Some(x.id) != src
                    && !skip.contains(&x.id)
                    && (x.commander == 0 || now && x.owner as usize == me)
                    && (x.is(types) || types & T_CREATURE != 0 && x.is_creature())
                    // ("Nonland": a basic land's other bits don't make it one.)
                    && (types & T_LAND != 0 || !x.is(T_LAND))
            })
            .collect();
        if cands.is_empty() {
            return None;
        }
        self.pick_perm(
            &cands,
            if optional {
                "Exile and return which permanent? (or none)"
            } else {
                "Exile and return which permanent?"
            },
            ai_pick,
            optional,
        )
    }

    /// A choice among permanents (`cands`, board indices) that the bots make by rule: the
    /// player at the table is asked, with the bot's pick suggested.
    pub(crate) fn h_pick(
        &self,
        me: usize,
        cands: &[usize],
        prompt: &str,
        ai_pick: Option<usize>,
        optional: bool,
    ) -> Option<usize> {
        if !self.is_human(me) || cands.is_empty() {
            return ai_pick;
        }
        self.pick_perm(cands, prompt, ai_pick, optional)
    }

    /// Between `min` and `max` of these permanents (`cands`, board indices): the bot's
    /// choice, or what the player at the table picks.
    pub(crate) fn h_pick_n(
        &self,
        me: usize,
        cands: &[usize],
        prompt: &str,
        ai_picks: &[usize],
        min: usize,
        max: usize,
    ) -> Vec<usize> {
        if !self.is_human(me) || cands.is_empty() {
            return ai_picks.to_vec();
        }
        let max = max.min(cands.len());
        let min = min.min(max);
        let options: Vec<String> = cands
            .iter()
            .map(|&i| self.perm_desc(&self.perms[i]))
            .collect();
        let suggested: Vec<usize> = ai_picks
            .iter()
            .filter_map(|i| cands.iter().position(|c| c == i))
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: prompt.to_string(),
                options,
                min,
                max,
                suggested,
                perms: self.option_perms(cands),
            },
            false,
        ) {
            Answer::Pick(v) => {
                let mut out: Vec<usize> = Vec::new();
                for i in v.iter().filter_map(|&k| cands.get(k).copied()) {
                    if !out.contains(&i) && out.len() < max {
                        out.push(i);
                    }
                }
                if out.len() < min {
                    return ai_picks.to_vec();
                }
                out
            }
            _ => ai_picks.to_vec(),
        }
    }

    /// A choice among named options that the bots make by rule (`ai_pick`, an index into
    /// the options): the player at the table is asked, with the bot's pick suggested.
    /// `optional`: choosing nothing is allowed.
    pub(crate) fn h_choose(
        &self,
        me: usize,
        prompt: &str,
        options: impl FnOnce() -> Vec<String>,
        ai_pick: Option<usize>,
        optional: bool,
    ) -> Option<usize> {
        let options = || options().into_iter().map(|o| (o, None)).collect();
        self.h_choose_of(me, prompt, options, ai_pick, optional)
    }

    /// `h_choose` where some options are permanents: each with its permanent's id
    /// (`Ask::Pick::perms`).
    pub(crate) fn h_choose_of(
        &self,
        me: usize,
        prompt: &str,
        options: impl FnOnce() -> Vec<(String, Option<u32>)>,
        ai_pick: Option<usize>,
        optional: bool,
    ) -> Option<usize> {
        if !self.is_human(me) {
            return ai_pick;
        }
        let (options, mut perms): (Vec<String>, Vec<Option<u32>>) = options().into_iter().unzip();
        if perms.iter().all(|x| x.is_none()) {
            perms.clear();
        }
        if options.is_empty() {
            return ai_pick;
        }
        let n = options.len();
        match self.ask(
            Ask::Pick {
                prompt: prompt.into(),
                options,
                min: if optional { 0 } else { 1 },
                max: 1,
                suggested: ai_pick.into_iter().collect(),
                perms,
            },
            false,
        ) {
            Answer::Pick(v) => match v.first() {
                Some(&k) if k < n => Some(k),
                None if optional => None,
                _ => ai_pick,
            },
            _ => ai_pick,
        }
    }

    /// Between `min` and `max` of these named options, for the player at the table (the
    /// bot's picks `ai_picks`, indices into the options, when they answer otherwise).
    pub(crate) fn h_choose_n(
        &self,
        me: usize,
        prompt: &str,
        options: Vec<String>,
        ai_picks: &[usize],
        min: usize,
        max: usize,
    ) -> Vec<usize> {
        if !self.is_human(me) || options.is_empty() {
            return ai_picks.to_vec();
        }
        let n = options.len();
        let max = max.min(n);
        let min = min.min(max);
        match self.ask(
            Ask::Pick {
                prompt: prompt.into(),
                options,
                min,
                max,
                suggested: ai_picks.to_vec(),
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => {
                let mut out: Vec<usize> = Vec::new();
                for k in v {
                    if k < n && !out.contains(&k) && out.len() < max {
                        out.push(k);
                    }
                }
                if out.len() < min {
                    return ai_picks.to_vec();
                }
                out
            }
            _ => ai_picks.to_vec(),
        }
    }

    /// One of the cards `cands` (slots of that pile) in player `owner`'s hand, graveyard or
    /// library, chosen by player `me`: the bot's pick, or the choice of the player at the
    /// table.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn h_card(
        &self,
        me: usize,
        owner: usize,
        pile: Pile,
        cands: &[usize],
        prompt: &str,
        ai_pick: Option<usize>,
        optional: bool,
    ) -> Option<usize> {
        if !self.is_human(me) || cands.is_empty() {
            return ai_pick;
        }
        let pl = &self.players[owner];
        let list = match pile {
            Pile::Hand => &pl.hand[..],
            Pile::Graveyard => &pl.graveyard[..],
            Pile::Library => &pl.library[..],
        };
        self.h_choose(
            me,
            prompt,
            || {
                cands
                    .iter()
                    .map(|&k| pl.cards[list[k] as usize].name.clone())
                    .collect()
            },
            ai_pick.and_then(|k| cands.iter().position(|&c| c == k)),
            optional,
        )
        .and_then(|k| cands.get(k).copied())
    }

    /// "N damage divided as you choose among any number of targets", "distribute three +1/+1
    /// counters among ..." (`what` is divided among at least `min` and at most `max` of
    /// `cands`, permanent ids or `player_subject`s): the bot's plan (target, amount), or the
    /// targets and amounts the player at the table names.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn h_divide(
        &self,
        me: usize,
        cands: &[u32],
        total: i32,
        what: &str,
        min: usize,
        max: usize,
        plan: Vec<(u32, i32)>,
    ) -> Vec<(u32, i32)> {
        if !self.is_human(me) || cands.is_empty() || total <= 0 {
            return plan;
        }
        let label = |id: u32| match subject_player(id) {
            Some(o) if o == me => format!("You ({} life)", self.players[o].life),
            Some(o) => format!("P{} ({} life)", o, self.players[o].life),
            None => self.idx(id).map_or_else(String::new, |i| self.perm_desc(&self.perms[i])),
        };
        // (Each target gets at least 1, CR 601.2d.)
        let max = max.min(total as usize).min(cands.len());
        let min = min.min(max);
        let suggested: Vec<usize> = plan
            .iter()
            .filter_map(|e| cands.iter().position(|&c| c == e.0))
            .collect();
        let mut picks: Vec<u32> = Vec::new();
        match self.ask(
            Ask::Pick {
                prompt: format!("Divide {total} {what}: choose the targets"),
                options: cands.iter().map(|&id| label(id)).collect(),
                min,
                max,
                suggested,
                perms: cands.iter().map(|&id| subject_player(id).is_none().then_some(id)).collect(),
            },
            false,
        ) {
            Answer::Pick(v) => {
                for id in v.iter().filter_map(|&k| cands.get(k).copied()) {
                    if !picks.contains(&id) && picks.len() < max {
                        picks.push(id);
                    }
                }
                if picks.len() < min {
                    return plan;
                }
            }
            _ => return plan,
        }
        let mut left = total;
        let mut out = Vec::new();
        for (k, &id) in picks.iter().enumerate() {
            let after = (picks.len() - k - 1) as i32;
            if after == 0 {
                out.push((id, left));
                break;
            }
            let suggested = plan
                .iter()
                .find(|e| e.0 == id)
                .map_or(1, |e| e.1)
                .clamp(1, left - after);
            let n = match self.ask(
                Ask::Number {
                    prompt: format!(
                        "{}{} to {} ({} left)",
                        what[..1].to_uppercase(),
                        &what[1..],
                        label(id),
                        left
                    ),
                    min: 1,
                    max: left - after,
                    suggested,
                },
                false,
            ) {
                Answer::Num(n) => n.clamp(1, left - after),
                _ => return plan,
            };
            out.push((id, n));
            left -= n;
        }
        out
    }

    /// "As ~ enters, choose a creature type": the bot's type, or one the player at the
    /// table names - among the types of the creatures in their deck and on their side.
    pub(crate) fn h_creature_type(&self, p: usize, ai_pick: Option<&str>) -> Option<String> {
        if !self.is_human(p) {
            return ai_pick.map(str::to_string);
        }
        let mut types: Vec<String> = Vec::new();
        let cards = self.players[p].cards.iter().filter(|c| c.is(T_CREATURE));
        let perms = self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == p && x.is_creature());
        for s in cards
            .flat_map(|c| c.subtypes.iter())
            .chain(perms.flat_map(|x| x.subtypes.iter()))
            .map(|s| s.as_str())
            .chain(ai_pick)
        {
            if !s.contains(':') && !types.iter().any(|t| t == s) {
                types.push(s.to_string());
            }
        }
        types.sort();
        let bot = ai_pick.and_then(|a| types.iter().position(|t| t == a));
        let k = self.h_choose(p, "Choose a creature type", || types.clone(), bot, false)?;
        types.get(k).cloned()
    }

    /// What an Aura spell enchants: the bot's target, or the one the player at the table
    /// picks among what it could go on.
    pub(crate) fn h_aura_target(&self, p: usize, card: CardRef) -> Option<usize> {
        let ai_pick = ai::aura_target(self, p, card);
        if !self.is_human(p) {
            return ai_pick;
        }
        let c = self.card(card);
        let any = ai::steals_attached(c) == Some(true);
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                let mine = x.ctrl as usize == p;
                if x.protection & PROT_ALL != 0
                    || !mine && (x.has(HEXPROOF | SHROUD) || x.hexproof_from & c.colors != 0)
                {
                    return false;
                }
                // ("Enchant creature you control": its controller's; "enchant artifact or
                // non-Aura enchantment": no Aura - as `aura_spell_target_legal` checks.)
                if c.enchant_own && !mine || c.enchant_non_aura && x.is(T_AURA) {
                    return false;
                }
                if c.enchant_land {
                    x.is(T_LAND)
                } else if c.attached_sets.is_some_and(|s| s.creature && !s.blank) {
                    mine && x.is(T_ARTIFACT | T_ENCHANTMENT) && !x.is(T_AURA) && !x.is_creature()
                } else {
                    x.is_creature() || any && !x.is(T_LAND)
                }
            })
            .collect();
        if cands.is_empty() {
            return ai_pick;
        }
        self.pick_perm(
            &cands,
            &format!("{}: enchant which permanent?", c.name),
            ai_pick,
            false,
        )
    }

    /// A yes/no question for player `p` that the bots answer by rule (`ai_pick`).
    pub(crate) fn h_yes(&self, p: usize, prompt: &str, ai_pick: bool) -> bool {
        if !self.is_human(p) {
            return ai_pick;
        }
        match self.ask(
            Ask::YesNo {
                prompt: prompt.into(),
                suggested: ai_pick,
            },
            false,
        ) {
            Answer::Yes(b) => b,
            _ => ai_pick,
        }
    }

    /// `p`'s creatures (board indices), optionally without the permanent `not`.
    pub(crate) fn own_creatures(&self, p: usize, not: Option<u32>) -> Vec<usize> {
        (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                x.ctrl as usize == p && x.is_creature() && Some(x.id) != not
            })
            .collect()
    }

    /// The ids of these permanents (board indices), for `Ask::Pick::perms`.
    fn option_perms(&self, cands: &[usize]) -> Vec<Option<u32>> {
        cands.iter().map(|&i| Some(self.perms[i].id)).collect()
    }

    pub(crate) fn pick_perm(
        &self,
        cands: &[usize],
        prompt: &str,
        ai_pick: Option<usize>,
        optional: bool,
    ) -> Option<usize> {
        if cands.is_empty() {
            return ai_pick;
        }
        let options = cands
            .iter()
            .map(|&i| self.perm_desc(&self.perms[i]))
            .collect();
        let suggested = ai_pick
            .and_then(|i| cands.iter().position(|&c| c == i))
            .into_iter()
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: prompt.into(),
                options,
                min: if optional { 0 } else { 1 },
                max: 1,
                suggested,
                perms: self.option_perms(cands),
            },
            false,
        ) {
            Answer::Pick(v) => match v.first() {
                Some(&k) => cands.get(k).copied().or(ai_pick),
                None if optional => None,
                None => ai_pick,
            },
            _ => ai_pick,
        }
    }

    /// "Target opponent sacrifices a creature": which opponent.
    pub(crate) fn h_edict_victim(&self, me: usize, r: &Restr) -> Option<usize> {
        let ai_pick = ai::edict_victim(self, me, r);
        if !self.is_human(me) {
            return ai_pick;
        }
        self.h_choose_opponent(me, 0, true).or(ai_pick)
    }

    /// A card from `p`'s library (library index), among `cands`.
    pub(crate) fn pick_library(
        &self,
        p: usize,
        cands: Vec<usize>,
        prompt: &str,
        ai_pick: Option<usize>,
    ) -> Option<usize> {
        if cands.is_empty() || !self.is_human(p) {
            return ai_pick;
        }
        let pl = &self.players[p];
        let options = cands
            .iter()
            .map(|&k| pl.cards[pl.library[k] as usize].name.clone())
            .collect();
        let suggested = ai_pick
            .and_then(|i| cands.iter().position(|&c| c == i))
            .into_iter()
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: prompt.into(),
                options,
                min: 0,
                max: 1,
                suggested,
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v.first().and_then(|&k| cands.get(k).copied()),
            _ => ai_pick,
        }
    }

    /// Searching the library ("search your library for a creature card").
    pub(crate) fn h_tutor(&self, p: usize, text: &str, r: &Restr) -> Option<usize> {
        let ai_pick = ai::tutor_choice(self, p, text, r);
        if !self.is_human(p) {
            return ai_pick;
        }
        let cands = ai::tutor_candidates(self, p, text, r);
        self.pick_library(
            p,
            cands,
            &format!("Search your library: \"{}\"", short(text)),
            ai_pick,
        )
    }

    /// A land to fetch from the library.
    pub(crate) fn h_land_to_fetch(&self, p: usize, basic_only: bool) -> Option<usize> {
        let ai_pick = ai::land_to_fetch(self, p, basic_only);
        if !self.is_human(p) {
            return ai_pick;
        }
        let pl = &self.players[p];
        let cands = (0..pl.library.len())
            .filter(|&k| {
                self.fetchable(&pl.cards[pl.library[k] as usize], basic_only)
            })
            .collect();
        self.pick_library(
            p,
            cands,
            &match self.ext.fetch_type {
                Some(w) => format!("Search for a card with the land type {}", w),
                None if basic_only => "Search for a basic land".into(),
                None => "Search for a land".into(),
            },
            ai_pick,
        )
    }

    /// A card back from the graveyard to the hand (graveyard slot).
    pub(crate) fn h_regrowth(
        &self,
        me: usize,
        creature: bool,
        r: &Restr,
        d: &Dyn,
    ) -> Option<usize> {
        self.h_regrowth_but(me, creature, r, d, None, false)
    }

    /// `h_regrowth`, but not the card at `not` (the other of two targets, chosen already);
    /// `optional`: "up to", so perhaps none.
    pub(crate) fn h_regrowth_but(
        &self,
        me: usize,
        creature: bool,
        r: &Restr,
        d: &Dyn,
        not: Option<usize>,
        optional: bool,
    ) -> Option<usize> {
        let ai_pick = ai::regrowth_choice_but(self, me, creature, r, d, not);
        if !self.is_human(me) {
            return ai_pick;
        }
        let pl = &self.players[me];
        let cands: Vec<usize> = (0..pl.graveyard.len())
            .filter(|&k| Some(k) != not)
            .filter(|&k| !creature || pl.cards[pl.graveyard[k] as usize].is(T_CREATURE))
            .filter(|&k| Game::card_ok(r, &pl.cards[pl.graveyard[k] as usize], d))
            .collect();
        if cands.is_empty() {
            return ai_pick;
        }
        let options = cands
            .iter()
            .map(|&k| pl.cards[pl.graveyard[k] as usize].name.clone())
            .collect();
        let suggested = ai_pick
            .and_then(|i| cands.iter().position(|&c| c == i))
            .into_iter()
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: if optional {
                    "Return a card from your graveyard to your hand (or none)".into()
                } else {
                    "Return a card from your graveyard to your hand".into()
                },
                options,
                min: !optional as usize,
                max: 1,
                suggested,
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) if optional && v.is_empty() => None,
            Answer::Pick(v) => v.first().and_then(|&k| cands.get(k).copied()).or(ai_pick),
            _ => ai_pick,
        }
    }

    /// A creature (or permanent) card to put onto the battlefield from a graveyard.
    pub(crate) fn h_reanimate(
        &self,
        me: usize,
        any: bool,
        r: &Restr,
        d: &Dyn,
    ) -> Option<(usize, usize)> {
        let ai_pick = ai::reanimate_choice(self, me, any, r, d);
        if !self.is_human(me) {
            return ai_pick;
        }
        let creature = r.any_types == 0 && r.not_types & T_LAND == 0;
        let mut cands: Vec<(usize, usize)> = Vec::new();
        for o in 0..self.players.len() {
            if !any && o != me {
                continue;
            }
            let pl = &self.players[o];
            for (k, &c) in pl.graveyard.iter().enumerate() {
                let card = &pl.cards[c as usize];
                let fits = if creature {
                    card.is(T_CREATURE)
                } else {
                    card.is_permanent()
                };
                if fits && Game::card_ok(r, card, d) {
                    cands.push((o, k));
                }
            }
        }
        if cands.is_empty() {
            return ai_pick;
        }
        let options = cands
            .iter()
            .map(|&(o, k)| {
                format!(
                    "{} (P{}'s graveyard)",
                    self.players[o].cards[self.players[o].graveyard[k] as usize].name, o
                )
            })
            .collect();
        let suggested = ai_pick
            .and_then(|x| cands.iter().position(|&c| c == x))
            .into_iter()
            .collect();
        match self.ask(
            Ask::Pick {
                prompt: "Choose a card to put onto the battlefield".into(),
                options,
                min: 1,
                max: 1,
                suggested,
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v.first().and_then(|&k| cands.get(k).copied()).or(ai_pick),
            _ => ai_pick,
        }
    }

    /// Scry / surveil N: which cards stay on top (the rest go to the bottom / graveyard).
    pub(crate) fn h_scry(&mut self, p: usize, k: usize, surveil: bool) {
        if !self.is_human(p) {
            ai::scry(self, p, k, surveil);
            return;
        }
        let n = self.players[p].library.len();
        let k = k.min(n);
        if k == 0 {
            return;
        }
        // Top first.
        let top: Vec<u16> = self.players[p].library[n - k..]
            .iter()
            .rev()
            .copied()
            .collect();
        let options = top
            .iter()
            .map(|&c| self.players[p].cards[c as usize].name.clone())
            .collect();
        let keep = match self.ask(
            Ask::Pick {
                prompt: format!(
                    "{} {}: choose the cards to keep on top (the rest go {})",
                    if surveil { "Surveil" } else { "Scry" },
                    k,
                    if surveil {
                        "to your graveyard"
                    } else {
                        "to the bottom"
                    }
                ),
                options,
                min: 0,
                max: k,
                suggested: (0..k).collect(),
                perms: Vec::new(),
            },
            false,
        ) {
            Answer::Pick(v) => v,
            _ => {
                ai::scry(self, p, k, surveil);
                return;
            }
        };
        self.players[p].library.truncate(n - k);
        let mut away = Vec::new();
        let mut kept = Vec::new();
        for (j, &c) in top.iter().enumerate() {
            if keep.contains(&j) {
                kept.push(c);
            } else {
                away.push(c);
            }
        }
        for &c in kept.iter().rev() {
            self.players[p].library.push(c);
        }
        for c in away {
            if surveil {
                self.put_in_graveyard(p, c);
            } else {
                self.players[p].library.insert(0, c);
            }
        }
        self.players[p].scried_turn = true;
        self.emit(Ev::Scry, p, None);
    }

    /// Counter a spell with this counterspell? (The AI's verdict suggested.)
    pub(crate) fn h_counter(
        &self,
        o: usize,
        caster: usize,
        spell: &str,
        counter: &str,
        ai: bool,
    ) -> bool {
        match self.ask(
            Ask::YesNo {
                prompt: format!("P{} casts {}. Counter it with {}?", caster, spell, counter),
                suggested: ai,
            },
            false,
        ) {
            Answer::Yes(b) => b,
            _ => {
                let _ = o;
                ai
            }
        }
    }

    // ------------------------------------------------------------ sandbox edits

    pub fn apply_edit(&mut self, e: &Edit) {
        let what = format!("{:?}", e);
        match e {
            Edit::Tap { id } => {
                if let Some(i) = self.idx(*id) {
                    self.perms[i].tapped = !self.perms[i].tapped;
                }
            }
            Edit::SetLife { player, life } => {
                if let Some(pl) = self.players.get_mut(*player) {
                    pl.life = *life;
                }
            }
            Edit::Counters { id, plus, other } => {
                if let Some(i) = self.idx(*id) {
                    self.perms[i].counters = stat_add(self.perms[i].counters, *plus as i32);
                    if self.perms[i].is(T_PLANESWALKER) {
                        self.perms[i].loyalty = stat_add(self.perms[i].loyalty, *other as i32);
                    } else {
                        self.perms[i].other_counters = stat_add(self.perms[i].other_counters, *other as i32);
                    }
                    self.recalc();
                }
            }
            Edit::Move { from, to } => self.edit_move(*from, *to),
        }
        self.note(|| format!("[manual edit] {}", what));
        self.run_pending();
        self.sba();
    }

    fn edit_move(&mut self, from: Loc, to: Dest) {
        // Take the card out of where it is: (owner, card).
        let card: Option<(usize, u16)> = match from {
            Loc::Perm(id) => {
                let Some(i) = self.idx(id) else { return };
                let x = &self.perms[i];
                let zone = match to {
                    Dest::Battlefield => return,
                    Dest::Hand => Zone::Hand,
                    Dest::Graveyard => Zone::Graveyard,
                    Dest::Exile => Zone::Exile,
                    Dest::LibraryTop => Zone::Library(true),
                    Dest::LibraryBottom => Zone::Library(false),
                };
                let _ = x;
                self.leave(i, zone, true);
                return;
            }
            Loc::Hand(p, k) => take(&mut self.players[p].hand, k).map(|c| (p, c)),
            Loc::Graveyard(p, k) => take(&mut self.players[p].graveyard, k).map(|c| (p, c)),
            Loc::Exile(p, k) => take(&mut self.players[p].exile, k).map(|c| (p, c)),
            Loc::LibraryTop(p) => self.players[p].library.pop().map(|c| (p, c)),
            Loc::Command(p, k) => {
                if k < self.players[p].command.len() {
                    Some((p, self.players[p].command.remove(k).0))
                } else {
                    None
                }
            }
        };
        let Some((p, c)) = card else { return };
        match to {
            Dest::Battlefield => {
                if let Some(i) = self.enter_card(p, c, p, false) {
                    self.perms[i].sick = false;
                }
            }
            Dest::Hand => self.players[p].hand.push(c),
            Dest::Graveyard => self.put_in_graveyard(p, c),
            Dest::Exile => self.players[p].exile.push(c),
            Dest::LibraryTop => self.players[p].library.push(c),
            Dest::LibraryBottom => self.players[p].library.insert(0, c),
        }
    }
}

fn take(v: &mut Vec<u16>, k: usize) -> Option<u16> {
    (k < v.len()).then(|| v.remove(k))
}

/// An ability's text, shortened for a button.
fn short(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > 110 {
        format!("{}...", s.chars().take(107).collect::<String>())
    } else {
        s.to_string()
    }
}

// ------------------------------------------------------------ games and reports

/// Everything needed to play a game again: the seed, the options, every deck, and the
/// human's answers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setup {
    pub seed: u64,
    pub seat: usize,
    pub opts: PlayOptions,
    pub rules: Rules,
    /// Deck lists (deck file text), seat by seat.
    pub decks: Vec<(String, String)>,
    /// What the bots chose by looking ahead so far: playing the game again reads it here.
    #[serde(default)]
    pub looked: Looked,
}

/// The choices bots made by looking ahead (`PlayOptions::tougher_bots`), by position. The
/// browser plays the whole game again after every answer, as do the deep hint and a bug
/// report, and looking ahead again each time would take far too long. Clones share one list.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(from = "Vec<(u64, u8)>", into = "Vec<(u64, u8)>")]
pub struct Looked(std::sync::Arc<std::sync::Mutex<std::collections::BTreeMap<u64, u8>>>);

impl From<Vec<(u64, u8)>> for Looked {
    fn from(v: Vec<(u64, u8)>) -> Looked {
        Looked(std::sync::Arc::new(std::sync::Mutex::new(v.into_iter().collect())))
    }
}

impl From<Looked> for Vec<(u64, u8)> {
    fn from(l: Looked) -> Vec<(u64, u8)> {
        l.0.lock().unwrap().iter().map(|(&k, &v)| (k, v)).collect()
    }
}

/// A bug report: the setup, the answers up to the bug, and what the player saw.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub note: String,
    pub setup: Setup,
    pub answers: Vec<Answer>,
}

/// Plays a game with the human seat answered by `io`: returns the winner and the answers
/// used. Unwinds with `Quit` if the player leaves.
pub fn play_with(
    setup: &Setup,
    db: &CardDb,
    io: Box<dyn HumanIo>,
) -> (usize, Vec<Answer>, Option<GameView>) {
    play_forked(setup, db, io, None)
}

/// `play_with`, with the game re-randomised after answer number `fork.0` (`HumanLink::fork`).
pub fn play_forked(
    setup: &Setup,
    db: &CardDb,
    io: Box<dyn HumanIo>,
    fork: Option<(usize, u64)>,
) -> (usize, Vec<Answer>, Option<GameView>) {
    play_forked_with(setup, db, io, fork, false)
}

/// The decks as they are played: with `PlayOptions::tougher_bots`, every bot looks ahead.
fn seats(setup: &Setup, decks: &[Deck], db: &CardDb) -> Vec<Prepared> {
    let mut v: Vec<Prepared> = decks.iter().map(|d| Prepared::new(d, db)).collect();
    if setup.opts.tougher_bots {
        for (_, d) in v.iter_mut().enumerate().filter(|(p, _)| *p != setup.seat) {
            d.ai_flags |= super::ai::exp::LOOKAHEAD;
        }
    }
    v
}

/// Calls `f` with the game as it stands at question number `k` of the game `setup` played
/// with `answers` (the first `k` are used), before that question is asked. False if the
/// game never got there.
pub fn inspect_at(
    setup: &Setup,
    db: &CardDb,
    answers: &[Answer],
    k: usize,
    f: Box<dyn FnMut(&Game)>,
) -> bool {
    let decks: Vec<Deck> = setup
        .decks
        .iter()
        .map(|(name, text)| Deck::from_text(name, text, db))
        .collect();
    let prepared = seats(setup, &decks, db);
    let refs: Vec<&Prepared> = prepared.iter().collect();
    let io = UpToIo {
        answers: RefCell::new(answers[..k.min(answers.len())].to_vec().into()),
        there: Cell::new(false),
    };
    let mut link = HumanLink::new(setup.seat, setup.opts.clone(), Box::new(io));
    link.looked = setup.looked.clone();
    *link.probe.borrow_mut() = Some((k, f));
    let mut g = Game::new_human(&refs, &setup.rules, Rng::new(setup.seed), link);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        super::play(&mut g);
    }));
    g.human.as_ref().is_some_and(|h| h.probe.borrow().is_none())
}

/// `play_forked`; `fair`: the fork also reshuffles every other player's hand into their
/// library (`HumanLink::fork_fair`).
pub fn play_forked_with(
    setup: &Setup,
    db: &CardDb,
    io: Box<dyn HumanIo>,
    fork: Option<(usize, u64)>,
    fair: bool,
) -> (usize, Vec<Answer>, Option<GameView>) {
    let decks: Vec<Deck> = setup
        .decks
        .iter()
        .map(|(name, text)| Deck::from_text(name, text, db))
        .collect();
    let prepared = seats(setup, &decks, db);
    let refs: Vec<&Prepared> = prepared.iter().collect();
    let mut link = HumanLink::new(setup.seat, setup.opts.clone(), io);
    link.looked = setup.looked.clone();
    link.fork.set(fork);
    link.fork_fair.set(fair);
    let mut g = Game::new_human(&refs, &setup.rules, Rng::new(setup.seed), link);
    let w = super::play(&mut g);
    let view = g.human.as_ref().map(|_| g.view());
    let answers = g
        .human
        .as_ref()
        .map(|h| h.transcript.borrow().clone())
        .unwrap_or_default();
    if let Some(h) = &g.human {
        h.io.send(FromEngine::Over {
            winner: w,
            view: Box::new(view.clone().unwrap_or_default()),
            transcript: answers.clone(),
        });
    }
    (w, answers, view)
}

/// A game on its own thread, for the GUI.
pub struct PlayHandle {
    pub tx: Sender<ToEngine>,
    pub rx: Receiver<FromEngine>,
    /// The browser has no thread to wait on: the game is replayed instead.
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    web: WebGame,
}

impl PlayHandle {
    /// Lets the game take in what the GUI sent (call before reading `rx`). Only the
    /// browser needs it; on the desktop the engine thread is already waiting.
    pub fn pump(&self) {
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        self.web.pump();
    }
}

/// A game in the browser, where nothing can wait for the player: every time the GUI
/// sends something, the game is played again from the start with everything sent so far
/// (the engine is deterministic: a seed and the answers replay a game, as bug reports do),
/// and only what comes after the last of it reaches the GUI. A replay takes milliseconds.
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
struct WebGame {
    setup: Setup,
    db: CardDb,
    from_gui: Receiver<ToEngine>,
    to_gui: Sender<FromEngine>,
    sent: RefCell<Vec<ToEngine>>,
}

#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
impl WebGame {
    fn pump(&self) {
        let mut new = false;
        while let Ok(m) = self.from_gui.try_recv() {
            self.sent.borrow_mut().push(m);
            new = true;
        }
        if new {
            self.run();
        }
    }

    fn run(&self) {
        let io = ReplayIo {
            queue: RefCell::new(self.sent.borrow().clone().into()),
            out: self.to_gui.clone(),
            asked: Cell::new(false),
        };
        play_with(&self.setup, &self.db, Box::new(io));
    }
}

/// `WebGame`'s player: answers from the queue; once it is empty, the GUI hears the game
/// up to its next question; the rest of that turn is played by the bot (the browser can't
/// unwind a game midway), not shown, and the game stops at the turn's end (`finished`). (Used by the browser build; the
/// desktop build has it for its test.)
#[cfg_attr(not(all(target_arch = "wasm32", target_os = "unknown")), allow(dead_code))]
pub(crate) struct ReplayIo {
    pub queue: RefCell<VecDeque<ToEngine>>,
    pub out: Sender<FromEngine>,
    pub asked: Cell<bool>,
}

impl HumanIo for ReplayIo {
    fn send(&self, msg: FromEngine) {
        if !self.queue.borrow().is_empty() || self.asked.get() {
            return;
        }
        // The GUI waits for a question, or for the state dump it asked for (the dump is
        // sent while a question is open: going on would auto-answer that question).
        if matches!(msg, FromEngine::Ask { .. } | FromEngine::Dump { .. }) {
            self.asked.set(true);
        }
        let _ = self.out.send(msg);
    }
    fn finished(&self) -> bool {
        self.asked.get()
    }
    /// (Not while playing again what the page has already seen.)
    fn wants_steps(&self) -> bool {
        self.queue.borrow().is_empty() && !self.asked.get()
    }
    fn recv(&self) -> ToEngine {
        self.queue
            .borrow_mut()
            .pop_front()
            .unwrap_or(ToEngine::Answer(Answer::Auto))
    }
}

/// The seconds the browser takes after each answer of a game played by the bot
/// (`examples/web_answer_time`).
pub fn web_waits(setup: &Setup, db: &CardDb) -> Vec<f64> {
    let mut waits = Vec::new();
    let mut sent: VecDeque<ToEngine> = VecDeque::new();
    loop {
        let (out, seen) = std::sync::mpsc::channel();
        let io = ReplayIo {
            queue: RefCell::new(sent.clone()),
            out,
            asked: Cell::new(false),
        };
        let t = web_time::Instant::now();
        play_with(setup, db, Box::new(io));
        waits.push(t.elapsed().as_secs_f64());
        if !seen.try_iter().any(|m| matches!(m, FromEngine::Ask { .. })) {
            return waits;
        }
        sent.push_back(ToEngine::Answer(Answer::Auto));
    }
}

/// Starts a game in the browser (see `WebGame`).
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
pub fn start(setup: Setup, db: CardDb) -> PlayHandle {
    let (to_engine, from_gui) = std::sync::mpsc::channel::<ToEngine>();
    let (to_gui, from_engine) = std::sync::mpsc::channel::<FromEngine>();
    let web = WebGame {
        setup,
        db,
        from_gui,
        to_gui,
        sent: RefCell::new(Vec::new()),
    };
    web.run();
    PlayHandle {
        tx: to_engine,
        rx: from_engine,
        web,
    }
}

/// Starts a game: the engine thread owns the decks and the game.
#[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
pub fn start(setup: Setup, db: CardDb) -> PlayHandle {
    let (to_engine, from_gui) = std::sync::mpsc::channel::<ToEngine>();
    let (to_gui, from_engine) = std::sync::mpsc::channel::<FromEngine>();
    crate::par::spawn(move || {
        let fail = to_gui.clone();
        let io = ChannelIo {
            tx: to_gui,
            rx: from_gui,
        };
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            play_with(&setup, &db, Box::new(io));
        }));
        if let Err(e) = r {
            if e.downcast_ref::<Quit>().is_none() {
                let msg = e
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "the engine stopped".into());
                let _ = fail.send(FromEngine::Failed(msg));
            }
        }
    });
    PlayHandle {
        tx: to_engine,
        rx: from_engine,
    }
}

/// What a replay found where the report's answers end.
pub struct Replayed {
    pub log: Vec<String>,
    pub view: Option<GameView>,
    /// Every question asked, the last one being the one pending where the answers ran out
    /// (unless the game ended).
    pub asks: Vec<Ask>,
    /// The full state dump there (None if the game ended first).
    pub dump: Option<String>,
    /// The engine panicked (a crash bug): its message.
    pub crash: Option<String>,
}

/// Replays a report's answers and stops where they end: the log and the game as it was at
/// the last question.
pub fn replay(report: &Report, db: &CardDb) -> Replayed {
    let io = std::rc::Rc::new(ScriptIo {
        answers: RefCell::new(report.answers.clone().into()),
        stop_when_done: true,
        ..Default::default()
    });
    let setup = report.setup.clone();
    let shared = SharedIo(io.clone());
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        play_with(&setup, db, Box::new(shared));
    }));
    let crash = match r {
        Err(e) if e.downcast_ref::<Quit>().is_none() => Some(
            e.downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "panic".into()),
        ),
        _ => None,
    };
    Replayed {
        log: io.log.borrow().clone(),
        view: io.last_view.borrow().clone(),
        asks: io.asks.borrow().clone(),
        dump: io.dump.borrow().clone(),
        crash,
    }
}

/// The text of a bug report file: the note, the state dump, the log, and (last, as JSON)
/// the setup and answers that replay it (`examples/replay_bug.rs`).
pub fn report_text(report: &Report, pending: Option<&Ask>, dump: &str, log: &[String]) -> String {
    let mut s = String::new();
    s += "Commander League Deck Optimizer - Play tab bug report\n\n== Note\n";
    s += &report.note;
    s += "\n\n== Pending question\n";
    s += &format!("{:?}\n", pending);
    s += &format!(
        "\n== Setup\nseed {}, human seat P{}, options {:?}, {} answers recorded\n",
        report.setup.seed,
        report.setup.seat,
        report.setup.opts,
        report.answers.len()
    );
    for (p, (name, text)) in report.setup.decks.iter().enumerate() {
        s += &format!("\n-- P{} deck: {}\n{}\n", p, name, text.trim());
    }
    s += "\n== State\n";
    s += dump;
    s += "\n== Log\n";
    for l in log {
        s += l;
        s += "\n";
    }
    s += "\n== Replay data (JSON)\n";
    s += &serde_json::to_string(report).unwrap_or_default();
    s += "\n";
    s
}

/// Reads the replay data back from a report file's text.
pub fn parse_report(text: &str) -> Option<Report> {
    let at = text.rfind("== Replay data (JSON)\n")?;
    let json = text[at..].lines().nth(1)?;
    serde_json::from_str(json).ok()
}
