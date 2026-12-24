//! What a card's body and abilities are worth, on one scale: 1 point is about one point of
//! power. Abilities that matter more in 4-player Commander (card draw, removal, repeating
//! engines, effects that hit every opponent) are worth more than ones that don't. The
//! builder's creature score (`creature_points`) weighs the body most, as simulated games
//! measure it, and a creature's value is also compared with what a fair creature of its
//! mana cost gives (`fair_value`).

use crate::abilities::{Ability, Effect, Kind, When, Whose};
use crate::card::Card;

/// Ability points are on the card-points scale (a card drawn = 1.3); this puts them on the
/// body scale: a fair 2-mana "1/1, draw a card when it enters" (Elvish Visionary) and a
/// strong 4-mana "2/2, destroy a creature when it enters" (Ravenous Chupacabra) land where
/// players rate them.
pub const ABILITY_SCALE: f32 = 2.0;

/// What one effect is worth on its own (card points; the board decides the rest).
pub fn effect_value(e: &Effect) -> f32 {
    match e {
        Effect::Destroy(t) | Effect::Exile { target: t, .. } if t.whose != Whose::Yours => {
            if t.mass {
                5.0
            } else if t.restricted {
                2.5
            } else {
                3.5
            }
        }
        // (As a drain of one player: it hits no creature.)
        Effect::Damage { amount, to } if to.kind == Kind::PlayerOrPlaneswalker => amount.value() * 0.5,
        Effect::Damage { amount, to } if to.whose != Whose::Yours => {
            let n = amount.n.min(6) as f32;
            if to.mass { n * 1.2 } else { 0.5 + n * 0.5 }
        }
        Effect::Fight(_) => 2.5,
        Effect::Shrink { amount, to, .. } if to.whose != Whose::Yours => {
            amount.n.min(5) as f32 * if to.mass { 1.0 } else { 0.6 }
        }
        Effect::Bounce(t) if t.whose != Whose::Yours => 1.5,
        Effect::Lock { lasting, .. } => {
            if *lasting {
                3.0
            } else {
                0.7
            }
        }
        Effect::Edict { .. } => 2.5,
        Effect::CounterSpell => 3.0,
        Effect::Draw { amount, you: true } => 1.3 * amount.value(),
        Effect::Loot => 0.6,
        Effect::Discard { opponents: true } => 1.0,
        Effect::Mill { .. } => 0.3,
        Effect::Scry(n) => 0.25 * n.value(),
        Effect::Tokens {
            amount,
            power,
            toughness,
            keywords,
        } => {
            amount.value()
                * (0.3 + (*power + *toughness).max(0) as f32 * 0.4 + keywords.len() as f32 * 0.2)
        }
        Effect::ItemTokens { amount, kind } => {
            amount.value()
                * match kind.as_str() {
                    "treasure" | "clue" => 1.0,
                    "food" | "map" => 0.6,
                    _ => 0.5,
                }
        }
        Effect::PlusCounters { amount, to } => amount.value() * if to.mass { 2.0 } else { 0.8 },
        Effect::Pump {
            power,
            toughness,
            to,
            until_eot,
        } => {
            let base = (*power + *toughness).max(0) as f32;
            match (to.mass, until_eot) {
                (true, false) => base * 1.5,
                (true, true) => base * 0.8,
                (false, false) => base * 0.6,
                (false, true) => base * 0.3,
            }
        }
        Effect::Grant {
            keywords,
            until_eot,
            to,
        } => {
            keywords.len() as f32
                * match (to.mass, until_eot) {
                    (true, false) => 1.5,
                    (true, true) => 0.6,
                    (false, false) => 0.8,
                    (false, true) => 0.3,
                }
        }
        Effect::GainLife(n) => n.value() * 0.12,
        Effect::Drain { amount, each } => amount.value() * if *each { 1.0 } else { 0.5 },
        Effect::AddMana(n) => n.value() * 0.5,
        Effect::FetchLand { battlefield } => {
            if *battlefield {
                1.8
            } else {
                0.8
            }
        }
        Effect::Reanimate => 4.0,
        Effect::Regrowth => 1.8,
        Effect::Recast => 1.5,
        Effect::Untap(_) => 0.5,
        Effect::GainControl(_) => 4.0,
        Effect::Copy => 0.8,
        Effect::Empower(n) => 0.6 * n.value(),
        Effect::Amass(n) => n.value() * 0.9,
        Effect::Goad => 1.0,
        Effect::Proliferate => 1.0,
        Effect::ExtraCombat => 3.0,
        Effect::Blink => 1.5,
        Effect::Tutor => 2.0,
        Effect::FreeSpell => 2.5,
        Effect::Prepared => 1.0,
        Effect::Attach => 0.8,
        Effect::Doubler(_) => 2.0,
        Effect::Fog => 1.0,
        Effect::Dig => 1.0,
        Effect::OtherCounters(_) => 0.3,
        // Drawbacks: Demonic Pact's last mode, pain lands, Phyrexian Arena's life.
        Effect::Rule(r) if r.contains("lose the game") => -12.0,
        Effect::Rule(r) if r == "damage to you" => -0.3,
        Effect::Rule(r) if r.starts_with("you lose ") => {
            -0.15
                * r.split_whitespace()
                    .nth(2)
                    .and_then(|n| n.parse::<f32>().ok())
                    .unwrap_or(1.0)
        }
        Effect::Rule(r) if crate::playtest::special::is(r) => crate::playtest::special::value(r),
        _ => 0.2,
    }
}

