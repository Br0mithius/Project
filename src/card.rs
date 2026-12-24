//! Card data model plus the rules-text heuristics used for analysis.

use serde::{Deserialize, Serialize};
use std::fmt;

/// WUBRG order, the canonical Magic colour order.
pub const COLORS: [char; 5] = ['W', 'U', 'B', 'R', 'G'];
pub const BASIC_FOR_COLOR: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Card {
    pub name: String,
    #[serde(default)]
    pub mana_cost: String,
    #[serde(default)]
    pub cmc: f32,
    #[serde(default)]
    pub type_line: String,
    #[serde(default)]
    pub oracle_text: String,
    #[serde(default)]
    pub power: Option<String>,
    #[serde(default)]
    pub toughness: Option<String>,
    /// A planeswalker's starting loyalty (CR 209).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<String>,
    #[serde(default)]
    pub rarity: String,
    #[serde(default)]
    pub color_identity: Vec<String>,
    #[serde(default)]
    pub set: String,
    #[serde(default)]
    pub collector_number: Option<String>,
    /// "verified", "partial" or "not_found" - how sure we are about the text.
    #[serde(default)]
    pub confidence: String,
    #[serde(default)]
    pub note: String,
    /// Scryfall Tagger tags (see `tags`), attached after loading.
    #[serde(skip)]
    pub tags: Vec<String>,
    #[serde(skip)]
    pub roles_cache: std::sync::OnceLock<Vec<Role>>,
    #[serde(skip)]
    pub text_cache: std::sync::OnceLock<String>,
    #[serde(skip)]
    pub parsed_cache: std::sync::OnceLock<crate::abilities::Parsed>,
}

/// A set of colours stored as a bitmask in WUBRG order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct ColorSet(pub u8);

impl ColorSet {
    pub fn from_char(c: char) -> ColorSet {
        match COLORS.iter().position(|&x| x == c.to_ascii_uppercase()) {
            Some(i) => ColorSet(1 << i),
            None => ColorSet(0),
        }
    }

    /// Parses things like "RG", "wu", "red", "colorless".
    pub fn parse(s: &str) -> Option<ColorSet> {
        let s = s.trim().to_lowercase();
        let named = [
            ("white", 'W'),
            ("blue", 'U'),
            ("black", 'B'),
            ("red", 'R'),
            ("green", 'G'),
        ];
        if let Some((_, c)) = named.iter().find(|(n, _)| *n == s) {
            return Some(ColorSet::from_char(*c));
        }
        if s == "c" || s == "colorless" {
            return Some(ColorSet(0));
        }
        let mut set = ColorSet(0);
        for ch in s.chars() {
            let one = ColorSet::from_char(ch);
            if one.0 == 0 {
                return None;
            }
            set = set.union(one);
        }
        Some(set)
    }

    pub fn union(self, other: ColorSet) -> ColorSet {
        ColorSet(self.0 | other.0)
    }

    pub fn contains(self, i: usize) -> bool {
        self.0 & (1 << i) != 0
    }

    pub fn is_subset_of(self, other: ColorSet) -> bool {
        self.0 & !other.0 == 0
    }

    pub fn count(self) -> u32 {
        self.0.count_ones()
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn indices(self) -> impl Iterator<Item = usize> {
        (0..5).filter(move |&i| self.contains(i))
    }
}

impl fmt::Display for ColorSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return write!(f, "C");
        }
        for i in self.indices() {
            write!(f, "{}", COLORS[i])?;
        }
        Ok(())
    }
}

/// What a card does in a deck, guessed from its rules text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Removal,
    Bounce,
    Counter,
    Draw,
    Ramp,
    Tokens,
    Trick,
    Evasion,
    Protection,
    Lifegain,
    Teamwork,
    Enrage,
    /// Destroys or damages several creatures at once - strong in 4-player games.
    Sweeper,
    /// Hits every opponent at once (drain, discard, damage) - worth 3x in 4-player games.
    EachOpponent,
}

