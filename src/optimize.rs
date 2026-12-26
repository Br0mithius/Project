//! The deck optimiser and the claim tester: searches for the strongest deck by playtests,
//! against the decks you will actually meet (your next table, with their trade picks) as
//! well as the simulated league.
//!
//! Single runs are lucky: the best of several candidates always looks better than it is
//! (the winner's curse). So every choice is made on one set of games and judged again on
//! fresh games before it is reported, and the final deck is compared with the starting
//! deck on games no stage has seen.
//!
//! * `optimize`: whole-deck candidates first (the current deck, the auto-builds - default,
//!   singleton, and every archetype the commander fits), raced on paired games; then the
//!   playtest lab's swap search, round after round, until no change holds up on fresh
//!   games; then the final check against the starting deck.
//! * `test_claims`: every affordable card you could claim (the Public Pool or a pasted
//!   list), played in your deck in place of its weakest spells, ranked by measured gain;
//!   the best are measured again on fresh games, with the VP each costs.

use crate::archetypes;
use crate::card::Card;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use crate::lab::{Effort, Progress, explore_with};
use crate::playtest::Prepared;
use crate::playtest::compile::compile;
use crate::playtest::lab::{Measure, play_all};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

/// The table's default share of the score; the rest is the peer field (decks about as
/// strong as the user's). The stand-ins for real opponents are guesses built around their
/// commanders and trade picks, and even tuned by this optimiser they stay well below a
/// tuned deck (it won about 49% of four-player games against them, 35% against the peer
/// field), so they are the smaller share: a deck is judged mostly by opposition as good
/// as itself, where answers matter.
pub const DEFAULT_TABLE_WEIGHT: f32 = 0.3;

/// Who the games are against: the next table's decks (trade picks in) and the simulated
/// league, weighted. With no table, only the league counts.
pub struct Opponents {
    pub table: Vec<Prepared>,
    pub league: Vec<Prepared>,
    /// Share of the score that comes from the table (0..1).
    pub table_weight: f32,
}

/// The opponents and weighting every measurement uses (the referee's version: bump it when
/// the opponent sets or the weighting change, so results from before can be told apart).
pub const REFEREE_VERSION: u32 = 2;

impl Opponents {
    /// The one standard referee: the data folder's next-table decks (30% of the score) and
    /// the peer field (70%). Every tool that judges a deck, a card or a builder change uses
    /// this, so the values the builder ranks by and the tests that judge its decks agree.
    pub fn standard(dir: &std::path::Path, db: &CardDb, rules: &Rules) -> Opponents {
        let table = crate::table::Table::load(dir);
        Opponents {
            table: crate::table::gauntlet(&table, db),
            league: crate::table::peer_field(db, rules),
            table_weight: DEFAULT_TABLE_WEIGHT,
        }
    }

    /// Win rates of `decks` (each in our seat, the same games for all) and each one's
    /// paired difference from the first, on the standard weighting.
    pub fn play(
        &self,
        decks: &[&Prepared],
        rules: &Rules,
        games: u32,
        seed: u64,
    ) -> Vec<(f32, Measure)> {
        let (done, cancel) = (
            std::sync::atomic::AtomicUsize::new(0),
            std::sync::atomic::AtomicBool::new(false),
        );
        let run = |g: &[Prepared], s: u64| {
            (!g.is_empty()).then(|| play_all(decks, g, rules, games, s, &done, &cancel))
        };
        let (t, l) = (run(&self.table, seed), run(&self.league, seed ^ 0x5EED));
        let w = self.w();
        (0..decks.len())
            .map(|i| match (&t, &l) {
                (Some(a), Some(b)) => (
                    w * a.win_rate(i) + (1.0 - w) * b.win_rate(i),
                    weighted(w, a.diff(i, 0), b.diff(i, 0)),
                ),
                (Some(a), None) => (a.win_rate(i), a.diff(i, 0)),
                (None, Some(b)) => (b.win_rate(i), b.diff(i, 0)),
                (None, None) => (0.0, Measure::default()),
            })
            .collect()
    }

    fn w(&self) -> f32 {
        if self.table.is_empty() {
            0.0
        } else if self.league.is_empty() {
            1.0
        } else {
            self.table_weight.clamp(0.0, 1.0)
        }
    }

    /// One gauntlet with the table's share of seats about its weight (the lab's swap
    /// search takes a single gauntlet).
    pub fn mixed(&self) -> Vec<Prepared> {
        let w = self.w();
        if w <= 0.0 {
            return self.league.iter().map(|p| p.with_swaps(&[])).collect();
        }
        if w >= 1.0 {
            return self.table.iter().map(|p| p.with_swaps(&[])).collect();
        }
        // copies * t / (copies * t + l) = w
        let (t, l) = (self.table.len() as f32, self.league.len() as f32);
        let copies = ((w * l) / ((1.0 - w) * t)).round().max(1.0) as usize;
        let mut out = Vec::new();
        for _ in 0..copies {
            out.extend(self.table.iter().map(|p| p.with_swaps(&[])));
        }
        out.extend(self.league.iter().map(|p| p.with_swaps(&[])));
        out
    }
}

/// A deck's measured gain over the base deck: weighted, and against each opponent set.
#[derive(Debug, Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Gain {
    pub score: Measure,
    pub table: Option<Measure>,
    pub league: Option<Measure>,
}

fn weighted(w: f32, t: Measure, l: Measure) -> Measure {
    Measure {
        gain: w * t.gain + (1.0 - w) * l.gain,
        stderr: ((w * t.stderr).powi(2) + ((1.0 - w) * l.stderr).powi(2)).sqrt(),
        games: t.games + l.games,
    }
}

/// `deck` as swaps of `base` (paired with it card for card), when it has the same
/// commander and the same number of cards.
fn paired(base: &Deck, base_prep: &Prepared, deck: &Deck, db: &CardDb) -> Option<Prepared> {
    if base.commanders() != deck.commanders() {
        return None;
    }
    let canon = |d: &Deck| -> Option<BTreeMap<String, i64>> {
        let mut m = BTreeMap::new();
        for (n, &k) in &d.cards {
            *m.entry(db.get(n)?.name.clone()).or_insert(0) += k as i64;
        }
        Some(m)
    };
    let (a, b) = (canon(base)?, canon(deck)?);
    let (mut out, mut add): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for n in a.keys().chain(b.keys()) {
        let d = b.get(n).copied().unwrap_or(0) - a.get(n).copied().unwrap_or(0);
        if d < 0 && !out.contains(n) {
            out.extend(std::iter::repeat_n(n.clone(), (-d) as usize));
        } else if d > 0 && !add.contains(n) {
            add.extend(std::iter::repeat_n(n.clone(), d as usize));
        }
    }
    if out.len() != add.len() {
        return None;
    }
    let swaps: Vec<(u16, _)> = out
        .iter()
        .zip(&add)
        .map(|(o, n)| Some((base_prep.card_index(o)?, compile(db.get(n)?))))
        .collect::<Option<_>>()?;
    Some(base_prep.with_swaps(&swaps))
}

