//! Home: the deck, the next session, the real record and what needs doing, on one screen,
//! with buttons to where each thing is done.

use super::icons::{self, Icon};
use super::theme::{self, CYAN, Cel, GOLD, GOOD, INK, MUTED, PANEL, TEXT, Tone, WARN};
use super::{Action, GuiApp, Tab, kit};
use crate::analysis;
use eframe::egui::{self, Align, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, Vec2, pos2, vec2};

/// The game log, re-read every couple of seconds (not every frame).
#[derive(Default)]
pub struct HomeState {
    log: Option<(web_time::Instant, crate::games::GameLog)>,
    /// The simulator's forecast for the current deck against the next table: the deck
    /// revision it was made for, and (win rate, rounds) once the background run is back.
    forecast: Option<(u64, Option<(f32, f32)>)>,
    forecast_rx: Option<std::sync::mpsc::Receiver<(u64, Option<(f32, f32)>)>>,
}

impl HomeState {
    /// The game log changed: read it again now.
    pub(super) fn forget_log(&mut self) {
        self.log = None;
    }
}

impl GuiApp {
    pub(super) fn game_log(&mut self) -> crate::games::GameLog {
        let fresh = self
            .home
            .log
            .as_ref()
            .is_some_and(|(t, _)| t.elapsed().as_secs_f32() < 2.0);
        if !fresh {
            self.home.log = Some((
                web_time::Instant::now(),
                crate::games::GameLog::load(&self.data_dir),
            ));
        }
        self.home
            .log
            .as_ref()
            .map(|l| l.1.clone())
            .unwrap_or_default()
    }

    /// Starts (once per deck change) and collects the win-rate forecast.
    fn forecast(&mut self, ctx: &egui::Context) -> Option<Option<(f32, f32)>> {
        if let Some(rx) = &self.home.forecast_rx {
            match rx.try_recv() {
                Ok(r) => {
                    self.home.forecast = Some(r);
                    self.home.forecast_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.home.forecast_rx = None,
                Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(400)),
            }
        }
        let stale = self
            .home
            .forecast
            .as_ref()
            .is_none_or(|(rev, _)| *rev != self.rev);
        if stale && self.home.forecast_rx.is_none() && self.deck.commander.is_some() {
            let (deck, db, rules, table, rev) = (
                self.deck.clone(),
                self.db.clone(),
                self.rules.clone(),
                self.table.clone(),
                self.rev,
            );
            let (tx, rx) = std::sync::mpsc::channel();
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            let on_workers = crate::webjobs::forecast(&deck, &[], &self.coll, &rules, 600, rev, tx.clone());
            #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
            let on_workers = false;
            if !on_workers {
                crate::par::spawn(move || {
                    let g = crate::table::gauntlet(&table, &db);
                    let _ = tx.send((rev, crate::games::predict(&deck, &g, &db, &rules, 600)));
                });
            }
            self.home.forecast_rx = Some(rx);
        }
        self.home
            .forecast
            .as_ref()
            .filter(|(rev, _)| *rev == self.rev)
            .map(|(_, f)| *f)
    }

