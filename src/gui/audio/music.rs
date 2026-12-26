//! The background music: sixteen slow bars in D minor that loop without a seam, written here
//! as notes and played by the app. Two layers run in step: a calm one (pads, harp, a flute
//! line) and a fighting one (drums and low strings) that fades in when the game heats up.

use super::synth::{Band, Pcm, Rng, Room, note, pan_gains};
use std::f32::consts::TAU;

/// Samples a second: enough for soft music, and a third less memory than the sounds' rate.
pub const RATE: u32 = 24_000;
/// Seconds to a beat; four beats to a bar.
const BEAT: f32 = 0.9;
const BARS: usize = 16;
/// The loop's length in samples.
pub const LOOP: usize = (BARS as f32 * 4.0 * BEAT * RATE as f32) as usize;
/// The end of the loop is played once unheard before its start, so the notes still ringing at
/// the end are ringing at the start too.
const LEAD: usize = 16 * RATE as usize;
const TABLE: usize = 1024;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Layer {
    Calm,
    Battle,
}

/// Two bars each: Dm, Bb, F, C, Gm, Dm, Bb, A. Bass note, then the chord above it.
const CHORDS: [(f32, [f32; 4]); 8] = [
    (38.0, [57.0, 62.0, 65.0, 76.0]),
    (34.0, [58.0, 62.0, 65.0, 69.0]),
    (41.0, [57.0, 60.0, 65.0, 67.0]),
    (36.0, [55.0, 60.0, 64.0, 74.0]),
    (43.0, [58.0, 62.0, 67.0, 69.0]),
    (38.0, [57.0, 62.0, 65.0, 69.0]),
    (34.0, [58.0, 62.0, 65.0, 74.0]),
    (33.0, [57.0, 61.0, 64.0, 69.0]),
];

/// The flute's tune: beat it starts on, note, beats held. It rests for the first quarter.
const TUNE: [(f32, f32, f32); 17] = [
    (16.0, 69.0, 3.0),
    (19.0, 72.0, 1.0),
    (20.0, 74.0, 2.0),
    (22.0, 72.0, 2.0),
    (24.0, 67.0, 3.0),
    (27.0, 69.0, 1.0),
    (28.0, 64.0, 4.0),
    (34.0, 70.0, 2.0),
    (36.0, 69.0, 2.0),
    (38.0, 67.0, 2.0),
    (40.0, 65.0, 3.0),
    (43.0, 64.0, 1.0),
    (44.0, 62.0, 4.0),
    (50.0, 65.0, 2.0),
    (52.0, 70.0, 3.0),
    (55.0, 69.0, 1.0),
    (56.0, 69.0, 5.0),
];

#[derive(Clone, Copy)]
enum Voice {
    Pad,
    Bass,
    Harp,
    Flute,
    Strings,
    Drum,
}

#[derive(Clone, Copy)]
struct Note {
    /// Samples from the loop's start (negative: in the unheard lead).
    at: i64,
    len: usize,
    f: f32,
    gain: f32,
    pan: f32,
    voice: Voice,
}

struct Playing {
    n: Note,
    age: usize,
    phase: [f32; 2],
    rng: Rng,
    band: Band,
}

/// Plays one layer from start to end, a slice at a time, so a phone can spread the work over
/// many frames.
pub struct Player {
    notes: Vec<Note>,
    next: usize,
    on: Vec<Playing>,
    room: Room,
    wet: f32,
    pos: i64,
    soft: Vec<f32>,
    bright: Vec<f32>,
}

/// One turn of a wave made of the first `n` overtones, each weaker by `1 / k^fall`.
fn wave(n: usize, fall: f32) -> Vec<f32> {
    (0..TABLE)
        .map(|i| {
            let x = i as f32 / TABLE as f32 * TAU;
            (1..=n).map(|k| (x * k as f32).sin() / (k as f32).powf(fall)).sum()
        })
        .collect()
}

fn read(t: &[f32], phase: f32) -> f32 {
    let p = phase * TABLE as f32;
    let i = p as usize;
    let x = p - i as f32;
    t[i & (TABLE - 1)] * (1.0 - x) + t[(i + 1) & (TABLE - 1)] * x
}

