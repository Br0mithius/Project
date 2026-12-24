//! "What should I play?" (Play tab): every play the person could make now is tried on copies
//! of the game, the bots play each one on to the start of the person's next turn, and the win
//! predictor scores how it stands there.
//!
//! What the person can't see is dealt again before every try (`Game::hide_from`): the
//! opponents' hands and the order of every library. So the hint knows which cards are in each
//! deck, but not where they are. Every play meets the same deals, which makes a few dozen of
//! them enough to compare.
use super::copy::Until;
use super::human::{Ask, Report, inspect_at};
use super::compile::T_LAND;
use super::state::Game;
use super::{ai, search};
use crate::db::CardDb;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Deals tried for every play at most.
pub const DEALS: u32 = 64;
/// Rounds each try is played on for.
pub const ROUNDS: u32 = 1;
/// From this many deals on, a play clearly behind the best isn't tried any more.
const RACE: usize = 4;
/// Plays whose chances to win differ by less than this are as good as each other.
const SAME: f32 = 0.005;

/// How one try ended, seen from the person's seat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Outcome {
    /// The chance to win from there, 0 to 1.
    pub chance: f32,
    pub won: bool,
    pub lost: bool,
    /// Opponents still in the game, and the worth of what they have on the table.
    pub foes: f32,
    pub their_board: f32,
    /// The person's own: life, cards in hand, lands, creature power, worth of the other
    /// permanents and creatures.
    pub life: f32,
    pub hand: f32,
    pub lands: f32,
    pub power: f32,
    pub board: f32,
}

/// What is weighed: one of the menu's actions, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Play {
    Act(usize),
    /// Nothing more in this main phase.
    Stop,
    /// The bot plays the phase: not shown, but it settles what is too close to call.
    Bot,
}

/// The tries of some deals: what each play came to, None where it wasn't tried.
pub type Tries = Vec<(u32, Vec<Option<Outcome>>)>;

/// The plays weighed at `ask`, with the words shown for each. Actions that can't be paid for
/// are left out, and only the first of several with the same words (two copies of a card).
pub fn plays(ask: &Ask) -> Vec<(Play, String)> {
    let Ask::Act { actions, window: false, .. } = ask else {
        return Vec::new();
    };
    let mut v: Vec<(Play, String)> = Vec::new();
    for (i, a) in actions.iter().enumerate() {
        if (a.payable || a.auto_ok) && !v.iter().any(|x| x.1 == a.label) {
            v.push((Play::Act(i), a.label.clone()));
        }
    }
    if v.is_empty() {
        return v;
    }
    v.push((Play::Stop, "Nothing more this phase".into()));
    v.push((Play::Bot, "the bot's turn".into()));
    v
}

fn outcome(g: &Game, p: usize, end: Option<usize>) -> Outcome {
    let me = &g.players[p];
    let won = end == Some(p);
    let lost = !won && (end.is_some() || !me.alive);
    let mut o = Outcome {
        chance: if won {
            1.0
        } else if lost {
            0.0
        } else {
            search::chance(g, p)
        },
        won,
        lost,
        life: me.life as f32,
        hand: me.hand.len() as f32,
        foes: (0..g.players.len()).filter(|&q| q != p && g.players[q].alive).count() as f32,
        ..Default::default()
    };
    for (i, x) in g.perms.iter().enumerate() {
        let mine = x.ctrl as usize == p;
        if x.is(T_LAND) && mine {
            o.lands += 1.0;
        }
        if x.is(T_LAND) && !x.is_creature() || !g.players[x.ctrl as usize].alive {
            continue;
        }
        let v = ai::perm_value(g, i);
        if mine {
            o.board += v;
            if x.is_creature() {
                o.power += x.p.max(0) as f32;
            }
        } else {
            o.their_board += v;
        }
    }
    o
}