impl Role {
    pub const ALL: [Role; 14] = [
        Role::Removal,
        Role::Bounce,
        Role::Counter,
        Role::Draw,
        Role::Ramp,
        Role::Tokens,
        Role::Trick,
        Role::Evasion,
        Role::Protection,
        Role::Lifegain,
        Role::Teamwork,
        Role::Enrage,
        Role::Sweeper,
        Role::EachOpponent,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Role::Removal => "removal",
            Role::Bounce => "bounce",
            Role::Counter => "counter",
            Role::Draw => "draw",
            Role::Ramp => "ramp",
            Role::Tokens => "tokens",
            Role::Trick => "trick",
            Role::Evasion => "evasion",
            Role::Protection => "protection",
            Role::Lifegain => "lifegain",
            Role::Teamwork => "teamwork",
            Role::Enrage => "enrage",
            Role::Sweeper => "sweeper",
            Role::EachOpponent => "each opponent",
        }
    }

    pub fn parse(s: &str) -> Option<Role> {
        let s = s.to_lowercase();
        Role::ALL.into_iter().find(|r| r.label() == s)
    }
}

impl Card {
    pub fn basic_land(name: &str, color: char) -> Card {
        Card {
            name: name.to_string(),
            type_line: format!("Basic Land — {}", name),
            oracle_text: format!("({{T}}: Add {{{}}}.)", color),
            rarity: "basic".into(),
            color_identity: vec![color.to_string()],
            confidence: "verified".into(),
            ..Default::default()
        }
    }

    /// Splits "{4}{R}{R}" into ["4", "R", "R"].
    pub fn cost_symbols(&self) -> Vec<String> {
        symbols_in(&self.mana_cost)
    }

    /// Coloured pips the mana cost requires, WUBRG order. Hybrid symbols ({U/B}: blue or
    /// black) aren't counted - either colour pays them (see `hybrid`).
    pub fn pips(&self) -> [u32; 5] {
        let mut out = [0; 5];
        for sym in self.cost_symbols() {
            if let Some(i) = COLORS.iter().position(|c| sym == c.to_string()) {
                out[i] += 1;
            }
        }
        out
    }

    /// Hybrid symbols in the mana cost, each as the colours that can pay it ({U/B} -> UB).
    pub fn hybrid(&self) -> Vec<ColorSet> {
        self.cost_symbols()
            .iter()
            .filter(|s| s.contains('/'))
            .map(|s| {
                s.split('/')
                    .filter(|p| p.len() == 1)
                    .filter_map(|p| p.chars().next())
                    .filter(|c| COLORS.contains(c))
                    .fold(ColorSet(0), |acc, c| acc.union(ColorSet::from_char(c)))
            })
            .filter(|c| c.count() >= 2)
            .collect()
    }

    /// Can be cast with mana of these colours: every plain pip's colour is there, and every
    /// hybrid symbol has at least one of its colours (Ghost's {2}{U/B} is castable in a black
    /// deck).
    pub fn castable_with(&self, colors: ColorSet) -> bool {
        self.cost_colors().is_subset_of(colors) && self.hybrid().iter().all(|h| h.0 & colors.0 != 0)
    }

    /// Castable with these colours, and its abilities' coloured costs ("{G}: Regenerate")
    /// can be paid too.
    pub fn playable_with(&self, colors: ColorSet) -> bool {
        if !self.castable_with(colors) {
            return false;
        }
        symbols_in(&strip_reminder(
            &self.oracle_text.split("// Back face:").next().unwrap_or(""),
        ))
        .iter()
        .filter(|s| s.len() == 1)
        .filter_map(|s| s.chars().next())
        .filter(|c| COLORS.contains(c))
        .all(|c| colors.contains(COLORS.iter().position(|x| *x == c).unwrap()))
    }

    pub fn identity(&self) -> ColorSet {
        if !self.color_identity.is_empty() {
            return self
                .color_identity
                .iter()
                .filter_map(|s| s.chars().next())
                .fold(ColorSet(0), |acc, c| acc.union(ColorSet::from_char(c)));
        }
        // Fall back to every coloured symbol in the cost and rules text.
        let mut set = ColorSet(0);
        for sym in symbols_in(&self.mana_cost)
            .into_iter()
            .chain(symbols_in(&strip_reminder(&self.oracle_text)))
        {
            for part in sym.split('/') {
                if part.len() == 1 {
                    set = set.union(ColorSet::from_char(part.chars().next().unwrap()));
                }
            }
        }
        set
    }

    /// Colours the mana cost itself needs (ignores colours that only appear in rules text).
    pub fn cost_colors(&self) -> ColorSet {
        let p = self.pips();
        ColorSet(
            (0..5)
                .filter(|&i| p[i] > 0)
                .fold(0, |acc, i| acc | (1 << i)),
        )
    }

