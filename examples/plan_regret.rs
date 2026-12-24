//! Plan-level mistakes: does a pair of the seat's consecutive decisions, changed together,
//! beat both the bot and every single change? Bot-against-bot games with one seat recorded;
//! at sampled points k (with another question of that seat at k+1), every option a at k and,
//! after it, every option b at the question that follows, are played out with the bot on.
//! The game is unchanged up to k+1 (the original luck, so the question after a is the one a
//! really leads to); the play-outs fork there (libraries and the opponents' hands
//! reshuffled, the same luck for every pair).
//!
//! Caveat: between k and k+1 the game runs on the original luck, so a card drawn or revealed
//! in between is known when judging a (only the fork at k+1 reshuffles). Before trusting a
//! confirmed lead, check the log between the two questions for draws or reveals.
//!
//! Screen: `SCREEN` play-outs per pair. A point is a plan lead when the best pair that
//! changes both answers beats the bot and the best single change (either step) by `GAP`
//! points; leads are played again on `CONFIRM` fresh play-outs (best pair, best single,
//! bot).
//!
//! `cargo run --release --example plan_regret -- <data dir> <games> <out.tsv> <deck file>
//! <opp deck> <opp deck> <opp deck> [...more opponent decks]`
//! Env: `POINTS` per game (4), `SCREEN` (16), `GAP` (12), `CONFIRM` (200), `MAXOPT` options
//! per step (6, the bot's own always kept), `SEED`, `THREADS`.
//! Every pair of every point goes to `<out.tsv>.all.tsv` (unbiased rates over points).
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::human::{
    Answer, Ask, FnIo, Report, ScriptIo, Setup, SharedIo, play_forked_with, play_with, replay,
};
use msh_deckbuilder::playtest::review::hint_options;
use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::sync::Mutex;

fn env(k: &str, d: u64) -> u64 {
    std::env::var(k)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(d)
}

fn kind(a: &Ask) -> &'static str {
    match a {
        Ask::Act { .. } => "act",
        Ask::Attack { .. } => "attack",
        Ask::Block { .. } => "block",
        Ask::Pick { .. } => "pick",
        Ask::YesNo { .. } => "yesno",
        Ask::Mulligan { .. } => "mulligan",
        Ask::Number { .. } => "number",
        _ => "other",
    }
}

/// The options, without one that is the bot's own choice again, at most `max`, the bot's
/// own (last) always kept.
fn capped(ask: &Ask, max: usize) -> Vec<(String, Answer)> {
    let mut o = hint_options(ask);
    if let Some(bot) = o.last().map(|l| l.0.clone()) {
        let mine = bot
            .strip_prefix("the bot's choice (")
            .and_then(|r| r.strip_suffix(')'))
            .unwrap_or("")
            .to_string();
        let n = o.len();
        let mut i = 0;
        o.retain(|x| {
            i += 1;
            i == n || x.0 != mine
        });
    }
    if o.len() > max {
        let bot = o.pop().unwrap();
        o.truncate(max - 1);
        o.push(bot);
    }
    o
}

/// Wins of `seat` over play-outs `from..to` with `answers` (fork at `k`).
fn wins(setup: &Setup, db: &CardDb, answers: &[Answer], k: usize, from: u64, to: u64, salt: u64) -> u32 {
    let mut w = 0;
    for i in from..to {
        let io = Rc::new(ScriptIo {
            answers: RefCell::new(answers.to_vec().into()),
            ..Default::default()
        });
        let seed = 0x9_1A40_0000 + salt * 1_000_003 + i * 7919 + k as u64 * 104_729;
        let (win, _, _) = play_forked_with(setup, db, Box::new(SharedIo(io)), Some((k, seed)), true);
        w += (win == setup.seat) as u32;
    }
    w
}

