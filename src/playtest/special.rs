//! Effects no other card shares, played by code of their own. The reader recognises the
//! whole wording (`find`) and makes it one `Effect::Rule` whose label starts with
//! "special: "; `Game::special` plays it.

use super::ai;
use super::compile::*;
use super::human;
use super::later::On;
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
    /// An opponent, and a permanent.
    PlayerAnd(&'static str, bool),
    /// A permanent to harm, and one or more to do it with.
    PermAnd(&'static str, &'static str),
    /// A card in a graveyard.
    Card,
    /// Up to two of them.
    Cards,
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

pub(super) const fn sp(text: &'static str, label: &'static str, aim: Aim, value: f32) -> Special {
    Special { text, label, aim, asks: true, value }
}

pub const SPECIALS: &[Special] = &[
    sp(
        "choose target noncreature spell an opponent controls. that player may exile it. if they don't, you may cast a noncreature spell from your hand without paying its mana cost",
        BLUFF,
        Aim::None,
        2.0,
    ),
    sp(
        "shuffle your library, then exile cards from the top of your library until you exile a nonland card. that nonland card can be copied for a card in hand",
        "special: exile a card to copy",
        Aim::None,
        3.0,
    ),
    sp(
        "sacrifice a creature token. if you do, you gain 5 life",
        "special: a creature token for 5 life",
        Aim::None,
        1.0,
    ),
    sp(
        "all artifacts and creatures phase out. create a 0/1 white human creature token with \"permanents can't phase in.\"",
        super::later::PHASE_OUT,
        Aim::None,
        0.8,
    ),
    sp(
        "target artifact or creature you control gains hexproof and indestructible until end of turn. if it's a creature, put a +1/+1 counter on it",
        "special: shields up",
        Aim::Perm("artifact or creature you control", false),
        1.8,
    ),
    sp(
        "put a +1/+1 counter on target creature you control. untap it. until end of turn, it gets +1/+1 and becomes a doctor",
        "special: a counter, untap, a doctor",
        Aim::Perm("creature you control", false),
        1.5,
    ),
    sp("copy ~", "special: a copy of this permanent spell", Aim::None, 2.0),
    sp(
        "~ gains trample until end of turn. if you sacrificed a klingon this way, you draw a card and lose 1 life",
        "special: trample, and a card for a klingon",
        Aim::None,
        0.8,
    ),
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
        Aim::Perm("permanent, a spacecraft", false),
        0.8,
    ),
    sp(
        "exile target creature or spacecraft. its controller may search their library for a basic land card, reveal it, put it into their hand, then shuffle",
        "special: exile it for a basic land",
        Aim::Perm("permanent, a creature or spacecraft", true),
        3.0,
    ),
    sp(
        "target creature gets +2/+0 until end of turn. when that creature dies this turn, you draw a card",
        "special: a card when it dies this turn",
        Aim::Perm("creature", false),
        0.8,
    ),
    sp(
        "choose up to one other target creature. when it dies this turn, return that card to the battlefield under its owner's control with a +1/+1 counter on it at the beginning of the next end step",
        "special: back with a counter if it dies this turn",
        Aim::Perm("other creature", false),
        1.0,
    ),
    sp(
        "draw two cards, then exile a card from your hand",
        "special: draw two, exile one with it",
        Aim::None,
        1.5,
    ),
    sp(
        "if all cards exiled with ~ share a card type, you gain 10 life",
        "special: 10 life if the exiled cards share a type",
        Aim::None,
        1.0,
    ),
    sp(
        "reveal the top x cards of your library, where x is the number of differently named lands you control. put all permanent cards revealed this way onto the battlefield tapped and the rest on the bottom of your library in a random order",
        "special: permanents off the top, one card for each land name",
        Aim::None,
        8.0,
    ),
    sp(
        "exile the top five cards of your library. you may cast any number of spells with mana value less than or equal to the number of officers you control from among those cards without paying their mana costs",
        "special: free spells for your officers",
        Aim::None,
        5.0,
    ),
    sp("that creature explores", "special: it explores", Aim::None, 0.8),
    sp("investigate twice", "special: two clues", Aim::None, 1.2),
    sp(
        "choose a counter on target enchantment you control. put another counter of that kind on it",
        "special: another counter on an enchantment",
        Aim::Perm("enchantment you control", false),
        1.0,
    ),
    sp(
        "exile the top four cards of your library. put all permanent cards exiled this way onto the battlefield",
        "special: permanents among the top four",
        Aim::None,
        7.0,
    ),
    sp(
        "draw x cards, where x is the number of differently named lands you control. you have no maximum hand size until your next turn",
        "special: a card for each land name, and any hand size",
        Aim::None,
        5.0,
    ),
    sp(
        "double your life total. draw cards equal to the number of cards in your hand. you have no maximum hand size until your next turn",
        "special: double your life and your hand",
        Aim::None,
        5.0,
    ),
    sp(
        "each opponent exiles the top x cards of their library, where x is the number of differently named lands you control. for each opponent, choose a land card that player owns exiled this way. you may play the chosen cards for as long as they remain exiled",
        "special: a land from each opponent's library",
        Aim::None,
        2.0,
    ),
    sp(
        "if ~ is the first spell you've cast this game, you gain 2 life",
        "special: 2 life for your first spell",
        Aim::None,
        0.1,
    ),
    sp(
        "sacrifice any number of lands you control, then search your library for up to that many land cards, put them onto the battlefield tapped, then shuffle",
        "special: trade lands",
        Aim::None,
        1.5,
    ),
    sp(
        "exile target instant or sorcery card from your graveyard. copy that card x times, where x is the number of creature types among non-borg creatures you control. you may cast the copies without paying their mana costs. exile ~",
        "special: cast copies of an instant or sorcery",
        Aim::Card,
        6.0,
    ),
    sp(
        "~ deals twice x damage to target creature. if that creature would die this turn, exile it instead",
        "special: twice x damage",
        Aim::Perm("creature", true),
        3.0,
    ),
    sp(
        "~ deals 2 damage to target creature. ~ deals 4 damage to that creature instead if a creature died this turn",
        "special: 2 damage, or 4 after a death",
        Aim::Perm("creature", true),
        1.8,
    ),
    sp(
        "gain control of target nonland permanent an opponent controls. that opponent draws three cards",
        "special: buy a permanent for three cards",
        Aim::Perm("nonland permanent an opponent controls", true),
        3.0,
    ),
    sp(
        "target opponent gains control of target nonland permanent you control. if they do, you draw three cards",
        "special: sell a permanent for three cards",
        Aim::PlayerAnd("nonland permanent you control", false),
        2.0,
    ),
    sp(
        "look at target opponent's hand. you may choose a nonland card from it. if you do, that player exiles that card, then draws a card",
        "special: swap a card of an opponent's hand",
        Aim::Player,
        1.0,
    ),
    sp(
        "draw a card for every five creature types among non-borg creatures you control. if you draw three or more cards this way, put two +1/+1 counters on each creature you control",
        "special: a card for every five creature types",
        Aim::None,
        2.0,
    ),
    sp(
        "you may pay {1} and exile a card from your graveyard. when you do, put a +1/+1 counter on target creature",
        "special: a graveyard card for a counter",
        Aim::None,
        0.7,
    ),
    sp(
        "sacrifice a nonland permanent",
        "special: a nonland permanent for attacking",
        Aim::None,
        -1.5,
    ),
    sp(
        "mill three cards. then return a land card from your graveyard to your hand. if you can't, create a treasure token",
        "special: a land back, or a treasure",
        Aim::None,
        1.0,
    ),
    sp("discover 5", "special: discover 5", Aim::None, 3.5),
    sp(
        "look at target opponent's hand, then draw a card",
        "special: see a hand, draw a card",
        Aim::Player,
        1.0,
    ),
    sp(
        "creatures your opponents control get -1/-0 until your next turn",
        "special: opponents' creatures get -1/-0",
        Aim::None,
        0.8,
    ),
    sp(
        "reveal cards from the top of your library until you reveal two land cards. put those land cards onto the battlefield and the rest on the bottom of your library in a random order. sacrifice those lands at the beginning of your next end step",
        "special: two lands for the turn",
        Aim::None,
        2.0,
    ),
    sp(
        "you may search your library for any number of cards named ~, reveal them, put them into your hand, then shuffle",
        "special: every card of this name",
        Aim::None,
        0.5,
    ),
    sp(
        "each opponent sacrifices a nontoken artifact or enchantment of their choice",
        "special: opponents sacrifice an artifact or enchantment",
        Aim::None,
        1.5,
    ),
    sp(
        "each opponent sacrifices a nontoken permanent of their choice",
        "special: opponents sacrifice a nontoken permanent",
        Aim::None,
        1.0,
    ),
    sp(
        "exile up to one target nontoken artifact or creature",
        "special: exile an artifact or creature with it",
        Aim::Perm("nontoken artifact or creature", true),
        2.0,
    ),
    sp(
        "return the exiled card to the battlefield under its owner's control. you gain 2 life",
        "special: the exiled card back",
        Aim::None,
        0.3,
    ),
    sp(
        "search your library for a basic mountain card, put it onto the battlefield tapped, then shuffle",
        "special: a basic mountain",
        Aim::None,
        1.5,
    ),
    sp(
        "whenever a creature you control enters this turn, put a +1/+1 counter on it and it gains haste until end of turn",
        "special: counters and haste this turn",
        Aim::None,
        0.8,
    ),
    sp("sacrifice a land", "special: sacrifice a land", Aim::None, -1.0),
    sp(
        "~ deals 4 damage to target creature an opponent controls. at the beginning of the next combat this turn, gain control of that creature until end of turn. untap it. it gains haste until end of turn",
        "special: 4 damage, then take it",
        Aim::Perm("creature an opponent controls", true),
        2.5,
    ),
    sp(
        "you may exile a card from your hand. if you do, draw a card",
        "special: exile a card for a card",
        Aim::None,
        0.4,
    ),
    sp(
        "choose target creature. whenever it deals combat damage to a player this turn, you draw that many cards",
        "special: cards for its combat damage",
        Aim::Perm("creature", false),
        1.5,
    ),
    sp(
        "choose up to two target cards in graveyards. the owners of those cards shuffle them into their libraries",
        "special: shuffle two graveyard cards away",
        Aim::Cards,
        0.3,
    ),
    sp(
        "you may put a land card from your hand onto the battlefield. if you do, return a land you control to its owner's hand at the beginning of the next end step",
        "special: a land for the turn",
        Aim::None,
        1.0,
    ),
    sp(
        "add an amount of {g} equal to the number of counters on ~",
        "special: mana for its counters",
        Aim::None,
        1.5,
    ),
    sp(
        "each opponent loses life equal to the life that player lost this turn. you gain life equal to the life lost this way",
        "special: the life they lost again",
        Aim::None,
        2.0,
    ),
    sp(
        "choose another target creature you control. for as long as ~ remains tapped, if a triggered ability of that creature triggers, that ability triggers an additional time",
        "special: its triggers again while tapped",
        Aim::Perm("another creature you control", false),
        1.0,
    ),
    sp(
        "until end of turn, if one or more counters would be put on a permanent you control, that many plus one of each of those kinds of counters are put on that permanent instead",
        "special: one more of each counter this turn",
        Aim::None,
        0.5,
    ),
    sp(
        "all other creatures get -1/-1 until end of turn",
        "special: the others get -1/-1",
        Aim::None,
        1.0,
    ),
    sp(
        "he deals 1 damage to each opponent and each creature your opponents control",
        "special: 1 damage to opponents and their creatures",
        Aim::None,
        2.5,
    ),
    sp(
        "put target creature card from your graveyard on top of your library",
        "special: a creature card on top",
        Aim::Card,
        0.5,
    ),
    sp(
        "exile target card from a graveyard. you gain 2 life",
        "special: exile a graveyard card, 2 life",
        Aim::Card,
        0.6,
    ),
    sp(
        "one or two target creatures you control each deal damage equal to their power to target creature an opponent controls",
        "special: one or two hit a creature",
        Aim::PermAnd("creature an opponent controls", "creature you control"),
        3.0,
    ),
    sp(
        "target creature or spacecraft's owner puts it on their choice of the top or bottom of their library",
        "special: into its owner's library",
        Aim::Perm("permanent, a creature or spacecraft", true),
        3.0,
    ),
    sp(
        "destroy each nonland permanent with mana value equal to the number of charge counters on ~",
        "special: destroy each of that mana value",
        Aim::None,
        2.5,
    ),
    sp(
        "counter target activated or triggered ability",
        COUNTER_ABILITY,
        Aim::None,
        3.0,
    ),
    sp(
        "each equipment token you control becomes a copy of target equipment you control until end of turn",
        "special: equipment tokens become copies",
        Aim::Perm("equipment you control", false),
        0.8,
    ),
    sp(
        "for each opponent, gain control of up to one target creature that player controls with mana value 3 or less until end of turn. untap those creatures. until end of turn, they become warriors in addition to their other types and gain haste",
        "special: borrow a small creature of each opponent",
        Aim::Perm(
            "creature an opponent controls with mana value 3 or less",
            true,
        ),
        2.0,
    ),
    sp(
        "search your library for a spacecraft card, put it onto the battlefield with seven charge counters on it, then shuffle",
        "special: a spacecraft with seven counters",
        Aim::None,
        6.0,
    ),
    sp(
        "create a tapped token that's a copy of target token you control",
        "special: another of a token",
        Aim::Perm("permanent you control that's a token", false),
        1.5,
    ),
    sp(
        "target player draws two cards, then discards two cards",
        "special: a player draws two, then discards two",
        Aim::Player,
        1.2,
    ),
    sp(
        "look at target opponent's hand. you may exile a nonland card from it. for as long as that card remains exiled, its owner may play it. a spell cast this way costs {2} more to cast",
        "special: a card from their hand costs {2} more",
        Aim::Player,
        2.0,
    ),
    sp(
        "target opponent looks at the top card of your library, then exiles it face down. you look at the top two cards of their library, then exile them face down. for each card exiled this way, the player who exiled it may play it for as long as it remains exiled. mana of any type can be spent to cast spells this way",
        "special: trade cards from your libraries",
        Aim::Player,
        3.0,
    ),
    sp("discard a card. if you do, draw two cards", "special: discard one, draw two", Aim::None, 1.2),
    sp(
        "target opponent draws a card. you draw two cards",
        "special: they draw one, you draw two",
        Aim::Player,
        1.5,
    ),
    sp(
        "assimilate target creature card from a graveyard",
        "special: assimilate from a graveyard",
        Aim::Card,
        3.5,
    ),
    sp(
        "assimilate a creature card exiled with it. if you can't, exile up to one target creature",
        "special: assimilate what it exiled, or exile a creature",
        Aim::Perm("creature", true),
        3.5,
    ),
    sp(
        "destroy target creature. its controller creates two 1/1 red officer creature tokens",
        "special: destroy it for two officers",
        Aim::Perm("creature", true),
        2.5,
    ),
    sp(
        "draw a card if you control a permanent with a counter on it",
        "special: a card for a counter",
        Aim::None,
        0.8,
    ),
    sp("exile enchanted creature", "special: exile what it enchants", Aim::None, 1.0),
    sp("take one extra turn after this one", "special: one extra turn", Aim::None, 6.0),
    sp(
        "creatures you control gain hexproof and indestructible until end of turn. you gain hexproof until end of turn. prevent all damage that would be dealt to you this turn. exile ~",
        "special: you and yours are safe this turn",
        Aim::None,
        2.0,
    ),
    sp(
        "look at the top x cards of your library, where x is the number of creature types among non-borg creatures you control. put one of them into your hand and the rest on the bottom of your library in a random order",
        "special: the best of a card for each creature type",
        Aim::None,
        1.4,
    ),
    sp(
        "exile the top card of your library. you may play it this turn",
        "special: the top card for this turn",
        Aim::None,
        0.8,
    ),
    sp("the game is yours", "special: you win the game", Aim::None, 100.0),
    sp("double ~'s power until end of turn", "special: double its power", Aim::None, 1.0),
    sp(
        "target creature you control gets +1/+0 until end of turn. then that creature gains menace until end of turn if creatures you control have total power 8 or greater",
        "special: +1/+0, and menace at total power 8",
        Aim::Perm("creature you control", false),
        0.8,
    ),
];

