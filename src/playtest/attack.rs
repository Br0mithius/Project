//! The learned attack (`ai::exp::ATTACK_NET`): a small network picks between the bot's own attack
//! (`ai::declare_attacks`) and others made from it: everyone at one player, nobody, the same attack
//! at somebody else, one creature more or fewer. It learned from such attacks played to the end
//! of the game (`teach_attack`; research/ai/learned-attacks.md).
//!
//! Only sums, products and comparisons of `f32` here (and `exp` as `weight_from` has it): desktop
//! and browser play the same.
use super::super::combat::Def;
use super::super::learned::{Net, teach};
use super::super::search;
use super::*;

/// An attack, told by how it is made: what is ready to attack can still change between the
/// main phase, where it is chosen, and the declaration (a Vehicle is crewed).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Way {
    /// The bot's own.
    Own,
    /// Only what must attack.
    Nobody,
    /// The bot's attackers, all at this player.
    Move(usize),
    /// Everyone at this player.
    All(usize),
    /// Everyone nothing of this player's can block, at them.
    Past(usize),
    /// The half of the team with the most power for its toughness, at this player.
    Half(usize),
    /// One fewer than the bot's own.
    Less(u32),
    /// One more, at this player.
    More(u32, usize),
}

/// Attacks tried at most.
pub const WAYS: usize = 14;

type Attackers = Vec<(u32, Def)>;

/// `p`'s creatures that can attack, the most powerful first.
fn ready(g: &Game, p: usize) -> Vec<usize> {
    let mut v: Vec<usize> = (0..g.perms.len())
        .filter(|&i| g.perms[i].ctrl as usize == p && g.can_attack(i))
        .collect();
    v.sort_by_key(|&i| (-g.perms[i].p, -g.perms[i].t));
    v
}

/// The attack `way` stands for; `own`: the bot's.
pub fn attackers(g: &Game, p: usize, own: &[(u32, Def)], way: Way) -> Attackers {
    let ready = ready(g, p);
    let at = |o: usize, keep: &dyn Fn(usize) -> bool| -> Attackers {
        ready
            .iter()
            .filter(|&&i| g.may_attack_player(i, o) && keep(i) && !lifeline(g, i))
            .map(|&i| (g.perms[i].id, Def::Player(o)))
            .collect()
    };
    let mut out = match way {
        Way::Own => return own.to_vec(),
        Way::Nobody => Vec::new(),
        Way::Move(o) => own
            .iter()
            .map(|&(id, d)| {
                let may = g.idx(id).is_some_and(|i| g.may_attack_player(i, o));
                (id, if may { Def::Player(o) } else { d })
            })
            .collect(),
        Way::All(o) => at(o, &|_| true),
        Way::Past(o) => at(o, &|i| evades_all(g, o, i)),
        Way::Half(o) => {
            let mut v = ready.clone();
            v.sort_by_key(|&i| g.perms[i].t - g.perms[i].p);
            v.truncate(ready.len().div_ceil(2));
            at(o, &|i| v.contains(&i))
        }
        Way::Less(id) => own.iter().copied().filter(|x| x.0 != id).collect(),
        Way::More(id, o) => {
            let mut v = own.to_vec();
            v.retain(|x| x.0 != id);
            v.extend(at(o, &|i| g.perms[i].id == id));
            v
        }
    };
    for x in own {
        let must = g.idx(x.0).is_some_and(|i| g.must_attack(i));
        if must && !out.iter().any(|y| y.0 == x.0) {
            out.push(*x);
        }
    }
    out
}

/// The attacks to choose from, the bot's own first, no two alike. Empty when nothing of `p`'s
/// can attack.
pub fn ways(g: &Game, p: usize, own: &[(u32, Def)]) -> Vec<Way> {
    Board::new(g, p, own).map_or(Vec::new(), |b| b.plans().into_iter().map(|x| x.0).collect())
}

