//! The battlefields: whose permanents go where, what each can do now, and combat's arrows.

use super::tile::{self, Tile};
use super::*;
use crate::gui::theme::{self, ATTACK, BLOCK, CYAN, GOLD, INK};

/// A permanent with those attached to it, or a stack of lands alike.
struct Pile<'a> {
    perm: &'a PermView,
    count: usize,
    /// Auras and equipment on it, tucked behind.
    on: Vec<&'a PermView>,
}

/// What a permanent's glow and label say about the question asked.
#[derive(Default)]
struct Mark {
    glow: Option<Color32>,
    label: Option<(String, Color32)>,
}

const CAN: Color32 = Color32::from_rgb(214, 224, 255);

impl GuiApp {
    /// What `x` is doing, or could do now.
    fn mark(&self, v: &GameView, ask: Option<&Ask>, x: &PermView) -> Mark {
        let mut m = Mark::default();
        let play = &self.play;
        match ask {
            Some(Ask::Act { actions, .. }) => {
                // (By name only for your own permanents, and never the cast of another copy
                // in your hand: an opponent's Sol Ring glowed with yours.)
                let mine = |a: &ActOption| {
                    let cast = a.label.starts_with("Cast ") || a.label.starts_with("Play land");
                    a.perm.is_some() || x.ctrl == v.seat && !cast
                };
                let can = actions.iter().find(|a| mine(a) && on_object(a, &x.name, Some(x.id)) && (a.payable || a.auto_ok));
                m.glow = can.map(|a| if a.payable { GLOW_PAY } else { GLOW_AUTO });
            }
            Some(Ask::Attack { attackers, walkers, defenders, .. }) => {
                if let Some(d) = option_of(walkers, x.id) {
                    m.glow = Some(if play.attack_target == d { ATTACK } else { CAN });
                }
                if let Some(k) = attackers.iter().position(|a| a.0 == x.id) {
                    let at = play.attacks.get(k).copied().flatten();
                    m.glow = Some(if at.is_some() { ATTACK } else { CAN });
                    m.label = at.map(|d| {
                        let who = match walkers.get(d).copied().flatten() {
                            // (The arrow shows which planeswalker.)
                            Some(_) => "PW",
                            None => defenders.get(d).and_then(|s| s.split_whitespace().next()).unwrap_or("?"),
                        };
                        (format!("› {who}"), ATTACK)
                    });
                }
            }
            Some(Ask::Block { attackers, blockers, .. }) => {
                if attackers.iter().any(|a| a.0 == x.id) {
                    m.glow = Some(if play.block_sel == Some(x.id) { SELECT } else { ATTACK });
                } else if let Some(k) = blockers.iter().position(|b| b.0 == x.id) {
                    let on = play.blocks.get(k).copied().flatten();
                    m.glow = Some(if on.is_some() { BLOCK } else { CAN });
                    m.label = on.and_then(|a| attackers.iter().find(|t| t.0 == a)).map(|t| {
                        let name = option_card_name(&t.1);
                        (format!("× {}", name.split([',', ' ']).next().unwrap_or(name)), BLOCK)
                    });
                }
            }
            Some(Ask::Pick { perms, .. }) => {
                if let Some(k) = option_of(perms, x.id) {
                    m.glow = Some(if play.picks.get(k) == Some(&true) { SELECT } else { CAN });
                }
            }
            _ => {}
        }
        if m.glow.is_none() {
            // A mana source you can tap now glows only while you pay.
            let paying = matches!(ask, Some(Ask::Pay { .. }));
            m.glow = if x.attacking {
                Some(ATTACK)
            } else if x.blocking {
                Some(BLOCK)
            } else if paying && play.edits_ok && x.ctrl == v.seat && v.sources.iter().any(|s| s.id == x.id) {
                Some(GLOW_PAY)
            } else if play.new_ids.contains(&x.id) && x.ctrl != v.seat {
                // Arrived since your last decision.
                Some(CYAN.gamma_multiply(0.8))
            } else {
                None
            };
        }
        m
    }

