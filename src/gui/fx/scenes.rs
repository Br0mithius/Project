//! What each event looks like. `t` is a cue's age in seconds, `h` the seconds since it landed.

use super::ink::{INK, Ink, Pose, dir, ease_in, ease_out, light, mix, overshoot, rnd, smooth, unit};
use super::schedule::GO_HOME;
use super::super::play::anchors::Look;
use super::super::theme::GOLD;
use super::{Anchors, Cue, Event, Hit, Zone, life, mat, zone};
use eframe::egui;
use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use std::f32::consts::{PI, TAU};

const FIRE: Color32 = Color32::from_rgb(244, 76, 42);
const SUN: Color32 = Color32::from_rgb(255, 208, 64);
const LEAF: Color32 = Color32::from_rgb(96, 224, 112);
const SKY: Color32 = Color32::from_rgb(84, 170, 255);
const VIOLET: Color32 = Color32::from_rgb(150, 92, 230);

/// A permanent on the table, or where it last was.
#[derive(Clone)]
struct Spot {
    rect: Rect,
    face: Look,
}

/// The colour a spell of these colours is cast in (WUBRG bits).
fn mana_color(colors: u8) -> Color32 {
    const EACH: [Color32; 5] = [
        Color32::from_rgb(250, 238, 178),
        SKY,
        VIOLET,
        FIRE,
        LEAF,
    ];
    match colors.count_ones() {
        0 => Color32::from_rgb(178, 190, 208),
        1 => EACH[colors.trailing_zeros().min(4) as usize],
        _ => GOLD,
    }
}

/// The middle of the place an event is about, on the table.
pub fn place(e: &Event, a: &Anchors) -> Pos2 {
    let perm = |id: &u32| a.perms.get(id).map_or(a.table.center(), |r| r.center());
    match e {
        Event::GameStart | Event::Phase { .. } | Event::GameOver { .. } => a.table.center(),
        Event::TurnStart { seat, .. } | Event::Out { seat } => mat(a, *seat).center(),
        Event::Draw { seat, .. } => zone(a, *seat, Zone::Hand).center(),
        Event::Cast { seat, .. } | Event::Trigger { seat, .. } | Event::Resolved { seat, .. }
        | Event::Countered { seat, .. } => zone(a, *seat, Zone::Stack).center(),
        Event::Enter { id, .. }
        | Event::Leave { id, .. }
        | Event::Land { id, .. }
        | Event::Attack { id, .. }
        | Event::Block { id, .. }
        | Event::Counters { id, .. }
        | Event::Tap { id }
        | Event::Untap { id }
        | Event::Damage { to: Hit::Perm(id), .. } => perm(id),
        Event::Damage { to: Hit::Seat(p), .. } => life(a, *p).center(),
        Event::Life { seat, .. } => life(a, *seat).center(),
    }
}

/// Seconds a turn's banner takes to slide away.
pub const BANNER_OUT: f64 = 0.25;

pub struct Scene<'a> {
    pub ink: Ink<'a>,
    pub a: &'a Anchors,
    pub me: usize,
    pub names: &'a [String],
    pub clock: f64,
    /// The share of the particles a slow device draws.
    pub detail: f32,
    pub reduced: bool,
}

/// A point on the way between two others, bowed upwards by `lift`.
fn arc(from: Pos2, to: Pos2, t: f32, lift: f32) -> Pos2 {
    from + (to - from) * t - vec2(0.0, lift * 4.0 * t * (1.0 - t))
}

