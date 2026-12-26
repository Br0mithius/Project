//! Page parts every page is put together from, in the app's one look (`theme`): titles,
//! panels, number tiles, and a row of choices.

use super::GuiApp;
use super::icons::{Icon, icon};
use super::theme::{self, CYAN, GOLD, INK, LINE, MUTED, PANEL, PANEL_HI, TEXT};
use eframe::egui::{self, Color32, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

/// A page's title, with a gold slash before it.
pub(super) fn page_title(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    let text = text.into();
    let draw = |ui: &mut Ui| {
        // As tall as the title's first line, so the two stay level when a long title wraps.
        let line = ui.painter().layout_no_wrap("X".into(), theme::display(27.0), GOLD).size().y;
        let (r, _) = ui.allocate_exact_size(vec2(8.0, line), Sense::hover());
        let (c, h, w) = (r.center(), 19.0, 5.0);
        let pts = vec![
            c + vec2(3.0 - w / 2.0, -h / 2.0),
            c + vec2(3.0 + w / 2.0, -h / 2.0),
            c + vec2(-3.0 + w / 2.0, h / 2.0),
            c + vec2(-3.0 - w / 2.0, h / 2.0),
        ];
        ui.painter().add(egui::Shape::convex_polygon(pts, GOLD, Stroke::NONE));
        ui.label(theme::title(text, 27.0))
    };
    // (In a row already: another one inside it couldn't wrap a long title.)
    if ui.layout().is_horizontal() { draw(ui) } else { ui.horizontal(draw).inner }
}

/// The title of a part of a page.
pub(super) fn section_title(ui: &mut Ui, text: impl Into<String>) -> egui::Response {
    ui.label(RichText::new(text).font(theme::display(18.0)).color(GOLD))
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

/// A panel down the side of a page.
pub(super) fn side_frame() -> egui::Frame {
    egui::Frame::new().fill(PANEL).inner_margin(12.0)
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

/// The words before a `segmented` bar, level with it.
pub(super) fn row_label(ui: &mut Ui, text: &str) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::proportional(14.0), MUTED);
    let (r, resp) = ui.allocate_exact_size(vec2(galley.size().x, segment_height(ui)), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    ui.painter().galley(pos2(r.left(), r.center().y - galley.size().y / 2.0), galley, MUTED);
}

const SEGMENT_INSET: f32 = 3.0;

fn segment_height(ui: &Ui) -> f32 {
    let font = egui::TextStyle::Button.resolve(ui.style()).size;
    ui.spacing().interact_size.y.max(font + 2.0 * ui.spacing().button_padding.y) + 2.0 * SEGMENT_INSET + 2.0
}

/// A few choices of which one holds, joined in one bar. True when it changed.
pub(super) fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let old = *value;
    let (inset, gap, pad) = (SEGMENT_INSET, 3.0, ui.spacing().button_padding);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let words: f32 =
        options.iter().map(|(_, l)| ui.painter().layout_no_wrap(l.to_string(), font.clone(), TEXT).size().x).sum();
    let n = options.len() as f32;
    // (2 for rounding and the outline.)
    let width = words + n * 2.0 * pad.x + (n - 1.0) * gap + 2.0 * inset + 2.0;
    // In a wrapping row it moves to the next line whole, as a button does; a bar wider than
    // the screen wraps inside itself.
    if ui.layout().main_wrap() && ui.available_size_before_wrap().x < width {
        ui.end_row();
    }
    let room = if ui.layout().main_wrap() { ui.available_size_before_wrap().x } else { ui.available_width() };
    let h = segment_height(ui);
    ui.allocate_ui(vec2(width.min(room), h), |ui| {
        egui::Frame::new()
            .fill(theme::GROUND)
            .stroke(Stroke::new(1.0, LINE))
            .corner_radius(9.0)
            .inner_margin(inset)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(gap, gap);
                    for (v, label) in options {
                        let sel = *value == *v;
                        let b = egui::Button::new(RichText::new(*label).color(if sel { INK } else { MUTED }))
                            .fill(if sel { GOLD } else { Color32::TRANSPARENT })
                            .stroke(Stroke::NONE)
                            .corner_radius(6.0)
                            .wrap_mode(egui::TextWrapMode::Extend);
                        if ui.add(b).clicked() {
                            *value = *v;
                        }
                    }
                });
            });
    });
    *value != old
}

/// A panel folded to its title until it is opened.
pub(super) fn fold(ui: &mut Ui, id: &str, title: impl Into<String>, open: bool, body: impl FnOnce(&mut Ui)) {
    let frame = theme::cel_frame(PANEL);
    let inner = (ui.available_width() - frame.total_margin().sum().x).max(120.0);
    frame.show(ui, |ui| {
        ui.set_width(inner);
        egui::CollapsingHeader::new(RichText::new(title).font(theme::display(17.0)).color(GOLD))
            .id_salt(id)
            .default_open(open)
            .show_unindented(ui, |ui| {
                ui.add_space(4.0);
                body(ui)
            });
    });
    ui.add_space(6.0);
}

/// One line of a tally: what, a bar against the largest, how many.
pub(super) fn tally_row(ui: &mut Ui, label: &str, n: u32, max: u32, color: Color32) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{label}: {n}")));
    let p = ui.painter();
    let left = (r.width() * 0.46).min(170.0);
    let font = egui::FontId::proportional(14.0);
    p.with_clip_rect(Rect::from_min_max(r.min, pos2(r.left() + left - 6.0, r.bottom())).intersect(ui.clip_rect()))
        .text(r.left_center(), egui::Align2::LEFT_CENTER, label, font, TEXT);
    let track = Rect::from_min_max(pos2(r.left() + left, r.center().y - 5.0), pos2(r.right() - 32.0, r.center().y + 5.0));
    p.rect_filled(track, 3.0, theme::GROUND);
    let mut bar = track;
    bar.set_width(track.width() * (n as f32 / max.max(1) as f32).min(1.0));
    flat_bar(p, bar, color);
    p.text(r.right_center(), egui::Align2::RIGHT_CENTER, n.to_string(), theme::display(16.0), TEXT);
}

/// A bar in two flat tones, lit from above.
pub(super) fn flat_bar(p: &egui::Painter, r: Rect, color: Color32) {
    if r.width() < 1.0 || r.height() < 1.0 {
        return;
    }
    p.rect_filled(r, 3.0, color);
    let low = Rect::from_min_max(pos2(r.left(), r.center().y), r.max);
    p.rect_filled(low, egui::CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, theme::darker(color, 0.25));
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
        theme::Cel::new(if hot { PANEL_HI } else { PANEL }).edge(if hot { GOLD } else { LINE }).radius(8.0).lift(lift),
    );
    let s = if narrow { 28.0 } else { 36.0 };
    icon(p, Rect::from_center_size(pos2(r.left() + 16.0 + s / 2.0, r.center().y), vec2(s, s)), ic, if hot { GOLD } else { CYAN });
    let x = r.left() + 30.0 + s;
    let w = (r.right() - 10.0 - x).max(20.0);
    let name = p.layout_no_wrap(name.to_string(), theme::display(19.0), TEXT);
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
        ui.label(RichText::new(title).font(theme::display(20.0)).color(TEXT));
        ui.scope(|ui| {
            ui.set_max_width(ui.available_width().min(360.0));
            ui.label(RichText::new(text).color(MUTED));
        });
    });
}