/// The network in use: the app's, or a file's (`MSH_ATTACK_NET`, for experiments).
pub fn net() -> &'static Net<STATE, CAND> {
    static NET: std::sync::OnceLock<Net<STATE, CAND>> = std::sync::OnceLock::new();
    NET.get_or_init(|| match std::env::var_os("MSH_ATTACK_NET") {
        Some(f) => Net::read(&std::fs::read(f).expect("MSH_ATTACK_NET")),
        None => Net::read(include_bytes!("../../data/attack_net.bin")),
    })
}

/// (`exp::ATTACK_NET`) The attack the network rates highest, `own` being the bot's.
pub fn choose(g: &Game, p: usize, own: Attackers) -> Attackers {
    if !exp_on(g, p, exp::ATTACK_NET) {
        return own;
    }
    // Against the last opponent, with no creature of theirs in play, the bot's own attack is
    // right: in 8,183 such choices the network changed 1 in 16, for +0.3 ± 0.4 points. It never
    // saw odd ones (200 life), and there it held back for nothing.
    if let [o] = g.opponents(p)[..] {
        if !g.perms.iter().any(|x| x.ctrl as usize == o && x.is_creature()) {
            return own;
        }
    }
    let _board = g.ext.sources_memo.scope();
    let Some(b) = Board::new(g, p, &own) else { return own };
    let plans = b.plans();
    if plans.len() < 2 {
        return own;
    }
    let net = net();
    let mine = b.cand(&plans[0]);
    let start = net.start(&b.state(), &mine);
    let mut best = (0, net.score(&start, &mine));
    for (k, w) in plans.iter().enumerate().skip(1) {
        let v = net.score(&start, &b.cand(w));
        if v > best.1 {
            best = (k, v);
        }
    }
    if best.0 == 0 {
        return own;
    }
    attackers(g, p, &own, plans[best.0].0)
}

/// Before combat, on a copy: go to combat and attack this `way`.
fn set(c: &mut Game, p: usize, way: Way) {
    c.end_main_phase();
    c.ext.attack_try = Some((p, way));
}

/// (`exp::ATTACK_LOOK`) The look-ahead chooses this turn's attack.
pub(super) fn look(g: &mut Game, p: usize) {
    let ways = ways(g, p, &declare_attacks(g, p));
    let cfg = search::Config {
        deals: tuned!("MSH_ATT_DEALS", 6.0) as u32,
        rounds: tuned!("MSH_ATT_ROUNDS", 2.0) as u32,
        ..search::QUICK
    };
    let b = search::best(g, p, ways.len(), cfg, |c, m| set(c, p, ways[m]));
    if b > 0 {
        g.ext.attack_try = Some((p, ways[b]));
    }
}

/// (Tool) Scores the attacks for training (`MSH_TEACH_ATTACK=1`), before combat; with
/// `exp::TEACH_FOLLOW` the best is played.
pub(super) fn teach_attack(g: &mut Game, p: usize) {
    let one_in = tuned!("MSH_TEACH_ONE_IN", 3.0) as u64;
    if !teach::on() || !(g.tick / 7 + g.next_id as u64 * 5 + g.round as u64).is_multiple_of(one_in) {
        return;
    }
    let own = declare_attacks(g, p);
    // (On a copy: what is worked out here mustn't be remembered by the game that plays on.)
    let ways = ways(&g.copy(), p, &own);
    if ways.len() < 2 {
        return;
    }
    let deals = tuned!("MSH_TEACH_DEALS", 3.0) as u32;
    let rounds = tuned!("MSH_TEACH_ROUNDS", 2.0) as u32;
    let mut t = teach::scores(ways.len(), || {
        search::table(g, p, ways.len(), deals, rounds, |c, m| set(c, p, ways[m]))
    });
    let won = t.split_off(t.len() / 2);
    teach::put(&[ways.len() as f32, deals as f32, p as f32, g.round as f32]);
    let d = deals as f64;
    let mut best = (0, 0.0);
    for (m, w) in ways.iter().enumerate() {
        let (kind, a, b) = match *w {
            Way::Own => (0, 0, 0),
            Way::Nobody => (1, 0, 0),
            Way::Move(o) => (2, o, 0),
            Way::All(o) => (3, o, 0),
            Way::Past(o) => (4, o, 0),
            Way::Half(o) => (5, o, 0),
            Way::Less(id) => (6, id as usize, 0),
            Way::More(id, o) => (7, id as usize, o),
        };
        teach::put(&[kind as f32, a as f32, b as f32]);
        // Half who won, half the chance two rounds on.
        let lead = |k: usize| 0.5 * (won[k][m] - won[k][0]) + 0.5 * (t[k][m] - t[k][0]);
        let mean = (0..t.len()).map(lead).sum::<f64>() / d;
        let var = (0..t.len()).map(|k| (lead(k) - mean).powi(2)).sum::<f64>() / d;
        if mean > (var / (d - 1.0)).sqrt() && mean > best.1 {
            best = (m, mean);
        }
        for r in t.iter().chain(&won) {
            teach::put(&[r[m] as f32]);
        }
    }
    if best.0 > 0 && exp_on(g, p, exp::TEACH_FOLLOW) {
        g.ext.attack_try = Some((p, ways[best.0]));
    }
    if tuned!("MSH_ATT_FEATS", 0.0) > 0.0 {
        PENDING.set(Some((p, g.ext.turn_no, ways)));
    }
}