/// How many times an ability happens over a typical game, relative to once.
fn times(a: &Ability) -> f32 {
    let w = a.when.first();
    let base = match w {
        Some(When::Spell | When::Enters) => 1.0,
        Some(When::Dies) => 0.6,
        Some(When::Attacks) => 1.5,
        Some(When::CombatDamage) => 1.2,
        Some(When::EachTurn) => 2.2,
        // "Whenever ~ becomes tapped": a creature taps to attack most turns (Hawkeye).
        Some(When::Event(_)) if a.text.contains("whenever ~ becomes tapped") => 1.0 + 1.5 * 0.7,
        Some(When::Event(_)) => 1.0 + 1.5 * a.rate(),
        // `rate` already falls with the ability's mana cost.
        Some(When::Activated(c)) => {
            if c.sacrifice {
                0.8
            } else {
                1.0 + 1.5 * a.rate()
            }
        }
        // Once only, and its mana has to be found (cheaper the turn it enters).
        Some(When::PowerUp(c)) => (0.8 * (1.0 - 0.05 * c.mana as f32)).max(0.4),
        Some(When::Loyalty(_)) => 1.2,
        Some(When::Chapter(_)) => 1.0,
        Some(When::Reflexive) => 0.5,
        // (As often as the ability it is a step of: a trigger, mostly.)
        Some(When::Then) => 1.5,
        Some(When::Static) | None => 1.5,
    };
    let cond = if !a.conditional {
        1.0
    } else if a.text.contains("teamwork") {
        0.7
    } else {
        0.6
    };
    base * cond
}

