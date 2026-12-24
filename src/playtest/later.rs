//! What the cards of `special` leave behind for later: "when it dies this turn, ...",
//! "whenever a creature you control enters this turn, ...", "at the beginning of the next end
//! step, ...", and what they count over a turn or the game. Nothing here is touched in a
//! game without such a card (`Later::on`).

use super::compile::*;
use super::resolve::Ctx;
use super::state::*;

/// The event a delayed trigger waits for (CR 603.7).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum On {
    /// One of the watched permanents dies.
    Dies,
    /// One of them deals combat damage to a player; the effect knows how much.
    HitsPlayer,
    /// A creature enters under the watcher's control.
    CreatureEnters,
    /// The next beginning of combat.
    Combat,
    /// The beginning of the next end step.
    EndStep,
    /// ... of the watcher's own next end step.
    YourEndStep,
}

/// A delayed triggered ability: whose, what it watches and what it does.
#[derive(Debug, Clone, PartialEq)]
pub struct Watch {
    pub ctrl: u8,
    /// The card that made it.
    pub card: CardRef,
    pub source: Option<u32>,
    pub on: On,
    /// The permanents (or cards, `card_subject`) it is about.
    pub who: Vec<u32>,
    /// What happens: its place in `LATERS`.
    pub does: u16,
    /// Only this turn (`GameExtra::turn_no`): gone at its cleanup step.
    pub this_turn: bool,
}

/// A noncreature spell on the stack, as Brazen Bluff finds it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bluffed {
    pub id: u32,
    pub caster: u8,
    pub card: CardRef,
    pub back: bool,
    /// It can't be countered.
    pub safe: bool,
    /// What became of it: exiled by its controller (true) or countered.
    pub gone: Option<bool>,
}

/// `Pending::ability` of these triggers: this plus the place in `LATERS`.
pub const LATER_BASE: u16 = 0x7000;

/// What a delayed (or reflexive) trigger does, played by `Game::resolve_later`.
pub const LATERS: &[&str] = &[
    "draw a card",
    "return that card at the next end step",
    "return that card with a +1/+1 counter",
    "draw that many cards",
    "a +1/+1 counter and haste",
    "take that creature for the turn",
    "return a land to its owner's hand",
    "sacrifice those lands",
    "a +1/+1 counter on that creature",
    "copy the exiled card",
];

pub fn later_index(what: &str) -> u16 {
    LATERS.iter().chain(super::mbc::LATERS).position(|l| *l == what).expect("in LATERS") as u16
}

/// Conditions asked for by their words (`Cond::Later`, `Game::later_cond`).
pub const CONDS: &[&str] = &[
    "a permanent was returned to your hand from the battlefield this turn",
    "an equipment or spacecraft entered the battlefield under your control this turn",
    "a creature is attacking you",
    "~ is the first spell you've cast this game",
    "you control another creature with a communicator attached to it",
    "~ entered untapped",
    "you control a permanent with a counter on it",
    "you control a whale and haven't begun an extra turn this game",
];

/// Sunburst on a permanent that isn't a creature (CR 702.44a).
pub const SUNBURST: &str =
    "~ enters with a charge counter on it for each color of mana spent to cast it";
/// Species 8472.
pub const NO_ARTIFACTS: &str =
    "~ can't be the target of abilities from artifact sources your opponents control";

/// The place of the condition `t` asks for among `CONDS` and those of `mbc`.
pub fn cond_index(t: &str) -> Option<u8> {
    CONDS.iter().chain(super::mbc::CONDS).position(|c| t.contains(c)).map(|k| k as u8)
}

pub fn cond_words(k: u8) -> &'static str {
    CONDS.iter().chain(super::mbc::CONDS).nth(k as usize).copied().unwrap_or("")
}

/// Nyota Uhura and Kai Winn.
const CHOOSE_NUMBER: &str = "enters, choose a number between 0 and 10";
const CHOOSE_NAME: &str = "enters, choose a nonland card name";
/// The City on the Edge of Forever's first chapter, and its token's ability.
pub const PHASE_OUT: &str = "special: artifacts and creatures phase out";
pub const NO_PHASING_IN: &str = "permanents can't phase in";
/// Dominion Saboteur.
pub(crate) const ENTER_AS_COPY: &str = "you may have ~ enter as a copy of any artifact or creature on the battlefield, except it isn't legendary. if you do, it enters with additional counters on it equal to the same number and kinds of counters the copied permanent has on it";
/// The Holodeck. (The bots bring nothing from outside the game.)
pub(crate) const HOLODECK: &str = "once during each of your turns, you may play a permanent card you own from outside the game or from your graveyard";
/// De-evolve.
pub(crate) const SALAMANDER: &str = "enchanted creature gets -4/-0, can't block, and is a salamander";
/// Storied Veteran's permission to cast it from the graveyard.
pub(crate) const VETERAN: &str =
    "you may cast ~ from your graveyard. if you do, it enters with a finality counter on it";
/// Overflow Submatrix's, for artifact creatures.
pub(crate) const SUBMATRIX: &str = "once during each of your turns, you may cast an artifact creature spell from your graveyard. if you cast a spell this way, that artifact creature enters with a finality counter on it";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Later {
    /// A card of the kind `special` plays, a Spacecraft or a card with beam me up is in some
    /// player's list: the hooks look further.
    pub on: bool,
    pub watches: Vec<Watch>,
    /// Permanents entering together (`Game::enter_all`): kept until all are there.
    pub together: Option<Vec<u32>>,
    /// Cards exiled by a permanent that asks about them later ("the exiled card").
    pub exiled: Vec<(u32, CardRef)>,
    /// "You have no maximum hand size until your next turn": a bit for each player.
    pub any_hand: u8,
    /// Who has begun an extra turn this game.
    pub extra_turn: u8,
    /// How many spells each player has cast this game.
    pub spells: [u16; 8],
    /// Life each player lost this turn.
    pub life_lost: [i32; 8],
    /// Lands put onto the battlefield until an end step (the first one's id, all of them).
    pub lands: Vec<(u32, Vec<u32>)>,
    /// The next card entering does so with an additional +1/+1 counter.
    pub extra_counter: bool,
    /// "Until end of turn, if one or more counters would be put on a permanent you control,
    /// that many plus one of each of those kinds" (Brad Boimler): how many such effects.
    pub extra_kinds: [u8; 8],
    /// Lwaxana Troi and the creature she chose, for as long as she remains tapped.
    pub twice: Vec<(u32, u32)>,
    /// Whose permanents were returned to their hand this turn (a bit for each player).
    pub returned: u8,
    /// Who had an Equipment or Spacecraft enter under their control this turn (Sulu), whether
    /// it is still there or not.
    pub ship_entered: u8,
    /// Attackers that attack a planeswalker, not its controller (Red Alert!).
    pub at_walker: Vec<u32>,
    /// Abilities on the stack targeted by one that counters them (by the source of that one),
    /// and those countered (Subcommander T'Pol).
    pub ability_target: Vec<(u32, u32)>,
    pub countered: Vec<u32>,
    /// Exiled cards with "Exile a card from your hand: Create a copy of this card. You may
    /// cast the copy" (Q, Stacking the Deck), and the one whose copy is being cast.
    pub copied_from_exile: Vec<CardRef>,
    pub cast_copy: Option<CardRef>,
    /// The spell being answered, which Brazen Bluff can target.
    pub bluff: Option<Bluffed>,
    /// This player casts a counterspell from hand for free (Brazen Bluff).
    pub free_counter: Option<u8>,
    /// Permanents that are phased out (CR 702.26), and for each who controlled it then and
    /// the phased-out permanent it was attached to, with which it phases in.
    pub phased: Vec<Perm>,
    pub phased_by: Vec<(u32, u8, Option<u32>)>,
    /// The colours of mana spent on a spell with sunburst, until it enters.
    pub sunburst: Option<(CardRef, i32)>,
    /// Players dealt no damage this turn, and with hexproof (The Needs of the Many).
    pub shielded: u8,
    /// Cards cast from the graveyard with a finality counter waiting for them.
    pub finality_cast: Vec<CardRef>,
    /// Permanents that let a card be cast from the graveyard this turn (Overflow Submatrix).
    pub grave_used: Vec<u32>,
    /// Creatures that "become" another creature type until end of turn, and their own types.
    pub renamed: Vec<(u32, Vec<String>)>,
    /// Charge counters the next permanent enters with (Captain Jean-Luc Picard).
    pub entering_charge: u8,
    /// "As ~ enters, choose a number between 0 and 10" (Nyota Uhura): whose, and which.
    pub number: Vec<(u32, i32)>,
    /// "As ~ enters, choose a nonland card name" (Kai Winn): whose, and a card with it.
    pub name: Vec<(u32, CardRef)>,
    /// Exiled cards whose spells cost {2} more (Zero), and those any mana pays for (Vulcan
    /// Mind-Meld), for as long as they stay exiled.
    pub taxed: Vec<CardRef>,
    pub any_mana: Vec<CardRef>,
    /// Lands that entered untapped this turn ("when ~ enters untapped").
    pub untapped: Vec<u32>,
    /// A creature is being cast to counter a spell as it enters (Wesley Crusher): that is
    /// one of the modes it chooses.
    pub countering: bool,
    /// The next card entering is being assimilated.
    pub assimilating: bool,
    /// Who cast an artifact spell from the top of their library this turn (Zefram Cochrane).
    pub cast_top: u8,
}

