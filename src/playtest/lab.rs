//! Paired playtests: measure what a change to a deck is worth by playing the deck and the
//! changed deck through exactly the same games.
//!
//! Every game has its own seed (from the run's seed and the game's number), which fixes
//! the opponents, our seat and the whole game - shuffles included. A variant keeps the
//! library's layout and only changes which card one library entry is, so until the
//! swapped card is drawn (or searched for, or milled) the variant's game is the base
//! game, move for move. The difference "variant won - base won" is then zero in most
//! games, and its average measures the swap with far less noise than two independent
//! win rates would (common random numbers).

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A changed deck: each (out, in) pair repoints one library entry that is card `out`
/// (an index into `Prepared::cards`) to the card `in`. Several pairs make a combination;
/// a basic land out and a spell in (or the reverse) changes the land count.
#[derive(Clone)]
pub struct Variant {
    pub swaps: Vec<(u16, SimCard)>,
}

/// A paired measurement against the base deck: the average of (variant won - base won)
/// over the games, as a fraction (0.02 = two win-rate points), and its standard error.
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Measure {
    pub gain: f32,
    pub stderr: f32,
    pub games: u32,
}

impl Measure {
    /// How many standard errors the gain is from zero.
    pub fn z(&self) -> f32 {
        if self.stderr > 0.0 {
            self.gain / self.stderr
        } else if self.gain > 0.0 {
            f32::INFINITY
        } else if self.gain < 0.0 {
            f32::NEG_INFINITY
        } else {
            0.0
        }
    }

    /// Two independent measurements of the same change (different seeds) pooled.
    pub fn pool(&self, other: &Measure) -> Measure {
        let (a, b) = (self.games as f32, other.games as f32);
        if a + b == 0.0 {
            return Measure::default();
        }
        Measure {
            gain: (self.gain * a + other.gain * b) / (a + b),
            stderr: ((self.stderr * a).powi(2) + (other.stderr * b).powi(2)).sqrt() / (a + b),
            games: self.games + other.games,
        }
    }
}

/// Who won each game, for decks that all played the same numbered games.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Outcomes {
    pub games: u32,
    /// `wins[deck][game]`.
    wins: Vec<Vec<bool>>,
}

impl Outcomes {
    pub fn decks(&self) -> usize {
        self.wins.len()
    }

    pub fn win_rate(&self, deck: usize) -> f32 {
        let w = self.wins[deck].iter().filter(|&&x| x).count();
        w as f32 / self.games.max(1) as f32
    }

    /// Paired difference: deck `a`'s wins minus deck `b`'s, game by game.
    pub fn diff(&self, a: usize, b: usize) -> Measure {
        let n = self.games as usize;
        if n == 0 {
            return Measure::default();
        }
        let (mut sum, mut sq) = (0i64, 0i64);
        for g in 0..n {
            let d = self.wins[a][g] as i64 - self.wins[b][g] as i64;
            sum += d;
            sq += d * d;
        }
        let mean = sum as f64 / n as f64;
        let var = if n > 1 {
            ((sq as f64 - n as f64 * mean * mean) / (n as f64 - 1.0)).max(0.0)
        } else {
            0.0
        };
        Measure {
            gain: mean as f32,
            stderr: (var / n as f64).sqrt() as f32,
            games: n as u32,
        }
    }

    /// A paired linear combination of decks' wins, game by game: the mean over the games of
    /// `sum(weight * won)` and its standard error. `diff(a, b)` is `[(a, 1), (b, -1)]`; an
    /// interaction ("is the package worth more than its cards apart?") is
    /// `[(full, 1), (none, -1)]` minus each `(alone_i, 1), (none, -1)`, with the noise of
    /// every term counted once through the shared games.
    pub fn contrast(&self, terms: &[(usize, f64)]) -> Measure {
        let n = self.games as usize;
        if n == 0 {
            return Measure::default();
        }
        let (mut sum, mut sq) = (0f64, 0f64);
        for g in 0..n {
            let x: f64 = terms
                .iter()
                .map(|&(d, w)| if self.wins[d][g] { w } else { 0.0 })
                .sum();
            sum += x;
            sq += x * x;
        }
        let mean = sum / n as f64;
        let var = if n > 1 {
            ((sq - n as f64 * mean * mean) / (n as f64 - 1.0)).max(0.0)
        } else {
            0.0
        };
        Measure {
            gain: mean as f32,
            stderr: (var / n as f64).sqrt() as f32,
            games: n as u32,
        }
    }
}

