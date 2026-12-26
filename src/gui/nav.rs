//! The app's shell: where every page is, the bars that lead there, the deck and session
//! menus, and the messages that pop up over a page.
//!
//! A computer gets one bar across the top with a strip of the section's pages under it. A
//! phone gets a slim header, the same strip, and the sections as icons along the bottom,
//! where a thumb reaches them. During a game neither is drawn: the table gets the window
//! and `nav_menu` is the way out.

use super::icons::{Icon, icon, icon_button, icon_button_sized};
use super::theme::{self, CYAN, GOLD, INK, LINE, MUTED, PANEL, PANEL_HI, TEXT, WARN};
use super::{Action, GuiApp, Tab, scroll_row};
use crate::deck::Severity;
use crate::league;
use eframe::egui::{
    self, Align, Align2, Color32, FontId, Layout, Panel, Rect, RichText, Sense, Stroke, Ui, pos2, vec2,
};

pub(super) struct Section {
    pub name: &'static str,
    icon: Icon,
    pub pages: &'static [(Tab, &'static str)],
}

/// Every page, by section. A section opens the page last seen in it.
pub(super) const SECTIONS: [Section; 6] = [
    Section { name: "Home", icon: Icon::Home, pages: &[(Tab::Home, "Home")] },
    Section { name: "Play", icon: Icon::Swords, pages: &[(Tab::Play, "Play a game")] },
    Section {
        name: "Deck",
        icon: Icon::Cards,
        pages: &[
            (Tab::Build, "Builder"),
            (Tab::Stats, "Stats & mana"),
            (Tab::Commanders, "Commanders"),
            (Tab::Archetypes, "Archetypes"),
            (Tab::Packs, "Packs & synergy"),
        ],
    },
    Section {
        name: "Lab",
        icon: Icon::Flask,
        pages: &[(Tab::Lab, "Playtest & optimise"), (Tab::Hands, "Opening hands")],
    },
    Section {
        name: "League",
        icon: Icon::Trophy,
        pages: &[
            (Tab::Night, "Game night"),
            (Tab::Picks, "Picks & trades"),
            (Tab::Draft, "Draft helper"),
            (Tab::Season, "Season & table"),
        ],
    },
    Section { name: "Pool", icon: Icon::Chest, pages: &[(Tab::Collection, "My pool")] },
];

fn section_of(t: Tab) -> usize {
    SECTIONS.iter().position(|s| s.pages.iter().any(|(p, _)| *p == t)).unwrap_or(0)
}

/// How long a message stays, by how much there is to read.
fn toast_secs(text: &str) -> f64 {
    (3.0 + text.chars().count() as f64 / 18.0).min(12.0)
}

const HISTORY: usize = 30;

#[derive(Default)]
pub(super) struct NavState {
    /// The page last open in each section.
    last: [Option<Tab>; SECTIONS.len()],
    /// The page whose tab was last scrolled into view, on a phone.
    strip: Option<Tab>,
    /// The message shown now, and when it appeared.
    toast: (String, f64),
    /// Recent messages, newest first.
    history: Vec<String>,
    /// The time the moving background is drawn at.
    drift_time: f32,
}

impl NavState {
    /// Takes a new message to show, at time `now`. The same words again (a second Save)
    /// come up again, but fill only one line of the history.
    fn take(&mut self, status: &mut String, now: f64) {
        if status.is_empty() {
            return;
        }
        let text = std::mem::take(status);
        if self.history.first() != Some(&text) {
            self.history.insert(0, text.clone());
            self.history.truncate(HISTORY);
        }
        self.toast = (text, now);
    }

    /// The background moves on a computer while the pointer does and for 2 s after; a page
    /// nobody touches costs nothing to draw. On a phone it stands still.
    pub(super) fn drift(&mut self, ctx: &egui::Context, phone: bool) -> f32 {
        let (dt, busy) = ctx.input(|i| (i.stable_dt, i.pointer.time_since_last_movement() < 2.0));
        if busy && !phone {
            self.drift_time += dt.min(0.1) * 0.6;
            ctx.request_repaint_after(std::time::Duration::from_millis(66));
        }
        self.drift_time
    }
}

