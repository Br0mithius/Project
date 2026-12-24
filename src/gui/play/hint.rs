//! "What should I play?": the main phase hint (`playtest::play_hint`) in the Play tab.
use super::*;
use crate::playtest::play_hint::{self, Play, Tries, Verdict};
use egui::Align2;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// How long the hint may take.
const SECS: f32 = 4.0;

/// What the hint knows and doesn't.
const FAIR: &str = "It doesn't look at hidden cards: the opponents' hands and every library are dealt again for each try. It does know which cards are in each deck.";

/// The hint at a main phase question.
pub(super) struct PlayHint {
    /// The question it is for (a new question drops it).
    ask: Ask,
    plays: Vec<(Play, String)>,
    /// Waiting for the engine's record of the answers so far.
    pub(super) wait_dump: bool,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    started: Option<web_time::Instant>,
    rx: Option<Receiver<Tries>>,
    /// What came of it (None inside: too few tries got done).
    result: Option<Option<Verdict>>,
    failed: Option<String>,
    /// Frames still to draw after the window's contents changed: it is placed by the height
    /// it had the frame before.
    settle: u8,
}

impl Drop for PlayHint {
    fn drop(&mut self) {
        // A dropped hint (new question, new game) stops its tries.
        self.cancel.store(true, Relaxed);
    }
}

/// A play in a few words: "Cast Cloudblazer", "Play Swamp", an ability up to its cost.
fn short(label: &str) -> String {
    let l = match label.split_once(": ") {
        Some(("Play land", land)) => format!("Play {}", land),
        // ("Thor: {2}{R}: deals 3 damage ...")
        Some((name, rest)) => {
            let cost = rest.split_once(": ").map_or(rest, |(cost, _)| cost);
            format!("{}'s ability ({})", name, cost.to_uppercase())
        }
        _ => label.replace(" from the command zone", ""),
    };
    if l.chars().count() > 60 {
        format!("{}...", l.chars().take(57).collect::<String>())
    } else {
        l
    }
}

/// "A", "A or B", "A, B or C" and how many more.
fn or_list(names: &[String]) -> String {
    let shown = &names[..names.len().min(3)];
    match (shown, names.len() - shown.len()) {
        ([], _) => String::new(),
        ([a], 0) => a.clone(),
        (v, 0) => format!("{} or {}", v[..v.len() - 1].join(", "), v[v.len() - 1]),
        (v, n) => format!("{} or {} other{}", v.join(", "), n, if n == 1 { "" } else { "s" }),
    }
}

impl GuiApp {
    /// Reads the tries as they come in (every frame).
    pub(super) fn play_hint_poll(&mut self, ctx: &egui::Context) {
        let Some(h) = self.play.play_hint.as_mut() else { return };
        if h.settle > 0 {
            h.settle -= 1;
            ctx.request_repaint();
        }
        let Some(rx) = &h.rx else { return };
        match rx.try_recv() {
            Ok(t) => {
                h.result = Some(play_hint::verdict(&h.plays, &t));
                h.rx = None;
                h.settle = 3;
                ctx.request_repaint();
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                h.failed = Some("The hint stopped early. Try it again.".into());
                h.rx = None;
                h.settle = 3;
                ctx.request_repaint();
            }
            Err(_) => ctx.request_repaint_after(std::time::Duration::from_millis(150)),
        }
    }

    /// Asks the engine for its record of the answers so far; the hint starts when it arrives.
    pub(super) fn request_play_hint(&mut self) {
        let Some(ask) = self.play.ask.clone() else { return };
        let Some(h) = &self.play.handle else { return };
        let plays = play_hint::plays(&ask);
        if plays.is_empty() || h.tx.send(ToEngine::Dump).is_err() {
            return;
        }
        self.play.play_hint = Some(PlayHint {
            ask,
            plays,
            wait_dump: true,
            done: Default::default(),
            cancel: Default::default(),
            started: None,
            rx: None,
            result: None,
            failed: None,
            settle: 0,
        });
    }

    /// Tries the plays: on the web workers in the browser, on every core on the desktop.
    pub(super) fn start_play_hint(&mut self, answers: Vec<Answer>) {
        let Some(setup) = self.play.setup.clone() else { return };
        let Some(h) = self.play.play_hint.as_mut() else { return };
        h.wait_dump = false;
        let report = Report { note: String::new(), setup, answers };
        let (tx, rx) = std::sync::mpsc::channel();
        let (plays, done, cancel) = (h.plays.clone(), h.done.clone(), h.cancel.clone());
        #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
        {
            let ms = (SECS * 1000.0) as u32;
            if !crate::webjobs::plays(&self.coll, &self.rules, &report, &plays, play_hint::DEALS, ms, done, cancel, tx) {
                h.failed = Some("The hint needs the browser's background workers, which didn't start here.".into());
                return;
            }
        }
        #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
        {
            let db = self.db.clone();
            crate::par::spawn(move || {
                let deadline = web_time::Instant::now() + std::time::Duration::from_secs_f32(SECS);
                let t = play_hint::tries_on_all_cores(&report, &db, &plays, play_hint::DEALS, Some(deadline), done, cancel);
                let _ = tx.send(t);
            });
        }
        h.started = Some(web_time::Instant::now());
        h.rx = Some(rx);
    }

    /// Whether the hint can be asked for now: your main phase, with something to play and no
    /// mana floating (the tries wouldn't have it).
    fn can_hint(&self) -> bool {
        self.play.ask.as_ref().is_some_and(|a| !play_hint::plays(a).is_empty())
            && self.play.view.as_ref().is_some_and(|v| v.pool.iter().all(|&n| n == 0))
    }

