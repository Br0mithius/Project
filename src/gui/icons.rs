//! The app's own icons, drawn as shapes: sharp at any size, no font or image needed.
//! Each is drawn on a 24 by 24 grid in one colour, with a darker tone for its shaded side.

use super::theme::{INK, LINE, MUTED, PANEL, PANEL_HI, TEXT};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Icon {
    Home,
    Swords,
    Cards,
    Flask,
    Trophy,
    Chest,
    Gear,
    Bell,
    Undo,
    Save,
    Shield,
    Hand,
    Trade,
    Chart,
    Close,
    Speaker,
    /// The speaker, silent.
    Muted,
}

/// The shaded side of a flat colour.
fn dark(c: Color32) -> Color32 {
    let f = |v: u8| (v as f32 * 0.6) as u8;
    Color32::from_rgba_premultiplied(f(c.r()), f(c.g()), f(c.b()), c.a())
}

pub(super) fn icon(p: &egui::Painter, rect: Rect, ic: Icon, c: Color32) {
    let k = rect.width() / 24.0;
    let at = |(x, y): (f32, f32)| -> Pos2 { rect.min + vec2(x, y) * k };
    let poly = |pts: &[(f32, f32)], c: Color32| {
        p.add(Shape::convex_polygon(pts.iter().map(|q| at(*q)).collect(), c, Stroke::NONE));
    };
    let line = |pts: &[(f32, f32)], w: f32, c: Color32| {
        p.add(Shape::line(pts.iter().map(|q| at(*q)).collect(), Stroke::new(w * k, c)));
    };
    let bar = |x: f32, y: f32, w: f32, h: f32, r: f32, c: Color32| {
        p.rect_filled(Rect::from_min_size(at((x, y)), vec2(w, h) * k), r * k, c);
    };
    let dot = |x: f32, y: f32, r: f32, c: Color32| {
        p.circle_filled(at((x, y)), r * k, c);
    };
    let d = dark(c);
    match ic {
        Icon::Home => {
            bar(5.0, 11.0, 14.0, 10.0, 1.0, d);
            bar(5.0, 11.0, 7.0, 10.0, 1.0, c);
            poly(&[(12.0, 2.5), (22.5, 12.0), (1.5, 12.0)], c);
            bar(10.0, 14.5, 4.0, 6.5, 0.5, INK);
        }
        Icon::Swords => {
            for (s, c) in [(-1.0, d), (1.0, c)] {
                let x = |v: f32| 12.0 + s * v;
                line(&[(x(-8.5), 3.5), (x(4.6), 16.6)], 3.0, c);
                line(&[(x(1.6), 19.4), (x(7.4), 13.6)], 2.6, c);
                line(&[(x(4.6), 16.6), (x(8.6), 20.6)], 2.8, c);
            }
        }
        Icon::Cards => {
            poly(&[(11.0, 2.5), (21.5, 5.0), (18.0, 20.0), (7.5, 17.5)], d);
            bar(3.0, 4.5, 11.5, 16.0, 1.6, INK);
            bar(4.0, 5.5, 9.5, 14.0, 1.2, c);
            bar(5.8, 7.5, 5.9, 5.0, 0.4, INK);
        }
        Icon::Flask => {
            bar(8.0, 2.0, 8.0, 2.6, 1.0, c);
            bar(9.5, 4.0, 5.0, 6.0, 0.0, d);
            poly(&[(9.5, 9.0), (14.5, 9.0), (21.0, 20.0), (19.6, 22.0), (4.4, 22.0), (3.0, 20.0)], d);
            poly(&[(7.0, 14.5), (17.0, 14.5), (20.4, 20.2), (19.4, 21.6), (4.6, 21.6), (3.6, 20.2)], c);
            dot(10.0, 18.2, 1.4, INK);
            dot(14.2, 16.8, 0.9, INK);
        }
        Icon::Trophy => {
            p.circle_stroke(at((6.2, 7.0)), 3.4 * k, Stroke::new(1.8 * k, d));
            p.circle_stroke(at((17.8, 7.0)), 3.4 * k, Stroke::new(1.8 * k, d));
            poly(&[(5.5, 2.5), (18.5, 2.5), (17.5, 10.0), (14.0, 14.5), (10.0, 14.5), (6.5, 10.0)], c);
            poly(&[(12.0, 2.5), (18.5, 2.5), (17.5, 10.0), (14.0, 14.5), (12.0, 14.5)], d);
            bar(10.8, 14.0, 2.4, 4.0, 0.0, d);
            bar(6.5, 18.0, 11.0, 3.6, 0.8, c);
        }
        Icon::Chest => {
            poly(&[(3.0, 10.0), (4.5, 5.0), (7.0, 3.5), (17.0, 3.5), (19.5, 5.0), (21.0, 10.0)], d);
            bar(2.5, 11.0, 19.0, 9.5, 1.2, c);
            bar(9.8, 8.8, 4.4, 5.4, 0.8, INK);
            bar(10.9, 9.9, 2.2, 3.0, 0.4, c);
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (s, co) = a.sin_cos();
                line(&[(12.0 + co * 6.0, 12.0 + s * 6.0), (12.0 + co * 10.2, 12.0 + s * 10.2)], 4.0, c);
            }
            dot(12.0, 12.0, 7.4, c);
            dot(12.0, 12.0, 3.2, INK);
        }
        Icon::Bell => {
            dot(12.0, 20.4, 2.0, d);
            poly(&[(12.0, 2.5), (16.0, 4.5), (17.6, 8.5), (18.0, 14.0), (20.5, 18.0), (3.5, 18.0), (6.0, 14.0), (6.4, 8.5), (8.0, 4.5)], c);
        }
        Icon::Undo => {
            let arc: Vec<(f32, f32)> = (0..=14)
                .map(|i| {
                    let a = -2.3 + i as f32 / 14.0 * 3.9;
                    (13.0 + 7.0 * a.cos(), 13.5 + 7.0 * a.sin())
                })
                .collect();
            line(&arc, 2.6, c);
            poly(&[(3.0, 9.5), (11.5, 3.5), (12.0, 12.0)], c);
        }
        Icon::Save => {
            bar(3.0, 3.0, 18.0, 18.0, 2.0, c);
            bar(7.0, 3.0, 9.0, 6.0, 0.4, INK);
            bar(12.4, 4.2, 2.2, 3.6, 0.2, c);
            bar(6.4, 12.6, 11.2, 8.4, 0.6, INK);
            bar(8.4, 15.0, 7.2, 1.4, 0.0, c);
            bar(8.4, 17.6, 5.0, 1.4, 0.0, c);
        }
        Icon::Shield => {
            poly(&[(12.0, 0.8), (22.0, 4.4), (21.2, 13.0), (17.8, 18.6), (12.0, 23.2), (6.2, 18.6), (2.8, 13.0), (2.0, 4.4)], INK);
            poly(&[(12.0, 2.6), (3.6, 5.6), (4.4, 12.6), (7.4, 17.6), (12.0, 21.2)], c);
            poly(&[(12.0, 2.6), (20.4, 5.6), (19.6, 12.6), (16.6, 17.6), (12.0, 21.2)], d);
            // The star, half lit and half in shade.
            let star = |i: usize| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 5.8 } else { 2.5 };
                (12.0 + r * a.cos(), 11.4 + r * a.sin())
            };
            for i in 0..10 {
                poly(&[(12.0, 11.4), star(i), star((i + 1) % 10)], if i % 2 == 0 { INK } else { Color32::WHITE });
            }
        }
        Icon::Hand => {
            // Three cards held as a fan.
            poly(&[(1.5, 8.5), (8.0, 5.0), (13.5, 17.0), (7.5, 20.0)], d);
            poly(&[(22.5, 8.5), (16.0, 5.0), (10.5, 17.0), (16.5, 20.0)], d);
            bar(7.0, 3.0, 10.0, 15.5, 1.4, INK);
            bar(8.0, 4.0, 8.0, 13.5, 1.0, c);
        }
        Icon::Trade => {
            line(&[(3.0, 8.0), (16.0, 8.0)], 2.8, c);
            poly(&[(15.0, 3.0), (22.0, 8.0), (15.0, 13.0)], c);
            line(&[(8.0, 16.5), (21.0, 16.5)], 2.8, d);
            poly(&[(9.0, 11.5), (9.0, 21.5), (2.0, 16.5)], d);
        }
        Icon::Speaker | Icon::Muted => {
            bar(2.0, 8.0, 5.0, 8.0, 0.8, d);
            poly(&[(6.0, 8.5), (12.5, 3.0), (12.5, 21.0), (6.0, 15.5)], c);
            if ic == Icon::Muted {
                line(&[(15.5, 8.5), (22.5, 15.5)], 2.2, c);
                line(&[(15.5, 15.5), (22.5, 8.5)], 2.2, c);
            } else {
                for r in [4.0, 8.0] {
                    let wave: Vec<_> = (-4..=4).map(|i| i as f32 * 0.2).map(|a| (13.0 + r * a.cos(), 12.0 + r * a.sin())).collect();
                    line(&wave, 2.0, c);
                }
            }
        }
        Icon::Chart => {
            bar(3.0, 12.0, 4.6, 9.0, 0.6, d);
            bar(9.7, 3.0, 4.6, 18.0, 0.6, c);
            bar(16.4, 8.0, 4.6, 13.0, 0.6, d);
        }
        Icon::Close => {
            line(&[(5.0, 5.0), (19.0, 19.0)], 3.0, c);
            line(&[(19.0, 5.0), (5.0, 19.0)], 3.0, c);
        }
    }
}

/// A square button with an icon; `name` is its hint and what a screen reader says.
pub(super) fn icon_button(ui: &mut Ui, ic: Icon, name: &str) -> egui::Response {
    icon_button_sized(ui, ic, name, vec2(36.0, 36.0))
}

pub(super) fn icon_button_sized(ui: &mut Ui, ic: Icon, name: &str, size: egui::Vec2) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
    let hot = resp.hovered() || resp.has_focus();
    ui.painter().rect(
        r,
        6.0,
        if hot { PANEL_HI } else { PANEL },
        Stroke::new(1.5, LINE),
        egui::StrokeKind::Inside,
    );
    let press = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
    let at = pos2(r.center().x, r.center().y + press);
    icon(ui.painter(), Rect::from_center_size(at, egui::Vec2::splat((size.y * 0.72).min(20.0))), ic, if hot { TEXT } else { MUTED });
    resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand)
}
