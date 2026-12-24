//! Keep or mulligan: an opening hand played out many times against the table, compared with
//! what a mulligan is worth on average.
//!
//! Both sides are plain simulated games, the bots playing every seat. "Keep" starts our seat
//! with exactly the given cards and a freshly shuffled library behind them. "Mulligan" starts
//! it at the next hand, and the bot's own rule decides from there. The mulligan is the
//! league's: London (seven new cards, one to the bottom per mulligan taken) with the first one
//! free, as the Comprehensive Rules have it for multiplayer games (CR 103.5c).
//!
//! What a mulligan is worth doesn't depend on the hand in front of you, so its games are kept
//! and shared by every hand looked at with the same deck and table.

use super::compile::T_LAND;
use super::state::*;
use super::{Game, Prepared, ai, lab, play_observed};
use crate::analysis::Rng;
use crate::db::{CardDb, Rules};
use crate::deck::Deck;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// How our seat starts a game. `taken`: the mulligans already taken before this hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Opening {
    /// Keep these cards (indices into `Prepared::cards`).
    Keep { hand: Vec<u16>, taken: u8 },
    /// Put them back and draw seven new ones.
    Mulligan { taken: u8 },
    /// The shuffled library is in this order (indices into `Prepared::cards`, the top card
    /// last); the bot mulligans from there as in any game. See `dealt`.
    Order(Vec<u16>),
}

/// Mulligans the helper looks at: with this many taken, the hand is kept.
pub const MAX_TAKEN: u8 = 3;

/// Cards that go to the bottom when a hand is kept after `taken` mulligans (the first is free).
pub fn to_bottom(taken: u8) -> usize {
    taken.saturating_sub(1) as usize
}

/// Gives seat `p`, whose library is shuffled, its opening hand.
pub(crate) fn deal(g: &mut Game, p: usize, o: &Opening) {
    match o {
        Opening::Keep { hand, taken } => {
            for &c in hand {
                let lib = &mut g.players[p].library;
                if let Some(i) = lib.iter().position(|&x| x == c) {
                    lib.remove(i);
                    g.players[p].hand.push(c);
                }
            }
            g.players[p].mulligans = *taken;
            ai::bottom_cards(g, p, *taken);
        }
        Opening::Mulligan { taken } => ai::mulligan_from(g, p, taken + 1),
        Opening::Order(cards) => {
            debug_assert_eq!(cards.len(), g.players[p].library.len());
            g.players[p].library = cards.clone().into();
            ai::mulligan(g, p);
        }
    }
}

/// Our turns played before the look at the board that explains a result.
pub const LOOK_TURN: u32 = 4;

/// What happened in the games played from one opening.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    pub games: u32,
    pub wins: u32,
    /// Games where we had three lands or fewer after our first `LOOK_TURN` turns.
    pub short: u32,
    /// Games where a commander was cast by then.
    pub commander: u32,
    /// Our nonland cards on the battlefield then, summed over the games.
    pub board: u32,
}

impl Tally {
    pub fn add(&mut self, o: &Tally) {
        self.games += o.games;
        self.wins += o.wins;
        self.short += o.short;
        self.commander += o.commander;
        self.board += o.board;
    }
    pub fn rate(&self) -> f32 {
        self.wins as f32 / self.games.max(1) as f32
    }
    /// The win rate's variance. With one win and one loss added, so a hand that has won none
    /// of its first few games isn't taken as certain.
    fn var(&self) -> f32 {
        let n = self.games as f32 + 2.0;
        let p = (self.wins as f32 + 1.0) / n;
        p * (1.0 - p) / n
    }
    pub fn se(&self) -> f32 {
        self.var().sqrt()
    }
}

/// Keep minus mulligan: the difference in win rate and its standard error.
pub fn gap(keep: &Tally, mull: &Tally) -> (f32, f32) {
    (keep.rate() - mull.rate(), (keep.var() + mull.var()).sqrt())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Keep,
    Mulligan,
    /// The two are within `CLOSE` of each other, or the games can't tell them apart.
    Close,
    /// Too few games yet.
    Unknown,
}

