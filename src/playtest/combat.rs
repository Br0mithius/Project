//! Combat (CR 506-511): attacks on players and planeswalkers, legal blocks, first-strike
//! and regular damage steps, trample, deathtouch, lifelink, toxic, commander damage.

use super::ai;
use super::compile::*;
use super::priority::Step;
use super::state::*;
use crate::has;

/// What an attacker is attacking.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Def {
    Player(usize),
    Walker(u32),
}

#[derive(Debug, Clone)]
pub struct Attack {
    pub attacker: u32,
    pub def: Def,
    pub blockers: Vec<u32>,
    pub blocked: bool,
}

/// Lethal damage for assigning combat damage to `b` (CR 702.19b, 510.1c-d): its toughness
/// less the damage already marked on it and the combat damage other creatures have already
/// been assigned to deal it in this step (`pending`), never below 0. From a source with
/// deathtouch any nonzero amount is lethal (CR 702.2c), so at most 1; and nothing more is
/// needed once a deathtouch source has assigned it some. Effects that would change the
/// damage actually dealt (prevention, protection, wither) don't count.
pub(crate) fn assign_lethal(b: &Perm, deathtouch: bool, pending: &[(u32, i16, bool)]) -> i16 {
    let (already, dt_hit) = pending
        .iter()
        .find(|e| e.0 == b.id)
        .map_or((0, false), |e| (e.1, e.2));
    if dt_hit {
        return 0;
    }
    let need = (b.t - b.damage - already).max(0);
    if deathtouch {
        need.min(1)
    } else {
        need
    }
}

/// Record `n` combat damage assigned to `id` in this step (`assign_lethal`'s `pending`).
fn note_pending(pending: &mut Vec<(u32, i16, bool)>, id: u32, n: i16, deathtouch: bool) {
    match pending.iter_mut().find(|e| e.0 == id) {
        Some(e) => {
            e.1 += n;
            e.2 |= deathtouch && n > 0;
        }
        None => pending.push((id, n, deathtouch && n > 0)),
    }
}

impl<'a> Game<'a> {
    pub fn can_attack(&self, i: usize) -> bool {
        let x = &self.perms[i];
        // "~ can attack as though it didn't have defender" (while its condition holds),
        // "creatures you control can attack as though they didn't have defender" (Ghalta).
        let defender = x.has(DEFENDER)
            && !self.static_holds(i, |t| {
                has!(t, "~ can attack as though it didn't have defender")
            })
            && self
                .rules
                .get(x.ctrl as usize)
                .is_none_or(|r| r & R_DEFENDERS_ATTACK == 0);
        // "~ can't attack unless you control two or more other Wolves".
        let barred = self
            .statics_of(i)
            .any(|(a, ok)| has!(a.text, "~ can't attack unless") && !ok);
        x.is_creature()
            && !x.tapped
            && !(x.sick && !x.has(HASTE))
            && !defender
            && !x.locked
            && !barred
            && !(self.ext.later.on && self.static_holds(i, |t| t.contains("~ can't attack or block")))
            // "They can't attack this turn" (Peace in Our Time).
            && self.players[x.ctrl as usize].px.no_attack_turn != self.ext.turn_no + 1
    }

    /// Permanent `i`'s own static abilities, each with whether its condition holds.
    pub fn statics_of(&self, i: usize) -> impl Iterator<Item = (&'a SimAbility, bool)> + '_ {
        let x = &self.perms[i];
        let p = x.ctrl as usize;
        self.abilities_of(x)
            .iter()
            .filter(|a| matches!(a.trig, Trig::Static))
            .map(move |a| (a, self.cond_holds(&a.cond, p, Some(i))))
    }

    /// Does permanent `i` have a static ability with this wording, whose condition holds?
    pub fn static_holds(&self, i: usize, f: impl Fn(&AbText) -> bool) -> bool {
        // (The wording first: checking the condition is the dearer of the two.)
        let x = &self.perms[i];
        let p = x.ctrl as usize;
        self.abilities_of(x).iter().any(|a| {
            matches!(a.trig, Trig::Static) && f(&a.text) && self.cond_holds(&a.cond, p, Some(i))
        })
    }

    /// "Attacks each combat if able" (or goaded).
    pub fn must_attack(&self, i: usize) -> bool {
        self.perms[i].goad != 0 || self.static_holds(i, |t| has!(t, "attacks each combat if able"))
    }

    /// "~ can't be blocked by Walls / Humans / creatures with power 2 or less".
    fn evades(&self, a: usize, b: usize) -> bool {
        let bl = &self.perms[b];
        self.statics_of(a).any(|(ab, ok)| {
            let Some(what) = (ok && has!(ab.text, "~ can't be blocked by "))
                .then(|| ab.text.split("~ can't be blocked by ").nth(1))
                .flatten()
            else {
                return false;
            };
            let what = what.trim_end_matches('.');
            // "Can't be blocked by tokens" (Duskwatch Hunter).
            if what == "tokens" {
                return bl.is_token();
            }
            if let Some(n) = what
                .strip_prefix("creatures with power ")
                .and_then(|r| r.split_whitespace().next())
                .and_then(|d| d.parse::<i16>().ok())
            {
                return what.contains("or less") && bl.p <= n
                    || what.contains("or greater") && bl.p >= n;
            }
            what.split_whitespace()
                .find_map(crate::restrict::subtype_word)
                .is_some_and(|id| {
                    let s = crate::restrict::subtype_name(id);
                    bl.subtypes.iter().any(|x| x == s)
                })
        })
    }

    /// Can blocker `b` block attacker `a` (evasion, protection, "can't block")?
    /// "Creatures with flying can't attack you or block creatures you control" (Storm,
    /// Windrider): does player `d` control a permanent saying so?
    pub fn flyers_barred(&self, d: usize) -> bool {
        if !self.ext.flyer_bar_cards && !cfg!(any(test, feature = "verify-facts")) {
            return false;
        }
        let barred = (0..self.perms.len()).any(|i| {
            self.perms[i].ctrl as usize == d
                && self.may_have(&self.perms[i], SCAN_FLYER_BAR)
                && self.static_holds(i, |t| has!(t, "creatures with flying can't attack you"))
        });
        assert!(self.ext.flyer_bar_cards || !barred, "a flyer-barring card nobody's list holds");
        barred
    }

    /// May creature `i` attack player `d`? (Storm, Windrider keeps flyers off its controller.)
    pub fn may_attack_player(&self, i: usize, d: usize) -> bool {
        !(self.perms[i].has(FLYING) && self.flyers_barred(d)) && !self.truce(self.perms[i].ctrl as usize, d)
    }

    /// Which of the untapped, unlocked creatures `blockers` can block attacker `a` (`can_block`,
    /// looking at the attacker once).
    pub fn who_can_block(&self, blockers: &[usize], a: usize) -> smallvec::SmallVec<[bool; 32]> {
        let at = &self.perms[a];
        let special = at.has(FEAR | INTIMIDATE | SKULK)
            || at.protection != 0
            || self.ext.later.on
            || !self.ext.blocked_only_by_haste.is_empty()
            || self.statics_of(a).any(|(ab, _)| has!(ab.text, "~ can't be blocked by "));
        let barred = self.flyers_barred(at.ctrl as usize);
        let can = |&b: &usize| {
            let bl = &self.perms[b];
            let can = if special {
                self.can_block(b, a)
            } else {
                !at.has(UNBLOCKABLE) && !(at.has(FLYING) && !bl.has(FLYING | REACH)) && !(barred && bl.has(FLYING))
            };
            debug_assert_eq!(can, self.can_block(b, a));
            #[cfg(test)]
            assert_eq!(can, self.can_block(b, a));
            can
        };
        blockers.iter().map(can).collect()
    }

    pub fn can_block(&self, b: usize, a: usize) -> bool {
        let (bl, at) = (&self.perms[b], &self.perms[a]);
        if !bl.is_creature() || bl.tapped || bl.locked || bl.has(CANT_BLOCK) {
            return false;
        }
        // Storm, Windrider: flyers can't block its controller's creatures.
        if bl.has(FLYING) && self.flyers_barred(at.ctrl as usize) {
            return false;
        }
        if at.has(UNBLOCKABLE) {
            return false;
        }
        if !bl.has(HASTE) && self.ext.blocked_only_by_haste.contains(&at.id) {
            return false;
        }
        if at.has(FLYING) && !bl.has(FLYING | REACH) {
            return false;
        }
        if at.has(FEAR) && !(bl.is(T_ARTIFACT) || bl.colors & 0b100 != 0) {
            return false;
        }
        if at.has(INTIMIDATE) && !(bl.is(T_ARTIFACT) || bl.colors & at.colors != 0) {
            return false;
        }
        if at.has(SKULK) && bl.p > at.p {
            return false;
        }
        if at.protection & bl.colors != 0 || at.protection & PROT_ALL != 0 || self.type_protected(at, &bl.subtypes) {
            return false;
        }
        !(self.ext.later.on && self.mbc_cant_block(b, a)) && !self.evades(a, b)
    }

    /// Mana per creature attacking player `d` (Propaganda; Dáin with an enduring story).
    pub fn attack_tax(&self, d: usize) -> u32 {
        self.attack_tax_on(d, false)
    }

    /// Mana per creature attacking player `d` (`walker`: one of their planeswalkers, taxed
    /// only by "can't attack you or planeswalkers you control": Baird, Sphere of Safety).
    pub fn attack_tax_on(&self, d: usize, walker: bool) -> u32 {
        if self.rules.get(d).is_none_or(|r| r & R_ATTACK_TAX == 0) {
            return 0;
        }
        let enchantments = || {
            self.perms
                .iter()
                .filter(|y| y.ctrl as usize == d && y.is(T_ENCHANTMENT))
                .count() as u32
        };
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == d && self.perm_rules(x) & R_ATTACK_TAX != 0)
            .filter_map(|x| {
                let c = self.card(x.card?);
                let (n, cond) = c.attack_tax.as_ref()?;
                let how = c.attack_tax_how;
                if walker && how & TAX_WALKERS == 0
                    || how & TAX_UNTAPPED != 0 && x.tapped
                    || !self.cond_holds(cond, d, None)
                {
                    return None;
                }
                Some(if how & TAX_PER_ENCHANTMENT != 0 {
                    *n as u32 * enchantments()
                } else {
                    *n as u32
                })
            })
            .sum()
    }

