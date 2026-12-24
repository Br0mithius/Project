//! Does following the deep hint (`review::deep_hint`) win more than the bot's own choice?
//! Paired games: the same seed and seats, once with the seat played by the bot, once with
//! the seat taking the hint's best option at the chosen kinds of question (the bot's choice
//! where it ties). Prints the paired difference in wins.
//!
//! `cargo run --release --example deep_hint_ab -- <data dir> <games> <deck file> <opp deck>
//! <opp deck> <opp deck> [...]`
//! Env: `PROMPT` (only prompts starting with it), `SEED` (first game's), `PLAYOUTS` per option (32), `KINDS` (comma list of pick,
//! yesno, attack, block, act; default pick), `MARGIN` play-outs the best must beat the
//! bot's by (default 0).
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::human::{Answer, Ask, FnIo, Report, Setup, play_with};
use msh_deckbuilder::playtest::review::{deep_hint, hint_options};
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;

fn env(k: &str, d: u64) -> u64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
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
    let (seed0, playouts, margin) = (env("SEED", 9000), env("PLAYOUTS", 32) as u32, env("MARGIN", 0));
    let kinds: &'static str = Box::leak(std::env::var("KINDS").unwrap_or_else(|_| "pick".into()).into_boxed_str());
    // `PROMPT=<text>`: only questions whose prompt starts with it (one kind of choice).
    let only: &'static str = Box::leak(std::env::var("PROMPT").unwrap_or_default().into_boxed_str());
    let want = move |ask: &Ask| {
        let k = match ask {
            Ask::Pick { max, .. } if *max == 1 => "pick",
            Ask::YesNo { .. } => "yesno",
            Ask::Attack { .. } => "attack",
            Ask::Block { .. } => "block",
            Ask::Act { .. } => "act",
            _ => return false,
        };
        let prompt = match ask {
            Ask::Pick { prompt, .. } | Ask::YesNo { prompt, .. } => prompt.as_str(),
            _ => "",
        };
        kinds.split(',').any(|x| x == k) && (only.is_empty() || prompt.starts_with(only))
    };
    // `LOG=<file>`: one row per hint looked at (seed, question, taken, prompt, bot's option,
    // best option, their play-out wins, every option's wins).
    let log: Option<Rc<RefCell<std::fs::File>>> = std::env::var("LOG")
        .ok()
        .map(|p| Rc::new(RefCell::new(std::fs::File::create(p).expect("log file"))));
    let (mut both, mut only_hint, mut only_bot, mut asked, mut changed) = (0, 0, 0, 0u64, 0u64);
    let t0 = std::time::Instant::now();
    for g in 0..games {
        let seat = (g % 4) as usize;
        let mut decks: Vec<(String, String)> = (0..3)
            .map(|i| opps[(g as usize + i) % opps.len()].clone())
            .collect();
        decks.insert(seat, me.clone());
        let setup = Setup {
            seed: seed0 + g,
            seat,
            opts: Default::default(),
            rules: rules.clone(),
            decks,
            looked: Default::default(),
        };
        let (bot_w, _, _) = play_with(&setup, db, Box::new(FnIo::new(|_, _| Answer::Auto)));
        let given: Rc<RefCell<Vec<Answer>>> = Rc::default();
        let g2 = given.clone();
        let setup2 = setup.clone();
        let stats = Rc::new(RefCell::new((0u64, 0u64)));
        let st = stats.clone();
        let log = log.clone();
        let io = FnIo::new(move |ask, _| {
            let ans = if want(ask) {
                let opts = hint_options(ask);
                let report = Report {
                    note: String::new(),
                    setup: setup2.clone(),
                    answers: g2.borrow().clone(),
                };
                let (done, cancel) = Default::default();
                let (wins, _) = deep_hint(&report, db, &opts, playouts, None, &done, &cancel);
                let bot = *wins.last().unwrap();
                let (best, &bw) = wins.iter().enumerate().max_by_key(|x| (*x.1, x.0 == wins.len() - 1)).unwrap();
                st.borrow_mut().0 += 1;
                let take = best != wins.len() - 1 && bw as u64 > bot as u64 + margin;
                if let Some(f) = &log {
                    let prompt = match ask {
                        Ask::Pick { prompt, .. } | Ask::YesNo { prompt, .. } => prompt.as_str(),
                        _ => "",
                    };
                    let clean = |t: &str| t.replace(['\t', '\n'], " ");
                    let _ = writeln!(
                        f.borrow_mut(),
                        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:?}",
                        seed0 + g,
                        g2.borrow().len(),
                        take as u8,
                        clean(prompt),
                        clean(&opts.last().unwrap().0),
                        clean(&opts[best].0),
                        bot,
                        bw,
                        wins
                    );
                }
                if take {
                    st.borrow_mut().1 += 1;
                    opts[best].1.clone()
                } else {
                    Answer::Auto
                }
            } else {
                Answer::Auto
            };
            g2.borrow_mut().push(ans.clone());
            ans
        });
        let (hint_w, _, _) = play_with(&setup, db, Box::new(io));
        let (bw, hw) = (bot_w == seat, hint_w == seat);
        match (bw, hw) {
            (true, true) => both += 1,
            (false, true) => only_hint += 1,
            (true, false) => only_bot += 1,
            _ => {}
        }
        asked += stats.borrow().0;
        changed += stats.borrow().1;
        let n = (g + 1) as f64;
        let d = (only_hint as f64 - only_bot as f64) / n;
        let var = (only_hint + only_bot) as f64 / n - d * d;
        eprintln!(
            "{} games: hint {:+.2} ± {:.2} win-rate pts (only hint {}, only bot {}, both {}); {} questions, {} changed; {:.0} s",
            g + 1,
            100.0 * d,
            100.0 * (var / n).sqrt(),
            only_hint,
            only_bot,
            both,
            asked,
            changed,
            t0.elapsed().as_secs_f32()
        );
    }
}
