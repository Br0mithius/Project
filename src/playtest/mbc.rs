//! Cards of the Mystery Booster: Commander Edition (MBC) and of the Nauctis (NAU) and Darkhold
//! Destiny (MDD) previews whose rules are their own: added to `special`, `later` and
//! `restate`. Nothing here is touched in a game without such a card (`Later::on`).

use super::ai;
use super::compile::*;
use super::later::On;
use super::resolve::Ctx;
use super::special::{sp, Aim, Special};
use super::state::*;

/// See `special::SPECIALS`.
pub const SPECIALS: &[Special] = &[
    // ---- Nauctis
    sp(
        "you may search your library for up to two creature cards with power 2 or less, reveal them, put them into your hand, then shuffle",
        "special: two small creature cards",
        Aim::None,
        3.0,
    ),
    sp(
        "copy it, except the copy is a 1/1 fish creature in addition to its other types",
        "special: a fish copy of the spell",
        Aim::None,
        2.0,
    ),
    sp(
        "you may exile one of them from your graveyard. if you do, put that card onto the battlefield tapped at the beginning of the next end step",
        "special: a discarded land for later",
        Aim::None,
        1.5,
    ),
    // ---- Darkhold Destiny
    sp(
        "put a sin counter on ~. draw a card for each sin counter on it, then you lose 1 life for each card in your hand",
        "special: sin counters, cards and life",
        Aim::None,
        2.5,
    ),
    sp(
        "each player's life total becomes the lowest life total among all players",
        "special: everyone at the lowest life total",
        Aim::None,
        3.0,
    ),
    sp(
        "you may create that many tapped 2/2 black zombie creature tokens. do this only once each turn",
        "special: a zombie for each life lost",
        Aim::None,
        4.0,
    ),
    sp(
        "choose up to five {p} worth of modes. you may choose the same mode more than once. {p} — target creature gets +1/+0 and gains deathtouch until end of turn. {p}{p} — until end of turn, target creature gains \"when ~ dies, return it to the battlefield tapped under its owner's control.\" {p}{p}{p} — destroy each non-zombie creature with power 3 or less",
        "special: five pawprints of hela's modes",
        Aim::None,
        4.0,
    ),
    sp("you may transform ~", "special: may transform", Aim::None, 1.0),
    sp(
        "exile cards from the top of your library until you exile a nonland card. you may play those cards this turn",
        "special: play all down to a nonland card",
        Aim::None,
        1.6,
    ),
];

/// See `special::STATICS`.
pub const STATICS: &[&str] = &[
    "~ costs {x} less to cast, where x is your devotion to blue",
    "~ costs {1} less to cast for each permanent card in your graveyard",
];

/// See `later::LATERS`.
pub const LATERS: &[&str] = &["put that exiled land onto the battlefield tapped"];

/// See `later::CONDS`.
pub const CONDS: &[&str] = &[
    "eight or more permanent cards in your graveyard",
    "you've sacrificed two or more permanents this turn",
];

/// See `restate::STEPS`.
pub const STEPS: &[(&str, &str)] = &[];

/// Triggers the reader takes for something else: how the line starts, and what it is.
pub fn trigger_of(t: &str) -> Option<Trig> {
    let any = Filter::default();
    if t.starts_with("whenever a player loses life during your turn, ") {
        return Some(Trig::Event(Ev::LoseLife, any));
    }
    None
}

/// A line said in words the reader knows.
pub fn reworded(line: String) -> String {
    if let Some(rest) = line.strip_suffix(" tap her.") {
        return format!("{rest} tap ~.");
    }
    line
}

/// Modes that cost pawprints are one ability: on one line.
pub fn joined(text: String) -> String {
    if text.contains("{p} worth of modes") { text.replace("\n{p}", " {p}") } else { text }
}

/// "{T}, Sacrifice ~: Add three mana of any one color": the ability that does.
pub fn lotus_of(abilities: &[SimAbility]) -> Option<u8> {
    abilities
        .iter()
        .position(|a| {
            matches!(&a.trig, Trig::Activated { mana: 0, tap: true, sac_self, extra, .. } if *sac_self || extra.exile_self)
                && a.text.contains("~: add three mana of any one color")
        })
        .map(|k| k as u8)
}

