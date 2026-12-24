//! The web version's background work: plain web workers, each running its own copy of this
//! program (no shared memory, stable Rust), so long jobs don't freeze the page and run on
//! several cores. The page sends a job (its inputs encoded with bincode) to a worker; the
//! worker runs it, reports progress, and sends the result back. A stopped job's worker is
//! shut down and replaced.
//!
//! Jobs: the commander ranking (split over all the workers, merged and finalized on the
//! page as `ranking::rank_all` does); a Playtest Lab phase, measured card power and the
//! synergy test, the optimiser (and auto-build's refine) and Deep optimise (their games
//! split over all the workers, see `run_farmed`; the optimiser's slow non-game step, the
//! whole-deck candidates, is built once a worker, `farm::cached`); the Home forecast, one
//! worker; the Opening hands page's games, short runs. Scryfall tags download
//! on a worker too, since only a worker may wait on the network. They run the same
//! functions as the desktop app's threads.
//!
//! Only in the browser build (wasm32-unknown-unknown).

use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use crate::ranking::{self, Evaluation, TestBed};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::mpsc::Sender;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

// ------------------------------------------------------------------ what a worker gets

/// The data folder's small files (pool, rules, table, opponents...), so a worker sees
/// what the page sees. The big compiled-in files a worker installs itself.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Files(Vec<(String, Vec<u8>)>);

/// `Rules` with the fields its saved form leaves out.
#[derive(Clone, Serialize, Deserialize)]
struct RulesWire {
    json: String,
    data_dir: Option<PathBuf>,
    focus_us: f32,
    land_goal_override: Option<u32>,
    lab_keep: Vec<String>,
    avoid: Vec<String>,
    keep: Vec<String>,
}

impl RulesWire {
    fn from(r: &Rules) -> RulesWire {
        RulesWire {
            json: serde_json::to_string(r).unwrap_or_default(),
            data_dir: r.data_dir.clone(),
            focus_us: r.focus_us,
            land_goal_override: r.land_goal_override,
            lab_keep: r.lab_keep.clone(),
            avoid: r.avoid.clone(),
            keep: r.keep.clone(),
        }
    }
    fn rules(self) -> Rules {
        let mut r: Rules = serde_json::from_str(&self.json).unwrap_or_default();
        r.data_dir = self.data_dir;
        r.focus_us = self.focus_us;
        r.land_goal_override = self.land_goal_override;
        r.lab_keep = self.lab_keep;
        r.avoid = self.avoid;
        r.keep = self.keep;
        r
    }
}

/// What every job gets: the data folder's small files, the pool and the rules.
#[derive(Clone, Serialize, Deserialize)]
struct Ctx {
    files: Files,
    pool: BTreeMap<String, u32>,
    rules: RulesWire,
}

/// The jobs a worker runs. Opponent decks (the next table, the peer field) the worker
/// builds itself from the files, as the page would.
#[derive(Clone, Serialize, Deserialize)]
enum Job {
    /// The commander ranking's options `slice`, `slice + slices`, ...
    Rank { slice: usize, slices: usize },
    /// One Playtest Lab phase: against the next table (`table::gauntlet`) or the league.
    /// `budget`: the phase's time budget in deck-games (`lab::Progress::budget`; 0: none).
    Lab { commander: String, deck: Deck, effort: crate::lab::Effort, table: bool, budget: usize },
    /// One slice of a job split over the workers (`playtest::lab::farm`): the games
    /// already measured, and which games of the next batch this worker plays.
    Farmed {
        job: Box<Job>,
        /// Names this run of the job (values a worker keeps between its rounds, `farm::cached`).
        id: u64,
        memo: Vec<crate::playtest::lab::Outcomes>,
        slice: usize,
        slices: usize,
    },
    /// A win-rate forecast against the decks in `against` (Game night), or against my next
    /// table when it is empty (the Home tab).
    Forecast { deck: Deck, against: Vec<Deck>, games: u32 },
    /// The optimiser (and auto-build's refine stage), or the claims test.
    Opt {
        commander: String,
        deck: Deck,
        claims: bool,
        names: Vec<String>,
        effort: crate::lab::Effort,
        refine: bool,
        weight: f32,
        /// The time budget in deck-games (`lab::Progress::budget`; 0: none).
        budget: usize,
    },
    /// Deep optimise (`interact::optimize`), its games split over the workers.
    Deep { deck: Deck, plan: crate::interact::Plan, rounds: usize, weight: f32 },
    /// Measured card power in the deck (and every league deck with `league`).
    Measure { deck: Deck, games: u32, league: bool },
    /// The simulated season (`opponents::season`), as JSON (its cache's form).
    Season { seed: u64 },
    /// The card synergy (package) test.
    Synergy { deck: Deck, cards: Vec<String>, games: u32, table: bool, seed: u64 },
    /// Scryfall tags for the cards of these sets (`tags::download`; requests may block here).
    Tags { sets: Vec<String> },
    /// The Play tab's deep hint (`review::hint_playouts`): play-outs `slice`, `slice +
    /// slices`, ... below `max`, for at most `ms` milliseconds.
    Hint {
        report: crate::playtest::human::Report,
        opts: Vec<(String, crate::playtest::human::Answer)>,
        slice: usize,
        slices: usize,
        max: u32,
        ms: u32,
    },
    /// The Play tab's "What should I play?" (`play_hint::tries`): the deals `slice`, `slice +
    /// slices`, ... below `deals`, for at most `ms` milliseconds.
    Plays {
        report: crate::playtest::human::Report,
        plays: Vec<(crate::playtest::play_hint::Play, String)>,
        slice: u32,
        slices: u32,
        deals: u32,
        ms: u32,
    },
    /// The Opening hands page: a short run of games for one hand (`opening::Ask`).
    Opening { ask: crate::playtest::opening::Ask },
    /// The same page under the league's opening draw (`opening::DigAsk`).
    Dig { ask: crate::playtest::opening::DigAsk },
}

/// What a farmed slice answers: the job's finished answer (bincode), or its games of
/// the next batch.
#[derive(Serialize, Deserialize)]
enum FarmStep {
    Done(Vec<u8>),
    Part(crate::playtest::lab::farm::Part),
}

#[derive(Serialize, Deserialize)]
struct Input {
    ctx: Ctx,
    job: Job,
}

// ------------------------------------------------------------------ worker side

type Reporter = Box<dyn Fn() -> JsValue>;

