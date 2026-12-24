//! The league's opening draw (`db::OpeningRule::League`): draw ten, put any number on the bottom
//! of the library, draw back up to seven, once. Which cards the bots put there is `choose`: what
//! makes the best finished hand on average, by what a hand of seven turned out to be worth in
//! 500,000 games played from random ones (`Worth`).

use super::ai;
use super::compile::{SimCard, T_EQUIPMENT, T_INSTANT, T_LAND, T_SORCERY};
use super::library::Question;
use super::{Game, Prepared, play};
use crate::analysis::Rng;
use crate::db::{Dig, Rules};

/// Draws from the library until the hand holds `n` cards.
pub(crate) fn draw_to(g: &mut Game, p: usize, n: u8) {
    while g.players[p].hand.len() < n as usize {
        let Some(c) = g.players[p].library.pop() else { return };
        g.players[p].hand.push(c);
    }
}

/// Puts the hand's cards at `down` (positions, lowest first) on the bottom of the library and
/// draws back up.
pub(crate) fn put_down(g: &mut Game, p: usize, down: &[usize], rule: &Dig) {
    for &h in down.iter().rev() {
        let c = g.players[p].hand.remove(h);
        g.players[p].library.insert(0, c);
        if g.log.is_some() {
            let name = g.players[p].cards[c as usize].name.clone();
            g.note(|| format!("P{} puts {} on the bottom", p, name));
        }
    }
    let before = g.players[p].hand.len();
    draw_to(g, p, rule.hand);
    let n = g.players[p].hand.len() - before;
    g.note(|| format!("P{} puts back {} cards and draws {}", p, down.len(), n));
}

/// Notes the finished hand.
pub(crate) fn kept(g: &mut Game, p: usize) {
    let kept = g.players[p].hand.len() as u8;
    if let Some(s) = g.stats.as_mut() {
        s.players[p].kept = kept;
    }
    if g.log.is_some() {
        let pl = &g.players[p];
        let names: Vec<String> = pl.hand.iter().map(|&c| pl.cards[c as usize].name.clone()).collect();
        g.note(|| format!("P{} opening hand of {}: {}", p, kept, names.join("; ")));
    }
}

/// What a finished hand of seven is worth, in log-odds of winning (0.04 is about a point of win
/// rate in an even two-way game), against three lands, no mana rock and four plain four-drops.
/// Fitted by `research/tools/hand_fit.py` to the games of `examples/hand_data` (SIM 88's bots,
/// seeds 76001 and 76002: the nine league decks and the twelve of the peer field), one set of
/// numbers for every deck.
struct Worth {
    /// By lands, then mana rocks (0, 1, 2 or more).
    lands: [[f32; 3]; 8],
    /// All of the commander's colours made by the hand's lands and rocks (a share counts its part).
    colours: f32,
    /// A land that makes two or more of them.
    dual: f32,
    /// A spell by mana value: 0-1, 2, 3, 4-6, 7 and up.
    mana: [f32; 5],
    instant: f32,
    sorcery: f32,
    equipment: f32,
    /// A keyword ability of a spell (three at most).
    keyword: f32,
}

const WORTH: Worth = Worth {
    lands: [
        [-0.970, -0.774, -0.541],
        [-0.363, -0.130, 0.118],
        [-0.059, 0.129, 0.317],
        [0.0, 0.154, 0.267],
        [-0.041, 0.089, 0.186],
        [-0.158, -0.083, 0.150],
        [-0.334, -0.271, -0.271],
        [-0.634, -0.634, -0.634],
    ],
    colours: 0.067,
    dual: 0.050,
    mana: [-0.001, -0.010, -0.025, 0.0, -0.034],
    instant: -0.089,
    sorcery: -0.044,
    equipment: -0.097,
    keyword: 0.029,
};

/// The cards still to be drawn, as the typical deck has them (the averages over the decks of the
/// fit). Not this deck's own: a choice that read the whole library would make the lab replay
/// every game after a swap (`library`). Only its lands are counted.
const DRAWN_SPELL: f32 = -0.014;
const DRAWN_LAND: f32 = 0.014;
const ROCKS: f32 = 0.074;
/// The share of a library that makes a given one of the commander's colours, by their number.
const MAKES: [f32; 6] = [0.0, 0.405, 0.273, 0.261, 0.21, 0.158];