/// Each deck's gain over `base` on the same games (paired when it differs from `base` by
/// swaps, otherwise on the same opponents and seats): `games` against the table and as many
/// against the league.
#[allow(clippy::too_many_arguments)]
pub fn compare(
    base: &Deck,
    decks: &[Deck],
    db: &CardDb,
    opp: &Opponents,
    rules: &Rules,
    games: u32,
    seed: u64,
    progress: &Progress,
) -> Vec<Gain> {
    compare_games(base, decks, db, opp, rules, [games; 2], seed, progress)
}

/// `compare` with `games` in all, shared between the table and the league by their weights:
/// for a weighted score that is the most precise split.
#[allow(clippy::too_many_arguments)]
pub fn compare_shared(
    base: &Deck,
    decks: &[Deck],
    db: &CardDb,
    opp: &Opponents,
    rules: &Rules,
    games: u32,
    seed: u64,
    progress: &Progress,
) -> Vec<Gain> {
    let w = opp.w();
    let table = (w * games as f32).round() as u32;
    let split = match w {
        w if w <= 0.0 => [0, games],
        w if w >= 1.0 => [games, 0],
        _ => [table.max(1), games.saturating_sub(table).max(1)],
    };
    compare_games(base, decks, db, opp, rules, split, seed, progress)
}

/// `compare` with its own number of games against the table and against the league.
#[allow(clippy::too_many_arguments)]
fn compare_games(
    base: &Deck,
    decks: &[Deck],
    db: &CardDb,
    opp: &Opponents,
    rules: &Rules,
    [table_games, league_games]: [u32; 2],
    seed: u64,
    progress: &Progress,
) -> Vec<Gain> {
    // Every deck compared must be the legal size: a 59-card deck draws its best cards more
    // often and reads as an improvement it isn't.
    let size = base.total_count(rules);
    assert!(
        decks.iter().all(|d| d.total_count(rules) == size),
        "compare: decks of different sizes ({} vs {:?})",
        size,
        decks
            .iter()
            .map(|d| d.total_count(rules))
            .collect::<Vec<_>>()
    );
    let base_prep = Prepared::new(base, db);
    let mut preps = vec![base_prep.with_swaps(&[])];
    for d in decks {
        preps.push(paired(base, &base_prep, d, db).unwrap_or_else(|| Prepared::new(d, db)));
    }
    let refs: Vec<&Prepared> = preps.iter().collect();
    let cancel = &progress.cancel;
    let run = |g: &[Prepared], games: u32| {
        (!g.is_empty() && games > 0)
            .then(|| play_all(&refs, g, rules, games, seed, &progress.done, cancel))
    };
    let (t, l) = (run(&opp.table, table_games), run(&opp.league, league_games));
    let w = opp.w();
    (1..preps.len())
        .map(|i| {
            let tm = t.as_ref().map(|o| o.diff(i, 0));
            let lm = l.as_ref().map(|o| o.diff(i, 0));
            let score = match (tm, lm) {
                (Some(a), Some(b)) => weighted(w, a, b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => Measure::default(),
            };
            Gain {
                score,
                table: tm,
                league: lm,
            }
        })
        .collect()
}

fn canon(d: &Deck) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = d.cards.iter().map(|(k, v)| (k.clone(), *v)).collect();
    v.sort();
    v
}

/// One accepted change on the way to the optimised deck.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Step {
    pub what: String,
    /// Its gain, measured on games that didn't choose it.
    pub gain: Measure,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OptReport {
    pub start: Deck,
    pub best: Deck,
    pub steps: Vec<Step>,
    /// The optimised deck against the starting deck on fresh games.
    pub final_gain: Option<Gain>,
    pub table_decks: usize,
    pub table_weight: f32,
    pub notes: Vec<String>,
    pub seconds: f32,
}

fn pts(m: &Measure) -> String {
    format!("{:+.1} ± {:.1} pts", m.gain * 100.0, m.stderr * 100.0)
}

/// Lines describing how `best` differs from `start`.
pub fn differences(start: &Deck, best: &Deck) -> Vec<String> {
    let mut out = Vec::new();
    let names: std::collections::BTreeSet<&String> =
        start.cards.keys().chain(best.cards.keys()).collect();
    for n in names {
        let (a, b) = (start.count_of(n), best.count_of(n));
        if b > a {
            out.push(format!("  + {} {}", b - a, n));
        }
    }
    let names: std::collections::BTreeSet<&String> =
        start.cards.keys().chain(best.cards.keys()).collect();
    for n in names {
        let (a, b) = (start.count_of(n), best.count_of(n));
        if a > b {
            out.push(format!("  - {} {}", a - b, n));
        }
    }
    out
}

impl OptReport {
    pub fn text(&self) -> String {
        let mut s = format!(
            "Deck optimiser - {} ({:.0} s)\nGames against {}.\n\n",
            self.start.commander.clone().unwrap_or_default(),
            self.seconds,
            if self.table_decks > 0 {
                format!(
                    "your next table ({} decks, trade picks in; {:.0}% of the score) and a peer field (decks about as strong as yours)",
                    self.table_decks,
                    self.table_weight * 100.0
                )
            } else {
                "a peer field (decks about as strong as yours) (tick your next table on League > Season & table to play against it)"
                    .to_string()
            }
        );
        if self.steps.is_empty() {
            s += "No change held up on fresh games: your deck is already the strongest found.\n";
        } else {
            s += "Steps (each measured on games that didn't pick it):\n";
            for st in &self.steps {
                s += &format!("  {}  {}\n", pts(&st.gain), st.what);
            }
        }
        if let Some(g) = &self.final_gain {
            s += &format!(
                "\nOPTIMISED DECK vs YOUR DECK on fresh games: {}",
                pts(&g.score)
            );
            if let Some(t) = &g.table {
                s += &format!("  (your table {}", pts(t));
                if let Some(l) = &g.league {
                    s += &format!(", peer field {}", pts(l));
                }
                s += ")";
            }
            s += "\n";
            if g.score.z() >= 2.0 {
                s += "That's clearly better (2+ standard errors): consider playing it.\n";
            } else if g.score.gain > 0.0 {
                s += "Better on these games, but within noise: the gain may be small or none.\n";
            } else {
                s += "Not better on fresh games: keep your deck.\n";
            }
            let diff = differences(&self.start, &self.best);
            if !diff.is_empty() {
                s += "\nChanges:\n";
                for l in diff {
                    s += &l;
                    s += "\n";
                }
            }
        }
        for n in &self.notes {
            s += &format!("\nNote: {}", n);
        }
        s
    }

