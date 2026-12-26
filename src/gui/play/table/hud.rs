//! Everything on the table that isn't a card in play: the players' plates, the turn track,
//! the stack, the big preview and the banner.

use super::tile::{self, elide};
use super::*;
use crate::gui::theme::{self, ATTACK, BAD, CYAN, Cel, GOLD, GOOD, INK, LINE, MUTED, PANEL, PANEL_HI, TEXT, WARN, cel_panel};
use egui::Painter;

/// How a player's plate is laid out.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Plate {
    /// An opponent on a computer: one row over their board.
    Row,
    /// An opponent on a phone: portrait, life and the counts that matter.
    Small,
    /// You on a computer: the corner by your hand.
    Corner,
    /// You on a phone: a slim row.
    Slim,
}

#[derive(Clone, Copy)]
pub(super) enum Icon {
    Hand,
    Library,
    Graveyard,
    Exile,
    Lands,
}

/// A small inked picture of a zone.
pub(super) fn icon(p: &Painter, i: Icon, c: Pos2, s: f32, col: Color32) {
    let line = Stroke::new((s * 0.1).max(1.2), INK);
    let card = |at: Pos2, a: f32, fill: Color32| {
        let r = Rect::from_center_size(at, vec2(s * 0.58, s * 0.8));
        let k = CornerRadius::from(s * 0.1);
        p.add(egui::epaint::RectShape::filled(r.expand(line.width), k, INK).with_angle(a));
        p.add(egui::epaint::RectShape::filled(r, k, fill).with_angle(a));
    };
    match i {
        Icon::Hand => {
            card(c - vec2(s * 0.16, 0.0), -0.22, theme::darker(col, 0.25));
            card(c + vec2(s * 0.14, 0.0), 0.18, col);
        }
        Icon::Library => {
            card(c + vec2(s * 0.1, s * 0.06), 0.0, theme::darker(col, 0.35));
            card(c - vec2(s * 0.04, s * 0.04), 0.0, col);
            let d = s * 0.14;
            let m = c - vec2(s * 0.04, s * 0.04);
            p.add(egui::Shape::convex_polygon(
                vec![m - vec2(0.0, d), m + vec2(d, 0.0), m + vec2(0.0, d), m - vec2(d, 0.0)],
                INK,
                Stroke::NONE,
            ));
        }
        Icon::Graveyard => {
            // A headstone.
            let r = Rect::from_center_size(c, vec2(s * 0.62, s * 0.8));
            let k = (s * 0.3) as u8;
            let round = CornerRadius { nw: k, ne: k, sw: 1, se: 1 };
            p.rect(r, round, col, line, StrokeKind::Outside);
            let ink = Stroke::new((s * 0.09).max(1.0), INK);
            p.line_segment([c - vec2(0.0, s * 0.2), c + vec2(0.0, s * 0.16)], ink);
            p.line_segment([c - vec2(s * 0.13, s * 0.08), c + vec2(s * 0.13, -s * 0.08)], ink);
        }
        Icon::Exile => {
            p.circle(c, s * 0.36, INK, Stroke::new((s * 0.13).max(1.5), col));
            p.circle_filled(c, s * 0.12, col);
        }
        Icon::Lands => {
            let y = c.y + s * 0.36;
            for (x, h, f) in [(0.16, 0.5, 0.3), (-0.12, 0.74, 0.0)] {
                let m = c.x + x * s;
                p.add(egui::Shape::convex_polygon(
                    vec![pos2(m, y - h * s), pos2(m + s * 0.34, y), pos2(m - s * 0.34, y)],
                    theme::darker(col, f),
                    line,
                ));
            }
        }
    }
}

