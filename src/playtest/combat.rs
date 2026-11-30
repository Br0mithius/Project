//! Combat (CR 506-511): attacks on players and planeswalkers, legal blocks, first-strike
//! and regular damage steps, trample, deathtouch, lifelink, toxic, commander damage.

use super::ai;
use super::compile::*;
use super::state::*;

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

impl<'a> Game<'a> {
    pub fn can_attack(&self, i: usize) -> bool {
        let x = &self.perms[i];
        // "~ can attack as though it didn't have defender" (while its condition holds),
        // "creatures you control can attack as though they didn't have defender" (Ghalta).
        let defender = x.has(DEFENDER)
            && !self.static_holds(i, |t| {
                t.contains("~ can attack as though it didn't have defender")
            })
            && self
                .rules
                .get(x.ctrl as usize)
                .is_none_or(|r| r & R_DEFENDERS_ATTACK == 0);
        // "~ can't attack unless you control two or more other Wolves".
        let barred = self
            .statics_of(i)
            .any(|(a, ok)| a.text.contains("~ can't attack unless") && !ok);
        x.is_creature()
            && !x.tapped
            && !(x.sick && !x.has(HASTE))
            && !defender
            && !x.locked
            && !barred
    }

    /// Permanent `i`'s own static abilities, each with whether its condition holds.
    pub fn statics_of(&self, i: usize) -> impl Iterator<Item = (&'a SimAbility, bool)> + '_ {
        let x = &self.perms[i];
        let p = x.ctrl as usize;
        self.abilities_of(x)
            .iter()
            .filter(|a| a.trig == Trig::Static)
            .map(move |a| (a, self.cond_holds(&a.cond, p, Some(i))))
    }

    /// Does permanent `i` have a static ability with this wording, whose condition holds?
    pub fn static_holds(&self, i: usize, f: impl Fn(&str) -> bool) -> bool {
        self.statics_of(i).any(|(a, ok)| ok && f(&a.text))
    }

    /// "Attacks each combat if able" (or goaded).
    pub fn must_attack(&self, i: usize) -> bool {
        self.perms[i].goad.is_some()
            || self.static_holds(i, |t| t.contains("attacks each combat if able"))
    }

    /// "~ can't be blocked by Walls / Humans / creatures with power 2 or less".
    fn evades(&self, a: usize, b: usize) -> bool {
        let bl = &self.perms[b];
        self.statics_of(a).any(|(ab, ok)| {
            let Some(what) = ok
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
        (0..self.perms.len()).any(|i| {
            self.perms[i].ctrl as usize == d
                && self.static_holds(i, |t| t.contains("creatures with flying can't attack you"))
        })
    }

    /// May creature `i` attack player `d`? (Storm, Windrider keeps flyers off its controller.)
    pub fn may_attack_player(&self, i: usize, d: usize) -> bool {
        !(self.perms[i].has(FLYING) && self.flyers_barred(d))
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
        if at.protection & bl.colors != 0 || at.protection & PROT_ALL != 0 {
            return false;
        }
        !self.evades(a, b)
    }

    /// Mana per creature attacking player `d` (Propaganda; Dáin with an enduring story).
    pub fn attack_tax(&self, d: usize) -> u32 {
        if self.rules.get(d).is_none_or(|r| r & R_ATTACK_TAX == 0) {
            return 0;
        }
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == d && self.perm_rules(x) & R_ATTACK_TAX != 0)
            .filter_map(|x| x.card.and_then(|r| self.card(r).attack_tax.as_ref()))
            .filter(|(_, cond)| self.cond_holds(cond, d, None))
            .map(|(n, _)| *n as u32)
            .sum()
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
                        t.contains("no more than one creature can attack ~ each combat")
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

    pub fn combat(&mut self, a: usize) {
        if !self.is_human(a) {
            ai::crew_for_combat(self, a);
        }
        let mut declared = if self.is_human(a) {
            self.human_attacks(a)
        } else if self.log.is_some() {
            let mut why = Vec::new();
            let d = ai::declare_attacks_why(self, a, Some(&mut why));
            for w in why {
                self.note(|| format!("AI P{} attack: {}", a, w));
            }
            d
        } else {
            ai::declare_attacks(self, a)
        };
        // Storm, Windrider: flyers can't attack its controller.
        declared.retain(|(id, def)| match (*def, self.idx(*id)) {
            (Def::Player(d), Some(i)) => self.may_attack_player(i, d),
            _ => true,
        });
        if self.is_human(a) {
            self.human_walker_attackers(a, &mut declared);
        }
        self.limit_walker_attackers(&mut declared);
        // "Creatures can't attack you unless their controller pays {2} for each": what
        // can't be paid for stays home.
        if self.rule_anywhere(R_ATTACK_TAX) {
            let mut keep = Vec::new();
            let n = declared.len();
            for (id, def) in declared {
                let tax = match def {
                    Def::Player(d) => self.attack_tax(d),
                    Def::Walker(_) => 0,
                };
                if tax == 0 || self.pay(a, &Mana::generic(tax)) {
                    keep.push((id, def));
                }
            }
            let unpaid = n - keep.len();
            if unpaid > 0 {
                self.note(|| format!("P{} {} attacker(s) stay home: attack tax unpaid", a, unpaid));
            }
            declared = keep;
        }
        if declared.is_empty() {
            return;
        }
        self.in_combat = true;
        let mut attacks: Vec<Attack> = Vec::new();
        for (id, def) in declared {
            let Some(i) = self.idx(id) else { continue };
            if !self.can_attack(i) {
                continue;
            }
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
                self.perms[i].temp_p += plains;
                self.perms[i].temp_t += plains;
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
        for at in &attacks {
            let bonus = self.attack_bonus_for(at.def);
            // Jace: attackers of this player (or their planeswalkers) get -5/-0.
            let weaken = self
                .def_player(at.def)
                .map_or(0, |d| self.players[d].attacked_power);
            if let Some(i) = self.idx(at.attacker) {
                let x = &mut self.perms[i];
                x.attacking = true;
                x.attacked_turn = true;
                x.temp_p += weaken;
                // Garruk: creatures attacking one of his controller's opponents get +2/+2
                // and trample.
                if let Some((p, t, kw)) = bonus {
                    x.temp_p += p;
                    x.temp_t += t;
                    x.temp_kw |= kw;
                }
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
                if ab.trig == Trig::Attacks {
                    // "Whenever ~ attacks while you control ..." (Wilderland Scrounger): true
                    // as it attacks, or it doesn't trigger.
                    if ab.text.contains(" attacks while ")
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
                        back: false,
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
        attacks.retain(|at| self.idx(at.attacker).is_some());
        // Defenders: instant-speed answers before blocks (removal, flash blockers, Fog).
        let mut defenders: Vec<usize> = attacks
            .iter()
            .filter_map(|at| self.def_player(at.def))
            .collect();
        defenders.sort();
        defenders.dedup();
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
        // Blocks.
        for &d in &defenders {
            if !self.players[d].alive {
                continue;
            }
            let mine: Vec<Attack> = attacks
                .iter()
                .filter(|at| self.def_player(at.def) == Some(d))
                .cloned()
                .collect();
            let blocks = if self.is_human(d) {
                self.human_blocks(d, &mine)
            } else if self.log.is_some() {
                let mut why = Vec::new();
                let b = ai::declare_blocks_why(self, d, &mine, Some(&mut why));
                for w in why {
                    self.note(|| format!("AI P{} block: {}", d, w));
                }
                b
            } else {
                ai::declare_blocks(self, d, &mine)
            };
            for (b, at_id) in blocks {
                let (Some(bi), Some(ai_)) = (self.idx(b), self.idx(at_id)) else {
                    continue;
                };
                if self.perms[bi].ctrl as usize != d || !self.can_block(bi, ai_) {
                    continue;
                }
                if attacks.iter().any(|x| x.blockers.contains(&b)) {
                    continue;
                }
                // "Can't be blocked by more than one creature" (The Tiger God).
                let one_only = self.static_holds(ai_, |t| {
                    t.contains("can't be blocked by more than one creature")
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
        let blockers: Vec<u32> = attacks
            .iter()
            .flat_map(|at| at.blockers.iter().copied())
            .collect();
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
                                back: false,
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
                            });
                        }
                    }
                }
                self.pending.extend(add);
            }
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
        // Combat tricks: the attacker first, then each defender.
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
        self.recalc();
        if !self.fog {
            self.damage_step(a, &attacks, true);
            self.damage_step(a, &attacks, false);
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

    /// Creatures stop attacking and blocking when combat ends.
    pub fn end_combat(&mut self) {
        self.ext.attack_def.clear();
        self.ext.block_of.clear();
        for x in self.perms.iter_mut() {
            x.attacking = false;
            x.blocking = false;
        }
        self.recalc();
    }

    /// One combat damage step (`first` = the first-strike step).
    pub(crate) fn damage_step(&mut self, a: usize, attacks: &[Attack], first: bool) {
        let strikes = |x: &Perm| {
            let fs = x.has(FIRST_STRIKE | DOUBLE_STRIKE);
            if first {
                fs
            } else {
                !x.has(FIRST_STRIKE) || x.has(DOUBLE_STRIKE)
            }
        };
        let any_first = attacks.iter().any(|at| {
            self.idx(at.attacker)
                .is_some_and(|i| self.perms[i].has(FIRST_STRIKE | DOUBLE_STRIKE))
                || at.blockers.iter().any(|b| {
                    self.idx(*b)
                        .is_some_and(|i| self.perms[i].has(FIRST_STRIKE | DOUBLE_STRIKE))
                })
        });
        if first && !any_first {
            return;
        }
        // (target perm or player, amount, source id)
        let mut to_perms: Vec<(u32, i16, u32)> = Vec::new();
        let mut to_players: Vec<(usize, i32, u32, bool)> = Vec::new();
        let mut to_walkers: Vec<(u32, i16, u32)> = Vec::new();
        for at in attacks {
            let Some(ai_) = self.idx(at.attacker) else {
                continue;
            };
            let x = self.perms[ai_].clone();
            let mut blockers: Vec<usize> =
                at.blockers.iter().filter_map(|b| self.idx(*b)).collect();
            if blockers.len() > 1 {
                // The attacking player orders the blockers for damage (CR 510.1c).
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
                    let asked = (self.is_human(x.ctrl as usize)
                        && (blockers.len() > 1 || x.has(TRAMPLE) && !blockers.is_empty()))
                    .then(|| self.h_combat_damage(&x, &blockers, power));
                    let mut left = power;
                    for (k, &bi) in blockers.iter().enumerate() {
                        let b = &self.perms[bi];
                        let lethal = if x.has(DEATHTOUCH) {
                            1
                        } else {
                            (b.t - b.damage).max(0)
                        };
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
                let b = &self.perms[bi];
                let power = self.combat_power(b);
                if strikes(b) && power > 0 {
                    to_perms.push((x.id, power, b.id));
                }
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
            if self.perms[ti].protection & (colors | PROT_ALL) != 0 {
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
            let dealt = self.damage_perm(ti, n, kw & DEATHTOUCH != 0);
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
        for &(src, n) in &to_others {
            *totals.entry(src).or_insert(0) += n;
        }
        for (p, n, src, trample) in to_players {
            let Some(&(ctrl, kw, _, cmd, toxic, owner)) = src_info.get(&src) else {
                continue;
            };
            if kw & (NO_COMBAT_DAMAGE_BY | NO_DAMAGE_BY) != 0 {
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
            self.damage_player(a, p, n, toxic);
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
            if let Some(si) = self.idx(src) {
                self.perms[si].hit_turn |= 1 << p.min(7);
                self.perms[si].ever_hit = true;
                self.perms[si].hit_amount = n.clamp(0, i16::MAX as i32) as i16;
            }
            dealt.push(src);
        }
        // One source's lifelink is one life gain however many things it damaged at once
        // (two blockers, or a blocker and the player with trample): "whenever you gain
        // life" triggers once for it (Drogskol Reaver), not once per thing damaged.
        let mut merged: Vec<(usize, i32, u32)> = Vec::new();
        for (p, n, src) in lifelink {
            match merged.iter_mut().find(|m| m.0 == p && m.2 == src) {
                Some(m) => m.1 += n,
                None => merged.push((p, n, src)),
            }
        }
        for (p, n, src) in merged {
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
            for (k, ab) in self.abilities_of(&x).iter().enumerate() {
                // "Until end of turn, whenever ~ deals combat damage to a player, ..."
                // activated this turn (Lyra): once per activation.
                let later = self
                    .ext
                    .eot_hit_triggers
                    .iter()
                    .filter(|e| **e == (x.id, k as u16))
                    .count();
                for _ in 0..later + (ab.trig == Trig::CombatDamage) as usize {
                    self.pending.push(Pending {
                        ctrl: x.ctrl,
                        source: Some(x.id),
                        card: x.card.unwrap_or((x.ctrl, NO_CARD)),
                        back: false,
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