impl Worth {
    fn spell(&self, c: &SimCard) -> f32 {
        let mut v = self.mana[match c.mv {
            0 | 1 => 0,
            2 => 1,
            3 => 2,
            4..=6 => 3,
            _ => 4,
        }];
        for (t, w) in [(T_INSTANT, self.instant), (T_SORCERY, self.sorcery), (T_EQUIPMENT, self.equipment)] {
            if c.is(t) {
                v += w;
            }
        }
        v + self.keyword * c.kw.count_ones().min(3) as f32
    }
}

/// A look at the first cards, for weighing what to keep of them.
struct Look<'a> {
    cards: Vec<&'a SimCard>,
    /// Each card's own worth, and which of the commander's colours it makes.
    own: Vec<f32>,
    makes: Vec<u8>,
    colours: u32,
    hand: usize,
    /// By cards drawn anew, the odds of each number of lands among them.
    lands: Vec<[f32; 8]>,
}

impl<'a> Look<'a> {
    /// `identity`: the commander's colours. `rest`, `lands`: cards left in the library, and the
    /// lands among them.
    fn new(cards: Vec<&'a SimCard>, identity: u8, rest: usize, lands: usize, hand: usize) -> Look<'a> {
        let identity = identity & 31;
        let makes: Vec<u8> = cards
            .iter()
            .map(|c| match c.is(T_LAND) || ai::is_rock(c) {
                true if c.mana_identity => identity,
                true => c.produces & identity,
                false => 0,
            })
            .collect();
        let own = cards
            .iter()
            .zip(&makes)
            .map(|(c, m)| match c.is(T_LAND) {
                true if m.count_ones() >= 2 => WORTH.dual,
                true => 0.0,
                false if ai::is_rock(c) => 0.0,
                false => WORTH.spell(c),
            })
            .collect();
        // One card at a time: the chance of each number of lands after n draws.
        let mut odds = vec![[0.0f32; 8]; hand + 1];
        odds[0][0] = 1.0;
        for n in 0..hand {
            for l in 0..=n.min(7) {
                let p = odds[n][l];
                let left = rest.saturating_sub(n).max(1) as f32;
                let land = (lands.saturating_sub(l) as f32 / left).min(1.0);
                odds[n + 1][l.min(7)] += p * (1.0 - land);
                if l < 7 {
                    odds[n + 1][l + 1] += p * land;
                }
            }
        }
        Look {
            cards,
            own,
            makes,
            colours: identity.count_ones(),
            hand,
            lands: odds,
        }
    }

    /// The finished hand's worth on average, when the cards at `keep` (a bit each) stay.
    fn worth(&self, keep: u32) -> f32 {
        let (mut lands, mut rocks, mut kept, mut made, mut v) = (0usize, 0usize, 0usize, 0u8, 0.0f32);
        let mut k = keep;
        while k != 0 {
            let i = k.trailing_zeros() as usize;
            k &= k - 1;
            kept += 1;
            v += self.own[i];
            made |= self.makes[i];
            if self.cards[i].is(T_LAND) {
                lands += 1;
            } else if ai::is_rock(self.cards[i]) {
                rocks += 1;
            }
        }
        let n = self.hand - kept.min(self.hand);
        for (l, &p) in self.lands[n][..=n.min(7)].iter().enumerate() {
            let spells = (n - l) as f32;
            // Rocks among the drawn spells: none, one, or more.
            let none = (1.0 - ROCKS).powi((n - l) as i32);
            let one = if n > l { spells * ROCKS * (1.0 - ROCKS).powi((n - l) as i32 - 1) } else { 0.0 };
            let t = &WORTH.lands[(lands + l).min(7)];
            let at = |r: usize| t[(rocks + r).min(2)];
            v += p
                * (none * at(0)
                    + one * at(1)
                    + (1.0 - none - one).max(0.0) * at(2)
                    + spells * DRAWN_SPELL
                    + l as f32 * DRAWN_LAND);
        }
        if self.colours > 0 {
            let missing = (self.colours - made.count_ones()) as f32;
            let stay = (1.0 - MAKES[self.colours as usize]).powi(n as i32);
            v += WORTH.colours * (1.0 - missing * stay / self.colours as f32);
        }
        v
    }

    /// The best cards to keep: of the other spells only the best few can be right, so only how
    /// many is open; every choice of lands and rocks is tried (they differ in their colours).
    fn best(&self) -> u32 {
        let source = |i: &usize| self.cards[*i].is(T_LAND) || ai::is_rock(self.cards[*i]);
        let sources = (0..self.cards.len()).filter(source).fold(0u32, |m, i| m | 1 << i);
        let mut order: Vec<usize> = (0..self.cards.len()).filter(|i| !source(i)).collect();
        order.sort_by(|&a, &b| self.own[b].total_cmp(&self.own[a]).then(a.cmp(&b)));
        // Masks of the best 0, 1, 2, ... of them.
        let mut spells = vec![0u32];
        for i in order {
            spells.push(spells[spells.len() - 1] | 1 << i);
        }
        let (mut best, mut at) = (f32::MIN, 0);
        let mut sub = sources;
        loop {
            for &s in &spells {
                let keep = sub | s;
                if keep.count_ones() as usize > self.hand {
                    break;
                }
                let v = self.worth(keep);
                if v > best {
                    (best, at) = (v, keep);
                }
            }
            if sub == 0 {
                return at;
            }
            sub = (sub - 1) & sources;
        }
    }
}

/// Seat `p`'s hand as a `Look`.
fn look<'a>(g: &Game<'a>, p: usize, rule: &Dig) -> Look<'a> {
    let pl = &g.players[p];
    let all: &'a [SimCard] = pl.cards;
    let rest = pl.library.ask(Question::Lands);
    let lands = rest.iter().filter(|&&c| all[c as usize].is(T_LAND)).count();
    let cards = pl.hand.iter().map(|&c| &all[c as usize]).collect();
    Look::new(cards, pl.px.identity, rest.len(), lands, rule.hand as usize)
}