#[cfg(test)]
mod contrast_tests {
    use super::*;

    #[test]
    fn contrast_matches_diff_and_counts_shared_noise_once() {
        let o = Outcomes {
            games: 6,
            wins: vec![
                vec![true, true, false, true, false, true],
                vec![true, false, false, true, false, false],
                vec![false, false, true, true, false, true],
            ],
        };
        let d = o.diff(0, 1);
        let c = o.contrast(&[(0, 1.0), (1, -1.0)]);
        assert!((d.gain - c.gain).abs() < 1e-6);
        assert!((d.stderr - c.stderr).abs() < 1e-6);
        // (0 - 1) - (2 - 1) = 0 - 2, game by game.
        let i = o.contrast(&[(0, 1.0), (1, -1.0), (2, -1.0), (1, 1.0)]);
        let d02 = o.diff(0, 2);
        assert!((i.gain - d02.gain).abs() < 1e-6);
        assert!((i.stderr - d02.stderr).abs() < 1e-6);
        assert_eq!(o.contrast(&[]).gain, 0.0);
    }

    /// `farm::cached` gives every replay of a farmed job (any slice) the value its first run
    /// worked out, and the split job the same answer as the job in one process.
    #[test]
    fn farm_cached_steps_run_once_a_job_and_keep_the_answer() {
        use std::cell::Cell;
        use std::sync::atomic::{AtomicBool, AtomicUsize};
        let first = Cell::new(0);
        let second = Cell::new(0);
        let job = || {
            let (done, cancel) = (AtomicUsize::new(0), AtomicBool::new(false));
            let play = |games: u32, salt: u32| {
                farm::intercept(2, games, &done, &cancel, |g| vec![(g * salt) % 3 == 0, g % 2 == 0])
                    .unwrap_or_else(|| Outcomes {
                        games,
                        wins: vec![
                            (0..games).map(|g| (g * salt) % 3 == 0).collect(),
                            (0..games).map(|g| g % 2 == 0).collect(),
                        ],
                    })
            };
            let a = farm::cached(|| {
                first.set(first.get() + 1);
                7u32
            });
            let o = play(10 + a, 1);
            let won = o.wins[0].iter().filter(|&&w| w).count() as u32;
            let b = farm::cached(|| {
                second.set(second.get() + 1);
                won + a
            });
            let o2 = play(b, 5);
            (a, b, o2.wins[0].iter().filter(|&&w| w).count())
        };
        let one = job();
        first.set(0);
        second.set(0);
        assert_eq!(farm::simulate(3, job), one);
        // The first step once for all slices and rounds; the second (after the first call)
        // once on the replayed path, plus on the slices winding down after round 1's part.
        assert_eq!(first.get(), 1);
        assert!(second.get() >= 1 && second.get() <= 4, "{}", second.get());
    }
}

impl Prepared {
    /// The index of a main-deck card by name (not the commanders).
    pub fn card_index(&self, name: &str) -> Option<u16> {
        self.library
            .iter()
            .copied()
            .find(|&i| self.cards[i as usize].name == name)
    }

    /// The card index of library slot `i`.
    pub fn library_card(&self, i: usize) -> u16 {
        self.library[i]
    }

    /// Cards in the library (one per copy).
    pub fn library_len(&self) -> usize {
        self.library.len()
    }

    /// Copies of card `idx` in the library.
    pub fn copies(&self, idx: u16) -> usize {
        self.library.iter().filter(|&&i| i == idx).count()
    }

