//! A permanent on the table: its art in an inked frame of the card's colour, with only what
//! matters in play on it (name, power and toughness, counters, a few keywords). The whole
//! card is one hover or tap away.

use super::*;
use crate::gui::theme::{self, CYAN, GOLD, INK};
use egui::epaint::RectShape;
use egui::{Painter, TextureId};

/// Height of a tile for its width.
pub(super) const TILE_RATIO: f32 = 1.16;
/// How far a tapped card leans (radians).
pub(super) const TAPPED: f32 = 0.16;

/// White, blue, black, red, green.
const COLORS: [Color32; 5] = [
    Color32::from_rgb(246, 226, 158),
    Color32::from_rgb(56, 136, 238),
    Color32::from_rgb(128, 98, 168),
    Color32::from_rgb(236, 84, 58),
    Color32::from_rgb(62, 178, 94),
];

/// A card's colour as its frame on the table shows it.
pub(in crate::gui) fn tone(card: &Card) -> Color32 {
    if card.is_land() {
        // Earth, tinted by the one colour it is for.
        let id = card.identity();
        let earth = Color32::from_rgb(156, 128, 98);
        return match (id.count(), id.indices().next()) {
            (1, Some(k)) => theme::mix(earth, COLORS[k.min(4)], 0.45),
            _ => earth,
        };
    }
    let id = card.cost_colors();
    let id = if id.is_empty() { card.identity() } else { id };
    match (id.count(), id.indices().next()) {
        (0, _) | (_, None) => Color32::from_rgb(146, 162, 190),
        (1, Some(k)) => COLORS[k.min(4)],
        _ => Color32::from_rgb(240, 190, 70),
    }
}

/// The part of a card scan that is its art, cut to a shape `aspect` wide for its height.
pub(in crate::gui) fn art_uv(aspect: f32) -> Rect {
    // In a scan 63 x 88 units big.
    let art = Rect::from_min_max(pos2(0.085, 0.118), pos2(0.915, 0.548));
    let (w, h) = (art.width() * 63.0, art.height() * 88.0);
    let size = if w / h > aspect { vec2(h * aspect, h) } else { vec2(w, w / aspect) };
    // Faces sit a little above the middle.
    let c = pos2(art.center().x, art.min.y + (size.y / 88.0) / 2.0 + (art.height() - size.y / 88.0) * 0.3);
    Rect::from_center_size(c, vec2(size.x / 63.0, size.y / 88.0))
}

/// Art cut into a rounded rectangle, leaning by `angle` about `pivot`; without a picture,
/// the card's colour in cel shades with its initial.
#[allow(clippy::too_many_arguments)]
pub(in crate::gui) fn paint_art(
    p: &Painter,
    rect: Rect,
    radius: f32,
    angle: f32,
    pivot: Pos2,
    image: Option<TextureId>,
    card: &Card,
    tint: Color32,
) {
    match image {
        Some(t) => {
            let s = RectShape::filled(rect, CornerRadius::from(radius), tint)
                .with_texture(t, art_uv(rect.width() / rect.height()))
                .with_angle_and_pivot(angle, pivot);
            p.add(s);
        }
        None => {
            let c = tone(card);
            let fill = |r: Rect, k: f32, c: Color32| {
                p.add(RectShape::filled(r, CornerRadius::from(k), c).with_angle_and_pivot(angle, pivot));
            };
            fill(rect, radius, theme::darker(c, 0.62));
            let low = Rect::from_min_max(pos2(rect.min.x, rect.center().y), rect.max);
            fill(low, radius, theme::darker(c, 0.74));
            let initial: String = card.name.chars().next().into_iter().collect();
            p.text(rect.center(), Align2::CENTER_CENTER, initial, theme::display(rect.height() * 0.62), theme::darker(c, 0.25));
        }
    }
}