    /// The deck worth playing: the optimised one when it held up clearly on fresh games.
    pub fn recommended(&self) -> &Deck {
        match &self.final_gain {
            Some(g) if g.score.z() >= 2.0 => &self.best,
            _ => &self.start,
        }
    }
}

/// `deck` with every filler card (no job) swapped for the best job card left in `coll`.
fn replace_filler(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    cohesive: bool,
    notes: &mut Vec<String>,
) -> Deck {
    let mut d = deck.clone();
    // Never above the land cap: trim basics (the most plentiful first) for the best spells.
    let cap = crate::analysis::land_cap(rules);
    let mut trimmed = Vec::new();
    while crate::mana::land_equivalents(&d, db) > cap {
        let Some(basic) = d
            .cards
            .iter()
            .filter(|(n, _)| db.get(n).is_some_and(|c| c.is_basic()))
            .max_by_key(|(_, k)| **k)
            .map(|(n, _)| n.clone())
        else {
            break;
        };
        let Some(s) = crate::analysis::suggestions(&d, db, coll, rules)
            .into_iter()
            .find(|s| !s.card.is_land())
        else {
            break;
        };
        d.remove(&basic, 1);
        d.add(&s.card.name, 1);
        trimmed.push(format!("{} -> {}", basic, s.card.name));
    }
    if !trimmed.is_empty() {
        notes.push(format!(
            "Lands trimmed to the cap of {}: {}.",
            cap,
            trimmed.join(", ")
        ));
    }
    if !cohesive {
        return d;
    }
    let filler: Vec<String> = d
        .cards
        .keys()
        .filter(|n| {
            db.get(n)
                .is_some_and(|c| crate::cohesion::is_filler_for(c, db, d.commander.as_deref()))
        })
        .cloned()
        .collect();
    let mut swaps = Vec::new();
    for f in filler {
        let copies = d.count_of(&f);
        d.remove(&f, copies);
        for _ in 0..copies {
            match crate::analysis::suggestions(&d, db, coll, rules)
                .into_iter()
                .next()
            {
                Some(s) => {
                    swaps.push(format!("{} -> {}", f, s.card.name));
                    d.add(&s.card.name, 1);
                }
                None => d.add(&f, 1),
            }
        }
    }
    if !swaps.is_empty() {
        notes.push(format!(
            "Filler swapped for cards that do a job before the search: {}.",
            swaps.join(", ")
        ));
    }
    d
}

/// Whole-deck candidates for `cmd`: the auto-builds the program knows (default, singleton,
/// every archetype the commander fits), complete and distinct.
fn candidates(cmd: &Card, db: &CardDb, coll: &Collection, rules: &Rules) -> Vec<(String, Deck)> {
    let mut out: Vec<(String, Deck)> = Vec::new();
    let mut push = |label: String, d: Deck| {
        if d.main_count() >= d.main_target(rules) && !out.iter().any(|(_, o)| canon(o) == canon(&d))
        {
            out.push((label, d));
        }
    };
    let (d, _, arch) = archetypes::autobuild(cmd, db, coll, rules, None, None);
    push(
        format!(
            "auto-build ({})",
            arch.map(|a| a.name).unwrap_or("default targets")
        ),
        d,
    );
    if rules.max_copies != 1 {
        let mut single = rules.clone();
        single.max_copies = 1;
        let (d, _, _) = archetypes::autobuild(cmd, db, coll, &single, None, None);
        push("auto-build, singleton".into(), d);
    }
    for a in archetypes::ARCHETYPES
        .iter()
        .filter(|a| !a.sparse && archetypes::commander_fits(a, cmd))
        .take(8)
    {
        let (d, _) = archetypes::autobuild_as(a, cmd, db, coll, rules);
        push(format!("auto-build as {}", a.name), d);
    }
    // Three or more colours: the builds on fewer of them (the strongest pools first). A
    // five-colour commander's all-colours build can be far weaker than its best three
    // (Nick Fury: 2% against the peer field on five colours, 11-20% on three).
    if cmd.identity().count() >= 3 {
        for set in crate::lab::color_options(cmd, None, db, coll, rules)
            .into_iter()
            .filter(|s| s.count() < cmd.identity().count())
            .take(3)
        {
            let letters: String = (0..5)
                .filter(|&i| set.contains(i))
                .map(|i| crate::card::COLORS[i])
                .collect();
            let (d, _) = crate::analysis::autobuild(cmd, db, coll, rules, Some(set), None);
            push(format!("auto-build in {}", letters), d);
        }
    }
    // The colour packs the commander's colours allow (see `colorpacks`).
    for pack in crate::colorpacks::for_commander(cmd) {
        push(
            format!("{} pack", pack.name),
            crate::colorpacks::build(pack, cmd, db, coll, rules),
        );
    }
    out
}

