//! Cards of the Mystery Booster: Commander Edition (MBC) and of the Nauctis (NAU) and Darkhold
//! Destiny (MDD) previews whose rules are their own: added to `special`, `later` and
//! `restate`. Nothing here is touched in a game without such a card (`Later::on`).

use super::ai;
use super::compile::*;
use super::later::On;
use super::resolve::Ctx;
use super::special::{sp, Aim, Special};
use super::state::*;

/// See `special::SPECIALS`.
pub const SPECIALS: &[Special] = &[
    // ---- What is conjured, or made a token of
    sp("conjure a card named mox ruby into your hand. this ability triggers only once", "special: conjures a card into the hand, once", Aim::None, 2.5),
    sp("conjure a card named mox emerald into your hand. this ability triggers only once", "special: conjures a card into the hand, once", Aim::None, 2.5),
    sp("conjure a card named mox pearl into your hand. this ability triggers only once", "special: conjures a card into the hand, once", Aim::None, 2.5),
    sp("conjure a card named mox sapphire into your hand. this ability triggers only once", "special: conjures a card into the hand, once", Aim::None, 2.5),
    sp("conjure a card named mox jet into your hand. this ability triggers only once", "special: conjures a card into the hand, once", Aim::None, 2.5),
    sp("conjure four cards named fblthp, the lost into your library, then shuffle. draw a card", "special: conjures four into the library, a card", Aim::None, 2.0),
    sp("conjure the power nine into your library, then shuffle", "special: conjures into the library", Aim::None, 3.0),
    sp("for each creature your opponents control, conjure a card named stab wound onto the battlefield attached to that creature", "special: conjures a stab wound on each", Aim::None, 5.0),
    sp("create a food token. if two or more nonland permanents entered the battlefield under your control this turn, instead conjure a card named food fight onto the battlefield", "special: a food, or a food fight", Aim::None, 1.0),
    sp("you may forage. when you do, conjure a card named chitterspitter onto the battlefield", "special: forage for a chitterspitter", Aim::None, 2.0),
    sp("you may sacrifice a token. if you do, put an acorn counter on each permanent you control named chitterspitter", "special: a token for acorn counters", Aim::None, 1.0),
    sp("you may sacrifice a token. if you do, put an acorn counter on ~", "special: a token for an acorn counter", Aim::None, 0.8),
    sp("create an akroma, angel of wrath token", "special: tokens of a named card", Aim::None, 6.0),
    sp("create a lord of the pit token", "special: tokens of a named card", Aim::None, 5.0),
    sp("create a giant badger token", "special: tokens of a named card", Aim::None, 1.4),
    sp("create ten scryb sprites tokens", "special: tokens of a named card", Aim::None, 7.0),
    sp("create a black lotus token", "special: tokens of a named card", Aim::None, 3.0),
    sp("create a ~'s ban token", "special: tokens of a named card", Aim::None, 3.0),
    sp("create two tapped powerstone tokens", "special: tokens of a named card", Aim::None, 2.0),
    sp("create a 1/1 white cat creature token with \"{t}: put a loyalty counter on each planeswalker you control.\"", "special: tokens of a named card", Aim::None, 2.0),
    sp("target opponent creates a tapped baneslayer angel token. the token is goaded for the rest of the game", "special: a goaded baneslayer angel for an opponent", Aim::Player, -1.0),
    sp("sacrifice a creature other than ~. if you can't, ~ deals 7 damage to you", "special: another creature, or 7 damage to you", Aim::None, -1.5),
    sp("each player shuffles their hand and graveyard into their library, then draws seven cards", "special: everyone's hand and graveyard anew", Aim::None, 3.0),
    sp("draw a card. if it entered from your library or was cast from your library, draw two cards instead", "special: a card, or two from the library", Aim::None, 1.2),
    sp("shuffle ~ into its owner's library", "special: into its owner's library, shuffled", Aim::None, 0.2),
    sp("solve ~", "special: the case is solved", Aim::None, 1.0),
    // ---- Mystery Booster: Commander Edition, by colour
    sp("untap x target artifacts", "special: x loyalty to untap artifacts", Aim::Perm("artifact", false), 1.0),
    sp("you may sacrifice a creature. if you do, add {b}{b}{b}", "special: a creature for three black mana", Aim::None, 0.6),
    sp("mill three cards. put all permanent cards from among them into your hand", "special: permanents among three milled", Aim::None, 2.5),
    sp("draw a card. you may put a permanent card with mana value 4 or less from your hand onto the battlefield", "special: a card, and a permanent from the hand", Aim::None, 3.0),
    sp("put target creature card with mana value x from your graveyard onto the battlefield with a finality counter on it", "special: a creature of mana value x back", Aim::Card, 2.5),
    sp("another target creature perpetually gains lifelink", "special: lifelink for good", Aim::Perm("creature", false), 1.0),
    sp("until end of turn, creatures you control have base power and toughness 8/8 and gain trample", "special: your creatures are 8/8 with trample", Aim::None, 6.0),
    sp("you may untap it and remove it from combat", "special: out of combat, untapped", Aim::None, 1.5),
    sp("put a number of +1/+1 counters equal to that artifact's mana value on ~", "special: a counter for each mana of its value", Aim::None, 1.0),
    sp("put a shadow counter on another target creature", "special: a shadow counter", Aim::Perm("creature", false), 1.5),
    sp("create a 1/1 white soldier creature token for each plains you control. draw a card for each island you control. each opponent loses 1 life for each swamp you control. put a +1/+1 counter on ~ for each mountain you control. you gain 1 life for each forest you control", "special: something for each basic land type", Aim::None, 4.0),
    sp("double its power and toughness until end of turn", "special: twice as large this turn", Aim::None, 3.0),
    sp("draw three cards, then put two cards from your hand on top of your library in any order", "special: brainstorm", Aim::None, 2.0),
    sp("counter that spell. create a number of 1/1 blue merfolk creature tokens equal to the amount of mana spent to cast that spell", "special: merfolk instead of the spell", Aim::None, 2.0),
    sp("any number of target players each mill x cards, where x is twice the number of crabs, lobsters, nautiluses, starfish, and/or trilobites you control", "special: target players mill for each crab", Aim::Player, 1.5),
    sp("put a tide counter on ~. then if there are four or more tide counters on ~, remove them", "special: the tide rises or falls", Aim::None, 1.0),
    sp("create two tokens that are copies of that creature, except they're 2/2 and they aren't legendary", "special: two 2/2 copies of the dead", Aim::None, 4.0),
    sp("they mill that many cards. then for each opponent, put a creature card from that player's graveyard that was put there from their library this turn onto the battlefield under your control", "special: mills, and takes a creature from each", Aim::None, 5.0),
    sp("target opponent may draw four cards. if they do, look at that player's hand and you may cast a spell from their hand without paying its mana cost. if they don't, put two +1/+1 counters on ~", "special: four cards for a spell of theirs, or two counters", Aim::Player, 2.0),
    sp("they may discard their hand. if they do, they draw seven cards and get a contract counter. for as long as they have a contract counter, when they lose the game, for each artifact and creature they controlled, create a token that's a copy of it", "special: a contract for seven cards", Aim::None, 1.0),
    sp("for each opponent, put an odor counter on up to one target creature that player controls without an odor counter on it. each of those creatures has \"at the beginning of your upkeep, you lose 2 life\" for as long as it has an odor counter on it", "special: an odor counter for each opponent", Aim::Perm("creature an opponent controls", true), 2.0),
    sp("each opponent exiles the top two cards of their library. until end of turn, you may play those cards without paying their mana costs", "special: their top two cards, free this turn", Aim::None, 6.0),
    sp("sacrifice him unless you sacrifice three creatures, pay 3 life, and have target opponent draw three cards", "special: him or three creatures, 3 life and three cards", Aim::Player, 0.5),
    sp("discover x, where x is the amount of mana spent to cast ~", "special: discover the mana spent", Aim::None, 3.0),
    sp("you may copy that spell. do this only once each turn", "special: may copy the permanent spell once a turn", Aim::None, 3.0),
    sp("you may copy it. if you do, choose an opponent to also copy it", "special: demonstrate", Aim::None, 3.0),
    sp("create a legendary black aura curse enchantment token named ~'s curse attached to target opponent. the token has enchant player and \"if enchanted player would lose life, they lose twice that much life instead.\"", "special: a curse on an opponent", Aim::Player, 3.0),
    sp("that player exiles that many cards from the top of their library. you may play those cards this turn", "special: their top cards, for this turn", Aim::None, 3.0),
    sp("each player may create a tapped land token named sanctum with \"{t}: add one mana of any color.\" each opponent who does can't attack you during their next turn", "special: a sanctum for each player who wants one", Aim::None, 2.5),
    sp("creatures you control get +1/+0 until end of turn for each creature you control with first strike or double strike", "special: +1/+0 for each first or double striker", Aim::None, 2.0),
    sp("exile the top three cards of your library. each opponent secretly chooses a number 0 or greater. then those numbers are revealed. choose an opponent with the highest number. ~ deals that much damage to them, then they may cast a spell from among those cards without paying its mana cost. you put a card from among them that wasn't cast this way into your hand", "special: three cards, one for the highest number", Aim::None, 2.5),
    sp("exile up to one target instant or sorcery card with mana value 1 from your graveyard. if a card is exiled this way, that creature gains \"whenever ~ deals combat damage to a player, copy the exiled card. you may cast the copy without paying its mana cost.\"", "special: exiles a one-mana spell for a creature", Aim::Card, 1.5),
    sp("you become the monarch", "special: you become the monarch", Aim::None, 2.0),
    sp("create a 2/1 red goblin creature token with haste. then if you're the monarch, for each creature token you control, create a token that's a copy of it", "special: a goblin, and the monarch's tokens copied", Aim::None, 4.0),
    sp("add one mana of any color. when you spend this mana to cast an aura spell this turn, create a 1/1 red gremlin creature token", "special: a mana, and a gremlin for an aura", Aim::None, 1.0),
    sp("discard your hand, then draw cards equal to twice the number of auras you control. for each aura attached to you, attach it to an opponent of your choice", "special: a new hand by the auras", Aim::None, 1.0),
    sp("you may have the value of x become 5. do this only once each turn", "special: x becomes 5", Aim::None, 2.0),
    sp("each opponent exiles the top card of their library", "special: their top cards exiled", Aim::None, 0.3),
    sp("you may play those cards until the end of your next turn. mana of any type can be spent to cast spells this way", "special: play what was exiled from a library", Aim::None, 2.0),
    sp("charge ~ with the mana spent", "special: a charge of the mana spent", Aim::None, 0.4),
    sp("manifest the top card of your library", "special: manifests the top card", Aim::None, 1.6),
    sp("it can't be blocked this combat", "special: can't be blocked this combat", Aim::None, 1.0),
    // ---- Nauctis
    sp(
        "you may search your library for up to two creature cards with power 2 or less, reveal them, put them into your hand, then shuffle",
        "special: two small creature cards",
        Aim::None,
        3.0,
    ),
    sp(
        "copy it, except the copy is a 1/1 fish creature in addition to its other types",
        "special: a fish copy of the spell",
        Aim::None,
        2.0,
    ),
    sp(
        "you may exile one of them from your graveyard. if you do, put that card onto the battlefield tapped at the beginning of the next end step",
        "special: a discarded land for later",
        Aim::None,
        1.5,
    ),
    // ---- Darkhold Destiny
    sp(
        "put a sin counter on ~. draw a card for each sin counter on it, then you lose 1 life for each card in your hand",
        "special: sin counters, cards and life",
        Aim::None,
        2.5,
    ),
    sp(
        "each player's life total becomes the lowest life total among all players",
        "special: everyone at the lowest life total",
        Aim::None,
        3.0,
    ),
    sp(
        "you may create that many tapped 2/2 black zombie creature tokens. do this only once each turn",
        "special: a zombie for each life lost",
        Aim::None,
        4.0,
    ),
    sp(
        "choose up to five {p} worth of modes. you may choose the same mode more than once. {p} — target creature gets +1/+0 and gains deathtouch until end of turn. {p}{p} — if target creature dies this turn, it comes back tapped under its owner's control. {p}{p}{p} — destroy each non-zombie creature with power 3 or less",
        "special: five pawprints of hela's modes",
        Aim::Perm("creature", false),
        4.0,
    ),
    sp("you may transform ~", "special: may transform", Aim::None, 1.0),
    sp(
        "exile cards from the top of your library until you exile a nonland card. you may play those cards this turn",
        "special: play all down to a nonland card",
        Aim::None,
        1.6,
    ),
];

/// A face-down permanent, as what a manifested card becomes a copy of (CR 708.2a).
const FACE_DOWN: &str = "Manifested Creature";

const POWER_NINE: &[&str] = &[
    "Black Lotus", "Mox Pearl", "Mox Sapphire", "Mox Jet", "Mox Ruby", "Mox Emerald", "Ancestral Recall", "Time Walk", "Timetwister",
];

/// What a card's text conjures or makes a token of, a card of `mbc_made.json`.
const MAKES: &[(&str, &[&str])] = &[
    ("conjure the power nine", POWER_NINE),
    ("conjure a card named mox ruby", &["Mox Ruby"]),
    ("conjure a card named mox emerald", &["Mox Emerald"]),
    ("conjure a card named mox pearl", &["Mox Pearl"]),
    ("conjure a card named mox sapphire", &["Mox Sapphire"]),
    ("conjure a card named mox jet", &["Mox Jet"]),
    ("conjure four cards named fblthp, the lost", &["Fblthp, the Lost"]),
    ("conjure a card named stab wound", &["Stab Wound"]),
    ("conjure a card named food fight", &["Food Fight"]),
    ("conjure a card named chitterspitter", &["Chitterspitter"]),
    ("create an akroma, angel of wrath token", &["Akroma, Angel of Wrath"]),
    ("creates a tapped baneslayer angel token", &["Baneslayer Angel"]),
    ("create a lord of the pit token", &["Lord of the Pit"]),
    ("create a giant badger token", &["Giant Badger"]),
    ("create ten scryb sprites tokens", &["Scryb Sprites"]),
    ("create a black lotus token", &["Black Lotus"]),
    ("create a ~'s ban token", &["Feroz's Ban"]),
    ("white cat creature token with \"{t}: put a loyalty counter", &["Cat"]),
    ("tapped powerstone tokens", &["Powerstone"]),
    ("land token named sanctum", &["Sanctum"]),
    ("named ~'s curse", &["Selenia's Curse"]),
    ("manifest the top card", &[FACE_DOWN]),
];

pub fn makes_of(text: &str) -> Vec<&'static str> {
    MAKES.iter().filter(|m| text.contains(m.0)).flat_map(|m| m.1.iter().copied()).collect()
}

/// "Protection from Demons and from Dragons": the creature types ("demon", "dragon").
pub fn protected_from(kw: &[String]) -> Vec<String> {
    kw.iter()
        .filter_map(|k| k.strip_prefix("protection from "))
        .flat_map(|k| k.split(" and from "))
        .filter(|w| ["demons", "dragons", "angels", "archons"].contains(w))
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

/// Those cards, compiled once.
pub(crate) fn made() -> &'static [SimCard] {
    static MADE: std::sync::OnceLock<Vec<SimCard>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let cards: Vec<crate::card::Card> =
            serde_json::from_str(include_str!("mbc_made.json")).expect("mbc_made.json");
        let sim = |c: &crate::card::Card| {
            let mut s = compile(c);
            s.made = true;
            // (Tokens without a mana cost.)
            s.colors |= match c.name.as_str() {
                "Cat" => 1,
                "Selenia's Curse" => 1 << 2,
                _ => 0,
            };
            s
        };
        cards.iter().map(sim).collect()
    })
}

/// Adds to a deck's cards what they conjure or make tokens of: in no zone until then.
pub fn add_made(cards: &mut Vec<SimCard>) {
    if cards.iter().all(|c| c.makes.is_empty()) {
        return;
    }
    for k in 0..cards.len() {
        for name in cards[k].makes.clone() {
            if !cards.iter().any(|c| c.made && c.name == name) {
                cards.extend(made().iter().find(|c| c.name == name).cloned());
            }
        }
    }
}

