//! Your hand, fanned along the bottom: the card under the pointer comes up big enough to
//! read. Click it, or drag it onto the table, to play it.

use super::*;
use crate::gui::theme;
use egui::epaint::RectShape;

/// A card in the fan: its middle, width and lean.
#[derive(Clone, Copy)]
struct Spot {
    center: Pos2,
    w: f32,
    angle: f32,
}

impl Spot {
    fn rect(&self) -> Rect {
        Rect::from_center_size(self.center, vec2(self.w, self.w * CARD_RATIO))
    }
}

/// Places `n` cards of width `w` in an arc that fits `area`; their feet may leave the screen.
fn fan(area: Rect, n: usize, w: f32) -> Vec<Spot> {
    let h = w * CARD_RATIO;
    let step = ((area.width() - w) / (n.max(2) - 1) as f32).min(w * 0.86);
    let lean = (0.24 / n.max(4) as f32).min(0.045);
    (0..n)
        .map(|k| {
            let o = k as f32 - (n as f32 - 1.0) / 2.0;
            Spot {
                center: pos2(area.center().x + o * step, area.min.y + h / 2.0 + o * o * step * lean * 0.5),
                w,
                angle: o * lean,
            }
        })
        .collect()
}

impl GuiApp {
    pub(super) fn hand_fan(&mut self, ui: &mut Ui, v: &GameView, ask: Option<&Ask>, area: Rect, big: bool, clicks: &mut Vec<Click>) {
        let held: Vec<String> = v.players.get(v.seat).map(|p| p.hand.clone()).unwrap_or_default();
        // Lands together, then spells by cost; `slots` leads back to the engine's order.
        let slots = hand_order(&self.db, &held);
        let phone = Self::narrow(ui);
        if slots.is_empty() {
            return;
        }
        // Most of each card shows; on a computer its foot is below the screen.
        let shown = if big { 1.0 } else if phone { 0.94 } else { 0.8 };
        let w = (area.height() / shown / CARD_RATIO).clamp(56.0, if big { 250.0 } else { 170.0 });
        let spots = fan(area, slots.len(), w);
        let step = if spots.len() > 1 { spots[1].center.x - spots[0].center.x } else { w };
        let picks = &self.play.picks;
        let glow = |k: usize| -> Option<Color32> {
            let name = &held[slots[k]];
            match ask {
                Some(Ask::Act { actions, .. }) => actions
                    .iter()
                    .filter(|a| on_object(a, name, None))
                    .find(|a| a.payable || a.auto_ok)
                    .map(|a| if a.payable { GLOW_PAY } else { GLOW_AUTO }),
                Some(Ask::Pick { prompt, options, .. }) => hand_option(prompt, options, &held, slots[k])
                    .map(|o| if picks.get(o) == Some(&true) { SELECT } else { Color32::from_rgb(214, 224, 255) }),
                _ => None,
            }
        };
        let glows: Vec<Option<Color32>> = (0..slots.len()).map(glow).collect();
        // The card under the pointer: the part of each that shows, the whole of the last one.
        let pointer = ui.ctx().pointer_hover_pos().filter(|_| !phone);
        let slice = |k: usize| {
            let r = spots[k].rect();
            let right = if k + 1 < spots.len() { r.min.x + step.min(r.width()) } else { r.max.x };
            Rect::from_min_max(pos2(r.min.x, r.min.y - 6.0), pos2(right, r.max.y.min(ui.max_rect().max.y)))
        };
        // (Nothing over the hand: a window's click isn't the hand's.)
        let free = pointer.is_some_and(|p| ui.ctx().layer_id_at(p).is_none_or(|l| l == ui.layer_id()));
        let over = pointer.filter(|_| free).and_then(|p| (0..spots.len()).find(|&k| slice(k).contains(p)));
        // A lifted card stays up while the pointer is on it.
        let screen = ui.ctx().content_rect();
        let lift = |k: usize| {
            let w = (w * 1.75).clamp(180.0, 270.0).min(screen.height() * 0.42 / CARD_RATIO * 1.2);
            let h = w * CARD_RATIO;
            let x = spots[k].center.x.clamp(screen.min.x + w / 2.0 + 6.0, screen.max.x - w / 2.0 - 6.0);
            let y = if big { spots[k].center.y } else { screen.max.y - h / 2.0 - 6.0 };
            Spot { center: pos2(x, y), w, angle: 0.0 }
        };
        let drag = self.play.hand_drag;
        let time = ui.input(|i| i.time) as f32;
        let mut order: Vec<usize> = (0..slots.len()).filter(|&k| Some(k) != over).collect();
        order.extend(over);
        for k in order {
            let name = held[slots[k]].clone();
            let resp = ui.interact(slice(k), ui.scope_id().with(("hand", k)), Sense::click_and_drag());
            self.note_hover(&resp, &name);
            if resp.drag_started() && !phone {
                self.play.hand_drag = Some(slots[k]);
            }
            let dragged = drag == Some(slots[k]);
            let mut spot = if over == Some(k) && drag.is_none() { lift(k) } else { spots[k] };
            if dragged {
                if let Some(p) = ui.ctx().pointer_latest_pos() {
                    spot = Spot { center: p, w: w * 1.1, angle: 0.0 };
                }
            }
            let up = spot.angle == 0.0 && spot.w > w;
            // A lifted card is drawn above the prompt and boards.
            let painter = if up {
                ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("hand_lifted")))
            } else {
                ui.painter().clone()
            };
            let card = hand_card(&self.db, &name);
            let tex = match (self.settings.real_images, up) {
                (true, true) => self.full_texture(&card),
                (true, false) => self.images.thumb(&card),
                _ => None,
            };
            let r = spot.rect();
            let radius = spot.w * 0.05;
            painter.add(
                RectShape::filled(r.expand(1.5).translate(vec2(2.0, 5.0)), CornerRadius::from(radius), Color32::from_black_alpha(150))
                    .with_angle_and_pivot(spot.angle, spot.center),
            );
            if let Some(c) = glows[k] {
                // (All of an opening hand can be chosen: only the chosen ones glow.)
                if !big || c == SELECT {
                    gfx::aura(&painter, r, radius, spot.angle, c, 1.0, time);
                }
                painter.add(
                    RectShape::filled(r.expand(3.0), CornerRadius::from(radius + 3.0), c)
                        .with_angle_and_pivot(spot.angle, spot.center),
                );
            }
            match &tex {
                Some(t) => {
                    let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                    painter.add(
                        RectShape::filled(r, CornerRadius::from(radius), Color32::WHITE)
                            .with_texture(t.id(), all)
                            .with_angle_and_pivot(spot.angle, spot.center),
                    );
                }
                None => crate::gui::cards::paint_card_face(&painter, r, &card),
            }
            if k < 9 && !phone && glows[k].is_some() && !up {
                let at = r.center_top() + vec2(0.0, 2.0);
                painter.circle(at, 9.0, theme::INK, Stroke::new(1.5, theme::LINE));
                painter.text(at, Align2::CENTER_CENTER, (k + 1).to_string(), theme::label(12.0), theme::TEXT);
            }
            if big && glows[k] == Some(SELECT) {
                // On the part of it that shows.
                let seen = if up { r } else { slice(k) };
                let flag = Rect::from_center_size(pos2(seen.center().x, r.center().y), vec2(seen.width() * 0.96, 28.0));
                theme::ribbon(&painter, flag, "TO THE BOTTOM", theme::GOLD, 16.0f32.min(seen.width() * 0.13));
            }
            self.play.anchors.hand.push((slots[k], name.clone(), r));
            if dragged && resp.drag_stopped() {
                self.play.hand_drag = None;
                // Dropped on the table: played.
                if spot.center.y < area.min.y - 10.0 {
                    clicks.push(Click::Hand(slots[k], name));
                }
            } else if resp.clicked() {
                clicks.push(Click::Hand(slots[k], name));
            }
        }
        if !ui.input(|i| i.pointer.any_down()) {
            self.play.hand_drag = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_hand_still_fits() {
        let area = Rect::from_min_size(pos2(250.0, 700.0), vec2(800.0, 180.0));
        for n in 1..=20 {
            let s = fan(area, n, 140.0);
            assert_eq!(s.len(), n);
            assert!(s[0].rect().min.x >= area.min.x - 0.5 && s[n - 1].rect().max.x <= area.max.x + 0.5);
        }
    }
}