    /// One permanent, gliding to its place, with its clicks.
    #[allow(clippy::too_many_arguments)]
    fn perm(&mut self, ui: &mut Ui, v: &GameView, ask: Option<&Ask>, x: &PermView, home: Rect, count: usize, clicks: &mut Vec<Click>) {
        let mark = self.mark(v, ask, x);
        let art = self.play.token_pick.get(&x.id).copied().flatten();
        let card = perm_card(&self.db, x, art);
        let image = if self.settings.real_images { self.images.thumb(&card).map(|t| t.id()) } else { None };
        // An attacker steps forward (yours up, the others' down).
        let ahead = x.attacking || mark.label.as_ref().is_some_and(|l| l.1 == ATTACK);
        let step = if ahead { home.height() * 0.13 * if x.ctrl == v.seat { -1.0 } else { 1.0 } } else { 0.0 };
        let goal = home.translate(vec2(0.0, step));
        let (r, angle) = self.play.glide(ui.ctx(), x.id, goal, if x.tapped && !ahead { tile::TAPPED } else { 0.0 });
        self.play.anchors.perms.insert(x.id, r);
        self.play.anchors.looks.insert(x.id, anchors::Look {
            name: x.name.clone(),
            image,
            tile: Some(tile::art_uv(r.width() / r.height())),
            color: tile::tone(&card),
            power: x.p as i32,
            creature: x.creature,
            land: x.land,
        });
        // In flight: the effects draw it, its place stays empty.
        if self.play.fx.hidden(x.id) || self.play.fx.away(x.id) {
            return;
        }
        let resp = ui.interact(r, ui.scope_id().with(("perm", x.id)), Sense::click());
        self.note_hover(&resp, &x.name);
        if resp.long_touched() {
            self.play.inspect = Some(self.inspect_perm(v, x, Vec::new()));
        }
        if resp.hovered() {
            self.play.hover_rect = Some(r);
            if x.token {
                self.play.token_hover = Some((x.name.clone(), card.clone()));
            }
        }
        let time = ui.input(|i| i.time) as f32;
        tile::paint_tile(ui.painter(), r, &Tile {
            card: &card,
            perm: x,
            image,
            count,
            angle,
            glow: mark.glow,
            label: mark.label,
            hovered: resp.hovered(),
            mine: x.ctrl == v.seat,
            time,
        });
        if resp.clicked() {
            clicks.push(Click::Perm(x.id));
        }
    }