thread_local! {
    /// How the running job reports progress, and when it last did.
    static REPORT: RefCell<Option<(Reporter, f64)>> = const { RefCell::new(None) };
}

fn post(key: &str, v: &JsValue) {
    if let Ok(scope) = js_sys::global().dyn_into::<web_sys::DedicatedWorkerGlobalScope>() {
        let msg = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&msg, &key.into(), v);
        let _ = scope.post_message(&msg);
    }
}

/// Called as games finish and Lab stages change (in a worker): sends the page the job's
/// progress, at most every 200 ms.
pub fn tick() {
    REPORT.with(|r| {
        let mut r = r.borrow_mut();
        let Some((report, last)) = r.as_mut() else { return };
        let now = js_sys::Date::now();
        if now - *last < 200.0 {
            return;
        }
        *last = now;
        post("progress", &report());
    });
}

fn report_with(f: impl Fn() -> JsValue + 'static) {
    REPORT.with(|r| *r.borrow_mut() = Some((Box::new(f), 0.0)));
}

/// Progress as `[done, total, stage]`.
fn report_lab(p: Arc<crate::lab::Progress>) {
    report_with(move || {
        js_sys::Array::of3(
            &(p.done.load(Relaxed) as f64).into(),
            &(p.total.load(Relaxed) as f64).into(),
            &p.stage().into(),
        )
        .into()
    });
}

/// Progress as `[done]`.
fn report_count(d: Arc<AtomicUsize>) {
    report_with(move || js_sys::Array::of1(&(d.load(Relaxed) as f64).into()).into());
}

thread_local! {
    /// The page's files as this worker last got them, and the cards loaded with them.
    static DB: RefCell<Option<(Files, Rc<CardDb>)>> = const { RefCell::new(None) };
}

/// Installs the page's `files` and returns the cards as the page has them. The cards are
/// loaded again whenever a file changed (Scryfall tags arriving, a set switched on, new
/// ratings): workers that disagreed about them would build different decks, and one
/// measurement would mix their games.
fn worker_db(files: Files) -> Rc<CardDb> {
    DB.with(|d| {
        let mut d = d.borrow_mut();
        if let Some((had, db)) = d.as_ref()
            && *had == files
        {
            return db.clone();
        }
        // (A file an earlier job left here and the page no longer has.)
        for (path, _) in data_files(std::path::Path::new("/app/data")).0 {
            if !files.0.iter().any(|(p, _)| *p == path) {
                let _ = crate::vfs::remove_file(path);
            }
        }
        for (path, bytes) in &files.0 {
            let _ = crate::vfs::write(path, bytes);
        }
        let dir = crate::paths::web_data_dir();
        let mut db = CardDb::load(&dir.join("cards.json")).expect("built-in cards");
        db.attach_ratings(&dir);
        let db = Rc::new(db);
        *d = Some((files, db.clone()));
        db
    })
}

fn ser<T: Serialize>(t: &T) -> Vec<u8> {
    bincode::serialize(t).unwrap_or_default()
}

/// Runs one job in a worker (called by the worker script): `input` and the answer are
/// bincode. An empty answer means the job couldn't run.
#[wasm_bindgen]
pub fn clo_run_job(input: &[u8]) -> Vec<u8> {
    let Ok(Input { ctx, job }) = bincode::deserialize::<Input>(input) else {
        return Vec::new();
    };
    let db = worker_db(ctx.files);
    let rules = ctx.rules.rules();
    let dir = rules.data_dir.clone().unwrap_or_else(|| PathBuf::from("/app/data"));
    let coll = Collection::new(dir.join("collection.txt"), ctx.pool);
    let out = match job {
        Job::Farmed { job, id, memo, slice, slices } => {
            let (out, part) = crate::playtest::lab::farm::run(id, memo, slice, slices, || {
                exec(*job, &db, &rules, &dir, &coll)
            });
            ser(&match part {
                Some(part) => FarmStep::Part(part),
                None => FarmStep::Done(out),
            })
        }
        job => exec(job, &db, &rules, &dir, &coll),
    };
    REPORT.with(|r| *r.borrow_mut() = None);
    out
}

