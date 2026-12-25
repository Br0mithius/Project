//! Deep optimise's search: one-card swaps against the deck, the games going to the cards still
//! in contention.
//!
//! The design it replaces (`interact`) measured hundreds of random six-swap variants of the deck,
//! each on the same number of games, over the 36 bench cards the builder scores best. Two things
//! changed that sum. A paired game in which the swapped slot is never seen needn't be played
//! (`playtest::lab`), so a one-card swap costs about 0.4 of a game and a six-card one 0.95: per
//! minute one-card swaps now say about 1.5 times as much about each card. And the shipped card
//! values predict only weakly which swaps win against the players' real decks, so a bench of 36
//! leaves strong cards out.
//!
//! 1. **Belief**: every card has a worth (win-rate points in this deck), jointly Gaussian. It
//!    starts at the builder's score, shrunk (`PRIOR_SLOPE`) and wide (`PRIOR_SD`), with one more
//!    unknown for how the whole bench compares with the deck.
//! 2. **Batch** (Thompson sampling): each arm draws one set of worths from the belief, makes the
//!    best deck for that draw, and plays one of its swaps. Cards that could still belong in the
//!    best deck get the games; clear misses stop getting any. The belief is updated exactly
//!    (a linear model with Gaussian noise).
//! 3. **Move**: after each stage the best swaps are made together and checked on fresh games, in
//!    several sizes: the first cloud run showed the sum of eight one-card gains to be about 4
//!    points too high, that of two to four about right. The next stage plays around the new deck, and what was learned around the old one counts
//!    a little less (`CARRY`), since a card's worth depends on the deck.
//! 4. **Confirm**: the result against the starting deck on games no stage has seen, recommended
//!    only at two standard errors.
use crate::analysis::Rng;
use crate::card::ColorSet;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use crate::lab::Progress;
use crate::optimize::{Gain, Opponents, OptReport, Step, compare, compare_shared};
use crate::playtest::lab::Measure;

/// How the search is sized.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Plan {
    /// Deck-games for the one-card swaps, over all stages (a game that needn't be played counts).
    pub games: usize,
    pub stages: usize,
    /// Swaps per batch, all on the same games.
    pub arms: usize,
    /// Games per swap in a batch, table and league together.
    pub batch: u32,
    /// Most spells one stage may swap.
    pub swaps: usize,
    /// Most bench spells in the race.
    pub bench: usize,
    /// Games the two best versions of each stage's proposal are checked on (all of them play
    /// half as many first).
    pub check_games: u32,
    /// Games for the final check against the starting deck (table and league each).
    pub confirm_games: u32,
    pub seed: u64,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            games: 450_000,
            stages: 5,
            arms: 48,
            batch: 200,
            swaps: 8,
            bench: 200,
            check_games: 6000,
            confirm_games: 6000,
            seed: 0x7ACE_0001,
        }
    }
}

impl Plan {
    /// The phone and low-memory plan of the web app: about a quarter of the full plan's games.
    pub fn small() -> Plan {
        Plan {
            games: 120_000,
            stages: 3,
            check_games: 3000,
            confirm_games: 4000,
            ..Plan::default()
        }
    }

    /// A sized-down plan for checks, from "games,check,confirm".
    pub fn sized(spec: &str) -> Option<Plan> {
        let v: Vec<u32> = spec
            .split(',')
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        let &[games, check_games, confirm_games] = v.as_slice() else {
            return None;
        };
        Some(Plan {
            games: games as usize,
            check_games,
            confirm_games,
            ..Plan::default()
        })
    }
}

/// Points of true worth per point of the builder's score.
const PRIOR_SLOPE: f64 = 0.3;
/// How far a card's worth may be from its shrunk score, in win-rate points. (106 swaps in
/// Thanos's list, 23 Dec: true SD 0.4 to 0.9 depending on the opponents. At 0.9 the first
/// stage expected +13 of swaps that measured +5.)
const PRIOR_SD: f64 = 0.5;
/// The same for the whole bench against the whole deck.
const BENCH_SD: f64 = 0.5;
/// Scores are trusted this far either way (an unmeasured card's is a guess).
const SCORE_CAP: f64 = 3.0;
/// The noise of one paired game of a one-card swap, in points (measured 23 Dec: 25.7), until
/// the race has measured its own.
const GAME_SD: f64 = 26.0;
/// How much of what was learned still counts after the deck changes.
const CARRY: f64 = 0.7;
/// Most lands one stage may swap.
const LAND_SWAPS: usize = 3;

