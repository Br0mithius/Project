//! The learned pilot (`ai::exp::LEARNED`): a small network that picks a main-phase play among
//! the ones the look-ahead would try (`search`). It was trained on that search's own scores, two
//! rounds on (`teach`; research/ai/learned-pilot.md), so it plays some of the look-ahead's
//! better choices without playing copies of the game. The network is `data/pilot_net.bin`.
//!
//! Only sums, products and comparisons of `f32` here: desktop and browser play the same.
use super::ai::{self, Act};
use super::compile::*;
use super::state::*;
use super::{CastOpts, Src};
use crate::abilities::{Effect, Target, Whose};
use crate::value::effect_value;

/// Numbers about the board.
pub const STATE: usize = 40;
/// Kinds of effect told apart, and the ability groups they are counted in.
const KINDS: usize = 27;
const GROUPS: usize = 3;
const PLAIN: usize = 72;
/// Numbers about a candidate.
pub const CAND: usize = PLAIN + KINDS * GROUPS;

fn kind(e: &Effect) -> usize {
    let mass = |t: &Target| usize::from(t.mass);
    match e {
        Effect::Destroy(t) | Effect::Exile { target: t, .. } if t.whose != Whose::Yours => mass(t),
        Effect::GainControl(_) | Effect::Fight(_) => 0,
        Effect::Shrink { to, .. } => mass(to),
        Effect::Damage { to, .. } if to.mass => 1,
        Effect::Damage { .. } => 2,
        Effect::Bounce(_) | Effect::Lock { .. } | Effect::Goad => 3,
        Effect::Edict { .. } => 4,
        Effect::CounterSpell => 5,
        Effect::Draw { you: true, .. } => 6,
        Effect::Loot | Effect::Scry(_) | Effect::Dig => 7,
        Effect::Discard { .. } => 8,
        Effect::Mill { .. } => 9,
        Effect::Tokens { .. } | Effect::Amass(_) => 10,
        Effect::ItemTokens { .. } => 11,
        Effect::PlusCounters { .. } | Effect::Proliferate => 12,
        Effect::Pump { to, .. } | Effect::Grant { to, .. } => 13 + mass(to),
        Effect::GainLife(_) => 15,
        Effect::Drain { .. } => 16,
        Effect::AddMana(_) => 17,
        Effect::FetchLand { .. } => 18,
        Effect::Rule(r) if r == "extra turn" => 25,
        Effect::Rule(_) => 26,
        Effect::Reanimate | Effect::Regrowth | Effect::Recast => 19,
        Effect::Tutor | Effect::FreeSpell => 20,
        Effect::Untap(_) | Effect::ExtraCombat => 21,
        Effect::Copy | Effect::Blink => 22,
        Effect::Empower(_) | Effect::OtherCounters(_) => 23,
        _ => 24,
    }
}

/// Seats at the largest table.
const SEATS: usize = 8;

/// Which group an ability is counted in: happens at once, keeps happening, or is paid for.
fn group(a: &SimAbility) -> usize {
    match a.trig {
        Trig::Spell | Trig::Enters | Trig::Chapter(_) | Trig::Reflexive => 0,
        Trig::Activated { .. } | Trig::PowerUp(_) | Trig::Loyalty(_) => 2,
        _ => 1,
    }
}

/// A main-phase choice as the bot sees it.
pub(crate) struct Choice<'a> {
    pub p: usize,
    /// Value (before `CREATURES_FIRST`), cost and action.
    pub(crate) opts: &'a [(f32, u32, Act)],
    /// Mana the seat could make, and how much of it isn't held back.
    pub avail: u32,
    pub budget: u32,
    /// What the best plan for that mana is worth.
    pub plan: f32,
}