    pub fn mana_value(&self) -> u32 {
        self.cmc.round() as u32
    }

    fn type_lower(&self) -> String {
        self.type_line.to_lowercase()
    }

    pub fn is_land(&self) -> bool {
        self.type_lower().contains("land")
    }

    pub fn is_basic(&self) -> bool {
        self.type_lower().contains("basic")
    }

    /// "A deck can have any number of cards named ~" (Sphinx's Approach, Relentless Rats):
    /// exempt from singleton and copy limits like a basic land (CR 903.5b, 100.2a).
    pub fn any_number(&self) -> bool {
        self.oracle_text
            .to_lowercase()
            .contains("a deck can have any number of cards named")
    }

    pub fn is_creature(&self) -> bool {
        self.type_lower().contains("creature")
    }

    pub fn is_legendary(&self) -> bool {
        self.type_lower().contains("legendary")
    }

    pub fn can_be_commander(&self) -> bool {
        (self.is_legendary() && self.is_creature())
            || self
                .oracle_text
                .to_lowercase()
                .contains("can be your commander")
    }

    /// Single bucket used for type breakdowns.
    pub fn main_type(&self) -> &'static str {
        let t = self.type_lower();
        for (needle, label) in [
            ("land", "Land"),
            ("creature", "Creature"),
            ("planeswalker", "Planeswalker"),
            ("instant", "Instant"),
            ("sorcery", "Sorcery"),
            ("artifact", "Artifact"),
            ("enchantment", "Enchantment"),
            ("battle", "Battle"),
        ] {
            if t.contains(needle) {
                return label;
            }
        }
        "Other"
    }

    /// Creature/artifact subtypes after the dash, e.g. ["Gamma", "Berserker", "Villain"].
    pub fn subtypes(&self) -> Vec<String> {
        self.type_line
            .split(['—', '-'])
            .nth(1)
            .map(|s| s.split_whitespace().map(|w| w.to_string()).collect())
            .unwrap_or_default()
    }

    pub fn power_toughness(&self) -> Option<String> {
        match (&self.power, &self.toughness) {
            (Some(p), Some(t)) => Some(format!("{}/{}", p, t)),
            _ => None,
        }
    }

    /// Colours of mana a land (or mana rock) can produce, from "Add {R}" style text.
    pub fn produces(&self) -> ColorSet {
        let mut text = self.oracle_text.to_lowercase();
        // What a land token it creates taps for is the token's ("create a tapped Planet land
        // token named New Planet with "{T}: Add one mana of any color."").
        while let Some(at) = text.find(" land token named ") {
            let open = text[at..].find('"').map_or(text.len(), |k| at + k);
            let close = text.get(open + 1..).and_then(|r| r.find('"')).map_or(text.len(), |k| open + k + 2);
            text.replace_range(at..close, " token");
        }
        // (Reminder text says what the Treasure it makes does: not a mana ability of its own.)
        while let Some(open) = text.match_indices('(').map(|(k, _)| k).find(|&k| {
            let inside = text[k..].split(')').next().unwrap_or("");
            inside.contains("sacrifice this token") && inside.contains("add ")
        }) {
            let close = text[open..].find(')').map_or(text.len(), |k| open + k + 1);
            text.replace_range(open..close, "");
        }
        let mut set = ColorSet(0);
        if text.contains("mana of any color")
            || text.contains("one mana of any")
            || text.contains("any combination of colors")
            || text.contains("mana of any one color")
        {
            return ColorSet(0b11111);
        }
        for (i, line) in text.split("add ").enumerate() {
            if i == 0 {
                continue;
            }
            // (What follows on the next line is another ability.)
            let chunk: String = line.chars().take(40).take_while(|&c| c != '\n').collect();
            for sym in symbols_in(&chunk) {
                if sym.len() == 1 {
                    set = set.union(ColorSet::from_char(sym.chars().next().unwrap()));
                }
            }
        }
        set
    }

    /// Colours this card can make for any spell, for deck building and the mana advice (the
    /// simulator taps lands by `produces` and enforces spending rules itself): a fetch land
    /// ("search your library for a basic land card") or a "choose a color" land counts as
    /// every colour; mana that may only be spent on some spells ("Spend this mana only to
    /// cast a Hero spell" - Avengers Tower, Castle Doom, Villainous Hideout, Secluded
    /// Courtyard) counts for none. (Persona review, 3 Dec: the builder counted those as full
    /// colour sources and left fetch lands out as colourless.)
    pub fn colour_sources(&self) -> ColorSet {
        self.colour_sources_for(None)
    }

    /// `colour_sources` for a deck led by `commander`: mana restricted to some spells counts
    /// when the commander itself meets the restriction - Villainous Hideout ("a Villain spell
    /// or an ability of a Villain source") for Thanos, a Villain whose casting and power-up it
    /// pays; Avengers Tower for a Hero; Castle Doom for an artifact commander; Secluded
    /// Courtyard (a chosen creature type) for any creature commander. (Builder benchmark, 4
    /// Dec: counting such mana for no deck cost a Thanos pool 9.6 points; counting it for
    /// every deck put six of these lands in Andrew's mono-red build.)
    pub fn colour_sources_for(&self, commander: Option<&Card>) -> ColorSet {
        let text = self.front_text().to_lowercase();
        let allowed = |line: &str| -> bool {
            let Some(c) = commander else { return false };
            let ty = c.type_line.to_lowercase();
            (line.contains("hero spell") && ty.contains("hero"))
                || (line.contains("villain spell") && ty.contains("villain"))
                || (line.contains("artifact spell") && ty.contains("artifact"))
                || (line.contains("of the chosen type") && ty.contains("creature"))
        };
        if self.is_land()
            && (text.contains("search your library for a basic land card")
                || text.contains("mana of the chosen color"))
        {
            return ColorSet(0b11111);
        }
        let mut set = ColorSet(0);
        for line in text.split('\n') {
            if line.contains("spend this mana only") && !allowed(line) {
                continue;
            }
            if line.contains("mana of any color")
                || line.contains("one mana of any")
                || line.contains("any combination of colors")
                || line.contains("mana of any one color")
            {
                return ColorSet(0b11111);
            }
            for (i, part) in line.split("add ").enumerate() {
                if i == 0 {
                    continue;
                }
                let chunk: String = part.chars().take(40).collect();
                for sym in symbols_in(&chunk) {
                    if sym.len() == 1 {
                        set = set.union(ColorSet::from_char(sym.chars().next().unwrap()));
                    }
                }
            }
        }
        set
    }

    /// Makes colourless mana ({T}: Add {C}).
    pub fn makes_colorless(&self) -> bool {
        self.oracle_text.to_lowercase().contains("add {c}")
    }

    /// Colours (and whether {C}) the card's own abilities cost beyond casting it - Thanos's
    /// power-up costs {C}{W}{U}{B}{R}{G}, so his deck wants blue, green and colourless
    /// sources even though he's cast with {R}{W}{B}.
    pub fn ability_colors(&self) -> (ColorSet, bool) {
        let mut set = ColorSet(0);
        let mut colorless = false;
        for line in self.oracle_text.split('\n') {
            let Some((cost, _)) = line.split_once(':') else {
                continue;
            };
            for sym in symbols_in(cost) {
                if sym.eq_ignore_ascii_case("c") {
                    colorless = true;
                } else if sym.len() == 1 {
                    set = set.union(ColorSet::from_char(
                        sym.to_ascii_uppercase().chars().next().unwrap(),
                    ));
                }
            }
        }
        (set, colorless)
    }

    /// What the card does, worked out once from its rules text and then remembered.
    pub fn roles(&self) -> Vec<Role> {
        self.roles_cache
            .get_or_init(|| self.compute_roles())
            .clone()
    }

    /// The front face's rules text (a double-faced or Adventure card keeps its other side
    /// after a "// Back face:" line in the rules text).
    pub fn front_text(&self) -> &str {
        self.oracle_text
            .split("// Back face:")
            .next()
            .unwrap_or("")
            .trim_end()
    }

    /// The other side of a double-faced card or the Adventure half, as a card of its own
    /// (name, cost, type line, power/toughness and rules text), for showing it.
    pub fn back_face(&self) -> Option<Card> {
        let raw = self.oracle_text.split_once("// Back face:")?.1.trim_start();
        let mut lines = raw.lines();
        let head = lines.next()?.trim();
        let (name, cost) = match head.find(" {") {
            Some(i) => (head[..i].trim(), head[i + 1..].trim()),
            None => (head, ""),
        };
        if name.is_empty() {
            return None;
        }
        let mut type_line = lines.next().unwrap_or("").trim().to_string();
        // "Creature — Giant 5/5": the type line carries the back's power and toughness.
        let mut pt = None;
        if let Some(i) = type_line.rfind(' ') {
            if let Some((p, t)) = type_line[i + 1..].split_once('/') {
                let stat =
                    |x: &str| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit() || c == '*');
                if stat(p) && stat(t) {
                    pt = Some((p.to_string(), t.to_string()));
                    type_line.truncate(i);
                }
            }
        }
        let text = lines.collect::<Vec<_>>().join("\n");
        // Mana value from the cost's symbols.
        let cmc: f32 = cost
            .split(['{', '}'])
            .filter(|x| !x.is_empty())
            .map(|x| match x.parse::<f32>() {
                Ok(n) => n,
                Err(_) if x.eq_ignore_ascii_case("x") => 0.0,
                Err(_) => 1.0,
            })
            .sum();
        Some(Card {
            name: name.to_string(),
            mana_cost: cost.to_string(),
            cmc,
            type_line,
            oracle_text: text.trim().to_string(),
            power: pt.as_ref().map(|x| x.0.clone()),
            toughness: pt.as_ref().map(|x| x.1.clone()),
            rarity: self.rarity.clone(),
            color_identity: self.color_identity.clone(),
            set: self.set.clone(),
            collector_number: self.collector_number.clone(),
            ..Default::default()
        })
    }

    /// The name as Mana Mixer, ManaBox and Scryfall write it: "Front // Back" for Adventures
    /// and double-faced cards (the back face is stored in the rules text), otherwise the name.
    pub fn full_name(&self) -> String {
        match self.oracle_text.split_once("// Back face: ") {
            Some((_, rest)) => {
                let line = rest.lines().next().unwrap_or("");
                let back = line.split(" {").next().unwrap_or(line).trim();
                if back.is_empty() {
                    self.name.clone()
                } else {
                    format!("{} // {}", self.name, back)
                }
            }
            None => self.name.clone(),
        }
    }

    /// The rules text read into keywords and abilities (worked out once).
    pub fn parsed(&self) -> &crate::abilities::Parsed {
        self.parsed_cache
            .get_or_init(|| crate::abilities::parse(self))
    }

    /// Rules text without reminder text, lower-cased (worked out once).
    pub fn text_lower(&self) -> &str {
        self.text_cache
            .get_or_init(|| strip_reminder(&self.oracle_text).to_lowercase())
    }

    /// Roles from the parsed abilities (see `abilities`), with a few text checks for
    /// things the parser doesn't model as effects.
    fn compute_roles(&self) -> Vec<Role> {
        use crate::abilities::{Effect, Event, When};
        let p = self.parsed();
        let t = self.text_lower();
        let mut roles = Vec::new();
        let removal = p.removal();
        // Bounce and tap effects are their own (weaker) things, not removal.
        if removal.is_some_and(|r| r.label != "bounce" && r.label != "tap effect") {
            roles.push(Role::Removal);
        }
        let any = |f: &dyn Fn(&Effect) -> bool| p.effects().any(|(_, e)| f(e));
        if any(&|e| matches!(e, Effect::Bounce(t) if t.hits_their_creatures())) {
            roles.push(Role::Bounce);
        }
        if any(&|e| matches!(e, Effect::CounterSpell)) {
            roles.push(Role::Counter);
        }
        if p.draws() || any(&|e| matches!(e, Effect::Dig)) {
            roles.push(Role::Draw);
        }
        if p.ramps() && !self.is_land() {
            roles.push(Role::Ramp);
        }
        if p.makes_tokens() {
            roles.push(Role::Tokens);
        }
        let ty = self.type_lower();
        if ty.contains("instant")
            && any(
                &|e| matches!(e, Effect::Pump { to, until_eot: true, .. } | Effect::Grant { to, until_eot: true, .. } if !to.mass),
            )
        {
            roles.push(Role::Trick);
        }
        if p.evasive() {
            roles.push(Role::Evasion);
        }
        if p.protected() {
            roles.push(Role::Protection);
        }
        if p.gains_life() {
            roles.push(Role::Lifegain);
        }
        if p.has_keyword("teamwork") {
            roles.push(Role::Teamwork);
        }
        if p.abilities
            .iter()
            .any(|a| a.when.contains(&When::Event(Event::Damaged)))
            || t.contains("enrage")
        {
            roles.push(Role::Enrage);
        }
        if p.sweeper() {
            roles.push(Role::Sweeper);
            if !roles.contains(&Role::Removal) {
                roles.push(Role::Removal);
            }
        }
        if p.each_opponent() {
            roles.push(Role::EachOpponent);
        }
        // Scryfall Tagger tags add roles the reading missed. A "removal" tag on a card the
        // reader sees as bounce or tapping stays bounce (Tagger files those under removal).
        for r in crate::tags::roles(&self.tags) {
            let weaker = r == Role::Removal
                && removal.is_some_and(|x| x.label == "bounce" || x.label == "tap effect");
            if !roles.contains(&r) && !weaker {
                roles.push(r);
            }
            if r == Role::Sweeper && !roles.contains(&Role::Removal) {
                roles.push(Role::Removal);
            }
        }
        roles
    }

    /// The text-pattern role guesses used before the ability parser (kept for comparison).
    pub fn legacy_roles(&self) -> Vec<Role> {
        let t = self.text_lower();
        let has = |s: &str| t.contains(s);
        let mut roles = Vec::new();
        if has("destroy target")
            || has("exile target")
            || has("damage to target creature")
            || has("damage to target attacking")
            || has("damage to target blocking")
            || has("damage to target nonland")
            || has("damage to target permanent")
            || has("damage to any target")
            || has("damage to any other target")
            || has("damage to another target")
            || has("damage to each creature")
            || has("damage to each opponent's creature")
            || has("fights")
            || has("fight target")
            || has("gets -")
            || has("sacrifices a creature")
            || has("loses all abilities")
            || has("doesn't untap")
            || has("can't attack or block")
        {
            roles.push(Role::Removal);
        }
        if has("to its owner's hand")
            || has("to their owners' hands")
            || has("to their owner's hand")
        {
            roles.push(Role::Bounce);
        }
        if has("counter target") {
            roles.push(Role::Counter);
        }
        // Looting ("discard a card, then draw a card") is card filtering, not card advantage.
        let unlooted = t
            .replace("discard a card, then draw a card", "")
            .replace("draw a card, then discard a card", "");
        let has_draw = |s: &str| unlooted.contains(s);
        if has_draw("draw a card")
            || has_draw("draw two")
            || has_draw("draw three")
            || has_draw("draws a card")
            || has_draw("draw x cards")
            || has_draw("draw cards equal")
            || has_draw("draws two")
            || has("investigate")
            || has("clue")
            || (has("look at the top") && has("into your hand"))
        {
            roles.push(Role::Draw);
        }
        if (has("add {") && !self.is_land())
            || has("search your library for a basic land")
            || has("treasure")
        {
            roles.push(Role::Ramp);
        }
        if has("create") && has("token") {
            roles.push(Role::Tokens);
        }
        let ty = self.type_lower();
        if ty.contains("instant") && (has("gets +") || has("gains") || has("gain ")) {
            roles.push(Role::Trick);
        }
        if has("flying") || has("trample") || has("menace") || has("can't be blocked") {
            roles.push(Role::Evasion);
        }
        if has("hexproof") || has("indestructible") || has("ward") || has("protection from") {
            roles.push(Role::Protection);
        }
        if has("gain life") || has("gains life") || has("you gain") || has("lifelink") {
            roles.push(Role::Lifegain);
        }
        if has("teamwork") {
            roles.push(Role::Teamwork);
        }
        if has("enrage") || has("is dealt damage") {
            roles.push(Role::Enrage);
        }
        if has("destroy all creatures")
            || has("destroy all other creatures")
            || has("destroy all nonland")
            || has("destroy all artifacts")
            || has("exile all creatures")
            || has("exile all nonland")
            || has("damage to each creature")
            || has("damage to each other creature")
            || has("damage to each opponent's creature")
            || has("all creatures get -")
            || has("each creature gets -")
            || has("creatures your opponents control get -")
            || has("return all nonland")
            || has("return all creatures")
            || (has("destroy each") && has("creature"))
        {
            roles.push(Role::Sweeper);
            if !roles.contains(&Role::Removal) {
                roles.push(Role::Removal);
            }
        }
        if has("each opponent") || has("each other player") {
            roles.push(Role::EachOpponent);
        }
        roles
    }

    pub fn has_role(&self, role: Role) -> bool {
        self.roles().contains(&role)
    }

    pub fn rarity_rank(&self) -> u32 {
        match self.rarity.to_lowercase().as_str() {
            "mythic" => 4,
            "rare" => 3,
            "uncommon" => 2,
            "common" => 1,
            _ => 0,
        }
    }

    pub fn is_verified(&self) -> bool {
        self.confidence == "verified"
    }
}

