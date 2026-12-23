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
    /// From this deal on, a move clearly behind the best so far isn't tried any more
    /// (0: every move gets every deal).
    pub race: u32,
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
        // (Turns to come after this one, so to the end of the round after next.)
        -3 => Until::Turns(2 * g.alive_count() as u32 - 1),
        t => Until::Turns(t.unsigned_abs()),
    };
    // The other moves still in the race, with their lead over the bot's move, deal by deal:
    // sum and sum of squares.
    let mut live: Vec<(usize, f64, f64)> = (1..n).map(|m| (m, 0.0, 0.0)).collect();
    let mut c = g.copy();
    let mut deals = 0.0;
    // Mean lead and its standard error after `d` deals.
    let stat = |&(_, sum, sq): &(usize, f64, f64), d: f64| {
        let mean = sum / d;
        (mean, ((sq / d - mean * mean).max(0.0) / (d - 1.0)).sqrt())
    };
    for k in 0..cfg.deals {
        let seed = deal_seed(g, p, k);
        let own = score(g, &mut c, p, 0, seed, until, &make);
        for (m, sum, sq) in live.iter_mut() {
            let v = score(g, &mut c, p, *m, seed, until, &make) - own;
            *sum += v;
            *sq += v * v;
        }
        deals += 1.0;
        if cfg.race > 0 && k + 1 >= cfg.race.max(2) {
            let top = live.iter().map(|x| stat(x, deals).0).fold(0.0, f64::max);
            live.retain(|x| {
                let (mean, se) = stat(x, deals);
                mean + se.max(0.004) >= top
            });
            if live.is_empty() {
                return (0, 0.0);
            }
        }
    }
    let mut best = (0, 0.0);
    for x in &live {
        let (mean, se) = stat(x, deals);
        if mean > best.1 && mean > cfg.z as f64 * se {
            best = (x.0, mean);
        }
    }
    (best.0, best.1 as f32)
}

/// How candidate `m` turns out for `p` on one deal, 0 to 1 (`c`: a copy to play it on).
fn score<'a>(
    g: &Game<'a>,
    c: &mut Game<'a>,
    p: usize,
    m: usize,
    seed: u64,
    until: Until,
    make: &impl Fn(&mut Game, usize),
) -> f64 {
    g.copy_into(c);
    c.hide_from(p, seed);
    make(c, m);
    match c.play_on(until) {
        Some(w) => f64::from(w == p),
        None => chance(c, p) as f64,
    }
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
                .map(|m| score(g, &mut c, p, m, deal_seed(g, p, k), until, make) as f32)
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::copy::tests::{deck, start};
    use super::super::play;
    use super::*;
    use crate::analysis::Rng;

    /// A search can't see the opponents' hands or the order of any library: with those
    /// cards changed around under it, every score stays the same.
    #[test]
    fn a_search_sees_no_hidden_card() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        let make = |c: &mut Game, m: usize| {
            if m == 1 {
                c.end_main_phase()
            }
        };
        let until = Until::Turns(4);
        let (mut told_apart, mut seen) = (0, 0);
        for m in mains.iter().step_by(3) {
            let p = m.active;
            let mut other = m.copy();
            let mut rng = Rng::new(99);
            for (o, pl) in other.players.iter_mut().enumerate() {
                let n = pl.hand.len();
                if o != p {
                    pl.library.append(&mut pl.hand);
                }
                rng.shuffle(&mut pl.library);
                if o != p {
                    pl.hand = pl.library.split_off(pl.library.len() - n);
                }
            }
            let scores = table(m, p, 2, (0, 4), until, &make);
            assert_eq!(scores, table(&other, p, 2, (0, 4), until, &make));
            told_apart += u32::from(scores.iter().any(|r| r[0] != r[1]));
            // (Without the new deal the change does show.)
            let real = |g: &Game| {
                let mut c = g.copy();
                (c.play_on(until), chance(&c, p))
            };
            seen += u32::from(real(m) != real(&other));
        }
        assert!(told_apart > 0 && seen > 0, "{told_apart} {seen}");
    }
}