    /// The attack tax per creature attacking `def`.
    pub fn def_tax(&self, def: Def) -> u32 {
        match def {
            Def::Player(d) => self.attack_tax_on(d, false),
            Def::Walker(w) => self
                .idx(w)
                .map_or(0, |i| self.attack_tax_on(self.perms[i].ctrl as usize, true)),
        }
    }

    pub fn def_player(&self, d: Def) -> Option<usize> {
        match d {
            Def::Player(p) => Some(p),
            Def::Walker(id) => self.idx(id).map(|i| self.perms[i].ctrl as usize),
        }
    }

    /// One combat phase for the active player `a`.
    /// 'Planeswalkers you control have "No more than one creature can attack this
    /// planeswalker each combat"' (Tomik, Orzhov Lawmage): the other attackers stay home.
    pub fn limit_walker_attackers(&self, declared: &mut Vec<(u32, Def)>) {
        let mut guarded: Vec<u32> = Vec::new();
        declared.retain(|(_, def)| match *def {
            Def::Walker(w) => {
                let protected = self.idx(w).is_some_and(|i| {
                    self.controls_static(self.perms[i].ctrl as usize, None, |t| {
                        has!(t, "no more than one creature can attack ~ each combat")
                    })
                });
                if !protected {
                    true
                } else if guarded.contains(&w) {
                    false
                } else {
                    guarded.push(w);
                    true
                }
            }
            Def::Player(_) => true,
        });
    }

    /// The player at the table declared more than one attacker at a planeswalker only one
    /// may attack (`limit_walker_attackers` keeps the first): they say which one, and it
    /// is put first.
    fn human_walker_attackers(&self, a: usize, declared: &mut [(u32, Def)]) {
        let mut kept = declared.to_vec();
        self.limit_walker_attackers(&mut kept);
        if kept.len() == declared.len() {
            return;
        }
        let mut walkers: Vec<u32> = Vec::new();
        for (_, def) in declared.iter() {
            if let Def::Walker(w) = *def {
                let n = declared.iter().filter(|x| x.1 == *def).count();
                let stay = kept.iter().filter(|x| x.1 == *def).count();
                if stay < n && !walkers.contains(&w) {
                    walkers.push(w);
                }
            }
        }
        for w in walkers {
            let slots: Vec<usize> = (0..declared.len())
                .filter(|&k| declared[k].1 == Def::Walker(w))
                .collect();
            let cands: Vec<usize> = slots
                .iter()
                .filter_map(|&k| self.idx(declared[k].0))
                .collect();
            if cands.len() != slots.len() {
                continue;
            }
            let prompt = format!(
                "Only one creature can attack {}: which one?",
                self.id_desc(w)
            );
            if let Some(i) = self.h_pick(a, &cands, &prompt, cands.first().copied(), false) {
                let id = self.perms[i].id;
                if let Some(&k) = slots.iter().find(|&&k| declared[k].0 == id) {
                    declared.swap(slots[0], k);
                }
            }
        }
    }

    /// A goaded creature attacks a player other than all the players who goaded it if it
    /// can (CR 701.15b): one declared at a goader (or a goader's planeswalker) attacks the
    /// first other opponent it may attack instead.
    pub fn goad_targets(&self, a: usize, declared: &mut [(u32, Def)]) {
        for (id, def) in declared.iter_mut() {
            let Some(i) = self.idx(*id) else { continue };
            let m = self.perms[i].goad;
            let goader = |p: usize| m & (1 << (p % 8)) != 0;
            if m == 0 || self.def_player(*def).is_none_or(|d| !goader(d)) {
                continue;
            }
            if let Some(o) = self
                .opponents(a)
                .into_iter()
                .find(|&o| !goader(o) && self.may_attack_player(i, o))
            {
                *def = Def::Player(o);
            }
        }
    }