    /// Key H in a main phase, or the hint's button.
    pub(super) fn ask_play_hint(&mut self) {
        if self.can_hint() && self.play.play_hint.is_none() {
            self.request_play_hint();
        }
    }

    /// The hint's button next to the main phase's others. True if it was clicked.
    pub(super) fn play_hint_button(&mut self, ui: &mut Ui, text: &str) -> bool {
        if !matches!(self.play.ask, Some(Ask::Act { window: false, .. })) {
            return false;
        }
        let nothing = self.play.ask.as_ref().is_some_and(|a| play_hint::plays(a).is_empty());
        let on = self.can_hint() && self.play.play_hint.is_none();
        let clicked = ui
            .add_enabled(on, egui::Button::new(text))
            .on_hover_text(format!(
                "Tries each of your plays on copies of this game for up to {:.0} s, lets the bots play on to your next turn, and compares how you stand. {}",
                SECS, FAIR
            ))
            .on_disabled_hover_text(if nothing {
                "Nothing to play right now."
            } else if self.play.play_hint.is_some() {
                "The hint is open."
            } else {
                "Use the mana you have tapped first."
            })
            .clicked();
        if clicked {
            self.ask_play_hint();
        }
        clicked
    }

    /// The hint's window: its progress, then its answer. It lies over the bottom of the table
    /// (`area`), so nothing below or above it moves.
    pub(super) fn play_hint_window(&mut self, ctx: &egui::Context, area: egui::Rect) {
        let Some(h) = &self.play.play_hint else { return };
        if self.play.ask.as_ref() != Some(&h.ask) || self.play.over.is_some() || self.play.failed.is_some() {
            return;
        }
        let (mut open, mut stop, mut send) = (true, false, None);
        let w = (area.width() - 28.0).clamp(200.0, 420.0);
        let bottom = area.bottom() - 6.0;
        egui::Window::new("What should I play?")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(egui::pos2(area.center().x, bottom))
            .show(ctx, |ui| {
                ui.set_width(w);
                if let Some(f) = &h.failed {
                    ui.label(RichText::new(f).color(WARN));
                } else if let Some(r) = &h.result {
                    match r {
                        None => {
                            ui.label("Not enough tries got done in time to say.");
                        }
                        Some(v) => send = Self::verdict_ui(ui, h, v),
                    }
                } else {
                    let secs = h.started.map_or(0.0, |t| t.elapsed().as_secs_f32());
                    let n = h.done.load(Relaxed);
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::ProgressBar::new((secs / SECS).clamp(0.0, 1.0))
                                .desired_width(w - 70.0)
                                .text(format!("Trying your plays: {} games", n)),
                        );
                        stop = ui.button("Stop").clicked();
                    });
                }
            });
        if !open || stop {
            self.play.play_hint = None;
        }
        if let Some(a) = send {
            self.play_send(a);
        }
    }

    /// The answer: the play, a button that makes it, the reason, and what else is as good.
    fn verdict_ui(ui: &mut Ui, h: &PlayHint, v: &Verdict) -> Option<Answer> {
        let Ask::Act { actions, .. } = &h.ask else { return None };
        let name = |m: usize| match h.plays[m].0 {
            Play::Act(_) => short(&h.plays[m].1),
            _ => "nothing more this phase".to_string(),
        };
        let mut send = None;
        let close: Vec<String> = v.close.iter().map(|&m| name(m)).collect();
        ui.horizontal_wrapped(|ui| {
                let head = if h.plays[v.best].0 == Play::Stop { "Nothing more this phase".to_string() } else { name(v.best) };
            ui.label(RichText::new(head).size(16.0).strong().color(if close.is_empty() { GOOD } else { WARN }));
            let a = match h.plays[v.best].0 {
                Play::Act(i) => actions.get(i).map(|a| {
                    ("Do it", if a.payable { Answer::Pick(vec![i]) } else { Answer::AutoTap(i) })
                }),
                _ => Some(("End phase", Answer::Pass)),
            };
            if let Some((text, a)) = a {
                if ui.button(text).clicked() {
                    send = Some(a);
                }
            }
        });
        if !close.is_empty() {
            ui.label(RichText::new(format!("Too close to call: {} came out about as well.", or_list(&close))).small());
        }
        if let Some((m, why)) = &v.why {
            ui.label(RichText::new(format!("Ahead of \"{}\": {}.", name(*m), why)).small());
        }
        ui.collapsing("Every play tried", |ui| {
            for &(m, c) in v.chances.iter().take(12) {
                ui.label(RichText::new(format!("{:.0}%  {}", 100.0 * c, name(m))).small());
            }
            let text = format!("Your estimated chance to win, over {} deals. {}", v.deals, FAIR);
            ui.label(RichText::new(text).small().weak());
        });
        send
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plays_are_named_in_a_few_words() {
        assert_eq!(short("Play land: Swamp"), "Play Swamp");
        assert_eq!(short("Cast Thanos, the Mad Titan from the command zone"), "Cast Thanos, the Mad Titan");
        assert_eq!(short("Baxter Building: {4}, {t}: draw a card."), "Baxter Building's ability ({4}, {T})");
        let l = |n: usize| or_list(&["A", "B", "C", "D", "E"][..n].iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!([l(1), l(2), l(3), l(4), l(5)], ["A", "A or B", "A, B or C", "A, B, C or 1 other", "A, B, C or 2 others"]);
    }
}
