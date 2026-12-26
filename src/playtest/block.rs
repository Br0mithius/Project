//! Blocks chosen among several: the bot's own (`ai::declare_blocks`) and others made from it
//! (nobody blocks, one attacker let through, one more blocked). Either by a small network
//! (`ai::exp::BLOCK_NET`), or by trying them out on copies of the game (`ai::exp::BLOCK_LOOK`),
//! which is also what the network learns from (`teach_blocks`; research/ai/learned-blocks.md).
//!
//! Only sums, products and comparisons of `f32` here: desktop and browser play the same.
use super::super::combat::Attack;
use super::super::copy::Place;
use super::super::learned::{Net, teach};
use super::super::search;
use super::*;

/// Where combat goes on (on a copy): the attacks with the blocks made so far, the defenders, which
/// of them blocks now, and how.
#[derive(Debug, Clone)]
pub struct From {
    pub attacks: Vec<Attack>,
    pub defenders: Vec<usize>,
    pub at: usize,
    pub blocks: Blocks,
}

/// Blocker and attacker, by id.
pub type Blocks = Vec<(u32, u32)>;

/// Blocks tried at most.
pub const WAYS: usize = 14;

/// How a set of blocks is made from the bot's own; attackers and blockers by their place in
/// `Board::atts` and `Board::ours`.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Own,
    Nobody,
    /// Nobody blocks this attacker.
    Less(usize),
    /// One more blocker for this attacker.
    More(usize, usize),
    /// Two more.
    Two(usize, usize, usize),
}

/// Blocker and attacker, by place, in order.
type Pairs = smallvec::SmallVec<[(u8, u8); 16]>;

/// An attacker coming at us.
struct Att {
    i: usize,
    id: u32,
    dmg: i32,
    hp: i32,
    value: f32,
    /// Its commander damage is counted here (`Player::cmd_damage`).
    cmd: Option<(usize, usize)>,
    /// Its damage is poison counters, not life lost; and the counters it adds to any damage.
    infect: bool,
    toxic: i32,
    /// Something happens when it deals combat damage.
    trig: bool,
}

/// A creature of ours that could block.
struct Our {
    i: usize,
    id: u32,
    dmg: i32,
    hp: i32,
    value: f32,
    /// The attackers it can block.
    can: u64,
}

/// What comes of one attacker and its blockers.
#[derive(Clone, Copy)]
struct Fight {
    dies: bool,
    /// Our blockers that die, by place.
    dead: u64,
    through: i32,
}

/// What the network is told is worked out from this.
struct Board<'a, 'g> {
    g: &'a Game<'g>,
    d: usize,
    /// The attacking player.
    a: usize,
    /// The most damage first.
    atts: Vec<Att>,
    ours: Vec<Our>,
    own: Pairs,
    wins: [[f32; WIN_FEATURES]; 8],
    chance: [f32; 8],
    /// Damage that may come from the others before our turn.
    danger: i32,
    /// The attacker has cards in hand and mana for a trick.
    wary: bool,
    mana: i32,
    /// The fights worked out so far: most sets of blocks differ in one.
    fights: std::cell::RefCell<Vec<(u8, u64, Fight)>>,
}

