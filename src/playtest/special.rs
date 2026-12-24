//! Effects no other card shares, played by code of their own. The reader recognises the
//! whole wording (`find`) and makes it one `Effect::Rule` whose label starts with
//! "special: "; `Game::special` plays it.

use super::ai;
use super::compile::*;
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
    /// A permanent: what it may be ("creature an opponent controls"), and whether it's done
    /// to an opponent's.
    Perm(&'static str, bool),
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
    sp(
        "exile cards from the top of your library until you exile a nonland card. you may play that card this turn",
        "special: play your next nonland card this turn",
        Aim::None,
        1.2,
    ),
    // (A step of `restate`: "then discard a card unless ...".)
    sp("you discard one card", "special: discard a card", Aim::None, -0.7),
    sp(
        "target opponent exiles cards from the top of their library until they exile a nonland card. you may cast that card without paying its mana cost",
        "special: cast an opponent's next nonland card",
        Aim::Player,
        3.0,
    ),
    sp(
        "exile target creature card with mana value 3 or less from your graveyard. create a token that's a copy of it. that token gains haste. sacrifice it at the beginning of the next end step",
        "special: a hasty copy from the graveyard",
        Aim::Card,
        1.5,
    ),
    sp(
        "put two charge counters on target spacecraft",
        "special: two charge counters",
        Aim::Perm("spacecraft", false),
        0.8,
    ),
];

/// Lines that change a rule for as long as the permanent is on the battlefield, asked for by
/// their words where the rule applies (`Game::controls_static`).
const STATICS: &[&str] = &[
    "lands you control enter untapped",
];
const STATIC: Special = Special {
    text: "",
    label: "special: static",
    aim: Aim::None,
    asks: true,
    value: 0.5,
};

