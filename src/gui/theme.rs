//! The app's look: colours, type, and cel-shaded panels and buttons. Everything on screen
//! is drawn like an inked comic: a near-black outline, flat colour in two tones, one hard
//! highlight, and a hard shadow under what stands out.

use eframe::egui;
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Rect, Response, RichText, Sense, Stroke,
    StrokeKind, Ui, Vec2, pos2, vec2,
};
use std::sync::Arc;

/// Outlines and hard shadows.
pub const INK: Color32 = Color32::from_rgb(7, 8, 17);
/// Behind everything.
pub const GROUND: Color32 = Color32::from_rgb(15, 17, 32);
pub const PANEL: Color32 = Color32::from_rgb(27, 31, 54);
/// A raised part of a panel; a button at rest.
pub const PANEL_HI: Color32 = Color32::from_rgb(44, 51, 86);
/// Thin separators and quiet edges.
pub const LINE: Color32 = Color32::from_rgb(64, 73, 116);
pub const TEXT: Color32 = Color32::from_rgb(232, 236, 250);
pub const MUTED: Color32 = Color32::from_rgb(160, 169, 202);
/// The main action, and where you are.
pub const GOLD: Color32 = Color32::from_rgb(255, 200, 66);
/// Yours; your turn.
pub const CYAN: Color32 = Color32::from_rgb(84, 214, 255);
pub const GOOD: Color32 = Color32::from_rgb(108, 226, 128);
pub const WARN: Color32 = Color32::from_rgb(255, 184, 92);
pub const BAD: Color32 = Color32::from_rgb(255, 104, 92);
/// Selected.
pub const VIOLET: Color32 = Color32::from_rgb(142, 112, 255);
/// Attacking and blocking.
pub const ATTACK: Color32 = Color32::from_rgb(255, 82, 72);
pub const BLOCK: Color32 = Color32::from_rgb(76, 156, 255);

/// `a` to `b`, by `t`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

pub fn darker(c: Color32, t: f32) -> Color32 {
    mix(c, INK, t)
}

pub fn lighter(c: Color32, t: f32) -> Color32 {
    mix(c, Color32::WHITE, t)
}

/// Black or white, whichever reads on `c`.
pub fn text_on(c: Color32) -> Color32 {
    if 0.3 * c.r() as f32 + 0.59 * c.g() as f32 + 0.11 * c.b() as f32 > 140.0 { INK } else { Color32::WHITE }
}

/// Titles, buttons, numbers: bold and condensed.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// Small labels that must stand out: the same letters, a little lighter.
pub fn label(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("label".into()))
}

/// Bold body text (egui's `strong` only changes the colour).
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn title(text: impl Into<String>, size: f32) -> RichText {
    RichText::new(text).font(display(size)).color(TEXT)
}

/// Fonts and egui's own widgets. Called once, before the first frame.
pub fn install(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    // egui's own fonts stay behind each family, for symbols these lack.
    let mut back = f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mono = f.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    back.extend(mono.into_iter().filter(|m| !back.contains(m)).collect::<Vec<_>>());
    // The star and the tick, which none of them has.
    f.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_static(include_bytes!("../../assets/fonts/Symbols.ttf"))));
    back.push("symbols".into());
    let fonts: [(&str, FontFamily, &'static [u8]); 4] = [
        ("barlow", FontFamily::Proportional, include_bytes!("../../assets/fonts/Barlow-Medium.ttf")),
        ("barlow-bold", FontFamily::Name("bold".into()), include_bytes!("../../assets/fonts/Barlow-SemiBold.ttf")),
        ("condensed", FontFamily::Name("label".into()), include_bytes!("../../assets/fonts/BarlowCondensed-SemiBold.ttf")),
        ("condensed-bold", FontFamily::Name("display".into()), include_bytes!("../../assets/fonts/BarlowCondensed-Bold.ttf")),
    ];
    for (name, family, bytes) in fonts {
        f.font_data.insert(name.into(), Arc::new(egui::FontData::from_static(bytes)));
        f.families.insert(family, std::iter::once(name.to_string()).chain(back.iter().cloned()).collect());
    }
    ctx.set_fonts(f);
    ctx.global_style_mut(|s| {
        let v = &mut s.visuals;
        v.panel_fill = GROUND;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(2.0, INK);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        // Hard shadows, no blur.
        let hard = egui::Shadow { offset: [0, 5], blur: 0, spread: 1, color: Color32::from_black_alpha(170) };
        v.window_shadow = hard;
        v.popup_shadow = hard;
        v.extreme_bg_color = Color32::from_rgb(10, 12, 24);
        v.faint_bg_color = Color32::from_rgb(22, 26, 46);
        v.selection.bg_fill = darker(VIOLET, 0.45);
        v.selection.stroke = Stroke::new(1.5, Color32::WHITE);
        v.hyperlink_color = CYAN;
        v.warn_fg_color = WARN;
        v.error_fg_color = BAD;
        for (w, fill, edge, text) in [
            (&mut v.widgets.noninteractive, PANEL, LINE.gamma_multiply(0.6), TEXT),
            (&mut v.widgets.inactive, PANEL_HI, INK, TEXT),
            (&mut v.widgets.hovered, lighter(PANEL_HI, 0.14), GOLD, Color32::WHITE),
            (&mut v.widgets.active, darker(PANEL_HI, 0.25), GOLD, Color32::WHITE),
            (&mut v.widgets.open, darker(PANEL_HI, 0.15), LINE, TEXT),
        ] {
            w.corner_radius = CornerRadius::same(8);
            w.weak_bg_fill = fill;
            w.bg_fill = fill;
            w.bg_stroke = Stroke::new(1.5, edge);
            w.fg_stroke = Stroke::new(1.5, text);
        }
        v.widgets.noninteractive.bg_stroke.width = 1.0;
        s.text_styles.insert(egui::TextStyle::Heading, display(23.0));
        s.text_styles.insert(egui::TextStyle::Button, bold(14.0));
    });
}

