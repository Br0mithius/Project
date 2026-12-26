//! The Play tab: you play the Deck Builder's deck by hand against three simulated league
//! opponents, with the simulator's own rules engine (`playtest::human`). Mana is tapped by
//! hand; "Report bug" saves everything needed to replay the game to that moment.

use super::GuiApp;
use super::events::{self, Event};
use crate::deck::Deck;
use crate::playtest::human::*;
use eframe::egui;
use egui::{Color32, Panel, RichText, ScrollArea, Ui};
use std::sync::mpsc::Receiver;

pub(crate) mod anchors;
mod effects;
mod hint;
mod recap;
mod table;
pub(super) use table::hand_order;

const GOOD: Color32 = Color32::from_rgb(110, 220, 120);
const WARN: Color32 = Color32::from_rgb(255, 190, 110);
const BAD: Color32 = Color32::from_rgb(255, 120, 100);
const MANA: [Color32; 6] = [
    Color32::from_rgb(240, 230, 190),
    Color32::from_rgb(120, 170, 240),
    Color32::from_rgb(170, 150, 170),
    Color32::from_rgb(240, 120, 100),
    Color32::from_rgb(110, 200, 120),
    Color32::from_rgb(190, 190, 190),
];

#[derive(Default)]
pub(super) struct PlayState {
    /// On a phone-width window: the side panel (buttons, log) shown as a sheet.
    pub(super) side_open: bool,
    /// The game end (seed, round) at which the sheet was last closed for Game over.
    sheet_closed_at: Option<(u64, u32)>,
    handle: Option<PlayHandle>,
    setup: Option<Setup>,
    /// The pending question, and whether manual tapping and edits are allowed now.
    ask: Option<Ask>,
    edits_ok: bool,
    view: Option<GameView>,
    log: Vec<String>,
    /// Answers sent (a fallback for reports if the engine stopped).
    sent: Vec<Answer>,
    over: Option<usize>,
    /// The text view's Concede was tapped once and waits for "Yes, concede".
    concede_armed: bool,
    /// "New game" was tapped once with a game going, and waits for "End this game".
    new_armed: bool,
    /// The question whose cost is being paid ("P1's Mana Leak counters ... Pay?").
    pay_for: Option<String>,
    /// Attackers blocked in this combat: they stay blocked when the blocker leaves.
    blocked: std::collections::HashSet<u32>,
    transcript: Vec<Answer>,
    failed: Option<String>,
    // Setting up a game.
    seed: u64,
    pub(super) opts: PlayOptions,
    opps: Option<Vec<Deck>>,
    opps_job: Option<Receiver<Vec<Deck>>>,
    /// When the opponents' simulation started showing (screen time), for its timer.
    opps_since: Option<f64>,
    pick: [usize; 3],
    // The current question's controls.
    picks: Vec<bool>,
    number: i32,
    attacks: Vec<Option<usize>>,
    blocks: Vec<Option<u32>>,
    // Bug reports.
    report_open: bool,
    report_note: String,
    report_wait: bool,
    report_status: String,
    log_filter: String,
    /// Log lines the table shows (the latest; more on request).
    log_shown: usize,
    // The table view.
    /// Show the plain text view instead of the table.
    classic: bool,
    /// The card under the pointer this frame, and the one the preview shows.
    hover: Option<String>,
    hover_shown: Option<String>,
    /// The defender new attackers go at (index into the attack question's defenders).
    attack_target: usize,
    /// The attacker picked first when declaring blocks.
    block_sel: Option<u32>,
    menu: Option<table::Menu>,
    /// A card opened to read (a tap on a phone, or a long press), with what it can do now.
    inspect: Option<table::Inspect>,
    /// The list of mana sources, opened while paying a cost.
    mana_list: bool,
    /// A choice among cards on the table is shown as a list too.
    pick_list: bool,
    /// The status text the phone's table last showed, and when it appeared.
    toast: (String, f64),
    menu_age: u32,
    /// Permanents that arrived since the previous decision, and each player's life change
    /// over the same stretch (what happened while the bots played).
    new_ids: std::collections::HashSet<u32>,
    life_delta: Vec<i32>,
    /// Pass every response window until it's your turn again.
    skip_to_mine: bool,
    /// An opponent's board blown up to fill the table.
    focus_opp: Option<usize>,
    /// The table as it was when you last decided something: what "new" is measured from
    /// (questions answered for you in between don't count).
    seen: Option<GameView>,
    /// What the others did since your turn, by turn, and the log line it starts from. It
    /// stays through your turn; `recap_next` (log line, round) is where the next one starts:
    /// your last answer on your own turn.
    recap: Vec<recap::TurnRecap>,
    recap_from: usize,
    /// Where the log stood when the bot was given your phase: what it did is shown until
    /// your next answer in the same turn (the round, the line).
    bot_from: Option<(u32, usize)>,
    recap_next: (usize, u32),
    recap_open: bool,
    /// The bot is playing this phase for you (round, active player, phase): its small
    /// questions there are its own to answer. Never a question of a later phase or turn.
    bot_phase: Option<(u32, usize, String)>,
    /// "Bot decides" at a chance to respond (round, active player, phase, and what you had on
    /// the stack), until the next question that isn't about what it cast.
    bot_response: Option<(u32, usize, String, Vec<String>)>,
    /// You have a card out that cares about creatures becoming tapped (`cares_about_tapping`):
    /// crewing is then a play of its own.
    crew_pays: bool,
    /// The option last tapped in a one-card choice: a second tap confirms it.
    tapped: Option<usize>,
    /// A big notice across the table ("Your turn"), and when it was first shown.
    banner: Option<String>,
    banner_at: Option<f64>,
    /// The round each player went out in.
    out_round: Vec<Option<(u32, String)>>,
    /// A player's graveyard and exile shown as cards.
    zone_view: Option<usize>,
    /// The keyboard shortcuts window.
    show_keys: bool,
    /// The game-over window was closed (to look at the final board).
    over_closed: bool,
    /// Where this frame drew each permanent and each player's mat (for combat arrows).
    perm_rects: std::collections::HashMap<u32, egui::Rect>,
    mat_rects: Vec<Option<egui::Rect>>,
    /// Each token's Scryfall printing (`token_art`), picked once when it arrived.
    token_pick: std::collections::HashMap<u32, Option<usize>>,
    /// The token under the pointer, for the preview (tokens aren't in the card database).
    token_hover: Option<(String, crate::card::Card)>,
    /// Hold the browser's replay for one frame after an answer (see `play_poll`).
    pump_next: bool,
    /// The table's area last frame (where panels over it open).
    table_rect: Option<egui::Rect>,
    /// When the latest view arrived (screen time), for changes that fade in and settle.
    changed_at: Option<f64>,
    /// The test hook (`autoplay`) was read.
    autoplay_read: bool,
    autoplay_seed: Option<u64>,
    /// What the engine sent and the table hasn't shown yet: the bots' moves are shown one at
    /// a time, and the next question after them.
    inbox: std::collections::VecDeque<FromEngine>,
    /// Until when (screen time) the last move shown has the table.
    hold_until: f64,
    /// Show everything still in the inbox at once (a key or a tap while the bots play).
    hurry: bool,
    /// Until when (screen time) answers are ignored: a question that came up under fingers
    /// still hurrying the bots along isn't answered by them. And whether that is now.
    guard_until: f64,
    guarded: bool,
    /// The background's own clock: it stands still while a question waits for you.
    drift_time: f32,
    /// What happened on the table in this frame, for animations and sounds. Cleared and
    /// filled by `play_poll`, so read it after that.
    pub(super) events: Vec<Event>,
    /// Where the table's cards and counts are on screen.
    pub(super) anchors: anchors::Anchors,
    /// The battle effects playing over the table.
    pub(super) fx: super::fx::Fx,
    /// The device asks for less motion (looked up once).
    less_motion: Option<bool>,
    /// The deep hint at the pending question (opt-in, `review::deep_hint`).
    hint: Option<HintRun>,
    /// The main phase's "What should I play?".
    play_hint: Option<hint::PlayHint>,
}

/// Deep hint: each option of the pending question played out with the bots, time-boxed.
pub(super) struct HintRun {
    /// The question it is for (a new question drops it).
    ask: Ask,
    opts: Vec<(String, Answer)>,
    /// Waiting for the engine's record of the answers so far.
    wait_dump: bool,
    done: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    started: Option<web_time::Instant>,
    rx: Option<Receiver<(Vec<u32>, u32)>>,
    /// Play-outs won by each option, and how many play-outs ran.
    result: Option<(Vec<u32>, u32)>,
    failed: Option<String>,
}

/// How long after a hurried question comes up a press doesn't count, and after each press in
/// that time: longer than between two taps of someone tapping through the bots' moves.
const GUARD: f64 = 0.8;

/// The deep hint's budget: at most this many play-outs of each option, for at most this long.
const HINT_MAX: u32 = 64;
const HINT_SECS: u64 = 15;