/// One job's answer (bincode).
fn exec(job: Job, db: &CardDb, rules: &Rules, dir: &std::path::Path, coll: &Collection) -> Vec<u8> {
    let (db, rules, coll) = (db, rules.clone(), coll);
    let table = || crate::table::gauntlet(&crate::table::Table::load(dir), db);
    let never = AtomicBool::new(false);
    use crate::playtest::lab::farm::cached;
    match job {
        Job::Farmed { .. } => Vec::new(),
        Job::Tags { sets } => ser(&crate::tags::download(&sets)),
        Job::Rank { slice, slices } => {
            let options = ranking::candidates(&db, &coll, &rules);
            let bed = TestBed::new(&db, &rules);
            let mut out: Vec<(usize, Evaluation)> = Vec::new();
            for (i, (name, piper)) in options.iter().enumerate() {
                if i % slices != slice {
                    continue;
                }
                if let Some(cmd) = db.get(name) {
                    out.push((i, ranking::evaluate(cmd, *piper, &db, &coll, &rules, &bed)));
                }
                post("progress", &js_sys::Array::of1(&1.into()).into());
            }
            ser(&out)
        }
        Job::Lab { commander, deck, effort, table: vs_table, budget } => {
            let Some(cmd) = db.get(&commander).cloned() else { return Vec::new() };
            let p = Arc::new(crate::lab::Progress::new());
            p.set_budget(budget);
            report_lab(p.clone());
            let report = if vs_table {
                let table = cached(|| Rc::new(table()));
                crate::lab::explore_with(&cmd, &deck, &db, &coll, &rules, effort, &table, &p)
            } else {
                crate::lab::explore(&cmd, &deck, &db, &coll, &rules, effort, &p)
            };
            ser(&report)
        }
        Job::Forecast { deck, against, games } => {
            let table = if against.is_empty() {
                table()
            } else {
                against.iter().map(|d| crate::playtest::Prepared::new(d, db)).collect()
            };
            ser(&crate::games::predict(&deck, &table, &db, &rules, games))
        }
        Job::Opt { commander, deck, claims, names, effort, refine, weight, budget } => {
            let Some(cmd) = db.get(&commander).cloned() else { return Vec::new() };
            let p = Arc::new(crate::lab::Progress::new());
            p.set_budget(budget);
            report_lab(p.clone());
            // (Read once a worker, not on every round of a farmed job.)
            let opp = cached(|| {
                Rc::new(crate::optimize::Opponents {
                    table: table(),
                    league: crate::table::peer_field(&db, &rules),
                    table_weight: weight,
                })
            });
            let out = crate::optimize::run_job(
                &cmd, &deck, &db, &coll, &rules, &opp, claims, &names, effort, refine, &p,
            );
            ser(&out)
        }
        Job::Deep { deck, plan, rounds, weight } => {
            let p = Arc::new(crate::lab::Progress::new());
            report_lab(p.clone());
            // (Read once a worker, not on every round of a farmed job.)
            let opp = cached(|| {
                Rc::new(crate::optimize::Opponents {
                    table: table(),
                    league: crate::table::peer_field(&db, &rules),
                    table_weight: weight,
                })
            });
            web_sys::console::log_1(&format!("deep optimise inputs: {}", crate::interact::inputs_digest(&deck, &db, &coll, &rules, &opp)).into());
            let out = crate::interact::optimize(&deck, &db, &coll, &rules, &opp, &plan, rounds, &p);
            ser(&crate::optimize::JobResult::Opt(out))
        }
        Job::Measure { deck, games, league } => {
            let d = Arc::new(AtomicUsize::new(0));
            report_count(d.clone());
            let job = crate::playtest::simvalues::PoolJob::new(&deck, &db, &coll, &rules, games, league);
            ser(&job.run(&rules, &d, &never))
        }
        Job::Season { seed } => {
            let s = crate::opponents::season(&db, &rules, seed);
            ser(&serde_json::to_string(&*s).unwrap_or_default())
        }
        Job::Hint { report, opts, slice, slices, max, ms } => {
            let d = Arc::new(AtomicUsize::new(0));
            report_count(d.clone());
            let deadline = web_time::Instant::now() + std::time::Duration::from_millis(ms as u64);
            let idx = (slice as u64..max as u64).step_by(slices.max(1));
            ser(&crate::playtest::review::hint_playouts(&report, db, &opts, idx, Some(deadline), &d, &never))
        }
        Job::Plays { report, plays, slice, slices, deals, ms } => {
            use crate::playtest::play_hint;
            let d = Arc::new(AtomicUsize::new(0));
            report_count(d.clone());
            let deadline = web_time::Instant::now() + std::time::Duration::from_millis(ms as u64);
            let idx = (slice..deals).step_by(slices.max(1) as usize);
            ser(&play_hint::tries(&report, db, &plays, play_hint::ROUNDS, idx, Some(deadline), d, Arc::new(AtomicBool::new(false))))
        }
        Job::Opening { ask } => {
            let table = crate::table::Table::load(dir);
            let (table, _) = crate::playtest::opening::opponents(&table, db, &rules);
            ser(&ask.play(&table, db, &rules))
        }
        Job::Dig { ask } => {
            let table = crate::table::Table::load(dir);
            let (table, _) = crate::playtest::opening::opponents(&table, db, &rules);
            ser(&ask.play(&table, db, &rules))
        }
        Job::Synergy { deck, cards, games, table: vs_table, seed } => {
            let d = Arc::new(AtomicUsize::new(0));
            report_count(d.clone());
            let gauntlet =
                cached(|| Rc::new(if vs_table { table() } else { crate::table::peer_field(&db, &rules) }));
            ser(&crate::playtest::synergy::package_synergy(
                &deck, &cards, &db, &rules, &gauntlet, games, seed, &d, &never,
            ))
        }
    }
}

// ------------------------------------------------------------------ page side

#[wasm_bindgen]
extern "C" {
    /// The URL of this program's JavaScript module (the workers import it too).
    #[wasm_bindgen(thread_local_v2, js_namespace = ["import", "meta"], js_name = url)]
    static MODULE_URL: js_sys::JsString;
}

const WORKER_JS: &str = r#"
import init, { clo_run_job } from "MODULE_URL";
let ready = null;
self.onmessage = async (e) => {
  if (e.data.module) { ready = init({ module_or_path: e.data.module }); return; }
  try {
    await ready;
    const out = clo_run_job(e.data.input);
    self.postMessage({ done: out }, [out.buffer]);
  } catch (err) {
    // A panic leaves this instance unusable: the page replaces the worker.
    console.error("job failed:", err);
    self.postMessage({ failed: String(err) });
  }
};
"#;

type Done = Box<dyn FnOnce(Vec<u8>)>;
type OnProgress = Rc<dyn Fn(js_sys::Array)>;
type Stopped = Rc<dyn Fn() -> bool>;

struct Task {
    /// What the job is, for the status line if it fails.
    what: &'static str,
    input: Vec<u8>,
    progress: OnProgress,
    stopped: Stopped,
    /// Is the answer still of use? If not, the task is dropped from the queue (a task
    /// already running finishes, unlike a stopped one).
    wanted: Stopped,
    done: Done,
}

struct Pool {
    url: String,
    /// Fresh workers started in each slot after a failure (capped: a worker that can't
    /// load at all would otherwise be restarted forever).
    restarts: Vec<u32>,
    /// Slots given up on.
    dead: usize,
    workers: Vec<web_sys::Worker>,
    idle: Vec<usize>,
    queue: VecDeque<Task>,
    /// What each busy worker is doing (its task without the input).
    running: Vec<Option<(OnProgress, Stopped, Done)>>,
    /// What each busy worker is doing, for the status line if it fails.
    running_what: Vec<&'static str>,
}

thread_local! {
    static POOL: RefCell<Option<Rc<RefCell<Pool>>>> = const { RefCell::new(None) };
}

/// How many workers: the browser's cores, at most 8; 0 if workers can't start here.
pub fn workers() -> usize {
    pool().map_or(0, |p| {
        let p = p.borrow();
        p.workers.len() - p.dead
    })
}

/// With every slot given up on, the pool is dropped: queued jobs end with no answer and
/// later jobs run on the page (`workers()` is 0 and `pool()` doesn't start another).
fn give_up_if_empty(pool: &Rc<RefCell<Pool>>) {
    let queued: Vec<Task> = {
        let mut p = pool.borrow_mut();
        if p.dead < p.workers.len() {
            return;
        }
        p.queue.drain(..).collect()
    };
    GAVE_UP.with(|g| g.set(true));
    POOL.with(|cell| *cell.borrow_mut() = None);
    for t in queued {
        (t.done)(Vec::new());
    }
}

thread_local! {
    static FAILED: RefCell<Option<&'static str>> = const { RefCell::new(None) };
}

