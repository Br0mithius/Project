//! Look-ahead: a bot tries its candidate moves on copies of the game, plays each on with the
//! ordinary bots, and takes the one that comes out best (`ai::exp::LOOKAHEAD`, off by
//! default). Hidden cards are dealt afresh before every try (`Game::hide_from`), so it knows
//! no more than the seat does, and every candidate meets the same deals.
use super::ai;
use super::copy::Until;
use super::state::Game;

/// How a search is run.
#[derive(Debug, Clone, Copy)]
pub struct Config {
    /// Deals tried for every candidate.
    pub deals: u32,
    /// Moves weighed, the bot's own included.
    pub width: usize,
    /// Rounds played on before the board is scored: 1 stops at the start of the seat's next
    /// turn, 2 a round later.
    pub rounds: u32,
}

/// `exp::LOOKAHEAD`.
pub const QUICK: Config = Config {
    deals: 4,
    width: 8,
    rounds: 1,
};
/// `exp::LOOKAHEAD_DEEP`.
pub const DEEP: Config = Config {
    deals: 8,
    width: 8,
    rounds: 2,
};

/// From this deal on, a move clearly behind the best so far isn't tried any more. (On 430
/// scored decisions this kept the whole gain for about 60% of the tries.)
const RACE: u32 = 2;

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
pub fn deal_seed(g: &Game, p: usize, k: u32) -> u64 {
    let mut z = (g.tick << 20) ^ ((g.next_id as u64) << 40) ^ ((p as u64) << 16) ^ k as u64;
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The candidate (0..`n`; 0 is the bot's own move) that does best for `p`, `make` doing
/// candidate `k` on a copy.
pub fn best(g: &Game, p: usize, n: usize, cfg: Config, make: impl Fn(&mut Game, usize)) -> usize {
    if n < 2 || cfg.deals < 2 {
        return 0;
    }
    let until = match cfg.rounds {
        1 => Until::TurnOf(p),
        // (Turns to come after this one.)
        r => Until::Turns(r * g.alive_count() as u32 - 1),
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
        if k + 1 >= RACE {
            let top = live.iter().map(|x| stat(x, deals).0).fold(0.0, f64::max);
            live.retain(|x| {
                let (mean, se) = stat(x, deals);
                mean + se.max(0.004) >= top
            });
            if live.is_empty() {
                return 0;
            }
        }
    }
    let mut best = (0, 0.0);
    for x in &live {
        let (mean, se) = stat(x, deals);
        if mean > best.1 && mean > se {
            best = (x.0, mean);
        }
    }
    best.0
}

thread_local! {
    static ON_THE_WAY: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) };
}

/// `Until::Past`: notes `p`'s chance to win as the board shows it now.
pub(super) fn seen_on_the_way(g: &Game, p: usize) {
    ON_THE_WAY.set(Some(chance(g, p)));
}

/// Every candidate on every deal, `[deal][candidate]`, for training (`learned::teach`): first
/// `p`'s chance after `rounds` rounds, in 1024ths, then, from the same games played to their
/// end, who won (1 or 0). The deals aren't the ones `best` tries.
pub fn table(
    g: &Game,
    p: usize,
    n: usize,
    deals: u32,
    rounds: u32,
    make: impl Fn(&mut Game, usize),
) -> Vec<Vec<f64>> {
    let until = Until::Past(rounds * g.alive_count() as u32 - 1, p);
    let mut c = g.copy();
    let (mut way, mut end) = (Vec::new(), Vec::new());
    for k in 0..deals {
        let seed = deal_seed(g, p, k + 1000);
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for m in 0..n {
            ON_THE_WAY.set(None);
            let won = score(g, &mut c, p, m, seed, until, &make);
            a.push(ON_THE_WAY.get().map_or(won, |x| (x as f64 * 1024.0).round() / 1024.0));
            b.push(won);
        }
        way.push(a);
        end.push(b);
    }
    way.append(&mut end);
    way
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
        let table = |g: &Game| -> Vec<[f64; 2]> {
            let (p, mut c) = (g.active, g.copy());
            (0..4)
                .map(|k| [0, 1].map(|m| score(g, &mut c, p, m, deal_seed(g, p, k), until, &make)))
                .collect()
        };
        let (mut told_apart, mut seen) = (0, 0);
        for m in mains.iter().step_by(3) {
            let p = m.active;
            let mut other = m.copy();
            let mut rng = Rng::new(99);
            for (o, pl) in other.players.iter_mut().enumerate() {
                let n = pl.hand.len();
                if o != p {
                    pl.library.extend(std::mem::take(&mut pl.hand));
                }
                rng.shuffle(&mut pl.library);
                if o != p {
                    pl.hand = pl.library.split_off(pl.library.len() - n);
                }
            }
            let scores = table(m);
            assert_eq!(scores, table(&other));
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

    /// The table's first half is what stopping after those rounds shows, the second who won.
    #[test]
    fn the_table_plays_on_to_the_end() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let make = |c: &mut Game, m: usize| {
            if m == 1 {
                c.end_main_phase()
            }
        };
        let (mut won, mut over) = (0.0, 0);
        for m in g.mains.take().unwrap().iter().step_by(5) {
            let p = m.active;
            let t = table(m, p, 2, 2, 1, make);
            let mut c = m.copy();
            for (k, seed) in [0, 1].map(|k| (k, deal_seed(m, p, k as u32 + 1000))) {
                for a in 0..2 {
                    let until = Until::Turns(m.alive_count() as u32 - 1);
                    let stopped = score(m, &mut c, p, a, seed, until, &make);
                    let end = score(m, &mut c, p, a, seed, Until::GameOver, &make);
                    assert_eq!(t[k][a], (stopped as f32 as f64 * 1024.0).round() / 1024.0);
                    assert_eq!(t[2 + k][a], end);
                    won += end;
                    over += 1;
                }
            }
        }
        assert!(won > 0.0 && won < over as f64, "{won} of {over}");
    }

    /// With its switch on a bot looks ahead and sometimes changes its mind; with it off
    /// (the default) it never does.
    #[test]
    fn only_a_seat_with_the_switch_looks_ahead() {
        let d = deck();
        let one = |seed, flags| {
            let mut g = start(&d);
            g.reshuffle(seed, None);
            g.players[1].ai_flags = flags;
            g.log = Some(Vec::new());
            play(&mut g);
            let log = g.log.take().unwrap();
            log.into_iter().filter(|l| l.contains(" looks ahead: ")).collect::<Vec<_>>()
        };
        let told = |flags| (0..20).flat_map(|seed| one(seed, flags)).collect::<Vec<_>>();
        assert_eq!(told(0), Vec::<String>::new());
        for bit in [ai::exp::LOOKAHEAD, ai::exp::LOOKAHEAD_DEEP] {
            let l = told(bit);
            assert!(!l.is_empty() && l.iter().all(|x| x.contains("AI P1 looks ahead")), "{l:?}");
        }
    }
}