/// Points for one ability (body scale).
pub fn ability_value(a: &Ability) -> f32 {
    // Mana abilities ({T}: Add ...): ramp, worth about a mana rock however often it's used.
    if matches!(a.when.first(), Some(When::Activated(c)) if c.tap && !c.sacrifice)
        && !a.effects.is_empty()
        && a.effects.iter().all(|e| matches!(e, Effect::AddMana(_)))
    {
        let n: f32 = a
            .effects
            .iter()
            .map(|e| match e {
                Effect::AddMana(n) => n.value(),
                _ => 0.0,
            })
            .sum();
        return 1.5 + 0.8 * (n - 1.0).max(0.0);
    }
    // Bringing back only itself ("return this card from your graveyard") is resilience,
    // not card advantage.
    let only_itself = a.text.contains("this card from your graveyard")
        || a.text.contains("~ from your graveyard");
    // "Each player draws / creates / gains": opponents get the same, so only a small edge
    // is left (Dragon Mage, Arc of Fortune, Howling Mine-style effects).
    // ("At the beginning of each player's upkeep, you create ..." is only yours.)
    let symmetric = a.text.contains("each player ");
    let vals: Vec<f32> = a
        .effects
        .iter()
        .map(|e| match e {
            Effect::Regrowth | Effect::Reanimate | Effect::Recast if only_itself => 0.5,
            // "Destroy target permanent an opponent controls. They create a Treasure token"
            // (Vraska): the opponent's consolation, a small cost.
            Effect::ItemTokens { .. } if a.text.contains(". they create ") => {
                -0.5 * effect_value(e)
            }
            // "Destroy up to one other target creature. Its controller amasses Goblins X"
            // (Azog): the Army goes to the opponent who lost the creature.
            Effect::Amass(_) if a.text.contains("its controller amasses") => -0.5 * effect_value(e),
            Effect::Draw { .. }
            | Effect::Loot
            | Effect::Tokens { .. }
            | Effect::ItemTokens { .. }
            | Effect::GainLife(_)
            | Effect::AddMana(_)
            | Effect::Drain { .. }
            | Effect::Discard { .. }
            | Effect::Edict { .. }
                if symmetric =>
            {
                0.35 * effect_value(e)
            }
            _ => effect_value(e),
        })
        .collect();
    // A modal ability is worth its best mode, but a forced drawback mode still counts.
    let v = if a.modal {
        let mut per: Vec<f32> = Vec::new();
        for (k, v) in vals.iter().enumerate() {
            let m = crate::abilities::mode_of(&a.modes, k);
            if per.len() <= m {
                per.resize(m + 1, 0.0);
            }
            per[m] += v;
        }
        // "You may pay {1} up to three times. When you do, choose up to that many" (Hawkeye's
        // Trick Arrows): several modes each time, each paid for, not just the best one.
        let several = if a.text.contains("up to three times") {
            3
        } else if a.text.contains("up to two times") {
            2
        } else {
            1
        };
        let mut best: Vec<f32> = per.iter().copied().filter(|v| *v > 0.0).collect();
        // A mode the parser leaves to the simulator's rules: "target creature can't block
        // this turn" on an attack trigger takes a key blocker (a flyer) out of the fight.
        if a.text.contains("target creature can't block this turn") {
            best.push(0.8);
        }
        best.sort_by(|x, y| y.partial_cmp(x).unwrap());
        let picked: f32 = if several > 1 {
            best.iter().take(several).map(|v| v * 0.75).sum()
        } else {
            per.iter().copied().fold(0.0, f32::max)
        };
        picked + per.iter().filter(|v| **v < -1.0).sum::<f32>()
    } else {
        vals.iter().sum()
    };
    // Paid by removing counters the card has to build up first (Ramos' five): an occasional
    // burst that also shrinks it, not a repeatable ability.
    let counter_cost = matches!(a.when.first(), Some(When::Activated(c)) if c.other)
        && a.text.contains("remove ")
        && (a.text.contains("counters from ~") || a.text.contains("counters from this"));
    let v = if counter_cost && v > 0.0 { v * 0.35 } else { v };
    // Paid as it resolves: "you may sacrifice another creature. If you do, ..." (Rhovanion
    // Rampager, The Sackville-Bagginses), "you may sacrifice an artifact or discard a
    // nonland card. When you do, ..." (Bullseye). Done only when worth it.
    let v = if v > 0.0 {
        (v - resolution_cost(&a.text)).max(0.0)
    } else {
        v
    };
    v * times(a) * ABILITY_SCALE
}

/// What a "you may <pay>. If/When you do, ..." payment costs (card points): a creature or
/// another permanent sacrificed, or a card discarded where the parser hasn't netted it
/// against a draw already.
fn resolution_cost(text: &str) -> f32 {
    let Some(i) = text.find("you may sacrifice ") else {
        return 0.0;
    };
    let rest = &text[i + "you may sacrifice ".len()..];
    let Some(end) = rest
        .find(". if you do")
        .or_else(|| rest.find(". when you do"))
    else {
        return 0.0;
    };
    let what = &rest[..end];
    if what.contains(" or discard a ") {
        // Netted already when it buys a draw (K'un-Lun Warrior, Vision of Love).
        if rest[end..].contains("draw") {
            0.0
        } else {
            0.8
        }
    } else if what.contains("artifact") {
        // (The cheaper of "another creature or artifact"; a land sacrificed for more lands
        // is read as the net ramp already.)
        0.8
    } else if what.contains("creature") {
        1.5
    } else {
        0.0
    }
}