    /// A player's battlefield. `up`: theirs, seen from across the table (creatures at the
    /// bottom, nearest the middle). `small`: a phone's opponent, without lands when the room
    /// is short (their plate counts them).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn board(&mut self, ui: &mut Ui, v: &GameView, ask: Option<&Ask>, p: usize, area: Rect, up: bool, small: bool, clicks: &mut Vec<Click>) {
        // What is attached to something in play sits with it, whoever controls it.
        let host = |x: &PermView| x.attached.filter(|h| v.perms.iter().any(|y| y.id == *h));
        let attached = |id: u32| v.perms.iter().filter(|y| host(y) == Some(id)).collect::<Vec<_>>();
        let own: Vec<&PermView> = v.perms.iter().filter(|x| x.ctrl == p && host(x).is_none()).collect();
        let picks = &self.play.picks;
        let asked = |x: &PermView| match ask {
            Some(Ask::Pick { perms, .. }) => option_of(perms, x.id).map_or(0, |k| if picks.get(k) == Some(&true) { 2 } else { 1 }),
            _ => 0,
        };
        let mut front: Vec<Pile> = Vec::new();
        let mut back: Vec<Pile> = Vec::new();
        let mut lands: Vec<Pile> = Vec::new();
        for x in own {
            let on = attached(x.id);
            if x.creature || x.planeswalker {
                front.push(Pile { perm: x, count: 1, on });
            } else if !x.land {
                back.push(Pile { perm: x, count: 1, on });
            } else if let Some(g) = lands.iter_mut().find(|g| on.is_empty() && g.on.is_empty() && same_stack(g.perm, x)) {
                // A stack stands for the land in it that is chosen, or else one that the
                // question is about, if any.
                g.count += 1;
                if asked(x) > asked(g.perm) {
                    g.perm = x;
                }
            } else {
                lands.push(Pile { perm: x, count: 1, on });
            }
        }
        lands.sort_by(|a, b| a.perm.tapped.cmp(&b.perm.tapped).then_with(|| a.perm.name.cmp(&b.perm.name)));
        let gap = if small { 4.0 } else { (area.width() * 0.012).clamp(5.0, 14.0) };
        let (max_w, min_w) = if small { (52.0, 24.0) } else if up { (104.0, 34.0) } else { (128.0, 44.0) };
        if small && area.height() < 110.0 {
            lands.clear();
        }
        back.extend(lands);
        // Rows: creatures get the larger share. A row that is empty gives its room away.
        let share = match (front.is_empty(), back.is_empty()) {
            (true, _) => 0.0,
            (_, true) => 1.0,
            _ => 0.57,
        };
        let split = (area.height() - gap) * share;
        let (fr, br) = if up {
            let y = area.max.y - split;
            (Rect::from_min_max(pos2(area.min.x, y), area.max), Rect::from_min_max(area.min, pos2(area.max.x, y - gap)))
        } else {
            let y = area.min.y + split;
            (Rect::from_min_max(area.min, pos2(area.max.x, y)), Rect::from_min_max(pos2(area.min.x, y + gap), area.max))
        };
        for (row, r, scale) in [(back, br, 0.8), (front, fr, 1.0)] {
            // Room above for what is attached.
            let deep = row.iter().map(|g| g.on.len()).max().unwrap_or(0) as f32;
            let peek = (r.height() * 0.16).min(20.0);
            let inner = Rect::from_min_max(pos2(r.min.x, r.min.y + (deep * peek).min(r.height() * 0.4)), r.max).shrink2(vec2(6.0, 4.0));
            let spots = tile::place(inner, row.len(), max_w * scale, min_w * scale, gap);
            for (g, spot) in row.iter().zip(spots) {
                for (k, a) in g.on.iter().enumerate().rev() {
                    self.perm(ui, v, ask, a, spot.translate(vec2(0.0, -peek * (k as f32 + 1.0))), 1, clicks);
                }
                self.perm(ui, v, ask, g.perm, spot, g.count, clicks);
            }
        }
    }

    /// Combat as arrows: each attacker to the player it attacks, each blocker to the attacker
    /// it blocks (including the attacks and blocks you are choosing now); and while you
    /// choose a target, one from what asks to the pointer.
    pub(super) fn combat_arrows(&self, ui: &Ui, v: &GameView, ask: Option<&Ask>) {
        let mut attacks: Vec<(u32, usize)> = v.perms.iter().filter_map(|x| x.attack_target.map(|d| (x.id, d))).collect();
        let mut blocks: Vec<(u32, u32)> = v.perms.iter().filter_map(|x| x.blocks.map(|a| (x.id, a))).collect();
        // Each attacker you are sending at a planeswalker, and which.
        let mut at_walkers: Vec<(u32, u32)> = Vec::new();
        match ask {
            Some(Ask::Attack { attackers, defenders, walkers, .. }) => {
                for ((id, _), d) in attackers.iter().zip(&self.play.attacks) {
                    if let Some(w) = d.and_then(|d| walkers.get(d).copied().flatten()) {
                        at_walkers.push((*id, w));
                    }
                    if let Some(p) = d.and_then(|d| (0..v.players.len()).find(|&p| defender_of(defenders, p) == Some(d))) {
                        attacks.push((*id, p));
                    }
                }
            }
            Some(Ask::Block { blockers, .. }) => {
                blocks.extend(blockers.iter().zip(&self.play.blocks).filter_map(|((id, _, _), a)| a.map(|a| (*id, a))));
            }
            _ => {}
        }
        // (`perms` keeps the places of permanents that left: these are all in play.)
        let at = |id: &u32| self.play.anchors.perms.get(id).copied();
        let painter = ui.painter();
        let time = ui.input(|i| i.time) as f32;
        for (id, p) in attacks {
            let goal = self.play.anchors.seats.get(p).and_then(|s| s.life.or(s.mat));
            if let (Some(r), Some(m)) = (at(&id), goal) {
                arrow(painter, r.center(), beside(m, r.center()), ATTACK, time);
            }
        }
        for (a, w) in at_walkers {
            if let (Some(ra), Some(rw)) = (at(&a), at(&w)) {
                arrow(painter, ra.center(), rw.center(), ATTACK, time);
            }
        }
        for (b, a) in blocks {
            if let (Some(rb), Some(ra)) = (at(&b), at(&a)) {
                arrow(painter, rb.center(), ra.center(), BLOCK, time);
            }
        }
        // (A finger isn't there to follow.)
        if let (Some(Ask::Pick { prompt, options, perms, max, .. }), false) = (ask, Self::narrow(ui)) {
            if !self.play.pick_list && all_on_table(options, perms, *max, v) {
                let asks = recap::prompt_card(prompt).and_then(|n| v.perms.iter().find(|x| x.name == n && x.ctrl == v.seat));
                let from = self.play.anchors.stack.last().copied().or_else(|| asks.and_then(|x| at(&x.id)));
                if let (Some(from), Some(to)) = (from, ui.ctx().pointer_hover_pos()) {
                    if !from.contains(to) && self.play.anchors.table.contains(to) {
                        arrow(painter, from.center(), to, GOLD, time);
                    }
                }
            }
        }
    }
}

