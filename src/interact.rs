//! The card-interaction optimiser (roadmap D3/D4, research/ML_RESEARCH.md section 3). In
//! practice it is an in-deck card-value optimiser: on every commander measured so far (12 Dec,
//! research/data/interaction/) the pairs model predicted held-out variants no better than the
//! cards-only model (within 0-3%), so its gains come from measuring each card's worth inside
//! this deck, not from card pairs. The pairs stay in the model because cross-validation turns
//! them off when they don't help.
//!
//! Single-card values measure each card on its own against a vanilla stand-in, so they can't
//! see that two cards are worth more (or less) together, and their noise floor stops the
//! value refine at a 0.35-point gap. This step learns a deck's strength from many decks at
//! once instead:
//!
//! 1. **Design** (D3): random variants of the deck, each `k` random swaps away (cards of the
//!    deck out, the builder's best bench cards in), all played on the same games as the deck
//!    (paired). Each variant's paired gain is one observation; every game is logged with
//!    `MSH_GAMELOG` like any other run.
//! 2. **Model** (D4): kernel ridge regression of the gain on the swap indicators, with the
//!    kernel `K(z, z') = z·z' + γ (z·z')²`. With `γ = 0` that is ridge regression on the
//!    cards alone (each card's worth in this deck); `γ > 0` adds every pair of cards, shrunk
//!    harder than the cards themselves. `λ` and `γ` are chosen by cross-validation on
//!    held-out variants, so the pairs are used only when they predict held-out decks better.
//! 3. **Search**: greedy swaps on the fitted model, at most as many as the design's radius
//!    (outside it the model knows nothing), keeping the deck's plan.
//! 4. **Confirm**: the proposal against the deck on fresh games; kept only at two standard
//!    errors. The model is noisy at the single-card level (one Tatyova run added Gilded Lotus
//!    and Thought Vessel in round 1 and proposed cutting both in round 2): the fresh-game gate,
//!    not the model, is what keeps a change.
use crate::analysis::Rng;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use crate::lab::Progress;
use crate::optimize::{Gain, Opponents, compare};

/// How the experiment is sized. Win-rate points throughout.
#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Plan {
    /// Variants in the design.
    pub variants: usize,
    /// Swaps per variant (the design's radius; the search stays inside it).
    pub swaps: usize,
    /// Bench cards that may come in (the builder's best-scored cards left out).
    pub bench: usize,
    /// Games per variant (each against the table and against the league).
    pub games: u32,
    /// Games for the confirmation.
    pub confirm_games: u32,
    pub seed: u64,
    /// Standard errors below its predicted gain a proposal is judged at (`KAPPA`).
    pub kappa: f64,
}

/// Rounds the app's Deep optimise runs with the full plan.
pub const ROUNDS: usize = 2;

impl Plan {
    /// The phone and low-memory plan of the web app: one round (`SMALL_ROUNDS`) of 240
    /// variants x 200 games, about a fifth of the full plan's games
    /// (research/interaction/SMALL_PLAN.md).
    pub fn small() -> Plan {
        Plan {
            variants: 240,
            games: 200,
            ..Plan::default()
        }
    }
}

/// Rounds of the small plan.
pub const SMALL_ROUNDS: usize = 1;

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            variants: 480,
            swaps: 6,
            bench: 36,
            games: 300,
            confirm_games: 6000,
            seed: 0x1A7E_0001,
            kappa: KAPPA,
        }
    }
}

/// One measured variant: which features it switched (indices into `Design::cards`) and its
/// paired gain over the deck.
#[derive(Debug, Clone)]
pub struct Obs {
    pub out: Vec<usize>,
    pub add: Vec<usize>,
    pub gain: f32,
    pub se: f32,
}

/// The features, in this order: the deck's removable spells (in at the start), the bench
/// spells (out), then one copy of each basic land type the deck plays (out) and each basic of
/// the commander's colours (in). Spells swap for spells and basics for basics, so the land
/// count never moves; a basic swap changes the colour split (the tested Thanos list differs
/// from the auto-build in its basics by about a point).
#[derive(Debug, Clone)]
pub struct Design {
    pub cards: Vec<String>,
    /// How many of `cards` (the first ones) are deck spells.
    pub n_in: usize,
    /// Where the basic-land features start (`cards.len()` when there are none).
    pub basics: usize,
    /// How many of the basic-land features are basics in the deck (taken out).
    pub basic_outs: usize,
}

impl Design {
    /// A design of spells only.
    pub fn spells(cards: Vec<String>, n_in: usize) -> Design {
        let basics = cards.len();
        Design {
            cards,
            n_in,
            basics,
            basic_outs: 0,
        }
    }

    /// Is feature `i` a card of the deck (switched by taking it out)?
    pub fn is_out(&self, i: usize) -> bool {
        i < self.n_in || (i >= self.basics && i < self.basics + self.basic_outs)
    }

    /// The features a swap pairs: (taken out, put in) for spells, then for basics.
    fn classes(&self) -> [(std::ops::Range<usize>, std::ops::Range<usize>); 2] {
        [
            (0..self.n_in, self.n_in..self.basics),
            (
                self.basics..self.basics + self.basic_outs,
                self.basics + self.basic_outs..self.cards.len(),
            ),
        ]
    }