    pub fn combat(&mut self, a: usize) {
        if !self.is_human(a) {
            ai::crew_for_combat(self, a);
            self.saddle_up(a);
        }
        self.enter_step(Step::DeclareAttackers);
        ai::attack::note(self, a);
        let mut declared = if self.is_human(a) {
            self.human_attacks(a)
        } else if let Some((_, way)) = self.ext.attack_try.take().filter(|w| w.0 == a) {
            ai::attack::attackers(self, a, &ai::declare_attacks(self, a), way)
        } else if self.log.is_some() {
            let mut why = Vec::new();
            let d = ai::declare_attacks_why(self, a, Some(&mut why));
            for w in why {
                self.note(|| format!("AI P{} attack: {}", a, w));
            }
            let n = ai::attack::choose(self, a, d.clone());
            if n != d {
                self.note(|| format!("AI P{} attack: has learned a better one", a));
            }
            n
        } else {
            ai::attack::choose(self, a, ai::declare_attacks(self, a))
        };
        // Storm, Windrider: flyers can't attack its controller.
        declared.retain(|(id, def)| match (*def, self.idx(*id)) {
            (Def::Player(d), Some(i)) => self.may_attack_player(i, d),
            _ => true,
        });
        self.goad_targets(a, &mut declared);
        if self.is_human(a) {
            self.human_walker_attackers(a, &mut declared);
        }
        self.limit_walker_attackers(&mut declared);
        // (Checked before costs: a creature with vigilance that taps for mana to pay the tax
        // still attacks.)
        declared.retain(|&(id, _)| self.idx(id).is_some_and(|i| self.can_attack(i)));
        // "Creatures can't attack you (or planeswalkers you control) unless their controller
        // pays {2} for each": what can't be paid for stays home.
        if self.rule_anywhere(R_ATTACK_TAX) {
            let mut keep = Vec::new();
            let n = declared.len();
            // Attackers tap before costs are paid (CR 508.1f, 508.1i), so one without
            // vigilance can't tap for mana to pay: tapped while paying, as if it had.
            let mut tapping: Vec<u32> = declared
                .iter()
                .map(|&(id, _)| id)
                .filter(|&id| self.idx(id).is_some_and(|i| !self.perms[i].has(VIGILANCE)))
                .collect();
            self.set_tapped(&tapping, true);
            let mut unpaid: Vec<(u32, Def)> = Vec::new();
            for (id, def) in declared {
                let tax = self.def_tax(def);
                if tax == 0 || self.pay(a, &Mana::generic(tax)) {
                    keep.push((id, def));
                } else {
                    // It stays home, so it may tap for mana for the others.
                    if tapping.contains(&id) {
                        self.set_tapped(&[id], false);
                        tapping.retain(|&t| t != id);
                    }
                    unpaid.push((id, def));
                }
            }
            // A bot tries those once more, now that others stay home.
            if !self.is_human(a) {
                for (id, def) in unpaid {
                    let Some(i) = self.idx(id).filter(|&i| !self.perms[i].tapped) else {
                        continue;
                    };
                    let taps = !self.perms[i].has(VIGILANCE);
                    if taps {
                        self.set_tapped(&[id], true);
                    }
                    let paid = self.pay(a, &Mana::generic(self.def_tax(def)));
                    if paid {
                        keep.push((id, def));
                    }
                    if taps && paid {
                        // (It attacks: no mana from it for the next one either.)
                        tapping.push(id);
                    } else if taps {
                        self.set_tapped(&[id], false);
                    }
                }
            }
            self.set_tapped(&tapping, false);
            let unpaid = n - keep.len();
            if unpaid > 0 {
                self.note(|| format!("P{} {} attacker(s) stay home: attack tax unpaid", a, unpaid));
            }
            declared = keep;
        }
        // "This creature can't attack alone" (Pet Sehlat).
        if let [(id, _)] = declared[..] {
            let alone = self.idx(id).is_some_and(|i| self.statics_of(i).any(|(a, _)| has!(a.text, "~ can't attack alone")));
            if alone {
                declared.clear();
            }
        }
        if declared.is_empty() {
            // (No attackers: the declare attackers step still gives priority; the blockers
            // and damage steps are skipped, CR 508.8.)
            self.priority_window();
            return;
        }
        self.in_combat = true;
        let mut attacks: Vec<Attack> = Vec::new();
        for (id, def) in declared {
            let Some(i) = self.idx(id) else { continue };
            if !self.perms[i].has(VIGILANCE) {
                self.perms[i].tapped = true;
                self.became_tapped(id);
            }
            let Some(i) = self.idx(id) else { continue };
            if let Some(d) = self.def_player(def) {
                let pw = self.perms[i].p.max(1) as f32;
                self.players[d].grudge[a] += pw;
            }
            self.perms[i].attacking = true;
            attacks.push(Attack {
                attacker: id,
                def,
                blockers: Vec::new(),
                blocked: false,
            });
        }
        if attacks.is_empty() {
            self.in_combat = false;
            self.end_combat();
            self.priority_window();
            return;
        }
        self.players[a].attacked_this_turn = true;
        // "Whenever you attack this turn, target creature you control gets +1/+1 until end
        // of turn for each Plains you control" (Roads Go Ever, Ever On, chapter IV).
        let pumps = self
            .ext
            .attack_plains_pumps
            .iter()
            .filter(|&&p| p as usize == a)
            .count();
        for _ in 0..pumps {
            let plains = self
                .perms
                .iter()
                .filter(|x| {
                    x.ctrl as usize == a && x.is(T_LAND) && x.subtypes.iter().any(|s| s == "plains")
                })
                .count() as i16;
            let mine: Vec<usize> = (0..self.perms.len())
                .filter(|&i| self.perms[i].ctrl as usize == a && self.perms[i].is_creature())
                .collect();
            let attacking: Vec<usize> = mine
                .iter()
                .copied()
                .filter(|&i| attacks.iter().any(|at| at.attacker == self.perms[i].id))
                .collect();
            let pool = if attacking.is_empty() {
                &mine
            } else {
                &attacking
            };
            let bot = ai::choose_friends(self, a, pool, 1).first().copied();
            let pick = self.h_pick(
                a,
                &mine,
                &format!("Which creature gets +{0}/+{0} until end of turn?", plains),
                bot,
                false,
            );
            if let Some(i) = pick {
                self.perms[i].temp_p = stat_add(self.perms[i].temp_p, plains as i32);
                self.perms[i].temp_t = stat_add(self.perms[i].temp_t, plains as i32);
            }
        }
        // A person playing along may stop to see each bot attack (the Play tab).
        if self
            .human
            .as_ref()
            .is_some_and(|h| h.seat != a && h.opts.step_bot_turns)
        {
            let list: Vec<String> = attacks
                .iter()
                .map(|at| {
                    let who = match at.def {
                        Def::Player(d) => format!("P{}", d),
                        Def::Walker(id) => self.id_desc(id),
                    };
                    format!("{} -> {}", self.id_desc(at.attacker), who)
                })
                .collect();
            self.checkpoint(format!("P{} attacks: {}", a, list.join(", ")));
        }
        self.ext.attack_def = attacks
            .iter()
            .filter_map(|at| self.def_player(at.def).map(|d| (at.attacker, d as u8)))
            .collect();
        if self.ext.later.on {
            let walkers = attacks.iter().filter(|at| matches!(at.def, Def::Walker(_)));
            self.ext.later.at_walker = walkers.map(|at| at.attacker).collect();
        }
        for at in &attacks {
            let bonus = self.attack_bonus_for(at.def);
            // Jace: attackers of this player (or their planeswalkers) get -5/-0.
            let weaken = self
                .def_player(at.def)
                .map_or(0, |d| self.players[d].attacked_power);
            if let Some(i) = self.idx(at.attacker) {
                let ts = if bonus.is_some() { self.stamp() } else { 0 };
                let x = &mut self.perms[i];
                x.attacking = true;
                x.attacked_turn = true;
                let hero = x.subtypes.iter().any(|s| s == "hero");
                x.temp_p = stat_add(x.temp_p, weaken as i32);
                // Garruk: creatures attacking one of his controller's opponents get +2/+2
                // and trample.
                if let Some((p, t, kw)) = bonus {
                    x.temp_p = stat_add(x.temp_p, p as i32);
                    x.temp_t = stat_add(x.temp_t, t as i32);
                    x.grant_eot(kw, ts);
                }
                self.players[a].px.hero_turn |= hero;
            }
        }
        self.recalc();
        if self.auditing() {
            self.audit_attacks(a, &attacks);
        }
        // "Whenever ~ attacks" and "whenever you attack" triggers.
        for at in &attacks {
            let Some(i) = self.idx(at.attacker) else {
                continue;
            };
            let x = self.perms[i].clone();
            for (k, ab) in self.abilities_of(&x).iter().enumerate() {
                if matches!(ab.trig, Trig::Attacks) {
                    // "Whenever ~ attacks while you control ..." (Wilderland Scrounger): true
                    // as it attacks, or it doesn't trigger.
                    if has!(ab.text, " attacks while ")
                        && !self.cond_holds(&ab.cond, x.ctrl as usize, Some(i))
                    {
                        continue;
                    }
                    // "Attacks for the first time each turn".
                    if ab.once_per_turn && k < 32 {
                        if x.fired & (1 << k) != 0 {
                            continue;
                        }
                        self.perms[i].fired |= 1 << k;
                    }
                    self.pending.push(Pending {
                        ctrl: x.ctrl,
                        source: Some(x.id),
                        card: x.card.unwrap_or((x.ctrl, NO_CARD)),
                        back: x.transformed,
                        ability: k as u16,
                        snapshot: (x.card.is_none() || x.tok != Tok::None).then(|| x.clone()),
                        subject: Some(x.id),
                        teamwork: false,
                        gift: false,
                        from_graveyard: false,
                        kicked: false,
                        overloaded: false,
                        x: None,
                        cast: false,
                        that_player: None,
                        reflexive: false,
                    });
                }
            }
        }
        // "Whenever you attack" once per combat (CR 508.1m); "whenever a creature you control
        // attacks alone" (`Cond::AttacksAlone`) is about the lone attacker.
        let lone = (attacks.len() == 1).then(|| attacks[0].attacker);
        self.emit(Ev::OthersAttack, a, lone);
        // "Whenever a creature you control attacks a player alone": no other creature is
        // attacking that player (those attacking other players or planeswalkers don't
        // matter - ruling 2026-08-21).
        for at in &attacks {
            let Def::Player(d) = at.def else { continue };
            let others = attacks
                .iter()
                .filter(|o| matches!(o.def, Def::Player(e) if e == d))
                .count();
            if others != 1 {
                continue;
            }
            if let Some(i) = self.idx(at.attacker) {
                let x = self.perms[i].clone();
                self.ext.alone_emit = true;
                self.emit_about(Ev::OthersAttack, a, &x);
                self.ext.alone_emit = false;
            }
        }
        // "Whenever a creature you control attacks": once per attacker, about it.
        for at in &attacks {
            if let Some(i) = self.idx(at.attacker) {
                let x = self.perms[i].clone();
                self.emit_about(Ev::EachAttacker, a, &x);
            }
        }
        self.run_pending();
        self.sba();
        // Creatures put onto the battlefield attacking by the attack triggers (Grim Reaper)
        // are attacking from now on and can be blocked (CR 506.3a).
        for (id, def) in std::mem::take(&mut self.ext.sneaked) {
            if self.idx(id).is_some() {
                attacks.push(Attack {
                    attacker: id,
                    def,
                    blockers: Vec::new(),
                    blocked: false,
                });
            }
        }
        attacks.retain(|at| self.idx(at.attacker).is_some());
        // Defenders: instant-speed answers before blocks (removal, flash blockers, Fog).
        let mut defenders: Vec<usize> = attacks
            .iter()
            .filter_map(|at| self.def_player(at.def))
            .collect();
        defenders.sort();
        defenders.dedup();
        let seats = |ps: &[usize]| ps.iter().fold(0u32, |m, &d| m | 1 << d);
        self.priority_window_except(seats(&defenders));
        for &d in &defenders {
            if self.players[d].alive {
                if self.is_human(d) {
                    let at = attacks.clone();
                    self.human_window(d, "Before blockers", move |g| ai::before_blocks(g, d, &at));
                } else {
                    ai::before_blocks(self, d, &attacks);
                }
            }
        }
        attacks.retain(|at| self.idx(at.attacker).is_some());
        // "End the turn" (Time Stop) in answer to the attack: no blocks, no damage.
        if self.end_turn {
            self.in_combat = false;
            self.end_combat();
            return;
        }
        self.fight(a, attacks, defenders, None);
    }

