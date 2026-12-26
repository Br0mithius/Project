//! The game: players and their zones, permanents, mana, triggers, casting and the
//! state-based actions (CR 704) that keep it legal.

use super::compile::*;
use super::library::Question;
use super::layers::{push_parts, Change, NOT_ABILITIES};
use crate::abilities::{Effect, Whose};
use crate::analysis::Rng;
use crate::{has, trig_has};
use std::sync::OnceLock;

/// A card in a player's deck list: (whose list, index).
pub type CardRef = (u8, u16);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tok {
    /// A real card.
    None,
    Creature,
    Treasure,
    Food,
    Clue,
    Map,
    Blood,
    Jace,
    Army,
    Germ,
    Other,
    /// A Heartwood: "{T}: Add {R} or {G}".
    Heartwood,
    /// A Lotus: "{T}, Sacrifice this token: Add three mana of any one color".
    Lotus,
    /// "A Planet land token named New Planet with "{T}: Add one mana of any color.""
    NewPlanet,
    /// An Equipment token ("Axe" - "Equipped creature gets +1/+0", equip {2}).
    Equip(i8, i8),
}

/// Which counters replacement effects are asked about (`Game::counters_put`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterKind {
    /// +1/+1 counters.
    Plus,
    /// -1/-1 counters.
    Minus,
    /// Any other kind (loyalty, shield...).
    Other,
    /// Charge counters on an artifact (Lt. Cmdr. Geordi La Forge).
    Charge,
}

/// A part of the game state that notes when it may have been changed: any mutable access
/// sets both of its marks (reading doesn't). The battlefield is one (`Game::perms`):
/// `Game::recalc` skips its work when the battlefield wasn't touched since its last run and
/// nothing else it reads differs (`RecalcInputs`). The players are another (`Game::players`).
/// State-based actions keep the second mark (`touched_since_sba`): `Game::sba` skips its
/// checks when neither was touched since a check that found nothing (design 4.1, R1).
#[derive(Debug, Clone)]
pub struct Tracked<T> {
    v: T,
    /// Bit 0: touched since `clear_touched` (recalc); bit 1: since `clear_sba_touch`.
    touched: u8,
}

impl<T> Tracked<T> {
    pub fn new(v: T) -> Tracked<T> {
        Tracked { v, touched: 3 }
    }

    pub fn touched(&self) -> bool {
        self.touched & 1 != 0
    }

    pub fn clear_touched(&mut self) {
        self.touched &= !1;
    }

    /// Touched since the last `clear_sba_touch`?
    pub fn touched_since_sba(&self) -> bool {
        self.touched & 2 != 0
    }

    pub fn clear_sba_touch(&mut self) {
        self.touched &= !2;
    }

    /// The marks as they are, to put back with `set_marks` (a check that only looks).
    #[cfg(any(test, feature = "verify-recalc"))]
    pub(crate) fn marks(&self) -> u8 {
        self.touched
    }

    #[cfg(any(test, feature = "verify-recalc"))]
    pub(crate) fn set_marks(&mut self, m: u8) {
        self.touched = m;
    }
}

/// (A fresh value counts as touched: `std::mem::take` leaves one behind.)
impl<T: Default> Default for Tracked<T> {
    fn default() -> Tracked<T> {
        Tracked::new(T::default())
    }
}

impl<T> std::ops::Deref for Tracked<T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        &self.v
    }
}

impl<T> std::ops::DerefMut for Tracked<T> {
    #[inline]
    #[cfg_attr(feature = "recalc-trace", track_caller)]
    fn deref_mut(&mut self) -> &mut T {
        #[cfg(feature = "recalc-trace")]
        if self.touched & 1 == 0 {
            recalc_trace::touched(std::panic::Location::caller());
        }
        self.touched = 3;
        &mut self.v
    }
}

impl<'t, T> IntoIterator for &'t Tracked<Vec<T>> {
    type Item = &'t T;
    type IntoIter = std::slice::Iter<'t, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.v.iter()
    }
}

impl<'t, T> IntoIterator for &'t mut Tracked<Vec<T>> {
    type Item = &'t mut T;
    type IntoIter = std::slice::IterMut<'t, T>;
    #[cfg_attr(feature = "recalc-trace", track_caller)]
    fn into_iter(self) -> Self::IntoIter {
        #[cfg(feature = "recalc-trace")]
        if self.touched & 1 == 0 {
            recalc_trace::touched(std::panic::Location::caller());
        }
        self.touched = 3;
        self.v.iter_mut()
    }
}

#[cfg(feature = "recalc-trace")]
/// The first field whose Debug text differs between two values of one struct.
#[cfg(feature = "recalc-trace")]
fn diff_dbg<T: std::fmt::Debug>(a: &T, b: &T, what: &str) -> String {
    let (a, b) = (format!("{:#?}", a), format!("{:#?}", b));
    for (x, y) in a.lines().zip(b.lines()) {
        if x != y {
            let name = x.trim().split(':').next().unwrap_or("");
            return format!("{}.{}", what, name);
        }
    }
    what.to_string()
}

/// `--features recalc-trace`: counts how often `Game::recalc` did its work or skipped it, and
/// which line of code first touched the board (`Tracked`) before each run that a skip could
/// have saved. `recalc_trace::report()` prints the tally (`baseline` does at the end): the
/// top lines are where a write that changes nothing is worth guarding.
#[cfg(feature = "recalc-trace")]
pub mod recalc_trace {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::panic::Location;
    use std::sync::Mutex;

    type Key = (&'static str, u32);
    thread_local! {
        static FIRST: RefCell<Option<Key>> = const { RefCell::new(None) };
    }
    /// (runs, skips, first touch before a run by line).
    static TALLY: Mutex<(u64, u64, Option<HashMap<Key, u64>>)> = Mutex::new((0, 0, None));

    pub fn touched(at: &'static Location<'static>) {
        FIRST.with(|f| {
            let mut f = f.borrow_mut();
            if f.is_none() {
                *f = Some((at.file(), at.line()));
            }
        });
    }

    pub fn ran(worked: bool, was_settled: bool) {
        let first = FIRST.with(|f| f.borrow_mut().take());
        let mut t = TALLY.lock().unwrap();
        if worked {
            t.0 += 1;
            if let (Some(k), true) = (first, was_settled) {
                *t.2.get_or_insert_with(HashMap::new).entry(k).or_default() += 1;
            }
        } else {
            t.1 += 1;
        }
    }

    static WHY: Mutex<Option<HashMap<String, u64>>> = Mutex::new(None);
    pub fn why(w: String) {
        *WHY.lock()
            .unwrap()
            .get_or_insert_with(HashMap::new)
            .entry(w)
            .or_default() += 1;
    }

    pub fn report() {
        let mut w: Vec<(u64, String)> = WHY
            .lock()
            .unwrap()
            .iter()
            .flatten()
            .map(|(k, n)| (*n, k.clone()))
            .collect();
        w.sort_by(|a, b| b.cmp(a));
        for (n, k) in w.iter().take(40) {
            println!("{:9}  input {}", n, k);
        }
        let t = TALLY.lock().unwrap();
        println!("recalc: {} runs, {} skipped", t.0, t.1);
        let mut v: Vec<(u64, Key)> = t.2.iter().flatten().map(|(k, n)| (*n, *k)).collect();
        v.sort_by(|a, b| b.cmp(a));
        for (n, (file, line)) in v.iter().take(40) {
            println!("{:9}  {}:{}", n, file, line);
        }
    }
}

/// What `recalc` works out for one permanent, to see whether a run changed anything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecalcResult {
    id: u32,
    p: i16,
    t: i16,
    eff_kw: u32,
    locked: bool,
    blank: bool,
    animated: bool,
    ward: u8,
    protection: u8,
    hexproof_from: u8,
}

impl RecalcResult {
    fn of(x: &Perm) -> RecalcResult {
        RecalcResult {
            id: x.id,
            p: x.p,
            t: x.t,
            eff_kw: x.eff_kw,
            locked: x.locked,
            blank: x.blank,
            animated: x.animated,
            ward: x.ward,
            protection: x.protection,
            hexproof_from: x.hexproof_from,
        }
    }
}

/// Everything `recalc` can read apart from the battlefield, by value: a condition or a count
/// may look at any of it ("if a creature died this turn", "for each card in your hand",
/// "during your turn"). `recalc` runs again when any of it differs from its last run.
///
/// Each of `Game`, `GameExtra`, `Player` and `PlayerExtra` is taken apart field by field
/// below (`fill`), with no `..`: **a new field doesn't compile until it is listed here**,
/// either copied into these inputs or marked `_` as something `recalc`, `cond_holds`,
/// `count_of`, `dyn_values` and what they call never read. When in doubt, copy it. Tests
/// check every skipped run (`Game::verify_recalc_skip`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecalcInputs {
    game: RecalcGame,
    last_targets: Vec<u32>,
    last_countered: Vec<u32>,
    /// The permanent that last left: which one, its controller (`Cond::LastLeftWasYours`)
    /// and owner, its power and toughness (`x_value`).
    last_left: Option<(u32, u8, u8, i16, i16)>,
    ext: RecalcExt,
    hand_power: Vec<u32>,
    land_pt: Vec<u32>,
    while_on: Vec<WhileOn>,
    players: Vec<RecalcPlayer>,
}

/// `Game`'s plain values.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RecalcGame {
    next_id: u32,
    round: u32,
    active: usize,
    start_life: i32,
    died_this_turn: u8,
    last_excess: i32,
    focus_card: Option<CardRef>,
    fog: bool,
    in_combat: bool,
    resolved_this_action: u32,
    focus: Option<u32>,
    last_ctrl: Option<u8>,
    targeted: bool,
    actor: u8,
    reborn: Option<u32>,
    entering_x: Option<i32>,
    cur_x: Option<i32>,
    casting: Option<(CardRef, bool)>,
    entering_kicked: bool,
    last_discarded: i32,
    last_destroyed: i32,
    last_drawn: i32,
    end_turn: bool,
    dmg_flag: bool,
}

/// The parts of `GameExtra` a condition or a count reads.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RecalcExt {
    countered_mv: Option<u8>,
    last_cast_perm: Option<u32>,
    last_loyalty_cost: u8,
    treasure_spent: bool,
    last_bounced: i32,
    /// The colours of the spell being cast (`cast_probe`: "for each of that spell's colors").
    cast_colors: Option<u8>,
    mana_spent_cast: i32,
}

/// A player's plain values (`Player`, `PlayerExtra`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct RecalcPlayerValues {
    life: i32,
    poison: u8,
    casts: [u8; 3],
    cmd_damage: [[i32; 3]; 8],
    alive: bool,
    lands_played: u8,
    spells_this_turn: u8,
    drawn_this_turn: u8,
    attacked_this_turn: bool,
    gained_life_turn: bool,
    lost_life_turn: bool,
    extra_lands: u8,
    life_gained_turn: i32,
    discarded_turn: u8,
    lost_life_last_turn: bool,
    scried_turn: bool,
    loyalty_turn: bool,
    enduring_story: bool,
    hijacked: bool,
    pool: u8,
    extra_combats: u8,
    extra_mains: u8,
    grudge: [f32; 8],
    last_spell: Option<(CardRef, bool)>,
    inst_sorc_this_turn: u8,
    mulligans: u8,
    extra_turns: u8,
    no_powerups: bool,
    creature_spells_turn: u8,
    noncreature_spells_turn: u8,
    gy_types_used: u16,
    toughness_damage_turn: bool,
    equips_turn: u8,
    free_next: Option<(u8, u16)>,
    attacked_power: i16,
    attack_bonus: Option<(i16, i16, u32)>,
    no_max_hand: u32,
    drew_from_empty: bool,
    noncombat_damaged_turn: bool,
    noncombat_damaged_last_turn: bool,
    milled_turn: u16,
    dilemmas_turn: u16,
    no_attack_turn: u32,
    mountain_bonus: u32,
    jace_instant: u32,
    next_uncounterable: u32,
    identity: u8,
    entered_types: u16,
    hero_turn: bool,
}

/// One player's part of `RecalcInputs`: the plain values and the zones, card by card.
#[derive(Debug, Clone, Default, PartialEq)]
struct RecalcPlayer {
    values: RecalcPlayerValues,
    library: Vec<u16>,
    hand: Vec<u16>,
    graveyard: Vec<u16>,
    exile: Vec<u16>,
    adventure: Vec<u16>,
    recast: Vec<u16>,
    command: Vec<(u16, u8)>,
    copy_next: Vec<(u8, Option<u32>)>,
    emblems: Vec<(CardRef, u16)>,
    turn_reduction: Vec<(u8, u16)>,
    commander_in_hand: Vec<(u16, u8)>,
    commander_away: Vec<(u16, u8, bool)>,
    commander_types: Vec<String>,
    chosen_type: Option<String>,
    gy_start: Vec<u16>,
}

/// The creature type most of these creature cards share.
pub(super) fn most_common_type<'b>(
    deck: &[SimCard],
    cards: impl Iterator<Item = &'b u16>,
) -> Option<String> {
    let mut counts: Vec<(&str, usize)> = Vec::new();
    for &c in cards {
        let card = &deck[c as usize];
        if !card.is(T_CREATURE) {
            continue;
        }
        for s in &card.subtypes {
            match counts.iter_mut().find(|e| e.0 == s) {
                Some(e) => e.1 += 1,
                None => counts.push((s, 1)),
            }
        }
    }
    counts
        .into_iter()
        .max_by_key(|e| e.1)
        .map(|e| e.0.to_string())
}

/// Two lists differ. (Written out: most of these lists are empty or a few entries long, and
/// the general comparison is a library call each time, sixty of them a recalc.)
#[inline(always)]
fn differ<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    if a.len() != b.len() {
        return true;
    }
    for i in 0..a.len() {
        if a[i] != b[i] {
            return true;
        }
    }
    false
}

/// `to` becomes a copy of `from`, keeping its storage.
fn copy_into<T: Clone>(to: &mut Vec<T>, from: &[T]) {
    to.clear();
    to.extend_from_slice(from);
}

impl RecalcInputs {
    /// Compares this with the game's inputs as they are now, piece by piece, bringing each
    /// piece that differs up to date (reusing its storage), and says if all were equal. One
    /// body compares and keeps, so what is compared is exactly what is kept.
    fn sync(&mut self, g: &Game) -> bool {
        let mut same = true;
        macro_rules! piece {
            ($differs:expr, $set:expr) => {
                if $differs {
                    $set;
                    same = false;
                }
            };
        }
        let Game {
            recalc_state: _,
            players,
            perms: _,
            next_id,
            round,
            active,
            rng: _,
            start_life,
            died_this_turn,
            dead: _,
            last_excess,
            focus_card,
            pending: _,
            stack: _,
            // (Only ever handed out as the next stack object's id.)
            next_stack_id: _,
            fog,
            in_combat,
            resolved_this_action,
            log: _,
            focus,
            last_targets,
            last_ctrl,
            targeted,
            actor,
            tick: _,
            vcache: _,
            tcache: _,
            wcache: _,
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
            ext,
            rules: _,
            end_turn,
            stats: _,
            cause: _,
            leave_why: _,
            effect_kind: _,
            dmg_flag,
            // (Read by the game log alone.)
            quiet_enter: _,
            human: _,
            mains: _,
        } = g;
        // (Field by field against the game's own values: a copy built here and compared
        // whole stalls on its freshly written bytes.)
        piece!(self.game.next_id != *next_id, self.game.next_id = *next_id);
        piece!(self.game.round != *round, self.game.round = *round);
        piece!(self.game.active != *active, self.game.active = *active);
        piece!(
            self.game.start_life != *start_life,
            self.game.start_life = *start_life
        );
        piece!(
            self.game.died_this_turn != *died_this_turn,
            self.game.died_this_turn = *died_this_turn
        );
        piece!(
            self.game.last_excess != *last_excess,
            self.game.last_excess = *last_excess
        );
        piece!(
            self.game.focus_card != *focus_card,
            self.game.focus_card = *focus_card
        );
        piece!(self.game.fog != *fog, self.game.fog = *fog);
        piece!(
            self.game.in_combat != *in_combat,
            self.game.in_combat = *in_combat
        );
        piece!(
            self.game.resolved_this_action != *resolved_this_action,
            self.game.resolved_this_action = *resolved_this_action
        );
        piece!(self.game.focus != *focus, self.game.focus = *focus);
        piece!(
            self.game.last_ctrl != *last_ctrl,
            self.game.last_ctrl = *last_ctrl
        );
        piece!(
            self.game.targeted != *targeted,
            self.game.targeted = *targeted
        );
        piece!(self.game.actor != *actor, self.game.actor = *actor);
        piece!(self.game.reborn != *reborn, self.game.reborn = *reborn);
        piece!(
            self.game.entering_x != *entering_x,
            self.game.entering_x = *entering_x
        );
        piece!(self.game.cur_x != *cur_x, self.game.cur_x = *cur_x);
        piece!(self.game.casting != *casting, self.game.casting = *casting);
        piece!(
            self.game.entering_kicked != *entering_kicked,
            self.game.entering_kicked = *entering_kicked
        );
        piece!(
            self.game.last_discarded != *last_discarded,
            self.game.last_discarded = *last_discarded
        );
        piece!(
            self.game.last_destroyed != *last_destroyed,
            self.game.last_destroyed = *last_destroyed
        );
        piece!(
            self.game.last_drawn != *last_drawn,
            self.game.last_drawn = *last_drawn
        );
        piece!(
            self.game.end_turn != *end_turn,
            self.game.end_turn = *end_turn
        );
        piece!(
            self.game.dmg_flag != *dmg_flag,
            self.game.dmg_flag = *dmg_flag
        );
        let left = last_left
            .as_ref()
            .map(|x| (x.id, x.ctrl, x.owner, x.p, x.t));
        piece!(self.last_left != left, self.last_left = left);
        piece!(
            differ(&self.last_targets, last_targets),
            copy_into(&mut self.last_targets, last_targets)
        );
        piece!(
            differ(&self.last_countered, last_countered),
            copy_into(&mut self.last_countered, last_countered)
        );
        let GameExtra {
            multi_block_cards: _,
            flyer_bar_cards: _,
            destroying: _,
            attack_plains_pumps: _,
            counter_how: _,
            eot_hit_triggers: _,
            eot_hit_firing: _,
            you_sacrificed_card: _,
            return_modes_used: _,
            sac_on_combat_damage: _,
            parity_chosen: _,
            sac_unless_walker: _,
            prev_targets: _,
            blocked_only_by_haste: _,
            exile_at_end: _,
            later: _,
            mbc: _,
            end_step_mark: _,
            last_tokens: _,
            must_be_blocked: _,
            split_second: _,
            attached_this_way: _,
            effect_ctrl: _,
            effect_serial: _,
            discard_seen: _,
            counters_by: _,
            counters_plus: _,
            counters_entering: _,
            casting_from_hand: _,
            casting_prepared: _,
            temp_artifacts: _,
            mana_spent_cast,
            loyalty_emit: _,
            discard_by: _,
            life_gained_again: _,
            combat_damage_no_player: _,
            shrinking: _,
            own_pick: _,
            ward_spare: _,
            announced_fighter: _,
            effects: _,
            forced_pick: _,
            needs_target: _,
            next_timestamp: _,
            step: _,
            resolving_depth: _,
            unresolved: _,
            protect_offered: _,
            not_resolving: _,
            one_player_pick: _,
            pair: _,
            chosen_creature: _,
            hated: _,
            turn_no: _,
            gone: _,
            treasure_spent,
            last_loyalty_cost,
            countered_mv,
            countered_caster: _,
            nonland_discarded: _,
            resolutions: _,
            delayed: _,
            dmg_hits: _,
            not_targets: _,
            fetch_also: _,
            fetch_type: _,
            resolving_kicked: _,
            that_player: _,
            while_on,
            control: _,
            cast_watch: _,
            cast_target: _,
            entering_cast: _,
            entering_from_hand: _,
            last_cast_perm,
            cast_probe,
            impulse_cast: _,
            draw_step_first: _,
            wheel_declined: _,
            last_bounced,
            exiled_for_cost: _,
            paying: _,
            reserve: _,
            ward_extra: _,
            value_x: _,
            value_card: _,
            value_teamwork: _,
            value_plain: _,
            planning_rest: _,
            finality_this_turn: _,
            hand_power,
            land_pt,
            alone_emit: _,
            noncombat_hit: _,
            milled_creatures: _,
            exiled_creatures: _,
            no_deck_loss: _,
            you_sacrificed: _,
            short_discards: _,
            follow: _,
            barrage: _,
            connive_nonland: _,
            attack_def: _,
            unblocked: _,
            sneaked: _,
            enter_as_food: _,
            arriving: _,
            block_of: _,
            must_target: _,
            full_price: _,
            defer_damaged: _,
            first_struck: _,
            ward_countered: _,
            redirected: _,
            deaths_announced: _,
            resolving: _,
            no_regen: _,
            at: _,
            playout: _,
            // (L0's tally, written after a recalc; S3a's target announcement, read while a
            // spell is cast or resolves and by the search for targets.)
            layer_count: _,
            announcing: _,
            announcing_id: _,
            spell_targets: _,
            stored_targets: _,
            target_total: _,
            resolving_uncounterable: _,
            announce_out: _,
            announce_division: _,
            fight_bonus: _,
            ability_targets: _,
            ability_stored: _,
            step_targets: _,
            step_now: _,
            legal_check: _,
            for_later: _,
            wanted_side: _,
            redirecting: _,
            // (Answers remembered from the board, not a value of the game.)
            sources_memo: _,
            attack_try: _,
            block_from: _,
        } = ext;
        piece!(
            self.ext.countered_mv != *countered_mv,
            self.ext.countered_mv = *countered_mv
        );
        piece!(
            self.ext.last_cast_perm != *last_cast_perm,
            self.ext.last_cast_perm = *last_cast_perm
        );
        piece!(
            self.ext.last_loyalty_cost != *last_loyalty_cost,
            self.ext.last_loyalty_cost = *last_loyalty_cost
        );
        piece!(
            self.ext.treasure_spent != *treasure_spent,
            self.ext.treasure_spent = *treasure_spent
        );
        piece!(
            self.ext.last_bounced != *last_bounced,
            self.ext.last_bounced = *last_bounced
        );
        piece!(
            self.ext.cast_colors != cast_probe.as_ref().map(|x| x.colors),
            self.ext.cast_colors = cast_probe.as_ref().map(|x| x.colors)
        );
        // (No static ability reads this today, but `x_value` does, and `dyn_values` can
        // reach `x_value`: when in doubt, compared.)
        piece!(
            self.ext.mana_spent_cast != *mana_spent_cast,
            self.ext.mana_spent_cast = *mana_spent_cast
        );
        piece!(
            differ(&self.hand_power, hand_power),
            copy_into(&mut self.hand_power, hand_power)
        );
        piece!(
            differ(&self.land_pt, land_pt),
            copy_into(&mut self.land_pt, land_pt)
        );
        piece!(
            differ(&self.while_on, while_on),
            copy_into(&mut self.while_on, while_on)
        );
        piece!(
            self.players.len() != players.len(),
            self.players.resize_with(players.len(), Default::default)
        );
        for (to, pl) in self.players.iter_mut().zip(players.iter()) {
            let Player {
                cards: _,
                ai_flags: _,
                ai_profile: _,
                life,
                poison,
                library,
                hand,
                graveyard,
                exile,
                adventure,
                recast,
                command,
                casts,
                cmd_damage,
                alive,
                lands_played,
                spells_this_turn,
                drawn_this_turn,
                attacked_this_turn,
                gained_life_turn,
                lost_life_turn,
                extra_lands,
                life_gained_turn,
                discarded_turn,
                lost_life_last_turn,
                scried_turn,
                loyalty_turn,
                enduring_story,
                hijacked,
                pool,
                extra_combats,
                extra_mains,
                grudge,
                last_spell,
                copy_next,
                inst_sorc_this_turn,
                last_ability: _,
                last_artifact_ability: _,
                mulligans,
                px,
                extra_turns,
                no_powerups,
                creature_spells_turn,
                noncreature_spells_turn,
                gy_types_used,
                playable: _,
                toughness_damage_turn,
                emblems,
                equips_turn,
                turn_reduction,
                free_next,
                attacked_power,
                attack_bonus,
            } = pl;
            let PlayerExtra {
                no_max_hand,
                commander_in_hand,
                commander_away,
                drew_from_empty,
                noncombat_damaged_turn,
                noncombat_damaged_last_turn,
                milled_turn,
                dilemmas_turn,
                no_attack_turn,
                commander_types,
                chosen_type,
                gy_start,
                mountain_bonus,
                jace_instant,
                next_uncounterable,
                identity,
                entered_types,
                hero_turn,
                grave_in: _,
            } = px;
            piece!(to.values.life != *life, to.values.life = *life);
            piece!(to.values.poison != *poison, to.values.poison = *poison);
            piece!(to.values.casts != *casts, to.values.casts = *casts);
            piece!(
                to.values.cmd_damage != *cmd_damage,
                to.values.cmd_damage = *cmd_damage
            );
            piece!(to.values.alive != *alive, to.values.alive = *alive);
            piece!(
                to.values.lands_played != *lands_played,
                to.values.lands_played = *lands_played
            );
            piece!(
                to.values.spells_this_turn != *spells_this_turn,
                to.values.spells_this_turn = *spells_this_turn
            );
            piece!(
                to.values.drawn_this_turn != *drawn_this_turn,
                to.values.drawn_this_turn = *drawn_this_turn
            );
            piece!(
                to.values.attacked_this_turn != *attacked_this_turn,
                to.values.attacked_this_turn = *attacked_this_turn
            );
            piece!(
                to.values.gained_life_turn != *gained_life_turn,
                to.values.gained_life_turn = *gained_life_turn
            );
            piece!(
                to.values.lost_life_turn != *lost_life_turn,
                to.values.lost_life_turn = *lost_life_turn
            );
            piece!(
                to.values.extra_lands != *extra_lands,
                to.values.extra_lands = *extra_lands
            );
            piece!(
                to.values.life_gained_turn != *life_gained_turn,
                to.values.life_gained_turn = *life_gained_turn
            );
            piece!(
                to.values.discarded_turn != *discarded_turn,
                to.values.discarded_turn = *discarded_turn
            );
            piece!(
                to.values.lost_life_last_turn != *lost_life_last_turn,
                to.values.lost_life_last_turn = *lost_life_last_turn
            );
            piece!(
                to.values.scried_turn != *scried_turn,
                to.values.scried_turn = *scried_turn
            );
            piece!(
                to.values.loyalty_turn != *loyalty_turn,
                to.values.loyalty_turn = *loyalty_turn
            );
            piece!(
                to.values.enduring_story != *enduring_story,
                to.values.enduring_story = *enduring_story
            );
            piece!(
                to.values.hijacked != *hijacked,
                to.values.hijacked = *hijacked
            );
            piece!(to.values.pool != *pool, to.values.pool = *pool);
            piece!(
                to.values.extra_combats != *extra_combats,
                to.values.extra_combats = *extra_combats
            );
            piece!(
                to.values.extra_mains != *extra_mains,
                to.values.extra_mains = *extra_mains
            );
            piece!(to.values.grudge != *grudge, to.values.grudge = *grudge);
            piece!(
                to.values.last_spell != *last_spell,
                to.values.last_spell = *last_spell
            );
            piece!(
                to.values.inst_sorc_this_turn != *inst_sorc_this_turn,
                to.values.inst_sorc_this_turn = *inst_sorc_this_turn
            );
            piece!(
                to.values.mulligans != *mulligans,
                to.values.mulligans = *mulligans
            );
            piece!(
                to.values.extra_turns != *extra_turns,
                to.values.extra_turns = *extra_turns
            );
            piece!(
                to.values.no_powerups != *no_powerups,
                to.values.no_powerups = *no_powerups
            );
            piece!(
                to.values.creature_spells_turn != *creature_spells_turn,
                to.values.creature_spells_turn = *creature_spells_turn
            );
            piece!(
                to.values.noncreature_spells_turn != *noncreature_spells_turn,
                to.values.noncreature_spells_turn = *noncreature_spells_turn
            );
            piece!(
                to.values.gy_types_used != *gy_types_used,
                to.values.gy_types_used = *gy_types_used
            );
            piece!(
                to.values.toughness_damage_turn != *toughness_damage_turn,
                to.values.toughness_damage_turn = *toughness_damage_turn
            );
            piece!(
                to.values.equips_turn != *equips_turn,
                to.values.equips_turn = *equips_turn
            );
            piece!(
                to.values.free_next != *free_next,
                to.values.free_next = *free_next
            );
            piece!(
                to.values.attacked_power != *attacked_power,
                to.values.attacked_power = *attacked_power
            );
            piece!(
                to.values.attack_bonus != *attack_bonus,
                to.values.attack_bonus = *attack_bonus
            );
            piece!(
                to.values.no_max_hand != *no_max_hand,
                to.values.no_max_hand = *no_max_hand
            );
            piece!(
                to.values.entered_types != *entered_types,
                to.values.entered_types = *entered_types
            );
            piece!(to.values.hero_turn != *hero_turn, to.values.hero_turn = *hero_turn);
            piece!(
                to.values.drew_from_empty != *drew_from_empty,
                to.values.drew_from_empty = *drew_from_empty
            );
            piece!(
                to.values.noncombat_damaged_turn != *noncombat_damaged_turn,
                to.values.noncombat_damaged_turn = *noncombat_damaged_turn
            );
            piece!(
                to.values.noncombat_damaged_last_turn != *noncombat_damaged_last_turn,
                to.values.noncombat_damaged_last_turn = *noncombat_damaged_last_turn
            );
            piece!(
                to.values.milled_turn != *milled_turn,
                to.values.milled_turn = *milled_turn
            );
            piece!(
                to.values.dilemmas_turn != *dilemmas_turn,
                to.values.dilemmas_turn = *dilemmas_turn
            );
            piece!(
                to.values.no_attack_turn != *no_attack_turn,
                to.values.no_attack_turn = *no_attack_turn
            );
            piece!(
                to.values.mountain_bonus != *mountain_bonus,
                to.values.mountain_bonus = *mountain_bonus
            );
            piece!(
                to.values.jace_instant != *jace_instant,
                to.values.jace_instant = *jace_instant
            );
            piece!(
                to.values.next_uncounterable != *next_uncounterable,
                to.values.next_uncounterable = *next_uncounterable
            );
            piece!(
                to.values.identity != *identity,
                to.values.identity = *identity
            );
            piece!(
                differ(&to.library, library.unseen()),
                copy_into(&mut to.library, library.unseen())
            );
            piece!(differ(&to.hand, hand), copy_into(&mut to.hand, hand));
            piece!(
                differ(&to.graveyard, graveyard),
                copy_into(&mut to.graveyard, graveyard)
            );
            piece!(differ(&to.exile, exile), copy_into(&mut to.exile, exile));
            piece!(
                differ(&to.adventure, adventure),
                copy_into(&mut to.adventure, adventure)
            );
            piece!(
                differ(&to.recast, recast),
                copy_into(&mut to.recast, recast)
            );
            piece!(
                differ(&to.command, command),
                copy_into(&mut to.command, command)
            );
            piece!(
                differ(&to.copy_next, copy_next),
                copy_into(&mut to.copy_next, copy_next)
            );
            piece!(
                differ(&to.emblems, emblems),
                copy_into(&mut to.emblems, emblems)
            );
            piece!(
                differ(&to.turn_reduction, turn_reduction),
                copy_into(&mut to.turn_reduction, turn_reduction)
            );
            piece!(
                differ(&to.commander_in_hand, commander_in_hand),
                copy_into(&mut to.commander_in_hand, commander_in_hand)
            );
            piece!(
                differ(&to.commander_away, commander_away),
                copy_into(&mut to.commander_away, commander_away)
            );
            piece!(
                to.commander_types != *commander_types,
                to.commander_types.clone_from(commander_types)
            );
            piece!(
                to.chosen_type != *chosen_type,
                to.chosen_type.clone_from(chosen_type)
            );
            piece!(
                differ(&to.gy_start, gy_start),
                copy_into(&mut to.gy_start, gy_start)
            );
        }
        same
    }
}

#[cfg(test)]
thread_local! {
    /// Tests: how many times `recalc` skipped its work (and was checked) on this thread.
    pub static RECALC_SKIPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// State-based checks skipped on this thread (`Game::sba`).
    pub static SBA_SKIPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl<T> Tracked<T> {
    /// Becomes a copy of `o`, marks included: `f` copies the value (reusing its storage).
    pub(crate) fn copy_from(&mut self, o: &Tracked<T>, f: impl FnOnce(&mut T, &T)) {
        f(&mut self.v, &o.v);
        self.touched = o.touched;
    }
}

impl RecalcState {
    /// Nothing is known about the last run any more: the next `recalc` does its work (which
    /// changes nothing if a skip was due). The storage stays.
    pub(crate) fn forget(&mut self) {
        self.settled = false;
        self.skipped = false;
    }

    #[cfg(test)]
    pub(crate) fn forgotten(&self) -> bool {
        !self.settled && !self.skipped
    }
}

/// What `recalc` remembers of its last run (`Game::recalc`).
#[derive(Debug, Clone, Default)]
pub struct RecalcState {
    /// The last run changed nothing: another run on the same board wouldn't either.
    settled: bool,
    /// The last call skipped its work (`Game::sba` reads it).
    skipped: bool,
    /// What the last run's board reads apart from the battlefield (`Game::recalc_reads`).
    reads: u8,
    /// Whose turn it was at the last run.
    active: usize,
    /// The life totals and enduring stories at the last run.
    life: [(i32, bool); 8],
    /// The inputs as they were after the last run whose board reads them (`READS_REST`).
    inputs: RecalcInputs,
    /// Scratch space: the results before a run.
    results: Vec<RecalcResult>,
    /// The inputs before this call, to name what changed.
    #[cfg(feature = "recalc-trace")]
    now: RecalcInputs,
    /// The battlefield after the last run, to tell a touch that changed nothing.
    #[cfg(feature = "recalc-trace")]
    seen: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Perm {
    pub id: u32,
    pub owner: u8,
    pub ctrl: u8,
    pub card: Option<CardRef>,
    pub tok: Tok,
    /// A creature token made by this card, with the abilities in its quotes
    /// (`SimCard::token`).
    pub tok_src: Option<CardRef>,
    pub types: u16,
    pub subtypes: Vec<String>,
    pub colors: u8,
    pub base_p: i16,
    pub base_t: i16,
    /// +1/+1 counters minus -1/-1 counters.
    pub counters: i16,
    pub temp_p: i16,
    pub temp_t: i16,
    pub damage: i16,
    pub deathtouched: bool,
    pub loyalty: i16,
    /// Plan, lore, charge and other counters.
    pub other_counters: i16,
    /// Hone counters among `other_counters`: each grants +1/+0 to the creature the
    /// Equipment is attached to (Sting, Dwalin).
    pub hone: i16,
    pub shield: u8,
    pub stun: u8,
    pub kw: u32,
    /// The keywords in `kw` that came from keyword counters (CR 122.1b): "remove all
    /// counters" takes them away.
    pub kw_counters: u32,
    pub temp_kw: u32,
    pub tapped: bool,
    pub sick: bool,
    pub attached: Option<u32>,
    /// 1 = commander, 2 = second commander (The Prismatic Piper / partner).
    pub commander: u8,
    pub powered: bool,
    /// Its power-up was activated once and may be again ("each power-up ability of
    /// permanents you control can be activated an additional time": Wonder Man).
    pub powered_extra: bool,
    pub born: u32,
    /// The players who goaded it, a bit per player: each goad lasts until that player's
    /// next turn (CR 701.15b; several players can goad the same creature).
    pub goad: u8,
    /// "Can't attack or block" (from an effect or an Aura), worked out by `recalc`.
    pub locked: bool,
    /// Locked by a one-off effect ("target creature can't attack or block for as long as...").
    pub lock_effect: bool,
    pub crewed: bool,
    pub prepared: bool,
    /// One more than the turn (`GameExtra::turn_no`) a loyalty ability of it was last activated: once
    /// each turn (CR 606.3), whoever's turn it is. 0: never.
    pub loyalty_turn: u32,
    /// Cards exiled "until ~ leaves the battlefield".
    pub holding: Vec<(u8, CardRef)>,
    /// Cards this permanent exiled for a linked ability to find later ("search your
    /// library for an artifact card, exile it" ... "put the exiled card into its owner's
    /// hand", Hoarding Dragon). They stay exiled when it leaves.
    pub exiled_with: Vec<(u8, CardRef)>,
    /// Cards exiled from a hand "until ~ leaves the battlefield" (owner, card): they go
    /// back to that hand (Cloak and Dagger, Entwined).
    pub holding_hand: Vec<(u8, u16)>,
    /// How many times it became tapped this turn ("if it's the first time that creature
    /// has become tapped this turn", Captain America, Living Legend).
    pub taps: u8,
    pub activations: u8,
    /// A finality counter: if it would die, it's exiled instead.
    pub finality: bool,
    /// Lost all its abilities (Hellcat back from the dead).
    pub no_abilities: bool,
    /// A token copy sacrificed at the beginning of the end step (Electroduplicate).
    pub sac_at_end: bool,
    /// Modes already chosen ("choose one that hasn't been chosen"), a bit per mode.
    pub modes_used: u32,
    /// This land has "{T}: Add {C}{C}" until that card is cast from exile (Emrakul, the
    /// Exigent Doom's hand ability). The engine taps it for the two colourless only.
    pub cc_until_cast: Option<CardRef>,
    /// Its colours and creature types are set by an Aura ("is a green and white Citizen":
    /// Witness Protection) - the printed ones come back when it leaves.
    pub retyped: bool,
    /// The creature type an Aura adds "in addition to its other types" ("enchanted
    /// permanent is a Construct creature ...": Puppet Crafting), taken away when it leaves.
    pub aura_sub: Option<String>,
    /// A card turned into a Food artifact (Supper for Spiders): it has a Food's ability too.
    pub food: bool,
    /// The colour chosen "as ~ enters" (Heraldic Banner, Uncharted Haven): one WUBRG bit.
    pub chosen_color: u8,
    /// The creature type chosen "as ~ enters" (Banner of Kinship): a `restrict` subtype id.
    pub chosen_type: Option<u16>,
    /// Combat damage it dealt to a player in the last combat damage step ("put that many
    /// incubation counters on it": Drake Hatcher).
    pub hit_amount: i16,
    /// Modes chosen this turn ("choose one that hasn't been chosen this turn": The Vision).
    pub modes_this_turn: u32,
    /// "Is all creature types" while a condition holds (Undercover Skrull): on now.
    pub all_types: bool,
    /// Once-each-turn triggers that already fired this turn (bit per ability).
    pub fired: u32,
    /// Mana value (of the card it is, or copies; 0 for other tokens).
    pub mv: u8,
    /// In combat this turn: declared as an attacker / blocking.
    pub attacking: bool,
    pub blocking: bool,
    /// Dealt damage this turn.
    pub dealt_damage: bool,
    /// Attacked this turn / entered the battlefield this turn.
    pub attacked_turn: bool,
    pub entered_turn: bool,
    /// Players it dealt combat damage to this turn (bit per player).
    pub hit_turn: u8,
    /// It has dealt combat damage at some point.
    pub ever_hit: bool,
    /// The last source that dealt damage to it this turn.
    pub hurt_by: u32,
    /// The last source that dealt it deathtouch damage this turn (for the log).
    pub dt_by: u32,
    /// Got a +1/+1 counter this turn.
    pub countered_turn: bool,
    // Values after static effects (`Game::recalc`).
    pub p: i16,
    pub t: i16,
    pub eff_kw: u32,
    pub ward: u8,
    pub protection: u8,
    /// Hexproof from these colours (bits 0-4) or instants (bit 5), from its card.
    pub hexproof_from: u8,
    /// A transforming double-faced card showing its back face.
    pub transformed: bool,
    /// Lost all its abilities to an Aura ("enchanted creature loses all abilities"), worked
    /// out by `recalc`.
    pub blank: bool,
    /// Made a creature by an Aura ("enchanted permanent is a Construct creature"), by `recalc`.
    pub animated: bool,
    /// A creature until end of turn ("this land becomes a 0/0 Elemental creature until end of
    /// turn").
    pub temp_creature: bool,
    /// Card types (`T_*`) it has until end of turn only ("becomes an artifact creature").
    pub temp_types: u16,
    /// Creature types it has until end of turn only ("becomes a Dinosaur Hero").
    pub temp_subtypes: Vec<String>,
    /// Lost all its abilities until end of turn (Flourishing Grapple).
    pub temp_blank: bool,
    /// The timestamp of the effect that set `temp_blank`.
    pub temp_blank_ts: u32,
    /// The keyword abilities in `temp_kw` with the timestamps of the effects that granted
    /// them (`Perm::grant_eot`), for layer 6 in timestamp order.
    pub temp_grants: Vec<(u32, u32)>,
    /// What it was before it became a copy of something (CR 707.2): its own card and
    /// copiable values, to go back to when the copy effect ends (`Game::end_copy`). While
    /// it's a copy, `card` is the card it copies.
    pub copy_back: Option<Box<CopyBack>>,
    /// The latest timestamp among the effects that take all its abilities away, 0 if none:
    /// worked out by `recalc` (keyword grants older than it don't apply).
    pub loss_ts: u32,
    /// "Has base power and toughness 4/5 until end of turn".
    pub temp_base: Option<(i16, i16)>,
    /// "When this creature dies, return it to the battlefield tapped" until end of turn:
    /// `RETURNS` plus `RETURNS_COUNTER` (Undying Malice: with a +1/+1 counter) or
    /// `RETURNS_TREASURE` (Fake Your Own Death: and you create a Treasure).
    pub returns_on_death: u8,
    /// The card named as it entered (Sorcerous Spyglass).
    pub named: Option<CardRef>,
    /// "+N/+M until your next turn": (power, toughness, whose next turn ends it), one
    /// entry per player whose effects it is under (each ends on that player's turn).
    pub till: Vec<(i16, i16, u8)>,
    /// Its timestamp (CR 613.7d-e): set when it enters, and again when it becomes attached
    /// to an object. From `GameExtra::next_timestamp`, not its id (design R9).
    pub timestamp: u32,
    /// The timestamp of the effect that set `temp_base` (CR 613.7b).
    pub temp_base_ts: u32,
    /// Regeneration shields (CR 701.19): the next destruction this turn taps it, removes
    /// its damage and takes it out of combat instead.
    pub regen: u8,
}

/// The largest power, toughness, counter count or boost the engine keeps: sums past it
/// stay at the cap instead of wrapping an `i16` (counter doublers reach it in real games).
/// Half of `i16::MAX`, so that twice a stat, or the sum of two, still fits an `i16`.
pub const STAT_CAP: i16 = 16_383;

/// `n` as a stat: capped at `STAT_CAP` either way.
pub fn stat(n: i32) -> i16 {
    n.clamp(-(STAT_CAP as i32), STAT_CAP as i32) as i16
}

/// `a + b` as a stat (`stat`).
pub fn stat_add(a: i16, b: i32) -> i16 {
    stat((a as i32).saturating_add(b))
}

impl Perm {
    /// The card this permanent is (where it goes when it leaves, what comes back from
    /// exile), not the card it is copying (CR 707.2): `card` is the copied card while it's
    /// a copy.
    pub fn own_card(&self) -> Option<CardRef> {
        self.copy_back.as_ref().map_or(self.card, |b| b.card)
    }

    /// Does it have a counter of any kind on it?
    pub fn has_counters(&self) -> bool {
        self.counters != 0
            || self.other_counters > 0
            || self.shield > 0
            || self.stun > 0
            || self.kw_counters != 0
            || self.finality
            || self.loyalty > 0 && self.is(T_PLANESWALKER)
    }

    /// The power and toughness its "until your next turn" effects add, all players' together.
    pub fn till_pt(&self) -> (i16, i16) {
        self.till.iter().fold((0, 0), |(p, t), e| {
            (stat_add(p, e.0 as i32), stat_add(t, e.1 as i32))
        })
    }

    /// Keywords `kw` until end of turn, from an effect with timestamp `ts`.
    pub fn grant_eot(&mut self, kw: u32, ts: u32) {
        self.temp_kw |= kw;
        let k = kw & !NOT_ABILITIES;
        if k != 0 {
            self.temp_grants.push((k, ts));
        }
    }

    /// The "until your next turn" effects of these players (a bit each) end (CR 611.2a).
    pub fn end_till(&mut self, players: u8) {
        if !self.till.is_empty() {
            self.till.retain(|t| players & 1 << (t.2 % 8) == 0);
        }
    }

    pub fn is(&self, t: u16) -> bool {
        self.types & t != 0
    }

    /// Is it a permanent of one of these card types ("sacrifice an artifact or creature")?
    /// `T_NONLAND` is any permanent that isn't a land (a basic land's `T_BASIC` is in it).
    pub fn fits_types(&self, types: u16) -> bool {
        if types == super::compile::T_NONLAND {
            return !self.is(super::compile::T_LAND);
        }
        self.is(types) || types & super::compile::T_CREATURE != 0 && self.is_creature()
    }

    /// Card types and creature types it has until end of turn (only those it lacks; they go
    /// at the cleanup step).
    pub fn add_types_eot(&mut self, types: u16, subtypes: &[String]) {
        let new = types & !self.types;
        self.types |= new;
        self.temp_types |= new;
        for s in subtypes {
            if !self.subtypes.iter().any(|t| t == s) {
                self.subtypes.push(s.clone());
                self.temp_subtypes.push(s.clone());
            }
        }
    }

    /// Creature types it loses until end of turn, all but `keep`: noted in `temp_subtypes`
    /// with a "-", for the cleanup to give back.
    pub fn lose_types_eot(&mut self, keep: &[String]) {
        // (On a creature that isn't a land or an artifact, every subtype is a creature type.)
        if self.is(T_LAND) || self.is(T_ARTIFACT) || self.is(T_ENCHANTMENT) {
            return;
        }
        for s in std::mem::take(&mut self.subtypes) {
            if keep.contains(&s) {
                self.subtypes.push(s);
            } else if let Some(k) = self.temp_subtypes.iter().position(|t| *t == s) {
                self.temp_subtypes.remove(k);
            } else {
                self.temp_subtypes.push(format!("-{s}"));
            }
        }
    }

    /// A Treasure: the usual token, or a creature that is one too (Vraska's Sculpture
    /// Treasure), with "{T}, Sacrifice this token: Add one mana of any color".
    pub fn is_treasure(&self) -> bool {
        self.tok == Tok::Treasure
            || self.tok == Tok::Creature
                && self.is(T_ARTIFACT)
                && self.subtypes.iter().any(|s| s == "treasure")
    }

    pub fn is_creature(&self) -> bool {
        self.is(T_CREATURE) || self.crewed || self.animated || self.temp_creature
    }

    pub fn has(&self, kw: u32) -> bool {
        self.eff_kw & kw != 0
    }

    pub fn is_token(&self) -> bool {
        (self.card.is_none() || self.tok != Tok::None)
            // (A card that is a copy of a token isn't one: Dominion Saboteur.)
            && self.copy_back.as_ref().is_none_or(|b| b.card.is_none() || b.tok != Tok::None)
    }
}

impl Player<'_> {
    /// `PlayerExtra::chosen_type`, noted as an answer about the whole deck (`Library::ask`).
    pub fn deck_type(&self) -> &Option<String> {
        self.library.ask(Question::Type);
        &self.px.chosen_type
    }
}

#[derive(Debug, Clone)]
pub struct Player<'a> {
    pub cards: &'a [SimCard],
    /// The seat's experimental AI behaviours (`Prepared::ai_flags`).
    pub ai_flags: super::ai::exp::Bits,
    /// The deck's own play settings (`Prepared::ai_profile`).
    pub ai_profile: super::ai::exp::Bits,
    pub life: i32,
    pub poison: u8,
    pub library: super::library::Library,
    pub hand: Vec<u16>,
    pub graveyard: Vec<u16>,
    pub exile: Vec<u16>,
    /// Cards exiled on an Adventure (castable as the creature later).
    pub adventure: Vec<u16>,
    /// Graveyard cards that may be cast again (flashback-like effects).
    pub recast: Vec<u16>,
    /// Command zone: (card, which commander slot).
    pub command: Vec<(u16, u8)>,
    pub casts: [u8; 3],
    /// Combat damage taken from each player's commanders: [player][slot].
    pub cmd_damage: [[i32; 3]; 8],
    pub alive: bool,
    pub lands_played: u8,
    pub spells_this_turn: u8,
    pub drawn_this_turn: u8,
    pub attacked_this_turn: bool,
    pub gained_life_turn: bool,
    pub lost_life_turn: bool,
    /// Extra land drops this turn ("you may play an additional land this turn").
    pub extra_lands: u8,
    /// Life gained and cards discarded this turn (amounts).
    pub life_gained_turn: i32,
    pub discarded_turn: u8,
    /// Lost life during the previous turn.
    pub lost_life_last_turn: bool,
    pub scried_turn: bool,
    pub loyalty_turn: bool,
    pub enduring_story: bool,
    /// An opponent controls this player's next turn (MSH Plans).
    pub hijacked: bool,
    /// Mana from rituals and the like, usable this step (any colour).
    pub pool: u8,
    pub extra_combats: u8,
    /// Additional main phases, each after one of the additional combats ("an additional
    /// combat phase followed by an additional main phase": Relentless Assault).
    pub extra_mains: u8,
    /// How much each opponent has attacked this player recently (for retaliation).
    pub grudge: [f32; 8],
    /// The last instant or sorcery cast (for copy effects): (card, back face).
    pub last_spell: Option<(CardRef, bool)>,
    /// "When you next cast an instant or sorcery spell this turn, copy that spell": one
    /// entry per copy waiting, with the highest mana value it copies.
    pub copy_next: Vec<(u8, Option<u32>)>,
    /// Instants and sorceries cast this turn (Thousand-Year Storm).
    pub inst_sorc_this_turn: u8,
    /// The last activated or triggered ability of a creature this player resolved (Echo).
    pub last_ability: Option<Pending>,
    /// The same for an artifact source (Scientist Supreme of A.I.M.).
    pub last_artifact_ability: Option<Pending>,
    pub mulligans: u8,
    pub px: PlayerExtra,
    /// Extra turns to take after this one (Kang).
    pub extra_turns: u8,
    /// This is an extra turn in which power-up abilities can't be activated.
    pub no_powerups: bool,
    /// Creature and noncreature spells cast this turn.
    pub creature_spells_turn: u8,
    pub noncreature_spells_turn: u8,
    /// Permanent types already cast from the graveyard this turn (Muldrotha), and whether
    /// a land was played from there.
    pub gy_types_used: u16,
    /// Cards in exile this player may play: Thor's exiled card, impulse draws, stashed cards.
    pub playable: Vec<Playable>,
    /// "Creatures you control with toughness greater than their power assign combat damage
    /// equal to their toughness" this turn (The Kingpin of Crime).
    pub toughness_damage_turn: bool,
    /// Emblems: (the card that gave it, index into its `SimCard::emblems`).
    pub emblems: Vec<(CardRef, u16)>,
    /// Equip abilities activated this turn (Kíli: the first may cost {0}).
    pub equips_turn: u8,
    /// "Artifact spells you cast this turn cost {1} less": (amount, card types).
    pub turn_reduction: Vec<(u8, u16)>,
    /// "The next red or green creature spell you cast this turn can be cast without paying
    /// its mana cost": (colours, card types) it must have.
    pub free_next: Option<(u8, u16)>,
    /// Until this player's next turn: creatures attacking them get this much power
    /// (Jace: -5), and their own attackers get +P/+T and trample (Garruk).
    pub attacked_power: i16,
    pub attack_bonus: Option<(i16, i16, u32)>,
}

pub const RETURNS: u8 = 1;
pub const RETURNS_COUNTER: u8 = 2;
pub const RETURNS_TREASURE: u8 = 4;

/// `Pending::ability` values from here on are emblem abilities (`SimCard::emblems`).
pub const EMBLEM_BASE: u16 = 0x4000;
/// Where the indices of borrowed abilities start (`Game::borrowed`).
pub const BORROW_BASE: usize = 192;
/// `Pending::ability` of a ward trigger (CR 702.21a): its source is the warded permanent
/// (`snapshot` as it was), its `subject` the stack id of the spell or ability that targeted
/// it, whose controller pays or it is countered (`Game::resolve_ward`).
pub const WARD_TRIGGER: u16 = 0x7FFF;

/// A card in exile its holder may play: (whose list, index), until the end of the turn of
/// player `until.1` in round `until.0`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Playable {
    pub card: CardRef,
    pub until: (u32, u8),
    /// "Only during your turn" (stash counters).
    pub own_turn: bool,
    /// "Pay life equal to its mana value rather than pay its mana cost" (Inside Information).
    pub pay_life: bool,
    /// "You may play them if you control a Wizard" (Flameshape): the type to control, as
    /// its place in `CHANGELING_TYPES` (255: a type the engine doesn't know - never).
    pub needs_type: Option<u8>,
    /// "You may cast that card without paying its mana cost for as long as it remains
    /// exiled" (Thranduil's Decree).
    pub free: bool,
    /// "Threshold — As long as there are seven or more cards in your graveyard, you may cast
    /// the exiled card, and mana of any type can be spent to cast that spell" (Null
    /// Summoner): only while this permanent is on the battlefield under the holder's control
    /// and the holder has threshold.
    pub needs_src: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub ctrl: u8,
    pub source: Option<u32>,
    pub card: CardRef,
    /// An ability of the card's back face (a transformed permanent's).
    pub back: bool,
    pub ability: u16,
    /// Snapshot of the source for leaves-the-battlefield triggers ("its power").
    pub snapshot: Option<Perm>,
    /// The permanent the event was about (the creature that died, entered...).
    pub subject: Option<u32>,
    pub teamwork: bool,
    pub gift: bool,
    pub from_graveyard: bool,
    pub kicked: bool,
    /// Cast for its overload cost: "target" means "each".
    pub overloaded: bool,
    /// The X paid for the spell or ability.
    pub x: Option<i32>,
    /// One of a cast spell's own abilities (not a copy's): the targets it chooses are the
    /// spell's targets (`GameExtra::cast_watch`).
    pub cast: bool,
    /// "Whenever ~ deals combat damage to a player, ... that player": the player it hit,
    /// fixed as it triggered (CR 603.7c), whatever happens to the source after.
    pub that_player: Option<u8>,
    /// The reflexive part of an ability that pays as it resolves ("you may pay {1}. When
    /// you do, ..."): put on the stack once paid (CR 603.12), it pays nothing and does only
    /// what follows "when you do" (`compile::reflexive_view`).
    pub reflexive: bool,
}

/// One object on the stack (CR 405.1), the top of the stack last in `Game::stack`.
/// (Design: research/design/stack_priority_layers.md. Step S1: triggered abilities are
/// stack objects; spells and activated abilities still resolve inside their call.)
#[derive(Debug, Clone)]
pub struct StackItem {
    /// Unique among stack objects of this game (its own counter: permanents' ids, which
    /// logs print, are not shifted by it).
    pub id: u32,
    pub ctrl: u8,
    pub kind: StackKind,
}

#[derive(Debug, Clone)]
pub enum StackKind {
    /// A triggered ability that has been put on the stack (CR 603.3), or an activated
    /// ability (CR 602.2a): `activate` queues it like a trigger and runs the stack at once.
    Ability(Pending),
    /// A spell that has been cast and not yet resolved or been countered (CR 601.2).
    Spell(Box<SpellOnStack>),
}

/// Targets chosen on announcement (step S3a of research/design/stack_priority_layers.md):
/// one entry per target the ability asks for, in the order its effects ask.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Announced {
    /// The spell's card and face (its own ability takes these targets, nothing else does).
    pub card: CardRef,
    pub back: bool,
    pub slots: std::collections::VecDeque<Vec<u32>>,
    /// A target's ward was not paid: the spell is countered when it would resolve.
    pub warded: bool,
    /// Damage divided among the targets of its slot (CR 601.2d): one amount for each id of
    /// the `SlotKind::Divided` slot, in order.
    pub division: Vec<i32>,
    /// A modal spell or ability: the modes chosen (CR 601.2b), each with the number of
    /// `slots` its targets take.
    pub modes: Option<Vec<(usize, usize)>>,
}

/// A spell on the stack: what was decided and paid as it was cast (CR 601.2b-h), kept for
/// its resolution.
#[derive(Debug, Clone)]
pub struct SpellOnStack {
    /// Who cast it.
    pub ctrl: usize,
    /// The card: whose card list it is in (a stolen card is in its owner's), and its index.
    pub list: usize,
    pub idx: u16,
    /// Its back face or Adventure half was cast.
    pub back: bool,
    pub src: super::Src,
    /// Its offspring cost was paid.
    pub offspring: bool,
    pub x: Option<i32>,
    pub x_paid: Option<i32>,
    pub kicked: bool,
    pub overloaded: bool,
    pub teamwork: bool,
    pub gift: bool,
    pub from_graveyard: bool,
    /// 1 or 2 when it is its controller's commander.
    pub commander_slot: u8,
    /// Mana that gives the creature haste was spent on it (Carnelian Orb of Dragonkind).
    pub hasty: bool,
    /// Cast for its sneak cost (CR 702.190): what the returned attacker was attacking; the
    /// permanent enters tapped and attacking it (702.190b).
    pub sneak: Option<super::combat::Def>,
    /// Pyromancer's Goggles' mana was spent on it: it is copied.
    pub goggles: Option<u32>,
    /// It was cast for less because it targets a certain kind of creature (CR 601.2f).
    pub must_target: u8,
    /// For "whenever you cast a spell that targets ...".
    pub watch: Option<CastWatch>,
    /// Its targets, chosen as it was cast (CR 601.2c): only for a spell whose ability is
    /// announced (`compile::announce_slots`).
    pub targets: Option<Announced>,
    pub spell_types: u16,
    /// `Game::casting`, `cur_x` and split second as they were before this spell: put back
    /// when it has left the stack.
    pub outer: (Option<(CardRef, bool)>, Option<i32>),
    pub outer_split: bool,
    /// A copy of a spell (CR 707.10): it isn't cast and has no card; it ceases to exist
    /// when it leaves the stack, resolved or countered (707.10a).
    pub copy: bool,
    /// This spell can't be countered ("the next spell you cast this turn can't be
    /// countered": Theorist's Proxy).
    pub protected: bool,
}

impl SpellOnStack {
    /// What its abilities' cast conditions read (`compile::announced_spell_as`).
    pub fn cast_as(&self) -> super::compile::CastAs {
        super::compile::CastAs {
            kicked: self.kicked,
            gift: self.gift,
            teamwork: self.teamwork,
            from_graveyard: self.from_graveyard,
        }
    }
}

/// Context for resolving a spell's own abilities.
#[derive(Debug, Clone, Copy, Default)]
pub struct CastFlags {
    pub teamwork: bool,
    pub gift: bool,
    pub from_graveyard: bool,
}

pub struct Game<'a> {
    pub players: Tracked<Vec<Player<'a>>>,
    pub perms: Tracked<Vec<Perm>>,
    pub next_id: u32,
    pub round: u32,
    pub active: usize,
    pub rng: Rng,
    pub start_life: i32,
    pub died_this_turn: u8,
    /// Creatures that died this turn, as they last were (for "if it was attacking").
    pub dead: Vec<Perm>,
    /// Excess damage dealt by the last damaging effect ("if excess damage was dealt").
    pub last_excess: i32,
    /// The card the resolving ability last dealt with (returned, destroyed, revealed), for
    /// "if it's a Zombie card, ...".
    pub focus_card: Option<CardRef>,
    pub pending: Vec<Pending>,
    /// The stack (CR 405), the top last. Triggered abilities wait here between being put on
    /// it (`run_pending`) and resolving.
    pub stack: Vec<StackItem>,
    pub next_stack_id: u32,
    pub fog: bool,
    pub in_combat: bool,
    /// Guards against endless trigger loops.
    pub resolved_this_action: u32,
    pub log: Option<Vec<String>>,
    /// The permanent the AI has in mind for its next targeted spell (protection, tricks,
    /// removal aimed at an attacker).
    pub focus: Option<u32>,
    /// What the resolving ability chose or made last ("it", "those creatures" refer to it).
    pub last_targets: Vec<u32>,
    /// Who controlled the first thing the resolving ability targeted ("its controller").
    pub last_ctrl: Option<u8>,
    /// The resolving ability has chosen targets ("it" is what it chose, if anything).
    pub targeted: bool,
    /// Whose spell or ability is acting: targeting ("becomes the target of a spell or
    /// ability an opponent controls") or dealing noncombat damage ("a source you control").
    pub actor: u8,
    /// Bumped whenever the board changes (`recalc`); the AI caches values per tick.
    pub tick: u64,
    /// Per permanent index: (tick, id, value).
    pub vcache: std::cell::RefCell<Vec<(u64, u32, f32)>>,
    /// Per player: (tick, threat).
    pub tcache: std::cell::RefCell<[(u64, f32, f32); 8]>,
    /// Per (me, opponent): (tick, weight).
    pub wcache: std::cell::RefCell<[[(u64, f32); 8]; 8]>,
    /// A card that just returned to the battlefield from its owner's graveyard by its own
    /// ability: the rest of that ability ("she gains haste") is about it.
    pub reborn: Option<u32>,
    /// X paid for the permanent spell about to enter ("enters with X +1/+1 counters").
    pub entering_x: Option<i32>,
    /// X paid for the spell being cast (its own abilities and enters triggers use it).
    pub cur_x: Option<i32>,
    /// The spell being cast (for "copy that spell" cast triggers): (card, back face).
    pub casting: Option<(CardRef, bool)>,
    /// The permanent spell about to enter was kicked.
    pub entering_kicked: bool,
    /// The last permanent to leave the battlefield, as it last was ("that permanent's mana
    /// value", "its controller gains life equal to its power").
    pub last_left: Option<Perm>,
    /// Cards the last "discard your hand" discarded ("draw that many").
    pub last_discarded: i32,
    /// Permanents that got +1/+1 counters during the ability resolving ("those creatures").
    pub last_countered: Vec<u32>,
    /// Permanents the last destroy effect destroyed ("for each creature destroyed this way").
    pub last_destroyed: i32,
    /// Cards the last draw effect drew ("the number of cards drawn this way").
    pub last_drawn: i32,
    pub ext: GameExtra,
    /// What `recalc` remembers of its last run.
    pub recalc_state: RecalcState,
    /// Rule-changing statics (`R_*`) each player has from their permanents (`recalc`).
    pub rules: [u32; 8],
    /// "End the turn" (Time Stop): the rest of the turn is skipped.
    pub end_turn: bool,
    /// Per-game statistics for audits (None: not collected).
    pub stats: Option<Box<super::audit::Stats>>,
    /// What is acting right now, why the next permanent leaves, the effect resolving, and
    /// whether the life being lost is damage: kept for logs and statistics only (the game
    /// never reads them).
    pub cause: super::audit::Cause,
    pub leave_why: super::audit::LeaveWhy,
    pub effect_kind: &'static str,
    pub dmg_flag: bool,
    /// The permanent entering is a land played or a spell cast (its entry isn't logged).
    pub quiet_enter: bool,
    /// The seat a person plays by hand (the Play tab), if any (`human`).
    pub human: Option<Box<super::human::HumanLink>>,
    /// When set, a copy of the game is added at every point it can play on from
    /// (`Game::keep_copy`), for looking at the decisions afterwards (`examples/copy_bench`).
    /// None in play.
    pub mains: Option<Vec<Game<'a>>>,
}

pub const NO_CARD: u16 = u16::MAX;

/// `Pending::subject` for an event about a player rather than a permanent ("whenever a
/// player loses life, that player ..."): player `p`.
pub fn player_subject(p: usize) -> u32 {
    u32::MAX - 1 - p as u32
}

/// An announced target that is a card in a graveyard ("return target creature card from
/// your graveyard"): card `c` of player `o`'s list, kept among permanent ids like
/// `player_subject` (permanent ids stay far below 2^30).
pub fn card_subject(o: usize, c: u16, stamp: u16) -> u32 {
    // (Bits 19-29: which time the card entered that graveyard, modulo 2048.)
    0x4000_0000 | (stamp as u32 & 0x7FF) << 19 | (o as u32 & 7) << 16 | c as u32
}

/// The graveyard card an announced target stands for (see `card_subject`): owner, card and
/// entry stamp.
pub fn subject_card(id: u32) -> Option<(usize, u16, u16)> {
    (id & 0xC000_0000 == 0x4000_0000)
        .then(|| (((id >> 16) & 7) as usize, id as u16, ((id >> 19) & 0x7FF) as u16))
}

/// The player a `Pending::subject` stands for (see `player_subject`).
pub fn subject_player(id: u32) -> Option<usize> {
    let k = u32::MAX - id;
    (1..=8).contains(&k).then(|| (k - 1) as usize)
}

/// `Perm::fired` bit: Ramos-style counter mana was used this turn.
pub const COUNTER_MANA_USED: u32 = 1 << 31;

/// Something set up to happen later ("at the beginning of the next end step, return it").
#[derive(Debug, Clone)]
pub enum Delayed {
    /// A card comes back onto the battlefield from exile (or its owner's graveyard).
    Return {
        phase: Phase,
        owner: u8,
        card: u16,
        ctrl: u8,
        from_graveyard: bool,
        /// Counters other than +1/+1 it comes back with (revival counters).
        other_counters: i16,
    },
    /// Creature tokens for a player ("a 4/4 Bird for each creature returned this way").
    Tokens {
        phase: Phase,
        ctrl: u8,
        n: u8,
        p: i8,
        t: i8,
        kw: u32,
        subtypes: Vec<String>,
        colors: u8,
    },
}

/// What mana is being paid for (restricted mana - "spend this mana only to cast a Hero
/// spell" - only counts for what it allows).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Purpose {
    /// Anything else (ward, "unless its controller pays"): restricted mana doesn't count.
    #[default]
    Other,
    /// A budget estimate: every source counts.
    Any,
    /// Casting this card (from the hand or not).
    Spell { card: CardRef, from_hand: bool },
    /// Activating an ability of this permanent.
    Ability { src: u32 },
}

/// An effect that lasts "for as long as ~ remains on the battlefield" (`src`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WhileOn {
    pub src: u32,
    pub target: u32,
    pub what: WhileWhat,
    /// When the effect began (CR 613.7b).
    pub ts: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WhileWhat {
    /// The target gained these keywords.
    Kw(u32),
    /// The target lost all its abilities (The Wondrous Wasp).
    NoAbilities,
    /// The target can't become untapped for as long as this player controls the source
    /// (Spider-Woman, Secret Agent).
    Frozen(u8),
}

/// A permanent's own values while it's a copy of something else (`Perm::copy_back`).
#[derive(Debug, Clone, PartialEq)]
pub struct CopyBack {
    /// The card it is (it goes to its owner's zones when it leaves).
    pub card: Option<CardRef>,
    pub types: u16,
    pub subtypes: Vec<String>,
    pub colors: u8,
    pub base_p: i16,
    pub base_t: i16,
    pub kw: u32,
    pub mv: u8,
    pub transformed: bool,
    pub tok: Tok,
    pub tok_src: Option<CardRef>,
    /// "Except his name is ~" (Absorbing Man, Taskmaster): it keeps its own name.
    pub keep_name: bool,
    pub ends: CopyEnds,
}

/// When a "becomes a copy" effect ends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CopyEnds {
    Never,
    /// At the cleanup step ("until end of turn").
    Cleanup,
    /// As this player's next turn begins ("until your next turn").
    NextTurn(u8),
    /// When this permanent leaves the battlefield ("until ~ leaves the battlefield").
    WhileOn(u32),
}

/// When a control-changing effect ends (CR 613.1b, 611.2).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlEnds {
    /// It doesn't (Harmless Offering, exchanges of control).
    Never,
    /// At the cleanup step ("until end of turn"); with `player`, only at that player's turn's
    /// cleanup, and `skip` lets one such cleanup pass ("until the end of your next turn").
    Cleanup { player: Option<u8>, skip: bool },
    /// When this permanent leaves the battlefield (Confiscate; "for as long as ~ remains on
    /// the battlefield").
    WhileOn(u32),
}

/// One control-changing effect on a permanent (layer 2, CR 613.1b). The latest still in
/// effect decides who controls it (CR 613.7); with none left, `base` does - who controlled
/// it before any of them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlFx {
    pub target: u32,
    pub ctrl: u8,
    pub ts: u32,
    pub ends: ControlEnds,
    pub base: u8,
}

/// The spell being cast (see `GameExtra::cast_watch`).
#[derive(Debug, Clone)]
pub struct CastWatch {
    pub caster: u8,
    pub card: CardRef,
    pub back: bool,
    /// The spell's stand-in for trigger filters ("an instant or sorcery spell that ...").
    pub probe: Perm,
    /// One of the spell's own abilities is resolving: the targets chosen now are the
    /// spell's (not those of a copy or of a trigger it set off).
    pub live: bool,
    /// "That targets" triggers this spell already set off: (source, ability).
    pub fired: Vec<(u32, u16)>,
}

/// What `recalc` saw, for the decision how wide the layer fast path must be (L0). A
/// permanent is "general" when an effect in layers 2 to 5 applies to it, it has lost its
/// abilities (layer 6), or an effect sets its base power and toughness (7b); everything
/// else (counters, pumps, anthems, Equipment, keyword grants, characteristic-defining
/// P/T) commutes and stays on the fast path. Token copies have fixed copiable values and
/// are not counted (the engine has no other layer 1 effect).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LayerCount {
    /// `recalc` calls, and those with at least one general permanent.
    pub calls: u64,
    pub general_calls: u64,
    /// Permanents seen over all calls, and the general ones among them.
    pub perms: u64,
    pub general_perms: u64,
    /// General permanents by kind, `LAYER_KINDS` order (one permanent can be several).
    pub perms_by_kind: [u64; 5],
    /// Calls with at least one permanent of the kind.
    pub calls_by_kind: [u64; 5],
}

/// The kinds `LayerCount` tells apart.
pub const LAYER_KINDS: [&str; 5] = [
    // (Controller is not the owner: an upper bound, it includes cards put onto the
    // battlefield under another player's control.)
    "control changed (layer 2)",
    "type changed (layer 4)",
    "colour changed (layer 5)",
    "lost all abilities (layer 6)",
    "base power/toughness set (layer 7b)",
];

impl Player<'_> {
    /// Puts card `c` into this player's graveyard, counting the entry (`PlayerExtra::
    /// grave_in`: it is a new object, CR 400.7).
    pub fn grave_push(&mut self, c: u16) {
        let k = c as usize;
        if self.px.grave_in.len() <= k {
            self.px.grave_in.resize(k + 1, 0);
        }
        self.px.grave_in[k] = self.px.grave_in[k].wrapping_add(1);
        self.graveyard.push(c);
    }

    /// Which time card `c` entered this player's graveyard (`grave_push`).
    pub fn grave_stamp(&self, c: u16) -> u16 {
        self.px.grave_in.get(c as usize).copied().unwrap_or(0)
    }
}

impl LayerCount {
    pub fn add(&mut self, o: &LayerCount) {
        self.calls += o.calls;
        self.general_calls += o.general_calls;
        self.perms += o.perms;
        self.general_perms += o.general_perms;
        for k in 0..5 {
            self.perms_by_kind[k] += o.perms_by_kind[k];
            self.calls_by_kind[k] += o.calls_by_kind[k];
        }
    }
}

/// Turn-by-turn facts the rules text asks about, kept apart from the core game state.
#[derive(Debug, Clone, Default)]
pub struct GameExtra {
    /// Layer step L0 (research/design/stack_priority_layers.md, section 5): when set,
    /// every `recalc` counts the permanents under an effect that the planned layer fast
    /// path can't take. Off in play (`None`: one branch per `recalc`); the baseline tool's
    /// `--layer-count` turns it on. Counting changes nothing in the game.
    pub layer_count: Option<Box<LayerCount>>,
    /// Step L1: the continuous effects of static abilities that `recalc` collected, in
    /// layer order once applied (`layers::Effect613`). Scratch: rebuilt by every `recalc`.
    pub effects: Vec<super::layers::Effect613>,
    /// Step S3a: the targets being announced are a triggered ability's, which must take a
    /// legal target when one exists (CR 603.3d). A spell's or an activated ability's are
    /// the bot's choice to make or not (it doesn't cast or activate without a target it
    /// wants), so they aren't forced.
    pub forced_pick: bool,
    /// Step S3a: the target being announced comes before the text's "up to", so it isn't
    /// optional ("target creature an opponent controls ... Then up to one target creature
    /// you control connives" - Trickster's Stratagem).
    pub needs_target: bool,
    /// Step L2: the last timestamp given out (CR 613.7; `Game::stamp`).
    pub next_timestamp: u32,
    /// Design step S4: the step or phase the game is in (`priority::Step`).
    pub step: super::priority::Step,
    /// How many abilities or spells are resolving right now (nested): a spell cast while
    /// one resolves ("you may cast it without paying") is not a priority action.
    pub resolving_depth: u8,
    /// S5: the stack objects (`StackItem::id`) that left the stack this turn without
    /// resolving: countered, or every target illegal (CR 608.2b), or an unpaid ward; for
    /// the bots' window rules (did my response work?).
    pub unresolved: Vec<u32>,
    /// `ai::exp::STACK_PROTECT`: (player, permanent) pairs the player already weighed
    /// protection for while the removal aiming at it was on the stack; the removal's
    /// resolution doesn't ask again (each entry is used once).
    pub protect_offered: Vec<(u8, u32)>,
    /// Set while an ability resolves when it turns out not to (`unresolved`).
    pub not_resolving: bool,
    /// Targets are being chosen on announcement: the choice and what targeting sets off
    /// (ward, "becomes the target") happen now, the owner's answers when it resolves.
    pub announcing: bool,
    /// The stack id of the spell or ability whose targets are being announced: what a ward
    /// trigger set off now counters (`Game::ward_target`).
    pub announcing_id: Option<u32>,
    /// The resolving spell's announced targets, until its own ability takes them.
    pub spell_targets: Option<Announced>,
    /// The announced targets of the ability resolving now (`choose_new` reads them).
    pub stored_targets: Option<Announced>,
    /// How many different targets the ability resolving now announced in all (0: it chooses as
    /// it resolves). "A spell or ability with a single target" (Bolt Bend) has one.
    pub target_total: usize,
    /// The spell resolving now can't be countered (nor by a ward its new target has).
    pub resolving_uncounterable: bool,
    /// While `announcing`: what an effect that chooses its own way (damage) settled on,
    /// for `announce_targets_of` to store.
    pub announce_out: Vec<u32>,
    /// While `announcing`: how divided damage is split among `announce_out` (CR 601.2d).
    pub announce_division: Vec<i32>,
    /// While a fight is announced: the power and toughness the ability gives its creature
    /// before it fights (`SlotKind::Fight`).
    pub fight_bonus: (i16, i16),
    /// Triggered abilities on the stack that chose their targets as they were put there
    /// (CR 603.3d), by stack object id (`Game::announce_on_stack`).
    pub ability_targets: Vec<(u32, Announced)>,
    /// The announced targets of the triggered ability `run_pending` is about to resolve.
    pub ability_stored: Option<Announced>,
    /// The targets of an ability's further steps (`Trig::Then`), by stack object id and
    /// the step's place among the card's abilities; `step_now`: of the one resolving.
    pub step_targets: Vec<(u32, u16, Announced)>,
    pub step_now: Vec<(u16, Announced)>,
    /// `candidates` is asked what is a legal target now (for an announced target as its
    /// ability resolves), not what the caster would choose: ward it could not pay again
    /// and a cost reduction's "must target" don't count.
    pub legal_check: std::cell::Cell<bool>,
    /// A counterspell is priced to be held for a later turn: there needn't be a spell to
    /// counter now (`ai::holdup`).
    pub for_later: std::cell::Cell<bool>,
    /// `effects_targets_exist` counts only targets on the side the effect is meant for: ours
    /// for a pump, theirs for removal (`Game::free_cast_useful`).
    pub wanted_side: std::cell::Cell<bool>,
    /// A targeted player or permanent's owner is answering with Bolt Bend (`ai::redirect`).
    pub redirecting: std::cell::Cell<bool>,
    /// Some card in this game says "creatures with flying can't attack you" (Storm,
    /// Windrider): set once when the game is built, so `Game::flyers_barred` looks for one
    /// in no other game.
    pub flyer_bar_cards: bool,
    /// Some card in this game lets a creature block more than one attacker ("can block an
    /// additional creature", "any number of creatures"): set once when the game is built,
    /// so the blocking AI skips its multi-block pass (and `max_blocks`' text search) in
    /// every other game.
    pub multi_block_cards: bool,
    /// A "destroy target ..." effect is choosing its targets: indestructible ones are no
    /// use (`ai::choose_victims`).
    pub destroying: bool,
    /// Players with a "whenever you attack this turn, target creature you control gets
    /// +1/+1 until end of turn for each Plains you control" waiting (Roads Go Ever, Ever
    /// On, chapter IV), one entry each.
    pub attack_plains_pumps: Vec<u8>,
    /// How the counterspell just cast deals with the spell: 1 - back to its owner's hand
    /// (Bilbo's Gambit); 2 - a permanent spell is exiled and the counterspell's player
    /// (the other number) may cast it for free (Thranduil's Decree).
    pub counter_how: Option<(u8, u8)>,
    /// "Until end of turn, whenever ~ deals combat damage to a player, ..." abilities
    /// activated this turn (Lyra, Tolarian Archangel): (permanent, ability), one entry per
    /// activation; `eot_hit_firing` while combat damage is setting them off.
    pub eot_hit_triggers: Vec<(u32, u16)>,
    pub eot_hit_firing: bool,
    /// The card you sacrificed to the "each player sacrifices" effect resolving (Deadly
    /// Brew: "return another permanent card").
    pub you_sacrificed_card: Option<u16>,
    /// Card types the modes of "choose up to two. Return those cards" already took in this
    /// resolution (Call Damage Control).
    pub return_modes_used: u16,
    /// Creatures that gained "when this creature deals combat damage, sacrifice it" until
    /// end of turn (Dropkick Bomber).
    pub sac_on_combat_damage: Vec<u32>,
    /// "As ~ enters, choose odd or even" (Gollum, Riddle Master): (permanent, odd chosen).
    pub parity_chosen: Vec<(u32, bool)>,
    /// Token copies sacrificed at the end step only "if you don't control a planeswalker"
    /// (Face Yourself).
    pub sac_unless_walker: Vec<u32>,
    /// The targets of the resolution before the one in progress.
    pub prev_targets: Vec<u32>,
    /// The spell being announced as cast comes from its caster's hand.
    /// The player whose effect is resolving (`Game::apply`): who "puts" the counters it
    /// places ("whenever you put a +1/+1 counter on a creature": Ant-Man, Knight of
    /// Wundagore).
    /// Creatures that can't be blocked this turn except by creatures with haste (Speed,
    /// Young Avenger).
    pub blocked_only_by_haste: Vec<u32>,
    /// Permanents exiled at the beginning of the next end step (Vindictive Triumph).
    pub exile_at_end: Vec<u32>,
    /// Delayed triggers and counts of the cards `special` plays.
    pub later: super::later::Later,
    /// What the cards of `mbc` keep.
    pub mbc: super::mbc::Mbc,
    /// While an ability resolves whose tokens go at the next end step: the first id it could
    /// give one, and whether they are exiled rather than sacrificed.
    pub end_step_mark: Option<(u32, bool)>,
    /// The creature tokens the last "create ..." effect made ("put a +1/+1 counter on each
    /// of them": Recursive Recruitment).
    pub last_tokens: Vec<u32>,
    /// Creatures that must be blocked this turn if able (Joraga Invocation).
    pub must_be_blocked: Vec<u32>,
    /// A spell with split second is being cast and resolved (Samut's instants and
    /// sorceries): nobody answers it with a spell (`ai::protect`, `redirect`, ...).
    pub split_second: bool,
    /// Equipment the last "attach any number of target Equipment" attached (Thorin).
    pub attached_this_way: i32,
    pub effect_ctrl: Option<u8>,
    /// Counts effect applications and turns: discards made by one effect (or one cleanup
    /// step) are one event.
    pub effect_serial: u32,
    /// "Whenever a player discards one or more cards" (Tinybones, Pocket Nuisance) already
    /// triggered for this (source, ability, player) in this event (`effect_serial`).
    pub discard_seen: Vec<(u32, u16, u8, u32)>,
    /// Who put the counters being announced, and whether they're +1/+1 counters.
    pub counters_by: u8,
    pub counters_plus: bool,
    /// ... and the permanent is entering with them (not a trigger of its own).
    pub counters_entering: bool,
    pub casting_from_hand: bool,
    /// ... it's a prepared creature's spell copy ("whenever you cast a prepared spell":
    /// Codie, Ravenous Codex).
    pub casting_prepared: bool,
    /// Permanents that are artifacts until end of turn (Stone by Sunlight).
    pub temp_artifacts: Vec<u32>,
    /// Mana paid for the spell being cast.
    pub mana_spent_cast: i32,
    /// The counters being announced are loyalty counters (`Game::loyalty_added`).
    pub loyalty_emit: bool,
    /// The player whose spell or ability is making others discard (Wilt-Leaf Liege).
    pub discard_by: Option<u8>,
    /// The life gain being announced isn't that player's first this turn.
    pub life_gained_again: bool,
    /// The combat damage event being sent is for damage dealt only to creatures and
    /// planeswalkers: "deals combat damage to a player" triggers don't see it.
    pub combat_damage_no_player: bool,
    /// A single-target "gets -N/-N until end of turn" is choosing its target: a creature
    /// that would survive it is a poor one (`ai::choose_victims`).
    pub shrinking: Option<i16>,
    /// One of our own permanents is being chosen to be given up (`ai::choose_friends`):
    /// 1 = the least valuable (exiled for good: Identity Echo), 2 = a cheap one worth
    /// replaying or nothing ("return up to one other target permanent you control to its
    /// owner's hand": Mirkwood Nurturer).
    pub own_pick: u8,
    /// While an "exile ... until ~ leaves the battlefield" chooses on resolution: its
    /// source, which a sacrifice ward paid now spares (`Game::pay_ward`).
    pub ward_spare: Option<u32>,
    /// While a bite is announced: the creature of ours its first slot chose
    /// (`SlotKind::Fighter`), which deals the damage of the slot after it.
    pub announced_fighter: Option<u32>,
    /// Playtest lab: (our seat, how much more every opponent weighs it as a target).
    /// The player the human named for "... target player controls" (`Game::choose`).
    pub one_player_pick: Option<u8>,
    /// The two targets of "target artifact you control becomes a copy of a second target
    /// artifact" (Shuri), as it resolves.
    pub pair: Option<(u32, u32)>,
    /// "Choose target opponent and up to one target creature they control" (Cloak and
    /// Dagger), as it resolves: the creature announced, if any.
    pub chosen_creature: Option<Option<u32>>,
    pub hated: Option<(usize, f32)>,
    /// Counts the turns (for "you may play that card this turn / until your next turn").
    pub turn_no: u32,
    /// Descriptions of permanents that left the battlefield, for the log (only kept while
    /// logging; the most recent few hundred).
    pub gone: Vec<(u32, String)>,
    /// Mana from a Treasure paid for the spell being cast (Smaug).
    pub treasure_spent: bool,
    /// Loyalty counters the last loyalty ability removed (Way of the Mind Sculptor).
    pub last_loyalty_cost: u8,
    /// Mana value of the spell just countered (Sound the Trumpets).
    pub countered_mv: Option<u8>,
    /// Who cast the spell a counterspell is countering ("its controller creates two
    /// Treasure tokens": An Offer You Can't Refuse).
    pub countered_caster: Option<u8>,
    /// Nonland cards discarded by the last "draw N cards, then discard M cards" ("when you
    /// discard one or more nonland cards this way": Seasoned Cryomancer).
    pub nonland_discarded: i32,
    /// How often an ability resolved this turn: (source id, ability, turn, count).
    pub resolutions: Vec<(u32, u16, u32, u8)>,
    pub delayed: Vec<Delayed>,
    /// What the resolving ability's "any target" damage already hit ("3 damage to each of up
    /// to two other targets": Drakuseth), and - while such "other targets" are chosen - the
    /// permanents among them (`Game::candidates` leaves them out).
    pub dmg_hits: Vec<super::ai::Hit>,
    pub not_targets: Vec<u32>,
    /// A search for "basic land cards and/or Gate cards" (Circuitous Route): Gates count.
    pub fetch_also: Option<&'static str>,
    /// The land type a search is for ("a Forest card": Wood Elves).
    pub fetch_type: Option<&'static str>,
    /// The resolving spell was kicked ("if this spell was kicked, instead choose any number
    /// of target creatures you own": The Eagles Are Coming!).
    pub resolving_kicked: bool,
    /// The player the trigger announcing or resolving now names as "that player"
    /// (`Pending::that_player`).
    pub that_player: Option<u8>,
    /// "For as long as ~ remains on the battlefield" effects, undone when it leaves.
    pub while_on: Vec<WhileOn>,
    /// Control-changing effects in force (`Game::gain_control`).
    pub control: Vec<ControlFx>,
    /// The spell being cast, while its own abilities resolve and choose its targets (for
    /// "whenever you cast a spell that targets ...": `Game::spell_target_chosen`).
    pub cast_watch: Option<CastWatch>,
    /// A target of the spell being cast is being announced to those triggers: what it is
    /// (`compile::TGT_*` bits, from the caster's side) and which permanent.
    pub cast_target: Option<(u8, Option<u32>)>,
    /// The permanent about to enter was cast (not put onto the battlefield).
    pub entering_cast: bool,
    /// ... and it was cast from its owner's hand.
    pub entering_from_hand: bool,
    /// The last permanent spell that resolved and entered ("if you cast it").
    pub last_cast_perm: Option<u32>,
    /// The spell last cast (stand-in permanent for "that player" in cast triggers).
    pub cast_probe: Option<Perm>,
    /// An impulse-drawn card was cast instead of the alternative ("if you don't, ...").
    pub impulse_cast: bool,
    /// The next card drawn is the first one of its player's draw step (Bard, King of Dale
    /// leaves that one alone).
    pub draw_step_first: bool,
    /// "Each player may discard their hand and draw seven cards" (Arc of Fortune): the
    /// players (bits) who chose not to, so they don't draw either.
    pub wheel_declined: u32,
    /// Permanents the last bounce effect returned to hand ("for each creature returned to
    /// your hand this way").
    pub last_bounced: i32,
    /// Cards exiled from a graveyard to pay the last activation ("copy those exiled cards").
    pub exiled_for_cost: Vec<u16>,
    /// What mana is being paid for right now (see `Game::sources`).
    pub paying: std::cell::Cell<Purpose>,
    /// Colours (a bit each) the rest of the AI's turn plan still needs: generic costs are
    /// paid from other sources first.
    pub reserve: std::cell::Cell<u8>,
    /// Mana the spell being planned costs, so its targets' ward is paid from what's left
    /// (`Game::ward_payable`); 0 otherwise.
    pub ward_extra: std::cell::Cell<u32>,
    /// The X the AI is valuing an X spell at (`ai::spell_value`); None: the card's estimate.
    pub value_x: std::cell::Cell<Option<i32>>,
    /// The permanent card whose "when ~ enters" abilities the AI is valuing from the hand
    /// (`ai::spell_value`): it will be on the battlefield to be counted when they resolve.
    pub value_card: std::cell::Cell<Option<CardRef>>,
    /// The AI is valuing a spell it would cast using teamwork (`ai::options`).
    pub value_teamwork: std::cell::Cell<bool>,
    /// The AI is valuing a spell cast without its kicker or overload (`exp::KICK_CHOICE`).
    pub value_plain: std::cell::Cell<bool>,
    /// `ai::post_combat_loss` is planning the rest of the turn: the spells it values don't
    /// price their own mana against that plan again (it would recurse without end).
    pub planning_rest: std::cell::Cell<bool>,
    /// Permanents exiled if they die this turn ("if that creature would die this turn, exile
    /// it instead"): their `Perm::finality` ends with the turn.
    pub finality_this_turn: Vec<u32>,
    /// Creatures whose base power is the number of cards in their controller's hand until
    /// end of turn (Ms. Marvel's Embiggen Fist).
    pub hand_power: Vec<u32>,
    /// Permanents that gained "this creature's power and toughness are each equal to the
    /// number of lands you control" for good (Beorn's Hospitality): see `Game::recalc`.
    pub land_pt: Vec<u32>,
    /// The attack event being emitted is about a creature attacking a player alone
    /// ("whenever a creature you control attacks a player alone", Jiang Yanggu, Alone).
    pub alone_emit: bool,
    /// The damage event being emitted is noncombat damage to a player ("whenever one or
    /// more Heroes you control deal damage to a player", The Thing, Ben Grimm).
    pub noncombat_hit: bool,
    /// Creature cards the mill just resolved put into graveyards ("for each creature card
    /// put into a graveyard this way", Dread Summons).
    pub milled_creatures: i32,
    /// Creatures the exile effect just resolved exiled ("X is the number of creatures
    /// exiled this way", Overwrite the Multiverse).
    pub exiled_creatures: i32,
    /// Drawing from an empty library doesn't lose the game right now ("draw two cards. If
    /// your library has no cards in it, you win the game", Fblthp, Impossibly Lost).
    pub no_deck_loss: bool,
    /// The controller sacrificed a creature to the Edict just resolved ("if you sacrificed
    /// a creature this way", Garruk, Veiled Butcher).
    pub you_sacrificed: bool,
    /// Opponents who didn't discard two nonland cards to the discard just resolved ("for
    /// each opponent who didn't discard two nonland cards this way, you draw a card").
    pub short_discards: i32,
    /// What the rest of the AI's turn plan costs (with a creature's power-up used the turn
    /// it is cast): a payment leaves the sources that pay it untapped when it can.
    pub follow: std::cell::Cell<Mana>,
    /// The creatures the instances of a "copy it X times" spell still to resolve go to, one
    /// entry per instance (Photon Blast Barrage, `ai::barrage_plan`).
    pub barrage: Vec<u32>,
    /// The last connive discarded a nonland card (its +1/+1 counter is put).
    pub connive_nonland: bool,
    /// This combat's attackers and the player each attacks (or whose planeswalker): "target
    /// creature defending player controls".
    pub attack_def: Vec<(u32, u8)>,
    /// The active player's unblocked attackers and what each attacks, set as the declare
    /// blockers step gives priority: what a sneak cost can return (CR 702.190a).
    pub unblocked: Vec<(u32, super::combat::Def)>,
    /// Permanents that entered attacking during this combat (sneak), for `combat` to add
    /// to its attacks.
    pub sneaked: Vec<(u32, super::combat::Def)>,
    /// The card entering now is a Food artifact as it enters (Supper for Spiders), so it
    /// never enters as a creature (CR 614.12).
    pub enter_as_food: bool,
    /// Cards an effect is putting onto the battlefield at once (`Game::enter_together`).
    pub arriving: Option<Vec<u32>>,
    /// This combat's blocks: (blocker, the attacker it blocks), for the Play tab's arrows.
    pub block_of: Vec<(u32, u32)>,
    /// A spell cast for less because "it targets a tapped creature" (1) / "an attacking
    /// creature" (2) / "an attacking nontoken creature" (3) must target one.
    pub must_target: u8,
    /// The player at the table casts such a spell at another target, for its full cost.
    pub full_price: bool,
    /// Combat damage is being dealt: permanents dealt damage, for one "is dealt damage"
    /// event each once it's all dealt (simultaneous damage is one event).
    pub defer_damaged: Option<Vec<(u32, i32)>>,
    /// The attackers and blockers with first strike or double strike as this combat's
    /// first-strike damage step began (None: there was no such step). The regular step
    /// is for the others, and those with double strike (CR 510.4).
    pub first_struck: Option<Vec<u32>>,
    /// The resolving spell or ability targeted something whose ward wasn't paid: it's
    /// countered (the rest of its effects don't happen).
    pub ward_countered: bool,
    /// A "change the target of target spell or ability" spell (Bolt Bend) just resolved.
    pub redirected: bool,
    /// State-based actions already announced the deaths of the creatures leaving now.
    pub deaths_announced: bool,
    /// Sources of the triggered abilities resolving now (innermost last).
    pub resolving: Vec<u32>,
    /// The resolving effect says "it can't be regenerated" (Wrath of God).
    pub no_regen: bool,
    /// Where in the turn the game is, while a main phase is being played: a copy of the game
    /// plays on from there (`copy`).
    pub at: super::copy::TurnAt,
    /// This game is a copy being played out to compare choices (`Game::copy`): a bot in it
    /// doesn't try moves out itself.
    pub playout: bool,
    /// How a seat attacks next, in place of the bot's own attack (`ai::attack`).
    pub attack_try: Option<(usize, super::ai::attack::Way)>,
    /// (On a copy) Combat goes on from a defender's blocks (`ai::block`).
    pub block_from: Option<Box<super::ai::block::From>>,
    /// `sources` answers remembered while the game is only being looked at (`SourcesMemo`).
    pub sources_memo: SourcesMemo,
}

/// A list that is nearly always short, kept on the stack.
type Short<T> = smallvec::SmallVec<[T; 24]>;

/// Where a source comes among those that can pay generic mana, in the high 16 bits (the low
/// ones are for its place in the list): sacrificed ones last, then those the rest of the turn
/// needs (`reserve`), then those kept for last (`multi`), then the smallest, then the one with
/// the fewest colours.
pub(super) fn spend_order(s: &Source, reserve: u8, multi: bool) -> u32 {
    let last = (s.3 as u32) << 2 | ((s.1 & reserve != 0) as u32) << 1 | multi as u32;
    last << 28 | (s.2 as u32) << 20 | s.1.count_ones() << 16
}

/// One answer of `Game::sources`.
type Source = (usize, u8, u8, bool);
type Sources = Vec<Source>;

/// A mana source before asking what is being paid for.
#[derive(Debug, Clone, PartialEq)]
struct RawSource {
    /// Its place in `sources_for`'s order: `Game::source_key`, then the order it was found in.
    key: u16,
    at: u16,
    /// What it makes, if anything, for what its mana may be spent on.
    makes: Option<Source>,
    /// Restricted mana: the card whose `SpendOnly` says what it may be spent on, and what it
    /// makes for anything else.
    limit: Option<(CardRef, Option<Source>)>,
}

/// What `Game::sources` and the blocking AI's duels read off the board, remembered while a function that
/// only reads the game is weighing many payments or blocks on the same board (`ai::options`
/// asks about 4,000 times a game). It is switched on by `SourcesMemo::scope` for as long as
/// the caller holds the game by shared reference, so nothing can change under it. A copy of
/// the game starts with it off.
#[derive(Default)]
pub struct SourcesMemo {
    pub(super) on: std::cell::Cell<bool>,
    /// (player, their sources before asking what is being paid for).
    raw: std::cell::RefCell<Vec<(usize, Vec<RawSource>)>>,
    /// (player, `sources`) of players without restricted mana: the same for any purpose.
    plain: std::cell::RefCell<Vec<(usize, Sources)>>,
    /// One attacker against one blocker, by their places on the battlefield (`Game::duel_memo`).
    duels: std::cell::RefCell<Vec<u8>>,
    /// (player, `ai::win_features` of its opponents in order), for `ai::weight`.
    pub(super) rivals: std::cell::Cell<Option<Rivals>>,
}

/// `SourcesMemo::rivals`.
type Rivals = (usize, smallvec::SmallVec<[[f32; super::ai::WIN_FEATURES]; 8]>);

impl Clone for SourcesMemo {
    fn clone(&self) -> SourcesMemo {
        SourcesMemo::default()
    }
}

impl std::fmt::Debug for SourcesMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SourcesMemo")
    }
}

/// Keeps `SourcesMemo` on until dropped (`SourcesMemo::scope`).
pub struct SourcesScope<'m> {
    memo: &'m SourcesMemo,
    opened: bool,
}

impl SourcesMemo {
    /// Remembers `sources` answers until the returned value is dropped. Call it only where
    /// the game is held by `&Game` for that whole time. (Nested scopes share the outer one.)
    pub fn scope(&self) -> SourcesScope<'_> {
        let opened = !self.on.replace(true);
        SourcesScope { memo: self, opened }
    }
}

impl Drop for SourcesScope<'_> {
    fn drop(&mut self) {
        if self.opened {
            self.memo.on.set(false);
            self.memo.raw.borrow_mut().clear();
            self.memo.plain.borrow_mut().clear();
            self.memo.duels.borrow_mut().clear();
            self.memo.rivals.set(None);
        }
    }
}

/// Per-player facts beyond the core zones and counts.
#[derive(Debug, Clone, Default)]
pub struct PlayerExtra {
    /// "You have no maximum hand size for the rest of the game" (Finale of Revelation): the
    /// effect's timestamp (CR 613.7), 0 for none.
    pub no_max_hand: u32,
    /// How many times each card of the list has been put into this player's graveyard
    /// (`Player::grave_push`): a card that left and came back is a new object (CR 400.7),
    /// no longer a target announced before (`card_subject`).
    pub grave_in: Vec<u16>,
    /// Commanders in this player's hand - put there from the command zone (Command Beacon)
    /// or returned from the battlefield: (card, commander slot) - still the commander when
    /// cast from there, and sent to the command zone if discarded (`commanders_left_hand`).
    pub commander_in_hand: Vec<(u16, u8)>,
    /// Commanders in this player's graveyard or exile (card, commander slot, the owner
    /// already chose to leave it there): still the commander if it comes back - cast from
    /// there, returned to the battlefield or the hand (CR 903.9a, 903.3).
    pub commander_away: Vec<(u16, u8, bool)>,
    /// Attempted to draw from an empty library since state-based actions were last checked:
    /// the player loses at the next check (CR 704.5b).
    pub drew_from_empty: bool,
    /// Dealt noncombat damage this turn.
    pub noncombat_damaged_turn: bool,
    /// ... during the turn before this one (Command the Stage).
    pub noncombat_damaged_last_turn: bool,
    /// Cards milled from this player's library this turn.
    pub milled_turn: u16,
    /// Dilemmas this player has faced this turn (CR 700.17).
    pub dilemmas_turn: u16,
    /// This player can't attack: the turn it lasts plus one, 0 for none.
    pub no_attack_turn: u32,
    /// The creature types of this player's commanders (Path of Ancestry).
    pub commander_types: Vec<String>,
    /// The creature type chosen "as ~ enters" (the deck's most common one). Read it with
    /// `Player::deck_type`.
    pub chosen_type: Option<String>,
    /// The graveyard as the turn began (what's new in it was put there this turn).
    pub gy_start: Vec<u16>,
    /// The turn "whenever you tap a Mountain for mana, add an additional {R}" lasts.
    pub mountain_bonus: u32,
    /// The turn Jace's Machinations lets its Jaces' loyalty abilities be activated any time
    /// an instant could be cast.
    pub jace_instant: u32,
    /// "The next spell you cast this turn can't be countered" (Theorist's Proxy): the turn
    /// it lasts plus one, 0 for none.
    pub next_uncounterable: u32,
    /// The commanders' colour identity (Command Tower's colours).
    pub identity: u8,
    /// The card types (`T_*`) of the permanents that entered under this player's control this
    /// turn, gone or not ("if an artifact entered ... this turn": Iron Man).
    pub entered_types: u16,
    /// A Hero entered under their control or attacked for them this turn (Avengers Assemble!).
    pub hero_turn: bool,
}

/// Creature types the league's cards care about (what a changeling counts as).
pub const CHANGELING_TYPES: &[&str] = &[
    "hero", "villain", "robot", "human", "dwarf", "elf", "goblin", "hobbit", "halfling", "wizard",
    "warrior", "soldier", "zombie", "dragon", "vampire", "beast", "spider", "mutant", "avenger",
    "inhuman", "army", "orc", "wolf", "cat", "bird", "knight", "rogue", "spy", "borg", "officer",
    "klingon",
];

/// Pays each mana symbol (`units`: the colours, or `COLORLESS`, that may pay it) from a
/// different source (`cap`: how many symbols each may pay - several only for a source of
/// mixed colours such as Ramos): a bipartite matching by augmenting paths, trying the
/// cheapest-to-lose sources first (not Treasures, not the colours `reserve` keeps, fewest
/// colours). `first` pays all it can (a filter: its activation costs the same either way).
/// How many symbols each source pays, or None if no assignment pays them all.
fn match_symbols(
    units: &[u8],
    srcs: &[(usize, u8, u8, bool)],
    cap: &[u32],
    reserve: u8,
    first: Option<usize>,
) -> Option<Vec<u32>> {
    let mut order: Vec<usize> = (0..srcs.len()).collect();
    order.sort_by_key(|&i| {
        let s = &srcs[i];
        (Some(i) != first, s.3, s.1 & reserve != 0, s.1.count_ones())
    });
    // Which source pays each symbol.
    let mut by: Vec<Option<usize>> = vec![None; units.len()];
    fn augment(
        u: usize,
        units: &[u8],
        srcs: &[(usize, u8, u8, bool)],
        cap: &[u32],
        order: &[usize],
        by: &mut [Option<usize>],
        seen: &mut [bool],
    ) -> bool {
        for &j in order {
            if seen[j] || srcs[j].1 & units[u] == 0 {
                continue;
            }
            seen[j] = true;
            let holders: Vec<usize> = (0..by.len()).filter(|&v| by[v] == Some(j)).collect();
            if (holders.len() as u32) < cap[j] {
                by[u] = Some(j);
                return true;
            }
            for v in holders {
                if augment(v, units, srcs, cap, order, by, seen) {
                    by[u] = Some(j);
                    return true;
                }
            }
        }
        false
    }
    for u in 0..units.len() {
        let mut seen = vec![false; srcs.len()];
        if !augment(u, units, srcs, cap, &order, &mut by, &mut seen) {
            return None;
        }
    }
    let mut paid = vec![0u32; srcs.len()];
    for j in by.into_iter().flatten() {
        paid[j] += 1;
    }
    Some(paid)
}

/// How a source that makes several mana may spend them on coloured symbols.
#[derive(Clone, Copy, PartialEq)]
enum Makes {
    /// All of one colour ("add three mana of any one color": Gilded Lotus).
    One,
    /// This many of each colour (Ramos, Dragon Engine).
    Each(u8),
    /// Any combination of colours (Baxter Building's filter).
    Any,
}

/// `match_symbols` with each source's own rule (`Makes`): a source of several mana of one
/// colour is tried with each colour the cost asks for.
fn match_kinds(
    units: &[u8],
    srcs: &[(usize, u8, u8, bool)],
    kind: &dyn Fn(usize) -> Makes,
    reserve: u8,
) -> Option<Vec<u32>> {
    // (Ramos counts as five sources, one for each colour.)
    let mut parts: Vec<(usize, u8, u8, bool)> = Vec::new();
    let mut cap: Vec<u32> = Vec::new();
    let mut whose: Vec<usize> = Vec::new();
    let mut choose: Vec<usize> = Vec::new();
    let mut first = None;
    let asked = units.iter().fold(0, |a, u| a | u);
    for (i, s) in srcs.iter().enumerate() {
        if let Makes::Each(n) = kind(i) {
            for c in 0..5 {
                parts.push((s.0, 1 << c, n, s.3));
                cap.push(n as u32);
                whose.push(i);
            }
            continue;
        }
        if kind(i) == Makes::Any {
            first = Some(parts.len());
        }
        if kind(i) == Makes::One && s.2 > 1 && (s.1 & asked).count_ones() > 1 {
            choose.push(parts.len());
        }
        parts.push(*s);
        cap.push(s.2 as u32);
        whose.push(i);
    }
    let fold = |by_part: Vec<u32>| {
        let mut paid = vec![0; srcs.len()];
        for (k, n) in by_part.into_iter().enumerate() {
            paid[whose[k]] += n;
        }
        paid
    };
    // Not payable even if each could mix its colours: no choice of colours helps.
    let mixed = match_symbols(units, &parts, &cap, reserve, first)?;
    if choose.is_empty() {
        return Some(fold(mixed));
    }
    // (Past three such sources the others pay one symbol each.)
    for &k in choose.iter().skip(3) {
        cap[k] = 1;
    }
    choose.truncate(3);
    let colors: Vec<Vec<u8>> = choose
        .iter()
        .map(|&k| (0..6).map(|c| 1u8 << c).filter(|b| parts[k].1 & asked & b != 0).collect())
        .collect();
    let ways: usize = colors.iter().map(Vec::len).product();
    (0..ways).find_map(|mut w| {
        let mut one = parts.clone();
        for (&k, cs) in choose.iter().zip(&colors) {
            one[k].1 = cs[w % cs.len()];
            w /= cs.len();
        }
        match_symbols(units, &one, &cap, reserve, first)
    })
    .map(fold)
}

/// The tokens that have an entry in `token_abilities`' table. The table's builder asserts that
/// each of its keys is listed here, so a new entry cannot be silently unreachable.
fn token_has_abilities(tok: Tok) -> bool {
    matches!(
        tok,
        Tok::Food | Tok::Clue | Tok::Map | Tok::Blood | Tok::Jace
    )
}

pub(super) fn token_abilities(tok: Tok) -> &'static [SimAbility] {
    // (Asked for every permanent, hundreds of thousands of times a game, and most tokens -
    // Treasures, creature tokens - have no entry in the table below.)
    if !token_has_abilities(tok) {
        return &[];
    }
    static TABLE: OnceLock<Vec<(Tok, Vec<SimAbility>)>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        use crate::abilities::{Amount, Target};
        let act = |mana: u8, tap: bool, effects: Vec<Effect>, text: &str| SimAbility {
            trig: Trig::Activated {
                mana,
                cost: Mana::generic(mana as u32),
                tap,
                sac_self: true,
                sac_other: false,
                discard: text.contains("discard"),
                life: 0,
                sorcery: false,
                extra: ActCost::default(),
            },
            cond: Cond::Always,
            optional: false,
            once: false,
            modal: false,
            modes: Vec::new(),
            mode_texts: Vec::new(),
            mode_restr: Vec::new(),
            mode_views: Vec::new(),
            modes_announce: false,
            effects,
            text: text.into(),
            until_eot: false,
            counter_goal: None,
            filter: Filter::default(),
            once_per_turn: false,
            second_draw: false,
            from_graveyard: false,
            card_restr: Default::default(),
            pay: None,
            gate: None,
            memo: Default::default(),
        };
        let it = Target {
            kind: crate::abilities::Kind::Creature,
            whose: Whose::Yours,
            mass: false,
            other: false,
            restricted: false,
            restr: Default::default(),
            count: 1,
        };
        let loyalty = |n: i8, effects: Vec<Effect>, text: &str| SimAbility {
            trig: Trig::Loyalty(n),
            cond: Cond::Always,
            optional: false,
            once: false,
            modal: false,
            modes: Vec::new(),
            mode_texts: Vec::new(),
            mode_restr: Vec::new(),
            mode_views: Vec::new(),
            modes_announce: false,
            effects,
            text: text.into(),
            until_eot: false,
            counter_goal: None,
            filter: Filter::default(),
            once_per_turn: false,
            second_draw: false,
            from_graveyard: false,
            card_restr: Default::default(),
            pay: None,
            gate: None,
            memo: Default::default(),
        };
        let table = vec![
            (
                Tok::Food,
                vec![act(
                    2,
                    true,
                    vec![Effect::GainLife(Amount::fixed(3))],
                    "{2}, {t}, sacrifice this: you gain 3 life",
                )],
            ),
            (
                Tok::Clue,
                vec![act(
                    2,
                    false,
                    vec![Effect::Draw {
                        amount: Amount::fixed(1),
                        you: true,
                    }],
                    "{2}, sacrifice this: draw a card",
                )],
            ),
            (
                Tok::Map,
                vec![act(
                    1,
                    true,
                    vec![Effect::PlusCounters {
                        amount: Amount::fixed(1),
                        to: it,
                    }],
                    "{1}, {t}, sacrifice this: target creature you control explores",
                )],
            ),
            (
                Tok::Blood,
                vec![act(
                    1,
                    true,
                    vec![Effect::Loot],
                    "{1}, {t}, discard a card, sacrifice this: draw a card",
                )],
            ),
            (
                Tok::Jace,
                vec![
                    // (The text makes it a surveil, not a scry.)
                    loyalty(-1, vec![Effect::Scry(Amount::fixed(1))], "[-1]: surveil 1."),
                    loyalty(
                        -3,
                        vec![Effect::Draw {
                            amount: Amount::fixed(1),
                            you: true,
                        }],
                        "[-3]: draw a card.",
                    ),
                ],
            ),
        ];
        for (t, _) in &table {
            assert!(
                token_has_abilities(*t),
                "token_has_abilities must list {t:?}: it has an entry in the token table"
            );
        }
        table
    });
    table
        .iter()
        .find(|(t, _)| *t == tok)
        .map(|(_, a)| a.as_slice())
        .unwrap_or(&[])
}

/// Checks of state-based actions in a row, each with something to do, that make an endless loop.
const ENDLESS: u32 = 500;

impl<'a> Game<'a> {
    pub fn card(&self, r: CardRef) -> &'a SimCard {
        let cards: &'a [SimCard] = self.players[r.0 as usize].cards;
        &cards[r.1 as usize]
    }

    /// Adds a line to the game log (if there is one), prefixed with the round; a line
    /// repeating the one before becomes "... (xN)".
    pub fn note(&mut self, f: impl FnOnce() -> String) {
        let round = self.round;
        if self.log.is_some() {
            let s = format!("R{} {}", round, f());
            if self.human.is_some() {
                self.show_step(&s);
            }
            let Some(l) = &mut self.log else { return };
            if let Some(last) = l.last_mut() {
                if *last == s {
                    *last = format!("{} (x2)", s);
                    return;
                }
                let n = last
                    .strip_prefix(s.as_str())
                    .and_then(|r| r.strip_prefix(" (x"))
                    .and_then(|r| r.strip_suffix(')'))
                    .and_then(|n| n.parse::<u32>().ok());
                if let Some(n) = n {
                    *last = format!("{} (x{})", s, n + 1);
                    return;
                }
            }
            l.push(s);
        }
    }

    /// The abilities a permanent has.
    pub fn abilities_of(&self, perm: &Perm) -> &'a [SimAbility] {
        if perm.no_abilities || perm.blank {
            return &[];
        }
        self.abilities_before_loss(perm)
    }

    /// Can permanent `x` have an ability of the kind `what` (`compile::SCAN_*`)? "No" is
    /// certain; it saves reading its abilities.
    pub(super) fn may_have(&self, x: &Perm, what: u8) -> bool {
        let known = matches!(x.tok, Tok::None | Tok::Creature | Tok::Other) && !x.food;
        let may = match (x.card, x.tok_src) {
            (None, None) => true,
            (a, b) => {
                !known || [a, b].into_iter().flatten().any(|r| self.card(r).scans & what != 0)
            }
        };
        #[cfg(any(test, feature = "verify-facts"))]
        assert!(
            may || self.abilities_before_loss(x).iter().all(|a| scan_bits(a) & what == 0),
            "an ability missed"
        );
        may
    }

    /// The abilities a permanent has before layer 6 takes any away ("loses all abilities"):
    /// what its static abilities do in layers 1 to 5 still applies (CR 613.6).
    pub fn abilities_before_loss(&self, perm: &Perm) -> &'a [SimAbility] {
        match (perm.tok, perm.card) {
            (Tok::None | Tok::Creature | Tok::Other, Some(r)) => {
                let c = self.card(r);
                match (&c.back, perm.transformed) {
                    (Some(b), true) => &b.abilities,
                    _ if perm.food => c.food_abilities.get_or_init(|| {
                        let mut v = c.abilities.clone();
                        v.extend(token_abilities(Tok::Food).iter().cloned());
                        v
                    }),
                    _ => &c.abilities,
                }
            }
            _ => self.token_own_abilities(perm),
        }
    }

    /// The abilities a token without a card was made with (also while it's a copy of a card).
    pub(super) fn token_own_abilities(&self, perm: &Perm) -> &'a [SimAbility] {
        match perm.tok {
            // In quotes ("Landfall — ..." on Zabu).
            Tok::Creature => match perm.tok_src.and_then(|r| self.card(r).token.as_ref()) {
                Some(t) => &t.abilities,
                None => &[],
            },
            t => token_abilities(t),
        }
    }

    /// The activated abilities a permanent borrows from cards in its controller's graveyard
    /// ("Thranduil has all activated abilities of all Elf cards in your graveyard"): each as
    /// (the lending card, its ability index), in graveyard order. Mana abilities are left out
    /// (they make Thranduil a mana source, `sources`), and so are abilities that work only
    /// from the graveyard.
    pub fn borrowed(&self, perm: &Perm) -> Vec<(CardRef, usize)> {
        let Some(sub) = perm.card.and_then(|r| self.card(r).borrows_gy.as_deref()) else {
            return Vec::new();
        };
        if perm.no_abilities || perm.blank || perm.transformed {
            return Vec::new();
        }
        let p = perm.ctrl as usize;
        let mut out = Vec::new();
        for &gk in &self.players[p].graveyard {
            let r = (p as u8, gk);
            let c = self.card(r);
            if !c.has_subtype(sub) {
                continue;
            }
            for (k, a) in c.abilities.iter().enumerate() {
                if matches!(a.trig, Trig::Activated { .. })
                    && !a.from_graveyard
                    && !a.graveyard_only()
                    && !crate::playtest::ai::mana_only(a)
                {
                    out.push((r, k));
                }
            }
        }
        out
    }

    /// The graveyard card whose mana ability a permanent without its own uses (`borrowed`'s
    /// mana abilities): plain "{T}: Add ..." abilities only, the most mana first.
    fn borrowed_mana(&self, perm: &Perm, own: &'a SimCard) -> Option<CardRef> {
        let sub = own.borrows_gy.as_deref()?;
        if own.mana_ability || perm.no_abilities || perm.blank {
            return None;
        }
        let p = perm.ctrl as usize;
        self.players[p]
            .graveyard
            .iter()
            .map(|&gk| (p as u8, gk))
            .filter(|&r| {
                let c = self.card(r);
                c.has_subtype(sub)
                    && c.mana_ability
                    && !c.chooses_color
                    && !c.mana_identity
                    && !c.mana_opp_lands
                    && c.counter_mana.is_none()
            })
            .max_by_key(|&r| {
                let c = self.card(r);
                let n = match &c.mana_count {
                    Some(w) if w.contains("power") => perm.p.clamp(0, 10) as u8,
                    Some(w) => self.count_of(p, Some(perm.id), w).map_or(c.mana_amount, |k| k.clamp(0, 10) as u8),
                    None => c.mana_amount,
                };
                (n, c.produces.count_ones())
            })
    }

    /// Ability `k` of a permanent: its own, or (from `BORROW_BASE`) one it borrows
    /// (`borrowed`).
    pub fn ability_at(&self, perm: &Perm, k: usize) -> Option<&'a SimAbility> {
        if k >= BORROW_BASE {
            let (r, j) = *self.borrowed(perm).get(k - BORROW_BASE)?;
            return self.card(r).abilities.get(j);
        }
        self.abilities_of(perm).get(k)
    }

    /// The abilities a player may try to activate on a permanent, with the index
    /// `activate` takes: its own, then the borrowed ones.
    pub fn activatable(&self, perm: &Perm) -> impl Iterator<Item = (usize, &'a SimAbility)> + 'a {
        let lent: Vec<(usize, &'a SimAbility)> = self
            .borrowed(perm)
            .into_iter()
            .enumerate()
            .filter_map(|(n, (r, j))| Some((BORROW_BASE + n, self.card(r).abilities.get(j)?)))
            .collect();
        self.abilities_of(perm).iter().enumerate().chain(lent)
    }

    /// The rule-changing statics (`R_*`) a permanent has.
    pub fn perm_rules(&self, perm: &Perm) -> u32 {
        if perm.no_abilities || perm.blank {
            return 0;
        }
        match (perm.tok, perm.card) {
            (Tok::None | Tok::Creature | Tok::Other, Some(r)) => {
                let c = self.card(r);
                match (&c.back, perm.transformed) {
                    (Some(b), true) => b.rules,
                    _ => c.rules,
                }
            }
            _ => 0,
        }
    }

    /// Does any player's permanent have this rule (`R_*`)?
    pub fn rule_anywhere(&self, bit: u32) -> bool {
        self.rules.iter().any(|r| r & bit != 0)
    }

    /// The combat damage creature `x` assigns: its power, or its toughness under Ghalta the
    /// Immovable / The Kingpin of Crime, or its negative power as positive (Loot).
    pub fn combat_power(&self, x: &Perm) -> i16 {
        let c = x.ctrl as usize;
        if x.t > x.p
            && (self
                .rules
                .get(c)
                .is_some_and(|r| r & R_TOUGHNESS_DAMAGE != 0)
                || self.players[c].toughness_damage_turn)
        {
            return x.t;
        }
        if x.p < 0 && self.perm_rules(x) & R_NEGATIVE_POWER != 0 {
            return -x.p;
        }
        x.p
    }

    pub fn idx(&self, id: u32) -> Option<usize> {
        self.perms.iter().position(|p| p.id == id)
    }

    /// `p`'s opponents still in the game, in turn order after `p` (so a choice that keeps
    /// the first of equals doesn't always land on seat 0).
    pub fn opponents(&self, p: usize) -> Vec<usize> {
        let n = self.players.len();
        (1..n)
            .map(|k| (p + k) % n)
            .filter(|&o| self.players[o].alive)
            .collect()
    }

    pub fn chance(&mut self, p: f32) -> bool {
        (self.rng.next() % 10_000) as f32 / 10_000.0 < p
    }

    pub fn rand(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.rng.next() % n as u64) as usize
        }
    }

    // ------------------------------------------------------------ statics

    /// Re-applies static effects: anthems, Equipment and Aura bonuses, conditional
    /// self-buffs, locks; then state-based actions.
    /// Works out everything that follows from the rest of the board: power, toughness and
    /// keywords after counters, Auras, Equipment and static abilities, ward and protection,
    /// types a static ability gives, each player's rule-changing statics and enduring story.
    ///
    /// Most calls come when nothing has changed since the last one (state-based actions call
    /// it on every pass), so it does the work only if the battlefield was touched since its
    /// last run (`Tracked`), if anything else this board's static abilities read differs
    /// (`SimCard::static_reads`, `RecalcInputs`), or if that
    /// run still changed a result (a second run can then change more: an anthem that turns
    /// on a "power 4 or greater" condition). Otherwise the results already stand.
    pub fn recalc(&mut self) {
        self.recalc_or_skip();
        // (Counted on every call, skipped or not, as before the skip existed.)
        if self.ext.layer_count.is_some() {
            self.count_layers();
        }
    }

    fn recalc_or_skip(&mut self) {
        self.tick += 1;
        // (The inputs as they were, to name what changed.)
        #[cfg(feature = "recalc-trace")]
        {
            self.recalc_state.now = self.recalc_state.inputs.clone();
        }
        // The board says which of the rest matters: most have no static ability that reads
        // anything but permanents, and then a drawn card or a lost life point changes nothing
        // here. (Inputs nothing read are left as they were: a board that reads them now, and
        // didn't at the last run, runs again rather than compare with old ones.)
        let settled = self.recalc_state.settled && !self.perms.touched();
        let reads = self.recalc_state.reads | self.lists_read();
        let mut synced = false;
        let skip = settled
            && if reads & READS_REST != 0 {
                synced = self.recalc_state.reads & READS_REST != 0;
                synced && self.sync_recalc_inputs()
            } else {
                (reads & READS_TURN == 0 || self.recalc_state.active == self.active)
                    && (reads & READS_LIFE == 0
                        || self.recalc_state.life == self.life_totals())
            };
        self.recalc_state.skipped = skip;
        if skip {
            #[cfg(any(test, feature = "verify-recalc"))]
            self.verify_recalc_skip();
            #[cfg(feature = "recalc-trace")]
            recalc_trace::ran(false, true);
            return;
        }
        #[cfg(feature = "recalc-trace")]
        let was_settled = self.recalc_state.settled;
        // (A touch that left the battlefield as it was, with the same inputs: a skip lost.)
        #[cfg(feature = "recalc-trace")]
        let noop_touch = self.perms.touched()
            && self.recalc_state.now == self.recalc_state.inputs
            && format!("{:?}", *self.perms) == self.recalc_state.seen;
        #[cfg(feature = "recalc-trace")]
        if was_settled && !self.perms.touched() {
            let (a, b) = (&self.recalc_state.now, &self.recalc_state.inputs);
            let why = if a.game != b.game {
                diff_dbg(&a.game, &b.game, "game")
            } else if a.ext != b.ext {
                diff_dbg(&a.ext, &b.ext, "ext")
            } else if a.last_targets != b.last_targets {
                "last_targets".into()
            } else if a.last_countered != b.last_countered {
                "last_countered".into()
            } else if a.hand_power != b.hand_power {
                "hand_power".into()
            } else if a.land_pt != b.land_pt {
                "land_pt".into()
            } else if a.while_on != b.while_on {
                "while_on".into()
            } else {
                let mut w = String::from("players?");
                for (x, y) in a.players.iter().zip(b.players.iter()) {
                    if x.values != y.values {
                        w = diff_dbg(&x.values, &y.values, "player");
                        break;
                    }
                    for (n, same) in [
                        ("library", x.library == y.library),
                        ("hand", x.hand == y.hand),
                        ("graveyard", x.graveyard == y.graveyard),
                        ("exile", x.exile == y.exile),
                    ] {
                        if !same {
                            w = format!("player.{}", n);
                            break;
                        }
                    }
                    if w != "players?" {
                        break;
                    }
                }
                w
            };
            recalc_trace::why(why);
        }
        // What this run changes: the per-permanent results are compared, the rarer ones
        // (types, colours, enduring story) report themselves.
        let mut before = std::mem::take(&mut self.recalc_state.results);
        before.clear();
        before.extend(self.perms.iter().map(RecalcResult::of));
        let reads = self.recalc_reads();
        self.recalc_state.reads = reads;
        self.recalc_state.active = self.active;
        if reads & READS_LIFE != 0 {
            self.recalc_state.life = self.life_totals();
        }
        if reads & READS_REST != 0 && !synced {
            self.sync_recalc_inputs();
        }
        let rules = self.rules;
        let moved = self.recalc_run();
        let same = !moved
            && rules == self.rules
            && before.len() == self.perms.len()
            && before
                .iter()
                .zip(self.perms.iter())
                .all(|(b, x)| *b == RecalcResult::of(x));
        self.recalc_state.results = before;
        self.recalc_state.settled = same;
        // (The run may have given a player an enduring story, which is an input too.)
        if moved && reads & READS_REST != 0 {
            self.sync_recalc_inputs();
        }
        #[cfg(feature = "recalc-trace")]
        {
            recalc_trace::ran(true, was_settled && noop_touch);
            self.recalc_state.seen = format!("{:?}", *self.perms);
        }
        self.perms.clear_touched();
    }

    /// Brings the remembered inputs up to date with the game; true if they already were. One
    /// pass compares and keeps, in place. (A copy of all the inputs on every call, compared
    /// afterwards, cost more time than the skipped runs saved.)
    fn sync_recalc_inputs(&mut self) -> bool {
        let mut inputs = std::mem::take(&mut self.recalc_state.inputs);
        let same = inputs.sync(self);
        self.recalc_state.inputs = inputs;
        same
    }

    fn life_totals(&self) -> [(i32, bool); 8] {
        let mut life = [(0, false); 8];
        for (l, p) in life.iter_mut().zip(self.players.iter()) {
            *l = (p.life, p.enduring_story);
        }
        life
    }

    /// What a run on this board reads apart from the battlefield (`READS_*`).
    fn recalc_reads(&self) -> u8 {
        self.perms.iter().fold(self.lists_read(), |m, x| {
            let Some(r) = x.card else { return m };
            let own = match x.tok {
                Tok::None | Tok::Creature | Tok::Other => 0,
                // (Its abilities are the token's, which nobody has sorted: `abilities_of`.)
                t if token_abilities(t).iter().any(|a| matches!(a.trig, Trig::Static)) => READS_REST,
                _ => 0,
            };
            m | own | self.card(r).static_reads
        })
    }

    /// `READS_REST` if there is an emblem, or an effect kept in a list of its own that a run
    /// applies ("equal to the number of cards in your hand", "for as long as ~ remains").
    #[inline]
    fn lists_read(&self) -> u8 {
        let any = !self.ext.hand_power.is_empty()
            || !self.ext.land_pt.is_empty()
            || !self.ext.while_on.is_empty()
            || self.players.iter().any(|p| !p.emblems.is_empty());
        if any { READS_REST } else { 0 }
    }

    /// `recalc` is about to skip its work: check that doing it would change nothing.
    #[cfg(any(test, feature = "verify-recalc"))]
    fn verify_recalc_skip(&mut self) {
        #[cfg(test)]
        RECALC_SKIPS.with(|n| n.set(n.get() + 1));
        // (Only a look: the marks the work leaves on the players and the battlefield are put
        // back, as the assertion below says it changed nothing.)
        let marks = (self.perms.marks(), self.players.marks());
        // Everything the work writes: the battlefield, the rules in force and the players'
        // enduring stories. (The whole of `ext` as well with `--features verify-recalc`: its
        // text form is too slow for every test run.)
        let perms: Vec<Perm> = (*self.perms).clone();
        let rules = self.rules;
        let stories: Vec<_> = self.players.iter().map(|p| p.enduring_story).collect();
        #[cfg(feature = "verify-recalc")]
        let ext = format!("{:?}", self.ext);
        let moved = self.recalc_run();
        assert!(
            !moved
                && perms == *self.perms
                && rules == self.rules
                && self
                    .players
                    .iter()
                    .map(|p| p.enduring_story)
                    .eq(stories.iter().copied()),
            "recalc skipped a run that changes the board:\n{:?}\n{:?}",
            perms,
            *self.perms
        );
        #[cfg(feature = "verify-recalc")]
        assert_eq!(
            ext,
            format!("{:?}", self.ext),
            "recalc skipped a run that changes `ext`"
        );
        self.perms.set_marks(marks.0);
        self.players.set_marks(marks.1);
        self.perms.clear_touched();
    }

    /// The work of `recalc`. True if it changed a type, a colour or an enduring story (the
    /// caller compares the other results itself). The steps follow the layers of CR 613.1;
    /// design step L1 turns each into the effects of its layer.
    fn recalc_run(&mut self) -> bool {
        let mut moved = false;
        let work = self.recalc_reset();
        let based = self.recalc_attached(work, &mut moved);
        self.recalc_layer4(work, &mut moved);
        self.recalc_statics(work, &based);
        self.recalc_rules(work);
        self.recalc_story(work, &mut moved);
        moved
    }

    /// Does this step of `recalc` have anything to do, by what is on the battlefield (`work`:
    /// `SimCard::static_work` and `recalc_reset`)? Tests do every step, and `found_work` then
    /// checks that a step left out would have found nothing.
    #[inline]
    fn has_work(work: u16, step: u16) -> bool {
        cfg!(any(test, feature = "verify-facts")) || work & step != 0
    }

    /// A step found something to do: `work` must have said so.
    #[inline]
    fn found_work(work: u16, step: u16) {
        if cfg!(any(test, feature = "verify-facts")) {
            assert!(work & step != 0, "recalc would have left out step {step:#x}");
        }
    }

    /// Every permanent back to its own values: base (or set base) P/T, counters, effects
    /// from resolved spells and abilities, its own keywords, wards and protections. Returns
    /// which later steps have something to do (`WORK_*`).
    #[inline]
    fn recalc_reset(&mut self) -> u16 {
        let mut work = 0;
        if self.ext.while_on.iter().any(|w| matches!(w.what, WhileWhat::NoAbilities)) {
            work |= WORK_ATTACHED;
        }
        // Lands each player controls, for "power and toughness are each equal to the number
        // of lands you control" (counted only when something has that ability).
        let mut lands = [0i16; 8];
        if !self.ext.land_pt.is_empty() {
            for x in self.perms.iter().filter(|x| x.is(T_LAND)) {
                lands[x.ctrl as usize % 8] += 1;
            }
        }
        let (hand_power, players) = (&self.ext.hand_power, &self.players);
        let land_pt = &self.ext.land_pt;
        let later = self.ext.later.on;
        for x in self.perms.iter_mut() {
            let (mut bp, mut bt) = x.temp_base.unwrap_or((x.base_p, x.base_t));
            // Characteristic-defining P/T (layer 7a) is overridden by an effect that sets
            // base power and toughness (7b, CR 613.4).
            let cda = x.temp_base.is_none();
            if cda && hand_power.contains(&x.id) {
                bp = players[x.ctrl as usize % players.len()].hand.len() as i16;
            }
            if cda && land_pt.contains(&x.id) && !x.no_abilities {
                bp = lands[x.ctrl as usize % 8];
                bt = bp;
            }
            let (tp, tt) = x.till_pt();
            x.p = stat(bp as i32 + x.counters as i32 + x.temp_p as i32 + tp as i32);
            x.t = stat(bt as i32 + x.counters as i32 + x.temp_t as i32 + tt as i32);
            x.eff_kw = x.kw | x.temp_kw;
            x.locked = x.lock_effect;
            x.blank = false;
            x.loss_ts = 0;
            x.animated = false;
            if let Some(r) = x.card {
                let c = &self.players[r.0 as usize].cards[r.1 as usize];
                x.ward = c.ward;
                x.protection = c.protection;
                x.hexproof_from = c.hexproof_from;
                // A Spacecraft with enough charge counters is a creature (CR 722.2b), also
                // when it has lost its abilities (that's a later layer: CR 613.6).
                if later {
                    x.animated = c.station_at > 0
                        && x.other_counters >= c.station_at
                        && !x.transformed
                        && !x.is(T_CREATURE);
                }
                work |= c.static_work;
                // (A card that is a token of another kind has that token's abilities: no kind of
                // token has a static one, `no_token_kind_has_a_static_ability`.)
            } else {
                // Tokens have no printed ward; granted ward is re-applied below.
                x.ward = 0;
            }
            // (What such an Aura did is undone in the same step once it's gone.)
            if x.temp_blank || x.retyped || x.aura_sub.is_some() {
                work |= WORK_ATTACHED;
            }
            if x.hone > 0 || matches!(x.tok, Tok::Equip(..)) {
                work |= WORK_EQUIPMENT;
            }
        }
        work
    }

    /// Auras that set what their permanent is (layers 4, 5, 6 and 7b) and effects that
    /// take all abilities away (layer 6). Returns the permanents whose base P/T an Aura sets.
    #[inline]
    fn recalc_attached(&mut self, work: u16, moved: &mut bool) -> Vec<u32> {
        if !Self::has_work(work, WORK_ATTACHED) {
            return Vec::new();
        }
        // Auras that make their permanent something else ("loses all abilities and is a 1/1
        // Skeleton", "is a 5/5 Construct creature"): before other statics, which a blanked
        // creature no longer has.
        let mut sets = Vec::new();
        let mut blanked = Vec::new();
        // "... is a green and white Citizen creature" (Witness Protection): (the permanent,
        // its new colours and creature type).
        let mut retypes: Vec<(u32, u8, String)> = Vec::new();
        // "... is a Construct creature ... in addition to its other types" (Puppet Crafting).
        let mut added_subs: Vec<(u32, String)> = Vec::new();
        for x in &self.perms {
            if let (Some(r), Some(a)) = (x.card, x.attached) {
                if let Some(s) = self.card(r).attached_sets.filter(|_| !x.no_abilities) {
                    sets.push((a, s, x.timestamp));
                    if s.creature && s.retype.is_none() {
                        let found = self.card(r).abilities.iter().find_map(|ab| {
                            added_subtype_of(&ab.text).filter(|_| {
                                ab.text.starts_with("enchanted") || ab.text.starts_with("equipped")
                            })
                        });
                        if let Some(sub) = found {
                            added_subs.push((a, sub));
                        }
                    }
                    if s.retype.is_some() {
                        let found = self.card(r).abilities.iter().find_map(|ab| {
                            retype_of(&ab.text).filter(|_| ab.text.starts_with("enchanted"))
                        });
                        if let Some((colors, sub)) = found {
                            retypes.push((a, colors, sub));
                        }
                    }
                }
                // "Enchanted creature ... is a Salamander" (De-evolve): its colours stay.
                if self.card(r).special && !x.no_abilities {
                    let salamander = self.card(r).abilities.iter().any(|ab| ab.text.starts_with(super::later::SALAMANDER));
                    if let Some(i) = self.idx(a).filter(|_| salamander) {
                        retypes.push((a, self.perms[i].colors, "salamander".into()));
                    }
                }
                // "Enchanted creature loses all abilities" (Enchanted River's Grasp).
                if self.card(r).attached_blank && !x.no_abilities {
                    blanked.push((a, x.timestamp));
                }
            }
        }
        // "Loses all abilities until end of turn" (Flourishing Grapple).
        blanked.extend(
            self.perms
                .iter()
                .filter(|x| x.temp_blank)
                .map(|x| (x.id, x.temp_blank_ts)),
        );
        // "It loses all abilities for as long as ~ remains on the battlefield".
        for w in &self.ext.while_on {
            if matches!(w.what, WhileWhat::NoAbilities) {
                blanked.push((w.target, w.ts));
            }
        }
        for (a, ts) in blanked {
            Self::found_work(work, WORK_ATTACHED);
            if let Some(i) = self.idx(a) {
                let x = &mut self.perms[i];
                x.blank = true;
                x.loss_ts = x.loss_ts.max(ts);
                x.eff_kw = x.temp_kw;
                x.ward = 0;
                x.protection = 0;
                x.hexproof_from = 0;
            }
        }
        // Permanents whose base P/T an Aura sets (no characteristic-defining P/T then).
        let mut based: Vec<u32> = Vec::new();
        // Effects that set base power and toughness (layer 7b) apply in timestamp order, so
        // the latest wins (CR 613.4b, 613.7): two such Auras by when each was attached, and
        // an Aura against "has base power and toughness N/M until end of turn" by when that
        // effect was created. Design step L2.
        sets.sort_by_key(|e| e.2);
        for (a, s, ts) in sets {
            Self::found_work(work, WORK_ATTACHED);
            let Some(i) = self.idx(a) else { continue };
            based.push(a);
            let x = &mut self.perms[i];
            let (bp, bt) = match x.temp_base {
                Some(b) if x.temp_base_ts > ts => b,
                _ => (s.power, s.toughness),
            };
            // The new base, then counters and every modifier: until end of turn and
            // "until your next turn" (`till`) alike (CR 613.4b-c).
            let (tp, tt) = x.till_pt();
            x.p = stat(bp as i32 + x.counters as i32 + x.temp_p as i32 + tp as i32);
            x.t = stat(bt as i32 + x.counters as i32 + x.temp_t as i32 + tt as i32);
            if s.creature && !x.is(T_CREATURE) {
                x.animated = true;
            }
            if s.blank {
                x.blank = true;
                x.loss_ts = x.loss_ts.max(ts);
                x.eff_kw = x.temp_kw;
                x.ward = 0;
                x.protection = 0;
                x.hexproof_from = 0;
            }
        }
        // Keywords granted until end of turn before the loss of all abilities are taken
        // away by it; those granted after stay (layer 6 in timestamp order, CR 613.7).
        for x in self.perms.iter_mut() {
            if x.loss_ts == 0 || x.temp_grants.is_empty() {
                continue;
            }
            let (mut older, mut newer) = (0, 0);
            for &(kw, ts) in &x.temp_grants {
                if ts < x.loss_ts {
                    older |= kw;
                } else {
                    newer |= kw;
                }
            }
            x.eff_kw &= !(older & !newer);
        }
        // The creature type such an Aura adds, while it's attached (CR 205.1b, 613.1d).
        for i in 0..self.perms.len() {
            let id = self.perms[i].id;
            let want = added_subs.iter().find(|r| r.0 == id).map(|r| r.1.clone());
            if want == self.perms[i].aura_sub {
                continue;
            }
            Self::found_work(work, WORK_ATTACHED);
            *moved = true;
            let printed: Vec<String> = self.perms[i]
                .card
                .map(|r| self.card(r).subtypes.clone())
                .unwrap_or_default();
            let x = &mut self.perms[i];
            if let Some(old) = x.aura_sub.take() {
                if !printed.contains(&old) {
                    x.subtypes.retain(|s| *s != old);
                }
            }
            if let Some(new) = want {
                if !x.subtypes.contains(&new) {
                    x.subtypes.push(new.clone());
                }
                x.aura_sub = Some(new);
            }
        }
        // The printed colours and creature types are back once such an Aura is gone.
        for i in 0..self.perms.len() {
            let id = self.perms[i].id;
            let now = retypes.iter().find(|r| r.0 == id);
            match (now, self.perms[i].retyped) {
                (Some((_, colors, sub)), false) => {
                    *moved = true;
                    let x = &mut self.perms[i];
                    x.retyped = true;
                    x.colors = *colors;
                    x.subtypes = vec![sub.clone()];
                }
                (None, true) => {
                    Self::found_work(work, WORK_ATTACHED);
                    let printed = self.perms[i].card.map(|r| {
                        let c = self.card(r);
                        (c.colors, c.subtypes.clone())
                    });
                    *moved = true;
                    let x = &mut self.perms[i];
                    x.retyped = false;
                    if let Some((colors, subtypes)) = printed {
                        x.colors = colors;
                        x.subtypes = subtypes;
                    }
                }
                _ => {}
            }
        }
        based
    }

    /// Type-changing statics of the permanents themselves (layer 4).
    #[inline]
    fn recalc_layer4(&mut self, work: u16, moved: &mut bool) {
        if !Self::has_work(work, WORK_TYPES) {
            return;
        }
        // Layer 4 (CR 613.1d): type-changing statics apply before the statics that read types
        // in layers 6 and 7 ("Knights you control get +1/+1" sees Skyknight Squire as a
        // Knight in the same run). Design step L1.
        // "As long as ..., this creature ... is all creature types" (Undercover Skrull): every
        // type a changeling counts as while the condition holds, its printed ones otherwise.
        let mut flips: Vec<(usize, bool)> = Vec::new();
        for (i, x) in self.perms.iter().enumerate() {
            let Some(c) = x.card.map(|r| self.card(r)).filter(|c| c.all_types_static) else {
                continue;
            };
            let _ = c;
            // An Aura that makes it "a ... Skeleton creature" sets its types later (by
            // timestamp, CR 613.7) and wins. Losing its abilities in layer 6 doesn't stop
            // this layer 4 part (CR 613.6).
            let on = !x.retyped
                && self.abilities_before_loss(x).iter().any(|a| {
                    matches!(a.trig, Trig::Static)
                        && has!(a.text, "is all creature types")
                        && self.cond_holds(&a.cond, x.ctrl as usize, Some(i))
                });
            if on != x.all_types {
                flips.push((i, on));
            }
        }
        // "As long as ~ has three or more +1/+1 counters on it, it ... is a Knight in addition
        // to its other types" (Skyknight Squire).
        let mut subs: Vec<(usize, bool, &'a str)> = Vec::new();
        for (i, x) in self.perms.iter().enumerate() {
            let Some(c) = x.card.map(|r| self.card(r)) else {
                continue;
            };
            let Some(sub) = c.static_subtype.as_deref() else {
                continue;
            };
            if c.subtypes.iter().any(|s| s == sub) || x.retyped {
                continue;
            }
            // (Still a Knight when it loses its abilities: CR 613.6, as above.)
            let on = self.abilities_before_loss(x).iter().any(|a| {
                matches!(a.trig, Trig::Static)
                    && has!(a.text, " in addition to its other types")
                    && self.cond_holds(&a.cond, x.ctrl as usize, Some(i))
            });
            if on != x.subtypes.iter().any(|s| s == sub) {
                subs.push((i, on, sub));
            }
        }
        for (i, on, sub) in subs {
            Self::found_work(work, WORK_TYPES);
            *moved = true;
            if on {
                self.perms[i].subtypes.push(sub.to_string());
            } else {
                self.perms[i].subtypes.retain(|s| s != sub);
            }
        }
        for (i, on) in flips {
            Self::found_work(work, WORK_TYPES);
            *moved = true;
            let printed: &[String] = match self.perms[i].card {
                Some(r) => &self.players[r.0 as usize].cards[r.1 as usize].subtypes,
                None => &[],
            };
            let x = &mut self.perms[i];
            x.all_types = on;
            if on {
                for t in CHANGELING_TYPES {
                    if !x.subtypes.iter().any(|s| s == t) {
                        x.subtypes.push(t.to_string());
                    }
                }
            } else if !x.retyped {
                x.subtypes
                    .retain(|s| !CHANGELING_TYPES.contains(&s.as_str()) || printed.contains(s));
            }
        }
    }

    /// Static abilities that grant abilities (layer 6) and set or change P/T (7a, 7c):
    /// collected first (they read the board), then applied.
    #[inline]
    fn recalc_statics(&mut self, work: u16, based: &[u32]) {
        // Collect static effects first (they read the board), then apply. (The list is
        // kept between calls so that it isn't allocated each time.)
        let mut fx = std::mem::take(&mut self.ext.effects);
        fx.clear();
        let sources = if Self::has_work(work, WORK_EFFECTS) { self.perms.len() } else { 0 };
        for si in 0..sources {
            let src = &self.perms[si];
            // (Most have neither of what follows.)
            if src.card.is_none_or(|r| self.card(r).cda.is_none() && !self.card(r).has_static) {
                continue;
            }
            // Characteristic-defining power/toughness ("~'s power and toughness are each
            // equal to the number of creatures you control").
            if let Some(cda) = src
                .card
                .and_then(|r| self.card(r).cda.as_ref())
                .filter(|_| !src.no_abilities && !src.blank)
                // A set base P/T ("has base power and toughness 0/0 until end of turn",
                // Lignify) overrides it (CR 613.4b) rather than adding to it.
                .filter(|_| src.temp_base.is_none() && !based.contains(&src.id))
            {
                Self::found_work(work, WORK_EFFECTS);
                let k = self
                    .count_of(src.ctrl as usize, Some(src.id), &cda.phrase)
                    .map_or(0, |k| stat(k as i32));
                push_parts(
                    &mut fx,
                    si,
                    if cda.power { k } else { 0 },
                    if cda.toughness { k + cda.plus_t } else { 0 },
                    0,
                    false,
                    true,
                    src.timestamp,
                );
            }
            if src.card.is_none_or(|r| !self.card(r).has_static)
                || matches!(
                    src.tok,
                    Tok::Treasure | Tok::Food | Tok::Clue | Tok::Map | Tok::Blood | Tok::Jace
                )
            {
                continue;
            }
            for a in self.abilities_of(src) {
                if self.ext.later.on && a.text.starts_with(super::later::SALAMANDER) {
                    if let Some(t) = src.attached.and_then(|id| self.idx(id)) {
                        push_parts(&mut fx, t, -4, 0, CANT_BLOCK, false, false, src.timestamp);
                    }
                    continue;
                }
                if let Some(on) = self.ext.later.on.then(|| self.mbc_pumps(si, a)).flatten() {
                    for (ti, n) in on {
                        push_parts(&mut fx, ti, n, n, 0, false, false, src.timestamp);
                    }
                    continue;
                }
                let effects = a.static_effects();
                if effects.is_empty() || !self.cond_holds(&a.cond, src.ctrl as usize, Some(si)) {
                    continue;
                }
                Self::found_work(work, WORK_EFFECTS);
                // ("During your turn, equipped creature gets +2/+0": Quick-Draw Katana.)
                let attached_text = a.text.starts_with("equipped")
                    || a.text.starts_with("enchanted")
                    || a.text.starts_with("during your turn, equipped");
                // "Each creature you control that you've put one or more +1/+1 counters on this
                // turn has hexproof" (Kid Loki).
                let countered =
                    has!(a.text, "that you've put one or more +1/+1 counters on this turn");
                for &(k, granted) in effects {
                    let (dp, dt, kw, lock, target) = match &a.effects[k as usize] {
                        Effect::Pump {
                            power,
                            toughness,
                            to,
                            until_eot: false,
                        } => {
                            // "+1/+1 for each Forest you control": the reader's typical count
                            // (3 per unit) becomes the real one.
                            let per_each = a.text.for_each().and_then(|rest| {
                                self.count_of(src.ctrl as usize, Some(src.id), rest)
                            });
                            // "+2/+0 for every seven cards in your graveyard".
                            let per_each = per_each.or_else(|| {
                                let (n, what) = a.text.for_every()?;
                                // (Not scaled by the reader: three "units" per step.)
                                self.count_of(src.ctrl as usize, Some(src.id), what)
                                    .map(|k| 3 * (k / n))
                            });
                            match per_each {
                                Some(k) => (
                                    stat(*power as i32 * k as i32 / 3),
                                    stat(*toughness as i32 * k as i32 / 3),
                                    0,
                                    false,
                                    Some(to),
                                ),
                                None => (*power as i16, *toughness as i16, 0, false, Some(to)),
                            }
                        }
                        Effect::Shrink {
                            amount,
                            to,
                            until_eot: false,
                        } => (-amount.n as i16, -amount.n as i16, 0, false, Some(to)),
                        Effect::Grant {
                            to,
                            until_eot: false,
                            ..
                        } => (0, 0, granted, false, Some(to)),
                        Effect::Lock {
                            target,
                            lasting: true,
                        } if attached_text => (0, 0, 0, true, Some(target)),
                        _ => continue,
                    };
                    let Some(to) = target else { continue };
                    if attached_text {
                        if let Some(t) = src.attached.and_then(|id| self.idx(id)) {
                            push_parts(&mut fx, t, dp, dt, kw, lock, false, src.timestamp);
                        }
                        continue;
                    }
                    if !to.mass {
                        if to.kind == crate::abilities::Kind::It || a.text.starts_with('~') {
                            push_parts(&mut fx, si, dp, dt, kw, lock, false, src.timestamp);
                        }
                        continue;
                    }
                    let filt = &a.filter;
                    let r = &to.restr;
                    let d = self.dyn_values(r, None, src.ctrl as usize, Some(src.id));
                    let narrowed = !r.is_empty();
                    for (ti, t) in self.perms.iter().enumerate() {
                        let mine = t.ctrl == src.ctrl;
                        let ok_side = match to.whose {
                            Whose::Yours => mine,
                            Whose::Theirs => !mine,
                            Whose::Any => true,
                        };
                        if !ok_side {
                            continue;
                        }
                        if r.any_types != 0 {
                            if !(t.is(r.any_types)
                                || r.any_types & T_CREATURE != 0 && t.is_creature())
                            {
                                continue;
                            }
                        } else if !t.is_creature()
                            && filt.types & !T_CREATURE == 0
                            // ("Spacecraft you control have hexproof", stationed or not.)
                            && !(to.kind == crate::abilities::Kind::Permanent && r.subtypes[0] != 0)
                        {
                            continue;
                        }
                        if countered && !t.countered_turn {
                            continue;
                        }
                        if (to.other || filt.other) && ti == si {
                            continue;
                        }
                        if narrowed {
                            if !self.perm_ok(r, t, &d) {
                                continue;
                            }
                        } else if let Some(sub) = &filt.subtype {
                            if !t.subtypes.iter().any(|s| s == sub) {
                                continue;
                            }
                        }
                        push_parts(&mut fx, ti, dp, dt, kw, lock, false, src.timestamp);
                    }
                }
            }
        }
        // "Each hone counter on an Equipment grants +1/+0 to equipped creature" (Sting), and
        // Equipment tokens' bonuses ("Equipped creature gets +1/+0").
        let equipment: &[Perm] =
            if Self::has_work(work, WORK_EQUIPMENT) { &self.perms } else { &[] };
        for x in equipment {
            if let (Tok::Equip(p, t), Some(a)) = (x.tok, x.attached.and_then(|id| self.idx(id))) {
                Self::found_work(work, WORK_EQUIPMENT);
                push_parts(&mut fx, a, p as i16, t as i16, 0, false, false, x.timestamp);
            }
            // (The counters carry the rule: Dwalin's hone counters on any Equipment count.)
            if x.hone > 0 && x.is(T_EQUIPMENT) {
                Self::found_work(work, WORK_EQUIPMENT);
                if let Some(t) = x.attached.and_then(|id| self.idx(id)) {
                    push_parts(&mut fx, t, x.hone, 0, 0, false, false, x.timestamp);
                }
            }
        }
        // "Equipped creature gets +2/+2 and has ward {1}" (Dwarven Mattock, Super Strength).
        let mut wards: Vec<(usize, u8)> = Vec::new();
        let givers: &[Perm] = if Self::has_work(work, WORK_WARD) { &self.perms } else { &[] };
        for x in givers {
            let (Some(r), Some(t)) = (x.card, x.attached.and_then(|id| self.idx(id))) else {
                continue;
            };
            if x.no_abilities {
                continue;
            }
            for a in &self.card(r).abilities {
                if matches!(a.trig, Trig::Static)
                    && (a.text.starts_with("equipped creature")
                        || a.text.starts_with("enchanted creature"))
                {
                    if let Some(n) = a.text.ward() {
                        wards.push((t, n));
                    }
                }
            }
        }
        for (t, n) in wards {
            Self::found_work(work, WORK_WARD);
            self.perms[t].ward = self.perms[t].ward.max(n);
        }
        // Emblems' static abilities ("creatures you control get +2/+2").
        for p in 0..self.players.len() {
            for &(r, k) in &self.players[p].emblems {
                let Some((_, a)) = self.card(r).emblems.get(k as usize) else {
                    continue;
                };
                if !matches!(a.trig, Trig::Static) {
                    continue;
                }
                for e in &a.effects {
                    let (dp, dt, kw) = match e {
                        Effect::Pump {
                            power, toughness, ..
                        } => (*power as i16, *toughness as i16, 0),
                        Effect::Grant { keywords, .. } => (0, 0, keyword_bits(keywords)),
                        _ => continue,
                    };
                    for (i, x) in self.perms.iter().enumerate() {
                        if x.ctrl as usize == p && x.is_creature() {
                            push_parts(&mut fx, i, dp, dt, kw, false, false, 0);
                        }
                    }
                }
            }
        }
        // Applied in layer order (CR 613.1): abilities (6), then power and toughness
        // defined (7a) and changed (7c). Inside a layer, in the order collected (a stable
        // sort); timestamps come with step L2.
        fx.sort_by_key(|e| e.layer);
        for e in &fx {
            let x = &mut self.perms[e.on as usize];
            match e.change {
                // A grant older than the permanent's loss of all abilities is taken away by
                // it (layer 6 in timestamp order, CR 613.7); a newer one stays. Step L2.
                Change::Grant(kw) if e.ts >= x.loss_ts => x.eff_kw |= kw,
                Change::Grant(kw) => x.eff_kw |= kw & NOT_ABILITIES,
                Change::Lock => {
                    x.eff_kw |= CANT_BLOCK;
                    x.locked = true;
                }
                Change::Pt(dp, dt) => {
                    x.p = stat_add(x.p, dp as i32);
                    x.t = stat_add(x.t, dt as i32);
                }
            }
        }
        self.ext.effects = fx;
    }

    /// Rule-changing statics, per controller.
    #[inline]
    fn recalc_rules(&mut self, work: u16) {
        // Rule-changing statics, per controller.
        let mut rules = [0u32; 8];
        let perms: &[Perm] = if Self::has_work(work, WORK_RULES) { &self.perms } else { &[] };
        for x in perms {
            if x.card
                .is_some_and(|r| self.card(r).rules != 0 || self.card(r).back.is_some())
            {
                Self::found_work(work, WORK_RULES);
                let not_yet = if self.ext.later.on { self.rules_to_come(x) } else { 0 };
                rules[x.ctrl as usize % 8] |= self.perm_rules(x) & !not_yet;
            }
        }
        self.rules = rules;
    }

    /// Enduring story, then the wards that depend on it.
    #[inline]
    fn recalc_story(&mut self, work: u16, moved: &mut bool) {
        // Enduring story (Storied): three or more artifacts, legendaries and/or Sagas.
        let storied = if Self::has_work(work, WORK_STORIED) { self.players.len() } else { 0 };
        for p in 0..storied {
            // (Only while the player controls a permanent with storied: without one, three
            // such permanents give no enduring story - ruling 2026-06-29.)
            if !self.players[p].enduring_story
                && self.perms.iter().any(|x| {
                    x.ctrl as usize == p
                        && !x.no_abilities
                        && !x.blank
                        && x.card.is_some_and(|r| self.card(r).storied)
                })
            {
                let n = self
                    .perms
                    .iter()
                    .filter(|x| x.ctrl as usize == p && x.is(T_ARTIFACT | T_LEGENDARY | T_SAGA))
                    .count();
                if n >= 3 {
                    Self::found_work(work, WORK_STORIED);
                    self.players[p].enduring_story = true;
                    *moved = true;
                }
            }
        }
        // "As long as you have an enduring story, artifacts and creatures you control have
        // ward {1}" (Thorin Oakenshield): after the story is known.
        let mut group_wards: Vec<(usize, u8)> = Vec::new();
        let givers: &[Perm] =
            if Self::has_work(work, WORK_GROUP_WARD) { &self.perms } else { &[] };
        for x in givers {
            let Some(r) = x.card else { continue };
            if x.no_abilities || x.blank {
                continue;
            }
            for a in &self.card(r).abilities {
                if !matches!(a.trig, Trig::Static)
                    || !has!(a.text, "artifacts and creatures you control have ward {")
                {
                    continue;
                }
                if a.text.starts_with("as long as you have an enduring story")
                    && !self.players[x.ctrl as usize].enduring_story
                {
                    continue;
                }
                if let Some(n) = a.text.ward() {
                    group_wards.push((x.ctrl as usize, n));
                }
            }
        }
        for (p, n) in group_wards {
            Self::found_work(work, WORK_GROUP_WARD);
            for y in self.perms.iter_mut() {
                if y.ctrl as usize == p && (y.is(T_ARTIFACT) || y.is_creature()) {
                    y.ward = y.ward.max(n);
                }
            }
        }
    }

    /// L0: one `recalc`'s entry in `GameExtra::layer_count` (see `LayerCount`). Reads the
    /// board only.
    fn count_layers(&mut self) {
        // Permanents whose base P/T an Aura sets ("is a 5/5 Construct creature").
        let based: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| !x.no_abilities)
            .filter_map(|x| {
                let (r, a) = (x.card?, x.attached?);
                self.card(r).attached_sets.map(|_| a)
            })
            .collect();
        let mut one = LayerCount {
            calls: 1,
            ..Default::default()
        };
        let mut seen = [false; 5];
        for x in &self.perms {
            let printed = x.card.map(|r| self.card(r));
            let kinds = [
                x.ctrl != x.owner,
                x.animated
                    || x.temp_creature
                    || x.crewed
                    || x.retyped
                    || x.all_types
                    || printed.is_some_and(|c| {
                        c.static_subtype.as_ref().is_some_and(|sub| {
                            !c.subtypes.contains(sub) && x.subtypes.contains(sub)
                        })
                    }),
                x.retyped,
                x.blank || x.no_abilities || x.temp_blank,
                x.temp_base.is_some() || based.contains(&x.id),
            ];
            one.perms += 1;
            if kinds.contains(&true) {
                one.general_perms += 1;
            }
            for k in 0..5 {
                if kinds[k] {
                    one.perms_by_kind[k] += 1;
                    seen[k] = true;
                }
            }
        }
        for k in 0..5 {
            one.calls_by_kind[k] = seen[k] as u64;
        }
        one.general_calls = seen.contains(&true) as u64;
        if let Some(c) = self.ext.layer_count.as_deref_mut() {
            c.add(&one);
        }
    }

    /// Checks a condition for player `p` (and the source permanent, if any).
    /// A mode that ends "... if you control a creature with power 4 or greater" (Sylvan
    /// Scavenging) does something only while that holds.
    pub fn mode_condition_holds(&self, p: usize, text: &str) -> bool {
        match text.find(" if you control ") {
            Some(i) if i > 0 => {
                let c = super::compile::cond_of(&text[i + 1..], true);
                self.cond_holds(&c, p, None)
            }
            _ => true,
        }
    }

    pub fn cond_holds(&self, c: &Cond, p: usize, src: Option<usize>) -> bool {
        let pl = &self.players[p];
        let mine = || self.perms.iter().filter(move |x| x.ctrl as usize == p);
        match c {
            Cond::Always => true,
            Cond::Equipped => src.is_some_and(|s| {
                let id = self.perms[s].id;
                self.perms
                    .iter()
                    .any(|x| x.is(T_EQUIPMENT) && x.attached == Some(id))
            }),
            Cond::Teamwork | Cond::Gift | Cond::CastFromGraveyard | Cond::Kicked => false,
            Cond::Not(inner) => !self.cond_holds(inner, p, src),
            Cond::Storied => pl.enduring_story,
            Cond::AttackedThisTurn => pl.attacked_this_turn,
            Cond::SourceAttacked => src.is_some_and(|s| self.perms[s].attacked_turn),
            Cond::Later(k) => self.later_cond(super::later::cond_words(*k), p, src),
            Cond::CreatureDiedThisTurn => self.died_this_turn > 0,
            Cond::Graveyard(n, creatures) => {
                let k = if *creatures {
                    pl.graveyard
                        .iter()
                        .filter(|&&c| pl.cards[c as usize].is(T_CREATURE))
                        .count()
                } else {
                    pl.graveyard.len()
                };
                k >= *n as usize
            }
            Cond::ControlPower(n) => mine().any(|x| x.is_creature() && x.p >= *n as i16),
            Cond::ControlToughness(n) => mine().any(|x| x.is_creature() && x.t >= *n as i16),
            Cond::ControlLands(n) => mine().filter(|x| x.is(T_LAND)).count() >= *n as usize,
            Cond::Control(what, another) => {
                // "artifact creature or a plan": the alternatives and their words, each word
                // with the subtype it names (singular), read once rather than per permanent.
                let alts: Vec<Vec<(&str, Option<&'static str>)>> = what
                    .split(" or an ")
                    .flat_map(|a| a.split(" or a "))
                    .map(|alt| {
                        alt.split_whitespace()
                            .map(|w| {
                                let w = w.trim();
                                let one = crate::restrict::subtype_word(w)
                                    .map(crate::restrict::subtype_name);
                                (w, one)
                            })
                            .collect()
                    })
                    .collect();
                mine().any(|x| {
                    let other_ok = !*another || src.is_none_or(|s| self.perms[s].id != x.id);
                    let is = |&(w, one): &(&str, Option<&'static str>)| {
                        x.subtypes.iter().any(|s| s == w || one == Some(s.as_str()))
                            || match w {
                                "creature" => x.is_creature(),
                                "artifact" => x.is(T_ARTIFACT),
                                "enchantment" => x.is(T_ENCHANTMENT),
                                "planeswalker" => x.is(T_PLANESWALKER),
                                "legendary" => x.is(T_LEGENDARY),
                                "basic" => x.is(T_BASIC),
                                "equipment" => x.is(T_EQUIPMENT),
                                _ => false,
                            }
                    };
                    // Any alternative with all its words.
                    other_ok && alts.iter().any(|alt| alt.iter().all(is))
                })
            }
            Cond::NoPlaneswalker => !mine().any(|x| x.is(T_PLANESWALKER)),
            Cond::HasPlaneswalker => mine().any(|x| x.is(T_PLANESWALKER)),
            Cond::LifeAtLeast(n) => pl.life >= *n,
            Cond::LifeAboveStart(n) => pl.life >= self.start_life + *n,
            Cond::OpponentLostLife => self
                .players
                .iter()
                .enumerate()
                .any(|(i, o)| i != p && o.lost_life_turn),
            Cond::DrawnThisTurn(n) => pl.drawn_this_turn >= *n,
            Cond::GainedLife => pl.gained_life_turn,
            Cond::MyTurn => self.active == p,
            Cond::NotPrepared => src.is_some_and(|s| !self.perms[s].prepared),
            Cond::NotToken => src.is_none_or(|s| !self.perms[s].is_token()),
            Cond::NoSpellsThisTurn => pl.spells_this_turn == 0,
            Cond::CountersAtLeast(n) => src.is_some_and(|s| self.perms[s].counters >= *n),
            Cond::PowerAtMost(n) => src.is_some_and(|s| self.perms[s].p <= *n),
            Cond::HasShield => src.is_some_and(|s| self.perms[s].shield > 0),
            Cond::Treasures(n) => mine().filter(|x| x.is_treasure()).count() >= *n as usize,
            Cond::ControlCount(n, what) => {
                mine()
                    .filter(|x| match what.as_str() {
                        "creature" => x.is_creature(),
                        "artifact" => x.is(T_ARTIFACT),
                        "enchantment" => x.is(T_ENCHANTMENT),
                        "permanent" => true,
                        w => x.subtypes.iter().any(|s| s == w),
                    })
                    .count()
                    >= *n as usize
            }
            Cond::CountAtLeast(n, what) => {
                self.count_of(p, src.map(|s| self.perms[s].id), what).unwrap_or(0) >= *n as i32
            }
            Cond::TotalPower(n) => {
                mine()
                    .filter(|x| x.is_creature())
                    .map(|x| x.p.max(0) as i32)
                    .sum::<i32>()
                    >= *n as i32
            }
            Cond::PowerAtLeast(n) => src.is_some_and(|s| self.perms[s].p >= *n),
            Cond::CreaturesDied(n) => self.died_this_turn >= *n,
            Cond::OpponentCastSpell => self
                .players
                .iter()
                .enumerate()
                .any(|(i, o)| i != p && o.spells_this_turn > 0),
            Cond::OpponentLostLifeLastTurn => self
                .players
                .iter()
                .enumerate()
                .any(|(i, o)| i != p && o.alive && o.px.noncombat_damaged_last_turn),
            Cond::OpponentLifeExactly(n) => self
                .players
                .iter()
                .enumerate()
                .any(|(i, o)| i != p && o.alive && o.life == *n),
            // Need the event or the payment: checked where the ability resolves.
            Cond::XAtLeast(_)
            | Cond::SubjectBigger
            | Cond::SubjectWasAttacking
            | Cond::SubjectHurtBySource => false,
            Cond::SourceNotCreature => src.is_some_and(|s| !self.perms[s].is_creature()),
            Cond::SourceSubtype(w) => src.is_some_and(|s| self.perms[s].subtypes.contains(w)),
            Cond::JaceLoyalty(n) => {
                mine()
                    .filter(|x| x.is(T_PLANESWALKER) && x.subtypes.iter().any(|s| s == "jace"))
                    .map(|x| x.loyalty)
                    .sum::<i16>()
                    >= *n
            }
            Cond::LoyaltyActivated => pl.loyalty_turn,
            Cond::AnyPermanentColor(m) => self.perms.iter().any(|x| x.colors & m != 0),
            Cond::OtherCountersAtLeast(n) => {
                src.is_some_and(|s| self.perms[s].other_counters >= *n)
            }
            Cond::SourceAttacking => src.is_some_and(|s| self.perms[s].attacking),
            Cond::SourceHitThisTurn => src.is_some_and(|s| self.perms[s].hit_turn != 0),
            Cond::SourceNeverHit => src.is_some_and(|s| !self.perms[s].ever_hit),
            Cond::Scried => pl.scried_turn,
            Cond::AttacksAlone => mine().filter(|x| x.attacking).count() == 1,
            // (Whether or not it is still there, still theirs or still a Hero.)
            Cond::AttackedOrEntered(w) => {
                w == "hero" && pl.px.hero_turn
                    || mine().any(|x| x.subtypes.contains(w) && (x.attacked_turn || x.entered_turn))
            }
            Cond::AttackersAtLeast(n) => mine().filter(|x| x.attacking).count() >= *n as usize,
            // (Whether or not it is still there: a Treasure already spent counts.)
            Cond::TypeEnteredThisTurn(types) => pl.px.entered_types & types != 0,
            Cond::AttackerSubtype(w) => mine().any(|x| x.attacking && x.subtypes.contains(w)),
            Cond::AttackingPower(n) => {
                mine()
                    .filter(|x| x.attacking)
                    .map(|x| x.p.max(0) as i32)
                    .sum::<i32>()
                    >= *n as i32
            }
            Cond::CanBeholdJace => {
                mine().any(|x| x.subtypes.iter().any(|s| s == "jace"))
                    || pl
                        .hand
                        .iter()
                        .any(|&c| pl.cards[c as usize].subtypes.iter().any(|s| s == "jace"))
            }
            Cond::NotMyTurn => self.active != p,
            Cond::OpponentNoncombatDamaged => self
                .players
                .iter()
                .enumerate()
                .any(|(i, o)| i != p && o.px.noncombat_damaged_turn),
            Cond::TreasureSpent => self.ext.treasure_spent,
            // Needs the ability's own count: checked where it resolves.
            Cond::NthResolution(_) => false,
            Cond::LoyaltyCostAtLeast(n) => self.ext.last_loyalty_cost >= *n,
            Cond::GraveyardTypes(n, types) => {
                pl.graveyard
                    .iter()
                    .filter(|&&c| pl.cards[c as usize].is(*types))
                    .count()
                    >= *n as usize
            }
            Cond::ControlOtherPower(n) => mine().any(|x| {
                x.is_creature() && x.p >= *n as i16 && src.is_none_or(|s| self.perms[s].id != x.id)
            }),
            Cond::LastLeftWasYours => self
                .last_left
                .as_ref()
                .is_some_and(|x| x.ctrl as usize == p),
            Cond::CounteredMvAtMost(n) => self.ext.countered_mv.is_some_and(|m| m <= *n),
            Cond::CounteredThisTurn => src.is_some_and(|s| self.perms[s].countered_turn),
            Cond::HadOtherCounters => src.is_some_and(|s| self.perms[s].other_counters > 0),
            Cond::WasCast => src.is_some_and(|s| self.ext.last_cast_perm == Some(self.perms[s].id)),
            Cond::TargetIs(what) => {
                let (other, sub) = match what.strip_prefix("another ") {
                    Some(s) => (true, s),
                    None => (false, what.as_str()),
                };
                self.last_targets
                    .first()
                    .and_then(|&id| self.idx(id))
                    .is_some_and(|i| {
                        let x = &self.perms[i];
                        x.subtypes.iter().any(|s| s == sub)
                            && !(other && src.is_some_and(|s| self.perms[s].id == x.id))
                    })
            }
            // (The player at the table may aim such a spell at one of their own, or at another
            // creature for its full cost; the bots do neither.)
            Cond::TappedCreatureToTarget => self.discount_aim(p, |x| x.is_creature() && x.tapped),
            Cond::AttackingCreatureToTarget(nontoken) => {
                self.discount_aim(p, |x| x.attacking && !(*nontoken && x.is_token()))
            }
            Cond::GainedLifeAtLeast(n) => pl.life_gained_turn >= *n,
            Cond::CastNoncreatureThisTurn => pl.noncreature_spells_turn > 0,
            // (`Perm::powered` marks a harnessed Infinity Stone.)
            Cond::Harnessed => src.is_some_and(|s| self.perms[s].powered),
            // Can't be checked: decided once per check, deterministically from the round.
            Cond::Chance(f) => {
                ((self.round as usize * 7 + p * 3 + src.unwrap_or(0)) % 100) as f32 / 100.0 < *f
            }
        }
    }

    /// Is there a creature `fits` finds for `p` to aim a spell at that costs less for it?
    fn discount_aim(&self, p: usize, fits: impl Fn(&Perm) -> bool) -> bool {
        let person = self.is_human(p);
        if person && self.ext.full_price {
            return false;
        }
        self.perms.iter().any(|x| {
            fits(x)
                && if x.ctrl as usize == p {
                    person && !x.has(SHROUD)
                } else {
                    !x.has(SHROUD | HEXPROOF)
                }
        })
    }

    // ------------------------------------------------------------ mana

    /// Untapped mana sources: (perm index, colours, amount, sacrificed when used).
    pub fn sources(&self, p: usize) -> Vec<(usize, u8, u8, bool)> {
        self.with_sources(p, |raw| self.sources_for(raw, p))
    }

    /// Rok-Tahk's 'Creatures you control have "{T}: Add {G}{G}"'.
    fn creatures_tap_for_green(&self, p: usize) -> bool {
        self.statics(p, None, "creatures you control have \"{t}: add {g}{g}.\"") > 0
    }

    /// Whether making mana with permanent `i` sacrifices it: a Treasure, unless it is a creature
    /// tapped for Rok-Tahk's {G}{G} (which `sources` offers in place of its own ability).
    pub(super) fn sacrificed_for_mana(&self, i: usize) -> bool {
        let x = &self.perms[i];
        x.tok == Tok::Lotus
            || x.is_treasure()
                && !(x.is_creature() && self.creatures_tap_for_green(x.ctrl as usize))
    }

    /// `f` of player `p`'s sources before asking what is being paid for: the remembered ones
    /// while `SourcesMemo` is on.
    fn with_sources<T>(&self, p: usize, f: impl FnOnce(&[RawSource]) -> T) -> T {
        let memo = &self.ext.sources_memo;
        if !memo.on.get() {
            return f(&self.sources_raw(p));
        }
        let at = memo.raw.borrow().iter().position(|r| r.0 == p);
        let at = at.unwrap_or_else(|| {
            let now = self.sources_raw(p);
            let mut raw = memo.raw.borrow_mut();
            raw.push((p, now));
            raw.len() - 1
        });
        let raw = memo.raw.borrow();
        #[cfg(any(test, feature = "verify-facts", feature = "verify-recalc"))]
        assert_eq!(raw[at].1, self.sources_raw(p), "remembered sources went stale");
        f(&raw[at].1)
    }

    /// What `f` says of the permanents at `a` and `b` (at most 7 bits), asked once while
    /// `SourcesMemo` is on. All callers must ask the same question.
    pub(super) fn duel_memo(&self, a: usize, b: usize, f: impl Fn() -> u8) -> u8 {
        let memo = &self.ext.sources_memo;
        if !memo.on.get() {
            return f();
        }
        let n = self.perms.len();
        let mut duels = memo.duels.borrow_mut();
        if duels.is_empty() {
            duels.resize(n * n, u8::MAX);
        }
        let held = &mut duels[a * n + b];
        if *held == u8::MAX {
            *held = f();
        }
        #[cfg(any(test, feature = "verify-facts", feature = "verify-recalc"))]
        assert_eq!(*held, f(), "a remembered duel went stale");
        *held
    }

    /// `sources` for what is being paid for now (`GameExtra::paying`), from `sources_raw`.
    fn sources_for(&self, raw: &[RawSource], p: usize) -> Sources {
        let barred = |s: &RawSource| {
            s.limit.is_some_and(|(r, _)| {
                !self.card(r).spend_only.as_ref().is_none_or(|so| self.spend_ok(so, p))
            })
        };
        if !raw.iter().any(|s| s.limit.is_some_and(|l| l.1.is_some()) && barred(s)) {
            // (Leaving some out keeps the order.)
            let mut out = Vec::with_capacity(raw.len());
            out.extend(raw.iter().filter(|s| !barred(s)).filter_map(|s| s.makes));
            #[cfg(any(test, feature = "verify-facts"))]
            assert_eq!(out, self.sources_sorted(raw, barred), "sources kept out of order");
            return out;
        }
        self.sources_sorted(raw, barred)
    }

    /// `sources_for`, put in order from the start.
    fn sources_sorted(&self, raw: &[RawSource], barred: impl Fn(&RawSource) -> bool) -> Sources {
        let mut out: Vec<(u16, u16, Source)> = raw
            .iter()
            .filter_map(|s| match s.limit {
                Some((_, rest)) if barred(s) => rest.map(|m| (self.source_key(&m), s.at, m)),
                _ => s.makes.map(|m| (s.key, s.at, m)),
            })
            .collect();
        out.sort_unstable_by_key(|s| (s.0, s.1));
        out.into_iter().map(|s| s.2).collect()
    }

    /// Cheapest-to-lose first: single-colour lands before rainbow sources, Treasures last.
    /// (A land token that is a creature could attack or block: after the other lands.)
    fn source_key(&self, s: &Source) -> u16 {
        let body = self.perms[s.0].card.is_none() && self.perms[s.0].is(T_LAND);
        (s.3 as u16) << 15 | (body as u16) << 14 | (s.1.count_ones() as u16) << 8 | s.2 as u16
    }

    /// Player `p`'s untapped mana sources, in the order they are spent in.
    fn sources_raw(&self, p: usize) -> Vec<RawSource> {
        let mut found: Vec<RawSource> = Vec::new();
        let mut add = |makes: Option<Source>, limit| {
            let key = makes.map_or(0, |m| self.source_key(&m));
            let at = found.len() as u16;
            found.push(RawSource { key, at, makes, limit });
        };
        // 'Enchanted land has "{T}: Add two mana of any one color."' (New Horizons): the
        // lands under such an Aura, and how much they make.
        let land_mana: Vec<(u32, u8)> = self
            .perms
            .iter()
            .filter(|y| y.attached.is_some() && y.is(T_AURA) && !y.no_abilities)
            .filter_map(|y| {
                let n = self.card(y.card?).attached_land_mana;
                (n > 0).then_some((y.attached?, n))
            })
            .collect();
        // Quark: "you can't sacrifice Treasure tokens".
        let gives_green = self.creatures_tap_for_green(p);
        let keeps_treasures = self.statics(p, None, "you can't sacrifice treasure tokens") > 0;
        for (i, x) in self.perms.iter().enumerate() {
            if x.ctrl as usize != p {
                continue;
            }
            // Ramos: removing counters needs no tap, once each turn.
            if let Some((need, colors, amount)) = x.card.and_then(|r| self.card(r).counter_mana) {
                if x.counters >= need && x.fired & COUNTER_MANA_USED == 0 {
                    add(Some((i, colors, amount, false)), None);
                }
            }
            if x.tapped {
                continue;
            }
            // A creature's {T} abilities need it under your control since your most recent
            // turn began, or haste - a land creature (Dryad Arbor, an animated manland that
            // just came under your control) too (CR 302.6).
            if x.is_creature() && x.sick && !x.has(HASTE) {
                continue;
            }
            if gives_green && x.is_creature() && !x.no_abilities {
                // (Its own mana ability is worth keeping only if it makes more.)
                add(Some((i, 0b10000, 2, false)), None);
                continue;
            }
            match x.tok {
                // (One that lost its abilities is still a Treasure, but makes no mana.)
                Tok::Treasure | Tok::Creature
                    if x.is_treasure() && !x.no_abilities && !x.blank =>
                {
                    if keeps_treasures {
                        continue;
                    }
                    add(Some((i, 0b11111, 1, true)), None);
                    continue;
                }
                Tok::Heartwood => {
                    add(Some((i, 0b11000, 1, false)), None);
                    continue;
                }
                Tok::Lotus => {
                    add(Some((i, 0b11111, 3, true)), None);
                    continue;
                }
                Tok::NewPlanet if !x.no_abilities => {
                    add(Some((i, 0b11111, 1, false)), None);
                    continue;
                }
                _ => {}
            }
            if let Some(&(_, n)) = land_mana.iter().find(|m| m.0 == x.id && x.is(T_LAND)) {
                add(Some((i, 0b11111, n, false)), None);
                continue;
            }
            // A token with basic land types has their mana abilities (CR 305.6: Verdant Kraken's
            // Forest Tentacles).
            if x.card.is_none() && x.is(T_LAND) && !x.no_abilities {
                let colors = ["plains", "island", "swamp", "mountain", "forest"]
                    .iter()
                    .enumerate()
                    .filter(|(_, w)| x.subtypes.iter().any(|s| s == *w))
                    .fold(0, |a, (k, _)| a | 1 << k);
                if colors != 0 {
                    add(Some((i, colors, 1 + self.mbc_more_mana(p, x), false)), None);
                }
                continue;
            }
            let Some(r) = x.card else { continue };
            // (Emrakul's "{T}: Add {C}{C}" on this land.)
            if x.cc_until_cast.is_some() && x.is(T_LAND) {
                add(Some((i, COLORLESS, 2, false)), None);
                continue;
            }
            if let Some(makes) = self.amulet(x) {
                if makes != 0 {
                    add(Some((i, makes, 1, false)), None);
                }
                continue;
            }
            let c = self.card(r);
            // Thranduil, the Elvenking: a mana ability of an Elf card in the graveyard (the
            // one making the most; each is "{T}: Add ...", and it taps once).
            let r = self.borrowed_mana(x, c).unwrap_or(r);
            let c = self.card(r);
            let land = x.is(T_LAND);
            // 'Lands you control have "{T}: Add one mana of any color."' (Chromatic
            // Lantern): every land is a source of any colour.
            let rainbow = land && self.rules[p % 8] & R_LANDS_ANY_COLOR != 0;
            // A land without a mana ability (Evolving Wilds) isn't a source.
            let land = land && (c.produces != 0 || c.mana_ability);
            if rainbow && !land {
                add(Some((i, 0b11111, 1, false)), None);
                continue;
            }
            if let Some(a) = c.lotus.filter(|_| !x.no_abilities).map(|k| &c.abilities[k as usize]) {
                if self.cond_holds(&a.cond, p, Some(i)) {
                    add(Some((i, 0b11111, 3, true)), None);
                }
                continue;
            }
            if land || c.mana_ability {
                let amount = match &c.mana_count {
                    // ("Each different power among creatures you control" is a count: Loot,
                    // the Nexus.)
                    Some(what) if what.contains("power") && !what.contains("different power") => {
                        x.p.clamp(0, 10) as u8
                    }
                    Some(what) => self
                        .count_of(p, Some(x.id), what)
                        .map_or(c.mana_amount, |k| k.clamp(0, 10) as u8),
                    None => c.mana_amount,
                };
                let mut colors = if c.produces == 0 && land {
                    0
                } else {
                    c.produces
                };
                // "Add one mana of the chosen color" (Uncharted Haven, Heraldic Banner): the
                // colour chosen as it entered.
                if c.chooses_color && x.chosen_color != 0 {
                    colors = colors & !0b11111 | x.chosen_color;
                }
                // Command Tower: the commanders' colours only (none for a colourless
                // commander - CR 903.4f).
                if c.mana_identity {
                    colors = self.players[p].px.identity;
                    if colors == 0 {
                        continue;
                    }
                }
                // Fellwar Stone: the colours the opponents' lands make (their own such lands
                // aside, CR 106.7).
                if c.mana_opp_lands {
                    colors = self
                        .perms
                        .iter()
                        .filter(|y| y.ctrl as usize != p && y.is(T_LAND))
                        .filter_map(|y| y.card.map(|r| self.card(r)))
                        .filter(|l| !l.mana_opp_lands)
                        .fold(0, |a, l| a | (l.produces | l.cond_produces) & 0b11111);
                    if colors == 0 {
                        continue;
                    }
                }
                // "Activate only if this land entered this turn or if you control a basic
                // land" (Gleaming Bastion).
                if c.cond_produces != 0
                    && (x.entered_turn
                        || self
                            .perms
                            .iter()
                            .any(|y| y.ctrl as usize == p && y.is(T_BASIC) && y.is(T_LAND)))
                {
                    colors |= c.cond_produces;
                }
                // "Until end of turn, whenever you tap a Mountain for mana, add an additional
                // {R}" (Molten Tide).
                let more = land
                    && self.players[p].px.mountain_bonus != 0
                    && self.players[p].px.mountain_bonus == self.ext.turn_no
                    && x.subtypes.iter().any(|s| s == "mountain");
                let extra = self.mbc_more_mana(p, x);
                let makes = |colors: u8, amount: u8| -> Option<Source> {
                    let amount = if amount > 0 { amount + more as u8 + extra } else { more as u8 };
                    let any = if rainbow && amount <= 1 { 0b11111 } else { 0 };
                    (amount > 0).then_some((i, colors | any, amount, false))
                };
                // Restricted mana ("spend this mana only to cast a Hero spell"): for anything
                // else only its plain {C} counts.
                let limit = c.spend_only.is_some().then(|| {
                    (r, (c.free_mask != 0).then(|| makes(c.free_mask, 1)).flatten())
                });
                add(makes(colors, amount), limit);
            }
        }
        found.sort_unstable_by_key(|s| (s.key, s.at));
        found
    }

    /// May the land search under way find this card (`fetch_land`)?
    pub(crate) fn fetchable(&self, c: &SimCard, basic_only: bool) -> bool {
        c.is(T_LAND)
            && (!basic_only || c.is(T_BASIC) || self.ext.fetch_also.is_some_and(|w| c.has_subtype(w)))
            && self.ext.fetch_type.is_none_or(|w| c.has_subtype(w))
    }

    pub fn mana_available(&self, p: usize) -> u32 {
        let outer = self.ext.paying.replace(Purpose::Any);
        // (`Purpose::Any`: nothing is restricted.)
        let n = self.with_sources(p, |raw| {
            raw.iter().filter_map(|s| s.makes).map(|m| m.2 as u32).sum::<u32>()
        });
        self.ext.paying.set(outer);
        n + self.players[p].pool as u32 + self.pool_units(p).len() as u32
    }

    /// `sources`, plus the mana in a person's pool (the Play tab: `human::POOL_SRC`).
    fn pay_sources(&self, p: usize) -> Vec<(usize, u8, u8, bool)> {
        let mut s = self.sources(p);
        if self.human.is_some() {
            s.extend(self.pool_units(p));
        }
        s
    }

    /// A payment plan from exactly these sources (the Play tab's "auto-tap" for what the
    /// pool doesn't pay).
    pub(crate) fn plan_from_sources(
        &self,
        p: usize,
        cost: &Mana,
        srcs: &[(usize, u8, u8, bool)],
    ) -> Option<(Vec<usize>, u8, u32)> {
        self.plan_payment_from(p, cost, srcs)
    }

    /// May player `p` play the card in slot `k` of their cards playable from exile now ("if
    /// you control a Wizard")?
    pub fn playable_ok(&self, p: usize, k: usize) -> bool {
        match self.players[p].playable.get(k) {
            Some(x) => {
                x.needs_type.is_none_or(|t| {
                    CHANGELING_TYPES.get(t as usize).is_some_and(|t| {
                        self.perms
                            .iter()
                            .any(|y| y.ctrl as usize == p && y.subtypes.iter().any(|s| s == t))
                    })
                }) && x.needs_src.is_none_or(|id| {
                    self.players[p].graveyard.len() >= 7
                        && self.idx(id).is_some_and(|i| {
                            let y = &self.perms[i];
                            y.ctrl as usize == p && !y.blank && !y.no_abilities
                        })
                })
            }
            None => false,
        }
    }

    /// May restricted mana pay for what's being paid for now (`GameExtra::paying`)?
    fn spend_ok<'s>(&'s self, so: &'s SpendOnly, p: usize) -> bool {
        let chosen = |sub: &'s Option<String>| -> Option<&'s str> {
            match sub.as_deref() {
                Some("chosen") => Some(self.players[p].deck_type().as_deref().unwrap_or("chosen")),
                s => s,
            }
        };
        match self.ext.paying.get() {
            Purpose::Any => true,
            Purpose::Other => false,
            Purpose::Spell { card, from_hand } => {
                let c = self.card(card);
                so.spell_types != 0
                    && (so.spell_types == ANY_TYPE || c.is(so.spell_types))
                    && !c.is(so.spell_not)
                    && chosen(&so.spell_sub).is_none_or(|s| c.has_subtype(s))
                    && !(so.not_from_hand && from_hand)
            }
            Purpose::Ability { src } => self.idx(src).is_some_and(|i| {
                let x = &self.perms[i];
                so.ability_types != 0
                    && (so.ability_types == ANY_TYPE
                        || x.is(so.ability_types)
                        || so.ability_types & T_CREATURE != 0 && x.is_creature())
                    && chosen(&so.ability_sub).is_none_or(|s| x.subtypes.iter().any(|t| t == s))
            }),
        }
    }

    /// The creature type a player names "as ~ enters, choose a creature type": the one most
    /// of their deck's creatures share.
    pub fn most_common_type(&self, p: usize) -> Option<String> {
        let pl = &self.players[p];
        let cards = pl
            .library
            .iter()
            .chain(pl.hand.iter())
            .chain(pl.command.iter().map(|(c, _)| c));
        most_common_type(pl.cards, cards)
    }

    /// `can_pay` for a purpose (restricted mana counts only for what it may pay for).
    pub fn can_pay_for(&self, p: usize, cost: &Mana, why: Purpose) -> bool {
        let outer = self.ext.paying.replace(why);
        let ok = self.can_pay(p, cost);
        self.ext.paying.set(outer);
        ok
    }

    /// `pay` for a purpose.
    pub fn pay_for(&mut self, p: usize, cost: &Mana, why: Purpose) -> bool {
        let outer = self.ext.paying.replace(why);
        let ok = self.pay(p, cost);
        self.ext.paying.set(outer);
        ok
    }

    /// Plans paying `cost` from player `p`'s sources; returns the sources to use.
    /// The third value is the mana the plan makes beyond what it spends on a filter's own
    /// activation cost, so `pay` floats only real leftovers.
    fn plan_payment(&self, p: usize, cost: &Mana) -> Option<(Vec<usize>, u8, u32)> {
        let memo = &self.ext.sources_memo;
        if memo.on.get() && self.human.is_none() {
            let known = memo.plain.borrow().iter().position(|s| s.0 == p);
            let at = known.or_else(|| {
                let plain = self.with_sources(p, |raw| {
                    raw.iter().all(|s| s.limit.is_none()).then(|| self.sources_for(raw, p))
                })?;
                let mut all = memo.plain.borrow_mut();
                all.push((p, plain));
                Some(all.len() - 1)
            });
            if let Some(k) = at {
                let plain = memo.plain.borrow();
                #[cfg(any(test, feature = "verify-facts"))]
                assert_eq!(plain[k].1, self.pay_sources(p), "remembered sources differ");
                return self.plan_payment_from(p, cost, &plain[k].1);
            }
        }
        self.plan_payment_from(p, cost, &self.pay_sources(p))
    }

    /// `plan_payment` from these sources (some set aside).
    pub(super) fn plan_payment_from(
        &self,
        p: usize,
        cost: &Mana,
        srcs: &[(usize, u8, u8, bool)],
    ) -> Option<(Vec<usize>, u8, u32)> {
        let plain = self.plan_from(p, cost, srcs, None);
        if plain.is_some() {
            return plain;
        }
        // Filters ("{1}, {T}: Add one mana of any color"; Baxter Building's "{4}, {T}: Add
        // four mana in any combination of colors"): the filter makes its mana of any colour
        // in place of its plain {C}, and its own cost is paid by the OTHER sources (or the
        // pool) first. A filter never makes more mana than it costs; it only fixes colours.
        for (k, s) in srcs.iter().enumerate() {
            let Some((fee, made)) = self.filter_of(s.0) else {
                continue;
            };
            let mut alt = srcs.to_vec();
            alt[k] = (s.0, 0b11111, made, false);
            if let Some(plan) = self.plan_from(p, cost, &alt, Some((k, fee))) {
                return Some(plan);
            }
        }
        None
    }

    /// A filter mana ability of permanent `i`: (mana it costs, mana of any colour it makes).
    pub(crate) fn filter_of(&self, i: usize) -> Option<(u32, u8)> {
        let x = self.perms.get(i)?;
        if x.tapped || x.no_abilities {
            return None;
        }
        self.abilities_of(x).iter().find_map(|a| match &a.trig {
            Trig::Activated {
                mana,
                tap: true,
                sac_self: false,
                sac_other: false,
                discard: false,
                ..
            } if *mana > 0
                && (has!(a.text, "mana of any color")
                    || has!(a.text, "add x mana of any one color, where x is")
                    || has!(a.text, "any combination of colors")) =>
            {
                a.effects.iter().find_map(|e| match e {
                    // (Starfleet Academy: as many as it counts now, maybe none.)
                    crate::abilities::Effect::AddMana(n) if n.x => {
                        let what = a
                            .text
                            .split("where x is the number of ")
                            .nth(1)?
                            .trim_end_matches('.');
                        let made = self.count_of(x.ctrl as usize, Some(x.id), what)?;
                        Some((*mana as u32, made.clamp(0, 100) as u8)).filter(|m| m.1 > 0)
                    }
                    crate::abilities::Effect::AddMana(n) => {
                        Some((*mana as u32, n.n.clamp(1, 10) as u8))
                    }
                    _ => None,
                })
            }
            _ => None,
        })
    }

    /// Is the mana of permanent `i`'s filter all of one colour (Starfleet Academy)?
    pub(crate) fn one_color_filter(&self, i: usize) -> bool {
        self.perms.get(i).is_some_and(|x| {
            self.abilities_of(x).iter().any(|a| {
                matches!(a.trig, Trig::Activated { mana, tap: true, .. } if mana > 0)
                    && has!(a.text, "add x mana of any one color, where x is")
            })
        })
    }

    /// `plan_payment` from these sources. `filter` is (index in `srcs`, activation cost) of a
    /// filter whose mana is used in place of its plain mana: it pays coloured pips (several,
    /// for Baxter Building's "any combination of colors") and the cost's own generic, but its
    /// activation cost is paid by the pool and the other sources.
    fn plan_from(
        &self,
        p: usize,
        cost: &Mana,
        srcs: &[(usize, u8, u8, bool)],
        filter: Option<(usize, u32)>,
    ) -> Option<(Vec<usize>, u8, u32)> {
        // Not enough mana in all: no assignment can pay (each source pays at most its own
        // mana, the pool only generic). Checked first because the AI asks about many
        // spells it can't afford, each with every filter tried in turn.
        let supply = srcs.iter().map(|s| s.2 as u32).sum::<u32>() + self.players[p].pool as u32;
        if supply < cost.total() + filter.map_or(0, |(_, fee)| fee) {
            return None;
        }
        // (Short lists on the stack: this runs about two thousand times a game.)
        let mut used: Short<bool> = smallvec::smallvec![false; srcs.len()];
        // Sources kept for last when only generic mana is left to pay.
        let is_multi = |s: &(usize, u8, u8, bool)| {
            self.perms.get(s.0).is_some_and(|x| {
                x.card.is_some_and(|r| self.card(r).counter_mana.is_some())
                    || s.2 > 1 && s.1 & 0b11111 == 0b11111 && x.is(T_LAND)
            })
        };
        // How the mana of a source that makes several may be spent on coloured symbols.
        let kind = |i: usize| -> Makes {
            let s = &srcs[i];
            if filter.is_some_and(|(f, _)| f == i) {
                if self.one_color_filter(s.0) {
                    Makes::One
                } else {
                    Makes::Any
                }
            } else if s.2 >= 5
                && self.perms.get(s.0).and_then(|x| x.card).is_some_and(|r| self.card(r).counter_mana.is_some())
            {
                Makes::Each(s.2 / 5)
            } else {
                Makes::One
            }
        };
        // What each source has paid so far, by symbol (W, U, B, R, G, {C}).
        let mut gave: Short<[u8; 6]> = smallvec::smallvec![[0; 6]; srcs.len()];
        let sum = |g: &[u8; 6]| g.iter().sum::<u8>();
        let can_give = |i: usize, g: &[u8; 6], c: usize| {
            let s = &srcs[i];
            s.1 & (1 << c) != 0
                && match kind(i) {
                    Makes::Any => sum(g) < s.2,
                    Makes::Each(n) => g[c] < n,
                    Makes::One => g[c] < s.2 && sum(g) == g[c],
                }
        };
        // A filter pays all the symbols it can: its activation costs the same either way, and
        // the other sources have that to pay.
        if let Some((f, _)) = filter {
            used[f] = true;
        }
        let mut pips = cost.pips;
        // Most constrained colour first.
        let mut order: Short<usize> = (0..5).filter(|&c| pips[c] > 0).collect();
        order.sort_by_key(|&c| srcs.iter().filter(|s| s.1 & (1 << c) != 0).count());
        // Colours the rest of the turn's plan needs (`GameExtra::reserve`): a pip is paid
        // from a source that can't make them when there's a choice.
        let reserve = self.ext.reserve.get();
        let mut greedy_ok = true;
        'greedy: for c in order {
            while pips[c] > 0 {
                // (What a source in use has left comes first: it would only float.)
                let pick = srcs
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| can_give(*i, &gave[*i], c))
                    .min_by_key(|(i, s)| {
                        (!used[*i], s.3, s.1 & reserve & !(1 << c) != 0, s.1.count_ones())
                    })
                    .map(|(i, _)| i);
                let Some(i) = pick else {
                    greedy_ok = false;
                    break 'greedy;
                };
                used[i] = true;
                pips[c] -= 1;
                gave[i][c] += 1;
            }
        }
        // {C}: only colourless sources; hybrid: either colour.
        let wanted: Short<u8> = std::iter::repeat_n(COLORLESS, cost.colorless as usize)
            .chain(cost.hybrid.iter().copied().filter(|&h| h != 0))
            .collect();
        if greedy_ok {
            for &mask in &wanted {
                let symbol = |i: usize| {
                    (0..6).find(|&c| mask & (1 << c) != 0 && can_give(i, &gave[i], c))
                };
                let pick = srcs
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| symbol(i).map(|c| (i, c, s)))
                    .min_by_key(|(i, _, s)| (!used[*i], s.3, s.1.count_ones()))
                    .map(|(i, c, _)| (i, c));
                let Some((i, c)) = pick else {
                    greedy_ok = false;
                    break;
                };
                used[i] = true;
                gave[i][c] += 1;
            }
        }
        let mut paid: Short<u32> = gave.iter().map(|g| sum(g) as u32).collect();
        // The greedy pass spent a source another symbol needed (Gleaming Bastion's {U} for
        // {C}{U}{G} when it is the only {C}): assign every symbol at once (a matching).
        if !greedy_ok {
            let units: Vec<u8> = (0..5)
                .flat_map(|c| std::iter::repeat_n(1u8 << c, cost.pips[c] as usize))
                .chain(wanted.iter().copied())
                .collect();
            paid = match_kinds(&units, srcs, &kind, reserve)?.into_iter().collect();
            used = paid.iter().map(|&n| n > 0).collect();
        }
        let fee = match filter {
            // A filter that pays no pip only costs mana: the plain plan already failed.
            Some((f, _)) if paid[f] == 0 => return None,
            Some((_, fee)) => fee,
            None => 0,
        };
        // What's left of a source already in use pays generic - a filter's only
        // the spell's own generic, never its own activation cost.
        let left = |i: usize| srcs[i].2 as u32 - paid[i];
        let filter_left = filter.map_or(0, |(f, _)| left(f).min(cost.generic as u32));
        let extra_generic = (0..srcs.len())
            .filter(|&i| used[i] && filter.is_none_or(|(f, _)| f != i))
            .map(left)
            .sum::<u32>();
        let mut need = (cost.generic as u32 + fee).saturating_sub(extra_generic + filter_left);
        let mut pool = self.players[p].pool;
        while need > 0 && pool > 0 {
            pool -= 1;
            need -= 1;
        }
        // Best fit: sources that make no more than what's still needed (keeping the colours
        // the rest of the turn's plan needs, `GameExtra::reserve`), then the smallest one
        // that covers the rest - a big source isn't burnt on a small cost.
        // (The order as one number each: what counts most in the highest bits, then the place
        // in the list. Nothing left to pay: no order needed.)
        let mut order: Short<u32> = smallvec::SmallVec::new();
        if need > 0 {
            order.extend((0..srcs.len()).filter(|&i| !used[i]).map(|i| {
                spend_order(&srcs[i], reserve, is_multi(&srcs[i])) | i as u32
            }));
            order.sort_unstable();
        }
        let cands: Short<usize> = order.iter().map(|&k| (k & 0xffff) as usize).collect();
        for &i in &cands {
            if need == 0 {
                break;
            }
            if srcs[i].2 as u32 <= need {
                used[i] = true;
                need -= srcs[i].2 as u32;
            }
        }
        while need > 0 {
            let rest = cands.iter().copied().filter(|&i| !used[i]);
            let pick = rest
                .clone()
                .filter(|&i| srcs[i].2 as u32 >= need)
                .min_by_key(|&i| (srcs[i].3, srcs[i].2))
                .or_else(|| rest.max_by_key(|&i| srcs[i].2));
            let Some(i) = pick else { break };
            used[i] = true;
            need = need.saturating_sub(srcs[i].2 as u32);
        }
        if need > 0 {
            return None;
        }
        Some((
            srcs.iter()
                .enumerate()
                .filter(|(i, _)| used[*i])
                .map(|(_, s)| s.0)
                .collect(),
            self.players[p].pool - pool,
            srcs.iter()
                .enumerate()
                .filter(|(i, _)| used[*i])
                .map(|(_, s)| s.2 as u32)
                .sum::<u32>()
                .saturating_sub(fee),
        ))
    }

    pub fn can_pay(&self, p: usize, cost: &Mana) -> bool {
        self.plan_payment(p, cost).is_some()
    }

    /// `plan_payment`, keeping the rest of the turn's plan payable (`GameExtra::follow`):
    /// when the plain plan would spend sources the rest needs (the {C}, {U} and {G} of
    /// Thanos's power-up after he is cast), the rest's coloured symbols are set aside first
    /// and the cost is paid from the other sources.
    fn plan_payment_keeping(&self, p: usize, cost: &Mana) -> Option<(Vec<usize>, u8, u32)> {
        let plain = self.plan_payment(p, cost)?;
        let follow = self.ext.follow.get();
        if follow.total() == 0 {
            return Some(plain);
        }
        let srcs = self.pay_sources(p);
        let without = |used: &[usize]| -> Vec<(usize, u8, u8, bool)> {
            srcs.iter()
                .copied()
                .filter(|s| !used.contains(&s.0))
                .collect()
        };
        // (Mana floating in the pool is left out: it empties between steps.)
        let rest_ok = |plan: &(Vec<usize>, u8, u32)| -> bool {
            self.plan_payment_from(p, &follow, &without(&plan.0))
                .is_some()
        };
        if rest_ok(&plain) {
            return Some(plain);
        }
        let symbols = Mana {
            generic: 0,
            ..follow
        };
        let alt = self
            .plan_from(p, &symbols, &srcs, None)
            .and_then(|kept| self.plan_payment_from(p, cost, &without(&kept.0)))
            .filter(|alt| rest_ok(alt));
        Some(alt.unwrap_or(plain))
    }

    /// Pays a cost (taps sources, sacrifices Treasures). False if it can't be paid.
    pub fn pay(&mut self, p: usize, cost: &Mana) -> bool {
        // A person's seat (the Play tab) pays from the mana they tapped.
        if self.human.is_some() && self.is_human(p) {
            return self.human_pay(p, cost);
        }
        self.pay_planned(p, cost)
    }

    /// `pay` by the payment planner.
    pub(crate) fn pay_planned(&mut self, p: usize, cost: &Mana) -> bool {
        let Some((idxs, from_pool, made)) = self.plan_payment_keeping(p, cost) else {
            return false;
        };
        let idxs: Vec<usize> = if self.human.is_some() {
            self.spend_pool_units(p, &idxs);
            idxs.into_iter()
                .filter(|&i| i < super::human::POOL_SRC)
                .collect()
        } else {
            idxs
        };
        if self.stats.is_some() {
            if let Some(t) = self.turn_stat(p) {
                t.mana_spent += cost.total();
            }
        }
        self.players[p].pool -= from_pool;
        // Mana made beyond the cost (a multi-mana source) floats in the pool.
        let surplus = (made + from_pool as u32).saturating_sub(cost.total());
        self.players[p].pool = self.players[p].pool.saturating_add(surplus.min(255) as u8);
        let mut sac = Vec::new();
        for i in idxs {
            self.named_source(p, self.perms[i].card, self.perms[i].transformed);
            if self.spent_for_mana(i).is_some() {
                sac.push(self.perms[i].id);
            } else if let Some((need, ..)) = self.perms[i]
                .card
                .and_then(|r| self.card(r).counter_mana)
                .filter(|_| self.perms[i].fired & COUNTER_MANA_USED == 0)
                .filter(|(need, ..)| self.perms[i].counters >= *need)
            {
                self.perms[i].counters = stat_add(self.perms[i].counters, -(need as i32));
                self.perms[i].fired |= COUNTER_MANA_USED;
            } else {
                self.perms[i].tapped = true;
                self.mbc_tapped_for_mana(i);
                if self.perms[i].is_creature() {
                    let id = self.perms[i].id;
                    self.became_tapped(id);
                    // A creature's mana ability is an activated ability too ("whenever you
                    // activate an ability of a creature": Elrond, Moon-Reader).
                    self.emit(Ev::AbilityActivated, p, Some(id));
                }
            }
        }
        for id in sac {
            if let Some(i) = self.idx(id) {
                let to = self.spent_for_mana(i).unwrap_or(Zone::Graveyard);
                self.leave_why = super::audit::LeaveWhy::ManaCost;
                self.leave(i, to, to == Zone::Graveyard);
            }
        }
        true
    }

    // ------------------------------------------------------------ zones

    /// "If you would draw a card except the first one you draw in each of your draw steps,
    /// draw two cards instead" (Bard, King of Dale): how many times such replacements apply
    /// to each of `p`'s draws (once each, so two of them make four).
    pub fn draw_doublers(&self, p: usize) -> u32 {
        self.perms
            .iter()
            .filter(|x| {
                x.ctrl as usize == p
                    && self.abilities_of(x).iter().any(|a| {
                        matches!(a.trig, Trig::Static)
                            && has!(a.text, "if you would draw a card except the first one")
                            && has!(a.text, "draw two cards instead")
                    })
            })
            .count()
            .min(4) as u32
    }

    pub fn draw(&mut self, p: usize, n: u32) {
        let twice = self.draw_doublers(p);
        // "If you would draw a card, draw two cards instead" (Mr. Spock): the first of the
        // draw step too.
        let always = self.statics(p, None, "if you would draw a card, draw two cards instead").min(6);
        let mut total = 0;
        for _ in 0..n {
            total += if std::mem::take(&mut self.ext.draw_step_first) {
                1
            } else {
                1 << twice
            } << always;
        }
        for _ in 0..total {
            match self.players[p].library.pop() {
                Some(c) => {
                    self.players[p].hand.push(c);
                    self.players[p].drawn_this_turn = self.players[p].drawn_this_turn.saturating_add(1);
                    if self.log.is_some() {
                        let name = self.players[p].cards[c as usize].name.clone();
                        let tag = self.cause_tag();
                        self.note(|| format!("  P{} draws {}{}", p, name, tag));
                    }
                    self.emit(Ev::Draw, p, None);
                }
                None => {
                    if self.auditing() {
                        if let Some(s) = self.stats.as_mut() {
                            s.players[p].decked = true;
                        }
                        self.note(|| format!("P{} draws from an empty library", p));
                    }
                    // (They lose when state-based actions are next checked, unless they
                    // can't lose then: CR 704.5b.)
                    if !self.ext.no_deck_loss {
                        self.players[p].px.drew_from_empty = true;
                    }
                    return;
                }
            }
        }
    }

    pub fn gain_life(&mut self, p: usize, n: i32) {
        if n <= 0 || !self.players[p].alive {
            return;
        }
        if self.no_lifegain(p) {
            return;
        }
        // "If you would gain life, you gain that much life plus 1 instead" (Angel of
        // Vitality): once for each such permanent, for each life-gain event.
        let plus = self
            .perms
            .iter()
            .filter(|x| {
                x.ctrl as usize == p
                    && self.abilities_of(x).iter().any(|a| {
                        matches!(a.trig, Trig::Static)
                            && has!(
                                a.text,
                                "if you would gain life, you gain that much life plus 1"
                            )
                    })
            })
            .count() as i32;
        let mut n = n + plus;
        if self.ext.later.on {
            n = self.mbc_life(p, n, true);
        }
        let before = self.players[p].life;
        self.players[p].life += n;
        if self.auditing() {
            self.audit_life(p, before, true);
        }
        // "Whenever you gain life for the first time each turn" (Cat Collector, Vanguard
        // Seraph): not a later gain, even for a permanent that wasn't there for the first.
        let again = std::mem::replace(&mut self.players[p].gained_life_turn, true);
        self.players[p].life_gained_turn += n;
        let outer = std::mem::replace(&mut self.ext.life_gained_again, again);
        // "Choose up to that many target creatures" (Heroic Feast): the life gained.
        let from = self.pending.len();
        self.emit(Ev::GainLife, p, None);
        self.that_many(from, n);
        self.ext.life_gained_again = outer;
    }

    /// Can player `p` not gain life: "players can't gain life" (Giant Cindermaw), "your
    /// opponents can't gain life" (Erebos, Archfiend of Despair), "you can't gain life".
    pub fn no_lifegain(&self, p: usize) -> bool {
        self.perms.iter().any(|x| {
            let mine = x.ctrl as usize == p;
            self.abilities_of(x).iter().any(|a| {
                let t = &a.text;
                matches!(a.trig, Trig::Static)
                    && (has!(t, "players can't gain life")
                        || !mine
                            && (has!(t, "your opponents can't gain life")
                                || has!(t, "each opponent can't gain life"))
                        || mine && has!(t, "you can't gain life"))
            })
        })
    }

    pub fn lose_life(&mut self, p: usize, n: i32) {
        if n <= 0 || !self.players[p].alive {
            return;
        }
        let n = if self.ext.later.on { self.mbc_life(p, n, false) } else { n };
        let before = self.players[p].life;
        self.players[p].life -= n;
        if self.auditing() {
            self.audit_life(p, before, false);
        }
        self.players[p].lost_life_turn = true;
        if self.ext.later.on {
            let damage = self.dmg_flag;
            self.mbc_lost_life(p, n, damage);
        }
        self.ext.later.life_lost[p % 8] += n;
        // The triggers know who lost how much ("that player mills that many cards").
        let from = self.pending.len();
        self.emit(Ev::LoseLife, p, None);
        for pend in self.pending.iter_mut().skip(from) {
            pend.subject = Some(player_subject(p));
            pend.x = Some(n);
        }
    }

    /// Damage to a player from `source_ctrl` (combat or not).
    /// Damage from a source with infect gives poison counters instead of life loss
    /// (CR 702.90b, 120.3b).
    pub fn damage_player(&mut self, from: usize, to: usize, n: i32, toxic: u8, infect: bool) {
        if n <= 0 {
            return;
        }
        let toxic = if infect {
            toxic.saturating_add(n.clamp(0, u8::MAX as i32) as u8)
        } else {
            let outer = std::mem::replace(&mut self.dmg_flag, true);
            self.lose_life(to, n);
            self.dmg_flag = outer;
            toxic
        };
        if toxic > 0 {
            self.players[to].poison = self.players[to].poison.saturating_add(toxic);
            if self.auditing() {
                if let Some(s) = self.stats.as_mut() {
                    s.players[to].last_poison_by = Some(from);
                }
                let total = self.players[to].poison;
                self.note(|| format!("  P{} gets {} poison (total {})", to, toxic, total));
            }
        }
        if from != to {
            self.players[to].grudge[from] += n as f32;
        }
    }

    /// Moves a permanent off the battlefield. `sba` = by state-based actions (no replacement
    /// choice for commanders is needed: they always go to the command zone).
    pub fn leave(&mut self, i: usize, to: Zone, _sba: bool) {
        let why = std::mem::take(&mut self.leave_why);
        let announced = std::mem::take(&mut self.ext.deaths_announced);
        let perm = self.perms.remove(i);
        self.last_left = Some(perm.clone());
        // Copies of it whose effect lasts while it stays end now ("until ~ leaves the
        // battlefield": Secret Invasion).
        if self.perms.iter().any(|x| x.copy_back.is_some()) {
            let id = perm.id;
            self.end_copies(|e| e == CopyEnds::WhileOn(id));
        }
        // The card it is goes to its zones, not the card it was a copy of (CR 707.2); its
        // leaves triggers are the copy's (last known information).
        let own_card = perm.copy_back.as_ref().map_or(perm.card, |b| b.card);
        let own_tok = perm.copy_back.as_ref().map_or(perm.tok, |b| b.tok);
        if !self.ext.while_on.is_empty() {
            self.end_while_on(perm.id);
        }
        if !self.ext.control.is_empty() {
            // A new object if it comes back (CR 400.7): its control effects are gone; and
            // what lasted while it stayed ends.
            self.ext.control.retain(|f| f.target != perm.id);
            let id = perm.id;
            self.end_control(|f| f.ends == ControlEnds::WhileOn(id));
        }
        // A finality counter, or Garruk ("if a creature an opponent controls would die,
        // exile it instead"): dying exiles it instead (no dies triggers). What an effect exiles
        // outright wouldn't have died.
        let garruk = matches!(to, Zone::Graveyard)
            && perm.is_creature()
            && self.rule_anywhere(R_OPP_DIE_EXILE)
            && (0..self.players.len())
                .any(|o| o != perm.ctrl as usize && self.rules[o % 8] & R_OPP_DIE_EXILE != 0);
        // "If ~ would be put into a graveyard from anywhere, ... shuffle it into its owner's
        // library instead" (Darksteel Colossus): it doesn't die. Its controller chooses which
        // replacement applies first (CR 616.1): their own card goes to the library, somebody
        // else's is exiled if it can be.
        // (Asked only of what is on its way to a graveyard: the answer means nothing for the rest.)
        let grave_exiled = matches!(to, Zone::Graveyard)
            && self.graveyard_exiled(perm.owner as usize, own_tok != Tok::None);
        let exiled_plainly = perm.finality || grave_exiled;
        let exiled = exiled_plainly || garruk;
        let shuffled_away = matches!(to, Zone::Graveyard)
            // (A token copy too: it goes to no graveyard, so it doesn't die.)
            && matches!(perm.tok, Tok::None | Tok::Other)
            && perm.commander == 0
            && (perm.ctrl == perm.owner || !exiled)
            && !perm.blank
            && !perm.no_abilities
            && perm
                .card
                .is_some_and(|r| self.card(r).shuffles_from_graveyard);
        let to = if shuffled_away {
            Zone::Library(true)
        } else if (perm.finality || garruk) && matches!(to, Zone::Graveyard) {
            Zone::Exile
        } else {
            to
        };
        // Rest in Peace, Leyline of the Void: exiled instead, so it doesn't die (CR 700.4,
        // no dies triggers). (A commander still goes to the command zone, below.)
        let to = if matches!(to, Zone::Graveyard) && grave_exiled {
            Zone::Exile
        } else {
            to
        };
        // Head of the Hunt: "... exile it instead. When you do, create a 2/2 green Wolf
        // creature token". Only one effect replaces the death: exiled, the creature wouldn't die
        // any more (CR 616.1f). Its controller chooses which: one that makes no token (Garruk,
        // Leyline of the Void) if there is one, else the first Head.
        let wolf: Option<(usize, i32, i32, String, u8)> =
            if garruk && !exiled_plainly && to == Zone::Exile {
                self.perms
                    .iter()
                    .filter(|y| y.ctrl != perm.ctrl && self.perm_rules(y) & R_OPP_DIE_EXILE != 0)
                    .map(|y| {
                        let made = self.abilities_of(y).iter().find_map(|a| {
                            let rest = a
                                .text
                                .split("exile it instead. when you do, create a ")
                                .nth(1)?;
                            let (pt, rest) = rest.split_once(' ')?;
                            let (p, t) = pt.split_once('/')?;
                            let kinds = rest.split(" creature token").next()?;
                            let kind = kinds.rsplit(' ').next()?.to_string();
                            let colors = super::resolve::colors_in(kinds);
                            Some((p.parse().ok()?, t.parse().ok()?, kind, colors))
                        })?;
                        Some((y.ctrl as usize, made.0, made.1, made.2, made.3))
                    })
                    .min_by_key(|w| w.is_some())
                    .flatten()
            } else {
                None
            };
        if self.auditing() {
            self.audit_leave(&perm, to, why);
        }
        if self.auditing() {
            let d = self.perm_desc(&perm);
            let gone = &mut self.ext.gone;
            if gone.len() >= 256 {
                gone.drain(..128);
            }
            gone.push((perm.id, d));
        }
        let id = perm.id;
        // Attachments: Auras fall off (to the graveyard), Equipment stays unattached.
        let mut fall = Vec::new();
        for x in self.perms.iter_mut() {
            if x.attached == Some(id) {
                // (An Aura still knows what it was on as it goes: "when enchanted creature
                // dies".)
                if x.is(T_AURA) {
                    fall.push(x.id);
                } else {
                    x.attached = None;
                }
            }
        }
        // What it was attached to.
        // Cards taken from a hand "until ~ leaves" go back to that hand.
        for &(owner, c) in &perm.holding_hand {
            let pl = &mut self.players[owner as usize];
            if !pl.alive {
                continue;
            }
            if let Some(pos) = pl.exile.iter().position(|&x| x == c) {
                pl.exile.remove(pos);
                pl.hand.push(c);
            }
        }
        // Cards held "until ~ leaves" come back.
        for (owner, r) in &perm.holding {
            // (Not for a player who has left the game: their cards left with them.)
            if !self.players[*owner as usize].alive {
                continue;
            }
            // (Logged as coming back because this permanent left.)
            let outer = std::mem::replace(
                &mut self.cause,
                super::audit::Cause::Card(perm.card.unwrap_or(*r), perm.ctrl),
            );
            self.return_from_exile(r.0 as usize, r.1, *owner as usize);
            self.cause = outer;
        }
        let creature = perm.is_creature();
        let to_gy = matches!(to, Zone::Graveyard);
        if creature && to_gy {
            // (A wide board of tokens can lose more than 255.)
            self.died_this_turn = self.died_this_turn.saturating_add(1);
            self.dead.push(perm.clone());
            self.later_died(&perm);
        }
        // Dies / leaves triggers of the permanent itself - a token copy of a card too: it
        // has the card's abilities (CR 707.2).
        if let Some(r) = perm.card {
            if to_gy && matches!(perm.tok, Tok::None | Tok::Creature | Tok::Other) {
                let abilities = self.abilities_of(&perm);
                for (ai, a) in abilities.iter().enumerate() {
                    // "When enchanted creature dies" (Ferocity of the Hunt): only when the
                    // Aura goes because its creature died, and about that creature.
                    let of_host = a.text.starts_with("when enchanted creature dies");
                    let host = perm.attached.filter(|&id| {
                        self.idx(id).is_none() && self.dead.iter().any(|d| d.id == id)
                    });
                    if matches!(a.trig, Trig::Dies) && (!of_host || host.is_some()) {
                        self.pending.push(Pending {
                            ctrl: perm.ctrl,
                            source: None,
                            card: r,
                            back: perm.transformed,
                            ability: ai as u16,
                            snapshot: Some(perm.clone()),
                            subject: host.filter(|_| of_host),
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
        if to_gy && self.ext.later.on {
            self.mbc_to_graveyard(&perm);
        }
        if creature && to_gy && !announced {
            self.emit_about(Ev::Death, perm.ctrl as usize, &perm);
        }
        if matches!(to, Zone::Hand) {
            // (A token too: it goes to its owner's hand before it ceases to exist, CR 111.7.)
            self.ext.later.returned |= 1 << (perm.owner % 8);
            self.emit_about(Ev::Bounced, perm.ctrl as usize, &perm);
        }
        // The card goes to its zone.
        let mut in_graveyard = None;
        if let (Some(r), Tok::None) = (own_card, own_tok) {
            let owner = perm.owner as usize;
            if r.0 as usize == owner {
                let pl = &mut self.players[owner];
                // A commander put into the library goes to the command zone instead (a
                // replacement effect, CR 903.9b); put into a graveyard or exile, its owner
                // may move it there at the next state-based action check
                // (`commanders_away`, CR 903.9a).
                if perm.commander > 0 && matches!(to, Zone::Library(_)) {
                    pl.command.push((r.1, perm.commander));
                } else {
                    if perm.commander > 0 && matches!(to, Zone::Graveyard | Zone::Exile) {
                        pl.px.commander_away.push((r.1, perm.commander, false));
                    }
                    match to {
                        Zone::Graveyard => {
                            pl.grave_push(r.1);
                            in_graveyard = Some((owner, r.1));
                        }
                        Zone::Exile => pl.exile.push(r.1),
                        Zone::Hand => {
                            pl.hand.push(r.1);
                            // A commander returned to its owner's hand is still the
                            // commander (cast from the hand without tax; it goes to the
                            // command zone when it next dies). Without this a bounced
                            // commander was an ordinary card for the rest of the game.
                            // (Leaving the hand uncast: `commanders_left_hand`.)
                            if perm.commander > 0 {
                                pl.px.commander_in_hand.push((r.1, perm.commander));
                            }
                        }
                        Zone::Library(top) => {
                            if top {
                                pl.library.push(r.1)
                            } else {
                                pl.library.insert(0, r.1)
                            }
                        }
                    }
                }
            }
        }
        if let Some((owner, c)) = in_graveyard {
            // (One that lost its abilities on the battlefield isn't shuffled away.)
            if perm.blank || perm.no_abilities {
                self.stays_in_graveyard(owner, &[c]);
            } else {
                self.to_graveyard(owner, &[c]);
            }
        }
        if shuffled_away {
            let owner = perm.owner as usize;
            let mut lib = std::mem::take(&mut self.players[owner].library);
            lib.shuffle(&mut self.rng);
            self.players[owner].library = lib;
            self.note(|| format!("  (shuffled into P{}'s library instead)", owner));
        }
        if let Some((ctrl, p, t, kind, colors)) = wolf {
            if self.players[ctrl].alive {
                if let Some(w) = self.make_token(ctrl, p, t, 0, vec![kind]) {
                    self.perms[w].colors = colors;
                    self.note(|| {
                        format!(
                            "  P{} creates a {}/{} token (death exiled instead)",
                            ctrl, p, t
                        )
                    });
                    self.after_enter(w);
                }
            }
        }
        for fid in fall {
            if let Some(fi) = self.idx(fid) {
                self.leave_why = super::audit::LeaveWhy::AuraFell;
                self.leave(fi, Zone::Graveyard, true);
            }
        }
        // "When this creature dies, return it to the battlefield tapped under its owner's
        // control with a +1/+1 counter on it" (Undying Malice).
        if let (true, true, Some(r), Tok::None) = (
            perm.returns_on_death != 0,
            creature && to_gy,
            own_card,
            own_tok,
        ) {
            let owner = perm.owner as usize;
            let pl = &mut self.players[owner];
            if let Some(k) = pl.graveyard.iter().rposition(|&c| c == r.1) {
                pl.graveyard.remove(k);
                if let Some(i) = self.enter_card(r.0 as usize, r.1, owner, false) {
                    self.perms[i].tapped = true;
                    if perm.returns_on_death & RETURNS_COUNTER != 0 {
                        self.perms[i].counters += 1;
                    }
                    self.recalc();
                }
            }
        }
        // "... and you create a Treasure token" (Fake Your Own Death): also when the
        // creature can't come back, a token say (ruling 2022-04-29).
        if perm.returns_on_death & RETURNS_TREASURE != 0
            && creature
            && to_gy
            && self.players[perm.ctrl as usize].alive
        {
            self.make_item(perm.ctrl as usize, "treasure");
        }
    }

    /// Would creature `x` dying go to its graveyard (no finality counter, no Garruk exiling
    /// it instead)?
    pub fn dies_to_graveyard(&self, x: &Perm) -> bool {
        let garruk = self.rule_anywhere(R_OPP_DIE_EXILE)
            && (0..self.players.len())
                .any(|o| o != x.ctrl as usize && self.rules[o % 8] & R_OPP_DIE_EXILE != 0);
        x.is_creature()
            && !x.finality
            && !garruk
            && !self.graveyard_exiled(x.owner as usize, x.tok != Tok::None)
            // (Darksteel Colossus is shuffled away instead.)
            && !(matches!(x.tok, Tok::None | Tok::Other)
                && x.commander == 0
                && !x.blank
                && !x.no_abilities
                && x.card.is_some_and(|r| self.card(r).shuffles_from_graveyard))
    }

    /// Permanent `i` would be destroyed: regeneration replaces it if it has a shield (CR
    /// 701.19a) - or, for a bot, if its controller can pay for a "Regenerate ~" /
    /// "Regenerate target creature" ability now (activated in response, in effect). True if
    /// it was regenerated: tapped, damage removed, out of combat.
    pub fn regenerates(&mut self, i: usize) -> bool {
        let id = self.perms[i].id;
        if self.perms[i].regen == 0 && !self.bot_regeneration(i) {
            return false;
        }
        // (Paying can sacrifice a Treasure: find it again.)
        let Some(i) = self.idx(id) else { return false };
        let x = &mut self.perms[i];
        x.regen -= 1;
        x.tapped = true;
        x.damage = 0;
        x.deathtouched = false;
        x.attacking = false;
        x.blocking = false;
        self.note(|| format!("  #{} regenerates", id));
        true
    }

    /// A bot pays for a regeneration ability (mana and/or {T} only) that shields permanent
    /// `i`: one of its own ("{B}: Regenerate ~") or one that regenerates a target creature.
    fn bot_regeneration(&mut self, i: usize) -> bool {
        let p = self.perms[i].ctrl as usize;
        let id = self.perms[i].id;
        if self.is_human(p) || !self.players[p].alive {
            return false;
        }
        let mut found = None;
        'outer: for (j, x) in self.perms.iter().enumerate() {
            if x.ctrl as usize != p {
                continue;
            }
            for (k, a) in self.abilities_of(x).iter().enumerate() {
                let own = has!(a.text, "regenerate ~") && x.id == id;
                let other = has!(a.text, "regenerate target creature");
                if !(own || other)
                    || !a
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::Rule(l) if l == "regenerates"))
                {
                    continue;
                }
                let Trig::Activated {
                    tap,
                    sac_self,
                    sac_other,
                    discard,
                    life,
                    extra,
                    ..
                } = &a.trig
                else {
                    continue;
                };
                if *sac_self
                    || *sac_other
                    || *discard
                    || *life > 0
                    || extra.remove > 0
                    || extra.remove_among > 0
                    || extra.tap_others > 0
                    || extra.sac_or_discard
                    || *tap && x.tapped
                {
                    continue;
                }
                if let Some((cost, _)) = self.activation_plan(p, j, k) {
                    if self.can_pay(p, &cost) {
                        found = Some((x.id, k, cost, *tap));
                        break 'outer;
                    }
                }
            }
        }
        let Some((src, _k, cost, tap)) = found else {
            return false;
        };
        if tap {
            if let Some(j) = self.idx(src) {
                self.perms[j].tapped = true;
            }
        }
        if !self.pay_for(p, &cost, super::Purpose::Ability { src }) {
            if let (true, Some(j)) = (tap, self.idx(src)) {
                self.perms[j].tapped = false;
            }
            return false;
        }
        self.note(|| format!("P{} activates a regeneration ability for #{}", p, id));
        if let Some(j) = self.idx(src) {
            self.named_source(p, self.perms[j].card, self.perms[j].transformed);
        }
        if let Some(i) = self.idx(id) {
            self.perms[i].regen += 1;
            return true;
        }
        false
    }

    /// Destroys a permanent (indestructible and shield counters stop it). True if it left.
    pub fn destroy(&mut self, i: usize) -> bool {
        let x = &mut self.perms[i];
        if x.has(INDESTRUCTIBLE) || self.heals_instead(i) {
            return false;
        }
        let x = &mut self.perms[i];
        if x.shield > 0 {
            // (Damage already dealt stays: CR 122.1c.)
            x.shield -= 1;
            return false;
        }
        // "Destroy ... It can't be regenerated" (Wrath of God, Pongify).
        if !self.ext.no_regen && self.regenerates(i) {
            return false;
        }
        self.leave_why = super::audit::LeaveWhy::Destroyed;
        self.leave(i, Zone::Graveyard, false);
        true
    }

    /// Permanents `ids` leave the battlefield at the same time ("destroy all creatures",
    /// "each player sacrifices a creature"), each by `each` (which must call `leave` exactly
    /// once on it): as with state-based deaths, every death is announced while all of them
    /// are still here, so "whenever another creature dies" on one of them sees the others
    /// (CR 603.10a), and "whenever one or more creatures die" triggers once (CR 603.2c).
    pub fn leave_together(&mut self, ids: &[u32], mut each: impl FnMut(&mut Self, usize)) {
        let from = self.pending.len();
        let mut announced = Vec::new();
        for &id in ids {
            let Some(i) = self.idx(id) else { continue };
            if self.dies_to_graveyard(&self.perms[i]) {
                let snap = self.perms[i].clone();
                self.emit_about(Ev::Death, snap.ctrl as usize, &snap);
                announced.push(id);
            }
        }
        // What exiles the dying (Head of the Hunt, Necrodominance) still does for those that die
        // with it: it goes last.
        let exiler = |g: &Self, id: u32| {
            g.idx(id).is_some_and(|i| {
                let x = &g.perms[i];
                g.perm_rules(x) & R_OPP_DIE_EXILE != 0
                    || x.card.is_some_and(|r| g.card(r).gy_exile != 0)
            })
        };
        let mut order = ids.to_vec();
        if ids.len() > 1 && ids.iter().any(|&id| exiler(self, id)) {
            order.sort_by_key(|&id| exiler(self, id));
        }
        for id in order {
            if let Some(i) = self.idx(id) {
                self.ext.deaths_announced = announced.contains(&id);
                each(self, i);
                self.ext.deaths_announced = false;
            }
        }
        self.batch_one_or_more(from);
    }

    /// Destroys permanents `ids` at the same time (see `leave_together`); indestructible,
    /// shield counters and regeneration stop it as for `destroy`. Returns those that left, as they were.
    pub fn destroy_all(&mut self, ids: &[u32]) -> Vec<Perm> {
        let mut going = Vec::new();
        let mut gone = Vec::new();
        for &id in ids {
            let Some(i) = self.idx(id) else { continue };
            if going.contains(&id) {
                continue;
            }
            let x = &mut self.perms[i];
            if x.has(INDESTRUCTIBLE) || self.heals_instead(i) {
                continue;
            }
            let x = &mut self.perms[i];
            if x.shield > 0 {
                x.shield -= 1;
                continue;
            }
            // "Destroy ... It can't be regenerated" (Wrath of God).
            if !self.ext.no_regen && self.regenerates(i) {
                continue;
            }
            going.push(id);
        }
        self.leave_together(&going, |g, i| {
            gone.push(g.perms[i].clone());
            g.leave_why = super::audit::LeaveWhy::Destroyed;
            g.leave(i, Zone::Graveyard, false);
        });
        gone
    }

    /// Sacrifices permanents `ids` at the same time (see `leave_together`).
    pub fn sacrifice_all(&mut self, ids: &[u32]) {
        self.leave_together(ids, |g, i| g.sacrifice(i));
    }

    pub fn sacrifice(&mut self, i: usize) {
        let p = self.perms[i].ctrl as usize;
        let subject = self.perms[i].clone();
        self.leave_why = super::audit::LeaveWhy::Sacrificed;
        self.ext.mbc.sacrificed[p % 8] += 1;
        self.leave(i, Zone::Graveyard, false);
        // "When you sacrifice ~" (Ordeal of Nylea): the permanent's own ability (a token
        // copy's too).
        if let (Some(r), Tok::None | Tok::Creature | Tok::Other) = (subject.card, subject.tok) {
            let abilities = self.abilities_of(&subject);
            for (ai, a) in abilities.iter().enumerate() {
                if matches!(a.trig, Trig::Event(Ev::Sacrifice, _))
                    && a.text.starts_with("when you sacrifice ~")
                {
                    self.pending.push(Pending {
                        ctrl: subject.ctrl,
                        source: None,
                        card: r,
                        back: subject.transformed,
                        ability: ai as u16,
                        snapshot: Some(subject.clone()),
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
        if self.ext.later.on {
            self.mbc_sacrificed(&subject);
        }
        self.emit_about(Ev::Sacrifice, p, &subject);
    }

    /// Damage to a permanent from a source with these keywords.
    /// Deals `n` damage to permanent `i`; returns the damage actually dealt (0 if it was
    /// prevented), which is what lifelink gains (CR 702.15b).
    pub fn damage_perm(&mut self, i: usize, n: i16, deathtouch: bool) -> i16 {
        self.damage_perm_kw(i, n, if deathtouch { DEATHTOUCH } else { 0 })
    }

    /// `damage_perm` from a source with keywords `kw`: deathtouch; wither and infect deal
    /// damage to a creature as that many -1/-1 counters (CR 702.80a, 702.90b, 120.3d). It's
    /// still damage dealt ("is dealt damage", lifelink).
    pub fn damage_perm_kw(&mut self, i: usize, n: i16, kw: u32) -> i16 {
        let deathtouch = kw & DEATHTOUCH != 0;
        if n <= 0 {
            return 0;
        }
        let x = &mut self.perms[i];
        // "Prevent all damage that would be dealt to ~" (Black Panther).
        if x.has(NO_DAMAGE) {
            return 0;
        }
        if x.shield > 0 {
            x.shield -= 1;
            return 0;
        }
        // (One that is a creature too is dealt both ways: CR 120.3c, 120.3e.)
        if x.is(T_PLANESWALKER) {
            x.loyalty = stat_add(x.loyalty, -(n as i32));
            if !x.is_creature() {
                return n;
            }
        }
        // "If damage would be dealt to ~, instead that damage is dealt, but all other damage
        // already dealt to him is healed" (Wolverine, Fierce Fighter).
        // (Not what is being dealt to him at the same time.)
        let same_time = (self.ext.defer_damaged.as_ref())
            .is_some_and(|ids| ids.iter().any(|e| e.0 == self.perms[i].id));
        let x = &self.perms[i];
        if x.damage > 0
            && !same_time
            && x.card.is_some_and(|r| {
                self.players[r.0 as usize].cards[r.1 as usize]
                    .abilities
                    .iter()
                    .any(|a| has!(a.text, "all other damage already dealt to him is healed"))
            })
        {
            self.perms[i].damage = 0;
        }
        let x = &mut self.perms[i];
        if kw & (WITHER | INFECT) != 0 && x.is_creature() {
            x.counters = stat_add(x.counters, -(n as i32));
        } else {
            x.damage = stat_add(x.damage, n as i32);
        }
        if deathtouch {
            x.deathtouched = true;
            x.dt_by = x.hurt_by;
        }
        let id = x.id;
        if let Some(ids) = self.ext.defer_damaged.as_mut() {
            match ids.iter_mut().find(|e| e.0 == id) {
                Some(e) => e.1 += n as i32,
                None => ids.push((id, n as i32)),
            }
            return n;
        }
        self.emit_damaged(id, n as i32);
        n
    }

    /// "Whenever ... is dealt damage" for permanent `id`, dealt `n` damage: the triggers
    /// that say "that much" / "that many" know how much.
    pub fn emit_damaged(&mut self, id: u32, n: i32) {
        let Some(i) = self.idx(id) else { return };
        let snap = self.perms[i].clone();
        let from = self.pending.len();
        self.emit_about(Ev::Damaged, snap.ctrl as usize, &snap);
        self.that_many(from, n);
    }

    /// The triggers waiting from `from` on that say "that much" / "that many" about the
    /// event that set them off (damage dealt) learn the amount `n`.
    pub fn that_many(&mut self, from: usize, n: i32) {
        for k in from..self.pending.len() {
            let says = self.pending_ability(&self.pending[k]).is_some_and(|a| {
                (has!(a.text, "that much") || has!(a.text, "that many"))
                    && !has!(a.text, "where x is")
            });
            if says && self.pending[k].x.is_none() {
                self.pending[k].x = Some(n);
            }
        }
    }

    /// The next timestamp (CR 613.7), for an object or an effect.
    pub(crate) fn stamp(&mut self) -> u32 {
        self.ext.next_timestamp += 1;
        self.ext.next_timestamp
    }

    /// Attaches permanent `i` (an Aura, Equipment or Fortification) to `host`: it gets a new
    /// timestamp (CR 613.7e).
    pub(crate) fn attach_to(&mut self, i: usize, host: u32) {
        let ts = self.stamp();
        let x = &mut self.perms[i];
        x.attached = Some(host);
        x.timestamp = ts;
    }

    /// Creates a new permanent and returns its index.
    pub fn new_perm(
        &mut self,
        ctrl: usize,
        owner: usize,
        card: Option<CardRef>,
        tok: Tok,
    ) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        let timestamp = self.stamp();
        let mv = card.map(|r| self.card(r).mv).unwrap_or(0);
        let (types, subtypes, colors, p, t, kw) = match card {
            Some(r) if tok == Tok::None || tok == Tok::Creature || tok == Tok::Other => {
                let c = self.card(r);
                // Changelings are every creature type.
                let subtypes = if c.changeling {
                    CHANGELING_TYPES.iter().map(|s| s.to_string()).collect()
                } else {
                    c.subtypes.clone()
                };
                (c.types, subtypes, c.colors, c.power, c.toughness, c.kw)
            }
            _ => (T_ARTIFACT, Vec::new(), 0, 0, 0, 0),
        };
        // "This creature enters prepared" (Semester Foreseer): its spell copy is castable.
        let prepared = card.is_some_and(|r| {
            self.card(r).abilities.iter().any(|a| {
                matches!(a.trig, Trig::Static)
                    && a.effects.contains(&Effect::Prepared)
                    && has!(a.text, "enters prepared")
            })
        });
        let mut perm = Perm {
            id,
            owner: owner as u8,
            ctrl: ctrl as u8,
            card,
            tok,
            tok_src: None,
            types,
            subtypes,
            colors,
            base_p: p,
            base_t: t,
            counters: 0,
            temp_p: 0,
            temp_t: 0,
            damage: 0,
            deathtouched: false,
            loyalty: 0,
            other_counters: 0,
            hone: 0,
            shield: 0,
            stun: 0,
            kw,
            temp_kw: 0,
            tapped: false,
            sick: true,
            attached: None,
            commander: 0,
            powered: false,
            powered_extra: false,
            born: self.round,
            goad: 0,
            locked: false,
            lock_effect: false,
            crewed: false,
            prepared,
            loyalty_turn: 0,
            holding: Vec::new(),
            exiled_with: Vec::new(),
            holding_hand: Vec::new(),
            taps: 0,
            activations: 0,
            finality: false,
            no_abilities: false,
            sac_at_end: false,
            modes_used: 0,
            all_types: false,
            modes_this_turn: 0,
            chosen_color: 0,
            chosen_type: None,
            cc_until_cast: None,
            retyped: false,
            aura_sub: None,
            food: false,
            hit_amount: 0,
            fired: 0,
            mv,
            attacking: false,
            blocking: false,
            dealt_damage: false,
            attacked_turn: false,
            entered_turn: true,
            hit_turn: 0,
            ever_hit: false,
            hurt_by: 0,
            dt_by: 0,
            countered_turn: false,
            p,
            t,
            eff_kw: kw,
            ward: 0,
            protection: 0,
            hexproof_from: 0,
            transformed: false,
            blank: false,
            animated: false,
            temp_creature: false,
            temp_types: 0,
            temp_subtypes: Vec::new(),
            temp_blank: false,
            temp_base: None,
            returns_on_death: 0,
            named: None,
            till: Vec::new(),
            regen: 0,
            timestamp,
            temp_base_ts: 0,
            temp_blank_ts: 0,
            loss_ts: 0,
            temp_grants: Vec::new(),
            copy_back: None,
            kw_counters: 0,
        };
        match tok {
            Tok::Jace => {
                perm.types = T_PLANESWALKER | T_TOKEN;
                perm.subtypes = vec!["jace".into()];
            }
            Tok::Army => {
                perm.types = T_CREATURE | T_TOKEN;
                perm.subtypes = vec!["army".into()];
            }
            Tok::Germ => {
                perm.types = T_CREATURE | T_TOKEN;
            }
            Tok::Creature if card.is_none() => perm.types = T_CREATURE | T_TOKEN,
            Tok::Creature | Tok::Other => perm.types |= T_TOKEN,
            Tok::None => {}
            Tok::NewPlanet => {
                perm.types = T_LAND | T_TOKEN;
                perm.subtypes = vec!["planet".into()];
            }
            Tok::Equip(..) => perm.types = T_ARTIFACT | T_EQUIPMENT | T_TOKEN,
            _ => {
                perm.types = T_ARTIFACT | T_TOKEN;
                // Their artifact types (CR 111.10): "the number of Treasures you control"
                // (Smaug the Magnificent).
                let kind = match tok {
                    Tok::Treasure => Some("treasure"),
                    Tok::Food => Some("food"),
                    Tok::Clue => Some("clue"),
                    Tok::Map => Some("map"),
                    Tok::Blood => Some("blood"),
                    Tok::Heartwood => Some("heartwood"),
                    _ => None,
                };
                perm.subtypes.extend(kind.map(String::from));
            }
        }
        self.perms.push(perm);
        self.perms.len() - 1
    }

    /// Puts card `idx` from player `list`'s deck onto the battlefield under `ctrl`. Returns
    /// its index afterwards (None if it didn't survive arriving).
    /// What an Aura put onto the battlefield without being cast enchants (CR 303.4f): its
    /// controller picks something it can enchant as it enters. `None`: nothing it can
    /// enchant, so it stays where it is (CR 303.4g); `Some(None)`: not an Aura.
    pub(crate) fn aura_host_on_entering(&self, ctrl: usize, card: CardRef) -> Option<Option<u32>> {
        let c = self.card(card);
        if !c.is(T_AURA) {
            return Some(None);
        }
        // What it can legally enchant: its "enchant" type, no protection from its colours
        // (CR 303.4d). Not targeting, so hexproof, shroud and ward don't matter.
        // ("Enchant creature you control": its controller's; "enchant artifact or non-Aura
        // enchantment": no Aura.)
        let want = if c.enchant_non_aura { T_ARTIFACT | T_ENCHANTMENT } else { c.enchant };
        let legal = |x: &Perm| {
            (want == 0
                || (want & T_CREATURE != 0 && x.is_creature())
                || x.types & want & !T_CREATURE != 0)
                && x.protection & (PROT_ALL | (c.colors & 0x1f)) == 0
                && (!c.enchant_own || x.ctrl as usize == ctrl)
                && (!c.enchant_non_aura || !x.is(T_AURA))
        };
        // The controller's choice where it is legal, else any legal one: one must be chosen
        // when there is one (CR 303.4f).
        // (The player at the table picks among exactly the legal hosts: not targeting, so
        // hexproof doesn't narrow them, and "you control" does.)
        if self.is_human(ctrl) {
            let legal_hosts: Vec<usize> =
                (0..self.perms.len()).filter(|&i| legal(&self.perms[i])).collect();
            let first = *legal_hosts.first()?;
            let ai_pick = super::ai::aura_target(self, ctrl, card).filter(|i| legal_hosts.contains(i));
            let pick = self
                .pick_perm(&legal_hosts, &format!("{}: enchant which permanent?", c.name), ai_pick.or(Some(first)), false)
                .filter(|i| legal_hosts.contains(i))
                .unwrap_or(first);
            return Some(Some(self.perms[pick].id));
        }
        let pick = self
            .h_aura_target(ctrl, card)
            .filter(|&i| legal(&self.perms[i]))
            .or_else(|| self.perms.iter().position(|x| legal(x)))?;
        Some(Some(self.perms[pick].id))
    }

    /// Card `c` of player `owner`'s list comes back from exile onto the battlefield under
    /// `ctrl`'s control ("until ~ leaves", "at the beginning of the next end step", a
    /// blink): an Aura with nothing to enchant stays in exile (CR 303.4g). The new
    /// permanent, if it entered.
    pub(crate) fn return_from_exile(&mut self, owner: usize, c: u16, ctrl: usize) -> Option<usize> {
        let k = self.players[owner].exile.iter().rposition(|&x| x == c)?;
        let host = self.aura_host_on_entering(ctrl, (owner as u8, c))?;
        self.players[owner].exile.remove(k);
        let i = self.enter_card(owner, c, ctrl, false)?;
        if let Some(h) = host.filter(|&id| self.idx(id).is_some()) {
            self.attach_to(i, h);
        }
        self.idx(self.perms[i].id)
    }

    pub fn enter_card(
        &mut self,
        list: usize,
        idx: u16,
        ctrl: usize,
        _commander: bool,
    ) -> Option<usize> {
        let r = (list as u8, idx);
        let i = self.new_perm(ctrl, list, Some(r), Tok::None);
        // A commander back from a graveyard or exile is still the commander.
        let px = &mut self.players[list].px;
        if let Some(k) = px.commander_away.iter().position(|x| x.0 == idx) {
            self.perms[i].commander = px.commander_away.remove(k).1;
        }
        let id = self.perms[i].id;
        if std::mem::take(&mut self.ext.later.assimilating) {
            self.becomes_borg(i);
        }
        if std::mem::take(&mut self.ext.enter_as_food) {
            let x = &mut self.perms[i];
            x.types = (x.types & T_LEGENDARY) | T_ARTIFACT;
            x.subtypes = vec!["food".into()];
            x.food = true;
        }
        self.as_it_enters(i, ctrl, r);
        if let Some(together) = &mut self.ext.arriving {
            together.push(id);
        } else if let Some(i) = self.idx(id) {
            self.after_enter(i);
        }
        self.idx(id)
    }

    /// What `look` finds as the permanent `i` enters: those entering with it aren't on the
    /// battlefield yet (CR 614.12a), so nobody controls them for this look.
    pub(crate) fn before_the_others<T>(&mut self, i: usize, look: impl FnOnce(&Self) -> T) -> T {
        let (one, two) = (&self.ext.arriving, &self.ext.later.together);
        let with: Vec<(usize, u8)> = if one.is_some() || two.is_some() {
            let ids = |id: u32| one.iter().chain(two).any(|x| x.contains(&id));
            (0..self.perms.len())
                .filter(|&k| k != i && ids(self.perms[k].id))
                .map(|k| (k, self.perms[k].ctrl))
                .collect()
        } else {
            Vec::new()
        };
        for &(k, _) in &with {
            self.perms[k].ctrl = u8::MAX;
        }
        let seen = look(self);
        for &(k, c) in &with {
            self.perms[k].ctrl = c;
        }
        seen
    }

    /// How the permanent `i` with card `r` enters: tapped or not, with what counters, and
    /// what is chosen for it (CR 614.1c-d). Not what happens because of it: `after_enter`.
    pub(crate) fn as_it_enters(&mut self, i: usize, ctrl: usize, r: CardRef) {
        let id = self.perms[i].id;
        let c = self.card(r);
        // "As this land enters, you may behold a Jace. If you don't, it enters tapped."
        let beheld = c.behold_untapped && self.cond_holds(&Cond::CanBeholdJace, ctrl, None);
        // ("Whiplash enters tapped": any permanent, not only lands.)
        if c.enters_tapped && !beheld && !self.pays_to_enter_untapped(ctrl, c) {
            self.perms[i].tapped = true;
        }
        if let Some(cond) = &c.enters_tapped_unless {
            // (Deserted Beach's ruling.)
            if !self.before_the_others(i, |g| g.cond_holds(cond, ctrl, Some(i))) {
                self.perms[i].tapped = true;
            }
        }
        // "Lands you control enter untapped" (Warp Speed).
        if self.perms[i].tapped && self.lands_enter_untapped(i) {
            self.perms[i].tapped = false;
        }
        // "Creatures your opponents control enter tapped" (Authority of the Consuls).
        if c.is(T_CREATURE)
            && self.rule_anywhere(R_OPP_CREATURES_TAPPED)
            && (0..self.players.len())
                .any(|o| o != ctrl && self.rules[o % 8] & R_OPP_CREATURES_TAPPED != 0)
        {
            self.perms[i].tapped = true;
        }
        if c.is(T_PLANESWALKER) {
            // (Doubling Season: it enters with twice the loyalty counters.)
            self.perms[i].loyalty =
                stat(self.counters_put_by(ctrl, ctrl, false, CounterKind::Other, c.loyalty as i32));
        }
        // (The type the player at the table named for it, asked once.)
        let mut type_named: Option<String> = None;
        // "As ~ enters, choose a creature type. ~ is the chosen type in addition to its
        // other types" (Adaptive Automaton): the type most of its controller's other
        // creatures share (the one its "of the chosen type" bonus is counted for).
        if c.abilities.iter().any(|a| {
            matches!(a.trig, Trig::Static) && has!(a.text, "~ is the chosen type in addition")
        }) {
            let id = self.perms[i].id;
            let mut count: Vec<(String, usize)> = Vec::new();
            for x in self
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == ctrl && x.id != id && x.is_creature())
            {
                for sub in &x.subtypes {
                    match count.iter_mut().find(|e| &e.0 == sub) {
                        Some(e) => e.1 += 1,
                        None => count.push((sub.clone(), 1)),
                    }
                }
            }
            // (The first of the most common ones.)
            let best = count.iter().map(|e| e.1).max().unwrap_or(0);
            let bot = count.into_iter().find(|e| e.1 == best).map(|e| e.0);
            if let Some(sub) = self.h_creature_type(ctrl, bot.as_deref()) {
                if self.is_human(ctrl) {
                    type_named = Some(sub.clone());
                }
                if !self.perms[i].subtypes.contains(&sub) {
                    self.perms[i].subtypes.push(sub);
                }
            }
        }
        // "As ~ enters, choose a color" (Heraldic Banner, Uncharted Haven): chosen once.
        // "As ~ enters, choose a creature type" (Banner of Kinship): the type most of its
        // controller's creatures share now, kept from then on.
        if c.abilities
            .iter()
            .any(|a| has!(a.text, "enters, choose a creature type"))
        {
            let id = self.perms[i].id;
            // (With no creature out yet, the type its deck has most of: the choice is made
            // now and kept, CR 614.12, not left to follow later creatures.)
            let bot = self.chosen_type(ctrl, Some(id)).or_else(|| {
                self.players[ctrl]
                    .deck_type()
                    .as_deref()
                    .and_then(crate::restrict::subtype_word)
            });
            self.perms[i].chosen_type = if self.is_human(ctrl) {
                type_named
                    .or_else(|| self.h_creature_type(ctrl, bot.map(crate::restrict::subtype_name)))
                    .and_then(|s| crate::restrict::subtype_word(&s))
                    .or(bot)
            } else {
                bot
            };
        }
        if c.chooses_color {
            self.perms[i].chosen_color = self.h_choose_color(ctrl, c);
        }
        // "As ~ enters, choose odd or even" (Gollum, Riddle Master): the parity more of the
        // opponents' nonland permanents have (what their decks have shown), odd on a tie.
        if c.abilities
            .iter()
            .any(|a| matches!(a.trig, Trig::Static) && has!(a.text, "enters, choose odd or even"))
        {
            let (mut odd, mut even) = (0, 0);
            for y in self.perms.iter() {
                if y.ctrl as usize != ctrl && !y.is(T_LAND) && !y.is_token() {
                    if y.mv % 2 == 1 {
                        odd += 1;
                    } else {
                        even += 1;
                    }
                }
            }
            let id = self.perms[i].id;
            let odd = self.h_choose(
                ctrl,
                &format!(
                    "{}: choose odd or even (opponents' spells of that mana value)",
                    c.name
                ),
                || vec!["Odd".into(), "Even".into()],
                Some(if odd >= even { 0 } else { 1 }),
                false,
            ) == Some(0);
            self.ext.parity_chosen.push((id, odd));
        }
        let x = self.entering_x.take();
        let kicked = std::mem::take(&mut self.entering_kicked);
        // "Each other Angel you control enters with an additional +1/+1 counter on it for each
        // Angel you already control" (Giada).
        if c.subtypes.iter().any(|s| s == "angel") {
            let (givers, angels) = self.before_the_others(i, |g| {
                let mine = || g.perms.iter().filter(|y| y.ctrl as usize == ctrl && y.id != id);
                let givers = mine().filter(|y| {
                    g.abilities_of(y).iter().any(|a| {
                        matches!(a.trig, Trig::Static)
                            && has!(a.text, "each other angel you control enters with an additional +1/+1 counter")
                    })
                });
                let angels = mine().filter(|y| y.subtypes.iter().any(|s| s == "angel"));
                (givers.count() as i16, angels.count() as i16)
            });
            self.perms[i].counters = stat_add(self.perms[i].counters, (givers * angels) as i32);
        }
        // "Enters with N (or X) +1/+1 counters": on it as it arrives, before it could die
        // and before its enters triggers look at it (CR 614.1c).
        for (kind, n, cond) in &c.enters_counters {
            let Some(i) = self.idx(id) else { break };
            let ok = match cond {
                Cond::Kicked => kicked,
                // ("If you cast it from your hand" - Myojin of Night's Reach - not from the
                // command zone or a graveyard.)
                Cond::WasCast => {
                    self.ext.entering_cast
                        && (self.ext.entering_from_hand
                            || !c
                                .abilities
                                .iter()
                                .any(|a| has!(a.text, "if you cast it from your hand")))
                }
                Cond::Teamwork | Cond::Gift | Cond::CastFromGraveyard => false,
                c => self.before_the_others(i, |g| g.cond_holds(c, ctrl, Some(i))),
            };
            if !ok {
                continue;
            }
            let k = match n {
                EntersCounters::Fixed(k) => *k as i32,
                EntersCounters::X => x.unwrap_or(0),
                EntersCounters::Count(what) => {
                    self.before_the_others(i, |g| g.count_of(ctrl, Some(id), what)).unwrap_or(0)
                }
                EntersCounters::GreatestOtherPower => self.before_the_others(i, |g| {
                    g.perms
                        .iter()
                        .filter(|o| o.ctrl as usize == ctrl && o.id != id && o.is_creature())
                        .map(|o| o.p as i32)
                        .max()
                        .unwrap_or(0)
                }),
            };
            if k <= 0 {
                continue;
            }
            match kind.as_str() {
                "+1/+1" => {
                    let creature = self.perms[i].is(T_CREATURE);
                    let k = self.counters_put_by(ctrl, ctrl, creature, CounterKind::Plus, k);
                    self.perms[i].counters = stat_add(self.perms[i].counters, k as i32);
                    // Counters put on it by its controller as it enters: "whenever one or
                    // more +1/+1 counters are put on another creature you control" sees them
                    // (Wildwood Scourge), "as long as you've put ... this turn" too.
                    self.perms[i].countered_turn = true;
                    let snap = self.perms[i].clone();
                    self.ext.counters_by = ctrl as u8;
                    self.ext.counters_plus = true;
                    self.ext.counters_entering = true;
                    self.emit_about(Ev::Counters, ctrl, &snap);
                    self.ext.counters_entering = false;
                }
                "shield" => {
                    let k = self.counters_put_by(ctrl, ctrl, false, CounterKind::Other, k);
                    self.perms[i].shield += k as u8
                }
                _ => {
                    let k = self.counters_put_by(ctrl, ctrl, false, CounterKind::Other, k);
                    self.perms[i].other_counters = stat_add(self.perms[i].other_counters, k as i32);
                    if kind == "hone" {
                        self.perms[i].hone = stat_add(self.perms[i].hone, k as i32);
                    }
                }
            }
            // (With others entering at the same time, the board stays as it was before them
            // until all are in: a creature as big as the number of creatures you control
            // hasn't grown yet, CR 614.12a. `after_enter_together` recalculates.)
            if self.ext.arriving.is_none() {
                self.recalc();
            }
        }
    }

    /// Whatever `f` puts onto the battlefield (`enter_card`) enters at the same time: each
    /// sees the others (CR 603.6a: Genesis Wave, Supper for Spiders).
    pub fn enter_together(&mut self, f: impl FnOnce(&mut Self)) {
        let outer = self.ext.arriving.replace(Vec::new());
        f(self);
        let ids = std::mem::replace(&mut self.ext.arriving, outer).unwrap_or_default();
        self.after_enter_together(&ids);
    }

    /// Enters-the-battlefield bookkeeping: triggers, Sagas, living weapon, Auras, legend rule.
    pub fn after_enter(&mut self, i: usize) {
        if self.auditing() {
            self.audit_enter(i);
        }
        let id = self.perms[i].id;
        self.later_entering(id);
        if let Some(all) = self.ext.later.together.as_mut() {
            all.push(id);
            return;
        }
        // As it is on the battlefield - anthems, lords' keywords (CR 603.6a, 613): what
        // "whenever a creature with power 4 or greater enters" looks at.
        self.recalc();
        self.entered(id);
        self.recalc();
    }

    /// `after_enter` for permanents that entered at the same time ("create a token that's a
    /// copy of each creature ..."): one recalc for all of them, then each one's enter
    /// triggers and events, with the others already on the battlefield (CR 603.6a: abilities
    /// that trigger on the event see every permanent that entered with it).
    pub fn after_enter_together(&mut self, ids: &[u32]) {
        if self.ext.later.on {
            let outer = self.ext.arriving.replace(ids.to_vec());
            for &id in ids {
                self.later_entering(id);
            }
            self.ext.arriving = outer;
        }
        self.entered_together(ids);
    }

    /// `after_enter_together` for permanents `later_entering` has seen.
    pub(crate) fn entered_together(&mut self, ids: &[u32]) {
        if self.auditing() {
            for &id in ids {
                if let Some(i) = self.idx(id) {
                    self.audit_enter(i);
                }
            }
        }
        self.recalc();
        for &id in ids {
            self.entered(id);
        }
        self.recalc();
    }

    /// What follows a permanent's entering, the board already recalculated: its enter
    /// triggers, Sagas' lore, living weapon, naming, and the enter events.
    fn entered(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let ctrl = self.perms[i].ctrl as usize;
        let snap = self.perms[i].clone();
        let px = &mut self.players[ctrl].px;
        px.entered_types |= snap.types;
        px.hero_turn |= snap.subtypes.iter().any(|s| s == "hero");
        // "Artifacts and creatures entering the battlefield don't cause abilities to
        // trigger" (Karn, Argent Defender; it counts as it enters itself).
        let hushed = snap.is(T_ARTIFACT | T_CREATURE)
            && (self.rule_anywhere(R_NO_ETB_TRIGGERS)
                || self.perm_rules(&snap) & R_NO_ETB_TRIGGERS != 0);
        // (A token copy of a card enters as the card would, CR 707.5: living weapon, lore
        // counters and a name chosen. Its enters abilities are queued by what makes it.)
        if let Some(r) = snap.card.filter(|_| matches!(snap.tok, Tok::None | Tok::Other)) {
            let c = self.card(r);
            // (The legend rule is a state-based action: `legend_rule`.)
            if c.living_weapon {
                if let Some(g) = self.new_token(ctrl, ctrl, None, Tok::Germ) {
                    self.perms[g].sick = true;
                    if let Some(e) = self.idx(id) {
                        self.attach_to(e, self.perms[g].id);
                    }
                }
            }
            // A Saga enters with a lore counter (CR 715.3a) - two with Doc Samson's "that
            // many plus one": chapters I and II both trigger.
            let lore = if c.is(T_SAGA) {
                let doc = self.rules[ctrl % 8] & R_EXTRA_ANY_COUNTER != 0;
                1 + i16::from(doc)
            } else {
                0
            };
            for (ai, a) in c.abilities.iter().enumerate() {
                let fire = matches!(a.trig, Trig::Enters) && !hushed && snap.tok == Tok::None
                    || matches!(a.trig, Trig::Chapter(n) if (n as i16) <= lore);
                if fire {
                    self.pending.push(Pending {
                        ctrl: ctrl as u8,
                        source: Some(id),
                        card: r,
                        back: false,
                        ability: ai as u16,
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
            if c.is(T_SAGA) {
                if let Some(e) = self.idx(id) {
                    self.perms[e].other_counters = lore;
                }
            }
            // "As ~ enters, look at an opponent's hand, then choose any card name"
            // (Sorcerous Spyglass): the opponents' most valuable permanent with activated
            // abilities.
            if c.rules & R_NAMES_CARD != 0 {
                let cands: Vec<usize> = (0..self.perms.len())
                    .filter(|&j| {
                        let y = &self.perms[j];
                        y.ctrl as usize != ctrl
                            && y.card.is_some()
                            && self.abilities_of(y).iter().any(|a| {
                                matches!(
                                    a.trig,
                                    Trig::Activated { .. } | Trig::Loyalty(_) | Trig::PowerUp(_)
                                ) && !a.effects.iter().any(|e| matches!(e, Effect::AddMana(_)))
                            })
                    })
                    .collect();
                let named = cands.iter().copied().max_by(|&a, &b| {
                    super::ai::perm_value(self, a)
                        .partial_cmp(&super::ai::perm_value(self, b))
                        .unwrap()
                });
                // (The player at the table names the card: one of these, or another name.)
                let named = self
                    .h_pick(
                        ctrl,
                        &cands,
                        &format!("{}: name which card? (or none of these)", c.name),
                        named,
                        true,
                    )
                    .and_then(|j| self.perms[j].card);
                if let Some(e) = self.idx(id) {
                    self.perms[e].named = named;
                }
            }
        }
        if snap.is(T_LAND) && !hushed {
            self.emit(Ev::Landfall, ctrl, Some(id));
        }
        if self.ext.later.on {
            self.later_arrived(&snap);
        }
        if !hushed {
            self.later_entered(&snap);
            self.emit_about(Ev::OtherEnters, ctrl, &snap);
            if snap.is_token() {
                self.emit(Ev::Tokens, ctrl, Some(id));
            }
        }
    }

    // ------------------------------------------------------------ triggers

    /// An event about player `p` (drawing, gaining life, landfall...).
    pub fn emit(&mut self, ev: Ev, p: usize, subject: Option<u32>) {
        if ev == Ev::Discard {
            self.players[p].discarded_turn = self.players[p].discarded_turn.saturating_add(1);
            // Tinybones: "whenever an opponent discards a card, exile it from their graveyard
            // with a stash counter on it" - the card just discarded.
            if self.rule_anywhere(R_STASH) {
                let thief = (0..self.players.len()).find(|&q| {
                    q != p
                        && self.players[q].alive
                        && self
                            .perms
                            .iter()
                            .any(|x| x.ctrl as usize == q && self.perm_rules(x) & R_STASH != 0)
                });
                if let Some(q) = thief {
                    if let Some(c) = self.players[p].graveyard.pop() {
                        self.players[p].exile.push(c);
                        self.players[q].playable.push(Playable {
                            card: (p as u8, c),
                            until: (u32::MAX, q as u8),
                            own_turn: true,
                            pay_life: false,
                            needs_type: None,
                            free: false,
                            needs_src: None,
                        });
                    }
                }
            }
        }
        let snap = subject
            .and_then(|id| self.idx(id))
            .map(|i| self.perms[i].clone());
        match snap {
            Some(s) => self.emit_about(ev, p, &s),
            None => self.emit_inner(ev, p, None),
        }
    }

    /// Permanent `id` just became tapped (attacking, a cost, mana, crewing, a tap effect):
    /// counted for the turn, and "whenever ... becomes tapped" abilities see it.
    pub fn became_tapped(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        self.perms[i].taps = self.perms[i].taps.saturating_add(1);
        self.ext.later.twice.retain(|t| t.0 != id);
        let p = self.perms[i].ctrl as usize;
        self.emit(Ev::Tapped, p, Some(id));
    }

    /// Loyalty counters were put on permanent `i` by its controller: "whenever you put one
    /// or more loyalty counters on a planeswalker" (Inspired Tethermage).
    pub fn loyalty_added(&mut self, i: usize) {
        let snap = self.perms[i].clone();
        self.ext.loyalty_emit = true;
        self.ext.counters_by = self.ext.effect_ctrl.unwrap_or(snap.ctrl);
        self.ext.counters_plus = false;
        self.emit_about(Ev::Counters, snap.ctrl as usize, &snap);
        self.ext.loyalty_emit = false;
    }

    pub fn emit_about(&mut self, ev: Ev, p: usize, subject: &Perm) {
        self.emit_inner(ev, p, Some(subject));
    }

    /// Card `c`, just put into player `p`'s graveyard, is shuffled into their library instead
    /// if it says so (Darksteel Colossus). True if it was.
    pub fn shuffle_away_from_graveyard(&mut self, p: usize, c: u16) -> bool {
        if !self.players[p].cards[c as usize].shuffles_from_graveyard {
            return false;
        }
        let Some(k) = self.players[p].graveyard.iter().rposition(|&x| x == c) else {
            return false;
        };
        self.players[p].graveyard.remove(k);
        let mut lib = std::mem::take(&mut self.players[p].library);
        lib.push(c);
        lib.shuffle(&mut self.rng);
        self.players[p].library = lib;
        if self.log.is_some() {
            let name = self.players[p].cards[c as usize].name.clone();
            self.note(|| format!("  {} is shuffled into P{}'s library instead", name, p));
        }
        true
    }

    /// Cards `cards` of player `p` were just put into their graveyard (died, discarded,
    /// milled): one event for all of them ("whenever one or more creature cards are put into
    /// your graveyard from anywhere"), about a creature card among them if there is one.
    /// "During combat, players can't cast spells or activate abilities that aren't mana
    /// abilities" (Yuriko, Blade of the Mighty): in force now?
    pub fn combat_lock(&self) -> bool {
        self.in_combat
            && self.perms.iter().any(|x| {
                !x.blank
                    && !x.no_abilities
                    && x.tok == Tok::None
                    && x.card.is_some_and(|r| self.card(r).combat_lock)
            })
    }

    /// "If an instant or sorcery card would be put into a graveyard from anywhere, exile it
    /// instead" (Dryad Militant): is such a permanent on the battlefield?
    pub fn instants_exiled(&self) -> bool {
        self.perms.iter().any(|x| {
            !x.blank
                && !x.no_abilities
                && x.tok == Tok::None
                && x.card.is_some_and(|r| self.card(r).exiles_instants)
        })
    }

    /// "If a card or token would be put into a graveyard from anywhere, exile it instead"
    /// (Rest in Peace), "... into an opponent's graveyard ..." (Leyline of the Void), "...
    /// into your graveyard ..." (Necrodominance, its controller's own cards): is a
    /// card (or a token, `token`) going to player `owner`'s graveyard exiled instead?
    pub fn graveyard_exiled(&self, owner: usize, token: bool) -> bool {
        self.perms.iter().any(|x| {
            if x.blank || x.no_abilities {
                return false;
            }
            let Some(r) = x.card.filter(|_| matches!(x.tok, Tok::None | Tok::Other)) else {
                return false;
            };
            // (A front face's text; no transformed back face has it.)
            if x.transformed {
                return false;
            }
            let f = self.card(r).gy_exile;
            (f & GY_EXILE_ALL != 0
                || f & GY_EXILE_OPP != 0 && x.ctrl as usize != owner
                || f & GY_EXILE_YOURS != 0 && x.ctrl as usize == owner)
                && (!token || f & GY_EXILE_TOKENS != 0)
        })
    }

    /// Card `c`, on its way to player `p`'s graveyard, is shuffled into their library instead if
    /// it says so (Darksteel Colossus), even if Rest in Peace would exile it: its owner chooses
    /// (CR 616.1). True if it was.
    fn shuffled_instead(&mut self, p: usize, c: u16) -> bool {
        if !self.players[p].cards[c as usize].shuffles_from_graveyard {
            return false;
        }
        self.players[p].graveyard.push(c);
        self.shuffle_away_from_graveyard(p, c)
    }

    /// Puts card `c` of player `p` into their graveyard from their library (surveil, "put
    /// the rest into your graveyard") - or into exile under Rest in Peace.
    pub fn put_in_graveyard(&mut self, p: usize, c: u16) {
        if self.shuffled_instead(p, c) {
            return;
        }
        if self.graveyard_exiled(p, false) {
            self.players[p].exile.push(c);
        } else {
            self.players[p].grave_push(c);
            self.mbc_from_library(p, c);
        }
    }

    /// Puts a spell card of player `p` that resolved, was countered or fizzled into its
    /// owner's graveyard - or into exile under Dryad Militant or Rest in Peace.
    pub fn spell_to_graveyard(&mut self, p: usize, c: u16) {
        if self.shuffled_instead(p, c) {
            return;
        }
        if self.graveyard_exiled(p, false)
            || self.players[p].cards[c as usize].is(T_INSTANT | T_SORCERY) && self.instants_exiled()
        {
            self.players[p].exile.push(c);
        } else {
            self.players[p].grave_push(c);
        }
    }

    pub fn to_graveyard(&mut self, p: usize, cards: &[u16]) {
        // "If ~ would be put into a graveyard from anywhere, ... shuffle it into its owner's
        // library instead" (Darksteel Colossus): it never gets there.
        let kept: Vec<u16>;
        let cards = if cards
            .iter()
            .any(|&c| self.players[p].cards[c as usize].shuffles_from_graveyard)
        {
            kept = cards
                .iter()
                .copied()
                .filter(|&c| !self.shuffle_away_from_graveyard(p, c))
                .collect();
            &kept[..]
        } else {
            cards
        };
        self.stays_in_graveyard(p, cards);
    }

    /// `to_graveyard` for cards that aren't shuffled into the library instead.
    fn stays_in_graveyard(&mut self, p: usize, cards: &[u16]) {
        // Rest in Peace: none of them gets there (no "put into a graveyard" triggers).
        if !cards.is_empty() && self.graveyard_exiled(p, false) {
            for &c in cards {
                let pl = &mut self.players[p];
                if let Some(k) = pl.graveyard.iter().rposition(|&x| x == c) {
                    pl.graveyard.remove(k);
                    pl.exile.push(c);
                }
            }
            return;
        }
        // Dryad Militant: the instant and sorcery cards among them (just put there by a
        // discard or a mill) are exiled instead.
        let rest: Vec<u16>;
        let cards = if cards
            .iter()
            .any(|&c| self.players[p].cards[c as usize].is(T_INSTANT | T_SORCERY))
            && self.instants_exiled()
        {
            let mut left = Vec::new();
            for &c in cards {
                let pl = &mut self.players[p];
                let spell = pl.cards[c as usize].is(T_INSTANT | T_SORCERY);
                match pl.graveyard.iter().rposition(|&x| x == c).filter(|_| spell) {
                    Some(k) => {
                        pl.graveyard.remove(k);
                        pl.exile.push(c);
                    }
                    None => left.push(c),
                }
            }
            rest = left;
            &rest[..]
        } else {
            cards
        };
        if cards.is_empty() {
            return;
        }
        let pl = &self.players[p];
        let c = cards
            .iter()
            .copied()
            .find(|&c| pl.cards[c as usize].is(T_CREATURE))
            .unwrap_or(cards[0]);
        let card = &pl.cards[c as usize];
        let probe = Perm {
            ctrl: p as u8,
            owner: p as u8,
            card: Some((p as u8, c)),
            tok: Tok::None,
            types: card.types,
            subtypes: card.subtypes.clone(),
            colors: card.colors,
            mv: card.mv,
            ..self.probe()
        };
        let from = self.pending.len();
        self.emit_inner(Ev::ToGraveyard, p, Some(&probe));
        // (The card isn't a permanent: nothing for "it" to refer to.)
        for pend in self.pending.iter_mut().skip(from) {
            pend.subject = None;
        }
    }

    fn emit_inner(&mut self, ev: Ev, p: usize, subject: Option<&Perm>) {
        let mut add = Vec::new();
        let mut fired = Vec::new();
        let mut seen_add: Vec<(u32, u16, u8, u32)> = Vec::new();
        let bit = ev_bit(ev);
        for (si, src) in self.perms.iter().enumerate() {
            // Only cards that listen for this kind of event (tokens without a card don't, but
            // for abilities in quotes).
            let (r, mask) = match (src.card, src.tok_src) {
                (Some(r), _) => (r, self.card(r).ev_mask),
                (None, Some(t)) => (
                    (src.ctrl, NO_CARD),
                    self.card(t).token.as_ref().map_or(0, |c| c.ev_mask),
                ),
                (None, None) => continue,
            };
            if mask & bit == 0
                || src.tok != Tok::None && src.tok != Tok::Other && src.tok != Tok::Creature
            {
                continue;
            }
            for (ai, a) in self.abilities_of(src).iter().enumerate() {
                let Trig::Event(kind, f) = &a.trig else {
                    continue;
                };
                if *kind != ev || a.graveyard_only() {
                    continue;
                }
                // "Attacks a player alone": only the event combat sends for a creature that
                // is the one attacker of its defending player.
                if ev == Ev::OthersAttack
                    && has!(a.text, "attacks a player alone") != self.ext.alone_emit
                {
                    continue;
                }
                // Noncombat damage to a player: not for "deals combat damage" abilities.
                if ev == Ev::CombatDamageAny
                    && self.ext.noncombat_hit
                    && (trig_has!(a.text, "combat damage")
                        || !trig_has!(a.text, "damage to a player"))
                {
                    continue;
                }
                // "When you discard ~" is about the card being discarded (`put_discarded`).
                if ev == Ev::Discard && a.text.starts_with("when you discard ~") {
                    continue;
                }
                // "Whenever you cast your first noncreature spell each turn" (Plan for All
                // Outcomes): the first this turn, even if it was cast before this was here.
                if ev == Ev::Cast
                    && self.players[p].noncreature_spells_turn != 1
                    && trig_has!(a.text, "cast your first noncreature spell each turn")
                {
                    continue;
                }
                // "Whenever you cast a black spell from your hand" (Baron Helmut Zemo): not
                // one cast from the command zone, a graveyard or exile, nor a free copy.
                if ev == Ev::Cast
                    && !self.ext.casting_from_hand
                    && trig_has!(a.text, "spell from your hand")
                {
                    continue;
                }
                // "Whenever you cast a prepared spell" (Codie, Ravenous Codex): only the copy
                // of a prepare spell cast from a prepared creature.
                if ev == Ev::Cast
                    && !self.ext.casting_prepared
                    && trig_has!(a.text, "cast a prepared spell")
                {
                    continue;
                }
                // "A spell with mana value equal to the chosen number" (Nyota Uhura), "with the
                // chosen name" (Kai Winn).
                if ev == Ev::Cast
                    && self.ext.later.on
                    && (a.text.contains("casts a spell with mana value equal to the chosen number")
                        || a.text.contains("casts a spell with the chosen name"))
                    && !self.cast_is_chosen(src.id, &a.text)
                {
                    continue;
                }
                // "Whenever an opponent casts a spell with mana value of the chosen quality"
                // (Gollum, Riddle Master): odd or even, as chosen when this entered.
                if ev == Ev::Cast && has!(a.text, "mana value of the chosen quality") {
                    let mv = subject.map(|s| s.mv);
                    let odd = self
                        .ext
                        .parity_chosen
                        .iter()
                        .rev()
                        .find(|e| e.0 == src.id)
                        .map(|e| e.1);
                    if !matches!((mv, odd), (Some(m), Some(o)) if (m % 2 == 1) == o) {
                        continue;
                    }
                }
                // "Whenever you put one or more loyalty counters on a planeswalker": only
                // loyalty counters, and nothing else listens for those.
                if ev == Ev::Counters
                    && trig_has!(a.text, "loyalty counter") != self.ext.loyalty_emit
                {
                    continue;
                }
                // "When you sacrifice ~" is about that permanent (`Game::sacrifice`).
                if ev == Ev::Sacrifice && a.text.starts_with("when you sacrifice ~") {
                    continue;
                }
                // "Whenever an opponent casts their first noncreature spell each turn" (The
                // Queen of Dale): each opponent's own first one - once for each of them, and
                // not a later spell when the first came before this was here.
                let their_first =
                    ev == Ev::Cast && trig_has!(a.text, "their first noncreature spell each turn");
                if their_first && self.players[p].noncreature_spells_turn != 1 {
                    continue;
                }
                if a.once_per_turn && !their_first && ai < 32 && src.fired & (1 << ai) != 0 {
                    continue;
                }
                if self.ext.later.on && !self.mbc_event(ev, p, src, a, subject) {
                    continue;
                }
                if a.second_draw && ev == Ev::Draw && self.players[p].drawn_this_turn != 2 {
                    continue;
                }
                // "Whenever an opponent casts their second spell each turn".
                if a.second_draw && ev == Ev::Cast && self.players[p].spells_this_turn != 2 {
                    continue;
                }
                let mine = src.ctrl as usize == p;
                if ev == Ev::Counters {
                    // "+1/+1 counters are put on ..." (Wildwood Scourge): not other kinds.
                    if trig_has!(a.text, "+1/+1 counter") && !self.ext.counters_plus {
                        continue;
                    }
                    if self.ext.later.on && self.ext.counters_plus && a.text.contains("charge counters are put on") {
                        continue;
                    }
                    // A permanent entering with counters isn't yet there for its own
                    // "whenever counters are put on ~".
                    if self.ext.counters_entering && subject.is_some_and(|s| s.id == src.id) {
                        continue;
                    }
                    if trig_has!(a.text, "you put") {
                        // "Whenever you put a +1/+1 counter on a creature" (Ant-Man, Knight
                        // of Wundagore): who puts it, on anyone's creature unless it says
                        // "you control".
                        if self.ext.counters_by != src.ctrl
                            || trig_has!(a.text, "you control") && !mine
                        {
                            continue;
                        }
                    } else if f.yours.is_some_and(|y| y != mine) {
                        continue;
                    }
                } else if let Some(y) = f.yours {
                    if y != mine {
                        continue;
                    }
                }
                if ev == Ev::GainLife
                    && self.ext.life_gained_again
                    && trig_has!(a.text, "gain life for the first time")
                {
                    continue;
                }
                if ev == Ev::CombatDamageAny && self.ext.combat_damage_no_player {
                    if trig_has!(a.text, "player") || trig_has!(a.text, "opponent") {
                        continue;
                    }
                }
                if ev == Ev::Targeted {
                    // A player became the target: only for "a player or permanent becomes
                    // the target".
                    if subject.is_none() && !trig_has!(a.text, "a player or permanent becomes") {
                        continue;
                    }
                    // "Becomes the target of an ability you control" (Loki, God of
                    // Mischief): an ability, not a spell, of this permanent's controller.
                    if trig_has!(a.text, "of an ability you control")
                        && (self.actor != src.ctrl
                            || self.ext.cast_watch.as_ref().is_some_and(|w| w.live))
                    {
                        continue;
                    }
                }
                // "Whenever a source you control deals noncombat damage to an opponent".
                if ev == Ev::NoncombatDamage
                    && trig_has!(a.text, "you control")
                    && self.actor != src.ctrl
                {
                    continue;
                }
                if let Some(s) = subject {
                    // Self-referential events ("whenever ~ is dealt damage", "becomes the target").
                    let about_self = has!(a.text, "whenever ~") && !has!(a.text, "whenever ~ or");
                    if matches!(
                        ev,
                        Ev::Damaged
                            | Ev::Targeted
                            | Ev::TeamworkTapped
                            | Ev::Tapped
                            | Ev::Untapped
                            | Ev::Blocks
                            | Ev::Bounced
                    ) && about_self
                        && s.id != src.id
                    {
                        continue;
                    }
                    // "Whenever equipped creature ...": only the creature this is attached to.
                    let attached_text = a.text.starts_with("whenever equipped creature")
                        || a.text.starts_with("whenever enchanted creature");
                    if (attached_text
                        || has!(a.text, "equipped creature") && ev != Ev::EachAttacker)
                        && src.attached != Some(s.id)
                    {
                        continue;
                    }
                    // "Whenever a creature you control becomes the target" (MACO Strike Team).
                    if ev == Ev::Targeted
                        && self.ext.later.on
                        && has!(a.text, "whenever a creature you control becomes the target")
                        && !(s.ctrl == src.ctrl && s.is_creature())
                    {
                        continue;
                    }
                    // "Whenever a creature you control with a counter on it" (Phlox).
                    if ev == Ev::CombatDamageAny
                        && self.ext.later.on
                        && has!(a.text, "a creature you control with a counter on it")
                        && !s.has_counters()
                    {
                        continue;
                    }
                    // "Becomes the target of a spell or ability an opponent controls".
                    if ev == Ev::Targeted
                        && trig_has!(a.text, "an opponent controls")
                        && self.actor == src.ctrl
                    {
                        continue;
                    }
                    // "... attacks alone".
                    if ev == Ev::EachAttacker
                        && has!(a.text, " alone")
                        && self.perms.iter().filter(|x| x.attacking).count() != 1
                    {
                        continue;
                    }
                    // "If it's the first time that creature has become tapped this turn".
                    if ev == Ev::Tapped
                        && has!(a.text, "first time that creature has become tapped")
                        && s.taps != 1
                    {
                        continue;
                    }
                    if has!(a.text, "with deathtouch") && !s.has(DEATHTOUCH) {
                        continue;
                    }
                    if f.other && s.id == src.id {
                        continue;
                    }
                    if ev == Ev::OtherEnters && s.id == src.id {
                        continue;
                    }
                    if f.types != 0
                        && s.types & f.types == 0
                        && !(f.types & T_CREATURE != 0 && s.is_creature())
                    {
                        continue;
                    }
                    // ("An Equipment spell or a spell that targets ..." - Danitha: an
                    // Equipment that is also a creature spell counts.)
                    if f.not_types != 0
                        && s.types & f.not_types != 0
                        && !(ev == Ev::Cast
                            && f.targets & TGT_OR_EQUIPMENT != 0
                            && s.is(T_EQUIPMENT))
                    {
                        continue;
                    }
                    // "A spell that targets a creature you control" (or "an Equipment spell"):
                    // set off as the spell's targets are chosen (`spell_target_chosen`), once
                    // per spell - by each target for "one or more creatures ... those
                    // creatures" (Storm, Windrider). As the spell is cast, only the "an
                    // Equipment spell or" half.
                    if ev == Ev::Cast {
                        match self.ext.cast_target {
                            Some((bits, id)) => {
                                let hit = bits & f.targets & 0x0F != 0
                                    || f.targets & TGT_SELF != 0 && id == Some(src.id);
                                let again = has!(a.text, "those creatures");
                                if !hit
                                    || !again
                                        && self
                                            .ext
                                            .cast_watch
                                            .as_ref()
                                            .is_some_and(|w| w.fired.contains(&(src.id, ai as u16)))
                                {
                                    continue;
                                }
                            }
                            None if f.targets != 0
                                && !(f.targets & TGT_OR_EQUIPMENT != 0 && s.is(T_EQUIPMENT)) =>
                            {
                                continue;
                            }
                            None => {}
                        }
                    }
                    if (f.nontoken && s.is_token()) || (f.token && !s.is_token()) {
                        continue;
                    }
                    if !f.restr.is_empty() {
                        let d = self.dyn_values(&f.restr, None, src.ctrl as usize, Some(src.id));
                        if !self.perm_ok(&f.restr, s, &d) {
                            continue;
                        }
                    } else if let Some(sub) = &f.subtype {
                        if !s.subtypes.iter().any(|x| x == sub) {
                            continue;
                        }
                    }
                }
                // "Whenever you attack with creatures with total power 12 or greater for the
                // first time each turn": a smaller attack isn't that event at all, and
                // doesn't use up the turn's trigger.
                if a.once_per_turn
                    && matches!(a.cond, Cond::AttackingPower(_))
                    && !self.cond_holds(&a.cond, src.ctrl as usize, Some(si))
                {
                    continue;
                }
                // "Whenever you attack while creatures you control have total power 8 or
                // greater" (Tactical Officer): true as you attack, or it doesn't trigger.
                if self.ext.later.on
                    && has!(a.text, "whenever you attack while ")
                    && !self.cond_holds(&a.cond, src.ctrl as usize, Some(si))
                {
                    continue;
                }
                // "Whenever one or more creatures you control become tapped" (Rewrite
                // History): creatures tapped together (an attack, a cost) are one event -
                // not again while this trigger is still waiting.
                // (Likewise "one or more opponents are dealt noncombat damage": Master of
                // Barbs.)
                // ("One or more cards leave your graveyard": Sela.)
                if matches!(ev, Ev::Tapped | Ev::NoncombatDamage | Ev::LeavesGraveyard)
                    && trig_has!(a.text, "one or more")
                    && self
                        .pending
                        .iter()
                        .any(|q| q.source == Some(src.id) && q.ability == ai as u16)
                {
                    continue;
                }
                // "Whenever a player discards one or more cards" (Tinybones, Pocket
                // Nuisance): once for each player in one discard event.
                if ev == Ev::Discard && trig_has!(a.text, "discards one or more") {
                    let key = (src.id, ai as u16, p as u8, self.ext.effect_serial);
                    if self.ext.discard_seen.contains(&key) || seen_add.contains(&key) {
                        continue;
                    }
                    seen_add.push(key);
                }
                if a.once_per_turn && !their_first && ai < 32 && !super::mbc::asks_once(a) {
                    fired.push((si, ai));
                }
                add.push(Pending {
                    ctrl: src.ctrl,
                    source: Some(src.id),
                    card: r,
                    back: src.transformed,
                    ability: ai as u16,
                    snapshot: if src.tok != Tok::None {
                        Some(src.clone())
                    } else {
                        None
                    },
                    subject: subject.map(|s| s.id),
                    teamwork: false,
                    gift: false,
                    from_graveyard: false,
                    kicked: false,
                    overloaded: false,
                    x: self.cast_number(ev, &a.text, subject),
                    cast: false,
                    // The player who drew, cast, activated or lost the creature, fixed as
                    // it triggers (CR 603.7c).
                    that_player: (matches!(
                        ev,
                        Ev::Draw | Ev::Cast | Ev::LoyaltyActivated | Ev::Death | Ev::OtherEnters
                    ) && a.text.contains("that player"))
                    .then_some(p as u8),
                    reflexive: false,
                });
            }
        }
        for (si, ai) in fired {
            self.perms[si].fired |= 1 << ai;
        }
        self.ext.discard_seen.extend(seen_add);
        // (A target of the spell is being announced: the cast itself already set off the
        // emblems and graveyard cards.)
        if ev == Ev::Cast && self.ext.cast_target.is_some() {
            self.pending.extend(add);
            return;
        }
        // Emblems ("whenever you cast a spell, draw a card").
        for (o, pl) in self.players.iter().enumerate() {
            if !pl.alive {
                continue;
            }
            for &(r, k) in &pl.emblems {
                let Some((_, a)) = self.card(r).emblems.get(k as usize) else {
                    continue;
                };
                let Trig::Event(kind, f) = &a.trig else {
                    continue;
                };
                if *kind != ev || f.yours.is_some_and(|y| y != (o == p)) {
                    continue;
                }
                add.push(Pending {
                    ctrl: o as u8,
                    source: None,
                    card: r,
                    back: false,
                    ability: EMBLEM_BASE + k,
                    snapshot: None,
                    subject: subject.map(|s| s.id),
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
        // Cards that work from the graveyard ("whenever a land you control enters, you may
        // pay {1}{G}{U}. If you do, return ~ from your graveyard to your hand").
        for (o, pl) in self.players.iter().enumerate() {
            if !pl.alive {
                continue;
            }
            for &c in &pl.graveyard {
                let card = &pl.cards[c as usize];
                if (card.ev_mask | card.gy_ev_mask) & bit == 0 {
                    continue;
                }
                for (k, a) in card.abilities.iter().enumerate() {
                    let Trig::Event(kind, f) = &a.trig else {
                        continue;
                    };
                    if *kind != ev || !a.graveyard_only() || f.yours.is_some_and(|y| y != (o == p))
                    {
                        continue;
                    }
                    if let Some(s) = subject {
                        if f.types != 0 && s.types & f.types == 0
                            || f.subtype.as_ref().is_some_and(|t| !s.subtypes.contains(t))
                            || f.nontoken && s.is_token()
                        {
                            continue;
                        }
                    }
                    add.push(Pending {
                        ctrl: o as u8,
                        source: None,
                        card: (o as u8, c),
                        back: false,
                        ability: k as u16,
                        snapshot: None,
                        subject: subject.map(|s| s.id),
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

    /// A control-changing effect starts (layer 2, CR 613.1b): player `to` controls
    /// permanent `i` until `ends`. The latest effect wins (CR 613.7); when it ends, the one
    /// before it, or whoever controlled it before them all, controls it again.
    pub(crate) fn gain_control(&mut self, i: usize, to: u8, ends: ControlEnds) {
        let id = self.perms[i].id;
        let base = self
            .ext
            .control
            .iter()
            .find(|f| f.target == id)
            .map_or(self.perms[i].ctrl, |f| f.base);
        let ts = self.stamp();
        self.ext.control.push(ControlFx {
            target: id,
            ctrl: to,
            ts,
            ends,
            base,
        });
        self.apply_control(id, base);
    }

    /// Ends the control effects `f` picks, and gives their permanents to whoever the rest
    /// say.
    pub(crate) fn end_control(&mut self, f: impl Fn(&ControlFx) -> bool) {
        let ended: Vec<(u32, u8)> = self
            .ext
            .control
            .iter()
            .filter(|x| f(x))
            .map(|x| (x.target, x.base))
            .collect();
        if ended.is_empty() {
            return;
        }
        self.ext.control.retain(|x| !f(x));
        for (id, base) in ended {
            self.apply_control(id, base);
        }
    }

    /// The cleanup step of player `a`'s turn: "until end of turn" control ends (CR 514.2).
    pub(crate) fn end_control_at_cleanup(&mut self, a: usize) {
        let mut any = false;
        for x in self.ext.control.iter_mut() {
            if let ControlEnds::Cleanup { player, skip } = &mut x.ends {
                if player.is_none_or(|p| p as usize == a) {
                    if *skip {
                        *skip = false;
                    } else {
                        any = true;
                    }
                }
            }
        }
        if any {
            self.end_control(|x| {
                matches!(x.ends, ControlEnds::Cleanup { player, skip: false }
                    if player.is_none_or(|p| p as usize == a))
            });
        }
    }

    /// Who controls permanent `id` now: its latest control effect (not one of a player who
    /// has left the game), else `base`. (If `base` has left the game, it is exiled as
    /// state-based actions are next checked: CR 800.4c.)
    fn apply_control(&mut self, id: u32, base: u8) {
        let Some(i) = self.idx(id) else { return };
        let to = self
            .ext
            .control
            .iter()
            .filter(|f| f.target == id && self.players[f.ctrl as usize].alive)
            .max_by_key(|f| f.ts)
            .map_or(base, |f| f.ctrl);
        if self.perms[i].ctrl != to {
            self.perms[i].ctrl = to;
            // A change of control: sick again (CR 302.6), out of combat (CR 506.4).
            self.perms[i].sick = true;
            self.perms[i].attacking = false;
            self.perms[i].blocking = false;
            self.tick += 1;
            let d = self.log.is_some().then(|| self.perm_desc(&self.perms[i]));
            if let Some(d) = d {
                self.note(|| format!("  P{} controls {}", to, d));
            }
        }
    }

    /// Permanent `id` left the battlefield: what lasted "for as long as ~ remains on the
    /// battlefield" ends (control goes back, granted keywords are lost).
    fn end_while_on(&mut self, id: u32) {
        self.end_while_src(id);
        self.ext.while_on.retain(|w| w.target != id);
    }

    /// What lasted for as long as permanent `id` was there ends.
    pub(crate) fn end_while_src(&mut self, id: u32) {
        let list = std::mem::take(&mut self.ext.while_on);
        let (ended, kept): (Vec<WhileOn>, Vec<WhileOn>) =
            list.into_iter().partition(|w| w.src == id);
        self.ext.while_on = kept;
        for w in ended {
            let Some(i) = self.idx(w.target) else {
                continue;
            };
            match w.what {
                WhileWhat::Kw(bits) => {
                    let printed = self.perms[i].card.map_or(0, |r| self.card(r).kw);
                    let x = &mut self.perms[i];
                    x.kw = x.kw & !bits | printed & bits;
                }
                // (`recalc` reads the list.)
                WhileWhat::NoAbilities => {}
                // (`cant_become_untapped` reads the list.)
                WhileWhat::Frozen(_) => {}
            }
        }
    }

    /// The spell being cast targets this permanent or player: sets off "whenever you cast a
    /// spell that targets ..." (Colleen Wing, Fin Fang Foom, Speedball) by what the spell
    /// really targets. When the target is chosen as the spell is announced, the trigger waits
    /// and goes on the stack above the spell (design 3.4, step S3t). A spell whose ability
    /// doesn't announce yet chooses as it resolves: the trigger is set off at that moment
    /// and resolves at once, before the spell's effect. A target chosen any other way sets
    /// nothing off.
    pub(crate) fn spell_target_chosen(&mut self, perm: Option<u32>, player: Option<usize>) {
        let Some(w) = self.ext.cast_watch.as_ref().filter(|w| w.live) else {
            return;
        };
        let caster = w.caster as usize;
        let mut bits = 0;
        if let Some(x) = perm.and_then(|id| self.idx(id)).map(|i| &self.perms[i]) {
            if x.is_creature() {
                bits |= if x.ctrl as usize == caster {
                    TGT_OWN_CREATURE
                } else {
                    TGT_OPP_CREATURE
                };
            }
            if x.is(T_ARTIFACT | T_LAND) {
                bits |= TGT_ARTIFACT_LAND;
            }
        }
        if player.is_some_and(|o| o != caster) {
            bits |= TGT_OPPONENT;
        }
        let probe = w.probe.clone();
        self.ext.cast_target = Some((bits, perm));
        let from = self.pending.len();
        self.emit_about(Ev::Cast, caster, &probe);
        self.ext.cast_target = None;
        // (The watch is off while the triggers resolve: a copy they make isn't cast.)
        let Some(mut watch) = self.ext.cast_watch.take() else {
            return;
        };
        let mut new: Vec<Pending> = self.pending.drain(from..).collect();
        self.apnap_order(&mut new);
        if !new.is_empty() {
            for pend in new.iter_mut() {
                if let Some(src) = pend.source {
                    watch.fired.push((src, pend.ability));
                }
                // "Those creatures gain flying" (Storm, Windrider): the target.
                if perm.is_some() {
                    pend.subject = perm;
                }
            }
            // While a spell is announced (targets chosen on casting) the triggers wait:
            // the `run_pending` after the announcement puts them on the stack above the
            // spell, ordered with the other cast triggers (CR 601.2i, 603.3b).
            if self.ext.announcing {
                self.pending.extend(new);
                self.ext.cast_watch = Some(watch);
                return;
            }
            // The spell's own resolution goes on afterwards: what it remembers is kept.
            let saved = (
                std::mem::take(&mut self.last_targets),
                self.last_ctrl,
                self.targeted,
                self.reborn,
                std::mem::take(&mut self.last_countered),
                self.focus_card,
                self.ext.ward_countered,
            );
            for pend in new {
                self.resolve_pending(pend);
            }
            (
                self.last_targets,
                self.last_ctrl,
                self.targeted,
                self.reborn,
                self.last_countered,
                self.focus_card,
                self.ext.ward_countered,
            ) = saved;
        }
        self.ext.cast_watch = Some(watch);
    }

    /// The mana value of the spell being cast, with the X chosen for it (CR 202.3e).
    fn cast_mv(&self) -> Option<u8> {
        let (r, back) = self.casting?;
        Some(self.card(r).face_mv(back) + self.cur_x.unwrap_or(0).clamp(0, 100) as u8)
    }

    /// What a cast trigger asks about its spell ("that spell's mana value"), noted as it
    /// triggers: by the time it resolves another spell may have been cast.
    fn cast_number(&self, ev: Ev, text: &str, spell: Option<&Perm>) -> Option<i32> {
        if ev != Ev::Cast || !super::compile::asks_about_the_cast(text) {
            return None;
        }
        if text.contains("mana spent to cast that spell") {
            return Some(self.ext.mana_spent_cast);
        }
        spell.map(|s| s.mv as i32)
    }

    /// Fires the spell-cast triggers: "whenever you cast", prowess, extort.
    pub fn on_cast(&mut self, p: usize, card: &SimCard) {
        self.ext.later.spells[p % 8] += 1;
        self.mbc_cast(p, card);
        self.players[p].spells_this_turn = self.players[p].spells_this_turn.saturating_add(1);
        if card.is(T_CREATURE) {
            self.players[p].creature_spells_turn = self.players[p].creature_spells_turn.saturating_add(1);
        } else {
            self.players[p].noncreature_spells_turn = self.players[p].noncreature_spells_turn.saturating_add(1);
        }
        // Build a stand-in permanent to match filters against the spell.
        let probe = Perm {
            ctrl: p as u8,
            owner: p as u8,
            types: card.types,
            subtypes: card.subtypes.clone(),
            colors: card.colors,
            mv: self.cast_mv().unwrap_or(card.mv),
            ..self.probe()
        };
        self.ext.cast_probe = Some(probe.clone());
        self.ext.cast_target = None;
        self.emit_about(Ev::Cast, p, &probe);
        if !card.is(T_CREATURE) {
            let lists: Vec<&'a [SimCard]> = self.players.iter().map(|pl| pl.cards).collect();
            for x in self
                .perms
                .iter_mut()
                .filter(|x| x.ctrl as usize == p && x.has(PROWESS))
            {
                // "Prowess, prowess": each instance triggers.
                let n = x
                    .card
                    .map_or(1, |r| lists[r.0 as usize][r.1 as usize].prowess.max(1))
                    as i16;
                x.temp_p = stat_add(x.temp_p, n as i32);
                x.temp_t = stat_add(x.temp_t, n as i32);
            }
        }
        // Extort: pay {1} per extort permanent to drain each opponent 1.
        let extorts = self
            .perms
            .iter()
            .filter(|x| x.ctrl as usize == p && x.card.is_some_and(|r| self.card(r).extort))
            .count();
        for _ in 0..extorts {
            if self.can_pay(p, &Mana::generic(1)) && self.mana_available(p) > 2 {
                self.pay(p, &Mana::generic(1));
                let mut total = 0;
                for o in self.opponents(p) {
                    self.lose_life(o, 1);
                    total += 1;
                }
                self.gain_life(p, total);
            }
        }
        self.recalc();
    }

    pub fn probe(&self) -> Perm {
        Perm {
            id: u32::MAX,
            owner: 0,
            ctrl: 0,
            card: None,
            tok: Tok::Other,
            tok_src: None,
            types: 0,
            subtypes: Vec::new(),
            colors: 0,
            base_p: 0,
            base_t: 0,
            counters: 0,
            temp_p: 0,
            temp_t: 0,
            damage: 0,
            deathtouched: false,
            loyalty: 0,
            other_counters: 0,
            hone: 0,
            shield: 0,
            stun: 0,
            kw: 0,
            temp_kw: 0,
            tapped: false,
            sick: false,
            attached: None,
            commander: 0,
            powered: false,
            powered_extra: false,
            born: 0,
            goad: 0,
            locked: false,
            lock_effect: false,
            crewed: false,
            prepared: false,
            loyalty_turn: 0,
            holding: Vec::new(),
            exiled_with: Vec::new(),
            holding_hand: Vec::new(),
            taps: 0,
            activations: 0,
            finality: false,
            no_abilities: false,
            sac_at_end: false,
            modes_used: 0,
            all_types: false,
            modes_this_turn: 0,
            chosen_color: 0,
            chosen_type: None,
            cc_until_cast: None,
            retyped: false,
            aura_sub: None,
            food: false,
            hit_amount: 0,
            fired: 0,
            mv: 0,
            attacking: false,
            blocking: false,
            dealt_damage: false,
            attacked_turn: false,
            entered_turn: false,
            hit_turn: 0,
            ever_hit: false,
            hurt_by: 0,
            dt_by: 0,
            countered_turn: false,
            p: 0,
            t: 0,
            eff_kw: 0,
            ward: 0,
            protection: 0,
            hexproof_from: 0,
            transformed: false,
            blank: false,
            animated: false,
            temp_creature: false,
            temp_types: 0,
            temp_subtypes: Vec::new(),
            temp_blank: false,
            temp_base: None,
            returns_on_death: 0,
            named: None,
            till: Vec::new(),
            regen: 0,
            timestamp: u32::MAX,
            temp_base_ts: 0,
            temp_blank_ts: 0,
            loss_ts: 0,
            temp_grants: Vec::new(),
            copy_back: None,
            kw_counters: 0,
        }
    }

    // ------------------------------------------------------------ state-based actions

    /// CR 704: players at 0 life, 10 poison or 21 commander damage lose; creatures with
    /// lethal damage or 0 toughness die; planeswalkers with no loyalty go; Auras with
    /// nothing to enchant fall off.
    /// "Whenever one or more ...": an ability that triggered several times in one event
    /// (pending from `from` on) about several permanents triggers once (CR 603.2c).
    pub fn batch_one_or_more(&mut self, from: usize) {
        let mut seen: Vec<(Option<u32>, (u8, u16), u16)> = Vec::new();
        let mut k = from;
        while k < self.pending.len() {
            let pend = &self.pending[k];
            let key = (pend.source, pend.card, pend.ability);
            // (Only events about permanents: "whenever a player discards one or more cards"
            // triggers once per player, and those events don't say which player. "Whenever one
            // or more creature cards are put into your graveyard from anywhere" is about one
            // player's cards: once for all that go there together, Robot Domination.)
            let batch = self.pending_ability(pend).is_some_and(|a| {
                trig_has!(a.text, "one or more")
                    && (pend.subject.is_some()
                        || matches!(&a.trig, Trig::Event(Ev::ToGraveyard, _)))
            });
            if batch && seen.contains(&key) {
                self.pending.remove(k);
                continue;
            }
            if batch {
                seen.push(key);
            }
            k += 1;
        }
    }

    /// A commander tracked in its owner's hand (bounced, or Command Beacon's) that is no
    /// longer there without having been cast: discarded, exiled or put into the library, it
    /// goes to the command zone (as it would from the battlefield); put straight onto the
    /// battlefield, the permanent is the commander; anywhere else the entry is dropped, so
    /// the same card coming back to the hand later is not taken for a commander by a stale
    /// entry.
    fn commanders_left_hand(&mut self) {
        for p in 0..self.players.len() {
            let mut k = 0;
            while k < self.players[p].px.commander_in_hand.len() {
                let (c, slot) = self.players[p].px.commander_in_hand[k];
                if self.players[p].hand.contains(&c) {
                    k += 1;
                    continue;
                }
                self.players[p].px.commander_in_hand.remove(k);
                if !self.players[p].alive {
                    continue;
                }
                let pl = &mut self.players[p];
                // (Into a graveyard or exile: the owner's choice, `commanders_away`.)
                let from = if pl.graveyard.contains(&c) || pl.exile.contains(&c) {
                    pl.px.commander_away.push((c, slot, false));
                    continue;
                } else if let Some(i) = pl.library.iter().rposition(|&x| x == c) {
                    pl.library.remove(i);
                    "library"
                } else {
                    if let Some(perm) = self.perms.iter_mut().find(|x| {
                        x.card == Some((p as u8, c))
                            && x.owner as usize == p
                            && x.tok == Tok::None
                            && x.commander == 0
                    }) {
                        perm.commander = slot;
                    }
                    continue;
                };
                pl.command.push((c, slot));
                let name = &self.players[p].cards[c as usize].name;
                self.note(|| {
                    format!(
                        "  {} (P{}) -> command zone (from the {}, out of the hand)",
                        name, p, from
                    )
                });
            }
        }
    }

    /// May Aura `aura` be attached to `host` now: its "enchant" type, and no protection
    /// from the Aura's colours (CR 303.4d, 702.16c)?
    pub fn can_enchant(&self, aura: &Perm, host: &Perm) -> bool {
        let c = aura.card.map(|r| self.card(r));
        // ("Enchant creature you control": its controller's; "enchant artifact or non-Aura
        // enchantment": no Aura, as for `aura_host_on_entering`.)
        let (own, non_aura) = c.map_or((false, false), |c| (c.enchant_own, c.enchant_non_aura));
        let want = match c {
            Some(_) if non_aura => T_ARTIFACT | T_ENCHANTMENT,
            Some(c) => c.enchant,
            None => 0,
        };
        let kind = want == 0
            || (want & T_CREATURE != 0 && host.is_creature())
            || host.types & want & !T_CREATURE != 0;
        kind && host.protection & (PROT_ALL | (aura.colors & 0x1f)) == 0
            && (!own || host.ctrl == aura.ctrl)
            && (!non_aura || !host.is(T_AURA))
    }

    /// May the Aura spell `card` of player `p` still enchant `host` as it resolves (CR
    /// 303.4a, 608.3b): its "enchant" type, no protection from its colours (702.16b), and
    /// no shroud, nor hexproof or "hexproof from" its colours under an opponent (702.18,
    /// 702.11).
    pub fn aura_spell_target_legal(&self, p: usize, card: CardRef, host: &Perm) -> bool {
        let c = self.card(card);
        let want = c.enchant;
        let kind = want == 0
            || (want & T_CREATURE != 0 && host.is_creature())
            || host.types & want & !T_CREATURE != 0;
        kind && host.protection & (PROT_ALL | (c.colors & 0x1f)) == 0
            && (!c.enchant_own || host.ctrl as usize == p)
            && (!c.enchant_non_aura || !host.is(T_AURA))
            && !host.has(SHROUD)
            && !(host.ctrl as usize != p
                && (host.has(HEXPROOF) || host.hexproof_from & c.colors != 0))
    }

    /// The name the legend rule compares, for a legendary permanent: its card's (the face
    /// up), also for a token copy; a legendary token's own name (the token its card makes).
    fn legend_name(&self, x: &Perm) -> Option<&'a str> {
        if !x.is(T_LEGENDARY) {
            return None;
        }
        match (x.tok, Self::name_card(x)) {
            (Tok::None | Tok::Creature | Tok::Other, Some(r)) => {
                let c = self.card(r);
                Some(match (&c.back, x.transformed) {
                    (Some(b), true) => b.name.as_str(),
                    _ => c.name.as_str(),
                })
            }
            (Tok::Creature, None) => x
                .tok_src
                .and_then(|r| self.card(r).token.as_deref())
                .map(|t| t.name.as_str()),
            _ => None,
        }
    }

    /// Do permanents `a` and `b` have the same name? Cards and token copies of cards by
    /// the name of the face that is up; other tokens by what they are - a token's name is
    /// its subtypes unless the effect that made it says otherwise (CR 111.4), so two
    /// Treasures or two Goblin tokens share a name, and a token never shares one with a
    /// card it doesn't copy.
    pub fn same_name(&self, a: &Perm, b: &Perm) -> bool {
        let face = |x: &Perm| {
            Self::name_card(x).map(|r| {
                let c = self.card(r);
                match (&c.back, x.transformed) {
                    (Some(back), true) => back.name.as_str(),
                    _ => c.name.as_str(),
                }
            })
        };
        match (face(a), face(b)) {
            (Some(x), Some(y)) => x == y,
            (None, None) => a.tok == b.tok && a.subtypes == b.subtypes,
            _ => false,
        }
    }

    /// The card whose name a permanent has: the card it copies, unless the copy keeps its
    /// own name ("except his name is ~").
    pub(crate) fn name_card(x: &Perm) -> Option<CardRef> {
        match &x.copy_back {
            Some(b) if b.keep_name => b.card,
            _ => x.card,
        }
    }

    /// Permanent `i` becomes a copy of card `model` (its front face, or its back face if
    /// `back`): the copiable values of CR 707.2 - name, mana value, colours, types and
    /// subtypes, printed power and toughness, keywords and abilities - not its counters or
    /// other effects on it. A copy of a copy copies what that one copies (CR 707.3): pass
    /// its `card`. Exceptions ("except it isn't legendary") are the caller's, made after
    /// this. `ends` says when it goes back to its own values (`end_copy`).
    pub fn become_copy(&mut self, i: usize, model: CardRef, back: bool, ends: CopyEnds, keep_name: bool) {
        let c = self.card(model);
        let back = back && c.back.is_some();
        let subtypes = if c.changeling {
            CHANGELING_TYPES.iter().map(|s| s.to_string()).collect()
        } else {
            c.subtypes.clone()
        };
        let (types, colors, p, t, kw, mv) = (c.types, c.colors, c.power, c.toughness, c.kw, c.mv);
        let x = &mut self.perms[i];
        if x.copy_back.is_none() {
            x.copy_back = Some(Box::new(CopyBack {
                card: x.card,
                types: x.types,
                subtypes: x.subtypes.clone(),
                colors: x.colors,
                base_p: x.base_p,
                base_t: x.base_t,
                kw: x.kw,
                mv: x.mv,
                transformed: x.transformed,
                tok: x.tok,
                tok_src: x.tok_src,
                keep_name,
                ends,
            }));
        } else if let Some(b) = x.copy_back.as_mut() {
            // A newer copy effect replaces the older one (CR 613.7: the later timestamp).
            b.keep_name = keep_name;
            b.ends = ends;
        }
        x.card = Some(model);
        x.transformed = back;
        // (An Equipment token's own bonus isn't the card's.)
        if matches!(x.tok, Tok::Equip(..)) {
            x.tok = Tok::Other;
        }
        // (A token keeps being a token.)
        x.types = types | (x.types & T_TOKEN);
        x.subtypes = subtypes;
        x.colors = colors;
        x.base_p = p;
        x.base_t = t;
        x.kw = kw;
        x.mv = mv;
        self.recalc();
    }

    /// Permanent `i`'s copy effect ends: it is its own card again.
    pub fn end_copy(&mut self, i: usize) {
        let Some(b) = self.perms[i].copy_back.take() else {
            return;
        };
        let x = &mut self.perms[i];
        x.card = b.card;
        x.types = b.types;
        x.subtypes = b.subtypes;
        x.colors = b.colors;
        x.base_p = b.base_p;
        x.base_t = b.base_t;
        x.kw = b.kw;
        x.mv = b.mv;
        x.transformed = b.transformed;
        x.tok = b.tok;
        x.tok_src = b.tok_src;
        self.recalc();
    }

    /// Permanent `i` becomes a copy of token `m`, which copies no card (CR 707.2, 111.4).
    pub(crate) fn become_item_copy(&mut self, i: usize, m: &Perm, ends: CopyEnds) {
        let x = &mut self.perms[i];
        if x.copy_back.is_none() {
            x.copy_back = Some(Box::new(CopyBack {
                card: x.card,
                types: x.types,
                subtypes: x.subtypes.clone(),
                colors: x.colors,
                base_p: x.base_p,
                base_t: x.base_t,
                kw: x.kw,
                mv: x.mv,
                transformed: x.transformed,
                tok: x.tok,
                tok_src: x.tok_src,
                keep_name: false,
                ends,
            }));
        }
        (x.card, x.tok, x.tok_src, x.transformed) = (None, m.tok, m.tok_src, false);
        x.types = m.types & !T_TOKEN | x.types & T_TOKEN;
        x.subtypes = m.subtypes.clone();
        (x.colors, x.base_p, x.base_t, x.kw, x.mv) = (m.colors, m.base_p, m.base_t, m.kw, m.mv);
        self.recalc();
    }

    /// Ends the copy effects whose end `f` picks.
    pub fn end_copies(&mut self, f: impl Fn(CopyEnds) -> bool) {
        let ids: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| x.copy_back.as_ref().is_some_and(|b| f(b.ends)))
            .map(|x| x.id)
            .collect();
        for id in ids {
            if let Some(i) = self.idx(id) {
                self.end_copy(i);
            }
        }
    }

    /// The legend rule (CR 704.5j): a player controlling two or more legendary permanents
    /// with the same name chooses one; the others go to the graveyard (not destroyed). The
    /// bot keeps its commander, else one that isn't sacrificed at end of turn, else the one
    /// with the most counters and attachments, else the newest. Returns the ones that go
    /// (`sba` puts them into the graveyard with everything else that check finds).
    fn legend_rule(&mut self) -> Vec<u32> {
        // (Nearly always no two legends of a player share a name: seen without a list each.)
        let mut names: smallvec::SmallVec<[(u8, &'a str); 16]> = smallvec::SmallVec::new();
        let twice = self.perms.iter().any(|x| {
            self.legend_name(x).is_some_and(|name| {
                let met = names.contains(&(x.ctrl, name));
                names.push((x.ctrl, name));
                met
            })
        });
        if !twice {
            return Vec::new();
        }
        let mut groups: Vec<(u8, &'a str, Vec<usize>)> = Vec::new();
        for (i, x) in self.perms.iter().enumerate() {
            let Some(name) = self.legend_name(x) else {
                continue;
            };
            match groups.iter_mut().find(|g| g.0 == x.ctrl && g.1 == name) {
                Some(g) => g.2.push(i),
                None => groups.push((x.ctrl, name, vec![i])),
            }
        }
        let mut going: Vec<u32> = Vec::new();
        for (ctrl, name, cands) in groups.into_iter().filter(|g| g.2.len() > 1) {
            let score = |i: usize| {
                let x = &self.perms[i];
                let attached = self
                    .perms
                    .iter()
                    .filter(|y| y.attached == Some(x.id))
                    .count();
                let counters = x.counters.unsigned_abs() as usize
                    + x.other_counters.max(0) as usize
                    + x.loyalty.max(0) as usize
                    + x.shield as usize;
                // (A copy that's sacrificed at end of turn anyway goes first: Electroduplicate.)
                (x.commander > 0, !x.sac_at_end, counters + attached, x.id)
            };
            let bot = cands.iter().copied().max_by_key(|&i| score(i));
            let keep = self
                .h_pick(
                    ctrl as usize,
                    &cands,
                    &format!("Legend rule: which {} do you keep?", name),
                    bot,
                    false,
                )
                .or(bot);
            going.extend(
                cands
                    .iter()
                    .filter(|&&i| Some(i) != keep)
                    .map(|&i| self.perms[i].id),
            );
        }
        going
    }

    /// Commanders in a graveyard or exile (`PlayerExtra::commander_away`): put there since
    /// the last check, the owner may move each to the command zone (CR 903.9a) - the player
    /// at the table is asked; the bot moves it unless it is coming back by itself (exiled
    /// "until ~ leaves the battlefield", a delayed return, a waiting trigger returning it).
    /// One that has moved on is followed: onto the battlefield it is the commander, into the
    /// hand it is tracked there, into the library it goes to the command zone instead. True
    /// if one went to the command zone.
    fn commanders_away(&mut self) -> bool {
        let mut moved = false;
        for p in 0..self.players.len() {
            let mut k = 0;
            while k < self.players[p].px.commander_away.len() {
                let (c, slot, decided) = self.players[p].px.commander_away[k];
                let pl = &self.players[p];
                if !pl.alive {
                    self.players[p].px.commander_away.remove(k);
                    continue;
                }
                let in_gy = pl.graveyard.contains(&c);
                let on_adventure = pl.adventure.contains(&c);
                if in_gy || on_adventure || pl.exile.contains(&c) {
                    if decided {
                        k += 1;
                        continue;
                    }
                    let name = &pl.cards[c as usize].name;
                    let card = (p as u8, c);
                    // (On an Adventure it can be cast from exile, without the tax.)
                    let returns = on_adventure
                        || self.perms.iter().any(|x| x.holding.contains(&(p as u8, card)))
                        || self.ext.delayed.iter().any(|d| {
                            matches!(d, Delayed::Return { owner, card: dc, ctrl, from_graveyard, .. }
                                if *owner as usize == p && *dc == c && *ctrl as usize == p
                                    && *from_graveyard == in_gy)
                        })
                        || in_gy
                            && self.pending.iter().any(|pend| {
                                pend.snapshot.as_ref().is_some_and(|s| {
                                    s.card == Some(card) && s.owner as usize == p
                                }) && self.pending_ability(pend).is_some_and(|a| {
                                    has!(a.text, "return")
                                        && has!(a.text, "to the battlefield")
                                })
                            });
                    let zone = if in_gy { "graveyard" } else { "exile" };
                    let to_command = self.h_yes(
                        p,
                        &format!(
                            "{} is in your {}: put it into the command zone? (No: it stays)",
                            name, zone
                        ),
                        !returns,
                    );
                    if !to_command {
                        self.players[p].px.commander_away[k].2 = true;
                        k += 1;
                        continue;
                    }
                    self.players[p].px.commander_away.remove(k);
                    let pl = &mut self.players[p];
                    if in_gy {
                        if let Some(i) = pl.graveyard.iter().rposition(|&x| x == c) {
                            pl.graveyard.remove(i);
                        }
                        pl.recast.retain(|&x| x != c);
                    } else if on_adventure {
                        pl.adventure.retain(|&x| x != c);
                    } else if let Some(i) = pl.exile.iter().rposition(|&x| x == c) {
                        pl.exile.remove(i);
                    }
                    pl.command.push((c, slot));
                    let name = &self.players[p].cards[c as usize].name;
                    self.note(|| {
                        format!("  {} (P{}) -> command zone (from the {})", name, p, zone)
                    });
                    moved = true;
                    continue;
                }
                self.players[p].px.commander_away.remove(k);
                let pl = &mut self.players[p];
                if pl.hand.contains(&c) {
                    if !pl.px.commander_in_hand.iter().any(|x| x.0 == c) {
                        pl.px.commander_in_hand.push((c, slot));
                    }
                } else if let Some(i) = pl.library.iter().rposition(|&x| x == c) {
                    pl.library.remove(i);
                    pl.command.push((c, slot));
                    moved = true;
                } else if let Some(x) = self.perms.iter_mut().find(|x| {
                    x.card == Some((p as u8, c)) && x.owner as usize == p && x.tok == Tok::None
                }) {
                    if x.commander == 0 {
                        x.commander = slot;
                    }
                }
            }
        }
        moved
    }

    /// Performs state-based actions until none apply; true if any was performed.
    /// Each pass checks every condition on the same game state first, then performs all the
    /// actions found at the same time, as one event (CR 704.3): the players who lose, the
    /// legend rule, Sagas, lethal damage, 0 toughness, 0 loyalty and Auras leave together,
    /// so "whenever another creature dies" on one sees the others and "one or more"
    /// triggers once. What those actions bring about is found by the next pass.
    ///
    /// When neither the battlefield nor the players were touched since a check that found
    /// nothing, no trigger is waiting or resolving, and `recalc` has nothing to do, the check
    /// would find nothing again, and it is skipped (design 4.1, R1). Debug builds run it anyway
    /// and assert that it finds nothing.
    pub fn sba(&mut self) -> bool {
        self.exiled_castables();
        let mut recalced = false;
        if self.sba_quiet() {
            self.recalc();
            recalced = true;
            if self.recalc_state.skipped && self.sba_quiet() {
                #[cfg(test)]
                SBA_SKIPS.with(|n| n.set(n.get() + 1));
                if cfg!(any(debug_assertions, feature = "verify-recalc")) {
                    let found = self.sba_check(true);
                    assert!(!found, "state-based actions skipped a check that finds something");
                    return false;
                }
                if self.stats.is_some() {
                    self.audit_eliminations();
                }
                return false;
            }
        }
        self.sba_check(recalced)
    }

    /// Nothing `sba` reads was touched since its last check found nothing.
    /// (The players' mark covers the player values the checks read, such as life and poison:
    /// a change to one makes `recalc` run only on a board that reads it.)
    #[inline]
    fn sba_quiet(&self) -> bool {
        !self.perms.touched_since_sba()
            && !self.players.touched_since_sba()
            && self.pending.is_empty()
            && self.ext.resolving.is_empty()
    }

    /// The checks of `sba`; `recalced`: `recalc` was just called.
    fn sba_check(&mut self, mut recalced: bool) -> bool {
        self.commanders_left_hand();
        let mut any = false;
        let mut checks = 0;
        loop {
            checks += 1;
            // A loop nobody can stop is a draw (CR 104.4b, 733.4): two players' Heads of the Hunt
            // keep making each other Wolves that two M.O.D.O.K.s shrink to 0/0. (Known gap: a Wolf
            // is made at once here, not by a trigger, so a trigger on it entering, as of Impact
            // Tremors, waits for the end of the loop instead of winning the game.)
            if checks == ENDLESS && self.alive_count() > 0 {
                self.note(|| "Nobody can stop this loop: the game is a draw".into());
                for p in self.players.iter_mut() {
                    p.alive = false;
                }
            }
            if !recalced {
                self.recalc();
            }
            recalced = false;
            let mut changed = self.commanders_away();
            // ---- The checks, all on this state.
            // Players at 0 life, with ten poison counters, 21 commander damage, or who drew
            // from an empty library (CR 704.5a-c, 903.10a).
            let mut losers: Vec<usize> = Vec::new();
            for p in 0..self.players.len() {
                let decked = std::mem::take(&mut self.players[p].px.drew_from_empty);
                let pl = &self.players[p];
                if pl.alive
                    && (decked
                        || pl.life <= 0
                            && self.statics(p, None, "you don't lose the game for having 0 or less life") == 0
                        || pl.poison >= 10
                        || pl.cmd_damage.iter().any(|d| d.iter().any(|&x| x >= 21)))
                    && !self.cant_lose(p)
                    // (The last player left has won already, CR 104.2a: what a permanent that
                    // died in the same check held off no longer matters.)
                    && (self.alive_count() > 1 || self.players.len() == 1)
                {
                    losers.push(p);
                }
            }
            if self.ext.later.on {
                self.mbc_engines();
            }
            let legends = self.legend_rule();
            // (The searches below for one card type each are left out when no permanent has it.)
            let types = self.perms.iter().fold(0, |m, x| m | x.types);
            let having = |t: u16| if types & t != 0 { &self.perms[..] } else { &[] };
            // An Equipment that is also a creature can't equip a creature (CR 301.5c -
            // Ultron's 2/2 token copy of an Equipment); one attached to something that isn't
            // a creature, or that has protection from it: both become unattached and stay
            // (CR 704.5n).
            let loose: Vec<usize> = having(T_EQUIPMENT)
                .iter()
                .enumerate()
                .filter(|(_, x)| {
                    x.is(T_EQUIPMENT)
                        && x.attached.is_some_and(|a| {
                            x.is_creature()
                                || !x.is(T_AURA)
                                    && self.perms.iter().any(|y| {
                                        y.id == a
                                            && (!y.is_creature()
                                                || y.protection & (PROT_ALL | (x.colors & 0x1f))
                                                    != 0)
                                    })
                        })
                })
                .map(|(k, _)| k)
                .collect();
            // A Saga with as many lore counters as its last chapter number is sacrificed,
            // unless one of its chapter abilities is still waiting or resolving (CR 715.4).
            let sagas: Vec<u32> = having(T_SAGA)
                .iter()
                .filter(|x| {
                    x.is(T_SAGA)
                        && x.card.is_some_and(|r| {
                            let ch = self.card(r).chapters as i16;
                            ch > 0 && x.other_counters >= ch
                        })
                        && !self.ext.resolving.contains(&x.id)
                        && !self.pending.iter().any(|p| {
                            p.source == Some(x.id)
                                && self
                                    .pending_ability(p)
                                    .is_some_and(|a| matches!(a.trig, Trig::Chapter(_)))
                        })
                })
                .map(|x| x.id)
                .collect();
            let dead: Vec<u32> = self
                .perms
                .iter()
                .filter(|x| {
                    (x.is_creature()
                        && (x.t <= 0
                            || (!x.has(INDESTRUCTIBLE)
                                && (x.damage >= x.t || x.deathtouched && x.damage > 0))))
                        || (x.is(T_PLANESWALKER)
                            && x.loyalty <= 0
                            && self.rules[x.ctrl as usize % 8] & R_WALKERS_STAY == 0)
                        // An Aura on nothing, or on something it can't enchant now
                        // (CR 704.5m).
                        || (x.is(T_AURA)
                            && !(self.ext.later.on && self.on_a_player(x.id))
                            && x.attached.is_none_or(|a| {
                                !self.perms.iter().any(|y| y.id == a && self.can_enchant(x, y))
                            }))
                })
                .map(|x| x.id)
                .filter(|id| !legends.contains(id) && !sagas.contains(id))
                .collect();
            // Deathtouch damage counts only the first time it is looked at: an indestructible
            // creature that loses that later isn't destroyed by it (CR 704.5h, "since the last
            // time state-based actions were checked").
            if self.perms.iter().any(|x| x.deathtouched && !dead.contains(&x.id)) {
                for x in self.perms.iter_mut().filter(|x| !dead.contains(&x.id)) {
                    x.deathtouched = false;
                }
            }
            // ---- The actions, at the same time.
            for &p in &losers {
                self.players[p].alive = false;
                changed = true;
            }
            for k in loose {
                self.perms[k].attached = None;
                changed = true;
            }
            let mut going: Vec<u32> = legends.clone();
            going.extend(sagas.iter().copied());
            changed |= !going.is_empty();
            for id in dead {
                let Some(i) = self.idx(id) else { continue };
                let x = &self.perms[i];
                // Destroyed by lethal damage or deathtouch (not 0 toughness): regeneration can
                // replace it (CR 701.19, 704.5g-h). A shield counter can't: it only stops
                // damage and destruction by an effect (CR 122.1c).
                let destroyed = x.is_creature() && x.t > 0;
                if !(destroyed && (self.regenerates(i) || self.heals_instead(i))) {
                    going.push(id);
                }
                changed = true;
            }
            // What belongs to a player who lost isn't put into a graveyard: it leaves the
            // game with them (below).
            going.retain(|&id| {
                self.idx(id)
                    .is_some_and(|i| !losers.contains(&(self.perms[i].owner as usize)))
            });
            // They all go at once: "whenever another creature dies" on one of them sees the
            // others (CR 603.10a) - the deaths are announced while all are still here, and
            // "whenever one or more creatures die" triggers once for them all.
            self.leave_together(&going, |g, i| {
                let id = g.perms[i].id;
                if legends.contains(&id) {
                    g.leave_why = super::audit::LeaveWhy::LegendRule;
                    g.leave(i, Zone::Graveyard, true);
                } else if sagas.contains(&id) {
                    g.sacrifice(i);
                } else {
                    g.leave_why = super::audit::LeaveWhy::Sba;
                    g.leave(i, Zone::Graveyard, true);
                }
            });
            for p in 0..self.players.len() {
                if !self.players[p].alive {
                    if !self.ext.later.phased.is_empty() {
                        self.phased_player_left(p);
                    }
                    if self.ext.later.on {
                        self.mbc_lost(p);
                    }
                    // A player who leaves takes what they own with them, and the effects that
                    // give them control of something end: it goes back to whoever controls it
                    // without them. What they still control then (a creature they put onto the
                    // battlefield from another's graveyard) is exiled - CR 800.4a. Leaving the
                    // battlefield the usual way, cards exiled "until ~ leaves the battlefield"
                    // by their permanents come back.
                    if self.ext.control.iter().any(|f| f.ctrl as usize == p) {
                        self.end_control(|f| f.ctrl as usize == p);
                        changed = true;
                    }
                    let exiled = self.players[p].exile.len();
                    while let Some(i) = self.perms.iter().position(|x| x.owner as usize == p) {
                        self.leave_why = super::audit::LeaveWhy::PlayerLeft;
                        self.leave(i, Zone::Exile, true);
                        changed = true;
                    }
                    while let Some(i) = self.perms.iter().position(|x| x.ctrl as usize == p) {
                        self.leave_why = super::audit::LeaveWhy::PlayerLeft;
                        self.leave(i, Zone::Exile, true);
                        changed = true;
                    }
                    // (They left the game, not to exile.)
                    self.players[p].exile.truncate(exiled);
                    // (Their exiled cards that would come back stay out with them.)
                    self.pending.retain(|x| x.ctrl as usize != p);
                }
            }
            if !changed {
                // This state is checked and settled: until something touches it, the next
                // check can be skipped (`sba_quiet`).
                if self.pending.is_empty() && self.ext.resolving.is_empty() {
                    self.perms.clear_sba_touch();
                    self.players.clear_sba_touch();
                }
                break;
            }
            any = true;
        }
        if self.stats.is_some() {
            self.audit_eliminations();
        }
        any
    }

    /// Lands `p` may play this turn: one, plus "you may play an additional land on each of
    /// your turns" permanents and one-off extra drops.
    pub fn land_drops(&self, p: usize) -> u8 {
        let statics = self
            .perms
            .iter()
            .enumerate()
            .filter(|(_, x)| x.ctrl as usize == p)
            .filter(|(i, x)| {
                self.abilities_of(x).iter().any(|a| {
                    matches!(a.trig, Trig::Static)
                        && has!(a.text, "play an additional land on each of your turns")
                        && self.cond_holds(&a.cond, p, Some(*i))
                })
            })
            .count() as u8;
        1 + statics + self.players[p].extra_lands
    }

    /// May player `p` still play a land this turn (`land_drops`)?
    pub(crate) fn land_left(&self, p: usize) -> bool {
        let pl = &self.players[p];
        // (Everybody has one: the permanents that give more are looked for only after it.)
        pl.lands_played < 1 + pl.extra_lands || pl.lands_played < self.land_drops(p)
    }

    /// "You can't lose the game" (Herald of Eternal Dawn).
    pub fn cant_lose(&self, p: usize) -> bool {
        self.perms
            .iter()
            .any(|x| x.ctrl as usize == p && self.perm_rules(x) & R_CANT_LOSE != 0)
    }

    /// Does player `p` control a permanent (other than `not`) with a static ability of this
    /// wording whose condition holds?
    /// "You have hexproof" (Crystal Barricade), "you and other Heroes you control have
    /// hexproof" (Captain America, Super-Soldier, while he has a shield counter): opponents
    /// can't target this player.
    pub fn player_hexproof(&self, p: usize) -> bool {
        self.ext.later.shielded & 1 << (p % 8) != 0 || self.controls_static(p, None, |t| {
            has!(t, "you have hexproof") || has!(t, "you and ") && has!(t, "have hexproof")
        })
    }

    pub fn controls_static(&self, p: usize, not: Option<u32>, f: impl Fn(&AbText) -> bool) -> bool {
        self.perms.iter().enumerate().any(|(i, x)| {
            x.ctrl as usize == p
                && Some(x.id) != not
                && self.abilities_of(x).iter().any(|a| {
                    matches!(a.trig, Trig::Static)
                        && f(&a.text)
                        && self.cond_holds(&a.cond, p, Some(i))
                })
        })
    }

    /// "Lands you control enter untapped" (Warp Speed): is permanent `i`, just entering, such
    /// a land? Also one that an effect puts onto the battlefield tapped: its controller
    /// applies the replacement effects in the order they like (CR 616.1).
    pub(crate) fn lands_enter_untapped(&self, i: usize) -> bool {
        let x = &self.perms[i];
        x.is(T_LAND)
            && self.controls_static(x.ctrl as usize, None, |t| has!(t, "lands you control enter untapped"))
    }

    /// Player `p`'s maximum hand size (CR 402.2): seven, changed by "you have no maximum hand
    /// size" (Ms. Marvel, Thought Vessel, Finale of Revelation), "your maximum hand size is
    /// ten" (The Ten Rings) and "... is five" (Necrodominance), applied in timestamp order
    /// (CR 613.7): the latest effect decides.
    pub fn max_hand_size(&self, p: usize) -> usize {
        let mut best: Option<(u32, usize)> = None;
        let mut take = |ts: u32, size: usize| {
            if best.is_none_or(|(t, _)| ts >= t) {
                best = Some((ts, size));
            }
        };
        if self.ext.later.any_hand & 1 << (p % 8) != 0 {
            take(u32::MAX, usize::MAX);
        }
        if self.players[p].px.no_max_hand != 0 {
            take(self.players[p].px.no_max_hand, usize::MAX);
        }
        for (i, x) in self.perms.iter().enumerate() {
            if x.ctrl as usize != p {
                continue;
            }
            for a in self.abilities_of(x).iter() {
                if !matches!(a.trig, Trig::Static) || !self.cond_holds(&a.cond, p, Some(i)) {
                    continue;
                }
                let size = if has!(a.text, "no maximum hand size") {
                    usize::MAX
                } else if has!(a.text, "maximum hand size is ten") {
                    10
                } else if has!(a.text, "maximum hand size is five") {
                    5
                } else {
                    continue;
                };
                take(x.timestamp, size);
            }
        }
        best.map_or(7, |(_, s)| s)
    }

    /// Turn bookkeeping for `GameExtra` / `PlayerExtra` at the start of a turn.
    pub fn begin_turn_extra(&mut self) {
        self.ext.turn_no += 1;
        self.ext.effect_serial = self.ext.effect_serial.wrapping_add(1);
        self.ext.discard_seen.clear();
        self.ext.unresolved.clear();
        self.ext.later.life_lost = [0; 8];
        self.ext.later.returned = 0;
        self.ext.later.ship_entered = 0;
        self.ext.later.any_hand &= !(1 << (self.active % 8));
        // Echo copies an ability on the stack: at most one that resolved this turn, never
        // one from an earlier turn.
        for pl in self.players.iter_mut() {
            pl.last_ability = None;
            pl.last_artifact_ability = None;
        }
        self.ext.resolutions.clear();
        for pl in self.players.iter_mut() {
            pl.px.noncombat_damaged_last_turn = pl.px.noncombat_damaged_turn;
            pl.px.noncombat_damaged_turn = false;
            pl.px.milled_turn = 0;
            pl.px.dilemmas_turn = 0;
            pl.px.entered_types = 0;
            pl.px.hero_turn = false;
            pl.px.gy_start = pl.graveyard.clone();
        }
        if self.perms.iter().any(|x| x.countered_turn) {
            for x in self.perms.iter_mut() {
                x.countered_turn = false;
            }
        }
    }

    /// Graveyard slots of player `p` holding cards put there this turn.
    pub fn new_in_graveyard(&self, p: usize) -> Vec<usize> {
        let pl = &self.players[p];
        let mut old = pl.px.gy_start.clone();
        let mut out = Vec::new();
        for (k, c) in pl.graveyard.iter().enumerate() {
            match old.iter().position(|x| x == c) {
                Some(j) => {
                    old.remove(j);
                }
                None => out.push(k),
            }
        }
        out
    }

    /// The creature card put into a graveyard this turn that is worth the most (owner, place):
    /// what Abyssal Harvester exiles.
    pub fn fresh_creature_card(&self) -> Option<(usize, usize)> {
        self.fresh_creature_cards().into_iter().max_by(|a, b| {
            let v = |e: &(usize, usize)| {
                let pl = &self.players[e.0];
                pl.cards[pl.graveyard[e.1] as usize].value
            };
            v(a).total_cmp(&v(b))
        })
    }

    /// Every creature card put into a graveyard this turn (owner, place).
    pub fn fresh_creature_cards(&self) -> Vec<(usize, usize)> {
        (0..self.players.len())
            .flat_map(|o| self.new_in_graveyard(o).into_iter().map(move |k| (o, k)))
            .filter(|&(o, k)| {
                let pl = &self.players[o];
                pl.cards[pl.graveyard[k] as usize].is(T_CREATURE)
            })
            .collect()
    }

    pub fn alive_count(&self) -> usize {
        self.players.iter().filter(|p| p.alive).count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Zone {
    Graveyard,
    Exile,
    Hand,
    /// true = top.
    Library(bool),
}