    /// Feature vector of a variant: -1 for a deck card taken out, +1 for a bench card in.
    fn z(&self, out: &[usize], add: &[usize]) -> Vec<f32> {
        let mut z = vec![0.0; self.cards.len()];
        for &i in out {
            z[i] = -1.0;
        }
        for &j in add {
            z[j] = 1.0;
        }
        z
    }

    pub fn apply(&self, deck: &Deck, out: &[usize], add: &[usize]) -> Deck {
        let mut d = deck.clone();
        for &i in out {
            d.remove(&self.cards[i], 1);
        }
        for &j in add {
            d.add(&self.cards[j], 1);
        }
        d
    }
}

/// The features for `deck`: its spells (not the commander, not lands, not cards the player
/// always keeps) and the `bench` best-scored legal spells left out.
pub fn design_for(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    bench: usize,
) -> Design {
    let mut cards: Vec<String> = deck
        .cards
        .keys()
        .filter(|n| {
            db.get(n)
                .is_some_and(|c| !c.is_land() && !rules.keeps(&c.name))
        })
        .cloned()
        .collect();
    let n_in = cards.len();
    let cohesive = deck
        .commander
        .as_deref()
        .and_then(|c| db.get(c))
        .is_some_and(crate::analysis::cohesive_plan);
    for s in crate::analysis::suggestions(deck, db, coll, rules) {
        if cards.len() - n_in >= bench {
            break;
        }
        if cohesive && crate::cohesion::is_filler_for(s.card, db, deck.commander.as_deref()) {
            continue;
        }
        if crate::mana::is_land_equivalent(s.card) {
            continue;
        }
        cards.push(s.card.name.clone());
    }
    let basics = cards.len();
    let id = deck.identity(db).unwrap_or(crate::card::ColorSet(0b11111));
    let names: Vec<&str> = crate::card::BASIC_FOR_COLOR
        .iter()
        .enumerate()
        .filter(|(i, _)| id.0 & (1 << i) != 0)
        .map(|(_, n)| *n)
        .filter(|n| db.get(n).is_some())
        .collect();
    let outs: Vec<&str> = names
        .iter()
        .copied()
        .filter(|n| deck.count_of(n) > 0)
        .collect();
    // Only when there is a split to change: a basic in, and another type to take out.
    let basic_outs = if names.len() >= 2 && !outs.is_empty() {
        cards.extend(outs.iter().map(|n| n.to_string()));
        cards.extend(names.iter().map(|n| n.to_string()));
        outs.len()
    } else {
        0
    };
    Design {
        cards,
        n_in,
        basics,
        basic_outs,
    }
}

/// Random variants: `k` deck cards out, `k` bench cards in, keeping the plan (control
/// decks keep their answer and lock counts, `cohesion::keeps_plan`).
pub fn variants(
    design: &Design,
    deck: &Deck,
    db: &CardDb,
    count: usize,
    k: usize,
    seed: u64,
) -> Vec<(Vec<usize>, Vec<usize>)> {
    let mut rng = Rng::new(seed);
    let [(spell_out, spell_in), (basic_out, basic_in)] = design.classes();
    let k = k.min(spell_out.len()).min(spell_in.len());
    let mut out = Vec::new();
    let mut tries = 0;
    while out.len() < count && tries < count * 50 && k > 0 {
        tries += 1;
        let mut ins: Vec<usize> = spell_out.clone().collect();
        let mut bench: Vec<usize> = spell_in.clone().collect();
        rng.shuffle(&mut ins);
        rng.shuffle(&mut bench);
        // Radius 1..=k, weighted toward k: small variants pin single cards down, large ones
        // carry the pairs.
        let r = 1 + (rng.next() % (k as u64 + 2)).min(k as u64 - 1) as usize;
        let mut o: Vec<usize> = ins[..r].to_vec();
        let mut a: Vec<usize> = bench[..r].to_vec();
        // Half the variants also move one basic to another type.
        if !basic_out.is_empty() && rng.next() % 2 == 0 {
            let x = basic_out.start + (rng.next() % basic_out.len() as u64) as usize;
            let ys: Vec<usize> = basic_in
                .clone()
                .filter(|&y| design.cards[y] != design.cards[x])
                .collect();
            if !ys.is_empty() {
                o.push(x);
                a.push(ys[(rng.next() % ys.len() as u64) as usize]);
            }
        }
        o.sort_unstable();
        a.sort_unstable();
        let d = design.apply(deck, &o, &a);
        if !crate::cohesion::keeps_plan(deck, &d, db) {
            continue;
        }
        out.push((o, a));
    }
    out
}

/// Variants per block of games in `measure`.
pub const BLOCK: usize = 40;

