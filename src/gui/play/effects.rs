//! The battle effects (`gui::fx`) on the Play table: fed with what just happened, told where
//! the table drew things, and set by the person.

use super::super::fx::Level;
use super::*;

/// The device asks for less motion (a setting of the phone or computer, told by the browser).
fn wants_less_motion() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        let query = web_sys::window().and_then(|w| w.match_media("(prefers-reduced-motion: reduce)").ok().flatten());
        return query.is_some_and(|q| q.matches());
    }
    #[cfg(not(target_arch = "wasm32"))]
    false
}

impl GuiApp {
    /// How much moves: the person's choice, else what the device asks for.
    fn effects_level(&mut self) -> Level {
        let asked = *self.play.less_motion.get_or_insert_with(wants_less_motion);
        self.settings.play_effects.unwrap_or(if asked { Level::Reduced } else { Level::Full })
    }

    /// Before the table is drawn: starts the effects of what just happened.
    pub(super) fn effects_begin(&mut self, ctx: &egui::Context, skipped: bool) {
        let level = self.effects_level();
        let pace = self.settings.play_pace;
        let play = &mut self.play;
        play.fx.level = level;
        play.fx.pace = if pace > 0.0 { pace.max(0.5) as f64 } else { 1.0 };
        play.fx.at_once = pace <= 0.0;
        if let Some(v) = &play.view {
            play.fx.me = v.seat;
            play.fx.names = v.players.iter().map(|p| p.name.clone()).collect();
        }
        // An answer, or a tap while the bots play: what is still in the air lands now.
        if skipped {
            play.fx.hurry();
        }
        if play.events.is_empty() {
            return;
        }
        let events = std::mem::take(&mut play.events);
        play.fx.feed(&events);
        play.events = events;
        if level != Level::Off {
            // The effects announce turns themselves.
            play.banner = None;
        }
        // A commander's entrance is seen out before the bots' next move.
        if level == Level::Full && play.showing_moves() {
            let grand = |e: &Event| matches!(e, Event::Enter { commander: true, token: false, .. });
            if play.events.iter().any(grand) {
                let now = ctx.input(|i| i.time);
                play.hold_until = play.hold_until.max(now + play.fx.lead());
            }
        }
    }

    /// After the table is drawn: the effects, over it and under the windows.
    pub(super) fn effects_end(&mut self, ui: &Ui) {
        self.note_places();
        self.play.fx.paint(ui.painter(), &self.play.anchors);
        // Big hits knock the table aside (every page starts out straight again: `GuiApp::ui`).
        let shake = egui::emath::TSTransform::from_translation(self.play.fx.shake());
        ui.ctx().set_transform_layer(ui.layer_id(), shake);
    }

    /// Where the table drew each permanent and board.
    fn note_places(&mut self) {
        let (Some(v), Some(table)) = (&self.play.view, self.play.table_rect) else { return };
        let mut at = std::mem::take(&mut self.play.anchors);
        at.begin(v.players.len(), table);
        for (s, m) in at.seats.iter_mut().zip(&self.play.mat_rects) {
            s.mat = *m;
            // The life total stands first in the header.
            s.life = m.map(|m| egui::Rect::from_min_size(m.min + egui::vec2(8.0, 6.0), egui::vec2(36.0, 28.0)));
        }
        // Your hand is right below the table.
        if let Some(s) = at.seats.get_mut(v.seat) {
            s.hand = Some(egui::Rect::from_center_size(table.center_bottom() + egui::vec2(0.0, 80.0), egui::vec2(200.0, 100.0)));
        }
        for x in &v.perms {
            // One of a pile of lands is drawn for them all.
            let Some(r) = self.play.perm_rects.get(&x.id) else { continue };
            at.perms.insert(x.id, *r);
            let known = at.looks.get(&x.id).is_some_and(|l| l.image.is_some() && l.power == x.p as i32);
            if known {
                continue;
            }
            let art = self.play.token_pick.get(&x.id).copied().flatten();
            let card = table::perm_card(&self.db, x, art);
            let image = if self.settings.real_images { self.images.thumb(&card).map(|t| t.id()) } else { None };
            at.looks.insert(x.id, anchors::Look {
                name: x.name.clone(),
                image,
                tile: None,
                color: crate::gui::cards::frame_color(&card),
                power: x.p as i32,
                creature: x.creature,
                land: x.land,
            });
        }
        at.trim(|id| v.perms.iter().any(|x| x.id == id));
        self.play.anchors = at;
    }

    /// Battle effects: Full, Reduced or Off.
    pub(super) fn effects_row(&mut self, ui: &mut Ui) {
        let mut level = self.effects_level();
        let was = level;
        ui.horizontal_wrapped(|ui| {
            ui.label("Battle effects");
            for (l, name, about) in [
                (Level::Full, "Full", "Cards fly, attackers strike, big hits shake the table"),
                (Level::Reduced, "Reduced", "Nothing moves: outlines, numbers and banners that fade"),
                (Level::Off, "Off", "No effects"),
            ] {
                ui.selectable_value(&mut level, l, name).on_hover_text(about);
            }
        });
        if level != was {
            self.settings.play_effects = Some(level);
            self.play.fx.clear();
            self.save_settings();
        }
    }
}