/// What failed on a worker since the last call (a job that crashed), for the status line.
pub fn take_failure() -> Option<&'static str> {
    FAILED.with(|f| f.borrow_mut().take())
}

thread_local! {
    static GAVE_UP: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn pool() -> Option<Rc<RefCell<Pool>>> {
    if GAVE_UP.with(|g| g.get()) {
        return None;
    }
    POOL.with(|cell| {
        if let Some(p) = cell.borrow().as_ref() {
            return Some(p.clone());
        }
        let p = start_pool()?;
        *cell.borrow_mut() = Some(p.clone());
        Some(p)
    })
}

/// Phones and tablets (touch screens) and devices with 4 GB or less.
fn small_device(nav: &web_sys::Navigator, memory: Option<f64>) -> bool {
    nav.max_touch_points() > 0 || memory.is_some_and(|m| m <= 4.0)
}

/// Whether this is a phone, tablet or low-memory device (they get 4 workers and the small
/// Deep-optimise plan).
pub fn is_small_device() -> bool {
    web_sys::window().is_some_and(|w| {
        let nav = w.navigator();
        let memory = js_sys::Reflect::get(&nav, &"deviceMemory".into()).ok().and_then(|v| v.as_f64());
        small_device(&nav, memory)
    })
}

fn start_pool() -> Option<Rc<RefCell<Pool>>> {
    let window = web_sys::window()?;
    let nav = window.navigator();
    // Each worker holds its own copy of the program and card data (about 35 MB): at most
    // 4 on phones and tablets (touch screens) and on devices with 4 GB or less.
    let memory = js_sys::Reflect::get(&nav, &"deviceMemory".into())
        .ok()
        .and_then(|v| v.as_f64());
    let small = small_device(&nav, memory);
    let n = (nav.hardware_concurrency() as usize).clamp(1, if small { 4 } else { 8 });
    let script = WORKER_JS.replace("MODULE_URL", &String::from(MODULE_URL.with(Clone::clone)));
    let parts = js_sys::Array::of1(&script.into());
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type("text/javascript");
    let blob = web_sys::Blob::new_with_str_sequence_and_options(&parts, &opts).ok()?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).ok()?;
    let pool = Rc::new(RefCell::new(Pool {
        url,
        restarts: Vec::new(),
        dead: 0,
        workers: Vec::new(),
        idle: Vec::new(),
        queue: VecDeque::new(),
        running: Vec::new(),
        running_what: Vec::new(),
    }));
    for i in 0..n {
        let Some(w) = new_worker(&pool, i) else { break };
        let mut p = pool.borrow_mut();
        p.workers.push(w);
        p.idle.push(i);
        p.running.push(None);
        p.running_what.push("");
        p.restarts.push(0);
    }
    if pool.borrow().workers.is_empty() {
        return None;
    }
    Some(pool)
}

/// Starts worker `i` (it compiles nothing: it gets this page's compiled module).
fn new_worker(pool: &Rc<RefCell<Pool>>, i: usize) -> Option<web_sys::Worker> {
    let wopts = web_sys::WorkerOptions::new();
    wopts.set_type(web_sys::WorkerType::Module);
    let url = pool.borrow().url.clone();
    let w = web_sys::Worker::new_with_options(&url, &wopts).ok()?;
    let start = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&start, &"module".into(), &wasm_bindgen::module());
    w.post_message(&start).ok()?;
    let weak = Rc::downgrade(pool);
    let on_message = Closure::<dyn FnMut(web_sys::MessageEvent)>::new(move |e: web_sys::MessageEvent| {
        let Some(pool) = weak.upgrade() else { return };
        let data = e.data();
        if let Ok(p) = js_sys::Reflect::get(&data, &"progress".into()) {
            if !p.is_undefined() {
                let cb = pool.borrow().running[i].as_ref().map(|(p, _, _)| p.clone());
                if let Some(cb) = cb {
                    cb(js_sys::Array::from(&p));
                }
                sweep(&pool);
                return;
            }
        }
        let failed = js_sys::Reflect::get(&data, &"failed".into()).is_ok_and(|v| !v.is_undefined());
        if failed {
            fail(&pool, i);
            return;
        }
        let out = js_sys::Reflect::get(&data, &"done".into())
            .ok()
            .map(|v| js_sys::Uint8Array::new(&v).to_vec())
            .unwrap_or_default();
        let finished = pool.borrow_mut().running[i].take();
        pool.borrow_mut().idle.push(i);
        if let Some((_, _, done)) = finished {
            done(out);
        }
        dispatch(&pool);
    });
    w.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    on_message.forget();
    // The worker script failed to load or threw outside a job.
    let weak = Rc::downgrade(pool);
    let on_error = Closure::<dyn FnMut(web_sys::Event)>::new(move |_: web_sys::Event| {
        if let Some(pool) = weak.upgrade() {
            fail(&pool, i);
        }
    });
    w.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    on_error.forget();
    Some(w)
}

/// Worker `i` failed (a panic in its job, or it couldn't load): its job ends with no
/// answer (`done` gets None), and a fresh worker takes its place.
fn fail(pool: &Rc<RefCell<Pool>>, i: usize) {
    let finished = pool.borrow_mut().running[i].take();
    if finished.is_some() {
        let what = pool.borrow().running_what[i];
        FAILED.with(|f| *f.borrow_mut() = Some(what));
    }
    pool.borrow().workers[i].terminate();
    pool.borrow_mut().idle.retain(|&k| k != i);
    let tries = {
        let mut p = pool.borrow_mut();
        p.restarts[i] += 1;
        p.restarts[i]
    };
    // After 3 failures the slot stays empty (no longer idle, so it gets no jobs).
    if tries <= 3 {
        if let Some(w) = new_worker(pool, i) {
            let mut p = pool.borrow_mut();
            p.workers[i] = w;
            p.idle.push(i);
        }
    } else {
        pool.borrow_mut().dead += 1;
        give_up_if_empty(pool);
    }
    if let Some((_, _, done)) = finished {
        done(Vec::new());
    }
    dispatch(pool);
}