/// A life total on a shield.
fn life_badge(p: &Painter, r: Rect, life: i32, alive: bool, delta: i32, flash: f32) {
    let c = if !alive {
        Color32::from_rgb(60, 62, 78)
    } else if life <= 10 {
        Color32::from_rgb(196, 40, 48)
    } else {
        Color32::from_rgb(48, 58, 112)
    };
    let c = if delta < 0 { theme::mix(c, BAD, flash) } else if delta > 0 { theme::mix(c, GOOD, flash) } else { c };
    let shape = |r: Rect| {
        let k = r.height() * 0.3;
        vec![
            pos2(r.min.x + k * 0.6, r.min.y),
            pos2(r.max.x - k * 0.6, r.min.y),
            pos2(r.max.x, r.min.y + k),
            pos2(r.max.x - k * 0.35, r.max.y - k * 0.8),
            pos2(r.center().x, r.max.y),
            pos2(r.min.x + k * 0.35, r.max.y - k * 0.8),
            pos2(r.min.x, r.min.y + k),
        ]
    };
    let r = r.expand(3.0 * flash);
    let poly = |pts, c| egui::Shape::convex_polygon(pts, c, Stroke::NONE);
    p.add(poly(shape(r.expand(2.5).translate(vec2(0.0, 2.0))), INK));
    p.add(poly(shape(r), theme::lighter(c, 0.4)));
    p.add(poly(shape(r.shrink(1.8)), c));
    let size = r.height() * if life > 99 { 0.5 } else { 0.62 };
    theme::inked_text(p, r.center() - vec2(0.0, r.height() * 0.04), Align2::CENTER_CENTER, &life.to_string(), theme::display(size), Color32::WHITE);
}

/// Where the big card goes: beside the small one, on the side with more room, or where it
/// covers least of `keep`.
fn preview_place(screen: Rect, at: Rect, size: Vec2, keep: &[Rect]) -> Rect {
    let room = screen.shrink(8.0);
    let (right, left) = (at.max.x + 16.0, at.min.x - 16.0 - size.x);
    let xs = if at.center().x < screen.center().x { [right, left] } else { [left, right] };
    let y = at.center().y - size.y / 2.0;
    let spots = [(xs[0], y), (xs[1], y), (xs[0], room.min.y), (xs[0], room.max.y), (xs[1], room.min.y), (xs[1], room.max.y), (room.min.x, y), (room.max.x, y)];
    let place = |(x, y): (f32, f32)| {
        let x = x.min(room.max.x - size.x).max(room.min.x);
        let y = y.min(room.max.y - size.y).max(room.min.y);
        Rect::from_min_size(pos2(x, y), size)
    };
    let cover = |r: &Rect| -> f32 {
        // (The small card itself too, a little: it is under the pointer.)
        let area = |o: &Rect| r.intersect(*o).size().max(Vec2::ZERO);
        keep.iter().map(|o| area(o).x * area(o).y).sum::<f32>() + 0.5 * area(&at).x * area(&at).y
    };
    let mut best = place(spots[0]);
    for s in &spots[1..] {
        let r = place(*s);
        if cover(&r) + 1.0 < cover(&best) {
            best = r;
        }
    }
    best
}

impl GuiApp {
    /// The first of a player's commanders, as a card.
    pub(in crate::gui::play) fn commander_card(&self, v: &GameView, p: usize) -> Card {
        let name = v.players.get(p).map_or("", |x| x.name.split(" + ").next().unwrap_or(""));
        hand_card(&self.db, name)
    }

    /// A player's plate: portrait, name, life, zones, and their commander waiting in the
    /// command zone. A click aims an attack or a choice at the player; otherwise it opens
    /// their board.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plate(&mut self, ui: &mut Ui, v: &GameView, ask: Option<&Ask>, p: usize, r: Rect, kind: Plate, clicks: &mut Vec<Click>) {
        let Some(mut pl) = v.players.get(p).cloned() else { return };
        // A hit still in the air hasn't counted yet.
        pl.life = self.play.fx.life_shown(p, pl.life);
        let me = p == v.seat;
        let painter = ui.painter().clone();
        let own = if me { CYAN } else { seat_color(p, v.seat) };
        // What a click means now.
        let aim = match ask {
            Some(Ask::Attack { defenders, .. }) if !me => defender_of(defenders, p),
            _ => None,
        };
        let option = match ask {
            Some(Ask::Pick { options, .. }) => options.iter().position(|o| option_player(o, v) == Some(p)),
            _ => None,
        };
        let aimed = aim == Some(self.play.attack_target) && aim.is_some();
        let picked = option.is_some_and(|k| self.play.picks.get(k) == Some(&true));
        let time = self.play.drift_time;
        let edge = if aimed {
            ATTACK
        } else if picked {
            SELECT
        } else if aim.is_some() || option.is_some() {
            Color32::from_rgb(214, 224, 255)
        } else if v.active == p {
            own
        } else {
            LINE.gamma_multiply(0.7)
        };
        if aimed || picked || v.active == p {
            gfx::aura(&painter, r, 10.0, 0.0, edge, if aimed || picked { 1.0 } else { 0.6 }, time);
        }
        let fill = if v.active == p { theme::mix(PANEL, own, 0.16) } else { PANEL };
        cel_panel(&painter, r, Cel::new(fill).edge(edge).radius(10.0));

