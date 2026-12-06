//! Steps, phases and priority (CR 500 to 514, 117; design step S4 in
//! research/design/stack_priority_layers.md, section 4).
//!
//! S4a: the game knows which step it is in (`GameExtra::step`), and every step in which
//! players get priority passes through one hook, `Game::priority_window`. The hook changes
//! nothing yet; S4c turns it into the priority loop (`priority_round`), with the bots still
//! acting only in today's windows.

use super::state::Game;

/// A step or a phase without steps (CR 500.1), in turn order. Combat damage has its
/// first-strike step only when a creature in combat has first or double strike (CR 510.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Step {
    #[default]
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
    /// Do players get priority in this step as a rule (CR 502.4 untap, 514.3 cleanup: only
    /// when something happens)?
    pub fn gives_priority(self) -> bool {
        !matches!(self, Step::Untap | Step::Cleanup)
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
        SEEN.with(|v| v.borrow_mut().push(step));
        self.ext.step = step;
    }

    /// Players get priority in the current step (CR 117.3a). S4a: nothing happens here yet;
    /// the bots and the human act in their own windows as before. S4c runs the priority
    /// loop from here.
    #[inline]
    pub(crate) fn priority_window(&mut self) {
        debug_assert!(self.ext.step.gives_priority());
    }
}

// Steps entered on this thread, for the tests (each test runs on its own thread).
#[cfg(test)]
thread_local! {
    static SEEN: std::cell::RefCell<Vec<Step>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use Step::*;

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
}
