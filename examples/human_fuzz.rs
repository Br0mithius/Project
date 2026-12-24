//! Shakes out the Play tab's engine path: games where the human seat answers every question
//! with a random legal answer (taps mana by hand, cancels payments, declines "may"s, picks
//! odd targets), looking for crashes, questions with nothing to choose, and games that never
//! end. A failing game prints its seed, and replays with the same arguments and `--only`.
//!
//! `cargo run --release --example human_fuzz -- <data dir> <games> <deck file>... [--seed N]
//! [--only N] [--random N] [--verbose]`  (decks are dealt to the four seats in turn; the human sits at
//! seat `game % 4`)
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::human::{
    Answer, Ask, FnIo, GameView, PlayOptions, Setup, play_with,
};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// More questions than any real game asks: past this the game is stuck in a loop.
const MAX_ASKS: usize = 30_000;

struct Stuck(String);

fn below(rng: &mut Rng, n: usize) -> usize {
    if n == 0 {
        0
    } else {
        (rng.next() % n as u64) as usize
    }
}

fn chance(rng: &mut Rng, percent: u64) -> bool {
    rng.next() % 100 < percent
}

/// A random answer the Play tab could send for `ask`.
fn answer(rng: &mut Rng, ask: &Ask, view: &GameView) -> Answer {
    match ask {
        Ask::Mulligan { mulligans, .. } => Answer::Yes(*mulligans >= 2 || chance(rng, 75)),
        Ask::Act { actions, .. } => {
            // Sometimes tap a source by hand first (mana then floats or pays).
            if !view.sources.is_empty() && chance(rng, 12) {
                let s = &view.sources[below(rng, view.sources.len())];
                let colors: Vec<u8> = (0..6).filter(|c| s.colors & (1 << c) != 0).collect();
                if let Some(&color) = colors.get(below(rng, colors.len())) {
                    return Answer::Tap { id: s.id, color };
                }
            }
            if actions.is_empty() || chance(rng, 20) {
                Answer::Pass
            } else if chance(rng, 8) {
                Answer::Auto
            } else if chance(rng, 50) {
                Answer::AutoTap(below(rng, actions.len()))
            } else {
                Answer::Pick(vec![below(rng, actions.len())])
            }
        }
        Ask::Pick {
            options, min, max, ..
        } => {
            if chance(rng, 5) {
                return Answer::Auto;
            }
            let hi = (*max).min(options.len());
            let lo = (*min).min(hi);
            let n = lo + below(rng, hi - lo + 1);
            let mut idx: Vec<usize> = (0..options.len()).collect();
            rng.shuffle(&mut idx);
            idx.truncate(n);
            Answer::Pick(idx)
        }
        Ask::YesNo { .. } => Answer::Yes(chance(rng, 50)),
        Ask::Number { min, max, .. } => {
            let span = (*max - *min).max(0) as usize + 1;
            Answer::Num(*min + below(rng, span) as i32)
        }
        Ask::Attack {
            attackers,
            defenders,
            ..
        } => {
            if chance(rng, 10) {
                return Answer::Auto;
            }
            let mut out = Vec::new();
            for (id, _) in attackers {
                if !defenders.is_empty() && chance(rng, 55) {
                    out.push((*id, below(rng, defenders.len())));
                }
            }
            Answer::Attacks(out)
        }
        Ask::Block { blockers, .. } => {
            if chance(rng, 10) {
                return Answer::Auto;
            }
            let mut out = Vec::new();
            for (id, _, can) in blockers {
                if !can.is_empty() && chance(rng, 45) {
                    out.push((*id, can[below(rng, can.len())]));
                }
            }
            Answer::Blocks(out)
        }
        Ask::Pay { auto_ok, .. } => {
            if !view.sources.is_empty() && chance(rng, 35) {
                let s = &view.sources[below(rng, view.sources.len())];
                let colors: Vec<u8> = (0..6).filter(|c| s.colors & (1 << c) != 0).collect();
                if let Some(&color) = colors.get(below(rng, colors.len())) {
                    return Answer::Tap { id: s.id, color };
                }
            }
            if *auto_ok && chance(rng, 70) {
                Answer::Auto
            } else {
                Answer::Cancel
            }
        }
        Ask::Continue { .. } => Answer::Continue,
    }
}