        // The portrait hangs over the plate's left end.
        let side = match kind {
            Plate::Row => r.height() + 8.0,
            Plate::Small => (r.height() * 0.62).min(38.0),
            Plate::Corner => 66.0,
            Plate::Slim => r.height() + 4.0,
        };
        let face = match kind {
            Plate::Row | Plate::Slim => Rect::from_min_size(pos2(r.min.x - 2.0, r.center().y - side / 2.0), Vec2::splat(side)),
            Plate::Small => Rect::from_min_size(r.min + vec2(4.0, 4.0), Vec2::splat(side)),
            Plate::Corner => Rect::from_min_size(r.min + vec2(8.0, 8.0), Vec2::splat(side)),
        };
        let card = self.commander_card(v, p);
        let image = if self.settings.real_images { self.images.thumb(&card).map(|t| t.id()) } else { None };
        let k = side * 0.2;
        painter.rect_filled(face.expand(2.5).translate(vec2(0.0, 2.0)), CornerRadius::from(k + 2.5), INK);
        painter.rect_filled(face, CornerRadius::from(k), if pl.alive { own } else { Color32::from_gray(80) });
        let tint = if pl.alive { Color32::WHITE } else { Color32::from_gray(70) };
        tile::paint_art(&painter, face.shrink(2.5), k - 1.5, 0.0, face.center(), image, &card, tint);
        if !pl.alive {
            let s = Stroke::new(side * 0.09, BAD);
            let x = face.shrink(side * 0.24);
            painter.line_segment([x.left_top(), x.right_bottom()], s);
            painter.line_segment([x.right_top(), x.left_bottom()], s);
        }

        let short = pl.name.split(" + ").next().unwrap_or("").split(", ").next().unwrap_or("");
        let narrow = match kind {
            Plate::Small => r.width() < 90.0,
            Plate::Row => r.width() < 330.0,
            _ => false,
        };
        if narrow && !pl.alive {
            // Out of the game, and the others have the room: just who it was.
            if kind == Plate::Small {
                theme::inked_text(&painter, face.left_top() + vec2(3.0, 0.0), Align2::LEFT_TOP, &format!("P{p}"), theme::display(13.0), Color32::WHITE);
                painter.text(pos2(r.center().x, r.max.y - 9.0), Align2::CENTER_CENTER, "OUT", theme::display(12.5), MUTED);
            } else {
                let x = face.max.x + 9.0;
                let g = elide(&painter, &format!("P{p} · {short}"), theme::display(17.0), MUTED, r.max.x - x - 8.0);
                painter.galley(pos2(x, r.min.y + 4.0), g, MUTED);
                painter.text(pos2(x, r.max.y - 13.0), Align2::LEFT_CENTER, "OUT", theme::display(15.0), MUTED);
            }
            let body = ui.interact(r, ui.scope_id().with(("plate", p)), Sense::click());
            if body.clicked() {
                self.play.focus_opp = if self.play.focus_opp == Some(p) { None } else { Some(p) };
            }
            if let Some(s) = self.play.anchors.seats.get_mut(p) {
                *s = anchors::SeatAnchors { mat: Some(r), life: Some(face), ..Default::default() };
            }
            return;
        }

        // Life.
        let d = self.play.life_delta.get(p).copied().unwrap_or(0);
        let flash = self.play.fade(ui.ctx(), 0.9);
        let life = match kind {
            Plate::Row => Rect::from_min_size(pos2(face.max.x + 8.0, r.center().y - 20.0), vec2(48.0, 42.0)),
            Plate::Small => {
                let x = face.max.x + 5.0;
                Rect::from_min_max(pos2(x, r.min.y + 4.0), pos2((x + 46.0).min(r.max.x - 4.0), r.min.y + 4.0 + side))
            }
            Plate::Corner => Rect::from_min_size(pos2(face.max.x + 11.0, r.min.y + 25.0), vec2(60.0, 56.0)),
            Plate::Slim => Rect::from_min_size(pos2(face.max.x + 7.0, r.center().y - 17.0), vec2(44.0, 36.0)),
        };
        life_badge(&painter, life, pl.life, pl.alive, d, flash);
        if d != 0 && kind != Plate::Small {
            let c = if d < 0 { BAD } else { GOOD };
            let at = if kind == Plate::Corner { life.right_center() + vec2(8.0, 0.0) } else { life.center_top() + vec2(0.0, -4.0) };
            let align = if kind == Plate::Corner { Align2::LEFT_CENTER } else { Align2::CENTER_CENTER };
            theme::inked_text(&painter, at, align, &format!("{:+}", d), theme::display(16.0), c);
        }