    /// Combat from the blocks on. `from` (a copy made while a defender chose its blocks): start at
    /// that defender, with these blocks.
    pub(super) fn fight(
        &mut self,
        a: usize,
        mut attacks: Vec<Attack>,
        defenders: Vec<usize>,
        mut from: Option<(usize, ai::block::Blocks)>,
    ) {
        let seats = |ps: &[usize]| ps.iter().fold(0u32, |m, &d| m | 1 << d);
        // Blocks.
        let start = from.as_ref().map_or(0, |f| f.0);
        if from.is_none() {
            self.enter_step(Step::DeclareBlockers);
        }
        for (n, &d) in defenders.iter().enumerate().skip(start) {
            if !self.players[d].alive {
                continue;
            }
            let mine: Vec<Attack> = attacks
                .iter()
                .filter(|at| self.def_player(at.def) == Some(d))
                .cloned()
                .collect();
            let blocks = if let Some((_, b)) = from.take() {
                b
            } else if self.is_human(d) {
                self.human_blocks(d, &mine)
            } else {
                ai::block::declare(self, a, n, &attacks, &defenders, &mine)
            };
            for (b, at_id) in blocks {
                let (Some(bi), Some(ai_)) = (self.idx(b), self.idx(at_id)) else {
                    continue;
                };
                if self.perms[bi].ctrl as usize != d || !self.can_block(bi, ai_) {
                    continue;
                }
                // One attacker per blocker, unless it "can block an additional creature" or
                // "any number of creatures" (CR 509.1a).
                let blocking = attacks.iter().filter(|x| x.blockers.contains(&b)).count();
                if blocking >= self.max_blocks(bi)
                    || attacks
                        .iter()
                        .any(|x| x.attacker == at_id && x.blockers.contains(&b))
                {
                    continue;
                }
                // "Can't be blocked by more than one creature" (The Tiger God).
                let one_only = self.static_holds(ai_, |t| {
                    has!(t, "can't be blocked by more than one creature")
                });
                if let Some(at) = attacks.iter_mut().find(|x| x.attacker == at_id) {
                    if one_only && !at.blockers.is_empty() {
                        continue;
                    }
                    at.blockers.push(b);
                }
            }
            // "Must be blocked this turn if able" (Joraga Invocation): an attacker left
            // unblocked gets one of the defender's free creatures that can block it (two
            // for menace), the least valuable first.
            if !self.ext.must_be_blocked.is_empty() {
                for k in 0..attacks.len() {
                    let at_id = attacks[k].attacker;
                    if !attacks[k].blockers.is_empty()
                        || self.def_player(attacks[k].def) != Some(d)
                        || !self.ext.must_be_blocked.contains(&at_id)
                    {
                        continue;
                    }
                    let Some(ai_) = self.idx(at_id) else { continue };
                    let mut free: Vec<usize> = (0..self.perms.len())
                        .filter(|&bi| {
                            let b = &self.perms[bi];
                            b.ctrl as usize == d
                                && self.can_block(bi, ai_)
                                && !attacks.iter().any(|x| x.blockers.contains(&b.id))
                        })
                        .collect();
                    free.sort_by(|&a, &b| {
                        ai::perm_value(self, a)
                            .partial_cmp(&ai::perm_value(self, b))
                            .unwrap()
                    });
                    let need = if self.perms[ai_].has(MENACE) { 2 } else { 1 };
                    if free.len() >= need {
                        let bot: Vec<usize> = free.iter().take(need).copied().collect();
                        let prompt = format!(
                            "{} must be blocked: choose what blocks it",
                            self.id_desc(at_id)
                        );
                        for bi in self.h_pick_n(d, &free, &prompt, &bot, need, need) {
                            attacks[k].blockers.push(self.perms[bi].id);
                        }
                    }
                }
            }
        }
        // Menace needs two or more blockers: a lone blocker's block was never legal (it
        // doesn't block, nor trigger "whenever ~ blocks").
        for at in attacks.iter_mut() {
            let menace = self
                .idx(at.attacker)
                .is_some_and(|i| self.perms[i].has(MENACE));
            if menace && at.blockers.len() == 1 {
                if self.log.is_some() {
                    let (x, b) = (self.id_desc(at.attacker), self.id_desc(at.blockers[0]));
                    self.note(|| format!("  menace: {} can't be blocked by {} alone", x, b));
                }
                at.blockers.clear();
            }
            at.blocked = !at.blockers.is_empty();
        }
        // "Whenever ~ blocks" and "whenever a creature blocks".
        let mut blockers: Vec<u32> = Vec::new();
        for b in attacks.iter().flat_map(|at| at.blockers.iter().copied()) {
            if !blockers.contains(&b) {
                blockers.push(b);
            }
        }
        for &b in &blockers {
            if let Some(bi) = self.idx(b) {
                self.perms[bi].blocking = true;
            }
        }
        self.ext.block_of = attacks
            .iter()
            .flat_map(|at| at.blockers.iter().map(move |&b| (b, at.attacker)))
            .collect();
        for b in blockers {
            if let Some(bi) = self.idx(b) {
                let snap = self.perms[bi].clone();
                self.emit_about(Ev::Blocks, snap.ctrl as usize, &snap);
                // "Whenever enchanted creature attacks or blocks" (Super-Soldier Serum):
                // the Aura's or Equipment's attack trigger, for the block.
                let mut add = Vec::new();
                for x in self.perms.iter().filter(|x| x.attached == Some(b)) {
                    let Some(r) = x.card else { continue };
                    for (k, a) in self.abilities_of(x).iter().enumerate() {
                        if matches!(a.trig, Trig::Event(Ev::EachAttacker, _))
                            && (a
                                .text
                                .starts_with("whenever enchanted creature attacks or blocks")
                                || a.text
                                    .starts_with("whenever equipped creature attacks or blocks"))
                        {
                            add.push(Pending {
                                ctrl: x.ctrl,
                                source: Some(x.id),
                                card: r,
                                back: x.transformed,
                                ability: k as u16,
                                snapshot: None,
                                subject: Some(b),
                                teamwork: false,
                                gift: false,
                                from_graveyard: false,
                                kicked: false,
                                overloaded: false,
                                x: None,
                                cast: false,
                                that_player: None,
                                reflexive: false,
                            });
                        }
                    }
                }
                self.pending.extend(add);
            }
        }
        for at in attacks.iter().filter(|at| at.blocked) {
            self.mbc_blocked(at.attacker);
        }
        if self.auditing() {
            self.audit_blocks(&attacks);
        }
        // Flanking: blockers without it get -1/-1.
        for at in &attacks {
            let flank = self
                .idx(at.attacker)
                .is_some_and(|i| self.perms[i].has(FLANKING));
            if flank {
                for b in &at.blockers {
                    if let Some(bi) = self.idx(*b) {
                        if !self.perms[bi].has(FLANKING) {
                            self.perms[bi].temp_p -= 1;
                            self.perms[bi].temp_t -= 1;
                        }
                    }
                }
            }
        }
        self.recalc();
        self.sba();
        // What a sneak cost can return (CR 702.190a).
        self.ext.unblocked = attacks
            .iter()
            .filter(|at| !at.blocked && self.idx(at.attacker).is_some_and(|i| self.perms[i].ctrl as usize == a))
            .map(|at| (at.attacker, at.def))
            .collect();
        // Combat tricks: the attacker first, then each defender.
        self.priority_window_except(1 << a | seats(&defenders));
        for (k, p) in std::iter::once(a)
            .chain(defenders.iter().copied())
            .enumerate()
        {
            if k > 0 && !self.players[p].alive {
                continue;
            }
            if self.is_human(p) {
                let at = attacks.clone();
                self.human_window(p, "After blockers (combat tricks)", move |g| {
                    ai::combat_tricks(g, p, &at)
                });
            } else {
                ai::combat_tricks(self, p, &attacks);
            }
        }
        self.ext.unblocked.clear();
        // Creatures that entered attacking (sneak) deal combat damage too.
        for (id, def) in std::mem::take(&mut self.ext.sneaked) {
            if self.idx(id).is_some() {
                attacks.push(Attack {
                    attacker: id,
                    def,
                    blockers: Vec::new(),
                    blocked: false,
                });
            }
        }
        self.recalc();
        if !self.fog {
            self.damage_steps(a, &defenders, &attacks);
        } else {
            self.note(|| "  combat damage is prevented (fog)".into());
        }
        self.in_combat = false;
        self.end_combat();
        self.run_pending();
        self.sba();
    }

