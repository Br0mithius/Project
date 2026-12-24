//! Does following "What should I play?" (`playtest::play_hint`) win more than letting the bot
//! play the main phases? Paired games: the same seed and seats, once with the bot in the seat,
//! once with the seat making the hint's play at every main phase question until the hint says
//! to stop. Everything else (targets, attacks, blocks, responses) is the bot's both times.
//!
//! `cargo run --release --example play_hint_ab -- <data dir> <games> <deck file> <opp deck>
//! <opp deck> <opp deck> [...]`
//! Env: `TOUGH=1` (opponents that look ahead: "Tougher"), `SEED` (first game's), `DEALS` for each play (24), `ROUNDS` played on (1), `SHOW` (print that many hints), `EACH=1` (print who won each game, to compare two builds).
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::human::{Answer, Ask, FnIo, Report, Setup, play_with};
use msh_deckbuilder::playtest::play_hint::{Play, plays, tries, verdict};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn env(k: &str, d: u64) -> u64 {
    std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u64 = a[1].parse().expect("games");
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    // (`FnIo` holds a 'static closure, which reads the database.)
    let db: &'static CardDb = Box::leak(Box::new(db));
    let read = |f: &String| (f.clone(), std::fs::read_to_string(f).expect("deck file"));
    let me = read(&a[2]);
    let opps: Vec<(String, String)> = a[3..].iter().map(read).collect();
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let tough = env("TOUGH", 0) > 0;
    let (seed0, deals, show) = (env("SEED", 9000), env("DEALS", 24) as u32, env("SHOW", 0));
    let rounds = env("ROUNDS", 1) as u32;
    let next = AtomicU64::new(0);
    // Games won by both, by the hint only, by the bot only; hints asked, tries, milliseconds.
    let sum = Mutex::new([0u64; 6]);
    let shown = AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                loop {
                    let g = next.fetch_add(1, Relaxed);
                    if g >= games {
                        return;
                    }
                    let seat = (g % 4) as usize;
                    let mut decks: Vec<(String, String)> =
                        (0..3).map(|i| opps[(g as usize + i) % opps.len()].clone()).collect();
                    decks.insert(seat, me.clone());
                    let setup = Setup {
                        seed: seed0 + g,
                        seat,
                        opts: msh_deckbuilder::playtest::human::PlayOptions { tougher_bots: tough, ..Default::default() },
                        rules: rules.clone(),
                        decks,
                        looked: Default::default(),
                    };
                    let (bot_w, _, _) = play_with(&setup, db, Box::new(FnIo::new(|_, _| Answer::Auto)));
                    let stats: Rc<RefCell<[u64; 3]>> = Rc::default();
                    let (st, setup2) = (stats.clone(), setup.clone());
                    let mut given: Vec<Answer> = Vec::new();
                    // (A play that changes nothing could be suggested for ever.)
                    let mut row = 0;
                    let show_one = shown.load(Relaxed) < show;
                    let shown_n = Rc::new(RefCell::new(0u64));
                    let sn = shown_n.clone();
                    let io = FnIo::new(move |ask, _| {
                        let opts = plays(ask);
                        let mut ans = if matches!(ask, Ask::Act { window: false, .. }) && opts.is_empty() {
                            Answer::Pass
                        } else {
                            Answer::Auto
                        };
                        if !opts.is_empty() && row < 25 {
                            let report = Report {
                                note: String::new(),
                                setup: setup2.clone(),
                                answers: given.clone(),
                            };
                            let done: std::sync::Arc<std::sync::atomic::AtomicUsize> = Default::default();
                            let t0 = std::time::Instant::now();
                            let t = tries(&report, db, &opts, rounds, 0..deals, None, done.clone(), Default::default());
                            let mut st = st.borrow_mut();
                            st[0] += 1;
                            st[1] += done.load(Relaxed) as u64;
                            st[2] += t0.elapsed().as_millis() as u64;
                            if let Some(v) = verdict(&opts, &t) {
                                if show_one {
                                    *sn.borrow_mut() += 1;
                                    let l = |m: usize| opts[m].1.as_str();
                                    println!("{} | {} | close: {:?}", l(v.best), v.why.as_ref().map_or(String::new(), |(m, w)| format!("against {}: {}", l(*m), w)), v.close.iter().map(|&m| l(m)).collect::<Vec<_>>());
                                    println!("    {:?}", v.chances.iter().take(6).map(|&(m, c)| format!("{:.1} {}", 100.0 * c, l(m))).collect::<Vec<_>>());
                                }
                                ans = match opts[v.best].0 {
                                    Play::Act(i) => Answer::AutoTap(i),
                                    _ => Answer::Pass,
                                };
                                row += 1;
                            }
                        }
                        if ans == Answer::Pass || matches!(ask, Ask::Continue { .. }) {
                            row = 0;
                        }
                        given.push(ans.clone());
                        ans
                    });
                    let (hint_w, _, _) = play_with(&setup, db, Box::new(io));
                    shown.fetch_add(*shown_n.borrow(), Relaxed);
                    if env("EACH", 0) > 0 {
                        println!("game {} {} {}", setup.seed, u8::from(bot_w == seat), u8::from(hint_w == seat));
                    }
                    let mut t = sum.lock().unwrap();
                    match (bot_w == seat, hint_w == seat) {
                        (true, true) => t[0] += 1,
                        (false, true) => t[1] += 1,
                        (true, false) => t[2] += 1,
                        _ => {}
                    }
                    for (a, b) in t[3..].iter_mut().zip(*stats.borrow()) {
                        *a += b;
                    }
                }
            });
        }
    });
    let t = sum.into_inner().unwrap();
    let n = games as f64;
    let d = (t[1] as f64 - t[2] as f64) / n;
    let se = (((t[1] + t[2]) as f64 / n - d * d) / n).sqrt();
    println!(
        "{} games: bot {:.1}%, hint {:.1}%: {:+.2} ± {:.2} pts (one standard error; only hint {}, only bot {}); {:.1} hints a game, {:.0} tries and {:.0} ms each on one core",
        games,
        100.0 * (t[0] + t[2]) as f64 / n,
        100.0 * (t[0] + t[1]) as f64 / n,
        100.0 * d,
        100.0 * se,
        t[1],
        t[2],
        t[3] as f64 / n,
        t[4] as f64 / t[3].max(1) as f64,
        t[5] as f64 / t[3].max(1) as f64,
    );
}