impl<'a, 'g> Board<'a, 'g> {
    /// None when nothing of `d`'s can block anything.
    fn new(g: &'a Game<'g>, d: usize, attacks: &[Attack], own: &Blocks) -> Option<Self> {
        let mut at: Vec<usize> = attacks.iter().filter_map(|x| g.idx(x.attacker)).collect();
        at.sort_by_key(|&i| -dmg_of(g, &g.perms[i]));
        at.truncate(64);
        let mut who: Vec<usize> = (0..g.perms.len())
            .filter(|&i| {
                let x = &g.perms[i];
                x.ctrl as usize == d && x.is_creature() && !x.tapped && !x.locked && !x.has(CANT_BLOCK) && !lifeline(g, i)
            })
            .collect();
        who.truncate(64);
        let mut can = vec![0u64; who.len()];
        for (k, &a) in at.iter().enumerate() {
            for (m, yes) in can.iter_mut().zip(g.who_can_block(&who, a)) {
                *m |= u64::from(yes) << k;
            }
        }
        if can.iter().all(|&m| m == 0) {
            return None;
        }
        let hp = |x: &Perm| if x.has(INDESTRUCTIBLE | NO_DAMAGE) { 99 } else { (x.t - x.damage).max(1) as i32 };
        let ours: Vec<Our> = who
            .iter()
            .zip(can)
            .map(|(&i, can)| {
                let x = &g.perms[i];
                Our { i, id: x.id, dmg: dmg_of(g, x), hp: hp(x), value: perm_value(g, i), can }
            })
            .collect();
        let hurts = |x: &Perm| g.abilities_of(x).iter().any(|a| matches!(a.trig, Trig::CombatDamage | Trig::Event(Ev::CombatDamageAny, _)));
        // What wears an Aura or Equipment that does.
        let armed: smallvec::SmallVec<[u32; 8]> = g.perms.iter().filter(|y| y.attached.is_some() && hurts(y)).filter_map(|y| y.attached).collect();
        let atts: Vec<Att> = at
            .iter()
            .map(|&i| {
                let x = &g.perms[i];
                let cmd = (x.commander > 0).then(|| (x.owner as usize % 8, x.commander as usize % 3));
                let trig = hurts(x) || armed.contains(&x.id);
                let toxic = x.card.map_or(0, |r| g.card(r).toxic as i32);
                Att { i, id: x.id, dmg: dmg_of(g, x), hp: hp(x), value: perm_value(g, i), cmd, infect: x.has(INFECT), toxic, trig }
            })
            .collect();
        let mut pairs = Pairs::new();
        for x in own {
            let b = ours.iter().position(|y| y.id == x.0)?;
            pairs.push((b as u8, atts.iter().position(|y| y.id == x.1)? as u8));
        }
        pairs.sort_unstable();
        let a = g.perms[atts[0].i].ctrl as usize;
        let (wins, chance) = attack::odds(g);
        let mana = g.mana_available(a) as i32;
        let wary = !g.players[a].hand.is_empty() && mana >= 2;
        Some(Board { g, d, a, atts, ours, own: pairs, wins, chance, danger: danger_before_turn(g, d, a), wary, mana, fights: Default::default() })
    }

    /// The ways to choose from, the bot's own first, no two alike.
    fn plans(&self) -> Vec<(Way, Pairs)> {
        let mut out: Vec<(Way, Pairs)> = vec![(Way::Own, self.own.clone())];
        let own = &self.own;
        let mut add = |w: Way| {
            let more = |bs: &[usize], a: usize| {
                let mut v = own.clone();
                v.extend(bs.iter().map(|&b| (b as u8, a as u8)));
                v.sort_unstable();
                v
            };
            let v = match w {
                Way::Own => return,
                Way::Nobody => Pairs::new(),
                Way::Less(a) => own.iter().copied().filter(|x| x.1 as usize != a).collect(),
                Way::More(a, b) => more(&[b], a),
                Way::Two(a, b, c) => more(&[b, c], a),
            };
            if out.len() < WAYS && !out.iter().any(|x| x.1 == v) {
                out.push((w, v));
            }
        };
        let on = |a: usize| own.iter().filter(|x| x.1 as usize == a).count();
        add(Way::Nobody);
        for a in (0..self.atts.len()).filter(|&a| on(a) > 0).take(4) {
            add(Way::Less(a));
        }
        for a in 0..self.atts.len().min(5) {
            let free = || (0..self.ours.len()).filter(|&b| self.ours[b].can & 1 << a != 0 && !own.iter().any(|x| x.0 as usize == b));
            let cheap = free().min_by(|&x, &y| self.ours[x].value.total_cmp(&self.ours[y].value));
            let sturdy = free().max_by_key(|&b| self.ours[b].hp);
            let strong = free().max_by_key(|&b| self.ours[b].dmg);
            let (Some(cheap), Some(sturdy), Some(strong)) = (cheap, sturdy, strong) else { continue };
            if self.g.perms[self.atts[a].i].has(MENACE) && on(a) == 0 {
                if let Some(b) = free().filter(|&b| b != cheap).min_by(|&x, &y| self.ours[x].value.total_cmp(&self.ours[y].value)) {
                    add(Way::Two(a, cheap, b));
                }
                if sturdy != strong {
                    add(Way::Two(a, sturdy, strong));
                }
                continue;
            }
            for b in [cheap, sturdy, strong] {
                add(Way::More(a, b));
            }
            if sturdy != strong && on(a) == 0 {
                add(Way::Two(a, sturdy, strong));
            }
        }
        out
    }