/// Keywords' worth on a creature with this power and toughness (body scale).
pub fn keyword_value(kw: &str, p: f32, t: f32) -> f32 {
    let k = kw.split([' ', '—', '{']).next().unwrap_or(kw);
    match k {
        "flying" => 0.5 + 0.4 * p,
        "trample" => 0.15 * p,
        "menace" => 0.3 + 0.25 * p,
        "double" => 0.9 * p,
        "first" => 0.3 + 0.2 * p,
        "deathtouch" => (1.4 - 0.15 * p).max(0.6),
        "lifelink" => 0.3 * p,
        "vigilance" => 0.3 + 0.1 * p,
        "haste" => 0.3 + 0.2 * p,
        "reach" => 0.4,
        "hexproof" => 1.0,
        "shroud" => 0.6,
        "ward" => 0.7,
        "indestructible" => 1.5 + 0.1 * (p + t),
        "protection" => 0.6,
        "flash" => 0.5,
        "prowess" => 0.7,
        "fear" | "intimidate" | "skulk" => 0.3 + 0.3 * p,
        "toxic" => 0.6,
        "defender" => -0.8 * p,
        "flanking" => 0.3,
        _ => 0.0,
    }
}

/// Does this effect answer an opponent's permanent (a creature, any target, an artifact...)?
fn answers_permanents(e: &Effect) -> bool {
    let hits = |t: &crate::abilities::Target| {
        t.whose != Whose::Yours
            && !matches!(t.kind, Kind::Player | Kind::PlayerOrPlaneswalker | Kind::Spell | Kind::It)
    };
    match e {
        Effect::Destroy(t) | Effect::Fight(t) | Effect::Bounce(t) | Effect::GainControl(t) => {
            hits(t)
        }
        Effect::Exile { target, .. } => hits(target),
        Effect::Damage { to, .. } | Effect::Shrink { to, .. } => hits(to),
        Effect::Edict { .. } => true,
        _ => false,
    }
}

/// What a fair creature costing `mv` should be worth (body scale): about a vanilla
/// creature one size bigger than its cost, since Commander creatures are expected to do
/// something (a 3-mana 3/3 with no abilities rates a little below fair).
pub fn fair_value(mv: u32) -> f32 {
    if mv == 0 { 1.0 } else { 1.7 * mv as f32 + 1.0 }
}

#[derive(Debug, Clone, Default)]
pub struct CreatureValue {
    pub body: f32,
    pub keywords: f32,
    pub abilities: f32,
    /// The part of `abilities` that answers opponents' permanents (destroy, exile, damage,
    /// -X/-X, fight, steal, bounce): removal on a body.
    pub removal: f32,
    pub total: f32,
    pub fair: f32,
    /// total / fair: 1.0 = fair for its cost.
    pub efficiency: f32,
    /// The biggest contributors, for "why".
    pub parts: Vec<(String, f32)>,
}

/// "*" and "1+*" power/toughness (Tarmogoyf, Lhurgoyf): grows with the game; estimated
/// from the mana cost.
fn stat(v: Option<&str>, mv: u32) -> f32 {
    let v = v.unwrap_or("0");
    let star = (mv as f32 + 1.0).clamp(2.0, 5.0);
    let n = if let Some(base) = v.strip_suffix("+*") {
        base.parse::<f32>().unwrap_or(0.0) + star
    } else if v == "*" {
        star
    } else {
        v.parse::<f32>().unwrap_or(0.0)
    };
    n.max(0.0)
}

/// Rates a creature's body, keywords and abilities against its mana cost.
pub fn creature_value(card: &Card) -> CreatureValue {
    creature_value_in(card, &|_| 1.0)
}