/// Searches for the strongest deck for `deck`'s commander (see the module notes). `rounds`
/// caps the swap-search rounds. Returns None if cancelled.
#[allow(clippy::too_many_arguments)]
pub fn optimize(
    cmd: &Card,
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
    effort: Effort,
    rounds: usize,
    progress: &Progress,
) -> Option<OptReport> {
    let t0 = web_time::Instant::now();
    let mut notes = Vec::new();
    let mut steps = Vec::new();
    let screen = effort.confirm / 2;
    // Control decks: only cards that do a job, and any filler already in the deck is
    // swapped for the best card that does one before the search starts.
    let cohesive = crate::analysis::cohesive_plan(cmd);
    let job_coll;
    let coll = if cohesive {
        job_coll = crate::cohesion::without_filler(coll, db, Some(cmd.name.as_str()));
        &job_coll
    } else {
        coll
    };
    let original = deck;
    let deck = &replace_filler(deck, db, coll, rules, cohesive, &mut notes);
    // ------------------------------------------------ whole-deck candidates
    progress.set_stage("Building candidate decks");
    // Split over the web workers, every round replays the job: build these once a worker.
    let cands: Vec<(String, Deck)> = crate::playtest::lab::farm::cached(|| candidates(cmd, db, coll, rules))
        .into_iter()
        .filter(|(_, d)| canon(d) != canon(deck))
        // A control deck's alternatives keep its plan (locks, answers, card advantage, ramp).
        .filter(|(_, d)| !cohesive || crate::cohesion::keeps_plan(deck, d, db))
        // Cards locked in (`lab_keep`) stay: a whole-deck alternative without them is out.
        .filter(|(_, d)| {
            rules
                .lab_keep
                .iter()
                .all(|k| deck.count_of(k) == 0 || d.count_of(k) > 0)
        })
        .collect();
    let per = (opp.table.len().min(1) + opp.league.len().min(1)) as u32;
    // With a budget (`Progress::budget`), the whole-deck race (screen and the leaders'
    // re-check) may take 15% of it and the final check 15%; the swap search gets the rest.
    let budget = progress.budget.load(Ordering::Relaxed);
    let share = budget * 15 / 100;
    let (screen, race_confirm) = {
        let full = (screen as usize * (cands.len() + 1) + effort.confirm as usize * 3) * per as usize;
        if budget > 0 && !cands.is_empty() && full > share {
            let f = share as f32 / full as f32;
            (
                ((screen as f32 * f) as u32).max(1000.min(screen)),
                ((effort.confirm as f32 * f) as u32).max(2000.min(effort.confirm)),
            )
        } else {
            (screen, effort.confirm)
        }
    };
    // The bar's total (display only): with a budget, about what the job plays - the
    // whole-deck race (at least its floor), the swap search up to the budget, the final check.
    let race = ((screen as usize) * (cands.len() + 1) + (race_confirm as usize) * 4) * per as usize;
    let unbudgeted = race + (effort.confirm as usize) * 4 * per as usize + rounds * 80_000;
    progress.total.store(
        if budget > 0 {
            unbudgeted.min(budget.max(race) + effort.confirm as usize * 4 * per as usize)
        } else {
            unbudgeted
        },
        Ordering::Relaxed,
    );
    let mut cur = deck.clone();
    if !cands.is_empty() {
        progress.set_stage("Racing whole-deck candidates");
        let decks: Vec<Deck> = cands.iter().map(|(_, d)| d.clone()).collect();
        let g = compare(deck, &decks, db, opp, rules, screen, 0x0F7_0001, progress);
        if progress.cancelled() {
            return None;
        }
        let mut order: Vec<usize> = (0..g.len()).collect();
        order.sort_by(|&a, &b| g[b].score.gain.partial_cmp(&g[a].score.gain).unwrap());
        let top: Vec<usize> = order.into_iter().take(3).collect();
        // The leaders again on fresh games: picked on the first games, judged on these.
        progress.set_stage("Checking the leading candidates on fresh games");
        let decks: Vec<Deck> = top.iter().map(|&i| cands[i].1.clone()).collect();
        let g2 = compare(
            deck,
            &decks,
            db,
            opp,
            rules,
            race_confirm,
            0x0F7_0002,
            progress,
        );
        if progress.cancelled() {
            return None;
        }
        if let Some((k, best)) = g2
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.score.gain.partial_cmp(&b.1.score.gain).unwrap())
        {
            if best.score.z() >= 1.0 {
                cur = cands[top[k]].1.clone();
                steps.push(Step {
                    what: format!("start from the {}", cands[top[k]].0),
                    gain: best.score,
                });
            } else {
                notes.push(format!(
                    "Best whole-deck alternative ({}) measured {} on fresh games: not enough to switch.",
                    cands[top[k]].0,
                    pts(&best.score)
                ));
            }
        }
    }
    // ------------------------------------------------ swap search, round after round
    // Two paths, judged against each other at the end: single swaps from the deck as it
    // is, and (when a whole-deck alternative led the race) single swaps from that. Taking
    // only the alternative's path lost to three plain swaps of the original deck: a new
    // build that beats the deck can still be worse than the deck with its best upgrades.
    let mixed = opp.mixed();
    let mut starts: Vec<(Deck, Vec<Step>)> = vec![(deck.clone(), Vec::new())];
    if canon(&cur) != canon(deck) {
        starts.push((cur.clone(), std::mem::take(&mut steps)));
    }
    let mut paths: Vec<(Deck, Vec<Step>)> = Vec::new();
    // The lab's colour-set stage is only reported, never used here: skipped.
    let round_effort = Effort { colors: 0, ..effort };
    // Variant 32768: the final check picks the leading path on its games, then confirms it
    // alone on fresh games in up to `SEQ_LOOKS` looks (`lab::sequential_confirm`), so room
    // for those looks is kept too. Not adopted: 3 of 176 refined decks change (bench seeds
    // 701-708), Thanos identical (research/data/refine_sequential/RESULTS.md).
    let sequential = crate::analysis::variant_on(32768);
    let extra_looks = if sequential { SEQ_LOOKS } else { 0 };
    let final_games = |n: usize| effort.confirm as usize * 2 * n.max(1) * per as usize;
    if budget > 0 {
        progress
            .reserve
            .store(final_games(2 + extra_looks).min(share), Ordering::Relaxed);
    }
    let spells = deck.cards.keys().filter(|n| db.get(n).is_some_and(|c| !c.is_land())).count();
    let full_round = round_effort.round_games(spells, round_effort.bench, 0);
    let mut stopped = 0;
    for (start, mut path_steps) in starts {
        let mut d = start;
        for r in 0..rounds {
            // A round on less than a quarter of its games is too noisy to be worth starting.
            if progress.left().is_some_and(|l| l < full_round / 4) {
                stopped += 1;
                break;
            }
            progress.set_stage(&format!("Swap search, round {} of up to {}", r + 1, rounds));
            let rep = explore_with(cmd, &d, db, coll, rules, round_effort, &mixed, progress)?;
            match rep.best {
                Some(b) => {
                    let what = b
                        .swaps
                        .iter()
                        .map(|(s, _)| format!("{} -> {}", s.cut, s.add))
                        .collect::<Vec<_>>()
                        .join(", ");
                    path_steps.push(Step { what, gain: b.gain });
                    d = b.deck;
                }
                None => break,
            }
        }
        // Basics re-chosen for castability (how often each spell is castable on curve) - as
        // a second contender, not over the measured deck: the rule of thumb turned the
        // Mountain HULK SMASH! measured better with back into a Plains. The final check on
        // fresh games picks between them.
        let mut rebalanced = d.clone();
        crate::mana::rebalance_basics(&mut rebalanced, db);
        for deck in [d, rebalanced] {
            if !paths.iter().any(|(p, _)| canon(p) == canon(&deck)) {
                paths.push((deck, path_steps.clone()));
            }
        }
    }
    if stopped > 0 {
        notes.push(
            "The swap search stopped early to keep to the time budget: run it again to keep \
             searching from the result."
                .to_string(),
        );
    }
    progress.reserve.store(0, Ordering::Relaxed);
    // ------------------------------------------------ final check on games no stage saw
    let contenders: Vec<&(Deck, Vec<Step>)> = paths
        .iter()
        .filter(|(d, _)| canon(d) != canon(original))
        .collect();
    let final_confirm = match progress.left() {
        Some(l) if l < final_games(contenders.len() + extra_looks) => {
            (effort.confirm as f32 * 2.0 * l as f32
                / final_games(contenders.len() + extra_looks) as f32)
                .max(2000.0) as u32
        }
        _ => effort.confirm * 2,
    };
    let mut cur = original.clone();
    let mut final_gain = None;
    if !contenders.is_empty() {
        progress.set_stage("Final check against your deck on fresh games");
        let decks: Vec<Deck> = contenders.iter().map(|(d, _)| d.clone()).collect();
        let g = compare(
            original,
            &decks,
            db,
            opp,
            rules,
            final_confirm,
            0x0F7_0003,
            progress,
        );
        if progress.cancelled() {
            return None;
        }
        let best = (0..g.len())
            .max_by(|&x, &y| g[x].score.gain.partial_cmp(&g[y].score.gain).unwrap())
            .expect("a contender");
        for (k, gain) in g.iter().enumerate() {
            if k != best {
                notes.push(format!(
                    "The other path ({}) measured {} on the same fresh games: the better one is shown.",
                    contenders[k]
                        .1
                        .first()
                        .map_or("swaps from your deck".to_string(), |s| s.what.clone()),
                    pts(&gain.score)
                ));
            }
        }
        cur = contenders[best].0.clone();
        steps = contenders[best].1.clone();
        final_gain = g.into_iter().nth(best);
        if sequential {
            // The leader was chosen on those games, so they read high: only fresh looks count.
            progress.set_stage("Confirming the best path on fresh games");
            let leader = cur.clone();
            let d = crate::lab::sequential_confirm(SEQ_LOOKS, SEQ_FUTILITY, |k| {
                let g = compare(
                    original,
                    std::slice::from_ref(&leader),
                    db,
                    opp,
                    rules,
                    final_confirm,
                    0x0F7_0010 + k as u64,
                    progress,
                );
                (!progress.cancelled()).then(|| g[0].score)
            });
            match d {
                crate::lab::Decision::Accept(m) => {
                    final_gain = Some(Gain { score: m, table: None, league: None });
                }
                crate::lab::Decision::Reject(m) => {
                    notes.push(format!(
                        "The best path measured {} on {} fresh games: not clearly better, so your deck is kept.",
                        pts(&m),
                        m.games
                    ));
                    cur = original.clone();
                    steps = Vec::new();
                    final_gain = None;
                }
                crate::lab::Decision::Cancelled => return None,
            }
        }
    }
    Some(OptReport {
        start: original.clone(),
        best: cur,
        steps,
        final_gain,
        table_decks: opp.table.len(),
        table_weight: opp.w(),
        notes,
        seconds: t0.elapsed().as_secs_f32(),
    })
}

