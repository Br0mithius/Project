//! The Play tab before a game: you against three commanders, and how the game is played.

use super::*;
use super::table::tile::{elide, paint_art, tone};
use crate::gui::theme::{self, CYAN, Cel, GOLD, INK, MUTED, PANEL, TEXT, Tone, cel_button, cel_button_sized, cel_panel};
use egui::{Align2, Pos2, Rect, Sense, Vec2, pos2, vec2};

/// The seats' colours, as at the table: you, then P1 to P3.
fn seat_tint(k: usize) -> Color32 {
    if k == 0 { CYAN } else { table::seat_color(k, 0) }
}

/// A leaning four-sided shape around `r` (a comic panel).
fn slant(r: Rect, lean: f32) -> Vec<Pos2> {
    vec![pos2(r.min.x + lean, r.min.y), pos2(r.max.x + lean, r.min.y), pos2(r.max.x - lean, r.max.y), pos2(r.min.x - lean, r.max.y)]
}

impl GuiApp {
    /// Draws up the opponents to choose from, once.
    fn find_opponents(&mut self) {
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
    }

    /// A commander on a panel of the versus screen.
    fn versus_card(&mut self, ui: &mut Ui, r: Rect, k: usize, name: &str, about: &str, pick: bool) -> egui::Response {
        let resp = ui.interact(r, ui.scope_id().with(("versus", k)), if pick { Sense::click() } else { Sense::hover() });
        let resp = resp.on_hover_cursor(if pick { egui::CursorIcon::PointingHand } else { egui::CursorIcon::Default });
        let p = ui.painter().clone();
        let c = seat_tint(k);
        let r = if resp.hovered() && pick { r.translate(vec2(0.0, -3.0)) } else { r };
        let lean = (r.height() * 0.05).min(14.0);
        let poly = |pts, c| egui::Shape::convex_polygon(pts, c, egui::Stroke::NONE);
        p.add(poly(slant(r.expand(4.0).translate(vec2(3.0, 5.0)), lean), INK));
        p.add(poly(slant(r.expand(2.0), lean), if resp.hovered() && pick { theme::lighter(c, 0.35) } else { c }));
        let card = self.db.get(name).cloned().unwrap_or_else(|| crate::card::Card { name: name.into(), ..Default::default() });
        let image = if self.settings.real_images { self.full_texture(&card).map(|t| t.id()) } else { None };
        let inner = r.shrink(2.0);
        // The art fills the leaning shape: a mesh, so its corners lean too.
        match image {
            Some(t) => {
                let uv = table::tile::art_uv(inner.width() / inner.height());
                let mut m = egui::Mesh::with_texture(t);
                for (at, u) in slant(inner, lean).into_iter().zip([uv.left_top(), uv.right_top(), uv.right_bottom(), uv.left_bottom()]) {
                    m.vertices.push(egui::epaint::Vertex { pos: at, uv: u, color: Color32::WHITE });
                }
                m.indices = vec![0, 1, 2, 0, 2, 3];
                p.add(m);
            }
            None => {
                p.add(poly(slant(inner, lean), theme::darker(tone(&card), 0.6)));
                let square = Rect::from_center_size(inner.center(), Vec2::splat(inner.width().min(inner.height()) * 0.7));
                paint_art(&p, square, 12.0, 0.0, square.center(), None, &card, Color32::WHITE);
            }
        }
        // Shade under the name.
        let h = (r.height() * 0.4).min(92.0);
        let foot = Rect::from_min_max(pos2(inner.min.x, inner.max.y - h), inner.max);
        let at = |y: f32| lean - 2.0 * lean * (y - inner.min.y) / inner.height();
        let mut m = egui::Mesh::default();
        for (y, a) in [(foot.min.y, 0), (foot.max.y, 235)] {
            m.colored_vertex(pos2(foot.min.x + at(y), y), Color32::from_black_alpha(a));
            m.colored_vertex(pos2(foot.max.x + at(y), y), Color32::from_black_alpha(a));
        }
        m.add_triangle(0, 1, 2);
        m.add_triangle(1, 2, 3);
        p.add(m);
        let small = r.width() < 170.0;
        let text = Rect::from_min_max(pos2(inner.min.x + 9.0, foot.min.y), pos2(inner.max.x - lean - 4.0, inner.max.y));
        let line = elide(&p, about, theme::label(if small { 11.0 } else { 14.0 }), MUTED, text.width());
        let y = text.max.y - line.size().y - 5.0;
        p.galley(pos2(text.min.x, y), line, MUTED);
        let short = name.split(", ").next().unwrap_or(name);
        let title = elide(&p, short, theme::display(if small { 17.0 } else { 25.0 }), Color32::WHITE, text.width());
        p.galley(pos2(text.min.x, y - title.size().y + 1.0), title, Color32::WHITE);
        // Whose seat.
        let tag = if k == 0 { "YOU".to_string() } else { format!("P{k}") };
        let wide = if small { 44.0 } else { 62.0 };
        let flag = Rect::from_min_size(inner.min + vec2(lean - 2.0, 5.0), vec2(wide, if small { 20.0 } else { 26.0 }));
        theme::ribbon(&p, flag, &tag, c, if small { 13.0 } else { 17.0 });
        if pick {
            let at = pos2(inner.max.x - 14.0 + lean * 0.6, flag.center().y);
            p.circle(at, 10.0, PANEL, egui::Stroke::new(1.5, INK));
            p.text(at, Align2::CENTER_CENTER, "▾", egui::FontId::monospace(13.0), TEXT);
        }
        resp
    }