/// Lines that change a rule for as long as the permanent is on the battlefield, asked for by
/// their words where the rule applies (`Game::controls_static`).
const STATICS: &[&str] = &[
    super::later::SALAMANDER,
    super::later::HOLODECK,
    super::later::ENTER_AS_COPY,
    super::later::VETERAN,
    super::later::SUBMATRIX,
    super::later::SUNBURST,
    super::later::NO_ARTIFACTS,
    super::later::NO_PHASING_IN,
    "as ~ enters, choose a number between 0 and 10",
    "as ~ enters, choose a nonland card name",
    "you may cast ~ from exile",
    "lands you control enter untapped",
    "other creatures you control enter with an additional +1/+1 counter on them",
    "you don't lose the game for having 0 or less life",
    "if you would draw a card, draw two cards instead",
    "if a creature you control would enter while you control an attacking creature, instead it enters tapped and attacking",
    "if you gaining life causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time",
    "if another creature you control with a +1/+1 counter on it would be destroyed, instead remove all +1/+1 counters from it and all damage already dealt to it is healed",
    "you may choose not to untap ~ during your untap step",
    "once during each of your turns, you may cast an artifact spell from the top of your library",
    "spacecraft you control enter with two additional charge counters on them",
    "you can't sacrifice treasure tokens",
    "if one or more tokens would be created under your control, that many 3/3 colorless illusion artifact creature tokens are created instead",
];
/// Subcommander T'Pol.
pub const COUNTER_ABILITY: &str = "special: counter an ability";
/// Brazen Bluff.
pub const BLUFF: &str = "special: exile the spell or a free one";
pub const STATIC_LABEL: &str = "special: static";
const STATIC: Special = Special {
    text: "",
    label: STATIC_LABEL,
    aim: Aim::None,
    asks: true,
    value: 0.5,
};

/// Every special effect: the Star Trek cards' and those of `mbc`.
fn all() -> impl Iterator<Item = &'static Special> {
    SPECIALS.iter().chain(super::mbc::SPECIALS)
}

/// The special effect worded `body`.
pub fn find(body: &str) -> Option<&'static Special> {
    let body = body.trim();
    // (A mode's name: "follow the 3rd rule — gain control ...".)
    let body = match body.split_once(" — ") {
        Some((name, rest)) if !name.contains(['.', ':']) => rest,
        _ => body,
    };
    let body = body.strip_suffix(" activate only as a sorcery.").unwrap_or(body);
    let body = body.trim_end_matches('.');
    if STATICS.contains(&body) || super::mbc::STATICS.contains(&body) {
        return Some(&STATIC);
    }
    all().find(|s| s.text == body)
}