/// A card in the race.
#[derive(Debug, Clone)]
struct Entry {
    name: String,
    /// Lands swap only for lands, so the land count never moves.
    land: bool,
    /// The plan's groups it counts in (`cohesion::plan_groups`).
    groups: u32,
}

/// Does the deck with `out` taken out and `add` put in still have enough of each of the plan's
/// groups (`cohesion::keeps_plan`)? If so, `counts` are brought up to date.
fn swap_groups(counts: &mut [(u32, u32)], out: &Entry, add: &Entry) -> bool {
    let after = |g: usize, have: u32| have + (add.groups >> g & 1) - (out.groups >> g & 1);
    let ok = counts
        .iter()
        .enumerate()
        .all(|(g, &(have, min))| after(g, have) >= min);
    if ok {
        for (g, c) in counts.iter_mut().enumerate() {
            c.0 = after(g, c.0);
        }
    }
    ok
}

/// The joint belief about every card's worth: a Gaussian kept as its precision matrix.
struct Belief {
    n: usize,
    /// Row by row; symmetric.
    precision: Vec<f64>,
    /// Precision times mean.
    shift: Vec<f64>,
    prior: (Vec<f64>, Vec<f64>),
}

/// One draw's or the mean's view of the belief, solved once per batch.
struct Solved {
    /// Lower Cholesky factor of the precision matrix.
    factor: Vec<f64>,
    mean: Vec<f64>,
}

impl Belief {
    /// Independent worths around `mean`, but for one shared unknown on the cards of `bench`.
    fn new(mean: &[f64], bench: &[bool]) -> Belief {
        let n = mean.len();
        let d = 1.0 / (PRIOR_SD * PRIOR_SD);
        let k = bench.iter().filter(|&&b| b).count() as f64;
        // (Sherman-Morrison: the inverse of PRIOR_SD^2 I + BENCH_SD^2 b b'.)
        let c = d * d / (1.0 / (BENCH_SD * BENCH_SD) + k * d);
        let mut precision = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..n {
                let both = if bench[i] && bench[j] { c } else { 0.0 };
                precision[i * n + j] = if i == j { d } else { 0.0 } - both;
            }
        }
        let shift = (0..n)
            .map(|i| (0..n).map(|j| precision[i * n + j] * mean[j]).sum())
            .collect::<Vec<f64>>();
        Belief {
            n,
            prior: (precision.clone(), shift.clone()),
            precision,
            shift,
        }
    }

    /// A measured gain: the worths of the cards put in less those of the cards taken out.
    fn learn(&mut self, swaps: &[(usize, usize)], gain: f64, variance: f64) {
        let mut z: Vec<(usize, f64)> = Vec::with_capacity(2 * swaps.len());
        for &(out, add) in swaps {
            z.push((out, -1.0));
            z.push((add, 1.0));
        }
        for &(i, a) in &z {
            for &(j, b) in &z {
                self.precision[i * self.n + j] += a * b / variance;
            }
            self.shift[i] += a * gain / variance;
        }
    }

    /// Everything learned counts `keep` times as much from now on.
    fn fade(&mut self, keep: f64) {
        let old = |now: &mut Vec<f64>, prior: &[f64]| {
            for (x, p) in now.iter_mut().zip(prior) {
                *x = p + keep * (*x - p);
            }
        };
        old(&mut self.precision, &self.prior.0);
        old(&mut self.shift, &self.prior.1);
    }

    fn solve(&self) -> Solved {
        let n = self.n;
        let mut l = vec![0.0; n * n];
        for i in 0..n {
            for j in 0..=i {
                let (a, b) = (&l[i * n..i * n + j], &l[j * n..j * n + j]);
                let s =
                    self.precision[i * n + j] - a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
                l[i * n + j] = if i == j {
                    s.max(1e-12).sqrt()
                } else {
                    s / l[j * n + j]
                };
            }
        }
        let mut y = vec![0.0; n];
        for i in 0..n {
            let s: f64 = (0..i).map(|k| l[i * n + k] * y[k]).sum();
            y[i] = (self.shift[i] - s) / l[i * n + i];
        }
        let mean = back(&l, n, y);
        Solved { factor: l, mean }
    }
}

