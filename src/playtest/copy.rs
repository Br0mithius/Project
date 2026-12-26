//! Copies of a game in progress, for a bot that tries its moves out before choosing one.
//!
//! ```text
//! let mut spare = g.copy();              // once
//! for act in candidates {
//!     g.copy_into(&mut spare);           // reuses the spare's memory
//!     spare.hide_from(p, seed);          // what `p` can't see is dealt again
//!     ai::take_act(&mut spare, p, act);  // or `spare.end_main_phase()`: nothing more
//!     let end = spare.play_on(Until::Turns(4));
//! }
//! ```
//!
//! A turn runs as nested calls, so a copy of the state alone could not go on from the middle
//! of one. Where the turn is during a main phase is therefore kept in the state itself
//! (`TurnAt`), and `Game::play_on` enters the turn again at that point. A copy can be taken
//! at any point of a main phase where no spell or ability is being cast or resolved.
//!
//! The copies are written so that **a new field that isn't plain data doesn't compile until
//! it is listed here**: `..*o` takes over only fields that are `Copy`. `--features
//! verify-copy` plays every bot main phase on copies, and must play the same games.
use super::state::*;
use super::{MAX_ROUNDS, after_turns, ai, round_from, round_limit};

/// Which main phase of a turn is being played.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Place {
    /// None: another part of the turn.
    #[default]
    NotMain,
    /// The first main phase.
    First,
    /// An additional main phase, with more combats to come after it.
    Between,
    /// The second main phase, or an additional one after the last combat.
    Last,
    /// The one main phase of a turn an opponent runs, before its land.
    Hijacked,
}

/// How far `Game::play_on` plays. Turns are only stopped between, never inside.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Until {
    #[default]
    GameOver,
    /// The end of this turn.
    TurnEnd,
    /// The start of this seat's next turn (of any turn, once that seat is out of the game).
    TurnOf(usize),
    /// This many turns after this one, extra turns included.
    Turns(u32),
    /// The end of the game, with a seat's chance to win after so many turns noted on the way
    /// (`search::table`).
    Past(u32, usize),
}

/// Where in the turn the game is, for a copy to play on from.
#[derive(Debug, Clone, Default)]
pub struct TurnAt {
    pub place: Place,
    /// Combat phases begun this turn, and whether the second main phase has come.
    pub combats: u8,
    pub second_main: bool,
    /// This main phase: actions so far, those that couldn't be done, and whether the player
    /// is finished with it (`Game::end_main_phase`).
    pub actions: u8,
    pub failed: Vec<String>,
    pub done: bool,
    /// `Game::play_on`: how far to play, and whether it got there.
    pub until: Until,
    pub stopped: bool,
}

impl TurnAt {
    /// A main phase begins: nothing done in it yet.
    pub(super) fn new_main(&mut self) {
        self.actions = 0;
        self.failed.clear();
        self.done = false;
    }
}

/// A copy of `from` in the storage of `to`, which is left empty.
fn reuse<T: Clone + Default>(to: &mut T, from: &T) -> T {
    let mut v = std::mem::take(to);
    v.clone_from(from);
    v
}

/// `to` becomes a copy of `from`, element by element (`f`), keeping its storage.
fn reuse_list<T: Clone>(to: &mut Vec<T>, from: &[T], f: impl Fn(&mut T, &T)) {
    to.truncate(from.len());
    let kept = to.len();
    for (a, b) in to.iter_mut().zip(from) {
        f(a, b);
    }
    to.extend_from_slice(&from[kept..]);
}

/// `*to = *from`, with the storage of the named fields of `to` used again. Every field that
/// is not named must be `Copy`.
macro_rules! copy_fields {
    ($t:ident, $to:ident, $from:ident, $($f:ident),* $(,)?) => {
        *$to = $t { $($f: reuse(&mut $to.$f, &$from.$f),)* ..*$from }
    };
}

fn copy_perm(to: &mut Perm, from: &Perm) {
    copy_fields!(
        Perm,
        to,
        from,
        subtypes,
        holding,
        exiled_with,
        holding_hand,
        aura_sub,
        temp_subtypes,
        temp_grants,
        copy_back,
        till,
    );
}