impl GuiApp {
    /// The page to itself: a card table or a game being tracked, with no bars around it.
    pub(super) fn full_screen(&self) -> bool {
        self.tab == Tab::Play && self.play.in_game()
    }

    pub(super) fn open_section(&mut self, i: usize) {
        self.tab = self.nav.last[i].unwrap_or(SECTIONS[i].pages[0].0);
    }

    /// The bars around the page. Call before the page is laid out.
    pub(super) fn shell(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        self.nav.last[section_of(self.tab)] = Some(self.tab);
        let narrow = Self::narrow(ui);
        if self.full_screen() {
            // The table draws its own, with `nav_menu` in it.
            if !self.play.shows_table() {
                Panel::top("top").frame(bar_frame(4)).show(ui, |ui| self.nav_menu(ui));
            }
            return;
        }
        if narrow && self.tab == Tab::Night && self.night.game.playing() {
            Panel::top("top").frame(bar_frame(4)).show(ui, |ui| {
                // Wrapped: with large text the row is wider than the screen.
                ui.horizontal_wrapped(|ui| {
                    self.nav_menu(ui);
                    self.night_bar(ui);
                });
            });
            return;
        }
        if narrow {
            Panel::top("top").frame(bar_frame(6)).show(ui, |ui| self.phone_header(ui, acts));
            Panel::bottom("sections").frame(bar_frame(0)).show(ui, |ui| self.phone_sections(ui));
        } else {
            Panel::top("top").frame(bar_frame(8)).show(ui, |ui| self.wide_bar(ui, acts));
        }
        if SECTIONS[section_of(self.tab)].pages.len() > 1 {
            let frame = egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::symmetric(12, 0));
            Panel::top("pages").frame(frame).show_separator_line(false).show(ui, |ui| self.page_strip(ui));
        }
    }

    /// Every page and Settings behind one button, for a screen without the bars.
    pub(super) fn nav_menu(&mut self, ui: &mut Ui) {
        ui.menu_button("Menu", |ui| {
            for (i, s) in SECTIONS.iter().enumerate() {
                if s.pages.len() == 1 {
                    if ui.button(s.name).clicked() {
                        self.open_section(i);
                        ui.close();
                    }
                    continue;
                }
                ui.menu_button(s.name, |ui| {
                    for (t, label) in s.pages {
                        if ui.selectable_label(self.tab == *t, *label).clicked() {
                            self.tab = *t;
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            if ui.button("Settings").clicked() {
                self.settings_ui.open = true;
                ui.close();
            }
        });
    }

    fn wide_bar(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        let current = section_of(self.tab);
        // A small window, or large text, gives up the name first, then the icons and the
        // shortcuts the deck menu has too, so no section is ever pushed under the menus.
        let width = ui.available_width();
        let (roomy, icons, tight) = (width > 1180.0, width > 1110.0, width < 940.0);
        ui.horizontal(|ui| {
            ui.set_height(44.0);
            ui.spacing_mut().item_spacing.x = 2.0;
            logo(ui, 38.0);
            if roomy {
                ui.add_space(8.0);
                ui.label(RichText::new("COMMANDER LEAGUE").font(theme::display(22.0)).color(TEXT))
                    .on_hover_text(concat!("Commander League Deck Optimizer ", env!("CARGO_PKG_VERSION")));
            }
            ui.add_space(if tight { 4.0 } else { 14.0 });
            for (i, s) in SECTIONS.iter().enumerate() {
                if section_tab(ui, s, i == current, icons).clicked() {
                    self.open_section(i);
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if icon_button(ui, Icon::Gear, "Settings").clicked() {
                    self.settings_ui.open = true;
                }
                self.sound_button(ui, vec2(36.0, 36.0));
                self.messages_button(ui);
                self.deck_menu(ui, acts, if roomy { 260.0 } else { 150.0 }, !tight);
                self.session_menu(ui, acts, !roomy);
            });
        });
    }

    fn phone_header(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            // (A smaller phone keeps the deck's name instead: the volume is in Settings too.)
            let speaker = ui.available_width() > 365.0;
            if ui.available_width() > 320.0 {
                logo(ui, 32.0);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon_button(ui, Icon::Gear, "Settings").clicked() {
                    self.settings_ui.open = true;
                }
                if speaker {
                    self.sound_button(ui, vec2(36.0, 36.0));
                }
                self.messages_button(ui);
                self.session_menu(ui, acts, true);
                // The deck takes what is left, beside the mark.
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    let room = ui.available_width();
                    self.deck_menu(ui, acts, room, false)
                });
            });
        });
    }

    /// The sections along the bottom of a phone.
    fn phone_sections(&mut self, ui: &mut Ui) {
        let current = section_of(self.tab);
        let n = SECTIONS.len() as f32;
        let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::hover());
        let w = bar.width() / n;
        for (i, s) in SECTIONS.iter().enumerate() {
            let r = Rect::from_min_size(pos2(bar.left() + w * i as f32, bar.top()), vec2(w, bar.height()));
            let resp = ui.interact(r, ui.scope_id().with(("section", i)), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, s.name));
            let sel = i == current;
            let p = ui.painter();
            if sel {
                // A tab lit from above, pointing at the page.
                p.rect_filled(r.shrink2(vec2(3.0, 0.0)), 0.0, PANEL_HI);
                p.rect_filled(Rect::from_min_size(r.min + vec2(3.0, 0.0), vec2(w - 6.0, 3.0)), 0.0, GOLD);
            }
            let c = if sel { GOLD } else { MUTED };
            // Large text leaves no room for words under the icons.
            let words = w >= 46.0;
            let at = r.center() - vec2(0.0, if words { 7.0 } else { 0.0 });
            icon(p, Rect::from_center_size(at, vec2(24.0, 24.0)), s.icon, c);
            if words {
                p.text(
                    pos2(r.center().x, r.bottom() - 6.0),
                    Align2::CENTER_BOTTOM,
                    s.name,
                    theme::label(13.0),
                    if sel { TEXT } else { MUTED },
                );
            }
            if resp.clicked() {
                self.open_section(i);
            }
        }
    }

    /// The current section's pages.
    fn page_strip(&mut self, ui: &mut Ui) {
        let pages = SECTIONS[section_of(self.tab)].pages;
        let tabs = |this: &mut Self, ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, label) in pages {
                let sel = this.tab == *t;
                let r = page_tab(ui, label, sel);
                if sel && this.nav.strip != Some(*t) {
                    // However you got here (a button on Home, too): show which page is open.
                    this.nav.strip = Some(*t);
                    r.scroll_to_me(Some(Align::Center));
                }
                if r.clicked() {
                    this.tab = *t;
                }
            }
        };
        if Self::narrow(ui) {
            scroll_row(ui, "pages", |ui| tabs(self, ui));
        } else {
            ui.horizontal(|ui| tabs(self, ui));
        }
    }

    /// The league session the rules come from.
    fn session_menu(&mut self, ui: &mut Ui, acts: &mut Vec<Action>, short: bool) {
        let label = match league::session(self.rules.session) {
            Some(s) if short => format!("S{}", s.number),
            Some(s) => format!("Session {} · {}", s.number, s.date_label()),
            None if short => "Rules".to_string(),
            None => format!("Custom · {} cards", self.rules.deck_size),
        };
        menu_chip(ui, None, &label, None, 260.0, |ui| {
            ui.label(RichText::new("Build for session").font(theme::display(16.0)).color(GOLD));
            let next = league::upcoming_session().number;
            for s in &league::SESSIONS {
                let (size, single) = s.deck_rules();
                let text = format!(
                    "{}. {}: {} cards{}{}",
                    s.number,
                    s.date_label(),
                    size,
                    if single { ", singleton" } else { "" },
                    if s.number == next { " (next)" } else { "" }
                );
                if ui.selectable_label(self.rules.session == s.number, text).clicked() {
                    acts.push(Action::Session(s.number));
                    ui.close();
                }
            }
        })
        .on_hover_text("The session you are building for: its date and deck rules");
    }

    /// The open deck: its name and count, and what can be done with it, no wider than `max`.
    fn deck_menu(&mut self, ui: &mut Ui, acts: &mut Vec<Action>, max: f32, shortcuts: bool) {
        let total = self.deck.total_count(&self.rules);
        let size = self.rules.deck_size;
        let count = format!("{}/{}", total, size);
        let legal = self
            .memo
            .errors
            .get_or_insert_with(|| {
                self.deck
                    .validate(&self.db, &self.coll, &self.rules)
                    .into_iter()
                    .filter(|p| p.severity == Severity::Error)
                    .map(|p| p.message)
                    .collect()
            })
            .is_empty();
        let mut name = self.deck_name.clone();
        if name.is_empty() {
            name = "Unnamed deck".into();
        }
        let tone = if legal { theme::GOOD } else { WARN };
        // With large text on a phone only the name fits.
        let (mark, end) = if max < 110.0 { (None, None) } else { (Some(Icon::Cards), Some((count.as_str(), tone))) };
        menu_chip(ui, mark, &name, end, max, |ui| {
            ui.set_max_width(260.0);
            ui.label(RichText::new("Deck name").small().color(MUTED));
            ui.add(egui::TextEdit::singleline(&mut self.deck_name).hint_text("Deck name").desired_width(220.0));
            if ui.button("Save").on_hover_text("Save to the decks folder").clicked() {
                acts.push(Action::Save);
                ui.close();
            }
            ui.menu_button("Open", |ui| self.open_deck_menu(ui, acts));
            if ui.button("New deck").clicked() {
                acts.push(Action::NewDeck);
                ui.close();
            }
            if ui.add_enabled(!self.history.is_empty(), egui::Button::new("Undo last change")).clicked() {
                acts.push(Action::Undo);
            }
            ui.menu_button("Export", |ui| self.export_menu(ui, acts));
        })
        .on_hover_text("Name, save, open or export the deck");
        // The two used most are one click away where there is room.
        if shortcuts {
            let can = !self.history.is_empty();
            if ui.add_enabled_ui(can, |ui| icon_button(ui, Icon::Undo, "Undo the last deck change")).inner.clicked() {
                acts.push(Action::Undo);
            }
            if icon_button(ui, Icon::Save, "Save the deck").clicked() {
                acts.push(Action::Save);
            }
        }
    }

    /// The speaker: opens the volume sliders.
    pub(super) fn sound_button(&mut self, ui: &mut Ui, size: egui::Vec2) {
        let ic = if self.settings.sound.muted() { Icon::Muted } else { Icon::Speaker };
        let r = icon_button_sized(ui, ic, "Sound and music volume", size);
        if super::audio::volume_popup(&r, &mut self.settings.sound) {
            self.save_settings();
        }
    }

    /// Recent messages, and what the app has stored.
    fn messages_button(&mut self, ui: &mut Ui) {
        let r = icon_button(ui, Icon::Bell, "Recent messages");
        egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(320.0f32.min(ui.ctx().content_rect().width() - 40.0));
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.label(RichText::new("Messages").font(theme::display(18.0)).color(GOLD));
                egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                    for (i, m) in self.nav.history.iter().enumerate() {
                        ui.label(RichText::new(m).color(if i == 0 { TEXT } else { MUTED }));
                    }
                });
                ui.separator();
                let files = if cfg!(target_arch = "wasm32") {
                    "Your pool, decks and settings are kept in this browser.".to_string()
                } else {
                    format!("Your files are kept in {}", self.data_dir.display())
                };
                ui.label(RichText::new(files).small().color(MUTED));
                if self.settings.real_images {
                    ui.label(RichText::new(self.image_counts()).small().color(MUTED));
                }
                #[cfg(target_arch = "wasm32")]
                ui.label(RichText::new(super::WEB_NOTE).small().color(MUTED));
            });
        });
    }

    fn image_counts(&self) -> String {
        let pending = self.images.pending();
        if pending > 0 {
            format!("Card images: {} saved, {} downloading.", self.images.loaded(), pending)
        } else if self.images.failures() > 0 && self.images.loaded() == 0 {
            "Card images are offline: showing drawn cards.".to_string()
        } else {
            format!("Card images: {} saved.", self.images.loaded())
        }
    }

    /// The latest message, shown already or not.
    pub(super) fn message(&self) -> &str {
        if self.status.is_empty() { &self.nav.toast.0 } else { &self.status }
    }

    /// Shows a new status message at the foot of `page` for a few seconds; a click puts it away.
    pub(super) fn toasts(&mut self, ctx: &egui::Context, page: Rect) {
        let now = ctx.input(|i| i.time);
        self.nav.take(&mut self.status, now);
        let left = toast_secs(&self.nav.toast.0) - (now - self.nav.toast.1);
        if self.nav.toast.0.is_empty() || left <= 0.0 {
            return;
        }
        let screen = ctx.content_rect();
        let r = egui::Area::new(egui::Id::unique("toast"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(page.center_bottom() - vec2(0.0, 12.0))
            .show(ctx, |ui| {
                ui.set_max_width((screen.width() - 24.0).min(620.0));
                ui.multiply_opacity((left as f32 / 0.4).min(1.0));
                egui::Frame::new()
                    .fill(PANEL_HI)
                    .stroke(Stroke::new(2.0, INK))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(14, 10))
                    .show(ui, |ui| ui.label(RichText::new(&self.nav.toast.0).color(TEXT)));
            });
        if ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|p| r.response.rect.contains(p))) {
            self.nav.toast.1 = f64::NEG_INFINITY;
        }
        // Repaint for the fade, but not at full speed while it just stands there.
        let wait = if left > 0.4 { left - 0.4 } else { 0.0 };
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    }
}

