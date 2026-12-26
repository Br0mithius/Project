//! Sound on a computer: a thread of its own makes the sounds, keeps the sound card fed and
//! opens it again if it goes away (headphones pulled out).

use super::mixer::Mixer;
use super::music::{self, Layer};
use super::sfx::Sfx;
use super::synth::Pcm;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

enum Cmd {
    Play { sfx: Sfx, at: Instant, gain: f32, pan: f32, pitch: f32 },
    Levels(f32, [f32; 2]),
    Music(usize, Arc<Pcm>),
}

pub struct Out {
    tx: Sender<Cmd>,
    sent: (f32, [f32; 2]),
}

impl Out {
    pub fn new() -> Out {
        let (tx, rx) = channel();
        let back = tx.clone();
        // No thread (a machine out of them): no sound, and nothing else changes.
        let _ = std::thread::Builder::new().name("sound".into()).spawn(move || run(rx, back));
        Out { tx, sent: (-1.0, [0.0; 2]) }
    }

    pub fn play(&mut self, sfx: Sfx, delay: f32, gain: f32, pan: f32, pitch: f32) {
        let at = Instant::now() + Duration::from_secs_f32(delay);
        let _ = self.tx.send(Cmd::Play { sfx, at, gain, pan, pitch });
    }

    pub fn levels(&mut self, effects: f32, music: [f32; 2]) {
        if self.sent != (effects, music) {
            self.sent = (effects, music);
            let _ = self.tx.send(Cmd::Levels(effects, music));
        }
    }

    /// Work left that needs frames: none here, the thread does it.
    pub fn tick(&mut self) -> Option<f32> {
        None
    }
}

impl Drop for Out {
    fn drop(&mut self) {
        // The thread holds a sender of its own (for the music), so it is told to stop.
        let _ = self.tx.send(Cmd::Levels(f32::NAN, [0.0; 2]));
    }
}

/// Silence after which the sound card is let go: an open one can keep a computer awake.
const DOZE: Duration = Duration::from_secs(20);
/// The wait after a sound card that wouldn't open.
const RETRY: Duration = Duration::from_secs(3);

/// The sound card, open only while there is something to hear.
struct Card<C> {
    open: Option<C>,
    /// When it was last needed.
    used: Instant,
    failed: Option<Instant>,
}

impl<C> Card<C> {
    fn tend(&mut self, now: Instant, needed: bool, open: impl FnOnce() -> Option<C>) {
        if !needed {
            if now.duration_since(self.used) > DOZE {
                self.open = None;
            }
            return;
        }
        self.used = now;
        if self.open.is_none() && self.failed.is_none_or(|t| now.duration_since(t) > RETRY) {
            self.open = open();
            self.failed = self.open.is_none().then_some(now);
        }
    }
}

fn run(rx: Receiver<Cmd>, tx: Sender<Cmd>) {
    let mixer = Arc::new(Mutex::new(Mixer::new()));
    let broken = Arc::new(AtomicBool::new(false));
    let mut bank: HashMap<Sfx, Arc<Pcm>> = HashMap::new();
    let mut todo = Sfx::ALL.iter();
    let mut card = Card { open: None, used: Instant::now(), failed: None };
    let mut composing = false;
    loop {
        // Between orders the rest of the sounds are made, so none is made when it's needed.
        let wait = if todo.len() > 0 { Duration::from_millis(1) } else { Duration::from_secs(1) };
        let cmd = match rx.recv_timeout(wait) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        if broken.swap(false, Relaxed) {
            card.open = None;
        }
        // (Opened before the sound is added: the mixer learns the card's rate from it.)
        let needed = matches!(cmd, Some(Cmd::Play { .. })) || !mixer.lock().unwrap().silent();
        card.tend(Instant::now(), needed, || open(mixer.clone(), broken.clone()));
        match cmd {
            Some(Cmd::Play { sfx, at, gain, pan, pitch }) => {
                if card.open.is_none() {
                    continue;
                }
                let pcm = bank.entry(sfx).or_insert_with(|| Arc::new(sfx.make())).clone();
                let delay = at.saturating_duration_since(Instant::now()).as_secs_f32();
                mixer.lock().unwrap().play(pcm, delay, gain, pan, pitch);
            }
            Some(Cmd::Levels(e, _)) if e.is_nan() => return,
            Some(Cmd::Levels(e, m)) => {
                mixer.lock().unwrap().levels(e, m);
                if m[0] > 0.0 && !std::mem::replace(&mut composing, true) {
                    let tx = tx.clone();
                    let _ = std::thread::Builder::new().name("music".into()).spawn(move || {
                        for (k, layer) in [Layer::Calm, Layer::Battle].into_iter().enumerate() {
                            let _ = tx.send(Cmd::Music(k, Arc::new(music::whole(layer))));
                        }
                    });
                }
            }
            Some(Cmd::Music(k, pcm)) => mixer.lock().unwrap().set_music(k, pcm),
            None => {
                if let Some(s) = todo.next() {
                    bank.entry(*s).or_insert_with(|| Arc::new(s.make()));
                }
            }
        }
        if card.open.is_none() {
            mixer.lock().unwrap().clear();
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn open(mixer: Arc<Mutex<Mixer>>, broken: Arc<AtomicBool>) -> Option<cpal::Stream> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};

    fn build<T: SizedSample + FromSample<f32>>(
        device: &cpal::Device,
        config: cpal::StreamConfig,
        mixer: Arc<Mutex<Mixer>>,
        broken: Arc<AtomicBool>,
    ) -> Option<cpal::Stream> {
        let channels = config.channels as usize;
        mixer.lock().unwrap().rate = config.sample_rate;
        device
            .build_output_stream(
                config,
                move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                    let mut m = mixer.lock().unwrap();
                    for frame in out.chunks_mut(channels) {
                        let (l, r) = m.next();
                        for (k, x) in frame.iter_mut().enumerate() {
                            // Left and right; any more speakers stay quiet.
                            *x = T::from_sample(match (k, channels) {
                                (0, 1) => (l + r) * 0.5,
                                (0, _) => l,
                                (1, _) => r,
                                _ => 0.0,
                            });
                        }
                    }
                },
                move |e: cpal::Error| {
                    // (Those three: the sound goes on.)
                    if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                        broken.store(true, Relaxed);
                    }
                },
                None,
            )
            .ok()
    }

    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let format = config.sample_format();
    let config: cpal::StreamConfig = config.into();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, mixer, broken),
        SampleFormat::I16 => build::<i16>(&device, config, mixer, broken),
        SampleFormat::I32 => build::<i32>(&device, config, mixer, broken),
        SampleFormat::U16 => build::<u16>(&device, config, mixer, broken),
        SampleFormat::F64 => build::<f64>(&device, config, mixer, broken),
        _ => None,
    }?;
    stream.play().ok()?;
    Some(stream)
}

