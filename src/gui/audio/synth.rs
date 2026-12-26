//! Making sound from arithmetic: tones, noise, filters and an echo, enough to build every
//! sound and the music in code. Nothing is recorded or downloaded, so there is no licence to
//! track and nothing to add to the web app's download.

use std::f32::consts::TAU;

/// Samples a second for the short sounds (`sfx`).
pub const RATE: u32 = 32_000;

/// A finished piece of sound, two channels.
#[derive(Clone, Default)]
pub struct Pcm {
    pub rate: u32,
    pub l: Vec<f32>,
    pub r: Vec<f32>,
}

impl Pcm {
    pub fn silent(rate: u32, secs: f32) -> Pcm {
        let n = (secs * rate as f32) as usize;
        Pcm { rate, l: vec![0.0; n], r: vec![0.0; n] }
    }

    pub fn secs(&self) -> f32 {
        self.l.len() as f32 / self.rate.max(1) as f32
    }

    pub fn peak(&self) -> f32 {
        self.l.iter().chain(&self.r).fold(0.0, |m, x| m.max(x.abs()))
    }
}

/// A small, fast random generator with a fixed start, so a sound is the same on every device.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    /// -1 to 1.
    pub fn noise(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// `a` to `b`.
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * (self.noise() * 0.5 + 0.5)
    }
}

/// How loud a layer is over its life: up over `attack` seconds, then falling so that it is
/// 60 dB down at `len` (`hold` keeps it level for a while first).
#[derive(Clone, Copy)]
pub struct Env {
    pub attack: f32,
    pub hold: f32,
    pub len: f32,
}

pub fn env(attack: f32, hold: f32, len: f32) -> Env {
    Env { attack, hold, len }
}

impl Env {
    fn at(&self, t: f32) -> f32 {
        if t < self.attack {
            let x = t / self.attack;
            return x * x * (3.0 - 2.0 * x);
        }
        let fall = (self.len - self.attack - self.hold).max(0.001);
        let x = (t - self.attack - self.hold).max(0.0) / fall;
        // The last tenth is also faded straight to nothing: no click at the cut.
        (-6.9 * x).exp() * ((1.0 - x) * 10.0).clamp(0.0, 1.0)
    }
}

/// A sound being built, layer by layer. `pan` is -1 (left) to 1 (right) everywhere.
pub struct Mix {
    pub pcm: Pcm,
    rng: Rng,
}

impl Mix {
    pub fn new(secs: f32, seed: u32) -> Mix {
        Mix { pcm: Pcm::silent(RATE, secs), rng: Rng::new(seed) }
    }

    /// Adds `f(seconds since start)` under an envelope.
    fn layer(&mut self, start: f32, e: Env, gain: f32, pan: f32, mut f: impl FnMut(f32) -> f32) {
        let (gl, gr) = pan_gains(pan);
        let from = (start.max(0.0) * RATE as f32) as usize;
        let n = (e.len * RATE as f32) as usize;
        for i in 0..n {
            let Some(l) = self.pcm.l.get_mut(from + i) else { break };
            let t = i as f32 / RATE as f32;
            let s = f(t) * e.at(t) * gain;
            *l += s * gl;
            self.pcm.r[from + i] += s * gr;
        }
    }

    /// A pure tone sliding from `f0` to `f1` Hz over `slide` seconds.
    #[allow(clippy::too_many_arguments)]
    pub fn sweep(&mut self, start: f32, e: Env, f0: f32, f1: f32, slide: f32, gain: f32, pan: f32) {
        let mut phase = 0.0f32;
        self.layer(start, e, gain, pan, |t| {
            let f = f0 * (f1 / f0).powf((t / slide).min(1.0));
            phase = (phase + f / RATE as f32).fract();
            (phase * TAU).sin()
        });
    }

    pub fn tone(&mut self, start: f32, e: Env, f: f32, gain: f32, pan: f32) {
        self.sweep(start, e, f, f, 1.0, gain, pan);
    }

    /// A bell: one tone bending another, brightest at the strike.
    #[allow(clippy::too_many_arguments)]
    pub fn bell(&mut self, start: f32, len: f32, f: f32, ratio: f32, bright: f32, gain: f32, pan: f32) {
        self.layer(start, env(0.002, 0.0, len), gain, pan, |t| {
            let m = (t * f * ratio * TAU).sin() * bright * (-5.0 * t / len).exp();
            (t * f * TAU + m).sin()
        });
    }