/// "Do this only once each turn": declining it doesn't use it up, so the effect itself counts
/// (`Game::mbc_once`).
pub fn asks_once(a: &SimAbility) -> bool {
    a.text.contains("do this only once each turn")
        && matches!(&a.effects[..], [crate::abilities::Effect::Rule(l)] if super::special::is(l))
}

/// What these cards keep over a turn or the game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mbc {
    /// Permanents each player sacrificed this turn.
    pub sacrificed: [u16; 8],
    /// Abilities done "only once each turn" (`Game::mbc_once`), this turn.
    pub done: Vec<(u32, &'static str)>,
    /// The cards discarded together last, and which effect did it (`GameExtra::effect_serial`).
    pub discarded: (u32, Vec<CardRef>),
}

impl<'a> Game<'a> {
    pub(crate) fn mbc_cleanup(&mut self) {
        self.ext.mbc.sacrificed = [0; 8];
        self.ext.mbc.done.clear();
    }

    /// Player `p` discarded card `c`: it is in their graveyard now.
    pub(crate) fn mbc_discarded(&mut self, p: usize, c: u16) {
        if !self.ext.later.on {
            return;
        }
        let now = self.ext.effect_serial;
        if self.ext.mbc.discarded.0 != now {
            self.ext.mbc.discarded = (now, Vec::new());
        }
        self.ext.mbc.discarded.1.push((p as u8, c));
    }

    pub(crate) fn mbc_cond(&self, what: &str, p: usize, _src: Option<usize>) -> bool {
        match what {
            "eight or more permanent cards in your graveyard" => self.permanent_cards(p) >= 8,
            "you've sacrificed two or more permanents this turn" => self.ext.mbc.sacrificed[p % 8] >= 2,
            _ => false,
        }
    }

    /// Counts asked for by `Game::count_of`.
    pub(crate) fn mbc_count(&self, me: usize, _src: Option<u32>, p: &str) -> Option<i32> {
        Some(match p {
            "devotion to blue" => self.devotion(me, 1 << 1) as i32,
            "permanent card in your graveyard" => self.permanent_cards(me) as i32,
            _ => return None,
        })
    }