thread_local! {
    static PENDING: std::cell::Cell<Option<(usize, u32, Vec<Way>)>> = const { std::cell::Cell::new(None) };
}

/// (Tool) At the declaration: writes what the network is told of the attacks just scored.
pub fn note(g: &Game, p: usize) {
    if g.ext.playout || !teach::on() {
        return;
    }
    let Some((q, turn, ways)) = PENDING.take() else { return };
    if (q, turn) != (p, g.ext.turn_no) {
        return;
    }
    let g = &g.copy();
    let own = declare_attacks(g, p);
    // (Nothing left to attack with: it crewed a Vehicle.)
    let Some(b) = Board::new(g, p, &own) else { return };
    // (A marker: -1 can't start a scored choice.)
    teach::put(&[-1.0, ways.len() as f32]);
    teach::put(&b.state());
    for w in ways {
        teach::put(&b.cand(&(w, b.to(w))));
    }
}

/// Numbers about the board, and about an attack.
pub const STATE: usize = 26;
pub const CAND: usize = 58;

/// Where each creature that can attack goes: a player, `WALKER` (the bot's choice) or `HOME`.
type To = smallvec::SmallVec<[u8; 24]>;
const HOME: u8 = 255;
const WALKER: u8 = 254;
type Plan = (Way, To);

/// One of our creatures that can attack.
struct Mine {
    id: u32,
    i: usize,
    dmg: i32,
    /// Damage it takes to kill it, and what it deals to one blocker.
    hp: i32,
    hits: i32,
    kw: u32,
    value: f32,
    trig: f32,
    must: bool,
    /// (`lifeline`) Stays home unless the bot sends it.
    stays: bool,
    /// Players it may attack, and those who have nothing to block it with (`evades_all`).
    may: u8,
    past: u8,
    /// If attacking takes it from the blockers at home: whether from those against fliers.
    guard: Option<bool>,
    /// Power and toughness.
    size: f32,
    /// What it adds to an attack it is in: whether it is a commander, its value, then its damage
    /// by what goes with it (lifelink, evasion, deathtouch, trample), its attack trigger, and
    /// vigilance.
    adds: [f32; 8],
}

/// An opponent's untapped creature.
struct Foe {
    hits: i32,
    hp: i32,
    kw: u32,
    value: f32,
    /// The attackers it can block.
    can: u64,
}

/// What the network is told is worked out from this.
struct Board<'a, 'g> {
    g: &'a Game<'g>,
    p: usize,
    own: To,
    mine: Vec<Mine>,
    foes: [Vec<Foe>; 8],
    opps: Vec<usize>,
    wins: [[f32; WIN_FEATURES]; 8],
    /// Every player's chance to win.
    chance: [f32; 8],
    weight: [f32; 8],
    /// Damage every creature of the opponents' can do (the most first), whose and how.
    swings: Vec<(i32, u8, u32)>,
    /// Blockers besides the attackers: on the ground, and against fliers.
    home: [i32; 2],
    home_size: f32,
}