fn score(layer: Layer) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    let mut rng = Rng::new(77);
    let mut add = |beat: f32, beats: f32, n: f32, gain: f32, pan: f32, voice: Voice| {
        out.push(Note {
            at: (beat * BEAT * RATE as f32) as i64,
            len: (beats * BEAT * RATE as f32) as usize,
            f: note(n),
            gain,
            pan,
            voice,
        });
    };
    for (c, (bass, chord)) in CHORDS.iter().enumerate() {
        let from = c as f32 * 8.0;
        match layer {
            Layer::Calm => {
                add(from, 9.5, *bass, 0.24, 0.0, Voice::Bass);
                for (k, n) in chord.iter().enumerate() {
                    add(from, 10.0, *n, 0.06, [-0.6, 0.5, -0.25, 0.3][k], Voice::Pad);
                }
                // The harp wanders over the chord, with rests, and thins out under the flute.
                for step in 0..16 {
                    let strong = step % 4 == 0;
                    let busy = if (2..=7).contains(&c) { 0.42 } else { 0.62 };
                    if !strong && rng.range(0.0, 1.0) > busy {
                        continue;
                    }
                    let up = [0usize, 2, 1, 3, 2, 0, 3, 1][(step + c) % 8];
                    let octave = if step % 8 >= 4 { 12.0 } else { 0.0 };
                    let human = rng.range(0.0, 0.03);
                    let g = if strong { 0.16 } else { 0.1 } * rng.range(0.75, 1.0);
                    let pan = rng.range(-0.5, 0.5);
                    add(from + step as f32 * 0.5 + human, 3.2, chord[up] + octave, g, pan, Voice::Harp);
                }
            }
            Layer::Battle => {
                // Low strings in steady eighths, leaning on the beat.
                for step in 0..16 {
                    let n = bass + if step % 8 == 6 { 24.0 } else if step % 2 == 1 { 12.0 } else { 0.0 };
                    let n = if n < 38.0 { n + 12.0 } else { n };
                    let g = if step % 4 == 0 { 0.2 } else { 0.12 };
                    let pan = if step % 2 == 0 { -0.3 } else { 0.3 };
                    add(from + step as f32 * 0.5, 0.62, n, g, pan, Voice::Strings);
                }
                for bar in 0..2 {
                    let b = from + bar as f32 * 4.0;
                    for (beat, g) in [(0.0, 0.55), (1.5, 0.28), (2.0, 0.42), (3.5, 0.24)] {
                        add(b + beat, 1.6, 33.0, g, 0.0, Voice::Drum);
                    }
                    // A roll into every fourth bar.
                    if (c * 2 + bar) % 4 == 3 {
                        for k in 0..4 {
                            add(b + 3.0 + k as f32 * 0.25, 1.0, 38.0, 0.16 + 0.07 * k as f32, 0.3, Voice::Drum);
                        }
                    }
                }
            }
        }
    }
    if layer == Layer::Calm {
        for (beat, n, beats) in TUNE {
            add(beat, beats + 0.35, n, 0.13, 0.12, Voice::Flute);
        }
    }
    out
}

impl Player {
    pub fn new(layer: Layer) -> Player {
        let one = score(layer);
        let lead = one.iter().map(|n| Note { at: n.at - LOOP as i64, ..*n }).filter(|n| n.at >= -(LEAD as i64));
        let mut notes: Vec<Note> = lead.chain(one.iter().copied()).collect();
        notes.sort_by_key(|n| n.at);
        let (wet, secs) = if layer == Layer::Calm { (0.42, 3.2) } else { (0.22, 1.6) };
        Player {
            notes,
            next: 0,
            on: Vec::new(),
            room: Room::new(RATE, secs),
            wet,
            pos: -(LEAD as i64),
            soft: wave(6, 1.7),
            bright: wave(14, 1.1),
        }
    }

    /// Works through the next `n` samples, adding what belongs to the loop to `out`; true when
    /// the loop is complete.
    pub fn run(&mut self, n: usize, out: &mut Pcm) -> bool {
        for _ in 0..n {
            if self.pos >= LOOP as i64 {
                return true;
            }
            let (l, r) = self.step();
            if self.pos > 0 {
                out.l.push(l);
                out.r.push(r);
            }
        }
        self.pos >= LOOP as i64
    }