/// Tries `plays` at the main phase question the answers so far lead to, on the deals `idx`,
/// until `deadline` or `cancel`. `done` counts the tries. Each is played on for `rounds`
/// rounds: 1 stops at the start of the person's next turn.
#[allow(clippy::too_many_arguments)]
pub fn tries(
    report: &Report,
    db: &CardDb,
    plays: &[(Play, String)],
    rounds: u32,
    idx: impl Iterator<Item = u32>,
    deadline: Option<web_time::Instant>,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
) -> Tries {
    let seat = report.setup.seat;
    let out: Rc<RefCell<Tries>> = Default::default();
    let found = out.clone();
    let idx: Vec<u32> = idx.collect();
    let plays: Vec<Play> = plays.iter().map(|x| x.0).collect();
    let run = move |g: &Game| {
        *found.borrow_mut() = on_copies(g, seat, &plays, rounds, &idx, deadline, &done, &cancel);
    };
    inspect_at(&report.setup, db, &report.answers, report.answers.len(), Box::new(run));
    out.take()
}

/// `tries` at the position `g`, `seat`'s main phase.
#[allow(clippy::too_many_arguments)]
fn on_copies(
    g: &Game,
    seat: usize,
    plays: &[Play],
    rounds: u32,
    idx: &[u32],
    deadline: Option<web_time::Instant>,
    done: &AtomicUsize,
    cancel: &AtomicBool,
) -> Tries {
    let acts = g.human_actions(seat, true);
    let mut rows: Tries = Vec::new();
    let mut c = g.copy();
    let mut live = vec![true; plays.len()];
    for &d in idx {
        let mut row = vec![None; plays.len()];
        for (m, play) in plays.iter().enumerate() {
            if !live[m] {
                continue;
            }
            if cancel.load(Relaxed) || deadline.is_some_and(|t| web_time::Instant::now() >= t) {
                // (Half a deal says nothing.)
                return rows;
            }
            g.copy_into(&mut c);
            c.hide_from(seat, search::deal_seed(g, seat, d));
            let ok = match *play {
                Play::Act(i) => acts.get(i).is_some_and(|a| c.try_act(seat, a.1)),
                Play::Stop => {
                    c.end_main_phase();
                    true
                }
                Play::Bot => true,
            };
            if !ok {
                // The bots can't do this one: nothing to say about it.
                live[m] = false;
                continue;
            }
            let end = c.play_on(match rounds {
                1 => Until::TurnOf(seat),
                // (Turns to come after this one.)
                r => Until::Turns(r * g.alive_count() as u32 - 1),
            });
            row[m] = Some(outcome(&c, seat, end));
            done.fetch_add(1, Relaxed);
            #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
            crate::webjobs::tick();
        }
        rows.push((d, row));
        if rows.len() >= RACE {
            for (m, l) in live.iter_mut().enumerate() {
                *l = *l && in_the_race(&rows, plays, m);
            }
        }
    }
    rows
}