fn bar_frame(y: i8) -> egui::Frame {
    egui::Frame::new().fill(theme::GROUND).inner_margin(egui::Margin::symmetric(if y == 0 { 0 } else { 12 }, y))
}

/// The league's own mark: a commander's shield with a star cut in two tones.
pub(super) fn logo(ui: &mut Ui, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    icon(ui.painter(), r, Icon::Shield, GOLD);
}

/// One section in the top bar.
fn section_tab(ui: &mut Ui, s: &Section, sel: bool, icons: bool) -> egui::Response {
    let font = theme::display(18.0);
    let galley = ui.painter().layout_no_wrap(s.name.to_uppercase(), font, Color32::PLACEHOLDER);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + if icons { 46.0 } else { 24.0 }, 44.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, s.name));
    let hot = resp.hovered() || resp.has_focus();
    let p = ui.painter();
    if sel || hot {
        // A slanted plate, the shape the whole app uses for "here".
        let k = 8.0;
        let pts = vec![r.left_top() + vec2(k, 2.0), r.right_top() + vec2(0.0, 2.0), r.right_bottom() - vec2(k, 2.0), r.left_bottom() - vec2(0.0, 2.0)];
        p.add(egui::Shape::convex_polygon(pts, if sel { PANEL_HI } else { PANEL }, Stroke::NONE));
        if sel {
            p.line_segment([r.left_bottom() + vec2(0.0, -1.0), r.right_bottom() + vec2(-k, -1.0)], Stroke::new(3.0, GOLD));
        }
    }
    let c = if sel { GOLD } else if hot { TEXT } else { MUTED };
    if icons {
        icon(p, Rect::from_center_size(r.left_center() + vec2(22.0, 0.0), vec2(20.0, 20.0)), s.icon, c);
    }
    p.galley(pos2(r.right() - galley.size().x - if icons { 10.0 } else { 12.0 }, r.center().y - galley.size().y / 2.0), galley, if sel { TEXT } else { c });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One page in the strip under the sections.