/// Everything a tile shows.
pub(super) struct Tile<'a> {
    pub card: &'a Card,
    pub perm: &'a PermView,
    pub image: Option<TextureId>,
    /// How many alike it stands for.
    pub count: usize,
    pub angle: f32,
    /// What it can do or is doing: a glow.
    pub glow: Option<Color32>,
    /// A word across its top ("> P2", "x Smaug").
    pub label: Option<(String, Color32)>,
    pub hovered: bool,
    /// Yours: a creature that can't attack yet says so.
    pub mine: bool,
    pub time: f32,
}

/// Short words for the keywords that decide combat, most telling first.
fn keyword_chips(keywords: &str) -> Vec<(&'static str, Color32)> {
    let k = keywords.to_lowercase();
    [
        ("flying", "FLY", Color32::from_rgb(150, 210, 255)),
        ("deathtouch", "DTH", Color32::from_rgb(190, 140, 255)),
        ("double strike", "DBL", Color32::from_rgb(255, 170, 90)),
        ("first strike", "1ST", Color32::from_rgb(255, 200, 120)),
        ("trample", "TRM", Color32::from_rgb(140, 230, 130)),
        ("lifelink", "LNK", Color32::from_rgb(255, 236, 170)),
        ("reach", "RCH", Color32::from_rgb(170, 220, 150)),
        ("menace", "MEN", Color32::from_rgb(255, 130, 110)),
        ("indestructible", "IND", Color32::from_rgb(230, 230, 240)),
        ("hexproof", "HEX", Color32::from_rgb(140, 220, 220)),
        ("vigilance", "VIG", Color32::from_rgb(250, 240, 190)),
    ]
    .into_iter()
    .filter(|(w, _, _)| k.contains(w))
    .map(|(_, s, c)| (s, c))
    .collect()
}

/// Text cut to a width, with an ellipsis.
pub(in crate::gui) fn elide(p: &Painter, text: &str, font: FontId, color: Color32, width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    p.layout_job(job)
}