/// A card you could claim, measured in your deck.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Claim {
    pub card: String,
    /// VP to claim it (twice its trade-in value; 0 = a shop or Skill Tree card, whose price
    /// the league sets).
    pub vp: u32,
    /// The deck card it replaced in its best test.
    pub cut: String,
    /// Screening gain (biased upwards for the best few).
    pub screened: Measure,
    /// The gain again on fresh games (the leaders only).
    pub confirmed: Option<Measure>,
}

/// What an optimiser run found (`run_job`).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum JobResult {
    Opt(Option<OptReport>),
    Claims(Option<ClaimReport>),
}

/// The optimiser as the app runs it: the claims test (`claims`, over `names`); or, with
/// `refine` (auto-build's second stage), the swaps the precise card values nominate, each
/// on enough games to see, and the swap search only when no value nominates anything (a
/// pool that isn't measured yet); or the swap search.
#[allow(clippy::too_many_arguments)]
pub fn run_job(
    cmd: &Card,
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
    claims: bool,
    names: &[String],
    effort: Effort,
    refine: bool,
    p: &Progress,
) -> JobResult {
    let nominated = if refine && !claims {
        value_refine(deck, db, coll, rules, opp, 6000, p).filter(|r| !r.steps.is_empty())
    } else {
        None
    };
    if let Some(rep) = nominated {
        JobResult::Opt(Some(rep))
    } else if claims {
        JobResult::Claims(test_claims(deck, names, db, rules, opp, 800, 8, p))
    } else {
        let rounds = if effort == Effort::THOROUGH { 4 } else { 2 };
        JobResult::Opt(optimize(cmd, deck, db, coll, rules, opp, effort, rounds, p))
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ClaimReport {
    pub claims: Vec<Claim>,
    pub tested: usize,
    pub skipped: usize,
    pub seconds: f32,
}

fn vp_text(vp: u32) -> String {
    if vp == 0 {
        "shop/tree".to_string()
    } else {
        format!("{:>2} VP    ", vp)
    }
}

impl ClaimReport {
    pub fn text(&self) -> String {
        let mut s = format!(
            "Claims tested in your deck: {} cards ({} skipped: not in your colours, or already in the deck), {:.0} s.\n\
             Gain = win-rate points over your deck, the card in place of the deck card shown.\n\n",
            self.tested, self.skipped, self.seconds
        );
        let confirmed: Vec<&Claim> = self
            .claims
            .iter()
            .filter(|c| c.confirmed.is_some())
            .collect();
        if !confirmed.is_empty() {
            s += "BEST CLAIMS (measured again on fresh games):\n";
            for c in confirmed {
                let m = c.confirmed.unwrap();
                s += &format!(
                    "  {}  {:<34} {}  for {}{}\n",
                    pts(&m),
                    c.card,
                    vp_text(c.vp),
                    c.cut,
                    if m.z() >= 2.0 {
                        "  - clearly better"
                    } else {
                        ""
                    }
                );
            }
            s += "\n";
        }
        s += "All screened (best first; the top few read high - see the fresh-game numbers above):\n";
        let mut all: Vec<&Claim> = self.claims.iter().collect();
        all.sort_by(|a, b| b.screened.gain.partial_cmp(&a.screened.gain).unwrap());
        for c in all.into_iter().take(40) {
            s += &format!(
                "  {}  {:<34} {}  for {}\n",
                pts(&c.screened),
                c.card,
                vp_text(c.vp),
                c.cut
            );
        }
        s
    }
}

/// Looks and futility bound of the sequential final check (variant 32768): up to three
/// looks of the final check's games each on the leading path alone, dropped after a look
/// whose pooled measurement is below zero.
const SEQ_LOOKS: usize = 3;
const SEQ_FUTILITY: f32 = 0.0;

/// How many swaps `value_refine` nominates, the least measured gap it nominates on (win-rate
/// points) and the precision a value needs to nominate at all.
const NOMINATE_MAX: usize = 6;
const NOMINATE_GAP: f32 = 0.35;
const NOMINATE_SE: f32 = 0.5;
/// (Variant 65536) how many of the deck's lowest-valued spells the close-call nomination
/// pairs each bench card with.
const CLOSE_CUTS: usize = 8;

/// How many cuts each nominated card is played against (`MSH_REFINE_CUTS`, default 3; 1 is
/// the old one-cut nomination). Known-answer tests, 2 Dec (tested lists with two confirmed
/// swaps undone): Session 5 +0.9 ± 0.3 with 3 cuts vs +0.6 with 1; Session 6 +1.1 both;
/// builder gates unchanged on both pools. About 1.6-1.9x the time of the nominated stage.
fn refine_cuts() -> usize {
    static K: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *K.get_or_init(|| {
        std::env::var("MSH_REFINE_CUTS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3)
            .max(1)
    })
}

/// Auto-build's second stage when the pool is measured: the precise card values nominate
/// swaps (the best measured cards left out for the least valuable ones in), each is played
/// on `games` paired games, and the ones that hold are confirmed together on fresh games.
/// Far fewer candidates than the swap search, each on enough games to see a one-point swap:
/// on the Thanos Session 5 list this found +1.3 points the search had missed.
/// None when cancelled; a report with no steps when nothing was nominated or held.
#[allow(clippy::too_many_arguments)]
pub fn value_refine(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
    games: u32,
    progress: &Progress,
) -> Option<OptReport> {
    let t0 = web_time::Instant::now();
    let precise = |n: &str| {
        crate::analysis::measured_power(db, n, deck.commander.as_deref())
            .filter(|p| p.se <= NOMINATE_SE)
            .map(|p| p.value)
    };
    let id = deck.identity(db);
    let cohesive = deck
        .commander
        .as_deref()
        .and_then(|c| db.get(c))
        .is_some_and(crate::analysis::cohesive_plan);
    // The deck's measured spells, weakest first; the measured bench, best first.
    let mut ins: Vec<(f32, String)> = deck
        .cards
        .keys()
        .filter_map(|n| db.get(n))
        .filter(|c| !c.is_land() && !rules.keeps(&c.name))
        .filter_map(|c| precise(&c.name).map(|v| (v, c.name.clone())))
        .collect();
    ins.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    let mut outs: Vec<(f32, String)> = db
        .cards
        .iter()
        .filter(|c| {
            !c.is_land()
                && deck.commanders().iter().all(|k| **k != c.name)
                && id.is_none_or(|i| c.identity().is_subset_of(i))
                && crate::analysis::available(c, deck, coll, rules) > 0
        })
        .filter_map(|c| precise(&c.name).map(|v| (v, c.name.clone())))
        .collect();
    outs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    // Pair them off: each bench card with the weakest deck card it clearly out-measures and
    // may replace under the plan.
    let mut swaps: Vec<(String, String)> = Vec::new();
    let mut work = deck.clone();
    for (av, add) in &outs {
        if swaps.len() >= NOMINATE_MAX {
            break;
        }
        let cut = ins.iter().find(|(cv, cut)| {
            av - cv >= NOMINATE_GAP
                && work.count_of(cut) > 0
                && !swaps.iter().any(|s| s.0 == *cut)
                && (!cohesive
                    || std::env::var_os("MSH_REFINE_PLAN").is_none()
                    || crate::cohesion::swap_keeps_plan(&work, db, cut, add, 1))
        });
        if let Some((_, cut)) = cut {
            work.remove(cut, 1);
            work.add(add, 1);
            swaps.push((cut.clone(), add.clone()));
        }
    }
    // Variant 65536 (close calls, 13 Dec; not adopted): nominate by the chance that the bench
    // card beats the deck card, z = (add - cut) / sqrt(se_add^2 + se_cut^2), best first and
    // with no gap threshold, so swaps the values cannot separate (or misrank within their
    // noise) also get played. Not adopted: bench 737-744 -0.00 ± 0.11 (75 of 176 decks
    // changed), Thanos gate +0.50 on 3 seeds. The Thanos draft loses Ninja of the Hand, Artifist Acumen and
    // Panther Pounce to cards valued 0.1-0.15 higher, which the 0.35 gap never nominates,
    // while paired games put each swap back at +0.7 to +1.2 in the field
    // (research/data/draft_gap/).
    if crate::analysis::variant_on(65536) {
        let se = |n: &str| {
            crate::analysis::measured_power(db, n, deck.commander.as_deref())
                .map_or(NOMINATE_SE, |p| p.se)
        };
        let weakest: Vec<&(f32, String)> = ins.iter().take(CLOSE_CUTS).collect();
        let mut pairs: Vec<(f32, String, String)> = Vec::new();
        for (av, add) in &outs {
            let sa = se(add);
            for (cv, cut) in &weakest {
                if cohesive
                    && std::env::var_os("MSH_REFINE_PLAN").is_some()
                    && !crate::cohesion::swap_keeps_plan(deck, db, cut, add, 1)
                {
                    continue;
                }
                let sc = se(cut);
                let z = (av - cv) / (sa * sa + sc * sc).sqrt().max(1e-3);
                pairs.push((z, cut.clone(), add.clone()));
            }
        }
        pairs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        // The `NOMINATE_MAX` best-ranked bench cards, each with its `refine_cuts()` best cuts.
        let k = refine_cuts();
        let mut adds: Vec<String> = Vec::new();
        swaps.clear();
        for (_, cut, add) in &pairs {
            if !adds.contains(add) {
                if adds.len() >= NOMINATE_MAX {
                    continue;
                }
                adds.push(add.clone());
            }
            if swaps.iter().filter(|s| s.1 == *add).count() < k {
                swaps.push((cut.clone(), add.clone()));
            }
        }
    }
    // Several cuts per nominated card (`MSH_REFINE_CUTS`, default 3): the measured value
    // alone picked Web Up as Dependable Quinjet's cut, which didn't hold on fresh games where
    // Vampire Nighthawk's did. Each nominated card is played in place of its `k` weakest
    // eligible deck cards, and the games decide.
    let k = refine_cuts();
    if k > 1 && !crate::analysis::variant_on(65536) {
        let adds: Vec<String> = swaps.iter().map(|s| s.1.clone()).collect();
        swaps.clear();
        for add in &adds {
            let av = outs.iter().find(|o| o.1 == *add).map_or(0.0, |o| o.0);
            for (_, cut) in ins
                .iter()
                .filter(|(cv, cut)| {
                    av - cv >= NOMINATE_GAP
                        && (!cohesive
                            || std::env::var_os("MSH_REFINE_PLAN").is_none()
                            || crate::cohesion::swap_keeps_plan(deck, db, cut, add, 1))
                })
                .take(k)
            {
                swaps.push((cut.clone(), add.clone()));
            }
        }
    }
    let report =
        |best: Deck, steps: Vec<Step>, final_gain: Option<Gain>, notes: Vec<String>| OptReport {
            start: deck.clone(),
            best,
            steps,
            final_gain,
            table_decks: opp.table.len(),
            table_weight: opp.w(),
            notes,
            seconds: t0.elapsed().as_secs_f32(),
        };
    if swaps.is_empty() {
        return Some(report(
            deck.clone(),
            Vec::new(),
            None,
            vec!["No measured card left out clearly out-measures one in the deck.".into()],
        ));
    }
    let apply = |list: &[(String, String)]| {
        let mut d = deck.clone();
        for (cut, add) in list {
            d.remove(cut, 1);
            d.add(add, 1);
        }
        d
    };
    // With a budget, fewer games per swap (down to 1,500) so the singles and the confirmation
    // fit.
    let games = match progress.left() {
        Some(l) if l < (swaps.len() + 1) * games as usize * 2 + 2 * games as usize * 4 => {
            let per_game = (swaps.len() + 1) * 2 + 2 * 4;
            ((l / per_game) as u32).clamp(1500.min(games), games)
        }
        _ => games,
    };
    progress.set_stage("Playtesting the swaps the card values nominate");
    progress.total.store(
        (swaps.len() + 1) * games as usize * 2 + 2 * games as usize * 4,
        std::sync::atomic::Ordering::Relaxed,
    );
    let singles: Vec<Deck> = swaps
        .iter()
        .map(|s| apply(std::slice::from_ref(s)))
        .collect();
    let g1 = compare(deck, &singles, db, opp, rules, games, 0x7A1E, progress);
    if progress.cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    // A swap holds when it gains, clearly (1.5 standard errors), and not at the real
    // table's expense (it may be flat there, not clearly worse).
    let held: Vec<(String, String)> = swaps
        .iter()
        .zip(&g1)
        .filter(|(_, g)| {
            g.score.gain > 0.0 && g.score.z() >= 1.5 && g.table.is_none_or(|t| t.gain > -t.stderr)
        })
        .map(|(s, _)| s.clone())
        .collect();
    // With several cuts per card, keep the best-measured swap for each card, and each cut
    // only as often as the deck holds it.
    let held: Vec<(String, String)> = if k > 1 {
        let mut ranked: Vec<(&(String, String), f32)> = held
            .iter()
            .map(|s| {
                let i = swaps.iter().position(|x| x == s).unwrap();
                (s, g1[i].score.gain)
            })
            .collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let mut out: Vec<(String, String)> = Vec::new();
        for (s, _) in ranked {
            let used = out.iter().filter(|x| x.0 == s.0).count() as u32;
            if out.iter().all(|x| x.1 != s.1) && used < deck.count_of(&s.0) {
                out.push(s.clone());
            }
        }
        out
    } else {
        held
    };
    let mut notes: Vec<String> = swaps
        .iter()
        .zip(&g1)
        .map(|((cut, add), g)| {
            format!(
                "{} -> {}: {}{}",
                cut,
                add,
                pts(&g.score),
                g.table
                    .map_or(String::new(), |t| format!(" (your table {})", pts(&t)))
            )
        })
        .collect();
    if held.is_empty() {
        notes.push("None of the nominated swaps held up on playtests.".into());
        return Some(report(deck.clone(), Vec::new(), None, notes));
    }
    progress.set_stage("Confirming the swaps together on fresh games");
    let best = apply(&held);
    let g2 = compare(
        deck,
        std::slice::from_ref(&best),
        db,
        opp,
        rules,
        games * 2,
        0xC0F1,
        progress,
    );
    if progress.cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let what = held
        .iter()
        .map(|(c, a)| format!("{} -> {}", c, a))
        .collect::<Vec<_>>()
        .join(", ");
    let clear = g2[0].score.z() >= 2.0;
    Some(report(
        if clear { best } else { deck.clone() },
        vec![Step {
            what,
            gain: g2[0].score,
        }],
        Some(g2[0]),
        notes,
    ))
}

/// Plays each of `names` in `deck` in place of its two weakest spells (by the builder's
/// score), keeps each card's better result, and measures the best `confirm_top` again on
/// fresh games. Cards outside the deck's colours, already in it, or unknown are skipped.
#[allow(clippy::too_many_arguments)]
pub fn test_claims(
    deck: &Deck,
    names: &[String],
    db: &CardDb,
    rules: &Rules,
    opp: &Opponents,
    games: u32,
    confirm_top: usize,
    progress: &Progress,
) -> Option<ClaimReport> {
    let t0 = web_time::Instant::now();
    let id = deck.identity(db)?;
    let kept = |n: &str| rules.lab_keep.iter().any(|k| k == n);
    // The cards a claim may replace: the weakest ones that aren't locked in. For a control
    // deck each claim is tried in place of the weakest cards it may replace under the plan
    // (`cohesion::swap_keeps_plan`): a creature isn't measured in a lock's slot.
    let weakest: Vec<String> = crate::analysis::weakest(deck, db, rules)
        .into_iter()
        .filter(|w| !kept(&w.card.name))
        .map(|w| w.card.name.clone())
        .collect();
    let guard = deck
        .commander
        .as_deref()
        .and_then(|c| db.get(c))
        .is_some_and(crate::analysis::cohesive_plan);
    // A land is tried in place of a basic, so the deck keeps its land count.
    let basic = crate::picks::most_basic(deck, db);
    let cuts_for = |add: &str| -> Vec<String> {
        if db.get(add).is_some_and(|c| c.is_land()) {
            return basic.iter().cloned().collect();
        }
        weakest
            .iter()
            .filter(|cut| !guard || crate::cohesion::swap_keeps_plan(deck, db, cut, add, 1))
            .take(2)
            .cloned()
            .collect()
    };
    let mut seen = std::collections::BTreeSet::new();
    let mut cards: Vec<&Card> = Vec::new();
    let mut skipped = 0;
    for n in names {
        match db.get(n) {
            Some(c)
                if !c.is_basic()
                    && c.identity().is_subset_of(id)
                    && deck.count_of(&c.name) == 0
                    && deck.commander.as_deref() != Some(c.name.as_str()) =>
            {
                if seen.insert(c.name.clone()) {
                    cards.push(c);
                }
            }
            _ => skipped += 1,
        }
    }
    let variants: Vec<(usize, String, Deck)> = cards
        .iter()
        .enumerate()
        .flat_map(|(i, c)| {
            cuts_for(&c.name).into_iter().map(move |cut| {
                let mut d = deck.clone();
                d.remove(&cut, 1);
                d.add(&c.name, 1);
                (i, cut, d)
            })
        })
        .collect();
    progress.total.store(
        variants.len() * games as usize * 2 + confirm_top * games as usize * 6,
        Ordering::Relaxed,
    );
    progress.set_stage(&format!("Screening {} cards in your deck", cards.len()));
    let decks: Vec<Deck> = variants.iter().map(|v| v.2.clone()).collect();
    let g = compare(deck, &decks, db, opp, rules, games, 0xC1A_0001, progress);
    if progress.cancelled() {
        return None;
    }
    let mut best: Vec<Option<(usize, Measure)>> = vec![None; cards.len()];
    for (k, (i, _, _)) in variants.iter().enumerate() {
        if best[*i].is_none_or(|(_, m)| g[k].score.gain > m.gain) {
            best[*i] = Some((k, g[k].score));
        }
    }
    let mut claims: Vec<(usize, Claim)> = best
        .iter()
        .enumerate()
        .filter_map(|(i, b)| {
            let (k, m) = (*b)?;
            Some((
                k,
                Claim {
                    card: cards[i].name.clone(),
                    vp: crate::league::vp_value(cards[i]) * 2,
                    cut: variants[k].1.clone(),
                    screened: m,
                    confirmed: None,
                },
            ))
        })
        .collect();
    claims.sort_by(|a, b| b.1.screened.gain.partial_cmp(&a.1.screened.gain).unwrap());
    let top: Vec<usize> = (0..claims.len().min(confirm_top)).collect();
    if !top.is_empty() {
        progress.set_stage("Measuring the best claims again on fresh games");
        let decks: Vec<Deck> = top
            .iter()
            .map(|&j| variants[claims[j].0].2.clone())
            .collect();
        let g2 = compare(
            deck,
            &decks,
            db,
            opp,
            rules,
            games * 3,
            0xC1A_0002,
            progress,
        );
        if progress.cancelled() {
            return None;
        }
        for (n, &j) in top.iter().enumerate() {
            claims[j].1.confirmed = Some(g2[n].score);
        }
    }
    let mut claims: Vec<Claim> = claims.into_iter().map(|(_, c)| c).collect();
    // Confirmed ones in confirmed order first, then the rest as screened.
    claims.sort_by(|a, b| match (a.confirmed, b.confirmed) {
        (Some(x), Some(y)) => y.gain.partial_cmp(&x.gain).unwrap(),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => b.screened.gain.partial_cmp(&a.screened.gain).unwrap(),
    });
    Some(ClaimReport {
        claims,
        tested: cards.len(),
        skipped,
        seconds: t0.elapsed().as_secs_f32(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// The web build splits the optimiser's games over its workers (`lab::farm`): the
    /// report must be the same as from one process.
    /// About 45 s (a worker builds the whole-deck candidates once, `farm::cached`).
    #[test]
    fn optimiser_split_over_workers_gives_the_same_report() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = CardDb::load(&dir.join("cards.json")).unwrap();
        let rules = Rules::default();
        let all = Collection::new(
            PathBuf::new(),
            db.cards.iter().map(|c| (c.name.clone(), 1)).collect(),
        );
        let cmds: Vec<&Card> = db.cards.iter().filter(|c| c.can_be_commander()).collect();
        let cmd = cmds[0];
        let deck = crate::analysis::autobuild(cmd, &db, &all, &rules, None, None).0;
        let league: Vec<Prepared> = cmds[1..4]
            .iter()
            .map(|c| Prepared::new(&crate::analysis::autobuild(c, &db, &all, &rules, None, None).0, &db))
            .collect();
        let opp = Opponents { table: Vec::new(), league, table_weight: DEFAULT_TABLE_WEIGHT };
        let effort = Effort {
            name: "test",
            screen: 20,
            additions: 20,
            bench: 2,
            cut_slots: 1,
            confirm: 40,
            colors: 20,
            max_swaps: 2,
        };
        let go = || {
            let mut r = optimize(cmd, &deck, &db, &all, &rules, &opp, effort, 1, &Progress::new());
            if let Some(r) = r.as_mut() {
                r.seconds = 0.0;
            }
            format!("{:?}", r)
        };
        let one = go();
        assert!(one.starts_with("Some"));
        assert_eq!(crate::playtest::lab::farm::simulate(3, go), one);
    }
}
