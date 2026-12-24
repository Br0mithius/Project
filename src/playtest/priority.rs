//! Steps, phases and priority (CR 500 to 514, 117; design step S4 in
//! research/design/stack_priority_layers.md, section 4).
//!
//! S4a: the game knows which step it is in (`GameExtra::step`), and every step in which
//! players get priority passes through one hook, `Game::priority_window`. The hook changes
//! nothing yet; S4c turns it into the priority loop (`priority_round`), with the bots still
//! acting only in today's windows.

use super::ai;
use super::compile::*;
use super::state::Game;

/// Where a bot gets priority (`Game::bot_priority`, `ai::respond`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// In a step or phase (`GameExtra::step`), with the stack empty.
    Step,
    /// Something is on top of the stack, about to resolve (`Game::stack.last()`): a
    /// triggered or activated ability (`StackKind::Ability`, its announced targets in
    /// `GameExtra::ability_targets`), with no spell under it, or a spell alone on the stack
    /// (`StackKind::Spell`, its announced targets in `SpellOnStack::targets`). Not while
    /// anything is resolving.
    Stack,
}

/// A step or a phase without steps (CR 500.1), in turn order. Combat damage has its
/// first-strike step only when a creature in combat has first or double strike (CR 510.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Step {
    /// Before the first turn (mulligans), and games set up by hand in tests: no turn is
    /// being played, so nothing is checked against a step.
    #[default]
    Setup,
    Untap,
    Upkeep,
    Draw,
    /// The first (precombat) main phase.
    Main1,
    BeginCombat,
    DeclareAttackers,
    DeclareBlockers,
    FirstStrikeDamage,
    CombatDamage,
    EndCombat,
    /// The second main phase, and every additional main phase after a combat.
    Main2,
    End,
    Cleanup,
}

impl Step {
    /// The step's name as the human sees it.
    pub fn name(self) -> &'static str {
        match self {
            Step::Setup => "Setup",
            Step::Untap => "Untap step",
            Step::Upkeep => "Upkeep",
            Step::Draw => "Draw step",
            Step::Main1 => "Precombat main phase",
            Step::BeginCombat => "Beginning of combat",
            Step::DeclareAttackers => "Declare attackers step",
            Step::DeclareBlockers => "Declare blockers step",
            Step::FirstStrikeDamage => "First-strike damage step",
            Step::CombatDamage => "Combat damage step",
            Step::EndCombat => "End of combat step",
            Step::Main2 => "Postcombat main phase",
            Step::End => "End step",
            Step::Cleanup => "Cleanup step",
        }
    }

    /// Do players get priority in this step as a rule (CR 502.4 untap, 514.3 cleanup: only
    /// when something happens)?
    pub fn gives_priority(self) -> bool {
        !matches!(self, Step::Setup | Step::Untap | Step::Cleanup)
    }
}

impl<'a> Game<'a> {
    /// The game enters `step` (CR 500.1). Called once for every step and phase of a turn,
    /// in order; the untap and cleanup steps come here too, though nobody normally gets
    /// priority in them.
    #[inline]
    pub(crate) fn enter_step(&mut self, step: Step) {
        // A step ends with the stack empty (CR 500.2): everything put on it was resolved
        // before the game moves on (design 6.3).
        debug_assert!(self.stack.is_empty(), "{:?} ends with objects on the stack", self.ext.step);
        #[cfg(test)]
        {
            SEEN.with(|v| v.borrow_mut().push(step));
            if step == Step::CombatDamage {
                let ad = self.ext.attack_def.clone();
                ATTACKS_AT_DAMAGE.with(|v| *v.borrow_mut() = ad);
            }
        }
        self.ext.step = step;
        self.fork_check(false);
    }

    /// Players get priority in the current step (CR 117.3a). Waiting triggers go on the
    /// stack and resolve first (CR 117.5). The bots act in their own windows as before (design 4.3 rule 1); the human gets priority here
    /// (`human_priority`).
    #[inline]
    pub(crate) fn priority_window(&mut self) {
        self.priority_window_except(0);
    }