/// `creature_value` with each ability's worth scaled by `gate` (0..1): how much of it the
/// deck can use (an "if equipped" trigger in a deck without Equipment is worth nothing).
pub fn creature_value_in(card: &Card, gate: &dyn Fn(&Ability) -> f32) -> CreatureValue {
    let p = stat(card.power.as_deref(), card.mana_value());
    let t = stat(card.toughness.as_deref(), card.mana_value());
    let parsed = card.parsed();
    let body = p + 0.7 * t;
    let mut parts = vec![(format!("{}/{} body", p, t), body)];
    let mut keywords = 0.0;
    for k in &parsed.keywords {
        let v = keyword_value(k, p, t);
        if v != 0.0 {
            keywords += v;
            parts.push((k.clone(), v));
        }
    }
    let mut abilities = 0.0;
    let mut removal = 0.0;
    // The back face (an Adventure or prepared spell, a transformed side) is extra, but it
    // competes with the front for the same card, so it counts for half.
    let back = parsed.back.iter().flat_map(|b| b.abilities.iter());
    let all = parsed
        .abilities
        .iter()
        .map(|a| (a, 1.0))
        .chain(back.map(|a| (a, 0.5)));
    for (a, share) in all {
        let v = ability_value(a) * share * gate(a);
        if v.abs() >= 0.05 {
            abilities += v;
            if v > 0.0 && a.effects.iter().any(answers_permanents) {
                removal += v;
            }
            let label = a
                .effects
                .iter()
                .map(|e| e.describe())
                .collect::<Vec<_>>()
                .join(", ");
            parts.push((label, v));
        }
    }
    // X costs: count X as 2 when judging the cost.
    let x = card.mana_cost.contains("{X}");
    let mv = card.mana_value() + if x { 2 } else { 0 };
    let total = body + keywords + abilities;
    let fair = fair_value(mv);
    parts.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    CreatureValue {
        body,
        keywords,
        abilities,
        removal,
        total,
        fair,
        efficiency: total / fair,
        parts,
    }
}

/// How much a creature's body counts in `creature_points`, against its keywords (1) and its
/// abilities other than removal (`ABILITY_WEIGHT`). Calibrated on simulated games (80 pool
/// cards, each measured against a vanilla creature in two Thanos decks, 12,000 paired games
/// per card and deck): among creatures, measured worth follows mana value (rank correlation
/// +0.45) and body (+0.29), not ability points (-0.12). A 1/1 with a strong rider rarely
/// beats a big body on a crowded 4-player board.
pub const BODY_WEIGHT: f32 = 2.0;
/// Non-removal ability points count for half (see `BODY_WEIGHT`). Removal on a body
/// (destroy, exile, damage, -X/-X, steal) counts in full: it is removal, which the builder
/// never undervalues (the playtests alone would rate it lower still).
pub const ABILITY_WEIGHT: f32 = 0.5;

/// Score points for a creature (about 1 .. 12): mostly sheer impact - body, keywords and
/// abilities weighted as above - plus a little for efficiency (value for its cost), so a
/// cheap creature with a fair rate isn't left behind entirely. The old shape (mostly
/// efficiency, total/fair) rated a 1-drop with ability points above a 5-mana 5/5; the
/// playtests measure the opposite (pooled rank correlation of builder scores with measured
/// worth +0.07 -> +0.29 from this change alone).
pub fn creature_points(v: &CreatureValue) -> f32 {
    let t = weighted_total(v);
    let fair = v.fair * (BODY_WEIGHT + ABILITY_WEIGHT) / 2.0;
    (0.25 * (t / fair - 1.0)).clamp(-2.0, 3.0) + 0.3 * t
}

/// Body, keywords and abilities with the weights `creature_points` uses.
fn weighted_total(v: &CreatureValue) -> f32 {
    BODY_WEIGHT * v.body + v.keywords + ABILITY_WEIGHT * (v.abilities - v.removal) + v.removal
}

#[cfg(test)]
mod tests {
    use super::*;

    fn creature(cost: &str, pt: (&str, &str), text: &str) -> Card {
        Card {
            name: "Test".into(),
            mana_cost: cost.into(),
            cmc: crate::card::symbols_in(cost)
                .iter()
                .map(|s| s.parse::<f32>().unwrap_or(1.0))
                .sum(),
            type_line: "Creature — Test".into(),
            oracle_text: text.into(),
            power: Some(pt.0.into()),
            toughness: Some(pt.1.into()),
            ..Default::default()
        }
    }