    /// This deck with one library entry repointed per swap (see `Variant`). A card coming
    /// in that the deck already has shares that card's index, so the legend rule and
    /// "another copy" checks see them as the same card.
    pub fn with_swaps(&self, swaps: &[(u16, SimCard)]) -> Prepared {
        let mut out = Prepared {
            cards: self.cards.clone(),
            library: self.library.clone(),
            commanders: self.commanders.clone(),
            ai_flags: self.ai_flags,
            ai_profile: self.ai_profile,
        };
        let cmd: Vec<u16> = self.commanders.iter().map(|c| c.0).collect();
        let mut moved = vec![false; out.library.len()];
        for (from, card) in swaps {
            let Some(slot) = (0..out.library.len()).find(|&k| !moved[k] && out.library[k] == *from)
            else {
                debug_assert!(false, "swap out of a card the deck doesn't have");
                continue;
            };
            let existing = (0..out.cards.len())
                .find(|&i| !cmd.contains(&(i as u16)) && out.cards[i].name == card.name);
            let to = match existing {
                Some(i) => i as u16,
                None => {
                    out.cards.push(card.clone());
                    (out.cards.len() - 1) as u16
                }
            };
            out.library[slot] = to;
            moved[slot] = true;
        }
        out
    }
}

/// A well-mixed 64-bit value from `x` (splitmix64), so neighbouring game numbers get
/// unrelated seeds.
pub(crate) fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^ (x >> 31)
}

/// Plays game number `g` once with each of `decks` in our seat: the same opponents, seat
/// and game seed for all of them. Returns whether each deck won.
fn one_game(
    g: u32,
    decks: &[&Prepared],
    gauntlet: &[Prepared],
    rules: &Rules,
    seed: u64,
) -> Vec<bool> {
    let seats = rules.players.clamp(2, 4) as usize;
    let mut rng = Rng::new(mix(seed ^ mix(g as u64)));
    let mut picks: Vec<usize> = (0..gauntlet.len()).collect();
    rng.shuffle(&mut picks);
    let opponents: Vec<&Prepared> = (1..seats)
        .map(|i| &gauntlet[picks[(i - 1) % picks.len()]])
        .collect();
    let seat = g as usize % seats;
    let game_seed = rng.next();
    let hated = archenemy_seat(&picks, seats, seat, rules.focus_opp);
    decks
        .iter()
        .map(|&d| {
            let mut table = opponents.clone();
            table.insert(seat, d);
            let mut game = Game::new(&table, rules, Rng::new(game_seed));
            if let (Some(h), true) = (hated, rules.focus_us > 1.0) {
                game.ext.hated = Some((h, rules.focus_us));
            }
            play(&mut game) == seat
        })
        .collect()
}

/// The table's archenemy in a lab game: our `seat`, or with `focus_opp` = Some(k) the seat of
/// the first opponent playing gauntlet deck k (opponent i plays `picks[i % len]` and sits at
/// i, or i + 1 once past our seat); None when deck k isn't at the table.
fn archenemy_seat(
    picks: &[usize],
    seats: usize,
    seat: usize,
    focus_opp: Option<usize>,
) -> Option<usize> {
    match focus_opp {
        None => Some(seat),
        Some(k) => (0..seats - 1)
            .find(|&i| picks[i % picks.len()] == k)
            .map(|i| if i < seat { i } else { i + 1 }),
    }
}

#[cfg(test)]
mod archenemy_tests {
    use super::archenemy_seat;

    #[test]
    fn archenemy_is_our_seat_or_the_named_opponents() {
        // Four seats, we sit at 2; opponents 0, 1, 2 play gauntlet decks 2, 0, 1.
        let picks = [2, 0, 1];
        assert_eq!(archenemy_seat(&picks, 4, 2, None), Some(2));
        // Deck 0 is opponent 1 (seat 1, before ours); deck 1 is opponent 2 (seat 3).
        assert_eq!(archenemy_seat(&picks, 4, 2, Some(0)), Some(1));
        assert_eq!(archenemy_seat(&picks, 4, 2, Some(1)), Some(3));
        assert_eq!(archenemy_seat(&picks, 4, 2, Some(2)), Some(0));
        // A deck not at the table: no archenemy.
        assert_eq!(archenemy_seat(&picks, 3, 0, Some(1)), None);
        // We sit first: every opponent moves up one seat.
        assert_eq!(archenemy_seat(&picks, 4, 0, Some(2)), Some(1));
    }
}