/// `tries` on every core of this computer, on the first `deals` deals.
pub fn tries_on_all_cores(
    report: &Report,
    db: &CardDb,
    plays: &[(Play, String)],
    deals: u32,
    deadline: Option<web_time::Instant>,
    done: Arc<AtomicUsize>,
    cancel: Arc<AtomicBool>,
) -> Tries {
    let n = crate::par::available_parallelism().map_or(1, |n| n.get());
    crate::par::scope(|s| {
        let hs: Vec<_> = (0..n)
            .map(|t| {
                let (done, cancel) = (done.clone(), cancel.clone());
                s.spawn(move || {
                    let idx = (t as u32..deals).step_by(n);
                    tries(report, db, plays, ROUNDS, idx, deadline, done, cancel)
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    })
}

/// How much better play `a` did than play `b` on the deals both were tried on: the mean, its
/// standard error and the number of deals.
fn lead(t: &Tries, a: usize, b: usize) -> (f32, f32, usize) {
    let v: Vec<f32> = t
        .iter()
        .filter_map(|(_, r)| Some(r[a]?.chance - r[b]?.chance))
        .collect();
    let n = v.len() as f32;
    if v.len() < 2 {
        return (0.0, f32::INFINITY, v.len());
    }
    let mean = v.iter().sum::<f32>() / n;
    let var = v.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / (n - 1.0);
    (mean, (var / n).sqrt(), v.len())
}

/// The mean chance of play `m` over its deals.
fn mean(t: &Tries, m: usize) -> f32 {
    let v: Vec<f32> = t.iter().filter_map(|(_, r)| Some(r[m]?.chance)).collect();
    v.iter().sum::<f32>() / v.len().max(1) as f32
}

/// The play that did best among those tried on the most deals (a play dropped early has a mean
/// over other deals).
fn top(t: &Tries, plays: &[Play]) -> Option<usize> {
    let n = |m: usize| t.iter().filter(|(_, r)| r[m].is_some()).count();
    let shown: Vec<usize> =
        (0..plays.len()).filter(|&m| plays[m] != Play::Bot && n(m) > 0).collect();
    let most = shown.iter().map(|&m| n(m)).max()?;
    shown
        .into_iter()
        .filter(|&m| 2 * n(m) > most)
        .max_by(|&a, &b| mean(t, a).total_cmp(&mean(t, b)))
}

fn in_the_race(t: &Tries, plays: &[Play], m: usize) -> bool {
    let Some(best) = top(t, plays) else { return true };
    let (gap, se, _) = lead(t, best, m);
    plays[m] == Play::Bot || m == best || gap <= (2.0 * se).max(SAME)
}

/// What the tries come to.
#[derive(Debug, Clone, PartialEq)]
pub struct Verdict {
    /// The play to make (its place in `plays`).
    pub best: usize,
    /// Others that came out about as well, best first.
    pub close: Vec<usize>,
    /// Why, in a few words: against which play, and what comes out better.
    pub why: Option<(usize, String)>,
    /// Each play tried and its chance to win, best first.
    pub chances: Vec<(usize, f32)>,
    pub deals: usize,
}

/// Reads the tries; None if there are too few of them.
pub fn verdict(plays: &[(Play, String)], t: &Tries) -> Option<Verdict> {
    let kinds: Vec<Play> = plays.iter().map(|x| x.0).collect();
    if t.len() < 2 {
        return None;
    }
    let first = top(t, &kinds)?;
    let near = |a: usize, m: usize| {
        let (gap, se, n) = lead(t, a, m);
        n >= 2 && gap <= (2.0 * se).max(SAME)
    };
    let mut best = first;
    // Of plays too close to tell apart, the one the bot itself would make: the one that goes
    // as its own turn does.
    if let Some(bot) = kinds.iter().position(|k| *k == Play::Bot) {
        let off = |m: usize| {
            let v: Vec<f32> = t
                .iter()
                .filter_map(|(_, r)| Some((r[m]?.chance - r[bot]?.chance).abs()))
                .collect();
            v.iter().sum::<f32>() / v.len().max(1) as f32
        };
        let own = (0..kinds.len())
            .filter(|&m| m != bot && lead(t, first, m).2 >= 2)
            .min_by(|&a, &b| off(a).total_cmp(&off(b)));
        if let Some(m) = own.filter(|&m| off(m) < SAME) {
            let (gap, se, _) = lead(t, first, m);
            if gap <= se.max(SAME) {
                best = m;
            }
        }
    }
    let mut chances: Vec<(usize, f32)> = (0..kinds.len())
        .filter(|&m| kinds[m] != Play::Bot && t.iter().any(|(_, r)| r[m].is_some()))
        // (On the deals both were tried on, so that the numbers compare.)
        .map(|m| (m, (mean(t, best) - if m == best { 0.0 } else { lead(t, best, m).0 }).clamp(0.0, 1.0)))
        .collect();
    chances.sort_by(|a, b| (b.1.total_cmp(&a.1)).then((b.0 == best).cmp(&(a.0 == best))));
    let close: Vec<usize> =
        chances.iter().map(|x| x.0).filter(|&m| m != best && near(first, m)).collect();
    // Why this one: against the best of those clearly behind it.
    let why = chances
        .iter()
        .map(|x| x.0)
        .find(|&m| m != best && !close.contains(&m))
        .and_then(|m| Some((m, why(t, best, m)?)));
    Some(Verdict { best, close, why, chances, deals: t.len() })
}

/// What sets play `a` apart from play `b` by the start of the person's next turn: the
/// difference that counts most. None if nothing stands out.
fn why(t: &Tries, a: usize, b: usize) -> Option<String> {
    let both: Vec<(Outcome, Outcome)> =
        t.iter().filter_map(|(_, r)| Some((r[a]?, r[b]?))).collect();
    let n = both.len().max(1) as f32;
    let d = |f: fn(&Outcome) -> f32| both.iter().map(|(x, y)| f(x) - f(y)).sum::<f32>() / n;
    let won = 100.0 * d(|o| f32::from(o.won));
    let lost = 100.0 * d(|o| f32::from(o.lost));
    if won > 5.0 {
        return Some(format!("you win before your next turn in {:.0}% more of the tries", won));
    }
    if lost < -5.0 {
        return Some(format!("you are knocked out before your next turn in {:.0}% fewer of the tries", -lost));
    }
    if d(|o| o.foes) < -0.1 {
        return Some("an opponent is knocked out more often".into());
    }
    let some = |x: f32, one: &str, many: &str| {
        if x < 1.5 { format!("about one more {}", one) } else { format!("about {:.0} more {}", x, many) }
    };
    let (power, life) = (d(|o| o.power), d(|o| o.life));
    let (hand, lands) = (d(|o| o.hand), d(|o| o.lands));
    // Each with a rough size: 1 is about what a card is worth.
    let all = [
        (power / 3.0, format!("{} on your creatures", some(power, "power", "power"))),
        (d(|o| o.board) / 3.0, "more on your side of the table".to_string()),
        (-d(|o| o.their_board) / 3.0, "less on your opponents' side of the table".to_string()),
        (life / 5.0, format!("about {:.0} more life", life)),
        (hand, some(hand, "card in hand", "cards in hand")),
        (lands, some(lands, "land", "lands")),
    ];
    all.into_iter().filter(|x| x.0 >= 0.3).max_by(|x, y| x.0.total_cmp(&y.0)).map(|x| x.1)
}

#[cfg(test)]
mod tests {
    use super::super::copy::tests::{deck, start};
    use super::super::play;
    use super::*;
    use crate::analysis::Rng;

    /// What `p` may do at `g`, as the Play tab asks it.
    fn menu(g: &Game, p: usize) -> Vec<(Play, String)> {
        let actions = g.human_actions(p, true).into_iter().map(|a| a.0).collect();
        plays(&Ask::Act { phase: "Main phase 1".into(), actions, window: false, suggested: None })
    }

    fn try_all(g: &Game, p: usize, deals: u32) -> Tries {
        let kinds: Vec<Play> = menu(g, p).iter().map(|x| x.0).collect();
        let idx: Vec<u32> = (0..deals).collect();
        on_copies(g, p, &kinds, ROUNDS, &idx, None, &Default::default(), &Default::default())
    }

    /// The hint can't see the opponents' hands or the order of any library: with those cards
    /// changed around under it, every try comes out the same.
    #[test]
    fn a_play_hint_sees_no_hidden_card() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        let (mut told_apart, mut seen) = (0, 0);
        for m in mains.iter().step_by(3).filter(|m| !menu(m, m.active).is_empty()) {
            let p = m.active;
            let mut other = m.copy();
            let mut rng = Rng::new(7);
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
            let t = try_all(m, p, 3);
            assert_eq!(t, try_all(&other, p, 3));
            told_apart += u32::from(t.iter().any(|(_, r)| r.iter().flatten().any(|o| Some(*o) != r[0])));
            // (Without the new deal the change does show.)
            let real = |g: &Game| {
                let mut c = g.copy();
                (c.play_on(Until::TurnOf(p)), search::chance(&c, p))
            };
            seen += u32::from(real(m) != real(&other));
        }
        assert!(told_apart > 0 && seen > 0, "{told_apart} {seen}");
    }

    /// A menu of `n` plays, "nothing more" and the bot's own turn.
    fn names(n: usize) -> Vec<(Play, String)> {
        let mut v: Vec<_> = (0..n).map(|i| (Play::Act(i), format!("play {i}"))).collect();
        v.push((Play::Stop, "nothing more".into()));
        v.push((Play::Bot, "the bot".into()));
        v
    }

    /// Ten deals, every play's chance given (they swing together from deal to deal).
    fn deals(chance: &[f32]) -> Tries {
        (0..10)
            .map(|d| {
                let swing = if d % 2 == 0 { 0.1 } else { -0.1 };
                let one = |c: &f32| Some(Outcome { chance: c + swing, ..Default::default() });
                (d, chance.iter().map(one).collect())
            })
            .collect()
    }

    #[test]
    fn a_play_clearly_ahead_is_the_hint() {
        let v = verdict(&names(2), &deals(&[0.3, 0.5, 0.2, 0.3])).unwrap();
        assert_eq!((v.best, v.close.len(), v.deals), (1, 0, 10));
        assert_eq!(v.chances.iter().map(|x| x.0).collect::<Vec<_>>(), [1, 0, 2]);
        // Doing nothing more can be the best play too.
        assert_eq!(verdict(&names(2), &deals(&[0.3, 0.2, 0.5, 0.3])).unwrap().best, 2);
    }

    #[test]
    fn plays_as_good_as_each_other_are_too_close_to_call() {
        let v = verdict(&names(2), &deals(&[0.401, 0.4, 0.2, 0.3])).unwrap();
        assert_eq!((v.best, v.close.clone()), (0, vec![1]));
        // The bot's own play of the two leads.
        let v = verdict(&names(2), &deals(&[0.401, 0.4, 0.2, 0.4])).unwrap();
        assert_eq!((v.best, v.close.clone()), (1, vec![0]));
        // A lead that comes and goes from deal to deal is no lead.
        let mut t = deals(&[0.4, 0.4, 0.1, 0.3]);
        for (d, r) in t.iter_mut() {
            r[0].as_mut().unwrap().chance += if *d % 3 == 0 { 0.2 } else { -0.05 };
        }
        assert_eq!(verdict(&names(2), &t).unwrap().close.len(), 1);
    }

    /// "Nothing more this phase" ends the phase: with a land in hand it isn't played before
    /// combat, where the bot's own turn plays it.
    #[test]
    fn nothing_more_ends_the_phase() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        let mut apart = 0;
        for m in &mains {
            let p = m.active;
            let t = on_copies(m, p, &[Play::Stop, Play::Bot], ROUNDS, &[0, 1], None, &Default::default(), &Default::default());
            let mut c = m.copy();
            for (d, r) in &t {
                m.copy_into(&mut c);
                c.hide_from(p, search::deal_seed(m, p, *d));
                c.end_main_phase();
                let end = c.play_on(Until::TurnOf(p));
                assert_eq!(r[0], Some(outcome(&c, p, end)));
                apart += u32::from(r[0] != r[1]);
            }
        }
        assert!(apart > 0);
    }

    #[test]
    fn a_hint_says_what_comes_out_better() {
        let mut t = deals(&[0.5, 0.2, 0.3]);
        let why = |t: &Tries| verdict(&names(1), t).unwrap().why;
        assert_eq!(why(&t), None);
        for (_, r) in t.iter_mut() {
            r[0].as_mut().unwrap().power = 4.0;
        }
        assert_eq!(why(&t), Some((1, "about 4 more power on your creatures".into())));
        for (_, r) in t.iter_mut() {
            r[1].as_mut().unwrap().lost = true;
        }
        let (_, text) = why(&t).unwrap();
        assert!(text.contains("knocked out before your next turn"), "{text}");
        // One deal says nothing.
        assert_eq!(verdict(&names(1), &t[..1].to_vec()), None);
    }
}