/// The board as the seat sees it.
pub(crate) fn state(g: &Game, ch: &Choice) -> [f32; STATE] {
    let Choice {
        p,
        opts,
        avail,
        budget,
        plan,
    } = *ch;
    let n = opts.len();
    let players = g.players.len();
    let who: [usize; SEATS] = std::array::from_fn(|q| q);
    let mut wins = [[0.0; ai::WIN_FEATURES]; SEATS];
    ai::win_features_of(g, &who[..players], &mut wins, ai::perm_value);
    let me = wins[p];
    let mut s = [0.0; STATE];
    let pl = &g.players[p];
    s[0] = g.round as f32 * 0.1;
    s[1] = avail as f32 * 0.1;
    s[2] = budget as f32 * 0.1;
    s[3] = n as f32 * 0.1;
    s[4] = plan * 0.05;
    s[5] = me[0] / 40.0;
    s[6] = me[1] * 0.1;
    s[7] = me[2] * 0.05;
    s[8] = me[3] * 0.1;
    s[9] = me[4] * 0.02;
    s[10] = me[5] * 0.05;
    s[11] = me[7] * 0.2;
    s[12] = me[8];
    s[13] = me[9] * 0.1;
    s[14] = pl.hand.iter().filter(|&&c| pl.cards[c as usize].is(T_LAND)).count() as f32 * 0.2;
    s[15] = pl.graveyard.len() as f32 * 0.05;
    s[16] = pl.spells_this_turn as f32 * 0.2;
    let (mut ready, mut nready, mut ready_evasive) = (0, 0, 0);
    let (mut reach, mut past) = (-40.0f32, -20.0f32);
    let mut blockers = [0u32; SEATS];
    for x in g.perms.iter().filter(|x| x.is_creature()) {
        if x.ctrl as usize != p {
            blockers[x.ctrl as usize] += u32::from(!x.tapped);
            s[31] = s[31].max(x.p as f32 * 0.1);
            s[32] = s[32].max(x.t as f32 * 0.1);
        } else if !x.tapped && !x.sick && !x.locked {
            ready += x.p.max(0) as i32;
            nready += 1;
            if x.has(FLYING | UNBLOCKABLE) {
                ready_evasive += x.p.max(0) as i32;
            }
        }
    }
    s[17] = ready as f32 * 0.05;
    s[18] = nready as f32 * 0.1;
    s[19] = me[6] * 0.05;
    let mut fewest = 99.0f32;
    let mut lowest = 200.0f32;
    for o in g.opponents(p) {
        let f = &wins[o];
        s[20] += 0.25;
        s[21] = s[21].max(f[2] * 0.05);
        s[22] += f[2] * 0.02;
        s[23] = s[23].max(f[4] * 0.02);
        s[24] += f[4] * 0.01;
        s[25] += f[1] * 0.05;
        lowest = lowest.min(f[0]);
        let bl = blockers[o];
        fewest = fewest.min(bl as f32);
        // Swinging at this one: how far short of lethal, and with how many past blockers.
        reach = reach.max(ready as f32 - f[0]);
        past = past.max(nready as f32 - bl as f32);
    }
    s[28] = reach.max(-40.0) * 0.05;
    s[29] = past * 0.1;
    s[30] = ready_evasive as f32 * 0.05;
    for (o, q) in g.players.iter().enumerate() {
        let bodies = q.graveyard.iter().filter(|&&c| q.cards[c as usize].is(T_CREATURE)).count() as f32;
        s[34] += bodies;
        if o == p {
            s[33] = bodies * 0.1;
        }
    }
    s[34] *= 0.03;
    s[35] = opts.iter().map(|o| o.1).sum::<u32>() as f32 * 0.02;
    s[36] = opts.iter().map(|o| o.0).fold(0.0, f32::max) * 0.05;
    s[37] = opts.iter().filter(|o| ai::waits_for_combat(g, p, &o.2)).count() as f32 * 0.2;
    s[38] = f32::from(pl.lands_played > 0);
    s[39] = pl.library.len() as f32 * 0.02;
    s[26] = lowest / 40.0;
    s[27] = fewest * 0.1;
    s
}

