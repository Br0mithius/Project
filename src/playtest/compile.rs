//! Cards as the simulator plays them: costs, types, keywords and abilities, compiled once
//! per deck from the ability parser's reading (`abilities`) plus the rules text for the
//! details the game needs (conditions, phases, costs, which side an Aura helps).

use crate::abilities::{self, Effect, Event, When};
use crate::card::Card;

// Keyword bits.
pub const FLYING: u32 = 1;
pub const REACH: u32 = 1 << 1;
pub const TRAMPLE: u32 = 1 << 2;
pub const MENACE: u32 = 1 << 3;
pub const DEATHTOUCH: u32 = 1 << 4;
pub const LIFELINK: u32 = 1 << 5;
pub const HASTE: u32 = 1 << 6;
pub const FIRST_STRIKE: u32 = 1 << 7;
pub const DOUBLE_STRIKE: u32 = 1 << 8;
pub const VIGILANCE: u32 = 1 << 9;
pub const INDESTRUCTIBLE: u32 = 1 << 10;
pub const HEXPROOF: u32 = 1 << 11;
pub const DEFENDER: u32 = 1 << 12;
pub const UNBLOCKABLE: u32 = 1 << 13;
pub const FLASH: u32 = 1 << 14;
/// In `SimCard::protection` / `Perm::protection`: protection from everything (Progenitus) -
/// colourless sources, blockers and spells too, and its controller's own.
pub const PROT_ALL: u8 = 1 << 5;
pub const PROWESS: u32 = 1 << 15;
pub const FEAR: u32 = 1 << 16;
pub const INTIMIDATE: u32 = 1 << 17;
pub const SKULK: u32 = 1 << 18;
pub const FLANKING: u32 = 1 << 19;
pub const CANT_BLOCK: u32 = 1 << 20;
pub const SHROUD: u32 = 1 << 21;
/// "Prevent all damage that would be dealt to ~" (Black Panther).
pub const NO_DAMAGE: u32 = 1 << 22;
/// "Prevent all combat damage that would be dealt to ~" / "... dealt by ~" (Fog Bank: both).
pub const NO_COMBAT_DAMAGE_TO: u32 = 1 << 23;
pub const NO_COMBAT_DAMAGE_BY: u32 = 1 << 24;
/// "Prevent all damage that would be dealt by ..." (Old Fat Spider Can't See Me): combat
/// damage and any other.
pub const NO_DAMAGE_BY: u32 = 1 << 25;
/// Damage to creatures as -1/-1 counters, to players as poison counters (CR 702.90).
pub const INFECT: u32 = 1 << 26;
/// Damage to creatures as -1/-1 counters (CR 702.80).
pub const WITHER: u32 = 1 << 27;

// Rule-changing statics a permanent has (`SimCard::rules`): what its controller's game
// does differently while it's on the battlefield.
/// "You can't lose the game and your opponents can't win the game" (Herald of Eternal Dawn).
pub const R_CANT_LOSE: u32 = 1;
/// "Artifacts and creatures entering the battlefield don't cause abilities to trigger" (Karn).
pub const R_NO_ETB_TRIGGERS: u32 = 1 << 1;
/// "Creatures you control can attack as though they didn't have defender" (Ghalta).
pub const R_DEFENDERS_ATTACK: u32 = 1 << 2;
/// "Each creature you control with toughness greater than its power assigns combat damage
/// equal to its toughness" (Ghalta the Immovable).
pub const R_TOUGHNESS_DAMAGE: u32 = 1 << 3;
/// "If ~'s power is negative, he assigns combat damage as though his power were positive"
/// (Loot, the Anomaly: only itself).
pub const R_NEGATIVE_POWER: u32 = 1 << 4;
/// "Your opponents can't cast spells during your turn" (Jennifer Walters).
pub const R_OPP_NO_CAST_MY_TURN: u32 = 1 << 5;
/// "You may play lands from your graveyard" (Mole Man; Muldrotha's land).
pub const R_LANDS_FROM_GY: u32 = 1 << 6;
/// "Cast a permanent spell of each permanent type from your graveyard" (Muldrotha).
pub const R_PERMANENTS_FROM_GY: u32 = 1 << 7;
/// "You may cast spells from your hand without paying their mana costs" (Omniscience).
pub const R_FREE_FROM_HAND: u32 = 1 << 8;
/// The same for spells with mana value up to the number of creatures you control
/// (Omnipresence).
pub const R_FREE_BY_CREATURES: u32 = 1 << 9;
/// "You may cast spells as though they had flash" (High Fae Trickster).
pub const R_FLASH_SPELLS: u32 = 1 << 10;
/// "During your turn, you may play cards you don't own with stash counters on them from
/// exile" (Tinybones).
pub const R_STASH: u32 = 1 << 11;
/// "Activated abilities of sources with the chosen name can't be activated" (Sorcerous
/// Spyglass).
pub const R_NAMES_CARD: u32 = 1 << 12;
/// "As long as an opponent has cast a spell this turn, you may cast spells as though they
/// had flash" (Captain Mar-Vell).
pub const R_FLASH_AFTER_OPPONENT: u32 = 1 << 13;
/// "The first creature spell you cast each turn ... can be cast as though it had flash"
/// (Radagast).
pub const R_FIRST_CREATURE_FLASH: u32 = 1 << 14;
/// It taxes opponents' spells (`SimCard::opp_tax`).
pub const R_SPELL_TAX: u32 = 1 << 15;
/// It taxes attacks on its controller (`SimCard::attack_tax`).
pub const R_ATTACK_TAX: u32 = 1 << 16;
/// `SimCard::attack_tax_how`: attacks on its controller's planeswalkers are taxed too.
pub const TAX_WALKERS: u8 = 1;
/// The tax is per enchantment its controller controls (Sphere of Safety).
pub const TAX_PER_ENCHANTMENT: u8 = 1 << 1;
/// Only while the permanent is untapped (Archangel of Tithes).
pub const TAX_UNTAPPED: u8 = 1 << 2;
/// The rule of an Aura that steals what it enchants ("you control enchanted permanent":
/// Confiscate): the theft happens as it's attached (`Game::attach_aura`).
pub const STEALS_ATTACHED: &str = "steals the enchanted permanent";
/// "As long as you have an enduring story, you may pay {0} rather than pay the equip cost of
/// the first equip ability you activate each turn" (Kíli).
pub const R_FREE_FIRST_EQUIP: u32 = 1 << 17;
/// "Instant and sorcery spells you control can't be countered" (Sphinx of the Final Word;
/// Samut's split second).
pub const R_SPELLS_UNCOUNTERABLE: u32 = 1 << 18;
/// "Noncreature spells you cast have improvise" (Ironheart).
pub const R_IMPROVISE: u32 = 1 << 19;
/// "You may activate abilities of creatures you control as though those creatures had
/// haste" (Shang-Chi).
pub const R_ABILITIES_HASTE: u32 = 1 << 20;
/// "Creatures your opponents control enter tapped" (Authority of the Consuls).
pub const R_OPP_CREATURES_TAPPED: u32 = 1 << 21;
/// "If one or more +1/+1 counters would be put on a creature you control, that many plus
/// one" (Yoshimaru).
pub const R_EXTRA_COUNTER: u32 = 1 << 22;
/// "Planeswalkers you control aren't put into their owners' graveyards for having 0
/// loyalty" (Sanctum Lurker).
pub const R_WALKERS_STAY: u32 = 1 << 23;
/// "If a creature an opponent controls would die, exile it instead" (Garruk, Veiled Butcher).
pub const R_OPP_DIE_EXILE: u32 = 1 << 24;
/// "Prevent all noncombat damage that would be dealt to other creatures you control"
/// (Crystal Barricade).
pub const R_PREVENT_NONCOMBAT: u32 = 1 << 25;
/// "If you would put one or more counters on a permanent you control, put that many plus one
/// of each of those kinds of counters on that permanent instead" (Doc Samson).
pub const R_EXTRA_ANY_COUNTER: u32 = 1 << 26;
/// "As long as you have an enduring story, if an ability of a Dwarf you control triggers,
/// that ability triggers an additional time" (Bifur, Melodic Rider).
pub const R_DWARF_TRIGGERS_TWICE: u32 = 1 << 27;
/// "You may play lands from the top of your library" (Ka-Zar of the Savage Land).
pub const R_LANDS_FROM_TOP: u32 = 1 << 28;
/// "You may cast creature spells from the top of your library" (Vizier of the Menagerie).
pub const R_CREATURES_FROM_TOP: u32 = 1 << 29;
/// "You may spend mana as though it were mana of any type to cast creature spells" (Vizier
/// of the Menagerie).
pub const R_ANY_MANA_CREATURES: u32 = 1 << 30;
/// 'Lands you control have "{T}: Add one mana of any color."' (Chromatic Lantern).
pub const R_LANDS_ANY_COLOR: u32 = 1 << 31;

/// `SimCard::gy_exile`: cards going to any graveyard are exiled instead.
pub const GY_EXILE_ALL: u8 = 1;
/// Only cards going to its controller's opponents' graveyards.
pub const GY_EXILE_OPP: u8 = 2;
/// Tokens too ("a card or token"): they don't die either.
pub const GY_EXILE_TOKENS: u8 = 4;
/// Only cards going to its controller's own graveyard ("... into your graveyard ...":
/// Necrodominance).
pub const GY_EXILE_YOURS: u8 = 8;

/// The "would be put into a graveyard from anywhere, exile it instead" replacement of a
/// text (CR 614.1a), as `GY_EXILE_*` bits.
pub fn gy_exile_of(text: &str) -> u8 {
    if text.contains(
        "if a card or token would be put into a graveyard from anywhere, exile it instead",
    ) {
        GY_EXILE_ALL | GY_EXILE_TOKENS
    } else if text
        .contains("if a card would be put into a graveyard from anywhere, exile it instead")
    {
        GY_EXILE_ALL
    } else if text.contains(
        "if a card would be put into an opponent's graveyard from anywhere, exile it instead",
    ) {
        GY_EXILE_OPP
    } else if text.contains(
        "if a card or token would be put into your graveyard from anywhere, exile it instead",
    ) {
        GY_EXILE_YOURS | GY_EXILE_TOKENS
    } else {
        0
    }
}

/// The rule-changing statics in a face's rules text (card name as "~").
pub fn rules_of(text: &str) -> u32 {
    let mut r = 0;
    let has = |s: &str| text.contains(s);
    for (phrase, bit) in [
        ("you can't lose the game", R_CANT_LOSE),
        (
            "lands you control have \"{t}: add one mana of any color.\"",
            R_LANDS_ANY_COLOR,
        ),
        (
            "entering the battlefield don't cause abilities to trigger",
            R_NO_ETB_TRIGGERS,
        ),
        (
            "can attack as though they didn't have defender",
            R_DEFENDERS_ATTACK,
        ),
        (
            "toughness greater than its power assigns combat damage equal to its toughness",
            R_TOUGHNESS_DAMAGE,
        ),
        (
            "power is negative, he assigns combat damage",
            R_NEGATIVE_POWER,
        ),
        (
            "your opponents can't cast spells during your turn",
            R_OPP_NO_CAST_MY_TURN,
        ),
        ("you may play lands from your graveyard", R_LANDS_FROM_GY),
        // (Its other permanent cards: `Game::holodeck`.)
        (super::later::HOLODECK, R_LANDS_FROM_GY),
        (
            "you may play lands from the top of your library",
            R_LANDS_FROM_TOP,
        ),
        (
            "you may cast creature spells from the top of your library",
            R_CREATURES_FROM_TOP,
        ),
        (
            "spend mana as though it were mana of any type to cast creature spells",
            R_ANY_MANA_CREATURES,
        ),
        (
            "you may play a land and cast a permanent spell",
            R_LANDS_FROM_GY,
        ),
        (
            "cast a permanent spell of each permanent type from your graveyard",
            R_PERMANENTS_FROM_GY,
        ),
        (
            "you may cast spells from your hand without paying their mana costs",
            R_FREE_FROM_HAND,
        ),
        (
            "number of creatures you control from your hand without paying their mana costs",
            R_FREE_BY_CREATURES,
        ),
        ("with stash counters on them from exile", R_STASH),
        (
            "activated abilities of sources with the chosen name can't be activated",
            R_NAMES_CARD,
        ),
        ("can be cast as though it had flash", R_FIRST_CREATURE_FLASH),
        (
            "rather than pay the equip cost of the first equip ability",
            R_FREE_FIRST_EQUIP,
        ),
        (
            "instant and sorcery spells you control can't be countered",
            R_SPELLS_UNCOUNTERABLE,
        ),
        (
            "instant and sorcery spells you control have split second",
            R_SPELLS_UNCOUNTERABLE,
        ),
        ("noncreature spells you cast have improvise", R_IMPROVISE),
        (
            "activate abilities of creatures you control as though those creatures had haste",
            R_ABILITIES_HASTE,
        ),
        (
            "creatures your opponents control enter tapped",
            R_OPP_CREATURES_TAPPED,
        ),
        ("that many plus one +1/+1 counters", R_EXTRA_COUNTER),
        (
            "put that many plus one of each of those kinds of counters",
            R_EXTRA_ANY_COUNTER,
        ),
        (
            "if a triggered ability of a dwarf you control triggers, that ability triggers an additional time",
            R_DWARF_TRIGGERS_TWICE,
        ),
        (
            "aren't put into their owners' graveyards for having 0 loyalty",
            R_WALKERS_STAY,
        ),
        (
            "if a creature an opponent controls would die, exile it instead",
            R_OPP_DIE_EXILE,
        ),
        (
            "prevent all noncombat damage that would be dealt to other creatures you control",
            R_PREVENT_NONCOMBAT,
        ),
    ] {
        if has(phrase) {
            r |= bit;
        }
    }
    if has("you may cast spells as though they had flash") {
        r |= if has("as long as an opponent has cast a spell this turn") {
            R_FLASH_AFTER_OPPONENT
        } else {
            R_FLASH_SPELLS
        };
    }
    r
}

pub const KEYWORDS: [(&str, u32); 24] = [
    ("flying", FLYING),
    ("reach", REACH),
    ("trample", TRAMPLE),
    ("menace", MENACE),
    ("deathtouch", DEATHTOUCH),
    ("lifelink", LIFELINK),
    ("haste", HASTE),
    ("first strike", FIRST_STRIKE),
    ("double strike", DOUBLE_STRIKE),
    ("vigilance", VIGILANCE),
    ("indestructible", INDESTRUCTIBLE),
    ("hexproof", HEXPROOF),
    ("shroud", SHROUD),
    ("defender", DEFENDER),
    ("unblockable", UNBLOCKABLE),
    ("can't be blocked", UNBLOCKABLE),
    ("flash", FLASH),
    ("prowess", PROWESS),
    ("fear", FEAR),
    ("intimidate", INTIMIDATE),
    ("skulk", SKULK),
    ("flanking", FLANKING),
    ("infect", INFECT),
    ("wither", WITHER),
];

// Card type bits.
pub const T_CREATURE: u16 = 1;
pub const T_ARTIFACT: u16 = 1 << 1;
pub const T_ENCHANTMENT: u16 = 1 << 2;
pub const T_PLANESWALKER: u16 = 1 << 3;
pub const T_LAND: u16 = 1 << 4;
pub const T_INSTANT: u16 = 1 << 5;
pub const T_SORCERY: u16 = 1 << 6;
pub const T_EQUIPMENT: u16 = 1 << 7;
pub const T_AURA: u16 = 1 << 8;
pub const T_VEHICLE: u16 = 1 << 9;
pub const T_LEGENDARY: u16 = 1 << 10;
pub const T_SAGA: u16 = 1 << 11;
pub const T_TOKEN: u16 = 1 << 12;
pub const T_BASIC: u16 = 1 << 13;
/// "A nonland permanent": every type but land. Test it with `Perm::fits_types`, since a basic
/// or legendary land has other bits of the mask.
pub const T_NONLAND: u16 = 0xFFFF & !T_LAND;

/// Bit for "can make colourless mana ({C})" in a source's colour mask (WUBRG are bits 0-4).
pub const COLORLESS: u8 = 1 << 5;

// What a spell targets (for "whenever you cast a spell that targets ...").
pub const TGT_OWN_CREATURE: u8 = 1;
pub const TGT_OPP_CREATURE: u8 = 1 << 1;
pub const TGT_OPPONENT: u8 = 1 << 2;
pub const TGT_ARTIFACT_LAND: u8 = 1 << 3;
/// In a trigger's filter: "an Equipment spell or a spell that targets ...".
pub const TGT_OR_EQUIPMENT: u8 = 1 << 4;
/// In a trigger's filter: "a spell that targets ~" - this very permanent (Gnarlback Rhino,
/// Speedball).
pub const TGT_SELF: u8 = 1 << 5;
/// In a trigger's filter: "that targets <something the engine can't read>": no spell matches
/// (an unread qualifier never makes a trigger fire more often).
pub const TGT_UNREAD: u8 = 1 << 6;

/// What a spell's own abilities target (`TGT_*` bits): helpful effects on a creature of
/// yours, harmful ones on an opponent's creature, an opponent, an artifact or land.
fn spell_targets(abilities: &[SimAbility], types: u16, harmful_aura: bool) -> u8 {
    use crate::abilities::Kind;
    if types & T_AURA != 0 {
        return if harmful_aura {
            TGT_OPP_CREATURE
        } else {
            TGT_OWN_CREATURE
        };
    }
    let mut bits = 0;
    for a in abilities.iter().filter(|a| a.trig == Trig::Spell) {
        if a.text.contains("target creature you control")
            || a.text.contains("target creatures you control")
        {
            bits |= TGT_OWN_CREATURE;
        }
        if a.text.contains("target opponent") || a.text.contains("target player") {
            bits |= TGT_OPPONENT;
        }
        for e in &a.effects {
            let helpful = matches!(
                e,
                Effect::Grant { .. }
                    | Effect::PlusCounters { .. }
                    | Effect::Untap(_)
                    | Effect::Pump { power: 0.., .. }
            );
            let mut e = e.clone();
            for t in e.targets_mut() {
                if t.mass || t.kind == Kind::It || t.restr.has(crate::restrict::PREV) {
                    continue;
                }
                let creature = matches!(
                    t.kind,
                    Kind::Creature | Kind::CreatureOrPlaneswalker | Kind::AnyTarget
                );
                match (creature, t.whose) {
                    (true, abilities::Whose::Yours) => bits |= TGT_OWN_CREATURE,
                    (true, abilities::Whose::Theirs) => bits |= TGT_OPP_CREATURE,
                    (true, _) if helpful => bits |= TGT_OWN_CREATURE,
                    (true, _) => bits |= TGT_OPP_CREATURE,
                    _ => {}
                }
                if t.kind.takes_both() {
                    bits |= TGT_OPPONENT;
                }
                if matches!(
                    t.kind,
                    Kind::Artifact | Kind::Land | Kind::ArtifactOrEnchantment
                ) {
                    bits |= TGT_ARTIFACT_LAND;
                }
            }
        }
    }
    bits
}

/// A mana cost: generic plus coloured pips (WUBRG order), {C} that only colourless mana
/// pays, and hybrid symbols (each a mask of the colours that can pay it).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Mana {
    pub generic: u8,
    pub pips: [u8; 5],
    pub x: bool,
    pub colorless: u8,
    pub hybrid: [u8; 3],
}

impl Mana {
    pub fn total(&self) -> u32 {
        self.generic as u32
            + self.pips.iter().map(|&p| p as u32).sum::<u32>()
            + self.colorless as u32
            + self.hybrid.iter().filter(|&&h| h != 0).count() as u32
    }

    pub fn generic(n: u32) -> Mana {
        Mana {
            generic: n.min(255) as u8,
            ..Default::default()
        }
    }

    /// Reads "{2}{U}{U}", "{C}" and hybrid "{U/B}" (Phyrexian and {2/W} symbols count as
    /// generic).
    pub fn parse(cost: &str) -> Mana {
        let mut m = Mana::default();
        for sym in crate::card::symbols_in(cost) {
            let s = sym.to_uppercase();
            let colour = |p: &str| {
                crate::card::COLORS
                    .iter()
                    .position(|c| p.len() == 1 && p.starts_with(*c))
            };
            if let Ok(n) = s.parse::<u8>() {
                m.generic = m.generic.saturating_add(n);
            } else if s == "X" {
                m.x = true;
            } else if s == "C" {
                m.colorless += 1;
            } else if let Some((a, b)) = s.split_once('/')
                && let (Some(i), Some(j)) = (colour(a), colour(b))
            {
                match m.hybrid.iter().position(|&h| h == 0) {
                    Some(slot) => m.hybrid[slot] = (1 << i) | (1 << j),
                    None => m.generic = m.generic.saturating_add(1),
                }
            } else if let Some(i) = crate::card::COLORS
                .iter()
                .position(|c| s.len() == 1 && s.starts_with(*c))
            {
                m.pips[i] += 1;
            } else {
                m.generic = m.generic.saturating_add(1);
            }
        }
        m
    }

    pub fn minus_generic(mut self, n: u32) -> Mana {
        self.generic = (self.generic as u32).saturating_sub(n) as u8;
        self
    }

    pub fn plus_generic(mut self, n: u32) -> Mana {
        self.generic = (self.generic as u32 + n).min(255) as u8;
        self
    }
}

/// Which phase an "at the beginning of" trigger uses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Phase {
    Upkeep,
    /// "At the beginning of each opponent's draw step": after the draw for the turn.
    Draw,
    /// "At the beginning of your (pre-combat / first) main phase".
    Main,
    /// "At the beginning of your second main phase".
    SecondMain,
    Combat,
    End,
}

/// What a triggered ability listens for (beyond its own card's comings and goings).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Ev {
    Cast,
    OtherEnters,
    Landfall,
    Death,
    GainLife,
    Draw,
    Discard,
    Damaged,
    Counters,
    Sacrifice,
    Tokens,
    Targeted,
    OthersAttack,
    TeamworkTapped,
    LoseLife,
    Scry,
    LoyaltyActivated,
    AbilityActivated,
    Tapped,
    Untapped,
    /// Any creature dealing combat damage to a player (not just the card itself).
    CombatDamageAny,
    NoncombatDamage,
    LeavesGraveyard,
    Bounced,
    Blocks,
    /// Choosing one or more modes for a spell or ability ("you face a dilemma", CR 700.17).
    Dilemma,
    /// One creature attacking ("whenever a white creature you control attacks"), per attacker.
    EachAttacker,
    /// Cards put into a graveyard from anywhere - dying, discarded, milled ("whenever one or
    /// more creature cards are put into your graveyard from anywhere"): about the card.
    ToGraveyard,
    Other,
}

pub fn ev_bit(k: Ev) -> u32 {
    1 << (k as u32)
}

/// "a Villain spell", "another creature you control", "an artifact": what an event needs.
#[derive(Clone, Default, PartialEq)]
pub struct Filter {
    /// Only your things (`Some(true)`), only opponents' (`Some(false)`), or anyone's.
    pub yours: Option<bool>,
    /// Card types the thing must have one of (0 = any).
    pub types: u16,
    /// Card types it must not have ("noncreature").
    pub not_types: u16,
    /// A creature type it must have ("hero", "villain").
    pub subtype: Option<String>,
    /// "another"/"other": not the source itself.
    pub other: bool,
    /// "nontoken": real cards only; `token`: tokens only.
    pub nontoken: bool,
    pub token: bool,
    /// Everything else the thing must be (attacking, power 4 or greater, a Gate, blue...).
    pub restr: crate::restrict::Restr,
    /// A cast spell must target one of these (`TGT_*` bits; 0 = anything).
    pub targets: u8,
}

impl std::fmt::Debug for Filter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Filter {{ yours: {:?}, types: {}, not_types: {}, subtype: {:?}, other: {}, nontoken: {}, token: {}",
            self.yours,
            self.types,
            self.not_types,
            self.subtype,
            self.other,
            self.nontoken,
            self.token
        )?;
        if !self.restr.is_empty() {
            write!(f, ", restr: {:?}", self.restr)?;
        }
        if self.targets != 0 {
            write!(f, ", targets: {:#07b}", self.targets)?;
        }
        write!(f, " }}")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Trig {
    Spell,
    Enters,
    Dies,
    Attacks,
    CombatDamage,
    Phase {
        phase: Phase,
        any_player: bool,
        /// "Each opponent's draw step": not on its controller's own turn.
        opponents_only: bool,
    },
    Event(Ev, Filter),
    Activated {
        /// Mana symbols in the cost ({X} left out).
        mana: u8,
        /// The mana cost itself, colours included ({X} left out: see `ActCost::x`).
        cost: Mana,
        tap: bool,
        sac_self: bool,
        sac_other: bool,
        discard: bool,
        life: u8,
        sorcery: bool,
        /// The rest of the cost (X, counters, tapping others, exiling...).
        extra: ActCost,
    },
    /// Power-up (CR 702.193) with its full mana cost, colours included.
    PowerUp(Mana),
    Loyalty(i8),
    Chapter(u8),
    /// "When you do": fires from its card's counters or a choice (see `SimAbility::counter_goal`).
    Reflexive,
    /// The next step of the ability before it (`When::Then`): resolved right after it.
    Then,
    Static,
}

/// The parts of an activated ability's cost beyond mana, {T}, sacrificing, discarding and
/// life.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ActCost {
    /// Number of {X} symbols ({X}{X} = 2); X is chosen when it's activated.
    pub x: u8,
    /// "Remove N counters from ~" (`plus`: +1/+1 counters, otherwise other counters).
    pub remove: u8,
    pub remove_plus: bool,
    /// "Remove any number of +1/+1 counters": all of them (X = how many).
    pub remove_all: bool,
    /// "Remove three counters from among creatures you control": of any kinds.
    pub remove_among: u8,
    /// "Put a stun counter on ~" (1) / "put a page counter on ~" (2).
    pub add_counter: u8,
    /// 'Equipped creature has "{1}, {T}, tap ~: ..."' (Fishing Pole): compiled onto the
    /// Equipment, whose own tap is `tap`; the equipped creature's {T} is this one (an
    /// untapped host that isn't summoning sick).
    pub tap_host: bool,
    /// "Tap N untapped artifacts / Elves you control".
    pub tap_others: u8,
    pub tap_types: u16,
    pub tap_subtype: Option<String>,
    /// "Tap three untapped artifact creatures you control": both types at once.
    pub tap_artifact_creatures: bool,
    /// "Tap three untapped ..." (not "another"), no {T} beside it: the source may be one.
    pub tap_source_too: bool,
    /// Station (CR 702.184a): the tapped creature's power is what the ability counts.
    pub station: bool,
    /// "Exile ~" (from the battlefield).
    pub exile_self: bool,
    /// "Return ~ to its owner's hand".
    pub return_self: bool,
    /// "Exile ~ from your graveyard": only works from the graveyard.
    pub from_graveyard: bool,
    /// "Put ~ from your graveyard on the bottom of your library": the same, not exiled.
    pub to_library: bool,
    /// "Exile ~ from your hand": only works from the hand.
    pub from_hand: bool,
    /// "Exile N other (creature) cards from your graveyard".
    pub exile_cards: u8,
    pub exile_creatures: bool,
    /// "Exile black cards ... with N or more black mana symbols" (Baron Helmut Zemo).
    pub black_pips: u8,
    /// Boast: only if it attacked this turn, once each turn.
    pub boast: bool,
    /// "Sacrifice an artifact or discard a nonland card": one OR the other (`sac_other` and
    /// `discard` are both set), `discard_nonland` for "a nonland card".
    pub sac_or_discard: bool,
    pub discard_nonland: bool,
}

/// A cost paid while an ability resolves: "you may sacrifice another creature. If you do,
/// ...", "remove a bait counter from ~. If you do, ...".
#[derive(Debug, Clone, PartialEq)]
pub enum ResCost {
    /// Sacrifice a permanent of these types (`other`: not the source).
    Sacrifice {
        types: u16,
        other: bool,
    },
    /// "Sacrifice an artifact or discard a (nonland) card": types to sacrifice, and whether
    /// the discarded card must be a nonland card.
    SacrificeOrDiscard(u16, bool),
    SacrificeSelf,
    Mana(Mana),
    Life(u8),
    /// "You may pay any amount of life. If you do, draw that many cards" (Necrodominance):
    /// the amount is chosen as it resolves and is the ability's X.
    LifeAny,
    Discard,
    /// Remove a counter from the source (`plus`: a +1/+1 counter).
    RemoveCounter {
        plus: bool,
    },
    ExileSelf,
    /// "Exile this spell and N cards named ~ from your graveyard".
    ExileNamed(u8),
    /// "You may tap him. When you do, ...": the source must be untapped, and taps.
    TapSelf,
    /// A choice that costs nothing ("you may exile the top card of your library").
    Free,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PayCost {
    pub cost: ResCost,
    /// "You may" pay it (otherwise it's paid if it can be).
    pub optional: bool,
    /// "If it has six or more quest counters on it, sacrifice it. If you do, ...": paid
    /// only when this holds.
    pub cond: Option<Cond>,
    /// Effects before this index happen anyway; the cost sentence's own effects (up to
    /// `first`) are the payment, not effects; the rest need the payment.
    pub skip_from: u8,
    pub first: u8,
}

/// "As an additional cost to cast this spell, ...".
#[derive(Debug, Clone, PartialEq)]
pub enum ExtraCost {
    Sacrifice(u16),
    Discard,
    SacrificeOrPay(u16, Mana),
    DiscardOrPay(Mana),
    /// "Behold a Jace or pay {1}".
    BeholdOrPay(String, Mana),
}

/// Ward costs that aren't (only) mana: "Ward—Pay 2 life", "Ward—Discard a card".
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WardCost {
    pub life: u8,
    pub discard: bool,
    /// Discard a card *or* pay the mana (Titania).
    pub discard_or_mana: bool,
    pub sacrifice: u8,
    pub poison: u8,
}

/// "Spend this mana only to cast a Hero spell or to activate an ability of a Hero source":
/// what a restricted mana ability's mana may pay for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpendOnly {
    /// Spells it may cast: card types (`ANY_TYPE` = any) - 0 means no spells.
    pub spell_types: u16,
    /// ... but not of these types ("cast a noncreature spell").
    pub spell_not: u16,
    /// ... of this creature type ("chosen" = the type chosen as it entered).
    pub spell_sub: Option<String>,
    /// Abilities it may pay for: of sources with these types (`ANY_TYPE` = any; 0 = none).
    pub ability_types: u16,
    pub ability_sub: Option<String>,
    /// "This mana can't be spent to cast spells from your hand" (Heartwood Crafter).
    pub not_from_hand: bool,
}

/// Any card type, in `SpendOnly`.
pub const ANY_TYPE: u16 = 0xFFFF;

/// The spending restriction of a card's mana ability, if it has one.
fn spend_only_of(abilities: &[SimAbility]) -> Option<SpendOnly> {
    let a = abilities.iter().find(|a| {
        a.effects.iter().any(|e| matches!(e, Effect::AddMana(_)))
            && (a.text.contains("spend this mana only to")
                || a.text
                    .contains("can't be spent to cast spells from your hand")
                || a.text.contains("can't be spent to cast a non"))
    })?;
    let t = a.text.as_str();
    // "This mana can't be spent to cast a nonartifact spell" (Hydraulic Helper): artifact
    // spells only, and any ability.
    if let Some(rest) = t.split("can't be spent to cast a non").nth(1) {
        let what = rest.split(" spell").next().unwrap_or("");
        if types_of(what) != 0 {
            return Some(SpendOnly {
                spell_types: types_of(what),
                ability_types: ANY_TYPE,
                ..Default::default()
            });
        }
    }
    if t.contains("can't be spent to cast spells from your hand") {
        return Some(SpendOnly {
            spell_types: ANY_TYPE,
            ability_types: ANY_TYPE,
            not_from_hand: true,
            ..Default::default()
        });
    }
    let rule = t.split("spend this mana only to ").nth(1)?;
    let rule = rule.trim_end_matches('.');
    let (spells, abilities) = match rule.find("activate") {
        Some(i) => (&rule[..i], &rule[i..]),
        None => (rule, ""),
    };
    let mut so = SpendOnly::default();
    // "cast a creature spell of the chosen type", "cast elf spells", "cast an artifact spell".
    if spells.contains("cast ") {
        let what = spells
            .split("cast ")
            .nth(1)
            .unwrap_or("")
            .split(" spell")
            .next()
            .unwrap_or("")
            .trim_start_matches("an ")
            .trim_start_matches("a ");
        so.spell_types = match types_of(what) {
            _ if what.starts_with("non") => ANY_TYPE,
            0 => ANY_TYPE,
            t => t,
        };
        if let Some(not) = what.strip_prefix("non") {
            so.spell_not = types_of(not);
        }
        so.spell_sub = if spells.contains("of the chosen type") {
            Some("chosen".into())
        } else {
            what.split_whitespace()
                .find_map(crate::restrict::subtype_word)
                .map(|id| crate::restrict::subtype_name(id).to_string())
        };
    }
    // "activate an ability of a Hero source", "activate abilities of creature sources",
    // "activate equip abilities".
    if abilities.contains("activate") {
        let what = abilities.split(" of ").nth(1).unwrap_or("");
        so.ability_types = if what.contains("creature") {
            T_CREATURE
        } else if abilities.contains("equip abilities") {
            T_EQUIPMENT
        } else {
            ANY_TYPE
        };
        so.ability_sub = if abilities.contains("of the chosen type") {
            Some("chosen".into())
        } else {
            what.split_whitespace()
                .find_map(crate::restrict::subtype_word)
                .map(|id| crate::restrict::subtype_name(id).to_string())
        };
    }
    Some(so)
}

/// "This spell costs {X} less to cast, where X is ...".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SelfLess {
    GreatestToughness,
    GreatestPower,
    TotalPower,
    /// "The total power of creatures you control with flying".
    TotalPowerFlying,
}

/// Conditions ("if", "as long as") the game can check.
#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    Always,
    Equipped,
    Teamwork,
    Gift,
    Storied,
    AttackedThisTurn,
    /// "If ~ attacked this turn": the source itself did.
    SourceAttacked,
    /// A condition `Game::later_cond` answers: its place in `later::CONDS`.
    Later(u8),
    CreatureDiedThisTurn,
    /// N or more cards in your graveyard (creature cards only if `creatures`).
    Graveyard(u8, bool),
    ControlPower(u8),
    ControlToughness(u8),
    ControlLands(u8),
    /// You control a permanent of this type/subtype ("another" excludes the source).
    Control(String, bool),
    NoPlaneswalker,
    HasPlaneswalker,
    LifeAtLeast(i32),
    /// Your life total is at least this much more than your starting life total ("greater
    /// than": 1; "at least 10 life more than": 10).
    LifeAboveStart(i32),
    OpponentLostLife,
    DrawnThisTurn(u8),
    GainedLife,
    MyTurn,
    NotPrepared,
    CastFromGraveyard,
    Kicked,
    /// The source isn't a token.
    NotToken,
    /// You haven't cast a spell this turn.
    NoSpellsThisTurn,
    /// The source has at least N +1/+1 counters.
    CountersAtLeast(i16),
    /// The source's power is N or less.
    PowerAtMost(i16),
    HasShield,
    /// You control at least N Treasures.
    Treasures(u8),
    /// You control at least N creatures (or permanents) of this type or subtype.
    ControlCount(u8, String),
    /// At least this many of what `Game::count_of` counts ("differently named lands you
    /// control", "dilemma you've faced this turn").
    CountAtLeast(u8, String),
    /// Creatures you control have total power N or greater.
    TotalPower(u16),
    /// The source's power is N or greater.
    PowerAtLeast(i16),
    /// N or more creatures died this turn.
    CreaturesDied(u8),
    /// An opponent has cast a spell this turn.
    OpponentCastSpell,
    /// An opponent lost life (was dealt damage) last turn.
    OpponentLostLifeLastTurn,
    /// The X paid for the spell or ability is N or more.
    XAtLeast(i32),
    /// An opponent (the one targeted) has exactly N life.
    OpponentLifeExactly(i32),
    /// The creature that triggered it has greater power or toughness than the source.
    SubjectBigger,
    /// The creature that triggered it (that died) was attacking.
    SubjectWasAttacking,
    /// The creature that triggered it (that died) was dealt damage by the source this turn.
    SubjectHurtBySource,
    /// The source isn't a creature right now.
    SourceNotCreature,
    /// The source has this creature type.
    SourceSubtype(String),
    /// N or more loyalty counters among Jaces you control.
    JaceLoyalty(i16),
    /// You activated a loyalty ability this turn.
    LoyaltyActivated,
    /// Any player controls a permanent of these colours.
    AnyPermanentColor(u8),
    /// The source has at least N counters other than +1/+1 (divinity, page...).
    OtherCountersAtLeast(i16),
    /// The source is attacking.
    SourceAttacking,
    /// The source dealt combat damage to a player this turn.
    SourceHitThisTurn,
    /// The source hasn't dealt combat damage yet.
    SourceNeverHit,
    /// You scried or surveilled this turn.
    Scried,
    /// Exactly one creature you control is attacking.
    AttacksAlone,
    /// You attack with N or more creatures.
    AttackersAtLeast(u8),
    /// A creature of this type you control attacked or entered this turn.
    AttackedOrEntered(String),
    /// A permanent of these card types entered under your control this turn (and is still
    /// there).
    TypeEnteredThisTurn(u16),
    /// One of your attackers has this creature type.
    AttackerSubtype(String),
    /// Your attackers have total power N or greater.
    AttackingPower(u16),
    /// You control a Jace or have a Jace card in hand (to behold).
    CanBeholdJace,
    /// It isn't your turn ("whenever you cast a spell during an opponent's turn").
    NotMyTurn,
    /// An opponent was dealt noncombat damage this turn (not just any life loss).
    OpponentNoncombatDamaged,
    /// Mana from a Treasure was spent on the spell just cast.
    TreasureSpent,
    /// This is the Nth time the ability has resolved this turn.
    NthResolution(u8),
    /// The loyalty ability just activated removed at least N loyalty counters.
    LoyaltyCostAtLeast(u8),
    /// N or more cards of these types in your graveyard ("instant and/or sorcery cards").
    GraveyardTypes(u8, u16),
    /// You control another creature with power N or greater.
    ControlOtherPower(u8),
    /// You controlled the permanent the ability just removed ("if you controlled that
    /// creature").
    LastLeftWasYours,
    /// The spell just countered had mana value N or less.
    CounteredMvAtMost(u8),
    /// You put a +1/+1 counter on the source this turn.
    CounteredThisTurn,
    /// The source (as it died) had a counter other than +1/+1 ("a revival counter").
    HadOtherCounters,
    /// What the ability chose is of this creature type ("bear", "another hero").
    TargetIs(String),
    /// The source was cast ("if you cast it"), not put onto the battlefield another way.
    WasCast,
    /// An opponent has a tapped creature the spell could target ("costs {3} less if it
    /// targets a tapped creature").
    TappedCreatureToTarget,
    /// An opponent's nontoken creature is attacking ("if it targets an attacking nontoken
    /// creature").
    AttackingCreatureToTarget(bool),
    /// You gained at least N life this turn.
    GainedLifeAtLeast(i32),
    /// You've cast a noncreature spell this turn.
    CastNoncreatureThisTurn,
    /// The source has been harnessed (an Infinity Stone's "∞" ability).
    Harnessed,
    /// Can't be checked: happens this often.
    Chance(f32),
    /// The other branch of an "X. If <c>, Y instead" / "X if <c>. Otherwise, Y" pair.
    Not(Box<Cond>),
}

/// Phrases of an ability's text that the game asks about during play ("is this a 'whenever
/// ~ ...' trigger?"). Searching the text for them each time was a quarter of a game's run
/// time, so every ability's text carries the answers, worked out once when the text is made
/// (`AbText`). Ask with `has!(a.text, "phrase")` (anywhere in the text) or
/// `trig_has!(a.text, "phrase")` (in its trigger part, `trigger_part`): both mean exactly
/// what `a.text.contains("phrase")` and `trigger_part(&a.text).contains("phrase")` mean, and
/// a phrase missing from this list doesn't compile. Add a phrase here to use it; the order
/// doesn't matter.
pub const FACTS: &[&str] = &[
    "add x mana of any one color, where x is",
    "sacrifice it at the beginning of the next end step",
    "exile those tokens at the beginning of the next end step",
    " alone",
    " and gains \"",
    " attacks while ",
    "whenever you attack while ",
    " creature spell, it gains haste",
    " in addition to its other types",
    "+1/+1 counter",
    ". when you do,",
    ": harness ~",
    ": until end of turn, whenever ~ deals combat damage to a player, ",
    "a player or permanent becomes",
    "activate only during your turn",
    "activate only if",
    "lands you control enter untapped",
    "all other damage already dealt to him is healed",
    "an opponent controls",
    "any combination of colors",
    "any opponent may sacrifice",
    "artifact tokens would be created",
    "artifact tokens would be created under your control",
    "artifacts and creatures you control have ward {",
    "as though it had flash if you pay {",
    "attached to target creature you control",
    "attacks a player alone",
    "attacks each combat if able",
    "can block an additional",
    "can block any number of creatures",
    "can't be blocked by more than one creature",
    "can't become untapped",
    "card with mana value x or less",
    "cast a prepared spell",
    "cast your first noncreature spell each turn",
    "cast ~ as though it had flash if",
    "causes you to discard ~, put it onto the battlefield instead",
    "choose both instead",
    "choose two",
    "choose up to x",
    "combat damage",
    "copy it",
    "copy it x times",
    "copy of it",
    "creature tokens would be created under your control, that many",
    "creature you control can block an additional",
    "creatures with flying can't attack you",
    "creatures you control can block an additional",
    "creatures you control can block any number of creatures",
    "creatures you control of the chosen color",
    "damage to a player",
    "discard your hand",
    "discards one or more",
    "double",
    "draw cards equal to the difference",
    "draw two cards instead",
    "each opponent can't gain life",
    "each other angel you control enters with an additional +1/+1 counter",
    "each power-up ability of permanents you control can be activated an additional time",
    "enchanted permanent",
    "enters prepared",
    "enters with x +1/+1 counter",
    "enters, choose a creature type",
    "enters, choose odd or even",
    "equal to twice its power",
    "equipment",
    "equipped",
    "equipped creature",
    "exile ~ from your hand",
    "first time that creature has become tapped",
    "for as long as it remains exiled",
    "for as long as ~ remains on the battlefield",
    "from a graveyard. if it was a creature card",
    "gain life for the first time",
    "gift a card",
    "hasn't been chosen",
    "hasn't been chosen this turn",
    "have hexproof",
    "if a creature you control would deal damage",
    "if at least one creature card was exiled this way",
    "if you cast it from your hand",
    "if you would draw a card except the first one",
    "if you would gain life, you gain that much life plus 1",
    "if ~ is a ",
    "is all creature types",
    "is in your opening hand, you may begin the game with",
    "it becomes a 2/2",
    "it deals that much damage plus 1 instead",
    "it deals that much damage plus x, where x is ~'s power",
    "less to activate if it targets a creature with power ",
    "life",
    "loyalty counter",
    "mana of any color",
    "mana value of the chosen quality",
    "mana value x",
    "mana value x or less",
    "maximum hand size is five",
    "maximum hand size is ten",
    "no maximum hand size",
    "no more than one creature can attack ~ each combat",
    "of an ability you control",
    "of enchanted creature's controller",
    "one or more",
    "only as a sorcery",
    "opponent",
    "other creature",
    "other creatures",
    "pay",
    "phrase",
    "play an additional land on each of your turns",
    "player",
    "players can't gain life",
    "prevent all damage that would be dealt by up to one target creature",
    "regenerate target creature",
    "regenerate ~",
    "return",
    "return ~ from your graveyard",
    "sacrifice it",
    "sacrifice ~",
    "skip your draw step",
    "spell from your hand",
    "spend this mana only",
    "tap ~",
    "target",
    "target creature you control that's attacking alone",
    "target opponent",
    "target player",
    "that many",
    "that much",
    "that you've put one or more +1/+1 counters on this turn",
    "their first noncreature spell each turn",
    "this ability costs {1} less to activate for each ",
    "this ability costs {x} less to activate, where x is ",
    "those creatures",
    "time this ability has resolved this turn",
    "to an opponent or a permanent an opponent controls",
    "to its owner's hand. if you do,",
    "to the battlefield",
    "unless you have an enduring story",
    "up to",
    "up to three times",
    "up to two times",
    "when that mana is spent to cast a creature spell that shares a creature type with your commander, scry 1",
    "when that mana is spent to cast a red instant or sorcery",
    "whenever a land you control enters",
    "whenever one or more lands you control enter",
    "whenever ~",
    "whenever ~ or",
    "where x is",
    "with deathtouch",
    "would connive, instead you draw a card",
    "would deal noncombat damage to an opponent",
    "you and ",
    "you can't gain life",
    "you control",
    "you control deals damage equal to",
    "you have hexproof",
    "you may cast the exiled card",
    "you may cast ~ for as long as it remains exiled",
    "you put",
    "your next instant or sorcery",
    "your opponents can't gain life",
    "~ becomes a ",
    "~ can attack as though it didn't have defender",
    "~ can block an additional",
    "~ can block any number of creatures",
    "~ can't attack alone",
    "whenever a creature you control becomes the target",
    "a creature you control with a counter on it",
    "~ can't attack unless",
    "~ can't be blocked by ",
    "~ from your graveyard",
    "~ is the chosen type in addition",
];

const FACT_WORDS: usize = if FACTS.is_empty() {
    1
} else {
    FACTS.len().div_ceil(64)
};

/// The index of `phrase` in `FACTS`, worked out by the compiler (`has!`, `trig_has!`).
pub const fn fact(phrase: &str) -> usize {
    let p = phrase.as_bytes();
    let mut i = 0;
    while i < FACTS.len() {
        let f = FACTS[i].as_bytes();
        if f.len() == p.len() {
            let mut k = 0;
            while k < f.len() && f[k] == p[k] {
                k += 1;
            }
            if k == f.len() {
                return i;
            }
        }
        i += 1;
    }
    panic!("this phrase is not in compile::FACTS: add it there")
}

/// `has!(a.text, "phrase")`: does the ability's text contain the phrase? The same answer as
/// `a.text.contains("phrase")`, read from the text's precomputed facts (`FACTS`).
#[macro_export]
macro_rules! has {
    ($text:expr, $phrase:literal) => {{
        const I: usize = $crate::playtest::compile::fact($phrase);
        $text.fact(I)
    }};
}

/// `trig_has!(a.text, "phrase")`: does the ability's trigger part contain the phrase? The
/// same answer as `trigger_part(&a.text).contains("phrase")`.
#[macro_export]
macro_rules! trig_has {
    ($text:expr, $phrase:literal) => {{
        const I: usize = $crate::playtest::compile::fact($phrase);
        $text.trig_fact(I)
    }};
}

fn fact_matcher() -> &'static aho_corasick::AhoCorasick {
    static M: std::sync::OnceLock<aho_corasick::AhoCorasick> = std::sync::OnceLock::new();
    M.get_or_init(|| {
        aho_corasick::AhoCorasick::builder()
            .match_kind(aho_corasick::MatchKind::Standard)
            .build(FACTS)
            .expect("fact phrases")
    })
}

/// An ability's lower-case rules text, with the answers to the questions the game asks about
/// it during play (`FACTS`) and where its trigger part ends. Reads as a `str`; it can only
/// be replaced whole (`AbText::from`), so the answers always match the text.
#[derive(Clone)]
pub struct AbText {
    s: String,
    /// `trigger_part(&s).len()`.
    trig_len: u32,
    /// Bit `i`: `s` contains `FACTS[i]`.
    facts: [u64; FACT_WORDS],
    /// Bit `i`: `trigger_part(&s)` contains `FACTS[i]`.
    trig_facts: [u64; FACT_WORDS],
    /// What follows the first "for each " (up to the next one): where it is in `s`.
    for_each: Option<(u32, u32)>,
    /// "for every <n> <what>": n, and where <what> (what follows the first "for every <n> ",
    /// up to the next "for every ") is in `s`.
    for_every: Option<(i32, u32, u32)>,
    /// The number in the first "ward {N}" after the text's start.
    ward: Option<u8>,
}

impl AbText {
    pub fn new(s: String) -> AbText {
        let trig_len = trigger_part(&s).len();
        let (mut facts, mut trig_facts) = ([0u64; FACT_WORDS], [0u64; FACT_WORDS]);
        if !FACTS.is_empty() {
            for m in fact_matcher().find_overlapping_iter(&s) {
                let i = m.pattern().as_usize();
                facts[i / 64] |= 1 << (i % 64);
                if m.end() <= trig_len {
                    trig_facts[i / 64] |= 1 << (i % 64);
                }
            }
        }
        // The offset of a slice of `s` in it.
        let at = |part: &str| (part.as_ptr() as usize - s.as_ptr() as usize) as u32;
        let for_each = s
            .split("for each ")
            .nth(1)
            .map(|rest| (at(rest), at(rest) + rest.len() as u32));
        let for_every = s.split("for every ").nth(1).and_then(|rest| {
            let (n, what) = rest.split_once(' ')?;
            let n = match n {
                "two" => 2,
                "three" => 3,
                "five" => 5,
                "seven" => 7,
                d => d.parse().ok()?,
            };
            Some((n, at(what), at(what) + what.len() as u32))
        });
        let ward = s
            .split("ward {")
            .nth(1)
            .and_then(|r| r.split('}').next())
            .and_then(|d| d.parse::<u8>().ok());
        AbText {
            s,
            trig_len: trig_len as u32,
            facts,
            trig_facts,
            for_each,
            for_every,
            ward,
        }
    }

    /// `text.split("for each ").nth(1)`: what a "+1/+1 for each Forest you control" counts.
    pub fn for_each(&self) -> Option<&str> {
        self.for_each.map(|(a, b)| &self.s[a as usize..b as usize])
    }

    /// "+2/+0 for every seven cards in your graveyard": the number and what is counted
    /// (`text.split("for every ").nth(1)` split at its first space, the number read).
    pub fn for_every(&self) -> Option<(i32, &str)> {
        self.for_every
            .map(|(n, a, b)| (n, &self.s[a as usize..b as usize]))
    }

    /// "... has ward {1}": the number after the text's first "ward {" (past its start).
    pub fn ward(&self) -> Option<u8> {
        self.ward
    }

    pub fn as_str(&self) -> &str {
        &self.s
    }

    /// The same answer as `str::contains` (see `textfind`). A phrase asked about often is
    /// better in `FACTS`.
    pub fn contains(&self, phrase: impl AsRef<str>) -> bool {
        super::textfind::has_phrase(&self.s, phrase.as_ref())
    }

    /// The trigger of a triggered ability without its effect: `trigger_part` of the text.
    pub fn trigger(&self) -> &str {
        &self.s[..self.trig_len as usize]
    }

    /// Does the text contain `FACTS[i]`? (Use `has!`.)
    #[inline]
    pub fn fact(&self, i: usize) -> bool {
        let on = self.facts[i / 64] >> (i % 64) & 1 != 0;
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(
            on,
            self.s.contains(FACTS[i]),
            "fact {:?} of {:?}",
            FACTS[i],
            self.s
        );
        on
    }

    /// Does the trigger part contain `FACTS[i]`? (Use `trig_has!`.)
    #[inline]
    pub fn trig_fact(&self, i: usize) -> bool {
        let on = self.trig_facts[i / 64] >> (i % 64) & 1 != 0;
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(
            on,
            trigger_part(&self.s).contains(FACTS[i]),
            "trigger fact {:?} of {:?}",
            FACTS[i],
            self.s
        );
        on
    }
}

impl std::ops::Deref for AbText {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        &self.s
    }
}

impl From<String> for AbText {
    fn from(s: String) -> AbText {
        AbText::new(s)
    }
}

impl From<&str> for AbText {
    fn from(s: &str) -> AbText {
        AbText::new(s.to_string())
    }
}

impl std::fmt::Debug for AbText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.s, f)
    }
}

impl std::fmt::Display for AbText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.s)
    }
}

impl PartialEq<str> for AbText {
    fn eq(&self, o: &str) -> bool {
        self.s == o
    }
}

impl PartialEq<&str> for AbText {
    fn eq(&self, o: &&str) -> bool {
        self.s == *o
    }
}

impl PartialEq for AbText {
    fn eq(&self, o: &AbText) -> bool {
        self.s == o.s
    }
}

#[derive(Debug, Clone)]
pub struct SimAbility {
    pub trig: Trig,
    pub cond: Cond,
    pub optional: bool,
    pub once: bool,
    pub modal: bool,
    /// Modal abilities whose modes have several effects: effects per mode, in order (empty =
    /// each effect is a mode; see `SimAbility::mode_groups`).
    pub modes: Vec<u8>,
    /// Each mode's text after the ability's own ("when ~ enters, choose — destroy target
    /// artifact"), read when that mode resolves.
    pub mode_texts: Vec<String>,
    /// Each mode's `card_restr`.
    pub mode_restr: Vec<crate::restrict::Restr>,
    /// Each mode as an ability of its own (`SimAbility::mode_view`).
    pub mode_views: Vec<SimAbility>,
    /// Its modes, and what they target, are chosen as it goes on the stack (CR 601.2b-c,
    /// 603.3c): every mode that targets can announce (`mode_slots`).
    pub modes_announce: bool,
    pub effects: Vec<Effect>,
    /// Lower-case rules text (for X values and details).
    pub text: AbText,
    /// "Until end of turn" control changes (threaten effects).
    pub until_eot: bool,
    /// Reflexive abilities that fire when the card reaches N counters ("third plan counter").
    pub counter_goal: Option<i16>,
    /// What a static ability's "creatures you control"-style wording covers.
    pub filter: Filter,
    /// "This ability triggers only once each turn".
    pub once_per_turn: bool,
    /// "Whenever you draw your second card each turn" / "casts their second spell each turn".
    pub second_draw: bool,
    /// Works while the card is in its owner's graveyard ("return ~ from your graveyard to
    /// the battlefield", "exile ~ from your graveyard: ..."), not on the battlefield.
    pub from_graveyard: bool,
    /// What the card it returns, finds or makes players sacrifice must be ("creature card
    /// with mana value 2 or less", "a creature with the greatest mana value").
    pub card_restr: crate::restrict::Restr,
    /// A cost paid as it resolves ("you may pay {2}. If you do, ...").
    pub pay: Option<PayCost>,
    /// "... If it's a Zombie card, draw a card.": effects that need the card in question
    /// (the top card, the returned card, the destroyed permanent) to be of a kind.
    pub gate: Option<Gate>,
    /// Answers read from the rest of it once, when first asked during play.
    pub memo: AbMemo,
}

/// What a finished ability's text and effects say about its targets, worked out when first
/// asked: the wordings that decide it are many, and the same few abilities are asked about
/// thousands of times a game. A clone starts empty, so an ability copied to be changed
/// (`reflexive_view`) answers for itself; one must not be changed after it was asked. Tests
/// and `--features verify-facts` check every remembered answer.
#[derive(Default)]
pub struct AbMemo {
    slots: std::sync::OnceLock<Option<Vec<HeldSlot>>>,
    reflexive: std::sync::OnceLock<Option<Box<SimAbility>>>,
    /// `TargetWords` of the whole text, then of each mode's.
    words: std::sync::OnceLock<Vec<TargetWords>>,
    body_free: std::sync::OnceLock<bool>,
    split: std::sync::OnceLock<Option<usize>>,
    statics: std::sync::OnceLock<Vec<(u16, u32)>>,
}

impl Clone for AbMemo {
    fn clone(&self) -> AbMemo {
        AbMemo::default()
    }
}

impl std::fmt::Debug for AbMemo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AbMemo")
    }
}

/// A `Slot` that owns its target.
#[derive(Debug, Clone, PartialEq)]
struct HeldSlot {
    effect: usize,
    target: crate::abilities::Target,
    harmful: bool,
    kind: SlotKind,
}

impl HeldSlot {
    fn read(ab: &SimAbility) -> Option<Vec<HeldSlot>> {
        let slots = announce_slots_or_gap(ab).ok()?;
        let held = |s: &Slot| HeldSlot {
            effect: s.effect,
            target: *s.target,
            harmful: s.harmful,
            kind: s.kind,
        };
        Some(slots.iter().map(held).collect())
    }
}

/// The questions `Game::effects_targets_exist` asks of an ability's text (or a mode's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetWords {
    pub target: bool,
    pub first_optional: bool,
    pub two_players: bool,
    /// `returns_graveyard_card`, and not "this turn".
    pub from_graveyard: bool,
    pub fresh_card: bool,
    pub second_target: bool,
    pub exchanges: bool,
    pub gives_away: bool,
    pub up_to: bool,
    /// The first target is a player.
    pub first_player: bool,
    /// "When you do" or "if you do".
    pub later: bool,
    pub fighter: bool,
    /// `targets_what_you_own`.
    pub owned: bool,
    /// How many times it says "target".
    pub targets: u32,
}

impl TargetWords {
    pub fn read(text: &str) -> TargetWords {
        let first = text.find("target");
        TargetWords {
            target: first.is_some(),
            first_optional: first_target_optional(text),
            two_players: bounces_two_players_creatures(text),
            from_graveyard: returns_graveyard_card(text) && !text.contains("this turn"),
            fresh_card: exiles_a_fresh_creature_card(text),
            second_target: copies_a_second_target(text),
            exchanges: exchanges_two_targets(text),
            gives_away: gives_a_target_away(text),
            up_to: text.contains("up to"),
            first_player: first.is_some_and(|k| {
                ["target player", "target opponent"].iter().any(|w| text[k..].starts_with(w))
            }),
            later: text.contains("when you do") || text.contains("if you do"),
            fighter: bites(text) || text.contains("target creature you control fights "),
            owned: targets_what_you_own(text),
            targets: text.matches("target").count() as u32,
        }
    }
}

impl SimAbility {
    /// `TargetWords` of `text`: remembered for its whole text and for what each mode says
    /// (`mode_text`).
    pub fn target_words(&self, text: &str) -> TargetWords {
        let modes = if self.modal { self.mode_groups().len() } else { 0 };
        let known = || std::iter::once(self.text.as_str()).chain((0..modes).map(|m| self.mode_text(m).0));
        let Some(k) = known().position(|t| std::ptr::eq(t, text)) else {
            return TargetWords::read(text);
        };
        let w = self.memo.words.get_or_init(|| known().map(TargetWords::read).collect())[k];
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(w, TargetWords::read(text), "target words of {text:?}");
        w
    }

    /// What it does after its cost needs no target: it names none, or "up to one".
    pub fn body_needs_no_target(&self) -> bool {
        let read = || {
            let body = match self.trig {
                Trig::Activated { .. } => self.text.split_once(": ").map_or("", |x| x.1),
                _ => self.text.as_str(),
            };
            !body.contains("target") || first_target_optional(body)
        };
        let free = *self.memo.body_free.get_or_init(read);
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(free, read(), "the targets of what {:?} does", self.text);
        free
    }
}

/// The one spell ability of an instant or sorcery whose targets are chosen as it is cast
/// (`announce_slots`), if the card is such a spell.
pub fn announced_spell(c: &SimCard) -> Option<&SimAbility> {
    announced_spell_as(c, CastAs::default())
}

/// What was decided as a spell was cast that its abilities' conditions read: kicked, the
/// gift promised, teamwork used, cast from a graveyard (flashback).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CastAs {
    pub kicked: bool,
    pub gift: bool,
    pub teamwork: bool,
    pub from_graveyard: bool,
}

/// Whether a spell ability's condition holds for a spell cast `how`, if it is one known as
/// the spell is cast ("if this spell was kicked", "... instead").
pub fn spell_cond(c: &Cond, how: CastAs) -> Option<bool> {
    match c {
        Cond::Always => Some(true),
        Cond::Kicked => Some(how.kicked),
        Cond::Gift => Some(how.gift),
        Cond::Teamwork => Some(how.teamwork),
        Cond::CastFromGraveyard => Some(how.from_graveyard),
        // ("If target player has exactly 10 life": the target is chosen whatever their life
        // is, and checked as the spell resolves - Hidetsugu's Second Rite.)
        Cond::OpponentLifeExactly(_) => Some(true),
        Cond::Not(inner) => spell_cond(inner, how).map(|b| !b),
        _ => None,
    }
}

/// `announced_spell` for a spell cast `how`: of "X. If this spell was kicked, Y instead"
/// (Rite of Replication, Helicarrier Strike), the ability that will happen.
pub fn announced_spell_as(c: &SimCard, how: CastAs) -> Option<&SimAbility> {
    announced_face_as(c, false, how)
}

/// `announced_spell_as` of the face cast: `back`, an Adventure (Burglar's Plot), a prepare
/// spell (Seed Suture) or another card's second spell.
pub fn announced_face_as(c: &SimCard, back: bool, how: CastAs) -> Option<&SimAbility> {
    let (types, abilities) = match &c.back {
        Some(b) if back => (b.types, &b.abilities),
        _ if back => return None,
        _ => (c.types, &c.abilities),
    };
    if types & (T_INSTANT | T_SORCERY) == 0 {
        return None;
    }
    let spell = || abilities.iter().filter(|a| matches!(a.trig, Trig::Spell));
    if spell().any(|a| spell_cond(&a.cond, how).is_none()) {
        return None;
    }
    let mut own = spell().filter(|a| spell_cond(&a.cond, how) == Some(true));
    let first = own.next()?;
    // ("Return target nonland permanent to its owner's hand. Addendum - if you cast this
    // spell during your main phase, draw a card" - Into the Roil: the first ability
    // targets, the others choose nothing. Only the first takes the targets
    // (`Game::resolve_pending`), and if none is legal any more the others don't happen
    // either, CR 608.2b.)
    let rest_untargeted = own.all(|a| {
        !a.modal
            && !a.text.contains("target")
            && !a.effects.contains(&crate::abilities::Effect::Copy)
    });
    (rest_untargeted && (first.modes_announce || announce_slots(first).is_some())).then_some(first)
}

/// One target an announced ability chooses: which effect asks for it, the target, whether
/// it is harmful to its owner, and how the effect sets the bot's choice up.
#[derive(Debug, Clone, Copy)]
pub struct Slot<'a> {
    pub effect: usize,
    pub target: &'a crate::abilities::Target,
    pub harmful: bool,
    pub kind: SlotKind,
}

/// What an announced target is for: the effect sets the bot's choice up differently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotKind {
    Destroy,
    Exile,
    /// "~ deals N damage to any target / target creature ...": one target, which may be a
    /// player (kept as `state::player_subject`).
    Damage,
    /// "N damage divided as you choose among one, two, or three targets / any number of
    /// target creatures": the targets and the split, both announced (CR 601.2d), the split
    /// in `Announced::division`.
    Divided,
    /// Chosen by a plain `pick`: "target creature gets +N/+N", "gains <keywords>", "put a
    /// +1/+1 counter on target creature".
    Pick,
    /// "Target creature gets -N/-N": the bot aims it at the best creature it kills
    /// (`Game::shrink_terms`).
    Shrink,
    /// The target of the slot before it, for a second effect on the same target: nothing
    /// is chosen (or paid, or set off) a second time.
    Same,
    /// "~ fights (up to one) target creature ...", "then it fights target creature ...":
    /// the creature fought, chosen as `Effect::Fight` chooses (a fight its creature wins).
    Fight,
    /// "Return target creature card from your graveyard to the battlefield / your hand": a
    /// card in a graveyard (kept as `state::card_subject`), chosen as the effect chooses.
    Card,
    /// "Exile up to one target creature you control. If you do, return it ...": a
    /// permanent of ours, chosen as `Effect::Blink` chooses (`Game::blink_target`).
    Blink,
    /// "Target opponent loses 2 life", "~ deals 1 damage to target opponent", "target player
    /// mills three cards": a player (kept as `state::player_subject`), chosen as the effect
    /// chooses (`Game::player_target`).
    Player,
    /// "Target creature you control deals damage equal to its power to target creature ..."
    /// (a bite, Bite Down): the creature of ours that deals the damage, chosen as the effect
    /// chooses it (`Game::bite_fighter`); the `Damage` slot after it is the other target.
    Fighter,
    /// "Choose another target creature. If that creature has haste and ~ doesn't, put a
    /// haste counter on ~. Do the same for ..." (Super-Adaptoid): the creature whose
    /// keywords it copies, chosen as the effect chooses (`Game::keyword_source`).
    Keywords,
    /// A permanent an effect picks its own way (`Game::perm_target`): "attach it to target
    /// creature you control" (Iron Man Armor), "target creature that attacked this turn
    /// becomes prepared" (Hexhaven Dueling Arena), "create a token that's a copy of target
    /// creature" (Self-Reflection).
    Perm,
}

/// The target of a `SlotKind::Keywords` slot: another creature, anyone's.
pub(crate) static ANOTHER_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Creature,
        whose: crate::abilities::Whose::Any,
        mass: false,
        other: true,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "Target creature an opponent controls", with no other limit.
pub(crate) static THEIR_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Creature,
        whose: crate::abilities::Whose::Theirs,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "(Up to one) target creature gets -4/-1 until your next turn" (Garruk, Veiled
/// Butcher's +2), its only effect: whether it harms (the bot points it at an opponent's
/// creature then, else at one of ours; anyone's is legal).
fn until_next_turn_pump(ab: &SimAbility) -> Option<bool> {
    let [crate::abilities::Effect::Rule(l)] = ab.effects.as_slice() else { return None };
    if l != "gets +N/+N until your next turn" || ab.text.matches("target").count() != 1 {
        return None;
    }
    let body = ab.text.split_once(": ").map_or(ab.text.as_str(), |x| x.1);
    if !(body.starts_with("target creature gets ") || body.starts_with("up to one target creature gets ")) {
        return None;
    }
    let pt = body.split(" gets ").nth(1)?.split(' ').next()?;
    let (p, t) = pt.split_once('/')?;
    let num = |s: &str| s.trim_start_matches('+').parse::<i16>().ok();
    Some(num(p)? + num(t)? < 0)
}

/// "Whenever ~ enters or attacks, choose another target creature. If that creature has
/// haste and ~ doesn't, put a haste counter on ~. Do the same for ..." (Super-Adaptoid):
/// effect 1 (the keyword counters) takes the target; effect 0 (the parser's stand-in grant
/// to ~) does nothing on its own.
fn copies_keywords_of_target(ab: &SimAbility) -> bool {
    ab.text.contains("choose another target creature. if that creature has ")
        && ab.text.contains("do the same for ")
        && ab.text.matches("target").count() == 1
        && matches!(
            ab.effects.as_slice(),
            [crate::abilities::Effect::Grant { to, .. }, crate::abilities::Effect::OtherCounters(_)]
                if to.kind == crate::abilities::Kind::It
        )
}

/// The target of a `SlotKind::Blink` slot: a permanent of the controller's (which kinds is
/// in the text, `resolve::blink_types`).
pub(crate) static OWN_PERMANENT: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Permanent,
        whose: crate::abilities::Whose::Yours,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "Exile (up to one) target creature or land you control. If you do, return it to the
/// battlefield ..." (Roll-Roll-Roll-Roll's chapters), "exile up to one other target nonland
/// permanent you control, then return that card" (The Mind Stone): one target of ours,
/// blinked (not the source: `Game::blink_target`).
/// "Exile another target nonland, nontoken permanent. Return that card to the battlefield
/// under its owner's control at the beginning of the next end step" (Wiccan, Rising
/// Magician): anyone's permanent, back at the end step.
pub(crate) fn blinks_anyones(text: &str) -> bool {
    after_trigger(text).trim_end_matches('.')
        == "exile another target nonland, nontoken permanent. return that card to the battlefield under its owner's control at the beginning of the next end step"
}

/// Another nonland, nontoken permanent, anyone's: `blinks_anyones`'s slot.
pub(crate) static ANYONES_OTHER_NONLAND: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::NonlandPermanent,
        whose: crate::abilities::Whose::Any,
        mass: false,
        other: true,
        restricted: true,
        count: 1,
        restr: crate::restrict::Restr::read("nontoken"),
    });

fn blinks_one_target(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    let body = body.split_once(" — ").map_or(body, |x| x.1);
    // ("At the beginning of your end step, exile ...": the trigger's own words first.)
    // ("Whenever you cast a creature spell, exile ..." - Flickering Hound - likewise.)
    let lead = body
        .strip_prefix("at the beginning of your end step, ")
        .unwrap_or(body);
    let lead = if ["when", "whenever"].iter().any(|w| lead.starts_with(w)) {
        lead.split_once(", ").map_or(lead, |x| x.1)
    } else {
        lead
    };
    let exile = lead.split(['.', ',']).next().unwrap_or("");
    [
        "exile target ",
        "exile up to one target ",
        "exile another target ",
        "exile up to one other target ",
    ]
    .iter()
    .any(|w| exile.starts_with(w))
        // ("Another target creature you own" - Charming Prince: `Game::owned_targets`.)
        && (exile.ends_with(" you control") || exile.ends_with(" you own"))
        && body.matches("target").count() == 1
        && (body.contains("if you do, return it to the battlefield")
            || body.contains("then return that card to the battlefield")
            || body.contains("then return it to the battlefield")
            // ("Exile up to one target creature you control. Return that card to the
            // battlefield under its owner's control" - S.H.I.E.L.D. Flying Car.)
            || body.contains(". return that card to the battlefield")
            || body.contains(". return it to the battlefield"))
}

/// Dominion Infiltration.
pub const COPIES_X: &str = "choose x target creatures your opponents control. for each of them, create a token that's a copy of that creature";
/// The target of a `SlotKind::Fighter` slot: a creature of the controller's.
pub(crate) static OWN_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Creature,
        whose: crate::abilities::Whose::Yours,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// A planeswalker of ours: who deals the damage in `walker_bites`.
pub(crate) static OWN_WALKER: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Planeswalker,
        ..*OWN_CREATURE
    });

/// "Target creature you control deals damage equal to (twice) its power to target creature
/// ... you don't control" (Bite Down), nothing more: two targets, ours and theirs.
pub fn bites(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    (body.starts_with("target creature you control deals damage equal to ") || walker_bites(text))
        && body.matches("target").count() == 2
        && !["then ", "if ", "each", "excess", "dealt damage this way"]
            .iter()
            .any(|w| body.contains(w))
}

/// "Target planeswalker you control deals damage equal to its loyalty to target creature or
/// planeswalker an opponent controls" (Compel Brutality): a bite by a planeswalker.
pub(crate) fn walker_bites(text: &str) -> bool {
    text.starts_with("target planeswalker you control deals damage equal to its loyalty to target ")
}

/// Who deals a bite's damage (`bites`).
pub(crate) fn biter(text: &str) -> &'static crate::abilities::Target {
    if walker_bites(text) { &OWN_WALKER } else { &OWN_CREATURE }
}

/// "Creatures target player controls get -1/-1 until end of turn" (Gnashing of Teeth): one
/// player, chosen as it is cast, whose creatures all shrink.
pub(crate) fn shrinks_a_players_creatures(text: &str) -> bool {
    text.starts_with("creatures target player controls get -") && text.matches("target").count() == 1
}

/// "Return one or two target nonland permanents to their owners' hands" (Atlantis Attacks):
/// one slot of up to two ids.
fn bounces_one_or_two(text: &str) -> bool {
    text.trim_end_matches('.') == "return one or two target nonland permanents to their owners' hands"
}

/// Does the first target `text` names come after an "up to" (one target, two targets), so
/// that nothing need be chosen (CR 601.2c)?
pub(crate) fn first_target_optional(text: &str) -> bool {
    match (text.find("up to"), text.find("target")) {
        (Some(u), Some(t)) => u < t,
        _ => false,
    }
}

/// The target of a `SlotKind::Player` slot: a player (an opponent, for the bot).
static TARGET_PLAYER: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Other,
        whose: crate::abilities::Whose::Theirs,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "Target opponent loses N life", "~ deals N damage to target opponent", "target player
/// mills N cards", "target player draws N cards", "exile all cards from target player's
/// graveyard", "target opponent creates <a token>", "target opponent discards two cards",
/// "target opponent sacrifices a creature": one target player and nothing else targeted,
/// which picks through `Game::player_target`. "And you gain N life" may follow (Vengeful
/// Bloodwitch), as a `GainLife` effect of its own.
fn text_has_each_gain(text: &str) -> bool {
    text.contains("each player gains")
}

/// What an ability does, after its trigger condition ("when ~ enters, ") and an
/// intervening "if it was kicked, " (the trigger carries that, `Pending::kicked`).
fn after_trigger(body: &str) -> &str {
    // ("I — Target opponent reveals their hand ...": a Saga chapter's number.)
    let body = match body.split_once(" — ") {
        Some((head, rest))
            if head.split(", ").all(|n| ["i", "ii", "iii", "iv", "v", "vi", "vii"].contains(&n)) =>
        {
            rest
        }
        _ => body,
    };
    let does = if ["when", "whenever", "at "].iter().any(|w| body.starts_with(w)) {
        body.split_once(", ").map_or(body, |x| x.1)
    } else {
        body
    };
    let does = does.strip_prefix("if it was kicked, ").unwrap_or(does);
    // ("You may pay {B}. If you do, target player loses 2 life": the payment is made as it
    // resolves; what it does follows.)
    match does.strip_prefix("you may pay {").and_then(|r| r.split_once(". if you do, ")) {
        Some((cost, rest)) if !cost.contains(' ') => rest,
        _ => does,
    }
}

/// The reflexive part of an ability that pays as it resolves: "you may pay {1} / sacrifice
/// an artifact / discard a card / tap him. When you do, <effects>" (CR 603.12). Once the
/// cost is paid, the part after "when you do" is a triggered ability of its own: it goes
/// on the stack, chooses its targets then, and resolves later (`Pending::reflexive`).
/// `None` for abilities without that shape, and for those whose reflexive part reads what
/// was paid ("that creature's power", "the discarded card"): those still do it all as
/// they resolve.
pub fn reflexive_view(ab: &SimAbility) -> Option<&SimAbility> {
    let view = ab.memo.reflexive.get_or_init(|| read_reflexive(ab).map(Box::new));
    #[cfg(any(test, feature = "verify-facts"))]
    assert_eq!(
        format!("{view:?}"),
        format!("{:?}", read_reflexive(ab)),
        "the reflexive part of {:?}",
        ab.text
    );
    view.as_deref()
}

fn read_reflexive(ab: &SimAbility) -> Option<SimAbility> {
    let first = reflexive_split(ab)?;
    let (_, _, rest) = reflexive_parts(&ab.text)?;
    let mut v = ab.clone();
    v.pay = None;
    v.optional = false;
    v.cond = Cond::Always;
    v.trig = Trig::Reflexive;
    v.effects = ab.effects[first..].to_vec();
    v.text = format!("when you do, {rest}").into();
    Some(v)
}

/// How a reflexive trigger is worded: "when you do", or by what the part before it did
/// (Thorin, Mountain-king; Seasoned Cryomancer).
const REFLEXIVE_WHEN: &[&str] = &[". when you do, ", WHEN_EQUIPPED, WHEN_DISCARDED];
pub(crate) const WHEN_EQUIPPED: &str = ". when one or more equipment become attached to that creature this way, ";
pub(crate) const WHEN_DISCARDED: &str = ". when you discard one or more nonland cards this way, ";

/// The text before a reflexive trigger, its trigger words, and what it does.
fn reflexive_parts(text: &str) -> Option<(&str, &'static str, &str)> {
    REFLEXIVE_WHEN.iter().find_map(|w| text.split_once(w).map(|(a, b)| (a, *w, b)))
}

/// "~ deals damage equal to that creature's power to another target creature" (Bolg of the
/// North), "that creature" being the one sacrificed.
pub(crate) fn hits_with_sacrificed_power(text: &str) -> bool {
    text.contains("~ deals damage equal to that creature's power to another target creature")
}

/// "That creature deals damage equal to its power to up to one target creature" (Thorin,
/// Mountain-king), "that creature" being the one just equipped.
pub(crate) fn bites_once_equipped(text: &str) -> bool {
    text.contains("that creature deals damage equal to its power to up to one target creature")
}

/// "Tap up to that many target creatures and put a stun counter on each of them" (Seasoned
/// Cryomancer).
fn taps_that_many(text: &str) -> bool {
    text.starts_with("tap up to that many target creatures and put a stun counter on each of them")
}

/// "Attach any number of target Equipment you control to target creature you control"
/// (Thorin, Mountain-king): one slot, the creature and then the Equipment.
pub(crate) fn equips_a_target(text: &str) -> bool {
    text.contains("attach any number of target equipment you control to target creature you control")
}

/// "Attach any number of target Equipment you control to it" (Super-Soldier Serum).
pub(crate) fn equips_its_host(text: &str) -> bool {
    text.contains("attach any number of target equipment you control to it")
}

/// "~ becomes a copy of up to one target creature on the battlefield or creature card in a
/// graveyard" (Taskmaster).
pub(crate) fn copies_a_creature_or_card(text: &str) -> bool {
    text.contains("~ becomes a copy of up to one target creature on the battlefield or creature card in a graveyard")
}

/// "Exile up to one target nonland card of each card type from your graveyard. Copy those
/// cards" (Uldaros Theorix): one slot of them all.
pub(crate) fn copies_a_card_of_each_type(text: &str) -> bool {
    text.contains("exile up to one target nonland card of each card type from your graveyard. copy those cards")
}

/// "Distribute three +1/+1 counters among one, two, or three target creatures" (Biogenic
/// Upgrade): the targets and the split are announced (CR 601.2d).
pub(crate) fn distributes_counters(text: &str) -> bool {
    text.starts_with("distribute three +1/+1 counters among one, two, or three target creatures")
}

/// Where an ability's reflexive part starts (`reflexive_view`): the index of its first
/// effect after "when you do". After a cost paid as it resolves, that is the cost's own
/// `PayCost::first`; after effects ("put a +1/+1 counter on him. When you do, ..." - Red
/// Hulk; "create two 1/1 ... tokens. When you do, tap target creature" - Faebloom Trick),
/// the number of effects the text before it holds.
pub fn reflexive_split(ab: &SimAbility) -> Option<usize> {
    let (before, when, rest) = reflexive_parts(&ab.text)?;
    // (What these read of the part before is carried by the trigger: `Pending::x`, `subject`.)
    let carried = hits_with_sacrificed_power(rest) || bites_once_equipped(rest) || taps_that_many(rest);
    if ab.gate.is_some()
        || ab.modal
        || ab.counter_goal.is_some()
        || ab.text.matches(when).count() != 1
        || !carried && ["that creature", "sacrificed", "discarded", "this way", "that card", "that many", "if you do", "when you do"]
            .iter()
            .any(|w| rest.contains(w))
    {
        return None;
    }
    let first = match &ab.pay {
        Some(pc) if pc.skip_from == 0 && pc.cond.is_none() => pc.first as usize,
        Some(_) => return None,
        // (Nothing optional before it: "you may" there is a payment, `pay_of`.)
        None if !ab.optional && !before.contains("you may") => {
            crate::abilities::effects_count(&format!("{before}."))
        }
        None => return None,
    };
    (first > 0 || ab.pay.is_some()).then_some(())?;
    (ab.effects.len() > first).then_some(first)
}

/// "Return all nonland permanents target player controls to their owner's hand" (River's
/// Rebuke): one player, chosen as it is cast, whose permanents all go.
pub fn bounces_all_of_target_player(text: &str, t: &crate::abilities::Target) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    t.mass
        && t.restr.has(crate::restrict::ONE_PLAYER)
        && body.starts_with("return all ")
        && body.contains(" target player controls to their owner's hand")
        && body.matches("target").count() == 1
}

/// "Target player draws three cards and loses 3 life" (Ancestral Craving): one player for
/// both effects (`SlotKind::Same` on the loss).
pub fn draws_and_loses(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    let does = after_trigger(body);
    does.starts_with("target player draws ")
        && does.contains(" cards and loses ")
        && text.matches("target").count() == 1
}

/// "... Target player gains 2 life." (Meager Meal) after an effect of its own target: the
/// gain is the player's.
pub fn target_player_gains(text: &str) -> bool {
    text.matches("target player").count() == 1
        && text.contains(". target player gains ")
        && !text.contains("target opponent")
}

/// "Deals N damage divided as you choose among one, two, or three targets" (Gandalf, Spark
/// Starter) or "among any number of target creatures and/or planeswalkers" (Chandra,
/// Flameshaper): the shapes `Effect::Damage` divides (CR 601.2d).
pub fn divides_damage(text: &str) -> bool {
    text.matches("target").count() == 1
        // ("When the fourth plan counter is put on ~, sacrifice it. When you do, it deals 7
        // damage divided as you choose among one or two targets" - Death to Our Enemies:
        // the reflexive ability of its own, put on the stack once it is sacrificed.)
        && (!text.contains("when you do") || text.contains(" counter is put on ~, sacrifice it. when you do, "))
        && (text.contains(" damage divided as you choose among one, two, or three targets")
            || text.contains(" damage divided as you choose among one or two targets")
            || text.contains(" damage divided as you choose among any number of target creatures"))
}

pub fn targets_one_player(text: &str, e: &Effect) -> bool {
    // (Most effects asked about are of other kinds, or name no single player.)
    let kind = matches!(
        e,
        Effect::Drain { each: false, .. }
            | Effect::Mill { .. }
            | Effect::Draw { .. }
            | Effect::Discard { opponents: true }
            | Effect::Edict { each_opponent: false }
            | Effect::Rule(_)
    );
    if !kind || !text.contains("target") {
        return false;
    }
    let body = text.split_once(": ").map_or(text, |x| x.1);
    // (What a token's quoted ability says is not this ability's: The Void "attacks each
    // combat if able".)
    let body: String = body.split('"').step_by(2).collect::<Vec<_>>().join("");
    let body = body.as_str();
    // The words below are read in what the ability does, not in its trigger condition
    // ("whenever you draw your second card each turn, target player mills three cards").
    let does = after_trigger(body);
    // ("When ~ enters, if you cast it, target opponent reveals ..." - Null Summoner.)
    let does = does.strip_prefix("if you cast it, ").unwrap_or(does);
    let ok_effect = match e {
        Effect::Drain { each, .. } => !*each,
        Effect::Mill { .. } | Effect::Draw { .. } => true,
        // "Target opponent discards two cards"; "target opponent reveals their hand. You
        // choose a nonland card from it. That player discards that card" (Duress): the
        // revealed player is the target (`Game::reveal_and_take`).
        Effect::Discard { opponents: true } => {
            does.contains("target opponent discards")
                || does.starts_with("target opponent reveals their hand. you choose ")
                // (Klaw, Sonic Subjugator.)
                || does.starts_with("target player reveals a number of cards from their hand ")
        }
        Effect::Edict { each_opponent: false } => {
            does.contains("target opponent sacrifices") || does.contains("target player sacrifices")
        }
        Effect::Rule(l) => {
            l == "an opponent creates a creature token"
                || l == "exiles a graveyard" && body.contains("target player's graveyard")
        }
        _ => false,
    };
    // ("That player discards that card" after a reveal is the target's own discard.)
    let does = &does.replace("that player discards that card", "");
    // ("Target opponent sacrifices a creature. You gain life equal to that creature's
    // toughness" - Tribute to Hunger: the gain reads what was sacrificed, no target.)
    let does = &does.replace(". you gain life equal to that creature's", ".");
    // (An X the game itself gives, read as it resolves: Armor Wars III, Midnight Snack.)
    let does = &does
        .replace(", where x is the greatest mana value among artifacts you control", "")
        .replace(", where x is the amount of life you gained this turn", "");
    // ("Whenever you draw a card, if you control another Hero, ~ deals 1 damage to target
    // opponent" - Human Torch: the trigger's own condition, not what it does.)
    let does = does
        .strip_prefix("if you control another ")
        .and_then(|r| r.split_once(", "))
        .map_or(does.as_str(), |x| x.1);
    ok_effect
        && body.matches("target").count() == 1
        && (body.contains("target opponent") || body.contains("target player"))
        && ![
            "that player",
            "unless",
            "exactly",
            "you gain life equal",
            "each",
            "two target",
            "where x",
            "if ",
            "then ",
        ]
        .iter()
        .any(|w| does.contains(w))
}

/// "Create a token that's a copy of target creature (you control)", perhaps "except it has
/// haste and ...": one target creature, which `Game::token_copies` picks (`SlotKind::Perm`).
pub fn copies_target_creature(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    body.starts_with("create a token that's a copy of target creature")
        && body.matches("target").count() == 1
        && !["nonland", "another", "for each", "tokens that are copies"].iter().any(|w| body.contains(w))
}

/// The creature `copies_target_creature` targets: "you control" (Self-Reflection,
/// Electroduplicate) or anyone's (Rite of Replication).
pub(crate) fn copied_creature(text: &str) -> &'static crate::abilities::Target {
    if text.contains("copy of target creature you control") {
        &OWN_CREATURE
    } else {
        &ANY_CREATURE
    }
}

/// "Create a token that's a copy of another target nonland permanent you control"
/// (Extravagant Replication, each upkeep): one target of ours, announced as the trigger goes
/// on the stack (`OWN_OTHER_NONLAND`).
pub fn copies_own_nonland(text: &str) -> bool {
    let body = after_trigger(text.split_once(": ").map_or(text, |x| x.1));
    body.trim_end_matches('.') == "create a token that's a copy of another target nonland permanent you control"
}

/// Another nonland permanent of ours, for `copies_own_nonland`'s slot.
pub(crate) static OWN_OTHER_NONLAND: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::NonlandPermanent,
        whose: crate::abilities::Whose::Yours,
        mass: false,
        other: true,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "Prevent all damage that would be dealt by up to one target creature for as long as ~
/// remains on the battlefield" (Old Fat Spider Can't See Me, chapter II).
pub fn prevents_one_creatures_damage(text: &str) -> bool {
    text.contains("prevent all damage that would be dealt by up to one target creature")
}

/// "Exile up to one target creature other than enchanted creature until ~ leaves the
/// battlefield. Enchanted creature becomes a copy of that creature ..." (Secret Invasion):
/// one target; the copy is of what the exile took.
fn exiles_for_a_copy(text: &str) -> bool {
    text.contains("exile up to one target creature other than enchanted creature")
        && text.contains(". enchanted creature becomes a copy of that creature")
        && text.matches("target").count() == 1
}

/// "Target artifact or creature becomes an artifact creature with base power and toughness
/// 4/4 and gains flying" (I Am Iron Man).
pub(crate) fn makes_an_artifact_creature(text: &str) -> bool {
    text.contains("target artifact or creature becomes an artifact creature with base power")
        && text.matches("target").count() == 1
}

/// An artifact or creature, anyone's: `makes_an_artifact_creature`'s slot.
pub(crate) static ARTIFACT_OR_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::target_of("artifact or creature", false));

/// 'Target land gains "{T}: Add {C}{C}" until ~ is cast from exile' (Emrakul, the Exigent
/// Doom, from the hand).
pub(crate) fn upgrades_a_land(text: &str) -> bool {
    text.contains("target land gains \"{t}: add {c}{c}\" until ~ is cast from exile")
}

/// Any land: `upgrades_a_land`'s slot.
pub(crate) static ANY_LAND: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::target_of("land", false));

/// "For each kind of counter on target permanent or player, give that permanent or player
/// another counter of that kind" (Powerful Broker): one slot, a permanent or a player.
fn adds_each_counter(text: &str) -> bool {
    text.contains("for each kind of counter on target permanent or player, ")
}

/// Any permanent: `adds_each_counter`'s slot (a player is checked as one,
/// `Game::target_legal_now`).
pub(crate) static ANY_PERMANENT: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::target_of("permanent", false));

/// "For each creature target player controls, create a token that's a copy of that creature"
/// (Face Yourself).
pub(crate) fn copies_a_players_creatures(text: &str) -> bool {
    text.contains("for each creature target player controls, create a token that's a copy")
        || text.contains("for each creature target opponent controls, create a token that's a copy")
}

/// "Exile up to two other target nonland permanents you control. Return those cards ..."
/// (Elrond, Moon-Reader): one slot of up to two ids.
pub(crate) fn blinks_up_to_two(text: &str) -> bool {
    text.contains("exile up to two other target nonland permanents you control. return those cards to the battlefield")
}

/// "For each opponent, return up to one target artifact or creature that player controls to
/// its owner's hand" (The Theorist, Jace Beleren): one pick per opponent, `PER_OPPONENT`.
fn bounces_per_opponent(text: &str) -> bool {
    text.contains("for each opponent, return up to one target ")
        && text.trim_end_matches('.').ends_with(" that player controls to its owner's hand")
        && text.matches("target").count() == 1
}

/// "Gain control of target creature until end of turn. Untap that creature. It gains haste
/// until end of turn", perhaps with a longer hold or a Treasure (Evil's Thrall, Involuntary
/// Employment): one target, which everything after it means.
fn steals_one_for_now(text: &str) -> bool {
    text.starts_with("gain control of target creature until end of turn. ")
        && text.matches("target").count() == 1
}

/// "Target creature can't block this turn" and nothing else that targets (Sower of Chaos,
/// Frenzied Goblin): one creature (`Effect::Rule`).
pub(crate) fn stops_one_blocker(text: &str) -> bool {
    text.trim_end_matches('.').ends_with("target creature can't block this turn")
        && text.matches("target").count() == 1
}

/// "Choose target permanent card in your graveyard that was put there from anywhere this
/// turn. Return it to your hand" (Night Nurse, Healer of Heroes).
fn returns_fresh_card(text: &str) -> bool {
    text.contains("choose target permanent card in your graveyard that was put there from anywhere this turn. return it to your hand")
}

/// "Target instant or sorcery card in your graveyard gains flashback until end of turn"
/// (Stingcaster Mage, Sphinx of Forgotten Lore), "you may cast target Zombie creature card
/// from your graveyard this turn" (Zul Ashur): one card of ours (`Effect::Recast`).
pub(crate) fn recasts_one_target(text: &str) -> bool {
    text.matches("target").count() == 1
        && (text.contains("target instant or sorcery card in your graveyard gains flashback until end of turn")
            || text.contains("you may cast target ") && text.contains(" card from your graveyard this turn"))
}

/// "Until end of turn, target creature gains \"When ~ dies, return it to the battlefield
/// ...\"" (Undying Malice, Fake Your Own Death): one target, which the pump and the return
/// share.
pub(crate) fn lends_a_return(text: &str) -> bool {
    text.starts_with("until end of turn, target creature g")
        && text.contains("\"when ~ dies, return it to the battlefield")
        && text.matches("target").count() == 1
}

/// An exile (or a shuffle into the library) of one target with something done about it
/// after, by the same effect (Vindictive Triumph, Chaos Warp, Living Library).
fn exiles_one_and_more(ab: &SimAbility) -> bool {
    matches!(ab.effects.as_slice(), [Effect::Exile { until: false, target }] if !target.mass)
        && ab.text.matches("target").count() == 1
        && ["return it to the battlefield tapped under your control", "shuffles it into "]
            .iter()
            .any(|w| ab.text.contains(w))
}

/// "Return up to two target creature cards from your graveyard to your hand" (Sanguine
/// Indulgence, Macabre Waltz, Rewrite History): one slot of up to two cards.
pub(crate) fn returns_two_cards(text: &str) -> bool {
    text.contains("return up to two target ")
        && text.contains(" cards from your graveyard to your hand")
        && text.matches("target").count() == 1
}

/// "(Another) target creature you control fights up to one (other) target creature"
/// (Yoshimaru, The Super Hero Civil War III): one slot, our fighter and then its opponent.
pub(crate) fn pits_two_targets(text: &str) -> bool {
    // ("... fights target creature an opponent controls" - Bushwhack, Epic Fight, Go Nuts!)
    ["up to one ", "target creature you don't control", "target creature an opponent controls"]
        .iter()
        .any(|w| text.contains(&format!("target creature you control fights {w}")))
        && text.matches("target").count() == 2
}

/// "Attach target Equipment you control to up to one target creature you control" (Iron
/// Hills Stalwart), "attach up to one target Equipment you control to target creature you
/// control" (Swordsman): one slot, the Equipment and then the creature.
pub(crate) fn moves_target_equipment(text: &str) -> bool {
    (text.contains("attach target equipment you control to up to one target creature you control")
        || text.contains("attach up to one target equipment you control to target creature you control"))
        && text.matches("target").count() == 2
}

/// "Exile all attacking creatures target player controls" (Settle the Wreckage): one player.
pub(crate) fn exiles_a_players_attackers(text: &str) -> bool {
    text.starts_with("exile all attacking creatures target player controls. ")
        && text.matches("target").count() == 1
}

/// "Destroy target nonland permanent. Put a +1/+1 counter on each creature target player
/// controls" (Twisted Fates): a permanent, then a player.
pub(crate) fn destroys_and_grows_a_team(text: &str) -> bool {
    text.starts_with("destroy target nonland permanent. put a +1/+1 counter on each creature target player controls")
        && text.matches("target").count() == 2
}

/// "~ deals 2 damage to up to one target creature or planeswalker and 2 damage to target
/// player" (Way of the Warlord): a permanent, perhaps none, then a player.
pub(crate) fn hurts_one_and_a_player(text: &str) -> bool {
    text.contains(" damage to up to one target creature or planeswalker and ")
        && text.trim_end_matches('.').ends_with(" damage to target player")
        && text.matches("target").count() == 2
}

/// "Target opponent gains control of target permanent you control" (Harmless Offering): one
/// slot, the player and then the permanent.
pub(crate) fn gives_a_target_away(text: &str) -> bool {
    text.trim_end_matches('.') == "target opponent gains control of target permanent you control"
}

/// "Put a +1/+1 counter on target creature you control. Then that creature deals damage equal
/// to its power to target creature an opponent controls" (Felling Blow): ours, then theirs.
pub(crate) fn grows_then_bites(text: &str) -> bool {
    text.starts_with("put a +1/+1 counter on target creature you control. then that creature deals damage equal to its power to target creature ")
        && text.matches("target").count() == 2
}

/// "Double the number of each kind of counter on up to two target creatures and/or artifacts
/// you control" (Zimone, Paradox Sculptor): one slot of up to two ids.
pub(crate) fn doubles_two_targets(text: &str) -> bool {
    text.contains("double the number of each kind of counter on up to two target creatures and/or artifacts you control")
        && text.matches("target").count() == 1
}

/// "Untap target attacking creature. It can't be blocked this turn" (Kiora of Salt and Sand).
pub(crate) fn unblocks_the_untapped(text: &str) -> bool {
    text.trim_end_matches('.').ends_with("untap target attacking creature. it can't be blocked this turn")
}

/// "Choose target nonland permanent. Its owner may put it on top of their library ..."
/// (Clash of Elements).
fn offers_the_top(text: &str) -> bool {
    text.starts_with("choose target nonland permanent. its owner may put it on top of their library. ")
        && text.matches("target").count() == 1
}

/// "The owner of target creature an opponent controls puts it into their library ... Then up
/// to one target creature you control connives" (Trickster's Stratagem): theirs, then ours.
pub(crate) fn tucks_and_connives(text: &str) -> bool {
    text.starts_with("the owner of target creature an opponent controls puts it into their library ")
        && text.trim_end_matches('.').ends_with(". then up to one target creature you control connives")
}

/// "Untap up to two target lands" (Garruk, Curse Breaker): one slot of up to two ids.
pub(crate) fn untaps_target_lands(text: &str) -> bool {
    text.contains("untap up to two target lands") && text.matches("target").count() == 1
}

/// "Put target card from your graveyard on the bottom of your library" (Paradox Shaper).
pub(crate) fn recycles_one_card(text: &str) -> bool {
    text.contains("put target card from your graveyard on the bottom of your library")
        && text.matches("target").count() == 1
}

/// "Exile two target creatures and/or lands you control, then return them ..." (Gone
/// Fishing, Lake-town Mariners): one slot of two ids.
pub(crate) fn blinks_two(text: &str) -> bool {
    text.contains("exile two target creatures and/or lands you control, then return them to the battlefield")
        && text.matches("target").count() == 1
}

/// "Choose two target creatures controlled by different players. Return those creatures to
/// their owners' hands" (Run Away Together): one slot of two ids.
pub(crate) fn bounces_two_players_creatures(text: &str) -> bool {
    text.contains("choose two target creatures controlled by different players. return those creatures")
        && text.matches("target").count() == 1
}

/// "~ becomes a copy of target creature you control until end of turn" (Hall of Echoes),
/// "... of up to one target artifact, non-Aura enchantment, or land" (Absorbing Man): one
/// target on the battlefield, which the source copies.
pub(crate) fn copies_one_target(text: &str) -> bool {
    (text.contains("~ becomes a copy of target creature you control until end of turn")
        || text.contains("~ becomes a copy of up to one target artifact, non-aura enchantment, or land"))
        && text.matches("target").count() == 1
}

/// "~ deals 2 damage to target opponent. That player reveals their hand. You choose a
/// nonland card from it. They discard that card" (Stinging Vitriol): one player for both.
pub(crate) fn hurts_then_picks_a_card(text: &str) -> bool {
    text.contains(" damage to target opponent. that player reveals their hand. you choose ")
        && text.matches("target").count() == 1
}

/// "Exile up to one target nontoken artifact or creature, then return that card to the
/// battlefield tapped under its owner's control" (The Mighty Thor, Jane Foster): anyone's.
pub(crate) fn blinks_artifact_or_creature(text: &str) -> bool {
    text.contains("exile up to one target nontoken artifact or creature, then return that card to the battlefield tapped under its owner's control")
}

/// A nontoken artifact or creature, anyone's: `blinks_artifact_or_creature`'s slot.
pub(crate) static NONTOKEN_ARTIFACT_OR_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::target_of("nontoken artifact or creature", false));

/// One target creature gets a base power and toughness (`Game::set_base_pt`), and nothing
/// else in the text targets.
fn sets_one_targets_base(text: &str) -> bool {
    text.matches("target").count() == 1
        && (text.starts_with("target creature has base power and toughness ")
            || text.contains("choose up to one other target creature you control. its base power and toughness become equal to ~'s"))
}

/// "Another target creature or planeswalker" (Mabel, Bitter Recluse): anyone's.
pub(crate) static ANOTHER_CREATURE_OR_WALKER: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::CreatureOrPlaneswalker,
        whose: crate::abilities::Whose::Any,
        mass: false,
        other: true,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "Target creature gets -4/-0" (Depower): any creature, ours too, unless it says "an opponent
/// controls" (Burrog Befuddler).
pub(crate) fn weakened_creature(text: &str) -> &'static crate::abilities::Target {
    if text.contains("target creature an opponent controls") {
        &THEIR_CREATURE
    } else {
        &ANY_CREATURE
    }
}

/// Any creature, for a `SlotKind::Perm` slot's legality on resolution.
pub(crate) static ANY_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Creature,
        whose: crate::abilities::Whose::Any,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::read("creature"),
    });

/// Tap or lock wordings that read more than one plain target, or a cost or count of their
/// own: still chosen on resolution.
const LOCK_NOT_YET: &[&str] = &[
    "that many",
    "enchanted",
    "equipped",
    "costs",
    "for each opponent",
    "loses all abilities until end of turn",
];

/// "When this Equipment enters, attach it to target creature (Dwarf, Pirate) you control":
/// one target of ours, which `Effect::Attach` picks.
fn attaches_to_target(text: &str) -> bool {
    text.contains("attach it to target ")
        && text
            .split("attach it to target ")
            .nth(1)
            .is_some_and(|r| r.split(['.', ';']).next().unwrap_or("").ends_with("you control"))
        && text.matches("target").count() == 1
        && !["if it's a", " to it", "to that creature"]
            .iter()
            .any(|w| text.contains(w))
}

/// The target of a `SlotKind::Card` slot: a card in its controller's graveyard (what kind
/// of card is the ability's own `card_restr`).
static GRAVEYARD_CARD: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::Target {
        kind: crate::abilities::Kind::Other,
        whose: crate::abilities::Whose::Yours,
        mass: false,
        other: false,
        restricted: false,
        count: 1,
        restr: crate::restrict::Restr::default(),
    });

/// "Return target creature card from your graveyard to the battlefield" (Zombify), "return
/// target land card from your graveyard to your hand" (Marwyn): one target card of the
/// controller's graveyard, nothing more said about it.
pub(crate) fn returns_graveyard_card(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    // ("When ~ enters, if it was kicked, return target ..." - Nullpriest of Oblivion.)
    // ("... if you attacked this turn, return target ..." - Alesha: the trigger's condition.)
    let body = &body
        .replacen(", if it was kicked, ", ", ", 1)
        .replacen(", if you attacked this turn, ", ", ", 1)
        // ("Choose target creature card in your graveyard with mana value 4 or less. Return
        // the chosen card to the battlefield" - Too Evil to Stay Dead.)
        .replacen(
            "choose target creature card in your graveyard with mana value 4 or less. return the chosen card to",
            "return target creature card with mana value 4 or less from your graveyard to",
            1,
        );
    // ("... to your hand. If it's a Zombie card, draw a card" - Cemetery Recruitment: a
    // gated rider, `Gate`.)
    let body = body.split(". if it's a ").next().unwrap_or(body);
    // ("Return target creature or planeswalker card with mana value 6 or less from your
    // graveyard to the battlefield": Rewrite Regrets; "return up to one target ...".)
    let what = ["return target ", "return up to one target ", "return another target "]
        .iter()
        .find_map(|w| body.split_once(w).map(|x| x.1))
        .and_then(|r| r.split_once(" from your graveyard to ").map(|x| x.0));
    what.is_some_and(|w| w.contains(" card") && !w.contains('.') && !w.contains(" and "))
        && body.matches("target").count() == 1
        && !["discard", "teamwork", "return it", "that card", "then ", "if "]
            .iter()
            .any(|w| body.contains(w))
}

/// "Exile target Equipment, instant, or sorcery card from your graveyard. Until the end of
/// your next turn, you may play that card" (Thor, God of Thunder): one target card of the
/// controller's graveyard, exiled to be played (`resolve::impulse_of`, `from_graveyard`).
/// The "you may" is the later play, not whether to exile.
fn exiles_graveyard_card_to_play(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    body.contains("exile target ")
        && body.contains(" card from your graveyard")
        && body.contains("you may play that card")
        && body.matches("target").count() == 1
        && !["discard", "without paying", "if ", "then "]
            .iter()
            .any(|w| body.contains(w))
}

/// Does the ability choose a target of its own on the stack that the S3a census counts? Not
/// when "target" is only in its trigger ("whenever you cast a spell that targets ...",
/// "whenever ~ becomes the target of ..."), and not for a counterspell's "counter target
/// spell": the bots and the table cast it in response to that spell, so its target is
/// chosen as it is cast (`ai::respond_to_spell`).
pub fn targets_on_its_own(ab: &SimAbility) -> bool {
    let body = ab.text.split_once(": ").map_or(ab.text.as_str(), |x| x.1);
    let does = after_trigger(body);
    let counters_only = ab.effects.contains(&Effect::CounterSpell)
        && does.matches("target").count() == does.matches("counter target").count();
    does.contains("target") && !counters_only || ab.modes_announce
}

/// "Untap target creature", "untap another target creature you control. If that creature
/// is a Bear, ..." (Little Bear: a gated rider): one target, picked by `Effect::Untap`
/// through `Game::perm_target`.
pub fn untaps_one_target(text: &str) -> bool {
    let does = after_trigger(text.split_once(": ").map_or(text, |x| x.1));
    // ("If you've activated a loyalty ability this turn" - Kiora: the trigger's condition.)
    let does = does.strip_prefix("if you've activated a loyalty ability this turn, ").unwrap_or(does);
    let mut parts = does.trim_end_matches('.').splitn(2, ". ");
    let first = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    (first.starts_with("untap target ") || first.starts_with("untap another target "))
        && does.matches("target").count() == 1
        && !first.contains(" and ")
        && (rest.is_empty() || rest.starts_with("if that creature is a ") || rest == "it can't be blocked this turn")
}

/// "Exile (up to one) target card from a graveyard" and perhaps "if it was a creature
/// card, ..." (Soul-Guide Lantern, Ambush Wolf, Scavenging Ooze): one card, chosen as the
/// ability goes on the stack (`Game::grave_target`).
pub fn exiles_one_graveyard_card(text: &str) -> bool {
    let does = after_trigger(text.split_once(": ").map_or(text, |x| x.1));
    (does.starts_with("exile target card from a graveyard")
        || does.starts_with("exile up to one target card from a graveyard")
        || does.starts_with("exile target card from an opponent's graveyard")
        || does.starts_with("exile up to one target card from an opponent's graveyard"))
        && does.matches("target").count() == 1
        // ("... Each opponent loses 2 life" after it - Gollum the Abandoned - targets nothing.)
        && !does.split(". each opponent loses ").next().unwrap_or(does).contains("each opponent")
}

/// "Return target creature to its owner's hand." and nothing else (Unsummon): one target,
/// bounced as the spell resolves (CR 608.2b), chosen as it is cast.
pub fn bounces_one_target(text: &str) -> bool {
    let body = text.split_once(": ").map_or(text, |x| x.1);
    // (Also as a trigger's effect: "when ~ enters, (you may) return target creature an
    // opponent controls to its owner's hand" - Bigfin Bouncer, Harbinger of the Tides.)
    let does = after_trigger(body);
    let does = does.strip_prefix("you may ").unwrap_or(does).trim_end_matches('.');
    // Riders that choose nothing: "Surveil 1" (Diviner of Victory), "If you do, put a +1/+1
    // counter on ~" (Mirkwood Nurturer), an activation restriction (Rescue Girl).
    let does = [". surveil 1", ". scry 1", ". if you do, put a +1/+1 counter on ~", ". activate only during your turn"]
        .iter()
        .fold(does, |d, w| d.strip_suffix(w).unwrap_or(d));
    // ("Return up to one (other) target permanent you control" - Mischievous Pup - and
    // "up to one target nonland, nontoken permanent" - Justice: one target, perhaps none;
    // `Target::other` keeps the source out.)
    [
        "return target ",
        "return up to one target ",
        "return up to one other target ",
        "return another target ",
    ]
    .iter()
    .find_map(|w| does.strip_prefix(w))
    .and_then(|r| r.strip_suffix(" to its owner's hand"))
    .or_else(|| {
        // "Target creature's owner puts it on their choice of the top or bottom of their
        // library" (Uneasy Partings): the same one target, put back another way.
        does.strip_prefix("target ")
            .and_then(|r| r.strip_suffix("'s owner puts it on their choice of the top or bottom of their library"))
    })
    .or_else(|| {
        // "The owner of up to one other target nonland permanent puts it on ..." (Plan for
        // All Outcomes).
        ["the owner of target ", "the owner of up to one target ", "the owner of up to one other target "]
            .iter()
            .find_map(|w| does.strip_prefix(w))
            .and_then(|r| r.strip_suffix(" puts it on their choice of the top or bottom of their library"))
    })
    .is_some_and(|what| !what.contains('.') && !what.contains("target") && !what.contains(" and "))
}

/// Wordings the pump and grant effects treat specially (the target of another effect, a
/// choice the text describes, a second creature): not announced yet.
const ANNOUNCE_PUMP_NOT_YET: &[&str] = &[
    "do the same for",
    "your choice of",
    "for as long as",
    "fight",
    "each other",
    "up to",
];

/// Wordings the +1/+1 counter effect treats specially (connive, Black Widow's choice,
/// tokens just made, counters spread out): not announced yet.
const ANNOUNCE_COUNTERS_NOT_YET: &[&str] = &[
    "connive",
    "if you don't",
    "each of them",
    "distribute",
    "if it's a creature",
    "for each",
];

/// Wordings the damage effect treats specially (several targets, divided damage, damage by
/// another source, a player named by the text): not announced yet.
const ANNOUNCE_DAMAGE_NOT_YET: &[&str] = &[
    "each opponent",
    "each player",
    "divided",
    "other target",
    "each of",
    "dealt damage this way",
    "gains \"{t}",
    "loyalty",
    "player has exactly",
    "may put it on the top",
    "fight",
    // (A creature of ours that deals the damage, chosen too: "target creature you control
    // deals damage equal to its power to ...", Bite Down; "then that creature deals".)
    "creature you control deals",
    "that creature deals",
];

/// Optional abilities whose "may" is more than doing it or not (a reflexive "when you do",
/// copies with new targets, a cast permission): not announced yet.
const OPTIONAL_NOT_YET: &[&str] = &["when you do", "new targets", "you may cast", "you may play"];

/// Rules text the resolver reads to treat a target specially. An ability with any of it
/// keeps choosing at resolution until the step that teaches that case.

const ANNOUNCE_NOT_YET: &[&str] = &[
    "odd or even",
    "mana value x",
    "all other permanents with the same name",
    "controller may search",
    "up to that many target",
    "choose target creature you control.",
    "target opponent",
    "target player",
    "equipped creature",
    "enchanted creature",
    "that player controls",
    "defending player",
    "another",
    "put all cards exiled this way",
    "shuffles it into",
    "shuffle it into",
    "target equipment",
    "return",
];

/// The targets this ability chooses on announcement, in the order its effects ask for
/// them, or `None` when it still chooses as it resolves. The whole ability moves or none
/// of it does (design R13): every effect must be of a kind that can take stored targets.
/// So far: one "destroy target ...", "exile target ..." or "deals N damage to (any) target
/// ..." effect; or a pump, grant, -N/-N or +1/+1 counter on one target creature, which may
/// be followed by more of the same on that creature and "you gain N life"; a single target,
/// no mode, condition, option or cost on resolution.
pub fn announce_slots(ab: &SimAbility) -> Option<Vec<Slot<'_>>> {
    let held = ab.memo.slots.get_or_init(|| HeldSlot::read(ab));
    #[cfg(any(test, feature = "verify-facts"))]
    assert_eq!(*held, HeldSlot::read(ab), "announced targets of {:?}", ab.text);
    let slots = held.as_ref()?.iter().map(|s| Slot {
        effect: s.effect,
        target: &s.target,
        harmful: s.harmful,
        kind: s.kind,
    });
    Some(slots.collect())
}

/// The targets the mode `view` (`SimAbility::mode_views`) chooses as it is announced: none
/// for a mode that targets nothing; `None` when it still chooses as it resolves.
pub fn mode_slots(view: &SimAbility) -> Option<Vec<Slot<'_>>> {
    // ("Counter target spell": a counterspell is cast by `ai::respond_to_spell`. "Target
    // player creates a 6/5 ... token" - Atlantis Attacks: that player is always its caster.)
    let nothing = !view.text.contains("target")
        || view.effects.as_slice() == [Effect::CounterSpell]
        || matches!(&view.effects[..], [Effect::Rule(l)] if l == super::special::COUNTER_ABILITY)
        || view.text.starts_with("target player creates ") && view.text.matches("target").count() == 1;
    if nothing { Some(Vec::new()) } else { announce_slots(view) }
}

/// The slots `a` holds the targets of, for ability `ab`: a modal one's are those of its
/// chosen modes, in order.
pub fn announced_slots<'a>(ab: &'a SimAbility, a: &super::state::Announced) -> Option<Vec<Slot<'a>>> {
    let Some(modes) = &a.modes else {
        return announce_slots(ab);
    };
    let mut out = Vec::new();
    for &(m, _) in modes {
        out.extend(mode_slots(ab.mode_views.get(m)?)?);
    }
    Some(out)
}

/// "Target artifact you control becomes a copy of a second target artifact you control"
/// (Shuri): one slot, the one that changes and then the one it copies.
pub(crate) fn copies_a_second_target(text: &str) -> bool {
    text.contains("target artifact you control becomes a copy of a second target artifact you control")
}

/// "Exchange control of two target nonland permanents that share a card type" (Burglar's
/// Plot): one slot of two ids, any two such permanents.
pub(crate) fn exchanges_two_targets(text: &str) -> bool {
    text.starts_with("exchange control of two target nonland permanents that share a card type")
}

/// "Choose target creature you own. ... Return each chosen creature to your hand" (The
/// Eagles Are Coming!): one slot, of any number of creatures when kicked.
pub(crate) fn returns_chosen_creatures(text: &str) -> bool {
    text.starts_with("choose target creature you own. return each chosen creature to your hand")
}

/// "Target creature you own" (Charming Prince, The Eagles Are Coming!): whoever controls it,
/// and not one of another player's that we took (CR 108.3): `Game::owned_targets`.
pub(crate) fn targets_what_you_own(text: &str) -> bool {
    text.contains("target creature you own")
}

/// "Draw X cards, where X is the number of cards that were put into target player's
/// graveyard from their library this turn" (Cruel Calculations).
pub(crate) fn draws_for_a_milled_player(text: &str) -> bool {
    text.contains("the number of cards that were put into target player's graveyard from their library this turn")
}

/// "Put a hone counter on ~ for each creature target opponent controls. Attach ~ to up to one
/// target creature you control" (Sting): a player, then a creature.
pub(crate) fn hones_and_attaches(text: &str) -> bool {
    text.contains("for each creature target opponent controls. attach ~ to up to one target creature you control")
}

/// "Untap target creature you control. It gets +2/+2 ... If it's a Dwarf, you may attach an
/// Equipment you control to it" (Vow to Erebor): one creature for all of it.
pub(crate) fn untaps_pumps_and_equips(text: &str) -> bool {
    text.starts_with("untap target creature you control. it gets +")
        && text.contains("you may attach an equipment you control to it")
        && text.matches("target").count() == 1
}

/// "Target creature or planeswalker ... loses all abilities until end of turn. Target
/// creature you control deals damage equal to its power to that permanent" (Flourishing
/// Grapple): theirs, then ours.
pub(crate) fn blanks_and_bites(text: &str) -> bool {
    text.contains(" loses all abilities until end of turn. target creature you control deals damage equal to its power to that permanent")
}

/// "Return target land card from your graveyard to the battlefield" (Primal Witchstalker).
pub(crate) fn returns_a_land_card(text: &str) -> bool {
    after_trigger(text).starts_with("return target land card from your graveyard to the battlefield")
}

/// "Target player gains 2 life, then searches their library for a basic land card, puts it
/// onto the battlefield tapped, then shuffles" (Restorative Technique).
pub(crate) fn gains_then_searches(text: &str) -> bool {
    text.starts_with("target player gains 2 life, then searches their library for a basic land card, puts it onto the battlefield tapped, then shuffles.")
}

/// "Choose target opponent and up to one target creature they control. They reveal their
/// hand. ..." (Cloak and Dagger): one slot, the player and then the creature, if any.
pub(crate) fn picks_an_opponent_and_a_creature(text: &str) -> bool {
    after_trigger(text).starts_with("choose target opponent and up to one target creature they control. they reveal their hand")
}

/// "Whenever you gain life, choose up to that many target creatures you control. Put a +1/+1
/// counter on each of them" (Heroic Feast): the life gained is known as it triggers.
fn grows_as_many_as_gained(text: &str) -> bool {
    text.trim_end_matches('.') == "whenever you gain life, choose up to that many target creatures you control. put a +1/+1 counter on each of them"
}

/// "Any number of target creatures you control gain indestructible" (Divine Resilience,
/// kicked): one slot of them all.
pub(crate) fn protects_any_number(text: &str) -> bool {
    text.starts_with("if ~ was kicked, any number of target creatures you control gain ")
}

/// "Gain control of up to two target creatures with total mana value 6 or less" (The Super
/// Hero Civil War): one slot of up to two.
pub(crate) fn takes_two_within_a_total(text: &str) -> bool {
    text.contains("gain control of up to two target creatures with total mana value ")
}

/// "Return ~ from your graveyard to the battlefield attached to target creature you control
/// with power 1 or less" (Eagle's Rescue).
pub(crate) fn returns_attached_to_a_target(text: &str) -> bool {
    text.contains("return ~ from your graveyard to the battlefield attached to target creature you control with power 1 or less")
}

pub(crate) static OWN_SMALL_CREATURE: std::sync::LazyLock<crate::abilities::Target> =
    std::sync::LazyLock::new(|| crate::abilities::target_of("creature you control with power 1 or less", false));

/// "Exile target creature card from a graveyard that was put there this turn. Create a token
/// that's a copy of it" (Abyssal Harvester).
pub(crate) fn exiles_a_fresh_creature_card(text: &str) -> bool {
    text.contains("exile target creature card from a graveyard that was put there this turn. create a token")
}

/// "Exile up to one target Equipment attached to that creature" (Fiery Annihilation).
pub(crate) fn exiles_its_equipment(text: &str) -> bool {
    text.contains("exile up to one target equipment attached to that creature")
}

/// "Exile up to two target cards from a single graveyard" (Soul-Shackled Zombie): one slot.
pub(crate) fn exiles_two_graveyard_cards(text: &str) -> bool {
    text.contains("exile up to two target cards from a single graveyard")
}

/// The slots of abilities read from their whole text, whose effects hold no target of
/// their own (or not all of them).
fn one_card_slots(ab: &SimAbility) -> Option<Vec<Slot<'_>>> {
    let text = ab.text.as_str();
    let slot = |effect, target, harmful, kind| Slot { effect, target, harmful, kind };
    match ab.effects.as_slice() {
        [Effect::Copy] if copies_a_second_target(text) => {
            Some(vec![slot(0, &*OWN_PERMANENT, false, SlotKind::Perm)])
        }
        [Effect::Rule(_)] if exchanges_two_targets(text) => {
            Some(vec![slot(0, &*ANY_PERMANENT, false, SlotKind::Perm)])
        }
        [Effect::Bounce(_), Effect::Tokens { .. }] if returns_chosen_creatures(text) => {
            Some(vec![slot(0, &*ANY_CREATURE, false, SlotKind::Perm)])
        }
        [Effect::Drain { each: false, .. }] if matches!(ab.cond, Cond::OpponentLifeExactly(_)) => {
            Some(vec![slot(0, &*TARGET_PLAYER, true, SlotKind::Player)])
        }
        [Effect::Draw { .. }] if draws_for_a_milled_player(text) => {
            Some(vec![slot(0, &*TARGET_PLAYER, false, SlotKind::Player)])
        }
        [Effect::OtherCounters(_), Effect::Attach] if hones_and_attaches(text) => Some(vec![
            slot(0, &*TARGET_PLAYER, false, SlotKind::Player),
            slot(1, &*OWN_CREATURE, false, SlotKind::Perm),
        ]),
        [Effect::Untap(_), Effect::Pump { .. }, Effect::Attach] if untaps_pumps_and_equips(text) => {
            Some(vec![slot(0, &*OWN_CREATURE, false, SlotKind::Perm)])
        }
        [Effect::Lock { target, .. }, Effect::Damage { .. }] if blanks_and_bites(text) => Some(vec![
            slot(0, target, true, SlotKind::Pick),
            slot(1, &*OWN_CREATURE, false, SlotKind::Fighter),
        ]),
        [Effect::FetchLand { .. }] if returns_a_land_card(text) => {
            Some(vec![slot(0, &*GRAVEYARD_CARD, false, SlotKind::Card)])
        }
        // "You control target opponent during their next turn" (Construct a Cosmic Cube).
        [Effect::Rule(l)]
            if l == "you control an opponent's next turn" && text.contains("you control target opponent during their next turn") =>
        {
            Some(vec![slot(0, &*TARGET_PLAYER, true, SlotKind::Player)])
        }
        // "Target opponent exiles the top five cards of their library" (Doom Reigns Supreme),
        // "exile the top X cards of target opponent's library" (Inside Information).
        [Effect::FreeSpell] if text.contains("target opponent exiles the top ") && text.matches("target").count() == 1 => {
            Some(vec![slot(0, &*TARGET_PLAYER, true, SlotKind::Player)])
        }
        [Effect::Dig]
            if text.starts_with("exile the top x cards of target opponent's library. you may play those cards ")
                && text.matches("target").count() == 1 =>
        {
            Some(vec![slot(0, &*TARGET_PLAYER, true, SlotKind::Player)])
        }
        [Effect::GainLife(_), Effect::FetchLand { .. }, Effect::PlusCounters { to, .. }] if gains_then_searches(text) => Some(vec![
            slot(0, &*TARGET_PLAYER, false, SlotKind::Player),
            slot(2, to, false, SlotKind::Pick),
        ]),
        [Effect::Discard { opponents: true }] if picks_an_opponent_and_a_creature(text) => {
            Some(vec![slot(0, &*TARGET_PLAYER, true, SlotKind::Player)])
        }
        [Effect::PlusCounters { to, .. }] if grows_as_many_as_gained(text) => {
            Some(vec![slot(0, to, false, SlotKind::Pick)])
        }
        [Effect::Grant { .. }] if protects_any_number(text) => {
            Some(vec![slot(0, &*OWN_CREATURE, false, SlotKind::Perm)])
        }
        [Effect::GainControl(t)] if takes_two_within_a_total(text) => {
            Some(vec![slot(0, t, true, SlotKind::Perm)])
        }
        [Effect::Reanimate] if returns_attached_to_a_target(text) => {
            Some(vec![slot(0, &*OWN_SMALL_CREATURE, false, SlotKind::Perm)])
        }
        [Effect::ItemTokens { .. }] if exiles_a_fresh_creature_card(text) => {
            Some(vec![slot(0, &*GRAVEYARD_CARD, false, SlotKind::Card)])
        }
        [Effect::Damage { to, .. }, Effect::Exile { .. }] if exiles_its_equipment(text) => Some(vec![
            slot(0, to, true, SlotKind::Damage),
            slot(1, &*ANY_PERMANENT, true, SlotKind::Perm),
        ]),
        [Effect::Rule(l), Effect::GainLife(_), Effect::Drain { each: true, .. }]
            if l == "exiles a graveyard card" && exiles_two_graveyard_cards(text) =>
        {
            Some(vec![slot(0, &*GRAVEYARD_CARD, false, SlotKind::Card)])
        }
        // (Reflexive parts, `reflexive_view`: "when you do, ...".)
        [Effect::Damage { to, .. }] | [Effect::Damage { to, .. }, Effect::Amass(_)]
            if text.starts_with("when you do, ") && hits_with_sacrificed_power(text) =>
        {
            Some(vec![slot(0, to, true, SlotKind::Damage)])
        }
        [Effect::Damage { to, .. }] if text.starts_with("when you do, ") && bites_once_equipped(text) => {
            Some(vec![slot(0, to, true, SlotKind::Damage)])
        }
        [Effect::Lock { target, .. }, Effect::OtherCounters(_)]
            if text.strip_prefix("when you do, ").is_some_and(taps_that_many) =>
        {
            Some(vec![slot(0, target, true, SlotKind::Pick)])
        }
        [Effect::Attach] if equips_its_host(text) => {
            Some(vec![slot(0, &*ANY_PERMANENT, false, SlotKind::Perm)])
        }
        [Effect::Attach, Effect::Damage { .. }] if equips_a_target(text) => {
            Some(vec![slot(0, &*ANY_PERMANENT, false, SlotKind::Perm)])
        }
        [Effect::Copy] if copies_a_creature_or_card(text) => {
            Some(vec![slot(0, &*ANY_CREATURE, false, SlotKind::Perm)])
        }
        [Effect::FreeSpell, Effect::Recast] if copies_a_card_of_each_type(text) => {
            Some(vec![slot(0, &*GRAVEYARD_CARD, false, SlotKind::Card)])
        }
        [Effect::PlusCounters { .. }, Effect::Rule(l)] if l == "doubles counters" && distributes_counters(text) => {
            Some(vec![slot(0, &*ANY_CREATURE, false, SlotKind::Divided)])
        }
        _ => None,
    }
}

/// Why an ability doesn't choose its targets on announcement yet (`announce_slots`): the
/// shapes still left to the at-resolution path, for `sim_coverage --gaps`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnounceGap {
    /// Not a spell ability, nor a triggered or activated one.
    Trigger,
    Condition,
    Optional,
    Modal,
    /// A cost paid as it resolves.
    Pays,
    /// Some effects happen only if a card is of a kind.
    Gated,
    NoEffect,
    /// A wording `ANNOUNCE_NOT_YET` holds.
    Wording(&'static str),
    /// Effect number k is of a kind that doesn't announce yet (or with this wording).
    Effect(usize),
    /// Effect number k's target isn't one plain permanent (several, a player, a spell...).
    NotPlain(usize),
    /// The text names more targets than the slots hold.
    TargetCount,
}

/// `announce_slots`, or why not.
pub fn announce_slots_or_gap(ab: &SimAbility) -> Result<Vec<Slot<'_>>, AnnounceGap> {
    use crate::abilities::{Kind, Whose};
    use crate::restrict::PREV;
    use AnnounceGap as G;
    if !(matches!(ab.trig, Trig::Spell) || announces_on_stack(&ab.trig)) {
        return Err(G::Trigger);
    }
    // A condition of the game's state on a triggered or activated ability ("∞ — At the
    // beginning of your end step", "if you control five or more Forests"): it is checked as
    // the ability goes on the stack (`Game::announce_on_stack`, CR 603.4), and the targets
    // are chosen only if it holds. What the ability itself carries (kicker, X, the
    // triggering creature, a resolution count) is not checked there yet.
    // ("When ~ enters, if it was kicked, ..." - Gatekeeper of Malakir: the trigger carries
    // whether it was, `Pending::kicked`.)
    if !matches!(ab.cond, Cond::Always)
        && !(announces_on_stack(&ab.trig)
            && (cond_of_state(&ab.cond) || matches!(ab.cond, Cond::Kicked | Cond::WasCast)))
        // (A spell's kicker, gift or teamwork is known as it is cast: `announced_spell_as`.)
        && !(matches!(ab.trig, Trig::Spell) && spell_cond(&ab.cond, CastAs::default()).is_some())
    {
        return Err(G::Condition);
    }
    // ("You may destroy target ...": the target is chosen as the ability goes on the stack,
    // CR 603.3d; whether to do it, as it resolves.)
    let plays_grave_card = exiles_graveyard_card_to_play(&ab.text);
    // ("You may cast ~ for as long as it remains exiled" - Emrakul - is a permission, not a
    // choice of doing it.)
    // ("You may play / cast those cards" - Doom, Inside Information, Cloak and Dagger - comes
    // after the target.)
    let may_after = one_card_slots(ab).is_some();
    if ab.optional && !may_after && !plays_grave_card && !recasts_one_target(&ab.text) && !upgrades_a_land(&ab.text) && OPTIONAL_NOT_YET.iter().any(|w| ab.text.contains(w)) {
        return Err(G::Optional);
    }
    if ab.modal {
        return Err(G::Modal);
    }
    // (An effect with code of its own says what it targets.)
    if let Some(s) = super::special::slot_of(&ab.effects) {
        if s.is_empty() {
            return Err(G::NoEffect);
        }
        return Ok(s
            .into_iter()
            .map(|(kind, target, harmful)| Slot { effect: 0, target, harmful, kind })
            .collect());
    }
    // "Whenever ~ attacks, you may pay {R}. If you do, target creature can't block this
    // turn" (Frenzied Goblin): the target is chosen as the trigger goes on the stack (CR
    // 603.3d), the mana paid as it resolves. Only a plain mana payment before all of the
    // effects; others (sacrifices, "when you do") still choose on resolution.
    if let Some(pc) = &ab.pay {
        let plain_pay = pc.optional
            && pc.cond.is_none()
            && matches!(&pc.cost, ResCost::Mana(m) if !m.x)
            && pc.skip_from == 0
            && pc.first == 0
            && announces_on_stack(&ab.trig)
            && ab.text.contains(". if you do, ")
            && !ab.text.contains("when you do");
        if !plain_pay {
            return Err(G::Pays);
        }
    }
    // "If that creature is a Bear, put a +1/+1 counter on it", "if it's a Zombie card, draw
    // a card": a gated rider on what the ability did (`Game::focus_is`, `last_targets`),
    // chosen nothing of its own. The rest announces as without it.
    // ("You lose 2 life. Destroy target creature or planeswalker" - Vraska's Final Mercy: the
    // life loss before it chooses nothing either.)
    let life_first = ab.effects.len() > 1
        && ab.text.starts_with("you lose ")
        && matches!(&ab.effects[0], Effect::Rule(l) if l.starts_with("you lose ") && l.ends_with(" life"));
    let gated = |k: usize| {
        ab.gate.as_ref().is_some_and(|g| (g.from as usize..g.to as usize).contains(&k)) || life_first && k == 0
    };
    if let Some(g) = &ab.gate {
        let rider = |e: &Effect| match e {
            Effect::Draw { amount, you: true } => !amount.x,
            Effect::GainLife(n) => !n.x,
            Effect::PlusCounters { to, .. } | Effect::Grant { to, .. } | Effect::Pump { to, .. } => {
                !to.mass && (to.kind == Kind::It || to.restr.has(PREV))
            }
            _ => false,
        };
        if g.from == 0 || !(g.from as usize..g.to as usize).all(|k| ab.effects.get(k).is_some_and(rider)) {
            return Err(G::Gated);
        }
    }
    // (Old Fat Spider's chapter II has no effect of its own to read: the resolver does it
    // from the text, `Game::resolve_pending_inner`, with a plain `choose`.)
    if ab.effects.is_empty() && prevents_one_creatures_damage(&ab.text) {
        return Ok(vec![Slot {
            effect: 0,
            target: &*ANY_CREATURE,
            harmful: true,
            kind: SlotKind::Pick,
        }]);
    }
    if ab.effects.is_empty() {
        return Err(G::NoEffect);
    }
    if let Some(harmful) = until_next_turn_pump(ab) {
        return Ok(vec![Slot {
            effect: 0,
            target: &*ANY_CREATURE,
            harmful,
            kind: SlotKind::Pick,
        }]);
    }
    if copies_keywords_of_target(ab) {
        return Ok(vec![Slot {
            effect: 1,
            target: &*ANOTHER_CREATURE,
            harmful: false,
            kind: SlotKind::Keywords,
        }]);
    }
    if let Some(slots) = one_card_slots(ab) {
        return Ok(slots);
    }
    // ("For each opponent, exile up to one target ... that player controls": one target per
    // opponent, `PER_OPPONENT`.)
    let per_opponent = ab.text.contains("for each opponent, ");
    let returns = returns_graveyard_card(&ab.text)
        || blinks_one_target(&ab.text)
        || blinks_anyones(&ab.text)
        || blinks_up_to_two(&ab.text)
        || blinks_artifact_or_creature(&ab.text)
        || bounces_per_opponent(&ab.text)
        || returns_fresh_card(&ab.text)
        || lends_a_return(&ab.text)
        || returns_two_cards(&ab.text)
        || blinks_two(&ab.text)
        || bounces_two_players_creatures(&ab.text)
        || bounces_one_target(&ab.text)
        || bounces_one_or_two(&ab.text);
    // (One player-targeting effect, and perhaps "you gain N life".)
    let sac_gain = ab.text.contains("sacrifices a creature. you gain life equal to that creature's");
    let gains = |e: &Effect| matches!(e, Effect::GainLife(n) if !n.x || sac_gain);
    // "Target player investigates. Target creature gets +1/+0 ..." (Panther Pounce): a
    // player for the first effect, then targets of its own for the rest.
    let player_first = matches!(ab.effects.first(), Some(Effect::ItemTokens { kind, amount }) if kind == "clue" && !amount.x)
        && after_trigger(ab.text.split_once(": ").map_or(ab.text.as_str(), |x| x.1))
            .starts_with("target player investigates. ")
        && ab.text.matches("target player").count() == 1
        && !ab.text.contains("target opponent");
    let vitriol = hurts_then_picks_a_card(&ab.text)
        && matches!(ab.effects.as_slice(), [Effect::Drain { amount, each: false }, Effect::Discard { opponents: true }] if !amount.x);
    let pair = pits_two_targets(&ab.text) || moves_target_equipment(&ab.text);
    let rebuke = matches!(ab.effects.as_slice(), [Effect::Bounce(t)] if bounces_all_of_target_player(&ab.text, t))
        || shrinks_a_players_creatures(&ab.text);
    let draw_lose = draws_and_loses(&ab.text)
        && matches!(ab.effects.as_slice(), [Effect::Draw { amount, .. }, Effect::Rule(l)] if !amount.x && l.starts_with("you lose "));
    // "Two target players each draw a card" (Gleaming Splendor): two players, not the same
    // one twice (CR 115.3), held as one slot of two ids (`Effect::Draw`).
    let two_players_draw = matches!(ab.effects.as_slice(), [Effect::Draw { .. }])
        && ab.text.split_once(": ").map_or(ab.text.as_str(), |x| x.1).trim_end_matches('.')
            == "two target players each draw a card";
    // "Choose target creature you control. Until end of turn, double its power and
    // toughness and it gains trample" (World War Hulk III): one creature of ours, which
    // every effect after it means (`Game::pick`).
    let doubles_chosen = after_trigger(ab.text.split_once(" — ").map_or(ab.text.as_str(), |x| x.1)).starts_with(
        "choose target creature you control. until end of turn, double its power and toughness",
    ) && ab.text.matches("target").count() == 1;
    let gain_target = target_player_gains(&ab.text)
        && ab.effects.len() == 2
        && matches!(ab.effects[1], Effect::GainLife(n) if !n.x);
    let one_player = ab.effects.iter().filter(|e| !gains(e)).count() == 1
        && ab.effects.iter().filter(|e| !gains(e)).all(|e| targets_one_player(&ab.text, e))
        && !ab.text.contains("each player gains");
    // What the ability does, after its cost and its trigger condition: "another" there
    // ("another target creature") is a target restriction not taught yet; in the trigger
    // ("whenever ~ or another creature you control dies", Vengeful Bloodwitch) it isn't.
    let does = after_trigger(ab.text.split_once(": ").map_or(ab.text.as_str(), |x| x.1));
    // ("Another target creature you control gets +2/+0": `Game::candidates` reads
    // "another" in the text and keeps the source out, for the picks that go through it -
    // checked once the slots are known.)
    let another_target = does.matches("another").count() == 1 && does.contains("another target ");
    let two_kinds = destroys_and_grows_a_team(&ab.text) && ab.effects.len() == 2
        || hurts_one_and_a_player(&ab.text) && ab.effects.len() == 2;
    let settles = exiles_a_players_attackers(&ab.text) && ab.effects.len() == 1;
    let gives = gives_a_target_away(&ab.text) && ab.effects.len() == 1;
    if let Some(w) = ANNOUNCE_NOT_YET.iter().find(|w| {
        (if ["another", "equipped creature", "enchanted creature"].contains(w) {
            does.contains(*w)
        } else {
            ab.text.contains(*w)
        })
            // ("Whenever equipped creature attacks, tap target creature defending player
            // controls": Captain America's Shield. The tap picks among that player's.)
            && !(**w == "defending player" && matches!(ab.effects.first(), Some(Effect::Lock { .. })) && ab.effects.len() == 1)
            && !(per_opponent && **w == "that player controls")
            // ("Whenever ~ deals combat damage to a player, you may destroy target artifact
            // or enchantment that player controls" - Trygon Predator: `Game::candidates`
            // keeps to the players it hit this turn, known as the trigger goes on the stack.)
            && !(**w == "that player controls"
                && ab.text.matches("that player").count() == 1
                && ab.text.starts_with("whenever ~ deals combat damage to a player, ")
                && !does.contains("deals combat damage to a player"))
            && !(returns && (**w == "return" || **w == "another"))
            && !(another_target && **w == "another")
            && !((plays_grave_card || pair) && **w == "target equipment")
            && !((vitriol || gives) && **w == "target opponent")
            && !((two_kinds || settles) && **w == "target player")
            && !(one_player && (**w == "target opponent" || **w == "target player"))
            && !(player_first && **w == "target player")
            // ("Target player or planeswalker" is a slot of its own: `Effect::Damage`.)
            && !(ab.text.contains("target player or planeswalker") && **w == "target player")
            && !((draw_lose || gain_target || rebuke || two_players_draw) && **w == "target player")
            && !(rebuke && **w == "return")
            && !(doubles_chosen && **w == "choose target creature you control.")
            && !(**w == "enchanted creature" && exiles_for_a_copy(&ab.text))
            && !(**w == "another" && adds_each_counter(&ab.text))
            // ("If you control another Hero, ~ deals 1 damage to target opponent": Human Torch.)
            && !(**w == "another" && one_player && does.starts_with("if you control another "))
            && !((**w == "return" || **w == "shuffles it into") && exiles_one_and_more(ab))
            // ("Destroy target nonland permanent and all other permanents with the same
            // name" - Maelstrom Pulse: the destroy's own, no second target.)
            && !(**w == "all other permanents with the same name"
                && matches!(ab.effects.as_slice(), [Effect::Destroy(_)]))
            && !((**w == "target player" || **w == "target opponent") && copies_a_players_creatures(&ab.text))
            // ("Destroy target land. Its controller may search ...": the destroy's own.)
            && !(**w == "controller may search"
                && matches!(ab.effects.first(), Some(Effect::Destroy(_))))
    }) {
        return Err(G::Wording(w));
    }
    let text = ab.text.as_str();
    let one_or_none = text.matches("up to").count() == 1
        && text.contains("up to one target creature")
        && text.matches("target").count() == 1;
    // ("Target creature you control gets +X/+X until end of turn. Then it fights up to one
    // target creature you don't control" (Primal Might): the pump picks the fighter, then
    // `SlotKind::Fight` takes it, as with counters.)
    let pump_ok = !ANNOUNCE_PUMP_NOT_YET.iter().any(|w| {
        text.contains(w) && !(*w == "fight" && text.contains("then it fights"))
            && !(*w == "up to" && text.contains("then it fights up to one target"))
            // ("Put a +1/+1 counter on up to one target creature. It gains vigilance" -
            // Tam's Resistance; "up to one target creature you control can't be blocked this
            // turn" - Kaito: one target, perhaps none.)
            && !(*w == "up to" && one_or_none)
    });
    // "Target creature you control gains hexproof for as long as ~ remains on the
    // battlefield" (Old Fat Spider Can't See Me): lost again when the source leaves.
    let while_on = text.contains(" for as long as ~ remains on the battlefield")
        && !ANNOUNCE_PUMP_NOT_YET.iter().any(|w| *w != "for as long as" && text.contains(w));
    // "Put a trample counter on target creature" is a counter, not a grant (`Effect::Grant`).
    let grant_ok = |keywords: &[String]| {
        (pump_ok || while_on)
            && !keywords
                .iter()
                .any(|k| text.contains(&format!("{k} counter on")))
    };
    let only = (0..ab.effects.len()).filter(|&k| !gated(k)).count() == 1;
    // What may follow one target and choose nothing: a scry or surveil, a counter on the
    // source, a fixed life gain (Diviner of Victory, Mirkwood Nurturer, Scavenging Ooze).
    let riders_only = ab.effects.len() > 1
        && ab.effects[1..].iter().all(|e| match e {
            Effect::Scry(n) => !n.x,
            Effect::PlusCounters { to, .. } => to.kind == Kind::It && !to.restr.has(PREV) && !to.mass,
            Effect::GainLife(n) => !n.x && !text_has_each_gain(&ab.text),
            // ("... tapped and attacking with a finality counter on it" - Grim Reaper.)
            Effect::OtherCounters(c) => c == "finality" && ab.text.contains(" with a finality counter on it"),
            // "... Each opponent loses 2 life" (Gollum the Abandoned): no target.
            Effect::Drain { amount, each: true } => {
                !amount.x && ab.text.contains(". each opponent loses ") && ab.text.matches("target").count() == 1
            }
            _ => false,
        });
    let bounce_riders = riders_only && matches!(ab.effects.first(), Some(Effect::Bounce(_)));
    // ("Return target permanent card from your graveyard to your hand. You gain 4 life"
    // - Restore with Empathy; "... Put two +1/+1 counters on ~" - Unliving Legionnaire.)
    let grave_riders = riders_only
        && matches!(ab.effects.first(), Some(Effect::Regrowth | Effect::Reanimate))
        && returns_graveyard_card(&ab.text);
    let ooze = riders_only
        && (ab.text.contains("from a graveyard. if it was a creature card")
            || matches!(&ab.effects[0], Effect::Rule(l) if l == "exiles a graveyard card")
                && ab.effects[1..].iter().all(|e| matches!(e, Effect::Drain { .. })));
    // "Exile up to one target card from a graveyard and put a +1/+1 counter on ~" (Immersturm
    // Predator): the counter, read first, has no target.
    let exile_and_grow = exiles_one_graveyard_card(&ab.text)
        && ab.text.trim_end_matches('.').ends_with(" and put a +1/+1 counter on ~")
        && matches!(ab.effects.as_slice(), [Effect::PlusCounters { amount, to }, Effect::Rule(l)]
            if !amount.x && to.kind == Kind::It && !to.restr.has(PREV) && l == "exiles a graveyard card");
    // What may follow a destroy or exile and still let it announce: the destroyed or exiled
    // permanent's controller gets a token or gains life (Beast Within, Swords to
    // Plowshares: they read this resolution's target, `last_targets` / `last_left`), a
    // +1/+1 counter goes on the source (She-Hulk, Jade Defender), or you gain N life.
    let land_rider = text.contains("controller may search their library for a basic land");
    let after_removal = |e: &Effect| match e {
        // ("You lose life equal to that permanent's mana value" - Feed the Swarm: what the
        // destroy removed, `last_left`.)
        Effect::Rule(l) => {
            l.starts_with("its controller gets a ")
                || l == "its controller gains life equal to its power"
                || l == "you lose life equal to it" && !text.contains("cards drawn this way")
        }
        // "Destroy up to one other target creature. Its controller amasses Goblins X, where
        // X is that creature's power" (Azog): what the destroy removed, `last_left`.
        Effect::Amass(_) => text.contains("its controller amasses"),
        Effect::Copy => exiles_for_a_copy(text),
        // "Reveal cards from the top of your library until you reveal a creature or
        // planeswalker card. Put that card onto the battlefield" (Identity Echo).
        Effect::FreeSpell => text.contains(". reveal cards from the top of your library until you reveal "),
        // "Destroy target creature. If it wasn't attacking, its controller draws a card"
        // (Prophesied End): the destroyed creature's controller.
        Effect::Draw { you: false, .. } => {
            text.contains("if it wasn't attacking, its controller draws")
        }
        Effect::PlusCounters { to, .. } => {
            to.kind == Kind::It && !to.restr.has(PREV) && !to.mass && !text.contains(" fights")
        }
        // "... until ~ leaves the battlefield. You gain 2 life" (Prayer of Binding).
        Effect::GainLife(n) => !n.x && !text.contains("each player gains"),
        // "Exile target creature or planeswalker. ~ deals 1 damage to each opponent"
        // (Extended Absence): no target of its own.
        Effect::Drain { amount, each: true } => {
            !amount.x && text.contains("each opponent") && text.matches("target").count() == 1
        }
        // "Destroy target nonbasic land an opponent controls. That land's controller may
        // search ... You may search your library for a basic land card, put it onto the
        // battlefield" (Demolition Field): the controller's search is the destroy's own
        // (`Effect::Destroy`); ours has no target.
        Effect::FetchLand { .. } => land_rider,
        // "Destroy target creature. Surveil 1" (Hour of Defeat); "... Create a Food token"
        // (Bake into a Pie): ours, no target.
        Effect::Scry(n) => !n.x && (text.contains(". surveil ") || text.contains(". scry ")),
        Effect::ItemTokens { amount, .. } => {
            !amount.x
                && (text.contains(". create a") && !text.contains("its controller creates")
                    // ("They create a Treasure token" - Vraska, the Cutting Glare: the
                    // destroyed permanent's controller, `last_ctrl`.)
                    || text.ends_with(". they create a treasure token."))
        }
        _ => false,
    };
    let removal_first = matches!(ab.effects.first(), Some(Effect::Destroy(_) | Effect::Exile { .. }))
        && ab.effects.len() > 1
        && ab.effects[1..].iter().all(after_removal);
    // "It deals 4 damage to any target and 3 damage to each of up to two other targets"
    // (Drakuseth): three targets, none of them twice (CR 115.3), one slot each; the
    // resolution takes them round by round (`Effect::Damage`).
    let several_damage = ab.effects.len() == 2
        && ab.effects.iter().all(|e| {
            matches!(e, Effect::Damage { amount, to } if !amount.x && to.kind == Kind::AnyTarget && !to.mass)
        })
        && matches!(&ab.effects[1], Effect::Damage { to, .. } if to.count == 2 && to.other)
        && text.matches("target").count() == 2
        && text.contains(" damage to any target and ")
        && text.trim_end_matches('.').ends_with(" damage to each of up to two other targets");
    let mut extra = 0;
    // "Put an indestructible counter on target creature you control" (Claim the Kingdom):
    // the counter gives the keyword (`Effect::Grant` does nothing); the counter's effect
    // picks the creature (`Effect::OtherCounters`, `Game::perm_target`).
    let kw_counter = match ab.effects.as_slice() {
        [Effect::Grant { keywords, .. }, Effect::OtherCounters(k)] => {
            keywords.len() == 1
                && keywords[0] == *k
                && KEYWORDS.iter().any(|(w, _)| *w == k.as_str())
                && text.matches("target").count() == 1
                && ["a", "an"].iter().any(|a| {
                    // ("Put a trample counter on up to one target creature you control. It
                    // becomes a Bear ..." - Beorn the Fierce: perhaps none.)
                    ["target creature you control.", "up to one target creature you control."]
                        .iter()
                        .any(|on| text.contains(&format!(" {a} {k} counter on {on}")))
                })
        }
        _ => false,
    };
    let state_x = announces_on_stack(&ab.trig)
        && (text.contains(", where x is the greatest mana value among cards in your graveyard")
            || text.contains(", where x is ~'s power. ")
            || text.contains(", where x is that spell's mana value")
            || text.ends_with("put a +1/+1 counter on target creature for each land you control."));
    let mut out: Vec<Slot> = Vec::new();
    // The target the effect before chose, for "... and gains trample" (`SlotKind::Same`).
    let mut prev: Option<&crate::abilities::Target> = None;
    let mut attach_prev = false;
    for (k, e) in ab.effects.iter().enumerate() {
        if gated(k) || (bounce_riders || ooze || grave_riders) && k > 0 || exile_and_grow && k == 0 {
            continue;
        }
        let slot = |target, harmful, kind| Slot {
            effect: k,
            target,
            harmful,
            kind,
        };
        // What may follow on a target already chosen: a second effect on the same target,
        // which takes the first's choice; "it gains hexproof" (the target just chosen, read
        // back by `prev_ids`); "you gain 2 life" (no target).
        if vitriol {
            out.push(slot(&*TARGET_PLAYER, true, if k == 0 { SlotKind::Player } else { SlotKind::Same }));
            continue;
        }
        if two_kinds {
            match e {
                Effect::Destroy(t) => out.push(slot(t, true, SlotKind::Destroy)),
                Effect::Damage { to, .. } => out.push(slot(to, true, SlotKind::Damage)),
                _ => out.push(slot(&*TARGET_PLAYER, matches!(e, Effect::Drain { .. }), SlotKind::Player)),
            }
            continue;
        }
        if settles {
            out.push(slot(&*TARGET_PLAYER, true, SlotKind::Player));
            continue;
        }
        if gives {
            out.push(slot(&*OWN_PERMANENT, false, SlotKind::Perm));
            continue;
        }
        if copies_one_target(text) {
            if matches!(e, Effect::Copy) {
                let t = if text.contains("target creature you control") { &*OWN_CREATURE } else { &*ANY_PERMANENT };
                out.push(slot(t, false, SlotKind::Perm));
            }
            continue;
        }
        if draw_lose {
            out.push(slot(&*TARGET_PLAYER, false, if k == 0 { SlotKind::Player } else { SlotKind::Same }));
            continue;
        }
        if rebuke {
            // (Gnashing of Teeth is read as two effects; the first shrinks them.)
            if k == 0 {
                out.push(slot(&*TARGET_PLAYER, true, SlotKind::Player));
            }
            continue;
        }
        if kw_counter {
            if k == 1 {
                out.push(slot(&*OWN_CREATURE, false, SlotKind::Perm));
            }
            continue;
        }
        if doubles_chosen {
            if k == 0 {
                out.push(slot(&*OWN_CREATURE, false, SlotKind::Pick));
            }
            continue;
        }
        let shape: Option<(&crate::abilities::Target, SlotKind)> = match e {
            Effect::AddMana(_) if only && upgrades_a_land(text) => Some((&*ANY_LAND, SlotKind::Perm)),
            Effect::Proliferate if only && adds_each_counter(text) => {
                Some((&*ANY_PERMANENT, SlotKind::Perm))
            }
            Effect::ItemTokens { .. } if only && copies_a_players_creatures(text) => {
                Some((&*TARGET_PLAYER, SlotKind::Player))
            }
            Effect::Rule(l) if only && l == "can't block this turn" && stops_one_blocker(text) => {
                Some((&*THEIR_CREATURE, SlotKind::Perm))
            }
            Effect::Regrowth if only && returns_two_cards(text) => {
                Some((&*GRAVEYARD_CARD, SlotKind::Card))
            }
            Effect::Fight(_) if only && pits_two_targets(text) => Some((&*ANY_CREATURE, SlotKind::Fight)),
            Effect::Attach if only && moves_target_equipment(text) => {
                Some((&*ANY_PERMANENT, SlotKind::Perm))
            }
            Effect::Recast if only && recasts_one_target(text) => {
                Some((&*GRAVEYARD_CARD, SlotKind::Card))
            }
            Effect::Rule(l) if only && l == "moves its counters" => {
                Some((&*OWN_CREATURE, SlotKind::Perm))
            }
            Effect::Rule(l)
                if only
                    && l == "removes counters"
                    && text.contains("remove up to three counters from another target creature or planeswalker") =>
            {
                Some((&*ANOTHER_CREATURE_OR_WALKER, SlotKind::Perm))
            }
            // "Target creature has base power and toughness 0/0" (Multiply by Zero), "choose
            // up to one other target creature you control. Its base power and toughness
            // become equal to ~'s" (Galion).
            Effect::Rule(l) if only && l == "sets base power/toughness" && sets_one_targets_base(text) => {
                Some((&*ANY_CREATURE, SlotKind::Perm))
            }
            Effect::Regrowth if only && returns_fresh_card(text) => {
                Some((&*GRAVEYARD_CARD, SlotKind::Card))
            }
            Effect::Blink if only && blinks_artifact_or_creature(text) => {
                Some((&*NONTOKEN_ARTIFACT_OR_CREATURE, SlotKind::Blink))
            }
            Effect::Rule(l) if only && l == "doubles counters" && doubles_two_targets(text) => {
                Some((&*OWN_PERMANENT, SlotKind::Perm))
            }
            Effect::Untap(_) if only && untaps_target_lands(text) => Some((&*ANY_LAND, SlotKind::Perm)),
            Effect::Rule(l) if only && l == "recycles a graveyard card" && recycles_one_card(text) => {
                Some((&*GRAVEYARD_CARD, SlotKind::Card))
            }
            Effect::Bounce(_) if only && bounces_two_players_creatures(text) => {
                Some((&*ANY_CREATURE, SlotKind::Perm))
            }
            Effect::Blink if only && blinks_two(text) => Some((&*OWN_PERMANENT, SlotKind::Blink)),
            Effect::Blink if only && blinks_up_to_two(text) => {
                Some((&*OWN_OTHER_NONLAND, SlotKind::Blink))
            }
            _ => None,
        };
        if let Some((t, kind)) = shape {
            out.push(slot(t, false, kind));
            continue;
        }
        if only && matches!(e, Effect::Rule(_)) && makes_an_artifact_creature(text) {
            out.push(slot(&*ARTIFACT_OR_CREATURE, false, SlotKind::Perm));
            continue;
        }
        if two_players_draw {
            out.push(slot(&*TARGET_PLAYER, false, SlotKind::Player));
            continue;
        }
        if gain_target && k == 1 {
            out.push(slot(&*TARGET_PLAYER, false, SlotKind::Player));
            continue;
        }
        if let Some(p) = prev {
            match e {
                Effect::Pump { to, .. } if pump_ok && to == p => {
                    out.push(slot(to, false, SlotKind::Same));
                    continue;
                }
                Effect::Grant { keywords, to, .. } if grant_ok(keywords) && to == p => {
                    out.push(slot(to, false, SlotKind::Same));
                    continue;
                }
                Effect::Pump { to, .. } | Effect::Grant { to, .. }
                    if pump_ok && to.kind == Kind::It && to.restr.has(PREV) =>
                {
                    continue
                }
                Effect::GainLife(n) if !n.x && !text.contains("each player gains") => continue,
                // "Put a +1/+1 counter on it if it's a creature. Put a loyalty counter on it if
                // it's a planeswalker" (Teyo): the target just chosen.
                Effect::PlusCounters { amount, to }
                    if !amount.x && to.restr.has(PREV) && !to.mass
                        && text.contains("put a +1/+1 counter on it if it's a creature") =>
                {
                    continue
                }
                // "Target creature gets +2/+0 and gains first strike until end of turn. Put a +1/+1
                // counter on it" (Charge the Sanctum): the target just chosen.
                Effect::PlusCounters { amount, to }
                    if !amount.x && to.restr.has(PREV) && !to.mass
                        && text.trim_end_matches('.').ends_with(". put a +1/+1 counter on it") =>
                {
                    continue
                }
                Effect::OtherCounters(c)
                    if c == "loyalty" && text.contains("put a loyalty counter on it if it's a planeswalker") =>
                {
                    continue
                }
                // "... Prevent all combat damage that would be dealt to it this turn"
                // (Fleeting Flight): the target just chosen (`last_targets`).
                Effect::Rule(l)
                    if l == "prevents combat damage to or by one creature"
                        && text.contains("combat damage that would be dealt to it this turn") =>
                {
                    continue
                }
                // "... equal to the amount of excess damage dealt to that creature this way"
                // (Goblin Negotiation), "empower Jace X, where X is that excess damage"
                // (Violent Echoes): what the damage before did (`last_excess`), no target.
                Effect::Tokens { .. } | Effect::Empower(_)
                    if matches!(ab.effects[0], Effect::Damage { .. }) && text.contains("excess damage") =>
                {
                    continue
                }
                // The rest of a creature taken until end of turn (Evil's Thrall).
                Effect::GainControl(_) | Effect::Untap(_) | Effect::Grant { .. } | Effect::ItemTokens { .. }
                    if steals_one_for_now(text) =>
                {
                    continue
                }
                // "Draw a card, then discard a card" (Kaito, Cunning Infiltrator).
                Effect::Loot if text.trim_end_matches('.').ends_with(". draw a card, then discard a card") => {
                    continue
                }
                // "... and a plan counter on ~" (Claim the Kingdom): the source's.
                Effect::OtherCounters(c)
                    if text.trim_end_matches('.').ends_with(&format!(" and a {c} counter on ~")) =>
                {
                    continue
                }
                // "That creature gains haste until end of turn" (Halana and Alena).
                Effect::Grant { keywords, to, .. }
                    if to.restr.has(PREV) && !to.mass && grant_ok(keywords)
                        && text.contains(". that creature gains ") =>
                {
                    continue
                }
                // "Target creature gets +2/+2 and gains reach until end of turn. Untap it"
                // (Tethermage's Advantage): the target just chosen (`last_targets`).
                Effect::Untap(_) if text.trim_end_matches('.').ends_with(". untap it") => continue,
                // "... and put a stun counter on it" after a tap (Grappling Kraken).
                Effect::OtherCounters(c)
                    if c == "stun" && matches!(ab.effects[0], Effect::Lock { .. })
                        && (text.contains("stun counter on it")
                            || text.contains("put x stun counters on it")
                            || text.contains("stun counter on each of those creatures")) =>
                {
                    continue
                }
                _ => {}
            }
        }
        // "That creature gains indestructible until end of turn" after an attach (Stolen
        // Stark Tech): the creature it was attached to (`last_targets`).
        if attach_prev {
            if let Effect::Pump { to, .. } | Effect::Grant { to, .. } = e {
                if pump_ok && to.restr.has(PREV) && !to.mass {
                    continue;
                }
            }
            // "Attach it to target creature you control. Untap that creature" (Super Suit).
            if matches!(e, Effect::Untap(_)) && text.trim_end_matches('.').ends_with(". untap that creature") {
                continue;
            }
        }
        if removal_first && k > 0 {
            continue;
        }
        // Counters or a pump on the source before it fights ("put a +1/+1 counter on
        // Abomination. He fights up to one target creature"): no target.
        if let Effect::PlusCounters { to, .. } | Effect::Pump { to, .. } = e {
            if text.contains(" fights") && to.kind == Kind::It && !to.restr.has(PREV) && !to.mass {
                continue;
            }
        }
        // "Target villain you control connives": the draw and discard (`Effect::Loot`) take
        // no target; the +1/+1 counter after them goes on the target.
        if matches!(e, Effect::Loot) && text.contains(" connives") && !tucks_and_connives(text) {
            continue;
        }
        // "Target creature gains \"when ~ dies, return it ...\"": the creature the pump
        // chose, or a choice of its own (`lends_a_return`).
        if lends_a_return(text) {
            match e {
                Effect::Rule(l) if l == "returns when it dies" => {
                    let kind = if prev.is_some() { SlotKind::Same } else { SlotKind::Pick };
                    out.push(slot(&*ANY_CREATURE, false, kind));
                    continue;
                }
                Effect::Rule(_) => continue,
                _ => {}
            }
        }
        // A new target. Destroy and exile take no company yet: what they say after
        // ("its controller ...") reads the destroyed permanent.
        let (t, harmful, kind) = match e {
            Effect::ItemTokens { .. } if k == 0 && player_first => {
                out.push(slot(&*TARGET_PLAYER, false, SlotKind::Player));
                continue;
            }
            Effect::Reanimate | Effect::Regrowth if (only || grave_riders) && returns_graveyard_card(text) => {
                out.push(slot(&*GRAVEYARD_CARD, false, SlotKind::Card));
                continue;
            }
            Effect::Drain { .. }
            | Effect::Mill { .. }
            | Effect::Draw { .. }
            | Effect::Discard { .. }
            | Effect::Edict { .. }
            | Effect::Rule(_)
                if one_player =>
            {
                out.push(slot(&*TARGET_PLAYER, true, SlotKind::Player));
                continue;
            }
            // "... and you gain 1 life" after the player's effect: no target.
            Effect::GainLife(n) if one_player && (!n.x || sac_gain) => continue,
            // "When ~ enters, attach it to target creature you control" (Iron Man Armor),
            // perhaps with "that creature gains indestructible until end of turn" after it.
            Effect::Attach if k == 0 && attaches_to_target(text) => {
                out.push(slot(&*OWN_CREATURE, false, SlotKind::Perm));
                attach_prev = true;
                continue;
            }
            Effect::Prepared
                if only && (text.ends_with("target creature becomes prepared.") || text.contains("target creature that attacked this turn becomes prepared")) =>
            {
                out.push(slot(&*ANY_CREATURE, false, SlotKind::Perm));
                continue;
            }
            // "(When ~ enters,) target creature (an opponent controls) gets -1/-0 until end
            // of turn" (Burrog Befuddler, Fleeting Distraction): one creature, picked as
            // the resolution's own `choose` does.
            Effect::Rule(l) if (only || ooze || exile_and_grow) && l == "exiles a graveyard card" && exiles_one_graveyard_card(text) => {
                out.push(slot(&*GRAVEYARD_CARD, false, SlotKind::Card));
                continue;
            }
            // "Untap target attacking creature. It can't be blocked this turn" (Kiora).
            Effect::Grant { .. } if k == 1 && unblocks_the_untapped(text) => continue,
            Effect::Untap(t) if (only || unblocks_the_untapped(text)) && untaps_one_target(text) => {
                out.push(slot(t, false, SlotKind::Perm));
                continue;
            }
            Effect::Rule(l)
                if only
                    && (l == "weakens a creature's attack" || l == "weakens attackers")
                    && text.matches("target").count() == 1
                    && (text.contains("target creature gets -") || text.contains("target creature an opponent controls gets -"))
                    && (!text.contains("gets -x") || text.contains("where x is the number of cards in your graveyard")) =>
            {
                (weakened_creature(text), true, SlotKind::Pick)
            }
            Effect::ItemTokens { kind, .. } if k == 0 && kind == "copy" && text.starts_with(COPIES_X) => {
                out.push(slot(&*THEIR_CREATURE, true, SlotKind::Perm));
                break;
            }
            Effect::ItemTokens { kind, amount } if only && kind == "copy" && !amount.x && copies_target_creature(text) => {
                out.push(slot(copied_creature(text), false, SlotKind::Perm));
                continue;
            }
            Effect::ItemTokens { kind, amount } if only && kind == "copy" && !amount.x && copies_own_nonland(text) => {
                out.push(slot(&*OWN_OTHER_NONLAND, false, SlotKind::Perm));
                continue;
            }
            // "Tap target creature" (Quake), "tap target creature and put a stun counter on
            // it" (Cryotheory Adept), "tap target creature an opponent controls. That
            // creature can't become untapped ..." (Spider-Woman): a plain pick.
            Effect::Lock { target, .. }
                if k == 0
                    && !LOCK_NOT_YET.iter().any(|w| {
                        // ("Whenever equipped creature attacks, tap ...": the trigger's.)
                        let r = if ["equipped", "enchanted"].contains(w) { does } else { text };
                        // ("For each opponent, tap up to one target creature that player
                        // controls. Put a stun counter on each of those creatures" - Hapatra, the Desert
                        // Frost: one pick per opponent, `PER_OPPONENT`.)
                        r.contains(w)
                            // ("This ability costs {1} less to activate if it targets a
                            // creature with power 3 or less" - Raft Security Officer.)
                            && !(*w == "costs" && text.contains(" less to activate if it targets a creature with power "))
                            && !(*w == "for each opponent"
                                && per_opponent
                                && text.contains("up to one target creature that player controls"))
                    }) =>
            {
                (target, true, SlotKind::Pick)
            }
            Effect::Dig if only && plays_grave_card => {
                out.push(slot(&*GRAVEYARD_CARD, false, SlotKind::Card));
                continue;
            }
            // "Its owner may put it on top of their library. If they do, ~ deals 2 damage to
            // them" (Clash of Elements): the damage is the bounce's own.
            Effect::Bounce(t) if k == 0 && offers_the_top(text) => (t, true, SlotKind::Pick),
            Effect::Damage { .. } if offers_the_top(text) => continue,
            // "... Then up to one target creature you control connives" (Trickster's Stratagem).
            Effect::Bounce(t) if k == 0 && tucks_and_connives(text) => (t, true, SlotKind::Pick),
            Effect::Loot if tucks_and_connives(text) => {
                out.push(slot(&*OWN_CREATURE, false, SlotKind::Perm));
                continue;
            }
            Effect::PlusCounters { .. } if tucks_and_connives(text) => continue,
            Effect::Bounce(t) if only && bounces_one_or_two(text) => (t, true, SlotKind::Pick),
            // "Return target creature to its owner's hand" (Unsummon): a plain pick.
            Effect::Bounce(t) if (only || bounce_riders) && bounces_one_target(text) => {
                (t, t.whose != Whose::Yours, SlotKind::Pick)
            }
            Effect::Blink if only && blinks_one_target(text) => {
                let t = if targets_what_you_own(text) { &*ANOTHER_CREATURE } else { &*OWN_PERMANENT };
                out.push(slot(t, false, SlotKind::Blink));
                continue;
            }
            Effect::Blink if only && blinks_anyones(text) => {
                out.push(slot(&*ANYONES_OTHER_NONLAND, false, SlotKind::Blink));
                continue;
            }
            Effect::Destroy(t) if only || removal_first => {
                (t, t.whose != Whose::Yours, SlotKind::Destroy)
            }
            // (Also "until ~ leaves the battlefield": the source holds the card.)
            Effect::Exile { target, .. } if only || removal_first => {
                (target, target.whose != Whose::Yours, SlotKind::Exile)
            }
            // A bite: ours, then theirs.
            Effect::Damage { to, .. } if only && bites(text) => {
                out.push(slot(biter(text), false, SlotKind::Fighter));
                out.push(slot(to, true, SlotKind::Damage));
                continue;
            }
            // (The creature that grows is the one that bites: chosen as a bite chooses it.)
            Effect::PlusCounters { to, .. } if k == 0 && grows_then_bites(text) => {
                out.push(slot(to, false, SlotKind::Fighter));
                continue;
            }
            Effect::Damage { to, .. } if grows_then_bites(text) => {
                out.push(slot(to, true, SlotKind::Damage));
                continue;
            }
            Effect::Damage { amount, .. } if only && !amount.x && divides_damage(text) => {
                out.push(slot(&*ANY_CREATURE, true, SlotKind::Divided));
                continue;
            }
            Effect::Damage { to, .. } if several_damage => {
                let n = if k == 0 { 1 } else { 2 };
                for _ in 0..n {
                    out.push(slot(to, true, SlotKind::Damage));
                }
                extra += n - 1;
                continue;
            }
            // ("Any other target" - Red Hulk: any target but the source, `Target::other`.)
            Effect::Damage { to, .. }
                if to.whose != Whose::Yours
                    && !ANNOUNCE_DAMAGE_NOT_YET
                        .iter()
                        .any(|w| {
                            text.replace("to any other target", "to any target").contains(w)
                                // ("If a Dragon is dealt damage this way, destroy it" - The
                                // Black Arrow: the same target, destroyed if a Dragon.)
                                && !(*w == "dealt damage this way"
                                    && text.contains(". if a dragon is dealt damage this way, destroy it"))
                        }) =>
            {
                (to, true, SlotKind::Damage)
            }
            Effect::Pump { power, to, .. } if pump_ok => {
                (to, *power < 0 && to.whose != Whose::Yours, SlotKind::Pick)
            }
            Effect::Grant { keywords, to, .. } if grant_ok(keywords) => {
                (to, false, SlotKind::Pick)
            }
            // ("Put X -1/-1 counters on ..., where X is the greatest mana value among cards
            // in your graveyard" - Hapatra: X is the game's, read as the trigger goes on the
            // stack to pick and again as it resolves.)
            // ("For each opponent, ... up to one target creature that player controls": one
            // pick per opponent, perhaps none, `PER_OPPONENT`.)
            Effect::Shrink { amount, to, .. }
                if (!amount.x || state_x)
                    && (pump_ok
                        || per_opponent
                            && only
                            && text.contains("up to one target creature that player controls")
                            && !ANNOUNCE_PUMP_NOT_YET.iter().any(|w| *w != "up to" && text.contains(w))) =>
            {
                (to, to.whose != Whose::Yours, SlotKind::Shrink)
            }
            Effect::GainControl(t) if k == 0 && steals_one_for_now(text) => {
                (t, true, SlotKind::Pick)
            }
            Effect::Bounce(t) if only && bounces_per_opponent(text) => (t, true, SlotKind::Pick),
            Effect::PlusCounters { amount, to }
                if (!amount.x || state_x)
                    && !ANNOUNCE_COUNTERS_NOT_YET.iter().any(|w| {
                        text.contains(w)
                            && !(*w == "connive" && connives_target(text))
                            && !(*w == "for each" && state_x)
                    }) =>
            {
                (to, false, SlotKind::Pick)
            }
            // The source fights, or "then it fights" after a target of ours was chosen. (A
            // fighter of ours that is a target of its own, "target creature you control
            // fights", is chosen on resolution yet.)
            Effect::Fight(t)
                if !text.contains("creature you control fight")
                    && text.contains("then it fights") == prev.is_some() =>
            {
                (t, true, SlotKind::Fight)
            }
            _ => return Err(G::Effect(k)),
        };
        // ("Put a +1/+1 counter on each of up to two target creatures": a counter pick of
        // two, held as one slot of two ids - `Game::stored_now` takes `count` of them.)
        // ("Tap one or two target creatures" - Gaze in Wonder: the same, a tap of two.)
        let two_counters = kind == SlotKind::Pick
            && (matches!(e, Effect::PlusCounters { .. })
                || matches!(e, Effect::Bounce(_)) && bounces_one_or_two(text)
                || matches!(e, Effect::Lock { .. }) && text.contains("tap one or two target creatures"))
            && t.count == 2
            && plain(&crate::abilities::Target { count: 1, ..*t });
        if !(plain(t) || two_counters) || t.kind.takes_both() && kind != SlotKind::Damage {
            return Err(G::NotPlain(k));
        }
        out.push(slot(t, harmful, kind));
        prev = Some(t);
    }
    // Each new target is one "target" in the text, so nothing else in it is a target that
    // would still be chosen on resolution.
    if another_target
        && !returns
        && !pair
        && out.iter().any(|s| {
            !matches!(
                s.kind,
                SlotKind::Pick | SlotKind::Destroy | SlotKind::Exile | SlotKind::Damage | SlotKind::Same | SlotKind::Perm
            )
        })
    {
        return Err(G::Wording("another"));
    }
    let chosen = out.iter().filter(|s| s.kind != SlotKind::Same).count() - extra;
    if !only && text.matches("target").count() != chosen {
        return Err(G::TargetCount);
    }
    Ok(out)
}

/// A condition `Game::cond_holds` can check from the game alone, without the pending
/// ability's own record (`resolve_pending`'s `eval`).
pub fn cond_of_state(c: &Cond) -> bool {
    // (Every variant is named, so a new one has to be placed here: fail safe.)
    match c {
        Cond::Not(inner) => cond_of_state(inner),
        // The board, life totals and the turn so far, as `cond_holds` reads them.
        Cond::AnyPermanentColor(_)
        | Cond::AttackedOrEntered(_)
        | Cond::AttackedThisTurn
        | Cond::SourceAttacked
        | Cond::Later(_)
        | Cond::AttackerSubtype(_)
        | Cond::AttackersAtLeast(_)
        | Cond::AttackingPower(_)
        | Cond::AttacksAlone
        | Cond::CanBeholdJace
        | Cond::CastNoncreatureThisTurn
        | Cond::Control(..)
        | Cond::ControlCount(..)
        | Cond::CountAtLeast(..)
        | Cond::ControlLands(_)
        | Cond::ControlOtherPower(_)
        | Cond::ControlPower(_)
        | Cond::ControlToughness(_)
        | Cond::CountersAtLeast(_)
        | Cond::CreatureDiedThisTurn
        | Cond::CreaturesDied(_)
        | Cond::DrawnThisTurn(_)
        | Cond::Equipped
        | Cond::GainedLife
        | Cond::GainedLifeAtLeast(_)
        | Cond::Graveyard(..)
        | Cond::GraveyardTypes(..)
        | Cond::Harnessed
        | Cond::HasPlaneswalker
        | Cond::HasShield
        | Cond::JaceLoyalty(_)
        | Cond::LoyaltyActivated
        | Cond::LifeAboveStart(_)
        | Cond::LifeAtLeast(_)
        | Cond::MyTurn
        | Cond::NoPlaneswalker
        | Cond::NoSpellsThisTurn
        | Cond::NotMyTurn
        | Cond::NotPrepared
        | Cond::NotToken
        | Cond::OpponentCastSpell
        | Cond::OpponentLifeExactly(_)
        | Cond::OpponentLostLife
        | Cond::OpponentLostLifeLastTurn
        | Cond::OpponentNoncombatDamaged
        | Cond::OtherCountersAtLeast(_)
        | Cond::PowerAtLeast(_)
        | Cond::PowerAtMost(_)
        | Cond::Scried
        | Cond::SourceAttacking
        | Cond::SourceHitThisTurn
        | Cond::SourceNeverHit
        | Cond::SourceNotCreature
        | Cond::SourceSubtype(_)
        | Cond::TotalPower(_)
        | Cond::Treasures(_)
        | Cond::TypeEnteredThisTurn(_) => true,
        // The pending ability's own record, its target, or what was just paid, cast,
        // or countered: read where it resolves, not checked on announcement yet.
        Cond::Always
        | Cond::AttackingCreatureToTarget(_)
        | Cond::CastFromGraveyard
        | Cond::Chance(_)
        | Cond::CounteredMvAtMost(_)
        | Cond::CounteredThisTurn
        | Cond::Gift
        | Cond::HadOtherCounters
        | Cond::Kicked
        | Cond::LastLeftWasYours
        | Cond::LoyaltyCostAtLeast(_)
        | Cond::NthResolution(_)
        | Cond::Storied
        | Cond::SubjectBigger
        | Cond::SubjectHurtBySource
        | Cond::SubjectWasAttacking
        | Cond::TappedCreatureToTarget
        | Cond::TargetIs(_)
        | Cond::Teamwork
        | Cond::TreasureSpent
        | Cond::WasCast
        | Cond::XAtLeast(_) => false,
    }
}

/// "Target creature you control connives" (one target, nothing else on it): the counter
/// connive puts goes on the target.
fn connives_target(text: &str) -> bool {
    let clause = text.split(". ").find(|s| s.contains(" connive")).unwrap_or(text);
    let clause = clause.trim_end_matches('.');
    clause.contains("target ")
        && clause.ends_with(" connives")
        && !clause.contains("up to")
        && !clause.contains("then ")
}

/// Abilities whose targets are chosen as they are put on the stack: triggered abilities
/// (CR 603.3d; Saga chapters are triggered too, 715.2), step S3a part 9, and activated
/// abilities, loyalty abilities and power-up as they are activated (602.2b), part 10.
pub fn announces_on_stack(t: &Trig) -> bool {
    matches!(
        t,
        Trig::Enters
            | Trig::Dies
            | Trig::Attacks
            | Trig::CombatDamage
            | Trig::Phase { .. }
            | Trig::Event(..)
            | Trig::Chapter(_)
            | Trig::Reflexive
            | Trig::Then
            | Trig::Activated { .. }
            | Trig::Loyalty(_)
            | Trig::PowerUp(_)
    )
}

/// One target the announcement can hold: a single permanent (or "any target", or one per
/// opponent), not the source, a player, a spell or the target of an earlier effect.
fn plain(t: &crate::abilities::Target) -> bool {
    use crate::abilities::Kind;
    use crate::restrict::{ONE_PLAYER, PREV};
    // ("Target Elf you control" is a creature of that type: `Kind::Other` with a subtype.)
    // ("Destroy target token" - The Ruinous Wrecking Crew.)
    let creature_type = t.kind == Kind::Other && (t.restr.subtypes[0] != 0 || t.restr.has(crate::restrict::TOKEN));
    !(t.mass
        || t.count > 1
        || matches!(t.kind, Kind::It | Kind::Player | Kind::Spell)
        || t.kind == Kind::Other && !creature_type
        || t.restr.has(PREV | ONE_PLAYER))
}

/// Does this ability work from the graveyard (and only there)?
pub fn graveyard_ability(text: &str) -> bool {
    text.contains("~ from your graveyard")
}

/// Effects `from..to` of an ability happen only if the card it dealt with is of a kind.
#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    pub from: u8,
    pub to: u8,
    /// Card types it must have all of ("legendary enchantment").
    pub types: u16,
    pub subtype: Option<String>,
    /// The card is the top card of your library (looked at as it resolves).
    pub top: bool,
    /// Or a condition instead of a card ("... If he's attacking, untap him").
    pub cond: Option<Cond>,
}

impl SimAbility {
    /// The text and card restriction mode `m` resolves with.
    pub fn mode_text(&self, m: usize) -> (&str, crate::restrict::Restr) {
        if let Some(v) = self.mode_views.get(m) {
            return (&v.text, v.card_restr);
        }
        match (self.mode_texts.get(m), self.mode_restr.get(m)) {
            (Some(t), Some(r)) if self.mode_texts.len() == self.mode_groups().len() => (t, *r),
            _ => (&self.text, self.card_restr),
        }
    }

    /// Mode `m` as an ability of its own: the same trigger or cost, then what the mode says
    /// ("when ~ enters, destroy target artifact"), with its own effects. What the mode
    /// targets is read from it (`mode_slots`, CR 700.2c).
    pub(crate) fn mode_view(&self, m: usize) -> SimAbility {
        let (full, restr) = self.mode_text(m);
        let own = full
            .strip_prefix(self.text.as_str())
            .map_or(full, |t| t.trim_start_matches(" — "));
        // (A mode's name: "Net — Target creature can't block this turn".)
        let own = match own.split_once(" — ") {
            Some((name, rest)) if !name.contains(['.', ',', ':']) && !name.contains("target") => rest,
            _ => own,
        };
        let head = self.text.split("choose ").next().unwrap_or("");
        SimAbility {
            modal: false,
            modes: Vec::new(),
            mode_texts: Vec::new(),
            mode_restr: Vec::new(),
            mode_views: Vec::new(),
            modes_announce: false,
            until_eot: own.contains("until end of turn"),
            effects: self.effects[self.mode_groups()[m].clone()].to_vec(),
            // (Hawkeye's modes hold the trigger's words already.)
            text: if own.starts_with(head) { own.into() } else { format!("{head}{own}").into() },
            card_restr: restr,
            ..self.clone()
        }
    }

    /// The effects of each mode of a modal ability, as index ranges into `effects` (one
    /// effect per mode when the modes weren't recorded).
    pub fn mode_groups(&self) -> Vec<std::ops::Range<usize>> {
        let n = self.effects.len();
        if self.modes.iter().map(|&m| m as usize).sum::<usize>() != n || self.modes.is_empty() {
            return (0..n).map(|k| k..k + 1).collect();
        }
        let mut out = Vec::new();
        let mut at = 0;
        for &m in &self.modes {
            out.push(at..at + m as usize);
            at += m as usize;
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BackKind {
    /// Cast the Adventure, then the card from exile later (CR 716).
    Adventure,
    /// A creature's prepare spell: castable as a copy while it's prepared (CR 722).
    Prepare,
    /// A transforming double-faced card (CR 712): only the front is cast; "transform ~"
    /// turns the permanent into its back face.
    Transform,
    /// Cast only from its owner's graveyard, then exiled (Hela, Mistress of Darkness).
    Grave,
    /// Other double-faced cards: the back's spell is cast once instead.
    Other,
}

#[derive(Debug, Clone)]
pub struct BackFace {
    pub kind: BackKind,
    pub name: String,
    pub cost: Mana,
    pub types: u16,
    pub subtypes: Vec<String>,
    pub power: i16,
    pub toughness: i16,
    pub kw: u32,
    /// Rule-changing statics (`R_*`).
    pub rules: u32,
    pub abilities: Vec<SimAbility>,
    pub extra_cost: Option<ExtraCost>,
    /// What its spell targets (`TGT_*` bits).
    pub spell_targets: u8,
}

/// What an Aura or Equipment makes of the permanent it's attached to ("enchanted creature
/// loses all abilities and is a black Skeleton creature with base power and toughness 1/1",
/// "enchanted permanent is a Construct creature with base power and toughness 5/5").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttachedSets {
    pub power: i16,
    pub toughness: i16,
    /// It loses all abilities.
    pub blank: bool,
    /// It becomes a creature (in addition to its other types).
    pub creature: bool,
    /// "Is a green and white Citizen creature" (not "in addition to its other types"): it
    /// loses its other colours and creature types; these colours (WUBRG bits) instead.
    pub retype: Option<u8>,
}

/// "This spell costs {N} less to cast if ..." / "for each ..." and affinity.
#[derive(Debug, Clone, PartialEq)]
pub enum SelfReduce {
    /// N less while the condition holds.
    If(u8, Cond),
    /// N less for each thing the phrase counts ("instant and sorcery card in your
    /// graveyard", "creature on the battlefield", "elf you control" for affinity).
    Each(u8, String),
}

#[derive(Debug, Clone)]
pub struct SimCard {
    pub name: String,
    pub cost: Mana,
    pub mv: u8,
    pub colors: u8,
    pub types: u16,
    pub subtypes: Vec<String>,
    pub power: i16,
    pub toughness: i16,
    pub loyalty: i16,
    pub kw: u32,
    /// Ward's mana part (and `ward_cost` for life, discard, sacrifice, poison).
    pub ward: u8,
    pub ward_cost: WardCost,
    /// Colours it has protection from.
    pub protection: u8,
    pub toxic: u8,
    /// Colours a land (or mana ability) makes.
    pub produces: u8,
    /// Colours it makes only if it entered this turn or its controller has a basic land
    /// (Gleaming Bastion).
    pub cond_produces: u8,
    /// Its mana is "of any color in your commander's color identity" (Command Tower).
    pub mana_identity: bool,
    /// Its mana is "of any color that a land an opponent controls could produce" (Fellwar
    /// Stone).
    pub mana_opp_lands: bool,
    /// "~ has all activated abilities of all Elf cards in your graveyard" (Thranduil, the
    /// Elvenking): the subtype whose cards lend their activated abilities ("elf").
    pub borrows_gy: Option<String>,
    /// The creature token it creates when that has abilities in quotes or a name ("create
    /// Zabu, a legendary 2/2 green Cat creature token with \"Landfall — ...\""): those
    /// abilities, keywords and the legendary type (CR 111.4).
    pub token: Option<Box<SimCard>>,
    /// Colour identity (WUBRG bits).
    pub identity: u8,
    pub mana_amount: u8,
    pub enters_tapped: bool,
    /// "Enters tapped unless you control a planeswalker / two or more other lands".
    pub enters_tapped_unless: Option<Cond>,
    /// "~ doesn't untap during your untap step" (Traxos; Bombur unless an enduring story).
    pub no_untap: bool,
    /// "As this land enters, you may behold a Jace. If you don't, it enters tapped."
    pub behold_untapped: bool,
    pub equip: Option<Mana>,
    /// "Equip—{2}, Pay 2 life".
    pub equip_life: u8,
    pub crew: Option<u8>,
    /// The levels of a card's station symbols ("8+ |", CR 722.2), lowest first.
    pub station: Vec<i16>,
    /// The charge counters a Spacecraft needs to be a creature: its last station symbol, if
    /// the card has a power and toughness (CR 722.2b). 0: never one this way.
    pub station_at: i16,
    /// Cycling cost and what it finds: "" = draws a card, "land" = a basic land, or a
    /// land type / creature type ("mountain", "halfling").
    pub cycling: Option<(u8, String)>,
    /// A coloured cycling-like cost: "{1}{B}, Discard this card: Search your library for a
    /// Plan card" (The Masters of Evil) is played as typecycling for {1}{B}.
    pub cycling_mana: Option<Mana>,
    pub flashback: Option<Mana>,
    /// "Flashback—{1}{U/R}{U/R}, Discard a card".
    pub flashback_discard: bool,
    pub kicker: Option<Mana>,
    /// "Kicker—Sacrifice an artifact or creature" (Eject the Warp Core).
    pub kick_extra: Option<Box<ExtraCost>>,
    pub overload: Option<Mana>,
    /// MSH Sneak: an alternative cost when you attacked this turn.
    pub sneak: Option<Mana>,
    /// "Beam me up {cost}" (CR 702.196): castable from the graveyard for it and a creature
    /// returned to its owner's hand.
    pub beam: Option<Mana>,
    /// "... can't be beamed up": 1 for the permanent this is attached to (Marooned), 2 for
    /// itself, by its own ability (Scotty, whose graveyard cards have beam me up).
    pub beam_rule: u8,
    pub teamwork: Option<u8>,
    pub offspring: Option<u8>,
    pub gift: bool,
    pub extort: bool,
    pub convoke: bool,
    pub improvise: bool,
    pub living_weapon: bool,
    pub changeling: bool,
    /// "... and is all creature types" while a condition holds (Undercover Skrull).
    pub all_types_static: bool,
    /// "As long as ..., it ... is a Knight in addition to its other types" (Skyknight
    /// Squire): the subtype it has while that static ability's condition holds.
    pub static_subtype: Option<String>,
    /// "If ~ would be put into a graveyard from anywhere, ... shuffle it into its owner's
    /// library instead" (Darksteel Colossus).
    pub shuffles_from_graveyard: bool,
    /// "As ~ enters, choose a color" (Heraldic Banner, Uncharted Haven).
    pub chooses_color: bool,
    /// Has an effect of `special`: the game keeps what such cards ask for (`later`).
    pub special: bool,
    pub cant_be_countered: bool,
    /// An Aura that hurts what it enchants (cast on an opponent's creature).
    pub harmful_aura: bool,
    pub chapters: u8,
    pub storied: bool,
    /// "Spells you cast cost {N} less" (with an optional subtype/type filter).
    pub cost_reduction: Option<(u8, Filter)>,
    /// The reduction is "{X} less, where X is ~'s power" (The Scarlet Witch), or the equipped
    /// creature's (Glamdring, Foe-hammer).
    pub reduction_by_power: bool,
    /// Only the first such spell each turn (Radagast: "the first creature spell you cast
    /// each turn costs {2} less").
    pub reduction_first: bool,
    /// "Spells you cast from anywhere other than your hand cost {1} less" (Bilbo, Thief in
    /// the Night): the reduction doesn't apply to spells cast from the hand.
    pub reduction_not_hand: bool,
    /// "Noncreature spells your opponents cast cost {1} more to cast" (Thalia).
    pub opp_tax: Option<(u8, Filter)>,
    /// "Creatures can't attack you unless their controller pays {2} for each creature"
    /// (Propaganda; Dáin while you have an enduring story).
    pub attack_tax: Option<(u8, Cond)>,
    /// How `attack_tax` applies: `TAX_WALKERS`, `TAX_PER_ENCHANTMENT`, `TAX_UNTAPPED` bits.
    pub attack_tax_how: u8,
    /// "This spell costs {X} less to cast, where X is ..." (the Ghaltas).
    pub self_less: Option<SelfLess>,
    /// "This spell costs {N} less to cast if ... / for each ...", affinity.
    pub self_reduce: Vec<SelfReduce>,
    /// Rule-changing statics (`R_*`).
    pub rules: u32,
    /// Hexproof from these colours (bits 0-4) or from instants (bit 5).
    pub hexproof_from: u8,
    /// What it makes of the permanent it's attached to.
    pub attached_sets: Option<AttachedSets>,
    /// "Enchanted creature loses all abilities" (without new base power and toughness).
    pub attached_blank: bool,
    /// "Enchanted creature doesn't untap during its controller's untap step".
    pub attached_no_untap: bool,
    /// "If an instant or sorcery card would be put into a graveyard from anywhere, exile it
    /// instead" (Dryad Militant).
    pub exiles_instants: bool,
    /// "If a card or token would be put into a graveyard from anywhere, exile it instead"
    /// (Rest in Peace), "if a card would be put into an opponent's graveyard ..." (Leyline
    /// of the Void): `GY_EXILE_*` bits.
    pub gy_exile: u8,
    /// "If an ability of equipped creature triggers, that ability triggers an additional
    /// time" (Wizard's Staff).
    pub equipped_triggers_twice: bool,
    /// "During combat, players can't cast spells or activate abilities that aren't mana
    /// abilities" (Yuriko, Blade of the Mighty).
    pub combat_lock: bool,
    /// "Instant and sorcery spells you control have split second" (Samut).
    pub gives_split_second: bool,
    /// "Enchant land" (New Horizons): it goes on a land, not a creature.
    pub enchant_land: bool,
    /// What an Aura may enchant, by card type ("enchant creature": `T_CREATURE`; "enchant
    /// creature or planeswalker": both); 0 for any permanent or a restriction not read.
    pub enchant: u16,
    /// "Enchant creature you control" (Secret Invasion): only its controller's.
    pub enchant_own: bool,
    /// "Enchant artifact or non-Aura enchantment": no Aura (`enchant` reads it as 0).
    pub enchant_non_aura: bool,
    /// 'Enchanted land has "{T}: Add two mana of any one color."': the mana that land makes.
    pub attached_land_mana: u8,
    /// "Equip abilities you activate that target this creature cost {2} less" (Dwarven
    /// Mauler).
    pub equip_target_less: u8,
    /// "This ability costs {1} less to activate for each +1/+1 counter on the creature it
    /// targets" (Warrior's Blades' equip).
    pub equip_less_per_counter: bool,
    /// "Power-up abilities of other creatures you control cost {N} less to activate."
    pub power_up_less: u8,
    /// "As an additional cost to cast this spell, ...".
    pub extra_cost: Option<ExtraCost>,
    /// A mana ability: {T}: Add ... (rocks, dorks, Treasures-like permanents).
    pub mana_ability: bool,
    /// Used up for three mana of any one colour (Black Lotus, Abyssal Lotus): its ability.
    pub lotus: Option<u8>,
    /// The cards it conjures or makes tokens of (`mbc::add_made`), by name.
    pub makes: Vec<&'static str>,
    /// "Protection from Demons and from Dragons": creature types.
    pub protected_from: Vec<String>,
    /// One of those: not a card of the deck.
    pub made: bool,
    /// What its mana ability counts ("Elf you control", "~'s power"), if it does.
    pub mana_count: Option<String>,
    /// "Remove N +1/+1 counters from ~: Add {W}{W}{U}{U}..." once each turn (Ramos):
    /// (counters needed, colours, mana made).
    pub counter_mana: Option<(i16, u8, u8)>,
    pub abilities: Vec<SimAbility>,
    pub back: Option<BackFace>,
    /// Rough worth of the card on its own (for the AI's quick estimates).
    pub value: f32,
    /// Bit per `Ev` kind its abilities listen for (so events skip cards that don't care).
    pub ev_mask: u32,
    /// The same for abilities that work from the graveyard.
    pub gy_ev_mask: u32,
    pub has_static: bool,
    /// What its static abilities read apart from the battlefield (`READS_*`):
    /// `Game::recalc` compares only what a card in play reads.
    pub static_reads: u8,
    /// The steps of `Game::recalc` that find something to do on this card (`WORK_*`).
    pub static_work: u16,
    /// The kinds of ability looked for on every permanent again and again that this card has
    /// on some face, or gives the token it makes (`scan_bits`).
    pub scans: u8,
    /// Counters it enters with: (kind - "+1/+1", "shield", other names -, amount, condition).
    pub enters_counters: Vec<(String, EntersCounters, Cond)>,
    /// Power and/or toughness defined by a count ("*/*": Crusader of Odric, Tarmogoyf).
    pub cda: Option<Cda>,
    /// What casting it targets (`TGT_*` bits), for "a spell that targets ..." triggers.
    pub spell_targets: u8,
    /// What its mana may be spent on, if its mana ability says ("spend this mana only to
    /// cast a Hero spell"); `free_mask` is what its other mana abilities make for anything.
    pub spend_only: Option<SpendOnly>,
    pub free_mask: u8,
    /// "You can't cast this spell unless ..." (Proft): when it may be cast.
    pub cast_cond: Option<Cond>,
    /// Instances of prowess ("Prowess, prowess" triggers twice).
    pub prowess: u8,
    /// "Equip Wizard {1}" / "Equip worthy {1}": a cost for creatures of a kind only (`equip`
    /// is then the cost for any other creature, if there is one).
    pub equip_for: Option<(Mana, String)>,
    /// Emblems its loyalty abilities give: (the loyalty ability's index, an ability of the
    /// emblem).
    pub emblems: Vec<(u16, SimAbility)>,
    /// Its abilities plus a Food's ("they are Food artifacts with ...": Supper for Spiders),
    /// made the first time a permanent of this card needs them.
    pub food_abilities: std::sync::OnceLock<Vec<SimAbility>>,
}

/// A characteristic-defining ability (CR 604.3): power and/or toughness equal to a count.
#[derive(Debug, Clone, PartialEq)]
pub struct Cda {
    /// What is counted ("creatures you control", "card types among cards in all graveyards").
    pub phrase: String,
    pub power: bool,
    pub toughness: bool,
    /// "Its toughness is equal to that number plus 1".
    pub plus_t: i16,
}

/// "~'s power and toughness are each equal to the number of creatures you control", "~'s
/// power is equal to the number of ...".
fn cda_of(text: &str) -> Option<Cda> {
    for line in text.lines() {
        let l = line.trim();
        let l = l.split(" — ").last().unwrap_or(l);
        if !l.starts_with("~'s power") {
            continue;
        }
        let both = l.starts_with("~'s power and toughness are each equal to the number of ");
        let power = both || l.starts_with("~'s power is equal to the number of ");
        if !power {
            continue;
        }
        let phrase = l
            .split("the number of ")
            .nth(1)?
            .trim_end_matches('.')
            .to_string();
        let plus_t = if l.contains("toughness is equal to that number plus 1") {
            1
        } else {
            0
        };
        return Some(Cda {
            phrase,
            power: true,
            toughness: both || l.contains("its toughness is equal to that number"),
            plus_t,
        });
    }
    None
}

impl SimAbility {
    /// The mode effect `k` belongs to.
    pub fn mode_of(&self, k: usize) -> usize {
        self.mode_groups()
            .iter()
            .position(|r| r.contains(&k))
            .unwrap_or(k)
    }

    /// Works only while the card is in the graveyard ("return ~ from your graveyard to your
    /// hand", "exile ~ from your graveyard: ...").
    pub fn graveyard_only(&self) -> bool {
        crate::has!(self.text, "~ from your graveyard")
    }
}

/// "X is the mana value of that spell", "equal to that spell's mana value" (Ovika, Thor), "the
/// amount of mana spent to cast that spell" (Uncover the Moon-Letters).
pub(crate) fn asks_about_the_cast(t: &str) -> bool {
    t.contains("that spell's mana value")
        || t.contains("mana value of that spell")
        || t.contains("mana spent to cast that spell")
}

impl SimCard {
    /// The mana value of a spell cast as this face (an Adventure's is its own: CR 716.3b),
    /// without the X chosen for it.
    pub fn face_mv(&self, back: bool) -> u8 {
        match &self.back {
            Some(b) if back => b.cost.total() as u8,
            _ => self.mv,
        }
    }

    /// Has it another face a player may choose to cast: an Adventure, or the back of a modal
    /// double-faced card (not of a transforming one, nor a prepare spell)?
    pub fn back_castable(&self) -> bool {
        self.back.as_ref().is_some_and(|b| matches!(b.kind, BackKind::Adventure | BackKind::Other))
    }

    /// Has it a back face to cast from the graveyard, and only from there?
    pub fn grave_back(&self) -> bool {
        self.back.as_ref().is_some_and(|b| b.kind == BackKind::Grave)
    }

    pub fn is(&self, t: u16) -> bool {
        self.types & t != 0
    }

    pub fn is_permanent(&self) -> bool {
        !self.is(T_INSTANT | T_SORCERY)
    }

    pub fn has_subtype(&self, s: &str) -> bool {
        self.changeling && self.is(T_CREATURE) || self.subtypes.iter().any(|x| x == s)
    }
}

/// The card types an Aura's "Enchant ..." line allows (0: any permanent, or a restriction
/// this doesn't read - "enchant creature card in a graveyard", "enchant player").
/// What follows "enchant " on an Aura's enchant line ("creature you control").
fn enchant_line(own_text: &str) -> Option<&str> {
    own_text.lines().find_map(|l| l.trim().strip_prefix("enchant "))
}

fn enchant_types(own_text: &str) -> u16 {
    let Some(what) = own_text
        .lines()
        .find_map(|l| l.trim().strip_prefix("enchant "))
    else {
        return 0;
    };
    // ("Enchant artifact or non-Aura enchantment": its types, and `enchant_non_aura`.)
    let what = what.replace("non-aura enchantment", "enchantment");
    if ["card", "player", "non", "vehicle"]
        .iter()
        .any(|w| what.contains(w))
    {
        return 0;
    }
    let mut bits = 0;
    for w in what.split([' ', ',']) {
        bits |= match w {
            "creature" => T_CREATURE,
            "artifact" => T_ARTIFACT,
            "enchantment" => T_ENCHANTMENT,
            "planeswalker" => T_PLANESWALKER,
            "land" => T_LAND,
            "permanent" => return 0,
            _ => 0,
        };
    }
    bits
}

fn types_of(type_line: &str) -> u16 {
    let t = type_line.to_lowercase();
    let main = t.split('—').next().unwrap_or(&t);
    let mut bits = 0;
    for (word, bit) in [
        ("creature", T_CREATURE),
        ("artifact", T_ARTIFACT),
        ("enchantment", T_ENCHANTMENT),
        ("planeswalker", T_PLANESWALKER),
        ("land", T_LAND),
        ("instant", T_INSTANT),
        ("sorcery", T_SORCERY),
        ("legendary", T_LEGENDARY),
        ("basic", T_BASIC),
    ] {
        if main.contains(word) {
            bits |= bit;
        }
    }
    let sub = t.split('—').nth(1).unwrap_or("");
    for (word, bit) in [
        ("equipment", T_EQUIPMENT),
        ("aura", T_AURA),
        ("vehicle", T_VEHICLE),
        ("saga", T_SAGA),
    ] {
        if sub.contains(word) {
            bits |= bit;
        }
    }
    bits
}

/// "Remove five +1/+1 counters from ~: add {w}{w}{u}{u}..." as a mana source.
fn counter_mana_of(abilities: &[SimAbility]) -> Option<(i16, u8, u8)> {
    abilities.iter().find_map(|a| {
        let t = &a.text;
        let rest = t.strip_prefix("remove ")?;
        let (n, rest) = rest.split_once(" +1/+1 counters from ~: add ")?;
        let need = number_word(n)? as i16;
        let syms = crate::card::symbols_in(rest.split('.').next().unwrap_or(""));
        let mut colors = 0u8;
        for s in &syms {
            if let Some(k) = crate::card::COLORS
                .iter()
                .position(|c| s.len() == 1 && s.eq_ignore_ascii_case(&c.to_string()))
            {
                colors |= 1 << k;
            }
        }
        (colors != 0).then_some((need, colors, syms.len().min(255) as u8))
    })
}

pub(crate) fn number_word(w: &str) -> Option<u8> {
    Some(match w {
        "a" | "an" | "one" | "first" => 1,
        "two" | "second" => 2,
        "three" | "third" => 3,
        "four" | "fourth" => 4,
        "five" | "fifth" => 5,
        "six" | "sixth" => 6,
        "seven" | "seventh" => 7,
        "eight" | "eighth" => 8,
        "nine" | "ninth" => 9,
        "ten" | "tenth" => 10,
        "twelve" => 12,
        "thirteen" => 13,
        "fifteen" => 15,
        "twenty" => 20,
        "twenty-five" => 25,
        d => d
            .trim_end_matches(|c: char| c.is_alphabetic())
            .parse()
            .ok()?,
    })
}

/// The number right after `key` in `text` ("equip {2}" -> 2, "crew 3" -> 3).
fn number_after(text: &str, key: &str) -> Option<u8> {
    let i = text.find(key)?;
    let rest = text[i + key.len()..].trim_start();
    let rest = rest.trim_start_matches(['{', '—', '-']);
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// The number before `key` ("three or more cards" with key " or more").
fn number_before(text: &str, key: &str) -> Option<u8> {
    let i = text.find(key)?;
    let word = text[..i].split_whitespace().last()?;
    number_word(word)
}

pub fn filter_of(what: &str) -> Filter {
    let w = what.to_lowercase();
    let mut f = Filter::default();
    if w.contains("you control")
        || w.contains("your ")
        || w.starts_with("you ")
        || w.contains("you cast")
        || w.starts_with("whenever you ")
    {
        f.yours = Some(true);
    } else if w.contains("opponent") {
        f.yours = Some(false);
    }
    // Whole words only: "orc" is not in "sorcery", "elf" not in "itself", "another Elf" is
    // an Elf (not a subtype "other").
    let words: Vec<&str> = w
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '\''))
        .filter(|x| !x.is_empty())
        .collect();
    f.other = words.iter().any(|x| *x == "another" || *x == "other");
    f.nontoken = words.iter().any(|x| *x == "nontoken" || *x == "nontokens");
    f.token = !f.nontoken && words.iter().any(|x| *x == "token" || *x == "tokens");
    for (word, bit) in [
        ("creature", T_CREATURE),
        ("artifact", T_ARTIFACT),
        ("enchantment", T_ENCHANTMENT),
        ("planeswalker", T_PLANESWALKER),
        ("instant", T_INSTANT),
        ("sorcery", T_SORCERY),
        ("legendary", T_LEGENDARY),
        ("equipment", T_EQUIPMENT),
        ("land", T_LAND),
    ] {
        let is = |x: &str| {
            x == word || x.strip_suffix('s') == Some(word) || word == "sorcery" && x == "sorceries"
        };
        if words.iter().any(|x| {
            x.strip_prefix("non-")
                .or_else(|| x.strip_prefix("non"))
                .is_some_and(is)
        }) {
            f.not_types |= bit;
        } else if words.iter().any(|x| is(x)) {
            f.types |= bit;
        }
    }
    let mut r = crate::restrict::Restr::read(&w);
    if r.has(crate::restrict::SUB_OR_TYPE) || r.subtype_ids().count() >= 2 {
        // "A Villain and/or artifact", "a noncreature or Dragon spell", "a Dwarf or
        // Equipment": the restriction decides.
        f.types = 0;
        f.not_types = 0;
    } else {
        // The card types are checked above; the restriction keeps the rest.
        r.any_types = 0;
        r.qual_types = 0;
    }
    f.subtype = r
        .subtype_ids()
        .next()
        .map(|i| crate::restrict::subtype_name(i).to_string());
    f.restr = r;
    f
}

/// "Whenever a creature you control attacks", "whenever an equipped creature you control
/// attacks a player alone": a trigger about one attacking creature (not "whenever you attack"
/// or "one or more creatures").
fn one_attacker(trigger: &str) -> bool {
    ["whenever a ", "whenever an ", "whenever another "]
        .iter()
        .any(|w| trigger.starts_with(w))
        && trigger.contains(" attacks")
        && !trigger.contains("one or more")
        // "Attacks alone" is the whole attack (`Ev::OthersAttack` about the lone attacker).
        && !trigger.contains(" alone")
}

/// Is "you may" the first thing the ability says to do ("When ~ enters, you may draw a card"),
/// so that declining it declines the whole ability? In "Mill two cards. You may put a
/// permanent card from among them into your hand. You gain 2 life" (Rapid Rescue) it isn't:
/// the rest happens anyway.
pub(crate) fn may_comes_first(text: &str) -> bool {
    let Some(k) = text.find("you may ") else {
        return true;
    };
    let before = &text[..k];
    !(before.contains(". ") || before.contains(", then ") || before.ends_with(" and "))
}

/// The last effect of an ability whose other effects happen anyway ("Put two +1/+1 counters
/// on ~. Then you may have it become a 0/0 Elemental creature": Crawling Barrens), when
/// nothing else asks about it as it resolves. Its index.
pub(crate) fn optional_last_effect(ab: &SimAbility) -> Option<usize> {
    (ab.optional
        && ab.pay.is_none()
        && ab.effects.len() > 1
        && !may_comes_first(&ab.text)
        && [
            "you may put a land card from your hand",
            "you may have it become a",
            "you may search your library for a basic land card",
        ]
        .iter()
        .any(|w| ab.text.contains(w)))
    .then(|| ab.effects.len() - 1)
}

/// The trigger of a triggered ability ("whenever a nontoken, non-Angel creature you control
/// dies") without its effect.
pub fn trigger_part(text: &str) -> &str {
    if !(text.starts_with("when") || text.starts_with("at ")) {
        return text;
    }
    let mut from = 0;
    while let Some(off) = text[from..].find(", ") {
        let i = from + off;
        let next = &text[i + 2..];
        let word = next.split([' ', ',']).next().unwrap_or("");
        // "a goblin, orc, or army you control dies", "a nontoken, non-angel creature".
        let listed = next.starts_with("non")
            || next.starts_with("or ")
            || next.starts_with("and/or ")
            || crate::restrict::subtype_word(word).is_some()
            || [
                "artifact",
                "enchantment",
                "creature",
                "planeswalker",
                "land",
            ]
            .contains(&word);
        if !listed {
            return &text[..i];
        }
        from = i + 2;
    }
    text
}

/// The word after `key` ("one or more merfolk you control" with key "one or more ").
fn word_after<'t>(text: &'t str, key: &str) -> Option<&'t str> {
    let i = text.find(key)?;
    text[i + key.len()..]
        .split([' ', ',', '.'])
        .next()
        .filter(|w| !w.is_empty())
}

/// "creatures" -> "creature", "elves" -> "elf".
fn singular(w: &str) -> String {
    if let Some(s) = w.strip_suffix("ves") {
        format!("{}f", s)
    } else {
        w.strip_suffix('s').unwrap_or(w).to_string()
    }
}

/// The part of an ability's text that states its condition ("if you control three or more
/// creatures", "as long as it's attacking"), so the trigger's own words ("at the beginning
/// of combat on your turn") aren't read as one.
fn cond_clause(t: &str) -> Option<&str> {
    let mut best: Option<usize> = None;
    for key in [
        "if ",
        "as long as ",
        "during your turn",
        " unless ",
        "while ~",
        "while it",
    ] {
        let mut from = 0;
        while let Some(off) = t[from..].find(key) {
            let i = from + off;
            from = i + key.len();
            if key == "if "
                && (i > 0 && t[..i].ends_with(|c: char| c.is_alphanumeric())
                    || t[i..].starts_with("if you do")
                    || t[i..].starts_with("if you don't")
                    || t[..i].ends_with("even ")
                    || t[..i].ends_with("as though "))
            {
                continue;
            }
            if best.is_none_or(|b| i < b) {
                best = Some(i);
            }
            break;
        }
    }
    let rest = t[best?..].trim();
    let end = rest
        .find(", ")
        .into_iter()
        .chain(rest.find(". "))
        .min()
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

/// Reads the condition in an ability's text.
pub fn cond_of(text: &str, conditional: bool) -> Cond {
    let t = text;
    // Trigger filters the event itself doesn't express.
    // ("Attacks a player alone" is checked per defending player when attackers are
    // declared: `Game::declare_attackers`.)
    if t.contains("attacks a player alone") {
        return Cond::Always;
    }
    if t.contains("attacks alone") {
        return Cond::AttacksAlone;
    }
    if t.contains("attack with") && t.contains(" or more creatures") {
        return Cond::AttackersAtLeast(number_before(t, " or more creatures").unwrap_or(3));
    }
    if t.contains("attack with creatures with total power") {
        return Cond::AttackingPower(number_after(t, "total power").unwrap_or(10) as u16);
    }
    if let Some(w) = word_after(t, "whenever one or more ")
        && t.contains(" you control attack")
        && w != "creatures"
    {
        return Cond::AttackerSubtype(singular(w));
    }
    // "Until end of turn, whenever ~ deals combat damage to a player, draw two cards" (Lyra,
    // Tolarian Archangel): worth activating once she is attacking (`ai::combat_tricks`).
    if t.contains("until end of turn, whenever ~ deals combat damage") {
        return Cond::SourceAttacking;
    }
    if t.contains("dealt combat damage by ~ this turn") {
        return Cond::SourceHitThisTurn;
    }
    if t.contains("first time during each of your turns") {
        return Cond::MyTurn;
    }
    // "Whenever you cast a spell during an opponent's turn", "whenever a creature you
    // control deals combat damage during your turn": when the trigger counts.
    if t.starts_with("when") || t.starts_with("at ") {
        let head = trigger_part(t);
        if head.contains("during an opponent's turn") {
            return Cond::NotMyTurn;
        }
        if head.contains("during your turn") && !head.contains("becomes tapped") {
            return Cond::MyTurn;
        }
    }
    // "You gain 1 life if this is the first time this ability has resolved this turn. If
    // it's the second time, ...": each part is gated as the ability resolves; a split-off
    // "if this is the second time" part needs that count.
    if t.contains("time this ability has resolved this turn") {
        if let Some(rest) = t.split(" if this is the ").nth(1).filter(|_| conditional) {
            let n = number_word(rest.split_whitespace().next().unwrap_or("")).unwrap_or(1);
            if !t.contains("if it's the ") {
                return Cond::NthResolution(n);
            }
        }
        return Cond::Always;
    }
    // "If you controlled that creature, draw a card" (Azog): the permanent it just
    // destroyed.
    if t.contains("if you controlled that creature") {
        return Cond::LastLeftWasYours;
    }
    // "Choose one. If this spell was cast using teamwork, choose both instead", "put a
    // creature card ... If cast using teamwork, put any number ... instead": teamwork only
    // changes how much it does (checked as it resolves).
    if t.contains("teamwork") && t.contains("instead") && !t.starts_with("if ") {
        let before = t
            .split("if ~ was cast using teamwork")
            .next()
            .unwrap_or("")
            .trim();
        if !before.is_empty() && !before.ends_with(',') {
            return Cond::Always;
        }
    }
    // "Whenever a creature dealt damage by ~ this turn dies" (Predator Ooze).
    if t.contains("dealt damage by ~ this turn dies") {
        return Cond::SubjectHurtBySource;
    }
    // "A spell with mana value of the chosen quality" (Gollum, Riddle Master): odd or even,
    // chosen as he enters and checked as the spell is cast (`Game::emit_inner`).
    if t.contains("casts a spell with mana value of the chosen quality") {
        return Cond::Always;
    }
    // "When one or more Equipment become attached to that creature this way" (Thorin):
    // only with an Equipment to attach.
    if t.contains("equipment become attached") {
        return Cond::Control("equipment".into(), false);
    }
    if t.contains("when there are") && t.contains("counters on ~") {
        return Cond::OtherCountersAtLeast(number_before(t, " or more").unwrap_or(1) as i16);
    }
    if t.contains("enduring story") {
        return Cond::Storied;
    }
    if t.contains("teamwork")
        && (t.contains("cast using teamwork") || t.contains("teamwork cost was paid"))
    {
        return Cond::Teamwork;
    }
    if t.contains("gift was promised") {
        return Cond::Gift;
    }
    if t.contains("was kicked") {
        return Cond::Kicked;
    }
    if !conditional {
        // "Whenever ~ attacks, draw a card if her power is 4 or greater": a condition at
        // the end of the ability's only sentence.
        if let Some(clause) = cond_clause(t) {
            let at = t.find(clause).unwrap_or(0);
            if !t[..at].contains(". ") {
                if let c @ (Cond::PowerAtLeast(_) | Cond::SourceAttacking) = cond_from(clause) {
                    return c;
                }
            }
        }
        return Cond::Always;
    }
    // Replacement effects ("if ... would ..., ... instead") always apply; "for the first
    // time each turn" is a once-a-turn trigger (`once_per_turn`), not a condition.
    if t.contains(" would ") && t.contains("instead")
        || t.contains("for the first time each turn") && !t.contains(" if ")
    {
        return Cond::Always;
    }
    // "When ~ enters, if you cast it": not when it's put onto the battlefield.
    if [
        "if you cast it",
        "if you cast him",
        "if you cast her",
        "if you cast them",
    ]
    .iter()
    .any(|w| t.contains(w))
    {
        return Cond::WasCast;
    }
    // Wordings that hold whenever the ability comes up in a game.
    for always in [
        "attacks each combat if able",
        "fewer than ten cards in hand",
        "if it wasn't a",
        "if they were a creature",
        "if it's a creature",
        "if it's a planeswalker",
        "triggers an additional time",
        // A replacement for being discarded (Wilt-Leaf Liege): not a condition on the rest.
        "instead of putting it into",
    ] {
        if t.contains(always) {
            return Cond::Always;
        }
    }
    // "When this creature dies, if it had a revival counter on it, return it": checked on
    // the creature as it died.
    if t.contains("if it had a ") && t.contains(" counter on it") {
        return Cond::HadOtherCounters;
    }
    // The condition's own clause first ("if you control three or more creatures"), so a
    // trigger's "on your turn" isn't read as the condition.
    let clause = cond_clause(t);
    if let Some(clause) = clause {
        let c = cond_from(clause);
        if !matches!(c, Cond::Chance(_)) {
            return c;
        }
    }
    match cond_from(t) {
        // Only "if you do" / "if you don't" (a choice made as it resolves): no condition.
        Cond::Chance(_) if clause.is_none() => Cond::Always,
        // A punisher ("loses 5 life unless they discard a card"): the player picks as it
        // resolves (see `Effect::Drain`).
        Cond::Chance(_)
            if clause.is_some_and(|c| {
                c.starts_with("unless that player") || c.starts_with("unless they ")
            }) =>
        {
            Cond::Always
        }
        c => c,
    }
}

/// The condition a piece of rules text states (`Chance` when it can't be checked).
fn cond_from(t: &str) -> Cond {
    if t.contains("dealt noncombat damage this turn") {
        return Cond::OpponentNoncombatDamaged;
    }
    if t.contains("mana from a treasure was spent") {
        return Cond::TreasureSpent;
    }
    if t.contains("removed two or more loyalty counters") {
        return Cond::LoyaltyCostAtLeast(2);
    }
    if t.contains("spell's mana value was") && t.contains(" or less") {
        return Cond::CounteredMvAtMost(number_after(t, "mana value was").unwrap_or(2));
    }
    if t.contains("+1/+1 counters on ~ this turn") || t.contains("+1/+1 counter on ~ this turn") {
        return Cond::CounteredThisTurn;
    }
    // "If you control at least five other Forests": the one entering and five more.
    if let Some(rest) = t.split("control at least ").nth(1) {
        let mut w = rest.split_whitespace();
        if let (Some(n), Some("other"), Some(what)) =
            (w.next().and_then(number_word), w.next(), w.next())
        {
            return Cond::ControlCount(n + 1, singular(what.trim_end_matches([',', '.'])));
        }
    }
    // "Two or more instant and/or sorcery cards in your graveyard".
    if t.contains("in your graveyard") && t.contains(" or more ") {
        let what = t.split(" or more ").nth(1).unwrap_or("");
        let what = what.split(" in your graveyard").next().unwrap_or("");
        let mut types = 0;
        for (w, bit) in [
            ("instant", T_INSTANT),
            ("sorcery", T_SORCERY),
            ("artifact", T_ARTIFACT),
            ("land", T_LAND),
            ("enchantment", T_ENCHANTMENT),
        ] {
            if what.contains(w) {
                types |= bit;
            }
        }
        if types != 0 {
            return Cond::GraveyardTypes(number_before(t, " or more").unwrap_or(2), types);
        }
    }
    if t.contains("another creature with power") && t.contains("or greater") {
        return Cond::ControlOtherPower(number_after(t, "with power").unwrap_or(4));
    }
    if t.contains("he's equipped") || t.contains("she's equipped") || t.contains("it's equipped") {
        return Cond::Equipped;
    }
    if t.contains("isn't a token") || t.contains("not a token") {
        return Cond::NotToken;
    }
    if t.contains("didn't cast a spell this turn") {
        return Cond::NoSpellsThisTurn;
    }
    if t.contains("shield counter on") {
        return Cond::HasShield;
    }
    if let Some(n) = number_before(t, " or more differently named lands") {
        return Cond::CountAtLeast(n, "differently named lands you control".into());
    }
    if let Some(n) = number_before(t, " or fewer differently named lands") {
        let c = Cond::CountAtLeast(n + 1, "differently named lands you control".into());
        return Cond::Not(Box::new(c));
    }
    if t.contains("if you faced a dilemma this turn") {
        return Cond::CountAtLeast(1, "dilemmas you've faced this turn".into());
    }
    for kind in ["charge", "quest", "promotion", "peace"] {
        if let Some(n) = number_before(t, &format!(" or more {kind} counters on")) {
            return Cond::OtherCountersAtLeast(n as i16);
        }
        if let Some(n) = number_before(t, &format!(" or fewer {kind} counters on")) {
            return Cond::Not(Box::new(Cond::OtherCountersAtLeast(n as i16 + 1)));
        }
    }
    if t.contains("or more +1/+1 counters on") {
        return Cond::CountersAtLeast(number_before(t, " or more +1/+1").unwrap_or(3) as i16);
    }
    if t.contains("power is") && t.contains("or less") {
        return Cond::PowerAtMost(number_after(t, "power is").unwrap_or(1) as i16);
    }
    if t.contains("power is") && t.contains("or greater") && !t.contains("with power") {
        return Cond::PowerAtLeast(number_after(t, "power is").unwrap_or(4) as i16);
    }
    if t.contains("or more treasures") {
        return Cond::Treasures(number_before(t, " or more treasures").unwrap_or(4));
    }
    if t.contains("if x is") && t.contains(" or more") {
        return Cond::XAtLeast(number_after(t, "if x is").unwrap_or(10) as i32);
    }
    if t.contains("has exactly") && t.contains(" life") {
        return Cond::OpponentLifeExactly(number_after(t, "has exactly").unwrap_or(10) as i32);
    }
    if t.contains("greater power or toughness than ~") {
        return Cond::SubjectBigger;
    }
    if t.contains("if it was attacking") {
        return Cond::SubjectWasAttacking;
    }
    if t.contains("dealt damage by ~ this turn") {
        return Cond::SubjectHurtBySource;
    }
    if t.contains("~ isn't a creature") {
        return Cond::SourceNotCreature;
    }
    if let Some(w) = word_after(t, "if ~ is a ") {
        return Cond::SourceSubtype(w.to_string());
    }
    if t.contains("loyalty counters among jaces") {
        return Cond::JaceLoyalty(number_before(t, " or more loyalty").unwrap_or(25) as i16);
    }
    if t.contains("activated a loyalty ability this turn") {
        return Cond::LoyaltyActivated;
    }
    if t.contains("any player controls a") && t.contains(" permanent") {
        let m = color_bits(t.split("any player controls a").nth(1).unwrap_or(""));
        if m != 0 {
            return Cond::AnyPermanentColor(m);
        }
    }
    if t.contains("haven't dealt combat damage") || t.contains("hasn't dealt combat damage") {
        return Cond::SourceNeverHit;
    }
    if t.contains("it has a ") && t.contains(" counter on it") && !t.contains("+1/+1") {
        return Cond::OtherCountersAtLeast(1);
    }
    if t.contains("it's attacking") || t.contains("he's attacking") || t.contains("~ is attacking")
    {
        return Cond::SourceAttacking;
    }
    if t.contains("scried or surveilled this turn") {
        return Cond::Scried;
    }
    if t.contains("opponent has cast a spell this turn") {
        return Cond::OpponentCastSpell;
    }
    if t.contains("noncombat damage last turn") {
        return Cond::OpponentLostLifeLastTurn;
    }
    if t.contains("or more creatures died this turn") {
        return Cond::CreaturesDied(number_before(t, " or more creatures died").unwrap_or(3));
    }
    if t.contains("died this turn") {
        return Cond::CreatureDiedThisTurn;
    }
    if t.contains("total power") && t.contains("or greater") {
        return Cond::TotalPower(number_after(t, "total power").unwrap_or(8) as u16);
    }
    // "If you controlled that creature" (Azog): its removal goes at opponents' creatures.
    if t.contains("if you controlled that creature") {
        return Cond::Chance(0.05);
    }
    if t.contains("is equipped") || t.contains("~ equipped") {
        return Cond::Equipped;
    }
    if t.contains("isn't prepared") {
        return Cond::NotPrepared;
    }
    if t.contains("cast from a graveyard")
        || t.contains("cast it from your graveyard")
        || t.contains("wasn't cast from your hand")
    {
        return Cond::CastFromGraveyard;
    }
    // "If you attacked with a Hero this turn or a Hero entered the battlefield under your
    // control this turn".
    if let Some(w) = word_after(t, "attacked with a ").filter(|_| t.contains(" entered")) {
        return Cond::AttackedOrEntered(w.to_string());
    }
    if t.contains("you've cast a noncreature spell this turn") {
        return Cond::CastNoncreatureThisTurn;
    }
    if let Some(k) = super::later::cond_index(t) {
        return Cond::Later(k);
    }
    // "If an artifact entered the battlefield under your control this turn" (Iron Man,
    // Master of Machines).
    if let Some(w) = t
        .split(" entered the battlefield under your control this turn")
        .next()
        .filter(|_| t.contains(" entered the battlefield under your control this turn"))
        .and_then(|h| h.rsplit(' ').next())
    {
        let types = types_in(w);
        if types != 0 {
            return Cond::TypeEnteredThisTurn(types);
        }
    }
    if t.trim_start_matches("if ").trim_end_matches(',') == "~ attacked this turn" {
        return Cond::SourceAttacked;
    }
    if t.contains("attacked this turn")
        || t.contains("attacked with")
        || t.contains("dealt combat damage by")
    {
        return Cond::AttackedThisTurn;
    }
    if t.contains("in your graveyard") {
        let n = number_before(t, " or more").unwrap_or(4);
        return Cond::Graveyard(n, t.contains("creature card"));
    }
    if t.contains("with power") && t.contains("or greater") {
        return Cond::ControlPower(number_after(t, "with power").unwrap_or(4));
    }
    if t.contains("with toughness") && t.contains("or greater") {
        return Cond::ControlToughness(number_after(t, "with toughness").unwrap_or(4));
    }
    if t.contains("unless you control a planeswalker") || t.contains("don't control a planeswalker")
    {
        return Cond::NoPlaneswalker;
    }
    if t.contains("control a planeswalker") {
        return Cond::HasPlaneswalker;
    }
    if t.contains("or more lands") || t.contains("or more other lands") {
        return Cond::ControlLands(number_before(t, " or more").unwrap_or(5));
    }
    if t.contains("you control") && t.contains(" or more ") {
        // "Two or more other Wolves": besides this one (itself a Wolf).
        if let (Some(n), Some(w)) = (
            number_before(t, " or more other "),
            word_after(t, " or more other "),
        ) {
            return Cond::ControlCount(n + 1, singular(w));
        }
        if let (Some(n), Some(w)) = (
            number_before(t, " or more "),
            word_after(t, " or more ").filter(|w| *w != "life" && !w.contains("counter")),
        ) {
            return Cond::ControlCount(n, singular(w));
        }
    }
    if t.contains("or more life") {
        return Cond::LifeAtLeast(number_before(t, " or more life").unwrap_or(20) as i32);
    }
    // "If your life total is 0 or less" (Georgiou, Terran Emperor).
    if let Some(rest) = t.split("your life total is ").nth(1).filter(|r| r.contains(" or less")) {
        if let Ok(n) = rest.split(' ').next().unwrap_or("").parse::<i32>() {
            return Cond::Not(Box::new(Cond::LifeAtLeast(n + 1)));
        }
    }
    if t.contains("starting life total") {
        // "At least 10 life more than your starting life total" (Ayli), "at least 10
        // greater than" - or just "greater than" it (Elenda's first sentence comes first).
        let first = t.split("starting life total").next().unwrap_or("");
        let n = first
            .rsplit("at least ")
            .next()
            .filter(|_| first.contains("at least "))
            .and_then(|r| r.split_whitespace().next())
            .and_then(|w| w.parse::<i32>().ok())
            .unwrap_or(1);
        return Cond::LifeAboveStart(n);
    }
    if t.contains("opponent lost life") || t.contains("been dealt noncombat damage") {
        return Cond::OpponentLostLife;
    }
    if t.contains("cards this turn") && t.contains("drawn") {
        return Cond::DrawnThisTurn(number_before(t, " or more").unwrap_or(2));
    }
    if t.contains("gained life this turn") {
        return Cond::GainedLife;
    }
    if t.contains("your turn") {
        return Cond::MyTurn;
    }
    // "Another" first: "if you control another Elf" is an Elf other than this one, not a
    // permanent of type "other".
    for key in [
        "if you control another ",
        "as long as you control another ",
        "if you control an ",
        "as long as you control an ",
        "if you control a ",
        "as long as you control a ",
    ] {
        if let Some(i) = t.find(key) {
            let rest = &t[i + key.len()..];
            // "An artifact creature or a Plan": either of those (each word must fit).
            let phrase = rest.split([',', '.']).next().unwrap_or("");
            if phrase.contains(" or a ") || phrase.contains(" or an ") {
                return Cond::Control(phrase.to_string(), key.contains("another"));
            }
            let word = rest.split([' ', ',', '.']).next().unwrap_or("");
            // Plurals and whole words ("Elves", "Wolves") name the subtype.
            let what = crate::restrict::subtype_word(word)
                .map(|id| crate::restrict::subtype_name(id).to_string())
                .unwrap_or_else(|| word.to_string());
            if !what.is_empty() {
                return Cond::Control(what, key.contains("another"));
            }
        }
    }
    if t.contains("behold a jace") {
        return Cond::CanBeholdJace;
    }
    Cond::Chance(0.5)
}

fn trig_of(w: &When, a: &abilities::Ability) -> Trig {
    let t = a.text.as_str();
    if let Some(trig) = super::mbc::trigger_of(t) {
        return trig;
    }
    let head = trigger_part(t);
    match w {
        When::Spell => Trig::Spell,
        When::Enters => Trig::Enters,
        When::Dies => Trig::Dies,
        // An Aura's or Equipment's "whenever equipped creature attacks".
        When::Attacks
            if t.starts_with("whenever equipped creature")
                || t.starts_with("whenever enchanted creature") =>
        {
            Trig::Event(Ev::EachAttacker, Filter::default())
        }
        When::Attacks => Trig::Attacks,
        // An Equipment's "whenever equipped creature deals combat damage to a player"
        // (Orcrist, Goldvein Pick): about the creature it's attached to (`Ev::CombatDamageAny`
        // is emitted for each creature that connects; `fire` keeps the attached one).
        When::CombatDamage
            if t.starts_with("whenever equipped creature")
                || t.starts_with("whenever enchanted creature") =>
        {
            Trig::Event(Ev::CombatDamageAny, Filter::default())
        }
        When::CombatDamage => Trig::CombatDamage,
        // Read from the trigger clause only: Alien Invasion's token "attacks each combat if
        // able" made its "at the beginning of combat on your turn" fire on every player's
        // combat (four tokens a round instead of one).
        When::EachTurn => Trig::Phase {
            phase: if head.contains("end step") {
                Phase::End
            } else if head.contains("draw step") {
                Phase::Draw
            } else if head.contains("beginning of combat")
                || head.contains("beginning of each combat")
            {
                Phase::Combat
            } else if head.contains("second main phase") {
                Phase::SecondMain
            } else if head.contains("main phase") {
                Phase::Main
            } else {
                Phase::Upkeep
            },
            // ("At the beginning of the end step", Frostbite Pyromental: each turn's.)
            any_player: head.contains("each upkeep")
                || head.contains("each end step")
                || head.contains("beginning of the end step")
                || head.contains("each combat")
                || head.contains("each player's")
                || head.contains("each opponent's"),
            opponents_only: head.contains("each opponent's"),
        },
        When::Event(e) => {
            let (kind, what) = match e {
                // "You cast a spell that targets ..., during an opponent's turn": the
                // spell is yours; what it targets or when isn't what it is.
                Event::Cast(what) => (
                    Ev::Cast,
                    what.split(" that target")
                        .next()
                        .unwrap_or("")
                        .split(" during ")
                        .next()
                        .unwrap_or(""),
                ),
                Event::OtherEnters(what) => (Ev::OtherEnters, what.as_str()),
                Event::Landfall => (Ev::Landfall, "a land you control"),
                Event::Death if trigger_part(t).contains("graveyard from anywhere") => {
                    (Ev::ToGraveyard, trigger_part(t))
                }
                Event::Death => (Ev::Death, trigger_part(t)),
                Event::GainLife => (Ev::GainLife, "you"),
                // "Whenever an opponent draws ...", "whenever a player draws ...".
                Event::Draw => (
                    Ev::Draw,
                    if trigger_part(t).contains("opponent") || trigger_part(t).contains("player") {
                        trigger_part(t)
                    } else {
                        "you"
                    },
                ),
                Event::Discard => (Ev::Discard, trigger_part(t)),
                // "Whenever a creature you control is dealt damage" (The Sensational
                // She-Hulk): only yours.
                Event::Damaged
                    if trigger_part(t).contains(" you control")
                        || trigger_part(t).contains(" an opponent controls") =>
                {
                    (Ev::Damaged, trigger_part(t))
                }
                Event::Damaged => (Ev::Damaged, "~"),
                Event::Counters => (Ev::Counters, trigger_part(t)),
                Event::Sacrifice => (Ev::Sacrifice, trigger_part(t)),
                Event::Tokens => (Ev::Tokens, "you"),
                Event::Targeted => (Ev::Targeted, "~"),
                // "Whenever a creature you control attacks (alone)": about each attacker.
                Event::OthersAttack if one_attacker(trigger_part(t)) => {
                    (Ev::EachAttacker, trigger_part(t))
                }
                // "Whenever a creature you control becomes tapped" (Captain America, Living
                // Legend): about each creature as it taps, for any reason. ("One or more
                // creatures you control become tapped" - Rewrite History - is once per batch:
                // see `emit_inner`.)
                Event::OthersAttack
                    if trigger_part(t).contains("becomes tapped")
                        || trigger_part(t).contains("become tapped") =>
                {
                    (Ev::Tapped, trigger_part(t))
                }
                Event::OthersAttack => (Ev::OthersAttack, "you"),
                Event::Other(what) => {
                    let k = if what.contains("teamwork") {
                        Ev::TeamworkTapped
                    } else if what.contains("loses life") || what.contains("lose life") {
                        Ev::LoseLife
                    } else if t.contains("scry or surveil") {
                        Ev::Scry
                    } else if t.contains("loyalty ability") {
                        Ev::LoyaltyActivated
                    } else if t.contains("activate an ability") {
                        Ev::AbilityActivated
                    } else if t.contains("becomes untapped") || t.contains("become untapped") {
                        Ev::Untapped
                    } else if t.contains("becomes tapped") || t.contains("become tapped") {
                        Ev::Tapped
                    } else if t.contains("noncombat damage") {
                        Ev::NoncombatDamage
                    } else if t.contains("combat damage") || t.contains("deal damage to a player") {
                        Ev::CombatDamageAny
                    } else if t.contains("whenever you face a dilemma") {
                        Ev::Dilemma
                    } else if t.contains("leaves your graveyard") || t.contains("cards leave your graveyard") {
                        Ev::LeavesGraveyard
                    } else if t.contains("owner's hand") {
                        Ev::Bounced
                    } else if t.contains(" blocks") {
                        Ev::Blocks
                    } else if t.contains("casts a spell that targets ~")
                        || t.contains("cast a spell that targets ~")
                    {
                        // "Whenever a player casts a spell that targets ~" (Speedball): spells
                        // only, as they are cast - not abilities ("becomes the target").
                        Ev::Cast
                    } else if t.contains("targets ~") {
                        Ev::Targeted
                    } else if t.contains(" casts") || t.contains(" cast ") {
                        Ev::Cast
                    } else if t.contains(" dies") || t.contains(" die,") {
                        Ev::Death
                    } else {
                        Ev::Other
                    };
                    (k, what.as_str())
                }
            };
            let mut f = filter_of(what);
            // "Whenever you sacrifice a token", "whenever you put counters on ...": yours.
            if f.yours.is_none()
                && (head.starts_with("whenever you ") || head.starts_with("when you "))
            {
                f.yours = Some(true);
            }
            if matches!(
                kind,
                Ev::Cast
                    | Ev::GainLife
                    | Ev::Draw
                    | Ev::Tokens
                    | Ev::OthersAttack
                    | Ev::EachAttacker
                    | Ev::Landfall
                    | Ev::Scry
                    | Ev::LoyaltyActivated
                    | Ev::AbilityActivated
                    | Ev::CombatDamageAny
                    | Ev::LeavesGraveyard
            ) && f.yours.is_none()
                && !what.contains("player")
                && !what.contains("opponent")
            {
                f.yours = Some(true);
            }
            if kind == Ev::ToGraveyard {
                // Cards: tokens never go to a graveyard.
                f.nontoken = true;
            }
            if kind == Ev::NoncombatDamage {
                // "an opponent is dealt noncombat damage": the event is about the opponent.
                f.yours = Some(false);
                f.types = 0;
            }
            if matches!(kind, Ev::Cast | Ev::LoyaltyActivated | Ev::Draw)
                && what.contains("opponent")
            {
                f.yours = Some(false);
            }
            // "Whenever you cast a spell that targets a creature you control" (Colleen Wing,
            // Ms. Marvel), "an Equipment spell or a spell that targets ..." (Danitha): tricks,
            // Auras and Equipment - noncreature spells - not creature spells. A spell of a
            // named kind ("an instant or sorcery spell that targets") keeps its kind.
            // ("Whenever a player casts a spell that targets ~", Speedball, reads as
            // `Event::Other`.)
            let cast_what: Option<&str> = match e {
                Event::Cast(w) => Some(w.as_str()),
                Event::Other(w) if kind == Ev::Cast => Some(w.as_str()),
                _ => None,
            };
            if cast_what.is_some_and(|w| {
                w.split(" that target")
                    .next()
                    .is_some_and(|h| h.ends_with("a spell"))
                    && w.contains("that targets")
            }) {
                let yours = f.yours;
                f = Filter {
                    yours,
                    not_types: T_CREATURE | T_LAND,
                    ..Default::default()
                };
            }
            // ... and what it must target, compared with what the spell really targets as
            // it is cast (`Game::spell_target_chosen`).
            if let Some(w) = cast_what {
                if let Some(what) = w.split("that targets ").nth(1) {
                    let mut t = 0;
                    if what.starts_with('~') {
                        // This very permanent, not any creature of its controller's.
                        t |= TGT_SELF;
                    } else {
                        if what.contains("you control") {
                            t |= TGT_OWN_CREATURE;
                        }
                        if what.contains("opponent") {
                            t |= TGT_OPP_CREATURE | TGT_OPPONENT;
                        }
                        if what.contains("artifact") || what.contains("land") {
                            t |= TGT_ARTIFACT_LAND;
                        }
                        // "That targets one or more creatures" (Storm, Windrider): anyone's.
                        if t == 0 && what.contains("creature") {
                            t |= TGT_OWN_CREATURE | TGT_OPP_CREATURE;
                        }
                    }
                    // Something else: no spell matches (left at no bits the filter was off
                    // and every spell set the trigger off).
                    if t == 0 {
                        t = TGT_UNREAD;
                    }
                    if w.starts_with("an equipment spell or") {
                        t |= TGT_OR_EQUIPMENT;
                    }
                    f.targets = t;
                }
            }
            if matches!(e, Event::Cast(_)) {
                f.yours = Some(true);
            }
            Trig::Event(kind, f)
        }
        // The parser counts each {X} as 2; the game picks X when it's activated.
        When::Activated(c) => Trig::Activated {
            mana: c.mana.saturating_sub(2 * act_cost(t).x as u32).min(255) as u8,
            cost: act_mana(t, c.mana.saturating_sub(2 * act_cost(t).x as u32)),
            tap: c.tap,
            sac_self: c.sacrifice && !c.discard,
            sac_other: c.sacrifice_other,
            discard: c.discard,
            life: if c.life {
                number_after(t, "pay").unwrap_or(2)
            } else {
                0
            },
            sorcery: t.contains("only as a sorcery"),
            extra: act_cost(t),
        },
        When::PowerUp(c) => {
            // The parser keeps only the total; read the coloured cost from the text
            // ("power-up — {c}{w}{u}{b}{r}{g}: ...").
            let cost_text = t.split(':').next().unwrap_or("");
            let m = Mana::parse(cost_text);
            Trig::PowerUp(if m.total() > 0 {
                m
            } else {
                Mana::generic(c.mana)
            })
        }
        When::Loyalty(n) => Trig::Loyalty((*n).clamp(-20, 20) as i8),
        When::Chapter(n) => Trig::Chapter((*n).min(10) as u8),
        When::Reflexive => Trig::Reflexive,
        When::Then => Trig::Then,
        When::Static => Trig::Static,
    }
}

/// Card types named in a cost ("a creature or planeswalker", "another creature or artifact").
fn types_in(phrase: &str) -> u16 {
    let mut bits = 0;
    for (word, bit) in [
        ("creature", T_CREATURE),
        ("artifact", T_ARTIFACT),
        ("enchantment", T_ENCHANTMENT),
        ("planeswalker", T_PLANESWALKER),
        ("land", T_LAND),
    ] {
        if phrase.contains(word) && !phrase.contains(&format!("non{}", word)) {
            bits |= bit;
        }
    }
    if bits == 0 {
        // "a permanent", "a nonland permanent"
        bits = if phrase.contains("nonland") {
            0xFFFF & !T_LAND
        } else {
            0xFFFF
        };
    }
    bits
}

/// The card types a flicker may exile ("exile up to one other target nonland permanent you
/// control", "exile two target creatures and/or lands you control"): `0xFFFF` for any.
pub fn blink_types(text: &str) -> u16 {
    let clause = text
        .split("exile ")
        .nth(1)
        .unwrap_or("")
        .split([',', '.'])
        .next()
        .unwrap_or("");
    // ("Another target nonland, nontoken permanent" - Wiccan - is cut at the comma.)
    if clause.contains("nonland") {
        return 0xFFFF & !T_LAND;
    }
    let mut t = 0;
    for (w, bit) in [
        ("creature", T_CREATURE),
        ("artifact", T_ARTIFACT),
        ("enchantment", T_ENCHANTMENT),
        ("planeswalker", T_PLANESWALKER),
        ("land", T_LAND),
    ] {
        if clause.contains(w) && !clause.contains(&format!("non{}", w)) {
            t |= bit;
        }
    }
    if t == 0 { 0xFFFF } else { t }
}

/// What a card's "... : Add ..." lines make (see `mana_lines`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ManaLines {
    /// Colours (and `COLORLESS`) of the lines that cost only {T}, always usable.
    pub free: u8,
    /// Colours of "{T}: Add {W} or {U}. Activate only if this land entered this turn or if
    /// you control a basic land".
    pub cond: u8,
    /// A mana ability costs mana besides {T} (a filter: "{1}, {T}: Add one mana of any
    /// color").
    pub costed: bool,
    /// "Add one mana of any color in your commander's color identity" (Command Tower).
    pub identity: bool,
    /// "Add one mana of any color that a land an opponent controls could produce" (Fellwar
    /// Stone, Exotic Orchard).
    pub opp_lands: bool,
}

/// Reads a card's mana abilities line by line (lowercase text, reminders dropped).
pub fn mana_lines(own_text: &str) -> ManaLines {
    let mut m = ManaLines::default();
    for line in own_text.lines() {
        let Some((cost, effect)) = line.split_once(": ") else {
            continue;
        };
        if !effect.starts_with("add ") {
            continue;
        }
        let what = effect.split(". ").next().unwrap_or(effect);
        let mut colours = 0u8;
        if what.contains("mana of any") || what.contains("any combination of colors") {
            colours = 0b11111;
        }
        for sym in crate::card::symbols_in(what) {
            match crate::card::COLORS
                .iter()
                .position(|c| sym.len() == 1 && sym.starts_with(*c))
            {
                Some(i) => colours |= 1 << i,
                None if sym == "C" => colours |= COLORLESS,
                None => {}
            }
        }
        if what.contains("commander's color identity") {
            m.identity = true;
        }
        if what.contains("a land an opponent controls could produce") {
            m.opp_lands = true;
        }
        let paid = crate::card::symbols_in(cost)
            .iter()
            .any(|s| !matches!(s.as_str(), "T" | "Q"));
        if paid {
            m.costed = true;
        } else if line.contains("entered this turn or if you control a basic land") {
            m.cond |= colours & 0b11111;
        } else if crate::card::symbols_in(cost).iter().any(|s| s == "T") {
            m.free |= colours;
        }
    }
    m
}

/// The mana part of an activated ability's cost ("{2}{w}, {t}, sacrifice ~: ..."), its
/// colours included (CR 602.2b) and {X} left out (chosen when it's activated). `n` is the
/// parser's count of its mana symbols: if the two readings disagree, `n` generic.
pub fn act_mana(text: &str, n: u32) -> Mana {
    let cost = text.split(':').next().unwrap_or("");
    let syms: String = crate::card::symbols_in(cost)
        .into_iter()
        .filter(|s| !matches!(s.as_str(), "T" | "Q" | "X" | "E"))
        .map(|s| format!("{{{}}}", s))
        .collect();
    let m = Mana::parse(&syms);
    if m.total() == n { m } else { Mana::generic(n) }
}

/// The parts of an activated ability's cost beyond mana, {T}, sacrifices, discards and life.
fn act_cost(text: &str) -> ActCost {
    let cost = text.split(": ").next().unwrap_or("");
    let mut a = ActCost {
        x: crate::card::symbols_in(cost)
            .iter()
            .filter(|s| s.eq_ignore_ascii_case("x"))
            .count() as u8,
        boast: text.contains("activate only if ~ attacked this turn"),
        station: text.starts_with(abilities::STATION),
        ..Default::default()
    };
    for part in cost.split(", ") {
        let p = part.trim();
        let count = |rest: &str| {
            rest.split_whitespace()
                .next()
                .and_then(|w| {
                    if w == "another" {
                        Some(1)
                    } else {
                        number_word(w)
                    }
                })
                .unwrap_or(1)
        };
        if let Some(rest) = p.strip_prefix("remove ").filter(|r| r.ends_with("counters from among creatures you control")) {
            a.remove_among = count(rest);
        } else if let Some(rest) = p.strip_prefix("remove ") {
            // "Remove three incubation counters from ~", "remove a +1/+1 counter from ~".
            a.remove = count(rest);
            a.remove_plus = rest.contains("+1/+1");
            a.remove_all = rest.starts_with("any number");
        } else if p.starts_with("put a ") && p.contains(" counter on ~") {
            a.add_counter = if p.contains("stun") { 1 } else { 2 };
        } else if let Some(rest) = p.strip_prefix("tap ").filter(|r| r.contains("untapped ")) {
            // "Tap two untapped artifacts you control", "tap ten untapped elves you control".
            a.tap_others = count(rest);
            let what = rest.split("untapped ").nth(1).unwrap_or("");
            let w = singular(what.split_whitespace().next().unwrap_or(""));
            a.tap_source_too = !rest.starts_with("another") && !cost.contains("{t}");
            match w.as_str() {
                "artifact" if what.starts_with("artifact creature") => {
                    a.tap_types = T_CREATURE;
                    a.tap_artifact_creatures = true;
                }
                "artifact" => a.tap_types = T_ARTIFACT,
                "creature" => a.tap_types = T_CREATURE,
                "land" => a.tap_types = T_LAND,
                _ => {
                    a.tap_types = T_CREATURE;
                    a.tap_subtype = Some(w);
                }
            }
        } else if p.starts_with("sacrifice ") && p.contains(" or discard ") {
            a.sac_or_discard = true;
            a.discard_nonland = p.contains("discard a nonland");
        } else if p.starts_with("exile ~ from your graveyard") {
            a.from_graveyard = true;
        } else if p == "put ~ from your graveyard on the bottom of your library" {
            a.from_graveyard = true;
            a.to_library = true;
        } else if p.starts_with("exile ~ from your hand")
            || p == "discard ~"
            || p == "discard this card"
        {
            // ("{1}{B}, Discard this card: ..." works from the hand only.)
            a.from_hand = true;
        } else if p == "exile ~" {
            a.exile_self = true;
        } else if p.starts_with("return ~ to") {
            a.return_self = true;
        } else if let Some(rest) = p
            .strip_prefix("exile ")
            .filter(|_| p.contains("from your graveyard"))
        {
            if p.contains("black mana symbols") {
                a.black_pips = number_before(p, " or more black").unwrap_or(15);
            } else {
                // "Exile another creature card from your graveyard", "exile two cards".
                a.exile_cards = count(rest);
                a.exile_creatures = rest.contains("creature");
            }
        }
    }
    a
}

/// A cost paid while the ability resolves: "you may pay {2}. If you do, ...", "remove a
/// bait counter from ~. If you do, ...", "you may sacrifice another creature. When you do".
fn pay_of(text: &str) -> Option<PayCost> {
    let end = [". if you do,", ". when you do,"]
        .iter()
        .filter_map(|m| text.find(m))
        .min()?;
    // Gifts and overload have their own rules; "when the fourth plan counter is put on ~,
    // sacrifice it. When you do" is sacrificed as the counter goes on.
    if text.contains("gift")
        || text.contains("overload")
        || text.contains(" counter is put on")
        || super::mbc::pays_itself(text)
    {
        return None;
    }
    let before = &text[..end];
    let start = before.rfind(". ").map(|i| i + 2).unwrap_or(0);
    let sentence = &before[start..];
    // A condition on the payment itself ("if it has six or more quest counters on it,
    // sacrifice it").
    let cond = sentence
        .strip_prefix("then ")
        .unwrap_or(sentence)
        .strip_prefix("if ")
        .map(|c| {
            let c = c.replace(" of more ", " or more ");
            if c.contains(" counters on it") && c.contains(" or more ") {
                Cond::OtherCountersAtLeast(number_before(&c, " or more").unwrap_or(1) as i16)
            } else {
                cond_from(&c)
            }
        });
    let (optional, phrase) = match sentence.find("you may ") {
        Some(i) => (true, sentence[i + 8..].trim()),
        None => (
            false,
            sentence
                .rsplit(", ")
                .next()
                .unwrap_or(sentence)
                .trim()
                .trim_start_matches("then "),
        ),
    };
    let cost = if phrase.starts_with("sacrifice ") {
        if phrase == "sacrifice ~" || phrase == "sacrifice it" {
            ResCost::SacrificeSelf
        } else if phrase.contains(" or discard a ") {
            ResCost::SacrificeOrDiscard(
                types_in(phrase.split(" or discard").next().unwrap_or("")),
                phrase.contains("or discard a nonland"),
            )
        } else {
            ResCost::Sacrifice {
                types: types_in(phrase),
                other: phrase.contains("another"),
            }
        }
    } else if let Some(rest) = phrase.strip_prefix("pay ") {
        if rest.starts_with("any amount of life") {
            ResCost::LifeAny
        } else if rest.contains("life") {
            ResCost::Life(number_word(rest.split_whitespace().next().unwrap_or("")).unwrap_or(2))
        } else {
            ResCost::Mana(Mana::parse(rest))
        }
    } else if phrase.starts_with("discard a card") {
        ResCost::Discard
    } else if phrase.starts_with("remove ") && phrase.contains("counter") {
        ResCost::RemoveCounter {
            plus: phrase.contains("+1/+1"),
        }
    } else if phrase.starts_with("exile ~ and") && phrase.contains("named ~") {
        ResCost::ExileNamed(number_before(phrase, " cards named").unwrap_or(4))
    } else if phrase == "exile it" || phrase == "exile ~" {
        ResCost::ExileSelf
    } else if matches!(phrase, "tap him" | "tap her" | "tap it" | "tap ~") {
        ResCost::TapSelf
    } else if optional {
        ResCost::Free
    } else {
        return None;
    };
    let skip_from = abilities::effects_count(&text[..start]).min(255) as u8;
    let first = if cost == ResCost::Free {
        skip_from
    } else {
        abilities::effects_count(before).min(255) as u8
    };
    Some(PayCost {
        cost,
        optional,
        cond,
        skip_from,
        first: first.max(skip_from),
    })
}

/// "Return target creature card from your graveyard to your hand. If it's a Zombie card,
/// draw a card." / "Reveal the top card of your library. If it's an artifact card, draw a
/// card." / "Destroy target artifact or enchantment. If that permanent was a legendary
/// enchantment, draw a card."
fn gate_of(text: &str) -> Option<Gate> {
    // "Put a +1/+1 counter on him. If he's attacking, untap him and there is an additional
    // combat phase": only that part needs it.
    if let Some(start) = [
        ". if he's attacking",
        ". if it's attacking",
        ". if she's attacking",
        ". if that spell's mana value",
    ]
    .iter()
    .filter_map(|k| text.find(k))
    .min()
    {
        let start = start + 2;
        let sentence = text[start..].split(". ").next().unwrap_or("");
        let through = format!("{}{}.", &text[..start], sentence);
        return Some(Gate {
            from: abilities::effects_count(&text[..start]).min(255) as u8,
            to: abilities::effects_count(&through).min(255) as u8,
            types: 0,
            subtype: None,
            top: false,
            cond: Some(if sentence.contains("attacking") {
                Cond::SourceAttacking
            } else {
                cond_from(sentence)
            }),
        });
    }
    // "Untap another target creature you control. If that creature is a Bear, put a +1/+1
    // counter on it": the creature it chose.
    if let Some(start) = text.find(". if that creature is ") {
        let start = start + 2;
        let sentence = text[start..].split(". ").next().unwrap_or("");
        let what = sentence["if that creature is ".len()..]
            .split(',')
            .next()
            .unwrap_or("")
            .trim_start_matches("an ")
            .trim_start_matches("a ")
            .to_string();
        let through = format!("{}{}.", &text[..start], sentence);
        return Some(Gate {
            from: abilities::effects_count(&text[..start]).min(255) as u8,
            to: abilities::effects_count(&through).min(255) as u8,
            types: 0,
            subtype: None,
            top: false,
            cond: Some(Cond::TargetIs(what)),
        });
    }
    card_gate(text)
}

/// The card-kind form of `gate_of`.
fn card_gate(text: &str) -> Option<Gate> {
    let start = [
        ". if it's a",
        ". if that card is a",
        ". if that permanent was a",
    ]
    .iter()
    .filter_map(|k| text.find(k))
    .min()?
        + 2;
    let before = &text[..start];
    let top = before.contains("top card of your library");
    if !(top
        || before.contains("destroy target")
        || before.contains("return target") && before.contains("to your hand"))
    {
        return None;
    }
    let sentence = text[start..].split(". ").next().unwrap_or("");
    let (cond, _) = sentence.split_once(", ")?;
    let mut types = 0;
    let mut subtype = None;
    for w in cond
        .split_whitespace()
        .skip_while(|w| *w != "a" && *w != "an")
        .skip(1)
    {
        match w {
            "creature" => types |= T_CREATURE,
            "artifact" => types |= T_ARTIFACT,
            "enchantment" => types |= T_ENCHANTMENT,
            "land" => types |= T_LAND,
            "planeswalker" => types |= T_PLANESWALKER,
            "instant" => types |= T_INSTANT,
            "sorcery" => types |= T_SORCERY,
            "legendary" => types |= T_LEGENDARY,
            "card" | "permanent" => {}
            w => subtype = Some(w.to_string()),
        }
    }
    let through = format!("{}{}.", &text[..start], sentence);
    Some(Gate {
        from: abilities::effects_count(before).min(255) as u8,
        to: abilities::effects_count(&through).min(255) as u8,
        types,
        subtype,
        top,
        cond: None,
    })
}

/// "As an additional cost to cast this spell, sacrifice a creature or pay {3}{B}."
fn extra_cost_of(abilities: &[SimAbility]) -> Option<ExtraCost> {
    let key = "as an additional cost to cast ~, ";
    let t = abilities
        .iter()
        .find(|a| a.text.contains(key))?
        .text
        .as_str();
    let rest = t.split(key).nth(1)?;
    let rest = rest.split('.').next().unwrap_or(rest);
    let (what, pay) = match rest.split_once(" or pay ") {
        Some((w, m)) => (w, Some(Mana::parse(m))),
        None => (rest, None),
    };
    Some(if what.starts_with("sacrifice ") {
        match pay {
            Some(m) => ExtraCost::SacrificeOrPay(types_in(what), m),
            None => ExtraCost::Sacrifice(types_in(what)),
        }
    } else if what.starts_with("discard a card") {
        match pay {
            Some(m) => ExtraCost::DiscardOrPay(m),
            None => ExtraCost::Discard,
        }
    } else if let Some(sub) = what
        .strip_prefix("behold an ")
        .or_else(|| what.strip_prefix("behold a "))
    {
        ExtraCost::BeholdOrPay(sub.trim().to_string(), pay.unwrap_or_default())
    } else {
        return None;
    })
}

/// "Ward {2}", "Ward—Pay 2 life", "Ward—{3}, Pay 3 life", "Ward—Discard a card or pay {2}".
fn ward_of(words: &[String]) -> (u8, WardCost) {
    let Some(k) = words.iter().find(|k| k.starts_with("ward")) else {
        return (0, WardCost::default());
    };
    let rest = k["ward".len()..].trim_start_matches(['—', '-', ' ']);
    let mana = Mana::parse(rest).total().min(255) as u8;
    let mut w = WardCost::default();
    if rest.contains(" life") {
        w.life = number_after(rest, "pay").unwrap_or(2);
    }
    if rest.contains("discard") {
        w.discard = true;
        w.discard_or_mana = rest.contains(" or pay");
    }
    if let Some(n) = word_after(rest, "sacrifice ").and_then(number_word) {
        w.sacrifice = n;
    }
    if rest.contains("poison") {
        w.poison = word_after(rest, "get ").and_then(number_word).unwrap_or(3);
    }
    if mana == 0 && w == WardCost::default() {
        return (2, w);
    }
    (mana, w)
}

/// Undoes the parser's "the first card drawn only replaces the one paid" reading where the
/// simulator pays the discard itself: the draw is the full number again.
fn redraw(effects: &mut [Effect]) {
    if let Some(e) = effects
        .iter_mut()
        .find(|e| matches!(e, Effect::Loot) || matches!(e, Effect::Draw { you: true, .. }))
    {
        *e = match e {
            Effect::Draw { amount, .. } => Effect::Draw {
                amount: abilities::Amount {
                    n: amount.n + 1,
                    x: amount.x,
                },
                you: true,
            },
            _ => Effect::Draw {
                amount: abilities::Amount::fixed(1),
                you: true,
            },
        };
    }
}

/// "When the third plan counter is put on ~": the counter count a reflexive ability waits for.
fn counter_goal(text: &str) -> Option<i16> {
    let i = text.find(" counter is put")?;
    let before: Vec<&str> = text[..i].split_whitespace().collect();
    before
        .iter()
        .rev()
        .take(3)
        .find_map(|w| number_word(w).filter(|&n| n > 1))
        .map(|n| n as i16)
}

/// Rules the game acts on that the card reader leaves out or names differently: they
/// become `Effect::Rule`s the resolver plays (see `resolve::RULES_MODELLED`).
fn sim_rules(text: &str, effects: &mut Vec<Effect>) {
    let rule = |effects: &mut Vec<Effect>, label: &str| {
        if !effects
            .iter()
            .any(|e| matches!(e, Effect::Rule(l) if l == label))
        {
            effects.push(Effect::Rule(label.to_string()));
        }
    };
    let body = text.split_once(": ").map_or(text, |(c, b)| {
        // "{2}{R}{R}{G}{G}: Transform ~": the effect after an activation cost.
        if c.contains('{') || c.contains("sacrifice") || c.contains("remove") {
            b
        } else {
            text
        }
    });
    if body.starts_with("transform ~") {
        rule(effects, "transforms");
    }
    if text.contains("take an extra turn after this one") {
        rule(effects, "extra turn");
    }
    // "Draw a card, then you may put a land card from your hand onto the battlefield tapped"
    // (H.E.R.B.I.E., Scout Unit): an extra land, not a land drop.
    if text.contains("put a land card from your hand onto the battlefield") {
        rule(effects, "puts a land from hand onto the battlefield");
    }
    if body.starts_with("end the turn") {
        rule(effects, "ends the turn");
    }
    // "Target creature can't block this turn" (Sower of Chaos, Frenzied Goblin).
    if text.contains("target creature can't block this turn")
        || text.contains("target creature can't block until end of turn")
    {
        rule(effects, "can't block this turn");
    }
    // "Fblthp's owner shuffles him into their library", "Gandalf's owner shuffles him into
    // their library and draws three cards".
    if text.contains("~'s owner shuffles") && text.contains("into their library") {
        rule(effects, "shuffles itself into its library");
    }
    // Tinybones: "Whenever an opponent discards a card, exile it from their graveyard with a
    // stash counter on it".
    if text.contains("exile it from their graveyard with a stash counter") {
        effects.clear();
        rule(effects, "stashes the discarded card");
    }
    // "Target opponent creates The Void, a legendary 5/5 black Horror Villain creature token
    // with flying, indestructible, ..." (The Sentry).
    if (text.contains("target opponent creates") || text.contains("an opponent creates"))
        && text.contains("creature token")
        && !effects.iter().any(|e| matches!(e, Effect::Tokens { .. }))
    {
        effects.retain(|e| !matches!(e, Effect::Rule(_)));
        rule(effects, "an opponent creates a creature token");
    }
    if text.contains("you get an emblem with \"") {
        effects.clear();
        rule(effects, "you get an emblem");
    }
    // "Up to one target creature gets -4/-1 until your next turn" (Garruk, Veiled Butcher).
    if text.contains(" until your next turn") && text.contains("target creature gets ") {
        effects.retain(|e| {
            !matches!(
                e,
                Effect::Pump { .. } | Effect::Shrink { .. } | Effect::PlusCounters { .. }
            )
        });
        rule(effects, "gets +N/+N until your next turn");
    }
    // "This land becomes a 3/3 creature with vigilance", "it becomes a 0/0 Construct Hero
    // artifact creature with flying ... until end of turn" (Soulstone Sanctuary, Crawling
    // Barrens, Iron Man Armor, Beorn's Hospitality): the permanent itself.
    let animates = [
        "~ becomes a",
        "this land becomes a",
        "this enchantment becomes a",
    ]
    .iter()
    .any(|w| body.contains(w))
        || body.contains("it becomes a 0/0")
        || body.contains("have it become a");
    if animates && body.contains(" creature") && !body.contains("copy") && !body.contains("target")
    {
        rule(effects, "becomes a creature");
    }
    // "Counter target spell. If a permanent spell is countered this way, exile it instead
    // ... You may cast that card without paying its mana cost for as long as it remains
    // exiled" (Thranduil's Decree): about the countered card (`Game::cast`), not a free
    // spell from the hand.
    if text.contains("if a permanent spell is countered this way, exile it instead") {
        effects.retain(|e| matches!(e, Effect::CounterSpell));
    }
    // "Return target spell to its owner's hand" (Bilbo's Gambit): played as a counter that
    // puts the spell back into its owner's hand.
    if text.starts_with("return target spell to its owner's hand") {
        effects.clear();
        effects.push(Effect::CounterSpell);
    }
    // Armor Wars II: "Artifact spells you cast this turn cost {1} less to cast".
    if text.contains("spells you cast this turn cost {") {
        rule(effects, "spells cost less this turn");
    }
    // World War Hulk I: "The next red or green creature spell you cast this turn can be cast
    // without paying its mana cost".
    if text.contains("spell you cast this turn can be cast without paying its mana cost") {
        effects.retain(|e| !matches!(e, Effect::FreeSpell));
        rule(effects, "the next spell this turn is free");
    }
    // "Until your next turn, whenever a creature attacks you or a planeswalker you control,
    // it gets -5/-0 until end of turn" (Jace), "until your next turn, whenever one or more
    // creatures attack one of your opponents, those creatures get +2/+2 and gain trample"
    // (Garruk): attack modifiers that last until your next turn.
    if text.contains("until your next turn, whenever a creature attacks you")
        || text.contains(
            "until your next turn, whenever one or more creatures attack one of your opponents",
        )
    {
        effects.clear();
        rule(effects, "attacks change until your next turn");
    }
    if text.contains("an opponent gains control of ~") {
        rule(effects, "gives itself to an opponent");
    }
    // "Until end of turn, creatures you control with toughness greater than their power
    // assign combat damage equal to their toughness" (The Kingpin of Crime).
    if text.contains("assign combat damage equal to their toughness") {
        rule(effects, "assigns combat damage by toughness");
    }
    // "Target creature has base power and toughness 4/5 until end of turn", "~ has base
    // power and toughness 6/6": not the Aura/Equipment statics (`AttachedSets`).
    if text.contains("base power and toughness ")
        && !text.starts_with("enchanted ")
        && !text.starts_with("equipped ")
        && !text.contains("loses all abilities")
    {
        effects.retain(|e| !matches!(e, Effect::Rule(l) if l == "sets base power/toughness"));
        // "Target creature has base power and toughness 0/0 until end of turn" (Multiply by
        // Zero): only its base size - counters and other bonuses still apply - not -20/-20.
        if text.contains("target creature has base power and toughness 0/0") {
            effects.retain(|e| !matches!(e, Effect::Shrink { .. }));
        }
        // "Target artifact or creature becomes an artifact creature with base power and
        // toughness 4/4 and gains flying" (I Am Iron Man): the keywords go to the same
        // permanent, given with its new size (`Game::set_base_pt`).
        if text.contains("target") && text.contains("becomes an artifact creature with base") {
            effects.retain(|e| !matches!(e, Effect::Grant { .. }));
        }
        rule(effects, "sets base power/toughness");
    }
    // "Until end of turn, target creature gains 'When this creature dies, return it to the
    // battlefield tapped under its owner's control with a +1/+1 counter on it'".
    if text.contains("gains \"when ~ dies, return it to the battlefield")
        || text.contains("gains \"when this creature dies, return it to the battlefield")
    {
        rule(effects, "returns when it dies");
    }
}

fn compile_abilities(parsed: &abilities::Parsed) -> Vec<SimAbility> {
    let mut out = Vec::new();
    let mut instead: Vec<bool> = Vec::new();
    for a in &parsed.abilities {
        let mut cond = cond_of(&a.text, a.conditional);
        // "~ can't attack unless you control two or more other Wolves": the condition under
        // which it may attack (see `Game::can_attack`).
        if a.when.iter().all(|w| *w == When::Static)
            && let Some(rest) = a.text.split("~ can't attack unless ").nth(1)
        {
            cond = cond_from(rest);
        }
        let whens: Vec<&When> = if a.when.is_empty() {
            vec![&When::Static]
        } else {
            a.when.iter().collect()
        };
        let pay = if a.modal { None } else { pay_of(&a.text) };
        for w in whens {
            let trig = trig_of(w, a);
            let mut effects = a.effects.clone();
            // "{2}, {T}, Discard a card: Draw a card for each card you've discarded this
            // turn" (Misty Knight): the parser nets it to a loot; the simulator pays the
            // discard and counts the discards when it resolves.
            if a.text
                .contains("draw a card for each card you've discarded this turn")
            {
                for e in effects.iter_mut() {
                    if *e == Effect::Loot {
                        *e = Effect::Draw {
                            amount: crate::abilities::Amount { n: 1, x: true },
                            you: true,
                        };
                    }
                }
            }
            // Discards the simulator pays itself: the parser's "draw one fewer" undone.
            let body = a.text.split(": ").nth(1).unwrap_or("");
            let pays_discard = matches!(trig, Trig::Activated { discard: true, .. })
                && !body.contains("discard")
                && !body.contains("connive")
                || pay.as_ref().is_some_and(|p| {
                    matches!(p.cost, ResCost::Discard | ResCost::SacrificeOrDiscard(..))
                        && a.text.contains("if you do, draw")
                });
            if pays_discard {
                redraw(&mut effects);
            }
            sim_rules(&a.text, &mut effects);
            // A mode the reader leaves to the simulator ("• Net — Target creature can't block
            // this turn", Hawkeye's Trick Arrows): its rule goes in that mode's group.
            let mut modes = a.modes.clone();
            if a.modal
                && modes.len() == a.mode_texts.len()
                && modes.iter().map(|&m| m as usize).sum::<usize>() == effects.len()
            {
                let mut at = 0;
                for (m, t) in a.mode_texts.iter().enumerate() {
                    let n = modes[m] as usize;
                    if (t.contains("target creature can't block this turn")
                        || t.contains("target creature can't block until end of turn"))
                        && !effects[at..at + n]
                            .iter()
                            .any(|e| matches!(e, Effect::Rule(l) if l == "can't block this turn"))
                    {
                        effects.insert(at + n, Effect::Rule("can't block this turn".into()));
                        modes[m] += 1;
                    }
                    at += modes[m] as usize;
                }
            }
            let event = matches!(trig, Trig::Event(..))
                || trig == Trig::Then && a.text.starts_with("whenever ");
            // A trigger about another creature: "it"/"that creature" may be that one (not
            // when the trigger is about the card itself: "whenever ~ is dealt damage, put a
            // counter on him").
            if event && !trigger_part(&a.text).contains('~') {
                for e in effects.iter_mut() {
                    for t in e.targets_mut() {
                        if t.restr.has(crate::restrict::PREV) {
                            t.restr.flags |= crate::restrict::SUBJECT;
                        }
                    }
                }
            }
            out.push(SimAbility {
                trig,
                cond: cond.clone(),
                // (A "may" only inside a quoted ability the effect grants - Mole Man's
                // Moloid token - doesn't make the ability itself optional.)
                // (Nor does "each player sacrifices ... If you sacrificed a permanent this
                // way, you may return another permanent card" - Deadly Brew: the sacrifice
                // happens.)
                optional: a.optional
                    && {
                        let outside: String = a.text.split('"').step_by(2).collect();
                        !a.text.contains('"') || outside.contains(" may ")
                    }
                    && !a
                        .text
                        .contains("if you sacrificed a permanent this way, you may return another")
                    // ("Exile the top card of your library. Until the end of your next turn,
                    // you may play that card" - Blazing Crescendo: the exile happens; the
                    // "may" is only the permission to play it.)
                    && !(*w == When::Spell
                        && a.text.starts_with("exile the top card of your library. until")
                        && a.text.matches(" may ").count() == 1
                        && a.text.contains("you may play that card")),
                once: a.once,
                modal: a.modal,
                modes,
                mode_texts: a
                    .mode_texts
                    .iter()
                    .map(|m| format!("{} — {}", a.text, m))
                    .collect(),
                mode_restr: a
                    .mode_texts
                    .iter()
                    .map(|m| crate::restrict::object_restr(m))
                    .collect(),
                mode_views: Vec::new(),
                modes_announce: false,
                effects,
                text: a.text.clone().into(),
                until_eot: a.text.contains("until end of turn"),
                counter_goal: if *w == When::Reflexive {
                    counter_goal(&a.text)
                } else {
                    None
                },
                filter: filter_of(&a.text),
                // "For the first time each turn", "your first noncreature spell each turn":
                // the first such event each turn.
                once_per_turn: a.text.contains("only once each turn")
                    || a.text.contains("for the first time each turn")
                    || a.text.contains("for the first time during each")
                    || a.text.contains(" first ") && a.text.contains(" each turn"),
                second_draw: a.text.contains("second card") || a.text.contains("second spell"),
                from_graveyard: graveyard_ability(&a.text)
                    && !matches!(w, When::Dies | When::Spell | When::Static),
                pay: pay.clone(),
                gate: gate_of(&a.text),
                memo: Default::default(),
                card_restr: crate::restrict::object_restr(&a.text),
            });
            instead.push(a.instead);
        }
    }
    // A reflexive "when you do" without its own counter goal belongs to the counters of the
    // ability before it ("put a plan counter ... when the third is put, sacrifice it. When you
    // do, ..."): take the goal from the card's other text.
    let goal = parsed.abilities.iter().find_map(|a| counter_goal(&a.text));
    for a in out.iter_mut() {
        if a.trig == Trig::Reflexive && a.counter_goal.is_none() {
            a.counter_goal = goal;
        }
    }
    // "Put a +1/+1 counter on target creature. If that creature is another Hero, put two
    // +1/+1 counters on it instead": one ability, the extra counter only for a Hero.
    for i in (1..out.len()).rev() {
        let what = out[i]
            .text
            .split("if that creature is ")
            .nth(1)
            .and_then(|r| r.split(',').next())
            .map(|w| {
                w.trim_start_matches("an ")
                    .trim_start_matches("a ")
                    .to_string()
            });
        let (Some(what), true) = (what, instead[i] && out[i].trig == out[i - 1].trig) else {
            continue;
        };
        let (
            [Effect::PlusCounters { amount: a, .. }],
            [
                Effect::PlusCounters {
                    amount: b, to: bt, ..
                },
            ],
        ) = (&out[i - 1].effects[..], &out[i].effects[..])
        else {
            continue;
        };
        let extra = Effect::PlusCounters {
            amount: abilities::Amount::fixed(b.n - a.n),
            to: *bt,
        };
        let alt = out.remove(i);
        instead.remove(i);
        let base = &mut out[i - 1];
        base.effects.push(extra);
        base.cond = Cond::Always;
        base.gate = Some(Gate {
            from: 1,
            to: 2,
            types: 0,
            subtype: None,
            top: false,
            cond: Some(Cond::TargetIs(what)),
        });
        let _ = alt;
    }
    // Alternatives the card reader split in two: only one of them happens.
    for i in 1..out.len() {
        if out[i].trig != out[i - 1].trig {
            continue;
        }
        if out[i].text.contains("if not, ") {
            // "X if <c>. Otherwise, Y": Y when the condition fails.
            out[i].cond = Cond::Not(Box::new(out[i - 1].cond.clone()));
        } else if (instead[i] || out[i].text.replace("instead of", "").contains("instead"))
            && out[i].cond != Cond::Always
        {
            // "X. If <c>, Y instead": X only when the condition fails.
            out[i - 1].cond = Cond::Not(Box::new(out[i].cond.clone()));
        }
        // "Create a token that's a copy of target creature. If this spell was kicked, create
        // five of those tokens instead": "those tokens" are the copies the first part makes.
        if instead[i] && out[i].text.contains("of those tokens") {
            let base = out[i - 1].text.clone();
            let alt = out[i].text.clone();
            out[i].text = format!("{} {}", base, alt).into();
            // (One effect that makes them all, so that they enter together, CR 603.6a.)
            if let [Effect::ItemTokens { kind, amount }, rest @ ..] = out[i].effects.as_slice() {
                if kind == "copy" && !amount.x && rest.iter().all(|e| *e == out[i].effects[0]) {
                    let mut amount = amount.clone();
                    amount.n *= 1 + rest.len() as i32;
                    out[i].effects = vec![Effect::ItemTokens { kind: kind.clone(), amount }];
                }
            }
        }
    }
    // "Whenever you attack while creatures you control have total power 8 or greater, ...".
    for a in out.iter_mut() {
        let Some(rest) = a.text.strip_prefix("whenever you attack while ") else { continue };
        let when = rest.split(',').next().unwrap_or(rest);
        if when.starts_with("creatures you control have total power ") {
            a.cond = cond_from(when);
        }
    }
    // "II — This Saga gains 'Landfall — Whenever a land you control enters, create a 1/1
    // Elf'", "{1}{R}: If ~ is a Scout, it becomes a Human Faerie Detective and gains
    // 'Whenever ~ deals combat damage to a player, ...'": the granted trigger is the card's
    // own from then on (from that chapter / while it's that type), not an effect now.
    let mut granted = Vec::new();
    for a in out.iter_mut() {
        let Some((head, rest)) = a.text.split_once("gains \"") else {
            continue;
        };
        let inner = rest.rsplit_once('"').map_or(rest, |x| x.0);
        let body = inner.split(" — ").last().unwrap_or(inner);
        // (Nog as an Officer: two abilities that are simply there from then on.)
        let stays = inner.split("\" and \"").all(|s| s.starts_with("you may play "));
        if !(stays || body.starts_with("when") || body.starts_with("at the beginning")) {
            continue;
        }
        let from = match a.trig {
            Trig::Chapter(n) if head.contains("~ ") => Cond::OtherCountersAtLeast(n as i16),
            _ => match head.split("becomes a ").nth(1) {
                Some(kind) if head.contains("if ~ is a ") => {
                    let kind = kind.split(" and").next().unwrap_or(kind);
                    // (A marker the permanent keeps once it has become that type: the
                    // ability has no duration and stays when its types change again -
                    // Kellan the Rogue keeps what Kellan the Detective gained.)
                    match kind.split_whitespace().filter(|w| !w.contains('/')).last() {
                        Some(w) => Cond::SourceSubtype(format!("gained:{}", w)),
                        None => continue,
                    }
                }
                _ => continue,
            },
        };
        let card = Card {
            name: "\u{1}".into(),
            type_line: "Creature".into(),
            oracle_text: inner.replace("\" and \"", "\n"),
            ..Default::default()
        };
        for mut g in compile_abilities(&abilities::parse(&card)) {
            g.cond = from.clone();
            if stays {
                g.effects = vec![Effect::Rule(super::special::STATIC_LABEL.into())];
            }
            granted.push(g);
        }
        a.effects = vec![Effect::Rule("grants an ability".into())];
    }
    out.extend(granted);
    // "Then if you control four or more Treasures, sacrifice ~. If you do, create a Dragon":
    // the condition is the payment's, not the whole ability's ("create a Treasure" always
    // happens).
    for a in out.iter_mut() {
        if a.pay
            .as_ref()
            .is_some_and(|p| p.cond.as_ref() == Some(&a.cond) && p.skip_from > 0)
        {
            a.cond = Cond::Always;
        }
    }
    // "... ~ gets +1/+1 and has menace. ~ gets an additional +5/+5 as long as your life total
    // is at least 10 greater than your starting life total" (Elenda): the second sentence is
    // a static of its own, with its own condition.
    let mut more = Vec::new();
    for a in out.iter().filter(|a| a.trig == Trig::Static) {
        let Some(rest) = a.text.split(". ~ gets an additional +").nth(1) else {
            continue;
        };
        let Some((pt, cond_text)) = rest.split_once(" as long as ") else {
            continue;
        };
        let Some((p, t)) = pt.split_once("/+") else {
            continue;
        };
        let (Ok(p), Ok(t)) = (p.parse::<i32>(), t.parse::<i32>()) else {
            continue;
        };
        let Some(to) = a.effects.iter().find_map(|e| match e {
            Effect::Pump {
                to,
                until_eot: false,
                ..
            } if !to.mass => Some(*to),
            _ => None,
        }) else {
            continue;
        };
        let text = format!("~ gets an additional +{}", rest);
        more.push(SimAbility {
            cond: cond_of(&format!("as long as {}", cond_text), true),
            effects: vec![Effect::Pump {
                power: p,
                toughness: t,
                to,
                until_eot: false,
            }],
            text: text.into(),
            ..a.clone()
        });
    }
    out.extend(more);
    for a in out.iter_mut().filter(|a| a.modal) {
        a.mode_views = (0..a.mode_groups().len()).map(|m| a.mode_view(m)).collect();
        // ("You may pay {1} up to three times. When you do, choose up to that many" -
        // Hawkeye's Trick Arrows: paid, and so chosen, as it resolves.)
        a.modes_announce = super::ai::paid_modes(a).is_none()
            && !a.optional
            && (matches!(a.trig, Trig::Spell) || announces_on_stack(&a.trig))
            && a.mode_views.iter().all(|v| mode_slots(v).is_some());
    }
    out
}

/// The cost after a keyword ("flashback {2}{b}{b}", "kicker—{1}{w}").
fn keyword_cost(words: &[String], key: &str) -> Option<Mana> {
    let k = words.iter().find(|w| w.starts_with(key))?;
    let rest = k[key.len()..].trim_start_matches(['—', ' ']);
    let cost = rest.split(',').next().unwrap_or(rest);
    Some(Mana::parse(cost))
}

/// Keyword bits in a list of keyword words.
pub fn keyword_bits(words: &[String]) -> u32 {
    let mut bits = 0;
    for w in words {
        // "Hexproof from black" is only against black (`SimCard::hexproof_from`).
        if w.starts_with("hexproof from") {
            continue;
        }
        for (k, bit) in KEYWORDS {
            // "k" or "k ..." (no allocation: this runs on every board recalculation).
            let prefixed = w.len() > k.len() && w.starts_with(k) && w.as_bytes()[k.len()] == b' ';
            if w == k || prefixed && k != "flash" {
                bits |= bit;
            }
        }
        if w.starts_with("ward") || w.starts_with("hexproof") {
            bits |= HEXPROOF * u32::from(w.starts_with("hexproof"));
        }
    }
    bits
}

/// The colour bit of one colour word ("red" -> 1 << 3), 0 for other words.
pub fn color_word(w: &str) -> u8 {
    match w {
        "white" => 1,
        "blue" => 1 << 1,
        "black" => 1 << 2,
        "red" => 1 << 3,
        "green" => 1 << 4,
        _ => 0,
    }
}

fn color_bits(text: &str) -> u8 {
    let mut m = 0;
    for (i, c) in ["white", "blue", "black", "red", "green"]
        .iter()
        .enumerate()
    {
        if text.contains(c) {
            m |= 1 << i;
        }
    }
    if text.contains("everything") || text.contains("all colors") {
        m = 0b11111;
    }
    m
}

/// "This land enters tapped unless you control a planeswalker": what keeps it untapped.
fn enters_tapped_unless(text: &str) -> Option<Cond> {
    let i = text.find("enters tapped unless you control ")?;
    let what = &text[i + "enters tapped unless you control ".len()..];
    Some(if what.starts_with("two or more other lands") {
        // Counted with itself already on the battlefield.
        Cond::ControlLands(3)
    } else if what.starts_with("a planeswalker") {
        Cond::HasPlaneswalker
    } else {
        let w = what
            .trim_start_matches("an ")
            .trim_start_matches("a ")
            .split([' ', '.', ','])
            .next()
            .unwrap_or("");
        Cond::Control(w.to_string(), false)
    })
}

/// How many counters a permanent enters with.
#[derive(Debug, Clone, PartialEq)]
pub enum EntersCounters {
    Fixed(u8),
    /// The X paid for it.
    X,
    /// "Where X is the greatest power among other creatures you control" (Zegana).
    GreatestOtherPower,
    /// "A fellowship counter on it for each creature you control of the chosen type".
    Count(String),
}

/// "~ enters with four +1/+1 counters on it", "enters with X +1/+1 counters", "enters with
/// a shield counter", "if it was kicked, it enters with two +1/+1 counters": (counter kind,
/// how many, condition).
fn enters_counters(text: &str) -> Vec<(String, EntersCounters, Cond)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        let Some(i) = l.find("enters with ") else {
            continue;
        };
        // Only the card itself ("~ enters", "this creature enters", "it enters").
        let head = &l[..i];
        if !(head.ends_with("~ ") || head.ends_with("it ")) || head.contains("each other") {
            continue;
        }
        let rest = &l[i + "enters with ".len()..];
        let mut words = rest.split_whitespace();
        let n = words.next().unwrap_or("");
        let kind = words
            .next()
            .unwrap_or("")
            .trim_start_matches("additional")
            .to_string();
        let kind = if kind.is_empty() {
            words.next().unwrap_or("").to_string()
        } else {
            kind
        };
        if !rest.contains(" counter") {
            continue;
        }
        let amount = if let Some(what) = rest.split("for each ").nth(1) {
            EntersCounters::Count(what.trim_end_matches('.').to_string())
        } else if n == "x" {
            if rest.contains("greatest power among other creatures") {
                EntersCounters::GreatestOtherPower
            } else {
                EntersCounters::X
            }
        } else {
            match number_word(n) {
                Some(k) => EntersCounters::Fixed(k),
                None => continue,
            }
        };
        let cond = cond_of(
            l,
            l.contains(" if ") || l.starts_with("if ") || l.contains("raid"),
        );
        out.push((kind, amount, cond));
    }
    out
}

/// Back face: "// Back face: Name {cost}\nType line\n..." in the rules text.
fn back_face(card: &Card, parsed: &abilities::Parsed) -> Option<BackFace> {
    let back = parsed.back.as_ref()?;
    let raw = card.oracle_text.split("// Back face:").nth(1)?;
    let mut lines = raw.lines();
    let head = lines.next().unwrap_or("");
    let type_line = lines.next().unwrap_or("");
    let cost = Mana::parse(head);
    let name = head.split(" {").next().unwrap_or(head).trim().to_string();
    let types = types_of(type_line);
    // "Legendary Creature — Gamma Berserker Hero 8/8".
    let (type_words, pt) = match type_line.trim().rsplit_once(' ') {
        Some((rest, pt)) if pt.contains('/') => (rest, Some(pt)),
        _ => (type_line.trim(), None),
    };
    let (power, toughness) = pt
        .and_then(|pt| pt.split_once('/'))
        .map(|(p, t)| (p.parse().unwrap_or(0), t.parse().unwrap_or(0)))
        .unwrap_or((0, 0));
    let subtypes = type_words
        .split(" — ")
        .nth(1)
        .map(|s| s.split_whitespace().map(|w| w.to_lowercase()).collect())
        .unwrap_or_default();
    let back_text = {
        let mut bc = card.clone();
        bc.name = name.clone();
        crate::abilities::self_refs(&crate::card::strip_reminder(raw), &bc)
    };
    let kind = if type_line.contains("Adventure") {
        BackKind::Adventure
    } else if only_from_graveyard(raw) {
        BackKind::Grave
    } else if card_text_transforms(&card.text_lower(), &card.name) && types & T_CREATURE != 0 {
        BackKind::Transform
    } else if parsed
        .abilities
        .iter()
        .any(|a| a.effects.contains(&Effect::Prepared))
        || card.text_lower().contains("prepare")
    {
        BackKind::Prepare
    } else {
        BackKind::Other
    };
    let abilities = compile_abilities(back);
    Some(BackFace {
        kind,
        name,
        cost,
        types,
        subtypes,
        power,
        toughness,
        kw: keyword_bits(&back.keywords) | text_kw(&back_text),
        rules: rules_of(&back_text),
        extra_cost: extra_cost_of(&abilities),
        spell_targets: spell_targets(&abilities, types, false),
        abilities,
    })
}

/// "(Cast only from your graveyard. Then exile it.)" on a back face (vengeance).
fn only_from_graveyard(raw: &str) -> bool {
    raw.contains("Cast only from your graveyard")
}

/// "{2}{R}{R}{G}{G}: Transform Bruce Banner": the front face turns into its back.
fn card_text_transforms(text: &str, name: &str) -> bool {
    let front = text.split("// back face:").next().unwrap_or(text);
    let name = name.to_lowercase();
    // ("You may transform Magik", of Magik, Illyana Rasputin.)
    let short = name.split(", ").next().unwrap_or(&name);
    front.contains(&format!("transform {name}"))
        || front.contains("transform ~")
        || front.contains(&format!("you may transform {short}"))
}

/// Keyword-like abilities written as sentences ("Prevent all damage that would be dealt to
/// ~").
fn text_kw(text: &str) -> u32 {
    let mut kw = 0;
    if text.contains("prevent all damage that would be dealt to ~") {
        kw |= NO_DAMAGE;
    }
    if text.contains("prevent all combat damage that would be dealt to and dealt by ~") {
        kw |= NO_COMBAT_DAMAGE_TO | NO_COMBAT_DAMAGE_BY;
    } else if text.contains("prevent all combat damage that would be dealt to ~") {
        kw |= NO_COMBAT_DAMAGE_TO;
    } else if text.contains("prevent all combat damage that would be dealt by ~") {
        kw |= NO_COMBAT_DAMAGE_BY;
    }
    kw
}

/// The abilities of the emblems loyalty abilities give ("[-10]: You get an emblem with
/// "Creatures you control get +2/+2."").
/// The creature token a card creates, when it has abilities in quotes or is legendary
/// ("create a 1/1 black Rat creature token with \"This creature can't block.\"", "create
/// Zabu, a legendary 2/2 green Cat creature token with \"Landfall — ...\""), compiled as a
/// card of its own (its name, types, keywords and abilities).
fn token_card(card: &Card) -> Option<SimCard> {
    let text = crate::card::strip_reminder(&card.oracle_text);
    let text = text.split("// Back face:").next().unwrap_or("");
    for line in text.lines() {
        // ("Create ...", or "target opponent creates The Void, a legendary ...".)
        let Some(c) = line
            .find("reate ")
            .map(|c| c + 6)
            .or_else(|| line.find("reates ").map(|c| c + 7))
        else {
            continue;
        };
        let rest = &line[c..];
        let Some(t) = rest.find(" token") else {
            continue;
        };
        let head = &rest[..t];
        if !head.contains("creature") {
            continue;
        }
        // "Zabu, a legendary 2/2 green Cat creature".
        let name = head
            .split_once(", a legendary ")
            .map(|(n, _)| n.trim().to_string())
            .filter(|n| !n.is_empty() && n.split(' ').count() <= 4);
        // The quoted abilities after "token(s) with".
        let quoted: Vec<&str> = rest[t..]
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|q| !q.trim().is_empty())
            .collect();
        if quoted.is_empty() && name.is_none() {
            continue;
        }
        // Its creature types: the capitalised words after the name ("Cat", "Rat").
        let after_name = head.split_once(", a legendary ").map_or(head, |(_, r)| r);
        let subtypes: String = after_name
            .split_whitespace()
            .filter(|w| w.chars().next().is_some_and(|c| c.is_uppercase()))
            .collect::<Vec<_>>()
            .join(" ");
        // "This token" / "this creature" is the token itself ("~" once read).
        let own = name.clone().unwrap_or_else(|| "Qqtoken".into());
        let text = quoted
            .join("\n")
            .replace("This token", &own)
            .replace("this token", &own)
            .replace("This creature", &own)
            .replace("this creature", &own);
        let fake = Card {
            name: own,
            type_line: format!(
                "{}Token Creature — {}",
                if name.is_some() { "Legendary " } else { "" },
                subtypes
            ),
            oracle_text: text,
            ..Default::default()
        };
        return Some(compile(&fake));
    }
    None
}

fn emblems_of(card: &Card, quoted: &[(u16, String)]) -> Vec<(u16, SimAbility)> {
    let mut out = Vec::new();
    for (k, text) in quoted {
        let fake = Card {
            name: card.name.clone(),
            type_line: "Emblem".into(),
            oracle_text: format!("{}.", text),
            ..Default::default()
        };
        let parsed = abilities::parse(&fake);
        for a in compile_abilities(&parsed) {
            out.push((*k, a));
        }
    }
    out
}

/// "Hexproof from black", "hexproof from instants": colour bits 0-4, instants bit 5.
fn hexproof_from(words: &[String]) -> u8 {
    let mut m = 0;
    for w in words {
        if let Some(rest) = w.strip_prefix("hexproof from ") {
            m |= color_bits(rest);
            if rest.contains("instant") {
                m |= 1 << 5;
            }
        }
    }
    m
}

/// "This spell costs {3} less to cast if it targets a tapped creature", "costs {1} less to
/// cast for each instant and sorcery card in your graveyard", "affinity for Elves".
fn self_reduce_of(own_text: &str, kw_words: &[String]) -> Vec<SelfReduce> {
    let mut out = Vec::new();
    for line in own_text.lines() {
        let l = line.trim();
        let l = ["strange new worlds — ", "fathomless descent — "].iter().find_map(|w| l.strip_prefix(w)).unwrap_or(l);
        let Some(rest) = l
            .strip_prefix("this spell costs {")
            .or_else(|| l.strip_prefix("~ costs {"))
        else {
            continue;
        };
        let Some((n, rest)) = rest.split_once("} less to cast") else {
            continue;
        };
        let rest = rest.trim().trim_end_matches('.');
        // (Salinae, the Ocean Mother.)
        if (n, rest) == ("x", ", where x is your devotion to blue") {
            out.push(SelfReduce::Each(1, "devotion to blue".into()));
        }
        // "{X} less to cast, where X is the number of differently named lands you control".
        if let ("x", Some(phrase)) = (n, rest.strip_prefix(", where x is the number of ")) {
            out.push(SelfReduce::Each(1, phrase.to_string()));
        }
        let Ok(n) = n.parse::<u8>() else { continue };
        if let Some(phrase) = rest.strip_prefix("for each ") {
            out.push(SelfReduce::Each(n, phrase.to_string()));
        } else if let Some(clause) = rest.strip_prefix("if ") {
            let cond = match clause {
                c if c.contains("targets a tapped creature") => Cond::TappedCreatureToTarget,
                c if c.contains("targets an attacking") => {
                    Cond::AttackingCreatureToTarget(c.contains("nontoken"))
                }
                c if c.contains("gained") && c.contains("life this turn") => {
                    Cond::GainedLifeAtLeast(number_before(c, " or more life").unwrap_or(1) as i32)
                }
                c if c.contains("cast a noncreature spell this turn") => {
                    Cond::CastNoncreatureThisTurn
                }
                c if c.contains("legendary creature") => {
                    Cond::Control("legendary creature".into(), false)
                }
                c => cond_from(&format!("if {}", c)),
            };
            if !matches!(cond, Cond::Chance(_)) {
                out.push(SelfReduce::If(n, cond));
            }
        }
    }
    // "Affinity for Elves": {1} less for each Elf you control.
    for k in kw_words {
        if let Some(what) = k.strip_prefix("affinity for ") {
            let w = what.trim();
            let one = if let Some(s) = w.strip_suffix("ves") {
                format!("{}f", s)
            } else {
                w.strip_suffix('s').unwrap_or(w).to_string()
            };
            out.push(SelfReduce::Each(1, format!("{} you control", one)));
        }
    }
    out
}

/// Auras and Equipment that make their permanent something else.
fn attached_sets_of(own_text: &str) -> Option<AttachedSets> {
    let l = own_text.lines().map(str::trim).find(|l| {
        (l.starts_with("enchanted ") || l.starts_with("equipped "))
            && l.contains("base power and toughness ")
    })?;
    let pt = l.split("base power and toughness ").nth(1)?;
    let pt = pt.split([' ', '.']).next()?;
    let (p, t) = pt.split_once('/')?;
    Some(AttachedSets {
        power: p.parse().ok()?,
        toughness: t.parse().ok()?,
        blank: l.contains("loses all abilities"),
        creature: l.contains(" creature"),
        retype: retype_of(l).map(|x| x.0),
    })
}

/// "Enchanted creature ... is a green and white Citizen creature with base power and
/// toughness 1/1" (Witness Protection, Eaten by Piranhas): its new colours and creature
/// type. None for "... in addition to its other types".
pub fn retype_of(line: &str) -> Option<(u8, String)> {
    if line.contains("in addition to its other types") {
        return None;
    }
    let what = line.split(" is a ").nth(1)?.split(" creature").next()?;
    let mut colors = 0u8;
    let mut sub = None;
    for w in what.split_whitespace() {
        match w {
            "white" => colors |= 1,
            "blue" => colors |= 2,
            "black" => colors |= 4,
            "red" => colors |= 8,
            "green" => colors |= 16,
            "and" | "colorless" => {}
            other => sub = Some(other.to_string()),
        }
    }
    Some((colors, sub?))
}

/// "Enchanted permanent is a Construct creature with base power and toughness 5/5 in
/// addition to its other types" (Puppet Crafting): the creature type it adds.
pub fn added_subtype_of(line: &str) -> Option<String> {
    if !line.contains("in addition to its other types") {
        return None;
    }
    let what = line.split(" is a").nth(1)?.split(" creature").next()?;
    what.split_whitespace()
        .filter(|w| {
            !matches!(
                *w,
                "n" | "white" | "blue" | "black" | "red" | "green" | "and" | "colorless"
                    | "artifact" | "enchantment" | "legendary"
            )
        })
        .last()
        .map(str::to_string)
}

/// Reads a card for the simulator.
pub fn compile(card: &Card) -> SimCard {
    let parsed = card.parsed();
    let text = card.text_lower().to_string();
    let front_text = text
        .split("// back face:")
        .next()
        .unwrap_or(&text)
        .to_string();
    let types = types_of(&card.type_line);
    let cost = Mana::parse(&card.mana_cost);
    // The front face's rules text, reminders dropped and the card's name as "~".
    let own_text = crate::abilities::self_refs(
        crate::card::strip_reminder(&card.oracle_text)
            .split("// Back face:")
            .next()
            .unwrap_or(""),
        card,
    );
    let mut colors = 0u8;
    for (i, &p) in cost.pips.iter().enumerate() {
        if p > 0 {
            colors |= 1 << i;
        }
    }
    // A hybrid symbol is both its colours ({R/W}: red and white - CR 202.2d).
    for &h in &cost.hybrid {
        colors |= h;
    }
    let kw_words = &parsed.keywords;
    let mut kw = keyword_bits(kw_words) | text_kw(&own_text);
    // A line of its own: "This creature can't block." (`own_text` has the card as "~"; a
    // condition or "this turn" makes it something else).
    let own_line = |s: &str| own_text.lines().any(|l| l.trim() == s);
    // Abilities in quotes belong to tokens it makes ("create two 1/1 Rat tokens with 'This
    // creature can't block'": Redcap Gutter-Dweller), not to the card.
    let unquoted: String = front_text
        .split('"')
        .step_by(2)
        .collect::<Vec<_>>()
        .join(" ");
    if own_line("~ can't be blocked.")
        || unquoted.contains("~ can't be blocked")
        || unquoted.contains("can't be blocked.") && unquoted.starts_with("~")
    {
        kw |= UNBLOCKABLE;
    }
    if own_line("~ can't block.")
        || unquoted.contains("~ can't block")
        || unquoted.contains("can't block.") && !unquoted.contains("target")
    {
        kw |= CANT_BLOCK;
    }
    // The first number after the keyword ("equip—{2}, pay 2 life" is 2, not 22).
    let kw_num = |key: &str| {
        kw_words.iter().find(|k| k.starts_with(key)).map(|k| {
            let digits: String = k
                .chars()
                .skip_while(|c| !c.is_ascii_digit())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            digits.parse::<u8>().unwrap_or(2)
        })
    };
    let protection = kw_words
        .iter()
        .filter(|k| k.starts_with("protection"))
        .fold(0, |m, k| {
            // "Protection from everything" (Progenitus): every colour and `PROT_ALL`.
            m | color_bits(k)
                | if k.contains("from everything") {
                    0b11111 | PROT_ALL
                } else {
                    0
                }
        });
    let station: Vec<i16> =
        own_text.lines().filter_map(|l| l.split_once("+ | ")?.0.parse().ok()).collect();
    let mut abilities = compile_abilities(parsed);
    // 'Equipped creature gets +1/+0 and has flying and "Whenever this creature attacks, you
    // gain 1 life."' (Medic's Kitesail, Hunter's Axe): the quoted trigger is played as the
    // Equipment's own "whenever equipped creature attacks, ...".
    if types & (T_EQUIPMENT | T_AURA) != 0 {
        for line in crate::card::strip_reminder(&card.oracle_text)
            .split("// Back face:")
            .next()
            .unwrap_or("")
            .lines()
        {
            let l = line.trim().to_lowercase();
            let who = if l.starts_with("equipped creature") {
                "equipped creature"
            } else if l.starts_with("enchanted creature") {
                "enchanted creature"
            } else {
                continue;
            };
            for quoted in l.split('"').skip(1).step_by(2) {
                let q = quoted.trim();
                // '"{1}, {T}, Tap Fishing Pole: Put a bait counter on Fishing Pole."': the
                // Equipment's own ability, its tap and the creature's {T} both paid.
                if who == "equipped creature" && q.contains("{t}, tap ") && q.contains(": ") {
                    let name = card.name.to_lowercase();
                    let (cost, effect) = q.split_once(": ").unwrap();
                    let cost = cost.replace(&format!(", tap {}", name), "");
                    if !cost.contains(" tap ") {
                        let granted = Card {
                            name: card.name.clone(),
                            type_line: card.type_line.clone(),
                            oracle_text: format!("{}: {}", cost, effect),
                            ..Default::default()
                        };
                        let mut extra = compile_abilities(&abilities::parse(&granted));
                        for a in extra.iter_mut() {
                            if let Trig::Activated { extra: e, .. } = &mut a.trig {
                                e.tap_host = true;
                            }
                        }
                        abilities.extend(extra);
                    }
                    continue;
                }
                let known = [
                    "whenever this creature attacks,",
                    "whenever this creature deals combat damage to a player,",
                ]
                .iter()
                .any(|h| q.starts_with(h));
                if !known {
                    continue;
                }
                let granted = Card {
                    name: "\u{1}".into(),
                    type_line: card.type_line.clone(),
                    oracle_text: q.replace("this creature", who),
                    ..Default::default()
                };
                abilities.extend(compile_abilities(&abilities::parse(&granted)));
            }
        }
    }
    // 'Planeswalkers you control have "[-4]: Create a 4/4 green Beast creature token with
    // trample."' (Way of the Wildspeaker and the other Ways, Kiora of Salt and Sand, Sanctum
    // Lurker): the quoted loyalty ability is compiled onto this card; one of its
    // controller's planeswalkers pays the loyalty (`Game::loyalty_host`).
    if types & T_PLANESWALKER == 0 {
        for line in crate::card::strip_reminder(&card.oracle_text)
            .split("// Back face:")
            .next()
            .unwrap_or("")
            .lines()
        {
            let l = line.trim();
            if !l
                .to_lowercase()
                .starts_with("planeswalkers you control have \"[")
            {
                continue;
            }
            let Some(q) = l.split('"').nth(1) else {
                continue;
            };
            let granted = Card {
                name: "\u{1}".into(),
                type_line: "Planeswalker".into(),
                oracle_text: q.replace("This planeswalker", "\u{1}"),
                ..Default::default()
            };
            abilities.extend(
                compile_abilities(&abilities::parse(&granted))
                    .into_iter()
                    .filter(|a| matches!(a.trig, Trig::Loyalty(_))),
            );
        }
    }
    // "Each creature you control that you've put one or more +1/+1 counters on this turn has
    // hexproof" (Kid Loki): "this turn" belongs to the counters (`recalc` checks them), and a
    // counter that is gone since still counts.
    for a in abilities.iter_mut().filter(|a| {
        a.trig == Trig::Static
            && a.text.contains("that you've put one or more +1/+1 counters on this turn")
    }) {
        for e in a.effects.iter_mut() {
            if let Effect::Grant { until_eot, to, .. } = e {
                *until_eot = false;
                to.restr = Default::default();
                to.restricted = false;
            }
        }
    }
    // "Enchanted creature loses all abilities and is a 1/1 Skeleton", "... loses all
    // abilities and doesn't untap": it can still attack and block (`AttachedSets`,
    // `attached_blank`, `attached_no_untap`), it isn't locked.
    for a in abilities.iter_mut().filter(|a| {
        a.trig == Trig::Static
            && (a.text.starts_with("enchanted") || a.text.starts_with("equipped"))
            && (a.text.contains("base power and toughness")
                || (a.text.contains("loses all abilities")
                    || a.text.contains("doesn't untap")
                    || a.text.contains("can't become untapped"))
                    && !a.text.contains("can't attack")
                    && !a.text.contains("can't block"))
    }) {
        a.effects.retain(|e| !matches!(e, Effect::Lock { .. }));
    }
    // "{T}: Add {R}. If that mana is spent on a Dragon creature spell, it gains haste until
    // end of turn" (Carnelian Orb of Dragonkind): the spell's creature gets the haste as it
    // is cast (`Game::cast`), not the Orb.
    for a in abilities.iter_mut().filter(|a| {
        a.text.contains("if that mana is spent on a ") && a.text.contains("spell, it gains")
    }) {
        a.effects.retain(|e| !matches!(e, Effect::Grant { .. }));
    }
    // "{T}, Sacrifice ~: Put your commander into your hand from the command zone" (Command
    // Beacon): the parser reads no effect there.
    for a in abilities.iter_mut().filter(|a| {
        a.effects.is_empty()
            && a.text
                .contains("put your commander into your hand from the command zone")
    }) {
        a.effects.push(Effect::Rule("commander to hand".into()));
    }
    // "As long as you've put one or more +1/+1 counters on ~ this turn, he has flying"
    // (Beast), "as long as an opponent was dealt noncombat damage this turn, ~ has flying and
    // haste" (Whiplash Wordsmith): "this turn" belongs to the condition - the keywords last
    // while it holds, they aren't a one-off until end of turn.
    for a in abilities.iter_mut().filter(|a| {
        a.trig == Trig::Static && a.cond != Cond::Always && a.text.starts_with("as long as ")
    }) {
        for e in a.effects.iter_mut() {
            if let Effect::Grant { until_eot, .. } | Effect::Pump { until_eot, .. } = e {
                *until_eot = false;
            }
        }
    }
    // A line about what it's attached to ("enchanted creature loses all abilities").
    let attached_line = |s: &str| {
        own_text.lines().map(str::trim).any(|l| {
            (l.starts_with("enchanted creature") || l.starts_with("equipped creature"))
                && l.contains(s)
        })
    };
    // The front face's mana (a back face's "{T}: Add {R} or {G}" token isn't this card's).
    let front_card = Card {
        oracle_text: card
            .oracle_text
            .split("// Back face:")
            .next()
            .unwrap_or("")
            .to_string(),
        ..card.clone()
    };
    // (Not one that sacrifices something else each time - "{T}, Sacrifice another Goblin:
    // Add {B}{R}", Bolg's Company - which is no free source of mana.)
    let mana_ability = abilities.iter().any(|a| {
        matches!(
            a.trig,
            Trig::Activated {
                tap: true,
                mana: 0,
                sac_self: false,
                sac_other: false,
                extra: ActCost { exile_self: false, .. },
                ..
            }
        ) && a.effects.iter().any(|e| matches!(e, Effect::AddMana(_)))
    });
    let mut produces = if types & T_LAND != 0 || mana_ability {
        front_card.produces().0
    } else {
        0
    };
    // (A land whose only mana is a plain "{T}: Add {C}" makes no colour, whatever its own is.)
    let plain_colorless = {
        let m = mana_lines(&own_text);
        m.free == COLORLESS && !m.costed && m.cond == 0 && !m.identity && !m.opp_lands
    };
    if (types & T_LAND != 0 || mana_ability) && produces == 0 && !plain_colorless {
        // "A colour among..." sources: count as the card's colours.
        produces = if card.identity().0 != 0 && types & T_LAND != 0 {
            card.identity().0 & 0b11111
        } else {
            0
        };
    }
    // Sources of {C} (Thanos's power-up and other {C} costs need one). A land with no mana
    // ability at all (Evolving Wilds, Hobbit Hole) makes no mana.
    let land_mana = types & T_LAND != 0
        && (front_card.produces().0 != 0
            || front_card.makes_colorless()
            || front_text.contains("add ")
            || types & T_BASIC != 0);
    if (land_mana || mana_ability) && (front_card.makes_colorless() || produces == 0) {
        produces |= COLORLESS;
    }
    if types & T_LAND != 0 && !land_mana && !mana_ability {
        produces = 0;
    }
    // "Add one mana of the chosen color" (Uncharted Haven, Heraldic Banner): whichever colour
    // the deck needs.
    if (land_mana || mana_ability)
        && (front_text.contains("mana of the chosen color")
            || front_text.contains("choose a color. add one mana of that color"))
    {
        produces = 0b11111;
    }
    // A mana ability that costs more than {T} ("{1}, {T}: Add one mana of any color" - a
    // filter, Baxter Building's "{4}, {T}: Add four mana") or works only sometimes
    // ("activate only if this land entered this turn or if you control a basic land") isn't
    // a free source of its colours (CR 605, 106.1): only the plain "{T}: Add ..." lines are.
    let lines = mana_lines(&own_text);
    if (land_mana || mana_ability) && (lines.costed || lines.cond != 0) && lines.free != 0 {
        produces = lines.free;
    }
    let mana_amount = abilities
        .iter()
        .filter(|a| {
            matches!(
                a.trig,
                Trig::Activated {
                    tap: true,
                    mana: 0,
                    ..
                }
            )
        })
        .flat_map(|a| a.effects.iter())
        .find_map(|e| match e {
            Effect::AddMana(n) => Some(n.n.clamp(1, 4) as u8),
            _ => None,
        })
        .unwrap_or(1);
    // "Add {G} for each Elf you control", "add X mana, where X is ~'s power": counted when
    // it's tapped.
    let mana_count = abilities
        .iter()
        .filter(|a| {
            matches!(
                a.trig,
                Trig::Activated {
                    tap: true,
                    mana: 0,
                    ..
                }
            )
        })
        .filter(|a| {
            a.effects
                .iter()
                .any(|e| matches!(e, Effect::AddMana(n) if n.x))
        })
        .find_map(|a| {
            a.text
                .split("for each ")
                .nth(1)
                .or_else(|| a.text.split("where x is ").nth(1))
                .map(|r| r.trim_end_matches('.').to_string())
        });
    let harmful_aura = types & T_AURA != 0
        && abilities.iter().any(|a| {
            // ("Enchanted permanent is a colorless land ... and loses all other card types
            // and abilities": Imprisoned in the Moon.)
            (a.text.starts_with("enchanted creature") || a.text.starts_with("enchanted permanent"))
                && (a.text.contains("can't attack")
                    || a.text.contains("loses all other card types")
                    || a.text.contains("can't block")
                    || a.text.contains("doesn't untap")
                    || a.text.contains("loses all abilities")
                    || a.text.contains("gets -"))
                // "You control enchanted permanent" (Confiscate): it goes on an opponent's.
                || a.effects
                    .iter()
                    .any(|e| matches!(e, Effect::Rule(r) if r == STEALS_ATTACHED))
        });
    // "Spells you cast cost {N} less" / "noncreature spells your opponents cast cost {1}
    // more": (N, whose spells, more, X = power, the first each turn, filter).
    let spell_cost_change = |a: &SimAbility| -> Option<(u8, bool, bool, Filter)> {
        if a.trig != Trig::Static {
            return None;
        }
        // ("Cost {1} less", "the first creature spell ... costs {2} less".)
        let i = match a.text.find(" cost {") {
            Some(i) => i + 1,
            None => a.text.find(" costs {")? + 2,
        };
        // "Power-up abilities ... cost {3} less to activate", "equip abilities ... cost {2}
        // less" aren't about spells.
        if a.text.contains("activate") || !a.text[..i].contains("spell") {
            return None;
        }
        let more = a.text[i..].contains("} more");
        if !more && !a.text[i..].contains("} less") {
            return None;
        }
        let digits: String = a.text[i + 6..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .collect();
        // "{X} less, where X is ~'s power" (The Scarlet Witch), "equipped creature's power"
        // (Glamdring, Foe-hammer).
        let by_power = digits.is_empty()
            && a.text[i + 6..].starts_with("x}")
            && (a.text.contains("where x is ~'s power")
                || a.text.contains("where x is equipped creature's power"));
        let n: u8 = if by_power { 0 } else { digits.parse().ok()? };
        Some((n, more, by_power, filter_of(&a.text[..i])))
    };
    let cost_change = abilities.iter().find_map(|a| {
        spell_cost_change(a)
            .filter(|c| !c.1 && !a.text.contains("opponent"))
            .map(|c| (c.0, c.2, a.text.contains("the first "), c.3))
    });
    let cost_reduction = cost_change.as_ref().map(|c| (c.0, c.3.clone()));
    let opp_tax = abilities.iter().find_map(|a| {
        spell_cost_change(a)
            .filter(|c| c.1 && a.text.contains("opponents cast"))
            .map(|c| (c.0, c.3))
    });
    // "Creatures can't attack you unless their controller pays {2} for each creature"
    // (Propaganda, Ghostly Prison); "... attack you or planeswalkers you control unless
    // their controller pays {1} for each of those creatures" (Baird, Archangel of Tithes "as
    // long as ~ is untapped"); "{X} ..., where X is the number of enchantments you control"
    // (Sphere of Safety); "{W/P}" (Norn's Annex, played as {1}).
    let tax_line = own_text.lines().find(|l| {
        l.contains("unless their controller pays {")
            && (l.contains("can't attack you unless")
                || l.contains("can't attack you or planeswalkers you control unless")
                || l.contains("can't attack you or a planeswalker you control unless"))
    });
    let attack_tax_how = tax_line.map_or(0, |l| {
        let mut how = 0;
        if l.contains("can't attack you or") {
            how |= TAX_WALKERS;
        }
        if l.contains("pays {x}") && l.contains("x is the number of enchantments you control") {
            how |= TAX_PER_ENCHANTMENT;
        }
        if l.contains("as long as ~ is untapped") {
            how |= TAX_UNTAPPED;
        }
        how
    });
    let attack_tax = tax_line.and_then(|l| {
        let n = if attack_tax_how & TAX_PER_ENCHANTMENT != 0 || l.contains("pays {w/p}") {
            1
        } else {
            number_after(l, "pays {")?
        };
        Some((
            n,
            if l.contains("enduring story") {
                Cond::Storied
            } else {
                Cond::Always
            },
        ))
    });
    let power_up_less = abilities
        .iter()
        .filter(|a| a.trig == Trig::Static && a.text.contains("power-up abilities"))
        .find_map(|a| number_after(&a.text, "cost {"))
        .unwrap_or(0);
    let self_less = if front_text.contains("costs {x} less to cast") {
        if front_text.contains("greatest toughness") {
            Some(SelfLess::GreatestToughness)
        } else if front_text.contains("greatest power") {
            Some(SelfLess::GreatestPower)
        } else if front_text.contains("total power of creatures you control with flying") {
            Some(SelfLess::TotalPowerFlying)
        } else if front_text.contains("total power") {
            Some(SelfLess::TotalPower)
        } else {
            None
        }
    } else {
        None
    };
    let (ward, ward_cost) = ward_of(kw_words);
    let chapters = abilities
        .iter()
        .filter_map(|a| match a.trig {
            Trig::Chapter(n) => Some(n),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    let power = card
        .power
        .as_deref()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let toughness = card
        .toughness
        .as_deref()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    // (Of a planeswalker whose loyalty the card data lacks, about its mana value.)
    let loyalty = if types & T_PLANESWALKER != 0 {
        card.loyalty
            .as_deref()
            .and_then(|v| v.parse().ok())
            .unwrap_or_else(|| card.mana_value().clamp(3, 6) as i16)
    } else {
        0
    };
    let rules = rules_of(&own_text)
        | if opp_tax.is_some() { R_SPELL_TAX } else { 0 }
        | if attack_tax.is_some() {
            R_ATTACK_TAX
        } else {
            0
        };
    let abilities_for_emblems: Vec<(u16, String)> = abilities
        .iter()
        .enumerate()
        .filter(|(_, a)| matches!(a.trig, Trig::Loyalty(_)))
        .filter_map(|(k, a)| {
            let q = a.text.split("you get an emblem with \"").nth(1)?;
            Some((k as u16, q.trim_end_matches(['.', '"']).to_string()))
        })
        .collect();
    let mut sc = SimCard {
        name: card.name.clone(),
        cost,
        mv: card.mana_value().min(255) as u8,
        colors,
        types,
        subtypes: card.subtypes().iter().map(|s| s.to_lowercase()).collect(),
        power,
        toughness,
        loyalty,
        kw,
        ward,
        ward_cost,
        protection,
        toxic: kw_num("toxic").unwrap_or(0),
        produces,
        cond_produces: if land_mana || mana_ability {
            lines.cond
        } else {
            0
        },
        mana_identity: lines.identity,
        mana_opp_lands: lines.opp_lands,
        borrows_gy: front_text
            .split("has all activated abilities of all ")
            .nth(1)
            .and_then(|r| r.split_once(" cards in your graveyard"))
            .map(|(t, _)| t.trim().to_string()),
        token: token_card(card).map(Box::new),
        identity: card.identity().0 & 0b11111,
        mana_amount,
        // A land's "this land enters tapped"; another permanent's own line "~ enters tapped."
        enters_tapped: if types & T_LAND != 0 {
            front_text.contains("enters tapped") && !front_text.contains("unless")
        } else {
            own_line("~ enters tapped.") || own_line("this creature enters tapped.")
        },
        enters_tapped_unless: enters_tapped_unless(&own_text),
        no_untap: own_text.contains("~ doesn't untap during your untap step"),
        behold_untapped: front_text.contains("you may behold a jace. if you don't"),
        // ("Equip {3}. This ability costs {1} less ..." isn't a keyword line.)
        equip: (types & T_EQUIPMENT != 0).then(|| {
            keyword_cost(kw_words, "equip")
                .or_else(|| number_after(&front_text, "equip {").map(|n| Mana::generic(n as u32)))
                .unwrap_or(Mana::generic(2))
        }),
        equip_life: kw_words
            .iter()
            .find(|k| k.starts_with("equip") && k.contains(" life"))
            .and_then(|k| number_after(k, "pay"))
            .unwrap_or(0),
        station_at: station.last().copied().filter(|_| card.power.is_some()).unwrap_or(0),
        station,
        crew: kw_words
            .iter()
            .any(|k| k.starts_with("crew"))
            .then(|| kw_num("crew").unwrap_or(2)),
        cycling: kw_words.iter().find(|k| k.contains("cycling")).map(|k| {
            let digits: String = k.chars().filter(|c| c.is_ascii_digit()).collect();
            let kind = k.split("cycling").next().unwrap_or("").trim();
            let find = if kind.ends_with("land") || kind == "basic land" {
                "land".to_string()
            } else {
                kind.to_string()
            };
            (digits.parse().unwrap_or(2), find)
        }),
        cycling_mana: None,
        flashback: keyword_cost(kw_words, "flashback"),
        flashback_discard: kw_words
            .iter()
            .any(|k| k.starts_with("flashback") && k.contains("discard")),
        kicker: keyword_cost(kw_words, "kicker"),
        kick_extra: kw_words
            .iter()
            .find(|w| w.starts_with("kicker") && w.contains("sacrifice "))
            .map(|w| Box::new(ExtraCost::Sacrifice(types_in(w)))),
        overload: keyword_cost(kw_words, "overload"),
        sneak: keyword_cost(kw_words, "sneak"),
        beam: keyword_cost(kw_words, "beam me up"),
        beam_rule: if front_text.contains("and can't be beamed up") {
            1
        } else if front_text.contains("each card in your graveyard has beam me up") {
            2
        } else {
            0
        },
        teamwork: kw_words
            .iter()
            .any(|k| k.starts_with("teamwork"))
            .then(|| kw_num("teamwork").unwrap_or(3)),
        offspring: kw_words
            .iter()
            .any(|k| k.starts_with("offspring"))
            .then(|| kw_num("offspring").unwrap_or(2)),
        gift: kw_words.iter().any(|k| k.starts_with("gift")) || front_text.contains("gift a"),
        extort: kw_words.iter().any(|k| k == "extort"),
        convoke: kw_words.iter().any(|k| k == "convoke"),
        improvise: kw_words.iter().any(|k| k == "improvise"),
        living_weapon: kw_words.iter().any(|k| k == "living weapon"),
        changeling: kw_words.iter().any(|k| k == "changeling"),
        all_types_static: own_text.contains("is all creature types"),
        static_subtype: abilities
            .iter()
            .filter(|a| a.trig == Trig::Static && a.text.starts_with("as long as "))
            .find_map(|a| {
                let rest = a.text.split(" is a ").nth(1)?;
                let (sub, tail) = rest.split_once(' ')?;
                tail.starts_with("in addition to its other types")
                    .then(|| sub.to_string())
            }),
        shuffles_from_graveyard: own_text.contains("would be put into a graveyard from anywhere")
            && own_text.contains("shuffle it into its owner's library instead"),
        special: super::mbc::needs(&own_text) || abilities.iter().any(|a| {
            matches!(a.cond, Cond::Later(_)) ||
            // (Triggers with a filter of their own: `Game::emit_inner`.)
            ["whenever you attack while ", "whenever a creature you control becomes the target", "whenever a creature you control with a counter on it"]
                .iter()
                .any(|w| a.text.starts_with(w)) ||
            a.effects.iter().any(|e| matches!(e, Effect::Rule(l) if super::special::is(l)))
        }),
        chooses_color: own_text.contains("enters, choose a color"),
        cant_be_countered: own_text.contains("~ can't be countered"),
        harmful_aura,
        chapters,
        storied: kw_words.iter().any(|k| k == "storied"),
        cost_reduction,
        reduction_by_power: cost_change.as_ref().is_some_and(|c| c.1),
        reduction_first: cost_change.as_ref().is_some_and(|c| c.2),
        reduction_not_hand: abilities.iter().any(|a| {
            a.trig == Trig::Static && a.text.contains("from anywhere other than your hand cost {")
        }),
        opp_tax,
        attack_tax,
        attack_tax_how,
        self_less,
        self_reduce: self_reduce_of(&own_text, kw_words),
        rules,
        hexproof_from: hexproof_from(kw_words),
        equip_target_less: if own_text.contains("equip abilities you activate that target ~ cost {")
        {
            number_after(&own_text, "that target ~ cost {").unwrap_or(0)
        } else {
            0
        },
        equip_less_per_counter: own_text
            .contains("less to activate for each +1/+1 counter on the creature it targets"),
        attached_sets: if types & (T_AURA | T_EQUIPMENT) != 0 {
            attached_sets_of(&own_text)
        } else {
            None
        },
        attached_blank: types & (T_AURA | T_EQUIPMENT) != 0
            && (attached_line("loses all abilities")
                // "Enchanted permanent is a colorless land ... and loses all other card
                // types and abilities" (Imprisoned in the Moon).
                || own_text.lines().map(str::trim).any(|l| {
                    l.starts_with("enchanted ")
                        && l.contains("loses all other card types and abilities")
                }))
            && !attached_line("base power and toughness"),
        exiles_instants: own_text.contains(
            "if an instant or sorcery card would be put into a graveyard from anywhere, exile it instead",
        ),
        gy_exile: gy_exile_of(&own_text),
        equipped_triggers_twice: own_text.contains(
            "if a triggered ability of equipped creature triggers, that ability triggers an additional time",
        ),
        combat_lock: own_text.contains(
            "during combat, players can't cast spells or activate abilities that aren't mana abilities",
        ),
        gives_split_second: own_text
            .contains("instant and sorcery spells you control have split second"),
        enchant_land: types & T_AURA != 0 && own_text.lines().any(|l| l.trim() == "enchant land"),
        enchant: if types & T_AURA != 0 {
            enchant_types(&own_text)
        } else {
            0
        },
        enchant_own: types & T_AURA != 0 && enchant_line(&own_text).is_some_and(|l| l.contains("you control")),
        enchant_non_aura: types & T_AURA != 0
            && enchant_line(&own_text).is_some_and(|l| l.contains("non-aura")),
        attached_land_mana: if types & T_AURA != 0
            && own_text.contains("enchanted land has \"{t}: add two mana of any one color.\"")
        {
            2
        } else {
            0
        },
        attached_no_untap: types & (T_AURA | T_EQUIPMENT) != 0
            && (attached_line("doesn't untap during its controller's untap step")
                || attached_line("can't become untapped")),
        power_up_less,
        extra_cost: extra_cost_of(&abilities),
        mana_ability,
        lotus: super::mbc::lotus_of(&abilities),
        makes: super::mbc::makes_of(&own_text.to_lowercase()),
        protected_from: super::mbc::protected_from(&kw_words),
        made: false,
        mana_count,
        counter_mana: counter_mana_of(&abilities),
        abilities,
        back: back_face(card, parsed),
        value: 0.0,
        ev_mask: 0,
        gy_ev_mask: 0,
        has_static: false,
        static_reads: 0,
        static_work: 0,
        scans: 0,
        enters_counters: enters_counters(&own_text),
        cda: cda_of(&own_text),
        spell_targets: 0,
        spend_only: None,
        free_mask: 0,
        cast_cond: None,
        prowess: kw_words.iter().filter(|k| *k == "prowess").count().min(255) as u8,
        equip_for: kw_words.iter().find_map(|k| {
            let rest = k.strip_prefix("equip ")?;
            let i = rest.find(" {")?;
            let what = &rest[..i];
            (!what.is_empty()).then(|| (Mana::parse(&rest[i..]), what.to_string()))
        }),
        emblems: emblems_of(card, &abilities_for_emblems),
        food_abilities: Default::default(),
    };
    // "Equip {3}" next to "Equip Wizard {1}": the plain one is for anyone; with only
    // "Equip worthy {1}" there's no plain one.
    if sc.equip_for.is_some() {
        sc.equip = kw_words
            .iter()
            .find(|k| k.starts_with("equip {") || k.starts_with("equip—"))
            .map(|k| Mana::parse(&k["equip".len()..]));
    }
    sc.cast_cond = sc
        .abilities
        .iter()
        .find_map(|a| a.text.split("you can't cast ~ unless ").nth(1))
        .map(cond_from);
    // "∞ — At the beginning of your end step, ...": only once the Stone is harnessed.
    let infinity: Vec<&str> = own_text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("∞"))
        .map(|l| l.trim_start_matches([' ', '—', '-']).trim())
        .collect();
    for a in sc.abilities.iter_mut() {
        let head: String = a
            .text
            .trim_start_matches(['∞', ' ', '—', '-'])
            .chars()
            .take(40)
            .collect();
        if !head.is_empty() && infinity.iter().any(|l| l.starts_with(&head)) {
            a.cond = Cond::Harnessed;
        }
    }
    // "{1}{B}, Discard this card: Search your library for a Plan card, reveal it, put it into
    // your hand" - from the hand, like typecycling (The Masters of Evil).
    if sc.cycling.is_none() {
        let hand_tutor = sc.abilities.iter().find_map(|a| match &a.trig {
            Trig::Activated {
                mana, cost, extra, ..
            } if extra.from_hand
                && !a.text.contains("exile ~")
                && a.effects == [Effect::Tutor]
                && a.text.contains("put it into your hand") =>
            {
                let what = a
                    .text
                    .split("search your library for a")
                    .nth(1)?
                    .trim_start_matches('n')
                    .trim_start()
                    .split(" card")
                    .next()?
                    .to_string();
                Some((*mana, what, *cost))
            }
            _ => None,
        });
        if let Some((n, what, cost)) = hand_tutor {
            sc.cycling = Some((n, what));
            sc.cycling_mana = Some(cost);
        }
    }
    // Cost lines ("this spell costs {3} less to cast if it targets a tapped creature", "as an
    // additional cost to cast ~, ..."), read above, are how it's cast, not what it does.
    if sc.types & T_PLANESWALKER == 0 {
        sc.abilities.retain(|a| {
            !(a.trig == Trig::Spell
                && a.effects.is_empty()
                && (a.text.starts_with("~ costs {")
                    || a.text.starts_with("this spell costs {")
                    || a.text.starts_with("as an additional cost to cast ~")))
        });
    }
    sc.spell_targets = spell_targets(&sc.abilities, sc.types, sc.harmful_aura);
    sc.spend_only = spend_only_of(&sc.abilities);
    if sc.spend_only.is_some() {
        // Its unrestricted mana: "{T}: Add {C}." next to the restricted one.
        sc.free_mask = if own_text.contains("{t}: add {c}.")
            && !own_text.contains("{t}: add {c}. this mana")
            && !own_text.contains("{t}: add {c}. spend this mana")
        {
            COLORLESS
        } else {
            0
        };
    }
    sc.value = static_value(&sc);
    // A transformed permanent listens with its back face's abilities.
    let back_abilities: &[SimAbility] = match &sc.back {
        Some(b) if b.kind == BackKind::Transform => &b.abilities,
        _ => &[],
    };
    let both = || sc.abilities.iter().chain(back_abilities.iter());
    sc.ev_mask = both().fold(0, |m, a| match &a.trig {
        Trig::Event(k, _) if !a.from_graveyard => m | ev_bit(*k),
        _ => m,
    });
    sc.gy_ev_mask = sc.abilities.iter().fold(0, |m, a| match &a.trig {
        Trig::Event(k, _) if a.from_graveyard => m | ev_bit(*k),
        _ => m,
    });
    sc.has_static = both().any(|a| a.trig == Trig::Static);
    // (Every ability it can have in play: its own, and its back face's of any kind.)
    let back = sc.back.iter().flat_map(|b| b.abilities.iter());
    let mut reads = sc.abilities.iter().chain(back).fold(0, |m, a| m | a.static_reads());
    if sc.cda.as_ref().is_some_and(|c| !counts_only_the_board(&c.phrase)) {
        reads |= READS_REST;
    }
    sc.static_reads = reads;
    sc.static_work = static_work(&sc);
    let back = sc.back.iter().flat_map(|b| b.abilities.iter());
    let token = sc.token.iter().flat_map(|t| t.abilities.iter());
    sc.scans = sc.abilities.iter().chain(back).chain(token).fold(0, |m, a| m | scan_bits(a));
    sc
}

/// "At the beginning of ..." (`Trig::Phase`).
pub const SCAN_PHASE: u8 = 1;
/// "Creatures with flying can't attack you ..." (`Game::flyers_barred`).
pub const SCAN_FLYER_BAR: u8 = 1 << 1;

/// The `SCAN_*` kinds ability `a` is of (`Game::may_have`).
pub fn scan_bits(a: &SimAbility) -> u8 {
    let phase = matches!(a.trig, Trig::Phase { .. });
    let bars = has!(a.text, "creatures with flying can't attack you");
    (if phase { SCAN_PHASE } else { 0 }) | if bars { SCAN_FLYER_BAR } else { 0 }
}

/// `SimCard::static_work`: it sets what it's attached to, or takes its abilities away.
pub const WORK_ATTACHED: u16 = 1;
/// "Is all creature types", or a creature type it has only while something holds.
pub const WORK_TYPES: u16 = 1 << 1;
/// Power and toughness by a count, or a static ability that changes some or gives keywords.
pub const WORK_EFFECTS: u16 = 1 << 2;
/// Gives ward to the creature it's attached to.
pub const WORK_WARD: u16 = 1 << 3;
/// Gives ward to "artifacts and creatures you control".
pub const WORK_GROUP_WARD: u16 = 1 << 4;
pub const WORK_RULES: u16 = 1 << 5;
pub const WORK_STORIED: u16 = 1 << 6;
/// Hone counters and Equipment tokens (set by `Game::recalc_reset`, never by a card).
pub const WORK_EQUIPMENT: u16 = 1 << 7;

/// What a finished card gives each step of `Game::recalc` to do, whichever face is up. (The
/// steps still check each card themselves: these only say when a whole step can be left out.)
fn static_work(c: &SimCard) -> u16 {
    let own = || c.abilities.iter().filter(|a| a.trig == Trig::Static);
    let back = c.back.iter().flat_map(|b| b.abilities.iter());
    let mut work = 0;
    let mut add = |bit: u16, if_so: bool| work |= if if_so { bit } else { 0 };
    let salamander = c.special && own().any(|a| a.text.starts_with(super::later::SALAMANDER));
    add(WORK_ATTACHED, c.attached_sets.is_some() || c.attached_blank || salamander);
    add(WORK_TYPES, c.all_types_static || c.static_subtype.is_some());
    add(
        WORK_EFFECTS,
        salamander || c.cda.is_some() || c.abilities.iter().chain(back).any(|a| !a.static_effects().is_empty()),
    );
    add(
        WORK_WARD,
        own().any(|a| {
            (a.text.starts_with("equipped creature") || a.text.starts_with("enchanted creature"))
                && a.text.ward().is_some()
        }),
    );
    add(
        WORK_GROUP_WARD,
        own().any(|a| has!(a.text, "artifacts and creatures you control have ward {")),
    );
    add(WORK_RULES, c.rules != 0 || c.back.is_some());
    add(WORK_STORIED, c.storied);
    work
}

/// `SimCard::static_reads`: whose turn it is.
pub const READS_TURN: u8 = 1;
/// `SimCard::static_reads`: the players' life totals and enduring stories.
pub const READS_LIFE: u8 = 4;
/// `SimCard::static_reads`: anything else that isn't on the battlefield (hands, graveyards,
/// what happened this turn).
pub const READS_REST: u8 = 2;

/// Is what `Game::count_of` counts for this phrase on the battlefield for certain ("creature
/// you control", not "card in your hand")? A word that may lead anywhere else says no.
fn counts_only_the_board(phrase: &str) -> bool {
    ![
        "opponent",
        "player",
        "graveyard",
        "hand",
        "library",
        "exile",
        "this way",
        "this turn",
        "spell",
        "card",
        "draw",
        "life",
    ]
    .iter()
    .any(|w| phrase.contains(w))
}

impl SimAbility {
    /// The effects of a static ability that `Game::recalc` applies (power and toughness,
    /// keywords, a lock on what it's attached to), each as its index and the keywords it
    /// grants. Empty for every other ability.
    pub fn static_effects(&self) -> &[(u16, u32)] {
        let read = || {
            let mut v = Vec::new();
            if self.trig != Trig::Static {
                return v;
            }
            for (k, e) in self.effects.iter().enumerate() {
                match e {
                    Effect::Pump { until_eot: false, .. }
                    | Effect::Shrink { until_eot: false, .. }
                    | Effect::Lock { lasting: true, .. } => v.push((k as u16, 0)),
                    Effect::Grant { keywords, until_eot: false, .. } => {
                        v.push((k as u16, keyword_bits(keywords)))
                    }
                    _ => {}
                }
            }
            v
        };
        let held = self.memo.statics.get_or_init(read);
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(*held, read(), "a remembered static ability changed: {:?}", self.text);
        held
    }

    /// `reflexive_split`, worked out once.
    pub fn split(&self) -> Option<usize> {
        let held = *self.memo.split.get_or_init(|| reflexive_split(self));
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(held, reflexive_split(self), "a remembered split changed: {:?}", self.text);
        held
    }

    /// What `Game::recalc` may read for this ability that isn't on the battlefield
    /// (`SimCard::static_reads`): nothing unless it is a static ability.
    fn static_reads(&self) -> u8 {
        if self.trig != Trig::Static {
            return 0;
        }
        // (The abilities layer 4 looks for by their words: `Game::recalc_layer4`.)
        let mut used = has!(self.text, "is all creature types")
            || has!(self.text, " in addition to its other types");
        let mut reads = 0;
        for e in &self.effects {
            let to = match e {
                Effect::Pump { to, .. } | Effect::Shrink { to, .. } | Effect::Grant { to, .. } => to,
                Effect::Lock { target, .. } => target,
                _ => continue,
            };
            used = true;
            // ("With mana value X or less": the X of the spell resolving.)
            if to.restr.has(crate::restrict::MV_LE_X) {
                reads |= READS_REST;
            }
        }
        // Thorin Oakenshield's wards (`Game::recalc_story`).
        if has!(self.text, "artifacts and creatures you control have ward {") {
            used = true;
            reads |= READS_LIFE;
        }
        // (Any other static, a cost or a permission, does nothing in a run: whether its
        // condition holds doesn't matter there.)
        if !used {
            return 0;
        }
        let counted = [self.text.for_each(), self.text.for_every().map(|x| x.1)];
        if counted.into_iter().flatten().any(|what| !counts_only_the_board(what)) {
            reads |= READS_REST;
        }
        reads | self.cond.reads()
    }
}

impl Cond {
    /// What `Game::cond_holds` reads for this condition apart from the battlefield
    /// (`READS_*`). Every condition is listed: a new one doesn't compile until it says.
    /// When in doubt, `READS_REST`. Tests check every skipped `recalc`.
    fn reads(&self) -> u8 {
        match self {
            Cond::Not(c) => c.reads(),
            Cond::MyTurn | Cond::NotMyTurn => READS_TURN,
            Cond::LifeAtLeast(_) | Cond::LifeAboveStart(_) | Cond::Storied => READS_LIFE,
            // Never true there, whatever the game holds.
            Cond::Always
            | Cond::Teamwork
            | Cond::Gift
            | Cond::CastFromGraveyard
            | Cond::Kicked
            | Cond::XAtLeast(_)
            | Cond::SubjectBigger
            | Cond::SubjectWasAttacking
            | Cond::SubjectHurtBySource
            | Cond::NthResolution(_) => 0,
            // Permanents alone.
            Cond::Equipped
            | Cond::ControlPower(_)
            | Cond::ControlToughness(_)
            | Cond::ControlLands(_)
            | Cond::Control(..)
            | Cond::NoPlaneswalker
            | Cond::HasPlaneswalker
            | Cond::NotPrepared
            | Cond::NotToken
            | Cond::CountersAtLeast(_)
            | Cond::PowerAtMost(_)
            | Cond::HasShield
            | Cond::Treasures(_)
            | Cond::ControlCount(..)
            | Cond::TotalPower(_)
            | Cond::PowerAtLeast(_)
            | Cond::SourceNotCreature
            | Cond::SourceSubtype(_)
            | Cond::JaceLoyalty(_)
            | Cond::AnyPermanentColor(_)
            | Cond::OtherCountersAtLeast(_)
            | Cond::SourceAttacking
            | Cond::SourceHitThisTurn
            | Cond::SourceNeverHit
            | Cond::AttacksAlone
            | Cond::AttackersAtLeast(_)
            | Cond::AttackedOrEntered(_)
            | Cond::TypeEnteredThisTurn(_)
            | Cond::AttackerSubtype(_)
            | Cond::AttackingPower(_)
            | Cond::ControlOtherPower(_)
            | Cond::CounteredThisTurn
            | Cond::HadOtherCounters
            | Cond::Harnessed => 0,
            Cond::AttackedThisTurn
            | Cond::SourceAttacked
            | Cond::Later(_)
            | Cond::CreatureDiedThisTurn
            | Cond::Graveyard(..)
            | Cond::OpponentLostLife
            | Cond::DrawnThisTurn(_)
            | Cond::GainedLife
            | Cond::NoSpellsThisTurn
            | Cond::CreaturesDied(_)
            | Cond::OpponentCastSpell
            | Cond::OpponentLostLifeLastTurn
            | Cond::OpponentLifeExactly(_)
            | Cond::LoyaltyActivated
            | Cond::Scried
            | Cond::CanBeholdJace
            | Cond::OpponentNoncombatDamaged
            | Cond::TreasureSpent
            | Cond::LoyaltyCostAtLeast(_)
            | Cond::GraveyardTypes(..)
            | Cond::LastLeftWasYours
            | Cond::CounteredMvAtMost(_)
            | Cond::TargetIs(_)
            | Cond::WasCast
            | Cond::TappedCreatureToTarget
            | Cond::AttackingCreatureToTarget(_)
            | Cond::GainedLifeAtLeast(_)
            | Cond::CastNoncreatureThisTurn
            | Cond::CountAtLeast(..)
            | Cond::Chance(_) => READS_REST,
        }
    }
}

pub use crate::value::effect_value;

fn static_value(c: &SimCard) -> f32 {
    let mut v = 0.0;
    if c.is(T_CREATURE) {
        v += c.power.max(0) as f32 + c.toughness.max(0) as f32 * 0.5;
        v += (c.kw.count_ones() as f32) * 0.4;
    }
    if c.is(T_LAND) {
        return 1.0;
    }
    if c.is(T_PLANESWALKER) {
        v += 2.0 + c.loyalty as f32 * 0.4;
    }
    for a in &c.abilities {
        let mut ab: f32 = a.effects.iter().map(effect_value).sum();
        if a.modal {
            ab = a
                .mode_groups()
                .into_iter()
                .map(|r| a.effects[r].iter().map(effect_value).sum::<f32>())
                .fold(0.0, f32::max);
        }
        let repeat = match &a.trig {
            Trig::Phase { .. } => 3.0,
            Trig::Event(..) => 1.8,
            Trig::Attacks | Trig::CombatDamage => 1.5,
            Trig::Activated {
                sac_self: false, ..
            } => 2.0,
            Trig::Loyalty(_) => 1.2,
            Trig::Static => 1.5,
            _ => 1.0,
        };
        v += ab
            * repeat
            * if matches!(a.cond, Cond::Always) {
                1.0
            } else {
                0.6
            };
    }
    if c.mana_ability && !c.is(T_LAND) {
        v += 2.0;
    }
    if let Some(b) = &c.back {
        v += b
            .abilities
            .iter()
            .flat_map(|a| a.effects.iter())
            .map(effect_value)
            .sum::<f32>()
            * 0.8;
    }
    v.max(0.3)
}