/// Linux: a player program that nearly every desktop has takes the sound through a pipe, so
/// building the app needs no sound headers.
#[cfg(not(any(windows, target_os = "macos")))]
struct Pipe(Arc<AtomicBool>);

#[cfg(not(any(windows, target_os = "macos")))]
impl Drop for Pipe {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn open(mixer: Arc<Mutex<Mixer>>, broken: Arc<AtomicBool>) -> Option<Pipe> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    const PLAYERS: [(&str, &[&str]); 2] = [
        ("pacat", &["--playback", "--raw", "--rate=48000", "--channels=2", "--format=s16le", "--latency-msec=60"]),
        ("aplay", &["-q", "-t", "raw", "-f", "S16_LE", "-r", "48000", "-c", "2", "--buffer-time=80000"]),
    ];
    let mut child = PLAYERS.iter().find_map(|(name, args)| {
        Command::new(name).args(*args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
    })?;
    let mut pipe = child.stdin.take()?;
    mixer.lock().unwrap().rate = 48_000;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    std::thread::Builder::new()
        .name("sound pipe".into())
        .spawn(move || {
            const CHUNK: usize = 480;
            let start = Instant::now();
            let mut sent = Duration::ZERO;
            while !stopped.load(Relaxed) {
                // No more than 40 ms ahead of the clock: a full pipe would be a third of a
                // second of delay.
                let ahead = sent.saturating_sub(start.elapsed());
                if ahead > Duration::from_millis(40) {
                    std::thread::sleep(ahead - Duration::from_millis(30));
                }
                let mut bytes = Vec::with_capacity(CHUNK * 4);
                {
                    let mut m = mixer.lock().unwrap();
                    for _ in 0..CHUNK {
                        let (l, r) = m.next();
                        for x in [l, r] {
                            bytes.extend(((x * 32_000.0) as i16).to_le_bytes());
                        }
                    }
                }
                if pipe.write_all(&bytes).is_err() {
                    broken.store(true, Relaxed);
                    break;
                }
                sent += Duration::from_millis(10);
            }
            drop(pipe);
            let _ = child.kill();
            let _ = child.wait();
        })
        .ok()?;
    Some(Pipe(stop))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sound_card_is_open_only_while_it_is_needed() {
        let t = Instant::now();
        let at = |s: u64| t + Duration::from_secs(s);
        let mut c = Card { open: None, used: t, failed: None };
        c.tend(at(1), false, || Some(()));
        assert!(c.open.is_none(), "nothing to hear yet");
        c.tend(at(2), true, || Some(()));
        assert!(c.open.is_some());
        c.tend(at(15), false, || panic!("already open"));
        assert!(c.open.is_some(), "a short pause keeps it");
        c.tend(at(23), false, || None);
        assert!(c.open.is_none(), "let go after a quiet while");
        c.tend(at(24), true, || Some(()));
        assert!(c.open.is_some(), "the next sound opens it at once");
    }

    #[test]
    fn a_card_that_will_not_open_is_tried_again_later() {
        let t = Instant::now();
        let mut c: Card<()> = Card { open: None, used: t, failed: None };
        c.tend(t, true, || None);
        c.tend(t + Duration::from_secs(1), true, || panic!("too soon"));
        c.tend(t + Duration::from_secs(4), true, || Some(()));
        assert!(c.open.is_some());
    }
}