    /// `priority_window` where the seats in `covered` (bit per seat) get today's own window
    /// for this step right after (the defenders before blocks, combat tricks, the end of
    /// turn): the human is not asked twice.
    #[inline]
    pub(crate) fn priority_window_except(&mut self, covered: u32) {
        debug_assert!(self.ext.step.gives_priority());
        // CR 117.5: state-based actions, then waiting triggers, before a player gets
        // priority, repeated until neither does anything (CR 704.3). The check runs at every
        // window: it is skipped cheaply when nothing it reads changed since the last one
        // (`Game::sba`, design 4.1). (`run_pending` already performs state-based actions
        // after each resolution and puts what they set off on the stack, so a second pass
        // finds work only when its loop guard stopped it. Bounded, against loops.)
        self.before_priority();
        // The bots, in turn order from the active player (S5 hooks, off by default).
        let active = self.active;
        self.bot_priority(Window::Step, active);
        if self.human.is_some() {
            self.human_priority(covered);
        }
    }

    /// CR 117.5: state-based actions and waiting triggers until neither does anything.
    fn before_priority(&mut self) {
        for _ in 0..8 {
            self.sba();
            if self.pending.is_empty() {
                break;
            }
            self.run_pending();
        }
    }

    /// The bots get priority (design 4.3, S5): in turn order from seat `from` (the active
    /// player in a step and after something resolved, CR 117.3a-b; the caster after a spell
    /// is cast and the player who acted after an action, 117.3c; 101.4); a bot that acts gets
    /// priority again (117.3c); it ends when every player passed in succession (117.4). What
    /// a bot does is `ai::respond`, called only for a seat whose window rules are on
    /// (`ai::window_rules_on`) and that could act at all (`may_respond`). In a step
    /// (`Window::Step`), state-based actions and triggers come between actions; on the stack
    /// (`Window::Stack`) the first action ends the round, so the caller can put new triggers
    /// on the stack and ask again, from the seat returned. At most 8 actions in one round
    /// (design 4.3 rule 3). The seat that acted last, if any.
    ///
    /// (A seat that isn't a bot is passed over: the human gets priority in the steps through
    /// `human_priority`, and not yet with something on the stack.)
    ///
    /// With no window rule in `ai::exp::WINDOW_RULES` this is one constant test (the
    /// engine's speed and games don't change until the pilot adds one).
    #[inline]
    pub(crate) fn bot_priority(&mut self, w: Window, from: usize) -> Option<usize> {
        if !ai::window_rules_any() {
            return None;
        }
        self.bot_priority_round(w, from)
    }

    fn bot_priority_round(&mut self, w: Window, from: usize) -> Option<usize> {
        let n = self.players.len();
        let mut p = from % n;
        let (mut passes, mut actions, mut acted) = (0, 0, None);
        while passes < n && actions < 8 && self.alive_count() > 1 {
            let asked = self.players[p].alive
                && !self.is_human(p)
                && ai::window_rules_on(self, p)
                && self.may_respond(p);
            if asked && ai::respond(self, p, w) {
                acted = Some(p);
                actions += 1;
                passes = 0;
                if w == Window::Stack {
                    break;
                }
                self.before_priority();
                continue;
            }
            passes += 1;
            p = (p + 1) % n;
        }
        acted
    }

    /// The human player gets priority in this step (design 4.3: the real thing), when they
    /// could act (`may_respond`) or stop at every window, unless `covered` says today's
    /// window for this step asks them anyway.
    fn human_priority(&mut self, covered: u32) {
        let Some(seat) = self.human.as_ref().map(|h| h.seat) else {
            return;
        };
        if covered & (1 << seat) != 0
            || !self.players[seat].alive
            || self.alive_count() <= 1
            || !(self.link().opts.stop_every_window || self.may_respond(seat))
        {
            return;
        }
        let what = format!("{} (P{}'s turn)", self.ext.step.name(), self.active);
        self.human_window(seat, &what, |_| {});
    }
}

