//! Game night: the page for a real league game at the table (`gamenight` holds the game
//! itself). Made for a phone held in one hand: one header row, a panel with large life
//! buttons per player, and everything else in sheets. Every change is saved at once.

use super::{GuiApp, page_title, small_btn, step_button, text_row};
use crate::db::CardDb;
use crate::deck::Deck;
use crate::gamenight::{self as gn, Night, Person};
use crate::games::GameLog;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, RichText, ScrollArea, Stroke, Ui, vec2,
};

const GOLD: Color32 = super::theme::GOLD;
const WARN: Color32 = super::theme::WARN;
const GOOD: Color32 = super::theme::GOOD;
/// Taps on the same number within this many seconds are one step to undo.
const JOIN_SECS: f32 = 1.5;
const FORECAST_GAMES: u32 = 600;
/// Below this width (a phone with large text) rows that sit side by side are split.
const TIGHT: f32 = 300.0;

type Forecast = (u64, Option<(f32, f32)>);

#[derive(Default)]
pub struct NightUi {
    pub game: Night,
    sheet: Option<Sheet>,
    last_tap: Option<web_time::Instant>,
    /// Setting up: the players tapped so far, in turn order (names; ours is "me").
    order: Vec<String>,
    guests: Vec<String>,
    guest_text: String,
    /// The saved list played (None = the open deck).
    list: Option<String>,
    /// The forecast for this table: running, or already tried for the game started then.
    forecast_rx: Option<std::sync::mpsc::Receiver<Forecast>>,
    forecast_for: u64,
    /// When this tab took in a change made in another one: taps meant for the old page are
    /// ignored for a moment.
    synced: Option<web_time::Instant>,
}

enum Sheet {
    /// A player's commander damage, poison and commander.
    Player { seat: usize, commander: Option<String> },
    Note { from: usize, text: String, decided: bool },
    Finish(Finish),
}

struct Finish {
    winner: Option<usize>,
    turns: u32,
    how: String,
    mana: String,
    card: String,
    /// "Throw away" was tapped once.
    sure: bool,
}

/// A commander's name without its title: "Smaug, Wicked Worm" is "Smaug" at the table.
fn short(name: &str) -> &str {
    if name == crate::deck::PIPER {
        return "Piper";
    }
    name.split(',').next().unwrap_or(name)
}

fn shorts(names: &[String]) -> String {
    names.iter().map(|n| short(n)).collect::<Vec<_>>().join(" + ")
}

/// A text field for a card name with up to six matches under it as buttons; the one tapped.
fn card_search(ui: &mut Ui, db: &CardDb, text: &mut String, hint: &str, commanders: bool) -> Option<String> {
    ui.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
    let q = crate::db::normalize(text);
    if q.len() < 3 {
        return None;
    }
    let mut hits: Vec<(bool, &str)> = db
        .cards
        .iter()
        .zip(&db.norm)
        .filter(|(c, n)| n.contains(&q) && (!commanders || c.can_be_commander()))
        .map(|(c, n)| (!n.starts_with(&q), c.name.as_str()))
        .collect();
    hits.sort();
    let mut got = None;
    if hits.is_empty() {
        ui.label(RichText::new("No league card has that name.").weak());
    }
    ui.horizontal_wrapped(|ui| {
        for (_, name) in hits.iter().take(6) {
            if small_btn(ui, *name).clicked() {
                got = Some(name.to_string());
            }
        }
    });
    got
}

/// One of a row of choices.
fn choice(ui: &mut Ui, on: bool, text: &str) -> bool {
    let fill = if on { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.inactive.weak_bg_fill };
    ui.add(egui::Button::new(text).fill(fill)).clicked()
}

/// `- n +`, with an extra +5 for damage. Returns the change.
fn stepper(ui: &mut Ui, n: u32, danger: u32, five: bool) -> i32 {
    let mut by = 0;
    if step_button(ui, "-").clicked() {
        by = -1;
    }
    let text = RichText::new(n.to_string()).size(18.0).strong();
    let text = if n >= danger { text.color(WARN) } else { text };
    ui.add_sized([30.0, 24.0], egui::Label::new(text));
    if step_button(ui, "+").clicked() {
        by = 1;
    }
    if five && step_button(ui, "+5").clicked() {
        by = 5;
    }
    by
}

impl NightUi {
    pub fn load(dir: &std::path::Path) -> NightUi {
        NightUi {
            game: Night::load(dir),
            ..Default::default()
        }
    }

    /// True for a tap that follows another closely (one step to undo).
    fn join(&mut self) -> bool {
        let now = web_time::Instant::now();
        let close = self
            .last_tap
            .is_some_and(|t| now.duration_since(t).as_secs_f32() < JOIN_SECS);
        self.last_tap = Some(now);
        close
    }
}