/// What an attack on one player should come to, by the blocks they are likely to make.
#[derive(Default)]
struct Clashes {
    through: f32,
    lost: f32,
    lost_n: f32,
    killed: f32,
    blocks: f32,
    trig: f32,
}

/// Every player's `win_features`, and its chance to win.
pub(super) fn odds(g: &Game) -> ([[f32; WIN_FEATURES]; 8], [f32; 8]) {
    let n = g.players.len().min(8);
    let who: [usize; 8] = std::array::from_fn(|q| q);
    let mut wins = [[0.0; WIN_FEATURES]; 8];
    win_features_of(g, &who[..n], &mut wins, perm_value);
    let odds: [f32; 8] = std::array::from_fn(|o| {
        if o < n && g.players[o].alive { win_v2_of(g, &wins[o]) } else { -99.0 }
    });
    let top = odds.iter().copied().fold(f32::MIN, f32::max);
    // (In f64, rounded: the same on desktop and in the browser, see `weight_from`.)
    let e: [f32; 8] = odds.map(|x| ((x - top) as f64).exp() as f32);
    let all: f32 = e.iter().sum();
    (wins, e.map(|x| x / all))
}

impl<'a, 'g> Board<'a, 'g> {
    /// None when nothing can attack anybody.
    fn new(g: &'a Game<'g>, p: usize, own: &[(u32, Def)]) -> Option<Self> {
        let ready = ready(g, p);
        let opps = g.opponents(p);
        if ready.is_empty() || opps.is_empty() {
            return None;
        }
        let (wins, chance) = odds(g);
        let hits = |x: &Perm| g.combat_power(x).max(0) as i32;
        let immune = |x: &Perm| x.has(INDESTRUCTIBLE | NO_DAMAGE);
        let hp = |x: &Perm| if immune(x) { 999 } else { (x.t - x.damage).max(1) as i32 };
        let mut foes: [Vec<Foe>; 8] = Default::default();
        let mut swings = Vec::with_capacity(16);
        let mut blockers: smallvec::SmallVec<[usize; 32]> = smallvec::SmallVec::new();
        let (mut home, mut home_size) = ([0; 2], 0.0);
        for (b, x) in g.perms.iter().enumerate() {
            if !x.is_creature() {
                continue;
            }
            let o = x.ctrl as usize;
            let blocks = !x.tapped && !x.has(CANT_BLOCK);
            if o == p {
                if blocks {
                    home[usize::from(x.has(FLYING | REACH))] += 1;
                    home_size += (x.p + x.t) as f32;
                }
                continue;
            }
            if !opps.contains(&o) {
                continue;
            }
            let dmg = dmg_of(g, x);
            if dmg > 0 && !x.has(DEFENDER) {
                swings.push((dmg, o as u8, x.eff_kw));
            }
            if blocks && !x.locked {
                blockers.push(b);
            }
        }
        let mut can: smallvec::SmallVec<[u64; 32]> = smallvec::smallvec![0; blockers.len()];
        for (k, &a) in ready.iter().take(64).enumerate() {
            for (m, yes) in can.iter_mut().zip(g.who_can_block(&blockers, a)) {
                *m |= u64::from(yes) << k;
            }
        }
        for (&b, can) in blockers.iter().zip(can).filter(|x| x.1 != 0) {
            let x = &g.perms[b];
            foes[x.ctrl as usize & 7].push(Foe { hits: dmg_of(g, x), hp: hp(x), kw: x.eff_kw, value: perm_value(g, b), can });
        }
        swings.sort_by_key(|s| std::cmp::Reverse(s.0));
        for c in castable_blockers(g, p) {
            home[usize::from(c)] += 1;
        }
        let mut mana = None;
        let mine: Vec<Mine> = ready
            .iter()
            .enumerate()
            .map(|(k, &i)| {
                let x = &g.perms[i];
                let bit = |f: &dyn Fn(usize) -> bool| opps.iter().filter(|&&o| f(o)).fold(0, |m, &o| m | 1u8 << (o & 7));
                let trig = g.abilities_of(x).iter().any(|a| matches!(a.trig, Trig::Attacks | Trig::Event(Ev::Tapped, _)));
                // (A crowd: only the first 64 are in `Foe::can`.)
                let blocked = |o: usize| match k {
                    ..64 => foes[o & 7].iter().any(|f| f.can & 1 << k != 0),
                    _ => !evades_all(g, o, i),
                };
                let trig = if trig { attack_trigger_value(g, i, *mana.get_or_insert_with(|| g.mana_available(p))) } else { 0.0 };
                let (dmg, value) = (dmg_of(g, x), perm_value(g, i));
                let on = |b: u32, v: f32| if x.has(b) { v } else { 0.0 };
                let d = dmg as f32;
                Mine {
                    id: x.id,
                    i,
                    dmg,
                    hp: hp(x),
                    hits: hits(x),
                    kw: x.eff_kw,
                    value,
                    trig,
                    guard: (!x.has(VIGILANCE | CANT_BLOCK)).then(|| x.has(FLYING | REACH)),
                    size: (x.p + x.t) as f32,
                    adds: [
                        f32::from(x.commander > 0),
                        value * 0.02,
                        on(LIFELINK, d * 0.1),
                        on(FLYING | UNBLOCKABLE, d * 0.05),
                        on(DEATHTOUCH, 0.3),
                        on(TRAMPLE, d * 0.05),
                        trig * 0.1,
                        on(VIGILANCE, d * 0.05),
                    ],
                    must: g.must_attack(i),
                    stays: lifeline(g, i),
                    may: bit(&|o| g.may_attack_player(i, o)),
                    past: if x.has(FLYING | UNBLOCKABLE) { bit(&|o| !blocked(o)) } else { 0 },
                }
            })
            .collect();
        let own = mine
            .iter()
            .map(|m| match own.iter().find(|x| x.0 == m.id) {
                Some(&(_, Def::Player(o))) => o as u8,
                Some(_) => WALKER,
                None => HOME,
            })
            .collect();
        let mut w = [0.0; 8];
        opps.iter().for_each(|&o| w[o & 7] = weight(g, p, o));
        Some(Board { g, p, own, mine, foes, wins, chance, weight: w, swings, home, home_size, opps })
    }

