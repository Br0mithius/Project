//! Sounds and music. Everything heard is made in code when the app runs (`sfx`, `music`), so
//! nothing is downloaded and nothing is anyone else's work. `Audio::play` from anywhere;
//! `Audio::frame` once a frame keeps volumes and music in step with the settings.

#[cfg(not(target_arch = "wasm32"))]
mod mixer;
pub(super) mod cues;
pub mod music;
pub mod sfx;
pub mod synth;
#[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
#[path = "web.rs"]
mod out;
#[cfg(not(target_arch = "wasm32"))]
#[path = "desktop.rs"]
mod out;
/// Other wasm targets (the engine's own tests) have no sound.
#[cfg(all(target_arch = "wasm32", not(target_os = "unknown")))]
mod out {
    pub struct Out;
    impl Out {
        pub fn new() -> Out {
            Out
        }
        pub fn play(&mut self, _: super::Sfx, _: f32, _: f32, _: f32, _: f32) {}
        pub fn levels(&mut self, _: f32, _: [f32; 2]) {}
        pub fn tick(&mut self) -> Option<f32> {
            None
        }
    }
}

use eframe::egui::{self, Role, Ui, output::OutputEvent};
use serde::{Deserialize, Serialize};
pub use sfx::{Hue, Sfx};
use std::collections::HashMap;
use std::time::Duration;

/// The Sound part of the saved settings.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundSettings {
    pub on: bool,
    /// Buttons click.
    pub buttons: bool,
    /// Volumes, 0 to 1: everything, and its two parts.
    pub volume: f32,
    pub effects: f32,
    pub music: f32,
}

impl Default for SoundSettings {
    fn default() -> Self {
        SoundSettings { on: true, buttons: true, volume: 1.0, effects: 0.7, music: 0.5 }
    }
}

/// What the music should fit.
#[derive(Clone, Copy, PartialEq)]
pub enum Scene {
    /// Deck building and the rest: no music.
    Pages,
    /// A game, from 0 (calm) to 1 (everything at stake).
    Game { heat: f32 },
}

/// Which sounds may start: a skipped-ahead turn hands over dozens at once.
#[derive(Default)]
struct Gate {
    /// When each sound last started, in seconds.
    last: HashMap<Sfx, f64>,
    starts: Vec<(Sfx, f64)>,
}

impl Gate {
    /// How loud a sound starting at `at` may be; `None` when it is one too many.
    fn admit(&mut self, s: Sfx, at: f64) -> Option<f32> {
        use Sfx::*;
        let gap = self.last.get(&s).map_or(f64::MAX, |t| (at - t).abs());
        if gap < 0.05 {
            return None;
        }
        self.starts.retain(|(_, t)| at - t < 2.0);
        // A whole board dying is a few deaths to the ear, not one for each creature. (Every
        // click answers a finger.)
        let same = self.starts.iter().filter(|x| x.0 == s).count();
        if same >= 4 && !matches!(s, Click | ToggleOn | ToggleOff) {
            return None;
        }
        let big = matches!(s, YourTurn | Win | Lose | PlayerOut | HitBig | CommanderLand);
        let near = |d: f64| self.starts.iter().filter(|(_, t)| (at - t).abs() < d).count();
        if !big && (near(0.08) >= 4 || near(1.0) >= 20) {
            return None;
        }
        self.last.insert(s, at);
        self.starts.push((s, at));
        Some(if gap < 0.25 { 0.65 } else { 1.0 })
    }
}

pub struct Audio {
    out: Option<out::Out>,
    set: SoundSettings,
    gate: Gate,
    clock: web_time::Instant,
    rng: synth::Rng,
    done: cues::Done,
    /// For tests: what was asked for, and how far ahead.
    #[cfg(test)]
    log: Option<Vec<(Sfx, f32)>>,
}

impl Default for Audio {
    fn default() -> Self {
        Audio {
            out: None,
            set: SoundSettings { on: false, ..Default::default() },
            gate: Gate::default(),
            clock: web_time::Instant::now(),
            rng: synth::Rng::new(5),
            done: Default::default(),
            #[cfg(test)]
            log: None,
        }
    }
}