    pub(super) fn home_tab(&mut self, ui: &mut Ui, _acts: &mut Vec<Action>) {
        let log = self.game_log();
        let forecast = self.forecast(ui.ctx());
        let lands = crate::mana::land_equivalents(&self.deck, &self.db);
        let cap = analysis::land_cap(&self.rules);
        let total = self.deck.total_count(&self.rules);
        let size = self.rules.deck_size;
        let filler: Vec<String> = analysis::resolved(&self.deck, &self.db)
            .iter()
            .filter(|(c, _)| crate::cohesion::is_filler(c))
            .map(|(c, _)| c.name.clone())
            .collect();
        let cast = crate::mana::castability(&self.deck, &self.db);
        let at_table = self.table.next_count(&self.db);
        // What needs doing, most pressing first: (text, where it's done).
        let mut todo: Vec<(String, Tab)> = Vec::new();
        if self.deck.commander.is_none() {
            todo.push(("Pick a commander to start a deck.".into(), Tab::Commanders));
        } else {
            if total != size {
                todo.push((
                    format!("The deck has {} of {} cards.", total, size),
                    Tab::Build,
                ));
            }
            // The builder's limit is a rule of thumb, not a league rule: only a mana base
            // outside the usual range is worth a to-do.
            let (lo, hi) = analysis::land_range(&self.rules);
            if lands > hi || lands < lo {
                todo.push((
                    format!(
                        "{} land-equivalents: outside the usual {}-{} (auto-build uses {}).",
                        lands, lo, hi, cap
                    ),
                    Tab::Stats,
                ));
            }
            if !filler.is_empty()
                && analysis::deck_plan(&self.deck, &self.db, &self.rules)
                    .archetype
                    .label()
                    .to_lowercase()
                    .contains("control")
            {
                todo.push((
                    format!(
                        "{} {} no lock, answer, card draw, ramp or threat role (filler), worth a look: {}.",
                        filler.len(),
                        if filler.len() == 1 { "card has" } else { "cards have" },
                        filler.join(", ")
                    ),
                    Tab::Stats,
                ));
            }
            if cast.mean < 0.65 {
                todo.push((
                    format!(
                        "Spells are castable on curve only {:.0}% of the time: re-pick the basics.",
                        cast.mean * 100.0
                    ),
                    Tab::Stats,
                ));
            }
        }
        if self.coll.total() == 0 {
            todo.push((
                "Your pool is empty: import it from Mana Mixer.".into(),
                Tab::Collection,
            ));
        }
        if at_table == 0 {
            todo.push((
                "Add the people at your next table, so tests play against their decks.".into(),
                Tab::Season,
            ));
        }
        let screen = ui.ctx().content_rect();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            // Never wider than the window: the panels size themselves from the width left,
            // and a scroll area grows to fit last frame's content.
            let room = (screen.width() - 24.0).max(200.0);
            let width = room.min(1560.0);
            ui.set_max_width(width);
            ui.add_space(4.0);
            // (win rate, rounds) or why there is none.
            let (value, about) = match forecast {
                Some(Some((win, rounds))) => (
                    format!("{:.0}%", win * 100.0),
                    format!(
                        "Simulator forecast: 600 games against the decks ticked at your next table, with their trade picks in. \
                         An even game is 25%. Games last about {:.0} rounds. Log real games to check it.",
                        rounds
                    ),
                ),
                Some(None) => ("-".to_string(), "No forecast: tick the people at your next table first.".to_string()),
                None => ("...".to_string(), "Forecasting against your next table.".to_string()),
            };
            let facts = Facts { total, size, lands, cap, castable: cast.mean, filler: filler.len(), win: value, win_about: about };
            if GuiApp::narrow(ui) {
                self.home_hero(ui, &facts);
                ui.add_space(GAP);
                self.home_todo(ui, &todo);
                ui.add_space(GAP);
                self.home_modes(ui);
                ui.add_space(GAP);
                self.home_session(ui);
                ui.add_space(GAP);
                self.home_record(ui, &log, at_table);
                ui.add_space(GAP);
                return;
            }
            let side = 360.0f32.min(width * 0.36);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                ui.allocate_ui(vec2(width - side - GAP, 0.0), |ui| {
                    ui.vertical(|ui| {
                        ui.set_width(width - side - GAP);
                        self.home_hero(ui, &facts);
                        ui.add_space(GAP);
                        self.home_modes(ui);
                    });
                });
                ui.vertical(|ui| {
                    ui.set_width(side);
                    self.home_session(ui);
                    ui.add_space(GAP);
                    self.home_todo(ui, &todo);
                    ui.add_space(GAP);
                    self.home_record(ui, &log, at_table);
                });
            });
            ui.add_space(GAP);
        });
    }

    /// The deck you play, over its commander's art, with the way into a game.
    fn home_hero(&mut self, ui: &mut Ui, f: &Facts) {
        let narrow = GuiApp::narrow(ui);
        let width = ui.available_width();
        let commander = self.deck.commander.clone().and_then(|c| self.db.get(&c).cloned());
        let pad = if narrow { 14.0 } else { 22.0 };
        // The panel is as tall as its words and buttons need, measured as they were last drawn:
        // how many rows they take depends on the width, the deck and whether a game is running.
        let id = ui.id().with(("hero_words", commander.is_some()));
        let words = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(260.0) + pad;
        let above = if commander.is_none() { pad } else { 62.0 };
        let mut height = words + above;
        if !narrow {
            // A tall window gives its room to the art.
            height = height.max((ui.ctx().content_rect().height() - 330.0).clamp(372.0, 640.0));
        }
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        theme::cel_panel(ui.painter(), rect, Cel::new(PANEL).edge(INK).radius(10.0).lift(5.0));
        let art = rect.shrink(2.0);
        let picture = commander.as_ref().and_then(|c| self.full_texture(c));
        // (Without a deck a phone's panel is all words.)
        if commander.is_some() || !narrow {
            hero_art(ui.painter(), art, commander.as_ref(), picture.as_ref(), narrow);
        }
        // The words stand on the panel's foot, so the space above is the art's.
        let mut foot = rect.shrink(pad);
        if commander.is_some() {
            foot.min.y = (rect.bottom() - words).max(foot.min.y);
        }
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(foot).layout(Layout::top_down(Align::Min)));
        self.home_hero_words(&mut child, f, commander);
        let used = child.min_rect().height().ceil();
        if used + pad != words {
            ui.data_mut(|d| d.insert_temp(id, used));
            ui.ctx().request_discard("the deck panel's height");
        }
    }

    /// The words and buttons of `home_hero`.
    fn home_hero_words(&mut self, ui: &mut Ui, f: &Facts, commander: Option<crate::card::Card>) {
        let narrow = GuiApp::narrow(ui);
        let Some(card) = commander else {
            ui.label(RichText::new("Build your first deck").font(theme::display(34.0)).color(TEXT));
            ui.add_space(4.0);
            // First-run guidance: the four steps, in the order they're done.
            for step in [
                "1. Check that Pool lists the cards you own (import your Mana Mixer list there).",
                "2. Pick a commander: Deck > Commanders ranks the ones you own.",
                "3. Auto-build, then playtest it: Lab > Playtest & optimise suggests swaps.",
                "4. Save it, and copy it for Mana Mixer with Export in the deck menu at the top.",
            ] {
                ui.label(RichText::new(step).color(TEXT));
            }
            ui.add_space(10.0);
            if theme::cel_button(ui, "Choose a commander", Tone::Primary).clicked() {
                self.tab = Tab::Commanders;
            }
            return;
        };
        let plan = analysis::deck_plan(&self.deck, &self.db, &self.rules);
        let (name, title) = match card.name.split_once(", ") {
            Some((n, t)) => (n.to_string(), Some(t.to_string())),
            None => (card.name.clone(), None),
        };
        if let Some(id) = self.deck.identity(&self.db) {
            super::identity_dots(ui, id, 18.0);
        }
        // As large as fits on one line.
        let mut size = if narrow { 46.0 } else { 68.0 };
        while size > 24.0
            && ui.painter().layout_no_wrap(name.to_uppercase(), theme::display(size), TEXT).size().x > ui.available_width()
        {
            size -= 4.0;
        }
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(theme::title(name.to_uppercase(), size));
        if let Some(t) = title {
            ui.label(theme::title(t, if narrow { 20.0 } else { 24.0 }).color(GOLD));
        }
        let jobs = if f.filler == 0 { "every spell has a job".to_string() } else { format!("{} filler", f.filler) };
        ui.label(RichText::new(format!("{} · {}", plan.archetype.label(), jobs)).size(15.0).color(TEXT));
        ui.add_space(if narrow { 8.0 } else { 14.0 });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            // Four in a row, else two and two.
            let four = ui.available_width() >= 4.0 * 64.0 + 3.0 * 8.0;
            let w = kit::tile_width(ui, if four { 4 } else { 2 }, 64.0).min(128.0);
            let ok = |good: bool| if good { GOOD } else { WARN };
            kit::stat(ui, &f.win, if narrow { "to win" } else { "forecast to win" }, CYAN, w).on_hover_text(&f.win_about);
            kit::stat(ui, &format!("{}/{}", f.total, f.size), "cards", ok(f.total == f.size), w);
            kit::stat(ui, &format!("{}", f.lands), "lands", ok(f.lands <= f.cap), w)
                .on_hover_text(format!("Land-equivalents. Auto-build uses {}.", f.cap));
            kit::stat(ui, &format!("{:.0}%", f.castable * 100.0), if narrow { "on curve" } else { "castable on curve" }, ok(f.castable >= 0.65), w)
                .on_hover_text("How often a spell can be cast on the turn its cost allows, with this deck's lands");
        });
        ui.add_space(if narrow { 10.0 } else { 14.0 });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(10.0, 8.0);
            let label = match (self.play.in_game(), narrow) {
                (true, true) => "Back to game",
                (true, false) => "Back to the game",
                _ => "Play",
            };
            if play_button(ui, label, narrow).clicked() {
                self.tab = Tab::Play;
            }
            if theme::cel_button(ui, "Edit deck", Tone::Quiet).clicked() {
                self.tab = Tab::Build;
            }
            if theme::cel_button(ui, "Optimise", Tone::Quiet)
                .on_hover_text("Search for a stronger version by playtests")
                .clicked()
            {
                self.tab = Tab::Lab;
                self.lab_view = super::lab_extra::LabView::Optimise;
            }
        });
    }

    /// Where else to go, as tiles.
    fn home_modes(&mut self, ui: &mut Ui) {
        let going = self.night.game.playing();
        let modes = [
            (Icon::Trophy, "Game night", if going { "Your game is still open" } else { "Track a real game at the table" }, Tab::Night),
            (Icon::Trade, "Picks & trades", "What to get this round, and for what", Tab::Picks),
            (Icon::Hand, "Opening hands", "Practise keeping and redrawing", Tab::Hands),
            (Icon::Chart, "Stats & mana", "Curve, colours and weak spots", Tab::Stats),
            (Icon::Cards, "Draft helper", "What to take from the pack", Tab::Draft),
            (Icon::Shield, "Commanders", "Rank the ones you own", Tab::Commanders),
        ];
        let narrow = GuiApp::narrow(ui);
        let w = kit::tile_width(ui, 3, if narrow { 250.0 } else { 220.0 });
        ui.horizontal_wrapped(|ui| {
            for (ic, name, about, tab) in modes {
                if kit::mode_tile(ui, ic, name, about, w).clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    fn home_todo(&mut self, ui: &mut Ui, todo: &[(String, Tab)]) {
        kit::panel(ui, "To do", |ui| {
            if todo.is_empty() {
                ui.label(RichText::new("Nothing needs fixing.").color(GOOD));
            }
            for (text, tab) in todo {
                super::text_row(ui, |ui| {
                    ui.label(RichText::new("•").color(WARN));
                    if ui.link(RichText::new(text.as_str()).color(TEXT)).clicked() {
                        self.tab = *tab;
                    }
                });
            }
        });
    }

    fn home_session(&mut self, ui: &mut Ui) {
        let s = crate::league::session(self.rules.session).unwrap_or_else(crate::league::upcoming_session);
        kit::panel(ui, "Next session", |ui| {
            let (cards, single) = s.deck_rules();
            let days = crate::league::days_until(s);
            let (when, tone) = match days {
                0 => ("Today".to_string(), WARN),
                1 => ("Tomorrow".to_string(), WARN),
                d if d > 1 => (format!("In {} days", d), if d == 2 { WARN } else { TEXT }),
                d => (format!("{} days ago", -d), WARN),
            };
            ui.label(RichText::new(when).font(theme::display(34.0)).color(tone));
            ui.label(RichText::new(format!("Session {} · {}", s.number, s.date_label())).strong());
            ui.label(format!("{} · {} cards{}", s.label, cards, if single { ", singleton" } else { "" }));
            if days < 0 {
                ui.label(RichText::new("Pick the next session at the top.").color(WARN));
            }
            ui.label(RichText::new("Trades lock before the session: check Mana Mixer for the exact time.").small().color(MUTED));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Schedule & my table").clicked() {
                    self.tab = Tab::Season;
                }
            });
        });
    }

    fn home_record(&mut self, ui: &mut Ui, log: &crate::games::GameLog, at_table: usize) {
        kit::panel(ui, "Real games", |ui| {
            let r = log.record(None);
            if r.played == 0 {
                ui.label("No games logged yet. Logging results shows whether the simulator can be trusted.");
            } else {
                ui.label(RichText::new(format!("{} won, {} lost", r.won, r.played - r.won)).font(theme::display(28.0)).color(TEXT));
                ui.label(format!("{:.0}% of {} games won", r.rate() * 100.0, r.played));
                for line in log.calibration(None) {
                    ui.label(RichText::new(line).small());
                }
            }
            let next = if at_table == 0 {
                "No next table set.".to_string()
            } else {
                format!("Next table: {}", self.table.next_names(&self.db).join(", "))
            };
            ui.label(RichText::new(next).small().color(MUTED));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Log a game").clicked() {
                    self.tab = Tab::Season;
                }
            });
        });
    }
}