impl<'a> Game<'a> {
    /// Could player `p` have an action at instant speed now (R2, design 4.2)? Conservative:
    /// never false when they have one; true may still mean nothing they can afford or
    /// target. Looks only at what the player has (cards that could be cast at instant speed
    /// from any zone, abilities that work from the hand or graveyard, cycling, activated
    /// non-mana abilities of their permanents that aren't sorcery-speed, crew), not at
    /// mana, costs, targets, prohibitions or whose turn it is: those only take options
    /// away. The same zones and timing as the human's option list (`human_actions`).
    ///
    /// S4b computes it on demand and only checks it in debug builds; S4c keeps it up to
    /// date in counters for the fast path.
    pub fn may_respond(&self, p: usize) -> bool {
        let pl = &self.players[p];
        let instant = |c: &SimCard| c.is(T_INSTANT) || ai::has_flash(self, p, c);
        let back_instant = |c: &SimCard| {
            c.back
                .as_ref()
                .is_some_and(|b| b.types & T_INSTANT != 0 || b.kw & FLASH != 0)
        };
        let from = |c: &SimCard, hand: bool| {
            c.abilities.iter().any(|ab| match &ab.trig {
                Trig::Activated { extra, .. } => {
                    if hand {
                        extra.from_hand
                    } else {
                        extra.from_graveyard || ab.graveyard_only()
                    }
                }
                _ => false,
            })
        };
        // Spells: the hand (either face, sneak), command zone, Adventures, exile, graveyard.
        let sneak = self.sneak_window(p);
        if pl.hand.iter().any(|&h| {
            let c = &pl.cards[h as usize];
            !c.is(T_LAND) && instant(c)
                || back_instant(c)
                || c.cycling.is_some()
                || from(c, true)
                || sneak && c.sneak.is_some()
        }) {
            return true;
        }
        // (An Adventure may be cast from the command zone and exile too, CR 716.3d; of
        // an opponent's card in exile only the front face.)
        let other_face = |c: &SimCard| c.back_castable() && back_instant(c);
        if pl.command.iter().any(|&(k, _)| {
            let c = &pl.cards[k as usize];
            instant(c) || other_face(c)
        })
            || pl.adventure.iter().any(|&k| instant(&pl.cards[k as usize]))
            || pl.playable.iter().any(|x| {
                let c = self.card(x.card);
                !c.is(T_LAND) && instant(c) || x.card.0 as usize == p && other_face(c)
            })
        {
            return true;
        }
        if pl.graveyard.iter().any(|&k| {
            let c = &pl.cards[k as usize];
            from(c, false)
                || instant(c)
                    && (pl.recast.contains(&k)
                        || c.flashback.is_some()
                        || self.graveyard_type_free(p, c).is_some()
                        || self.beam_cost(p, c).is_some())
        }) {
            return true;
        }
        if (self.rules[p % 8] & R_CREATURES_FROM_TOP != 0
            || pl.library.last().is_some_and(|&k| self.top_artifact(p, &pl.cards[k as usize])))
            && pl.library.last().is_some_and(|&k| instant(&pl.cards[k as usize]))
        {
            return true;
        }
        // (Q, Stacking the Deck: exile a card, cast a copy.)
        if (0..self.ext.later.copied_from_exile.len()).any(|k| self.can_copy_exiled(p, k)) {
            return true;
        }
        // Turning a manifested creature face up (CR 701.40b).
        if self.ext.later.on && (0..self.perms.len()).any(|i| self.turn_up_cost(p, i).is_some()) {
            return true;
        }
        // Permanents: prepared spells, activated abilities, crew.
        self.perms.iter().filter(|x| x.ctrl as usize == p).any(|x| {
            x.prepared && x.card.is_some_and(|r| back_instant(self.card(r)))
                || x.card.is_some_and(|r| self.card(r).crew.is_some())
                || self.activatable(x).any(|(_, a)| {
                    matches!(a.trig, Trig::Activated { sorcery: false, .. }) && !ai::mana_only(a)
                        // Jace's Machinations: its Jaces' loyalty abilities this turn.
                        || matches!(a.trig, Trig::Loyalty(_))
                            && pl.px.jace_instant == self.ext.turn_no
                            && x.is(T_PLANESWALKER)
                            && x.subtypes.iter().any(|s| s == "jace")
                            && x.loyalty_turn != self.ext.turn_no + 1
                })
        })
    }

    /// Can `p` cast a spell for its sneak cost now: in their declare blockers step with an
    /// unblocked attacker to return (CR 702.190a)?
    pub fn sneak_window(&self, p: usize) -> bool {
        p == self.active && self.ext.step == Step::DeclareBlockers && !self.ext.unblocked.is_empty()
    }

    /// Could `p` cast a sorcery now (CR 307.1): their own main phase with an empty stack.
    /// Games set up by hand in tests (`Step::Setup`) count only the active player.
    pub fn sorcery_timing(&self, p: usize) -> bool {
        p == self.active
            && (self.ext.step == Step::Setup
                || matches!(self.ext.step, Step::Main1 | Step::Main2) && self.stack.is_empty())
    }