/// A difference in win rate this small isn't worth a verdict.
pub const CLOSE: f32 = 0.02;
/// Standard errors a difference must stand clear of zero by. More than the usual two: the
/// games are looked at again after every batch, and the first look past the bar ends it.
const CLEAR: f32 = 2.6;
/// Games each side needs before any verdict.
const FEWEST: u32 = 100;

pub fn verdict(keep: &Tally, mull: &Tally) -> Verdict {
    if keep.games < FEWEST || mull.games < FEWEST {
        return Verdict::Unknown;
    }
    let (d, se) = gap(keep, mull);
    if d.abs() < CLOSE || d.abs() < CLEAR * se {
        Verdict::Close
    } else if d > 0.0 {
        Verdict::Keep
    } else {
        Verdict::Mulligan
    }
}

/// More games won't change the verdict: it is clear, or the difference is known to be small.
pub fn settled(keep: &Tally, mull: &Tally) -> bool {
    let (d, se) = gap(keep, mull);
    match verdict(keep, mull) {
        Verdict::Unknown => false,
        Verdict::Close => d.abs() + 1.6 * se < 2.0 * CLOSE,
        _ => true,
    }
}

/// The table a hand is played at.
pub struct Bench<'a> {
    pub deck: &'a Prepared,
    pub table: &'a [Prepared],
    pub rules: &'a Rules,
    /// Our place in the turn order (0: we start), or None: every place in turn.
    pub seat: Option<usize>,
    pub seed: u64,
}

impl<'a> Bench<'a> {
    /// Game number `n` from `o`, ready to play, and our seat: seated and shuffled as every other
    /// playtest does (`lab::play_all`).
    fn start(&self, n: u64, o: &Opening) -> (Game<'a>, usize) {
        let seats = self.rules.players.clamp(2, 4) as usize;
        let mut rng = Rng::new(lab::mix(self.seed ^ lab::mix(n)));
        let mut picks: Vec<usize> = (0..self.table.len()).collect();
        rng.shuffle(&mut picks);
        let seat = self.seat.unwrap_or(n as usize % seats).min(seats - 1);
        let mut decks: Vec<&'a Prepared> = (1..seats)
            .map(|i| &self.table[picks[(i - 1) % picks.len()]])
            .collect();
        decks.insert(seat, self.deck);
        let mut g = Game::new_opening(&decks, self.rules, Rng::new(rng.next()), seat, o);
        if self.rules.focus_us > 1.0 {
            g.ext.hated = Some((seat, self.rules.focus_us));
        }
        (g, seat)
    }

    /// Plays game number `n` from `o`.
    pub fn game(&self, n: u64, o: &Opening) -> Tally {
        let (mut g, seat) = self.start(n, o);
        let mut t = Tally {
            games: 1,
            ..Default::default()
        };
        let won = play_observed(&mut g, &mut |g| {
            if g.round != LOOK_TURN + 1 {
                return;
            }
            let mine = |x: &&Perm| x.ctrl as usize == seat && x.card.is_some();
            let lands = g.perms.iter().filter(mine).filter(|x| x.types & T_LAND != 0);
            t.short = (g.players[seat].alive && lands.count() <= 3) as u32;
            t.board = g
                .perms
                .iter()
                .filter(mine)
                .filter(|x| x.types & T_LAND == 0)
                .count() as u32;
            t.commander = g.players[seat].casts.iter().any(|&c| c > 0) as u32;
        });
        t.wins = (won == seat) as u32;
        t
    }