/// How a cel-shaded shape is painted.
#[derive(Clone, Copy)]
pub struct Cel {
    pub fill: Color32,
    /// A coloured line inside the ink outline (none: transparent).
    pub edge: Color32,
    pub radius: f32,
    /// How far it stands off the page: the depth of its hard shadow.
    pub lift: f32,
}

impl Cel {
    pub fn new(fill: Color32) -> Cel {
        Cel { fill, edge: Color32::TRANSPARENT, radius: 10.0, lift: 3.0 }
    }

    pub fn edge(self, edge: Color32) -> Cel {
        Cel { edge, ..self }
    }

    pub fn radius(self, radius: f32) -> Cel {
        Cel { radius, ..self }
    }

    pub fn lift(self, lift: f32) -> Cel {
        Cel { lift, ..self }
    }
}

/// An inked panel: hard shadow, outline, two flat tones and a highlight along the top.
pub fn cel_panel(p: &Painter, r: Rect, c: Cel) {
    let round = CornerRadius::from(c.radius);
    let outer = CornerRadius::from(c.radius + 2.0);
    if c.lift > 0.0 {
        p.rect_filled(r.expand(2.0).translate(vec2(0.0, c.lift)), outer, INK);
    }
    p.rect_filled(r.expand(2.0), outer, INK);
    p.rect_filled(r, round, c.fill);
    // The shaded lower part, with the panel's own corners.
    let low = Rect::from_min_max(pos2(r.min.x, r.min.y + r.height() * 0.58), r.max);
    if low.height() > 2.0 {
        let k = c.radius.min(low.height()) as u8;
        p.rect_filled(low, CornerRadius { nw: 0, ne: 0, sw: k, se: k }, darker(c.fill, 0.16));
    }
    if c.edge != Color32::TRANSPARENT {
        p.rect_stroke(r, round, Stroke::new(1.5, c.edge), StrokeKind::Inside);
    }
    let inset = if c.edge == Color32::TRANSPARENT { 2.0 } else { 3.5 };
    if r.width() > 2.0 * c.radius + 8.0 && r.height() > 14.0 {
        let y = r.min.y + inset;
        let (x0, x1) = (r.min.x + c.radius.max(4.0), r.max.x - c.radius.max(4.0));
        p.line_segment([pos2(x0, y), pos2(x1, y)], Stroke::new(1.5, lighter(c.fill, 0.3)));
    }
}

/// A frame for `egui::Frame::show`, in the same look (without the second tone).
pub fn cel_frame(fill: Color32) -> egui::Frame {
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(2.0, INK))
        .corner_radius(10.0)
        .inner_margin(10.0)
        .shadow(egui::Shadow { offset: [0, 3], blur: 0, spread: 0, color: INK })
}

/// What a button is for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    /// The one thing most people do next.
    Primary,
    Attack,
    Block,
    Good,
    /// Everything else.
    Quiet,
}

impl Tone {
    pub fn color(self) -> Color32 {
        match self {
            Tone::Primary => GOLD,
            Tone::Attack => ATTACK,
            Tone::Block => BLOCK,
            Tone::Good => GOOD,
            Tone::Quiet => PANEL_HI,
        }
    }
}