/// Shuts down the workers whose jobs were stopped and starts fresh ones in their place.
/// Runs when a job is queued and whenever a worker reports progress (every 200 ms or so
/// while games are played), so a stop takes effect within about that long.
fn sweep(pool: &Rc<RefCell<Pool>>) {
    let stopped: Vec<usize> = {
        let p = pool.borrow();
        (0..p.running.len())
            .filter(|&i| p.running[i].as_ref().is_some_and(|(_, s, _)| s()))
            .collect()
    };
    for i in stopped {
        pool.borrow().workers[i].terminate();
        // Its result is dropped, so the job's channel closes (the page sees it stopped).
        pool.borrow_mut().running[i] = None;
        if let Some(w) = new_worker(pool, i) {
            let mut p = pool.borrow_mut();
            p.workers[i] = w;
            p.idle.push(i);
        }
    }
    dispatch(pool);
}

fn dispatch(pool: &Rc<RefCell<Pool>>) {
    loop {
        let mut p = pool.borrow_mut();
        // Jobs stopped before they started are dropped.
        p.queue.retain(|t| !(t.stopped)() && (t.wanted)());
        if p.idle.is_empty() || p.queue.is_empty() {
            return;
        }
        let i = p.idle.pop().unwrap();
        let t = p.queue.pop_front().unwrap();
        let msg = js_sys::Object::new();
        let bytes = js_sys::Uint8Array::from(t.input.as_slice());
        let _ = js_sys::Reflect::set(&msg, &"input".into(), &bytes);
        p.running[i] = Some((t.progress, t.stopped, t.done));
        p.running_what[i] = t.what;
        let _ = p.workers[i].post_message(&msg);
    }
}

fn data_files(dir: &std::path::Path) -> Files {
    // The compiled-in files every worker installs itself (`paths::web_data_dir`).
    let skip = ["cards.json", crate::playtest::simvalues::DEFAULT_FILE];
    Files(
        crate::vfs::files_under(dir)
            .into_iter()
            .filter(|(p, _)| !skip.iter().any(|s| p.ends_with(s)))
            .collect(),
    )
}

fn ctx(coll: &Collection, rules: &Rules) -> Ctx {
    let dir = rules.data_dir.clone().unwrap_or_else(|| PathBuf::from("/app/data"));
    Ctx {
        files: data_files(&dir),
        pool: coll.counts.clone(),
        rules: RulesWire::from(rules),
    }
}

/// Queues `job`; `done` gets its answer (None if the worker couldn't run it). Never
/// called for a job that `stopped` says was stopped. False if no worker could start (the
/// caller then runs the job on the page).
fn run<O: DeserializeOwned + 'static>(
    coll: &Collection,
    rules: &Rules,
    job: Job,
    progress: impl Fn(js_sys::Array) + 'static,
    stopped: impl Fn() -> bool + 'static,
    done: impl FnOnce(Option<O>) + 'static,
) -> bool {
    run_while(&ctx(coll, rules), job, progress, stopped, || true, done)
}

/// `run`, but the job is forgotten if it hasn't started when `wanted` turns false.
fn run_while<O: DeserializeOwned + 'static>(
    ctx: &Ctx,
    job: Job,
    progress: impl Fn(js_sys::Array) + 'static,
    stopped: impl Fn() -> bool + 'static,
    wanted: impl Fn() -> bool + 'static,
    done: impl FnOnce(Option<O>) + 'static,
) -> bool {
    let Some(pool) = pool() else { return false };
    let what = job_name(&job);
    let input = bincode::serialize(&Input { ctx: ctx.clone(), job }).unwrap_or_default();
    pool.borrow_mut().queue.push_back(Task {
        what,
        input,
        progress: Rc::new(progress),
        stopped: Rc::new(stopped),
        wanted: Rc::new(wanted),
        done: Box::new(move |out| done(bincode::deserialize(&out).ok())),
    });
    // A job started after another was stopped shouldn't wait behind it.
    sweep(&pool);
    true
}

/// What a job is, for the status line if it fails.
fn job_name(job: &Job) -> &'static str {
    match job {
        Job::Rank { .. } => "commander ranking",
        Job::Lab { .. } => "Playtest Lab",
        Job::Farmed { job, .. } => job_name(job),
        Job::Forecast { .. } => "forecast",
        Job::Opt { .. } => "optimiser",
        Job::Deep { .. } => "deep optimiser",
        Job::Measure { .. } => "card power",
        Job::Season { .. } => "season simulation",
        Job::Synergy { .. } => "synergy test",
        Job::Tags { .. } => "Scryfall tags",
        Job::Hint { .. } => "deep hint",
        Job::Plays { .. } => "play hint",
        Job::Opening { .. } | Job::Dig { .. } => "opening hand check",
    }
}

/// `run`, but with two or more workers the job's games are split across all of them
/// (`playtest::lab::farm`): every worker replays the games measured so far and plays
/// its share of the next batch (or several smaller shares, one after another, when that
/// saves waiting for the slowest worker: `farm::next_slices`); the page merges the shares and starts the next round,
/// until the workers return the answer. The answer is the same as from one worker. If
/// the job is stopped, the workers are shut down and the round's state (with `done`) is
/// dropped, as with `run`.
fn run_farmed<O: DeserializeOwned + 'static>(
    coll: &Collection,
    rules: &Rules,
    job: Job,
    progress: impl Fn(js_sys::Array) + 'static,
    stopped: impl Fn() -> bool + 'static,
    done: impl FnOnce(Option<O>) + 'static,
) -> bool {
    let workers = workers();
    if workers < 2 {
        return run(coll, rules, job, progress, stopped, done);
    }
    let st = Rc::new(FarmState {
        job,
        id: next_farm_id(),
        ctx: ctx(coll, rules),
        progress: Rc::new(progress),
        stopped: Rc::new(stopped),
        done: RefCell::new(Some(Box::new(move |b: Option<Vec<u8>>| {
            done(b.and_then(|b| bincode::deserialize(&b).ok()))
        }))),
        round: RefCell::new(Round { slices: 2 * workers, ..Round::default() }),
    });
    farm_round(&st);
    true
}

/// A new id for a farmed run: this page's count of them, after the page's start time.
fn next_farm_id() -> u64 {
    thread_local! {
        static NEXT: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }
    let n = NEXT.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    ((js_sys::Date::now() as u64) << 16) ^ n
}

struct FarmState {
    job: Job,
    id: u64,
    /// What the page had when the job began. Every slice of every round gets the same, so
    /// tags or settings that change meanwhile can't make the replays differ.
    ctx: Ctx,
    progress: OnProgress,
    stopped: Stopped,
    done: RefCell<Option<Box<dyn FnOnce(Option<Vec<u8>>)>>>,
    round: RefCell<Round>,
}

