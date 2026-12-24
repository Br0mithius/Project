//! The pick and trade helper: how much each card on offer (the trade pool, the Shop, the
//! Skill Tree, a pack) would improve the current deck, the card it would replace, and the
//! best way to spend a round's Value Points on them.
//!
//! The quick answer reads the shipped card values, so it is instant. Against 106 one-card
//! swaps of the Thanos 75 list played out in full (research/picks/README.md) its error was
//! about 0.6 win-rate points, so close calls need the slow answer: `optimize::test_claims`
//! plays a short list in the deck, and its results replace the estimates here (`Tested`).
//!
//! VP rules (Mana Mixer, read 24 Dec 2026): a pool pick costs twice the card's trade-in
//! value; at least 10 VP (plus any debt) of trade-ins each round, which game wins don't count
//! toward; a win adds 5 VP to spend; a rare pick needs a rare traded in that round (a mythic
//! covers two); one Shop item a session; each Skill Tree card costs 2 VP more than the last.
//! VP left over is lost.

use crate::analysis::{SIM_SCALE, score_card, weakest};
use crate::card::Card;
use crate::db::{CardDb, Collection, Rules};
use crate::deck::Deck;
use crate::league::{self, claim_cost, floor_units, staple_cost};
use crate::playtest::lab::Measure;
use std::collections::{BTreeMap, BTreeSet};

/// The weekly minimum of trade-ins, in VP.
pub const MIN_TRADE_IN: u32 = 10;
/// What each game won since the last round adds.
pub const WIN_VP: u32 = 5;
/// The most VP a plan may spend.
pub const MAX_BUDGET: u32 = 80;
/// The most cards a plan puts in the deck.
const MAX_PICKS: usize = 8;
/// How much of the difference between two cards' values shows up when the swap is played
/// (research/picks/README.md: slopes 0.62 and 0.85 over 106 swaps, 0.63 over 408 cards on
/// offer). Check it again with `examples/pick_gains.rs` when the values are re-measured.
pub const QUICK_SCALE: f32 = 0.7;
/// How far that estimate sits from a swap's played-out gain, beyond the values' own errors,
/// in win-rate points (0.62 over the 106 swaps, with 0.2 to 0.3 of game noise in it).
pub const QUICK_SD: f32 = 0.6;
/// How much of each pick after a plan's best one shows up when the whole plan is played: picks
/// chosen together overlap, and choosing the best of many flatters them (research/picks/README.md).
pub const LATER_PICKS: f32 = 0.67;
/// The commander the estimates were checked with. For a weaker deck they ran 4 times too high.
pub const CHECKED_WITH: &str = "Thanos, the Mad Titan";
/// What giving up a VP of spares is worth, so that a plan doesn't trade cards for nothing.
const VP_LOSS: f32 = 0.02;
/// A pick must gain more than this to be worth making.
const PICK_LOSS: f32 = 0.1;
/// Trading in a card that is still in the deck: if the pick meant to replace it goes to
/// someone else (rounds are blind), the deck is left with a hole.
const DECK_CARD_LOSS: f32 = 0.3;

/// Where a card on offer comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Pool,
    Shop,
    Tree,
    Pack,
}

impl Origin {
    pub fn label(self) -> &'static str {
        match self {
            Origin::Pool => "pool",
            Origin::Shop => "Shop",
            Origin::Tree => "Skill Tree",
            Origin::Pack => "pack",
        }
    }
}

/// How sure a gain is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Basis {
    /// Played in this deck (`optimize::test_claims`).
    Tested,
    /// From the card values.
    Values,
    /// No measured value (some lands): only a test can tell.
    Unknown,
}

/// A card on offer, judged for the deck.
#[derive(Debug, Clone)]
pub struct Pick {
    pub card: Card,
    pub origin: Origin,
    /// VP it costs (0 for a pack).
    pub cost: u32,
    /// Win-rate points the deck gains with it in place of `cut`.
    pub gain: f32,
    pub se: f32,
    pub basis: Basis,
    /// The deck card it would replace.
    pub cut: String,
    pub reasons: Vec<String>,
}

/// Results of playing cards in the deck: card -> (gain, the card it replaced).
pub type Tested = BTreeMap<String, (Measure, String)>;

/// The deck, ready to judge cards for.
pub struct Judge<'a> {
    deck: &'a Deck,
    db: &'a CardDb,
    rules: &'a Rules,
    /// The spells a pick may replace, weakest first: name, value in win-rate points.
    cuts: Vec<(String, f32)>,
    /// The deck without its weakest spell.
    without: Deck,
    /// The basic land the deck has most of: what a land replaces.
    basic: Option<String>,
    /// A control deck: a pick replaces only a card its plan can spare.
    guard: bool,
}