fn special_label(a: &SimAbility) -> Option<&str> {
    match &a.effects[..] {
        [crate::abilities::Effect::Rule(l)] => Some(l),
        _ => None,
    }
}

impl<'a> Game<'a> {
    /// Does `special` have work in this game? (Set once, as it starts.)
    pub(crate) fn later_on(&mut self) {
        self.ext.later.on = self.players.iter().any(|p| p.cards.iter().any(|c| c.special || c.station_at > 0 || c.beam.is_some() || c.beam_rule > 0));
        for (n, p) in self.ext.mbc.deck_size.iter_mut().zip(self.players.iter()) {
            *n = (p.library.len() + p.hand.len() + p.command.len()) as u16;
        }
    }

    pub(crate) fn watch(&mut self, ctx: &Ctx, on: On, who: Vec<u32>, what: &str, this_turn: bool) {
        self.ext.later.watches.push(Watch {
            ctrl: ctx.ctrl as u8,
            card: ctx.card_ref.unwrap_or((ctx.ctrl as u8, NO_CARD)),
            source: ctx.src,
            on,
            who,
            does: later_index(what),
            this_turn,
        });
    }

    /// Is this so for player `p` (`CONDS`)? `src`: the permanent that asks.
    #[cold]
    pub(crate) fn later_cond(&self, what: &str, p: usize, src: Option<usize>) -> bool {
        let mine = |x: &&Perm| x.ctrl as usize == p;
        let sub = |x: &Perm, s: &str| x.subtypes.iter().any(|t| t == s);
        match what {
            "a permanent was returned to your hand from the battlefield this turn" => {
                self.ext.later.returned & 1 << (p % 8) != 0
            }
            "an equipment or spacecraft entered the battlefield under your control this turn" => {
                self.ext.later.ship_entered & 1 << (p % 8) != 0
            }
            "a creature is attacking you" => self.ext.attack_def.iter().any(|&(id, d)| {
                d as usize == p
                    && !self.ext.later.at_walker.contains(&id)
                    && self.idx(id).is_some_and(|i| self.perms[i].attacking && self.perms[i].is_creature())
            }),
            "~ is the first spell you've cast this game" => self.ext.later.spells[p % 8] == 1,
            "you control another creature with a communicator attached to it" => {
                let host = src.and_then(|s| self.perms[s].attached);
                self.perms.iter().filter(|x| sub(x, "communicator")).any(|x| {
                    let on = x.attached.filter(|&h| Some(h) != host).and_then(|h| self.idx(h));
                    on.is_some_and(|h| self.perms[h].ctrl as usize == p && self.perms[h].is_creature())
                })
            }
            "you control a permanent with a counter on it" => self.perms.iter().filter(mine).any(|x| x.has_counters()),
            "~ entered untapped" => src.is_some_and(|s| self.ext.later.untapped.contains(&self.perms[s].id)),
            "you control a whale and haven't begun an extra turn this game" => {
                self.ext.later.extra_turn & 1 << (p % 8) == 0 && self.perms.iter().filter(mine).any(|x| sub(x, "whale"))
            }
            _ => self.mbc_cond(what, p, src),
        }
    }

    /// "As ~ enters, you may pay 2 life. If you don't, it enters tapped": a bot pays when the
    /// mana (with this land's, here already) lets it cast a card it holds this turn and it has life to spare.
    pub(crate) fn pays_to_enter_untapped(&mut self, p: usize, c: &SimCard) -> bool {
        if !c.abilities.iter().any(|a| a.text.contains("you may pay 2 life. if you don't, it enters tapped"))
            || self.players[p].life < 2
        {
            return false;
        }
        let mana = self.mana_available(p);
        let pl = &self.players[p];
        let casts = pl.hand.iter().any(|&h| {
            let c = &pl.cards[h as usize];
            !c.is(T_LAND) && c.mv as u32 == mana
        });
        let bot = self.active == p && casts && pl.life > 6;
        let name = &c.name;
        if !self.h_yes(p, &format!("Pay 2 life for {name} to enter untapped?"), bot) {
            return false;
        }
        self.lose_life(p, 2);
        true
    }

    /// "If one or more tokens would be created under your control, that many 3/3 colorless
    /// Illusion artifact creature tokens are created instead" (Holo-Engineer).
    pub(crate) fn tokens_are_illusions(&self, p: usize) -> bool {
        self.ext.later.on
            && self.statics(p, None, "that many 3/3 colorless illusion artifact creature tokens are created instead") > 0
    }

    /// Puts what `w` does on the stack, about `subject`.
    fn fire(&mut self, w: &Watch, subject: Option<u32>, x: Option<i32>) {
        self.pending.push(Pending {
            ctrl: w.ctrl,
            source: w.source,
            card: w.card,
            back: false,
            ability: LATER_BASE + w.does,
            snapshot: None,
            subject,
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x,
            cast: false,
            that_player: None,
            reflexive: false,
        });
    }

    /// A trigger of the ability `ctx` made as it resolves ("when you do, ..."), about
    /// `subject`.
    pub(crate) fn when_you_do(&mut self, ctx: &Ctx, what: &str, subject: Option<u32>) {
        let w = Watch {
            ctrl: ctx.ctrl as u8,
            card: ctx.card_ref.unwrap_or((ctx.ctrl as u8, NO_CARD)),
            source: ctx.src,
            on: On::Dies,
            who: Vec::new(),
            does: later_index(what),
            this_turn: true,
        };
        self.fire(&w, subject, None);
    }

    /// The watches `f` says go off, each about a permanent; those that go off once are done.
    fn go_off(&mut self, mut f: impl FnMut(&Watch) -> Option<Option<u32>>, x: Option<i32>) {
        let all = std::mem::take(&mut self.ext.later.watches);
        for w in all {
            match f(&w) {
                Some(about) => {
                    self.fire(&w, about, x);
                    if matches!(w.on, On::HitsPlayer | On::CreatureEnters) {
                        self.ext.later.watches.push(w);
                    }
                }
                None => self.ext.later.watches.push(w),
            }
        }
    }