/// An inked button that sinks when pressed. Its height is `size.y` at least, its width what
/// the text needs or `size.x`. Greyed out where the `Ui` is disabled.
pub fn cel_button_sized(ui: &mut Ui, text: &str, tone: Tone, font: f32, min: Vec2) -> Response {
    // (Never wider than the panel it is on.)
    let room = (ui.max_rect().width() - font * 1.5 - 4.0).max(font * 3.0);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), display(font), Color32::PLACEHOLDER);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let galley = ui.painter().layout_job(job);
    let lift = if tone == Tone::Quiet { 2.0 } else { 3.0 };
    let size = vec2((galley.size().x + font * 1.5).max(min.x), (galley.size().y + font * 0.55).max(min.y));
    let (rect, resp) = ui.allocate_exact_size(size + vec2(4.0, 4.0 + lift), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), text));
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let base = if ui.is_enabled() { tone.color() } else { mix(tone.color(), PANEL, 0.7) };
    let down = resp.is_pointer_button_down_on();
    let fill = if down {
        darker(base, 0.18)
    } else if resp.hovered() {
        lighter(base, 0.18)
    } else {
        base
    };
    let drop = if down { lift } else { 0.0 };
    let body = Rect::from_min_size(rect.min + vec2(2.0, 2.0 + drop), size);
    let radius = (size.y * 0.3).min(10.0);
    cel_panel(ui.painter(), body, Cel::new(fill).radius(radius).lift(lift - drop));
    if resp.has_focus() {
        ui.painter().rect_stroke(body.expand(3.0), CornerRadius::from(radius + 3.0), Stroke::new(1.5, GOLD), StrokeKind::Outside);
    }
    let color = if ui.is_enabled() { text_on(base) } else { MUTED };
    ui.painter().galley(body.center() - galley.size() * 0.5, galley, color);
    resp
}

pub fn cel_button(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let touch = ui.spacing().interact_size.y;
    cel_button_sized(ui, text, tone, 16.0, vec2(0.0, touch.max(26.0)))
}

/// A small rounded label ("Commander", "3 left").
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), label(13.0), text_on(color));
    let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(14.0, 6.0), Sense::hover());
    let body = rect.shrink(1.5);
    ui.painter().rect(body, CornerRadius::from(body.height() / 2.0), color, Stroke::new(1.5, INK), StrokeKind::Outside);
    ui.painter().galley(rect.center() - galley.size() * 0.5, galley, text_on(color));
    resp
}

/// A slanted banner with a title on it ("YOUR TURN").
pub fn ribbon(p: &Painter, r: Rect, text: &str, color: Color32, size: f32) {
    let k = (r.height() * 0.45).min(r.width() * 0.2);
    let shape = |r: Rect| {
        vec![
            pos2(r.min.x + k, r.min.y),
            pos2(r.max.x, r.min.y),
            pos2(r.max.x - k, r.max.y),
            pos2(r.min.x, r.max.y),
        ]
    };
    let fill = |pts, c| egui::Shape::convex_polygon(pts, c, Stroke::NONE);
    p.add(fill(shape(r.expand(3.0).translate(vec2(0.0, 4.0))), INK.gamma_multiply(color.a() as f32 / 255.0)));
    p.add(fill(shape(r), color));
    // The shaded lower part keeps the slant.
    let y = r.min.y + r.height() * 0.6;
    let at = |y: f32| k * (1.0 - (y - r.min.y) / r.height());
    p.add(fill(
        vec![
            pos2(r.min.x + at(y), y),
            pos2(r.max.x - k + at(y), y),
            pos2(r.max.x - k, r.max.y),
            pos2(r.min.x, r.max.y),
        ],
        darker(color, 0.18).gamma_multiply(color.a() as f32 / 255.0),
    ));
    p.text(r.center(), Align2::CENTER_CENTER, text, display(size), text_on(color));
}

/// Text with an ink outline, readable on any picture.
pub fn inked_text(p: &Painter, at: egui::Pos2, align: Align2, text: &str, font: FontId, color: Color32) -> Rect {
    let w = (font.size * 0.07).clamp(1.0, 2.5);
    let ink = INK.gamma_multiply(color.a() as f32 / 255.0);
    for (x, y) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0), (-0.7, -0.7), (0.7, -0.7), (-0.7, 0.7), (0.7, 1.4)] {
        p.text(at + vec2(x, y) * w, align, text, font.clone(), ink);
    }
    p.text(at, align, text, font, color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_reads_on_every_tone() {
        assert_eq!(text_on(GOLD), INK);
        assert_eq!(text_on(PANEL_HI), Color32::WHITE);
        assert_eq!(mix(INK, Color32::WHITE, 1.0), Color32::WHITE);
    }

    /// Every font family exists once installed (egui panics on an unknown one).
    #[test]
    fn the_fonts_are_there() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            ui.label(title("Your turn", 30.0));
            cel_button(ui, "End turn", Tone::Primary);
            chip(ui, "Commander", VIOLET);
            ribbon(ui.painter(), Rect::from_min_size(pos2(0.0, 0.0), vec2(200.0, 40.0)), "Attack", ATTACK, 24.0);
            for f in [bold(12.0), label(12.0), display(12.0)] {
                for c in "Aé›×▾★✓".chars() {
                    assert!(ui.fonts_mut(|x| x.has_glyph(&f, c)), "{c} in {f:?}");
                }
            }
        });
        // (Nothing draws it.)
        out.textures_delta.clear();
    }
}