impl<'a> Judge<'a> {
    /// None without a commander or a spell to replace.
    pub fn new(deck: &'a Deck, db: &'a CardDb, rules: &'a Rules) -> Option<Judge<'a>> {
        let cmd = db.get(deck.commander.as_deref()?)?;
        let cuts: Vec<(String, f32)> = weakest(deck, db, rules)
            .into_iter()
            .filter(|w| !rules.keeps(&w.card.name) && !rules.lab_keep.contains(&w.card.name))
            .map(|w| (w.card.name.clone(), points(w.score)))
            .collect();
        let mut without = deck.clone();
        without.remove(&cuts.first()?.0, 1);
        Some(Judge {
            deck,
            db,
            rules,
            cuts,
            without,
            basic: most_basic(deck, db),
            guard: crate::analysis::cohesive_plan(cmd),
        })
    }

    /// The cards `add` may replace, weakest first, with their values.
    fn cuts_for(&self, add: &str) -> impl Iterator<Item = &(String, f32)> {
        self.cuts.iter().filter(move |(cut, _)| {
            !self.guard || crate::cohesion::swap_keeps_plan(self.deck, self.db, cut, add, 1)
        })
    }

    /// Could `card` go in this deck? (Its colours, not in it already, not on the never-use
    /// list, and not a card the player has a spare copy of.)
    pub fn fits(&self, card: &Card, coll: &Collection) -> bool {
        !card.is_basic()
            && self.deck.identity(self.db).is_some_and(|id| card.identity().is_subset_of(id))
            && self.deck.used(&card.name) == 0
            && coll.owned(&card.name) == 0
            && !self.rules.avoids(&card.name)
    }

    /// The estimate for one exact spell swap, in win-rate points (`examples/pick_gains.rs`).
    pub fn swap(&self, cut: &str, add: &str) -> Option<f32> {
        let mut without = self.deck.clone();
        without.remove(cut, 1);
        let worth = |n: &str| {
            Some(points(score_card(self.db.get(n)?, &without, self.db, self.rules).0))
        };
        Some(worth(add)? - worth(cut)?)
    }

    /// `card` judged for the deck; None when the deck has nothing it may replace.
    pub fn pick(&self, card: &Card, origin: Origin, cost: u32, tested: &Tested) -> Option<Pick> {
        let commander = self.deck.commander.as_deref();
        let mut p = if card.is_land() {
            let own = |m: &crate::playtest::simvalues::Power| (m.value, m.se);
            // Lands are measured against a basic, and only for some commanders: another
            // deck's colours say nothing about this one.
            let v = self.db.sim_values.own_land_power(&card.name, commander).as_ref().map(own);
            Pick {
                card: card.clone(),
                origin,
                cost,
                gain: v.map_or(0.0, |v| v.0),
                se: v.map_or(1.0, |v| v.1.hypot(QUICK_SD)),
                basis: if v.is_some() { Basis::Values } else { Basis::Unknown },
                cut: self.basic.clone()?,
                reasons: vec!["a land: takes a basic's place".into()],
            }
        } else {
            let (cut, worth) = self.cuts_for(&card.name).next()?;
            let (score, reasons) = score_card(card, &self.without, self.db, self.rules);
            let se = |n: &str| {
                crate::analysis::measured_power(self.db, n, commander).map(|p| p.se)
            };
            let (a, c) = (se(&card.name), se(cut));
            Pick {
                card: card.clone(),
                origin,
                cost,
                gain: points(score) - worth,
                se: a.unwrap_or(1.0).hypot(c.unwrap_or(1.0)).hypot(QUICK_SD),
                basis: if a.is_some() { Basis::Values } else { Basis::Unknown },
                cut: cut.clone(),
                reasons,
            }
        };
        if let Some((m, cut)) = tested.get(&card.name) {
            // The estimate still counts, by how sure each of the two is.
            let prior = (p.basis == Basis::Values).then_some((p.gain, p.se));
            let m = crate::lab::shrunk_worth(m, prior);
            p.gain = m.gain * 100.0;
            p.se = m.stderr * 100.0;
            p.basis = Basis::Tested;
            p.cut = cut.clone();
        }
        Some(p)
    }
}

/// A builder score (`score_card`) in the win-rate points it is worth in play.
fn points(score: f32) -> f32 {
    QUICK_SCALE * score / SIM_SCALE
}

/// The basic land `deck` has most of.
pub fn most_basic(deck: &Deck, db: &CardDb) -> Option<String> {
    deck.cards
        .iter()
        .filter(|(n, _)| db.get(n).is_some_and(|c| c.is_basic()))
        .max_by_key(|(_, k)| **k)
        .map(|(n, _)| n.clone())
}

/// This round's numbers, as the player set them (`data/trade_round.json`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Round {
    /// The most VP to spend.
    pub budget: u32,
    /// Games won since the last round.
    pub wins: u32,
    /// Shortfall carried from an earlier round.
    pub debt: u32,
    /// Skill Tree cards bought so far (each makes the next one 2 VP dearer).
    pub tree_bought: u32,
    /// A Shop item was already bought this session.
    pub shop_used: bool,
    /// Cards on offer typed in by hand, besides the saved pool list.
    pub extra: Vec<String>,
    /// Cards the player has decided on: every plan has them.
    pub wanted: Vec<String>,
}