struct Cell2 {
    a: String,
    b: String,
    bot_a: bool,
    bot_b: bool,
    answers: Vec<Answer>,
    kb: &'static str,
    w: u32,
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u64 = a[1].parse().expect("games");
    let out = Mutex::new(std::fs::File::create(&a[2]).expect("out file"));
    let all = Mutex::new(std::fs::File::create(format!("{}.all.tsv", a[2])).expect("out file"));
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let read = |f: &String| (f.clone(), std::fs::read_to_string(f).expect("deck file"));
    let me = read(&a[3]);
    let opps: Vec<(String, String)> = a[4..].iter().map(read).collect();
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let (points, screen, gap, confirm, maxopt, seed0) = (
        env("POINTS", 4) as usize,
        env("SCREEN", 16),
        env("GAP", 12) as f32,
        env("CONFIRM", 200),
        env("MAXOPT", 6) as usize,
        env("SEED", 9000),
    );
    let threads = env(
        "THREADS",
        std::thread::available_parallelism().map_or(1, |n| n.get()) as u64,
    );
    writeln!(all.lock().unwrap(), "game\tk\tround\tkind_k\tkind_k1\ta\tb\tbot_a\tbot_b\twins\tplayouts").unwrap();
    writeln!(
        out.lock().unwrap(),
        "game\tk\tround\tkind_k\tkind_k1\tpair\tsingle\tbot_pct\tsingle_pct\tpair_pct\tplayouts\tscreen_bot\tscreen_single\tscreen_pair"
    )
    .unwrap();
    let t0 = std::time::Instant::now();
    let next = std::sync::atomic::AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let g = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if g >= games {
                    break;
                }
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
                let (_, answers, _) = play_with(&setup, &db, Box::new(FnIo::new(|_, _| Answer::Auto)));
                let report = Report { note: String::new(), setup: setup.clone(), answers: answers.clone() };
                let asks = replay(&report, &db).asks;
                // Candidate points: k and k+1 both real choices (2+ options), no mulligans.
                let real = |q: &Ask| !matches!(q, Ask::Mulligan { .. }) && capped(q, maxopt).len() >= 2;
                let cands: Vec<usize> = (0..asks.len().saturating_sub(1).min(answers.len()))
                    .filter(|&k| real(&asks[k]) && real(&asks[k + 1]))
                    .collect();
                // Evenly spread sample.
                let pick: Vec<usize> = if cands.len() <= points {
                    cands.clone()
                } else {
                    (0..points).map(|j| cands[(2 * j + 1) * cands.len() / (2 * points)]).collect()
                };
                for k in pick {
                    let before = &answers[..k];
                    let opts_a = capped(&asks[k], maxopt);
                    let mut cells: Vec<Cell2> = Vec::new();
                    let mut round = 0;
                    for (ia, (la, aa)) in opts_a.iter().enumerate() {
                        // The question a leads to, on the original luck.
                        let mut ans: Vec<Answer> = before.to_vec();
                        ans.push(aa.clone());
                        let r = replay(&Report { note: String::new(), setup: setup.clone(), answers: ans.clone() }, &db);
                        if ia == opts_a.len() - 1 {
                            round = r.view.as_ref().map_or(0, |v| v.round);
                        }
                        let kb = r.asks.get(k + 1).map_or("end", kind);
                        let opts_b = match r.asks.get(k + 1) {
                            Some(q) if r.crash.is_none() => capped(q, maxopt),
                            _ => vec![("the bot's choice".into(), Answer::Auto)],
                        };
                        for (ib, (lb, bb)) in opts_b.iter().enumerate() {
                            let mut ab = ans.clone();
                            ab.push(bb.clone());
                            cells.push(Cell2 {
                                a: la.clone(),
                                b: lb.clone(),
                                bot_a: ia == opts_a.len() - 1,
                                bot_b: ib == opts_b.len() - 1,
                                answers: ab,
                                kb,
                                w: 0,
                            });
                        }
                    }
                    for c in cells.iter_mut() {
                        c.w = wins(&setup, &db, &c.answers, k + 1, 0, screen, g);
                    }
                    let (kk, k1) = (kind(&asks[k]), kind(&asks[k + 1]));
                    {
                        let mut f = all.lock().unwrap();
                        for c in &cells {
                            writeln!(f, "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", g, k, round, kk, c.kb, c.a, c.b, c.bot_a as u8, c.bot_b as u8, c.w, screen).unwrap();
                        }
                        f.flush().unwrap();
                    }
                    let Some(bot) = cells.iter().find(|c| c.bot_a && c.bot_b) else { continue };
                    let best = |f: &dyn Fn(&Cell2) -> bool| cells.iter().filter(|c| f(c)).max_by_key(|c| c.w);
                    let (Some(pair), Some(single)) = (
                        best(&|c| !c.bot_a && !c.bot_b),
                        best(&|c| c.bot_a != c.bot_b),
                    ) else {
                        continue;
                    };
                    let pct = |w: u32, n: u64| 100.0 * w as f32 / n as f32;
                    let lead = pct(pair.w, screen) - pct(single.w.max(bot.w), screen);
                    if gap <= 0.0 || lead < gap {
                        continue;
                    }
                    // Confirm on fresh luck (play-outs screen.., a disjoint range).
                    let (from, to) = (screen + 1000, screen + 1000 + confirm);
                    let (wb, ws, wp) = (
                        wins(&setup, &db, &bot.answers, k + 1, from, to, g),
                        wins(&setup, &db, &single.answers, k + 1, from, to, g),
                        wins(&setup, &db, &pair.answers, k + 1, from, to, g),
                    );
                    let mut f = out.lock().unwrap();
                    writeln!(
                        f,
                        "{}\t{}\t{}\t{}\t{}\t{} + {}\t{} + {}\t{:.1}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}",
                        g, k, round, kk, k1, pair.a, pair.b, single.a, single.b,
                        pct(wb, confirm), pct(ws, confirm), pct(wp, confirm), confirm,
                        bot.w, single.w, pair.w
                    )
                    .unwrap();
                    f.flush().unwrap();
                }
                eprintln!("game {} done, {:.0} s", g, t0.elapsed().as_secs_f32());
            });
        }
    });
}