/// One candidate: `opts[k]`, or stopping (`None`); `own` if it is the ordinary bot's.
pub(crate) fn cand(g: &Game, ch: &Choice, k: Option<usize>, own: bool) -> [f32; CAND] {
    let Choice {
        p,
        opts,
        avail,
        budget,
        plan,
    } = *ch;
    let mut f = [0.0; CAND];
    f[0] = f32::from(own);
    let Some(k) = k else {
        f[1] = 1.0;
        f[5] = avail as f32 * 0.1;
        f[7] = -plan * 0.05;
        return f;
    };
    let (v, cost, act) = opts[k];
    f[2] = v * 0.1;
    f[3] = cost as f32 * 0.1;
    f[4] = cost as f32 / avail.max(1) as f32;
    f[5] = (avail - cost.min(avail)) as f32 * 0.1;
    let rest = ai::plan_worth(opts, budget.saturating_sub(cost), Some(k));
    f[6] = rest * 0.05;
    f[7] = (v + rest - plan) * 0.05;
    f[8] = opts.iter().filter(|o| o.0 > v).count() as f32 * 0.1;
    f[9] = f32::from(cost <= budget);
    f[10] = f32::from(ai::waits_for_combat(g, p, &act));
    f[11] = v / (cost + 1) as f32 * 0.3;
    let mut card: Option<&SimCard> = None;
    // The creature it is about (whose ability, or who gets the Equipment).
    let body = |f: &mut [f32; CAND], i: usize| {
        let x = &g.perms[i];
        if x.is_creature() {
            f[56] = x.p as f32 * 0.1;
            f[57] = x.t as f32 * 0.1;
            f[58] = f32::from(x.has(FLYING | UNBLOCKABLE));
            f[59] = f32::from(x.has(TRAMPLE | MENACE));
            f[60] = f32::from(x.has(DOUBLE_STRIKE | FIRST_STRIKE));
            f[61] = f32::from(x.has(LIFELINK));
            f[62] = f32::from(x.has(DEATHTOUCH));
            f[63] = f32::from(!x.sick && !x.tapped && !x.locked);
            f[64] = f32::from(x.commander > 0);
            f[65] = f32::from(g.perms.iter().filter(|y| y.attached == Some(x.id)).count() as u8);
        }
    };
    let mut one: Option<&SimAbility> = None;
    match act {
        Act::Cast(src, o) => {
            f[12] = 1.0;
            f[18] = f32::from(matches!(src, Src::Command(_)));
            f[19] = f32::from(!matches!(src, Src::Command(_) | Src::Hand(_)));
            f[20] = f32::from(o.kicker || o.overload || o.teamwork || o.offspring);
            f[21] = o.x.unwrap_or(0) as f32 * 0.1;
            f[22] = f32::from(o.back);
            card = named(g, p, src, o);
        }
        Act::Activate(id, a) => {
            f[13] = 1.0;
            if let Some(i) = g.idx(id) {
                let x = &g.perms[i];
                card = x.card.map(|r| g.card(r));
                one = g.abilities_of(x).get(a);
                f[23] = f32::from(x.is_creature());
                f[24] = f32::from(x.sick);
                f[25] = ai::perm_value(g, i) * 0.1;
                body(&mut f, i);
            }
        }
        Act::ActivateGy(..) => f[14] = 1.0,
        Act::Equip(e, t) => {
            f[15] = 1.0;
            card = g.idx(e).and_then(|i| g.perms[i].card).map(|r| g.card(r));
            if let Some(i) = g.idx(t) {
                f[24] = f32::from(g.perms[i].sick || g.perms[i].tapped);
                f[25] = ai::perm_value(g, i) * 0.1;
                body(&mut f, i);
            }
            f[26] = f32::from(
                g.idx(e).is_some_and(|i| g.perms[i].attached.is_some()),
            );
        }
        // (Newer than the training: only its value and cost are known.)
        Act::CopyExiled(_) => {}
        Act::Cycle(h) => {
            f[16] = 1.0;
            card = Some(&g.players[p].cards[g.players[p].hand[h] as usize]);
        }
        Act::ActivateHand(h, _) => {
            f[17] = 1.0;
            card = Some(&g.players[p].cards[g.players[p].hand[h] as usize]);
        }
    }
    if let Some(a) = one {
        if let Trig::Activated {
            tap, sac_self, sac_other, discard, life, ..
        } = &a.trig
        {
            f[27] = f32::from(*tap);
            f[28] = f32::from(*sac_self);
            f[29] = f32::from(*sac_other);
            f[30] = f32::from(*discard);
            f[31] = *life as f32 * 0.2;
        }
        f[32] = f32::from(matches!(a.trig, Trig::PowerUp(_)));
        f[33] = f32::from(matches!(a.trig, Trig::Loyalty(_)));
        effects(&mut f, a, 0);
    }
    if let Some(c) = card {
        let t = |b: u16| f32::from(c.types & b != 0);
        for (i, b) in [
            T_CREATURE,
            T_ARTIFACT,
            T_ENCHANTMENT,
            T_INSTANT,
            T_SORCERY,
            T_EQUIPMENT,
            T_AURA,
            T_VEHICLE,
            T_LEGENDARY,
        ]
        .into_iter()
        .enumerate()
        {
            f[34 + i] = t(b);
        }
        f[43] = c.mv as f32 * 0.1;
        f[44] = c.power as f32 * 0.1;
        f[45] = c.toughness as f32 * 0.1;
        for (i, b) in [
            FLYING | UNBLOCKABLE,
            HASTE,
            DEATHTOUCH,
            LIFELINK,
            VIGILANCE,
            FLASH,
            TRAMPLE | MENACE,
            DEFENDER,
        ]
        .into_iter()
        .enumerate()
        {
            f[46 + i] = f32::from(c.kw & b != 0);
        }
        let kw = c.kw;
        let gives = |k: &str| {
            c.abilities.iter().any(|a| {
                a.effects
                    .iter()
                    .any(|e| matches!(e, Effect::Grant { keywords, .. } if keywords.iter().any(|x| x == k)))
            })
        };
        f[66] = f32::from(kw & (DOUBLE_STRIKE | FIRST_STRIKE) != 0);
        f[67] = f32::from(kw & (HEXPROOF | INDESTRUCTIBLE | SHROUD) != 0);
        f[68] = f32::from(gives("double strike"));
        f[69] = f32::from(gives("deathtouch") || gives("lifelink"));
        f[70] = f32::from(c.enters_tapped);
        f[71] = f32::from(c.types & T_PLANESWALKER != 0);
        f[54] = f32::from(c.mana_ability);
        f[55] = c.value * 0.1;
        if one.is_none() {
            let back = f[22] > 0.0;
            for a in ai::spell_abilities(c, back) {
                effects(&mut f, a, group(a));
            }
        }
    }
    f
}