    /// "Until your next turn, whenever one or more creatures attack one of your opponents,
    /// those creatures get +2/+2 and gain trample" (Garruk, Curse Breaker): what a creature
    /// attacking `def` gets - anyone's creature attacking a player who is an opponent of a
    /// player with such a bonus; nothing for attacking a planeswalker.
    pub fn attack_bonus_for(&self, def: Def) -> Option<(i16, i16, u32)> {
        let Def::Player(d) = def else {
            return None;
        };
        let mut sum: Option<(i16, i16, u32)> = None;
        for (g, pl) in self.players.iter().enumerate() {
            if g == d || !pl.alive {
                continue;
            }
            if let Some((p, t, kw)) = pl.attack_bonus {
                let s = sum.get_or_insert((0, 0, 0));
                *s = (s.0 + p, s.1 + t, s.2 | kw);
            }
        }
        sum
    }

    /// Turn these permanents without anything seeing it ("becomes tapped" doesn't trigger).
    fn set_tapped(&mut self, ids: &[u32], tapped: bool) {
        for &id in ids {
            if let Some(i) = self.idx(id) {
                self.perms[i].tapped = tapped;
            }
        }
    }

    /// Creatures stop attacking and blocking when combat ends.
    pub fn end_combat(&mut self) {
        self.ext.attack_def.clear();
        self.ext.unblocked.clear();
        self.ext.sneaked.clear();
        self.ext.block_of.clear();
        self.ext.first_struck = None;
        self.ext.mbc.removed.clear();
        for x in self.perms.iter_mut() {
            x.attacking = false;
            x.blocking = false;
        }
        self.recalc();
    }

