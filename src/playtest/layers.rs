//! Continuous effects in layer order (CR 613; design step L1 in
//! research/design/stack_priority_layers.md, section 5).
//!
//! `recalc` collects the effects of static abilities each time it runs (they read the board)
//! as `Effect613` values in `GameExtra::effects`, then applies them layer by layer. So far
//! this covers what `Game::recalc_statics` collects: abilities granted in layer 6, power
//! and toughness defined in 7a and changed in 7c. Layers 1 to 5 and 7b are still applied
//! by the earlier steps of `recalc`; effects from resolved spells and abilities are still
//! fields on the permanent (`temp_*`, `till`) until step L2 stores them here with
//! timestamps.

use super::compile::{
    CANT_BLOCK, NO_COMBAT_DAMAGE_BY, NO_COMBAT_DAMAGE_TO, NO_DAMAGE, NO_DAMAGE_BY, UNBLOCKABLE,
};

/// `KW_*`-style bits that stand for effects rather than abilities ("can't block", "can't be
/// blocked", damage prevention): losing all abilities doesn't take them away (CR 613.1f
/// covers abilities only).
pub const NOT_ABILITIES: u32 =
    CANT_BLOCK | UNBLOCKABLE | NO_DAMAGE | NO_COMBAT_DAMAGE_TO | NO_COMBAT_DAMAGE_BY | NO_DAMAGE_BY;

/// A layer or sublayer (CR 613.1, 613.4). Declared in the order they apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer {
    /// 6: ability-adding and ability-removing effects.
    Abilities,
    /// 7a: characteristic-defining abilities that define power and toughness.
    PtDefine,
    /// 7c: effects that modify power and toughness (counters are applied with the base).
    PtModify,
}

/// What one part of an effect does to the permanent it applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Keyword abilities (`KW_*` bits) it gains.
    Grant(u32),
    /// "Can't block" (and the lock that goes with it) from an Aura or Equipment.
    Lock,
    /// Power and toughness added (negative: subtracted).
    Pt(i16, i16),
}

/// One part of a continuous effect that is not just the printed card (CR 611), applied to
/// one permanent (`on`, an index into `Game::perms` for this `recalc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect613 {
    pub layer: Layer,
    pub on: u32,
    pub change: Change,
    /// The timestamp of the object whose static ability makes it (CR 613.7a), 0 for an
    /// emblem's. A keyword grant older than the permanent's loss of all abilities doesn't
    /// survive it (layer 6 in timestamp order).
    pub ts: u32,
}

/// The parts of one collected static effect, each in its layer: keywords and the lock in
/// layer 6, power and toughness in 7a (`cda`) or 7c. Parts that change nothing are left
/// out.
#[inline]
pub fn push_parts(
    v: &mut Vec<Effect613>,
    on: usize,
    dp: i16,
    dt: i16,
    kw: u32,
    lock: bool,
    cda: bool,
    ts: u32,
) {
    let on = on as u32;
    if kw != 0 {
        v.push(Effect613 {
            layer: Layer::Abilities,
            on,
            change: Change::Grant(kw),
            ts,
        });
    }
    if lock {
        v.push(Effect613 {
            layer: Layer::Abilities,
            on,
            change: Change::Lock,
            ts,
        });
    }
    if dp != 0 || dt != 0 {
        v.push(Effect613 {
            layer: if cda { Layer::PtDefine } else { Layer::PtModify },
            on,
            change: Change::Pt(dp, dt),
            ts,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One collected effect splits into its layers, and a stable sort by layer puts layer 6
    /// first, then 7a, then 7c, keeping the collected order inside each (CR 613.1).
    #[test]
    fn parts_go_to_their_layers_in_order() {
        let mut v = Vec::new();
        push_parts(&mut v, 1, 2, 2, 0, false, false, 0); // +2/+2 (7c)
        push_parts(&mut v, 2, 3, 3, 0, false, true, 0); // CDA 3/3 (7a)
        push_parts(&mut v, 1, 1, 0, 4, true, false, 0); // +1/+0, a keyword, can't block
        push_parts(&mut v, 3, 0, 0, 0, false, false, 0); // nothing: left out
        assert_eq!(v.len(), 5);
        v.sort_by_key(|e| e.layer);
        let got: Vec<(Layer, u32, Change)> = v.iter().map(|e| (e.layer, e.on, e.change)).collect();
        assert_eq!(
            got,
            vec![
                (Layer::Abilities, 1, Change::Grant(4)),
                (Layer::Abilities, 1, Change::Lock),
                (Layer::PtDefine, 2, Change::Pt(3, 3)),
                (Layer::PtModify, 1, Change::Pt(2, 2)),
                (Layer::PtModify, 1, Change::Pt(1, 0)),
            ]
        );
    }
}