/// See `special::STATICS`.
pub const STATICS: &[&str] = &[
    YUME,
    FLITWING,
    JANDOR,
    OPEN,
    SMILE,
    LIVING,
    JABS,
    ENGINES,
    "~ has shadow",
    TWICE_LIFE,
    VENSER,
    "if enchanted player would lose life, they lose twice that much life instead",
    DRYADS,
    TIDES,
    "~ can't attack or block",
    PREVENTS,
    MUCKSLINGERS,
    "creature spells you control and creature cards you own in any zone other than the battlefield or the stack get +3/+3",
    MONOCOLORED,
    NEPHILIM,
    "creature spells cost {2} more to cast",
    "~ costs {x} less to cast, where x is your devotion to blue",
    "~ costs {1} less to cast for each permanent card in your graveyard",
];

/// Yume (assist, CR 702.132).
const YUME: &str = "the first spell you cast during each of your turns has assist, and another player who helps to cast it draws a card with you";
const FLITWING: &str = "if you would create one or more tokens, you may create that many clue tokens instead";
/// Jandor: Mounts and saddle (CR 702.171).
const JANDOR: &str = "each beast, camel, horse, elephant, and wolf creature you control is a mount in addition to its other types and has saddle 2";
const MOUNTS: &[&str] = &["beast", "camel", "horse", "elephant", "wolf"];
/// Sash and Waistcoat.
const OPEN: &str = "any player may activate ~'s ability";
/// Dragon's Smile.
const LIVING: &str = "each equipment you control has living weapon";
const SMILE: &str = "once during each of your turns, you may pay {0} rather than pay the mana cost for a spell you cast from exile";
/// Jabs.
const JABS: &str = "if a triggered ability of a permanent you control but don't own triggers, that ability triggers an additional time";
/// "Start your engines!" (CR 702.179).
const ENGINES: &str = "~ starts its controller's engines";
/// Selenia.
const TWICE_LIFE: &str = "if you would gain life, you gain twice that much life instead";
/// Venser.
const VENSER: &str = "each nontoken creature you control that wasn't cast from your hand enters with two additional +1/+1 counters on it";
/// Autumn Willow ("whenever you tap a land creature for mana, add an additional {G}").
const DRYADS: &str = "land creatures you tap for mana make an additional {g}";
/// Rikala ("whenever you tap an Island for mana, if there are three or more ...").
const TIDES: &str = "islands you tap for mana make an additional {u} while there are three or more tide counters on ~";
/// Istvan.
const PREVENTS: &str = "prevent all damage that would be dealt to ~ by creatures";
const NEPHILIM: &str = "nephilim you control get +1/+1 for each other nephilim you control";
/// The Muckslinger Gang.
const MUCKSLINGERS: &str = "each other creature you control gets +3/+3 as long as it's not attacking or blocking";
/// Nephilim Epochal.
const MONOCOLORED: &str = "nephilim you control can't be blocked by monocolored creatures";

/// See `later::LATERS`.
pub const LATERS: &[&str] = &["put that exiled land onto the battlefield tapped", "conjure a chitterspitter", ODOR, MASSIMO, ASSISTED, GREMLIN, GERM];
/// Olinda's creatures say so.
const ASSISTED: &str = "you and that player each draw a card";
/// An Equipment's living weapon.
const GERM: &str = "create a 0/0 black phyrexian germ, then attach ~ to it";
const GREMLIN: &str = "create a 1/1 red gremlin";
const MASSIMO: &str = "cast a copy of the exiled card";
const ODOR: &str = "you lose 2 life for the odor";

/// See `later::CONDS`.
pub const CONDS: &[&str] = &[
    "eight or more permanent cards in your graveyard",
    "you've sacrificed two or more permanents this turn",
    "you gained 4 or more life this turn",
    "~ is solved",
    "you control a legendary homunculus",
    "you have max speed",
];

/// See `restate::STEPS`.
pub const STEPS: &[(&str, &str)] = &[
    ("you may copy it. if you do, choose an opponent to also copy it.", "you may copy it. if you do, choose an opponent to also copy it."),
    // (Whole, as `special` plays them.)
    (GOBLINS, GOBLINS),
    (
        "add one mana of any color. when you spend this mana to cast an aura spell this turn, create a 1/1 red gremlin creature token.",
        "add one mana of any color. when you spend this mana to cast an aura spell this turn, create a 1/1 red gremlin creature token.",
    ),
    (
        "discard your hand, then draw cards equal to twice the number of auras you control. for each aura attached to you, attach it to an opponent of your choice.",
        "discard your hand, then draw cards equal to twice the number of auras you control. for each aura attached to you, attach it to an opponent of your choice.",
    ),
    (
        "you may play those cards until the end of your next turn. mana of any type can be spent to cast spells this way.",
        "you may play those cards until the end of your next turn. mana of any type can be spent to cast spells this way.",
    ),
    (
        "draw a card. if it entered from your library or was cast from your library, draw two cards instead.",
        "draw a card. if it entered from your library or was cast from your library, draw two cards instead.",
    ),
    (
        "create a food token. if two or more nonland permanents entered the battlefield under your control this turn, instead conjure a card named food fight onto the battlefield.",
        "create a food token. if two or more nonland permanents entered the battlefield under your control this turn, instead conjure a card named food fight onto the battlefield.",
    ),
];

/// The Chief Magistrate's.
const GOBLINS: &str = "create a 2/1 red goblin creature token with haste. then if you're the monarch, for each creature token you control, create a token that's a copy of it.";
/// Triggers for `Game::fire_text`: how their lines start.
const BLOCKED: &str = "whenever a creature you control becomes blocked";
const JESTER: &str = "whenever a spell or ability you control causes one or more cards to be exiled from an opponent's library";
const GLAVA: &str = "whenever you cast a permanent spell with {x} in its mana cost";
const CHIRA: &str = "whenever you discard one or more cards at random";
const MATOC: &str = "whenever a source you control deals exactly 2 damage";
const SAHIR: &str = "whenever a source you control deals exactly 1 damage to you and whenever";
const DEMONSTRATE: &str = "whenever you cast your first nonlegendary creature spell each turn";
const EVERFORGER: &str = "whenever you cast an artifact creature or equipment spell";
const ARTIFACT_GONE: &str = "whenever an artifact is put into a graveyard from the battlefield";

/// Triggers the reader takes for something else: how the line starts, and what it is.
pub fn trigger_of(t: &str) -> Option<Trig> {
    let any = Filter::default();
    if [BLOCKED, ARTIFACT_GONE, MATOC, SAHIR, JESTER, GLAVA, CHIRA].iter().any(|s| t.starts_with(s)) {
        return Some(Trig::Event(Ev::Other, any));
    }
    // (Whoever's creature it is: `Game::mbc_event`.)
    if t.starts_with("whenever a face-down creature attacks one of your opponents") {
        return Some(Trig::Event(Ev::EachAttacker, Filter { types: T_CREATURE, ..any }));
    }
    if t.starts_with("when ~ becomes the target of a spell, shuffle") {
        return Some(Trig::Event(Ev::Targeted, any));
    }
    if t.starts_with(DEMONSTRATE) || t.starts_with(EVERFORGER) {
        return Some(Trig::Event(Ev::Cast, Filter { yours: Some(true), ..any }));
    }
    if t.starts_with("whenever a player loses life during your turn, ") {
        return Some(Trig::Event(Ev::LoseLife, any));
    }
    None
}

/// A line said in words the reader knows.
pub fn reworded(line: String) -> String {
    if let Some(rest) = line.strip_suffix(" tap her.") {
        return format!("{rest} tap ~.");
    }
    if let Some(rest) = line.strip_prefix("whenever a source you control deals damage, if at least one permanent or player was dealt exactly 2 of that damage, ") {
        return format!("{MATOC}, {rest}");
    }
    // (Time Walk: the whole card, as `special` plays it.)
    if line == "take an extra turn after this one." {
        return "take one extra turn after this one.".into();
    }
    // A Case: solved at its controller's end step.
    if let Some(what) = line.strip_prefix("to solve — ") {
        return format!("at the beginning of your end step, if {}, solve ~.", what.trim_end_matches('.'));
    }
    if let Some(what) = line.strip_prefix("solved — ") {
        return format!("as long as ~ is solved, {what}");
    }
    // Food Fight's ability is the artifacts': here Food Fight's own, for one of them.
    if line.starts_with("artifacts you control have \"{2}, sacrifice ~: it deals damage to any target equal to 1 plus") {
        return "{2}, sacrifice an artifact: ~ deals damage to any target equal to 1 plus the number of permanents named food fight you control.".into();
    }
    line
}

/// A line that is more than one, or none to play: what a deck may hold (`deck::allowed_by`).
pub fn split(line: &str) -> Option<Vec<String>> {
    if line.starts_with("rulebreaker — ") || line == "~ can be your commander." {
        return Some(Vec::new());
    }
    if line == "the first nonlegendary creature spell you cast each turn has demonstrate." {
        return Some(vec![format!("{DEMONSTRATE}, you may copy it. if you do, choose an opponent to also copy it.")]);
    }
    if line.contains("this ability costs {3} less to activate if you had 200 or more cards") {
        return Some(vec!["{3}, {t}: you draw a card and gain 1 life. this ability costs {1} less to activate for each of the three mana of a starting deck of 200 or more cards.".into()]);
    }
    if let Some(what) = line.strip_prefix("whenever ~ deals combat damage to a player who doesn't have a contract counter, ") {
        return Some(vec![format!("whenever ~ deals combat damage to a player, {what}")]);
    }
    if line == "whenever you tap a land creature for mana, add an additional {g}." {
        return Some(vec![format!("{DRYADS}.")]);
    }
    if line.starts_with("whenever you tap an island for mana, if there are three or more tide counters on ~") {
        return Some(vec![format!("{TIDES}.")]);
    }
    if line == "start your engines!" {
        return Some(vec![format!("{ENGINES}.")]);
    }
    if line == "max speed — ~ has deathtouch and other creatures you control have first strike." {
        return Some(vec![
            "as long as you have max speed, ~ has deathtouch.".into(),
            "as long as you have max speed, other creatures you control have first strike.".into(),
        ]);
    }
    if line.starts_with("the first spell you cast during each of your turns has assist.") {
        return Some(vec![format!("{YUME}.")]);
    }
    if line == "{3}: manifest the top card of your library. any player may activate this ability but only as a sorcery." {
        return Some(vec!["{3}: manifest the top card of your library. activate only as a sorcery.".into(), format!("{OPEN}.")]);
    }
    if line.starts_with("{1}, {t}: put a charge counter on ~. note the type of mana spent") {
        return Some(vec!["{1}, {t}: charge ~ with the mana spent.".into()]);
    }
    if line == "shadow" {
        return Some(vec!["~ has shadow.".into()]);
    }
    // (Its name is its type.)
    if line == "~ you control get +1/+1 for each other ~ you control and can't be blocked by monocolored creatures." {
        return Some(vec![
            format!("{NEPHILIM}."),
            format!("{MONOCOLORED}."),
        ]);
    }
    if line.contains("search your library for a ~ card, reveal it") {
        return Some(vec![line.replace("for a ~ card", "for a nephilim card")]);
    }
    None
}

/// Cards without a special effect whose words are still read here (`Later::on`).
pub fn needs(text: &str) -> bool {
    ["tapped cats and/or zombies", "200 or more cards in your starting deck",
        "discard one or more cards at random, select", "deals exactly 1 damage to you", "dealt exactly 2 of that damage"].iter().any(|w| text.contains(w))
}

/// "You may ... If you do, ...", asked and paid by `special_mbc` itself.
pub fn pays_itself(text: &str) -> bool {
    ["sacrifice a token. if you do, put an acorn counter", "you may sacrifice a creature. if you do, add {b}{b}{b}"]
        .iter()
        .any(|w| text.contains(w))
}

/// Modes that cost pawprints are one ability: on one line.
pub fn joined(text: String) -> String {
    if !text.contains("{p} worth of modes") {
        return text;
    }
    let mut out = text.replace("\n{p}", " {p}");
    // (A mode's quoted ability isn't one of the spell's own.)
    if let (Some(from), Some(to)) = (out.find("until end of turn, target creature gains \"when"), out.find("under its owner's control.\"")) {
        let end = to + "under its owner's control.\"".len();
        out.replace_range(from..end, "if target creature dies this turn, it comes back tapped under its owner's control.");
    }
    out
}

/// "{T}, Sacrifice ~: Add three mana of any one color": the ability that does.
pub fn lotus_of(abilities: &[SimAbility]) -> Option<u8> {
    abilities
        .iter()
        .position(|a| {
            matches!(&a.trig, Trig::Activated { mana: 0, tap: true, sac_self, extra, .. } if *sac_self || extra.exile_self)
                && a.text.contains("~: add three mana of any one color")
        })
        .map(|k| k as u8)
}

/// "Do this only once each turn": declining it doesn't use it up, so the effect itself counts
/// (`Game::mbc_once`).
pub fn asks_once(a: &SimAbility) -> bool {
    a.text.contains("do this only once each turn")
        && matches!(&a.effects[..], [crate::abilities::Effect::Rule(l)] if super::special::is(l))
}