        // The name.
        let text_x = life.max.x + 8.0;
        let name_c = if v.active == p { theme::lighter(own, 0.3) } else { TEXT };
        match kind {
            Plate::Row => {
                let g = elide(&painter, &format!("P{p} · {short}"), theme::display(17.0), name_c, r.max.x - text_x - 8.0);
                painter.galley(pos2(text_x, r.min.y + 4.0), g, name_c);
            }
            Plate::Corner => {
                let g = elide(&painter, short, theme::display(17.0), name_c, r.max.x - face.max.x - 20.0);
                painter.galley(pos2(face.max.x + 11.0, r.min.y + 3.0), g, name_c);
            }
            Plate::Small => {
                theme::inked_text(&painter, face.left_top() + vec2(3.0, 0.0), Align2::LEFT_TOP, &format!("P{p}"), theme::display(13.0), Color32::WHITE);
            }
            Plate::Slim => {}
        }

        // Zones: a picture and a number each.
        let mut seat = anchors::SeatAnchors { mat: Some(r), life: Some(life), ..Default::default() };
        let lands = v.perms.iter().filter(|x| x.ctrl == p && x.land);
        let ready = lands.clone().filter(|x| !x.tapped).count();
        let mut zones = vec![
            (Icon::Hand, pl.hand_count.to_string(), Color32::from_rgb(150, 190, 255), "Cards in hand"),
            (Icon::Library, pl.library.to_string(), GOLD, "Cards in the library"),
            (Icon::Graveyard, pl.graveyard.len().to_string(), Color32::from_rgb(176, 184, 206), "Graveyard: click to look"),
            (Icon::Exile, pl.exile.len().to_string(), Color32::from_rgb(196, 160, 255), "Exile: click to look"),
        ];
        if kind == Plate::Small {
            // No room for all: what they hold, what they can still pay with, the graveyard.
            zones.remove(3);
            zones[1] = (Icon::Lands, format!("{}/{}", ready, lands.count()), Color32::from_rgb(170, 200, 120), "Lands: untapped/all");
        }
        let (mut at, size, font) = match kind {
            Plate::Row if r.width() < 330.0 => (pos2(text_x, r.max.y - 13.0), 14.0, 13.5),
            Plate::Row => (pos2(text_x, r.max.y - 13.0), 17.0, 15.0),
            Plate::Corner => (pos2(r.min.x + 12.0, r.max.y - 18.0), 24.0, 19.0),
            Plate::Small => (pos2(r.min.x + 5.0, r.max.y - 9.0), 13.0, 12.5),
            Plate::Slim => (pos2(text_x + 2.0, r.center().y), 20.0, 16.0),
        };
        let gap = if kind == Plate::Small || size == 14.0 { 4.0 } else { size * 0.5 };
        // In a narrow window the last zone gives way to a commander waiting beside it.
        let end = if kind == Plate::Row { r.max.x - 8.0 - 40.0 * pl.command.len() as f32 } else { f32::INFINITY };
        let mut on_zone = false;
        for (i, words, col, hint) in zones {
            let g = painter.layout_no_wrap(words, theme::display(font), TEXT);
            let wide = size + 3.0 + g.size().x;
            if at.x + wide > end {
                break;
            }
            let hit = Rect::from_center_size(pos2(at.x + wide / 2.0, at.y), vec2(wide + 4.0, size + 8.0));
            let look = matches!(i, Icon::Graveyard | Icon::Exile) && kind != Plate::Small;
            let sense = if look { Sense::click() } else { Sense::hover() };
            // (Asked after the plate itself, so it wins the click.)
            let resp = ui.interact(hit, ui.scope_id().with(("zone", p, hint)), sense).on_hover_text(hint);
            on_zone |= resp.hovered() && look;
            if look && resp.hovered() {
                painter.rect_filled(hit, CornerRadius::from(5.0), PANEL_HI);
            }
            icon(&painter, i, pos2(at.x + size / 2.0, at.y), size, col);
            painter.galley(pos2(at.x + size + 3.0, at.y - g.size().y / 2.0), g, TEXT);
            if resp.clicked() {
                self.play.zone_view = Some(p);
            }
            let place = Some(Rect::from_center_size(pos2(at.x + size / 2.0, at.y), Vec2::splat(size)));
            match i {
                Icon::Hand => seat.hand = place,
                Icon::Library => seat.library = place,
                Icon::Graveyard => seat.graveyard = place,
                Icon::Exile => seat.exile = place,
                Icon::Lands => {}
            }
            at.x += wide + gap;
        }
        // Poison, commander damage, mana from rituals.
        let most = pl.commander_damage.iter().filter_map(|d| d.split(' ').next()?.parse::<i32>().ok()).max().unwrap_or(0);
        let mut notes: Vec<(String, Color32, String)> = Vec::new();
        if most > 0 {
            let hint = format!("Commander damage taken: {} (21 from one commander loses)", pl.commander_damage.join(", "));
            notes.push((format!("★{most}/21"), if most >= 14 { BAD } else { WARN }, hint));
        }
        if pl.poison > 0 {
            notes.push((format!("{} poison", pl.poison), GOOD, "Poison counters (10 lose the game)".into()));
        }
        if pl.floating > 0 {
            notes.push((format!("+{} mana", pl.floating), CYAN, "Mana waiting to be spent".into()));
        }
        let mut right = r.max.x - 7.0;
        for (words, c, hint) in notes {
            let g = painter.layout_no_wrap(words, theme::display(font - 1.0), c);
            let y = match kind {
                Plate::Small => r.min.y + 10.0,
                Plate::Corner => r.min.y + 36.0,
                _ => at.y,
            };
            let b = Rect::from_center_size(pos2(right - g.size().x / 2.0, y), g.size());
            if kind == Plate::Small && b.min.x < life.max.x {
                // (No room beside the life at large text; the text view and the log have it.)
                break;
            }
            painter.galley(b.min, g, c);
            ui.interact(b, ui.scope_id().with(("note", p, &hint)), Sense::hover()).on_hover_text(hint);
            right = b.min.x - 8.0;
        }