/// Removes reminder text, e.g. "Menace (This creature can't be blocked...)" -> "Menace ".
pub fn strip_reminder(text: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for ch in text.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out
}

/// Extracts brace-delimited symbols: "{2}{U}: Draw" -> ["2", "U"].
pub fn symbols_in(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    for ch in s.chars() {
        match ch {
            '{' => cur = Some(String::new()),
            '}' => {
                if let Some(sym) = cur.take() {
                    out.push(sym.to_uppercase());
                }
            }
            c => {
                if let Some(sym) = cur.as_mut() {
                    sym.push(c);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_face_is_a_card_of_its_own() {
        let mut c = card("{4}{G}", "Legendary Creature — Human Bear", "Trample");
        assert!(c.back_face().is_none());
        c.oracle_text = "Trample\n\n// Back face: Till and Tend {1}{G}\nSorcery — Adventure\nYou may play an additional land this turn.".into();
        assert_eq!(c.front_text(), "Trample");
        let b = c.back_face().unwrap();
        assert_eq!(b.name, "Till and Tend");
        assert_eq!(b.mana_cost, "{1}{G}");
        assert_eq!(b.cmc, 2.0);
        assert_eq!(b.type_line, "Sorcery — Adventure");
        assert_eq!(b.oracle_text, "You may play an additional land this turn.");
        // A creature back face keeps its power and toughness.
        c.oracle_text = "Text\n\n// Back face: The Incredible Hulk\nLegendary Creature — Gamma Hero 8/8\nTrample".into();
        let b = c.back_face().unwrap();
        assert_eq!(
            (b.power.as_deref(), b.toughness.as_deref()),
            (Some("8"), Some("8"))
        );
        assert_eq!(b.type_line, "Legendary Creature — Gamma Hero");
    }

    fn card(cost: &str, ty: &str, text: &str) -> Card {
        Card {
            name: "Test".into(),
            mana_cost: cost.into(),
            type_line: ty.into(),
            oracle_text: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn pips_and_identity() {
        let c = card(
            "{4}{R}{R}",
            "Legendary Creature — Villain",
            "{G}: Regenerate.",
        );
        assert_eq!(c.pips(), [0, 0, 0, 2, 0]);
        assert_eq!(c.identity().to_string(), "RG");
        // Hybrid: either colour pays it, but both count for colour identity.
        let ghost = card("{2}{U/B}", "Creature — Spirit", "");
        assert_eq!(ghost.pips(), [0; 5]);
        assert!(ghost.castable_with(ColorSet::parse("B").unwrap()));
        assert!(ghost.castable_with(ColorSet::parse("U").unwrap()));
        assert!(!ghost.castable_with(ColorSet::parse("R").unwrap()));
        assert!(!c.playable_with(ColorSet::parse("R").unwrap()));
        assert!(c.playable_with(ColorSet::parse("RG").unwrap()));
        assert!(c.can_be_commander());
        assert_eq!(c.subtypes(), vec!["Villain"]);
    }

    #[test]
    fn colorset_parse() {
        assert_eq!(ColorSet::parse("rg").unwrap().to_string(), "RG");
        assert_eq!(ColorSet::parse("red").unwrap().to_string(), "R");
        assert!(ColorSet::parse("xyz").is_none());
        assert!(
            ColorSet::parse("r")
                .unwrap()
                .is_subset_of(ColorSet::parse("rg").unwrap())
        );
    }

    #[test]
    fn roles_from_text() {
        let c = card(
            "{3}{R}",
            "Sorcery",
            "Repulsor Blast deals 5 damage to target creature.",
        );
        assert!(c.has_role(Role::Removal));
        let cycler = card(
            "{4}{R}",
            "Artifact Creature — Kree Robot Villain",
            "Reach\nBasic landcycling {2} ({2}, Discard this card: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.)",
        );
        assert!(!cycler.has_role(Role::Ramp));
        let land = card("", "Land", "{T}: Add {R} or {G}.");
        assert_eq!(land.produces().to_string(), "RG");
        assert!(!land.has_role(Role::Ramp));
    }
}