fn threads() -> usize {
    crate::par::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
}

/// Plays `games` numbered games with every deck in `decks` (each deck in our seat, the
/// rest of the table from `gauntlet`). `done` counts deck-games played; setting `cancel`
/// stops early (the outcomes are then incomplete - check `cancel` before using them).
pub fn play_all(
    decks: &[&Prepared],
    gauntlet: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
) -> Outcomes {
    play_all_threads(decks, gauntlet, rules, games, seed, done, cancel, threads())
}

/// `play_all` on a given number of threads (the outcomes don't depend on it).
#[allow(clippy::too_many_arguments)]
pub fn play_all_threads(
    decks: &[&Prepared],
    gauntlet: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    done: &AtomicUsize,
    cancel: &AtomicBool,
    threads: usize,
) -> Outcomes {
    let mut wins = vec![vec![false; games as usize]; decks.len()];
    if gauntlet.is_empty() || decks.is_empty() || games == 0 {
        return Outcomes {
            games: if gauntlet.is_empty() { 0 } else { games },
            wins,
        };
    }
    if let Some(o) = farm::intercept(decks.len(), games, done, cancel, |g| {
        one_game(g, decks, gauntlet, rules, seed)
    }) {
        return o;
    }
    let next = AtomicUsize::new(0);
    let results = std::sync::Mutex::new(Vec::with_capacity(games as usize));
    crate::par::scope(|scope| {
        for _ in 0..threads.clamp(1, games as usize) {
            scope.spawn(|| {
                let mut mine = Vec::new();
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }
                    let g = next.fetch_add(1, Ordering::Relaxed);
                    if g >= games as usize {
                        break;
                    }
                    mine.push((g, one_game(g as u32, decks, gauntlet, rules, seed)));
                    done.fetch_add(decks.len(), Ordering::Relaxed);
                    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
                    crate::webjobs::tick();
                }
                results.lock().unwrap().extend(mine);
            });
        }
    });
    for (g, w) in results.into_inner().unwrap() {
        for (d, won) in w.into_iter().enumerate() {
            wins[d][g] = won;
        }
    }
    if !cancel.load(Ordering::Relaxed) {
        log_games(decks, gauntlet, seed, games, &wins);
    }
    Outcomes { games, wins }
}

/// Splitting one long job's games across processes that share no memory (the web
/// build's workers). Every process runs the whole job, replaying the `play_all` calls
/// already measured (`memo`, in call order). At the first call not measured yet, each
/// plays only its own games (`slice`, `slice + slices`, ...), keeps them as a `Part`, and
/// stops the job (sets its cancel flag). The parts merged (`merge`) are that call's
/// outcomes; with them added to `memo` the job runs again, until it finishes. Games
/// depend only on their number, so the result is the same as one process playing all of
/// them. Off (no effect) unless a job runs inside `farm::run`.
pub mod farm {
    use super::Outcomes;
    use std::any::Any;
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    /// One process's games of the first unmeasured call: `(game, won per deck)`.
    #[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
    pub struct Part {
        pub decks: usize,
        pub games: u32,
        pub wins: Vec<(u32, Vec<bool>)>,
    }

    struct Farm {
        memo: Vec<Outcomes>,
        slice: usize,
        slices: usize,
        calls: usize,
        /// `cached` calls made so far in this replay.
        cached: usize,
        part: Option<Part>,
    }

    /// Values `cached` kept for one job (by its id), in the order the job asked for them.
    #[derive(Default)]
    struct Cache {
        job: u64,
        items: Vec<Box<dyn Any>>,
    }

    thread_local! {
        static FARM: RefCell<Option<Farm>> = const { RefCell::new(None) };
        static CACHE: RefCell<Option<Cache>> = const { RefCell::new(None) };
    }