/// Plays each variant against `deck`, paired: one observation each. The variants are played
/// in blocks of `BLOCK`, each block on its own games: within a block every variant shares the
/// deck's games, so the deck's luck on them is in every observation of the block (a common
/// offset the model can't see), and blocks keep that offset from being one shared error.
#[allow(clippy::too_many_arguments)]
pub fn measure(
    design: &Design,
    deck: &Deck,
    picks: &[(Vec<usize>, Vec<usize>)],
    db: &CardDb,
    opp: &Opponents,
    rules: &Rules,
    games: u32,
    seed: u64,
    progress: &Progress,
) -> Vec<Obs> {
    let mut out = Vec::new();
    for (b, chunk) in picks.chunks(BLOCK).enumerate() {
        let decks: Vec<Deck> = chunk
            .iter()
            .map(|(o, a)| design.apply(deck, o, a))
            .collect();
        let s = seed.wrapping_add((b as u64).wrapping_mul(0x9E37_79B9));
        let gains: Vec<Gain> = compare(deck, &decks, db, opp, rules, games, s, progress);
        out.extend(chunk.iter().zip(gains).map(|((o, a), g)| Obs {
            out: o.clone(),
            add: a.clone(),
            gain: g.score.gain * 100.0,
            se: g.score.stderr * 100.0,
        }));
    }
    out
}

/// Kernel ridge model over the design's swap indicators.
#[derive(Debug, Clone)]
pub struct Model {
    zs: Vec<Vec<f32>>,
    alpha: Vec<f64>,
    /// Cholesky factor of the fitted `K + λI`, for the posterior's uncertainty.
    chol: Vec<Vec<f64>>,
    pub lambda: f64,
    pub gamma: f64,
    s1: f64,
    s2: f64,
    /// Cross-validated mean squared error of this (λ, γ), and of the best cards-only fit.
    pub cv_mse: f64,
    pub cv_mse_cards: f64,
    /// Mean squared standard error of the observations (the noise floor of `cv_mse`).
    pub noise: f64,
    /// Variance of the observed gains (what predicting 0 scores).
    pub var: f64,
}

fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (*x * *y) as f64).sum()
}

/// Solves `(K + λI) α = y` by Cholesky (K symmetric positive semi-definite).
fn solve(k: &[Vec<f64>], lambda: f64, y: &[f64]) -> Vec<f64> {
    let l = cholesky(k, lambda);
    let t = forward(&l, y);
    let n = y.len();
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        let mut s = t[i];
        for p in i + 1..n {
            s -= l[p][i] * x[p];
        }
        x[i] = s / l[i][i];
    }
    x
}

/// `L` with `L Lᵀ = K + λI`.
fn cholesky(k: &[Vec<f64>], lambda: f64) -> Vec<Vec<f64>> {
    let n = k.len();
    let mut l = vec![vec![0.0f64; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let mut s = k[i][j] + if i == j { lambda } else { 0.0 };
            for p in 0..j {
                s -= l[i][p] * l[j][p];
            }
            if i == j {
                l[i][i] = s.max(1e-12).sqrt();
            } else {
                l[i][j] = s / l[j][j];
            }
        }
    }
    l
}

/// `L⁻¹ y` for lower-triangular `L`.
fn forward(l: &[Vec<f64>], y: &[f64]) -> Vec<f64> {
    let n = y.len();
    let mut t = vec![0.0; n];
    for i in 0..n {
        let mut s = y[i];
        for p in 0..i {
            s -= l[i][p] * t[p];
        }
        t[i] = s / l[i][i];
    }
    t
}

impl Model {
    fn kern(&self, a: &[f32], b: &[f32]) -> f64 {
        let d = dot(a, b);
        d / self.s1 + self.gamma * d * d / self.s2
    }

    /// Predicted gain (win-rate points) of the variant `z`.
    pub fn predict(&self, z: &[f32]) -> f64 {
        self.zs
            .iter()
            .zip(&self.alpha)
            .map(|(zd, a)| a * self.kern(zd, z))
            .sum()
    }

    /// Standard error of the predicted gain at `z` (the model read as a Gaussian process:
    /// signal variance `σ²/λ` with `σ²` the cross-validated error). Zero at the deck itself,
    /// growing with the distance from the variants played.
    pub fn stderr(&self, z: &[f32]) -> f64 {
        let kz: Vec<f64> = self.zs.iter().map(|zd| self.kern(zd, z)).collect();
        let v = forward(&self.chol, &kz);
        let prior = self.kern(z, z);
        let post = (prior - v.iter().map(|x| x * x).sum::<f64>()).max(0.0);
        (self.cv_mse / self.lambda * post).sqrt()
    }

    /// Fits the model, choosing λ and γ by `folds`-fold cross-validation.
    pub fn fit(design: &Design, obs: &[Obs], folds: usize) -> Model {
        Model::fit_with(design, obs, folds, true)
    }