/// Solves L' x = y.
fn back(l: &[f64], n: usize, mut y: Vec<f64>) -> Vec<f64> {
    for i in (0..n).rev() {
        y[i] /= l[i * n + i];
        let x = y[i];
        for k in 0..i {
            y[k] -= l[i * n + k] * x;
        }
    }
    y
}

impl Solved {
    /// One draw of every card's worth.
    fn draw(&self, rng: &mut Rng) -> Vec<f64> {
        let n = self.mean.len();
        let noise = back(&self.factor, n, (0..n).map(|_| normal(rng)).collect());
        noise.iter().zip(&self.mean).map(|(e, m)| e + m).collect()
    }
}

/// A draw from about the standard normal (twelve uniforms: no library function whose last bit
/// differs between the desktop and the browser).
fn normal(rng: &mut Rng) -> f64 {
    (0..12)
        .map(|_| (rng.next() >> 11) as f64 / (1u64 << 53) as f64)
        .sum::<f64>()
        - 6.0
}

/// Which cards can leave `deck` and which can come in, by index.
struct Moves {
    out: [Vec<usize>; 2],
    add: [Vec<usize>; 2],
}

fn moves(entries: &[Entry], deck: &Deck, db: &CardDb, coll: &Collection, rules: &Rules) -> Moves {
    let mut m = Moves {
        out: Default::default(),
        add: Default::default(),
    };
    for (i, e) in entries.iter().enumerate() {
        let Some(c) = db.get(&e.name) else { continue };
        let class = e.land as usize;
        if deck.count_of(&e.name) > 0 && !rules.keeps(&e.name) {
            m.out[class].push(i);
        }
        let room = rules.max_copies == 0 || c.is_basic() || deck.used(&e.name) < rules.max_copies;
        if room && crate::analysis::available(c, deck, coll, rules) > 0 {
            m.add[class].push(i);
        }
    }
    m
}

/// The swaps that make the best deck if `worth` were true: the weakest cards out for the
/// strongest in, while that gains and the deck keeps its plan. At most `limit` of each class.
fn best_swaps(
    worth: &[f64],
    moves: &Moves,
    entries: &[Entry],
    mut plan: Vec<(u32, u32)>,
    limit: [usize; 2],
) -> Vec<(usize, usize)> {
    let mut made = Vec::new();
    let order = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
    for class in 0..2 {
        let mut out = moves.out[class].clone();
        out.sort_by(|&a, &b| order(worth[a], worth[b]).then(a.cmp(&b)));
        let mut add = moves.add[class].clone();
        add.sort_by(|&a, &b| order(worth[b], worth[a]).then(a.cmp(&b)));
        let mut n = 0;
        for o in out {
            if n >= limit[class] {
                break;
            }
            // The best card still outside that the plan lets in for this one.
            let found = add
                .iter()
                .take_while(|&&a| worth[a] > worth[o])
                .position(|&a| a != o && swap_groups(&mut plan, &entries[o], &entries[a]));
            if let Some(k) = found {
                made.push((o, add.remove(k)));
                n += 1;
            }
        }
    }
    made
}

/// The versions of a stage's proposal that are checked: all its spells, half of them and a
/// quarter, best swaps first (so each keeps the plan: `best_swaps` checks it swap by swap),
/// half of them with the lands, a quarter with one land, and the lands alone.
fn bundles(made: &[(usize, usize)], entries: &[Entry]) -> Vec<Vec<(usize, usize)>> {
    let (lands, spells): (Vec<_>, Vec<_>) = made.iter().partition(|s| entries[s.0].land);
    let n = spells.len();
    let some = |spell: usize, land: usize| {
        let land = &lands[..land.min(lands.len())];
        [&spells[..spell], land].concat()
    };
    let mut sets: Vec<Vec<(usize, usize)>> = Vec::new();
    for set in [
        some(n, 0),
        some(n.div_ceil(2), 0),
        some(n.div_ceil(4), 0),
        some(n.div_ceil(2), LAND_SWAPS),
        some(n.div_ceil(4), 1),
        some(0, LAND_SWAPS),
    ] {
        if !set.is_empty() && !sets.contains(&set) {
            sets.push(set);
        }
    }
    sets
}

