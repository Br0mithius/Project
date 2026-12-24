//! Effects no other card shares, played by code of their own. The reader recognises the
//! whole wording (`find`) and makes it one `Effect::Rule` whose label starts with
//! "special: "; `Game::special` plays it.

use super::compile::*;
use super::priority::Step;
use super::resolve::Ctx;
use super::state::*;
use crate::abilities::{Kind, Target, Whose};

/// What a special effect chooses as it goes on the stack.
#[derive(Clone, Copy)]
pub enum Aim {
    /// Nothing.
    None,
    /// A player.
    Player,
    /// A permanent: what it may be, and whether it's done to an opponent's.
    Perm(fn() -> Target, bool),
    /// A card in a graveyard.
    Card,
}

pub struct Special {
    /// The instructions, word for word (lower case, the card's name as "~").
    pub text: &'static str,
    pub label: &'static str,
    pub aim: Aim,
    /// Asks its own "may" (or has none).
    pub asks: bool,
    /// What it's worth, on the scale of `value::effect_value`.
    pub value: f32,
}

const fn sp(text: &'static str, label: &'static str, aim: Aim, value: f32) -> Special {
    Special { text, label, aim, asks: true, value }
}

pub const SPECIALS: &[Special] = &[
    sp(
        "target opponent loses 1 life. that player loses 2 life instead if there are seven or more quest counters on ~",
        "special: 1 life, or 2 with seven quest counters",
        Aim::Player,
        0.5,
    ),
    sp(
        "remove those counters and she deals 2 damage to each opponent",
        "special: counters off, 2 damage to each opponent",
        Aim::None,
        1.5,
    ),
    sp(
        "that player may draw a card. if they do, they can't attack this turn and you put a peace counter on ~",
        "special: a card for not attacking",
        Aim::None,
        1.0,
    ),
];

/// The special effect worded `body`.
pub fn find(body: &str) -> Option<&'static Special> {
    let body = body.trim().trim_end_matches('.');
    SPECIALS.iter().find(|s| s.text == body)
}

fn get(label: &str) -> Option<&'static Special> {
    SPECIALS.iter().find(|s| s.label == label)
}

/// Is `label` one of these?
pub fn is(label: &str) -> bool {
    label.starts_with("special: ")
}

pub fn value(label: &str) -> f32 {
    get(label).map_or(0.2, |s| s.value)
}

/// What an ability with this one effect targets, if it is a special one: `Some(None)` for
/// one that targets nothing.
pub(crate) fn slot_of(effects: &[crate::abilities::Effect]) -> Option<Option<(SlotKind, &'static Target, bool)>> {
    let [crate::abilities::Effect::Rule(label)] = effects else {
        return None;
    };
    if !is(label) {
        return None;
    }
    static HELD: std::sync::OnceLock<Vec<Target>> = std::sync::OnceLock::new();
    let k = SPECIALS.iter().position(|s| s.label == label)?;
    let held = HELD.get_or_init(|| {
        SPECIALS
            .iter()
            .map(|s| match s.aim {
                Aim::Perm(t, _) => t(),
                _ => target(Kind::Player, Whose::Any),
            })
            .collect()
    });
    Some(match SPECIALS[k].aim {
        Aim::None => None,
        Aim::Player => Some((SlotKind::Player, &held[k], true)),
        Aim::Perm(_, harmful) => Some((SlotKind::Perm, &held[k], harmful)),
        Aim::Card => Some((SlotKind::Card, &held[k], false)),
    })
}

/// "Target <kind> <whose>".
fn target(kind: Kind, whose: Whose) -> Target {
    Target {
        kind,
        whose,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: Default::default(),
    }
}

impl<'a> Game<'a> {
    /// Has a special effect (`slot_of`) a legal target (CR 601.2c, 603.3d)?
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn special_target_exists(
        &self,
        p: usize,
        c: Option<&SimCard>,
        src: Option<u32>,
        a: &SimAbility,
        text: &str,
        _effects: &[crate::abilities::Effect],
        slot: Option<(SlotKind, &'static Target, bool)>,
    ) -> bool {
        let Some((kind, t, _)) = slot else {
            return true;
        };
        if text.contains("up to one target") {
            return true;
        }
        match kind {
            SlotKind::Player => self.opponents(p).into_iter().any(|o| !self.player_hexproof(o)),
            SlotKind::Perm => {
                let ctx = self.target_ctx(p, c, src, a, text);
                [true, false].iter().any(|&h| !self.candidates(&ctx, t, h).is_empty())
            }
            _ => true,
        }
    }

    pub(crate) fn special(&mut self, ctx: &Ctx, label: &str) {
        let me = ctx.ctrl;
        let src = self.src_idx(ctx);
        match label {
            // Vengeance Mission.
            "special: 1 life, or 2 with seven quest counters" => {
                let Some(o) = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) else {
                    return;
                };
                let n = src.map_or(0, |i| self.perms[i].other_counters);
                self.lose_life(o, if n >= 7 { 2 } else { 1 });
            }
            // Beckett Mariner.
            "special: counters off, 2 damage to each opponent" => {
                if let Some(i) = src {
                    self.perms[i].other_counters = 0;
                }
                for o in self.opponents(me) {
                    self.hurt_player(ctx, o, 2);
                }
            }
            // Peace in Our Time: the player whose turn it is. (A bot takes the card when it
            // would hardly attack: nothing of its own can, or its best attacker is small.)
            "special: a card for not attacking" => {
                let p = self.active;
                let power: i32 = self
                    .perms
                    .iter()
                    .filter(|x| x.ctrl as usize == p && x.is_creature() && !x.tapped && !x.sick)
                    .map(|x| x.p.max(0) as i32)
                    .sum();
                let bot = power <= 4 || p == me && power <= 8;
                if self.h_yes(p, "Peace in Our Time: draw a card? (You can't attack this turn.)", bot) {
                    self.draw(p, 1);
                    self.players[p].px.no_attack_turn = self.ext.turn_no + 1;
                    if let Some(i) = self.src_idx(ctx) {
                        let n = self.counters_put(me, false, CounterKind::Other, 1);
                        self.add_other_counters_raw(i, n as i16);
                    }
                }
            }
            _ => debug_assert!(false, "no code for {label}"),
        }
        let _ = Step::Main1;
    }
}
