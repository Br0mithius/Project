//! Look-ahead: a bot tries its candidate moves on copies of the game, plays each on with the
//! ordinary bots, and takes the one that comes out best (`ai::exp::LOOKAHEAD`, off by
//! default). Hidden cards are dealt afresh before every try (`Game::hide_from`), so it knows
//! no more than the seat does, and every candidate meets the same deals.
use super::ai;
use super::copy::Until;
use super::state::Game;

/// How a search is run. The numbers come from the environment while it is an experiment.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Deals tried for every candidate.
    pub deals: u32,
    /// Moves weighed, the bot's own included.
    pub width: usize,
    /// Turns played on after this one before the board is scored; 0 plays the game out, -1
    /// stops at the end of this turn, -2 at the start of the seat's next turn.
    pub turns: i32,
    /// A move replaces the bot's own only if its mean lead is this many standard errors.
    pub z: f32,
}

/// `p`'s chance to win from here as the board shows it: the win predictor's log-odds over
/// the players still in.
pub fn chance(g: &Game, p: usize) -> f32 {
    if !g.players[p].alive {
        return 0.0;
    }
    let mine = ai::win_odds(g, p);
    let all: f32 = (0..g.players.len())
        .filter(|&o| g.players[o].alive)
        .map(|o| (ai::win_odds(g, o) - mine).exp())
        .sum();
    1.0 / all
}

/// A seed for deal `k` of this decision. (The game's own random numbers stay untouched, so a
/// search that keeps the bot's move changes nothing.)
fn deal_seed(g: &Game, p: usize, k: u32) -> u64 {
    let mut z = (g.tick << 20) ^ ((g.next_id as u64) << 40) ^ ((p as u64) << 16) ^ k as u64;
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The candidate (0..`n`; 0 is the bot's own move) that does best for `p` and its mean lead over the bot's, `make` doing
/// candidate `k` on a copy.
pub fn best(g: &Game, p: usize, n: usize, cfg: Config, make: impl Fn(&mut Game, usize)) -> (usize, f32) {
    if n < 2 || cfg.deals < 2 {
        return (0, 0.0);
    }
    let until = match cfg.turns {
        0 => Until::GameOver,
        -1 => Until::TurnEnd,
        -2 => Until::TurnOf(p),
        t => Until::Turns(t.unsigned_abs()),
    };
    // Each candidate's lead over the bot's move, deal by deal: sum and sum of squares.
    let mut lead = vec![(0.0f64, 0.0f64); n];
    let mut c = g.copy();
    for k in 0..cfg.deals {
        let seed = deal_seed(g, p, k);
        let mut own = 0.0;
        for (m, l) in lead.iter_mut().enumerate() {
            g.copy_into(&mut c);
            c.hide_from(p, seed);
            make(&mut c, m);
            let v = match c.play_on(until) {
                Some(w) => f64::from(w == p),
                None => chance(&c, p) as f64,
            };
            if m == 0 {
                own = v;
            }
            l.0 += v - own;
            l.1 += (v - own) * (v - own);
        }
    }
    let d = cfg.deals as f64;
    let mut best = (0, 0.0);
    for (m, &(sum, sq)) in lead.iter().enumerate().skip(1) {
        let mean = sum / d;
        let se = ((sq / d - mean * mean).max(0.0) / (d - 1.0)).sqrt();
        if mean > best.1 && mean > cfg.z as f64 * se {
            best = (m, mean);
        }
    }
    (best.0, best.1 as f32)
}

/// (Experiment) What each of `n` candidates scores on `deals` deals from number `from` on,
/// played on to `until`: a row per deal.
pub fn table(
    g: &Game,
    p: usize,
    n: usize,
    (from, deals): (u32, u32),
    until: Until,
    make: &impl Fn(&mut Game, usize),
) -> Vec<Vec<f32>> {
    let mut c = g.copy();
    (from..from + deals)
        .map(|k| {
            (0..n)
                .map(|m| {
                    g.copy_into(&mut c);
                    c.hide_from(p, deal_seed(g, p, k));
                    make(&mut c, m);
                    match c.play_on(until) {
                        Some(w) => f32::from(w == p),
                        None => chance(&c, p),
                    }
                })
                .collect()
        })
        .collect()
}