    /// Mana symbols of these colours among the mana costs of what player `p` controls.
    pub(crate) fn devotion(&self, p: usize, colors: u8) -> u32 {
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p)
            .filter_map(|x| x.card)
            .map(|r| {
                let m = &self.card(r).cost;
                let own: u32 = (0..5).filter(|k| colors >> k & 1 == 1).map(|k| m.pips[k] as u32).sum();
                own + m.hybrid.iter().filter(|h| **h & colors != 0).count() as u32
            })
            .sum()
    }

    /// Does making its mana use permanent `i` up, and where does it go?
    pub(crate) fn spent_for_mana(&self, i: usize) -> Option<Zone> {
        let x = &self.perms[i];
        if matches!(x.tok, Tok::Treasure | Tok::Lotus) {
            return Some(Zone::Graveyard);
        }
        let c = self.card(x.card?);
        match &c.abilities[c.lotus? as usize].trig {
            Trig::Activated { extra, .. } if extra.exile_self => Some(Zone::Exile),
            _ => Some(Zone::Graveyard),
        }
    }

    /// Permanent cards in player `p`'s graveyard.
    pub(crate) fn permanent_cards(&self, p: usize) -> usize {
        let pl = &self.players[p];
        pl.graveyard.iter().filter(|&&c| pl.cards[c as usize].is_permanent()).count()
    }

    /// "Do this only once each turn": the first time this turn permanent `ctx.src` does it.
    fn mbc_once(&mut self, ctx: &Ctx, what: &'static str) {
        self.ext.mbc.done.extend(ctx.src.map(|id| (id, what)));
    }

    fn mbc_done(&self, ctx: &Ctx, what: &str) -> bool {
        self.ext.mbc.done.iter().any(|d| Some(d.0) == ctx.src && d.1 == what)
    }

    /// Does permanent `src`'s ability `a` trigger on this event? (What its filter can't say.)
    pub(crate) fn mbc_event(&self, ev: Ev, _p: usize, src: &Perm, a: &SimAbility, _subject: Option<&Perm>) -> bool {
        // Goramou: a land, and once for the cards discarded together.
        if ev == Ev::Discard && a.text.contains("discard one or more land cards") {
            let me = src.ctrl as usize;
            let land = self.players[me].graveyard.last().is_some_and(|&c| self.card((me as u8, c)).is(T_LAND));
            let waits = self.pending.iter().any(|q| q.source == Some(src.id) && self.pending_ability(q).is_some_and(|x| x.text.contains("discard one or more land cards")));
            return land && !waits;
        }
        true
    }

    /// May the card in a graveyard be the target of the special effect `label`?
    pub(crate) fn mbc_card_ok(&self, _me: usize, _label: &str, _o: usize, _c: &SimCard) -> bool {
        false
    }

    /// `n` creature tokens for player `me` at the same time.
    fn creatures(&mut self, me: usize, n: i32, (p, t): (i32, i32), kw: u32, subs: &[&str], colors: u8, tapped: bool) -> Vec<u32> {
        let n = self.tokens_made(me, n, true);
        let instead = self.tokens_become(me, false, true);
        let mut made = Vec::new();
        for _ in 0..n {
            let (p, t, kw, subs, colors) = instead
                .clone()
                .unwrap_or_else(|| (p, t, kw, subs.iter().map(|s| s.to_string()).collect(), colors));
            let Some(i) = self.make_token(me, p, t, kw, subs) else { break };
            self.perms[i].colors = colors;
            self.perms[i].tapped = tapped;
            made.push(self.perms[i].id);
        }
        self.after_enter_together(&made);
        made
    }

    /// A token copy of card `r` for player `me`, changed by `but` before it enters; its own
    /// enters abilities trigger.
    fn token_of(&mut self, me: usize, r: CardRef, but: impl FnOnce(&mut Perm)) -> Option<u32> {
        let c = self.card(r);
        let i = self.new_token(me, me, Some(r), Tok::Other)?;
        but(&mut self.perms[i]);
        let id = self.perms[i].id;
        self.after_enter(i);
        for (k, a) in c.abilities.iter().enumerate() {
            if matches!(a.trig, Trig::Enters) {
                let mut q = self.pending_of(me, r, k as u16);
                q.source = Some(id);
                self.pending.push(q);
            }
        }
        Some(id)
    }

    /// Ability `k` of card `r`, player `me`'s, about to go on the stack.
    fn pending_of(&self, me: usize, r: CardRef, k: u16) -> Pending {
        Pending {
            ctrl: me as u8,
            source: None,
            card: r,
            back: false,
            ability: k,
            snapshot: None,
            subject: None,
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: None,
            cast: false,
            that_player: None,
            reflexive: false,
        }
    }

    /// Player `me` searches their library for up to `n` cards `ok` allows, puts them into
    /// their hand and shuffles.
    fn search_for(&mut self, me: usize, n: usize, prompt: &str, ok: &dyn Fn(&SimCard) -> bool) {
        for _ in 0..n {
            let pl = &self.players[me];
            let cands: Vec<usize> = (0..pl.library.len()).filter(|&k| ok(&pl.cards[pl.library[k] as usize])).collect();
            let v = |k: usize| ai::card_worth(self, me, &pl.cards[pl.library[k] as usize]);
            let best = cands.iter().copied().max_by(|&a, &b| v(a).total_cmp(&v(b)));
            let Some(k) = self.pick_library(me, cands, prompt, best) else { break };
            let c = self.players[me].library.remove(k);
            self.players[me].hand.push(c);
        }
        self.shuffle_library(me);
    }

    /// What player `p` controls that `ok` allows.
    fn mine(&self, p: usize, ok: impl Fn(&Perm) -> bool) -> Vec<usize> {
        (0..self.perms.len()).filter(|&i| self.perms[i].ctrl as usize == p && ok(&self.perms[i])).collect()
    }

    fn worth(&self, i: usize) -> f32 {
        ai::perm_value(self, i)
    }

    /// The one of `cands` worth most.
    fn best_of(&self, cands: &[usize]) -> Option<usize> {
        cands.iter().copied().max_by(|&a, &b| self.worth(a).total_cmp(&self.worth(b)))
    }

    /// See `Game::special`.
    pub(crate) fn special_mbc(&mut self, ctx: &Ctx, label: &str) {
        let me = ctx.ctrl;
        let src = self.src_idx(ctx);
        match label {
            // Calmwater Mentor.
            "special: two small creature cards" => {
                self.search_for(me, 2, "Search for a creature card with power 2 or less", &|c| c.is(T_CREATURE) && c.power <= 2);
            }
            // Salinae, the Ocean Mother: the copy resolves first, as a token (CR 707.10f).
            "special: a fish copy of the spell" => {
                let Some((r, false)) = self.casting else { return };
                self.token_of(me, r, |x| {
                    x.types |= T_CREATURE;
                    x.base_p = 1;
                    x.base_t = 1;
                    x.p = 1;
                    x.t = 1;
                    if !x.subtypes.iter().any(|s| s == "fish") {
                        x.subtypes.push("fish".into());
                    }
                });
            }
            // Goramou the Coral-Taken: one of the lands just discarded, still there.
            "special: a discarded land for later" => {
                let pl = &self.players[me];
                let gone = &self.ext.mbc.discarded.1;
                let lands: Vec<usize> = (0..pl.graveyard.len())
                    .filter(|&k| gone.contains(&(me as u8, pl.graveyard[k])))
                    .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(T_LAND))
                    .collect();
                let best = lands.iter().copied().max_by(|&a, &b| {
                    let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                    v(a).total_cmp(&v(b))
                });
                if let Some(k) = self.h_card(me, me, super::human::Pile::Graveyard, &lands, "Exile which land card, to put it onto the battlefield at the end step?", best, true) {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].exile.push(c);
                    self.emit(Ev::LeavesGraveyard, me, None);
                    self.watch(ctx, On::EndStep, vec![c as u32], "put that exiled land onto the battlefield tapped", false);
                }
            }
            // The Darkhold.
            "special: sin counters, cards and life" => {
                if let Some(i) = src {
                    self.add_other_counters(i, 1);
                }
                let n = self.src_perm_counters(ctx);
                self.draw(me, n);
                self.lose_life(me, self.players[me].hand.len() as i32);
            }
            "special: everyone at the lowest life total" => {
                let alive: Vec<usize> = (0..self.players.len()).filter(|&o| self.players[o].alive).collect();
                let low = alive.iter().map(|&o| self.players[o].life).min().unwrap_or(0);
                for o in alive {
                    self.lose_life(o, self.players[o].life - low);
                }
            }
            // Hela, Mistress of Darkness. (A bot waits for more than 1 before its combat.)
            "special: a zombie for each life lost" => {
                let n = ctx.x.unwrap_or(0).max(0);
                if n == 0 || self.mbc_done(ctx, "zombies") {
                    return;
                }
                let more = self.ext.step == super::priority::Step::Main1
                    && !self.mine(me, |x| x.is_creature() && !x.tapped && !x.sick && x.p > 1).is_empty();
                if self.h_yes(me, &format!("Create {n} tapped 2/2 Zombies? (Only once this turn.)"), n > 1 || !more) {
                    self.mbc_once(ctx, "zombies");
                    self.creatures(me, n, (2, 2), 0, &["zombie"], 1 << 2, true);
                }
            }
            "special: five pawprints of hela's modes" => self.helas_arcanum(ctx),
            // Magik, Illyana Rasputin.
            "special: may transform" => {
                if let Some(i) = src {
                    if self.h_yes(me, "Transform it?", true) {
                        self.transform(i);
                    }
                }
            }
            "special: play all down to a nonland card" => {
                let until = self.play_until(me, false, false);
                while let Some(c) = self.players[me].library.pop() {
                    self.may_play_exiled(me, (me as u8, c), until);
                    if !self.players[me].cards[c as usize].is(T_LAND) {
                        break;
                    }
                }
            }
            _ => debug_assert!(false, "no code for {label}"),
        }
    }

    /// The counters (not +1/+1) on the source, as it is or last was.
    fn src_perm_counters(&self, ctx: &Ctx) -> u32 {
        let now = self.src_idx(ctx).map(|i| self.perms[i].other_counters);
        now.or(ctx.snap.as_ref().map(|x| x.other_counters)).unwrap_or(0).max(0) as u32
    }

    /// See `Game::resolve_later`.
    pub(crate) fn mbc_later(&mut self, ctx: &Ctx, what: &str) {
        let me = ctx.ctrl;
        match what {
            "put that exiled land onto the battlefield tapped" => {
                let Some(c) = ctx.subject.map(|c| c as u16) else { return };
                if self.players[me].exile.contains(&c) {
                    if let Some(i) = self.return_from_exile(me, c, me) {
                        self.perms[i].tapped = true;
                    }
                }
            }
            _ => debug_assert!(false, "no code for {what}"),
        }
    }

    /// Hela's Arcanum: its modes, up to five pawprints of them, and what they target are
    /// chosen as it resolves, and done in the printed order.
    fn helas_arcanum(&mut self, ctx: &Ctx) {
        let me = ctx.ctrl;
        let dies = |x: &Perm| x.is_creature() && x.p <= 3 && !x.subtypes.iter().any(|s| s == "zombie");
        let sum = |g: &Self, f: &dyn Fn(&Perm) -> bool| -> f32 {
            (0..g.perms.len()).filter(|&i| f(&g.perms[i])).map(|i| g.worth(i)).sum()
        };
        let theirs = sum(self, &|x| dies(x) && x.ctrl as usize != me && !x.has(INDESTRUCTIBLE));
        let ours = sum(self, &|x| dies(x) && x.ctrl as usize == me && !x.has(INDESTRUCTIBLE));
        let wipe = theirs > ours;
        // (Three for the wipe and two to bring one of ours back; else our attackers or
        // blockers can't be fought for free.)
        let mut plan: Vec<u8> = if wipe { vec![3, 2] } else { vec![2, 2, 1] };
        if self.is_human(me) {
            plan.clear();
            let mut left = 5u8;
            while left > 0 {
                let modes = ["+1/+0 and deathtouch (1)", "It comes back tapped if it dies (2)", "Destroy each non-Zombie creature with power 3 or less (3)"];
                let most = modes.len().min(left as usize);
                let list = || modes[..most].iter().map(|s| s.to_string()).collect();
                let Some(k) = self.h_choose(me, &format!("Which mode? ({left} pawprints left, or none)"), list, None, true) else { break };
                plan.push(k as u8 + 1);
                left -= k as u8 + 1;
            }
        }
        plan.sort_unstable();
        let t = crate::abilities::target_of("creature", false);
        let mut back: Vec<u32> = Vec::new();
        for m in plan {
            match m {
                1 | 2 => {
                    let all = self.candidates(ctx, &t, false);
                    let own: Vec<usize> = all
                        .iter()
                        .copied()
                        .filter(|&i| self.perms[i].ctrl as usize == me && !back.contains(&self.perms[i].id))
                        .filter(|&i| m == 1 || !self.perms[i].is_token())
                        .filter(|&i| m == 1 || !wipe || dies(&self.perms[i]))
                        .collect();
                    let bot = self.best_of(&own);
                    let mut cands = all;
                    let more = self.other_legal_targets(ctx, &t, &cands);
                    cands.extend(more);
                    let prompt = if m == 1 { "+1/+0 and deathtouch: which creature?" } else { "Which creature comes back if it dies?" };
                    let Some(i) = self.h_pick(me, &cands, prompt, bot, false) else { continue };
                    let id = self.perms[i].id;
                    if m == 1 {
                        let ts = self.stamp();
                        self.perms[i].temp_p = stat_add(self.perms[i].temp_p, 1);
                        self.perms[i].grant_eot(DEATHTOUCH, ts);
                        self.recalc();
                    } else {
                        back.push(id);
                        self.perms[i].returns_on_death |= RETURNS;
                    }
                    self.emit_targeted(id);
                }
                _ => {
                    let ids: Vec<u32> = self.perms.iter().filter(|x| dies(x)).map(|x| x.id).collect();
                    self.destroy_all(&ids);
                }
            }
        }
    }
}