    /// Whom the bot attacks (with the most creatures), or would rather.
    fn main(&self) -> usize {
        let mut main = (self.opps[0], (0, 0.0f32));
        for &o in &self.opps {
            let k = (self.own.iter().filter(|&&t| t as usize == o).count(), self.weight[o & 7]);
            if k > main.1 {
                main = (o, k);
            }
        }
        main.0
    }

    /// `attackers`, as this board has them.
    fn to(&self, way: Way) -> To {
        let at = |o: usize, keep: &dyn Fn(usize, &Mine) -> bool| -> To {
            let go = |(k, m): (usize, &Mine)| m.may & 1 << (o & 7) != 0 && !m.stays && keep(k, m);
            self.mine.iter().enumerate().map(|x| if go(x) { o as u8 } else { HOME }).collect()
        };
        let mut to = match way {
            Way::Own => return self.own.clone(),
            Way::Nobody => smallvec::smallvec![HOME; self.mine.len()],
            Way::Move(o) => {
                let may = |m: &Mine| m.may & 1 << (o & 7) != 0;
                self.own.iter().zip(&self.mine).map(|(&t, m)| if t != HOME && may(m) { o as u8 } else { t }).collect()
            }
            Way::All(o) => at(o, &|_, _| true),
            Way::Past(o) => at(o, &|_, m| m.past & 1 << (o & 7) != 0),
            Way::Half(o) => {
                let mut v: smallvec::SmallVec<[usize; 24]> = (0..self.mine.len()).collect();
                v.sort_by_key(|&k| {
                    let x = &self.g.perms[self.mine[k].i];
                    x.t - x.p
                });
                v.truncate(self.mine.len().div_ceil(2));
                at(o, &|k, _| v.contains(&k))
            }
            Way::Less(id) => self.own.iter().zip(&self.mine).map(|(&t, m)| if m.id == id { HOME } else { t }).collect(),
            Way::More(id, o) => {
                let one = at(o, &|_, m| m.id == id);
                self.own.iter().zip(&self.mine).zip(one).map(|((&t, m), n)| if m.id == id { n } else { t }).collect()
            }
        };
        for ((t, &own), m) in to.iter_mut().zip(&self.own).zip(&self.mine) {
            if m.must && *t == HOME {
                *t = own;
            }
        }
        to
    }