    /// Whether a second creature is sent at an attacker that only one may block. (Offered in
    /// training, where it is as good as one of the two alone; never declared.)
    fn one_too_many(&self, (way, pairs): &(Way, Pairs)) -> bool {
        let (Way::More(a, _) | Way::Two(a, ..)) = *way else { return false };
        pairs.iter().filter(|x| x.1 as usize == a).count() > 1
            && self.g.static_holds(self.atts[a].i, |t| has!(t, "can't be blocked by more than one creature"))
    }

    fn blocks(&self, v: &Pairs) -> Blocks {
        v.iter().map(|x| (self.ours[x.0 as usize].id, self.atts[x.1 as usize].id)).collect()
    }

    fn fight(&self, a: usize, by: u64) -> Fight {
        let att = &self.atts[a];
        if by == 0 {
            return Fight { dies: false, dead: 0, through: att.dmg };
        }
        if let Some(x) = self.fights.borrow().iter().find(|x| (x.0 as usize, x.1) == (a, by)) {
            return x.2;
        }
        let who: smallvec::SmallVec<[usize; 8]> = (0..self.ours.len()).filter(|&b| by & 1 << b != 0).map(|b| self.ours[b].i).collect();
        let c = clash(self.g, att.i, &who);
        let dead = (0..self.ours.len()).filter(|&b| c.dead.contains(&self.ours[b].i)).fold(0, |m, b| m | 1u64 << b);
        let f = Fight { dies: c.att_dies, dead, through: c.through };
        self.fights.borrow_mut().push((a as u8, by, f));
        f
    }

    fn state(&self) -> [f32; STATE] {
        let (g, d) = (self.g, self.d);
        let (me, him) = (&self.wins[d & 7], &self.wins[self.a & 7]);
        let life = me[0].max(1.0);
        let sum = |f: &dyn Fn(&Att) -> i32| self.atts.iter().map(f).sum::<i32>() as f32;
        let all = self.ours.iter().fold(0, |m, x| m | x.can);
        let free = self.atts.iter().enumerate().filter(|x| all & 1 << x.0 == 0).map(|x| x.1.dmg).sum::<i32>() as f32;
        let others = || g.opponents(d).into_iter().filter(|&o| o != self.a);
        [
            g.round as f32 * 0.1,
            me[0] / 40.0,
            me[1] * 0.1,
            me[2] * 0.05,
            me[3] * 0.1,
            me[4] * 0.02,
            me[5] * 0.05,
            me[9] * 0.1,
            me[8],
            me[6] / 21.0,
            self.atts.len() as f32 * 0.1,
            sum(&|x| x.dmg) * 0.05,
            (sum(&|x| x.dmg) / life).min(3.0),
            self.ours.len() as f32 * 0.1,
            him[0] / 40.0,
            him[1] * 0.1,
            him[2] * 0.05,
            him[4] * 0.02,
            self.chance[self.a & 7],
            self.chance[d & 7],
            others().map(|o| self.chance[o & 7]).fold(0.0, f32::max),
            others().count() as f32 * 0.25,
            (self.danger as f32 / life).min(3.0),
            f32::from(self.wary),
            self.mana as f32 * 0.1,
            self.atts.iter().map(|x| x.value).fold(0.0, f32::max) * 0.1,
            self.atts[0].dmg as f32 * 0.1,
            free * 0.05,
            g.players[d].library.len() as f32 * 0.02,
            g.players[d].poison as f32 * 0.1,
        ]
    }

