//! A 4-player Commander game simulator, so decks can be compared by playing them rather
//! than only by scoring their cards.
//!
//! Cards are read by the ability parser (`abilities`) and compiled into what the game needs
//! (`compile`): costs, types, keywords, triggers, conditions. The game (`state`) has every
//! zone - library, hand, graveyard, exile, command zone, battlefield - with creatures,
//! artifacts, enchantments, Auras, Equipment, Vehicles, Sagas, planeswalkers and tokens;
//! mana is paid source by source with the right colours. Every parsed effect resolves
//! (`resolve`), combat follows the combat rules (`combat`), and each seat is played by an
//! AI that plans its mana, holds up interaction, picks fights and blocks like a careful
//! player (`ai`). It's still a model: where a card's text goes beyond what the parser
//! reads, the simulator plays what was read.

pub mod ai;
pub mod audit;
#[cfg(test)]
mod audit_combat_tests;
#[cfg(test)]
mod attack_tests;
#[cfg(test)]
mod block_tests;
#[cfg(test)]
mod endless_loop_tests;
#[cfg(test)]
mod audit_costs_tests;
#[cfg(test)]
mod audit_keyword_tests;
#[cfg(test)]
mod audit_replace_tests;
#[cfg(test)]
mod audit_triggers_tests;
#[cfg(test)]
mod audit_zones_tests;
pub mod combat;
pub mod compile;
pub mod copy;
#[cfg(test)]
mod conformance_tests;
#[cfg(test)]
mod cr_tests;
#[cfg(test)]
mod cr_cast_tests;
#[cfg(test)]
mod cr_combat_tests;
#[cfg(test)]
mod cr_player_tests;
#[cfg(test)]
mod league_untested_tests;
#[cfg(test)]
mod cr_trigger_tests;
#[cfg(test)]
mod burst_tests;
pub mod coverage;
pub mod dealt;
pub mod coverage_audit;
pub mod dig;
#[cfg(test)]
mod dig_tests;
pub mod human;
#[cfg(test)]
mod human_menu_tests;
#[cfg(test)]
mod human_tests;
pub mod lab;
pub mod layers;
pub mod learned;
#[cfg(test)]
mod learned_tests;
pub mod library;
pub mod opening;
pub mod priority;
pub mod probe;
pub mod mbc;
pub mod resolve;
#[cfg(test)]
mod restrict_tests;
#[cfg(test)]
mod rule_label_tests;
#[cfg(test)]
mod league_cards_tests;
#[cfg(test)]
mod trk_tests;
#[cfg(test)]
mod trk_card_tests;
#[cfg(test)]
mod trk_limit_tests;
#[cfg(test)]
mod trk_simple_tests;
#[cfg(test)]
mod trk_mech_tests;
#[cfg(test)]
mod trk_rest_tests;
#[cfg(test)]
mod trk_edge_tests;
#[cfg(test)]
mod mbc_tests;
#[cfg(test)]
mod token_color_tests;
#[cfg(test)]
mod payment_tests;
#[cfg(test)]
mod pool_cards_tests;
#[cfg(test)]
mod rulings_gap_tests;
#[cfg(test)]
mod rulings_marvel_tests;
#[cfg(test)]
mod rulings_tests;
#[cfg(test)]
mod speed_tests;
pub mod play_hint;
pub mod review;
pub mod search;
pub mod simvalues;
pub mod later;
pub mod special;
pub mod state;
pub mod synergy;
pub mod targets;
pub mod textfind;
#[cfg(test)]
mod tests;

use textfind::Txt;
use crate::analysis::Rng;
use crate::db::{CardDb, Rules};
use crate::deck::Deck;
use crate::has;
use compile::*;
use copy::Place;
use priority::Step;
use state::*;

/// Why a spell leaves the stack: its controller exiles it (Brazen Bluff).
const EXILED: &str = "exiled by its controller";

/// A deck read once into simulator cards, ready to play many games.
pub struct Prepared {
    pub cards: Vec<SimCard>,
    library: Vec<u16>,
    /// Command zone: (card, slot) - the commander, and The Prismatic Piper or a partner.
    commanders: Vec<(u16, u8)>,
    /// Experimental AI behaviours this deck's seat plays with (`ai::exp`): bit flags, 0 =
    /// the standard AI. A deck and its copy with a flag set, compared on the same games,
    /// measure the behaviour with one seat changed.
    pub ai_flags: ai::exp::Bits,
    /// The play settings of this deck (`ai::deck_profile`): `ai::exp` rules flipped for
    /// its seat while `ai::exp::DECK_PROFILE` is on. 0 = plays like every other deck.
    pub ai_profile: ai::exp::Bits,
    /// Which `Prepared::new` this deck came from: a deck and its `with_swaps` copies share it.
    family: u64,
}

impl Prepared {
    /// The commanders' names (for logs).
    pub fn commanders_names(&self) -> Vec<String> {
        self.commanders
            .iter()
            .map(|(i, _)| self.cards[*i as usize].name.clone())
            .collect()
    }

    /// Cards in the library at the start (the deck without its commanders).
    pub fn library_size(&self) -> usize {
        self.library.len()
    }

    pub fn new(deck: &Deck, db: &CardDb) -> Prepared {
        let mut cards = Vec::new();
        let mut library = Vec::new();
        for (name, n) in &deck.cards {
            if let Some(c) = db.get(name) {
                cards.push(compile(c));
                for _ in 0..*n {
                    library.push((cards.len() - 1) as u16);
                }
            }
        }
        let mut commanders = Vec::new();
        for (slot, name) in [(1u8, &deck.commander), (2u8, &deck.partner)] {
            if let Some(c) = name.as_ref().and_then(|n| db.get(n)) {
                let mut sim = compile(c);
                // "If The Prismatic Piper is your commander, choose a color before the game
                // begins. It is the chosen color" (CR 903.3d): the deck's chosen colour.
                if c.name == crate::deck::PIPER {
                    if let Some(col) = deck.piper_color {
                        let bit = crate::card::ColorSet::from_char(col).0 & 0b11111;
                        sim.colors = bit;
                        sim.identity = bit;
                    }
                }
                cards.push(sim);
                commanders.push(((cards.len() - 1) as u16, slot));
            }
        }
        mbc::add_made(&mut cards);
        let names: Vec<&str> = deck.cards.keys().map(String::as_str).collect();
        let ai_profile = deck
            .commander
            .as_deref()
            .map_or(0, |c| ai::deck_profile(c, &names));
        Prepared {
            cards,
            library,
            commanders,
            ai_flags: 0,
            ai_profile,
            family: new_family(),
        }
    }
}

/// A number no other `Prepared::family` has.
pub(crate) fn new_family() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Where a spell is cast from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Src {
    Hand(usize),
    /// Index into the command zone list.
    Command(usize),
    /// Index into the graveyard (cards allowed to be cast from there).
    Graveyard(usize),
    /// Index into the cards exiled on an Adventure.
    Adventure(usize),
    /// A prepared creature's spell copy (CR 722).
    Prepared(u32),
    /// Index into the cards in exile the player may play (`Player::playable`).
    Exile(usize),
    /// The top card of the library (Vizier of the Menagerie's creature spells).
    Top,
}

/// How an additional cost to cast a spell is paid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExtraPay {
    /// Sacrifice this permanent (by id).
    Sacrifice(u32),
    Discard,
    Mana(Mana),
    /// Beheld: nothing to pay.
    Nothing,
}