    /// The attacks to choose from, the bot's own first, no two alike.
    fn plans(&self) -> Vec<Plan> {
        let main = self.main();
        let rest = || self.opps.iter().copied().filter(|&o| o != main);
        let one = self.mine.iter().zip(&self.own).map(|(m, &t)| if t != HOME { Way::Less(m.id) } else { Way::More(m.id, main) });
        let all = [Way::Own, Way::Nobody, Way::All(main)]
            .into_iter()
            .chain(rest().map(Way::All))
            .chain(rest().map(Way::Move))
            .chain([Way::Past(main), Way::Half(main)])
            .chain(one);
        let mut out: Vec<Plan> = Vec::with_capacity(WAYS);
        for w in all {
            let to = self.to(w);
            if out.iter().all(|x| x.1 != to) {
                out.push((w, to));
            }
            if out.len() == WAYS {
                break;
            }
        }
        out
    }

    /// The opponents' damage at us before our next turn (`crack_back`, quicker): those we hit
    /// are likelier to hit back; `home`: our blockers left, on the ground and against fliers.
    fn back(&self, hit: u8, mut home: [i32; 2]) -> f32 {
        let (wh, wo) = if home == [0, 0] { (0.75, 0.375) } else { (0.5, 0.25) };
        let mut sum = 0.0;
        for &(dmg, o, kw) in &self.swings {
            let need = 1 + i32::from(kw & MENACE != 0);
            let ground = if kw & FLYING != 0 { 0 } else { home[0].min(need) };
            if kw & UNBLOCKABLE == 0 && ground + home[1] >= need {
                home[0] -= ground;
                home[1] -= need - ground;
            } else {
                sum += dmg as f32 * if hit & 1 << (o & 7) != 0 { wh } else { wo };
            }
        }
        sum
    }

    fn state(&self) -> [f32; STATE] {
        let (g, p) = (self.g, self.p);
        let me = &self.wins[p];
        let most = |k: usize| self.opps.iter().map(|&o| self.wins[o][k]).fold(0.0, f32::max);
        let sum = |k: usize| self.opps.iter().map(|&o| self.wins[o][k]).sum::<f32>();
        let blockers = |o: usize| self.foes[o & 7].len() as f32;
        [
            g.round as f32 * 0.1,
            me[0] / 40.0,
            me[1] * 0.1,
            me[2] * 0.05,
            me[3] * 0.1,
            me[4] * 0.02,
            me[5] * 0.05,
            me[9] * 0.1,
            self.mine.len() as f32 * 0.1,
            self.mine.iter().map(|m| m.dmg).sum::<i32>() as f32 * 0.05,
            self.opps.len() as f32 * 0.25,
            self.mine.iter().filter(|m| m.past != 0).count() as f32 * 0.2,
            self.chance[p],
            self.opps.iter().map(|&o| self.chance[o]).fold(0.0, f32::max),
            self.back(0, self.home) / me[0].max(1.0),
            (self.home[0] + self.home[1]) as f32 * 0.1,
            sum(2) * 0.02,
            most(2) * 0.05,
            me[8],
            self.opps.iter().map(|&o| self.wins[o][0]).fold(99.0, f32::min) / 40.0,
            self.opps.iter().map(|&o| blockers(o)).sum::<f32>() * 0.05,
            self.opps.iter().map(|&o| blockers(o)).fold(99.0, f32::min) * 0.1,
            most(5) * 0.05,
            sum(5) * 0.02,
            sum(1) * 0.03,
            g.players[p].library.len() as f32 * 0.02,
        ]
    }