    /// Plays games `from`, `from + 1`, ... until `max` of each side or `deadline`, taking the
    /// side with fewer games so far (`have`: played earlier) first. `keep` None: only the
    /// mulligan's. Returns (keep's games, mulligan's games).
    #[allow(clippy::too_many_arguments)]
    pub fn batch(
        &self,
        keep: Option<&[u16]>,
        taken: u8,
        have: (u32, u32),
        from: u64,
        max: u32,
        deadline: Option<web_time::Instant>,
        cancel: &AtomicBool,
    ) -> (Tally, Tally) {
        let mull = Opening::Mulligan { taken };
        let keep = keep.map(|h| Opening::Keep {
            hand: h.to_vec(),
            taken,
        });
        let (mut k, mut m) = (Tally::default(), Tally::default());
        if self.table.is_empty() {
            return (k, m);
        }
        loop {
            let over = deadline.is_some_and(|d| web_time::Instant::now() >= d);
            // (At least one game a call, however slow the device.)
            if cancel.load(Relaxed) || over && k.games + m.games > 0 {
                break;
            }
            let k_left = keep.is_some() && k.games < max;
            let m_left = m.games < max;
            let keep_next = k_left && (!m_left || have.0 + k.games <= have.1 + m.games);
            if keep_next {
                k.add(&self.game(from + k.games as u64, keep.as_ref().unwrap()));
            } else if m_left {
                m.add(&self.game(from + m.games as u64, &mull));
            } else {
                break;
            }
        }
        (k, m)
    }
}

/// Game numbers one `Ask` may use: asks start this far apart, so no two share a game.
pub const SPAN: u64 = 10_000;

/// A short run of games for one hand (or, without one, for the mulligan alone), as the app
/// sends it to a thread or a web worker.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ask {
    pub deck: Deck,
    pub hand: Option<Vec<String>>,
    pub taken: u8,
    pub seat: Option<usize>,
    /// Games of keeping and of the mulligan already played (`Bench::batch`).
    pub have: (u32, u32),
    /// The run's number: runs with different numbers play different games.
    pub run: u64,
    pub ms: u32,
}

impl Ask {
    /// Plays the games against `table`: (keep's, mulligan's). None if the hand isn't the deck's
    /// or there is nobody to play against.
    pub fn play(&self, table: &[Prepared], db: &CardDb, rules: &Rules) -> Option<(Tally, Tally)> {
        let deadline = web_time::Instant::now() + std::time::Duration::from_millis(self.ms as u64);
        let deck = Prepared::new(&self.deck, db);
        let hand = match &self.hand {
            Some(h) => Some(deck.hand_indices(h).ok()?),
            None => None,
        };
        if table.is_empty() {
            return None;
        }
        let bench = Bench {
            deck: &deck,
            table,
            rules,
            seat: self.seat,
            seed: 0x4D17,
        };
        Some(bench.batch(
            hand.as_deref(),
            self.taken,
            self.have,
            self.run * SPAN,
            SPAN as u32,
            Some(deadline),
            &AtomicBool::new(false),
        ))
    }
}

/// Who a hand is played against: the next table's decks, or the peer field when nobody is
/// ticked there (then `false`).
pub fn opponents(table: &crate::table::Table, db: &CardDb, rules: &Rules) -> (Vec<Prepared>, bool) {
    let t = crate::table::gauntlet(table, db);
    if t.is_empty() {
        (crate::table::peer_field(db, rules), false)
    } else {
        (t, true)
    }
}

/// The clearest thing the games show behind `v` (Keep or Mulligan), in one sentence: what
/// happened over our first `LOOK_TURN` turns, compared with the average new hand.
pub fn reason(keep: &Tally, mull: &Tally, v: Verdict) -> String {
    let sign = match v {
        Verdict::Keep => 1.0,
        Verdict::Mulligan => -1.0,
        _ => return String::new(),
    };
    let (n, m) = (keep.games.max(1) as f32, mull.games.max(1) as f32);
    let share = |a: u32, b: u32| {
        let (p, q) = (a as f32 / n, b as f32 / m);
        let var = |x: f32, n: f32| (x * (1.0 - x)).max(0.01) / n;
        (p, q, (p - q) / (var(p, n) + var(q, m)).sqrt())
    };
    let pct = |x: f32| format!("{:.0}%", 100.0 * x);
    let (sp, sq, sz) = share(keep.short, mull.short);
    let (cp, cq, cz) = share(keep.commander, mull.commander);
    let (bp, bq) = (keep.board as f32 / n, mull.board as f32 / m);
    // (The count's spread between games is about 1.3 cards.)
    let bz = (bp - bq) / (1.7 / n + 1.7 / m).sqrt();
    let short = format!(
        "This hand is stuck on three lands or fewer after turn {} in {} of games, a new hand in {}.",
        LOOK_TURN,
        pct(sp),
        pct(sq)
    );
    let commander = format!(
        "The commander is out by turn {} in {} of games with this hand, {} with a new one.",
        LOOK_TURN,
        pct(cp),
        pct(cq)
    );
    let board = format!(
        "After turn {} this hand has {:.1} nonland cards on the battlefield, a new hand {:.1}.",
        LOOK_TURN, bp, bq
    );
    // Only what points the same way as the verdict explains it, and only past noise.
    [(-sz, short), (cz, commander), (bz, board)]
        .into_iter()
        .map(|(z, t)| (z * sign, t))
        .filter(|(z, _)| *z >= 2.5)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, t)| t)
        .unwrap_or_else(|| {
            format!(
                "The first {} turns look much like a new hand's: the difference comes later, from the cards themselves.",
                LOOK_TURN
            )
        })
}

