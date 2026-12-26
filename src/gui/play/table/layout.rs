//! Where everything on the table goes. Opponents along the top (a plate and a board each),
//! the turn track across the middle, your board under it, and along the bottom your plate,
//! your hand and the buttons.

use super::*;
use crate::gui::theme::{CYAN, Cel, PANEL, cel_button, cel_button_sized, cel_panel};

/// The one button most people press next.
pub(super) fn main_button(ui: &mut Ui, text: impl Into<String>, tone: Tone) -> egui::Response {
    let tall = ui.spacing().interact_size.y.max(if GuiApp::narrow(ui) { 32.0 } else { 36.0 });
    cel_button_sized(ui, &text.into(), tone, 19.0, vec2(0.0, tall))
}

/// The other answers to a question.
pub(super) fn side_button(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    cel_button(ui, &text.into(), Tone::Quiet)
}

/// One of several to choose from, lit when it is chosen.
pub(super) fn pick_button(ui: &mut Ui, text: impl Into<String>, on: bool, tone: Tone) -> egui::Response {
    cel_button(ui, &text.into(), if on { tone } else { Tone::Quiet })
}

impl PlayState {
    /// Where a permanent is drawn on its way to `goal`: it slides there instead of jumping.
    /// The first sight of one is in place.
    pub(super) fn glide(&mut self, ctx: &egui::Context, id: u32, goal: Rect, angle: f32) -> (Rect, f32) {
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let at = self.glide.entry(id).or_insert((goal, angle));
        let k = 1.0 - (-14.0 * dt).exp();
        let far = (at.0.min - goal.min).length() + (at.0.max - goal.max).length();
        if far < 0.8 && (at.1 - angle).abs() < 0.01 {
            *at = (goal, angle);
        } else {
            at.0 = Rect::from_min_max(at.0.min + (goal.min - at.0.min) * k, at.0.max + (goal.max - at.0.max) * k);
            at.1 += (angle - at.1) * k;
            ctx.request_repaint();
        }
        *at
    }
}

/// The big areas of the table for one window size.
struct Places {
    /// Each opponent's plate, and the strip under them for the boards.
    plates: Vec<Rect>,
    boards: Rect,
    track: Rect,
    mine: Rect,
    plate: Rect,
    hand: Rect,
    /// The buttons: right and bottom edges are fixed, the top follows the text.
    dock: Rect,
}

/// `alive`: which opponents still play; one who is out gives room to the others.
fn places(full: Rect, alive: &[bool], phone: bool, dock_h: f32) -> Places {
    let n = alive.len().max(1) as f32;
    let gap = if phone { 4.0 } else { 10.0 };
    let edge = if phone { 4.0 } else { 10.0 };
    let r = full.shrink2(vec2(edge, 0.0));
    let share = |on: bool| if on { 1.0 } else { 0.42 };
    let cell = (r.width() - gap * (n - 1.0)) / alive.iter().map(|&on| share(on)).sum::<f32>().max(0.4);
    let plate_h = if phone { 58.0 } else { 50.0 };
    let top = r.min.y + if phone { 4.0 } else { 9.0 };
    let mut x = r.min.x;
    let plates: Vec<Rect> = alive
        .iter()
        .map(|&on| {
            let p = Rect::from_min_size(pos2(x, top), vec2(cell * share(on), plate_h));
            x = p.max.x + gap;
            p
        })
        .collect();
    let line = |y: f32, h: f32| Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), h));
    if phone {
        let hand_h = (full.height() * 0.155).clamp(82.0, 128.0);
        let hand = line(r.max.y - hand_h - 2.0, hand_h);
        let dock = line(hand.min.y - dock_h - 4.0, dock_h);
        let plate = line(dock.min.y - 42.0, 38.0);
        // What is left: a little more than half of it is yours.
        let y0 = top + plate_h + 3.0;
        let room = (plate.min.y - y0 - 34.0 - 8.0).max(80.0);
        let boards = line(y0, room * 0.45);
        let track = line(boards.max.y + 2.0, 32.0);
        let mine = Rect::from_min_max(pos2(r.min.x, track.max.y + 2.0), pos2(r.max.x, plate.min.y - 4.0));
        return Places { plates, boards, track, mine, plate, hand, dock };
    }
    let low = (full.height() * 0.21).clamp(150.0, 186.0);
    let side = (full.width() * 0.17).clamp(205.0, 250.0);
    let dock_w = (full.width() * 0.27).clamp(300.0, 390.0);
    let plate = Rect::from_min_size(pos2(r.min.x, full.max.y - 146.0), vec2(side, 138.0));
    let dock = Rect::from_min_max(pos2(r.max.x - dock_w, full.max.y - 8.0 - dock_h), pos2(r.max.x, full.max.y - 8.0));
    let hand = Rect::from_min_max(
        pos2(plate.max.x + 14.0, full.max.y - low),
        pos2(dock.min.x - 14.0, full.max.y),
    );
    let y0 = top + plate_h + 6.0;
    let floor = hand.min.y - 6.0;
    let room = floor - y0 - 30.0 - 12.0;
    let boards = line(y0, room * 0.46);
    let track = line(boards.max.y + 6.0, 30.0);
    let mine = Rect::from_min_max(pos2(r.min.x, track.max.y + 6.0), pos2(r.max.x, floor));
    Places { plates, boards, track, mine, plate, hand, dock }
}