    /// The blocks `o` is likely to make against the attackers in `to`, and what comes of them:
    /// each attacker (the biggest first) meets the blocker that gains most, then, if that
    /// would kill `o`, whoever is left jumps in front.
    fn clashes(&self, o: usize, to: &To, life: i32) -> Clashes {
        let mut c = Clashes::default();
        let foes = &self.foes[o & 7];
        let mut used = 0u64;
        let mut open: smallvec::SmallVec<[usize; 24]> = smallvec::SmallVec::new();
        let mut through = 0;
        for (k, m) in self.mine.iter().enumerate().filter(|&(k, _)| to[k] as usize == o) {
            c.trig += m.trig;
            let (akw, first) = (m.kw, FIRST_STRIKE | DOUBLE_STRIKE);
            // (gain, blocker, we lose ours, they lose theirs)
            let mut best: Option<(f32, usize, bool, bool)> = None;
            if akw & MENACE == 0 && k < 64 {
                for (n, f) in foes.iter().enumerate().take(64) {
                    if used & 1 << n != 0 || f.can & 1 << k == 0 {
                        continue;
                    }
                    let kills = f.hits >= m.hp || f.kw & DEATHTOUCH != 0 && f.hits > 0 && m.hp < 999;
                    let dies = m.dmg >= f.hp || akw & DEATHTOUCH != 0 && m.dmg > 0 && f.hp < 999;
                    // Who strikes first may not be hit back.
                    let ahead = akw & first != 0 && f.kw & first == 0 && (m.hits >= f.hp || akw & DEATHTOUCH != 0);
                    let behind = akw & first == 0 && f.kw & first != 0;
                    let (kills, dies) = (kills && !(ahead && dies), dies && !(behind && kills));
                    let gain = if kills { m.value } else { 0.0 } - if dies { f.value } else { 0.0 } + m.dmg as f32 * 0.1;
                    if gain > 0.0 && best.is_none_or(|b| gain > b.0) {
                        best = Some((gain, n, kills, dies));
                    }
                }
            }
            match best {
                None => {
                    open.push(k);
                    through += m.dmg;
                }
                Some((_, n, kills, dies)) => {
                    used |= 1 << n;
                    c.blocks += 1.0;
                    if akw & TRAMPLE != 0 {
                        through += (m.dmg - foes[n].hp).max(0);
                    }
                    if kills {
                        c.lost += m.value;
                        c.lost_n += 1.0;
                    }
                    if dies {
                        c.killed += foes[n].value;
                    }
                }
            }
        }
        for &k in &open {
            if through < life || k >= 64 {
                break;
            }
            let m = &self.mine[k];
            let need = 1 + usize::from(m.kw & MENACE != 0);
            let mut left = foes.iter().enumerate().take(64).filter(|(n, f)| used & 1 << n == 0 && f.can & 1 << k != 0);
            let two = [left.next(), if need > 1 { left.next() } else { None }];
            if two.iter().flatten().count() < need {
                continue;
            }
            through -= m.dmg;
            for (n, f) in two.into_iter().flatten() {
                used |= 1 << n;
                c.blocks += 1.0;
                if m.dmg >= f.hp {
                    c.killed += f.value;
                }
            }
        }
        c.through = through as f32;
        c
    }