    /// A plucked string: a burst of noise going round a short loop that dulls it.
    #[allow(clippy::too_many_arguments)]
    pub fn pluck(&mut self, start: f32, len: f32, f: f32, bright: f32, gain: f32, pan: f32) {
        let period = RATE as f32 / f;
        let n = period as usize + 2;
        let mut soft = 0.0;
        let mut line: Vec<f32> = (0..n)
            .map(|_| {
                soft += (self.rng.noise() - soft) * bright;
                soft
            })
            .collect();
        let mean = line.iter().sum::<f32>() / n as f32;
        let top = line.iter().fold(1e-6f32, |m, x| m.max((x - mean).abs()));
        line.iter_mut().for_each(|x| *x = (*x - mean) / top);
        // Half a sample of the period is the averaging below.
        let (mut at, back) = (0usize, period - 0.5);
        let mut last = 0.0;
        self.layer(start, env(0.001, 0.0, len), gain, pan, |_| {
            let p = at as f32 + n as f32 - back;
            let (i, x) = (p as usize, p.fract());
            let s = line[i % n] * (1.0 - x) + line[(i + 1) % n] * x;
            let out = (s + last) * 0.5 * 0.998;
            last = s;
            line[at] = out;
            at = (at + 1) % n;
            out
        });
    }

    /// Noise through a band filter whose centre slides from `f0` to `f1`; `q` from 0.5 (wide,
    /// air) to 20 (narrow, a whistle).
    #[allow(clippy::too_many_arguments)]
    pub fn air(&mut self, start: f32, e: Env, f0: f32, f1: f32, q: f32, gain: f32, pan: f32) {
        let mut rng = Rng(self.rng.0 ^ 0x5A5A_1234);
        self.rng.noise();
        let mut band = Band::default();
        let len = e.len;
        self.layer(start, e, gain * q.sqrt(), pan, |t| {
            band.run(rng.noise(), f0 * (f1 / f0).powf(t / len), q, RATE as f32)
        });
    }

    /// Struck metal, wood or stone: tones at the given multiples of `f`, higher ones dying
    /// sooner.
    #[allow(clippy::too_many_arguments)]
    pub fn struck(&mut self, start: f32, len: f32, f: f32, parts: &[f32], gain: f32, pan: f32) {
        for (k, p) in parts.iter().enumerate() {
            let e = env(0.001, 0.0, len / (1.0 + 0.45 * k as f32));
            self.tone(start, e, f * p, gain / (1.0 + 0.5 * k as f32), pan);
        }
    }

    /// A brassy or stringed note: a buzz through a low filter that opens and closes with it.
    #[allow(clippy::too_many_arguments)]
    pub fn horn(&mut self, start: f32, e: Env, f: f32, open: f32, gain: f32, pan: f32) {
        let (mut a, mut b, mut lo, mut lo2) = (0.0f32, 0.37f32, 0.0f32, 0.0f32);
        self.layer(start, e, gain, pan, |t| {
            let vib = 1.0 + 0.004 * (t * 5.3 * TAU).sin() * (t * 2.0).min(1.0);
            a = saw_step(a, f * vib);
            b = saw_step(b, f * vib * 1.0045);
            let s = saw(a, f) + saw(b, f);
            let c = (f * (1.5 + open * e.at(t))).min(RATE as f32 * 0.3);
            let k = 1.0 - (-TAU * c / RATE as f32).exp();
            lo += (s - lo) * k;
            lo2 += (lo - lo2) * k;
            lo2
        });
    }

    /// Dry, brittle ticks (sparks, gravel, ash) at random moments, thinning out.
    #[allow(clippy::too_many_arguments)]
    pub fn crackle(&mut self, start: f32, len: f32, count: usize, f0: f32, f1: f32, gain: f32) {
        for _ in 0..count {
            let x = self.rng.range(0.0, 1.0);
            let (f, pan) = (self.rng.range(f0, f1), self.rng.range(-0.6, 0.6));
            let g = gain * self.rng.range(0.3, 1.0) * (1.0 - 0.7 * x);
            self.air(start + x * x * len, env(0.0005, 0.0, 0.018), f, f, 3.0, g, pan);
        }
    }