impl Default for Round {
    fn default() -> Round {
        Round {
            budget: 20,
            wins: 0,
            debt: 0,
            // The owner has bought two (Command Tower and Thought Vessel; Mana Mixer, 24 Dec
            // 2026), and the app ships with his pool.
            tree_bought: 2,
            shop_used: false,
            extra: Vec::new(),
            wanted: Vec::new(),
        }
    }
}

pub const ROUND_FILE: &str = "trade_round.json";

impl Round {
    pub fn load(data_dir: &std::path::Path) -> Round {
        crate::vfs::read_to_string(data_dir.join(ROUND_FILE))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &std::path::Path) -> std::io::Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::vfs::write(data_dir.join(ROUND_FILE), text + "\n")
    }

    /// VP from game wins.
    pub fn credit(&self) -> u32 {
        self.wins * WIN_VP
    }

    /// VP of trade-ins this round needs before anything is bought.
    pub fn minimum(&self) -> u32 {
        MIN_TRADE_IN + self.debt
    }
}

/// Every card on offer that could go in the deck, best first: the saved trade pool
/// (`pool`), the cards typed in by hand, the Shop and the Skill Tree, less the ones marked
/// not claimable (`gone`).
pub fn on_offer(
    judge: &Judge,
    coll: &Collection,
    pool: &Collection,
    gone: &[String],
    round: &Round,
    tested: &Tested,
) -> Vec<Pick> {
    let is_gone = |n: &str| gone.iter().any(|g| g.eq_ignore_ascii_case(n));
    let mut offers: Vec<(&Card, Origin, u32)> = Vec::new();
    let mut seen: BTreeSet<&str> = BTreeSet::new();
    // Shop and Skill Tree cards are never pool cards.
    if !round.shop_used {
        for name in league::SHOP.iter().flat_map(|(_, items)| items) {
            if let Some(c) = judge.db.get(name).filter(|c| !league::SHOP_SOLD.contains(&c.name.as_str())) {
                offers.push((c, Origin::Shop, league::SHOP_COST));
            }
        }
    }
    for c in league::STAPLES.iter().filter_map(|n| judge.db.get(n)) {
        offers.push((c, Origin::Tree, staple_cost(round.tree_bought + 1)));
    }
    for c in pool.counts.keys().chain(&round.extra).filter_map(|n| judge.db.get(n)) {
        offers.push((c, Origin::Pool, claim_cost(c)));
    }
    let mut out: Vec<Pick> = offers
        .into_iter()
        .filter(|(c, _, _)| seen.insert(&c.name) && !is_gone(&c.name) && judge.fits(c, coll))
        .filter_map(|(c, o, cost)| judge.pick(c, o, cost, tested))
        .collect();
    out.sort_by(|a, b| b.gain.total_cmp(&a.gain).then_with(|| a.card.name.cmp(&b.card.name)));
    out
}

/// A card to trade in.
#[derive(Debug, Clone)]
pub struct Give {
    pub card: Card,
    pub vp: u32,
    pub why: String,
    /// It is in the deck now: one of the plan's picks replaces it.
    pub from_deck: bool,
}

/// One way to spend a round.
#[derive(Debug, Clone, Default)]
pub struct RoundPlan {
    /// Index into the offers, and the deck card it replaces.
    pub picks: Vec<(usize, String)>,
    pub gives: Vec<Give>,
    /// VP the picks cost.
    pub cost: u32,
    /// The picks' win-rate points added up, less what their better cuts were worth.
    pub gain: f32,
    /// The points to expect from the whole plan (`LATER_PICKS`), and the standard error.
    pub expected: f32,
    pub se: f32,
}

impl RoundPlan {
    pub fn vp_in(&self) -> u32 {
        self.gives.iter().map(|g| g.vp).sum()
    }
}

/// The best plans of a round.
#[derive(Debug, Clone)]
pub struct Plans {
    /// The best plan within `Round::budget`, or why there is none.
    pub best: Result<RoundPlan, String>,
    /// The gain to expect for each amount of VP that buys more than the one before.
    pub ladder: Vec<(u32, f32)>,
}

/// Trade-ins: the least that is given up for each (VP, rarity-floor units) needed.
/// `layers[i]` allows the first `i` items, so the items used can be read back.
struct Gives {
    items: Vec<(Give, u32, f32)>,
    layers: Vec<Vec<f32>>,
    vp: usize,
    units: usize,
}

impl Gives {
    fn new(vp: usize, units: usize) -> Gives {
        let mut first = vec![f32::INFINITY; (vp + 1) * (units + 1)];
        first[0] = 0.0;
        Gives { items: Vec::new(), layers: vec![first], vp, units }
    }

    fn at(&self, vp: usize, units: usize) -> usize {
        vp * (self.units + 1) + units
    }

    fn push(&mut self, give: Give, loss: f32) {
        let units = floor_units(&give.card);
        let last = &self.layers[self.layers.len() - 1];
        let mut next = last.clone();
        for v in 0..=self.vp {
            for u in 0..=self.units {
                let without = last[self.at(v.saturating_sub(give.vp as usize), u.saturating_sub(units as usize))];
                let i = self.at(v, u);
                next[i] = next[i].min(without + loss);
            }
        }
        self.items.push((give, units, loss));
        self.layers.push(next);
    }

