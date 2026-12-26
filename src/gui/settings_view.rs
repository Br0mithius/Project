//! Settings: a window over whatever page is open, in sections, so nothing is a long scroll.

use super::kit::section_title;
use super::theme::{self, GOLD, INK, LINE, MUTED, PANEL, TEXT, WARN};
use super::{Action, GuiApp, Tab, UPDATE_RATINGS, apply_contrast, stepper};
use crate::card::Card;
use crate::db::CardDb;
use eframe::egui::{self, RichText, ScrollArea, Ui, vec2};

#[derive(Clone, Copy, PartialEq, Default)]
enum Part {
    #[default]
    Display,
    Sound,
    Cards,
    Data,
    Sets,
}

const PARTS: [(Part, &str); 5] = [
    (Part::Display, "Display"),
    (Part::Sound, "Sound"),
    (Part::Cards, "Card images"),
    (Part::Data, "Card data"),
    (Part::Sets, "New sets"),
];

#[derive(Default)]
pub(super) struct SettingsUi {
    pub open: bool,
    part: Part,
}

impl GuiApp {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context, acts: &mut Vec<Action>) {
        if !self.settings_ui.open {
            return;
        }
        let screen = ctx.content_rect();
        let narrow = screen.width() < super::NARROW_WIDTH;
        let size = vec2((screen.width() - 44.0).min(680.0), (screen.height() - 60.0).min(520.0));
        let frame = egui::Frame::new().fill(PANEL).stroke(egui::Stroke::new(2.5, INK)).corner_radius(10.0).inner_margin(16.0);
        let modal = egui::Modal::new(egui::Id::unique("settings")).frame(frame).show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_height(size.y - 32.0);
            ui.horizontal(|ui| {
                super::page_title(ui, "Settings");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::icons::icon_button(ui, super::icons::Icon::Close, "Close settings").clicked() {
                        self.settings_ui.open = false;
                    }
                });
            });
            ui.add_space(6.0);
            if narrow {
                super::scroll_row(ui, "settings_parts", |ui| self.settings_parts(ui));
                ui.separator();
                self.settings_scroll(ui, acts);
            } else {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(140.0);
                        self.settings_parts(ui);
                    });
                    let r = ui.available_rect_before_wrap();
                    ui.painter().vline(r.left() + 2.0, r.y_range(), egui::Stroke::new(1.5, LINE));
                    ui.add_space(16.0);
                    ui.vertical(|ui| self.settings_scroll(ui, acts));
                });
            }
        });
        if modal.should_close() {
            self.settings_ui.open = false;
        }
    }

    fn settings_parts(&mut self, ui: &mut Ui) {
        for (p, name) in PARTS {
            let sel = self.settings_ui.part == p;
            let text = RichText::new(name).font(theme::display(17.0)).color(if sel { GOLD } else { MUTED });
            if ui.selectable_label(sel, text).clicked() {
                self.settings_ui.part = p;
            }
        }
    }

    fn settings_scroll(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) {
        ScrollArea::vertical().id_salt(("settings_part", self.settings_ui.part as u8)).auto_shrink([false, false]).show(ui, |ui| {
            match self.settings_ui.part {
                Part::Display => self.settings_display(ui),
                Part::Sound => {
                    section_title(ui, "Sound and music");
                    if super::audio::settings_ui(ui, &mut self.settings.sound) {
                        self.save_settings();
                    }
                }
                Part::Cards => self.settings_images(ui),
                Part::Data => self.settings_data(ui, acts),
                Part::Sets => self.settings_sets(ui),
            }
        });
    }

    fn settings_display(&mut self, ui: &mut Ui) {
        // A phone gets - and + instead of sliders: a swipe that began on a slider changed it.
        let narrow = Self::narrow(ui);
        section_title(ui, "Text and controls size");
        if narrow {
            if stepper(ui, &mut self.settings.text_scale, 0.8..=1.8, 0.1, |v| format!("{:.0}%", v * 100.0)) {
                self.save_settings();
            }
        } else {
            // The new size applies when the slider is let go: applied during the drag, it moved
            // the slider under the finger and the value ran away.
            let id = egui::Id::unique("text_scale_drag");
            let mut v = ui.data(|d| d.get_temp(id)).unwrap_or(self.settings.text_scale);
            let r = ui.add(
                egui::Slider::new(&mut v, 0.8..=1.8)
                    .step_by(0.05)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
            );
            if r.drag_stopped() || (r.changed() && !r.dragged()) {
                ui.data_mut(|d| d.remove::<f32>(id));
                self.settings.text_scale = v;
                self.save_settings();
            } else if r.dragged() {
                ui.data_mut(|d| d.insert_temp(id, v));
            }
            r.on_hover_text("Ctrl and + / Ctrl and - also change it, Ctrl and 0 resets it.");
        }
        if self.play.in_game() && ui.ctx().zoom_factor() < self.settings.text_scale - 0.01 {
            note(ui, "The card table stays at the largest size that fits. Other pages use this size.");
        }
        if ui
            .checkbox(&mut self.settings.high_contrast, "High-contrast text (brighter notes and hints)")
            .changed()
        {
            apply_contrast(ui.ctx(), self.settings.high_contrast);
            self.save_settings();
        }
        ui.add_space(10.0);
        section_title(ui, "Movement");
        self.effects_row(ui);
        ui.add_space(10.0);
        section_title(ui, "Card size in lists");
        let v = &mut self.settings.card_width;
        let changed = if narrow {
            stepper(ui, v, 100.0..=240.0, 10.0, |v| format!("{:.0}", v))
        } else {
            ui.add(egui::Slider::new(v, 100.0..=240.0)).changed()
        };
        if changed {
            self.save_settings();
        }
        // (Nothing rests on a card on a phone: see with_zoom.)
        if !narrow {
            ui.add_space(10.0);
            section_title(ui, "Card zoom");
            if ui
                .checkbox(&mut self.settings.hover_zoom, "Zoom in on a card when the mouse rests on it")
                .changed()
            {
                self.save_settings();
            }
            ui.add_enabled_ui(self.settings.hover_zoom, |ui| {
                ui.label("Zoomed card size");
                if ui.add(egui::Slider::new(&mut self.settings.zoom_width, 260.0..=620.0)).changed() {
                    self.save_settings();
                }
            });
        }
    }

    fn settings_images(&mut self, ui: &mut Ui) {
        section_title(ui, "Card images");
        if ui
            .checkbox(&mut self.settings.real_images, "Show official card images (full art, from Scryfall)")
            .changed()
        {
            self.images.enabled = self.settings.real_images;
            self.save_settings();
        }
        note(
            ui,
            &format!(
                "{} images saved on this device, {} downloading, {} unavailable. Each image is downloaded once and then kept.",
                self.images.loaded(),
                self.images.pending(),
                self.images.failures()
            ),
        );
        // Desktop only: the images folder (the web keeps images in the browser).
        #[cfg(not(target_arch = "wasm32"))]
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.images.folder().display().to_string()).small().weak());
            if super::small_btn(ui, "Open folder").clicked() {
                let dir = self.images.folder().to_path_buf();
                let _ = crate::vfs::create_dir_all(&dir);
                let opener = if cfg!(windows) {
                    "explorer"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                let _ = std::process::Command::new(opener).arg(&dir).spawn();
            }
        });
        if let Some(e) = &self.images.last_error {
            ui.label(RichText::new(format!("Last download problem: {}", e)).small().color(WARN));
        }
        ui.add_space(10.0);
        section_title(ui, "Download now");
        if ui.button("Download images for my whole pool").clicked() {
            let names: Vec<String> = self.coll.counts.keys().cloned().collect();
            let cards: Vec<Card> = names.iter().filter_map(|n| self.db.get(n).cloned()).collect();
            let n = self.images.prefetch(cards.iter());
            self.status = format!("Downloading {} card images in the background.", n);
        }
        if ui.button("Download images for the whole set (for drafting)").clicked() {
            let cards: Vec<Card> = self.db.cards.iter().filter(|c| !c.is_basic()).cloned().collect();
            let n = self.images.prefetch(cards.iter());
            self.status = format!("Downloading {} card images in the background (about a minute).", n);
        }
        if self.images.failures() > 0 && ui.button("Retry images that failed").clicked() {
            self.images.retry_failed();
        }
    }

    fn settings_data(&mut self, ui: &mut Ui, _acts: &mut Vec<Action>) {
        section_title(ui, "My cards");
        if ui.button("Import my pool from Mana Mixer...").clicked() {
            self.tab = Tab::Collection;
            self.settings_ui.open = false;
        }
        ui.add_space(10.0);
        section_title(ui, "Rankings data");
        let edhrec = if self.db.edhrec.is_empty() {
            "No EDHREC data yet.".to_string()
        } else {
            format!(
                "EDHREC from {} ({} cards ranked, {} commander pages).",
                self.db.edhrec.fetched,
                self.db.edhrec.ranked_cards(),
                self.db.edhrec.commander_count()
            )
        };
        ui.label(edhrec);
        if !self.db.tags_date.is_empty() {
            ui.label(format!("Scryfall Tagger tags from {}.", self.db.tags_date));
        }
        note(ui, "Downloaded once and saved; re-downloaded only when you press a button below.");
        if ui.add_enabled(self.data_job.is_none(), egui::Button::new(UPDATE_RATINGS)).clicked() {
            self.start_data_download();
        }
        // Desktop only: the web version can't download the card database.
        if cfg!(not(target_arch = "wasm32"))
            && ui
                .add_enabled(self.data_job.is_none(), egui::Button::new("Update card database (all league sets)"))
                .on_hover_text("Adds new cards from Marvel Super Heroes, The Hobbit, Reality Fracture, Nauctis and Foundations via Scryfall")
                .clicked()
        {
            self.force_card_update = true;
            self.start_data_download();
        }
        #[cfg(target_arch = "wasm32")]
        {
            ui.add_space(10.0);
            section_title(ui, "The web version");
            note(ui, super::WEB_NOTE);
        }
    }

    /// A switch for each new set outside the league (`sets`); off as shipped.
    fn settings_sets(&mut self, ui: &mut Ui) {
        section_title(ui, "Sets not in the league yet");
        note(
            ui,
            "On: its cards join the card list, so decks, opponents and tests made from every card can use them. \
             Turn it off for league decks.",
        );
        let known = crate::sets::known(&self.data_dir);
        if known.is_empty() {
            ui.label(RichText::new("There are none right now.").color(TEXT));
        }
        for s in known {
            let mut on = self.db.extra_sets.contains(&s.code);
            let label = if s.is_preview() {
                format!("{} (previews, out {})", s.name, s.released)
            } else {
                s.name.clone()
            };
            if ui.add_enabled(self.data_job.is_none(), egui::Checkbox::new(&mut on, label)).changed() {
                self.status = match self.switch_set(&s.code, on) {
                    Ok(()) => format!("{} is {}.", s.name, if on { "on" } else { "off" }),
                    Err(e) => e,
                };
            }
        }
    }

    fn switch_set(&mut self, code: &str, on: bool) -> Result<(), String> {
        crate::sets::set_enabled(&self.data_dir, code, on)?;
        let mut db = CardDb::load(&self.data_dir.join("cards.json"))?;
        db.attach_ratings(&self.data_dir);
        super::token_art::TokenArtDb::use_sets(&self.data_dir, &db.extra_sets);
        self.db = db;
        self.rev += 1;
        Ok(())
    }
}

fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(MUTED));
}