    /// Drives the sound into a soft limit: thicker and rougher.
    pub fn drive(&mut self, by: f32) {
        for x in self.pcm.l.iter_mut().chain(&mut self.pcm.r) {
            *x = (*x * by).tanh();
        }
    }

    /// Everything so far, also heard in a room: `amount` of echo, `secs` long.
    pub fn room(&mut self, amount: f32, secs: f32) {
        let mut room = Room::new(RATE, secs);
        for i in 0..self.pcm.l.len() {
            let (l, r) = (self.pcm.l[i], self.pcm.r[i]);
            let (wl, wr) = room.run(l, r);
            self.pcm.l[i] = l + wl * amount;
            self.pcm.r[i] = r + wr * amount;
        }
    }

    /// The finished sound at the wanted loudness, with its end faded out and trimmed.
    pub fn done(self, level: f32) -> Pcm {
        let mut p = self.pcm;
        let top = p.peak().max(1e-6);
        let n = p.l.len();
        let fade = (0.03 * RATE as f32) as usize;
        for i in 0..n {
            let g = level / top * ((n - i) as f32 / fade as f32).min(1.0);
            p.l[i] *= g;
            p.r[i] *= g;
        }
        let end = (0..n).rev().find(|&i| p.l[i].abs().max(p.r[i].abs()) > 0.0003).map_or(1, |i| i + 1);
        p.l.truncate(end);
        p.r.truncate(end);
        p
    }
}

/// Equal power left and right for a pan of -1 to 1.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * TAU / 8.0;
    (a.cos(), a.sin())
}

fn saw_step(p: f32, f: f32) -> f32 {
    (p + f / RATE as f32).fract()
}

/// A sawtooth with its corner rounded off, so high notes don't whistle.
fn saw(p: f32, f: f32) -> f32 {
    let d = f / RATE as f32;
    let blep = if p < d {
        let x = p / d;
        x + x - x * x - 1.0
    } else if p > 1.0 - d {
        let x = (p - 1.0) / d;
        x * x + x + x + 1.0
    } else {
        0.0
    };
    2.0 * p - 1.0 - blep
}

/// A band filter that stays steady while its centre moves.
#[derive(Default, Clone)]
pub struct Band {
    a: f32,
    b: f32,
}

impl Band {
    pub fn run(&mut self, x: f32, f: f32, q: f32, rate: f32) -> f32 {
        let g = (TAU * 0.5 * (f / rate).min(0.45)).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * (self.a + g * v3);
        let v2 = self.b + g * v1;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        v1 * k
    }
}

/// An echoing room: four delay lines feeding each other, each pass a little duller.
pub struct Room {
    lines: [Vec<f32>; 4],
    at: [usize; 4],
    low: [f32; 4],
    back: [f32; 4],
}

impl Room {
    pub fn new(rate: u32, secs: f32) -> Room {
        // Lengths with no common rhythm, or the echo rings.
        let len = [0.0297f32, 0.0371, 0.0411, 0.0497].map(|s| (s * rate as f32) as usize | 1);
        Room {
            lines: len.map(|n| vec![0.0; n]),
            at: [0; 4],
            low: [0.0; 4],
            back: len.map(|n| 10f32.powf(-3.0 * n as f32 / (rate as f32 * secs))),
        }
    }

    pub fn run(&mut self, l: f32, r: f32) -> (f32, f32) {
        let mut o = [0.0; 4];
        for k in 0..4 {
            let s = self.lines[k][self.at[k]];
            self.low[k] += (s - self.low[k]) * 0.55;
            o[k] = self.low[k] * self.back[k];
        }
        let half = (o[0] + o[1] + o[2] + o[3]) * 0.5;
        let feed = [l, r, l, r];
        for k in 0..4 {
            self.lines[k][self.at[k]] = feed[k] + o[k] - half;
            self.at[k] = (self.at[k] + 1) % self.lines[k].len();
        }
        (o[0] + o[2], o[1] + o[3])
    }
}

/// The frequency of a note by its number (69 = the A at 440 Hz, 12 to an octave).
pub fn note(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}