    /// Is attacker `i` still in combat (CR 506.4): a creature, controlled by the attacking
    /// player `a`?
    fn still_attacking(&self, i: usize, a: usize) -> bool {
        let x = &self.perms[i];
        x.is_creature() && x.ctrl as usize == a && !self.ext.mbc.removed.contains(&x.id)
    }

    /// Is blocker `b` still in combat (CR 506.4): a creature, controlled by the player it
    /// blocked for (the attacked player, or the planeswalker's controller, as attackers were
    /// declared)?
    fn still_blocking(&self, b: usize, at: &Attack) -> bool {
        let d = self
            .ext
            .attack_def
            .iter()
            .find(|e| e.0 == at.attacker)
            .map(|e| e.1 as usize)
            .or_else(|| self.def_player(at.def));
        let x = &self.perms[b];
        x.is_creature() && Some(x.ctrl as usize) == d
    }

    /// How many creatures blocker `b` can block (CR 509.1a): one, plus one for each "can
    /// block an additional creature each combat"; "can block any number of creatures".
    pub fn max_blocks(&self, b: usize) -> usize {
        let p = self.perms[b].ctrl as usize;
        if self.static_holds(b, |t| has!(t, "~ can block any number of creatures"))
            || self.controls_static(p, None, |t| {
                has!(t, "creatures you control can block any number of creatures")
            })
        {
            return usize::MAX;
        }
        let more = |t: &str| {
            if t.contains("can block an additional two creatures") {
                2
            } else if t.contains("can block an additional creature") {
                1
            } else {
                0
            }
        };
        let own: usize = self
            .statics_of(b)
            .filter(|(a, ok)| *ok && has!(a.text, "~ can block an additional"))
            .map(|(a, _)| more(&a.text))
            .sum();
        let id = self.perms[b].id;
        let granted: usize = (0..self.perms.len())
            .filter(|&i| self.perms[i].ctrl as usize == p)
            .flat_map(|i| {
                self.statics_of(i)
                    .filter(|(_, ok)| *ok)
                    .map(move |(a, _)| (i, a))
            })
            .filter(|(i, a)| {
                has!(a.text, "creature you control can block an additional")
                    && !(has!(a.text, "other creature") && self.perms[*i].id == id)
                    || has!(a.text, "creatures you control can block an additional")
                        && !(has!(a.text, "other creatures") && self.perms[*i].id == id)
            })
            .map(|(_, a)| more(&a.text))
            .sum();
        1 + own + granted
    }

    /// The combat damage steps: the first-strike one when a creature in combat has first
    /// or double strike, then the regular one (CR 510.4). Players get priority in each
    /// combat damage step (CR 510.3), so between the two there is a window for tricks: the
    /// attacker first, then each defender.
    pub(crate) fn damage_steps(&mut self, a: usize, defenders: &[usize], attacks: &[Attack]) {
        self.damage_step(a, attacks, true);
        if self.ext.first_struck.is_some() && self.players[a].alive {
            self.priority_window_except(defenders.iter().fold(1u32 << a, |m, &d| m | 1 << d));
            for p in std::iter::once(a).chain(defenders.iter().copied()) {
                if !self.players[p].alive {
                    continue;
                }
                if self.is_human(p) {
                    let at = attacks.to_vec();
                    self.human_window(p, "After first-strike damage (combat tricks)", move |g| {
                        ai::second_strike_tricks(g, p, &at)
                    });
                } else {
                    ai::second_strike_tricks(self, p, attacks);
                }
            }
            self.recalc();
            self.sba();
            self.run_pending();
        }
        self.damage_step(a, attacks, false);
        // (Players get priority after combat damage, CR 510.3.)
        self.priority_window();
    }

