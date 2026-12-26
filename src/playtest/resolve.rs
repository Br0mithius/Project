//! Resolving abilities: every effect the ability parser reads (`abilities::Effect`) does
//! its thing here, with targets picked by the AI (`ai`).

use super::ai;
use super::compile::*;
use super::human::Pile;
use super::state::*;
use super::textfind::Txt;
use crate::abilities::{Amount, Effect, Kind, Target, Whose};
use crate::has;
use crate::restrict;
use std::rc::Rc;

/// The modes `modes` of a modal ability as the log names them, without the ability's own
/// text they start with.
pub(crate) fn mode_names(ab: &SimAbility, modes: &[usize]) -> String {
    let name = |m: usize| match ab.mode_texts.get(m) {
        Some(t) => {
            let same = t
                .char_indices()
                .zip(ab.text.chars())
                .take_while(|((_, a), b)| a == b)
                .last()
                .map_or(0, |((i, a), _)| i + a.len_utf8());
            t[same..].trim_start_matches([' ', '—', '-']).to_string()
        }
        None => format!("mode {}", m + 1),
    };
    modes.iter().map(|&m| name(m)).collect::<Vec<_>>().join(" + ")
}

/// What a targeted permanent's owner did about it (`Game::owner_answers`).
enum Answer {
    Stands,
    Redirected(u32),
    Gone,
}

/// Where an ability is resolving from.
#[derive(Clone)]
pub struct Ctx<'a> {
    pub ctrl: usize,
    /// The source permanent (it may have left the battlefield since).
    pub src: Option<u32>,
    /// Last known information about the source.
    pub snap: Option<Perm>,
    pub card: Option<&'a SimCard>,
    /// Which card that is (to find it in its owner's graveyard).
    pub card_ref: Option<CardRef>,
    /// What the triggering event was about (the creature that died, entered...).
    pub subject: Option<u32>,
    pub text: &'a str,
    pub until_eot: bool,
    /// Cast with overload: "target" means "each" (of the opponents' things).
    pub overload: bool,
    /// What a returned, found or sacrificed card must be (`SimAbility::card_restr`).
    pub card_restr: crate::restrict::Restr,
    /// The X paid for the spell or ability.
    pub x: Option<i32>,
    /// What was sacrificed to pay for it ("damage equal to that creature's power").
    pub paid: Option<Perm>,
    /// Cast using teamwork ("choose both instead", "any number ... instead").
    pub teamwork: bool,
    /// The player the triggering event was about ("that player loses 5 life").
    pub about: Option<usize>,
}

/// "... that player loses 1 life", "whenever an opponent ..., ~ deals 2 damage to that
/// player": the player the trigger is about, not one its controller chooses. (With a target
/// player, "that player" is the target.)
fn hurts_that_player(text: &str) -> bool {
    text.contains("that player loses")
        || text.starts_with("whenever ")
            && (text.contains(" damage to that player")
                || text.contains(" damage to that creature's controller"))
            && !text.contains("target ")
}

/// "Exile ... until ~ leaves the battlefield": the source holds the card (CR 610.3).
const UNTIL_SOURCE_LEAVES: &str = "until ~ leaves the battlefield";

/// Labels of `Effect::Rule` the simulator acts on; the rest change nothing in its games.
pub const RULES_MODELLED: &[&str] = &[
    "prevents combat damage to or by one creature",
    "you control an opponent's next turn",
    "stops all life gain",
    "stops opponents' life gain",
    "regenerates",
    "gives poison counters",
    "returns itself to hand",
    "weakens a creature's attack",
    "weakens attackers",
    "heals himself",
    "can't stay in a graveyard",
    "exiles cards instead of the graveyard",
    "returns the exiled card",
    "returns an exiled card",
    "recycles a graveyard card",
    "removes counters",
    "moves its counters",
    "gives a permanent away",
    "turns a permanent into a creature",
    "sets base power/toughness",
    "adds to noncombat damage",
    "everyone draws an extra card",
    "exiles itself",
    "sacrifices itself",
    "taps itself",
    "you lose the game",
    "discards your hand",
    "each player discards their hand",
    "you lose life equal to it",
    "its controller gains life equal to its power",
    "doubles counters",
    "exiles a graveyard",
    "exiles a graveyard card",
    "extra land drop",
    "mills opponents",
    "reshuffles the graveyard",
    "returns to the top of the library",
    "untaps your creatures",
    "steals the enchanted permanent",
    "fetches a card from outside the game",
    "damage to you",
    "exiles opponents' libraries",
    "mountains make an extra red mana",
    "exchanges control",
    "transforms",
    "extra turn",
    "ends the turn",
    "can't block this turn",
    "puts a land from hand onto the battlefield",
    "shuffles itself into its library",
    "gives itself to an opponent",
    "assigns combat damage by toughness",
    "returns when it dies",
    "stashes the discarded card",
    "an opponent creates a creature token",
    "you get an emblem",
    "gets +N/+N until your next turn",
    "becomes a creature",
    "spells cost less this turn",
    "attacks change until your next turn",
    "the next spell this turn is free",
    "redirects a spell",
    "gives an opponent a token",
    "commander to hand",
    "loyalty abilities at instant speed",
    "the next spell can't be countered",
    // and "you lose N life" (see `rule_modelled`)
];

/// Is this `Effect::Rule` label one the simulator acts on?
pub fn rule_modelled(label: &str) -> bool {
    RULES_MODELLED.contains(&label) || label.starts_with("you lose ") && label.ends_with(" life")
}

/// `Effect::Rule` labels the resolver plays in full (the rest of `RULES_MODELLED` is played
/// in a simplified way).
const RULES_EXACT: &[&str] = &[
    "commander to hand",
    "you lose life equal to it",
    "its controller gains life equal to its power",
    "discards your hand",
    "each player discards their hand",
    "you lose the game",
    "sacrifices itself",
    "taps itself",
    "exiles itself",
    "extra land drop",
    "extra turn",
    "can't block this turn",
    "gives poison counters",
    "stops all life gain",
    "stops opponents' life gain",
    "regenerates",
    "returns itself to hand",
    "damage to you",
    "mills opponents",
    "reshuffles the graveyard",
    "transforms",
    "shuffles itself into its library",
    "everyone draws an extra card",
    // Checked against the code and the cards that carry them (12 Dec 2026; tests in
    // `rule_label_tests` and `tests`). "Fetches a card from outside the game": the league
    // plays without sideboards, so there is nothing outside the game to find.
    "gives an opponent a token",
    "exiles a graveyard",
    "exiles a graveyard card",
    "weakens a creature's attack",
    "prevents combat damage to or by one creature",
    "gets +N/+N until your next turn",
    "returns to the top of the library",
    "puts a land from hand onto the battlefield",
    "returns the exiled card",
    "returns an exiled card",
    "you get an emblem",
    "an opponent creates a creature token",
    "ends the turn",
    "spells cost less this turn",
    "the next spell this turn is free",
    "moves its counters",
    "removes counters",
    "gives a permanent away",
    "gives itself to an opponent",
    "returns when it dies",
    "exiles opponents' libraries",
    "doubles counters",
    "assigns combat damage by toughness",
    "steals the enchanted permanent",
    "mountains make an extra red mana",
    "fetches a card from outside the game",
    "loyalty abilities at instant speed",
    "the next spell can't be countered",
    "becomes a creature",
    "attacks change until your next turn",
    // (Icy Reception's "target creature gets -5/-0": one creature.)
    "weakens attackers",
];

/// Labels the parser can name that are played by other parts of the simulator (combat,
/// casting, compiled statics) rather than when the ability resolves: (label, exact?, how).
pub const RULES_ELSEWHERE: &[(&str, bool, &str)] = &[
    (
        "copies abilities from the graveyard",
        true,
        "Thranduil, the Elvenking: the activated abilities of Elf cards in its controller's graveyard, listed after its own (`Game::borrowed`, `Game::activatable`); their mana abilities make it a mana source (CR 113.6, 113.7a)",
    ),
    (
        "can't stay in a graveyard",
        true,
        "a replacement: shuffled into its owner's library instead of the graveyard (`Game::shuffle_away_from_graveyard`)",
    ),
    (
        "exiles cards instead of the graveyard",
        true,
        "a replacement: exiled instead of put into the graveyard (`Game::instants_exiled`, `gy_exile`)",
    ),
    (
        "adds to noncombat damage",
        true,
        "a replacement on noncombat damage to opponents and their permanents (`damage_bonus`)",
    ),
    (
        "flyers can't attack you or block your creatures",
        true,
        "combat: flyers can't attack its controller or block their creatures",
    ),
    (
        "hard to block",
        true,
        "combat: can't be blocked by a creature type, by power N or less/greater, by tokens, by more than one creature",
    ),
    (
        "names a card",
        false,
        "names an opponent's card on entering; its activated abilities stop",
    ),
    (
        "shuts off a named card's abilities",
        false,
        "names an opponent's card on entering; its activated abilities stop",
    ),
    (
        "looks at an opponent's hand",
        false,
        "part of naming a card (Sorcerous Spyglass)",
    ),
    (
        "harness (turns on its infinity ability)",
        true,
        "activated by the AI; the ∞ ability works once harnessed",
    ),
    (
        "grants an ability",
        false,
        "a quoted trigger a permanent gains becomes its own; \"base power equal to\" grants are played; loyalty abilities given to planeswalkers are activated from the granting permanent; New Horizons' land mana is played; other quoted activated abilities given to other permanents are not",
    ),
    (
        "casting restriction",
        true,
        "the card can't be cast until its condition holds",
    ),
    (
        "becomes the chosen creature type",
        false,
        "\"of the chosen type\" lords pump the type most of your creatures share; the card itself gets that type as it enters",
    ),
    (
        "enters if an opponent makes you discard it",
        true,
        "Wilt-Leaf Liege: put onto the battlefield when an opponent's discard effect hits it",
    ),
    (
        "must be blocked",
        false,
        "combat: a defender with a free creature that can block it must block it (Joraga Invocation)",
    ),
    (
        "protects planeswalkers",
        true,
        "Tomik: only one creature may attack each of its controller's planeswalkers",
    ),
    (
        "mana of any type for creatures",
        true,
        "creature spells' coloured costs are paid with any mana",
    ),
    (
        "alternative casting cost",
        false,
        "removing counters to cast from the graveyard: counters are counted, the cast is rare",
    ),
];

/// Labels the parser can name that nothing in the simulator plays, and why that's fine.
pub const RULES_NOT_PLAYED: &[(&str, &str)] = &[
    (
        "gets an emblem",
        "an emblem's quoted ability (see \"you get an emblem\")",
    ),
];

/// How the simulator handles an `Effect::Rule` label: ("exact" / "approximated" /
/// "no effect", note).
pub fn rule_handling(label: &str) -> (&'static str, &'static str) {
    if super::special::is(label) {
        return ("exact", "played by its own code (`special`)");
    }
    if let Some(&(_, exact, how)) = RULES_ELSEWHERE.iter().find(|r| r.0 == label) {
        return (if exact { "exact" } else { "approximated" }, how);
    }
    if label.starts_with("its controller gets a ") && label.ends_with(" token") {
        return (
            "exact",
            "the destroyed permanent's controller gets the token",
        );
    }
    if label.starts_with("you lose ") && label.ends_with(" life") {
        return ("exact", "you lose that much life");
    }
    if RULES_EXACT.contains(&label) {
        return ("exact", "special rule played in full");
    }
    if rule_modelled(label) {
        return ("approximated", "special rule acted on in a simplified way");
    }
    match RULES_NOT_PLAYED.iter().find(|r| r.0 == label) {
        Some(&(_, why)) => ("no effect", why),
        None => (
            "no effect",
            "special rule named, nothing in the simulator plays it",
        ),
    }
}

/// The wordings `count_of` looks for in what it is asked to count (`pc!` there).
const COUNT_FACTS: &[&str] = &[
    "discarded this way",
    "that spell's color",
    "destroyed this way",
    "returned to your hand this way",
    "graveyard from their library this turn",
    "cards drawn this way",
    "you've discarded this turn",
    "you discarded this turn",
    "card type",
    "graveyard",
    "in your hand",
    "in your graveyard",
    "opponents' graveyards",
    "all graveyards",
    "equipment attached",
    "aura and equipment attached",
    "+1/+1 counter on ~",
    "counter on it",
    "with a +1/+1 counter on it",
    "basic land type",
    "different power",
    "different mana value",
    "your opponents control",
    "opponents control",
    "you don't control",
    "you control",
    "on the battlefield",
    " named ~",
    "of that type",
    "of the chosen type",
    "legendary",
    "basic ",
    "attacking",
    "with a +1/+1 counter",
    "differently named land",
    "dilemma",
    "creature types among",
];

/// Subtypes a creature can have that aren't creature types (CR 205.3).
pub(crate) const OTHER_SUBTYPES: &[&str] = &[
    "aura", "saga", "equipment", "vehicle", "spacecraft", "communicator", "treasure", "food", "clue",
    "map", "blood", "heartwood", "infinity", "stone", "plains", "island", "swamp", "mountain", "forest",
    "gate", "cave", "town", "desert", "planet",
];

/// The index of `phrase` in `COUNT_FACTS`, worked out by the compiler.
const fn count_fact(phrase: &str) -> usize {
    let p = phrase.as_bytes();
    let mut i = 0;
    while i < COUNT_FACTS.len() {
        let f = COUNT_FACTS[i].as_bytes();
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
    panic!("this wording is not in COUNT_FACTS: add it there")
}
const _: () = assert!(COUNT_FACTS.len() <= 64);

/// What `count_of` is asked to count: the part of `phrase` that names it (up to the first
/// punctuation, without "the number of", " plus ..." or " and its ..."), and one bit per
/// entry of `COUNT_FACTS` it contains. Searched for once per distinct phrase and thread, then
/// remembered: the same few hundred phrases are counted thousands of times a game.
fn counted(phrase: &str) -> (&str, u64, Rc<CountNoun>) {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static SEEN: RefCell<HashMap<Box<str>, (u32, u32, u64, Rc<CountNoun>)>> = RefCell::new(HashMap::new());
    }
    let (from, to, facts, noun) = SEEN.with(|seen| {
        if let Some(known) = seen.borrow().get(phrase) {
            return known.clone();
        }
        let p = phrase
            .split(['.', ',', ';', '"', '('])
            .next()
            .unwrap_or("")
            .trim()
            .trim_start_matches("the ")
            .trim_start_matches("number of ")
            .trim();
        let p = p.split(" plus ").next().unwrap_or(p).trim();
        let p = p.split(" and its ").next().unwrap_or(p).trim();
        let mut facts = 0u64;
        for (i, f) in COUNT_FACTS.iter().enumerate() {
            if p.contains(f) {
                facts |= 1 << i;
            }
        }
        // (`p` is a piece of `phrase`: kept as where it starts and ends.)
        let from = if p.is_empty() {
            0
        } else {
            p.as_ptr() as usize - phrase.as_ptr() as usize
        };
        let noun = Rc::new(CountNoun::read(p));
        let known = (from as u32, (from + p.len()) as u32, facts, noun);
        seen.borrow_mut().insert(phrase.into(), known.clone());
        known
    });
    (&phrase[from as usize..to as usize], facts, noun)
}

/// The wordings `Game::candidates` looks for in the text of an effect with a target
/// (`aim_words`).
pub(super) mod aim {
    /// "That player controls", after a trigger on combat damage to a player.
    pub const HIT_PLAYERS: u16 = 1;
    pub const EXCEPT_TOKENS: u16 = 1 << 1;
    /// "Other than enchanted creature".
    pub const OTHER_THAN: u16 = 1 << 2;
    /// "Equipped creature" or "enchanted creature", after the trigger.
    pub const ATTACHED: u16 = 1 << 3;
    /// "Another", said of the target.
    pub const ANOTHER: u16 = 1 << 4;
    pub const ANY_TARGET_AND: u16 = 1 << 5;
    /// "Up to one other target", the only target.
    pub const ONE_OTHER: u16 = 1 << 6;
    pub const EACH_OTHER: u16 = 1 << 7;
    pub const DEFENDING: u16 = 1 << 8;
    pub const EQUIPMENT: u16 = 1 << 9;
}

/// Which `aim` wordings `text` has, read once per distinct text and thread (`counted`).
pub(super) fn aim_words(text: &str) -> u16 {
    use std::cell::RefCell;
    use std::collections::HashMap;
    thread_local! {
        static SEEN: RefCell<HashMap<Box<str>, u16>> = RefCell::new(HashMap::new());
    }
    SEEN.with(|seen| {
        if let Some(&known) = seen.borrow().get(text) {
            return known;
        }
        let words = read_aim_words(text);
        seen.borrow_mut().insert(text.into(), words);
        words
    })
}

fn read_aim_words(text: &str) -> u16 {
    // ("Whenever equipped creature attacks, tap target creature defending player controls":
    // the trigger names it, the effect doesn't.)
    let body = &text[trigger_part(text).len()..];
    // ("Another target creature": not the source. "Whenever another Villain you control
    // enters, ... target creature you control" - Swordsman - and "sacrifice another
    // creature: target ..." may target the source: that "another" is the trigger's or
    // the cost's.)
    // (`trigger_part` of an ability without a trigger is all of it.)
    let effect = if body.is_empty() { text } else { body };
    let does = effect
        .split_once(": ")
        .filter(|(cost, _)| !cost.contains('"'))
        .map_or(effect, |x| x.1);
    // (With a target in it, only "another target ..." means the target: "give that permanent
    // or player another counter of that kind" - Powerful Broker - and "if that creature is
    // another Hero" - Wakandan Royal Guard - may target the source.)
    let word = if does.contains("target") { "another target" } else { "another" };
    [
        (
            aim::HIT_PLAYERS,
            text.contains("that player controls")
                && trigger_part(text).contains("deals combat damage to a player"),
        ),
        (aim::EXCEPT_TOKENS, text.contains("except for tokens you control")),
        (
            aim::OTHER_THAN,
            text.contains("other than enchanted creature")
                || text.contains("other than equipped creature"),
        ),
        (
            aim::ATTACHED,
            body.contains("equipped creature") || body.contains("enchanted creature"),
        ),
        (aim::ANOTHER, does.contains(word)),
        (aim::ANY_TARGET_AND, does.contains("damage to any target and ")),
        (
            aim::ONE_OTHER,
            does.contains("up to one other target") && does.matches("target").count() == 1,
        ),
        (
            aim::EACH_OTHER,
            text.contains("each other ") || text.contains("all other "),
        ),
        (aim::DEFENDING, text.contains("defending player")),
        (aim::EQUIPMENT, text.contains("target equipment")),
    ]
    .iter()
    .fold(0, |m, &(bit, has)| if has { m | bit } else { m })
}

/// Card types named as whole words ("an Island" isn't a land word).
fn type_words(w: &str) -> u16 {
    let mut bits = 0;
    for word in w.split(|c: char| !c.is_alphanumeric()) {
        let word = word.strip_suffix('s').unwrap_or(word);
        bits |= match word {
            "creature" => T_CREATURE,
            "artifact" => T_ARTIFACT,
            "enchantment" => T_ENCHANTMENT,
            "planeswalker" => T_PLANESWALKER,
            "land" => T_LAND,
            "instant" => T_INSTANT,
            "sorcery" | "sorcerie" => T_SORCERY,
            "permanent" => !(T_INSTANT | T_SORCERY),
            _ => 0,
        };
    }
    bits
}

/// Is `low` the lower case of `name`? (`to_lowercase` without building it.)
fn is_lowercase_of(low: &str, name: &str) -> bool {
    let same = low.chars().eq(name.chars().flat_map(char::to_lowercase));
    #[cfg(any(test, feature = "verify-facts"))]
    assert_eq!(same, name.to_lowercase() == low, "{name}");
    same
}

/// What a phrase counts on the battlefield: card types, or else a creature type, land type
/// or name.
struct CountNoun {
    types: u16,
    /// "Artifact creature": both types.
    both: bool,
    /// "Officer token": tokens only.
    token: bool,
    sub: Option<String>,
}

impl CountNoun {
    fn read(p: &str) -> CountNoun {
        let noun_part = p
            .split(" named ")
            .next()
            .unwrap_or(p)
            .split(" you control")
            .next()
            .unwrap_or(p)
            .split(" your opponents control")
            .next()
            .unwrap_or(p)
            .split(" opponents control")
            .next()
            .unwrap_or(p)
            .split(" on the battlefield")
            .next()
            .unwrap_or(p)
            .split(" you don't control")
            .next()
            .unwrap_or(p);
        let mut words: Vec<&str> = noun_part.split_whitespace().collect();
        let token = words.last().is_some_and(|w| matches!(*w, "token" | "tokens"));
        if token {
            words.pop();
        }
        words.retain(|w| {
            ![
                "other",
                "another",
                "attacking",
                "tapped",
                "untapped",
                "nontoken",
                "legendary",
                "basic",
                "a",
                "an",
            ]
            .contains(w)
        });
        let types = type_words(&words.join(" "));
        // A creature type or a land type ("Forests", "Elves", "Gates", "Merfolk"), or a name.
        let sub: Option<String> = if types == 0 {
            let w = words.join(" ");
            let w = w.split(" with ").next().unwrap_or(&w).trim().to_string();
            Some(if w.ends_with("ves") {
                format!("{}f", &w[..w.len() - 3])
            } else if w.ends_with("ies") {
                format!("{}y", &w[..w.len() - 3])
            } else if w.ends_with('s') && !w.ends_with("ss") {
                w[..w.len() - 1].to_string()
            } else {
                w
            })
        } else {
            None
        };
        CountNoun { types, both: p.contains("artifact creature"), token, sub }
    }
}

/// The most tokens one player controls (`Game::tokens_made`): a safety net against
/// unbounded token growth.
pub const TOKEN_CAP: usize = 1000;

/// Is an ability with this text, aimed at a player, bad for them? (Face Yourself only looks at
/// that player's creatures: its "sacrifice" is the copies' own.)
fn harms_a_player(text: &str) -> bool {
    !super::compile::copies_a_players_creatures(text)
        && ["damage", "loses", "discard", "mill", "sacrifice", "exile", "return all"]
            .iter()
            .any(|w| text.contains(w))
}

/// `GameExtra::target_total` once the single target's owner has had the chance to change it.
const REDIRECT_SETTLED: usize = usize::MAX;

impl<'a> Game<'a> {
    /// The controller of the first of these targets (`last_targets`, or `prev_targets` for
    /// the ability before), there still or not (as it last was, CR 608.2h), never of a
    /// permanent that left earlier.
    fn target_ctrl(&self, targets: &[u32]) -> Option<usize> {
        let &id = targets.first()?;
        self.idx(id)
            .map(|i| self.perms[i].ctrl as usize)
            .or_else(|| self.last_left.as_ref().filter(|x| x.id == id).map(|x| x.ctrl as usize))
            .or(self.last_ctrl.map(|c| c as usize))
    }

    pub fn src_idx(&self, ctx: &Ctx) -> Option<usize> {
        ctx.src.and_then(|id| self.idx(id))
    }

    pub(crate) fn src_perm(&self, ctx: &Ctx) -> Option<Perm> {
        self.src_idx(ctx)
            .map(|i| self.perms[i].clone())
            .or_else(|| ctx.snap.clone())
    }

    /// The multiplier a replacement effect's text applies ("twice that many": 2, "three
    /// times that many": 3), or None for a one-for-one replacement ("that many 4/4 Angels
    /// ... instead": Divine Visitation; "that many Dragons": Draconic Visitor).
    fn multiplier(text: &str) -> Option<i64> {
        if text.contains("three times that many") {
            Some(3)
        } else if text.contains("twice that many") {
            Some(2)
        } else {
            None
        }
    }

    /// How many tokens are made when an effect would create `n` under player `p`'s control
    /// (CR 616.1, 614.5: each doubling replacement applies to the result of the others, so
    /// two Parallel Lives make four times as many). "Creature tokens" (Parallel Lives, Ojer
    /// Taq) multiplies only creature tokens; "if one or more tokens would be created"
    /// without "under your control" (Primal Vigor) applies to every player.
    ///
    /// A safety net, not a rule: no player gets more than `TOKEN_CAP` tokens. Self-copying
    /// tokens double without limit (Homunculus Horde, which every copy of triggers again,
    /// with a draw engine drawing a second card on every player's turn: 17,000 tokens by
    /// round 22 under Propaganda), and every effect then costs time in the board's size;
    /// the game is decided long before the cap.
    pub fn tokens_made(&self, p: usize, n: i32, creature: bool) -> i32 {
        if n <= 0 {
            return n;
        }
        let have = self.perms.iter().filter(|x| x.ctrl as usize == p && x.is_token()).count();
        let room = TOKEN_CAP.saturating_sub(have) as i64;
        let mut f: i64 = 1;
        for x in &self.perms {
            for a in self.abilities_of(x) {
                if !a
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Doubler(k) if k.contains("token")))
                {
                    continue;
                }
                let t = a.text.as_str();
                let Some(m) = Self::multiplier(t) else {
                    continue;
                };
                if !t.contains("tokens would be created") && !t.contains("create one or more") {
                    continue;
                }
                if t.contains("artifact tokens would be created") {
                    continue;
                }
                if t.contains("creature tokens") && !creature {
                    continue;
                }
                if t.contains("under your control") && x.ctrl as usize != p {
                    continue;
                }
                f = (f * m).min(1 << 10);
            }
        }
        (n as i64 * f).min(room).min(i32::MAX as i64) as i32
    }

    /// How many counters of `kind` end up on a permanent player `p` controls (a creature or
    /// not) when an effect would put `n` there (CR 616.1, 614.5). Every replacement applies
    /// in turn: "that many plus one" (Hardened Scales, Yoshimaru, Doc Samson) once per
    /// copy, doublers (Doubling Season, Corpsejack Menace, Primal Vigor) each doubling
    /// again. The affected permanent's controller orders them: the +1s before the doublings
    /// for counters they want, the doublings first for -1/-1 counters.
    pub fn counters_put(&self, p: usize, creature: bool, kind: CounterKind, n: i32) -> i32 {
        let by = self.ext.effect_ctrl.map_or(p, |b| b as usize);
        self.counters_put_by(p, by, creature, kind, n)
    }

    /// `counters_put`, with player `by` putting them ("if you would put": Doc Samson,
    /// Vorinclex).
    pub fn counters_put_by(
        &self,
        p: usize,
        by: usize,
        creature: bool,
        kind: CounterKind,
        n: i32,
    ) -> i32 {
        if n <= 0 {
            return n;
        }
        let mut plus: i64 = self.ext.later.extra_kinds[p % 8].into();
        let mut f: i64 = 1;
        for x in &self.perms {
            let ctrl = x.ctrl as usize;
            if ctrl == p {
                let r = self.perm_rules(x);
                // Hardened Scales, Yoshimaru: +1/+1 counters on a creature you control.
                if r & R_EXTRA_COUNTER != 0 && kind == CounterKind::Plus && creature {
                    plus += 1;
                }
                // Doc Samson: "if you would put ... counters on a permanent you control".
                if r & R_EXTRA_ANY_COUNTER != 0 && by == p {
                    plus += 1;
                }
            }
            for a in self.abilities_of(x) {
                if !a
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Doubler(k) if k.contains("counter")))
                {
                    continue;
                }
                let t = a.text.as_str();
                let Some(m) = Self::multiplier(t) else {
                    continue;
                };
                // "+1/+1 counters would be put on a creature" (Corpsejack Menace).
                if t.contains("+1/+1 counters would be put")
                    && (kind != CounterKind::Plus || !creature)
                {
                    continue;
                }
                // Lt. Cmdr. Geordi La Forge: "charge counters on an artifact you control".
                if t.contains("would put one or more charge counters") && kind != CounterKind::Charge {
                    continue;
                }
                let applies = if t.contains("if you would put") && t.contains("you control, put twice") {
                    // (... or "on a creature you control": Dr. Joseph M'Benga.)
                    by == ctrl && ctrl == p && (creature || !t.contains("on a creature you control"))
                } else if t.contains("if you would put") {
                    // Vorinclex: counters its controller puts, on anything.
                    by == ctrl
                } else if t.contains("you control") {
                    ctrl == p
                } else {
                    // "On a creature" (Primal Vigor): anyone's.
                    true
                };
                if applies {
                    f = (f * m).min(1 << 10);
                }
            }
        }
        let n = n as i64;
        let total = if kind == CounterKind::Minus {
            n * f + plus
        } else {
            (n + plus) * f
        };
        total.min(10_000) as i32
    }

    /// What damage from player `p`'s source `src` to something player `to` controls (or to
    /// that player) is multiplied by: each doubling effect doubles it again (two Twinflame
    /// Tyrants: four times), and "to an opponent or a permanent an opponent controls"
    /// (Twinflame Tyrant) doesn't double damage to its controller's own things.
    pub fn damage_times(&self, p: usize, src: Option<u32>, to: usize) -> i32 {
        1 << self.doublers(p, "damage", src, Some(to)).min(8)
    }

    /// How many damage doubling effects apply (see `damage_times`).
    fn doublers(&self, p: usize, kind: &str, src: Option<u32>, to: Option<usize>) -> u32 {
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p)
            .map(|x| {
                self.abilities_of(x)
                    .iter()
                    .filter(|a| {
                        a.effects
                            .iter()
                            .any(|e| matches!(e, Effect::Doubler(k) if k.contains(kind)))
                            // "Artifact tokens ... that many Dragons instead" (Draconic Visitor)
                            // replaces tokens one for one: `artifact_tokens_become`.
                            && !has!(a.text, "artifact tokens would be created")
                            && (!has!(a.text, "equipped creature")
                                || src.is_some() && x.attached == src)
                            // "To an opponent or a permanent an opponent controls".
                            && (!has!(a.text, "to an opponent or a permanent an opponent controls")
                                || to.is_none_or(|t| t != p))
                            // "If a creature you control would deal damage" (Gratuitous
                            // Violence): creatures only, not spells or other permanents.
                            && (!has!(a.text, "if a creature you control would deal damage")
                                || src
                                    .and_then(|id| self.idx(id))
                                    .is_some_and(|i| self.perms[i].is_creature()))
                    })
                    .count() as u32
            })
            .sum()
    }

    /// "If one or more artifact tokens would be created under your control, that many 5/5
    /// red Dragon creature tokens with flying are created instead" (Draconic Visitor): the
    /// creature token player `p`'s artifact tokens become.
    pub fn artifact_tokens_become(&self, p: usize) -> Option<(i32, i32, u32, Vec<String>, u8)> {
        self.tokens_become(p, true, false)
    }

    /// One-for-one token replacements (CR 614.1a): "artifact tokens would be created ...
    /// that many 5/5 Dragons instead" (Draconic Visitor), "creature tokens would be created
    /// under your control, that many 4/4 white Angel creature tokens with flying are created
    /// instead" (Divine Visitation): what a token of player `p` that is an artifact and/or a
    /// creature becomes (its size, keywords, kind and colours).
    pub fn tokens_become(
        &self,
        p: usize,
        artifact: bool,
        creature: bool,
    ) -> Option<(i32, i32, u32, Vec<String>, u8)> {
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == p)
            .find_map(|x| {
                self.abilities_of(x).iter().find_map(|a| {
                    if !matches!(a.trig, Trig::Static) {
                        return None;
                    }
                    let artifacts = artifact
                        && has!(
                            a.text,
                            "artifact tokens would be created under your control"
                        );
                    let creatures = creature
                        && has!(
                            a.text,
                            "creature tokens would be created under your control, that many"
                        );
                    if !(artifacts || creatures) {
                        return None;
                    }
                    let rest = a.text.split("that many ").nth(1)?;
                    let rest = rest.split(" are created instead").next()?;
                    let (pt, rest) = rest.split_once(' ')?;
                    let (pw, t) = pt.split_once('/')?;
                    let (kinds, tail) = rest.split_once(" creature token")?;
                    let kind = kinds.rsplit(' ').next()?;
                    let kw = if tail.contains("flying") { FLYING } else { 0 };
                    Some((
                        pw.parse().ok()?,
                        t.parse().ok()?,
                        kw,
                        vec![kind.to_string()],
                        colors_in(kinds),
                    ))
                })
            })
    }

    /// X and "that many" values, counted from the board where the text says how.
    pub fn x_value(&self, ctx: &Ctx, a: &Amount) -> i32 {
        if !a.x {
            return a.n;
        }
        let t = ctx.text;
        let me = ctx.ctrl;
        // The sacrificed creature: "damage equal to that creature's power".
        if let Some(s) = &ctx.paid {
            if t.contains("that creature's power") || t.contains("sacrificed creature's power") {
                return s.p.max(0) as i32;
            }
        }
        if let Some(x) = ctx.x.filter(|_| super::compile::hits_with_sacrificed_power(t)) {
            return x;
        }
        // "Draw a card for each graveyard with seven or more cards in it".
        if t.contains("for each graveyard with") {
            let need = t
                .split("for each graveyard with ")
                .nth(1)
                .and_then(|r| r.split_whitespace().next())
                .and_then(|w| match w {
                    "seven" => Some(7),
                    "ten" => Some(10),
                    d => d.parse().ok(),
                })
                .unwrap_or(7);
            return self
                .players
                .iter()
                .filter(|p| p.alive && p.graveyard.len() >= need)
                .count() as i32;
        }
        // "Whenever you cast a noncreature spell with one or more blue mana symbols in its
        // mana cost, create that many" (Namor the Sub-Mariner): the symbols of that colour
        // in the cost of the spell being cast.
        if t.contains(" mana symbols in its mana cost, ") && t.contains("that many") {
            if let Some((r, back)) = self.casting {
                let colour = ["white", "blue", "black", "red", "green"]
                    .iter()
                    .position(|c| t.contains(&format!("more {} mana symbols", c)));
                let card = self.card(r);
                let cost = match (&card.back, back) {
                    (Some(b), true) => b.cost,
                    _ => card.cost,
                };
                if let Some(k) = colour {
                    let hybrid = cost.hybrid.iter().filter(|&&h| h & (1 << k) != 0).count();
                    return cost.pips[k] as i32 + hybrid as i32;
                }
            }
        }
        // X paid for the spell or ability ("draw X cards").
        if let Some(x) = ctx.x {
            if !t.contains("where x is") && !t.contains("for each") {
                return x.max(0);
            }
        }
        let subject_or_src = |f: &dyn Fn(&Perm) -> i32| -> Option<i32> {
            ctx.subject
                .and_then(|id| self.idx(id))
                .map(|i| f(&self.perms[i]))
                .or_else(|| self.src_perm(ctx).map(|x| f(&x)))
        };
        // What X is: "where X is ...", "equal to ...", or a count "for each ...". A sentence
        // read as an ability of its own ("draw X cards, where X is the number of cards
        // discarded this way. If you have an enduring story, ~ deals X damage") has its X
        // defined in the sentence it was split from.
        let measure = t
            .split("where x is ")
            .nth(1)
            .or_else(|| t.split(" x is ").nth(1))
            .or_else(|| t.split(" equal to ").nth(1))
            .or_else(|| {
                let head = trigger_part(t);
                ctx.card?
                    .abilities
                    .iter()
                    .filter(|a| a.text != t && has_x(t) && a.text.trigger() == head)
                    .find_map(|a| a.text.split("where x is ").nth(1))
            });
        if let Some(m) = measure {
            let m = m.trim_start_matches("the ");
            let n = if m.starts_with("number of ") {
                self.count_lki(ctx, me, m)
            } else if m.starts_with("your life total") {
                Some(self.players[me].life)
            } else if m.starts_with("one plus the amount of life you gained this turn") {
                Some(1 + self.players[me].life_gained_turn)
            } else if m.starts_with("amount of life you gained this turn") {
                Some(self.players[me].life_gained_turn)
            } else if super::compile::asks_about_the_cast(m) {
                // Noted as the spell was cast (`Game::cast_number`).
                ctx.x
            } else if m.starts_with("difference") {
                // "If you have fewer than ten cards in hand, draw cards equal to the difference".
                Some((10 - self.players[me].hand.len() as i32).max(0))
            } else if m.starts_with("sacrificed creature's power") {
                self.last_left.as_ref().map(|x| x.p as i32)
            } else if m.starts_with("sacrificed creature's toughness") {
                self.last_left.as_ref().map(|x| x.t as i32)
            } else if m.starts_with("greatest power among") {
                let other = m.contains("other");
                Some(
                    self.perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.is_creature())
                        .filter(|x| !(other && Some(x.id) == ctx.src))
                        .map(|x| x.p as i32)
                        .max()
                        .unwrap_or(0),
                )
            } else if m.starts_with("greatest mana value among cards in your graveyard") {
                // (Hapatra, the Desert Fang.)
                let pl = &self.players[me];
                Some(
                    pl.graveyard
                        .iter()
                        .map(|&c| pl.cards[c as usize].mv as i32)
                        .max()
                        .unwrap_or(0),
                )
            } else if m.starts_with("greatest mana value among") {
                Some(
                    self.perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.card.is_some())
                        .filter(|x| type_ok(x, m))
                        .map(|x| self.card(x.card.unwrap()).mv as i32)
                        .max()
                        .unwrap_or(0),
                )
            } else if m.starts_with("~'s power") || m.starts_with("his power") {
                self.src_perm(ctx).map(|x| x.p as i32)
            } else if m.starts_with("~'s toughness") || m.starts_with("his toughness") {
                self.src_perm(ctx).map(|x| x.t as i32)
            } else if m.starts_with("its toughness") || m.starts_with("that creature's toughness") {
                // ("Target opponent sacrifices a creature. You gain life equal to that
                // creature's toughness": the one that just left.)
                subject_or_src(&|x| x.t as i32)
                    .or_else(|| self.last_left.as_ref().map(|x| x.t as i32))
            } else if m.starts_with("its power")
                || m.starts_with("that creature's power")
                || m.starts_with("the power")
                || m.starts_with("power of")
            {
                subject_or_src(&|x| x.p as i32)
            } else {
                None
            };
            if let Some(n) = n {
                return n.max(0);
            }
        }
        if let Some(rest) = t.split("for each ").nth(1) {
            if let Some(k) = self.count_lki(ctx, me, rest) {
                // The amount per thing counted ("+2/+0 for each", "a Treasure for each").
                let per = (a.n / 3).max(1);
                return (per * k).max(0);
            }
        }
        let after = t.split("number of").nth(1).unwrap_or("");
        let n = if !after.is_empty() {
            if let Some(k) = self.count_lki(ctx, me, after.trim()) {
                k
            } else if after.contains("counters") {
                self.src_perm(ctx)
                    .map(|x| x.counters as i32 + x.other_counters as i32)
                    .unwrap_or(1)
            } else {
                a.n
            }
        } else if t.contains("its power")
            || t.contains("that creature's power")
            || t.contains("equal to the power")
        {
            subject_or_src(&|x| x.p as i32).unwrap_or(a.n)
        } else if let Some(n) = ctx.x.filter(|_| super::compile::asks_about_the_cast(t)) {
            // "Whenever you cast a noncreature spell, ~ deals damage equal to that spell's
            // mana value" (Thor, God of Thunder).
            n
        } else if t.contains("mana value") {
            ctx.subject
                .and_then(|id| self.idx(id))
                .and_then(|i| self.perms[i].card)
                .map(|r| self.card(r).mv as i32)
                .unwrap_or(a.n)
        } else if let Some(x) = self.cur_x.filter(|_| has_x(t)) {
            // The X paid for the spell.
            x
        } else {
            a.n
        };
        n.max(0)
    }

    /// `count_of` for a resolving ability: counters on a source that has left (sacrificed as a
    /// cost: Ravenous Amulet's soul counters) are read from its last known information (CR
    /// 608.2h).
    fn count_lki(&self, ctx: &Ctx, me: usize, phrase: &str) -> Option<i32> {
        if let (None, Some(s)) = (ctx.src.and_then(|id| self.idx(id)), &ctx.snap) {
            let p = phrase
                .split(['.', ',', ';', '"', '('])
                .next()
                .unwrap_or("")
                .trim();
            if p.contains("+1/+1 counter on ~")
                || p.contains("counter on it") && !p.contains("with a +1/+1 counter on it")
            {
                return Some(s.counters.max(0) as i32);
            }
            if p.ends_with(" counter on ~") || p.ends_with(" counters on ~") {
                return Some(s.other_counters.max(0) as i32);
            }
        }
        self.count_of(me, ctx.src, phrase)
    }

    /// Counts what a "for each ..." / "the number of ..." phrase names, for player `me`
    /// (`src`: the permanent the text belongs to). None if the phrase isn't understood.
    pub fn count_of(&self, me: usize, src: Option<u32>, phrase: &str) -> Option<i32> {
        // The part of the phrase that says what to count, and which of the wordings looked
        // for below it holds: worked out once per distinct phrase (`counted`).
        let (p, facts, noun) = counted(phrase);
        macro_rules! pc {
            ($lit:literal) => {{
                const I: usize = count_fact($lit);
                let holds = facts >> I & 1 == 1;
                #[cfg(any(test, feature = "verify-facts"))]
                assert_eq!(holds, p.contains($lit), "count_of: {:?} in {:?}", $lit, p);
                holds
            }};
        }
        if self.ext.later.on {
            if let Some(n) = self.mbc_count(me, src, p) {
                return Some(n);
            }
        }
        let pl = &self.players[me];
        let alive = |o: usize| self.players[o].alive;
        let cards_matching = |cards: &[u16], list: &[SimCard], types: u16| -> i32 {
            cards
                .iter()
                .filter(|&&c| types == 0 || list[c as usize].types & types != 0)
                .count() as i32
        };
        // Zones other than the battlefield.
        if p.starts_with("opponent") {
            return Some(self.opponents(me).len() as i32);
        }
        if p.starts_with("graveyard with seven or more cards") {
            return Some(
                (0..self.players.len())
                    .filter(|&o| alive(o) && self.players[o].graveyard.len() >= 7)
                    .count() as i32,
            );
        }
        if pc!("discarded this way") {
            return Some(self.last_discarded);
        }
        // "A +1/+1 counter for each of that spell's colors" (Ramos): colourless is none.
        if pc!("that spell's color") {
            return Some(
                self.ext
                    .cast_probe
                    .as_ref()
                    .map_or(0, |x| (x.colors & 0b11111).count_ones() as i32),
            );
        }
        if pc!("destroyed this way") {
            return Some(self.last_destroyed);
        }
        if pc!("returned to your hand this way") {
            return Some(self.ext.last_bounced);
        }
        // "Cards that were put into target player's graveyard from their library this turn".
        if pc!("graveyard from their library this turn") {
            // (The player targeted: `compile::draws_for_a_milled_player`.)
            if let Some(o) = self.ext.one_player_pick {
                return Some(self.players[o as usize].px.milled_turn as i32);
            }
            return Some(
                (0..self.players.len())
                    .filter(|&o| alive(o))
                    .map(|o| self.players[o].px.milled_turn as i32)
                    .max()
                    .unwrap_or(0),
            );
        }
        if pc!("cards drawn this way") {
            return Some(self.last_drawn);
        }
        if pc!("dilemma") {
            return Some(pl.px.dilemmas_turn as i32);
        }
        if pc!("you've discarded this turn") || pc!("you discarded this turn") {
            return Some(pl.discarded_turn as i32);
        }
        if p.starts_with("player") {
            return Some((0..self.players.len()).filter(|&o| alive(o)).count() as i32);
        }
        if pc!("card type") && pc!("graveyard") {
            let mut seen = 0u16;
            for o in (0..self.players.len()).filter(|&o| alive(o)) {
                for &c in &self.players[o].graveyard {
                    seen |= self.players[o].cards[c as usize].types
                        & (T_CREATURE
                            | T_ARTIFACT
                            | T_ENCHANTMENT
                            | T_PLANESWALKER
                            | T_LAND
                            | T_INSTANT
                            | T_SORCERY);
                }
            }
            return Some(seen.count_ones() as i32);
        }
        if pc!("in your hand") {
            return Some(cards_matching(&pl.hand, pl.cards, type_words(p)));
        }
        // (Ravenous Cosmozoan.)
        if p == "noncreature" && phrase.starts_with("noncreature, nonland card in your graveyard") {
            let other = |&&c: &&u16| !pl.cards[c as usize].is(T_CREATURE | T_LAND);
            return Some(pl.graveyard.iter().filter(other).count() as i32);
        }
        if pc!("in your graveyard") {
            return Some(cards_matching(&pl.graveyard, pl.cards, type_words(p)));
        }
        if pc!("opponents' graveyards") || pc!("all graveyards") {
            let all = pc!("all graveyards");
            return Some(
                (0..self.players.len())
                    .filter(|&o| alive(o) && (all || o != me))
                    .map(|o| {
                        let q = &self.players[o];
                        cards_matching(&q.graveyard, q.cards, type_words(p))
                    })
                    .sum(),
            );
        }
        let src_perm = src.and_then(|id| self.idx(id)).map(|i| &self.perms[i]);
        if pc!("equipment attached") || pc!("aura and equipment attached") {
            let id = src_perm.and_then(|s| s.attached.filter(|_| s.is(T_EQUIPMENT | T_AURA)));
            let host = id.or(src);
            return Some(
                self.perms
                    .iter()
                    .filter(|x| x.is(T_EQUIPMENT) && x.attached.is_some() && x.attached == host)
                    .count() as i32,
            );
        }
        // ("Each creature you control with a +1/+1 counter on it" - Inspiring Call - counts
        // creatures, below.)
        if pc!("+1/+1 counter on ~") || pc!("counter on it") && !pc!("with a +1/+1 counter on it") {
            return Some(src_perm.map_or(0, |x| x.counters.max(0) as i32));
        }
        // "For each fellowship counter on ~": its other counters.
        if p.ends_with(" counter on ~") || p.ends_with(" counters on ~") {
            return Some(src_perm.map_or(0, |x| x.other_counters.max(0) as i32));
        }
        let mine = |x: &&Perm| x.ctrl as usize == me;
        if pc!("basic land type") {
            let mut n = 0;
            for t in ["plains", "island", "swamp", "mountain", "forest"] {
                if self
                    .perms
                    .iter()
                    .filter(mine)
                    .any(|x| x.is(T_LAND) && x.subtypes.iter().any(|s| s == t))
                {
                    n += 1;
                }
            }
            return Some(n);
        }
        // "Differently named lands you control" (strange new worlds).
        if pc!("differently named land") {
            let mut seen: Vec<String> = self
                .perms
                .iter()
                .filter(mine)
                .filter(|x| x.is(T_LAND))
                .map(|x| match x.card {
                    // (A token copy has the card's name.)
                    Some(r) if !x.transformed => self.card(r).name.clone(),
                    _ => self.perm_name(x),
                })
                .collect();
            seen.sort();
            seen.dedup();
            return Some(seen.len() as i32);
        }
        // "Creature types among non-Borg creatures you control" (federation).
        if pc!("creature types among") {
            let mut seen: Vec<&str> = self
                .perms
                .iter()
                .filter(mine)
                .filter(|x| x.is_creature() && !x.subtypes.iter().any(|s| s == "borg"))
                .flat_map(|x| x.subtypes.iter().map(String::as_str))
                .filter(|s| !OTHER_SUBTYPES.contains(s))
                .collect();
            seen.sort();
            seen.dedup();
            return Some(seen.len() as i32);
        }
        if pc!("different power") {
            let mut seen: Vec<i16> = self
                .perms
                .iter()
                .filter(mine)
                .filter(|x| x.is_creature())
                .map(|x| x.p)
                .collect();
            seen.sort();
            seen.dedup();
            return Some(seen.len() as i32);
        }
        if pc!("different mana value") {
            // (A token that isn't a copy has mana value 0, CR 202.3b: a value like any other.)
            let mut seen: Vec<u8> =
                self.perms.iter().filter(mine).filter(|x| !x.is(T_LAND)).map(|x| x.mv).collect();
            seen.sort();
            seen.dedup();
            return Some(seen.len() as i32);
        }
        if p.starts_with("color among") {
            let colors = self
                .perms
                .iter()
                .filter(mine)
                .filter(|x| Some(x.id) != src && x.is(T_ARTIFACT))
                .fold(0u8, |m, x| m | x.colors);
            return Some((colors & 0b11111).count_ones() as i32);
        }
        // The battlefield: "[other] [legendary] <type or subtype> [you control | your
        // opponents control | on the battlefield] [with ...]".
        // "Each creature target opponent controls": the opponent with the most.
        if let Some(what) = p.strip_suffix(" target opponent controls") {
            // (The one announced: Sting.)
            if let Some(o) = self.ext.one_player_pick {
                return self.count_of(o as usize, None, &format!("{} you control", what));
            }
            return self
                .opponents(me)
                .into_iter()
                .filter_map(|o| self.count_of(o, None, &format!("{} you control", what)))
                .max();
        }
        let side = if pc!("your opponents control")
            || pc!("opponents control")
            || pc!("you don't control")
        {
            Some(false)
        } else if pc!("you control") || p.starts_with("attacking ") {
            Some(true)
        } else if pc!("on the battlefield") {
            None
        } else {
            return None;
        };
        let other = p.starts_with("other ") || p.starts_with("another ");
        // "Named ~": copies of this card.
        let named = pc!(" named ~");
        let src_card = src_perm.and_then(|x| x.card);
        // "Of that type" / "of the chosen type": the type most of them share.
        if pc!("of that type") || pc!("of the chosen type") {
            let mine: Vec<&Perm> = self
                .perms
                .iter()
                .filter(|x| x.ctrl as usize == me && x.is_creature())
                .collect();
            // The type the source chose as it entered (Banner of Kinship), if it did.
            if let Some(t) = src_perm.and_then(|x| x.chosen_type) {
                let name = restrict::subtype_name(t);
                return Some(
                    mine.iter()
                        .filter(|x| x.subtypes.iter().any(|s| s == name))
                        .count() as i32,
                );
            }
            let best = mine
                .iter()
                .flat_map(|x| x.subtypes.iter())
                .map(|s| mine.iter().filter(|x| x.subtypes.contains(s)).count())
                .max()
                .unwrap_or(0);
            return Some(best as i32);
        }
        let legendary = pc!("legendary");
        let basic = pc!("basic ");
        let attacking = pc!("attacking");
        let with_counter = pc!("with a +1/+1 counter");
        let CountNoun { types, both, token, sub } = &*noun;
        let n = self
            .perms
            .iter()
            .filter(|x| side.is_none_or(|s| (x.ctrl as usize == me) == s))
            .filter(|x| !(other && Some(x.id) == src))
            .filter(|x| {
                !named
                    || x.card.is_some()
                        && x.card.map(|r| &self.card(r).name)
                            == src_card.map(|r| &self.card(r).name)
            })
            .filter(|x| !*token || x.is_token())
            .filter(|x| !legendary || x.is(T_LEGENDARY))
            .filter(|x| !basic || x.is(T_BASIC))
            .filter(|x| !attacking || x.attacking)
            .filter(|x| !with_counter || x.counters > 0)
            .filter(|x| match sub {
                None if *both => x.is(T_ARTIFACT) && x.is_creature(),
                None => x.fits_types(*types),
                Some(s) => {
                    x.subtypes.iter().any(|t| t == s)
                        || x.card
                            .is_some_and(|r| is_lowercase_of(s, &self.card(r).name))
                }
            })
            .count() as i32;
        Some(n)
    }

    /// Can this permanent be hit by an effect of `kind`?
    pub(crate) fn kind_ok(x: &Perm, kind: Kind) -> bool {
        match kind {
            Kind::Creature => x.is_creature(),
            Kind::CreatureOrPlaneswalker | Kind::AnyTarget => {
                x.is_creature() || x.is(T_PLANESWALKER)
            }
            Kind::NonlandPermanent => !x.is(T_LAND),
            Kind::Permanent => true,
            Kind::Artifact => x.is(T_ARTIFACT),
            Kind::Enchantment => x.is(T_ENCHANTMENT),
            Kind::ArtifactOrEnchantment => x.is(T_ARTIFACT | T_ENCHANTMENT),
            Kind::Planeswalker | Kind::PlayerOrPlaneswalker => x.is(T_PLANESWALKER),
            Kind::Land => x.is(T_LAND),
            Kind::It | Kind::Player | Kind::Spell | Kind::Other => false,
        }
    }

    /// Permanents an effect could hit. `harmful`: for "any" targets, the AI points harmful
    /// effects at opponents and helpful ones at itself.
    pub fn candidates(&self, ctx: &Ctx, t: &Target, harmful: bool) -> Vec<usize> {
        let words = aim_words(ctx.text);
        let mut c = self.candidates_all(ctx, t, harmful, words, false);
        // "Each of up to two other targets" (Drakuseth): not what the ability already hit.
        if !self.ext.not_targets.is_empty() {
            c.retain(|&i| !self.ext.not_targets.contains(&self.perms[i].id));
        }
        if self.ext.later.on {
            self.mbc_worth_it(ctx, &mut c);
        }
        // "Whenever ~ deals combat damage to a player, ... target artifact or enchantment
        // that player controls" (Trygon Predator): a player it dealt combat damage to this
        // turn, not any opponent.
        if !t.mass && words & aim::HIT_PLAYERS != 0 {
            // (The player it hit as it triggered, CR 603.7c; else, the players it hit
            // this turn.)
            let hit = match self.ext.that_player {
                Some(p) => 1u8 << p.min(7),
                None => self.src_perm(ctx).map_or(0, |s| s.hit_turn),
            };
            c.retain(|&i| hit & (1 << self.perms[i].ctrl.min(7)) != 0);
        }
        // "Each creature except for tokens you control" (Ajani Unrelenting).
        if t.mass && words & aim::EXCEPT_TOKENS != 0 {
            c.retain(|&i| !(self.perms[i].is_token() && self.perms[i].ctrl as usize == ctx.ctrl));
        }
        c
    }

    /// Does `candidates` find any? Stops at the first one.
    pub(super) fn any_candidate(&self, ctx: &Ctx, t: &Target, harmful: bool) -> bool {
        let words = aim_words(ctx.text);
        // (`candidates` leaves some out afterwards for these, and may for cards of the later
        // sets. `keep_greatest` always keeps one.)
        if !self.ext.not_targets.is_empty()
            || words & (aim::HIT_PLAYERS | aim::EXCEPT_TOKENS) != 0
            || self.ext.later.on
        {
            return !self.candidates(ctx, t, harmful).is_empty();
        }
        let any = !self.candidates_all(ctx, t, harmful, words, true).is_empty();
        #[cfg(any(test, feature = "verify-facts"))]
        assert_eq!(any, !self.candidates(ctx, t, harmful).is_empty(), "a target missed");
        any
    }

    /// `candidates` before what it leaves out; with `first`, only the first one found.
    fn candidates_all(
        &self,
        ctx: &Ctx,
        t: &Target,
        harmful: bool,
        words: u16,
        first: bool,
    ) -> Vec<usize> {
        let me = ctx.ctrl;
        let src_colors = ctx.card.map(|c| c.colors).unwrap_or(0);
        let src_id = ctx.src;
        // "equipped creature" / "enchanted creature": what the source is attached to ("target
        // creature other than enchanted creature": anything but that).
        let attached = self.src_perm(ctx).and_then(|s| s.attached);
        let other_than = words & aim::OTHER_THAN != 0;
        if words & aim::ATTACHED != 0 && !t.mass && !other_than {
            if let Some(a) = attached {
                return self.idx(a).into_iter().collect();
            }
        }
        if t.kind == Kind::It {
            return self.src_idx(ctx).into_iter().collect();
        }
        // ("4 damage to any target and 3 damage to each of up to two other targets" -
        // Drakuseth: other than the first target, `GameExtra::not_targets`; the source may be one.)
        let another = t.other && words & aim::ANY_TARGET_AND == 0
            || words & aim::ANOTHER != 0 && !t.mass
            // ("The owner of up to one other target nonland permanent": Plan for All Outcomes.)
            || words & aim::ONE_OTHER != 0 && !t.mass;
        let r = &t.restr;
        let d = self.dyn_values(r, Some(ctx), me, src_id);
        // (Asked once here, not once per permanent below.)
        let others_named = !t.other && words & aim::EACH_OTHER != 0;
        // "... target player controls": one player's things (an opponent's, to harm).
        let one_player = (r.has(restrict::ONE_PLAYER) && t.mass).then(|| {
            if harmful {
                match self.ext.one_player_pick {
                    Some(o) => o as usize,
                    None => ai::choose_opponent(self, me, 0).unwrap_or(usize::MAX),
                }
            } else {
                me
            }
        });
        // "Tap target creature defending player controls": the player the attacker (the one
        // the trigger is about) attacks.
        let defending = if words & aim::DEFENDING != 0 && !self.ext.attack_def.is_empty() {
            let ad = &self.ext.attack_def;
            ctx.subject
                .or(src_id)
                .and_then(|s| ad.iter().find(|a| a.0 == s))
                .or_else(|| ad.iter().all(|a| a.1 == ad[0].1).then(|| &ad[0]))
                .map(|a| a.1 as usize)
        } else {
            None
        };
        // A spell cast for less because it targets a tapped (attacking) creature targets one.
        // (Checked as the spell is cast, not again when it resolves.)
        let discounted = src_id.is_none() && !t.mass && !self.ext.legal_check.get();
        // (Whether a ward's mana can be paid is asked once for each amount in a row.)
        let ward_mana = std::cell::Cell::new(None);
        let ward_paid = |w: u8| match ward_mana.get() {
            Some((of, ok)) if of == w => ok,
            _ => {
                let ok = self.ward_mana_payable(me, w);
                ward_mana.set(Some((w, ok)));
                ok
            }
        };
        let narrowed = !r.is_empty();
        let mut out = Vec::new();
        for (i, x) in self.perms.iter().enumerate() {
            if t.kind == Kind::Artifact && words & aim::EQUIPMENT != 0 && !x.is(T_EQUIPMENT) {
                continue;
            }
            if defending.is_some_and(|d| x.ctrl as usize != d) {
                continue;
            }
            if discounted && !Self::earns_discount(self.ext.must_target, x) {
                continue;
            }
            if other_than && Some(x.id) == attached {
                continue;
            }
            // A list of card types ("artifact, enchantment, or creature with flying") decides
            // the kind by itself.
            // (Not "a creature or Spacecraft": `perm_ok` knows it's either.)
            let listed = r.any_types != 0
                && !(t.kind == Kind::Permanent && r.has(restrict::SUB_OR_TYPE))
                && matches!(
                    t.kind,
                    Kind::Creature | Kind::Permanent | Kind::NonlandPermanent | Kind::Other
                );
            if listed {
                if !(x.is(r.any_types) || r.any_types & T_CREATURE != 0 && x.is_creature()) {
                    continue;
                }
            } else if !Self::kind_ok(x, t.kind) {
                // "Other" kinds that name a creature type ("target Hero")
                if !(t.kind == Kind::Other && x.is_creature()) {
                    continue;
                }
            }
            let mine = x.ctrl as usize == me;
            let side = match (one_player, t.whose) {
                (Some(o), _) => x.ctrl as usize == o,
                (None, Whose::Yours) => mine,
                (None, Whose::Theirs) => !mine,
                (None, Whose::Any) => {
                    if t.mass {
                        true
                    } else if harmful {
                        !mine
                    } else {
                        mine
                    }
                }
            };
            if !side {
                continue;
            }
            // "Put a +1/+1 counter on each other creature you control": not the source.
            let mass_other = t.other || others_named;
            if Some(x.id) == src_id && (another || t.mass && mass_other) {
                continue;
            }
            // A spell's "create a Cadet, then put a counter on each other Wizard token":
            // other than what it just made.
            if t.other && src_id.is_none() && self.last_targets.contains(&x.id) {
                continue;
            }
            if narrowed {
                if !self.perm_ok(r, x, &d) {
                    continue;
                }
            } else if t.restricted && !t.mass && !self.ext.legal_check.get() {
                // A narrowing the reader doesn't model: spare the biggest threats. (The
                // bot's caution, not a rule: it doesn't make an announced target illegal.)
                if x.p > 3 && x.mv > 3 {
                    continue;
                }
            }
            if !t.mass {
                if x.has(SHROUD) || (!mine && x.has(HEXPROOF)) {
                    continue;
                }
                // Protection from a colour: no source of that colour targets it, its
                // controller's included (CR 702.16b).
                if x.protection & src_colors != 0 || ctx.card.is_some_and(|c| self.type_protected(x, &c.subtypes)) {
                    continue;
                }
                // "~ can't be the target of abilities from artifact sources your opponents
                // control" (Species 8472; an artifact spell targets nothing).
                if !mine
                    && self.ext.later.on
                    && self
                        .src_perm(ctx)
                        .map_or(ctx.card.is_some_and(|c| c.is(T_ARTIFACT)), |s| {
                            s.is(T_ARTIFACT)
                        })
                    && self.static_holds(i, |t| t.starts_with(super::later::NO_ARTIFACTS))
                {
                    continue;
                }
                // Protection from everything: no one can target it, its controller either.
                if x.protection & PROT_ALL != 0 {
                    continue;
                }
                // "Hexproof from black", "hexproof from instants" (Knight of Grace, Elenda).
                if !mine
                    && (x.hexproof_from & src_colors & 0b11111 != 0
                        || x.hexproof_from & (1 << 5) != 0
                            && ctx.card.is_some_and(|c| c.is(T_INSTANT)))
                {
                    continue;
                }
                // (A choice, not a rule: a warded permanent is a legal target.)
                if !mine && !self.ext.legal_check.get() && !self.ward_payable_with(me, x, ward_paid) {
                    continue;
                }
            }
            out.push(i);
            if first {
                return out;
            }
        }
        self.keep_greatest(r, &mut out);
        out
    }

    /// Is `x` what a spell cast for less must target (`GameExtra::must_target`; 0: anything)?
    pub(crate) fn earns_discount(must: u8, x: &Perm) -> bool {
        match must {
            1 => x.tapped,
            2 => x.attacking,
            3 => x.attacking && !x.is_token(),
            _ => true,
        }
    }

    /// The legal targets for `t` that `cands`, what the bots choose among, leaves out: the
    /// other side of a "target creature", a ward that can't be paid. For the player at the
    /// table only (none for a bot).
    pub(crate) fn other_legal_targets(&self, ctx: &Ctx, t: &Target, cands: &[usize]) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        if t.mass || !self.is_human(ctx.ctrl) {
            return out;
        }
        self.ext.legal_check.set(true);
        for harmful in [true, false] {
            for i in self.candidates(ctx, t, harmful) {
                let fits = ctx.src.is_some() || Self::earns_discount(self.ext.must_target, &self.perms[i]);
                if fits && !cands.contains(&i) && !out.contains(&i) {
                    out.push(i);
                }
            }
        }
        self.ext.legal_check.set(false);
        out
    }

    /// Can `me` pay the ward of permanent `x` (mana, life, a discard, sacrifices, poison),
    /// without paying too much for it?
    pub fn ward_payable(&self, me: usize, x: &Perm) -> bool {
        self.ward_payable_with(me, x, |w| self.ward_mana_payable(me, w))
    }

    /// Can `me` pay the mana of "ward {`ward`}"?
    fn ward_mana_payable(&self, me: usize, ward: u8) -> bool {
        self.can_pay(me, &Mana::generic(ward as u32 + self.ext.ward_extra.get()))
    }

    /// `ward_payable`, with `mana_paid` answering `ward_mana_payable`.
    fn ward_payable_with(&self, me: usize, x: &Perm, mana_paid: impl Fn(u8) -> bool) -> bool {
        let w = x.card.map(|r| self.card(r).ward_cost).unwrap_or_default();
        let pl = &self.players[me];
        let mana_ok = x.ward == 0 || mana_paid(x.ward);
        let discard_ok = !pl.hand.is_empty();
        if w.discard_or_mana {
            return mana_ok || discard_ok;
        }
        // (Counted only for a ward that asks for it: this runs for every candidate target.)
        let mine = || {
            self.perms.iter().filter(|y| y.ctrl as usize == me && y.commander == 0).count()
        };
        mana_ok
            && (!w.discard || discard_ok)
            && (w.life == 0 || pl.life > w.life as i32 + 5)
            && (w.poison == 0 || (pl.poison as u32 + w.poison as u32) < 10)
            && (w.sacrifice == 0 || mine() > w.sacrifice as usize + 2)
    }

    /// Pays the ward of permanent `i` targeted by `me`. False if it can't be paid (the
    /// spell or ability is countered).
    pub fn pay_ward(&mut self, me: usize, i: usize) -> bool {
        let x = self.perms[i].clone();
        self.pay_ward_of(me, &x, self.ext.ward_spare)
    }

    /// Ward of permanent `i`, targeted by `me`. While targets are announced (S3b) ward is a
    /// triggered ability (CR 702.21a): it goes on the stack above the spell or ability and
    /// is paid when it resolves (`resolve_ward`); otherwise (targets chosen on resolution)
    /// it is paid now. True unless it went unpaid.
    pub fn ward_target(&mut self, me: usize, i: usize) -> bool {
        let (true, Some(sid)) = (self.ext.announcing, self.ext.announcing_id) else {
            return self.pay_ward(me, i);
        };
        let x = &self.perms[i];
        let w = x.card.map(|r| self.card(r).ward_cost).unwrap_or_default();
        if x.ward == 0 && w == WardCost::default() {
            return true;
        }
        self.pending.push(Pending {
            ctrl: x.ctrl,
            source: Some(x.id),
            card: x.card.unwrap_or((x.ctrl, NO_CARD)),
            back: false,
            ability: WARD_TRIGGER,
            snapshot: Some(x.clone()),
            subject: Some(sid),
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
        true
    }

    /// A ward trigger resolves (CR 702.21a): "counter that spell or ability unless its
    /// controller pays" the ward cost, as it was when the ability triggered. Countered here means marked: the spell or ability
    /// does nothing when it would resolve (`Announced::warded`).
    pub(crate) fn resolve_ward(&mut self, pend: &Pending) {
        let Some(sid) = pend.subject else { return };
        let Some(k) = self.stack.iter().rposition(|s| s.id == sid) else {
            return; // (It has left the stack already.)
        };
        let payer = self.stack[k].ctrl as usize;
        // The ward's cost is the one it triggered with, whatever has happened to the
        // permanent since (CR 113.7a: the trigger is independent of its source).
        let Some(x) = pend.snapshot.clone() else { return };
        // (A bot paying with sacrifices keeps the ability's own source when it can, where
        // the ability needs it: "exile ... until ~ leaves the battlefield" does nothing once
        // ~ is gone, CR 610.3b.)
        let spare = match &self.stack[k].kind {
            StackKind::Ability(a) => a.source.filter(|_| {
                self.pending_ability(a).is_some_and(|ab| {
                    ab.text.contains(UNTIL_SOURCE_LEAVES)
                        && ab.effects.iter().any(|e| matches!(e, Effect::Exile { until: true, .. }))
                })
            }),
            StackKind::Spell(_) => None,
        };
        if self.pay_ward_of(payer, &x, spare) {
            return;
        }
        // Countered (CR 702.21a, 701.6). It is marked, and leaves when it is next on top:
        // a spell as a countered spell (`cast_inner`, graveyard or where it goes when
        // countered), an ability doing nothing; the triggers above it (its cast triggers)
        // still resolve first. A spell that can't be countered stays and resolves (CR
        // 101.2: the ward's counter does nothing).
        let Some(k) = self.stack.iter().rposition(|s| s.id == sid) else { return };
        if let StackKind::Spell(sp) = &self.stack[k].kind {
            let c = &self.players[sp.list].cards[sp.idx as usize];
            if sp.protected || self.uncounterable(sp.ctrl, c, sp.spell_types) {
                self.note(|| format!("  (P{} doesn't pay the ward, but the spell can't be countered)", payer));
                return;
            }
        }
        self.note(|| format!("  (P{} doesn't pay the ward: it's countered)", payer));
        match &mut self.stack[k].kind {
            StackKind::Spell(sp) => {
                sp.targets.get_or_insert_with(Default::default).warded = true;
            }
            StackKind::Ability(_) => {
                if let Some(e) = self.ext.ability_targets.iter_mut().find(|e| e.0 == sid) {
                    e.1.warded = true;
                }
            }
        }
    }

    /// Pays the ward of permanent `x` (as it is or last was) for `me`. False if it can't be
    /// paid (the spell or ability is countered).
    pub fn pay_ward_of(&mut self, me: usize, x: &Perm, spare: Option<u32>) -> bool {
        let w = x.card.map(|r| self.card(r).ward_cost).unwrap_or_default();
        let mana = Mana::generic(x.ward as u32);
        if x.ward == 0 && w == WardCost::default() {
            return true;
        }
        if !self.ward_payable(me, x) {
            return false;
        }
        // (Described now: paying may sacrifice permanents and move `i`.)
        let desc = self.log.is_some().then(|| self.perm_desc(x));
        if w.discard_or_mana {
            if !self.pay(me, &mana) {
                self.discard(me);
            }
            return true;
        }
        if x.ward > 0 && !self.pay(me, &mana) {
            return false;
        }
        if w.life > 0 {
            self.lose_life(me, w.life as i32);
        }
        if w.discard {
            self.discard(me);
        }
        for _ in 0..w.sacrifice {
            let keep = spare.filter(|_| !self.is_human(me));
            let other = keep.and_then(|s| {
                (0..self.perms.len())
                    .filter(|&j| self.perms[j].ctrl as usize == me && self.perms[j].id != s)
                    .min_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)))
            });
            if let Some(j) = other.or_else(|| self.h_sacrifice(me, 0xFFFF, &Default::default())) {
                self.sacrifice(j);
            }
        }
        if w.poison > 0 {
            self.players[me].poison = self.players[me].poison.saturating_add(w.poison);
        }
        if let Some(d) = desc {
            self.note(|| format!("  P{} pays the ward of {}", me, d));
        }
        true
    }

    /// Picks targets and handles targeting side effects (ward is paid, "becomes the target"
    /// triggers, the owner may respond with protection). Returns perm ids still valid.
    fn choose(&mut self, ctx: &Ctx, t: &Target, harmful: bool) -> Vec<u32> {
        if let Some(ids) = self.prev_ids(ctx, t) {
            return ids;
        }
        // "Each of them" with nothing named before: nothing.
        if t.mass && t.restr.has(restrict::PREV) {
            return Vec::new();
        }
        let ids = self.choose_new(ctx, t, harmful);
        // "It" now means these (or nothing, if there was nothing to target).
        self.targeted = true;
        self.last_targets = ids.clone();
        ids
    }

    /// The source itself for "~", what "it" refers to, or new targets.
    fn pick(&mut self, ctx: &Ctx, t: &Target, harmful: bool) -> Vec<u32> {
        // "Choose target creature you control. Until end of turn, double its power ... and it
        // gains trample" (World War Hulk): "it"/"its" is the chosen creature, whichever effect
        // comes first (announced as the chapter triggers, S3a: the stored one, `choose`).
        if ctx.text.contains("choose target creature you control.") && !t.mass {
            let alive: Vec<u32> = self
                .last_targets
                .iter()
                .copied()
                .filter(|&id| self.idx(id).is_some())
                .collect();
            if !alive.is_empty() || self.targeted {
                return alive;
            }
            let mine = Target {
                kind: Kind::Creature,
                whose: Whose::Yours,
                mass: false,
                other: false,
                restricted: false,
                restr: Default::default(),
                count: 1,
            };
            return self.choose(ctx, &mine, false);
        }
        if let Some(ids) = self.prev_ids(ctx, t) {
            return ids;
        }
        if t.kind == Kind::It {
            return self
                .src_idx(ctx)
                .map(|i| self.perms[i].id)
                .into_iter()
                .collect();
        }
        self.choose(ctx, t, harmful)
    }

    /// What `Effect::Shrink` works out before it chooses (and its announcement too): the
    /// toughness and power it takes away, whether it lasts until its controller's next turn,
    /// whether it is temporary at all, and what the bot aims with (`ext.shrinking`).
    fn shrink_terms(
        &self,
        ctx: &Ctx,
        amount: &Amount,
        to: &Target,
        until_eot: bool,
    ) -> (i16, i16, bool, bool, Option<i16>) {
        let text = Txt(ctx.text);
        let n = stat(self.x_value(ctx, amount));
        // "Gets -3/-1": the power part can differ.
        let np = text
            .split(" -")
            .nth(1)
            .and_then(|r| r.split('/').next())
            .and_then(|d| d.parse::<i16>().ok())
            .filter(|_| text.contains(&format!("/-{}", n)))
            .unwrap_or(n);
        let harmful = to.whose != Whose::Yours;
        // "Gets -4/-1 until your next turn" (Garruk): a temporary -4/-1 lasting until
        // its controller's next turn (CR 611.2a), not a -1/-1 counter.
        let next_turn = !until_eot && text.contains("until your next turn");
        let temporary = until_eot || next_turn;
        let shrinking =
            (harmful && temporary && !to.mass && to.count <= 1 && np >= 0).then_some(n);
        (n, np, next_turn, temporary, shrinking)
    }

    /// A modal spell or ability as it goes on the stack: its modes are chosen (CR 601.2b,
    /// 603.3c; `given`, the modes of the spell a copy copies, CR 707.10), then each mode's
    /// targets (601.2c), in the order printed.
    pub(crate) fn announce_modes(
        &mut self,
        ctx: &Ctx,
        ab: &SimAbility,
        given: Option<Vec<(usize, usize)>>,
        card: (CardRef, bool),
    ) -> Announced {
        let modes = match given {
            Some(v) => v.into_iter().map(|e| e.0).collect(),
            None => {
                let modes = self.pick_modes(ctx, ab);
                self.mark_modes(ctx, ab, &modes);
                self.face_dilemma(ctx.ctrl, &modes);
                modes
            }
        };
        if self.log.is_some() && !modes.is_empty() {
            let line = format!("    {} chooses: {}", self.source_label(ctx), mode_names(ab, &modes));
            self.note(|| line);
        }
        let mut out = Announced {
            card: card.0,
            back: card.1,
            ..Default::default()
        };
        let mut held = Vec::new();
        for m in modes {
            let v = &ab.mode_views[m];
            if let ([Effect::Rule(l)], Some(src)) = (&v.effects[..], ctx.src) {
                if l == super::special::COUNTER_ABILITY {
                    self.target_ability(ctx.ctrl, src);
                }
            }
            let slots = mode_slots(v).unwrap_or_default();
            if slots.is_empty() || out.warded {
                held.push((m, 0));
                continue;
            }
            let vctx = Ctx {
                text: &v.text,
                until_eot: v.until_eot,
                card_restr: v.card_restr,
                ..ctx.clone()
            };
            let a = self.announce_targets_of(&vctx, v, &slots, card);
            out.warded |= a.warded;
            held.push((m, a.slots.len()));
            out.slots.extend(a.slots);
            if !a.division.is_empty() {
                out.division = a.division;
            }
        }
        out.modes = Some(held);
        out
    }

    /// The modes chosen for a modal ability now, in the order printed (CR 700.2).
    fn pick_modes(&mut self, ctx: &Ctx, ab: &SimAbility) -> Vec<usize> {
        #[cfg(test)]
        if let Some(modes) = super::trk_simple_tests::asked_modes() {
            return modes;
        }
        // "Choose one that hasn't been chosen" (Demonic Pact): each mode once.
        // "... that hasn't been chosen this turn" (The Vision): each turn anew.
        let source = ctx.src.and_then(|id| self.idx(id));
        let used = match source.filter(|_| has!(ab.text, "hasn't been chosen")) {
            Some(i) if has!(ab.text, "hasn't been chosen this turn") => self.perms[i].modes_this_turn,
            Some(i) => self.perms[i].modes_used,
            None => 0,
        };
        let mut modes = self.h_modes(ctx, ab, used);
        modes.sort_unstable();
        modes
    }

    /// Player `p` chose `modes` for a spell or ability: one or more of them is a dilemma
    /// faced, one however many modes (CR 700.17).
    fn face_dilemma(&mut self, p: usize, modes: &[usize]) {
        if modes.is_empty() {
            return;
        }
        self.players[p].px.dilemmas_turn = self.players[p].px.dilemmas_turn.saturating_add(1);
        self.emit(Ev::Dilemma, p, None);
    }

    /// Remembers the modes chosen, for "choose one that hasn't been chosen".
    fn mark_modes(&mut self, ctx: &Ctx, ab: &SimAbility, modes: &[usize]) {
        let source = ctx.src.and_then(|id| self.idx(id));
        let Some(i) = source.filter(|_| has!(ab.text, "hasn't been chosen")) else {
            return;
        };
        for &m in modes.iter().filter(|&&m| m < 32) {
            if has!(ab.text, "hasn't been chosen this turn") {
                self.perms[i].modes_this_turn |= 1 << m;
            } else {
                self.perms[i].modes_used |= 1 << m;
            }
        }
    }

    /// Can permanent `id` be target `j` of the slot `ids`, of a spell of `p`'s with this text?
    /// The limits an effect keeps in its own code rather than in its slot's `Target`: which
    /// side each of two targets is on, who owns it, how the two go together.
    fn fits_among(&self, text: &str, p: usize, ids: &[u32], j: usize, id: u32) -> bool {
        let Some(x) = self.idx(id).map(|i| &self.perms[i]) else {
            return true; // (a player)
        };
        let other = ids
            .iter()
            .enumerate()
            .find(|&(k, _)| k != j)
            .and_then(|(_, &o)| self.idx(o))
            .map(|i| &self.perms[i]);
        let own = x.ctrl as usize == p;
        if text.starts_with("target creature you control fights target creature ") {
            return own == (j == 0);
        }
        if text.contains("target creatures controlled by different players") {
            return other.is_none_or(|o| o.ctrl != x.ctrl);
        }
        if super::compile::targets_what_you_own(text) {
            return x.owner as usize == p;
        }
        if text.contains("target creatures and/or lands") {
            return x.is_creature() || x.is(T_LAND);
        }
        if super::compile::exchanges_two_targets(text) {
            let kinds = T_CREATURE | T_ARTIFACT | T_ENCHANTMENT | T_PLANESWALKER;
            return !x.is(T_LAND)
                && other.is_none_or(|o| o.types & x.types & kinds != 0);
        }
        true
    }

    /// The spell or ability about to resolve announced one target, and its owner may change it
    /// ("change the target of target spell or ability with a single target": Bolt Bend, CR
    /// 115.7a): a permanent of an opponent of its controller's, or such an opponent, that it
    /// would harm. The new target is any other legal one: a permanent, or a player where the
    /// slot takes players.
    fn offer_redirect(&mut self, pend: &Pending, ab: &SimAbility) {
        let me = pend.ctrl as usize;
        let Some(a) = self.ext.stored_targets.as_ref().filter(|a| !a.warded) else {
            return;
        };
        let Some(n) = a.slots.iter().position(|ids| !ids.is_empty()) else {
            return;
        };
        let now = a.slots[n][0];
        let owner = match (subject_player(now), self.idx(now)) {
            (Some(o), _) => o,
            (None, Some(i)) => self.perms[i].ctrl as usize,
            _ => return,
        };
        if owner == me || !self.opponents(me).contains(&owner) || !ai::holds_redirect(self, owner) {
            return;
        }
        let views: Vec<&SimAbility> = match &a.modes {
            Some(m) => m.iter().filter_map(|&(m, _)| ab.mode_views.get(m)).collect(),
            None => vec![ab],
        };
        let mut slots = Vec::new();
        for v in views {
            slots.extend(mode_slots(v).unwrap_or_default().into_iter().map(|s| (v, s)));
        }
        let Some((v, slot)) = slots.get(n).filter(|_| slots.len() == a.slots.len()) else {
            return;
        };
        let damage = matches!(slot.kind, SlotKind::Damage | SlotKind::Divided);
        // (A divided slot's own target only says "creature": the effect's says which kinds.)
        let t = match v.effects.get(slot.effect) {
            Some(Effect::Damage { to, .. }) if damage => to,
            _ => slot.target,
        };
        let text = v.text.as_str();
        let harmful = match subject_player(now) {
            Some(_) => harms_a_player(text),
            // (Neither good nor bad in itself, so bad for an opponent's: Multiply by Zero,
            // Mabel, Bitter Recluse.)
            None => {
                slot.harmful
                    || text.contains("has base power and toughness")
                    || text.contains("remove up to three counters")
            }
        };
        if !harmful || slot.kind == SlotKind::Card {
            return;
        }
        let (alts, amount, by) = {
            let ctx = self.announce_ctx(pend, v);
            if !self.target_legal_now(&ctx, t, now) {
                return;
            }
            let anything = damage && t.kind.takes_both();
            let mut alts: Vec<u32> = Vec::new();
            if subject_player(now).is_none() || anything {
                alts.extend(self.perms.iter().map(|x| x.id));
                // (The limits of `fits_among` are for spells with two targets.)
                alts.retain(|&id| self.target_legal_now(&ctx, t, id));
                // "... that player controls": the same player's.
                if t.restr.has(restrict::PER_OPPONENT) {
                    alts.retain(|&id| self.idx(id).is_some_and(|i| self.perms[i].ctrl as usize == owner));
                }
            }
            if subject_player(now).is_some() || anything {
                let theirs = text.contains("target opponent");
                alts.extend(
                    (0..self.players.len())
                        .filter(|&q| self.players[q].alive)
                        .filter(|&q| if q == me { !theirs } else { !self.player_hexproof(q) })
                        .filter(|q| !theirs || self.opponents(me).contains(q))
                        .map(player_subject),
                );
            }
            alts.retain(|&id| id != now);
            // How much damage, when the card says.
            let amount = match v.effects.get(slot.effect) {
                Some(Effect::Damage { amount, .. }) if damage && !amount.x => Some(amount.n),
                _ => None,
            };
            let by = if self.is_human(owner) { self.source_label(&ctx) } else { String::new() };
            (alts, amount, by)
        };
        let moved = ai::redirect_single(self, owner, me, now, &alts, amount, &by);
        self.redirect_settled(now, moved.unwrap_or(now));
        if let Some(new) = moved {
            if !self.now_targeted(me, new, pend.cast) {
                if let Some(a) = self.ext.stored_targets.as_mut() {
                    a.warded = true;
                }
            }
        }
    }

    /// An Aura spell's one target, as `offer_redirect` (an Aura that helps isn't answered).
    pub(crate) fn offer_aura_redirect(&mut self, sp: &mut super::state::SpellOnStack) {
        let (p, card) = (sp.ctrl, (sp.list as u8, sp.idx));
        let c = self.card(card);
        if sp.back || !c.is(T_AURA) || !c.harmful_aura {
            return;
        }
        let Some(a) = sp.targets.as_mut().filter(|a| !a.warded) else {
            return;
        };
        let Some(now) = a.slots.front_mut().and_then(|ids| ids.first_mut()) else {
            return;
        };
        let Some(i) = self.idx(*now) else { return };
        let owner = self.perms[i].ctrl as usize;
        if !self.opponents(p).contains(&owner)
            || !ai::holds_redirect(self, owner)
            || !self.aura_spell_target_legal(p, card, &self.perms[i])
        {
            return;
        }
        let alts: Vec<u32> = self
            .perms
            .iter()
            .filter(|x| x.id != *now && self.aura_spell_target_legal(p, card, x))
            .map(|x| x.id)
            .collect();
        let by = c.name.clone();
        if let Some(new) = ai::redirect_single(self, owner, p, *now, &alts, None, &by) {
            *now = new;
            if !self.now_targeted(p, new, true) {
                if let Some(a) = sp.targets.as_mut() {
                    a.warded = true;
                }
            }
        }
    }

    /// `id` has become the target of player `p`'s spell or ability in place of another. (It was
    /// not cast at it: "whenever you cast a spell that targets" doesn't see this.) False if its
    /// ward counters the spell (`spell`) or ability: `p` pays as it resolves, not later.
    fn now_targeted(&mut self, p: usize, id: u32, spell: bool) -> bool {
        self.actor = p as u8;
        match subject_player(id) {
            Some(o) => self.emit(Ev::Targeted, o, None),
            None => {
                if let Some(i) = self.idx(id) {
                    let snap = self.perms[i].clone();
                    self.last_ctrl = Some(snap.ctrl);
                    self.emit_about(Ev::Targeted, snap.ctrl as usize, &snap);
                    if snap.ctrl as usize != p && !self.pay_ward_of(p, &snap, None) {
                        return spell && self.ext.resolving_uncounterable;
                    }
                }
            }
        }
        true
    }

    /// Player `me` may choose new targets for the spell on the stack that targets permanent
    /// `about` (CR 115.7d: any number of its targets, each new one legal for the spell and its
    /// controller). A bot sends an opponent's harmful spell away from `about`, at the most
    /// valuable permanent that isn't its own (or the caster's face); the player at the table
    /// is asked about each target. (Targets that are cards in graveyards, or "target player",
    /// stay as they are.)
    fn new_targets_for_spell(&mut self, me: usize, about: u32) {
        let targets_it = |x: &StackItem| match &x.kind {
            StackKind::Spell(sp) => sp
                .targets
                .as_ref()
                .is_some_and(|a| a.slots.iter().any(|s| s.contains(&about))),
            StackKind::Ability(_) => false,
        };
        let Some(k) = self.stack.iter().rposition(targets_it) else {
            return;
        };
        let spell_id = self.stack[k].id;
        let StackKind::Spell(sp) = &self.stack[k].kind else {
            return;
        };
        let Some(mut held) = sp.targets.clone() else {
            return;
        };
        let (p, card, back, x, teamwork) =
            (sp.ctrl, (sp.list as u8, sp.idx), sp.back, sp.x, sp.teamwork);
        let how = super::compile::CastAs {
            kicked: sp.kicked,
            gift: sp.gift,
            teamwork: sp.teamwork,
            from_graveyard: sp.from_graveyard,
        };
        let c: &'a SimCard = &self.players[card.0 as usize].cards[card.1 as usize];
        let aura = !back && c.is(T_AURA);
        // Each slot with the text it is read from (a modal spell's: its mode's).
        let mut slots: Vec<(&'a SimAbility, super::compile::Slot<'a>)> = Vec::new();
        if !aura {
            let Some(ab) = super::compile::announced_face_as(c, back, how) else {
                return;
            };
            let views: Vec<&'a SimAbility> = match &held.modes {
                Some(m) => m.iter().filter_map(|&(m, _)| ab.mode_views.get(m)).collect(),
                None => vec![ab],
            };
            for v in views {
                slots.extend(mode_slots(v).unwrap_or_default().into_iter().map(|s| (v, s)));
            }
            if slots.len() < held.slots.len() {
                return;
            }
            // "Exile up to one target Equipment attached to that creature" (Fiery Annihilation):
            // one targeted only fits the creature it is on, so both stay.
            let on_it = |n: &usize| {
                !held.slots[*n].is_empty()
                    && slots[*n].0.text.contains("target equipment attached to that creature")
                    && slots[*n].1.kind == SlotKind::Perm
            };
            if (0..held.slots.len()).any(|n| on_it(&n)) {
                return;
            }
        }
        let mut moved: Vec<u32> = Vec::new();
        for n in 0..held.slots.len() {
            if slots.get(n).is_some_and(|s| s.1.kind == SlotKind::Same) {
                held.slots[n] = held.slots[n - 1].clone();
                continue;
            }
            if slots.get(n).is_some_and(|s| matches!(s.1.kind, SlotKind::Card | SlotKind::Player)) {
                continue;
            }
            for j in 0..held.slots[n].len() {
                let now = held.slots[n][j];
                // (The "target opponent" of Harmless Offering's pair.)
                let any_target = slots
                    .get(n)
                    .is_some_and(|s| s.1.target.kind.takes_both());
                if subject_player(now).is_some() && !any_target {
                    continue;
                }
                let legal = |g: &Self, id: u32| match slots.get(n) {
                    None => g
                        .idx(id)
                        .is_some_and(|i| g.aura_spell_target_legal(p, card, &g.perms[i])),
                    Some((v, s)) => {
                        let ctx = Ctx {
                            ctrl: p,
                            src: None,
                            snap: None,
                            card: Some(c),
                            card_ref: Some(card),
                            subject: None,
                            text: &v.text,
                            until_eot: v.until_eot,
                            overload: false,
                            card_restr: v.card_restr,
                            x,
                            paid: None,
                            teamwork,
                            about: None,
                        };
                        g.target_legal_now(&ctx, s.target, id)
                            && g.fits_among(&v.text, p, &held.slots[n], j, id)
                    }
                };
                let face = slots.get(n).is_some_and(|s| {
                    matches!(s.1.kind, SlotKind::Damage | SlotKind::Divided)
                        && s.1.target.kind.takes_both()
                });
                let mut others: Vec<u32> = self.perms.iter().map(|x| x.id).collect();
                if face {
                    others.extend((0..self.players.len()).map(player_subject));
                }
                others.retain(|&id| !held.slots[n].contains(&id) && legal(self, id));
                let harmful = slots.get(n).map_or(c.harmful_aura, |s| s.1.harmful);
                let bot = if harmful && p != me && now == about {
                    let worth = |id: u32| match self.idx(id) {
                        Some(i) => ai::perm_value(self, i),
                        None => 0.0,
                    };
                    others
                        .iter()
                        .copied()
                        .filter(|&id| match (subject_player(id), self.idx(id)) {
                            (Some(o), _) => o == p,
                            (None, Some(i)) => self.perms[i].ctrl as usize != me,
                            _ => false,
                        })
                        .max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
                } else {
                    None
                };
                let desc = |id: u32| match subject_player(id) {
                    Some(o) => format!("P{o}"),
                    None => self.id_desc(id),
                };
                let prompt = format!("{} targets {}: which new target? (or none)", c.name, desc(now));
                let pick = self.h_choose(
                    me,
                    &prompt,
                    || others.iter().map(|&id| desc(id)).collect(),
                    bot.and_then(|b| others.iter().position(|&id| id == b)),
                    true,
                );
                if let Some(&id) = pick.and_then(|k| others.get(k)) {
                    let line = format!("    {} now targets {}", c.name, desc(id));
                    self.note(|| line);
                    held.slots[n][j] = id;
                    moved.push(id);
                }
            }
        }
        if moved.is_empty() {
            return;
        }
        if let StackKind::Spell(sp) = &mut self.stack[k].kind {
            sp.targets = Some(held);
        }
        // Ward and "becomes the target" see the new targets; "whenever a player casts a spell
        // that targets ..." doesn't, the spell having been cast already.
        let outer = std::mem::replace(&mut self.ext.announcing, true);
        let outer_id = self.ext.announcing_id.replace(spell_id);
        let watch = self.ext.cast_watch.take();
        for id in moved {
            let Some(i) = self.idx(id) else { continue };
            if self.perms[i].ctrl as usize != p {
                self.ward_target(p, i);
            }
            self.actor = p as u8;
            self.emit_targeted(id);
        }
        self.ext.cast_watch = watch;
        (self.ext.announcing, self.ext.announcing_id) = (outer, outer_id);
    }

    /// Step S3a: chooses the targets of an announced ability as its spell is cast, one
    /// entry per slot. The choice, ward and the triggers that targeting sets off happen
    /// now; the targets' owners answer when the ability resolves (`stored_now`).
    pub(crate) fn announce_targets_of(
        &mut self,
        ctx: &Ctx,
        ab: &SimAbility,
        slots: &[super::compile::Slot],
        card: (CardRef, bool),
    ) -> Announced {
        let mut out = Announced {
            card: card.0,
            back: card.1,
            ..Default::default()
        };
        // What the resolver remembers between effects belongs to whatever is resolving.
        let saved = (
            std::mem::take(&mut self.last_targets),
            self.last_ctrl,
            self.targeted,
        );
        let saved_hits = (
            std::mem::take(&mut self.ext.dmg_hits),
            std::mem::take(&mut self.ext.not_targets),
        );
        let outer_ward = std::mem::replace(&mut self.ext.ward_countered, false);
        let outer = std::mem::replace(&mut self.ext.announcing, true);
        let outer_kind = self.effect_kind;
        let mixed = ctx.text.contains("up to") && !super::compile::first_target_optional(ctx.text);
        let outer_needs = self.ext.needs_target;
        // The second target of an effect that chose both as it ran for the first.
        let mut second: Option<Vec<u32>> = None;
        for (n, slot) in slots.iter().enumerate() {
            self.ext.needs_target = mixed && n == 0;
            let (t, harmful, kind) = (slot.target, slot.harmful, slot.kind);
            // (Fleeting Distraction, worth its card alone, needs a target too, CR 601.2c: with
            // none of theirs, the least valuable of ours.)
            // (A trigger's forced pick, `h_targets`, sees to that itself.)
            let weakens_ours = !self.ext.forced_pick
                && matches!(ab.effects.get(slot.effect), Some(Effect::Rule(l)) if l.starts_with("weakens a"))
                && self.candidates(ctx, t, true).is_empty();
            let harmful = harmful && !weakens_ours;
            // (Old Fat Spider's chapter II is read from its text, with no effect.)
            static FROM_TEXT: Effect = Effect::Rule(String::new());
            let effect = ab.effects.get(slot.effect).unwrap_or(&FROM_TEXT);
            self.effect_kind = match kind {
                SlotKind::Destroy => "destroy",
                SlotKind::Exile => "exile",
                SlotKind::Damage => "damage",
                SlotKind::Fight => "fight",
                SlotKind::Card
                | SlotKind::Blink
                | SlotKind::Player
                | SlotKind::Fighter
                | SlotKind::Keywords
                | SlotKind::Perm => super::audit::effect_kind(effect),
                SlotKind::Pick | SlotKind::Shrink | SlotKind::Divided => super::audit::effect_kind(effect),
                SlotKind::Same => self.effect_kind,
            };
            // The same setup as the effect's own (`Effect::Destroy`, `Effect::Exile`).
            let ids = match kind {
                SlotKind::Destroy => {
                    let o = std::mem::replace(&mut self.ext.destroying, harmful && !t.mass);
                    let ids = self.choose_new(ctx, t, harmful);
                    self.ext.destroying = o;
                    ids
                }
                SlotKind::Exile => {
                    let until = matches!(effect, Effect::Exile { until: true, .. });
                    let give_up = !harmful && !t.mass && !until;
                    let o = std::mem::replace(&mut self.ext.own_pick, give_up as u8);
                    let ids = self.choose_new(ctx, t, harmful);
                    self.ext.own_pick = o;
                    ids
                }
                // (`Effect::Pump`, `Effect::Grant`, `Effect::PlusCounters`: a plain `pick`.
                // A bounce of our own picks as `Effect::Bounce` does.)
                SlotKind::Pick => {
                    let cheap = matches!(effect, Effect::Bounce(b) if bounce_picks_cheap(ctx.text, b));
                    let now = if cheap {
                        2
                    } else if weakens_ours {
                        1
                    } else {
                        self.ext.own_pick
                    };
                    let o = std::mem::replace(&mut self.ext.own_pick, now);
                    let ids = self.choose_new(ctx, t, harmful);
                    self.ext.own_pick = o;
                    ids
                }
                SlotKind::Shrink => {
                    let Effect::Shrink {
                        amount, until_eot, ..
                    } = effect
                    else {
                        unreachable!("a shrink slot comes from Effect::Shrink")
                    };
                    let (.., shrinking) = self.shrink_terms(ctx, amount, t, *until_eot);
                    let o = std::mem::replace(&mut self.ext.shrinking, shrinking);
                    let ids = self.choose_new(ctx, t, harmful);
                    self.ext.shrinking = o;
                    ids
                }
                SlotKind::Same => out.slots.back().cloned().unwrap_or_default(),
                // A bite's creature of ours: chosen and targeted now; the damage slot after
                // it reads it (`GameExtra::announced_fighter`).
                SlotKind::Fighter => {
                    let id = self.bite_fighter(ctx).map(|i| self.perms[i].id);
                    self.ext.announced_fighter = id;
                    id.into_iter().collect()
                }
                // A card in a graveyard: the effect chooses it (`Game::grave_target`) and,
                // announcing, returns nothing.
                SlotKind::Card
                | SlotKind::Blink
                | SlotKind::Player
                | SlotKind::Keywords
                | SlotKind::Perm => {
                    if let Some(ids) = second.take() {
                        ids
                    } else {
                        self.ext.announce_out.clear();
                        self.ext.announce_division.clear();
                        self.apply(ctx, effect);
                        // (The modes of Hela's Arcanum.)
                        if !self.ext.announce_division.is_empty() {
                            out.division = std::mem::take(&mut self.ext.announce_division);
                        }
                        let mut ids = std::mem::take(&mut self.ext.announce_out);
                        // (A player and a permanent of one effect: Rules of Acquisition.)
                        let both = matches!(effect, Effect::Rule(l) if l.starts_with("special: "))
                            && slots.get(n + 1).is_some_and(|s| s.effect == slot.effect);
                        if both {
                            second = Some(ids.split_off(ids.len().min(1)));
                        }
                        ids
                    }
                }
                // Damage chooses its own way (what dies to it, a player's face): the
                // effect itself runs up to its choice and what targeting sets off, and
                // deals nothing (`Effect::Damage` under `announcing`).
                SlotKind::Damage => {
                    let excess = self.last_excess;
                    self.ext.announce_out.clear();
                    self.apply(ctx, effect);
                    self.last_excess = excess;
                    std::mem::take(&mut self.ext.announce_out)
                }
                // Divided damage: the effect picks its targets and split (`Effect::Damage`
                // under `announcing`).
                SlotKind::Divided => {
                    self.ext.announce_out.clear();
                    self.ext.announce_division.clear();
                    self.apply(ctx, effect);
                    out.division = std::mem::take(&mut self.ext.announce_division);
                    std::mem::take(&mut self.ext.announce_out)
                }
                // A fight chooses as the effect does (a fight its creature wins), judging
                // the creature with what the ability does to it first: its pumps and +1/+1
                // counters (Troll Negotiations, Abomination's power-up). Only what goes on
                // the fighter counts: the target chosen before ("then it fights"), or the
                // source itself when it fights.
                SlotKind::Fight => {
                    use crate::abilities::Kind;
                    use crate::restrict::PREV;
                    let then_it = ctx.text.contains("then it fights");
                    let on_fighter: Vec<usize> = slots
                        .iter()
                        .filter(|s| s.effect < slot.effect && then_it)
                        .map(|s| s.effect)
                        .collect();
                    let (mut bp, mut bt) = (0i32, 0i32);
                    for (k, e) in ab.effects[..slot.effect].iter().enumerate() {
                        let fighter = |to: &Target| {
                            on_fighter.contains(&k)
                                || !then_it && to.kind == Kind::It && !to.restr.has(PREV) && !to.mass
                        };
                        match e {
                            Effect::Pump { power, toughness, to, .. } if fighter(to) => {
                                // "Gets +X/+X" (Primal Might): the X paid, as the pump
                                // itself reads it.
                                let t = ctx.text;
                                let x = (t.contains("+x/") || t.contains("/+x")).then(|| {
                                    self.x_value(ctx, &crate::abilities::Amount { n: 3, x: true })
                                });
                                bp += x.filter(|_| t.contains("+x/")).unwrap_or(*power);
                                bt += x.filter(|_| t.contains("/+x")).unwrap_or(*toughness);
                            }
                            Effect::PlusCounters { amount, to } if !amount.x && fighter(to) => {
                                bp += amount.n;
                                bt += amount.n;
                            }
                            _ => {}
                        }
                    }
                    let c = |v: i32| v.clamp(-100, 100) as i16;
                    self.ext.fight_bonus = (c(bp), c(bt));
                    self.ext.announce_out.clear();
                    self.apply(ctx, effect);
                    self.ext.fight_bonus = (0, 0);
                    std::mem::take(&mut self.ext.announce_out)
                }
            };
            out.slots.push_back(ids);
            if std::mem::take(&mut self.ext.ward_countered) {
                out.warded = true;
                break;
            }
        }
        self.ext.needs_target = outer_needs;
        self.ext.announced_fighter = None;
        self.effect_kind = outer_kind;
        self.ext.announcing = outer;
        self.ext.ward_countered = outer_ward;
        (self.last_targets, self.last_ctrl, self.targeted) = saved;
        (self.ext.dmg_hits, self.ext.not_targets) = saved_hits;
        out
    }

    /// The next announced target of the ability resolving now, if it has announced
    /// targets: one entry per target it asks for, in order. Once they are used up,
    /// whatever else it chooses, it chooses as it resolves.
    pub(crate) fn take_stored_slot(&mut self) -> Option<Vec<u32>> {
        if self.ext.announcing {
            return None;
        }
        let a = self.ext.stored_targets.as_mut()?;
        let ids = a.slots.pop_front();
        debug_assert!(
            ids.is_some(),
            "an announced ability asked for more targets than it announced"
        );
        if a.slots.is_empty() {
            self.ext.stored_targets = None;
        }
        ids
    }

    /// `legal_now` for an announced target that may be a player (`player_subject`): a
    /// player is a legal target while still in the game; a graveyard card (`card_subject`)
    /// while it is still in that graveyard.
    pub(crate) fn target_legal_now(&self, ctx: &Ctx, t: &Target, id: u32) -> bool {
        if subject_card(id).is_some() {
            return self.card_target_now(id).is_some();
        }
        match subject_player(id) {
            // (Nor one who has gained hexproof against this ability's controller, CR 702.11c.)
            Some(o) => {
                self.players.get(o).is_some_and(|p| p.alive)
                    && (o == ctx.ctrl || !self.player_hexproof(o))
            }
            None => self.legal_now(ctx, t, id),
        }
    }

    /// Where the announced graveyard card `id` (`card_subject`) is now: its owner and place
    /// in their graveyard, if it is still there.
    pub(crate) fn card_target_now(&self, id: u32) -> Option<(usize, usize)> {
        let (o, c, stamp) = subject_card(id)?;
        let pl = self.players.get(o)?;
        // (The same object: it hasn't left the graveyard and come back since, CR 400.7.)
        if pl.grave_stamp(c) & 0x7FF != stamp {
            return None;
        }
        let k = pl.graveyard.iter().rposition(|&x| x == c)?;
        Some((o, k))
    }

    /// The permanent of ours "exile up to one target creature you control, then return it"
    /// blinks: announced, the one chosen then if it is still ours and of the kind (CR
    /// 608.2b); while announcing, chosen as the effect chooses and kept (nothing is exiled
    /// yet, but it is targeted); otherwise chosen now.
    fn blink_target(
        &mut self,
        ctx: &Ctx,
        types: u16,
        choose: impl FnOnce(&Self) -> Option<usize>,
    ) -> Option<usize> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                // Still what the exile clause names (CR 608.2b): ours, not the source, of
                // its types, and not a token where it says "nontoken" (`blink_types`).
                let clause = ctx.text.split("exile ").nth(1).and_then(|r| r.split([',', '.']).next());
                let nontoken = clause.is_some_and(|c| c.contains("nontoken"));
                // ("Another target nonland, nontoken permanent" - Wiccan - and "nontoken
                // artifact or creature" - The Mighty Thor: anyone's.)
                let anyones = if super::compile::blinks_anyones(ctx.text) {
                    Some(&*super::compile::ANYONES_OTHER_NONLAND)
                } else if super::compile::blinks_artifact_or_creature(ctx.text) {
                    Some(&*super::compile::NONTOKEN_ARTIFACT_OR_CREATURE)
                } else {
                    None
                };
                if let Some(t) = anyones {
                    let now = ids
                        .first()
                        .copied()
                        .filter(|&id| self.legal_now(ctx, t, id))
                        .and_then(|id| self.idx(id));
                    if now.is_none() && !ids.is_empty() {
                        self.note(|| "    (its target is gone or no longer legal)".into());
                    }
                    return now;
                }
                let now = ids.first().and_then(|&id| self.idx(id)).filter(|&i| {
                    let x = &self.perms[i];
                    x.ctrl as usize == ctx.ctrl
                        && Some(x.id) != ctx.src
                        && (x.is(types) || types & T_CREATURE != 0 && x.is_creature())
                        && (types & T_LAND != 0 || !x.is(T_LAND))
                        && !(nontoken && x.is_token())
                });
                if now.is_none() && !ids.is_empty() {
                    self.note(|| "    (its target is gone or no longer legal)".into());
                }
                return now;
            }
        }
        let pick = choose(self);
        if self.ext.announcing {
            if let Some(i) = pick {
                let id = self.perms[i].id;
                if self.log.is_some() {
                    let line = format!(
                        "    {} blink targets {}",
                        self.source_label(ctx),
                        self.perm_desc(&self.perms[i])
                    );
                    self.note(|| line);
                }
                self.actor = ctx.ctrl as u8;
                self.emit_targeted(id);
                self.ext.announce_out.push(id);
            }
            return None;
        }
        pick
    }

    /// The card in a graveyard that "return target creature card from your graveyard"
    /// returns (owner, place): announced, the card chosen then if it is still there (CR
    /// 608.2b); while announcing, chosen as the effect chooses and kept (nothing returns
    /// yet); otherwise chosen now.
    pub(crate) fn grave_target(
        &mut self,
        ctx: &Ctx,
        choose: impl FnOnce(&Self) -> Option<(usize, usize)>,
    ) -> Option<(usize, usize)> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                let now = ids.first().and_then(|&id| self.card_target_now(id));
                if now.is_none() && !ids.is_empty() {
                    self.note(|| "    (its target is gone or no longer legal)".into());
                }
                return now;
            }
        }
        let pick = choose(self);
        if self.ext.announcing {
            if let Some((o, k)) = pick {
                let c = self.players[o].graveyard[k];
                if self.log.is_some() {
                    let line = format!(
                        "    {} targets {} in P{}'s graveyard",
                        self.source_label(ctx),
                        self.players[o].cards[c as usize].name,
                        o
                    );
                    self.note(|| line);
                }
                self.ext.announce_out.push(card_subject(o, c, self.players[o].grave_stamp(c)));
            }
            return None;
        }
        pick
    }

    /// A target permanent that an effect picks its own way (`SlotKind::Perm`: "attach it to
    /// target creature you control", "target creature becomes prepared", "create a token
    /// that's a copy of target creature"): announced, the one chosen then if it is still a
    /// legal target for `t` (CR 608.2b); while announcing, chosen as the effect chooses and
    /// made a target (its ward paid if it is an opponent's), and nothing more happens;
    /// otherwise chosen now.
    pub(crate) fn perm_target(
        &mut self,
        ctx: &Ctx,
        t: &Target,
        choose: impl FnOnce(&mut Self) -> Option<usize>,
    ) -> Option<usize> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                let now = ids
                    .first()
                    .copied()
                    .filter(|&id| self.legal_now(ctx, t, id))
                    .and_then(|id| self.idx(id));
                if now.is_none() && !ids.is_empty() {
                    self.note(|| "    (its target is gone or no longer legal)".into());
                }
                return now;
            }
        }
        let pick = choose(self);
        if self.ext.announcing {
            if let Some(i) = pick {
                // (What it announces must be a legal target, or it fizzles for nothing.)
                debug_assert!(
                    self.legal_now(ctx, t, self.perms[i].id),
                    "{} announces an illegal target: {}",
                    self.source_label(ctx),
                    self.perm_desc(&self.perms[i])
                );
                let me = ctx.ctrl;
                if self.perms[i].ctrl as usize == me || self.ward_target(me, i) {
                    let id = self.perms[i].id;
                    if self.log.is_some() {
                        let line = format!(
                            "    {} targets {}",
                            self.source_label(ctx),
                            self.perm_desc(&self.perms[i])
                        );
                        self.note(|| line);
                    }
                    self.actor = me as u8;
                    self.emit_targeted(id);
                    self.ext.announce_out.push(id);
                }
            }
            return None;
        }
        pick
    }

    /// "Any number of target ..." held in one slot (`SlotKind::Perm`): announced, those chosen
    /// then that are still legal (CR 608.2b); while announcing, chosen and made targets, and
    /// `None`; otherwise chosen now.
    pub(crate) fn many_targets(
        &mut self,
        ctx: &Ctx,
        t: &Target,
        choose: impl FnOnce(&mut Self) -> Vec<u32>,
    ) -> Option<Vec<u32>> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            let mut ids = self.take_stored_slot().unwrap_or_default();
            ids.retain(|&id| self.legal_now(ctx, t, id));
            return Some(ids);
        }
        let ids = choose(self);
        if self.ext.announcing {
            for id in ids {
                self.perm_target(ctx, t, |g| g.idx(id));
            }
            return None;
        }
        Some(ids)
    }

    /// The Equipment player `me` controls that isn't attached to `host`, and of those the
    /// ones the bot moves there: with `loose`, only what is on no creature.
    fn gear_for(&self, ctx: &Ctx, host: u32, loose: bool) -> (Vec<usize>, Vec<usize>) {
        let any = &*super::compile::ANY_PERMANENT;
        let all: Vec<usize> = (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                x.ctrl as usize == ctx.ctrl
                    && x.is(T_EQUIPMENT)
                    && !x.is_creature()
                    && x.id != host
                    && x.attached != Some(host)
                    && self.legal_now(ctx, any, x.id)
            })
            .collect();
        let bot = all
            .iter()
            .copied()
            .filter(|&i| !loose || self.perms[i].attached.is_none_or(|h| self.idx(h).is_none()))
            .collect();
        (all, bot)
    }

    /// Attaches the Equipment `ids` that player `me` still controls to `host`; how many.
    fn attach_all(&mut self, me: usize, ids: &[u32], host: u32) -> i32 {
        let mut n = 0;
        for &id in ids {
            let Some(i) = self.idx(id) else { continue };
            let x = &self.perms[i];
            if x.ctrl as usize == me && x.is(T_EQUIPMENT) && !x.is_creature() && x.attached != Some(host) {
                self.attach_to(i, host);
                n += 1;
            }
        }
        self.recalc();
        n
    }

    /// Two targets held in one slot, both needed (`SlotKind::Perm`: Shuri, Burglar's Plot):
    /// announced, the two chosen then if both are still legal (CR 608.2b); while announcing,
    /// chosen and made targets, and `None`; otherwise chosen now.
    fn pair_target(
        &mut self,
        ctx: &Ctx,
        t: &Target,
        choose: impl FnOnce(&Self) -> Option<(usize, usize)>,
    ) -> Option<(u32, u32)> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            let ids = self.take_stored_slot().unwrap_or_default();
            let &[a, b] = ids.as_slice() else { return None };
            if self.legal_now(ctx, t, a) && self.legal_now(ctx, t, b) {
                return Some((a, b));
            }
            self.note(|| "    (a target is gone or no longer legal)".into());
            return None;
        }
        let (a, b) = choose(self)?;
        let ids = (self.perms[a].id, self.perms[b].id);
        if self.ext.announcing {
            for id in [ids.0, ids.1] {
                self.perm_target(ctx, t, |g| g.idx(id));
            }
            return None;
        }
        Some(ids)
    }

    /// The creature Eagle's Rescue returns attached to: announced, the one chosen then if it
    /// is still ours with power 1 or less; otherwise our best such creature.
    fn aura_host(&mut self, ctx: &Ctx) -> Option<u32> {
        let me = ctx.ctrl;
        let small = &*super::compile::OWN_SMALL_CREATURE;
        self.perm_target(ctx, small, |g| {
            let cands = g.candidates(ctx, small, false);
            let best = cands.iter().copied().max_by_key(|&i| g.perms[i].p + g.perms[i].t);
            g.h_pick(me, &cands, "The Aura returns: enchant which creature?", best, false)
        })
        .map(|i| self.perms[i].id)
    }

    /// Exiles permanent `i` until the source leaves the battlefield (Cloak and Dagger).
    fn exile_held(&mut self, ctx: &Ctx, i: usize) {
        let x = self.perms[i].clone();
        self.leave(i, Zone::Exile, false);
        // (A commander too: its owner may leave it in exile to come back.)
        if let (Some(r), Some(s), Tok::None) = (x.own_card(), self.src_idx(ctx), x.tok) {
            self.perms[s].holding.push((x.owner, r));
        }
    }

    /// The card types two permanents share.
    fn shared_types(&self, a: usize, b: usize, nonland: bool) -> u16 {
        let all = T_CREATURE | T_ARTIFACT | T_ENCHANTMENT | T_PLANESWALKER | T_LAND;
        let kinds = |i: usize| {
            let x = &self.perms[i];
            if nonland && x.is(T_LAND) {
                return 0;
            }
            (x.types & all) | if x.is_creature() { T_CREATURE } else { 0 }
        };
        kinds(a) & kinds(b)
    }

    /// The pairs of permanents that share a type and could both be targets of `ctx`'s
    /// exchange: one of its controller's and one of an opponent's, or `any` two (then in
    /// both orders).
    pub(crate) fn exchange_pairs(&self, ctx: &Ctx, nonland: bool, any: bool) -> Vec<(usize, usize)> {
        let legal: Vec<usize> = (0..self.perms.len())
            .filter(|&i| self.legal_now(ctx, &super::compile::ANY_PERMANENT, self.perms[i].id))
            .collect();
        let mine = |i: usize| self.perms[i].ctrl as usize == ctx.ctrl;
        let mut out = Vec::new();
        for &m in &legal {
            for &o in &legal {
                if m != o && (any || mine(m) && !mine(o)) && self.shared_types(m, o, nonland) != 0 {
                    out.push((m, o));
                }
            }
        }
        out
    }

    /// The legal targets of "(another) target creature you own": the creatures `ctx.ctrl`
    /// owns, whoever controls them. (A bot leaves out one whose ward it can't pay.)
    pub(crate) fn owned_targets(&self, ctx: &Ctx) -> Vec<usize> {
        let t = if ctx.text.contains("another target") {
            &*super::compile::ANOTHER_CREATURE
        } else {
            &*super::compile::ANY_CREATURE
        };
        let before = self.ext.legal_check.replace(self.is_human(ctx.ctrl));
        let mut out = self.candidates(ctx, t, false);
        for i in self.candidates(ctx, t, true) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
        self.ext.legal_check.set(before);
        out.retain(|&i| self.perms[i].owner as usize == ctx.ctrl);
        out.sort_unstable();
        out
    }

    /// The other of "two target ..." to flicker when nothing gains more: a tapped land (it
    /// comes back untapped), else a noncreature.
    fn other_blink(&self, me: usize, src: Option<u32>, types: u16, done: &[u32]) -> Option<usize> {
        (0..self.perms.len())
            .filter(|&i| {
                let x = &self.perms[i];
                x.ctrl as usize == me
                    && x.tok == Tok::None
                    && x.commander == 0
                    && x.card.is_some()
                    && Some(x.id) != src
                    && !done.contains(&x.id)
                    && (x.is(types)
                        || types & T_CREATURE != 0 && x.is_creature())
                    && (types & T_LAND != 0 || !x.is(T_LAND))
            })
            .max_by_key(|&i| {
                let x = &self.perms[i];
                (x.tapped && x.is(T_LAND), !x.is_creature())
            })
    }

    /// The creature whose keywords Super-Adaptoid copies ("choose another target
    /// creature"): announced, the one chosen then if it is still a legal target (CR
    /// 608.2b); while announcing, chosen as the effect chooses and made a target (its ward
    /// paid if it is an opponent's); otherwise chosen now, as before.
    fn keyword_source(
        &mut self,
        ctx: &Ctx,
        choose: impl FnOnce(&mut Self) -> Option<usize>,
    ) -> Option<usize> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                let t = &*super::compile::ANOTHER_CREATURE;
                let now = ids
                    .first()
                    .copied()
                    .filter(|&id| self.legal_now(ctx, t, id))
                    .and_then(|id| self.idx(id));
                if now.is_none() && !ids.is_empty() {
                    self.note(|| "    (its target is gone or no longer legal)".into());
                }
                return now;
            }
        }
        let pick = choose(self);
        if self.ext.announcing {
            if let Some(i) = pick {
                let me = ctx.ctrl;
                if self.perms[i].ctrl as usize == me || self.ward_target(me, i) {
                    let id = self.perms[i].id;
                    if self.log.is_some() {
                        let line = format!(
                            "    {} copies the keywords of target {}",
                            self.source_label(ctx),
                            self.perm_desc(&self.perms[i])
                        );
                        self.note(|| line);
                    }
                    self.actor = me as u8;
                    self.emit_targeted(id);
                    self.ext.announce_out.push(id);
                }
            }
            return None;
        }
        pick
    }

    /// The creature of ours a bite's damage comes from ("target creature you control deals
    /// damage equal to its power ..."): announced, the one chosen then if it is still ours
    /// (CR 608.2b); while announcing, the bot's best fighter, made a target; otherwise
    /// chosen now.
    fn bite_fighter(&mut self, ctx: &Ctx) -> Option<usize> {
        let me = ctx.ctrl;
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                let walker = super::compile::walker_bites(ctx.text);
                let now = ids.first().and_then(|&id| self.idx(id)).filter(|&i| {
                    let x = &self.perms[i];
                    x.ctrl as usize == me && if walker { x.is(T_PLANESWALKER) } else { x.is_creature() }
                });
                let now = now
                    .filter(|&i| self.legal_now(ctx, super::compile::biter(ctx.text), self.perms[i].id));
                if now.is_none() && !ids.is_empty() {
                    self.note(|| "    (its creature is gone or no longer legal)".into());
                }
                return now;
            }
        }
        let (mine, best, ask) = self.biters(ctx, ctx.text);
        let pick = self.h_pick(me, &mine, ask, best, false);
        if self.ext.announcing {
            if let Some(i) = pick {
                let id = self.perms[i].id;
                if self.log.is_some() {
                    let line = format!(
                        "    {} bite targets {}",
                        self.source_label(ctx),
                        self.perm_desc(&self.perms[i])
                    );
                    self.note(|| line);
                }
                self.actor = me as u8;
                self.emit_targeted(id);
            }
        }
        pick
    }

    /// The creatures of the ability's controller, without the permanent `not`, that it can
    /// target (not a Progenitus: protection from everything).
    fn own_targets(&self, ctx: &Ctx, not: Option<u32>) -> Vec<usize> {
        let mut mine = self.own_creatures(ctx.ctrl, not);
        mine.retain(|&i| self.legal_now(ctx, &super::compile::OWN_CREATURE, self.perms[i].id));
        mine
    }

    /// Who could deal a bite's damage (`compile::bites`), the best of them and the question:
    /// creatures, or planeswalkers where the text says so (Compel Brutality).
    fn biters(&self, ctx: &Ctx, text: &str) -> (Vec<usize>, Option<usize>, &'static str) {
        if super::compile::walker_bites(text) {
            let mine: Vec<usize> = (0..self.perms.len())
                .filter(|&i| self.perms[i].ctrl as usize == ctx.ctrl && self.perms[i].is(T_PLANESWALKER))
                .filter(|&i| self.legal_now(ctx, super::compile::biter(text), self.perms[i].id))
                .collect();
            let best = mine.iter().copied().max_by_key(|&i| self.perms[i].loyalty);
            return (mine, best, "Which of your planeswalkers deals the damage?");
        }
        let mine = self.own_targets(ctx, None);
        let best = ai::best_of(self, &mine);
        (mine, best, "Which of your creatures deals the damage?")
    }

    /// The owner of an announced single target has answered, or not: they aren't asked again
    /// for the rest of the ability, and its later parts that hold the same target ("~ deals 2
    /// damage to target opponent. That player reveals their hand", Stinging Vitriol) follow it
    /// to the new one.
    fn redirect_settled(&mut self, old: u32, new: u32) {
        if self.ext.target_total != 1 {
            return;
        }
        self.ext.target_total = REDIRECT_SETTLED;
        if let Some(a) = self.ext.stored_targets.as_mut() {
            for id in a.slots.iter_mut().flatten().filter(|id| **id == old) {
                *id = new;
            }
        }
    }

    /// The player a spell or ability aimed at player `o` hits after `o` has had the chance to
    /// change its target: `o`, or the new target.
    fn redirected_player(&mut self, ctx: &Ctx, o: usize) -> usize {
        // Bolt Bend in the targeted player's hand: a harmful spell or ability aimed at them
        // goes to another legal target - another opponent for "target opponent", else its
        // own controller (CR 115.7).
        if o != ctx.ctrl && self.opponents(ctx.ctrl).contains(&o) && self.ext.target_total <= 1 {
            let t = ctx.text;
            let harmful = harms_a_player(t);
            let alt = if t.contains("target opponent") {
                self.opponents(ctx.ctrl)
                    .into_iter()
                    .filter(|&q| q != o && self.players[q].alive && !self.player_hexproof(q))
                    .max_by_key(|&q| self.players[q].life)
            } else if t.contains("target player") || t.contains("any target") {
                Some(ctx.ctrl)
            } else {
                None
            };
            if let Some(alt) = alt.filter(|_| harmful) {
                let by = if self.is_human(o) { self.source_label(ctx) } else { String::new() };
                let moved = ai::redirect_player(self, o, ctx.ctrl, alt, &by);
                self.redirect_settled(player_subject(o), player_subject(if moved { alt } else { o }));
                if moved {
                    self.note(|| format!("  -> its target becomes P{}", alt));
                    self.actor = ctx.ctrl as u8;
                    self.emit(Ev::Targeted, alt, None);
                    return alt;
                }
            }
        }
        o
    }

    /// The player "target opponent loses 2 life" or "target player mills three cards"
    /// targets: announced, the one chosen then if still in the game (CR 608.2b); while
    /// announcing, chosen as the effect chooses, made a target, and kept (nothing happens
    /// yet); otherwise chosen now.
    pub(crate) fn player_target(
        &mut self,
        ctx: &Ctx,
        choose: impl FnOnce(&Self) -> Option<usize>,
    ) -> Option<usize> {
        if !self.ext.announcing && self.ext.stored_targets.is_some() {
            if let Some(ids) = self.take_stored_slot() {
                // Still legal (CR 608.2b): in the game, and not a player who gained
                // hexproof against this ability's controller ("you have hexproof").
                let now = ids
                    .first()
                    .and_then(|&id| subject_player(id))
                    .filter(|&o| self.players.get(o).is_some_and(|p| p.alive))
                    .filter(|&o| o == ctx.ctrl || !self.player_hexproof(o));
                if now.is_none() && !ids.is_empty() {
                    self.note(|| "    (its target is gone or no longer legal)".into());
                }
                return now.map(|o| self.redirected_player(ctx, o));
            }
        }
        let mut pick = choose(self);
        // (Announced: the player answers as it resolves, `redirected_player` above.)
        if !self.ext.announcing {
            pick = pick.map(|o| self.redirected_player(ctx, o));
        }
        if self.ext.announcing {
            if let Some(o) = pick {
                if self.log.is_some() {
                    let line = format!("    {} targets P{}", self.source_label(ctx), o);
                    self.note(|| line);
                }
                self.spell_target_chosen(None, Some(o));
                self.actor = ctx.ctrl as u8;
                self.emit(Ev::Targeted, o, None);
                self.ext.announce_out.push(player_subject(o));
            }
            return None;
        }
        pick
    }

    /// Is the announced target `id` still a legal target for `t` (CR 608.2b)? It is on the
    /// battlefield and is what the ability could target, to harm or not: the caster's
    /// reason for the choice, a ward it could not pay again, a cost reduction's "must
    /// target" and the bot's caution are not rules (`GameExtra::legal_check`).
    pub(crate) fn legal_now(&self, ctx: &Ctx, t: &Target, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        self.ext.legal_check.set(true);
        let legal = self.candidates(ctx, t, true).contains(&i)
            || self.candidates(ctx, t, false).contains(&i);
        self.ext.legal_check.set(false);
        legal
    }

    /// Step S3a: an announced target as the ability resolves (CR 608.2b). A target that
    /// left the battlefield or is no longer a legal one is dropped; then its owner may
    /// answer (redirect, protection), as in `choose_new`.
    fn stored_now(&mut self, ctx: &Ctx, t: &Target, harmful: bool, ids: Vec<u32>) -> Vec<u32> {
        // (One target per opponent: a "single target" only if one was chosen in all.)
        let n = if t.restr.has(restrict::PER_OPPONENT) || ctx.text.contains("up to that many target") {
            ids.len()
        } else {
            t.count.max(1) as usize
        };
        let mut out = Vec::new();
        for id in ids {
            if !self.legal_now(ctx, t, id) {
                self.note(|| "    (its target is gone or no longer legal)".into());
                continue;
            }
            let owner = self.perms[self.idx(id).unwrap()].ctrl as usize;
            if owner != ctx.ctrl {
                match self.owner_answers(ctx, t, harmful, n, id, owner) {
                    Answer::Stands => {}
                    Answer::Redirected(new_id) => {
                        out.push(new_id);
                        continue;
                    }
                    Answer::Gone => continue,
                }
            }
            out.push(id);
        }
        if let Some(i) = out.first().and_then(|&id| self.idx(id)) {
            self.last_ctrl = Some(self.perms[i].ctrl);
        }
        if !out.is_empty() {
            self.last_targets = out.clone();
        }
        out
    }

    /// What the owner of a targeted permanent does about it: send the spell elsewhere
    /// (Bolt Bend) or protect the target. (The new target of a redirected spell is
    /// announced here.)
    fn owner_answers(
        &mut self,
        ctx: &Ctx,
        t: &Target,
        harmful: bool,
        n: usize,
        id: u32,
        owner: usize,
    ) -> Answer {
        // "Change the target of target spell or ability with a single target" (Bolt
        // Bend): the owner sends it at something of the caster's (or another
        // opponent's) instead.
        // (One target in all, not one in this part of the ability.)
        if harmful && n == 1 && self.ext.target_total <= 1 {
            let mut alts = self.candidates(ctx, t, true);
            if t.whose == Whose::Any {
                alts.extend(self.candidates(ctx, t, false));
            }
            if t.restr.has(restrict::PER_OPPONENT) {
                // "... that player controls": the new target must be the same player's too,
                // so the owner can only move it to a permanent of its own it values less.
                let v = self.idx(id).map_or(0.0, |i| ai::perm_value(self, i));
                alts.retain(|&j| {
                    self.perms[j].ctrl as usize == owner
                        && self.perms[j].id != id
                        && ai::perm_value(self, j) < v
                });
            } else if self.is_human(owner) {
                // The player at the table may choose any legal target, their own too.
                alts = (0..self.perms.len())
                    .filter(|&j| self.legal_now(ctx, t, self.perms[j].id))
                    .collect();
            } else {
                alts.retain(|&j| self.perms[j].ctrl as usize != owner);
            }
            let by = if self.is_human(owner) { self.source_label(ctx) } else { String::new() };
            let moved = ai::redirect(self, owner, ctx.ctrl, id, &alts, &by);
            self.redirect_settled(id, moved.unwrap_or(id));
            if let Some(new_id) = moved {
                self.spell_target_chosen(Some(new_id), None);
                let Some(j) = self.idx(new_id) else {
                    return Answer::Gone;
                };
                let snap = self.perms[j].clone();
                self.actor = ctx.ctrl as u8;
                self.emit_about(Ev::Targeted, snap.ctrl as usize, &snap);
                self.last_ctrl = Some(snap.ctrl);
                if snap.ctrl as usize != ctx.ctrl && !self.pay_ward_of(ctx.ctrl, &snap, None) {
                    self.note(|| "    (the target's ward isn't paid: it's countered)".into());
                    self.ext.ward_countered = true;
                    self.ext.not_resolving = true;
                    return Answer::Gone;
                }
                return Answer::Redirected(new_id);
            }
        }
        if harmful && !ai::protect_was_offered(self, owner, id) && {
            let by = self.human.is_some().then(|| self.source_label(ctx));
            ai::protect_from(self, owner, id, by.as_deref().unwrap_or(""), ctx.text)
        } {
            // The owner answered with protection; check the target is still legal.
            match self.idx(id) {
                Some(j) if !self.perms[j].has(HEXPROOF | SHROUD) => {}
                _ => return Answer::Gone,
            }
        }
        Answer::Stands
    }

    fn choose_new(&mut self, ctx: &Ctx, t: &Target, harmful: bool) -> Vec<u32> {
        // Step S3a: this ability's targets were chosen as its spell was cast.
        if !t.mass && !self.ext.announcing {
            if let Some(a) = self.ext.stored_targets.as_mut() {
                if a.warded {
                    self.note(|| "    (the target's ward isn't paid: it's countered)".into());
                    self.ext.ward_countered = true;
                    self.ext.not_resolving = true;
                    return Vec::new();
                }
                if let Some(ids) = self.take_stored_slot() {
                    return self.stored_now(ctx, t, harmful, ids);
                }
            }
        }
        // "For each opponent, ... up to one target creature that player controls".
        if t.restr.has(restrict::PER_OPPONENT) && !t.mass {
            let one = Target {
                restr: restrict::Restr {
                    flags: t.restr.flags & !restrict::PER_OPPONENT,
                    ..t.restr
                },
                ..*t
            };
            let mut out = Vec::new();
            // `exp::WARD_WORTH`: the mana of the wards already chosen counts against the next.
            let committed = ai::exp_on(self, ctx.ctrl, ai::exp::WARD_WORTH)
                .then(|| self.ext.ward_extra.get());
            for o in self.opponents(ctx.ctrl) {
                let cands: Vec<usize> = self
                    .candidates(ctx, &one, harmful)
                    .into_iter()
                    .filter(|&i| self.perms[i].ctrl as usize == o)
                    .collect();
                let n = one.count.max(1) as usize;
                let mut more = self.other_legal_targets(ctx, &one, &cands);
                more.retain(|&i| self.perms[i].ctrl as usize == o);
                let picks = self.h_targets(ctx, &cands, &more, n, harmful);
                if self.auditing() {
                    let ids: Vec<u32> = picks.iter().map(|&i| self.perms[i].id).collect();
                    self.audit_targets(ctx.ctrl, &ids, harmful, &cands);
                }
                for i in picks {
                    let id = self.perms[i].id;
                    let ward = self.perms[i].ward as u32;
                    if !self.ward_target(ctx.ctrl, i) {
                        self.note(|| "    (the target's ward isn't paid: it's countered)".into());
                        self.ext.ward_countered = true;
                        self.ext.not_resolving = true;
                        if let Some(c) = committed {
                            self.ext.ward_extra.set(c);
                        }
                        return Vec::new();
                    }
                    // (Announced: its ward is paid later, as its trigger resolves.)
                    if committed.is_some() && self.ext.announcing {
                        self.ext.ward_extra.set(self.ext.ward_extra.get() + ward);
                    }
                    if self.idx(id).is_none() {
                        continue;
                    }
                    self.actor = ctx.ctrl as u8;
                    self.emit_targeted(id);
                    out.push(id);
                }
            }
            if let Some(c) = committed {
                self.ext.ward_extra.set(c);
            }
            self.last_ctrl = out
                .first()
                .and_then(|&id| self.idx(id))
                .map(|i| self.perms[i].ctrl);
            return out;
        }
        let over = Target {
            mass: true,
            whose: if harmful { Whose::Theirs } else { t.whose },
            ..*t
        };
        let t = if ctx.overload && !t.mass { &over } else { t };
        // "... target player controls": the player at the table says which player.
        // (Not when the player was announced: `Effect::Bounce` set it.)
        let asks = t.mass
            && harmful
            && t.restr.has(restrict::ONE_PLAYER)
            && self.is_human(ctx.ctrl)
            && self.ext.one_player_pick.is_none();
        if asks {
            self.ext.one_player_pick = self.h_choose_opponent(ctx.ctrl, 0, true).map(|o| o as u8);
        }
        let mut cands = self.candidates(ctx, t, harmful);
        self.ext.one_player_pick = None;
        if t.mass {
            return cands.iter().map(|&i| self.perms[i].id).collect();
        }
        let mut n = t.count.max(1) as usize;
        // Step S3a: a triggered ability's "target creature" (either side) that isn't "up
        // to" must be chosen when one is legal (CR 603.3d), so as its targets are announced
        // the other side's creatures count too when the preferred side has too few
        // (`Game::h_targets` then picks).
        let up_to = self.may_skip_target(ctx);
        if self.ext.forced_pick && t.whose == Whose::Any && !up_to && cands.len() < n {
            for i in self.candidates(ctx, t, !harmful) {
                if !cands.contains(&i) {
                    cands.push(i);
                }
            }
        }
        // "Choose up to that many target creatures" (Heroic Feast): the amount of the event.
        if ctx.text.contains("up to that many target") {
            if let Some(x) = ctx.x {
                n = x.max(0) as usize;
                if n == 0 {
                    return Vec::new();
                }
            }
        }
        // `ai::exp::SPOKEN_FOR`: not what an ability of ours on the stack already aims to
        // remove (when something else is left).
        let open: Vec<usize>;
        let cands = if self.ext.announcing
            && harmful
            && matches!(self.effect_kind, "destroy" | "exile" | "bounce")
            && !self.ext.ability_targets.is_empty()
            && ai::exp_on(self, ctx.ctrl, ai::exp::SPOKEN_FOR)
        {
            let spoken = |id: u32| {
                self.ext.ability_targets.iter().any(|(sid, a)| {
                    self.stack.iter().any(|x| x.id == *sid && x.ctrl as usize == ctx.ctrl)
                        && a.slots.iter().any(|s| s.contains(&id))
                })
            };
            open = cands.iter().copied().filter(|&i| !spoken(self.perms[i].id)).collect();
            if open.is_empty() { cands } else { open }
        } else {
            cands
        };
        let more = self.other_legal_targets(ctx, t, &cands);
        let picks = self.h_targets(ctx, &cands, &more, n, harmful);
        if let Some(&i) = picks.first() {
            self.last_ctrl = Some(self.perms[i].ctrl);
        }
        let ids: Vec<u32> = picks.iter().map(|&i| self.perms[i].id).collect();
        if self.auditing() {
            self.audit_targets(ctx.ctrl, &ids, harmful, &cands);
        }
        let mut out = Vec::new();
        for id in ids {
            let Some(i) = self.idx(id) else { continue };
            let owner = self.perms[i].ctrl as usize;
            if owner != ctx.ctrl {
                if !self.ward_target(ctx.ctrl, i) {
                    self.note(|| "    (the target's ward isn't paid: it's countered)".into());
                    self.ext.ward_countered = true;
                    self.ext.not_resolving = true;
                    return Vec::new();
                }
                // The owner's answers (on announcement they wait for the resolution:
                // `stored_now`).
                if !self.ext.announcing {
                    match self.owner_answers(ctx, t, harmful, n, id, owner) {
                        Answer::Stands => {}
                        Answer::Redirected(new_id) => {
                            out.push(new_id);
                            continue;
                        }
                        Answer::Gone => continue,
                    }
                }
            }
            self.spell_target_chosen(Some(id), None);
            let snap = self.perms[self.idx(id).unwrap_or(i).min(self.perms.len() - 1)].clone();
            if snap.id == id {
                self.actor = ctx.ctrl as u8;
                self.emit_about(Ev::Targeted, snap.ctrl as usize, &snap);
            }
            out.push(id);
        }
        if !t.mass && !out.is_empty() {
            self.last_targets = out.clone();
        }
        out
    }

    /// An optional ability ("you may destroy target artifact or enchantment") whose harmful
    /// target, announced as it went on the stack, is a permanent of its bot controller's
    /// own: the forced pick (CR 603.3d: a legal target if there is one) chose it, and the
    /// bot says no. (The player at the table answers the "may" themselves.)
    fn may_harms_own(&self, ctx: &Ctx, ab: &SimAbility) -> bool {
        let me = ctx.ctrl;
        if self.is_human(me) {
            return false;
        }
        let (Some(a), Some(slots)) = (self.ext.stored_targets.as_ref(), announce_slots(ab)) else {
            return false;
        };
        slots.iter().zip(a.slots.iter()).any(|(s, ids)| {
            s.harmful
                && ids.iter().any(|&id| self.idx(id).is_some_and(|i| self.perms[i].ctrl as usize == me))
        })
    }

    /// Resolves one pending trigger or spell ability.
    pub fn resolve_pending(&mut self, pend: Pending) {
        let cause = if pend.card.1 == NO_CARD {
            super::audit::Cause::Token(pend.ctrl)
        } else {
            super::audit::Cause::Card(pend.card, pend.ctrl)
        };
        let outer = std::mem::replace(&mut self.cause, cause);
        // One of the cast spell's own abilities: the targets it chooses are the spell's.
        let was_live = self.ext.cast_watch.as_mut().map(|w| {
            let live =
                pend.cast && pend.source.is_none() && pend.card == w.card && pend.back == w.back;
            std::mem::replace(&mut w.live, live)
        });
        // Step S3a: the cast spell's own ability takes the targets announced for it;
        // anything resolving inside it has none.
        // (Of a spell with several abilities, the one that targets: `announced_spell`.)
        let own_ability = self.pending_ability(&pend);
        let mine = pend.cast
            && pend.source.is_none()
            && own_ability.is_some_and(|a| {
                super::compile::targets_on_its_own(a)
                    && super::compile::spell_cond(
                        &a.cond,
                        super::compile::CastAs {
                            kicked: pend.kicked,
                            gift: pend.gift,
                            teamwork: pend.teamwork,
                            from_graveyard: pend.from_graveyard,
                        },
                    ) != Some(false)
            })
            && self
                .ext
                .spell_targets
                .as_ref()
                .is_some_and(|a| a.card == pend.card && a.back == pend.back);
        // (A triggered ability that announced its own: `run_pending` hands them over.)
        let own = self.ext.ability_stored.take();
        let stored = if mine { self.ext.spell_targets.take() } else { own };
        // How many different targets were announced in all.
        let total = stored.as_ref().map_or(0, |a| {
            let mut ids: Vec<u32> = a.slots.iter().flatten().copied().collect();
            ids.sort_unstable();
            ids.dedup();
            ids.len()
        });
        let outer_total = std::mem::replace(&mut self.ext.target_total, total);
        let outer_stored = std::mem::replace(&mut self.ext.stored_targets, stored);
        // A trigger that targeting sets off ("whenever you cast a spell that targets",
        // ward) can resolve while a spell is still being announced: it resolves for real.
        let outer_announcing = std::mem::replace(&mut self.ext.announcing, false);
        let outer_out = std::mem::take(&mut self.ext.announce_out);
        // (A Saga whose chapter ability is resolving isn't sacrificed meanwhile: `sba`.)
        let src = pend.source;
        if let Some(id) = src {
            self.ext.resolving.push(id);
        }
        // ("That player" of this trigger, from before its targets are checked (CR 608.2b)
        // until it is done; then the outer resolution's again.)
        let outer_that = std::mem::replace(&mut self.ext.that_player, pend.that_player);
        self.ext.resolving_depth += 1;
        self.ext.mbc.event = self.ext.mbc.event.wrapping_add(self.ext.later.on as u32);
        if total == 1 {
            if let Some(ab) = own_ability {
                if pend.reflexive {
                    if let Some(view) = super::compile::reflexive_view(ab) {
                        self.offer_redirect(&pend, view);
                    }
                } else {
                    self.offer_redirect(&pend, ab);
                }
            }
        }
        let steps = self.steps_after(&pend);
        let me = pend.ctrl as usize;
        let watched = self.jester_watches(me);
        if steps == 0 {
            self.resolve_pending_inner(pend);
        } else {
            self.resolve_steps(pend, steps);
        }
        if let Some(before) = watched {
            self.jester_saw(me, before);
        }
        self.ext.resolving_depth -= 1;
        self.ext.that_player = outer_that;
        if let Some(id) = src {
            if let Some(k) = self.ext.resolving.iter().rposition(|&x| x == id) {
                self.ext.resolving.remove(k);
            }
        }
        self.ext.stored_targets = outer_stored;
        self.ext.target_total = outer_total;
        self.ext.announcing = outer_announcing;
        self.ext.announce_out = outer_out;
        if let (Some(w), Some(live)) = (self.ext.cast_watch.as_mut(), was_live) {
            w.live = live;
        }
        self.cause = outer;
    }

    /// How many abilities right after `pend`'s are further steps of it (`Trig::Then`).
    fn steps_after(&self, pend: &Pending) -> u16 {
        if pend.ability >= EMBLEM_BASE || pend.reflexive {
            return 0;
        }
        (1..)
            .take_while(|&k| {
                let next = pend.ability + k;
                self.pending_step(pend, next).is_some_and(|a| a.trig == Trig::Then)
            })
            .count() as u16
    }

    /// Ability `k` of the object `pend` comes from.
    fn pending_step(&self, pend: &Pending, k: u16) -> Option<&'a SimAbility> {
        if pend.card.1 != NO_CARD && !pend.back && self.card(pend.card).back.is_none() {
            return self.card(pend.card).abilities.get(k as usize);
        }
        self.pending_ability(&Pending { ability: k, ..pend.clone() })
    }

    /// An ability read step by step resolves: each step in order, with its own condition
    /// as things are then, and the targets chosen for it as the ability went on the stack.
    fn resolve_steps(&mut self, pend: Pending, steps: u16) {
        let mut held = std::mem::take(&mut self.ext.step_now);
        // (With targets, none of which is legal any more, none of it happens: CR 608.2b.)
        if !held.is_empty() && self.ext.stored_targets.as_ref().is_none_or(|a| a.slots.iter().all(|s| s.is_empty())) {
            let any = held.iter().any(|(_, a)| a.slots.iter().any(|s| !s.is_empty()));
            let legal = held.iter().any(|(k, a)| {
                a.warded
                    || self.pending_step(&pend, *k).is_some_and(|ab| {
                        let ctx = self.announce_ctx(&pend, ab);
                        let slots = announce_slots(ab).unwrap_or_default();
                        a.slots.iter().zip(&slots).any(|(ids, s)| {
                            ids.iter().any(|&id| self.target_legal_now(&ctx, s.target, id))
                        })
                    })
            });
            if any && !legal || held.iter().any(|(_, a)| a.warded) {
                self.ext.not_resolving = true;
                self.note(|| "    (none of its targets is legal any more: it doesn't resolve)".into());
                return;
            }
        }
        for k in 0..=steps {
            if k > 0 {
                let at = held.iter().position(|e| e.0 == pend.ability + k);
                self.ext.stored_targets = at.map(|i| held.swap_remove(i).1);
            }
            self.resolve_pending_inner(Pending {
                ability: pend.ability + k,
                ..pend.clone()
            });
            if self.ext.not_resolving {
                break;
            }
        }
    }

    /// Resolves one ability; a token it makes to "sacrifice it at the beginning of the next
    /// end step" (D-7 Battle Cruiser) or to exile then is marked for that.
    fn resolve_pending_inner(&mut self, pend: Pending) {
        let outer = self.ext.end_step_mark.take();
        self.resolve_pending_body(pend);
        if let Some((from, exiled)) = std::mem::replace(&mut self.ext.end_step_mark, outer) {
            let made = self.perms.iter().filter(|x| x.id >= from && x.is_token()).map(|x| x.id).collect::<Vec<_>>();
            for id in made {
                if exiled {
                    self.ext.exile_at_end.push(id);
                } else if let Some(i) = self.idx(id) {
                    self.perms[i].sac_at_end = true;
                }
            }
        }
    }

    fn resolve_pending_body(&mut self, pend: Pending) {
        let me = pend.ctrl as usize;
        if !self.players.get(me).is_some_and(|p| p.alive) {
            return;
        }
        let Some(abilities) = self.pending_abilities(&pend) else { return };
        let Some(ab) = abilities.get(if pend.ability >= EMBLEM_BASE {
            0
        } else {
            pend.ability as usize
        }) else {
            return;
        };
        let src_idx = pend.source.and_then(|id| self.idx(id));
        // "Put a +1/+1 counter on him. When you do, he deals damage ..." (Red Hulk): no counter
        // can go on a creature that has left the battlefield, so nothing happens.
        if src_idx.is_none()
            && pend.source.is_some()
            && has!(ab.text, ". when you do,")
            && [
                "counter on him",
                "counter on her",
                "counter on ~",
                "counter on it",
            ]
            .iter()
            .any(|w| {
                ab.text
                    .split(". when you do,")
                    .next()
                    .unwrap_or("")
                    .contains(w)
            })
        {
            return;
        }
        // The creature the event was about, as it is or as it last was (if it died).
        let subject = pend.subject.and_then(|id| {
            self.idx(id)
                .map(|i| self.perms[i].clone())
                .or_else(|| self.dead.iter().rev().find(|x| x.id == id).cloned())
        });
        let source = src_idx
            .map(|i| self.perms[i].clone())
            .or_else(|| pend.snapshot.clone());
        // "If this is the second time this ability has resolved this turn": count it.
        let nth = if has!(ab.text, "time this ability has resolved this turn") {
            let key = (
                pend.source.unwrap_or(u32::MAX),
                pend.ability,
                self.ext.turn_no,
            );
            let r = &mut self.ext.resolutions;
            r.retain(|e| e.2 == key.2);
            match r.iter_mut().find(|e| (e.0, e.1, e.2) == key) {
                Some(e) => {
                    e.3 = e.3.saturating_add(1);
                    e.3
                }
                None => {
                    r.push((key.0, key.1, key.2, 1));
                    1
                }
            }
        } else {
            0
        };
        // Who a cast trigger's "that player" is (the spell's stand-in carries its caster).
        let about = pend.that_player.map(usize::from).or_else(|| {
            let id = pend.subject?;
            if id == u32::MAX {
                self.ext.cast_probe.as_ref().map(|x| x.ctrl as usize)
            } else if let Some(o) = subject_player(id) {
                Some(o)
            } else {
                subject.as_ref().map(|x| x.ctrl as usize)
            }
        });
        let eval = |c: &Cond| match c {
            Cond::NthResolution(n) => nth == *n,
            Cond::HadOtherCounters => source.as_ref().is_some_and(|s| s.other_counters > 0),
            Cond::Teamwork => pend.teamwork,
            Cond::Gift => pend.gift,
            Cond::CastFromGraveyard => pend.from_graveyard,
            Cond::Kicked => pend.kicked,
            Cond::XAtLeast(n) => pend.x.unwrap_or(0) >= *n,
            Cond::SubjectBigger => match (&subject, &source) {
                (Some(s), Some(it)) => s.p > it.p || s.t > it.t,
                _ => false,
            },
            // (As it last was: Sphinx of False Conclusions has left when its trigger resolves.)
            Cond::NotToken => source.as_ref().is_none_or(|s| !s.is_token()),
            Cond::SubjectWasAttacking => subject.as_ref().is_some_and(|s| s.attacking),
            Cond::SubjectHurtBySource => subject
                .as_ref()
                .is_some_and(|s| pend.source.is_some_and(|id| s.hurt_by == id)),
            c => self.cond_holds(c, me, src_idx),
        };
        let holds = match &ab.cond {
            Cond::Not(inner) => !eval(inner),
            c => eval(c),
        };
        // "Whenever ~ attacks while you control a creature with power 4 or greater"
        // (Wilderland Scrounger): checked as it attacks (combat), not again here.
        let holds = holds || matches!(ab.trig, Trig::Attacks) && has!(ab.text, " attacks while ")
            || has!(ab.text, "whenever you attack while ");
        // (The condition was the first part's: a reflexive trigger has none of its own.)
        let holds = holds || pend.reflexive;
        // "{3}{U}{U}: Until end of turn, whenever ~ deals combat damage to a player, draw two
        // cards" (Lyra, Tolarian Archangel): activating sets up a trigger for the rest of
        // the turn (`Game::damage_step` fires it); nothing happens now.
        if matches!(ab.trig, Trig::Activated { .. })
            && has!(
                ab.text,
                ": until end of turn, whenever ~ deals combat damage to a player, "
            )
            && !self.ext.eot_hit_firing
        {
            if let Some(id) = pend.source {
                self.ext.eot_hit_triggers.push((id, pend.ability));
            }
            return;
        }
        if !holds {
            return;
        }
        let card = (pend.card.1 != NO_CARD).then(|| self.card(pend.card));
        let mut ctx = Ctx {
            ctrl: me,
            src: pend.source,
            snap: pend.snapshot.clone(),
            card,
            card_ref: (pend.card.1 != NO_CARD).then_some(pend.card),
            subject: pend.subject,
            text: &ab.text,
            until_eot: ab.until_eot,
            overload: pend.overloaded,
            card_restr: ab.card_restr,
            x: pend.x,
            paid: None,
            teamwork: pend.teamwork,
            about,
        };
        if has!(ab.text, "sacrifice it at the beginning of the next end step") {
            self.ext.end_step_mark = Some((self.next_id, false));
        } else if has!(ab.text, "exile those tokens at the beginning of the next end step") {
            self.ext.end_step_mark = Some((self.next_id, true));
        }
        // Step S3a, CR 608.2b: a spell with targets, none of which is legal any more,
        // doesn't resolve: none of its effects happen, targeted or not.
        // (The reflexive part of a paid ability announced what follows "when you do".)
        let view = pend.reflexive.then(|| super::compile::reflexive_view(ab)).flatten();
        if let Some(a) = self.ext.stored_targets.as_ref().filter(|a| !a.warded) {
            if let Some(modes) = &a.modes {
                // (Each target as its own mode words it. A mode whose target isn't held -
                // "target player creates ...", its caster - is legal still.)
                let mut ids = a.slots.iter();
                let mut any = false;
                let mut legal = false;
                for &(m, n) in modes {
                    let Some(v) = ab.mode_views.get(m) else { continue };
                    let slots = mode_slots(v).unwrap_or_default();
                    legal |= n == 0 && v.text.contains("target");
                    let vctx = Ctx { text: &v.text, until_eot: v.until_eot, card_restr: v.card_restr, ..ctx.clone() };
                    for (ids, s) in ids.by_ref().take(n).zip(&slots) {
                        for &id in ids {
                            any = true;
                            legal |= self.target_legal_now(&vctx, s.target, id);
                        }
                    }
                }
                if any && !legal {
                    self.ext.stored_targets = None;
                    self.ext.not_resolving = true;
                    self.note(|| "    (none of its targets is legal any more: it doesn't resolve)".into());
                    return;
                }
            } else if let Some(slots) = announce_slots(view.unwrap_or(ab)) {
                let mut any = false;
                let mut legal = false;
                for (ids, t) in a.slots.iter().zip(slots.iter().map(|s| s.target)) {
                    for &id in ids {
                        any = true;
                        legal |= self.target_legal_now(&ctx, t, id);
                    }
                }
                if any && !legal {
                    self.ext.stored_targets = None;
                    self.ext.not_resolving = true;
                    self.note(|| {
                        "    (none of its targets is legal any more: it doesn't resolve)".into()
                    });
                    return;
                }
            }
        }
        // "Any opponent may sacrifice a creature. If a player does, tap ~ and ..."
        // (Desecration Demon): an opponent feeds it a spare creature to tap it down; if
        // nobody has one to spare, nothing happens and it attacks.
        if has!(ab.text, "any opponent may sacrifice") {
            let payer = self
                .opponents(me)
                .into_iter()
                .find_map(|o| self.h_fodder(o, T_CREATURE, u32::MAX));
            let Some(i) = payer else { return };
            self.sacrifice(i);
            if has!(ab.text, "tap ~") {
                if let Some(s) = pend.source.and_then(|id| self.idx(id)) {
                    self.perms[s].tapped = true;
                }
            }
        }
        // A cost paid as it resolves ("you may sacrifice another creature. If you do, ..."):
        // the effects after it need the payment; the AI decides whether it's worth it.
        let mut paid_ok = true;
        // Paid, and what follows "when you do" is a reflexive trigger of its own (CR
        // 603.12): it goes on the stack and does that part (`Pending::reflexive`).
        let mut reflexive_queued = false;
        // "Put a +1/+1 counter on him. When you do, ..." (no cost): the reflexive trigger is
        // made by doing the effects before it (CR 603.12).
        let reflexive_at = if ab.pay.is_none() {
            ab.split()
        } else {
            None
        };
        // (Only if that action happened, CR 603.12: a counter put, a token made - Red Hulk
        // gone before his counter, no trigger. Where it goes among the triggers its effects
        // set off: first, as when they trigger together.)
        let reflexive_watch = (reflexive_at.is_some() && !pend.reflexive).then(|| {
            let counters: i64 = self.perms.iter().map(|x| x.counters as i64).sum();
            (self.pending.len(), self.next_id, counters)
        });
        // The optional part was declined: only this many (mandatory) effects happen.
        let mut mandatory_only: Option<usize> = None;
        if let Some(pc) = ab.pay.as_ref().filter(|_| !pend.reflexive) {
            let s = pend.source.and_then(|id| self.idx(id));
            let allowed = match (&pc.cond, s) {
                // "Put a quest counter on ~. If it has six or more quest counters on it,
                // sacrifice it" (Last Light of Durin's Day): counting the one this
                // resolution is about to put on it.
                (Some(Cond::OtherCountersAtLeast(n)), Some(si))
                    if pc.first > 0
                        && matches!(ab.effects.first(), Some(Effect::OtherCounters(_))) =>
                {
                    self.perms[si].other_counters + 1 >= *n
                }
                // "Create a Treasure token. Then if you control four or more Treasures, sacrifice
                // ~" (The Misty Mountains Cold): with the ones it is about to create.
                (Some(Cond::Treasures(n)), _)
                    if pc.first > 0
                        && matches!(ab.effects.first(), Some(Effect::ItemTokens { kind, .. }) if kind == "treasure") =>
                {
                    let made = self.tokens_made(me, 1, false).max(0) as usize;
                    let have = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.is_treasure())
                        .count();
                    have + made >= *n as usize
                }
                (c, _) => c.as_ref().is_none_or(|c| self.cond_holds(c, me, s)),
            };
            let want = allowed && (!pc.optional || self.h_pay_ok(&ctx, ab, pc));
            // "You may pay {X}. When you do, put X +1/+1 counters on ~": the X it can spare.
            if let (true, ResCost::Mana(m)) = (want, &pc.cost) {
                if m.x {
                    let x = self.mana_available(me).saturating_sub(m.total()).min(6) as i32;
                    ctx.x = Some(x);
                }
            }
            // "You may pay any amount of life. If you do, draw that many cards"
            // (Necrodominance): the amount is the X of "that many" (CR 107.1c - a player
            // can pay only life they have).
            if let (true, ResCost::LifeAny) = (want, &pc.cost) {
                ctx.x = Some(self.h_life_amount(me));
            }
            let cost = match (&pc.cost, ctx.x) {
                (ResCost::Mana(m), Some(x)) if m.x => ResCost::Mana(m.plus_generic(x as u32)),
                (ResCost::LifeAny, Some(x)) => ResCost::Life(x.clamp(0, 255) as u8),
                (c, _) => c.clone(),
            };
            paid_ok = want
                && ctx.x != Some(0)
                && match self.pay_res_cost(&ctx, &cost) {
                    Some(snap) => {
                        ctx.paid = snap;
                        true
                    }
                    None => false,
                };
            if paid_ok && super::compile::reflexive_view(ab).is_some() {
                self.note(|| "    (when it does: a reflexive trigger)".into());
                // ("That creature's power": the one just sacrificed, as it last was - Bolg.)
                let power = ctx.paid.as_ref().filter(|_| super::compile::hits_with_sacrificed_power(&ab.text));
                self.pending.push(Pending {
                    x: power.map(|s| s.p.max(0) as i32).or(ctx.x),
                    reflexive: true,
                    cast: false,
                    ..pend.clone()
                });
                reflexive_queued = true;
            }
        } else if pend.reflexive {
            // (Paid as the ability it comes from resolved.)
        } else if ab.optional && (self.may_harms_own(&ctx, ab) || !self.h_may(&ctx, ab)) {
            // ("You may discard your hand. ... X is the number of cards discarded this way":
            // none.)
            if has!(ab.text, "discard your hand") {
                self.last_discarded = 0;
            }
            // "Draw a card, then you may put a land card ..." (H.E.R.B.I.E. Scout Unit):
            // only what follows "then you may" is optional - the card is drawn.
            let Some(n) = super::compile::optional_last_effect(ab) else {
                return;
            };
            mandatory_only = Some(n);
        }
        // "When you cast this spell, copy it X times. You may choose new targets for the
        // copies" (Photon Blast Barrage): X copies, each resolving on its own (state-based
        // actions in between, so a copy doesn't hit a creature an earlier one killed). (The
        // parser's stand-in effects - the spell's effects twice - are only for its value.)
        if matches!(ab.trig, Trig::Spell) && has!(ab.text, "copy it x times") {
            let times = ctx.x.or(self.cur_x).unwrap_or(0).clamp(0, 20);
            if let Some(spell) = self.casting {
                self.note(|| format!("P{} copies the spell {} times (X = {})", me, times, times));
                // Where the instances go: several on a creature one doesn't kill.
                // (The player at the table aims each instance themselves.)
                self.ext.barrage = ctx
                    .card
                    .filter(|_| !self.is_human(me))
                    .map(|c| ai::barrage_plan(self, me, c, times as u32 + 1).0)
                    .unwrap_or_default();
                for _ in 0..times {
                    self.copy_spell(me, spell);
                }
            }
            return;
        }
        // (What the resolution before this one targeted: "also put a +1/+1 counter on each
        // other creature you control" - Moment of Glory - is about the first part's target.)
        // ("That creature's controller" - Repulsor Blast's teamwork: what it dealt damage to.)
        self.ext.prev_targets = std::mem::take(&mut self.last_targets);
        if self.ext.prev_targets.is_empty() {
            let hits = self.ext.dmg_hits.iter().filter_map(|h| match h {
                ai::Hit::Perm(id) => Some(*id),
                _ => None,
            });
            self.ext.prev_targets = hits.collect();
        }
        self.last_ctrl = None;
        self.targeted = false;
        self.ext.dmg_hits.clear();
        self.ext.not_targets.clear();
        self.ext.resolving_kicked = pend.kicked;
        // (effect, the text and card restriction it resolves with): a mode reads its own.
        let mut chosen_modes: Option<String> = None;
        let picks: Vec<(usize, &str, crate::restrict::Restr)> = if ab.modal {
            let groups = ab.mode_groups();
            // (Chosen as it went on the stack, CR 601.2b, 603.3c: `Game::announce_modes`.)
            let announced: Option<Vec<usize>> = self
                .ext
                .stored_targets
                .as_ref()
                .and_then(|a| a.modes.as_ref())
                .map(|v| v.iter().map(|e| e.0).collect());
            let was_announced = announced.is_some();
            let mut modes = announced.unwrap_or_else(|| self.pick_modes(&ctx, ab));
            // "You may pay {1} up to three times. When you do, choose up to that many"
            // (Hawkeye's Trick Arrows): {1} per mode, the ones worth it; none unpaid.
            if let Some((n, most)) = ai::paid_modes(ab) {
                {
                    let mut ranked: Vec<(f32, usize)> = groups
                        .iter()
                        .enumerate()
                        .map(|(m, r)| {
                            let (t, cr) = ab.mode_text(m);
                            let v: f32 = ab.effects[r.clone()]
                                .iter()
                                .map(|e| ai::effect_now(self, me, e, t, ctx.src, cr))
                                .sum();
                            (v, m)
                        })
                        .filter(|(v, _)| *v >= 0.5 * n as f32)
                        .collect();
                    ranked.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
                    modes.clear();
                    // Only what beats the spells that mana would cast later this turn.
                    let vals: Vec<f32> = ranked.iter().take(most).map(|r| r.0).collect();
                    let most = ai::modes_worth_paying(self, me, &vals, n);
                    for (_, m) in ranked.into_iter().take(most) {
                        if !self.pay(me, &Mana::generic(n)) {
                            break;
                        }
                        modes.push(m);
                    }
                    modes.sort_unstable();
                }
            }
            if self.log.is_some() {
                chosen_modes = Some(mode_names(ab, &modes));
            }
            if !was_announced {
                self.mark_modes(&ctx, ab, &modes);
                self.face_dilemma(me, &modes);
            }
            // A mode with a cost of its own happens only if it's paid.
            let modes: Vec<usize> = modes
                .into_iter()
                .filter(|&m| {
                    let t = ab.mode_text(m).0;
                    self.mode_condition_holds(me, t) && self.pay_mode_cost(me, t)
                })
                .collect();
            modes
                .into_iter()
                .flat_map(|m| {
                    let (t, r) = ab.mode_text(m);
                    groups[m].clone().map(move |k| (k, t, r))
                })
                .collect()
        } else {
            (0..ab.effects.len())
                .filter(|&k| mandatory_only.is_none_or(|n| k < n))
                .filter(|&k| match (&ab.pay, reflexive_at) {
                    // (No cost: the effects before "when you do" here, the rest in the
                    // reflexive trigger.)
                    (None, Some(first)) if pend.reflexive => k >= first,
                    (None, Some(first)) => k < first,
                    (pay, _) => match pay {
                    Some(pc) if pend.reflexive => k >= pc.first as usize,
                    Some(pc) if reflexive_queued => k < pc.skip_from as usize,
                    Some(pc) => k < pc.skip_from as usize || paid_ok && k >= pc.first as usize,
                    None => true,
                    },
                })
                .map(|k| (k, ab.text.as_str(), ab.card_restr))
                .collect()
        };
        self.note(|| {
            format!(
                "P{} resolves {}: {}{}",
                me,
                card.map(|c| c.name.as_str()).unwrap_or("token"),
                ab.text,
                chosen_modes
                    .map(|m| format!(" => chosen: {}", m))
                    .unwrap_or_default()
            )
        });
        self.reborn = None;
        self.last_countered.clear();
        self.ext.return_modes_used = 0;
        // "Reveal the top card of your library. If it's an artifact card, draw a card."
        self.focus_card = ab
            .gate
            .as_ref()
            .filter(|g| g.top)
            .and_then(|_| self.players[me].library.last().map(|&c| (me as u8, c)));
        self.ext.ward_countered = false;
        // A ward trigger countered it (CR 702.21a): none of it happens, not even the parts
        // before its first target.
        if self.ext.stored_targets.as_ref().is_some_and(|a| a.warded) {
            self.ext.not_resolving = true;
            self.note(|| "    (the target's ward wasn't paid: it's countered)".into());
            return;
        }
        // "Target opponent ..." in a spell being cast: it targets an opponent (Danitha,
        // Spear of Agony).
        if has!(ab.text, "target opponent") && self.ext.cast_watch.as_ref().is_some_and(|w| w.live)
        {
            if let Some(&o) = self.opponents(me).first() {
                self.spell_target_chosen(None, Some(o));
            }
        }
        // An ability (not a spell) that targets a player: "whenever a player or permanent
        // becomes the target of an ability you control" (Loki, God of Mischief).
        if (has!(ab.text, "target opponent") || has!(ab.text, "target player"))
            && !self.ext.cast_watch.as_ref().is_some_and(|w| w.live)
            && self.ext.stored_targets.is_none()
        {
            if let Some(&o) = self.opponents(me).first() {
                self.actor = me as u8;
                self.emit(Ev::Targeted, o, None);
            }
        }
        // Each mode takes the targets announced for it, and nothing else does.
        let mut of_mode: Vec<(usize, Option<Announced>)> = Vec::new();
        if let Some(modes) = self.ext.stored_targets.as_ref().and_then(|a| a.modes.clone()) {
            let mut a = self.ext.stored_targets.take().unwrap();
            let groups = ab.mode_groups();
            for (m, n) in modes {
                let slots: std::collections::VecDeque<Vec<u32>> = a.slots.drain(..n.min(a.slots.len())).collect();
                let own = (!slots.is_empty()).then(|| Announced {
                    slots,
                    modes: None,
                    ..a.clone()
                });
                of_mode.push((groups[m].start, own));
            }
        }
        for (k, text, card_restr) in picks {
            if !self.players[me].alive {
                return;
            }
            // (The player at the table is asked about it now, with the rest done.)
            if self.is_human(me)
                && super::compile::optional_last_effect(ab) == Some(k)
                && !self.h_may_finish(&ctx, ab)
            {
                break;
            }
            if let Some(e) = of_mode.iter_mut().find(|e| e.0 == k) {
                self.ext.stored_targets = e.1.take();
            }
            // A target's ward wasn't paid: the whole spell or ability is countered (CR
            // 702.21a).
            if std::mem::take(&mut self.ext.ward_countered) {
                return;
            }
            // "You gain 1 life if this is the first time this ability has resolved this
            // turn. If it's the second time, draw a card. ...": only that time's part.
            if nth > 0 && ordinal_of_effect(&ab.text, k).is_some_and(|o| o != nth) {
                continue;
            }
            if let Some(gt) = &ab.gate {
                let ok = match &gt.cond {
                    Some(c) => {
                        let s = pend.source.and_then(|id| self.idx(id));
                        self.cond_holds(c, me, s)
                    }
                    None => self.focus_is(gt),
                };
                if (gt.from as usize..gt.to as usize).contains(&k) && !ok {
                    continue;
                }
            }
            let inner = Ctx {
                text,
                card_restr,
                ..ctx.clone()
            };
            self.apply(&inner, &ab.effects[k]);
            // "Whenever a player casts a spell that targets ~, he gets +2/+2 until end of turn.
            // You may choose new targets for that spell" (Speedball).
            if matches!(ab.effects[k], Effect::Pump { .. })
                && ab.text.contains("you may choose new targets for that spell")
            {
                if let Some(id) = pend.source {
                    self.new_targets_for_spell(me, id);
                }
            }
            // "Put a +1/+1 counter on it. Then if it has three or more +1/+1 counters on it,
            // sacrifice ~" (Ordeal of Nylea): the creature the Aura is on.
            if matches!(ab.effects[k], Effect::PlusCounters { .. })
                && text.contains("then if it has three or more +1/+1 counters on it, sacrifice ~")
            {
                let aura = pend.source.and_then(|id| self.idx(id));
                let full = aura
                    .and_then(|i| self.perms[i].attached)
                    .and_then(|id| self.idx(id))
                    .is_some_and(|i| self.perms[i].counters >= 3);
                if let (Some(i), true) = (aura, full) {
                    self.sacrifice(i);
                }
            }
            // "Return up to one other target permanent you control to its owner's hand. If
            // you do, put a +1/+1 counter on ~" (Mirkwood Nurturer): nothing returned,
            // nothing more.
            if matches!(ab.effects[k], Effect::Bounce(_))
                && self.ext.last_bounced == 0
                && has!(ab.text, "to its owner's hand. if you do,")
            {
                break;
            }
            // "Exile up to two target cards from a single graveyard. If at least one
            // creature card was exiled this way, ..." (Soul-Shackled Zombie).
            if matches!(&ab.effects[k], Effect::Rule(l) if l == "exiles a graveyard card")
                && self.ext.exiled_creatures == 0
                && (has!(ab.text, "if at least one creature card was exiled this way")
                    // "Exile target card from a graveyard. If it was a creature card, ..."
                    // (Scavenging Ooze): nothing more for any other card.
                    || has!(ab.text, "from a graveyard. if it was a creature card"))
            {
                break;
            }
            // Back from the graveyard by its own ability: the rest is about the new permanent.
            if let Some(id) = self.reborn.take() {
                ctx.src = Some(id);
                ctx.snap = None;
            }
        }
        if let (Some((at, id0, c0)), Some(first)) = (reflexive_watch, reflexive_at) {
            let counters: i64 = self.perms.iter().map(|x| x.counters as i64).sum();
            let did = ab.effects[..first].iter().all(|e| match e {
                Effect::PlusCounters { .. } => counters > c0,
                Effect::Tokens { .. } | Effect::ItemTokens { .. } => self.next_id > id0,
                _ => true,
            });
            // "When one or more Equipment become attached to that creature this way" (Thorin):
            // about that creature. "When you discard one or more nonland cards this way"
            // (Seasoned Cryomancer): how many.
            let (did, x, about) = if ab.text.contains(super::compile::WHEN_EQUIPPED) {
                (self.ext.attached_this_way > 0, pend.x, self.last_targets.first().copied())
            } else if ab.text.contains(super::compile::WHEN_DISCARDED) {
                let n = self.ext.nonland_discarded;
                (n > 0, Some(n), pend.subject)
            } else {
                (did, pend.x, pend.subject)
            };
            if did {
                self.note(|| "    (when it does: a reflexive trigger)".into());
                let at = at.min(self.pending.len());
                self.pending.insert(
                    at,
                    Pending {
                        reflexive: true,
                        x,
                        subject: about,
                        // (A trigger, not the spell it came from.)
                        cast: false,
                        ..pend.clone()
                    },
                );
            }
        }
        // "IV — Whenever you attack this turn, target creature you control gets +1/+1 until
        // end of turn for each Plains you control" (Roads Go Ever, Ever On): a delayed
        // trigger for this turn's attacks (`Game::combat`).
        if matches!(ab.trig, Trig::Chapter(_))
            && ab.text.contains(
                "whenever you attack this turn, target creature you control gets +1/+1 until end of turn for each plains you control",
            )
        {
            self.ext.attack_plains_pumps.push(me as u8);
        }
        // "Prevent all damage that would be dealt by up to one target creature for as long as
        // ~ remains on the battlefield" (Old Fat Spider Can't See Me, chapter II - the reader
        // has no effect for it): an opponent's best creature deals no damage meanwhile.
        if ab.effects.is_empty()
            && has!(
                ab.text,
                "prevent all damage that would be dealt by up to one target creature"
            )
        {
            let while_on = has!(ab.text, "for as long as ~ remains on the battlefield");
            let src = pend.source.filter(|&s| self.idx(s).is_some());
            if !while_on || src.is_some() {
                let t = Target {
                    kind: Kind::Creature,
                    whose: Whose::Any,
                    mass: false,
                    other: false,
                    restricted: false,
                    restr: Default::default(),
                    count: 1,
                };
                for id in self.choose(&ctx, &t, true) {
                    let Some(i) = self.idx(id) else { continue };
                    if let (true, Some(src)) = (while_on, src) {
                        let while_ts = self.stamp();
                        self.ext.while_on.push(WhileOn {
                            ts: while_ts,
                            src,
                            target: id,
                            what: WhileWhat::Kw(NO_DAMAGE_BY & !self.perms[i].kw),
                        });
                        self.perms[i].kw |= NO_DAMAGE_BY;
                    } else {
                        self.perms[i].temp_kw |= NO_DAMAGE_BY;
                    }
                }
                self.recalc();
            }
        }
        // Echo copies the last ability of a creature of ours.
        if !matches!(ab.trig, Trig::Spell)
            && !ab.effects.contains(&Effect::Copy)
            && pend
                .snapshot
                .as_ref()
                .or(pend
                    .source
                    .and_then(|id| self.idx(id))
                    .map(|i| &self.perms[i]))
                .is_some_and(|x| x.is_creature())
        {
            self.players[me].last_ability = Some(pend.clone());
        }
        // ("Copy target activated or triggered ability you control from an artifact source":
        // Scientist Supreme of A.I.M.)
        if !matches!(ab.trig, Trig::Spell)
            && !ab.effects.contains(&Effect::Copy)
            && pend
                .snapshot
                .as_ref()
                .or(pend
                    .source
                    .and_then(|id| self.idx(id))
                    .map(|i| &self.perms[i]))
                .is_some_and(|x| x.is(T_ARTIFACT))
        {
            self.players[me].last_artifact_ability = Some(pend.clone());
        }
        // "If ~ is a Scout, it becomes a Human Faerie Detective" (Kellan): its new types
        // (and size) count for the next "if ~ is a Detective".
        // "~ becomes a Werewolf" (Mild-Mannered Librarian) replaces its types too.
        let new_type = has!(ab.text, "~ becomes a ")
            .then(|| ab.text.split("~ becomes a ").nth(1))
            .flatten()
            .filter(|r| r.split('.').next().is_some_and(|w| !w.contains(' ')));
        if has!(ab.text, "if ~ is a ") || new_type.is_some() {
            if let (Some(rest), Some(i)) = (
                new_type.or_else(|| ab.text.split("it becomes a ").nth(1)),
                pend.source.and_then(|id| self.idx(id)),
            ) {
                let words: Vec<&str> = rest
                    .split([' ', '.'])
                    .take_while(|w| !w.is_empty() && *w != "and")
                    .collect();
                let x = &mut self.perms[i];
                for w in &words {
                    if let Some((p, t)) = w.split_once('/') {
                        if let (Ok(p), Ok(t)) = (p.parse(), t.parse()) {
                            x.base_p = p;
                            x.base_t = t;
                        }
                    }
                }
                // (Markers of abilities gained with an earlier type stay; a new type that
                // comes with an ability leaves its own - see `compile`'s granted triggers.)
                let mut kept: Vec<String> = x
                    .subtypes
                    .iter()
                    .filter(|s| s.starts_with("gained:"))
                    .cloned()
                    .collect();
                x.subtypes = words
                    .iter()
                    .filter(|w| !w.contains('/'))
                    .map(|w| w.to_string())
                    .collect();
                if has!(ab.text, " and gains \"") {
                    if let Some(w) = x.subtypes.last() {
                        let m = format!("gained:{}", w);
                        if !kept.contains(&m) {
                            kept.push(m);
                        }
                    }
                }
                x.subtypes.extend(kept);
                self.recalc();
            }
        }
        // "When you do, ..." right after this ability (not the counter-goal kind).
        if let Some(next) = abilities.get(pend.ability as usize + 1) {
            if matches!(next.trig, Trig::Reflexive) && next.counter_goal.is_none() && paid_ok {
                self.pending.insert(
                    0,
                    Pending {
                        ability: pend.ability + 1,
                        ..pend.clone()
                    },
                );
            }
        }
    }

    /// "If target player has exactly 10 life, ~ deals 10 damage to that player": Some(the
    /// opponent at exactly that life, if any) for such texts.
    fn exact_life_target(&self, me: usize, text: &str) -> Option<Option<usize>> {
        let life = text
            .split("player has exactly ")
            .nth(1)?
            .split_whitespace()
            .next()?
            .parse::<i32>()
            .ok()?;
        Some(
            self.opponents(me)
                .into_iter()
                .find(|&o| self.players[o].life == life),
        )
    }

    /// Is the card the ability dealt with of the kind a gate asks for?
    fn focus_is(&self, gt: &Gate) -> bool {
        let Some(r) = self.focus_card else {
            return false;
        };
        let c = self.card(r);
        c.types & gt.types == gt.types && gt.subtype.as_ref().is_none_or(|s| c.has_subtype(s))
    }

    /// Pays a cost while an ability resolves ("you may sacrifice another creature. If you
    /// do"). None if it can't be paid; otherwise what was sacrificed, if anything.
    pub fn pay_res_cost(&mut self, ctx: &Ctx, cost: &ResCost) -> Option<Option<Perm>> {
        let me = ctx.ctrl;
        let src = ctx.src.unwrap_or(u32::MAX);
        match cost {
            ResCost::Free => Some(None),
            ResCost::Sacrifice { types, other } => {
                let i = self.h_fodder(me, *types, if *other { src } else { u32::MAX })?;
                let snap = self.perms[i].clone();
                self.sacrifice(i);
                Some(Some(snap))
            }
            ResCost::SacrificeOrDiscard(types, nonland) => {
                match self.sac_or_discard(me, self.h_fodder(me, *types, src), *nonland)? {
                    Ok(i) => {
                        let snap = self.perms[i].clone();
                        self.sacrifice(i);
                        Some(Some(snap))
                    }
                    Err(h) => {
                        self.discard_slot(me, h);
                        Some(None)
                    }
                }
            }
            ResCost::SacrificeSelf => {
                let i = self.src_idx(ctx)?;
                let snap = self.perms[i].clone();
                self.sacrifice(i);
                Some(Some(snap))
            }
            ResCost::Mana(m) => self.pay(me, m).then_some(None),
            ResCost::Life(n) => {
                if self.players[me].life <= *n as i32 {
                    return None;
                }
                self.lose_life(me, *n as i32);
                Some(None)
            }
            // (The amount is chosen before the payment; unchosen, nothing is paid.)
            ResCost::LifeAny => None,
            ResCost::Discard => {
                if self.players[me].hand.is_empty() {
                    return None;
                }
                self.discard(me);
                Some(None)
            }
            ResCost::RemoveCounter { plus } => {
                let i = self.src_idx(ctx)?;
                let x = &mut self.perms[i];
                if *plus && x.counters > 0 {
                    x.counters -= 1;
                } else if !*plus && x.other_counters > 0 {
                    x.other_counters -= 1;
                } else {
                    return None;
                }
                Some(None)
            }
            ResCost::ExileSelf => {
                let i = self.src_idx(ctx)?;
                self.leave(i, Zone::Exile, false);
                Some(None)
            }
            ResCost::TapSelf => {
                let i = self.src_idx(ctx).filter(|&i| !self.perms[i].tapped)?;
                self.perms[i].tapped = true;
                let id = self.perms[i].id;
                self.became_tapped(id);
                Some(None)
            }
            ResCost::ExileNamed(n) => {
                let name = &ctx.card?.name;
                let pl = &self.players[me];
                let same: Vec<usize> = (0..pl.graveyard.len())
                    .filter(|&k| pl.cards[pl.graveyard[k] as usize].name == *name)
                    .collect();
                if same.len() < *n as usize {
                    return None;
                }
                for &k in same.iter().take(*n as usize).rev() {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].exile.push(c);
                }
                Some(None)
            }
        }
    }

    /// Triggered abilities waiting at the same time, in the order they resolve: APNAP (CR
    /// 603.3b) - the active player puts theirs on the stack first, then each other player
    /// in turn order, so the last player's resolve first and the active player's last. A
    /// player's own keep the order they were made in (the first resolves first).
    pub fn apnap_order(&self, waiting: &mut [Pending]) {
        let n = self.players.len().max(1);
        let a = self.active;
        waiting.sort_by_key(|x| std::cmp::Reverse((x.ctrl as usize + n - a % n) % n));
    }

    /// Puts the waiting triggered abilities on the stack in APNAP order (CR 603.3b): the
    /// active player's lowest, so the last player's in turn order resolve first.
    fn put_triggers_on_stack(&mut self) {
        // What triggers while abilities are put on the stack and choose their targets (ward,
        // "becomes the target") goes on the stack too before anyone gets priority (CR
        // 603.3), above them. (Bounded, against loops.)
        for _ in 0..8 {
            if self.pending.is_empty() {
                return;
            }
            self.put_waiting_on_stack();
        }
    }

    fn put_waiting_on_stack(&mut self) {
        let mut waiting = std::mem::take(&mut self.pending);
        self.apnap_order(&mut waiting);
        // An activated ability is on the stack before anything its costs set off exists
        // (CR 602.2a, 602.2i): it goes lowest, whoever controls those triggers. (`waiting`
        // is pushed from its end.)
        let activated = |g: &Self, pend: &Pending| {
            g.pending_ability(pend).is_some_and(|ab| {
                matches!(ab.trig, Trig::Activated { .. } | Trig::Loyalty(_) | Trig::PowerUp(_))
            })
        };
        if waiting.len() > 1 && waiting.iter().any(|x| activated(self, x)) {
            let (mut abilities, mut rest): (Vec<Pending>, Vec<Pending>) =
                waiting.into_iter().partition(|x| activated(self, x));
            rest.append(&mut abilities);
            waiting = rest;
        }
        for pend in waiting.into_iter().rev() {
            let id = self.next_stack_id;
            self.next_stack_id += 1;
            // Step S3a, part 9: a triggered ability chooses its targets as it is put on
            // the stack (CR 603.3d).
            let oi = self.ext.announcing_id.replace(id);
            let announced = self.announce_on_stack(&pend);
            self.ext.announcing_id = oi;
            // A triggered ability that can't choose any target is removed from the stack
            // (CR 603.3d): nothing of it happens. (An activated ability with none couldn't
            // have been activated, CR 602.2b; the bot's activation checks come first.) What
            // counts is whether a legal target exists, not what was chosen: "up to one
            // target" may choose none and stays (`ability_targets_exist`).
            let triggered = || {
                self.pending_ability(&pend).is_some_and(|ab| {
                    !matches!(
                        ab.trig,
                        Trig::Activated { .. } | Trig::Loyalty(_) | Trig::PowerUp(_)
                    ) && {
                        let card = (pend.card.1 != NO_CARD).then(|| self.card(pend.card));
                        !self.ability_targets_exist(pend.ctrl as usize, card, pend.source, ab)
                    }
                })
            };
            // ("Choose one that hasn't been chosen this turn" with every mode chosen: The
            // Vision's trigger leaves the stack too, CR 603.3c.)
            let no_mode = announced.as_ref().is_some_and(|a| a.modes.as_ref().is_some_and(|m| m.is_empty()))
                && self.pending_ability(&pend).is_some_and(|ab| has!(ab.text, "hasn't been chosen"));
            if no_mode {
                self.note(|| "    (it has no mode left to choose: removed from the stack)".into());
                self.ext.unresolved.push(id);
                continue;
            }
            if announced
                .as_ref()
                // (Of a modal one, only if every mode chosen targets, CR 700.2a.)
                .is_some_and(|a| {
                    !a.warded
                        && a.slots.iter().all(|ids| ids.is_empty())
                        && a.modes.as_ref().is_none_or(|m| m.iter().all(|e| e.1 > 0))
                })
                && triggered()
            {
                self.note(|| "    (it has no legal target: removed from the stack)".into());
                self.ext.unresolved.push(id);
                continue;
            }
            self.stack.push(StackItem {
                id,
                ctrl: pend.ctrl,
                kind: StackKind::Ability(pend),
            });
            if let Some(a) = announced {
                self.ext.ability_targets.push((id, a));
            }
            // The targets of its further steps, chosen now too (CR 603.3d).
            let StackKind::Ability(pend) = &self.stack.last().unwrap().kind else {
                continue;
            };
            let steps = self.steps_after(pend);
            if steps == 0 {
                continue;
            }
            let pend = pend.clone();
            let oi = self.ext.announcing_id.replace(id);
            let mut gone = false;
            for k in 1..=steps {
                let step = Pending { ability: pend.ability + k, ..pend.clone() };
                let Some(ab) = self.pending_ability(&step) else { continue };
                if !ab.text.contains("target") {
                    continue;
                }
                let card = (pend.card.1 != NO_CARD).then(|| self.card(pend.card));
                gone |= !self.ability_targets_exist(pend.ctrl as usize, card, pend.source, ab);
                if let Some(a) = self.announce_on_stack(&step) {
                    self.ext.step_targets.push((id, step.ability, a));
                }
            }
            self.ext.announcing_id = oi;
            if gone {
                self.note(|| "    (it has no legal target: removed from the stack)".into());
                self.ext.unresolved.push(id);
                self.stack.retain(|x| x.id != id);
                self.forget_ability_targets();
            }
        }
    }

    /// What the search for the targets of `ab`, the ability of `pend`, goes by.
    fn announce_ctx<'c>(&self, pend: &Pending, ab: &'c SimAbility) -> Ctx<'c>
    where
        'a: 'c,
    {
        // The creature the event was about, as it is or as it last was.
        let about = pend.that_player.map(usize::from).or_else(|| {
            let id = pend.subject?;
            if id == u32::MAX {
                self.ext.cast_probe.as_ref().map(|x| x.ctrl as usize)
            } else if let Some(o) = subject_player(id) {
                Some(o)
            } else {
                self.idx(id)
                    .map(|i| self.perms[i].ctrl as usize)
                    .or_else(|| self.dead.iter().rev().find(|x| x.id == id).map(|x| x.ctrl as usize))
            }
        });
        let card = (pend.card.1 != NO_CARD).then(|| self.card(pend.card));
        Ctx {
            ctrl: pend.ctrl as usize,
            src: pend.source,
            snap: pend.snapshot.clone(),
            card,
            card_ref: (pend.card.1 != NO_CARD).then_some(pend.card),
            subject: pend.subject,
            text: &ab.text,
            until_eot: ab.until_eot,
            overload: false,
            card_restr: ab.card_restr,
            x: pend.x,
            paid: None,
            teamwork: pend.teamwork,
            about,
        }
    }

    /// The targets of triggered ability `pend`, chosen as it goes on the stack, when it is
    /// one whose targets can be (`compile::announce_slots` with `announces_on_stack`): what
    /// targeting sets off and ward happen now, the rest when it resolves, as for a spell.
    fn announce_on_stack(&mut self, pend: &Pending) -> Option<Announced> {
        if pend.cast || pend.overloaded || pend.ability >= EMBLEM_BASE {
            return None;
        }
        if !self.players.get(pend.ctrl as usize).is_some_and(|p| p.alive) {
            return None;
        }
        let orig = self.pending_ability(pend)?;
        // (The reflexive part of a paid ability: what follows "when you do".)
        let ab: &SimAbility = if pend.reflexive {
            super::compile::reflexive_view(orig)?
        } else {
            orig
        };
        if !announces_on_stack(&ab.trig) {
            return None;
        }
        let slots = if ab.modes_announce { Vec::new() } else { announce_slots(ab)? };
        // A condition of the game's state: the targets are chosen only if it holds now (an
        // intervening "if" or an Infinity Stone not harnessed, CR 603.4); if not, nothing
        // is announced and the resolution checks it as before.
        if !matches!(ab.cond, Cond::Always) {
            let src_idx = pend.source.and_then(|id| self.idx(id));
            let holds = match &ab.cond {
                Cond::Kicked => pend.kicked,
                Cond::Not(inner) => !self.cond_holds(inner, pend.ctrl as usize, src_idx),
                c => self.cond_holds(c, pend.ctrl as usize, src_idx),
            };
            if !holds {
                return None;
            }
        }
        let ctx = self.announce_ctx(pend, ab);
        let outer = self.cause;
        self.cause = if pend.card.1 == NO_CARD {
            outer
        } else {
            super::audit::Cause::Card(pend.card, pend.ctrl)
        };
        let triggered = !matches!(
            ab.trig,
            Trig::Activated { .. } | Trig::Loyalty(_) | Trig::PowerUp(_)
        );
        let o = std::mem::replace(&mut self.ext.forced_pick, triggered);
        let tp = std::mem::replace(&mut self.ext.that_player, pend.that_player);
        let a = if ab.modes_announce {
            self.announce_modes(&ctx, ab, None, (pend.card, pend.back))
        } else {
            self.announce_targets_of(&ctx, ab, &slots, (pend.card, pend.back))
        };
        self.ext.that_player = tp;
        self.ext.forced_pick = o;
        self.cause = outer;
        Some(a)
    }

    /// Runs triggered abilities until none are waiting (bounded, against loops). Waiting
    /// triggers go on the stack (`Game::stack`) in APNAP order, and the stack resolves last
    /// in, first out: a trigger made while another resolves goes on top and resolves before
    /// older ones (CR 405.5).
    /// A call made while an object is resolving (a trigger that casts a spell) resolves only
    /// what was put on the stack above the objects that were already there.
    pub fn run_pending(&mut self) {
        let mut guard = 0;
        let base = self.stack.len();
        // Who gets priority first: the active player (CR 117.3b), or the player who just
        // acted (117.3c).
        let mut from = self.active;
        // Between a spell's own abilities: nothing else happens there.
        let mut mid_spell = false;
        loop {
            if !mid_spell {
                self.put_triggers_on_stack();
            }
            if self.stack.len() <= base {
                break;
            }
            // Players get priority with the ability on the stack: the bots' hook (S5, off by
            // default). Not while a spell is cast or something resolves. A bot that acted
            // may have set off more triggers: they go on the stack first.
            if base == 0 && guard <= 60 && self.ext.resolving_depth == 0 && !mid_spell {
                if let Some(actor) = self.bot_priority(super::priority::Window::Stack, from) {
                    from = actor;
                    guard += 1;
                    continue;
                }
            }
            from = self.active;
            // (Only triggered abilities are above `base`: a spell cast while one of them
            // resolves has left the stack before that call returns.)
            let Some(StackItem {
                id: stack_id,
                kind: StackKind::Ability(pend),
                ..
            }) = self.stack.pop()
            else {
                debug_assert!(false, "a spell above the triggers being run");
                break;
            };
            guard += 1;
            if guard > 60 || self.alive_count() <= 1 {
                self.pending.clear();
                self.stack.truncate(base);
                self.forget_ability_targets();
                break;
            }
            // Ward (CR 702.21a): its controller's opponent pays, or what targeted is
            // countered.
            if pend.ability == WARD_TRIGGER {
                self.resolve_ward(&pend);
                self.sba();
                continue;
            }
            if let Some(k) = self
                .ext
                .later
                .countered
                .iter()
                .position(|&id| id == stack_id)
            {
                self.ext.later.countered.swap_remove(k);
                self.ext.unresolved.push(stack_id);
                self.forget_ability_targets();
                continue;
            }
            if pend.ability >= super::later::LATER_BASE {
                self.resolve_later(&pend);
                self.sba();
                continue;
            }
            let ended = self.end_turn;
            // Its announced targets, taken as it leaves the stack: resolving it an additional
            // time below can cast a spell, which runs triggers of its own (Kuroki).
            let stored = self.ext.ability_targets.iter().position(|e| e.0 == stack_id);
            let stored = stored.map(|k| self.ext.ability_targets.swap_remove(k).1);
            // Bifur: the Dwarf's ability triggered an additional time.
            if self.triggers_twice(&pend) {
                self.resolve_pending(pend.clone());
                self.sba();
            }
            // (Dr. Beverly Crusher, Lwaxana Troi: once more for each.)
            for _ in 0..self.triggers_again(&pend) {
                self.resolve_pending(pend.clone());
                self.sba();
            }
            // ("Whenever one or more creatures die" triggers once for a wrath.)
            let from = self.pending.len();
            if stored.is_some() {
                self.ext.ability_stored = stored;
            }
            self.ext.step_now.clear();
            if !self.ext.step_targets.is_empty() {
                let (now, rest): (Vec<_>, Vec<_>) =
                    std::mem::take(&mut self.ext.step_targets).into_iter().partition(|e| e.0 == stack_id);
                self.ext.step_targets = rest;
                self.ext.step_now = now.into_iter().map(|e| (e.1, e.2)).collect();
            }
            // One of a spell's own abilities (CR 608.2b): when the one that targets found none
            // of its targets legal, the spell doesn't resolve, so its other abilities are
            // skipped - the flag stays set for them and for `resolve_spell`.
            let cast_own = pend.cast && pend.source.is_none();
            if cast_own && self.ext.not_resolving {
                self.ext.unresolved.push(stack_id);
            } else {
                let outer = std::mem::replace(&mut self.ext.not_resolving, false);
                self.resolve_pending(pend);
                if std::mem::replace(&mut self.ext.not_resolving, outer) {
                    self.ext.unresolved.push(stack_id);
                    if cast_own {
                        self.ext.not_resolving = true;
                    }
                }
            }
            self.batch_one_or_more(from);
            // A spell does all it says and is put into its graveyard before state-based
            // actions are performed and what it set off goes on the stack (CR 608.2m, 704.3):
            // its own abilities follow each other here, and `resolve_spell_inner` does the
            // rest once the card has left the stack.
            mid_spell = cast_own && !self.end_turn;
            if mid_spell && self.stack.len() <= base {
                break;
            }
            if !mid_spell {
                self.sba();
            }
            // Time Stop exiles the rest of the stack.
            if self.end_turn && !ended {
                self.stack.truncate(base);
                self.pending.clear();
                self.forget_ability_targets();
            }
        }
        debug_assert!(
            self.ext
                .ability_targets
                .iter()
                .all(|e| self.stack.iter().any(|x| x.id == e.0)),
            "announced targets kept for an ability no longer on the stack"
        );
    }

    /// Announced targets of triggered abilities that have left the stack unresolved.
    fn forget_ability_targets(&mut self) {
        let stack = &self.stack;
        self.ext
            .ability_targets
            .retain(|e| stack.iter().any(|x| x.id == e.0));
        self.ext
            .step_targets
            .retain(|e| stack.iter().any(|x| x.id == e.0));
    }

    /// The ability a pending trigger or activation would resolve.
    pub(crate) fn pending_ability(&self, pend: &Pending) -> Option<&'a SimAbility> {
        let k = if pend.ability >= EMBLEM_BASE { 0 } else { pend.ability as usize };
        self.pending_abilities(pend)?.get(k)
    }

    /// The abilities of the object `pend` comes from, its own among them (at `Pending::ability`;
    /// an emblem's is alone). As it was put on the stack, whatever its source has become since:
    /// an ability on the stack exists independently of its source (CR 113.7a), which may have
    /// stopped being a copy, transformed or lost its abilities.
    fn pending_abilities(&self, pend: &Pending) -> Option<&'a [SimAbility]> {
        if pend.card.1 == NO_CARD {
            // A token without a card, as it was then (`Pending::snapshot`).
            let perm = pend.snapshot.as_ref().or_else(|| {
                let i = self.idx(pend.source?)?;
                Some(&self.perms[i])
            })?;
            return Some(self.token_own_abilities(perm));
        }
        let c = self.card(pend.card);
        if pend.ability >= EMBLEM_BASE {
            let (_, a) = c.emblems.get((pend.ability - EMBLEM_BASE) as usize)?;
            return Some(std::slice::from_ref(a));
        }
        if pend.back {
            return c.back.as_ref().map(|b| &b.abilities[..]);
        }
        // A Food's ability on a card made a Food (Supper for Spiders) comes after its own.
        if pend.ability as usize >= c.abilities.len() {
            if let Some(v) = c.food_abilities.get() {
                return Some(v);
            }
        }
        Some(&c.abilities)
    }

    /// "As long as you have an enduring story, if an ability of a Dwarf you control triggers,
    /// that ability triggers an additional time" (Bifur, Melodic Rider): is `pend` such a
    /// triggered ability?
    fn triggers_twice(&self, pend: &Pending) -> bool {
        let p = pend.ctrl as usize;
        if pend.card.1 == NO_CARD || pend.ability >= EMBLEM_BASE || pend.from_graveyard {
            return false;
        }
        // "If an ability of equipped creature triggers, that ability triggers an additional
        // time" (Wizard's Staff): the creature the Staff is on.
        let staff = pend.source.is_some_and(|id| {
            self.perms.iter().any(|y| {
                y.attached == Some(id)
                    && !y.no_abilities
                    && y.card.is_some_and(|r| self.card(r).equipped_triggers_twice)
            })
        });
        let dwarf =
            self.rules[p % 8] & R_DWARF_TRIGGERS_TWICE != 0 && self.players[p].enduring_story;
        if !staff && !dwarf {
            return false;
        }
        // The source as it is, or as it last was (a "dies" trigger looks back).
        let Some(src) = pend
            .source
            .and_then(|id| self.idx(id))
            .map(|i| &self.perms[i])
            .or(pend.snapshot.as_ref())
            .or_else(|| {
                pend.source
                    .and_then(|id| self.dead.iter().rev().find(|x| x.id == id))
            })
        else {
            return false;
        };
        if !staff && (src.ctrl as usize != p || !src.subtypes.iter().any(|s| s == "dwarf")) {
            return false;
        }
        self.pending_ability(pend).is_some_and(|ab| {
            matches!(
                ab.trig,
                Trig::Enters
                    | Trig::Dies
                    | Trig::Attacks
                    | Trig::CombatDamage
                    | Trig::Phase { .. }
                    | Trig::Event(..)
                    | Trig::Chapter(_)
                    | Trig::Reflexive
                    | Trig::Then
            )
        })
    }

    /// "+N/+M (or -N/-M) until your next turn" from player `me`'s effect: it lasts until
    /// `me`'s next turn begins (CR 611.2a; `Perm::till`). Effects of different players end
    /// on their own turns; one player's add up (they end together).
    pub(crate) fn until_next_turn(&mut self, i: usize, dp: i16, dt: i16, me: usize) {
        let x = &mut self.perms[i];
        match x.till.iter_mut().find(|t| t.2 == me as u8) {
            Some(t) => {
                t.0 = stat_add(t.0, dp as i32);
                t.1 = stat_add(t.1, dt as i32);
            }
            None => x.till.push((stat(dp as i32), stat(dt as i32), me as u8)),
        }
    }

    pub(crate) fn add_counters(&mut self, i: usize, n: i32) {
        let p = self.perms[i].ctrl as usize;
        let id = self.perms[i].id;
        if !self.last_countered.contains(&id) {
            self.last_countered.push(id);
        }
        // Doublers, Hardened Scales, Doc Samson (`counters_put`).
        let creature = self.perms[i].is_creature();
        let n = self.counters_put(p, creature, CounterKind::Plus, n);
        self.perms[i].counters = stat_add(self.perms[i].counters, n as i32);
        // Who put them: the player whose effect is resolving, else its controller. ("As
        // long as you've put one or more +1/+1 counters on ~ this turn": Beast.)
        let by = self.ext.effect_ctrl.unwrap_or(p as u8);
        if n > 0 && by as usize == p {
            self.perms[i].countered_turn = true;
        }
        let snap = self.perms[i].clone();
        self.ext.counters_by = by;
        self.ext.counters_plus = true;
        self.emit_about(Ev::Counters, p, &snap);
    }

    /// How many counters of `kind` (not +1/+1 or -1/-1) an effect that would put `n` on
    /// permanent `i` puts there (`counters_put`).
    pub(crate) fn others_put(&self, i: usize, kind: &str, n: i32) -> i32 {
        let x = &self.perms[i];
        let kind = if kind == "charge" && x.is(T_ARTIFACT) {
            CounterKind::Charge
        } else {
            CounterKind::Other
        };
        self.counters_put(x.ctrl as usize, x.is_creature(), kind, n)
    }

    /// Plan, lore and other counters; fires "when the Nth counter is put" abilities.
    pub fn add_other_counters(&mut self, i: usize, n: i16) {
        if self.ext.later.on && n > 0 {
            let n = self.others_put(i, "", n as i32);
            return self.add_other_counters_raw(i, stat(n));
        }
        // Doc Samson: "that many plus one of each of those kinds of counters".
        let n = if n > 0 && self.rules[self.perms[i].ctrl as usize % 8] & R_EXTRA_ANY_COUNTER != 0 {
            n + 1
        } else {
            n
        };
        self.add_other_counters_raw(i, n);
    }

    /// `add_other_counters` with the replacement effects already applied (`counters_put`).
    pub fn add_other_counters_raw(&mut self, i: usize, n: i16) {
        let before = self.perms[i].other_counters;
        self.perms[i].other_counters = stat_add(self.perms[i].other_counters, n as i32);
        let after = self.perms[i].other_counters;
        let x = self.perms[i].clone();
        if let Some(r) = x.card {
            let c = self.card(r);
            for (ai, a) in c.abilities.iter().enumerate() {
                if !matches!(a.trig, Trig::Reflexive) {
                    continue;
                }
                if let Some(goal) = a.counter_goal {
                    if before < goal && after >= goal {
                        // "When the Nth counter is put on ~, sacrifice it. When you do, ..."
                        let sac = c
                            .abilities
                            .iter()
                            .any(|b| has!(b.text, "sacrifice it") || has!(b.text, "sacrifice ~"));
                        self.pending.push(Pending {
                            ctrl: x.ctrl,
                            source: Some(x.id),
                            card: r,
                            back: false,
                            ability: ai as u16,
                            snapshot: Some(x.clone()),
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
                        if sac {
                            if let Some(j) = self.idx(x.id) {
                                self.sacrifice(j);
                            }
                        }
                    }
                }
            }
            // Sagas: the chapter abilities.
            if c.is(T_SAGA) {
                for (ai, a) in c.abilities.iter().enumerate() {
                    if let Trig::Chapter(ch) = a.trig {
                        if (ch as i16) > before && (ch as i16) <= after {
                            self.pending.push(Pending {
                                ctrl: x.ctrl,
                                source: Some(x.id),
                                card: r,
                                back: false,
                                ability: ai as u16,
                                snapshot: Some(x.clone()),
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
            }
        }
        self.ext.counters_by = self.ext.effect_ctrl.unwrap_or(x.ctrl);
        self.ext.counters_plus = false;
        self.emit_about(Ev::Counters, x.ctrl as usize, &x);
    }

    /// Can player `p` get another token (`TOKEN_CAP`)?
    pub fn token_room(&self, p: usize) -> bool {
        self.perms.iter().filter(|x| x.ctrl as usize == p && x.is_token()).count() < TOKEN_CAP
    }

    /// A token for `ctrl` (`new_perm`), or None at the cap (`TOKEN_CAP`): every token is
    /// created through here, `make_token` or `make_item`.
    pub fn new_token(&mut self, ctrl: usize, owner: usize, card: Option<CardRef>, tok: Tok) -> Option<usize> {
        if self.ext.later.on && self.mbc_token(ctrl, &tok) {
            return None;
        }
        self.token_room(ctrl).then(|| self.new_perm(ctrl, owner, card, tok))
    }

    /// A creature token (None at the cap: `new_token`).
    pub fn make_token(
        &mut self,
        ctrl: usize,
        p: i32,
        t: i32,
        kw: u32,
        subtypes: Vec<String>,
    ) -> Option<usize> {
        let i = self.new_token(ctrl, ctrl, None, Tok::Creature)?;
        let illusion = self.tokens_are_illusions(ctrl);
        let (p, t, kw) = if illusion { (3, 3, 0) } else { (p, t, kw) };
        let subtypes = if illusion { vec!["illusion".into()] } else { subtypes };
        if illusion {
            self.perms[i].types |= T_ARTIFACT;
        }
        let x = &mut self.perms[i];
        x.base_p = stat(p);
        x.base_t = stat(t);
        // Its size as it enters, before the next recalc ("whenever a creature with power 4
        // or greater enters": Garruk, Curse Breaker's own Beast).
        x.p = stat(p);
        x.t = stat(t);
        x.kw = kw;
        x.subtypes = subtypes;
        Some(i)
    }

    /// An artifact token ("treasure", "food", ...): its id, or None at the cap.
    pub fn make_item(&mut self, ctrl: usize, kind: &str) -> Option<u32> {
        self.make_item_tapped(ctrl, kind, false)
    }

    /// `make_item`, entering tapped or not; returns the token's id.
    pub fn make_item_tapped(&mut self, ctrl: usize, kind: &str, tapped: bool) -> Option<u32> {
        let become_illusions = self.tokens_are_illusions(ctrl).then(|| (3, 3, 0, Vec::new(), 0));
        if let Some((p, t, kw, subs, colors)) = become_illusions.or_else(|| self.artifact_tokens_become(ctrl)) {
            let i = self.make_token(ctrl, p, t, kw, subs)?;
            self.perms[i].colors = colors;
            self.perms[i].tapped = tapped;
            let id = self.perms[i].id;
            self.after_enter(i);
            return Some(id);
        }
        let tok = match kind {
            "treasure" | "powerstone" | "gold" => Tok::Treasure,
            "food" => Tok::Food,
            "clue" => Tok::Clue,
            "map" => Tok::Map,
            "blood" => Tok::Blood,
            "heartwood" => Tok::Heartwood,
            "lotus" => Tok::Lotus,
            "planet" => Tok::NewPlanet,
            // "An Equipment artifact token named Axe with 'Equipped creature gets +1/+0'".
            k if k.starts_with("equipment") => {
                let pt: Vec<i8> = k
                    .split(' ')
                    .nth(1)
                    .unwrap_or("+1/+0")
                    .split('/')
                    .filter_map(|d| d.trim_start_matches('+').parse().ok())
                    .collect();
                Tok::Equip(
                    pt.first().copied().unwrap_or(1),
                    pt.get(1).copied().unwrap_or(0),
                )
            }
            _ => Tok::Other,
        };
        let i = self.new_token(ctrl, ctrl, None, tok)?;
        self.perms[i].tapped = tapped && !(tok == Tok::NewPlanet && self.lands_enter_untapped(i));
        let id = self.perms[i].id;
        self.after_enter(i);
        Some(id)
    }

    /// Discards a card the player chooses (the worst one).
    pub fn discard(&mut self, p: usize) {
        if let Some(h) = self.h_discard(p) {
            let c = self.players[p].hand.remove(h);
            if self.log.is_some() {
                let name = self.players[p].cards[c as usize].name.clone();
                let tag = self.cause_tag();
                self.note(|| format!("  P{} discards {}{}", p, name, tag));
            }
            self.put_discarded(p, c);
        }
    }

    /// "Exile the top card of your library. You may cast that card. If you don't, ~ deals 2
    /// damage to each opponent" (Chandra): decided now.
    fn cast_or_else(&mut self, ctx: &Ctx) {
        let me = ctx.ctrl;
        let t = ctx.text;
        let Some(rest) = t.split("you may cast that card. if you don't, ").nth(1) else {
            return;
        };
        let n = word_number(t.split("the top ").nth(1).unwrap_or("card")).unwrap_or(1);
        let k = self.players[me].library.len().saturating_sub(n);
        let mut cards = self.players[me].library.split_off(k);
        cards.reverse(); // top first
        self.ext.impulse_cast = false;
        for c in cards {
            let castable = !self.players[me].cards[c as usize].is(T_LAND);
            self.players[me].hand.push(c);
            let h = self.players[me].hand.len() - 1;
            if castable
                && self.can_cast(me, super::Src::Hand(h), Default::default())
                && (!self.is_human(me)
                    || self.h_yes(
                        me,
                        &format!("Cast {}?", self.players[me].cards[c as usize].name),
                        true,
                    ))
                && self.cast(me, super::Src::Hand(h), Default::default())
            {
                self.ext.impulse_cast = true;
            } else if let Some(h) = self.players[me].hand.iter().rposition(|&x| x == c) {
                self.players[me].hand.remove(h);
                self.players[me].exile.push(c);
            }
        }
        if !self.ext.impulse_cast {
            let dmg = rest
                .split(" damage")
                .next()
                .and_then(|h| h.rsplit(' ').next())
                .and_then(|d| d.parse::<i32>().ok())
                .unwrap_or(2);
            if rest.contains("each opponent") {
                for o in self.opponents(me) {
                    self.hurt_player(ctx, o, dmg);
                }
            }
        }
    }

    /// Casts card `r` (from any player's deck list) for player `me` without paying its mana
    /// cost, from wherever the caller took it: a spell on the stack (CR 601.2) that can be
    /// answered, cast triggers fire, and it resolves - a permanent enters under `me` (as a
    /// token if it's a `copy`, CR 707.12, 111.1), an instant or sorcery goes to its owner's
    /// graveyard (a copy ceases to exist, CR 707.10a).
    pub fn cast_foreign(&mut self, me: usize, r: CardRef, copy: bool) {
        let c = self.card(r);
        self.note(|| format!("P{} casts {}{} for free", me, if copy { "a copy of " } else { "" }, c.name));
        let id = self.next_stack_id;
        self.next_stack_id += 1;
        let outer = (self.casting, self.cur_x);
        let outer_split = self.ext.split_second;
        self.stack.push(StackItem {
            id,
            ctrl: me as u8,
            kind: StackKind::Spell(Box::new(SpellOnStack {
                ctrl: me,
                list: r.0 as usize,
                idx: r.1,
                back: false,
                src: super::Src::Exile(usize::MAX),
                offspring: false,
                x: None,
                x_paid: None,
                kicked: false,
                overloaded: false,
                teamwork: false,
                gift: false,
                from_graveyard: false,
                commander_slot: 0,
                hasty: false,
                sneak: None,
                goggles: None,
                must_target: 0,
                watch: None,
                targets: None,
                spell_types: c.types,
                outer,
                outer_split,
                copy,
                protected: false,
            })),
        });
        self.casting = Some((r, false));
        self.cur_x = None;
        self.ext.mana_spent_cast = 0;
        self.on_cast(me, c);
        self.drive_copy(id);
        self.run_pending();
    }

    /// A copy of permanent card `r` resolving for `me`: it enters as a token (CR 111.1),
    /// its enter triggers queued.
    pub(crate) fn enter_token_copy(&mut self, me: usize, r: CardRef) -> Option<usize> {
        let c = self.card(r);
        self.ext.mbc.becomes = self.ext.later.on;
        let t = self.new_token(me, me, Some(r), Tok::Other)?;
        let id = self.perms[t].id;
        // (It enters as the card would: its counters and choices, CR 707.5.)
        self.as_it_enters(t, me, r);
        self.after_enter(self.idx(id)?);
        for (k, a) in c.abilities.iter().enumerate() {
            if matches!(a.trig, Trig::Enters) {
                self.pending.push(Pending {
                    ctrl: me as u8,
                    source: Some(id),
                    card: r,
                    back: false,
                    ability: k as u16,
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
        self.idx(id)
    }

    /// Is a free card from library/graveyard/exile worth casting for `me` (not a land, not a
    /// card that only answers something)?
    fn worth_free_cast(&self, me: usize, r: CardRef) -> bool {
        let c = self.card(r);
        let _ = me;
        !c.is(T_LAND)
            && c.value > 0.5
            && !c.abilities.iter().any(|a| {
                matches!(a.trig, Trig::Spell)
                    && a.effects.iter().all(|e| *e == Effect::CounterSpell)
            })
    }

    /// FreeSpell effects that cast copies of cards exiled to pay for the ability (Baron
    /// Helmut Zemo). False if the text isn't one of those (the caller handles it).
    fn free_cast_elsewhere(&mut self, ctx: &Ctx) -> bool {
        let me = ctx.ctrl;
        let t = ctx.text;
        if t.contains("copy those exiled cards") {
            // Baron Helmut Zemo: copies of the cards exiled to pay for it.
            let up_to = if t.contains("up to three") { 3 } else { 1 };
            let exiled = std::mem::take(&mut self.ext.exiled_for_cost);
            self.cast_copies(me, &exiled, u32::MAX, up_to);
            return true;
        }
        false
    }

    /// Casts copies of some of `me`'s cards (best first) within a total mana value and count.
    fn cast_copies(&mut self, me: usize, cards: &[u16], budget: u32, max: u8) {
        let mut order: Vec<u16> = cards
            .iter()
            .copied()
            .filter(|&c| self.worth_free_cast(me, (me as u8, c)))
            .filter(|&c| self.free_cast_useful(me, (me as u8, c)))
            .collect();
        order.sort_by(|&a, &b| {
            self.card((me as u8, b))
                .value
                .partial_cmp(&self.card((me as u8, a)).value)
                .unwrap()
        });
        let mut spent = 0u32;
        let mut cast = 0u8;
        for c in order {
            let mv = self.card((me as u8, c)).mv as u32;
            if spent + mv > budget || cast >= max {
                continue;
            }
            spent += mv;
            cast += 1;
            self.cast_foreign(me, (me as u8, c), true);
        }
    }

    /// Delayed triggers ("at the beginning of the next end step, return it") for `phase`.
    pub fn run_delayed(&mut self, phase: Phase) {
        let now: Vec<Delayed> = {
            let (now, later): (Vec<Delayed>, Vec<Delayed>) = std::mem::take(&mut self.ext.delayed)
                .into_iter()
                .partition(|d| match d {
                    Delayed::Return { phase: p, .. } | Delayed::Tokens { phase: p, .. } => {
                        *p == phase
                    }
                });
            self.ext.delayed = later;
            now
        };
        for d in now {
            match d {
                Delayed::Return {
                    owner,
                    card,
                    ctrl,
                    from_graveyard,
                    other_counters,
                    ..
                } => {
                    let o = owner as usize;
                    // (From exile, an Aura with nothing to enchant stays there: CR 303.4g.)
                    if !from_graveyard {
                        if !self.players[ctrl as usize].alive {
                            continue;
                        }
                        let name = self.players[o].cards[card as usize].name.clone();
                        if let Some(i) = self.return_from_exile(o, card, ctrl as usize) {
                            self.note(|| format!("  {} returns (delayed)", name));
                            if other_counters > 0 {
                                self.perms[i].other_counters = other_counters;
                            }
                        }
                        continue;
                    }
                    let zone = &mut self.players[o].graveyard;
                    let Some(k) = zone.iter().rposition(|&c| c == card) else {
                        continue;
                    };
                    zone.remove(k);
                    if !self.players[ctrl as usize].alive {
                        continue;
                    }
                    let name = self.players[o].cards[card as usize].name.clone();
                    self.note(|| format!("  {} returns (delayed)", name));
                    if let Some(i) = self.enter_card(o, card, ctrl as usize, false) {
                        if other_counters > 0 {
                            self.perms[i].other_counters = other_counters;
                        }
                    }
                }
                Delayed::Tokens {
                    ctrl,
                    n,
                    p,
                    t,
                    kw,
                    subtypes,
                    colors,
                    ..
                } => {
                    if !self.players[ctrl as usize].alive {
                        continue;
                    }
                    let n = self.tokens_made(ctrl as usize, n as i32, true);
                    let angels = self.tokens_become(ctrl as usize, false, true);
                    let n = self.mbc_tokens(ctrl as usize, n, &Tok::Creature);
                    for _ in 0..n.min(20) {
                        let (p, t, kw, subs, colors) = angels.clone().unwrap_or((
                            p as i32,
                            t as i32,
                            kw,
                            subtypes.clone(),
                            colors,
                        ));
                        let Some(i) = self.make_token(ctrl as usize, p, t, kw, subs) else {
                            break;
                        };
                        self.perms[i].colors = colors;
                        self.after_enter(i);
                    }
                }
            }
        }
        self.run_pending();
    }

    /// "Target opponent reveals their hand. You choose a nonland card from it. That player
    /// discards that card / exile that card": you take their best card. "Reveals a number of
    /// cards from their hand equal to ..." (Klaw): they show their worst N, you pick the best
    /// of those. "Exile a nonland card from their hand or the chosen creature until ~ leaves"
    /// (Cloak and Dagger): whichever is worth more.
    fn reveal_and_take(&mut self, ctx: &Ctx, o: usize) {
        let me = ctx.ctrl;
        let text = Txt(ctx.text);
        let exile = text.contains("exile that card") || text.contains("exile a nonland card");
        let mut revealed: Vec<usize> = Vec::new();
        let pick = if text.contains("reveals a number of cards") {
            let n = 1 + self
                .count_of(me, ctx.src, "creature cards in your graveyard")
                .unwrap_or(0);
            let pl = &self.players[o];
            let mut order: Vec<usize> = (0..pl.hand.len()).collect();
            let worth = |h: usize| pl.cards[pl.hand[h] as usize].value;
            order.sort_by(|&a, &b| worth(a).partial_cmp(&worth(b)).unwrap());
            order.truncate(n.max(1) as usize);
            // (The player at the table chooses which of their cards to show.)
            if self.is_human(o) && pl.hand.len() > order.len() {
                let all: Vec<usize> = (0..pl.hand.len()).collect();
                let k = order.len();
                order = self.h_hand_cards(
                    o,
                    &all,
                    &format!("Reveal {} card(s) from your hand", k),
                    &order,
                    k,
                    k,
                );
            }
            revealed = order.clone();
            order
                .into_iter()
                .max_by(|&a, &b| worth(a).partial_cmp(&worth(b)).unwrap())
        } else if text.contains("nonland permanent card from it") {
            // "You choose a nonland permanent card from it" (Solve for Disappointment).
            let pl = &self.players[o];
            (0..pl.hand.len())
                .filter(|&h| {
                    let c = &pl.cards[pl.hand[h] as usize];
                    c.is_permanent() && !c.is(T_LAND)
                })
                .max_by(|&a, &b| {
                    pl.cards[pl.hand[a] as usize]
                        .value
                        .partial_cmp(&pl.cards[pl.hand[b] as usize].value)
                        .unwrap()
                })
        } else if text.contains("noncreature, nonland card") {
            // "You choose a noncreature, nonland card from it" (Duress).
            let pl = &self.players[o];
            (0..pl.hand.len())
                .filter(|&h| !pl.cards[pl.hand[h] as usize].is(T_LAND | T_CREATURE))
                .max_by(|&a, &b| {
                    pl.cards[pl.hand[a] as usize]
                        .value
                        .partial_cmp(&pl.cards[pl.hand[b] as usize].value)
                        .unwrap()
                })
        } else {
            ai::best_card_in_hand(self, o)
        };
        // The player at the table chooses among the cards that fit ("you may exile a nonland
        // card from their hand": or none).
        let may = text.contains("you may exile a nonland card from their hand");
        let pick = if self.is_human(me) {
            let pl = &self.players[o];
            let cands: Vec<usize> = (0..pl.hand.len())
                .filter(|&h| {
                    let c = &pl.cards[pl.hand[h] as usize];
                    if text.contains("reveals a number of cards") {
                        // (The cards the opponent revealed: their least valuable ones.)
                        revealed.contains(&h)
                    } else if text.contains("nonland permanent card from it") {
                        c.is_permanent() && !c.is(T_LAND)
                    } else if text.contains("noncreature, nonland card") {
                        !c.is(T_LAND | T_CREATURE)
                    } else {
                        !c.is(T_LAND)
                    }
                })
                .collect();
            self.h_card(
                me,
                o,
                Pile::Hand,
                &cands,
                &if may {
                    format!("P{}'s hand: choose a card (or none)", o)
                } else {
                    format!("P{}'s hand: choose a card", o)
                },
                pick,
                may,
            )
        } else {
            pick
        };
        // The chosen creature instead, if it's worth more than any card in hand.
        if text.contains("or the chosen creature") {
            let card_value = pick.map_or(0.0, |h| {
                let pl = &self.players[o];
                pl.cards[pl.hand[h] as usize].value
            });
            let t = crate::abilities::target_of("creature that player controls", false);
            let cands: Vec<usize> = self
                .candidates(ctx, &t, true)
                .into_iter()
                .filter(|&i| self.perms[i].ctrl as usize == o)
                // (The one announced.)
                .filter(|&i| self.ext.chosen_creature.is_none_or(|c| c == Some(self.perms[i].id)))
                .collect();
            let bot = ai::choose_victims(self, me, &cands, 1)
                .first()
                .copied()
                .filter(|&i| ai::perm_value(self, i) > card_value);
            // The player at the table says which: the card, or one of the creatures.
            let take = if self.is_human(me) && !cands.is_empty() {
                let off = pick.is_some() as usize;
                let suggested = match bot {
                    Some(i) => cands.iter().position(|&c| c == i).map(|k| k + off),
                    None => pick.map(|_| 0),
                };
                let options = || {
                    let pl = &self.players[o];
                    pick.map(|h| (format!("{} (from the hand)", pl.cards[pl.hand[h] as usize].name), None))
                        .into_iter()
                        .chain(cands.iter().map(|&i| (self.perm_desc(&self.perms[i]), Some(self.perms[i].id))))
                        .collect()
                };
                match self.h_choose_of(
                    me,
                    "Exile which: the card or a creature?",
                    options,
                    suggested,
                    false,
                ) {
                    Some(k) if k >= off => cands.get(k - off).copied(),
                    Some(_) => None,
                    None => bot,
                }
            } else {
                bot
            };
            if let Some(i) = take {
                self.exile_held(ctx, i);
                return;
            }
        }
        let Some(h) = pick else { return };
        let c = self.players[o].hand.remove(h);
        if exile {
            self.players[o].exile.push(c);
            // "Threshold — ... you may cast the exiled card, and mana of any type can be
            // spent to cast that spell" (Null Summoner): while it's there, with threshold.
            if let Some(s) = self.src_idx(ctx).filter(|&s| {
                self.abilities_of(&self.perms[s]).iter().any(|a| {
                    matches!(a.trig, Trig::Static) && has!(a.text, "you may cast the exiled card")
                })
            }) {
                let id = self.perms[s].id;
                self.players[me].playable.push(Playable {
                    card: (o as u8, c),
                    until: (u32::MAX, me as u8),
                    own_turn: false,
                    pay_life: false,
                    needs_type: None,
                    free: false,
                    needs_src: Some(id),
                });
            }
            // "... until ~ leave(s) the battlefield": it returns to its owner's hand then
            // (at once if the source is already gone).
            if text.contains("until ~ leave") {
                match self.src_idx(ctx) {
                    Some(s) => self.perms[s].holding_hand.push((o as u8, c)),
                    None => {
                        self.players[o].exile.pop();
                        self.players[o].hand.push(c);
                    }
                }
            }
        } else {
            self.put_discarded(o, c);
        }
    }

    /// A card player `p` just discarded goes to the graveyard: "whenever you discard"
    /// triggers, and the card's own "when you discard ~" (Titanbones).
    pub fn put_discarded(&mut self, p: usize, c: u16) {
        if !self.players[p].cards[c as usize].is(T_LAND) {
            self.ext.nonland_discarded += 1;
        }
        // "If a spell or ability an opponent controls causes you to discard ~, put it onto
        // the battlefield instead of putting it into your graveyard" (Wilt-Leaf Liege).
        if self.ext.discard_by.is_some_and(|q| q as usize != p)
            && self.players[p].cards[c as usize].abilities.iter().any(|a| {
                has!(
                    a.text,
                    "causes you to discard ~, put it onto the battlefield instead"
                )
            })
        {
            self.emit(Ev::Discard, p, None);
            self.enter_card(p, c, p, false);
            return;
        }
        self.players[p].grave_push(c);
        self.mbc_discarded(p, c);
        self.emit(Ev::Discard, p, None);
        self.to_graveyard(p, &[c]);
        let card = &self.players[p].cards[c as usize];
        for (k, a) in card.abilities.iter().enumerate() {
            if a.text.starts_with("when you discard ~") {
                self.pending.push(Pending {
                    ctrl: p as u8,
                    source: None,
                    card: (p as u8, c),
                    back: false,
                    ability: k as u16,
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
    }

    pub fn mill(&mut self, p: usize, n: i32) {
        if self.log.is_some() && n > 0 {
            let (tag, left) = (self.cause_tag(), self.players[p].library.len());
            self.note(|| format!("  P{} mills {} (library {}){}", p, n, left, tag));
        }
        let mut milled = Vec::new();
        for _ in 0..n {
            if let Some(c) = self.players[p].library.pop() {
                self.players[p].grave_push(c);
                self.players[p].px.milled_turn += 1;
                self.mbc_from_library(p, c);
                milled.push(c);
            }
        }
        self.to_graveyard(p, &milled);
    }

    /// Fetches a land from the library (one adding a colour the hand needs).
    pub(crate) fn fetch_land(&mut self, p: usize, to_battlefield: bool, tapped: bool, basic_only: bool) {
        let Some(k) = self.h_land_to_fetch(p, basic_only) else {
            return;
        };
        let c = self.players[p].library.remove(k);
        let n = self.players[p].library.len();
        if n > 1 {
            // Searching shuffles.
            let mut lib = std::mem::take(&mut self.players[p].library);
            lib.shuffle(&mut self.rng);
            self.players[p].library = lib;
        }
        if to_battlefield {
            if let Some(i) = self.enter_card(p, c, p, false) {
                if tapped && !self.lands_enter_untapped(i) {
                    self.perms[i].tapped = true;
                }
            }
        } else {
            self.players[p].hand.push(c);
        }
    }

    /// Deals noncombat damage from a source to a permanent.
    pub(crate) fn hurt(&mut self, ctx: &Ctx, id: u32, n: i32) {
        // (Announcing a spell chooses targets; nothing is dealt until it resolves.)
        debug_assert!(!self.ext.announcing, "damage dealt while a spell is being announced");
        // "Prevent all damage that would be dealt by" the source (Old Fat Spider).
        if self
            .src_idx(ctx)
            .is_some_and(|s| self.perms[s].has(NO_DAMAGE_BY))
        {
            return;
        }
        let Some(i) = self.idx(id) else { return };
        let owner = self.perms[i].ctrl as usize;
        // "If a source you control would deal noncombat damage to an opponent or a permanent
        // an opponent controls, it deals that much damage plus 1 instead" (Tomik), doublers.
        let n = self.modified_damage(ctx.ctrl, ctx.src, owner, n);
        let src = self.src_perm(ctx);
        let deathtouch = src.as_ref().is_some_and(|s| s.has(DEATHTOUCH));
        if self.perms[i].protection & (ctx.card.map(|c| c.colors).unwrap_or(0) | PROT_ALL) != 0 {
            return;
        }
        if self.safe_from_creatures(i) && src.as_ref().is_some_and(|s| s.is_creature()) {
            return;
        }
        // Protection from a creature type stops its damage too (CR 702.16e).
        let kinds = src.as_ref().map(|s| &s.subtypes).or(ctx.card.map(|c| &c.subtypes));
        if self.ext.later.on && kinds.is_some_and(|k| self.type_protected(&self.perms[i], k)) {
            return;
        }
        // Crystal Barricade: noncombat damage to its controller's other creatures.
        let (owner, target) = (self.perms[i].ctrl as usize, self.perms[i].id);
        if self.rules[owner % 8] & R_PREVENT_NONCOMBAT != 0
            && self.perms[i].is_creature()
            && self.perms.iter().any(|y| {
                y.ctrl as usize == owner
                    && y.id != target
                    && self.perm_rules(y) & R_PREVENT_NONCOMBAT != 0
            })
        {
            return;
        }
        if ctx.text.contains("would die this turn, exile it instead") {
            self.exile_if_dies_this_turn(i);
        }
        // "If excess damage was dealt this way": beyond what was lethal.
        let x = &mut self.perms[i];
        let lethal = if x.is(T_PLANESWALKER) && !x.is_creature() {
            x.loyalty
        } else {
            let toughness = if deathtouch { 1 } else { x.t - x.damage };
            // (Both a creature and a planeswalker: the greater excess, CR 120.10.)
            if x.is(T_PLANESWALKER) { toughness.min(x.loyalty) } else { toughness }
        };
        self.last_excess = n - lethal.max(0) as i32;
        x.hurt_by = ctx.src.unwrap_or(0);
        // Wither and infect: as -1/-1 counters.
        let kw = src
            .as_ref()
            .filter(|s| s.is_creature())
            .map_or(0, |s| s.eff_kw & (WITHER | INFECT))
            | if deathtouch { DEATHTOUCH } else { 0 };
        let dealt = self.damage_perm_kw(i, stat(n), kw);
        self.mbc_dealt(ctx.ctrl, ctx.src, None, dealt as i32);
        if let Some(s) = self.src_idx(ctx) {
            self.perms[s].dealt_damage = true;
        }
        // (Prevented damage isn't dealt: no life for lifelink.)
        if dealt > 0 && src.is_some_and(|s| s.has(LIFELINK)) {
            self.gain_life(ctx.ctrl, dealt as i32);
        }
    }

    /// "If that creature would die this turn, exile it instead": like a finality counter,
    /// until the turn ends (`Game::cleanup`).
    pub fn exile_if_dies_this_turn(&mut self, i: usize) {
        if !self.perms[i].finality {
            self.perms[i].finality = true;
            self.ext.finality_this_turn.push(self.perms[i].id);
        }
    }

    /// Noncombat damage `n` from player `from`'s source `src` to player `to` or a permanent
    /// `to` controls, after "plus 1" (Tomik) and doubling (Twinflame Tyrant) replacements.
    /// The affected player orders them (CR 616.1) and takes the smaller result: doubled
    /// first, then the bonus (2n+1, not 2n+2). No damage, no bonus.
    fn modified_damage(&self, from: usize, src: Option<u32>, to: usize, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        n * self.damage_times(from, src, to) + self.damage_bonus(from, to)
    }

    /// "... deals that much damage plus 1 instead" to an opponent or their permanents.
    fn damage_bonus(&self, from: usize, to: usize) -> i32 {
        if from == to {
            return 0;
        }
        self.perms
            .iter()
            .filter(|x| x.ctrl as usize == from)
            .map(|x| {
                self.abilities_of(x)
                    .iter()
                    .filter(|a| matches!(a.trig, Trig::Static))
                    .map(|a| {
                        if has!(a.text, "it deals that much damage plus 1 instead") {
                            1
                        } else if has!(a.text, "would deal noncombat damage to an opponent")
                            && has!(
                                a.text,
                                "it deals that much damage plus x, where x is ~'s power"
                            )
                        {
                            // Hawkeye, Young Avenger: his power now.
                            x.p.max(0) as i32
                        } else {
                            0
                        }
                    })
                    .sum::<i32>()
            })
            .sum()
    }

    pub(crate) fn hurt_player(&mut self, ctx: &Ctx, o: usize, n: i32) {
        debug_assert!(!self.ext.announcing, "damage dealt while a spell is being announced");
        if self
            .src_idx(ctx)
            .is_some_and(|s| self.perms[s].has(NO_DAMAGE_BY))
        {
            return;
        }
        if self.ext.later.shielded & 1 << (o % 8) != 0 {
            return;
        }
        let n = self.modified_damage(ctx.ctrl, ctx.src, o, n);
        let infect = self.src_perm(ctx).is_some_and(|s| s.has(INFECT));
        self.damage_player(ctx.ctrl, o, n, 0, infect);
        self.mbc_dealt(ctx.ctrl, ctx.src, Some(o), n);
        // (Damage a player deals to themselves counts for their opponents' "whenever an
        // opponent is dealt noncombat damage": Massacre Girl, Most Wanted.)
        if n > 0 {
            self.players[o].px.noncombat_damaged_turn = true;
            self.actor = ctx.ctrl as u8;
            // "You draw that many cards" (Niv-Mizzet, Visionary): the damage dealt.
            let from = self.pending.len();
            self.emit(Ev::NoncombatDamage, o, None);
            self.that_many(from, n);
        }
        // "Whenever one or more Heroes you control deal damage to a player" (The Thing, Ben
        // Grimm): noncombat damage from a permanent counts too.
        if n > 0 {
            if let Some(x) = self.src_idx(ctx).map(|i| self.perms[i].clone()) {
                self.ext.noncombat_hit = true;
                self.emit_about(Ev::CombatDamageAny, x.ctrl as usize, &x);
                self.ext.noncombat_hit = false;
            }
        }
        if self.src_perm(ctx).is_some_and(|s| s.has(LIFELINK)) {
            self.gain_life(ctx.ctrl, n);
        }
    }

    /// The card a "return ~" / "return it" / "return that card" means, when the text names
    /// one: `Some(Some((player, graveyard index)))` if it's in a graveyard, `Some(None)` if
    /// it isn't (nothing returns), `None` if the text lets the player choose.
    fn returned_card(&self, ctx: &Ctx) -> Option<Option<(usize, usize)>> {
        let t = ctx.text;
        let itself = self.returns_itself(ctx);
        let that = t.contains("return it ")
            || t.contains("return it.")
            || t.contains("return that card")
            || t.contains("return that creature");
        if itself {
            // A token (a copy of a card) that left isn't in any graveyard: nothing returns.
            if ctx
                .snap
                .as_ref()
                .is_some_and(|s| s.is_token() && s.card.is_some())
                && self.src_idx(ctx).is_none()
            {
                return Some(None);
            }
            let r = ctx
                .snap
                .as_ref()
                .and_then(|s| s.card)
                .or_else(|| self.src_idx(ctx).and_then(|i| self.perms[i].card));
            let Some(r) = r else {
                // Activated from the graveyard (no permanent): the card of that name there.
                let c = ctx.card?;
                let me = ctx.ctrl;
                let pl = &self.players[me];
                return Some(
                    pl.graveyard
                        .iter()
                        .rposition(|&g| pl.cards[g as usize].name == c.name)
                        .map(|k| (me, k)),
                );
            };
            let o = r.0 as usize;
            return Some(
                self.players
                    .get(o)
                    .and_then(|p| p.graveyard.iter().rposition(|&c| c == r.1))
                    .map(|k| (o, k)),
            );
        }
        if that && !t.contains("exile") {
            // The creature the trigger is about (the Villain that died, the enchanted
            // creature): its own card, wherever it is in its owner's graveyard - a token
            // returns nothing.
            let died = ctx
                .subject
                .and_then(|id| self.dead.iter().rev().find(|d| d.id == id));
            if let Some(d) = died {
                let Some(r) = d.own_card().filter(|_| d.tok == Tok::None) else {
                    return Some(None);
                };
                let o = r.0 as usize;
                return Some(
                    self.players[o]
                        .graveyard
                        .iter()
                        .rposition(|&c| c == r.1)
                        .map(|k| (o, k)),
                );
            }
            // The creature that just died went to the top of its owner's graveyard.
            let me = ctx.ctrl;
            let pl = &self.players[me];
            let creature = t.contains("creature");
            return Some(
                pl.graveyard
                    .iter()
                    .rposition(|&c| {
                        let card = &pl.cards[c as usize];
                        if creature {
                            card.is(T_CREATURE)
                        } else {
                            card.is_permanent()
                        }
                    })
                    .filter(|&k| k + 2 >= pl.graveyard.len())
                    .map(|k| (me, k)),
            );
        }
        None
    }

    /// Applies one effect.
    pub fn apply(&mut self, ctx: &Ctx, e: &Effect) {
        let by = std::mem::replace(&mut self.ext.effect_ctrl, Some(ctx.ctrl as u8));
        self.ext.effect_serial = self.ext.effect_serial.wrapping_add(1);
        // "They can't be regenerated" (Wrath of God, Pongify).
        let regen = std::mem::replace(
            &mut self.ext.no_regen,
            ctx.text.contains("can't be regenerated"),
        );
        if !self.auditing() {
            self.apply_inner(ctx, e);
            self.ext.effect_ctrl = by;
            self.ext.no_regen = regen;
            return;
        }
        let outer = std::mem::replace(&mut self.effect_kind, super::audit::effect_kind(e));
        self.apply_inner(ctx, e);
        self.effect_kind = outer;
        self.ext.effect_ctrl = by;
        self.ext.no_regen = regen;
    }

    fn apply_inner(&mut self, ctx: &Ctx, e: &Effect) {
        let me = ctx.ctrl;
        let text = Txt(ctx.text);
        match e {
            Effect::Destroy(_) if text.contains("odd or even") => {
                // Thanos: pick the parity that hurts the table most and spares the most of
                // our own; "each other creature" never includes the source.
                // (The others answer before the parity is known.)
                let all: Vec<u32> = self
                    .perms
                    .iter()
                    .filter(|x| x.is_creature() && Some(x.id) != ctx.src)
                    .map(|x| x.id)
                    .collect();
                let by = self.source_label(ctx);
                ai::protect_from_wipe(self, me, &all, &by);
                let (odd, net) = self.h_parity(me, ctx.src);
                if self.log.is_some() {
                    let (o, e) = ai::parity_values_peek(self, me, ctx.src);
                    self.note(|| {
                        format!(
                            "  AI P{} parity: odd nets {:.1}, even nets {:.1} -> {} ({:.1})",
                            me,
                            o,
                            e,
                            if odd { "odd" } else { "even" },
                            net
                        )
                    });
                }
                let ids: Vec<u32> = self
                    .perms
                    .iter()
                    .filter(|x| x.is_creature() && Some(x.id) != ctx.src)
                    .filter(|x| (ai::perm_mv(self, x) % 2 == 1) == odd)
                    .map(|x| x.id)
                    .collect();
                self.note(|| format!("P{} chooses {}", me, if odd { "odd" } else { "even" }));
                self.destroy_all(&ids);
            }
            // "Destroy each nonland permanent with mana value X whose controller was dealt
            // combat damage by ~ this turn" (Steel Hellkite), with the X paid.
            Effect::Destroy(_) if text.contains("mana value x") && ctx.x.is_some() => {
                let x = ctx.x.unwrap_or(0);
                let hit = self.src_perm(ctx).map(|s| s.hit_turn).unwrap_or(0);
                let only_hit = text.contains("dealt combat damage by");
                let ids: Vec<u32> = self
                    .perms
                    .iter()
                    .filter(|y| !y.is(T_LAND) && ai::perm_mv(self, y) as i32 == x)
                    .filter(|y| !only_hit || hit & (1 << y.ctrl.min(7)) != 0)
                    .map(|y| y.id)
                    .collect();
                self.destroy_all(&ids);
            }
            Effect::Destroy(t) => {
                let harmful = t.whose != Whose::Yours;
                let mut n = 0;
                let mut lost_lands: Vec<usize> = Vec::new();
                let outer = std::mem::replace(&mut self.ext.destroying, harmful && !t.mass);
                let mut ids = self.choose(ctx, t, harmful);
                self.ext.destroying = outer;
                // "Destroy all creatures" (Fumigate): the others save their best one.
                if t.mass && harmful {
                    let by = self.source_label(ctx);
                    ai::protect_from_wipe(self, me, &ids, &by);
                }
                if let Some(i) = ids.last().and_then(|&id| self.idx(id)) {
                    self.focus_card = self.perms[i].card.filter(|_| !t.mass);
                }
                // "... and all other permanents with the same name as that permanent"
                // (Maelstrom Pulse): destroyed with it, at the same time. Each one is
                // destroyed or saved on its own (indestructible, a shield counter,
                // regeneration - CR 701.8, 702.12b): a target that survives doesn't spare
                // the others (CR 609.3: the spell does as much as it can).
                if text.contains("all other permanents with the same name") {
                    let same: Vec<u32> = self
                        .perms
                        .iter()
                        .filter(|y| {
                            !ids.contains(&y.id)
                                && ids
                                    .iter()
                                    .filter_map(|&id| self.idx(id))
                                    .any(|i| self.same_name(&self.perms[i], y))
                        })
                        .map(|y| y.id)
                        .collect();
                    ids.extend(same);
                }
                for x in self.destroy_all(&ids) {
                    n += 1;
                    if x.is(T_LAND) {
                        lost_lands.push(x.ctrl as usize);
                    }
                }
                self.last_destroyed = n;
                // "Destroy target land. Its controller may search their library for a basic
                // land card, put it onto the battlefield tapped" (and "that land's controller").
                if text.contains("controller may search their library for a basic land") {
                    let tapped = text.contains("onto the battlefield tapped");
                    for o in lost_lands {
                        if self.players[o].alive {
                            self.fetch_land(o, true, tapped, true);
                        }
                    }
                }
            }
            // "~ deals 5 damage to target creature. Exile up to one target Equipment attached
            // to that creature" (Fiery Annihilation): the most valuable Equipment on the
            // creature just damaged.
            Effect::Exile { .. }
                if super::compile::exiles_its_equipment(&text) =>
            {
                let hosts: Vec<u32> = self
                    .ext
                    .dmg_hits
                    .iter()
                    .filter_map(|h| match h {
                        ai::Hit::Perm(id) => Some(*id),
                        _ => None,
                    })
                    .collect();
                let all: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.is(T_EQUIPMENT)
                            && x.attached.is_some_and(|h| hosts.contains(&h))
                            && self.legal_now(ctx, &super::compile::ANY_PERMANENT, x.id)
                    })
                    .collect();
                let gear = all
                    .iter()
                    .copied()
                    .max_by(|&a, &b| ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b)));
                // (Chosen as the spell is cast; still on that creature as it resolves.)
                let gear = self
                    .perm_target(ctx, &super::compile::ANY_PERMANENT, |g| {
                        g.h_pick(me, &all, "Exile which Equipment? (or none)", gear, true)
                    })
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.is(T_EQUIPMENT) && x.attached.is_some_and(|h| hosts.is_empty() || hosts.contains(&h))
                    });
                if let Some(i) = gear {
                    self.leave(i, Zone::Exile, false);
                }
            }
            Effect::Exile { target, until } => {
                let harmful = target.whose != Whose::Yours;
                // "Its owner shuffles it into their library" (Living Library, Chaos Warp).
                let shuffle = text.contains("shuffles it into") || text.contains("shuffle it into");
                // "Exile all creatures. Each player may put any number of creature cards from
                // their hand onto the battlefield. Then put all cards exiled this way into their
                // owners' hands" (Worlds Within Worlds).
                if text.contains("put all cards exiled this way into their owners' hands") {
                    let mut exiled: Vec<(usize, u16)> = Vec::new();
                    for id in self.choose(ctx, target, harmful) {
                        let Some(i) = self.idx(id) else { continue };
                        let x = self.perms[i].clone();
                        self.leave(i, Zone::Exile, false);
                        if let (Some(r), Tok::None, 0) = (x.own_card(), x.tok, x.commander) {
                            exiled.push((x.owner as usize, r.1));
                        }
                    }
                    let alive: Vec<usize> = (0..self.players.len())
                        .filter(|&p| self.players[p].alive)
                        .collect();
                    self.enter_together(|g| {
                        for p in alive {
                            let creatures: Vec<u16> = g.players[p]
                                .hand
                                .iter()
                                .copied()
                                .filter(|&c| g.players[p].cards[c as usize].is(T_CREATURE))
                                .collect();
                            for c in creatures {
                                if let Some(h) = g.players[p].hand.iter().position(|&x| x == c) {
                                    g.players[p].hand.remove(h);
                                    g.enter_card(p, c, p, false);
                                }
                            }
                        }
                    });
                    for (o, c) in exiled {
                        if let Some(k) = self.players[o].exile.iter().rposition(|&x| x == c) {
                            self.players[o].exile.remove(k);
                            self.players[o].hand.push(c);
                        }
                    }
                    return;
                }
                self.ext.exiled_creatures = 0;
                // "Exile target creature or planeswalker you control" with nothing bringing
                // it back (Identity Echo): the bot gives up its least valuable one.
                let give_up = !harmful && !target.mass && !*until && !text.contains("return");
                let outer = std::mem::replace(&mut self.ext.own_pick, give_up as u8);
                // (A ward paid now, targets chosen on resolution: the bot keeps the source
                // of "exile ... until ~ leaves the battlefield", as `resolve_ward` does.)
                let spare = (*until && text.contains(UNTIL_SOURCE_LEAVES)).then_some(ctx.src).flatten();
                let outer_spare = std::mem::replace(&mut self.ext.ward_spare, spare);
                // "All attacking creatures target player controls" (Settle the Wreckage): the
                // player, announced as it is cast; for the bot, the one attacking.
                if super::compile::exiles_a_players_attackers(&text) {
                    let o = self.player_target(ctx, |g| {
                        if g.is_human(me) {
                            return g.h_choose_opponent(me, 0, true);
                        }
                        Some(g.active)
                            .filter(|&a| a != me && !g.player_hexproof(a))
                            .or_else(|| ai::choose_opponent(g, me, 0))
                    });
                    let Some(o) = o else {
                        self.ext.ward_spare = outer_spare;
                        self.ext.own_pick = outer;
                        return;
                    };
                    self.ext.one_player_pick = Some(o as u8);
                }
                let ids = self.choose(ctx, target, harmful);
                self.ext.one_player_pick = None;
                self.ext.ward_spare = outer_spare;
                self.ext.own_pick = outer;
                // "Exile target creature ... until ~ leaves the battlefield": if ~ left before
                // this resolves, nothing is exiled (CR 610.3a, 610.3b).
                if *until
                    && !target.mass
                    && text.contains(UNTIL_SOURCE_LEAVES)
                    && ctx.src.is_some()
                    && self.src_idx(ctx).is_none()
                {
                    if !ids.is_empty() {
                        self.note(|| "    (its source has left the battlefield: nothing is exiled)".into());
                    }
                    return;
                }
                // "That player may search their library for that many basic land cards, put
                // those cards onto the battlefield tapped" (Settle the Wreckage): one per
                // creature exiled, tokens too.
                let lands_back =
                    text.contains("that player may search their library for that many basic land");
                let mut lost: Vec<usize> = Vec::new();
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    let x = self.perms[i].clone();
                    if x.is_creature() && !shuffle {
                        self.ext.exiled_creatures += 1;
                    }
                    if lands_back {
                        lost.push(x.ctrl as usize);
                    }
                    if shuffle {
                        self.leave(i, Zone::Library(false), false);
                        let o = x.owner as usize;
                        let mut lib = std::mem::take(&mut self.players[o].library);
                        lib.shuffle(&mut self.rng);
                        self.players[o].library = lib;
                        // "Then reveals the top card of their library. If it's a permanent
                        // card, they put it onto the battlefield" (Chaos Warp).
                        if text.contains("reveals the top card of their library") {
                            if let Some(&c) = self.players[o].library.last() {
                                // (An Aura with nothing to enchant can't enter: it stays on
                                // top of the library.)
                                let host = self.players[o].cards[c as usize]
                                    .is_permanent()
                                    .then(|| self.aura_host_on_entering(o, (o as u8, c)))
                                    .flatten();
                                if let Some(host) = host {
                                    self.players[o].library.pop();
                                    let entered = self.enter_card(o, c, o, false);
                                    if let (Some(i), Some(h)) = (entered, host) {
                                        self.attach_to(i, h);
                                    }
                                }
                            }
                        }
                        continue;
                    }
                    self.leave(i, Zone::Exile, false);
                    // "If that permanent's mana value was 3 or less, return it to the
                    // battlefield tapped under your control. Exile it at the beginning of the
                    // next end step" (Vindictive Triumph).
                    if let Some(limit) = text
                        .split("mana value was ")
                        .nth(1)
                        .filter(|r| {
                            r.contains(
                                "or less, return it to the battlefield tapped under your control",
                            )
                        })
                        .and_then(|r| r.split(' ').next())
                        .and_then(|d| d.parse::<u8>().ok())
                    {
                        if let (Some(r), Tok::None, 0, true) =
                            (x.own_card(), x.tok, x.commander, x.mv <= limit)
                        {
                            let o = r.0 as usize;
                            if let Some(k) = self.players[o].exile.iter().rposition(|&c| c == r.1) {
                                self.players[o].exile.remove(k);
                                if let Some(j) = self.enter_card(o, r.1, me, false) {
                                    self.perms[j].tapped = true;
                                    if text
                                        .contains("exile it at the beginning of the next end step")
                                    {
                                        let id = self.perms[j].id;
                                        self.ext.exile_at_end.push(id);
                                    }
                                }
                            }
                        }
                    }
                    if *until && !target.mass {
                        if let (Some(r), Some(s)) = (x.own_card(), self.src_idx(ctx)) {
                            if x.tok == Tok::None {
                                self.perms[s].holding.push((x.owner, r));
                            }
                        }
                    }
                }
                for p in lost {
                    self.fetch_land(p, true, true, true);
                }
            }
            // "Its owner may put it on top of their library. If they do, ~ deals 2 damage
            // to them" (Clash of Elements): part of the choice (`Effect::Bounce`).
            Effect::Damage { .. } if text.contains("may put it on top of their library") => {}
            // "When one or more Equipment become attached to that creature this way, that creature
            // deals damage equal to its power to up to one target creature" (Thorin): the
            // creature the trigger is about, as it is or as it last was (CR 608.2h).
            Effect::Damage { to, .. } if super::compile::bites_once_equipped(&text) => {
                self.last_excess = 0;
                self.recalc();
                let Some(b) = ctx.subject.and_then(|id| {
                    self.idx(id)
                        .map(|i| self.perms[i].clone())
                        .or_else(|| self.dead.iter().rev().find(|x| x.id == id).cloned())
                }) else {
                    return;
                };
                let n = b.p.max(0) as i32;
                if !self.ext.announcing {
                    let bctx = Ctx { src: Some(b.id), snap: Some(b), ..ctx.clone() };
                    for id in self.take_stored_slot().unwrap_or_default() {
                        if n > 0 && self.target_legal_now(ctx, to, id) {
                            self.hurt(&bctx, id, n);
                        }
                    }
                    return;
                }
                if n <= 0 {
                    return;
                }
                if let ai::Hit::Perm(id) = self.h_damage_target(ctx, to, n, &[]) {
                    if self.auditing() {
                        self.audit_targets(me, &[id], true, &[]);
                    }
                    let Some(i) = self.idx(id) else { return };
                    if self.perms[i].ctrl as usize == me || self.ward_target(me, i) {
                        self.actor = me as u8;
                        self.emit_targeted(id);
                        self.ext.announce_out.push(id);
                    }
                }
            }
            // A bite: "target creature you control deals damage equal to (twice) its power to
            // target creature an opponent controls" - your biggest creature is the source.
            Effect::Damage { to, .. }
                if text.contains("creature you control deals damage equal to")
                    || text.contains("that creature deals damage equal to its power")
                    || super::compile::walker_bites(&text) =>
            {
                self.last_excess = 0;
                // (The counter just put on it counts towards its power.)
                self.recalc();
                // "Put a +1/+1 counter on target creature you control. Then that creature
                // deals damage ...": the one chosen; otherwise your biggest.
                let chosen = text
                    .contains("that creature deals damage")
                    .then(|| self.last_targets.iter().find_map(|&id| self.idx(id)))
                    .flatten();
                // (A bite announced: its creature was chosen by its own slot, and the
                // victim is this slot's.)
                let grows = super::compile::grows_then_bites(&text);
                let announced = (bites(&text) || grows)
                    && (self.ext.announcing || self.ext.stored_targets.is_some());
                let b = if announced && self.ext.announcing {
                    self.ext.announced_fighter.and_then(|id| self.idx(id))
                } else if announced && grows {
                    // (Our creature gone or no longer legal: no other one bites.)
                    chosen
                } else if announced {
                    self.bite_fighter(ctx)
                } else {
                    chosen.or_else(|| {
                        // (Flourishing Grapple announced it, after the one it hurts.)
                        if super::compile::blanks_and_bites(&text) {
                            return self.bite_fighter(ctx);
                        }
                        let (mine, best, ask) = self.biters(ctx, &text);
                        self.h_pick(me, &mine, ask, best, false)
                    })
                };
                // The victim announced with it, if still legal (the creature of ours gone or
                // no longer ours: no damage, CR 608.2b).
                let stored = if announced && !self.ext.announcing {
                    self.take_stored_slot()
                } else {
                    None
                };
                let Some(b) = b else {
                    return;
                };
                // ("... to that permanent", which is gone: nothing else is hurt.)
                if super::compile::blanks_and_bites(&text) && self.last_targets.is_empty() {
                    return;
                }
                // (Announcing Felling Blow: with the counter it will have by then.)
                let p = if super::compile::walker_bites(&text) {
                    self.perms[b].loyalty as i32
                } else {
                    (self.perms[b].p + (grows && self.ext.announcing) as i16).max(0) as i32
                };
                let n = if text.contains("equal to twice its power") {
                    2 * p
                } else {
                    p
                };
                let bctx = Ctx {
                    src: Some(self.perms[b].id),
                    snap: None,
                    ..ctx.clone()
                };
                if let Some(ids) = stored {
                    for id in ids {
                        if n > 0 && self.target_legal_now(ctx, to, id) {
                            self.hurt(&bctx, id, n);
                        }
                    }
                    return;
                }
                if n <= 0 && !self.ext.announcing {
                    return;
                }
                if let Some(ids) = self.prev_ids(ctx, to) {
                    for id in ids {
                        self.hurt(&bctx, id, n);
                    }
                    return;
                }
                if let ai::Hit::Perm(id) = self.h_damage_target(ctx, to, n.max(1), &[]) {
                    if self.auditing() {
                        self.audit_targets(me, &[id], true, &[]);
                    }
                    if let Some(i) = self.idx(id) {
                        if self.perms[i].ctrl as usize == me || self.ward_target(me, i) {
                            self.actor = me as u8;
                            self.emit_targeted(id);
                            if self.ext.announcing {
                                // (The audit's line logs the pick, with its value.)
                                self.ext.announce_out.push(id);
                                return;
                            }
                            self.hurt(&bctx, id, n);
                        }
                    }
                }
            }
            Effect::Damage { amount, to } => {
                self.last_excess = 0;
                // "~ gains '{T}: ~ deals damage equal to his power to any other target' until
                // end of turn" (Iron Fist): used right away, by tapping him.
                if text.contains("gains \"{t}: ~ deals damage") {
                    match self.src_idx(ctx) {
                        Some(s)
                            if !self.perms[s].tapped
                                && !(self.perms[s].sick && !self.perms[s].has(HASTE)) =>
                        {
                            self.perms[s].tapped = true;
                        }
                        _ => return,
                    }
                }
                let n = self.x_value(ctx, amount);
                if n <= 0 {
                    return;
                }
                if let Some(o) = self.exact_life_target(me, &text) {
                    if let Some(o) = o {
                        self.hurt_player(ctx, o, n);
                    }
                    return;
                }
                // ("Each creature and each opponent": the opponents' part is its own Drain.)
                let each_opp = text.contains("each opponent")
                    && !text.contains("and each opponent")
                    || text.contains("each player");
                if to.kind == Kind::Player || (to.mass && each_opp) {
                    let targets: Vec<usize> = if to.mass || each_opp {
                        if text.contains("each player") {
                            (0..self.players.len())
                                .filter(|&o| self.players[o].alive)
                                .collect()
                        } else {
                            self.opponents(me)
                        }
                    } else {
                        self.h_choose_opponent(me, n, ctx.text.contains("target")).into_iter().collect()
                    };
                    for o in targets {
                        self.hurt_player(ctx, o, n);
                    }
                    if to.kind == Kind::Player {
                        return;
                    }
                }
                // "... deals damage equal to its power to that permanent / to it".
                if let Some(ids) = self.prev_ids(ctx, to) {
                    for id in ids {
                        self.hurt(ctx, id, n);
                    }
                    return;
                }
                if to.mass {
                    for id in self.choose(ctx, to, true) {
                        self.hurt(ctx, id, n);
                    }
                    return;
                }
                // "8 damage divided as you choose among any number of target creatures and/or
                // planeswalkers" (Chandra, Flameshaper), "3 damage divided as you choose among
                // one, two, or three targets" (Gandalf, Spark Starter): lethal damage to the
                // opponents' best ones in turn, what is left over to the first. The targets
                // and the split are announced (CR 601.2d); a target that is gone or illegal as
                // it resolves gets nothing, and its share goes nowhere (CR 608.2b).
                // (At most three or two of them: "among one, two, or three targets", "among
                // one or two targets".)
                let any_most = if to.kind != Kind::AnyTarget {
                    None
                } else if text.contains("damage divided as you choose among one, two, or three targets") {
                    Some(3)
                } else if text.contains("damage divided as you choose among one or two targets") {
                    Some(2)
                } else {
                    None
                };
                let any_three = any_most.is_some();
                if any_three
                    || text.contains("damage divided as you choose among any number of target")
                        && matches!(
                            to.kind,
                            Kind::Creature | Kind::CreatureOrPlaneswalker | Kind::Planeswalker
                        )
                {
                    let t1 = Target { count: 1, ..*to };
                    let division = self.ext.stored_targets.as_ref().map(|a| a.division.clone());
                    if let Some(ids) = self.take_stored_slot() {
                        for (id, k) in ids.into_iter().zip(division.unwrap_or_default()) {
                            match subject_player(id) {
                                Some(o) if self.target_legal_now(ctx, &t1, id) => {
                                    self.note(|| format!("    {} damage aimed at P{}", k, o));
                                    self.hurt_player(ctx, o, k);
                                }
                                None if self.legal_now(ctx, &t1, id) => self.hurt(ctx, id, k),
                                _ => self.note(|| "    (its target is gone or no longer legal)".into()),
                            }
                        }
                        return;
                    }
                    let most = any_most.unwrap_or(usize::MAX);
                    let mut cands: Vec<usize> = self
                        .candidates(ctx, &t1, true)
                        .into_iter()
                        .filter(|&i| self.perms[i].ctrl as usize != me)
                        .collect();
                    cands.sort_by(|&a, &b| {
                        ai::perm_value(self, b).total_cmp(&ai::perm_value(self, a))
                    });
                    let mut left = n;
                    let mut plan: Vec<(u32, i32)> = Vec::new();
                    for &i in &cands {
                        let x = &self.perms[i];
                        let need = if x.is_creature() {
                            (x.t - x.damage).max(1) as i32
                        } else {
                            x.loyalty.max(1) as i32
                        };
                        if plan.len() < most && need <= left && !(x.is_creature() && x.has(INDESTRUCTIBLE)) {
                            plan.push((x.id, need));
                            left -= need;
                        }
                    }
                    if left > 0 {
                        match plan.first_mut() {
                            Some(first) => first.1 += left,
                            None if !any_three => {
                                plan.extend(cands.first().map(|&i| (self.perms[i].id, left)))
                            }
                            None => {}
                        }
                    }
                    // Nothing it kills: all of it to one target, a player perhaps, as the bots
                    // aim other damage.
                    let human = self.is_human(me);
                    if any_three && plan.is_empty() {
                        let hit = if human {
                            ai::damage_target(self, ctx, &t1, n)
                        } else {
                            self.h_damage_target(ctx, &t1, n, &[])
                        };
                        match hit {
                            ai::Hit::Player(o) => plan.push((player_subject(o), n)),
                            ai::Hit::Perm(id) => plan.push((id, n)),
                            ai::Hit::None => {}
                        }
                    }
                    // The player at the table divides it among any legal targets, players too
                    // where it says "targets"; none only of "any number of" them.
                    if human {
                        let mut all = self.candidates(ctx, &t1, true);
                        all.extend(self.other_legal_targets(ctx, &t1, &all));
                        let mut ids: Vec<u32> = all.iter().map(|&i| self.perms[i].id).collect();
                        if any_three {
                            let foes = self.opponents(me).into_iter().filter(|&o| !self.player_hexproof(o));
                            ids.splice(0..0, foes.map(player_subject));
                            ids.push(player_subject(me));
                        }
                        plan = self.h_divide(me, &ids, n, "damage", any_three as usize, most, plan);
                    }
                    for (id, k) in plan {
                        if let Some(o) = subject_player(id) {
                            self.spell_target_chosen(None, Some(o));
                            self.note(|| format!("    {} damage aimed at P{}", k, o));
                            if self.ext.announcing {
                                self.ext.announce_out.push(id);
                                self.ext.announce_division.push(k);
                            } else {
                                self.hurt_player(ctx, o, k);
                            }
                            continue;
                        }
                        let Some(i) = self.idx(id) else { continue };
                        if self.auditing() {
                            self.audit_targets(me, &[id], true, &[]);
                        }
                        if self.perms[i].ctrl as usize != me && !self.ward_target(me, i) {
                            continue;
                        }
                        self.actor = me as u8;
                        self.emit_targeted(id);
                        if self.ext.announcing {
                            self.ext.announce_out.push(id);
                            self.ext.announce_division.push(k);
                        } else {
                            self.hurt(ctx, id, k);
                        }
                    }
                    return;
                }
                if to.kind.takes_both() || to.whose == Whose::Theirs || to.whose == Whose::Any
                {
                    // "4 damage to any target and 3 damage to each of up to two other targets"
                    // (Drakuseth): one target for each, none of them twice.
                    // ("Damage divided as you choose among one or two targets" is one amount.)
                    // (Announcing, each round is a slot of its own: `announce_slots`.)
                    let rounds = if to.kind == Kind::AnyTarget
                        && !self.ext.announcing
                        && to.count > 1
                        && text.contains("damage to each of")
                    {
                        to.count as usize
                    } else {
                        1
                    };
                    let others = text.contains("other target");
                    for _ in 0..rounds {
                        if others {
                            self.ext.not_targets = self
                                .ext
                                .dmg_hits
                                .iter()
                                .filter_map(|h| match h {
                                    ai::Hit::Perm(id) => Some(*id),
                                    _ => None,
                                })
                                .collect();
                        }
                        // Every living opponent already hit, or out of reach with hexproof: no
                        // player is another target.
                        // (A person may still aim at themselves.)
                        let no_face = others
                            && !self.is_human(me)
                            && self
                                .opponents(me)
                                .iter()
                                .all(|&o| {
                                    self.ext.dmg_hits.contains(&ai::Hit::Player(o))
                                        || self.player_hexproof(o)
                                });
                        let one = Target {
                            kind: if no_face && to.kind == Kind::AnyTarget {
                                Kind::CreatureOrPlaneswalker
                            } else {
                                to.kind
                            },
                            ..*to
                        };
                        let to = &one;
                        // "It deals 1 damage to any target. If a Dragon is dealt damage this way,
                        // destroy it" (The Black Arrow): the opponents' best Dragon, if any.
                        let slays = text
                            .split("if a ")
                            .nth(1)
                            .and_then(|r| r.split_once(" is dealt damage this way, destroy it"))
                            .map(|(sub, _)| sub.to_string());
                        // (The player at the table aims it like any other damage; a creature of
                        // that kind it hits is destroyed, below.)
                        let asked = self.is_human(me);
                        // (Announced as it went on the stack, S3a: the stored target, below.)
                        let stored_now = !self.ext.announcing && self.ext.stored_targets.is_some();
                        let slay_target = slays.as_ref().filter(|_| !asked && !stored_now).and_then(|sub| {
                            let t1 = Target { count: 1, ..*to };
                            self.candidates(ctx, &t1, true)
                                .into_iter()
                                .filter(|&i| {
                                    self.perms[i].ctrl as usize != me
                                        && self.perms[i].subtypes.iter().any(|s| s == sub)
                                        && !self.perms[i].has(INDESTRUCTIBLE)
                                })
                                .max_by(|&a, &b| {
                                    ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b))
                                })
                                .map(|i| self.perms[i].id)
                        });
                        if let Some(id) = slay_target {
                            let i = self.idx(id).unwrap();
                            if self.ward_target(me, i) {
                                self.actor = ctx.ctrl as u8;
                                self.emit_targeted(id);
                                if self.ext.announcing {
                                    if self.auditing() {
                                        self.audit_targets(me, &[id], true, &[]);
                                    }
                                    self.ext.announce_out.push(id);
                                    return;
                                }
                                self.hurt(ctx, id, n);
                                if let Some(i) = self.idx(id) {
                                    self.destroy(i);
                                }
                            }
                            return;
                        }
                        // Step S3a: the target announced as the spell was cast, if it is
                        // still legal (CR 608.2b); else chosen now.
                        let stored = self.take_stored_slot();
                        let from_store = stored.is_some();
                        let announcing = self.ext.announcing;
                        let mut hit = match stored {
                            Some(ids) => match ids.first() {
                                Some(&id) if !self.target_legal_now(ctx, to, id) => {
                                    self.note(|| {
                                        "    (its target is gone or no longer legal)".into()
                                    });
                                    ai::Hit::None
                                }
                                Some(&id) => match subject_player(id) {
                                    Some(o) => ai::Hit::Player(o),
                                    None => ai::Hit::Perm(id),
                                },
                                None => ai::Hit::None,
                            },
                            None => {
                                let taken: &[ai::Hit] =
                                    if others { &self.ext.dmg_hits } else { &[] };
                                self.h_damage_target(ctx, to, n, taken)
                            }
                        };
                        // (A player this ability already hit isn't an "other target": the next
                        // opponent, if there is one.)
                        if let ai::Hit::Player(o) = hit {
                            if others && self.ext.dmg_hits.contains(&ai::Hit::Player(o)) {
                                hit = self
                                    .opponents(me)
                                    .into_iter()
                                    .find(|&q| {
                                        !self.ext.dmg_hits.contains(&ai::Hit::Player(q))
                                            && !self.player_hexproof(q)
                                    })
                                    .map_or(ai::Hit::None, ai::Hit::Player);
                            }
                        }
                        // An instance of Photon Blast Barrage: the creature its plan gives it
                        // (`GameExtra::barrage`), while that one is still a legal target.
                        if ctx.card.is_some_and(ai::copies_x_times) && !from_store {
                            let t1 = Target { count: 1, ..*to };
                            let cands = self.candidates(ctx, &t1, true);
                            while !self.ext.barrage.is_empty() {
                                let id = self.ext.barrage.remove(0);
                                let ok = cands.iter().any(|&i| {
                                    let x = &self.perms[i];
                                    x.id == id && x.damage < x.t
                                });
                                if ok {
                                    hit = ai::Hit::Perm(id);
                                    break;
                                }
                            }
                        }
                        // A required target (CR 601.2c: chosen on casting, so there is one): when
                        // nothing dies to it, the best of the opponents' legal targets still takes
                        // the damage (Magnificent End's tapped creature, Helicarrier Strike's
                        // attacker).
                        if matches!(hit, ai::Hit::None) && !text.contains("up to ") && !from_store {
                            let t1 = Target { count: 1, ..*to };
                            let all = self.candidates(ctx, &t1, true);
                            let best = all
                                .iter()
                                .copied()
                                .filter(|&i| self.perms[i].ctrl as usize != me)
                                .max_by(|&a, &b| {
                                    ai::perm_value(self, a).total_cmp(&ai::perm_value(self, b))
                                });
                            // (The player at the table picks among every legal target.)
                            let best = self.h_pick(
                                me,
                                &all,
                                &format!("{} damage - choose the target", n),
                                best,
                                false,
                            );
                            if let Some(i) = best {
                                hit = ai::Hit::Perm(self.perms[i].id);
                            }
                        }
                        // (Announcing too: the slots after this one are "other targets".
                        // `announce_targets_of` puts the resolver's own list back after.)
                        if hit != ai::Hit::None {
                            self.ext.dmg_hits.push(hit);
                        }
                        match hit {
                            // (Announced: targeting happened as the spell was cast.)
                            ai::Hit::Player(o) if from_store => {
                                self.note(|| format!("    {} damage aimed at P{}", n, o));
                                self.hurt_player(ctx, o, n)
                            }
                            ai::Hit::Perm(id) if from_store => {
                                self.hurt(ctx, id, n);
                                // The Black Arrow: a Dragon it hits is destroyed.
                                if let Some(sub) = &slays {
                                    if let Some(i) = self.idx(id).filter(|&i| {
                                        self.perms[i].subtypes.iter().any(|s| s == sub)
                                    }) {
                                        self.destroy(i);
                                    }
                                }
                            }
                            ai::Hit::Player(o) => {
                                self.spell_target_chosen(None, Some(o));
                                if announcing {
                                    self.note(|| format!("    {} damage aimed at P{}", n, o));
                                    self.ext.announce_out.push(player_subject(o));
                                    return;
                                }
                                self.note(|| format!("    {} damage aimed at P{}", n, o));
                                self.hurt_player(ctx, o, n)
                            }
                            ai::Hit::Perm(id) => {
                                if self.auditing() {
                                    self.audit_targets(me, &[id], true, &[]);
                                }
                                let t1 = Target { count: 1, ..*to };
                                // Go through `choose` for ward/protection/targeted triggers.
                                // (One of ours too: a trigger with no other, or the player's choice.)
                                if self.legal_now(ctx, &t1, id) {
                                    let paid = match self.idx(id) {
                                        Some(i) if self.perms[i].ctrl as usize != me => {
                                            self.ward_target(me, i)
                                        }
                                        _ => true,
                                    };
                                    if paid {
                                        self.actor = ctx.ctrl as u8;
                                        self.emit_targeted(id);
                                        if announcing {
                                            self.ext.announce_out.push(id);
                                            return;
                                        }
                                        self.hurt(ctx, id, n);
                                        // The Black Arrow, aimed by the player at the table.
                                        if let (true, Some(sub)) = (asked, &slays) {
                                            if let Some(i) = self.idx(id).filter(|&i| {
                                                self.perms[i].subtypes.iter().any(|s| s == sub)
                                            }) {
                                                self.destroy(i);
                                            }
                                        }
                                    }
                                }
                            }
                            ai::Hit::None => {}
                        }
                    }
                    self.ext.not_targets.clear();
                } else {
                    for id in self.choose(ctx, to, false) {
                        self.hurt(ctx, id, n);
                    }
                }
            }
            Effect::Fight(t) => {
                // Pumps earlier in the ability count ("gets +2/+2, then fights").
                self.recalc();
                // "Another target creature you control fights ...": not the source.
                let other_fighter = text.contains("another target creature you control fight")
                    || text.contains("target creature you control fight");
                // "Put two +1/+1 counters on target creature you control. Then it fights ..."
                // (Troll Negotiations): the creature that got the counters.
                let it = text
                    .contains("then it fights")
                    .then(|| self.last_targets.iter().find_map(|&id| self.idx(id)))
                    .flatten();
                // (Both announced in one slot: our fighter, then its opponent.)
                let pair = super::compile::pits_two_targets(&text);
                let mut both = if pair { self.take_stored_slot() } else { None };
                let mine = if it.is_some() {
                    it
                } else if let Some(ids) = &mut both {
                    let id = (!ids.is_empty()).then(|| ids.remove(0));
                    let i = id.filter(|&id| {
                        Some(id) != ctx.src || !text.contains("another target creature you control")
                    });
                    let i = i.filter(|&id| self.legal_now(ctx, &super::compile::OWN_CREATURE, id));
                    if i.is_none() && id.is_some() {
                        self.note(|| "    (its creature is gone or no longer legal)".into());
                    }
                    i.and_then(|id| self.idx(id))
                } else if other_fighter {
                    let mine = self.own_targets(ctx, ctx.src);
                    self.h_pick(
                        me,
                        &mine,
                        "Which of your creatures fights?",
                        ai::best_of(self, &mine),
                        false,
                    )
                } else {
                    self.src_idx(ctx)
                        .filter(|&i| self.perms[i].is_creature())
                        .or_else(|| {
                            let mine = self.own_targets(ctx, None);
                            self.h_pick(
                                me,
                                &mine,
                                "Which of your creatures fights?",
                                ai::best_of(self, &mine),
                                false,
                            )
                        })
                };
                let Some(mi) = mine else { return };
                let my_id = self.perms[mi].id;
                // Step S3a: the target announced as the ability went on the stack, if it is
                // still legal (CR 608.2b). While announcing, the fighter is judged as it
                // will be after what comes first in the ability (`GameExtra::fight_bonus`).
                let announcing = self.ext.announcing;
                if pair && announcing {
                    self.perm_target(ctx, &super::compile::OWN_CREATURE, |_| Some(mi));
                }
                let stored = if pair { both } else { self.take_stored_slot() };
                let (bp, bt) = if announcing { self.ext.fight_bonus } else { (0, 0) };
                // "Up to one target": only a fight it wins.
                let targets = if let Some(ids) = stored {
                    ids.into_iter()
                        .filter(|&id| self.target_legal_now(ctx, t, id))
                        .collect()
                } else if text.contains("fights up to one") {
                    let (power, tough) = (
                        self.perms[mi].p + bp,
                        self.perms[mi].t + bt - self.perms[mi].damage,
                    );
                    let mine_value = ai::perm_value(self, mi);
                    let kills: Vec<usize> = self
                        .candidates(ctx, t, true)
                        .into_iter()
                        .filter(|&i| {
                            let x = &self.perms[i];
                            x.t - x.damage <= power && !x.has(INDESTRUCTIBLE)
                        })
                        .collect();
                    // Rather a fight it survives; a trade only for something worth as much.
                    let safe: Vec<usize> = kills
                        .iter()
                        .copied()
                        .filter(|&i| self.perms[i].p < tough)
                        .collect();
                    let trades: Vec<usize> = kills
                        .iter()
                        .copied()
                        .filter(|&i| ai::perm_value(self, i) >= mine_value)
                        .collect();
                    let pool = if safe.is_empty() { trades } else { safe };
                    let ai_pick = ai::choose_victims(self, me, &pool, 1).first().copied();
                    let all = self.candidates(ctx, t, true);
                    let ids: Vec<u32> = self
                        .h_pick(me, &all, "Fight which creature? (or none)", ai_pick, true)
                        .into_iter()
                        .map(|i| self.perms[i].id)
                        .collect();
                    // (Announced: it is targeted now, and an opponent's ward triggers.)
                    if announcing {
                        for &id in &ids {
                            if let Some(i) = self.idx(id).filter(|&i| self.perms[i].ctrl as usize != me) {
                                self.ward_target(me, i);
                            }
                            self.actor = me as u8;
                            self.emit_targeted(id);
                        }
                    }
                    ids
                } else {
                    // The bot would rather a fight its creature wins and survives (Bushwhack:
                    // not a 6/6 into the best 6/6); with none, the choice it made before.
                    let (power, tough) = (
                        self.perms[mi].p + bp,
                        self.perms[mi].t + bt - self.perms[mi].damage,
                    );
                    let dt = self.perms[mi].has(DEATHTOUCH);
                    let safe: Vec<usize> = if self.is_human(me) {
                        Vec::new()
                    } else {
                        self.candidates(ctx, t, true)
                            .into_iter()
                            .filter(|&i| {
                                let x = &self.perms[i];
                                (x.t - x.damage <= power || dt && power > 0)
                                    && !x.has(INDESTRUCTIBLE)
                                    && x.p < tough
                                    && !(x.has(DEATHTOUCH) && x.p > 0)
                            })
                            .collect()
                    };
                    match ai::choose_victims(self, me, &safe, 1).first() {
                        Some(&i) => {
                            let id = self.perms[i].id;
                            if announcing && self.perms[i].ctrl as usize != me {
                                self.ward_target(me, i);
                            }
                            self.actor = me as u8;
                            self.emit_targeted(id);
                            vec![id]
                        }
                        None => self.choose(ctx, t, true),
                    }
                };
                if announcing {
                    self.ext.announce_out.extend(targets);
                    return;
                }
                for id in targets {
                    let (Some(a), Some(b)) = (self.idx(my_id), self.idx(id)) else {
                        continue;
                    };
                    // (Deathtouch, wither and infect count in a fight.)
                    let fkw = DEATHTOUCH | WITHER | INFECT;
                    let (pa, da) = (self.perms[a].p, self.perms[a].eff_kw & fkw);
                    let (pb, db) = (self.perms[b].p, self.perms[b].eff_kw & fkw);
                    // Damage doublers (Twinflame Tyrant) double fight and bite damage too.
                    let (ca, cb) = (self.perms[a].ctrl as usize, self.perms[b].ctrl as usize);
                    let pa = pa.saturating_mul(self.damage_times(ca, Some(my_id), cb) as i16);
                    let pb = pb.saturating_mul(self.damage_times(cb, Some(id), ca) as i16);
                    self.perms[b].hurt_by = my_id;
                    let (pa, pb) = (
                        if self.safe_from_creatures(b) || self.type_protected(&self.perms[b], &self.perms[a].subtypes) { 0 } else { pa },
                        if self.safe_from_creatures(a) || self.type_protected(&self.perms[a], &self.perms[b].subtypes) { 0 } else { pb },
                    );
                    let dealt = self.damage_perm_kw(b, pa, da);
                    self.mbc_dealt(ca, Some(my_id), None, dealt as i32);
                    if !text.contains("deals damage equal to its power") || text.contains("fight") {
                        if let Some(a) = self.idx(my_id) {
                            self.perms[a].hurt_by = id;
                            let dealt = self.damage_perm_kw(a, pb, db);
                            self.mbc_dealt(cb, Some(id), None, dealt as i32);
                        }
                    }
                }
            }
            Effect::Shrink {
                amount,
                to,
                until_eot,
            } => {
                let harmful = to.whose != Whose::Yours;
                // "Creatures target player controls get -1/-1" (Gnashing of Teeth): the
                // player, announced as it was cast, and only the creatures' effect.
                if super::compile::shrinks_a_players_creatures(&text) {
                    if !to.mass {
                        return;
                    }
                    let o = self.player_target(ctx, |g| {
                        if g.is_human(me) {
                            g.h_choose_opponent(me, 0, true)
                        } else {
                            ai::choose_opponent(g, me, 0)
                        }
                    });
                    let Some(o) = o else { return };
                    self.ext.one_player_pick = Some(o as u8);
                }
                let (n, np, next_turn, temporary, shrinking) =
                    self.shrink_terms(ctx, amount, to, *until_eot);
                // (The bot aims a single -N/-N at the best creature it kills.)
                let outer = std::mem::replace(&mut self.ext.shrinking, shrinking);
                let ids = self.choose(ctx, to, harmful);
                self.ext.one_player_pick = None;
                self.ext.shrinking = outer;
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        // "Target creature gets -5/-5 until end of turn. If that creature would
                        // die this turn, exile it instead" (Gnashing of Teeth).
                        if text.contains("would die this turn, exile it instead") {
                            self.exile_if_dies_this_turn(i);
                        }
                        if next_turn {
                            self.until_next_turn(i, -np, -n, me);
                        } else if temporary {
                            self.perms[i].temp_p = stat_add(self.perms[i].temp_p, -(np as i32));
                            self.perms[i].temp_t = stat_add(self.perms[i].temp_t, -(n as i32));
                        } else {
                            // -1/-1 counters: the creature's controller's counter
                            // replacements apply (Doubling Season doubles them too).
                            let p = self.perms[i].ctrl as usize;
                            let creature = self.perms[i].is_creature();
                            let n = self.counters_put(p, creature, CounterKind::Minus, n as i32);
                            self.perms[i].counters = stat_add(self.perms[i].counters, -(n as i32));
                        }
                    }
                }
            }
            // "Choose target creature you own. ... Return each chosen creature to your hand.
            // At the beginning of the next upkeep, create a 4/4 Bird for each creature
            // returned this way" (The Eagles Are Coming!): the cheapest creature to replay.
            Effect::Bounce(_) if text.contains("return each chosen creature to your hand") => {
                // (One of ours that an opponent controls comes first: the best of those.)
                let cands = self.owned_targets(ctx);
                let pick = cands.iter().copied().min_by(|&a, &b| {
                    // (A token or a commander only when there is nothing else to choose.)
                    let rank = |i: usize| {
                        let x = &self.perms[i];
                        let taken = x.ctrl as usize != me;
                        let v = ai::perm_value(self, i);
                        (x.is_token() || x.commander > 0 && !taken, !taken, if taken { -v } else { v })
                    };
                    let (a, b) = (rank(a), rank(b));
                    (a.0, a.1).cmp(&(b.0, b.1)).then_with(|| a.2.total_cmp(&b.2))
                });
                self.ext.last_bounced = 0;
                // (Announced as it was cast: those still ours and on the battlefield.)
                let stored = (!self.ext.announcing && self.ext.stored_targets.is_some())
                    .then(|| self.take_stored_slot().unwrap_or_default());
                // "If this spell was kicked, instead choose any number of target creatures
                // you own": the bot adds its other small creatures (power plus toughness 4
                // or less - each comes back with a 4/4 flier); a person picks any number.
                let picks: Vec<u32> = if let Some(ids) = stored {
                    let any = &*super::compile::ANY_CREATURE;
                    ids.into_iter()
                        .filter(|&id| {
                            self.legal_now(ctx, any, id)
                                && self.idx(id).is_some_and(|i| self.perms[i].owner as usize == me)
                        })
                        .collect()
                } else if self.ext.resolving_kicked {
                    let bot: Vec<usize> = cands
                        .iter()
                        .copied()
                        .filter(|&i| {
                            let x = &self.perms[i];
                            Some(i) == pick
                                || x.ctrl as usize != me
                                || !x.is_token() && x.commander == 0 && x.p + x.t <= 4
                        })
                        .collect();
                    self.h_pick_many(me, &cands, "Return which creatures to your hand?", &bot)
                        .into_iter()
                        .map(|i| self.perms[i].id)
                        .collect()
                } else {
                    // (The player at the table picks among every creature they own.)
                    let ask = "Return which creature you own to your hand?";
                    let pick = self.h_pick(me, &cands, ask, pick, false);
                    pick.map(|i| self.perms[i].id).into_iter().collect()
                };
                if self.ext.announcing {
                    for id in picks {
                        self.perm_target(ctx, &super::compile::ANY_CREATURE, |g| g.idx(id));
                    }
                    return;
                }
                for id in picks {
                    if let Some(i) = self.idx(id) {
                        self.leave(i, Zone::Hand, false);
                        self.ext.last_bounced += 1;
                    }
                }
            }
            // "Choose two target creatures controlled by different players. Return those
            // creatures to their owners' hands" (Run Away Together): both chosen as it is
            // cast; the ones still legal return (CR 608.2b).
            Effect::Bounce(_) if super::compile::bounces_two_players_creatures(&text) => {
                let any = &*super::compile::ANY_CREATURE;
                let ids: Vec<u32> = if !self.ext.announcing && self.ext.stored_targets.is_some() {
                    let mut ids = self.take_stored_slot().unwrap_or_default();
                    let n = ids.len();
                    ids.retain(|&id| self.legal_now(ctx, any, id));
                    if ids.len() < n {
                        self.note(|| "    (a target is gone or no longer legal)".into());
                    }
                    ids
                } else {
                    let mut out: Vec<usize> = Vec::new();
                    for _ in 0..2 {
                        // (An opponent's best; then another opponent's, or our own cheapest.)
                        let taken = out.first().map(|&i| self.perms[i].ctrl);
                        let open = |g: &Self, i: &usize| Some(g.perms[*i].ctrl) != taken;
                        let mut theirs = self.candidates(ctx, any, true);
                        theirs.retain(|i| self.perms[*i].ctrl as usize != me && open(self, i));
                        let mut mine = self.candidates(ctx, any, false);
                        mine.retain(|i| self.perms[*i].ctrl as usize == me && open(self, i));
                        let by_value = |a: &usize, b: &usize| {
                            ai::perm_value(self, *a).total_cmp(&ai::perm_value(self, *b))
                        };
                        let bot = theirs
                            .iter()
                            .copied()
                            .max_by(by_value)
                            .or_else(|| mine.iter().copied().min_by(by_value));
                        theirs.extend(mine);
                        let pick = self.h_pick(
                            me,
                            &theirs,
                            "Return which creature to its owner's hand? (two, of different players)",
                            bot,
                            false,
                        );
                        let Some(i) = pick else { break };
                        out.push(i);
                    }
                    out.into_iter().map(|i| self.perms[i].id).collect()
                };
                if self.ext.announcing {
                    for id in ids {
                        self.perm_target(ctx, any, |g| g.idx(id));
                    }
                    return;
                }
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        self.leave(i, Zone::Hand, false);
                    }
                }
            }
            Effect::Bounce(t) => {
                let harmful = t.whose != Whose::Yours;
                // "Its owner puts it on their choice of the top or bottom of their library":
                // the owner takes the top, to draw it again.
                // "Second from the top or on the bottom" (Trickster's Stratagem): the owner
                // takes second from the top (drawn a turn later than the top).
                let second = text.contains("second from the top");
                let to = if text.contains("top or bottom") || text.contains("from the top") {
                    Zone::Library(true)
                } else {
                    Zone::Hand
                };
                // "Its owner may put it on top of their library. If they do, ~ deals 2
                // damage to them. If they didn't ..., on the bottom": the top (and the damage)
                // while they can spare the life.
                let top_for_damage = text.contains("may put it on top of their library");
                let mut n = 0;
                // "Return up to one other target permanent you control to its owner's hand"
                // (Mirkwood Nurturer): the bot picks a cheap permanent or nothing, never
                // its best.
                let cheap = to == Zone::Hand && bounce_picks_cheap(&text, t);
                // "Return all nonland permanents target player controls" (River's Rebuke):
                // the player, announced as it was cast (CR 601.2c), still in the game now.
                if super::compile::bounces_all_of_target_player(&text, t) {
                    let o = self.player_target(ctx, |g| {
                        if g.is_human(me) {
                            g.h_choose_opponent(me, 0, true)
                        } else {
                            ai::choose_opponent(g, me, 0)
                        }
                    });
                    let Some(o) = o else { return };
                    self.ext.one_player_pick = Some(o as u8);
                }
                let outer = std::mem::replace(&mut self.ext.own_pick, if cheap { 2 } else { 0 });
                let mut ids = self.choose(ctx, t, harmful);
                self.ext.one_player_pick = None;
                self.ext.own_pick = outer;
                // "Return all nonland permanents target player controls" (River's Rebuke): all
                // leave at once, so an Aura on a bounced creature goes too, not to the
                // graveyard - bounce what is attached to another chosen permanent first.
                if t.mass {
                    let chosen = ids.clone();
                    let on_chosen = |g: &Self, id: u32| {
                        g.idx(id)
                            .and_then(|i| g.perms[i].attached)
                            .is_some_and(|h| chosen.contains(&h))
                    };
                    let (first, rest): (Vec<u32>, Vec<u32>) =
                        ids.iter().partition(|&&id| on_chosen(self, id));
                    ids = first.into_iter().chain(rest).collect();
                }
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        if top_for_damage {
                            let o = self.perms[i].owner as usize;
                            let dmg = text
                                .split(" damage to them")
                                .next()
                                .and_then(|h| h.rsplit(' ').next())
                                .and_then(|d| d.parse::<i32>().ok())
                                .unwrap_or(2);
                            let top = self.players[o].life > 3 * dmg + 4;
                            self.leave(i, Zone::Library(top), false);
                            if top {
                                self.hurt_player(ctx, o, dmg);
                            }
                        } else {
                            let o = self.perms[i].owner as usize;
                            let card = self.perms[i].card.filter(|r| r.0 as usize == o);
                            self.leave(i, to, false);
                            // Put on top, then under the card that was on top.
                            let lib = &mut self.players[o].library;
                            if second
                                && lib.len() >= 2
                                && card.is_some_and(|r| lib.last() == Some(&r.1))
                            {
                                let k = lib.len();
                                lib.swap(k - 1, k - 2);
                            }
                        }
                        n += 1;
                    }
                }
                self.ext.last_bounced = n;
            }
            Effect::Lock { target, lasting } => {
                // Auras and Equipment do this through their static ability.
                if text.starts_with("enchanted") || text.starts_with("equipped") {
                    return;
                }
                // "Loses all abilities until end of turn" doesn't stop it attacking or blocking
                // (Flourishing Grapple): only what it's chosen for.
                let only_target = text.contains("loses all abilities until end of turn");
                // "Tap up to one target creature. It loses all abilities for as long as ~
                // remains on the battlefield" (The Wondrous Wasp): tapped once, and without
                // abilities until the source leaves - it still untaps, attacks and blocks.
                let blank_while_on = text
                    .contains("loses all abilities for as long as ~ remains on the battlefield");
                let src_on = ctx.src.filter(|&s| self.idx(s).is_some());
                // "When this Aura enters, tap enchanted creature. It becomes unprepared"
                // (Infinite Coursework): the creature it's on, with no targeting.
                if text.contains("tap enchanted creature") {
                    let host = self
                        .src_idx(ctx)
                        .and_then(|s| self.perms[s].attached)
                        .and_then(|h| self.idx(h));
                    if let Some(i) = host {
                        let id = self.perms[i].id;
                        if text.contains("becomes unprepared") {
                            self.perms[i].prepared = false;
                        }
                        if text.contains("remove all counters from it") {
                            let x = &mut self.perms[i];
                            x.counters = 0;
                            x.other_counters = 0;
                            x.hone = 0;
                            x.shield = 0;
                            x.stun = 0;
                            x.finality = false;
                            x.kw &= !x.kw_counters;
                            x.kw_counters = 0;
                        }
                        if !self.perms[i].tapped {
                            self.perms[i].tapped = true;
                            self.became_tapped(id);
                        }
                        self.last_targets = vec![id];
                    }
                    return;
                }
                // "Tap target creature an opponent controls. That creature can't become
                // untapped for as long as you control ~" (Spider-Woman, Secret Agent).
                let frozen_while =
                    text.contains("can't become untapped for as long as you control ~");
                for id in self.choose(ctx, target, true) {
                    let Some(i) = self.idx(id) else { continue };
                    if frozen_while {
                        if !self.perms[i].tapped {
                            self.perms[i].tapped = true;
                            self.became_tapped(id);
                        }
                        if let Some(src) = src_on {
                            let while_ts = self.stamp();
                            self.ext.while_on.push(WhileOn {
                                ts: while_ts,
                                src,
                                target: id,
                                what: WhileWhat::Frozen(me as u8),
                            });
                        }
                        continue;
                    }
                    if only_target {
                        // (It still attacks and blocks.)
                        let ts = self.stamp();
                        self.perms[i].temp_blank = true;
                        self.perms[i].temp_blank_ts = ts;
                        self.recalc();
                        continue;
                    }
                    if blank_while_on {
                        if text.contains("tap ") && !self.perms[i].tapped {
                            self.perms[i].tapped = true;
                            self.became_tapped(id);
                        }
                        if let Some(src) = src_on {
                            let while_ts = self.stamp();
                            self.ext.while_on.push(WhileOn {
                                ts: while_ts,
                                src,
                                target: id,
                                what: WhileWhat::NoAbilities,
                            });
                        }
                        self.recalc();
                        continue;
                    }
                    let x = &mut self.perms[i];
                    // "Tap enchanted creature and remove all counters from it".
                    // (Every kind: stun counters too, CR 122.1d.)
                    if text.contains("remove all counters from it") {
                        x.counters = 0;
                        x.other_counters = 0;
                        x.hone = 0;
                        x.shield = 0;
                        x.stun = 0;
                        x.finality = false;
                        x.kw &= !x.kw_counters;
                        x.kw_counters = 0;
                    }
                    if *lasting {
                        x.lock_effect = true;
                    } else {
                        let was = x.tapped;
                        x.tapped = true;
                        if text.contains("doesn't untap") || text.contains("don't untap") {
                            x.stun = x.stun.max(1);
                        }
                        if !was {
                            self.became_tapped(id);
                        }
                    }
                }
            }
            // "Each opponent chooses a permanent they control of each permanent type and
            // sacrifices the rest" (Liliana, Dreadhorde General): they keep their best of each.
            Effect::Edict { .. }
                if text.contains("of each permanent type and sacrifices the rest") =>
            {
                let mut all_gone: Vec<u32> = Vec::new();
                for o in self.opponents(me) {
                    let theirs: Vec<usize> = (0..self.perms.len())
                        .filter(|&i| self.perms[i].ctrl as usize == o)
                        .collect();
                    let mut keep: Vec<u32> = Vec::new();
                    for ty in [
                        T_ARTIFACT,
                        T_CREATURE,
                        T_ENCHANTMENT,
                        T_LAND,
                        T_PLANESWALKER,
                    ] {
                        let of_type: Vec<usize> = theirs
                            .iter()
                            .copied()
                            .filter(|&i| {
                                let x = &self.perms[i];
                                if ty == T_CREATURE {
                                    x.is_creature()
                                } else {
                                    x.is(ty)
                                }
                            })
                            .collect();
                        let kept = of_type.iter().copied().max_by(|&a, &b| {
                            ai::perm_value(self, a)
                                .partial_cmp(&ai::perm_value(self, b))
                                .unwrap()
                        });
                        // (The player at the table chooses what they keep.)
                        let kept = if of_type.len() > 1 {
                            self.h_pick(
                                o,
                                &of_type,
                                &format!(
                                    "Keep which {}? (the rest are sacrificed)",
                                    match ty {
                                        T_ARTIFACT => "artifact",
                                        T_CREATURE => "creature",
                                        T_ENCHANTMENT => "enchantment",
                                        T_LAND => "land",
                                        _ => "planeswalker",
                                    }
                                ),
                                kept,
                                false,
                            )
                        } else {
                            kept
                        };
                        if let Some(i) = kept {
                            keep.push(self.perms[i].id);
                        }
                    }
                    let gone: Vec<u32> = theirs
                        .iter()
                        .map(|&i| self.perms[i].id)
                        .filter(|id| !keep.contains(id))
                        .collect();
                    all_gone.extend(gone);
                }
                // (All at once: CR 603.10a.)
                self.sacrifice_all(&all_gone);
            }
            Effect::Edict { each_opponent } => {
                let mut victims: Vec<usize> = if *each_opponent {
                    self.opponents(me)
                } else if targets_one_player(ctx.text, e) {
                    // "Target opponent sacrifices a creature" (Crude Bent Blade): announced.
                    let o = self.player_target(ctx, |g| g.h_edict_victim(me, &ctx.card_restr));
                    if self.ext.announcing {
                        return;
                    }
                    o.into_iter().collect()
                } else {
                    self.h_edict_victim(me, &ctx.card_restr)
                        .into_iter()
                        .collect()
                };
                // "Each player sacrifices": you too.
                if text.contains("each player sacrifices") {
                    victims.insert(0, me);
                }
                // "Sacrifices two creatures".
                let n = text
                    .split("sacrifices ")
                    .nth(1)
                    .and_then(|r| r.split_whitespace().next())
                    .map(|w| match w {
                        "two" => 2,
                        "three" => 3,
                        _ => 1,
                    })
                    .unwrap_or(1);
                self.ext.you_sacrificed = false;
                self.ext.you_sacrificed_card = None;
                // Each player chooses, then all of them are sacrificed at the same time (CR
                // 603.10a): what was chosen is set aside while the next one is picked.
                let mut chosen: Vec<u32> = Vec::new();
                let mut aside: Vec<(usize, Perm)> = Vec::new();
                for o in victims {
                    let types = if text.contains("creature or planeswalker") {
                        T_CREATURE | T_PLANESWALKER
                    } else if text.contains("nonland permanent") {
                        T_NONLAND
                    } else if text.contains("a permanent") {
                        0xFFFF
                    } else {
                        T_CREATURE
                    };
                    for _ in 0..n {
                        if let Some(i) = self.h_sacrifice(o, types, &ctx.card_restr) {
                            if o == me {
                                let x = &self.perms[i];
                                self.ext.you_sacrificed_card = x
                                    .card
                                    .filter(|r| r.0 as usize == me && x.tok == Tok::None)
                                    .map(|r| r.1);
                            }
                            chosen.push(self.perms[i].id);
                            aside.push((i, self.perms.remove(i)));
                            self.ext.you_sacrificed |= o == me;
                        }
                    }
                }
                while let Some((i, x)) = aside.pop() {
                    self.perms.insert(i, x);
                }
                self.sacrifice_all(&chosen);
            }
            // "If you sacrificed a creature this way, create a 4/4 Beast" (Garruk, Veiled
            // Butcher): nothing when you had no creature to sacrifice.
            Effect::Tokens { .. }
                if text.contains("if you sacrificed a creature this way, create")
                    && !self.ext.you_sacrificed => {}
            // "For each opponent who didn't discard two nonland cards this way, you draw a
            // card" (Garruk, Veiled Butcher).
            Effect::Draw { you: true, .. }
                if text.contains(
                    "for each opponent who didn't discard two nonland cards this way",
                ) =>
            {
                let n = std::mem::take(&mut self.ext.short_discards).max(0);
                self.last_drawn = n;
                self.draw(me, n as u32);
            }
            // Countering happens when the spell is cast (see `ai::respond_to_spell`).
            Effect::CounterSpell => {}
            Effect::Draw { you: true, .. } | Effect::Loot if draw_then_discard(&text).is_some() => {
                // "Draw two cards, then discard a card", "draw three cards. Then discard two
                // cards unless ...": both halves (the reader keeps only the net card count).
                let (d, k) = draw_then_discard(&text).unwrap_or((1, 1));
                let d = if d < 0 {
                    self.x_value(ctx, &Amount { n: 3, x: true })
                } else {
                    d
                };
                self.draw(me, d.max(0) as u32);
                self.last_drawn = d;
                let mut skip = text.contains("unless you attacked this turn")
                    && self.players[me].attacked_this_turn;
                // "Then discard two cards unless you discard an artifact card" (Thirst for
                // Knowledge): one artifact card instead, when that loses less.
                if text.contains("unless you discard an artifact card") {
                    let pl = &self.players[me];
                    let worth = |h: usize| ai::card_worth(self, me, &pl.cards[pl.hand[h] as usize]);
                    let artifact = (0..pl.hand.len())
                        .filter(|&h| pl.cards[pl.hand[h] as usize].is(T_ARTIFACT))
                        .min_by(|&a, &b| worth(a).partial_cmp(&worth(b)).unwrap());
                    let mut all: Vec<f32> = (0..pl.hand.len()).map(worth).collect();
                    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let two: f32 = all.iter().take(k.max(0) as usize).sum();
                    let choice = artifact.filter(|&h| worth(h) <= two);
                    let choice = if self.is_human(me) {
                        let arts: Vec<usize> = (0..pl.hand.len())
                            .filter(|&h| pl.cards[pl.hand[h] as usize].is(T_ARTIFACT))
                            .collect();
                        self.h_hand_card(
                            me,
                            &arts,
                            "Discard an artifact card instead of two cards? (or none)",
                            choice,
                        )
                    } else {
                        choice
                    };
                    if let Some(h) = choice {
                        let c = self.players[me].hand.remove(h);
                        if self.log.is_some() {
                            let name = self.players[me].cards[c as usize].name.clone();
                            self.note(|| format!("  P{} discards {} (an artifact)", me, name));
                        }
                        self.put_discarded(me, c);
                        skip = true;
                    }
                }
                self.ext.nonland_discarded = 0;
                if !skip {
                    for _ in 0..k {
                        self.discard(me);
                    }
                }
            }
            // "Draw two cards. If your library has no cards in it, you win the game ... (If
            // you draw from an empty library this way, you still win the game.)" (Fblthp,
            // Impossibly Lost).
            Effect::Draw { amount, you: true }
                if text.contains("if your library has no cards in it, you win the game") =>
            {
                let n = self.x_value(ctx, amount).max(0);
                self.last_drawn = n;
                self.ext.no_deck_loss = true;
                self.draw(me, n as u32);
                self.ext.no_deck_loss = false;
                // (Not against "your opponents can't win the game".)
                let opps = self.opponents(me);
                if self.players[me].library.is_empty()
                    && !opps
                        .iter()
                        .any(|&o| self.players[o].alive && self.cant_lose(o))
                {
                    self.note(|| format!("P{} wins the game with an empty library", me));
                    for o in opps {
                        self.players[o].alive = false;
                    }
                }
            }
            // "Exile all the cards from your hand, then draw that many cards. Until the end
            // of your next turn, you may play cards exiled this way" (Hex Magic).
            // "You may put a Hero creature card with mana value 3 or less from your hand onto
            // the battlefield. If you don't, draw a card" (Origin of the Avengers).
            Effect::Draw { you: true, amount }
                if text.contains("from your hand onto the battlefield. if you don't, draw") =>
            {
                let what = text
                    .split("you may put a")
                    .nth(1)
                    .map(|r| r.trim_start_matches('n').trim_start())
                    .unwrap_or("");
                let sub = what.split(" creature card").next().unwrap_or("");
                let most = what
                    .split("with mana value ")
                    .nth(1)
                    .and_then(|r| r.split(' ').next())
                    .and_then(|n| n.parse::<i32>().ok())
                    .unwrap_or(i32::MAX);
                let pl = &self.players[me];
                let cands: Vec<usize> = (0..pl.hand.len())
                    .filter(|&h| {
                        let c = &pl.cards[pl.hand[h] as usize];
                        c.is(T_CREATURE) && c.has_subtype(sub) && c.mv as i32 <= most
                    })
                    .collect();
                let best = cands.iter().copied().max_by(|&a, &b| {
                    let v = |h: usize| pl.cards[pl.hand[h] as usize].value;
                    v(a).total_cmp(&v(b))
                });
                match self.h_hand_card(
                    me,
                    &cands,
                    "Put which card from your hand onto the battlefield? (or none: draw a card)",
                    best,
                ) {
                    Some(h) => {
                        let c = self.players[me].hand.remove(h);
                        self.enter_card(me, c, me, false);
                    }
                    None => {
                        let n = self.x_value(ctx, amount).max(0);
                        self.last_drawn = n;
                        self.draw(me, n as u32);
                    }
                }
            }
            Effect::Draw { you: true, .. }
                if text.contains("exile all the cards from your hand, then draw that many") =>
            {
                let hand = std::mem::take(&mut self.players[me].hand);
                let n = hand.len() as u32;
                let playable = text.contains("you may play cards exiled this way");
                let until = self.play_until(me, text.contains("end of your next turn"), false);
                for c in hand {
                    self.players[me].exile.push(c);
                    if playable {
                        self.players[me].playable.push(Playable {
                            card: (me as u8, c),
                            until,
                            own_turn: false,
                            pay_life: false,
                            needs_type: None,
                            free: false,
                            needs_src: None,
                        });
                    }
                }
                self.last_drawn = n as i32;
                self.draw(me, n);
            }
            Effect::Draw { amount, .. } if super::compile::draws_for_a_milled_player(&text) => {
                let all: Vec<usize> = (0..self.players.len())
                    .filter(|&o| self.players[o].alive && (o == me || !self.player_hexproof(o)))
                    .collect();
                let best = all.iter().copied().max_by_key(|&o| self.players[o].px.milled_turn);
                let o = self.player_target(ctx, |g| {
                    g.h_choose(
                        me,
                        "Draw for the cards put into whose graveyard this turn?",
                        || all.iter().map(|&o| format!("P{} ({} cards)", o, g.players[o].px.milled_turn)).collect(),
                        best.and_then(|b| all.iter().position(|&o| o == b)),
                        false,
                    )
                    .and_then(|k| all.get(k).copied())
                });
                if self.ext.announcing {
                    return;
                }
                let Some(o) = o else { return };
                self.ext.one_player_pick = Some(o as u8);
                let n = self.x_value(ctx, amount).max(0);
                self.ext.one_player_pick = None;
                self.last_drawn = n;
                self.draw(me, n as u32);
            }
            Effect::Draw { amount, you } => {
                // "Shuffle your graveyard into your library, draw X cards, ... and you have no
                // maximum hand size for the rest of the game" (Finale of Revelation).
                if text.contains("shuffle your graveyard into your library, draw ") {
                    self.apply_rule(ctx, "reshuffles the graveyard");
                }
                if text.contains("you have no maximum hand size for the rest of the game") {
                    self.players[me].px.no_max_hand = self.stamp();
                }
                let n = self.x_value(ctx, amount).max(0) as u32;
                self.last_drawn = n as i32;
                // "Draw a card. Until end of turn, Ms. Marvel gains "Ms. Marvel's base power is
                // equal to the number of cards in your hand."" (see `Game::recalc`).
                if text.contains("base power is equal to the number of cards in your hand") {
                    if let Some(id) = ctx.src.filter(|&id| self.idx(id).is_some()) {
                        if !self.ext.hand_power.contains(&id) {
                            self.ext.hand_power.push(id);
                        }
                    }
                }
                // "Destroy target creature. Its controller draws a card": the player whose
                // permanent the ability just hit.
                let theirs = [
                    "its controller draws",
                    "that player draws",
                    "their controller draws",
                ]
                .iter()
                .any(|w| text.contains(w));
                // "At the beginning of the upkeep of enchanted creature's controller, that
                // player draws a card" (Super Intelligence).
                if text.contains("of enchanted creature's controller, that player draws") {
                    let o = self
                        .src_perm(ctx)
                        .and_then(|s| s.attached)
                        .and_then(|id| self.idx(id))
                        .map(|i| self.perms[i].ctrl as usize);
                    if let Some(o) = o.filter(|&o| self.players[o].alive) {
                        self.draw(o, n);
                    }
                    return;
                }
                // "Destroy target creature. If it wasn't attacking, its controller draws a
                // card" (Prophesied End): no card for an attacker; otherwise its controller
                // draws, you included.
                if !*you && text.contains("if it wasn't attacking, its controller draws") {
                    let it = self
                        .last_targets
                        .first()
                        .and_then(|&id| self.idx(id))
                        .map(|i| self.perms[i].clone())
                        .or_else(|| {
                            self.last_left
                                .clone()
                                .filter(|x| self.last_targets.contains(&x.id))
                        });
                    if let Some(x) = it {
                        let o = x.ctrl as usize;
                        if !x.attacking && self.players[o].alive {
                            self.draw(o, n);
                        }
                    }
                    return;
                }
                if !*you && theirs && self.last_ctrl.is_some_and(|o| o as usize != me) {
                    let o = self.last_ctrl.unwrap_or(0) as usize;
                    if self.players[o].alive {
                        self.draw(o, n);
                    }
                } else if !*you
                    && (text.contains("each opponent draws")
                        || text.contains("target opponent draws"))
                {
                    // "If you do, each opponent draws a card" (Armor Wars).
                    let who: Vec<usize> = if text.contains("each opponent draws") {
                        self.opponents(me)
                    } else {
                        self.h_choose_opponent(me, 0, ctx.text.contains("target")).into_iter().collect()
                    };
                    for o in who {
                        self.draw(o, n);
                    }
                } else if text.contains("two target players each draw") {
                    // You and the opponent it helps least: two players, announced as it goes
                    // on the stack (S3a: one slot of both, `Game::player_target` twice), each
                    // drawing if still a legal target as it resolves (CR 608.2b).
                    if !self.ext.announcing && self.ext.stored_targets.is_some() {
                        let ids = self.take_stored_slot().unwrap_or_default();
                        for id in ids {
                            let now = subject_player(id)
                                .filter(|&o| self.players.get(o).is_some_and(|p| p.alive))
                                .filter(|&o| o == ctx.ctrl || !self.player_hexproof(o));
                            match now {
                                Some(o) => self.draw(o, n),
                                None => self.note(|| "    (its target is gone or no longer legal)".into()),
                            }
                        }
                        return;
                    }
                    let first = self.player_target(ctx, |_| Some(me));
                    let first = if self.ext.announcing { Some(me) } else { first };
                    let o = self.opponents(me).into_iter().min_by(|&a, &b| {
                        ai::threat(self, a)
                            .partial_cmp(&ai::threat(self, b))
                            .unwrap()
                    });
                    let other = self.h_opponent_or(me, o, "Which other player draws?", true);
                    let second = self.player_target(ctx, |_| other.filter(|&o| Some(o) != first));
                    if self.ext.announcing {
                        return;
                    }
                    for p in [first, second].into_iter().flatten() {
                        self.draw(p, n);
                    }
                } else if text.contains("each player may discard their hand and draw") {
                    // "Each player may discard their hand and draw seven cards" (the parser
                    // reads "draw" there as yours).
                    for p in 0..self.players.len() {
                        if self.players[p].alive && self.ext.wheel_declined & (1 << p) == 0 {
                            self.draw(p, n);
                        }
                    }
                } else if !*you
                    && text.contains("that player draws")
                    && text.starts_with("at the beginning of each player's")
                {
                    // Dictate of Kruphix: the player whose draw step it is.
                    let a = self.active;
                    self.draw(a, n);
                } else if targets_one_player(ctx.text, e) || super::compile::draws_and_loses(ctx.text) {
                    // "Target player draws N cards" (Super-Skrull): the bot names itself.
                    let o = self.player_target(ctx, |_| Some(me));
                    if self.ext.announcing {
                        return;
                    }
                    if let Some(o) = o {
                        self.draw(o, n);
                    }
                } else if *you || !text.contains("target player") && !text.contains("each player") {
                    self.draw(me, n);
                } else if text.contains("each player") {
                    for p in 0..self.players.len() {
                        if self.players[p].alive {
                            self.draw(p, n);
                        }
                    }
                } else {
                    self.draw(me, n);
                }
            }
            // Rummage: "discard a card, then draw a card" (Hawkeye's Boomerang) - the
            // discard first (the new card can't be the one discarded; an empty hand still
            // draws).
            Effect::Loot
                if text.contains("discard a card, then draw a card")
                    && !text.contains("connive")
                    && !text.contains("recruit") =>
            {
                self.discard(me);
                self.draw(me, 1);
                self.last_drawn = 1;
            }
            Effect::Loot => {
                let connive = text.contains(" connive");
                self.ext.connive_nonland = false;
                // "Then up to one target creature you control connives" (Trickster's
                // Stratagem): announced as it is cast; with none, or none left, no connive.
                let mut conniver = None;
                if super::compile::tucks_and_connives(&text) {
                    let own = &*super::compile::OWN_CREATURE;
                    let pick = self.perm_target(ctx, own, |g| {
                        let mine = g.candidates(ctx, own, false);
                        let bot = ai::choose_friends(g, me, &mine, 1).first().copied();
                        g.h_pick(me, &mine, "Which creature connives? (or none)", bot, true)
                    });
                    let Some(i) = pick else { return };
                    conniver = Some(self.perms[i].id);
                }
                // "Then up to one target creature you control connives" with no creature to
                // choose: nothing connives (CR 702.157).
                if connive {
                    let clause = text
                        .split(". ")
                        .find(|s| s.contains(" connive"))
                        .unwrap_or(&text);
                    if clause.contains("target ")
                        && !self
                            .perms
                            .iter()
                            .any(|x| x.ctrl as usize == me && x.is_creature())
                    {
                        return;
                    }
                }
                // "If a creature you control would connive, instead you draw a card, then that
                // creature connives" (Leader).
                if connive
                    && self.controls_static(me, None, |t| {
                        has!(t, "would connive, instead you draw a card")
                    })
                {
                    self.draw(me, 1);
                }
                self.draw(me, 1);
                let before = self.players[me].graveyard.len();
                self.discard(me);
                // Connive: the +1/+1 counter only for a nonland card discarded.
                if connive {
                    let pl = &self.players[me];
                    self.ext.connive_nonland = pl
                        .graveyard
                        .get(before)
                        .or(pl.exile.last().filter(|_| pl.graveyard.len() == before))
                        .is_some_and(|&c| !pl.cards[c as usize].is(T_LAND));
                }
                if let Some(i) = conniver.and_then(|id| self.idx(id)) {
                    if self.ext.connive_nonland {
                        self.add_counters(i, 1);
                    }
                }
                // Recruit: a nonland card discarded makes a 1/1 Human Soldier.
                if text.contains("recruit") {
                    if let Some(&c) = self.players[me].graveyard.get(before) {
                        if !self.players[me].cards[c as usize].is(T_LAND) {
                            if let Some(i) = self.make_token(
                                me,
                                1,
                                1,
                                0,
                                vec!["human".into(), "soldier".into()],
                            ) {
                                // (A white one.)
                                self.perms[i].colors = 1;
                                self.after_enter(i);
                            }
                        }
                    }
                }
            }
            // "Each player discards their hand, then draws seven": the hand rule did it.
            Effect::Discard { .. }
                if text.contains("each player discards their hand")
                    || text.contains("each player may discard their hand") => {}
            // "Choose target opponent and up to one target creature they control" (Cloak and
            // Dagger): both announced in one slot.
            Effect::Discard { opponents: true }
                if super::compile::picks_an_opponent_and_a_creature(&text)
                    && (self.ext.announcing || self.ext.stored_targets.is_some()) =>
            {
                if self.ext.announcing {
                    self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true));
                    // (Whom it aims at now: Bolt Bend may have moved it.)
                    let Some(o) = self.ext.announce_out.first().and_then(|&id| subject_player(id)) else {
                        return;
                    };
                    let any = &*super::compile::ANY_CREATURE;
                    self.perm_target(ctx, any, |g| {
                        let cands: Vec<usize> = g
                            .candidates(ctx, any, true)
                            .into_iter()
                            .filter(|&i| g.perms[i].ctrl as usize == o)
                            .collect();
                        let bot = ai::choose_victims(g, me, &cands, 1).first().copied();
                        g.h_pick(me, &cands, "Which creature of theirs? (or none)", bot, true)
                    });
                    return;
                }
                let ids = self.take_stored_slot().unwrap_or_default();
                let Some(named) = ids.first().and_then(|&id| subject_player(id)) else {
                    return;
                };
                let any = &*super::compile::ANY_CREATURE;
                let chosen = ids.get(1).copied().filter(|&id| {
                    self.legal_now(ctx, any, id)
                        && self.idx(id).is_some_and(|i| self.perms[i].ctrl as usize == named)
                });
                if self.players[named].alive && !self.player_hexproof(named) {
                    self.ext.chosen_creature = Some(chosen);
                    self.reveal_and_take(ctx, named);
                    self.ext.chosen_creature = None;
                } else if let Some(i) = chosen.and_then(|id| self.idx(id)) {
                    // (The player no longer legal: no hand to see, the creature still may go,
                    // CR 608.2b.)
                    let pick = self.h_pick(me, &[i], "Exile the creature? (or none)", Some(i), true);
                    if let Some(i) = pick {
                        self.exile_held(ctx, i);
                    }
                }
            }
            Effect::Discard { opponents } => {
                if *opponents {
                    let mut victims: Vec<usize> =
                        if text.contains("each opponent") || text.contains("each player") {
                            self.opponents(me)
                        } else if targets_one_player(ctx.text, e)
                            // (Stinging Vitriol: the player it just damaged.)
                            || super::compile::hurts_then_picks_a_card(ctx.text)
                                && self.ext.stored_targets.is_some()
                        {
                            // "Target opponent discards two cards" (HYDRA Infiltration).
                            let o = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true));
                            if self.ext.announcing {
                                return;
                            }
                            o.into_iter().collect()
                        } else {
                            self.h_choose_opponent(me, 0, ctx.text.contains("target")).into_iter().collect()
                        };
                    // "Each player discards ...": you too.
                    if text.contains("each player discards") {
                        victims.insert(0, me);
                    }
                    let whole_hand =
                        text.contains("discards their hand") || text.contains("discard their hand");
                    // "Discards two cards".
                    let times = if text.contains("discards two") {
                        2
                    } else if text.contains("discards three") {
                        3
                    } else {
                        1
                    };
                    self.ext.short_discards = 0;
                    // (An opponent's spell or ability makes them discard: Wilt-Leaf Liege.)
                    let outer_by = self.ext.discard_by.replace(me as u8);
                    let victims: Vec<usize> = victims.into_iter().collect();
                    for &o in &victims {
                        let nonland = |g: &Game, o: usize| {
                            let pl = &g.players[o];
                            pl.hand
                                .iter()
                                .filter(|&&c| !pl.cards[c as usize].is(T_LAND))
                                .count()
                        };
                        let before = nonland(self, o);
                        if whole_hand {
                            // Card by card: each is a discard (Myojin of Night's Reach).
                            let hand = std::mem::take(&mut self.players[o].hand);
                            for c in hand {
                                self.put_discarded(o, c);
                            }
                        } else if times > 1 {
                            for _ in 0..times.min(self.players[o].hand.len()) {
                                self.discard(o);
                            }
                            if o != me && before.saturating_sub(nonland(self, o)) < 2 {
                                self.ext.short_discards += 1;
                            }
                        } else if text.contains("reveal") || text.contains("you choose") {
                            self.reveal_and_take(ctx, o);
                        } else {
                            self.discard(o);
                        }
                    }
                    self.ext.discard_by = outer_by;
                } else {
                    self.discard(me);
                }
            }
            // "Whenever a player loses life, that player mills that many cards" (The Master of
            // Lake-town): the player who lost it, the life lost.
            Effect::Mill { amount } if text.contains("that player mills") => {
                let n = self.x_value(ctx, amount);
                if let Some(o) = ctx.about.filter(|&o| self.players[o].alive) {
                    self.mill(o, n);
                }
            }
            Effect::Mill { amount } => {
                let n = self.x_value(ctx, amount);
                let theirs = text.contains("opponent")
                    || text.contains("target player")
                    || text.contains("each player");
                // Creature cards in all graveyards before, to count those milled.
                let creature_cards = |g: &Game| -> i32 {
                    g.players
                        .iter()
                        .map(|pl| {
                            pl.graveyard
                                .iter()
                                .filter(|&&c| pl.cards[c as usize].is(T_CREATURE))
                                .count() as i32
                        })
                        .sum()
                };
                let before = creature_cards(self);
                if theirs {
                    let victims: Vec<usize> = if text.contains("each player mills") {
                        (0..self.players.len())
                            .filter(|&o| self.players[o].alive)
                            .collect()
                    } else if text.contains("each opponent mills") {
                        self.opponents(me)
                    } else if targets_one_player(ctx.text, e) {
                        let o = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true));
                        if self.ext.announcing {
                            return;
                        }
                        o.into_iter().collect()
                    } else {
                        self.h_choose_opponent(me, 0, ctx.text.contains("target")).into_iter().collect()
                    };
                    for o in victims {
                        self.mill(o, n);
                    }
                } else {
                    self.mill(me, n);
                }
                self.ext.milled_creatures = (creature_cards(self) - before).max(0);
            }
            // "Look at the top three cards of your library. You may put one of those cards back
            // on top of your library. Put the rest into your graveyard" (Gutless Plunderer).
            Effect::Scry(_) if text.contains("one of those cards back on top") => {
                let n =
                    word_number(text.split("look at the top ").nth(1).unwrap_or("")).unwrap_or(3);
                let k = self.players[me].library.len().saturating_sub(n);
                let mut cards = self.players[me].library.split_off(k);
                let best = (0..cards.len()).max_by(|&a, &b| {
                    let va = ai::card_worth(self, me, &self.players[me].cards[cards[a] as usize]);
                    let vb = ai::card_worth(self, me, &self.players[me].cards[cards[b] as usize]);
                    va.partial_cmp(&vb).unwrap()
                });
                let best = self.h_choose(
                    me,
                    "Put which card back on top of your library? (or none)",
                    || {
                        cards
                            .iter()
                            .map(|&c| self.players[me].cards[c as usize].name.clone())
                            .collect()
                    },
                    best,
                    true,
                );
                let top = best.map(|j| cards.remove(j));
                for c in cards {
                    self.put_in_graveyard(me, c);
                }
                self.players[me].library.extend(top);
            }
            Effect::Scry(n) => {
                let k = self.x_value(ctx, n).max(1) as usize;
                let before = self.players[me].graveyard.len();
                // "Surveil 1. If you put a noncreature, nonland card into your graveyard this
                // way, put that card into your hand" (Chandra, Chill of Compliance): such a
                // card on top is put into the graveyard, and so into the hand.
                let to_hand = text.contains(
                    "if you put a noncreature, nonland card into your graveyard this way, put that card into your hand",
                );
                let wanted = |c: &SimCard| !c.is(T_CREATURE | T_LAND);
                if to_hand && !self.is_human(me) {
                    let pl = &mut self.players[me];
                    if pl
                        .library
                        .last()
                        .is_some_and(|&c| wanted(&pl.cards[c as usize]))
                    {
                        let c = pl.library.pop().unwrap_or(0);
                        pl.hand.push(c);
                        return;
                    }
                }
                self.h_scry(me, k, text.contains("surveil"));
                if to_hand {
                    let pl = &mut self.players[me];
                    let mut k = before;
                    while k < pl.graveyard.len() {
                        let c = pl.graveyard[k];
                        if wanted(&pl.cards[c as usize]) {
                            pl.graveyard.remove(k);
                            pl.hand.push(c);
                        } else {
                            k += 1;
                        }
                    }
                }
                // "If you put a card with mana value less than or equal to the amount of
                // life you gained this turn into your graveyard this way, put that card
                // into your hand" (Enlightened Confidant).
                if text.contains("less than or equal to the amount of life you gained this turn into your graveyard this way, put that card into your hand")
                {
                    let pl = &mut self.players[me];
                    let gained = pl.life_gained_turn;
                    let mut k = before;
                    while k < pl.graveyard.len() {
                        let c = pl.graveyard[k];
                        if (pl.cards[c as usize].mv as i32) <= gained {
                            pl.graveyard.remove(k);
                            pl.hand.push(c);
                        } else {
                            k += 1;
                        }
                    }
                }
            }
            // Recruit's Human Soldier comes from the discard (`Loot`), not on its own.
            Effect::Tokens { .. } if text.contains("recruit") && !text.contains("create") => {}
            Effect::Tokens {
                amount,
                power,
                toughness,
                keywords,
            } => {
                // "A number of Goblins equal to the amount of excess damage dealt this way".
                let mut n = if text.contains("tokens equal to the amount of excess damage") {
                    self.last_excess.max(0)
                } else if text.contains("for each creature card put into a graveyard this way") {
                    // (Dread Summons: the creature cards actually milled.)
                    self.ext.milled_creatures.max(0)
                } else {
                    self.x_value(ctx, amount).max(0)
                };
                let kw = keyword_bits(keywords);
                let subs = token_subtypes(&text);
                let colors = token_colors(&text);
                // "At the beginning of the next upkeep, create a 4/4 Bird ...".
                if text.contains("at the beginning of the next upkeep, create") {
                    if n > 0 {
                        self.ext.delayed.push(Delayed::Tokens {
                            phase: Phase::Upkeep,
                            ctrl: me as u8,
                            n: n.min(20) as u8,
                            p: *power as i8,
                            t: *toughness as i8,
                            kw,
                            subtypes: subs,
                            colors,
                        });
                    }
                    return;
                }
                n = self.tokens_made(me, n, true);
                n = self.mbc_tokens(me, n, &Tok::Creature);
                let mut made = Vec::new();
                let artifact = text.contains("artifact creature token");
                // Verdant Kraken's Forest Tentacles: lands too, that tap for mana (`sources`).
                let land = text.contains("land creature token");
                // Abilities in quotes, a name ("Zabu, a legendary ... token"): the card's token.
                let quoted = ctx
                    .card_ref
                    .filter(|_| text.contains("\"") || text.contains(", a legendary "))
                    .filter(|&r| self.card(r).token.is_some());
                // Draconic Visitor's Dragons, Divine Visitation's Angels.
                let dragons = self.tokens_become(me, artifact, true);
                // (A cap on runaway counts; "X is your life total" - Ajani, Caller of the
                // Pride - is a real 30 or 40.)
                let cap = if text.contains("x is your life total") {
                    60
                } else {
                    20
                };
                for _ in 0..n.min(cap) {
                    if let Some((p, t, kw, subs, colors)) = dragons.clone() {
                        let Some(i) = self.make_token(me, p, t, kw, subs) else {
                            break;
                        };
                        self.perms[i].colors = colors;
                        made.push(self.perms[i].id);
                        self.after_enter(i);
                        continue;
                    }
                    let Some(i) = self.make_token(me, *power, *toughness, kw, subs.clone()) else {
                        break;
                    };
                    self.perms[i].colors = colors;
                    if artifact {
                        self.perms[i].types |= T_ARTIFACT;
                    }
                    if land {
                        self.perms[i].types |= T_LAND;
                    }
                    if let Some(r) = quoted {
                        let t = self
                            .card(r)
                            .token
                            .as_deref()
                            .map_or((0, 0), |t| (t.kw, t.types));
                        let x = &mut self.perms[i];
                        x.tok_src = Some(r);
                        x.kw |= t.0;
                        x.types |= t.1 & T_LEGENDARY;
                    }
                    made.push(self.perms[i].id);
                    if text.contains("tapped and attacking")
                        || text.contains("create a tapped ")
                        || text.contains("tapped")
                            && text.contains("token")
                            && text.contains("enters tapped")
                    {
                        self.perms[i].tapped = true;
                    }
                    if text.contains("tapped and attacking") && self.in_combat {
                        self.perms[i].attacking = true;
                    }
                    self.after_enter(i);
                }
                // "Create two Goblins. They gain haste."
                if !made.is_empty() {
                    self.ext.last_tokens = made.clone();
                    self.last_targets = made;
                }
            }
            Effect::ItemTokens { amount, kind } if kind == "copy" => {
                // "For each creature ..., create a token that's a copy of that creature": one
                // copy of each.
                let n = if text.contains("for each") {
                    1
                } else {
                    self.x_value(ctx, amount).max(1)
                };
                self.token_copies(ctx, n);
            }
            Effect::ItemTokens { amount, kind } => {
                let n = self.x_value(ctx, amount).max(0);
                // "Gift a Treasure": the opponent gets the gift; its bonus is checked as a condition.
                // "Destroy target permanent. They create a Treasure token" (Vraska): theirs.
                let to = if text.contains("target player investigates") {
                    // (Panther Pounce: the bot's Clue is its own. Gone or no longer legal,
                    // nobody investigates, CR 608.2b.)
                    match self.player_target(ctx, |_| Some(me)) {
                        Some(o) => o,
                        None => return,
                    }
                } else if text.contains("gift") {
                    self.h_choose_opponent(me, 0, false).unwrap_or(me)
                } else if text.contains(". they create a") {
                    self.last_left
                        .as_ref()
                        .map(|x| x.ctrl as usize)
                        .filter(|&o| o != me && self.players[o].alive)
                        .unwrap_or(me)
                } else {
                    me
                };
                // (Noncreature tokens: Parallel Lives doesn't double them.)
                let n = self.tokens_made(to, n, false);
                // An Equipment token's bonus: "with 'Equipped creature gets +1/+2'".
                let kind = if kind == "equipment" {
                    let pt = text
                        .split("equipped creature gets ")
                        .nth(1)
                        .and_then(|r| r.split(['"', ' ', '.']).next())
                        .unwrap_or("+1/+0");
                    format!("equipment {}", pt)
                } else {
                    kind.clone()
                };
                // "Create X tapped Treasure tokens" (Smaug, Long-Bodied Grey Dog): they can't
                // be tapped for mana until their controller's next untap step.
                let tapped = text.contains(&format!("tapped {}", kind));
                let mut made = Vec::new();
                let tok = match kind.as_str() {
                    "food" => Tok::Food,
                    "blood" => Tok::Blood,
                    "map" => Tok::Map,
                    "clue" => Tok::Clue,
                    _ => Tok::Other,
                };
                let n = self.mbc_tokens(to, n, &tok);
                for _ in 0..n.min(10) {
                    made.extend(self.make_item_tapped(to, &kind, tapped));
                }
                // "... named Sturdy Shield ... Attach it to ~" (U.S.Agent).
                if kind.starts_with("equipment") && text.contains("attach it to ~") {
                    if let (Some(&e), Some(s)) = (made.first(), ctx.src) {
                        if let (Some(i), Some(_)) = (self.idx(e), self.idx(s)) {
                            self.attach_to(i, s);
                        }
                    }
                }
            }
            // "That player exiles cards from the top of their library until they exile a
            // nonland card. You may put a +1/+1 counter on ~. If you don't, you may cast the
            // exiled nonland card ... mana of any type" (Black Widow).
            Effect::PlusCounters { .. }
                if text.contains("if you don't, you may cast the exiled nonland card") =>
            {
                let hit = self.src_perm(ctx).map_or(0, |s| s.hit_turn);
                let o = (0..self.players.len())
                    .find(|&o| hit & (1 << o.min(7)) != 0 && o != me && self.players[o].alive)
                    .or_else(|| self.h_choose_opponent(me, 0, ctx.text.contains("target")));
                let mut cast = false;
                let mut declined = false;
                if let Some(o) = o {
                    while let Some(c) = self.players[o].library.pop() {
                        let r = (o as u8, c);
                        if self.card(r).is(T_LAND) {
                            self.players[o].exile.push(c);
                            continue;
                        }
                        let mv = self.card(r).mv as u32;
                        let bot = self.worth_free_cast(me, r)
                            && self.free_cast_useful(me, r)
                            && self.card(r).value > 2.5
                            && self.can_pay(me, &Mana::generic(mv));
                        // (The player at the table: the counter, the spell or neither.)
                        let take = if self.is_human(me) {
                            let mut options = vec!["Put a +1/+1 counter on her".to_string()];
                            if self.free_cast_legal(me, r) && self.can_pay(me, &Mana::generic(mv))
                            {
                                options.push(format!("Cast {} ({} mana)", self.card(r).name, mv));
                            }
                            let pick = self.h_choose(
                                me,
                                "Which one? (or neither)",
                                || options,
                                Some(bot as usize),
                                true,
                            );
                            declined = pick.is_none();
                            pick == Some(1)
                        } else {
                            bot
                        };
                        if take {
                            self.pay(me, &Mana::generic(mv));
                            self.cast_foreign(me, r, false);
                            cast = true;
                        } else {
                            self.players[o].exile.push(c);
                        }
                        break;
                    }
                }
                if !cast && !declined {
                    if let Some(i) = self.src_idx(ctx) {
                        self.add_counters(i, 1);
                    }
                }
            }
            // Connive's counter: only if a nonland card was discarded (see `Effect::Loot`).
            Effect::PlusCounters { .. }
                if text.contains(" connive")
                    && !text.contains("+1/+1 counter")
                    && !self.ext.connive_nonland => {}
            // "Create two ... tokens. If this spell was cast from a graveyard, put a +1/+1
            // counter on each of them for every three cards in your graveyard" (Recursive
            // Recruitment): the tokens just made.
            Effect::PlusCounters { .. }
                if text.contains(
                    "counter on each of them for every three cards in your graveyard",
                ) =>
            {
                let n = (self.players[me].graveyard.len() / 3) as i32;
                for id in self.ext.last_tokens.clone() {
                    if let (Some(i), true) = (self.idx(id), n > 0) {
                        self.add_counters(i, n);
                    }
                }
            }
            // "Distribute three +1/+1 counters among one, two, or three target creatures"
            // (Biogenic Upgrade): the bot's best creature gets them all. The share of a target
            // no longer legal goes nowhere (CR 608.2d).
            Effect::PlusCounters { amount, to } if super::compile::distributes_counters(&text) => {
                let any = &*super::compile::ANY_CREATURE;
                let division = self.ext.stored_targets.as_ref().map(|a| a.division.clone());
                let plan: Vec<(u32, i32)> = if let Some(ids) = self.take_stored_slot() {
                    ids.into_iter().zip(division.unwrap_or_default()).collect()
                } else {
                    let own = self.candidates(ctx, to, false);
                    let best = ai::choose_friends(self, me, &own, 1);
                    let bot: Vec<(u32, i32)> = best.iter().map(|&i| (self.perms[i].id, amount.n)).collect();
                    // (The player at the table may also choose any other legal target.)
                    let more = self.other_legal_targets(ctx, any, &own);
                    let all: Vec<u32> = own.iter().chain(&more).map(|&i| self.perms[i].id).collect();
                    self.h_divide(me, &all, amount.n, "+1/+1 counters", 1, 3, bot)
                };
                if self.ext.announcing {
                    for (id, k) in plan {
                        let before = self.ext.announce_out.len();
                        self.perm_target(ctx, any, |g| g.idx(id));
                        if self.ext.announce_out.len() > before {
                            self.ext.announce_division.push(k);
                        }
                    }
                    return;
                }
                for (id, k) in plan {
                    match self.idx(id).filter(|_| self.legal_now(ctx, any, id)) {
                        Some(i) => self.add_counters(i, k),
                        None => self.note(|| "    (its target is gone or no longer legal)".into()),
                    }
                }
            }
            Effect::PlusCounters { amount, to } => {
                let n = self.x_value(ctx, amount);
                // (Trickster's Stratagem: `Effect::Loot` put it on the creature that connived.)
                if super::compile::tucks_and_connives(&text) {
                    return;
                }
                // "Each creature target player controls" (Twisted Fates): ourselves.
                if super::compile::destroys_and_grows_a_team(&text)
                    && self.player_target(ctx, |_| Some(me)).is_none()
                {
                    return;
                }
                if to.mass {
                    // "If this spell was cast from a graveyard, also put a +1/+1 counter on
                    // each other creature you control" (Moment of Glory): other than the
                    // creature the spell targeted.
                    let also = text.contains("also put a +1/+1 counter on each other creature");
                    let first = self.ext.prev_targets.clone();
                    for id in self.choose(ctx, to, false) {
                        if also && first.contains(&id) {
                            continue;
                        }
                        if let Some(i) = self.idx(id) {
                            self.add_counters(i, n);
                        }
                    }
                } else {
                    // "Put a +1/+1 counter on it if it's a creature" (Teyo).
                    let creature_only = text.contains("+1/+1 counter on it if it's a creature");
                    for id in self.pick(ctx, to, false) {
                        if let Some(i) = self.idx(id) {
                            if creature_only && !self.perms[i].is_creature() {
                                continue;
                            }
                            self.add_counters(i, n);
                        }
                    }
                }
            }
            Effect::Pump {
                power,
                toughness,
                to,
                until_eot,
            } => {
                let harmful = *power < 0 && to.whose != Whose::Yours;
                let ids = self.pick(ctx, to, harmful);
                // "+X/+0 where X is ...", "+1/+1 for each ..." (the reader's typical 3 per
                // unit becomes the real count).
                let (mut power, mut toughness) = (*power, *toughness);
                let x = || self.x_value(ctx, &Amount { n: 3, x: true });
                if text.contains("+x/") || text.contains("/+x") {
                    let k = x();
                    if text.contains("+x/") {
                        power = k;
                    }
                    if text.contains("/+x") {
                        toughness = k;
                    }
                } else if let Some(k) = text
                    .split("for each ")
                    .nth(1)
                    .and_then(|r| self.count_of(me, ctx.src, r))
                {
                    power = power / 3 * k;
                    toughness = toughness / 3 * k;
                }
                let double = text.contains("double target creature's power")
                    || text.contains("double its power");
                // "... and must be blocked this turn if able" (Joraga Invocation).
                if text.contains("must be blocked this turn if able") {
                    for &id in &ids {
                        if !self.ext.must_be_blocked.contains(&id) {
                            self.ext.must_be_blocked.push(id);
                        }
                    }
                }
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    let (power, toughness) = if double {
                        // "Double its power (and toughness)": +its current power.
                        let x = &self.perms[i];
                        (
                            x.p.max(0) as i32,
                            if text.contains("power and toughness") {
                                x.t.max(0) as i32
                            } else {
                                0
                            },
                        )
                    } else {
                        (power, toughness)
                    };
                    if *until_eot || ctx.until_eot {
                        self.perms[i].temp_p = stat_add(self.perms[i].temp_p, power as i32);
                        self.perms[i].temp_t = stat_add(self.perms[i].temp_t, toughness as i32);
                    } else if text.contains("until your next turn") {
                        // "Get +1/+1 until your next turn": until its controller's next turn.
                        self.until_next_turn(i, stat(power), stat(toughness), me);
                    } else {
                        // A one-off lasting buff: like counters.
                        self.perms[i].base_p = stat_add(self.perms[i].base_p, power as i32);
                        self.perms[i].base_t = stat_add(self.perms[i].base_t, toughness as i32);
                    }
                }
            }
            // "Choose another target creature. If that creature has haste and ~ doesn't, put a
            // haste counter on ~. Do the same for flying, first strike, ..." (Super-Adaptoid):
            // the keyword counters it copies (`Effect::OtherCounters`).
            Effect::Grant { .. } if text.contains("do the same for") => {}
            // "Put a trample counter on target creature": the counter gives it
            // (`Effect::OtherCounters`).
            Effect::Grant { keywords, .. }
                if keywords.len() == 1 && text.contains(&format!("{} counter on", keywords[0])) => {
            }
            Effect::OtherCounters(_) if text.contains("do the same for") => {
                let Some(s) = self.src_idx(ctx) else { return };
                let mut list: Vec<String> = text
                    .split("do the same for ")
                    .nth(1)
                    .unwrap_or("")
                    .trim_end_matches('.')
                    .replace(" and ", ", ")
                    .split(", ")
                    .map(|w| w.trim().to_string())
                    .filter(|w| !w.is_empty())
                    .collect();
                list.push("haste".into());
                let bits = keyword_bits(&list);
                let sid = self.perms[s].id;
                // The creature with the most keywords it lacks.
                let mine = self.perms[s].kw;
                let cands: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| self.perms[i].is_creature() && self.perms[i].id != sid)
                    // (A target: shroud is anyone's, hexproof an opponent's; and, as for
                    // any bot target, not an opponent's ward it can't pay: `candidates`.)
                    .filter(|&i| {
                        let x = &self.perms[i];
                        !x.has(SHROUD)
                            && (x.ctrl as usize == me
                                || !x.has(HEXPROOF) && self.ward_payable(me, x))
                    })
                    .collect();
                // The most keywords it lacks; on a tie, one with no ward to pay.
                let warded = |x: &Perm| {
                    x.ctrl as usize != me
                        && (x.ward > 0
                            || x.card.is_some_and(|r| self.card(r).ward_cost != Default::default()))
                };
                let pick = cands.iter().copied().max_by_key(|&i| {
                    let x = &self.perms[i];
                    ((x.eff_kw & bits & !mine).count_ones(), !warded(x))
                });
                // (A target, chosen as the ability goes on the stack: `keyword_source`.)
                let pick = self.keyword_source(ctx, |g| {
                    g.h_pick(me, &cands, "Copy the keywords of which creature?", pick, false)
                });
                if self.ext.announcing {
                    return;
                }
                let Some(s) = self.src_idx(ctx) else { return };
                let mine = self.perms[s].kw;
                if let Some(i) = pick {
                    let gained = self.perms[i].eff_kw & bits & !mine;
                    self.perms[s].kw |= gained;
                }
            }
            Effect::Grant {
                keywords,
                to,
                until_eot,
            } => {
                // "Gains your choice of trample, hexproof, or haste": one of them.
                let bits = if text.contains("your choice of") {
                    let one = self.h_choose(
                        me,
                        "It gains which one?",
                        || keywords.iter().map(|k| k.to_string()).collect(),
                        (!keywords.is_empty()).then_some(0),
                        false,
                    );
                    one.and_then(|k| keywords.get(k))
                        .map_or(0, |k| keyword_bits(std::slice::from_ref(k)))
                } else {
                    keyword_bits(keywords)
                };
                // "... gains hexproof for as long as ~ remains on the battlefield" (Old Fat
                // Spider Can't See Me): lost again when the source leaves.
                let while_on = text.contains("for as long as ~ remains on the battlefield");
                let src = ctx.src.filter(|&s| self.idx(s).is_some());
                if while_on && src.is_none() {
                    return;
                }
                // "Untap target attacking creature. It can't be blocked this turn" (Kiora of
                // Salt and Sand): "it" is the target just chosen, not the source.
                let it_is_target = to.kind == Kind::It
                    && self.targeted
                    && !self.last_targets.is_empty()
                    && text
                        .split(". it can't be blocked")
                        .next()
                        .filter(|h| h.len() < text.len())
                        .and_then(|h| h.rsplit(". ").next())
                        .is_some_and(|prev| prev.contains("target "));
                // "Any number of target creatures you control" (Divine Resilience, kicked).
                let any_number = super::compile::protects_any_number(&text);
                if any_number && self.ext.announcing {
                    let own = &*super::compile::OWN_CREATURE;
                    let all = self.candidates(ctx, own, false);
                    let picks = self.h_pick_n(me, &all, "Which creatures are protected?", &all, 0, all.len());
                    let ids: Vec<u32> = picks.iter().map(|&i| self.perms[i].id).collect();
                    for id in ids {
                        self.perm_target(ctx, own, |g| g.idx(id));
                    }
                    return;
                }
                let ids = if it_is_target {
                    self.last_targets.clone()
                } else if any_number && self.ext.stored_targets.is_some() {
                    let mut ids = self.take_stored_slot().unwrap_or_default();
                    ids.retain(|&id| self.legal_now(ctx, &super::compile::OWN_CREATURE, id));
                    ids
                } else {
                    self.pick(ctx, to, false)
                };
                // 'Gains flying and "When this creature deals combat damage, sacrifice it"'
                // (Dropkick Bomber): sacrificed after it deals combat damage this turn.
                let sac_after = text.contains("\"when ~ deals combat damage, sacrifice it.\"");
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    if sac_after && !self.ext.sac_on_combat_damage.contains(&id) {
                        self.ext.sac_on_combat_damage.push(id);
                    }
                    // "Until end of turn, target creature becomes an artifact in addition to
                    // its other types and gains indestructible" (Stone by Sunlight).
                    if text.contains("becomes an artifact in addition to its other types and gains")
                        && (*until_eot || ctx.until_eot)
                        && !self.perms[i].is(T_ARTIFACT)
                    {
                        self.perms[i].types |= T_ARTIFACT;
                        self.ext.temp_artifacts.push(id);
                    }
                    // "Can't be blocked this turn except by creatures with haste" (Speed,
                    // Young Avenger): not unblockable outright.
                    if text.contains("can't be blocked this turn except by creatures with haste") {
                        if !self.ext.blocked_only_by_haste.contains(&id) {
                            self.ext.blocked_only_by_haste.push(id);
                        }
                        continue;
                    }
                    if *until_eot || ctx.until_eot {
                        let ts = self.stamp();
                        self.perms[i].grant_eot(bits, ts);
                    } else {
                        if let (true, Some(src)) = (while_on, src) {
                            let while_ts = self.stamp();
                            self.ext.while_on.push(WhileOn {
                                ts: while_ts,
                                src,
                                target: id,
                                what: WhileWhat::Kw(bits & !self.perms[i].kw),
                            });
                        }
                        self.perms[i].kw |= bits;
                    }
                }
            }
            // "You gain life equal to the life lost this way": the drain gives it.
            Effect::GainLife(_)
                if text.contains("life lost this way")
                    || text.contains("equal to the life lost") => {}
            // "Target player gains 2 life, then searches their library for a basic land card,
            // puts it onto the battlefield tapped" (Restorative Technique): the bot names
            // itself. The search is that player's.
            Effect::GainLife(n) if super::compile::gains_then_searches(&text) => {
                let k = self.x_value(ctx, n);
                let alive: Vec<usize> = (0..self.players.len())
                    .filter(|&o| self.players[o].alive && (o == me || !self.player_hexproof(o)))
                    .collect();
                let o = self.player_target(ctx, |g| {
                    g.h_choose(
                        me,
                        "Who gains 2 life and searches for a basic land?",
                        || alive.iter().map(|o| format!("P{o}")).collect(),
                        alive.iter().position(|&o| o == me),
                        false,
                    )
                    .and_then(|k| alive.get(k).copied())
                });
                if let (Some(o), false) = (o, self.ext.announcing) {
                    self.gain_life(o, k);
                    let theirs = Ctx {
                        ctrl: o,
                        text: "search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                        ..ctx.clone()
                    };
                    self.apply(&theirs, &Effect::FetchLand { battlefield: true });
                }
            }
            Effect::GainLife(n) => {
                let k = self.x_value(ctx, n);
                if text.contains("each player gains") {
                    for p in 0..self.players.len() {
                        self.gain_life(p, k);
                    }
                } else if super::compile::target_player_gains(&text) {
                    // "Target player gains 2 life" (Meager Meal): the bot names itself.
                    if let Some(o) = self.player_target(ctx, |_| Some(me)) {
                        self.gain_life(o, k);
                    }
                } else {
                    self.gain_life(me, k);
                }
            }
            // "Exile the top card. You may cast that card. If you don't, ~ deals 2 damage to
            // each opponent": decided with the card (`cast_or_else`).
            Effect::Drain { .. } if text.contains("you may cast that card. if you don't") => {}
            Effect::Drain { amount, each } => {
                let n = self.x_value(ctx, amount);
                let mut victims: Vec<usize> = if *each {
                    self.opponents(me)
                } else if let Some(exact) = self.exact_life_target(me, &text) {
                    // (Chosen as it is cast, whatever their life then; checked now.)
                    let o = self.player_target(ctx, |g| {
                        if g.is_human(me) {
                            g.h_choose_opponent(me, n, true)
                        } else {
                            exact.or_else(|| ai::choose_opponent(g, me, n))
                        }
                    });
                    if self.ext.announcing {
                        return;
                    }
                    let at = exact.map(|e| self.players[e].life);
                    o.filter(|&o| Some(self.players[o].life) == at).into_iter().collect()
                } else if let Some(o) = ctx
                    .about
                    .filter(|&o| o != me && hurts_that_player(&text))
                {
                    // "Whenever an opponent casts a spell, that player loses 5 life",
                    // "... enters, ~ deals 1 damage to that player".
                    vec![o]
                } else if !self.ext.prev_targets.is_empty()
                    && text.contains("also deals")
                    && text.contains("to that creature's controller")
                {
                    // Repulsor Blast's teamwork: whoever controls the creature it hit, you
                    // included. (The card probe fires this part alone: no creature.)
                    self.target_ctrl(&self.ext.prev_targets).into_iter().collect()
                } else if targets_one_player(ctx.text, e)
                    || super::compile::hurts_then_picks_a_card(ctx.text)
                    || super::compile::hurts_one_and_a_player(ctx.text)
                {
                    let o = self.player_target(ctx, |g| g.h_choose_opponent(me, n, true));
                    if self.ext.announcing {
                        return;
                    }
                    o.into_iter().collect()
                } else {
                    self.h_choose_opponent(me, n, ctx.text.contains("target")).into_iter().collect()
                };
                // "Deals 2 damage to each player", "each player loses 1 life": you too.
                if *each
                    && (text.contains("damage to each player")
                        || text.contains("each player loses"))
                {
                    victims.insert(0, me);
                }
                let mut total = 0;
                for o in victims {
                    // "... loses 3 life unless that player sacrifices a nonland permanent or
                    // discards a card": they pay with something they can spare.
                    if text.contains(" unless that player") || text.contains(" unless they ") {
                        let types = if text.contains("nonland permanent") {
                            T_NONLAND
                        } else {
                            T_CREATURE
                        };
                        // At a comfortable life total the bot takes the loss rather than give
                        // up a real permanent or a card (Perforating Artist); something
                        // nearly worthless still goes first.
                        let cheap = ai::fodder(self, o, types, u32::MAX)
                            .filter(|&i| ai::perm_value(self, i) < 1.0);
                        if !self.is_human(o)
                            && cheap.is_none()
                            && self.players[o].life - n >= 15
                            && n <= 3
                        {
                            if text.contains("damage") {
                                self.hurt_player(ctx, o, n);
                            } else {
                                self.lose_life(o, n);
                            }
                            total += n;
                            continue;
                        }
                        if text.contains("sacrifices") {
                            if let Some(i) = self.h_fodder(o, types, u32::MAX) {
                                self.sacrifice(i);
                                continue;
                            }
                        }
                        let discards =
                            text.contains("discards a card") || text.contains("discard a card");
                        if discards
                            && !self.players[o].hand.is_empty()
                            && self.h_yes(
                                o,
                                &format!("Discard a card rather than lose {} life?", n),
                                true,
                            )
                        {
                            self.discard(o);
                            continue;
                        }
                    }
                    if text.contains("damage") {
                        self.hurt_player(ctx, o, n);
                    } else {
                        self.lose_life(o, n);
                    }
                    total += n;
                }
                if text.contains("you gain")
                    && (text.contains("that much")
                        || text.contains("equal to")
                        || text.contains("life lost"))
                {
                    self.gain_life(me, total);
                }
            }
            // 'Target land gains "{T}: Add {C}{C}" until ~ is cast from exile' (Emrakul, the
            // Exigent Doom, from the hand): one of our lands - one that only makes colourless
            // if there is one, else the one whose colours the others cover best.
            Effect::AddMana(_) if text.contains("until ~ is cast from exile") => {
                let Some(card) = ctx.card_ref else { return };
                let mine: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.ctrl as usize == me && x.is(T_LAND) && x.cc_until_cast.is_none()
                    })
                    .collect();
                let made = |i: usize| self.perms[i].card.map_or(0, |r| self.card(r).produces);
                let bot = mine.iter().copied().min_by_key(|&i| {
                    let m = made(i) & 0b11111;
                    let others = mine.iter().filter(|&&j| j != i && made(j) & m == m).count();
                    (m.count_ones(), usize::MAX - others)
                });
                // (Announced as the ability is activated, S3a.)
                let land = self.perm_target(ctx, &super::compile::ANY_LAND, |g| {
                    g.h_pick(me, &mine, "Which land gains {T}: Add {C}{C}?", bot, false)
                });
                if self.ext.announcing {
                    return;
                }
                if let Some(i) = land {
                    self.perms[i].cc_until_cast = Some(card);
                    self.targeted = true;
                    self.last_targets = vec![self.perms[i].id];
                }
            }
            Effect::AddMana(n) => {
                // "If that land is a Mountain, add {R}" (Koth, the Geomancer): only for a
                // Mountain that entered.
                if let Some(kind) = text
                    .split("if that land is a ")
                    .nth(1)
                    .and_then(|r| r.split(", add").next())
                    .filter(|k| !k.contains(' '))
                {
                    let is_kind = ctx
                        .subject
                        .and_then(|id| self.idx(id))
                        .is_some_and(|i| self.perms[i].subtypes.iter().any(|s| s == kind));
                    if !is_kind {
                        return;
                    }
                }
                // Mana abilities of permanents are mana sources; this is one-off mana (rituals,
                // triggered "add" effects).
                // ("Add {G} for each charge counter on ~" - Gardenize - adds nothing with no
                // counters.)
                let k = self.x_value(ctx, n);
                if k <= 0 && n.x && text.contains(" for each ") {
                    return;
                }
                let k = k.max(1);
                // "Spend this mana only to cast Dragon spells" (Desolation of Smaug): only such
                // a spell, cast now - the mana is gone when the phase ends (CR 106.4, 106.6).
                if let Some(rule) = text
                    .split("spend this mana only to cast ")
                    .nth(1)
                    .filter(|_| !text.starts_with("{t}"))
                {
                    let what = rule
                        .split(" spell")
                        .next()
                        .unwrap_or("")
                        .trim_start_matches("a ")
                        .trim_start_matches("an ")
                        .trim();
                    let fits = |c: &SimCard| match what {
                        "creature" => c.is(T_CREATURE),
                        "artifact" => c.is(T_ARTIFACT),
                        "instant or sorcery" => c.is(T_INSTANT | T_SORCERY),
                        w => c.has_subtype(w.trim_end_matches('s')),
                    };
                    let before = self.players[me].pool;
                    self.players[me].pool = before.saturating_add(k.clamp(0, 255) as u8);
                    let pl = &self.players[me];
                    let pick = (0..pl.hand.len())
                        .filter(|&h| fits(&pl.cards[pl.hand[h] as usize]))
                        .filter(|&h| self.can_cast(me, super::Src::Hand(h), Default::default()))
                        .max_by_key(|&h| pl.cards[pl.hand[h] as usize].mv);
                    // (The player at the table says which spell, or none.)
                    let pick = if self.is_human(me) {
                        let cands: Vec<usize> = (0..pl.hand.len())
                            .filter(|&h| fits(&pl.cards[pl.hand[h] as usize]))
                            .filter(|&h| self.can_cast(me, super::Src::Hand(h), Default::default()))
                            .collect();
                        self.h_card(
                            me,
                            me,
                            Pile::Hand,
                            &cands,
                            &format!("Cast which {} spell with this mana? (or none)", what),
                            pick,
                            true,
                        )
                    } else {
                        pick
                    };
                    if let Some(h) = pick {
                        self.cast(me, super::Src::Hand(h), Default::default());
                    }
                    // What's left of it can't pay for anything else.
                    self.players[me].pool = self.players[me].pool.min(before);
                    return;
                }
                self.players[me].pool = self.players[me].pool.saturating_add(k as u8);
            }
            // "Draw a card, then discard a card. If you discard a land card this way, put it
            // from your graveyard onto the battlefield tapped" (Silvan Reveler).
            // (Done with the life gain: Restorative Technique.)
            Effect::FetchLand { .. } if super::compile::gains_then_searches(&text) => {}
            Effect::FetchLand { .. } if text.contains("if you discard a land card this way") => {
                if let Some(&c) = self.players[me].graveyard.last() {
                    if self.players[me].cards[c as usize].is(T_LAND) {
                        self.players[me].graveyard.pop();
                        if let Some(i) = self.enter_card(me, c, me, false) {
                            self.perms[i].tapped = text.contains("battlefield tapped");
                        }
                    }
                }
            }
            // "Return target land card from your graveyard to the battlefield" (Primal
            // Witchstalker): from the graveyard, if there is one.
            Effect::FetchLand { .. }
                if text.contains("land card from your graveyard to the battlefield") =>
            {
                let choose = |g: &Self| {
                    let pl = &g.players[me];
                    let lands: Vec<usize> = (0..pl.graveyard.len())
                        .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(T_LAND))
                        .collect();
                    let best = lands
                        .iter()
                        .copied()
                        .max_by_key(|&k| pl.cards[pl.graveyard[k] as usize].produces.count_ones());
                    g.h_card(
                        me,
                        me,
                        Pile::Graveyard,
                        &lands,
                        "Return which land card from your graveyard to the battlefield?",
                        best,
                        false,
                    )
                    .map(|k| (me, k))
                };
                if let Some((_, k)) = self.grave_target(ctx, choose) {
                    let c = self.players[me].graveyard.remove(k);
                    self.emit(Ev::LeavesGraveyard, me, None);
                    if let Some(i) = self.enter_card(me, c, me, false) {
                        self.perms[i].tapped |= text.contains("battlefield tapped");
                    }
                }
            }
            // "Destroy target nonbasic land an opponent controls. ... You may search your
            // library": only with something to destroy (Demolition Field).
            Effect::FetchLand { .. }
                if text.contains("destroy target nonbasic land") && self.last_destroyed == 0 => {}
            // "Search your library for up to X basic land cards with different names, reveal
            // them, put them into your hand" (Fblthp, Knows the Way): no two with one name.
            Effect::FetchLand { .. } if text.contains("basic land cards with different names") => {
                let n = self.x_value(ctx, &Amount { n: 1, x: true }).clamp(0, 12);
                let mut names: Vec<&str> = Vec::new();
                for _ in 0..n {
                    let pl = &self.players[me];
                    let missing = ai::missing_colors(self, me);
                    let bot = (0..pl.library.len())
                        .filter(|&k| {
                            let c = &pl.cards[pl.library[k] as usize];
                            c.is(T_LAND) && c.is(T_BASIC) && !names.contains(&c.name.as_str())
                        })
                        .max_by_key(|&k| {
                            let c = &pl.cards[pl.library[k] as usize];
                            (c.produces & missing).count_ones() * 4 + c.produces.count_ones()
                        });
                    let k = if self.is_human(me) {
                        // One of each name on offer.
                        let mut cands: Vec<usize> = Vec::new();
                        for k in 0..pl.library.len() {
                            let c = &pl.cards[pl.library[k] as usize];
                            if c.is(T_LAND)
                                && c.is(T_BASIC)
                                && !names.contains(&c.name.as_str())
                                && (bot == Some(k)
                                    || bot.is_none_or(|b| {
                                        pl.cards[pl.library[b] as usize].name != c.name
                                    }) && !cands.iter().any(|&j| {
                                        pl.cards[pl.library[j] as usize].name == c.name
                                    }))
                            {
                                cands.push(k);
                            }
                        }
                        self.h_card(
                            me,
                            me,
                            Pile::Library,
                            &cands,
                            "Search for a basic land card with another name (or none)",
                            bot,
                            true,
                        )
                    } else {
                        bot
                    };
                    let Some(k) = k else {
                        break;
                    };
                    let list: &'a [SimCard] = self.players[me].cards;
                    let c = self.players[me].library.remove(k);
                    names.push(list[c as usize].name.as_str());
                    self.players[me].hand.push(c);
                }
                let mut lib = std::mem::take(&mut self.players[me].library);
                lib.shuffle(&mut self.rng);
                self.players[me].library = lib;
            }
            Effect::FetchLand { battlefield } => {
                let basic = text.contains("basic");
                // "Search your library for a basic land card, reveal it, then shuffle and put
                // that card on top" / "put it into your graveyard" / "exile them".
                let elsewhere = !*battlefield
                    && (text.contains("put that card on top")
                        || text.contains("put it into your graveyard")
                        || text.contains(", exile them"));
                if elsewhere {
                    let n = if text.contains("up to two") { 2 } else { 1 };
                    // "Up to two basic Plains cards, exile them" (Roads Go Ever, Ever On):
                    // only that land type, and remembered as exiled with the source.
                    let land_type = ["plains", "island", "swamp", "mountain", "forest"]
                        .into_iter()
                        .find(|w| text.contains(&format!("basic {} card", w)));
                    if let (Some(w), true) = (land_type, text.contains(", exile them")) {
                        for _ in 0..n {
                            let pl = &self.players[me];
                            let Some(k) = pl.library.iter().position(|&c| {
                                let card = &pl.cards[c as usize];
                                card.is(T_LAND)
                                    && card.is(T_BASIC)
                                    && card.subtypes.iter().any(|s| s == w)
                            }) else {
                                break;
                            };
                            let c = self.players[me].library.remove(k);
                            self.players[me].exile.push(c);
                            if let Some(s) = self.src_idx(ctx) {
                                self.perms[s].exiled_with.push((me as u8, (me as u8, c)));
                            }
                        }
                        let mut lib = std::mem::take(&mut self.players[me].library);
                        lib.shuffle(&mut self.rng);
                        self.players[me].library = lib;
                        return;
                    }
                    for _ in 0..n {
                        let before = self.players[me].hand.len();
                        self.fetch_land(me, false, false, basic);
                        if self.players[me].hand.len() > before {
                            let c = self.players[me].hand.pop().unwrap_or(0);
                            if text.contains("put that card on top") {
                                self.players[me].library.push(c);
                            } else if text.contains("put it into your graveyard") {
                                self.put_in_graveyard(me, c);
                            } else {
                                self.players[me].exile.push(c);
                            }
                        }
                    }
                    return;
                }
                // "Up to two basic land cards", "up to X", "two basic land cards".
                let n = if text.contains("up to two") || text.contains("for two ") {
                    2
                } else if text.contains("up to three") || text.contains("for three ") {
                    3
                } else if text.contains("up to x ") || text.contains("for x ") {
                    self.x_value(ctx, &Amount { n: 1, x: true }).clamp(0, 5)
                } else if text.contains("up to that many land")
                    || text.contains("for that many basic land")
                {
                    // Hexhaven Invigorator: as many as the damage dealt.
                    ctx.x.unwrap_or(1).max(0)
                } else {
                    1
                };
                // Cultivate: "put one onto the battlefield tapped and the other into your hand".
                let split = text.contains("and the other into your hand");
                let tapped = text.contains("battlefield tapped") || text.contains("tapped and");
                self.ext.fetch_also = if text.contains("and/or gate cards") {
                    Some("gate")
                } else {
                    Some("planet").filter(|_| text.contains("basic land card or planet card"))
                };
                // "A Forest card" (Wood Elves): any land with that type, basic or not.
                self.ext.fetch_type = ["plains", "island", "swamp", "mountain", "forest"]
                    .into_iter()
                    .find(|w| {
                        text.contains(&format!("for a {} card", w))
                            || text.contains(&format!("for a basic {} card", w))
                    });
                let first_new = self.next_id;
                for k in 0..n {
                    self.fetch_land(me, *battlefield && (!split || k == 0), tapped, basic);
                }
                self.ext.fetch_also = None;
                self.ext.fetch_type = None;
                // "You may behold an Elf. If you do, untap that land" (Elven Passage): with an
                // Elf on the battlefield or an Elf card in hand.
                if let Some(kind) = text
                    .split("you may behold an ")
                    .nth(1)
                    .or_else(|| text.split("you may behold a ").nth(1))
                    .filter(|r| r.contains("if you do, untap that land"))
                    .and_then(|r| r.split('.').next())
                {
                    let pl = &self.players[me];
                    let beheld = self
                        .perms
                        .iter()
                        .any(|x| x.ctrl as usize == me && x.subtypes.iter().any(|s| s == kind))
                        || pl
                            .hand
                            .iter()
                            .any(|&c| pl.cards[c as usize].has_subtype(kind));
                    if beheld {
                        for x in self.perms.iter_mut() {
                            if x.id >= first_new && x.ctrl as usize == me && x.is(T_LAND) {
                                x.tapped = false;
                            }
                        }
                    }
                }
            }
            // "Put onto the battlefield under your control all creature cards in your
            // opponents' graveyards that were put there from the battlefield this turn. They
            // are Food artifacts" (Supper for Spiders).
            Effect::Reanimate
                if text
                    .contains("graveyards that were put there from the battlefield this turn") =>
            {
                let died: Vec<CardRef> = self
                    .dead
                    .iter()
                    .filter(|x| x.tok == Tok::None && x.owner as usize != me)
                    .filter_map(|x| x.card)
                    .collect();
                self.enter_together(|g| {
                    for (o, c) in died {
                        let o = o as usize;
                        let Some(k) = g.players[o].graveyard.iter().rposition(|&x| x == c) else {
                            continue;
                        };
                        if !g.players[o].cards[c as usize].is(T_CREATURE) {
                            continue;
                        }
                        g.players[o].graveyard.remove(k);
                        g.emit(Ev::LeavesGraveyard, o, None);
                        // (They are Food artifacts as they enter: `Ext::enter_as_food`.)
                        g.ext.enter_as_food = text.contains("food artifacts");
                        g.enter_card(o, c, me, false);
                        g.ext.enter_as_food = false;
                    }
                });
            }
            // "Return ~ from your graveyard to the battlefield attached to target creature you
            // control with power 1 or less" (Eagle's Rescue): the creature, chosen as the
            // ability is activated (`aura_host` when it resolves).
            Effect::Reanimate
                if super::compile::returns_attached_to_a_target(&text) && self.ext.announcing =>
            {
                self.aura_host(ctx);
            }
            Effect::Reanimate => {
                let any = text.contains("a graveyard")
                    || text.contains("any graveyard")
                    || text.contains("all graveyards");
                let d = self.dyn_values(&ctx.card_restr, Some(ctx), me, ctx.src);
                // "Return all creature cards with mana value 2 or less": every one that fits.
                let all = text.contains("return all")
                    || text.contains("return each")
                    || text.contains("put all");
                // (Announcing, it only chooses its target: `announce_targets_of` keeps what
                // was being resolved.)
                if !self.ext.announcing {
                    self.last_targets.clear();
                }
                // "Return ~ / this card from your graveyard", "when ~ dies, return it": the
                // card itself; "whenever a creature you control dies, return that card": the
                // card that just died. Only that card, and only if it's there.
                let fixed = self.returned_card(ctx);
                for _ in 0..if all { 20 } else { 1 } {
                    let pick = match fixed {
                        Some(f) => f,
                        // "If this spell was cast using teamwork, instead choose target
                        // creature card" (Too Evil to Stay Dead): any creature card.
                        None if ctx.teamwork
                            && ctx.card.is_some_and(|c| c.teamwork.is_some())
                            && text.starts_with("choose target") =>
                        {
                            self.grave_target(ctx, |g| g.h_reanimate(me, any, &Default::default(), &d))
                        }
                        None => self.grave_target(ctx, |g| g.h_reanimate(me, any, &ctx.card_restr, &d)),
                    };
                    let Some((o, k)) = pick else {
                        break;
                    };
                    let itself = fixed.is_some() && self.returns_itself(ctx);
                    if itself && self.reborn_blocked(ctx) {
                        break;
                    }
                    // "Return it to the battlefield with one fewer revival counter on it at the
                    // beginning of the next end step" (Nine-Lives Familiar).
                    if itself && text.contains("at the beginning of the next end step") {
                        let had = ctx.snap.as_ref().map_or(0, |s| s.other_counters);
                        let fewer = text.contains("one fewer");
                        self.ext.delayed.push(Delayed::Return {
                            phase: Phase::End,
                            owner: o as u8,
                            card: self.players[o].graveyard[k],
                            ctrl: me as u8,
                            from_graveyard: true,
                            other_counters: if fewer { had - 1 } else { had },
                        });
                        break;
                    }
                    // An Aura comes back attached to a creature it can enchant ("target
                    // creature you control with power 1 or less"), or not at all.
                    let host = if self.players[o].cards[self.players[o].graveyard[k] as usize]
                        .is(T_AURA)
                    {
                        let small = text.contains("power 1 or less");
                        let named = super::compile::returns_attached_to_a_target(&text);
                        let pick = self
                            .perms
                            .iter()
                            .filter(|x| x.ctrl as usize == me && x.is_creature())
                            .filter(|x| !small || x.p <= 1)
                            .max_by_key(|x| x.p + x.t)
                            .map(|x| x.id);
                        if pick.is_none() {
                            break;
                        }
                        // The player at the table says what it enchants.
                        if named {
                            let host = self.aura_host(ctx);
                            if host.is_none() {
                                break;
                            }
                            host
                        } else if !self.is_human(me) {
                            pick
                        } else {
                            let card = (o as u8, self.players[o].graveyard[k]);
                            self.h_aura_target(me, card)
                                .map(|i| self.perms[i].id)
                                .or(pick)
                        }
                    } else {
                        None
                    };
                    let c = self.players[o].graveyard.remove(k);
                    self.emit(Ev::LeavesGraveyard, o, None);
                    if itself {
                        let name = &self.players[o].cards[c as usize].name;
                        self.note(|| format!("  {} returns from the graveyard", name));
                    }
                    // (Tapped, attached, with its counters and types - "a Hero in addition to
                    // its other types" - as it enters: its enter triggers come after.)
                    let outer = self.ext.arriving.replace(Vec::new());
                    let entered = self.enter_card(o, c, me, false);
                    if let Some(i) = entered {
                        if text.contains("tapped") {
                            self.perms[i].tapped = true;
                        }
                        // "... to the battlefield tapped and attacking" (Grim Reaper): it
                        // attacks the player its source attacks, without being declared
                        // (CR 506.3a, 508.4); combat picks it up (`Ext::sneaked`).
                        if text.contains("tapped and attacking")
                            && self.in_combat
                            && self.perms[i].is_creature()
                        {
                            let def = ctx
                                .src
                                .and_then(|s| self.ext.attack_def.iter().find(|a| a.0 == s))
                                .map(|a| a.1 as usize)
                                .or_else(|| self.opponents(me).first().copied());
                            if let Some(d) = def {
                                let id = self.perms[i].id;
                                self.perms[i].attacking = true;
                                self.ext.sneaked.push((id, super::combat::Def::Player(d)));
                                self.ext.attack_def.push((id, d as u8));
                            }
                        }
                        if let Some(h) = host {
                            self.attach_to(i, h);
                        }
                        // "With an additional +1/+1 counter", "with a finality counter".
                        self.reborn_details(ctx, i);
                    }
                    let id = entered.map(|i| self.perms[i].id);
                    let ids = std::mem::replace(&mut self.ext.arriving, outer).unwrap_or_default();
                    self.after_enter_together(&ids);
                    if let Some(id) = id {
                        self.last_targets.push(id);
                        // Back by its own ability: the rest of it ("she gains haste") is
                        // about the returned permanent.
                        if itself {
                            self.reborn = Some(id);
                            self.recalc();
                        }
                    }
                }
            }
            // "If you sacrificed a permanent this way, you may return another permanent card
            // from your graveyard to your hand" (Deadly Brew): only then, and not the card
            // just sacrificed.
            Effect::Regrowth
                if text
                    .contains("if you sacrificed a permanent this way, you may return another") =>
            {
                if !self.ext.you_sacrificed {
                    return;
                }
                let pl = &self.players[me];
                let skip = self
                    .ext
                    .you_sacrificed_card
                    .and_then(|c| pl.graveyard.iter().rposition(|&x| x == c));
                let cands: Vec<usize> = (0..pl.graveyard.len())
                    .filter(|&k| Some(k) != skip)
                    .filter(|&k| pl.cards[pl.graveyard[k] as usize].is_permanent())
                    .collect();
                let pick = cands.iter().copied().max_by(|&a, &b| {
                    let va = pl.cards[pl.graveyard[a] as usize].value;
                    let vb = pl.cards[pl.graveyard[b] as usize].value;
                    va.total_cmp(&vb)
                });
                let pick = self.h_card(
                    me,
                    me,
                    Pile::Graveyard,
                    &cands,
                    "Return a permanent card from your graveyard to your hand? (or none)",
                    pick,
                    true,
                );
                if let Some(k) = pick {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].hand.push(c);
                    self.focus_card = Some((me as u8, c));
                    self.emit(Ev::LeavesGraveyard, me, None);
                }
            }
            // "Return up to two target creature cards from your graveyard to your hand": both
            // chosen as it goes on the stack (one slot of up to two ids), and the ones still
            // there return.
            Effect::Regrowth
                if super::compile::returns_two_cards(&text)
                    && (self.ext.announcing || self.ext.stored_targets.is_some()) =>
            {
                if self.ext.announcing {
                    let creature = text.contains("creature card");
                    let d = self.dyn_values(&ctx.card_restr, Some(ctx), me, ctx.src);
                    let mut first = None;
                    for _ in 0..2 {
                        let pick = self.h_regrowth_but(me, creature, &ctx.card_restr, &d, first, true);
                        if pick.is_none() {
                            break;
                        }
                        first = pick;
                        self.grave_target(ctx, |_| pick.map(|k| (me, k)));
                    }
                    return;
                }
                for id in self.take_stored_slot().unwrap_or_default() {
                    let Some((o, k)) = self.card_target_now(id) else {
                        self.note(|| "    (a target is gone or no longer legal)".into());
                        continue;
                    };
                    let c = self.players[o].graveyard.remove(k);
                    self.players[o].hand.push(c);
                    self.focus_card = Some((o as u8, c));
                    self.emit(Ev::LeavesGraveyard, o, None);
                }
                if text.contains("to your hand, then discard a card") {
                    self.discard(me);
                }
            }
            Effect::Regrowth => {
                let creature = text.contains("creature card");
                let itself = self.returns_itself(ctx);
                let pick = if itself {
                    // "Return ~ from your graveyard to your hand": only the card itself.
                    match self.returned_card(ctx) {
                        Some(Some((o, k))) if o == me && !self.reborn_blocked(ctx) => Some(k),
                        _ => None,
                    }
                } else if text.contains("put there from anywhere this turn") {
                    // "Target permanent card in your graveyard that was put there from
                    // anywhere this turn" (Night Nurse): the best of those.
                    let fresh = self.new_in_graveyard(me);
                    let pl = &self.players[me];
                    let cands: Vec<usize> = fresh
                        .into_iter()
                        .filter(|&k| pl.cards[pl.graveyard[k] as usize].is_permanent())
                        .collect();
                    let best = cands.iter().copied().max_by(|&a, &b| {
                        let va = pl.cards[pl.graveyard[a] as usize].value;
                        let vb = pl.cards[pl.graveyard[b] as usize].value;
                        va.partial_cmp(&vb).unwrap()
                    });
                    self.grave_target(ctx, |g| {
                        g.h_card(
                            me,
                            me,
                            Pile::Graveyard,
                            &cands,
                            "Return which card from your graveyard to your hand?",
                            best,
                            false,
                        )
                        .map(|k| (me, k))
                    })
                    .map(|(_, k)| k)
                } else if text.contains("return that card") || text.contains("return it") {
                    // The card that just went there (e.g. the creature that died): that one,
                    // to its owner's hand, and nothing if it isn't there any more.
                    match self.returned_card(ctx) {
                        Some(Some((o, k))) if o != me => {
                            let c = self.players[o].graveyard.remove(k);
                            self.players[o].hand.push(c);
                            self.emit(Ev::LeavesGraveyard, o, None);
                            None
                        }
                        Some(found) => found.map(|(_, k)| k),
                        None => self.players[me].graveyard.len().checked_sub(1),
                    }
                } else if text.contains("return those cards") {
                    // Modes that only name the targets (Call Damage Control: an artifact, a
                    // creature, an enchantment or a land card): the best card of a kind
                    // not yet taken - each mode once.
                    let used = self.ext.return_modes_used;
                    let pl = &self.players[me];
                    let kinds = |k: usize| {
                        pl.cards[pl.graveyard[k] as usize].types
                            & (T_ARTIFACT | T_CREATURE | T_ENCHANTMENT | T_LAND)
                            & !used
                    };
                    let cands: Vec<usize> = (0..pl.graveyard.len())
                        .filter(|&k| kinds(k) != 0)
                        .collect();
                    let pick = cands.iter().copied().max_by(|&a, &b| {
                        let va = pl.cards[pl.graveyard[a] as usize].value;
                        let vb = pl.cards[pl.graveyard[b] as usize].value;
                        va.total_cmp(&vb)
                    });
                    let pick = self.h_card(
                        me,
                        me,
                        Pile::Graveyard,
                        &cands,
                        "Return which card from your graveyard to your hand? (or none)",
                        pick,
                        true,
                    );
                    if let Some(k) = pick {
                        // (A card of two kinds uses up one of them.)
                        // For the player at the table a card of two kinds leaves both
                        // modes open for the other card (it takes whichever is left).
                        let m = kinds(k);
                        if !self.is_human(me) || m.count_ones() == 1 {
                            self.ext.return_modes_used |= m & m.wrapping_neg();
                        }
                    }
                    pick
                } else {
                    let d = self.dyn_values(&ctx.card_restr, Some(ctx), me, ctx.src);
                    self.grave_target(ctx, |g| {
                        g.h_regrowth(me, creature, &ctx.card_restr, &d).map(|k| (me, k))
                    })
                    .map(|(_, k)| k)
                };
                if let Some(k) = pick {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].hand.push(c);
                    self.focus_card = Some((me as u8, c));
                    self.emit(Ev::LeavesGraveyard, me, None);
                    // "Up to two target creature cards".
                    if text.contains("up to two target") || text.contains("two target") {
                        let d = self.dyn_values(&ctx.card_restr, Some(ctx), me, ctx.src);
                        if let Some(k) = self.h_regrowth(me, creature, &ctx.card_restr, &d) {
                            let c = self.players[me].graveyard.remove(k);
                            self.players[me].hand.push(c);
                            self.emit(Ev::LeavesGraveyard, me, None);
                        }
                    }
                }
                // "Return up to two target creature cards ... to your hand, then discard a card"
                // (Macabre Waltz).
                if text.contains("to your hand, then discard a card") {
                    self.discard(me);
                }
            }
            Effect::Untap(t) => {
                // "Untap up to two target lands" (Garruk): one slot of up to two ids.
                let lands = super::compile::untaps_target_lands(&text);
                let stored = if lands && !self.ext.announcing && self.ext.stored_targets.is_some() {
                    self.take_stored_slot()
                } else {
                    None
                };
                let ids: Vec<u32> = if let Some(mut ids) = stored {
                    ids.retain(|&id| self.legal_now(ctx, &super::compile::ANY_LAND, id));
                    ids
                } else if t.kind == Kind::It || t.restr.has(restrict::PREV) {
                    self.pick(ctx, t, false)
                } else if text.contains("untap target") || text.contains("untap another target") {
                    // A target ("untap another target creature you control. If it's a Bear,
                    // put a counter on it"): remembered, even if it wasn't tapped.
                    let t2 = Target {
                        whose: Whose::Yours,
                        ..*t
                    };
                    let choose = |g: &mut Self| {
                        let mut cands = g.candidates(ctx, &t2, false);
                        // "If that creature is a Bear, put a +1/+1 counter on it": a Bear if
                        // any.
                        if let Some(sub) = text
                            .split("if that creature is a ")
                            .nth(1)
                            .and_then(|r| r.split([',', ' ']).next())
                        {
                            let fits: Vec<usize> = cands
                                .iter()
                                .copied()
                                .filter(|&i| g.perms[i].subtypes.iter().any(|s| s == sub))
                                .collect();
                            if !fits.is_empty() {
                                cands = fits;
                            }
                        }
                        let pick = ai::untap_choice(g, me, &cands)
                            .or_else(|| ai::choose_friends(g, me, &cands, 1).first().copied());
                        g.h_pick(me, &cands, "Untap which permanent?", pick, false)
                    };
                    // (Chosen as the ability goes on the stack when it is the one target,
                    // `compile::untaps_one_target`, and still legal on resolution.)
                    let pick = if super::compile::untaps_one_target(&text)
                        || super::compile::untaps_pumps_and_equips(&text)
                    {
                        let p = self.perm_target(ctx, t, choose);
                        if self.ext.announcing {
                            return;
                        }
                        p
                    } else {
                        choose(self)
                    };
                    let ids: Vec<u32> = pick.map(|i| self.perms[i].id).into_iter().collect();
                    self.targeted = true;
                    self.last_targets = ids.clone();
                    ids
                } else if t.mass {
                    // "Untap all attacking creatures" (Desert Were-Worm), "untap all
                    // creatures you control" (Aurelia): every one of them.
                    let attacking = text.contains("untap all attacking");
                    self.candidates(ctx, t, false)
                        .into_iter()
                        .filter(|&i| !attacking || self.perms[i].attacking)
                        .map(|i| self.perms[i].id)
                        .collect()
                } else if text.contains("untap it")
                    || text.contains("untap that creature")
                    || text.contains("untap him")
                    || text.contains("untap her")
                {
                    // "It" is a creature the text already named, never a new choice: the
                    // equipped creature (S.H.I.E.L.D. Spy Kit), the target of the effect
                    // before (Panther Pounce) or the creature the trigger is about (Captain
                    // America, Living Legend).
                    if text.contains("equipped creature") {
                        self.src_perm(ctx)
                            .and_then(|x| x.attached)
                            .filter(|&id| self.idx(id).is_some())
                            .into_iter()
                            .collect()
                    } else if self.targeted || !self.last_targets.is_empty() {
                        self.last_targets
                            .iter()
                            .copied()
                            .filter(|&id| self.idx(id).is_some())
                            .collect()
                    } else {
                        ctx.subject
                            .filter(|&id| self.idx(id).is_some())
                            .into_iter()
                            .collect()
                    }
                } else if let Some(n) = text
                    .split("untap up to ")
                    .nth(1)
                    .filter(|r| {
                        lands
                            || r.split_whitespace()
                                .nth(1)
                                .is_some_and(|w| w.trim_end_matches([',', '.']) == "lands")
                    })
                    .and_then(word_number)
                {
                    // "Untap up to five lands" (Finale of Revelation): that many of yours.
                    let first: Vec<u32> = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.is(T_LAND) && x.tapped)
                        .take(n)
                        .map(|x| x.id)
                        .collect();
                    if self.is_human(me) {
                        let cands: Vec<usize> = (0..self.perms.len())
                            .filter(|&i| {
                                let x = &self.perms[i];
                                x.ctrl as usize == me && x.is(T_LAND) && x.tapped
                            })
                            .collect();
                        let bot: Vec<usize> = first.iter().filter_map(|&id| self.idx(id)).collect();
                        self.h_pick_n(
                            me,
                            &cands,
                            &format!("Untap up to {} lands", n),
                            &bot,
                            0,
                            n,
                        )
                        .into_iter()
                        .map(|i| self.perms[i].id)
                        .collect()
                    } else {
                        first
                    }
                } else {
                    let t2 = Target {
                        whose: Whose::Yours,
                        ..*t
                    };
                    let cands = self.candidates(ctx, &t2, false);
                    let pick = ai::untap_choice(self, me, &cands);
                    self.h_pick(me, &cands, "Untap which permanent? (or none)", pick, true)
                        .map(|i| self.perms[i].id)
                        .into_iter()
                        .collect()
                };
                if lands && self.ext.announcing {
                    for id in ids {
                        self.perm_target(ctx, &super::compile::ANY_LAND, |g| g.idx(id));
                    }
                    return;
                }
                // "Untap target creature you control. It gets +2/+2" (Vow to Erebor).
                if t.kind != Kind::It && !ids.is_empty() {
                    self.last_targets = ids.clone();
                }
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        // "Enchanted creature ... can't become untapped" (Frozen in Ice).
                        if self.cant_become_untapped(id) {
                            continue;
                        }
                        self.perms[i].tapped = false;
                    }
                }
            }
            Effect::GainControl(t) => {
                // "Up to two target creatures with total mana value 6 or less" (The Super
                // Hero Civil War): a second one within what the first leaves of the total.
                let total = text
                    .split("target creatures with total mana value ")
                    .nth(1)
                    .and_then(|r| r.split_whitespace().next())
                    .and_then(|w| w.parse::<u32>().ok());
                // (Announced as the chapter goes on the stack: one slot of up to two.)
                if let (Some(total), true) = (total, self.ext.announcing) {
                    let mut left = total;
                    let mut had: Vec<u32> = Vec::new();
                    for _ in 0..2 {
                        let cands: Vec<usize> = self
                            .candidates(ctx, t, true)
                            .into_iter()
                            .filter(|&i| !had.contains(&self.perms[i].id) && self.perms[i].mv as u32 <= left)
                            .collect();
                        let Some(&i) = self.h_targets(ctx, &cands, &[], 1, true).first() else {
                            break;
                        };
                        left -= self.perms[i].mv as u32;
                        had.push(self.perms[i].id);
                        self.perm_target(ctx, t, |_| Some(i));
                    }
                    return;
                }
                let stored = (total.is_some() && self.ext.stored_targets.is_some())
                    .then(|| self.take_stored_slot().unwrap_or_default());
                let resolving = stored.is_some();
                let mut ids = match stored {
                    Some(mut ids) => {
                        ids.retain(|&id| self.legal_now(ctx, t, id));
                        ids
                    }
                    None => self.choose(ctx, &Target { count: 1, ..*t }, true),
                };
                if resolving {
                    // (Both chosen already.)
                } else if let (Some(total), Some(&first)) = (total, ids.first()) {
                    let left = total
                        .saturating_sub(self.idx(first).map_or(0, |i| self.perms[i].mv) as u32);
                    let rest: Vec<usize> = self
                        .candidates(ctx, t, true)
                        .into_iter()
                        .filter(|&i| self.perms[i].id != first && self.perms[i].mv as u32 <= left)
                        .collect();
                    let second = self
                        .h_targets(ctx, &rest, &[], 1, true)
                        .first()
                        .map(|&i| self.perms[i].id);
                    if let Some(id) = second {
                        let paid = match self.idx(id) {
                            Some(i) if self.perms[i].ctrl as usize != me => self.ward_target(me, i),
                            _ => true,
                        };
                        if paid {
                            self.actor = me as u8;
                            self.emit_targeted(id);
                            ids.push(id);
                        }
                    }
                } else if total.is_none() && t.count > 1 {
                    ids = self.choose(ctx, t, true);
                }
                // "... for as long as ~ remains on the battlefield": it ends when the source
                // leaves (and never starts if it is already gone).
                let while_on = text.contains("for as long as ~ remains on the battlefield");
                let src = ctx.src.filter(|&s| self.idx(s).is_some());
                if while_on && src.is_none() {
                    return;
                }
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    // "If you control a Villain with greater mana value than that creature,
                    // gain control of that creature until the end of your next turn instead"
                    // (Evil's Thrall).
                    let longer = text.contains("if you control a villain with greater mana value")
                        && text.contains("until the end of your next turn instead")
                        && {
                            let mv = self.perms[i].mv;
                            self.perms.iter().any(|y| {
                                y.ctrl as usize == me
                                    && y.mv > mv
                                    && y.subtypes.iter().any(|s| s == "villain")
                            })
                        };
                    // Layer 2 (CR 613.1b): "until end of turn" ends at this turn's cleanup
                    // ("until the end of your next turn" at the controller's next one); "for as
                    // long as ~ remains" when the source leaves; otherwise never.
                    let ends = if ctx.until_eot || text.contains("until end of turn") {
                        ControlEnds::Cleanup {
                            player: longer.then_some(me as u8),
                            skip: longer && self.active == me,
                        }
                    } else if let (true, Some(src)) = (while_on, src) {
                        ControlEnds::WhileOn(src)
                    } else {
                        ControlEnds::Never
                    };
                    self.gain_control(i, me as u8, ends);
                    let Some(i) = self.idx(id) else { continue };
                    if matches!(ends, ControlEnds::Cleanup { .. }) {
                        let ts = self.stamp();
                        let x = &mut self.perms[i];
                        x.tapped = false;
                        x.grant_eot(HASTE, ts);
                    }
                }
            }
            // "Target artifact you control becomes a copy of a second target artifact you
            // control" (Shuri): both chosen as the ability is activated.
            Effect::Copy if super::compile::copies_a_second_target(&text) && self.ext.pair.is_none() => {
                let own = &*super::compile::OWN_PERMANENT;
                let pair = self.pair_target(ctx, own, |g| {
                    let all: Vec<usize> = (0..g.perms.len())
                        .filter(|&i| {
                            let x = &g.perms[i];
                            x.ctrl as usize == me && x.is(T_ARTIFACT) && !x.has(SHROUD)
                        })
                        .collect();
                    let value = |i: &usize| ai::perm_value(g, *i);
                    let worst = all
                        .iter()
                        .copied()
                        .filter(|&i| !g.perms[i].is(T_LAND))
                        .min_by(|a, b| value(a).total_cmp(&value(b)));
                    let a = g.h_pick(me, &all, "Which artifact becomes a copy?", worst, false)?;
                    let rest: Vec<usize> = all.iter().copied().filter(|&i| i != a).collect();
                    let best = rest.iter().copied().max_by(|a, b| value(a).total_cmp(&value(b)));
                    let b = g.h_pick(me, &rest, "It becomes a copy of which artifact?", best, false)?;
                    Some((a, b))
                });
                if let Some(ids) = pair {
                    self.ext.pair = Some(ids);
                    self.apply(ctx, e);
                    self.ext.pair = None;
                }
            }
            Effect::Copy if text.contains("becomes a copy") => {
                // Who becomes the copy: the enchanted creature (Secret Invasion), one of our
                // artifacts (Shuri: the least valuable), or the permanent itself.
                let copier = if text.contains("enchanted creature becomes a copy")
                    || text.contains("equipped creature becomes a copy")
                {
                    self.src_perm(ctx)
                        .and_then(|s| s.attached)
                        .and_then(|id| self.idx(id))
                } else if let Some((a, _)) = self.ext.pair {
                    self.idx(a)
                } else {
                    self.src_idx(ctx)
                };
                let Some(s) = copier else { return };
                let s_id = self.perms[s].id;
                // "Until your next turn, ~ becomes a copy of ..." (Absorbing Man, Taskmaster,
                // at each of their controller's first main phases): a copy still in effect
                // has ended by then (`CopyEnds::NextTurn`); if not, it ends now.
                let until_next = text.contains("until your next turn, ~ becomes a copy");
                if until_next && !self.ext.announcing && self.perms[s].copy_back.is_some() {
                    self.end_copy(s);
                }
                // What it copies, as the card whose copiable values it takes (CR 707.2; a
                // copy of a copy takes what that one copies, CR 707.3 - its `card`), or a
                // card-less token to copy field by field.
                enum Model {
                    Card(CardRef, bool),
                    Token(Perm),
                }
                let of_perm = |x: &Perm| match x.card {
                    Some(r) => Model::Card(r, x.transformed),
                    None => Model::Token(x.clone()),
                };
                let what = text
                    .split("becomes a copy of ")
                    .nth(1)
                    .and_then(|r| r.split(", except").next())
                    .unwrap_or("")
                    .to_string();
                let model: Option<Model> = if text.contains("copy of that creature") {
                    // The creature just exiled (Secret Invasion): "up to one", so if none was,
                    // there is nothing to copy - not whatever left the battlefield last.
                    self.last_left
                        .as_ref()
                        .filter(|_| !text.contains("exile up to one") || self.ext.exiled_creatures > 0)
                        .map(of_perm)
                } else if let Some((_, b)) = self.ext.pair {
                    self.idx(b).map(|i| of_perm(&self.perms[i]))
                } else if what.contains("target") && !what.contains("creature") {
                    // "Up to one target artifact, non-Aura enchantment, or land" (Absorbing
                    // Man): the most valuable such permanent; he stays a 4/4 creature.
                    let cands: Vec<usize> = (0..self.perms.len())
                        .filter(|&i| {
                            let x = &self.perms[i];
                            i != s
                                && (x.is(T_ARTIFACT)
                                    || x.is(T_LAND)
                                    || x.is(T_ENCHANTMENT) && !x.subtypes.iter().any(|t| t == "aura"))
                                // (A target: not one with hexproof or shroud.)
                                && self.legal_now(ctx, &super::compile::ANY_PERMANENT, x.id)
                        })
                        .collect();
                    let bot = cands.iter().copied().max_by(|&a, &b| {
                        ai::perm_value(self, a)
                            .partial_cmp(&ai::perm_value(self, b))
                            .unwrap()
                    });
                    // (Announced as the trigger goes on the stack: `compile::copies_one_target`.)
                    let pick = self.perm_target(ctx, &super::compile::ANY_PERMANENT, |g| {
                        g.h_pick(me, &cands, "Becomes a copy of which permanent? (or none)", bot, true)
                    });
                    pick.map(|i| of_perm(&self.perms[i]))
                } else if until_next {
                    // "Up to one target creature on the battlefield or creature card in a
                    // graveyard" (Taskmaster), chosen as the trigger goes on the stack.
                    let any = &*super::compile::ANY_CREATURE;
                    let id = if !self.ext.announcing && self.ext.stored_targets.is_some() {
                        let ids = self.take_stored_slot().unwrap_or_default();
                        ids.first().copied()
                    } else {
                        let id = self.creature_or_card(ctx, s);
                        if self.ext.announcing {
                            match id {
                                Some(id) if subject_card(id).is_some() => {
                                    self.grave_target(ctx, |g| g.card_target_now(id));
                                }
                                Some(id) => {
                                    self.perm_target(ctx, any, |g| g.idx(id));
                                }
                                None => {}
                            }
                            return;
                        }
                        id
                    };
                    let model = match id.map(|id| (id, self.card_target_now(id))) {
                        Some((_, Some((o, k)))) => {
                            Some(Model::Card((o as u8, self.players[o].graveyard[k]), false))
                        }
                        Some((id, None)) if self.legal_now(ctx, any, id) => {
                            self.idx(id).map(|i| of_perm(&self.perms[i]))
                        }
                        _ => None,
                    };
                    model
                } else {
                    let any = !text.contains("you control");
                    let bot = ai::best_to_copy(self, me, any).filter(|&t| t != s);
                    // (Hall of Echoes: announced as the ability is activated.)
                    let one = super::compile::copies_one_target(&text);
                    let resolving = one && !self.ext.announcing && self.ext.stored_targets.is_some();
                    let pick = if resolving {
                        None
                    } else if self.is_human(me) {
                        // The player at the table says which creature.
                        let cands: Vec<usize> = (0..self.perms.len())
                            .filter(|&i| {
                                let x = &self.perms[i];
                                i != s
                                    && x.is_creature()
                                    && x.card.is_some()
                                    && (any || x.ctrl as usize == me)
                            })
                            .collect();
                        let optional = text.contains("up to one") || text.contains("you may");
                        self.h_pick(me, &cands, "Becomes a copy of which creature?", bot, optional)
                    } else {
                        bot
                    };
                    let pick = if one {
                        self.perm_target(ctx, &super::compile::OWN_CREATURE, |_| pick)
                    } else {
                        pick
                    };
                    pick.map(|t| of_perm(&self.perms[t]))
                };
                let Some(model) = model else { return };
                // How long it lasts.
                let ends = if text.contains("until end of turn") {
                    CopyEnds::Cleanup
                } else if until_next {
                    CopyEnds::NextTurn(me as u8)
                } else if text.contains("until ~ leaves the battlefield") {
                    match ctx.src.filter(|&id| self.idx(id).is_some()) {
                        Some(src) => CopyEnds::WhileOn(src),
                        // (The source already gone: the effect never starts.)
                        None => return,
                    }
                } else {
                    CopyEnds::Never
                };
                let keep_name = text.contains("except his name is ~")
                    || text.contains("except its name is ~");
                match model {
                    Model::Card(r, back) => self.become_copy(s, r, back, ends, keep_name),
                    Model::Token(m) => {
                        // A token that copies no card: its own values (CR 707.2, 111.4).
                        let i = s;
                        if self.perms[i].copy_back.is_none() {
                            let x = &self.perms[i];
                            let b = CopyBack {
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
                                keep_name: true,
                                ends,
                            };
                            self.perms[i].copy_back = Some(Box::new(b));
                        }
                        let x = &mut self.perms[i];
                        x.types = m.types & !T_TOKEN | x.types & T_TOKEN;
                        x.subtypes = m.subtypes.clone();
                        x.colors = m.colors;
                        x.base_p = m.base_p;
                        x.base_t = m.base_t;
                        x.kw = m.kw;
                        x.mv = m.mv;
                    }
                }
                // The exceptions, part of the copy (CR 707.9b).
                let s = match self.idx(s_id) {
                    Some(s) => s,
                    None => return,
                };
                let except = text.split(", except ").nth(1).unwrap_or("").to_string();
                let x = &mut self.perms[s];
                if except.contains("isn't legendary") {
                    x.types &= !T_LEGENDARY;
                }
                if except.contains("legendary") && !except.contains("isn't legendary") {
                    x.types |= T_LEGENDARY;
                }
                // "He's a legendary 4/4 Human Villain creature in addition to his other
                // types" (Absorbing Man); "he's a legendary Human Mercenary Villain
                // creature" (Taskmaster: those creature types instead).
                if let Some(desc) = except
                    .split("he's a legendary ")
                    .nth(1)
                    .and_then(|r| r.split(" creature").next())
                {
                    let mut words: Vec<&str> = desc.split_whitespace().collect();
                    if let Some((p, t)) = words.first().and_then(|w| w.split_once('/')) {
                        if let (Ok(p), Ok(t)) = (p.parse::<i16>(), t.parse::<i16>()) {
                            x.base_p = p;
                            x.base_t = t;
                            words.remove(0);
                        }
                    }
                    let in_addition = except.contains("in addition to his other types");
                    if !in_addition {
                        x.subtypes.clear();
                    }
                    for w in words {
                        if !x.subtypes.iter().any(|s| s == w) {
                            x.subtypes.push(w.to_string());
                        }
                    }
                    x.types |= T_CREATURE;
                }
                if except.contains("he has vigilance") {
                    x.kw |= VIGILANCE;
                }
                self.recalc();
            }
            Effect::Copy => {
                if text.contains("your next instant or sorcery")
                    || text.contains("you next cast an instant or sorcery")
                {
                    // A delayed trigger: the next instant or sorcery this turn is copied
                    // (Loki: only one with mana value up to his power).
                    let limit = if text.contains("less than or equal to ~'s power") {
                        (
                            self.src_perm(ctx).map(|x| x.p.max(0) as u8).unwrap_or(0),
                            ctx.src,
                        )
                    } else {
                        (u8::MAX, None)
                    };
                    self.players[me].copy_next.push(limit);
                } else if text.contains("when that mana is spent") {
                    // Pyromancer's Goggles: copies when its mana casts a red spell (`cast`).
                } else if text.contains("activated or triggered ability") {
                    // Echo: copy target ability of ours from a creature source on the stack
                    // (CR 707.10); ("from an artifact source": Scientist Supreme of A.I.M.).
                    // With none on the stack (the bots activate it after their ability has
                    // resolved), the last one that resolved this turn.
                    let artifact = text.contains("from an artifact source");
                    let fits = |g: &Game, q: &Pending| {
                        q.snapshot
                            .as_ref()
                            .or(q.source.and_then(|id| g.idx(id)).map(|i| &g.perms[i]))
                            .is_some_and(|x| if artifact { x.is(T_ARTIFACT) } else { x.is_creature() })
                    };
                    let on_stack = self.stack.iter().rev().find_map(|it| match &it.kind {
                        StackKind::Ability(q) if q.ctrl as usize == me && fits(self, q) => Some(q.clone()),
                        _ => None,
                    });
                    let last = on_stack.or_else(|| {
                        if artifact {
                            self.players[me].last_artifact_ability.clone()
                        } else {
                            self.players[me].last_ability.clone()
                        }
                    });
                    if let Some(last) = last {
                        self.pending.push(Pending {
                            ctrl: me as u8,
                            ..last
                        });
                    }
                } else if ctx.card.is_some_and(|c| !c.is_permanent())
                    || text.contains("copy that spell")
                    || text.contains("copy it")
                    || text.contains("copy target") && text.contains("spell")
                {
                    // "Copy it for each other instant and sorcery spell you've cast before it
                    // this turn" (Thousand-Year Storm).
                    let times = if text.contains("for each other instant and sorcery") {
                        self.players[me].inst_sorc_this_turn.saturating_sub(1) as usize
                    } else {
                        1
                    };
                    let spell = self.casting.or(self.players[me].last_spell);
                    if let Some(spell) = spell {
                        for _ in 0..times {
                            self.copy_spell(me, spell);
                        }
                    }
                }
                // Anything else ("copy those exiled cards") is read by other effects.
            }
            Effect::Empower(n) => {
                // "If excess damage was dealt this way, empower Jace X, where X is that
                // excess damage": no excess, no Jace.
                let k = if text.contains("that excess damage") {
                    stat(self.last_excess.max(0))
                } else if text.contains("number of creatures exiled this way") {
                    stat(self.ext.exiled_creatures.max(0) as i32)
                } else {
                    stat(self.x_value(ctx, n))
                };
                if k <= 0 && text.contains("excess damage") {
                    return;
                }
                let jace = self
                    .perms
                    .iter()
                    .position(|x| x.ctrl as usize == me && x.tok == Tok::Jace);
                let i = match jace {
                    Some(i) => i,
                    None => {
                        let Some(i) = self.new_token(me, me, None, Tok::Jace) else {
                            return;
                        };
                        // ("A blue Jace planeswalker token".)
                        self.perms[i].colors = 1 << 1;
                        self.after_enter(i);
                        self.perms
                            .iter()
                            .position(|x| x.ctrl as usize == me && x.tok == Tok::Jace)
                            .unwrap_or(i)
                    }
                };
                // (Doubling Season doubles the loyalty counters an effect puts on him.)
                let k = stat(self.counters_put(me, false, CounterKind::Other, k as i32));
                self.perms[i].loyalty = stat_add(self.perms[i].loyalty, k as i32);
                if k > 0 {
                    self.loyalty_added(i);
                }
            }
            Effect::Amass(n) => {
                // "Destroy up to one other target creature. Its controller amasses Goblins X,
                // where X is that creature's power" (Azog): the destroyed creature's player.
                let (me, k) = if text.contains("its controller amasses") {
                    match self.last_left.as_ref().filter(|_| self.last_destroyed > 0) {
                        Some(x) => (x.ctrl as usize, x.p.max(0) as i32),
                        None => return,
                    }
                } else if text.contains("that excess damage") {
                    (me, self.last_excess.max(0))
                } else {
                    (me, self.x_value(ctx, n))
                };
                if k <= 0 && text.contains("excess damage") {
                    return;
                }
                if !self.players[me].alive {
                    return;
                }
                let army = self
                    .perms
                    .iter()
                    .position(|x| x.ctrl as usize == me && x.tok == Tok::Army)
                    // Any Army you control counts, a nontoken or changeling one too (CR
                    // 701.47a).
                    .or_else(|| {
                        self.perms.iter().position(|x| {
                            x.ctrl as usize == me
                                && x.is_creature()
                                && x.subtypes.iter().any(|s| s == "army")
                        })
                    });
                // "Amass Goblins N": a 0/0 black Army that's also a Goblin - an Army already
                // there becomes one too (CR 701.47a) - so "other Goblins you control get
                // +1/+1" (Dropkick Bomber) counts it.
                let kind = text
                    .split("amass")
                    .nth(1)
                    .and_then(|r| r.trim_start_matches("es").split_whitespace().next())
                    .and_then(crate::restrict::subtype_word)
                    .map(crate::restrict::subtype_name)
                    .filter(|s| *s != "army");
                let i = match army {
                    Some(i) => i,
                    None => {
                        let Some(i) = self.new_token(me, me, None, Tok::Army) else {
                            return;
                        };
                        self.perms[i].colors = 1 << 2;
                        if let Some(s) = kind {
                            self.perms[i].subtypes.push(s.to_string());
                        }
                        let id = self.perms[i].id;
                        self.after_enter(i);
                        self.idx(id).unwrap_or(0)
                    }
                };
                if let Some(s) = kind.filter(|_| i < self.perms.len()) {
                    if !self.perms[i].subtypes.iter().any(|x| x == s) {
                        self.perms[i].subtypes.push(s.to_string());
                    }
                }
                if i < self.perms.len() {
                    self.last_targets = vec![self.perms[i].id];
                    self.add_counters(i, k);
                }
            }
            Effect::Goad => {
                let t = Target {
                    kind: Kind::Creature,
                    whose: Whose::Theirs,
                    mass: text.contains("each creature"),
                    other: false,
                    restricted: false,
                    restr: Default::default(),
                    // (Sifa Grent.)
                    count: if text.contains("goad up to two target creatures") { 2 } else { 1 },
                };
                for id in self.choose(ctx, &t, true) {
                    if let Some(i) = self.idx(id) {
                        self.perms[i].goad |= 1 << (me % 8);
                    }
                }
            }
            // "For each kind of counter on target permanent or player, give that permanent
            // or player another counter of that kind" (Powerful Broker): one target only.
            Effect::Proliferate if text.contains("another counter of that kind") => {
                // The target announced as the ability was activated (S3a): a permanent or a
                // player, still a legal one (CR 608.2b).
                let stored = if !self.ext.announcing && self.ext.stored_targets.is_some() {
                    self.take_stored_slot()
                } else {
                    None
                };
                let stored = stored.map(|ids| {
                    ids.first()
                        .copied()
                        .filter(|&id| self.target_legal_now(ctx, &super::compile::ANY_PERMANENT, id))
                });
                let kinds = |x: &Perm| {
                    (x.counters > 0) as i32
                        + (x.is(T_PLANESWALKER) && x.loyalty > 0) as i32
                        + (x.hone > 0) as i32
                        + (x.other_counters > 0 && !x.is(T_SAGA)) as i32
                };
                let cands: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| self.perms[i].ctrl as usize == me && kinds(&self.perms[i]) > 0)
                    .collect();
                let best = cands.iter().copied().max_by(|&a, &b| {
                    (kinds(&self.perms[a]), ai::perm_value(self, a))
                        .partial_cmp(&(kinds(&self.perms[b]), ai::perm_value(self, b)))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let pick = match stored {
                    Some(id) => id.and_then(|id| self.idx(id)),
                    None => self.h_pick(
                        me,
                        &cands,
                        "Another counter of each kind on which?",
                        best,
                        false,
                    ),
                };
                if self.ext.announcing && pick.is_some() {
                    self.perm_target(ctx, &super::compile::ANY_PERMANENT, |_| pick);
                    return;
                }
                if let Some(i) = pick {
                    self.targeted = true;
                    self.last_targets = vec![self.perms[i].id];
                    let x = &mut self.perms[i];
                    if x.counters > 0 {
                        x.counters += 1;
                    }
                    if x.is(T_PLANESWALKER) && x.loyalty > 0 {
                        x.loyalty += 1;
                    }
                    if x.hone > 0 {
                        x.hone += 1;
                    }
                    let other = x.other_counters > 0 && !x.is(T_SAGA);
                    let id = x.id;
                    if other {
                        self.add_other_counters(i, 1);
                    }
                    // Adding the counter can remove permanents (a trigger it sets off), so
                    // the permanent is looked up again by id.
                    if let Some(i) = self.perms.iter().position(|q| q.id == id) {
                        if self.perms[i].is(T_PLANESWALKER) && self.perms[i].loyalty > 1 {
                            self.loyalty_added(i);
                        }
                    }
                    self.recalc();
                } else if let Some(o) = if let Some(id) = stored {
                    id.and_then(subject_player)
                } else {
                    let poisoned: Vec<usize> = self
                        .opponents(me)
                        .into_iter()
                        .filter(|&o| self.players[o].poison > 0 && !self.player_hexproof(o))
                        .collect();
                    let bot = poisoned
                        .iter()
                        .copied()
                        .max_by_key(|&o| self.players[o].poison);
                    // (The player at the table says which poisoned opponent.)
                    if poisoned.len() > 1 {
                        self.h_choose(
                            me,
                            "Another poison counter for which opponent?",
                            || {
                                poisoned
                                    .iter()
                                    .map(|&o| format!("P{} ({} poison)", o, self.players[o].poison))
                                    .collect()
                            },
                            bot.and_then(|o| poisoned.iter().position(|&q| q == o)),
                            false,
                        )
                        .and_then(|k| poisoned.get(k).copied())
                    } else {
                        bot
                    }
                } {
                    // No permanent of ours has a counter: a poisoned opponent.
                    if self.ext.announcing {
                        self.player_target(ctx, |_| Some(o));
                        return;
                    }
                    self.players[o].poison += 1;
                }
            }
            Effect::Proliferate => {
                // "Proliferate X times, where X is the number of planeswalker types among
                // planeswalkers you control" (Tam, the Possibility).
                let times = if text
                    .contains("proliferate x times, where x is the number of planeswalker types")
                {
                    let mut kinds: Vec<&String> = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.is(T_PLANESWALKER))
                        .flat_map(|x| x.subtypes.iter())
                        .collect();
                    kinds.sort();
                    kinds.dedup();
                    kinds.len()
                } else {
                    1
                };
                for _ in 0..times {
                    // By id: plan counters can fire abilities that change the board.
                    let ids: Vec<u32> = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me)
                        .map(|x| x.id)
                        .collect();
                    for id in ids {
                        let Some(i) = self.idx(id) else { continue };
                        let x = &mut self.perms[i];
                        if x.counters > 0 {
                            x.counters += 1;
                        }
                        if x.is(T_PLANESWALKER) && x.loyalty > 0 {
                            x.loyalty += 1;
                        }
                        if x.hone > 0 {
                            x.hone += 1;
                        }
                        if x.other_counters > 0 && !x.is(T_SAGA) {
                            self.add_other_counters(i, 1);
                        }
                        if self.perms[i].is(T_PLANESWALKER)
                            && self.perms[i].loyalty > 1
                            && self.perms[i].ctrl as usize == me
                        {
                            self.loyalty_added(i);
                        }
                    }
                    for o in self.opponents(me) {
                        if self.players[o].poison > 0 {
                            self.players[o].poison += 1;
                        }
                    }
                }
            }
            Effect::ExtraCombat => {
                if self.active == me {
                    self.players[me].extra_combats = (self.players[me].extra_combats + 1).min(3);
                    // "An additional combat phase followed by an additional main phase".
                    if text.contains("followed by an additional main phase") {
                        self.players[me].extra_mains = (self.players[me].extra_mains + 1).min(3);
                    }
                }
            }
            Effect::Blink => {
                // "Exile two target creatures and/or lands you control, then return them".
                // ("Exile up to two other target nonland permanents you control" - Elrond,
                // Moon-Reader: two as well.)
                let times = if text.contains("exile two target") || text.contains("exile up to two ") {
                    2
                } else {
                    1
                };
                let mut done: Vec<u32> = Vec::new();
                let delayed = text.contains("at the beginning of the next end step");
                // "Up to two other target nonland permanents you control" (Elrond): one slot
                // of up to two, announced as the ability is activated (S3a).
                let mut listed: Option<std::collections::VecDeque<u32>> = None;
                // ("Exile two target creatures and/or lands you control" - Gone Fishing: two.)
                let two = super::compile::blinks_two(&text);
                if two || super::compile::blinks_up_to_two(&text) {
                    let t: &Target = if two {
                        &super::compile::OWN_PERMANENT
                    } else {
                        &super::compile::OWN_OTHER_NONLAND
                    };
                    if self.ext.announcing {
                        let types = blink_types(&text);
                        for _ in 0..times {
                            let pick = self.h_blink(me, ctx.src, types, !delayed, !two, &done, false);
                            let pick = pick.or_else(|| {
                                (two && !self.is_human(me)).then_some(())?;
                                self.other_blink(me, ctx.src, types, &done)
                            });
                            let Some(i) = pick else { break };
                            done.push(self.perms[i].id);
                            self.perm_target(ctx, t, |_| Some(i));
                        }
                        return;
                    }
                    if self.ext.stored_targets.is_some() {
                        let ids = self.take_stored_slot().unwrap_or_default();
                        let n = ids.len();
                        let legal: std::collections::VecDeque<u32> =
                            ids.into_iter().filter(|&id| self.legal_now(ctx, t, id)).collect();
                        if legal.len() < n {
                            self.note(|| "    (a target is gone or no longer legal)".into());
                        }
                        listed = Some(legal);
                    }
                }
                for _ in 0..times {
                    let target = if let Some(l) = &mut listed {
                        l.pop_front().and_then(|id| self.idx(id))
                    } else if text.contains("~") && !text.contains("target") {
                        self.src_idx(ctx)
                    } else {
                        // "Exile (another / up to one) target creature you control": not
                        // itself.
                        let src = ctx.src.filter(|_| text.contains("target"));
                        let types = blink_types(&text);
                        // "Target nontoken artifact or creature" (The Mighty Thor): not only
                        // your own - a player at the table may pick an opponent's (the bot
                        // keeps to its own permanents).
                        let any = !text
                            .split("exile ")
                            .nth(1)
                            .and_then(|r| r.split([',', '.']).next())
                            .unwrap_or("you control")
                            .contains("you control");
                        let pick = |g: &Self| {
                            g.h_blink(
                                me,
                                src,
                                types,
                                !delayed,
                                text.contains("up to one") || text.contains("up to two"),
                                &done,
                                any,
                            )
                        };
                        let chosen = if super::compile::targets_what_you_own(&text) {
                            // "Another target creature you own" (Charming Prince): one an
                            // opponent controls too.
                            self.perm_target(ctx, &super::compile::ANOTHER_CREATURE, |g| {
                                let cands = g.owned_targets(ctx);
                                let bot = ai::owned_blink(g, me, &cands, !delayed).map(|x| x.1);
                                g.h_pick(me, &cands, "Exile and return which creature you own?", bot, false)
                            })
                        } else if times == 1 {
                            self.blink_target(ctx, types, pick)
                        } else {
                            pick(self)
                        };
                        chosen.or_else(|| {
                            // "Two target ...": two of them whenever two are legal - the
                            // other one a tapped land (it comes back untapped) if nothing
                            // gains more.
                            // (The player at the table was asked: nothing is chosen for
                            // them.)
                            // (Not "up to two" - Elrond: none or one is a choice too.)
                            (times == 2 && !self.is_human(me) && !text.contains("up to two"))
                                .then_some(())?;
                            self.other_blink(me, src, types, &done)
                        })
                    };
                    let Some(i) = target else { break };
                    let x = self.perms[i].clone();
                    let (Some(r), Tok::None) = (x.own_card(), x.tok) else {
                        // (A token ceases to exist; the other target is still blinked.)
                        self.leave(i, Zone::Exile, false);
                        continue;
                    };
                    // A commander is exiled like anything else: returned at once it comes
                    // back still the commander (state-based actions aren't checked in
                    // between); returned later, its owner may move it to the command zone
                    // meanwhile (`commanders_away`, CR 903.9a).
                    self.leave(i, Zone::Exile, false);
                    let owner = x.owner as usize;
                    let back_ctrl = if text.contains("under your control") {
                        me
                    } else if text.contains("under its owner's control")
                        || text.contains("under their owner's control")
                    {
                        owner
                    } else {
                        x.ctrl as usize
                    };
                    // "Return it ... at the beginning of the next end step".
                    if text.contains("at the beginning of the next end step") {
                        self.ext.delayed.push(Delayed::Return {
                            phase: Phase::End,
                            owner: x.owner,
                            card: r.1,
                            ctrl: back_ctrl as u8,
                            from_graveyard: false,
                            other_counters: 0,
                        });
                        continue;
                    }
                    if let Some(j) = self.return_from_exile(owner, r.1, back_ctrl) {
                        // "Return that card to the battlefield tapped".
                        if text.contains("to the battlefield tapped") {
                            self.perms[j].tapped = true;
                        }
                        done.push(self.perms[j].id);
                    }
                }
            }
            // "Search your hand and/or library for a Dragon card and put it onto the
            // battlefield" (Last Light of Durin's Day): the best one in hand, else the
            // library's.
            Effect::Tutor if text.contains("search your hand and/or library for a") => {
                let plain = text.replace("search your hand and/or library", "search your library");
                let sub = plain
                    .split("search your library for a")
                    .nth(1)
                    .map(|s| s.trim_start_matches('n').trim_start())
                    .and_then(|s| s.split(" card").next())
                    .unwrap_or("")
                    .to_string();
                let pl = &self.players[me];
                let in_hand = (0..pl.hand.len())
                    .filter(|&h| pl.cards[pl.hand[h] as usize].has_subtype(&sub))
                    .max_by(|&a, &b| {
                        pl.cards[pl.hand[a] as usize]
                            .value
                            .total_cmp(&pl.cards[pl.hand[b] as usize].value)
                    });
                let in_hand = if self.is_human(me) {
                    let cands: Vec<usize> = (0..pl.hand.len())
                        .filter(|&h| pl.cards[pl.hand[h] as usize].has_subtype(&sub))
                        .collect();
                    self.h_card(
                        me,
                        me,
                        Pile::Hand,
                        &cands,
                        "Put a card from your hand onto the battlefield? (or none: search \
                         your library)",
                        in_hand,
                        true,
                    )
                } else {
                    in_hand
                };
                if let Some(h) = in_hand {
                    let c = self.players[me].hand.remove(h);
                    self.enter_card(me, c, me, false);
                } else if let Some(k) = self.h_tutor(me, &plain, &ctx.card_restr) {
                    let c = self.players[me].library.remove(k);
                    let mut lib = std::mem::take(&mut self.players[me].library);
                    lib.shuffle(&mut self.rng);
                    self.players[me].library = lib;
                    self.enter_card(me, c, me, false);
                }
            }
            Effect::Tutor => {
                // "Search your library and/or graveyard for ..." (Vision Quest): the best
                // card of the kind in either; from the graveyard when it's at least as good.
                let from_gy = if text.contains("search your library and/or graveyard for") {
                    let plain = text.replace(
                        "search your library and/or graveyard",
                        "search your library",
                    );
                    let worth = |g: &Self, k: usize| {
                        let pl = &g.players[me];
                        ai::card_worth(g, me, &pl.cards[pl.library[k] as usize])
                    };
                    let lib =
                        ai::tutor_choice(self, me, &plain, &ctx.card_restr).map(|k| worth(self, k));
                    let pl = &mut self.players[me];
                    pl.library.swap_with(&mut pl.graveyard);
                    let gy = ai::tutor_choice(self, me, &plain, &ctx.card_restr)
                        .map(|k| (k, worth(self, k)));
                    let pl = &mut self.players[me];
                    pl.library.swap_with(&mut pl.graveyard);
                    let bot = gy.filter(|g| lib.is_none_or(|l| g.1 >= l)).map(|g| g.0);
                    if self.is_human(me) {
                        let pl = &mut self.players[me];
                        pl.library.swap_with(&mut pl.graveyard);
                        let cands = ai::tutor_candidates(self, me, &plain, &ctx.card_restr);
                        let pl = &mut self.players[me];
                        pl.library.swap_with(&mut pl.graveyard);
                        self.h_card(
                            me,
                            me,
                            Pile::Graveyard,
                            &cands,
                            "Take a card from your graveyard? (or none: search your library)",
                            bot,
                            true,
                        )
                    } else {
                        bot
                    }
                } else {
                    None
                };
                let found = match from_gy {
                    Some(k) => {
                        let c = self.players[me].graveyard.remove(k);
                        self.emit(Ev::LeavesGraveyard, me, None);
                        Some(c)
                    }
                    None => self.h_tutor(me, &text, &ctx.card_restr).map(|k| {
                        let c = self.players[me].library.remove(k);
                        let mut lib = std::mem::take(&mut self.players[me].library);
                        lib.shuffle(&mut self.rng);
                        self.players[me].library = lib;
                        c
                    }),
                };
                if let Some(c) = found {
                    if text.contains("onto the battlefield")
                        && self.players[me].cards[c as usize].is_permanent()
                    {
                        let i = self.enter_card(me, c, me, false);
                        // "Put it onto the battlefield with X additional +1/+1 counters. If X
                        // is 4 or greater, it gains haste until end of turn" (Vision Quest).
                        if let (Some(i), true) =
                            (i, text.contains("with x additional +1/+1 counters"))
                        {
                            let x = self.cur_x.unwrap_or(0).max(0);
                            self.perms[i].counters = stat_add(self.perms[i].counters, x as i32);
                            if x >= 4 && text.contains("if x is 4 or greater, it gains haste") {
                                let ts = self.stamp();
                                self.perms[i].grant_eot(HASTE, ts);
                            }
                            self.recalc();
                        }
                    } else if text.contains(", exile it, then shuffle") {
                        // "Search your library for an artifact card, exile it" (Hoarding
                        // Dragon): the card waits in exile, linked to the source.
                        self.players[me].exile.push(c);
                        if let Some(s) = self.src_idx(ctx) {
                            self.perms[s].exiled_with.push((me as u8, (me as u8, c)));
                        }
                    } else if text.contains("on top") {
                        self.players[me].library.push(c);
                    } else if text.contains("put that card into your graveyard")
                        || text.contains("put it into your graveyard")
                    {
                        self.put_in_graveyard(me, c);
                    } else {
                        self.players[me].hand.push(c);
                    }
                    // "... put it into your hand, shuffle, then discard a card at random".
                    if text.contains("then discard a card at random") {
                        let n = self.players[me].hand.len();
                        if n > 0 {
                            let h = self.rand(n);
                            let c = self.players[me].hand.remove(h);
                            self.put_discarded(me, c);
                            self.mbc_random(me);
                        }
                    }
                }
                // "If you control ten or more Gates with different names, you win the game"
                // (Maze's End).
                if text.contains("if you control ten or more gates with different names, you win") {
                    let mut names: Vec<&str> = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && x.subtypes.iter().any(|t| t == "gate"))
                        .filter_map(|x| x.card.map(|r| self.card(r).name.as_str()))
                        .collect();
                    names.sort_unstable();
                    names.dedup();
                    let opps = self.opponents(me);
                    if names.len() >= 10
                        && !opps
                            .iter()
                            .any(|&o| self.players[o].alive && self.cant_lose(o))
                    {
                        self.note(|| format!("P{} wins the game with ten Gates", me));
                        for o in opps {
                            self.players[o].alive = false;
                        }
                    }
                }
            }
            Effect::FreeSpell
                if text.contains("onto the battlefield")
                    && (text.contains("cards of your library")
                        || text.contains("from the top of your library until")) =>
            {
                self.dig_onto_battlefield(ctx);
            }
            // "Exile the top card of each player's library, then you may cast any number of
            // spells from among those cards without paying their mana costs" (Etali), "look
            // at the top six cards ... you may cast a spell from among them" (Cosmic Cube),
            // "target opponent exiles the top five cards ... cast up to two" (Doom Reigns
            // Supreme): from those libraries, not the hand.
            Effect::FreeSpell if free_from_top_of(&text).is_some() => {
                let spec = free_from_top_of(&text).unwrap_or_default();
                self.free_from_top(ctx, spec);
            }
            // Uldaros Theorix: "exile up to one target nonland card of each card type from
            // your graveyard. Copy those cards. You may cast any number of spells with total
            // mana value 6 or less from among the copies" - permanents become tokens.
            Effect::FreeSpell
                if text.contains("from among the copies") && text.contains("of each card type") =>
            {
                self.cast_graveyard_copies(ctx);
            }
            // Copies of the cards exiled to pay for it (Baron Helmut Zemo).
            Effect::FreeSpell if self.free_cast_elsewhere(ctx) => {}
            Effect::FreeSpell => {
                let limit = text
                    .split("mana value ")
                    .nth(1)
                    .and_then(|r| r.split_whitespace().next())
                    .and_then(|w| w.parse::<u8>().ok())
                    .unwrap_or(4);
                if text.contains("top card") || text.contains("exile the top") {
                    // Impulse: reveal the top card and cast it if it's a spell.
                    if let Some(&c) = self.players[me].library.last() {
                        let sc = &self.players[me].cards[c as usize];
                        if !sc.is(T_LAND) {
                            self.players[me].library.pop();
                            self.players[me].hand.push(c);
                            let h = self.players[me].hand.len() - 1;
                            if sc.mv <= limit.max(6) {
                                self.cast(
                                    me,
                                    super::Src::Hand(h),
                                    super::CastOpts {
                                        free: true,
                                        ..Default::default()
                                    },
                                );
                            }
                        }
                    }
                } else if let Some(h) = {
                    let bot = ai::free_spell_choice(self, me, limit);
                    if self.is_human(me) {
                        // The player at the table says which card (or none).
                        let pl = &self.players[me];
                        let cands: Vec<usize> = (0..pl.hand.len())
                            .filter(|&h| {
                                let c = &pl.cards[pl.hand[h] as usize];
                                !c.is(T_LAND) && c.mv <= limit && !ai::is_reactive_only(c)
                            })
                            // (One without a legal target can't be cast, CR 601.2c.)
                            .filter(|&h| self.free_cast_legal(me, (me as u8, pl.hand[h])))
                            .collect();
                        self.h_hand_card(
                            me,
                            &cands,
                            "Cast which card from your hand without paying its mana cost? (or none)",
                            bot,
                        )
                    } else {
                        bot
                    }
                } {
                    self.cast(
                        me,
                        super::Src::Hand(h),
                        super::CastOpts {
                            free: true,
                            ..Default::default()
                        },
                    );
                }
            }
            Effect::Prepared => {
                // Only creatures with prepare spells can become prepared (CR 722).
                let can = |g: &Self, i: usize| {
                    let x = &g.perms[i];
                    x.is_creature()
                        && x.card.is_some_and(|r| {
                            g.card(r)
                                .back
                                .as_ref()
                                .is_some_and(|b| b.kind == BackKind::Prepare)
                        })
                };
                if text.contains("each creature you control becomes prepared") {
                    // (Codie, Ravenous Codex.)
                    for i in 0..self.perms.len() {
                        if self.perms[i].ctrl as usize == me && can(self, i) {
                            self.perms[i].prepared = true;
                        }
                    }
                } else if text.contains("target creature") {
                    // "Target creature (that attacked this turn) becomes prepared" (Hexhaven
                    // Dueling Arena): one of yours with a prepare spell that isn't prepared.
                    let attacked = text.contains("target creature that attacked this turn");
                    let cands: Vec<usize> = (0..self.perms.len())
                        .filter(|&i| {
                            let x = &self.perms[i];
                            x.ctrl as usize == me
                                && !x.prepared
                                && can(self, i)
                                && (!attacked || x.attacked_turn)
                        })
                        .collect();
                    let t = &*super::compile::ANY_CREATURE;
                    let pick = self.perm_target(ctx, t, |g| {
                        g.h_pick(
                            me,
                            &cands,
                            "Which creature becomes prepared?",
                            cands.first().copied(),
                            false,
                        )
                    });
                    if self.ext.announcing {
                        return;
                    }
                    // (On resolution it must still be able to become prepared.)
                    if let Some(i) = pick.filter(|&i| can(self, i) && (!attacked || self.perms[i].attacked_turn)) {
                        let id = self.perms[i].id;
                        self.actor = me as u8;
                        self.emit_targeted(id);
                        if let Some(i) = self.idx(id) {
                            self.perms[i].prepared = true;
                        }
                    }
                } else if let Some(i) = self.src_idx(ctx) {
                    if can(self, i) {
                        self.perms[i].prepared = true;
                    }
                } else if let Some(i) = {
                    let bot = ai::best_preparable(self, me);
                    if self.is_human(me) {
                        let cands: Vec<usize> = (0..self.perms.len())
                            .filter(|&i| {
                                let x = &self.perms[i];
                                x.ctrl as usize == me && !x.prepared && can(self, i)
                            })
                            .collect();
                        self.h_pick(me, &cands, "Which creature becomes prepared?", bot, false)
                    } else {
                        bot
                    }
                } {
                    self.perms[i].prepared = true;
                }
            }
            // "Whenever enchanted creature attacks or blocks, attach any number of target
            // Equipment you control to it" (Super-Soldier Serum): your Equipment moves onto
            // the creature this Aura enchants.
            Effect::Attach if super::compile::equips_its_host(&text) => {
                let Some(host) = self.src_perm(ctx).and_then(|s| s.attached) else {
                    return;
                };
                let any = &*super::compile::ANY_PERMANENT;
                let gear = self.many_targets(ctx, any, |g| {
                    let (all, bot) = g.gear_for(ctx, host, false);
                    let ask = "Attach any number of Equipment to the enchanted creature";
                    let picks = g.h_pick_n(me, &all, ask, &bot, 0, all.len());
                    picks.iter().map(|&i| g.perms[i].id).collect()
                });
                if let Some(gear) = gear.filter(|_| self.idx(host).is_some()) {
                    self.attach_all(me, &gear, host);
                }
            }
            // "Attach target Equipment you control to up to one target creature you control"
            // (Iron Hills Stalwart), "attach up to one target Equipment ... to target creature
            // ..." (Swordsman): both chosen as the trigger goes on the stack, one slot of two
            // ids; it moves only if both are still legal (CR 608.2b).
            Effect::Attach if super::compile::moves_target_equipment(&text) => {
                let own = &*super::compile::OWN_CREATURE;
                let any = &*super::compile::ANY_PERMANENT;
                let (e, c) = if !self.ext.announcing && self.ext.stored_targets.is_some() {
                    let ids = self.take_stored_slot().unwrap_or_default();
                    let e = ids.first().copied().filter(|&id| self.legal_now(ctx, any, id));
                    let e = e.and_then(|id| self.idx(id)).filter(|&i| {
                        self.perms[i].ctrl as usize == me && self.perms[i].is(T_EQUIPMENT)
                    });
                    let c = ids.get(1).copied().filter(|&id| self.legal_now(ctx, own, id));
                    (e, c.and_then(|id| self.idx(id)))
                } else {
                    let gear: Vec<usize> = (0..self.perms.len())
                        .filter(|&i| {
                            let x = &self.perms[i];
                            x.ctrl as usize == me && x.is(T_EQUIPMENT)
                        })
                        .collect();
                    // (The bot moves only a free one.)
                    let free = ai::unattached_equipment(self, me).filter(|e| gear.contains(e));
                    let e = self.h_pick(me, &gear, "Attach which Equipment? (or none)", free, true);
                    let c = e.and_then(|e| {
                        let eid = self.perms[e].id;
                        let mine = self.own_targets(ctx, Some(eid));
                        let best = ai::equip_target(self, me, eid).filter(|c| mine.contains(c));
                        self.h_pick(
                            me,
                            &mine,
                            "Attach it to which creature?",
                            best,
                            text.contains("to up to one"),
                        )
                    });
                    (e, c)
                };
                if self.ext.announcing {
                    for i in [e, c].into_iter().flatten() {
                        self.perm_target(ctx, any, |_| Some(i));
                    }
                    return;
                }
                if let (Some(e), Some(c)) = (e, c) {
                    let id = self.perms[c].id;
                    self.attach_to(e, id);
                    self.recalc();
                }
            }
            // "Attach any number of target Equipment you control to target creature you
            // control. When one or more Equipment become attached to that creature this way,
            // that creature deals damage equal to its power ..." (Thorin, Mountain-king): the
            // bot's best creature gets every Equipment that isn't on a creature. The damage is
            // a reflexive trigger's (`compile::reflexive_view`), if any became attached.
            Effect::Attach if super::compile::equips_a_target(&text) => {
                let any = &*super::compile::ANY_PERMANENT;
                self.ext.attached_this_way = 0;
                // (One slot: the creature first. The player at the table may move Equipment
                // off other creatures too.)
                let ids = self.many_targets(ctx, any, |g| {
                    let mut mine = g.own_creatures(me, None);
                    mine.retain(|&i| g.legal_now(ctx, any, g.perms[i].id));
                    let best = ai::choose_friends(g, me, &mine, 1).first().copied();
                    let Some(c) = g.h_pick(me, &mine, "Attach to which creature?", best, false) else {
                        return Vec::new();
                    };
                    let cid = g.perms[c].id;
                    let (all, bot) = g.gear_for(ctx, cid, true);
                    let picks = g.h_pick_n(me, &all, "Attach any number of Equipment to it", &bot, 0, all.len());
                    std::iter::once(cid).chain(picks.iter().map(|&i| g.perms[i].id)).collect()
                });
                let Some((&cid, gear)) = ids.as_deref().and_then(|v| v.split_first()) else {
                    return;
                };
                // (The creature gone or no longer ours: nothing moves. An Equipment that has
                // taken its place in the list isn't one.)
                if self.idx(cid).is_some_and(|c| self.perms[c].is_creature() && self.perms[c].ctrl as usize == me) {
                    self.ext.attached_this_way = self.attach_all(me, gear, cid);
                    self.targeted = true;
                    self.last_targets = vec![cid];
                }
            }
            // "Return ~ from your graveyard to the battlefield ... Then you may attach an
            // Equipment you control to him" (Winter Soldier, Icy Assassin): to him only; the
            // bot moves an Equipment that isn't on a creature.
            Effect::Attach if text.contains("you may attach an equipment you control to him") => {
                let Some(h) = self.perms.iter().rposition(|x| {
                    x.ctrl as usize == me && x.card.is_some() && x.card == ctx.card_ref
                }) else {
                    return;
                };
                let hid = self.perms[h].id;
                let gear: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.ctrl as usize == me && x.is(T_EQUIPMENT) && x.attached != Some(hid)
                    })
                    .collect();
                let free = ai::unattached_equipment(self, me).filter(|e| gear.contains(e));
                if let Some(e) =
                    self.h_pick(me, &gear, "Attach which Equipment? (or none)", free, true)
                {
                    self.attach_to(e, hid);
                    self.recalc();
                }
            }
            // "You may put an artifact card from your hand onto the battlefield. If it's an
            // Equipment, attach it to ~" (The Invincible Iron Man): the best artifact card
            // in hand, for free; only that card is attached, and only to the source.
            Effect::Attach
                if text.contains(
                    "you may put an artifact card from your hand onto the battlefield",
                ) =>
            {
                let pl = &self.players[me];
                let cands: Vec<usize> = (0..pl.hand.len())
                    .filter(|&h| pl.cards[pl.hand[h] as usize].is(T_ARTIFACT))
                    .collect();
                let best = cands.iter().copied().max_by(|&a, &b| {
                    let v = |h: usize| pl.cards[pl.hand[h] as usize].value;
                    v(a).total_cmp(&v(b))
                });
                let Some(h) = self.h_hand_card(
                    me,
                    &cands,
                    "Put which artifact from your hand onto the battlefield? (or none)",
                    best,
                ) else {
                    return;
                };
                let c = self.players[me].hand.remove(h);
                let src = ctx.src.filter(|&id| self.idx(id).is_some());
                if let Some(i) = self.enter_card(me, c, me, false) {
                    if self.perms[i].is(T_EQUIPMENT)
                        && text.contains("if it's an equipment, attach it to ~")
                    {
                        if let Some(s) = src {
                            self.attach_to(i, s);
                        }
                    }
                    self.recalc();
                }
            }
            // "If it's a Dwarf, you may attach an Equipment you control to it" (Vow to
            // Erebor): only to the creature just targeted, only if it is one, and any
            // Equipment you control (the bot moves only a free one).
            Effect::Attach
                if text.contains("if it's a")
                    && text.contains("you may attach an equipment you control to it") =>
            {
                let Some(host) = self.last_targets.iter().rev().find_map(|&id| self.idx(id)) else {
                    return;
                };
                let kind = text
                    .split("if it's a ")
                    .nth(1)
                    .and_then(|r| r.split([',', ' ']).next())
                    .unwrap_or("");
                if !self.perms[host].subtypes.iter().any(|s| s == kind) {
                    return;
                }
                let hid = self.perms[host].id;
                let gear: Vec<usize> = (0..self.perms.len())
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.ctrl as usize == me && x.is(T_EQUIPMENT) && x.attached != Some(hid)
                    })
                    .collect();
                let free = ai::unattached_equipment(self, me).filter(|e| gear.contains(e));
                if let Some(e) =
                    self.h_pick(me, &gear, "Attach which Equipment? (or none)", free, true)
                {
                    self.attach_to(e, hid);
                    self.recalc();
                }
            }
            // "Attach ~ to up to one target creature you control" (Sting).
            Effect::Attach if super::compile::hones_and_attaches(&text) => {
                let c = self.perm_target(ctx, &super::compile::OWN_CREATURE, |g| {
                    let mine = g.own_targets(ctx, None);
                    let best = ctx.src.and_then(|s| ai::equip_target(g, me, s)).filter(|c| mine.contains(c));
                    g.h_pick(me, &mine, "Attach it to which creature? (or none)", best, true)
                });
                if let (Some(c), Some(e), false) = (c, self.src_idx(ctx), self.ext.announcing) {
                    let cid = self.perms[c].id;
                    self.attach_to(e, cid);
                }
            }
            Effect::Attach => {
                let src = self.src_idx(ctx);
                let equipment = src
                    .filter(|&i| self.perms[i].is(T_EQUIPMENT | T_AURA))
                    .or_else(|| ai::unattached_equipment(self, me));
                // "Create a Dwarf token, then attach this Equipment to it", "attach it to the
                // amassed Army": the creature just made.
                let to_new = [
                    " to it",
                    " to that creature",
                    " to the amassed army",
                    " to the token",
                ]
                .iter()
                .any(|w| text.contains(w));
                let made = self
                    .last_targets
                    .iter()
                    .rev()
                    .find_map(|&id| self.idx(id))
                    .filter(|_| to_new);
                // "Attach it to target Dwarf you control": only one of those.
                let named = text
                    .split(" to target ")
                    .nth(1)
                    .filter(|_| text.contains("attach") && made.is_none())
                    .map(|p| p.split(['.', ';']).next().unwrap_or(p));
                if let Some(p) = named {
                    let t = crate::abilities::target_of(p, false);
                    let t = Target {
                        whose: Whose::Yours,
                        ..t
                    };
                    // Announced (`SlotKind::Perm`): the creature chosen as the trigger went
                    // on the stack, if it is still a legal target (CR 608.2b).
                    let c = self.perm_target(ctx, &t, |g| {
                        let cands = g.candidates(ctx, &t, false);
                        let ai_pick = ai::choose_friends(g, me, &cands, 1).first().copied();
                        g.h_pick(me, &cands, "Attach it to which creature?", ai_pick, false)
                    });
                    let Some(c) = c else {
                        return;
                    };
                    // ("Untap that creature" after it - Super Suit - is this one.)
                    self.targeted = true;
                    self.last_targets = vec![self.perms[c].id];
                    if let Some(e) = equipment {
                        let cid = self.perms[c].id;
                        self.attach_to(e, cid);
                    }
                    return;
                }
                if let Some(e) = equipment {
                    let eid = self.perms[e].id;
                    if let Some(c) = made.or_else(|| {
                        let mine = self.own_creatures(me, None);
                        self.h_pick(
                            me,
                            &mine,
                            "Attach it to which creature?",
                            ai::equip_target(self, me, eid),
                            false,
                        )
                    }) {
                        let cid = self.perms[c].id;
                        if let Some(e) = self.idx(eid) {
                            self.attach_to(e, cid);
                        }
                    }
                }
            }
            // Doublers work while the permanent is in play (`doubles`).
            Effect::Doubler(_) => {}
            Effect::Fog => self.fog = true,
            // "You may cast that card. If you don't, ~ deals 2 damage to each opponent".
            Effect::Dig if text.contains("you may cast that card. if you don't, ") => {
                self.cast_or_else(ctx)
            }
            // Impulse draws: the cards are exiled and may be played for a while.
            Effect::Dig if impulse_of(&text).is_some() => {
                let imp = impulse_of(&text).unwrap_or_default();
                self.impulse(ctx, imp);
            }
            // (Handled with its "onto the battlefield" part: `dig_onto_battlefield`.)
            Effect::Dig
                if text.contains("until you reveal")
                    && text.contains("otherwise, put it into your hand") => {}
            Effect::Dig => {
                let n = text
                    .split("top ")
                    .nth(1)
                    .and_then(|r| r.split_whitespace().next())
                    .and_then(|w| match w {
                        "two" => Some(2),
                        "three" => Some(3),
                        "four" => Some(4),
                        "five" => Some(5),
                        "six" => Some(6),
                        "seven" => Some(7),
                        _ => w.parse().ok(),
                    })
                    .unwrap_or(3usize);
                // "Mill four cards, then put all Elf cards from among them into your hand":
                // the milled cards, only the kind named. (Rapid Rescue: "a permanent card from
                // among the milled cards".)
                if text.contains("mill")
                    && (text.contains("from among them")
                        || text.contains("from among the milled cards")
                        || text.contains("from among those cards into your hand"))
                {
                    let milled = text
                        .split("mill ")
                        .nth(1)
                        .and_then(|r| r.split_whitespace().next())
                        .and_then(|w| match w {
                            "two" => Some(2),
                            "three" => Some(3),
                            "four" => Some(4),
                            "five" => Some(5),
                            "six" => Some(6),
                            _ => w.parse().ok(),
                        })
                        .unwrap_or(3usize);
                    let d = self.dyn_values(&ctx.card_restr, Some(ctx), me, ctx.src);
                    let all = text.contains("put all");
                    let permanent = text.contains("a permanent card from among");
                    // "A Hero or enchantment card from among those cards" (Rick Jones): the
                    // kinds named, any one of them.
                    let kinds: Vec<&str> = text
                        .split(" card from among those cards")
                        .next()
                        .filter(|_| text.contains(" card from among those cards"))
                        .and_then(|h| h.rsplit("put a ").next().or(Some(h)))
                        .map(|h| {
                            h.trim_start_matches("n ")
                                .split(" or ")
                                .map(str::trim)
                                .collect()
                        })
                        .unwrap_or_default();
                    let of_kind = |c: &SimCard| {
                        kinds.is_empty()
                            || kinds.iter().any(|k| match *k {
                                "creature" => c.is(T_CREATURE),
                                "artifact" => c.is(T_ARTIFACT),
                                "enchantment" => c.is(T_ENCHANTMENT),
                                "land" => c.is(T_LAND),
                                "planeswalker" => c.is(T_PLANESWALKER),
                                "instant" => c.is(T_INSTANT),
                                "sorcery" => c.is(T_SORCERY),
                                "permanent" => c.is_permanent(),
                                k => c.has_subtype(k),
                            })
                    };
                    let gy = &self.players[me].graveyard;
                    let from = gy.len().saturating_sub(milled);
                    let mut picks: Vec<usize> = (from..gy.len())
                        .filter(|&k| {
                            let c = &self.players[me].cards[gy[k] as usize];
                            Game::card_ok(&ctx.card_restr, c, &d)
                                && (!permanent || c.is_permanent())
                                && of_kind(c)
                        })
                        .collect();
                    // "You may put a permanent card from among them into your hand": the best;
                    // "put up to two land cards from among them" (Silvan Rally): the best two.
                    let most = text
                        .split("put up to ")
                        .nth(1)
                        .filter(|r| {
                            r.split("from among")
                                .next()
                                .is_some_and(|c| !c.contains('.'))
                        })
                        .and_then(|r| r.split_whitespace().next())
                        .and_then(|w| match w {
                            "two" => Some(2),
                            "three" => Some(3),
                            "four" => Some(4),
                            _ => w.parse().ok(),
                        })
                        .unwrap_or(1usize);
                    if !all && self.is_human(me) && !picks.is_empty() {
                        // The player at the table takes the ones they want (or none).
                        let value = |k: usize| self.players[me].cards[gy[k] as usize].value;
                        let mut left = picks.clone();
                        let mut taken: Vec<usize> = Vec::new();
                        while taken.len() < most && !left.is_empty() {
                            let best = left
                                .iter()
                                .copied()
                                .max_by(|&a, &b| value(a).total_cmp(&value(b)));
                            let Some(k) = self.h_card(
                                me,
                                me,
                                Pile::Graveyard,
                                &left,
                                "Put which of the milled cards into your hand? (or none)",
                                best,
                                true,
                            ) else {
                                break;
                            };
                            left.retain(|&x| x != k);
                            taken.push(k);
                        }
                        taken.sort_unstable();
                        picks = taken;
                    } else if !all && picks.len() > most {
                        let value = |k: usize| self.players[me].cards[gy[k] as usize].value;
                        picks.sort_by(|&a, &b| {
                            value(b)
                                .partial_cmp(&value(a))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        });
                        picks.truncate(most);
                        picks.sort_unstable();
                    }
                    for k in picks.into_iter().rev() {
                        let c = self.players[me].graveyard.remove(k);
                        self.players[me].hand.push(c);
                    }
                    return;
                }
                // "Separate them into a face-down pile and a face-up pile. An opponent chooses
                // one of the piles. Put that pile into your hand and the other into your
                // graveyard" (Riddles in the Dark, Curator of Destinies): the split that
                // makes the lesser pile as good as it can be, and the opponent hands over
                // the lesser one. (Played as "the best card of the top four, twice", it
                // gave the two best nonland cards of the top eight.)
                if text.contains(" pile") {
                    let len = self.players[me].library.len();
                    let top: Vec<u16> = self.players[me].library.drain(len - n.min(len)..).collect();
                    let worth: Vec<f32> = top
                        .iter()
                        .map(|&c| ai::card_worth(self, me, &self.players[me].cards[c as usize]).max(0.1))
                        .collect();
                    let total: f32 = worth.iter().sum();
                    let pile = |mask: u32| -> f32 {
                        (0..top.len())
                            .filter(|k| mask >> k & 1 == 1)
                            .map(|k| worth[k])
                            .sum()
                    };
                    let split = (0..1u32 << top.len())
                        .max_by(|&a, &b| {
                            let la = pile(a).min(total - pile(a));
                            let lb = pile(b).min(total - pile(b));
                            la.total_cmp(&lb)
                        })
                        .unwrap_or(0);
                    let kept = if pile(split) <= total - pile(split) {
                        split
                    } else {
                        !split
                    };
                    let to_gy = text.contains("into your graveyard");
                    for (k, c) in top.into_iter().enumerate() {
                        if kept >> k & 1 == 1 {
                            self.players[me].hand.push(c);
                        } else if to_gy {
                            self.put_in_graveyard(me, c);
                        } else {
                            self.players[me].library.insert(0, c);
                        }
                    }
                    return;
                }
                let lib_before = self.players[me].library.len();
                // "You may reveal a Dwarf or Equipment card from among them and put it into
                // your hand": only such a card.
                let mut reveal = text
                    .split("you may reveal ")
                    .nth(1)
                    .and_then(|r| r.split(" from among").next())
                    .map(restrict::Restr::read)
                    .unwrap_or_default();
                // "You may reveal a permanent card from among them" (Boughside Wanderers):
                // not an instant or sorcery card (CR 110.4a). (`Restr` has no "permanent".)
                if text.contains("you may reveal a permanent card") {
                    reveal.not_types |= T_INSTANT | T_SORCERY;
                }
                // (The player at the table picks the card.)
                if self.is_human(me) {
                    let may = text.contains("you may reveal");
                    self.h_dig(me, n, text.contains("land"), &reveal, may);
                } else {
                    ai::dig(self, me, n, text.contains("land"), &reveal);
                }
                // "Put the rest / the other into your graveyard": the cards looked at go there.
                if text.contains("into your graveyard") {
                    let looked = n.min(lib_before).saturating_sub(1);
                    let looked = looked.min(self.players[me].library.len());
                    let rest: Vec<u16> = self.players[me].library.drain(..looked).collect();
                    for c in rest {
                        self.put_in_graveyard(me, c);
                    }
                }
            }
            // "Put a hone counter on ~ for each creature target opponent controls" (Sting):
            // the opponent with the most creatures, chosen as the trigger goes on the stack.
            Effect::OtherCounters(_)
                if super::compile::hones_and_attaches(&text) && self.ext.one_player_pick.is_none() =>
            {
                let most = self
                    .opponents(me)
                    .into_iter()
                    .filter(|&o| !self.player_hexproof(o))
                    .max_by_key(|&o| self.perms.iter().filter(|x| x.ctrl as usize == o && x.is_creature()).count());
                let o = self.player_target(ctx, |g| {
                    if g.is_human(me) { g.h_choose_opponent(me, 0, true) } else { most }
                });
                if let (Some(o), false) = (o, self.ext.announcing) {
                    self.ext.one_player_pick = Some(o as u8);
                    self.apply(ctx, e);
                    self.ext.one_player_pick = None;
                }
            }
            Effect::OtherCounters(kind) => {
                // Where the counters go: "on ~", "on each Equipment you control", "on it" /
                // "on each of those creatures", "on target creature".
                let on = text
                    .find(&format!("{} counter", kind))
                    .and_then(|i| text[i..].split_once(" on "))
                    .map(|x| x.1)
                    .unwrap_or("~");
                let on = on.split(['.', ';', ',']).next().unwrap_or(on).trim();
                let on = on.trim_start_matches("each of ");
                let src_ids = || -> Vec<u32> {
                    ctx.src
                        .filter(|&id| self.idx(id).is_some())
                        .into_iter()
                        .collect()
                };
                let ids: Vec<u32> = if on.starts_with('~') || on.starts_with("this ") {
                    src_ids()
                } else if restrict::refers_back(on) {
                    let alive: Vec<u32> = self
                        .last_targets
                        .iter()
                        .copied()
                        .filter(|&id| self.idx(id).is_some())
                        .collect();
                    let about_other = text.starts_with("whenever ")
                        && !crate::playtest::compile::trigger_part(&text).contains('~');
                    if !alive.is_empty() || self.targeted {
                        alive
                    } else if let Some(s) = ctx
                        .subject
                        .filter(|&s| about_other && Some(s) != ctx.src && self.idx(s).is_some())
                    {
                        vec![s]
                    } else {
                        src_ids()
                    }
                } else if on.starts_with("each ") || on.starts_with("all ") {
                    let t = crate::abilities::target_of(
                        on.trim_start_matches("each ").trim_start_matches("all "),
                        true,
                    );
                    self.choose(ctx, &t, kind == "stun")
                } else if !on.contains("target") {
                    src_ids()
                } else {
                    Vec::new()
                };
                let ids = if !ids.is_empty() || !on.contains("target") {
                    ids
                } else {
                    let t = Target {
                        kind: Kind::Creature,
                        whose: if kind == "stun" {
                            Whose::Theirs
                        } else {
                            Whose::Yours
                        },
                        mass: false,
                        other: false,
                        restricted: false,
                        restr: Default::default(),
                        count: 1,
                    };
                    let harmful = kind == "stun";
                    // A keyword counter goes where the keyword is new.
                    let bits = keyword_bits(std::slice::from_ref(kind));
                    let lacking: Vec<usize> = self
                        .candidates(ctx, &t, harmful)
                        .into_iter()
                        .filter(|&i| bits != 0 && !self.perms[i].has(bits))
                        .collect();
                    // Announced (Claim the Kingdom, `compile::announce_slots`): chosen as it
                    // went on the stack, checked again now (CR 608.2b).
                    if !harmful && (self.ext.announcing || self.ext.stored_targets.is_some()) {
                        let picked = self.perm_target(ctx, &t, |g| {
                            let cands = g.candidates(ctx, &t, false);
                            let best = if lacking.is_empty() {
                                ai::choose_friends(g, me, &cands, 1).first().copied()
                            } else {
                                ai::choose_friends(g, me, &lacking, 1).first().copied()
                            };
                            g.h_pick(me, &cands, &format!("Put the {} counter on which creature?", kind), best, false)
                        });
                        match picked {
                            Some(i) => {
                                let id = self.perms[i].id;
                                self.targeted = true;
                                self.last_targets = vec![id];
                                vec![id]
                            }
                            None => return,
                        }
                    // (The player at the table picks among every legal target.)
                    } else if !harmful && !lacking.is_empty() && !self.is_human(me) {
                        let pick = ai::choose_friends(self, me, &lacking, 1);
                        let ids: Vec<u32> = pick.iter().map(|&i| self.perms[i].id).collect();
                        self.targeted = true;
                        self.last_targets = ids.clone();
                        ids
                    } else {
                        self.choose(ctx, &t, harmful)
                    }
                };
                // "Put a trample counter on up to one target creature you control. It becomes
                // a Bear in addition to its other types" (Beorn).
                if let Some(sub) = text
                    .split("it becomes a ")
                    .nth(1)
                    .filter(|r| r.contains(" in addition to its other types"))
                    .and_then(|r| r.split_whitespace().next())
                {
                    for &id in &ids {
                        if let Some(i) = self.idx(id) {
                            if !self.perms[i].subtypes.iter().any(|s| s == sub) {
                                self.perms[i].subtypes.push(sub.to_string());
                            }
                        }
                    }
                }
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    // "Put X stun counters on it", "a hone counter on ~ for each creature
                    // target opponent controls".
                    let amt = if text.contains(&format!("put x {} counters", kind))
                        || text.contains(&format!("{} counter on ~ for each", kind))
                    {
                        self.x_value(ctx, &Amount { n: 3, x: true }).clamp(0, 30)
                    } else if text.contains("deals combat damage to a player, put that many") {
                        // "Whenever ~ deals combat damage to a player, put that many
                        // incubation counters on it" (Drake Hatcher): the damage it dealt.
                        self.src_perm(ctx).map_or(1, |s| s.hit_amount.max(1) as i32)
                    } else if text.starts_with(crate::abilities::STATION) {
                        // The tapped creature's power now, or as it was tapped if it's gone.
                        let live = ctx.subject.and_then(|c| self.idx(c)).map(|c| self.perms[c].p as i32);
                        live.or(ctx.x).unwrap_or(0).max(0)
                    } else {
                        // "Put two charge counters on it".
                        let head = text.split(&format!(" {} counters on ", kind)).next().unwrap_or("");
                        head.strip_suffix(|c: char| c.is_alphanumeric())
                            .and(head.rsplit(' ').next())
                            .filter(|_| head.len() < text.len())
                            .and_then(super::compile::number_word)
                            .map_or(1, i32::from)
                    };
                    // Doubling Season, Doc Samson: any kind an effect puts on a permanent
                    // its controller controls (`counters_put`).
                    let amt = if kind == "finality" {
                        amt
                    } else {
                        self.others_put(i, kind, amt)
                    };
                    match kind.as_str() {
                        // Put on a returning card as it comes back (`reborn_details`).
                        "finality" => {}
                        // "Put a loyalty counter on it if it's a planeswalker" (Teyo).
                        "loyalty"
                            if text.contains("loyalty counter on it if it's a planeswalker")
                                && !self.perms[i].is(T_PLANESWALKER) => {}
                        "loyalty" => {
                            self.perms[i].loyalty = stat_add(self.perms[i].loyalty, amt as i32);
                            if amt > 0 {
                                self.loyalty_added(i);
                            }
                        }
                        "shield" => self.perms[i].shield += amt as u8,
                        "stun" => self.perms[i].stun += amt as u8,
                        k if KEYWORDS.iter().any(|(w, _)| *w == k) => {
                            let bits = keyword_bits(&[k.to_string()]);
                            self.perms[i].kw_counters |= bits & !self.perms[i].kw;
                            self.perms[i].kw |= bits;
                        }
                        "hone" if amt > 0 => {
                            let before = self.perms[i].other_counters;
                            self.add_other_counters_raw(i, stat(amt as i32));
                            if let Some(i) = self.idx(id) {
                                let added = self.perms[i].other_counters - before;
                                self.perms[i].hone = stat_add(self.perms[i].hone, (added.max(0)) as i32);
                            }
                            self.recalc();
                        }
                        _ if amt > 0 => self.add_other_counters_raw(i, stat(amt as i32)),
                        _ => {}
                    }
                }
            }
            Effect::Recast => {
                let own = text.contains("cast ~")
                    || text.contains("cast this card")
                    || text.contains("~ gains flashback")
                    // ("When ~ enters, target instant or sorcery card in your graveyard gains
                    // flashback" - Stingcaster Mage: ~ is only the trigger's.)
                    || text.contains("~")
                        && !text.contains("spell from your graveyard")
                        && !super::compile::recasts_one_target(&text);
                // (Chosen as the ability went on the stack, `compile::recasts_one_target`: not
                // asked again.)
                let one_target = super::compile::recasts_one_target(&text);
                let announced =
                    one_target && !self.ext.announcing && self.ext.stored_targets.is_some();
                let pick = if own && ctx.card.is_some() || announced {
                    None
                } else {
                    // "An artifact, instant, or sorcery spell" (Bilbo, Thief in the Night).
                    let mut types = T_INSTANT | T_SORCERY;
                    if text.contains("cast an artifact, instant, or sorcery spell") {
                        types |= T_ARTIFACT;
                    }
                    // "Target Zombie creature card from your graveyard" (Zul Ashur, Lich
                    // Lord): only a creature card of that type.
                    let head = text.split(" creature card from your graveyard").next();
                    if let (Some(h), true) =
                        (head, text.contains(" creature card from your graveyard"))
                    {
                        let w = h.rsplit(' ').next().unwrap_or("");
                        let sub = (!["target", "a", "another"].contains(&w)).then_some(w);
                        let pl = &self.players[me];
                        let cands: Vec<usize> = (0..pl.graveyard.len())
                            .filter(|&k| {
                                let c = &pl.cards[pl.graveyard[k] as usize];
                                c.is(T_CREATURE)
                                    && sub.is_none_or(|w| c.subtypes.iter().any(|s| s == w))
                            })
                            .collect();
                        let pick = cands.iter().copied().max_by(|&a, &b| {
                            pl.cards[pl.graveyard[a] as usize]
                                .value
                                .total_cmp(&pl.cards[pl.graveyard[b] as usize].value)
                        });
                        self.h_card(
                            me,
                            me,
                            Pile::Graveyard,
                            &cands,
                            "Which card may you cast from your graveyard this turn?",
                            pick,
                            false,
                        )
                    } else {
                        let pick = ai::recast_choice(self, me, types);
                        if self.is_human(me) {
                            let pl = &self.players[me];
                            let cands: Vec<usize> = (0..pl.graveyard.len())
                                .filter(|&k| pl.cards[pl.graveyard[k] as usize].is(types))
                                .collect();
                            self.h_card(
                                me,
                                me,
                                Pile::Graveyard,
                                &cands,
                                "Which card may you cast from your graveyard this turn?",
                                pick,
                                false,
                            )
                        } else {
                            pick
                        }
                    }
                };
                let pick = if one_target {
                    self.grave_target(ctx, |_| pick.map(|k| (me, k))).map(|(_, k)| k)
                } else {
                    pick
                };
                if let Some(k) = pick {
                    let c = self.players[me].graveyard[k];
                    if !self.players[me].recast.contains(&c) {
                        self.players[me].recast.push(c);
                    }
                }
            }
            Effect::Rule(label) => self.apply_rule(ctx, label),
        }
    }

    /// Is permanent `id` under an Aura that says it "can't become untapped" (Frozen in Ice)?
    pub fn cant_become_untapped(&self, id: u32) -> bool {
        // "Can't become untapped for as long as you control ~" (Spider-Woman, Secret Agent).
        if self.ext.while_on.iter().any(|w| {
            w.target == id
                && matches!(w.what, WhileWhat::Frozen(p)
                    if self.idx(w.src).is_some_and(|s| self.perms[s].ctrl == p))
        }) {
            return true;
        }
        self.perms.iter().any(|y| {
            y.attached == Some(id)
                && !y.no_abilities
                && self.abilities_of(y).iter().any(|a| {
                    matches!(a.trig, Trig::Static)
                        && a.text.starts_with("enchanted")
                        && has!(a.text, "can't become untapped")
                })
        })
    }

    /// "Return ~ from your graveyard to ...", "when ~ dies, return it to the battlefield":
    /// the card brings back itself, not the best card there.
    fn returns_itself(&self, ctx: &Ctx) -> bool {
        let t = ctx.text;
        t.contains("return ~")
            || t.contains("return this card")
            || (t.starts_with("when ~ die")
                || t.starts_with("whenever ~ die")
                || t.starts_with("when ~ is put into"))
                && [
                    "return it",
                    "return her",
                    "return him",
                    "return them",
                    "return that card",
                ]
                .iter()
                .any(|r| t.contains(r))
    }

    /// "If it wasn't a Demon" / "if they were a creature": checked on what died; the card
    /// stays in the graveyard otherwise.
    fn reborn_blocked(&self, ctx: &Ctx) -> bool {
        let t = ctx.text;
        let Some(s) = &ctx.snap else {
            return false;
        };
        if let Some(rest) = t.split("if it wasn't a ").nth(1) {
            let what = rest.split([',', ' ']).next().unwrap_or("");
            if s.subtypes.iter().any(|x| x == what) {
                return true;
            }
        }
        (t.contains("if they were a creature") || t.contains("if it was a creature"))
            && !s.is_creature()
    }

    /// How a returned card comes back: "tapped", "with two +1/+1 counters", "with a finality
    /// counter", "it loses all abilities", "it's a Demon in addition", "they're an artifact".
    fn reborn_details(&mut self, ctx: &Ctx, i: usize) {
        let t = ctx.text;
        if t.contains("to the battlefield tapped") || t.contains("battlefield tapped") {
            self.perms[i].tapped = true;
        }
        // "with a +1/+1 counter on her", "with two +1/+1 counters on it".
        if let Some(j) = t.find(" +1/+1 counter") {
            let words: Vec<&str> = t[..j].rsplit(' ').take(3).collect();
            let n = match words.first().copied().unwrap_or("") {
                "a" | "an" | "one" | "additional" => 1,
                "two" => 2,
                "three" => 3,
                "four" => 4,
                d => d.parse().unwrap_or(0),
            };
            if n > 0 && words.contains(&"with") {
                self.add_counters(i, n);
            }
        }
        let x = &mut self.perms[i];
        if t.contains("finality counter") {
            x.finality = true;
        }
        if t.contains("loses all abilities") {
            x.no_abilities = true;
            x.kw = 0;
        }
        if let Some(rest) = t
            .split("it's a ")
            .nth(1)
            .filter(|r| r.contains("in addition"))
        {
            let what = rest.split(' ').next().unwrap_or("").to_string();
            if !what.is_empty() {
                x.subtypes.push(what);
            }
        }
        // "That creature is a Hero in addition to its other types" (Thunderbolts
        // Conspiracy).
        if let Some(what) = ["that creature is a ", "that creature is an "]
            .iter()
            .find_map(|w| t.split_once(w))
            .map(|(_, r)| r)
            .filter(|r| r.contains(" in addition to its other types"))
            .and_then(|r| r.split_whitespace().next())
        {
            if !x.subtypes.iter().any(|s| s == what) {
                x.subtypes.push(what.to_string());
            }
        }
        // "It has flying and is an Angel in addition to its other types" (Valkyrie's Call).
        if let Some(what) = [" and is an ", " and is a "]
            .iter()
            .find_map(|w| t.split_once(w))
            .map(|(_, r)| r)
            .filter(|r| r.contains(" in addition to its other types"))
            .and_then(|r| r.split_whitespace().next())
        {
            if !x.subtypes.iter().any(|s| s == what) {
                x.subtypes.push(what.to_string());
            }
        }
        if t.contains("they're an artifact") || t.contains("it's an artifact") {
            x.types = (x.types & T_LEGENDARY) | T_ARTIFACT;
        }
    }

    /// "Reveal the top X cards of your library. You may put any number of permanent cards
    /// with mana value X or less from among them onto the battlefield. Then put the rest into
    /// your graveyard" (Genesis Wave), "reveal cards until you reveal a creature card. Put
    /// that card onto the battlefield" (Identity Echo), "look at the top twenty cards, put any
    /// number of land cards onto the battlefield tapped" (Through the Forest Gate).
    fn dig_onto_battlefield(&mut self, ctx: &Ctx) {
        let me = ctx.ctrl;
        let t = ctx.text;
        let word_n = |w: &str| -> Option<usize> {
            Some(match w {
                "a" | "one" => 1,
                "two" => 2,
                "three" => 3,
                "four" => 4,
                "five" => 5,
                "six" => 6,
                "seven" => 7,
                "eight" => 8,
                "nine" => 9,
                "ten" => 10,
                "thirteen" => 13,
                "twenty" => 20,
                "x" => self.cur_x.unwrap_or(3).max(0) as usize,
                d => d.parse().ok()?,
            })
        };
        let types = if t.contains("land card") {
            T_LAND
        } else if t.contains("creature or planeswalker card") {
            T_CREATURE | T_PLANESWALKER
        } else if t.contains("creature card") {
            T_CREATURE
        } else {
            !(T_INSTANT | T_SORCERY)
        };
        // A mana value limit: "mana value x or less", "less than or equal to the number of
        // lands you control".
        let limit: u8 = if t.contains("mana value x or less") {
            self.cur_x.unwrap_or(3).max(0) as u8
        } else if t.contains("less than or equal to the number of lands you control") {
            self.count_of(me, ctx.src, "lands you control").unwrap_or(0) as u8
        } else if let Some(n) = t
            .split("mana value ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .and_then(|w| w.parse::<u8>().ok())
        {
            n
        } else {
            u8::MAX
        };
        // "You may put a Hero, Equipment, or Vehicle card from among them onto the
        // battlefield" (Nick Fury): only cards of those kinds.
        let named = t
            .split("you may put ")
            .nth(1)
            .and_then(|r| r.split(" from among").next())
            .map(restrict::Restr::read)
            .filter(|r| r.subtypes[0] != 0);
        let d = named.map(|r| self.dyn_values(&r, Some(ctx), me, ctx.src));
        let fits = |g: &Self, c: u16| {
            let sc = &g.players[me].cards[c as usize];
            sc.types & types != 0
                && sc.mv <= limit
                && match (&named, &d) {
                    (Some(r), Some(d)) => Game::card_ok(r, sc, d),
                    _ => true,
                }
        };
        let until = t.contains("until you reveal");
        // "Until you reveal two land cards. Put those land cards onto the battlefield".
        let two = until && t.contains("until you reveal two ");
        // "Reveal cards until you reveal a creature card. If its mana value is less than or
        // equal to the number of lands you control, put it onto the battlefield. Otherwise,
        // put it into your hand" (Part in Friendship): the first creature, either way.
        let otherwise_hand = until && t.contains("otherwise, put it into your hand");
        let stops = |g: &Self, c: u16| {
            if otherwise_hand {
                g.players[me].cards[c as usize].types & types != 0
            } else {
                fits(g, c)
            }
        };
        let n = if until {
            self.players[me].library.len()
        } else {
            t.split("top ")
                .nth(1)
                .and_then(|r| r.split_whitespace().next())
                .and_then(word_n)
                .unwrap_or(3)
        };
        let n = n.min(self.players[me].library.len());
        let k = self.players[me].library.len() - n;
        let revealed: Vec<u16> = if until {
            // Up to and including the first card that fits.
            let lib = &self.players[me].library;
            let stop = (0..lib.len()).rev().filter(|&j| stops(self, lib[j])).nth(two as usize);
            match stop {
                Some(j) => self.players[me].library.split_off(j),
                None => self.players[me].library.take_all(),
            }
        } else {
            self.players[me].library.split_off(k)
        };
        // "You may put a creature card ... If this spell was cast using teamwork, put any
        // number of creature cards ... instead" (Earth's Mightiest Heroes).
        let all = t.contains("any number of")
            && (ctx.teamwork || !t.contains("cast using teamwork, put any number"))
            || two;
        // (Not "put the rest on the bottom of your library in a random order".)
        let random = t.contains("put a random ");
        let mut picks: Vec<u16> = revealed
            .iter()
            .copied()
            .filter(|&c| fits(self, c))
            .collect();
        let could = picks.clone();
        if !all && picks.len() > 1 {
            let keep = if random {
                self.rand(picks.len())
            } else {
                (0..picks.len())
                    .max_by(|&a, &b| {
                        let va = self.players[me].cards[picks[a] as usize].value;
                        let vb = self.players[me].cards[picks[b] as usize].value;
                        va.partial_cmp(&vb).unwrap()
                    })
                    .unwrap_or(0)
            };
            picks = vec![picks[keep]];
        }
        // The player at the table takes the ones they want ("you may put", "any number of":
        // or none).
        let may = all && !two || t.contains("you may put") || t.contains("you may reveal a ");
        if self.is_human(me) && !random && !two && (may || could.len() > 1) {
            let bot: Vec<usize> =
                (0..could.len()).filter(|&j| all || picks.contains(&could[j])).take(if all { could.len() } else { 1 }).collect();
            picks = self
                .h_choose_n(
                    me,
                    if all {
                        "Put which of these onto the battlefield? (any of them, or none)"
                    } else if may {
                        "Put which of these onto the battlefield? (or none)"
                    } else {
                        "Put which of these onto the battlefield?"
                    },
                    could.iter().map(|&c| self.players[me].cards[c as usize].name.clone()).collect(),
                    &bot,
                    !may as usize,
                    if all { could.len() } else { 1 },
                )
                .into_iter()
                .map(|k| could[k])
                .collect();
        }
        let mut rest: Vec<u16> = revealed;
        for &c in &picks {
            if let Some(j) = rest.iter().position(|&x| x == c) {
                rest.remove(j);
            }
        }
        // Too big for the battlefield: into the hand instead.
        if otherwise_hand && picks.is_empty() {
            if let Some(j) = rest.iter().rposition(|&c| stops(self, c)) {
                let c = rest.remove(j);
                self.players[me].hand.push(c);
            }
        }
        let tapped = t.contains("battlefield tapped");
        // "If it's a double-faced card, you may transform it" (Nick Fury): the pool's
        // transforming Heroes have their bigger, costlier self on the back, so the bot
        // always does; the player at the table is asked.
        let may_transform = t.contains("if it's a double-faced card, you may transform it");
        self.enter_together(|g| {
            for &c in &picks {
                if let Some(i) = g.enter_card(me, c, me, false) {
                    if tapped && !g.lands_enter_untapped(i) {
                        g.perms[i].tapped = true;
                    }
                }
            }
        });
        for c in picks.into_iter().filter(|_| may_transform) {
            let r = (me as u8, c);
            let dfc = self.card(r).back.as_ref().is_some_and(|b| b.kind == BackKind::Transform);
            let there = self.perms.iter().any(|x| x.own_card() == Some(r));
            if dfc && there && self.h_yes(me, "Transform it?", true) {
                if let Some(i) = self.perms.iter().rposition(|x| x.own_card() == Some(r)) {
                    self.transform(i);
                }
            }
        }
        if t.contains("into your graveyard") {
            for c in rest {
                self.put_in_graveyard(me, c);
            }
        } else if t.contains("on the bottom") {
            for c in rest {
                self.players[me].library.insert(0, c);
            }
        } else {
            self.players[me].library.extend(rest);
        }
        if t.contains("shuffle") {
            let mut lib = std::mem::take(&mut self.players[me].library);
            lib.shuffle(&mut self.rng);
            self.players[me].library = lib;
        }
    }

    /// Puts a copy of a spell's effects on the stack (CR 707.10). The copy keeps the
    /// choices made as the original was cast (707.10: X, kicker and the other additional
    /// or alternative costs such as overload), read from the original on the stack; a card
    /// that isn't on the stack (copied from exile) has none (X is 0, CR 107.3).
    pub fn copy_spell(&mut self, me: usize, spell: (CardRef, bool)) {
        let choices = self
            .stack
            .iter()
            .rev()
            .find_map(|s| match &s.kind {
                StackKind::Spell(o)
                    if (o.list as u8, o.idx) == spell.0 && o.back == spell.1 =>
                {
                    let modes = o.targets.as_ref().and_then(|a| a.modes.clone());
                    Some(((o.x, o.kicked, o.overloaded), modes))
                }
                _ => None,
            })
            .unwrap_or(((None, false, false), None));
        self.copy_spell_as(me, spell, choices.0, choices.1);
    }

    /// `copy_spell` with the original's X, kicked and overloaded given (a spell copied as
    /// it resolves, off the stack already: Loki, Pyromancer's Goggles).
    pub fn copy_spell_as(
        &mut self,
        me: usize,
        spell: (CardRef, bool),
        (x, kicked, overloaded): (Option<i32>, bool, bool),
        modes: Option<Vec<(usize, usize)>>,
    ) {
        let c = self.card(spell.0);
        let abilities = if spell.1 {
            c.back.as_ref().map(|b| &b.abilities)
        } else {
            Some(&c.abilities)
        };
        self.note(|| format!("  P{} copies {}", me, c.name));
        // An instant or sorcery's copy is a spell on the stack (CR 707.10): put it there
        // above the original and let it be answered and resolve (`drive_copy`).
        let types = match (spell.1, c.back.as_ref()) {
            (true, Some(b)) if b.kind != BackKind::Transform => b.types,
            (true, _) => 0,
            (false, _) => c.types,
        };
        if types & (T_INSTANT | T_SORCERY) != 0 {
            let id = self.next_stack_id;
            self.next_stack_id += 1;
            let outer = (self.casting, self.cur_x);
            let outer_split = self.ext.split_second;
            self.stack.push(StackItem {
                id,
                ctrl: me as u8,
                kind: StackKind::Spell(Box::new(SpellOnStack {
                    ctrl: me,
                    list: spell.0 .0 as usize,
                    idx: spell.0 .1,
                    back: spell.1,
                    src: super::Src::Hand(0),
                    offspring: false,
                    x,
                    x_paid: x,
                    kicked,
                    overloaded,
                    teamwork: false,
                    gift: false,
                    from_graveyard: false,
                    commander_slot: 0,
                    hasty: false,
                    sneak: None,
                    goggles: None,
                    must_target: 0,
                    watch: None,
                    // (The modes it copies, for `Game::announce_spell`.)
                    targets: modes.map(|m| Announced {
                        card: spell.0,
                        back: spell.1,
                        modes: Some(m),
                        ..Default::default()
                    }),
                    spell_types: types & (T_INSTANT | T_SORCERY),
                    outer,
                    outer_split,
                    copy: true,
                    protected: false,
                })),
            });
            self.casting = Some(spell);
            self.cur_x = x;
            self.drive_copy(id);
            return;
        }
        for (ai, a) in abilities.into_iter().flatten().enumerate() {
            // (A copy isn't cast: "when you cast this spell" doesn't trigger again. The
            // text reads "when you cast ~" once compiled: Photon Blast Barrage's copies each
            // copied the spell again, about 30 instances in all for any X of 1 or more.)
            if matches!(a.trig, Trig::Spell)
                && !a.effects.contains(&Effect::Copy)
                && !a.text.starts_with("when you cast this spell")
                && !a.text.starts_with("when you cast ~")
            {
                self.pending.push(Pending {
                    ctrl: me as u8,
                    source: None,
                    card: spell.0,
                    back: spell.1,
                    ability: ai as u16,
                    snapshot: None,
                    subject: None,
                    teamwork: false,
                    gift: false,
                    from_graveyard: false,
                    kicked,
                    overloaded,
                    x,
                    cast: false,
                    that_player: None,
                    reflexive: false,
                });
            }
        }
    }

    /// "Create a token that's a copy of ...": of target creature, of the card itself, of
    /// each creature a player controls; "except it has haste and 'at the beginning of the
    /// end step, sacrifice this token'", "except it isn't legendary".
    pub(crate) fn token_copies(&mut self, ctx: &Ctx, n: i32) {
        let me = ctx.ctrl;
        let text = Txt(ctx.text);
        let mut models: Vec<(CardRef, Option<Perm>)> = Vec::new();
        let mut token_models: Vec<Perm> = Vec::new();
        let card_of = |x: &Perm| x.card.map(|r| (r, Some(x.clone())));
        if text.contains("for each nontoken creature you control") {
            models.extend(
                self.perms
                    .iter()
                    .filter(|x| x.ctrl as usize == me && x.is_creature() && !x.is_token())
                    .filter_map(card_of),
            );
        } else if text.contains("for each creature token you control") {
            // The Chief Magistrate of Mercadia.
            for x in self.perms.iter().filter(|x| x.ctrl as usize == me && x.is_creature() && x.is_token()) {
                match card_of(x) {
                    Some(m) => models.push(m),
                    None => token_models.push(x.clone()),
                }
            }
        } else if text.contains("choose x target creatures your opponents control") {
            // Dominion Infiltration: the best X of them.
            let t = &*super::compile::THEIR_CREATURE;
            let picks = self.special_perms(ctx, t, |g| {
                let mut cands = g.candidates(ctx, t, true);
                let mut out = Vec::new();
                for _ in 0..ctx.x.or(g.cur_x).unwrap_or(0) {
                    let best = cands
                        .iter()
                        .copied()
                        .max_by(|&a, &b| ai::perm_value(g, a).total_cmp(&ai::perm_value(g, b)));
                    let Some(i) = g.h_pick(me, &cands, "Copy which creature?", best, false) else {
                        break;
                    };
                    cands.retain(|&c| c != i);
                    out.push(i);
                }
                out
            });
            if self.ext.announcing {
                return;
            }
            for i in picks {
                let x = &self.perms[i];
                match card_of(x) {
                    Some(m) => models.push(m),
                    None => token_models.push(x.clone()),
                }
            }
        } else if text.contains("for each creature target player controls")
            || text.contains("for each creature target opponent controls")
        {
            let theirs = text.contains("for each creature target opponent controls");
            // The player whose creatures are worth the most (yourself included).
            let worth = |o: usize| -> f32 {
                (0..self.perms.len())
                    .filter(|&i| self.perms[i].ctrl as usize == o && self.perms[i].is_creature())
                    .map(|i| ai::perm_value(self, i))
                    .sum()
            };
            let best = (0..self.players.len())
                .filter(|&o| self.players[o].alive && (o == me && !theirs || o != me && !self.player_hexproof(o)))
                .max_by(|&a, &b| worth(a).partial_cmp(&worth(b)).unwrap());
            // (Announced as the spell is cast, S3a: `Game::player_target`, below. The player
            // at the table names the player.)
            let stored = !self.ext.announcing && self.ext.stored_targets.is_some();
            let best = if !stored && self.is_human(me) {
                let who: Vec<usize> = (0..self.players.len())
                    .filter(|&o| self.players[o].alive && (o == me && !theirs || o != me && !self.player_hexproof(o)))
                    .collect();
                self.h_choose(
                    me,
                    "Copy the creatures of which player?",
                    || {
                        who.iter()
                            .map(|&o| {
                                if o == me {
                                    "You".to_string()
                                } else {
                                    format!("P{}", o)
                                }
                            })
                            .collect()
                    },
                    best.and_then(|o| who.iter().position(|&q| q == o)),
                    false,
                )
                .and_then(|k| who.get(k).copied())
            } else {
                best
            };
            let best = self.player_target(ctx, |_| best);
            if self.ext.announcing {
                return;
            }
            if let Some(o) = best {
                models.extend(
                    self.perms
                        .iter()
                        .filter(|x| x.ctrl as usize == o && x.is_creature())
                        .filter_map(card_of),
                );
                // That player's plain creature tokens are copied too.
                token_models.extend(
                    self.perms
                        .iter()
                        .filter(|x| x.ctrl as usize == o && x.is_creature())
                        .filter(|x| x.card.is_none() && x.tok == Tok::Creature)
                        .cloned(),
                );
            }
        } else if text.contains("from a graveyard") && text.contains("copy of it") {
            // Abyssal Harvester: a creature card put into a graveyard this turn, exiled.
            // (A target, `SlotKind::Card`.)
            let found = self.grave_target(ctx, |g| {
                let all = g.fresh_creature_cards();
                let best = g.fresh_creature_card();
                g.h_choose(
                    me,
                    "Exile and copy which creature card?",
                    || {
                        all.iter()
                            .map(|&(o, k)| {
                                let pl = &g.players[o];
                                format!("{} (P{o}'s graveyard)", pl.cards[pl.graveyard[k] as usize].name)
                            })
                            .collect()
                    },
                    best.and_then(|b| all.iter().position(|&e| e == b)),
                    false,
                )
                .and_then(|n| all.get(n).copied())
            });
            if self.ext.announcing {
                return;
            }
            if let Some((o, k)) = found {
                let c = self.players[o].graveyard.remove(k);
                self.players[o].exile.push(c);
                self.emit(Ev::LeavesGraveyard, o, None);
                models.push(((o as u8, c), None));
            }
        } else if text.contains("copy of target")
            || text.contains("copy of another target")
            || text.contains("copies of target")
        {
            let yours = text.contains("you control");
            let pick = if text.contains("nonland permanent") {
                (0..self.perms.len())
                    .filter(|&i| {
                        let x = &self.perms[i];
                        x.ctrl as usize == me
                            && !x.is(T_LAND)
                            && x.card.is_some()
                            && Some(x.id) != ctx.src
                    })
                    .max_by(|&a, &b| {
                        // `exp::COPY_LEGEND`: a copy of our own legend only replaces it.
                        let worth = |i: usize| {
                            if ai::exp_on(self, me, ai::exp::COPY_LEGEND) {
                                ai::copy_gain(self, me, i)
                            } else {
                                ai::perm_value(self, i)
                            }
                        };
                        worth(a).partial_cmp(&worth(b)).unwrap()
                    })
            } else {
                ai::best_to_copy(self, me, !yours)
            };
            // The player at the table says what is copied. (Announced, `SlotKind::Perm`: the
            // creature chosen as the spell was cast, if still a legal target.)
            // ("Another target nonland permanent you control" - Extravagant Replication:
            // announced too, `compile::copies_own_nonland`.)
            let own_nonland = super::compile::copies_own_nonland(&text);
            let t = if own_nonland {
                &*super::compile::OWN_OTHER_NONLAND
            } else if yours {
                &*super::compile::OWN_CREATURE
            } else {
                super::compile::copied_creature(&text)
            };
            let announced = super::compile::copies_target_creature(&text) || own_nonland;
            let choose = |g: &mut Self| -> Option<usize> {
                if !g.is_human(me) {
                    if !announced {
                        return pick;
                    }
                    // (The same pick among the legal targets.)
                    if own_nonland {
                        return pick.filter(|&i| g.legal_now(ctx, t, g.perms[i].id)).or_else(|| {
                            (0..g.perms.len()).find(|&i| {
                                let x = &g.perms[i];
                                x.card.is_some() && g.legal_now(ctx, t, x.id)
                            })
                        });
                    }
                    // (Only a legal target: not a creature with hexproof or shroud - the best
                    // of those, `ai::best_to_copy` among the legal ones.)
                    return (0..g.perms.len())
                        .filter(|&i| {
                            let x = &g.perms[i];
                            x.is_creature()
                                && x.card.is_some()
                                && (!yours || x.ctrl as usize == me)
                                && g.legal_now(ctx, t, x.id)
                        })
                        .max_by(|&a, &b| {
                            ai::copy_gain(g, me, a).partial_cmp(&ai::copy_gain(g, me, b)).unwrap()
                        });
                }
                let nonland = text.contains("nonland permanent");
                let cands: Vec<usize> = (0..g.perms.len())
                    .filter(|&i| {
                        let x = &g.perms[i];
                        if nonland {
                            x.ctrl as usize == me
                                && !x.is(T_LAND)
                                && x.card.is_some()
                                && Some(x.id) != ctx.src
                                && (!announced || g.legal_now(ctx, t, x.id))
                        } else {
                            x.is_creature()
                                && x.card.is_some()
                                && (!yours || x.ctrl as usize == me)
                                && (!announced || g.legal_now(ctx, t, x.id))
                        }
                    })
                    .collect();
                // (The bot's pick may be one that can't be targeted: then the best of these.)
                let pick = pick.filter(|i| cands.contains(i)).or_else(|| {
                    cands.iter().copied().max_by(|&a, &b| {
                        ai::copy_gain(g, me, a).total_cmp(&ai::copy_gain(g, me, b))
                    })
                });
                g.h_pick(me, &cands, "Create a copy of which permanent?", pick, false)
            };
            let pick = if announced {
                let p = self.perm_target(ctx, t, choose);
                if self.ext.announcing {
                    return;
                }
                p
            } else {
                choose(self)
            };
            if let Some(i) = pick {
                models.extend(card_of(&self.perms[i].clone()));
            }
        } else if text.contains("copy of it")
            && text.contains(" enters")
            && ctx.subject.is_some_and(|s| Some(s) != ctx.src)
        {
            // "Whenever another nontoken artifact you control enters, ... create a token
            // that's a copy of it" (Ultron): the permanent that entered, not the source.
            if let Some(i) = ctx.subject.and_then(|s| self.idx(s)) {
                models.extend(card_of(&self.perms[i].clone()));
            }
        } else {
            // "A copy of it / of ~ / of them": the card itself.
            match (self.src_perm(ctx), ctx.card_ref) {
                (Some(x), _) if x.card.is_some() => models.extend(card_of(&x)),
                (_, Some(r)) => models.push((r, None)),
                _ => {}
            }
        }
        // (Until end of turn, or no longer: they're gone by the next end step.)
        let haste = text.contains("except it has haste")
            || text.contains("with haste")
            || text.contains("those tokens gain haste")
            || text.contains("it gains haste until end of turn. sacrifice it at the beginning of the next end step");
        // "Except it has menace" (Mirror Universe Intrusion).
        let menace = if text.contains("except it has menace") { MENACE } else { 0 };
        let changeling = text.contains("except it has changeling");
        let sac_at_end =
            text.contains("at the beginning of the end step") && text.contains("sacrifice");
        let not_legendary = text.contains("isn't legendary") || text.contains("aren't legendary");
        let nightmare = text.contains("nightmare in addition");
        // "If the token isn't a creature, it becomes a 2/2 Robot Villain creature in addition
        // to its other types" (Ultron).
        let becomes: Option<(i16, i16, Vec<String>)> = text
            .split("isn't a creature, it becomes a ")
            .nth(1)
            .and_then(|rest| {
                let (pt, rest) = rest.split_once(' ')?;
                let (p, t) = pt.split_once('/')?;
                let kinds = rest.split(" creature").next().unwrap_or("");
                Some((
                    p.parse().ok()?,
                    t.parse().ok()?,
                    kinds.split_whitespace().map(str::to_string).collect(),
                ))
            });
        // (Each copy is doubled by what doubles its kind of token: `tokens_made`.)
        let mut made = Vec::new();
        // 'Except it has haste and "At the beginning of the end step, if you don't control a
        // planeswalker, sacrifice this creature"' (Face Yourself): kept while its controller
        // has a planeswalker.
        let unless_walker = sac_at_end && text.contains("if you don't control a planeswalker");
        // All the copies are created at once (one event, CR 111.1, 603.6a): they enter
        // together, then each one's enter abilities trigger (`after_enter_together`). How
        // many each model makes depends only on whether it's a creature (`tokens_made`).
        let (k_creature, k_other) = (self.tokens_made(me, n, true), self.tokens_made(me, n, false));
        let mut own_enters: Vec<(u32, CardRef)> = Vec::new();
        // (Clues instead: Flitwing.)
        let is = |c: bool| if c { k_creature } else { k_other };
        let total: i32 = token_models.iter().map(|m| is(m.is(T_CREATURE))).sum::<i32>()
            + models.iter().map(|m| is(self.card(m.0).is(T_CREATURE) || becomes.is_some())).sum::<i32>();
        if self.mbc_tokens(me, total, &Tok::Other) < total {
            return;
        }
        for m in &token_models {
            let k = if m.is(T_CREATURE) { k_creature } else { k_other };
            for _ in 0..k {
                let Some(t) = self.make_token(
                    me,
                    m.base_p as i32,
                    m.base_t as i32,
                    m.kw | menace | if haste { HASTE } else { 0 },
                    m.subtypes.clone(),
                ) else {
                    break;
                };
                let x = &mut self.perms[t];
                x.tok_src = m.tok_src;
                x.colors = m.colors;
                x.types = m.types;
                x.sac_at_end = sac_at_end;
                if changeling {
                    x.subtypes = CHANGELING_TYPES.iter().map(|s| s.to_string()).collect();
                }
                let id = x.id;
                if unless_walker {
                    self.ext.sac_unless_walker.push(id);
                }
                made.push(id);
            }
        }
        for (r, model) in &models {
            let creature = self.card(*r).is(T_CREATURE);
            let k = if creature { k_creature } else { k_other };
            for _ in 0..k {
                let Some(t) = self.new_token(me, me, Some(*r), Tok::Other) else {
                    break;
                };
                let x = &mut self.perms[t];
                if let Some(m) = model {
                    // Copiable values: printed P/T and keywords, not counters or damage.
                    x.base_p = m.base_p;
                    x.base_t = m.base_t;
                    x.kw = m.kw;
                }
                if haste {
                    x.kw |= HASTE;
                }
                x.kw |= menace;
                if changeling {
                    x.subtypes.extend(CHANGELING_TYPES.iter().map(|s| s.to_string()));
                }
                if not_legendary {
                    x.types &= !T_LEGENDARY;
                }
                if nightmare {
                    x.subtypes.push("nightmare".into());
                }
                x.sac_at_end = sac_at_end;
                let id = x.id;
                if unless_walker {
                    self.ext.sac_unless_walker.push(id);
                }
                // (With its counters, tapped, its choices made: CR 707.5. The other tokens
                // enter with it.)
                let outer = self.ext.arriving.replace(made.clone());
                self.as_it_enters(t, me, *r);
                self.ext.arriving = outer;
                made.push(id);
                own_enters.push((id, *r));
            }
        }
        self.after_enter_together(&made);
        // "If the token isn't a creature, it becomes a 2/2 Robot Villain creature" (Ultron): once
        // it has entered, so no creature entered.
        if let Some((p, t, kinds)) = &becomes {
            for &id in &made {
                let Some(i) = self.idx(id).filter(|&i| !self.perms[i].is_creature()) else {
                    continue;
                };
                let x = &mut self.perms[i];
                x.types |= T_CREATURE;
                (x.base_p, x.base_t) = (*p, *t);
                x.subtypes.extend(kinds.iter().cloned());
            }
            self.recalc();
        }
        for &(id, r) in &own_enters {
            {
                // Its own enters abilities trigger too.
                for (ai, a) in self.card(r).abilities.iter().enumerate() {
                    if matches!(a.trig, Trig::Enters) {
                        self.pending.push(Pending {
                            ctrl: me as u8,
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
            }
        }
        // "Then exile all other Nightmare tokens you control."
        if nightmare && !made.is_empty() {
            let others: Vec<u32> = self
                .perms
                .iter()
                .filter(|x| {
                    x.ctrl as usize == me
                        && x.is_token()
                        && x.subtypes.iter().any(|s| s == "nightmare")
                        && !made.contains(&x.id)
                })
                .map(|x| x.id)
                .collect();
            for id in others {
                if let Some(i) = self.idx(id) {
                    self.leave(i, Zone::Exile, false);
                }
            }
        }
    }

    pub fn emit_targeted(&mut self, id: u32) {
        self.spell_target_chosen(Some(id), None);
        if let Some(i) = self.idx(id) {
            let snap = self.perms[i].clone();
            self.emit_about(Ev::Targeted, snap.ctrl as usize, &snap);
        }
    }

    /// The special rules (`Effect::Rule`) that change a simplified game; the rest are
    /// named on their cards but don't move the simulation (see `RULES_MODELLED`).
    fn apply_rule(&mut self, ctx: &Ctx, label: &str) {
        let me = ctx.ctrl;
        let text = Txt(ctx.text);
        if super::special::is(label) {
            return self.special(ctx, label);
        }
        match label {
            // "Counter target noncreature spell. Its controller creates two Treasure
            // tokens" (An Offer You Can't Refuse): the countered spell's controller.
            "gives an opponent a token" => {
                if text.contains("its controller creates two treasure tokens") {
                    if let Some(o) = self.ext.countered_caster {
                        for _ in 0..2 {
                            self.make_item(o as usize, "treasure");
                        }
                    }
                }
            }
            "you control an opponent's next turn" => {
                // (A target, chosen as the ability goes on the stack: Construct a Cosmic Cube.)
                let o = self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true));
                if let (Some(o), false) = (o, self.ext.announcing) {
                    self.players[o].hijacked = true;
                }
            }
            "gives poison counters" => {
                // "Gets two poison counters".
                let n = match text
                    .split(" poison counter")
                    .next()
                    .and_then(|h| h.rsplit(' ').next())
                {
                    Some("two") => 2,
                    Some("three") => 3,
                    _ => 1,
                };
                // "Whenever a creature you control with deathtouch deals combat damage to a
                // player, that player gets two poison counters" (Fynn): the player it hit.
                let hit = ctx
                    .subject
                    .and_then(|id| self.idx(id))
                    .map(|i| self.perms[i].hit_turn)
                    .unwrap_or(0);
                let hit_players: Vec<usize> = (0..self.players.len())
                    .filter(|&o| o != me && hit & (1 << o) != 0 && self.players[o].alive)
                    .collect();
                if text.contains("that player gets") && !hit_players.is_empty() {
                    for o in hit_players {
                        self.players[o].poison = self.players[o].poison.saturating_add(n);
                    }
                } else if let Some(o) = self.h_choose_opponent(me, 0, ctx.text.contains("target")) {
                    self.players[o].poison = self.players[o].poison.saturating_add(n);
                }
            }
            "returns itself to hand" => {
                if let Some(i) = self.src_idx(ctx) {
                    self.leave(i, Zone::Hand, false);
                } else if let (Some(r), true) = (
                    ctx.card_ref,
                    text.starts_with("when enchanted creature dies, return ~ to its owner's hand")
                        && !ctx.snap.as_ref().is_some_and(|s| s.is_token()),
                ) {
                    // Angelic Destiny: from the graveyard it went to with its creature.
                    let pl = &mut self.players[r.0 as usize];
                    if let Some(k) = pl.graveyard.iter().rposition(|&c| c == r.1) {
                        pl.graveyard.remove(k);
                        pl.hand.push(r.1);
                        self.emit(Ev::LeavesGraveyard, r.0 as usize, None);
                    }
                }
            }
            // "Prevent all combat damage that would be dealt to it this turn" (Fleeting
            // Flight): the creature just targeted. (Fog Bank's own is a keyword of the card:
            // `compile::NO_COMBAT_DAMAGE_TO`.)
            "prevents combat damage to or by one creature" => {
                if text.contains("combat damage that would be dealt to it this turn") {
                    for id in self.last_targets.clone() {
                        if let Some(i) = self.idx(id) {
                            self.perms[i].temp_kw |= NO_COMBAT_DAMAGE_TO;
                        }
                    }
                    self.recalc();
                }
            }
            "weakens a creature's attack" | "weakens attackers" => {
                let n: i16 = match text
                    .split("gets -")
                    .nth(1)
                    .and_then(|r| r.split('/').next())
                {
                    // "-X/-0, where X is the number of cards in your graveyard".
                    Some("x") => stat(self.x_value(ctx, &Amount { n: 2, x: true })),
                    Some(d) => d.parse().unwrap_or(2),
                    None => 2,
                };
                // "Target creature gets -5/-0" is one creature.
                let mass = label == "weakens attackers" && !text.contains("target creature");
                let one = super::compile::weakened_creature(&text);
                let t = if mass { Target { mass, whose: Whose::Theirs, ..*one } } else { *one };
                for id in self.choose(ctx, &t, true) {
                    if let Some(i) = self.idx(id) {
                        self.perms[i].temp_p = stat_add(self.perms[i].temp_p, -(n as i32));
                    }
                }
            }
            // "When this creature dies, put its counters on up to one target creature you
            // control" (Graft Surgeon): onto your biggest creature.
            "moves its counters" => {
                let n = ctx.snap.as_ref().map_or(0, |s| s.counters.max(0) as i32);
                // (Asked once, as the trigger goes on the stack: `Game::perm_target`.)
                let best = self.perm_target(ctx, &super::compile::OWN_CREATURE, |g| {
                    let mine = g.own_targets(ctx, ctx.src);
                    let best = mine.iter().copied().max_by_key(|&i| g.perms[i].p);
                    g.h_pick(me, &mine, "Put its counters on which creature?", best, false)
                });
                if let (true, Some(i)) = (n > 0, best) {
                    self.add_counters(i, n);
                }
                // The other kinds too (Graft Surgeon: "put its counters on ..."): shield,
                // stun, keyword counters and the rest.
                if let (Some(old), Some(i)) = (ctx.snap.as_ref(), best) {
                    let id = self.perms[i].id;
                    let printed = old.card.map_or(0, |r| self.card(r).kw);
                    if old.other_counters > 0 {
                        self.add_other_counters(i, old.other_counters);
                    }
                    if let Some(i) = self.idx(id) {
                        let x = &mut self.perms[i];
                        x.hone = stat_add(x.hone, (old.hone.max(0)) as i32);
                        x.shield += old.shield;
                        x.stun += old.stun;
                        if old.tok == Tok::None && !old.no_abilities {
                            x.kw |= old.kw & !printed;
                        }
                        self.recalc();
                    }
                }
            }
            "heals himself" => {
                if let Some(i) = self.src_idx(ctx) {
                    self.perms[i].damage = 0;
                }
            }
            "returns the exiled card" | "returns an exiled card" => {
                // Only a card the source itself exiled (linked abilities, CR 607): last
                // known information when the source has died.
                let held = self
                    .src_perm(ctx)
                    .map(|x| x.exiled_with)
                    .unwrap_or_default();
                // "Put a card exiled with ~ into its owner's hand": one card; the others
                // stay for the next time (Roads Go Ever, Ever On, chapters II and III).
                let mut returned = None;
                for (k, (owner, r)) in held.into_iter().enumerate() {
                    let pl = &mut self.players[owner as usize];
                    if let Some(pos) = pl.exile.iter().position(|&c| c == r.1) {
                        pl.exile.remove(pos);
                        pl.hand.push(r.1);
                        if label == "returns an exiled card" {
                            returned = Some(k);
                            break;
                        }
                    }
                }
                if let Some(s) = self.src_idx(ctx) {
                    match returned {
                        Some(k) if label == "returns an exiled card" => {
                            self.perms[s].exiled_with.drain(..=k);
                        }
                        _ => self.perms[s].exiled_with.clear(),
                    }
                }
            }
            "recycles a graveyard card" => {
                // "Put target card from your graveyard on the bottom" (Paradox Shaper):
                // announced; the bot takes the latest one.
                let pick = if super::compile::recycles_one_card(&text) {
                    self.grave_target(ctx, |g| {
                        let all: Vec<usize> = (0..g.players[me].graveyard.len()).collect();
                        let last = all.last().copied();
                        g.h_card(
                            me,
                            me,
                            Pile::Graveyard,
                            &all,
                            "Put which card on the bottom of your library?",
                            last,
                            false,
                        )
                        .map(|k| (me, k))
                    })
                } else {
                    self.players[me].graveyard.len().checked_sub(1).map(|k| (me, k))
                };
                if self.ext.announcing {
                    return;
                }
                if let Some((_, k)) = pick {
                    let c = self.players[me].graveyard.remove(k);
                    self.players[me].library.insert(0, c);
                }
            }
            // "Remove up to three counters from another target creature or planeswalker"
            // (Mabel, Bitter Recluse): one with counters, on either side - an opponent's
            // loyalty, +1/+1, shield or other counters, or the stun and -1/-1 counters on one
            // of ours; up to three in all, of any kinds.
            "removes counters"
                if text.contains(
                    "remove up to three counters from another target creature or planeswalker",
                ) =>
            {
                let t = Target {
                    kind: Kind::CreatureOrPlaneswalker,
                    whose: Whose::Any,
                    mass: false,
                    other: true,
                    restricted: false,
                    restr: Default::default(),
                    count: 1,
                };
                let gain = |g: &Self, i: usize| -> f32 {
                    let x = &g.perms[i];
                    if x.ctrl as usize == me {
                        (x.stun as i16 + (-x.counters).max(0)).min(3) as f32
                    } else {
                        let walker = if x.is(T_PLANESWALKER) && x.loyalty > 0 {
                            if x.loyalty <= 3 {
                                ai::perm_value(g, i).max(3.0)
                            } else {
                                3.0
                            }
                        } else {
                            0.0
                        };
                        walker.max(
                            (x.counters.max(0) + x.shield as i16 + x.other_counters.max(0)).min(3)
                                as f32,
                        )
                    }
                };
                let mut cands = self.candidates(ctx, &t, true);
                for i in self.candidates(ctx, &t, false) {
                    if !cands.contains(&i) {
                        cands.push(i);
                    }
                }
                let pick = cands
                    .iter()
                    .copied()
                    .filter(|&i| Some(self.perms[i].id) != ctx.src && gain(self, i) > 0.0)
                    .max_by(|&a, &b| gain(self, a).partial_cmp(&gain(self, b)).unwrap());
                cands.retain(|&i| Some(self.perms[i].id) != ctx.src);
                // (Announced as the trigger goes on the stack, its ward and what targeting
                // sets off with it: `Game::perm_target`.)
                let announced = !self.ext.announcing && self.ext.stored_targets.is_some();
                let pick = self.perm_target(ctx, &t, |g| {
                    g.h_pick(
                        me,
                        &cands,
                        "Remove up to three counters from which permanent? (or none)",
                        pick,
                        true,
                    )
                });
                if let Some(i) = pick {
                    let id = self.perms[i].id;
                    if !announced {
                        if self.perms[i].ctrl as usize != me && !self.ward_target(me, i) {
                            return;
                        }
                        self.actor = me as u8;
                        self.emit_targeted(id);
                    }
                    let Some(i) = self.idx(id) else { return };
                    let mine = self.perms[i].ctrl as usize == me;
                    let x = &mut self.perms[i];
                    let mut left = 3i16;
                    if mine {
                        let k = (x.stun as i16).min(left);
                        x.stun -= k as u8;
                        left -= k;
                        let k = (-x.counters).max(0).min(left);
                        x.counters = stat_add(x.counters, k as i32);
                    } else {
                        if x.is(T_PLANESWALKER) {
                            let k = x.loyalty.max(0).min(left);
                            x.loyalty = stat_add(x.loyalty, -(k as i32));
                            left -= k;
                        }
                        let k = x.counters.max(0).min(left);
                        x.counters = stat_add(x.counters, -(k as i32));
                        left -= k;
                        let k = (x.shield as i16).min(left);
                        x.shield -= k as u8;
                        left -= k;
                        let k = x.other_counters.max(0).min(left);
                        x.other_counters = stat_add(x.other_counters, -(k as i32));
                    }
                    self.recalc();
                }
            }
            "removes counters" => {
                if let Some(i) = self
                    .h_targets(
                        ctx,
                        &self.candidates(
                            ctx,
                            &Target {
                                kind: Kind::Permanent,
                                whose: Whose::Theirs,
                                mass: false,
                                other: false,
                                restricted: false,
                                restr: Default::default(),
                                count: 1,
                            },
                            true,
                        ),
                        &[],
                         1,
                        true,
                    )
                    .first()
                    .copied()
                {
                    let x = &mut self.perms[i];
                    x.counters = x.counters.min(0);
                    x.loyalty = (x.loyalty - 2).max(0);
                }
            }
            // "Target opponent gains control of target permanent you control" (Harmless
            // Offering): both chosen as it is cast, and it happens only if both are still
            // legal (CR 608.2b).
            "gives a permanent away" if super::compile::gives_a_target_away(&text) => {
                let own = &*super::compile::OWN_PERMANENT;
                if !self.ext.announcing && self.ext.stored_targets.is_some() {
                    let ids = self.take_stored_slot().unwrap_or_default();
                    let ok = ids.len() == 2 && ids.iter().all(|&id| self.target_legal_now(ctx, own, id));
                    let o = ids.first().and_then(|&id| subject_player(id));
                    let i = ids.get(1).and_then(|&id| self.idx(id));
                    match (o, i) {
                        (Some(o), Some(i)) if ok => self.gain_control(i, o as u8, ControlEnds::Never),
                        _ => self.note(|| "    (a target is gone or no longer legal)".into()),
                    }
                    return;
                }
                let bot = ai::sacrifice_choice_r(self, me, 0xFFFF, &Default::default());
                let mine: Vec<usize> =
                    (0..self.perms.len()).filter(|&i| self.perms[i].ctrl as usize == me).collect();
                let i = self.h_pick(me, &mine, "Give away which permanent?", bot, false);
                let o = self.h_choose_opponent(me, 0, true);
                let (Some(i), Some(o)) = (i, o) else { return };
                if self.ext.announcing {
                    self.player_target(ctx, |_| Some(o));
                    self.perm_target(ctx, own, |_| Some(i));
                } else {
                    self.gain_control(i, o as u8, ControlEnds::Never);
                }
            }
            "gives a permanent away" => {
                // Gives away its worst permanent to an opponent.
                if let (Some(i), Some(o)) = (
                    self.h_sacrifice(me, T_NONLAND, &Default::default()),
                    self.h_choose_opponent(me, 0, ctx.text.contains("target")),
                ) {
                    self.gain_control(i, o as u8, ControlEnds::Never);
                }
            }
            "sets base power/toughness"
                if base_pt_of(&text).is_some()
                    || text.contains("equal to ~'s power and toughness") =>
            {
                self.set_base_pt(ctx);
            }
            "transforms" => {
                if let Some(i) = self.src_idx(ctx) {
                    self.transform(i);
                }
            }
            "extra turn" => {
                self.players[me].extra_turns = self.players[me].extra_turns.saturating_add(1);
            }
            // Time Stop: the stack is exiled and the rest of the turn is skipped (combat
            // damage included).
            "ends the turn" => {
                self.end_turn = true;
                self.fog = true;
                self.pending.clear();
            }
            // In our combat, before blocks: the defender's blocker that would cost us most.
            // (The player at the table targets it themselves: the arm below.)
            // (Announced: resolving takes the target chosen then, in the arm below.)
            "can't block this turn"
                if !self.is_human(me)
                    && (self.ext.announcing || self.ext.stored_targets.is_none())
                    && ai::net_target(self, me).is_some_and(|(id, _)| {
                        // (Not one with hexproof: the arm below picks among the legal ones.)
                        self.legal_now(ctx, &super::compile::THEIR_CREATURE, id)
                    }) =>
            {
                let net = ai::net_target(self, me).and_then(|(id, _)| self.idx(id));
                let net = self.perm_target(ctx, &super::compile::THEIR_CREATURE, |_| net);
                if let Some(i) = net {
                    self.perms[i].temp_kw |= CANT_BLOCK;
                    if self.log.is_some() {
                        let d = self.id_desc(self.perms[i].id);
                        self.note(|| format!("  {} can't block this turn", d));
                    }
                    self.recalc();
                }
            }
            "puts a land from hand onto the battlefield" => {
                // The land in hand that makes the most colours.
                let pl = &self.players[me];
                let pick = (0..pl.hand.len())
                    .filter(|&h| pl.cards[pl.hand[h] as usize].is(T_LAND))
                    .max_by_key(|&h| pl.cards[pl.hand[h] as usize].produces.count_ones());
                let lands: Vec<usize> = (0..pl.hand.len())
                    .filter(|&h| pl.cards[pl.hand[h] as usize].is(T_LAND))
                    .collect();
                let pick = self.h_hand_card(
                    me,
                    &lands,
                    "Put which land from your hand onto the battlefield? (or none)",
                    pick,
                );
                if let Some(h) = pick {
                    let c = self.players[me].hand.remove(h);
                    if let Some(i) = self.enter_card(me, c, me, false) {
                        if text.contains("onto the battlefield tapped") {
                            self.perms[i].tapped = true;
                        }
                    }
                }
            }
            "can't block this turn" => {
                let t = Target {
                    kind: Kind::Creature,
                    whose: Whose::Theirs,
                    mass: false,
                    other: false,
                    restricted: false,
                    restr: Default::default(),
                    count: 1,
                };
                let ids = self.choose(ctx, &t, true);
                if self.ext.announcing {
                    self.ext.announce_out = ids;
                    return;
                }
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        self.perms[i].temp_kw |= CANT_BLOCK;
                    }
                }
                self.recalc();
            }
            // "Fblthp's owner shuffles him into their library".
            "shuffles itself into its library" => {
                if let Some(i) = self.src_idx(ctx) {
                    let owner = self.perms[i].owner as usize;
                    self.leave(i, Zone::Library(false), false);
                    let mut lib = std::mem::take(&mut self.players[owner].library);
                    lib.shuffle(&mut self.rng);
                    self.players[owner].library = lib;
                }
            }
            // Wishclaw Talisman: the least threatening opponent gets it.
            "gives itself to an opponent" => {
                let to = self.opponents(me).into_iter().min_by(|&a, &b| {
                    ai::threat(self, a)
                        .partial_cmp(&ai::threat(self, b))
                        .unwrap()
                });
                let to = self.h_opponent_or(me, to, "Which opponent gains control of it?", false);
                if let (Some(i), Some(o)) = (self.src_idx(ctx), to) {
                    self.gain_control(i, o as u8, ControlEnds::Never);
                    self.recalc();
                }
            }
            // Tinybones: the discarded card goes to exile with a stash counter, playable by
            // us on our turns.
            "you get an emblem" => {
                // The emblem abilities of the loyalty ability resolving.
                let Some(r) = ctx.card_ref else { return };
                let Some(k) = self.card(r).abilities.iter().position(|a| a.text == *text) else {
                    return;
                };
                let ks: Vec<u16> = self
                    .card(r)
                    .emblems
                    .iter()
                    .enumerate()
                    .filter(|(_, (from, _))| *from as usize == k)
                    .map(|(j, _)| j as u16)
                    .collect();
                for j in ks {
                    self.players[me].emblems.push((r, j));
                }
                self.recalc();
            }
            // "Up to one target creature gets -4/-1 until your next turn" (Garruk).
            "gets +N/+N until your next turn" => {
                let Some(pt) = text.split(" gets ").nth(1) else {
                    return;
                };
                let pt = pt.split(' ').next().unwrap_or("");
                let Some((p, t)) = pt.split_once('/') else {
                    return;
                };
                let num = |s: &str| s.trim_start_matches('+').parse::<i16>().ok();
                let (Some(dp), Some(dt)) = (num(p), num(t)) else {
                    return;
                };
                let harmful = dp + dt < 0;
                // (Anyone's creature; the bot's choice is an opponent's when it harms.)
                let t = &*super::compile::ANY_CREATURE;
                for id in self.choose(ctx, t, harmful) {
                    if let Some(i) = self.idx(id) {
                        self.until_next_turn(i, dp, dt, me);
                    }
                }
                self.recalc();
            }
            // (The card was exiled as it was discarded: see `Game::emit`.)
            "stashes the discarded card" => {}
            // The Sentry: The Void, a 5/5 flying indestructible token, for the opponent it
            // helps least.
            "an opponent creates a creature token" => {
                let targeted = targets_one_player(&text, &Effect::Rule(label.into()));
                let pick = |g: &Self| {
                    // (A target: not a player with hexproof, CR 702.11c.)
                    let o = g
                        .opponents(me)
                        .into_iter()
                        .filter(|&o| !(targeted && g.player_hexproof(o)))
                        .min_by(|&a, &b| ai::threat(g, a).partial_cmp(&ai::threat(g, b)).unwrap());
                    g.h_opponent_or(me, o, "Which opponent creates the token?", true)
                };
                // ("Target opponent creates ..." (The Sentry): a target.)
                let o = if targeted {
                    let o = self.player_target(ctx, pick);
                    if self.ext.announcing {
                        return;
                    }
                    o
                } else {
                    pick(self)
                };
                let Some(o) = o else {
                    return;
                };
                let rest = text.split("creates ").nth(1).unwrap_or("");
                let (p, t) = rest
                    .split_whitespace()
                    .find_map(|w| {
                        let (p, t) = w.split_once('/')?;
                        Some((p.parse().ok()?, t.trim_end_matches(',').parse().ok()?))
                    })
                    .unwrap_or((1, 1));
                let with = rest.split(" with ").nth(1).unwrap_or("");
                let with = with.split('"').next().unwrap_or("");
                let kw = KEYWORDS
                    .iter()
                    .filter(|(k, _)| with.contains(k))
                    .fold(0, |m, (_, b)| m | b);
                let Some(i) = self.make_token(o, p, t, kw, token_subtypes(&text)) else {
                    return;
                };
                self.perms[i].colors = token_colors(&text);
                // Abilities in quotes, a name ("The Void, a legendary ... token with "The
                // Void attacks each combat if able""): the card's token.
                if let Some(r) = ctx
                    .card_ref
                    .filter(|_| text.contains("\"") || text.contains(", a legendary "))
                    .filter(|&r| self.card(r).token.is_some())
                {
                    let tk = self
                        .card(r)
                        .token
                        .as_deref()
                        .map_or((0, 0), |t| (t.kw, t.types));
                    let x = &mut self.perms[i];
                    x.tok_src = Some(r);
                    x.kw |= tk.0;
                    x.types |= tk.1 & T_LEGENDARY;
                }
                self.after_enter(i);
            }
            // The permanent itself becomes a creature (for good, or until end of turn).
            "becomes a creature" => {
                let Some(i) = self.src_idx(ctx) else { return };
                if self.perms[i].is_creature() && text.contains("isn't a creature") {
                    return;
                }
                let rest = text.split(" become").nth(1).unwrap_or("");
                let mut pt = rest
                    .split_whitespace()
                    .find_map(|w| {
                        let (p, t) = w.split_once('/')?;
                        Some((p.parse::<i16>().ok()?, t.parse::<i16>().ok()?))
                    })
                    .unwrap_or((0, 0));
                // "Power and toughness are each equal to the number of lands you control":
                // counted now. ("+1/+1 for each artifact" is the ability's own pump.)
                if let Some(what) = rest.split("equal to the number of ").nth(1) {
                    let n = stat(self.count_of(me, ctx.src, what).unwrap_or(0) as i32);
                    pt = (n, n);
                }
                let with = rest.split(" with ").nth(1).unwrap_or("");
                let with = with.split('"').next().unwrap_or("");
                let kw = KEYWORDS
                    .iter()
                    .filter(|(k, _)| with.contains(k))
                    .fold(0, |m, (_, b)| m | b);
                let ts = self.stamp();
                let x = &mut self.perms[i];
                // An Equipment that becomes a creature falls off (CR 301.5c).
                if x.is(T_EQUIPMENT) {
                    x.attached = None;
                }
                if text.contains("until end of turn") {
                    x.temp_creature = true;
                    x.temp_base = Some(pt);
                    x.temp_base_ts = ts;
                    x.grant_eot(kw, ts);
                    // "Becomes a 0/0 Elemental creature until end of turn" (Crawling Barrens).
                    let (types, subs) = becomes_types(&text);
                    x.add_types_eot(types & !T_CREATURE, &subs);
                } else {
                    x.types |= T_CREATURE;
                    x.base_p = pt.0;
                    x.base_t = pt.1;
                    x.kw |= kw;
                    // "Becomes a Bear creature in addition to its other types" (Beorn's
                    // Hospitality): its creature types too (CR 205.1b).
                    let named = rest
                        .trim_start_matches('s')
                        .trim_start()
                        .trim_start_matches("an ")
                        .trim_start_matches("a ");
                    if let Some(words) = named.split(" creature").next().filter(|_| named.contains(" creature")) {
                        for w in words.split_whitespace() {
                            let skip = w.contains('/')
                                || matches!(
                                    w,
                                    "white" | "blue" | "black" | "red" | "green" | "colorless"
                                        | "artifact" | "legendary" | "enchantment" | "land"
                                        | "and"
                                );
                            if !skip && !x.subtypes.iter().any(|s| s == w) {
                                x.subtypes.push(w.to_string());
                            }
                        }
                    }
                    // "... with vigilance and all creature types" (Soulstone Sanctuary).
                    if with.contains("all creature types") {
                        for t in CHANGELING_TYPES {
                            if !x.subtypes.iter().any(|s| s == t) {
                                x.subtypes.push(t.to_string());
                            }
                        }
                    }
                    // 'Gains "power and toughness are each equal to the number of lands
                    // you control"': followed from now on, as lands come and go.
                    if rest.contains("equal to the number of lands you control") {
                        let id = x.id;
                        if !self.ext.land_pt.contains(&id) {
                            self.ext.land_pt.push(id);
                        }
                    }
                }
                self.recalc();
            }
            "attacks change until your next turn" => {
                let Some(pt) = text.split(" get").nth(1) else {
                    return;
                };
                let pt = pt.trim_start_matches('s').trim();
                let pt = pt.split(' ').next().unwrap_or("");
                let Some((p, t)) = pt.split_once('/') else {
                    return;
                };
                let num = |s: &str| s.trim_start_matches('+').parse::<i16>().ok();
                let (Some(dp), Some(dt)) = (num(p), num(t)) else {
                    return;
                };
                if text.contains("attacks you") {
                    self.players[me].attacked_power += dp;
                } else {
                    let kw = KEYWORDS
                        .iter()
                        .filter(|(k, _)| text.contains(&format!("gain {}", k)))
                        .fold(0, |m, (_, b)| m | b);
                    self.players[me].attack_bonus = Some((dp, dt, kw));
                }
            }
            "spells cost less this turn" => {
                let Some(rest) = text.split(" cost {").nth(1) else {
                    return;
                };
                let n = rest
                    .split('}')
                    .next()
                    .and_then(|d| d.parse::<u8>().ok())
                    .unwrap_or(1);
                let what = text
                    .split(" spells you cast this turn")
                    .next()
                    .unwrap_or("");
                let types = filter_of(what).types;
                let types = if types == 0 { 0xFFFF } else { types };
                self.players[me].turn_reduction.push((n, types));
            }
            "the next spell this turn is free" => {
                let what = text.split("the next ").nth(1).unwrap_or("");
                let what = what.split(" spell").next().unwrap_or("");
                let colors = what
                    .split([' ', ','])
                    .fold(0u8, |m, w| m | crate::playtest::compile::color_word(w));
                let types = filter_of(what).types;
                self.players[me].free_next = Some((
                    if colors == 0 { 0b11111 } else { colors },
                    if types == 0 { 0xFFFF } else { types },
                ));
            }
            "assigns combat damage by toughness" => {
                self.players[me].toughness_damage_turn = true;
            }
            "returns when it dies" => {
                let t = Target {
                    kind: Kind::Creature,
                    // ("Target creature": anyone's, though the bots keep to their own.)
                    whose: if super::compile::lends_a_return(&text) { Whose::Any } else { Whose::Yours },
                    mass: false,
                    other: false,
                    restricted: false,
                    restr: Default::default(),
                    count: 1,
                };
                for id in self.choose(ctx, &t, false) {
                    if let Some(i) = self.idx(id) {
                        self.perms[i].returns_on_death = RETURNS
                            | if text.contains("with a +1/+1 counter") {
                                RETURNS_COUNTER
                            } else {
                                0
                            }
                            | if text.contains("create a treasure") {
                                RETURNS_TREASURE
                            } else {
                                0
                            };
                    }
                }
            }
            "turns a permanent into a creature" | "sets base power/toughness" => {
                if let Some(a) = self
                    .src_perm(ctx)
                    .and_then(|s| s.attached)
                    .and_then(|id| self.idx(id))
                {
                    let x = &mut self.perms[a];
                    x.types |= T_CREATURE;
                    if x.base_t <= 0 {
                        x.base_p = 4;
                        x.base_t = 4;
                    }
                }
            }
            "adds to noncombat damage" => {}
            "everyone draws an extra card" => {
                // Dictate of Kruphix: "At the beginning of each player's draw step, that
                // player draws an additional card": the player whose draw step it is.
                let a = self.active;
                if self.players[a].alive {
                    self.draw(a, 1);
                }
            }
            "exiles itself" => {
                if let Some(i) = self.src_idx(ctx) {
                    self.leave(i, Zone::Exile, false);
                }
            }
            "you lose the game" => {
                if !self.cant_lose(me) {
                    self.players[me].alive = false;
                }
            }
            "discards your hand" | "each player discards their hand" => {
                let mut who: Vec<usize> = if label.starts_with("each") {
                    (0..self.players.len())
                        .filter(|&o| self.players[o].alive)
                        .collect()
                } else {
                    vec![me]
                };
                // "Each player may discard their hand and draw seven cards" (Arc of
                // Fortune): each chooses, in turn order from the active player (CR 101.4),
                // then those who chose to discard; the others draw nothing.
                self.ext.wheel_declined = 0;
                if text.contains("each player may discard their hand") {
                    let n = self.players.len();
                    let order: Vec<usize> = (0..n).map(|k| (self.active + k) % n).collect();
                    let mut keep = Vec::new();
                    for o in order {
                        if who.contains(&o) && !self.h_wheels(o, me) {
                            self.ext.wheel_declined |= 1 << o;
                            keep.push(o);
                        }
                    }
                    who.retain(|o| !keep.contains(o));
                }
                for o in who {
                    let hand = std::mem::take(&mut self.players[o].hand);
                    if o == me {
                        self.last_discarded = hand.len() as i32;
                    }
                    for &c in &hand {
                        self.players[o].grave_push(c);
                        self.emit(Ev::Discard, o, None);
                    }
                    self.to_graveyard(o, &hand);
                }
            }
            // "You lose life equal to the number of cards drawn this way".
            "you lose life equal to it" if text.contains("cards drawn this way") => {
                let n = self.last_drawn;
                self.lose_life(me, n);
            }
            "you lose life equal to it" => {
                // "That permanent's mana value": what the spell just removed.
                let n = self.last_left.as_ref().map_or(0, |x| {
                    if text.contains("mana value") {
                        x.card.map_or(0, |r| self.card(r).mv as i32)
                    } else if text.contains("toughness") {
                        x.t as i32
                    } else {
                        x.p as i32
                    }
                });
                self.lose_life(me, n);
            }
            "its controller gains life equal to its power" => {
                if let Some(x) = self.last_left.clone() {
                    self.gain_life(x.ctrl as usize, x.p.max(0) as i32);
                }
            }
            l if l.starts_with("its controller gets a ") => {
                // The token goes to whoever controlled what was just destroyed or exiled.
                let pt: Vec<i32> = l
                    .trim_start_matches("its controller gets a ")
                    .trim_end_matches(" token")
                    .split('/')
                    .filter_map(|d| d.parse().ok())
                    .collect();
                let ctrl = self.target_ctrl(&self.last_targets);
                if let (Some(o), [p, t]) = (ctrl, pt.as_slice()) {
                    if self.players.get(o).is_some_and(|pl| pl.alive) {
                        if let Some(i) = self.make_token(o, *p, *t, 0, token_subtypes(&text)) {
                            self.perms[i].colors = token_colors(&text);
                            self.after_enter(i);
                        }
                    }
                }
            }
            "exiles a graveyard" | "exiles a graveyard card" => {
                // The opponent whose graveyard matters most (the most creature cards).
                let creatures = |g: &Self, o: usize| {
                    g.players[o]
                        .graveyard
                        .iter()
                        .filter(|&&c| g.players[o].cards[c as usize].is(T_CREATURE))
                        .count()
                };
                // "Exile (up to one) target card from a graveyard" (Soul-Guide Lantern,
                // Scavenging Ooze): the card chosen as the ability goes on the stack, exiled
                // if it is still there (CR 608.2b).
                let one_card = label == "exiles a graveyard card"
                    && super::compile::exiles_one_graveyard_card(&text);
                // (Two in one slot: Soul-Shackled Zombie.)
                let two_cards = label == "exiles a graveyard card"
                    && super::compile::exiles_two_graveyard_cards(&text);
                if (one_card || two_cards) && !self.ext.announcing && self.ext.stored_targets.is_some() {
                    self.ext.exiled_creatures = 0;
                    for id in self.take_stored_slot().unwrap_or_default() {
                        let Some((o, k)) = self.card_target_now(id) else {
                            self.note(|| "    (its target is gone or no longer legal)".into());
                            continue;
                        };
                        let c = self.players[o].graveyard.remove(k);
                        if self.players[o].cards[c as usize].is(T_CREATURE) {
                            self.ext.exiled_creatures += 1;
                        }
                        self.players[o].exile.push(c);
                        self.emit(Ev::LeavesGraveyard, o, None);
                    }
                    return;
                }
                // ("Exile all cards from target player's graveyard" (Bojuka Bog): a target,
                // chosen as the ability goes on the stack.)
                let targeted = label == "exiles a graveyard"
                    && targets_one_player(&text, &Effect::Rule(label.into()));
                let stored = (targeted && !self.ext.announcing && self.ext.stored_targets.is_some())
                    .then(|| self.player_target(ctx, |_| None));
                let o = if let Some(o) = stored {
                    let Some(o) = o else { return };
                    o
                } else {
                    // (A target: not a player with hexproof, CR 702.11c.)
                    let Some(o) = self
                        .opponents(me)
                        .into_iter()
                        .filter(|&o| !(targeted && self.player_hexproof(o)))
                        .max_by_key(|&o| (creatures(self, o), self.players[o].graveyard.len()))
                    else {
                        return;
                    };
                    // The player at the table says whose graveyard (any with cards in it).
                    let o = if self.is_human(me) && !text.contains("each opponent's graveyard") {
                        let whose: Vec<usize> = self
                            .opponents(me)
                            .into_iter()
                            .chain((!text.contains("opponent")).then_some(me))
                            .filter(|&q| !self.players[q].graveyard.is_empty())
                            .filter(|&q| !(targeted && q != me && self.player_hexproof(q)))
                            .collect();
                        if whose.len() > 1 {
                            self.h_choose(
                                me,
                                "Whose graveyard?",
                                || {
                                    whose
                                        .iter()
                                        .map(|&q| {
                                            format!(
                                                "P{}'s graveyard ({} cards, {} creature cards)",
                                                q,
                                                self.players[q].graveyard.len(),
                                                creatures(self, q)
                                            )
                                        })
                                        .collect()
                                },
                                whose.iter().position(|&q| q == o),
                                false,
                            )
                            .and_then(|k| whose.get(k).copied())
                            .unwrap_or(o)
                        } else {
                            // (The one graveyard with cards in it, perhaps their own.)
                            whose.first().copied().unwrap_or(o)
                        }
                    } else {
                        o
                    };
                    if targeted && self.ext.announcing {
                        self.player_target(ctx, |_| Some(o));
                        return;
                    }
                    o
                };
                if label == "exiles a graveyard" {
                    // "Exile each opponent's graveyard" (Soul-Guide Lantern): all of them.
                    let whose = if text.contains("each opponent's graveyard") {
                        self.opponents(me)
                    } else {
                        vec![o]
                    };
                    for o in whose {
                        let gy = std::mem::take(&mut self.players[o].graveyard);
                        let n = gy.len();
                        self.note(|| format!("  P{}'s graveyard is exiled ({} cards)", o, n));
                        self.players[o].exile.extend(gy);
                        if n > 0 {
                            self.emit(Ev::LeavesGraveyard, o, None);
                        }
                    }
                    return;
                } else {
                    let n = if text.contains("up to two") { 2 } else { 1 };
                    // "If at least one creature card was exiled this way" (Soul-Shackled
                    // Zombie): a creature card first; the count is kept for the rest.
                    let wants_creature = text.contains("creature card was exiled this way")
                        || text.contains("from a graveyard. if it was a creature card");
                    self.ext.exiled_creatures = 0;
                    // (Announcing two: the first isn't chosen again.)
                    let mut had: Option<usize> = None;
                    for _ in 0..n {
                        let pl = &self.players[o];
                        let is_creature = |k: usize| pl.cards[pl.graveyard[k] as usize].is(T_CREATURE);
                        let worth = |k: usize| {
                            let c = &pl.cards[pl.graveyard[k] as usize];
                            let first = wants_creature
                                && self.ext.exiled_creatures == 0
                                && !had.is_some_and(is_creature)
                                && c.is(T_CREATURE);
                            c.value + if first { 1000.0 } else { 0.0 }
                        };
                        let best = (0..pl.graveyard.len())
                            .filter(|&k| Some(k) != had)
                            .max_by(|&a, &b| worth(a).partial_cmp(&worth(b)).unwrap());
                        let best = if self.is_human(me) {
                            let cands: Vec<usize> =
                                (0..pl.graveyard.len()).filter(|&k| Some(k) != had).collect();
                            self.h_card(
                                me,
                                o,
                                Pile::Graveyard,
                                &cands,
                                &format!("Exile which card from P{}'s graveyard? (or none)", o),
                                best,
                                true,
                            )
                        } else {
                            best
                        };
                        if one_card && self.ext.announcing {
                            self.grave_target(ctx, |_| best.map(|k| (o, k)));
                            return;
                        }
                        if two_cards && self.ext.announcing {
                            if best.is_none() {
                                break;
                            }
                            self.grave_target(ctx, |_| best.map(|k| (o, k)));
                            had = best;
                            continue;
                        }
                        if let Some(k) = best {
                            let c = self.players[o].graveyard.remove(k);
                            if self.players[o].cards[c as usize].is(T_CREATURE) {
                                self.ext.exiled_creatures += 1;
                            }
                            self.players[o].exile.push(c);
                        }
                    }
                }
                if self.ext.announcing {
                    return;
                }
                self.emit(Ev::LeavesGraveyard, o, None);
            }
            "extra land drop" => {
                self.players[me].extra_lands = self.players[me].extra_lands.saturating_add(1);
            }
            "doubles counters" => {
                let own = &*super::compile::OWN_PERMANENT;
                let two = super::compile::doubles_two_targets(&text);
                let stored = if two && !self.ext.announcing && self.ext.stored_targets.is_some() {
                    self.take_stored_slot()
                } else {
                    None
                };
                // "On ~" / "on this creature": itself; "on each of those creatures": the ones
                // that just got counters; "up to two target creatures": our best two.
                let ids: Vec<u32> = if let Some(mut ids) = stored {
                    // (Announced: the ones still ours and still creatures or artifacts.)
                    ids.retain(|&id| {
                        self.legal_now(ctx, own, id)
                            && self.idx(id).is_some_and(|i| {
                                self.perms[i].is_creature() || self.perms[i].is(T_ARTIFACT)
                            })
                    });
                    ids
                } else if text.contains("counters on ~") {
                    self.src_idx(ctx)
                        .map(|i| self.perms[i].id)
                        .into_iter()
                        .collect()
                } else if text.contains("those creatures") {
                    self.last_countered.clone()
                } else {
                    // "Each kind of counter on up to two target creatures and/or artifacts
                    // you control" (Zimone, Paradox Sculptor): only those kinds of permanent,
                    // and their other counters count too.
                    let every = text.contains("each kind of counter");
                    let kinds = text.contains("target creatures and/or artifacts");
                    let total = |x: &Perm| {
                        x.counters.max(0) + if every { x.other_counters.max(0) } else { 0 }
                    };
                    let mut mine: Vec<&Perm> = self
                        .perms
                        .iter()
                        .filter(|x| x.ctrl as usize == me && total(x) > 0)
                        .filter(|x| !kinds || x.is_creature() || x.is(T_ARTIFACT))
                        .collect();
                    mine.sort_by_key(|x| -total(x));
                    let ids: Vec<u32> = mine.iter().take(2).map(|x| x.id).collect();
                    if self.is_human(me) {
                        let cands: Vec<usize> =
                            mine.iter().filter_map(|x| self.idx(x.id)).collect();
                        let bot: Vec<usize> = ids.iter().filter_map(|&id| self.idx(id)).collect();
                        self.h_pick_n(
                            me,
                            &cands,
                            "Double the counters on up to two of these",
                            &bot,
                            0,
                            2,
                        )
                        .into_iter()
                        .map(|i| self.perms[i].id)
                        .collect()
                    } else {
                        ids
                    }
                };
                if two && self.ext.announcing {
                    for id in ids {
                        self.perm_target(ctx, own, |g| g.idx(id));
                    }
                    return;
                }
                let every = text.contains("each kind of counter");
                for id in ids {
                    if let Some(i) = self.idx(id) {
                        let n = self.perms[i].counters.max(0) as i32;
                        if n > 0 {
                            self.add_counters(i, n);
                        }
                        let other = self.perms[i].other_counters.max(0) as i32;
                        if every && other > 0 && !self.perms[i].is(T_SAGA) {
                            self.add_other_counters(i, stat(other));
                        }
                    }
                }
            }
            "taps itself" => {
                if let Some(i) = self.src_idx(ctx).filter(|&i| !self.perms[i].tapped) {
                    self.perms[i].tapped = true;
                    let id = self.perms[i].id;
                    self.became_tapped(id);
                }
            }
            "sacrifices itself" => {
                if let Some(i) = self.src_idx(ctx) {
                    self.sacrifice(i);
                }
            }
            "mills opponents" => {
                for o in self.opponents(me) {
                    self.mill(o, 3);
                }
            }
            "reshuffles the graveyard" => {
                let gy = std::mem::take(&mut self.players[me].graveyard);
                self.players[me].library.extend(gy);
                let mut lib = std::mem::take(&mut self.players[me].library);
                lib.shuffle(&mut self.rng);
                self.players[me].library = lib;
            }
            "returns to the top of the library" => {
                // "Put ~ from your graveyard on top of your library": only from there.
                if text.contains("from your graveyard") {
                    let r = ctx
                        .snap
                        .as_ref()
                        .and_then(|s| s.card)
                        .or_else(|| self.src_idx(ctx).and_then(|i| self.perms[i].card))
                        .or(ctx.card_ref);
                    // (A token that left isn't in the graveyard.)
                    let on_battlefield = self.src_idx(ctx).is_some()
                        || ctx.snap.as_ref().is_some_and(|s| s.is_token());
                    if let (Some(r), false) = (r, on_battlefield) {
                        let o = r.0 as usize;
                        if let Some(k) = self.players[o].graveyard.iter().rposition(|&c| c == r.1) {
                            let c = self.players[o].graveyard.remove(k);
                            self.players[o].library.push(c);
                        }
                    }
                } else if let Some(i) = self.src_idx(ctx) {
                    self.leave(i, Zone::Library(true), false);
                }
            }
            "untaps your creatures" => {
                for x in self
                    .perms
                    .iter_mut()
                    .filter(|x| x.ctrl as usize == me && x.is_creature())
                {
                    x.tapped = false;
                }
            }
            "steals the enchanted permanent" => {
                if let Some(a) = self
                    .src_perm(ctx)
                    .and_then(|s| s.attached)
                    .and_then(|id| self.idx(id))
                {
                    // For as long as the Aura stays (`Game::attach_aura`, CR 611.3a).
                    if let (true, Some(src)) = (self.perms[a].ctrl != me as u8, ctx.src) {
                        self.gain_control(a, me as u8, ControlEnds::WhileOn(src));
                    }
                }
            }
            // "Reveal exactly two cards you own from outside the game" (Extrapolate the
            // Impossible): there is no sideboard, so nothing is found.
            "fetches a card from outside the game" => {}
            // "Put your commander into your hand from the command zone" (Command Beacon):
            // cast from the hand it costs no commander tax, and it is still the commander.
            "commander to hand" => {
                if !self.players[me].command.is_empty() {
                    let (c, slot) = self.players[me].command.remove(0);
                    self.players[me].hand.push(c);
                    self.players[me].px.commander_in_hand.push((c, slot));
                }
            }
            // "Until end of turn, you may activate loyalty abilities of Jace planeswalkers
            // you control on any player's turn any time you could cast an instant" (Jace's
            // Machinations): still once each turn per planeswalker (CR 606.3); the bots
            // use it at the end of an opponent's turn (`ai::end_of_turn`).
            "loyalty abilities at instant speed" => {
                self.players[me].px.jace_instant = self.ext.turn_no;
            }
            // "The next spell you cast this turn can't be countered" (Theorist's Proxy).
            "the next spell can't be countered" => {
                self.players[me].px.next_uncounterable = self.ext.turn_no + 1;
            }
            "mountains make an extra red mana" => {
                self.players[me].px.mountain_bonus = self.ext.turn_no;
            }
            // "Exchange control of two target nonland permanents that share a card type"
            // (Burglar's Plot): their best for your least useful of the same type.
            "exchanges control" => {
                let nonland = text.contains("nonland");
                let choose = |g: &Self| -> Option<(usize, usize)> {
                    // (The bot: their best for its least useful of the same type.)
                    let v = |i: usize| ai::perm_value(g, i);
                    let best = g
                        .exchange_pairs(ctx, nonland, false)
                        .into_iter()
                        .filter(|&(m, _)| g.perms[m].commander == 0)
                        .map(|(m, o)| (v(o) - v(m), m, o))
                        .filter(|e| e.0 > 0.0)
                        .max_by(|a, b| a.0.total_cmp(&b.0));
                    if !g.is_human(me) {
                        return best.map(|b| (b.1, b.2));
                    }
                    // (A person: any two, two opponents' permanents too.)
                    let pairs = g.exchange_pairs(ctx, nonland, true);
                    let mut firsts: Vec<usize> = pairs.iter().map(|e| e.0).collect();
                    firsts.dedup();
                    let ask = "Exchange control: which permanent first? (or none)";
                    let m = g.h_pick(me, &firsts, ask, best.map(|b| b.1), true)?;
                    let others: Vec<usize> = pairs.iter().filter(|e| e.0 == m).map(|e| e.1).collect();
                    // (Suggested: the best one someone else controls.)
                    let bot = best.filter(|b| b.1 == m).map(|b| b.2).or_else(|| {
                        let away = |i: usize| g.perms[i].ctrl != g.perms[m].ctrl;
                        others.iter().copied().max_by(|&a, &b| away(a).cmp(&away(b)).then(v(a).total_cmp(&v(b))))
                    });
                    g.h_pick(me, &others, "Exchange it for which permanent?", bot, false).map(|o| (m, o))
                };
                // (Both must still be legal, and share a type: CR 701.12a.)
                let pair = self
                    .pair_target(ctx, &super::compile::ANY_PERMANENT, choose)
                    .and_then(|(m, o)| Some((self.idx(m)?, self.idx(o)?)))
                    .filter(|&(m, o)| self.shared_types(m, o, nonland) != 0)
                    // (Two of one player's: nothing happens, CR 701.12b.)
                    .filter(|&(m, o)| self.perms[m].ctrl != self.perms[o].ctrl);
                if let Some((m, o)) = pair {
                    // Two control effects with one timestamp order (CR 701.12a).
                    let (cm, co) = (self.perms[m].ctrl, self.perms[o].ctrl);
                    let ido = self.perms[o].id;
                    self.gain_control(m, co, ControlEnds::Never);
                    if let Some(o) = self.idx(ido) {
                        self.gain_control(o, cm, ControlEnds::Never);
                    }
                }
            }
            // "Exile all but the bottom card of each opponent's library".
            "exiles opponents' libraries" => {
                for o in self.opponents(me) {
                    let keep = if text.contains("all but the bottom card") {
                        1
                    } else {
                        0
                    };
                    let pl = &mut self.players[o];
                    let gone = pl.library.split_off(keep.min(pl.library.len()));
                    pl.exile.extend(gone);
                }
            }
            // "can't stay in a graveyard", "exiles cards instead of the graveyard": the cards
            // simply don't come back; the simulator's recursion only uses what's left there.
            "can't stay in a graveyard" | "exiles cards instead of the graveyard" => {}
            "stops all life gain" | "stops opponents' life gain" => {} // static, checked in `gain_life`
            // "Regenerate ~", "regenerate target creature": a shield for this turn (CR
            // 701.19; used in `Game::regenerates`). The target: the creature of ours most
            // in danger (most damage taken relative to toughness), else the source.
            "regenerates" => {
                let pick = if text.contains("regenerate target creature") {
                    (0..self.perms.len())
                        .filter(|&i| {
                            self.perms[i].ctrl as usize == me && self.perms[i].is_creature()
                        })
                        .max_by_key(|&i| {
                            let x = &self.perms[i];
                            (x.damage as i32 * 100 / (x.t as i32).max(1), x.p as i32)
                        })
                } else {
                    self.src_idx(ctx)
                };
                if let Some(i) = pick {
                    self.perms[i].regen = self.perms[i].regen.saturating_add(1);
                }
            }
            // Bolt Bend: the new target is picked where the spell is cast (`ai::redirect`).
            "redirects a spell" => self.ext.redirected = true,
            // Pain lands, Ancient Tomb, Sulfuric Vortex hitting its own controller.
            "damage to you" => {
                let n = text
                    .split(" damage to you")
                    .next()
                    .and_then(|h| h.rsplit(' ').next())
                    .and_then(|d| d.parse().ok())
                    .unwrap_or(1);
                self.lose_life(me, n);
            }
            l if l.starts_with("you lose ") => {
                // "Target player draws three cards and loses 3 life": the player who drew
                // (the slot of the draw again, `SlotKind::Same`).
                let who = if super::compile::draws_and_loses(ctx.text) {
                    match self.player_target(ctx, |_| Some(me)) {
                        Some(o) => o,
                        None => return,
                    }
                } else {
                    me
                };
                if let Some(n) = l.split_whitespace().nth(2).and_then(|d| d.parse().ok()) {
                    self.lose_life(who, n);
                }
            }
            _ => {}
        }
    }
}

/// The number a phrase starts with ("five cards" -> 5, "card" -> 1).
fn word_number(phrase: &str) -> Option<usize> {
    let w = phrase.split_whitespace().next()?;
    Some(match w {
        "card" | "a" | "one" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        "eight" => 8,
        "nine" => 9,
        "ten" => 10,
        d => d.parse().ok()?,
    })
}

/// "... if this is the first time this ability has resolved this turn. If it's the second
/// time, ...": which time (1, 2, 3) effect `k`'s sentence is for, if it names one.
fn ordinal_of_effect(text: &str, k: usize) -> Option<u8> {
    let mut start = 0;
    loop {
        let next = text[start..]
            .find(". ")
            .map(|i| start + i + 1)
            .unwrap_or(text.len());
        if k < crate::abilities::effects_count(&text[..next]) || next >= text.len() {
            let sentence = &text[start..next];
            return [("first time", 1), ("second time", 2), ("third time", 3)]
                .iter()
                .find(|(w, _)| sentence.contains(w))
                .map(|&(_, n)| n);
        }
        start = next + 1;
    }
}

/// An impulse draw ("exile the top two cards of your library. Choose one of them. Until the
/// end of your next turn, you may play that card").
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Impulse {
    /// How many cards (0: X).
    pub n: usize,
    pub choose_one: bool,
    /// "Until the end of your next turn".
    pub next_turn: bool,
    /// "For as long as they remain exiled".
    pub lasting: bool,
    /// A card from your graveyard (Thor), not the library.
    pub from_graveyard: bool,
    /// The top of an opponent's library (Inside Information).
    pub opponent: bool,
    pub pay_life: bool,
}

/// Reads an impulse draw (None for other "look at the top" texts).
pub fn impulse_of(text: &str) -> Option<Impulse> {
    let text = Txt(text);
    let plays = text.contains("you may play")
        || text.contains("you may cast that card")
        || text.contains("you may cast it this turn");
    if !plays || !text.contains("exile") || text.contains("without paying") {
        return None;
    }
    let from_graveyard = text.contains("card from your graveyard");
    let n = if from_graveyard {
        1
    } else {
        let w = text
            .split("exile the top ")
            .nth(1)
            .or_else(|| text.split("look at the top ").nth(1))?
            .split_whitespace()
            .next()?;
        match w {
            "card" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "x" => 0,
            d => d.parse().ok()?,
        }
    };
    Some(Impulse {
        n,
        choose_one: text.contains("choose one"),
        next_turn: text.contains("end of your next turn"),
        lasting: text.contains("for as long as"),
        from_graveyard,
        opponent: text.contains("opponent's library"),
        pay_life: text.contains("pay life equal to its mana value"),
    })
}

/// Free spells from the top of libraries: whose, how many cards, how many spells.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FreeTop {
    /// 0: yours, 1: a target opponent's, 2: each player's.
    pub whose: u8,
    pub n: usize,
    pub spells: usize,
    /// "With mana value less than or equal to the greatest power among attacking creatures
    /// you control".
    pub attacking_power: bool,
    /// The rest go to the bottom of the library (otherwise they stay exiled).
    pub rest_bottom: bool,
}

pub fn free_from_top_of(text: &str) -> Option<FreeTop> {
    let text = Txt(text);
    if !text.contains("without paying")
        || !(text.contains("from among them")
            || text.contains("from among those cards")
            || text.contains("from among the exiled cards"))
    {
        return None;
    }
    let w = text.split("the top ").nth(1)?.split_whitespace().next()?;
    let n = match w {
        "card" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        "five" => 5,
        "six" => 6,
        "seven" => 7,
        d => d.parse().ok()?,
    };
    Some(FreeTop {
        whose: if text.contains("each player's library") {
            2
        } else if text.contains("target opponent exiles the top")
            || text.contains("target opponent's library")
        {
            1
        } else {
            0
        },
        n,
        spells: if text.contains("any number of spells") {
            usize::MAX
        } else if text.contains("up to two spells") {
            2
        } else if text.contains("up to three") {
            3
        } else {
            1
        },
        attacking_power: text.contains("greatest power among attacking creatures"),
        rest_bottom: text.contains("rest on the bottom"),
    })
}

/// "Has base power and toughness 4/5", "base power and toughness become 6/6".
/// The card types and creature types a "becomes" names: "becomes a 0/0 Elemental creature",
/// "becomes an artifact creature with base power ...", "becomes a Dinosaur Hero with base
/// power ..." (CR 205.1a-b).
fn becomes_types(text: &str) -> (u16, Vec<String>) {
    let Some(rest) = text.split(" become").nth(1) else {
        return (0, Vec::new());
    };
    let rest = rest.trim_start_matches('s').trim_start();
    let rest = rest
        .strip_prefix("an ")
        .or_else(|| rest.strip_prefix("a "))
        .unwrap_or("");
    let mut types = 0u16;
    let mut subs = Vec::new();
    for raw in rest.split_whitespace() {
        let w = raw.trim_end_matches([',', '.']);
        if matches!(w, "with" | "until" | "and" | "in" | "that" | "named") {
            break;
        }
        match w {
            "artifact" => types |= T_ARTIFACT,
            "creature" => types |= T_CREATURE,
            "enchantment" => types |= T_ENCHANTMENT,
            "legendary" | "white" | "blue" | "black" | "red" | "green" | "colorless" => {}
            w if w.contains('/') => {}
            w => subs.push(w.to_string()),
        }
        if raw.ends_with([',', '.']) {
            break;
        }
    }
    (types, subs)
}

pub(super) fn base_pt_of(text: &str) -> Option<(i16, i16)> {
    let rest = text.split("base power and toughness ").nth(1)?;
    let rest = rest
        .trim_start_matches("become ")
        .trim_start_matches("becomes ");
    let pt = rest.split([' ', '.', ',']).next()?;
    let (p, t) = pt.split_once('/')?;
    Some((p.parse().ok()?, t.parse().ok()?))
}

impl<'a> Game<'a> {
    /// The creature, or creature card in a graveyard (`card_subject`), that permanent `s`
    /// (Taskmaster) becomes a copy of: the biggest other body, if bigger than his own; the
    /// player at the table picks any, or none.
    fn creature_or_card(&self, ctx: &Ctx, s: usize) -> Option<u32> {
        let me = ctx.ctrl;
        let any = &*super::compile::ANY_CREATURE;
        let size = |i: usize| self.perms[i].base_p + self.perms[i].base_t;
        let on: Vec<usize> = (0..self.perms.len())
            .filter(|&i| i != s && self.perms[i].is_creature() && self.legal_now(ctx, any, self.perms[i].id))
            .collect();
        // (The bot pays no ward for a copy that lasts one turn cycle: measured, never paying
        // beats weighing the price, +0.14 ± 0.03 with Taskmaster in Thanos 75.)
        let warded = |x: &Perm| {
            x.ward > 0 || x.card.is_some_and(|r| self.card(r).ward_cost != Default::default())
        };
        let mut best = size(s);
        let mut bot: Option<usize> = None;
        for (k, &i) in on.iter().enumerate() {
            let x = &self.perms[i];
            if size(i) >= best && (bot.is_some() || size(i) > best) && (x.ctrl as usize == me || !warded(x)) {
                (best, bot) = (size(i), Some(k));
            }
        }
        let mut cards: Vec<CardRef> = Vec::new();
        for (o, pl) in self.players.iter().enumerate() {
            for &c in &pl.graveyard {
                let card = &pl.cards[c as usize];
                if card.is(T_CREATURE) {
                    if card.power + card.toughness > best {
                        (best, bot) = (card.power + card.toughness, Some(on.len() + cards.len()));
                    }
                    cards.push((o as u8, c));
                }
            }
        }
        let choice = if self.is_human(me) {
            self.h_choose_of(
                me,
                "Become a copy of which creature until your next turn? (or none)",
                || {
                    on.iter()
                        .map(|&i| (self.perm_desc(&self.perms[i]), Some(self.perms[i].id)))
                        .chain(cards.iter().map(|&r| {
                            let c = self.card(r);
                            (format!("{} {}/{} (in a graveyard)", c.name, c.power, c.toughness), None)
                        }))
                        .collect()
                },
                bot,
                true,
            )
        } else {
            bot
        };
        choice.map(|k| match on.get(k) {
            Some(&i) => self.perms[i].id,
            None => {
                let (o, c) = cards[k - on.len()];
                card_subject(o as usize, c, self.players[o as usize].grave_stamp(c))
            }
        })
    }

    /// Uldaros Theorix: up to one graveyard card of each card type, targeted as the trigger
    /// goes on the stack; as it resolves those still there are exiled, and copies of them
    /// with total mana value up to the limit are cast free (permanents as tokens).
    fn cast_graveyard_copies(&mut self, ctx: &Ctx) {
        let me = ctx.ctrl;
        let total = ctx
            .text
            .split("total mana value ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .and_then(|d| d.parse::<u32>().ok())
            .unwrap_or(6);
        let targets: Vec<u32> = if !self.ext.announcing && self.ext.stored_targets.is_some() {
            self.take_stored_slot().unwrap_or_default()
        } else {
            let picks = self.one_card_of_each_type(me, total);
            picks.iter().map(|&c| card_subject(me, c, self.players[me].grave_stamp(c))).collect()
        };
        if self.ext.announcing {
            for id in targets {
                self.grave_target(ctx, |g| g.card_target_now(id));
            }
            return;
        }
        let mut cards: Vec<u16> = Vec::new();
        for id in targets {
            let Some((o, k)) = self.card_target_now(id) else {
                self.note(|| "    (its target is gone or no longer legal)".into());
                continue;
            };
            let c = self.players[o].graveyard.remove(k);
            self.players[o].exile.push(c);
            cards.push(c);
        }
        let left_graveyard = !cards.is_empty();
        // (A copy without a legal target for what it must target can't be cast, CR 601.2c.)
        cards.retain(|&c| self.free_cast_legal(me, (me as u8, c)));
        if cards.is_empty() {
            if left_graveyard {
                self.emit(Ev::LeavesGraveyard, me, None);
            }
            return;
        }
        // The copies cast: as many as fit the total, in order; the player at the table says
        // which (the bot's if theirs come to too much).
        let mv = |c: u16| self.players[me].cards[c as usize].mv as u32;
        let mut left = total;
        let mut cast: Vec<usize> = Vec::new();
        for (j, &c) in cards.iter().enumerate() {
            if mv(c) <= left && self.free_cast_useful(me, (me as u8, c)) {
                left -= mv(c);
                cast.push(j);
            }
        }
        if self.is_human(me) {
            let chosen = self.h_choose_n(
                me,
                &format!("Cast which of the copies? (total mana value {total} or less)"),
                cards.iter().map(|&c| self.players[me].cards[c as usize].name.clone()).collect(),
                &cast,
                0,
                cards.len(),
            );
            if chosen.iter().map(|&j| mv(cards[j])).sum::<u32>() <= total {
                cast = chosen;
            }
        }
        for j in cast {
            // "You may cast ... from among the copies": each a cast spell (CR 707.12).
            self.cast_foreign(me, (me as u8, cards[j]), true);
        }
        self.emit(Ev::LeavesGraveyard, me, None);
    }

    /// Up to one nonland card of each card type from player `me`'s graveyard: the bot's best
    /// with total mana value up to `total` (what it can cast), or any the player at the table
    /// names.
    fn one_card_of_each_type(&self, me: usize, total: u32) -> Vec<u16> {
        let main = T_CREATURE | T_ARTIFACT | T_ENCHANTMENT | T_PLANESWALKER | T_INSTANT | T_SORCERY;
        let pl = &self.players[me];
        let could: Vec<u16> = pl
            .graveyard
            .iter()
            .copied()
            .filter(|&c| !pl.cards[c as usize].is(T_LAND))
            .collect();
        // (The bot takes only cards whose copy it can cast.)
        let mut order: Vec<u16> =
            could.iter().copied().filter(|&c| self.free_cast_useful(me, (me as u8, c))).collect();
        order.sort_by(|&a, &b| {
            let v = |c: u16| pl.cards[c as usize].value;
            v(b).total_cmp(&v(a))
        });
        let mut types_used = 0u16;
        let mut mv = 0u32;
        let mut picks: Vec<u16> = Vec::new();
        for c in order {
            let card = &pl.cards[c as usize];
            // One target for each card type: an artifact creature takes one free slot (the
            // artifact or the creature one), not both.
            let free = card.types & main & !types_used;
            if free == 0 || mv + card.mv as u32 > total {
                continue;
            }
            types_used |= free & free.wrapping_neg();
            mv += card.mv as u32;
            picks.push(c);
        }
        if !self.is_human(me) {
            return picks;
        }
        let bot: Vec<usize> = (0..could.len()).filter(|&j| picks.contains(&could[j])).collect();
        let chosen = self.h_choose_n(
            me,
            &format!("Copy which cards? (up to one of each card type; you may cast copies with total mana value {total} or less)"),
            could.iter().map(|&c| pl.cards[c as usize].name.clone()).collect(),
            &bot,
            0,
            could.len(),
        );
        // (Cards with fewer card types take their slots first, so a legal choice fits; the
        // bot's cards if the choice isn't legal.)
        let mut by_types: Vec<u16> = chosen.iter().map(|&j| could[j]).collect();
        by_types.sort_by_key(|&c| (pl.cards[c as usize].types & main).count_ones());
        let mut types = 0u16;
        for &c in &by_types {
            let free = pl.cards[c as usize].types & main & !types;
            if free == 0 {
                return picks;
            }
            types |= free & free.wrapping_neg();
        }
        chosen.iter().map(|&j| could[j]).collect()
    }

    /// Casts the best spells from the top of the libraries `spec` names, free; the rest
    /// stay exiled or go to the bottom.
    fn free_from_top(&mut self, ctx: &Ctx, spec: FreeTop) {
        let me = ctx.ctrl;
        let from: Vec<usize> = match spec.whose {
            0 => vec![me],
            1 => self
                .player_target(ctx, |g| g.h_choose_opponent(me, 0, true))
                .into_iter()
                .collect(),
            _ => (0..self.players.len())
                .filter(|&o| self.players[o].alive)
                .collect(),
        };
        if self.ext.announcing {
            return;
        }
        let limit = if spec.attacking_power {
            self.perms
                .iter()
                .filter(|x| x.ctrl as usize == me && x.attacking)
                .map(|x| x.p.max(0) as u8)
                .max()
                .unwrap_or(0)
        } else {
            u8::MAX
        };
        let mut seen: Vec<CardRef> = Vec::new();
        for o in from {
            for _ in 0..spec.n {
                if let Some(c) = self.players[o].library.pop() {
                    self.players[o].exile.push(c);
                    seen.push((o as u8, c));
                }
            }
        }
        let mut picks: Vec<CardRef> = seen
            .iter()
            .copied()
            .filter(|&r| {
                let c = self.card(r);
                !c.is(T_LAND) && c.mv <= limit
            })
            // (One without a legal target can't be cast, CR 601.2c.)
            .filter(|&r| self.free_cast_legal(me, r))
            .collect();
        picks.sort_by(|&a, &b| self.card(b).value.partial_cmp(&self.card(a).value).unwrap());
        let could = picks.clone();
        picks.retain(|&r| self.free_cast_useful(me, r));
        picks.truncate(spec.spells);
        // (The player at the table says which of them they cast, if any.)
        if self.is_human(me) && !could.is_empty() {
            let bot: Vec<usize> = (0..could.len()).filter(|&j| picks.contains(&could[j])).collect();
            picks = self
                .h_choose_n(
                    me,
                    &match spec.spells {
                        1 => "Cast which of these without paying? (one, or none)".to_string(),
                        n if n < could.len() => {
                            format!("Cast which of these without paying? (up to {n}, or none)")
                        }
                        _ => "Cast which of these without paying? (any of them, or none)".to_string(),
                    },
                    could.iter().map(|&r| self.card(r).name.clone()).collect(),
                    &bot,
                    0,
                    spec.spells,
                )
                .into_iter()
                .map(|k| could[k])
                .collect();
        }
        for r in &picks {
            self.players[me].playable.push(Playable {
                card: *r,
                until: (self.round, self.active as u8),
                own_turn: false,
                pay_life: false,
                needs_type: None,
                free: false,
                needs_src: None,
            });
            let k = self.players[me].playable.len() - 1;
            self.cast(
                me,
                super::Src::Exile(k),
                super::CastOpts {
                    free: true,
                    ..Default::default()
                },
            );
            self.players[me].playable.retain(|x| x.card != *r);
        }
        if spec.rest_bottom {
            for r in seen.into_iter().filter(|r| !picks.contains(r)) {
                let pl = &mut self.players[r.0 as usize];
                if let Some(e) = pl.exile.iter().rposition(|&c| c == r.1) {
                    pl.exile.remove(e);
                    pl.library.insert(0, r.1);
                }
            }
        }
    }

    /// When a card made playable now stops being playable: the end of this turn, of
    /// `p`'s next turn, or never.
    pub fn play_until(&self, p: usize, next_turn: bool, lasting: bool) -> (u32, u8) {
        if lasting {
            (u32::MAX, p as u8)
        } else if !next_turn {
            (self.round, self.active as u8)
        } else if self.active == p || p < self.active {
            (self.round + 1, p as u8)
        } else {
            (self.round, p as u8)
        }
    }

    /// Exiles the impulse draw's cards and makes them playable (the best one, if only one
    /// of them may be played).
    fn impulse(&mut self, ctx: &Ctx, imp: Impulse) {
        let me = ctx.ctrl;
        let until = self.play_until(me, imp.next_turn, imp.lasting);
        if imp.from_graveyard {
            // "Exile target Equipment, instant, or sorcery card from your graveyard" (Thor),
            // "exile that card from your graveyard" (Moonstone: the card just discarded).
            let d = self.dyn_values(&ctx.card_restr, Some(ctx), me, ctx.src);
            let that = ctx.text.contains("exile that card");
            // (Thor's card is a target: chosen as the ability goes on the stack and still
            // there as it resolves, CR 608.2b; `Game::grave_target`.)
            let choose = |g: &Self| {
                let pl = &g.players[me];
                let ok = |k: usize| {
                    (!that || k + 1 == pl.graveyard.len())
                        && Game::card_ok(&ctx.card_restr, &pl.cards[pl.graveyard[k] as usize], &d)
                };
                // `ai::exp::SPOKEN_FOR`: not a card another ability of ours on the stack
                // already targets (several Thors entering at once), while another is left.
                let spoken = |k: usize| {
                    let id = card_subject(me, pl.graveyard[k], pl.grave_stamp(pl.graveyard[k]));
                    g.ext.announcing
                        && ai::exp_on(g, me, ai::exp::SPOKEN_FOR)
                        && g.ext.ability_targets.iter().any(|(sid, a)| {
                            g.stack.iter().any(|x| x.id == *sid && x.ctrl as usize == me)
                                && a.slots.iter().any(|s| s.contains(&id))
                        })
                };
                let open = (0..pl.graveyard.len()).any(|k| ok(k) && !spoken(k));
                let best = (0..pl.graveyard.len())
                    .filter(|&k| ok(k) && !(open && spoken(k)))
                    .max_by(|&a, &b| {
                        let v = |k: usize| pl.cards[pl.graveyard[k] as usize].value;
                        v(a).partial_cmp(&v(b)).unwrap()
                    });
                if g.is_human(me) {
                    let cands: Vec<usize> = (0..pl.graveyard.len()).filter(|&k| ok(k)).collect();
                    g.h_card(
                        me,
                        me,
                        Pile::Graveyard,
                        &cands,
                        "Exile which card from your graveyard to play it?",
                        best,
                        false,
                    )
                } else {
                    best
                }
            };
            let best = if that {
                choose(self)
            } else {
                self.grave_target(ctx, |g| choose(g).map(|k| (me, k)))
                    .filter(|&(o, _)| o == me)
                    .map(|(_, k)| k)
            };
            if self.ext.announcing {
                return;
            }
            if let Some(k) = best {
                let c = self.players[me].graveyard.remove(k);
                self.players[me].exile.push(c);
                self.players[me].playable.push(Playable {
                    card: (me as u8, c),
                    until,
                    own_turn: false,
                    pay_life: false,
                    needs_type: None,
                    free: false,
                    needs_src: None,
                });
                self.emit(Ev::LeavesGraveyard, me, None);
            }
            return;
        }
        let from = if imp.opponent {
            // (Inside Information's is chosen as it is cast.)
            match self.player_target(ctx, |g| g.h_choose_opponent(me, 0, true)) {
                Some(o) if !self.ext.announcing => o,
                _ => return,
            }
        } else {
            me
        };
        let n = if imp.n == 0 {
            // X paid for it, or "where X is ~'s power".
            match ctx.x.or(self.cur_x) {
                Some(x) if !ctx.text.contains("where x is") => x.max(0) as usize,
                _ => self.x_value(ctx, &Amount { n: 3, x: true }).max(0) as usize,
            }
        } else {
            imp.n
        };
        let mut cards = Vec::new();
        for _ in 0..n {
            match self.players[from].library.pop() {
                Some(c) => {
                    self.players[from].exile.push(c);
                    cards.push(c);
                }
                None => break,
            }
        }
        if imp.choose_one && cards.len() > 1 {
            let pl = &self.players[from];
            let best = cards.iter().copied().max_by(|&a, &b| {
                let v = |c: u16| pl.cards[c as usize].value;
                v(a).partial_cmp(&v(b)).unwrap()
            });
            // (The player at the table chooses the one they may play.)
            let best = self
                .h_choose(
                    me,
                    "Choose one of the exiled cards: you may play it",
                    || {
                        cards
                            .iter()
                            .map(|&c| pl.cards[c as usize].name.clone())
                            .collect()
                    },
                    best.and_then(|c| cards.iter().rposition(|&q| q == c)),
                    false,
                )
                .and_then(|k| cards.get(k).copied());
            cards = best.into_iter().collect();
        }
        if let Some(&c) = cards.first() {
            self.focus_card = Some((from as u8, c));
        }
        // "... you may play them if you control a Wizard" (Flameshape).
        let needs_type: Option<u8> = ctx
            .text
            .split("you may play them if you control a ")
            .nth(1)
            .and_then(|r| r.split(['.', ',', ' ']).next())
            .map(|w| {
                CHANGELING_TYPES
                    .iter()
                    .position(|t| *t == w)
                    .map_or(255, |k| k as u8)
            });
        for c in cards {
            self.players[me].playable.push(Playable {
                card: (from as u8, c),
                until,
                own_turn: false,
                pay_life: imp.pay_life,
                needs_type,
                free: false,
                needs_src: None,
            });
        }
    }

    /// A transforming double-faced permanent turns into its back face (CR 712): its
    /// characteristics are the back's; counters, damage and attachments stay.
    pub fn transform(&mut self, i: usize) {
        let x = &self.perms[i];
        let back = x
            .card
            .and_then(|r| self.card(r).back.as_ref())
            .filter(|b| b.kind == BackKind::Transform && !x.transformed);
        let Some(b) = back else { return };
        let mut colors = 0;
        for (k, &n) in b.cost.pips.iter().enumerate() {
            if n > 0 {
                colors |= 1 << k;
            }
        }
        let ctrl = x.ctrl;
        let x = &mut self.perms[i];
        x.transformed = true;
        x.base_p = b.power;
        x.base_t = b.toughness;
        x.kw = b.kw;
        x.types = b.types | (x.types & T_TOKEN);
        x.subtypes = b.subtypes.clone();
        if colors != 0 {
            x.colors = colors;
        }
        self.note(|| format!("P{} transforms it into {}", ctrl, b.name));
        self.recalc();
    }

    /// "Target creature has base power and toughness 1/1 until end of turn", "~'s base power
    /// and toughness become 4/2 until end of turn", "its base power and toughness become equal
    /// to Galion's power and toughness".
    /// Pays a mode's own cost ("remove a counter from a creature you control. If you do,
    /// draw a card"): false if it can't be paid, so the mode does nothing.
    pub fn pay_mode_cost(&mut self, me: usize, mode_text: &str) -> bool {
        if !mode_text.contains("remove a counter from a creature you control. if you do") {
            return true;
        }
        let Some((i, _)) = ai::counter_to_remove(self, me) else {
            return false;
        };
        // (The player at the table says which creature, or none.)
        let i = if self.is_human(me) {
            let cands: Vec<usize> = (0..self.perms.len())
                .filter(|&i| {
                    let x = &self.perms[i];
                    x.ctrl as usize == me
                        && x.is_creature()
                        && (x.counters != 0 || x.stun > 0 || x.other_counters > 0)
                })
                .collect();
            match self.h_pick(
                me,
                &cands,
                "Remove a counter from which creature? (or none)",
                Some(i),
                true,
            ) {
                Some(i) => i,
                None => return false,
            }
        } else {
            i
        };
        let x = &mut self.perms[i];
        if x.counters < 0 {
            x.counters += 1;
        } else if x.stun > 0 {
            x.stun -= 1;
        } else if x.other_counters > 0 {
            x.other_counters -= 1;
        } else {
            x.counters -= 1;
        }
        self.recalc();
        true
    }

    fn set_base_pt(&mut self, ctx: &Ctx) {
        let text = Txt(ctx.text);
        let pt = match base_pt_of(&text) {
            Some(pt) => pt,
            None => match self.src_perm(ctx) {
                Some(s) => (s.p, s.t),
                None => return,
            },
        };
        // "Target artifact or creature becomes an artifact creature with base power and
        // toughness 4/4 and gains flying" (I Am Iron Man): the keywords it gains with it.
        let gains = if text.contains("becomes an artifact creature with base") {
            text.split(" and gains ")
                .nth(1)
                .map(|r| {
                    let words: Vec<String> = r
                        .split(['.', ','])
                        .next()
                        .unwrap_or("")
                        .split(" and ")
                        .map(|w| w.trim().to_string())
                        .collect();
                    keyword_bits(&words)
                })
                .unwrap_or(0)
        } else {
            0
        };
        let ids: Vec<u32> =
            if super::compile::makes_an_artifact_creature(&text) {
                // One target, anyone's, announced as the spell is cast (S3a).
                let t = &*super::compile::ARTIFACT_OR_CREATURE;
                let picked = self.perm_target(ctx, t, |g| {
                    let grows = |i: usize| {
                        let x = &g.perms[i];
                        let (bp, bt) = x.temp_base.unwrap_or((x.base_p, x.base_t));
                        let new_kw = (gains & !(x.eff_kw | x.temp_kw)).count_ones() as i16;
                        (pt.0 + pt.1) - (bp + bt) + 2 * new_kw
                    };
                    let all: Vec<usize> = (0..g.perms.len())
                        .filter(|&i| g.legal_now(ctx, t, g.perms[i].id))
                        .collect();
                    let mine = |i: &usize| g.perms[*i].ctrl as usize == ctx.ctrl;
                    // The bot's: the one of ours that grows the most. With none, the spell
                    // still needs a target: the opposing one it shrinks the most, or any.
                    let best = all
                        .iter()
                        .copied()
                        .filter(|i| mine(i) && grows(*i) > 0)
                        .max_by_key(|&i| grows(i))
                        .or_else(|| {
                            all.iter()
                                .copied()
                                .filter(|i| !mine(i) && g.perms[*i].is_creature())
                                .min_by_key(|&i| grows(i))
                        })
                        .or_else(|| all.first().copied());
                    // (The player at the table picks among every legal target.)
                    g.h_pick(
                        ctx.ctrl,
                        &all,
                        &format!("Which creature becomes {}/{}?", pt.0, pt.1),
                        best,
                        false,
                    )
                });
                if self.ext.announcing {
                    return;
                }
                let id = picked.map(|i| self.perms[i].id);
                self.last_targets = id.into_iter().collect();
                self.targeted = true;
                id.into_iter().collect()
            } else if text.contains("target creature") {
                // Small (1/1, 0/0) is for an opponent's creature; big for ours, the one it
                // grows the most (and the keywords it gains count).
                let harmful = pt.0 + pt.1 <= 2;
                let t = Target {
                    kind: Kind::Creature,
                    whose: if harmful { Whose::Theirs } else { Whose::Yours },
                    mass: false,
                    other: text.contains("other target creature"),
                    restricted: false,
                    restr: Default::default(),
                    count: 1,
                };
                if !self.ext.announcing && self.ext.stored_targets.is_some() {
                    // The one announced, if still a legal target (CR 608.2b): anyone's, if the
                    // text doesn't say whose (Bolt Bend, or a new controller).
                    let whose = if text.contains("target creature you control") {
                        Whose::Yours
                    } else if text.contains("opponent controls") || text.contains("don't control") {
                        Whose::Theirs
                    } else {
                        Whose::Any
                    };
                    let i = self.perm_target(ctx, &Target { whose, ..t }, |_| None);
                    let id = i.map(|i| self.perms[i].id);
                    self.last_targets = id.into_iter().collect();
                    self.targeted = true;
                    id.into_iter().collect()
                } else if harmful {
                    let ids = self.choose(ctx, &t, true);
                    if self.ext.announcing {
                        self.ext.announce_out = ids;
                        return;
                    }
                    ids
                } else {
                    let grows = |x: &Perm| {
                        let (bp, bt) = x.temp_base.unwrap_or((x.base_p, x.base_t));
                        let new_kw = (gains & !(x.eff_kw | x.temp_kw)).count_ones() as i16;
                        (pt.0 + pt.1) - (bp + bt) + 2 * new_kw
                    };
                    let all = self.candidates(ctx, &t, false);
                    let best = all
                        .iter()
                        .copied()
                        .filter(|&i| grows(&self.perms[i]) > 0)
                        .max_by_key(|&i| grows(&self.perms[i]));
                    // (The player at the table picks among every legal target.)
                    let best = self
                        .h_pick(
                            ctx.ctrl,
                            &all,
                            &format!("Which creature becomes {}/{}?", pt.0, pt.1),
                            best,
                            false,
                        )
                        .map(|i| self.perms[i].id);
                    if self.ext.announcing {
                        let i = best.and_then(|id| self.idx(id));
                        self.perm_target(ctx, &t, |_| i);
                        return;
                    }
                    self.last_targets = best.into_iter().collect();
                    self.targeted = true;
                    best.into_iter().collect()
                }
            } else {
                self.src_idx(ctx)
                    .map(|i| self.perms[i].id)
                    .into_iter()
                    .collect()
            };
        for id in ids {
            let Some(i) = self.idx(id) else { continue };
            let ts = self.stamp();
            let x = &mut self.perms[i];
            if text.contains("until end of turn") || ctx.until_eot {
                x.temp_base = Some(pt);
                x.temp_base_ts = ts;
                x.grant_eot(gains, ts);
                // "Becomes a Dinosaur Hero" (Reptil), "an artifact creature" (I Am Iron Man).
                let (types, subs) = becomes_types(&text);
                // "He'll no longer be Human" (release notes): the creature types it becomes
                // replace the ones it had (CR 205.1a), unless they are added.
                if !subs.is_empty() && !text.contains("in addition to its other") {
                    x.lose_types_eot(&subs);
                }
                x.add_types_eot(types, &subs);
            } else {
                x.base_p = pt.0;
                x.base_t = pt.1;
                x.kw |= gains;
            }
        }
        self.recalc();
    }
}

/// Does the text use an X ("draw X cards", "up to X target")?
fn has_x(t: &str) -> bool {
    t.split(|c: char| !c.is_alphanumeric()).any(|w| w == "x")
}

/// "Among artifacts you control": the permanent has the named card type (any if none).
fn type_ok(x: &Perm, phrase: &str) -> bool {
    let mut any = false;
    for (word, bit) in [
        ("creature", T_CREATURE),
        ("artifact", T_ARTIFACT),
        ("enchantment", T_ENCHANTMENT),
        ("permanent", 0xFFFF),
    ] {
        if phrase.contains(word) {
            any = true;
            if x.is(bit) {
                return true;
            }
        }
    }
    !any
}

/// The colours named among `words` ("white", "black and green"), as a WUBRG mask.
pub(super) fn colors_in(words: &str) -> u8 {
    ["white", "blue", "black", "red", "green"]
        .iter()
        .enumerate()
        .filter(|(_, c)| words.split([' ', ',']).any(|w| w == **c))
        .fold(0, |m, (k, _)| m | 1 << k)
}

/// The colours of the creature token(s) `text` creates (CR 111.3): "create a 1/1 black and
/// green Insect creature token".
fn token_colors(text: &str) -> u8 {
    text.split("create")
        .skip(1)
        .find_map(|made| made.split_once(" creature token"))
        .map_or(0, |(made, _)| colors_in(made))
}

/// "Draw two cards, then discard a card" -> (2, 1); X draws are -1.
fn draw_then_discard(text: &str) -> Option<(i32, i32)> {
    let text = Txt(text);
    let word = |w: &str| -> Option<i32> {
        Some(match w {
            "a" | "one" => 1,
            "two" => 2,
            "three" => 3,
            "four" => 4,
            "five" => 5,
            "x" => -1,
            d => d.parse().ok()?,
        })
    };
    let i = text.find("draw")?;
    let rest = &text[i..];
    let (j, key) = ["then discard", "if you do, discard"]
        .iter()
        .find_map(|k| rest.find(k).map(|j| (j, k.len())))?;
    let (draw_part, disc_part) = (&rest[..j], &rest[j + key..]);
    if draw_part.contains('.') && !draw_part.trim_end().ends_with('.') {
        return None;
    }
    let mut words = draw_part.split_whitespace();
    words.next(); // "draw" / "draws"
    let d = if draw_part.contains("cards equal to") || draw_part.contains("where x is") {
        -1
    } else {
        word(words.next()?)?
    };
    let k = word(disc_part.split_whitespace().next()?.trim_start_matches('s'))?;
    (d != 1 || k != 1 || draw_part.contains("cards equal to")).then_some((d, k))
}

fn token_subtypes(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(i) = text.find("creature token") {
        let before: Vec<&str> = text[..i].split_whitespace().collect();
        for w in before.iter().rev().take(5) {
            let w = w.trim_matches(|c: char| !c.is_alphabetic());
            // "Robot Villain artifact creature token", "Forest Tentacle land creature token":
            // the types come before "artifact" or "land".
            if w == "artifact" || w == "land" {
                continue;
            }
            if [
                "white",
                "blue",
                "black",
                "red",
                "green",
                "colorless",
                "artifact",
                "legendary",
                "a",
                "an",
                "two",
                "three",
                "x",
            ]
            .contains(&w)
                || w.contains('/')
                || w.is_empty()
            {
                break;
            }
            out.push(w.to_string());
        }
    }
    out
}

/// "Return up to one other target permanent you control to its owner's hand" (Mirkwood
/// Nurturer, Mischievous Pup), "{T}: Return another target permanent you control ..."
/// (Rescue Girl): the bot picks a cheap permanent or nothing, never its best
/// (`GameExtra::own_pick` 2), as it resolves or as it is announced.
fn bounce_picks_cheap(text: &str, t: &Target) -> bool {
    t.whose == Whose::Yours
        && !t.mass
        && (text.contains("return up to one")
            || text.contains("return another target permanent you control"))
        && text.contains("you control to its owner's hand")
}