/// Where an arrow from `from` touches `r`: at its edge, so what is written there stays
/// readable.
fn beside(r: Rect, from: Pos2) -> Pos2 {
    let d = from - r.center();
    let reach = (r.width() * 0.5 + 3.0) / d.x.abs().max(0.01);
    let reach = reach.min((r.height() * 0.5 + 3.0) / d.y.abs().max(0.01));
    r.center() + d * reach.min(1.0)
}

/// A curved, inked arrow that swells towards its head.
fn arrow(painter: &egui::Painter, from: Pos2, to: Pos2, col: Color32, time: f32) {
    let d = to - from;
    let len = d.length();
    if len < 24.0 {
        return;
    }
    let side = vec2(-d.y, d.x) / len;
    let bend = side * (len * 0.14).min(70.0) * if d.x < 0.0 { 1.0 } else { -1.0 };
    let ctrl = from + d * 0.5 + bend;
    let at = |t: f32| {
        let u = 1.0 - t;
        pos2(
            u * u * from.x + 2.0 * u * t * ctrl.x + t * t * to.x,
            u * u * from.y + 2.0 * u * t * ctrl.y + t * t * to.y,
        )
    };
    // Slimmer over a phone's short ways.
    let slim = (len / 420.0).clamp(0.6, 1.0);
    let head = (22.0 * slim).min(len * 0.3);
    let end = 1.0 - head / len;
    const N: usize = 18;
    for (grow, c) in [(2.5, INK), (0.0, col)] {
        let mut m = egui::Mesh::default();
        for k in 0..=N {
            let t = 0.06 + (end - 0.06) * k as f32 / N as f32;
            let p = at(t);
            let dir = (at(t + 0.01) - at(t - 0.01)).normalized();
            let n = vec2(-dir.y, dir.x) * ((1.5 + 4.0 * t) * slim + grow);
            // Light runs along it.
            let run = ((t * 4.0 - time * 1.6).fract() + 1.0).fract();
            let c = if grow > 0.0 { c } else { theme::lighter(c, if run > 0.8 { 0.55 } else { 0.0 }) };
            m.colored_vertex(p + n, c);
            m.colored_vertex(p - n, c);
            if k > 0 {
                let i = 2 * k as u32;
                m.add_triangle(i - 2, i - 1, i);
                m.add_triangle(i - 1, i, i + 1);
            }
        }
        painter.add(m);
        let base = at(end);
        let dir = (to - base).normalized();
        let n = vec2(-dir.y, dir.x) * (12.0 * slim + grow);
        painter.add(egui::Shape::convex_polygon(
            vec![to + dir * grow * 1.6, base + n - dir * grow, base - n - dir * grow],
            c,
            Stroke::NONE,
        ));
    }
}