    /// `fit`, with pairs allowed or not (`pairs = false`: cards only, γ = 0).
    pub fn fit_with(design: &Design, obs: &[Obs], folds: usize, pairs: bool) -> Model {
        let zs: Vec<Vec<f32>> = obs.iter().map(|o| design.z(&o.out, &o.add)).collect();
        let y: Vec<f64> = obs.iter().map(|o| o.gain as f64).collect();
        let n = y.len();
        let d: Vec<Vec<f64>> = zs
            .iter()
            .map(|a| zs.iter().map(|b| dot(a, b)).collect())
            .collect();
        let s1 = (0..n).map(|i| d[i][i]).sum::<f64>() / n as f64;
        let s2 = (0..n).map(|i| d[i][i] * d[i][i]).sum::<f64>() / n as f64;
        let gram = |g: f64| -> Vec<Vec<f64>> {
            d.iter()
                .map(|r| r.iter().map(|x| x / s1 + g * x * x / s2).collect())
                .collect()
        };
        let mean = y.iter().sum::<f64>() / n as f64;
        let var = y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64;
        let noise = obs.iter().map(|o| (o.se as f64).powi(2)).sum::<f64>() / n as f64;
        // Folds by position (the variants are already in random order).
        let cv = |k: &[Vec<f64>], lambda: f64| -> f64 {
            let mut err = 0.0;
            for f in 0..folds {
                let train: Vec<usize> = (0..n).filter(|i| i % folds != f).collect();
                let test: Vec<usize> = (0..n).filter(|i| i % folds == f).collect();
                let kt: Vec<Vec<f64>> = train
                    .iter()
                    .map(|&i| train.iter().map(|&j| k[i][j]).collect())
                    .collect();
                let yt: Vec<f64> = train.iter().map(|&i| y[i]).collect();
                let a = solve(&kt, lambda, &yt);
                for &t in &test {
                    let p: f64 = train.iter().zip(&a).map(|(&i, ai)| ai * k[t][i]).sum();
                    err += (y[t] - p).powi(2);
                }
            }
            err / n as f64
        };
        // λ = noise variance / signal variance (the kernel's diagonal is about 1), scanned
        // around the ratio the data shows.
        let ratio = noise / (var - noise).max(0.05 * var).max(1e-9);
        // (A big design gets a coarser grid: each fit is cubic in the variants.)
        let big = n > 1500;
        let grid: &[f64] = if big {
            &[0.3, 1.0, 3.0]
        } else {
            &[0.03, 0.1, 0.3, 1.0, 3.0, 10.0, 30.0]
        };
        let lambdas: Vec<f64> = grid.iter().map(|c| c * ratio).collect();
        let gammas: &[f64] = if !pairs {
            &[0.0]
        } else if big {
            &[0.0, 0.3]
        } else {
            &[0.0, 0.1, 0.3, 1.0, 3.0]
        };
        let mut best = (f64::INFINITY, 0.0, 0.0);
        let mut best_cards = f64::INFINITY;
        for &g in gammas {
            let k = gram(g);
            for &l in &lambdas {
                let e = cv(&k, l);
                if g == 0.0 && e < best_cards {
                    best_cards = e;
                }
                if e < best.0 {
                    best = (e, l, g);
                }
            }
        }
        let (cv_mse, lambda, gamma) = best;
        let k = gram(gamma);
        let alpha = solve(&k, lambda, &y);
        let chol = cholesky(&k, lambda);
        Model {
            zs,
            alpha,
            chol,
            lambda,
            gamma,
            s1,
            s2,
            cv_mse,
            cv_mse_cards: best_cards,
            noise,
            var,
        }
    }

    /// The model's worth of each feature on its own (gain of switching it alone), for the
    /// report: positive = keep (deck card) / add (bench card).
    pub fn singles(&self, design: &Design) -> Vec<f64> {
        (0..design.cards.len())
            .map(|i| {
                let mut z = vec![0.0f32; design.cards.len()];
                let o = design.is_out(i);
                z[i] = if o { -1.0 } else { 1.0 };
                let p = self.predict(&z);
                if o { -p } else { p }
            })
            .collect()
    }

    /// The pair term of two features switched together: f(both) - f(a) - f(b).
    pub fn pair(&self, design: &Design, a: usize, b: usize) -> f64 {
        let s = |i: usize| if design.is_out(i) { -1.0f32 } else { 1.0 };
        let n = design.cards.len();
        let mut za = vec![0.0f32; n];
        za[a] = s(a);
        let mut zb = vec![0.0f32; n];
        zb[b] = s(b);
        let mut zab = za.clone();
        zab[b] = s(b);
        self.predict(&zab) - self.predict(&za) - self.predict(&zb)
    }
}

/// How many standard errors below its predicted gain a proposal is judged at. Picking the
/// best of thousands of predicted swaps picks the ones the noise flattered most (the first
/// runs proposed +4.5 that measured -0.05 ± 0.39 on fresh games); judging each deck at
/// `mean - KAPPA * stderr` keeps the search on swaps the data pins down.
pub const KAPPA: f64 = 2.0;

/// The held-out test of the model (research/METHODOLOGY.md section 6): every fifth variant
/// is set aside before any fitting or choice of λ and γ; the rest fits the pairs model and the
/// cards-only model, and the builder's own additive scores predict too. Errors are squared
/// errors of a variant's paired gain (win-rate points²), averaged over the held-out variants.
#[derive(Debug, Clone)]
pub struct Check {
    pub held_out: usize,
    pub pairs: f64,
    pub cards: f64,
    /// The builder's scores as they are (gain = Σ score in - Σ score out, in points) and
    /// rescaled by the least-squares factor on the fitting variants.
    pub builder: f64,
    pub builder_scaled: f64,
    pub zero: f64,
    /// 95% bootstrap intervals (over held-out variants) of pairs - cards and of
    /// cards - builder_scaled (negative = the first is better).
    pub pairs_vs_cards: (f64, f64, f64),
    pub cards_vs_builder: (f64, f64, f64),
}