impl GuiApp {
    /// Draws the whole table into `full`.
    pub(super) fn lay_table(&mut self, ui: &mut Ui, v: &GameView, ask: Option<&Ask>, full: Rect, clicks: &mut Vec<Click>) {
        let phone = Self::narrow(ui);
        let ctx = ui.ctx().clone();
        let time = self.play.drift(&ctx, phone);
        gfx::backdrop(ui.painter(), full, gfx::Scene::TABLE, time);
        self.play.anchors.begin(v.players.len(), full);
        let here = |id: u32| v.perms.iter().any(|x| x.id == id);
        self.play.anchors.trim(here);
        self.play.glide.retain(|id, _| here(*id));
        self.play.hover_rect = None;

        let opps: Vec<usize> = (0..v.players.len()).filter(|&p| p != v.seat).collect();
        // (On a phone at least what a question takes, so the boards stay put between them.)
        let dock_h = self.play.dock_h.clamp(if phone { 104.0 } else { 40.0 }, full.height() * 0.5);
        let alive: Vec<bool> = opps.iter().map(|&p| v.players[p].alive).collect();
        // (Nobody left standing: the game is over, and all are drawn alike.)
        let alive = if alive.contains(&true) { alive } else { vec![true; opps.len()] };
        let at = places(full, &alive, phone, dock_h);
        // Panels over the table open above your hand.
        self.play.table_rect = Some(Rect::from_min_max(full.min, pos2(full.max.x, at.mine.max.y)));

        // The boards. One opponent's can have the whole strip.
        let focus = self.play.focus_opp.filter(|f| opps.contains(f));
        let mut boards = at.boards;
        let mut mine = at.mine;
        if focus.is_some() {
            // More of it, too: yours makes room.
            let more = mine.height() * 0.3;
            boards.max.y += more;
            mine.min.y += more;
        }
        let track = at.track.translate(vec2(0.0, boards.max.y - at.boards.max.y));
        // What waits on the stack stands at the right of your board; the board moves over.
        let mut stack = None;
        if !v.stack.is_empty() {
            let w = if phone { mine.width() * 0.3 } else { (mine.width() * 0.2).clamp(170.0, 260.0) };
            stack = Some(Rect::from_min_max(pos2(mine.max.x - w, mine.min.y), mine.max));
            mine.max.x -= w + 6.0;
        }
        for (k, &p) in opps.iter().enumerate() {
            let r = match focus {
                Some(f) if f == p => boards,
                Some(_) => continue,
                None => Rect::from_min_max(pos2(at.plates[k].min.x, boards.min.y), pos2(at.plates[k].max.x, boards.max.y)),
            };
            let c = seat_color(p, v.seat);
            self.mat(ui, r, c, v.active == p);
            let r = if focus.is_some() { self.focus_bar(ui, v, p, r) } else { r };
            self.board(ui, v, ask, p, r, true, phone && focus.is_none(), clicks);
        }
        self.mat(ui, at.mine.with_min_y(mine.min.y), CYAN, v.active == v.seat);
        self.board(ui, v, ask, v.seat, mine, false, false, clicks);
        // As wide as the buttons were in the frame before (large text makes them wider).
        let bar = Rect::from_min_max(pos2(track.max.x - self.play.bar_w.unwrap_or(150.0), track.min.y), track.max);
        self.turn_track(ui, v, Rect::from_min_max(track.min, pos2(bar.min.x - 4.0, track.max.y)));
        for (k, &p) in opps.iter().enumerate() {
            self.plate(ui, v, ask, p, at.plates[k], if phone { Plate::Small } else { Plate::Row }, clicks);
        }
        self.plate(ui, v, ask, v.seat, at.plate, if phone { Plate::Slim } else { Plate::Corner }, clicks);
        if let Some(r) = stack {
            self.stack_view(ui, v, r);
        }
        // (After the stack: a spell's arrow starts at its card.)
        self.combat_arrows(ui, v, ask);
        // Your opening hand is laid out big across the table.
        let opening = !phone && match ask {
            Some(Ask::Mulligan { .. }) => true,
            Some(Ask::Pick { prompt, .. }) => prompt.starts_with("Opening hand"),
            _ => false,
        };
        let hand = if opening { at.mine.shrink2(vec2(30.0, 16.0)) } else { at.hand };
        self.hand_fan(ui, v, ask, hand, opening, clicks);
        self.dock(ui, v, ask, at.dock, clicks);
        self.table_bar(ui, bar);
    }

