//! What a permanent is really worth to its controller, measured by taking it away
//! (research/ai/learned-evaluator.md): bot-against-bot games with one seat recorded; at
//! sampled main-phase questions of that seat, the game as it stands is played out `REPS`
//! times with the bot on (a fair fork: libraries and the other seats' hands reshuffled), and
//! again on the same luck with one nonland permanent exiled first (a sandbox edit), for a
//! few permanents of every player. The difference in its controller's wins is the
//! permanent's worth in win chance; the row also has `ai::perm_features_peek` of it, to fit
//! a learned `perm_value` from (`research/tools/perm_worth_fit.py`).
//!
//! `cargo run --release --example perm_worth -- <data dir> <games> <out.tsv> <deck file>
//! <opp deck> <opp deck> <opp deck> [...more opponent decks]`
//! Env: `POINTS` positions per game (2), `PERMS` permanents per position (6), `REPS`
//! play-outs (24), `MINROUND` (3), `SEED`, `THREADS`.
use msh_deckbuilder::analysis::Rng;
use msh_deckbuilder::db::CardDb;
use msh_deckbuilder::playtest::ai;
use msh_deckbuilder::playtest::human::{
    Answer, Ask, Dest, Edit, FnIo, Loc, Report, ScriptIo, Setup, SharedIo, inspect_at,
    play_forked_with, play_with, replay,
};
use msh_deckbuilder::playtest::compile::T_LAND;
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

/// Each player's wins over play-outs `0..reps` of `answers`, forked (fair) at `k`.
fn wins(setup: &Setup, db: &CardDb, answers: &[Answer], k: usize, reps: u64, salt: u64) -> [u32; 4] {
    let mut w = [0u32; 4];
    for i in 0..reps {
        let io = Rc::new(ScriptIo {
            answers: RefCell::new(answers.to_vec().into()),
            ..Default::default()
        });
        let seed = 0x5EED_7000_0000 + salt * 1_000_003 + i * 7919 + k as u64 * 104_729;
        let (win, _, _) = play_forked_with(setup, db, Box::new(SharedIo(io)), Some((k, seed)), true);
        if win < 4 {
            w[win] += 1;
        }
    }
    w
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let games: u64 = a[1].parse().expect("games");
    let out = Mutex::new(std::fs::File::create(&a[2]).expect("out file"));
    let mut db = CardDb::load(&dir.join("cards.json")).unwrap();
    db.attach_ratings(&dir);
    let read = |f: &String| (f.clone(), std::fs::read_to_string(f).expect("deck file"));
    let me = read(&a[3]);
    let opps: Vec<(String, String)> = a[4..].iter().map(read).collect();
    let rules = msh_deckbuilder::league::app_rules(&dir, None);
    let (points, perms, reps, minround, seed0) = (
        env("POINTS", 2) as usize,
        env("PERMS", 6) as usize,
        env("REPS", 24),
        env("MINROUND", 3) as u32,
        env("SEED", 9000),
    );
    let threads = env(
        "THREADS",
        std::thread::available_parallelism().map_or(1, |n| n.get()) as u64,
    );
    writeln!(
        out.lock().unwrap(),
        "game\tk\tround\tseat\tid\tname\tctrl\tis_seat\treps\tbase_ctrl\tgone_ctrl\tbase_seat\tgone_seat\t{}",
        [
            "creatures", "power", "toughness", "kw", "evasive_p", "engine", "pw", "rocks", "cmdr",
            "tokens", "locked", "noncreature", "pv",
        ]
        .join("\t")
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
                let r = replay(&report, &db);
                // Main-phase questions (sandbox edits are taken there).
                let cands: Vec<usize> = (0..r.asks.len().min(answers.len()))
                    .filter(|&k| matches!(&r.asks[k], Ask::Act { window: false, .. }))
                    .collect();
                let mut rng = Rng::new(seed0 ^ (g + 1).wrapping_mul(0x9E37_79B9));
                for j in 0..points.min(cands.len()) {
                    // Spread over the game's second half of main phases and the first.
                    let k = cands[(2 * j + 1) * cands.len() / (2 * points.max(1)) % cands.len()];
                    // The position: every nonland permanent, its controller and parts.
                    type Seen = (u32, Vec<(u32, String, usize, [f32; ai::PERM_FEATURES])>);
                    let seen: Rc<RefCell<Option<Seen>>> = Rc::default();
                    let s2 = seen.clone();
                    let ok = inspect_at(
                        &setup,
                        &db,
                        &answers,
                        k,
                        Box::new(move |g| {
                            let v = g
                                .perms
                                .iter()
                                .enumerate()
                                .filter(|(_, x)| !(x.is(T_LAND) && !x.is_creature()))
                                .map(|(i, x)| {
                                    let name = x.card.map(|c| g.card(c).name.clone()).unwrap_or_else(|| "token".into());
                                    (x.id, name, x.ctrl as usize, ai::perm_features_peek(g, i))
                                })
                                .collect();
                            *s2.borrow_mut() = Some((g.round, v));
                        }),
                    );
                    let Some((round, mut list)) = seen.borrow_mut().take() else { continue };
                    if !ok || round < minround || list.is_empty() {
                        continue;
                    }
                    // A random few permanents.
                    for i in 0..list.len() {
                        let j = i + (rng.next() % (list.len() - i) as u64) as usize;
                        list.swap(i, j);
                    }
                    list.truncate(perms);
                    let before = &answers[..k];
                    let base = wins(&setup, &db, before, k, reps, g * 100 + j as u64);
                    for (id, name, ctrl, f) in list {
                        let mut ans = before.to_vec();
                        ans.push(Answer::Edit(Edit::Move { from: Loc::Perm(id), to: Dest::Exile }));
                        let gone = wins(&setup, &db, &ans, k, reps, g * 100 + j as u64);
                        let fs: Vec<String> = f.iter().map(|x| format!("{:.2}", x)).collect();
                        writeln!(
                            out.lock().unwrap(),
                            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            g, k, round, seat, id, name.replace('\t', " "), ctrl, (ctrl == seat) as u8, reps,
                            base[ctrl], gone[ctrl], base[seat], gone[seat], fs.join("\t")
                        )
                        .unwrap();
                    }
                    out.lock().unwrap().flush().unwrap();
                }
                eprintln!("game {} done, {:.0} s", g, t0.elapsed().as_secs_f32());
            });
        }
    });
}
