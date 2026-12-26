//! The end of a game: who won, how each player finished, and what next.

use super::table::seat_color;
use super::table::tile::{elide, paint_art};
use super::*;
use crate::gui::theme::{self, ATTACK, CYAN, GOLD, INK, LINE, MUTED, PANEL, TEXT, Tone, cel_button_sized};
use egui::{Align2, CornerRadius, Rect, Sense, Vec2, pos2, vec2};

enum Next {
    Rematch,
    Replay,
    Decks,
    Board,
}

/// Winner first, then the latest to go out.
fn standings(players: usize, winner: usize, out: &[Option<(u32, String)>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..players).collect();
    order.sort_by_key(|&k| {
        let round = out.get(k).and_then(|o| o.as_ref()).map_or(u32::MAX, |o| o.0);
        (k != winner, std::cmp::Reverse(round))
    });
    order
}

impl GuiApp {
    pub(super) fn game_over_window(&mut self, ctx: &egui::Context, v: &GameView) {
        let Some(w) = self.play.over else { return };
        let screen = ctx.content_rect();
        let phone = screen.width() < super::super::NARROW_WIDTH;
        let (text, col) = if w == v.seat {
            ("VICTORY", GOLD)
        } else if w == crate::playtest::NO_WINNER {
            ("DRAW", CYAN)
        } else {
            ("DEFEAT", ATTACK)
        };
        // A phone's log sheet would sit over it: closed once when the game ends (it can be
        // opened again).
        let end = (self.play.setup.as_ref().map_or(0, |s| s.seed), v.round);
        if self.play.sheet_closed_at != Some(end) {
            self.play.sheet_closed_at = Some(end);
            self.play.side_open = false;
        }
        let now = ctx.input(|i| i.time);
        // The effects' VICTORY or DEFEAT is read first; a tap or a key moves on. The buttons
        // below sleep from then on.
        if self.play.fx.result_on() {
            self.play.changed_at = Some(now);
            let press = |e: &egui::Event| {
                matches!(e, egui::Event::PointerButton { pressed: true, .. } | egui::Event::Key { pressed: true, .. })
            };
            if ctx.input(|i| i.events.iter().any(press)) {
                self.play.fx.skip_result();
            }
            return;
        }
        let age = self.play.changed_at.map_or(1.0, |at| now - at) as f32;
        let ease = 1.0 - (1.0 - (age / 0.45).clamp(0.0, 1.0)).powi(3);
        if ease < 1.0 {
            ctx.request_repaint();
        }
        // The table goes dark behind it (not the app's own bar above).
        let table = self.play.anchors.table.intersect(screen);
        let dark = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("game_over_dark")));
        dark.rect_filled(table, CornerRadius::ZERO, Color32::from_black_alpha((170.0 * ease) as u8));

        // Asleep for a second: on a phone "Rematch" comes up where "Pass" was, and a tap
        // meant for that threw the result away.
        let wait = 1.0 - age;
        if wait > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait));
        }
        let wide = (table.width() - 20.0).min(620.0);
        let mut next = None;
        egui::Area::new(egui::Id::unique("game_over"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_CENTER)
            .fixed_pos(table.center() + vec2(0.0, (1.0 - ease) * 30.0))
            .constrain_to(table)
            .show(ctx, |ui| {
                ui.set_width(wide);
                ui.spacing_mut().item_spacing.y = 6.0;
                let tall = if phone { 58.0 } else { 86.0 };
                let (r, _) = ui.allocate_exact_size(vec2(wide, tall + 14.0), Sense::hover());
                let flag = Rect::from_center_size(r.center(), vec2(wide * (0.55 + 0.4 * ease), tall));
                theme::ribbon(ui.painter(), flag.translate(vec2(-12.0, 7.0)), "", theme::darker(col, 0.5), 1.0);
                theme::ribbon(ui.painter(), flag, text, col, tall * 0.72);
                theme::cel_frame(PANEL).show(ui, |ui| {
                    let inner = ui.available_width();
                    ui.set_width(inner);
                    let who = v.players.get(w).map_or("", |p| p.name.as_str());
                    let line = match w {
                        w if w == v.seat => format!("You won in round {}", v.round),
                        crate::playtest::NO_WINNER => format!("Nobody won after {} rounds", v.round),
                        w => format!("P{} wins in round {}: {}", w, v.round, who),
                    };
                    ui.vertical_centered(|ui| ui.label(RichText::new(line).font(theme::display(20.0)).color(TEXT)));
                    for k in standings(v.players.len(), w, &self.play.out_round) {
                        self.standing(ui, v, k, k == w, inner, phone);
                    }
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if wait > 0.0 {
                            ui.disable();
                        }
                        let big = vec2(0.0, if phone { 36.0 } else { 34.0 });
                        if cel_button_sized(ui, "Rematch", Tone::Primary, 19.0, big).on_hover_text("Same decks, a new shuffle").clicked() {
                            next = Some(Next::Rematch);
                        }
                        for (words, about, n) in [
                            ("Replay this game", "Same decks and the same shuffle (seed)", Next::Replay),
                            ("Change decks", "Back to choosing opponents", Next::Decks),
                            ("Look at the board", "Close this and look around", Next::Board),
                        ] {
                            if cel_button_sized(ui, words, Tone::Quiet, 16.0, big).on_hover_text(about).clicked() {
                                next = Some(n);
                            }
                        }
                    });
                });
            });
        match next {
            Some(Next::Rematch) => {
                self.play.seed = now_secs() % 1_000_000;
                self.start_game();
            }
            Some(Next::Replay) => {
                if let Some(s) = &self.play.setup {
                    self.play.seed = s.seed;
                }
                self.start_game();
            }
            Some(Next::Decks) => {
                self.play.handle = None;
                self.play.view = None;
                self.play.ask = None;
            }
            Some(Next::Board) => self.play.over_closed = true,
            None => {}
        }
    }

    /// One player's line: their commander, life, and how they went out.
    fn standing(&mut self, ui: &mut Ui, v: &GameView, k: usize, won: bool, width: f32, phone: bool) {
        let pl = &v.players[k];
        let finish = match self.play.out_round.get(k).and_then(|o| o.as_ref()) {
            _ if won => "winner".to_string(),
            Some((r, why)) if why.is_empty() => format!("out in round {}", r),
            Some((r, why)) => format!("out in round {}: {}", r, why),
            None => "still in".to_string(),
        };
        let seat = if k == v.seat { "You".to_string() } else { format!("P{k}") };
        let h = if phone { 54.0 } else { 58.0 };
        let c = seat_color(k, v.seat);
        // The reason wraps: a commander's name can be long.
        let text_w = width - h - 70.0;
        let why = ui.painter().layout(finish, theme::label(14.0), MUTED, text_w);
        let h_row = h.max(why.size().y + 34.0);
        let (r, _) = ui.allocate_exact_size(vec2(width, h_row), Sense::hover());
        let p = ui.painter().clone();
        p.rect_filled(r, CornerRadius::from(8.0), if won { theme::mix(PANEL, GOLD, 0.22) } else { theme::darker(PANEL, 0.3) });
        p.rect_stroke(r, CornerRadius::from(8.0), egui::Stroke::new(1.5, if won { GOLD } else { LINE.gamma_multiply(0.5) }), egui::StrokeKind::Inside);
        let card = self.commander_card(v, k);
        let image = if self.settings.real_images { self.images.thumb(&card).map(|t| t.id()) } else { None };
        let face = Rect::from_center_size(pos2(r.min.x + h * 0.5 + 2.0, r.center().y), Vec2::splat(h - 12.0));
        p.rect_filled(face.expand(3.5), CornerRadius::from(9.0), INK);
        p.rect_filled(face.expand(2.0), CornerRadius::from(8.0), c);
        let tint = if won || pl.alive { Color32::WHITE } else { Color32::from_gray(110) };
        paint_art(&p, face, 6.0, 0.0, face.center(), image, &card, tint);
        let x = r.min.x + h + 8.0;
        let name = elide(&p, &format!("{seat} · {}", pl.name), theme::display(18.0), if won { GOLD } else { TEXT }, text_w);
        let y = r.center().y - (name.size().y + why.size().y) / 2.0;
        let below = y + name.size().y;
        p.galley(pos2(x, y), name, TEXT);
        p.galley(pos2(x, below), why, MUTED);
        theme::inked_text(&p, pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, &pl.life.to_string(), theme::display(26.0), if pl.life > 0 { TEXT } else { MUTED });
    }
}

#[cfg(test)]
mod tests {
    use super::standings;

    #[test]
    fn the_winner_leads_and_the_first_out_is_last() {
        let out = vec![Some((9, String::new())), None, Some((4, String::new())), Some((12, String::new()))];
        assert_eq!(standings(4, 1, &out), vec![1, 3, 0, 2]);
        // A draw: nobody leads, those still in come first.
        assert_eq!(standings(4, crate::playtest::NO_WINNER, &out)[0], 1);
    }
}