fn get(label: &str) -> Option<&'static Special> {
    all().find(|s| s.label == label)
}

/// Is `label` one of these?
pub fn is(label: &str) -> bool {
    label.starts_with("special: ")
}

pub fn value(label: &str) -> f32 {
    get(label).map_or(0.2, |s| s.value)
}

/// What an ability with this one effect targets, if it is a special one (nothing: empty).
pub(crate) fn slot_of(effects: &[crate::abilities::Effect]) -> Option<Vec<(SlotKind, &'static Target, bool)>> {
    let [crate::abilities::Effect::Rule(label)] = effects else {
        return None;
    };
    if !is(label) {
        return None;
    }
    static HELD: std::sync::OnceLock<Vec<Target>> = std::sync::OnceLock::new();
    if label == STATIC.label {
        return Some(Vec::new());
    }
    let k = all().position(|s| s.label == label)?;
    let held = HELD.get_or_init(|| {
        all()
            .map(|s| match s.aim {
                Aim::Perm(t, _) | Aim::PlayerAnd(t, _) | Aim::PermAnd(t, _) => {
                    crate::abilities::read_target(t, false)
                }
                _ => target(Kind::Player, Whose::Any),
            })
            .collect()
    });
    Some(match all().nth(k)?.aim {
        Aim::None => Vec::new(),
        Aim::Player => vec![(SlotKind::Player, &held[k], true)],
        Aim::PlayerAnd(_, harmful) => {
            static WHO: std::sync::OnceLock<Target> = std::sync::OnceLock::new();
            let who = WHO.get_or_init(|| target(Kind::Player, Whose::Any));
            vec![(SlotKind::Player, who, true), (SlotKind::Perm, &held[k], harmful)]
        }
        Aim::Perm(_, harmful) => vec![(SlotKind::Perm, &held[k], harmful)],
        Aim::PermAnd(_, with) => {
            // (One such effect so far: one text to hold.)
            static WITH: std::sync::OnceLock<Target> = std::sync::OnceLock::new();
            let with = WITH.get_or_init(|| crate::abilities::read_target(with, false));
            vec![
                (SlotKind::Perm, &held[k], true),
                (SlotKind::Perm, with, false),
            ]
        }
        Aim::Card | Aim::Cards => vec![(SlotKind::Card, &held[k], false)],
    })
}