    /// The other pages, Settings and the log, at the end of the turn track.
    fn table_bar(&mut self, ui: &mut Ui, r: Rect) {
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(r).layout(egui::Layout::right_to_left(egui::Align::Center)));
        bar.spacing_mut().item_spacing.x = 6.0;
        bar.spacing_mut().interact_size.y = r.height() - 6.0;
        bar.spacing_mut().button_padding = vec2(9.0, 2.0);
        let words = if self.play.side_open { "Close" } else { "Log" };
        if cel_button_sized(&mut bar, words, Tone::Quiet, 14.0, vec2(0.0, r.height() - 8.0)).on_hover_text("The log, and buttons for the game").clicked() {
            self.play.side_open = !self.play.side_open;
        }
        if crate::gui::audio::mute_button(&mut bar, &mut self.settings.sound) {
            self.save_settings();
        }
        self.nav_menu(&mut bar);
        let wide = Some(bar.min_rect().width());
        if self.play.bar_w != wide {
            self.play.bar_w = wide;
            ui.ctx().request_repaint();
        }
    }

    /// Over one opponent's board shown large: whose it is, their graveyard, and the way
    /// back. Returns the room under it.
    fn focus_bar(&mut self, ui: &mut Ui, v: &GameView, p: usize, r: Rect) -> Rect {
        let (row, rest) = r.split_top_bottom_at_y(r.min.y + 36.0);
        let mut bar = ui.new_child(egui::UiBuilder::new().max_rect(row.shrink2(vec2(10.0, 3.0))).layout(egui::Layout::right_to_left(egui::Align::Center)));
        bar.spacing_mut().item_spacing.x = 6.0;
        let small = |ui: &mut Ui, text: &str| cel_button_sized(ui, text, Tone::Quiet, 14.0, vec2(0.0, 24.0));
        if small(&mut bar, "Back").on_hover_text("Every board again (Esc)").clicked() {
            self.play.focus_opp = None;
        }
        let pl = &v.players[p];
        if small(&mut bar, &format!("Graveyard {} · exile {}", pl.graveyard.len(), pl.exile.len())).clicked() {
            self.play.zone_view = Some(p);
        }
        let c = seat_color(p, v.seat);
        let name = tile::elide(ui.painter(), &format!("P{p} · {}", pl.name), theme::display(17.0), c, bar.available_width() - 6.0);
        ui.painter().galley(pos2(row.min.x + 10.0, row.center().y - name.size().y / 2.0), name, c);
        rest
    }

    /// The ground under a board, brighter for whoever's turn it is.
    fn mat(&self, ui: &Ui, r: Rect, c: Color32, active: bool) {
        let p = ui.painter();
        p.rect_filled(r, CornerRadius::from(12.0), Color32::from_black_alpha(70));
        let line = c.gamma_multiply(if active { 0.55 } else { 0.18 });
        p.rect_stroke(r, CornerRadius::from(12.0), Stroke::new(1.5, line), StrokeKind::Inside);
    }

    /// The question and its buttons, on a panel that is as tall as they need.
    fn dock(&mut self, ui: &mut Ui, v: &GameView, ask: Option<&Ask>, r: Rect, clicks: &mut Vec<Click>) {
        let phone = Self::narrow(ui);
        let edge = if ask.is_some() { theme::GOLD.gamma_multiply(0.7) } else { theme::LINE };
        cel_panel(ui.painter(), r, Cel::new(PANEL).edge(edge).radius(12.0));
        let pad = if phone { vec2(6.0, 4.0) } else { vec2(14.0, 10.0) };
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(r.shrink2(pad))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner.spacing_mut().item_spacing = vec2(6.0, 5.0);
        self.news(&mut inner, v);
        if v.pool.iter().any(|&n| n > 0) {
            pool_label(&mut inner, &v.pool);
        }
        self.prompt_bar(&mut inner, v, ask, clicks);
        let need = (inner.min_rect().height() + 2.0 * pad.y).ceil();
        if (need - self.play.dock_h).abs() > 0.5 {
            self.play.dock_h = need;
            ui.ctx().request_repaint();
        }
    }

    /// The game's buttons and the log: a drawer over the right side, or a phone's sheet.
    pub(super) fn side_sheet(&mut self, ctx: &egui::Context, v: &GameView) {
        if !self.play.side_open {
            return;
        }
        let table = self.play.anchors.table;
        let phone = ctx.content_rect().width() < super::super::super::NARROW_WIDTH;
        let (pos, size) = if phone {
            let h = (table.height() - 60.0).clamp(160.0, ctx.content_rect().height() * 0.62);
            (table.min + vec2(4.0, 4.0), vec2(table.width() - 32.0, h))
        } else {
            let w = 340.0f32.min(table.width() * 0.4);
            // Down to the buttons: the game goes on beside it.
            let h = (table.height() - self.play.dock_h - 90.0).max(200.0);
            (pos2(table.max.x - w - 24.0, table.min.y + 6.0), vec2(w, h))
        };
        let mut open = true;
        egui::Window::new("Game & log")
            .id(egui::Id::unique("table_side_sheet"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_pos(pos)
            .fixed_size(size)
            .show(ctx, |ui| {
                ScrollArea::vertical()
                    .id_salt("table_side_sheet_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.table_side(ui, v));
            });
        if !open {
            self.play.side_open = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_on_the_table_overlaps() {
        for (w, h, phone) in [(1400.0, 860.0, false), (1000.0, 600.0, false), (1920.0, 1040.0, false), (390.0, 800.0, true), (360.0, 736.0, true)] {
            let full = Rect::from_min_size(pos2(0.0, 40.0), vec2(w, h));
            let p = places(full, &[true, w < 1200.0, true], phone, if phone { 90.0 } else { 130.0 });
            let mut all = p.plates.clone();
            all.extend([p.boards, p.track, p.mine, p.plate, p.hand]);
            if phone {
                all.push(p.dock);
            }
            for (k, a) in all.iter().enumerate() {
                assert!(a.width() > 20.0 && a.height() > 20.0, "{w}x{h}: area {k} is {a:?}");
                assert!(full.expand(0.5).contains_rect(*a), "{w}x{h}: area {k} leaves the table: {a:?}");
                for (j, b) in all.iter().enumerate().skip(k + 1) {
                    // (Your plate may reach into the hand's row, never the hand.)
                    let both = a.intersect(*b);
                    assert!(both.width() <= 0.5 || both.height() <= 0.5 || !phone && j == all.len() - 2, "{w}x{h}: {k} and {j} overlap: {both:?}");
                }
            }
        }
    }
}