    /// The loss of trading in at least this much from the first `n` items.
    fn loss(&self, n: usize, vp: usize, units: usize) -> f32 {
        if vp > self.vp || units > self.units {
            return f32::INFINITY;
        }
        self.layers[n][self.at(vp, units)]
    }

    fn read(&self, n: usize, mut vp: usize, mut units: usize) -> Vec<Give> {
        let mut out = Vec::new();
        for i in (0..n).rev() {
            if self.layers[i][self.at(vp, units)] <= self.layers[i + 1][self.at(vp, units)] {
                continue;
            }
            let (give, u, _) = &self.items[i];
            out.push(give.clone());
            vp = vp.saturating_sub(give.vp as usize);
            units = units.saturating_sub(*u as usize);
        }
        out.reverse();
        out
    }
}

/// Pool picks: the most value for each (VP spent, spells put in, rarity-floor units).
struct Buys {
    items: Vec<usize>,
    layers: Vec<Vec<f32>>,
    units: usize,
}

impl Buys {
    fn at(&self, vp: usize, k: usize, u: usize) -> usize {
        (vp * (MAX_PICKS + 1) + k) * (self.units + 1) + u
    }

    fn new(offers: &[Pick], value: &[f32], items: Vec<usize>, units: usize) -> Buys {
        let budget = MAX_BUDGET as usize;
        let mut b = Buys { items, layers: Vec::new(), units };
        let mut last = vec![f32::NEG_INFINITY; (budget + 1) * (MAX_PICKS + 1) * (units + 1)];
        last[0] = 0.0;
        for &i in &b.items {
            let (cost, k1, u1) = Buys::step(&offers[i]);
            let mut next = last.clone();
            for vp in cost..=budget {
                for k in k1..=MAX_PICKS {
                    for u in u1..=units {
                        let without = last[b.at(vp - cost, k - k1, u - u1)];
                        let j = b.at(vp, k, u);
                        next[j] = next[j].max(without + value[i]);
                    }
                }
            }
            b.layers.push(std::mem::replace(&mut last, next));
        }
        b.layers.push(last);
        b
    }

    /// What buying `p` uses: VP, spell slots, rarity-floor units.
    fn step(p: &Pick) -> (usize, usize, usize) {
        (p.cost as usize, !p.card.is_land() as usize, floor_units(&p.card) as usize)
    }

    fn read(&self, offers: &[Pick], mut vp: usize, mut k: usize, mut u: usize) -> Vec<usize> {
        let mut out = Vec::new();
        for n in (0..self.items.len()).rev() {
            let j = self.at(vp, k, u);
            if self.layers[n][j] >= self.layers[n + 1][j] {
                continue;
            }
            let (cost, k1, u1) = Buys::step(&offers[self.items[n]]);
            out.push(self.items[n]);
            (vp, k, u) = (vp - cost, k - k1, u - u1);
        }
        out
    }
}

/// The best way to spend the round's VP on `offers`: the picks that gain the most win-rate
/// points together (each spell replacing the next weakest card), and the spares to trade in
/// for them. Exact over the leading cards of each price.
pub fn plan(judge: &Judge, offers: &[Pick], coll: &Collection, round: &Round) -> Plans {
    let p = plan_with(judge, offers, coll, round, true);
    // A control deck's picks may replace other cards than the weakest ones, which are the
    // ones the trade-ins counted on: then only spares are traded in.
    let ok = p.best.as_ref().map_or(true, |b| {
        b.gives.iter().all(|g| !g.from_deck || b.picks.iter().any(|(_, cut)| *cut == g.card.name))
    });
    if ok { p } else { plan_with(judge, offers, coll, round, false) }
}