impl Drop for HintRun {
    fn drop(&mut self) {
        // A dropped hint (new question, new game) stops its play-outs.
        self.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The caster and card of a "P2 casts Name (MV 3) for ..." log line.
pub(super) fn cast_of(line: &str) -> Option<(usize, String)> {
    let at = line.find(" casts ")?;
    let who = line[..at].rsplit(' ').next()?;
    let p: usize = who.strip_prefix('P')?.parse().ok()?;
    let rest = &line[at + 7..];
    let end = [" (MV", " for free", " to counter", ". Counter it"]
        .iter()
        .filter_map(|m| rest.find(m))
        .min()
        .unwrap_or(rest.len());
    let name = rest[..end].trim();
    (!name.is_empty()).then(|| (p, name.to_string()))
}

impl PlayState {
    fn set_view(&mut self, v: GameView) {
        if !v.perms.iter().any(|x| x.attacking) {
            self.blocked.clear();
        }
        self.blocked.extend(v.perms.iter().filter(|x| x.blocking).filter_map(|x| x.blocks));
        self.view = Some(v);
    }

    /// The table as it is shown now.
    pub(super) fn shown(&self) -> Option<&GameView> {
        self.view.as_ref()
    }

    /// A game is running (not over yet).
    pub(super) fn in_game(&self) -> bool {
        self.handle.is_some() && self.over.is_none()
    }

    /// What changed since the previous view: new permanents, life totals.
    fn note_changes(&mut self, v: &GameView) {
        match self.seen.as_ref().or(self.view.as_ref()) {
            Some(old) => {
                let had: std::collections::HashSet<u32> = old.perms.iter().map(|x| x.id).collect();
                self.new_ids = v
                    .perms
                    .iter()
                    .map(|x| x.id)
                    .filter(|id| !had.contains(id))
                    .collect();
                self.life_delta = v
                    .players
                    .iter()
                    .enumerate()
                    .map(|(k, p)| p.life - old.players.get(k).map_or(p.life, |q| q.life))
                    .collect();
            }
            None => {
                self.new_ids.clear();
                self.life_delta.clear();
            }
        }
        if let Some(old) = &self.view {
            if v.active != old.active || v.round != old.round {
                self.banner = Some(if v.active == v.seat {
                    format!("Your turn - round {}", v.round)
                } else {
                    let who = v.players.get(v.active).map_or("", |p| p.name.as_str());
                    format!("P{}'s turn - {}", v.active, who)
                });
                self.banner_at = None;
            }
        }
        // Token art: picked on arrival, while its maker is still easy to spot.
        let arts = super::token_art::TokenArtDb::shipped();
        for x in v.perms.iter().filter(|x| x.token) {
            self.token_pick
                .entry(x.id)
                .or_insert_with(|| arts.find_on_table(v, x));
        }
        self.out_round.resize(v.players.len(), None);
        // From the log: once you're out the next view comes at the end of the game.
        for (p, round, why) in v.new_log.iter().filter_map(|l| recap::knocked_out(l)) {
            if let Some(o) = self.out_round.get_mut(p) {
                let why = if why.ends_with(&format!(" from P{}", v.seat)) {
                    why.replace(&format!("from P{}", v.seat), "from you")
                } else {
                    why
                };
                o.get_or_insert((round, why));
            }
        }
        for (k, p) in v.players.iter().enumerate() {
            if !p.alive && self.out_round[k].is_none() {
                self.out_round[k] = Some((v.round, String::new()));
            }
        }
    }

    /// The answer to a question you needn't see: the bot's own small choices while it plays
    /// your phase, and steps where nothing calls for you (`every_step` off).
    fn auto_answer(&mut self, ask: &Ask, v: &GameView, every_step: bool) -> Option<Answer> {
        // The bot pays for its own response and makes that spell's choices: asked to pay,
        // "Cancel" stood where "Bot decides" was.
        let mine = |n: &str| v.stack.iter().any(|s| s.ctrl == v.seat && s.name == n);
        if let Some(b) = self.bot_response.take() {
            let its_own = match ask {
                Ask::Pay { prompt, auto_ok: true, .. } => prompt.starts_with("Pay for "),
                Ask::Pick { prompt, .. } | Ask::YesNo { prompt, .. } | Ask::Number { prompt, .. } => {
                    recap::prompt_card(prompt).is_some_and(|n| mine(n) && !b.3.iter().any(|old| old == n))
                }
                _ => false,
            };
            if its_own && (b.0, b.1, &b.2) == (v.round, v.active, &v.phase) {
                self.bot_response = Some(b);
                return Some(Answer::Auto);
            }
        }
        match ask {
            Ask::Act { phase, window, actions, .. } => {
                // The bot's phase lasts through the responses to its spells.
                if !(*window && !v.stack.is_empty()) {
                    self.bot_phase = None;
                }
                let skip = *window
                    && !every_step
                    && !self.opts.stop_every_window
                    && v.stack.is_empty()
                    && (quiet_step(phase, v) || !self.crew_pays && only_crew(actions, v))
                    || !*window && !every_step && self.empty_main_2(ask, v);
                skip.then_some(Answer::Pass)
            }
            Ask::Pick { .. } | Ask::YesNo { .. } | Ask::Number { .. } | Ask::Pay { auto_ok: true, .. }
                if self
                    .bot_phase
                    .as_ref()
                    .is_some_and(|(r, a, p)| *r == v.round && *a == v.active && *p == v.phase) =>
            {
                Some(Answer::Auto)
            }
            _ => None,
        }
    }

    /// Your second main phase opens with nothing you could play, or just as you left the
    /// first one with nobody to attack with ("End turn" there meant it): the turn ends by
    /// itself. Not after something you (or the bot) just did, so you see how that went.
    fn empty_main_2(&self, ask: &Ask, v: &GameView) -> bool {
        let Ask::Act { phase, actions, .. } = ask else { return false };
        v.active == v.seat
            && phase == "Main phase 2"
            && v.stack.is_empty()
            && self.bot_from.is_none_or(|b| b.0 != v.round)
            && self.seen.as_ref().is_some_and(|s| {
                s.round == v.round
                    && s.phase != v.phase
                    && (!actions.iter().any(|a| (a.payable || a.auto_ok) && (self.crew_pays || !is_crew(a)))
                        || s.phase == "Main phase 1"
                            && !can_attack(s)
                            && !land_drop_left(actions)
                            && same_table(s, v))
            })
    }

    /// The bot plays the phase only when asked in a main phase: not one of your choices, nor
    /// one chance to respond.
    fn set_bot_phase(&mut self, a: &Answer) {
        self.bot_phase = match (&self.ask, &self.view) {
            (Some(Ask::Act { window: false, .. }), Some(v)) if *a == Answer::Auto => {
                Some((v.round, v.active, v.phase.clone()))
            }
            _ => None,
        };
        self.bot_response = match (&self.ask, &self.view) {
            (Some(Ask::Act { window: true, .. }), Some(v)) if *a == Answer::Auto => {
                let mine = v.stack.iter().filter(|s| s.ctrl == v.seat).map(|s| s.name.clone());
                Some((v.round, v.active, v.phase.clone(), mine.collect()))
            }
            _ => None,
        };
    }

    /// What the others did, for the turn bar: worked out when a question reaches you.
    fn update_recap(&mut self, v: &GameView) {
        let n = v.players.len();
        // Your turn is over: the next recap starts at your last answer in it.
        if v.active != v.seat || v.round != self.recap_next.1 {
            self.recap_from = self.recap_next.0;
        }
        let from = self.recap_from;
        let lines = self.log[from.min(self.log.len())..]
            .iter()
            .map(|l| l.as_str())
            .filter(|l| l.contains("========") || !private_to_a_bot(l, v.seat, n) && !table::is_debug(l));
        self.recap = recap::recap(lines, v.seat, v.seat);
    }

    /// 1 just after the latest view arrived, falling to 0 over `secs` (keeps repainting
    /// until then).
    fn fade(&self, ctx: &egui::Context, secs: f64) -> f32 {
        let Some(at) = self.changed_at else {
            return 0.0;
        };
        let age = ctx.input(|i| i.time) - at;
        if age >= secs {
            return 0.0;
        }
        ctx.request_repaint();
        (1.0 - age / secs).clamp(0.0, 1.0) as f32
    }

    /// The time the moving background is drawn at. It moves while the bots play and, on a
    /// computer, while the pointer does; a table waiting for you costs nothing to draw.
    fn drift(&mut self, ctx: &egui::Context, phone: bool) -> f32 {
        let playing = self.ask.is_none() && self.running();
        let (dt, busy) = ctx.input(|i| (i.stable_dt, i.pointer.time_since_last_movement() < 2.0));
        if playing || busy && !phone {
            self.drift_time += dt.min(0.1);
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        self.drift_time
    }

    /// A question is up: whoever was hurrying the bots along gets a moment to notice.
    fn guard(&mut self, ctx: &egui::Context) {
        if std::mem::take(&mut self.hurry) {
            self.guard_until = ctx.input(|i| i.time) + GUARD;
            self.keep_guard(ctx);
        }
    }

    /// Tapping on (or a key held down) keeps answers ignored until it stops.
    fn keep_guard(&mut self, ctx: &egui::Context) {
        let (now, pressed) = ctx.input(|i| {
            let key = |e: &egui::Event| matches!(e, egui::Event::Key { pressed: true, .. });
            (i.time, i.pointer.any_pressed() || i.pointer.any_click() || i.events.iter().any(key))
        });
        self.guarded = now < self.guard_until;
        if self.guarded {
            if pressed {
                self.guard_until = self.guard_until.max(now + GUARD);
            }
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((self.guard_until - now).max(0.02)));
        }
    }

    /// The next message to act on, unless the table still shows the one before.
    fn next_message(&mut self, ctx: &egui::Context, pace: f32) -> Option<FromEngine> {
        let left = self.hold_until - ctx.input(|i| i.time);
        // (No moves to look at in the text view, nor when you skip to your turn.)
        if left > 0.0 && !self.inbox.is_empty() && !self.hurry && !self.skip_to_mine && !self.classic && pace > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            return None;
        }
        // A spell that resolved at once is on the stack for a moment first.
        if let (Some(FromEngine::Step { line, view, .. }), Some(old)) = (self.inbox.front(), &self.view) {
            if let Some(v) = events::cast_between(old, view, line) {
                return Some(FromEngine::Step { line: String::new(), next: line.clone(), view: Box::new(v) });
            }
        }
        self.inbox.pop_front()
    }

    /// The bots' moves are being shown: a key or a tap shows the rest at once.
    pub(super) fn showing_moves(&self) -> bool {
        self.ask.is_none() && !self.inbox.is_empty()
    }

    /// Notes what a message changes on the table, and how long to show it. `pace`: 1 is
    /// normal speed, 2 twice as fast.
    fn note_events(&mut self, m: &FromEngine, db: &crate::db::CardDb, pace: f32, now: f64) {
        let (line, next, new) = match m {
            FromEngine::Step { line, next, view } => (line.as_str(), next.as_str(), view),
            FromEngine::Ask { view, .. } | FromEngine::Over { view, .. } => ("", "", view),
            _ => return,
        };
        let colors = |name: &str| db.get(name).map_or(0, |c| c.cost_colors().0);
        let from = self.events.len();
        match &self.view {
            Some(old) => self.events.extend(events::diff(old, new, line, next, &colors)),
            None => self.events.push(Event::GameStart),
        }
        if let FromEngine::Over { winner, .. } = m {
            let winner = Some(*winner).filter(|&w| w != crate::playtest::NO_WINNER);
            self.events.push(Event::GameOver { winner, you_won: winner == Some(new.seat) });
        }
        let hold = self.events[from..].iter().map(Event::hold).fold(0.0, f32::max);
        // With a lot still to show, each thing gets less time.
        let rush = 1.0 + self.inbox.len() as f32 / 40.0;
        self.hold_until = now.max(self.hold_until) + (hold / rush / pace.max(0.1)) as f64;
        if matches!(m, FromEngine::Ask { .. } | FromEngine::Over { .. }) {
            // A question is asked as soon as it is there. (Still in a hurry if it is
            // answered for you.)
            self.hold_until = now;
        }
    }

    /// The card table is on screen (not the setup page or the text view).
    pub(super) fn on_table(&self) -> bool {
        self.handle.is_some() && !self.classic
    }

    fn running(&self) -> bool {
        self.handle.is_some() && self.over.is_none() && self.failed.is_none()
    }

    /// Sets the question's controls to the bot's suggestion.
    fn reset_controls(&mut self) {
        match &self.ask {
            Some(Ask::Pick {
                options, suggested, ..
            }) => {
                self.picks = (0..options.len()).map(|k| suggested.contains(&k)).collect();
            }
            Some(Ask::Number { suggested, .. }) => self.number = *suggested,
            Some(Ask::Attack {
                attackers,
                suggested,
                ..
            }) => {
                self.attack_target = suggested.first().map(|s| s.1).unwrap_or(0);
                self.attacks = attackers
                    .iter()
                    .map(|(id, _)| suggested.iter().find(|s| s.0 == *id).map(|s| s.1))
                    .collect();
            }
            Some(Ask::Block {
                attackers,
                blockers,
                suggested,
            }) => {
                self.block_sel = attackers.first().map(|a| a.0);
                self.blocks = blockers
                    .iter()
                    .map(|(id, _, _)| suggested.iter().find(|s| s.0 == *id).map(|s| s.1))
                    .collect();
            }
            _ => {}
        }
    }
}

/// "{G}" etc. as a coloured label.
fn pool_label(ui: &mut Ui, pool: &[u8; 6]) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Mana pool:");
        if pool.iter().all(|&n| n == 0) {
            ui.label(RichText::new("empty").weak());
        }
        for (c, &n) in pool.iter().enumerate() {
            if n > 0 {
                ui.label(
                    RichText::new(format!("{}x{{{}}}", n, POOL_NAMES[c]))
                        .strong()
                        .color(MANA[c]),
                );
            }
        }
    });
}

/// You control a creature that could attack this turn.
fn can_attack(v: &GameView) -> bool {
    v.perms.iter().any(|x| x.ctrl == v.seat && x.creature && !x.tapped && !x.sick)
}

/// The attackers at you that nothing blocks have the power to finish you: "Skip to my turn"
/// stops for that. (Trample aside.)
fn deadly_attack(v: &GameView, blocked: &std::collections::HashSet<u32>) -> bool {
    let free: Vec<&PermView> = v
        .perms
        .iter()
        .filter(|x| x.attacking && x.attack_target == Some(v.seat) && x.ctrl != v.seat && !blocked.contains(&x.id))
        .collect();
    // (Half of a double striker's damage is dealt by then.)
    if v.phase.starts_with("After first-strike damage") {
        let coming: i32 = free.iter().map(|x| x.p.max(0) as i32).sum();
        return coming > 0 && v.players.get(v.seat).is_some_and(|p| coming >= p.life);
    }
    finishes_you(v, &free)
}

/// The damage an unblocked attacker deals: its power, twice with double strike.
fn hits_for(x: &PermView) -> i32 {
    let twice = x.keywords.contains("double strike");
    x.p.max(0) as i32 * if twice { 2 } else { 1 }
}

/// These attackers, unblocked, take the rest of your life, or bring one commander's damage to
/// 21. (With two commanders in a deck, the higher count so far is taken.)
fn finishes_you(v: &GameView, free: &[&PermView]) -> bool {
    let Some(me) = v.players.get(v.seat) else { return false };
    let so_far = |owner: usize| {
        me.commander_damage
            .iter()
            .filter_map(|d| d.split_once(" from P"))
            .filter(|(_, from)| from.parse() == Ok(owner))
            .filter_map(|(n, _)| n.parse::<i32>().ok())
            .max()
            .unwrap_or(0)
    };
    let coming: i32 = free.iter().map(|x| hits_for(x)).sum();
    coming > 0
        && (coming >= me.life
            || free.iter().any(|x| x.commander && hits_for(x) > 0 && so_far(x.owner) + hits_for(x) >= 21))
}