    fn cand(&self, (way, to): &Plan) -> [f32; CAND] {
        let (g, p) = (self.g, self.p);
        let mut f = [0.0f32; CAND];
        f[match way {
            Way::Own => 0,
            Way::Nobody => 1,
            Way::Move(_) => 2,
            Way::All(_) => 3,
            Way::Past(_) => 4,
            Way::Half(_) => 5,
            Way::Less(_) => 6,
            Way::More(..) => 7,
        }] = 1.0;
        // By player: how many come and the damage they bring.
        let (mut n, mut dmg) = ([0; 8], [0; 8]);
        let (mut home, mut size, mut sums) = (self.home, self.home_size, [0.0f32; 8]);
        for (&t, m) in to.iter().zip(&self.mine).filter(|x| *x.0 != HOME) {
            f[8] += 0.1;
            if t == WALKER {
                f[45] += 0.5;
            } else {
                n[t as usize & 7] += 1;
                dmg[t as usize & 7] += m.dmg;
            }
            if let Some(k) = m.guard {
                home[usize::from(k)] -= 1;
                size -= m.size;
            }
            (0..8).for_each(|k| sums[k] += m.adds[k]);
            f[51] = f[51].max(m.value * 0.1);
        }
        f[32] = sums[0];
        f[36..43].copy_from_slice(&sums[1..]);
        let team: i32 = self.mine.iter().map(|m| m.dmg).sum();
        let sent: i32 = dmg.iter().sum();
        f[9] = sent as f32 / team.max(1) as f32;
        f[10] = sent as f32 * 0.05;
        let mut main: Option<(i32, usize, f32)> = None;
        let mut hit = 0u8;
        for &o in self.opps.iter().filter(|&&o| n[o & 7] > 0) {
            hit |= 1 << (o & 7);
            let his = self.wins[o][0].max(1.0);
            let c = self.clashes(o, to, his as i32);
            f[11] += c.through * 0.05;
            f[12] = f[12].max((c.through / his).min(2.0));
            f[13] += f32::from(c.through >= his);
            f[14] += c.lost * 0.1;
            f[15] += c.killed * 0.1;
            f[16] += c.lost_n * 0.2;
            f[17] += c.blocks * 0.1;
            let w = self.weight[o & 7] * (1.0 + 10.0 / his) / 1.5;
            f[18] += (c.through * 0.6 * w + c.killed + c.trig - c.lost) * 0.05;
            f[46] += (c.through / his).min(1.0) * self.chance[o];
            if c.through >= his {
                f[47] += self.chance[o];
            }
            f[43] += g.attack_tax(o) as f32 * n[o & 7] as f32 * 0.2;
            f[44] += 0.3;
            if main.is_none_or(|m| dmg[o & 7] > m.0) {
                main = Some((dmg[o & 7], o, c.through));
            }
        }
        let life = self.wins[p][0].max(1.0);
        let back = self.back(hit, home);
        f[19] = back / life;
        f[20] = f32::from(back >= life);
        f[21] = (home[0] + home[1]) as f32 * 0.1;
        f[22] = size * 0.03;
        if let Some((_, o, through)) = main {
            let w = &self.wins[o];
            f[23] = w[0] / 40.0;
            f[24] = w[1] * 0.1;
            f[25] = w[2] * 0.05;
            f[26] = self.foes[o & 7].len() as f32 * 0.1;
            f[27] = w[4] * 0.02;
            f[28] = self.chance[o];
            f[29] = f32::from(self.opps.iter().all(|&q| self.chance[q] <= self.chance[o]));
            f[30] = f32::from(self.opps.iter().all(|&q| self.wins[q][0] >= w[0]));
            f[31] = w[6] / 21.0;
            f[33] = g.players[o].poison as f32 * 0.1;
            f[34] = ((through - w[0]) / 40.0).clamp(-1.0, 1.0);
            f[35] = self.weight[o & 7] * 0.3;
            f[48] = w[5] * 0.05;
            // How soon their next turn comes.
            let seats = g.players.len();
            f[49] = ((o + seats - p) % seats) as f32 * 0.25;
            f[50] = f32::from(f[32] > 0.0) * (w[6] / 21.0);
        }
        if let Way::Less(id) | Way::More(id, _) = *way {
            if let Some(m) = self.mine.iter().find(|m| m.id == id) {
                let x = &g.perms[m.i];
                f[52] = x.p as f32 * 0.1;
                f[53] = x.t as f32 * 0.1;
                f[54] = m.value * 0.1;
                f[55] = f32::from(x.has(FLYING | UNBLOCKABLE));
                f[56] = f32::from(x.has(VIGILANCE));
                f[57] = f32::from(x.commander > 0);
            }
        }
        f
    }
}

/// (Tests) What the network is told of an attack, and how it rates it against `own`.
#[cfg(test)]
pub fn told(g: &Game, p: usize, own: &[(u32, Def)], way: Way) -> ([f32; CAND], f32) {
    let b = Board::new(g, p, own).expect("something can attack");
    let (mine, f) = (b.cand(&(Way::Own, b.to(Way::Own))), b.cand(&(way, b.to(way))));
    (f, net().score(&net().start(&b.state(), &mine), &f))
}