    /// The abilities on the stack that can be countered: which, whose and what they are.
    fn abilities_on_stack(&self) -> impl Iterator<Item = (u32, usize, &Pending)> {
        self.stack.iter().rev().filter_map(|it| match &it.kind {
            StackKind::Ability(q)
                if !self
                    .pending_ability(q)
                    .is_some_and(|a| a.trig == Trig::Spell) =>
            {
                Some((it.id, q.ctrl as usize, q))
            }
            _ => None,
        })
    }

    /// Is there an activated or triggered ability on the stack to counter? (For a bot, one of
    /// an opponent's.)
    pub(crate) fn ability_to_counter(&self, me: usize) -> bool {
        self.abilities_on_stack()
            .any(|(_, p, _)| p != me || self.is_human(me))
    }

    /// Targets the ability `src`'s counters. (A bot: an opponent's, the next to resolve.)
    pub(crate) fn target_ability(&mut self, me: usize, src: u32) {
        let all: Vec<(u32, usize, String)> = self
            .abilities_on_stack()
            .map(|(id, p, q)| {
                let what = self
                    .pending_ability(q)
                    .map_or(String::new(), |a| a.text.to_string());
                let name = if q.card.1 == NO_CARD {
                    "a token".into()
                } else {
                    self.card(q.card).name.clone()
                };
                (id, p, format!("P{p}'s {name}: {what}"))
            })
            .collect();
        let bot = all.iter().position(|a| a.1 != me);
        let names = || all.iter().map(|a| a.2.clone()).collect();
        if let Some(k) = self.h_choose(me, "Counter which ability?", names, bot, false) {
            self.note(|| format!("    it targets {}", all[k].2));
            self.ext.later.ability_target.push((src, all[k].0));
        }
    }

    /// A spell with sunburst is being paid: `cost` with as many of its generic symbols as
    /// its caster wants turned into different colours, noted for when it enters. (A bot wants
    /// as many as destroy the most, of what it can pay.)
    pub(crate) fn sunburst_cost(&mut self, p: usize, r: CardRef, cost: Mana, why: Purpose) -> Mana {
        let own = cost.pips.iter().filter(|&&n| n > 0).count();
        let mut ways: Vec<Mana> = Vec::new();
        for mask in 0u8..32 {
            let new = mask.count_ones() as u8;
            let fresh = (0..5).all(|c| mask & (1 << c) == 0 || cost.pips[c] == 0);
            let n = own + new as usize;
            if !fresh || new > cost.generic || ways.len() > n {
                continue;
            }
            let mut m = cost;
            m.generic -= new;
            (0..5)
                .filter(|c| mask & (1 << c) != 0)
                .for_each(|c| m.pips[c] += 1);
            if self.can_pay_for(p, &m, why) && ways.len() + own == n {
                ways.push(m);
            }
        }
        // (`ways[k]` spends `own + k` colours: with k new ones payable, so are fewer.)
        let gain = |n: usize| -> f32 {
            let hit = |x: &&Perm| !x.is(T_LAND) && super::ai::perm_mv(self, x) as usize == n;
            let worth = |x: &Perm| x.mv as f32 + 1.0;
            self.perms
                .iter()
                .filter(hit)
                .map(|x| {
                    if x.ctrl as usize == p {
                        -worth(x)
                    } else {
                        worth(x)
                    }
                })
                .sum()
        };
        let best = (0..ways.len()).max_by(|&a, &b| gain(own + a).total_cmp(&gain(own + b)));
        let names = || (0..ways.len()).map(|k| (own + k).to_string()).collect();
        let k = self
            .h_choose(p, "Spend mana of how many colors?", names, best, false)
            .or(best)
            .unwrap_or(0);
        self.ext.later.sunburst = Some((r, (own + k) as i32));
        ways.get(k).copied().unwrap_or(cost)
    }

    /// Permanent `id` is entering (its counters are part of that: CR 614.1c).
    pub(crate) fn later_entering(&mut self, id: u32) {
        if !self.ext.later.on {
            return;
        }
        let Some(i) = self.idx(id) else { return };
        let me = self.perms[i].ctrl as usize;
        self.mbc_entering(id);
        self.enters_choosing(id, me);
        self.enters_as_copy(id, me);
        let Some(i) = self.idx(id) else { return };
        let mut plus = i32::from(std::mem::take(&mut self.ext.later.extra_counter));
        let creature = self.perms[i].is_creature();
        if self.perms[i].is(T_LAND) && !self.perms[i].tapped {
            self.ext.later.untapped.push(id);
        }
        // "Spacecraft you control enter with two additional charge counters on them" (Zefram
        // Cochrane).
        let given = std::mem::take(&mut self.ext.later.entering_charge) as i32;
        let charge = given + 2 * self.statics(me, None, "spacecraft you control enter with two additional charge counters");
        let burst = self.ext.later.sunburst.take().filter(|b| {
            self.casting.is_some_and(|c| c.0 == b.0) && self.perms[i].card == Some(b.0)
        });
        if let Some((_, n)) = burst {
            let k = self.counters_put_by(me, me, creature, CounterKind::Charge, n);
            self.perms[i].other_counters = stat_add(self.perms[i].other_counters, k);
        }
        if charge > 0 && self.perms[i].subtypes.iter().any(|s| s == "spacecraft") {
            let k = self.counters_put_by(me, me, creature, CounterKind::Charge, charge);
            self.perms[i].other_counters = stat_add(self.perms[i].other_counters, k);
        }
        // "If a creature you control would enter while you control an attacking creature,
        // instead it enters tapped and attacking" (Kira Nerys): it attacks a player of its
        // controller's choice, without being declared (CR 508.4).
        if creature
            && self.in_combat
            && !self.perms[i].attacking
            && self.perms.iter().any(|x| x.attacking && x.ctrl as usize == me)
            && self.statics(me, None, "enter while you control an attacking creature, instead it enters tapped and attacking") > 0
        {
            let foes = self.opponents(me);
            // (The one with the least life who is attacked already, unless a person says.)
            let bot = foes.iter().copied().min_by_key(|&o| self.players[o].life);
            if let Some(d) = self.h_choose_opponent(me, 0, false).or(bot) {
                self.perms[i].tapped = true;
                self.perms[i].attacking = true;
                self.ext.sneaked.push((id, super::combat::Def::Player(d)));
                self.ext.attack_def.push((id, d as u8));
            }
        }
        if creature {
            plus += self.statics(me, Some(id), "other creatures you control enter with an additional +1/+1 counter");
        }
        if creature {
            plus += self.mbc_plus(i);
        }
        if plus > 0 {
            let k = self.counters_put_by(me, me, creature, CounterKind::Plus, plus);
            self.perms[i].counters = stat_add(self.perms[i].counters, k);
            self.perms[i].countered_turn = true;
            let snap = self.perms[i].clone();
            self.ext.counters_by = me as u8;
            self.ext.counters_plus = true;
            self.ext.counters_entering = true;
            self.emit_about(Ev::Counters, me, &snap);
            self.ext.counters_entering = false;
        }
    }