fn plan_with(
    judge: &Judge,
    offers: &[Pick],
    coll: &Collection,
    round: &Round,
    deck_cards: bool,
) -> Plans {
    // A spell's value counts from the weakest cut; each further spell replaces a better card.
    let base = judge.cuts[0].1;
    let cut_cost: Vec<f32> = judge
        .cuts
        .iter()
        .take(MAX_PICKS)
        .scan(0.0, |sum, (_, w)| {
            *sum += w - base;
            Some(*sum)
        })
        .collect();
    let slots = cut_cost.len();
    let cuts_loss = |k: usize| if k == 0 { 0.0 } else { cut_cost[k - 1] };
    let value: Vec<f32> = offers.iter().map(|p| p.gain - PICK_LOSS).collect();
    let forced: Vec<usize> = (0..offers.len())
        .filter(|&i| round.wanted.contains(&offers[i].card.name))
        .collect();
    let is_forced = |i: &usize| forced.contains(i);

    // The leaders of each price, spells and lands apart: no plan needs more of one than
    // it has slots.
    let leaders = |origin: Origin, land: Option<bool>, most: usize| -> Vec<usize> {
        let mut per: BTreeMap<(u32, bool), usize> = BTreeMap::new();
        let mut v: Vec<usize> = (0..offers.len())
            .filter(|i| offers[*i].origin == origin && value[*i] > 0.0 && !is_forced(i))
            .filter(|&i| land.is_none_or(|l| offers[i].card.is_land() == l))
            .collect();
        v.sort_by(|&a, &b| value[b].total_cmp(&value[a]));
        v.retain(|&i| {
            let n = per.entry((offers[i].cost, offers[i].card.is_land())).or_insert(0);
            *n += 1;
            *n <= most
        });
        v
    };

    // What the player already decided on.
    let (mut f_cost, mut f_k, mut f_units, mut f_tree, mut f_shop) = (0, 0, 0, 0, 0);
    let mut f_value = 0.0;
    for &i in &forced {
        let p = &offers[i];
        f_value += value[i];
        f_k += !p.card.is_land() as usize;
        match p.origin {
            Origin::Pool => {
                f_cost += p.cost;
                f_units += floor_units(&p.card) as usize;
            }
            Origin::Shop => {
                f_cost += p.cost;
                f_shop += 1;
            }
            Origin::Tree => {
                f_tree += 1;
                f_cost += staple_cost(round.tree_bought + f_tree);
            }
            Origin::Pack => {}
        }
    }
    let fail = |s: String| Plans { best: Err(s), ladder: Vec::new() };
    if f_shop > 1 {
        return fail("Only one Shop item can be bought in a session: keep one of the ones you chose.".into());
    }
    if f_k > slots {
        return fail(format!("That is more cards than one plan can fit in: choose at most {slots}."));
    }

    // Trade-ins: spares first, then the cards the picks replace.
    let units = 2 * MAX_PICKS;
    let mut gives = Gives::new((MAX_BUDGET + round.minimum()) as usize, units);
    for t in league::spares(judge.deck, judge.db, coll, judge.rules) {
        let loss = VP_LOSS * t.vp as f32 + 0.01 * t.keep_value;
        gives.push(Give { card: t.card.clone(), vp: t.vp, why: t.why, from_deck: false }, loss);
    }
    let spares = gives.items.len();
    // How many items a plan with `k` new spells may trade in.
    let mut upto = vec![spares];
    for (name, _) in judge.cuts.iter().take(slots) {
        if let Some(c) = judge.db.get(name).filter(|c| deck_cards && coll.owned(&c.name) > 0) {
            let give = Give {
                card: c.clone(),
                vp: league::vp_value(c),
                why: "comes out of your deck for a pick".into(),
                from_deck: true,
            };
            let loss = DECK_CARD_LOSS + VP_LOSS * give.vp as f32;
            gives.push(give, loss);
        }
        upto.push(gives.items.len());
    }

    let min = round.minimum() as usize;
    if gives.loss(spares, min, 0).is_infinite() {
        let have: u32 = gives.items[..spares].iter().map(|g| g.0.vp).sum();
        return fail(format!(
            "Your spare cards are worth {have} VP and this round needs {min} VP of trade-ins. The {} VP you are short becomes debt, and no pick is allowed until it is paid.",
            min as u32 - have
        ));
    }

    let pool = Buys::new(offers, &value, leaders(Origin::Pool, None, MAX_PICKS), units);
    let mut shops: Vec<Option<usize>> = vec![None];
    if f_shop == 0 {
        shops.extend(leaders(Origin::Shop, Some(false), 1).into_iter().map(Some));
        shops.extend(leaders(Origin::Shop, Some(true), 1).into_iter().map(Some));
    }
    let tree_spells = leaders(Origin::Tree, Some(false), MAX_PICKS);
    let tree_lands = leaders(Origin::Tree, Some(true), MAX_PICKS);
    let sum = |v: &[usize]| v.iter().map(|&i| value[i]).sum::<f32>();

    // The best choice for each amount spent: (objective, shop, tree spells, tree lands,
    // pool VP, spells in all, pool units).
    type Choice = (f32, Option<usize>, usize, usize, usize, usize, usize);
    let budget = MAX_BUDGET as usize;
    let mut best: Vec<Option<Choice>> = vec![None; budget + 1];
    for &shop in &shops {
        for a in 0..=tree_spells.len() {
            for b in 0..=tree_lands.len() {
                let tree: u32 = (1..=(a + b) as u32).map(|n| staple_cost(round.tree_bought + f_tree + n)).sum();
                let fixed = f_cost as usize + tree as usize + shop.map_or(0, |i| offers[i].cost as usize);
                let k0 = f_k + a + shop.is_some_and(|i| !offers[i].card.is_land()) as usize;
                if fixed > budget || k0 > slots {
                    continue;
                }
                let worth = f_value
                    + sum(&tree_spells[..a])
                    + sum(&tree_lands[..b])
                    + shop.map_or(0.0, |i| value[i]);
                let table = &pool.layers[pool.items.len()];
                for vp in 0..=budget - fixed {
                    let spent = fixed + vp;
                    let need = min.max(spent.saturating_sub(round.credit() as usize));
                    for k in 0..=slots - k0 {
                        for u in 0..=units - f_units.min(units) {
                            let v = table[pool.at(vp, k, u)];
                            if v == f32::NEG_INFINITY {
                                continue;
                            }
                            let total = worth + v
                                - cuts_loss(k0 + k)
                                - gives.loss(upto[k0 + k], need, f_units + u);
                            if total > f32::NEG_INFINITY && best[spent].is_none_or(|c| total > c.0) {
                                best[spent] = Some((total, shop, a, b, vp, k0 + k, u));
                            }
                        }
                    }
                }
            }
        }
    }

    let build = |spent: usize, c: &Choice| -> RoundPlan {
        let &(_, shop, a, b, vp, k, u) = c;
        let mut chosen = forced.clone();
        chosen.extend(shop);
        chosen.extend(&tree_spells[..a]);
        chosen.extend(&tree_lands[..b]);
        chosen.extend(pool.read(offers, vp, k - f_k - a - shop.is_some_and(|i| !offers[i].card.is_land()) as usize, u));
        chosen.sort_by(|&x, &y| offers[y].gain.total_cmp(&offers[x].gain));
        // Each spell replaces the weakest card left that it may.
        let (mut gain, mut var) = (0.0, 0.0);
        let lead = chosen.first().map_or(0.0, |&i| offers[i].gain);
        let mut used: BTreeSet<&str> = BTreeSet::new();
        let mut picks = Vec::new();
        for i in chosen {
            let p = &offers[i];
            gain += p.gain;
            var += (p.se * if picks.is_empty() { 1.0 } else { LATER_PICKS }).powi(2);
            let own = judge.cuts.iter().find(|(n, _)| *n == p.cut);
            let cut = match own {
                Some((n, w)) if !p.card.is_land() => {
                    let free = |n: &str| !used.contains(n);
                    let (m, mw) = if free(n) {
                        (n, w)
                    } else {
                        judge
                            .cuts_for(&p.card.name)
                            .find(|(m, _)| free(m))
                            .map_or((n, w), |(m, mw)| (m, mw))
                    };
                    gain -= mw - w;
                    used.insert(m);
                    m.clone()
                }
                _ => p.cut.clone(),
            };
            picks.push((i, cut));
        }
        let need = min.max(spent.saturating_sub(round.credit() as usize));
        RoundPlan {
            picks,
            gives: gives.read(upto[k], need, f_units + u),
            cost: spent as u32,
            gain,
            expected: lead + LATER_PICKS * (gain - lead),
            se: var.sqrt(),
        }
    };

    let mut ladder: Vec<(u32, f32)> = Vec::new();
    let mut top: Option<(usize, Choice)> = None;
    let mut chosen: Option<(usize, Choice)> = None;
    for (spent, c) in best.iter().enumerate() {
        if let Some(c) = c {
            if top.is_none_or(|(_, t)| c.0 > t.0) {
                top = Some((spent, *c));
                let gain = build(spent, c).expected;
                // Steps smaller than this aren't a choice worth showing.
                if spent > 0 && ladder.last().is_none_or(|(_, g)| gain > g + 0.2) {
                    ladder.push((spent as u32, gain));
                }
            }
        }
        if spent == round.budget.min(MAX_BUDGET) as usize {
            chosen = top;
        }
    }
    let best = match chosen {
        Some((spent, c)) => Ok(build(spent, &c)),
        None if f_cost > round.budget => Err(format!(
            "The cards you chose cost {f_cost} VP, more than the {} VP you want to spend.",
            round.budget
        )),
        None => Err("Your spare cards can't pay for the cards you chose: a rare needs a rare traded in the same round, a mythic a mythic or two rares.".into()),
    };
    Plans { best, ladder }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (CardDb, Deck, Rules) {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut db = CardDb::load(&dir.join("data/cards.json")).unwrap();
        db.attach_ratings(&dir.join("data"));
        let deck = Deck::load(
            &dir.join("league_data/decks/Brom - Thanos 75-card singleton (Dec 17).txt"),
            &db,
        )
        .unwrap();
        let mut rules = Rules::default();
        league::apply_session(&mut rules, 6).unwrap();
        (db, deck, rules)
    }

    /// The deck plus one copy each of `spares`.
    fn pool_with(deck: &Deck, spares: &[&str]) -> Collection {
        let mut counts = deck.cards.clone();
        for s in spares {
            *counts.entry(s.to_string()).or_insert(0) += 1;
        }
        Collection::new("none.txt".into(), counts)
    }

    fn offer(judge: &Judge, name: &str, gain: f32) -> Pick {
        let c = judge.db.get(name).unwrap();
        let mut p = judge.pick(c, Origin::Pool, claim_cost(c), &Tested::new()).unwrap();
        p.gain = gain;
        p
    }

    /// Cards of a rarity that could go in the deck but aren't in it.
    fn names(judge: &Judge, rarity: &str, n: usize) -> Vec<String> {
        let none = Collection::new("none.txt".into(), Default::default());
        judge
            .db
            .cards
            .iter()
            .filter(|c| c.rarity == rarity && !c.is_land() && judge.fits(c, &none))
            .take(n)
            .map(|c| c.name.clone())
            .collect()
    }

    /// A plan's own promises: it pays for itself, meets the minimum and the rarity floor,
    /// and trades in only spares and cards its picks replace.
    fn check(p: &RoundPlan, offers: &[Pick], round: &Round) {
        assert!(p.cost <= round.budget);
        assert!(p.vp_in() >= round.minimum(), "minimum: {} VP in", p.vp_in());
        assert!(p.vp_in() + round.credit() >= p.cost, "paid for");
        let want: u32 = p
            .picks
            .iter()
            .filter(|(i, _)| offers[*i].origin == Origin::Pool)
            .map(|(i, _)| floor_units(&offers[*i].card))
            .sum();
        assert!(p.gives.iter().map(|g| floor_units(&g.card)).sum::<u32>() >= want, "rarity floor");
        let cuts: Vec<&String> =
            p.picks.iter().filter(|(i, _)| !offers[*i].card.is_land()).map(|(_, c)| c).collect();
        let distinct: BTreeSet<&&String> = cuts.iter().collect();
        assert_eq!(distinct.len(), cuts.len(), "each spell replaces another card");
        assert!(p.gives.iter().all(|g| !g.from_deck || cuts.contains(&&g.card.name)));
    }

    /// Small rounds with made-up gains: the planner's answer against trying every set of
    /// picks and every set of trade-ins.
    #[test]
    fn plans_match_trying_everything() {
        let (db, deck, mut rules) = setup();
        rules.keep.clear();
        let mut judge = Judge::new(&deck, &db, &rules).unwrap();
        judge.guard = false;
        let mut rng = crate::analysis::Rng::new(7);
        let (c, u, r, m) = (
            names(&judge, "common", 12),
            names(&judge, "uncommon", 12),
            names(&judge, "rare", 12),
            names(&judge, "mythic", 8),
        );
        for case in 0..30 {
            let spare: Vec<&str> = [&c[..4], &u[..2], &r[..1 + case % 2], &m[..case / 3 % 2]]
                .concat()
                .iter()
                .map(|s| judge.db.get(s).unwrap().name.as_str())
                .collect();
            let coll = pool_with(&deck, &spare);
            let mut offers: Vec<Pick> = [&c[6..8], &u[6..8], &r[6..9], &m[6..7]]
                .concat()
                .iter()
                .map(|n| offer(&judge, n, (rng.next() % 300) as f32 / 100.0))
                .collect();
            offers[7].gain += 2.0;
            let round = Round {
                budget: 6 + (rng.next() % 40) as u32,
                wins: (rng.next() % 3) as u32,
                debt: (rng.next() % 3) as u32,
                ..Default::default()
            };
            // Every set of picks, each with its cheapest trade-ins.
            let sp: Vec<(u32, u32, f32)> = league::spares(&deck, &db, &coll, &rules)
                .iter()
                .map(|t| (t.vp, floor_units(t.card), VP_LOSS * t.vp as f32 + 0.01 * t.keep_value))
                .collect();
            let mut most = f32::NEG_INFINITY;
            for set in 0u32..1 << offers.len() {
                let chosen = || (0..offers.len()).filter(|i| set >> i & 1 == 1).map(|i| &offers[i]);
                let cost: u32 = chosen().map(|p| p.cost).sum();
                let k = chosen().count();
                if cost > round.budget || k > MAX_PICKS {
                    continue;
                }
                let floor: u32 = chosen().map(|p| floor_units(&p.card)).sum();
                let mut give = sp.clone();
                give.extend(judge.cuts[..k].iter().map(|(n, _)| {
                    let c = db.get(n).unwrap();
                    let vp = league::vp_value(c);
                    (vp, floor_units(c), DECK_CARD_LOSS + VP_LOSS * vp as f32)
                }));
                let need = round.minimum().max(cost.saturating_sub(round.credit()));
                let least = (0u32..1 << give.len())
                    .filter_map(|t| {
                        let (mut vp, mut un, mut loss) = (0, 0, 0.0);
                        for (i, g) in give.iter().enumerate() {
                            if t >> i & 1 == 1 {
                                vp += g.0;
                                un += g.1;
                                loss += g.2;
                            }
                        }
                        (vp >= need && un >= floor).then_some(loss)
                    })
                    .fold(f32::INFINITY, f32::min);
                let gain: f32 = chosen().map(|p| p.gain - PICK_LOSS).sum::<f32>()
                    - judge.cuts[..k].iter().map(|c| c.1 - judge.cuts[0].1).sum::<f32>();
                most = most.max(gain - least);
            }
            match plan(&judge, &offers, &coll, &round).best {
                Ok(p) => {
                    check(&p, &offers, &round);
                    let loss: f32 = p
                        .gives
                        .iter()
                        .map(|g| match g.from_deck {
                            true => DECK_CARD_LOSS + VP_LOSS * g.vp as f32,
                            false => {
                                let t = league::spares(&deck, &db, &coll, &rules);
                                let t = t.iter().find(|t| t.card.name == g.card.name).unwrap();
                                VP_LOSS * t.vp as f32 + 0.01 * t.keep_value
                            }
                        })
                        .sum();
                    let got = p.gain - PICK_LOSS * p.picks.len() as f32 - loss;
                    assert!((got - most).abs() < 0.01, "case {case}: {got} against {most}");
                }
                Err(e) => assert!(most == f32::NEG_INFINITY, "case {case}: {e}, but {most}"),
            }
        }
    }

    /// Real cards: a rare pick brings a rare trade-in along, two rares two.
    #[test]
    fn the_rarity_floor_counts_every_rare() {
        let (db, deck, rules) = setup();
        let judge = Judge::new(&deck, &db, &rules).unwrap();
        let r = names(&judge, "rare", 6);
        let u = names(&judge, "uncommon", 12);
        let offers = vec![offer(&judge, &r[0], 3.0), offer(&judge, &r[1], 2.5)];
        let round = Round { budget: 16, ..Default::default() };
        let mut spare: Vec<&str> = u.iter().map(|s| s.as_str()).collect();
        spare.extend([r[4].as_str(), r[5].as_str()]);
        let p = plan(&judge, &offers, &pool_with(&deck, &spare), &round).best.unwrap();
        check(&p, &offers, &round);
        assert_eq!(p.picks.len(), 2);
        assert!(p.gives.iter().all(|g| !g.from_deck));
        // The best pick counts in full, the other one in part.
        assert!((p.expected - (3.0 + LATER_PICKS * (p.gain - 3.0))).abs() < 1e-4);
        assert!(p.expected < p.gain && p.expected > 3.0);
        // One pick at half the budget, and the ladder shows both steps.
        let round = Round { budget: 10, ..round };
        let plans = plan(&judge, &offers, &pool_with(&deck, &spare), &round);
        assert_eq!(plans.best.unwrap().picks.len(), 1);
        assert_eq!(plans.ladder.iter().map(|l| l.0).collect::<Vec<_>>(), [8, 16]);
    }

    #[test]
    fn debt_raises_the_minimum_and_not_the_credit() {
        let round = Round { wins: 2, debt: 3, ..Default::default() };
        assert_eq!((round.credit(), round.minimum()), (10, 13));
    }

    #[test]
    fn a_round_that_cannot_be_paid_says_so() {
        let (db, deck, rules) = setup();
        let judge = Judge::new(&deck, &db, &rules).unwrap();
        let u = names(&judge, "uncommon", 12);
        let r = names(&judge, "rare", 2);
        let offers = vec![offer(&judge, &r[0], 3.0)];
        // Too few spares for the weekly minimum.
        let e = plan(&judge, &offers, &pool_with(&deck, &[&u[0]]), &Round::default()).best;
        assert!(e.unwrap_err().contains("becomes debt"));
        // A card the player chose costs more than the budget.
        let spare: Vec<&str> = u.iter().map(|s| s.as_str()).collect();
        let round = Round { budget: 4, wanted: vec![r[0].clone()], ..Default::default() };
        let e = plan(&judge, &offers, &pool_with(&deck, &spare), &round).best;
        assert!(e.unwrap_err().contains("cost 8 VP"));
    }

    #[test]
    fn offers_leave_out_what_cannot_be_bought_or_played() {
        let (db, deck, rules) = setup();
        let judge = Judge::new(&deck, &db, &rules).unwrap();
        let r = names(&judge, "rare", 4);
        let pool = Collection::new(
            "none.txt".into(),
            [(r[0].clone(), 1), (r[1].clone(), 1), (r[3].clone(), 1), (deck.cards.keys().next().unwrap().clone(), 1)].into(),
        );
        let coll = pool_with(&deck, &[&r[3]]);
        let round = Round { extra: vec![r[2].clone(), r[0].clone()], ..Default::default() };
        let tested = Tested::from([(
            r[2].clone(),
            (Measure { gain: 0.09, stderr: 0.001, games: 9000 }, judge.cuts[1].0.clone()),
        )]);
        let v = on_offer(&judge, &coll, &pool, &[r[1].clone()], &round, &tested);
        let of = |o: Origin| v.iter().filter(|p| p.origin == o).collect::<Vec<_>>();
        assert_eq!(of(Origin::Pool).len(), 2, "one not claimable, one in the deck, one owned as a spare, one twice");
        // Played results lead, with the card they replaced.
        assert_eq!((&v[0].card.name, v[0].basis), (&r[2], Basis::Tested));
        assert!((v[0].gain - 9.0).abs() < 0.5);
        assert_eq!(v[0].cut, judge.cuts[1].0);
        // Sold Shop items and owned Skill Tree cards are gone; the next tree card costs 9.
        assert!(v.iter().all(|p| p.card.name != "Propaganda" && p.card.name != "Command Tower"));
        assert!(of(Origin::Tree).iter().all(|p| p.cost == 9));
        assert!(of(Origin::Shop).iter().all(|p| p.cost == 30));
        // A land nobody measured is not given a made-up gain.
        let orchard = v.iter().find(|p| p.card.name == "Exotic Orchard").unwrap();
        assert_eq!(orchard.basis, Basis::Unknown);
        assert!(db.get(&orchard.cut).unwrap().is_basic());
        let round = Round { shop_used: true, ..round };
        let v = on_offer(&judge, &coll, &pool, &[], &round, &Tested::new());
        assert!(v.iter().all(|p| p.origin != Origin::Shop));
    }
}