    fn cand(&self, (way, pairs): &(Way, Pairs)) -> [f32; CAND] {
        let (g, d) = (self.g, self.d);
        let mut f = [0.0f32; CAND];
        f[match way {
            Way::Own => 0,
            Way::Nobody => 1,
            Way::Less(_) => 2,
            Way::More(..) => 3,
            Way::Two(..) => 4,
        }] = 1.0;
        let (mut dead, mut through, mut stopped, mut left) = (0u64, 0, 0, 0);
        let (mut cmd, mut poison) = (g.players[d].cmd_damage, g.players[d].poison as i32);
        for (k, a) in self.atts.iter().enumerate() {
            let by = pairs.iter().filter(|x| x.1 as usize == k).fold(0u64, |m, x| m | 1 << x.0);
            let c = self.fight(k, by);
            let x = &g.perms[a.i];
            dead |= c.dead;
            through += if a.infect { 0 } else { c.through };
            stopped += a.dmg - c.through.min(a.dmg);
            f[5] += by.count_ones() as f32 * 0.1;
            if by != 0 {
                f[6] += 0.1;
                f[32] += c.through as f32 * 0.05;
                f[36] += if c.dead != 0 && !c.dies { 0.2 } else { 0.0 };
                f[37] += if c.dead != 0 && c.dies { 0.2 } else { 0.0 };
            }
            if c.dies {
                f[13] += a.value * 0.1;
                f[14] += 0.2;
                f[17] = f[17].max(a.value * 0.1);
                f[19] += a.dmg as f32 * 0.1;
                f[21] += f32::from(a.cmd.is_some());
            } else {
                left += a.dmg;
            }
            if c.through > 0 {
                poison += a.toxic + if a.infect { c.through } else { 0 };
                f[24] += if a.trig { 0.3 } else { 0.0 };
                if let Some((o, n)) = a.cmd {
                    cmd[o][n] += c.through;
                }
            }
            if x.has(LIFELINK) {
                f[25] += c.through as f32 * 0.1;
            }
        }
        let life = self.wins[d & 7][0];
        let after = life - through as f32;
        let worst = cmd.iter().flatten().copied().max().unwrap_or(0) as f32;
        let (mut power, mut toughness) = (0, 0);
        for (b, x) in self.ours.iter().enumerate() {
            if dead & 1 << b == 0 {
                f[26] += 0.1;
                power += x.dmg;
                toughness += x.hp.min(20);
                continue;
            }
            f[11] += x.value * 0.1;
            f[12] += 0.2;
            f[16] = f[16].max(x.value * 0.1);
            f[18] += x.dmg as f32 * 0.1;
            f[20] += f32::from(g.perms[x.i].commander > 0);
        }
        f[7] = through as f32 * 0.05;
        f[8] = (through as f32 / life.max(1.0)).min(2.0);
        f[LETHAL] = f32::from(after <= 0.0);
        f[10] = after / 40.0;
        f[15] = f[13] - f[11];
        f[22] = worst / 21.0;
        f[OTHER_LETHAL] = f32::from(worst >= 21.0 || poison >= 10);
        f[50] = poison as f32 * 0.1;
        f[27] = left as f32 * 0.05;
        f[28] = (self.danger as f32 / after.max(1.0)).min(2.0);
        f[29] = f32::from(after <= self.danger as f32);
        f[30] = power as f32 * 0.05;
        f[31] = toughness as f32 * 0.05;
        f[33] = f32::from(after <= 10.0);
        f[34] = f32::from(after <= 5.0);
        f[35] = stopped as f32 / self.atts.iter().map(|x| x.dmg).sum::<i32>().max(1) as f32;
        if self.wary {
            f[38] = f[6];
            f[39] = f[11];
        }
        // The attacker whose blockers change, and those who come or go.
        let (a, who): (usize, u64) = match *way {
            Way::Own | Way::Nobody => return f,
            Way::Less(a) => (a, self.own.iter().filter(|x| x.1 as usize == a).fold(0, |m, x| m | 1 << x.0)),
            Way::More(a, b) => (a, 1 << b),
            Way::Two(a, b, c) => (a, 1 << b | 1 << c),
        };
        let by = pairs.iter().filter(|x| x.1 as usize == a).fold(0u64, |m, x| m | 1 << x.0);
        let (c, a) = (self.fight(a, by), &self.atts[a]);
        f[40] = a.dmg as f32 * 0.1;
        f[41] = a.hp.min(20) as f32 * 0.1;
        f[42] = a.value * 0.1;
        f[43] = f32::from(a.cmd.is_some());
        f[44] = f32::from(g.perms[a.i].has(TRAMPLE));
        for (_, x) in self.ours.iter().enumerate().filter(|x| who & 1 << x.0 != 0) {
            f[45] += x.value * 0.1;
            f[46] += x.dmg as f32 * 0.1;
            f[47] += x.hp.min(20) as f32 * 0.1;
        }
        f[48] = f32::from(c.dead & who != 0);
        f[49] = f32::from(c.dies);
        f
    }
}

/// Numbers about the board, and about a set of blocks.
pub const STATE: usize = 30;
pub const CAND: usize = 51;
/// Those that say we die: out of life, or by 21 damage from a commander or 10 poison counters.
pub const LETHAL: usize = 9;
pub const OTHER_LETHAL: usize = 23;