/// Runs `Check` on `obs`, with `builder[i]` the builder's predicted gain of variant `i`.
pub fn check(design: &Design, obs: &[Obs], builder: &[f64], seed: u64) -> Check {
    let test: Vec<usize> = (0..obs.len()).filter(|i| i % 5 == 4).collect();
    let train: Vec<usize> = (0..obs.len()).filter(|i| i % 5 != 4).collect();
    let tr: Vec<Obs> = train.iter().map(|&i| obs[i].clone()).collect();
    let mp = Model::fit_with(design, &tr, 5, true);
    let mc = Model::fit_with(design, &tr, 5, false);
    let y = |i: usize| obs[i].gain as f64;
    // Least-squares scale of the builder's prediction on the fitting variants.
    let (sxy, sxx) = train.iter().fold((0.0, 0.0), |(a, b), &i| {
        (a + builder[i] * y(i), b + builder[i] * builder[i])
    });
    let c = if sxx > 0.0 { sxy / sxx } else { 0.0 };
    let err = |f: &dyn Fn(usize) -> f64| -> Vec<f64> {
        test.iter().map(|&i| (y(i) - f(i)).powi(2)).collect()
    };
    let ep = err(&|i| mp.predict(&design.z(&obs[i].out, &obs[i].add)));
    let ec = err(&|i| mc.predict(&design.z(&obs[i].out, &obs[i].add)));
    let eb = err(&|i| builder[i]);
    let es = err(&|i| c * builder[i]);
    let ez = err(&|_| 0.0);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    let boot = |a: &[f64], b: &[f64]| -> (f64, f64, f64) {
        let d: Vec<f64> = a.iter().zip(b).map(|(x, y)| x - y).collect();
        let mut rng = Rng::new(seed);
        let mut ms: Vec<f64> = (0..2000)
            .map(|_| {
                (0..d.len())
                    .map(|_| d[(rng.next() % d.len() as u64) as usize])
                    .sum::<f64>()
                    / d.len() as f64
            })
            .collect();
        ms.sort_by(|x, y| x.partial_cmp(y).unwrap());
        (mean(&d), ms[50], ms[1949])
    };
    Check {
        held_out: test.len(),
        pairs: mean(&ep),
        cards: mean(&ec),
        builder: mean(&eb),
        builder_scaled: mean(&es),
        zero: mean(&ez),
        pairs_vs_cards: boot(&ep, &ec),
        cards_vs_builder: boot(&ec, &es),
    }
}

impl Check {
    pub fn report(&self) -> String {
        format!(
            "Held-out test ({} variants set aside before fitting; mean squared error of the paired gain): pairs model {:.2}, cards-only model {:.2}, builder's scores {:.2} (rescaled {:.2}), predicting 0 {:.2}. Pairs - cards {:+.2} [95% {:+.2}, {:+.2}]; cards - builder {:+.2} [95% {:+.2}, {:+.2}]\n",
            self.held_out,
            self.pairs,
            self.cards,
            self.builder,
            self.builder_scaled,
            self.zero,
            self.pairs_vs_cards.0,
            self.pairs_vs_cards.1,
            self.pairs_vs_cards.2,
            self.cards_vs_builder.0,
            self.cards_vs_builder.1,
            self.cards_vs_builder.2
        )
    }
}

/// The builder's own prediction of each variant's gain: the sum of its scores for the cards
/// put in less those taken out, in win-rate points (`analysis::SIM_BASE`/`SIM_SCALE`; basic
/// lands count 0).
pub fn builder_predictions(
    design: &Design,
    deck: &Deck,
    obs: &[Obs],
    db: &CardDb,
    rules: &Rules,
) -> Vec<f64> {
    let pts: Vec<f64> = design
        .cards
        .iter()
        .map(|n| match db.get(n) {
            Some(c) if !c.is_land() => {
                let mut without = deck.clone();
                without.remove(n, 1);
                let (sc, _) = crate::analysis::score_card(c, &without, db, rules);
                ((sc - crate::analysis::SIM_BASE) / crate::analysis::SIM_SCALE) as f64
            }
            _ => 0.0,
        })
        .collect();
    obs.iter()
        .map(|o| {
            o.add.iter().map(|&j| pts[j]).sum::<f64>() - o.out.iter().map(|&i| pts[i]).sum::<f64>()
        })
        .collect()
}