    /// Player `p`'s opponents' nonland cards everyone can see, on the battlefield, in the
    /// graveyard and command zone: what they may cast again, or have more like.
    fn seen_nonlands(&self, p: usize) -> Vec<CardRef> {
        let mut seen = Vec::new();
        for o in self.opponents(p) {
            let pl = &self.players[o];
            seen.extend(self.perms.iter().filter(|x| x.ctrl as usize == o).filter_map(|x| x.card));
            seen.extend(pl.command.iter().map(|c| (o as u8, c.0)));
            seen.extend(pl.graveyard.iter().map(|&c| (o as u8, c)));
        }
        seen.retain(|&r| !self.card(r).is(T_LAND));
        seen
    }

    /// "As ~ enters, choose a number between 0 and 10" (Nyota Uhura) and "choose a nonland
    /// card name" (Kai Winn).
    fn enters_choosing(&mut self, id: u32, p: usize) {
        let Some(r) = self.idx(id).and_then(|i| self.perms[i].card) else { return };
        let says = |s: &str| self.card(r).abilities.iter().any(|a| matches!(a.trig, Trig::Static) && a.text.contains(s));
        let (number, name) = (says(CHOOSE_NUMBER), says(CHOOSE_NAME));
        if number {
            // (The mana value most of the opponents' cards seen so far have; the lower one
            // of two alike, which more is cast for.)
            let mut have = [0; 11];
            for r in self.seen_nonlands(p) {
                if let Some(n) = have.get_mut(self.card(r).mv as usize) {
                    *n += 1;
                }
            }
            let most = have.iter().copied().max().unwrap_or(0);
            let bot = if most == 0 { 2 } else { have.iter().position(|&n| n == most).unwrap_or(2) };
            let all = || (0..=10).map(|n| n.to_string()).collect();
            let n = self.h_choose(p, "Choose a number between 0 and 10", all, Some(bot), false).unwrap_or(bot);
            self.ext.later.number.push((id, n as i32));
        }
        if name {
            // (An opponent's commander in the command zone will be cast; else the best
            // card seen, which may be cast again.)
            let mut seen = self.seen_nonlands(p);
            let mut names_in = std::collections::HashSet::new();
            seen.retain(|&r| names_in.insert(self.card(r).name.clone()));
            let known = seen.len();
            // (A person may choose any name: of the cards in their opponents' decks, the only
            // ones it can matter for.)
            if self.is_human(p) {
                for o in self.opponents(p) {
                    for c in 0..self.players[o].cards.len() as u16 {
                        let r = (o as u8, c);
                        if !self.card(r).is(T_LAND) && names_in.insert(self.card(r).name.clone()) {
                            seen.push(r);
                        }
                    }
                }
                seen[known..].sort_by(|&a, &b| self.card(a).name.cmp(&self.card(b).name));
            }
            let worth = |r: CardRef| {
                let c = self.card(r);
                (self.players[r.0 as usize].command.iter().any(|x| x.0 == r.1), c.value)
            };
            let bot = (0..known).max_by(|&a, &b| {
                let (a, b) = (worth(seen[a]), worth(seen[b]));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            });
            let names = || seen.iter().map(|&r| self.card(r).name.clone()).collect::<Vec<_>>();
            let list = names();
            if let Some(k) = self.h_choose(p, "Choose a nonland card name", || list, bot, false) {
                self.ext.later.name.push((id, seen[k]));
            }
        }
    }