    /// Debug check of `may_respond` (R2) as player `p` is about to cast or activate: at
    /// instant speed (anything but the active player's main phase with an empty stack), a
    /// player who acts must not have been ruled out. Casts made while something resolves
    /// ("you may cast it without paying its mana cost") aren't priority actions.
    #[inline]
    pub(crate) fn check_may_respond(&self, p: usize) {
        if cfg!(debug_assertions) {
            let sorcery_time = self.ext.step == Step::Setup
                || self.ext.resolving_depth > 0
                || p == self.active
                && matches!(self.ext.step, Step::Main1 | Step::Main2)
                && self.stack.is_empty();
            debug_assert!(
                sorcery_time || self.may_respond(p),
                "P{p} acts in {:?} but may_respond is false",
                self.ext.step
            );
        }
    }
}

// Steps entered on this thread, for the tests (each test runs on its own thread).
#[cfg(test)]
thread_local! {
    static SEEN: std::cell::RefCell<Vec<Step>> = const { std::cell::RefCell::new(Vec::new()) };
    // `ext.attack_def` as the regular combat damage step began.
    static ATTACKS_AT_DAMAGE: std::cell::RefCell<Vec<(u32, u8)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The attackers and the players they attacked, as the last combat damage step on this
/// thread began (tests only).
#[cfg(test)]
pub(crate) fn attacks_at_damage() -> Vec<(u32, u8)> {
    ATTACKS_AT_DAMAGE.with(|v| v.borrow().clone())
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use Step::*;
    use super::super::state::Zone;
    use super::super::{CastOpts, Src};
    use crate::card::Card;

    fn take_seen() -> Vec<Step> {
        SEEN.with(|v| std::mem::take(&mut *v.borrow_mut()))
    }

    /// The steps of one turn of P0 with `attacker` (card 0 or 1) on an otherwise empty board.
    fn steps_with(attacker: u16) -> Vec<Step> {
        let striker = card("Striker", "{2}", "Creature — Soldier", "First strike", Some(("3", "3")));
        let bear = card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2")));
        let d = prep(&[striker, bear]);
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, attacker);
        take_seen();
        g.take_turn(0, false);
        assert!(g.players[1].life < 30, "the creature attacked");
        assert_eq!(g.ext.step, Cleanup);
        take_seen()
    }

    /// A turn passes through its steps in CR order (500.1), with the first-strike damage
    /// step only when a creature in combat has first strike (510.4); priority hooks run only
    /// in steps that give priority (the debug check in `priority_window`).
    #[test]
    fn a_turn_enters_its_steps_in_order() {
        let combat = [Untap, Upkeep, Draw, Main1, BeginCombat, DeclareAttackers, DeclareBlockers];
        let fs = steps_with(0);
        assert_eq!(&fs[..7], &combat, "{fs:?}");
        assert_eq!(&fs[7..], &[FirstStrikeDamage, CombatDamage, EndCombat, Main2, End, Cleanup], "{fs:?}");
        let plain = steps_with(1);
        assert_eq!(&plain[..7], &combat, "{plain:?}");
        assert_eq!(&plain[7..], &[CombatDamage, EndCombat, Main2, End, Cleanup], "{plain:?}");
    }

    /// R2: `may_respond` is false only for a player with nothing at instant speed - lands
    /// (mana abilities), a vanilla creature, a sorcery in hand - and true with an instant,
    /// a flash creature, a cycling card or a non-mana activated ability.
    #[test]
    fn may_respond_is_false_only_without_instant_speed_options() {
        let d = prep(&[
            crate::card::Card::basic_land("Forest", 'G'),
            card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2"))),
            card("Growth", "{G}", "Sorcery", "Put a +1/+1 counter on target creature.", None),
            card("Bolt", "{G}", "Instant", "Bolt deals 4 damage to target creature.", None),
            card("Ambusher", "{1}{G}", "Creature — Cat", "Flash", Some(("3", "2"))),
            card("Pinger", "{2}", "Artifact", "{1}, {T}: Pinger deals 1 damage to any target.", None),
            card("Cycler", "{3}", "Sorcery", "Draw two cards.\nCycling {2}", None),
        ]);
        let mut g = game(&[&d, &d]);
        put(&mut g, 1, 0);
        put(&mut g, 1, 1);
        g.players[1].hand = vec![2, 0];
        g.players[1].graveyard = vec![3];
        assert!(!g.may_respond(1), "lands, a vanilla creature, a sorcery, an instant in the graveyard");
        for (k, what) in [(3u16, "an instant"), (4, "a flash creature"), (6, "a cycling card")] {
            g.players[1].hand = vec![k];
            assert!(g.may_respond(1), "{what} in hand");
        }
        g.players[1].hand.clear();
        put(&mut g, 1, 5);
        assert!(g.may_respond(1), "a non-mana activated ability");
    }

    /// The debug check fires when a player ruled out by `may_respond` acts at instant
    /// speed (only where debug assertions are on: the `checked` profile and `cargo test`).
    #[test]
    #[cfg_attr(not(debug_assertions), ignore)]
    #[should_panic(expected = "may_respond is false")]
    fn the_may_respond_check_catches_an_action_it_ruled_out() {
        let d = prep(&[card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2")))]);
        let mut g = game(&[&d, &d]);
        g.active = 0;
        g.enter_step(DeclareAttackers);
        g.check_may_respond(1);
    }

    /// CR 117.5: a triggered ability still waiting when a player would get priority goes
    /// on the stack and resolves first (in the game this was a trigger of crewing in the
    /// beginning of combat, which waited until after the attack).
    #[test]
    fn waiting_triggers_resolve_before_a_player_gets_priority() {
        let d = prep(&[
            card("Healer", "{2}", "Creature — Cleric", "Whenever another creature enters the battlefield under your control, you gain 1 life.", Some(("1", "1"))),
            card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2"))),
        ]);
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, 0);
        g.enter_card(0, 1, 0, false).unwrap();
        assert!(!g.pending.is_empty(), "the trigger waits");
        let life = g.players[0].life;
        g.enter_step(BeginCombat);
        g.priority_window();
        assert!(g.pending.is_empty());
        assert_eq!(g.players[0].life, life + 1);
    }
    #[test]
    fn state_based_actions_are_performed_before_a_player_gets_priority() {
        let d = prep(&[card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2")))]);
        let mut g = game(&[&d, &d]);
        let bear = put(&mut g, 0, 0);
        g.sba();
        // Lethal damage marked with no check after it, and nothing waiting.
        let i = g.idx(bear).unwrap();
        g.perms[i].damage = 2;
        assert!(g.pending.is_empty());
        g.enter_step(Main1);
        g.priority_window();
        assert!(g.idx(bear).is_none(), "the Bear died before anyone got priority (CR 117.5)");
        // A window with nothing changed skips the check (design 4.1) and finds nothing.
        let skips = super::super::state::SBA_SKIPS.with(|n| n.get());
        g.priority_window();
        assert_eq!(super::super::state::SBA_SKIPS.with(|n| n.get()), skips + 1);
        // A change to a player alone is enough to check again. (Life is a `recalc` input too,
        // so this passes on the battlefield's mark as well: the players' mark is a backstop.)
        g.players[1].life = 0;
        g.priority_window();
        assert!(!g.players[1].alive, "P1 lost at 0 life");
    }

    // ---- S5 hooks: `bot_priority` and `ai::respond`, driven by a stand-in rule.

    thread_local! {
        /// (seat, window, step, life of P0, the top of the stack is a spell) per call.
        static CALLS: std::cell::RefCell<Vec<(usize, Window, Step, i32, bool)>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }

    fn record(g: &mut Game, p: usize, w: Window) -> bool {
        let spell = matches!(g.stack.last(), Some(x) if matches!(x.kind, super::super::state::StackKind::Spell(_)));
        let first = CALLS.with(|c| {
            let mut c = c.borrow_mut();
            let first = !c.iter().any(|x| x.0 == p);
            c.push((p, w, g.ext.step, g.players[0].life, spell));
            first
        });
        // P0 acts once, the first time it is asked (gaining 1 life stands in for a spell).
        if p == 0 && first {
            g.players[0].life += 1;
            return true;
        }
        false
    }

    fn with_responder(f: fn(&mut Game, usize, Window) -> bool) {
        CALLS.with(|c| c.borrow_mut().clear());
        ai::TEST_RESPONDER.with(|r| r.set(Some(f)));
    }

    fn calls() -> Vec<(usize, Window, Step, i32, bool)> {
        ai::TEST_RESPONDER.with(|r| r.set(None));
        CALLS.with(|c| std::mem::take(&mut *c.borrow_mut()))
    }

    fn zap() -> Card {
        card("Zap", "{R}", "Instant", "Zap deals 1 damage to any target.", None)
    }

    #[test]
    fn bots_get_priority_in_turn_order_and_again_after_acting() {
        let d = prep(&[zap()]);
        let mut g = game(&[&d, &d, &d]);
        for p in 0..3 {
            g.players[p].hand = vec![0];
        }
        g.active = 1;
        g.enter_step(Upkeep);
        with_responder(record);
        g.priority_window();
        let seats: Vec<usize> = calls().iter().map(|c| c.0).collect();
        // The active player first (CR 117.3a), then turn order; P0 acts and gets priority
        // again (117.3c); the round ends when all three passed in succession (117.4).
        assert_eq!(seats, vec![1, 2, 0, 0, 1, 2]);
    }

    #[test]
    fn a_seat_with_nothing_to_play_is_not_asked() {
        let d = prep(&[zap()]);
        let mut g = game(&[&d, &d]);
        g.players[1].hand = vec![0];
        g.enter_step(Upkeep);
        with_responder(record);
        g.priority_window();
        assert!(calls().iter().all(|c| c.0 == 1), "P0 holds nothing (may_respond)");
    }

    #[test]
    fn bots_get_priority_with_a_trigger_and_a_spell_on_the_stack() {
        let d = prep(&[
            card("Healer", "{2}", "Creature — Cleric", "Whenever another creature enters the battlefield under your control, you gain 1 life.", Some(("1", "1"))),
            card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2"))),
            zap(),
            Card::basic_land("Mountain", 'R'),
        ]);
        let mut g = game(&[&d, &d]);
        put(&mut g, 0, 0);
        lands(&mut g, 0, 1, 'R');
        g.players[0].hand = vec![2, 2];
        g.players[1].hand = vec![2];
        let life = g.players[0].life;
        with_responder(record);
        g.enter_card(0, 1, 0, false).unwrap();
        g.run_pending();
        let c = calls();
        // With the Healer's trigger on the stack, before it resolves: P0 acts (+1), both pass.
        assert_eq!(c.iter().map(|x| (x.0, x.1, x.3, x.4)).collect::<Vec<_>>(), vec![
            (0, Window::Stack, life, false),
            (0, Window::Stack, life + 1, false),
            (1, Window::Stack, life + 1, false),
        ]);
        assert_eq!(g.players[0].life, life + 2, "then the trigger resolved");
        // A spell: asked with the spell on top, before it resolves, the caster first; P0
        // acts and gets priority again (CR 117.3c), then P1.
        g.enter_step(Main1);
        with_responder(record);
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        let c = calls();
        assert_eq!(c.iter().take(3).map(|x| (x.0, x.1, x.4)).collect::<Vec<_>>(), vec![
            (0, Window::Stack, true),
            (0, Window::Stack, true),
            (1, Window::Stack, true),
        ]);
    }

    thread_local! {
        static KILL_ON: std::cell::Cell<Option<u32>> = const { std::cell::Cell::new(None) };
    }

    fn kill_the_bear(g: &mut Game, p: usize, _w: Window) -> bool {
        // P1 answers the removal by losing its creature first (stands in for a sacrifice).
        KILL_ON.with(|k| k.set(g.stack.last().map(|x| x.id)));
        let Some(i) = g.perms.iter().position(|x| x.ctrl as usize == p && x.is_creature()) else {
            return false;
        };
        g.leave(i, Zone::Graveyard, false);
        true
    }

    #[test]
    fn a_spell_whose_target_is_gone_is_recorded_as_not_resolving() {
        let d0 = prep(&[
            card("Kill", "{B}", "Instant", "Destroy target creature.", None),
            Card::basic_land("Swamp", 'B'),
        ]);
        let d1 = prep(&[card("Bear", "{2}", "Creature — Bear", "", Some(("2", "2"))), zap()]);
        let mut g = game(&[&d0, &d1]);
        lands(&mut g, 0, 1, 'B');
        put(&mut g, 1, 0);
        g.players[0].hand = vec![0];
        g.players[1].hand = vec![1];
        g.enter_step(Main1);
        ai::TEST_RESPONDER.with(|r| r.set(Some(kill_the_bear)));
        assert!(g.cast(0, Src::Hand(0), CastOpts::default()));
        ai::TEST_RESPONDER.with(|r| r.set(None));
        let id = KILL_ON.with(|k| k.get()).expect("P1 was asked with Kill on the stack");
        assert_eq!(g.ext.unresolved, vec![id], "Kill's only target left: it didn't resolve");
        assert!(g.players[0].graveyard.contains(&0));
    }
}