impl Prepared {
    /// The hand's card indices, by name; an error names what the deck doesn't have (enough of).
    pub fn hand_indices(&self, names: &[String]) -> Result<Vec<u16>, String> {
        let mut left = self.library.clone();
        names
            .iter()
            .map(|n| {
                let k = left
                    .iter()
                    .position(|&i| self.cards[i as usize].name == *n)
                    .ok_or_else(|| format!("{} isn't in the deck (or not that many)", n))?;
                Ok(left.swap_remove(k))
            })
            .collect()
    }
}

/// What the bot would do with a hand after `taken` mulligans: keep it?, and the cards it would
/// put on the bottom if it does.
pub fn bot_view(deck: &Prepared, rules: &Rules, hand: &[u16], taken: u8) -> (bool, Vec<String>) {
    let start = Opening::Keep {
        hand: hand.to_vec(),
        taken: 0,
    };
    let mut g = Game::new_opening(&[deck, deck], rules, Rng::new(1), 0, &start);
    // (A card that starts on the battlefield has left the hand: put the hand back as it was.)
    g.players[0].hand = hand.to_vec();
    let keep = ai::keepable(&g, 0, taken);
    let down = ai::bottom_cards(&mut g, 0, taken);
    let name = |c: u16| deck.cards[c as usize].name.clone();
    (keep, down.into_iter().map(name).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> CardDb {
        CardDb::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/cards.json")).unwrap()
    }
    fn thanos(db: &CardDb) -> Deck {
        let text = include_str!("../../league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt");
        Deck::from_text("t", text, db)
    }
    fn names(g: &Game, p: usize, cards: &[u16]) -> Vec<String> {
        let mut v: Vec<String> = cards
            .iter()
            .map(|&c| g.players[p].cards[c as usize].name.clone())
            .collect();
        v.sort();
        v
    }
    fn sorted(mut v: Vec<u16>) -> Vec<u16> {
        v.sort();
        v
    }

    /// Keeping deals exactly the given cards, leaves the rest of the deck in the library in a
    /// new order each game, and bottoms one card per mulligan after the free one.
    #[test]
    fn keeping_starts_with_the_given_hand() {
        let db = db();
        let d = Prepared::new(&thanos(&db), &db);
        let hand: Vec<u16> = (0..7).map(|i| d.library_card(i * 9)).collect();
        let whole = sorted(d.library.clone());
        let mut orders = std::collections::HashSet::new();
        for (taken, kept) in [(0u8, 7usize), (1, 7), (2, 6), (3, 5)] {
            let o = Opening::Keep { hand: hand.clone(), taken };
            let g = Game::new_opening(&[&d, &d], &Rules::default(), Rng::new(taken as u64 + 5), 1, &o);
            let pl = &g.players[1];
            assert_eq!(pl.hand.len(), kept);
            assert!(pl.hand.iter().all(|c| hand.contains(c)));
            let bottom = &pl.library[..7 - kept];
            assert!(bottom.iter().all(|c| hand.contains(c)));
            let all: Vec<u16> = pl.hand.iter().chain(pl.library.iter()).copied().collect();
            assert_eq!(sorted(all), whole, "no card lost or made");
            orders.insert(pl.library.to_vec());
            // The bot's view names the same cards for the bottom.
            let (_, down) = bot_view(&d, &Rules::default(), &hand, taken);
            let mut down = down;
            down.sort();
            assert_eq!(names(&g, 1, bottom), down);
            // The other seat draws its own hand.
            assert!((6..=7).contains(&g.players[0].hand.len()));
        }
        assert_eq!(orders.len(), 4);
    }

    /// A mulligan goes on from the next hand: seven cards after the free one, six after the
    /// second, five after the third.
    #[test]
    fn a_mulligan_goes_on_from_the_next_hand() {
        let db = db();
        let d = Prepared::new(&thanos(&db), &db);
        for seed in 0..40 {
            for (taken, most) in [(0u8, 7usize), (1, 6), (2, 5)] {
                let o = Opening::Mulligan { taken };
                let g = Game::new_opening(&[&d, &d], &Rules::default(), Rng::new(seed), 0, &o);
                let pl = &g.players[0];
                assert!(pl.mulligans > taken);
                assert_eq!(pl.hand.len(), 7 - to_bottom(pl.mulligans));
                assert!(pl.hand.len() <= most);
                let all: Vec<u16> = pl.hand.iter().chain(pl.library.iter()).copied().collect();
                assert_eq!(sorted(all), sorted(d.library.clone()), "the old hand went back");
            }
        }
    }

    /// Averaged over random first hands, keeping is as good as the bot's games in which it
    /// happened to keep: a deck dealt by `Opening::Keep` plays like one that drew the cards.
    #[test]
    fn dealt_hands_play_like_drawn_ones() {
        let db = db();
        let deck = Prepared::new(&thanos(&db), &db);
        let table = crate::table::peer_field(&db, &Rules::default());
        let rules = Rules::default();
        let mut rng = Rng::new(9);
        let (mut dealt, mut drawn) = (Tally::default(), Tally::default());
        for n in 0..300u64 {
            let mut lib = deck.library.clone();
            rng.shuffle(&mut lib);
            let hand = lib[..7].to_vec();
            let (keep, _) = bot_view(&deck, &rules, &hand, 0);
            // The bot's whole rule, by hand: keep, or on to the next hand.
            let o = if keep { Opening::Keep { hand, taken: 0 } } else { Opening::Mulligan { taken: 0 } };
            let bench = Bench { deck: &deck, table: &table, rules: &rules, seat: None, seed: 3 };
            dealt.add(&bench.game(n, &o));
        }
        let done = std::sync::atomic::AtomicUsize::new(0);
        let o = lab::play_all(&[&deck], &table, &rules, 300, 4, &done, &AtomicBool::new(false));
        drawn.games = 300;
        drawn.wins = (o.win_rate(0) * 300.0).round() as u32;
        let (d, se) = gap(&dealt, &drawn);
        assert!(d.abs() < 4.0 * se, "{} vs {}", dealt.rate(), drawn.rate());
    }

    #[test]
    fn verdicts() {
        let t = |wins, games| Tally { wins, games, ..Default::default() };
        assert_eq!(verdict(&t(50, 90), &t(20, 90)), Verdict::Unknown);
        assert_eq!(verdict(&t(200, 400), &t(130, 400)), Verdict::Keep);
        assert_eq!(verdict(&t(130, 400), &t(200, 400)), Verdict::Mulligan);
        // Too noisy to tell, and known to be about equal.
        let (a, b) = (t(80, 200), t(70, 200));
        assert_eq!((verdict(&a, &b), settled(&a, &b)), (Verdict::Close, false));
        let (a, b) = (t(4050, 10_000), t(4000, 10_000));
        assert_eq!((verdict(&a, &b), settled(&a, &b)), (Verdict::Close, true));
        // Just short of the bar (2.3 standard errors), and just past it (2.8).
        assert_eq!(verdict(&t(400, 1000), &t(350, 1000)), Verdict::Close);
        assert_eq!(verdict(&t(360, 1000), &t(300, 1000)), Verdict::Keep);
        // Certain, but too small to matter.
        assert_eq!(verdict(&t(41_500, 100_000), &t(40_000, 100_000)), Verdict::Close);
        // Could still turn out to be a real difference.
        assert!(!settled(&t(622, 1500), &t(600, 1500)));
        assert!(t(0, 20).se() > 0.0, "no win yet isn't certain never to win");
    }

    #[test]
    fn the_reason_points_the_same_way_as_the_verdict() {
        let short = Tally { games: 1000, wins: 250, short: 600, commander: 50, board: 1500 };
        let usual = Tally { games: 1000, wins: 400, short: 100, commander: 100, board: 1700 };
        assert!(reason(&short, &usual, Verdict::Mulligan).contains("stuck on three lands"));
        assert!(reason(&short, &usual, Verdict::Close).is_empty());
        // More board, but the verdict is a mulligan: not given as the reason.
        let slow = Tally { board: 3000, ..usual };
        assert!(reason(&slow, &usual, Verdict::Mulligan).contains("look much like"));
        assert!(reason(&slow, &usual, Verdict::Keep).contains("3.0 nonland cards"));
    }

    /// An ask plays the question it was sent: its seat, mulligans taken, side and own games.
    /// (With no time to play in, it plays exactly one game: the side with fewer so far.)
    #[test]
    fn an_ask_plays_its_own_question() {
        let db = db();
        let deck = thanos(&db);
        let d = Prepared::new(&deck, &db);
        let rules = Rules::default();
        let table = crate::table::peer_field(&db, &rules);
        let hand: Vec<u16> = (0..7).map(|i| d.library_card(i * 9)).collect();
        let named: Vec<String> = hand.iter().map(|&c| d.cards[c as usize].name.clone()).collect();
        let mut seen = std::collections::HashSet::new();
        for seat in 0..4usize {
            let bench = Bench { deck: &d, table: &table, rules: &rules, seat: Some(seat), seed: 0x4D17 };
            for taken in [0u8, 2] {
                let keep = Opening::Keep { hand: hand.clone(), taken };
                let (g, at) = bench.start(5, &keep);
                assert_eq!(at, seat);
                assert!(std::ptr::eq(g.players[seat].cards, &d.cards[..]), "our deck sits there");
                for run in 0..3u64 {
                    let ask = |have| Ask {
                        deck: deck.clone(),
                        hand: Some(named.clone()),
                        taken,
                        seat: Some(seat),
                        have,
                        run,
                        ms: 0,
                    };
                    let (k, m) = ask((7, 9)).play(&table, &db, &rules).unwrap();
                    assert_eq!((k, m.games), (bench.game(run * SPAN, &keep), 0));
                    let (k, m) = ask((9, 7)).play(&table, &db, &rules).unwrap();
                    let mull = bench.game(run * SPAN, &Opening::Mulligan { taken });
                    assert_eq!((k.games, m), (0, mull));
                    seen.insert((k.board, m.board, m.short, m.commander, m.wins));
                }
            }
        }
        assert!(seen.len() > 3, "the runs are different games");
    }

    /// The hand is matched by name, copy by copy, and both sides get their share of the games.
    #[test]
    fn asks_play_the_named_hand() {
        let db = db();
        let deck = thanos(&db);
        let d = Prepared::new(&deck, &db);
        let hand: Vec<String> = (0..7).map(|i| d.cards[d.library_card(i * 9) as usize].name.clone()).collect();
        assert!(d.hand_indices(&vec!["Sol Ring".to_string(); 2]).is_err());
        assert!(d.hand_indices(&["Black Lotus".to_string()]).is_err());
        let rules = Rules::default();
        let table = crate::table::peer_field(&db, &rules);
        // No time at all: exactly one game a call, on the side that is behind, however slow the
        // machine.
        let ask = |run, hand: Option<&Vec<String>>, have| Ask {
            deck: deck.clone(),
            hand: hand.cloned(),
            taken: 0,
            seat: Some(1),
            have,
            run,
            ms: 0,
        };
        let games = |a: Ask| {
            let (k, m) = a.play(&table, &db, &rules).unwrap();
            (k.games, m.games)
        };
        assert_eq!(games(ask(0, Some(&hand), (0, 0))), (1, 0));
        assert_eq!(games(ask(0, Some(&hand), (1, 0))), (0, 1));
        assert_eq!(games(ask(1, None, (0, 0))), (0, 1));
        assert!(ask(0, None, (0, 0)).play(&[], &db, &rules).is_none());
    }
}