/// Things wrong with a question itself, whatever the answer.
fn check(ask: &Ask) -> Option<String> {
    match ask {
        Ask::Pick {
            prompt,
            options,
            min,
            max,
            suggested,
            perms,
        } => {
            if !perms.is_empty() && perms.len() != options.len() {
                return Some(format!("pick names {} permanents for {} options: {}", perms.len(), options.len(), prompt));
            }
            if min > max {
                return Some(format!("pick with min {} > max {}: {}", min, max, prompt));
            }
            if *min > options.len() {
                return Some(format!(
                    "pick wants {} of {} options: {}",
                    min,
                    options.len(),
                    prompt
                ));
            }
            if suggested.iter().any(|&i| i >= options.len()) {
                return Some(format!(
                    "pick suggests an option that isn't there: {}",
                    prompt
                ));
            }
            if prompt.trim().is_empty() {
                return Some("pick with no prompt".into());
            }
            None
        }
        Ask::Number {
            prompt,
            min,
            max,
            suggested,
        } => (min > max || suggested < min || suggested > max)
            .then(|| format!("number {}..{} suggests {}: {}", min, max, suggested, prompt)),
        Ask::Act {
            actions, suggested, ..
        } => suggested
            .is_some_and(|i| i >= actions.len())
            .then(|| "act suggests an action that isn't there".to_string()),
        Ask::YesNo { prompt, .. } => prompt
            .trim()
            .is_empty()
            .then(|| "yes/no with no prompt".to_string()),
        _ => None,
    }
}

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str| {
        all.iter()
            .position(|a| a == name)
            .and_then(|i| all.get(i + 1))
            .and_then(|v| v.parse::<u64>().ok())
    };
    let verbose = all.iter().any(|a| a == "--verbose");
    let mut args: Vec<&String> = Vec::new();
    let mut skip = false;
    for a in &all {
        if skip {
            skip = false;
        } else if a == "--seed" || a == "--only" || a == "--random" {
            skip = true;
        } else if !a.starts_with("--") {
            args.push(a);
        }
    }
    let dir = std::path::PathBuf::from(args[0]);
    let games: u64 = args[1].parse().expect("games");
    let base = flag("--seed").unwrap_or(1);
    let only = flag("--only");
    let db = CardDb::load(&dir.join("cards.json")).expect("cards.json");
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let mut decks: Vec<(String, String)> = args[2..]
        .iter()
        .map(|p| ((*p).clone(), std::fs::read_to_string(p).expect("deck file")))
        .collect();
    // `--random N`: N more decks of 34 random spells from the whole card list, with a
    // five-colour commander and lands that make any colour, so every card gets played.
    if let Some(n) = flag("--random") {
        let mut rng = Rng::new(base ^ 0xDECC);
        let spells: Vec<&str> = db
            .cards
            .iter()
            .filter(|c| !c.is_land() && c.name != "Thanos, the Mad Titan")
            .map(|c| c.name.as_str())
            .collect();
        for k in 0..n {
            let mut pick = spells.clone();
            rng.shuffle(&mut pick);
            let mut text =
                String::from("Commander\n1 Thanos, the Mad Titan\n\nDeck\n25 Command Tower\n");
            for name in pick.iter().take(34) {
                text.push_str(&format!("1 {}\n", name));
            }
            decks.push((format!("random {}", k), text));
        }
    }
    assert!(!decks.is_empty(), "give at least one deck file");

    // Panics are reported by this tool (with the game's seed), not printed raw.
    let last_panic: &'static Mutex<String> = Box::leak(Box::new(Mutex::new(String::new())));
    std::panic::set_hook(Box::new(move |info| {
        let at = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        let msg = info
            .payload()
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| info.payload().downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        if !msg.is_empty() || !at.is_empty() {
            *last_panic.lock().unwrap() = format!("{} ({})", msg, at);
        }
        // HUMAN_FUZZ_BT=1: where it panicked (with `--only`, for one failing game).
        if std::env::var_os("HUMAN_FUZZ_BT").is_some() {
            eprintln!("{}", std::backtrace::Backtrace::force_capture());
        }
    }));

    let next = AtomicU64::new(0);
    let (asks_total, failures) = (AtomicU64::new(0), Mutex::new(Vec::<String>::new()));
    let kinds: Mutex<std::collections::BTreeMap<String, u64>> = Mutex::new(Default::default());
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= games {
                        break;
                    }
                    if only.is_some_and(|o| o != i) {
                        continue;
                    }
                    let seed = base.wrapping_mul(1_000_003).wrapping_add(i);
                    let seat = (i % 4) as usize;
                    let mut opt_rng = Rng::new(seed ^ 0xABCD);
                    let opts = PlayOptions {
                        stop_on_bot_spells: chance(&mut opt_rng, 20),
                        step_bot_turns: chance(&mut opt_rng, 20),
                        show_bot_hands: chance(&mut opt_rng, 20),
                        stop_every_window: chance(&mut opt_rng, 30),
                        auto_mana: chance(&mut opt_rng, 40),
                        tougher_bots: false,
                    };
                    let setup = Setup {
                        seed,
                        seat,
                        opts,
                        rules: rules.clone(),
                        decks: (0..4)
                            .map(|p| decks[(p + i as usize) % decks.len()].clone())
                            .collect(),
                        looked: Default::default(),
                    };
                    let seen = Rc::new(RefCell::new(Vec::<String>::new()));
                    let count = Rc::new(RefCell::new(0usize));
                    let problem = Rc::new(RefCell::new(None::<String>));
                    let (seen2, count2, problem2) = (seen.clone(), count.clone(), problem.clone());
                    let mut rng = Rng::new(seed ^ 0x5EED);
                    let io = FnIo::new(move |ask: &Ask, view: &GameView| {
                        *count2.borrow_mut() += 1;
                        let a = answer(&mut rng, ask, view);
                        {
                            let mut log = seen2.borrow_mut();
                            log.push(format!("{:?}\n      -> {:?}", ask, a));
                            if log.len() > 6 {
                                log.remove(0);
                            }
                        }
                        if problem2.borrow().is_none() {
                            *problem2.borrow_mut() = check(ask);
                        }
                        if *count2.borrow() > MAX_ASKS {
                            std::panic::resume_unwind(Box::new(Stuck(format!(
                                "more than {} questions",
                                MAX_ASKS
                            ))));
                        }
                        a
                    });
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        play_with(&setup, &db, Box::new(io))
                    }));
                    asks_total.fetch_add(*count.borrow() as u64, Ordering::Relaxed);
                    let fail = match r {
                        Ok((w, _, _)) if w >= 4 && w != usize::MAX => Some(format!("winner {}", w)),
                        Ok(_) => problem
                            .borrow()
                            .clone()
                            .map(|p| format!("bad question: {}", p)),
                        Err(e) => Some(match e.downcast_ref::<Stuck>() {
                            Some(s) => format!("stuck: {}", s.0),
                            None => format!("crash: {}", last_panic.lock().unwrap().clone()),
                        }),
                    };
                    if only.is_some() && fail.is_none() {
                        println!("game {} ended normally; its last questions:", i);
                        for l in seen.borrow().iter() {
                            println!("    {}", l.chars().take(700).collect::<String>());
                        }
                    }
                    if let Some(f) = fail {
                        let kind: String = f.chars().take(110).collect();
                        *kinds.lock().unwrap().entry(kind).or_default() += 1;
                        let mut text = format!("game {} (seat {}): {}", i, seat, f);
                        if verbose || only.is_some() {
                            for l in seen.borrow().iter() {
                                text.push_str("\n    ");
                                text.push_str(&l.chars().take(900).collect::<String>());
                            }
                        }
                        failures.lock().unwrap().push(text);
                    }
                }
            });
        }
    });
    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    for f in failures
        .iter()
        .take(if verbose || only.is_some() { 40 } else { 12 })
    {
        println!("{}", f);
    }
    println!(
        "{} games, {} questions answered, {} failed",
        if only.is_some() { 1 } else { games },
        asks_total.load(Ordering::Relaxed),
        failures.len()
    );
    for (k, n) in kinds.into_inner().unwrap() {
        println!("  {:>5} x {}", n, k);
    }
}