const GAP: f32 = 14.0;

/// The numbers on the hero panel.
struct Facts {
    total: u32,
    size: u32,
    lands: u32,
    cap: u32,
    castable: f32,
    filler: usize,
    win: String,
    win_about: String,
}

/// The big way into a game.
fn play_button(ui: &mut Ui, label: &str, narrow: bool) -> egui::Response {
    let font = theme::display(if narrow { 24.0 } else { 30.0 });
    let galley = ui.painter().layout_no_wrap(label.to_uppercase(), font, INK);
    let h = if narrow { 46.0 } else { 56.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + h * 1.5, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hot = resp.hovered() || resp.has_focus();
    let down = resp.is_pointer_button_down_on();
    let p = ui.painter();
    let plate = |o: Vec2, c: Color32, r: Rect| {
        let k = 14.0;
        let pts = vec![r.left_top() + vec2(k, 0.0), r.right_top(), r.right_bottom() - vec2(k, 0.0), r.left_bottom()];
        p.add(egui::Shape::convex_polygon(pts.into_iter().map(|q| q + o).collect(), c, Stroke::NONE));
    };
    let face = r.shrink2(vec2(2.0, 3.0));
    let o = if down { vec2(0.0, 3.0) } else { vec2(0.0, 0.0) };
    plate(vec2(0.0, 5.0), INK, r.shrink2(vec2(0.0, 1.0)));
    plate(o, INK, r.shrink2(vec2(0.0, 1.0)));
    let gold = if hot { Color32::from_rgb(255, 222, 120) } else { GOLD };
    plate(o, gold, face);
    // The lit upper half: one hard edge, as everywhere in the look.
    let top = Rect::from_min_max(face.min + vec2(7.0, 0.0), pos2(face.right() - 1.0, face.center().y - 2.0));
    plate(o, Color32::from_white_alpha(70), top);
    p.galley(face.center() - galley.size() / 2.0 + o, galley, INK);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// The commander's art, bright on the right and cut off by dark slanted bands on the left,
/// where the words go. On a phone the bands come up from the bottom instead.
fn hero_art(p: &egui::Painter, r: Rect, card: Option<&crate::card::Card>, picture: Option<&egui::TextureHandle>, narrow: bool) {
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    let art = if narrow { Rect::from_min_max(r.min, pos2(r.right(), r.top() + r.height() * 0.58)) } else { Rect::from_min_max(pos2(r.left() + r.width() * 0.34, r.top()), r.max) };
    let tone = card.map_or(theme::VIOLET, super::cards::frame_color);
    match picture {
        // Only the picture on the card: below the title, above the type line.
        Some(t) => {
            let full = Rect::from_min_max(pos2(0.08, 0.115), pos2(0.92, 0.545));
            // Fill the space: cut from the taller side, keeping the upper part, where faces are.
            let px = t.size_vec2();
            let (iw, ih) = (full.width() * px.x, full.height() * px.y);
            let (want, have) = (art.width() / art.height(), iw / ih);
            let uv = if want > have {
                let h = full.height() * have / want;
                Rect::from_min_size(pos2(full.left(), full.top() + (full.height() - h) * 0.25), vec2(full.width(), h))
            } else {
                let w = full.width() * want / have;
                Rect::from_min_size(pos2(full.center().x - w / 2.0, full.top()), vec2(w, full.height()))
            };
            p.image(t.id(), art, uv, Color32::WHITE);
        }
        // No picture: rays behind the shield, in the commander's colour.
        None => {
            p.rect_filled(art, 0.0, tone.gamma_multiply(0.45));
            let c = pos2(art.right() - art.width() * 0.33, art.center().y);
            for i in 0..12 {
                let a = |v: f32| {
                    let t = v * std::f32::consts::TAU / 24.0 + 0.1;
                    c + vec2(t.cos(), t.sin()) * r.width()
                };
                p.add(egui::Shape::convex_polygon(vec![c, a(i as f32 * 2.0), a(i as f32 * 2.0 + 1.0)], tone.gamma_multiply(0.35), Stroke::NONE));
            }
            let s = if narrow { 110.0 } else { 190.0 };
            icons::icon(&p, Rect::from_center_size(c, vec2(s, s)), Icon::Shield, GOLD);
        }
    }
    let bands = [(0.0, 255u8), (26.0, 190), (58.0, 110)];
    if narrow {
        let y = r.top() + r.height().min(330.0) * 0.30;
        for (d, a) in bands {
            let c = Color32::from_rgba_unmultiplied(PANEL.r(), PANEL.g(), PANEL.b(), a);
            let y = y + 40.0 - d;
            p.add(egui::Shape::convex_polygon(vec![pos2(r.left(), y + 26.0), pos2(r.right(), y - 8.0), r.right_bottom(), r.left_bottom()], c, Stroke::NONE));
        }
    } else {
        let x = r.left() + r.width() * 0.48;
        for (d, a) in bands {
            let c = Color32::from_rgba_unmultiplied(PANEL.r(), PANEL.g(), PANEL.b(), a);
            p.add(egui::Shape::convex_polygon(vec![r.left_top(), pos2(x + d + 70.0, r.top()), pos2(x + d - 30.0, r.bottom()), r.left_bottom()], c, Stroke::NONE));
        }
    }
}

/// A one-line summary with the full explanation behind a "(?)": shown on hover, and kept
/// open below the line by a click or tap (a phone has no hover).
pub(super) fn help(ui: &mut Ui, short: &str, long: &str) {
    // Keyed by where it is drawn (parent and position) as well as its text, so two identical
    // lines open separately.
    let id = ui.make_persistent_id(("help", short, ui.next_auto_id()));
    let mut open = ui.data(|d| d.get_temp::<bool>(id).unwrap_or(false));
    super::text_row(ui, |ui| {
        ui.label(RichText::new(short).weak());
        let mark = if open { "(hide)" } else { "(?)" };
        let r = ui
            .add(egui::Label::new(RichText::new(mark).color(GOLD)).sense(egui::Sense::click()))
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        // The rows here are a text line high: a bigger tap area around the mark, so it
        // is still easy to hit on a phone (without making the row taller).
        let r = if super::GuiApp::narrow(ui) {
            let tap = r.rect.expand2(egui::vec2(10.0, 12.0));
            r | ui.interact(tap, id.with("tap"), egui::Sense::click())
        } else {
            r
        };
        let r = if open { r } else { r.on_hover_text(long) };
        if r.clicked() {
            open = !open;
            ui.data_mut(|d| d.insert_temp(id, open));
        }
    });
    if open {
        ui.label(RichText::new(long).small());
    }
}