/// How loud a volume setting is: the ear hears halves, not differences.
fn loudness(v: f32) -> f32 {
    v.clamp(0.0, 1.0).powi(2)
}

impl Audio {
    pub fn play(&mut self, s: Sfx) {
        self.play_at(s, 0.0, 0.0);
    }

    /// A sound `delay` seconds from now, from -1 (left) to 1 (right).
    pub fn play_at(&mut self, s: Sfx, delay: f32, pan: f32) {
        #[cfg(test)]
        if let Some(l) = &mut self.log {
            return l.push((s, delay));
        }
        if !self.set.on || self.set.effects <= 0.0 {
            return;
        }
        let Some(out) = &mut self.out else { return };
        let delay = delay.max(0.0);
        let Some(gain) = self.gate.admit(s, self.clock.elapsed().as_secs_f64() + delay as f64) else { return };
        let pitch = 1.0 + self.rng.noise() * s.wander();
        // Never wholly on one side: one earbud still hears everything.
        out.play(s, delay, gain, pan.clamp(-1.0, 1.0) * 0.6, pitch);
    }

    /// Once a frame, after the page is drawn: volumes, music, and the click of any button
    /// pressed in it.
    pub fn frame(&mut self, ctx: &egui::Context, set: &SoundSettings, scene: Scene) {
        let was = std::mem::replace(&mut self.set, set.clone());
        if !set.on && self.out.is_none() {
            return;
        }
        let out = self.out.get_or_insert_with(out::Out::new);
        // The music stops while another window is in front. (The browser hides the page itself.)
        let away = cfg!(not(target_arch = "wasm32")) && !ctx.input(|i| i.focused);
        let music = match scene {
            Scene::Game { heat } if set.on && !away => {
                let m = loudness(set.volume * set.music);
                [m, m * heat.clamp(0.0, 1.0)]
            }
            _ => [0.0; 2],
        };
        out.levels(if set.on { loudness(set.volume * set.effects) } else { 0.0 }, music);
        if let Some(t) = out.tick() {
            ctx.request_repaint_after(Duration::from_secs_f32(t));
        }
        // A new volume is heard as it is set.
        let now = self.clock.elapsed().as_secs_f64();
        if set.on && (set.volume, set.effects) != (was.volume, was.effects) && self.gate.last.get(&Sfx::Enter).is_none_or(|t| now - t > 0.3) {
            self.play(Sfx::Enter);
        }
        // (Switching sound back on is itself a click to hear.)
        if set.on && (set.buttons || !was.on) {
            if let Some(s) = ctx.output(|o| o.events.iter().find_map(button_sound)) {
                self.play(s);
            }
        }
    }
}

fn button_sound(e: &OutputEvent) -> Option<Sfx> {
    let info = match e {
        OutputEvent::Clicked(i) | OutputEvent::DoubleClicked(i) | OutputEvent::TripleClicked(i) => i,
        _ => return None,
    };
    match info.role {
        Role::CheckBox | Role::RadioButton => {
            Some(if info.selected == Some(false) { Sfx::ToggleOff } else { Sfx::ToggleOn })
        }
        Role::Button | Role::Link | Role::ComboBox | Role::DisclosureTriangle => Some(Sfx::Click),
        _ => None,
    }
}

impl SoundSettings {
    /// Nothing is heard: switched off or turned all the way down.
    pub fn muted(&self) -> bool {
        !self.on || self.volume <= 0.0
    }
}

fn percent(v: f64) -> String {
    format!("{:.0}%", v * 100.0)
}

fn slider(ui: &mut Ui, v: &mut f32) -> bool {
    ui.add(egui::Slider::new(v, 0.0..=1.0).step_by(0.05).custom_formatter(|v, _| percent(v))).changed()
}