    /// "You may have ~ enter as a copy of any artifact or creature on the battlefield, except
    /// it isn't legendary. If you do, it enters with additional counters on it equal to the
    /// same number and kinds of counters the copied permanent has on it" (Dominion Saboteur).
    fn enters_as_copy(&mut self, id: u32, p: usize) {
        let Some(i) = self.idx(id) else { return };
        let says = |a: &SimAbility| matches!(a.trig, Trig::Static) && a.text.contains(ENTER_AS_COPY);
        if !self.perms[i].card.is_some_and(|r| self.card(r).abilities.iter().any(says)) {
            return;
        }
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&k| k != i)
            .filter(|&k| self.perms[k].is(T_ARTIFACT) || self.perms[k].is_creature())
            .collect();
        let bot = cands
            .iter()
            .copied()
            .max_by(|&a, &b| super::ai::perm_value(self, a).total_cmp(&super::ai::perm_value(self, b)))
            .filter(|&k| super::ai::perm_value(self, k) > super::ai::perm_value(self, i));
        let Some(k) = self.h_pick(p, &cands, "Enter as a copy of which permanent? (or none)", bot, true) else {
            return;
        };
        let of = self.perms[k].clone();
        match of.card {
            Some(model) => self.become_copy(i, model, of.transformed, CopyEnds::Never, false),
            None => self.become_item_copy(i, &of, CopyEnds::Never),
        }
        // (A planeswalker, a creature for the turn: its own loyalty, and what that one has.)
        if self.perms[i].is(T_PLANESWALKER) {
            let own = of.card.map_or(0, |r| self.card(r).loyalty as i32);
            let n = own + of.loyalty.max(0) as i32;
            self.perms[i].loyalty = stat(self.counters_put_by(p, p, false, CounterKind::Other, n));
        }
        let creature = self.perms[i].is_creature();
        let plus = self.counters_put_by(p, p, creature, CounterKind::Plus, of.counters.max(0) as i32);
        let other = self.counters_put_by(p, p, creature, CounterKind::Other, of.other_counters.max(0) as i32);
        let x = &mut self.perms[i];
        x.types &= !T_LEGENDARY;
        x.counters = stat_add(x.counters, plus + of.counters.min(0) as i32);
        x.other_counters = stat_add(x.other_counters, other);
        x.shield = x.shield.saturating_add(of.shield);
        x.stun = x.stun.saturating_add(of.stun);
        x.finality |= of.finality;
        x.hone = stat_add(x.hone, of.hone as i32);
        x.kw |= of.kw_counters;
        x.kw_counters |= of.kw_counters;
        self.recalc();
    }

    /// A card exiled this way costs {2} more (Zero), or any mana pays for it (Vulcan
    /// Mind-Meld): the cost of casting `r` from exile.
    pub(crate) fn exile_cost(&self, r: CardRef, mut cost: Mana) -> Mana {
        if self.ext.later.any_mana.contains(&r) {
            let x = cost.x;
            cost = Mana::generic(cost.total());
            cost.x = x;
        }
        if self.ext.later.taxed.contains(&r) {
            cost = super::add_mana(cost, &Mana::generic(2));
        }
        cost
    }

    /// Can player `p` activate the ability of the exiled card in place `k` of
    /// `Later::copied_from_exile`?
    pub(crate) fn can_copy_exiled(&self, p: usize, k: usize) -> bool {
        let Some(&(o, c)) = self.ext.later.copied_from_exile.get(k) else { return false };
        o as usize == p
            && self.active == p
            && !self.players[p].hand.is_empty()
            && self.players[p].exile.contains(&c)
            && !self.name_shut(&self.players[p].cards[c as usize].name)
            && !self.combat_lock()
    }

    /// "Exile a card from your hand: Create a copy of this card. You may cast the copy."
    pub(crate) fn copy_exiled(&mut self, p: usize, k: usize) -> bool {
        if !self.can_copy_exiled(p, k) {
            return false;
        }
        let r = self.ext.later.copied_from_exile[k];
        let hand: Vec<usize> = (0..self.players[p].hand.len()).collect();
        let worst = super::ai::exile_fodder(self, p);
        let pick = self.h_card(p, p, super::human::Pile::Hand, &hand, "Exile which card from your hand?", worst.or(Some(0)), false);
        let Some(h) = pick else { return false };
        let c = self.players[p].hand.remove(h);
        self.players[p].exile.push(c);
        if self.log.is_some() {
            let pl = &self.players[p];
            let (name, cost) = (pl.cards[r.1 as usize].name.clone(), pl.cards[c as usize].name.clone());
            self.note(|| format!("P{p} exiles {cost}: a copy of {name}"));
        }
        self.named_source(p, Some(r), false);
        self.pending.push(Pending {
            ctrl: p as u8,
            source: None,
            card: r,
            back: false,
            ability: LATER_BASE + later_index("copy the exiled card"),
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
        });
        self.run_pending();
        self.sba();
        true
    }

    /// Player `p` may cast a copy of card `r`, for its cost, whatever the time (CR 707.12).
    fn cast_copy_of(&mut self, p: usize, r: CardRef) {
        self.players[p].playable.push(Playable {
            card: r,
            until: (self.round, p as u8),
            own_turn: false,
            pay_life: false,
            needs_type: None,
            free: false,
            needs_src: None,
        });
        let k = self.players[p].playable.len() - 1;
        self.ext.later.cast_copy = Some(r);
        // (Cast as the ability resolves, not with priority.)
        self.ext.resolving_depth += 1;
        if self.is_human(p) {
            self.human_cast_copy(p, k);
        } else {
            super::ai::cast_the_copy(self, p, k);
        }
        self.ext.resolving_depth -= 1;
        // (Not cast: the copy is gone, and so is the leave to cast it.)
        if self.ext.later.cast_copy.take().is_some() && self.players[p].playable.get(k).is_some_and(|x| x.card == r) {
            self.players[p].playable.remove(k);
        }
    }

    /// Its opponents may answer the spell `s` with Brazen Bluff. True if it is gone.
    pub(crate) fn bluff(&mut self, s: Bluffed, types: u16) -> bool {
        if types & T_CREATURE != 0 || self.ext.split_second {
            return false;
        }
        let is_bluff = |c: &SimCard| c.abilities.iter().any(|a| special_label(a) == Some(super::special::BLUFF));
        for o in self.opponents(s.caster as usize) {
            let outer = self.ext.later.bluff.replace(s);
            let pl = &self.players[o];
            let found = (0..pl.hand.len()).find(|&h| {
                is_bluff(&pl.cards[pl.hand[h] as usize]) && self.can_cast(o, super::Src::Hand(h), Default::default())
            });
            let cast = found.is_some_and(|h| {
                let bot = super::ai::would_bluff(self, o, &s);
                let prompt = format!("P{} casts {}. Cast Brazen Bluff?", s.caster, self.face_name(s.card, s.back));
                self.h_yes(o, &prompt, bot) && self.cast(o, super::Src::Hand(h), Default::default())
            });
            let gone = std::mem::replace(&mut self.ext.later.bluff, outer).and_then(|b| b.gone);
            if let (true, Some(exiled)) = (cast, gone) {
                self.bluffed_away(s.id, exiled);
                return true;
            }
        }
        false
    }

    fn face_name(&self, r: CardRef, back: bool) -> &'a str {
        let c = self.card(r);
        c.back.as_ref().filter(|_| back).map_or(&c.name, |b| &b.name)
    }

    /// Brazen Bluff resolves for `me`.
    pub(crate) fn resolve_bluff(&mut self, me: usize) {
        let Some(s) = self.ext.later.bluff.filter(|b| self.stack.iter().any(|x| x.id == b.id)) else {
            return;
        };
        let q = s.caster as usize;
        let prompt = format!(
            "Exile {}? If you don't, P{me} may cast a noncreature spell from their hand for free",
            self.face_name(s.card, s.back)
        );
        let bot = super::ai::yields_to_bluff(self, me, &s);
        if self.h_yes(q, &prompt, bot) {
            self.ext.later.bluff = Some(Bluffed { gone: Some(true), ..s });
            return;
        }
        // (A counterspell is one of the spells they may cast, at the same spell say.)
        if !s.safe {
            let outer = self.ext.later.free_counter.replace(me as u8);
            let countered = super::ai::respond_to_spell(self, q, s.card, s.back);
            self.ext.later.free_counter = outer;
            if countered {
                self.ext.later.bluff = Some(Bluffed { gone: Some(false), ..s });
                return;
            }
        }
        let bot = super::ai::free_noncreature(self, me);
        let pl = &self.players[me];
        let free = super::CastOpts { free: true, ..Default::default() };
        let cands: Vec<usize> = (0..pl.hand.len())
            .filter(|&h| {
                let c = &pl.cards[pl.hand[h] as usize];
                !c.is(T_LAND | T_CREATURE)
                    && !super::ai::is_counter(c)
                    && self.can_cast(me, super::Src::Hand(h), free)
                    && self.free_cast_legal(me, (me as u8, pl.hand[h]))
            })
            .collect();
        let pick = if self.is_human(me) {
            self.h_hand_card(me, &cands, "Cast which card without paying its mana cost? (or none)", bot)
        } else {
            bot
        };
        if let Some(h) = pick {
            self.cast(me, super::Src::Hand(h), free);
        }
    }

    /// Permanents `ids` phase out, and what is attached to them with them (CR 702.26): they
    /// are as if they didn't exist, but haven't left the battlefield.
    pub(crate) fn phase_out(&mut self, mut ids: Vec<u32>) {
        loop {
            let more: Vec<u32> = self
                .perms
                .iter()
                .filter(|x| !ids.contains(&x.id) && x.attached.is_some_and(|h| ids.contains(&h)))
                .map(|x| x.id)
                .collect();
            if more.is_empty() {
                break;
            }
            ids.extend(more);
        }
        if ids.is_empty() {
            return;
        }
        for x in self.perms.iter().filter(|x| ids.contains(&x.id)) {
            let host = x.attached.filter(|h| ids.contains(h));
            self.ext.later.phased_by.push((x.id, x.ctrl, host));
        }
        // What lasted "for as long as" one of them was there ends (CR 702.26f), but not what
        // an Aura does to what it went with.
        let alone: Vec<u32> =
            self.ext.later.phased_by.iter().filter(|e| ids.contains(&e.0) && e.2.is_none()).map(|e| e.0).collect();
        for id in alone {
            self.end_copies(|e| e == CopyEnds::WhileOn(id));
            self.end_while_src(id);
            self.end_control(|f| f.ends == ControlEnds::WhileOn(id));
        }
        let mut out: Vec<Perm> = Vec::new();
        for id in &ids {
            if let Some(i) = self.idx(*id) {
                let mut x = self.perms.remove(i);
                // (Out of combat: CR 506.4.)
                (x.attacking, x.blocking) = (false, false);
                out.push(x);
            }
        }
        self.ext.attack_def.retain(|e| !ids.contains(&e.0));
        if self.log.is_some() {
            let names: Vec<String> = out.iter().map(|x| self.perm_desc(x)).collect();
            self.note(|| format!("  phased out: {}", names.join(", ")));
        }
        self.ext.later.phased.extend(out);
        self.recalc_state.forget();
        self.recalc();
    }

    /// Player `a`'s untap step begins: what phased out under their control phases in, unless
    /// something says it can't.
    pub(crate) fn phase_in(&mut self, a: usize) {
        let stop = |x: &Perm| self.abilities_of(x).iter().any(|b| matches!(b.trig, Trig::Static) && b.text.contains(NO_PHASING_IN));
        if self.perms.iter().any(stop) {
            return;
        }
        let list = std::mem::take(&mut self.ext.later.phased_by);
        // (Attached to something phased out: when that phases in.)
        let whose = |mut id: u32| {
            for _ in 0..list.len() {
                match list.iter().find(|e| e.0 == id) {
                    Some(&(_, _, Some(host))) => id = host,
                    Some(&(_, by, None)) => return by as usize == a,
                    None => return false,
                }
            }
            false
        };
        let (now, rest): (Vec<Perm>, Vec<Perm>) =
            std::mem::take(&mut self.ext.later.phased).into_iter().partition(|x| whose(x.id));
        self.ext.later.phased = rest;
        self.ext.later.phased_by = list.iter().copied().filter(|e| !whose(e.0)).collect();
        for x in now {
            if self.log.is_some() {
                let d = self.perm_desc(&x);
                self.note(|| format!("  phases in: {d}"));
            }
            self.perms.push(x);
        }
        self.recalc_state.forget();
        self.recalc();
    }

    /// The phased-out permanents are on the battlefield for a moment, for what ends with the
    /// turn to end for them too; `phased_part` takes them off again. How many they are.
    pub(crate) fn phased_join(&mut self) -> usize {
        if self.ext.later.phased.is_empty() {
            return 0;
        }
        let out = std::mem::take(&mut self.ext.later.phased);
        let n = out.len();
        self.perms.extend(out);
        n
    }

    pub(crate) fn phased_part(&mut self, n: usize) {
        if n > 0 {
            let k = self.perms.len() - n;
            self.ext.later.phased = self.perms.split_off(k);
            self.recalc_state.forget();
            self.recalc();
        }
    }

    /// Player `p` has left the game: so have the phased-out permanents they own. Those of
    /// others phase in when that player's turn would have come (CR 702.26n): with the next
    /// player's.
    pub(crate) fn phased_player_left(&mut self, p: usize) {
        self.ext.later.phased.retain(|x| x.owner as usize != p);
        let n = self.phased_join();
        self.end_control(|f| f.ctrl as usize == p);
        self.phased_part(n);
        let left: Vec<u32> = self.ext.later.phased.iter().map(|x| x.id).collect();
        let next = self.opponents(p).first().copied();
        self.ext.later.phased_by.retain_mut(|e| {
            if let (true, Some(o)) = (e.1 as usize == p, next) {
                e.1 = o as u8;
            }
            if e.2.is_some_and(|h| !left.contains(&h)) {
                e.2 = None;
            }
            left.contains(&e.0)
        });
    }

    /// Player `p` activates an ability of the source `card` (its back face if `back`): its
    /// opponents' "or activates an ability of a source with the chosen name" (Kai Winn).
    pub(crate) fn named_source(&mut self, p: usize, card: Option<CardRef>, back: bool) {
        if self.ext.later.name.is_empty() {
            return;
        }
        let Some(r) = card else { return };
        let c = self.card(r);
        let name = c.back.as_ref().filter(|_| back).map_or(&c.name, |b| &b.name);
        let mut add = Vec::new();
        for &(id, chosen) in &self.ext.later.name {
            let Some(x) = self.perms.iter().find(|x| x.id == id && x.ctrl as usize != p) else { continue };
            if self.card(chosen).name != *name {
                continue;
            }
            let says = |a: &SimAbility| a.text.contains("activates an ability of a source with the chosen name");
            if let (Some(k), Some(own)) = (self.abilities_of(x).iter().position(says), x.card) {
                add.push(Pending {
                    ctrl: x.ctrl,
                    source: Some(id),
                    card: own,
                    back: false,
                    ability: k as u16,
                    snapshot: None,
                    subject: Some(player_subject(p)),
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
        self.pending.extend(add);
    }

    /// Is the spell being cast one permanent `src`'s trigger `text` asks for by its chosen
    /// number or name?
    pub(crate) fn cast_is_chosen(&self, src: u32, text: &str) -> bool {
        let Some((r, back)) = self.casting else { return false };
        let c = self.card(r);
        let half = c.back.as_ref().filter(|_| back);
        if text.contains("mana value equal to the chosen number") {
            let mv = half.map_or(c.mv as i32, |b| b.cost.total() as i32) + self.cur_x.unwrap_or(0).max(0);
            return self.ext.later.number.contains(&(src, mv));
        }
        let name = half.map_or(&c.name, |b| &b.name);
        self.ext.later.name.iter().any(|&(s, r)| s == src && self.card(r).name == *name)
    }

    /// Rules (`R_*`) in the text of permanent `x` that it doesn't have yet: Nog plays lands
    /// from the graveyard only once he is an Officer.
    #[cold]
    pub(crate) fn rules_to_come(&self, x: &Perm) -> u32 {
        let Some(c) = x.card.map(|r| self.card(r)).filter(|c| c.special) else { return 0 };
        let not_yet = c.rules & R_LANDS_FROM_GY != 0
            && c.abilities.iter().any(|a| {
                a.trig == Trig::Static
                    && a.text.starts_with("you may play lands from your graveyard")
                    && matches!(&a.cond, Cond::SourceSubtype(s) if !x.subtypes.contains(s))
            });
        let used = self.ext.later.grave_used.contains(&x.id);
        if not_yet || used { R_LANDS_FROM_GY } else { 0 }
    }

    /// The Holodeck of player `p` that still lets them play a permanent card from their
    /// graveyard this turn.
    pub(crate) fn holodeck(&self, p: usize) -> Option<u32> {
        if !self.ext.later.on || self.active != p {
            return None;
        }
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p && !self.ext.later.grave_used.contains(&x.id))
            .find(|x| self.abilities_of(x).iter().any(|a| matches!(a.trig, Trig::Static) && a.text.contains(HOLODECK)))
            .map(|x| x.id)
    }

    /// Player `p` plays a land from the graveyard: the Holodeck's play, if nothing else
    /// lets them.
    pub(crate) fn land_from_graveyard(&mut self, p: usize) {
        let Some(id) = self.holodeck(p) else { return };
        let mine = |x: &&Perm| x.ctrl as usize == p && self.perm_rules(x) & !self.rules_to_come(x) & R_LANDS_FROM_GY != 0;
        let other = self.perms.iter().filter(mine).any(|x| x.card.is_some_and(|r| !self.card(r).abilities.iter().any(|a| a.text.contains(HOLODECK))));
        if !other {
            self.ext.later.grave_used.push(id);
            self.recalc_state.forget();
        }
    }

    /// How many permanents of player `p` (other than `not`) have the static ability `text`.
    pub(crate) fn statics(&self, p: usize, not: Option<u32>, text: &str) -> i32 {
        if !self.ext.later.on {
            return 0;
        }
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p && Some(x.id) != not)
            .filter(|x| {
                self.abilities_of(x)
                    .iter()
                    .any(|a| matches!(a.trig, Trig::Static) && a.text.contains(text))
            })
            .count() as i32
    }

    /// Cards of player `p`'s list enter under their control at the same time, tapped if
    /// `tapped`: each sees the others (CR 603.6a). (An Aura with nothing to enchant isn't
    /// put there, CR 303.4g: those are returned.)
    pub(crate) fn enter_all(&mut self, p: usize, cards: &[u16], tapped: bool) -> (Vec<u32>, Vec<u16>) {
        let outer = self.ext.later.together.replace(Vec::new());
        let mut left = Vec::new();
        for &c in cards {
            let Some(host) = self.aura_host_on_entering(p, (p as u8, c)) else {
                left.push(c);
                continue;
            };
            if let Some(i) = self.enter_card(p, c, p, false) {
                if tapped && !self.lands_enter_untapped(i) {
                    self.perms[i].tapped = true;
                }
                if let Some(h) = host {
                    self.attach_to(i, h);
                }
            }
        }
        let ids = std::mem::replace(&mut self.ext.later.together, outer).unwrap_or_default();
        self.after_enter_together(&ids);
        (ids, left)
    }

    pub(crate) fn later_died(&mut self, x: &Perm) {
        if self.ext.later.watches.is_empty() {
            return;
        }
        // (The card it became in its owner's graveyard is what "return that card" finds.)
        let id = x.id;
        self.go_off(|w| (w.on == On::Dies && w.who.contains(&id)).then_some(Some(id)), None);
    }

    /// Creature `id` dealt `n` combat damage to a player.
    pub(crate) fn later_hit(&mut self, id: u32, n: i32) {
        if self.ext.later.watches.is_empty() {
            return;
        }
        self.go_off(|w| (w.on == On::HitsPlayer && w.who.contains(&id)).then_some(Some(id)), Some(n));
    }

    /// Permanent `x` entered, whatever it sets off.
    pub(crate) fn later_arrived(&mut self, x: &Perm) {
        if x.is(T_EQUIPMENT) || x.subtypes.iter().any(|s| s == "spacecraft") {
            self.ext.later.ship_entered |= 1 << (x.ctrl % 8);
        }
    }

    pub(crate) fn later_entered(&mut self, x: &Perm) {
        if self.ext.later.on {
            self.mbc_entered(x);
        }
        if self.ext.later.watches.is_empty() || !x.is_creature() {
            return;
        }
        let (id, p) = (x.id, x.ctrl);
        self.go_off(|w| (w.on == On::CreatureEnters && w.ctrl == p).then_some(Some(id)), None);
    }

    pub(crate) fn later_phase(&mut self, a: usize, phase: Phase) {
        if self.ext.later.watches.is_empty() {
            return;
        }
        self.go_off(
            |w| {
                let now = match w.on {
                    On::Combat => phase == Phase::Combat,
                    On::EndStep => phase == Phase::End,
                    On::YourEndStep => phase == Phase::End && w.ctrl as usize == a,
                    _ => false,
                };
                now.then_some(w.who.first().copied())
            },
            None,
        );
    }

    /// The cleanup step: what lasted "this turn" is over.
    pub(crate) fn later_cleanup(&mut self) {
        self.ext.later.watches.retain(|w| !w.this_turn);
        self.ext.later.extra_kinds = [0; 8];
        self.ext.later.cast_top = 0;
        self.ext.later.shielded = 0;
        if !self.ext.later.grave_used.is_empty() {
            self.ext.later.grave_used.clear();
            self.recalc_state.forget();
        }
        for (id, own) in std::mem::take(&mut self.ext.later.renamed).into_iter().rev() {
            if let Some(i) = self.idx(id) {
                self.perms[i].subtypes = own;
            }
        }
        self.ext.later.untapped.clear();
        if !self.ext.later.copied_from_exile.is_empty() {
            let players = &self.players;
            self.ext.later.copied_from_exile.retain(|r| players[r.0 as usize].exile.contains(&r.1));
        }
        self.mbc_cleanup();
    }

    /// All the counters on creatures player `p` controls.
    pub(crate) fn counters_among_creatures(&self, p: usize) -> i32 {
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p && x.is_creature())
            .map(|x| x.stun as i32 + x.other_counters.max(0) as i32 + x.shield as i32 + x.counters.max(0) as i32)
            .sum()
    }

    /// Removes `n` of them as a cost: stun counters first, then those of other kinds, then
    /// +1/+1 counters from the creature that has the most.
    pub(crate) fn remove_among_creatures(&mut self, p: usize, n: i32) {
        for _ in 0..n {
            let mine: Vec<usize> = (0..self.perms.len())
                .filter(|&i| self.perms[i].ctrl as usize == p && self.perms[i].is_creature())
                .collect();
            let find = |f: &dyn Fn(&Perm) -> i32| {
                mine.iter().copied().filter(|&i| f(&self.perms[i]) > 0).max_by_key(|&i| f(&self.perms[i]))
            };
            if let Some(i) = find(&|x| x.stun as i32) {
                self.perms[i].stun -= 1;
            } else if let Some(i) = find(&|x| x.other_counters as i32) {
                self.perms[i].other_counters -= 1;
            } else if let Some(i) = find(&|x| x.counters as i32) {
                self.perms[i].counters -= 1;
            } else if let Some(i) = find(&|x| x.shield as i32) {
                self.perms[i].shield -= 1;
            }
        }
        if n > 0 {
            self.recalc();
        }
    }

    /// Permanent `i` is a Borg artifact creature and has no other creature type.
    pub(crate) fn becomes_borg(&mut self, i: usize) {
        let x = &mut self.perms[i];
        x.types |= T_ARTIFACT | T_CREATURE;
        x.subtypes.retain(|s| super::resolve::OTHER_SUBTYPES.contains(&s.as_str()));
        x.subtypes.push("borg".into());
    }

    /// Can player `p` cast card `c` from their graveyard, to enter with a finality counter
    /// (Storied Veteran's own words; an artifact creature with Overflow Submatrix)? Some:
    /// the permanent that lets them, which can once a turn.
    pub(crate) fn finality_permit(&self, p: usize, c: &SimCard) -> Option<Option<u32>> {
        if !self.ext.later.on || !c.is(T_CREATURE) {
            return None;
        }
        if c.special && c.abilities.iter().any(|a| a.text.contains(VETERAN)) {
            return Some(None);
        }
        if self.active != p || !c.is(T_ARTIFACT) {
            return None;
        }
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p && !self.ext.later.grave_used.contains(&x.id))
            .find(|x| {
                self.abilities_of(x)
                    .iter()
                    .any(|a| matches!(a.trig, Trig::Static) && a.text.contains(SUBMATRIX))
            })
            .map(|x| Some(x.id))
    }

    /// Card `r` of player `p` is cast that way: it enters with a finality counter.
    pub(crate) fn cast_with_finality(&mut self, p: usize, r: CardRef) {
        let c = self.card(r);
        if let Some(from) = self.finality_permit(p, c) {
            self.ext.later.grave_used.extend(from);
            self.ext.later.finality_cast.push(r);
        } else if let Some(id) = self.holodeck(p) {
            self.ext.later.grave_used.push(id);
            self.recalc_state.forget();
        }
    }

    /// "You may cast this card from exile" (Khan, Vengeful Heart): its owner may, wherever it
    /// was exiled from, for as long as it's there.
    pub(crate) fn exiled_castables(&mut self) {
        if !self.ext.later.on {
            return;
        }
        let mut gone = std::mem::take(&mut self.ext.later.taxed);
        gone.retain(|r| self.players[r.0 as usize].exile.contains(&r.1));
        self.ext.later.taxed = gone;
        let mut gone = std::mem::take(&mut self.ext.later.any_mana);
        gone.retain(|r| self.players[r.0 as usize].exile.contains(&r.1));
        self.ext.later.any_mana = gone;
        for p in 0..self.players.len() {
            let pl = &self.players[p];
            let new: Vec<u16> = pl
                .exile
                .iter()
                .copied()
                .filter(|&k| {
                    let c = &pl.cards[k as usize];
                    c.special
                        && c.abilities.iter().any(|a| a.text.contains("you may cast ~ from exile"))
                        && !pl.playable.iter().any(|x| x.card == (p as u8, k) && x.until.0 == u32::MAX)
                })
                .collect();
            for k in new {
                self.players[p].playable.push(Playable {
                    card: (p as u8, k),
                    until: (u32::MAX, p as u8),
                    own_turn: false,
                    pay_life: false,
                    needs_type: None,
                    free: false,
                    needs_src: None,
                });
            }
        }
    }

    /// Creature `i` becomes a `kind` until end of turn, and is no other creature type.
    pub(crate) fn becomes_eot(&mut self, i: usize, kind: &str) {
        let x = &mut self.perms[i];
        self.ext.later.renamed.push((x.id, x.subtypes.clone()));
        x.subtypes.retain(|s| super::resolve::OTHER_SUBTYPES.contains(&s.as_str()));
        x.subtypes.push(kind.into());
    }

    /// Assimilates card `r`, already out of the zone it was in, for player `p` (CR 701.72):
    /// onto the battlefield with a +1/+1 counter, a Borg artifact creature of no other
    /// creature type.
    pub(crate) fn assimilate(&mut self, p: usize, r: CardRef) {
        self.ext.later.assimilating = true;
        self.ext.later.extra_counter = true;
        self.return_from_exile(r.0 as usize, r.1, p);
        self.ext.later.assimilating = false;
        self.ext.later.extra_counter = false;
    }

    /// "If another creature you control with a +1/+1 counter on it would be destroyed,
    /// instead remove all +1/+1 counters from it and all damage already dealt to it is
    /// healed" (Dr. McCoy, Surly Surgeon). True if that happened to permanent `i`.
    pub(crate) fn heals_instead(&mut self, i: usize) -> bool {
        let x = &self.perms[i];
        if !self.ext.later.on || !x.is_creature() || x.counters <= 0 {
            return false;
        }
        let (id, p) = (x.id, x.ctrl as usize);
        if self.statics(p, Some(id), "with a +1/+1 counter on it would be destroyed, instead remove all +1/+1 counters") == 0 {
            return false;
        }
        self.perms[i].counters = 0;
        self.perms[i].damage = 0;
        self.perms[i].deathtouched = false;
        self.note(|| format!("  #{id} is healed instead of destroyed"));
        true
    }

    /// How many more times the triggered ability `pend` triggers: "if you gaining life causes
    /// a triggered ability of a permanent you control to trigger" (Dr. Beverly Crusher), "if a
    /// triggered ability of that creature triggers" (Lwaxana Troi).
    pub(crate) fn triggers_again(&self, pend: &Pending) -> usize {
        if !self.ext.later.on || pend.card.1 == NO_CARD || pend.ability >= EMBLEM_BASE || pend.from_graveyard {
            return 0;
        }
        let Some(src) = pend.source else { return 0 };
        let p = pend.ctrl as usize;
        let c = self.card(pend.card);
        let live = self.idx(src).map(|i| &self.perms[i]);
        let back = pend.back || live.is_some_and(|x| x.transformed);
        let list = match (&c.back, back) {
            (Some(b), true) => &b.abilities,
            _ => &c.abilities,
        };
        let Some(a) = list.get(pend.ability as usize) else { return 0 };
        if matches!(a.trig, Trig::Activated { .. } | Trig::Loyalty(_) | Trig::Spell | Trig::Static) {
            return 0;
        }
        let gain = matches!(a.trig, Trig::Event(Ev::GainLife, _));
        let crushers = if gain { self.statics(p, None, "if you gaining life causes a triggered ability") } else { 0 };
        let troi = self.ext.later.twice.iter().filter(|t| t.1 == src && self.idx(t.0).is_some_and(|i| self.perms[i].tapped));
        let jabs = self.jabs(p, live.or(pend.snapshot.as_ref()));
        crushers as usize + troi.count() + jabs as usize
    }

    /// "Once during each of your turns, you may cast an artifact spell from the top of your
    /// library" (Zefram Cochrane): may player `p` cast `card` from there now?
    pub(crate) fn top_artifact(&self, p: usize, card: &SimCard) -> bool {
        if self.ext.later.on && !card.is(T_LAND) && self.top_any(p) {
            return true;
        }
        self.ext.later.on
            && self.active == p
            && self.ext.later.cast_top & (1 << (p % 8)) == 0
            && card.is(T_ARTIFACT)
            && !card.is(T_LAND)
            && self.statics(p, None, "you may cast an artifact spell from the top of your library") > 0
    }

    pub(crate) fn resolve_later(&mut self, pend: &Pending) {
        let me = pend.ctrl as usize;
        if !self.players[me].alive {
            return;
        }
        let k = (pend.ability - LATER_BASE) as usize;
        let Some(&what) = LATERS.iter().chain(super::mbc::LATERS).nth(k) else { return };
        self.note(|| format!("P{me} resolves a delayed trigger: {what}"));
        let ctx = Ctx {
            ctrl: me,
            src: pend.source,
            snap: None,
            card: (pend.card.1 != NO_CARD).then(|| self.card(pend.card)),
            card_ref: (pend.card.1 != NO_CARD).then_some(pend.card),
            subject: pend.subject,
            text: "",
            until_eot: false,
            overload: false,
            card_restr: Default::default(),
            x: pend.x,
            paid: None,
            teamwork: false,
            about: None,
        };
        let about = pend.subject;
        let on_field = about.and_then(|id| self.idx(id));
        match what {
            "draw a card" => self.draw(me, 1),
            "draw that many cards" => self.draw(me, pend.x.unwrap_or(0).max(0) as u32),
            // Bones: only the card of the creature that died, if it is still there.
            "return that card at the next end step" => {
                let died = self.dead.iter().rev().find(|x| Some(x.id) == about);
                let Some((o, c)) = died.filter(|x| !x.is_token()).and_then(|x| x.card) else {
                    return;
                };
                let stamp = self.players[o as usize].grave_stamp(c);
                if self.players[o as usize].graveyard.contains(&c) {
                    let card = card_subject(o as usize, c, stamp);
                    self.watch(&ctx, On::EndStep, vec![card], "return that card with a +1/+1 counter", false);
                }
            }
            "return that card with a +1/+1 counter" => {
                let Some((o, k)) = about.and_then(|id| self.card_target_now(id)) else {
                    return;
                };
                let c = self.players[o].graveyard.remove(k);
                self.emit(Ev::LeavesGraveyard, o, None);
                self.ext.later.extra_counter = true;
                self.enter_card(o, c, o, false);
                self.ext.later.extra_counter = false;
            }
            "a +1/+1 counter and haste" => {
                if let Some(i) = on_field {
                    self.perms[i].temp_kw |= HASTE;
                    self.add_counters(i, 1);
                }
            }
            "copy the exiled card" => self.cast_copy_of(me, pend.card),
            "a +1/+1 counter on that creature" => {
                if let Some(i) = on_field {
                    self.add_counters(i, 1);
                }
            }
            "take that creature for the turn" => {
                if let Some(i) = on_field {
                    self.gain_control(i, me as u8, ControlEnds::Cleanup { player: None, skip: false });
                }
                if let Some(i) = about.and_then(|id| self.idx(id)) {
                    self.perms[i].tapped = false;
                    self.perms[i].temp_kw |= HASTE;
                }
            }
            "return a land to its owner's hand" => {
                let lands: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| self.perms[i].ctrl as usize == me && self.perms[i].is(T_LAND))
                    .collect();
                // (The bot: a tapped one, a token last - it wouldn't come back.)
                let best = lands
                    .iter()
                    .copied()
                    .max_by_key(|&i| (!self.perms[i].is_token(), self.perms[i].tapped, i));
                if let Some(i) = self.h_pick(me, &lands, "Return which land to its owner's hand?", best, false) {
                    self.leave(i, Zone::Hand, false);
                }
            }
            "sacrifice those lands" => {
                let all = std::mem::take(&mut self.ext.later.lands);
                let (now, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| Some(e.0) == about);
                self.ext.later.lands = rest;
                let mine: Vec<u32> = now
                    .into_iter()
                    .flat_map(|e| e.1)
                    .filter(|&id| self.idx(id).is_some_and(|i| self.perms[i].ctrl as usize == me))
                    .collect();
                self.sacrifice_all(&mine);
            }
            _ => self.mbc_later(&ctx, what),
        }
        self.recalc();
    }
}