    pub(crate) fn damage_step(&mut self, a: usize, attacks: &[Attack], first: bool) {
        self.ext.mbc.event = self.ext.mbc.event.wrapping_add(self.ext.later.on as u32);
        // Attackers and blockers that left, stopped being creatures or changed controller
        // are removed from combat (CR 506.4): they deal and are dealt no combat damage. A
        // blocked attacker stays blocked.
        let mut attacks: Vec<Attack> = attacks.to_vec();
        for at in attacks.iter_mut() {
            let Some(i) = self.idx(at.attacker) else {
                continue;
            };
            if !self.still_attacking(i, a) {
                self.perms[i].attacking = false;
                continue;
            }
            let keep: Vec<u32> = at
                .blockers
                .iter()
                .copied()
                .filter(|&b| {
                    let ok = self.idx(b).is_some_and(|bi| self.still_blocking(bi, at));
                    if !ok {
                        if let Some(bi) = self.idx(b) {
                            self.perms[bi].blocking = false;
                        }
                    }
                    ok
                })
                .collect();
            at.blockers = keep;
        }
        attacks.retain(|at| {
            self.idx(at.attacker)
                .is_some_and(|i| self.still_attacking(i, a))
        });
        let attacks = &attacks[..];
        let in_combat: Vec<u32> = attacks
            .iter()
            .flat_map(|at| std::iter::once(at.attacker).chain(at.blockers.iter().copied()))
            .collect();
        let has_fs = |g: &Self, id: u32| {
            g.idx(id)
                .is_some_and(|i| g.perms[i].has(FIRST_STRIKE | DOUBLE_STRIKE))
        };
        let any_first = in_combat.iter().any(|&id| has_fs(self, id));
        if first {
            // Who has first strike or double strike as the first-strike step begins: only
            // they deal damage now, and in the regular step only those that didn't, plus
            // those with double strike then (CR 510.4, 702.7c, 702.4d).
            self.ext.first_struck = any_first.then(|| {
                in_combat
                    .iter()
                    .copied()
                    .filter(|&id| has_fs(self, id))
                    .collect()
            });
            if !any_first {
                return;
            }
            // (A first-strike damage step only when someone has first or double strike,
            // CR 510.4.)
            self.enter_step(Step::FirstStrikeDamage);
        } else {
            self.enter_step(Step::CombatDamage);
        }
        let struck = if first {
            None
        } else {
            self.ext.first_struck.take()
        };
        let strikes = |x: &Perm| {
            if first {
                x.has(FIRST_STRIKE | DOUBLE_STRIKE)
            } else {
                match &struck {
                    Some(v) => !v.contains(&x.id) || x.has(DOUBLE_STRIKE),
                    // There was no first-strike step: everything deals damage.
                    None => true,
                }
            }
        };
        // (target perm or player, amount, source id)
        let mut to_perms: Vec<(u32, i16, u32)> = Vec::new();
        let mut to_players: Vec<(usize, i32, u32, bool)> = Vec::new();
        let mut to_walkers: Vec<(u32, i16, u32)> = Vec::new();
        // Each blocker's attackers: a creature blocking several divides its damage among
        // them (CR 510.1d).
        let mut blocked_by: Vec<(u32, Vec<u32>)> = Vec::new();
        // Combat damage already assigned to each creature in this step, and whether any of
        // it comes from a source with deathtouch: "lethal" counts it (CR 702.19b, 702.2c).
        let mut pending: Vec<(u32, i16, bool)> = Vec::new();
        for at in attacks {
            let Some(ai_) = self.idx(at.attacker) else {
                continue;
            };
            let x = self.perms[ai_].clone();
            let mut blockers: Vec<usize> =
                at.blockers.iter().filter_map(|b| self.idx(*b)).collect();
            if blockers.len() > 1 {
                // The attacking player divides the damage among the blockers as they choose
                // (CR 510.1c; there is no damage assignment order since 2024): the bot's
                // plan kills the most valuable blockers it can first.
                blockers = ai::damage_order(self, ai_, &blockers);
            }
            let power = self.combat_power(&x);
            if strikes(&x) && power > 0 {
                if !at.blocked {
                    match at.def {
                        Def::Player(p) => to_players.push((p, power as i32, x.id, false)),
                        Def::Walker(w) => to_walkers.push((w, power, x.id)),
                    }
                } else {
                    // (The player at the table divides the damage among several blockers,
                    // and between a blocker and the defender with trample.)
                    let lethals: Vec<i16> = blockers
                        .iter()
                        .map(|&bi| assign_lethal(&self.perms[bi], x.has(DEATHTOUCH), &pending))
                        .collect();
                    let asked = (self.is_human(x.ctrl as usize)
                        && (blockers.len() > 1 || x.has(TRAMPLE) && !blockers.is_empty()))
                    .then(|| self.h_combat_damage(&x, &blockers, &lethals, power));
                    let mut left = power;
                    for (k, &bi) in blockers.iter().enumerate() {
                        let b = &self.perms[bi];
                        let lethal = lethals[k];
                        let last = k + 1 == blockers.len();
                        let give = if let Some(v) = &asked {
                            v[k]
                        } else if last && !x.has(TRAMPLE) {
                            left
                        } else {
                            left.min(lethal)
                        };
                        if give > 0 {
                            to_perms.push((b.id, give, x.id));
                            note_pending(&mut pending, b.id, give, x.has(DEATHTOUCH));
                        }
                        left -= give;
                    }
                    if x.has(TRAMPLE) && left > 0 {
                        match at.def {
                            Def::Player(p) => to_players.push((p, left as i32, x.id, true)),
                            Def::Walker(w) => to_walkers.push((w, left, x.id)),
                        }
                    }
                }
            }
            for &bi in &blockers {
                let b = self.perms[bi].id;
                match blocked_by.iter_mut().find(|e| e.0 == b) {
                    Some(e) => e.1.push(x.id),
                    None => blocked_by.push((b, vec![x.id])),
                }
            }
        }
        for (b, atts) in blocked_by {
            let Some(bi) = self.idx(b) else { continue };
            let bl = self.perms[bi].clone();
            let power = self.combat_power(&bl);
            if !strikes(&bl) || power <= 0 {
                continue;
            }
            let targets: Vec<usize> = atts.iter().filter_map(|&id| self.idx(id)).collect();
            if targets.len() <= 1 {
                if let Some(&ti) = targets.first() {
                    to_perms.push((self.perms[ti].id, power, b));
                }
                continue;
            }
            // Blocking several attackers: lethal damage to each in turn, the rest to the
            // last (the player at the table divides it, CR 510.1d).
            let lethals: Vec<i16> = targets
                .iter()
                .map(|&ti| assign_lethal(&self.perms[ti], bl.has(DEATHTOUCH), &pending))
                .collect();
            let asked = self
                .is_human(bl.ctrl as usize)
                .then(|| self.h_combat_damage(&bl, &targets, &lethals, power));
            let mut left = power;
            for (k, &ti) in targets.iter().enumerate() {
                let t = &self.perms[ti];
                let lethal = lethals[k];
                let give = if let Some(v) = &asked {
                    v[k]
                } else if k + 1 == targets.len() {
                    left
                } else {
                    left.min(lethal)
                };
                if give > 0 {
                    to_perms.push((t.id, give, b));
                    note_pending(&mut pending, t.id, give, bl.has(DEATHTOUCH));
                }
                left -= give;
            }
        }
        // Apply (all at once: sources were read before any damage).
        let src_info: std::collections::HashMap<u32, (u8, u32, u8, u8, u8, u8)> = self
            .perms
            .iter()
            .map(|x| {
                let toxic = x.card.map(|r| self.card(r).toxic).unwrap_or(0);
                (
                    x.id,
                    (x.ctrl, x.eff_kw, x.colors, x.commander, toxic, x.owner),
                )
            })
            .collect();
        // Damage doublers (Gratuitous Violence, Twinflame Tyrant) double combat damage to
        // creatures and planeswalkers too.
        let doubled = |g: &Self, ctrl: u8, src: u32, n: i16, to: usize| {
            n.saturating_mul(g.damage_times(ctrl as usize, Some(src), to) as i16)
        };
        let mut lifelink: Vec<(usize, i32, u32)> = Vec::new();
        let outer_cause = self.cause;
        // All of this step's damage is dealt at once: one "is dealt damage" event per
        // permanent (Red Hulk's Enrage triggers once, not once per blocker).
        self.ext.defer_damaged = Some(Vec::new());
        // Combat damage dealt to creatures and planeswalkers: (source, amount).
        let mut to_others: Vec<(u32, i32)> = Vec::new();
        for (target, n, src) in to_perms {
            let Some(&(ctrl, kw, colors, _, _, _)) = src_info.get(&src) else {
                continue;
            };
            let Some(ti) = self.idx(target) else { continue };
            let n = doubled(self, ctrl, src, n, self.perms[ti].ctrl as usize);
            // "Prevent all combat damage that would be dealt to and dealt by ~" (Fog Bank).
            if kw & (NO_COMBAT_DAMAGE_BY | NO_DAMAGE_BY) != 0
                || self.perms[ti].has(NO_COMBAT_DAMAGE_TO)
            {
                if self.log.is_some() {
                    let (s, t) = (self.id_desc(src), self.id_desc(target));
                    self.note(|| format!("  {} -> {}: {} combat damage prevented", s, t, n));
                }
                continue;
            }
            let typed = self.safe_from_creatures(ti)
                || self.ext.later.on
                && self.idx(src).is_some_and(|s| self.type_protected(&self.perms[ti], &self.perms[s].subtypes));
            if self.perms[ti].protection & (colors | PROT_ALL) != 0 || typed {
                if self.log.is_some() {
                    let (s, t) = (self.id_desc(src), self.id_desc(target));
                    self.note(|| format!("  {} -> {}: {} damage prevented (protection)", s, t, n));
                }
                continue;
            }
            if self.log.is_some() {
                let (s, t) = (self.id_desc(src), self.id_desc(target));
                let dt = if kw & DEATHTOUCH != 0 {
                    " (deathtouch)"
                } else {
                    ""
                };
                let ll = if kw & LIFELINK != 0 {
                    " (lifelink)"
                } else {
                    ""
                };
                let step = if first { " [first strike]" } else { "" };
                self.note(|| {
                    format!(
                        "  {} deals {} combat damage to {}{}{}{}",
                        s, n, t, dt, ll, step
                    )
                });
            }
            self.perms[ti].hurt_by = src;
            if let Some(si) = self.idx(src) {
                self.perms[si].ever_hit = true;
            }
            let Some(ti) = self.idx(target) else { continue };
            // Prevented damage (shield counters, "prevent all damage") gives no life.
            // (Wither and infect: as -1/-1 counters.)
            let dealt = self.damage_perm_kw(ti, n, kw);
            self.mbc_dealt(ctrl as usize, Some(src), None, dealt as i32);
            if dealt > 0 {
                to_others.push((src, dealt as i32));
            }
            if let Some(si) = self.idx(src) {
                self.perms[si].dealt_damage = true;
            }
            if kw & LIFELINK != 0 && dealt > 0 {
                lifelink.push((ctrl as usize, dealt as i32, src));
            }
        }
        for (w, n, src) in to_walkers {
            let Some(&(ctrl, kw, colors, _, _, _)) = src_info.get(&src) else {
                continue;
            };
            let Some(wi) = self.idx(w) else { continue };
            let n = doubled(self, ctrl, src, n, self.perms[wi].ctrl as usize);
            if self.perms[wi].protection & (colors | PROT_ALL) != 0
                || kw & (NO_COMBAT_DAMAGE_BY | NO_DAMAGE_BY) != 0
            {
                continue;
            }
            let dealt = self.damage_perm(wi, n, false);
            self.mbc_dealt(ctrl as usize, Some(src), None, dealt as i32);
            if dealt > 0 {
                to_others.push((src, dealt as i32));
            }
            if self.log.is_some() {
                let d = self.id_desc(w);
                self.note(|| format!("  {} combat damage to planeswalker {}", dealt, d));
            }
            if let Some(si) = self.idx(src) {
                self.perms[si].dealt_damage = true;
            }
            if kw & LIFELINK != 0 && dealt > 0 {
                lifelink.push((ctrl as usize, dealt as i32, src));
            }
        }
        for (id, n) in self.ext.defer_damaged.take().unwrap_or_default() {
            self.emit_damaged(id, n);
        }
        let mut dealt: Vec<u32> = Vec::new();
        // All the combat damage each source dealt this step ("put that many +1/+1 counters
        // on it": Quilled Greatwurm).
        let mut totals: std::collections::HashMap<u32, i32> = std::collections::HashMap::new();
        // The player each source dealt combat damage to (`Pending::that_player`).
        let mut hit_player: std::collections::HashMap<u32, u8> = std::collections::HashMap::new();
        for &(src, n) in &to_others {
            *totals.entry(src).or_insert(0) += n;
        }
        for (p, n, src, trample) in to_players {
            let Some(&(ctrl, kw, _, cmd, toxic, owner)) = src_info.get(&src) else {
                continue;
            };
            // A player who left the game is dealt no damage (CR 800.4a): no commander damage,
            // lifelink or "deals combat damage to a player" either.
            let prevented = self.ext.later.shielded & 1 << (p % 8) != 0;
            if kw & (NO_COMBAT_DAMAGE_BY | NO_DAMAGE_BY) != 0 || !self.players[p].alive || prevented {
                continue;
            }
            let n = n * self.damage_times(ctrl as usize, Some(src), p);
            if trample && self.log.is_some() {
                let d = self.id_desc(src);
                self.note(|| format!("  {} tramples over for {}", d, n));
            }
            if let Some(s) = self.stats.as_mut() {
                s.players[a].combat_to[p % 8] += n;
            }
            self.cause = super::audit::Cause::Combat(src, ctrl);
            self.damage_player(a, p, n, toxic, kw & INFECT != 0);
            self.mbc_dealt(ctrl as usize, Some(src), Some(p), n);
            self.cause = outer_cause;
            if let Some(si) = self.idx(src) {
                self.perms[si].dealt_damage = true;
            }
            // Commander damage is counted per commander: whoever controls it now, it's its
            // owner's (CR 903.10a).
            if cmd > 0 {
                let o = owner as usize % 8;
                self.players[p].cmd_damage[o][cmd as usize % 3] += n;
                let total = self.players[p].cmd_damage[o][cmd as usize % 3];
                self.note(|| {
                    format!(
                        "  commander damage to P{} from P{}'s commander: {} total",
                        p, o, total
                    )
                });
            }
            if kw & LIFELINK != 0 {
                lifelink.push((ctrl as usize, n, src));
            }
            *totals.entry(src).or_insert(0) += n;
            hit_player.entry(src).or_insert(p as u8);
            if let Some(si) = self.idx(src) {
                self.perms[si].hit_turn |= 1 << p.min(7);
                self.perms[si].ever_hit = true;
                self.perms[si].hit_amount = n.clamp(0, i16::MAX as i32) as i16;
            }
            dealt.push(src);
        }
        // All the combat damage one source with lifelink dealt this step is one life-gain
        // event (CR 120.3f), however many creatures and players it was dealt to.
        let mut gains: Vec<(usize, i32, u32)> = Vec::new();
        for (p, n, src) in lifelink {
            match gains.iter_mut().find(|e| e.0 == p && e.2 == src) {
                Some(e) => e.1 += n,
                None => gains.push((p, n, src)),
            }
        }
        for (p, n, src) in gains {
            self.cause = super::audit::Cause::Combat(src, p as u8);
            self.gain_life(p, n);
            self.cause = outer_cause;
        }
        // "Whenever ~ deals combat damage to a player."
        let from = self.pending.len();
        // "Whenever a creature you control deals combat damage" (not "to a player"): also
        // for damage dealt only to creatures and planeswalkers.
        let mut seen: Vec<u32> = dealt.clone();
        for &(id, _) in &to_others {
            if seen.contains(&id) {
                continue;
            }
            seen.push(id);
            let Some(i) = self.idx(id) else { continue };
            let x = self.perms[i].clone();
            let k0 = self.pending.len();
            self.ext.combat_damage_no_player = true;
            self.emit_about(Ev::CombatDamageAny, x.ctrl as usize, &x);
            self.ext.combat_damage_no_player = false;
            self.that_many(k0, totals.get(&id).copied().unwrap_or(0));
        }
        for id in dealt {
            let Some(i) = self.idx(id) else { continue };
            let x = self.perms[i].clone();
            let k0 = self.pending.len();
            self.emit_about(Ev::CombatDamageAny, x.ctrl as usize, &x);
            self.that_many(k0, totals.get(&id).copied().unwrap_or(0));
            self.later_hit(x.id, x.hit_amount as i32);
            self.mbc_hit(x.id, x.ctrl as usize, hit_player.get(&id).copied());
            for (k, ab) in self.abilities_of(&x).iter().enumerate() {
                // "Until end of turn, whenever ~ deals combat damage to a player, ..."
                // activated this turn (Lyra): once per activation.
                let later = self
                    .ext
                    .eot_hit_triggers
                    .iter()
                    .filter(|e| **e == (x.id, k as u16))
                    .count();
                for _ in 0..later + (matches!(ab.trig, Trig::CombatDamage)) as usize {
                    self.pending.push(Pending {
                        ctrl: x.ctrl,
                        source: Some(x.id),
                        card: x.card.unwrap_or((x.ctrl, NO_CARD)),
                        back: x.transformed,
                        ability: k as u16,
                        snapshot: (x.card.is_none() || x.tok != Tok::None).then(|| x.clone()),
                        subject: Some(x.id),
                        teamwork: false,
                        gift: false,
                        from_graveyard: false,
                        kicked: false,
                        overloaded: false,
                        x: None,
                        cast: false,
                        that_player: hit_player.get(&id).copied(),
                        reflexive: false,
                    });
                }
            }
        }
        // "Whenever one or more Heroes you control deal combat damage to a player": once for
        // the damage step, not once per creature.
        self.batch_one_or_more(from);
        // "When this creature deals combat damage, sacrifice it" (Dropkick Bomber's Goblin).
        for id in seen {
            if self.ext.sac_on_combat_damage.contains(&id) {
                if let Some(i) = self.idx(id) {
                    self.sacrifice(i);
                }
            }
        }
        self.ext.eot_hit_firing = true;
        self.sba();
        self.run_pending();
        self.ext.eot_hit_firing = false;
    }
}