#[derive(Default)]
struct Round {
    memo: Vec<crate::playtest::lab::Outcomes>,
    /// How many slices this round has, and how far each is: deck-games counted since the
    /// round began, as if every slice were as far.
    slices: usize,
    done: Vec<f64>,
    /// This round's answers so far (by slice), and slices tried twice.
    parts: Vec<Option<crate::playtest::lab::farm::Part>>,
    answered: usize,
    retried: Vec<usize>,
}

impl FarmState {
    fn finish(&self, answer: Option<Vec<u8>>) {
        let done = self.done.borrow_mut().take();
        if let Some(done) = done {
            done(answer);
        }
    }
    fn finished(&self) -> bool {
        self.done.borrow().is_none()
    }
}

impl Round {
    /// Deck-games of the rounds before this one.
    fn before(&self) -> f64 {
        self.memo.iter().map(|o| o.deck_games() as f64).sum()
    }

    /// Slice `slice` reports `done` deck-games: how many the job has played in all.
    fn played(&mut self, slice: usize, done: f64) -> f64 {
        let before = self.before();
        if let Some(d) = self.done.get_mut(slice) {
            *d = d.max(done - before);
        }
        (before + self.done.iter().sum::<f64>() / self.slices.max(1) as f64).round()
    }
}

fn farm_round(st: &Rc<FarmState>) {
    let slices = {
        let mut r = st.round.borrow_mut();
        r.parts = vec![None; r.slices];
        r.done = vec![0.0; r.slices];
        r.answered = 0;
        r.retried.clear();
        r.slices
    };
    for slice in 0..slices {
        farm_slice(st, slice);
    }
}

fn farm_slice(st: &Rc<FarmState>, slice: usize) {
    let job = Job::Farmed {
        job: Box::new(st.job.clone()),
        id: st.id,
        memo: st.round.borrow().memo.clone(),
        slice,
        slices: st.round.borrow().slices,
    };
    let s = st.clone();
    let on_progress = move |a: js_sys::Array| {
        let played = s.round.borrow_mut().played(slice, num(&a, 0) as f64);
        a.set(0, played.into());
        (s.progress)(a)
    };
    let stopped = st.stopped.clone();
    // Once one slice has the job's answer, the others needn't start.
    let (s, open) = (st.clone(), st.clone());
    let wanted = move || !open.finished();
    let done = move |step: Option<FarmStep>| farm_answer(&s, slice, step);
    let queued = run_while(&st.ctx, job, on_progress, move || stopped(), wanted, done);
    if !queued {
        farm_answer(st, slice, None);
    }
}

fn farm_answer(st: &Rc<FarmState>, slice: usize, step: Option<FarmStep>) {
    if st.finished() {
        return;
    }
    match step {
        Some(FarmStep::Done(answer)) => st.finish(Some(answer)),
        Some(FarmStep::Part(part)) => {
            let mut r = st.round.borrow_mut();
            if r.parts[slice].is_none() {
                r.done[slice] = (part.decks * part.games as usize) as f64;
                r.parts[slice] = Some(part);
                r.answered += 1;
            }
            if r.answered < r.slices {
                return;
            }
            let parts: Vec<_> = r.parts.iter_mut().filter_map(Option::take).collect();
            match crate::playtest::lab::farm::merge(&parts) {
                Some(o) => {
                    r.memo.push(o);
                    r.slices = crate::playtest::lab::farm::next_slices(&parts, workers());
                    drop(r);
                    farm_round(st);
                }
                None => {
                    let shapes: Vec<_> = parts.iter().map(|p| (p.decks, p.games, p.wins.len())).collect();
                    let round = r.memo.len();
                    drop(r);
                    web_sys::console::error_1(&format!("the workers' games don't fit together (decks, games, played): {shapes:?}, round {round}").into());
                    st.finish(None);
                }
            }
        }
        // The worker failed: its slice is tried once more, then the job fails.
        None => {
            web_sys::console::error_1(&format!("worker slice {slice} gave no answer in round {}", st.round.borrow().memo.len()).into());
            let again = {
                let mut r = st.round.borrow_mut();
                let again = !r.retried.contains(&slice);
                if again {
                    r.retried.push(slice);
                }
                again
            };
            if again {
                farm_slice(st, slice);
            } else {
                st.finish(None);
            }
        }
    }
}

fn num(a: &js_sys::Array, i: u32) -> usize {
    a.get(i).as_f64().unwrap_or(0.0) as usize
}

/// Copies `[done, total, stage]` into a Lab progress.
fn into_lab(p: Arc<crate::lab::Progress>) -> impl Fn(js_sys::Array) {
    move |a| {
        p.done.store(num(&a, 0), Relaxed);
        p.total.store(num(&a, 1), Relaxed);
        if let Some(stage) = a.get(2).as_string() {
            p.set_stage(&stage);
        }
    }
}

/// Copies `[done]` into a counter.
fn into_count(d: Arc<AtomicUsize>) -> impl Fn(js_sys::Array) {
    move |a| d.store(num(&a, 0), Relaxed)
}

/// The commander ranking on the workers (`ranking::rank_with_preview` without the
/// singleton preview, which the league no longer needs: it is singleton from Session 6).
/// `done` counts finished options; the rankings arrive on `tx`. A slice whose worker
/// fails is tried once more; if it fails again, its commanders are left out and named
/// in `Rankings::missing`.
pub fn rank(
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    weights: ranking::Weights,
    done: Arc<AtomicUsize>,
    tx: Sender<ranking::Rankings>,
) -> bool {
    let slices = workers();
    if slices == 0 {
        return false;
    }
    let options = ranking::candidates(db, coll, rules);
    let state = Rc::new(RankState {
        coll: coll.clone(),
        rules: rules.clone(),
        weights,
        done,
        tx,
        slices,
        options,
        results: RefCell::new((0, Vec::new(), Vec::new())),
    });
    for slice in 0..slices {
        rank_slice(&state, slice, false);
    }
    true
}

struct RankState {
    coll: Collection,
    rules: Rules,
    weights: ranking::Weights,
    done: Arc<AtomicUsize>,
    tx: Sender<ranking::Rankings>,
    slices: usize,
    options: Vec<(String, Option<char>)>,
    /// Slices finished, their evaluations, commanders left out.
    results: RefCell<(usize, Vec<(usize, Evaluation)>, Vec<String>)>,
}