pub(super) fn paint_tile(p: &Painter, r: Rect, t: &Tile) {
    let w = r.width();
    let x = t.perm;
    let c = tone(t.card);
    let radius = (w * 0.09).clamp(3.0, 10.0);
    let mid = r.center();
    let line = (w * 0.028).clamp(1.2, 3.0);
    let flat = |r: Rect, k: f32, c: Color32| {
        p.add(RectShape::filled(r, CornerRadius::from(k), c).with_angle_and_pivot(t.angle, mid));
    };
    // The rest of a stack, behind.
    for k in (1..t.count.min(4)).rev() {
        let o = r.translate(vec2(k as f32 * w * 0.05, -(k as f32) * w * 0.05));
        flat(o.expand(line), radius + line, INK);
        flat(o, radius, theme::darker(c, 0.35));
    }
    // A flier's shadow falls further away.
    let high = x.keywords.to_lowercase().contains("flying");
    let drop = if high { w * 0.1 } else { w * 0.045 };
    flat(r.expand(line).translate(vec2(drop * 0.4, drop)), radius + line, Color32::from_black_alpha(if high { 110 } else { 170 }));
    if let Some(g) = t.glow {
        gfx::aura(p, r, radius, t.angle, g, 1.0, t.time);
        flat(r.expand(line + 1.6), radius + line + 1.6, g);
    }
    flat(r.expand(line), radius + line, INK);
    // Frame in two tones, a light edge on top.
    flat(r, radius, c);
    let low = Rect::from_min_max(pos2(r.min.x, r.min.y + r.height() * 0.55), r.max);
    flat(low, radius, theme::darker(c, 0.28));
    let edge = (w * 0.045).clamp(1.5, 5.0);
    let art = r.shrink(edge);
    flat(art.expand(line * 0.5), radius * 0.7, INK);
    let tint = if x.tapped {
        Color32::from_gray(128)
    } else if t.hovered {
        Color32::WHITE
    } else {
        Color32::from_gray(238)
    };
    paint_art(p, art, radius * 0.6, t.angle, mid, t.image, t.card, tint);

    // Name: a dark band along the top, where it can be read.
    let turn = egui::emath::Rot2::from_angle(t.angle);
    let at = |q: Pos2| mid + turn * (q - mid);
    let text = |g: std::sync::Arc<egui::Galley>, q: Pos2, c: Color32| {
        p.add(egui::epaint::TextShape::new(at(q), g, c).with_angle(t.angle));
    };
    if w >= 58.0 {
        let size = (w * 0.125).clamp(9.5, 15.0);
        let band = Rect::from_min_size(art.min, vec2(art.width(), size * 1.32));
        flat(band, radius * 0.5, Color32::from_rgba_unmultiplied(9, 10, 22, 205));
        let short = x.name.split(", ").next().unwrap_or(&x.name).trim_end_matches(" token");
        let g = elide(p, short, theme::label(size), Color32::WHITE, band.width() - 6.0);
        let q = band.left_center() + vec2(4.0, -g.size().y / 2.0);
        text(g, q, if x.tapped { Color32::from_gray(190) } else { Color32::WHITE });
    }

    // A plate in ink with a number on it.
    let plate = |center: Pos2, words: &str, size: f32, fill: Color32, ink: Color32| -> Rect {
        let g = p.layout_no_wrap(words.to_string(), theme::display(size), ink);
        let s = vec2((g.size().x + size * 0.55).max(size * 1.15), size * 1.12);
        let b = Rect::from_center_size(center, s);
        let k = size * 0.3;
        p.rect_filled(b.expand(1.8).translate(vec2(0.0, 1.0)), CornerRadius::from(k + 1.8), INK);
        p.rect_filled(b, CornerRadius::from(k), fill);
        p.rect_filled(
            Rect::from_min_max(pos2(b.min.x, b.center().y), b.max),
            CornerRadius::from(k),
            theme::darker(fill, 0.16),
        );
        p.galley(b.center() - g.size() / 2.0, g, ink);
        b
    };
    let big = (w * 0.23).clamp(11.0, 26.0);
    let left = x.t - x.damage.max(0);
    if x.creature {
        // Green above what is printed, red when hurt.
        let base = |s: &Option<String>| s.as_deref().and_then(|s| s.parse::<i16>().ok());
        let more = base(&t.card.power).is_some_and(|b| x.p > b) || base(&t.card.toughness).is_some_and(|b| x.t > b);
        let fill = if x.damage > 0 {
            Color32::from_rgb(255, 128, 112)
        } else if more && !x.token {
            Color32::from_rgb(150, 236, 140)
        } else {
            Color32::from_rgb(240, 240, 248)
        };
        let words = format!("{}/{}", x.p, left);
        plate(at(r.right_bottom() - vec2(big * 0.75, big * 0.35)), &words, big, fill, INK);
    }
    if x.planeswalker {
        let c = at(r.center_bottom() - vec2(0.0, big * 0.3));
        plate(c, &x.loyalty.to_string(), big, Color32::from_rgb(70, 60, 120), Color32::WHITE);
    }
    // Counters and the commander's star, along the right edge under the name.
    let small = (w * 0.15).clamp(9.0, 17.0);
    let mut y = r.min.y + if w >= 58.0 { w * 0.17 } else { 0.0 } + small * 0.9;
    let mut mark = |words: &str, fill: Color32, ink: Color32| {
        plate(at(pos2(r.max.x - small * 0.55, y)), words, small, fill, ink);
        y += small * 1.35;
    };
    if x.commander {
        mark("★", GOLD, INK);
    }
    if x.counters != 0 {
        let good = x.counters > 0;
        mark(&format!("{:+}", x.counters), if good { theme::GOOD } else { theme::BAD }, INK);
    }
    if x.other_counters > 0 {
        mark(&x.other_counters.to_string(), Color32::from_rgb(190, 170, 255), INK);
    }
    // Keywords, up the left side from the bottom.
    if w >= 74.0 && x.creature {
        let size = (w * 0.1).clamp(9.0, 12.0);
        let mut b = r.max.y - edge - size * 0.8;
        for (k, c) in keyword_chips(&x.keywords).into_iter().take(3) {
            let g = p.layout_no_wrap(k.to_string(), theme::label(size), c);
            let chip = Rect::from_min_size(pos2(r.min.x + edge + 1.0, b - size * 0.6), g.size() + vec2(6.0, 0.0));
            flat(chip, 3.0, Color32::from_rgba_unmultiplied(9, 10, 22, 215));
            text(g, chip.min + vec2(3.0, 0.0), c);
            b -= size * 1.45;
        }
    }
    // Can't attack yet: a slow spiral.
    if x.sick && t.mine && !x.tapped {
        let c = at(r.center() + vec2(0.0, w * 0.06));
        let s = w * 0.16;
        let pts: Vec<Pos2> = (0..34)
            .map(|k| {
                let f = k as f32 / 33.0;
                let a = f * 11.0 - t.time * 0.8;
                c + vec2(a.cos(), a.sin()) * s * f
            })
            .collect();
        p.add(egui::Shape::line(pts.clone(), Stroke::new(w * 0.055, INK)));
        p.add(egui::Shape::line(pts, Stroke::new(w * 0.026, CYAN)));
    }
    if t.count > 1 {
        plate(at(r.right_bottom() - vec2(big * 0.6, big * 0.4)), &format!("×{}", t.count), big * 0.9, GOLD, INK);
    }
    if let Some((words, c)) = &t.label {
        let size = (w * 0.17).clamp(10.0, 18.0);
        let g = elide(p, words, theme::display(size), theme::text_on(*c), w - 8.0);
        let b = Rect::from_center_size(at(r.center()), g.size() + vec2(size * 0.8, 2.0));
        p.rect_filled(b.expand(2.0), CornerRadius::from(6.0), INK);
        p.rect_filled(b, CornerRadius::from(5.0), *c);
        p.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
    }
}

