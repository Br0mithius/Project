//! Writes every sound and both music layers as WAV files, to listen to or measure.
//!
//! `cargo run --release --example sound_files -- <folder>`
use msh_deckbuilder::gui::audio::{music, sfx::Sfx, synth::Pcm};

fn wav(p: &Pcm) -> Vec<u8> {
    let data = p.l.len() as u32 * 4;
    let mut o = Vec::with_capacity(44 + data as usize);
    o.extend(b"RIFF");
    o.extend((36 + data).to_le_bytes());
    o.extend(b"WAVEfmt ");
    o.extend(16u32.to_le_bytes());
    o.extend([1u8, 0, 2, 0]);
    o.extend(p.rate.to_le_bytes());
    o.extend((p.rate * 4).to_le_bytes());
    o.extend([4u8, 0, 16, 0]);
    o.extend(b"data");
    o.extend(data.to_le_bytes());
    for (l, r) in p.l.iter().zip(&p.r) {
        for x in [l, r] {
            o.extend(((x.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    o
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder to write to"));
    std::fs::create_dir_all(&dir).expect("the folder");
    let mut all: Vec<(String, Box<dyn Fn() -> Pcm>)> = Vec::new();
    for s in Sfx::ALL {
        let name = format!("{s:?}").replace('(', "_").replace(')', "");
        all.push((name, Box::new(move || s.make())));
    }
    for l in [music::Layer::Calm, music::Layer::Battle] {
        all.push((format!("Music_{l:?}"), Box::new(move || music::whole(l))));
    }
    for (name, make) in all {
        let t = std::time::Instant::now();
        let p = make();
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        std::fs::write(dir.join(format!("{name}.wav")), wav(&p)).expect("write");
        println!("{name:<18} {:6.2} s  peak {:.2}  made in {ms:6.1} ms", p.secs(), p.peak());
    }
}