/// Greedy search on the model: up to `max_swaps` swaps (each one deck card out for one bench
/// card in), each the best improvement of the lower bound `predict - KAPPA * stderr` that
/// keeps the plan; also tries dropping a swap already made. Returns the swaps and the
/// predicted gain (the model's mean, not the bound).
pub fn search(
    model: &Model,
    design: &Design,
    deck: &Deck,
    db: &CardDb,
    max_swaps: usize,
    kappa: f64,
) -> (Vec<usize>, Vec<usize>, f64) {
    let (mut out, mut add): (Vec<usize>, Vec<usize>) = (Vec::new(), Vec::new());
    let mut cur = 0.0f64;
    loop {
        let mut best: Option<(f64, Vec<usize>, Vec<usize>)> = None;
        let mut consider = |o: Vec<usize>, a: Vec<usize>| {
            let z = design.z(&o, &a);
            let mean = model.predict(&z);
            if mean <= cur + 1e-6 {
                return;
            }
            let p = if kappa > 0.0 {
                mean - kappa * model.stderr(&z)
            } else {
                mean
            };
            if p > cur + 1e-6 && best.as_ref().is_none_or(|b| p > b.0) {
                let d = design.apply(deck, &o, &a);
                if crate::cohesion::keeps_plan(deck, &d, db) {
                    best = Some((p, o, a));
                }
            }
        };
        // A swap within a class: up to `max_swaps` spell swaps, and up to 2 basic swaps.
        for (c, (outs, ins)) in design.classes().into_iter().enumerate() {
            let made = out.iter().filter(|&&i| outs.contains(&i)).count();
            if made >= if c == 0 { max_swaps } else { 2 } {
                continue;
            }
            for i in outs.clone() {
                if out.contains(&i) {
                    continue;
                }
                for j in ins.clone() {
                    if add.contains(&j) || design.cards[i] == design.cards[j] {
                        continue;
                    }
                    let mut o = out.clone();
                    o.push(i);
                    let mut a = add.clone();
                    a.push(j);
                    consider(o, a);
                }
            }
        }
        // Undo one swap (an out and an in of the same class).
        for (outs, ins) in design.classes() {
            for x in 0..out.len() {
                for y in 0..add.len() {
                    if !outs.contains(&out[x]) || !ins.contains(&add[y]) {
                        continue;
                    }
                    let mut o = out.clone();
                    o.remove(x);
                    let mut a = add.clone();
                    a.remove(y);
                    consider(o, a);
                }
            }
        }
        match best {
            Some((p, o, a)) => {
                cur = p;
                out = o;
                add = a;
            }
            None => break,
        }
    }
    out.sort_unstable();
    add.sort_unstable();
    let mean = model.predict(&design.z(&out, &add));
    (out, add, mean)
}

/// What one round found.
#[derive(Debug, Clone)]
pub struct Round {
    pub design: Design,
    pub obs: Vec<Obs>,
    pub model: Model,
    pub out: Vec<usize>,
    pub add: Vec<usize>,
    pub predicted: f64,
    pub predicted_se: f64,
    pub check: Option<Check>,
    /// The proposal against the deck on fresh games (None when nothing was proposed).
    pub confirmed: Option<Gain>,
    pub deck: Deck,
}

impl Round {
    pub fn report(&self) -> String {
        let m = &self.model;
        let mut s = format!(
            "{} variants, {} features ({} deck spells, {} bench, {} basic-land). Held-out error: {:.2} with pairs (gamma {}, lambda {}), {:.2} cards only, {:.2} predicting 0, noise floor {:.2}\n",
            self.obs.len(),
            self.design.cards.len(),
            self.design.n_in,
            self.design.basics - self.design.n_in,
            self.design.cards.len() - self.design.basics,
            m.cv_mse,
            m.gamma,
            m.lambda,
            m.cv_mse_cards,
            m.var,
            m.noise
        );
        if let Some(c) = &self.check {
            s += &c.report();
        }
        let names = |v: &[usize]| {
            v.iter()
                .map(|&i| self.design.cards[i].clone())
                .collect::<Vec<_>>()
                .join(", ")
        };
        s += &format!(
            "Proposal (predicted {:+.2} ± {:.2}): out {} | in {}\n",
            self.predicted,
            self.predicted_se,
            names(&self.out),
            names(&self.add)
        );
        if let Some(g) = &self.confirmed {
            s += &format!(
                "Confirmed on fresh games: {:+.2} ± {:.2} -> {}\n",
                g.score.gain * 100.0,
                g.score.stderr * 100.0,
                if g.score.z() >= 2.0 {
                    "kept"
                } else {
                    "not kept"
                }
            );
        }
        s
    }
}

/// One design-model-search-confirm round around `deck`.
#[allow(clippy::too_many_arguments)]
pub fn round(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
    plan: &Plan,
    progress: &Progress,
) -> Round {
    let design = design_for(deck, db, coll, rules, plan.bench);
    let picks = variants(&design, deck, db, plan.variants, plan.swaps, plan.seed);
    let obs = measure(
        &design,
        deck,
        &picks,
        db,
        opp,
        rules,
        plan.games,
        plan.seed ^ 0xD3,
        progress,
    );
    finish(deck, design, obs, db, opp, rules, plan, progress)
}