fn copy_player<'a>(to: &mut Player<'a>, from: &Player<'a>) {
    copy_player_extra(&mut to.px, &from.px);
    *to = Player {
        px: std::mem::take(&mut to.px),
        library: reuse(&mut to.library, &from.library),
        hand: reuse(&mut to.hand, &from.hand),
        graveyard: reuse(&mut to.graveyard, &from.graveyard),
        exile: reuse(&mut to.exile, &from.exile),
        adventure: reuse(&mut to.adventure, &from.adventure),
        recast: reuse(&mut to.recast, &from.recast),
        command: reuse(&mut to.command, &from.command),
        copy_next: reuse(&mut to.copy_next, &from.copy_next),
        last_ability: reuse(&mut to.last_ability, &from.last_ability),
        last_artifact_ability: reuse(&mut to.last_artifact_ability, &from.last_artifact_ability),
        playable: reuse(&mut to.playable, &from.playable),
        emblems: reuse(&mut to.emblems, &from.emblems),
        turn_reduction: reuse(&mut to.turn_reduction, &from.turn_reduction),
        ..*from
    };
}

fn copy_player_extra(to: &mut PlayerExtra, from: &PlayerExtra) {
    copy_fields!(
        PlayerExtra,
        to,
        from,
        grave_in,
        commander_in_hand,
        commander_away,
        commander_types,
        chosen_type,
        gy_start,
    );
}

fn copy_extra(to: &mut GameExtra, from: &GameExtra) {
    copy_fields!(
        GameExtra,
        to,
        from,
        layer_count,
        effects,
        unresolved,
        protect_offered,
        spell_targets,
        stored_targets,
        announce_out,
        announce_division,
        ability_targets,
        ability_stored,
        step_targets,
        step_now,
        legal_check,
        for_later,
        wanted_side,
        redirecting,
        attack_plains_pumps,
        eot_hit_triggers,
        sac_on_combat_damage,
        parity_chosen,
        sac_unless_walker,
        prev_targets,
        blocked_only_by_haste,
        exile_at_end,
        later,
        mbc,
        last_tokens,
        must_be_blocked,
        arriving,
        discard_seen,
        temp_artifacts,
        gone,
        resolutions,
        delayed,
        dmg_hits,
        not_targets,
        while_on,
        control,
        cast_watch,
        cast_probe,
        exiled_for_cost,
        paying,
        reserve,
        ward_extra,
        value_x,
        value_card,
        value_teamwork,
        value_plain,
        planning_rest,
        finality_this_turn,
        hand_power,
        land_pt,
        follow,
        barrage,
        attack_def,
        unblocked,
        sneaked,
        block_of,
        defer_damaged,
        first_struck,
        resolving,
        at,
        block_from,
        sources_memo,
    );
    // (Counting and log notes aren't the game's: a copy starts without them.)
    to.layer_count = None;
    to.gone.clear();
}

