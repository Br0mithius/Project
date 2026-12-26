//! Cel-shaded drawing on egui's painter: flat shapes with a dark outline, spiky bursts,
//! puffs in two tones, tapered streaks, and cards turned to any angle. Everything goes into
//! one mesh until a picture or text comes between, so a busy frame stays a few draw calls.

use super::super::play::anchors::Look;
use eframe::egui;
use egui::epaint::Vertex;
use egui::{Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, TextureId, Vec2, pos2, vec2};
use std::f32::consts::TAU;

pub use super::super::theme::INK;
use super::super::theme::display;

/// A number in 0..1 from a seed: the same scatter every frame.
pub fn rnd(seed: u32, k: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ k.wrapping_mul(0x85EB_CA6B).wrapping_add(0x1234_5677);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

pub fn unit(t: f32) -> f32 {
    t.clamp(0.0, 1.0)
}

/// Fast, then settling.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - unit(t)).powi(3)
}

/// Gathering speed.
pub fn ease_in(t: f32) -> f32 {
    unit(t).powi(3)
}

pub fn smooth(t: f32) -> f32 {
    let t = unit(t);
    t * t * (3.0 - 2.0 * t)
}

/// Past the mark and back to it.
pub fn overshoot(t: f32) -> f32 {
    let t = unit(t) - 1.0;
    1.0 + 2.7 * t * t * t + 1.7 * t * t
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = unit(t);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}

/// Light added to what lies under it.
pub fn light(c: Color32, a: f32) -> Color32 {
    let a = unit(a);
    let l = |x: u8| (x as f32 * a) as u8;
    Color32::from_rgba_premultiplied(l(c.r()), l(c.g()), l(c.b()), 0)
}

pub fn dir(angle: f32) -> Vec2 {
    vec2(angle.cos(), angle.sin())
}

fn turn(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    vec2(v.x * c - v.y * s, v.x * s + v.y * c)
}

/// A card somewhere between two places.
#[derive(Clone, Copy)]
pub struct Pose {
    pub center: Pos2,
    pub size: Vec2,
    pub angle: f32,
    pub alpha: f32,
    /// 0: the tile the table shows (`Look::tile`, a part of the card's scan); 1: the whole card.
    pub whole: f32,
}

impl Pose {
    pub fn on(r: Rect) -> Pose {
        Pose { center: r.center(), size: r.size(), angle: 0.0, alpha: 1.0, whole: 0.0 }
    }

    /// A point of the card, both coordinates 0..1.
    fn at(&self, u: f32, v: f32) -> Pos2 {
        self.center + turn(vec2((u - 0.5) * self.size.x, (v - 0.5) * self.size.y), self.angle)
    }

    /// The part of the card's picture it shows.
    fn window(&self, face: &Look) -> Rect {
        let all = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        face.tile.map_or(all, |t| t.lerp_towards(&all, unit(self.whole)))
    }

    fn corners(&self, grow: f32) -> [Pos2; 4] {
        let big = Pose { size: self.size + Vec2::splat(2.0 * grow), ..*self };
        [big.at(0.0, 0.0), big.at(1.0, 0.0), big.at(1.0, 1.0), big.at(0.0, 1.0)]
    }
}

pub struct Ink<'a> {
    pub painter: &'a Painter,
    mesh: Mesh,
}