/// What these cards keep over a turn or the game.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mbc {
    /// Cards in each player's starting deck, commanders included (`Game::later_on`).
    pub deck_size: [u16; 8],
    /// Permanents each player sacrificed this turn.
    pub sacrificed: [u16; 8],
    /// Abilities done "only once each turn" (`Game::mbc_once`), this turn.
    pub done: Vec<(u32, &'static str)>,
    /// The cards discarded together last, and which effect did it (`GameExtra::effect_serial`).
    pub discarded: (u32, Vec<CardRef>),
    /// The second main phase of this turn has begun.
    pub second_main: bool,
    /// Abilities that trigger only once, and did: whose, and which.
    pub only_once: Vec<(u32, &'static str)>,
    /// Creatures goaded for the rest of the game, and by whom.
    pub goaded_for_good: Vec<(u32, u8)>,
    /// Keywords cards have "perpetually", in every zone.
    pub perpetual: Vec<(CardRef, u32)>,
    /// Permanents that entered from a library, or were cast from one.
    pub from_library: Vec<u32>,
    /// Cases that are solved.
    pub solved: Vec<u32>,
    /// Spells cast from the top of a library.
    pub cast_top: Vec<CardRef>,
    /// Creatures with a shadow counter.
    pub shadow: Vec<u32>,
    /// Attackers removed from combat.
    pub removed: Vec<u32>,
    /// Creatures that died this turn: which card each was.
    pub died: Vec<(u32, CardRef)>,
    /// Nonlegendary creature spells each player cast this turn.
    pub plain_creatures: [u8; 8],
    /// What was spent to cast a spell that asks as it resolves.
    pub spent: Vec<(CardRef, i32)>,
    /// Players with a contract counter, and who made the contract.
    pub contracts: Vec<(u8, u8)>,
    /// Creatures with an odor counter.
    pub odor: Vec<u32>,
    /// Auras attached to players.
    pub curses: Vec<(u32, u8)>,
    /// Cards put into graveyards from libraries this turn.
    /// (With `grave_stamp`: one that left and came back another way isn't one of them.)
    pub milled: Vec<(CardRef, u16)>,
    /// The X a person chose for the ability being activated (Jet Collector).
    pub x_wanted: Option<i32>,
    /// The modes chosen for Hela's Arcanum as it was cast, by card: a copy of the spell has
    /// the same ones (CR 707.10).
    pub plans: Vec<(CardRef, Vec<u8>)>,
    /// The spell choosing its targets now is a copy.
    pub copied: bool,
    /// Spells each player cast from exile for {0} this turn (Dragon's Smile).
    pub smiled: [u8; 8],
    /// Attacking player and defender: can't attack them on their next turn (Zagorka).
    pub truces: Vec<(u8, u8)>,
    /// Each player's speed (0: none), and who sped up this turn.
    pub speed: [u8; 8],
    pub sped: u8,
    pub monarch: Option<u8>,
    /// What a creature copies when it hits a player (Massimo): cards in exile.
    pub taught: Vec<(u32, CardRef)>,
    /// Counts the abilities that resolved and the combat damage steps: damage in one of them
    /// is dealt at once.
    pub event: u32,
    /// Triggers of exact amounts of damage already set off: in which event, by which source.
    pub exact: Vec<(u32, u32, u8)>,
    /// Mana of each player's pool that makes a Gremlin when spent on an Aura spell.
    pub aura_mana: [u8; 8],
    /// Cards exiled from opponents' libraries at once (The Madcap Jester).
    pub jested: Vec<(u32, Vec<CardRef>)>,
    /// The type of mana last spent on each Jeweled Amulet: a bit of `Source`'s colours.
    pub noted: Vec<(u32, u8)>,
    /// The next token isn't created: a copy of a spell becomes it (CR 608.3f).
    pub becomes: bool,
    /// Clues instead of the tokens of this effect: whose, and what they said (Flitwing).
    pub clues: Option<(u32, u8, bool)>,
    /// Mounts that are saddled this turn.
    pub saddled: Vec<u32>,
}

/// "Max speed".
const MAX_SPEED: u8 = 4;

impl<'a> Game<'a> {
    pub(crate) fn mbc_cleanup(&mut self) {
        self.ext.mbc.sacrificed = [0; 8];
        self.ext.mbc.done.clear();
        self.ext.mbc.second_main = false;
        self.ext.mbc.died.clear();
        self.ext.mbc.milled.clear();
        self.ext.mbc.plain_creatures = [0; 8];
        self.ext.mbc.smiled = [0; 8];
        self.ext.mbc.sped = 0;
        self.ext.mbc.saddled.clear();
        self.ext.mbc.jested.clear();
        self.ext.mbc.exact.clear();
        let a = self.active as u8;
        self.ext.mbc.truces.retain(|t| t.0 != a);
    }

    /// The triggers of permanents `ok` allows whose text starts with `starts`, an event the
    /// engine has no other word for, about `subject`.
    fn fire_text(&mut self, starts: &str, ok: impl Fn(&Perm) -> bool, subject: Option<u32>, x: Option<i32>) {
        let mut add = Vec::new();
        for src in self.perms.iter().filter(|x| ok(x)) {
            let Some(r) = src.card else { continue };
            for (k, a) in self.abilities_of(src).iter().enumerate() {
                if matches!(a.trig, Trig::Event(Ev::Other, _)) && a.text.starts_with(starts) {
                    let mut q = self.pending_of(src.ctrl as usize, r, k as u16);
                    q.source = Some(src.id);
                    q.back = src.transformed;
                    q.snapshot = (src.tok != Tok::None).then(|| src.clone());
                    q.subject = subject;
                    q.x = x;
                    add.push(q);
                }
            }
        }
        self.pending.extend(add);
    }

    /// `x` was sacrificed: its own "whenever you sacrifice a creature" sees it go (CR 603.10a).
    pub(crate) fn mbc_sacrificed(&mut self, x: &Perm) {
        let Some(r) = x.card.filter(|_| x.is_creature()) else { return };
        for (k, a) in self.abilities_of(x).iter().enumerate() {
            if a.text.starts_with("whenever you sacrifice a creature, draw a card") {
                let mut q = self.pending_of(x.ctrl as usize, r, k as u16);
                q.source = Some(x.id);
                q.back = x.transformed;
                q.snapshot = Some(x.clone());
                q.subject = Some(x.id);
                self.pending.push(q);
            }
        }
    }

    /// Card `c` was just put into player `p`'s graveyard from their library.
    pub(crate) fn mbc_from_library(&mut self, p: usize, c: u16) {
        if self.ext.later.on {
            self.ext.mbc.milled.push(((p as u8, c), self.players[p].grave_stamp(c)));
        }
    }

    /// `x` entered: an Equipment has living weapon under Ekthi (once for each of them).
    pub(crate) fn mbc_entered(&mut self, x: &Perm) {
        if !x.is(T_EQUIPMENT) {
            return;
        }
        let p = x.ctrl as usize;
        for _ in 0..self.statics(p, None, LIVING) {
            let card = x.card.unwrap_or((p as u8, NO_CARD));
            let mut q = self.pending_of(p, card, super::later::LATER_BASE + super::later::later_index(GERM));
            q.source = Some(x.id);
            q.snapshot = x.is_token().then(|| x.clone());
            self.pending.push(q);
        }
    }

    /// "Any number of target players" (one `SlotKind::Player` slot): announced, those chosen
    /// then who are still legal targets (CR 608.2b); while announcing, chosen and made
    /// targets, and nobody; otherwise chosen now.
    fn many_players(&mut self, ctx: &Ctx, choose: impl FnOnce(&Self) -> Vec<usize>) -> Vec<usize> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            let ids = self.take_stored_slot().unwrap_or_default();
            return ids
                .into_iter()
                .filter_map(subject_player)
                .filter(|&o| self.players[o].alive && (o == ctx.ctrl || !self.player_hexproof(o)))
                .collect();
        }
        let chosen = choose(self);
        if self.ext.announcing {
            for o in chosen {
                self.player_target(ctx, |_| Some(o));
            }
            return Vec::new();
        }
        chosen
    }

    /// Player `p` picks the creature card Jet Collector's {X}{B} returns before its cost is
    /// paid: X is its mana value (`Game::choose_x`). (A bot takes the best it can pay for.)
    pub(crate) fn mbc_pick_x(&mut self, p: usize, i: usize, k: usize) {
        self.ext.mbc.x_wanted = None;
        let asks = self.ability_at(&self.perms[i], k).is_some_and(|a| a.text.contains("mana value x from your graveyard"));
        if !asks || !self.is_human(p) {
            return;
        }
        let pl = &self.players[p];
        let all: Vec<(usize, i32)> = (0..pl.graveyard.len())
            .map(|at| (at, &pl.cards[pl.graveyard[at] as usize]))
            .filter(|(_, c)| c.is(T_CREATURE))
            .map(|(at, c)| (at, c.mv as i32))
            .collect();
        let mut can = Vec::new();
        for (at, x) in all {
            self.ext.mbc.x_wanted = Some(x);
            if self.activation_plan(p, i, k).is_some_and(|plan| plan.1 == Some(x)) {
                can.push(at);
            }
        }
        let pl = &self.players[p];
        let mv = |at: usize| pl.cards[pl.graveyard[at] as usize].mv as i32;
        let best = can.iter().copied().max_by_key(|&at| mv(at));
        let picked = self.h_card(p, p, super::human::Pile::Graveyard, &can, "Return which creature card? (X is its mana value)", best, false);
        self.ext.mbc.x_wanted = picked.map(mv);
    }

    /// Player `p`'s upkeep begins: the odor counters on their creatures.
    pub(crate) fn mbc_upkeep(&mut self, p: usize) {
        // Eminence: a commander in the command zone (Sahir).
        for k in 0..self.players[p].command.len() {
            let r = (p as u8, self.players[p].command[k].0);
            let at = self.card(r).abilities.iter().position(|a| a.text.contains("only if ~ is in the command zone or on the battlefield"));
            if let Some(at) = at {
                self.pending.push(self.pending_of(p, r, at as u16));
            }
        }
        for k in 0..self.ext.mbc.odor.len() {
            let Some(i) = self.idx(self.ext.mbc.odor[k]).filter(|&i| self.perms[i].ctrl as usize == p) else { continue };
            let card = self.perms[i].card.unwrap_or((p as u8, NO_CARD));
            let mut q = self.pending_of(p, card, super::later::LATER_BASE + super::later::later_index(ODOR));
            q.source = Some(self.perms[i].id);
            self.pending.push(q);
        }
    }

    /// Player `from`'s source `src` dealt `n` damage at once to a permanent (`to`: None) or a
    /// player.
    pub(crate) fn mbc_dealt(&mut self, from: usize, src: Option<u32>, to: Option<usize>, n: i32) {
        if !self.ext.later.on || !(n == 2 || n == 1 && to == Some(from)) {
            return;
        }
        // (A source may deal damage to several at once: one trigger.)
        let key = (self.ext.mbc.event, src.unwrap_or(u32::MAX), n as u8);
        if self.ext.mbc.exact.contains(&key) {
            return;
        }
        self.ext.mbc.exact.push(key);
        self.fire_text(if n == 2 { MATOC } else { SAHIR }, |x| x.ctrl as usize == from, None, None);
    }

    /// Player `p` lost `n` life (`damage`: dealt as damage).
    pub(crate) fn mbc_lost_life(&mut self, p: usize, n: i32, damage: bool) {
        if n == 1 && !damage && self.ext.effect_ctrl == Some(p as u8) {
            self.fire_text(SAHIR, |x| x.ctrl as usize == p, None, None);
        }
        let a = self.active;
        let m = &mut self.ext.mbc;
        if a != p && (1..MAX_SPEED).contains(&m.speed[a % 8]) && m.sped & 1 << (a % 8) == 0 {
            m.sped |= 1 << (a % 8);
            m.speed[a % 8] += 1;
            let s = m.speed[a % 8];
            self.note(|| format!("  P{a}'s speed is {s}"));
            self.recalc();
        }
    }

    /// Players without a speed who control a permanent that starts their engines have one.
    pub(crate) fn mbc_engines(&mut self) {
        for p in 0..self.players.len().min(8) {
            if self.ext.mbc.speed[p] == 0 && self.statics(p, None, ENGINES) > 0 {
                self.ext.mbc.speed[p] = 1;
                self.note(|| format!("  P{p}'s speed is 1"));
            }
        }
    }

    /// Does player `p` cast this spell from exile for {0} (Dragon's Smile): once in each of
    /// their turns, the first they cast?
    pub(crate) fn smiles(&self, p: usize, src: super::Src) -> bool {
        self.ext.later.on
            && self.active == p
            && matches!(src, super::Src::Exile(_) | super::Src::Adventure(_))
            && (self.ext.mbc.smiled[p % 8] as i32) < self.statics(p, None, SMILE)
    }

    /// Is the source of the triggered ability of `src` controlled, but not owned, by player `p`
    /// with Jabs? How many more times it triggers.
    pub(crate) fn jabs(&self, p: usize, src: Option<&Perm>) -> i32 {
        if src.is_some_and(|x| x.owner as usize != p) { self.statics(p, None, JABS) } else { 0 }
    }

    /// Did player `d` make player `a` a Sanctum, who can't attack them this turn?
    pub(crate) fn truce(&self, a: usize, d: usize) -> bool {
        self.ext.mbc.truces.contains(&(a as u8, d as u8))
    }

    /// Player `p` becomes the monarch (CR 725).
    fn crown(&mut self, p: usize) {
        if self.ext.mbc.monarch != Some(p as u8) {
            self.ext.mbc.monarch = Some(p as u8);
            self.note(|| format!("  P{p} becomes the monarch"));
        }
    }

    /// Creature `id` of player `p` dealt combat damage to player `to`.
    pub(crate) fn mbc_hit(&mut self, id: u32, p: usize, to: Option<u8>) {
        if to.is_some() && self.ext.mbc.monarch == to {
            self.crown(p);
        }
        for k in 0..self.ext.mbc.taught.len() {
            let (who, r) = self.ext.mbc.taught[k];
            if who == id {
                let mut q = self.pending_of(p, r, super::later::LATER_BASE + super::later::later_index(MASSIMO));
                q.source = Some(id);
                self.pending.push(q);
            }
        }
    }

    /// Player `p`'s end step begins: the monarch draws a card.
    pub(crate) fn mbc_end_step(&mut self, p: usize) {
        if self.ext.mbc.monarch == Some(p as u8) {
            let q = self.pending_of(p, (p as u8, NO_CARD), super::later::LATER_BASE + super::later::later_index("draw a card"));
            self.pending.push(q);
        }
    }

    /// Player `p` cast `card`.
    pub(crate) fn mbc_cast(&mut self, p: usize, card: &SimCard) {
        if card.is(T_CREATURE) && !card.is(T_LEGENDARY) {
            self.ext.mbc.plain_creatures[p % 8] += 1;
        }
    }

    /// "+1/+1 counters it enters with" for creature `i`, entering now (Venser).
    pub(crate) fn mbc_plus(&self, i: usize) -> i32 {
        let x = &self.perms[i];
        if x.is_token() || self.ext.entering_cast && self.ext.entering_from_hand {
            return 0;
        }
        2 * self.statics(x.ctrl as usize, None, VENSER)
    }

    /// How much life player `p` really gains or loses.
    pub(crate) fn mbc_life(&self, p: usize, n: i32, gain: bool) -> i32 {
        let times = if gain {
            self.statics(p, None, TWICE_LIFE)
        } else {
            self.ext.mbc.curses.iter().filter(|c| c.1 as usize == p && self.idx(c.0).is_some()).count() as i32
        };
        n.saturating_mul(1 << times.clamp(0, 8))
    }

    /// Is Aura `id` attached to a player in the game?
    pub(crate) fn on_a_player(&self, id: u32) -> bool {
        self.ext.mbc.curses.iter().any(|c| c.0 == id && self.players[c.1 as usize].alive)
    }

    /// Additional mana permanent `x` makes when player `p` taps it for mana.
    pub(crate) fn mbc_more_mana(&self, p: usize, x: &Perm) -> u8 {
        if !self.ext.later.on || !x.is(T_LAND) {
            return 0;
        }
        let mut n = 0;
        let says = |y: &Perm, t: &str| self.abilities_of(y).iter().any(|a| a.text.starts_with(t));
        if x.is_creature() {
            n += self.mine(p, |y| says(y, DRYADS)).len();
        }
        if x.subtypes.iter().any(|s| s == "island") {
            n += self.mine(p, |y| y.other_counters >= 3 && says(y, TIDES)).len();
        }
        n.min(20) as u8
    }

    /// Player `p` has lost the game: what they controlled is still there.
    pub(crate) fn mbc_lost(&mut self, p: usize) {
        // (The active player is the monarch next, or the next player in turn order: CR 725.4.)
        if self.ext.mbc.monarch == Some(p as u8) {
            let n = self.players.len();
            let next = (0..n).map(|k| (self.active + k) % n).find(|&o| o != p && self.players[o].alive);
            self.ext.mbc.monarch = next.map(|o| o as u8);
        }
        while let Some(k) = self.ext.mbc.contracts.iter().position(|c| c.0 as usize == p) {
            let me = self.ext.mbc.contracts.remove(k).1 as usize;
            if !self.players[me].alive {
                continue;
            }
            for i in self.mine(p, |x| x.is_creature() || x.is(T_ARTIFACT)) {
                let m = self.perms[i].clone();
                match m.card {
                    Some(r) => {
                        self.token_of(me, r, |_| {});
                    }
                    None => {
                        if let Some(t) = self.new_token(me, me, None, m.tok) {
                            let x = &mut self.perms[t];
                            (x.base_p, x.base_t, x.p, x.t) = (m.base_p, m.base_t, m.base_p, m.base_t);
                            (x.types, x.kw, x.colors, x.subtypes) = (m.types, m.kw, m.colors, m.subtypes);
                            self.after_enter(t);
                        }
                    }
                }
            }
        }
    }

    /// Attacker `id` became blocked.
    pub(crate) fn mbc_blocked(&mut self, id: u32) {
        if let Some(i) = self.idx(id).filter(|_| self.ext.later.on) {
            let p = self.perms[i].ctrl;
            self.fire_text(BLOCKED, |x| x.ctrl == p, Some(id), None);
        }
    }

    /// Permanent `x` was put into a graveyard.
    pub(crate) fn mbc_to_graveyard(&mut self, x: &Perm) {
        if x.is_creature() {
            self.ext.mbc.died.extend(x.card.map(|r| (x.id, r)));
        }
        if x.is(T_ARTIFACT) {
            let mv = x.card.map_or(0, |r| self.card(r).mv as i32);
            self.fire_text(ARTIFACT_GONE, |_| true, Some(x.id), Some(mv));
        }
    }

    /// The static ability `a` of permanent `si`, if it is one of these: whose power and
    /// toughness it changes, and by how much.
    pub(crate) fn mbc_pumps(&self, si: usize, a: &SimAbility) -> Option<Vec<(usize, i16)>> {
        let p = self.perms[si].ctrl as usize;
        if a.text.starts_with(MUCKSLINGERS) {
            let there = self.mine(p, |x| x.is_creature() && !x.attacking && !x.blocking);
            return Some(there.into_iter().filter(|&i| i != si).map(|i| (i, 3)).collect());
        }
        if a.text.starts_with(NEPHILIM) {
            let all = self.mine(p, |x| x.is_creature() && x.subtypes.iter().any(|s| s == "nephilim"));
            let n = all.len() as i16 - 1;
            return Some(all.into_iter().map(|i| (i, n)).collect());
        }
        None
    }

    /// Has permanent `i` shadow?
    pub(crate) fn shadow(&self, i: usize) -> bool {
        self.ext.mbc.shadow.contains(&self.perms[i].id) || self.static_holds(i, |t| t.contains("~ has shadow"))
    }

    /// Can't creature `b` block creature `a` for a rule of these sets?
    pub(crate) fn mbc_cant_block(&self, b: usize, a: usize) -> bool {
        let (bl, at) = (&self.perms[b], &self.perms[a]);
        self.shadow(a) != self.shadow(b)
            || self.static_holds(b, |t| t.contains("~ can't attack or block"))
            || bl.colors.count_ones() == 1
                && at.subtypes.iter().any(|s| s == "nephilim")
                && self.controls_static(at.ctrl as usize, None, |t| t.contains(MONOCOLORED))
    }

    /// Is damage a creature deals to permanent `i` prevented (Istvan)?
    pub(crate) fn safe_from_creatures(&self, i: usize) -> bool {
        self.ext.later.on && self.static_holds(i, |t| t.contains(PREVENTS))
    }

    /// Player `a`'s turn begins: goads for the rest of the game stay.
    pub(crate) fn mbc_turn(&mut self, _a: usize) {
        for k in 0..self.ext.mbc.goaded_for_good.len() {
            let (id, by) = self.ext.mbc.goaded_for_good[k];
            if let Some(i) = self.idx(id) {
                self.perms[i].goad |= 1 << (by % 8);
            }
        }
    }

    /// Player `p` casts card `r`: from the top of their library?
    pub(crate) fn mbc_casting(&mut self, r: CardRef, top: bool) {
        self.ext.mbc.cast_top.retain(|&x| x != r);
        if top {
            self.ext.mbc.cast_top.push(r);
        }
    }

    /// Permanent `id` is entering (`Game::later_entering`).
    pub(crate) fn mbc_entering(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        if let (Some(r), Tok::None) = (self.perms[i].card, self.perms[i].tok) {
            for &(c, kw) in &self.ext.mbc.perpetual {
                if c == r {
                    self.perms[i].kw |= kw;
                }
            }
            if let Some(k) = self.ext.mbc.cast_top.iter().position(|&x| x == r) {
                self.ext.mbc.cast_top.remove(k);
                self.ext.mbc.from_library.push(id);
            }
        }
    }

    /// What a spell of these types costs more, whoever casts it (Feroz's Ban).
    pub(crate) fn mbc_tax(&self, types: u16) -> u32 {
        if types & T_CREATURE == 0 {
            return 0;
        }
        let all = |p| self.statics(p, None, "creature spells cost {2} more to cast").max(0) as u32;
        2 * (0..self.players.len()).map(all).sum::<u32>()
    }

    /// "You may play lands and cast spells from the top of your library".
    pub(crate) fn top_any(&self, p: usize) -> bool {
        self.ext.later.on
            && self.controls_static(p, None, |t| t.contains("you may play lands and cast spells from the top of your library"))
    }

    /// "This ability triggers only once": did it?
    pub(crate) fn spent(&self, id: u32, a: &SimAbility) -> bool {
        a.text.ends_with("this ability triggers only once.") && self.ext.mbc.only_once.iter().any(|x| x.0 == id)
    }

    fn untap_one(&mut self, i: usize) {
        if self.perms[i].tapped {
            self.perms[i].tapped = false;
            let (p, id) = (self.perms[i].ctrl as usize, self.perms[i].id);
            self.emit(Ev::Untapped, p, Some(id));
        }
    }

    /// Player `p` discarded card `c`: it is in their graveyard now.
    pub(crate) fn mbc_discarded(&mut self, p: usize, c: u16) {
        if !self.ext.later.on {
            return;
        }
        let now = self.ext.effect_serial;
        if self.ext.mbc.discarded.0 != now {
            self.ext.mbc.discarded = (now, Vec::new());
        }
        self.ext.mbc.discarded.1.push((p as u8, c));
    }

    pub(crate) fn mbc_cond(&self, what: &str, p: usize, src: Option<usize>) -> bool {
        match what {
            "eight or more permanent cards in your graveyard" => self.permanent_cards(p) >= 8,
            "you've sacrificed two or more permanents this turn" => self.ext.mbc.sacrificed[p % 8] >= 2,
            "~ is solved" => src.is_some_and(|i| self.ext.mbc.solved.contains(&self.perms[i].id)),
            "you control a legendary homunculus" => {
                !self.mine(p, |x| x.is(T_LEGENDARY) && x.subtypes.iter().any(|s| s == "homunculus")).is_empty()
            }
            "you have max speed" => self.ext.mbc.speed[p % 8] >= MAX_SPEED,
            "you gained 4 or more life this turn" => self.players[p].life_gained_turn >= 4,
            _ => false,
        }
    }

    /// Counts asked for by `Game::count_of`.
    pub(crate) fn mbc_count(&self, me: usize, _src: Option<u32>, p: &str) -> Option<i32> {
        Some(match p {
            "devotion to blue" => self.devotion(me, 1 << 1) as i32,
            "tapped cats and/or zombies you control" => {
                self.mine(me, |x| x.tapped && x.subtypes.iter().any(|s| s == "cat" || s == "zombie")).len() as i32
            }
            "of the three mana of a starting deck of 200 or more cards" => {
                if self.ext.mbc.deck_size[me % 8] >= 200 { 3 } else { 0 }
            }
            "permanent card in your graveyard" => self.permanent_cards(me) as i32,
            p if p.contains("permanents named food fight") => {
                1 + self.mine(me, |x| x.card.is_some_and(|r| self.card(r).name == "Food Fight")).len() as i32
            }
            _ => return None,
        })
    }

    /// Mana symbols of these colours among the mana costs of what player `p` controls.
    pub(crate) fn devotion(&self, p: usize, colors: u8) -> u32 {
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p)
            .filter_map(|x| x.card)
            .map(|r| {
                let m = &self.card(r).cost;
                let own: u32 = (0..5).filter(|k| colors >> k & 1 == 1).map(|k| m.pips[k] as u32).sum();
                own + m.hybrid.iter().filter(|h| **h & colors != 0).count() as u32
            })
            .sum()
    }

    /// Does making its mana use permanent `i` up, and where does it go?
    pub(crate) fn spent_for_mana(&self, i: usize) -> Option<Zone> {
        let x = &self.perms[i];
        if self.sacrificed_for_mana(i) {
            return Some(Zone::Graveyard);
        }
        let c = self.card(x.card?);
        match &c.abilities[c.lotus? as usize].trig {
            Trig::Activated { extra, .. } if extra.exile_self => Some(Zone::Exile),
            _ => Some(Zone::Graveyard),
        }
    }

    /// Permanent cards in player `p`'s graveyard.
    pub(crate) fn permanent_cards(&self, p: usize) -> usize {
        let pl = &self.players[p];
        pl.graveyard.iter().filter(|&&c| pl.cards[c as usize].is_permanent()).count()
    }

    /// "Do this only once each turn": the first time this turn permanent `ctx.src` does it.
    fn mbc_once(&mut self, ctx: &Ctx, what: &'static str) {
        self.ext.mbc.done.extend(ctx.src.map(|id| (id, what)));
    }

    fn mbc_done(&self, ctx: &Ctx, what: &str) -> bool {
        self.ext.mbc.done.iter().any(|d| Some(d.0) == ctx.src && d.1 == what)
    }

    /// Does permanent `src`'s ability `a` trigger on this event? (What its filter can't say.)
    pub(crate) fn mbc_event(&self, ev: Ev, _p: usize, src: &Perm, a: &SimAbility, subject: Option<&Perm>) -> bool {
        if self.spent(src.id, a) {
            return false;
        }
        // Goramou: a land, and once for the cards discarded together.
        if ev == Ev::Discard && a.text.contains("discard one or more land cards") {
            let me = src.ctrl as usize;
            let land = self.players[me].graveyard.last().is_some_and(|&c| self.card((me as u8, c)).is(T_LAND));
            let waits = self.pending.iter().any(|q| q.source == Some(src.id) && self.pending_ability(q).is_some_and(|x| x.text.contains("discard one or more land cards")));
            return land && !waits;
        }
        // The Collectors: the third card, the second noncreature spell of the turn.
        let me = src.ctrl as usize;
        if ev == Ev::Draw && a.text.starts_with("when you draw your third card in a turn") {
            return self.players[me].drawn_this_turn == 3;
        }
        if ev == Ev::Cast && a.text.starts_with("when you cast your second noncreature spell in a turn") {
            return self.players[me].noncreature_spells_turn == 2;
        }
        // Grakk: Auras, and creatures.
        if ev == Ev::Cast && a.text.starts_with("whenever you cast an aura spell that targets a creature an opponent controls") {
            return self.casting.is_some_and(|(r, _)| self.card(r).is(T_AURA))
                && self.ext.cast_target.is_some_and(|(bits, _)| bits & TGT_OPP_CREATURE != 0);
        }
        if ev == Ev::Cast && a.text.starts_with(DEMONSTRATE) {
            return self.ext.mbc.plain_creatures[me % 8] == 1
                && self.casting.is_some_and(|(r, _)| self.card(r).is(T_CREATURE) && !self.card(r).is(T_LEGENDARY));
        }
        if ev == Ev::Cast && a.text.starts_with(EVERFORGER) {
            return subject.is_some_and(|x| x.is(T_ARTIFACT) && x.is(T_CREATURE) || x.is(T_EQUIPMENT));
        }
        if ev == Ev::Cast && a.text.starts_with("whenever you cast your first spell during each opponent's turn") {
            return self.active != me && self.players[me].spells_this_turn == 1;
        }
        if ev == Ev::EachAttacker && a.text.starts_with("whenever a face-down creature attacks one of your opponents") {
            let at = subject.and_then(|s| self.ext.attack_def.iter().find(|d| d.0 == s.id));
            return subject.is_some_and(|s| self.face_down(s)) && at.is_some_and(|d| d.1 as usize != me);
        }
        if ev == Ev::EachAttacker && a.text.starts_with("whenever a saddled creature you control attacks") {
            return subject.is_some_and(|s| self.ext.mbc.saddled.contains(&s.id));
        }
        if ev == Ev::CombatDamageAny && a.text.starts_with("whenever a creature you control with shadow deals") {
            return subject.and_then(|s| self.idx(s.id)).is_some_and(|i| self.shadow(i));
        }
        if ev == Ev::Targeted && a.text.starts_with("when ~ becomes the target of a spell") {
            return subject.is_some_and(|s| s.id == src.id) && self.ext.cast_watch.as_ref().is_some_and(|w| w.live);
        }
        true
    }

    /// May the card in a graveyard be the target of the special effect `label`?
    pub(crate) fn mbc_card_ok(&self, me: usize, label: &str, o: usize, c: &SimCard) -> bool {
        o == me
            && match label {
                "special: exiles a one-mana spell for a creature" => c.is(T_INSTANT | T_SORCERY) && c.mv == 1,
                "special: a creature of mana value x back" => c.is(T_CREATURE),
                _ => false,
            }
    }

    /// `n` creature tokens for player `me` at the same time.
    fn creatures(&mut self, me: usize, n: i32, (p, t): (i32, i32), kw: u32, subs: &[&str], colors: u8, tapped: bool) -> Vec<u32> {
        let n = self.tokens_made(me, n, true);
        let instead = self.tokens_become(me, false, true);
        let mut made = Vec::new();
        for _ in 0..n {
            let (p, t, kw, subs, colors) = instead
                .clone()
                .unwrap_or_else(|| (p, t, kw, subs.iter().map(|s| s.to_string()).collect(), colors));
            let Some(i) = self.make_token(me, p, t, kw, subs) else { break };
            self.perms[i].colors = colors;
            self.perms[i].tapped = tapped;
            made.push(self.perms[i].id);
        }
        self.after_enter_together(&made);
        made
    }

    /// A token copy of card `r` for player `me`, changed by `but` before it enters; its own
    /// enters abilities trigger.
    fn token_of(&mut self, me: usize, r: CardRef, but: impl Fn(&mut Perm)) -> Option<u32> {
        self.tokens_of_card(me, r, 1, but).pop()
    }

    /// `n` such tokens, created together (CR 603.6a).
    pub(crate) fn tokens_of_card(&mut self, me: usize, r: CardRef, n: i32, but: impl Fn(&mut Perm)) -> Vec<u32> {
        let mut made = Vec::new();
        self.enter_together(|g| {
            for _ in 0..n {
                let Some(i) = g.new_token(me, me, Some(r), Tok::Other) else { break };
                but(&mut g.perms[i]);
                let id = g.perms[i].id;
                g.as_it_enters(i, me, r);
                g.ext.arriving.get_or_insert_default().push(id);
                made.push(id);
            }
        });
        let c = self.card(r);
        for &id in &made {
            for (k, a) in c.abilities.iter().enumerate() {
                if matches!(a.trig, Trig::Enters) {
                    let mut q = self.pending_of(me, r, k as u16);
                    q.source = Some(id);
                    self.pending.push(q);
                }
            }
        }
        made
    }

    /// Ability `k` of card `r`, player `me`'s, about to go on the stack.
    pub(crate) fn pending_of(&self, me: usize, r: CardRef, k: u16) -> Pending {
        Pending {
            ctrl: me as u8,
            source: None,
            card: r,
            back: false,
            ability: k,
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
        }
    }

    /// Player `me` searches their library for up to `n` cards `ok` allows, puts them into
    /// their hand and shuffles.
    fn search_for(&mut self, me: usize, n: usize, prompt: &str, ok: &dyn Fn(&SimCard) -> bool) {
        for _ in 0..n {
            let pl = &self.players[me];
            let cands: Vec<usize> = (0..pl.library.len()).filter(|&k| ok(&pl.cards[pl.library[k] as usize])).collect();
            let v = |k: usize| ai::card_worth(self, me, &pl.cards[pl.library[k] as usize]);
            let best = cands.iter().copied().max_by(|&a, &b| v(a).total_cmp(&v(b)));
            let Some(k) = self.pick_library(me, cands, prompt, best) else { break };
            let c = self.players[me].library.remove(k);
            self.players[me].hand.push(c);
        }
        self.shuffle_library(me);
    }

    /// `Game::candidates` less those a bot would gain nothing by.
    pub(crate) fn mbc_worth_it(&self, ctx: &Ctx, cands: &mut Vec<usize>) {
        if ctx.text.contains("put a shadow counter on") && !self.is_human(ctx.ctrl) && !self.ext.legal_check.get() {
            cands.retain(|&i| self.perms[i].ctrl as usize == ctx.ctrl && !self.shadow(i));
        }
    }

    /// The names of what the source conjures or makes tokens of.
    fn makes(&self, ctx: &Ctx) -> Vec<&'static str> {
        makes_of(ctx.text)
    }

    /// Has permanent `x` protection from `from`, by its creature types? (`Later::on` only.)
    pub(crate) fn type_protected(&self, x: &Perm, from: &[String]) -> bool {
        self.ext.later.on
            && !x.no_abilities
            && !x.blank
            && x.card.is_some_and(|r| {
                let c = self.card(r);
                !c.protected_from.is_empty() && !x.transformed && c.protected_from.iter().any(|s| from.contains(s))
            })
    }

    /// The first time this game that `ctx`'s permanent does it ("this ability triggers only
    /// once").
    fn first_ever(&mut self, ctx: &Ctx, what: &'static str) -> bool {
        let Some(id) = ctx.src else { return true };
        let new = !self.ext.mbc.only_once.contains(&(id, what));
        if new {
            self.ext.mbc.only_once.push((id, what));
        }
        new
    }

    /// The made card `name` in player `p`'s own list. (One conjured by a card borrowed from
    /// another player isn't there: it is lost.)
    pub(crate) fn made_own(&self, p: usize, name: &str) -> Option<u16> {
        self.players[p].cards.iter().position(|c| c.made && c.name == name).map(|k| k as u16)
    }

    /// ... or in any player's.
    pub(crate) fn made_ref(&self, p: usize, name: &str) -> Option<CardRef> {
        let n = self.players.len();
        (0..n).map(|k| (p + k) % n).find_map(|o| Some((o as u8, self.made_own(o, name)?)))
    }

    /// `n` tokens of the made card `name` for player `me`.
    pub(crate) fn tokens_named(&mut self, me: usize, name: &str, n: i32, tapped: bool) -> Vec<u32> {
        self.tokens_of(me, me, name, n, tapped)
    }

    /// ... that player `by` has player `me` create.
    fn tokens_of(&mut self, me: usize, by: usize, name: &str, n: i32, tapped: bool) -> Vec<u32> {
        let Some(r) = self.made_ref(by, name) else { return Vec::new() };
        let creature = self.card(r).is(T_CREATURE);
        let n = self.tokens_made(me, n, creature);
        self.tokens_of_card(me, r, n, |x| x.tapped = tapped)
    }

    /// Player `p` may forage: exile three cards from their graveyard or sacrifice a Food.
    pub(crate) fn forage(&mut self, p: usize) -> bool {
        let foods = self.mine(p, |x| x.tok == Tok::Food || x.subtypes.iter().any(|s| s == "food"));
        let cards = self.players[p].graveyard.len() >= 3;
        let ways = [
            cards.then_some("Exile three cards from your graveyard"),
            (!foods.is_empty()).then_some("Sacrifice a Food"),
        ];
        let ways: Vec<&str> = ways.into_iter().flatten().collect();
        if ways.is_empty() {
            return false;
        }
        let list = || ways.iter().map(|s| s.to_string()).collect();
        let Some(k) = self.h_choose(p, "Forage? (or none)", list, Some(0), true) else { return false };
        if ways[k].starts_with("Exile") {
            for left in (1..=3).rev() {
                let pl = &self.players[p];
                let all: Vec<usize> = (0..pl.graveyard.len()).collect();
                let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                let least = all.iter().copied().min_by(|&a, &b| v(a).total_cmp(&v(b)));
                let k = self
                    .h_card(p, p, super::human::Pile::Graveyard, &all, &format!("Exile which card? ({left} to go)"), least, false)
                    .unwrap_or(0);
                let c = self.players[p].graveyard.remove(k);
                self.players[p].exile.push(c);
            }
            self.emit(Ev::LeavesGraveyard, p, None);
        } else if let Some(i) = self.h_pick(p, &foods, "Sacrifice which Food?", foods.first().copied(), false) {
            self.sacrifice(i);
        }
        true
    }

    /// Does `n` more mana let player `p` cast something they hold and can't cast now?
    fn wants_mana(&self, p: usize, n: u32) -> bool {
        let have = self.mana_available(p);
        let pl = &self.players[p];
        self.active == p
            && !self.in_combat
            && pl.hand.iter().any(|&h| {
                let c = &pl.cards[h as usize];
                !c.is(T_LAND) && (have + 1..=have + n).contains(&(c.mv as u32))
            })
    }

    /// What player `p` controls that `ok` allows.
    fn mine(&self, p: usize, ok: impl Fn(&Perm) -> bool) -> Vec<usize> {
        (0..self.perms.len()).filter(|&i| self.perms[i].ctrl as usize == p && ok(&self.perms[i])).collect()
    }

    fn worth(&self, i: usize) -> f32 {
        ai::perm_value(self, i)
    }

    /// The one of `cands` worth most.
    fn best_of(&self, cands: &[usize]) -> Option<usize> {
        cands.iter().copied().max_by(|&a, &b| self.worth(a).total_cmp(&self.worth(b)))
    }

    /// Lands with this basic land type player `p` controls.
    fn lands_of(&self, p: usize, kind: &str) -> i32 {
        self.mine(p, |x| x.is(T_LAND) && x.subtypes.iter().any(|s| s == kind)).len() as i32
    }

    /// See `Game::special`.
    pub(crate) fn special_mbc(&mut self, ctx: &Ctx, label: &str) {
        let me = ctx.ctrl;
        let src = self.src_idx(ctx);
        match label {
            // Calmwater Mentor.
            "special: two small creature cards" => {
                self.search_for(me, 2, "Search for a creature card with power 2 or less", &|c| c.is(T_CREATURE) && c.power <= 2);
            }
            // Salinae, the Ocean Mother: the copy resolves first, as a token (CR 707.10f).
            "special: a fish copy of the spell" => {
                let Some((r, false)) = self.casting else { return };
                self.ext.mbc.becomes = true;
                self.token_of(me, r, |x| {
                    x.types |= T_CREATURE;
                    x.base_p = 1;
                    x.base_t = 1;
                    x.p = 1;
                    x.t = 1;
                    if !x.subtypes.iter().any(|s| s == "fish") {
                        x.subtypes.push("fish".into());
                    }
                });
            }
            // Goramou the Coral-Taken: one of the lands just discarded, still there.
            "special: a discarded land for later" => {
                let pl = &self.players[me];
                let gone = &self.ext.mbc.discarded.1;
                let lands: Vec<usize> = (0..pl.graveyard.len())
                    .filter(|&k| gone.contains(&(me as u8, pl.graveyard[k])))
                    .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(T_LAND))
                    .collect();
                let best = lands.iter().copied().max_by(|&a, &b| {
                    let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                    v(a).total_cmp(&v(b))
                });
                if let Some(k) = self.h_card(me, me, super::human::Pile::Graveyard, &lands, "Exile which land card, to put it onto the battlefield at the end step?", best, true) {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].exile.push(c);
                    self.emit(Ev::LeavesGraveyard, me, None);
                    self.watch(ctx, On::EndStep, vec![c as u32], "put that exiled land onto the battlefield tapped", false);
                }
            }
            // The Darkhold.
            "special: sin counters, cards and life" => {
                if let Some(i) = src {
                    self.add_other_counters(i, 1);
                }
                let n = self.src_perm_counters(ctx);
                self.draw(me, n);
                self.lose_life(me, self.players[me].hand.len() as i32);
            }
            "special: everyone at the lowest life total" => {
                let alive: Vec<usize> = (0..self.players.len()).filter(|&o| self.players[o].alive).collect();
                let low = alive.iter().map(|&o| self.players[o].life).min().unwrap_or(0);
                for o in alive {
                    self.lose_life(o, self.players[o].life - low);
                }
            }
            // Hela, Mistress of Darkness. (A bot waits for more than 1 before its combat.)
            "special: a zombie for each life lost" => {
                let n = ctx.x.unwrap_or(0).max(0);
                if n == 0 || self.mbc_done(ctx, "zombies") {
                    return;
                }
                let more = self.ext.step == super::priority::Step::Main1
                    && !self.mine(me, |x| x.is_creature() && !x.tapped && !x.sick && x.p > 1).is_empty();
                if self.h_yes(me, &format!("Create {n} tapped 2/2 Zombies? (Only once this turn.)"), n > 1 || !more) {
                    self.mbc_once(ctx, "zombies");
                    self.creatures(me, n, (2, 2), 0, &["zombie"], 1 << 2, true);
                }
            }
            "special: five pawprints of hela's modes" => self.helas_arcanum(ctx),
            // Magik, Illyana Rasputin.
            "special: may transform" => {
                if let Some(i) = src {
                    if self.h_yes(me, "Transform it?", true) {
                        self.transform(i);
                    }
                }
            }
            "special: play all down to a nonland card" => {
                let until = self.play_until(me, false, false);
                while let Some(c) = self.players[me].library.pop() {
                    self.may_play_exiled(me, (me as u8, c), until);
                    if !self.players[me].cards[c as usize].is(T_LAND) {
                        break;
                    }
                }
            }
            // The Collectors.
            "special: conjures a card into the hand, once" => {
                if self.first_ever(ctx, "conjures") {
                    for name in self.makes(ctx) {
                        if let Some(c) = self.made_own(me, name) {
                            self.note(|| format!("  P{me} conjures {name} into their hand"));
                            self.players[me].hand.push(c);
                        }
                    }
                }
            }
            // Oracle of the Alpha, Case of the Lost Witness.
            "special: conjures into the library" | "special: conjures four into the library, a card" => {
                let four = label.contains("four");
                for name in self.makes(ctx) {
                    if let Some(c) = self.made_own(me, name) {
                        for _ in 0..if four { 4 } else { 1 } {
                            self.players[me].library.push(c);
                        }
                    }
                }
                self.note(|| format!("  P{me} conjures cards into their library"));
                self.shuffle_library(me);
                if four {
                    self.draw(me, 1);
                }
            }
            // Perforator Crocodile.
            "special: conjures a stab wound on each" => {
                let hosts: Vec<u32> = self.perms.iter().filter(|x| x.is_creature() && x.ctrl as usize != me).map(|x| x.id).collect();
                for h in hosts {
                    let Some((list, c)) = self.made_ref(me, "Stab Wound") else { break };
                    let i = self.new_perm(me, list as usize, Some((list, c)), Tok::None);
                    self.attach_to(i, h);
                    self.after_enter(i);
                }
            }
            "special: a food, or a food fight" => {
                let entered = self.perms.iter().filter(|x| x.ctrl as usize == me && x.entered_turn && !x.is(T_LAND)).count();
                match self.made_ref(me, "Food Fight").filter(|_| entered >= 2) {
                    Some((list, c)) => {
                        self.enter_card(list as usize, c, me, false);
                    }
                    None => {
                        self.make_item(me, "food");
                    }
                }
            }
            // Euru, Acorn Scrounger.
            "special: forage for a chitterspitter" => {
                if self.forage(me) {
                    self.when_you_do(ctx, "conjure a chitterspitter", None);
                }
            }
            "special: a token for acorn counters" | "special: a token for an acorn counter" => {
                let ids: Vec<u32> = match src {
                    Some(i) if label.ends_with("an acorn counter") => vec![self.perms[i].id],
                    None if label.ends_with("an acorn counter") => Vec::new(),
                    _ => {
                        let named = |x: &Perm| x.card.is_some_and(|r| self.card(r).name == "Chitterspitter");
                        self.mine(me, named).into_iter().map(|i| self.perms[i].id).collect()
                    }
                };
                let tokens = self.mine(me, |x| x.is_token());
                let least = tokens.iter().copied().min_by(|&a, &b| self.worth(a).total_cmp(&self.worth(b)));
                // (Each counter is +1/+1 for every Squirrel.)
                let squirrels = self.mine(me, |x| x.is_creature() && x.subtypes.iter().any(|s| s == "squirrel")).len();
                let gain = 0.6 * (squirrels * ids.len()) as f32;
                let bot = least.filter(|&i| self.worth(i) < gain + 0.3);
                if let Some(i) = self.h_pick(me, &tokens, "Sacrifice a token for acorn counters?", bot, true) {
                    self.sacrifice(i);
                    for id in ids {
                        if let Some(i) = self.idx(id) {
                            self.put_other_counters(i, me, 1);
                        }
                    }
                    self.recalc();
                }
            }
            "special: tokens of a named card" => {
                let tapped = ctx.text.contains("tapped powerstone");
                let n = if ctx.text.contains("create ten") { 10 } else { 1 + i32::from(tapped) };
                for name in self.makes(ctx) {
                    self.tokens_named(me, name, n, tapped);
                }
            }
            // Balefang the Unslayable. (The opponent least able to use an Angel that must
            // attack someone else: the one with the most life.)
            "special: a goaded baneslayer angel for an opponent" => {
                let bot = self.opponents(me).into_iter().filter(|&o| !self.player_hexproof(o)).max_by_key(|&o| self.players[o].life);
                let Some(o) = self.player_target(ctx, |g| if g.is_human(me) { g.h_choose_opponent(me, 0, true) } else { bot }) else { return };
                for id in self.tokens_of(o, me, "Baneslayer Angel", 1, true) {
                    if let Some(i) = self.idx(id) {
                        self.perms[i].goad |= 1 << (me % 8);
                        self.ext.mbc.goaded_for_good.push((id, me as u8));
                    }
                }
            }
            // Lord of the Pit.
            "special: another creature, or 7 damage to you" => {
                let me_id = ctx.src;
                if self.mine(me, |x| x.is_creature() && Some(x.id) != me_id).is_empty() {
                    self.damage_player(me, me, 7, 0, false);
                } else {
                    self.each_sacrifices(&[me], |x| x.is_creature() && Some(x.id) != me_id);
                }
            }
            // Timetwister, Arzakon.
            "special: everyone's hand and graveyard anew" => {
                let alive: Vec<usize> = (0..self.players.len()).filter(|&o| self.players[o].alive).collect();
                for &o in &alive {
                    let had = !self.players[o].graveyard.is_empty();
                    let mut cards = std::mem::take(&mut self.players[o].hand);
                    cards.append(&mut self.players[o].graveyard);
                    for c in cards {
                        self.players[o].library.push(c);
                    }
                    self.shuffle_library(o);
                    if had {
                        self.emit(Ev::LeavesGraveyard, o, None);
                    }
                }
                for o in alive {
                    self.draw(o, 7);
                }
            }
            // Fblthp, the Lost.
            "special: a card, or two from the library" => {
                let from = ctx.src.is_some_and(|id| self.ext.mbc.from_library.contains(&id));
                self.draw(me, if from { 2 } else { 1 });
            }
            "special: into its owner's library, shuffled" => {
                if let Some(i) = src {
                    let o = self.perms[i].owner as usize;
                    self.leave(i, Zone::Library(true), false);
                    self.shuffle_library(o);
                }
            }
            // Dyfed, the Guiding Hand: X is chosen, and paid, as it resolves.
            "special: x loyalty to untap artifacts" => {
                // (X is the number of targets chosen, and paid with them. A bot keeps two.)
                let t = crate::abilities::target_of("artifact", false);
                let ids = self.many_targets(ctx, &t, |g| {
                    let have = src.map_or(0, |i| (g.perms[i].loyalty as i32).max(0)) as usize;
                    let mut bot = g.mine(me, |x| x.is(T_ARTIFACT) && x.tapped);
                    bot.sort_by(|&a, &b| g.worth(b).total_cmp(&g.worth(a)));
                    bot.truncate(have.saturating_sub(2));
                    let mut cands: Vec<usize> = (0..g.perms.len()).filter(|&i| g.perms[i].is(T_ARTIFACT)).collect();
                    cands.retain(|&i| g.legal_now(ctx, &t, g.perms[i].id));
                    let picks = g.h_pick_n(me, &cands, "Untap which artifacts, for one loyalty each?", &bot, 0, have);
                    if let Some(s) = src {
                        g.perms[s].loyalty = stat_add(g.perms[s].loyalty, -(picks.len() as i32));
                        g.ext.last_loyalty_cost = picks.len() as u8;
                    }
                    picks.iter().map(|&i| g.perms[i].id).collect()
                });
                for id in ids.unwrap_or_default() {
                    if let Some(i) = self.idx(id) {
                        self.untap_one(i);
                    }
                }
            }
            // Thomil, the Destroyer.
            "special: a creature for three black mana" => {
                let cands = self.mine(me, |x| x.is_creature());
                let least = cands.iter().copied().min_by(|&a, &b| self.worth(a).total_cmp(&self.worth(b)));
                let bot = least.filter(|&i| self.worth(i) < 3.5 && self.wants_mana(me, 3));
                if let Some(i) = self.h_pick(me, &cands, "Sacrifice a creature for {B}{B}{B}?", bot, true) {
                    self.sacrifice(i);
                    self.players[me].pool = self.players[me].pool.saturating_add(3);
                }
            }
            // Greensleeves.
            "special: permanents among three milled" => {
                let before = self.players[me].graveyard.len();
                self.mill(me, 3);
                let pl = &self.players[me];
                let mut go: Vec<usize> = (before.min(pl.graveyard.len())..pl.graveyard.len())
                    .filter(|&k| pl.cards[pl.graveyard[k] as usize].is_permanent())
                    .collect();
                let any = !go.is_empty();
                while let Some(k) = go.pop() {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].hand.push(c);
                }
                if any {
                    self.emit(Ev::LeavesGraveyard, me, None);
                }
            }
            "special: your creatures are 8/8 with trample" => {
                let ts = self.stamp();
                for i in self.mine(me, |x| x.is_creature()) {
                    let x = &mut self.perms[i];
                    x.temp_base = Some((8, 8));
                    x.temp_base_ts = ts;
                    x.grant_eot(TRAMPLE, ts);
                }
                self.recalc();
            }
            // Nivea. (A bot saves an attacker that would die for less than it is worth, or
            // that can do nothing.)
            "special: out of combat, untapped" => {
                let Some(i) = ctx.subject.and_then(|id| self.idx(id)) else { return };
                let id = self.perms[i].id;
                let blockers: Vec<usize> =
                    self.ext.block_of.iter().filter(|e| e.1 == id).filter_map(|e| self.idx(e.0)).collect();
                let x = &self.perms[i];
                let hit: i32 = blockers.iter().map(|&b| self.perms[b].p as i32).sum();
                let dies = hit >= (x.t - x.damage) as i32 || blockers.iter().any(|&b| self.perms[b].has(DEATHTOUCH));
                let kill = blockers
                    .iter()
                    .filter(|&&b| self.perms[b].t - self.perms[b].damage <= x.p || x.has(DEATHTOUCH))
                    .map(|&b| self.worth(b))
                    .fold(0.0, f32::max);
                let bot = if dies { kill < self.worth(i) } else { kill == 0.0 && !x.has(TRAMPLE) };
                if self.h_yes(me, "Untap the blocked creature and remove it from combat?", bot) {
                    self.untap_one(i);
                    if let Some(i) = self.idx(id) {
                        self.perms[i].attacking = false;
                        self.ext.mbc.removed.push(id);
                        self.recalc();
                    }
                }
            }
            // Joven and Chandler.
            "special: a counter for each mana of its value" => {
                if let Some(i) = src {
                    self.add_counters(i, ctx.x.unwrap_or(0));
                }
            }
            // Lyna.
            "special: a shadow counter" => {
                if let Some(i) = self.special_perm(ctx, label, "Put a shadow counter on which creature?") {
                    if !self.ext.announcing {
                        self.put_other_counters(i, me, 1);
                        let id = self.perms[i].id;
                        self.ext.mbc.shadow.push(id);
                    }
                }
            }
            // Grizzlegom.
            "special: something for each basic land type" => {
                let n = self.lands_of(me, "plains");
                self.creatures(me, n, (1, 1), 0, &["soldier"], 1, false);
                self.draw(me, self.lands_of(me, "island") as u32);
                let n = self.lands_of(me, "swamp");
                for o in self.opponents(me) {
                    self.lose_life(o, n);
                }
                let n = self.lands_of(me, "mountain");
                if let Some(i) = self.src_idx(ctx).filter(|_| n > 0) {
                    self.add_counters(i, n);
                }
                self.gain_life(me, self.lands_of(me, "forest"));
            }
            // Maular.
            "special: twice as large this turn" => {
                if let Some(i) = ctx.subject.and_then(|id| self.idx(id)) {
                    let x = &mut self.perms[i];
                    x.temp_p = stat_add(x.temp_p, x.p.max(0) as i32);
                    x.temp_t = stat_add(x.temp_t, x.t.max(0) as i32);
                    self.recalc();
                }
            }
            // Gustha. (A bot puts back its least useful cards, the better one on top.)
            "special: brainstorm" => {
                self.draw(me, 3);
                for left in (1..=2).rev() {
                    let all: Vec<usize> = (0..self.players[me].hand.len()).collect();
                    let bot = ai::discard_choice(self, me);
                    let prompt = format!("Put which card on top of your library? ({left} to go)");
                    let Some(k) = self.h_card(me, me, super::human::Pile::Hand, &all, &prompt, bot, false) else { break };
                    let c = self.players[me].hand.remove(k);
                    self.players[me].library.push(c);
                }
            }
            // Grandmother Goby: the spell just cast, right under this on the stack.
            "special: merfolk instead of the spell" => {
                let Some(k) = self.stack.iter().rposition(|x| matches!(x.kind, StackKind::Spell(_)) && x.ctrl as usize == me) else {
                    return;
                };
                let (mut n, mut stays) = (0, false);
                if let StackKind::Spell(sp) = &self.stack[k].kind {
                    let c = self.card((sp.list as u8, sp.idx));
                    stays = sp.protected || self.uncounterable(me, c, sp.spell_types);
                    // (Cast without paying: nothing was spent.)
                    if !matches!(sp.src, super::Src::Exile(usize::MAX)) {
                        n = self.ext.mana_spent_cast;
                    }
                }
                // (The cast is waiting for the triggers above the spell: it is marked, and
                // leaves the stack as a countered spell once they are done, as for ward.)
                if let (false, StackKind::Spell(sp)) = (stays, &mut self.stack[k].kind) {
                    sp.targets.get_or_insert_default().warded = true;
                }
                self.creatures(me, n, (1, 1), 0, &["merfolk"], 1 << 1, false);
            }
            // Homer, the Hermit: the players are chosen as it resolves.
            "special: target players mill for each crab" => {
                let kinds = ["crab", "lobster", "nautilus", "starfish", "trilobite"];
                let n = 2 * self.mine(me, |x| x.subtypes.iter().any(|s| kinds.contains(&s.as_str()))).len() as i32;
                let all: Vec<usize> = (0..self.players.len())
                    .filter(|&o| self.players[o].alive && (o == me || !self.player_hexproof(o)))
                    .collect();
                let who = |o: usize| if o == me { "you".to_string() } else { format!("P{o}") };
                let chosen = self.many_players(ctx, |g| {
                    all.into_iter().filter(|&o| g.h_yes(me, &format!("Mill {n}: target {}?", who(o)), o != me)).collect()
                });
                for o in chosen {
                    self.mill(o, n);
                }
            }
            // Rikala.
            "special: the tide rises or falls" => {
                if let Some(i) = src {
                    self.put_other_counters(i, me, 1);
                    if self.perms[i].other_counters >= 4 {
                        self.perms[i].other_counters = 0;
                    }
                    self.recalc();
                }
            }
            // Uugguu.
            "special: two 2/2 copies of the dead" => {
                let died = |g: &Self| g.ext.mbc.died.iter().rev().find(|d| Some(d.0) == ctx.subject).map(|d| d.1);
                let Some(r) = died(self) else { return };
                let n = self.tokens_made(me, 2, true);
                self.tokens_of_card(me, r, n, |x| {
                    (x.base_p, x.base_t, x.p, x.t) = (2, 2, 2, 2);
                    x.types &= !T_LEGENDARY;
                });
                self.recalc();
            }
            // The Weaver King. (Of each opponent, the best creature.)
            "special: mills, and takes a creature from each" => {
                if let (Some(o), Some(x)) = (self.ext.that_player, self.src_perm(ctx)) {
                    self.mill(o as usize, x.hit_amount as i32);
                }
                let mut taken = Vec::new();
                for o in self.opponents(me) {
                    let pl = &self.players[o];
                    let cands: Vec<usize> = (0..pl.graveyard.len())
                        .filter(|&k| self.ext.mbc.milled.contains(&((o as u8, pl.graveyard[k]), pl.grave_stamp(pl.graveyard[k]))))
                        .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(T_CREATURE))
                        .collect();
                    let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                    let best = cands.iter().copied().max_by(|&a, &b| v(a).total_cmp(&v(b)));
                    let pick = self.h_card(me, o, super::human::Pile::Graveyard, &cands, "Take which creature card?", best, false);
                    taken.extend(pick.map(|k| (o, pl.graveyard[k])));
                }
                for (o, c) in taken {
                    if let Some(k) = self.players[o].graveyard.iter().rposition(|&x| x == c) {
                        self.players[o].graveyard.remove(k);
                        self.emit(Ev::LeavesGraveyard, o, None);
                        self.enter_card(o, c, me, false);
                    }
                }
            }
            // Kuroki. (A bot with few cards in hand takes four.)
            "special: four cards for a spell of theirs, or two counters" => {
                let bot = self.opponents(me).into_iter().filter(|&o| !self.player_hexproof(o)).max_by_key(|&o| self.players[o].hand.len());
                let Some(o) = self.player_target(ctx, |g| if g.is_human(me) { g.h_choose_opponent(me, 0, true) } else { bot }) else { return };
                let yes = self.players[o].hand.len() <= 3 && self.players[o].library.len() > 8;
                if !self.h_yes(o, &format!("Draw four cards? (P{me} may then cast a spell from your hand for free.)"), yes) {
                    if let Some(i) = self.src_idx(ctx) {
                        self.add_counters(i, 2);
                    }
                    return;
                }
                self.draw(o, 4);
                let pl = &self.players[o];
                let all: Vec<usize> = (0..pl.hand.len())
                    .filter(|&k| !pl.cards[pl.hand[k] as usize].is(T_LAND))
                    .filter(|&k| self.free_cast_legal(me, (o as u8, pl.hand[k])))
                    .collect();
                let v = |k: usize| pl.cards[pl.hand[k] as usize].value;
                let best = all
                    .iter()
                    .copied()
                    .filter(|&k| self.free_cast_useful(me, (o as u8, pl.hand[k])))
                    .max_by(|&a, &b| v(a).total_cmp(&v(b)));
                if let Some(k) = self.h_card(me, o, super::human::Pile::Hand, &all, "Cast which spell for free? (or none)", best, true) {
                    let c = self.players[o].hand.remove(k);
                    self.cast_foreign(me, (o as u8, c), false);
                }
            }
            // Miss Highwater.
            "special: a contract for seven cards" => {
                let Some(o) = self.ext.that_player.map(|o| o as usize).filter(|&o| self.players[o].alive) else { return };
                if self.ext.mbc.contracts.iter().any(|c| c.0 as usize == o) {
                    return;
                }
                let pl = &self.players[o];
                let bot = pl.hand.len() <= 4 && pl.library.len() > 12;
                if self.h_yes(o, "Discard your hand, draw seven cards and sign the contract?", bot) {
                    while let Some(c) = self.players[o].hand.pop() {
                        self.put_discarded(o, c);
                    }
                    self.draw(o, 7);
                    self.ext.mbc.contracts.push((o as u8, me as u8));
                }
            }
            // Olinda: one slot, up to one creature of each opponent.
            "special: an odor counter for each opponent" => {
                let t = crate::abilities::target_of("creature an opponent controls", false);
                let ids = self.many_targets(ctx, &t, |g| {
                    let mut out = Vec::new();
                    for o in g.opponents(me) {
                        let mut cands = g.mine(o, |x| x.is_creature() && !g.ext.mbc.odor.contains(&x.id));
                        cands.retain(|&i| g.legal_now(ctx, &t, g.perms[i].id));
                        let best = g.best_of(&cands);
                        let pick = g.h_pick(me, &cands, "Put an odor counter on which creature? (or none)", best, true);
                        out.extend(pick.map(|i| g.perms[i].id));
                    }
                    out
                });
                for id in ids.unwrap_or_default() {
                    if let Some(i) = self.idx(id).filter(|_| !self.ext.mbc.odor.contains(&id)) {
                        self.put_other_counters(i, me, 1);
                        self.ext.mbc.odor.push(id);
                    }
                }
            }
            // Sifa Grent.
            "special: their top two cards, free this turn" => {
                let until = self.play_until(me, false, false);
                for o in self.opponents(me) {
                    for c in self.take_top(o, 2) {
                        self.may_play_exiled(me, (o as u8, c), until);
                        if let Some(p) = self.players[me].playable.last_mut() {
                            p.free = true;
                        }
                    }
                }
            }
            // Tresserhorn's Lord. (A bot pays with creatures worth less than he is.)
            "special: him or three creatures, 3 life and three cards" => {
                let bot = self.opponents(me).into_iter().filter(|&o| !self.player_hexproof(o)).min_by_key(|&o| self.players[o].hand.len());
                let o = self.player_target(ctx, |g| if g.is_human(me) { g.h_choose_opponent(me, 0, true) } else { bot });
                if self.ext.announcing {
                    return;
                }
                let mut own = self.mine(me, |x| x.is_creature());
                own.sort_by(|&a, &b| self.worth(a).total_cmp(&self.worth(b)));
                if let Some(o) = o.filter(|_| own.len() >= 3 && self.players[me].life >= 3) {
                    let three = own[..3].to_vec();
                    let cost: f32 = three.iter().map(|&i| self.worth(i)).sum();
                    let him = src.map_or(0.0, |i| self.worth(i));
                    let bot = src.is_some_and(|s| !three.contains(&s)) && cost < him && self.players[me].life > 6;
                    if self.h_yes(me, "Sacrifice three creatures, pay 3 life and have that opponent draw three cards? (Or sacrifice him.)", bot) {
                        let pick = self.h_pick_n(me, &own, "Sacrifice which three creatures?", &three, 3, 3);
                        let ids: Vec<u32> = pick.into_iter().map(|i| self.perms[i].id).collect();
                        self.sacrifice_all(&ids);
                        self.lose_life(me, 3);
                        self.draw(o, 3);
                        return;
                    }
                }
                if let Some(i) = self.src_idx(ctx) {
                    self.sacrifice(i);
                }
            }
            // Ashaya's Enduring Bond.
            "special: discover the mana spent" => {
                let spent = &self.ext.mbc.spent;
                let n = ctx.card_ref.and_then(|r| spent.iter().rev().find(|e| e.0 == r)).map_or(0, |e| e.1);
                self.discover(me, n);
            }
            // The Everforger.
            "special: may copy the permanent spell once a turn" => {
                let Some((r, false)) = self.casting else { return };
                if !self.mbc_done(ctx, "copy") && self.h_yes(me, "Copy that spell? (Only once this turn.)", true) {
                    self.mbc_once(ctx, "copy");
                    self.token_of(me, r, |_| {});
                }
            }
            // Elda. (The opponent with the fewest creatures.)
            "special: demonstrate" => {
                let Some((r, false)) = self.casting else { return };
                if !self.h_yes(me, "Demonstrate: copy that creature spell? (An opponent copies it too.)", true) {
                    return;
                }
                let least = self.opponents(me).into_iter().min_by_key(|&o| (self.mine(o, |x| x.is_creature()).len(), self.players[o].life));
                let o = self.h_choose_opponent(me, 0, false).filter(|_| self.is_human(me)).or(least);
                self.token_of(me, r, |_| {});
                if let Some(o) = o {
                    self.token_of(o, r, |_| {});
                }
            }
            // Selenia.
            "special: a curse on an opponent" => {
                let bot = self.opponents(me).into_iter().filter(|&o| !self.player_hexproof(o)).min_by_key(|&o| self.players[o].life);
                let Some(o) = self.player_target(ctx, |g| if g.is_human(me) { g.h_choose_opponent(me, 0, true) } else { bot }) else { return };
                for id in self.tokens_named(me, "Selenia's Curse", 1, false) {
                    self.ext.mbc.curses.push((id, o as u8));
                }
            }
            // Feroz, Ulgrotha's Warden.
            "special: a card, and a permanent from the hand" => {
                self.draw(me, 1);
                let pl = &self.players[me];
                let all: Vec<usize> = (0..pl.hand.len())
                    .filter(|&k| {
                        let c = &pl.cards[pl.hand[k] as usize];
                        c.is_permanent() && c.mv <= 4
                    })
                    .collect();
                let v = |k: usize| {
                    let c = &pl.cards[pl.hand[k] as usize];
                    (c.mv, c.value)
                };
                let best = all.iter().copied().max_by(|&a, &b| v(a).0.cmp(&v(b).0).then(v(a).1.total_cmp(&v(b).1)));
                if let Some(k) = self.h_card(me, me, super::human::Pile::Hand, &all, "Put which card onto the battlefield? (or none)", best, true) {
                    let c = self.players[me].hand.remove(k);
                    self.enter_card(me, c, me, false);
                }
            }
            // Jet Collector: a card of mana value X (`Game::choose_x`, `mbc_pick_x`).
            "special: a creature of mana value x back" => {
                let target = self.grave_target(ctx, |g| {
                    let pl = &g.players[me];
                    let all: Vec<usize> = (0..pl.graveyard.len())
                        .filter(|&k| {
                            let c = &pl.cards[pl.graveyard[k] as usize];
                            c.is(T_CREATURE) && Some(c.mv as i32) == ctx.x
                        })
                        .collect();
                    let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                    let best = all.iter().copied().max_by(|&a, &b| v(a).total_cmp(&v(b)));
                    let pick = g.h_card(me, me, super::human::Pile::Graveyard, &all, "Return which creature card?", best, false);
                    pick.map(|k| (me, k))
                });
                if let Some((_, k)) = target {
                    let c = self.players[me].graveyard.remove(k);
                    self.emit(Ev::LeavesGraveyard, me, None);
                    if let Some(i) = self.enter_card(me, c, me, false) {
                        self.perms[i].finality = true;
                    }
                }
            }
            "special: the case is solved" => self.ext.mbc.solved.extend(ctx.src),
            // Pearl Collector.
            "special: lifelink for good" => {
                let me_id = ctx.src;
                if let Some(i) = self.special_perm(ctx, label, "Which creature perpetually gains lifelink?").filter(|&i| Some(self.perms[i].id) != me_id) {
                    self.perms[i].kw |= LIFELINK;
                    if let (Some(r), false) = (self.perms[i].card, self.perms[i].is_token()) {
                        self.ext.mbc.perpetual.push((r, LIFELINK));
                    }
                    self.recalc();
                }
            }
            // Dragon's Smile.
            "special: their top cards, for this turn" => {
                let Some(o) = self.ext.that_player.map(|o| o as usize) else { return };
                let n = self.src_perm(ctx).map_or(0, |x| x.hit_amount.max(0));
                let until = self.play_until(me, false, false);
                for c in self.take_top(o, n as usize) {
                    self.may_play_exiled(me, (o as u8, c), until);
                }
            }
            // Zagorka. (A bot takes the land unless it could kill her player next turn, or has
            // no one else to attack.)
            "special: a sanctum for each player who wants one" => {
                let n = self.players.len();
                for o in (0..n).map(|k| (me + k) % n) {
                    if !self.players[o].alive {
                        continue;
                    }
                    let power: i32 = self.mine(o, |x| x.is_creature()).iter().map(|&i| self.perms[i].p as i32).sum();
                    let others = self.opponents(o).iter().any(|&q| q != me);
                    let bot = o == me || others && power < self.players[me].life || power == 0;
                    let cost = if o == me { String::new() } else { format!(" (You can't attack P{me} on your next turn.)") };
                    if self.h_yes(o, &format!("Create a tapped Sanctum?{cost}"), bot)
                        && !self.tokens_of(o, me, "Sanctum", 1, true).is_empty()
                        && o != me
                    {
                        self.ext.mbc.truces.push((o as u8, me as u8));
                    }
                }
            }
            // Tsagan.
            "special: +1/+0 for each first or double striker" => {
                let n = self.mine(me, |x| x.is_creature() && x.has(FIRST_STRIKE | DOUBLE_STRIKE)).len();
                for i in self.mine(me, |x| x.is_creature()) {
                    self.perms[i].temp_p = stat_add(self.perms[i].temp_p, n as i32);
                }
                self.recalc();
            }
            "special: three cards, one for the highest number" => self.itazura(ctx),
            // Massimo.
            "special: exiles a one-mana spell for a creature" => {
                let id = ctx.subject.or(ctx.src);
                if let Some((o, k)) = self.special_card(ctx, label, "Exile which card, for the creature to copy?") {
                    let c = self.players[o].graveyard.remove(k);
                    self.players[o].exile.push(c);
                    self.emit(Ev::LeavesGraveyard, o, None);
                    self.ext.mbc.taught.extend(id.map(|id| (id, (o as u8, c))));
                }
            }
            // The Unluckiest Planeswalker.
            "special: a mana, and a gremlin for an aura" => {
                self.players[me].pool = self.players[me].pool.saturating_add(1);
                self.ext.mbc.aura_mana[me % 8] += 1;
            }
            "special: a new hand by the auras" => {
                for c in std::mem::take(&mut self.players[me].hand) {
                    self.put_discarded(me, c);
                }
                let n = self.mine(me, |x| x.is(T_AURA)).len() as u32;
                self.draw(me, 2 * n);
                for k in 0..self.ext.mbc.curses.len() {
                    let (id, p) = self.ext.mbc.curses[k];
                    if p as usize == me && self.idx(id).is_some() {
                        if let Some(o) = self.h_choose_opponent(me, 0, false) {
                            self.ext.mbc.curses[k].1 = o as u8;
                        }
                    }
                }
            }
            // Glava: of the spell or ability that triggered it, still on the stack.
            "special: x becomes 5" => {
                if self.mbc_done(ctx, "x") {
                    return;
                }
                let at = self.stack.iter().rposition(|s| match &s.kind {
                    StackKind::Spell(_) => ctx.x == Some(s.id as i32),
                    StackKind::Ability(q) => ctx.x.is_none() && q.source.is_some() && q.source == ctx.subject && q.x.is_some(),
                });
                let Some(at) = at else { return };
                let now = match &self.stack[at].kind {
                    StackKind::Spell(s) => s.x.unwrap_or(0),
                    StackKind::Ability(q) => q.x.unwrap_or(0),
                };
                if !self.h_yes(me, &format!("X is {now}. Have it become 5? (Only once this turn.)"), now < 5) {
                    return;
                }
                self.mbc_once(ctx, "x");
                match &mut self.stack[at].kind {
                    StackKind::Spell(s) => (s.x, s.x_paid) = (Some(5), Some(5)),
                    StackKind::Ability(q) => q.x = Some(5),
                }
                if ctx.x.is_some() {
                    self.cur_x = Some(5);
                }
            }
            // The Madcap Jester.
            "special: their top cards exiled" => {
                for o in self.opponents(me) {
                    let cards = self.take_top(o, 1);
                    self.players[o].exile.extend(cards);
                }
            }
            "special: play what was exiled from a library" => {
                let Some(cards) = ctx.x.and_then(|k| self.ext.mbc.jested.get(k as usize)).map(|e| e.1.clone()) else { return };
                let until = self.play_until(me, true, false);
                for r in cards {
                    if self.unexile(r.0 as usize, r.1) {
                        self.may_play_exiled(me, r, until);
                        self.ext.later.any_mana.push(r);
                    }
                }
            }
            // Jeweled Amulet: what was noted as it was paid for (`Game::note_mana`).
            "special: a charge of the mana spent" => {
                if let Some(i) = src {
                    self.put_other_counters(i, me, 1);
                }
            }
            // Sash and Waistcoat.
            "special: manifests the top card" => {
                self.manifest(me);
            }
            "special: can't be blocked this combat" => {
                if let Some(i) = ctx.subject.and_then(|id| self.idx(id)) {
                    let ts = self.stamp();
                    self.perms[i].grant_eot(UNBLOCKABLE, ts);
                    self.recalc();
                }
            }
            // The Chief Magistrate.
            "special: you become the monarch" => self.crown(me),
            "special: a goblin, and the monarch's tokens copied" => {
                self.creatures(me, 1, (2, 1), HASTE, &["goblin"], 1 << 3, false);
                if self.ext.mbc.monarch == Some(me as u8) {
                    let text = "for each creature token you control, create a token that's a copy of it";
                    self.token_copies(&Ctx { text, ..ctx.clone() }, 1);
                }
            }
            _ => debug_assert!(false, "no code for {label}"),
        }
    }

    /// The counters (not +1/+1) on the source, as it is or last was.
    fn src_perm_counters(&self, ctx: &Ctx) -> u32 {
        let now = self.src_idx(ctx).map(|i| self.perms[i].other_counters);
        now.or(ctx.snap.as_ref().map(|x| x.other_counters)).unwrap_or(0).max(0) as u32
    }

    /// See `Game::resolve_later`.
    pub(crate) fn mbc_later(&mut self, ctx: &Ctx, what: &str) {
        let me = ctx.ctrl;
        match what {
            "put that exiled land onto the battlefield tapped" => {
                let Some(c) = ctx.subject.map(|c| c as u16) else { return };
                if self.players[me].exile.contains(&c) {
                    if let Some(i) = self.return_from_exile(me, c, me) {
                        self.perms[i].tapped = true;
                    }
                }
            }
            ODOR => self.lose_life(me, 2),
            ASSISTED => {
                self.draw(me, 1);
                if let Some(o) = ctx.x.map(|o| o as usize).filter(|&o| self.players[o].alive) {
                    self.draw(o, 1);
                }
            }
            GERM => {
                if let Some(g) = self.new_token(me, me, None, Tok::Germ) {
                    let x = &mut self.perms[g];
                    x.sick = true;
                    x.colors = 1 << 2;
                    x.subtypes = vec!["phyrexian".into(), "germ".into()];
                    let id = self.perms[g].id;
                    if let Some(e) = self.src_idx(ctx) {
                        self.attach_to(e, id);
                    }
                    if let Some(g) = self.idx(id) {
                        self.after_enter(g);
                    }
                }
            }
            GREMLIN => {
                self.creatures(me, 1, (1, 1), 0, &["gremlin"], 1 << 3, false);
            }
            MASSIMO => {
                let Some(r) = ctx.card_ref.filter(|r| self.players[r.0 as usize].exile.contains(&r.1)) else { return };
                let name = &self.card(r).name;
                if self.free_cast_legal(me, r) && self.h_yes(me, &format!("Cast a copy of {name}?"), self.free_cast_useful(me, r)) {
                    self.cast_foreign(me, r, true);
                }
            }
            "conjure a chitterspitter" => {
                if let Some((list, c)) = self.made_ref(me, "Chitterspitter") {
                    self.enter_card(list as usize, c, me, false);
                }
            }
            _ => debug_assert!(false, "no code for {what}"),
        }
    }

    /// "If you would create one or more tokens, you may create that many Clue tokens instead"
    /// (Flitwing): does player `p`, about to create a `tok` token? Asked once an effect. (A bot
    /// changes Food, Blood and Map tokens.)
    fn clue_instead(&mut self, p: usize, tok: &Tok) -> bool {
        if *tok == Tok::Clue || self.statics(p, None, FLITWING) == 0 {
            return false;
        }
        let now = self.ext.effect_serial;
        if let Some((at, q, said)) = self.ext.mbc.clues {
            if (at, q as usize) == (now, p) {
                return said;
            }
        }
        let yes = self.h_yes(p, "Create Clue tokens instead of those tokens?", matches!(tok, Tok::Food | Tok::Blood | Tok::Map));
        self.ext.mbc.clues = Some((now, p as u8, yes));
        yes
    }

    /// Does player `p` get a Clue instead of the `tok` token they are about to create?
    pub(crate) fn mbc_token(&mut self, p: usize, tok: &Tok) -> bool {
        if std::mem::take(&mut self.ext.mbc.becomes) || !self.clue_instead(p, tok) {
            return false;
        }
        self.make_item(p, "clue");
        true
    }

    /// ... or that many instead of `n` of them: how many are still to be made.
    pub(crate) fn mbc_tokens(&mut self, p: usize, n: i32, tok: &Tok) -> i32 {
        if !self.ext.later.on || n <= 0 || !self.clue_instead(p, tok) {
            return n;
        }
        for _ in 0..n {
            self.make_item(p, "clue");
        }
        0
    }

    /// Player `p` discarded a card, or chose a target or mode, at random, flipped a coin or
    /// rolled a die (Chira). (Discarding is all the cards here do of these.)
    pub(crate) fn mbc_random(&mut self, p: usize) {
        if self.ext.later.on {
            self.fire_text(CHIRA, |x| x.ctrl as usize == p, None, None);
        }
    }

    /// The first spell of player `p`'s turn has assist (Yume): how much of the generic mana
    /// `cost` another player pays, and who. (A bot pays {1}, for the card it draws, when it
    /// has more mana than that.)
    pub(crate) fn assist(&mut self, p: usize, cost: &Mana) -> Option<(usize, u32)> {
        if !self.ext.later.on
            || self.active != p
            || cost.generic == 0
            || self.players[p].spells_this_turn > 0
            || self.statics(p, None, YUME) == 0
        {
            return None;
        }
        let most = |g: &Self, o: usize| g.mana_available(o).min(cost.generic as u32);
        let who: Vec<usize> = self.opponents(p).into_iter().filter(|&o| most(self, o) > 0).collect();
        let bot = (0..who.len()).max_by_key(|&k| self.mana_available(who[k]));
        let o = who[self.h_choose(p, "Ask which player to help pay (assist)?", || who.iter().map(|o| format!("P{o}")).collect(), bot, true)?];
        let bot = usize::from(self.mana_available(o) >= 2 && !self.players[o].library.is_empty());
        let max = most(self, o);
        let list = || (0..=max).map(|k| format!("{{{k}}}")).collect();
        let n = self.h_choose(o, &format!("Pay how much for P{p}'s spell? (If any, you and P{p} each draw a card.)"), list, Some(bot), false)? as u32;
        if n == 0 || !self.pay(o, &Mana::generic(n)) {
            return None;
        }
        self.note(|| format!("  P{o} pays {{{n}}} of it"));
        Some((o, n))
    }

    /// Player `p` cast a spell player `o` helped to pay for.
    pub(crate) fn assisted(&mut self, p: usize, o: usize) {
        for _ in 0..self.statics(p, None, YUME) {
            let mut q = self.pending_of(p, (p as u8, NO_CARD), super::later::LATER_BASE + super::later::later_index(ASSISTED));
            q.x = Some(o as i32);
            self.pending.push(q);
        }
    }

    /// Player `p` paid for a spell; their pool held `before` then. Mana of The Unluckiest
    /// Planeswalker spent on an Aura makes a Gremlin.
    pub(crate) fn mbc_paid(&mut self, p: usize, before: u8, aura: bool) {
        let have = self.ext.mbc.aura_mana[p % 8].min(before);
        let now = self.players[p].pool;
        let used = if aura { have.min(before.saturating_sub(now)) } else { have.saturating_sub(now) };
        self.ext.mbc.aura_mana[p % 8] = have - used;
        for _ in 0..if aura { used } else { 0 } {
            let q = self.pending_of(p, (p as u8, NO_CARD), super::later::LATER_BASE + super::later::later_index(GREMLIN));
            self.pending.push(q);
        }
    }

    /// Player `p` cast a permanent spell with {X} in its cost (`spell`: on the stack), or
    /// activated such an ability of `source`.
    pub(crate) fn mbc_x(&mut self, p: usize, spell: Option<u32>, source: Option<u32>) {
        self.fire_text(GLAVA, |x| x.ctrl as usize == p, source, spell.map(|k| k as i32));
    }

    /// The libraries and exiles of player `p`'s opponents, if The Madcap Jester watches them.
    pub(crate) fn jester_watches(&self, p: usize) -> Option<Vec<(usize, Vec<u16>, Vec<u16>)>> {
        if !self.ext.later.on || !self.perms.iter().any(|x| x.ctrl as usize == p && self.abilities_of(x).iter().any(|a| a.text.starts_with(JESTER))) {
            return None;
        }
        let sorted = |mut v: Vec<u16>| {
            v.sort_unstable();
            v
        };
        let of = |o: usize| (o, sorted(self.players[o].library.iter().copied().collect()), sorted(self.players[o].exile.clone()));
        Some(self.opponents(p).into_iter().map(of).collect())
    }

    /// What player `p`'s ability exiled from those libraries triggers.
    pub(crate) fn jester_saw(&mut self, p: usize, before: Vec<(usize, Vec<u16>, Vec<u16>)>) {
        let mut cards: Vec<CardRef> = Vec::new();
        for (o, library, exile) in before {
            let count = |v: &[u16], c: u16| v.iter().filter(|&&x| x == c).count();
            let pl = &self.players[o];
            let left: Vec<u16> = pl.library.iter().copied().collect();
            let mut seen: Vec<u16> = Vec::new();
            for &c in &pl.exile {
                if !seen.contains(&c) {
                    seen.push(c);
                    let new = count(&pl.exile, c).saturating_sub(count(&exile, c));
                    let gone = count(&library, c).saturating_sub(count(&left, c));
                    cards.extend(std::iter::repeat_n((o as u8, c), new.min(gone)));
                }
            }
        }
        if !cards.is_empty() {
            let key = self.ext.mbc.jested.len() as u32;
            self.ext.mbc.jested.push((key, cards));
            self.fire_text(JESTER, |x| x.ctrl as usize == p, None, Some(key as i32));
        }
    }

    /// Is permanent `x` a Jeweled Amulet: what it makes now (0: nothing).
    pub(crate) fn amulet(&self, x: &Perm) -> Option<u8> {
        if !self.ext.later.on || !x.is(T_ARTIFACT) || !self.abilities_of(x).iter().any(|a| a.text.contains("add one mana of ~'s last noted type")) {
            return None;
        }
        let noted = self.ext.mbc.noted.iter().rev().find(|n| n.0 == x.id);
        Some(noted.filter(|_| x.other_counters > 0).map_or(0, |n| n.1))
    }

    /// Permanent `i` is tapped for mana: the Amulet's counter goes.
    pub(crate) fn mbc_tapped_for_mana(&mut self, i: usize) {
        if self.amulet(&self.perms[i]).is_some() {
            self.perms[i].other_counters = 0;
        }
    }

    /// Notes the type of mana spent on the Amulet `id`: `before`, the sources and the floating
    /// mana there were. (Mana of several types: its controller says which it was.)
    pub(crate) fn note_mana(&mut self, p: usize, id: u32, before: &[(u32, u8)], pool: [u8; 6]) {
        let used = before.iter().find(|s| self.idx(s.0).is_none_or(|i| self.perms[i].tapped));
        let now = if self.is_human(p) { self.pool_get() } else { pool };
        let mut mask = match (0..6).find(|&c| now[c] < pool[c]) {
            Some(c) => 1 << c,
            None => used.map_or(COLORLESS, |s| s.1),
        };
        if mask.count_ones() > 1 {
            let names = ["{W}", "{U}", "{B}", "{R}", "{G}", "{C}"];
            let all: Vec<usize> = (0..6).filter(|&c| mask >> c & 1 == 1).collect();
            // (A bot: the colour its cards ask for most.)
            let pl = &self.players[p];
            let asks = |c: usize| if c < 5 { pl.cards.iter().map(|x| x.cost.pips[c] as u32).sum() } else { 0u32 };
            let bot = (0..all.len()).max_by_key(|&k| (asks(all[k]), 9 - k));
            let k = self.h_choose(p, "Which type of mana was spent?", || all.iter().map(|&c| names[c].into()).collect(), bot, false).unwrap_or(0);
            mask = 1 << all[k];
        }
        self.ext.mbc.noted.retain(|n| n.0 != id);
        self.ext.mbc.noted.push((id, mask));
    }

    /// Is `x` a Mount (Jandor)?
    fn mount(&self, x: &Perm) -> bool {
        x.is_creature() && x.subtypes.iter().any(|s| MOUNTS.contains(&s.as_str())) && self.statics(x.ctrl as usize, None, JANDOR) > 0
    }

    /// Can player `p` saddle creature `id` now: the creatures a bot would tap (power 2 or more).
    pub(crate) fn saddlers(&self, p: usize, id: u32) -> Vec<u32> {
        let ok = self.ext.later.on
            && self.sorcery_timing(p)
            && self.idx(id).is_some_and(|i| self.perms[i].ctrl as usize == p && self.mount(&self.perms[i]));
        if ok { ai::crew_tappers(self, p, 2, id) } else { Vec::new() }
    }

    /// Player `p` saddles `id`, tapping other creatures with total power 2 or more.
    pub(crate) fn saddle(&mut self, p: usize, id: u32) -> bool {
        let mut by = self.saddlers(p, id);
        if by.is_empty() {
            return false;
        }
        if self.is_human(p) {
            let cands = self.mine(p, |x| x.is_creature() && !x.tapped && x.id != id);
            let bot: Vec<usize> = by.iter().filter_map(|&k| self.idx(k)).collect();
            let prompt = format!("Saddle {}: tap creatures with total power 2 or more", self.id_desc(id));
            let picks = self.h_pick_n(p, &cands, &prompt, &bot, 0, cands.len());
            if picks.iter().map(|&i| self.perms[i].p.max(0)).sum::<i16>() < 2 {
                return false;
            }
            by = picks.iter().map(|&i| self.perms[i].id).collect();
        }
        for k in by {
            if let Some(i) = self.idx(k) {
                self.perms[i].tapped = true;
                self.became_tapped(k);
            }
        }
        let d = self.id_desc(id);
        self.note(|| format!("P{p} saddles {d}"));
        self.ext.mbc.saddled.push(id);
        true
    }

    /// A bot about to attack saddles the Mounts that can, with creatures that can't or that
    /// are smaller.
    pub(crate) fn saddle_up(&mut self, p: usize) {
        if !self.ext.later.on || self.statics(p, None, JANDOR) == 0 {
            return;
        }
        let ready = self.mine(p, |x| self.mount(x) && !x.tapped && !(x.sick && !x.has(HASTE)) && !x.has(DEFENDER) && x.p > 0);
        let mut ids: Vec<(i16, u32)> = ready.iter().map(|&i| (self.perms[i].p, self.perms[i].id)).collect();
        ids.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (power, id) in ids {
            let there = self.idx(id).is_some_and(|i| !self.perms[i].tapped) && !self.ext.mbc.saddled.contains(&id);
            let by = self.saddlers(p, id);
            let given: i16 = by.iter().filter_map(|&k| self.idx(k)).filter(|&i| !self.perms[i].sick).map(|i| self.perms[i].p).sum();
            if there && !by.is_empty() && given <= power + 1 {
                self.saddle(p, id);
            }
        }
    }

    /// Is `x` face down (a manifested card)?
    pub(crate) fn face_down(&self, x: &Perm) -> bool {
        x.copy_back.is_some() && x.card.is_some_and(|r| self.card(r).made && self.card(r).name == FACE_DOWN)
    }

    /// Player `p` manifests the top card of their library (CR 701.40).
    pub(crate) fn manifest(&mut self, p: usize) -> Option<u32> {
        let model = self.made_ref(p, FACE_DOWN)?;
        let c = self.players[p].library.pop()?;
        let i = self.new_perm(p, p, Some((p as u8, c)), Tok::None);
        self.become_copy(i, model, false, CopyEnds::Never, false);
        let id = self.perms[i].id;
        self.note(|| format!("  P{p} manifests a card"));
        self.after_enter(i);
        Some(id)
    }

    /// What turning the face-down permanent `i` up costs: its mana cost, if it is a creature
    /// card (CR 701.40b).
    pub(crate) fn turn_up_cost(&self, p: usize, i: usize) -> Option<Mana> {
        let x = &self.perms[i];
        if !self.ext.later.on || x.ctrl as usize != p || !self.face_down(x) {
            return None;
        }
        let c = self.card(x.own_card()?);
        (c.is(T_CREATURE) && (c.cost.total() > 0 || c.mv == 0)).then_some(c.cost)
    }

    pub(crate) fn turn_up(&mut self, p: usize, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let Some(cost) = self.turn_up_cost(p, i) else { return false };
        if !self.pay_for(p, &cost, super::Purpose::Any) {
            return false;
        }
        if let Some(i) = self.idx(id) {
            self.end_copy(i);
            let d = self.id_desc(id);
            self.note(|| format!("P{p} turns {d} face up"));
        }
        self.sba();
        true
    }

    /// May any player activate this permanent's ability?
    pub(crate) fn open_to_all(&self, x: &Perm) -> bool {
        self.ext.later.on && self.abilities_of(x).iter().any(|a| a.text.starts_with(OPEN))
    }

    /// The end of bot `p`'s main phase: the mana it has left turns creatures up, and in the
    /// second one manifests with an opponent's Sash and Waistcoat.
    pub(crate) fn mbc_after_main(&mut self, p: usize, second: bool) {
        if !self.ext.later.on {
            return;
        }
        let down: Vec<u32> = self.perms.iter().filter(|x| x.ctrl as usize == p && self.face_down(x)).map(|x| x.id).collect();
        for id in down {
            let cost = self.idx(id).and_then(|i| self.turn_up_cost(p, i));
            if cost.is_some_and(|m| self.can_pay(p, &m)) {
                self.turn_up(p, id);
            }
        }
        for _ in 0..if second { 5 } else { 0 } {
            let theirs = self.perms.iter().filter(|x| x.ctrl as usize != p && self.open_to_all(x)).find_map(|x| {
                let k = self.abilities_of(x).iter().position(|a| a.text.contains("manifest the top card of your library"))?;
                Some((x.id, k))
            });
            let Some((id, k)) = theirs.filter(|_| self.players[p].library.len() > 12) else { break };
            if !self.activate(p, id, k) {
                break;
            }
        }
    }

    /// Takes player `p`'s card `c` out of exile.
    fn unexile(&mut self, p: usize, c: u16) -> bool {
        let at = self.players[p].exile.iter().position(|&x| x == c);
        if let Some(k) = at {
            self.players[p].exile.remove(k);
        }
        at.is_some()
    }

    /// Itazura's three cards. (A bot bids what the best of them it can use costs, up to a
    /// quarter of its life.)
    fn itazura(&mut self, ctx: &Ctx) {
        let me = ctx.ctrl;
        let cards = self.take_top(me, 3);
        self.players[me].exile.extend(cards.iter().copied());
        let castable = |g: &Self, o: usize| -> Vec<u16> {
            cards.iter().copied().filter(|&c| !g.card((me as u8, c)).is(T_LAND) && g.free_cast_legal(o, (me as u8, c))).collect()
        };
        let best = |g: &Self, o: usize| -> Option<u16> {
            let v = |c: u16| g.card((me as u8, c)).value;
            let list = castable(g, o).into_iter().filter(|&c| g.free_cast_useful(o, (me as u8, c)));
            list.max_by(|&a, &b| v(a).total_cmp(&v(b)))
        };
        let names: Vec<String> = cards.iter().map(|&c| self.card((me as u8, c)).name.clone()).collect();
        let mut bids: Vec<(usize, i32)> = Vec::new();
        for o in self.opponents(me) {
            let life = self.players[o].life.max(0);
            let bot = best(self, o).map_or(0, |c| self.card((me as u8, c)).mv as i32).min(life / 4);
            let prompt = format!("Itazura exiled {}. Choose a number: whoever has the highest is dealt that much damage and may cast one for free.", names.join(", "));
            let n = self.h_choose(o, &prompt, || (0..=life).map(|k| k.to_string()).collect(), Some(bot as usize), false);
            bids.push((o, n.map_or(0, |n| n as i32)));
        }
        let Some(most) = bids.iter().map(|b| b.1).max() else { return };
        self.note(|| format!("  numbers: {}", bids.iter().map(|b| format!("P{} {}", b.0, b.1)).collect::<Vec<_>>().join(", ")));
        let top: Vec<usize> = bids.iter().filter(|b| b.1 == most).map(|b| b.0).collect();
        // (A bot: one it kills, else one who can use none of the cards, else the lowest.)
        let bot = (0..top.len()).min_by_key(|&k| (best(self, top[k]).is_some() && self.players[top[k]].life > most, self.players[top[k]].life));
        let k = if top.len() > 1 {
            self.h_choose(me, "Itazura deals the damage to which player?", || top.iter().map(|o| format!("P{o}")).collect(), bot, false).unwrap_or(0)
        } else {
            0
        };
        let o = top[k];
        self.hurt_player(ctx, o, most);
        let mut left = cards.clone();
        let can = castable(self, o);
        let name = |g: &Self, c: u16| g.card((me as u8, c)).name.clone();
        let want = best(self, o).and_then(|c| can.iter().position(|&x| x == c));
        let list = || can.iter().map(|&c| name(self, c)).collect();
        if let Some(k) = self.h_choose(o, "Cast which of them for free? (or none)", list, want, true).filter(|&k| k < can.len()) {
            let c = can[k];
            left.retain({
                let mut one = true;
                move |&x| x != c || !std::mem::take(&mut one)
            });
            self.unexile(me, c);
            self.cast_foreign(o, (me as u8, c), false);
        }
        let v = |k: usize| ai::card_worth(self, me, self.card((me as u8, left[k])));
        let bot = (0..left.len()).max_by(|&a, &b| v(a).total_cmp(&v(b)));
        let list = || left.iter().map(|&c| name(self, c)).collect();
        if let Some(k) = self.h_choose(me, "Put which card into your hand?", list, bot, false).filter(|&k| k < left.len()) {
            if self.unexile(me, left[k]) {
                self.players[me].hand.push(left[k]);
            }
        }
    }

    /// Hela's Arcanum: its modes, up to five pawprints of them, and their targets, chosen as
    /// it is cast (one slot: a target for each mode that has one, in the printed order).
    fn helas_arcanum(&mut self, ctx: &Ctx) {
        let dies = |x: &Perm| x.is_creature() && x.p <= 3 && !x.subtypes.iter().any(|s| s == "zombie");
        let t = crate::abilities::target_of("creature", false);
        // What was chosen as it was cast, or is chosen now.
        let stored = match &self.ext.stored_targets {
            Some(a) if !self.ext.announcing => Some(a.division.clone()),
            _ => None,
        };
        let (plan, targets): (Vec<u8>, Vec<Option<u32>>) = match stored {
            Some(plan) => {
                let ids = self.take_stored_slot().unwrap_or_default();
                let ids = ids.into_iter().map(|id| Some(id).filter(|&id| self.legal_now(ctx, &t, id))).collect();
                (plan.into_iter().map(|m| m as u8).collect(), ids)
            }
            None => self.helas_plan(ctx, &t, &dies),
        };
        if self.ext.announcing {
            self.ext.announce_division = plan.iter().map(|&m| m as i32).collect();
            let mut seen = Vec::new();
            for id in targets.into_iter().flatten() {
                // (A creature chosen for two modes becomes the spell's target once.)
                if seen.contains(&id) {
                    self.ext.announce_out.push(id);
                } else {
                    self.perm_target(ctx, &t, |g| g.idx(id));
                    seen.push(id);
                }
            }
            return;
        }
        let mut targets = targets.into_iter();
        for m in plan {
            match m {
                1 | 2 => {
                    let Some(i) = targets.next().flatten().and_then(|id| self.idx(id)) else { continue };
                    if m == 1 {
                        let ts = self.stamp();
                        self.perms[i].temp_p = stat_add(self.perms[i].temp_p, 1);
                        self.perms[i].grant_eot(DEATHTOUCH, ts);
                        self.recalc();
                    } else {
                        self.perms[i].returns_on_death |= RETURNS;
                    }
                }
                _ => {
                    let ids: Vec<u32> = self.perms.iter().filter(|x| dies(x)).map(|x| x.id).collect();
                    self.destroy_all(&ids);
                }
            }
        }
    }

    /// The modes chosen for Hela's Arcanum (a copy has its original's), by pawprints, and the
    /// target of each that has one.
    fn helas_plan(&mut self, ctx: &Ctx, t: &crate::abilities::Target, dies: &dyn Fn(&Perm) -> bool) -> (Vec<u8>, Vec<Option<u32>>) {
        let me = ctx.ctrl;
        let sum = |g: &Self, f: &dyn Fn(&Perm) -> bool| -> f32 {
            (0..g.perms.len()).filter(|&i| f(&g.perms[i])).map(|i| g.worth(i)).sum()
        };
        let theirs = sum(self, &|x| dies(x) && x.ctrl as usize != me && !x.has(INDESTRUCTIBLE));
        let ours = sum(self, &|x| dies(x) && x.ctrl as usize == me && !x.has(INDESTRUCTIBLE));
        let copied = ctx.card_ref.filter(|_| self.ext.mbc.copied);
        let copied = copied.and_then(|r| self.ext.mbc.plans.iter().find(|x| x.0 == r).map(|x| x.1.clone()));
        let wipe = copied.as_ref().map_or(theirs > ours, |p| p.contains(&3));
        let mut plan: Vec<u8> = match copied {
            Some(p) => p,
            None if self.is_human(me) => {
                let mut plan = Vec::new();
                let mut left = 5u8;
                while left > 0 {
                    let modes = ["+1/+0 and deathtouch (1)", "It comes back tapped if it dies (2)", "Destroy each non-Zombie creature with power 3 or less (3)"];
                    let most = modes.len().min(left as usize);
                    let list = || modes[..most].iter().map(|s| s.to_string()).collect();
                    let Some(k) = self.h_choose(me, &format!("Which mode? ({left} pawprints left, or none)"), list, None, true) else { break };
                    plan.push(k as u8 + 1);
                    left -= k as u8 + 1;
                }
                plan
            }
            // (Three for the wipe and two to bring one of ours back; else our attackers or
            // blockers can't be fought for free.)
            None if wipe => vec![3, 2],
            None => vec![2, 2, 1],
        };
        plan.sort_unstable();
        let mut back: Vec<u32> = Vec::new();
        let mut targets = Vec::new();
        plan.retain(|&m| {
            if m > 2 {
                return true;
            }
            let all: Vec<usize> = (0..self.perms.len()).filter(|&i| self.legal_now(ctx, t, self.perms[i].id)).collect();
            let own: Vec<usize> = all
                .iter()
                .copied()
                .filter(|&i| self.perms[i].ctrl as usize == me && !back.contains(&self.perms[i].id))
                .filter(|&i| m == 1 || !self.perms[i].is_token())
                .filter(|&i| m == 1 || !wipe || dies(&self.perms[i]))
                .collect();
            let bot = self.best_of(&own);
            let prompt = if m == 1 { "+1/+0 and deathtouch: which creature?" } else { "Which creature comes back if it dies?" };
            // (A mode without a target isn't chosen, CR 700.2a.)
            let Some(i) = self.h_pick(me, &all, prompt, bot, false) else { return false };
            let id = self.perms[i].id;
            if m == 2 {
                back.push(id);
            }
            targets.push(Some(id));
            true
        });
        if let Some(r) = ctx.card_ref.filter(|_| !self.ext.mbc.copied) {
            self.ext.mbc.plans.retain(|x| x.0 != r);
            self.ext.mbc.plans.push((r, plan.clone()));
        }
        (plan, targets)
    }
}