fn effects(f: &mut [f32; CAND], a: &SimAbility, group: usize) {
    for e in &a.effects {
        f[PLAIN + group * KINDS + kind(e)] += effect_value(e) * 0.2;
    }
}

fn named<'a>(g: &Game<'a>, p: usize, src: Src, o: CastOpts) -> Option<&'a SimCard> {
    let (idx, _) = g.spell_card(p, src, o)?;
    let cards: &'a [SimCard] = g.players[g.spell_list(p, src)].cards;
    Some(&cards[idx as usize])
}

/// Units of the two hidden layers.
const H1: usize = 32;
const H2: usize = 16;

/// The network: board, candidate and the bot's own pick in, one number out; the highest wins.
/// Little-endian `f32`s: layer count, sizes, then each layer's weights (by input) and biases.
/// Small on purpose: at twice the width it learned no more and cost the simulator speed.
pub struct Net<const S: usize = STATE, const C: usize = CAND> {
    /// A row for each input.
    first: Vec<[f32; H1]>,
    first_bias: [f32; H1],
    second: [[f32; H2]; H1],
    second_bias: [f32; H2],
    last: [f32; H2],
    last_bias: f32,
}

impl<const S: usize, const C: usize> Net<S, C> {
    pub fn read(b: &[u8]) -> Self {
        let mut v = b
            .chunks_exact(4)
            .map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]));
        let sizes = [4, S + 2 * C, H1, H2, 1];
        for n in sizes {
            assert_eq!(v.next(), Some(n as f32), "the network's sizes");
        }
        let mut next = || v.next().expect("the whole network");
        let net = Net {
            first: (0..sizes[1]).map(|_| std::array::from_fn(|_| next())).collect(),
            first_bias: std::array::from_fn(|_| next()),
            second: std::array::from_fn(|_| std::array::from_fn(|_| next())),
            second_bias: std::array::from_fn(|_| next()),
            last: std::array::from_fn(|_| next()),
            last_bias: next(),
        };
        assert!(v.next().is_none(), "nothing after the network");
        net
    }

    /// Adds inputs `x`, the first of them number `at`, to the first layer's sums.
    fn feed(&self, sums: &mut [f32; H1], x: &[f32], at: usize) {
        // The inputs that aren't zero (most are: eight at a time are passed over) ...
        let mut used = [0u8; C];
        let mut n = 0;
        let mut note = |i: usize| {
            used[n] = i as u8;
            n += usize::from(x[i] != 0.0);
        };
        let blocks = x.chunks_exact(8);
        let rest = x.len() - blocks.remainder().len();
        for (c, x) in blocks.enumerate() {
            if x.iter().fold(0, |a, v| a | v.to_bits()) != 0 {
                (c * 8..c * 8 + 8).for_each(&mut note);
            }
        }
        (rest..x.len()).for_each(&mut note);
        let rows = &self.first[at..at + x.len()];
        // ... go in half a layer at a time, which fits the processor's registers.
        for half in [0, H1 / 2] {
            let mut part: [f32; H1 / 2] = std::array::from_fn(|k| sums[half + k]);
            for &i in &used[..n] {
                let v = x[i as usize].clamp(-LIMIT, LIMIT);
                let row: &[f32; H1 / 2] = rows[i as usize][half..half + H1 / 2].try_into().unwrap();
                for (s, w) in part.iter_mut().zip(row) {
                    *s += v * w;
                }
            }
            sums[half..half + H1 / 2].copy_from_slice(&part);
        }
    }

    /// What every candidate of this choice shares.
    pub fn start(&self, state: &[f32; S], own: &[f32; C]) -> [f32; H1] {
        let mut sums = self.first_bias;
        self.feed(&mut sums, state, 0);
        self.feed(&mut sums, own, S + C);
        sums
    }

    pub fn score(&self, start: &[f32; H1], cand: &[f32; C]) -> f32 {
        let mut x = *start;
        self.feed(&mut x, cand, S);
        let mut y = self.second_bias;
        for (v, row) in x.iter().zip(&self.second) {
            if *v > 0.0 {
                for (s, w) in y.iter_mut().zip(row) {
                    *s += v * w;
                }
            }
        }
        let mut out = self.last_bias;
        for (v, w) in y.iter().zip(&self.last) {
            if *v > 0.0 {
                out += v * w;
            }
        }
        out
    }
}

