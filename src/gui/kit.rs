//! Page parts every page is put together from, in the app's one look (`theme`): titles,
//! panels, number tiles, and a row of choices.

use super::GuiApp;
use super::icons::{Icon, icon};
use super::theme::{self, CYAN, GOLD, INK, LINE, MUTED, PANEL, PANEL_HI, TEXT};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

/// The gold slash before every title.
fn slash(ui: &mut Ui, h: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(h * 0.42, h), Sense::hover());
    let k = r.width() * 0.45;
    let pts = vec![r.left_top() + vec2(k, 0.0), r.right_top(), r.right_bottom() - vec2(k, 0.0), r.left_bottom()];
    ui.painter().add(egui::Shape::convex_polygon(pts, GOLD, Stroke::NONE));
}

/// A page's title.
pub(super) fn page_title(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        slash(ui, 20.0);
        ui.label(RichText::new(text).font(theme::display(27.0)).color(TEXT))
    })
    .inner
}

/// The title of a part of a page.
pub(super) fn section_title(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    ui.label(RichText::new(text).font(theme::title(18.0)).color(GOLD))
}

/// A titled panel as wide as the room it is given.
pub(super) fn panel<R>(ui: &mut Ui, title: &str, body: impl FnOnce(&mut Ui) -> R) -> R {
    panel_with(ui, title, |_| {}, body)
}

/// `panel`, with something at the right end of its title row.
pub(super) fn panel_with<R>(
    ui: &mut Ui,
    title: &str,
    end: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let frame = theme::cel_frame(PANEL);
    let around = frame.total_margin().sum().x;
    // The frame comes off the width, so the panel stays in its column.
    let inner = (ui.available_width() - around).max(120.0);
    frame
        .show(ui, |ui| {
            ui.set_width(inner);
            if !title.is_empty() {
                ui.horizontal(|ui| {
                    section_title(ui, title);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), end);
                });
                ui.add_space(2.0);
            }
            body(ui)
        })
        .inner
}

/// A number worth reading from across the room, with what it is under it.
pub(super) fn stat(ui: &mut Ui, value: &str, label: &str, color: Color32, width: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
    let p = ui.painter();
    p.rect(r, 6.0, theme::GROUND, Stroke::new(1.5, LINE), egui::StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, 10.0), vec2(4.0, r.height() - 20.0)), 0.0, color);
    p.text(r.left_top() + vec2(13.0, 5.0), egui::Align2::LEFT_TOP, value, theme::display(26.0), color);
    p.with_clip_rect(r).text(
        r.left_bottom() + vec2(13.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        label,
        egui::FontId::proportional(12.0),
        MUTED,
    );
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{value} {label}")));
    resp
}

/// How wide each of `n` tiles is when they share the row, wrapping below `min` each.
pub(super) fn tile_width(ui: &Ui, n: usize, min: f32) -> f32 {
    let (w, gap) = (ui.available_width(), ui.spacing().item_spacing.x);
    let per = (((w + gap) / (min + gap)).floor() as usize).clamp(1, n.max(1));
    ((w - gap * (per as f32 - 1.0)) / per as f32).floor().max(40.0)
}

/// A few choices of which one holds, joined in one bar. True when it changed.
pub(super) fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let old = *value;
    egui::Frame::new()
        .fill(theme::GROUND)
        .stroke(Stroke::new(1.5, LINE))
        .corner_radius(7.0)
        .inner_margin(3.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
                for (v, label) in options {
                    let sel = *value == *v;
                    let text = RichText::new(*label).color(if sel { INK } else { MUTED });
                    let b = egui::Button::new(if sel { text.strong() } else { text })
                        .fill(if sel { GOLD } else { Color32::TRANSPARENT })
                        .stroke(Stroke::NONE)
                        .corner_radius(5.0);
                    if ui.add(b).clicked() {
                        *value = *v;
                    }
                }
            });
        });
    *value != old
}

/// A large tile that leads somewhere: an icon, a name and what is there.
pub(super) fn mode_tile(ui: &mut Ui, ic: Icon, name: &str, about: &str, width: f32) -> egui::Response {
    let narrow = GuiApp::narrow(ui);
    let h = if narrow { 66.0 } else { 84.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let hot = resp.hovered() || resp.has_focus();
    let lift = if resp.is_pointer_button_down_on() { 0.0 } else if hot { 5.0 } else { 3.0 };
    let r = r.translate(vec2(0.0, 3.0 - lift));
    let p = ui.painter();
    theme::cel_panel(
        p,
        r,
        theme::Cel { fill: if hot { PANEL_HI } else { PANEL }, edge: if hot { GOLD } else { LINE }, radius: 8.0, lift },
    );
    let s = if narrow { 28.0 } else { 36.0 };
    icon(p, Rect::from_center_size(pos2(r.left() + 16.0 + s / 2.0, r.center().y), vec2(s, s)), ic, if hot { GOLD } else { CYAN });
    let x = r.left() + 30.0 + s;
    let w = (r.right() - 10.0 - x).max(20.0);
    let name = p.layout_no_wrap(name.to_string(), theme::title(19.0), TEXT);
    let mut job = egui::text::LayoutJob::simple(about.to_string(), egui::FontId::proportional(12.5), MUTED, w);
    job.wrap.max_rows = 2;
    let about = p.layout_job(job);
    let top = r.center().y - (name.size().y + about.size().y + 1.0) / 2.0;
    let below = top + name.size().y + 1.0;
    p.galley(pos2(x, top), name, TEXT);
    p.galley(pos2(x, below), about, MUTED);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A page's empty state: what belongs here and how to fill it.
pub(super) fn empty(ui: &mut Ui, ic: Icon, title: &str, text: &str) {
    ui.add_space((ui.available_height() * 0.22).clamp(12.0, 160.0));
    ui.vertical_centered(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(56.0, 56.0), Sense::hover());
        icon(ui.painter(), r, ic, LINE);
        ui.add_space(4.0);
        ui.label(RichText::new(title).font(theme::title(20.0)).color(TEXT));
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(360.0));
            ui.label(RichText::new(text).color(MUTED));
        });
    });
}