/// Which cards of the hand (positions, lowest first) the bot puts on the bottom.
pub(crate) fn choose(g: &Game, p: usize, rule: &Dig) -> Vec<usize> {
    let keep = look(g, p, rule).best();
    (0..g.players[p].hand.len()).filter(|i| keep >> i & 1 == 0).collect()
}

/// The `n` most promising choices for a hand, the bot's own first and the rest best first: the positions to put on the bottom.
/// Choices of the same cards by name count once.
pub(crate) fn promising(g: &Game, p: usize, rule: &Dig, n: usize) -> Vec<Vec<usize>> {
    let l = look(g, p, rule);
    let cards = l.cards.len();
    let mut all: Vec<(f32, u32)> = (0..1u32 << cards)
        .filter(|k| k.count_ones() as usize <= l.hand)
        .map(|k| (l.worth(k), k))
        .collect();
    let own = l.best();
    all.sort_by(|a, b| (b.1 == own).cmp(&(a.1 == own)).then(b.0.total_cmp(&a.0)).then(a.1.cmp(&b.1)));
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (_, keep) in all {
        let down: Vec<usize> = (0..cards).filter(|i| keep >> i & 1 == 0).collect();
        let mut names: Vec<&str> = down.iter().map(|&i| l.cards[i].name.as_str()).collect();
        names.sort_unstable();
        if seen.insert(names) {
            out.push(down);
            if out.len() == n {
                break;
            }
        }
    }
    out
}

/// `n` random opening hands of seven, one a seat, that nobody could change, and who won the
/// game played from them: what `examples/hand_data` learns a hand's worth from.
pub fn random_hands(decks: &[&Prepared], rules: &Rules, rng: Rng) -> (Vec<Vec<u16>>, usize) {
    let mut r = rules.clone();
    r.opening = crate::db::OpeningRule::League;
    r.dig.draw = r.dig.hand;
    let mut g = Game::new(decks, &r, rng);
    let hands = g.players.iter().map(|p| p.hand.clone()).collect();
    (hands, play(&mut g))
}

/// Gives seat `p`, whose library is shuffled, its opening hand by the league's rule, the bot
/// choosing.
pub(crate) fn deal(g: &mut Game, p: usize, dig: &Dig) {
    draw_to(g, p, dig.draw);
    if dig.draw > dig.hand {
        if g.log.is_some() {
            let pl = &g.players[p];
            let names: Vec<String> = pl.hand.iter().map(|&c| pl.cards[c as usize].name.clone()).collect();
            g.note(|| format!("P{} opening hand, first {}: {}", p, names.len(), names.join("; ")));
        }
        let down = choose(g, p, dig);
        put_down(g, p, &down, dig);
    }
    kept(g, p);
}

