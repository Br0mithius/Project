//! Sound in the browser, on the page's own audio engine. Browsers keep a page silent until the
//! first tap or key: the engine is started inside that tap (`listen`), which also wakes it when
//! a phone put it to sleep (a call, the lock screen).

use super::music::{LOOP, Layer, Player, RATE};
use super::sfx::Sfx;
use super::synth::Pcm;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{AudioBuffer, AudioContext, AudioContextState, AudioNode, GainNode};

/// How long one frame may spend on making music.
const SLICE_MS: f64 = 4.0;
/// Seconds of silence after which the audio engine sleeps, to spare a phone's battery.
const DOZE: f32 = 20.0;

struct Engine {
    ctx: AudioContext,
    effects: GainNode,
    music: [GainNode; 2],
}

#[derive(Default)]
struct Shared {
    engine: RefCell<Option<Engine>>,
    /// Sound is switched on: a tap may wake the engine.
    wanted: Cell<bool>,
}

struct Composing {
    layer: usize,
    player: Player,
    buffer: AudioBuffer,
    filled: usize,
}

pub struct Out {
    shared: Rc<Shared>,
    bank: HashMap<Sfx, AudioBuffer>,
    todo: std::slice::Iter<'static, Sfx>,
    sent: (f32, [f32; 2]),
    composing: Option<Composing>,
    composed: usize,
    /// When the first layer began (the engine's clock): the second joins it in step.
    since: f64,
    busy_until: f64,
    /// Sounds handed over while the engine was still waking.
    waiting: u32,
}

impl Engine {
    fn start() -> Option<Engine> {
        // The phone's silent switch counts, and the player's own music may go on.
        if let Some(nav) = web_sys::window().map(|w| w.navigator()) {
            if let Ok(s) = js_sys::Reflect::get(&nav, &"audioSession".into()) {
                if s.is_object() {
                    let _ = js_sys::Reflect::set(&s, &"type".into(), &"ambient".into());
                }
            }
        }
        let ctx = AudioContext::new().ok()?;
        let limit = ctx.create_dynamics_compressor().ok()?;
        limit.threshold().set_value(-8.0);
        limit.ratio().set_value(12.0);
        limit.attack().set_value(0.002);
        limit.release().set_value(0.12);
        limit.connect_with_audio_node(&ctx.destination()).ok()?;
        let gain = || {
            let g = ctx.create_gain().ok()?;
            g.gain().set_value(0.0);
            g.connect_with_audio_node(&limit).ok()?;
            Some(g)
        };
        let (effects, music) = (gain()?, [gain()?, gain()?]);
        Some(Engine { ctx, effects, music })
    }

    fn running(&self) -> bool {
        self.ctx.state() == AudioContextState::Running
    }
}

fn hidden() -> bool {
    web_sys::window().and_then(|w| w.document()).is_some_and(|d| d.hidden())
}

fn listen(shared: &Rc<Shared>) {
    let Some(window) = web_sys::window() else { return };
    let s = shared.clone();
    let wake = Closure::<dyn FnMut()>::new(move || {
        if !s.wanted.get() {
            return;
        }
        let mut e = s.engine.borrow_mut();
        if e.is_none() {
            *e = Engine::start();
        }
        if let Some(e) = e.as_ref().filter(|e| !e.running()) {
            let _ = e.ctx.resume();
        }
    });
    let opts = web_sys::AddEventListenerOptions::new();
    opts.set_capture(true);
    opts.set_passive(true);
    // Which of them counts as a tap differs by browser.
    for kind in ["pointerup", "touchend", "mousedown", "click", "keydown"] {
        let _ = window.add_event_listener_with_callback_and_add_event_listener_options(
            kind,
            wake.as_ref().unchecked_ref(),
            &opts,
        );
    }
    wake.forget();
    let s = shared.clone();
    let turned = Closure::<dyn FnMut()>::new(move || {
        if let Some(e) = s.engine.borrow().as_ref() {
            if hidden() {
                let _ = e.ctx.suspend();
            } else if s.wanted.get() {
                let _ = e.ctx.resume();
            }
        }
    });
    if let Some(d) = window.document() {
        let _ = d.add_event_listener_with_callback("visibilitychange", turned.as_ref().unchecked_ref());
    }
    turned.forget();
}

fn buffer(ctx: &AudioContext, pcm: &Pcm) -> Option<AudioBuffer> {
    let b = ctx.create_buffer(2, pcm.l.len() as u32, pcm.rate as f32).ok()?;
    b.copy_to_channel(&pcm.l, 0).ok()?;
    b.copy_to_channel(&pcm.r, 1).ok()?;
    Some(b)
}

/// Moves a volume to `to`, most of the way in `secs`.
fn fade(ctx: &AudioContext, g: &GainNode, to: f32, secs: f64) {
    let p = g.gain();
    let _ = p.cancel_scheduled_values(ctx.current_time());
    let _ = p.set_target_at_time(to, ctx.current_time(), secs);
}

impl Out {
    pub fn new() -> Out {
        let shared = Rc::new(Shared::default());
        listen(&shared);
        Out {
            shared,
            bank: HashMap::new(),
            todo: Sfx::ALL.iter(),
            sent: (-1.0, [0.0; 2]),
            composing: None,
            composed: 0,
            since: 0.0,
            busy_until: 0.0,
            waiting: 0,
        }
    }