fn rank_slice(state: &Rc<RankState>, slice: usize, retry: bool) {
    let d = state.done.clone();
    // This attempt's finished options, taken back off the bar if it fails.
    let counted = Rc::new(std::cell::Cell::new(0usize));
    let c = counted.clone();
    let st = state.clone();
    let queued = run(
        &state.coll,
        &state.rules,
        Job::Rank { slice, slices: state.slices },
        move |a| {
            let n = num(&a, 0);
            c.set(c.get() + n);
            d.fetch_add(n, Relaxed);
        },
        || false,
        move |part: Option<Vec<(usize, Evaluation)>>| match part {
            Some(part) => {
                let mut r = st.results.borrow_mut();
                r.0 += 1;
                r.1.extend(part);
                drop(r);
                finish_rank(&st);
            }
            None => {
                st.done.fetch_sub(counted.get(), Relaxed);
                if retry {
                    slice_missing(&st, slice);
                } else {
                    rank_slice(&st, slice, true);
                }
            }
        },
    );
    // No worker left to take it (the pool gave up): its commanders are missing.
    if !queued {
        slice_missing(state, slice);
    }
}

fn slice_missing(st: &RankState, slice: usize) {
    let mut r = st.results.borrow_mut();
    r.0 += 1;
    r.2.extend(
        (slice..st.options.len())
            .step_by(st.slices)
            .map(|i| st.options[i].0.clone()),
    );
    drop(r);
    finish_rank(st);
}

fn finish_rank(st: &RankState) {
    let mut r = st.results.borrow_mut();
    if r.0 < st.slices {
        return;
    }
    let mut all = std::mem::take(&mut r.1);
    // The same order and finishing as `rank_all`.
    all.sort_by_key(|(i, _)| *i);
    let mut now: Vec<Evaluation> = all.into_iter().map(|(_, e)| e).collect();
    ranking::finalize(&mut now, &st.weights);
    let mut missing = std::mem::take(&mut r.2);
    // A commander with another option (with or without a partner) still ranked is not missing.
    missing.retain(|m| !now.iter().any(|e| &e.commander == m));
    missing.sort();
    missing.dedup();
    let _ = st.tx.send(ranking::Rankings { now, singleton: None, missing });
}

/// One Playtest Lab phase on a worker; its progress is copied into `progress`, the report
/// arrives on `tx` as `(table, report)`.
#[allow(clippy::too_many_arguments)]
pub fn lab(
    commander: &str,
    deck: &Deck,
    coll: &Collection,
    rules: &Rules,
    effort: crate::lab::Effort,
    table: bool,
    progress: Arc<crate::lab::Progress>,
    tx: Sender<(bool, Option<crate::lab::LabReport>)>,
) -> bool {
    let p = progress.clone();
    // The page's budget for the phase (`Progress::for_effort`): the worker keeps to it, as
    // the desktop does.
    let budget = progress.budget.load(Relaxed);
    let job = Job::Lab { commander: commander.to_string(), deck: deck.clone(), effort, table, budget };
    // Split over the workers each round times only itself: the report shows the phase's.
    let started = js_sys::Date::now();
    run_farmed(coll, rules, job, into_lab(progress), move || p.cancel.load(Relaxed), move |r: Option<Option<crate::lab::LabReport>>| {
        let mut r = r.flatten();
        if let Some(r) = r.as_mut() {
            r.seconds = ((js_sys::Date::now() - started) / 1000.0) as f32;
        }
        let _ = tx.send((table, r));
    })
}

/// A forecast on a worker, against `against` or (when empty) my next table: `(rev, forecast)`
/// arrives on `tx`.
pub fn forecast(
    deck: &Deck,
    against: &[Deck],
    coll: &Collection,
    rules: &Rules,
    games: u32,
    rev: u64,
    tx: Sender<(u64, Option<(f32, f32)>)>,
) -> bool {
    let job = Job::Forecast { deck: deck.clone(), against: against.to_vec(), games };
    run(coll, rules, job, |_| {}, || false, move |r: Option<Option<(f32, f32)>>| {
        let _ = tx.send((rev, r.flatten()));
    })
}

/// The optimiser (`optimize::run_job`) with its games split over the workers, as Deep
/// optimise: the same answer as on one thread for the same budget (`progress`'s).
#[allow(clippy::too_many_arguments)]
pub fn opt(
    commander: &str,
    deck: &Deck,
    coll: &Collection,
    rules: &Rules,
    claims: bool,
    names: &[String],
    effort: crate::lab::Effort,
    refine: bool,
    weight: f32,
    progress: Arc<crate::lab::Progress>,
    tx: Sender<crate::optimize::JobResult>,
) -> bool {
    let p = progress.clone();
    let job = Job::Opt {
        commander: commander.to_string(),
        deck: deck.clone(),
        claims,
        names: names.to_vec(),
        effort,
        refine,
        weight,
        budget: progress.budget.load(Relaxed),
    };
    run_farmed(coll, rules, job, into_lab(progress), move || p.cancel.load(Relaxed), move |r: Option<crate::optimize::JobResult>| {
        if let Some(r) = r {
            let _ = tx.send(r);
        }
    })
}

/// Deep optimise with its games split over the workers (`interact::optimize` under
/// `playtest::lab::farm`, as card power): the same answer as on one thread.
#[allow(clippy::too_many_arguments)]
pub fn deep(
    deck: &Deck,
    coll: &Collection,
    rules: &Rules,
    plan: crate::interact::Plan,
    rounds: usize,
    weight: f32,
    progress: Arc<crate::lab::Progress>,
    tx: Sender<crate::optimize::JobResult>,
) -> bool {
    let p = progress.clone();
    let job = Job::Deep { deck: deck.clone(), plan, rounds, weight };
    run_farmed(coll, rules, job, into_lab(progress), move || p.cancel.load(Relaxed), move |r: Option<crate::optimize::JobResult>| {
        if let Some(r) = r {
            let _ = tx.send(r);
        }
    })
}

/// Measured card power on a worker (`simvalues::PoolJob::run`).
#[allow(clippy::too_many_arguments)]
pub fn measure(
    deck: &Deck,
    coll: &Collection,
    rules: &Rules,
    games: u32,
    league: bool,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    tx: Sender<Vec<crate::playtest::simvalues::Measurement>>,
) -> bool {
    let job = Job::Measure { deck: deck.clone(), games, league };
    run_farmed(coll, rules, job, into_count(done), move || cancel.load(Relaxed), move |r: Option<Vec<_>>| {
        if let Some(r) = r {
            let _ = tx.send(r);
        }
    })
}