impl<'a> Game<'a> {
    /// A copy of the game that plays exactly as this one would (the random numbers to come
    /// included), until something is changed in it. It keeps no log and no statistics, and
    /// asks nobody: a person's seat is played by the bot. For many copies in a row,
    /// `copy_into` is cheaper.
    pub fn copy(&self) -> Game<'a> {
        let mut ext = GameExtra::default();
        copy_extra(&mut ext, &self.ext);
        ext.playout = true;
        Game {
            players: self.players.clone(),
            perms: self.perms.clone(),
            rng: self.rng.clone(),
            dead: self.dead.clone(),
            pending: self.pending.clone(),
            stack: self.stack.clone(),
            log: None,
            last_targets: self.last_targets.clone(),
            vcache: self.vcache.clone(),
            tcache: self.tcache.clone(),
            wcache: self.wcache.clone(),
            last_left: self.last_left.clone(),
            last_countered: self.last_countered.clone(),
            ext,
            recalc_state: Default::default(),
            stats: None,
            human: None,
            mains: None,
            ..*self
        }
    }

    /// `copy`, written over `to` (an earlier copy, of any game at this table): its lists and
    /// strings are used again, so nearly nothing is allocated.
    pub fn copy_into(&self, to: &mut Game<'a>) {
        to.players
            .copy_from(&self.players, |t, f| reuse_list(t, f, copy_player));
        to.perms
            .copy_from(&self.perms, |t, f| reuse_list(t, f, copy_perm));
        reuse_list(&mut to.dead, &self.dead, copy_perm);
        copy_extra(&mut to.ext, &self.ext);
        to.ext.playout = true;
        to.recalc_state.forget();
        *to = Game {
            players: std::mem::take(&mut to.players),
            perms: std::mem::take(&mut to.perms),
            rng: self.rng.clone(),
            dead: std::mem::take(&mut to.dead),
            pending: reuse(&mut to.pending, &self.pending),
            stack: reuse(&mut to.stack, &self.stack),
            log: None,
            last_targets: reuse(&mut to.last_targets, &self.last_targets),
            vcache: reuse(&mut to.vcache, &self.vcache),
            tcache: self.tcache.clone(),
            wcache: self.wcache.clone(),
            last_left: match (to.last_left.take(), &self.last_left) {
                (Some(mut t), Some(f)) => {
                    copy_perm(&mut t, f);
                    Some(t)
                }
                (_, f) => f.clone(),
            },
            last_countered: reuse(&mut to.last_countered, &self.last_countered),
            ext: std::mem::take(&mut to.ext),
            recalc_state: std::mem::take(&mut to.recalc_state),
            stats: None,
            human: None,
            mains: None,
            ..*self
        };
    }

    /// Deals what `seat` can't see again: every other player's hand goes back into their
    /// library, every library is shuffled and the hands are drawn anew, all from `seed`,
    /// which the rest of the game's luck comes from too. The same seed on copies of one
    /// position gives them all the same hands, libraries and luck.
    pub fn hide_from(&mut self, seat: usize, seed: u64) {
        self.reshuffle(seed, Some(seat));
    }

    /// The active player does nothing more in this main phase (`play_on` goes straight on to
    /// combat or the end step).
    pub fn end_main_phase(&mut self) {
        self.ext.at.done = true;
    }

    /// Plays on from a main phase (`GameExtra::at`): the rest of that phase, of the turn and
    /// of the game, as far as `until` says. The winner's seat if the game ended (`NO_WINNER`
    /// for a draw), None if it stopped before that. (Stopped after the last seat's turn, the
    /// next round has already been counted.)
    pub fn play_on(&mut self, until: Until) -> Option<usize> {
        let (a, place) = (self.active, self.ext.at.place);
        assert!(place != Place::NotMain, "a copy plays on from a main phase");
        self.ext.at.until = until;
        self.ext.at.stopped = false;
        if place == Place::Hijacked {
            self.hijacked_main(a);
        } else if self.ext.block_from.is_some() {
            self.after_main(a);
        } else {
            ai::main_phase_on(self, a, place != Place::First);
            self.after_main(a);
        }
        self.finish_turn(a);
        // (Set during an extra turn: `take_turns`.)
        self.players[a].no_powerups = false;
        self.sba();
        self.more_turns(a);
        let mut end = after_turns(self);
        if end.is_none() && !self.ext.at.stopped {
            end = round_from(self, a + 1);
        }
        while end.is_none() && !self.ext.at.stopped {
            if self.round >= MAX_ROUNDS {
                return Some(round_limit(self));
            }
            self.round += 1;
            end = round_from(self, 0);
        }
        end
    }

    /// Does `play_on` stop here, before a turn of player `a`?
    pub(super) fn stops_before(&mut self, a: usize) -> bool {
        let stop = match &mut self.ext.at.until {
            Until::GameOver => return false,
            Until::TurnEnd | Until::Turns(0) => true,
            Until::Past(0, p) => {
                let p = *p;
                self.ext.at.until = Until::GameOver;
                super::search::seen_on_the_way(self, p);
                return false;
            }
            Until::Past(n, _) => {
                *n -= 1;
                false
            }
            Until::Turns(n) => {
                *n -= 1;
                false
            }
            Until::TurnOf(p) => *p == a || !self.players[*p].alive,
        };
        self.ext.at.stopped = stop;
        stop
    }

    /// A point a copy can play on from: before each bot main phase action, and before the
    /// land of a turn an opponent runs. Adds a copy to `Game::mains`, if they are kept.
    pub(super) fn keep_copy(&mut self) {
        #[cfg(feature = "verify-copy")]
        self.swap_for_copy();
        if self.mains.is_some() {
            let c = self.copy();
            self.mains.as_mut().unwrap().push(c);
        }
    }

    /// `--features verify-copy`: goes on as a copy of itself.
    #[cfg(feature = "verify-copy")]
    pub(super) fn swap_for_copy(&mut self) {
        if self.human.is_some() {
            return;
        }
        let mut c = self.copy();
        // (Over a used game too, so that both ways of copying are checked: every so often one
        // that has really played on, with the emblems, tokens and delayed triggers of its own
        // future.)
        if self.ext.playout || self.tick % 8 != 0 {
            c.players[0].library.clear();
            c.perms.clear();
        } else {
            c.hide_from(self.active, self.tick);
            c.play_on(Until::Turns(3));
        }
        self.copy_into(&mut c);
        c.log = self.log.take();
        c.stats = self.stats.take();
        c.mains = self.mains.take();
        c.ext.playout = self.ext.playout;
        c.ext.layer_count = self.ext.layer_count.take();
        c.ext.gone = std::mem::take(&mut self.ext.gone);
        *self = c;
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::{card, game, prep};
    use super::super::*;
    use super::*;
    use crate::card::Card;

    /// Two small creature decks with lands and removal, full libraries.
    pub fn deck() -> Prepared {
        let mut cards: Vec<Card> = (0..14)
            .map(|k| {
                let pt = ["1", "2", "3"][k % 3];
                let cost = ["{G}", "{1}{G}", "{2}{G}"][k % 3];
                let name = format!("Bear {k}");
                let text = if k % 4 == 0 {
                    "When this creature enters, draw a card."
                } else {
                    ""
                };
                card(&name, cost, "Creature — Bear", text, Some((pt, pt)))
            })
            .collect();
        cards.push(card(
            "Zap",
            "{R}",
            "Instant",
            "Zap deals 3 damage to any target.",
            None,
        ));
        cards.push(Card::basic_land("Forest", 'G'));
        cards.push(Card::basic_land("Mountain", 'R'));
        prep(&cards)
    }

    /// A game about to start round 3 with hands, libraries, and an extra combat, an extra
    /// main phase and an extra turn waiting for player 0.
    pub fn start(d: &Prepared) -> Game<'_> {
        let mut g = game(&[d, d, d]);
        for p in 0..3 {
            let mut lib: Vec<u16> = (0..14)
                .chain([14; 4])
                .chain([15; 9])
                .chain([16; 7])
                .collect();
            g.rng.shuffle(&mut lib);
            g.players[p].hand = lib.split_off(lib.len() - 7);
            g.players[p].library = lib.into();
        }
        g.players[0].extra_combats = 1;
        g.players[0].extra_mains = 1;
        g.players[0].extra_turns = 1;
        g
    }

    #[test]
    fn a_copy_plays_on_as_its_game_does() {
        let d = deck();
        let mut g = start(&d);
        g.log = Some(Vec::new());
        g.mains = Some(Vec::new());
        let w = play(&mut g);
        let log = g.log.take().unwrap();
        let mains = g.mains.take().unwrap();
        // Every kind of main phase was seen, and one in an extra turn.
        for place in [Place::First, Place::Between, Place::Last] {
            assert!(mains.iter().any(|m| m.ext.at.place == place), "{place:?}");
        }
        assert!(
            mains.iter().any(|m| m.players[0].no_powerups),
            "an extra turn"
        );
        assert!(
            mains.iter().any(|m| m.ext.at.combats > 1),
            "a second combat"
        );
        let mut spare = mains[mains.len() / 2].copy();
        for m in &mains {
            // (Over a copy that has just played to another end.)
            m.copy_into(&mut spare);
            let mut fresh = m.copy();
            for c in [&mut spare, &mut fresh] {
                assert!(c.ext.playout && c.log.is_none() && c.mains.is_none());
                c.log = Some(Vec::new());
                assert_eq!(c.play_on(Until::GameOver), Some(w));
                assert_eq!(c.round, g.round);
                let told = c.log.take().unwrap();
                // (A copy keeps no statistics: it doesn't number the turns, nor say who was
                // eliminated by whom, a few lines of the game's own log.)
                let turns = |l: &&String| !l.contains("'s turn ");
                let told: Vec<&String> = told.iter().filter(turns).collect();
                let mut rest = log.iter().filter(turns).rev();
                let mut left_out = 0;
                for l in told.iter().rev() {
                    left_out += rest.by_ref().take_while(|x| x != l).count();
                }
                assert!(!told.is_empty() && left_out <= 3, "{left_out} lines differ");
            }
        }
    }

    #[test]
    fn playing_on_stops_between_turns() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        // Player 0's first turn, with an extra turn after it.
        let m = &mains[0];
        assert_eq!((m.active, m.round, m.players[0].extra_turns), (0, 1, 1));
        let stop = |until| {
            let mut c = m.copy();
            assert_eq!(c.play_on(until), None);
            // (The seat that played last, the round, and how many turns were begun.)
            (c.active, c.round, c.ext.turn_no - m.ext.turn_no)
        };
        assert_eq!(stop(Until::TurnEnd), (0, 1, 0));
        assert_eq!(stop(Until::Turns(0)), (0, 1, 0));
        assert_eq!(
            stop(Until::TurnOf(0)),
            (0, 1, 0),
            "the extra turn is their next"
        );
        assert_eq!(stop(Until::Turns(1)), (0, 1, 1));
        assert_eq!(stop(Until::TurnOf(1)), (0, 1, 1));
        assert_eq!(stop(Until::Turns(3)), (2, 2, 3), "the next round has come");
        assert_eq!(stop(Until::Turns(4)), (0, 2, 4));
        let mut c = m.copy();
        c.players[0].extra_turns = 0;
        assert_eq!(c.play_on(Until::TurnOf(0)), None);
        assert_eq!((c.active, c.round), (2, 2), "a round later");
        // A seat that is out has no next turn: it stops at once.
        let mut c = m.copy();
        c.players[2].alive = false;
        assert_eq!(c.play_on(Until::TurnOf(2)), None);
        assert_eq!(c.ext.turn_no, m.ext.turn_no);
    }

    #[test]
    fn hidden_cards_are_dealt_alike_for_every_choice() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        let m = &mains[0];
        let deal = |seed| {
            let mut c = m.copy();
            c.hide_from(0, seed);
            let zones: Vec<_> = c
                .players
                .iter()
                .map(|p| (p.hand.clone(), p.library.clone()))
                .collect();
            (zones, c.rng.next())
        };
        let (a, b, other) = (deal(5), deal(5), deal(6));
        assert_eq!(a, b, "the same seed, the same cards and luck");
        assert_ne!(a, other);
        assert_eq!(a.0[0].0, m.players[0].hand, "their own hand stays");
        for p in 1..3 {
            assert_ne!(a.0[p].0, m.players[p].hand);
            let all = |h: &[u16], l: &[u16]| {
                let mut v = [h, l].concat();
                v.sort();
                v
            };
            assert_eq!(a.0[p].0.len(), m.players[p].hand.len());
            assert_eq!(
                all(&a.0[p].0, &a.0[p].1),
                all(&m.players[p].hand, &m.players[p].library)
            );
        }
        // Nothing more in this main phase: no land is played in it.
        let mut c = m.copy();
        assert_eq!(
            (c.ext.at.place, c.players[0].lands_played),
            (Place::First, 0)
        );
        c.end_main_phase();
        let hand = c.players[0].hand.len();
        ai::main_phase_on(&mut c, 0, false);
        assert_eq!(
            (c.players[0].lands_played, c.players[0].hand.len()),
            (0, hand)
        );
    }

    /// Everything a copy must hold, as text, part by part: all of the game but what copies
    /// leave out (`Game::copy`) and what `recalc` remembers. A new field of `Game` doesn't
    /// compile until it is listed; the lists inside print themselves whole.
    fn state(g: &Game) -> Vec<(&'static str, String)> {
        macro_rules! parts {
            ([$($f:ident),* $(,)?], [$($o:ident),* $(,)?]) => {{
                let Game { $($f,)* $($o: _,)* } = g;
                vec![$((stringify!($f), format!("{:?}", $f))),*]
            }};
        }
        let mut v = parts!(
            [
                next_id,
                round,
                active,
                start_life,
                died_this_turn,
                dead,
                last_excess,
                focus_card,
                pending,
                stack,
                next_stack_id,
                fog,
                in_combat,
                resolved_this_action,
                focus,
                last_targets,
                last_ctrl,
                targeted,
                actor,
                tick,
                reborn,
                entering_x,
                cur_x,
                casting,
                entering_kicked,
                last_left,
                last_discarded,
                last_countered,
                last_destroyed,
                last_drawn,
                rules,
                end_turn,
                cause,
                leave_why,
                effect_kind,
                dmg_flag,
                quiet_enter,
            ],
            [
                players,
                perms,
                ext,
                rng,
                recalc_state,
                vcache,
                tcache,
                wcache,
                stats,
                human,
                mains,
                log,
            ]
        );
        v.push(("perms", format!("{:?}", *g.perms)));
        v.push(("luck", format!("{:?}", g.rng.clone().next())));
        for p in g.players.iter() {
            let mut p = p.clone();
            p.cards = &[];
            v.push(("player", format!("{p:?}")));
        }
        let mut ext = g.ext.clone();
        ext.playout = false;
        v.push(("ext", format!("{ext:?}")));
        v
    }

    /// A copy holds all of its game's state, whatever the storage it is written over held:
    /// here a later point of the same game, played on, with emblems, delayed triggers and
    /// half a main phase of its own.
    #[test]
    fn a_copy_over_a_used_game_leaves_nothing_behind() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        for (k, m) in mains.iter().enumerate() {
            let mut m = m.copy();
            m.ext.at.failed = vec![format!("a play that failed {k}")];
            m.ext.at.actions = 3;
            if k % 2 == 0 {
                m.players[0].emblems.push(((0, 0), 0));
                m.ext.delayed.push(Delayed::Return {
                    owner: 0,
                    card: 1,
                    ctrl: 0,
                    phase: Phase::End,
                    other_counters: 0,
                    from_graveyard: true,
                });
            }
            let mut spare = mains[mains.len() - 1 - k].copy();
            spare.play_on(Until::Turns(3));
            spare.ext.at.failed.push("the spare's".into());
            spare.players[0].emblems.push(((1, 2), 0));
            spare.players[1].emblems.push(((1, 2), 0));
            spare.ext.delayed.clear();
            spare.recalc();
            spare.recalc();
            m.copy_into(&mut spare);
            for c in [&spare, &m.copy()] {
                for (a, b) in state(c).iter().zip(&state(&m)) {
                    assert_eq!(a, b, "main phase {k}");
                }
                assert!(
                    c.recalc_state.forgotten(),
                    "the spare's last run isn't this game's"
                );
            }
        }
    }

    #[test]
    fn an_extra_turn_ends_and_an_extra_combat_comes_after_the_last_main_phase() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        let extra = mains.iter().find(|m| m.players[0].no_powerups).unwrap();
        let mut c = extra.copy();
        c.play_on(Until::TurnEnd);
        assert!(!c.players[0].no_powerups, "only for the extra turn");
        // A combat granted during the second main phase is still fought.
        let last = mains
            .iter()
            .find(|m| m.ext.at.place == Place::Last)
            .unwrap();
        let mut c = last.copy();
        c.players[c.active].extra_combats = 1;
        c.play_on(Until::TurnEnd);
        assert_eq!(c.ext.at.combats, last.ext.at.combats + 1);
        let mut c = last.copy();
        c.play_on(Until::TurnEnd);
        assert_eq!(c.ext.at.combats, last.ext.at.combats);
    }

    #[test]
    fn a_copy_plays_on_in_a_turn_an_opponent_runs() {
        let d = deck();
        let mut g = start(&d);
        g.mains = Some(Vec::new());
        play(&mut g);
        let mains = g.mains.take().unwrap();
        // The turn after player 0's first main phase began, run by an opponent.
        let mut g = mains[0].copy();
        g.players[0].hand = vec![15, 0, 0];
        g.players[0].extra_combats = 0;
        g.players[0].hijacked = true;
        g.mains = Some(Vec::new());
        g.take_turn(0, false);
        let kept = g.mains.take().unwrap();
        assert_eq!(kept.len(), 1, "one point to play on from, and no bot main phase");
        let m = &kept[0];
        assert_eq!(m.ext.at.place, Place::Hijacked);
        let lands = |c: &Game| {
            let mine = |x: &&Perm| x.ctrl == 0 && x.is(T_LAND);
            c.perms.iter().filter(mine).count()
        };
        let mut c = m.copy();
        assert_eq!(c.play_on(Until::TurnEnd), None);
        // Its land and nothing else: no spell, no combat. The same as in the game itself.
        for c in [&c, &g] {
            assert_eq!((lands(c), c.perms.len()), (lands(m) + 1, m.perms.len() + 1));
            assert_eq!(c.ext.at.combats, m.ext.at.combats);
            assert_eq!(c.ext.at.place, Place::NotMain);
            assert_eq!(c.players[0].hand, g.players[0].hand);
        }
    }
}