/// The rest of a round once the variants are measured (possibly elsewhere, `IX_SHARD`):
/// fit, search, confirm.
#[allow(clippy::too_many_arguments)]
pub fn finish(
    deck: &Deck,
    design: Design,
    obs: Vec<Obs>,
    db: &CardDb,
    opp: &Opponents,
    rules: &Rules,
    plan: &Plan,
    progress: &Progress,
) -> Round {
    let check = (obs.len() >= 50).then(|| {
        let b = builder_predictions(&design, deck, &obs, db, rules);
        check(&design, &obs, &b, plan.seed ^ 0xB007)
    });
    let model = Model::fit(&design, &obs, 5);
    let (out, add, predicted) = search(&model, &design, deck, db, plan.swaps, plan.kappa);
    let predicted_se = model.stderr(&design.z(&out, &add));
    let mut confirmed = None;
    let mut best = deck.clone();
    if !out.is_empty() {
        let prop = design.apply(deck, &out, &add);
        let g = compare(
            deck,
            std::slice::from_ref(&prop),
            db,
            opp,
            rules,
            plan.confirm_games,
            plan.seed ^ 0xC0F1,
            progress,
        )[0];
        if g.score.z() >= 2.0 {
            best = prop;
        }
        confirmed = Some(g);
    }
    Round {
        design,
        obs,
        model,
        out,
        add,
        predicted,
        predicted_se,
        check,
        confirmed,
        deck: best,
    }
}