/// The synergy test on a worker (`synergy::package_synergy`).
#[allow(clippy::too_many_arguments)]
pub fn synergy(
    deck: &Deck,
    cards: &[String],
    coll: &Collection,
    rules: &Rules,
    games: u32,
    table: bool,
    seed: u64,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    tx: Sender<Result<Option<crate::playtest::synergy::PackageReport>, String>>,
) -> bool {
    let job = Job::Synergy { deck: deck.clone(), cards: cards.to_vec(), games, table, seed };
    run_farmed(coll, rules, job, into_count(done), move || cancel.load(Relaxed), move |r: Option<Result<_, String>>| {
        if let Some(r) = r {
            let _ = tx.send(r);
        }
    })
}

/// The season simulation on a worker; `done` gets it, remembered and cached on the page
/// (`opponents::adopt`).
pub fn season(
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    seed: u64,
    done: impl FnOnce(Arc<crate::season::Season>) + 'static,
) -> bool {
    let (db, r) = (db.clone(), rules.clone());
    run(coll, rules, Job::Season { seed }, |_| {}, || false, move |s: Option<String>| {
        let s: crate::season::Season =
            s.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
        done(crate::opponents::adopt(&db, &r, seed, s));
    })
}

/// Scryfall tags downloaded on a worker (the page can't wait on the network); `done` gets
/// the file and the number of tags found, for the page to save (`tags::save`).
pub fn tags(
    coll: &Collection,
    rules: &Rules,
    sets: Vec<String>,
    done: impl FnOnce(Result<(crate::tags::TagsFile, usize), String>) + 'static,
) -> bool {
    run(coll, rules, Job::Tags { sets }, |_| {}, || false, move |r: Option<Result<_, String>>| {
        done(r.unwrap_or_else(|| Err("the worker stopped".into())))
    })
}

/// The Play tab's deep hint on every worker: each plays its share of the play-outs for at
/// most `ms` milliseconds. `done` counts the games played (one per option per play-out);
/// the summed (wins per option, play-outs) arrive on `tx` once every worker answered.
/// False if no worker could start (the caller runs it on the page, or not at all).
#[allow(clippy::too_many_arguments)]
pub fn hint(
    coll: &Collection,
    rules: &Rules,
    report: &crate::playtest::human::Report,
    opts: &[(String, crate::playtest::human::Answer)],
    max: u32,
    ms: u32,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    tx: Sender<(Vec<u32>, u32)>,
) -> bool {
    let slices = workers();
    if slices == 0 {
        return false;
    }
    let total: Rc<RefCell<(usize, Vec<u32>, u32)>> =
        Rc::new(RefCell::new((0, vec![0; opts.len()], 0)));
    let mut queued = false;
    for slice in 0..slices {
        let job = Job::Hint {
            report: report.clone(),
            opts: opts.to_vec(),
            slice,
            slices,
            max,
            ms,
        };
        // Each worker reports its own count: keep the last one per slice and add them up.
        let seen = Rc::new(std::cell::Cell::new(0usize));
        let (d, s2) = (done.clone(), seen.clone());
        let (t, tx, c) = (total.clone(), tx.clone(), cancel.clone());
        queued |= run(
            coll,
            rules,
            job,
            move |a| {
                let n = num(&a, 0);
                d.fetch_add(n.saturating_sub(s2.get()), Relaxed);
                s2.set(n);
            },
            move || c.load(Relaxed),
            move |r: Option<(Vec<u32>, u32)>| {
                let mut t = t.borrow_mut();
                t.0 += 1;
                if let Some((w, n)) = r {
                    for (a, b) in t.1.iter_mut().zip(w) {
                        *a += b;
                    }
                    t.2 += n;
                }
                if t.0 == slices {
                    let _ = tx.send((t.1.clone(), t.2));
                }
            },
        );
    }
    queued
}

/// The Play tab's "What should I play?" on every worker: each tries the plays on its share of
/// the deals for at most `ms` milliseconds. `done` counts the tries; they arrive together on
/// `tx` once every worker answered. False if no worker could start.
#[allow(clippy::too_many_arguments)]
pub fn plays(
    coll: &Collection,
    rules: &Rules,
    report: &crate::playtest::human::Report,
    plays: &[(crate::playtest::play_hint::Play, String)],
    deals: u32,
    ms: u32,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
    tx: Sender<crate::playtest::play_hint::Tries>,
) -> bool {
    let slices = workers() as u32;
    let total: Rc<RefCell<(u32, crate::playtest::play_hint::Tries)>> = Default::default();
    let mut queued = false;
    for slice in 0..slices {
        let job = Job::Plays { report: report.clone(), plays: plays.to_vec(), slice, slices, deals, ms };
        // Each worker reports its own count: keep the last one per slice and add them up.
        let seen = std::cell::Cell::new(0usize);
        let (d, t, tx, c) = (done.clone(), total.clone(), tx.clone(), cancel.clone());
        queued |= run(
            coll,
            rules,
            job,
            move |a| {
                let n = num(&a, 0);
                d.fetch_add(n.saturating_sub(seen.get()), Relaxed);
                seen.set(n);
            },
            move || c.load(Relaxed),
            move |r: Option<crate::playtest::play_hint::Tries>| {
                let mut t = t.borrow_mut();
                t.0 += 1;
                t.1.extend(r.into_iter().flatten());
                if t.0 == slices {
                    let _ = tx.send(std::mem::take(&mut t.1));
                }
            },
        );
    }
    queued
}

/// One run of the Opening hands page's games; `done` gets None if it couldn't run. False if no
/// worker could start.
pub fn opening(
    coll: &Collection,
    rules: &Rules,
    ask: crate::playtest::opening::Ask,
    done: impl FnOnce(Option<(crate::playtest::opening::Tally, crate::playtest::opening::Tally)>) + 'static,
) -> bool {
    run(
        coll,
        rules,
        Job::Opening { ask },
        |_| {},
        || false,
        move |r: Option<Option<_>>| done(r.flatten()),
    )
}

/// The same for the league's opening draw: a tally for each choice.
pub fn dig(
    coll: &Collection,
    rules: &Rules,
    ask: crate::playtest::opening::DigAsk,
    done: impl FnOnce(Option<Vec<crate::playtest::opening::Tally>>) + 'static,
) -> bool {
    run(coll, rules, Job::Dig { ask }, |_| {}, || false, move |r: Option<Option<_>>| done(r.flatten()))
}