    /// Runs `job` with this process playing slice `slice` of `slices` past `memo`.
    /// Returns the job's answer and, if it stopped at an unmeasured call, this slice's part.
    /// `id` names the job: values it kept with `cached` on an earlier run in this process
    /// are reused only by a run with the same id (any slice), and a new id drops them.
    pub fn run<R>(id: u64, memo: Vec<Outcomes>, slice: usize, slices: usize, job: impl FnOnce() -> R) -> (R, Option<Part>) {
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.as_ref().is_none_or(|c| c.job != id) {
                *c = Some(Cache { job: id, items: Vec::new() });
            }
        });
        FARM.with(|f| {
            *f.borrow_mut() = Some(Farm { memo, slice, slices: slices.max(1), calls: 0, cached: 0, part: None })
        });
        let r = job();
        let part = FARM.with(|f| f.borrow_mut().take()).and_then(|f| f.part);
        (r, part)
    }

    /// A slow step of a farmed job that plays no games (such as building candidate decks)
    /// worked out once per process instead of on every replay: the job's `k`-th `cached`
    /// call gets the value its `k`-th call computed on an earlier run with the same id.
    /// Every replay takes the same path up to its first unmeasured call, so that is the
    /// same value. Values are kept only from that path (not while the job winds down after
    /// it), and only from a step that made no `play_all` call. Outside `run`, just `make()`.
    pub fn cached<T: Clone + 'static>(make: impl FnOnce() -> T) -> T {
        // (index, calls so far) on the replayed path, or None.
        let at = FARM.with(|f| {
            let mut f = f.borrow_mut();
            let f = f.as_mut()?;
            if f.part.is_some() {
                return None;
            }
            let k = f.cached;
            f.cached += 1;
            Some((k, f.calls))
        });
        let Some((k, calls)) = at else { return make() };
        let hit = CACHE.with(|c| {
            c.borrow()
                .as_ref()
                .and_then(|c| c.items.get(k))
                .and_then(|v| v.downcast_ref::<T>())
                .cloned()
        });
        if let Some(v) = hit {
            return v;
        }
        let v = make();
        let clean = FARM.with(|f| f.borrow().as_ref().is_some_and(|f| f.part.is_none() && f.calls == calls));
        if clean {
            CACHE.with(|c| {
                if let Some(c) = c.borrow_mut().as_mut()
                    && c.items.len() == k
                {
                    c.items.push(Box::new(v.clone()));
                }
            });
        }
        v
    }

    /// Called by `play_all` (after its empty-input checks): None outside `run`.
    pub(super) fn intercept(
        decks: usize,
        games: u32,
        done: &AtomicUsize,
        cancel: &AtomicBool,
        mut play: impl FnMut(u32) -> Vec<bool>,
    ) -> Option<Outcomes> {
        let (k, slice, slices, memo) = FARM.with(|f| {
            let mut f = f.borrow_mut();
            let f = f.as_mut()?;
            // Once a part is taken the job is only winding down.
            if f.part.is_some() {
                return Some((usize::MAX, 0, 1, None));
            }
            let k = f.calls;
            f.calls += 1;
            Some((k, f.slice, f.slices, f.memo.get(k).cloned()))
        })?;
        if k == usize::MAX {
            cancel.store(true, Ordering::Relaxed);
            return Some(Outcomes { games, wins: vec![vec![false; games as usize]; decks] });
        }
        if let Some(o) = memo {
            // A replay that doesn't match the memo is a bug: stop (in a worker the page then
            // retries the slice once and fails the phase) rather than use wrong outcomes.
            assert!(o.games == games && o.wins.len() == decks, "farm replay diverged");
            done.fetch_add(decks * games as usize, Ordering::Relaxed);
            return Some(o);
        }
        let mut wins = Vec::new();
        for g in (slice as u32..games).step_by(slices) {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            wins.push((g, play(g)));
            // Every slice plays at about the same pace: count the games of all of them.
            done.fetch_add(decks * slices, Ordering::Relaxed);
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            crate::webjobs::tick();
        }
        let stopped = cancel.load(Ordering::Relaxed);
        cancel.store(true, Ordering::Relaxed);
        if !stopped {
            FARM.with(|f| {
                if let Some(f) = f.borrow_mut().as_mut() {
                    f.part = Some(Part { decks, games, wins });
                }
            });
        }
        Some(Outcomes { games, wins: vec![vec![false; games as usize]; decks] })
    }

    /// Runs `job` the way the web build splits it over `slices` workers, one slice after
    /// another in this process (for tests: the answer must equal `job()`'s).
    pub fn simulate<R>(slices: usize, job: impl Fn() -> R) -> R {
        static IDS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = IDS.fetch_add(1, Ordering::Relaxed);
        let mut memo = Vec::new();
        loop {
            let mut parts = Vec::new();
            let mut answer = None;
            for slice in 0..slices {
                let (r, part) = run(id, memo.clone(), slice, slices, &job);
                match part {
                    Some(p) => parts.push(p),
                    None => answer = Some(r),
                }
            }
            if let Some(r) = answer {
                assert!(parts.is_empty(), "slices disagree on whether the job finished");
                return r;
            }
            memo.push(merge(&parts).expect("parts fit together"));
        }
    }

    /// The outcomes of a call from all its slices' parts (None if they don't fit together
    /// or a game is missing).
    pub fn merge(parts: &[Part]) -> Option<Outcomes> {
        let first = parts.first()?;
        let (decks, games) = (first.decks, first.games);
        let mut wins = vec![vec![false; games as usize]; decks];
        let mut seen = vec![false; games as usize];
        for p in parts {
            if p.decks != decks || p.games != games {
                return None;
            }
            for (g, w) in &p.wins {
                let g = *g as usize;
                if g >= seen.len() || seen[g] || w.len() != decks {
                    return None;
                }
                seen[g] = true;
                for (d, &won) in w.iter().enumerate() {
                    wins[d][g] = won;
                }
            }
        }
        seen.iter().all(|&s| s).then_some(Outcomes { games, wins })
    }
}