/// The optimiser as the app runs it: up to `rounds` rounds from `deck`, each kept only when
/// its proposal holds at two standard errors on fresh games, then the result against `deck`
/// on games of their own. None when cancelled.
#[allow(clippy::too_many_arguments)]
pub fn optimize(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
    plan: &Plan,
    rounds: usize,
    progress: &Progress,
) -> Option<crate::optimize::OptReport> {
    use std::sync::atomic::Ordering;
    let t0 = web_time::Instant::now();
    let per_round = plan.variants * (plan.games as usize) * 2 + plan.confirm_games as usize * 4;
    progress.total.store(
        per_round * rounds + plan.confirm_games as usize * 4,
        Ordering::Relaxed,
    );
    let mut cur = deck.clone();
    let mut plan = *plan;
    let mut steps = Vec::new();
    let mut notes = Vec::new();
    for r in 0..rounds {
        progress.set_stage(&format!("card-interaction round {} of {}", r + 1, rounds));
        let res = round(&cur, db, coll, rules, opp, &plan, progress);
        if progress.cancelled() {
            return None;
        }
        notes.push(format!("Round {}: {}", r + 1, res.report().trim_end()));
        let moved = res.deck.cards != cur.cards;
        if moved {
            let names = |v: &[usize]| {
                v.iter()
                    .map(|&i| res.design.cards[i].clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            steps.push(crate::optimize::Step {
                what: format!("out {} | in {}", names(&res.out), names(&res.add)),
                gain: res.confirmed.map(|g| g.score).unwrap_or_default(),
            });
        }
        cur = res.deck;
        plan.seed = plan.seed.wrapping_add(0x1000);
        if !moved {
            break;
        }
    }
    let final_gain = if cur.cards != deck.cards {
        progress.set_stage("checking the result on fresh games");
        let g = compare(
            deck,
            std::slice::from_ref(&cur),
            db,
            opp,
            rules,
            plan.confirm_games,
            plan.seed ^ 0xF1A1,
            progress,
        )[0];
        if progress.cancelled() {
            return None;
        }
        Some(g)
    } else {
        None
    };
    // The deck changes only when the whole result holds on games no round chose it on.
    let best = if final_gain.is_some_and(|g| g.score.z() >= 2.0) {
        cur
    } else {
        deck.clone()
    };
    Some(crate::optimize::OptReport {
        start: deck.clone(),
        best,
        steps,
        final_gain,
        table_decks: opp.table.len(),
        table_weight: opp.table_weight,
        notes,
        seconds: t0.elapsed().as_secs_f32(),
    })
}

/// Short fingerprints of everything Deep optimise reads (rules without the data folder's
/// path, pool, deck, card data, opponents), to check that two installs (the desktop app
/// and the web app's workers) give it the same inputs.
pub fn inputs_digest(
    deck: &Deck,
    db: &CardDb,
    coll: &Collection,
    rules: &Rules,
    opp: &Opponents,
) -> String {
    fn h(s: &str) -> u64 {
        s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |a, b| {
            (a ^ b as u64).wrapping_mul(0x100_0000_01b3)
        })
    }
    let mut r = rules.clone();
    r.data_dir = None;
    let preps = |v: &[crate::playtest::Prepared]| {
        h(&v.iter()
            .map(|p| format!("{:?}{}{}", p.cards, p.ai_flags, p.ai_profile))
            .collect::<String>())
    };
    format!(
        "rules {:x} pool {:x} deck {:x} cards {:x} values {}+{} table {}:{:x} league {}:{:x} weight {}",
        h(&format!("{r:?}")),
        h(&format!("{:?}", coll.counts)),
        h(&format!("{:?}", deck.cards)),
        h(&format!("{:?}", db.cards)),
        db.sim_values.shipped.len(),
        db.sim_values.rows.len(),
        opp.table.len(),
        preps(&opp.table),
        opp.league.len(),
        preps(&opp.league),
        opp.table_weight
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The web build splits Deep optimise's games over its workers (`lab::farm`): the
    /// report must be the same as from one process (the engine itself plays the same games
    /// in wasm: research/tools/wasm_games.sh).
    #[test]
    fn deep_optimise_split_over_workers_gives_the_same_report() {
        use crate::card::Card;
        use crate::playtest::Prepared;
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = CardDb::load(&dir.join("cards.json")).unwrap();
        let rules = Rules::default();
        let all = Collection::new(
            std::path::PathBuf::new(),
            db.cards.iter().map(|c| (c.name.clone(), 1)).collect(),
        );
        let cmds: Vec<&Card> = db.cards.iter().filter(|c| c.can_be_commander()).collect();
        let deck = crate::analysis::autobuild(cmds[0], &db, &all, &rules, None, None).0;
        let league: Vec<Prepared> = cmds[1..4]
            .iter()
            .map(|c| {
                Prepared::new(
                    &crate::analysis::autobuild(c, &db, &all, &rules, None, None).0,
                    &db,
                )
            })
            .collect();
        let opp = Opponents {
            table: Vec::new(),
            league,
            table_weight: crate::optimize::DEFAULT_TABLE_WEIGHT,
        };
        let plan = Plan {
            variants: 50,
            games: 16,
            bench: 8,
            confirm_games: 200,
            ..Plan::default()
        };
        let go = || {
            let mut r = optimize(&deck, &db, &all, &rules, &opp, &plan, 1, &Progress::new());
            if let Some(r) = r.as_mut() {
                r.seconds = 0.0;
            }
            format!("{:?}", r)
        };
        let one = go();
        assert!(one.starts_with("Some"), "{one}");
        assert_eq!(crate::playtest::lab::farm::simulate(3, go), one);
    }

    #[test]
    fn solve_matches_a_known_system() {
        let k = vec![vec![4.0, 1.0], vec![1.0, 3.0]];
        let x = solve(&k, 0.0, &[1.0, 2.0]);
        assert!((4.0 * x[0] + x[1] - 1.0).abs() < 1e-9);
        assert!((x[0] + 3.0 * x[1] - 2.0).abs() < 1e-9);
    }

    /// Synthetic designs with planted card values (and a planted pair): the fit recovers the
    /// values, uses pairs only when there is one, and the search finds the planted swaps.
    fn planted(pair: f32) -> (Design, Vec<Obs>) {
        let design = Design::spells((0..20).map(|i| format!("c{}", i)).collect(), 10);
        // Deck cards 0 and 1 are weak (-2 when kept = +2 when cut); bench 10 and 11 strong.
        let worth = |i: usize| match i {
            0 | 1 => 2.0,
            10 => 3.0,
            11 => 2.5,
            _ => 0.0,
        };
        let mut rng = Rng::new(7);
        let mut obs = Vec::new();
        for _ in 0..400 {
            let mut ins: Vec<usize> = (0..10).collect();
            let mut bench: Vec<usize> = (10..20).collect();
            rng.shuffle(&mut ins);
            rng.shuffle(&mut bench);
            let r = 1 + (rng.next() % 4) as usize;
            let (o, a) = (ins[..r].to_vec(), bench[..r].to_vec());
            let mut g: f32 = o.iter().chain(&a).map(|&i| worth(i)).sum();
            if a.contains(&12) && a.contains(&13) {
                g += pair;
            }
            // Noise of about 1 point.
            let u = (rng.next() % 1000) as f32 / 1000.0 - 0.5;
            let v = (rng.next() % 1000) as f32 / 1000.0 - 0.5;
            g += 1.7 * (u + v);
            obs.push(Obs {
                out: o,
                add: a,
                gain: g,
                se: 1.0,
            });
        }
        (design, obs)
    }

    #[test]
    fn recovers_planted_values_without_pairs() {
        let (design, obs) = planted(0.0);
        let m = Model::fit(&design, &obs, 5);
        let s = m.singles(&design);
        assert!(s[10] > 2.0 && s[11] > 1.6, "{:?}", s);
        assert!(s[0] < -1.3 && s[1] < -1.3, "{:?}", s);
        assert!(s[5].abs() < 0.7 && s[15].abs() < 0.7, "{:?}", s);
        assert!(m.cv_mse < 0.5 * m.var);
    }

    #[test]
    fn a_planted_pair_is_used() {
        let (design, obs) = planted(8.0);
        let m = Model::fit(&design, &obs, 5);
        assert!(m.gamma > 0.0, "pairs not chosen");
        assert!(m.cv_mse < m.cv_mse_cards);
        let p = m.pair(&design, 12, 13);
        assert!(p > 2.0, "pair {}", p);
    }

    #[test]
    fn uncertainty_is_zero_at_the_deck_and_grows_away() {
        let (design, obs) = planted(0.0);
        let m = Model::fit(&design, &obs, 5);
        let zero = vec![0.0f32; 20];
        assert!(m.stderr(&zero) < 1e-6);
        let one = design.z(&[0], &[10]);
        let far = design.z(&[0, 1, 2, 3, 4, 5, 6, 7], &[10, 11, 12, 13, 14, 15, 16, 17]);
        assert!(m.stderr(&one) > 0.0 && m.stderr(&far) > m.stderr(&one));
    }
}