/// Inputs are cut off here (so is the training data).
const LIMIT: f32 = 4.0;

/// The network in use: the app's, or a file's (`MSH_PILOT_NET`, for experiments).
pub fn net() -> &'static Net {
    static NET: std::sync::OnceLock<Net> = std::sync::OnceLock::new();
    NET.get_or_init(|| match std::env::var_os("MSH_PILOT_NET") {
        Some(f) => Net::read(&std::fs::read(f).expect("MSH_PILOT_NET")),
        None => Net::read(include_bytes!("../../data/pilot_net.bin")),
    })
}

/// The candidate (0..`n` of `moves`; 0 is the ordinary bot's own) the network rates highest.
pub(crate) fn best(g: &Game, ch: &Choice, moves: &[Option<usize>]) -> usize {
    let net = net();
    let own = cand(g, ch, moves[0], true);
    let start = net.start(&state(g, ch), &own);
    let mut best = (0, net.score(&start, &own));
    for (m, &k) in moves.iter().enumerate().skip(1) {
        let v = net.score(&start, &cand(g, ch, k, false));
        if v > best.1 {
            best = (m, v);
        }
    }
    best.0
}

/// Writing down choices with the look-ahead's scores, to learn from (`ai::exp::TEACH`,
/// `examples/teach_games.rs`).
pub mod teach {
    use std::cell::RefCell;

    thread_local! {
        /// The numbers written so far, while this thread collects.
        pub static OUT: RefCell<Option<Vec<f32>>> = const { RefCell::new(None) };
        /// This game's scores, `scores`: written down, or read if there from the start.
        pub static SCORES: RefCell<Scores> = const { RefCell::new(Scores { all: Vec::new(), read: None }) };
    }

    /// Every choice of a game as the look-ahead scored it: the number of plays and of deals,
    /// then every play's score, deal by deal.
    #[derive(Default)]
    pub struct Scores {
        pub all: Vec<f32>,
        /// How far they are read, when they were known before the game.
        pub read: Option<usize>,
    }

    /// The scores of the next choice, `n` plays: the known ones, or `make`'s, written down. So
    /// the slow part is done once, and other numbers about the same choices can be tried.
    pub fn scores(n: usize, make: impl FnOnce() -> Vec<Vec<f64>>) -> Vec<Vec<f64>> {
        let known = SCORES.with(|s| {
            let s = &mut *s.borrow_mut();
            let at = s.read.as_mut()?;
            assert_eq!(s.all.get(*at), Some(&(n as f32)), "another game than was scored");
            let deals = s.all[*at + 1] as usize;
            let from = *at + 2;
            *at = from + n * deals;
            Some(s.all[from..*at].to_vec())
        });
        let flat = known.unwrap_or_else(|| {
            let t = make();
            let flat: Vec<f32> = t.iter().flatten().map(|&x| x as f32).collect();
            SCORES.with(|s| {
                let all = &mut s.borrow_mut().all;
                all.extend([n as f32, t.len() as f32]);
                all.extend(&flat);
            });
            flat
        });
        flat.chunks(n).map(|d| d.iter().map(|&x| x as f64).collect()).collect()
    }

    pub fn put(v: &[f32]) {
        OUT.with(|o| {
            if let Some(o) = o.borrow_mut().as_mut() {
                o.extend_from_slice(v);
            }
        });
    }

    pub fn on() -> bool {
        OUT.with(|o| o.borrow().is_some())
    }
}