fn page_tab(ui: &mut Ui, label: &str, sel: bool) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(label.to_string(), FontId::proportional(14.0), Color32::PLACEHOLDER);
    let h = ui.spacing().interact_size.y.max(34.0);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + 24.0, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let hot = resp.hovered() || resp.has_focus();
    let p = ui.painter();
    if sel {
        p.rect_filled(Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 3.0), pos2(r.right() - 8.0, r.bottom())), 0.0, GOLD);
    } else if hot {
        p.rect_filled(Rect::from_min_max(pos2(r.left() + 8.0, r.bottom() - 2.0), pos2(r.right() - 8.0, r.bottom())), 0.0, LINE);
    }
    p.galley(r.center() - galley.size() / 2.0, galley, if sel || hot { TEXT } else { MUTED });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A button that shows what is chosen now and opens a menu. The menu stays open until a
/// click beside it, so a name can be typed in it.
fn menu_chip(
    ui: &mut Ui,
    ic: Option<Icon>,
    label: &str,
    end: Option<(&str, Color32)>,
    max: f32,
    menu: impl FnOnce(&mut Ui),
) -> egui::Response {
    let font = FontId::proportional(14.0);
    let end = end.map(|(t, c)| ui.painter().layout_no_wrap(t.to_string(), font.clone(), c));
    let fixed = 34.0 + if ic.is_some() { 24.0 } else { 0.0 } + end.as_ref().map_or(0.0, |g| g.size().x + 8.0);
    let mut job = egui::text::LayoutJob::simple_singleline(label.to_string(), font, TEXT);
    job.wrap = egui::text::TextWrapping::truncate_at_width((max - fixed).max(20.0));
    let galley = ui.painter().layout_job(job);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x + fixed, 36.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let p = ui.painter();
    let hot = resp.hovered() || resp.has_focus();
    p.rect(r, 6.0, if hot { PANEL_HI } else { PANEL }, Stroke::new(1.5, if hot { CYAN } else { LINE }), egui::StrokeKind::Inside);
    let mut x = r.left() + 10.0;
    if let Some(i) = ic {
        icon(p, Rect::from_center_size(pos2(x + 9.0, r.center().y), vec2(18.0, 18.0)), i, GOLD);
        x += 24.0;
    }
    let y = |h: f32| r.center().y - h / 2.0;
    let (gw, gh) = (galley.size().x, galley.size().y);
    p.galley(pos2(x, y(gh)), galley, TEXT);
    if let Some(g) = end {
        p.galley(pos2(x + gw + 8.0, y(g.size().y)), g, TEXT);
    }
    let c = pos2(r.right() - 13.0, r.center().y);
    p.add(egui::Shape::convex_polygon(
        vec![c + vec2(-4.5, -2.5), c + vec2(4.5, -2.5), c + vec2(0.0, 3.5)],
        MUTED,
        Stroke::NONE,
    ));
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(menu);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_has_one_place() {
        for (t, name) in super::super::TABS {
            let n: usize = SECTIONS.iter().flat_map(|s| s.pages).filter(|(p, _)| *p == t).count();
            assert_eq!(n, 1, "{name} is in {n} sections");
        }
    }

    #[test]
    fn long_messages_stay_longer_but_not_for_ever() {
        assert!(toast_secs("Saved.") < toast_secs("Loaded 143 cards from pool.csv - press Add to import them."));
        assert!(toast_secs(&"x".repeat(5000)) <= 12.0);
    }

    /// Saving twice says so twice.
    #[test]
    fn the_same_message_comes_up_again() {
        let mut nav = NavState::default();
        nav.take(&mut "Saved.".to_string(), 1.0);
        nav.take(&mut String::new(), 5.0);
        assert_eq!(nav.toast, ("Saved.".to_string(), 1.0));
        nav.take(&mut "Saved.".to_string(), 14.0);
        assert_eq!(nav.toast, ("Saved.".to_string(), 14.0));
        assert_eq!(nav.history.len(), 1);
    }
}