impl GuiApp {
    /// Takes in what another tab of the app did to the game. Called before anything of the
    /// page is drawn, so a change is never made to an old copy.
    pub(super) fn night_sync(&mut self) {
        if crate::vfs::refresh(self.data_dir.join(gn::FILE)) {
            self.night.game = Night::load(&self.data_dir);
            self.night.sheet = None;
            self.night.last_tap = None;
            self.night.synced = Some(web_time::Instant::now());
            self.night_logged();
            self.status = "Game updated from another tab.".into();
        }
    }

    /// Greys the page out for a moment after `night_sync` changed it.
    fn night_settle(&mut self, ui: &mut Ui) {
        let Some(t) = self.night.synced else { return };
        let left = 0.7 - t.elapsed().as_secs_f32();
        if left > 0.0 {
            ui.disable();
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32(left));
        } else {
            self.night.synced = None;
        }
    }

    fn save_night(&mut self) {
        if let Err(e) = self.night.game.save(&self.data_dir) {
            self.status = format!("Not saved: {}", e);
        }
    }

    /// The header while a game runs: the turn number (with a correction) and undo.
    pub(super) fn night_bar(&mut self, ui: &mut Ui) {
        self.night_settle(ui);
        let turn = self.night.game.board.turn;
        let mut to = turn;
        ui.label(RichText::new(format!("Turn {}", turn)).size(18.0).strong().color(GOLD));
        if step_button(ui, "-").on_hover_text("Correct the turn number").clicked() {
            to -= 1;
        }
        if step_button(ui, "+").on_hover_text("Correct the turn number").clicked() {
            to += 1;
        }
        if to != turn {
            self.night.game.set_turn(to);
            self.save_night();
        }
        let can = !self.night.game.undo.is_empty();
        if ui.add_enabled(can, egui::Button::new("Undo")).clicked() {
            self.night.game.undo();
            self.night.last_tap = None;
            self.save_night();
        }
    }

    pub(super) fn night_tab(&mut self, ui: &mut Ui) {
        self.night_forecast(ui.ctx());
        self.night_settle(ui);
        if self.night.game.playing() {
            self.night_game(ui);
            self.night_sheet(ui.ctx());
        } else {
            ScrollArea::vertical()
                .id_salt("night_setup")
                .max_height((ui.available_height() - 60.0).max(120.0))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let window = ui.ctx().content_rect().width() - 16.0;
                    ui.set_max_width(window.min(900.0));
                    if self.night.game.saved.is_some() {
                        self.night_saved(ui);
                    }
                    if self.night.game.thrown.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Game thrown away. Nothing was logged.");
                            if ui.button("Bring it back").clicked() {
                                self.night.game.bring_back();
                                self.save_night();
                            }
                        });
                    }
                    self.night_setup(ui);
                });
            self.night_start_row(ui);
        }
    }

    // ------------------------------------------------------------------ before the game

    /// Everyone who can sit down: us, the next table's players, the rest of the league, guests.
    fn night_people(&self) -> Vec<Person> {
        let mut v = vec![Person {
            name: "me".into(),
            commanders: self.night_deck().commanders().into_iter().cloned().collect(),
            me: true,
        }];
        let mut league: Vec<_> = self
            .table
            .opponents
            .iter()
            .filter(|o| !o.player.trim().is_empty())
            .collect();
        league.sort_by_key(|o| !o.at_next_table);
        for o in league {
            let mut commanders: Vec<String> = o
                .playable(&self.db)
                .map(|d| d.commanders().into_iter().cloned().collect())
                .unwrap_or_default();
            if commanders.is_empty() && !o.commander.trim().is_empty() {
                commanders.push(o.commander.trim().to_string());
            }
            v.push(Person { name: o.player.trim().to_string(), commanders, me: false });
        }
        v.extend(self.night.guests.iter().map(|g| Person { name: g.clone(), ..Default::default() }));
        v
    }

    /// The list we play: a saved one, or the open deck.
    fn night_deck(&self) -> Deck {
        self.night
            .list
            .as_ref()
            .and_then(|n| {
                let path = crate::paths::decks_dir(&self.data_dir).join(format!("{}.txt", n));
                Deck::load(&path, &self.db).ok()
            })
            .unwrap_or_else(|| Deck { name: self.deck_name.clone(), ..self.deck.clone() })
    }

    fn night_setup(&mut self, ui: &mut Ui) {
        page_title(ui, "Game night");
        ui.label("Tap the players in turn order, starting with whoever goes first.");
        let people = self.night_people();
        self.night.order.retain(|n| people.iter().any(|p| p.name == *n));
        let gap = ui.spacing().item_spacing.x;
        let columns = match ui.available_width() {
            w if w < TIGHT => 1,
            w if w < 760.0 => 2,
            _ => 3,
        };
        let w = if columns == 1 {
            ui.available_width()
        } else {
            ((ui.available_width() - gap * (columns as f32 - 1.0)) / columns as f32).floor()
        };
        for row in people.chunks(columns) {
            ui.horizontal(|ui| {
                for p in row {
                    let at = self.night.order.iter().position(|n| *n == p.name);
                    let title = match at {
                        Some(k) => format!("{}. {}", k + 1, if p.me { "You" } else { &p.name }),
                        None => (if p.me { "You" } else { &p.name }).to_string(),
                    };
                    let under = match (p.commanders.is_empty(), p.me) {
                        (false, _) => shorts(&p.commanders),
                        (true, true) => "no deck open".into(),
                        (true, false) => "commander not known".into(),
                    };
                    let mut b = egui::Button::new("").min_size(vec2(w, 52.0));
                    if at.is_some() {
                        b = b.fill(ui.visuals().selection.bg_fill);
                    }
                    let full = self.night.order.len() >= gn::MAX_PLAYERS;
                    let open = at.is_some() || !full;
                    let resp = ui.add_enabled(open, b);
                    // Painted here, so the name and the commander are each centred.
                    let c = resp.rect.center();
                    for (text, y, size, color) in [
                        (title, -8.0, 17.0, if at.is_some() { GOLD } else { super::theme::TEXT }),
                        (under, 11.0, 12.0, super::theme::MUTED),
                    ] {
                        ui.painter().with_clip_rect(resp.rect.intersect(ui.clip_rect())).text(
                            c + vec2(0.0, y),
                            egui::Align2::CENTER_CENTER,
                            text,
                            if size > 14.0 { super::theme::display(size + 2.0) } else { FontId::proportional(size) },
                            if open { color } else { color.gamma_multiply(0.5) },
                        );
                    }
                    if resp.clicked() {
                        match at {
                            Some(k) => {
                                self.night.order.remove(k);
                            }
                            None => self.night.order.push(p.name.clone()),
                        }
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            let room = (ui.available_width() - 100.0).clamp(80.0, 260.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.night.guest_text)
                    .hint_text("Someone else's name")
                    .desired_width(room),
            );
            let name = gn::clean_name(&self.night.guest_text);
            let fresh = !name.is_empty() && !people.iter().any(|p| p.name.eq_ignore_ascii_case(&name));
            if ui.add_enabled(fresh, egui::Button::new("Add")).clicked() {
                if self.night.order.len() < gn::MAX_PLAYERS {
                    self.night.order.push(name.clone());
                }
                self.night.guests.push(name);
                self.night.guest_text.clear();
            }
        });
        ui.add_space(4.0);
        let deck = self.night_deck();
        ui.horizontal_wrapped(|ui| {
            ui.label("Your list:");
            let shown = self.night.list.clone().unwrap_or_else(|| self.deck_name.clone());
            self.night_list_box(ui, &shown);
        });
        let total = deck.total_count(&self.rules);
        let line = match &deck.commander {
            Some(c) => format!("{}, {} cards. It is saved with the result.", c, total),
            None => "No commander in this list: open the deck you're playing, or pick it here.".into(),
        };
        let fits = deck.commander.is_some() && total == self.rules.deck_size;
        ui.label(RichText::new(line).color(if fits { super::theme::MUTED } else { WARN }));
        ui.add_space(10.0);
        self.night_log_row(ui);
    }

    /// Picks the list we play, the open deck or a saved one; true when one was tapped.
    fn night_list_box(&mut self, ui: &mut Ui, shown: &str) -> bool {
        let mut picked = false;
        egui::ComboBox::from_id_salt("night_list")
            .selected_text(shown)
            .width(200.0)
            .show_ui(ui, |ui| {
                let open = format!("{} (open now)", self.deck_name);
                if ui.selectable_label(self.night.list.is_none(), open).clicked() {
                    self.night.list = None;
                    picked = true;
                }
                for n in &self.saved_decks {
                    if ui.selectable_label(self.night.list.as_ref() == Some(n), n).clicked() {
                        self.night.list = Some(n.clone());
                        picked = true;
                    }
                }
            });
        picked
    }

    /// The start button, always in reach under the list of players.
    fn night_start_row(&mut self, ui: &mut Ui) {
        let n = self.night.order.len();
        let me = self.night.order.iter().any(|p| p == "me");
        let ready = n >= gn::MIN_PLAYERS && me;
        let text = if ready {
            format!("Start with {} players", n)
        } else if n >= gn::MIN_PLAYERS {
            "Tap yourself in too".to_string()
        } else {
            format!("Pick {} to {} players", gn::MIN_PLAYERS, gn::MAX_PLAYERS)
        };
        ui.horizontal(|ui| {
            let size = vec2(230.0f32.min(ui.available_width() - 90.0), 48.0);
            let start = ui.add_enabled_ui(ready, |ui| super::theme::cel_button_sized(ui, &text, super::theme::Tone::Primary, 20.0, size));
            if start.inner.clicked() {
                let (people, deck) = (self.night_people(), self.night_deck());
                self.night_start(&people, &deck);
            }
            if n > 0 && ui.add(egui::Button::new("Clear").min_size(vec2(70.0, 52.0))).clicked() {
                self.night.order.clear();
            }
        });
    }

    /// How many real games are logged, with the log to copy.
    fn night_log_row(&mut self, ui: &mut Ui) {
        let log = self.game_log();
        let r = log.record(None);
        ui.separator();
        if r.played == 0 {
            ui.label(RichText::new("No games logged on this device yet.").weak());
            return;
        }
        ui.label(format!("Logged on this device: {} games, {} won.", r.played, r.won));
        ui.horizontal(|ui| {
            if ui.button("Copy the game log").clicked() {
                self.copy_game_log(ui.ctx());
            }
        });
    }

    /// The whole log as text; `research/tools/calibration.py --import` reads it.
    fn copy_game_log(&mut self, ctx: &egui::Context) {
        if let Ok(t) = serde_json::to_string_pretty(&GameLog::load(&self.data_dir)) {
            ctx.copy_text(t);
            self.status =
                "Game log copied. Paste it in your project chat to check the simulator against it.".into();
        }
    }

    fn night_start(&mut self, people: &[Person], deck: &Deck) {
        let seats: Vec<Person> = self
            .night
            .order
            .iter()
            .filter_map(|n| people.iter().find(|p| p.name == *n).cloned())
            .collect();
        let mut g = Night::start(seats, self.rules.starting_life, self.rules.session, gn::now());
        if deck.commander.is_some() {
            g.deck_name = deck.name.clone();
            g.deck = deck.to_text();
        }
        self.night.game = g;
        self.night.sheet = None;
        self.night.last_tap = None;
        self.save_night();
    }

    /// The decks across the table, when the simulator knows this exact game: four players,
    /// and every opponent in the league table with the commander they brought.
    fn night_opponents(&self) -> Option<Vec<Deck>> {
        let g = &self.night.game;
        if g.people.len() != 4 {
            return None;
        }
        g.people
            .iter()
            .filter(|p| !p.me)
            .map(|p| {
                let o = self.table.opponents.iter().find(|o| o.player.trim() == p.name)?;
                let d = self.table.deck_of(o, &self.db).ok()?;
                d.commanders().into_iter().eq(p.commanders.iter()).then_some(d)
            })
            .collect()
    }

    /// Runs the simulator's forecast for the game being played in the background, once, and
    /// stores it with the game: a prediction made before the result is known.
    fn night_forecast(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.night.forecast_rx {
            match rx.try_recv() {
                Ok((id, f)) => {
                    self.night.forecast_rx = None;
                    let g = &mut self.night.game;
                    if g.playing() && g.started == id && self.night_opponents().is_some() {
                        self.night.game.predicted = f.map(|f| f.0);
                        self.save_night();
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.night.forecast_rx = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(500)),
            }
            return;
        }
        let g = &self.night.game;
        if !g.playing() || g.predicted.is_some() || g.deck.is_empty() || self.night.forecast_for == g.started {
            return;
        }
        let id = g.started;
        let deck = Deck::from_text(&g.deck_name, &g.deck, &self.db);
        self.night.forecast_for = id;
        let Some(against) = self.night_opponents() else { return };
        let (tx, rx) = std::sync::mpsc::channel();
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        let on_workers =
            crate::webjobs::forecast(&deck, &against, &self.coll, &self.rules, FORECAST_GAMES, id, tx.clone());
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        let on_workers = false;
        if !on_workers {
            let (db, rules) = (self.db.clone(), self.rules.clone());
            crate::par::spawn(move || {
                let table: Vec<_> =
                    against.iter().map(|d| crate::playtest::Prepared::new(d, &db)).collect();
                let _ = tx.send((id, crate::games::predict(&deck, &table, &db, &rules, FORECAST_GAMES)));
            });
        }
        self.night.forecast_rx = Some(rx);
    }

    // ------------------------------------------------------------------ the game

    fn night_game(&mut self, ui: &mut Ui) {
        let phone = Self::narrow(ui);
        if !phone {
            ui.horizontal(|ui| self.night_bar(ui));
        }
        let n = self.night.game.people.len();
        let gap = 6.0;
        ui.spacing_mut().item_spacing = vec2(6.0, gap);
        // The last change (what Undo takes back), then the turn, note and end buttons.
        let foot = 52.0 + 22.0 + gap * 2.0;
        let room = (ui.available_height() - foot).max(120.0);
        // The buttons take the height that is left, between a comfortable tap and a large one.
        let big = ((room - gap * n as f32) / n as f32 - 62.0).clamp(48.0, 104.0);
        let width = ui.available_width().min(640.0);
        ScrollArea::vertical()
            .id_salt("night_seats")
            .max_height(room)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(width);
                for i in 0..n {
                    self.night_seat(ui, i, big);
                }
            });
        // A failed save matters more than the last change.
        let line = if self.message().starts_with("Not saved") {
            RichText::new(self.message()).color(WARN)
        } else {
            let last = self.night.game.undo.last().map(|s| s.what.clone());
            RichText::new(last.unwrap_or_else(|| "Every change is saved on this device.".into())).weak()
        };
        ui.add_sized(
            [width, 22.0],
            egui::Label::new(line).truncate(),
        );
        let next = self.night.game.next_player();
        let winner = self.night.game.last_standing();
        ui.horizontal(|ui| {
            let (side, tall) = ((width * 0.21).clamp(52.0, 76.0), 52.0);
            let main = width - 2.0 * side - 12.0;
            let text = match winner {
                Some(w) if self.night.game.people[w].me => "You won: save".to_string(),
                Some(w) => format!("{} won: save", self.night.game.name(w)),
                None if self.night.game.people[next].me => "Next: you".to_string(),
                None => format!("Next: {}", self.night.game.name(next)),
            };
            let b = egui::Button::new(RichText::new(text).size(18.0).strong().color(Color32::WHITE))
                .fill(ui.visuals().selection.bg_fill)
                .truncate()
                .min_size(vec2(main, tall));
            if ui.add_sized([main, tall], b).clicked() {
                if winner.is_some() {
                    self.open_finish();
                } else {
                    self.night.game.next_turn();
                    self.night.last_tap = None;
                    self.save_night();
                }
            }
            if ui.add_sized([side, tall], egui::Button::new("Note")).clicked() {
                self.night.sheet = Some(Sheet::Note {
                    from: self.night.game.board.active,
                    text: String::new(),
                    decided: false,
                });
            }
            if ui.add_sized([side, tall], egui::Button::new("End")).clicked() {
                self.open_finish();
            }
        });
    }

    fn open_finish(&mut self) {
        let g = &self.night.game;
        self.night.sheet = Some(Sheet::Finish(Finish {
            winner: g.last_standing(),
            turns: g.board.turn,
            how: g.guess_how().to_string(),
            mana: String::new(),
            card: String::new(),
            sure: false,
        }));
    }

    /// One player's panel: name, what they have taken, and the life buttons.
    fn night_seat(&mut self, ui: &mut Ui, i: usize, big: f32) {
        let g = &self.night.game;
        let p = &g.people[i];
        let s = &g.board.seats[i];
        let active = g.board.active == i;
        let out = s.out.is_some();
        // What they have taken so far, else their commander.
        let mut taken = Vec::new();
        let mut danger = false;
        for (from, by) in s.commander.iter().enumerate() {
            for (k, d) in by.iter().enumerate().filter(|(_, d)| **d > 0) {
                danger |= *d + 6 >= gn::COMMANDER_DAMAGE;
                let who = g.people[from].commanders.get(k).map_or(g.name(from), |c| short(c));
                taken.push(format!("{} {}", who, d));
            }
        }
        if s.poison > 0 {
            danger |= s.poison + 3 >= gn::POISON;
            taken.push(format!("poison {}", s.poison));
        }
        let (detail, color) = if let Some(o) = &s.out {
            (format!("out on turn {}", o.turn), WARN)
        } else if !taken.is_empty() {
            (taken.join(", "), if danger { WARN } else { super::theme::TEXT })
        } else {
            (shorts(&p.commanders), super::theme::MUTED)
        };
        let life = s.life;
        let name = RichText::new(g.name(i)).size(18.0).strong();
        let name = if active { name.color(GOLD) } else { name };
        let mut by = 0;
        let mut open = false;
        egui::Frame::new()
            .fill(if out { super::theme::GROUND } else { super::theme::PANEL })
            .stroke(Stroke::new(
                // One width for all, so the panels don't shift when the turn passes.
                2.0,
                if active { GOLD } else { super::theme::LINE },
            ))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(8, 5))
            .show(ui, |ui| {
                let w = ui.available_width();
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                ui.allocate_ui_with_layout(
                    vec2(w, 36.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        open |= ui.add_sized([84.0, 36.0], egui::Button::new("Damage")).clicked();
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(name));
                            ui.add(egui::Label::new(RichText::new(detail).color(color)).truncate());
                        });
                    },
                );
                ui.horizontal(|ui| {
                    let mid = (w * 0.25).clamp(56.0, 84.0);
                    ui.spacing_mut().button_padding.x = 2.0;
                    let b = ((w - mid - 4.0 * 6.0) / 4.0).floor();
                    let key = |ui: &mut Ui, text: &str, n: i32| {
                        let t = RichText::new(text).size(22.0);
                        if ui.add_sized([b, big], egui::Button::new(t)).clicked() { n } else { 0 }
                    };
                    by += key(ui, "-5", -5);
                    by += key(ui, "-1", -1);
                    let t = RichText::new(life.to_string()).size(36.0).strong();
                    let t = if out {
                        t.color(super::theme::MUTED)
                    } else if life <= 10 {
                        t.color(WARN)
                    } else {
                        t.color(Color32::WHITE)
                    };
                    ui.add_sized([mid, big], egui::Label::new(t).selectable(false));
                    by += key(ui, "+1", 1);
                    by += key(ui, "+5", 5);
                });
            });
        if by != 0 {
            let join = self.night.join();
            self.night.game.life(i, by, join);
            self.save_night();
        }
        if open {
            self.night.sheet = Some(Sheet::Player { seat: i, commander: None });
        }
    }

    // ------------------------------------------------------------------ sheets

    /// The open sheet, near the top so the phone's keyboard doesn't cover it.
    fn night_sheet(&mut self, ctx: &egui::Context) {
        let Some(mut sheet) = self.night.sheet.take() else { return };
        let screen = ctx.content_rect();
        let w = (screen.width() - 40.0).min(460.0);
        let id = egui::Id::unique("night_sheet");
        let area = egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, 50.0));
        let r = egui::Modal::new(id)
            .area(area)
            .backdrop_color(Color32::from_black_alpha(160))
            .frame(egui::Frame::popup(&ctx.global_style()).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.set_width(w);
                ScrollArea::vertical()
                    // As tall as its content up to the screen: an area starts out small.
                    .max_height(screen.height() - 110.0)
                    .min_scrolled_height(screen.height() - 110.0)
                    .show(ui, |ui| match &mut sheet {
                        Sheet::Player { seat, commander } => self.player_sheet(ui, *seat, commander),
                        Sheet::Note { from, text, decided } => self.note_sheet(ui, from, text, decided),
                        Sheet::Finish(f) => self.finish_sheet(ui, f),
                    })
                    .inner
            });
        // Not `should_close`: only a tap beside the sheet or its own buttons close it.
        if !r.inner && !r.backdrop_response.clicked() {
            self.night.sheet = Some(sheet);
        }
    }

    /// The row every sheet ends or starts with; true when it should close.
    fn sheet_title(ui: &mut Ui, title: &str) -> bool {
        let mut close = false;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 36.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                close = ui.button("Close").clicked();
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(title).size(18.0).strong()).truncate());
                });
            },
        );
        close
    }

    fn player_sheet(&mut self, ui: &mut Ui, i: usize, commander: &mut Option<String>) -> bool {
        let title = format!("{}: {} life", self.night.game.name(i), self.night.game.board.seats[i].life);
        let mut close = Self::sheet_title(ui, &title);
        let whose = if self.night.game.people[i].me { "your" } else { "their" };
        ui.label(RichText::new(format!("Commander damage (it comes off {} life too)", whose)).weak());
        let mut hit = None;
        let row = |ui: &mut Ui, label: &str, add: &mut dyn FnMut(&mut Ui)| {
            if ui.available_width() < TIGHT {
                ui.label(label);
                ui.horizontal(|ui| add(ui));
                return;
            }
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), 40.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    // The label gives way to the buttons, which line up on the right.
                    let w = (ui.available_width() - 190.0).max(60.0);
                    ui.allocate_ui_with_layout(
                        vec2(w, 40.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(w);
                            ui.add(egui::Label::new(label).truncate());
                        },
                    );
                    add(ui);
                },
            );
        };
        let g = &self.night.game;
        for from in (0..g.people.len()).filter(|&f| f != i) {
            let cmds = &g.people[from].commanders;
            for k in 0..cmds.len().clamp(1, 2) {
                let label = match cmds.get(k) {
                    Some(c) if g.people[from].me => format!("Your {}", short(c)),
                    Some(c) => format!("{} ({})", short(c), g.name(from)),
                    None => format!("{} commander", g.whose(from)),
                };
                let n = g.board.seats[i].commander[from][k];
                row(ui, &label, &mut |ui| {
                    let by = stepper(ui, n, gn::COMMANDER_DAMAGE - 6, true);
                    if by != 0 {
                        hit = Some((from, k, by));
                    }
                });
            }
        }
        let mut poison = 0;
        let n = g.board.seats[i].poison;
        row(ui, "Poison counters", &mut |ui| poison = stepper(ui, n, gn::POISON - 3, false));
        if let Some((from, k, by)) = hit {
            let join = self.night.join();
            self.night.game.commander_damage(i, from, k, by, join);
            self.save_night();
        }
        if poison != 0 {
            let join = self.night.join();
            self.night.game.poison(i, poison, join);
            self.save_night();
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let out = self.night.game.board.seats[i].out.is_some();
            if ui.button(if out { "Back in the game" } else { "Out of the game" }).clicked() {
                self.night.game.set_out(i, !out);
                self.save_night();
                close = true;
            }
            if commander.is_none() && ui.button("Change commander").clicked() {
                *commander = Some(String::new());
            }
        });
        if self.night.game.people[i].me {
            ui.label("Your list:");
            if self.night_list_box(ui, &self.night.game.deck_name.clone()) {
                let deck = self.night_deck();
                let g = &mut self.night.game;
                g.people[i].commanders = deck.commanders().into_iter().cloned().collect();
                g.deck_name = deck.name.clone();
                g.deck = if deck.commander.is_some() { deck.to_text() } else { String::new() };
                // The forecast was for the other list: make one for this.
                g.predicted = None;
                self.night.forecast_for = 0;
                self.night.forecast_rx = None;
                self.save_night();
            }
        }
        if let Some(text) = commander {
            if let Some(name) = card_search(ui, &self.db, text, "Commander's name", true) {
                self.night.game.people[i].commanders = vec![name];
                // Another deck than the forecast played against.
                self.night.game.predicted = None;
                self.save_night();
                *commander = None;
            }
        }
        close
    }

    fn note_sheet(&mut self, ui: &mut Ui, from: &mut usize, text: &mut String, decided: &mut bool) -> bool {
        let mut close = Self::sheet_title(ui, "Note");
        let n = self.night.game.people.len();
        ui.label("Who?");
        ui.horizontal_wrapped(|ui| {
            for i in 0..n {
                if choice(ui, *from == i, self.night.game.name(i)) {
                    *from = i;
                }
            }
        });
        ui.add_space(4.0);
        ui.label("Attacked:");
        let mut target = None;
        ui.horizontal_wrapped(|ui| {
            for i in (0..n).filter(|i| i != from) {
                if ui.button(self.night.game.name(i)).clicked() {
                    target = Some(i);
                }
            }
        });
        if let Some(to) = target {
            self.night.game.attacked(*from, to);
            self.save_night();
            close = true;
        }
        ui.add_space(4.0);
        ui.label("Or played a card:");
        ui.checkbox(decided, "It decided the game");
        if let Some(card) = card_search(ui, &self.db, text, "Card name, or any note", false) {
            self.night.game.played(*from, &card, *decided);
            self.save_night();
            close = true;
        }
        let can = !text.trim().is_empty();
        if ui.add_enabled(can, egui::Button::new("Save the text as a note")).clicked() {
            self.night.game.note(text);
            self.save_night();
            close = true;
        }
        let notes = &self.night.game.board.notes;
        if !notes.is_empty() {
            ui.separator();
            for line in notes.iter().rev().take(8) {
                ui.label(RichText::new(line).small());
            }
        }
        close
    }

    fn finish_sheet(&mut self, ui: &mut Ui, f: &mut Finish) -> bool {
        let mut close = Self::sheet_title(ui, "Who won?");
        ui.horizontal_wrapped(|ui| {
            for i in 0..self.night.game.people.len() {
                if choice(ui, f.winner == Some(i), self.night.game.name(i)) {
                    f.winner = Some(i);
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("On turn");
            if step_button(ui, "-").clicked() {
                f.turns = f.turns.saturating_sub(1).max(1);
            }
            ui.label(RichText::new(f.turns.to_string()).size(18.0).strong());
            if step_button(ui, "+").clicked() {
                f.turns = (f.turns + 1).min(99);
            }
        });
        ui.label(RichText::new("The rest is optional.").weak());
        ui.label("How?");
        ui.horizontal_wrapped(|ui| {
            for h in gn::HOWS {
                if choice(ui, f.how == h, h) {
                    f.how = if f.how == h { String::new() } else { h.to_string() };
                }
            }
        });
        ui.label("Your mana:");
        ui.horizontal_wrapped(|ui| {
            for m in ["flooded", "fine", "short"] {
                if choice(ui, f.mana == m, m) {
                    f.mana = if f.mana == m { String::new() } else { m.to_string() };
                }
            }
        });
        if let Some(w) = f.winner {
            ui.label(format!("{} card that decided it:", self.night.game.whose(w)));
            if let Some(card) = card_search(ui, &self.db, &mut f.card, "Card name", false) {
                self.night.game.played(w, &card, true);
                self.save_night();
                f.card.clear();
            }
            if let Some(n) = self.night.game.board.notes.iter().rev().find(|n| n.contains("(decided")) {
                ui.label(RichText::new(n).small().color(GOOD));
            }
        }
        ui.add_space(6.0);
        let b = egui::Button::new(RichText::new("Save the game").size(18.0).strong())
            .fill(ui.visuals().selection.bg_fill);
        let size = vec2(ui.available_width(), 50.0);
        if ui.add_enabled_ui(f.winner.is_some(), |ui| ui.add_sized(size, b)).inner.clicked() {
            let r = self.night.game.record(f.winner.unwrap_or(0), &f.how, f.turns, &f.mana);
            match self.night.game.finish(&self.data_dir, r) {
                Ok(()) => {
                    self.night_logged();
                    self.night.order =
                        self.night.game.people.iter().map(|p| p.name.clone()).collect();
                    self.status = "Game saved to your real-games log.".into();
                }
                Err(e) => self.status = format!("Not saved: {}", e),
            }
            close = true;
        }
        if f.sure {
            // "Keep" is where the first button was, so a double tap changes nothing.
            let keep = egui::Button::new("Keep the game").min_size(vec2(ui.available_width(), 0.0));
            if ui.add(keep).clicked() {
                f.sure = false;
            }
            ui.horizontal(|ui| {
                if ui.button(RichText::new("Throw it away").color(WARN)).clicked() {
                    self.night.game.throw_away();
                    self.save_night();
                    self.status = "Game thrown away. Nothing was logged.".into();
                    close = true;
                }
            });
        } else {
            ui.horizontal(|ui| {
                let text = RichText::new("Nobody won: throw it away").color(super::theme::MUTED);
                f.sure = ui.button(text).clicked();
            });
        }
        close
    }

    /// The log changed: what else is read from it.
    fn night_logged(&mut self) {
        self.home.forget_log();
        self.table.load_seen(&self.data_dir);
        self.table_ui.verdict = None;
    }

    // ------------------------------------------------------------------ after the game

    fn night_saved(&mut self, ui: &mut Ui) {
        let Some(r) = self.night.game.saved.clone() else { return };
        super::kit::panel(ui, if r.won { "You won" } else { "Game saved" }, |ui| {
            let who = if r.won { "You" } else { r.winner.as_str() };
            let how = if r.how.is_empty() { String::new() } else { format!(" ({})", r.how) };
            ui.label(format!("{} won on turn {}{}.", who, r.turns, how));
            let log = GameLog { games: vec![r.clone()] };
            let against: Vec<&str> = log.games[0].opponents.iter().map(|o| o.player.as_str()).collect();
            ui.label(format!("Against {}, on {}.", against.join(", "), r.date));
            if let Some(p) = r.predicted {
                ui.label(format!("The simulator gave you {:.0}% before the game.", p * 100.0));
            }
            text_row(ui, |ui| {
                ui.label(RichText::new("It is in your real-games log.").color(GOOD));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Copy the game log").clicked() {
                    self.copy_game_log(ui.ctx());
                }
                if ui.button("Correct the result").clicked() {
                    match self.night.game.reopen(&self.data_dir) {
                        Ok(()) => {
                            self.night_logged();
                            self.open_finish();
                            // As it was saved, so only the mistake needs a tap.
                            let people = &self.night.game.people;
                            let winner = people.iter().position(|p| if p.me { r.won } else { p.name == r.winner });
                            if let Some(Sheet::Finish(f)) = &mut self.night.sheet {
                                f.winner = winner;
                                f.turns = r.turns;
                                f.how = r.how.clone();
                                f.mana = r.mana.clone();
                            }
                        }
                        Err(e) => self.status = format!("Not saved: {}", e),
                    }
                }
            });
        });
        ui.add_space(10.0);
    }
}