/// `deck` with `swaps` made.
fn swapped(deck: &Deck, entries: &[Entry], swaps: &[(usize, usize)]) -> Deck {
    let mut d = deck.clone();
    for &(o, a) in swaps {
        d.remove(&entries[o].name, 1);
        d.add(&entries[a].name, 1);
    }
    d
}

/// The cards in the race with the builder's score of each (win-rate points), and which of them
/// start outside the deck.
fn field(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    bench: usize,
) -> (Vec<Entry>, Vec<f64>, Vec<bool>) {
    let points = |c: &crate::card::Card, d: &Deck| {
        let s = crate::analysis::score_card(c, d, db, rules).0;
        (((s - crate::analysis::SIM_BASE) / crate::analysis::SIM_SCALE) as f64)
            .clamp(-SCORE_CAP, SCORE_CAP)
    };
    let (mut entries, mut score, mut outside) = (Vec::new(), Vec::new(), Vec::new());
    for name in deck.cards.keys() {
        let Some(c) = db.get(name) else { continue };
        // (A landcycler counts as a land but sits in a spell's slot: it stays.)
        if !c.is_land() && crate::mana::is_land_equivalent(c) {
            continue;
        }
        let mut without = deck.clone();
        without.remove(name, 1);
        score.push(if c.is_land() {
            0.0
        } else {
            points(c, &without)
        });
        outside.push(false);
        entries.push(Entry {
            name: name.clone(),
            land: c.is_land(),
            groups: crate::cohesion::plan_groups(c),
        });
    }
    let commander = deck.commander.as_deref();
    let cohesive = commander
        .and_then(|c| db.get(c))
        .is_some_and(crate::analysis::cohesive_plan);
    let spells = crate::analysis::suggestions(deck, db, coll, rules)
        .into_iter()
        .filter(|s| !cohesive || !crate::cohesion::is_filler_for(s.card, db, commander))
        .filter(|s| !crate::mana::is_land_equivalent(s.card))
        .take(bench)
        .map(|s| s.card);
    let id = deck.identity(db).unwrap_or(ColorSet(0b11111));
    let lands = db.cards.iter().filter(|c| {
        c.is_land()
            && (!rules.enforce_color_identity || c.identity().is_subset_of(id))
            && crate::analysis::available(c, deck, coll, rules) > 0
    });
    for c in spells.chain(lands) {
        if deck.count_of(&c.name) > 0 {
            continue;
        }
        score.push(if c.is_land() { 0.0 } else { points(c, deck) });
        outside.push(true);
        entries.push(Entry {
            name: c.name.clone(),
            land: c.is_land(),
            groups: crate::cohesion::plan_groups(c),
        });
    }
    (entries, score, outside)
}

fn points(g: &Gain) -> (f64, f64) {
    (g.score.gain as f64 * 100.0, g.score.stderr as f64 * 100.0)
}