/// With `MSH_GAMELOG=<file>`, appends one line per deck of a finished run: seed, games,
/// wins, the deck's AI flags, the opponents' commanders, the deck's cards, and the result
/// of every game as a 0/1 string (paired with the other decks of the same run by seed and
/// game number). Data for learning a deck's strength from its cards (research/
/// ML_RESEARCH.md: surrogate models); off unless set.
fn log_games(
    decks: &[&Prepared],
    gauntlet: &[Prepared],
    seed: u64,
    games: u32,
    wins: &[Vec<bool>],
) {
    let Some(path) = std::env::var_os("MSH_GAMELOG") else {
        return;
    };
    let opp: Vec<String> = gauntlet
        .iter()
        .map(|g| g.commanders_names().join("+"))
        .collect();
    let mut out = String::new();
    for (d, deck) in decks.iter().enumerate() {
        let mut counts: std::collections::BTreeMap<&str, u32> = std::collections::BTreeMap::new();
        for c in &deck.cards {
            *counts.entry(c.name.as_str()).or_default() += 1;
        }
        let cards: Vec<String> = counts.iter().map(|(n, k)| format!("{} {}", k, n)).collect();
        let w = &wins[d];
        let results: String = w.iter().map(|&x| if x { '1' } else { '0' }).collect();
        out += &format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            seed,
            games,
            w.iter().filter(|&&x| x).count(),
            deck.ai_flags,
            opp.join(";"),
            cards.join(";"),
            results
        );
    }
    let _ = crate::vfs::append(&path, out.as_bytes());
}

/// Measures each variant of `base` against it, every one on the same `games` games
/// (`seed` fixes them). `progress` counts deck-games played.
pub fn paired(
    base: &Prepared,
    variants: &[Variant],
    gauntlet: &[Prepared],
    rules: &Rules,
    games: u32,
    seed: u64,
    progress: &AtomicUsize,
) -> Vec<Measure> {
    let built: Vec<Prepared> = variants.iter().map(|v| base.with_swaps(&v.swaps)).collect();
    let mut decks: Vec<&Prepared> = vec![base];
    decks.extend(built.iter());
    let out = play_all(
        &decks,
        gauntlet,
        rules,
        games,
        seed,
        progress,
        &AtomicBool::new(false),
    );
    (1..decks.len()).map(|v| out.diff(v, 0)).collect()
}