    pub fn play(&mut self, sfx: Sfx, delay: f32, gain: f32, pan: f32, pitch: f32) {
        let e = self.shared.engine.borrow();
        let Some(e) = e.as_ref().filter(|_| !hidden()) else { return };
        if e.running() {
            self.waiting = 0;
        } else {
            // Asleep after a quiet while: it wakes in a moment. A browser that refuses mustn't
            // end up with a heap of sounds.
            self.waiting += 1;
            if self.waiting > 2 {
                return;
            }
            let _ = e.ctx.resume();
        }
        if !self.bank.contains_key(&sfx) {
            let Some(b) = buffer(&e.ctx, &sfx.make()) else { return };
            self.bank.insert(sfx, b);
        }
        let when = e.ctx.current_time() + delay as f64;
        let b = &self.bank[&sfx];
        self.busy_until = self.busy_until.max(when + b.duration());
        let _ = (|| -> Result<(), wasm_bindgen::JsValue> {
            let src = e.ctx.create_buffer_source()?;
            src.set_buffer(Some(b));
            src.playback_rate().set_value(pitch);
            let g = e.ctx.create_gain()?;
            g.gain().set_value(gain);
            src.connect_with_audio_node(&g)?;
            // (Safari before 14.1 can't pan: the sound stays in the middle.)
            let last: AudioNode = match e.ctx.create_stereo_panner() {
                Ok(p) => {
                    p.pan().set_value(pan);
                    g.connect_with_audio_node(&p)?;
                    p.into()
                }
                Err(_) => g.into(),
            };
            last.connect_with_audio_node(&e.effects)?;
            src.start_with_when(when)
        })();
    }

    pub fn levels(&mut self, effects: f32, music: [f32; 2]) {
        self.shared.wanted.set(effects > 0.0 || music[0] > 0.0);
        let e = self.shared.engine.borrow();
        let Some(e) = e.as_ref() else { return };
        if self.sent == (effects, music) {
            return;
        }
        let mute = effects == 0.0 && music == [0.0; 2];
        self.sent = (effects, music);
        fade(&e.ctx, &e.effects, effects, 0.02);
        for (g, to) in e.music.iter().zip(music) {
            fade(&e.ctx, g, to, if mute { 0.02 } else { 0.6 });
        }
        if !mute && !e.running() && !hidden() {
            let _ = e.ctx.resume();
        }
    }

    /// Makes a little more of the sounds and the music. Returns how soon it wants another
    /// frame, if it does.
    pub fn tick(&mut self) -> Option<f32> {
        let shared = self.shared.clone();
        let e = shared.engine.borrow();
        let e = e.as_ref()?;
        if !e.running() {
            return None;
        }
        if let Some(s) = self.todo.next() {
            if !self.bank.contains_key(s) {
                if let Some(b) = buffer(&e.ctx, &s.make()) {
                    self.bank.insert(*s, b);
                }
            }
            return Some(0.03);
        }
        let music_on = self.sent.1[0] > 0.0;
        if music_on && self.composed < 2 {
            self.compose(e);
            return Some(0.0);
        }
        let now = e.ctx.current_time();
        if music_on {
            self.busy_until = now + 3.0;
        }
        let quiet = (now - self.busy_until) as f32;
        if quiet > DOZE {
            let _ = e.ctx.suspend();
            return None;
        }
        (!music_on).then_some(DOZE - quiet + 0.5)
    }

    fn compose(&mut self, e: &Engine) {
        if self.composing.is_none() {
            let layer = self.composed;
            let Ok(buffer) = e.ctx.create_buffer(2, LOOP as u32, RATE as f32) else {
                // No memory for it: no music.
                self.composed = 2;
                return;
            };
            let player = Player::new([Layer::Calm, Layer::Battle][layer]);
            self.composing = Some(Composing { layer, player, buffer, filled: 0 });
        }
        let Some(c) = &mut self.composing else { return };
        let end = js_sys::Date::now() + SLICE_MS;
        let mut part = Pcm { rate: RATE, l: Vec::new(), r: Vec::new() };
        let mut finished = false;
        while !finished && js_sys::Date::now() < end {
            finished = c.player.run(1000, &mut part);
        }
        for (k, side) in [&part.l, &part.r].into_iter().enumerate() {
            let _ = c.buffer.copy_to_channel_with_start_in_channel(side, k as i32, c.filled as u32);
        }
        c.filled += part.l.len();
        if !finished {
            return;
        }
        let k = c.layer;
        let _ = (|| -> Result<(), wasm_bindgen::JsValue> {
            let src = e.ctx.create_buffer_source()?;
            src.set_buffer(Some(&c.buffer));
            src.set_loop(true);
            src.connect_with_audio_node(&e.music[k])?;
            let at = e.ctx.current_time() + 0.05;
            if k == 0 {
                self.since = at;
            }
            let into = (at - self.since) % (LOOP as f64 / RATE as f64);
            src.start_with_when_and_grain_offset(at, into)
        })();
        self.composed += 1;
        self.composing = None;
    }
}