impl Scene<'_> {
    fn spot(&self, id: u32) -> Option<Spot> {
        let rect = *self.a.perms.get(&id)?;
        Some(Spot { rect, face: self.a.looks.get(&id).cloned().unwrap_or_default() })
    }

    fn count(&self, n: u32) -> u32 {
        ((n as f32 * self.detail) as u32).max(3)
    }

    /// Cards that have left the table but not yet in the story: the creature still fights.
    pub fn ghosts(&mut self, cues: &[Cue]) {
        for c in cues {
            if let Event::Leave { id, .. } = c.event {
                let striking = cues.iter().any(|d| {
                    d.strikes && d.at <= self.clock && self.clock < d.hit + GO_HOME
                        && matches!(d.event, Event::Damage { source: Some(f), .. } if f == id)
                });
                if self.clock < c.at && !(striking && !self.reduced) {
                    if let Some(s) = self.spot(id) {
                        self.ink.card(Pose::on(s.rect), &s.face, 0.0);
                    }
                }
            }
        }
    }

    pub fn cue(&mut self, c: &Cue) {
        let t = (self.clock - c.at) as f32;
        let h = (self.clock - c.hit) as f32;
        let len = (c.end - c.at) as f32;
        if self.reduced {
            return self.still(c, t, len);
        }
        let fly = (c.hit - c.at).max(0.05) as f32;
        match &c.event {
            Event::TurnStart { seat, .. } => self.banner(*seat, t, len),
            Event::Draw { seat, n } => {
                for i in 0..(*n).min(7) {
                    self.draw(*seat, (t - 0.06 * i as f32) / fly);
                }
            }
            Event::Cast { seat, name, colors, .. } => self.cast(*seat, name, mana_color(*colors), t, len, c.seed),
            Event::Trigger { seat, name } => self.trigger(*seat, name, t / len),
            Event::Countered { seat, .. } => self.countered(*seat, t, len, c.seed),
            Event::Enter { id, seat, from, token, commander, .. } => {
                if *commander && !token {
                    self.commander(*id, *seat, *from, t, fly, h, c.seed);
                } else {
                    self.enter(*id, *seat, *from, *token, t / fly, h, c.seed);
                }
            }
            Event::Leave { id, seat, to, .. } => self.leave(*id, *seat, *to, t, len, c.seed),
            Event::Attack { id, .. } => self.ready(*id, FIRE, t / len),
            Event::Block { id, .. } => self.shield(*id, t / len),
            Event::Damage { source, to, amount, combat } => {
                self.damage(*source, *to, *amount, *combat, c, t, fly, h, len)
            }
            Event::Life { seat, by, .. } => self.life(*seat, *by, t / len, c.seed),
            Event::Counters { id, by } => self.counters(*id, *by, t / len, c.seed),
            Event::Out { seat } => self.out(*seat, t, len, c.seed),
            Event::GameOver { winner, you_won } => self.over(winner.map(|_| *you_won), t, len, c.seed),
            Event::GameStart | Event::Phase { .. } | Event::Land { .. } | Event::Resolved { .. }
            | Event::Tap { .. } | Event::Untap { .. } => {}
        }
    }

    /// The person's own turn goes across the table, another player's across their board.
    fn turn_title(&self, seat: usize) -> (String, Rect) {
        if seat == self.me {
            return ("YOUR TURN".into(), self.a.table);
        }
        let name = self.names.get(seat).map_or("", |n| n.as_str());
        let r = mat(self.a, seat);
        // A phone's boards are too narrow for a name.
        let text = if name.is_empty() || r.width() < 180.0 {
            format!("P{seat}'S TURN")
        } else {
            format!("P{seat} {}", name.to_uppercase())
        };
        (text, r)
    }

    /// Reduced motion: the same news, standing still.
    fn still(&mut self, c: &Cue, t: f32, len: f32) {
        let k = t / len;
        let a = unit(t / 0.12) * (1.0 - smooth((k - 0.6) / 0.4));
        let outline = |s: &mut Self, r: Rect, col: Color32| {
            s.ink.flush();
            let (w, c) = (3.0, col.gamma_multiply(a));
            s.ink.painter.rect_stroke(r.expand(2.0), 6.0, egui::Stroke::new(w, c), egui::StrokeKind::Outside);
        };
        let at = place(&c.event, self.a);
        let mark = |id: u32, s: &mut Self, col: Color32| {
            if let Some(p) = s.spot(id) {
                outline(s, p.rect, col);
            }
        };
        match &c.event {
            Event::TurnStart { seat, .. } => {
                let (text, r) = self.turn_title(*seat);
                self.title(&text, *seat == self.me, r.center(), r.width(), a, 1.0)
            }
            Event::Enter { id, .. } => mark(*id, self, SKY),
            Event::Leave { id, .. } => mark(*id, self, FIRE),
            Event::Attack { id, .. } => mark(*id, self, FIRE),
            Event::Block { id, .. } => mark(*id, self, SKY),
            Event::Counters { id, by } => mark(*id, self, if *by >= 0 { LEAF } else { FIRE }),
            Event::Damage { amount, .. } if *amount > 0 => self.number(at, -amount, a, 1.0),
            Event::Life { by, .. } => self.number(at, *by, a, 1.0),
            Event::GameOver { winner, you_won } => {
                let won = winner.map(|_| *you_won);
                let text = match won { Some(true) => "VICTORY", Some(false) => "DEFEAT", None => "DRAW" };
                self.title(text, won == Some(true), self.a.table.center(), self.a.table.width(), a, 1.4);
            }
            _ => {}
        }
    }

    // ---- Words ----

    fn number(&mut self, at: Pos2, by: i32, a: f32, scale: f32) {
        // Pale enough to read on a burst.
        let col = if by < 0 { Color32::from_rgb(255, 236, 220) } else { mix(LEAF, Color32::WHITE, 0.35) };
        let room = self.a.table.shrink(26.0 * scale.max(1.0));
        let at = if room.is_positive() { room.clamp(at) } else { at };
        let text = if by < 0 { format!("\u{2212}{}", -by) } else { format!("+{}", by) };
        self.ink.words(at, &text, 38.0, scale, 0.0, col.gamma_multiply(a));
    }

    /// Words on a slanted band, `w` the width of the place it crosses.
    fn title(&mut self, text: &str, mine: bool, at: Pos2, w: f32, a: f32, scale: f32) {
        let hgt = if mine { 74.0 } else { 40.0 } * scale * (self.a.table.width() / 900.0).clamp(0.62, 1.0);
        let (top, low) = if mine {
            (Color32::from_rgb(255, 206, 84), Color32::from_rgb(236, 142, 38))
        } else {
            (Color32::from_rgb(76, 90, 128), Color32::from_rgb(50, 58, 90))
        };
        let r = Rect::from_center_size(at, vec2(w * 0.94, hgt));
        self.ink.band(r, 0.35, top.gamma_multiply(a), low.gamma_multiply(a), 4.0);
        let size = hgt * 0.62;
        // As wide as the band allows.
        let fits = (w * 0.8 / (text.chars().count().max(1) as f32 * size * 0.5)).min(1.0);
        self.ink.words(at, text, size.round(), fits, 0.0, Color32::WHITE.gamma_multiply(a));
    }

    fn banner(&mut self, seat: usize, t: f32, len: f32) {
        let mine = seat == self.me;
        let (text, r) = self.turn_title(seat);
        self.ink.flush();
        let clip = self.ink.painter.with_clip_rect(r.intersect(self.ink.painter.clip_rect()));
        let mut on = Scene { ink: Ink::new(&clip), ..*self };
        let w = r.width();
        let gone = BANNER_OUT as f32;
        let out = ease_in((t - (len - gone)) / gone);
        let x = (1.0 - ease_out(t / 0.22)) * -w + out * w;
        let at = r.center() + vec2(x, 0.0);
        let speed = (1.0 - ease_out(t / 0.4)).max(out);
        for k in 0..on.count(14) {
            let y = at.y + (rnd(5, k) - 0.5) * if mine { 130.0 } else { 70.0 };
            let l = w * (0.2 + 0.4 * rnd(6, k)) * speed;
            let x0 = r.left() + w * rnd(7, k);
            let col = if mine { GOLD } else { SKY };
            on.ink.spike(pos2(x0 + l, y), pos2(x0 - l, y), 3.0, light(col, 0.7 * speed));
        }
        // It drifts a little while it is read.
        on.title(&text, mine, at + vec2((t - len / 2.0) * 14.0, 0.0), w, 1.0, 1.0);
        on.ink.flush();
    }

    // ---- Cards on the move ----

    fn draw(&mut self, seat: usize, k: f32) {
        if !(0.0..1.0).contains(&k) {
            return;
        }
        let (from, to) = (zone(self.a, seat, Zone::Library), zone(self.a, seat, Zone::Hand));
        let k = smooth(k);
        let w = if seat == self.me { 64.0 } else { 26.0 };
        let at = arc(from.center(), to.center(), k, 40.0);
        let size = vec2(w * (0.6 + 0.4 * k), w * 1.4 * (0.6 + 0.4 * k));
        let alpha = 1.0 - ease_in((k - 0.7) / 0.3);
        self.ink.back(Pose { center: at, size, angle: (1.0 - k) * -0.7, alpha, whole: 1.0 }, 10.0 * (1.0 - k));
    }

    /// An ability goes off: a ring from the permanent whose it is.
    fn trigger(&mut self, seat: usize, name: &str, k: f32) {
        // Any of several alike, as long as it is on that player's board.
        let board = mat(self.a, seat);
        let from = self.a.looks.iter().filter(|(_, l)| l.name == name);
        let from = from.filter_map(|(id, _)| self.a.perms.get(id)).filter(|r| board.contains(r.center()));
        let r = from.min_by(|x, y| (x.min.y, x.min.x).partial_cmp(&(y.min.y, y.min.x)).unwrap_or(std::cmp::Ordering::Equal));
        let Some(r) = r.copied() else { return };
        let a = 1.0 - k;
        self.ink.glow(r.center(), r.width() * 0.9, VIOLET, 0.6 * a);
        for late in [0.0, 0.25] {
            let p = k - late;
            if p > 0.0 {
                let col = mix(VIOLET, Color32::WHITE, 0.5);
                self.ink.ring(r.center(), r.width() * (0.4 + 0.7 * ease_out(p)), 5.0 * a, light(col, a));
            }
        }
    }

    fn cast(&mut self, seat: usize, name: &str, tint: Color32, t: f32, len: f32, seed: u32) {
        let to = zone(self.a, seat, Zone::Stack).center();
        let from = if seat == self.me { zone(self.a, seat, Zone::Hand) } else { mat(self.a, seat) }.center();
        let k = t / len;
        let a = 1.0 - ease_in((k - 0.55) / 0.45);
        // Mana streams in from the caster.
        for i in 0..self.count(16) {
            let late = rnd(seed, i) * 0.22;
            let p = smooth((t - late) / 0.32);
            if p <= 0.0 || p >= 1.0 {
                continue;
            }
            let start = from + (vec2(rnd(seed ^ 1, i), rnd(seed ^ 2, i)) - Vec2::splat(0.5)) * 110.0;
            let bow = (rnd(seed ^ 3, i) - 0.5) * 160.0;
            let (now, before) = (arc(start, to, p, bow), arc(start, to, (p - 0.12).max(0.0), bow));
            self.ink.spike(now, before, 7.0, tint.gamma_multiply(0.75));
            self.ink.puff(now, 5.0, mix(tint, Color32::WHITE, 0.7), tint, 1.5);
        }
        // The seal it is cast from: a ring, a turning star, a flash as the spell locks in.
        let open = overshoot(t / 0.3);
        let r = 52.0 * open;
        self.ink.glow(to, r * 1.9, tint, 0.45 * a);
        self.ink.inked_ring(to, r, 6.0 * a, mix(tint, Color32::WHITE, 0.25).gamma_multiply(a));
        for i in 0..8 {
            let ang = TAU * i as f32 / 8.0 + t * 2.2;
            let long = if i % 2 == 0 { 1.45 } else { 1.22 };
            self.ink.spike(to + dir(ang) * (r + 3.0), to + dir(ang) * r * long, 11.0, INK.gamma_multiply(a));
            self.ink.spike(to + dir(ang) * (r + 4.0), to + dir(ang) * r * long * 0.95, 6.0, mix(tint, Color32::WHITE, 0.5).gamma_multiply(a));
        }
        self.ink.ring(to, r * 0.72, 2.0, mix(tint, Color32::WHITE, 0.5).gamma_multiply(a * 0.8));
        let p = (t - 0.35) / 0.35;
        if (0.0..1.0).contains(&p) {
            self.ink.ring(to, 52.0 + 90.0 * ease_out(p), 9.0 * (1.0 - p), light(mix(tint, Color32::WHITE, 0.5), 1.0 - p));
        }
        let show = unit(t / 0.15) * a;
        self.ink.words(to + vec2(0.0, 84.0), name, 20.0, 0.8 + 0.2 * open, 0.0, Color32::WHITE.gamma_multiply(show));
    }

    fn countered(&mut self, seat: usize, t: f32, len: f32, seed: u32) {
        let c = zone(self.a, seat, Zone::Stack).center();
        let k = t / len;
        let a = 1.0 - ease_in(k);
        // Two cuts across it, one after the other, and the pieces of the spell.
        for (i, ang) in [0.75f32, -0.75].into_iter().enumerate() {
            let p = ease_out((t - 0.09 * i as f32) / 0.13);
            if p > 0.0 {
                let (s, e) = (c - dir(ang) * 90.0, c - dir(ang) * 90.0 + dir(ang) * 180.0 * p);
                self.ink.spike(s, e + dir(ang) * 5.0, 26.0 * a, INK.gamma_multiply(a));
                self.ink.spike(s, e, 17.0 * a, mix(SKY, Color32::WHITE, 0.35).gamma_multiply(a));
            }
        }
        for i in 0..self.count(14) {
            let d = dir(TAU * rnd(seed, i));
            let far = 40.0 + 100.0 * rnd(seed ^ 1, i);
            let at = c + d * far * ease_out(k) + vec2(0.0, 40.0 * k * k);
            let r = 7.0 * (1.0 - k) * (0.5 + rnd(seed ^ 2, i));
            let tri: [Pos2; 3] = std::array::from_fn(|v| at + dir(TAU * v as f32 / 3.0 + 6.0 * k + i as f32) * r);
            self.ink.inked(at, &tri, SKY.gamma_multiply(a), 1.5);
        }
        self.ink.words(c + vec2(0.0, -72.0), "COUNTERED", 24.0, overshoot(t / 0.2), -0.06, mix(SKY, Color32::WHITE, 0.4).gamma_multiply(a));
    }

    /// The knock of a card meeting the table: a ring, and dust in proportion.
    fn thud(&mut self, r: Rect, h: f32, weight: f32, col: Color32, seed: u32) {
        let p = h / (0.32 + 0.2 * weight);
        if !(0.0..1.0).contains(&p) {
            return;
        }
        let a = 1.0 - p;
        let size = r.width() * (0.62 + (0.5 + 0.9 * weight) * ease_out(p));
        self.ink.ring(r.center(), size, (4.0 + 12.0 * weight) * a, light(mix(col, Color32::WHITE, 0.4), a));
        let n = self.count(6 + (12.0 * weight) as u32);
        let dust: Vec<(Pos2, f32)> = (0..n)
            .map(|i| {
                let ang = PI * (i as f32 + rnd(seed, i)) / n as f32;
                let d = vec2(ang.cos(), ang.sin() * 0.4);
                let far = r.width() * (0.2 + (0.3 + 0.6 * weight) * rnd(seed ^ 1, i)) * ease_out(p);
                let at = r.center_bottom() + vec2(d.x * r.width() * 0.5, 0.0) + d * far - vec2(0.0, 8.0 * p);
                (at, r.width() * (0.07 + 0.08 * weight + 0.05 * rnd(seed ^ 2, i)) * (1.0 - p * p))
            })
            .collect();
        let col = Color32::from_rgb(226, 214, 190);
        self.ink.cloud(&dust, col, mix(col, INK, 0.35), 2.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn enter(&mut self, id: u32, seat: usize, from: Zone, token: bool, k: f32, h: f32, seed: u32) {
        let Some(s) = self.spot(id) else { return };
        let weight = if s.face.creature {
            (s.face.power as f32 / 9.0).clamp(0.15, 1.0)
        } else {
            0.1
        };
        if k < 1.0 {
            if token || matches!(from, Zone::Battlefield | Zone::Nowhere) {
                // Tokens are made where they stand: a star that opens into the card.
                let o = overshoot(k);
                let pts = Ink::star(s.rect.center(), s.rect.width() * 1.1 * (1.0 - k * 0.5), 0.35, 4, k * 1.5, seed);
                self.ink.inked(s.rect.center(), &pts, mix(s.face.color, Color32::WHITE, 0.6).gamma_multiply(1.0 - k * k), 2.0);
                let p = Pose { size: s.rect.size() * o, alpha: unit(k * 2.0), ..Pose::on(s.rect) };
                self.ink.card(p, &s.face, 6.0 * (1.0 - k));
                return;
            }
            let src = zone(self.a, seat, from);
            // Up and over, then down hard at the end.
            let along = smooth(k * 1.15);
            let drop = 1.0 + (0.35 + 0.35 * weight) * (1.0 - ease_in(k)) * unit(k * 4.0);
            let grow = src.width().min(s.rect.width()) / s.rect.width();
            let scale = (grow + (1.0 - grow) * ease_out(k)) * drop;
            let center = arc(src.center(), s.rect.center(), along, 36.0);
            let angle = ((center.x - s.rect.center().x) * 0.0016).clamp(-0.3, 0.3);
            for i in 1..=3 {
                let b = arc(src.center(), s.rect.center(), (along - 0.07 * i as f32).max(0.0), 36.0);
                let p = Pose { center: b, size: s.rect.size() * scale, angle, ..Pose::on(s.rect) };
                self.trail(p, s.face.color, 0.2 / i as f32);
            }
            let p = Pose { center, size: s.rect.size() * scale, angle, ..Pose::on(s.rect) };
            self.ink.card(p, &s.face, 26.0 * (drop - 1.0) + 2.0);
        } else {
            self.thud(s.rect, h, weight, s.face.color, seed);
            // A shine runs over it once.
            self.shine(s.rect, h / 0.35);
        }
    }

    fn trail(&mut self, p: Pose, col: Color32, a: f32) {
        let half = p.size / 2.0;
        let r = Rect::from_center_size(p.center, half * 2.0);
        let q = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
        self.ink.fan(p.center, &q, light(col, a), light(col, a));
    }

    /// A slanted, hard-edged gleam crossing the card.
    fn shine(&mut self, r: Rect, k: f32) {
        if !(0.0..1.0).contains(&k) {
            return;
        }
        self.ink.flush();
        let clip = self.ink.painter.with_clip_rect(r.intersect(self.ink.painter.clip_rect()));
        let mut ink = Ink::new(&clip);
        for (w, off) in [(0.22, 0.0), (0.07, 0.2)] {
            let x = r.left() + r.width() * (-0.6 + 2.2 * smooth(k) - off);
            let (w, s) = (r.width() * w, r.height() * 0.3);
            let q = [pos2(x + s, r.top()), pos2(x + s + w, r.top()), pos2(x + w - s, r.bottom()), pos2(x - s, r.bottom())];
            let m = q[0] + (q[2] - q[0]) / 2.0;
            let c = light(Color32::WHITE, 0.42 * (1.0 - k * k));
            ink.fan(m, &q, c, c);
        }
        ink.flush();
    }

    /// Your commander, or theirs: the table darkens, the card fills the middle with its name
    /// across it, then it drops into place.
    #[allow(clippy::too_many_arguments)]
    fn commander(&mut self, id: u32, seat: usize, from: Zone, t: f32, fly: f32, h: f32, seed: u32) {
        let Some(s) = self.spot(id) else { return };
        let table = self.a.table;
        let mid = table.center();
        let tint = mix(s.face.color, GOLD, 0.25);
        let show = unit(t / 0.15) * (1.0 - unit((t - fly + 0.2) / 0.25));
        if show > 0.0 {
            self.ink.flush();
            self.ink.painter.rect_filled(table, 0.0, Color32::from_black_alpha((150.0 * show) as u8));
            let far = table.size().length() * 0.6;
            let turn = (t * 12.0) as u32; // lines redrawn twelve times a second, as by hand
            self.ink.speed_lines(mid, 190.0, far, self.count(44), seed + turn, tint.gamma_multiply(0.34 * show));
            self.ink.glow(mid, 260.0, tint, 0.5 * show);
            let mut foot = table;
            foot.min.y = table.bottom() - table.height() * 0.3;
            self.ink.halftone(foot, 15.0, tint.gamma_multiply(0.45 * show));
        }
        if h < 0.0 {
            let src = zone(self.a, seat, from);
            let big_h = (table.height() * 0.6).min(table.width() * 0.75);
            let big = vec2(big_h / 1.397, big_h);
            let up = overshoot(t / 0.32);
            let down = ease_in((t - fly + 0.24) / 0.24);
            let center = src.center() + (mid - src.center()) * ease_out(t / 0.3);
            let center = center + (s.rect.center() - center) * down;
            let size = (big * (0.15 + 0.85 * up + 0.04 * t)) * (1.0 - down) + s.rect.size() * down;
            let angle = (1.0 - ease_out(t / 0.35)) * -0.5 - 0.03 * (1.0 - down);
            let p = Pose { center, size, angle, alpha: 1.0, whole: 1.0 - down };
            self.ink.card(p, &s.face, 26.0 * (1.0 - down));
            let words = unit((t - 0.18) / 0.12) * (1.0 - unit((t - fly + 0.3) / 0.08));
            if words > 0.0 && !s.face.name.is_empty() {
                let at = pos2(mid.x + (1.0 - ease_out((t - 0.18) / 0.2)) * table.width() * 0.5, mid.y + big_h * 0.36);
                let name = s.face.name.split(',').next().unwrap_or("").to_uppercase();
                self.title(&name, true, at, table.width(), words, 0.95);
            }
        } else {
            self.thud(s.rect, h, 1.0, tint, seed);
            let p = h / 0.4;
            if p < 1.0 {
                let c = s.rect.center();
                self.ink.ring(c, s.rect.width() * (0.7 + 2.6 * ease_out(p)), 14.0 * (1.0 - p), light(tint, 1.0 - p));
                for i in 0..self.count(16) {
                    let d = dir(TAU * (i as f32 + rnd(seed, i)) / 16.0);
                    let r0 = s.rect.width() * (0.7 + 1.4 * ease_out(p));
                    self.ink.spike(c + d * r0, c + d * (r0 + 60.0 * (1.0 - p)), 8.0, tint.gamma_multiply(1.0 - p));
                }
            }
            self.shine(s.rect, h / 0.5);
        }
    }

    fn leave(&mut self, id: u32, seat: usize, to: Zone, t: f32, len: f32, seed: u32) {
        let Some(s) = self.spot(id) else { return };
        let (r, k) = (s.rect, t / len);
        let home = Pose::on(r);
        match to {
            Zone::Exile => {
                // Drawn up into a column of light.
                let p = ease_in(k * 1.25);
                let w = r.width() * (1.0 - 0.9 * p);
                let a = 1.0 - ease_in((k - 0.5) * 2.0);
                let col = Rect::from_center_size(r.center() - vec2(0.0, r.height() * 0.9), vec2(w * 1.15, r.height() * 3.0));
                let q = [col.left_top(), col.right_top(), col.right_bottom(), col.left_bottom()];
                self.ink.fan(col.center(), &q, light(Color32::from_rgb(230, 240, 255), 0.75 * a * unit(t * 10.0)), light(SKY, 0.15 * a));
                let pose = Pose {
                    center: r.center() - vec2(0.0, r.height() * 1.4 * p),
                    size: vec2(w, r.height() * (1.0 + 0.5 * p)),
                    alpha: a,
                    ..home
                };
                self.ink.card(pose, &s.face, 0.0);
            }
            Zone::Graveyard | Zone::Nowhere => {
                // A white blink, then it breaks; dark smoke rolls off it.
                let blink = 0.09;
                if t < blink {
                    self.ink.card(Pose { size: r.size() * (1.0 + 0.06 * t / blink), ..home }, &s.face, 0.0);
                    self.trail(home, Color32::WHITE, 0.7);
                } else {
                    let b = (t - blink) / (len - blink);
                    let smoke: Vec<(Pos2, f32)> = (0..self.count(9))
                        .map(|i| {
                            let far = r.width() * (0.25 + 0.65 * rnd(seed ^ 1, i)) * ease_out(b);
                            let at = r.center() + dir(-PI * rnd(seed, i)) * far - vec2(0.0, r.height() * 0.4 * b);
                            (at, r.width() * (0.13 + 0.14 * rnd(seed ^ 2, i)) * (1.0 - b * b))
                        })
                        .collect();
                    self.ink.cloud(&smoke, Color32::from_rgb(112, 84, 150), Color32::from_rgb(56, 40, 84), 2.5);
                    self.ink.shards(home, &s.face, b, seed);
                    if to == Zone::Nowhere {
                        return; // a token is just gone
                    }
                    // Its spirit goes to the graveyard.
                    let g = zone(self.a, seat, Zone::Graveyard).center();
                    let now = arc(r.center(), g, smooth(b * 1.2), 30.0);
                    let before = arc(r.center(), g, smooth(b * 1.2 - 0.18), 30.0);
                    self.ink.spike(now, before, 10.0 * (1.0 - b), VIOLET.gamma_multiply(1.0 - b));
                }
            }
            _ => {
                let dest = zone(self.a, seat, to);
                let p = smooth(k * 1.4);
                let small = (dest.width().max(30.0) / r.width()).min(1.0);
                let pose = Pose {
                    center: arc(r.center(), dest.center(), p, 50.0),
                    size: r.size() * (1.0 + (small - 1.0) * p),
                    angle: 0.5 * (PI * p).sin(),
                    alpha: 1.0 - ease_in((p - 0.6) / 0.4),
                    whole: 0.0,
                };
                self.ink.card(pose, &s.face, 14.0 * (PI * p).sin());
            }
        }
    }

    // ---- Combat ----

    /// An attacker steps up: three chevrons pointing up over it.
    fn ready(&mut self, id: u32, col: Color32, k: f32) {
        let Some(s) = self.spot(id) else { return };
        let r = s.rect;
        let a = 1.0 - ease_in(k);
        self.ink.glow(r.center(), r.width() * 1.1, col, 0.5 * a);
        self.chevrons(r, col, k, 2, -1.0);
    }

    fn chevrons(&mut self, r: Rect, col: Color32, k: f32, n: u32, up: f32) {
        let a = 1.0 - ease_in(k);
        let w = r.width() * 0.3;
        for i in 0..n {
            let y = r.center().y + up * (r.height() * (0.5 * ease_out(k) - 0.18 * i as f32));
            let (c, d) = (pos2(r.center().x, y), up * w * 0.7);
            let v = |g: f32| [
                c + vec2(-w - g, g * -up), c + vec2(0.0, d + g * up), c + vec2(w + g, g * -up),
                c + vec2(w + g, -d * 0.6 - g * up), c + vec2(0.0, d * 0.4 - g * up), c + vec2(-w - g, -d * 0.6 - g * up),
            ];
            for (g, col) in [(2.5, INK), (0.0, col)] {
                let p = v(g);
                let m = c + vec2(0.0, d * 0.7);
                self.ink.fan(m, &p, col.gamma_multiply(a), col.gamma_multiply(a));
            }
        }
    }

    /// A blocker sets its shield.
    fn shield(&mut self, id: u32, k: f32) {
        let Some(s) = self.spot(id) else { return };
        let c = s.rect.center();
        let r = s.rect.width() * 0.55 * overshoot(k * 2.2);
        let a = 1.0 - ease_in((k - 0.4) / 0.6);
        // Flat top, sides that curve to a point.
        let shape = |r: f32| -> Vec<Pos2> {
            [(-0.8, -0.85), (0.0, -1.0), (0.8, -0.85), (0.82, 0.1), (0.5, 0.65), (0.0, 1.05), (-0.5, 0.65), (-0.82, 0.1)]
                .iter()
                .map(|&(x, y)| c + vec2(x, y) * r)
                .collect()
        };
        self.ink.glow(c, r * 1.9, SKY, 0.5 * a);
        self.ink.inked(c, &shape(r), SKY.gamma_multiply(a), 3.5);
        self.ink.fan(c, &shape(r * 0.76), Color32::from_rgb(34, 84, 176).gamma_multiply(a), Color32::from_rgb(34, 84, 176).gamma_multiply(a));
        // The lit half.
        let lit = Color32::from_rgb(150, 210, 255).gamma_multiply(a);
        let half: Vec<Pos2> = [(-0.6, -0.64), (0.0, -0.76), (0.0, 0.8), (-0.38, 0.49), (-0.62, 0.08)]
            .iter()
            .map(|&(x, y)| c + vec2(x, y) * r)
            .collect();
        self.ink.fan(c - vec2(r * 0.3, 0.0), &half, lit, lit);
        let p = unit((k - 0.2) / 0.5);
        if p > 0.0 && p < 1.0 {
            self.ink.ring(c, s.rect.width() * (0.6 + 0.6 * ease_out(p)), 5.0 * (1.0 - p), light(SKY, 1.0 - p));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn damage(&mut self, from: Option<u32>, to: Hit, amount: i32, combat: bool, c: &Cue, t: f32, fly: f32, h: f32, len: f32) {
        let at = match to {
            Hit::Perm(id) => match self.spot(id) {
                Some(s) => s.rect.center(),
                None => return,
            },
            Hit::Seat(p) => life(self.a, p).center(),
        };
        let weight = c.weight();
        let source = from.and_then(|f| self.spot(f));
        if let Some(s) = &source {
            let start = s.rect.center();
            let way = at - start;
            let d = if way.length() > 1.0 { way.normalized() } else { vec2(0.0, -1.0) };
            if combat && c.strikes && h < GO_HOME as f32 {
                // Back a little, through the target, and home again.
                let k = t / fly;
                let go = if k < 1.0 { ease_in(k) * 1.12 - 0.12 * (PI * k).sin() } else { 1.0 - smooth(h / (len - fly).min(GO_HOME as f32)) };
                // Its edge meets the target, not its middle.
                let reach = (way.length() - s.rect.width() * 0.35).max(0.0);
                let now = start + d * reach * go;
                if k < 1.0 && k > 0.35 {
                    for i in 0..4 {
                        let side = vec2(-d.y, d.x) * s.rect.width() * (i as f32 / 3.0 - 0.5) * 0.9;
                        self.ink.spike(now + side, now + side - d * reach * 0.55 * k, 9.0, light(mix(s.face.color, Color32::WHITE, 0.4), 0.55));
                    }
                }
                let lean = (d.x * 0.35).clamp(-0.35, 0.35) * go;
                let up = 1.0 + 0.16 * (PI * unit(t / (fly * 2.0))).sin();
                self.ink.card(Pose { center: now, size: s.rect.size() * up, angle: lean, ..Pose::on(s.rect) }, &s.face, 14.0 * go.max(0.0));
            } else if !combat && t < fly {
                // A bolt from the source.
                let k = ease_in(t / fly);
                let (now, before) = (start + way * k, start + way * (k - 0.35).max(0.0));
                self.ink.spike(now, before, 20.0, INK);
                self.ink.spike(now, before, 14.0, FIRE);
                self.ink.puff(now, 11.0, SUN, FIRE, 2.5);
            }
        }
        if h < 0.0 {
            return;
        }
        let size = 34.0 + 52.0 * weight;
        let p = h / 0.3;
        if p < 1.0 {
            let grow = overshoot(p * 2.2) * (1.0 - 0.3 * ease_in(p));
            self.ink.burst(at, size * grow, c.seed + (h * 24.0) as u32, FIRE, SUN, 1.0 - ease_in(p));
        }
        let q = h / 0.45;
        if q < 1.0 {
            self.ink.ring(at, size * (0.7 + 1.5 * ease_out(q)), 7.0 * (1.0 - q), light(SUN, 1.0 - q));
            for i in 0..self.count(8 + (12.0 * weight) as u32) {
                let d = dir(TAU * rnd(c.seed, i));
                let far = size * (0.9 + 1.7 * rnd(c.seed ^ 1, i)) * ease_out(q);
                let s = at + d * far + vec2(0.0, 40.0 * q * q);
                self.ink.spike(s, s - d * 26.0 * (1.0 - q), 6.0 * (1.0 - q), mix(SUN, FIRE, q));
            }
        }
        if to == Hit::Seat(self.me) && h < 0.5 {
            self.sting(0.25 + 0.5 * weight, h / 0.5);
        }
        if amount == 0 {
            return;
        }
        // The number: pops, then falls away.
        let n = h / (len - fly);
        let a = 1.0 - ease_in((n - 0.55) / 0.45);
        let pop = overshoot(h / 0.16) * (1.0 + 0.7 * weight);
        self.number(at + vec2(0.0, -10.0 - 30.0 * ease_out(n)), -amount, a, pop);
    }

    /// Red closing in from the table's edges when you are hit.
    fn sting(&mut self, a: f32, k: f32) {
        let r = self.a.table;
        let c = Color32::from_rgb(224, 24, 30).gamma_multiply(a * (1.0 - k));
        let d = r.width().min(r.height()) * 0.12;
        self.ink.flush();
        let mut m = egui::Mesh::default();
        let i = r.shrink(d);
        let (o, n) = (
            [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()],
            [i.left_top(), i.right_top(), i.right_bottom(), i.left_bottom()],
        );
        for k in 0..4 {
            m.colored_vertex(o[k], c);
            m.colored_vertex(n[k], Color32::TRANSPARENT);
        }
        for k in 0..4u32 {
            let j = (k + 1) % 4;
            m.add_triangle(2 * k, 2 * j, 2 * k + 1);
            m.add_triangle(2 * j, 2 * j + 1, 2 * k + 1);
        }
        self.ink.painter.add(egui::Shape::mesh(m));
    }

    fn life(&mut self, seat: usize, by: i32, k: f32, seed: u32) {
        let at = life(self.a, seat).center();
        let a = 1.0 - ease_in((k - 0.5) / 0.5);
        let col = if by >= 0 { LEAF } else { VIOLET };
        self.ink.glow(at, 58.0, col, 0.55 * (1.0 - k));
        for i in 0..self.count(10) {
            let late = 0.35 * rnd(seed, i);
            let p = (k - late) / 0.6;
            if !(0.0..1.0).contains(&p) {
                continue;
            }
            let x = (rnd(seed ^ 1, i) - 0.5) * 70.0 + 5.0 * (p * 9.0 + i as f32).sin();
            let y = if by >= 0 { 26.0 - 64.0 * p } else { -20.0 + 60.0 * p };
            let c = at + vec2(x, y);
            let s = (5.0 + 3.0 * rnd(seed ^ 2, i)) * (1.0 - p);
            if by >= 0 {
                // A plus, inked.
                for (g, col) in [(1.6, INK), (0.0, mix(LEAF, Color32::WHITE, 0.3))] {
                    for v in [vec2(s + g, s * 0.36 + g), vec2(s * 0.36 + g, s + g)] {
                        let q = [c - v, c + vec2(v.x, -v.y), c + v, c + vec2(-v.x, v.y)];
                        self.ink.fan(c, &q, col, col);
                    }
                }
            } else {
                self.ink.puff(c, s, mix(VIOLET, Color32::WHITE, 0.4), VIOLET, 1.5);
            }
        }
        self.number(at + vec2(0.0, -14.0 - 26.0 * ease_out(k)), by, a, overshoot(k * 5.0));
    }

    fn counters(&mut self, id: u32, by: i32, k: f32, seed: u32) {
        let Some(s) = self.spot(id) else { return };
        let (col, up) = if by >= 0 { (LEAF, -1.0) } else { (VIOLET, 1.0) };
        let a = 1.0 - k;
        self.ink.glow(s.rect.center(), s.rect.width(), col, 0.5 * a);
        self.chevrons(s.rect, col, k, 2, up);
        for i in 0..self.count(8) {
            let x = s.rect.left() + s.rect.width() * rnd(seed, i);
            let y = s.rect.center().y + up * s.rect.height() * (rnd(seed ^ 1, i) - 0.3 + 0.6 * ease_out(k));
            self.ink.spike(pos2(x, y), pos2(x, y - up * 22.0 * a), 5.0 * a, mix(col, Color32::WHITE, 0.4));
        }
    }

    // ---- The end ----

    /// A player is out: cracks run over their board and it goes dark.
    fn out(&mut self, seat: usize, t: f32, len: f32, seed: u32) {
        let r = mat(self.a, seat);
        let a = 1.0 - ease_in((t - len + 0.45) / 0.45);
        self.ink.flush();
        self.ink.painter.rect_filled(r, 8.0, Color32::from_black_alpha((150.0 * unit(t / 0.25) * a) as u8));
        let (c, reach) = (r.center(), r.size().length() / 2.0);
        let run = ease_out(t / 0.3);
        self.ink.flush();
        let clip = self.ink.painter.with_clip_rect(r);
        let mut ink = Ink::new(&clip);
        for i in 0..9 {
            // Each crack goes out in three bent steps, thinner every time.
            let mut p = c;
            let mut ang = TAU * (i as f32 + 0.6 * rnd(seed, i)) / 9.0;
            for step in 0..3u32 {
                let q = p + dir(ang) * reach * 0.42 * run;
                let w = [13.0, 9.0, 5.0][step as usize];
                ink.spike(p, q + (q - p) * 0.15, w + 4.0, INK.gamma_multiply(a));
                ink.spike(p, q + (q - p) * 0.1, w * 0.6, mix(FIRE, SUN, 0.3 * step as f32).gamma_multiply(a));
                p = q;
                ang += (rnd(seed ^ 9, i * 3 + step) - 0.5) * 1.1;
            }
        }
        ink.flush();
        if t < 0.35 {
            self.ink.burst(c, 80.0 * overshoot(t / 0.2), seed + (t * 24.0) as u32, FIRE, SUN, 1.0 - ease_in(t / 0.35));
        }
        let slam = 2.2 - 1.2 * ease_out((t - 0.12) / 0.2);
        let show = unit((t - 0.12) / 0.1) * a;
        let size = (r.width() * 0.11).clamp(20.0, 46.0).round();
        self.ink.words(c, "KNOCKED OUT", size, slam, -0.08, Color32::from_rgb(255, 92, 70).gamma_multiply(show));
    }

    fn over(&mut self, won: Option<bool>, t: f32, len: f32, seed: u32) {
        let r = self.a.table;
        let c = r.center() - vec2(0.0, r.height() * 0.12);
        let a = unit(t / 0.3) * (1.0 - ease_in((t - len + 0.6) / 0.6));
        let size = (r.width() * 0.12).clamp(40.0, 96.0).round();
        let slam = 2.6 - 1.6 * ease_out((t - 0.15) / 0.25);
        self.ink.flush();
        self.ink.painter.rect_filled(r, 0.0, Color32::from_black_alpha((160.0 * a) as u8));
        if won != Some(true) {
            let (text, col) = match won {
                Some(_) => ("DEFEAT", Color32::from_rgb(214, 70, 66)),
                None => ("DRAW", Color32::from_rgb(170, 186, 214)),
            };
            // Ash falls over a cold table.
            for i in 0..self.count(46) {
                let fall = (rnd(seed, i) + t * (0.10 + 0.12 * rnd(seed ^ 1, i))) % 1.0;
                let x = r.left() + r.width() * rnd(seed ^ 2, i) + 14.0 * (t * 1.6 + i as f32).sin();
                let ash = mix(Color32::from_rgb(120, 126, 146), INK, 0.5 * rnd(seed ^ 3, i));
                self.ink.disc(pos2(x, r.top() + r.height() * fall), 1.5 + 3.0 * rnd(seed ^ 4, i), ash.gamma_multiply(a));
            }
            self.ink.speed_lines(c, size * 3.2, r.size().length() * 0.6, self.count(30), seed, INK.gamma_multiply(0.6 * a));
            self.ink.words(c, text, size, slam, 0.0, col.gamma_multiply(a * unit((t - 0.1) / 0.1)));
            return;
        }
        // Rays in two golds turning slowly behind the word.
        let far = r.size().length() * 0.65;
        let open = ease_out(t / 0.6);
        self.ink.flush();
        let clip = self.ink.painter.with_clip_rect(r);
        let mut ink = Ink::new(&clip);
        for i in 0..16 {
            let (a0, w) = (TAU * i as f32 / 16.0 + t * 0.18, TAU / 34.0);
            let q = [c, c + dir(a0 - w) * far * open, c + dir(a0 + w) * far * open];
            let col = if i % 2 == 0 { GOLD } else { Color32::from_rgb(240, 130, 40) };
            ink.fan(c + dir(a0) * far * open * 0.6, &q, light(col, 0.4 * a), light(col, 0.12 * a));
        }
        ink.flush();
        self.ink.glow(c, size * 4.0, SUN, 0.5 * a);
        // Paper from both corners.
        let papers = [FIRE, SUN, LEAF, SKY, VIOLET, Color32::WHITE];
        for i in 0..self.count(90) {
            let (left, late) = (i % 2 == 0, 0.5 * rnd(seed, i));
            let p = t - 0.15 - late;
            if p < 0.0 {
                continue;
            }
            let from = if left { r.left_bottom() } else { r.right_bottom() };
            let ang = -PI / 2.0 + (0.12 + 0.6 * rnd(seed ^ 1, i)) * if left { 1.0 } else { -1.0 };
            let v = dir(ang) * r.height() * (1.1 + 0.9 * rnd(seed ^ 2, i));
            // Thrown hard, slowed by the air, then falling.
            let drag = (1.0 - (-2.2 * p).exp()) / 2.2;
            let at = from + v * drag * 1.5 + vec2(16.0 * (p * 5.0 + i as f32).sin(), 70.0 * p * p);
            let (s, flip) = (5.0 + 5.0 * rnd(seed ^ 3, i), (p * 9.0 + i as f32).cos());
            let (u, w) = (dir(i as f32 + p * 3.0) * s, dir(i as f32 + p * 3.0 + PI / 2.0) * s * 0.6 * flip);
            let col = papers[i as usize % papers.len()].gamma_multiply(a);
            // Its other side is in shadow.
            let col = if flip < 0.0 { mix(col, INK.gamma_multiply(a), 0.35) } else { col };
            self.ink.inked(at, &[at - u - w, at + u - w, at + u + w, at - u + w], col, 1.2);
        }
        let hit = (t - 0.35) / 0.4;
        if (0.0..1.0).contains(&hit) {
            self.ink.ring(c, size * (1.0 + 5.0 * ease_out(hit)), 20.0 * (1.0 - hit), light(SUN, 1.0 - hit));
        }
        self.ink.words(c, "VICTORY", size, slam * (1.0 + 0.012 * (t * 3.0).sin()), 0.0, SUN.gamma_multiply(a * unit((t - 0.1) / 0.1)));
    }
}