/// You hold a land you may still play: too easily forgotten for one tap to end the turn.
fn land_drop_left(actions: &[ActOption]) -> bool {
    actions.iter().any(|a| a.label.starts_with("Play land"))
}

/// Nothing you'd decide on has changed between two views: the permanents (and which are
/// tapped), your hand, and everyone's life.
fn same_table(a: &GameView, b: &GameView) -> bool {
    let perms = |v: &GameView| v.perms.iter().map(|x| (x.id, x.tapped)).collect::<Vec<_>>();
    let life = |v: &GameView| v.players.iter().map(|p| p.life).collect::<Vec<_>>();
    let hand = |v: &GameView| v.players.get(v.seat).map(|p| p.hand.clone());
    perms(a) == perms(b) && life(a) == life(b) && hand(a) == hand(b)
}

/// "Whenever a creature you control becomes tapped, ..." (Hawkeye's Bow), or a card that
/// cares about crewing itself.
fn cares_about_tapping(text: &str) -> bool {
    let t = text.to_lowercase();
    ["becomes tapped", "become tapped", "becomes crewed", "crews a vehicle"].iter().any(|k| t.contains(k))
}

/// Crewing a vehicle ("Crew Dependable Quinjet (taps creatures with power 4)").
fn is_crew(a: &ActOption) -> bool {
    a.perm.is_some() && a.label.starts_with("Crew ")
}

/// All you could do is crew vehicles, and none could attack or block any more: your attack is
/// declared, or it is an opponent's turn and no attack is on you, or they are tapped. (A vehicle on the table stopped the game at every end step.)
fn only_crew(actions: &[ActOption], v: &GameView) -> bool {
    let mut can = actions.iter().filter(|a| a.payable || a.auto_ok).peekable();
    let attacked = v.perms.iter().any(|x| x.attacking && x.attack_target == Some(v.seat));
    let tapped = |a: &ActOption| v.perms.iter().any(|x| Some(x.id) == a.perm && x.tapped);
    // Your own attack is declared: too late for a vehicle to join it.
    let late = v.active != v.seat || v.perms.iter().any(|x| x.attacking && x.ctrl == v.seat);
    late && can.peek().is_some() && can.all(|a| is_crew(a) && (!attacked || tapped(a)))
}

/// A step where stopping seldom matters, although you hold something you could cast. Not
/// quiet: anyone's attack, blocks (if something does block; your own attack always), and an
/// opponent's end step. (Your main phases, an attack on you and your combat tricks ask in
/// their own windows.)
fn quiet_step(phase: &str, v: &GameView) -> bool {
    // An opponent's attack that nothing blocks: you could answer it when it was declared.
    let unblocked = v.active != v.seat && !v.perms.iter().any(|x| x.blocking);
    if phase == "After blockers (combat tricks)" {
        return unblocked;
    }
    let Some((step, _)) = phase.split_once(" (P") else {
        return false;
    };
    const STEPS: [&str; 10] = [
        "Upkeep",
        "Draw step",
        "Precombat main phase",
        "Beginning of combat",
        "Declare attackers step",
        "Declare blockers step",
        "First-strike damage step",
        "Combat damage step",
        "End of combat step",
        "Postcombat main phase",
    ];
    if !STEPS.contains(&step) {
        return v.active == v.seat && step == "End step";
    }
    let declared = matches!(step, "Declare attackers step" | "Declare blockers step");
    !(declared && v.perms.iter().any(|x| x.attacking)) || step == "Declare blockers step" && unblocked
}

/// A log line showing a bot's hidden cards or the AI's reasoning (shown only with "show the
/// bots' hands"; bug reports keep every line).
fn private_to_a_bot(line: &str, seat: usize, players: usize) -> bool {
    (0..players).filter(|&o| o != seat).any(|o| {
        line.contains(&format!("AI P{} ", o))
            || line.contains(&format!("P{} opening hand", o))
            || line.contains(&format!("P{} draws ", o))
            || line.contains(&format!("P{} puts ", o)) && line.contains("on the bottom")
            || line.contains(&format!("P{} life", o)) && line.contains("hand before the draw")
            || line.contains(&format!("P{} holds ", o))
    })
}

/// A test hook for screenshots and checks: open the Play tab and start a game with this
/// seed as soon as the opponents are ready. Browser storage `clo-autoplay` = "seed" (deck
/// list text in `clo-autoplay-deck`), or on the desktop MSH_AUTOPLAY = "seed" (a deck file
/// in MSH_AUTOPLAY_DECK). Without a deck, the Deck Builder's deck plays.
fn autoplay_hook() -> Option<(u64, Option<String>)> {
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    let (seed, deck) = {
        let s = web_sys::window()?.local_storage().ok()??;
        (
            s.get_item("clo-autoplay").ok()??,
            s.get_item("clo-autoplay-deck").ok().flatten(),
        )
    };
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    let (seed, deck) = (
        std::env::var("MSH_AUTOPLAY").ok()?,
        std::env::var("MSH_AUTOPLAY_DECK")
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok()),
    );
    Some((seed.trim().parse().ok()?, deck))
}