/// The volumes, opened by the speaker button `r`. True when something changed.
pub fn volume_popup(r: &egui::Response, set: &mut SoundSettings) -> bool {
    let popup = egui::Popup::menu(r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let shown = popup.show(|ui| {
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            // A finger needs more to hold than a pointer does.
            if super::GuiApp::narrow(ui) {
                ui.spacing_mut().interact_size.y = 32.0;
            }
            ui.spacing_mut().slider_width = 170.0;
            let mut changed = false;
            for (name, v) in [("Volume", &mut set.volume), ("Sound effects", &mut set.effects), ("Music during a game", &mut set.music)] {
                ui.label(name);
                // Turning it up is asking to hear it.
                if slider(ui, v) {
                    set.on = true;
                    changed = true;
                }
            }
            let mut mute = !set.on;
            if ui.checkbox(&mut mute, "Mute everything").changed() {
                set.on = !mute;
                changed = true;
            }
            changed
        })
        .inner
    });
    shown.is_some_and(|s| s.inner)
}

/// The sound controls, for a settings page. True when something changed.
pub fn settings_ui(ui: &mut Ui, set: &mut SoundSettings) -> bool {
    let volume = |ui: &mut Ui, name: &str, v: &mut f32| {
        ui.label(name);
        // A phone gets - and +: a swipe that began on a slider changed it.
        if super::GuiApp::narrow(ui) {
            super::stepper(ui, v, 0.0..=1.0, 0.1, |v| percent(v as f64))
        } else {
            slider(ui, v)
        }
    };
    let mut changed = ui.checkbox(&mut set.on, "Sound and music").changed();
    ui.add_enabled_ui(set.on, |ui| {
        changed |= volume(ui, "Volume", &mut set.volume);
        changed |= volume(ui, "Sound effects", &mut set.effects);
        changed |= volume(ui, "Music during a game", &mut set.music);
        changed |= ui.checkbox(&mut set.buttons, "Buttons click").changed();
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_is_audible_short_and_clean() {
        for s in Sfx::ALL {
            let p = s.make();
            assert!(p.l.iter().chain(&p.r).all(|x| x.is_finite()), "{s:?}");
            let top = p.peak();
            assert!((0.1..0.8).contains(&top), "{s:?} peaks at {top}");
            let most = if matches!(s, Sfx::Win | Sfx::Lose) { 5.1 } else { 3.3 };
            assert!((0.03..most).contains(&p.secs()), "{s:?} lasts {} s", p.secs());
            // No click at either end.
            let (first, last) = (p.l[0].abs(), p.l[p.l.len() - 1].abs());
            assert!(first < 0.1 * top + 0.02 && last < 0.01, "{s:?} starts at {first}, ends at {last}");
            // No standing offset: it would thump and waste volume.
            let mean = p.l.iter().sum::<f32>() / p.l.len() as f32;
            assert!(mean.abs() < 0.02, "{s:?} sits at {mean}");
        }
    }

    #[test]
    fn a_pile_of_sounds_is_thinned() {
        let mut g = Gate::default();
        assert_eq!(g.admit(Sfx::Draw, 1.0), Some(1.0));
        assert_eq!(g.admit(Sfx::Draw, 1.01), None);
        assert!(g.admit(Sfx::Draw, 1.1).is_some_and(|x| x < 1.0));
        let more = [Sfx::Land, Sfx::Enter, Sfx::Tap, Sfx::Untap, Sfx::Death, Sfx::Block];
        let n = more.into_iter().filter(|s| g.admit(*s, 1.1).is_some()).count();
        assert_eq!(n, 3);
        assert!(g.admit(Sfx::YourTurn, 1.1).is_some(), "the player's turn is always heard");
        let mut g = Gate::default();
        let heard = |g: &mut Gate, s: Sfx| (0..25).filter(|k| g.admit(s, *k as f64 * 0.1).is_some()).count();
        assert!((4..=8).contains(&heard(&mut g, Sfx::Death)), "a board of 25 dies");
        assert_eq!(heard(&mut Gate::default(), Sfx::Click), 25);
    }

    #[test]
    fn old_settings_files_get_sound_with_the_defaults() {
        let s: SoundSettings = serde_json::from_str(r#"{"music":0.1}"#).unwrap();
        assert!(s.on && s.volume == 1.0 && s.music == 0.1 && s.effects == SoundSettings::default().effects);
    }
}