        // The commander, while it waits in the command zone.
        let room = match kind {
            Plate::Row => Some((r.max.x - 30.0, r.center().y, 34.0)),
            Plate::Corner => Some((r.max.x - 34.0, r.min.y + 54.0, 50.0)),
            Plate::Slim => Some((r.max.x - 24.0, r.center().y - 2.0, 36.0)),
            Plate::Small => None,
        };
        seat.command = Some(face);
        if let Some((x, y, w)) = room {
            for (k, (name, tax)) in pl.command.iter().enumerate() {
                let card = hand_card(&self.db, name);
                let c = Rect::from_center_size(pos2(x - k as f32 * (w + 6.0), y), vec2(w, w * 1.12));
                let resp = ui.interact(c, ui.scope_id().with(("command", p, k)), if me { Sense::click() } else { Sense::hover() });
                self.note_hover(&resp, name);
                on_zone |= resp.hovered();
                if resp.hovered() {
                    self.play.hover_rect = Some(c);
                }
                let can = match ask {
                    Some(Ask::Act { actions, .. }) if me => actions
                        .iter()
                        .find(|a| a.card.as_deref() == Some(name.as_str()) && a.label.contains("command zone"))
                        .filter(|a| a.payable || a.auto_ok)
                        .map(|a| if a.payable { GLOW_PAY } else { GLOW_AUTO }),
                    _ => None,
                };
                if let Some(g) = can {
                    gfx::aura(&painter, c, w * 0.12, 0.0, g, 1.0, time);
                    painter.rect_filled(c.expand(3.5), CornerRadius::from(w * 0.12 + 3.0), g);
                }
                painter.rect_filled(c.expand(2.0), CornerRadius::from(w * 0.12 + 1.5), INK);
                let img = if self.settings.real_images { self.images.thumb(&card).map(|t| t.id()) } else { None };
                tile::paint_art(&painter, c, w * 0.12, 0.0, c.center(), img, &card, Color32::WHITE);
                let word = if *tax > 0 { format!("+{tax}") } else { "★".into() };
                theme::inked_text(&painter, c.right_top() + vec2(-2.0, 1.0), Align2::CENTER_CENTER, &word, theme::display((w * 0.3).max(12.0)), GOLD);
                if resp.clicked() {
                    clicks.push(Click::Command(name.clone()));
                }
                resp.on_hover_text(format!("In the command zone (tax {tax})"));
                seat.command = Some(c);
            }
        }
        if let Some(s) = self.play.anchors.seats.get_mut(p) {
            *s = seat;
        }