/// The search from `deck` (see the top of the file). None when cancelled.
#[allow(clippy::too_many_arguments)]
pub fn optimize(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
    plan: &Plan,
    progress: &Progress,
) -> Option<OptReport> {
    use std::sync::atomic::Ordering::Relaxed;
    let t0 = web_time::Instant::now();
    let per_batch = (plan.arms + 1) * plan.batch as usize;
    let batches = (plan.games / plan.stages.max(1) / per_batch.max(1)).max(1);
    // (Six versions at half the games and two at all of them, against the deck itself.)
    let check = (7 * plan.check_games / 2 + 3 * plan.check_games) as usize;
    let confirm = 4 * plan.confirm_games as usize;
    progress.total.store(
        plan.stages * (batches * per_batch + check) + confirm,
        Relaxed,
    );

    let (entries, score, outside) = field(deck, db, coll, rules, plan.bench);
    let prior: Vec<f64> = score.iter().map(|s| PRIOR_SLOPE * s).collect();
    let mut belief = Belief::new(&prior, &outside);
    let mut rng = Rng::new(plan.seed);
    let mut cur = deck.clone();
    let (mut steps, mut notes) = (Vec::new(), Vec::new());
    // The noise of one game, from every batch so far (pooled, so a swap that happened to
    // change few games isn't taken for a precise one).
    let (mut noise, mut noise_n) = (GAME_SD * GAME_SD, 1.0);
    let mut seed = plan.seed;
    let mut fresh = || {
        seed = seed.wrapping_add(0x9E37_79B9);
        seed
    };
    for stage in 0..plan.stages {
        progress.set_stage(&format!(
            "racing single swaps, stage {} of {}",
            stage + 1,
            plan.stages
        ));
        let can = moves(&entries, &cur, db, coll, rules);
        let groups = crate::cohesion::plan_counts(&cur, db);
        for _ in 0..batches {
            let now = belief.solve();
            let mut arms: Vec<(usize, usize)> = Vec::new();
            for _ in 0..plan.arms {
                let worth = now.draw(&mut rng);
                let limit = [plan.swaps, LAND_SWAPS];
                // Not one played twice in this batch (the same games would say nothing new),
                // and only swaps that keep the plan on their own too.
                let new: Vec<_> = best_swaps(&worth, &can, &entries, groups.clone(), limit)
                    .into_iter()
                    .filter(|s| !arms.contains(s))
                    .filter(|&(o, a)| swap_groups(&mut groups.clone(), &entries[o], &entries[a]))
                    .collect();
                if !new.is_empty() {
                    arms.push(new[(rng.next() % new.len() as u64) as usize]);
                }
            }
            if arms.is_empty() {
                break;
            }
            let decks: Vec<Deck> = arms
                .iter()
                .map(|s| swapped(&cur, &entries, std::slice::from_ref(s)))
                .collect();
            let gains = compare_shared(&cur, &decks, db, opp, rules, plan.batch, fresh(), progress);
            if progress.cancelled() {
                return None;
            }
            let games = plan.batch as f64;
            let seen: f64 = gains.iter().map(|g| points(g).1.powi(2) * games).sum();
            noise = (noise * noise_n + seen) / (noise_n + gains.len() as f64);
            noise_n += gains.len() as f64;
            for (s, g) in arms.iter().zip(&gains) {
                belief.learn(&[*s], points(g).0, noise / games);
            }
        }
        // The best swaps together, on fresh games: a few of them, half, all, with and without
        // the lands, since worths measured one at a time add up less and less well.
        progress.set_stage(&format!("checking stage {} on fresh games", stage + 1));
        let mean = belief.solve().mean;
        let limit = [plan.swaps, LAND_SWAPS];
        let sets = bundles(&best_swaps(&mean, &can, &entries, groups, limit), &entries);
        let mut play = |sets: &[&Vec<(usize, usize)>], games: u32| {
            let decks: Vec<Deck> = sets.iter().map(|s| swapped(&cur, &entries, s)).collect();
            let g = compare_shared(&cur, &decks, db, opp, rules, games, fresh(), progress);
            g.iter().map(points).collect::<Vec<_>>()
        };
        let screen = match sets.len() {
            0 => continue,
            1 => vec![(0.0, f64::INFINITY)],
            _ => play(&sets.iter().collect::<Vec<_>>(), plan.check_games / 2),
        };
        if progress.cancelled() {
            return None;
        }
        // The two that did best play on; what counts is all their games together.
        let mut order: Vec<usize> = (0..sets.len()).collect();
        order.sort_by(|&a, &b| screen[b].0.total_cmp(&screen[a].0).then(a.cmp(&b)));
        let last: Vec<&Vec<_>> = order.iter().take(2).map(|&i| &sets[i]).collect();
        let again = play(&last, plan.check_games);
        if progress.cancelled() {
            return None;
        }
        let mut result = screen;
        for (&i, &(gain, se)) in order.iter().zip(&again) {
            // (A version that played every game like the deck has no error: not infinitely sure.)
            let weight = |se: f64| se.max(1e-3).powi(-2);
            let (w0, w1) = (weight(result[i].1), weight(se));
            result[i] = (
                (result[i].0 * w0 + gain * w1) / (w0 + w1),
                (w0 + w1).recip().sqrt(),
            );
        }
        for (set, &(gain, se)) in sets.iter().zip(&result) {
            belief.learn(set, gain, (se * se).max(1e-6));
        }
        let best = *order[..last.len()]
            .iter()
            .max_by(|&&a, &&b| result[a].0.total_cmp(&result[b].0).then(b.cmp(&a)))
            .expect("at least one set");
        let (made, (gain, se)) = (&sets[best], result[best]);
        let list = |f: fn(&(usize, usize)) -> usize| {
            made.iter()
                .map(|s| entries[f(s)].name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        let what = format!("out {} | in {}", list(|s| s.0), list(|s| s.1));
        let expected: f64 = made.iter().map(|&(o, a)| mean[a] - mean[o]).sum();
        let kept = gain > se;
        notes.push(format!(
            "Stage {}: {what}: expected {expected:+.2}, measured {gain:+.2} ± {se:.2}, {}",
            stage + 1,
            if kept { "kept" } else { "not kept" }
        ));
        if kept {
            // (Shown: the last games alone, which the screen didn't pick it on.)
            let k = order.iter().position(|&i| i == best).unwrap_or(0);
            steps.push(Step {
                what,
                gain: Measure {
                    gain: again[k].0 as f32 / 100.0,
                    stderr: again[k].1 as f32 / 100.0,
                    games: plan.check_games,
                },
            });
            cur = swapped(&cur, &entries, made);
            belief.fade(CARRY);
        }
    }
    let final_gain = if cur.cards != deck.cards {
        progress.set_stage("checking the result on fresh games");
        let decks = std::slice::from_ref(&cur);
        let g = compare(
            deck,
            decks,
            db,
            opp,
            rules,
            plan.confirm_games,
            fresh(),
            progress,
        )[0];
        if progress.cancelled() {
            return None;
        }
        Some(g)
    } else {
        None
    };
    let mean = belief.solve().mean;
    let can = moves(&entries, &cur, db, coll, rules);
    let mut show = |title: &str, mut v: Vec<usize>, sign: f64| {
        v.sort_by(|&a, &b| (sign * mean[a]).partial_cmp(&(sign * mean[b])).unwrap());
        let l: Vec<String> = v
            .iter()
            .take(6)
            .map(|&i| format!("{} {:+.2}", entries[i].name, mean[i]))
            .collect();
        notes.push(format!("{title}: {}", l.join("; ")));
    };
    show("Weakest cards left in", can.out[0].clone(), 1.0);
    show("Best cards left out", can.add[0].clone(), -1.0);
    progress.total.store(progress.done.load(Relaxed), Relaxed);
    // (The deck `final_gain` measured, clearly better or not: `recommended` picks which to play.)
    Some(OptReport {
        start: deck.clone(),
        best: cur,
        steps,
        final_gain,
        table_decks: opp.table.len(),
        table_weight: opp.table_weight,
        notes,
        seconds: t0.elapsed().as_secs_f32(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Planted worths behind one-card measurements: the belief finds them, its draws scatter
    /// around its mean, and what is never measured keeps its prior.
    #[test]
    fn the_belief_recovers_planted_worths() {
        let n = 30;
        let truth: Vec<f64> = (0..n).map(|i| ((i * 7) % 13) as f64 / 4.0 - 1.5).collect();
        let mut b = Belief::new(&vec![0.0; n], &(0..n).map(|i| i >= 10).collect::<Vec<_>>());
        let mut rng = Rng::new(3);
        for k in 0..3000 {
            let (o, a) = (k % 10, 10 + (k * 11) % (n - 11));
            let y = truth[a] - truth[o] + normal(&mut rng);
            b.learn(&[(o, a)], y, 1.0);
        }
        let s = b.solve();
        for (o, a) in [(0, 10), (3, 20), (9, 28)] {
            let (got, want) = (s.mean[a] - s.mean[o], truth[a] - truth[o]);
            assert!((got - want).abs() < 0.35, "{o} {a}: {got} for {want}");
        }
        let draws: Vec<Vec<f64>> = (0..400).map(|_| s.draw(&mut rng)).collect();
        let spread = |i: usize, j: usize| {
            let d: Vec<f64> = draws.iter().map(|d| d[i] - d[j]).collect();
            let m = d.iter().sum::<f64>() / 400.0;
            (d.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 400.0).sqrt()
        };
        assert!(spread(0, 10) < 0.3, "measured: {}", spread(0, 10));
        assert!(spread(0, 29) > 0.45, "never measured: {}", spread(0, 29));
    }

    /// The web build splits the games over its workers (`lab::farm`): the same report as from
    /// one process. The race keeps the deck's size, its land count and the player's keep list.
    #[test]
    fn a_race_split_over_workers_gives_the_same_report() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = CardDb::load(&dir.join("cards.json")).unwrap();
        let mut rules = Rules::default();
        let all = Collection::new(
            std::path::PathBuf::new(),
            db.cards.iter().map(|c| (c.name.clone(), 1)).collect(),
        );
        let cmds: Vec<_> = db.cards.iter().filter(|c| c.can_be_commander()).collect();
        let build = |k: usize| crate::analysis::autobuild(cmds[k], &db, &all, &rules, None, None).0;
        let deck = build(0);
        let league = (1..4)
            .map(|k| crate::playtest::Prepared::new(&build(k), &db))
            .collect();
        let opp = Opponents {
            table: Vec::new(),
            league,
            table_weight: crate::optimize::DEFAULT_TABLE_WEIGHT,
        };
        let kept = deck
            .cards
            .keys()
            .find(|n| db.get(n).is_some_and(|c| !c.is_land()))
            .unwrap();
        rules.keep.push(kept.clone());
        let plan = Plan {
            games: 4000,
            stages: 2,
            arms: 12,
            batch: 40,
            bench: 30,
            check_games: 200,
            confirm_games: 200,
            ..Plan::default()
        };
        let lands = |d: &Deck| crate::mana::land_equivalents(d, &db);
        let go = || {
            let mut r = optimize(&deck, &db, &all, &rules, &opp, &plan, &Progress::new());
            if let Some(r) = r.as_mut() {
                // The report shows the deck it measured, also when that isn't clearly better.
                assert_eq!(r.final_gain.is_some(), r.best.cards != deck.cards);
                assert_eq!(r.best.main_count(), deck.main_count());
                assert_eq!(lands(&r.best), lands(&deck));
                assert_eq!(r.best.count_of(kept), 1);
                r.seconds = 0.0;
            }
            format!("{:?}", r)
        };
        let one = go();
        assert!(one.starts_with("Some"), "{one}");
        assert_eq!(crate::playtest::lab::farm::simulate(3, go), one);
    }

    /// The swaps for a given set of worths: the weakest out for the strongest in, lands only for
    /// lands, nothing that doesn't gain.
    #[test]
    fn the_best_swaps_pair_weakest_with_strongest() {
        let names = ["a", "b", "c", "x", "y", "Plains", "Forest"];
        let entries: Vec<Entry> = names
            .iter()
            .map(|n| Entry {
                name: n.to_string(),
                land: n.len() > 1,
                groups: (*n == "c") as u32,
            })
            .collect();
        let mut deck = Deck::default();
        for n in ["a", "b", "c", "Plains"] {
            deck.add(n, 1);
        }
        let moves = Moves {
            out: [vec![0, 1, 2], vec![5]],
            add: [vec![3, 4], vec![5, 6]],
        };
        let worth = [1.0, -1.0, 0.0, 0.5, 2.0, 0.0, 0.3];
        let made = best_swaps(&worth, &moves, &entries, vec![(1, 0)], [5, 2]);
        assert_eq!(made, [(1, 4), (2, 3), (5, 6)]);
        let d = swapped(&deck, &entries, &made);
        assert_eq!(
            d.cards.keys().collect::<Vec<_>>(),
            ["Forest", "a", "x", "y"]
        );
        let one = best_swaps(&worth, &moves, &entries, vec![(1, 0)], [1, 0]);
        assert_eq!(one, [(1, 4)]);
        // The plan needs c, and nothing outside does its job.
        let made = best_swaps(&worth, &moves, &entries, vec![(1, 1)], [5, 2]);
        assert_eq!(made, [(1, 4), (5, 6)]);
    }

    /// The cards on the keep list never leave, and a card the deck holds can't come in twice.
    #[test]
    fn kept_cards_never_leave() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let db = CardDb::load(&dir.join("data/cards.json")).unwrap();
        let mut rules = Rules::default();
        rules.max_copies = 1;
        let names: Vec<String> = db
            .cards
            .iter()
            .filter(|c| !c.is_land())
            .take(4)
            .map(|c| c.name.clone())
            .collect();
        let pool = Collection::new(
            std::path::PathBuf::new(),
            names.iter().map(|n| (n.clone(), 2)).collect(),
        );
        let entries: Vec<Entry> = names
            .iter()
            .map(|n| Entry {
                name: n.clone(),
                land: false,
                groups: 0,
            })
            .collect();
        let mut deck = Deck::default();
        for n in &names[..3] {
            deck.add(n, 1);
        }
        let m = moves(&entries, &deck, &db, &pool, &rules);
        assert_eq!((m.out, m.add), ([vec![0, 1, 2], vec![]], [vec![3], vec![]]));
        rules.keep.push(names[1].clone());
        let m = moves(&entries, &deck, &db, &pool, &rules);
        assert_eq!(m.out, [vec![0, 2], vec![]]);
    }

    /// The whole bench may be better or worse than thought: measuring one bench card moves the
    /// others the same way, and the deck's cards not at all beyond the swapped one.
    #[test]
    fn a_bench_card_speaks_for_the_bench() {
        let mut b = Belief::new(&[0.0; 5], &[false, false, true, true, true]);
        b.learn(&[(0, 2)], 2.0, 0.1);
        let m = b.solve().mean;
        assert!(m[2] > m[3] && m[3] > 0.1, "{m:?}");
        assert!((m[3] - m[4]).abs() < 1e-9 && m[1].abs() < 1e-9, "{m:?}");
        assert!(m[0] < -0.1, "{m:?}");
    }

    /// A stage's proposal is checked in several sizes, best swaps first, each size once.
    #[test]
    fn a_proposal_is_checked_in_several_sizes() {
        let entries: Vec<Entry> = (0..20)
            .map(|i| Entry {
                name: i.to_string(),
                land: i >= 16,
                groups: 0,
            })
            .collect();
        let spells: Vec<(usize, usize)> = (0..8).map(|i| (i, i + 8)).collect();
        let lands = [(16, 17), (18, 19)];
        let made = [&spells[..], &lands].concat();
        let sizes: Vec<(usize, usize)> = bundles(&made, &entries)
            .iter()
            .map(|b| {
                let l = b.iter().filter(|s| s.0 >= 16).count();
                assert_eq!(b[..b.len() - l], spells[..b.len() - l]);
                (b.len() - l, l)
            })
            .collect();
        assert_eq!(sizes, [(8, 0), (4, 0), (2, 0), (4, 2), (2, 1), (0, 2)]);
        assert_eq!(bundles(&spells[..1], &entries), [vec![(0, 8)]]);
        assert_eq!(
            bundles(&lands, &entries),
            [vec![(16, 17), (18, 19)], vec![(16, 17)]]
        );
        assert!(bundles(&[], &entries).is_empty());
    }

    /// The race's running count of the plan's groups says what `keeps_plan` says.
    #[test]
    fn group_counts_agree_with_keeps_plan() {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let db = CardDb::load(&dir.join("data/cards.json")).unwrap();
        let entry = |c: &crate::card::Card| Entry {
            name: c.name.clone(),
            land: false,
            groups: crate::cohesion::plan_groups(c),
        };
        // Every spell of the pool in turn for one of the deck's, from a deck of locks and ramp.
        let spells: Vec<Entry> = db
            .cards
            .iter()
            .filter(|c| !c.is_land())
            .map(entry)
            .collect();
        let mut deck = Deck::default();
        for e in spells.iter().filter(|e| e.groups != 0).take(30) {
            deck.add(&e.name, 1);
        }
        let mut counts = crate::cohesion::plan_counts(&deck, &db);
        let mut d = deck.clone();
        let (mut yes, mut no) = (0, 0);
        for (k, a) in spells.iter().enumerate().step_by(7) {
            if d.count_of(&a.name) > 0 {
                continue;
            }
            let o = d.cards.keys().nth(k % d.cards.len()).unwrap().clone();
            let o = entry(db.get(&o).unwrap());
            let mut t = d.clone();
            t.remove(&o.name, 1);
            t.add(&a.name, 1);
            let ok = crate::cohesion::keeps_plan(&deck, &t, &db);
            assert_eq!(
                swap_groups(&mut counts, &o, a),
                ok,
                "{} for {}",
                a.name,
                o.name
            );
            if ok {
                d = t;
                yes += 1;
            } else {
                no += 1;
            }
        }
        assert!(yes > 5 && no > 5, "{yes} {no}");
    }

    #[test]
    fn fading_goes_back_to_the_prior() {
        let mut b = Belief::new(&[0.5, -0.5], &[false, true]);
        let before = b.solve().mean;
        b.learn(&[(0, 1)], 3.0, 0.1);
        assert!(b.solve().mean[1] > b.solve().mean[0]);
        b.fade(0.0);
        for (x, y) in b.solve().mean.iter().zip(before) {
            assert!((x - y).abs() < 1e-9);
        }
    }
}