    fn step(&mut self) -> (f32, f32) {
        while self.notes.get(self.next).is_some_and(|n| n.at <= self.pos) {
            let n = self.notes[self.next];
            self.next += 1;
            let rng = Rng::new((n.at.rem_euclid(LOOP as i64)) as u32 ^ n.f.to_bits());
            self.on.push(Playing { n, age: 0, phase: [0.0; 2], rng, band: Band::default() });
        }
        let (mut l, mut r) = (0.0, 0.0);
        let rate = RATE as f32;
        for p in &mut self.on {
            let t = p.age as f32 / rate;
            let len = p.n.len as f32 / rate;
            let left = len - t;
            p.age += 1;
            let f = p.n.f;
            let mut turn = |k: usize, f: f32| {
                p.phase[k] += f / rate;
                p.phase[k] -= p.phase[k] as i32 as f32;
                p.phase[k]
            };
            let s = match p.n.voice {
                Voice::Pad => {
                    let e = (t / 2.6).min(1.0) * (left / 3.0).clamp(0.0, 1.0);
                    let (a, b) = (turn(0, f * 0.9985), turn(1, f * 1.0017));
                    (read(&self.soft, a) + read(&self.soft, b)) * e * e
                }
                Voice::Bass => {
                    let e = (t / 0.7).min(1.0) * (left / 2.0).clamp(0.0, 1.0);
                    let a = turn(0, f);
                    // Its octave carries it on a phone's speaker, which has no bass.
                    ((a * TAU).sin() + 0.3 * read(&self.soft, turn(1, f * 2.0))) * e
                }
                Voice::Harp => {
                    let e = (t * 400.0).min(1.0) * (-3.0 * t).exp() * (left * 20.0).clamp(0.0, 1.0);
                    let a = turn(0, f);
                    let b = (-9.0 * t).exp();
                    (read(&self.bright, a) * b * 0.6 + read(&self.soft, a) * (1.0 - 0.6 * b)) * e
                }
                Voice::Flute => {
                    let e = (t / 0.18).min(1.0) * (left / 0.3).clamp(0.0, 1.0);
                    let vib = 1.0 + 0.0045 * (t * 5.0 * TAU).sin() * (t - 0.3).clamp(0.0, 1.0);
                    let a = turn(0, f * vib) * TAU;
                    let breath = p.band.run(p.rng.noise(), f * 2.0, 2.0, rate) * 0.12;
                    (a.sin() + 0.18 * (a * 2.0).sin() + 0.06 * (a * 3.0).sin() + breath) * e
                }
                Voice::Strings => {
                    let e = (t / 0.012).min(1.0) * (-5.0 * t).exp() * (left * 25.0).clamp(0.0, 1.0);
                    let (a, b) = (turn(0, f * 0.997), turn(1, f * 1.003));
                    (read(&self.bright, a) + read(&self.bright, b)) * e
                }
                Voice::Drum => {
                    let a = turn(0, f * (1.0 + 1.6 * (-28.0 * t).exp()));
                    let skin = p.band.run(p.rng.noise(), 420.0, 0.8, rate) * (-45.0 * t).exp();
                    ((a * TAU).sin() * (-4.2 * t).exp() + skin * 1.2) * (left * 20.0).clamp(0.0, 1.0)
                }
            } * p.n.gain;
            let (gl, gr) = pan_gains(p.n.pan);
            l += s * gl;
            r += s * gr;
        }
        self.on.retain(|p| p.age < p.n.len);
        self.pos += 1;
        let (wl, wr) = self.room.run(l, r);
        (((l + wl * self.wet) * 0.6).tanh(), ((r + wr * self.wet) * 0.6).tanh())
    }
}

/// A whole layer at once.
pub fn whole(layer: Layer) -> Pcm {
    let mut out = Pcm { rate: RATE, l: Vec::with_capacity(LOOP), r: Vec::with_capacity(LOOP) };
    let mut p = Player::new(layer);
    while !p.run(RATE as usize, &mut out) {}
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The loop's end runs into its start: the step across the seam is no bigger than the
    /// steps inside, and carrying on past the end gives what the start holds.
    #[test]
    fn the_music_loops_without_a_seam() {
        for layer in [Layer::Calm, Layer::Battle] {
            let m = whole(layer);
            assert_eq!((m.l.len(), m.r.len()), (LOOP, LOOP));
            assert!(m.peak() < 0.98 && m.peak() > 0.1, "{layer:?} peaks at {}", m.peak());
            // Everything twice over, with no lead at all: its second round is the true loop.
            let one = score(layer);
            let again = one.iter().map(|n| Note { at: n.at + LOOP as i64, ..*n });
            let mut p = Player::new(layer);
            p.notes = one.iter().copied().chain(again).collect();
            p.notes.sort_by_key(|n| n.at);
            p.pos = 0;
            let two: Vec<f32> = (0..LOOP + RATE as usize).map(|_| p.step().0).collect();
            let off = (0..RATE as usize).map(|i| (two[LOOP + i] - m.l[i]).abs()).fold(0.0, f32::max);
            assert!(off < 0.004, "{layer:?}: the start is {off} away from what follows the end");
        }
    }
}