/// The network in use: the app's, or a file's (`MSH_BLOCK_NET`, for experiments).
pub fn net() -> &'static Net<STATE, CAND> {
    static NET: std::sync::OnceLock<Net<STATE, CAND>> = std::sync::OnceLock::new();
    NET.get_or_init(|| match std::env::var_os("MSH_BLOCK_NET") {
        Some(f) => Net::read(&std::fs::read(f).expect("MSH_BLOCK_NET")),
        None => Net::read(include_bytes!("../../data/block_net.bin")),
    })
}

/// (`exp::BLOCK_NET`) The blocks the network rates highest, `own` being the bot's.
pub fn choose(g: &Game, d: usize, attacks: &[Attack], own: Blocks) -> Blocks {
    if !exp_on(g, d, exp::BLOCK_NET) {
        return own;
    }
    let _board = g.ext.sources_memo.scope();
    let Some(b) = Board::new(g, d, attacks, &own) else { return own };
    let plans = b.plans();
    if plans.len() < 2 {
        return own;
    }
    let net = net();
    let mine = b.cand(&plans[0]);
    let start = net.start(&b.state(), &mine);
    let mut best = (0, net.score(&start, &mine));
    // Dying on the spot: never when the bot's own blocks prevent it. (The
    // network did so once in 59 games' boards at every life from 1 to 15.)
    let dies = |f: &[f32; CAND]| f[LETHAL] + f[OTHER_LETHAL] > 0.0;
    let safe = !dies(&mine);
    for (k, w) in plans.iter().enumerate().skip(1) {
        let f = b.cand(w);
        if safe && dies(&f) {
            continue;
        }
        let v = net.score(&start, &f);
        if v > best.1 && !b.one_too_many(w) {
            best = (k, v);
        }
    }
    if best.0 == 0 { own } else { b.blocks(&plans[best.0].1) }
}

/// How the bot in seat `d` blocks, the `at`-th of the `defenders` against `a`'s `attacks`, of
/// which `mine` come at it.
pub fn declare(g: &mut Game, a: usize, at: usize, attacks: &[Attack], defenders: &[usize], mine: &[Attack]) -> Blocks {
    let d = defenders[at];
    let mut why = Vec::new();
    let own = declare_blocks_why(g, d, mine, g.log.is_some().then_some(&mut why));
    for w in why {
        g.note(|| format!("AI P{} block: {}", d, w));
    }
    let pick = |g: &mut Game, own: Blocks| {
        if g.log.is_none() {
            return choose(g, d, mine, own);
        }
        let n = choose(g, d, mine, own.clone());
        if n != own {
            g.note(|| format!("AI P{} block: has learned a better one", d));
        }
        n
    };
    if g.ext.playout {
        return pick(g, own);
    }
    #[cfg(test)]
    SEEN.with_borrow_mut(|seen| {
        let Some(seen) = seen else { return };
        let mut c = g.copy();
        let b = From { attacks: attacks.to_vec(), defenders: defenders.to_vec(), at, blocks: choose(g, d, mine, own.clone()) };
        c.ext.block_from = Some(Box::new(b));
        let won = c.play_on(super::super::copy::Until::GameOver);
        seen.push((at, (won, c.round, c.next_id, c.tick)));
    });
    let look = exp_on(g, d, exp::BLOCK_LOOK);
    let teaching = !look && teach::on() && exp_on(g, d, exp::TEACH) && tuned!("MSH_TEACH_BLOCKS", 0.0) > 0.0;
    // (Hijacked and human turns don't play on from here.)
    let plays_on = matches!(g.ext.at.place, Place::First | Place::Between | Place::Last) && g.active == a && g.human.is_none();
    if !(look || teaching) || !plays_on {
        return pick(g, own);
    }
    let from = |blocks: Blocks| Some(Box::new(From { attacks: attacks.to_vec(), defenders: defenders.to_vec(), at, blocks }));
    if look {
        let ways: Vec<Blocks> = ways(g, d, mine, &own);
        let cfg = search::Config {
            deals: tuned!("MSH_ATT_DEALS", 6.0) as u32,
            rounds: tuned!("MSH_ATT_ROUNDS", 2.0) as u32,
            ..search::QUICK
        };
        let best = search::best(g, d, ways.len(), cfg, |c, m| c.ext.block_from = from(ways[m].clone()));
        return ways[best].clone();
    }
    let best = teach_blocks(g, d, mine, &own, &|c, b| c.ext.block_from = from(b));
    match best {
        Some(b) => b,
        None => pick(g, own),
    }
}