impl<'a> Ink<'a> {
    pub fn new(painter: &'a Painter) -> Ink<'a> {
        Ink { painter, mesh: Mesh::default() }
    }

    pub fn flush(&mut self) {
        if !self.mesh.is_empty() {
            self.painter.add(Shape::mesh(std::mem::take(&mut self.mesh)));
        }
    }

    fn v(&mut self, p: Pos2, c: Color32) -> u32 {
        self.mesh.colored_vertex(p, c);
        self.mesh.vertices.len() as u32 - 1
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.mesh.add_triangle(a, b, c);
        self.mesh.add_triangle(a, c, d);
    }

    /// A shape every point of which can be seen from `c`, with a soft pixel at its edge.
    pub fn fan(&mut self, c: Pos2, pts: &[Pos2], inside: Color32, edge: Color32) {
        if pts.len() < 3 || inside == Color32::TRANSPARENT && edge == Color32::TRANSPARENT {
            return;
        }
        let m = self.v(c, inside);
        let n = pts.len() as u32;
        for &p in pts {
            self.v(p, edge);
            self.v(p + (p - c).normalized(), Color32::TRANSPARENT);
        }
        for k in 0..n {
            let (i, j) = (m + 1 + 2 * k, m + 1 + 2 * ((k + 1) % n));
            self.mesh.add_triangle(m, i, j);
            self.quad(i, i + 1, j + 1, j);
        }
    }

    /// The same shape with an ink outline `w` wide.
    pub fn inked(&mut self, c: Pos2, pts: &[Pos2], fill: Color32, w: f32) {
        let a = fill.a() as f32 / 255.0;
        let out: Vec<Pos2> = pts.iter().map(|&p| p + (p - c).normalized() * w).collect();
        self.fan(c, &out, INK.gamma_multiply(a), INK.gamma_multiply(a));
        self.fan(c, pts, fill, fill);
    }

    fn round(c: Pos2, r: f32) -> Vec<Pos2> {
        let n = ((r * 0.9) as usize).clamp(8, 40);
        (0..n).map(|k| c + dir(TAU * k as f32 / n as f32) * r).collect()
    }

    pub fn disc(&mut self, c: Pos2, r: f32, col: Color32) {
        self.fan(c, &Self::round(c, r), col, col);
    }

    /// A soft light around a point.
    pub fn glow(&mut self, c: Pos2, r: f32, col: Color32, a: f32) {
        self.fan(c, &Self::round(c, r), light(col, a), Color32::TRANSPARENT);
    }

    /// A ball of smoke or light in two flat tones, inked.
    pub fn puff(&mut self, c: Pos2, r: f32, lit: Color32, dark: Color32, ink: f32) {
        if r < 0.5 {
            return;
        }
        self.inked(c, &Self::round(c, r), dark, ink);
        let l = c + vec2(-0.2, -0.22) * r;
        self.fan(l, &Self::round(l, r * 0.7), lit, lit);
    }

    /// Smoke or dust: puffs that run together inside one ink outline.
    pub fn cloud(&mut self, puffs: &[(Pos2, f32)], lit: Color32, dark: Color32, ink: f32) {
        let a = lit.a() as f32 / 255.0;
        for (grow, col) in [(ink, INK.gamma_multiply(a)), (0.0, dark)] {
            for &(c, r) in puffs.iter().filter(|p| p.1 > 0.5) {
                self.disc(c, r + grow, col);
            }
        }
        for &(c, r) in puffs.iter().filter(|p| p.1 > 0.5) {
            self.disc(c + vec2(-0.2, -0.28) * r, r * 0.68, lit);
        }
    }

    /// A ring, `w` wide.
    pub fn ring(&mut self, c: Pos2, r: f32, w: f32, col: Color32) {
        if r < 1.0 || w < 0.2 {
            return;
        }
        let n = ((r * 0.6) as u32).clamp(16, 72);
        let first = self.mesh.vertices.len() as u32;
        for k in 0..n {
            let d = dir(TAU * k as f32 / n as f32);
            for (off, on) in [(-w / 2.0 - 1.0, false), (-w / 2.0, true), (w / 2.0, true), (w / 2.0 + 1.0, false)] {
                self.v(c + d * (r + off).max(0.0), if on { col } else { Color32::TRANSPARENT });
            }
        }
        for k in 0..n {
            let (i, j) = (first + 4 * k, first + 4 * ((k + 1) % n));
            for s in 0..3 {
                self.quad(i + s, i + s + 1, j + s + 1, j + s);
            }
        }
    }

    /// A ring between two ink lines.
    pub fn inked_ring(&mut self, c: Pos2, r: f32, w: f32, col: Color32) {
        self.ring(c, r, w + 4.0, INK.gamma_multiply(col.a() as f32 / 255.0));
        self.ring(c, r, w, col);
    }

    /// A streak from a point (`w` wide) to a tip.
    pub fn spike(&mut self, from: Pos2, tip: Pos2, w: f32, col: Color32) {
        let d = tip - from;
        if d.length() < 0.5 {
            return;
        }
        let side = vec2(-d.y, d.x).normalized() * w / 2.0;
        let mid = from + d * 0.25;
        self.fan(mid, &[from, mid + side, tip, mid - side], col, col);
    }

    /// The points of a comic burst: `n` uneven spikes.
    pub fn star(c: Pos2, r: f32, inner: f32, n: u32, turned: f32, seed: u32) -> Vec<Pos2> {
        (0..2 * n)
            .map(|k| {
                let a = turned + TAU * (k as f32 + 0.35 * (rnd(seed, k) - 0.5)) / (2 * n) as f32;
                let len = if k % 2 == 0 { r * (0.72 + 0.28 * rnd(seed ^ 77, k)) } else { r * inner };
                c + dir(a) * len
            })
            .collect()
    }

    /// Hits: an inked star, hot at the edge and white in the middle.
    pub fn burst(&mut self, c: Pos2, r: f32, seed: u32, hot: Color32, mid: Color32, a: f32) {
        let n = 11;
        let ink = (r * 0.07).clamp(1.5, 5.0);
        for (k, (scale, col)) in [(1.0, hot), (0.7, mid), (0.4, Color32::WHITE)].into_iter().enumerate() {
            let pts = Self::star(c, r * scale, 0.55, n, 0.3 * k as f32, seed + k as u32);
            if k == 0 {
                self.inked(c, &pts, col.gamma_multiply(a), ink);
            } else {
                self.fan(c, &pts, col.gamma_multiply(a), col.gamma_multiply(a));
            }
        }
    }

    /// Straight lines racing out from (or into) a point, as in a comic panel.
    pub fn speed_lines(&mut self, c: Pos2, near: f32, far: f32, n: u32, seed: u32, col: Color32) {
        for k in 0..n {
            let a = TAU * (k as f32 + rnd(seed, k)) / n as f32;
            let from = near * (1.0 + 0.5 * rnd(seed ^ 5, k));
            let w = 3.0 + 9.0 * rnd(seed ^ 9, k);
            let (base, d) = (c + dir(a) * far, dir(a));
            let side = vec2(-d.y, d.x) * w;
            let mid = base - d * (far - from) * 0.3;
            self.fan(mid, &[base + side, c + d * from, base - side], col, col);
        }
    }

    /// Dots that grow towards the bottom of `r`, for the shaded side of a panel.
    pub fn halftone(&mut self, r: Rect, step: f32, col: Color32) {
        let (nx, ny) = ((r.width() / step) as i32, (r.height() / (step * 0.87)) as i32);
        for y in 0..=ny {
            let size = step * 0.52 * y as f32 / ny.max(1) as f32;
            if size < 0.6 {
                continue;
            }
            for x in 0..=nx {
                let off = if y % 2 == 0 { 0.0 } else { step / 2.0 };
                let c = r.min + vec2(x as f32 * step + off, y as f32 * step * 0.87);
                if r.contains(c) {
                    let hex: [Pos2; 6] = std::array::from_fn(|k| c + dir(TAU * k as f32 / 6.0) * size);
                    self.fan(c, &hex, col, col);
                }
            }
        }
    }

    /// A slanted band across `r` with ink above and below.
    pub fn band(&mut self, r: Rect, slant: f32, top: Color32, bottom: Color32, ink: f32) {
        let quad = |r: Rect| {
            let s = slant * r.height() / 2.0;
            [r.left_top() + vec2(s, 0.0), r.right_top() + vec2(s, 0.0), r.right_bottom() - vec2(s, 0.0), r.left_bottom() - vec2(s, 0.0)]
        };
        let a = top.a() as f32 / 255.0;
        let edge = INK.gamma_multiply(a);
        self.fan(r.center(), &quad(r.expand(ink)), edge, edge);
        self.fan(r.center(), &quad(r), bottom, bottom);
        let mut upper = r;
        upper.max.y = r.min.y + r.height() * 0.55;
        let mut q = quad(upper);
        // The upper half leans with the whole band.
        let s = slant * (r.height() - upper.height()) / 2.0;
        q.iter_mut().for_each(|p| p.x += s);
        self.fan(q[0] + (q[2] - q[0]) / 2.0, &q, top, top);
    }

    fn textured(&mut self, tex: TextureId, tris: &[[(Pos2, Pos2); 3]], col: Color32) {
        self.flush();
        let mut m = Mesh::with_texture(tex);
        for t in tris {
            let i = m.vertices.len() as u32;
            m.vertices.extend(t.iter().map(|&(pos, uv)| Vertex { pos, uv, color: col }));
            m.add_triangle(i, i + 1, i + 2);
        }
        self.painter.add(Shape::mesh(m));
    }

    /// A card, face up, with a hard shadow `lift` below it and an ink edge.
    pub fn card(&mut self, p: Pose, face: &Look, lift: f32) {
        let ink = (p.size.x * 0.035).clamp(1.5, 5.0);
        if lift > 0.5 {
            let s = Pose { center: p.center + vec2(lift * 0.5, lift), ..p };
            let c = Color32::from_black_alpha(110).gamma_multiply(p.alpha);
            self.fan(s.center, &s.corners(0.0), c, c);
        }
        let edge = INK.gamma_multiply(p.alpha);
        self.fan(p.center, &p.corners(ink), edge, edge);
        match face.image {
            Some(tex) => {
                let q = p.corners(0.0);
                let r = p.window(face);
                let uv = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
                let t = |a: usize, b: usize, c: usize| [(q[a], uv[a]), (q[b], uv[b]), (q[c], uv[c])];
                self.textured(tex, &[t(0, 1, 2), t(0, 2, 3)], Color32::WHITE.gamma_multiply(p.alpha));
            }
            None => self.plain_face(p, face),
        }
    }

    /// A card without a picture: its frame, a darker window for the art, a text box.
    fn plain_face(&mut self, p: Pose, face: &Look) {
        let a = p.alpha;
        let part = |x0: f32, y0: f32, x1: f32, y1: f32| [p.at(x0, y0), p.at(x1, y0), p.at(x1, y1), p.at(x0, y1)];
        let dark = mix(face.color, INK, 0.5).gamma_multiply(a);
        let (tint, pale) = (face.color.gamma_multiply(a), mix(face.color, Color32::WHITE, 0.75).gamma_multiply(a));
        for (q, c) in [
            (part(0.0, 0.0, 1.0, 1.0), tint),
            (part(0.08, 0.13, 0.92, 0.52), dark),
            (part(0.08, 0.62, 0.92, 0.94), pale),
        ] {
            let m = q[0] + (q[2] - q[0]) / 2.0;
            self.fan(m, &q, c, c);
        }
    }

    /// A card's back: dark blue with a gold star, in ink.
    pub fn back(&mut self, p: Pose, lift: f32) {
        let ink = (p.size.x * 0.04).clamp(1.5, 4.0);
        let a = p.alpha;
        if lift > 0.5 {
            let s = Pose { center: p.center + vec2(lift * 0.5, lift), ..p };
            let c = Color32::from_black_alpha(110).gamma_multiply(a);
            self.fan(s.center, &s.corners(0.0), c, c);
        }
        let layers = [
            (ink, INK),
            (0.0, Color32::from_rgb(38, 44, 92)),
            (-p.size.x * 0.09, Color32::from_rgb(66, 78, 150)),
        ];
        for (grow, c) in layers {
            self.fan(p.center, &p.corners(grow), c.gamma_multiply(a), c.gamma_multiply(a));
        }
        let star: Vec<Pos2> = (0..8)
            .map(|k| {
                let r = p.size.x * if k % 2 == 0 { 0.3 } else { 0.11 };
                p.center + dir(p.angle + TAU * k as f32 / 8.0) * r
            })
            .collect();
        self.inked(p.center, &star, Color32::from_rgb(240, 196, 88).gamma_multiply(a), ink * 0.7);
    }

    /// The card broken into pieces that fly apart as `t` goes to 1.
    pub fn shards(&mut self, p: Pose, face: &Look, t: f32, seed: u32) {
        const NX: usize = 3;
        const NY: usize = 4;
        let node = |i: usize, j: usize| -> (f32, f32) {
            let k = (j * (NX + 1) + i) as u32;
            let edge = |i: usize, n: usize, r: f32| {
                let j = if i == 0 || i == n { 0.0 } else { (r - 0.5) * 0.7 };
                (i as f32 + j) / n as f32
            };
            (edge(i, NX, rnd(seed, k)), edge(j, NY, rnd(seed ^ 31, k)))
        };
        let alpha = p.alpha * (1.0 - ease_in(t));
        let uv = p.window(face);
        let mut under = Vec::new();
        let mut tris = Vec::new();
        for j in 0..NY {
            for i in 0..NX {
                let q = [node(i, j), node(i + 1, j), node(i + 1, j + 1), node(i, j + 1)];
                for (n, c) in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]].into_iter().enumerate() {
                    let k = ((j * NX + i) * 2 + n) as u32;
                    let m = c.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0 / 3.0, a.1 + b.1 / 3.0));
                    let home = p.at(m.0, m.1);
                    let out = (home - p.center) * 1.5
                        + vec2(rnd(seed ^ 3, k) - 0.5, rnd(seed ^ 4, k) - 0.7) * p.size.x * 1.1;
                    let at = home + out * ease_out(t) + vec2(0.0, p.size.y * 0.9 * t * t);
                    let spin = (rnd(seed ^ 6, k) - 0.5) * 5.0 * t;
                    let small = 1.0 - 0.45 * t;
                    let pts: [Pos2; 3] = std::array::from_fn(|v| at + turn(p.at(c[v].0, c[v].1) - home, spin) * small);
                    under.push((at, pts));
                    tris.push(std::array::from_fn(|v| (pts[v], uv.lerp_inside(vec2(c[v].0, c[v].1)))));
                }
            }
        }
        let ink = INK.gamma_multiply(alpha);
        for (c, pts) in &under {
            let big = pts.map(|v| v + (v - *c).normalized() * 2.0);
            self.fan(*c, &big, ink, ink);
        }
        match face.image {
            Some(tex) => self.textured(tex, &tris, Color32::WHITE.gamma_multiply(alpha)),
            None => {
                for (k, (c, pts)) in under.iter().enumerate() {
                    let col = mix(face.color, INK, 0.45 * rnd(seed ^ 8, k as u32)).gamma_multiply(alpha);
                    self.fan(*c, pts, col, col);
                }
            }
        }
    }

    /// Big words with an ink outline. Laid out at one size and scaled as a picture, so a
    /// growing number doesn't fill the font texture with every size on its way.
    pub fn words(&mut self, c: Pos2, text: &str, size: f32, scale: f32, angle: f32, col: Color32) {
        let a = col.a() as f32 / 255.0;
        if a <= 0.01 || scale <= 0.01 {
            return;
        }
        self.flush();
        let font = display(size);
        let galley = self.painter.layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER);
        let half = Align2::CENTER_CENTER.anchor_size(Pos2::ZERO, galley.size()).min.to_vec2();
        let w = (size * 0.075).max(1.5);
        let put = |off: Vec2, col: Color32| {
            let mut s = egui::epaint::TextShape::new(Pos2::ZERO, galley.clone(), col);
            s.override_text_color = Some(col);
            s.angle = angle;
            s.pos = Pos2::ZERO + turn(half, angle) + off;
            let mut s = Shape::Text(s);
            s.transform(egui::emath::TSTransform::new(c.to_vec2(), scale));
            self.painter.add(s);
        };
        for k in 0..8 {
            put(dir(TAU * k as f32 / 8.0) * w + vec2(0.0, w * 0.4), INK.gamma_multiply(a));
        }
        put(Vec2::ZERO, col);
    }
}
