//! "Rulebreaker — A deck with this commander can have ..." (Mystery Booster: Commander
//! Edition): what a deck may hold beyond its commander's colour identity.

use crate::card::{Card, ColorSet};
use crate::db::CardDb;
use crate::deck::Deck;

/// What the commander's rulebreaker ability lets in.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Breaks {
    /// "Angel cards of any color identity"; Phyrexians, Auras: a word of the type line.
    Type(&'static str),
    /// "Creature cards with mana value 7 or greater of any color identity".
    BigCreatures(u32),
    /// "Artifact creature and Equipment cards of any color identity".
    Machines,
    /// "Any land cards".
    Lands,
    /// "The color identity of instant and sorcery cards in your deck can include one color of
    /// your choice".
    OneColorOfSpells,
    /// "No maximum deck size".
    NoMaximum,
}

/// The rulebreaker abilities of `card`, and whether it lets in every basic land.
fn breaks(card: &Card) -> Option<(Breaks, bool)> {
    if !card.oracle_text.contains("Rulebreaker") {
        return None;
    }
    let text = card.oracle_text.to_lowercase();
    let line = text.lines().find(|l| l.starts_with("rulebreaker — "))?;
    let basics = line.contains("any basic land cards");
    let kind = if line.contains("no maximum deck size") {
        Breaks::NoMaximum
    } else if line.contains("can have any land cards") {
        Breaks::Lands
    } else if line.contains("instant and sorcery cards in your deck can include one color") {
        Breaks::OneColorOfSpells
    } else if line.contains("artifact creature and equipment cards of any") {
        Breaks::Machines
    } else if let Some((_, rest)) = line.split_once("creature cards with mana value ") {
        Breaks::BigCreatures(rest.split(' ').next()?.parse().ok()?)
    } else {
        let kinds = ["Angel", "Phyrexian", "Aura"];
        Breaks::Type(kinds.into_iter().find(|k| line.contains(&format!("{} cards of any", k.to_lowercase())))?)
    };
    Some((kind, basics))
}

fn has_type(card: &Card, word: &str) -> bool {
    card.type_line.split_whitespace().any(|w| w == word)
}

impl Deck {
    /// What this deck's commanders let in.
    fn breaks(&self, db: &CardDb) -> Vec<(Breaks, bool)> {
        self.commanders().into_iter().filter_map(|c| db.get(c)).filter_map(breaks).collect()
    }

    /// May this deck hold `card`, by its commander's colour identity and what its commander
    /// says of it? (Without a commander: anything.)
    pub fn allows(&self, db: &CardDb, card: &Card) -> bool {
        let Some(id) = self.identity(db) else { return true };
        if card.identity().is_subset_of(id) {
            return true;
        }
        self.breaks(db).into_iter().any(|(kind, basics)| {
            basics && card.is_basic()
                || match kind {
                    Breaks::Type(word) => has_type(card, word),
                    Breaks::BigCreatures(n) => has_type(card, "Creature") && card.mana_value() >= n,
                    Breaks::Machines => {
                        has_type(card, "Artifact") && has_type(card, "Creature") || has_type(card, "Equipment")
                    }
                    Breaks::Lands => card.is_land(),
                    Breaks::OneColorOfSpells => {
                        is_spell(card) && self.spell_color(db, id).is_none_or(|c| card.identity().is_subset_of(id.union(c))) && outside(card, id).count() == 1
                    }
                    Breaks::NoMaximum => false,
                }
        })
    }

    /// The colour outside `id` the deck's instants and sorceries use most (Tolabow: the
    /// colour of your choice).
    fn spell_color(&self, db: &CardDb, id: ColorSet) -> Option<ColorSet> {
        let mut uses = [0u32; 5];
        for (name, n) in &self.cards {
            let Some(card) = db.get(name).filter(|c| is_spell(c)) else { continue };
            let extra = outside(card, id);
            if extra.count() == 1 {
                (0..5).filter(|&k| extra.contains(k)).for_each(|k| uses[k] += n);
            }
        }
        let k = (0..5).max_by_key(|&k| (uses[k], 5 - k)).filter(|&k| uses[k] > 0)?;
        Some(ColorSet(1 << k))
    }

    /// "A deck with this commander has no maximum deck size" (Whtz).
    pub fn no_maximum(&self, db: &CardDb) -> bool {
        self.breaks(db).iter().any(|b| b.0 == Breaks::NoMaximum)
    }
}

fn is_spell(card: &Card) -> bool {
    has_type(card, "Instant") || has_type(card, "Sorcery")
}

/// The colours of `card` outside `id`.
fn outside(card: &Card, id: ColorSet) -> ColorSet {
    ColorSet(card.identity().0 & !id.0)
}

#[cfg(test)]
mod tests {
    use crate::card::Card;
    use crate::db::{CardDb, Collection, Rules};
    use crate::deck::Deck;