/// What the special effect `label` targets on the battlefield, and whether it's harmful.
fn held_target(label: &str) -> Option<(&'static Target, bool)> {
    let effect = [crate::abilities::Effect::Rule(label.to_string())];
    slot_of(&effect)?
        .into_iter()
        .find(|s| matches!(s.0, SlotKind::Perm))
        .map(|(_, t, harmful)| (t, harmful))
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
        effects: &[crate::abilities::Effect],
        (kind, t, _): (SlotKind, &'static Target, bool),
    ) -> bool {
        let none_will_do = text.contains("up to one target")
            || text.contains("any number of target players")
            || text.contains("untap x target")
            || text.contains("choose up to five {p}");
        if none_will_do {
            return true;
        }
        match kind {
            SlotKind::Player => self.opponents(p).into_iter().any(|o| !self.player_hexproof(o)),
            SlotKind::Perm => {
                let ctx = self.target_ctx(p, c, src, a, text);
                [true, false].iter().any(|&h| !self.candidates(&ctx, t, h).is_empty())
            }
            SlotKind::Card => !self.special_cards(p, effects).is_empty(),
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
            "special: cast copies of an instant or sorcery" => o == me && c.is(T_INSTANT | T_SORCERY),
            "special: shuffle two graveyard cards away" | "special: exile a graveyard card, 2 life" => true,
            "special: a creature card on top" => o == me && c.is(T_CREATURE),
            "special: assimilate from a graveyard" => c.is(T_CREATURE),
            _ => self.mbc_card_ok(me, label, o, c),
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
    pub(crate) fn special_perm(&mut self, ctx: &Ctx, label: &str, prompt: &str) -> Option<usize> {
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

    /// Any number of permanents as targets of one slot: `choose` picks them as the ability
    /// goes on the stack (then this returns none), and they are what is left of them as it
    /// resolves (CR 608.2b). The places of permanents.
    pub(crate) fn special_perms(
        &mut self,
        ctx: &Ctx,
        t: &Target,
        choose: impl FnOnce(&mut Self) -> Vec<usize>,
    ) -> Vec<usize> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                let left: Vec<usize> = ids
                    .iter()
                    .filter(|&&id| self.legal_now(ctx, t, id))
                    .filter_map(|&id| self.idx(id))
                    .collect();
                if left.len() < ids.len() {
                    self.note(|| "    (a target is gone or no longer legal)".into());
                }
                return left;
            }
        }
        let picks = choose(self);
        if !self.ext.announcing {
            return picks;
        }
        let ids: Vec<u32> = picks.iter().map(|&i| self.perms[i].id).collect();
        for id in ids {
            let Some(i) = self.idx(id) else { continue };
            if self.perms[i].ctrl as usize != ctx.ctrl && !self.ward_target(ctx.ctrl, i) {
                continue;
            }
            if self.log.is_some() {
                let line = format!(
                    "    {} targets {}",
                    self.source_label(ctx),
                    self.id_desc(id)
                );
                self.note(|| line);
            }
            self.actor = ctx.ctrl as u8;
            self.emit_targeted(id);
            self.ext.announce_out.push(id);
        }
        Vec::new()
    }

    /// "Differently named lands you control": how many of player `p`'s.
    fn land_names(&self, p: usize) -> usize {
        self.count_of(p, None, "differently named lands you control").unwrap_or(0).max(0) as usize
    }

    /// The top `n` cards of player `p`'s library, taken off it, the top one first.
    pub(crate) fn take_top(&mut self, p: usize, n: usize) -> Vec<u16> {
        (0..n).map_while(|_| self.players[p].library.pop()).collect()
    }

    /// Cards on the bottom of player `p`'s library in a random order.
    pub(crate) fn to_bottom_shuffled(&mut self, p: usize, mut cards: Vec<u16>) {
        self.rng.shuffle(&mut cards);
        for c in cards {
            self.players[p].library.insert(0, c);
        }
    }

    pub(crate) fn shuffle_library(&mut self, p: usize) {
        let mut lib = std::mem::take(&mut self.players[p].library);
        lib.shuffle(&mut self.rng);
        self.players[p].library = lib;
    }

    /// The permanent cards among `cards` (off the top of player `p`'s library) enter
    /// together; the rest go to the bottom of it at random, or to exile.
    pub(crate) fn permanents_enter(&mut self, p: usize, cards: Vec<u16>, tapped: bool, bottom: bool) {
        let (go, mut rest): (Vec<u16>, Vec<u16>) =
            cards.into_iter().partition(|&c| self.players[p].cards[c as usize].is_permanent());
        let (_, left) = self.enter_all(p, &go, tapped);
        rest.extend(left);
        if bottom {
            self.to_bottom_shuffled(p, rest);
        } else {
            self.players[p].exile.extend(rest);
        }
    }

    /// Permanent `id` explores for player `p` (CR 701.44): the top card, revealed, goes to the
    /// hand if it's a land; otherwise a +1/+1 counter, and the card stays or goes to the
    /// graveyard. (If it has left the battlefield, it still explores, without the counter.)
    pub(crate) fn explore(&mut self, p: usize, id: u32) {
        let Some(&c) = self.players[p].library.last() else {
            if let Some(i) = self.idx(id) {
                self.add_counters(i, 1);
            }
            return;
        };
        let card = &self.players[p].cards[c as usize];
        let name = &card.name;
        self.note(|| format!("  P{p} explores: {name}"));
        if card.is(T_LAND) {
            self.players[p].library.pop();
            self.players[p].hand.push(c);
            return;
        }
        if let Some(i) = self.idx(id) {
            self.add_counters(i, 1);
        }
        // (A bot keeps what it can cast soon, as it does when it surveils.)
        let lands = self.perms.iter().filter(|x| x.ctrl as usize == p && x.is(T_LAND)).count();
        let bin = card.mv as usize > lands + 2;
        if self.h_yes(p, &format!("Put {name} into your graveyard? (Otherwise it stays on top.)"), bin) {
            self.players[p].library.pop();
            self.put_in_graveyard(p, c);
        }
    }

    /// Each of `players` sacrifices one of their permanents `ok` allows, of their choice, all
    /// at once (chosen in turn order, CR 101.4).
    pub(crate) fn each_sacrifices(&mut self, players: &[usize], ok: impl Fn(&Perm) -> bool) {
        let mut going = Vec::new();
        for &p in players {
            let cands: Vec<usize> = (0..self.perms.len())
                .filter(|&i| self.perms[i].ctrl as usize == p && ok(&self.perms[i]))
                .collect();
            let least = cands
                .iter()
                .copied()
                .min_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)));
            if let Some(i) = self.h_pick(p, &cands, "Sacrifice which permanent?", least, false) {
                going.push(self.perms[i].id);
            }
        }
        self.sacrifice_all(&going);
    }

    /// Card `r` goes to its owner's exile, and player `p` may play it until then
    /// (`Game::play_until`).
    pub(crate) fn may_play_exiled(&mut self, p: usize, r: CardRef, until: (u32, u8)) {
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
    pub(crate) fn put_other_counters(&mut self, i: usize, p: usize, n: i32) {
        let _ = p;
        let n = self.others_put(i, "charge", n);
        self.add_other_counters_raw(i, n as i16);
    }

    /// The card in a graveyard a special effect targets: the one worth most.
    pub(crate) fn special_card(&mut self, ctx: &Ctx, label: &str, prompt: &str) -> Option<(usize, usize)> {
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

    /// "Target player": any of them, `bot` for a bot.
    pub(crate) fn h_choose_any_player(&self, me: usize, bot: usize) -> Option<usize> {
        let all: Vec<usize> = (0..self.players.len())
            .filter(|&o| self.players[o].alive && (o == me || !self.player_hexproof(o)))
            .collect();
        let at = all.iter().position(|&o| o == bot);
        let names = || all.iter().map(|&o| if o == me { "You".into() } else { format!("P{o}") }).collect();
        self.h_choose(me, "Choose a player", names, at, false).map(|k| all[k])
    }

    /// Player `p`'s cards from the top of the library, exiled until a nonland card is: that
    /// card, taken out of exile again.
    pub(crate) fn exile_until_nonland(&mut self, p: usize) -> Option<u16> {
        while let Some(c) = self.players[p].library.pop() {
            if !self.players[p].cards[c as usize].is(T_LAND) {
                return Some(c);
            }
            self.players[p].exile.push(c);
        }
        None
    }

    /// Player `me` discovers `n` (CR 701.57).
    pub(crate) fn discover(&mut self, me: usize, n: i32) {
        let mut away = Vec::new();
        let mut hit = None;
        while let Some(c) = self.players[me].library.pop() {
            let card = &self.players[me].cards[c as usize];
            if !card.is(T_LAND) && card.mv as i32 <= n {
                hit = Some(c);
                break;
            }
            away.push(c);
        }
        if let Some(c) = hit {
            let r = (me as u8, c);
            let name = &self.card(r).name;
            self.note(|| format!("  P{me} discovers {name}"));
            if self.free_cast_legal(me, r)
                && self.h_yes(me, &format!("Cast {name} for free? (Or put it into your hand.)"), self.free_cast_useful(me, r))
            {
                self.cast_foreign(me, r, false);
            } else {
                self.players[me].hand.push(c);
            }
        }
        self.to_bottom_shuffled(me, away);
    }

    pub(crate) fn special(&mut self, ctx: &Ctx, label: &str) {
        let me = ctx.ctrl;
        let src = self.src_idx(ctx);
        match label {
            // Gowron, Eager for Battle.
            "special: trample, and a card for a klingon" => {
                if let Some(i) = src {
                    self.perms[i].temp_kw |= TRAMPLE;
                    self.recalc();
                }
                if ctx.x.is_some() {
                    self.draw(me, 1);
                    self.lose_life(me, 1);
                }
            }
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
                        self.add_other_counters(i, 1);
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
            // 70,000 Light-Years from Home.
            "special: exile it for a basic land" => {
                if let Some(i) = self.special_perm(ctx, label, "Exile which creature or Spacecraft?") {
                    let p = self.perms[i].ctrl as usize;
                    self.leave(i, Zone::Exile, false);
                    if self.h_yes(p, "Search your library for a basic land card?", true) {
                        self.fetch_land(p, false, false, true);
                    }
                }
            }
            // A Good Day to Die.
            "special: a card when it dies this turn" => {
                if let Some(i) = self.special_perm(ctx, label, "Which creature gets +2/+0?") {
                    let id = self.perms[i].id;
                    self.perms[i].temp_p = stat_add(self.perms[i].temp_p, 2);
                    self.watch(ctx, On::Dies, vec![id], "draw a card", true);
                    self.recalc();
                }
            }
            // Dr. Leonard "Bones" McCoy.
            "special: back with a counter if it dies this turn" => {
                if let Some(i) = self.special_perm(ctx, label, "Bring which creature back if it dies this turn?") {
                    let id = self.perms[i].id;
                    self.watch(ctx, On::Dies, vec![id], "return that card at the next end step", true);
                }
            }
            // All Good Things...
            "special: draw two, exile one with it" => {
                self.draw(me, 2);
                if let Some(h) = self.h_discard(me) {
                    let c = self.players[me].hand.remove(h);
                    self.players[me].exile.push(c);
                    if let Some(id) = ctx.src {
                        self.ext.later.exiled.push((id, (me as u8, c)));
                    }
                    let name = &self.players[me].cards[c as usize].name;
                    self.note(|| format!("  P{me} exiles {name} from their hand"));
                }
            }
            "special: 10 life if the exiled cards share a type" => {
                let kinds = T_CREATURE | T_ARTIFACT | T_ENCHANTMENT | T_PLANESWALKER | T_LAND | T_INSTANT | T_SORCERY;
                let mut shared = None;
                for e in self.ext.later.exiled.iter().filter(|e| Some(e.0) == ctx.src) {
                    shared = Some(shared.unwrap_or(kinds) & self.card(e.1).types);
                }
                if shared.is_some_and(|t| t != 0) {
                    self.gain_life(me, 10);
                }
            }
            // Branching Timeline.
            "special: permanents off the top, one card for each land name" => {
                let n = self.land_names(me);
                let top = self.take_top(me, n);
                self.permanents_enter(me, top, true, true);
            }
            // Deep Space 9.
            "special: permanents among the top four" => {
                let top = self.take_top(me, 4);
                self.permanents_enter(me, top, false, false);
            }
            // Captain Benjamin Sisko.
            "special: free spells for your officers" => {
                let mut top = self.take_top(me, 5);
                loop {
                    let officers = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.subtypes.iter().any(|s| s == "officer"))
                        .count();
                    let can: Vec<usize> = (0..top.len())
                        .filter(|&k| {
                            let r = (me as u8, top[k]);
                            let c = self.card(r);
                            !c.is(T_LAND) && c.mv as usize <= officers && self.free_cast_legal(me, r)
                        })
                        .collect();
                    let best = can
                        .iter()
                        .copied()
                        .filter(|&k| self.free_cast_useful(me, (me as u8, top[k])))
                        .max_by_key(|&k| self.card((me as u8, top[k])).mv);
                    let names = || can.iter().map(|&k| self.card((me as u8, top[k])).name.clone()).collect();
                    let at = best.and_then(|b| can.iter().position(|&k| k == b));
                    let Some(k) = self.h_choose(me, "Cast which card for free?", names, at, true) else {
                        break;
                    };
                    let c = top.remove(can[k]);
                    self.cast_foreign(me, (me as u8, c), false);
                    if !self.players[me].alive {
                        return;
                    }
                }
                self.players[me].exile.extend(top);
            }
            // Captain Kathryn Janeway: the creature that entered.
            "special: it explores" => {
                // (The other creature that entered, or Janeway herself.)
                if let Some(id) = ctx.subject.or(ctx.src) {
                    self.explore(me, id);
                }
            }
            // Constable Odo.
            "special: two clues" => {
                self.make_item(me, "clue");
                self.make_item(me, "clue");
            }
            // Dathon, His Heart Open. (A Saga's lore counter tells its next chapter.)
            "special: another counter on an enchantment" => {
                if let Some(i) = self.special_perm(ctx, label, "Another counter on which enchantment?") {
                    let x = &self.perms[i];
                    let (plus, other) = (x.counters > 0, x.other_counters > 0);
                    if plus && (!other || self.h_yes(me, "Another +1/+1 counter?", true)) {
                        self.add_counters(i, 1);
                    } else if other {
                        self.add_other_counters(i, 1);
                    }
                }
            }
            // Deep Space Scan, Live Long and Prosper.
            "special: a card for each land name, and any hand size" => {
                let n = self.land_names(me);
                self.draw(me, n as u32);
                self.ext.later.any_hand |= 1 << (me % 8);
            }
            "special: double your life and your hand" => {
                let life = self.players[me].life;
                self.gain_life(me, life);
                self.lose_life(me, -life);
                self.draw(me, self.players[me].hand.len() as u32);
                self.ext.later.any_hand |= 1 << (me % 8);
            }
            // Ensign Pavel Chekov.
            "special: a land from each opponent's library" => {
                let n = self.land_names(me);
                for o in self.opponents(me) {
                    let mut top = self.take_top(o, n);
                    let lands: Vec<usize> =
                        (0..top.len()).filter(|&k| self.players[o].cards[top[k] as usize].is(T_LAND)).collect();
                    let worth = |k: usize| self.players[o].cards[top[k] as usize].value;
                    let best = (0..lands.len()).max_by(|&a, &b| worth(lands[a]).total_cmp(&worth(lands[b])));
                    let names = || lands.iter().map(|&k| self.players[o].cards[top[k] as usize].name.clone()).collect();
                    if let Some(k) = self.h_choose(me, "You may play which of these lands?", names, best, false) {
                        let c = top.remove(lands[k]);
                        self.may_play_exiled(me, (o as u8, c), self.play_until(me, false, true));
                    }
                    self.players[o].exile.extend(top);
                }
            }
            // First Contact.
            "special: 2 life for your first spell" => {
                if self.ext.later.spells[me % 8] == 1 {
                    self.gain_life(me, 2);
                }
            }
            // Genesis Device. (A bot gives up lands it has tapped, one for each land name it
            // can find that it doesn't have yet.)
            "special: trade lands" => {
                let mine: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| self.perms[i].ctrl as usize == me && self.perms[i].is(T_LAND))
                    .collect();
                let mut new: Vec<&str> = Vec::new();
                for &c in self.players[me].library.iter() {
                    let c = &self.players[me].cards[c as usize];
                    let have = mine.iter().any(|&i| self.perms[i].card.is_some_and(|r| self.card(r).name == c.name));
                    if c.is(T_LAND) && !have && !new.contains(&c.name.as_str()) {
                        new.push(&c.name);
                    }
                }
                let n = new.len();
                let bot: Vec<usize> = mine.iter().copied().filter(|&i| self.perms[i].tapped).take(n).collect();
                let gone = self.h_pick_n(me, &mine, "Sacrifice any number of lands", &bot, 0, mine.len());
                let ids: Vec<u32> = gone.iter().map(|&i| self.perms[i].id).collect();
                self.sacrifice_all(&ids);
                let mut found = Vec::new();
                for _ in 0..ids.len() {
                    let have = |g: &Self, c: u16| {
                        let name = &g.players[me].cards[c as usize].name;
                        found.iter().any(|&f: &u16| &g.players[me].cards[f as usize].name == name)
                            || g.perms.iter().any(|x| {
                                x.ctrl as usize == me && x.card.is_some_and(|r| &g.card(r).name == name)
                            })
                    };
                    let lib = &self.players[me].library;
                    let cands: Vec<usize> =
                        (0..lib.len()).filter(|&k| self.players[me].cards[lib[k] as usize].is(T_LAND)).collect();
                    let best = cands.iter().copied().max_by_key(|&k| !have(self, lib[k]));
                    let Some(k) = self.h_card(me, me, human::Pile::Library, &cands, "Put which land onto the battlefield?", best, true)
                    else {
                        break;
                    };
                    found.push(self.players[me].library.remove(k));
                }
                self.shuffle_library(me);
                self.enter_all(me, &found, true);
            }
            // H.M.S. Bounty, Unlikely Timeship.
            "special: one extra turn" => {
                self.players[me].extra_turns += 1;
                self.note(|| format!("  P{me} takes an extra turn after this one"));
            }
            // Infinite Diversity. (It goes to exile as it finishes resolving: "exile ~".)
            "special: cast copies of an instant or sorcery" => {
                let Some((o, k)) = self.special_card(ctx, label, "Copy which instant or sorcery card?") else {
                    return;
                };
                let c = self.players[o].graveyard.remove(k);
                self.players[o].exile.push(c);
                self.emit(Ev::LeavesGraveyard, o, None);
                let r = (o as u8, c);
                let n = self.count_of(me, ctx.src, "creature types among non-borg creatures you control").unwrap_or(0);
                for _ in 0..n {
                    let useful = self.free_cast_useful(me, r);
                    let prompt = format!("Cast a copy of {} for free?", self.card(r).name);
                    if !self.players[me].alive || !self.free_cast_legal(me, r) || !self.h_yes(me, &prompt, useful) {
                        break;
                    }
                    self.cast_foreign(me, r, true);
                }
            }
            // Khaaaaaaaaaaaannn!, Planetary Bombardment.
            "special: twice x damage" => {
                if let Some(i) = self.special_perm(ctx, label, "Damage which creature?") {
                    let id = self.perms[i].id;
                    self.hurt(ctx, id, 2 * ctx.x.or(self.cur_x).unwrap_or(0));
                }
            }
            "special: 2 damage, or 4 after a death" => {
                if let Some(i) = self.special_perm(ctx, label, "Damage which creature?") {
                    let id = self.perms[i].id;
                    self.hurt(ctx, id, if self.died_this_turn > 0 { 4 } else { 2 });
                }
            }
            // Rules of Acquisition.
            "special: buy a permanent for three cards" => {
                if let Some(i) = self.special_perm(ctx, label, "Gain control of which permanent?") {
                    let o = self.perms[i].ctrl as usize;
                    self.gain_control(i, me as u8, ControlEnds::Never);
                    self.draw(o, 3);
                }
            }
            "special: sell a permanent for three cards" => {
                let o = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true));
                let i = self.special_perm(ctx, label, "Give away which permanent?");
                if let (Some(o), Some(i)) = (o, i) {
                    self.gain_control(i, o as u8, ControlEnds::Never);
                    self.draw(me, 3);
                }
            }
            // Salt Vampire.
            "special: swap a card of an opponent's hand" => {
                let Some(o) = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) else {
                    return;
                };
                let pl = &self.players[o];
                let cands: Vec<usize> =
                    (0..pl.hand.len()).filter(|&h| !pl.cards[pl.hand[h] as usize].is(T_LAND)).collect();
                let worth = |h: usize| pl.cards[pl.hand[h] as usize].value;
                let best = cands.iter().copied().max_by(|&a, &b| worth(a).total_cmp(&worth(b)));
                // (Not a card worse than the one drawn for it.)
                let best = best.filter(|&h| worth(h) >= 1.5);
                if let Some(h) = self.h_card(me, o, human::Pile::Hand, &cands, "Exile which card?", best, true) {
                    let c = self.players[o].hand.remove(h);
                    self.players[o].exile.push(c);
                    let name = &self.players[o].cards[c as usize].name;
                    self.note(|| format!("  P{o} exiles {name} from their hand"));
                    self.draw(o, 1);
                }
            }
            // V'Ger, the Intruder.
            "special: see a hand, draw a card" => {
                if self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)).is_some() {
                    self.draw(me, 1);
                }
            }
            "special: opponents' creatures get -1/-0" => {
                for i in 0..self.perms.len() {
                    if self.perms[i].ctrl as usize != me && self.perms[i].is_creature() {
                        self.until_next_turn(i, -1, 0, me);
                    }
                }
            }
            // Sarek, Federation Ambassador.
            "special: a card for every five creature types" => {
                let n = self.count_of(me, ctx.src, "creature types among non-borg creatures you control").unwrap_or(0);
                let before = self.players[me].drawn_this_turn;
                self.draw(me, (n / 5).max(0) as u32);
                if self.players[me].drawn_this_turn - before >= 3 {
                    let mine: Vec<u32> = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.is_creature())
                        .map(|x| x.id)
                        .collect();
                    for id in mine {
                        if let Some(i) = self.idx(id) {
                            self.add_counters(i, 2);
                        }
                    }
                }
            }
            // Sylvia Tilly, Joy of Discovery.
            "special: a graveyard card for a counter" => {
                let cost = Mana::generic(1);
                let mine = (0..self.perms.len())
                    .filter(|&i| self.perms[i].ctrl as usize == me && self.perms[i].is_creature())
                    .max_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)));
                let yard: Vec<usize> = (0..self.players[me].graveyard.len()).collect();
                if yard.is_empty() || !self.can_pay(me, &cost) {
                    return;
                }
                let worth = |k: usize| self.players[me].cards[self.players[me].graveyard[k] as usize].value;
                let least = yard.iter().copied().min_by(|&a, &b| worth(a).total_cmp(&worth(b)));
                let bot = least.filter(|_| mine.is_some());
                let Some(k) =
                    self.h_card(me, me, human::Pile::Graveyard, &yard, "Pay {1} and exile which card?", bot, true)
                else {
                    return;
                };
                if !self.pay(me, &cost) {
                    return;
                }
                let c = self.players[me].graveyard.remove(k);
                self.players[me].exile.push(c);
                self.emit(Ev::LeavesGraveyard, me, None);
                // (Its target is chosen as that ability goes on the stack: now.)
                let t = crate::abilities::read_target("creature", false);
                let mut cands = self.candidates(ctx, &t, false);
                let mine = mine.filter(|i| cands.contains(i)).or(cands.first().copied());
                let more = self.other_legal_targets(ctx, &t, &cands);
                cands.extend(more);
                if let Some(i) = self.h_pick(me, &cands, "A +1/+1 counter on which creature?", mine, false) {
                    let id = self.perms[i].id;
                    self.when_you_do(ctx, "a +1/+1 counter on that creature", Some(id));
                }
            }
            // Targ Wrangler, The Naked Time.
            "special: a nonland permanent for attacking" => {
                if src.is_some_and(|i| self.perms[i].attacked_turn) {
                    self.each_sacrifices(&[me], |x| !x.is(T_LAND));
                }
            }
            "special: sacrifice a land" => self.each_sacrifices(&[me], |x| x.is(T_LAND)),
            // Dathon and Picard at El-Adrel, The Wrath of Khan.
            "special: opponents sacrifice an artifact or enchantment" => {
                let all = self.opponents(me);
                self.each_sacrifices(&all, |x| !x.is_token() && x.is(T_ARTIFACT | T_ENCHANTMENT));
            }
            "special: opponents sacrifice a nontoken permanent" => {
                let all = self.opponents(me);
                self.each_sacrifices(&all, |x| !x.is_token());
            }
            // Temporal Conqueror.
            "special: a land back, or a treasure" => {
                self.mill(me, 3);
                let pl = &self.players[me];
                let lands: Vec<usize> = (0..pl.graveyard.len())
                    .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(T_LAND))
                    .collect();
                let worth = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                let best = lands.iter().copied().max_by(|&a, &b| worth(a).total_cmp(&worth(b)));
                match self.h_card(me, me, human::Pile::Graveyard, &lands, "Return which land card?", best, false) {
                    Some(k) => {
                        let c = self.players[me].graveyard.remove(k);
                        self.players[me].hand.push(c);
                        self.emit(Ev::LeavesGraveyard, me, None);
                    }
                    None => {
                        self.make_item(me, "treasure");
                    }
                }
            }
            // U.S.S. Discovery, at Black Alert (CR 701.57).
            "special: discover 5" => self.discover(me, 5),
            // Will Riker, First in the Field.
            "special: two lands for the turn" => {
                let (mut lands, mut rest) = (Vec::new(), Vec::new());
                while lands.len() < 2 {
                    let Some(c) = self.players[me].library.pop() else { break };
                    let land = self.players[me].cards[c as usize].is(T_LAND);
                    if land { lands.push(c) } else { rest.push(c) }
                }
                let (ids, _) = self.enter_all(me, &lands, false);
                self.to_bottom_shuffled(me, rest);
                if let Some(&first) = ids.first() {
                    self.ext.later.lands.push((first, ids.clone()));
                    self.watch(ctx, On::YourEndStep, ids, "sacrifice those lands", false);
                }
            }
            // Andromedan Automatons.
            "special: every card of this name" => {
                let Some(name) = ctx.card.map(|c| c.name.clone()) else { return };
                let pl = &self.players[me];
                let mut all: Vec<u16> = Vec::new();
                for k in (0..pl.library.len()).rev() {
                    if pl.cards[pl.library[k] as usize].name == name {
                        all.push(pl.library[k]);
                    }
                }
                if !self.h_yes(me, &format!("Search your library for {name}? ({} there)", all.len()), !all.is_empty()) {
                    return;
                }
                for c in all {
                    if let Some(k) = self.players[me].library.iter().position(|&x| x == c) {
                        self.players[me].library.remove(k);
                        self.players[me].hand.push(c);
                    }
                }
                self.shuffle_library(me);
            }
            // The Measure of a Man.
            "special: exile an artifact or creature with it" => {
                if let Some(i) = self.special_perm(ctx, label, "Exile which artifact or creature?") {
                    let x = &self.perms[i];
                    let card = x.copy_back.as_ref().map_or(x.card, |b| b.card);
                    self.leave(i, Zone::Exile, false);
                    if let (Some(id), Some(r)) = (ctx.src, card) {
                        self.ext.later.exiled.push((id, r));
                    }
                }
            }
            "special: the exiled card back" => {
                let held = std::mem::take(&mut self.ext.later.exiled);
                let (back, rest): (Vec<_>, Vec<_>) = held.into_iter().partition(|e| Some(e.0) == ctx.src);
                self.ext.later.exiled = rest;
                for (_, r) in back {
                    self.return_from_exile(r.0 as usize, r.1, r.0 as usize);
                }
                self.gain_life(me, 2);
            }
            // The Naked Time.
            "special: a basic mountain" => {
                let pl = &self.players[me];
                let k = (0..pl.library.len()).find(|&k| {
                    let c = &pl.cards[pl.library[k] as usize];
                    c.is(T_BASIC) && c.has_subtype("mountain")
                });
                if let Some(k) = k {
                    let c = self.players[me].library.remove(k);
                    self.enter_all(me, &[c], true);
                }
                self.shuffle_library(me);
            }
            "special: counters and haste this turn" => {
                self.watch(ctx, On::CreatureEnters, Vec::new(), "a +1/+1 counter and haste", true);
            }
            // The Wrath of Khan.
            "special: 4 damage, then take it" => {
                if let Some(i) = self.special_perm(ctx, label, "4 damage to which creature?") {
                    let id = self.perms[i].id;
                    self.hurt(ctx, id, 4);
                    self.watch(ctx, On::Combat, vec![id], "take that creature for the turn", true);
                }
            }
            "special: exile a card for a card" => {
                let all: Vec<usize> = (0..self.players[me].hand.len()).collect();
                let bot = ai::discard_choice(self, me).filter(|_| self.players[me].library.len() > 5);
                if let Some(h) = self.h_card(me, me, human::Pile::Hand, &all, "Exile which card to draw one?", bot, true) {
                    let c = self.players[me].hand.remove(h);
                    self.players[me].exile.push(c);
                    self.draw(me, 1);
                }
            }
            // The Inner Light.
            "special: cards for its combat damage" => {
                if let Some(i) = self.special_perm(ctx, label, "Draw cards for which creature's combat damage?") {
                    let id = self.perms[i].id;
                    self.watch(ctx, On::HitsPlayer, vec![id], "draw that many cards", true);
                }
            }
            // Those Old Scientists. (A bot shuffles back its own two best cards.)
            "special: shuffle two graveyard cards away" => {
                let all = self.special_card_choices(me, label);
                let ids = if !self.ext.announcing && self.ext.stored_targets.is_some() {
                    self.take_stored_slot().unwrap_or_default()
                } else {
                    let worth = |&(o, k): &(usize, usize)| {
                        let pl = &self.players[o];
                        if o == me { pl.cards[pl.graveyard[k] as usize].value } else { -1.0 }
                    };
                    let mut best: Vec<usize> = (0..all.len()).filter(|&n| all[n].0 == me).collect();
                    best.sort_by(|&a, &b| worth(&all[b]).total_cmp(&worth(&all[a])));
                    best.truncate(2);
                    let names = all
                        .iter()
                        .map(|&(o, k)| {
                            let pl = &self.players[o];
                            format!("{} (P{o}'s graveyard)", pl.cards[pl.graveyard[k] as usize].name)
                        })
                        .collect();
                    self.h_choose_n(me, "Shuffle up to two cards into their owners' libraries", names, &best, 0, 2)
                        .into_iter()
                        .map(|n| {
                            let (o, k) = all[n];
                            let c = self.players[o].graveyard[k];
                            card_subject(o, c, self.players[o].grave_stamp(c))
                        })
                        .collect()
                };
                if self.ext.announcing {
                    self.ext.announce_out.extend(ids);
                    return;
                }
                let mut owners = Vec::new();
                for id in ids {
                    if let Some((o, k)) = self.card_target_now(id) {
                        let c = self.players[o].graveyard.remove(k);
                        self.players[o].library.push(c);
                        self.emit(Ev::LeavesGraveyard, o, None);
                        if !owners.contains(&o) {
                            owners.push(o);
                        }
                    }
                }
                for o in owners {
                    self.shuffle_library(o);
                }
            }
            // Erica Ortegas, Plucky Pilot.
            "special: a land for the turn" => {
                let pl = &self.players[me];
                let lands: Vec<usize> =
                    (0..pl.hand.len()).filter(|&h| pl.cards[pl.hand[h] as usize].is(T_LAND)).collect();
                let bot = lands.first().copied();
                if let Some(h) = self.h_card(me, me, human::Pile::Hand, &lands, "Put which land onto the battlefield?", bot, true) {
                    let c = self.players[me].hand.remove(h);
                    self.enter_all(me, &[c], false);
                    self.watch(ctx, On::EndStep, Vec::new(), "return a land to its owner's hand", false);
                }
            }
            // Jadzia Dax, Living Legacy.
            "special: mana for its counters" => {
                if let Some(i) = src {
                    let x = &self.perms[i];
                    let n = x.counters.max(0) as i32 + x.other_counters.max(0) as i32 + x.shield as i32 + x.stun as i32;
                    self.players[me].pool += n.clamp(0, 200) as u8;
                    self.note(|| format!("  P{me} adds {n} mana"));
                }
            }
            // Gul Dukat, Colonial Prefect.
            "special: the life they lost again" => {
                let mut lost = 0;
                for o in self.opponents(me) {
                    let n = self.ext.later.life_lost[o % 8];
                    self.lose_life(o, n);
                    lost += n;
                }
                self.gain_life(me, lost);
            }
            // Lwaxana Troi.
            "special: its triggers again while tapped" => {
                let who = self.special_perm(ctx, label, "Whose triggered abilities trigger again?");
                if let (Some(i), Some(me)) = (who, self.src_idx(ctx).filter(|&s| self.perms[s].tapped)) {
                    let pair = (self.perms[me].id, self.perms[i].id);
                    self.ext.later.twice.push(pair);
                }
            }
            // Brad Boimler.
            "special: one more of each counter this turn" => {
                let n = &mut self.ext.later.extra_kinds[me % 8];
                *n = n.saturating_add(1);
            }
            // Peace in Our Time.
            "special: you win the game" => {
                let foes = self.opponents(me);
                if foes.iter().any(|&o| self.players[o].alive && self.cant_lose(o)) {
                    return;
                }
                self.note(|| format!("P{me} wins the game"));
                for o in foes {
                    self.players[o].alive = false;
                }
            }
            // Worf, Honor-Bound Warrior (CR 701.10b: +X/+0, X its power as this resolves).
            "special: double its power" => {
                if let Some(i) = self.src_idx(ctx) {
                    let x = &mut self.perms[i];
                    x.temp_p = stat_add(x.temp_p, x.p as i32);
                    self.recalc();
                }
            }
            // Cantankerous Captain.
            "special: +1/+0, and menace at total power 8" => {
                if let Some(i) = self.special_perm(ctx, label, "Which creature gets +1/+0?") {
                    let id = self.perms[i].id;
                    self.perms[i].temp_p = stat_add(self.perms[i].temp_p, 1);
                    self.recalc();
                    if self.cond_holds(&Cond::TotalPower(8), me, None) {
                        let ts = self.stamp();
                        if let Some(i) = self.idx(id) {
                            self.perms[i].grant_eot(MENACE, ts);
                        }
                        self.recalc();
                    }
                }
            }
            // Common Goal. (A bot uses the smallest force that kills, one creature or two.)
            "special: one or two hit a creature" => {
                let hit = self
                    .special_perm(ctx, label, "Which creature is dealt the damage?")
                    .map(|i| self.perms[i].id);
                // (Announcing, the creature just targeted.)
                let foe = hit
                    .or(self.ext.announce_out.last().copied())
                    .and_then(|id| self.idx(id));
                let Some((_, with, _)) = slot_of(&[crate::abilities::Effect::Rule(label.into())])
                    .and_then(|v| v.get(1).copied())
                else {
                    return;
                };
                let who = self.special_perms(ctx, with, |g| {
                    let Some(i) = foe else { return Vec::new() };
                    let left = (g.perms[i].t - g.perms[i].damage) as i32;
                    let mine = g.candidates(ctx, with, false);
                    let power = |k: usize| g.perms[k].p.max(0) as i32;
                    let mut picks: Vec<Vec<usize>> = mine.iter().map(|&a| vec![a]).collect();
                    for (n, &a) in mine.iter().enumerate() {
                        picks.extend(mine[n + 1..].iter().map(|&b| vec![a, b]));
                    }
                    let total = |v: &Vec<usize>| v.iter().map(|&k| power(k)).sum::<i32>();
                    let kills = picks
                        .iter()
                        .filter(|v| total(v) >= left)
                        .min_by_key(|v| (v.len(), total(v)));
                    let bot = kills
                        .or(picks.iter().max_by_key(|v| total(v)))
                        .cloned()
                        .unwrap_or_default();
                    let most = mine.len().min(2);
                    g.h_pick_n(
                        me,
                        &mine,
                        "Which one or two creatures deal the damage?",
                        &bot,
                        most.min(1),
                        most,
                    )
                });
                let Some(id) = hit else { return };
                let hits: Vec<(u32, i32)> = who
                    .iter()
                    .map(|&k| (self.perms[k].id, self.perms[k].p.max(0) as i32))
                    .collect();
                for (from, n) in hits {
                    let by = Ctx { src: Some(from), ..ctx.clone() };
                    self.hurt(&by, id, n);
                }
            }
            // (`Game::target_ability` chose it as this went on the stack.)
            COUNTER_ABILITY => {
                let mine = |e: &(u32, u32)| Some(e.0) == ctx.src;
                if let Some(k) = self.ext.later.ability_target.iter().rposition(mine) {
                    let (_, id) = self.ext.later.ability_target.remove(k);
                    if self.stack.iter().any(|x| x.id == id) {
                        self.ext.later.countered.push(id);
                        self.note(|| "  the ability is countered".into());
                    }
                }
            }
            // The City on the Edge of Forever.
            super::later::PHASE_OUT => {
                let all = self.perms.iter().filter(|x| x.is(T_ARTIFACT) || x.is_creature()).map(|x| x.id).collect();
                self.phase_out(all);
                if let Some(i) = self.make_token(me, 0, 1, 0, vec!["human".into()]) {
                    self.perms[i].colors = 1;
                    self.perms[i].tok_src = ctx.card_ref;
                    self.after_enter(i);
                }
            }
            "special: a creature token for 5 life" => {
                let mine: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.ctrl as usize == me && x.is_token() && x.is_creature()
                    })
                    .collect();
                let least = mine
                    .iter()
                    .copied()
                    .min_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)));
                if let Some(i) = self.h_pick(me, &mine, "Sacrifice which creature token?", least, false) {
                    self.sacrifice(i);
                    self.gain_life(me, 5);
                }
            }
            BLUFF => self.resolve_bluff(me),
            // Q, Stacking the Deck.
            "special: exile a card to copy" => {
                let mut lib = std::mem::take(&mut self.players[me].library);
                lib.shuffle(&mut self.rng);
                self.players[me].library = lib;
                while let Some(c) = self.players[me].library.pop() {
                    self.players[me].exile.push(c);
                    let card = &self.players[me].cards[c as usize];
                    let land = card.is(T_LAND);
                    if self.log.is_some() {
                        let name = card.name.clone();
                        self.note(|| format!("  P{me} exiles {name}"));
                    }
                    if !land {
                        self.ext.later.copied_from_exile.push((me as u8, c));
                        break;
                    }
                }
            }
            // Gwyndala, the Progeny.
            "special: equipment tokens become copies" => {
                let Some(i) =
                    self.special_perm(ctx, label, "Which Equipment do they become copies of?")
                else {
                    return;
                };
                if self.ext.announcing {
                    return;
                }
                let m = self.perms[i].clone();
                let mine: Vec<u32> = self
                    .perms
                    .iter()
                    .filter(|x| {
                        x.ctrl as usize == me && x.is_token() && x.is(T_EQUIPMENT) && x.id != m.id
                    })
                    .map(|x| x.id)
                    .collect();
                for id in mine {
                    let Some(k) = self.idx(id) else { continue };
                    match m.card {
                        Some(r) => self.become_copy(k, r, m.transformed, CopyEnds::Cleanup, false),
                        // (An Equipment token that copies no card.)
                        None => self.become_item_copy(k, &m, CopyEnds::Cleanup),
                    }
                }
            }
            // Worf, Intelligence Contractor.
            "special: borrow a small creature of each opponent" => {
                let Some((small, _)) = held_target(label) else {
                    return;
                };
                let taken = self.special_perms(ctx, small, |g| {
                    let all = g.candidates(ctx, small, true);
                    let mut out = Vec::new();
                    for o in g.opponents(me) {
                        let cands: Vec<usize> = all
                            .iter()
                            .copied()
                            .filter(|&i| g.perms[i].ctrl as usize == o)
                            .collect();
                        let best = cands
                            .iter()
                            .copied()
                            .max_by(|&a, &b| ai::perm_value(g, a).total_cmp(&ai::perm_value(g, b)));
                        let prompt = format!("Take which of P{o}'s creatures for the turn?");
                        out.extend(g.h_pick(me, &cands, &prompt, best, true));
                    }
                    out
                });
                let taken: Vec<u32> = taken.into_iter().map(|i| self.perms[i].id).collect();
                let ends = ControlEnds::Cleanup { player: None, skip: false };
                for id in &taken {
                    if let Some(i) = self.idx(*id) {
                        self.gain_control(i, me as u8, ends);
                    }
                }
                let ts = self.stamp();
                for id in taken {
                    if let Some(i) = self.idx(id) {
                        let x = &mut self.perms[i];
                        x.tapped = false;
                        x.grant_eot(HASTE, ts);
                        x.add_types_eot(0, &["warrior".into()]);
                    }
                }
                self.recalc();
            }
            // Combadge: the copy of a permanent spell enters as a token (CR 608.3f).
            "special: a copy of this permanent spell" => {
                if let Some(r) = ctx.card_ref {
                    self.enter_token_copy(me, r);
                }
            }
            // Replicator.
            "special: another of a token" => {
                let Some(i) = self.special_perm(ctx, label, "Copy which token?") else { return };
                if self.ext.announcing {
                    return;
                }
                let m = self.perms[i].clone();
                let kind = match m.tok {
                    Tok::Treasure => Some("treasure"),
                    Tok::Food => Some("food"),
                    Tok::Clue => Some("clue"),
                    Tok::Map => Some("map"),
                    Tok::Blood => Some("blood"),
                    Tok::Heartwood => Some("heartwood"),
                    Tok::Lotus => Some("lotus"),
                    Tok::NewPlanet => Some("planet"),
                    _ => None,
                };
                for _ in 0..self.tokens_made(me, 1, m.is(T_CREATURE)) {
                    if let Some(kind) = kind {
                        self.make_item_tapped(me, kind, true);
                    } else if let Some(r) = m.card {
                        if let Some(k) = self.enter_token_copy(me, r) {
                            self.perms[k].tapped = true;
                        }
                    } else if let Some(k) = self.make_token(me, m.base_p as i32, m.base_t as i32, m.kw, m.subtypes.clone()) {
                        let x = &mut self.perms[k];
                        (x.tok_src, x.colors, x.types, x.tapped) = (m.tok_src, m.colors, m.types, true);
                        self.after_enter(k);
                    }
                }
            }
            // Impossible Choice.
            "special: destroy it for two officers" => {
                if let Some(i) = self.special_perm(ctx, label, "Destroy which creature?") {
                    let o = self.perms[i].ctrl as usize;
                    self.destroy(i);
                    for _ in 0..self.tokens_made(o, 2, true) {
                        if let Some(t) = self.make_token(o, 1, 1, 0, vec!["officer".into()]) {
                            self.perms[t].colors = 1 << 3;
                            self.after_enter(t);
                        }
                    }
                }
            }
            // Federation Field Medic.
            "special: a card for a counter" => {
                if self.perms.iter().any(|x| x.ctrl as usize == me && x.has_counters()) {
                    self.draw(me, 1);
                }
            }
            // De-evolve.
            "special: exile what it enchants" => {
                let host = src.and_then(|i| self.perms[i].attached).and_then(|h| self.idx(h));
                if let Some(i) = host {
                    self.leave(i, Zone::Exile, false);
                }
            }
            // D'Ghor Bloodletter.
            "special: the others get -1/-1" => {
                for i in (0..self.perms.len()).filter(|&i| Some(i) != src) {
                    if self.perms[i].is_creature() {
                        let x = &mut self.perms[i];
                        x.temp_p = stat_add(x.temp_p, -1);
                        x.temp_t = stat_add(x.temp_t, -1);
                    }
                }
                self.recalc();
            }
            // Khan, Despot by Design.
            "special: 1 damage to opponents and their creatures" => {
                let foes = self.opponents(me);
                let theirs: Vec<u32> = self
                    .perms
                    .iter()
                    .filter(|x| foes.contains(&(x.ctrl as usize)) && x.is_creature())
                    .map(|x| x.id)
                    .collect();
                for o in foes {
                    self.hurt_player(ctx, o, 1);
                }
                for id in theirs {
                    self.hurt(ctx, id, 1);
                }
            }
            // The Unicomplex.
            "special: a creature card on top" => {
                if let Some((o, k)) = self.special_card(ctx, label, "Put which creature card on top of your library?") {
                    let c = self.players[o].graveyard.remove(k);
                    self.players[o].library.push(c);
                    self.emit(Ev::LeavesGraveyard, o, None);
                }
            }
            // Test of Courage.
            "special: exile a graveyard card, 2 life" => {
                if let Some((o, k)) = self.special_card(ctx, label, "Exile which card?") {
                    let c = self.players[o].graveyard.remove(k);
                    self.players[o].exile.push(c);
                    self.emit(Ev::LeavesGraveyard, o, None);
                    self.gain_life(me, 2);
                }
            }
            // Guidance Failure. (A bot whose permanent it is wants it back on top.)
            "special: into its owner's library" => {
                if let Some(i) = self.special_perm(ctx, label, "Which creature or Spacecraft?") {
                    let o = self.perms[i].owner as usize;
                    let name = self.perm_name(&self.perms[i]);
                    let top = self.h_yes(o, &format!("Put {name} on top of your library? (Otherwise on the bottom.)"), true);
                    self.leave(i, Zone::Library(top), false);
                }
            }
            // Engineered Explosives: the counters it had as it was sacrificed.
            "special: destroy each of that mana value" => {
                let n = src.map(|i| self.perms[i].other_counters).or_else(|| ctx.snap.as_ref().map(|s| s.other_counters));
                let ids: Vec<u32> = self
                    .perms
                    .iter()
                    .filter(|x| !x.is(T_LAND) && Some(ai::perm_mv(self, x) as i16) == n)
                    .map(|x| x.id)
                    .collect();
                self.destroy_all(&ids);
            }
            // Wesley Crusher.
            "special: a player draws two, then discards two" => {
                if let Some(o) = self.player_target(ctx, |g| g.h_choose_any_player(me, me)) {
                    self.draw(o, 2);
                    for _ in 0..2 {
                        if !self.players[o].hand.is_empty() {
                            self.discard(o);
                        }
                    }
                }
            }
            // Zero, Incorporeal Sensate.
            "special: a card from their hand costs {2} more" => {
                let Some(o) = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) else {
                    return;
                };
                let pl = &self.players[o];
                let of = |h: usize| &pl.cards[pl.hand[h] as usize];
                let can: Vec<usize> = (0..pl.hand.len()).filter(|&h| !of(h).is(T_LAND)).collect();
                let best = (0..can.len()).max_by(|&a, &b| of(can[a]).value.total_cmp(&of(can[b]).value));
                let names = || can.iter().map(|&h| of(h).name.clone()).collect();
                if let Some(k) = self.h_choose(me, "Exile which card from their hand? (or none)", names, best, true) {
                    let c = self.players[o].hand.remove(can[k]);
                    self.may_play_exiled(o, (o as u8, c), (u32::MAX, o as u8));
                    self.ext.later.taxed.push((o as u8, c));
                }
            }
            // Vulcan Mind-Meld.
            "special: trade cards from your libraries" => {
                let Some(o) = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) else {
                    return;
                };
                for (whose, plays, n) in [(me, o, 1), (o, me, 2)] {
                    for c in self.take_top(whose, n) {
                        let r = (whose as u8, c);
                        self.may_play_exiled(plays, r, (u32::MAX, plays as u8));
                        self.ext.later.any_mana.push(r);
                    }
                }
            }
            // Test of Identity.
            "special: discard one, draw two" => {
                if !self.players[me].hand.is_empty() {
                    self.discard(me);
                    self.draw(me, 2);
                }
            }
            // Test of Conviction.
            "special: they draw one, you draw two" => {
                if let Some(o) = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) {
                    self.draw(o, 1);
                    self.draw(me, 2);
                }
            }
            // Death Is Irrelevant.
            "special: assimilate from a graveyard" => {
                if let Some((o, k)) = self.special_card(ctx, label, "Assimilate which creature card?") {
                    let c = self.players[o].graveyard.remove(k);
                    self.players[o].exile.push(c);
                    self.emit(Ev::LeavesGraveyard, o, None);
                    self.assimilate(me, (o as u8, c));
                }
            }
            // Borg Cube.
            "special: assimilate what it exiled, or exile a creature" => {
                let all: Vec<CardRef> = self
                    .ext
                    .later
                    .exiled
                    .iter()
                    .filter(|e| Some(e.0) == ctx.src && self.players[e.1 .0 as usize].exile.contains(&e.1 .1))
                    .map(|e| e.1)
                    .collect();
                let best = (0..all.len()).max_by(|&a, &b| self.card(all[a]).value.total_cmp(&self.card(all[b]).value));
                let names = || all.iter().map(|&r| self.card(r).name.clone()).collect();
                if let Some(k) = self.h_choose(me, "Assimilate which card?", names, best, false) {
                    let r = all[k];
                    self.ext.later.exiled.retain(|e| !(Some(e.0) == ctx.src && e.1 == r));
                    self.assimilate(me, r);
                } else if let Some(i) = self.special_perm(ctx, label, "Exile which creature?") {
                    let x = &self.perms[i];
                    let card = x.copy_back.as_ref().map_or(x.card, |b| b.card).filter(|_| !x.is_token());
                    self.leave(i, Zone::Exile, false);
                    if let (Some(id), Some(r)) = (ctx.src, card) {
                        self.ext.later.exiled.push((id, r));
                    }
                }
            }
            // Shields Up!
            "special: shields up" => {
                let Some(i) = self.special_perm(ctx, label, "Shield which artifact or creature?") else { return };
                if self.ext.announcing {
                    return;
                }
                let ts = self.stamp();
                self.perms[i].grant_eot(HEXPROOF | INDESTRUCTIBLE, ts);
                if self.perms[i].is_creature() {
                    self.add_counters(i, 1);
                }
                self.recalc();
            }
            // I'm a Doctor, Not a . . .
            "special: a counter, untap, a doctor" => {
                let Some(i) = self.special_perm(ctx, label, "Help which creature?") else { return };
                if self.ext.announcing {
                    return;
                }
                let id = self.perms[i].id;
                self.add_counters(i, 1);
                if let Some(i) = self.idx(id) {
                    if self.perms[i].tapped {
                        self.perms[i].tapped = false;
                        self.emit(Ev::Untapped, me, Some(id));
                    }
                }
                if let Some(i) = self.idx(id) {
                    self.perms[i].temp_p = stat_add(self.perms[i].temp_p, 1);
                    self.perms[i].temp_t = stat_add(self.perms[i].temp_t, 1);
                    self.becomes_eot(i, "doctor");
                }
                self.recalc();
            }
            // The Needs of the Many. (It exiles itself: "exile ~".)
            "special: you and yours are safe this turn" => {
                let ts = self.stamp();
                for i in 0..self.perms.len() {
                    if self.perms[i].ctrl as usize == me && self.perms[i].is_creature() {
                        self.perms[i].grant_eot(HEXPROOF | INDESTRUCTIBLE, ts);
                    }
                }
                self.ext.later.shielded |= 1 << (me % 8);
                self.recalc();
            }
            // Hoshi Sato, Exolinguist.
            "special: the best of a card for each creature type" => {
                let n = self.count_of(me, ctx.src, "creature types among non-borg creatures you control").unwrap_or(0);
                let mut top = self.take_top(me, n.max(0) as usize);
                let worth = |k: usize| self.players[me].cards[top[k] as usize].value;
                let best = (0..top.len()).max_by(|&a, &b| worth(a).total_cmp(&worth(b)));
                let names = || top.iter().map(|&c| self.players[me].cards[c as usize].name.clone()).collect();
                if let Some(k) = self.h_choose(me, "Put which card into your hand?", names, best, false) {
                    let c = top.remove(k);
                    self.players[me].hand.push(c);
                }
                self.to_bottom_shuffled(me, top);
            }
            // U.S.S. Enterprise-D, Galaxy-Class.
            "special: the top card for this turn" => {
                if let Some(c) = self.players[me].library.pop() {
                    self.may_play_exiled(me, (me as u8, c), self.play_until(me, false, false));
                }
            }
            // Captain Jean-Luc Picard.
            "special: a spacecraft with seven counters" => {
                let pl = &self.players[me];
                let ships: Vec<usize> = (0..pl.library.len())
                    .filter(|&k| pl.cards[pl.library[k] as usize].has_subtype("spacecraft"))
                    .collect();
                let worth = |k: usize| pl.cards[pl.library[k] as usize].value;
                let best = ships.iter().copied().max_by(|&a, &b| worth(a).total_cmp(&worth(b)));
                if let Some(k) = self.h_card(me, me, human::Pile::Library, &ships, "Put which Spacecraft onto the battlefield?", best, true) {
                    let c = self.players[me].library.remove(k);
                    self.ext.later.entering_charge = 7;
                    self.enter_all(me, &[c], false);
                    self.ext.later.entering_charge = 0;
                }
                self.shuffle_library(me);
            }
            "special: static" => {}
            _ => self.special_mbc(ctx, label),
        }
    }
}