/// The blocks to choose from, the bot's own first.
fn ways(g: &Game, d: usize, mine: &[Attack], own: &Blocks) -> Vec<Blocks> {
    let c = g.copy();
    Board::new(&c, d, mine, own).map_or_else(|| vec![own.clone()], |b| b.plans().iter().map(|x| b.blocks(&x.1)).collect())
}

/// (Tool) Scores the blocks for training (`MSH_TEACH_BLOCKS=1`), then writes what the network is
/// told of them, as `attack::teach_attack` and `attack::note` do. The best, if it is to be
/// played (`exp::TEACH_FOLLOW`).
fn teach_blocks(g: &Game, d: usize, mine: &[Attack], own: &Blocks, set: &dyn Fn(&mut Game, Blocks)) -> Option<Blocks> {
    let one_in = tuned!("MSH_TEACH_ONE_IN", 3.0) as u64;
    if !(g.tick / 7 + g.next_id as u64 * 5 + g.round as u64 + d as u64).is_multiple_of(one_in) {
        return None;
    }
    // (On a copy: what is worked out here mustn't be remembered by the game that plays on.)
    let c = g.copy();
    let b = Board::new(&c, d, mine, own)?;
    let plans = b.plans();
    if plans.len() < 2 {
        return None;
    }
    let ways: Vec<Blocks> = plans.iter().enumerate().map(|(k, x)| if k == 0 { own.clone() } else { b.blocks(&x.1) }).collect();
    let deals = tuned!("MSH_TEACH_DEALS", 3.0) as u32;
    let rounds = tuned!("MSH_TEACH_ROUNDS", 2.0) as u32;
    let mut t = teach::scores(ways.len(), || search::table(g, d, ways.len(), deals, rounds, |c, m| set(c, ways[m].clone())));
    let won = t.split_off(t.len() / 2);
    teach::put(&[ways.len() as f32, deals as f32, d as f32, g.round as f32]);
    let n = deals as f64;
    let mut best = (0, 0.0);
    for (m, x) in plans.iter().enumerate() {
        let (kind, p, q) = match x.0 {
            Way::Own => (0, 0, 0),
            Way::Nobody => (1, 0, 0),
            Way::Less(a) => (2, a, 0),
            Way::More(a, b) => (3, a, b),
            Way::Two(a, b, _) => (4, a, b),
        };
        teach::put(&[kind as f32, p as f32, q as f32]);
        // Half who won, half the chance two rounds on.
        let lead = |k: usize| 0.5 * (won[k][m] - won[k][0]) + 0.5 * (t[k][m] - t[k][0]);
        let mean = (0..t.len()).map(lead).sum::<f64>() / n;
        let var = (0..t.len()).map(|k| (lead(k) - mean).powi(2)).sum::<f64>() / n;
        if mean > (var / (n - 1.0)).sqrt() && mean > best.1 {
            best = (m, mean);
        }
        for r in t.iter().chain(&won) {
            teach::put(&[r[m] as f32]);
        }
    }
    // (A marker: -1 can't start a scored choice.)
    teach::put(&[-1.0, plans.len() as f32]);
    teach::put(&b.state());
    plans.iter().for_each(|x| teach::put(&b.cand(x)));
    exp_on(g, d, exp::TEACH_FOLLOW).then(|| ways[best.0].clone())
}

/// Which of the defenders chose, then the winner, the round and the counters at the end.
#[cfg(test)]
type Seen = (usize, (Option<usize>, u32, u32, u64));

#[cfg(test)]
thread_local! {
    /// While it is there: how a copy played on from each choice of blocks ends.
    pub static SEEN: std::cell::RefCell<Option<Vec<Seen>>> = const { std::cell::RefCell::new(None) };
}

/// (Tests) The blocks on offer, and what the network is told of each.
#[cfg(test)]
pub fn told(g: &Game, d: usize, attacks: &[Attack], own: &Blocks) -> Vec<(Blocks, [f32; CAND])> {
    Board::new(g, d, attacks, own).map_or(Vec::new(), |b| b.plans().iter().map(|x| (b.blocks(&x.1), b.cand(x))).collect())
}

/// (Tests) How the network rates the blocks on offer.
#[cfg(test)]
pub fn rated(g: &Game, d: usize, attacks: &[Attack], own: &Blocks) -> Vec<f32> {
    let b = Board::new(g, d, attacks, own).expect("something can block");
    let start = net().start(&b.state(), &b.cand(&b.plans()[0]));
    b.plans().iter().map(|x| net().score(&start, &b.cand(x))).collect()
}