/// Places `n` tiles in a box, as big as fits (up to `max_w`), in one to three rows, centred.
/// Returns their rectangles. Tiles too many for `min_w` overlap.
pub(super) fn place(area: Rect, n: usize, max_w: f32, min_w: f32, gap: f32) -> Vec<Rect> {
    if n == 0 || !area.is_positive() {
        return Vec::new();
    }
    let fit = |rows: usize| {
        let per = n.div_ceil(rows) as f32;
        let w = (area.width() - gap * (per - 1.0)) / per;
        let h = (area.height() - gap * (rows as f32 - 1.0)) / rows as f32;
        w.min(h / TILE_RATIO).min(max_w)
    };
    let rows = (1..=3).rev().max_by(|&a, &b| fit(a).total_cmp(&fit(b))).unwrap_or(1);
    let (w, rows) = if fit(rows) >= min_w { (fit(rows), rows) } else { (min_w, ((area.height() / (min_w * TILE_RATIO)) as usize).clamp(1, 3)) };
    let per = n.div_ceil(rows);
    let h = w * TILE_RATIO;
    let tall = rows as f32 * h + (rows as f32 - 1.0) * gap;
    let y0 = area.center().y - tall / 2.0;
    (0..n)
        .map(|k| {
            let (row, col) = (k / per, k % per);
            let here = if (row + 1) * per <= n { per } else { n - row * per };
            let step = (w + gap).min(if here > 1 { (area.width() - w) / (here as f32 - 1.0) } else { f32::INFINITY });
            let wide = step * (here as f32 - 1.0) + w;
            Rect::from_min_size(
                pos2(area.center().x - wide / 2.0 + col as f32 * step, y0 + row as f32 * (h + gap)),
                vec2(w, h),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_stay_in_their_box() {
        let area = Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 130.0));
        for n in 1..40 {
            let r = place(area, n, 110.0, 24.0, 6.0);
            assert_eq!(r.len(), n);
            for x in &r {
                assert!(area.expand(1.0).contains_rect(*x), "{n}: {x:?}");
            }
        }
    }

    #[test]
    fn art_is_cut_from_inside_the_picture() {
        for a in [0.5, 0.86, 1.0, 1.4, 3.0] {
            let r = art_uv(a);
            assert!(r.min.x > 0.08 && r.max.x < 0.92 && r.min.y > 0.11 && r.max.y < 0.55, "{r:?}");
            assert!((r.width() * 63.0 / (r.height() * 88.0) - a).abs() < 0.01);
        }
    }
}
