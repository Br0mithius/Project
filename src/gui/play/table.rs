//! The Play tab's table view: the game drawn as a card table. Opponents across the top,
//! your battlefield, mat and hand along the bottom, a turn bar between them, and a card
//! preview and the log on the right. Every click maps onto an answer the engine already
//! takes (`playtest::human::Answer`), so the rules engine is the same one the text view
//! and the simulator use.
//!
//! - A card you can play now glows (green: the mana is in your pool; amber: it can be paid
//!   by tapping your lands for you). Click it to play it; several options open a menu.
//! - Click a land or mana rock to tap it for mana (a menu when it makes several colours).
//! - Attacking: click an opponent's mat to aim, click a player, then your creatures.
//! - Blocking: click an attacker, then the creature that blocks it.
//! - Everything else (targets, yes/no, numbers, mulligans, paying) opens a panel over the
//!   table.

mod board;
mod hand;
mod hud;
mod layout;
pub(super) mod tile;

use std::collections::HashSet;
use super::*;
use crate::gui::events::Step;
use crate::gui::theme::{self, Tone};
use crate::gui::{gfx, small_btn};
use hud::Plate;
use layout::{main_button, pick_button, side_button};
use crate::card::Card;
use crate::gui::cards::{CARD_RATIO, CardLook, card_widget, paint_card};
use crate::gui::token_art::{TokenArtDb, token_card};
use egui::{Align2, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

/// Something clicked on the table this frame (handled once drawing is done).
enum Click {
    /// A card in hand: (slot, name).
    Hand(usize, String),
    /// Your commander in the command zone.
    Command(String),
    Perm(u32),
    Send(Answer),
}

/// A small menu opened by a click: labelled answers.
#[derive(Clone)]
pub(super) struct Menu {
    title: String,
    items: Vec<(String, Answer)>,
    pos: Pos2,
}

/// A card opened to read, over the table: the card itself and, when it can do something
/// now, those actions as buttons.
#[derive(Clone)]
pub(super) struct Inspect {
    card: Card,
    /// Which object it is: a second tap on the same one does its only action.
    key: String,
    /// A line about the object itself ("P2 · tapped · attached to ...").
    note: String,
    items: Vec<(String, Answer)>,
}

const GLOW_PAY: Color32 = Color32::from_rgb(92, 240, 140);
const GLOW_AUTO: Color32 = Color32::from_rgb(255, 196, 70);
const SELECT: Color32 = Color32::from_rgb(255, 236, 96);
/// Which of the turn track's steps a phase's name means.
fn step_index(phase: &str) -> Option<usize> {
    Some(match events::step_of(phase)? {
        Step::Upkeep => 0,
        Step::Draw => 1,
        Step::Main1 => 2,
        Step::Combat => 3,
        Step::Attackers => 4,
        Step::Blockers => 5,
        Step::Main2 => 6,
        Step::End => 7,
    })
}

/// Your attack once blocks are set: "Blocks are set: 3 unblocked, for 10". `blocked` are the
/// attackers blocked in this combat, their blockers still there or not.
fn unblocked(v: &GameView, blocked: &HashSet<u32>) -> String {
    let mine: Vec<&PermView> = v.perms.iter().filter(|x| x.attacking && x.ctrl == v.seat).collect();
    let free: Vec<i32> = mine
        .iter()
        .filter(|a| !blocked.contains(&a.id))
        .map(|a| hits_for(a))
        .collect();
    match (mine.len(), free.len()) {
        (0, _) => "Blocks are set".into(),
        (1, 0) => "You're blocked".into(),
        (_, 0) => "All blocked".into(),
        (_, n) => format!("Blocks are set: {} unblocked, for {}", n, free.iter().sum::<i32>()),
    }
}

/// What a chance to respond is, in plain words ("Main phase 1" and the like stay).
fn phase_label(v: &GameView, phase: &str, blocked: &HashSet<u32>) -> String {
    let seat = v.seat;
    // How much is coming at you (a planeswalker of yours included).
    let hits: Vec<i32> = v
        .perms
        .iter()
        .filter(|x| x.attacking && x.attack_target == Some(seat) && x.ctrl != seat)
        .map(hits_for)
        .collect();
    let coming = |rest: &str| match hits.iter().sum::<i32>() {
        0 => format!("You're attacked - {}", rest),
        n => format!("You're attacked for {} - {}", n, rest),
    };
    if let Some((who, _)) = phase
        .strip_prefix("Declare attackers step (")
        .and_then(|r| r.split_once("'s turn"))
    {
        return if who == format!("P{}", seat) {
            "You attacked - do anything before blocks?".into()
        } else {
            format!("{} attacks - respond?", who)
        };
    }
    if let Some((who, _)) = phase
        .strip_prefix("Declare blockers step (")
        .and_then(|r| r.split_once("'s turn"))
    {
        return if who == format!("P{}", seat) {
            format!("{} - pump or trick?", unblocked(v, blocked))
        } else {
            format!("{} attacked, blocks are set - respond?", who)
        };
    }
    match phase {
        "Before blockers" => coming("respond before blocking?"),
        "After blockers (combat tricks)" => format!("{} - combat tricks?", unblocked(v, blocked)),
        p => p.into(),
    }
}

/// The card to draw for a permanent: the database card; for a token, the card it copies
/// ("Ultron Drone token") or its Scryfall token printing (`token_art`, picked when it
/// arrived), else a plain token frame.
pub(super) fn perm_card(db: &crate::db::CardDb, x: &PermView, art: Option<usize>) -> Card {
    if let Some(c) = db.get(&x.name) {
        return c.clone();
    }
    if x.token {
        if let Some(c) = x.name.strip_suffix(" token").and_then(|n| db.get(n)) {
            return c.clone();
        }
    }
    let db_art = TokenArtDb::shipped();
    token_card(x, art.and_then(|k| db_art.get(k)))
}

/// The simulator's own bookkeeping lines (board summaries, AI reasoning): shown in the text
/// view, not on the table.
pub(super) fn is_debug(line: &str) -> bool {
    if line.contains(" is ELIMINATED in round ") {
        return false;
    }
    line.contains(" threat ")
        || line.contains("board P")
        || line.contains("| board:")
        || line.contains("========")
        || line.contains("hand before the draw")
        || line.contains("AI P")
        || line.contains("damage aimed at")
        || line.contains("mana pool empties")
        || line.contains("a reflexive trigger)")
}

/// How many log lines the table shows at first (more on request).
const LOG_LINES: usize = 300;

/// "R7 P3 casts X" -> (Some(7), " P3 casts X").
pub(super) fn split_round(line: &str) -> (Option<u32>, &str) {
    if let Some(rest) = line.strip_prefix('R') {
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 {
            if let Ok(n) = rest[..digits].parse() {
                return (Some(n), &rest[digits..]);
            }
        }
    }
    (None, line)
}

/// The player a log line is about: its first "P<n>" word.
fn actor(line: &str) -> Option<usize> {
    let w = line.split_whitespace().next()?;
    let w = w.trim_start_matches('(');
    w.strip_prefix('P')?
        .trim_end_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()
}

/// A colour for each seat in the log: you in green, the others in their own tints.
pub(super) fn seat_color(p: usize, seat: usize) -> Color32 {
    if p == seat {
        return Color32::from_rgb(150, 225, 150);
    }
    const OTHERS: [Color32; 4] = [
        Color32::from_rgb(240, 180, 120),
        Color32::from_rgb(200, 170, 240),
        Color32::from_rgb(130, 200, 235),
        Color32::from_rgb(230, 150, 170),
    ];
    OTHERS[p % OTHERS.len()]
}

/// The card name in a choice: "Gollum the Abandoned 2/2 (P3)" or "Chandra [4] (P2)" ->
/// "Gollum the Abandoned" / "Chandra".
fn option_card_name(o: &str) -> &str {
    let mut s = o.split(" (P").next().unwrap_or(o).trim();
    if let Some((head, last)) = s.rsplit_once(' ') {
        let stat = last.split('/').count() == 2
            && last.split('/').all(|x| {
                !x.is_empty()
                    && x.chars()
                        .all(|c| c.is_ascii_digit() || c == '-' || c == '*')
            });
        let loyalty = last.starts_with('[') && last.ends_with(']');
        if stat || loyalty {
            s = head.trim();
        }
    }
    s.split(" (").next().unwrap_or(s).trim()
}

/// Is action `a` about the object named `name` - the permanent `perm` on the battlefield,
/// or a card in hand or the command zone (`perm` None)? An ability of a permanent names it
/// by id (a Jace planeswalker token has no card; two permanents can share a name); other
/// actions by card name.
fn on_object(a: &ActOption, name: &str, perm: Option<u32>) -> bool {
    match (a.perm, perm) {
        (Some(id), Some(x)) => id == x,
        (Some(_), None) => false,
        (None, _) => a.card.as_deref() == Some(name),
    }
}

/// The order your hand is shown in: lands, then spells by mana value (each slot once).
pub(in crate::gui) fn hand_order(db: &crate::db::CardDb, hand: &[String]) -> Vec<usize> {
    let key = |k: usize| {
        let name = &hand[k];
        let c = db.get(name);
        let land = c.is_some_and(|c| c.is_land());
        (!land, c.map_or(0, |c| c.mana_value()), name.clone(), k)
    };
    let mut order: Vec<usize> = (0..hand.len()).collect();
    order.sort_by_cached_key(|&k| key(k));
    order
}

/// A cost that your mana pool doesn't cover, with no untapped source left (a tax on a spell
/// you tapped out for): `Cancel` is the only answer.
fn cant_pay(ask: &Ask, v: &GameView) -> bool {
    matches!(ask, Ask::Pay { prompt, auto_ok: false, .. } if prompt == "Pay a cost")
        && v.sources.is_empty()
}

/// Why you are paying: the question you just said yes to, without its "Pay?". Only for a cost
/// the engine has no name for, and only if the question named this cost.
fn pay_reason(prompt: &str, cost: &str, question: &str, seat: usize) -> Option<String> {
    if prompt != "Pay a cost" || !question.contains(cost) {
        return None;
    }
    let q = recap::tidy_prompt(question, seat);
    Some(q.trim_end_matches("Pay?").trim_end().to_string())
}

/// Which option of a choice is the card in this slot of your hand: the k-th copy in hand is
/// the k-th matching option. None when the choice isn't among your hand: a card there may
/// share its name with a land on the battlefield or a card in the graveyard.
fn hand_option(prompt: &str, options: &[String], hand: &[String], slot: usize) -> Option<usize> {
    if !all_in_hand(prompt, options, hand) {
        return None;
    }
    let name = hand.get(slot)?;
    let nth = hand[..slot].iter().filter(|h| *h == name).count();
    let mut same = (0..options.len()).filter(|&k| options[k] == *name);
    let first = same.next()?;
    Some(if nth == 0 { first } else { same.nth(nth - 1).unwrap_or(first) })
}

/// A choice among the cards in your hand (a discard, what to put back): every option is one
/// of them, and the question is about your hand.
fn all_in_hand(prompt: &str, options: &[String], hand: &[String]) -> bool {
    let p = prompt.to_lowercase();
    let about = p.contains("discard") || p.contains("your hand") || p.contains("on the bottom of your library");
    let mut left = hand.to_vec();
    about
        && !options.is_empty()
        && options.iter().all(|o| match left.iter().position(|h| h == o) {
            Some(k) => {
                left.swap_remove(k);
                true
            }
            None => false,
        })
}

/// Which option of a choice (or defender of an attack) is this permanent: `perms` has the id
/// of each option that is one, so two alike are told apart.
fn option_of(perms: &[Option<u32>], id: u32) -> Option<usize> {
    perms.iter().position(|p| *p == Some(id))
}

/// Lands alike share one card on the table: these are one stack.
fn same_stack(a: &PermView, b: &PermView) -> bool {
    let land = |x: &PermView| x.land && !x.creature && !x.planeswalker;
    land(a) && land(b) && a.ctrl == b.ctrl && a.name == b.name && a.tapped == b.tapped
}

/// The player an option names ("P2 Smaug (36 life)", "P2 (36 life)", "You (28 life)").
fn option_player(option: &str, v: &GameView) -> Option<usize> {
    if option.starts_with("You (") && option.ends_with(" life)") {
        return Some(v.seat);
    }
    let rest = option.strip_prefix('P')?;
    let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let p = rest[..digits].parse().ok()?;
    (p < v.players.len() && rest[digits..].starts_with(' ') && option.ends_with(" life)")).then_some(p)
}

/// Every option of a choice is a player or a permanent you can point at on the table (and
/// one at least is a permanent). Not when several may be chosen (`max`) and two of them are
/// in one stack of lands, which shows as one card.
fn all_on_table(options: &[String], perms: &[Option<u32>], max: usize, v: &GameView) -> bool {
    let there: Vec<&PermView> = v.perms.iter().filter(|x| option_of(perms, x.id).is_some()).collect();
    let stacked = || there.iter().enumerate().any(|(k, a)| there[..k].iter().any(|b| same_stack(a, b)));
    let seen = |k: usize| match perms.get(k).copied().flatten() {
        Some(id) => there.iter().any(|x| x.id == id),
        None => option_player(&options[k], v).is_some(),
    };
    !there.is_empty() && (0..options.len()).all(seen) && (max <= 1 || !stacked())
}

/// A choice you can point at without a window: on the table, or in your hand.
fn in_view(prompt: &str, options: &[String], perms: &[Option<u32>], max: usize, v: &GameView) -> bool {
    let hand = v.players.get(v.seat).map_or(&[][..], |p| &p.hand[..]);
    all_on_table(options, perms, max, v) || all_in_hand(prompt, options, hand)
}

/// What Space answers to a choice: the options chosen, if they are enough. Too few or too
/// many do nothing, unless they are still the bot's own suggestion.
fn space_pick(
    picks: &[bool],
    options: usize,
    min: usize,
    max: usize,
    suggested: &[usize],
) -> Option<Answer> {
    let chosen: Vec<usize> = (0..picks.len()).filter(|&k| picks[k]).collect();
    if picks.len() == options && (min..=max).contains(&chosen.len()) {
        return Some(Answer::Pick(chosen));
    }
    let untouched = picks.len() != options
        || (0..options).all(|k| picks[k] == suggested.contains(&k));
    untouched.then_some(Answer::Auto)
}

/// A tap on a card when `open` is showing: None opens the card; on the card already open,
/// its only action, or nothing (just close) when it has none or several.
fn second_tap(open: Option<&Inspect>, i: &Inspect) -> Option<Option<Answer>> {
    if open.is_none_or(|o| o.key != i.key) {
        return None;
    }
    Some(match i.items.as_slice() {
        [(_, a)] => Some(a.clone()),
        _ => None,
    })
}

fn hand_card(db: &crate::db::CardDb, name: &str) -> Card {
    db.get(name).cloned().unwrap_or_else(|| Card {
        name: name.to_string(),
        ..Default::default()
    })
}

/// The defender index of player `p` in an attack question ("P2 ..." labels).
fn defender_of(defenders: &[String], p: usize) -> Option<usize> {
    let tag = format!("P{}", p);
    defenders
        .iter()
        .position(|d| d.split_whitespace().next() == Some(tag.as_str()))
}

/// A choice for a button: "Whiplash, Vengeful Engineer 2/2 (P2)" is "Whiplash 2/2 (P2)".
fn short_choice(o: &str) -> String {
    let Some((name, rest)) = o.split_once(", ") else { return o.to_string() };
    let kept = rest.split(' ').filter(|w| w.starts_with('(') || w.contains('/'));
    std::iter::once(name).chain(kept).collect::<Vec<_>>().join(" ")
}

/// Key `k` went down, and isn't one held down that repeats.
fn fresh_press(e: &egui::Event, k: egui::Key) -> bool {
    matches!(e, egui::Event::Key { key, pressed: true, repeat: false, .. } if *key == k)
}

impl GuiApp {
    /// The table view of a running (or finished) game.
    pub(super) fn play_table(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(v) = self.play.view.clone() else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Shuffling up...");
            });
            return;
        };
        let ask = self.play.ask.clone();
        let mut clicks: Vec<Click> = Vec::new();
        // The preview keeps the last card pointed at.
        if let Some(h) = self.play.hover.take() {
            self.play.hover_shown = Some(h);
        }

        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            let full = ui.available_rect_before_wrap();
            self.lay_table(ui, &v, ask.as_ref(), full, &mut clicks);
            ui.allocate_rect(full, Sense::hover());
        });
        self.side_sheet(&ctx, &v);
        // While the bots' moves are shown, a tap or Space shows the rest at once.
        if self.play.ask.is_none() && self.play.running()
            && ctx.input(|i| i.pointer.any_click() || i.key_pressed(egui::Key::Space))
        {
            self.play.hurry = true;
        }
        // Keyboard: Space does the main thing, Esc closes a menu.
        // (A key held down repeats itself: only its first press answers. Space held for half a
        // second went through the whole turn.)
        let fresh = |k: egui::Key| ctx.input(|i| i.events.iter().any(|e| fresh_press(e, k)));
        // (Nor does one answer behind an open menu, such as the volume.)
        let typing = ctx.memory(|m| m.focused().is_some())
            || egui::Popup::is_any_open(&ctx)
            || self.settings_ui.open
            || self.play.guarded;
        if !typing && self.play.menu.is_none() {
            if fresh(egui::Key::Space) {
                let main = match ask.as_ref() {
                    Some(Ask::Act { .. }) => Some(Answer::Pass),
                    Some(Ask::Continue { .. }) => Some(Answer::Continue),
                    Some(Ask::Attack { attackers, .. }) => Some(Answer::Attacks(
                        attackers
                            .iter()
                            .zip(&self.play.attacks)
                            .filter_map(|((id, _), d)| d.map(|d| (*id, d)))
                            .collect(),
                    )),
                    Some(Ask::Block { blockers, .. }) => Some(Answer::Blocks(
                        blockers
                            .iter()
                            .zip(&self.play.blocks)
                            .filter_map(|((id, _, _), a)| a.map(|a| (*id, a)))
                            .collect(),
                    )),
                    // Choices: Space sends what is chosen (at first the bot's suggestion);
                    // mulligans keep.
                    Some(Ask::Pick { options, min, max, suggested, .. }) => {
                        space_pick(&self.play.picks, options.len(), *min, *max, suggested)
                    }
                    Some(Ask::YesNo { .. }) | Some(Ask::Number { .. }) => Some(Answer::Auto),
                    Some(Ask::Mulligan { .. }) => Some(Answer::Yes(true)),
                    Some(Ask::Pay { auto_ok: true, .. }) => Some(Answer::Auto),
                    Some(a) if cant_pay(a, &v) => Some(Answer::Cancel),
                    _ => None,
                };
                if let Some(a) = main {
                    clicks.push(Click::Send(a));
                }
            }
            // B: let the bot decide this one (plays your phase, attacks, blocks, picks).
            if fresh(egui::Key::B) && ask.is_some() {
                clicks.push(Click::Send(Answer::Auto));
            }
            // H: a deep hint for a one-of-several choice or a yes/no question.
            if fresh(egui::Key::H)
                && matches!(ask.as_ref(), Some(Ask::Pick { max: 1, .. } | Ask::YesNo { .. }))
                && self.play.hint.is_none()
            {
                self.request_hint();
            }
            // In a main phase: what to play.
            if fresh(egui::Key::H) {
                self.ask_play_hint();
            }
            // 1-9: the nth card in your hand, as if clicked.
            const NUMS: [egui::Key; 9] = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            // For a play, or for a choice among the cards in your hand (a discard).
            let hand = v.players.get(v.seat).map(|p| p.hand.clone()).unwrap_or_default();
            let keys = match ask.as_ref() {
                Some(Ask::Act { .. }) => true,
                Some(Ask::Pick { prompt, options, .. }) => all_in_hand(prompt, options, &hand),
                _ => false,
            };
            if keys {
                let slots = hand_order(&self.db, &hand);
                for (k, key) in NUMS.iter().enumerate() {
                    if fresh(*key) {
                        if let Some(&slot) = slots.get(k) {
                            clicks.push(Click::Hand(slot, hand[slot].clone()));
                        }
                    }
                }
            }
            // S: pass everything until your turn.
            if fresh(egui::Key::S)
                && v.active != v.seat
                && matches!(
                    ask.as_ref(),
                    Some(Ask::Act { window: true, .. }) | Some(Ask::Continue { .. })
                )
            {
                self.play.skip_to_mine = true;
                clicks.push(Click::Send(match ask.as_ref() {
                    Some(Ask::Continue { .. }) => Answer::Continue,
                    _ => Answer::Pass,
                }));
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F1) || i.key_pressed(egui::Key::Questionmark))
            {
                self.play.show_keys = !self.play.show_keys;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            // Esc closes a menu or an opened card first, then leaves an expanded board.
            if self.play.menu.take().is_none() && self.play.inspect.take().is_none() {
                self.play.focus_opp = None;
            }
        }
        self.preview(&ctx, ask.as_ref());
        self.table_banner(&ctx);
        self.zone_window(&ctx, &v);
        self.recap_window(&ctx, &v);
        self.keys_window(&ctx);
        self.play_hint_window(&ctx, self.play.table_rect.unwrap_or(ctx.content_rect()));
        if self.play.over.is_some() && !self.play.over_closed {
            self.game_over_window(&ctx, &v);
        }
        self.table_overlay(&ctx, &v, ask.as_ref());
        self.table_menu(&ctx);
        let clicked = !clicks.is_empty();
        if self.play.guarded {
            clicks.clear();
        }
        for c in clicks {
            self.table_click(c, &v, ask.as_ref(), &ctx);
        }
        self.inspect_sheet(&ctx, clicked);
        if ctx.content_rect().width() < super::super::NARROW_WIDTH && self.play.in_game() {
            self.table_toast(&ctx);
        }
    }

    /// A player's graveyard and exile, as cards.
    fn zone_window(&mut self, ctx: &egui::Context, v: &GameView) {
        let Some(p) = self.play.zone_view else {
            return;
        };
        let Some(pl) = v.players.get(p).cloned() else {
            self.play.zone_view = None;
            return;
        };
        let mut open = true;
        let title = if p == v.seat {
            "Your graveyard and exile".to_string()
        } else {
            format!("P{} {} - graveyard and exile", p, pl.name)
        };
        egui::Window::new(title)
            .id(egui::Id::unique("zone_view"))
            .open(&mut open)
            .collapsible(false)
            .default_size(vec2(640.0, 420.0))
            .default_pos(ctx.content_rect().center() - vec2(420.0, 260.0))
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    for (label, cards) in [("Graveyard", &pl.graveyard), ("Exile", &pl.exile)] {
                        ui.label(RichText::new(format!("{} ({})", label, cards.len())).strong());
                        if cards.is_empty() {
                            ui.label(RichText::new("empty").weak());
                        }
                        ui.horizontal_wrapped(|ui| {
                            // Newest first.
                            for name in cards.iter().rev() {
                                let card = hand_card(&self.db, name);
                                let r = self.table_card(ui, &card, 92.0, None, false);
                                self.note_hover(&r, name);
                            }
                        });
                        ui.add_space(6.0);
                    }
                    ui.label(
                        RichText::new(format!("Library {} · hand {}", pl.library, pl.hand_count))
                            .weak(),
                    );
                });
            });
        if !open {
            self.play.zone_view = None;
        }
    }

    /// The keyboard shortcuts (F1 or ?).
    fn keys_window(&mut self, ctx: &egui::Context) {
        if !self.play.show_keys {
            return;
        }
        let mut open = true;
        egui::Window::new("Keyboard shortcuts")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("keys").striped(true).show(ui, |ui| {
                    for (k, what) in [
                        ("Space", "Pass / end the phase, confirm attacks and blocks, keep a hand, accept the suggested choice, pay from your untapped lands"),
                        ("B", "Let the bot decide this one"),
                        ("H", "A hint: what to play in your main phase, or which choice wins most often"),
                        ("1 - 9", "Play the nth card in your hand"),
                        ("S", "Skip to your turn (pass every chance to respond)"),
                        ("Esc", "Close a menu, then leave an expanded board"),
                        ("F1 or ?", "Show or hide this list"),
                    ] {
                        ui.label(RichText::new(k).strong().monospace());
                        ui.label(what);
                        ui.end_row();
                    }
                });
            });
        if !open {
            self.play.show_keys = false;
        }
    }

    /// Right column: game buttons, the hovered card, mana pool and the log.
    fn table_side(&mut self, ui: &mut Ui, v: &GameView) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(RichText::new("Report bug").color(BAD))
                .on_hover_text("Save everything needed to replay this game to this moment")
                .clicked()
            {
                self.play.report_open = true;
            }
            if self.new_game_button(ui) {
                self.play.new_armed = false;
                self.play.handle = None;
                self.play.view = None;
                self.play.ask = None;
            }
            if !Self::narrow(ui)
                && ui
                    .button("Text view")
                    .on_hover_text("The plain list view of the same game")
                    .clicked()
            {
                self.play.classic = true;
                self.play.new_armed = false;
            }
        });
        if let Some(s) = &self.play.setup {
            ui.label(RichText::new(format!("seed {}", s.seed)).small().weak());
        }
        if ui
            .checkbox(&mut self.settings.play_every_step, "Stop at every step")
            .on_hover_text(
                "Off: you are asked in your main phases, when attackers or blockers are declared, \
                 when an opponent ends their turn, and when something is on the stack. On: at every step you \
                 could act in, such as each upkeep.",
            )
            .changed()
        {
            self.save_settings();
        }
        self.effects_row(ui);
        ui.separator();
        // The card under the pointer (from the previous frame), large. Not on a phone: a tap
        // opens the card over the table, and here it pushed the log off the sheet.
        let phone = Self::narrow(ui);
        let name = self.play.hover_shown.clone().filter(|_| !phone);
        let token = self
            .play
            .token_hover
            .as_ref()
            .filter(|t| name.as_deref() == Some(t.0.as_str()))
            .map(|t| t.1.clone());
        if let Some(card) = name
            .as_deref()
            .and_then(|n| self.db.get(n))
            .cloned()
            .or(token)
        {
            let w = (ui.available_width() - 8.0).min(300.0);
            let tex = self.full_texture(&card);
            ui.vertical_centered(|ui| {
                card_widget(
                    ui,
                    CardLook {
                        card: &card,
                        width: w,
                        image: tex.as_ref(),
                        badge: None,
                        dimmed: false,
                        selected: false,
                    },
                );
            });
            if tex.is_some() {
                ui.label(RichText::new(card.front_text()).small());
            }
            if let Some(back) = card.back_face() {
                ui.label(
                    RichText::new(format!("Other side: {} - {}", back.name, back.oracle_text))
                        .small()
                        .weak(),
                );
            }
        } else if !phone {
            ui.label(RichText::new("Point at a card to see it here.").weak());
        }
        if !phone {
            ui.separator();
        }
        pool_label(ui, &v.pool);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Log");
            ui.add(
                egui::TextEdit::singleline(&mut self.play.log_filter)
                    .hint_text("filter")
                    .desired_width(140.0),
            );
        });
        let f = self.play.log_filter.to_lowercase();
        let players = v.players.len();
        ScrollArea::vertical()
            .id_salt("table_log")
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let lines: Vec<&String> = self
                    .play
                    .log
                    .iter()
                    .filter(|l| {
                        (f.is_empty() || l.to_lowercase().contains(&f))
                            && !private_to_a_bot(l, v.seat, players)
                            && !is_debug(l)
                    })
                    .collect();
                // The latest lines only (a whole game is thousands, laid out every frame).
                let skip = lines
                    .len()
                    .saturating_sub(self.play.log_shown.max(LOG_LINES));
                if skip > 0
                    && small_btn(ui, format!("Show {} earlier lines", skip.min(LOG_LINES)))
                        .clicked()
                {
                    self.play.log_shown = self.play.log_shown.max(LOG_LINES) + LOG_LINES;
                }
                let mut round = None;
                for line in &lines[skip..] {
                    let (r, rest) = split_round(line);
                    if r.is_some() && r != round {
                        round = r;
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(format!("Round {}", r.unwrap_or(0)))
                                .small()
                                .strong()
                                .color(Color32::from_gray(150)),
                        );
                    }
                    let who = actor(rest);
                    let mut t = RichText::new(recap::tidy_line(rest, v.seat)).small();
                    if let Some(p) = who {
                        t = t.color(seat_color(p, v.seat));
                    }
                    if rest.starts_with("  ") || rest.starts_with(" (") {
                        // Detail lines under an action: indented, quieter.
                        ui.indent(ui.next_auto_id(), |ui| {
                            ui.label(t.weak());
                        });
                    } else {
                        ui.label(t);
                    }
                }
            });
    }

    /// The turn bar's recap: each opponent's turn since yours - what they cast and what it
    /// did to you, by name, on a line of its own - and the way to the whole list.
    fn recap_strip(&mut self, ui: &mut Ui, v: &GameView, turns: &[recap::TurnRecap]) {
        // One clickable text: up to two lines on a phone, one on a computer.
        ui.end_row();
        let mut job = egui::text::LayoutJob::default();
        let font = egui::TextStyle::Small.resolve(ui.style());
        // First, so a long tale never cuts it off.
        job.append("Recap › ", 0.0, egui::TextFormat { font_id: font.clone(), color: SELECT, ..Default::default() });
        for (k, t) in turns.iter().enumerate() {
            let mut bits: Vec<String> = recap::casts_in_words(t).into_iter().collect();
            let words = recap::in_words(t, v.seat);
            if !words.is_empty() {
                bits.push(words);
            }
            if bits.is_empty() {
                bits.push("no spells".into());
            }
            // (Your own turn's words say "your ..." themselves.)
            let who = if t.player == v.seat { String::new() } else { format!("P{}", t.player) };
            let c = seat_color(t.player, v.seat);
            let fmt = |c| egui::TextFormat { font_id: font.clone(), color: c, ..Default::default() };
            job.append(&who, if k > 0 { 8.0 } else { 0.0 }, fmt(c));
            job.append(&format!(" {}", bits.join(", ")), 0.0, fmt(Color32::LIGHT_GRAY));
        }
        // The boards above keep their room.
        job.wrap = egui::text::TextWrapping { max_width: ui.available_width(), max_rows: 2, ..Default::default() };
        let r = ui.add(egui::Label::new(job).sense(Sense::click()));
        if r.on_hover_text("Everything since your turn, turn by turn").clicked() {
            self.play.recap_open = !self.play.recap_open;
        }
    }

    /// Everything since your turn: each player's turn with its cards and its events.
    fn recap_window(&mut self, ctx: &egui::Context, v: &GameView) {
        if !self.play.recap_open {
            return;
        }
        let turns = self.play.recap.clone();
        let screen = ctx.content_rect();
        let table = self.play.table_rect.unwrap_or(screen);
        let phone = screen.width() < super::super::NARROW_WIDTH;
        let w = if phone { screen.width() - 32.0 } else { 520.0 };
        let mut open = true;
        egui::Window::new("Since your turn")
            .id(egui::Id::unique("table_recap"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(pos2(table.center().x, table.top() + 4.0))
            .fixed_size(vec2(w, (table.height() - 60.0).clamp(160.0, 560.0)))
            .show(ctx, |ui| {
                ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
                    if turns.is_empty() {
                        ui.label("Nothing yet.");
                    }
                    for t in &turns {
                        let name = v.players.get(t.player).map_or("", |p| p.name.as_str());
                        let title = if t.player == v.seat {
                            "Your turn".to_string()
                        } else {
                            format!("P{} {}", t.player, name)
                        };
                        ui.label(RichText::new(title).strong().color(seat_color(t.player, v.seat)));
                        let cards: Vec<(usize, &String)> = t
                            .did
                            .iter()
                            .filter_map(|d| match d {
                                recap::Did::Cast(by, c) => Some((*by, c)),
                                _ => None,
                            })
                            .collect();
                        if !cards.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                for (by, c) in cards {
                                    let card = hand_card(&self.db, c);
                                    let r = self.table_card(ui, &card, if phone { 58.0 } else { 70.0 }, None, false);
                                    self.note_hover(&r, c);
                                    if phone && r.clicked() {
                                        self.play.inspect = Some(Inspect {
                                            card,
                                            key: format!("look {}", c),
                                            note: format!("Cast by P{}", by),
                                            items: Vec::new(),
                                        });
                                    }
                                }
                            });
                        }
                        for (detail, l) in &t.lines {
                            let text = RichText::new(l).small();
                            if *detail {
                                ui.indent(ui.next_auto_id(), |ui| ui.label(text.weak()));
                            } else {
                                ui.label(text);
                            }
                        }
                        ui.add_space(6.0);
                    }
                });
            });
        if !open {
            self.play.recap_open = false;
        }
    }

    /// A card on the table (with the real image when downloaded), recording the hover.
    fn table_card(
        &mut self,
        ui: &mut Ui,
        card: &Card,
        w: f32,
        badge: Option<String>,
        dimmed: bool,
    ) -> egui::Response {
        let (rect, resp) = ui.allocate_exact_size(vec2(w, w * CARD_RATIO), Sense::click());
        if ui.is_rect_visible(rect) {
            let tex = if self.settings.real_images {
                self.images.thumb(card)
            } else {
                None
            };
            paint_card(
                ui,
                rect,
                &CardLook {
                    card,
                    width: w,
                    image: tex.as_ref(),
                    badge,
                    dimmed,
                    selected: false,
                },
                resp.hovered(),
            );
        }
        resp
    }

    fn note_hover(&mut self, r: &egui::Response, name: &str) {
        if r.hovered() {
            self.play.hover = Some(name.split(" (").next().unwrap_or(name).to_string());
        }
        // A long press opens any card to read (a finger can't point).
        if r.long_touched() {
            let name = name.split(" (").next().unwrap_or(name);
            self.play.inspect = Some(Inspect {
                card: hand_card(&self.db, name),
                key: format!("look {}", name),
                note: String::new(),
                items: Vec::new(),
            });
        }
    }

    /// The prompt bar above your hand: what the game is waiting for, and the main buttons.
    fn prompt_bar(
        &mut self,
        ui: &mut Ui,
        v: &GameView,
        ask: Option<&Ask>,
        clicks: &mut Vec<Click>,
    ) {
        ui.horizontal_wrapped(|ui| {
            if self.play.guarded {
                ui.disable();
            }
            if let Some(w) = self.play.over {
                let text = if w == v.seat {
                    "You win!".to_string()
                } else if w == crate::playtest::NO_WINNER {
                    "Draw".to_string()
                } else {
                    format!("P{} wins", w)
                };
                ui.label(
                    RichText::new(text)
                        .size(20.0)
                        .strong()
                        .color(if w == v.seat { GOOD } else { WARN }),
                );
                return;
            }
            if let Some(f) = &self.play.failed {
                ui.label(RichText::new(format!("The engine stopped: {}", f)).color(BAD));
                return;
            }
            let Some(ask) = ask else {
                ui.spinner();
                let mine = v.active == v.seat;
                ui.label(if mine { "One moment..." } else { "The opponents are playing..." });
                return;
            };
            match ask {
                Ask::Act {
                    phase,
                    actions,
                    window,
                    ..
                } => {
                    ui.label(RichText::new(phase_label(v, phase, &self.play.blocked)).strong());
                    let phone = Self::narrow(ui);
                    let playable = actions.iter().filter(|a| a.payable || a.auto_ok).count();
                    let count = match (playable, phone) {
                        // No room next to "You attacked - do anything before blocks?".
                        (_, true) if *window => String::new(),
                        (0, _) => "Nothing to play right now.".into(),
                        (n, _) => format!(
                            "{} play{} available{}",
                            n,
                            if n == 1 { "" } else { "s" },
                            if phone { "" } else { " - glowing cards" }
                        ),
                    };
                    if !count.is_empty() {
                        ui.label(RichText::new(count).small().weak());
                    }
                    let bot = self.play.bot_from.filter(|b| b.0 == v.round && v.active == v.seat).map(|(_, from)| {
                        let from = from.min(self.play.log.len());
                        recap::done_by(self.play.log[from..].iter().map(|l| l.as_str()), v.seat)
                    });
                    if let Some(did) = bot.filter(|d| !d.is_empty()) {
                        ui.label(RichText::new(format!("The bot {}.", did)).small().color(GOOD));
                    }
                    if !*window && land_drop_left(actions) {
                        ui.label(RichText::new("Land drop unused").small().color(WARN));
                    }
                    // What passing leads to. A phone has no Space key; the shorter labels fit
                    // the buttons on one row.
                    // (With nobody to attack with, one tap does both: see `empty_main_2`.)
                    let done = !can_attack(v) && !land_drop_left(actions) && !self.settings.play_every_step
                        && self.play.bot_from.is_none_or(|b| b.0 != v.round);
                    let pass = match (*window, step_index(phase)) {
                        (true, _) => "Pass",
                        (false, Some(2)) if done => "End turn",
                        (false, Some(2)) => "To combat",
                        (false, Some(6)) => "End turn",
                        _ => "End phase",
                    };
                    if phone {
                        // The buttons keep one place, whatever the text above them says.
                        ui.end_row();
                    }
                    let pass = format!("{}{}", pass, if phone { "" } else { " (Space)" });
                    if main_button(ui, pass, Tone::Primary).clicked() {
                        clicks.push(Click::Send(Answer::Pass));
                    }
                    if side_button(ui, if *window {
                            "Bot decides"
                        } else if phone {
                            "Bot plays it"
                        } else {
                            "Bot plays this phase"
                        })
                        .clicked()
                    {
                        clicks.push(Click::Send(Answer::Auto));
                    }
                    if v.active != v.seat {
                        if side_button(ui, if phone { "To my turn" } else { "Skip to my turn" })
                            .on_hover_text("Pass every chance to respond until your next turn")
                            .clicked()
                        {
                            self.play.skip_to_mine = true;
                            clicks.push(Click::Send(Answer::Pass));
                        }
                    }
                    // On a phone a short button if the row has room for it and "More" after it,
                    // else the first line of "More".
                    let room = !phone || {
                        let font = egui::TextStyle::Button.resolve(ui.style());
                        let text = ui.painter().layout_no_wrap("HintMore".into(), font, Color32::WHITE).size().x;
                        let sp = ui.spacing();
                        ui.available_size_before_wrap().x
                            > text + 4.0 * sp.button_padding.x + 2.0 * sp.item_spacing.x + 4.0
                    };
                    if room {
                        self.play_hint_button(ui, if phone { "Hint" } else { "Hint (H)" });
                    }
                    // Everything, as a list (for actions that aren't on a card).
                    ui.menu_button("More", |ui| {
                        if !room && !*window {
                            if self.play_hint_button(ui, "What should I play?") {
                                ui.close();
                            }
                            ui.separator();
                        }
                        for (k, a) in actions.iter().enumerate() {
                            let label = recap::action_label(a, true);
                            if ui
                                .add_enabled(a.payable || a.auto_ok, egui::Button::new(label))
                                .clicked()
                            {
                                clicks.push(Click::Send(if a.payable {
                                    Answer::Pick(vec![k])
                                } else {
                                    Answer::AutoTap(k)
                                }));
                                ui.close();
                            }
                        }
                        ui.separator();
                        // Conceding ends the game: it asks once more.
                        ui.menu_button(RichText::new("Concede...").color(BAD), |ui| {
                            if side_button(ui, "Yes, concede the game").clicked()
                            {
                                clicks.push(Click::Send(Answer::Concede));
                                ui.close();
                            }
                        });
                    });
                }
                Ask::Attack {
                    attackers,
                    defenders,
                    ..
                } => {
                    if self.play.attacks.len() != attackers.len() {
                        self.play.attacks = vec![None; attackers.len()];
                    }
                    let n = self.play.attacks.iter().filter(|a| a.is_some()).count();
                    let phone = Self::narrow(ui);
                    // Whom new attackers go at: one button each, players and planeswalkers.
                    let aim = |ui: &mut Ui, this: &mut Self| {
                        ui.label(RichText::new("Attack").strong()).on_hover_text("Choose whom to attack here or on their plate, then click your creatures");
                        for (d, name) in defenders.iter().enumerate() {
                            let on = this.play.attack_target == d;
                            let seat = (0..v.players.len()).find(|&p| defender_of(defenders, p) == Some(d));
                            let text = match (seat, name.strip_prefix("planeswalker ")) {
                                (Some(p), _) => format!("P{} · {}", p, v.players[p].life),
                                // "Jace [3] (P2)", the number being its loyalty.
                                (_, Some(walker)) => walker.to_string(),
                                _ => name.clone(),
                            };
                            if pick_button(ui, text, on, Tone::Attack).clicked() {
                                this.play.attack_target = d;
                            }
                        }
                    };
                    if phone {
                        super::super::scroll_row(ui, "defenders", |ui| aim(ui, self));
                        ui.end_row();
                    } else {
                        aim(ui, self);
                    }
                    if ui
                        .add_enabled(
                            n > 0,
                            |ui: &mut Ui| main_button(ui, if phone { format!("Attack ({})", n) } else { format!("Attack with {}", n) }, Tone::Attack),
                        )
                        .clicked()
                    {
                        let v: Vec<(u32, usize)> = attackers
                            .iter()
                            .zip(&self.play.attacks)
                            .filter_map(|((id, _), d)| d.map(|d| (*id, d)))
                            .collect();
                        clicks.push(Click::Send(Answer::Attacks(v)));
                    }
                    // Second, where "Bot plays it" was: with "No attack" there, one tap too many
                    // skipped the attack.
                    if side_button(ui, if phone { "Bot picks" } else { "Bot's attack" }).clicked() {
                        clicks.push(Click::Send(Answer::Auto));
                    }
                    if side_button(ui, "All")
                        .on_hover_text("Every creature that can attack goes at the chosen target")
                        .clicked()
                    {
                        let t = self.play.attack_target;
                        self.play.attacks.iter_mut().for_each(|a| *a = Some(t));
                    }
                    if side_button(ui, "No attack").clicked() {
                        clicks.push(Click::Send(Answer::Attacks(Vec::new())));
                    }
                }
                Ask::Block { attackers, blockers, .. } => {
                    if self.play.blocks.len() != blockers.len() {
                        self.play.blocks = vec![None; blockers.len()];
                    }
                    let n = self.play.blocks.iter().filter(|b| b.is_some()).count();
                    let phone = Self::narrow(ui);
                    // What gets through (trample aside).
                    let free: Vec<&PermView> = attackers
                        .iter()
                        .filter(|a| !self.play.blocks.contains(&Some(a.0)))
                        .filter_map(|a| v.perms.iter().find(|x| x.id == a.0))
                        .collect();
                    let through: i32 = free.iter().map(|x| hits_for(x)).sum();
                    let deadly = finishes_you(v, &free);
                    // The table isn't told which attackers go for a planeswalker of yours.
                    let walker = v.perms.iter().any(|x| x.ctrl == v.seat && x.planeswalker);
                    let life = v.players.get(v.seat).map_or(0, |p| p.life);
                    let gets_through = |ui: &mut Ui| {
                        ui.label(
                            RichText::new(match (walker, deadly) {
                                (true, _) => format!("up to {} unblocked", through),
                                (false, true) => format!("{} unblocked: deadly", through),
                                (false, false) => format!("{} unblocked", through),
                            })
                                .small()
                                .color(if deadly { BAD } else { Color32::LIGHT_GRAY }),
                        )
                        .on_hover_text(format!(
                            "Damage from the attackers you don't block (double strike counted); you have {} life. 21 from one commander also ends your game. Trample adds to it.{}",
                            life,
                            if walker { " Attackers going for your planeswalker are in this number too." } else { "" }
                        ));
                    };
                    // One button per attacker: the one your next creature blocks. (On the
                    // table they are too small for a finger.)
                    let pick = |ui: &mut Ui, this: &mut Self| {
                        ui.label(RichText::new("Block").strong());
                        if phone {
                            gets_through(ui);
                        }
                        for (id, desc) in attackers {
                            let on = this.play.block_sel == Some(*id);
                            let name = option_card_name(desc);
                            let stat = v
                                .perms
                                .iter()
                                .find(|x| x.id == *id)
                                .map_or(String::new(), |x| format!(" {}/{}", x.p, x.t - x.damage));
                            let text = format!("{}{}", name.split(", ").next().unwrap_or(name), stat);
                            if pick_button(ui, text, on, Tone::Primary).clicked() {
                                this.play.block_sel = Some(*id);
                            }
                        }
                    };
                    if phone {
                        super::super::scroll_row(ui, "attackers", |ui| pick(ui, self));
                        ui.end_row();
                    } else {
                        pick(ui, self);
                        ui.label(RichText::new("then click the creature that blocks it").small().weak());
                    }
                    // Not with none chosen ("No blocks" says that): on a phone it sits where
                    // "Pass" was, and one tap too many let everything through.
                    if ui
                        .add_enabled(
                            n > 0,
                            |ui: &mut Ui| main_button(ui, if phone { format!("Block ({})", n) } else { format!("Block with {}", n) }, Tone::Block),
                        )
                        .clicked()
                    {
                        let v: Vec<(u32, u32)> = blockers
                            .iter()
                            .zip(&self.play.blocks)
                            .filter_map(|((id, _, _), a)| a.map(|a| (*id, a)))
                            .collect();
                        clicks.push(Click::Send(Answer::Blocks(v)));
                    }
                    // (Second here too.)
                    if side_button(ui, if phone { "Bot picks" } else { "Bot's blocks" }).clicked() {
                        clicks.push(Click::Send(Answer::Auto));
                    }
                    if side_button(ui, "No blocks").clicked() {
                        clicks.push(Click::Send(Answer::Blocks(Vec::new())));
                    }
                    if !phone {
                        gets_through(ui);
                    }
                }
                // Paying stays in the prompt, so the lands to tap are never covered.
                // Nothing left to pay with: say so, with one button to go on.
                Ask::Pay { prompt, missing, .. } if cant_pay(ask, v) => {
                    // Not asked first (you couldn't pay): the last thing that happened is why.
                    let last = self.play.log.last().map(|l| recap::tidy_line(l, v.seat).trim().to_string());
                    ui.label(RichText::new(last.unwrap_or_else(|| recap::tidy_prompt(prompt, v.seat))).strong());
                    ui.label(format!("You have no mana left for {}.", missing));
                    if main_button(ui, "Go on (Space)", Tone::Primary).clicked() {
                        clicks.push(Click::Send(Answer::Cancel));
                    }
                }
                Ask::Pay { prompt, cost, missing, auto_ok } => {
                    let what = self.play.pay_for.as_deref().and_then(|q| pay_reason(prompt, cost, q, v.seat));
                    ui.label(RichText::new(what.unwrap_or_else(|| recap::tidy_prompt(prompt, v.seat))).strong());
                    let phone = Self::narrow(ui);
                    ui.label(if cost == missing {
                        cost.clone()
                    } else {
                        format!("{} · still needed {}", cost, missing)
                    });
                    if phone {
                        ui.end_row();
                    }
                    let auto = if phone { "Tap for me" } else { "Tap the rest for me (Space)" };
                    if ui
                        .add_enabled(
                            *auto_ok,
                            |ui: &mut Ui| main_button(ui, auto, Tone::Primary),
                        )
                        .on_disabled_hover_text("Your untapped mana can't pay the rest")
                        .clicked()
                    {
                        clicks.push(Click::Send(Answer::Auto));
                    }
                    if side_button(ui, "Cancel").clicked() {
                        clicks.push(Click::Send(Answer::Cancel));
                    }
                    if ui
                        .selectable_label(self.play.mana_list, "Mana list")
                        .on_hover_text("Every untapped mana source, with each colour it can make")
                        .clicked()
                    {
                        self.play.mana_list = !self.play.mana_list;
                    }
                    if !phone {
                        ui.label(
                            RichText::new("or click your lands and rocks to tap them")
                                .small()
                                .weak(),
                        );
                    }
                }
                Ask::Continue { prompt } => {
                    ui.label(RichText::new(recap::tidy_prompt(prompt, v.seat)).strong());
                    if main_button(ui, "Continue", Tone::Primary)
                        .clicked()
                    {
                        clicks.push(Click::Send(Answer::Continue));
                    }
                }
                // Targets on the table: pointed at there, with your board and hand in view.
                Ask::Pick { prompt, options, min, max, suggested, perms }
                    if !Self::narrow(ui) && !self.play.pick_list && in_view(prompt, options, perms, *max, v) =>
                {
                    if self.play.picks.len() != options.len() {
                        self.play.picks = (0..options.len()).map(|k| suggested.contains(&k)).collect();
                    }
                    let r = ui.label(RichText::new(recap::tidy_prompt(prompt, v.seat)).strong());
                    if let Some(card) = recap::prompt_card(prompt).and_then(|n| self.db.get(n)) {
                        let name = card.name.clone();
                        self.note_hover(&r, &name);
                    }
                    ui.end_row();
                    let mut toggled = None;
                    for (k, o) in options.iter().enumerate() {
                        let Some(p) = option_player(o, v) else { continue };
                        let on = self.play.picks[k];
                        let text = if p == v.seat {
                            format!("You · {}", v.players[p].life)
                        } else {
                            format!("P{} · {}", p, v.players[p].life)
                        };
                        if pick_button(ui, text, on, Tone::Primary).clicked() {
                            toggled = Some(k);
                        }
                    }
                    let n = self.play.picks.iter().filter(|&&p| p).count();
                    let ok = match (n, self.play.picks.iter().position(|&p| p)) {
                        (0, _) if *min == 0 => "Choose none".to_string(),
                        (1, Some(k)) => format!("Choose {}", short_choice(&recap::tidy_prompt(&options[k], v.seat))),
                        (n, _) if n > 1 => format!("Choose these {}", n),
                        _ => "Choose".to_string(),
                    };
                    // (A long name is worth more than the key's.)
                    let words = if ok.chars().count() > 26 { ok } else { format!("{ok} (Space)") };
                    let b = |ui: &mut Ui| main_button(ui, words, Tone::Primary);
                    if ui.add_enabled((*min..=*max).contains(&n), b).clicked() {
                        let picks = (0..options.len()).filter(|&k| self.play.picks[k]).collect();
                        clicks.push(Click::Send(Answer::Pick(picks)));
                    }
                    if *min == 0 && n > 0 && side_button(ui, "None").clicked() {
                        clicks.push(Click::Send(Answer::Pick(Vec::new())));
                    }
                    if side_button(ui, "Bot's choice").clicked() {
                        clicks.push(Click::Send(Answer::Auto));
                    }
                    if side_button(ui, "List").on_hover_text("Show every choice as a list").clicked() {
                        self.play.pick_list = true;
                    }
                    self.hint_row(ui);
                    let how = match (*min, *max) {
                        (_, 1) => "click an outlined card, again to confirm".to_string(),
                        (a, b) if a == b => format!("click {} outlined cards", a),
                        (_, b) => format!("click up to {} outlined cards", b),
                    };
                    ui.label(RichText::new(how).small().weak());
                    if let Some(k) = toggled {
                        self.choose(k, *min, *max);
                    }
                }
                // The hand itself is in view below.
                Ask::Mulligan { mulligans, suggest_keep, .. } if !Self::narrow(ui) => {
                    ui.label(RichText::new("Your opening hand").strong());
                    if main_button(ui, "Keep (Space)", Tone::Primary).clicked() {
                        clicks.push(Click::Send(Answer::Yes(true)));
                    }
                    if side_button(ui, "Mulligan").clicked() {
                        clicks.push(Click::Send(Answer::Yes(false)));
                    }
                    let mut note = format!("The bot would {}", if *suggest_keep { "keep" } else { "mulligan" });
                    if *mulligans > 0 {
                        note += &format!(" · mulligans so far: {}", mulligans);
                    }
                    ui.label(RichText::new(note).small().weak());
                }
                _ => {
                    ui.label(RichText::new("Make your choice in the panel").strong());
                    if self.play.pick_list && side_button(ui, "Back to the table").clicked() {
                        self.play.pick_list = false;
                    }
                }
            }
        });
    }

    /// Questions that don't fit the table (choices, yes/no, numbers, mulligans, paying):
    /// a panel over the middle of the table.
    fn table_overlay(&mut self, ctx: &egui::Context, v: &GameView, ask: Option<&Ask>) {
        let Some(ask) = ask.cloned() else { return };
        let phone = ctx.content_rect().width() < super::super::NARROW_WIDTH;
        let title = match &ask {
            // On a computer your hand is in view already, with the buttons above it.
            Ask::Mulligan { .. } if phone => "Opening hand",
            Ask::Pick { prompt, options, max, perms, .. }
                if !phone
                    && !self.play.pick_list
                    && in_view(prompt, options, perms, *max, v) =>
            {
                return
            }
            Ask::Pick { .. } => "Choose",
            Ask::YesNo { .. } => "Decide",
            Ask::Number { .. } => "Choose a number",
            Ask::Pay { .. } if self.play.mana_list => "Mana",
            _ => return,
        };
        let screen = ctx.content_rect();
        let table = self.play.table_rect.unwrap_or(screen);
        // Where it opens: paying over the opponents (you
        // click your own lands); everything else over your hand, growing up from the
        // bottom, so the boards with the targets stay in view. On a phone: a sheet along
        // the bottom, as wide as the screen. Each kind keeps where you last dragged it.
        // A yes or no about your hand opens above it: you need to see the cards to answer.
        let about_hand = matches!(&ask, Ask::YesNo { prompt, .. }
            if ["hand", "discard"].iter().any(|w| prompt.to_lowercase().contains(w)));
        let (key, pivot, pos) = match &ask {
            _ if about_hand => ("table_overlay_above", Align2::CENTER_BOTTOM, table.center_bottom()),
            Ask::Pay { .. } => (
                "table_overlay_pay",
                Align2::CENTER_TOP,
                pos2(table.center().x, table.top() + 8.0),
            ),
            _ => (
                "table_overlay",
                Align2::CENTER_BOTTOM,
                pos2(table.center().x, screen.bottom() - 8.0),
            ),
        };
        let mut win = egui::Window::new(title).collapsible(false).resizable(false);
        win = if phone {
            win.id(egui::Id::unique("table_overlay_phone"))
                .anchor(
                    Align2::CENTER_BOTTOM,
                    vec2(0.0, if about_hand { table.bottom() - screen.bottom() } else { -6.0 }),
                )
                .max_width(screen.width() - 24.0)
                .max_height(screen.height() * 0.6)
        } else {
            win.id(egui::Id::unique(key))
                .pivot(pivot)
                .default_pos(pos)
                .movable(true)
                .max_width((screen.width() - 40.0).min(820.0))
        };
        win
            .show(ctx, |ui| {
                if phone {
                    // As wide as the screen: a window otherwise keeps the width it had before
                    // the text size changed (the opening hand came up three cards wide).
                    ui.set_min_width(screen.width() - 40.0);
                }
                // Paying itself is in the prompt bar; this is the list of sources.
                if matches!(ask, Ask::Pay { .. }) {
                    ScrollArea::vertical()
                        .id_salt("mana_list")
                        .max_height(screen.height() * 0.35)
                        .show(ui, |ui| self.mana_panel(ui));
                    if small_btn(ui, "Close").clicked() {
                        self.play.mana_list = false;
                    }
                    return;
                }
                if let Ask::Mulligan { hand, mulligans, suggest_keep } = &ask {
                    if *mulligans > 0 {
                        ui.label(format!("Mulligans so far: {}", mulligans));
                    }
                    ui.horizontal_wrapped(|ui| {
                        // Four to a row, as big as fits.
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let w = ((ui.available_width() - 14.0) / 4.0 - 6.0).clamp(56.0, 110.0);
                        for name in hand_order(&self.db, hand).into_iter().map(|k| &hand[k]) {
                            let card = hand_card(&self.db, name);
                            let r = self.table_card(ui, &card, w, None, false);
                            self.note_hover(&r, name);
                        }
                    });
                    ui.label(RichText::new(format!("The bot would {}", if *suggest_keep { "keep" } else { "mulligan" })).small().weak());
                    ui.horizontal(|ui| {
                        if main_button(ui, "Keep", Tone::Primary).clicked() {
                            self.play_send(Answer::Yes(true));
                        }
                        if side_button(ui, "Mulligan").clicked() {
                            self.play_send(Answer::Yes(false));
                        }
                    });
                    return;
                }
                // A choice among cards (surveil, discard, tutor, a graveyard target): the
                // cards themselves, click to choose.
                if let Ask::Pick { prompt, options, min, max, suggested, perms } = &ask {
                    // Each option's card: a permanent's own (a token has no other), or by name.
                    let cards: Vec<Card> = options
                        .iter()
                        .enumerate()
                        .map_while(|(k, o)| {
                            let id = perms.get(k).copied().flatten();
                            match id.and_then(|id| v.perms.iter().find(|x| x.id == id)) {
                                Some(x) => {
                                    let art = self.play.token_pick.get(&x.id).copied().flatten();
                                    Some(perm_card(&self.db, x, art))
                                }
                                None => self.db.get(option_card_name(o)).cloned(),
                            }
                        })
                        .collect();
                    if !options.is_empty() && cards.len() == options.len() && options.len() <= 24 {
                        if self.play.picks.len() != options.len() {
                            self.play.picks = (0..options.len()).map(|k| suggested.contains(&k)).collect();
                        }
                        ui.label(RichText::new(recap::tidy_prompt(prompt, v.seat)).strong());
                        let how = match (*min, *max) {
                            (1, 1) => "Tap a card, then tap it again or press Choose.".to_string(),
                            (0, 1) => "Tap a card, or choose none.".to_string(),
                            (a, b) if a == b => format!("Tap {} cards.", a),
                            (0, b) => format!("Tap up to {} cards.", b),
                            (a, b) => format!("Tap {} to {} cards.", a, b),
                        };
                        ui.label(
                            RichText::new(format!("{} \"bot\" marks what the bot would pick.", how))
                                .small()
                                .weak(),
                        );
                        let w: f32 = if phone {
                            58.0
                        } else if options.len() > 8 {
                            70.0
                        } else {
                            92.0
                        };
                        let mut toggled = None;
                        if !phone {
                            // Up to nine cards on a row (a window is only as wide as asked).
                            let row = options.len().clamp(3, 9) as f32 * (w + 8.0);
                            ui.set_min_width(row.min(screen.width() - 60.0));
                        }
                        ui.horizontal_wrapped(|ui| {
                            for (k, card) in cards.iter().enumerate() {
                                // Whose it is (a permanent on the table) and the bot's pick.
                                let owner = options[k]
                                    .rsplit_once("(P")
                                    .and_then(|(_, r)| r.split(')').next())
                                    .map(|p| match p.parse() == Ok(v.seat) {
                                        true => "you".to_string(),
                                        false => format!("P{}", p),
                                    });
                                let badge = match (owner, suggested.contains(&k)) {
                                    (Some(o), true) => Some(format!("{} bot", o)),
                                    (Some(o), false) => Some(o),
                                    (None, true) => Some("bot".to_string()),
                                    (None, false) => None,
                                };
                                let r = self.table_card(ui, card, w, badge, false);
                                self.note_hover(&r, &card.name);
                                if self.play.picks.get(k).copied().unwrap_or(false) {
                                    ui.painter().rect_stroke(
                                        r.rect,
                                        CornerRadius::from(w * 0.05),
                                        Stroke::new(3.0, SELECT),
                                        StrokeKind::Outside,
                                    );
                                }
                                if r.clicked() {
                                    toggled = Some(k);
                                }
                            }
                        });
                        if let Some(k) = toggled {
                            if self.choose(k, *min, *max) {
                                return;
                            }
                        }
                        let n = self.play.picks.iter().filter(|&&p| p).count();
                        // The button says what it does: the card's name, or how many.
                        let ok = match (n, self.play.picks.iter().position(|&p| p)) {
                            (0, _) if *min == 0 => "Choose none".to_string(),
                            (1, Some(k)) => {
                                let name = &cards[k].name;
                                format!("Choose {}", name.split(", ").next().unwrap_or(name))
                            }
                            (n, _) if n > 1 => format!("Choose these {}", n),
                            _ => "Choose".to_string(),
                        };
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(n >= *min && n <= *max, |ui: &mut Ui| main_button(ui, ok, Tone::Primary))
                                .clicked()
                            {
                                let v = (0..options.len()).filter(|&k| self.play.picks[k]).collect();
                                self.play_send(Answer::Pick(v));
                            }
                            if *min == 0 && n > 0 && side_button(ui, "None").clicked() {
                                self.play_send(Answer::Pick(Vec::new()));
                            }
                            if side_button(ui, "Bot's choice").clicked() {
                                self.play_send(Answer::Auto);
                            }
                        });
                        self.hint_row(ui);
                        return;
                    }
                }
                // The rest: the same controls as the text view.
                if let Ask::Pick { options, .. } = &ask {
                    if options.iter().any(|o| o.contains("(P")) {
                        ui.label(
                            RichText::new("Or click the glowing cards on the table.")
                                .small()
                                .color(Color32::from_rgb(235, 215, 130)),
                        );
                    }
                }
                // The card that asks, next to the question.
                let source = match &ask {
                    Ask::Pick { prompt, .. } | Ask::YesNo { prompt, .. } | Ask::Number { prompt, .. } => {
                        recap::prompt_card(prompt).and_then(|n| self.db.get(n)).cloned()
                    }
                    _ => None,
                };
                match source {
                    Some(card) => {
                        ui.horizontal_top(|ui| {
                            let r = self.table_card(ui, &card, if phone { 80.0 } else { 110.0 }, None, false);
                            self.note_hover(&r, &card.name);
                            if phone && r.clicked() {
                                self.play.inspect = Some(Inspect {
                                    key: format!("look {}", card.name),
                                    card,
                                    note: String::new(),
                                    items: Vec::new(),
                                });
                            }
                            ui.vertical(|ui| self.question(ui));
                        });
                    }
                    None => self.question(ui),
                }
            });
    }

    /// The click menu, at the pointer.
    fn table_menu(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.play.menu.clone() else {
            return;
        };
        let mut close = false;
        let mut send = None;
        let area = egui::Area::new(egui::Id::unique("table_click_menu"))
            .fixed_pos(menu.pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(&menu.title).strong());
                    for (label, a) in &menu.items {
                        if ui.button(label).clicked() {
                            send = Some(a.clone());
                        }
                    }
                    if small_btn(ui, "Cancel").clicked() {
                        close = true;
                    }
                });
            });
        if ctx.input(|i| i.pointer.any_click())
            && !area.response.hovered()
            && send.is_none()
            && !close
        {
            // A click elsewhere closes it (not on the frame it opened).
            if self.play.menu_age > 0 {
                close = true;
            }
        }
        self.play.menu_age += 1;
        if let Some(a) = send {
            self.play.menu = None;
            self.play_send(a);
        } else if close {
            self.play.menu = None;
        }
    }

    /// A permanent opened to read: its card, whose it is and what is on it.
    fn inspect_perm(&self, v: &GameView, x: &PermView, items: Vec<(String, Answer)>) -> Inspect {
        let art = self.play.token_pick.get(&x.id).copied().flatten();
        let mut note = vec![if x.ctrl == v.seat {
            "Yours".to_string()
        } else {
            format!("P{}'s", x.ctrl)
        }];
        if x.creature {
            note.push(format!("{}/{}", x.p, x.t));
        }
        if x.planeswalker {
            note.push(format!("loyalty {}", x.loyalty));
        }
        if x.damage > 0 {
            note.push(format!("{} damage", x.damage));
        }
        if x.counters != 0 {
            note.push(format!("{:+}/{:+} from counters", x.counters, x.counters));
        }
        if x.other_counters > 0 {
            note.push(format!("{} other counters", x.other_counters));
        }
        if x.tapped {
            note.push("tapped".into());
        }
        if let Some(h) = x.attached.and_then(|h| v.perms.iter().find(|y| y.id == h)) {
            note.push(format!("on {}", h.name));
        }
        let on: Vec<&str> = v
            .perms
            .iter()
            .filter(|y| y.attached == Some(x.id))
            .map(|y| y.name.as_str())
            .collect();
        if !on.is_empty() {
            note.push(format!("with {}", on.join(", ")));
        }
        Inspect {
            card: perm_card(&self.db, x, art),
            key: format!("perm {}", x.id),
            note: note.join(" · "),
            items,
        }
    }

    /// Opens a card to read, or - when it is already open and can do just one thing - does
    /// that (tap to read, tap again to play).
    fn open_inspect(&mut self, i: Inspect) {
        match second_tap(self.play.inspect.take().as_ref(), &i) {
            None => self.play.inspect = Some(i),
            Some(Some(a)) => self.play_send(a),
            Some(None) => {}
        }
    }

    /// The opened card: along the bottom of the table, above your hand, so the next card in
    /// hand can be tapped straight away. A tap beside it closes it (`clicked`: this frame's
    /// tap was on a card or button of the table, which decides for itself).
    fn inspect_sheet(&mut self, ctx: &egui::Context, clicked: bool) {
        let Some(i) = self.play.inspect.clone() else {
            return;
        };
        let screen = ctx.content_rect();
        let table = self.play.table_rect.unwrap_or(screen);
        let width = (screen.width() - 16.0).min(460.0);
        let mut send = None;
        let mut close = false;
        let area = egui::Area::new(egui::Id::unique("table_inspect"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(pos2(table.center().x, table.bottom()))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    let inner = width - 16.0;
                    ui.set_width(inner);
                    ui.horizontal_top(|ui| {
                        let w = (inner * 0.42).min(170.0);
                        let tex = self.full_texture(&i.card);
                        card_widget(
                            ui,
                            CardLook {
                                card: &i.card,
                                width: w,
                                image: tex.as_ref(),
                                badge: None,
                                dimmed: false,
                                selected: false,
                            },
                        );
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            // The name, and the close button in the corner.
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                close = ui.button("×").on_hover_text("Close").clicked();
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
                                    ui.add(egui::Label::new(RichText::new(&i.card.name).strong()).wrap());
                                });
                            });
                            if !i.note.is_empty() {
                                ui.label(RichText::new(&i.note).small().weak());
                            }
                            // The actions scroll with the text: a card with many (an equip
                            // for each creature) would have covered the whole table.
                            ScrollArea::vertical()
                                .id_salt("inspect_text")
                                .max_height((w * CARD_RATIO - ui.min_rect().height()).max(90.0))
                                .show(ui, |ui| {
                                    for (label, a) in &i.items {
                                        let b = egui::Button::new(RichText::new(label).strong()).wrap();
                                        if ui.add(b).clicked() {
                                            send = Some(a.clone());
                                        }
                                    }
                                    ui.label(RichText::new(i.card.front_text()).small());
                                    if let Some(b) = i.card.back_face() {
                                        ui.label(
                                            RichText::new(format!("Other side: {} - {}", b.name, b.oracle_text))
                                                .small()
                                                .weak(),
                                        );
                                    }
                                });
                        });
                    });
                });
            });
        let beside = ctx.input(|i| {
            i.pointer.any_click()
                && i.pointer.interact_pos().is_some_and(|p| !area.response.rect.contains(p))
        });
        close |= beside && !clicked;
        if let Some(a) = send {
            self.play.inspect = None;
            self.play_send(a);
        } else if close {
            self.play.inspect = None;
        }
    }

    /// A phone's table: a new status message ("Opt can't be played right now") over the
    /// table for a few seconds, instead of a status row that is there all game.
    fn table_toast(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        if self.play.toast.0 != self.status {
            self.play.toast = (self.status.clone(), now);
        }
        let left = 4.0 - (now - self.play.toast.1);
        if left <= 0.0 || self.status.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        let table = self.play.table_rect.unwrap_or(ctx.content_rect());
        egui::Area::new(egui::Id::unique("table_toast"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .pivot(Align2::CENTER_TOP)
            .fixed_pos(pos2(table.center().x, table.top() + 6.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(ctx.content_rect().width() - 40.0);
                    ui.label(&self.status);
                });
            });
    }

    fn open_menu(&mut self, ctx: &egui::Context, title: String, items: Vec<(String, Answer)>) {
        let pos = ctx.pointer_interact_pos().unwrap_or(pos2(400.0, 300.0)) + vec2(8.0, 8.0);
        self.play.menu = Some(Menu { title, items, pos });
        self.play.menu_age = 0;
    }

    /// What a click on the table does, for the question being asked.
    fn table_click(&mut self, c: Click, v: &GameView, ask: Option<&Ask>, ctx: &egui::Context) {
        if let Click::Send(a) = c {
            self.play_send(a);
            return;
        }
        let Some(ask) = ask else { return };
        // Actions on a card, by name.
        // Actions on a card, by name and by where it is: a hand card's are casts and land
        // plays, the command zone's the commander cast, a permanent's its abilities.
        #[derive(PartialEq)]
        enum From {
            Hand,
            Command,
            Field,
        }
        let card_actions = |name: &str, from: From, perm: Option<u32>| -> Vec<(String, Answer)> {
            let cast = |l: &str| l.starts_with("Cast ") || l.starts_with("Play land");
            match ask {
                Ask::Act { actions, .. } => actions
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| on_object(a, name, perm))
                    .filter(|(_, a)| match from {
                        From::Hand => cast(&a.label) && !a.label.contains("command zone"),
                        From::Command => a.label.contains("command zone"),
                        From::Field => !cast(&a.label),
                    })
                    .filter_map(|(k, a)| {
                        let label = recap::action_label(a, false);
                        if a.payable {
                            Some((label, Answer::Pick(vec![k])))
                        } else if a.auto_ok {
                            Some((format!("{}  (tap for me)", label), Answer::AutoTap(k)))
                        } else {
                            None
                        }
                    })
                    // Copies of a card offer the same action once each: one is enough.
                    .fold(Vec::new(), |mut acc: Vec<(String, Answer)>, (l, a)| {
                        if !acc.iter().any(|(m, _)| *m == l) {
                            acc.push((l, a));
                        }
                        acc
                    }),
                _ => Vec::new(),
            }
        };
        // Why a card of yours can't be played, as far as the table can tell.
        let cant = |name: &str, verb: &str| -> String {
            let now = format!("can't be {} right now", verb);
            let (Ask::Act { window, .. }, Some(card)) = (ask, self.db.get(name)) else { return now };
            match (*window, card.is_land(), card.mana_cost.as_str()) {
                (true, true, _) => "can only be played in your main phase".into(),
                (false, true, _) => "can't be played: you've had your land for this turn".into(),
                (_, _, "") => now,
                (_, _, cost) => format!("{} (it costs {})", now, cost),
            }
        };
        match c {
            Click::Hand(slot, name) => {
                if let Ask::Pick { prompt, options, min, max, .. } = ask {
                    let hand = v.players.get(v.seat).map_or(&[][..], |p| &p.hand[..]);
                    if let Some(k) = hand_option(prompt, options, hand, slot) {
                        self.choose(k, *min, *max);
                    }
                    return;
                }
                if !matches!(ask, Ask::Act { .. }) {
                    // In combat or while paying: just to read it.
                    if ctx.content_rect().width() < super::super::NARROW_WIDTH {
                        self.open_inspect(Inspect {
                            card: hand_card(&self.db, &name),
                            key: format!("hand {} {}", slot, name),
                            note: String::new(),
                            items: Vec::new(),
                        });
                    }
                    return;
                }
                let items = card_actions(&name, From::Hand, None);
                // A phone: the tap opens the card, with "Cast" on it (nothing to point with
                // to read it first).
                if ctx.content_rect().width() < super::super::NARROW_WIDTH {
                    let note = if items.is_empty() { recap::capital(&cant(&name, "played")) } else { String::new() };
                    self.open_inspect(Inspect {
                        card: hand_card(&self.db, &name),
                        key: format!("hand {} {}", slot, name),
                        note,
                        items,
                    });
                    return;
                }
                match items.len() {
                    0 => self.status = format!("{} {}.", name, cant(&name, "played")),
                    1 => self.play_send(items[0].1.clone()),
                    _ => self.open_menu(ctx, name, items),
                }
            }
            Click::Command(name) => {
                let items = card_actions(&name, From::Command, None);
                if ctx.content_rect().width() < super::super::NARROW_WIDTH {
                    let note = if items.is_empty() { recap::capital(&cant(&name, "cast")) } else { "Command zone".into() };
                    self.open_inspect(Inspect {
                        card: hand_card(&self.db, &name),
                        key: format!("command {}", name),
                        note,
                        items,
                    });
                    return;
                }
                match items.len() {
                    0 => self.status = format!("{} {}.", name, cant(&name, "cast")),
                    1 => self.play_send(items[0].1.clone()),
                    _ => self.open_menu(ctx, name, items),
                }
            }
            Click::Perm(id) => {
                let Some(x) = v.perms.iter().find(|x| x.id == id).cloned() else {
                    return;
                };
                // In combat a phone's tap on anything that can't attack or block opens it.
                let idle = match ask {
                    Ask::Attack { attackers, walkers, .. } => {
                        !attackers.iter().any(|a| a.0 == id) && option_of(walkers, id).is_none()
                    }
                    Ask::Block { attackers, blockers, .. } => {
                        !attackers.iter().any(|a| a.0 == id) && !blockers.iter().any(|b| b.0 == id)
                    }
                    _ => false,
                };
                if idle && ctx.content_rect().width() < super::super::NARROW_WIDTH {
                    let i = self.inspect_perm(v, &x, Vec::new());
                    self.open_inspect(i);
                    return;
                }
                match ask {
                    Ask::Attack { attackers, walkers, .. } => {
                        if let Some(d) = option_of(walkers, id) {
                            self.play.attack_target = d;
                        }
                        if let Some(k) = attackers.iter().position(|a| a.0 == id) {
                            if self.play.attacks.len() != attackers.len() {
                                self.play.attacks = vec![None; attackers.len()];
                            }
                            self.play.attacks[k] = match self.play.attacks[k] {
                                Some(_) => None,
                                None => Some(self.play.attack_target),
                            };
                        }
                    }
                    Ask::Block {
                        attackers,
                        blockers,
                        ..
                    } => {
                        if attackers.iter().any(|a| a.0 == id) {
                            self.play.block_sel = Some(id);
                        } else if let Some(k) = blockers.iter().position(|b| b.0 == id) {
                            if self.play.blocks.len() != blockers.len() {
                                self.play.blocks = vec![None; blockers.len()];
                            }
                            self.play.blocks[k] = match (self.play.blocks[k], self.play.block_sel) {
                                // Already on another attacker: it moves to the chosen one.
                                (Some(b), Some(a)) if a != b && blockers[k].2.contains(&a) => Some(a),
                                (Some(_), _) => None,
                                (None, Some(a)) if blockers[k].2.contains(&a) => Some(a),
                                (None, Some(_)) => {
                                    self.status = format!("{} can't block that attacker.", x.name);
                                    None
                                }
                                (None, None) => {
                                    self.status = "Click an attacker first.".into();
                                    None
                                }
                            };
                        }
                    }
                    Ask::Pick { perms, min, max, .. } => {
                        if let Some(k) = option_of(perms, id) {
                            self.choose(k, *min, *max);
                        }
                    }
                    _ => {
                        let mut items = card_actions(&x.name, From::Field, Some(x.id));
                        // Tapping for mana.
                        if self.play.edits_ok {
                            if let Some(s) = v.sources.iter().find(|s| s.id == id) {
                                for c in 0..6u8 {
                                    if s.colors & (1 << c) != 0 {
                                        items.push((
                                            format!("Tap for {{{}}}", POOL_NAMES[c as usize]),
                                            Answer::Tap { id, color: c },
                                        ));
                                    }
                                }
                            } else if x.land && x.ctrl == v.seat && x.tapped {
                                self.status = format!("{} is already tapped.", x.name);
                            }
                        }
                        // A phone: a tap opens the card to read, except on something that only
                        // taps for one kind of mana.
                        let mana = items.iter().all(|i| matches!(i.1, Answer::Tap { .. }));
                        if ctx.content_rect().width() < super::super::NARROW_WIDTH
                            && !(mana && items.len() == 1)
                        {
                            let i = self.inspect_perm(v, &x, items);
                            self.open_inspect(i);
                            return;
                        }
                        match items.len() {
                            0 => {}
                            1 => self.play_send(items[0].1.clone()),
                            _ => self.open_menu(ctx, x.name.clone(), items),
                        }
                    }
                }
            }
            Click::Send(_) => {}
        }
    }

    /// A tap on option `k`. One to choose: a second tap on it confirms (true: the answer is
    /// sent). The first tap only chooses, also on the one marked for you as the bot's pick.
    fn choose(&mut self, k: usize, min: usize, max: usize) -> bool {
        let chosen = self.play.picks.get(k) == Some(&true);
        let again = self.play.tapped.replace(k) == Some(k);
        if max != 1 || !chosen {
            self.toggle_pick(k, max);
        } else if again {
            self.play_send(Answer::Pick(vec![k]));
            return true;
        } else if min == 0 {
            // "Up to one": the bot's pick can be left out with a tap.
            self.toggle_pick(k, max);
        }
        false
    }

    fn toggle_pick(&mut self, k: usize, max: usize) {
        if k >= self.play.picks.len() {
            return;
        }
        let was = self.play.picks[k];
        if max == 1 {
            self.play.picks.iter_mut().for_each(|p| *p = false);
        }
        self.play.picks[k] = !was;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_set_says_what_gets_through() {
        let mut v = GameView::default();
        let at = |id, p| PermView { id, p, attacking: true, attack_target: Some(1), ..Default::default() };
        let blocker = |id, of| PermView { id, ctrl: 1, blocking: true, blocks: Some(of), ..Default::default() };
        let mut play = PlayState::default();
        let mut says = |v: &GameView| {
            play.set_view(v.clone());
            phase_label(v, "After blockers (combat tricks)", &play.blocked)
        };
        v.perms = vec![at(1, 4), at(2, 6)];
        assert_eq!(says(&v), "Blocks are set: 2 unblocked, for 10 - combat tricks?");
        v.perms.push(blocker(3, 2));
        assert_eq!(says(&v), "Blocks are set: 1 unblocked, for 4 - combat tricks?");
        v.perms.pop();
        assert_eq!(says(&v), "Blocks are set: 1 unblocked, for 4 - combat tricks?", "its blocker died");
        v.perms.push(blocker(4, 1));
        assert_eq!(says(&v), "All blocked - combat tricks?");
        says(&GameView::default());
        v.perms.pop();
        assert_eq!(says(&v), "Blocks are set: 2 unblocked, for 10 - combat tricks?", "the next combat");
    }

    #[test]
    fn a_tax_you_cannot_pay_only_asks_to_go_on() {
        let pay = |auto_ok| Ask::Pay {
            prompt: "Pay a cost".into(),
            cost: "{2}".into(),
            missing: "{2}".into(),
            auto_ok,
        };
        let mut v = GameView::default();
        assert!(cant_pay(&pay(false), &v), "no source left");
        assert!(!cant_pay(&pay(true), &v));
        v.sources.push(crate::playtest::human::SourceView::default());
        assert!(!cant_pay(&pay(false), &v), "a source left to tap by hand");
        let q = "P1's Mana Leak counters Opt unless you pay {3}. Pay?";
        let why = Some("P1's Mana Leak counters Opt unless you pay {3}.".to_string());
        assert_eq!(pay_reason("Pay a cost", "{3}", q, 0), why);
        assert_eq!(pay_reason("Pay a cost", "{2}", q, 0), None, "another cost");
        assert_eq!(pay_reason("Pay for Opt", "{3}", q, 0), None, "it has a name");
    }

    #[test]
    fn abilities_go_to_the_permanent_by_id_cast_options_by_name() {
        let jace = ActOption { label: "Jace: [-1]: surveil 1.".into(), perm: Some(7), ..Default::default() };
        assert!(on_object(&jace, "Jace", Some(7)), "a card-less token's ability is on it");
        assert!(!on_object(&jace, "Jace", Some(8)), "not on another permanent of that name");
        assert!(!on_object(&jace, "Jace", None), "nor on a card in hand");
        let cast = ActOption { label: "Cast Opt".into(), card: Some("Opt".into()), ..Default::default() };
        assert!(on_object(&cast, "Opt", None));
        assert!(on_object(&cast, "Opt", Some(3)), "options without a permanent go by name");
    }

    #[test]
    fn a_second_tap_plays_only_the_open_card() {
        let card = |key: &str, n: usize| Inspect {
            card: Card::default(),
            key: key.into(),
            note: String::new(),
            items: (0..n).map(|k| (format!("Cast {}", k), Answer::Pick(vec![k]))).collect(),
        };
        assert_eq!(second_tap(None, &card("a", 1)), None, "the first tap opens it");
        assert_eq!(second_tap(Some(&card("a", 1)), &card("b", 1)), None, "another card opens");
        assert_eq!(second_tap(Some(&card("a", 1)), &card("a", 1)), Some(Some(Answer::Pick(vec![0]))));
        assert_eq!(second_tap(Some(&card("a", 0)), &card("a", 0)), Some(None), "nothing to do: it closes");
        assert_eq!(second_tap(Some(&card("a", 2)), &card("a", 2)), Some(None), "several: use the buttons");
    }

    #[test]
    fn a_target_choice_stays_on_the_table_when_all_of_it_is_there() {
        let perm = |id, name: &str, ctrl| PermView {
            id,
            name: name.into(),
            ctrl,
            creature: true,
            p: 2,
            t: 2,
            ..Default::default()
        };
        let v = GameView {
            players: vec![Default::default(); 3],
            perms: vec![
                perm(1, "Wolf token", 2),
                perm(2, "Wolf token", 2),
                perm(3, "Bear", 0),
                PermView { creature: false, land: true, ..perm(4, "Forest", 0) },
                PermView { creature: false, land: true, ..perm(5, "Forest", 0) },
            ],
            ..Default::default()
        };
        let on = |o: &[&str], ids: &[Option<u32>], max| {
            all_on_table(&o.iter().map(|s| s.to_string()).collect::<Vec<_>>(), ids, max, &v)
        };
        // "Any target", in the engine's words.
        let any = ["P1 (4 life)", "P2 Smaug (36 life)", "You (28 life)", "Bear 2/2 (P0)"];
        assert!(on(&any, &[None, None, None, Some(3)], 1));
        let forests = ["Forest (P0)", "Forest (P0)"];
        assert!(on(&forests, &[Some(4), Some(5)], 1));
        assert!(!on(&forests, &[Some(4), Some(5)], 2), "stacked as one card");
        let wolves = ["Wolf token 2/2 (P2)", "Wolf token 2/2 (P2)", "Bear 2/2 (P0)"];
        assert!(on(&wolves, &[Some(1), Some(2), Some(3)], 2));
        assert!(!on(&["Bear 2/2 (P0)", "Opt"], &[Some(3), None], 1), "a card that isn't on the battlefield");
        assert!(!on(&["P1 (4 life)", "P2 (4 life)"], &[], 1), "players only: the window has room");
        assert_eq!(option_of(&[None, Some(2)], 2), Some(1), "the second of two alike, the only one allowed");
        assert_eq!(option_of(&[None, Some(2)], 1), None, "its twin can't be chosen");
        assert_eq!(option_player("P2 Smaug (36 life)", &v), Some(2));
        assert_eq!(option_player("P7 (36 life)", &v), None);
        assert_eq!(option_player("Pacifism (P2)", &v), None);
    }

    #[test]
    fn a_discard_is_chosen_in_the_hand_itself() {
        let names = |n: &[&str]| n.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let hand = names(&["Plains", "Opt", "Plains"]);
        assert!(all_in_hand("Discard a card", &hand, &hand));
        assert!(all_in_hand("Discard a card", &names(&["Opt"]), &hand));
        assert!(!all_in_hand("Discard a card", &names(&["Opt", "Opt"]), &hand), "only one Opt");
        assert!(!all_in_hand("Search your library for a card", &names(&["Plains"]), &hand));
        assert_eq!(hand_option("Discard a card", &hand, &hand, 2), Some(2), "the second Plains");
        assert_eq!(hand_option("Discard a card", &names(&["Opt", "Plains"]), &hand, 0), Some(1));
        assert_eq!(hand_option("Discard a card", &names(&["Opt"]), &hand, 0), None);
        let lands = names(&["Plains (P0)", "Plains (P0)"]);
        assert_eq!(hand_option("Sacrifice a land", &lands, &hand, 0), None, "the battlefield's Plains");
        let library = names(&["Plains"]);
        assert_eq!(hand_option("Search your library for a card", &library, &hand, 0), None);
    }

    #[test]
    fn an_attack_on_you_says_how_much() {
        let hit = |p, at| PermView { ctrl: 1, p, attacking: true, attack_target: Some(at), ..Default::default() };
        let v = GameView { perms: vec![hit(3, 0), hit(2, 0), hit(9, 2)], active: 1, ..Default::default() };
        assert_eq!(phase_label(&v, "Before blockers", &HashSet::new()), "You're attacked for 5 - respond before blocking?");
        assert_eq!(phase_label(&v, "Declare blockers step (P1's turn)", &HashSet::new()), "P1 attacked, blocks are set - respond?");
    }

    #[test]
    fn space_never_replaces_a_half_made_choice_with_the_bots() {
        let sent = |p: &[bool], min, max| space_pick(p, 3, min, max, &[0, 1]);
        assert_eq!(sent(&[true, true, false], 2, 2), Some(Answer::Pick(vec![0, 1])));
        assert_eq!(sent(&[false, true, true], 2, 2), Some(Answer::Pick(vec![1, 2])));
        assert_eq!(sent(&[false, true, false], 2, 2), None, "one more to choose");
        assert_eq!(sent(&[true, true, false], 3, 3), Some(Answer::Auto), "untouched");
        assert_eq!(sent(&[], 2, 2), Some(Answer::Auto));
    }

    #[test]
    fn log_lines_split_into_round_and_actor() {
        assert_eq!(split_round("R7 P3 casts X"), (Some(7), " P3 casts X"));
        assert_eq!(split_round("Round over"), (None, "Round over"));
        assert_eq!(actor(" P3 casts X"), Some(3));
        assert_eq!(actor("  (P0 lets the bot play)"), Some(0));
        assert_eq!(actor("  Bojuka Bog targets P1"), None);
    }

    #[test]
    fn a_button_names_a_choice_in_short() {
        assert_eq!(short_choice("Whiplash, Vengeful Engineer 2/2 (P2)"), "Whiplash 2/2 (P2)");
        assert_eq!(short_choice("Elf token 1/1 (P1)"), "Elf token 1/1 (P1)");
    }

    #[test]
    fn choice_options_name_their_cards() {
        assert_eq!(
            option_card_name("Gollum the Abandoned 2/2 (P3)"),
            "Gollum the Abandoned"
        );
        assert_eq!(
            option_card_name("Chandra, Torch of Defiance [4] (P2)"),
            "Chandra, Torch of Defiance"
        );
        assert_eq!(option_card_name("Stasis Snare"), "Stasis Snare");
        assert_eq!(option_card_name("Stasis Snare (bot)"), "Stasis Snare");
        assert_eq!(step_index("After blockers (combat tricks)"), Some(5));
        assert_eq!(step_index("Main phase 2"), Some(6));
        assert_eq!(step_index("Declare attackers"), Some(4));
    }
}