/// `a` plus `b` (generic, coloured, colourless and hybrid symbols).
pub fn add_mana(mut a: Mana, b: &Mana) -> Mana {
    a.generic = a.generic.saturating_add(b.generic);
    a.colorless = a.colorless.saturating_add(b.colorless);
    for i in 0..5 {
        a.pips[i] = a.pips[i].saturating_add(b.pips[i]);
    }
    for &h in b.hybrid.iter().filter(|&&h| h != 0) {
        match a.hybrid.iter().position(|&s| s == 0) {
            Some(slot) => a.hybrid[slot] = h,
            None => a.generic = a.generic.saturating_add(1),
        }
    }
    a
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CastOpts {
    /// Cast the back face (Adventure / other double-faced spell) from hand.
    pub back: bool,
    pub free: bool,
    pub teamwork: bool,
    pub gift: bool,
    pub offspring: bool,
    pub convoke: bool,
    pub kicker: bool,
    pub overload: bool,
    /// MSH Sneak's alternative cost (after attacking this turn).
    pub sneak: bool,
    /// The X of a "copy it X times" spell, when the AI picked a smaller one than all its
    /// mana pays for (Photon Blast Barrage with mana kept for the rest of the turn).
    pub copies: Option<u8>,
    /// The X a person chose (the Play tab); None: the engine picks it.
    pub x: Option<u16>,
    /// A person pays its mana cost though it could be cast for {0} (Dragon's Smile).
    pub full_cost: bool,
}

/// Can a card of this deck block several attackers (`GameExtra::multi_block_cards`)?
fn multi_block_cards(cards: &[SimCard]) -> bool {
    cards.iter().any(|c| {
        c.abilities
            .iter()
            .chain(c.back.iter().flat_map(|b| b.abilities.iter()))
            .any(|a| {
                has!(a.text, "can block an additional")
                    || has!(a.text, "can block any number of creatures")
            })
    })
}

impl<'a> Game<'a> {
    pub fn new(decks: &[&'a Prepared], rules: &Rules, rng: Rng) -> Game<'a> {
        Game::new_audited(decks, rules, rng, false, false)
    }

    /// A game with a log (`log`) and/or statistics (`stats`) from the start, so mulligans
    /// are recorded too. A log comes with statistics (they name who eliminated whom).
    pub fn new_audited(
        decks: &[&'a Prepared],
        rules: &Rules,
        rng: Rng,
        log: bool,
        stats: bool,
    ) -> Game<'a> {
        Game::new_inner(decks, rules, rng, log, stats, None, None)
    }

    /// A game with seat `human.seat` played by a person (the Play tab), logged.
    pub fn new_human(
        decks: &[&'a Prepared],
        rules: &Rules,
        rng: Rng,
        human: human::HumanLink,
    ) -> Game<'a> {
        Game::new_inner(decks, rules, rng, true, true, Some(Box::new(human)), None)
    }

    /// A game where `seat` starts from `start` (a given opening hand, or a mulligan already
    /// decided on) instead of its own first seven cards: see `opening`.
    pub fn new_opening(
        decks: &[&'a Prepared],
        rules: &Rules,
        rng: Rng,
        seat: usize,
        start: &opening::Opening,
    ) -> Game<'a> {
        Game::new_inner(decks, rules, rng, false, false, None, Some((seat, start)))
    }

    fn new_inner(
        decks: &[&'a Prepared],
        rules: &Rules,
        rng: Rng,
        log: bool,
        stats: bool,
        human: Option<Box<human::HumanLink>>,
        start: Option<(usize, &opening::Opening)>,
    ) -> Game<'a> {
        let life = rules.starting_life.max(1) as i32;
        let players = decks
            .iter()
            .map(|d| Player {
                cards: &d.cards,
                life,
                poison: 0,
                library: d.library.clone().into(),
                hand: Vec::new(),
                graveyard: Vec::new(),
                exile: Vec::new(),
                adventure: Vec::new(),
                recast: Vec::new(),
                command: d.commanders.clone(),
                ai_flags: d.ai_flags,
                ai_profile: d.ai_profile,
                casts: [0; 3],
                cmd_damage: [[0; 3]; 8],
                alive: true,
                lands_played: 0,
                spells_this_turn: 0,
                drawn_this_turn: 0,
                attacked_this_turn: false,
                gained_life_turn: false,
                lost_life_turn: false,
                life_gained_turn: 0,
                discarded_turn: 0,
                extra_lands: 0,
                lost_life_last_turn: false,
                scried_turn: false,
                loyalty_turn: false,
                enduring_story: false,
                hijacked: false,
                pool: 0,
                extra_combats: 0,
                extra_mains: 0,
                grudge: [0.0; 8],
                last_spell: None,
                copy_next: Vec::new(),
                inst_sorc_this_turn: 0,
                last_ability: None,
                last_artifact_ability: None,
                mulligans: 0,
                px: Default::default(),
                extra_turns: 0,
                no_powerups: false,
                creature_spells_turn: 0,
                noncreature_spells_turn: 0,
                gy_types_used: 0,
                playable: Vec::new(),
                toughness_damage_turn: false,
                emblems: Vec::new(),
                equips_turn: 0,
                turn_reduction: Vec::new(),
                free_next: None,
                attacked_power: 0,
                attack_bonus: None,
            })
            .collect();
        let mut g = Game {
            players: Tracked::new(players),
            perms: Tracked::new(Vec::new()),
            next_id: 1,
            round: 0,
            active: 0,
            rng,
            start_life: life,
            died_this_turn: 0,
            dead: Vec::new(),
            last_excess: 0,
            focus_card: None,
            pending: Vec::new(),
            stack: Vec::new(),
            next_stack_id: 1,
            fog: false,
            in_combat: false,
            resolved_this_action: 0,
            log: None,
            focus: None,
            last_targets: Vec::new(),
            last_ctrl: None,
            targeted: false,
            actor: 0,
            tick: 1,
            vcache: Default::default(),
            tcache: std::cell::RefCell::new([(0, 0.0, 0.0); 8]),
            wcache: std::cell::RefCell::new([[(0, 0.0); 8]; 8]),
            reborn: None,
            entering_x: None,
            cur_x: None,
            casting: None,
            entering_kicked: false,
            last_left: None,
            last_discarded: 0,
            last_countered: Vec::new(),
            last_destroyed: 0,
            last_drawn: 0,
            ext: Default::default(),
            recalc_state: Default::default(),
            rules: [0; 8],
            end_turn: false,
            stats: (log || stats).then(|| Box::new(audit::Stats::new(decks.len()))),
            cause: Default::default(),
            leave_why: Default::default(),
            effect_kind: "other",
            dmg_flag: false,
            quiet_enter: false,
            human,
            mains: None,
        };
        if log {
            g.log = Some(Vec::new());
        }
        if let Some(s) = g.stats.as_mut() {
            for (p, d) in decks.iter().enumerate() {
                s.players[p].commander = d.commanders_names().join(" + ");
            }
        }
        g.later_on();
        for p in 0..g.players.len() {
            g.players[p].px.chosen_type = g.most_common_type(p);
            // (`lab::unseen_swap` checks what this start reads of the whole deck itself.)
            g.players[p].library.forget_seen();
            g.players[p].px.identity = decks[p]
                .commanders
                .iter()
                .fold(0, |m, &(c, _)| m | decks[p].cards[c as usize].identity);
            g.players[p].px.commander_types = decks[p]
                .commanders
                .iter()
                .filter(|&&(c, _)| decks[p].cards[c as usize].is(T_CREATURE))
                .flat_map(|&(c, _)| decks[p].cards[c as usize].subtypes.iter().cloned())
                .collect();
        }
        for p in 0..g.players.len() {
            let mut lib = std::mem::take(&mut g.players[p].library);
            lib.shuffle(&mut g.rng);
            g.players[p].library = lib;
            // (A given order takes the shuffled one's place; the hand is then drawn from it by
            // the table's own rule, like everyone's.)
            let start = match start {
                Some((seat, opening::Opening::Order(cards))) => {
                    if seat == p {
                        debug_assert_eq!(cards.len(), g.players[p].library.len());
                        g.players[p].library = cards.clone().into();
                    }
                    None
                }
                other => other,
            };
            let league = rules.opening == crate::db::OpeningRule::League;
            if g.is_human(p) {
                if league {
                    g.human_dig(p, &rules.dig);
                } else {
                    g.human_mulligan(p);
                }
            } else if let Some((_, o)) = start.filter(|s| s.0 == p) {
                opening::deal(&mut g, p, o, rules);
            } else if league {
                dig::deal(&mut g, p, &rules.dig);
            } else {
                ai::mulligan(&mut g, p);
            }
            // "If ~ is in your opening hand, you may begin the game with it on the
            // battlefield" (Quicksilver, Brash Blur).
            let openers: Vec<u16> = g.players[p]
                .hand
                .iter()
                .copied()
                .filter(|&c| {
                    g.players[p].cards[c as usize].abilities.iter().any(|a| {
                        has!(
                            a.text,
                            "is in your opening hand, you may begin the game with"
                        )
                    })
                })
                .collect();
            for c in openers {
                if let Some(h) = g.players[p].hand.iter().position(|&x| x == c) {
                    g.players[p].hand.remove(h);
                    if let Some(i) = g.enter_card(p, c, p, false) {
                        g.perms[i].sick = false;
                    }
                }
            }
            g.pending.clear();
        }
        g.ext.flyer_bar_cards = g.players.iter().flat_map(|pl| pl.cards).any(|c| {
            let token = c.token.iter().flat_map(|t| &t.abilities);
            let back = c.back.iter().flat_map(|b| &b.abilities);
            c.abilities
                .iter()
                .chain(back)
                .chain(token)
                .any(|a| has!(a.text, "creatures with flying can't attack you"))
        });
        g.ext.multi_block_cards = g.players.iter().any(|pl| multi_block_cards(pl.cards));
        g
    }

    /// The card a cast would use, and whether it's the back face.
    pub fn spell_card(&self, p: usize, src: Src, opts: CastOpts) -> Option<(u16, bool)> {
        let pl = &self.players[p];
        // Only a card in hand, a commander in the command zone or one's own card played from
        // exile has the choice (an Adventure, or the back of a modal double-faced card).
        let other = |c: u16| opts.back && pl.cards[c as usize].back_castable();
        Some(match src {
            Src::Hand(h) => (*pl.hand.get(h)?, opts.back),
            Src::Command(k) => {
                let c = pl.command.get(k)?.0;
                (c, other(c))
            }
            Src::Graveyard(k) => {
                let c = *pl.graveyard.get(k)?;
                (c, opts.back && pl.cards[c as usize].grave_back())
            }
            // (Not as an Adventure again: CR 716.3d.)
            Src::Adventure(k) => (*pl.adventure.get(k)?, false),
            Src::Exile(k) => {
                let r = pl.playable.get(k)?.card;
                (r.1, r.0 as usize == p && other(r.1))
            }
            Src::Top => {
                let &c = pl.library.last()?;
                let card = &pl.cards[c as usize];
                if (self.rules[p % 8] & R_CREATURES_FROM_TOP == 0
                    || !card.is(T_CREATURE)
                    || card.is(T_LAND))
                    && !self.top_artifact(p, card)
                {
                    return None;
                }
                (c, false)
            }
            Src::Prepared(id) => {
                let x = &self.perms[self.idx(id)?];
                if !x.prepared || x.ctrl as usize != p {
                    return None;
                }
                // (A stolen creature's card, or one it copies, can be in another player's
                // list: `spell_list`.)
                (x.card?.1, true)
            }
        })
    }

    /// Whose card list the spell cast from `src` is in: the caster's own, or an opponent's
    /// for a stolen card in exile (Tinybones' stash) or a stolen creature's prepare spell.
    pub fn spell_list(&self, p: usize, src: Src) -> usize {
        match src {
            Src::Exile(k) => self.players[p]
                .playable
                .get(k)
                .map_or(p, |x| x.card.0 as usize),
            Src::Prepared(id) => self
                .idx(id)
                .and_then(|i| self.perms[i].card)
                .map_or(p, |r| r.0 as usize),
            _ => p,
        }
    }

    /// The permanent type Muldrotha would use to cast card `c` from the graveyard this
    /// turn (a type bit not used yet), if she lets `p` cast it.
    pub fn graveyard_type_free(&self, p: usize, c: &SimCard) -> Option<u16> {
        // (No type is used up: `cast_with_finality`.)
        if self.finality_permit(p, c).is_some() {
            return Some(0);
        }
        if c.is_permanent() && !c.is(T_LAND) && self.holodeck(p).is_some() {
            return Some(0);
        }
        if self.active != p
            || self.rules[p % 8] & R_PERMANENTS_FROM_GY == 0
            || c.is(T_LAND)
            || !c.is_permanent()
        {
            return None;
        }
        let used = self.players[p].gy_types_used;
        [T_CREATURE, T_ARTIFACT, T_ENCHANTMENT, T_PLANESWALKER]
            .into_iter()
            .find(|&t| c.is(t) && used & t == 0)
    }

    /// Can `p` cast card `c` from their graveyard for a beam me up cost (CR 702.196), its own
    /// or the one Scotty gives: that cost, and a creature they could return for it. (The
    /// `bool`: Scotty's, for which he can't be the one returned.)
    #[inline]
    pub fn beam_cost(&self, p: usize, c: &SimCard) -> Option<(Mana, bool)> {
        if !self.ext.later.on || c.is_permanent() {
            return None;
        }
        self.beam_cost_now(p, c)
    }

    fn beam_cost_now(&self, p: usize, c: &SimCard) -> Option<(Mana, bool)> {
        let own = c.beam.map(|m| (m, false));
        // "During your main phase, each card in your graveyard has beam me up. The beam me
        // up cost is equal to that spell's mana cost."
        let main = self.active == p
            && matches!(self.ext.step, priority::Step::Setup | priority::Step::Main1 | priority::Step::Main2);
        let scotty = main
            && self.perms.iter().any(|x| {
                x.ctrl as usize == p
                    && !x.blank
                    && !x.no_abilities
                    && x.card.is_some_and(|r| self.card(r).beam_rule == 2)
            });
        let given = scotty.then_some((c.cost, true));
        [own, given]
            .into_iter()
            .flatten()
            .filter(|&(_, s)| !self.beamable(p, s).is_empty())
            .min_by_key(|(m, _)| m.total())
    }

    /// The creatures `p` can return to their owners' hands for a beam me up cost (`given`:
    /// one Scotty gave).
    pub(crate) fn beamable(&self, p: usize, given: bool) -> Vec<usize> {
        (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                let rule = |y: &Perm| match y.card {
                    Some(r) if !y.blank && !y.no_abilities => self.card(r).beam_rule,
                    _ => 0,
                };
                x.ctrl as usize == p
                    && x.is_creature()
                    && !(given && rule(x) == 2)
                    && !self.perms.iter().any(|y| y.attached == Some(x.id) && rule(y) == 1)
            })
            .collect()
    }

    /// What casting from `src` costs right now (tax, reductions, extras), if it's allowed.
    pub fn cast_cost(&self, p: usize, src: Src, opts: CastOpts) -> Option<Mana> {
        // Yuriko, Blade of the Mighty: no spells during combat.
        if self.combat_lock() {
            return None;
        }
        self.cast_plan(p, src, opts).map(|c| c.0)
    }

    /// How an additional cost ("sacrifice a creature or pay {3}{B}") would be paid by `p`
    /// casting card `c`; None if it can't be. `base` is the mana cost without it.
    pub fn extra_payment(
        &self,
        p: usize,
        e: &ExtraCost,
        base: &Mana,
        from_hand: bool,
    ) -> Option<ExtraPay> {
        let others_in_hand = self.players[p]
            .hand
            .len()
            .saturating_sub(usize::from(from_hand));
        Some(match e {
            ExtraCost::Sacrifice(t) => {
                ExtraPay::Sacrifice(self.perms[ai::sac_for_cost(self, p, *t)?].id)
            }
            ExtraCost::Discard => {
                if others_in_hand == 0 {
                    return None;
                }
                ExtraPay::Discard
            }
            ExtraCost::SacrificeOrPay(t, m) => match ai::fodder(self, p, *t, u32::MAX) {
                Some(i) => ExtraPay::Sacrifice(self.perms[i].id),
                // The player at the table may sacrifice something that isn't spare when
                // they can't pay instead (which permanent is asked as the spell is cast).
                None if self.is_human(p) && !self.can_pay(p, &add_mana(*base, m)) => {
                    match ai::sac_for_cost(self, p, *t) {
                        Some(i) => ExtraPay::Sacrifice(self.perms[i].id),
                        None => ExtraPay::Mana(*m),
                    }
                }
                None => ExtraPay::Mana(*m),
            },
            ExtraCost::DiscardOrPay(m) => {
                if self.can_pay(p, &add_mana(*base, m)) || others_in_hand == 0 {
                    ExtraPay::Mana(*m)
                } else {
                    ExtraPay::Discard
                }
            }
            ExtraCost::BeholdOrPay(sub, m) => {
                let pl = &self.players[p];
                let in_hand = pl
                    .hand
                    .iter()
                    .filter(|&&h| pl.cards[h as usize].has_subtype(sub))
                    .count();
                let controls = self
                    .perms
                    .iter()
                    .any(|x| x.ctrl as usize == p && x.subtypes.iter().any(|s| s == sub));
                if controls || in_hand > 0 {
                    ExtraPay::Nothing
                } else {
                    ExtraPay::Mana(*m)
                }
            }
        })
    }

    /// The cost of a cast, the X it pays for, and how its additional cost is paid.
    pub fn cast_plan(
        &self,
        p: usize,
        src: Src,
        opts: CastOpts,
    ) -> Option<(Mana, Option<i32>, Option<ExtraPay>)> {
        let (idx, back) = self.spell_card(p, src, opts)?;
        let list = self.spell_list(p, src);
        let c = &self.players[list].cards[idx as usize];
        if c.is(T_LAND) && !back {
            return None;
        }
        // "You can't cast this spell unless there are seven or more cards in your graveyard".
        if let (Some(cond), false) = (&c.cast_cond, back) {
            if !self.cond_holds(cond, p, None) {
                return None;
            }
        }
        // "Your opponents can't cast spells during your turn" (Jennifer Walters).
        if self.active != p && self.rules[self.active % 8] & R_OPP_NO_CAST_MY_TURN != 0 {
            return None;
        }
        // An instant or sorcery needs a legal choice for each target it requires (CR 601.2c).
        let spell_abilities: Option<&[SimAbility]> = match (&c.back, back) {
            (Some(b), true) if b.types & (T_INSTANT | T_SORCERY) != 0 => Some(&b.abilities),
            (_, false) if !c.is_permanent() => Some(&c.abilities),
            _ => None,
        };
        if spell_abilities.is_some_and(|a| !self.targets_exist_as(p, c, a, opts.kicker)) {
            return None;
        }
        // A legendary sorcery (CR 205.4e).
        if c.is(T_SORCERY)
            && c.is(T_LEGENDARY)
            && !self.perms.iter().any(|x| x.ctrl as usize == p && x.is(T_LEGENDARY) && (x.is_creature() || x.is(T_PLANESWALKER)))
        {
            return None;
        }
        // Stashed cards: only during your turn (and not once their owner has left the game).
        if let Src::Exile(k) = src {
            if self.players[p].playable[k].own_turn && self.active != p
                || !self.players[list].alive
                || !self.playable_ok(p, k)
            {
                return None;
            }
        }
        let muldrotha = matches!(src, Src::Graveyard(_))
            && !self.players[p].recast.contains(&idx)
            && c.flashback.is_none()
            && self.graveyard_type_free(p, c).is_some();
        if let Src::Graveyard(_) = src {
            if !self.players[p].recast.contains(&idx)
                && !back
                && c.flashback.is_none()
                && !muldrotha
                && self.beam_cost(p, c).is_none()
            {
                return None;
            }
            // "Flashback—{1}{U/R}{U/R}, Discard a card".
            if c.flashback_discard && self.players[p].hand.is_empty() {
                return None;
            }
        }
        let (mut cost, types, subtypes) = if back {
            let b = c.back.as_ref()?;
            if matches!(src, Src::Hand(_)) && b.kind == BackKind::Prepare
                || b.kind == BackKind::Transform
                || b.kind == BackKind::Grave && !matches!(src, Src::Graveyard(_))
            {
                return None;
            }
            (b.cost, b.types, &c.subtypes)
        } else if let (Src::Graveyard(_), Some(fb), false, false) = (
            src,
            c.flashback,
            self.players[p].recast.contains(&idx),
            muldrotha,
        ) {
            (fb, c.types, &c.subtypes)
        } else if let (Src::Graveyard(_), Some((m, _)), false, false) = (
            src,
            self.beam_cost(p, c).filter(|_| c.flashback.is_none()),
            self.players[p].recast.contains(&idx),
            muldrotha,
        ) {
            (m, c.types, &c.subtypes)
        } else if opts.overload && c.overload.is_some() {
            (c.overload.unwrap(), c.types, &c.subtypes)
        } else if opts.sneak && c.sneak.is_some() && self.sneak_window(p) {
            (c.sneak.unwrap(), c.types, &c.subtypes)
        } else {
            (c.cost, c.types, &c.subtypes)
        };
        // "You may pay {B} rather than pay this spell's mana cost if there are thirteen or
        // more creatures on the battlefield" (Blasphemous Edict).
        if !back && !matches!(src, Src::Graveyard(_)) {
            let alt = c.abilities.iter().find_map(|a| {
                let rest = a.text.strip_prefix("you may pay ")?;
                let (alt, cond) =
                    rest.split_once(" rather than pay ~'s mana cost if there are ")?;
                let n = cond.strip_suffix(" or more creatures on the battlefield.")?;
                let n = compile::number_word(n)?;
                Some((Mana::parse(&alt.to_uppercase()), n))
            });
            if let Some((alt, n)) = alt {
                let creatures = self.perms.iter().filter(|x| x.is_creature()).count();
                if creatures >= n as usize && alt.total() < cost.total() {
                    cost = alt;
                }
            }
        }
        // The total cost (CR 601.2f): the mana cost or an alternative cost, plus every cost
        // increase and additional mana cost, then less every reduction (which only reduces
        // the generic part, never below zero). Convoke and improvise help pay the result.
        //
        // Alternative costs of nothing: "without paying its mana cost" (the effect casting
        // it), "you may cast spells from your hand without paying their mana costs"
        // (Omniscience; Omnipresence up to the number of creatures you control; X spells are
        // cast paying for the X instead), World War Hulk, a card in exile cast free or for
        // life (Inside Information: life equal to its mana value).
        let free_cast = matches!(src, Src::Hand(_))
            && !cost.x
            && (self.rules[p % 8] & R_FREE_FROM_HAND != 0
                || self.rules[p % 8] & R_FREE_BY_CREATURES != 0 && {
                    let mv = c.face_mv(back) as u32;
                    let creatures = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == p && x.is_creature())
                        .count() as u32;
                    mv <= creatures
                });
        let exiled = match src {
            Src::Exile(k) => Some(&self.players[p].playable[k]),
            _ => None,
        };
        if exiled.is_some_and(|x| x.pay_life) && self.players[p].life <= c.face_mv(back) as i32 + 5 {
            return None;
        }
        let no_mana_cost = opts.free
            || free_cast
            || self.next_spell_free(p, c, back)
            || exiled.is_some_and(|x| x.pay_life || x.free)
            || !opts.full_cost && self.smiles(p, src);
        let mut x = None;
        if no_mana_cost {
            // X is 0 when a spell is cast without paying its mana cost (CR 107.3b).
            if cost.x {
                x = Some(0);
            }
            cost = Mana::default();
        } else if cost.x {
            // X spells: spend about half the remaining mana on X ("copy it X times": one
            // copy per worthwhile extra target).
            let spare = self.mana_available(p).saturating_sub(cost.total());
            let n = if let Some(x) = opts.x {
                x as u32
            } else if ai::copies_x_times(c) {
                let most = ai::copies_x(self, p, c, spare);
                opts.copies.map_or(most, |k| (k as u32).min(most))
            } else if c.abilities.iter().any(|a| {
                matches!(a.trig, Trig::Spell) && has!(a.text, "card with mana value x or less")
            }) {
                // "Search ... for an artifact creature card with mana value X or less" (Vision
                // Quest): the bigger the X, the better the card found.
                spare.max(1)
            } else {
                (spare / 2).max(1)
            };
            // "Choose X target creatures": no more than there are to target (CR 601.2c).
            let n = match c
                .abilities
                .iter()
                .find(|a| self.ext.later.on && a.text.starts_with(COPIES_X))
            {
                Some(a) => {
                    let ctx = self.target_ctx(p, Some(c), None, a, &a.text);
                    let most = self.candidates(&ctx, &THEIR_CREATURE, true).len() as u32;
                    if opts.x.is_some() && n > most {
                        return None;
                    }
                    n.min(most)
                }
                None => n,
            };
            cost = cost.plus_generic(n);
            x = Some(n as i32);
        }
        // Increases and additional mana costs, paid also when the mana cost isn't (CR
        // 118.9d). The commander tax.
        if let Src::Command(k) = src {
            let slot = self.players[p].command[k].1 as usize;
            cost = cost.plus_generic(2 * self.players[p].casts[slot.min(2)] as u32);
        }
        // "Noncreature spells your opponents cast cost {1} more" (Thalia, the Survivor).
        if self.rule_anywhere(R_SPELL_TAX) {
            let mut tax = 0u32;
            for y in self.perms.iter().filter(|y| y.ctrl as usize != p) {
                let Some(r) = y.card else { continue };
                if y.no_abilities || y.blank {
                    continue;
                }
                if let Some((n, f)) = &self.card(r).opp_tax {
                    let type_ok = f.types == 0 || types & f.types != 0;
                    let not_ok = f.not_types == 0 || types & f.not_types == 0;
                    if type_ok && not_ok {
                        tax += *n as u32;
                    }
                }
            }
            cost = cost.plus_generic(tax);
        }
        if self.ext.later.on {
            cost = cost.plus_generic(self.mbc_tax(types));
        }
        // "You may cast this spell as though it had flash if you pay {2} more to cast it"
        // (Harbinger of the Tides): the extra is paid whenever it isn't cast as a sorcery
        // could be (another player's turn, or during combat).
        if !back && (self.active != p || self.in_combat) && c.kw & FLASH == 0 {
            if let Some(n) = c.abilities.iter().find_map(|a| {
                let rest = a.text.split("as though it had flash if you pay {").nth(1)?;
                rest.split('}').next()?.parse::<u32>().ok()
            }) {
                cost = cost.plus_generic(n);
            }
        }
        if opts.offspring {
            cost = cost.plus_generic(c.offspring.unwrap_or(0) as u32);
        }
        if opts.kicker {
            if let Some(k) = c.kicker {
                cost = add_mana(cost, &k);
            }
        }
        // Reductions.
        let mut less = 0u32;
        // "This spell costs {X} less to cast, where X is the greatest power among creatures
        // you control" (the Ghaltas).
        if let (Some(s), false) = (c.self_less, back) {
            let mine = self
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_creature());
            less += match s {
                SelfLess::GreatestToughness => mine.map(|x| x.t.max(0) as u32).max().unwrap_or(0),
                SelfLess::GreatestPower => mine.map(|x| x.p.max(0) as u32).max().unwrap_or(0),
                SelfLess::TotalPower => mine.map(|x| x.p.max(0) as u32).sum(),
                SelfLess::TotalPowerFlying => mine
                    .filter(|x| x.has(FLYING))
                    .map(|x| x.p.max(0) as u32)
                    .sum(),
            };
        }
        // "This spell costs {3} less to cast if ...", "{1} less for each ...", affinity.
        if !back {
            for r in &c.self_reduce {
                less += match r {
                    SelfReduce::If(k, cond) => {
                        if self.cond_holds(cond, p, None) {
                            *k as u32
                        } else {
                            0
                        }
                    }
                    SelfReduce::Each(k, phrase) => {
                        *k as u32 * self.count_of(p, None, phrase).unwrap_or(0).max(0) as u32
                    }
                };
            }
        }
        // "Spells you cast cost {N} less" (and the like).
        for y in self.perms.iter().filter(|y| y.ctrl as usize == p) {
            let Some(r) = y.card else { continue };
            let card = self.card(r);
            let Some((n, f)) = &card.cost_reduction else { continue };
            // "The first creature spell you cast each turn" (Radagast).
            if card.reduction_first && self.players[p].creature_spells_turn > 0 {
                continue;
            }
            if card.reduction_not_hand && matches!(src, Src::Hand(_)) {
                continue;
            }
            // "{X} less, where X is ~'s power" (The Scarlet Witch).
            let n = if card.reduction_by_power {
                match y.attached {
                    Some(on) if y.is(T_EQUIPMENT) => {
                        self.idx(on).map_or(0, |i| self.perms[i].p.max(0) as u32)
                    }
                    _ => y.p.max(0) as u32,
                }
            } else {
                *n as u32
            };
            let type_ok = f.types == 0 || types & f.types != 0;
            let not_ok = f.not_types == 0 || types & f.not_types == 0;
            // "Kithkin spells and Soldier spells", "Instant and sorcery spells".
            let sub_ok = if f.restr.is_empty() {
                f.subtype
                    .as_ref()
                    .is_none_or(|s| subtypes.iter().any(|t| t == s))
            } else {
                let d = self.dyn_values(&f.restr, None, p, Some(y.id));
                // The spell's own mana value: with the X chosen for it (CR 202.3e), and the
                // Adventure's rather than its card's (CR 716.3b).
                let mv = c.face_mv(back) as u32 + x.unwrap_or(0).max(0) as u32;
                Game::spell_ok(&f.restr, c, types, subtypes, mv.min(255) as u8, &d)
            };
            if type_ok && not_ok && sub_ok {
                less += n;
            }
        }
        // Armor Wars II.
        for &(n, t) in &self.players[p].turn_reduction {
            if types & t != 0 {
                less += n as u32;
            }
        }
        // "As an additional cost to cast this spell, ..." (also when it's cast without
        // paying its mana cost: CR 118.9); "or pay {N}" is an additional mana cost.
        let extra = if back {
            c.back.as_ref().and_then(|b| b.extra_cost.as_ref())
        } else {
            c.extra_cost.as_ref().or(c.kick_extra.as_deref().filter(|_| opts.kicker))
        };
        let mut pay = None;
        if let Some(e) = extra {
            let base = cost.minus_generic(less);
            let how = self.extra_payment(p, e, &base, matches!(src, Src::Hand(_)))?;
            let how = self.h_extra_pref(p, (list, idx), e, how);
            if let ExtraPay::Mana(m) = &how {
                cost = add_mana(cost, m);
            }
            pay = Some(how);
        }
        cost = cost.minus_generic(less);
        // Stashed cards: "mana of any type can be spent to cast those spells" (likewise Null
        // Summoner's exiled card).
        if exiled.is_some_and(|x| x.own_turn || x.needs_src.is_some()) {
            cost = Mana::generic(cost.total());
        }
        if let Some(x) = exiled.filter(|_| self.ext.later.on) {
            cost = self.exile_cost(x.card, cost);
        }
        // Vizier of the Menagerie: any mana pays for creature spells.
        if !back && c.is(T_CREATURE) && self.rules[p % 8] & R_ANY_MANA_CREATURES != 0 {
            let x = cost.x;
            cost = Mana::generic(cost.total());
            cost.x = x;
        }
        // Convoke / improvise: the creatures or artifacts tapped pay for part of the total.
        if opts.convoke && (c.convoke || self.improvises(p, c)) {
            let why = Purpose::Spell { card: (list as u8, idx), from_hand: matches!(src, Src::Hand(_)) };
            cost = self.convoke_plan(p, c, cost, why).1;
        }
        // A warded target is only worth it when the ward can be paid on top of the spell:
        // with what's left after casting it, there must still be a target (CR 702.21a).
        if cost.total() > 0
            && self
                .perms
                .iter()
                .any(|y| y.ward > 0 && y.ctrl as usize != p)
        {
            if let Some(a) = spell_abilities {
                self.ext.ward_extra.set(cost.total());
                let ok = self.targets_exist_as(p, c, a, opts.kicker);
                self.ext.ward_extra.set(0);
                if !ok {
                    return None;
                }
            }
        }
        Some((cost, x, pay))
    }

    /// Does every permanent a spell's abilities must target ("destroy target creature",
    /// "deals 2 damage to target attacking or blocking creature") have a legal choice for
    /// player `p`? ("Up to one target" may choose none; a modal spell needs one mode with
    /// its targets.)
    pub fn targets_exist(&self, p: usize, c: &SimCard, abilities: &[SimAbility]) -> bool {
        self.targets_exist_as(p, c, abilities, false)
    }

    /// `targets_exist` of a spell cast `kicked` or not: "if this spell was kicked, instead for
    /// each creature target opponent controls, ..." (Mirror Universe Intrusion) doesn't have
    /// the target it has otherwise. (Other such spells could be cast for no target at all, "any
    /// number of target creatures", which does nothing.)
    fn targets_exist_as(&self, p: usize, c: &SimCard, abilities: &[SimAbility], kicked: bool) -> bool {
        let kicked = kicked && abilities.iter().any(|a| compile::copies_a_players_creatures(&a.text));
        let unused = |a: &SimAbility| kicked && matches!(&a.cond, Cond::Not(x) if matches!(**x, Cond::Kicked));
        abilities
            .iter()
            .filter(|a| matches!(a.trig, Trig::Spell) && !unused(a))
            .all(|a| self.ability_targets_exist(p, Some(c), None, a))
    }

    /// Does ability `a` (of card `c` / permanent `src`) have a legal choice for the first
    /// target it requires (CR 601.2c, 602.2b)? Only the kinds of target checked reliably.
    pub fn ability_targets_exist(
        &self,
        p: usize,
        c: Option<&SimCard>,
        src: Option<u32>,
        a: &SimAbility,
    ) -> bool {
        // An activated ability's targets are in its effect, after the cost. (Asked of the
        // whole text first, which is answered without a search: what the text doesn't hold,
        // its effect doesn't either.)
        let body = || match a.trig {
            Trig::Activated { .. } => a.text.split_once(": ").map_or("", |x| x.1),
            _ => a.text.as_str(),
        };
        // "Return ~ from your graveyard to the battlefield attached to target creature you
        // control with power 1 or less" (Eagle's Rescue).
        if let Some(rest) = has!(a.text, "attached to target creature you control")
            .then(|| {
                body()
                    .split("attached to target creature you control")
                    .nth(1)
            })
            .flatten()
        {
            let most = rest
                .strip_prefix(" with power ")
                .and_then(|r| r.split(" or less").next())
                .and_then(|n| n.trim().parse::<i16>().ok());
            return self.perms.iter().any(|x| {
                x.ctrl as usize == p
                    && x.is_creature()
                    && Some(x.id) != src
                    && most.is_none_or(|m| x.p <= m)
            });
        }
        // A modal ability needs one mode it can choose (CR 700.2a, 601.2c).
        if a.modal {
            return a.mode_groups().into_iter().enumerate().any(|(m, r)| {
                let (text, _) = a.mode_text(m);
                self.effects_targets_exist(p, c, src, a, text, &a.effects[r])
            });
        }
        if !has!(a.text, "target") {
            return true;
        }
        let activated = matches!(a.trig, Trig::Activated { .. });
        if (activated || has!(a.text, "up to")) && a.body_needs_no_target() {
            return true;
        }
        self.effects_targets_exist(p, c, src, a, &a.text, &a.effects)
    }

    /// Has every target among `effects` (of ability `a`, or one of its modes, worded `text`)
    /// a legal choice for `p` (CR 601.2c)? (Only the first, when the others belong to what
    /// happens "when you do" or "if you do".)
    pub fn effects_targets_exist(
        &self,
        p: usize,
        c: Option<&SimCard>,
        src: Option<u32>,
        a: &SimAbility,
        text: &str,
        effects: &[crate::abilities::Effect],
    ) -> bool {
        use crate::abilities::Effect as E;
        if matches!(effects, [crate::abilities::Effect::Rule(l)] if l == special::COUNTER_ABILITY) {
            return self.ability_to_counter(p);
        }
        // (Asked only as an opponent's noncreature spell is answered: `Game::bluff`.)
        if matches!(effects, [E::Rule(l)] if l == special::BLUFF) {
            return self.ext.later.bluff.is_some_and(|b| b.caster as usize != p);
        }
        if let Some(slots) = special::slot_of(effects) {
            return slots
                .into_iter()
                .all(|slot| self.special_target_exists(p, c, src, a, text, effects, slot));
        }
        let words = a.target_words(text);
        if !words.target || words.first_optional {
            return true;
        }
        // A counter mode ("counter target creature or legendary spell" - Icy Reception): a
        // spell on the stack other than this one, or an ability where it says so. (Not asked
        // of a card held for a later spell, `ai::holdup`.)
        if a.modal && effects.contains(&E::CounterSpell) && !self.ext.for_later.get() {
            let ability = text.contains("ability");
            return self.stack.iter().any(|x| {
                Some(x.id) != self.ext.announcing_id
                    && (ability || matches!(x.kind, StackKind::Spell(_)))
            });
        }
        // Bolt Bend: a spell or ability on the stack to redirect. (One being answered as it
        // resolves has left the engine's stack: `ai::redirect` says it is there.)
        if effects.iter().any(|e| matches!(e, E::Rule(l) if l == "redirects a spell")) {
            return !self.stack.is_empty() || self.ext.redirecting.get();
        }
        // "Two target creatures controlled by different players" (Run Away Together).
        if words.two_players {
            let ctx = self.target_ctx(p, c, src, a, text);
            let t = &*compile::ANY_CREATURE;
            let mut owners: Vec<u8> = [true, false]
                .into_iter()
                .flat_map(|harmful| self.candidates(&ctx, t, harmful))
                .map(|i| self.perms[i].ctrl)
                .collect();
            owners.sort_unstable();
            owners.dedup();
            return owners.len() >= 2;
        }
        // "Return target creature card from your graveyard ..." (Decoy Ploy, Deadly Plot): a
        // card there that fits (a mode by its own words).
        if effects.iter().any(|e| matches!(e, E::Regrowth | E::Reanimate))
            && words.from_graveyard
        {
            let restr = a.mode_views.iter().find(|v| *v.text == *text).map_or(a.card_restr, |v| v.card_restr);
            // ("If this spell was cast using teamwork, instead choose target creature card" -
            // Too Evil to Stay Dead: any creature card, with the creatures to tap for it.)
            let teamwork = text.starts_with("choose target")
                && c.and_then(|c| c.teamwork)
                    .is_some_and(|n| !ai::teamwork_tappers(self, p, n as i16).is_empty());
            let restr = if teamwork {
                Default::default()
            } else {
                restr
            };
            let d = self.dyn_values(&restr, None, p, src);
            return if effects.contains(&E::Reanimate) {
                ai::reanimate_choice(self, p, false, &restr, &d).is_some()
            } else {
                // ("Exile this card from your graveyard: return another target creature card"
                // - Theoretical Necromancer: not itself.)
                let itself = c.filter(|_| text.contains("another target")).and_then(|c| {
                    let pl = &self.players[p];
                    pl.graveyard.iter().position(|&k| std::ptr::eq(&pl.cards[k as usize], c))
                });
                let creature = text.contains("creature card");
                ai::regrowth_choice_but(self, p, creature, &restr, &d, itself).is_some()
            };
        }
        // "Target creature you own" (The Eagles Are Coming!, Charming Prince).
        if words.owned {
            return !self.owned_targets(&self.target_ctx(p, c, src, a, text)).is_empty();
        }
        // A creature card put into a graveyard this turn (Abyssal Harvester).
        if words.fresh_card {
            return self.fresh_creature_card().is_some();
        }
        // Two artifacts of ours (Shuri); two permanents that share a type (Burglar's Plot).
        if words.second_target {
            return self.perms.iter().filter(|x| x.ctrl as usize == p && x.is(T_ARTIFACT) && !x.has(SHROUD)).count() >= 2;
        }
        if words.exchanges {
            let ctx = self.target_ctx(p, c, src, a, text);
            return !self.exchange_pairs(&ctx, true, self.is_human(p)).is_empty();
        }
        // "Target opponent gains control of target permanent you control" (Harmless Offering).
        if words.gives_away {
            return self.opponents(p).into_iter().any(|o| !self.player_hexproof(o))
                && self.perms.iter().any(|x| x.ctrl as usize == p);
        }
        // (Of a text with an "up to" after its first target, only that one is needed. A player
        // - Restorative Technique, Cloak and Dagger - isn't checked here.)
        let some_optional = words.up_to;
        if some_optional && words.first_player {
            return true;
        }
        // (Each with whether it is harmful, and whether the bot has a use for it on either side:
        // a copy of anyone's; "gets -4/-0. Draw a card".)
        let named = effects.iter().filter_map(|e| match e {
            // ("Fights up to one target creature" - Yoshimaru - may have no opponent.)
            E::Fight(_) if some_optional => None,
            E::Destroy(t) | E::Bounce(t) | E::GainControl(t) | E::Fight(t) => Some((t, true, false)),
            E::Exile { target, .. } | E::Lock { target, .. } => Some((target, true, false)),
            E::Damage { to, .. } | E::Shrink { to, .. } => Some((to, true, false)),
            // (Biogenic Upgrade: "three target creatures", anyone's for a person.)
            E::PlusCounters { .. } if self.is_human(p) && compile::distributes_counters(text) => {
                Some((&*compile::ANY_CREATURE, false, false))
            }
            E::PlusCounters { to, .. } | E::Pump { to, .. } | E::Grant { to, .. } => {
                Some((to, false, false))
            }
            E::Untap(t) => Some((t, false, false)),
            // (Effects that hold no target of their own: the slot they announce.)
            E::Rule(l) if l.starts_with("weakens a") && text.contains("target creature") => {
                let draws = c.is_some_and(|c| c.abilities.iter().flat_map(|a| &a.effects).any(|e| matches!(e, E::Draw { .. })));
                Some((compile::weakened_creature(text), true, draws))
            }
            E::Rule(l) if l == "sets base power/toughness" && text.starts_with("target creature has base") => {
                // (Small is for theirs, big for ours: `Game::set_base_pt`.)
                let small = resolve::base_pt_of(text).is_some_and(|(p, t)| p + t <= 2);
                Some((&*compile::ANY_CREATURE, small, false))
            }
            E::Rule(l) if l == "returns when it dies" && compile::lends_a_return(text) => {
                Some((&*compile::ANY_CREATURE, false, false))
            }
            E::Rule(_) if compile::makes_an_artifact_creature(text) => {
                Some((&*compile::ARTIFACT_OR_CREATURE, false, true))
            }
            E::ItemTokens { kind, .. } if kind == "copy" && compile::copies_target_creature(text) => {
                Some((compile::copied_creature(text), false, true))
            }
            _ => None,
        });
        // ("Target creature you control deals damage equal to its power to ..." - Bite Down -
        // and "fights ...": the effect holds only the other creature.)
        if words.fighter
            && !self.one_target_exists(p, c, src, a, text, compile::biter(text), false)
        {
            return false;
        }
        // (No more of them than the text has targets: "put a +1/+1 counter on a creature you
        // control" isn't one.)
        // (Nor those after an "up to": only the first is needed - Trickster's Stratagem.)
        let n = if words.later || some_optional { 1 } else { words.targets as usize };
        named
            .take(n)
            .all(|(t, harmful, either)| {
                let strict = self.ext.wanted_side.get();
                self.ext.wanted_side.set(strict && !either);
                let found = self.one_target_exists(p, c, src, a, text, t, harmful);
                self.ext.wanted_side.set(strict);
                found
            })
    }

    /// Has the target `t` a legal choice? (True for what isn't one permanent.)
    #[allow(clippy::too_many_arguments)]
    fn one_target_exists(
        &self,
        p: usize,
        c: Option<&SimCard>,
        src: Option<u32>,
        a: &SimAbility,
        text: &str,
        t: &crate::abilities::Target,
        harmful: bool,
    ) -> bool {
        use crate::abilities::{Kind as K, Whose as W};
        // "Target Dwarf you control" (Iron Hills): a creature type names the kind.
        // ("Destroy target token" - The Ruinous Wrecking Crew.)
        let typed = t.kind == K::Other
            && (t.restr.subtypes[0] != 0 || t.restr.has(crate::restrict::TOKEN));
        if t.mass
            || t.restr.has(crate::restrict::PREV)
            || !typed
                && !matches!(
                    t.kind,
                    K::Creature
                        | K::CreatureOrPlaneswalker
                        | K::NonlandPermanent
                        | K::Permanent
                        | K::Artifact
                        | K::Enchantment
                        | K::ArtifactOrEnchantment
                        | K::Planeswalker
                        | K::Land
                )
        {
            return true;
        }
        let ctx = self.target_ctx(p, c, src, a, text);
        self.any_candidate(&ctx, t, harmful)
            || t.whose == W::Any
                && !self.ext.wanted_side.get()
                && self.any_candidate(&ctx, t, !harmful)
            // (For a person, one whose ward they can't pay too: a legal target, CR 702.21a.)
            || !self.ext.wanted_side.get() && !self.other_legal_targets(&ctx, t, &[]).is_empty()
    }

    /// What `candidates` reads to say what ability `a`, worded `text`, could target.
    fn target_ctx<'c>(
        &self,
        p: usize,
        c: Option<&'c SimCard>,
        src: Option<u32>,
        a: &SimAbility,
        text: &'c str,
    ) -> resolve::Ctx<'c> {
        resolve::Ctx {
            ctrl: p,
            src,
            snap: None,
            card: c,
            card_ref: None,
            subject: None,
            text,
            until_eot: a.until_eot,
            overload: false,
            card_restr: a.card_restr,
            x: None,
            paid: None,
            teamwork: false,
            about: None,
        }
    }

    /// Which creatures (convoke) or artifacts (improvise) are tapped to help pay `cost` for
    /// spell `c`, and what is left to pay: a creature pays for {1} or one mana of its colour
    /// (CR 702.51a), an artifact for {1} (CR 702.126a). As many coloured symbols as possible
    /// are paid this way first. One that taps for mana this spell (`why`) can be paid with isn't
    /// counted: it pays as a source.
    /// Known gaps, both only refusing a legal cast: such a creature never pays its own colour
    /// instead (a red one that taps for {G} can't help with {R}), and a helper of two colours
    /// takes the first symbol it fits, not the one the lands can't pay.
    fn convoke_plan(&self, p: usize, c: &SimCard, mut cost: Mana, why: Purpose) -> (Vec<u32>, Mana) {
        let improvise = self.improvises(p, c);
        let outer = self.ext.paying.replace(why);
        let sources: Vec<usize> = self.sources(p).into_iter().map(|s| s.0).collect();
        self.ext.paying.set(outer);
        // Each with the colours it can pay for.
        let helpers: Vec<(u32, u8)> = self
            .perms
            .iter()
            .enumerate()
            .filter_map(|(i, x)| {
                let creature = c.convoke && x.is_creature();
                let helps = x.ctrl as usize == p
                    && !x.tapped
                    && (creature || improvise && x.is(T_ARTIFACT))
                    // (A Sculpture Treasure is a creature: it may convoke while summoning sick,
                    // and is a source of mana after that.)
                    && x.tok != Tok::Treasure
                    && !sources.contains(&i);
                helps.then_some((x.id, if creature { x.colors & 0x1f } else { 0 }))
            })
            .collect();
        // The coloured and hybrid symbols, each with the colours that pay it.
        let symbols: Vec<u8> = (0..5)
            .flat_map(|k| std::iter::repeat_n(1u8 << k, cost.pips[k] as usize))
            .chain(cost.hybrid.into_iter().filter(|&h| h != 0))
            .collect();
        // The helper that pays each symbol (the most of them: augmenting paths).
        fn place(s: usize, symbols: &[u8], helpers: &[(u32, u8)], seen: &mut [bool], by: &mut [Option<usize>]) -> bool {
            for h in 0..helpers.len() {
                if helpers[h].1 & symbols[s] == 0 || std::mem::replace(&mut seen[h], true) {
                    continue;
                }
                let other = by.iter().position(|&b| b == Some(h));
                if other.is_none_or(|o| place(o, symbols, helpers, seen, by)) {
                    by[s] = Some(h);
                    return true;
                }
            }
            false
        }
        let mut by: Vec<Option<usize>> = vec![None; symbols.len()];
        for s in 0..symbols.len() {
            place(s, &symbols, &helpers, &mut vec![false; helpers.len()], &mut by);
        }
        let mut s = 0;
        for k in 0..5 {
            for _ in 0..cost.pips[k] {
                cost.pips[k] -= u8::from(by[s].is_some());
                s += 1;
            }
        }
        for h in cost.hybrid.iter_mut().filter(|h| **h != 0) {
            if by[s].is_some() {
                *h = 0;
            }
            s += 1;
        }
        let mut tapped = Vec::new();
        for (h, &(id, _)) in helpers.iter().enumerate() {
            if by.contains(&Some(h)) {
                tapped.push(id);
            } else if cost.generic > 0 {
                cost.generic -= 1;
                tapped.push(id);
            }
        }
        (tapped, cost)
    }

    /// World War Hulk: is this the next red or green creature spell, cast free?
    pub fn next_spell_free(&self, p: usize, c: &SimCard, back: bool) -> bool {
        !back
            && self.players[p]
                .free_next
                .is_some_and(|(colors, types)| c.colors & colors != 0 && c.types & types != 0)
    }

    /// Does card `c` have improvise for `p` (its own, or Ironheart's for noncreature
    /// spells)?
    pub fn improvises(&self, p: usize, c: &SimCard) -> bool {
        c.improvise || !c.is(T_CREATURE) && self.rules[p % 8] & R_IMPROVISE != 0
    }

    pub fn can_cast(&self, p: usize, src: Src, opts: CastOpts) -> bool {
        let why = match self.spell_card(p, src, opts) {
            Some((idx, _)) => Purpose::Spell {
                card: (self.spell_list(p, src) as u8, idx),
                from_hand: matches!(src, Src::Hand(_)),
            },
            None => return false,
        };
        self.cast_cost(p, src, opts)
            .is_some_and(|m| self.can_pay_for(p, &m, why))
    }

    /// Casts a spell: pays, moves the card, fires cast triggers, lets opponents respond,
    /// then resolves it. False if it couldn't be cast.
    pub fn cast(&mut self, p: usize, src: Src, opts: CastOpts) -> bool {
        let Some((idx, _)) = self.spell_card(p, src, opts) else {
            return false;
        };
        self.check_may_respond(p);
        let list = self.spell_list(p, src);
        let outer = std::mem::replace(
            &mut self.cause,
            audit::Cause::Card((list as u8, idx), p as u8),
        );
        let outer_price = self.ext.full_price;
        self.ext.full_price = self.h_full_price(p, src, opts);
        let ok = self.cast_inner(p, src, opts);
        self.ext.full_price = outer_price;
        self.cause = outer;
        ok
    }

    /// Aura `j` goes on the permanent `tid`; one that steals it ("you control enchanted
    /// permanent": Confiscate) takes it over for as long as the Aura stays on the
    /// battlefield: control goes back when it leaves (CR 611.3a, 613.1b).
    pub(crate) fn attach_aura(&mut self, j: usize, tid: u32) {
        self.attach_to(j, tid);
        let steals = self.perms[j]
            .card
            .is_some_and(|r| ai::steals_attached(self.card(r)).is_some());
        let me = self.perms[j].ctrl;
        if let Some(t) = self.idx(tid).filter(|_| steals) {
            if self.perms[t].ctrl != me {
                let src = self.perms[j].id;
                self.gain_control(t, me, ControlEnds::WhileOn(src));
            }
        }
    }

    /// What `c` must target to be cast for less now (`GameExtra::must_target`); 0: it isn't.
    fn discount_target(&self, p: usize, c: &SimCard) -> u8 {
        c.self_reduce
            .iter()
            .find_map(|r| match r {
                SelfReduce::If(_, cond @ Cond::TappedCreatureToTarget)
                    if self.cond_holds(cond, p, None) =>
                {
                    Some(1)
                }
                SelfReduce::If(_, cond @ Cond::AttackingCreatureToTarget(nontoken))
                    if self.cond_holds(cond, p, None) =>
                {
                    Some(if *nontoken { 3 } else { 2 })
                }
                _ => None,
            })
            .unwrap_or(0)
    }

    /// "This spell costs {3} less to cast if it targets a tapped creature": does the player at
    /// the table aim it at another creature instead, for its full cost? Asked only when both
    /// can be done.
    fn h_full_price(&mut self, p: usize, src: Src, opts: CastOpts) -> bool {
        if !self.is_human(p) || opts.free || opts.back {
            return false;
        }
        let Some((idx, false)) = self.spell_card(p, src, opts) else {
            return false;
        };
        let c: &SimCard = &self.players[self.spell_list(p, src)].cards[idx as usize];
        let must = self.discount_target(p, c);
        let name = c.name.clone();
        let another = |x: &Perm| {
            x.is_creature()
                && !Self::earns_discount(must, x)
                && !x.has(SHROUD)
                && (x.ctrl as usize == p || !x.has(HEXPROOF))
        };
        if must == 0 || !self.perms.iter().any(another) {
            return false;
        }
        let outer = std::mem::replace(&mut self.ext.full_price, true);
        let affordable = self.cast_plan(p, src, opts).is_some_and(|(cost, ..)| self.can_pay(p, &cost));
        self.ext.full_price = outer;
        let kind = ["", "a tapped", "an attacking", "an attacking nontoken"][must as usize];
        affordable
            && self.h_choose(
                p,
                &format!("{name}: what will it target?"),
                || vec![format!("{kind} creature, for less mana"), "any creature, for its full cost".into()],
                Some(0),
                false,
            ) == Some(1)
    }

    fn cast_inner(&mut self, p: usize, src: Src, opts: CastOpts) -> bool {
        let Some((idx, back)) = self.spell_card(p, src, opts) else {
            return false;
        };
        if self.combat_lock() {
            return false;
        }
        let Some((cost, x, extra)) = self.cast_plan(p, src, opts) else {
            return false;
        };
        let list = self.spell_list(p, src);
        let c: &'a SimCard = &self.players[list].cards[idx as usize];
        // Step S3a: an Aura spell with nothing it could enchant can't be cast (CR 303.4a,
        // 601.2c; the proposal would be undone, 601.2e): nothing is paid.
        if !back && !self.has_targets(p, (list as u8, idx)) {
            self.note(|| format!("P{} can't cast {}: it has no legal target", p, c.name));
            return false;
        }
        // "This spell costs {3} less to cast if it targets a tapped creature": cast for less,
        // it must target one (CR 601.2f).
        let must_target = if back || opts.free { 0 } else { self.discount_target(p, c) };
        if self.ext.later.on {
            self.mbc_casting((list as u8, idx), src == Src::Top);
        }
        // Muldrotha: a permanent type used up for this turn.
        let gy_type = match src {
            Src::Graveyard(_)
                if !self.players[p].recast.contains(&idx) && c.flashback.is_none() =>
            {
                self.graveyard_type_free(p, c)
            }
            _ => None,
        };
        let by_flashback = matches!(src, Src::Graveyard(_))
            && !self.players[p].recast.contains(&idx)
            && gy_type.is_none();
        // Beam me up: whose cost is paid (Scotty's or its own).
        let beam = (by_flashback && c.flashback.is_none())
            .then(|| self.beam_cost(p, c))
            .flatten()
            .map(|b| b.1);
        // X paid (for "enters with X counters" and the spell's own X).
        let x_paid = x;
        // Pyromancer's Goggles: its mana casting a red instant or sorcery copies it.
        let goggles = if c.is(T_INSTANT | T_SORCERY) && !back && c.colors & (1 << 3) != 0 {
            self.perms.iter().position(|x| {
                x.ctrl as usize == p
                    && !x.tapped
                    && self.abilities_of(x).iter().any(|a| {
                        has!(
                            a.text,
                            "when that mana is spent to cast a red instant or sorcery"
                        )
                    })
            })
        } else {
            None
        }
        .map(|i| self.perms[i].id);
        // Path of Ancestry: "when that mana is spent to cast a creature spell that shares
        // a creature type with your commander, scry 1" - the untapped Paths now; those
        // tapped by the payment scry.
        let paths: Vec<u32> = if c.is(T_CREATURE)
            && !back
            && self.players[p]
                .px
                .commander_types
                .iter()
                .any(|t| c.has_subtype(t))
        {
            self.perms
                .iter()
                .filter(|x| {
                    x.ctrl as usize == p
                        && !x.tapped
                        && self.abilities_of(x).iter().any(|a| {
                            has!(
                                a.text,
                                "when that mana is spent to cast a creature spell that shares a creature type with your commander, scry 1"
                            )
                        })
                })
                .map(|x| x.id)
                .collect()
        } else {
            Vec::new()
        };
        // "{T}: Add {R}. If that mana is spent on a Dragon creature spell, it gains haste
        // until end of turn" (Carnelian Orb of Dragonkind): the untapped Orbs now; one
        // tapped by the payment gives the creature haste as it enters.
        let haste_rocks: Vec<u32> = if c.is(T_CREATURE) && !back {
            self.perms
                .iter()
                .filter(|x| {
                    x.ctrl as usize == p
                        && !x.tapped
                        && self.abilities_of(x).iter().any(|a| {
                            Some(&a.text)
                                .filter(|t| has!(t, " creature spell, it gains haste"))
                                .and_then(|t| t.split("if that mana is spent on a ").nth(1))
                                .and_then(|r| r.split(" creature spell, it gains haste").next())
                                .is_some_and(|kind| c.has_subtype(kind))
                        })
                })
                .map(|x| x.id)
                .collect()
        } else {
            Vec::new()
        };
        let treasures = |g: &Game| {
            g.perms
                .iter()
                .filter(|x| x.ctrl as usize == p && x.is_treasure())
                .count()
        };
        let treasures_before = treasures(self);
        // A stolen card cast from exile is in its owner's card list, not the caster's.
        let why = Purpose::Spell {
            card: (self.spell_list(p, src) as u8, idx),
            from_hand: matches!(src, Src::Hand(_)),
        };
        let cost = if self.ext.later.on
            && c.abilities
                .iter()
                .any(|a| a.text.starts_with(later::SUNBURST))
        {
            self.sunburst_cost(p, (self.spell_list(p, src) as u8, idx), cost, why)
        } else {
            cost
        };
        let pool_before = self.players[p].pool;
        let mut helper = None;
        // Convoke / improvise: tap helpers first (the cost already counts them).
        if opts.convoke && (c.convoke || self.improvises(p, c)) {
            let base = self
                .cast_cost(
                    p,
                    src,
                    CastOpts {
                        convoke: false,
                        ..opts
                    },
                )
                .unwrap_or(cost);
            let (tappers, base) = self.convoke_plan(p, c, base, why);
            if !self.can_pay_for(p, &base, why) {
                return false;
            }
            for id in tappers {
                if let Some(i) = self.idx(id) {
                    self.perms[i].tapped = true;
                    self.became_tapped(id);
                }
            }
            if !self.pay_for(p, &base, why) {
                return false;
            }
            self.ext.mana_spent_cast = base.total() as i32;
        } else {
            // ("X is the amount of mana spent to cast that spell": Uncover the Moon-Letters.)
            let spent = cost.total() as i32;
            let mut cost = cost;
            helper = self.assist(p, &cost);
            cost.generic -= helper.map_or(0, |h| h.1 as u8);
            if !self.pay_for(p, &cost, why) {
                return false;
            }
            self.ext.mana_spent_cast = spent;
        }
        if self.ext.mbc.aura_mana[p % 8] > 0 {
            self.mbc_paid(p, pool_before, !back && c.is(T_AURA));
        }
        if self.ext.later.on && c.is(T_SORCERY) && c.is(T_LEGENDARY) {
            let r = (list as u8, idx);
            self.ext.mbc.spent.retain(|e| e.0 != r);
            self.ext.mbc.spent.push((r, self.ext.mana_spent_cast));
        }
        // "If mana from a Treasure was spent to cast it" (Smaug).
        self.ext.treasure_spent = treasures(self) < treasures_before;
        for id in paths {
            if self.idx(id).is_some_and(|i| self.perms[i].tapped) {
                self.h_scry(p, 1, false);
            }
        }
        let hasty = haste_rocks
            .iter()
            .any(|&id| self.idx(id).is_some_and(|i| self.perms[i].tapped));
        if let Some(i) = goggles.and_then(|id| self.idx(id)) {
            if !self.perms[i].tapped {
                // Its {R} went into this spell instead of another source's.
                self.perms[i].tapped = true;
                self.players[p].pool = self.players[p].pool.saturating_add(1);
            }
        }
        // Teamwork: tap creatures with enough total power as an extra cost.
        let kicked = opts.kicker && c.kicker.is_some();
        let overloaded = opts.overload && c.overload.is_some();
        let mut teamwork = false;
        if opts.teamwork {
            if let Some(n) = c.teamwork {
                let helpers = ai::teamwork_tappers(self, p, n as i16);
                let helpers = self.h_teamwork(p, n as i16, helpers);
                if !helpers.is_empty() {
                    teamwork = true;
                    for id in helpers {
                        if let Some(i) = self.idx(id) {
                            self.perms[i].tapped = true;
                            let snap = self.perms[i].clone();
                            self.emit_about(Ev::TeamworkTapped, p, &snap);
                            // It became tapped ("whenever ~ becomes tapped": Hawkeye).
                            self.became_tapped(id);
                        }
                    }
                }
            }
        }
        // Sneak: an unblocked attacker returns to its owner's hand as part of the cost
        // (CR 702.190a); the permanent will attack what it attacked (702.190b).
        let sneak = if opts.sneak && c.sneak.is_some() {
            let back_to_hand = self.h_sneak_returns(p);
            back_to_hand.and_then(|(id, def)| {
                let i = self.idx(id)?;
                if self.log.is_some() {
                    let d = self.id_desc(id);
                    self.note(|| format!("  P{} returns {} to hand for sneak", p, d));
                }
                self.ext.unblocked.retain(|x| x.0 != id);
                self.ext.attack_def.retain(|x| x.0 != id);
                self.leave(i, Zone::Hand, false);
                Some(def)
            })
        } else {
            None
        };
        // Beam me up: a creature returns to its owner's hand as part of the cost (CR
        // 702.196a).
        if let Some(given) = beam {
            if let Some(i) = self.h_beam_returns(p, given) {
                if self.log.is_some() {
                    let d = self.perm_desc(&self.perms[i]);
                    self.note(|| format!("  P{} beams up {}", p, d));
                }
                self.leave(i, Zone::Hand, false);
            }
        }
        if !opts.full_cost && self.smiles(p, src) && !opts.free && !matches!(src, Src::Exile(k) if self.players[p].playable[k].free) {
            self.ext.mbc.smiled[p % 8] += 1;
        }
        if let Src::Exile(k) = src {
            if self.players[p].playable[k].pay_life {
                self.lose_life(p, c.face_mv(back) as i32);
            }
        }
        if self.next_spell_free(p, c, back) {
            self.players[p].free_next = None;
        }
        // The card leaves its zone.
        let mut commander_slot = 0;
        let mut copy = false;
        let from_graveyard = matches!(src, Src::Graveyard(_));
        match src {
            Src::Hand(h) => {
                self.players[p].hand.remove(h);
                // A commander put into the hand by Command Beacon or returned to it from
                // the battlefield: no tax, still the commander (either face, as from the
                // command zone).
                let px = &mut self.players[p].px;
                if let Some(k) = px
                    .commander_in_hand
                    .iter()
                    .position(|x| x.0 == idx && list == p)
                {
                    commander_slot = px.commander_in_hand.remove(k).1;
                }
            }
            Src::Command(k) => {
                let (_, slot) = self.players[p].command.remove(k);
                commander_slot = slot;
                self.players[p].casts[slot as usize % 3] += 1;
            }
            Src::Graveyard(k) => {
                self.players[p].graveyard.remove(k);
                self.players[p].recast.retain(|&x| x != idx);
                // A commander left in the graveyard is still the commander (no tax).
                let px = &mut self.players[p].px;
                if let Some(k) = px
                    .commander_away
                    .iter()
                    .position(|x| x.0 == idx && list == p)
                {
                    commander_slot = px.commander_away.remove(k).1;
                }
                if let Some(t) = gy_type {
                    self.players[p].gy_types_used |= t;
                    if t == 0 {
                        self.cast_with_finality(p, (list as u8, idx));
                    }
                }
                self.emit(Ev::LeavesGraveyard, p, None);
            }
            Src::Exile(k) => {
                let r = self.players[p].playable.remove(k).card;
                copy = self.ext.later.cast_copy == Some(r);
                let owner = &mut self.players[r.0 as usize];
                if copy {
                    // (The card stays: `Game::cast_copy_of`.)
                    self.ext.later.cast_copy = None;
                } else if let Some(e) = owner.exile.iter().position(|&c| c == r.1) {
                    owner.exile.remove(e);
                }
                // One's own commander left in exile is still the commander. (Someone else's
                // cast from exile is too, once it's a permanent: `enter_card`.)
                if r.0 as usize == p && !copy {
                    let px = &mut self.players[p].px;
                    if let Some(k) = px.commander_away.iter().position(|x| x.0 == r.1) {
                        commander_slot = px.commander_away.remove(k).1;
                    }
                }
                // 'Target land gains "{T}: Add {C}{C}" until this card is cast from exile'.
                for x in self.perms.iter_mut() {
                    if x.cc_until_cast == Some(r) {
                        x.cc_until_cast = None;
                    }
                }
            }
            Src::Adventure(k) => {
                self.players[p].adventure.remove(k);
                // One's commander on an Adventure is still the commander.
                let px = &mut self.players[p].px;
                if let Some(k) = px.commander_away.iter().position(|x| x.0 == idx) {
                    commander_slot = px.commander_away.remove(k).1;
                }
            }
            Src::Top => {
                let c = &self.players[p].cards[idx as usize];
                if !(c.is(T_CREATURE) && self.rules[p % 8] & R_CREATURES_FROM_TOP != 0) && !self.top_any(p) {
                    self.ext.later.cast_top |= 1 << (p % 8);
                }
                self.players[p].library.pop();
            }
            Src::Prepared(id) => {
                if let Some(i) = self.idx(id) {
                    self.perms[i].prepared = false;
                }
            }
        }
        // Additional costs: the sacrifice or discard (mana was paid with the rest), also
        // when the spell is cast without paying its mana cost (CR 118.9).
        {
            match extra {
                Some(ExtraPay::Sacrifice(id)) => {
                    // The player at the table says what they give up.
                    let types = match if back {
                        c.back.as_ref().and_then(|b| b.extra_cost.as_ref())
                    } else {
                        c.extra_cost.as_ref().or(c.kick_extra.as_deref())
                    } {
                        Some(ExtraCost::Sacrifice(t) | ExtraCost::SacrificeOrPay(t, _)) => *t,
                        _ => 0,
                    };
                    let pick = if self.is_human(p) && types != 0 {
                        let cands: Vec<usize> = (0..self.perms.len())
                            .filter(|&i| {
                                let x = &self.perms[i];
                                x.ctrl as usize == p
                                    && x.fits_types(types)
                            })
                            .collect();
                        let prompt = format!("{}: sacrifice which permanent?", c.name);
                        self.h_pick(p, &cands, &prompt, self.idx(id), false)
                    } else {
                        self.idx(id)
                    };
                    if let Some(i) = pick {
                        self.sacrifice(i);
                    }
                }
                Some(ExtraPay::Discard) => self.discard(p),
                _ => {}
            }
            if by_flashback && c.flashback_discard && !opts.free {
                self.discard(p);
            }
        }
        let gift = opts.gift && c.gift;
        if gift {
            if let Some(o) = self.h_choose_opponent(p, 0, false) {
                if c.abilities.iter().any(|a| has!(a.text, "gift a card")) {
                    self.draw(o, 1);
                } else {
                    self.make_item(o, "treasure");
                }
            }
        }
        let spell_types = if back {
            c.back.as_ref().map(|b| b.types).unwrap_or(T_SORCERY)
        } else {
            c.types
        };
        let probe_card = SimCard {
            types: spell_types,
            spell_targets: if back {
                c.back.as_ref().map_or(0, |b| b.spell_targets)
            } else {
                c.spell_targets
            },
            ..c.clone()
        };
        // "Instant and sorcery spells you control have split second" (Samut): while it's
        // being cast and resolved nobody answers with a spell or an ability.
        let split_second = spell_types & (T_INSTANT | T_SORCERY) != 0
            && self.perms.iter().any(|x| {
                x.ctrl as usize == p
                    && !x.blank
                    && !x.no_abilities
                    && x.card.is_some_and(|r| self.card(r).gives_split_second)
            });
        let outer_split = std::mem::replace(&mut self.ext.split_second, split_second);
        let outer = (self.casting, self.cur_x);
        self.casting = Some(((list as u8, idx), back));
        self.cur_x = x_paid;
        if spell_types & (T_INSTANT | T_SORCERY) != 0 {
            self.players[p].inst_sorc_this_turn =
                self.players[p].inst_sorc_this_turn.saturating_add(1);
        }
        self.ext.casting_from_hand = matches!(src, Src::Hand(_));
        self.ext.casting_prepared = matches!(src, Src::Prepared(_));
        self.on_cast(p, &probe_card);
        if let Some((o, _)) = helper {
            self.assisted(p, o);
        }
        self.ext.casting_from_hand = false;
        self.ext.casting_prepared = false;
        // "When you cast this spell, ..." on a permanent spell (Emrakul, the Exigent Doom:
        // untap all lands you control): a cast trigger, resolving before the spell - also
        // when the spell is then countered.
        if !back && c.is_permanent() {
            for (k, a) in c.abilities.iter().enumerate() {
                if matches!(a.trig, Trig::Spell)
                    && (a.text.starts_with("when you cast ~")
                        || a.text.starts_with("when you cast this spell"))
                {
                    self.pending.push(Pending {
                        ctrl: p as u8,
                        source: None,
                        card: (list as u8, idx),
                        back: false,
                        ability: k as u16,
                        snapshot: None,
                        subject: None,
                        teamwork,
                        gift: false,
                        from_graveyard,
                        kicked,
                        overloaded: false,
                        x,
                        cast: false,
                        that_player: None,
                        reflexive: false,
                    });
                }
            }
        }
        // For "whenever you cast a spell that targets ...": on while the spell's own
        // abilities choose its targets (`spell_target_chosen`).
        let watch = self.ext.cast_probe.clone().map(|probe| CastWatch {
            caster: p as u8,
            card: (list as u8, idx),
            back,
            probe,
            live: false,
            fired: Vec::new(),
        });
        if self.auditing() {
            self.audit_cast(p, src, (list, idx), back, &cost, x, opts, commander_slot);
        }
        // The spell is on the stack (CR 601.2a, 405.1): everything its resolution needs is
        // kept with it. Cast triggers go on the stack above the spell and resolve first,
        // every player's (APNAP) - before the spell resolves or the permanent enters
        // (CR 603.3).
        // "The next spell you cast this turn can't be countered" (Theorist's Proxy).
        let protected = self.players[p].px.next_uncounterable == self.ext.turn_no + 1;
        if protected {
            self.players[p].px.next_uncounterable = 0;
        }
        let on_stack = self.next_stack_id;
        self.next_stack_id += 1;
        self.stack.push(StackItem {
            id: on_stack,
            ctrl: p as u8,
            kind: StackKind::Spell(Box::new(SpellOnStack {
                ctrl: p,
                list,
                idx,
                back,
                src,
                offspring: opts.offspring,
                x,
                x_paid,
                kicked,
                overloaded,
                teamwork,
                gift,
                from_graveyard,
                commander_slot,
                hasty,
                sneak,
                goggles,
                must_target,
                watch,
                targets: None,
                spell_types,
                outer,
                outer_split,
                copy,
                protected,
            })),
        });
        self.announce_spell(on_stack);
        if self.ext.later.on && !back && c.cost.x && c.is_permanent() {
            self.mbc_x(p, Some(on_stack), None);
        }
        self.run_pending();
        self.sba();
        // A ward trigger above it may have countered it (CR 702.21a).
        if self.countered_by_ward(on_stack) {
            return true;
        }
        // A person playing along may stop to see each bot spell (the Play tab).
        if self
            .human
            .as_ref()
            .is_some_and(|h| h.seat != p && h.opts.stop_on_bot_spells)
        {
            let name = c.name.clone();
            self.checkpoint(format!("P{} casts {}", p, name));
        }
        // Opponents may counter it.
        // (Sphinx of the Final Word, Samut: instants and sorceries can't be countered.)
        let uncounterable = protected || self.uncounterable(p, c, spell_types);
        if self.ext.later.on {
            let card = (list as u8, idx);
            let s = later::Bluffed { id: on_stack, caster: p as u8, card, back, safe: uncounterable, gone: None };
            if self.bluff(s, spell_types) {
                return true;
            }
        }
        if !uncounterable && ai::respond_to_spell(self, p, (list as u8, idx), back) {
            if let Some(sp) = self.take_spell(on_stack) {
                self.ext.unresolved.push(on_stack);
                self.spell_countered(sp);
            }
            return true;
        }
        // Players get priority with the spell on the stack, the caster first (CR 117.3c):
        // the bots' hook (S5, off by default). Only for a spell alone on the stack, cast
        // outside any resolution. What a response sets off resolves before the player who
        // responded gets priority again.
        let mut from = p;
        for _ in 0..8 {
            if self.stack.len() != 1 || self.stack[0].id != on_stack || self.ext.resolving_depth != 0 {
                break;
            }
            let Some(actor) = self.bot_priority(priority::Window::Stack, from) else {
                break;
            };
            from = actor;
            self.run_pending();
            self.sba();
        }
        if self.countered_by_ward(on_stack) {
            return true;
        }
        match self.take_spell(on_stack) {
            Some(sp) => {
                let outer = std::mem::replace(&mut self.ext.not_resolving, false);
                let r = self.resolve_spell(sp);
                if std::mem::replace(&mut self.ext.not_resolving, outer) {
                    self.ext.unresolved.push(on_stack);
                }
                r
            }
            None => {
                self.ext.unresolved.push(on_stack);
                true
            }
        }
    }

    /// Step S3a: the spell `id`, just put on the stack, chooses its targets now (CR
    /// 601.2c) when its ability can (`compile::announce_slots`): an instant or sorcery with
    /// one spell ability, not overloaded. What targeting sets off happens here (ward,
    /// "whenever you cast a spell that targets", "becomes the target"); the targets are
    /// checked again when it resolves (`Game::stored_now`, CR 608.2b).
    fn announce_spell(&mut self, id: u32) {
        let Some(k) = self.stack.iter().rposition(|x| x.id == id) else {
            return;
        };
        let StackKind::Spell(sp) = &self.stack[k].kind else {
            return;
        };
        let (p, list, idx, back) = (sp.ctrl, sp.list, sp.idx, sp.back);
        let how = compile::CastAs {
            kicked: sp.kicked,
            gift: sp.gift,
            teamwork: sp.teamwork,
            from_graveyard: sp.from_graveyard,
        };
        let c: &'a SimCard = &self.players[list].cards[idx as usize];
        if sp.overloaded {
            return;
        }
        if !back && c.is(T_AURA) {
            self.announce_aura(id);
            return;
        }
        let Some(ab) = compile::announced_face_as(c, back, how) else {
            return;
        };
        // (A copy has the modes of the spell it copies, CR 707.10.)
        let modes = sp.targets.as_ref().and_then(|a| a.modes.clone());
        let slots = if ab.modes_announce { Some(Vec::new()) } else { announce_slots(ab) };
        let Some(slots) = slots else {
            return;
        };
        let ctx = resolve::Ctx {
            ctrl: p,
            src: None,
            snap: None,
            card: Some(c),
            card_ref: Some((list as u8, idx)),
            subject: None,
            text: &ab.text,
            until_eot: ab.until_eot,
            overload: false,
            card_restr: ab.card_restr,
            x: sp.x,
            paid: None,
            teamwork: sp.teamwork,
            about: None,
        };
        let (must_target, watch) = (sp.must_target, sp.watch.clone());
        let outer_watch = std::mem::replace(
            &mut self.ext.cast_watch,
            watch.map(|w| CastWatch { live: true, ..w }),
        );
        let outer_must = std::mem::replace(&mut self.ext.must_target, must_target);
        let outer_kicked = std::mem::replace(&mut self.ext.resolving_kicked, how.kicked);
        let oi = self.ext.announcing_id.replace(id);
        let card = ((list as u8, idx), back);
        let announced = if ab.modes_announce {
            self.announce_modes(&ctx, ab, modes, card)
        } else {
            self.announce_targets_of(&ctx, ab, &slots, card)
        };
        self.ext.announcing_id = oi;
        self.ext.must_target = outer_must;
        self.ext.resolving_kicked = outer_kicked;
        let watch = std::mem::replace(&mut self.ext.cast_watch, outer_watch);
        // (The stack may have grown above the spell; it is still there.)
        if let Some(k) = self.stack.iter().rposition(|x| x.id == id) {
            if let StackKind::Spell(sp) = &mut self.stack[k].kind {
                sp.targets = Some(announced);
                sp.watch = watch.map(|w| CastWatch { live: false, ..w });
            }
        }
    }

    /// Step S3a: an Aura spell targets what it will enchant (CR 303.4a), so it chooses as it
    /// is cast: the bot's pick (`ai::aura_target`) or the person's. Ward is paid and what
    /// targeting sets off waits on the stack above it (design 3.4). On resolution the
    /// target is checked again (`Game::aura_spell_target_legal`); an illegal target means
    /// the spell doesn't resolve (CR 608.3b).
    fn announce_aura(&mut self, id: u32) {
        let Some(k) = self.stack.iter().rposition(|x| x.id == id) else {
            return;
        };
        let StackKind::Spell(sp) = &self.stack[k].kind else {
            return;
        };
        let (p, card, watch) = (sp.ctrl, (sp.list as u8, sp.idx), sp.watch.clone());
        let pick = self.h_aura_target(p, card);
        let mut out = Announced {
            card,
            back: false,
            ..Default::default()
        };
        if let Some(t) = pick {
            let tid = self.perms[t].id;
            // (Logged like every other choice of target: `audit_targets`.)
            if self.log.is_some() || self.stats.is_some() {
                let cands: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| self.aura_spell_target_legal(p, card, &self.perms[i]))
                    .collect();
                let outer = std::mem::replace(&mut self.effect_kind, "aura");
                let harmful = self.card(card).harmful_aura;
                self.audit_targets(p, &[tid], harmful, &cands);
                self.effect_kind = outer;
            }
            // (Ward triggers: on the stack above the Aura spell, `Game::ward_target`.)
            let oa = std::mem::replace(&mut self.ext.announcing, true);
            let oi = self.ext.announcing_id.replace(id);
            out.warded = self.perms[t].ctrl as usize != p && !self.ward_target(p, t);
            (self.ext.announcing, self.ext.announcing_id) = (oa, oi);
            let outer_watch = std::mem::replace(
                &mut self.ext.cast_watch,
                watch.map(|w| CastWatch { live: true, ..w }),
            );
            let outer = std::mem::replace(&mut self.ext.announcing, true);
            self.spell_target_chosen(Some(tid), None);
            // "Whenever ~ becomes the target of a spell" (Ruric Thar): an Aura spell targets
            // too (CR 303.4a), as `choose_new` does for every other announced target.
            if let Some(i) = self.idx(tid) {
                let snap = self.perms[i].clone();
                self.actor = p as u8;
                self.emit_about(Ev::Targeted, snap.ctrl as usize, &snap);
            }
            self.ext.announcing = outer;
            let watch = std::mem::replace(&mut self.ext.cast_watch, outer_watch);
            out.slots.push_back(vec![tid]);
            if let Some(k) = self.stack.iter().rposition(|x| x.id == id) {
                if let StackKind::Spell(sp) = &mut self.stack[k].kind {
                    sp.watch = watch.map(|w| CastWatch { live: false, ..w });
                }
            }
        } else {
            out.slots.push_back(Vec::new());
        }
        if let Some(k) = self.stack.iter().rposition(|x| x.id == id) {
            if let StackKind::Spell(sp) = &mut self.stack[k].kind {
                sp.targets = Some(out);
            }
        }
    }

    /// Can the Aura spell `card` that player `p` is about to cast enchant anything (CR
    /// 303.4a, 601.2c)? `cast_plan`'s `targets_exist` asks the same of instants and
    /// sorceries; any other spell has nothing to check here.
    fn has_targets(&self, p: usize, card: CardRef) -> bool {
        !self.card(card).is(T_AURA)
            || self
                .perms
                .iter()
                .any(|h| self.aura_spell_target_legal(p, card, h))
    }

    /// Can `p` cast card `r`, or a copy of it, without paying as an ability resolves: has
    /// each target it requires a legal choice (CR 601.2c)? A counterspell needs a spell on
    /// the stack.
    pub(crate) fn free_cast_legal(&self, p: usize, r: CardRef) -> bool {
        let c = self.card(r);
        if c.is_permanent() {
            return self.has_targets(p, r);
        }
        let counters = c.abilities.iter().any(|a| {
            matches!(a.trig, Trig::Spell)
                && !a.modal
                && a.effects.contains(&crate::abilities::Effect::CounterSpell)
        });
        (!counters || self.stack.iter().any(|x| matches!(x.kind, StackKind::Spell(_))))
            && self.targets_exist(p, c, &c.abilities)
    }

    /// `free_cast_legal`, and the bot would find each target on the side it wants: not a
    /// removal spell with only our own creatures to take, or a pump with only theirs.
    pub(crate) fn free_cast_useful(&self, p: usize, r: CardRef) -> bool {
        let c = self.card(r);
        if !self.free_cast_legal(p, r) || ai::regrets(self, p, c) {
            return false;
        }
        if c.is_permanent() {
            return !c.is(T_AURA) || ai::aura_target(self, p, r).is_some();
        }
        let outer = self.ext.wanted_side.replace(true);
        let useful = self.targets_exist(p, c, &c.abilities);
        self.ext.wanted_side.set(outer);
        useful
    }

    /// An Aura spell whose target was chosen as it was cast: why it doesn't resolve, if it
    /// doesn't (ward unpaid, or the target gone or illegal now: CR 608.3b).
    fn aura_fails(&self, sp: &SpellOnStack) -> Option<&'static str> {
        let a = sp.targets.as_ref()?;
        let card = (sp.list as u8, sp.idx);
        if sp.back || !self.card(card).is(T_AURA) {
            return None;
        }
        if a.warded {
            return Some("the target's ward isn't paid: it's countered");
        }
        let legal = a
            .slots
            .front()
            .and_then(|ids| ids.first())
            .and_then(|&tid| self.idx(tid))
            .is_some_and(|i| self.aura_spell_target_legal(sp.ctrl, card, &self.perms[i]));
        (!legal).then_some("its target is gone or illegal: it doesn't resolve")
    }

    /// Takes the spell `id` off the stack: it resolves or is countered (CR 608.2n, 701.6a).
    /// It is the top object: whatever was put above it has resolved.
    fn take_spell(&mut self, id: u32) -> Option<SpellOnStack> {
        let k = self.stack.iter().rposition(|x| x.id == id)?;
        debug_assert_eq!(k + 1, self.stack.len(), "the spell is the top of the stack");
        match self.stack.remove(k).kind {
            StackKind::Spell(sp) => Some(*sp),
            StackKind::Ability(_) => None,
        }
    }

    /// A copy of a spell (CR 707.10), just put on top of the stack by `copy_spell_as`: it
    /// may choose new targets (announced like a cast spell's), then the players may answer
    /// it like any spell - a counterspell counters it - and it resolves. It isn't cast, so
    /// nothing "whenever you cast" sees it.
    pub(crate) fn drive_copy(&mut self, id: u32) {
        self.ext.mbc.copied = true;
        self.announce_spell(id);
        self.ext.mbc.copied = false;
        self.run_pending();
        self.sba();
        if self.countered_by_ward(id) {
            return;
        }
        let Some(k) = self.stack.iter().rposition(|x| x.id == id) else {
            return;
        };
        let StackKind::Spell(sp) = &self.stack[k].kind else {
            return;
        };
        let (p, card, back, types) = (sp.ctrl, (sp.list as u8, sp.idx), sp.back, sp.spell_types);
        let protected = sp.protected;
        let c: &'a SimCard = &self.players[card.0 as usize].cards[card.1 as usize];
        let safe = protected || self.uncounterable(p, c, types);
        if self.ext.later.on {
            let s = later::Bluffed { id, caster: p as u8, card, back, safe, gone: None };
            if self.bluff(s, types) {
                return;
            }
        }
        if !safe && ai::respond_to_spell(self, p, card, back) {
            if let Some(sp) = self.take_spell(id) {
                self.ext.unresolved.push(id);
                self.spell_countered(sp);
            }
            return;
        }
        match self.take_spell(id) {
            Some(sp) => {
                let outer = std::mem::replace(&mut self.ext.not_resolving, false);
                self.resolve_spell(sp);
                if std::mem::replace(&mut self.ext.not_resolving, outer) {
                    self.ext.unresolved.push(id);
                }
            }
            None => self.ext.unresolved.push(id),
        }
    }

    /// The spell `id`, back on top of the stack, was countered by an unpaid ward
    /// (`Game::resolve_ward`), or has left the stack: it leaves as a countered spell. True if
    /// it is no longer there to resolve.
    fn countered_by_ward(&mut self, id: u32) -> bool {
        let warded = match self.stack.last() {
            Some(StackItem { id: top, kind: StackKind::Spell(sp), .. }) if *top == id => {
                sp.targets.as_ref().is_some_and(|a| a.warded)
            }
            _ => !self.stack.iter().any(|x| x.id == id),
        };
        if !warded {
            return false;
        }
        self.ext.unresolved.push(id);
        if let Some(sp) = self.take_spell(id) {
            self.spell_countered(sp);
        }
        true
    }

    /// Can't this spell of `p`'s be countered? "~ can't be countered"; Sphinx of the Final
    /// Word, Samut: instants and sorceries can't be.
    pub(crate) fn uncounterable(&self, p: usize, c: &SimCard, spell_types: u16) -> bool {
        c.cant_be_countered
            || spell_types & (T_INSTANT | T_SORCERY) != 0
                && self.rules[p % 8] & R_SPELLS_UNCOUNTERABLE != 0
    }

    /// A countered spell leaves the stack for its owner's graveyard, or where the
    /// counterspell or the spell itself says (CR 701.6a).
    pub(crate) fn spell_countered(&mut self, sp: SpellOnStack) {
        self.spell_off_stack(sp, None);
    }

    /// Brazen Bluff: the spell `id` was exiled by its controller, or countered.
    fn bluffed_away(&mut self, id: u32, exiled: bool) {
        if let Some(sp) = self.take_spell(id) {
            self.ext.unresolved.push(id);
            self.spell_off_stack(sp, exiled.then_some(EXILED));
        }
    }

    /// The spell leaves the stack without resolving: countered (`why` None), or for the
    /// reason given (an Aura spell's illegal target, CR 608.3b).
    fn spell_off_stack(&mut self, sp: SpellOnStack, why: Option<&'static str>) {
        let SpellOnStack {
            ctrl: p,
            list,
            idx,
            src,
            commander_slot,
            spell_types,
            outer,
            outer_split,
            copy: sp_copy,
            ..
        } = sp;
        let c: &'a SimCard = &self.players[list].cards[idx as usize];
        if sp_copy {
            // A copy leaves no card behind (CR 707.10a).
            self.note(|| format!("  the copy of {} is countered (it ceases to exist)", c.name));
            self.ext.counter_how = None;
            self.run_pending();
            self.ext.countered_caster = None;
            (self.casting, self.cur_x) = outer;
            self.ext.split_second = outer_split;
            return;
        }
        {
            let to = if commander_slot > 0 {
                "command zone"
            } else {
                "graveyard"
            };
            // Bilbo's Gambit: back to its owner's hand. Thranduil's Decree: a permanent
            // spell is exiled, and the Decree's player may cast it for free.
            let how = if why.is_none() {
                self.ext.counter_how.take()
            } else {
                None
            };
            let permanent = spell_types & (T_INSTANT | T_SORCERY) == 0;
            let to = match how {
                Some((1, _)) => "hand",
                Some((2, _)) if permanent && commander_slot == 0 => "exile",
                _ if why == Some(EXILED) && commander_slot == 0 => "exile",
                _ => to,
            };
            match why {
                None => self.note(|| format!("  {} is countered (-> {})", c.name, to)),
                Some(why) => self.note(|| format!("  {} ({}) -> {}", c.name, why, to)),
            }
            match src {
                Src::Prepared(_) => {}
                _ if to == "hand" => self.players[list].hand.push(idx),
                _ if to == "exile" => {
                    self.players[list].exile.push(idx);
                    if why.is_none() {
                        let by = how.map_or(p, |h| h.1 as usize);
                        self.players[by].playable.push(Playable {
                            card: (list as u8, idx),
                            until: (u32::MAX, by as u8),
                            own_turn: false,
                            pay_life: false,
                            needs_type: None,
                            free: true,
                            needs_src: None,
                        });
                    }
                }
                _ if commander_slot > 0 => self.players[p].command.push((idx, commander_slot)),
                // An instant or sorcery cast from a graveyard (flashback, also when granted:
                // Sphinx of Forgotten Lore, Stingcaster Mage) is exiled when it leaves the
                // stack, countered or not.
                Src::Graveyard(_) if !permanent => self.players[p].exile.push(idx),
                _ => self.spell_to_graveyard(list, idx),
            }
            self.run_pending();
            self.ext.countered_caster = None;
            (self.casting, self.cur_x) = outer;
            self.ext.split_second = outer_split;
        }
    }

    /// The spell resolves (CR 608): a permanent spell enters the battlefield, an instant
    /// or sorcery does what it says and goes to its owner's graveyard (or where it says).
    fn resolve_spell(&mut self, mut sp: SpellOnStack) -> bool {
        let c = &self.players[sp.list].cards[sp.idx as usize];
        let safe = sp.protected || self.uncounterable(sp.ctrl, c, sp.spell_types);
        let outer = std::mem::replace(&mut self.ext.resolving_uncounterable, safe);
        self.offer_aura_redirect(&mut sp);
        let r = self.resolve_spell_inner(sp);
        self.ext.resolving_uncounterable = outer;
        r
    }

    fn resolve_spell_inner(&mut self, sp: SpellOnStack) -> bool {
        if let Some(why) = self.aura_fails(&sp) {
            self.ext.not_resolving = true;
            self.spell_off_stack(sp, Some(why));
            return true;
        }
        let SpellOnStack {
            ctrl: p,
            list,
            idx,
            back,
            src,
            offspring,
            x,
            x_paid,
            kicked,
            overloaded,
            teamwork,
            gift,
            from_graveyard,
            commander_slot,
            hasty,
            sneak,
            goggles,
            must_target,
            watch,
            targets,
            spell_types,
            outer,
            outer_split,
            copy,
            protected: _,
        } = sp;
        let c: &'a SimCard = &self.players[list].cards[idx as usize];
        self.ext.countered_caster = None;
        // The player at the table says what their Aura enchants, once (it attaches as it
        // enters, below).
        // (Announced: chosen as it was cast, `announce_aura`.)
        let announced_aura = targets
            .as_ref()
            .filter(|_| !back && c.is(T_AURA))
            .and_then(|a| a.slots.front().and_then(|ids| ids.first().copied()));
        let human_aura: Option<Option<u32>> = (!back
            && c.is(T_AURA)
            && announced_aura.is_none()
            && self.is_human(p))
        .then(|| {
                self.h_aura_target(p, (list as u8, idx))
                    .map(|t| self.perms[t].id)
            });
        let permanent = !back && c.is_permanent();
        if permanent {
            self.entering_x = x_paid;
            self.entering_kicked = kicked;
            self.ext.entering_cast = true;
            self.ext.entering_from_hand = matches!(src, Src::Hand(_));
            // A copy of a permanent spell becomes a token (CR 111.1, 707.12).
            let entered = if copy {
                self.enter_token_copy(p, (list as u8, idx))
            } else {
                self.enter_card(list, idx, p, commander_slot > 0)
            };
            self.ext.entering_cast = false;
            self.ext.entering_from_hand = false;
            if let Some(i) = entered {
                let r = (list as u8, idx);
                if matches!(src, Src::Graveyard(_)) && self.ext.later.finality_cast.contains(&r) {
                    self.perms[i].finality = true;
                }
                self.ext.later.finality_cast.retain(|x| *x != r);
            }
            self.ext.last_cast_perm = entered.map(|i| self.perms[i].id);
            let Some(i) = entered else {
                self.run_pending();
                self.sba();
                (self.casting, self.cur_x) = outer;
                self.ext.split_second = outer_split;
                return true;
            };
            let id = self.perms[i].id;
            if commander_slot > 0 {
                self.perms[i].commander = commander_slot;
            }
            if hasty {
                let ts = self.stamp();
                self.perms[i].grant_eot(HASTE, ts);
                self.recalc();
            }
            // Sneak: it enters tapped and attacking what the returned creature attacked
            // (CR 702.190b, 506.3a: it was never declared as an attacker).
            if let (Some(def), true) = (sneak, self.in_combat && self.perms[i].is_creature()) {
                self.perms[i].tapped = true;
                self.perms[i].attacking = true;
                self.ext.sneaked.push((id, def));
                // ("Defending player" means the player it attacks, CR 506.2.)
                if let Some(d) = self.def_player(def) {
                    self.ext.attack_def.push((id, d as u8));
                }
            }
            // ("Enters with X +1/+1 counters", "a divinity counter": see `enter_card`.)
            for pend in self.pending.iter_mut().filter(|x| x.source == Some(id)) {
                pend.teamwork = teamwork;
                pend.gift = gift;
                pend.kicked = kicked;
                pend.x = x;
            }
            // Auras attach as they enter.
            if let Some(tid) = announced_aura {
                // Ward was paid and the target checked (`aura_fails`) already.
                if let (Some(j), Some(_)) = (self.idx(id), self.idx(tid)) {
                    self.attach_aura(j, tid);
                }
            } else if c.is(T_AURA) {
                let target = match human_aura {
                    Some(t) => t.and_then(|tid| self.idx(tid)),
                    None => ai::aura_target(self, p, (list as u8, idx)),
                };
                if let Some(t) = target {
                    let tid = self.perms[t].id;
                    // An opponent's creature with ward: unpaid, the Aura spell is countered
                    // (it has nothing to enchant and goes to the graveyard).
                    let warded = self.perms[t].ctrl as usize != p && !self.pay_ward(p, t);
                    // An Aura spell targets what it will enchant.
                    let outer = std::mem::replace(
                        &mut self.ext.cast_watch,
                        watch.clone().map(|w| CastWatch { live: true, ..w }),
                    );
                    self.spell_target_chosen(Some(tid), None);
                    self.ext.cast_watch = outer;
                    if warded {
                        self.note(|| "  (the target's ward isn't paid: it's countered)".into());
                    } else if let Some(j) = self.idx(id) {
                        self.attach_aura(j, tid);
                    }
                }
            }
            if offspring && c.offspring.is_some() {
                if let Some(t) = self.new_token(p, p, Some((list as u8, idx)), Tok::Other) {
                    self.perms[t].base_p = 1;
                    self.perms[t].base_t = 1;
                    self.as_it_enters(t, p, (list as u8, idx));
                    self.after_enter(t);
                }
            }
        } else {
            let abilities: &'a [SimAbility] = if back {
                c.back
                    .as_ref()
                    .map(|b| b.abilities.as_slice())
                    .unwrap_or(&[])
            } else {
                &c.abilities
            };
            // "When you next cast an instant or sorcery spell this turn, copy that spell"
            // (Loki: mana value up to his power) and Pyromancer's Goggles.
            if spell_types & (T_INSTANT | T_SORCERY) != 0 && !copy {
                let mv = c.face_mv(back) + self.cur_x.unwrap_or(0).clamp(0, 100) as u8;
                // ("Mana value less than or equal to Loki's power": his power now, as the
                // spell is cast.)
                let fits = |g: &Self, e: &(u8, Option<u32>)| {
                    let limit = match e.1.and_then(|id| g.idx(id)) {
                        Some(i) => g.perms[i].p.max(0) as u8,
                        None => e.0,
                    };
                    mv <= limit
                };
                let modes = targets.as_ref().and_then(|a| a.modes.clone());
                let pos = (0..self.players[p].copy_next.len())
                    .find(|&k| fits(self, &self.players[p].copy_next[k]));
                if let Some(k) = pos {
                    self.players[p].copy_next.remove(k);
                    self.copy_spell_as(p, ((list as u8, idx), back), (x, kicked, overloaded), modes.clone());
                }
                if goggles.is_some() {
                    self.copy_spell_as(p, ((list as u8, idx), back), (x, kicked, overloaded), modes);
                }
            }
            for (k, a) in abilities.iter().enumerate() {
                // (A copy isn't cast: "when you cast ~" doesn't trigger for it, and its own
                // "copy it X times" isn't copied again: Photon Blast Barrage.)
                if copy
                    && (a.effects.contains(&crate::abilities::Effect::Copy)
                        || a.text.starts_with("when you cast this spell")
                        || a.text.starts_with("when you cast ~"))
                {
                    continue;
                }
                if matches!(a.trig, Trig::Spell)
                    || (back
                        && !matches!(a.trig, Trig::Static)
                        && !matches!(a.trig, Trig::Activated { .. }))
                {
                    self.pending.push(Pending {
                        ctrl: p as u8,
                        source: None,
                        card: (list as u8, idx),
                        back,
                        ability: k as u16,
                        snapshot: None,
                        subject: None,
                        teamwork,
                        gift,
                        from_graveyard,
                        kicked,
                        overloaded,
                        x,
                        cast: true,
                        that_player: None,
                        reflexive: false,
                    });
                }
            }
            self.ext.must_target = must_target;
            let outer_watch = std::mem::replace(&mut self.ext.cast_watch, watch);
            // (The spell's own ability takes its announced targets: `resolve_pending`.)
            let outer_targets = std::mem::replace(&mut self.ext.spell_targets, targets);
            // (`run_pending` keeps `not_resolving` set from the spell's targeted ability to
            // the rest of its abilities, CR 608.2b; that ability's stack entry is what is
            // recorded as not resolving, as before.)
            let outer_nr = self.ext.not_resolving;
            self.run_pending();
            // (None of its targets was legal: it didn't resolve, so nothing it says about
            // itself happens either.)
            let fizzled = std::mem::replace(&mut self.ext.not_resolving, outer_nr);
            self.ext.spell_targets = outer_targets;
            self.ext.cast_watch = outer_watch;
            self.ext.must_target = 0;
            if (c.is(T_INSTANT | T_SORCERY) || back) && !copy {
                self.players[p].last_spell = Some(((list as u8, idx), back));
            }
            // Where the card goes. (A copy has none: it ceases to exist, CR 707.10a.)
            let kind = c.back.as_ref().map(|b| b.kind);
            match src {
                _ if copy => {}
                Src::Prepared(_) => {}
                // On an Adventure only if it resolved (CR 716.3d); otherwise the graveyard
                // (CR 608.2b).
                _ if back && kind == Some(BackKind::Adventure) && !fizzled && list == p => {
                    self.players[p].adventure.push(idx);
                    if commander_slot > 0 {
                        // (Its owner may put it into the command zone: `commanders_away`.)
                        self.players[p].px.commander_away.push((idx, commander_slot, false));
                    }
                }
                Src::Graveyard(_) => self.players[p].exile.push(idx),
                _ if commander_slot > 0 => self.players[p].command.push((idx, commander_slot)),
                // "Exile ~." as the spell's last line (Finale of Revelation) or last sentence
                // (Worlds Within Worlds): not to the graveyard.
                _ if !fizzled && abilities.iter().any(|a| {
                    let text = a.text.trim_end_matches('.');
                    matches!(a.trig, Trig::Spell)
                        && (text == "exile ~" || text.ends_with(". exile ~"))
                }) =>
                {
                    self.players[list].exile.push(idx)
                }
                _ => self.spell_to_graveyard(list, idx),
            }
        }
        // Only now state-based actions, then the triggers (CR 608.2m, 704.3): an instant that
        // is the first in a graveyard makes Tarmogoyf bigger before its damage counts.
        self.sba();
        self.run_pending();
        self.sba();
        (self.casting, self.cur_x) = outer;
        self.ext.split_second = outer_split;
        true
    }

    /// Token copies made "with haste and 'at the beginning of the end step, sacrifice this
    /// token'" go at the beginning of the end step.
    pub(crate) fn sacrifice_end_step_tokens(&mut self) {
        let doomed: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| x.sac_at_end)
            // ("If you don't control a planeswalker, sacrifice this creature": Face Yourself.)
            .filter(|x| {
                !self.ext.sac_unless_walker.contains(&x.id)
                    || !self
                        .perms
                        .iter()
                        .any(|y| y.ctrl == x.ctrl && y.is(T_PLANESWALKER))
            })
            .map(|x| x.id)
            .collect();
        for id in doomed {
            if let Some(i) = self.idx(id) {
                self.sacrifice(i);
            }
        }
        // "Exile it at the beginning of the next end step" (Vindictive Triumph).
        for id in std::mem::take(&mut self.ext.exile_at_end) {
            if let Some(i) = self.idx(id) {
                self.leave(i, Zone::Exile, false);
            }
        }
    }

    /// The planeswalker of player `p` that activates a loyalty ability granted to their
    /// planeswalkers ('Planeswalkers you control have "[-4]: ..."'): one that hasn't used a
    /// loyalty ability this turn and can pay, the one with the most loyalty.
    pub fn loyalty_host(&self, p: usize, n: i8) -> Option<usize> {
        (0..self.perms.len())
            .filter(|&i| self.can_host(p, i, n))
            .max_by_key(|&i| self.perms[i].loyalty)
    }

    /// Can permanent `i` of player `p` pay for a granted loyalty ability with cost `n`: a
    /// planeswalker they control that hasn't used a loyalty ability this turn and has the
    /// loyalty.
    pub fn can_host(&self, p: usize, i: usize, n: i8) -> bool {
        let x = &self.perms[i];
        x.ctrl as usize == p
            && x.is(T_PLANESWALKER)
            && x.loyalty_turn != self.ext.turn_no + 1
            && x.loyalty + n as i16 >= 0
    }

    /// The loyalty abilities other permanents of planeswalker `perm`'s controller grant it
    /// ('Planeswalkers you control have "[+2]: ..."', Sanctum Lurker): each as (the granting
    /// permanent's id, its ability index). The planeswalker has them, so the
    /// table lists them on it.
    pub fn granted_loyalty(&self, perm: &Perm) -> Vec<(u32, usize)> {
        if !perm.is(T_PLANESWALKER) || perm.no_abilities || perm.blank {
            return Vec::new();
        }
        let mut out = Vec::new();
        for y in &self.perms {
            if y.ctrl != perm.ctrl || y.id == perm.id || y.is(T_PLANESWALKER) {
                continue;
            }
            for (j, a) in self.abilities_of(y).iter().enumerate() {
                if matches!(a.trig, Trig::Loyalty(_)) {
                    out.push((y.id, j));
                }
            }
        }
        out
    }

    /// The kinds of permanent an activated "sacrifice a ..." cost takes.
    fn sac_types(text: &str) -> u16 {
        let text = Txt(text);
        // "Sacrifice an artifact or creature" (Kingpin's Enforcers, Gollum the Abandoned),
        // "sacrifice another creature or planeswalker" (Loot, the Anomaly): either kind.
        let either = text
            .split("sacrifice ")
            .nth(1)
            .map(|r| r.split([':', ',', '.']).next().unwrap_or(""))
            .filter(|ph| ph.contains(" or "))
            .map(|ph| {
                [
                    ("artifact", T_ARTIFACT),
                    ("creature", T_CREATURE),
                    ("planeswalker", T_PLANESWALKER),
                    ("enchantment", T_ENCHANTMENT),
                    ("land", T_LAND),
                ]
                .iter()
                .filter(|(w, _)| ph.split_whitespace().any(|x| x == *w))
                .fold(0, |m, (_, t)| m | t)
            })
            .filter(|&m: &u16| m != 0 && !text.contains("or discard"));
        if let Some(m) = either {
            m
        } else if text.contains("sacrifice a creature")
            || text.contains("sacrifice another creature")
        {
            T_CREATURE
        } else if text.contains("sacrifice an artifact")
            || text.contains("sacrifice another artifact")
        {
            T_ARTIFACT
        } else if text.contains("sacrifice a land") {
            T_LAND
        } else {
            T_NONLAND
        }
    }

    /// What an activated "sacrifice a ..." cost is paid with: the bot's fodder, or the
    /// permanent the player at the table gives up.
    fn h_sac_cost(&self, p: usize, src_id: u32, text: &str) -> Option<usize> {
        let bot = self.sac_fodder(p, src_id, text)?;
        if !self.is_human(p) || text.contains("sacrifice an equipment attached to") {
            return Some(bot);
        }
        let kind = text
            .split("sacrifice another ")
            .nth(1)
            .and_then(|r| r.split([' ', ':', ',', '.']).next())
            .filter(|k| {
                self.perms
                    .iter()
                    .any(|x| x.id == src_id && x.subtypes.iter().any(|s| s == k))
            });
        let types = Self::sac_types(text);
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                x.ctrl as usize == p
                    && x.id != src_id
                    && match kind {
                        Some(k) => x.subtypes.iter().any(|s| s == k),
                        None => x.fits_types(types),
                    }
            })
            .collect();
        if !cands.contains(&bot) {
            return Some(bot);
        }
        self.h_pick(
            p,
            &cands,
            "Sacrifice which permanent for the cost?",
            Some(bot),
            false,
        )
        .or(Some(bot))
    }

    /// The fodder an activated "sacrifice a ..." cost would use.
    /// `sac_fodder` for the AI's valuation: what a "sacrifice another ..." cost would take.
    pub(crate) fn sac_fodder_pub(&self, p: usize, src_id: u32, text: &str) -> Option<usize> {
        self.sac_fodder(p, src_id, text)
    }

    fn sac_fodder(&self, p: usize, src_id: u32, text: &str) -> Option<usize> {
        // "Sacrifice an Equipment attached to ~" (Ronin): only that Equipment will do.
        if text.contains("sacrifice an equipment attached to") {
            return self.perms.iter().position(|x| {
                x.ctrl as usize == p && x.is(T_EQUIPMENT) && x.attached == Some(src_id)
            });
        }
        let types = Self::sac_types(text);
        // "Sacrifice another Goblin" (on a Goblin): only another permanent of that kind.
        if let Some(kind) = text
            .split("sacrifice another ")
            .nth(1)
            .and_then(|r| r.split([' ', ':', ',', '.']).next())
            .filter(|k| {
                self.perms
                    .iter()
                    .any(|x| x.id == src_id && x.subtypes.iter().any(|s| s == k))
            })
        {
            let person = self.is_human(p);
            return (0..self.perms.len())
                .filter(|&i| {
                    let x = &self.perms[i];
                    x.ctrl as usize == p
                        && x.id != src_id
                        && (x.commander == 0 || person)
                        && x.subtypes.iter().any(|s| s == kind)
                })
                .min_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)));
        }
        // (A bot keeps what is worth more than the ability; the player at the table may give
        // up anything legal, `h_sac_cost`, so the ability is offered then too.)
        ai::fodder(self, p, types, src_id).or_else(|| {
            (0..self.perms.len())
                .filter(|_| self.is_human(p))
                .filter(|&i| {
                    let x = &self.perms[i];
                    x.ctrl as usize == p && x.id != src_id && x.fits_types(types)
                })
                .min_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)))
        })
    }

    /// "Sacrifice an artifact or discard a (nonland) card": the cheaper of the two - Ok(the
    /// permanent `fodder` to sacrifice) or Err(the hand slot to discard); None if neither can be
    /// paid.
    pub fn sac_or_discard(
        &self,
        p: usize,
        fodder: Option<usize>,
        nonland: bool,
    ) -> Option<Result<usize, usize>> {
        let pl = &self.players[p];
        let worth = |h: usize| ai::card_worth(self, p, &pl.cards[pl.hand[h] as usize]);
        let card = (0..pl.hand.len())
            .filter(|&h| !nonland || !pl.cards[pl.hand[h] as usize].is(T_LAND))
            .min_by(|&a, &b| worth(a).total_cmp(&worth(b)));
        match (fodder, card) {
            (Some(i), Some(h)) if ai::perm_value(self, i) * 0.8 > worth(h) => Some(Err(h)),
            (Some(i), _) => Some(Ok(i)),
            (None, Some(h)) => Some(Err(h)),
            (None, None) => None,
        }
    }

    /// Discards the card in hand slot `h` (a cost: the player picked it).
    pub fn discard_slot(&mut self, p: usize, h: usize) {
        let c = self.players[p].hand.remove(h);
        if self.log.is_some() {
            let name = self.players[p].cards[c as usize].name.clone();
            let tag = self.cause_tag();
            self.note(|| format!("  P{} discards {}{}", p, name, tag));
        }
        self.put_discarded(p, c);
    }

    /// The mana an activated ability needs now (None if it can't be activated).
    pub fn activation_cost(&self, p: usize, i: usize, k: usize) -> Option<Mana> {
        self.activation_plan(p, i, k).map(|c| c.0)
    }

    /// Permanents `p` would tap for a "tap N untapped artifacts / Elves you control" cost.
    fn tap_helpers(&self, p: usize, src_id: u32, e: &ActCost) -> Vec<u32> {
        // The equipped creature's {T} (Fishing Pole): untapped, and not summoning sick.
        if e.tap_host {
            let host = self
                .idx(src_id)
                .and_then(|i| self.perms[i].attached)
                .and_then(|h| self.idx(h))
                .filter(|&h| {
                    let x = &self.perms[h];
                    x.ctrl as usize == p && !x.tapped && (!x.sick || x.has(HASTE))
                });
            return host.map(|h| self.perms[h].id).into_iter().collect();
        }
        let mut c: Vec<&Perm> = self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == p && Self::taps_for(x, src_id, e))
            .collect();
        if e.station {
            // (0 power adds nothing, but may be tapped for it.)
            let best = ai::station_pick(self, p, src_id).map(|(_, id)| id);
            let least = || c.iter().max_by_key(|x| x.p.max(0)).map(|x| x.id);
            return best.or_else(least).into_iter().collect();
        }
        // Spare the mana makers and the biggest attackers.
        c.sort_by_key(|x| (x.card.is_some_and(|r| self.card(r).mana_ability), x.p + x.t));
        c.iter().take(e.tap_others as usize).map(|x| x.id).collect()
    }

    /// May `x` be tapped for the cost `e` of an ability of `src_id`?
    fn taps_for(x: &Perm, src_id: u32, e: &ActCost) -> bool {
        (x.id != src_id || e.tap_source_too)
            && !x.tapped
            && (x.is(e.tap_types) || e.tap_types & T_CREATURE != 0 && x.is_creature())
            && (!e.tap_artifact_creatures || x.is(T_ARTIFACT))
            && e.tap_subtype
                .as_ref()
                .is_none_or(|s| x.subtypes.iter().any(|t| t == s))
    }

    /// `tap_helpers`, or the permanents the player at the table taps for the cost.
    fn h_tap_helpers(&self, p: usize, src_id: u32, e: &ActCost) -> Vec<u32> {
        let bot = self.tap_helpers(p, src_id, e);
        if !self.is_human(p) || bot.is_empty() || e.tap_host {
            return bot;
        }
        let cands: Vec<usize> = (0..self.perms.len())
            .filter(|&i| self.perms[i].ctrl as usize == p && Self::taps_for(&self.perms[i], src_id, e))
            .collect();
        if cands.len() <= bot.len() {
            return bot;
        }
        let ai_picks: Vec<usize> = bot.iter().filter_map(|&id| self.idx(id)).collect();
        let n = bot.len();
        self.h_pick_n(
            p,
            &cands,
            &format!("Tap which {} permanent(s) for the cost?", n),
            &ai_picks,
            n,
            n,
        )
        .into_iter()
        .map(|i| self.perms[i].id)
        .collect()
    }

    /// `gy_cost`, or the graveyard cards the player at the table exiles for the cost.
    fn h_gy_cost(&self, p: usize, e: &ActCost, skip: Option<usize>) -> Option<Vec<usize>> {
        let bot = self.gy_cost(p, e, skip)?;
        if !self.is_human(p) || e.black_pips > 0 || bot.is_empty() {
            return Some(bot);
        }
        let pl = &self.players[p];
        let mut left: Vec<usize> = (0..pl.graveyard.len())
            .filter(|&k| Some(k) != skip)
            .filter(|&k| !e.exile_creatures || pl.cards[pl.graveyard[k] as usize].is(T_CREATURE))
            .collect();
        if left.len() <= bot.len() {
            return Some(bot);
        }
        let mut out = Vec::new();
        for &suggested in &bot {
            let Some(k) = self.h_card(
                p,
                p,
                human::Pile::Graveyard,
                &left,
                "Exile which card from your graveyard for the cost?",
                Some(suggested).filter(|k| left.contains(k)),
                false,
            ) else {
                return Some(bot);
            };
            left.retain(|&x| x != k);
            out.push(k);
        }
        Some(out)
    }

    /// Graveyard cards a cost would exile ("exile another creature card from your graveyard",
    /// "black cards with fifteen or more black mana symbols"), not counting graveyard slot
    /// `skip` (the card using the ability). None if there aren't enough.
    fn gy_cost(&self, p: usize, e: &ActCost, skip: Option<usize>) -> Option<Vec<usize>> {
        let pl = &self.players[p];
        let ok = |k: &usize| Some(*k) != skip;
        if e.black_pips > 0 {
            let mut out = Vec::new();
            let mut pips = 0u32;
            for k in (0..pl.graveyard.len()).filter(ok) {
                let b = pl.cards[pl.graveyard[k] as usize].cost.pips[2] as u32;
                if b > 0 {
                    out.push(k);
                    pips += b;
                }
                if pips >= e.black_pips as u32 {
                    return Some(out);
                }
            }
            return None;
        }
        if e.exile_cards == 0 {
            return Some(Vec::new());
        }
        let mut cands: Vec<usize> = (0..pl.graveyard.len())
            .filter(ok)
            .filter(|&k| !e.exile_creatures || pl.cards[pl.graveyard[k] as usize].is(T_CREATURE))
            .collect();
        // The least useful cards go.
        cands.sort_by(|&a, &b| {
            let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
            v(a).partial_cmp(&v(b)).unwrap()
        });
        (cands.len() >= e.exile_cards as usize)
            .then(|| cands.into_iter().take(e.exile_cards as usize).collect())
    }

    /// Exiles graveyard cards at these slots.
    fn exile_from_graveyard(&mut self, p: usize, mut slots: Vec<usize>) {
        if slots.is_empty() {
            return;
        }
        slots.sort_unstable();
        self.ext.exiled_for_cost.clear();
        for k in slots.into_iter().rev() {
            if k < self.players[p].graveyard.len() {
                let c = self.players[p].graveyard.remove(k);
                self.players[p].exile.push(c);
                self.ext.exiled_for_cost.push(c);
            }
        }
        self.emit(Ev::LeavesGraveyard, p, None);
    }

    /// The X to pay for an ability with {X} in its cost, given the rest of its mana.
    fn choose_x(&self, p: usize, i: usize, ab: &SimAbility, fixed: u32, xs: u8) -> Option<i32> {
        let spare = self.mana_available(p).saturating_sub(fixed);
        let most = (spare / xs.max(1) as u32).min(12) as i32;
        // (Jet Collector: the best creature card it can pay for.)
        if ab.text.contains("mana value x from your graveyard") {
            if let Some(x) = self.ext.mbc.x_wanted {
                return (x <= most).then_some(x);
            }
            let pl = &self.players[p];
            let cards = pl.graveyard.iter().map(|&c| &pl.cards[c as usize]);
            let best = cards.filter(|c| c.is(T_CREATURE) && c.mv as i32 <= most).max_by(|a, b| a.value.total_cmp(&b.value));
            return best.map(|c| c.mv as i32);
        }
        if has!(ab.text, "mana value x") {
            // Steel Hellkite: the mana value that destroys the most of the players it hit.
            let hit = self.perms[i].hit_turn;
            let mut best: Option<(f32, i32)> = None;
            for v in 0..=most {
                let gain: f32 = (0..self.perms.len())
                    .filter(|&i| {
                        let y = &self.perms[i];
                        !y.is(T_LAND)
                            && ai::perm_mv(self, y) as i32 == v
                            && hit & (1 << y.ctrl.min(7)) != 0
                    })
                    .map(|i| ai::perm_value(self, i))
                    .sum();
                if gain > 0.0 && best.is_none_or(|b| gain > b.0) {
                    best = Some((gain, v));
                }
            }
            return best.map(|b| b.1);
        }
        (most >= 1).then_some(most)
    }

    /// The mana an activated ability needs now and the X it pays (None if it can't be
    /// activated: a cost can't be paid, it's used up, or its "activate only if" fails).
    pub fn activation_plan(&self, p: usize, i: usize, k: usize) -> Option<(Mana, Option<i32>)> {
        let x = &self.perms[i];
        if x.ctrl as usize != p && !self.open_to_all(x) {
            return None;
        }
        let ab = self.ability_at(x, k)?;
        // (Jeweled Amulet: "activate only if there are no charge counters on ~".)
        if x.other_counters > 0 && self.ext.later.on && ab.text.contains(": charge ~ with the mana spent") {
            return None;
        }
        if ab.from_graveyard {
            return None; // used from the graveyard only
        }
        // Yuriko, Blade of the Mighty: no abilities during combat (mana abilities are paid
        // from `sources`, not activated here).
        if self.combat_lock() {
            return None;
        }
        // Sorcerous Spyglass naming this card.
        if self.rule_anywhere(R_NAMES_CARD) && self.named_shut(x) {
            return None;
        }
        match &ab.trig {
            Trig::Activated {
                mana,
                cost,
                tap,
                sac_other,
                discard,
                life,
                extra,
                ..
            } => {
                let adds_mana = ab
                    .effects
                    .iter()
                    .any(|e| matches!(e, crate::abilities::Effect::AddMana(_)));
                if adds_mana && *tap && *mana == 0 && extra.tap_others == 0 {
                    return None; // mana abilities are used as mana sources
                }
                // Filters ("{1}, {T}: Add one mana of any color", Baxter Building's "{4},
                // {T}: Add four mana"): nothing gained by activating them on their own.
                if adds_mana
                    && *mana > 0
                    && ab
                        .effects
                        .iter()
                        .all(|e| matches!(e, crate::abilities::Effect::AddMana(_)))
                {
                    return None;
                }
                // Abilities that work from the graveyard or the hand, not the battlefield.
                if extra.from_graveyard || extra.from_hand || ab.graveyard_only() {
                    return None;
                }
                let sick = x.is_creature()
                    && x.sick
                    && !x.has(HASTE)
                    && self.rules[p % 8] & R_ABILITIES_HASTE == 0;
                if *tap && (x.tapped || sick) {
                    return None;
                }
                if extra.sac_or_discard {
                    let fodder = self.sac_fodder(p, x.id, &ab.text);
                    if self
                        .sac_or_discard(p, fodder, extra.discard_nonland)
                        .is_none()
                    {
                        return None;
                    }
                } else {
                    if *sac_other && self.sac_fodder(p, x.id, &ab.text).is_none() {
                        return None;
                    }
                    if *discard && self.discard_for_cost(p, &ab.text).is_none() {
                        return None;
                    }
                }
                if *life as i32 >= self.players[p].life {
                    return None;
                }
                if ab.once && x.powered {
                    return None;
                }
                // "Harness ~": once harnessed, it stays so.
                if x.powered && has!(ab.text, ": harness ~") {
                    return None;
                }
                // "Activate only during your turn" (Snowslope Hunter, M.O.D.O.K.) and "only as
                // a sorcery" (CR 602.5d, 307.5): never on another player's turn.
                // Sorcery timing also needs a main phase and an empty stack (CR 307.1).
                if self.active != p && has!(ab.text, "activate only during your turn")
                    || has!(ab.text, "only as a sorcery") && !self.sorcery_timing(p)
                {
                    return None;
                }
                if ab.once_per_turn && k < 32 && x.fired & (1 << k) != 0 {
                    return None;
                }
                // No limit in the rules: a loop guard only. Abilities that cost mana or a tap
                // limit themselves; free ones stop at 3 a turn.
                let free = !*tap && cost.total() == 0 && extra.x == 0 && !extra.station;
                if x.activations >= if free { 3 } else { 20 } {
                    return None;
                }
                if extra.remove > 0 {
                    let have = if extra.remove_plus {
                        x.counters
                    } else {
                        x.other_counters
                    };
                    if have < extra.remove as i16 {
                        return None;
                    }
                }
                if extra.remove_among > 0 && self.counters_among_creatures(p) < extra.remove_among as i32 {
                    return None;
                }
                if extra.tap_others > 0
                    && self.tap_helpers(p, x.id, extra).len() < extra.tap_others as usize
                    || extra.tap_host && self.tap_helpers(p, x.id, extra).is_empty()
                {
                    return None;
                }
                // "Activate only if ~ attacked this turn": this creature, not just any of
                // its controller's (boast, Baron Helmut Zemo).
                if extra.boast && !x.attacked_turn {
                    return None;
                }
                self.gy_cost(p, extra, None)?;
                // An ability with a target needs a legal one (CR 602.2b).
                if !self.ability_targets_exist(p, x.card.map(|r| self.card(r)), Some(x.id), ab) {
                    return None;
                }
                // "Target creature you control that's attacking alone" (Crowd of True
                // Believers): the only attacker.
                if has!(
                    ab.text,
                    "target creature you control that's attacking alone"
                ) && self.perms.iter().filter(|y| y.attacking).count() != 1
                {
                    return None;
                }
                // "Activate only if ..." (Boast: only if it attacked this turn).
                if has!(ab.text, "activate only if") && !self.cond_holds(&ab.cond, p, Some(i)) {
                    return None;
                }
                // "Remove any number of +1/+1 counters": all of them, X = how many.
                let mut x_paid = extra.remove_all.then_some(if extra.remove_plus {
                    x.counters as i32
                } else {
                    x.other_counters as i32
                });
                // Coloured symbols must be paid with mana of their colours (CR 602.2b).
                let mut cost = *cost;
                if extra.x > 0 {
                    let v = self.choose_x(p, i, ab, *mana as u32, extra.x)?;
                    cost = cost.plus_generic(v as u32 * extra.x as u32);
                    x_paid = Some(v);
                }
                // "This ability costs {1} less to activate for each Equipment you control"
                // (The Lonely Mountain).
                if let Some(n) = has!(ab.text, "this ability costs {1} less to activate for each ")
                    .then(|| {
                        ab.text
                            .split("this ability costs {1} less to activate for each ")
                            .nth(1)
                    })
                    .flatten()
                    .and_then(|what| self.count_of(p, Some(x.id), what))
                {
                    cost = cost.minus_generic(n.max(0) as u32);
                }
                // "This ability costs {X} less to activate, where X is the number of ..."
                // (Suus Mahna Practitioner).
                if has!(ab.text, "this ability costs {x} less to activate, where x is ") {
                    let what = ab.text.split("less to activate, where x is ").nth(1).unwrap_or("");
                    if let Some(n) = self.count_of(p, Some(x.id), what) {
                        cost = cost.minus_generic(n.max(0) as u32);
                    }
                }
                // "This ability costs {1} less to activate if it targets a creature with
                // power 3 or less" (Raft Security Officer): the target is chosen as it
                // resolves, so only when every creature it could be aimed at is that small.
                if let Some(rest) = has!(
                    ab.text,
                    "less to activate if it targets a creature with power "
                )
                .then(|| {
                    ab.text
                        .split("less to activate if it targets a creature with power ")
                        .nth(1)
                })
                .flatten()
                {
                    let n = rest
                        .split_whitespace()
                        .next()
                        .and_then(|w| w.parse::<i16>().ok());
                    let less = ab
                        .text
                        .split("this ability costs {")
                        .nth(1)
                        .and_then(|r| r.split('}').next())
                        .and_then(|d| d.parse::<u32>().ok());
                    let mut theirs = self
                        .perms
                        .iter()
                        .filter(|y| y.ctrl as usize != p && y.is_creature())
                        .peekable();
                    if let (Some(n), Some(less), true) = (n, less, theirs.peek().is_some()) {
                        if theirs.all(|y| y.p <= n) {
                            cost = cost.minus_generic(less);
                        }
                    }
                }
                Some((cost, x_paid))
            }
            Trig::PowerUp(full) => {
                // (Kang's extra turn: "power-up abilities can't be activated".)
                if x.powered || self.players[p].no_powerups {
                    return None;
                }
                // The turn it entered, the cost is reduced by the permanent's mana cost:
                // its coloured pips come off matching pips, the rest off generic.
                let mut cost = *full;
                // "If it entered this turn" - this turn, not this round.
                if x.entered_turn {
                    if let Some(r) = x.card {
                        let own = self.card(r).cost;
                        let mut spare = own.generic as u32;
                        for i in 0..5 {
                            let off = own.pips[i].min(cost.pips[i]);
                            cost.pips[i] -= off;
                            spare += (own.pips[i] - off) as u32;
                        }
                        cost = cost.minus_generic(spare);
                    }
                }
                // "Power-up abilities of other creatures you control cost {3} less" (Hulk).
                let less: u32 = self
                    .perms
                    .iter()
                    .filter(|y| y.ctrl as usize == p && y.id != x.id)
                    .filter_map(|y| y.card)
                    .map(|r| self.card(r).power_up_less as u32)
                    .sum();
                let mut cost = cost.minus_generic(less);
                // "Power-up — {X}{U}{U}: put X +1/+1 counters": X is chosen and paid (CR
                // 107.3), and at least 1 (nothing is gained with X = 0).
                if cost.x {
                    cost.x = false;
                    let v = self.choose_x(p, i, ab, cost.total(), 1)?;
                    return Some((cost.plus_generic(v as u32), Some(v)));
                }
                Some((cost, None))
            }
            // 'Planeswalkers you control have "[-4]: ..."' (Way of the Wildspeaker): on the
            // granting permanent; one of its controller's planeswalkers pays.
            Trig::Loyalty(n) if !x.is(T_PLANESWALKER) => {
                self.loyalty_host(p, *n)?;
                Some((Mana::default(), None))
            }
            Trig::Loyalty(n) => {
                if x.loyalty_turn == self.ext.turn_no + 1 || x.loyalty + (*n as i16) < 0 {
                    return None;
                }
                // "[0]: ... Activate only if there are twenty-five or more loyalty counters
                // among Jaces you control."
                if has!(ab.text, "activate only if") && !self.cond_holds(&ab.cond, p, Some(i)) {
                    return None;
                }
                Some((Mana::default(), None))
            }
            _ => None,
        }
    }

    /// Are permanent `x`'s activated abilities shut off by a Sorcerous Spyglass naming it?
    pub fn named_shut(&self, x: &Perm) -> bool {
        let Some(name) = x.card.map(|r| &self.card(r).name) else {
            return false;
        };
        self.name_shut(name)
    }

    /// Does a Sorcerous Spyglass name this card name? Its abilities stop wherever the
    /// source is: on the battlefield, in a graveyard, in a hand (cycling).
    pub fn name_shut(&self, name: &str) -> bool {
        self.rule_anywhere(R_NAMES_CARD)
            && self.perms.iter().any(|y| {
                y.named.is_some_and(|r| self.card(r).name == name)
                    && self.perm_rules(y) & R_NAMES_CARD != 0
            })
    }

    /// Activates ability `k` of permanent `id` (paying all its costs). False if it couldn't.
    pub fn activate(&mut self, p: usize, id: u32, k: usize) -> bool {
        self.activate_via(p, id, k, None)
    }

    /// `activate`, with the planeswalker `host` paying for a loyalty ability that permanent
    /// `id` grants to its controller's planeswalkers (Sanctum Lurker: the player picked
    /// "Jace: [+2]: ..." on the table). Without a host (or one that can't pay), the engine
    /// picks one (`loyalty_host`).
    pub fn activate_via(&mut self, p: usize, id: u32, k: usize, host: Option<u32>) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let cause = match (self.perms[i].card, self.perms[i].tok) {
            (Some(r), Tok::None | Tok::Creature | Tok::Other) => audit::Cause::Card(r, p as u8),
            _ => audit::Cause::Token(p as u8),
        };
        if cfg!(debug_assertions) && !self.ability_at(&self.perms[i], k).is_some_and(ai::mana_only) {
            self.check_may_respond(p);
        }
        let name = self.stats.is_some().then(|| self.perm_name(&self.perms[i]));
        let outer = std::mem::replace(&mut self.cause, cause);
        let ok = self.activate_inner(p, id, k, host);
        self.cause = outer;
        if let (true, Some(name), Some(s)) = (ok, name, self.stats.as_mut()) {
            s.cards.push(audit::CardEvent::Activate {
                seat: p as u8,
                name,
                ability: k as u8,
            });
        }
        ok
    }

    fn activate_inner(&mut self, p: usize, id: u32, k: usize, host: Option<u32>) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let mut klingon = false;
        if self.ext.later.on {
            self.mbc_pick_x(p, i, k);
        }
        let plan = self.activation_plan(p, i, k);
        self.ext.mbc.x_wanted = None;
        let Some((cost, x_paid)) = plan else {
            return false;
        };
        // A {T} cost taps the source itself: it can't also tap for mana to pay the rest
        // ("{4}, {T}: Draw a card" on Baxter Building needs four other mana).
        let taps = matches!(
            self.ability_at(&self.perms[i], k).map(|a| &a.trig),
            Some(Trig::Activated { tap: true, .. })
        );
        let was_tapped = self.perms[i].tapped;
        if taps {
            self.perms[i].tapped = true;
        }
        // (Jeweled Amulet notes the type of mana spent.)
        let notes = self.ext.later.on && self.ability_at(&self.perms[i], k).is_some_and(|a| a.text.contains(": charge ~ with the mana spent"));
        let there = notes.then(|| {
            let all: Vec<(u32, u8)> = self.sources(p).iter().map(|s| (self.perms[s.0].id, s.1)).collect();
            (all, if self.is_human(p) { self.pool_get() } else { [0; 6] })
        });
        if !self.pay_for(p, &cost, Purpose::Ability { src: id }) {
            if let Some(i) = self.idx(id) {
                self.perms[i].tapped = was_tapped;
            }
            return false;
        }
        if let Some((all, pool)) = there {
            self.note_mana(p, id, &all, pool);
        }
        if taps {
            // (Tapped below, as the cost is paid.)
            if let Some(i) = self.idx(id) {
                self.perms[i].tapped = was_tapped;
            }
        }
        let Some(i) = self.idx(id) else { return false };
        let x = self.perms[i].clone();
        if self.log.is_some() {
            let d = self.perm_desc(&x);
            let Some(text) = self.ability_at(&x, k).map(|a| a.text.clone()) else { return false };
            let left = self.mana_available(p);
            let paid = if cost.total() > 0 {
                format!(" (paid {}, {} mana left)", audit::fmt_mana(&cost), left)
            } else {
                String::new()
            };
            self.note(|| format!("P{} activates {}: {}{}", p, d, text, paid));
        }
        // A borrowed ability (Thranduil, the Elvenking): the lending card and its index,
        // looked up before any cost moves cards out of the graveyard.
        let lent = (k >= BORROW_BASE).then(|| self.borrowed(&x).get(k - BORROW_BASE).copied()).flatten();
        let Some(ab) = self.ability_at(&x, k) else { return false };
        let mut snapshot = None;
        // The creature tapped to station, and its power for when it's gone as this resolves.
        let mut stationed: Option<(u32, i32)> = None;
        match &ab.trig {
            Trig::Activated {
                tap,
                sac_self,
                sac_other,
                discard,
                life,
                extra,
                ..
            } => {
                if *tap {
                    self.perms[i].tapped = true;
                    self.became_tapped(id);
                }
                let Some(i) = self.idx(id) else { return false };
                if self.perms[i].is_creature() {
                    self.emit(Ev::AbilityActivated, p, Some(id));
                }
                let Some(i) = self.idx(id) else { return false };
                self.perms[i].activations += 1;
                // (Harnessing an Infinity Stone turns on its "∞" ability: `Cond::Harnessed`.)
                if ab.once || has!(ab.text, ": harness ~") {
                    self.perms[i].powered = true;
                }
                if ab.once_per_turn && k < 32 {
                    self.perms[i].fired |= 1 << k;
                }
                if extra.remove > 0 {
                    let y = &mut self.perms[i];
                    let n = match x_paid {
                        Some(n) if extra.remove_all => n as i16,
                        _ => extra.remove as i16,
                    };
                    if extra.remove_plus {
                        y.counters = stat_add(y.counters, -(n as i32));
                    } else {
                        y.other_counters = stat_add(y.other_counters, -(n as i32));
                    }
                }
                self.remove_among_creatures(p, extra.remove_among as i32);
                match extra.add_counter {
                    1 => self.perms[i].stun += 1,
                    2 => self.add_other_counters(i, 1),
                    _ => {}
                }
                for t in self.h_tap_helpers(p, id, extra) {
                    if let Some(j) = self.idx(t) {
                        if extra.station {
                            stationed = Some((t, self.perms[j].p as i32));
                        }
                        self.perms[j].tapped = true;
                        self.became_tapped(t);
                    }
                }
                if let Some(slots) = self.h_gy_cost(p, extra, None) {
                    if !slots.is_empty() {
                        self.exile_from_graveyard(p, slots);
                    }
                }
                if *life > 0 {
                    self.lose_life(p, *life as i32);
                }
                if extra.sac_or_discard {
                    let fodder = self.sac_fodder(p, id, &ab.text);
                    let how = self.sac_or_discard(p, fodder, extra.discard_nonland);
                    let types = Self::sac_types(&ab.text);
                    match self.h_sac_or_discard(p, id, types, extra.discard_nonland, how) {
                        Some(Ok(f)) => self.sacrifice(f),
                        Some(Err(h)) => self.discard_slot(p, h),
                        None => {}
                    }
                } else {
                    if *discard {
                        match self.discard_for_cost(p, &ab.text) {
                            Some(Some(h)) => {
                                // (The player at the table picks among the cards that fit.)
                                let h = if self.is_human(p) {
                                    let fit = self.legendary_discards(p, &ab.text);
                                    self.h_card(
                                        p,
                                        p,
                                        human::Pile::Hand,
                                        &fit,
                                        "Discard which card for the cost?",
                                        Some(h),
                                        false,
                                    )
                                    .unwrap_or(h)
                                } else {
                                    h
                                };
                                let c = self.players[p].hand.remove(h);
                                self.put_discarded(p, c);
                            }
                            _ => self.discard(p),
                        }
                    }
                    if *sac_other {
                        if let Some(f) = self.h_sac_cost(p, id, &ab.text) {
                            // ("If you sacrificed a Klingon this way": Gowron.)
                            klingon = self.perms[f].subtypes.iter().any(|s| s == "klingon")
                                && ab.text.contains("if you sacrificed a klingon this way");
                            self.sacrifice(f);
                        }
                    }
                }
                if *sac_self || extra.exile_self || extra.return_self {
                    snapshot = Some(x.clone());
                    if let Some(i) = self.idx(id) {
                        if *sac_self {
                            self.sacrifice(i);
                        } else if extra.exile_self {
                            self.leave(i, Zone::Exile, false);
                        } else {
                            self.leave(i, Zone::Hand, false);
                        }
                    }
                }
            }
            Trig::PowerUp(_) => {
                // "Each power-up ability of permanents you control can be activated an
                // additional time" (Wonder Man, Hollywood Hero).
                let again = !self.perms[i].powered_extra
                    && self.controls_static(p, None, |t| {
                        has!(t, "each power-up ability of permanents you control can be activated an additional time")
                    });
                if again {
                    self.perms[i].powered_extra = true;
                } else {
                    self.perms[i].powered = true;
                }
            }
            Trig::Loyalty(n) => {
                // A granted loyalty ability: the planeswalker that pays for it.
                let (i, id) = if self.perms[i].is(T_PLANESWALKER) {
                    (i, id)
                } else {
                    let chosen = host.and_then(|h| self.idx(h)).filter(|&h| self.can_host(p, h, *n));
                    let Some(h) = chosen.or_else(|| self.loyalty_host(p, *n)) else {
                        return false;
                    };
                    // (The player at the table says which of their planeswalkers pays.)
                    let h = if chosen.is_some() {
                        h
                    } else if self.is_human(p) {
                        let cands: Vec<usize> =
                            (0..self.perms.len()).filter(|&i| self.can_host(p, i, *n)).collect();
                        if cands.len() > 1 {
                            self.h_pick(
                                p,
                                &cands,
                                "Which planeswalker activates it?",
                                Some(h),
                                false,
                            )
                            .unwrap_or(h)
                        } else {
                            h
                        }
                    } else {
                        h
                    };
                    (h, self.perms[h].id)
                };
                self.perms[i].loyalty = stat_add(self.perms[i].loyalty, *n as i32);
                self.perms[i].loyalty_turn = self.ext.turn_no + 1;
                self.players[p].loyalty_turn = true;
                self.ext.last_loyalty_cost = (-*n).max(0) as u8;
                self.emit(Ev::LoyaltyActivated, p, Some(id));
                if *n > 0 {
                    if let Some(i) = self.idx(id) {
                        self.loyalty_added(i);
                    }
                }
            }
            _ => return false,
        }
        let card = x.card.unwrap_or((p as u8, NO_CARD));
        let snapshot =
            snapshot.or_else(|| (x.card.is_none() || x.tok != Tok::None).then(|| x.clone()));
        let (card, k, snapshot) = match lent {
            // (The ability resolves from the lending card's text, with Thranduil as its
            // source: CR 113.7a, it no longer needs the card in the graveyard.)
            Some((r, j)) => (r, j, snapshot),
            None => (card, k, snapshot),
        };
        self.named_source(p, x.card, x.transformed);
        self.pending.push(Pending {
            ctrl: p as u8,
            source: Some(id),
            card,
            back: lent.is_none() && x.transformed,
            ability: k as u16,
            snapshot,
            subject: stationed.map(|s| s.0),
            teamwork: false,
            gift: false,
            from_graveyard: false,
            kicked: false,
            overloaded: false,
            x: stationed.map(|s| s.1).or(x_paid).or(klingon.then_some(1)),
            cast: false,
            that_player: None,
            reflexive: false,
        });
        if self.ext.later.on && x_paid.is_some() && ab.text.split(": ").next().is_some_and(|c| c.contains("{x}")) {
            self.mbc_x(p, None, Some(id));
        }
        self.run_pending();
        self.sba();
        true
    }

    /// What activating ability `k` of the card in graveyard slot `gk` costs ("{4}{B}{B},
    /// Exile this card from your graveyard: ..."); None if it can't be activated.
    pub fn graveyard_activation_cost(&self, p: usize, gk: usize, k: usize) -> Option<Mana> {
        let pl = &self.players[p];
        let c = &pl.cards[*pl.graveyard.get(gk)? as usize];
        let ab = c.abilities.get(k)?;
        let Trig::Activated {
            cost,
            tap: false,
            life,
            discard,
            sac_other,
            extra,
            ..
        } = &ab.trig
        else {
            return None;
        };
        // "Exile ~ from your graveyard: ...", "{1}{B}: Return ~ from your graveyard to the
        // battlefield tapped".
        if !(extra.from_graveyard || ab.graveyard_only()) {
            return None;
        }
        // Sorcerous Spyglass naming it ("sources with the chosen name", any zone).
        if self.name_shut(&c.name) {
            return None;
        }
        if has!(ab.text, "only as a sorcery") && !self.sorcery_timing(p) {
            return None;
        }
        if *life as i32 >= pl.life || *discard && pl.hand.is_empty() {
            return None;
        }
        if *sac_other && self.sac_fodder(p, u32::MAX, &ab.text).is_none() {
            return None;
        }
        if has!(ab.text, "activate only if") && !self.cond_holds(&ab.cond, p, None) {
            return None;
        }
        // A target it needs (Eagle's Rescue's creature with power 1 or less: CR 602.2b).
        if !self.ability_targets_exist(p, Some(c), None, ab) {
            return None;
        }
        self.gy_cost(p, extra, Some(gk))?;
        Some(*cost)
    }

    /// Activates an ability of a card in the graveyard (paying its costs).
    pub fn activate_from_graveyard(&mut self, p: usize, gk: usize, k: usize) -> bool {
        let Some(&idx) = self.players[p].graveyard.get(gk) else {
            return false;
        };
        self.check_may_respond(p);
        let outer = std::mem::replace(&mut self.cause, audit::Cause::Card((p as u8, idx), p as u8));
        let ok = self.activate_from_graveyard_inner(p, gk, k);
        self.cause = outer;
        ok
    }

    fn activate_from_graveyard_inner(&mut self, p: usize, gk: usize, k: usize) -> bool {
        let Some(cost) = self.graveyard_activation_cost(p, gk, k) else {
            return false;
        };
        if !self.pay(p, &cost) {
            return false;
        }
        let idx = self.players[p].graveyard[gk];
        let c: &'a SimCard = &self.players[p].cards[idx as usize];
        let ab = &c.abilities[k];
        let Trig::Activated {
            life,
            discard,
            sac_other,
            extra,
            ..
        } = &ab.trig
        else {
            return false;
        };
        if *life > 0 {
            self.lose_life(p, *life as i32);
        }
        if *sac_other {
            if let Some(f) = self.h_sac_cost(p, u32::MAX, &ab.text) {
                self.sacrifice(f);
            }
        }
        if *discard {
            self.discard(p);
        }
        // The card may have moved in the graveyard (a sacrifice or discard adds cards on top).
        let Some(gk) = self.players[p].graveyard.iter().rposition(|&c| c == idx) else {
            return false;
        };
        let mut slots = self.h_gy_cost(p, extra, Some(gk)).unwrap_or_default();
        if extra.from_graveyard {
            slots.push(gk);
        }
        self.exile_from_graveyard(p, slots);
        if extra.to_library {
            if let Some(k) = self.players[p].exile.iter().rposition(|&c| c == idx) {
                self.players[p].exile.remove(k);
                self.players[p].library.insert(0, idx);
            }
        }
        self.note(|| format!("P{} activates {} from the graveyard", p, c.name));
        self.named_source(p, Some((p as u8, idx)), false);
        self.pending.push(Pending {
            ctrl: p as u8,
            source: None,
            card: (p as u8, idx),
            back: false,
            ability: k as u16,
            snapshot: None,
            subject: None,
            teamwork: false,
            gift: false,
            from_graveyard: true,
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

    /// The mana for ability `k` of the card in hand slot `h` when it works from the hand
    /// ("{3}{G}, Discard this card: ...", "Exile ~ from your hand: ..."); None if it doesn't
    /// or can't be activated now. (Hand tutors are typecycling: see `Game::cycle`.)
    pub fn hand_activation_cost(&self, p: usize, h: usize, k: usize) -> Option<Mana> {
        let pl = &self.players[p];
        let c = &pl.cards[*pl.hand.get(h)? as usize];
        let ab = c.abilities.get(k)?;
        let Trig::Activated {
            cost,
            tap: false,
            life,
            sac_other,
            extra,
            ..
        } = &ab.trig
        else {
            return None;
        };
        if !extra.from_hand || c.cycling.is_some() || self.name_shut(&c.name) {
            return None;
        }
        if has!(ab.text, "only as a sorcery") && !self.sorcery_timing(p) {
            return None;
        }
        if *life as i32 >= pl.life || *sac_other && self.sac_fodder(p, u32::MAX, &ab.text).is_none()
        {
            return None;
        }
        if has!(ab.text, "activate only if") && !self.cond_holds(&ab.cond, p, None) {
            return None;
        }
        Some(*cost)
    }

    /// Activates an ability of a card in hand that works from there (discarding or exiling
    /// the card as its cost).
    pub fn activate_from_hand(&mut self, p: usize, h: usize, k: usize) -> bool {
        let Some(cost) = self.hand_activation_cost(p, h, k) else {
            return false;
        };
        self.check_may_respond(p);
        if !self.pay(p, &cost) {
            return false;
        }
        let idx = self.players[p].hand.remove(h);
        let c: &'a SimCard = &self.players[p].cards[idx as usize];
        let ab = &c.abilities[k];
        let outer = std::mem::replace(&mut self.cause, audit::Cause::Card((p as u8, idx), p as u8));
        self.note(|| format!("P{} activates {} from the hand", p, c.name));
        self.named_source(p, Some((p as u8, idx)), false);
        if let Trig::Activated {
            life, sac_other, ..
        } = &ab.trig
        {
            if *life > 0 {
                self.lose_life(p, *life as i32);
            }
            if *sac_other {
                if let Some(f) = self.h_sac_cost(p, u32::MAX, &ab.text) {
                    self.sacrifice(f);
                }
            }
        }
        if has!(ab.text, "exile ~ from your hand") {
            self.players[p].exile.push(idx);
            // "You may cast this card for as long as it remains exiled" (Emrakul).
            if has!(ab.text, "you may cast ~ for as long as it remains exiled") {
                self.players[p].playable.push(Playable {
                    card: (p as u8, idx),
                    until: (u32::MAX, p as u8),
                    own_turn: false,
                    pay_life: false,
                    needs_type: None,
                    free: false,
                    needs_src: None,
                });
            }
        } else {
            self.put_discarded(p, idx);
        }
        self.pending.push(Pending {
            ctrl: p as u8,
            source: None,
            card: (p as u8, idx),
            back: false,
            ability: k as u16,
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
        self.cause = outer;
        true
    }

    /// The hand slots that pay "discard a legendary card (with the same name as a legendary
    /// permanent you control)".
    fn legendary_discards(&self, p: usize, text: &str) -> Vec<usize> {
        let pl = &self.players[p];
        let cost = text.split(": ").next().unwrap_or("");
        let same_name = cost.contains("with the same name as a legendary permanent you control");
        (0..pl.hand.len())
            .filter(|&h| {
                let c = &pl.cards[pl.hand[h] as usize];
                c.is(T_LEGENDARY)
                    && (!same_name
                        || self.perms.iter().any(|x| {
                            x.ctrl as usize == p
                                && x.is(T_LEGENDARY)
                                && x.card.is_some_and(|r| self.card(r).name == c.name)
                        }))
            })
            .collect()
    }

    /// The card a "discard a card" cost would discard: Some(None) = any (the worst), Some(Some
    /// (slot)) = that one ("discard a legendary card with the same name as a legendary
    /// permanent you control"), None = it can't be paid.
    pub fn discard_for_cost(&self, p: usize, text: &str) -> Option<Option<usize>> {
        let pl = &self.players[p];
        if pl.hand.is_empty() {
            return None;
        }
        let cost = text.split(": ").next().unwrap_or("");
        if !cost.contains("discard a legendary card") {
            return Some(None);
        }
        self.legendary_discards(p, text)
            .into_iter()
            .min_by(|&a, &b| {
                let va = pl.cards[pl.hand[a] as usize].value;
                let vb = pl.cards[pl.hand[b] as usize].value;
                va.partial_cmp(&vb).unwrap()
            })
            .map(Some)
    }

    /// What equipping `equip_id` to `target_id` costs `p` (mana, life): "Equip Wizard {1}"
    /// for a Wizard, "Equip worthy {1}" only for a legendary non-Villain red or white
    /// creature, the plain equip cost otherwise (None: it can't go there); Equipment tokens
    /// (an Axe) equip for {2}. Less Dwarven Mauler's {2}, Warrior's Blades' {1} per +1/+1
    /// counter, or {0} for Kili's first equip each turn.
    pub fn equip_cost(&self, p: usize, equip_id: u32, target_id: u32) -> Option<(Mana, i32)> {
        let e = self.idx(equip_id)?;
        let t = self.idx(target_id);
        let Some(r) = self.perms[e].card else {
            return matches!(self.perms[e].tok, Tok::Equip(..)).then(|| (Mana::generic(2), 0));
        };
        let c = self.card(r);
        let plain = (c.equip.unwrap_or(Mana::generic(2)), c.equip_life as i32);
        let (mut cost, life) = match (&c.equip_for, t) {
            (Some((m, what)), Some(t)) => {
                let x = &self.perms[t];
                let fits = match what.as_str() {
                    "worthy" => {
                        x.is(T_LEGENDARY)
                            && !x.subtypes.iter().any(|s| s == "villain")
                            && x.colors & 0b1001 != 0
                    }
                    w => x.subtypes.iter().any(|s| s == w),
                };
                if fits {
                    (*m, 0)
                } else {
                    (c.equip?, c.equip_life as i32)
                }
            }
            _ => plain,
        };
        if let Some(t) = t {
            let x = &self.perms[t];
            if let Some(r) = x.card.filter(|_| !x.blank && !x.no_abilities) {
                cost = cost.minus_generic(self.card(r).equip_target_less as u32);
            }
            if c.equip_less_per_counter {
                cost = cost.minus_generic(x.counters.max(0) as u32);
            }
        }
        if self.rules[p % 8] & R_FREE_FIRST_EQUIP != 0
            && self.players[p].equips_turn == 0
            && self.players[p].enduring_story
        {
            cost = Mana::default();
        }
        Some((cost, life))
    }

    pub fn equip(&mut self, p: usize, equip_id: u32, target_id: u32) -> bool {
        let Some(e) = self.idx(equip_id) else {
            return false;
        };
        if self.idx(target_id).is_none() {
            return false;
        }
        let Some((cost, life)) = self.equip_cost(p, equip_id, target_id) else {
            return false;
        };
        if self.perms[e].attached == Some(target_id)
            || life > 0 && self.players[p].life <= life
            || !self.pay_for(p, &cost, Purpose::Ability { src: equip_id })
        {
            return false;
        }
        if life > 0 {
            self.lose_life(p, life);
        }
        self.players[p].equips_turn = self.players[p].equips_turn.saturating_add(1);
        if let Some(e) = self.idx(equip_id) {
            self.named_source(p, self.perms[e].card, self.perms[e].transformed);
            self.attach_to(e, target_id);
        }
        self.recalc();
        if self.log.is_some() {
            let (e, t) = (self.id_desc(equip_id), self.id_desc(target_id));
            let m = audit::fmt_mana(&cost);
            self.note(|| format!("P{} equips {} to {} (paid {})", p, e, t, m));
        }
        true
    }

    pub fn crew(&mut self, p: usize, vehicle_id: u32) -> bool {
        let Some(v) = self.idx(vehicle_id) else {
            return false;
        };
        self.check_may_respond(p);
        let Some(r) = self.perms[v].card else {
            return false;
        };
        if self.combat_lock() {
            return false;
        }
        let need = self.card(r).crew.unwrap_or(2) as i16;
        let mut helpers = ai::crew_tappers(self, p, need, vehicle_id);
        if helpers.is_empty() {
            return false;
        }
        // The player at the table says which creatures crew (enough power, or it isn't
        // crewed).
        if self.is_human(p) {
            let cands: Vec<usize> = (0..self.perms.len())
                .filter(|&i| {
                    let x = &self.perms[i];
                    x.ctrl as usize == p
                        && x.is_creature()
                        && !x.tapped
                        && x.id != vehicle_id
                        && !x.crewed
                })
                .collect();
            let bot: Vec<usize> = helpers.iter().filter_map(|&id| self.idx(id)).collect();
            let prompt = format!(
                "Crew {}: tap creatures with total power {} or more",
                self.id_desc(vehicle_id),
                need
            );
            let picks = self.h_pick_n(p, &cands, &prompt, &bot, 0, cands.len());
            let power: i16 = picks.iter().map(|&i| self.perms[i].p.max(0)).sum();
            if power < need {
                self.note(|| format!("P{} doesn't crew: power {} of {}", p, power, need));
                return false;
            }
            helpers = picks.iter().map(|&i| self.perms[i].id).collect();
        }
        for id in helpers {
            if let Some(i) = self.idx(id) {
                self.perms[i].tapped = true;
                self.became_tapped(id);
            }
        }
        // (Crewing doesn't make it able to attack: a Vehicle that arrived this turn is still
        // summoning sick - CR 302.6.)
        if let Some(v) = self.idx(vehicle_id) {
            self.named_source(p, self.perms[v].card, self.perms[v].transformed);
            self.perms[v].crewed = true;
        }
        self.recalc();
        if self.log.is_some() {
            let v = self.id_desc(vehicle_id);
            self.note(|| format!("P{} crews {}", p, v));
        }
        true
    }

    pub fn cycle(&mut self, p: usize, h: usize) -> bool {
        let c = &self.players[p].cards[self.players[p].hand[h] as usize];
        let Some((cost, find)) = c.cycling.clone() else {
            return false;
        };
        self.check_may_respond(p);
        let mana = c.cycling_mana.unwrap_or(Mana::generic(cost as u32));
        if self.combat_lock() || self.name_shut(&c.name) || !self.pay(p, &mana) {
            return false;
        }
        let card = self.players[p].hand.remove(h);
        if self.log.is_some() {
            let name = self.players[p].cards[card as usize].name.clone();
            let paid = audit::fmt_mana(&mana);
            self.note(|| format!("P{} cycles {} (paid {})", p, name, paid));
        }
        self.put_discarded(p, card);
        self.named_source(p, Some((p as u8, card)), false);
        if find.is_empty() {
            self.draw(p, 1);
        } else {
            // Landcycling / typecycling: search for a basic land, a land type or a creature type.
            let pl = &self.players[p];
            let k = if find == "land" {
                self.h_land_to_fetch(p, true)
            } else {
                (0..pl.library.len()).find(|&k| {
                    let lc = &pl.cards[pl.library[k] as usize];
                    lc.has_subtype(&find) || lc.name.to_lowercase() == find
                })
            };
            if let Some(k) = k {
                let l = self.players[p].library.remove(k);
                self.players[p].hand.push(l);
            }
        }
        self.run_pending();
        true
    }

    /// Plays a land from the graveyard (`(true, slot)`: Mole Man, Muldrotha), from exile
    /// (`(false, playable slot)`) or from the top of the library (`(false,
    /// FROM_LIBRARY_TOP)`: Ka-Zar).
    pub fn play_land_from(&mut self, p: usize, (gy, k): (bool, usize)) {
        let c = if !gy && k == FROM_LIBRARY_TOP {
            let Some(c) = self.players[p].library.pop() else {
                return;
            };
            c
        } else if gy {
            let c = self.players[p].graveyard.remove(k);
            self.players[p].gy_types_used |= T_LAND;
            self.land_from_graveyard(p);
            self.emit(Ev::LeavesGraveyard, p, None);
            c
        } else {
            let r = self.players[p].playable.remove(k).card;
            if let Some(e) = self.players[p].exile.iter().position(|&c| c == r.1) {
                self.players[p].exile.remove(e);
            }
            r.1
        };
        self.players[p].lands_played += 1;
        self.quiet_enter = true;
        let i = self.enter_card(p, c, p, false);
        self.quiet_enter = false;
        if self.auditing() {
            let from = if gy {
                " from the graveyard"
            } else if k == FROM_LIBRARY_TOP {
                " from the top of the library"
            } else {
                " from exile"
            };
            self.audit_land(p, c, i, from);
        }
        self.run_pending();
        self.sba();
    }

    pub fn play_land(&mut self, p: usize, h: usize) {
        let c = self.players[p].hand.remove(h);
        self.players[p].lands_played += 1;
        self.quiet_enter = true;
        let i = self.enter_card(p, c, p, false);
        self.quiet_enter = false;
        if self.auditing() {
            self.audit_land(p, c, i, "");
        }
        self.run_pending();
        self.sba();
    }

    /// Triggers of "at the beginning of" a phase for the active player `a`.
    fn phase_triggers(&mut self, a: usize, phase: Phase) {
        self.run_delayed(phase);
        self.later_phase(a, phase);
        let mut add = Vec::new();
        for x in self.perms.iter().filter(|x| self.may_have(x, SCAN_PHASE)) {
            for (k, ab) in self.abilities_of(x).iter().enumerate() {
                if let Trig::Phase {
                    phase: ph,
                    any_player,
                    opponents_only,
                } = ab.trig
                {
                    let mut mine = x.ctrl as usize == a;
                    // "At the beginning of the upkeep of enchanted creature's controller"
                    // (Super Intelligence): that player's upkeep, whoever has the Aura.
                    if has!(ab.text, "of enchanted creature's controller") {
                        mine = x
                            .attached
                            .and_then(|id| self.idx(id))
                            .is_some_and(|i| self.perms[i].ctrl as usize == a);
                    }
                    if ph == phase
                        && (mine && !opponents_only || !mine && any_player)
                        && !ab.from_graveyard
                        && !(self.ext.later.on && self.spent(x.id, ab))
                    {
                        add.push(Pending {
                            ctrl: x.ctrl,
                            source: Some(x.id),
                            card: x.card.unwrap_or((x.ctrl, NO_CARD)),
                            back: x.transformed,
                            ability: k as u16,
                            snapshot: (x.card.is_none() || x.tok != Tok::None).then(|| x.clone()),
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
                    }
                }
            }
        }
        // Cards that act from their owner's graveyard (Flamewake Phoenix, Command the Stage).
        for (o, pl) in self.players.iter().enumerate() {
            if !pl.alive {
                continue;
            }
            let mut seen: Vec<u16> = Vec::new();
            for &idx in &pl.graveyard {
                if seen.contains(&idx) {
                    continue;
                }
                seen.push(idx);
                for (k, ab) in pl.cards[idx as usize].abilities.iter().enumerate() {
                    if let Trig::Phase {
                        phase: ph,
                        any_player,
                        ..
                    } = ab.trig
                    {
                        if ph == phase && ab.from_graveyard && (o == a || any_player) {
                            add.push(Pending {
                                ctrl: o as u8,
                                source: None,
                                card: (o as u8, idx),
                                back: false,
                                ability: k as u16,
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
                        }
                    }
                }
            }
        }
        self.pending.extend(add);
        self.run_pending();
        self.sba();
    }

    /// The seats out of the game between `from`'s turn and `to`'s, a bit each (none for an
    /// extra turn).
    fn skipped_seats(&self, from: usize, to: usize) -> u8 {
        let n = self.players.len();
        (1..n)
            .map(|k| (from + k) % n)
            .take_while(|&p| from != to && p != to)
            .filter(|&p| !self.players[p].alive)
            .fold(0, |m, p| m | 1 << (p % 8))
    }

    /// One full turn for player `a`.
    pub fn take_turn(&mut self, a: usize, first_turn: bool) {
        self.fork_check(false);
        // Whose "until your next turn" effects end now: `a`'s, and those of players who left
        // the game and whose turn would have begun since the last one (CR 800.4m).
        let ends = 1u8 << (a % 8) | self.skipped_seats(self.active, a);
        self.active = a;
        self.begin_turn_extra();
        self.died_this_turn = 0;
        self.dead.clear();
        for pl in self.players.iter_mut() {
            pl.lands_played = 0;
            pl.spells_this_turn = 0;
            pl.inst_sorc_this_turn = 0;
            pl.copy_next.clear();
            pl.drawn_this_turn = 0;
            pl.attacked_this_turn = false;
            pl.gained_life_turn = false;
            pl.lost_life_last_turn = pl.lost_life_turn;
            pl.lost_life_turn = false;
            pl.life_gained_turn = 0;
            pl.discarded_turn = 0;
            pl.extra_lands = 0;
            pl.scried_turn = false;
            pl.loyalty_turn = false;
            pl.creature_spells_turn = 0;
            pl.noncreature_spells_turn = 0;
            pl.gy_types_used = 0;
            pl.equips_turn = 0;
            pl.turn_reduction.clear();
            pl.free_next = None;
            pl.toughness_damage_turn = false;
            for g in pl.grudge.iter_mut() {
                *g *= 0.8;
            }
        }
        // "Until your next turn" attack modifiers end.
        self.players[a].attacked_power = 0;
        self.players[a].attack_bonus = None;
        // (What is phased out wears off with the rest.)
        let outside = self.phased_join();
        // Goad lasts until the goading player's next turn; once-a-turn triggers reset.
        for x in self.perms.iter_mut() {
            x.goad &= !ends;
            x.end_till(ends);
            x.fired = 0;
            // "Choose one that hasn't been chosen this turn" (The Vision): all of them again.
            x.modes_this_turn = 0;
            x.taps = 0;
            x.hit_turn = 0;
            x.hurt_by = 0;
            x.dt_by = 0;
            x.attacked_turn = false;
            x.entered_turn = false;
        }
        if self.ext.later.on {
            self.mbc_turn(a);
        }
        // "Until your next turn" copy effects end as the turn begins (CR 611.2b).
        if self.perms.iter().any(|x| x.copy_back.is_some()) {
            self.end_copies(|e| matches!(e, CopyEnds::NextTurn(p) if ends & 1 << (p % 8) != 0));
        }
        self.phased_part(outside);
        // Untap: first, what phases in (CR 502.1).
        self.enter_step(Step::Untap);
        if !self.ext.later.phased.is_empty() {
            self.phase_in(a);
        }
        // "~ doesn't untap during your untap step" (Bombur: unless an enduring story).
        let storied = self.players[a].enduring_story;
        let stays: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == a)
            .filter(|x| {
                !x.no_abilities
                    && !x.blank
                    && x.card.is_some_and(|r| {
                        let c = self.card(r);
                        c.no_untap
                            && !(storied
                                && c.abilities.iter().any(|ab| {
                                    has!(ab.text, "unless you have an enduring story")
                                }))
                    })
                    // "Enchanted creature ... doesn't untap during its controller's untap
                    // step" (Enchanted River's Grasp).
                    || self.perms.iter().any(|y| {
                        y.attached == Some(x.id)
                            && !y.no_abilities
                            && y.card.is_some_and(|r| self.card(r).attached_no_untap)
                    })
                    // "Can't become untapped for as long as you control ~" (Spider-Woman).
                    || !self.ext.while_on.is_empty() && self.cant_become_untapped(x.id)
                    // "You may choose not to untap ~" (Lwaxana Troi): while what she chose is
                    // there.
                    || self.ext.later.twice.iter().any(|t| t.0 == x.id && self.idx(t.1).is_some())
                        && self.h_yes(a, "Leave Lwaxana Troi tapped?", true)
            })
            .map(|x| x.id)
            .collect();
        let untapping: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == a && x.tapped && x.stun == 0 && !stays.contains(&x.id))
            .map(|x| x.id)
            .collect();
        for x in self.perms.iter_mut().filter(|x| x.ctrl as usize == a) {
            if stays.contains(&x.id) {
                x.sick = false;
                x.activations = 0;
                continue;
            }
            if x.stun > 0 && x.tapped {
                x.stun -= 1;
            } else {
                x.tapped = false;
            }
            x.sick = false;
            x.activations = 0;
        }
        self.recalc();
        for id in untapping {
            self.emit(Ev::Untapped, a, Some(id));
        }
        if self.auditing() {
            self.audit_turn_start(a);
        }
        let hijacked = std::mem::take(&mut self.players[a].hijacked);
        self.enter_step(Step::Upkeep);
        if self.ext.later.on {
            self.mbc_upkeep(a);
        }
        self.phase_triggers(a, Phase::Upkeep);
        self.priority_window();
        self.empty_pools();
        // "Skip your draw step" (Necrodominance): the step doesn't happen at all - no draw,
        // no "beginning of the draw step" triggers, no priority in it (CR 614.1b, 614.10).
        if !self.controls_static(a, None, |t| has!(t, "skip your draw step")) {
            self.enter_step(Step::Draw);
            // (A player who lost in their upkeep takes no further actions - CR 800.4a.)
            if !first_turn && self.players[a].alive {
                self.ext.draw_step_first = true;
                self.draw(a, 1);
                self.ext.draw_step_first = false;
                // "At the beginning of each opponent's draw step" (The Theorist): in the
                // draw step - not when it is skipped.
                self.phase_triggers(a, Phase::Draw);
            }
            self.run_pending();
            self.sba();
            self.priority_window();
            self.empty_pools();
        }
        if self.players[a].alive {
            self.main_turn(a, hijacked);
        }
        self.finish_turn(a);
    }

    /// Player `a`'s turn after the main phases and combats: end step and cleanup.
    fn finish_turn(&mut self, a: usize) {
        // A player eliminated during their own turn: the turn goes on without them (end step
        // triggers of the others, damage and "until end of turn" effects wear off - CR 800.4a).
        if self.alive_count() <= 1 {
            self.end_turn = false;
            return;
        }
        // "End the turn" (Time Stop): straight to the cleanup step.
        if std::mem::take(&mut self.end_turn) {
            self.cleanup(a);
            return;
        }
        self.enter_step(Step::End);
        self.sacrifice_end_step_tokens();
        self.run_pending();
        self.mbc_end_step(a);
        self.phase_triggers(a, Phase::End);
        if self
            .human
            .as_ref()
            .is_some_and(|h| h.seat != a && h.opts.step_bot_turns)
        {
            self.checkpoint(format!("End of P{}'s turn", a));
        }
        // Other players use instant-speed tricks at the end of the turn - mostly the next
        // player, whose mana is about to untap. (They all get that window below.)
        self.priority_window_except(!(1u32 << a));
        let n = self.players.len();
        for k in 1..n {
            let o = (a + k) % n;
            if self.players[o].alive && self.alive_count() > 1 {
                if self.is_human(o) {
                    let next = k == 1;
                    self.human_window(o, &format!("End of P{}'s turn", a), move |g| {
                        ai::end_of_turn(g, o, next)
                    });
                } else {
                    ai::end_of_turn(self, o, k == 1);
                }
            }
        }
        // (The end step ends.)
        self.empty_pools();
        self.cleanup(a);
    }

    /// The active player's turn after the draw step: Sagas, main phases and combats.
    fn main_turn(&mut self, a: usize, hijacked: bool) {
        self.enter_step(Step::Main1);
        // Sagas gain a lore counter after the draw.
        let sagas: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == a && x.is(T_SAGA))
            .map(|x| x.id)
            .collect();
        for id in sagas {
            if let Some(i) = self.idx(id) {
                self.add_other_counters(i, 1);
                self.run_pending();
                // (The last chapter done, it's sacrificed: a state-based action, `sba`.)
                self.sba();
            }
        }
        if hijacked {
            self.ext.at.place = Place::Hijacked;
            self.priority_window();
            self.keep_copy();
            self.hijacked_main(a);
        } else {
            self.phase_triggers(a, Phase::Main);
            self.priority_window_except(1 << a);
            self.ext.at.place = Place::First;
            self.ext.at.combats = 0;
            self.ext.at.second_main = false;
            if self.is_human(a) {
                self.human_main(a, false);
            } else {
                ai::main_phase(self, a, false);
                self.mbc_after_main(a, false);
            }
            self.after_main(a);
        }
    }

    /// An opponent runs this turn of player `a` (MSH Plans): they play a land and nothing
    /// useful.
    fn hijacked_main(&mut self, a: usize) {
        if let Some(h) = self.players[a]
            .hand
            .iter()
            .position(|&c| self.players[a].cards[c as usize].is(T_LAND))
        {
            self.play_land(a, h);
        }
        self.ext.at.place = Place::NotMain;
    }

    /// The rest of player `a`'s combats and main phases, once the main phase `GameExtra::at`
    /// names is over. (Where the turn is stays in the game, so that a copy taken during a
    /// main phase can play on from it: `Game::play_on`.)
    fn after_main(&mut self, a: usize) {
        self.empty_pools();
        let mut ended = self.ext.at.place;
        // Extra combats added during a combat ("after this phase, there is an additional
        // combat phase") count too (CR 505.1a); at most five in a turn (loops).
        // An additional main phase granted with an additional combat follows one of
        // the combats (CR 505.1a, 500.8): between combats while more are to come, else
        // after the second main phase (an extra combat granted during it).
        // (A copy made while blocks were chosen goes on inside that combat.)
        let mut resume = self.ext.block_from.take();
        if ended == Place::First && resume.is_none() {
            self.players[a].extra_combats = self.players[a].extra_combats.saturating_add(1);
        }
        let going = |g: &Self| g.alive_count() > 1 && g.players[a].alive && !g.end_turn;
        'phases: loop {
            if ended != Place::Last {
                while resume.is_some() || self.players[a].extra_combats > 0 && self.ext.at.combats < 5 {
                    if let Some(r) = resume.take() {
                        self.fight(a, r.attacks, r.defenders, Some((r.at, r.blocks)));
                    } else {
                        self.players[a].extra_combats -= 1;
                        self.ext.at.combats += 1;
                        if !going(self) {
                            break 'phases;
                        }
                        self.enter_step(Step::BeginCombat);
                        self.phase_triggers(a, Phase::Combat);
                        self.priority_window();
                        self.combat(a);
                    }
                    // (Every way out of `combat` ends in the end of combat step, CR 508.8.)
                    self.enter_step(Step::EndCombat);
                    self.priority_window();
                    self.empty_pools();
                    if self.players[a].extra_mains > 0
                        && self.players[a].extra_combats > 0
                        && self.ext.at.combats < 5
                        && going(self)
                    {
                        self.players[a].extra_mains -= 1;
                        self.ext.at.place = Place::Between;
                        self.post_combat_main(a);
                    }
                }
                if !going(self) {
                    break;
                }
                if !self.ext.at.second_main {
                    self.ext.at.second_main = true;
                } else if self.players[a].extra_mains > 0 {
                    self.players[a].extra_mains -= 1;
                } else {
                    break;
                }
                self.ext.at.place = Place::Last;
                self.post_combat_main(a);
            }
            ended = Place::Between;
            if self.players[a].extra_combats == 0 && self.players[a].extra_mains == 0
                || self.ext.at.combats >= 5
            {
                break;
            }
        }
        self.players[a].extra_combats = 0;
        self.players[a].extra_mains = 0;
        self.ext.at.place = Place::NotMain;
    }

    /// A main phase after a combat (the second main phase, or an additional one).
    fn post_combat_main(&mut self, a: usize) {
        self.enter_step(Step::Main2);
        if self.ext.later.on && !std::mem::replace(&mut self.ext.mbc.second_main, true) {
            self.phase_triggers(a, Phase::SecondMain);
        }
        self.priority_window_except(1 << a);
        if self.is_human(a) {
            self.human_main(a, true);
        } else {
            ai::main_phase(self, a, true);
            self.mbc_after_main(a, true);
        }
        self.empty_pools();
    }

    /// Mana empties from every player's pool at the end of each step and phase (CR 500.5):
    /// also what a bot floated answering on another player's turn.
    pub(crate) fn empty_pools(&mut self) {
        self.ext.mbc.aura_mana = [0; 8];
        self.empty_pool();
        for pl in self.players.iter_mut() {
            pl.pool = 0;
        }
    }

    /// Player `a`'s turn and any extra turns after it (Kang: power-ups can't be activated
    /// during them).
    pub fn take_turns(&mut self, a: usize, first_turn: bool) {
        self.take_turn(a, first_turn);
        self.sba();
        self.more_turns(a);
    }

    /// Player `a`'s extra turns, after a turn of theirs.
    fn more_turns(&mut self, a: usize) {
        while self.players[a].alive && self.players[a].extra_turns > 0 && self.alive_count() > 1 {
            // (A copy playing on may stop between turns.)
            if self.stops_before(a) {
                return;
            }
            self.players[a].extra_turns -= 1;
            self.ext.later.extra_turn |= 1 << (a % 8);
            self.players[a].no_powerups = true;
            self.take_turn(a, false);
            self.players[a].no_powerups = false;
            self.sba();
        }
    }

    /// The cleanup step of player `a`'s turn; another follows while abilities trigger or state-based actions
    /// are performed during one (CR 514.3a; bounded, against loops).
    fn cleanup(&mut self, a: usize) {
        for step in 0..5 {
            if !self.cleanup_step(a, step == 0) || self.alive_count() <= 1 {
                break;
            }
        }
    }

    /// One cleanup step: discard to hand size, damage and "until end of turn" effects end.
    /// True if an ability triggered or a state-based action was performed during it.
    fn cleanup_step(&mut self, a: usize, first: bool) -> bool {
        self.enter_step(Step::Cleanup);
        let outer = std::mem::replace(&mut self.cause, audit::Cause::Rule("hand size"));
        let max = self.max_hand_size(a);
        while self.players[a].alive && self.players[a].hand.len() > max {
            self.discard(a);
        }
        self.cause = outer;
        if first && self.stats.is_some() {
            self.audit_turn_end(a);
        }
        // (What is phased out wears off with the rest: CR 702.26f, 514.2.)
        let outside = self.phased_join();
        self.ext.hand_power.clear();
        self.ext.attack_plains_pumps.clear();
        self.ext.eot_hit_triggers.clear();
        self.later_cleanup();
        self.ext.sac_on_combat_damage.clear();
        for id in std::mem::take(&mut self.ext.temp_artifacts) {
            if let Some(i) = self.idx(id) {
                self.perms[i].types &= !T_ARTIFACT;
            }
        }
        // "You may cast ... from your graveyard this turn", "gains flashback until end of
        // turn": the permission ends with the turn.
        for pl in self.players.iter_mut() {
            pl.recast.clear();
        }
        self.ext.blocked_only_by_haste.clear();
        self.ext.must_be_blocked.clear();
        for id in std::mem::take(&mut self.ext.finality_this_turn) {
            if let Some(i) = self.idx(id) {
                self.perms[i].finality = false;
            }
        }
        // (Looked at before it is written: a battlefield with nothing to wear off stays
        // untouched, and the next recalc can skip its work.)
        let wears_off = |x: &Perm| {
            x.damage != 0
                || x.regen != 0
                || x.dealt_damage
                || x.deathtouched
                || x.temp_p != 0
                || x.temp_t != 0
                || x.temp_kw != 0
                || x.temp_base.is_some()
                || x.temp_creature
                || x.temp_types != 0
                || !x.temp_subtypes.is_empty()
                || x.temp_blank
                || x.returns_on_death != 0
                || x.crewed
        };
        if self.perms.iter().any(wears_off) {
            for x in self.perms.iter_mut() {
                x.damage = 0;
                // Regeneration shields last until the turn ends.
                x.regen = 0;
                x.dealt_damage = false;
                x.deathtouched = false;
                x.temp_p = 0;
                x.temp_t = 0;
                x.temp_kw = 0;
                x.temp_grants.clear();
                x.temp_base = None;
                x.temp_creature = false;
                // "Becomes a Dinosaur Hero ... until end of turn": the types it gained go.
                x.types &= !std::mem::take(&mut x.temp_types);
                // (And the ones it lost for the turn come back: `Perm::lose_types_eot`.)
                for s in std::mem::take(&mut x.temp_subtypes) {
                    match s.strip_prefix('-') {
                        Some(lost) => x.subtypes.push(lost.to_string()),
                        None => x.subtypes.retain(|t| *t != s),
                    }
                }
                x.temp_blank = false;
                x.returns_on_death = 0;
                x.crewed = false;
            }
        }
        // "Until end of turn" copy effects end (CR 514.2).
        if self.perms.iter().any(|x| x.copy_back.is_some()) {
            self.end_copies(|e| e == CopyEnds::Cleanup);
        }
        // "Until end of turn" control effects end (CR 514.2).
        if !self.ext.control.is_empty() {
            self.end_control_at_cleanup(a);
        }
        self.phased_part(outside);
        // Cards that could be played "this turn" / "until the end of your next turn" can't
        // any more.
        let now = (self.round, a as u8);
        for pl in self.players.iter_mut() {
            pl.pool = 0;
            pl.playable.retain(|x| x.until != now);
        }
        self.fog = false;
        let triggered = !self.pending.is_empty();
        self.run_pending();
        self.sba() || triggered
    }

    /// A rough standing for games that hit the round limit.
    fn standing(&self, p: usize) -> f32 {
        if !self.players[p].alive {
            return f32::MIN;
        }
        let board: f32 = (0..self.perms.len())
            .filter(|&i| self.perms[i].ctrl as usize == p)
            .map(|i| ai::perm_value(self, i))
            .sum();
        self.players[p].life as f32 + 0.5 * board - 3.0 * self.players[p].poison as f32
    }
}

/// How the simulator plays an effect: "exact" (as the rules say, within the game model),
/// "approximated" (the main part, simplified) or "no effect" - with a short note.
pub fn effect_handling(e: &crate::abilities::Effect) -> (&'static str, &'static str) {
    use crate::abilities::Effect as E;
    match e {
        E::Destroy(_) => (
            "exact",
            "destroy; indestructible and shield counters stop it",
        ),
        E::Exile { .. } => ("exact", "exile; \"until ~ leaves\" cards come back"),
        E::Damage { .. } => (
            "exact",
            "damage to creatures, planeswalkers or players (AI picks)",
        ),
        E::Fight(_) => ("exact", "your best creature fights the target"),
        E::Shrink { .. } => ("exact", "-N/-N until end of turn or as counters"),
        E::Bounce(_) => ("exact", "returns to hand; tokens cease to exist"),
        E::Lock { .. } => (
            "approximated",
            "can't attack or block (abilities kept); short locks tap and stun",
        ),
        E::Edict { .. } => (
            "exact",
            "each opponent / target opponent sacrifices their worst",
        ),
        E::CounterSpell => (
            "exact",
            "cast in response by opponents holding it, with \"unless pays\"",
        ),
        E::Draw { .. } => (
            "exact",
            "draw (X counted from the board where the text says how)",
        ),
        E::Loot => (
            "exact",
            "draw then discard the worst card; Recruit makes its 1/1",
        ),
        E::Discard { .. } => (
            "exact",
            "discard (their worst; \"you choose\" takes their best)",
        ),
        E::Mill { .. } => ("exact", "mill yourself or opponents"),
        E::Scry(_) => ("exact", "scry / surveil keep what the next turns need"),
        E::Tokens { .. } => ("exact", "creature tokens with size, keywords and types"),
        E::ItemTokens { .. } => (
            "exact",
            "Treasure, Food, Clue, Map, Blood with their abilities; other kinds have none",
        ),
        E::PlusCounters { .. } => ("exact", "+1/+1 counters (doublers apply)"),
        E::Pump { .. } => (
            "exact",
            "until end of turn, static anthems and Equipment/Aura bonuses",
        ),
        E::Grant { .. } => ("exact", "keywords until end of turn or static"),
        E::GainLife(_) => ("exact", "life gain (\"players can't gain life\" respected)"),
        E::Drain { .. } => (
            "exact",
            "life loss or damage to each / target opponent, gain if the text says",
        ),
        E::AddMana(_) => (
            "exact",
            "mana abilities are mana sources; one-off mana goes to the pool",
        ),
        E::FetchLand { .. } => (
            "exact",
            "searches for a land of a needed colour (tapped if the text says)",
        ),
        E::Reanimate => ("exact", "best creature from your (or any) graveyard"),
        E::Regrowth => ("exact", "best card back to hand"),
        E::Untap(_) => ("exact", "untaps a land or creature"),
        E::GainControl(_) => (
            "exact",
            "steal; \"until end of turn\" returns it and grants haste",
        ),
        E::Copy => (
            "approximated",
            "token copy of a creature; spell copies repeat your last instant/sorcery; \"becomes a copy\" takes size and keywords",
        ),
        E::Empower(_) => ("exact", "Jace token with [-1] surveil 1 / [-3] draw"),
        E::Amass(_) => ("exact", "Army token with counters"),
        E::Goad => ("exact", "must attack someone else until your next turn"),
        E::Proliferate => ("exact", "your counters, loyalty, and opponents' poison"),
        E::ExtraCombat => ("exact", "another combat this turn"),
        E::Blink => ("exact", "exile and return: enters triggers fire again"),
        E::Tutor => ("exact", "best matching card to hand, top or battlefield"),
        E::FreeSpell => (
            "approximated",
            "casts the best affordable card from hand, or the top card, for free",
        ),
        E::Prepared => (
            "exact",
            "the creature becomes prepared; its spell copy can be cast",
        ),
        E::Attach => ("exact", "attaches Equipment / Auras to the best creature"),
        E::Doubler(_) => (
            "approximated",
            "doubles tokens, counters or damage (no stacking order)",
        ),
        E::Fog => ("exact", "prevents combat damage this turn"),
        E::Dig => (
            "approximated",
            "look at the top N (3 if unnamed), take the best",
        ),
        E::OtherCounters(_) => (
            "approximated",
            "shield, stun, loyalty, keyword counters exact; others (plan, lore, hone...) counted for counter goals",
        ),
        E::Recast => (
            "exact",
            "the best instant/sorcery in your graveyard may be cast again (then exiled)",
        ),
        E::Rule(label) => resolve::rule_handling(label),
    }
}

/// Keywords the simulator plays (all of the parser's list).
pub const KEYWORDS_PLAYED: &[&str] = &[
    "flying",
    "reach",
    "trample",
    "menace",
    "deathtouch",
    "lifelink",
    "haste",
    "first strike",
    "double strike",
    "vigilance",
    "indestructible",
    "hexproof",
    "shroud",
    "defender",
    "flash",
    "prowess",
    "ward",
    "protection",
    "storied",
    "teamwork",
    "equip",
    "crew",
    "partner",
    "convoke",
    "improvise",
    "affinity",
    "extort",
    "changeling",
    "landcycling",
    "basic landcycling",
    "cycling",
    "enchant",
    "living weapon",
    "offspring",
    "flanking",
    "fear",
    "intimidate",
    "skulk",
    "toxic",
    "infect",
    "wither",
    "gift",
    "flashback",
    "kicker",
    "overload",
    "sneak",
];

/// Rounds before a game is called on life and board.
pub const MAX_ROUNDS: u32 = 25;

/// `Game::play_land_from` slot for the top card of the library (Ka-Zar).
pub const FROM_LIBRARY_TOP: usize = usize::MAX;

/// What `play` returns when the game is a draw: the last players left the game together
/// (CR 104.4a), so nobody wins.
pub const NO_WINNER: usize = usize::MAX;

/// Does seat `a` skip the draw of this turn (round `round`, `n` players)? Only the starting
/// player of a two-player game, on their first turn; in multiplayer games nobody does (CR
/// 103.8c).
pub fn skips_first_draw(n: usize, round: u32, a: usize) -> bool {
    n == 2 && round == 1 && a == 0
}

/// Plays one game; returns the winner's seat (`NO_WINNER` for a draw).
pub fn play_game(decks: &[&Prepared], rules: &Rules, rng: &mut Rng) -> usize {
    let seed = rng.next();
    let mut g = Game::new(decks, rules, Rng::new(seed));
    play(&mut g)
}

/// Plays a game to its end; returns the winner's seat (`NO_WINNER` for a draw).
pub fn play(g: &mut Game) -> usize {
    play_observed(g, &mut |_| {})
}

/// `play`, with `at_round` called at the start of every round (before its first turn) to
/// look at the game: for collecting positions (`examples/win_fit`). It can't change it.
pub fn play_observed(g: &mut Game, at_round: &mut dyn FnMut(&Game)) -> usize {
    // A log set after `Game::new` still gets statistics (they name who eliminated whom).
    if g.log.is_some() && g.stats.is_none() {
        g.stats = Some(Box::new(audit::Stats::new(g.players.len())));
    }
    for round in 1..=MAX_ROUNDS {
        g.round = round;
        at_round(g);
        if let Some(w) = round_from(g, 0) {
            return w;
        }
    }
    round_limit(g)
}

/// The turns of this round from seat `from` on; the winner if the game ended. (A copy that
/// stops between turns - `Game::play_on` - returns None with `TurnAt::stopped` set.)
fn round_from(g: &mut Game, from: usize) -> Option<usize> {
    let n = g.players.len();
    for a in from..n {
        if !g.players[a].alive {
            continue;
        }
        if g.stops_before(a) {
            return None;
        }
        g.take_turns(a, skips_first_draw(n, g.round, a));
        if let Some(w) = after_turns(g) {
            return Some(w);
        }
        if g.ext.at.stopped {
            return None;
        }
    }
    None
}

/// After a player's turn (and extra turns): the winner if the game has ended.
fn after_turns(g: &mut Game) -> Option<usize> {
    // A replay that has shown its player what it needed stops here (the browser's
    // Play tab, `human::ReplayIo`).
    if g.human.as_ref().is_some_and(|h| h.io.finished()) {
        return Some(NO_WINNER);
    }
    // (Everything put on the stack has resolved or been countered by now.)
    debug_assert!(g.stack.is_empty(), "the stack is empty when a turn ends");
    let mut alive = (0..g.players.len()).filter(|&i| g.players[i].alive);
    let (first, second) = (alive.next(), alive.next());
    match (first, second) {
        (None, _) => {
            g.audit_game_end(NO_WINNER, false, true);
            Some(NO_WINNER)
        }
        (Some(w), None) => {
            g.audit_game_end(w, false, false);
            Some(w)
        }
        _ => None,
    }
}

/// The game hit the round limit: the best standing wins.
fn round_limit(g: &mut Game) -> usize {
    let n = g.players.len();
    let w = (0..n)
        .max_by(|&x, &y| g.standing(x).partial_cmp(&g.standing(y)).unwrap())
        .unwrap_or(0);
    if g.log.is_some() {
        let st: Vec<String> = (0..n)
            .filter(|&p| g.players[p].alive)
            .map(|p| format!("P{} {:.1}", p, g.standing(p)))
            .collect();
        g.note(|| {
            format!(
                "Round limit reached: standings (life + board/2 - 3 x poison): {}",
                st.join(", ")
            )
        });
    }
    g.audit_game_end(w, true, false);
    w
}

/// Win rate of `deck` in `games` 4-player games against random picks from `gauntlet`
/// (25% = as good as the gauntlet decks). `seed` makes results repeatable, so different
/// decks are tested on the same shuffles of opponents.
pub fn win_rate(
    deck: &Deck,
    gauntlet: &[Prepared],
    db: &CardDb,
    rules: &Rules,
    games: u32,
    seed: u64,
) -> f32 {
    if gauntlet.is_empty() {
        return 0.25;
    }
    let me = Prepared::new(deck, db);
    let mut rng = Rng::new(seed);
    let seats = rules.players.clamp(2, 4) as usize;
    let mut wins = 0;
    for g in 0..games {
        // Three different opponents when there are enough (like a real pod).
        let mut picks: Vec<usize> = (0..gauntlet.len()).collect();
        rng.shuffle(&mut picks);
        let mut table: Vec<&Prepared> = (1..seats)
            .map(|i| &gauntlet[picks[(i - 1) % picks.len()]])
            .collect();
        // Rotate our seat so turn order evens out.
        let seat = g as usize % seats;
        table.insert(seat, &me);
        let mut game = Game::new(&table, rules, Rng::new(rng.next()));
        if rules.focus_us > 1.0 {
            game.ext.hated = Some((seat, rules.focus_us));
        }
        if play(&mut game) == seat {
            wins += 1;
        }
    }
    wins as f32 / games.max(1) as f32
}

/// Opponent decks for playtesting: one per other player in the league, from a simulation
/// of their season up to `rules.session` (their packs, drafts, rebuilds and Public Pool
/// trades - see `season`), with any real commanders or decklists pinned in
/// `data/opponents.json`. Cached per inputs (see `opponents`).
pub fn gauntlet(db: &CardDb, rules: &Rules, seed: u64) -> Vec<Prepared> {
    crate::opponents::decks(db, rules, seed)
        .iter()
        .map(|d| Prepared::new(d, db))
        .collect()
}