    /// Where a game starts.
    pub(super) fn play_setup(&mut self, ui: &mut Ui) {
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        self.find_opponents();
        let phone = Self::narrow(ui);
        let full = ui.available_width();
        let width = full.min(1180.0);
        let margin = ((full - width) / 2.0).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(margin);
            super::super::page_title(ui, "Play a game by hand");
        });
        ui.add_space(4.0);

        // You against them.
        let gap = if phone { 10.0 } else { 22.0 };
        let size = if phone { vec2(width, 300.0) } else { vec2(width, (width * 0.34).clamp(230.0, 370.0)) };
        let (_, all) = ui.allocate_space(vec2(full, size.y));
        let all = Rect::from_center_size(all.center(), size).shrink2(vec2(if phone { 8.0 } else { 18.0 }, 6.0));
        let (mine, theirs) = if phone {
            let h = 132.0;
            let top = Rect::from_min_size(all.min, vec2(all.width(), h));
            let w = (all.width() - 2.0 * gap) / 3.0;
            let y = all.min.y + h + 14.0;
            (top, [0, 1, 2].map(|k| Rect::from_min_max(pos2(all.min.x + k as f32 * (w + gap), y), pos2(all.min.x + k as f32 * (w + gap) + w, all.max.y))))
        } else {
            let mid = 74.0;
            let w = (all.width() - mid - 2.0 * gap) / 4.0;
            let you = w * 1.15;
            let w = (all.width() - mid - 2.0 * gap - you) / 3.0;
            let x0 = all.min.x + you + mid;
            (
                Rect::from_min_size(all.min, vec2(you, all.height())),
                [0, 1, 2].map(|k| Rect::from_min_size(pos2(x0 + k as f32 * (w + gap), all.min.y), vec2(w, all.height()))),
            )
        };
        let me = self.deck.commander.clone();
        let about = format!("{} · {} cards", self.deck.name, self.deck.total_count(&self.rules));
        self.versus_card(ui, mine, 0, me.as_deref().unwrap_or("No commander yet"), &about, false)
            .on_hover_text("The deck in the Deck pages");
        let opps: Option<Vec<(String, String)>> = self.play.opps.as_ref().map(|o| {
            o.iter().map(|d| (d.commander.clone().unwrap_or_else(|| d.name.clone()), d.name.clone())).collect()
        });
        match &opps {
            Some(list) if !list.is_empty() => {
                for k in 0..3 {
                    let cur = self.play.pick[k] % list.len();
                    let resp = self.versus_card(ui, theirs[k], k + 1, &list[cur].0, &list[cur].1, true);
                    egui::Popup::menu(&resp).id(ui.scope_id().with(("versus_list", k))).show(|ui| {
                        ui.set_min_width(if phone { 250.0 } else { 330.0 });
                        ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                            for (i, (name, what)) in list.iter().enumerate() {
                                if ui.selectable_label(i == cur, format!("{name} ({what})")).clicked() {
                                    self.play.pick[k] = i;
                                    ui.close();
                                }
                            }
                        });
                    });
                }
            }
            Some(_) => {
                ui.label(RichText::new("No opponent decks for these league rules.").color(BAD));
            }
            None => {
                let now = ui.input(|i| i.time);
                let since = *self.play.opps_since.get_or_insert(now);
                let r = theirs[0].union(theirs[2]);
                cel_panel(ui.painter(), r, Cel::new(PANEL).radius(12.0));
                let words = format!(
                    "Simulating the league's opponent decks: {:.0} s so far{}. Only the first time; the result is kept.",
                    now - since,
                    if cfg!(target_arch = "wasm32") { ", usually 1 to 2 minutes" } else { "" }
                );
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(18.0)).layout(egui::Layout::top_down(egui::Align::Center)));
                inner.add_space((r.height() * 0.5 - 50.0).max(0.0));
                inner.spinner();
                inner.label(words);
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        }
        if !phone {
            let c = pos2((mine.max.x + theirs[0].min.x) / 2.0, all.center().y);
            theme::inked_text(ui.painter(), c, Align2::CENTER_CENTER, "VS", theme::display(46.0), GOLD);
        }

        // Start: before the options, so on a phone it is on the first screen.
        ui.add_space(8.0);
        let ready = opps.is_some_and(|o| !o.is_empty()) && self.deck.commander.is_some();
        let mut start = false;
        ui.vertical_centered(|ui| {
            let play = |ui: &mut Ui| cel_button_sized(ui, "START GAME", Tone::Primary, 28.0, vec2(if phone { width - 40.0 } else { 280.0 }, 52.0));
            start = ui.add_enabled(ready, play).clicked();
            if self.deck.commander.is_none() {
                ui.label(RichText::new("Pick a commander in the Deck Builder first.").color(WARN));
            }
        });
        ui.add_space(8.0);
        let w = width.min(620.0);
        ui.horizontal(|ui| {
            ui.add_space(((full - w) / 2.0).max(0.0));
            theme::cel_frame(PANEL).show(ui, |ui| {
                ui.set_width(w - 34.0);
                ui.vertical(|ui| self.play_options(ui));
            });
        });
        ui.add_space(12.0);
        if start {
            self.start_game();
        }
        if ready {
            if let Some(seed) = self.play.autoplay_seed.take() {
                self.play.seed = seed;
                self.start_game();
            }
        }
    }

    /// How the game is played: how good the bots are, how fast they move, where you're asked.
    fn play_options(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Opponents play");
            for (on, name) in [(false, "Normal"), (true, "Tougher")] {
                let lit = self.play.opts.tougher_bots == on;
                if cel_button(ui, name, if lit { Tone::Primary } else { Tone::Quiet }).clicked() {
                    self.play.opts.tougher_bots = on;
                }
            }
        });
        if self.play.opts.tougher_bots {
            ui.label(RichText::new("They try moves out before choosing, so their turns take longer.").small().weak());
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Their moves are shown");
            for (pace, name) in [(1.8, "Slowly"), (1.0, "Normally"), (0.5, "Fast"), (0.0, "At once")] {
                let lit = (self.settings.play_pace - pace).abs() < 0.05;
                if cel_button(ui, name, if lit { Tone::Primary } else { Tone::Quiet }).clicked() {
                    self.settings.play_pace = pace;
                    self.save_settings();
                }
            }
        });
        self.effects_row(ui);
        egui::CollapsingHeader::new("More options").id_salt("play_more").show(ui, |ui| {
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
            ui.checkbox(
                &mut self.play.opts.show_bot_hands,
                "Show the bots' hands (for checking the AI)",
            );
        });
    }
}