/// Every card of a deck, one tab-separated line each: its number, how many are in the library
/// (0: the commander), land?, rock?, mana value, worth, colours made, tapped?, coloured
/// symbols, colour identity, name.
pub fn describe(d: &Prepared) -> Vec<String> {
    d.cards
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let n = d.library.iter().filter(|&&x| x as usize == i).count();
            format!(
                "{i}\t{n}\t{}\t{}\t{}\t{:.3}\t{}\t{}\t{:?}\t{}\t{}\t{}\t{}\t{}",
                c.is(super::compile::T_LAND) as u8,
                ai::is_rock(c) as u8,
                c.mv,
                c.value,
                if c.mana_identity { 31 } else { c.produces },
                c.enters_tapped as u8,
                c.cost.pips,
                c.identity,
                c.types,
                c.power,
                c.kw,
                c.name
            )
        })
        .collect()
}

/// For the tools: 0 a land, 1 a mana rock, 2 another spell; and its mana value.
pub fn kind(c: &SimCard) -> (u8, u8) {
    (if c.is(T_LAND) { 0 } else if ai::is_rock(c) { 1 } else { 2 }, c.mv)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bot's short list of choices holds one as good as the best of all.
    #[test]
    fn the_short_list_misses_nothing() {
        let d = thanos();
        let mut rng = Rng::new(5);
        for _ in 0..300 {
            let mut lib = d.library.clone();
            rng.shuffle(&mut lib);
            let mut g = Game::new(&[&d, &d], &Rules::default(), Rng::new(1));
            g.players[0].hand = lib[..10].to_vec();
            g.players[0].library = lib[10..].to_vec().into();
            let l = look(&g, 0, &crate::db::LEAGUE_DIG);
            let best = (0..1u32 << 10)
                .filter(|k| k.count_ones() <= 7)
                .map(|k| l.worth(k))
                .fold(f32::MIN, f32::max);
            assert!(l.worth(l.best()) > best - 1e-5);
        }
    }

    fn thanos() -> Prepared {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let db = crate::db::CardDb::load(&dir.join("cards.json")).unwrap();
        let text = include_str!("../../league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt");
        Prepared::new(&crate::deck::Deck::from_text("t", text, &db), &db)
    }

    /// The look counts the lands left in the library: its odds of drawing none, one, ... are
    /// those of that library.
    #[test]
    fn the_look_counts_the_lands_left() {
        let d = thanos();
        let mut g = Game::new(&[&d, &d], &Rules::default(), Rng::new(1));
        g.players[0].hand = d.library[..10].to_vec();
        g.players[0].library = d.library[10..].to_vec().into();
        let left = d.library[10..].iter().filter(|&&c| d.cards[c as usize].is(T_LAND)).count() as f32;
        let l = look(&g, 0, &crate::db::LEAGUE_DIG);
        assert!(left > 10.0);
        let share = left / (d.library.len() - 10) as f32;
        assert!((l.lands[1][1] - share).abs() < 1e-5, "one card: {} not {share}", l.lands[1][1]);
        // On average four cards hold four times that many lands.
        let four: f32 = l.lands[4].iter().enumerate().map(|(n, p)| n as f32 * p).sum();
        assert!((four - 4.0 * share).abs() < 1e-4, "four cards: {four}");
    }

    /// After the bot's own choice the others come best first, and none left out beats them.
    #[test]
    fn promising_choices_come_best_first() {
        let d = thanos();
        let mut rng = Rng::new(8);
        for _ in 0..50 {
            let mut lib = d.library.clone();
            rng.shuffle(&mut lib);
            let mut g = Game::new(&[&d, &d], &Rules::default(), Rng::new(1));
            g.players[0].hand = lib[..10].to_vec();
            g.players[0].library = lib[10..].to_vec().into();
            let rule = &crate::db::LEAGUE_DIG;
            let l = look(&g, 0, rule);
            let worth = |down: &Vec<usize>| l.worth(1023 & !down.iter().fold(0u32, |m, i| m | 1 << i));
            let all: Vec<f32> = promising(&g, 0, rule, usize::MAX).iter().map(worth).collect();
            assert!(all.len() > 100);
            assert!(all.windows(2).all(|w| w[0] >= w[1] - 1e-5));
            let five: Vec<f32> = promising(&g, 0, rule, 5).iter().map(worth).collect();
            assert_eq!(five, all[..5]);
        }
    }
}
