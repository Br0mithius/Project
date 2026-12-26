//! Adds the sounding sounds and the music together for a desktop sound card (the browser does
//! this itself, `web`).

use super::synth::{Pcm, pan_gains};
use std::sync::Arc;

struct Voice {
    pcm: Arc<Pcm>,
    /// Where it is, in its own samples; below zero it hasn't started.
    pos: f64,
    speed: f64,
    l: f32,
    r: f32,
}

/// A volume that moves to its new setting without a step.
#[derive(Default, Clone, Copy)]
struct Fader {
    now: f32,
    to: f32,
}

impl Fader {
    fn step(&mut self, by: f32) -> f32 {
        self.now += (self.to - self.now) * by;
        self.now
    }
}

pub struct Mixer {
    /// The sound card's samples a second.
    pub rate: u32,
    voices: Vec<Voice>,
    effects: Fader,
    /// The two music layers, which share one place in the loop.
    layers: [(Option<Arc<Pcm>>, Fader); 2],
    at: f64,
}

/// Quiet sound unchanged; loud sound bent under 1 instead of cut off flat.
fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.6 { x } else { x.signum() * (0.6 + 0.4 * ((a - 0.6) / 0.4).tanh()) }
}

fn sample(v: &[f32], pos: f64) -> f32 {
    let i = pos as usize;
    let x = (pos - i as f64) as f32;
    let a = v.get(i).copied().unwrap_or(0.0);
    a + (v.get(i + 1).copied().unwrap_or(0.0) - a) * x
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer { rate: 48_000, voices: Vec::new(), effects: Fader::default(), layers: Default::default(), at: 0.0 }
    }

    pub fn play(&mut self, pcm: Arc<Pcm>, delay: f32, gain: f32, pan: f32, pitch: f32) {
        // (A sound in the middle has both sides at 0.71: put that back.)
        let (l, r) = pan_gains(pan);
        let g = gain * std::f32::consts::SQRT_2;
        let speed = pcm.rate as f64 * pitch as f64 / self.rate as f64;
        let pos = -(delay as f64) * self.rate as f64 * speed;
        self.voices.push(Voice { pcm, pos, speed, l: l * g, r: r * g });
    }

    pub fn levels(&mut self, effects: f32, music: [f32; 2]) {
        self.effects.to = effects;
        self.layers[0].1.to = music[0];
        self.layers[1].1.to = music[1];
    }

    pub fn set_music(&mut self, k: usize, pcm: Arc<Pcm>) {
        self.layers[k].0 = Some(pcm);
    }

    /// Nothing can be heard, now or soon.
    pub fn silent(&self) -> bool {
        self.voices.is_empty() && self.layers.iter().all(|l| l.0.is_none() || l.1.to == 0.0 && l.1.now < 0.0005)
    }

    pub fn clear(&mut self) {
        self.voices.clear();
    }

    /// The next frame, left and right.
    pub fn next(&mut self) -> (f32, f32) {
        let fast = 60.0 / self.rate as f32;
        let slow = 1.6 / self.rate as f32;
        let (mut l, mut r) = (0.0, 0.0);
        for v in &mut self.voices {
            if v.pos >= 0.0 {
                l += sample(&v.pcm.l, v.pos) * v.l;
                r += sample(&v.pcm.r, v.pos) * v.r;
            }
            v.pos += v.speed;
        }
        self.voices.retain(|v| v.pos < v.pcm.l.len() as f64);
        let e = self.effects.step(fast);
        (l, r) = (l * e, r * e);
        for (pcm, gain) in &mut self.layers {
            let Some(p) = pcm else { continue };
            // Up slowly; down to a halt (mute) at once.
            let g = gain.step(if self.effects.to == 0.0 { fast } else { slow });
            if g > 0.0002 {
                l += sample(&p.l, self.at) * g;
                r += sample(&p.r, self.at) * g;
            }
        }
        if let Some(p) = &self.layers[0].0 {
            self.at += p.rate as f64 / self.rate as f64;
            if self.at >= p.l.len() as f64 {
                self.at -= p.l.len() as f64;
            }
        }
        (limit(l), limit(r))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(level: f32) -> Arc<Pcm> {
        Arc::new(Pcm { rate: 32_000, l: vec![level; 3200], r: vec![level; 3200] })
    }

    fn mixer() -> Mixer {
        let mut m = Mixer::new();
        m.levels(1.0, [0.0; 2]);
        for _ in 0..48_000 {
            m.next();
        }
        m
    }

    #[test]
    fn a_sound_starts_on_time_and_ends() {
        let mut m = mixer();
        m.play(block(0.5), 0.1, 1.0, 0.0, 1.0);
        let out: Vec<f32> = (0..48_000).map(|_| m.next().0).collect();
        let first = out.iter().position(|x| x.abs() > 0.01).unwrap();
        let last = out.iter().rposition(|x| x.abs() > 0.01).unwrap();
        assert!((first as i32 - 4800).abs() <= 2, "starts at {first}");
        assert!((last as i32 - 9600).abs() <= 3, "ends at {last}");
        assert!((out[6000] - 0.5).abs() < 0.01, "{}", out[6000]);
        assert!(m.silent());
    }

    #[test]
    fn many_loud_sounds_never_pass_full_volume() {
        let mut m = mixer();
        (0..30).for_each(|_| m.play(block(0.9), 0.0, 1.0, 0.0, 1.0));
        assert!((0..4000).all(|_| m.next().0.abs() <= 1.0));
    }

    #[test]
    fn panning_left_keeps_the_right_side_quiet() {
        let mut m = mixer();
        m.play(block(0.3), 0.0, 1.0, -1.0, 1.0);
        let (l, r) = (0..100).map(|_| m.next()).last().unwrap();
        assert!(l > 0.4 && r.abs() < 0.001, "{l} {r}");
    }
}