    #[test]
    fn big_bodies_and_removal_lead_the_creature_score() {
        let sentinel = creature_value(&creature("{4}{R}", ("5", "5"), ""));
        let pinger = creature_value(&creature(
            "{R}",
            ("1", "1"),
            "When this creature enters, it deals 1 damage to target creature an opponent controls.",
        ));
        let looter = creature_value(&creature(
            "{1}{R}",
            ("2", "1"),
            "{T}: Draw a card, then discard a card.",
        ));
        let chupa = creature_value(&creature(
            "{2}{B}{B}",
            ("2", "2"),
            "When this creature enters, destroy target creature an opponent controls.",
        ));
        let bear4 = creature_value(&creature("{3}{G}", ("4", "4"), ""));
        // Measured in simulated games: a big body beats a cheap creature's rider.
        assert!(creature_points(&sentinel) > creature_points(&looter) + 2.0);
        assert!(creature_points(&sentinel) > creature_points(&pinger) + 2.0);
        // Removal on a body counts in full: a 4-mana 2/2 that destroys a creature is still
        // rated at least like a vanilla 4/4.
        assert!(chupa.removal > 5.0 && looter.removal == 0.0, "{:?}", chupa);
        assert!(creature_points(&chupa) >= creature_points(&bear4));
    }

    /// Value for its cost (`efficiency`) still credits abilities.
    #[test]
    fn abilities_beat_vanilla_bodies_for_their_cost() {
        let vanilla = creature_value(&creature("{2}{G}", ("3", "3"), ""));
        let flyer = creature_value(&creature("{2}{U}", ("2", "2"), "Flying"));
        let chupa = creature_value(&creature(
            "{2}{B}{B}",
            ("2", "2"),
            "When this creature enters, destroy target creature an opponent controls.",
        ));
        let visionary = creature_value(&creature(
            "{1}{G}",
            ("1", "1"),
            "When this creature enters, draw a card.",
        ));
        assert!(vanilla.efficiency < 1.0, "{:?}", vanilla);
        assert!(chupa.efficiency > 1.2, "{:?}", chupa);
        assert!(visionary.efficiency > 0.85, "{:?}", visionary);
        assert!(creature_points(&chupa) > creature_points(&flyer));
        let wall = creature_value(&creature("{1}{W}", ("0", "4"), "Defender"));
        assert!(wall.efficiency < 0.8);
    }

    /// Hand-checked: what a "you may <pay>. If you do" ability costs, and whose Army an
    /// amass makes.
    #[test]
    fn payments_as_it_resolves_cost_something() {
        let attack = |text: &str| creature_value(&creature("{2}{B}", ("3", "2"), text)).efficiency;
        let free = attack("Whenever this creature attacks, draw a card.");
        let paid = attack(
            "Whenever this creature attacks, you may sacrifice another creature. If you do, draw a card.",
        );
        assert!(paid < free, "{} {}", paid, free);
        assert_eq!(
            resolution_cost("you may sacrifice another creature. if you do, draw a card."),
            1.5
        );
        assert_eq!(
            resolution_cost(
                "you may sacrifice another creature or artifact. if you do, draw a card."
            ),
            0.8
        );
        // Netted against the draw by the parser already (K'un-Lun Warrior).
        assert_eq!(
            resolution_cost(
                "when ~ enters, you may sacrifice an artifact or discard a card. if you do, draw a card."
            ),
            0.0
        );
        // Bullseye: a card for 2 damage.
        assert_eq!(
            resolution_cost(
                "when ~ enters, you may sacrifice an artifact or discard a nonland card. when you do, ~ deals 2 damage to any target."
            ),
            0.8
        );
        // Azog: "its controller amasses Goblins X" - the opponent's Army, a cost.
        let azog = creature(
            "{2}{B}",
            ("1", "3"),
            "When this creature enters, destroy up to one other target creature. Its controller amasses Goblins X, where X is that creature's power.",
        );
        assert!(!azog.parsed().makes_tokens());
    }
}