    fn db() -> CardDb {
        let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data");
        let mut db = CardDb::load_with_sets(&dir.join("cards.json"), &["MBC"]).unwrap();
        let card = |name: &str, cost: &str, types: &str, id: &str| Card {
            name: name.into(),
            mana_cost: cost.into(),
            type_line: types.into(),
            cmc: crate::playtest::compile::Mana::parse(cost).total() as f32,
            color_identity: id.chars().map(|c| c.to_string()).collect(),
            confidence: "verified".into(),
            ..Default::default()
        };
        let mut cards = std::mem::take(&mut db.cards);
        cards.extend([
            card("T Angel", "{B}{R}", "Creature — Angel", "BR"),
            card("T Aura", "{G}", "Enchantment — Aura", "G"),
            card("T Phyrexian", "{G}", "Creature — Phyrexian Beast", "G"),
            card("T Seven", "{6}{U}", "Creature — Whale", "U"),
            card("T Six", "{5}{U}", "Creature — Whale", "U"),
            card("T Robot", "{1}{B}", "Artifact Creature — Robot", "B"),
            card("T Sword", "{1}{R}", "Artifact — Equipment", "R"),
            card("T Rock", "{1}{R}", "Artifact", "R"),
            card("T Bolt", "{R}", "Instant", "R"),
            card("T Duress", "{B}", "Sorcery", "B"),
            card("T Terminate", "{B}{R}", "Instant", "BR"),
            card("T Tower", "", "Land", "WU"),
        ]);
        CardDb::new(cards)
    }

    fn led(by: &str) -> Deck {
        let mut d = Deck::new("t");
        d.commander = Some(by.into());
        d
    }

    #[test]
    fn rulebreakers_let_in_what_they_say() {
        let db = db();
        let all = ["T Angel", "T Aura", "T Phyrexian", "T Seven", "T Six", "T Robot", "T Sword", "T Rock", "T Bolt", "T Tower", "Island"];
        for (who, may) in [
            ("Seluma, Light of Aysen", &["T Angel", "Island"][..]),
            ("The Unluckiest Planeswalker", &["T Aura", "T Sword", "T Rock", "T Bolt", "Island"]),
            ("Maular, the Next Evolution", &["T Aura", "T Phyrexian", "T Seven", "Island"]),
            ("Grizzlegom, Hurloon Hero", &["T Aura", "T Phyrexian", "T Sword", "T Rock", "T Bolt", "T Tower", "Island"]),
            ("The Everforger", &["T Robot", "T Sword", "Island"]),
            ("Valko Indorian", &["T Phyrexian", "T Robot", "Island"]),
            ("Whtz, the Bibliophile", &["T Seven", "T Six", "T Tower", "Island"]),
        ] {
            let d = led(who);
            let ok: Vec<&str> = all.into_iter().filter(|n| d.allows(&db, db.get(n).unwrap())).collect();
            assert_eq!(ok, may, "{who}");
        }
        // (No maximum deck size, and nothing more: Whtz is white and blue.)
        assert!(!led("Whtz, the Bibliophile").allows(&db, db.get("Mountain").unwrap()));
        assert!(led("Seluma, Light of Aysen").allows(&db, db.get("Mountain").unwrap()));
        assert!(Deck::new("none").allows(&db, db.get("T Angel").unwrap()));
    }

    #[test]
    fn tolabow_adds_one_color_of_spells() {
        let db = db();
        let ok = |d: &Deck, n: &str| d.allows(&db, db.get(n).unwrap());
        let mut d = led("Tolabow, Loch Rascal");
        assert!(ok(&d, "T Bolt") && ok(&d, "T Duress") && ok(&d, "Mountain"));
        assert!(!ok(&d, "T Terminate") && !ok(&d, "T Rock") && !ok(&d, "T Aura"));
        d.add("T Bolt", 1);
        assert!(ok(&d, "T Bolt") && !ok(&d, "T Duress"), "red it is");
    }

    #[test]
    fn a_deck_is_checked_by_its_commanders_words() {
        let db = db();
        let rules = Rules::sixty();
        let coll = Collection::new(Default::default(), Default::default());
        let said = |d: &Deck, w: &str| d.validate(&db, &coll, &rules).iter().any(|p| p.message.contains(w));
        let mut d = led("Whtz, the Bibliophile");
        d.add("Island", 30);
        assert!(said(&d, "at least 60"));
        d.add("Plains", 90);
        assert!(!said(&d, "format needs"));
        d.add("T Bolt", 1);
        assert!(said(&d, "color identity"));
        let mut d = led("Seluma, Light of Aysen");
        d.add("Plains", 99);
        d.add("T Angel", 1);
        assert!(!said(&d, "color identity") && said(&d, "needs exactly"));
        // Planeswalkers that say so lead a deck.
        assert!(!said(&led("The Unluckiest Planeswalker"), "can't be your commander"));
    }
}