/// The special effect worded `body`.
pub fn find(body: &str) -> Option<&'static Special> {
    let body = body.trim();
    let body = body.strip_suffix(" activate only as a sorcery.").unwrap_or(body);
    let body = body.trim_end_matches('.');
    if STATICS.contains(&body) {
        return Some(&STATIC);
    }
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
    if label == STATIC.label {
        return Some(None);
    }
    let k = SPECIALS.iter().position(|s| s.label == label)?;
    let held = HELD.get_or_init(|| {
        SPECIALS
            .iter()
            .map(|s| match s.aim {
                Aim::Perm(t, _) => crate::abilities::read_target(t, false),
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

/// What the special effect `label` targets on the battlefield, and whether it's harmful.
fn held_target(label: &str) -> Option<(&'static Target, bool)> {
    let effect = [crate::abilities::Effect::Rule(label.to_string())];
    match slot_of(&effect)?? {
        (SlotKind::Perm, t, harmful) => Some((t, harmful)),
        _ => None,
    }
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
            SlotKind::Card => !self.special_cards(p, &a.effects).is_empty(),
            _ => true,
        }
    }

    /// The cards in graveyards (whose, place) a special effect of player `p` may target.
    fn special_cards(&self, p: usize, effects: &[crate::abilities::Effect]) -> Vec<(usize, usize)> {
        let [crate::abilities::Effect::Rule(label)] = effects else {
            return Vec::new();
        };
        self.special_card_choices(p, label)
    }

    fn special_card_choices(&self, me: usize, label: &str) -> Vec<(usize, usize)> {
        let ok = |o: usize, c: &SimCard| match label {
            "special: a hasty copy from the graveyard" => o == me && c.is(T_CREATURE) && c.mv <= 3,
            _ => false,
        };
        (0..self.players.len())
            .filter(|&o| self.players[o].alive)
            .flat_map(|o| (0..self.players[o].graveyard.len()).map(move |k| (o, k)))
            .filter(|&(o, k)| {
                let pl = &self.players[o];
                ok(o, &pl.cards[pl.graveyard[k] as usize])
            })
            .collect()
    }

    /// The permanent a special effect targets: an opponent's best, or one of ours.
    fn special_perm(&mut self, ctx: &Ctx, label: &str, prompt: &str) -> Option<usize> {
        let (t, harmful) = held_target(label)?;
        let me = ctx.ctrl;
        self.perm_target(ctx, t, |g| {
            let mut cands = g.candidates(ctx, t, harmful);
            if cands.is_empty() {
                cands = g.candidates(ctx, t, !harmful);
            }
            let best = cands.iter().copied().max_by(|&a, &b| {
                ai::perm_value(g, a).total_cmp(&ai::perm_value(g, b))
            });
            if g.is_human(me) {
                let more = g.other_legal_targets(ctx, t, &cands);
                cands.extend(more);
            }
            g.h_pick(me, &cands, prompt, best, false)
        })
    }

    /// Card `r` goes to its owner's exile, and player `p` may play it until then
    /// (`Game::play_until`).
    fn may_play_exiled(&mut self, p: usize, r: CardRef, until: (u32, u8)) {
        self.players[r.0 as usize].exile.push(r.1);
        let name = &self.card(r).name;
        self.note(|| format!("  P{p} may play {name} from exile"));
        self.players[p].playable.push(Playable {
            card: r,
            until,
            own_turn: false,
            pay_life: false,
            needs_type: None,
            free: false,
            needs_src: None,
        });
    }

    /// Player `p` puts `n` charge, quest or like counters on permanent `i`.
    fn put_other_counters(&mut self, i: usize, p: usize, n: i32) {
        let n = self.counters_put(p, false, CounterKind::Other, n);
        self.add_other_counters_raw(i, n as i16);
    }

    /// The card in a graveyard a special effect targets: the one worth most.
    fn special_card(&mut self, ctx: &Ctx, label: &str, prompt: &str) -> Option<(usize, usize)> {
        let me = ctx.ctrl;
        self.grave_target(ctx, |g| {
            let all = g.special_card_choices(me, label);
            let worth = |&(o, k): &(usize, usize)| {
                let pl = &g.players[o];
                pl.cards[pl.graveyard[k] as usize].value
            };
            let best = (0..all.len()).max_by(|&a, &b| worth(&all[a]).total_cmp(&worth(&all[b])));
            g.h_choose(
                me,
                prompt,
                || {
                    all.iter()
                        .map(|&(o, k)| {
                            let pl = &g.players[o];
                            format!("{} (P{o}'s graveyard)", pl.cards[pl.graveyard[k] as usize].name)
                        })
                        .collect()
                },
                best,
                false,
            )
            .and_then(|n| all.get(n).copied())
        })
    }

    /// Player `p`'s cards from the top of the library, exiled until a nonland card is: that
    /// card, taken out of exile again.
    fn exile_until_nonland(&mut self, p: usize) -> Option<u16> {
        while let Some(c) = self.players[p].library.pop() {
            if !self.players[p].cards[c as usize].is(T_LAND) {
                return Some(c);
            }
            self.players[p].exile.push(c);
        }
        None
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
            "special: discard a card" => self.discard(me),
            // The Caretaker.
            "special: cast an opponent's next nonland card" => {
                let Some(o) = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) else {
                    return;
                };
                let Some(c) = self.exile_until_nonland(o) else { return };
                let r = (o as u8, c);
                let name = &self.card(r).name;
                self.note(|| format!("  P{o} exiles {name}"));
                if self.free_cast_legal(me, r)
                    && self.h_yes(me, &format!("Cast {name} for free?"), self.free_cast_useful(me, r))
                {
                    self.cast_foreign(me, r, false);
                } else {
                    self.players[o].exile.push(c);
                }
            }
            // Blastoneuron.
            "special: a hasty copy from the graveyard" => {
                let Some((o, k)) = self.special_card(ctx, label, "Exile and copy which creature card?") else {
                    return;
                };
                let c = self.players[o].graveyard.remove(k);
                self.players[o].exile.push(c);
                self.emit(Ev::LeavesGraveyard, o, None);
                if let Some(i) = self.enter_token_copy(me, (o as u8, c)) {
                    self.perms[i].temp_kw |= HASTE;
                    self.recalc();
                }
            }
            // Exploratory Mission.
            "special: play your next nonland card this turn" => {
                if let Some(c) = self.exile_until_nonland(me) {
                    self.may_play_exiled(me, (me as u8, c), self.play_until(me, false, false));
                }
            }
            // Warp Core.
            "special: two charge counters" => {
                if let Some(i) = self.special_perm(ctx, label, "Two charge counters on which Spacecraft?") {
                    self.put_other_counters(i, me, 2);
                }
            }
            "special: static" => {}
            _ => debug_assert!(false, "no code for {label}"),
        }
    }
}