fn now_secs() -> u64 {
    web_time::SystemTime::now()
        .duration_since(web_time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The game as text (for a report when the engine can no longer dump it).
fn view_text(v: &GameView) -> String {
    let mut s = format!("Round {}, active P{}, {}\n", v.round, v.active, v.phase);
    for (p, pl) in v.players.iter().enumerate() {
        s += &format!(
            "\nP{} {} - life {}, poison {}, alive {}, hand {} ({}), library {}\n  graveyard: {}\n  exile: {}\n",
            p,
            pl.name,
            pl.life,
            pl.poison,
            pl.alive,
            pl.hand_count,
            pl.hand.join("; "),
            pl.library,
            pl.graveyard.join("; "),
            pl.exile.join("; ")
        );
        for x in v.perms.iter().filter(|x| x.ctrl == p) {
            s += &format!("  {:?}\n", x);
        }
    }
    s
}

impl GuiApp {
    /// "New game". With a game going, which can't be got back, it asks for a second tap.
    fn new_game_button(&mut self, ui: &mut Ui) -> bool {
        let going = self.play.over.is_none() && self.play.view.as_ref().is_some_and(|v| v.round > 0);
        if !going || !self.play.new_armed {
            let hit = ui.button("New game").clicked();
            self.play.new_armed = hit && going;
            return hit && !going;
        }
        // "Keep playing" stands where the tap was, so a double tap ends nothing.
        if ui.button("Keep playing").clicked() {
            self.play.new_armed = false;
        }
        let end = ui.button(RichText::new("End this game").color(BAD)).clicked();
        if end {
            // ("Game started ..." stayed at the foot of the setup page.)
            self.status.clear();
        }
        end
    }

    /// The test hook (`autoplay_hook`), read on the first frame: switches to the Play tab.
    pub(super) fn play_autoplay(&mut self) {
        if self.play.autoplay_read {
            return;
        }
        self.play.autoplay_read = true;
        if let Some((seed, deck)) = autoplay_hook() {
            if let Some(text) = deck {
                self.deck = Deck::from_text("autoplay deck", &text, &self.db);
            }
            self.play.autoplay_seed = Some(seed);
            self.tab = super::Tab::Play;
        }
    }

    /// Reads what the engine sent.
    fn play_poll(&mut self, ctx: &egui::Context) {
        self.play.keep_guard(ctx);
        self.play_hint_poll(ctx);
        if let Some(h) = self.play.hint.as_mut() {
            if let Some(rx) = &h.rx {
                if let Ok(r) = rx.try_recv() {
                    h.result = Some(r);
                    h.rx = None;
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(250));
                }
            }
        }
        if let Some(rx) = &self.play.opps_job {
            if let Ok(d) = rx.try_recv() {
                let n = d.len().max(1);
                self.play.pick = [0 % n, 1 % n, 2 % n];
                self.play.opps = Some(d);
                self.play.opps_job = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        self.play.events.clear();
        if self.play.pump_next {
            // An answer was just sent: draw one frame that shows it went (the browser
            // replays the game in `pump`, which holds the page for a moment), then play on.
            self.play.pump_next = false;
            ctx.request_repaint();
        } else if let Some(h) = &self.play.handle {
            h.pump();
            while let Ok(m) = h.rx.try_recv() {
                self.play.inbox.push_back(m);
            }
        }
        while let Some(mut m) = self.play.next_message(ctx, self.settings.play_pace) {
            // A player who is out has no name in the view any more: keep the one they had.
            if let FromEngine::Ask { view, .. } | FromEngine::Over { view, .. } | FromEngine::Step { view, .. } = &mut m {
                for (k, p) in view.players.iter_mut().enumerate().filter(|(_, p)| p.name.is_empty()) {
                    if let Some(old) = self.play.view.as_ref().and_then(|v| v.players.get(k)) {
                        p.name = old.name.clone();
                    }
                }
            }
            self.play.note_events(&m, &self.db, self.settings.play_pace, ctx.input(|i| i.time));
            match m {
                FromEngine::Step { view, .. } => {
                    self.play.note_changes(&view);
                    self.play.set_view(*view);
                }
                FromEngine::Ask {
                    ask,
                    view,
                    edits_ok,
                } => {
                    self.play.log.extend(view.new_log.iter().cloned());
                    self.play.note_changes(&view);
                    let every = self.settings.play_every_step;
                    self.play.crew_pays = view.perms.iter().any(|x| {
                        x.ctrl == view.seat && self.db.get(&x.name).is_some_and(|c| cares_about_tapping(&c.oracle_text))
                    });
                    if let Some(a) = self.play.auto_answer(&ask, &view, every) {
                        self.play.set_view(*view);
                        if let Some(h) = &self.play.handle {
                            let _ = h.tx.send(ToEngine::Answer(a.clone()));
                            self.play.sent.push(a);
                        }
                        continue;
                    }
                    // "Skip to my turn": pass the opponents' windows and stops for you.
                    if self.play.skip_to_mine {
                        if view.active == view.seat || deadly_attack(&view, &self.play.blocked) {
                            self.play.skip_to_mine = false;
                        } else {
                            let auto = match &ask {
                                Ask::Act { window: true, .. } => Some(Answer::Pass),
                                Ask::Continue { .. } => Some(Answer::Continue),
                                _ => None,
                            };
                            if let Some(a) = auto {
                                self.play.set_view(*view);
                                if let Some(h) = &self.play.handle {
                                    let _ = h.tx.send(ToEngine::Answer(a.clone()));
                                    self.play.sent.push(a);
                                }
                                continue;
                            }
                        }
                    }
                    self.play.update_recap(&view);
                    self.play.set_view(*view);
                    self.play.changed_at = Some(ctx.input(|i| i.time));
                    self.play.ask = Some(ask);
                    self.play.guard(ctx);
                    self.play.edits_ok = edits_ok;
                    self.play.menu = None;
                    self.play.inspect = None;
                    self.play.hint = None;
                    self.play.play_hint = None;
                    self.play.reset_controls();
                }
                FromEngine::Dump { text, answers } => {
                    if self.play.hint.as_ref().is_some_and(|h| h.wait_dump) {
                        self.start_hint(answers.clone());
                    }
                    if self.play.play_hint.as_ref().is_some_and(|h| h.wait_dump) {
                        self.start_play_hint(answers.clone());
                    }
                    if self.play.report_wait {
                        self.play.report_wait = false;
                        self.save_report(&text, answers);
                    }
                }
                FromEngine::Over {
                    winner,
                    view,
                    transcript,
                } => {
                    self.play.log.extend(view.new_log.iter().cloned());
                    self.play.note_changes(&view);
                    self.play.set_view(*view);
                    self.play.over = Some(winner);
                    self.play.hurry = false;
                    self.play.changed_at = Some(ctx.input(|i| i.time));
                    self.play.inspect = None;
                    self.save_game_record(winner, &transcript);
                    self.play.transcript = transcript;
                    self.play.ask = None;
                }
                FromEngine::Failed(msg) => {
                    self.play.failed = Some(msg);
                    self.play.inspect = None;
                    self.play.ask = None;
                }
            }
        }
        if self.play.running() && self.play.ask.is_none() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
    }

    fn play_send(&mut self, a: Answer) {
        if self.play.guarded {
            return;
        }
        // Any answer (from any view or key) ends a half-done Concede, so a later question
        // never opens on "Yes, concede".
        self.play.concede_armed = false;
        self.play.new_armed = false;
        self.play.set_bot_phase(&a);
        // A cost asked for right after a question you said yes to is that question's cost.
        match &self.play.ask {
            Some(Ask::YesNo { prompt, suggested })
                if a == Answer::Yes(true) || (a == Answer::Auto && *suggested) =>
            {
                self.play.pay_for = Some(prompt.clone())
            }
            // Tapping a land by hand: still the same cost.
            Some(Ask::Pay { .. }) if !matches!(a, Answer::Auto | Answer::Cancel) => {}
            _ => self.play.pay_for = None,
        }
        // "Opt can't be played right now" was about the question just answered.
        self.status.clear();
        self.play.bot_from = self.play.bot_phase.as_ref().map(|b| (b.0, self.play.log.len()));
        self.play.tapped = None;
        self.play.pick_list = false;
        self.play.recap_open = false;
        self.play.seen = self.play.view.clone();
        if let Some(v) = self.play.view.as_ref().filter(|v| v.active == v.seat) {
            self.play.recap_next = (self.play.log.len(), v.round);
        }
        // An opened card's buttons (and a menu's) are answers to this question only: left
        // open, a tap on one would have answered a later question.
        self.play.inspect = None;
        self.play.menu = None;
        if let Some(h) = &self.play.handle {
            let _ = h.tx.send(ToEngine::Answer(a.clone()));
            self.play.pump_next = cfg!(all(target_arch = "wasm32", target_os = "unknown"));
            self.play.sent.push(a);
            self.play.ask = None;
        }
    }

    fn start_game(&mut self) {
        let Some(opps) = &self.play.opps else { return };
        if opps.is_empty() {
            return;
        }
        let mut decks = vec![(self.deck.name.clone(), self.deck.to_text())];
        for &k in &self.play.pick {
            let d = &opps[k % opps.len()];
            decks.push((d.name.clone(), d.to_text()));
        }
        let setup = Setup {
            seed: self.play.seed,
            seat: 0,
            opts: self.play.opts.clone(),
            rules: self.rules.clone(),
            decks,
            looked: Default::default(),
        };
        let handle = start(setup.clone(), self.db.clone());
        if self.settings.play_opts != self.play.opts {
            self.settings.play_opts = self.play.opts.clone();
            self.save_settings();
        }
        let opps_keep = self.play.opps.take();
        let job = self.play.opps_job.take();
        let (seed, opts, pick) = (self.play.seed, self.play.opts.clone(), self.play.pick);
        self.play = PlayState {
            handle: Some(handle),
            setup: Some(setup),
            opps: opps_keep,
            opps_job: job,
            seed,
            opts,
            pick,
            autoplay_read: true,
            ..Default::default()
        };
        self.status = "Game started: you are P0 (bottom). Tap lands for mana, then cast.".into();
    }

    /// Saves a finished game to `games/` in the data folder: its seed, decks and every
    /// answer replay it exactly, which is what the decision review works from
    /// (`playtest::review`, `examples/decision_review`).
    fn save_game_record(&mut self, winner: usize, answers: &[Answer]) {
        let Some(setup) = self.play.setup.clone() else {
            return;
        };
        let player = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "player".into());
        let rec = crate::playtest::review::GameRecord {
            version: crate::playtest::review::RECORD_VERSION,
            player,
            date: crate::ratings::today(),
            app: env!("CARGO_PKG_VERSION").into(),
            sim: crate::playtest::simvalues::SIM_VERSION,
            winner,
            report: Report {
                note: String::new(),
                setup,
                answers: answers.to_vec(),
            },
        };
        let dir = self.data_dir.join("games");
        let path = dir.join(format!(
            "game-{}-{}.json",
            crate::ratings::today(),
            now_secs() % 1_000_000
        ));
        if let Ok(text) = serde_json::to_string(&rec) {
            if crate::vfs::create_dir_all(&dir)
                .and_then(|_| crate::vfs::write(&path, text))
                .is_ok()
            {
                self.status = format!("Game saved for review: {}", path.display());
            }
        }
    }

    /// Writes the bug report file (`answers`: the engine's record, which replays the game).
    fn save_report(&mut self, dump: &str, answers: Vec<Answer>) {
        let Some(setup) = self.play.setup.clone() else {
            return;
        };
        let report = Report {
            note: self.play.report_note.clone(),
            setup,
            answers,
        };
        let text = report_text(&report, self.play.ask.as_ref(), dump, &self.play.log);
        let dir = self.data_dir.join("bug_reports");
        let path = dir.join(format!(
            "report-{}-{}.txt",
            crate::ratings::today(),
            now_secs() % 100_000
        ));
        self.play.report_status =
            match crate::vfs::create_dir_all(&dir).and_then(|_| crate::vfs::write(&path, text)) {
                Ok(()) => {
                    self.play.report_open = false;
                    self.play.report_note.clear();
                    format!("Saved {} - send this file to Claude.", path.display())
                }
                Err(e) => format!("Couldn't save the report: {}", e),
            };
        self.status = self.play.report_status.clone();
    }

    /// Asks the engine for its record of the answers so far; the deep hint starts when it
    /// arrives (`start_hint`).
    fn request_hint(&mut self) {
        let Some(ask) = self.play.ask.clone() else { return };
        let Some(h) = &self.play.handle else { return };
        if h.tx.send(ToEngine::Dump).is_err() {
            return;
        }
        self.play.hint = Some(HintRun {
            opts: crate::playtest::review::hint_options(&ask),
            ask,
            wait_dump: true,
            done: Default::default(),
            cancel: Default::default(),
            started: None,
            rx: None,
            result: None,
            failed: None,
        });
    }

    /// Plays out every option of the pending question from the position the answers so far
    /// reach: on the web workers in the browser, on a thread on the desktop.
    fn start_hint(&mut self, answers: Vec<Answer>) {
        let Some(setup) = self.play.setup.clone() else { return };
        let Some(h) = self.play.hint.as_mut() else { return };
        h.wait_dump = false;
        let report = Report {
            note: String::new(),
            setup,
            answers,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (opts, done, cancel) = (h.opts.clone(), h.done.clone(), h.cancel.clone());
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        {
            let ms = (HINT_SECS * 1000) as u32;
            if !crate::webjobs::hint(&self.coll, &self.rules, &report, &opts, HINT_MAX, ms, done, cancel, tx) {
                h.failed = Some("The deep hint needs the browser's background workers, which didn't start here.".into());
                return;
            }
        }
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        {
            let db = self.db.clone();
            crate::par::spawn(move || {
                let deadline = web_time::Instant::now() + std::time::Duration::from_secs(HINT_SECS);
                let r = crate::playtest::review::deep_hint(&report, &db, &opts, HINT_MAX, Some(deadline), &done, &cancel);
                let _ = tx.send(r);
            });
        }
        h.started = Some(web_time::Instant::now());
        h.rx = Some(rx);
    }

    /// The deep hint's row under a question: its button, its progress, or its answer. Only
    /// for one-of-several choices and yes/no questions.
    pub(super) fn hint_row(&mut self, ui: &mut Ui) {
        let Some(ask) = self.play.ask.clone() else { return };
        if !matches!(&ask, Ask::Pick { max: 1, .. } | Ask::YesNo { .. }) {
            return;
        }
        let mine = self.play.hint.as_ref().is_some_and(|h| h.ask == ask);
        if !mine {
            let b = ui
                .button("Deep hint")
                .on_hover_text(format!(
                    "Plays each option out with the bots, up to {} times each in about {} s, and shows how often each one won. The opponents' hands are reshuffled first, so the hint doesn't see their cards.",
                    HINT_MAX, HINT_SECS
                ));
            if b.clicked() {
                self.request_hint();
            }
            return;
        }
        let h = self.play.hint.as_ref().unwrap();
        if let Some(f) = &h.failed {
            ui.label(RichText::new(f).small().color(WARN));
            return;
        }
        match &h.result {
            None => {
                let secs = h.started.map_or(0.0, |t| t.elapsed().as_secs_f32());
                let f = (secs / HINT_SECS as f32).clamp(0.0, 1.0);
                let games = h.done.load(std::sync::atomic::Ordering::Relaxed);
                let mut stop = false;
                ui.horizontal(|ui| {
                    ui.add(
                        egui::ProgressBar::new(f)
                            .desired_width(ui.available_width().min(300.0))
                            .text(format!("Deep hint: {} games", games)),
                    );
                    stop = ui.button("Stop").clicked();
                });
                if stop {
                    self.play.hint = None;
                }
            }
            Some((wins, n)) => {
                if *n == 0 {
                    ui.label(RichText::new("Deep hint: no play-outs finished.").small().weak());
                    return;
                }
                let pct = |w: u32| 100.0 * w as f32 / *n as f32;
                let mut order: Vec<usize> = (0..wins.len()).collect();
                order.sort_by(|&a, &b| wins[b].cmp(&wins[a]));
                let short = |l: &str| -> String {
                    let l = l.trim();
                    if l.chars().count() > 46 {
                        format!("{}...", l.chars().take(44).collect::<String>())
                    } else {
                        l.to_string()
                    }
                };
                let noise = 100.0 * (0.25 / *n as f32).sqrt();
                let gap = order.get(1).map_or(100.0, |&b| pct(wins[order[0]]) - pct(wins[b]));
                ui.label(
                    RichText::new(format!(
                        "Deep hint ({} play-outs each, ± {:.0}%){}",
                        n,
                        noise,
                        if gap < 2.0 * noise { ": too close to call" } else { ":" }
                    ))
                    .small()
                    .strong(),
                );
                for &k in order.iter().take(4) {
                    let line = format!("{:>3.0}%  {}", pct(wins[k]), short(&h.opts[k].0));
                    let t = RichText::new(line).small().monospace();
                    ui.label(if k == order[0] && gap >= 2.0 * noise { t.color(GOOD) } else { t });
                }
            }
        }
    }

    fn request_report(&mut self) {
        if self.play.running() && self.play.ask.is_some() {
            // The engine answers with a full dump and its record of the answers.
            if let Some(h) = &self.play.handle {
                let _ = h.tx.send(ToEngine::Dump);
                self.play.report_wait = true;
                self.play.report_status = "Collecting the game state...".into();
            }
        } else {
            let dump = self.play.view.as_ref().map(view_text).unwrap_or_default();
            let answers = if self.play.over.is_some() {
                self.play.transcript.clone()
            } else {
                self.play.sent.clone()
            };
            let dump = match &self.play.failed {
                Some(f) => format!("ENGINE CRASH: {}\n\n{}", f, dump),
                None => dump,
            };
            self.save_report(&dump, answers);
        }
    }

    /// The Play tab.
    pub(super) fn play_tab(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let skipped = self.play.hurry || self.play.pump_next;
        self.play_poll(&ctx);
        self.effects_begin(&ctx, skipped);
        if self.play.handle.is_none() {
            self.central(ui, "play_setup", |this, ui| {
                // Scrolls, so Start game is never below the fold on a phone, and the
                // options wrap at the screen edge instead of running off it.
                ScrollArea::vertical()
                    .id_salt("play_setup_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if Self::narrow(ui) {
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                        }
                        this.play_setup(ui)
                    });
            });
            return;
        }
        if self.play.classic {
            Panel::right("play_side")
                .resizable(true)
                .default_size(440.0)
                .show(ui, |ui| {
                    if ui
                        .button(RichText::new("Table view").strong())
                        .on_hover_text("The game drawn as a card table")
                        .clicked()
                    {
                        self.play.classic = false;
                        self.play.new_armed = false;
                    }
                    self.play_side(ui)
                });
            egui::CentralPanel::default().show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("play_board")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.play_board(ui));
            });
            self.play_hint_window(&ctx, ctx.content_rect());
        } else {
            self.play_table(ui);
            self.effects_end(ui);
        }
        if self.play.report_open {
            let mut open = true;
            egui::Window::new("Report a bug")
                .open(&mut open)
                .default_width(460.0)
                .show(&ctx, |ui| {
                    ui.label(
                        "Describe what went wrong (what you expected, what happened). The report \
                         also saves the full log, every zone and permanent, the pending question, \
                         the decks, the seed and all your answers, so the game can be replayed to \
                         this exact moment.",
                    );
                    ui.add(
                        egui::TextEdit::multiline(&mut self.play.report_note)
                            .desired_rows(5)
                            .desired_width(f32::INFINITY),
                    );
                    if self.play.report_wait {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Collecting the game state...");
                        });
                    } else if ui.button(RichText::new("Save report").strong()).clicked() {
                        self.request_report();
                    }
                    if !self.play.report_status.is_empty() {
                        ui.label(RichText::new(&self.play.report_status).small());
                    }
                });
            if !open {
                self.play.report_open = false;
            }
        }
    }

    fn play_setup(&mut self, ui: &mut Ui) {
        // Wrap long lines (a phone's tab body otherwise extends past the screen).
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        super::page_title(ui, "Play a game by hand");
        super::home::help(
            ui,
            "Play your deck by hand against your real table, peer-level decks or the simulated league.",
            "You play the deck from the Deck Builder (seat P0) against three simulated league opponents, with the same rules engine as the Playtest Lab. You tap your own mana; every other decision of yours is asked in the side panel, and the bot's suggestion is always shown. If something looks wrong, press \"Report bug\".",
        );
        ui.add_space(8.0);
        ui.label(format!(
            "Your deck: {} ({} cards{})",
            self.deck.name,
            self.deck.total_count(&self.rules),
            self.deck
                .commander
                .as_ref()
                .map(|c| format!(", commander {}", c))
                .unwrap_or_else(|| ", no commander".into())
        ));
        if self.play.seed == 0 {
            self.play.seed = now_secs() % 1_000_000;
        }
        if self.play.opps.is_none() && self.play.opps_job.is_none() {
            let (db, rules) = (self.db.clone(), self.rules.clone());
            let table = self.table.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            let list = move || {
                // Your real table first (the players you meet), then the peer-level decks,
                // then the simulated league.
                let mut d: Vec<Deck> = table
                    .next_decks(&db)
                    .into_iter()
                    .map(|(who, mut deck)| {
                        deck.name = format!("{} - your table", who);
                        deck
                    })
                    .collect();
                d.extend(crate::table::peer_decks(&db).into_iter().map(|mut deck| {
                    deck.name = "peer-level deck".into();
                    deck
                }));
                d.extend(crate::opponents::decks(
                    &db,
                    &rules,
                    crate::ranking::GAUNTLET_SEEDS[0],
                ));
                let _ = tx.send(d);
            };
            // In the browser the season is simulated on a worker first (the list then
            // finds it cached); elsewhere it is all one background job.
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            let list = if crate::webjobs::workers() > 0 {
                let seed = crate::ranking::GAUNTLET_SEEDS[0];
                crate::webjobs::season(&self.db, &self.coll, &self.rules, seed, move |_| list());
                None
            } else {
                Some(list)
            };
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            let list = Some(list);
            if let Some(list) = list {
                crate::par::spawn(list);
            }
            self.play.opps_job = Some(rx);
        }
        let ctx = ui.ctx().clone();
        self.play_poll(&ctx);
        match &self.play.opps {
            None => {
                let now = ui.ctx().input(|i| i.time);
                let since = *self.play.opps_since.get_or_insert(now);
                ui.horizontal_wrapped(|ui| {
                    ui.spinner();
                    ui.label(format!(
                        "Simulating the league's opponent decks: {:.0} s so far{}. Only the first \
                         time; the result is kept.",
                        now - since,
                        if cfg!(target_arch = "wasm32") { ", usually 1 to 2 minutes" } else { "" }
                    ));
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
            Some(opps) if opps.is_empty() => {
                ui.label(RichText::new("No opponent decks for these league rules.").color(BAD));
            }
            Some(opps) => {
                let names: Vec<String> = opps
                    .iter()
                    .map(|d| {
                        format!(
                            "{} ({})",
                            d.commander.clone().unwrap_or_else(|| d.name.clone()),
                            d.name
                        )
                    })
                    .collect();
                let narrow = Self::narrow(ui);
                for k in 0..3 {
                    // A phone: a short label, so "Start game" stays on the first screen.
                    ui.horizontal(|ui| {
                        ui.label(if narrow { format!("P{}", k + 1) } else { format!("Opponent P{}:", k + 1) });
                        let cur = self.play.pick[k] % names.len();
                        let w = ui.available_width().min(380.0);
                        egui::ComboBox::from_id_salt(("play_opp", k))
                            .selected_text(&names[cur])
                            .truncate()
                            .width(w)
                            .show_ui(ui, |ui| {
                                for (i, n) in names.iter().enumerate() {
                                    ui.selectable_value(&mut self.play.pick[k], i, n);
                                }
                            });
                    });
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            let tougher = &mut self.play.opts.tougher_bots;
            ui.label("Opponents play:");
            ui.selectable_value(tougher, false, "Normal");
            ui.selectable_value(tougher, true, "Tougher");
            if *tougher {
                ui.label(
                    RichText::new("They try moves out before choosing, so their turns take longer.")
                        .small()
                        .weak(),
                );
            }
        });
        // Start comes before the options, so on a phone it is on the first screen.
        ui.add_space(8.0);
        let ready =
            self.play.opps.as_ref().is_some_and(|o| !o.is_empty()) && self.deck.commander.is_some();
        if ui
            .add_enabled(
                ready,
                egui::Button::new(RichText::new("Start game").strong()),
            )
            .clicked()
        {
            self.start_game();
        }
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label("Seed:");
            ui.add(egui::DragValue::new(&mut self.play.seed));
            if ui.button("New seed").clicked() {
                self.play.seed = now_secs() % 1_000_000;
            }
        });
        ui.checkbox(
            &mut self.play.opts.auto_mana,
            "Pay costs automatically (no manual tapping)",
        );
        ui.checkbox(
            &mut self.play.opts.stop_on_bot_spells,
            "Stop when a bot casts a spell",
        );
        ui.checkbox(
            &mut self.play.opts.step_bot_turns,
            "Stop when a bot attacks and at the end of each bot turn",
        );
        ui.checkbox(
            &mut self.play.opts.stop_every_window,
            "Ask at every instant-speed window (even with nothing to cast)",
        );
        if ui
            .checkbox(
                &mut self.settings.play_every_step,
                "Stop at every step I could act in (otherwise only where it tends to matter)",
            )
            .changed()
        {
            self.save_settings();
        }
        self.effects_row(ui);
        ui.checkbox(
            &mut self.play.opts.show_bot_hands,
            "Show the bots' hands (for checking the AI)",
        );
        if self.deck.commander.is_none() {
            ui.label(RichText::new("Pick a commander in the Deck Builder first.").color(WARN));
        }
        if ready {
            if let Some(seed) = self.play.autoplay_seed.take() {
                self.play.seed = seed;
                self.start_game();
            }
        }
    }

    // ------------------------------------------------------------ the side panel

    fn play_side(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            if ui
                .button(RichText::new("Report bug").strong().color(BAD))
                .on_hover_text("Save the log, the full game state and your answers to a file")
                .clicked()
            {
                self.play.report_open = true;
                self.play.report_status.clear();
            }
            if self.new_game_button(ui) {
                // Dropping the channels ends the engine thread.
                let (opps, seed, opts, pick) = (
                    self.play.opps.take(),
                    now_secs() % 1_000_000,
                    self.play.opts.clone(),
                    self.play.pick,
                );
                self.play = PlayState {
                    opps,
                    seed,
                    opts,
                    pick,
                    autoplay_read: true,
                    ..Default::default()
                };
                return;
            }
            if let Some(s) = &self.play.setup {
                ui.label(RichText::new(format!("seed {}", s.seed)).small().weak());
            }
        });
        ui.separator();
        if let Some(w) = self.play.over {
            let text = if w == 0 {
                "You won!".to_string()
            } else if w >= 8 {
                "The game is a draw.".to_string()
            } else {
                format!("P{} won.", w)
            };
            ui.heading(RichText::new(text).color(if w == 0 { GOOD } else { WARN }));
        }
        if let Some(f) = &self.play.failed {
            ui.label(
                RichText::new(format!(
                    "The engine stopped with an error: {}. Please press Report bug.",
                    f
                ))
                .color(BAD),
            );
        }
        self.question(ui);
        ui.separator();
        self.mana_panel(ui);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Log");
            ui.add(
                egui::TextEdit::singleline(&mut self.play.log_filter)
                    .hint_text("filter")
                    .desired_width(140.0),
            );
        });
        let filter = self.play.log_filter.to_lowercase();
        let (seat, players) = self
            .play
            .view
            .as_ref()
            .map_or((0, 4), |v| (v.seat, v.players.len()));
        let open = self.play.opts.show_bot_hands;
        ScrollArea::vertical()
            .id_salt("play_log")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for l in self
                    .play
                    .log
                    .iter()
                    .filter(|l| open || !private_to_a_bot(l, seat, players))
                    .filter(|l| filter.is_empty() || l.to_lowercase().contains(&filter))
                {
                    let c = if l.contains("[manual edit]") {
                        WARN
                    } else if l.starts_with("P0") || l.contains(" P0 ") {
                        Color32::from_rgb(200, 220, 255)
                    } else {
                        Color32::GRAY
                    };
                    ui.label(RichText::new(l).small().color(c));
                }
            });
    }

    fn question(&mut self, ui: &mut Ui) {
        let Some(ask) = self.play.ask.clone() else {
            if self.play.running() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("The bots are playing...");
                });
            }
            return;
        };
        let phase = self
            .play
            .view
            .as_ref()
            .map(|v| format!("Round {} - P{}'s turn - {}", v.round, v.active, v.phase));
        // (The table's turn bar says it already.)
        if let Some(p) = phase.filter(|_| self.play.classic) {
            ui.label(RichText::new(p).small().weak());
        }
        let seat = self.play.view.as_ref().map_or(0, |v| v.seat);
        match ask {
            Ask::Mulligan {
                hand,
                mulligans,
                suggest_keep,
            } => {
                ui.label(
                    RichText::new(format!("Opening hand (mulligans so far: {})", mulligans))
                        .strong(),
                );
                for c in &hand {
                    ui.label(format!("  {}", c));
                }
                ui.label(
                    RichText::new(format!(
                        "Bot would {}",
                        if suggest_keep { "keep" } else { "mulligan" }
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    if ui.button("Keep").clicked() {
                        self.play_send(Answer::Yes(true));
                    }
                    if ui.button("Mulligan").clicked() {
                        self.play_send(Answer::Yes(false));
                    }
                });
            }
            Ask::Act {
                phase,
                actions,
                window,
                ..
            } => {
                ui.label(RichText::new(&phase).strong());
                if actions.is_empty() {
                    ui.label(RichText::new("Nothing you can do right now.").weak());
                }
                let mut chosen = None;
                ScrollArea::vertical()
                    .id_salt("play_actions")
                    .max_height(300.0)
                    .show(ui, |ui| {
                        for (k, a) in actions.iter().enumerate() {
                            ui.horizontal(|ui| {
                                let label = recap::action_label(a, true);
                                let b = ui.add_enabled(
                                    a.payable,
                                    egui::Button::new(RichText::new(label).color(if a.payable {
                                        GOOD
                                    } else {
                                        Color32::GRAY
                                    })),
                                );
                                let b = if a.payable {
                                    b
                                } else {
                                    b.on_disabled_hover_text(format!(
                                        "Tap {} more first (or use Auto-tap)",
                                        a.missing
                                    ))
                                };
                                if b.clicked() {
                                    chosen = Some(Answer::Pick(vec![k]));
                                }
                                if !a.payable {
                                    ui.label(
                                        RichText::new(format!("needs {}", a.missing))
                                            .small()
                                            .color(WARN),
                                    );
                                }
                                if !a.payable && a.auto_ok && super::small_btn(ui, "Auto-tap").clicked()
                                {
                                    chosen = Some(Answer::AutoTap(k));
                                }
                            });
                        }
                    });
                ui.horizontal(|ui| {
                    let pass = if window { "Pass" } else { "End phase" };
                    if ui.button(RichText::new(pass).strong()).clicked() {
                        chosen = Some(Answer::Pass);
                    }
                    let bot = if window {
                        "Let the bot decide"
                    } else {
                        "Let the bot play this phase"
                    };
                    if ui.button(bot).clicked() {
                        chosen = Some(Answer::Auto);
                    }
                    self.play_hint_button(ui, "What should I play?");
                    // Conceding ends the game: a second tap confirms (on a phone the button is
                    // finger-sized and sits next to the bot button).
                    if self.play.concede_armed {
                        ui.add_space(8.0);
                        if ui
                            .button(RichText::new("Yes, concede").color(BAD))
                            .clicked()
                        {
                            chosen = Some(Answer::Concede);
                        }
                        if super::small_btn(ui, "Keep playing").clicked() {
                            self.play.concede_armed = false;
                        }
                    } else {
                        ui.add_space(8.0);
                        if super::small_btn(ui, "Concede").clicked() {
                            self.play.concede_armed = true;
                        }
                    }
                });
                if let Some(a) = chosen {
                    self.play_send(a);
                }
            }
            Ask::Pick {
                prompt,
                options,
                min,
                max,
                suggested,
                ..
            } => {
                ui.label(RichText::new(recap::tidy_prompt(&prompt, seat)).strong());
                if (min, max) != (1, 1) {
                    let how = if min == max {
                        format!("Choose {}", min)
                    } else if min == 0 {
                        format!("Choose up to {}, or none", max)
                    } else {
                        format!("Choose {} to {}", min, max)
                    };
                    ui.label(RichText::new(how).small());
                }
                if self.play.picks.len() != options.len() {
                    self.play.picks = vec![false; options.len()];
                }
                ScrollArea::vertical()
                    .id_salt("play_pick")
                    .max_height(300.0)
                    .show(ui, |ui| {
                        // Short answers (colours, odd or even) side by side, longer ones a line each.
                        let short = max == 1 && options.iter().all(|o| o.chars().count() <= 10);
                        let mut list = |ui: &mut Ui| {
                            for (k, o) in options.iter().enumerate() {
                                let mark = if suggested.contains(&k) {
                                    "  (bot)"
                                } else {
                                    ""
                                };
                                if max == 1 {
                                    if ui
                                        .selectable_label(self.play.picks[k], format!("{}{}", recap::tidy_option(o), mark))
                                        .clicked()
                                    {
                                        let was = self.play.picks[k];
                                        self.play.picks.iter_mut().for_each(|p| *p = false);
                                        self.play.picks[k] = !was;
                                    }
                                } else {
                                    ui.checkbox(&mut self.play.picks[k], format!("{}{}", recap::tidy_option(o), mark));
                                }
                            }
                        };
                        if short {
                            ui.horizontal_wrapped(list);
                        } else {
                            list(ui);
                        }
                    });
                let n = self.play.picks.iter().filter(|&&p| p).count();
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(n >= min && n <= max, egui::Button::new("OK"))
                        .clicked()
                    {
                        let v = (0..options.len()).filter(|&k| self.play.picks[k]).collect();
                        self.play_send(Answer::Pick(v));
                    }
                    if ui.button("Bot's choice").clicked() {
                        self.play_send(Answer::Auto);
                    }
                });
                self.hint_row(ui);
            }
            Ask::YesNo { prompt, suggested } => {
                ui.label(RichText::new(recap::tidy_prompt(&prompt, seat)).strong());
                ui.label(
                    RichText::new(format!(
                        "Bot would say {}",
                        if suggested { "yes" } else { "no" }
                    ))
                    .small()
                    .weak(),
                );
                ui.horizontal(|ui| {
                    if ui.button("Yes").clicked() {
                        self.play_send(Answer::Yes(true));
                    }
                    if ui.button("No").clicked() {
                        self.play_send(Answer::Yes(false));
                    }
                });
                self.hint_row(ui);
            }
            Ask::Number {
                prompt,
                min,
                max,
                suggested,
            } => {
                ui.label(RichText::new(recap::tidy_prompt(&prompt, seat)).strong());
                if Self::narrow(ui) {
                    // A phone: no slider to drag to an exact number.
                    let mut n = self.play.number as f32;
                    let range = min as f32..=max as f32;
                    ui.horizontal(|ui| {
                        super::stepper(ui, &mut n, range, 1.0, |v| format!("{:.0}", v));
                        if max - min > 3 {
                            for (label, to) in [("Least", min), ("Most", max)] {
                                if ui.button(label).clicked() {
                                    n = to as f32;
                                }
                            }
                        }
                    });
                    self.play.number = n.round() as _;
                } else {
                    ui.add(egui::Slider::new(&mut self.play.number, min..=max));
                }
                ui.label(
                    RichText::new(format!("Bot would choose {}", suggested))
                        .small()
                        .weak(),
                );
                if ui.button("OK").clicked() {
                    let n = self.play.number;
                    self.play_send(Answer::Num(n));
                }
            }
            Ask::Attack {
                attackers,
                defenders,
                ..
            } => {
                ui.label(RichText::new("Declare attackers").strong());
                if self.play.attacks.len() != attackers.len() {
                    self.play.attacks = vec![None; attackers.len()];
                }
                for (k, (_, desc)) in attackers.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(desc);
                        let cur = match self.play.attacks[k] {
                            Some(d) => defenders.get(d).cloned().unwrap_or_default(),
                            None => "doesn't attack".into(),
                        };
                        egui::ComboBox::from_id_salt(("play_att", k))
                            .selected_text(cur)
                            .width(200.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.play.attacks[k],
                                    None,
                                    "doesn't attack",
                                );
                                for (d, name) in defenders.iter().enumerate() {
                                    ui.selectable_value(&mut self.play.attacks[k], Some(d), name);
                                }
                            });
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Attack").strong()).clicked() {
                        let v = attackers
                            .iter()
                            .zip(&self.play.attacks)
                            .filter_map(|((id, _), d)| d.map(|d| (*id, d)))
                            .collect();
                        self.play_send(Answer::Attacks(v));
                    }
                    if ui.button("No attack").clicked() {
                        self.play_send(Answer::Attacks(Vec::new()));
                    }
                    if ui.button("Bot's attack").clicked() {
                        self.play_send(Answer::Auto);
                    }
                });
                ui.label(
                    RichText::new("Pre-set to what the bot would do.")
                        .small()
                        .weak(),
                );
            }
            Ask::Block {
                attackers,
                blockers,
                ..
            } => {
                ui.label(RichText::new("Declare blockers").strong());
                for (_, a) in &attackers {
                    ui.label(RichText::new(format!("Attacking: {}", a)).color(BAD));
                }
                if self.play.blocks.len() != blockers.len() {
                    self.play.blocks = vec![None; blockers.len()];
                }
                for (k, (_, desc, can)) in blockers.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(desc);
                        let name = |id: u32| {
                            attackers
                                .iter()
                                .find(|a| a.0 == id)
                                .map(|a| a.1.clone())
                                .unwrap_or_default()
                        };
                        let cur = match self.play.blocks[k] {
                            Some(id) => name(id),
                            None => "doesn't block".into(),
                        };
                        egui::ComboBox::from_id_salt(("play_blk", k))
                            .selected_text(cur)
                            .width(220.0)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut self.play.blocks[k],
                                    None,
                                    "doesn't block",
                                );
                                for &a in can {
                                    ui.selectable_value(&mut self.play.blocks[k], Some(a), name(a));
                                }
                            });
                    });
                }
                ui.horizontal(|ui| {
                    if ui.button(RichText::new("Block").strong()).clicked() {
                        let v = blockers
                            .iter()
                            .zip(&self.play.blocks)
                            .filter_map(|((id, _, _), a)| a.map(|a| (*id, a)))
                            .collect();
                        self.play_send(Answer::Blocks(v));
                    }
                    if ui.button("No blocks").clicked() {
                        self.play_send(Answer::Blocks(Vec::new()));
                    }
                    if ui.button("Bot's blocks").clicked() {
                        self.play_send(Answer::Auto);
                    }
                });
                ui.label(
                    RichText::new("Pre-set to what the bot would do.")
                        .small()
                        .weak(),
                );
            }
            Ask::Pay {
                prompt,
                cost,
                missing,
                auto_ok,
            } => {
                ui.label(RichText::new(recap::tidy_prompt(&prompt, seat)).strong());
                ui.label(format!("Cost {} - still needed: {}", cost, missing));
                ui.label(
                    RichText::new("Tap mana below (or click your lands on the board).")
                        .small()
                        .weak(),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(auto_ok, egui::Button::new("Auto-tap the rest"))
                        .clicked()
                    {
                        self.play_send(Answer::Auto);
                    }
                    if ui.button("Cancel").clicked() {
                        self.play_send(Answer::Cancel);
                    }
                });
            }
            Ask::Continue { prompt } => {
                ui.label(RichText::new(recap::tidy_prompt(&prompt, seat)).strong());
                if ui.button("Continue").clicked() {
                    self.play_send(Answer::Continue);
                }
            }
        }
    }

    fn mana_panel(&mut self, ui: &mut Ui) {
        let Some(v) = self.play.view.clone() else {
            return;
        };
        pool_label(ui, &v.pool);
        let can_tap = self.play.edits_ok && self.play.ask.is_some();
        if v.sources.is_empty() {
            ui.label(RichText::new("No untapped mana sources.").small().weak());
            return;
        }
        let mut send = None;
        egui::CollapsingHeader::new("Tap mana")
            .default_open(true)
            .show(ui, |ui| {
                for s in &v.sources {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(&s.name).small());
                        for c in 0..6u8 {
                            if s.colors & (1 << c) == 0 {
                                continue;
                            }
                            let txt = if s.amount > 1 {
                                format!("{}x{{{}}}", s.amount, POOL_NAMES[c as usize])
                            } else {
                                format!("{{{}}}", POOL_NAMES[c as usize])
                            };
                            if ui
                                .add_enabled(
                                    can_tap,
                                    egui::Button::new(RichText::new(txt).color(MANA[c as usize]))
                                        .small(),
                                )
                                .clicked()
                            {
                                send = Some(Answer::Tap { id: s.id, color: c });
                            }
                        }
                        if let Some((fee, made)) = s.filter {
                            ui.label(
                                RichText::new(format!("filter: pay {{{}}}, make {} of", fee, made))
                                    .small(),
                            );
                            for c in 0..5u8 {
                                if ui
                                    .add_enabled(
                                        can_tap,
                                        egui::Button::new(
                                            RichText::new(format!(
                                                "{{{}}}",
                                                POOL_NAMES[c as usize]
                                            ))
                                            .color(MANA[c as usize]),
                                        )
                                        .small(),
                                    )
                                    .clicked()
                                {
                                    send = Some(Answer::Filter {
                                        id: s.id,
                                        colors: vec![c; made as usize],
                                    });
                                }
                            }
                        }
                    });
                }
            });
        if let Some(a) = send {
            self.play_send(a);
        }
    }

    // ------------------------------------------------------------ the board

    fn play_board(&mut self, ui: &mut Ui) {
        let Some(v) = self.play.view.clone() else {
            ui.label("Starting...");
            return;
        };
        let n = v.players.len();
        // Opponents across the top, you at the bottom.
        ui.columns(n.saturating_sub(1).max(1), |cols| {
            for (k, p) in (0..n).filter(|&p| p != v.seat).enumerate() {
                if let Some(ui) = cols.get_mut(k) {
                    self.player_area(ui, &v, p);
                }
            }
        });
        ui.separator();
        self.player_area(ui, &v, v.seat);
    }

    fn player_area(&mut self, ui: &mut Ui, v: &GameView, p: usize) {
        let pl = &v.players[p];
        let me = p == v.seat;
        let head = format!(
            "P{} {}{} - life {}{}",
            p,
            pl.name,
            if v.active == p { " (active)" } else { "" },
            pl.life,
            if pl.poison > 0 {
                format!(", poison {}", pl.poison)
            } else {
                String::new()
            }
        );
        ui.label(RichText::new(head).strong().color(if !pl.alive {
            Color32::DARK_GRAY
        } else if me {
            Color32::from_rgb(200, 220, 255)
        } else {
            Color32::WHITE
        }));
        let mut life = pl.life;
        if me || self.play.edits_ok {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "hand {} · library {} · graveyard {} · exile {}",
                        pl.hand_count,
                        pl.library,
                        pl.graveyard.len(),
                        pl.exile.len()
                    ))
                    .small(),
                );
                if self.play.edits_ok {
                    ui.label(RichText::new("life:").small());
                    if ui.add(egui::DragValue::new(&mut life)).changed() {
                        self.play_send(Answer::Edit(Edit::SetLife { player: p, life }));
                    }
                }
            });
        } else {
            ui.label(
                RichText::new(format!(
                    "hand {} · library {} · graveyard {} · exile {}",
                    pl.hand_count,
                    pl.library,
                    pl.graveyard.len(),
                    pl.exile.len()
                ))
                .small(),
            );
        }
        if !pl.commander_damage.is_empty() {
            ui.label(
                RichText::new(format!(
                    "commander damage: {}",
                    pl.commander_damage.join(", ")
                ))
                .small()
                .color(WARN),
            );
        }
        if !pl.command.is_empty() {
            ui.label(
                RichText::new(format!(
                    "command zone: {}",
                    pl.command
                        .iter()
                        .map(|(n, tax)| if *tax > 0 {
                            format!("{} (tax {})", n, tax)
                        } else {
                            n.clone()
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                ))
                .small(),
            );
        }
        let perms: Vec<PermView> = v.perms.iter().filter(|x| x.ctrl == p).cloned().collect();
        for (title, sel) in [("Creatures", 0), ("Other permanents", 1), ("Lands", 2)] {
            let row: Vec<&PermView> = perms
                .iter()
                .filter(|x| match sel {
                    0 => x.creature,
                    1 => !x.creature && !x.land,
                    _ => x.land && !x.creature,
                })
                .collect();
            if row.is_empty() {
                continue;
            }
            ui.label(RichText::new(title).small().weak());
            ui.horizontal_wrapped(|ui| {
                for x in row {
                    self.perm_chip(ui, v, x);
                }
            });
        }
        if !pl.hand.is_empty() {
            ui.label(
                RichText::new(if me { "Your hand" } else { "Hand" })
                    .small()
                    .weak(),
            );
            ui.horizontal_wrapped(|ui| {
                for (k, name) in pl.hand.iter().enumerate() {
                    self.hand_chip(ui, p, k, name, me);
                }
            });
        }
        ui.collapsing(
            format!(
                "Graveyard ({}) / exile ({})",
                pl.graveyard.len(),
                pl.exile.len()
            ),
            |ui| {
                for (k, name) in pl.graveyard.iter().enumerate() {
                    let r = ui.label(RichText::new(format!("gy: {}", name)).small());
                    let r = self.zoom_by_name(r, name);
                    self.zone_menu(r, Loc::Graveyard(p, k), name);
                }
                for (k, name) in pl.exile.iter().enumerate() {
                    let r = ui.label(RichText::new(format!("exile: {}", name)).small());
                    let r = self.zoom_by_name(r, name);
                    self.zone_menu(r, Loc::Exile(p, k), name);
                }
            },
        );
        ui.add_space(6.0);
    }

    fn zoom_by_name(&mut self, resp: egui::Response, name: &str) -> egui::Response {
        let base = name.split(" (").next().unwrap_or(name).trim();
        match self.db.get(base).cloned() {
            Some(card) => self.with_zoom(resp, &card, None),
            None => resp,
        }
    }

    fn perm_chip(&mut self, ui: &mut Ui, v: &GameView, x: &PermView) {
        let mut text = x.name.clone();
        if x.creature {
            text += &format!(" {}/{}", x.p, x.t);
        }
        if x.planeswalker {
            text += &format!(" [{}]", x.loyalty);
        }
        if x.counters != 0 {
            text += &format!(" ({:+} counters)", x.counters);
        }
        if x.other_counters != 0 && !x.planeswalker {
            text += &format!(" ({} other)", x.other_counters);
        }
        if x.damage > 0 {
            text += &format!(" dmg {}", x.damage);
        }
        if x.attacking {
            text += " ⚔";
        }
        if x.blocking {
            text += " 🛡";
        }
        let mut rt = RichText::new(text).small();
        if x.tapped {
            rt = rt.italics().color(Color32::GRAY);
        } else if x.sick {
            rt = rt.color(Color32::from_rgb(170, 170, 200));
        }
        if x.commander {
            rt = rt.strong();
        }
        let resp = ui.add(egui::Button::new(rt).selected(x.attacking || x.blocking));
        let mut hover = format!(
            "{}{}{}",
            if x.tapped { "tapped" } else { "untapped" },
            if x.sick { ", summoning sick" } else { "" },
            if x.keywords.is_empty() {
                String::new()
            } else {
                format!(", {}", x.keywords)
            }
        );
        if x.token {
            hover += ", token";
        }
        let resp = resp.on_hover_text(hover);
        let resp = self.zoom_by_name(resp, &x.name);
        // Clicking your own mana source taps it (one colour: right away).
        let me = x.ctrl == v.seat;
        let can = self.play.edits_ok && self.play.ask.is_some();
        if resp.clicked() && me && can && !x.tapped {
            if let Some(s) = v.sources.iter().find(|s| s.id == x.id) {
                let colors: Vec<u8> = (0..6).filter(|&c| s.colors & (1 << c) != 0).collect();
                if colors.len() == 1 {
                    self.play_send(Answer::Tap {
                        id: x.id,
                        color: colors[0],
                    });
                } else {
                    self.status =
                        "This source makes several colours: choose one under \"Tap mana\".".into();
                }
            }
        }
        if can {
            let id = x.id;
            let name = x.name.clone();
            let srcs: Vec<SourceView> = if me {
                v.sources.iter().filter(|s| s.id == id).cloned().collect()
            } else {
                Vec::new()
            };
            let mut send = None;
            resp.context_menu(|ui| {
                ui.label(RichText::new(&name).strong());
                for s in &srcs {
                    for c in 0..6u8 {
                        if s.colors & (1 << c) != 0
                            && ui
                                .button(format!("Tap for {{{}}}", POOL_NAMES[c as usize]))
                                .clicked()
                        {
                            send = Some(Answer::Tap { id, color: c });
                            ui.close();
                        }
                    }
                }
                ui.separator();
                ui.label(RichText::new("Fix the game state").small().weak());
                let mut edit = |e: Edit, label: &str, ui: &mut Ui| {
                    if ui.button(label).clicked() {
                        send = Some(Answer::Edit(e));
                        ui.close();
                    }
                };
                edit(Edit::Tap { id }, "Tap / untap", ui);
                edit(
                    Edit::Counters {
                        id,
                        plus: 1,
                        other: 0,
                    },
                    "+1/+1 counter",
                    ui,
                );
                edit(
                    Edit::Counters {
                        id,
                        plus: -1,
                        other: 0,
                    },
                    "Remove a +1/+1 counter",
                    ui,
                );
                edit(
                    Edit::Counters {
                        id,
                        plus: 0,
                        other: 1,
                    },
                    "Other counter (loyalty, lore...) +1",
                    ui,
                );
                edit(
                    Edit::Counters {
                        id,
                        plus: 0,
                        other: -1,
                    },
                    "Other counter -1",
                    ui,
                );
                for (to, label) in [
                    (Dest::Hand, "To owner's hand"),
                    (Dest::Graveyard, "To graveyard"),
                    (Dest::Exile, "To exile"),
                    (Dest::LibraryTop, "To top of library"),
                    (Dest::LibraryBottom, "To bottom of library"),
                ] {
                    edit(
                        Edit::Move {
                            from: Loc::Perm(id),
                            to,
                        },
                        label,
                        ui,
                    );
                }
            });
            if let Some(a) = send {
                self.play_send(a);
            }
        }
    }

    fn hand_chip(&mut self, ui: &mut Ui, p: usize, k: usize, name: &str, me: bool) {
        let resp = ui.add(egui::Button::new(RichText::new(name).small()));
        let resp = self.zoom_by_name(resp, name);
        if me && resp.clicked() {
            // Do this card's first action (the engine asks for mana if the pool is short).
            if let Some(Ask::Act { actions, .. }) = &self.play.ask {
                if let Some(k) = actions
                    .iter()
                    .position(|a| a.card.as_deref() == Some(name) && (a.payable || !a.auto_ok))
                    .or_else(|| actions.iter().position(|a| a.card.as_deref() == Some(name)))
                {
                    self.play_send(Answer::Pick(vec![k]));
                }
            }
        }
        self.zone_menu(resp, Loc::Hand(p, k), name);
    }

    /// Right-click menu to move a card between zones (sandbox).
    fn zone_menu(&mut self, resp: egui::Response, from: Loc, name: &str) {
        if !(self.play.edits_ok && self.play.ask.is_some()) {
            return;
        }
        let mut send = None;
        let auto = match (&self.play.ask, from) {
            (Some(Ask::Act { actions, .. }), Loc::Hand(..)) => actions
                .iter()
                .position(|a| a.card.as_deref() == Some(name) && a.auto_ok),
            _ => None,
        };
        resp.context_menu(|ui| {
            ui.label(RichText::new(name).strong());
            if let Some(k) = auto {
                if ui.button("Auto-tap and play it").clicked() {
                    send = Some(Answer::AutoTap(k));
                    ui.close();
                }
            }
            ui.separator();
            ui.label(RichText::new("Fix the game state").small().weak());
            for (to, label) in [
                (Dest::Battlefield, "Put onto the battlefield"),
                (Dest::Hand, "To hand"),
                (Dest::Graveyard, "To graveyard"),
                (Dest::Exile, "To exile"),
                (Dest::LibraryTop, "To top of library"),
                (Dest::LibraryBottom, "To bottom of library"),
            ] {
                if ui.button(label).clicked() {
                    send = Some(Answer::Edit(Edit::Move { from, to }));
                    ui.close();
                }
            }
        });
        if let Some(a) = send {
            self.play_send(a);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::playtest::human::{PermView, PlayerView, StackView};

    fn view(active: usize, phase: &str) -> GameView {
        GameView { round: 3, active, seat: 0, phase: phase.into(), ..Default::default() }
    }

    fn act(phase: &str, window: bool) -> Ask {
        Ask::Act { phase: phase.into(), actions: Vec::new(), window, suggested: None }
    }

    fn edict() -> Ask {
        Ask::Pick {
            prompt: "sacrifice a creature".into(),
            options: vec!["A".into(), "B".into()],
            min: 1,
            max: 1,
            suggested: vec![0],
            perms: Vec::new(),
        }
    }

    /// Keeping on pressing Space through the bots' moves never answers the question that
    /// comes up under it; stopping for a moment does.
    #[test]
    fn hurrying_never_answers_the_next_question() {
        let ctx = egui::Context::default();
        let mut p = PlayState { hurry: true, ..Default::default() };
        let mut frame = |p: &mut PlayState, time: f64, press: bool, asked: bool| {
            let key = |pressed| egui::Event::Key {
                key: egui::Key::Space,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            let events = if press { vec![key(true), key(false)] } else { Vec::new() };
            let input = egui::RawInput { time: Some(time), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                p.keep_guard(ui.ctx());
                if asked {
                    p.guard(ui.ctx());
                }
            });
            out.textures_delta.clear();
            p.guarded
        };
        // Tapping fast, and at an easier pace.
        for (start, gap) in [(1.0, 0.25), (20.0, 0.6)] {
            p.hurry = true;
            assert!(frame(&mut p, start, true, true), "the question comes up");
            for k in 1..=8 {
                assert!(frame(&mut p, start + gap * k as f64, true, false), "press {k}, {gap} s apart");
            }
            assert!(!frame(&mut p, start + gap * 8.0 + 1.0, true, false), "a press after a pause counts");
        }
        // Nobody was hurrying: the first press counts.
        assert!(!frame(&mut p, 40.0, false, true));
    }

    #[test]
    fn quiet_steps_never_hide_a_chance_that_matters() {
        let window = |v: &GameView, every| {
            PlayState::default().auto_answer(&act(&v.phase, true), v, every)
        };
        // Quiet: an opponent's upkeep and main phase, and steps without an attack.
        for step in ["Upkeep", "Precombat main phase", "Declare attackers step", "End of combat step"] {
            let v = view(1, &format!("{} (P1's turn)", step));
            assert_eq!(window(&v, false), Some(Answer::Pass), "{step}");
            assert_eq!(window(&v, true), None, "{step}: stop at every step");
        }
        // A spell or ability to answer always asks.
        let mut v = view(1, "Upkeep (P1's turn)");
        v.stack.push(StackView::default());
        assert_eq!(window(&v, false), None);
        // Attackers and blockers declared, on you or on somebody else, on any turn.
        for active in [0, 1] {
            for step in ["Declare attackers step", "Declare blockers step"] {
                let mut v = view(active, &format!("{} (P{}'s turn)", step, active));
                v.perms.push(PermView { ctrl: active, attacking: true, attack_target: Some(2), ..Default::default() });
                // Nothing blocks an opponent's attack: they asked at the attack already.
                let once = active == 1 && step == "Declare blockers step";
                assert_eq!(window(&v, false), once.then_some(Answer::Pass), "{step} P{active}");
                v.perms.push(PermView { ctrl: 2, blocking: true, ..Default::default() });
                assert_eq!(window(&v, false), None, "{step} P{active}, blocked");
            }
        }
        // The end of an opponent's turn, and the windows of your own combat and defence.
        for phase in ["End step (P1's turn)", "End of P1's turn", "Before blockers"] {
            assert_eq!(window(&view(1, phase), false), None, "{phase}");
        }
        let tricks = "After blockers (combat tricks)";
        assert_eq!(window(&view(0, tricks), false), None, "your own attack");
        let mut v = view(1, tricks);
        assert_eq!(window(&v, false), Some(Answer::Pass), "nothing blocks");
        assert_eq!(window(&v, true), None, "stop at every step");
        v.perms.push(PermView { blocking: true, ..Default::default() });
        assert_eq!(window(&v, false), None);
    }

    #[test]
    fn crewing_alone_stops_only_for_an_attack_on_you() {
        let crew = ActOption { label: "Crew Dependable Quinjet (taps creatures with power 4)".into(), payable: true, perm: Some(3), ..Default::default() };
        let answer = |actions: Vec<ActOption>, v: &GameView, every| {
            let ask = Ask::Act { phase: v.phase.clone(), actions, window: true, suggested: None };
            PlayState::default().auto_answer(&ask, v, every)
        };
        let mut v = view(1, "End of P1's turn");
        assert_eq!(answer(vec![crew.clone()], &v, false), Some(Answer::Pass));
        assert_eq!(answer(vec![crew.clone()], &v, true), None, "stop at every step");
        let ask = Ask::Act { phase: v.phase.clone(), actions: vec![crew.clone()], window: true, suggested: None };
        let mut bow = PlayState { crew_pays: true, ..Default::default() };
        assert_eq!(bow.auto_answer(&ask, &v, false), None, "tapping a creature does something");
        assert!(cares_about_tapping("Whenever equipped creature becomes tapped, it deals 1 damage to each opponent."));
        assert!(!cares_about_tapping("Flying\nCrew 4 (Tap any number of creatures you control with total power 4 or more: This Vehicle becomes an artifact creature until end of turn.)"));
        let cast = ActOption { label: "Cast Opt".into(), payable: true, ..Default::default() };
        assert_eq!(answer(vec![crew.clone(), cast], &v, false), None, "a spell too");
        v.phase = "Declare attackers step (P1's turn)".into();
        v.perms.push(PermView { ctrl: 1, attacking: true, attack_target: Some(2), ..Default::default() });
        assert_eq!(answer(vec![crew.clone()], &v, false), Some(Answer::Pass), "somebody else's attack");
        v.perms[0].attack_target = Some(0);
        assert_eq!(answer(vec![crew.clone()], &v, false), None, "it could block");
        v.perms.push(PermView { id: 3, tapped: true, ..Default::default() });
        assert_eq!(answer(vec![crew.clone()], &v, false), Some(Answer::Pass), "tapped, it can't");
        v.perms.clear();
        v.stack.push(StackView::default());
        assert_eq!(answer(vec![crew.clone()], &v, false), None, "something to answer");
        let mut mine = view(0, "Before combat");
        assert_eq!(answer(vec![crew.clone()], &mine, false), None, "your own turn");
        mine.phase = "Before blockers".into();
        mine.perms.push(PermView { attacking: true, attack_target: Some(1), ..Default::default() });
        assert_eq!(answer(vec![crew], &mine, false), Some(Answer::Pass), "too late to attack with it");
    }

    #[test]
    fn an_empty_second_main_phase_ends_the_turn() {
        let ask = |ok| {
            let mut a = act("Main phase 2", false);
            if let Ask::Act { actions, .. } = &mut a {
                actions.push(ActOption { payable: ok, ..Default::default() });
            }
            a
        };
        let v = view(0, "Main phase 2");
        let mut s = PlayState { seen: Some(view(0, "Main phase 1")), ..Default::default() };
        assert_eq!(s.auto_answer(&ask(false), &v, false), Some(Answer::Pass));
        assert_eq!(s.auto_answer(&ask(false), &v, true), None, "stop at every step");
        let mut crew = ask(true);
        if let Ask::Act { actions, .. } = &mut crew {
            actions[0] = ActOption { label: "Crew Dependable Quinjet (taps creatures with power 4)".into(), perm: Some(3), ..actions[0].clone() };
        }
        assert_eq!(s.auto_answer(&crew, &v, false), Some(Answer::Pass), "no attack left to crew for");
        // (With a creature out, the button in the first main phase said "To combat".)
        let one = GameView { perms: vec![PermView { creature: true, ..Default::default() }], ..view(0, "Main phase 1") };
        s = PlayState { seen: Some(one), crew_pays: true, ..Default::default() };
        assert_eq!(s.auto_answer(&crew, &v, false), None, "tapping a creature does something");
        s.crew_pays = false;
        assert_eq!(s.auto_answer(&crew, &v, false), Some(Answer::Pass));
        // With nobody to attack with, "End turn" in the first main phase meant this one too.
        let me = |hand: &[&str]| PlayerView { hand: hand.iter().map(|h| h.to_string()).collect(), ..Default::default() };
        let bear = PermView { creature: true, ..Default::default() };
        let table = |phase, hand: &[&str], perms: Vec<PermView>| GameView { players: vec![me(hand)], perms, ..view(0, phase) };
        let two = table("Main phase 2", &["Opt"], vec![]);
        s.seen = Some(table("Main phase 1", &["Opt"], vec![]));
        assert_eq!(s.auto_answer(&ask(true), &two, false), Some(Answer::Pass));
        assert_eq!(s.auto_answer(&ask(true), &two, true), None, "stop at every step");
        let mut land = ask(true);
        if let Ask::Act { actions, .. } = &mut land {
            actions[0].label = "Play land: Forest".into();
        }
        assert_eq!(s.auto_answer(&land, &two, false), None, "a land still to play");
        let drew = table("Main phase 2", &["Opt", "Forest"], vec![]);
        assert_eq!(s.auto_answer(&ask(true), &drew, false), None, "a card drawn in between");
        s.seen = Some(table("Main phase 1", &["Opt"], vec![bear.clone()]));
        let kept = table("Main phase 2", &["Opt"], vec![bear]);
        assert_eq!(s.auto_answer(&ask(true), &kept, false), None, "the button said To combat");
        s.seen = Some(view(0, "Main phase 1"));
        s.bot_from = Some((v.round, 0));
        assert_eq!(s.auto_answer(&ask(false), &v, false), None, "see what the bot did");
        s.bot_from = None;
        s.seen = Some(v.clone());
        assert_eq!(s.auto_answer(&ask(false), &v, false), None, "you just played something");
    }

    #[test]
    fn skipping_stops_for_a_deadly_attack() {
        let hit = |p| PermView { id: 7, ctrl: 1, p, attacking: true, attack_target: Some(0), ..Default::default() };
        let v = |p| GameView {
            players: vec![PlayerView { life: 5, ..Default::default() }],
            perms: vec![hit(p)],
            ..view(1, "Declare attackers step (P1's turn)")
        };
        assert!(deadly_attack(&v(5), &Default::default()));
        assert!(!deadly_attack(&v(4), &Default::default()));
        assert!(!deadly_attack(&v(5), &[7].into()), "it is blocked");
        let mut w = v(3);
        w.perms[0].keywords = "flying, double strike".into();
        assert!(deadly_attack(&w, &Default::default()), "three twice");
        w.phase = "After first-strike damage (combat tricks)".into();
        assert!(!deadly_attack(&w, &Default::default()), "three more");
        // 14 commander damage from P1 already, and 7 more.
        w = v(7);
        w.players[0] = PlayerView { life: 40, commander_damage: vec!["14 from P1".into()], ..Default::default() };
        w.perms[0].owner = 1;
        assert!(!deadly_attack(&w, &Default::default()));
        w.perms[0].commander = true;
        assert!(deadly_attack(&w, &Default::default()));
    }

    #[test]
    fn a_lost_game_says_when_and_why() {
        let mut s = PlayState::default();
        let mut v = view(1, "End step");
        v.round = 12;
        v.players = vec![PlayerView::default(), PlayerView { alive: true, ..Default::default() }];
        v.new_log = vec!["R7 *** P0 is ELIMINATED in round 7 (P1's turn): combat damage by P1 | life -3".into()];
        s.note_changes(&v);
        assert_eq!(s.out_round[0], Some((7, "combat damage from P1".to_string())));
        assert_eq!(s.out_round[1], None);
    }

    #[test]
    fn the_bot_answers_only_within_the_phase_it_was_given() {
        let mut s = PlayState::default();
        s.ask = Some(act("Main phase 2", false));
        s.view = Some(view(0, "Main phase 2"));
        s.set_bot_phase(&Answer::Auto);
        assert_eq!(s.auto_answer(&edict(), &view(0, "Main phase 2"), false), Some(Answer::Auto));
        // An opponent's edict on their turn is yours to answer, with no question in between.
        assert_eq!(s.auto_answer(&edict(), &view(1, "Main phase 1"), true), None);
        assert_eq!(s.auto_answer(&edict(), &view(1, "Main phase 2"), true), None);
        // One response left to the bot hands over nothing else.
        s.ask = Some(act("Upkeep (P1's turn)", true));
        s.view = Some(view(1, "Upkeep (P1's turn)"));
        s.set_bot_phase(&Answer::Auto);
        assert_eq!(s.auto_answer(&edict(), &view(1, "Upkeep (P1's turn)"), false), None);
        // But the bot pays for what it cast there.
        let pay = |prompt: &str| Ask::Pay { prompt: prompt.into(), cost: "{W}".into(), missing: "{W}".into(), auto_ok: true };
        let v = view(1, "Upkeep (P1's turn)");
        s.set_bot_phase(&Answer::Auto);
        assert_eq!(s.auto_answer(&pay("Pay for Panther Pounce"), &v, false), Some(Answer::Auto));
        assert_eq!(s.auto_answer(&edict(), &v, false), None);
        assert_eq!(s.auto_answer(&pay("Pay for Panther Pounce"), &v, false), None, "after another question it's yours");
        // And chooses for it, not for a spell of yours or an opponent's.
        let target = |card: &str| {
            let Ask::Pick { options, min, max, suggested, perms, .. } = edict() else { unreachable!() };
            Ask::Pick { prompt: format!("{}: Choose a target", card), options, min, max, suggested, perms }
        };
        let on = |ctrl, name: &str| StackView { ctrl, name: name.into(), ability: false };
        let mut stack = view(1, "Upkeep (P1's turn)");
        stack.stack = vec![on(0, "Opt")];
        s.view = Some(stack.clone());
        stack.stack.extend([on(0, "Panther Pounce"), on(1, "Burn")]);
        for (card, says) in [("Panther Pounce", Some(Answer::Auto)), ("Opt", None), ("Burn", None)] {
            s.set_bot_phase(&Answer::Auto);
            assert_eq!(s.auto_answer(&target(card), &stack, false), says, "{card}");
        }
        s.view = Some(v.clone());
        s.set_bot_phase(&Answer::Auto);
        assert_eq!(s.auto_answer(&pay("Pay a cost"), &v, false), None, "not a spell of its own");
        s.set_bot_phase(&Answer::Auto);
        assert_eq!(s.auto_answer(&pay("Pay for Opt"), &view(2, "Upkeep (P2's turn)"), false), None);
        s.set_bot_phase(&Answer::Pass);
        assert_eq!(s.auto_answer(&pay("Pay for Opt"), &v, false), None, "you passed");
    }
}