        // The plate itself.
        let body = ui.interact(face.union(Rect::from_min_max(r.min, pos2(life.max.x, r.max.y))), ui.scope_id().with(("plate", p)), Sense::click());
        if body.clicked() && !on_zone {
            if let Some(d) = aim {
                self.play.attack_target = d;
            } else if let (Some(k), Some(Ask::Pick { min, max, .. })) = (option, ask) {
                self.choose(k, *min, *max);
            } else if !me {
                self.play.focus_opp = if self.play.focus_opp == Some(p) { None } else { Some(p) };
            }
        }
        let hint = if aim.is_some() {
            "Attack this player"
        } else if option.is_some() {
            "Choose this player"
        } else if me {
            ""
        } else {
            "Look at this board"
        };
        if !hint.is_empty() && !on_zone {
            body.on_hover_text(format!("{}: {}", pl.name, hint));
        }
    }

    /// The line across the middle: round and turn, the steps, and what just happened.
    pub(super) fn turn_track(&mut self, ui: &mut Ui, v: &GameView, r: Rect) {
        let painter = ui.painter().clone();
        let phone = Self::narrow(ui);
        let mine = v.active == v.seat;
        let c = if mine { CYAN } else { seat_color(v.active, v.seat) };
        painter.line_segment([r.left_center(), r.right_center()], Stroke::new(4.0, INK));
        painter.line_segment([r.left_center(), r.right_center()], Stroke::new(1.5, theme::darker(c, 0.35)));
        // Whose turn, on a slanted flag.
        let who = if mine { "YOUR TURN".to_string() } else { format!("P{}'S TURN", v.active) };
        let words = format!("{who}  ·  {}", v.round);
        let size = if phone { 14.0 } else { 17.0 };
        let wide = painter.layout_no_wrap(words.clone(), theme::display(size), INK).size().x + r.height() * 1.6;
        let flag = Rect::from_min_size(r.min, vec2(wide, r.height()));
        theme::ribbon(&painter, flag.shrink2(vec2(2.0, 2.0)), &words, c, size);
        ui.interact(flag, ui.scope_id().with("round"), Sense::hover()).on_hover_text(format!("Round {}", v.round));

        // The steps. The engine names the step at your questions only: in a bot's turn, what
        // is on the table says it.
        let fighting = v.perms.iter().any(|x| x.attacking);
        let now = if self.play.ask.is_some() || mine {
            step_index(&v.phase)
        } else if fighting {
            Some(4)
        } else {
            Some(2)
        };
        if phone {
            if r.max.x - flag.max.x < 60.0 {
                return;
            }
            let step = v.phase.split(" (P").next().unwrap_or(&v.phase);
            let g = elide(&painter, step, theme::label(14.0), MUTED, r.max.x - flag.max.x - 16.0);
            let b = Rect::from_center_size(pos2(flag.max.x + 10.0 + g.size().x / 2.0, r.center().y), g.size());
            painter.rect_filled(b.expand2(vec2(5.0, 1.0)), CornerRadius::from(5.0), INK);
            painter.galley(b.min, g, TEXT);
            return;
        }
        const SHORT: [&str; 8] = ["UPKEEP", "DRAW", "MAIN", "COMBAT", "ATTACK", "BLOCK", "MAIN 2", "END"];
        let step = 74.0f32.min((r.width() - 2.0 * wide.max(210.0) - 20.0) / 8.0);
        if step < 30.0 {
            return;
        }
        let x0 = r.center().x - step * 3.5;
        for (k, name) in SHORT.iter().enumerate() {
            let on = now == Some(k);
            let at = pos2(x0 + step * k as f32, r.center().y);
            if on {
                theme::ribbon(&painter, Rect::from_center_size(at, vec2(step + 8.0, r.height() - 4.0)), name, c, 15.0);
            } else {
                let g = painter.layout_no_wrap(name.to_string(), theme::label((step * 0.19).clamp(9.0, 13.0)), MUTED);
                let b = Rect::from_center_size(at, g.size());
                painter.rect_filled(b.expand2(vec2(6.0, 1.0)), CornerRadius::from(6.0), INK);
                let done = now.is_some_and(|n| k < n);
                painter.galley(b.min, g, if done { theme::darker(MUTED, 0.45) } else { MUTED });
            }
        }
    }

    /// What the others did since your turn, or else the latest event, as one quiet line; a
    /// click opens the whole of it.
    pub(super) fn news(&mut self, ui: &mut Ui, v: &GameView) {
        let turns: Vec<recap::TurnRecap> = self
            .play
            .recap
            .iter()
            .filter(|t| t.player != v.seat || !recap::in_words(t, v.seat).is_empty() || recap::casts_in_words(t).is_some())
            .cloned()
            .collect();
        if !turns.is_empty() && self.play.ask.is_some() {
            self.recap_strip(ui, v, &turns);
        }
        if self.play.ask.is_none() && self.play.over.is_none() {
            // While the others play: what just happened, told in the log's words.
            let mut last: Vec<(String, Color32)> = Vec::new();
            for l in self.play.log.iter().rev().take(60) {
                let line = split_round(l).1.trim();
                if line.is_empty() || is_debug(l) || private_to_a_bot(l, v.seat, v.players.len()) {
                    continue;
                }
                let c = actor(line).map_or(MUTED, |p| seat_color(p, v.seat));
                last.push((recap::tidy_line(line, v.seat).trim().to_string(), c));
                if last.len() == 2 {
                    break;
                }
            }
            for (l, c) in last.into_iter().rev() {
                ui.add(egui::Label::new(RichText::new(l).small().color(c)).truncate());
            }
        }
    }

    /// The stack, as cards you can read: the next to resolve in front.
    pub(super) fn stack_view(&mut self, ui: &mut Ui, v: &GameView, area: Rect) {
        if v.stack.is_empty() {
            return;
        }
        let painter = ui.painter().clone();
        let n = v.stack.len();
        let shown = n.min(5);
        let w = (area.height() * 0.72 / CARD_RATIO).min(area.width() - 14.0 * (shown as f32 - 1.0)).clamp(64.0, 190.0);
        let h = w * CARD_RATIO;
        let time = self.play.drift_time;
        for (k, it) in v.stack.iter().enumerate() {
            // Those deep below sit where the last shown one does.
            let depth = (n - 1 - k).min(shown - 1) as f32;
            let r = Rect::from_min_size(
                pos2(area.max.x - w - 6.0 - depth * 14.0, area.center().y - h / 2.0 + 8.0 - depth * 12.0),
                vec2(w, h),
            );
            let card = hand_card(&self.db, &it.name);
            let col = if it.ctrl == v.seat { CYAN } else { seat_color(it.ctrl, v.seat) };
            let radius = w * 0.05;
            painter.rect_filled(r.expand(4.0).translate(vec2(3.0, 6.0)), CornerRadius::from(radius + 4.0), Color32::from_black_alpha(170));
            if k + 1 == n {
                gfx::aura(&painter, r, radius, 0.0, col, 1.0, time);
            }
            painter.rect_filled(r.expand(3.5), CornerRadius::from(radius + 3.5), col);
            let tex = if self.settings.real_images { self.images.thumb(&card) } else { None };
            paint_card(ui, r, &CardLook { card: &card, width: w, image: tex.as_ref(), badge: None, dimmed: false, selected: false }, false);
            let resp = ui.interact(r, ui.scope_id().with(("stack", k)), Sense::click());
            self.note_hover(&resp, &it.name);
            if resp.hovered() {
                self.play.hover_rect = Some(r);
            }
            if resp.clicked() && Self::narrow(ui) {
                self.play.inspect = Some(Inspect { key: format!("look {}", it.name), card, note: String::new(), items: Vec::new() });
            }
            self.play.anchors.stack.push(r);
            if k + 1 == n {
                let who = if it.ctrl == v.seat { "YOU".to_string() } else { format!("P{}", it.ctrl) };
                let words = match (it.ability, n) {
                    (true, _) => format!("{who} · ABILITY"),
                    (false, 1) => format!("{who} · SPELL"),
                    (false, n) => format!("{who} · 1 OF {n}"),
                };
                let flag = Rect::from_center_size(r.center_top() - vec2(0.0, 6.0), vec2(w * 0.94, (w * 0.17).clamp(17.0, 26.0)));
                theme::ribbon(&painter, flag, &words, col, flag.height() * 0.68);
            }
        }
    }

    /// The card under the pointer, big, beside it (a computer; a phone's tap opens it).
    pub(super) fn preview(&mut self, ctx: &egui::Context, ask: Option<&Ask>) {
        let Some(at) = self.play.hover_rect.take() else {
            self.play.hover_since = None;
            return;
        };
        let now = ctx.input(|i| i.time);
        let name = self.play.hover.clone().unwrap_or_default();
        let since = match &self.play.hover_since {
            Some((n, t)) if *n == name => *t,
            _ => {
                self.play.hover_since = Some((name.clone(), now));
                now
            }
        };
        const REST: f64 = 0.18;
        if now - since < REST {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(REST));
            return;
        }
        let token = self.play.token_hover.as_ref().filter(|t| t.0 == name).map(|t| t.1.clone());
        let Some(card) = self.db.get(&name).cloned().or(token) else { return };
        let screen = ctx.content_rect();
        let h = (screen.height() * 0.56).min(470.0);
        let w = h / CARD_RATIO;
        // While you choose on the table, the other choices stay in view.
        let keep: Vec<Rect> = match ask {
            Some(Ask::Pick { perms, .. }) => {
                perms.iter().flatten().filter_map(|id| self.play.anchors.perms.get(id)).copied().filter(|r| !r.contains(at.center())).collect()
            }
            _ => Vec::new(),
        };
        let r = preview_place(screen, at, vec2(w, h), &keep);
        let tex = self.full_texture(&card);
        egui::Area::new(egui::Id::unique("table_preview"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .fixed_pos(r.min)
            .show(ctx, |ui| {
                ui.allocate_exact_size(r.size(), Sense::hover());
                let k = CornerRadius::from(w * 0.05 + 4.0);
                ui.painter().rect_filled(r.expand(4.0).translate(vec2(4.0, 7.0)), k, Color32::from_black_alpha(190));
                ui.painter().rect_filled(r.expand(4.0), k, INK);
                paint_card(ui, r, &CardLook { card: &card, width: w, image: tex.as_ref(), badge: None, dimmed: false, selected: false }, false);
                if let Some(back) = card.back_face() {
                    let b = Rect::from_min_max(pos2(r.min.x, r.max.y - h * 0.2), r.max);
                    cel_panel(ui.painter(), b, Cel::new(PANEL).lift(0.0));
                    let g = ui.painter().layout(format!("Other side: {} - {}", back.name, back.oracle_text), FontId::proportional(12.0), TEXT, w - 16.0);
                    ui.painter().with_clip_rect(b.shrink(6.0)).galley(b.min + vec2(8.0, 8.0), g, TEXT);
                }
            });
    }

    /// "Your turn" across the table for a moment when your turn starts.
    pub(super) fn table_banner(&mut self, ctx: &egui::Context) {
        let Some(text) = self.play.banner.clone() else { return };
        let mine = text.starts_with("Your turn");
        if !mine || self.play.over.is_some() {
            self.play.banner = None;
            return;
        }
        let now = ctx.input(|i| i.time);
        let age = (now - *self.play.banner_at.get_or_insert(now)) as f32;
        const SHOW: f32 = 1.3;
        if age > SHOW {
            self.play.banner = None;
            return;
        }
        ctx.request_repaint();
        // It sweeps in from the left, waits, and leaves to the right. (With the effects off it
        // is only there.)
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        let still = self.play.fx.level == crate::gui::fx::Level::Off;
        let come = if still { 1.0 } else { ease(age / 0.28) };
        let go = if still { 0.0 } else { ((age - (SHOW - 0.25)) / 0.25).clamp(0.0, 1.0).powi(2) };
        let table = self.play.anchors.table;
        let small = table.width() < 700.0;
        let size = if small { vec2(table.width() * 0.86, 56.0) } else { vec2(560.0, 88.0) };
        let x = table.center().x + (come - 1.0) * table.width() + go * table.width();
        let r = Rect::from_center_size(pos2(x, table.center().y), size);
        let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("turn_banner")));
        for (k, c) in [(26.0, theme::darker(CYAN, 0.55)), (13.0, theme::darker(CYAN, 0.3))] {
            theme::ribbon(&p, r.translate(vec2(-k, k * 0.35)), "", c, 1.0);
        }
        theme::ribbon(&p, r, "YOUR TURN", CYAN, if small { 34.0 } else { 56.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_big_card_leaves_the_other_choice_in_view() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0));
        let card = |x: f32| Rect::from_min_size(pos2(x, 220.0), vec2(100.0, 130.0));
        let size = vec2(336.0, 470.0);
        assert_eq!(preview_place(screen, card(500.0), size, &[]).min.x, 616.0);
        let r = preview_place(screen, card(500.0), size, &[card(610.0)]);
        assert!(!r.intersects(card(610.0)) && screen.contains_rect(r), "{r:?}");
        assert!(!r.intersects(card(500.0)), "{r:?}");
    }
}
